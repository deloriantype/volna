use crate::db::Database;
use crate::models::AudioTelemetry;
use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::HeapRb;
use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tauri::{AppHandle, Emitter, Manager};

const RING_CAPACITY: usize = 44100 * 2 * 4; // ~4 sec stereo buffer
const FFT_SIZE: usize = 1024;
const EQ_FREQS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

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
        let alpha = w0.sin() / (2.0 * 1.41); // Q = 1.41 for 10-band graphic EQ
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

struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    filterstore: f32,
}

impl CombFilter {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(16)],
            idx: 0,
            filterstore: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp1: f32, damp2: f32) -> f32 {
        let output = self.buf[self.idx];
        self.filterstore = output * damp2 + self.filterstore * damp1;
        self.buf[self.idx] = input + self.filterstore * feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

struct AllpassFilter {
    buf: Vec<f32>,
    idx: usize,
}

impl AllpassFilter {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(8)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let bufout = self.buf[self.idx];
        let output = -input + bufout;
        self.buf[self.idx] = input + bufout * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

struct StereoReverb {
    combs_l: [CombFilter; 4],
    combs_r: [CombFilter; 4],
    allpass_l: [AllpassFilter; 2],
    allpass_r: [AllpassFilter; 2],
}

impl StereoReverb {
    fn new(sr: u32) -> Self {
        let scale = sr as f32 / 44100.0;
        let sc = |n: usize| ((n as f32) * scale).round().max(16.0) as usize;
        let spread = ((23.0) * scale).round() as usize;
        Self {
            combs_l: [
                CombFilter::new(sc(1116)),
                CombFilter::new(sc(1188)),
                CombFilter::new(sc(1277)),
                CombFilter::new(sc(1356)),
            ],
            combs_r: [
                CombFilter::new(sc(1116) + spread),
                CombFilter::new(sc(1188) + spread),
                CombFilter::new(sc(1277) + spread),
                CombFilter::new(sc(1356) + spread),
            ],
            allpass_l: [AllpassFilter::new(sc(556)), AllpassFilter::new(sc(441))],
            allpass_r: [
                AllpassFilter::new(sc(556) + spread),
                AllpassFilter::new(sc(441) + spread),
            ],
        }
    }

    #[inline]
    fn process(&mut self, l: f32, r: f32, mix: f32) -> (f32, f32) {
        let mono_in = (l + r) * 0.015;
        let feedback = 0.84;
        let damp1 = 0.25;
        let damp2 = 1.0 - damp1;

        let mut out_l = 0.0f32;
        let mut out_r = 0.0f32;
        for c in &mut self.combs_l {
            out_l += c.process(mono_in, feedback, damp1, damp2);
        }
        for c in &mut self.combs_r {
            out_r += c.process(mono_in, feedback, damp1, damp2);
        }
        for ap in &mut self.allpass_l {
            out_l = ap.process(out_l);
        }
        for ap in &mut self.allpass_r {
            out_r = ap.process(out_r);
        }
        let dry = 1.0 - mix * 0.35;
        let wet = mix * 1.45;
        (l * dry + out_l * wet, r * dry + out_r * wet)
    }
}

fn sniff_audio_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 4 && bytes.starts_with(b"fLaC") {
        return Some("flac");
    }
    if bytes.len() >= 4 && bytes.starts_with(b"OggS") {
        return Some("ogg");
    }
    if bytes.len() >= 4 && bytes.starts_with(b"RIFF") {
        return Some("wav");
    }
    if bytes.len() >= 12 && (&bytes[4..8] == b"ftyp" || &bytes[4..8] == b"styp") {
        return Some("m4a");
    }
    if bytes.len() >= 3 && bytes.starts_with(b"ID3") {
        return Some("mp3");
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xF6) == 0xF0 {
        return Some("aac");
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0 {
        return Some("mp3");
    }
    None
}

fn is_non_audio_payload(bytes: &[u8]) -> bool {
    if bytes.len() < 512 {
        return true;
    }
    let head = &bytes[..bytes.len().min(64)];
    let trimmed = String::from_utf8_lossy(head);
    let t = trimmed.trim_start().to_ascii_lowercase();
    t.starts_with("<!doctype")
        || t.starts_with("<html")
        || t.starts_with("<?xml")
        || t.starts_with("{\"error")
        || t.starts_with("#extm3u")
}

struct SharedBytesSource {
    data: Arc<[u8]>,
    pos: usize,
}

impl SharedBytesSource {
    fn new(data: Arc<[u8]>) -> Self {
        Self { data, pos: 0 }
    }
}

impl std::io::Read for SharedBytesSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = buf.len().min(avail);
        if n > 0 {
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
        }
        Ok(n)
    }
}

