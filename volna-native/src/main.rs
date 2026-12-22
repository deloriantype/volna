#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src-tauri/src/cover.rs"]
mod cover;
#[path = "../../src-tauri/src/db.rs"]
mod db;
#[path = "../../src-tauri/src/discord_rpc.rs"]
mod discord_rpc;
#[path = "../../src-tauri/src/dpi_proxy.rs"]
mod dpi_proxy;
#[path = "../../src-tauri/src/fckcensor.rs"]
mod fckcensor;
#[path = "../../src-tauri/src/matching.rs"]
mod matching;
#[path = "../../src-tauri/src/models.rs"]
mod models;
#[path = "../../src-tauri/src/slopless.rs"]
mod slopless;
#[path = "../../src-tauri/src/soundcloud.rs"]
mod soundcloud;
#[path = "../../src-tauri/src/spotify.rs"]
mod spotify;
#[path = "../../src-tauri/src/web_token.rs"]
mod web_token;
#[path = "../../src-tauri/src/windivert_dpi.rs"]
mod windivert_dpi;
#[path = "../../src-tauri/src/yandex.rs"]
mod yandex;
#[path = "../../src-tauri/src/youtube.rs"]
mod youtube;

mod audio_native;
pub mod audio {
    pub use crate::audio_native::probe_playable;
}

use audio_native::NativeAudio;
use db::Database;
use discord_rpc::{DiscordRpc, RpcConfig};
use dpi_proxy::{DpiConfig, DpiProxy, DpiStrategy};
use fckcensor::FckCensorEngine;
use models::{AppSettings, Track, TrackSource};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

slint::include_modules!();

struct CoreState {
    db: Arc<Database>,
    settings: Mutex<AppSettings>,
    ym_client: reqwest::Client,
    sc_client: Mutex<reqwest::Client>,
    sp_client: Mutex<reqwest::Client>,
    dpi_proxy: Arc<DpiProxy>,
    fckcensor: Arc<FckCensorEngine>,
    audio: Arc<NativeAudio>,
    discord_rpc: Arc<DiscordRpc>,
    uid: Mutex<Option<i64>>,
    sc_uid: Mutex<Option<u64>>,
    tracks: Mutex<Vec<Track>>,
    current_idx: Mutex<Option<usize>>,
    play_seq: AtomicU64,
}

fn format_dur(ms: u64) -> String {
    let sec = ms / 1000;
    format!("{}:{:02}", sec / 60, sec % 60)
}

fn format_sec(sec: f64) -> String {
    let s = sec.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn src_badge(s: &TrackSource) -> &'static str {
    match s {
        TrackSource::Yandex => "YM",
        TrackSource::Spotify => "SP",
        TrackSource::Soundcloud => "SC",
    }
}

