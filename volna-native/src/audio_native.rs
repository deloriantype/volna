use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

struct SharedAudio {
    samples: Mutex<Arc<Vec<f32>>>, // interleaved stereo
    cursor_frames: AtomicU64,
    total_frames: AtomicU64,
    sample_rate: AtomicU32,
    playing: AtomicBool,
    finished: AtomicBool,
    volume_bits: AtomicU32,
    bass_bits: AtomicU32,
}

pub struct NativeAudio {
    shared: Arc<SharedAudio>,
    _stream: Option<cpal::Stream>,
}

unsafe impl Send for NativeAudio {}
unsafe impl Sync for NativeAudio {}

impl NativeAudio {
    pub fn new(initial_volume: f32) -> Self {
        let host = cpal::default_host();
        let device = host.default_output_device();
        let mut out_sr = 44100u32;
        let mut channels = 2u16;

        let shared = Arc::new(SharedAudio {
            samples: Mutex::new(Arc::new(Vec::new())),
            cursor_frames: AtomicU64::new(0),
            total_frames: AtomicU64::new(0),
            sample_rate: AtomicU32::new(44100),
            playing: AtomicBool::new(false),
            finished: AtomicBool::new(false),
            volume_bits: AtomicU32::new(initial_volume.clamp(0.0, 1.0).to_bits()),
            bass_bits: AtomicU32::new(0.0f32.to_bits()),
        });

        let stream = device.and_then(|dev| {
            let cfg = dev.default_output_config().ok()?;
            out_sr = cfg.sample_rate().0;
            channels = cfg.channels();
            shared.sample_rate.store(out_sr, Ordering::Relaxed);
            let s = shared.clone();
            let stream_cfg: cpal::StreamConfig = cfg.into();
            let ch = channels as usize;
            let st = dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [f32], _| {
                        let playing = s.playing.load(Ordering::Relaxed);
                        if !playing {
                            data.fill(0.0);
                            s.bass_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                            return;
                        }
                        let buf = s.samples.lock().unwrap().clone();
                        let total = s.total_frames.load(Ordering::Relaxed) as usize;
                        let mut pos = s.cursor_frames.load(Ordering::Relaxed) as usize;
                        let vol = f32::from_bits(s.volume_bits.load(Ordering::Relaxed));
                        let mut energy = 0.0f32;
                        let mut cnt = 0usize;

                        for frame in data.chunks_mut(ch) {
                            if pos < total && pos * 2 + 1 < buf.len() {
                                let l = buf[pos * 2] * vol;
                                let r = buf[pos * 2 + 1] * vol;
                                energy += (l.abs() + r.abs()) * 0.5;
                                cnt += 1;
                                if ch >= 2 {
                                    frame[0] = l;
                                    frame[1] = r;
                                    for extra in &mut frame[2..] {
                                        *extra = (l + r) * 0.5;
                                    }
                                } else if ch == 1 {
                                    frame[0] = (l + r) * 0.5;
                                }
                                pos += 1;
                            } else {
                                frame.fill(0.0);
                            }
                        }
                        s.cursor_frames.store(pos as u64, Ordering::Relaxed);
                        if total > 0 && pos >= total {
                            s.playing.store(false, Ordering::Relaxed);
                            s.finished.store(true, Ordering::Relaxed);
                        }
                        let pulse = if cnt > 0 {
                            (energy / cnt as f32 * 2.4).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        s.bass_bits.store(pulse.to_bits(), Ordering::Relaxed);
                    },
                    |_| {},
                    None,
                )
                .ok()?;
            let _ = st.play();
            Some(st)
        });

        Self {
            shared,
            _stream: stream,
        }
    }

