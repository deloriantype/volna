use crate::db::Database;
use crate::models::AudioTelemetry;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use rustfft::{num_complex::Complex, FftPlanner};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tauri::{AppHandle, Emitter};

const RING_CAPACITY: usize = 44100 * 2 * 4; // ~4 sec stereo buffer
const FFT_SIZE: usize = 1024;
const EQ_FREQS: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];

#[derive(Clone, Copy)]
struct BiquadBand {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1_l: f32,
    z2_l: f32,
    z1_r: f32,
    z2_r: f32,
}

impl Default for BiquadBand {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }
}

impl BiquadBand {
    fn update_peaking(&mut self, freq: f32, sr: f32, gain_db: f32) {
        if gain_db.abs() < 0.05 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * (freq / sr.max(8000.0)).min(0.45);
        let alpha = w0.sin() / (2.0 * 1.0); // Q = 1.0
        let cos_w0 = w0.cos();

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        let out_l = self.b0 * l + self.z1_l;
        self.z1_l = self.b1 * l - self.a1 * out_l + self.z2_l;
        self.z2_l = self.b2 * l - self.a2 * out_l;

        let out_r = self.b0 * r + self.z1_r;
        self.z1_r = self.b1 * r - self.a1 * out_r + self.z2_r;
        self.z2_r = self.b2 * r - self.a2 * out_r;
        (out_l, out_r)
    }
}

pub fn probe_playable(bytes: &[u8], codec_hint: Option<&str>) -> bool {
    let owned = bytes.to_vec();
    let mss = MediaSourceStream::new(Box::new(Cursor::new(owned)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = codec_hint {
        let mapped = match ext {
            "aac" | "he-aac" => "m4a",
            other => other,
        };
        hint.with_extension(mapped);
    }
    let Ok(mut probed) = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) else {
        return false;
    };
    let Some(track) = probed.format.default_track() else {
        return false;
    };
    let track_id = track.id;
    let Ok(mut decoder) =
        symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())
    else {
        return false;
    };
    for _ in 0..8 {
        match probed.format.next_packet() {
            Ok(pkt) => {
                if pkt.track_id() != track_id {
                    continue;
                }
                return decoder.decode(&pkt).is_ok();
            }
            Err(_) => return false,
        }
    }
    false
}

pub struct AudioEngine {
    app: AppHandle,
    db: Arc<Database>,
    is_playing: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU64>,
    eq_enabled: Arc<AtomicBool>,
    eq_bands: Arc<Mutex<[f32; 5]>>,
    eq_version: Arc<AtomicU64>,
    seek_req_ms: Arc<Mutex<Option<u64>>>,
    stop_flag: Arc<AtomicBool>,
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    generation: Arc<AtomicU64>,
}

