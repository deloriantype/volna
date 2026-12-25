#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src-tauri/src/audius.rs"]
mod audius;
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
#[path = "../../src-tauri/src/vkmusic.rs"]
mod vkmusic;
#[path = "../../src-tauri/src/web_token.rs"]
mod web_token;
#[path = "../../src-tauri/src/windivert_dpi.rs"]
mod windivert_dpi;
#[path = "../../src-tauri/src/yandex.rs"]
mod yandex;
#[path = "../../src-tauri/src/youtube.rs"]
mod youtube;
#[path = "../../src-tauri/src/ytmusic.rs"]
mod ytmusic;

mod audio_native;
pub mod audio {
    pub use crate::audio_native::probe_playable;
}

use audio_native::NativeAudio;
use db::Database;
use discord_rpc::{DiscordRpc, RpcConfig};
use dpi_proxy::{DpiConfig, DpiProxy, DpiStrategy};
use fckcensor::FckCensorEngine;
use models::{Album, AppSettings, Artist, LyricsLine, Playlist, Track, TrackSource};
use slint::{Color, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    recent_tracks: Mutex<Vec<Track>>,
    artist_albums: Mutex<Vec<Album>>,
    artist_releases: Mutex<Vec<models::ArtistReleaseCard>>,
    for_you: Mutex<Vec<Playlist>>,
    lyrics: Mutex<Vec<LyricsLine>>,
    liked_ids: Mutex<HashSet<String>>,
    cover_cache: Mutex<HashMap<String, (u32, u32, Vec<u8>)>>,
    current_idx: Mutex<Option<usize>>,
    current_track: Mutex<Option<Track>>,
    current_artist_name: Mutex<String>,
    repeat_mode: Mutex<String>,
    shuffle: AtomicBool,
    play_seq: AtomicU64,
    alt_source_idx: AtomicU64,
    nav_stack: Mutex<Vec<String>>,
}

fn format_dur(ms: u64) -> String {
    let sec = ms / 1000;
    format!("{}:{:02}", sec / 60, sec % 60)
}

fn format_sec(sec: f64) -> String {
    let s = sec.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn format_stats_mins(sec: u64) -> String {
    let mins = sec / 60;
    if mins >= 60 {
        format!("{}ч {}м", mins / 60, mins % 60)
    } else {
        format!("{mins}м")
    }
}

fn src_badge(s: &TrackSource) -> &'static str {
    match s {
        TrackSource::Yandex => "YM",
        TrackSource::Spotify => "SP",
        TrackSource::Soundcloud => "SC",
        TrackSource::Youtube => "YT",
        TrackSource::Vk => "VK",
    }
}

fn src_slug(s: &TrackSource) -> &'static str {
    match s {
        TrackSource::Yandex => "yandex",
        TrackSource::Spotify => "spotify",
        TrackSource::Soundcloud => "soundcloud",
        TrackSource::Youtube => "youtube",
        TrackSource::Vk => "vk",
    }
}

fn img_from_raw(w: u32, h: u32, rgba: &[u8]) -> Image {
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba, w, h);
    Image::from_rgba8(buf)
}

async fn fetch_cover_rgba(core: &CoreState, url: &str) -> Option<(u32, u32, Vec<u8>)> {
    let clean = url.trim();
    if clean.is_empty() {
        return None;
    }
    if let Some(hit) = core.cover_cache.lock().unwrap().get(clean).cloned() {
        return Some(hit);
    }
    let client = if clean.contains("sndcdn.com") {
        core.sc_client.lock().unwrap().clone()
    } else if clean.contains("scdn.co") || clean.contains("dzcdn.net") {
        core.sp_client.lock().unwrap().clone()
    } else {
        core.ym_client.clone()
    };
    let resp = client.get(clean).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let rgba = dyn_img.thumbnail(240, 240).to_rgba8();
    let (w, h) = rgba.dimensions();
    let raw = rgba.into_raw();
    let mut cache = core.cover_cache.lock().unwrap();
    if cache.len() > 220 {
        cache.clear();
    }
    cache.insert(clean.to_string(), (w, h, raw.clone()));
    Some((w, h, raw))
}