    pub fn play_bytes(
        &self,
        bytes: Vec<u8>,
        duration_ms: u64,
        codec_hint: Option<String>,
    ) -> Result<()> {
        let target_sr = self.shared.sample_rate.load(Ordering::Relaxed).max(8000);
        let (pcm, decoded_sr) = decode_to_stereo_f32(bytes, codec_hint.as_deref())?;
        if pcm.is_empty() {
            return Err(anyhow!("Empty decoded audio"));
        }
        let resampled = if decoded_sr != target_sr {
            resample_stereo(&pcm, decoded_sr, target_sr)
        } else {
            pcm
        };
        let frames = (resampled.len() / 2) as u64;
        let _ = duration_ms;
        *self.shared.samples.lock().unwrap() = Arc::new(resampled);
        self.shared.total_frames.store(frames, Ordering::Relaxed);
        self.shared.cursor_frames.store(0, Ordering::Relaxed);
        self.shared.finished.store(false, Ordering::Relaxed);
        self.shared.playing.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn toggle_play(&self) -> bool {
        if self.shared.total_frames.load(Ordering::Relaxed) == 0 {
            return false;
        }
        let next = !self.shared.playing.load(Ordering::Relaxed);
        self.shared.playing.store(next, Ordering::Relaxed);
        next
    }

    pub fn seek_fraction(&self, frac: f32) {
        let total = self.shared.total_frames.load(Ordering::Relaxed);
        if total == 0 {
            return;
        }
        let target = ((total as f64) * (frac.clamp(0.0, 1.0) as f64)) as u64;
        self.shared
            .cursor_frames
            .store(target.min(total.saturating_sub(1)), Ordering::Relaxed);
    }

    pub fn set_volume(&self, v: f32) {
        self.shared
            .volume_bits
            .store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> (bool, f64, f64, f32, bool) {
        let playing = self.shared.playing.load(Ordering::Relaxed);
        let sr = self.shared.sample_rate.load(Ordering::Relaxed).max(1) as f64;
        let pos = self.shared.cursor_frames.load(Ordering::Relaxed) as f64 / sr;
        let dur = self.shared.total_frames.load(Ordering::Relaxed) as f64 / sr;
        let bass = f32::from_bits(self.shared.bass_bits.load(Ordering::Relaxed));
        let finished = self.shared.finished.swap(false, Ordering::Relaxed);
        (playing, pos, dur, bass, finished)
    }
}

pub fn probe_playable(bytes: &[u8], codec_hint: Option<&str>) -> bool {
    if bytes.len() < 128 {
        return false;
    }
    let mut hint = Hint::new();
    if let Some(ext) = codec_hint {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes.to_vec())), Default::default());
    symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .is_ok()
}

fn decode_to_stereo_f32(bytes: Vec<u8>, codec_hint: Option<&str>) -> Result<(Vec<f32>, u32)> {
    let mut hint = Hint::new();
    if let Some(ext) = codec_hint {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| anyhow!("No audio track in stream"))?;
    let track_id = track.id;
    let sr = track.codec_params.sample_rate.unwrap_or(44100);
    let mut decoder =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;

    let mut out = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let Ok(decoded) = decoder.decode(&packet) else {
            continue;
        };
        let spec = *decoded.spec();
        let ch = spec.channels.count().max(1);
        let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        sbuf.copy_interleaved_ref(decoded);
        let samples = sbuf.samples();
        if ch == 1 {
            for &s in samples {
                out.push(s);
                out.push(s);
            }
        } else {
            for frame in samples.chunks(ch) {
                out.push(frame[0]);
                out.push(frame[1]);
            }
        }
    }
    Ok((out, sr))
}

fn resample_stereo(input: &[f32], src_sr: u32, dst_sr: u32) -> Vec<f32> {
    let in_frames = input.len() / 2;
    if in_frames < 2 || src_sr == dst_sr {
        return input.to_vec();
    }
    let ratio = src_sr as f64 / dst_sr as f64;
    let out_frames = ((in_frames as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let src_pos = (i as f64) * ratio;
        let idx = (src_pos as usize).min(in_frames - 2);
        let frac = (src_pos - idx as f64) as f32;
        let l = input[idx * 2] * (1.0 - frac) + input[(idx + 1) * 2] * frac;
        let r = input[idx * 2 + 1] * (1.0 - frac) + input[(idx + 1) * 2 + 1] * frac;
        out.push(l);
        out.push(r);
    }
    out
}