impl AudioEngine {
    pub fn new(app: AppHandle, db: Arc<Database>, initial_volume: f32) -> Self {
        Self {
            app,
            db,
            is_playing: Arc::new(AtomicBool::new(false)),
            volume_bits: Arc::new(AtomicU64::new((initial_volume.clamp(0.0, 1.0) as f64).to_bits())),
            eq_enabled: Arc::new(AtomicBool::new(false)),
            eq_bands: Arc::new(Mutex::new([0.0; 5])),
            eq_version: Arc::new(AtomicU64::new(1)),
            seek_req_ms: Arc::new(Mutex::new(None)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            position_ms: Arc::new(AtomicU64::new(0)),
            duration_ms: Arc::new(AtomicU64::new(0)),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn set_eq(&self, enabled: bool, bands: [f32; 5]) {
        self.eq_enabled.store(enabled, Ordering::Relaxed);
        let mut g = self.eq_bands.lock().unwrap();
        for (i, v) in bands.iter().enumerate() {
            g[i] = v.clamp(-12.0, 12.0);
        }
        self.eq_version.fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_volume(&self, vol: f32) {
        let clamped = vol.clamp(0.0, 1.0) as f64;
        self.volume_bits.store(clamped.to_bits(), Ordering::Relaxed);
    }

    pub fn pause(&self) {
        self.is_playing.store(false, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.is_playing.store(true, Ordering::SeqCst);
    }

    pub fn seek(&self, ms: u64) {
        *self.seek_req_ms.lock().unwrap() = Some(ms);
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.stop_flag.store(true, Ordering::SeqCst);
        self.is_playing.store(false, Ordering::SeqCst);
    }

    pub fn play_bytes(
        &self,
        bytes: Vec<u8>,
        duration_hint_ms: u64,
        codec_hint: Option<String>,
    ) -> Result<()> {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.stop_flag.store(false, Ordering::SeqCst);
        self.position_ms.store(0, Ordering::SeqCst);
        self.duration_ms.store(duration_hint_ms, Ordering::SeqCst);
        self.is_playing.store(true, Ordering::SeqCst);
        *self.seek_req_ms.lock().unwrap() = None;

        let app = self.app.clone();
        let db = self.db.clone();
        let is_playing = self.is_playing.clone();
        let volume_bits = self.volume_bits.clone();
        let eq_enabled = self.eq_enabled.clone();
        let eq_bands = self.eq_bands.clone();
        let eq_version = self.eq_version.clone();
        let seek_req = self.seek_req_ms.clone();
        let position_ms = self.position_ms.clone();
        let duration_ms = self.duration_ms.clone();
        let generation = self.generation.clone();

        std::thread::spawn(move || {
            if let Err(e) = run_playback_thread(
                bytes,
                codec_hint,
                gen,
                app.clone(),
                db,
                is_playing,
                volume_bits,
                eq_enabled,
                eq_bands,
                eq_version,
                seek_req,
                position_ms,
                duration_ms,
                generation.clone(),
            ) {
                eprintln!("[Volna Audio] Playback error: {e}");
                if generation.load(Ordering::SeqCst) == gen {
                    let _ = app.emit("audio-error", e.to_string());
                }
            }
        });

        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn run_playback_thread(
    bytes: Vec<u8>,
    codec_hint: Option<String>,
    my_gen: u64,
    app: AppHandle,
    db: Arc<Database>,
    is_playing: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU64>,
    eq_enabled: Arc<AtomicBool>,
    eq_bands: Arc<Mutex<[f32; 5]>>,
    eq_version: Arc<AtomicU64>,
    seek_req: Arc<Mutex<Option<u64>>>,
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    generation: Arc<AtomicU64>,
) -> Result<()> {
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = codec_hint.as_deref() {
        let mapped = match ext {
            "aac" | "he-aac" => "m4a",
            other => other,
        };
        hint.with_extension(mapped);
    }
    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| anyhow!("No audio track found"))?;
    let track_id = track.id;
    let codec_params = track.codec_params.clone();
    let src_sr = codec_params.sample_rate.unwrap_or(44100);
    let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2);

    if let (Some(n_frames), Some(sr)) = (codec_params.n_frames, codec_params.sample_rate) {
        let total = (n_frames as f64 / sr as f64 * 1000.0) as u64;
        if total > 0 {
            duration_ms.store(total, Ordering::SeqCst);
        }
    }

    let mut decoder = symphonia::default::get_codecs().make(&codec_params, &DecoderOptions::default())?;

    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow!("No audio output device"))?;
    let default_cfg = device.default_output_config()?;
    let out_sr = default_cfg.sample_rate().0;
    let out_ch = (default_cfg.channels() as usize).max(1);
    let config: cpal::StreamConfig = default_cfg.into();

    let rb = HeapRb::<f32>::new(RING_CAPACITY);
    let (mut prod, mut cons) = rb.split();

    let fft_ring = Arc::new(Mutex::new(vec![0.0f32; FFT_SIZE]));
    let fft_ring_cb = fft_ring.clone();
    let is_playing_cb = is_playing.clone();
    let volume_cb = volume_bits.clone();
    let played_frames = Arc::new(AtomicU64::new(0));
    let played_frames_cb = played_frames.clone();
    let flush_ring = Arc::new(AtomicBool::new(false));
    let flush_ring_cb = flush_ring.clone();
    let mut biquads = [BiquadBand::default(); 5];
    let mut local_eq_ver = 0u64;

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _| {
            if flush_ring_cb.swap(false, Ordering::SeqCst) {
                while cons.try_pop().is_some() {}
            }
            if !is_playing_cb.load(Ordering::Relaxed) {
                data.fill(0.0);
                return;
            }
            let eq_on = eq_enabled.load(Ordering::Relaxed);
            if eq_on {
                let ver = eq_version.load(Ordering::Relaxed);
                if ver != local_eq_ver {
                    if let Ok(g) = eq_bands.try_lock() {
                        for (i, b) in biquads.iter_mut().enumerate() {
                            b.update_peaking(EQ_FREQS[i], out_sr as f32, g[i]);
                        }
                        local_eq_ver = ver;
                    }
                }
            }
            let vol = f64::from_bits(volume_cb.load(Ordering::Relaxed)) as f32;
            let frame_count = data.len() / out_ch;
            let mut mono_samples = Vec::with_capacity(frame_count);
            let mut actual_popped: u64 = 0;
            for chunk in data.chunks_mut(out_ch) {
                let (mut l, mut r) = match (cons.try_pop(), cons.try_pop()) {
                    (Some(lv), Some(rv)) => {
                        actual_popped += 1;
                        (lv * vol, rv * vol)
                    }
                    _ => (0.0, 0.0),
                };
                if eq_on {
                    for b in biquads.iter_mut() {
                        (l, r) = b.process(l, r);
                    }
                    l = l.clamp(-1.0, 1.0);
                    r = r.clamp(-1.0, 1.0);
                }
                if out_ch == 1 {
                    chunk[0] = (l + r) * 0.5;
                } else {
                    chunk[0] = l;
                    chunk[1] = r;
                    for extra in chunk.iter_mut().skip(2) {
                        *extra = 0.0;
                    }
                }
                mono_samples.push((l + r) * 0.5);
            }
            if actual_popped > 0 {
                played_frames_cb.fetch_add(actual_popped, Ordering::Relaxed);
            }
            if let Ok(mut buf) = fft_ring_cb.try_lock() {
                let take = mono_samples.len().min(FFT_SIZE);
                if take > 0 {
                    buf.rotate_left(take);
                    let start = FFT_SIZE - take;
                    buf[start..].copy_from_slice(&mono_samples[mono_samples.len() - take..]);
                }
            }
        },
        |err| eprintln!("[Volna CPAL] Stream error: {err}"),
        None,
    )?;

    // FFT planner
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let hann: Vec<f32> = (0..FFT_SIZE)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
        .collect();

    let mut last_emit = Instant::now();
    let mut last_stats_flush = Instant::now();
    let mut bass_avg = 0.0f32;
    let mut decode_eof = false;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let ratio = src_sr as f64 / out_sr as f64;
    let mut resample_pos = 0.0f64;
    let mut prev_l = 0.0f32;
    let mut prev_r = 0.0f32;
    let mut stream_started = false;
    let prefill_target = (out_sr as usize / 6).min(16384);

    while generation.load(Ordering::SeqCst) == my_gen {
        // Handle seek
        if let Some(target_ms) = seek_req.lock().unwrap().take() {
            let secs = target_ms as f64 / 1000.0;
            let seek_to = symphonia::core::formats::SeekTo::Time {
                time: symphonia::core::units::Time::from(secs),
                track_id: Some(track_id),
            };
            if let Ok(seeked) = format.seek(symphonia::core::formats::SeekMode::Accurate, seek_to) {
                decoder.reset();
                flush_ring.store(true, Ordering::SeqCst);
                let actual_sec = if let Some(tb) = codec_params.time_base {
                    let t = tb.calc_time(seeked.actual_ts);
                    t.seconds as f64 + t.frac
                } else {
                    secs
                };
                let target_frame = ((actual_sec * out_sr as f64) as u64).max(0);
                played_frames.store(target_frame, Ordering::SeqCst);
                position_ms.store((actual_sec * 1000.0) as u64, Ordering::SeqCst);
                resample_pos = 0.0;
                prev_l = 0.0;
                prev_r = 0.0;
                decode_eof = false;
            }
        }

        // Decode packets while ring buffer has space
        while !decode_eof && prod.vacant_len() > 8192 {
            match format.next_packet() {
                Ok(packet) => {
                    if packet.track_id() != track_id {
                        continue;
                    }
                    if let Ok(decoded) = decoder.decode(&packet) {
                        let spec = *decoded.spec();
                        let frames = decoded.frames();
                        let sbuf = sample_buf.get_or_insert_with(|| {
                            SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
                        });
                        if sbuf.capacity() < frames {
                            *sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                        }
                        sbuf.copy_interleaved_ref(decoded);
                        let samples = sbuf.samples();
                        if src_sr == out_sr {
                            if channels == 1 {
                                for &s in samples {
                                    let _ = prod.try_push(s);
                                    let _ = prod.try_push(s);
                                }
                            } else {
                                for frame in samples.chunks(channels) {
                                    let _ = prod.try_push(frame[0]);
                                    let _ = prod.try_push(frame.get(1).copied().unwrap_or(frame[0]));
                                }
                            }
                        } else {
                            let num_frames = samples.len() / channels;
                            if num_frames > 0 {
                                while resample_pos < num_frames as f64 {
                                    let idx = resample_pos.floor() as isize;
                                    let frac = (resample_pos - idx as f64) as f32;
                                    let (l0, r0) = if idx <= 0 {
                                        (prev_l, prev_r)
                                    } else {
                                        let base = (idx as usize - 1) * channels;
                                        (
                                            samples[base],
                                            if channels > 1 { samples[base + 1] } else { samples[base] },
                                        )
                                    };
                                    let next_idx = (idx.max(0) as usize).min(num_frames - 1);
                                    let next_base = next_idx * channels;
                                    let l1 = samples[next_base];
                                    let r1 = if channels > 1 { samples[next_base + 1] } else { l1 };
                                    let _ = prod.try_push(l0 + (l1 - l0) * frac);
                                    let _ = prod.try_push(r0 + (r1 - r0) * frac);
                                    resample_pos += ratio;
                                }
                                resample_pos -= num_frames as f64;
                                let last_base = (num_frames - 1) * channels;
                                prev_l = samples[last_base];
                                prev_r = if channels > 1 { samples[last_base + 1] } else { prev_l };
                            }
                        }
                    }
                }
                Err(_) => {
                    decode_eof = true;
                    break;
                }
            }
        }

        if !stream_started && (decode_eof || prod.occupied_len() >= prefill_target) {
            stream.play()?;
            stream_started = true;
        }

        // Emit 60Hz telemetry only when playing
        let playing_now = is_playing.load(Ordering::Relaxed);
        if playing_now && last_emit.elapsed() >= Duration::from_millis(16) {
            last_emit = Instant::now();
            let pos_sec = played_frames.load(Ordering::Relaxed) as f64 / out_sr as f64;
            let dur_sec = duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
            position_ms.store((pos_sec * 1000.0) as u64, Ordering::Relaxed);

            let (bass, mid, high, beat_impulse, spectrum) =
                compute_fft(&fft_ring, &fft, &hann, out_sr, &mut bass_avg);

            let _ = app.emit(
                "audio-telemetry",
                AudioTelemetry {
                    bass,
                    mid,
                    high,
                    beat_impulse,
                    spectrum,
                    position_sec: pos_sec,
                    duration_sec: dur_sec,
                    is_playing: true,
                },
            );
        }

        // Flush listening seconds every 10s
        if playing_now && last_stats_flush.elapsed() >= Duration::from_secs(10) {
            last_stats_flush = Instant::now();
            let _ = db.add_listening_seconds(10);
        }

        if decode_eof && prod.occupied_len() == 0 {
            if generation.load(Ordering::SeqCst) == my_gen {
                let _ = app.emit("track-ended", ());
            }
            break;
        }

        std::thread::sleep(Duration::from_millis(8));
    }

    if generation.load(Ordering::SeqCst) == my_gen {
        is_playing.store(false, Ordering::SeqCst);
    }
    Ok(())
}

fn compute_fft(
    fft_ring: &Arc<Mutex<Vec<f32>>>,
    fft: &Arc<dyn rustfft::Fft<f32>>,
    hann: &[f32],
    sample_rate: u32,
    bass_avg: &mut f32,
) -> (f32, f32, f32, f32, Vec<f32>) {
    let samples = fft_ring.lock().unwrap().clone();
    let mut buffer: Vec<Complex<f32>> = samples
        .iter()
        .zip(hann.iter())
        .map(|(&s, &w)| Complex::new(s * w, 0.0))
        .collect();
    fft.process(&mut buffer);

    let bin_hz = sample_rate as f32 / FFT_SIZE as f32;
    let half = FFT_SIZE / 2;

    let mut bass_sum = 0.0f32;
    let mut bass_cnt = 0;
    let mut mid_sum = 0.0f32;
    let mut mid_cnt = 0;
    let mut high_sum = 0.0f32;
    let mut high_cnt = 0;

    let mags: Vec<f32> = buffer[..half]
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let m = (c.norm() / (FFT_SIZE as f32 * 0.25)).min(2.0);
            let hz = i as f32 * bin_hz;
            if (20.0..=140.0).contains(&hz) {
                bass_sum += m;
                bass_cnt += 1;
            } else if (140.0..=2000.0).contains(&hz) {
                mid_sum += m;
                mid_cnt += 1;
            } else if hz > 2000.0 {
                high_sum += m;
                high_cnt += 1;
            }
            m
        })
        .collect();

    let bass = if bass_cnt > 0 { (bass_sum / bass_cnt as f32).min(1.0) } else { 0.0 };
    let mid = if mid_cnt > 0 { (mid_sum / mid_cnt as f32).min(1.0) } else { 0.0 };
    let high = if high_cnt > 0 { (high_sum / high_cnt as f32).min(1.0) } else { 0.0 };

    *bass_avg = *bass_avg * 0.85 + bass * 0.15;
    let beat_impulse = ((bass - *bass_avg) * 3.0).clamp(0.0, 1.0);

    // 32 logarithmic bands from ~30Hz to ~16kHz
    let mut spectrum = Vec::with_capacity(32);
    for b in 0..32 {
        let f_lo = 30.0 * (16000.0f32 / 30.0).powf(b as f32 / 32.0);
        let f_hi = 30.0 * (16000.0f32 / 30.0).powf((b + 1) as f32 / 32.0);
        let idx_lo = ((f_lo / bin_hz).floor() as usize).clamp(1, half - 1);
        let idx_hi = ((f_hi / bin_hz).ceil() as usize).clamp(idx_lo + 1, half);
        let avg: f32 = mags[idx_lo..idx_hi].iter().sum::<f32>() / (idx_hi - idx_lo) as f32;
        spectrum.push((avg * 1.4).clamp(0.0, 1.0));
    }

    (bass, mid, high, beat_impulse, spectrum)
}