impl std::io::Seek for SharedBytesSource {
    fn seek(&mut self, style: std::io::SeekFrom) -> std::io::Result<u64> {
        let len = self.data.len() as i64;
        let next = match style {
            std::io::SeekFrom::Start(off) => off as i64,
            std::io::SeekFrom::End(off) => len + off,
            std::io::SeekFrom::Current(off) => self.pos as i64 + off,
        };
        if next < 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid seek to a negative position",
            ));
        }
        self.pos = (next as usize).min(self.data.len());
        Ok(self.pos as u64)
    }
}

impl symphonia::core::io::MediaSource for SharedBytesSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }
}

fn open_probed_format(
    bytes: Arc<[u8]>,
    codec_hint: Option<&str>,
) -> Result<symphonia::core::probe::ProbeResult> {
    if is_non_audio_payload(&bytes) {
        return Err(anyhow!("Payload is not an audio stream"));
    }

    let sniffed = sniff_audio_ext(&bytes);
    let mapped_hint = sniffed.or_else(|| {
        codec_hint.map(|ext| match ext {
            "aac" | "he-aac" => "m4a",
            other => other,
        })
    });

    if let Some(ext) = mapped_hint {
        let mut hint = Hint::new();
        hint.with_extension(ext);
        let mss = MediaSourceStream::new(Box::new(SharedBytesSource::new(bytes.clone())), Default::default());
        if let Ok(probed) = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        ) {
            return Ok(probed);
        }
    }

    let mss = MediaSourceStream::new(Box::new(SharedBytesSource::new(bytes)), Default::default());
    symphonia::default::get_probe()
        .format(
            &Hint::new(),
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| anyhow!("Unsupported audio stream: {e}"))
}