fn to_slint_tracks(list: &[Track]) -> ModelRc<TrackItem> {
    let items: Vec<TrackItem> = list
        .iter()
        .enumerate()
        .map(|(i, t)| TrackItem {
            index_label: SharedString::from(format!("{}", i + 1)),
            title: SharedString::from(t.title.as_str()),
            artist: SharedString::from(
                t.artists
                    .iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            ),
            source: SharedString::from(src_badge(&t.source)),
            duration: SharedString::from(format_dur(t.duration_ms)),
            available: t.available,
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

async fn ensure_ym_uid(core: &CoreState, token: &str) -> Option<i64> {
    if let Some(id) = *core.uid.lock().unwrap() {
        return Some(id);
    }
    if token.trim().is_empty() {
        return None;
    }
    if let Ok(info) = yandex::verify_token(&core.ym_client, token).await {
        *core.uid.lock().unwrap() = Some(info.uid);
        return Some(info.uid);
    }
    None
}

async fn load_tab_tracks(core: &Arc<CoreState>, tab: &str) -> Result<Vec<Track>, String> {
    let settings = core.settings.lock().unwrap().clone();
    let sc_c = core.sc_client.lock().unwrap().clone();
    let sp_c = core.sp_client.lock().unwrap().clone();

    let mut list = match tab {
        "liked_ym" => {
            let uid = ensure_ym_uid(core, &settings.yandex_token)
                .await
                .ok_or_else(|| "Войдите в Яндекс Музыку в настройках".to_string())?;
            yandex::get_liked_tracks(&core.ym_client, &settings.yandex_token, uid)
                .await
                .map_err(|e| e.to_string())?
        }
        "liked_sc" => {
            if settings.soundcloud_oauth_token.trim().is_empty() {
                return Err("Войдите в SoundCloud".into());
            }
            let cid = if settings.soundcloud_client_id.trim().is_empty() {
                soundcloud::discover_client_id(&sc_c)
                    .await
                    .unwrap_or_default()
            } else {
                settings.soundcloud_client_id.clone()
            };
            let cached_sc_uid = *core.sc_uid.lock().unwrap();
            let uid = match cached_sc_uid {
                Some(u) => u,
                None => {
                    let info =
                        soundcloud::verify_token(&sc_c, &cid, &settings.soundcloud_oauth_token)
                            .await
                            .map_err(|e| e.to_string())?;
                    *core.sc_uid.lock().unwrap() = Some(info.id);
                    info.id
                }
            };
            soundcloud::get_liked_tracks(&sc_c, &cid, &settings.soundcloud_oauth_token, uid)
                .await
                .map_err(|e| e.to_string())?
        }
        "liked_sp" => {
            if settings.spotify_access_token.trim().is_empty() {
                return Err("Нет активного токена Spotify".into());
            }
            spotify::get_liked_tracks(&sp_c, &settings.spotify_access_token)
                .await
                .map_err(|e| e.to_string())?
        }
        _ => {
            // "wave"
            if !settings.yandex_token.is_empty() {
                yandex::get_wave_tracks(&core.ym_client, &settings.yandex_token, None, None)
                    .await
                    .map(|(v, _)| v)
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        }
    };

    if settings.fckcensor_enabled {
        for t in list.iter_mut() {
            if t.source == TrackSource::Yandex {
                core.fckcensor.apply_to_track(t);
            }
        }
    }
    Ok(list)
}

async fn resolve_and_play(core: Arc<CoreState>, idx: usize, ui_weak: slint::Weak<VolnaApp>) {
    let mut track = {
        let guard = core.tracks.lock().unwrap();
        let Some(t) = guard.get(idx).cloned() else {
            return;
        };
        t
    };
    let seq = core.play_seq.fetch_add(1, Ordering::SeqCst) + 1;
    *core.current_idx.lock().unwrap() = Some(idx);

    let title_s = track.title.clone();
    let artist_s = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let src_s = src_badge(&track.source).to_string();
    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
        ui.set_active_track_index(idx as i32);
        ui.set_current_title(title_s.into());
        ui.set_current_artist(artist_s.into());
        ui.set_current_source(src_s.into());
        ui.set_is_loading(true);
        ui.set_status_text("Загрузка аудио...".into());
    });

    let settings = core.settings.lock().unwrap().clone();
    let sc_c = core.sc_client.lock().unwrap().clone();

    let res: Result<(Vec<u8>, Option<String>), String> = match track.source {
        TrackSource::Yandex => {
            if let Some(ov) = core
                .fckcensor
                .get_audio_replacement(&track.id)
                .filter(|_| settings.fckcensor_enabled)
            {
                match core.ym_client.get(&ov).send().await {
                    Ok(r) if r.status().is_success() => r
                        .bytes()
                        .await
                        .map(|b| (b.to_vec(), None))
                        .map_err(|e| e.to_string()),
                    _ => Err("Не удалось скачать FckCensor аудио".into()),
                }
            } else {
                match yandex::get_stream_url_ex(
                    &core.ym_client,
                    &settings.yandex_token,
                    &track.id,
                    &settings.audio_quality,
                )
                .await
                {
                    Ok((url, _, codec, _)) => match core.ym_client.get(&url).send().await {
                        Ok(r) if r.status().is_success() => r
                            .bytes()
                            .await
                            .map(|b| (b.to_vec(), Some(codec)))
                            .map_err(|e| e.to_string()),
                        Ok(r) => Err(format!("HTTP {}", r.status())),
                        Err(e) => Err(e.to_string()),
                    },
                    Err(e) => Err(e.to_string()),
                }
            }
        }
        TrackSource::Soundcloud => {
            let cid = if settings.soundcloud_client_id.trim().is_empty() {
                soundcloud::discover_client_id(&sc_c)
                    .await
                    .unwrap_or_default()
            } else {
                settings.soundcloud_client_id.clone()
            };
            soundcloud::fetch_track_audio_bytes_with_fallback(
                &sc_c,
                None,
                &cid,
                &settings.soundcloud_oauth_token,
                &track.id,
                track.stream_url.as_deref(),
            )
            .await
            .map(|(b, c)| (b, Some(c)))
            .map_err(|e| e.to_string())
        }
        TrackSource::Spotify => {
            let artist_q = track
                .artists
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_default();
            let q = format!("{artist_q} {}", track.title).trim().to_string();
            let mut out: Option<(Vec<u8>, Option<String>)> = None;
            if !settings.yandex_token.is_empty() {
                if let Ok(found) =
                    yandex::search(&core.ym_client, &settings.yandex_token, &q).await
                {
                    if let Some(best) =
                        matching::pick_best_match(&found, &track.title, &artist_q, track.duration_ms)
                            .and_then(|i| found.get(i))
                    {
                        if let Ok((url, _, codec, false)) = yandex::get_stream_url_ex(
                            &core.ym_client,
                            &settings.yandex_token,
                            &best.id,
                            &settings.audio_quality,
                        )
                        .await
                        {
                            if let Ok(r) = core.ym_client.get(&url).send().await {
                                if let Ok(b) = r.bytes().await {
                                    out = Some((b.to_vec(), Some(codec)));
                                }
                            }
                        }
                    }
                }
            }
            if out.is_none() {
                if let Ok(found) = youtube::search_tracks(&sc_c, &format!("{q} audio")).await {
                    if let Some(best) =
                        matching::pick_best_match(&found, &track.title, &artist_q, track.duration_ms)
                            .and_then(|i| found.get(i))
                    {
                        if let Ok((b, c)) = youtube::fetch_audio_bytes(&sc_c, &best.id).await {
                            out = Some((b, Some(c)));
                        }
                    }
                }
            }
            out.ok_or_else(|| "Не найден поток для трека Spotify".to_string())
        }
    };

    if core.play_seq.load(Ordering::SeqCst) != seq {
        return;
    }

    match res {
        Ok((bytes, codec)) => {
            if let Err(e) = core.audio.play_bytes(bytes, track.duration_ms, codec) {
                let msg = format!("Ошибка декодера: {e}");
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    ui.set_is_loading(false);
                    ui.set_status_text(msg.into());
                });
            } else {
                core.db.record_recent_track(&track);
                core.discord_rpc.set_track(&track, 0.0, true);
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.set_is_loading(false);
                    ui.set_is_playing(true);
                    ui.set_status_text("Играет (Native Slint + Rust Audio)".into());
                });
            }
        }
        Err(err) => {
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                ui.set_is_loading(false);
                ui.set_status_text(err.into());
            });
        }
    }
    let _ = &mut track;
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Runtime::new()?;
    let _rt_guard = rt.enter();

    let db = Arc::new(Database::open().expect("Failed to open SQLite DB"));
    let settings = db.load_settings();

    let mut ym_headers = reqwest::header::HeaderMap::new();
    ym_headers.insert(
        "X-Yandex-Music-Client",
        reqwest::header::HeaderValue::from_static("YandexMusicAndroid/24023621"),
    );
    let ym_client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .user_agent("Yandex-Music-API")
        .default_headers(ym_headers)
        .build()?;

    let dpi_cfg = DpiConfig {
        enabled: settings.dpi_bypass_enabled
            && (cfg!(not(target_os = "windows")) || settings.dpi_mode != "windivert"),
        strategy: DpiStrategy::from_str_lossy(&settings.dpi_strategy),
        use_doh: settings.dpi_use_doh,
    };
    let dpi_proxy = DpiProxy::start(settings.dpi_port, dpi_cfg.clone())
        .or_else(|_| DpiProxy::start(0, dpi_cfg))
        .expect("Failed to start DPI proxy");

    let proxy_url = if settings.dpi_bypass_enabled {
        dpi_proxy.proxy_url()
    } else {
        String::new()
    };
    let sc_client =
        soundcloud::build_soundcloud_client(&proxy_url).unwrap_or_else(|_| reqwest::Client::new());
    let sp_client =
        spotify::build_spotify_client(&proxy_url, "").unwrap_or_else(|_| reqwest::Client::new());

    let fckcensor = Arc::new(FckCensorEngine::new(&db));
    let audio = Arc::new(NativeAudio::new(settings.volume));
    let discord_rpc = Arc::new(DiscordRpc::new(RpcConfig::from_addons(
        &settings.addons_config,
    )));

    let core = Arc::new(CoreState {
        db,
        settings: Mutex::new(settings.clone()),
        ym_client,
        sc_client: Mutex::new(sc_client),
        sp_client: Mutex::new(sp_client),
        dpi_proxy,
        fckcensor,
        audio,
        discord_rpc,
        uid: Mutex::new(None),
        sc_uid: Mutex::new(None),
        tracks: Mutex::new(Vec::new()),
        current_idx: Mutex::new(None),
        play_seq: AtomicU64::new(0),
    });

    let ui = VolnaApp::new()?;
    ui.set_volume(settings.volume);

    // Load initial Wave tracks
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        rt.spawn(async move {
            match load_tab_tracks(&core_c, "wave").await {
                Ok(list) => {
                    let count = list.len();
                    *core_c.tracks.lock().unwrap() = list.clone();
                    let _ = ui_w.upgrade_in_event_loop(move |u| {
                        u.set_tracks(to_slint_tracks(&list));
                        u.set_status_text(format!("Волна: {count} треков").into());
                    });
                }
                Err(e) => {
                    let _ = ui_w.upgrade_in_event_loop(move |u| u.set_status_text(e.into()));
                }
            }
        });
    }

    // Switch tabs
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_switch_tab(move |tab| {
            let tab_s = tab.to_string();
            let title = match tab_s.as_str() {
                "search" => "Поиск",
                "liked_ym" => "Мне нравится (ЯМ)",
                "liked_sc" => "SoundCloud Лайки",
                "liked_sp" => "Spotify Лайки",
                _ => "Моя волна",
            };
            if let Some(u) = ui_w.upgrade() {
                u.set_active_tab(tab.clone());
                u.set_view_title(title.into());
                if tab_s != "search" {
                    u.set_status_text("Загрузка...".into());
                }
            }
            if tab_s == "search" {
                return;
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                match load_tab_tracks(&c2, &tab_s).await {
                    Ok(list) => {
                        let count = list.len();
                        *c2.tracks.lock().unwrap() = list.clone();
                        let _ = w2.upgrade_in_event_loop(move |u| {
                            u.set_tracks(to_slint_tracks(&list));
                            u.set_active_track_index(-1);
                            u.set_status_text(format!("Загружено: {count}").into());
                        });
                    }
                    Err(e) => {
                        let _ = w2.upgrade_in_event_loop(move |u| u.set_status_text(e.into()));
                    }
                }
            });
        });
    }

    // Search
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_run_search(move |q| {
            let query = q.trim().to_string();
            if query.is_empty() {
                return;
            }
            if let Some(u) = ui_w.upgrade() {
                u.set_status_text("Поиск...".into());
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let sc_c = c2.sc_client.lock().unwrap().clone();
                let cid = if s.soundcloud_client_id.trim().is_empty() {
                    soundcloud::discover_client_id(&sc_c)
                        .await
                        .unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                let (ym_r, sc_r) = tokio::join!(
                    yandex::search(&c2.ym_client, &s.yandex_token, &query),
                    soundcloud::search_tracks(&sc_c, &cid, &s.soundcloud_oauth_token, &query)
                );
                let mut merged = Vec::new();
                let ym = ym_r.unwrap_or_default();
                let sc = sc_r.unwrap_or_default();
                for i in 0..ym.len().max(sc.len()) {
                    if let Some(t) = ym.get(i) {
                        merged.push(t.clone());
                    }
                    if let Some(t) = sc.get(i) {
                        merged.push(t.clone());
                    }
                }
                let count = merged.len();
                *c2.tracks.lock().unwrap() = merged.clone();
                let _ = w2.upgrade_in_event_loop(move |u| {
                    u.set_tracks(to_slint_tracks(&merged));
                    u.set_active_track_index(-1);
                    u.set_status_text(format!("Найдено: {count}").into());
                });
            });
        });
    }

    // Play / Transport
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_play_track(move |idx| {
            if idx < 0 {
                return;
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(resolve_and_play(c2, idx as usize, w2));
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_play(move || {
            let playing = core_c.audio.toggle_play();
            core_c.discord_rpc.set_paused(!playing);
            if let Some(u) = ui_w.upgrade() {
                u.set_is_playing(playing);
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_next_track(move || {
            let len = core_c.tracks.lock().unwrap().len();
            if len == 0 {
                return;
            }
            let cur = core_c.current_idx.lock().unwrap().unwrap_or(0);
            let next = (cur + 1) % len;
            handle.spawn(resolve_and_play(core_c.clone(), next, ui_w.clone()));
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_prev_track(move || {
            let len = core_c.tracks.lock().unwrap().len();
            if len == 0 {
                return;
            }
            let cur = core_c.current_idx.lock().unwrap().unwrap_or(0);
            let prev = if cur == 0 { len - 1 } else { cur - 1 };
            handle.spawn(resolve_and_play(core_c.clone(), prev, ui_w.clone()));
        });
    }
    {
        let core_c = core.clone();
        ui.on_seek(move |frac| {
            core_c.audio.seek_fraction(frac);
            let (_, pos, _, _, _) = core_c.audio.snapshot();
            core_c.discord_rpc.seek(pos);
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_set_volume(move |v| {
            let clamped = v.clamp(0.0, 1.0);
            core_c.audio.set_volume(clamped);
            if let Some(u) = ui_w.upgrade() {
                u.set_volume(clamped);
            }
        });
    }

    // 30 Hz telemetry & auto-next timer
    let timer = slint::Timer::default();
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), move || {
            let (playing, pos, dur, bass, finished) = core_c.audio.snapshot();
            if let Some(u) = ui_w.upgrade() {
                u.set_is_playing(playing);
                u.set_progress(if dur > 0.0 { (pos / dur) as f32 } else { 0.0 });
                u.set_time_pos(format_sec(pos).into());
                u.set_time_dur(format_sec(dur).into());
                u.set_bass_pulse(bass);
            }
            if finished {
                let len = core_c.tracks.lock().unwrap().len();
                if len > 0 {
                    let cur = core_c.current_idx.lock().unwrap().unwrap_or(0);
                    let next = (cur + 1) % len;
                    handle.spawn(resolve_and_play(core_c.clone(), next, ui_w.clone()));
                }
            }
        });
    }

    ui.run()?;
    core.discord_rpc.clear();
    Ok(())
}
