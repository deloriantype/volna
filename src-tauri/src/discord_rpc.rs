use crate::models::{Track, TrackSource};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const DISCORD_APP_ID: &str = "1584795713475317862";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcConfig {
    pub enabled: bool,
    pub show_button: bool,
    pub hide_on_pause: bool,
    pub client_id: String,
}

impl Default for RpcConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            show_button: true,
            hide_on_pause: true,
            client_id: DISCORD_APP_ID.to_string(),
        }
    }
}

impl RpcConfig {
    pub fn from_addons(addons: &Value) -> Self {
        let mut cfg = Self::default();
        if let Some(obj) = addons.get("discord_rpc").and_then(|v| v.as_object()) {
            if let Some(b) = obj.get("enabled").and_then(|v| v.as_bool()) {
                cfg.enabled = b;
            }
            if let Some(b) = obj.get("showButton").and_then(|v| v.as_bool()) {
                cfg.show_button = b;
            }
            if let Some(b) = obj.get("hideOnPause").and_then(|v| v.as_bool()) {
                cfg.hide_on_pause = b;
            }
            if let Some(s) = obj.get("clientId").and_then(|v| v.as_str()) {
                let trimmed = s.trim();
                if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
                    cfg.client_id = trimmed.to_string();
                }
            }
        }
        cfg
    }
}

enum RpcMsg {
    SetConfig(RpcConfig),
    SetTrack {
        track: Track,
        pos_sec: f64,
        playing: bool,
    },
    SetPaused(bool),
    Seek(f64),
    SetJam(Option<String>),
    Clear,
}

pub struct DiscordRpc {
    tx: Sender<RpcMsg>,
}

impl DiscordRpc {
    pub fn new(initial_cfg: RpcConfig) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("volna-discord-rpc".into())
            .spawn(move || rpc_worker(initial_cfg, rx))
            .ok();
        Self { tx }
    }

    pub fn update_config(&self, cfg: RpcConfig) {
        let _ = self.tx.send(RpcMsg::SetConfig(cfg));
    }

    pub fn set_track(&self, track: &Track, pos_sec: f64, playing: bool) {
        let _ = self.tx.send(RpcMsg::SetTrack {
            track: track.clone(),
            pos_sec: pos_sec.max(0.0),
            playing,
        });
    }

    pub fn set_paused(&self, paused: bool) {
        let _ = self.tx.send(RpcMsg::SetPaused(paused));
    }

    pub fn seek(&self, pos_sec: f64) {
        let _ = self.tx.send(RpcMsg::Seek(pos_sec.max(0.0)));
    }

    pub fn set_jam_url(&self, url: Option<String>) {
        let clean = url.and_then(|u| {
            let t = u.trim().to_string();
            if t.starts_with("https://") || t.starts_with("http://") {
                Some(t)
            } else {
                None
            }
        });
        let _ = self.tx.send(RpcMsg::SetJam(clean));
    }

    pub fn clear(&self) {
        let _ = self.tx.send(RpcMsg::Clear);
    }
}

trait IpcStream: Read + Write + Send {}
impl<T: Read + Write + Send> IpcStream for T {}

fn connect_discord_ipc() -> Option<Box<dyn IpcStream>> {
    #[cfg(target_os = "windows")]
    {
        use std::fs::OpenOptions;
        for i in 0..10 {
            let path = format!(r"\\.\pipe\discord-ipc-{i}");
            if let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) {
                return Some(Box::new(file));
            }
        }
        None
    }

    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        use std::time::Duration;
        let dirs = [
            std::env::var("XDG_RUNTIME_DIR").ok(),
            std::env::var("TMPDIR").ok(),
            std::env::var("TMP").ok(),
            std::env::var("TEMP").ok(),
            Some("/tmp".to_string()),
        ];
        for dir in dirs.into_iter().flatten() {
            let base = dir.trim_end_matches('/');
            for i in 0..10 {
                let path = format!("{base}/discord-ipc-{i}");
                if let Ok(stream) = UnixStream::connect(&path) {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
                    return Some(Box::new(stream));
                }
            }
        }
        None
    }
}