pub fn probe_playable(bytes: &[u8], codec_hint: Option<&str>) -> bool {
    let Ok(mut probed) = open_probed_format(Arc::from(bytes), codec_hint) else {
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
    for _ in 0..24 {
        match probed.format.next_packet() {
            Ok(pkt) => {
                if pkt.track_id() != track_id {
                    continue;
                }
                if let Ok(decoded) = decoder.decode(&pkt) {
                    if decoded.frames() > 0 {
                        return true;
                    }
                }
            }
            Err(_) => return false,
        }
    }
    false
}

pub fn estimate_audio_duration_ms(bytes: &[u8], codec_hint: Option<&str>) -> Option<u64> {
    let probed = open_probed_format(Arc::from(bytes), codec_hint).ok()?;
    let track = probed.format.default_track()?;
    if let (Some(n_frames), Some(sr)) = (track.codec_params.n_frames, track.codec_params.sample_rate) {
        if sr > 0 && n_frames > 0 {
            return Some((n_frames as f64 / sr as f64 * 1000.0).round() as u64);
        }
    }
    None
}

pub struct AudioEngine {
    app: AppHandle,
    db: Arc<Database>,
    is_playing: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU64>,
    eq_enabled: Arc<AtomicBool>,
    eq_bands: Arc<Mutex<[f32; 10]>>,
    eq_version: Arc<AtomicU64>,
    speed_bits: Arc<AtomicU64>,
    reverb_bits: Arc<AtomicU64>,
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
            eq_bands: Arc::new(Mutex::new([0.0; 10])),
            eq_version: Arc::new(AtomicU64::new(1)),
            speed_bits: Arc::new(AtomicU64::new(1.0f64.to_bits())),
            reverb_bits: Arc::new(AtomicU64::new(0.0f64.to_bits())),
            seek_req_ms: Arc::new(Mutex::new(None)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            position_ms: Arc::new(AtomicU64::new(0)),
            duration_ms: Arc::new(AtomicU64::new(0)),
            generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn set_eq(
        &self,
        enabled: bool,
        bands: &[f32],
        speed: Option<f32>,
        reverb_mix: Option<f32>,
    ) {
        self.eq_enabled.store(enabled, Ordering::Relaxed);
        let mut g = self.eq_bands.lock().unwrap();
        if bands.len() == 5 {
            // Map legacy 5-band array onto 10 bands
            for i in 0..5 {
                let v = bands[i].clamp(-12.0, 12.0);
                g[i * 2] = v;
                g[i * 2 + 1] = v;
            }
        } else {
            for i in 0..10 {
                g[i] = bands.get(i).copied().unwrap_or(0.0).clamp(-12.0, 12.0);
            }
        }
        self.eq_version.fetch_add(1, Ordering::Relaxed);
        if let Some(sp) = speed {
            let clamped = (sp.clamp(0.70, 1.35)) as f64;
            self.speed_bits.store(clamped.to_bits(), Ordering::Relaxed);
        }
        if let Some(rv) = reverb_mix {
            let clamped = (rv.clamp(0.0, 1.0)) as f64;
            self.reverb_bits.store(clamped.to_bits(), Ordering::Relaxed);
        }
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

    pub fn position_ms(&self) -> u64 {
        self.position_ms.load(Ordering::Relaxed)
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.stop_flag.store(true, Ordering::SeqCst);
        self.is_playing.store(false, Ordering::SeqCst);
    }

    pub fn play_bytes(
        &self,
        bytes: Arc<[u8]>,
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
        let speed_bits = self.speed_bits.clone();
        let reverb_bits = self.reverb_bits.clone();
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
                is_playing.clone(),
                volume_bits,
                eq_enabled,
                eq_bands,
                eq_version,
                speed_bits,
                reverb_bits,
                seek_req,
                position_ms,
                duration_ms,
                generation.clone(),
            ) {
                eprintln!("[Volna Audio] Playback error: {e}");
                if generation.load(Ordering::SeqCst) == gen {
                    is_playing.store(false, Ordering::SeqCst);
                    let _ = app.emit_to("main", "audio-error", e.to_string());
                }
            }
        });

        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn run_playback_thread(
    bytes: Arc<[u8]>,
    codec_hint: Option<String>,
    my_gen: u64,
    app: AppHandle,
    db: Arc<Database>,
    is_playing: Arc<AtomicBool>,
    volume_bits: Arc<AtomicU64>,
    eq_enabled: Arc<AtomicBool>,
    eq_bands: Arc<Mutex<[f32; 10]>>,
    eq_version: Arc<AtomicU64>,
    speed_bits: Arc<AtomicU64>,
    reverb_bits: Arc<AtomicU64>,
    seek_req: Arc<Mutex<Option<u64>>>,
    position_ms: Arc<AtomicU64>,
    duration_ms: Arc<AtomicU64>,
    generation: Arc<AtomicU64>,
) -> Result<()> {
    let probed = open_probed_format(bytes, codec_hint.as_deref())?;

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
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let hann: Vec<f32> = (0..FFT_SIZE)
        .map(|i| 0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos()))
        .collect();
    let mut resume_ms: Option<u64> = None;

    'device_loop: loop {
        if generation.load(Ordering::SeqCst) != my_gen {
            break 'device_loop;
        }
        if let Some(ms) = resume_ms.take() {
            *seek_req.lock().unwrap() = Some(ms);
        }
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow!("No audio output device"))?;
        let initial_dev_name = device.name().unwrap_or_default();
        let default_cfg = device.default_output_config()?;
    let out_sr = default_cfg.sample_rate().0;
    let out_ch = (default_cfg.channels() as usize).max(1);
    let config: cpal::StreamConfig = default_cfg.into();

    let rb = HeapRb::<[f32; 2]>::new(RING_CAPACITY / 2);
    let (mut prod, mut cons) = rb.split();

    let fft_ring = Arc::new(Mutex::new(vec![0.0f32; FFT_SIZE]));
    let fft_ring_cb = fft_ring.clone();
    let is_playing_cb = is_playing.clone();
    let volume_cb = volume_bits.clone();
    let played_frames = Arc::new(AtomicU64::new(0));
    let played_frames_cb = played_frames.clone();
    let last_cb_frames = Arc::new(AtomicU64::new(0));
    let last_cb_frames_cb = last_cb_frames.clone();
    let flush_ring = Arc::new(AtomicBool::new(false));
    let flush_ring_cb = flush_ring.clone();
    let speed_bits_cb = speed_bits.clone();
    let reverb_bits_cb = reverb_bits.clone();
    let eq_enabled_cb = eq_enabled.clone();
    let eq_bands_cb = eq_bands.clone();
    let eq_version_cb = eq_version.clone();
    let mut biquads = [BiquadBand::default(); 10];
    let mut reverb = StereoReverb::new(out_sr);
    let mut local_eq_ver = 0u64;
    let mut played_frac = 0.0f64;
    let mut mono_samples = Vec::with_capacity(4096);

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
            let eq_on = eq_enabled_cb.load(Ordering::Relaxed);
            if eq_on {
                let ver = eq_version_cb.load(Ordering::Relaxed);
                if ver != local_eq_ver {
                    if let Ok(g) = eq_bands_cb.try_lock() {
                        for (i, b) in biquads.iter_mut().enumerate() {
                            b.update_peaking(EQ_FREQS[i], out_sr as f32, g[i]);
                        }
                        local_eq_ver = ver;
                    }
                }
            }
            let vol = f64::from_bits(volume_cb.load(Ordering::Relaxed)) as f32;
            let rev_mix = (f64::from_bits(reverb_bits_cb.load(Ordering::Relaxed)) as f32).clamp(0.0, 1.0);
            let sp_cb = f64::from_bits(speed_bits_cb.load(Ordering::Relaxed)).clamp(0.70, 1.35);
            let frame_count = data.len() / out_ch;
            last_cb_frames_cb.store(frame_count as u64, Ordering::Relaxed);
            mono_samples.clear();
            if mono_samples.capacity() < frame_count {
                mono_samples.reserve(frame_count - mono_samples.capacity());
            }
            let mut actual_popped: u64 = 0;
            for chunk in data.chunks_mut(out_ch) {
                let (mut l, mut r) = match cons.try_pop() {
                    Some([lv, rv]) => {
                        actual_popped += 1;
                        (lv * vol, rv * vol)
                    }
                    None => (0.0, 0.0),
                };
                if eq_on {
                    for b in biquads.iter_mut() {
                        (l, r) = b.process(l, r);
                    }
                    l = l.clamp(-1.0, 1.0);
                    r = r.clamp(-1.0, 1.0);
                }
                if rev_mix > 0.005 {
                    (l, r) = reverb.process(l, r, rev_mix);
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
                played_frac += (actual_popped as f64) * sp_cb;
                let whole = played_frac as u64;
                if whole > 0 {
                    played_frac -= whole as f64;
                    played_frames_cb.fetch_add(whole, Ordering::Relaxed);
                }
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

    let mut last_emit = Instant::now();
    let mut last_stats_flush = Instant::now();
    let mut last_dev_check = Instant::now();
    let mut bass_avg = 0.0f32;
    let mut decode_eof = false;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let ratio = src_sr as f64 / out_sr as f64;
    let mut resample_pos = 0.0f64;
    let mut prev_l = 0.0f32;
    let mut prev_r = 0.0f32;
    let mut stream_started = false;
    let prefill_target = (out_sr as usize / 16).min(4096);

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
                if stream_started && is_playing.load(Ordering::Relaxed) {
                    let wait_t = Instant::now();
                    while flush_ring.load(Ordering::SeqCst)
                        && wait_t.elapsed() < Duration::from_millis(45)
                        && generation.load(Ordering::SeqCst) == my_gen
                    {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                } else {
                    flush_ring.store(false, Ordering::SeqCst);
                }
                let actual_sec = if let Some(tb) = codec_params.time_base {
                    let t = tb.calc_time(seeked.actual_ts);
                    t.seconds as f64 + t.frac
                } else {
                    secs
                };
                let target_frame = (actual_sec.max(0.0) * out_sr as f64) as u64;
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
                        let speed_now = f64::from_bits(speed_bits.load(Ordering::Relaxed)).clamp(0.70, 1.35);
                        if src_sr == out_sr && (speed_now - 1.0).abs() <= 0.002 {
                            if channels == 1 {
                                for &s in samples {
                                    let _ = prod.try_push([s, s]);
                                }
                            } else {
                                for frame in samples.chunks(channels) {
                                    let _ = prod.try_push([
                                        frame[0],
                                        frame.get(1).copied().unwrap_or(frame[0]),
                                    ]);
                                }
                            }
                        } else {
                            let eff_ratio = ratio * speed_now;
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
                                    let _ = prod.try_push([
                                        l0 + (l1 - l0) * frac,
                                        r0 + (r1 - r0) * frac,
                                    ]);
                                    resample_pos += eff_ratio;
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

        // Emit ~30Hz telemetry only when playing AND main window is visible/unminimized.
        // Sending 60Hz broadcast events while hidden/minimized piles up ExecuteScript jobs
        // inside WebView2 on Windows 10 and leaks gigabytes of RAM.
        let playing_now = is_playing.load(Ordering::Relaxed);
        if playing_now && last_emit.elapsed() >= Duration::from_millis(33) {
            last_emit = Instant::now();
            let raw_pos_sec = played_frames.load(Ordering::Relaxed) as f64 / out_sr as f64;
            let cb_frames = last_cb_frames.load(Ordering::Relaxed);
            let latency_sec = if cb_frames > 0 {
                (cb_frames as f64 / out_sr as f64 + 0.014).min(0.06)
            } else {
                0.0
            };
            let pos_sec = (raw_pos_sec - latency_sec).max(0.0);
            let dur_sec = duration_ms.load(Ordering::Relaxed) as f64 / 1000.0;
            position_ms.store((pos_sec * 1000.0) as u64, Ordering::Relaxed);

            let main_visible = app
                .get_webview_window("main")
                .map(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
                .unwrap_or(false);

            if main_visible {
                let (bass, mid, high, beat_impulse, spectrum) =
                    compute_fft(&fft_ring, &fft, &hann, out_sr, &mut bass_avg);

                let _ = app.emit_to(
                    "main",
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
        }

        // Flush listening seconds every 10s
        if playing_now && last_stats_flush.elapsed() >= Duration::from_secs(10) {
            last_stats_flush = Instant::now();
            let _ = db.add_listening_seconds(10);
        }

        if last_dev_check.elapsed() >= Duration::from_millis(1200) {
            last_dev_check = Instant::now();
            let cur_dev_name = host
                .default_output_device()
                .and_then(|d| d.name().ok())
                .unwrap_or_default();
            if !cur_dev_name.is_empty() && cur_dev_name != initial_dev_name {
                let cur_ms = position_ms.load(Ordering::Relaxed);
                resume_ms = Some(cur_ms);
                drop(stream);
                continue 'device_loop;
            }
        }

        if decode_eof && prod.is_empty() {
            if generation.load(Ordering::SeqCst) == my_gen {
                let _ = app.emit_to("main", "track-ended", ());
            }
            break 'device_loop;
        }

        std::thread::sleep(Duration::from_millis(8));
    }

    if generation.load(Ordering::SeqCst) == my_gen {
        break 'device_loop;
    }
    break 'device_loop;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_magic_bytes_detects_containers() {
        assert_eq!(sniff_audio_ext(b"fLaC\x00\x00\x00\x22"), Some("flac"));
        assert_eq!(sniff_audio_ext(b"OggS\x00\x02"), Some("ogg"));
        assert_eq!(sniff_audio_ext(b"RIFF\x24\x00\x00\x00WAVE"), Some("wav"));
        assert_eq!(sniff_audio_ext(b"ID3\x04\x00"), Some("mp3"));
        assert_eq!(sniff_audio_ext(b"\x00\x00\x00\x18ftypmp42\x00\x00"), Some("m4a"));
        assert_eq!(sniff_audio_ext(b"\xFF\xF1\x50\x80"), Some("aac"));
        assert_eq!(sniff_audio_ext(b"\xFF\xFB\x90\x00"), Some("mp3"));
    }

    #[test]
    fn rejects_non_audio_payloads() {
        assert!(is_non_audio_payload(b"short"));
        let mut html = b"<!DOCTYPE html><html>Error</html>".to_vec();
        html.resize(1024, b' ');
        assert!(is_non_audio_payload(&html));
        let mut m3u = b"#EXTM3U\n#EXT-X-VERSION:3".to_vec();
        m3u.resize(1024, b' ');
        assert!(is_non_audio_payload(&m3u));
        assert!(!probe_playable(&html, Some("mp3")));
    }
}