fn to_slint_tracks(core: &CoreState, list: &[Track]) -> ModelRc<TrackItem> {
    let liked = core.liked_ids.lock().unwrap();
    let cache = core.cover_cache.lock().unwrap();
    let items: Vec<TrackItem> = list
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let key = format!("{}:{}", src_slug(&t.source), t.id);
            let cov = t
                .cover_url
                .as_deref()
                .and_then(|u| cache.get(u.trim()))
                .map(|(w, h, raw)| img_from_raw(*w, *h, raw));
            TrackItem {
                index_label: SharedString::from(format!("{}", i + 1)),
                title: SharedString::from(t.title.as_str()),
                artist: SharedString::from(
                    t.artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                ),
                album: SharedString::from(
                    t.album.as_ref().map(|a| a.title.as_str()).unwrap_or(""),
                ),
                source: SharedString::from(src_badge(&t.source)),
                duration: SharedString::from(format_dur(t.duration_ms)),
                has_cover: cov.is_some(),
                cover: cov.unwrap_or_default(),
                liked: liked.contains(&key),
                available: t.available,
            }
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn to_slint_artists(list: &[(Artist, &str)], cache: &HashMap<String, (u32, u32, Vec<u8>)>) -> ModelRc<ArtistChip> {
    let items: Vec<ArtistChip> = list
        .iter()
        .map(|(a, src)| {
            let cov = a
                .cover_url
                .as_deref()
                .and_then(|u| cache.get(u.trim()))
                .map(|(w, h, raw)| img_from_raw(*w, *h, raw));
            ArtistChip {
                id: SharedString::from(a.id.as_str()),
                name: SharedString::from(a.name.as_str()),
                source: SharedString::from(*src),
                has_cover: cov.is_some(),
                cover: cov.unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn to_slint_playlists(list: &[Playlist], cache: &HashMap<String, (u32, u32, Vec<u8>)>) -> ModelRc<PlaylistCard> {
    let items: Vec<PlaylistCard> = list
        .iter()
        .map(|p| {
            let cov = p
                .cover_url
                .as_deref()
                .and_then(|u| cache.get(u.trim()))
                .map(|(w, h, raw)| img_from_raw(*w, *h, raw));
            PlaylistCard {
                id: SharedString::from(p.id.as_str()),
                title: SharedString::from(p.title.as_str()),
                subtitle: SharedString::from(format!("{} треков", p.track_count)),
                source: SharedString::from(src_slug(&p.source)),
                has_cover: cov.is_some(),
                cover: cov.unwrap_or_default(),
            }
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

fn to_slint_albums(list: &[Album], cache: &HashMap<String, (u32, u32, Vec<u8>)>) -> ModelRc<AlbumCard> {
    let items: Vec<AlbumCard> = list
        .iter()
        .map(|a| {
            let cov = a
                .cover_url
                .as_deref()
                .and_then(|u| cache.get(u.trim()))
                .map(|(w, h, raw)| img_from_raw(*w, *h, raw));
            AlbumCard {
                id: SharedString::from(a.id.as_str()),
                title: SharedString::from(a.title.as_str()),
                subtitle: SharedString::from(
                    a.year.map(|y| y.to_string()).unwrap_or_default(),
                ),
                has_cover: cov.is_some(),
                cover: cov.unwrap_or_default(),
            }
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

async fn ensure_sc_uid(core: &CoreState, cid: &str, oauth: &str) -> Option<u64> {
    let cached = *core.sc_uid.lock().unwrap();
    if cached.is_some() {
        return cached;
    }
    if oauth.trim().is_empty() {
        return None;
    }
    let sc_c = core.sc_client.lock().unwrap().clone();
    if let Ok(info) = soundcloud::verify_token(&sc_c, cid, oauth).await {
        *core.sc_uid.lock().unwrap() = Some(info.id);
        return Some(info.id);
    }
    None
}

async fn prefetch_covers_for_tracks(core: &Arc<CoreState>, list: &[Track]) {
    let urls: Vec<String> = list
        .iter()
        .take(32)
        .filter_map(|t| t.cover_url.clone())
        .collect();
    for u in urls {
        let _ = fetch_cover_rgba(core, &u).await;
    }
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
            let uid = ensure_sc_uid(core, &cid, &settings.soundcloud_oauth_token)
                .await
                .ok_or_else(|| "Не удалось проверить токен SoundCloud".to_string())?;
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
    prefetch_covers_for_tracks(core, &list).await;
    Ok(list)
}

async fn resolve_and_play(core: Arc<CoreState>, idx: usize, ui_weak: slint::Weak<VolnaApp>) {
    let track = {
        let guard = core.tracks.lock().unwrap();
        let Some(t) = guard.get(idx).cloned() else {
            return;
        };
        t
    };
    play_specific_track(core, track, Some(idx), 0, ui_weak).await;
}

async fn play_specific_track(
    core: Arc<CoreState>,
    track: Track,
    idx_opt: Option<usize>,
    alt_index: usize,
    ui_weak: slint::Weak<VolnaApp>,
) {
    let seq = core.play_seq.fetch_add(1, Ordering::SeqCst) + 1;
    core.alt_source_idx.store(alt_index as u64, Ordering::SeqCst);
    *core.current_idx.lock().unwrap() = idx_opt;
    *core.current_track.lock().unwrap() = Some(track.clone());

    let title_s = track.title.clone();
    let artist_s = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let src_s = src_badge(&track.source).to_string();
    let key = format!("{}:{}", src_slug(&track.source), track.id);
    let is_liked = core.liked_ids.lock().unwrap().contains(&key);

    let _ = ui_weak.upgrade_in_event_loop({
        let c_q = core.clone();
        move |ui| {
            if let Some(i) = idx_opt {
                ui.set_active_track_index(i as i32);
                ui.set_queue_index(i as i32);
            }
            let q_tracks = c_q.tracks.lock().unwrap().clone();
            ui.set_queue_items(to_slint_tracks(&c_q, &q_tracks));
            ui.set_current_title(title_s.into());
            ui.set_current_artist(artist_s.into());
            ui.set_current_source(src_s.into());
            ui.set_current_liked(is_liked);
            ui.set_is_loading(true);
        }
    });

    // Fetch cover + dominant colors in parallel
    if let Some(cov_url) = track.cover_url.clone() {
        let c_cov = core.clone();
        let w_cov = ui_weak.clone();
        tokio::spawn(async move {
            if let Some((w, h, raw)) = fetch_cover_rgba(&c_cov, &cov_url).await {
                let colors = cover::extract_dominant_colors(&c_cov.ym_client, &cov_url).await;
                let _ = w_cov.upgrade_in_event_loop(move |u| {
                    u.set_current_cover(img_from_raw(w, h, &raw));
                    u.set_current_has_cover(true);
                    u.set_accent_a(Color::from_rgb_u8(colors.a[0], colors.a[1], colors.a[2]));
                    u.set_accent_b(Color::from_rgb_u8(colors.b[0], colors.b[1], colors.b[2]));
                });
            }
        });
    } else {
        let _ = ui_weak.upgrade_in_event_loop(|u| u.set_current_has_cover(false));
    }

    // Fetch lyrics asynchronously
    {
        let c_lyr = core.clone();
        let w_lyr = ui_weak.clone();
        let t_lyr = track.clone();
        tokio::spawn(async move {
            let token = c_lyr.settings.lock().unwrap().yandex_token.clone();
            let artist_first = t_lyr
                .artists
                .first()
                .map(|a| a.name.clone())
                .unwrap_or_default();
            let lines = if t_lyr.source == TrackSource::Yandex && !token.is_empty() {
                yandex::get_lyrics_with_duration(
                    &c_lyr.ym_client,
                    &c_lyr.ym_client,
                    &t_lyr.id,
                    &token,
                    &t_lyr.title,
                    &artist_first,
                    Some(t_lyr.duration_ms),
                )
                .await
                .map(|d| d.lines)
                .unwrap_or_default()
            } else {
                Vec::new()
            };
            *c_lyr.lyrics.lock().unwrap() = lines.clone();
            let slint_lines: Vec<LyricLineItem> = lines
                .iter()
                .map(|l| LyricLineItem {
                    text: SharedString::from(l.text.as_str()),
                    time_ms: l.time_ms as i32,
                    active: false,
                    near: false,
                })
                .collect();
            let _ = w_lyr.upgrade_in_event_loop(move |u| {
                u.set_lyrics(ModelRc::from(Rc::new(VecModel::from(slint_lines))));
            });
        });
    }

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
            let artist_all = track
                .artists
                .iter()
                .map(|a| a.name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            let q = format!("{artist_q} {}", track.title).trim().to_string();
            let clean_title = matching::normalize_text(&track.title);
            let q_yt = if !clean_title.is_empty() {
                format!("{artist_q} {clean_title}").trim().to_string()
            } else {
                q.clone()
            };
            let mut out: Option<(Vec<u8>, Option<String>)> = None;
            if alt_index == 0 && !settings.yandex_token.is_empty() {
                if let Ok(found) =
                    yandex::search(&core.ym_client, &settings.yandex_token, &q).await
                {
                    if let Some(best) =
                        matching::pick_best_match(&found, &track.title, &artist_all, track.duration_ms)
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
                                if r.status().is_success() {
                                    if let Ok(b) = r.bytes().await {
                                        out = Some((b.to_vec(), Some(codec)));
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if out.is_none() && (alt_index == 0 || alt_index >= 3) {
                if let Ok(found) = audius::search_tracks(&sc_c, &q_yt).await {
                    for idx in matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms)
                        .into_iter()
                        .take(2)
                    {
                        let Some(best) = found.get(idx) else { continue; };
                        if let Ok((b, c)) = audius::fetch_audio_bytes(&sc_c, &best.id).await {
                            out = Some((b, Some(c)));
                            break;
                        }
                    }
                }
            }
            if out.is_none() {
                let skip_yt = if alt_index >= 1 { alt_index - 1 } else { 0 };
                let mut seen_skip = 0usize;
                for yq in [format!("{q_yt} Topic"), format!("{q_yt} official audio"), q_yt.clone()] {
                    if let Ok(found) = youtube::search_tracks(&sc_c, &yq).await {
                        for idx in matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms)
                            .into_iter()
                            .take(3)
                        {
                            if seen_skip < skip_yt {
                                seen_skip += 1;
                                continue;
                            }
                            let Some(best) = found.get(idx) else { continue; };
                            if let Ok((b, c)) = youtube::fetch_audio_bytes(&sc_c, &best.id).await {
                                out = Some((b, Some(c)));
                                break;
                            }
                        }
                        if out.is_some() {
                            break;
                        }
                    }
                }
            }
            out.ok_or_else(|| "Не найден поток для трека Spotify".to_string())
        }
        TrackSource::Youtube => {
            let sc_c = core.sc_client.lock().unwrap().clone();
            let vid = track.id.strip_prefix("yt:").unwrap_or(&track.id);
            youtube::fetch_audio_bytes(&sc_c, vid)
                .await
                .map(|(b, c)| (b, Some(c)))
                .map_err(|e| e.to_string())
        }
        TrackSource::Vk => {
            let ym_c = core.ym_client.clone();
            let stream_url_opt = track.stream_url.clone();
            async move {
                let url = stream_url_opt
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Нет URL потока VK".to_string())?;
                let resp = ym_c
                    .get(url)
                    .header("User-Agent", vkmusic::VK_WEB_UA)
                    .header("Origin", "https://vk.com")
                    .header("Referer", "https://vk.com/")
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("VK stream HTTP {}", resp.status()));
                }
                let bytes = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
                Ok((bytes, Some("mp3".to_string())))
            }
            .await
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
                    ui.set_toast_text(msg.into());
                });
            } else {
                core.db.record_recent_track(&track);
                core.discord_rpc.set_track(&track, 0.0, true);
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.set_is_loading(false);
                    ui.set_is_playing(true);
                });
            }
        }
        Err(err) => {
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                ui.set_is_loading(false);
                ui.set_toast_text(err.into());
            });
        }
    }
}

fn show_toast(ui_weak: &slint::Weak<VolnaApp>, msg: String) {
    let w2 = ui_weak.clone();
    let _ = ui_weak.upgrade_in_event_loop(move |u| u.set_toast_text(msg.into()));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2400));
        let _ = w2.upgrade_in_event_loop(|u| u.set_toast_text("".into()));
    });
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
    let rpc_cfg = RpcConfig::from_addons(&settings.addons_config);
    let discord_rpc = Arc::new(DiscordRpc::new(rpc_cfg.clone()));
    let recent = db.get_recent_tracks(16);
    let stats = db.get_listening_stats();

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
        recent_tracks: Mutex::new(recent.clone()),
        artist_albums: Mutex::new(Vec::new()),
        artist_releases: Mutex::new(Vec::new()),
        for_you: Mutex::new(Vec::new()),
        lyrics: Mutex::new(Vec::new()),
        liked_ids: Mutex::new(HashSet::new()),
        cover_cache: Mutex::new(HashMap::new()),
        current_idx: Mutex::new(None),
        current_track: Mutex::new(None),
        current_artist_name: Mutex::new(String::new()),
        repeat_mode: Mutex::new("none".into()),
        shuffle: AtomicBool::new(false),
        play_seq: AtomicU64::new(0),
        alt_source_idx: AtomicU64::new(0),
        nav_stack: Mutex::new(vec!["wave".into()]),
    });

    core.audio.set_eq(
        settings.eq_enabled,
        &settings.eq_bands,
        settings.playback_speed,
        settings.reverb_mix,
    );

    let ui = VolnaApp::new()?;
    ui.set_volume(settings.volume);
    ui.set_eq_enabled(settings.eq_enabled);
    ui.set_eq_bands(ModelRc::from(Rc::new(VecModel::from(settings.eq_bands.clone()))));
    ui.set_eq_preset(settings.eq_preset.clone().into());
    ui.set_eq_speed(settings.playback_speed);
    ui.set_eq_reverb(settings.reverb_mix);
    ui.set_dpi_enabled(settings.dpi_bypass_enabled);
    ui.set_fckcensor_enabled(settings.fckcensor_enabled);
    ui.set_rpc_enabled(rpc_cfg.enabled);
    ui.set_rpc_show_btn(rpc_cfg.show_button);
    ui.set_rpc_hide_pause(rpc_cfg.hide_on_pause);
    ui.set_quality_label(
        if settings.audio_quality == "lossless" { "FLAC" } else { "320k" }.into(),
    );
    ui.set_stats_today(format!("Сегодня: {}", format_stats_mins(stats.today_seconds)).into());
    ui.set_stats_total(format!("Всего: {}", format_stats_mins(stats.total_seconds)).into());
    ui.set_recent_tracks(to_slint_tracks(&core, &recent));

    // Startup: load accounts, pins, liked IDs, recent covers, and home playlists
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        rt.spawn(async move {
            let s = core_c.settings.lock().unwrap().clone();
            let rec_copy = core_c.recent_tracks.lock().unwrap().clone();
            prefetch_covers_for_tracks(&core_c, &rec_copy).await;
            let _ = ui_w.upgrade_in_event_loop({
                let c = core_c.clone();
                move |u| u.set_recent_tracks(to_slint_tracks(&c, &rec_copy))
            });

            if !s.yandex_token.is_empty() {
                if let Ok(acc) = yandex::verify_token(&core_c.ym_client, &s.yandex_token).await {
                    *core_c.uid.lock().unwrap() = Some(acc.uid);
                    let login = acc.login.clone();
                    let _ = ui_w.upgrade_in_event_loop(move |u| {
                        u.set_ym_ok(true);
                        u.set_ym_account_name(login.clone().into());
                        u.set_account_label(login.into());
                    });
                    if let Ok(ids) =
                        yandex::get_liked_track_ids(&core_c.ym_client, &s.yandex_token, acc.uid)
                            .await
                    {
                        let mut set = core_c.liked_ids.lock().unwrap();
                        for id in ids {
                            set.insert(format!("yandex:{id}"));
                        }
                    }
                    if let Ok(pins) =
                        yandex::get_liked_artists(&core_c.ym_client, &s.yandex_token, acc.uid).await
                    {
                        let wrapped: Vec<(Artist, &str)> =
                            pins.into_iter().map(|a| (a, "yandex")).collect();
                        let _ = ui_w.upgrade_in_event_loop({
                            let c = core_c.clone();
                            move |u| {
                                let cache = c.cover_cache.lock().unwrap();
                                u.set_ym_pins(to_slint_artists(&wrapped, &cache));
                            }
                        });
                    }
                    if let Ok(landing) =
                        yandex::get_landing(&core_c.ym_client, &s.yandex_token).await
                    {
                        for p in &landing.personal_playlists {
                            if let Some(ref cov) = p.cover_url {
                                let _ = fetch_cover_rgba(&core_c, cov).await;
                            }
                        }
                        *core_c.for_you.lock().unwrap() = landing.personal_playlists.clone();
                        let _ = ui_w.upgrade_in_event_loop({
                            let c = core_c.clone();
                            move |u| {
                                let cache = c.cover_cache.lock().unwrap();
                                u.set_for_you_playlists(to_slint_playlists(
                                    &landing.personal_playlists,
                                    &cache,
                                ));
                            }
                        });
                    }
                }
            }
            if !s.soundcloud_oauth_token.trim().is_empty() {
                let sc_c = core_c.sc_client.lock().unwrap().clone();
                let cid = if s.soundcloud_client_id.is_empty() {
                    soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                if let Ok(acc) =
                    soundcloud::verify_token(&sc_c, &cid, &s.soundcloud_oauth_token).await
                {
                    *core_c.sc_uid.lock().unwrap() = Some(acc.id);
                    let uname = acc.username.clone();
                    let _ = ui_w.upgrade_in_event_loop(move |u| {
                        u.set_sc_ok(true);
                        u.set_sc_account_name(uname.into());
                    });
                    if let Ok(arts) = soundcloud::get_followed_artists(
                        &sc_c,
                        &cid,
                        &s.soundcloud_oauth_token,
                        acc.id,
                    )
                    .await
                    {
                        let wrapped: Vec<(Artist, &str)> =
                            arts.into_iter().map(|a| (a, "soundcloud")).collect();
                        let _ = ui_w.upgrade_in_event_loop({
                            let c = core_c.clone();
                            move |u| {
                                let cache = c.cover_cache.lock().unwrap();
                                u.set_sc_pins(to_slint_artists(&wrapped, &cache));
                            }
                        });
                    }
                }
            }
            if !s.spotify_access_token.trim().is_empty() {
                let sp_c = core_c.sp_client.lock().unwrap().clone();
                if let Ok(acc) =
                    spotify::verify_token(&sp_c, &s.spotify_access_token).await
                {
                    let dname = acc.display_name.clone();
                    let _ = ui_w.upgrade_in_event_loop(move |u| {
                        u.set_sp_ok(true);
                        u.set_sp_account_name(dname.into());
                    });
                    if let Ok(arts) =
                        spotify::get_library_artists(&sp_c, &s.spotify_access_token).await
                    {
                        let wrapped: Vec<(Artist, &str)> =
                            arts.into_iter().map(|a| (a, "spotify")).collect();
                        let _ = ui_w.upgrade_in_event_loop({
                            let c = core_c.clone();
                            move |u| {
                                let cache = c.cover_cache.lock().unwrap();
                                u.set_sp_pins(to_slint_artists(&wrapped, &cache));
                            }
                        });
                    }
                }
            }
        });
    }

    // Navigation
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_navigate(move |tab| {
            let tab_s = tab.to_string();
            {
                let mut stack = core_c.nav_stack.lock().unwrap();
                if stack.last().map(String::as_str) != Some(tab_s.as_str()) {
                    stack.push(tab_s.clone());
                }
            }
            let title = match tab_s.as_str() {
                "search" => "Поиск",
                "liked_ym" => "Мне нравится",
                "liked_sc" => "Лайки SoundCloud",
                "liked_sp" => "Лайки Spotify",
                "collection" => "Коллекция",
                _ => "Главная",
            };
            if let Some(u) = ui_w.upgrade() {
                u.set_active_tab(tab.clone());
                u.set_view_title(title.into());
                u.set_view_subtitle("".into());
                u.set_hero_has_cover(false);
                u.set_can_go_back(core_c.nav_stack.lock().unwrap().len() > 1);
            }
            if tab_s == "wave" || tab_s == "search" {
                return;
            }
            let load_key = if tab_s == "collection" { "liked_ym" } else { tab_s.as_str() }.to_string();
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                match load_tab_tracks(&c2, &load_key).await {
                    Ok(list) => {
                        let count = list.len();
                        *c2.tracks.lock().unwrap() = list.clone();
                        let _ = w2.upgrade_in_event_loop(move |u| {
                            u.set_tracks(to_slint_tracks(&c2, &list));
                            u.set_view_subtitle(format!("{count} треков").into());
                            u.set_active_track_index(-1);
                        });
                    }
                    Err(e) => show_toast(&w2, e),
                }
            });
        });
    }

    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_go_back(move || {
            let prev = {
                let mut stack = core_c.nav_stack.lock().unwrap();
                if stack.len() > 1 {
                    stack.pop();
                }
                stack.last().cloned().unwrap_or_else(|| "wave".into())
            };
            if let Some(u) = ui_w.upgrade() {
                u.set_active_tab(prev.into());
                u.set_can_go_back(core_c.nav_stack.lock().unwrap().len() > 1);
            }
        });
    }

    // Start Wave
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_start_wave(move |mood| {
            let m = mood.to_string();
            if let Some(u) = ui_w.upgrade() {
                u.set_wave_mood(mood.clone());
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let list = if !s.yandex_token.is_empty() {
                    yandex::get_wave_tracks(&c2.ym_client, &s.yandex_token, Some(&m), None)
                        .await
                        .map(|(v, _)| v)
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                if !list.is_empty() {
                    *c2.tracks.lock().unwrap() = list.clone();
                    let _ = w2.upgrade_in_event_loop({
                        let c3 = c2.clone();
                        move |u| u.set_tracks(to_slint_tracks(&c3, &list))
                    });
                    resolve_and_play(c2, 0, w2).await;
                } else {
                    show_toast(&w2, "Нет треков волны для выбранного фильтра".into());
                }
            });
        });
    }

    // Play recent card
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_play_recent(move |idx| {
            let tr = core_c.recent_tracks.lock().unwrap().get(idx as usize).cloned();
            if let Some(t) = tr {
                handle.spawn(play_specific_track(core_c.clone(), t, None, 0, ui_w.clone()));
            }
        });
    }

    // For you platform
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_select_for_you(move |plat| {
            let p = plat.to_string();
            if let Some(u) = ui_w.upgrade() {
                u.set_for_you_platform(plat.clone());
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let pls = if p == "spotify" && !s.spotify_access_token.is_empty() {
                    let sp_c = c2.sp_client.lock().unwrap().clone();
                    spotify::get_home_playlists(&sp_c, &s.spotify_access_token, "")
                        .await
                        .unwrap_or_default()
                } else if p == "yandex" && !s.yandex_token.is_empty() {
                    yandex::get_landing(&c2.ym_client, &s.yandex_token)
                        .await
                        .map(|l| l.personal_playlists)
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                for pl in &pls {
                    if let Some(ref cov) = pl.cover_url {
                        let _ = fetch_cover_rgba(&c2, cov).await;
                    }
                }
                *c2.for_you.lock().unwrap() = pls.clone();
                let _ = w2.upgrade_in_event_loop({
                    let c3 = c2.clone();
                    move |u| {
                        let cache = c3.cover_cache.lock().unwrap();
                        u.set_for_you_playlists(to_slint_playlists(&pls, &cache));
                    }
                });
            });
        });
    }

    // Open playlist
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_open_playlist(move |src, id| {
            let pl = core_c
                .for_you
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id == id.as_str())
                .cloned();
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            let src_s = src.to_string();
            let id_s = id.to_string();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let tracks = if src_s == "spotify" {
                    let sp_c = c2.sp_client.lock().unwrap().clone();
                    spotify::get_playlist_tracks(&sp_c, &s.spotify_access_token, &id_s)
                        .await
                        .unwrap_or_default()
                } else if let Some(p) = pl.as_ref() {
                    yandex::get_playlist_tracks(
                        &c2.ym_client,
                        &s.yandex_token,
                        p.uid.unwrap_or(0),
                        p.kind.unwrap_or(0),
                    )
                    .await
                    .unwrap_or_default()
                } else {
                    Vec::new()
                };
                prefetch_covers_for_tracks(&c2, &tracks).await;
                let count = tracks.len();
                *c2.tracks.lock().unwrap() = tracks.clone();
                let title = pl.map(|p| p.title).unwrap_or_else(|| "Плейлист".into());
                let _ = w2.upgrade_in_event_loop(move |u| {
                    u.set_active_tab("playlist".into());
                    u.set_view_title(title.into());
                    u.set_view_subtitle(format!("{count} треков").into());
                    u.set_tracks(to_slint_tracks(&c2, &tracks));
                    u.set_active_track_index(-1);
                });
            });
        });
    }

    // Search (tracks + artists)
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_run_search(move |q| {
            let query = q.trim().to_string();
            if query.is_empty() {
                return;
            }
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let sc_c = c2.sc_client.lock().unwrap().clone();
                let sp_c = c2.sp_client.lock().unwrap().clone();
                let cid = if s.soundcloud_client_id.trim().is_empty() {
                    soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                let (ym_r, sc_r, sp_r, ym_a, sc_a, sp_a) = tokio::join!(
                    yandex::search(&c2.ym_client, &s.yandex_token, &query),
                    soundcloud::search_tracks(&sc_c, &cid, &s.soundcloud_oauth_token, &query),
                    spotify::search_tracks(&sp_c, &s.spotify_access_token, &query, 20),
                    yandex::search_artists(&c2.ym_client, &s.yandex_token, &query, 8),
                    soundcloud::search_artists(&sc_c, &cid, &s.soundcloud_oauth_token, &query, 8),
                    spotify::search_artists(&sp_c, &s.spotify_access_token, &query, 8),
                );
                let ym = ym_r.unwrap_or_default();
                let sc = sc_r.unwrap_or_default();
                let sp = sp_r.unwrap_or_default();
                let mut merged = Vec::new();
                for i in 0..ym.len().max(sc.len()).max(sp.len()) {
                    if let Some(t) = ym.get(i) { merged.push(t.clone()); }
                    if let Some(t) = sp.get(i) { merged.push(t.clone()); }
                    if let Some(t) = sc.get(i) { merged.push(t.clone()); }
                }
                let mut artists_all: Vec<(Artist, &str)> = Vec::new();
                for a in ym_a.unwrap_or_default() { artists_all.push((a, "yandex")); }
                for a in sp_a.unwrap_or_default() { artists_all.push((a, "spotify")); }
                for a in sc_a.unwrap_or_default() { artists_all.push((a, "soundcloud")); }
                for (a, _) in artists_all.iter().take(16) {
                    if let Some(ref cov) = a.cover_url {
                        let _ = fetch_cover_rgba(&c2, cov).await;
                    }
                }
                prefetch_covers_for_tracks(&c2, &merged).await;
                *c2.tracks.lock().unwrap() = merged.clone();
                let _ = w2.upgrade_in_event_loop({
                    let c3 = c2.clone();
                    move |u| {
                        let cache = c3.cover_cache.lock().unwrap();
                        u.set_search_artists(to_slint_artists(&artists_all, &cache));
                        drop(cache);
                        u.set_tracks(to_slint_tracks(&c3, &merged));
                        u.set_active_track_index(-1);
                    }
                });
            });
        });
    }

    // Open artist + switch platform + sort albums
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_open_artist(move |src, id| {
            let src_s = src.to_string();
            let id_s = id.to_string();
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let detail = if src_s == "spotify" {
                    let sp_c = c2.sp_client.lock().unwrap().clone();
                    spotify::get_artist_detail(&sp_c, &s.spotify_access_token, &id_s)
                        .await
                        .ok()
                } else if src_s == "soundcloud" {
                    let sc_c = c2.sc_client.lock().unwrap().clone();
                    let cid = if s.soundcloud_client_id.is_empty() {
                        soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                    } else {
                        s.soundcloud_client_id.clone()
                    };
                    soundcloud::get_artist_detail(&sc_c, &cid, &s.soundcloud_oauth_token, &id_s)
                        .await
                        .ok()
                } else {
                    yandex::get_artist_detail(&c2.ym_client, &s.yandex_token, &id_s)
                        .await
                        .ok()
                };
                if let Some(d) = detail {
                    if let Some(ref cov) = d.cover_url {
                        let _ = fetch_cover_rgba(&c2, cov).await;
                    }
                    for al in d.albums.iter().take(16) {
                        if let Some(ref cov) = al.cover_url {
                            let _ = fetch_cover_rgba(&c2, cov).await;
                        }
                    }
                    for rel in d.featured_releases.iter().take(4) {
                        if let Some(ref cov) = rel.cover_url {
                            let _ = fetch_cover_rgba(&c2, cov).await;
                        }
                    }
                    for sa in d.similar_artists.iter().take(6) {
                        if let Some(ref cov) = sa.cover_url {
                            let _ = fetch_cover_rgba(&c2, cov).await;
                        }
                    }
                    prefetch_covers_for_tracks(&c2, &d.top_tracks).await;
                    *c2.current_artist_name.lock().unwrap() = d.name.clone();
                    *c2.tracks.lock().unwrap() = d.top_tracks.clone();
                    *c2.artist_albums.lock().unwrap() = d.albums.clone();
                    *c2.artist_releases.lock().unwrap() = d.featured_releases.clone();
                    let _ = w2.upgrade_in_event_loop(move |u| {
                        u.set_active_tab("artist".into());
                        u.set_artist_platform(src_s.clone().into());
                        u.set_artist_release_idx(0);
                        u.set_view_title(d.name.into());
                        u.set_view_subtitle(format!("{} треков • {} релизов", d.top_tracks.len(), d.albums.len()).into());
                        let cache = c2.cover_cache.lock().unwrap();
                        if let Some((w, h, raw)) = d.cover_url.as_deref().and_then(|cu| cache.get(cu.trim())) {
                            u.set_hero_cover(img_from_raw(*w, *h, raw));
                            u.set_hero_has_cover(true);
                        } else {
                            u.set_hero_has_cover(false);
                        }
                        u.set_artist_albums(to_slint_albums(&d.albums, &cache));
                        let rel_items: Vec<ArtistReleaseItem> = d.featured_releases.iter().map(|r| {
                            let (cov, has_cov) = r.cover_url.as_deref()
                                .and_then(|cu| cache.get(cu.trim()))
                                .map(|(w, h, raw)| (img_from_raw(*w, *h, raw), true))
                                .unwrap_or_else(|| (Image::default(), false));
                            let meta = if let Some(ref rd) = r.release_date {
                                format!("{} • {}", r.release_type, rd)
                            } else {
                                r.release_type.clone()
                            };
                            ArtistReleaseItem {
                                id: r.id.clone().into(),
                                source: src_slug(&r.source).into(),
                                title: r.title.clone().into(),
                                artist: r.artist_name.clone().into(),
                                meta: meta.into(),
                                cover: cov,
                                has_cover: has_cov,
                                upcoming: r.upcoming,
                            }
                        }).collect();
                        u.set_artist_releases(ModelRc::from(Rc::new(VecModel::from(rel_items))));
                        let sim_items: Vec<SimilarArtistItem> = d.similar_artists.iter().map(|sa| {
                            let (cov, has_cov) = sa.cover_url.as_deref()
                                .and_then(|cu| cache.get(cu.trim()))
                                .map(|(w, h, raw)| (img_from_raw(*w, *h, raw), true))
                                .unwrap_or_else(|| (Image::default(), false));
                            SimilarArtistItem {
                                id: sa.id.clone().into(),
                                source: src_s.clone().into(),
                                name: sa.name.clone().into(),
                                cover: cov,
                                has_cover: has_cov,
                            }
                        }).collect();
                        u.set_artist_similar(ModelRc::from(Rc::new(VecModel::from(sim_items))));
                        drop(cache);
                        u.set_tracks(to_slint_tracks(&c2, &d.top_tracks));
                    });
                }
            });
        });
    }

    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_switch_artist_platform(move |plat| {
            let name = core_c.current_artist_name.lock().unwrap().clone();
            let p = plat.to_string();
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                let found_id = if p == "spotify" {
                    let sp_c = c2.sp_client.lock().unwrap().clone();
                    spotify::search_artist_id(&sp_c, &s.spotify_access_token, &name).await.ok().flatten()
                } else if p == "soundcloud" {
                    let sc_c = c2.sc_client.lock().unwrap().clone();
                    let cid = if s.soundcloud_client_id.is_empty() {
                        soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                    } else {
                        s.soundcloud_client_id.clone()
                    };
                    soundcloud::search_artist_id(&sc_c, &cid, &s.soundcloud_oauth_token, &name).await.ok().flatten()
                } else {
                    yandex::search_artist_id(&c2.ym_client, &s.yandex_token, &name).await.ok().flatten()
                };
                if let Some(id) = found_id {
                    let _ = w2.upgrade_in_event_loop(move |u| u.invoke_open_artist(p.into(), id.into()));
                } else {
                    show_toast(&w2, "Артист не найден на площадке".into());
                }
            });
        });
    }

    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_sort_artist_albums(move |mode| {
            let m = mode.to_string();
            let mut albums = core_c.artist_albums.lock().unwrap().clone();
            if m == "date_desc" {
                albums.sort_by(|a, b| b.year.unwrap_or(0).cmp(&a.year.unwrap_or(0)));
            } else if m == "date_asc" {
                albums.sort_by(|a, b| a.year.unwrap_or(0).cmp(&b.year.unwrap_or(0)));
            }
            if let Some(u) = ui_w.upgrade() {
                u.set_album_sort(mode);
                let cache = core_c.cover_cache.lock().unwrap();
                u.set_artist_albums(to_slint_albums(&albums, &cache));
            }
        });
    }

    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_open_album(move |alb_id| {
            let aid = alb_id.to_string();
            let c2 = core_c.clone();
            let w2 = ui_w.clone();
            handle.spawn(async move {
                let s = c2.settings.lock().unwrap().clone();
                if let Ok(mut det) = yandex::get_album_tracks(&c2.ym_client, &s.yandex_token, &aid).await {
                    if s.fckcensor_enabled {
                        c2.fckcensor.apply_to_album_detail(&mut det, Vec::new());
                    }
                    prefetch_covers_for_tracks(&c2, &det.tracks).await;
                    *c2.tracks.lock().unwrap() = det.tracks.clone();
                    let _ = w2.upgrade_in_event_loop(move |u| {
                        u.set_active_tab("album".into());
                        u.set_view_title(det.album.title.into());
                        u.set_view_subtitle(det.album.artist_name.unwrap_or_default().into());
                        u.set_tracks(to_slint_tracks(&c2, &det.tracks));
                    });
                }
            });
        });
    }

    // Play / Transport / Like / Settings
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_play_track(move |idx| {
            if idx >= 0 {
                handle.spawn(resolve_and_play(core_c.clone(), idx as usize, ui_w.clone()));
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_play_all(move || {
            if !core_c.tracks.lock().unwrap().is_empty() {
                handle.spawn(resolve_and_play(core_c.clone(), 0, ui_w.clone()));
            }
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
            if len == 0 { return; }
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
            if len == 0 { return; }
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
        ui.on_seek_ms(move |ms| {
            let (_, _, dur, _, _) = core_c.audio.snapshot();
            if dur > 0.0 {
                let frac = ((ms as f64 / 1000.0) / dur).clamp(0.0, 1.0) as f32;
                core_c.audio.seek_fraction(frac);
                core_c.discord_rpc.seek(ms as f64 / 1000.0);
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_set_volume(move |v| {
            let c = v.clamp(0.0, 1.0);
            core_c.audio.set_volume(c);
            if let Some(u) = ui_w.upgrade() { u.set_volume(c); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_shuffle(move || {
            let next = !core_c.shuffle.load(Ordering::Relaxed);
            core_c.shuffle.store(next, Ordering::Relaxed);
            if let Some(u) = ui_w.upgrade() { u.set_shuffle(next); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_repeat(move || {
            let mut r = core_c.repeat_mode.lock().unwrap();
            *r = match r.as_str() {
                "none" => "all".into(),
                "all" => "one".into(),
                _ => "none".into(),
            };
            if let Some(u) = ui_w.upgrade() { u.set_repeat_mode(r.clone().into()); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_dpi(move || {
            let mut s = core_c.settings.lock().unwrap();
            s.dpi_bypass_enabled = !s.dpi_bypass_enabled;
            let en = s.dpi_bypass_enabled;
            core_c.dpi_proxy.update_config(en, &s.dpi_strategy, s.dpi_use_doh);
            let _ = core_c.db.save_settings(&s);
            if let Some(u) = ui_w.upgrade() { u.set_dpi_enabled(en); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_fckcensor(move || {
            let mut s = core_c.settings.lock().unwrap();
            s.fckcensor_enabled = !s.fckcensor_enabled;
            let en = s.fckcensor_enabled;
            let _ = core_c.db.save_settings(&s);
            if let Some(u) = ui_w.upgrade() { u.set_fckcensor_enabled(en); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_rpc(move || {
            let mut s = core_c.settings.lock().unwrap();
            let mut cfg = RpcConfig::from_addons(&s.addons_config);
            cfg.enabled = !cfg.enabled;
            s.addons_config["discord_rpc"]["enabled"] = serde_json::json!(cfg.enabled);
            let _ = core_c.db.save_settings(&s);
            core_c.discord_rpc.update_config(cfg.clone());
            if let Some(u) = ui_w.upgrade() { u.set_rpc_enabled(cfg.enabled); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_rpc_btn(move || {
            let mut s = core_c.settings.lock().unwrap();
            let mut cfg = RpcConfig::from_addons(&s.addons_config);
            cfg.show_button = !cfg.show_button;
            s.addons_config["discord_rpc"]["showButton"] = serde_json::json!(cfg.show_button);
            let _ = core_c.db.save_settings(&s);
            core_c.discord_rpc.update_config(cfg.clone());
            if let Some(u) = ui_w.upgrade() { u.set_rpc_show_btn(cfg.show_button); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_toggle_rpc_pause(move || {
            let mut s = core_c.settings.lock().unwrap();
            let mut cfg = RpcConfig::from_addons(&s.addons_config);
            cfg.hide_on_pause = !cfg.hide_on_pause;
            s.addons_config["discord_rpc"]["hideOnPause"] = serde_json::json!(cfg.hide_on_pause);
            let _ = core_c.db.save_settings(&s);
            core_c.discord_rpc.update_config(cfg.clone());
            if let Some(u) = ui_w.upgrade() { u.set_rpc_hide_pause(cfg.hide_on_pause); }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_share_track_row(move |idx| {
            if let Some(t) = core_c.tracks.lock().unwrap().get(idx as usize).cloned() {
                let url = discord_rpc::build_track_url(&t).unwrap_or_default();
                if !url.is_empty() {
                    show_toast(&ui_w, format!("Ссылка: {url}"));
                }
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_apply_eq(move |enabled, bands_model, preset, speed, reverb| {
            use slint::Model;
            let bands: Vec<f32> = bands_model.iter().collect();
            core_c.audio.set_eq(enabled, &bands, speed, reverb);
            let mut s = core_c.settings.lock().unwrap();
            s.eq_enabled = enabled;
            s.eq_bands = bands;
            s.eq_preset = preset.to_string();
            s.playback_speed = speed;
            s.reverb_mix = reverb;
            let _ = core_c.db.save_settings(&s);
            let _ = ui_w.upgrade();
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        ui.on_set_eq_preset(move |preset| {
            let p = preset.to_string();
            let (bands, speed, rev): (Vec<f32>, f32, f32) = match p.as_str() {
                "Bass Boost" => (vec![6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0], 1.0, 0.0),
                "Vocal" => (vec![-2.0, -1.5, 0.0, 2.0, 4.0, 4.5, 3.0, 1.5, 0.5, 0.0], 1.0, 0.0),
                "Electronic" => (vec![4.5, 3.5, 1.5, 0.0, -1.0, 1.0, 2.5, 3.5, 4.0, 3.5], 1.0, 0.0),
                "Rock" => (vec![4.0, 3.0, 1.5, 0.5, -1.0, -0.5, 1.5, 3.0, 4.0, 3.5], 1.0, 0.0),
                "Slowed + Reverb" => (vec![2.5, 2.0, 1.0, 0.0, 0.0, -0.5, -1.0, -1.5, -1.5, -2.0], 0.85, 0.42),
                _ => (vec![0.0; 10], 1.0, 0.0),
            };
            core_c.audio.set_eq(true, &bands, speed, rev);
            {
                let mut s = core_c.settings.lock().unwrap();
                s.eq_enabled = true;
                s.eq_bands = bands.clone();
                s.eq_preset = p.clone();
                s.playback_speed = speed;
                s.reverb_mix = rev;
                let _ = core_c.db.save_settings(&s);
            }
            if let Some(u) = ui_w.upgrade() {
                u.set_eq_enabled(true);
                u.set_eq_bands(ModelRc::from(Rc::new(VecModel::from(bands))));
                u.set_eq_preset(p.into());
                u.set_eq_speed(speed);
                u.set_eq_reverb(rev);
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_select_queue_track(move |idx| {
            handle.spawn(resolve_and_play(core_c.clone(), idx as usize, ui_w.clone()));
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_switch_audio_source(move || {
            let track_opt = core_c.current_track.lock().unwrap().clone();
            if let Some(t) = track_opt {
                let next_alt = (core_c.alt_source_idx.load(Ordering::SeqCst) + 1) as usize;
                let idx_opt = *core_c.current_idx.lock().unwrap();
                show_toast(&ui_w, format!("Пробую другой источник (#{next_alt})..."));
                handle.spawn(play_specific_track(core_c.clone(), t, idx_opt, next_alt, ui_w.clone()));
            }
        });
    }
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        ui.on_play_featured_release(move |idx| {
            let rel_opt = core_c.artist_releases.lock().unwrap().get(idx as usize).cloned();
            if let Some(rel) = rel_opt {
                if rel.upcoming {
                    return;
                }
                if let Some(tr) = rel.track {
                    handle.spawn(play_specific_track(core_c.clone(), tr, None, 0, ui_w.clone()));
                } else if rel.source == TrackSource::Yandex {
                    if let Some(u) = ui_w.upgrade() {
                        u.invoke_open_album(rel.id.into());
                    }
                } else {
                    let tracks = core_c.tracks.lock().unwrap().clone();
                    if let Some((ti, _)) = tracks.iter().enumerate().find(|(_, t)| {
                        t.album.as_ref().map(|a| a.id == rel.id).unwrap_or(false)
                            || t.title.eq_ignore_ascii_case(&rel.title)
                    }) {
                        handle.spawn(resolve_and_play(core_c.clone(), ti, ui_w.clone()));
                    } else if let Some(u) = ui_w.upgrade() {
                        u.invoke_open_album(rel.id.into());
                    }
                }
            }
        });
    }

    // 30 Hz telemetry, synced lyrics highlight, & auto-next timer
    let timer = slint::Timer::default();
    {
        let core_c = core.clone();
        let ui_w = ui.as_weak();
        let handle = rt.handle().clone();
        let mut last_active_lyr: i32 = -2;
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(33), move || {
            let (playing, pos, dur, bass, finished) = core_c.audio.snapshot();
            if let Some(u) = ui_w.upgrade() {
                u.set_is_playing(playing);
                u.set_progress(if dur > 0.0 { (pos / dur) as f32 } else { 0.0 });
                u.set_time_pos(format_sec(pos).into());
                u.set_time_dur(format_sec(dur).into());
                u.set_bass_pulse(bass);

                if u.get_fullscreen_open() {
                    let lines = core_c.lyrics.lock().unwrap();
                    if !lines.is_empty() {
                        let pos_ms = (pos * 1000.0) as u64;
                        let mut active: i32 = -1;
                        for (i, l) in lines.iter().enumerate() {
                            if l.time_ms <= pos_ms {
                                active = i as i32;
                            } else {
                                break;
                            }
                        }
                        if active != last_active_lyr {
                            last_active_lyr = active;
                            u.set_active_lyric_index(active);
                            let items: Vec<LyricLineItem> = lines
                                .iter()
                                .enumerate()
                                .map(|(i, l)| {
                                    let d = (i as i32 - active).abs();
                                    LyricLineItem {
                                        text: SharedString::from(l.text.as_str()),
                                        time_ms: l.time_ms as i32,
                                        active: i as i32 == active,
                                        near: d <= 2,
                                    }
                                })
                                .collect();
                            u.set_lyrics(ModelRc::from(Rc::new(VecModel::from(items))));
                        }
                    }
                }
            }
            if finished {
                let rep = core_c.repeat_mode.lock().unwrap().clone();
                let len = core_c.tracks.lock().unwrap().len();
                if rep == "one" {
                    if let Some(cur) = *core_c.current_idx.lock().unwrap() {
                        handle.spawn(resolve_and_play(core_c.clone(), cur, ui_w.clone()));
                    }
                } else if len > 0 {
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