pub fn encode_ipc_frame(opcode: u32, payload: &Value) -> Vec<u8> {
    let body = serde_json::to_vec(payload).unwrap_or_default();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

fn send_frame(stream: &mut dyn IpcStream, opcode: u32, payload: &Value) -> std::io::Result<()> {
    let frame = encode_ipc_frame(opcode, payload);
    stream.write_all(&frame)?;
    stream.flush()?;
    // Drain response header + payload best-effort so the pipe buffer never stalls
    let mut hdr = [0u8; 8];
    if stream.read_exact(&mut hdr).is_ok() {
        let len = u32::from_le_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]) as usize;
        if len > 0 && len <= 65536 {
            let mut sink = vec![0u8; len];
            let _ = stream.read_exact(&mut sink);
        }
    }
    Ok(())
}

fn clamp_discord_str(s: &str, fallback: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    let base = if trimmed.is_empty() { fallback } else { trimmed };
    let mut out: String = base.chars().take(max_chars).collect();
    if out.chars().count() < 2 {
        out.push(' ');
    }
    out
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn build_track_url(track: &Track) -> Option<String> {
    match track.source {
        TrackSource::Yandex => {
            let clean_id = track.id.strip_prefix("ym:").unwrap_or(&track.id).trim();
            if clean_id.is_empty() {
                return None;
            }
            if let Some(alb) = track.album.as_ref().filter(|a| !a.id.trim().is_empty()) {
                Some(format!("https://music.yandex.ru/album/{}/track/{clean_id}", alb.id.trim()))
            } else {
                Some(format!("https://music.yandex.ru/track/{clean_id}"))
            }
        }
        TrackSource::Spotify => {
            let s1 = track.id.strip_prefix("sp:").unwrap_or(&track.id);
            let clean_id = s1.strip_prefix("spotify:track:").unwrap_or(s1).trim();
            if clean_id.is_empty() {
                None
            } else {
                Some(format!("https://open.spotify.com/track/{clean_id}"))
            }
        }
        TrackSource::Soundcloud => {
            if let Some(u) = track
                .share_url
                .as_deref()
                .map(str::trim)
                .filter(|s| s.starts_with("https://"))
            {
                return Some(u.to_string());
            }
            let artist = track.artists.first().map(|a| a.name.as_str()).unwrap_or("");
            let q = format!("{artist} {}", track.title).trim().to_string();
            if q.is_empty() {
                None
            } else {
                Some(format!("https://soundcloud.com/search?q={}", percent_encode(&q)))
            }
        }
        TrackSource::Youtube => {
            let vid = track.id.strip_prefix("yt:").unwrap_or(&track.id).trim();
            if vid.is_empty() { None } else { Some(format!("https://music.youtube.com/watch?v={vid}")) }
        }
        TrackSource::Vk => track.share_url.clone(),
    }
}

pub fn build_activity_payload(
    track: &Track,
    pos_sec: f64,
    playing: bool,
    cfg: &RpcConfig,
    now_unix: u64,
    jam_url: Option<&str>,
) -> Value {
    let details = clamp_discord_str(&track.title, "Volna", 128);
    let artists_joined = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let state = clamp_discord_str(&artists_joined, "Неизвестный исполнитель", 128);

    let source_label = match track.source {
        TrackSource::Yandex => "Яндекс Музыка",
        TrackSource::Spotify => "Spotify",
        TrackSource::Soundcloud => "SoundCloud",
        TrackSource::Youtube => "YouTube Music",
        TrackSource::Vk => "VK Музыка",
    };
    let large_text = track
        .album
        .as_ref()
        .map(|a| a.title.trim())
        .filter(|t| !t.is_empty())
        .map(|t| clamp_discord_str(&format!("{t} • Volna"), "Volna", 128))
        .unwrap_or_else(|| clamp_discord_str(&format!("{source_label} • Volna"), "Volna", 128));

    let large_image = track
        .cover_url
        .as_deref()
        .map(str::trim)
        .filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .unwrap_or("volna");

    let mut activity = json!({
        "type": 2,
        "details": details,
        "state": state,
        "assets": {
            "large_image": large_image,
            "large_text": large_text,
        }
    });

    if playing && track.duration_ms > 0 {
        let dur_sec = (track.duration_ms / 1000).max(1);
        let clamped_pos = (pos_sec.max(0.0) as u64).min(dur_sec);
        let start = now_unix.saturating_sub(clamped_pos);
        let end = start + dur_sec;
        activity["timestamps"] = json!({
            "start": start,
            "end": end,
        });
    }

    let mut buttons: Vec<Value> = Vec::new();
    if let Some(ju) = jam_url.map(str::trim).filter(|s| s.starts_with("https://")) {
        buttons.push(json!({
            "label": "Подключиться к Jam",
            "url": ju,
        }));
    }
    if cfg.show_button {
        if let Some(url) = build_track_url(track) {
            buttons.push(json!({
                "label": "Открыть трек",
                "url": url,
            }));
        } else {
            buttons.push(json!({
                "label": "Открыть в Volna",
                "url": "https://volnamusic.online",
            }));
        }
    }
    if !buttons.is_empty() {
        activity["buttons"] = Value::Array(buttons);
    }

    activity
}

fn send_set_activity(
    stream: &mut Option<Box<dyn IpcStream>>,
    client_id: &str,
    activity: Option<Value>,
) {
    if stream.is_none() {
        let Some(mut s) = connect_discord_ipc() else {
            return;
        };
        let handshake = json!({
            "v": 1,
            "client_id": client_id,
        });
        if send_frame(&mut *s, 0, &handshake).is_err() {
            return;
        }
        *stream = Some(s);
    }

    let pid = std::process::id();
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos().to_string())
        .unwrap_or_else(|_| "1".into());
    let args = match activity {
        Some(act) => json!({ "pid": pid, "activity": act }),
        None => json!({ "pid": pid }),
    };
    let cmd = json!({
        "cmd": "SET_ACTIVITY",
        "args": args,
        "nonce": nonce,
    });

    if let Some(s) = stream.as_mut() {
        if send_frame(&mut **s, 1, &cmd).is_err() {
            *stream = None;
            // One reconnect attempt if Discord was restarted
            if let Some(mut fresh) = connect_discord_ipc() {
                let handshake = json!({ "v": 1, "client_id": client_id });
                if send_frame(&mut *fresh, 0, &handshake).is_ok()
                    && send_frame(&mut *fresh, 1, &cmd).is_ok()
                {
                    *stream = Some(fresh);
                }
            }
        }
    }
}

fn rpc_worker(initial_cfg: RpcConfig, rx: Receiver<RpcMsg>) {
    let mut cfg = initial_cfg;
    let mut stream: Option<Box<dyn IpcStream>> = None;
    let mut cur_track: Option<Track> = None;
    let mut pos_sec: f64 = 0.0;
    let mut playing = false;
    let mut jam_url: Option<String> = None;
    let mut updated_at = Instant::now();

    let push_state = |cfg: &RpcConfig,
                      stream: &mut Option<Box<dyn IpcStream>>,
                      cur_track: &Option<Track>,
                      pos_sec: f64,
                      playing: bool,
                      jam_url: &Option<String>| {
        if !cfg.enabled {
            if stream.is_some() {
                send_set_activity(stream, &cfg.client_id, None);
                *stream = None;
            }
            return;
        }
        let Some(t) = cur_track else {
            if stream.is_some() {
                send_set_activity(stream, &cfg.client_id, None);
            }
            return;
        };
        if !playing && cfg.hide_on_pause {
            if stream.is_some() {
                send_set_activity(stream, &cfg.client_id, None);
            }
            return;
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let act = build_activity_payload(t, pos_sec, playing, cfg, now_unix, jam_url.as_deref());
        send_set_activity(stream, &cfg.client_id, Some(act));
    };

    while let Ok(msg) = rx.recv() {
        match msg {
            RpcMsg::SetConfig(next) => {
                let id_changed = next.client_id != cfg.client_id;
                cfg = next;
                if id_changed {
                    stream = None;
                }
                let eff_pos = if playing {
                    pos_sec + updated_at.elapsed().as_secs_f64()
                } else {
                    pos_sec
                };
                push_state(&cfg, &mut stream, &cur_track, eff_pos, playing, &jam_url);
            }
            RpcMsg::SetTrack {
                track,
                pos_sec: p,
                playing: pl,
            } => {
                cur_track = Some(track);
                pos_sec = p;
                playing = pl;
                updated_at = Instant::now();
                push_state(&cfg, &mut stream, &cur_track, pos_sec, playing, &jam_url);
            }
            RpcMsg::SetPaused(paused) => {
                if paused && playing {
                    pos_sec += updated_at.elapsed().as_secs_f64();
                    playing = false;
                } else if !paused && !playing {
                    playing = true;
                }
                updated_at = Instant::now();
                push_state(&cfg, &mut stream, &cur_track, pos_sec, playing, &jam_url);
            }
            RpcMsg::Seek(p) => {
                pos_sec = p;
                updated_at = Instant::now();
                push_state(&cfg, &mut stream, &cur_track, pos_sec, playing, &jam_url);
            }
            RpcMsg::SetJam(url) => {
                jam_url = url;
                let eff_pos = if playing {
                    pos_sec + updated_at.elapsed().as_secs_f64()
                } else {
                    pos_sec
                };
                push_state(&cfg, &mut stream, &cur_track, eff_pos, playing, &jam_url);
            }
            RpcMsg::Clear => {
                cur_track = None;
                playing = false;
                pos_sec = 0.0;
                if stream.is_some() {
                    send_set_activity(&mut stream, &cfg.client_id, None);
                    stream = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Album, Artist};

    fn sample_track(source: TrackSource, id: &str) -> Track {
        Track {
            id: id.into(),
            source,
            title: "Test Song".into(),
            version: None,
            artists: vec![Artist {
                id: "1".into(),
                name: "Artist".into(),
                cover_url: None,
            }],
            album: Some(Album {
                id: "99".into(),
                title: "Album".into(),
                artist_name: None,
                year: None,
                release_date: None,
                genre: None,
                cover_url: None,
                label: None,
            }),
            cover_url: Some("https://avatars.yandex.net/get-music-content/1/2/1000x1000".into()),
            duration_ms: 180_000,
            explicit: false,
            available: true,
            bitrate: None,
            codec: None,
            stream_url: None,
            background_video_url: None,
            share_url: Some("https://soundcloud.com/artist/test".into()),
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        }
    }

    #[test]
    fn build_track_url_formats_all_sources() {
        assert_eq!(
            build_track_url(&sample_track(TrackSource::Yandex, "12345")).as_deref(),
            Some("https://music.yandex.ru/album/99/track/12345")
        );
        assert_eq!(
            build_track_url(&sample_track(TrackSource::Spotify, "sp:abc123")).as_deref(),
            Some("https://open.spotify.com/track/abc123")
        );
        assert_eq!(
            build_track_url(&sample_track(TrackSource::Soundcloud, "sc:42")).as_deref(),
            Some("https://soundcloud.com/artist/test")
        );
    }

    #[test]
    fn build_activity_payload_sets_listening_type_and_timestamps() {
        let t = sample_track(TrackSource::Yandex, "12345");
        let cfg = RpcConfig::default();
        let act = build_activity_payload(&t, 30.0, true, &cfg, 1_700_000_030, None);
        assert_eq!(act["type"], 2);
        assert_eq!(act["details"], "Test Song");
        assert_eq!(act["state"], "Artist");
        assert_eq!(act["timestamps"]["start"], 1_700_000_000);
        assert_eq!(act["timestamps"]["end"], 1_700_000_180);
        assert_eq!(
            act["buttons"][0]["url"],
            "https://music.yandex.ru/album/99/track/12345"
        );
    }

    #[test]
    fn build_activity_payload_includes_jam_and_track_buttons() {
        let mut t = sample_track(TrackSource::Soundcloud, "sc:42");
        t.share_url = None;
        let cfg = RpcConfig::default();
        let act = build_activity_payload(
            &t,
            10.0,
            true,
            &cfg,
            1_700_000_010,
            Some("https://volna-cloud.kyuispanec.workers.dev/j/ABC123"),
        );
        let btns = act["buttons"].as_array().expect("buttons array");
        assert_eq!(btns.len(), 2);
        assert_eq!(btns[0]["label"], "Подключиться к Jam");
        assert_eq!(btns[0]["url"], "https://volna-cloud.kyuispanec.workers.dev/j/ABC123");
        assert_eq!(btns[1]["label"], "Открыть трек");
        assert!(btns[1]["url"].as_str().unwrap().starts_with("https://soundcloud.com/search?q="));
    }

    #[test]
    fn encode_ipc_frame_writes_little_endian_header() {
        let frame = encode_ipc_frame(0, &json!({"v": 1}));
        assert_eq!(&frame[0..4], &0u32.to_le_bytes());
        let len = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
        assert_eq!(len, frame.len() - 8);
    }
}
