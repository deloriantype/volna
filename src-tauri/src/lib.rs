mod audius;
mod audio;
mod cover;
mod db;
mod discord_rpc;
mod dpi_proxy;
mod fckcensor;
mod matching;
mod models;
mod slopless;
mod soundcloud;
mod ytmusic;
mod vkmusic;
mod spotify;
mod media_controls;
mod taskbar_controls;
mod web_token;
mod windivert_dpi;
mod yandex;
mod youtube;

#[cfg(target_os = "windows")]
mod win_round {
    #[repr(C)]
    struct OsVersionInfoExW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
        w_service_pack_major: u16,
        w_service_pack_minor: u16,
        w_suite_mask: u16,
        w_product_type: u8,
        w_reserved: u8,
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(lp_version_information: *mut OsVersionInfoExW) -> i32;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: isize,
            dw_attribute: u32,
            pv_attribute: *const u32,
            cb_attribute: u32,
        ) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
        fn SetWindowRgn(hwnd: isize, hrgn: isize, b_redraw: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetProcessWorkingSetSize(h_process: isize, dw_minimum: usize, dw_maximum: usize) -> i32;
    }

    pub fn trim_working_set() {
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    fn is_win11() -> bool {
        unsafe {
            let mut info: OsVersionInfoExW = std::mem::zeroed();
            info.dw_os_version_info_size = std::mem::size_of::<OsVersionInfoExW>() as u32;
            RtlGetVersion(&mut info) == 0 && info.dw_major_version >= 10 && info.dw_build_number >= 22000
        }
    }

    pub fn apply_rounded_corners(window: &tauri::WebviewWindow, maximized: bool, radius_logical: f64) {
        if let Ok(hwnd) = window.hwnd() {
            let raw = hwnd.0 as isize;
            unsafe {
                if is_win11() {
                    let pref: u32 = if maximized { 1 } else { 2 }; // DWMWCP_DONOTROUND : DWMWCP_ROUND
                    let _ = DwmSetWindowAttribute(raw, 33, &pref, 4);
                } else if maximized {
                    let _ = SetWindowRgn(raw, 0, 1);
                } else {
                    let mut rc = Rect {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    if GetWindowRect(raw, &mut rc) != 0 {
                        let w = (rc.right - rc.left).max(1);
                        let h = (rc.bottom - rc.top).max(1);
                        let sf = window.scale_factor().unwrap_or(1.0);
                        let d = ((radius_logical * sf).round() as i32 * 2).max(2);
                        let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, d, d);
                        if rgn != 0 {
                            SetWindowRgn(raw, rgn, 1);
                        }
                    }
                }
            }
        }
    }
}

use audio::AudioEngine;
use db::Database;
use fckcensor::FckCensorEngine;
use models::{
    AlbumDetail, AppSettings, Artist, ArtistDetail, CustomPlaylist, DominantColors, DpiAutoResult,
    DpiStatus, DpiTestReport, DpiToggleResult, FckCensorOverride, HotkeysConfig, LandingData,
    ListeningStats, LyricsData, PinnedArtist, Playlist, SearchResults, SoundCloudAccountInfo,
    SpotifyAccountInfo, Track, TrackSource, WinDivertStatus, YandexAccountInfo,
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::{WebviewUrl, WebviewWindowBuilder};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub db: Arc<Database>,
    pub settings: Mutex<AppSettings>,
    pub app: Mutex<Option<AppHandle>>,
    pub ym_client: reqwest::Client,
    pub sc_client: Mutex<reqwest::Client>,
    pub sp_client: Mutex<reqwest::Client>,
    pub dpi_proxy: Arc<dpi_proxy::DpiProxy>,
    pub fckcensor: Arc<FckCensorEngine>,
    pub audio: AudioEngine,
    pub discord_rpc: Arc<discord_rpc::DiscordRpc>,
    pub uid: Mutex<Option<i64>>,
    pub sc_user_id: Mutex<Option<u64>>,
    pub prev_window_size: Mutex<Option<(u32, u32)>>,
    pub play_seq: Arc<AtomicU64>,
    pub audio_cache: Mutex<Vec<(String, Arc<[u8]>, Option<String>, Option<u32>)>>,
    pub last_ym_wave_id: Mutex<Option<String>>,
    pub last_ym_wave_batch_id: Mutex<Option<String>>,
    pub last_ym_wave_mood: Mutex<Option<String>>,
    pub wave_seen_ids: Mutex<std::collections::VecDeque<String>>,
    pub vk_liked_cache: Mutex<Option<(std::time::Instant, String, Vec<Track>)>>,
    pub vk_sync_lock: tokio::sync::Mutex<()>,
    pub spotify_refresh_lock: tokio::sync::Mutex<()>,
    pub pending_deep_link: Mutex<Option<String>>,
}

fn sc_direct_client() -> reqwest::Client {
    static DIRECT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    DIRECT
        .get_or_init(|| soundcloud::build_soundcloud_client("").unwrap_or_else(|_| reqwest::Client::new()))
        .clone()
}

fn sc_clients(state: &AppState) -> (reqwest::Client, reqwest::Client) {
    let primary = state.sc_client.lock().unwrap().clone();
    let settings = state.settings.lock().unwrap().clone();
    if settings.dpi_bypass_enabled && settings.soundcloud_proxy.trim().is_empty() {
        (primary, sc_direct_client())
    } else {
        let dpi_c = soundcloud::build_soundcloud_client(&state.dpi_proxy.proxy_url())
            .unwrap_or_else(|_| sc_direct_client());
        (primary, dpi_c)
    }
}

fn is_truncated_preview(bytes: &[u8], codec: &str, expected_duration_ms: u64, flagged_preview: bool) -> bool {
    if flagged_preview {
        return true;
    }
    if expected_duration_ms <= 45_000 || bytes.len() >= 1_200_000 {
        return false;
    }
    if let Some(actual_ms) = audio::estimate_audio_duration_ms(bytes, Some(codec)) {
        if actual_ms > 0 && (actual_ms < 42_000 || actual_ms * 100 < expected_duration_ms * 60) {
            return true;
        }
    }
    codec != "flac" && bytes.len() < 820_000 && expected_duration_ms > 55_000
}

fn effective_proxy(
    manual: &str,
    fallback_manual: &str,
    settings: &AppSettings,
    dpi: &dpi_proxy::DpiProxy,
) -> String {
    let m = manual.trim();
    if !m.is_empty() {
        return m.to_string();
    }
    let fb = fallback_manual.trim();
    if !fb.is_empty() {
        return fb.to_string();
    }
    if settings.dpi_bypass_enabled && (cfg!(not(target_os = "windows")) || settings.dpi_mode != "windivert") {
        return dpi.proxy_url();
    }
    String::new()
}

fn spotify_effective_proxy(settings: &AppSettings, dpi: &dpi_proxy::DpiProxy) -> String {
    let m = settings.spotify_proxy.trim();
    if !m.is_empty() {
        return m.to_string();
    }
    let fb = settings.soundcloud_proxy.trim();
    if !fb.is_empty() {
        return fb.to_string();
    }
    dpi.proxy_url()
}

fn pick_cover_client(state: &AppState, url: &str) -> reqwest::Client {
    let lower = url.to_ascii_lowercase();
    if lower.contains("sndcdn.com") || lower.contains("soundcloud.com") {
        state.sc_client.lock().unwrap().clone()
    } else if lower.contains("scdn.co")
        || lower.contains("spotifycdn.com")
        || lower.contains("dzcdn.net")
        || lower.contains("deezer.com")
    {
        state.sp_client.lock().unwrap().clone()
    } else {
        state.ym_client.clone()
    }
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.lock().unwrap().clone())
}

#[tauri::command]
async fn get_cloud_token(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.settings.lock().unwrap().volna_cloud_token.clone())
}

#[tauri::command]
async fn set_cloud_token(state: State<'_, AppState>, token: String) -> Result<(), String> {
    let updated = {
        let mut guard = state.settings.lock().unwrap();
        guard.volna_cloud_token = token;
        guard.clone()
    };
    state.db.save_settings(&updated).map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<(), String> {
    let prev = state.settings.lock().unwrap().clone();

    if settings.spotify_totp_secrets.is_empty() && !prev.spotify_totp_secrets.is_empty() {
        settings.spotify_totp_secrets = prev.spotify_totp_secrets.clone();
    }
    if settings.spotify_bundle_url.is_empty() && !prev.spotify_bundle_url.is_empty() {
        settings.spotify_bundle_url = prev.spotify_bundle_url.clone();
    }
    if settings.soundcloud_client_id.is_empty() && !prev.soundcloud_client_id.is_empty() {
        settings.soundcloud_client_id = prev.soundcloud_client_id.clone();
    }
    if settings.soundcloud_cookies.trim().is_empty() && !prev.soundcloud_cookies.trim().is_empty() {
        settings.soundcloud_cookies = prev.soundcloud_cookies.clone();
    }
    if settings.vk_token.trim().is_empty() {
        settings.vk_cookies.clear();
    } else if settings.vk_cookies.trim().is_empty() && !prev.vk_cookies.trim().is_empty() {
        settings.vk_cookies = prev.vk_cookies.clone();
    }
    if settings.volna_cloud_token.is_empty() && !prev.volna_cloud_token.is_empty() {
        settings.volna_cloud_token = prev.volna_cloud_token.clone();
    }
    if prev.spotify_token_expires_at > settings.spotify_token_expires_at
        && !prev.spotify_access_token.is_empty()
    {
        settings.spotify_access_token = prev.spotify_access_token.clone();
        settings.spotify_token_expires_at = prev.spotify_token_expires_at;
        if !prev.spotify_refresh_token.is_empty() {
            settings.spotify_refresh_token = prev.spotify_refresh_token.clone();
        }
    }
    if settings.spotify_sp_dc != prev.spotify_sp_dc {
        settings.spotify_web_cookies.clear();
    }
    if settings.yandex_token != prev.yandex_token {
        *state.uid.lock().unwrap() = None;
    }
    if settings.soundcloud_oauth_token != prev.soundcloud_oauth_token {
        *state.sc_user_id.lock().unwrap() = None;
    }

    state.db.save_settings(&settings).map_err(|e| e.to_string())?;
    state.audio.set_volume(settings.volume);
    state.audio.set_eq(
        settings.eq_enabled,
        &settings.eq_bands,
        Some(settings.playback_speed),
        Some(settings.reverb_mix),
    );
    state
        .discord_rpc
        .update_config(discord_rpc::RpcConfig::from_addons(&settings.addons_config));

    let net_changed = settings.dpi_bypass_enabled != prev.dpi_bypass_enabled
        || settings.dpi_strategy != prev.dpi_strategy
        || settings.dpi_mode != prev.dpi_mode
        || settings.windivert_preset != prev.windivert_preset
        || settings.dpi_use_doh != prev.dpi_use_doh
        || settings.soundcloud_proxy != prev.soundcloud_proxy
        || settings.spotify_proxy != prev.spotify_proxy;

    if net_changed {
        let proxy_on = settings.dpi_bypass_enabled && (cfg!(not(target_os = "windows")) || settings.dpi_mode != "windivert");
        state.dpi_proxy.update_config(
            proxy_on,
            &settings.dpi_strategy,
            settings.dpi_use_doh,
        );
        #[cfg(target_os = "windows")]
        if !settings.dpi_bypass_enabled || settings.dpi_mode == "builtin" {
            let _ = windivert_dpi::stop();
        }
        let sc_proxy = effective_proxy(&settings.soundcloud_proxy, "", &settings, &state.dpi_proxy);
        if let Ok(new_sc) = soundcloud::build_soundcloud_client(&sc_proxy) {
            *state.sc_client.lock().unwrap() = new_sc;
        }
        let sp_proxy = spotify_effective_proxy(&settings, &state.dpi_proxy);
        if let Ok(new_sp) = spotify::build_spotify_client(&sp_proxy, "") {
            *state.sp_client.lock().unwrap() = new_sp;
        }
    }

    if serde_json::to_string(&settings.hotkeys).ok()
        != serde_json::to_string(&prev.hotkeys).ok()
    {
        apply_global_hotkeys(&app, &settings.hotkeys);
    }

    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
async fn verify_yandex_token(
    state: State<'_, AppState>,
    token: String,
) -> Result<YandexAccountInfo, String> {
    let info = yandex::verify_token(&state.ym_client, &token)
        .await
        .map_err(|e| e.to_string())?;
    *state.uid.lock().unwrap() = Some(info.uid);
    Ok(info)
}

#[tauri::command]
async fn get_wave_tracks(
    state: State<'_, AppState>,
    mood: Option<String>,
    mix_yandex: Option<bool>,
    mix_soundcloud: Option<bool>,
    mix_spotify: Option<bool>,
    mix_youtube: Option<bool>,
    mix_vk: Option<bool>,
) -> Result<Vec<Track>, String> {
    use std::collections::{HashMap, HashSet, VecDeque};

    let mut settings = state.settings.lock().unwrap().clone();
    let should_mix_ym = mix_yandex.unwrap_or(settings.wave_mix_yandex);
    let should_mix_sc = mix_soundcloud.unwrap_or(settings.wave_mix_soundcloud);
    let should_mix_sp = mix_spotify.unwrap_or(settings.wave_mix_spotify);
    let should_mix_yt = mix_youtube.unwrap_or(settings.wave_mix_youtube);
    let should_mix_vk = mix_vk.unwrap_or(settings.wave_mix_vk);

    if !should_mix_ym && !should_mix_sc && !should_mix_sp && !should_mix_yt && !should_mix_vk {
        return Err("Включите хотя бы один источник для волны".into());
    }

    let has_ym_auth = !settings.yandex_token.trim().is_empty();
    let has_sc_auth = !settings.soundcloud_oauth_token.trim().is_empty();
    let has_sp_auth = spotify_user_auth_present(&settings);
    let has_yt_auth = !settings.ytmusic_cookies.trim().is_empty()
        || !settings.ytmusic_account.trim().is_empty()
        || settings.ytmusic_standalone;
    let has_vk_auth = !settings.vk_token.trim().is_empty();

    let eff_mix_ym = should_mix_ym && has_ym_auth;
    let eff_mix_sc = should_mix_sc && has_sc_auth;
    let eff_mix_sp = should_mix_sp && has_sp_auth;
    let eff_mix_yt = should_mix_yt && has_yt_auth;
    let eff_mix_vk = should_mix_vk && has_vk_auth;

    fn shuffle_slice<T>(list: &mut [T], salt: u64) {
        if list.len() <= 1 {
            return;
        }
        let mut s = (chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1) as u64) ^ salt;
        for i in (1..list.len()).rev() {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = (s as usize) % (i + 1);
            list.swap(i, j);
        }
    }

    let mood_key = mood.clone().unwrap_or_else(|| "default".to_string());
    {
        let mut last_mood = state.last_ym_wave_mood.lock().unwrap();
        if last_mood.as_deref() != Some(mood_key.as_str()) {
            *last_mood = Some(mood_key.clone());
            *state.last_ym_wave_id.lock().unwrap() = None;
            *state.last_ym_wave_batch_id.lock().unwrap() = None;
        }
    }

    let recent_wave_seen: HashSet<String> = {
        state.wave_seen_ids.lock().unwrap().iter().cloned().collect()
    };

    // Build taste seeds upfront & shuffle BEFORE .take(...) so every refresh explores fresh artists
    fn push_query(queries: &mut Vec<String>, q: String) {
        let trimmed = q.trim().to_string();
        if !trimmed.is_empty() && !queries.iter().any(|x| x.eq_ignore_ascii_case(&trimmed)) {
            queries.push(trimmed);
        }
    }

    let mut base_queries: Vec<String> = Vec::new();
    let mut base_exclude_ids: HashSet<String> = HashSet::new();
    let mut base_sc_seeds: Vec<String> = Vec::new();
    let mut base_sp_artist_seeds: Vec<String> = Vec::new();

    for t in state.db.get_recent_tracks(30) {
        base_exclude_ids.insert(t.id.clone());
        if t.source == TrackSource::Soundcloud {
            base_sc_seeds.push(t.id.clone());
        } else if t.source == TrackSource::Spotify {
            if let Some(a) = t.artists.first() {
                if !a.id.is_empty() && !a.id.chars().all(|c| c.is_ascii_digit()) {
                    base_sp_artist_seeds.push(a.id.clone());
                }
            }
        }
        if let Some(a) = t.artists.first() {
            push_query(&mut base_queries, a.name.clone());
        }
    }

    for t in state.db.get_local_liked_tracks(None).into_iter().take(40) {
        if t.source == TrackSource::Soundcloud {
            base_sc_seeds.push(t.id.clone());
        }
        if let Some(a) = t.artists.first() {
            push_query(&mut base_queries, a.name.clone());
        }
    }

    let mood_seed = match mood.as_deref() {
        Some("energetic") => "phonk electronic workout",
        Some("calm") => "ambient chill lofi",
        Some("happy") => "indie pop dance",
        Some("sad") => "sad indie acoustic",
        _ => "indie electronic alternative",
    };
    if base_queries.is_empty() {
        push_query(&mut base_queries, mood_seed.to_string());
    }

    shuffle_slice(&mut base_queries, 0xA1_0001);
    shuffle_slice(&mut base_sc_seeds, 0xA1_0002);
    shuffle_slice(&mut base_sp_artist_seeds, 0xA1_0003);

    let (sc_c, sc_alt) = sc_clients(&state);
    let sp_c = state.sp_client.lock().unwrap().clone();
    let last_ym_id = state.last_ym_wave_id.lock().unwrap().clone();
    let cached_sc_uid = *state.sc_user_id.lock().unwrap();

    // 1. Яндекс Музыка (concurrent)
    let ym_fut = async {
        if !eff_mix_ym || settings.yandex_token.is_empty() {
            return Vec::new();
        }
        let mut collected: Vec<Track> = Vec::new();
        if let Ok((ym_tracks, batch_id)) = yandex::get_wave_tracks(
            &state.ym_client,
            &settings.yandex_token,
            mood.as_deref(),
            last_ym_id.as_deref(),
        )
        .await
        {
            if let Some(ref bid) = batch_id {
                *state.last_ym_wave_batch_id.lock().unwrap() = Some(bid.clone());
                if last_ym_id.is_none() {
                    let ym_c = state.ym_client.clone();
                    let tok = settings.yandex_token.clone();
                    let m = mood.clone();
                    let b = bid.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = yandex::send_wave_feedback(
                            &ym_c,
                            &tok,
                            m.as_deref(),
                            Some(&b),
                            "radioStarted",
                            None,
                            None,
                        )
                        .await;
                    });
                }
            }
            let next_cursor = ym_tracks.last().map(|t| t.id.clone());
            let unseen_count = ym_tracks
                .iter()
                .filter(|t| !recent_wave_seen.contains(&t.id))
                .count();
            collected.extend(ym_tracks);

            // Chain 1 more YM rotor batch if too few unseen tracks came back
            if unseen_count < 5 {
                if let Some(cursor) = next_cursor.as_deref() {
                    if let Ok((more_ym, more_bid)) = yandex::get_wave_tracks(
                        &state.ym_client,
                        &settings.yandex_token,
                        mood.as_deref(),
                        Some(cursor),
                    )
                    .await
                    {
                        if let Some(bid) = more_bid {
                            *state.last_ym_wave_batch_id.lock().unwrap() = Some(bid);
                        }
                        for t in more_ym {
                            if !collected.iter().any(|x| x.id == t.id) {
                                collected.push(t);
                            }
                        }
                    }
                }
            }

            enrich_tracks(&state, &settings, &mut collected).await;
            if let Some(last) = collected.last() {
                *state.last_ym_wave_id.lock().unwrap() = Some(last.id.clone());
            }
        }
        if collected.is_empty() {
            for q in base_queries.iter().take(3) {
                if let Ok(found) = yandex::search(&state.ym_client, &settings.yandex_token, q).await {
                    collected.extend(found.into_iter().take(6));
                }
            }
            if collected.is_empty() {
                let mut local_ym = state.db.get_local_liked_tracks(Some("yandex"));
                shuffle_slice(&mut local_ym, 0xA1_0004);
                collected.extend(local_ym.into_iter().take(12));
            }
            if collected.is_empty() {
                if let Ok(landing) = yandex::get_landing(&state.ym_client, &settings.yandex_token).await {
                    collected.extend(landing.chart_tracks);
                }
            }
            enrich_tracks(&state, &settings, &mut collected).await;
        }
        collected
    };

    // 2. SoundCloud Discovery пул (concurrent)
    static SC_WAVE_LIKED_CACHE: once_cell::sync::Lazy<
        std::sync::Mutex<Option<(std::time::Instant, String, Vec<Track>)>>,
    > = once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));

    let sc_queries = base_queries.clone();
    let sc_fut = async {
        let mut pool: Vec<Track> = Vec::new();
        if !eff_mix_sc {
            return (pool, None::<String>, None::<u64>);
        }
        let sc_tok = settings.soundcloud_oauth_token.trim().to_string();
        let mut cid = settings.soundcloud_client_id.clone();
        let mut new_cid: Option<String> = None;
        if cid.is_empty() {
            let found = match soundcloud::discover_client_id(&sc_c).await {
                Ok(c) if !c.is_empty() => Ok(c),
                _ => soundcloud::discover_client_id(&sc_alt).await,
            };
            if let Ok(found_cid) = found {
                cid = found_cid.clone();
                new_cid = Some(found_cid);
            }
        }

        let mut sc_seeds = base_sc_seeds.clone();
        let mut sc_q = sc_queries;
        let mut discovered_uid: Option<u64> = None;
        let mut sc_liked_backup: Vec<Track> = Vec::new();

        if !sc_tok.is_empty() {
            let cached_sc_liked = {
                let g = SC_WAVE_LIKED_CACHE.lock().unwrap();
                g.as_ref().and_then(|(ts, tok, list)| {
                    if tok == &sc_tok && ts.elapsed() < std::time::Duration::from_secs(1800) {
                        Some(list.clone())
                    } else {
                        None
                    }
                })
            };

            let liked_res = if let Some(list) = cached_sc_liked {
                Ok(list)
            } else if !cid.is_empty() {
                let sc_uid = match cached_sc_uid {
                    Some(id) => Some(id),
                    None => {
                        let v = match soundcloud::verify_token(&sc_c, &cid, &sc_tok).await {
                            Ok(info) => Ok(info),
                            Err(_) => soundcloud::verify_token(&sc_alt, &cid, &sc_tok).await,
                        };
                        v.ok().map(|info| {
                            discovered_uid = Some(info.id);
                            info.id
                        })
                    }
                };
                if let Some(uid) = sc_uid {
                    let res = match soundcloud::get_liked_tracks(&sc_c, &cid, &sc_tok, uid).await {
                        Ok(list) => Ok(list),
                        Err(_) => soundcloud::get_liked_tracks(&sc_alt, &cid, &sc_tok, uid).await,
                    };
                    if let Ok(ref list) = res {
                        *SC_WAVE_LIKED_CACHE.lock().unwrap() =
                            Some((std::time::Instant::now(), sc_tok.clone(), list.clone()));
                    }
                    res
                } else {
                    Err(anyhow::anyhow!("no sc uid"))
                }
            } else {
                Err(anyhow::anyhow!("no sc cid"))
            };

            if let Ok(mut liked) = liked_res {
                shuffle_slice(&mut liked, 0x5C_1001);
                sc_liked_backup = liked.iter().filter(|t| t.available).take(20).cloned().collect();
                for t in liked.into_iter().take(12) {
                    if sc_seeds.len() < 4 && !sc_seeds.contains(&t.id) {
                        sc_seeds.push(t.id.clone());
                    }
                    if let Some(a) = t.artists.first() {
                        push_query(&mut sc_q, a.name.clone());
                    }
                }
            }
        }

        shuffle_slice(&mut sc_seeds, 0x5C_2002);
        shuffle_slice(&mut sc_q, 0x5C_3003);

        if !cid.is_empty() {
            for tid in sc_seeds.iter().take(2) {
                let rel_res = match soundcloud::get_related_tracks(&sc_c, &cid, &sc_tok, tid, 14).await {
                    Ok(v) => Ok(v),
                    Err(_) => soundcloud::get_related_tracks(&sc_alt, &cid, &sc_tok, tid, 14).await,
                };
                if let Ok(rel) = rel_res {
                    pool.extend(rel.into_iter().filter(|t| t.available));
                }
            }

            for q in sc_q.iter().take(3) {
                if pool.len() >= 18 {
                    break;
                }
                let search_res = match soundcloud::search_tracks(&sc_c, &cid, &sc_tok, q).await {
                    Ok(v) => Ok(v),
                    Err(_) => soundcloud::search_tracks(&sc_alt, &cid, &sc_tok, q).await,
                };
                if let Ok(found) = search_res {
                    pool.extend(found.into_iter().filter(|t| t.available).take(7));
                }
            }

            // Stale client_id self-heal
            if pool.is_empty() && new_cid.is_none() {
                let refreshed = match soundcloud::discover_client_id(&sc_c).await {
                    Ok(c) if !c.is_empty() => Ok(c),
                    _ => soundcloud::discover_client_id(&sc_alt).await,
                };
                if let Ok(fresh_cid) = refreshed {
                    if fresh_cid != cid {
                        cid = fresh_cid.clone();
                        new_cid = Some(fresh_cid);
                        if let Some(tid) = sc_seeds.first() {
                            let rel_res = match soundcloud::get_related_tracks(&sc_c, &cid, &sc_tok, tid, 14).await {
                                Ok(v) => Ok(v),
                                Err(_) => soundcloud::get_related_tracks(&sc_alt, &cid, &sc_tok, tid, 14).await,
                            };
                            if let Ok(rel) = rel_res {
                                pool.extend(rel.into_iter().filter(|t| t.available));
                            }
                        }
                        for q in sc_q.iter().take(2) {
                            if pool.len() >= 18 {
                                break;
                            }
                            let search_res = match soundcloud::search_tracks(&sc_c, &cid, &sc_tok, q).await {
                                Ok(v) => Ok(v),
                                Err(_) => soundcloud::search_tracks(&sc_alt, &cid, &sc_tok, q).await,
                            };
                            if let Ok(found) = search_res {
                                pool.extend(found.into_iter().filter(|t| t.available).take(7));
                            }
                        }
                    }
                }
            }
        }

        if pool.len() < 6 && !sc_liked_backup.is_empty() {
            pool.extend(sc_liked_backup);
        }

        // EU VPS SoundCloud search fallback when direct SC API is unreachable/blocked
        if pool.len() < 6 {
            let mut vps_queries: Vec<String> = sc_q.iter().take(2).cloned().collect();
            if vps_queries.is_empty() {
                vps_queries.push(String::new());
            }
            for artist_q in vps_queries {
                if pool.len() >= 14 {
                    break;
                }
                let req_fut = if !artist_q.is_empty() {
                    state
                        .ym_client
                        .get("https://eu.volnamusic.online/music/search")
                        .query(&[("q", artist_q.as_str()), ("sources", "soundcloud")])
                } else {
                    state
                        .ym_client
                        .get("https://eu.volnamusic.online/music/chart")
                        .query(&[("genre", "all")])
                };
                if let Ok(resp) = req_fut.timeout(std::time::Duration::from_secs(10)).send().await {
                    if let Ok(val) = resp.json::<serde_json::Value>().await {
                        if let Some(arr) = val["tracks"].as_array() {
                            for item in arr.iter().take(12) {
                                let title = item["title"].as_str().unwrap_or("").trim().to_string();
                                let artist = item["artist"].as_str().unwrap_or("Unknown").trim().to_string();
                                let id = item["id"].as_str().unwrap_or("").trim().to_string();
                                if title.is_empty() || !id.starts_with("sc:") {
                                    continue;
                                }
                                pool.push(Track {
                                    id,
                                    source: TrackSource::Soundcloud,
                                    title,
                                    version: None,
                                    artists: vec![Artist { id: String::new(), name: artist, cover_url: None }],
                                    album: None,
                                    cover_url: item["cover_url"].as_str().map(|s| s.to_string()),
                                    duration_ms: item["duration_ms"].as_u64().unwrap_or(180_000),
                                    explicit: false,
                                    available: true,
                                    bitrate: None,
                                    codec: None,
                                    fckcensor_applied: false,
                                    play_count: item["play_count"].as_u64(),
                                    slopless: None,
                                    stream_url: None,
                                    share_url: None,
                                    background_video_url: None,
                                });
                            }
                        }
                    }
                }
            }
        }

        shuffle_slice(&mut pool, 0x5C_0001);
        (pool, new_cid, discovered_uid)
    };

    // 3. Spotify Discovery пул (concurrent)
    static SP_WAVE_LIKED_CACHE: once_cell::sync::Lazy<
        std::sync::Mutex<Option<(std::time::Instant, String, Vec<Track>)>>,
    > = once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));

    let sp_queries = base_queries.clone();
    let sp_fut = async {
        let mut pool: Vec<Track> = Vec::new();
        if !eff_mix_sp {
            return pool;
        }
        let sp_tok = ensure_spotify_token(&state, &sp_c).await;
        let mut sp_seeds = base_sp_artist_seeds.clone();
        let mut sp_q = sp_queries;
        let mut liked_backup: Vec<Track> = Vec::new();

        if !sp_tok.is_empty() {
            let cached_sp_liked = {
                let g = SP_WAVE_LIKED_CACHE.lock().unwrap();
                g.as_ref().and_then(|(ts, tok, list)| {
                    if tok == &sp_tok && ts.elapsed() < std::time::Duration::from_secs(1800) {
                        Some(list.clone())
                    } else {
                        None
                    }
                })
            };
            let liked_res = match cached_sp_liked {
                Some(list) => Ok(list),
                None => match spotify::get_liked_tracks(&sp_c, &sp_tok).await {
                    Ok(list) => {
                        *SP_WAVE_LIKED_CACHE.lock().unwrap() =
                            Some((std::time::Instant::now(), sp_tok.clone(), list.clone()));
                        Ok(list)
                    }
                    Err(e) => Err(e),
                },
            };
            if let Ok(mut liked) = liked_res {
                shuffle_slice(&mut liked, 0x59_1001);
                liked_backup = liked.iter().filter(|t| t.available).take(20).cloned().collect();
                for t in liked.into_iter().take(12) {
                    if let Some(a) = t.artists.first() {
                        if !a.id.is_empty() && sp_seeds.len() < 4 && !sp_seeds.contains(&a.id) {
                            sp_seeds.push(a.id.clone());
                        }
                        push_query(&mut sp_q, a.name.clone());
                    }
                }
            }
            let sp_t = settings
                .spotify_web_cookies
                .split(';')
                .filter_map(|p| p.trim().strip_prefix("sp_t="))
                .next()
                .unwrap_or("")
                .to_string();
            if let Ok(home_recs) = spotify::get_home_recommended_tracks(&sp_c, &sp_tok, &sp_t).await {
                pool.extend(home_recs.into_iter().filter(|t| t.available));
            }
        }

        shuffle_slice(&mut sp_seeds, 0x59_2002);
        shuffle_slice(&mut sp_q, 0x59_3003);

        if !sp_tok.is_empty() && pool.len() < 12 {
            for aid in sp_seeds.iter().take(2) {
                if let Ok(rel) = spotify::get_related_tracks_for_artist(&sp_c, &sp_tok, aid).await {
                    pool.extend(rel.into_iter().filter(|t| t.available));
                }
            }
        }

        for q in sp_q.iter().take(3) {
            if pool.len() >= 18 {
                break;
            }
            let disc = spotify::get_deezer_discovery(&sp_c, q, 8)
                .await
                .unwrap_or_default();
            let extra = if disc.is_empty() {
                if !sp_tok.is_empty() {
                    spotify::search_tracks(&sp_c, &sp_tok, q, 6)
                        .await
                        .unwrap_or_default()
                } else {
                    spotify::search_tracks_fallback(&sp_c, q, 6)
                        .await
                        .unwrap_or_default()
                }
            } else {
                disc
            };
            pool.extend(extra.into_iter().filter(|t| t.available));
        }

        if pool.len() < 6 && !liked_backup.is_empty() {
            pool.extend(liked_backup.iter().cloned());
        }
        if pool.is_empty() && liked_backup.is_empty() {
            let disc_top = spotify::get_deezer_discovery(&sp_c, "top hits", 12)
                .await
                .unwrap_or_default();
            if !disc_top.is_empty() {
                pool.extend(disc_top.into_iter().filter(|t| t.available));
            } else if let Ok(fb) = spotify::search_tracks_fallback(&sp_c, "top hits", 12).await {
                pool.extend(fb.into_iter().filter(|t| t.available));
            }
        }
        shuffle_slice(&mut pool, 0x59_0002);
        pool
    };

    let yt_queries = base_queries.clone();
    let yt_c = state.sp_client.lock().unwrap().clone();
    let yt_mood_q = mood.as_deref().unwrap_or("hits").to_string();
    let yt_fut = async move {
        let mut pool: Vec<Track> = Vec::new();
        if !eff_mix_yt {
            return pool;
        }
        let mut qs = yt_queries;
        if qs.is_empty() {
            qs.push(yt_mood_q);
        }
        for q in qs.iter().take(2) {
            if let Ok(res) = ytmusic::search_tracks(&yt_c, q, 8).await {
                pool.extend(res);
            }
        }
        shuffle_slice(&mut pool, 0x59_0004);
        pool
    };

    let vk_tok = settings.vk_token.clone();
    let vk_cached = {
        let mem = {
            let g = state.vk_liked_cache.lock().unwrap();
            g.as_ref().and_then(|(ts, tok, list)| {
                if tok == &vk_tok && ts.elapsed() < std::time::Duration::from_secs(86400) {
                    Some(list.clone())
                } else {
                    None
                }
            })
        };
        mem.or_else(|| {
            if vk_tok.trim().is_empty() {
                None
            } else {
                state.db.load_vk_liked_cache(&vk_tok).map(|(list, _, _, _, _)| list)
            }
        })
    };
    let vk_fut = async move {
        let mut pool: Vec<Track> = Vec::new();
        if !eff_mix_vk || vk_tok.trim().is_empty() {
            return (pool, None::<Vec<Track>>);
        }
        // НИКОГДА не дёргаем VK API автоматически из «Моей волны», чтобы не заморозить аккаунт.
        // Используем только уже загруженные/закэшированные в памяти или SQLite треки VK.
        if let Some(mut liked) = vk_cached {
            shuffle_slice(&mut liked, 0x59_0005);
            pool.extend(liked.into_iter().take(18));
        }
        shuffle_slice(&mut pool, 0x59_0006);
        (pool, None::<Vec<Track>>)
    };

    let (ym_raw, (sc_raw, new_sc_cid, new_sc_uid), sp_raw, yt_raw, (vk_raw, new_vk_cache)) =
        tokio::join!(ym_fut, sc_fut, sp_fut, yt_fut, vk_fut);

    if let Some(list) = new_vk_cache {
        let mut g = state.vk_liked_cache.lock().unwrap();
        if g.is_none() {
            *g = Some((std::time::Instant::now(), settings.vk_token.clone(), list));
        }
    }

    if let Some(cid) = new_sc_cid {
        settings.soundcloud_client_id = cid.clone();
        let mut s = state.settings.lock().unwrap();
        s.soundcloud_client_id = cid;
        let _ = state.db.save_settings(&s);
    }
    if let Some(uid) = new_sc_uid {
        *state.sc_user_id.lock().unwrap() = Some(uid);
    }

    // Deduplicate across all pools, filtering out disliked tracks & preferring unseen tracks first
    let (disliked_keys, disliked_sigs) = state.db.get_disliked_sets();
    let dedup_pool = |raw: Vec<Track>,
                      seen_ids: &mut HashSet<String>,
                      seen_norm: &mut HashSet<String>|
     -> Vec<Track> {
        let mut fresh = Vec::new();
        let mut fallback = Vec::new();
        for t in raw {
            let src_str = match t.source {
                TrackSource::Yandex => "yandex",
                TrackSource::Soundcloud => "soundcloud",
                TrackSource::Spotify => "spotify",
                TrackSource::Youtube => "youtube",
                TrackSource::Vk => "vk",
            };
            let dk = format!("{src_str}:{}", t.id);
            let k = format!(
                "{}|{}",
                t.artists
                    .first()
                    .map(|a| a.name.trim().to_lowercase())
                    .unwrap_or_default(),
                t.title.trim().to_lowercase()
            );
            if disliked_keys.contains(&dk) || disliked_sigs.contains(&k) {
                continue;
            }
            if !seen_ids.insert(t.id.clone()) || !seen_norm.insert(k) {
                continue;
            }
            if !recent_wave_seen.contains(&t.id) && !base_exclude_ids.contains(&t.id) {
                fresh.push(t);
            } else {
                fallback.push(t);
            }
        }
        if fresh.len() >= 4 {
            fresh
        } else {
            fresh.extend(fallback);
            fresh
        }
    };

    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut seen_norm: HashSet<String> = HashSet::new();
    let ym_pool = dedup_pool(ym_raw, &mut seen_ids, &mut seen_norm);
    let sc_pool = dedup_pool(sc_raw, &mut seen_ids, &mut seen_norm);
    let sp_pool = dedup_pool(sp_raw, &mut seen_ids, &mut seen_norm);
    let yt_pool = dedup_pool(yt_raw, &mut seen_ids, &mut seen_norm);
    let vk_pool = dedup_pool(vk_raw, &mut seen_ids, &mut seen_norm);

    // 5. Равное перемешивание (1:1:1 / 1:1 / 100%) строго из авторизованных и включённых источников
    let mut queues: Vec<VecDeque<Track>> = Vec::new();
    if eff_mix_ym && !ym_pool.is_empty() {
        queues.push(VecDeque::from(ym_pool));
    }
    if eff_mix_sc && !sc_pool.is_empty() {
        queues.push(VecDeque::from(sc_pool));
    }
    if eff_mix_sp && !sp_pool.is_empty() {
        queues.push(VecDeque::from(sp_pool));
    }
    if eff_mix_yt && !yt_pool.is_empty() {
        queues.push(VecDeque::from(yt_pool));
    }
    if eff_mix_vk && !vk_pool.is_empty() {
        queues.push(VecDeque::from(vk_pool));
    }

    let primary_artist_key = |t: &Track| -> String {
        t.artists
            .first()
            .map(|a| a.name.trim().to_lowercase())
            .unwrap_or_default()
    };

    let mut mixed: Vec<Track> = Vec::with_capacity(12);
    let mut overflow: Vec<Track> = Vec::new();
    let mut artist_counts: HashMap<String, usize> = HashMap::new();
    let mut last_artist = String::new();

    while mixed.len() < 12 && !queues.is_empty() {
        let mut next_queues = Vec::with_capacity(queues.len());
        for mut q in queues {
            let mut picked_idx: Option<usize> = None;
            for (idx, cand) in q.iter().enumerate() {
                let ak = primary_artist_key(cand);
                let cnt = if ak.is_empty() { 0 } else { *artist_counts.get(&ak).unwrap_or(&0) };
                if cnt < 2 && (ak.is_empty() || ak != last_artist) {
                    picked_idx = Some(idx);
                    break;
                }
            }
            if picked_idx.is_none() {
                for (idx, cand) in q.iter().enumerate() {
                    let ak = primary_artist_key(cand);
                    let cnt = if ak.is_empty() { 0 } else { *artist_counts.get(&ak).unwrap_or(&0) };
                    if cnt < 2 {
                        picked_idx = Some(idx);
                        break;
                    }
                }
            }

            if let Some(idx) = picked_idx {
                if let Some(t) = q.remove(idx) {
                    let ak = primary_artist_key(&t);
                    if !ak.is_empty() {
                        *artist_counts.entry(ak.clone()).or_insert(0) += 1;
                        last_artist = ak;
                    }
                    mixed.push(t);
                    if mixed.len() >= 12 {
                        break;
                    }
                }
            } else {
                overflow.extend(q.drain(..));
            }
            if !q.is_empty() {
                next_queues.push(q);
            }
        }
        queues = next_queues;
    }

    if mixed.len() < 12 && !overflow.is_empty() {
        let mut deferred = Vec::new();
        for t in overflow {
            if mixed.len() >= 12 {
                break;
            }
            let ak = primary_artist_key(&t);
            let cnt = if ak.is_empty() { 0 } else { *artist_counts.get(&ak).unwrap_or(&0) };
            if cnt < 2 {
                if !ak.is_empty() {
                    *artist_counts.entry(ak).or_insert(0) += 1;
                }
                mixed.push(t);
            } else {
                deferred.push(t);
            }
        }
        for t in deferred {
            if mixed.len() >= 12 {
                break;
            }
            mixed.push(t);
        }
    }

    if mixed.is_empty() {
        let seed_artist = base_queries.first().cloned().unwrap_or_default();
        let req_fut = if !seed_artist.is_empty() {
            sc_c.get("https://eu.volnamusic.online/music/wave")
                .query(&[("mode", "artist"), ("artist", seed_artist.as_str())])
        } else {
            sc_c.get("https://eu.volnamusic.online/music/chart")
                .query(&[("genre", "all")])
        };
        if let Ok(resp) = req_fut.timeout(std::time::Duration::from_secs(10)).send().await {
            if let Ok(val) = resp.json::<serde_json::Value>().await {
                if let Some(arr) = val["tracks"].as_array() {
                    for item in arr.iter().take(16) {
                        let title = item["title"].as_str().unwrap_or("").trim().to_string();
                        let artist = item["artist"].as_str().unwrap_or("Unknown").trim().to_string();
                        let id = item["id"].as_str().unwrap_or("").trim().to_string();
                        if title.is_empty() || id.is_empty() {
                            continue;
                        }
                        let sig = format!("{}|{}", artist.to_lowercase(), title.to_lowercase());
                        if disliked_sigs.contains(&sig) || disliked_keys.contains(&format!("soundcloud:{id}")) {
                            continue;
                        }
                        mixed.push(Track {
                            id,
                            source: TrackSource::Soundcloud,
                            title,
                            version: None,
                            artists: vec![Artist { id: String::new(), name: artist, cover_url: None }],
                            album: None,
                            cover_url: item["cover_url"].as_str().map(|s| s.to_string()),
                            duration_ms: item["duration_ms"].as_u64().unwrap_or(180_000),
                            explicit: false,
                            available: true,
                            bitrate: None,
                            codec: None,
                            fckcensor_applied: false,
                            play_count: item["play_count"].as_u64(),
                            slopless: None,
                            stream_url: None,
                            share_url: None,
                            background_video_url: None,
                        });
                    }
                }
            }
        }
    }

    if mixed.is_empty() {
        return Err("Не удалось подобрать треки — проверьте подключение к выбранным сервисам".into());
    }

    {
        let mut guard = state.wave_seen_ids.lock().unwrap();
        for t in &mixed {
            guard.push_back(t.id.clone());
        }
        while guard.len() > 200 {
            guard.pop_front();
        }
    }

    Ok(mixed)
}
#[tauri::command]
fn get_cached_track_audio_b64(state: State<'_, AppState>, track_key: String) -> Result<String, String> {
    use base64::Engine as _;
    let guard = state.audio_cache.lock().unwrap();
    let found = guard
        .iter()
        .rev()
        .find(|(k, _, _, _)| k == &track_key)
        .or_else(|| guard.last());
    let Some((_, bytes, _, _)) = found else {
        return Err("Аудио трека ещё не кэшировано".to_string());
    };
    Ok(base64::engine::general_purpose::STANDARD.encode(&**bytes))
}

#[tauri::command]
async fn wave_feedback(
    state: State<'_, AppState>,
    mood: Option<String>,
    feedback_type: String,
    track_id: Option<String>,
    total_played_sec: Option<f64>,
) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    if token.is_empty() {
        return Ok(());
    }
    if let Some(ref tid) = track_id {
        if tid.starts_with("sc:") || tid.starts_with("sp:") {
            return Ok(());
        }
    }
    let batch_id = state.last_ym_wave_batch_id.lock().unwrap().clone();
    let _ = yandex::send_wave_feedback(
        &state.ym_client,
        &token,
        mood.as_deref(),
        batch_id.as_deref(),
        &feedback_type,
        track_id.as_deref(),
        total_played_sec,
    )
    .await;
    Ok(())
}

#[tauri::command]
async fn get_landing(state: State<'_, AppState>) -> Result<LandingData, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.yandex_token.is_empty() {
        return Err("Токен Яндекс Музыки не задан".into());
    }
    let mut landing = yandex::get_landing(&state.ym_client, &settings.yandex_token)
        .await
        .map_err(|e| e.to_string())?;
    enrich_tracks(&state, &settings, &mut landing.chart_tracks).await;
    Ok(landing)
}

#[tauri::command]
async fn get_album_detail(
    state: State<'_, AppState>,
    album_id: String,
) -> Result<AlbumDetail, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    if album_id.starts_with("sc_likes:") {
        let (sc_c, sc_alt) = sc_clients(&state);
        if settings.soundcloud_client_id.is_empty() {
            if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                settings.soundcloud_client_id = cid.clone();
                let mut s = state.settings.lock().unwrap();
                s.soundcloud_client_id = cid;
                let _ = state.db.save_settings(&s);
            }
        }
        return soundcloud::get_user_likes_as_album(
            &sc_c,
            Some(&sc_alt),
            &settings.soundcloud_client_id,
            &settings.soundcloud_oauth_token,
            &album_id,
        )
        .await
        .map_err(|e| e.to_string());
    }
    if album_id.starts_with("scpl:") {
        let sc_c = state.sc_client.lock().unwrap().clone();
        if settings.soundcloud_client_id.is_empty() {
            if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                settings.soundcloud_client_id = cid.clone();
                let mut s = state.settings.lock().unwrap();
                s.soundcloud_client_id = cid;
                let _ = state.db.save_settings(&s);
            }
        }
        return soundcloud::get_playlist_as_album(
            &sc_c,
            &settings.soundcloud_client_id,
            &settings.soundcloud_oauth_token,
            &album_id,
        )
        .await
        .map_err(|e| e.to_string());
    }
    if album_id.starts_with("sp:") || !album_id.chars().all(|c| c.is_ascii_digit()) {
        return spotify_with_auth(&state, |c, tok| {
            let id = album_id.clone();
            async move { spotify::get_album_detail(&c, &tok, &id).await }
        })
        .await;
    }

    let mut detail = match yandex::get_album_tracks(&state.ym_client, &settings.yandex_token, &album_id).await {
        Ok(d) => d,
        Err(e) => {
            if settings.fckcensor_enabled {
                if let Some(rebuilt) = state.fckcensor.build_album_detail_from_remote(&album_id) {
                    rebuilt
                } else {
                    return Err(e.to_string());
                }
            } else {
                return Err(e.to_string());
            }
        }
    };

    if settings.fckcensor_enabled {
        let existing_ids: std::collections::HashSet<String> =
            detail.tracks.iter().map(|t| t.id.clone()).collect();
        let missing_ids = state
            .fckcensor
            .get_album_missing_track_ids(&album_id, &existing_ids);
        let fetched_missing = if !missing_ids.is_empty() && !settings.yandex_token.is_empty() {
            yandex::get_tracks_meta(&state.ym_client, &settings.yandex_token, &missing_ids)
                .await
                .unwrap_or_default()
        } else {
            vec![]
        };
        state.fckcensor.apply_to_album_detail(&mut detail, fetched_missing);
    }

    enrich_tracks(&state, &settings, &mut detail.tracks).await;
    Ok(detail)
}

#[tauri::command]
async fn get_recent_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    Ok(state.db.get_recent_tracks(12))
}

#[tauri::command]
async fn get_artist_detail(
    state: State<'_, AppState>,
    source: TrackSource,
    artist_id: String,
) -> Result<ArtistDetail, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    match source {
        TrackSource::Yandex => {
            let mut detail =
                yandex::get_artist_detail(&state.ym_client, &settings.yandex_token, &artist_id)
                    .await
                    .map_err(|e| e.to_string())?;
            enrich_tracks(&state, &settings, &mut detail.top_tracks).await;
            Ok(detail)
        }
        TrackSource::Soundcloud => {
            let sc_c = state.sc_client.lock().unwrap().clone();
            if settings.soundcloud_client_id.is_empty() {
                if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                    settings.soundcloud_client_id = cid.clone();
                    let mut s = state.settings.lock().unwrap();
                    s.soundcloud_client_id = cid;
                    let _ = state.db.save_settings(&s);
                }
            }
            soundcloud::get_artist_detail(
                &sc_c,
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
                &artist_id,
            )
            .await
            .map_err(|e| e.to_string())
        }
        TrackSource::Spotify => {
            spotify_with_auth(&state, |c, tok| {
                let id = artist_id.clone();
                async move { spotify::get_artist_detail(&c, &tok, &id).await }
            })
            .await
        }
        TrackSource::Youtube | TrackSource::Vk => {
            Err("Профиль артиста пока поддерживается для ЯМ, Spotify и SoundCloud".to_string())
        }
    }
}

#[tauri::command]
async fn get_artist_detail_platform(
    state: State<'_, AppState>,
    artist_id: String,
    source: TrackSource,
    platform: TrackSource,
    artist_name: Option<String>,
) -> Result<Option<ArtistDetail>, String> {
    if source == platform {
        return get_artist_detail(state, source, artist_id).await.map(Some);
    }

    let name = match artist_name.filter(|s| !s.trim().is_empty()) {
        Some(n) => n,
        None => get_artist_detail(state.clone(), source, artist_id)
            .await?
            .name,
    };

    let mut settings = state.settings.lock().unwrap().clone();
    match platform {
        TrackSource::Yandex => {
            let Some(ym_id) = yandex::search_artist_id(&state.ym_client, &settings.yandex_token, &name)
                .await
                .map_err(|e| e.to_string())?
            else {
                return Ok(None);
            };
            let mut detail =
                yandex::get_artist_detail(&state.ym_client, &settings.yandex_token, &ym_id)
                    .await
                    .map_err(|e| e.to_string())?;
            enrich_tracks(&state, &settings, &mut detail.top_tracks).await;
            Ok(Some(detail))
        }
        TrackSource::Soundcloud => {
            let sc_c = state.sc_client.lock().unwrap().clone();
            if settings.soundcloud_client_id.is_empty() {
                if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                    settings.soundcloud_client_id = cid.clone();
                    let mut s = state.settings.lock().unwrap();
                    s.soundcloud_client_id = cid;
                    let _ = state.db.save_settings(&s);
                }
            }
            if settings.soundcloud_client_id.is_empty() {
                return Err("Не удалось инициализировать SoundCloud".into());
            }
            let Some(sc_id) = soundcloud::search_artist_id(
                &sc_c,
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
                &name,
            )
            .await
            .map_err(|e| e.to_string())?
            else {
                return Ok(None);
            };
            let detail = soundcloud::get_artist_detail(
                &sc_c,
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
                &sc_id,
            )
            .await
            .map_err(|e| e.to_string())?;
            Ok(Some(detail))
        }
        TrackSource::Spotify => {
            let has_sp_auth = !settings.spotify_access_token.trim().is_empty()
                || !settings.spotify_sp_dc.trim().is_empty()
                || !settings.spotify_refresh_token.trim().is_empty();
            if !has_sp_auth {
                return Err("AUTH_REQUIRED:Spotify".into());
            }
            let name_q = name.clone();
            let sp_id_opt = spotify_with_auth(&state, |c, tok| {
                let q = name_q.clone();
                async move { spotify::search_artist_id(&c, &tok, &q).await }
            })
            .await?;
            let Some(sp_id) = sp_id_opt else {
                return Ok(None);
            };
            let detail = spotify_with_auth(&state, |c, tok| {
                let id = sp_id.clone();
                async move { spotify::get_artist_detail(&c, &tok, &id).await }
            })
            .await?;
            Ok(Some(detail))
        }
        TrackSource::Youtube | TrackSource::Vk => Ok(None),
    }
}

#[tauri::command]
async fn dislike_track(
    state: State<'_, AppState>,
    track_id: String,
    source: Option<String>,
    title: Option<String>,
    artist: Option<String>,
) -> Result<(), String> {
    let src = source.unwrap_or_else(|| "yandex".to_string());
    let _ = state.db.add_disliked_track(
        &src,
        &track_id,
        artist.as_deref().unwrap_or(""),
        title.as_deref().unwrap_or(""),
    );
    if src.eq_ignore_ascii_case("yandex") {
        let token = state.settings.lock().unwrap().yandex_token.clone();
        if !token.trim().is_empty() {
            if let Ok(uid) = ensure_uid(&state, &token).await {
                let _ = yandex::dislike_track(&state.ym_client, &token, uid, &track_id).await;
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn list_custom_playlists(state: State<'_, AppState>) -> Result<Vec<CustomPlaylist>, String> {
    Ok(state.db.list_custom_playlists())
}

#[tauri::command]
async fn create_custom_playlist(
    state: State<'_, AppState>,
    title: String,
) -> Result<CustomPlaylist, String> {
    state
        .db
        .create_custom_playlist(&title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_custom_playlist_cover(
    state: State<'_, AppState>,
    playlist_id: String,
    cover_url: String,
) -> Result<(), String> {
    state
        .db
        .set_custom_playlist_cover(&playlist_id, &cover_url)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn add_track_to_custom_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<(), String> {
    state
        .db
        .add_track_to_custom_playlist(&playlist_id, &track)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn remove_track_from_custom_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    state
        .db
        .remove_track_from_custom_playlist(&playlist_id, &track_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_custom_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<(), String> {
    state
        .db
        .delete_custom_playlist(&playlist_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_liked_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let settings = state.settings.lock().unwrap().clone();
    let local_ym = state.db.get_local_liked_tracks(Some("yandex"));
    let mut tracks = if !settings.yandex_token.is_empty() {
        let uid = ensure_uid(&state, &settings.yandex_token).await?;
        yandex::get_liked_tracks(&state.ym_client, &settings.yandex_token, uid)
            .await
            .unwrap_or_default()
    } else {
        vec![]
    };

    let mut seen: std::collections::HashSet<String> = tracks.iter().map(|t| t.id.clone()).collect();
    let mut merged = Vec::with_capacity(local_ym.len() + tracks.len());
    for lt in local_ym {
        if seen.insert(lt.id.clone()) {
            merged.push(lt);
        }
    }
    merged.extend(tracks.drain(..));
    enrich_tracks(&state, &settings, &mut merged).await;
    Ok(merged)
}

#[tauri::command]
async fn get_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.yandex_token.is_empty() {
        return Ok(vec![]);
    }
    let uid = ensure_uid(&state, &settings.yandex_token).await?;
    yandex::get_playlists(&state.ym_client, &settings.yandex_token, uid)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_pinned_artists(state: State<'_, AppState>) -> Result<Vec<PinnedArtist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.yandex_token.is_empty() {
        return Ok(Vec::new());
    }
    let Ok(uid) = ensure_uid(&state, &settings.yandex_token).await else {
        return Ok(Vec::new());
    };
    let ym_list = yandex::get_liked_artists(&state.ym_client, &settings.yandex_token, uid)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|a| PinnedArtist {
            id: a.id,
            name: a.name,
            cover_url: a.cover_url,
            source: TrackSource::Yandex,
        })
        .collect::<Vec<_>>();
    Ok(ym_list)
}

#[tauri::command]
async fn get_spotify_chart(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !spotify_user_auth_present(&settings) {
        return Ok(vec![]);
    }
    spotify_with_auth(&state, |c, tok| async move {
        spotify::get_chart_tracks(&c, &tok).await
    })
    .await
}

#[tauri::command]
async fn get_spotify_recommendations(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !spotify_user_auth_present(&settings) {
        return Ok(vec![]);
    }
    let sp_t = settings
        .spotify_web_cookies
        .split(';')
        .filter_map(|p| p.trim().strip_prefix("sp_t="))
        .next()
        .unwrap_or("")
        .to_string();
    spotify_with_auth(&state, |c, tok| {
        let sp_t = sp_t.clone();
        async move { spotify::get_home_recommended_tracks(&c, &tok, &sp_t).await }
    })
    .await
}

#[tauri::command]
async fn get_home_playlists(
    state: State<'_, AppState>,
    platform: TrackSource,
) -> Result<Vec<Playlist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    match platform {
        TrackSource::Yandex => {
            if settings.yandex_token.trim().is_empty() {
                return Err("AUTH_REQUIRED:Yandex".into());
            }
            let landing = yandex::get_landing(&state.ym_client, &settings.yandex_token)
                .await
                .map_err(|e| e.to_string())?;
            Ok(landing.personal_playlists)
        }
        TrackSource::Spotify => {
            if !spotify_user_auth_present(&settings) {
                return Err("AUTH_REQUIRED:Spotify".into());
            }
            let sp_t = settings
                .spotify_web_cookies
                .split(';')
                .filter_map(|p| p.trim().strip_prefix("sp_t="))
                .next()
                .unwrap_or("")
                .to_string();
            spotify_with_auth(&state, |c, tok| {
                let spt = sp_t.clone();
                async move { spotify::get_home_playlists(&c, &tok, &spt).await }
            })
            .await
        }
        TrackSource::Soundcloud | TrackSource::Youtube | TrackSource::Vk => Ok(Vec::new()),
    }
}

#[tauri::command]
async fn get_soundcloud_pinned_artists(state: State<'_, AppState>) -> Result<Vec<Artist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.soundcloud_oauth_token.trim().is_empty() {
        return Ok(Vec::new());
    }
    let (sc_c, sc_alt) = sc_clients(&state);
    let mut cid = settings.soundcloud_client_id.clone();
    if cid.is_empty() {
        cid = soundcloud::discover_client_id(&sc_c)
            .await
            .or_else(|_| Err(()))
            .unwrap_or_default();
        if cid.is_empty() {
            cid = soundcloud::discover_client_id(&sc_alt).await.unwrap_or_default();
        }
    }
    let cached_uid = *state.sc_user_id.lock().unwrap();
    let uid = match cached_uid {
        Some(id) => id,
        None => {
            let info = match soundcloud::verify_token(&sc_c, &cid, &settings.soundcloud_oauth_token).await {
                Ok(i) => i,
                Err(_) => soundcloud::verify_token(&sc_alt, &cid, &settings.soundcloud_oauth_token)
                    .await
                    .map_err(|e| e.to_string())?,
            };
            *state.sc_user_id.lock().unwrap() = Some(info.id);
            info.id
        }
    };
    match soundcloud::get_followed_artists(&sc_c, &cid, &settings.soundcloud_oauth_token, uid).await {
        Ok(list) => Ok(list),
        Err(_) => soundcloud::get_followed_artists(&sc_alt, &cid, &settings.soundcloud_oauth_token, uid)
            .await
            .map_err(|e| e.to_string()),
    }
}

#[tauri::command]
async fn toggle_follow_artist(
    state: State<'_, AppState>,
    source: TrackSource,
    artist_id: String,
    follow: bool,
) -> Result<(), String> {
    let settings = state.settings.lock().unwrap().clone();
    match source {
        TrackSource::Yandex => {
            if settings.yandex_token.trim().is_empty() {
                return Err("Войдите в Яндекс Музыку".into());
            }
            let uid = ensure_uid(&state, &settings.yandex_token).await?;
            yandex::set_artist_like(&state.ym_client, &settings.yandex_token, uid, &artist_id, follow)
                .await
                .map_err(|e| e.to_string())
        }
        TrackSource::Spotify => {
            if !spotify_user_auth_present(&settings) {
                return Err("Войдите в Spotify".into());
            }
            spotify_with_auth(&state, |c, tok| {
                let id = artist_id.clone();
                async move { spotify::set_artist_follow(&c, &tok, &id, follow).await }
            })
            .await
        }
        TrackSource::Soundcloud => {
            if settings.soundcloud_oauth_token.trim().is_empty() {
                return Err("Войдите в SoundCloud".into());
            }
            let (sc_c, sc_alt) = sc_clients(&state);
            let mut cid = settings.soundcloud_client_id.clone();
            if cid.is_empty() {
                cid = soundcloud::discover_client_id(&sc_c)
                    .await
                    .unwrap_or_default();
                if cid.is_empty() {
                    cid = soundcloud::discover_client_id(&sc_alt).await.unwrap_or_default();
                }
            }
            let cached_uid = *state.sc_user_id.lock().unwrap();
            let uid = match cached_uid {
                Some(id) => id,
                None => {
                    let info = match soundcloud::verify_token(&sc_c, &cid, &settings.soundcloud_oauth_token).await {
                        Ok(i) => i,
                        Err(_) => soundcloud::verify_token(&sc_alt, &cid, &settings.soundcloud_oauth_token)
                            .await
                            .map_err(|e| e.to_string())?,
                    };
                    *state.sc_user_id.lock().unwrap() = Some(info.id);
                    info.id
                }
            };
            match soundcloud::set_artist_follow(&sc_c, &cid, &settings.soundcloud_oauth_token, uid, &artist_id, follow).await {
                Ok(()) => Ok(()),
                Err(_) => soundcloud::set_artist_follow(&sc_alt, &cid, &settings.soundcloud_oauth_token, uid, &artist_id, follow)
                    .await
                    .map_err(|e| e.to_string()),
            }
        }
        TrackSource::Youtube | TrackSource::Vk => Ok(()),
    }
}

#[tauri::command]
async fn get_spotify_pinned_artists(state: State<'_, AppState>) -> Result<Vec<Artist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !spotify_user_auth_present(&settings) {
        return Ok(vec![]);
    }
    spotify_with_auth(&state, |c, tok| async move {
        spotify::get_library_artists(&c, &tok).await
    })
    .await
}

#[tauri::command]
async fn get_playlist_tracks(
    state: State<'_, AppState>,
    uid: i64,
    kind: i64,
) -> Result<Vec<Track>, String> {
    let settings = state.settings.lock().unwrap().clone();
    let mut tracks = yandex::get_playlist_tracks(&state.ym_client, &settings.yandex_token, uid, kind)
        .await
        .map_err(|e| e.to_string())?;
    enrich_tracks(&state, &settings, &mut tracks).await;
    Ok(tracks)
}

#[tauri::command]
async fn search_all(state: State<'_, AppState>, query: String) -> Result<SearchResults, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    let sc_client = state.sc_client.lock().unwrap().clone();
    let sp_client = state.sp_client.lock().unwrap().clone();

    if settings.soundcloud_client_id.is_empty() {
        if let Ok(cid) = soundcloud::discover_client_id(&sc_client).await {
            settings.soundcloud_client_id = cid.clone();
            let mut s = state.settings.lock().unwrap();
            s.soundcloud_client_id = cid;
            let _ = state.db.save_settings(&s);
        }
    }

    let ym_fut = yandex::search(&state.ym_client, &settings.yandex_token, &query);
    let ym_art_fut = yandex::search_artists(&state.ym_client, &settings.yandex_token, &query, 10);
    let sc_fut = soundcloud::search_tracks(
        &sc_client,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
        &query,
    );
    let sc_art_fut = soundcloud::search_artists(
        &sc_client,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
        &query,
        10,
    );
    let sp_fut = async {
        let mut note: Option<String> = None;
        let mut tracks: Vec<Track> = Vec::new();
        let sp_configured = spotify_any_credentials(&settings);
        match spotify_with_auth(&state, |c, tok| {
            let q = query.clone();
            async move { spotify::search_tracks(&c, &tok, &q, 20).await }
        })
        .await
        {
            Ok(v) if !v.is_empty() => tracks = v,
            Ok(_) => {}
            Err(e) => {
                if sp_configured {
                    note = Some(e);
                }
            }
        }
        if tracks.is_empty() {
            // Deezer fallback: works without Spotify token and also covers empty results.
            if let Ok(fb) = spotify::search_tracks_fallback(&sp_client, &query, 20).await {
                if !fb.is_empty() {
                    if let Some(prev) = note.take() {
                        note = Some(format!("{prev} Показаны результаты Deezer."));
                    }
                    tracks = fb;
                }
            }
        }
        (tracks, note)
    };
    let sp_art_fut = async {
        if !spotify_any_credentials(&settings) {
            return Vec::new();
        }
        spotify_with_auth(&state, |c, tok| {
            let q = query.clone();
            async move { spotify::search_artists(&c, &tok, &q, 10).await }
        })
        .await
        .unwrap_or_default()
    };

    let yt_enabled = settings.ytmusic_standalone || !settings.ytmusic_account.trim().is_empty();
    let yt_fut = async {
        if !yt_enabled {
            return Ok(Vec::new());
        }
        tokio::time::timeout(
            std::time::Duration::from_secs(4),
            ytmusic::search_tracks(&sp_client, &query, 15),
        )
        .await
        .map_err(|_| "timeout".to_string())
        .and_then(|r| r)
    };
    let vk_fut = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        vkmusic::search_tracks(&state.ym_client, &settings.vk_token, &query, 15),
    );

    let (ym_res, ym_art_res, sc_res, sc_art_res, sp_res, spotify_artists, yt_res, vk_res) = tokio::join!(
        tokio::time::timeout(std::time::Duration::from_secs(4), ym_fut),
        tokio::time::timeout(std::time::Duration::from_secs(4), ym_art_fut),
        tokio::time::timeout(std::time::Duration::from_secs(4), sc_fut),
        tokio::time::timeout(std::time::Duration::from_secs(4), sc_art_fut),
        tokio::time::timeout(std::time::Duration::from_secs(4), sp_fut),
        tokio::time::timeout(std::time::Duration::from_secs(4), sp_art_fut),
        yt_fut,
        vk_fut
    );
    let mut yandex_tracks = ym_res.ok().and_then(|r| r.ok()).unwrap_or_default();
    let yandex_artists = ym_art_res.ok().and_then(|r| r.ok()).unwrap_or_default();
    let soundcloud_tracks = sc_res.ok().and_then(|r| r.ok()).unwrap_or_default();
    let soundcloud_artists = sc_art_res.ok().and_then(|r| r.ok()).unwrap_or_default();
    let (spotify_tracks, spotify_error) = sp_res.ok().unwrap_or((Vec::new(), None));
    let spotify_artists = spotify_artists.ok().unwrap_or_default();
    let youtube_tracks = yt_res.unwrap_or_default();
    let vk_tracks = vk_res.ok().and_then(|r| r.ok()).unwrap_or_default();

    enrich_tracks(&state, &settings, &mut yandex_tracks).await;

    Ok(SearchResults {
        yandex_tracks,
        soundcloud_tracks,
        spotify_tracks,
        youtube_tracks,
        vk_tracks,
        yandex_artists,
        soundcloud_artists,
        spotify_artists,
        spotify_error,
    })
}

#[tauri::command]
async fn search_quick(state: State<'_, AppState>, query: String) -> Result<Vec<Track>, String> {
    let q = query.trim().to_string();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let settings = state.settings.lock().unwrap().clone();
    let sc_client = state.sc_client.lock().unwrap().clone();
    let sp_client = state.sp_client.lock().unwrap().clone();

    let ym_fut = tokio::time::timeout(
        std::time::Duration::from_millis(1100),
        yandex::search(&state.ym_client, &settings.yandex_token, &q),
    );
    let sp_fut = tokio::time::timeout(
        std::time::Duration::from_millis(1100),
        spotify::search_tracks_fallback(&sp_client, &q, 6),
    );
    let sc_fut = async {
        if settings.soundcloud_client_id.is_empty() {
            return Vec::new();
        }
        tokio::time::timeout(
            std::time::Duration::from_millis(1100),
            soundcloud::search_tracks(
                &sc_client,
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
                &q,
            ),
        )
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default()
    };

    let (ym_res, sp_res, sc_tracks) = tokio::join!(ym_fut, sp_fut, sc_fut);
    let ym_tracks = ym_res.ok().and_then(|r| r.ok()).unwrap_or_default();
    let sp_tracks = sp_res.ok().and_then(|r| r.ok()).unwrap_or_default();

    let mut out = Vec::with_capacity(8);
    let mut i = 0usize;
    while out.len() < 8 && (i < ym_tracks.len() || i < sp_tracks.len() || i < sc_tracks.len()) {
        if i < ym_tracks.len() && out.len() < 8 {
            out.push(ym_tracks[i].clone());
        }
        if i < sp_tracks.len() && out.len() < 8 {
            out.push(sp_tracks[i].clone());
        }
        if i < sc_tracks.len() && out.len() < 8 {
            out.push(sc_tracks[i].clone());
        }
        i += 1;
    }
    Ok(out)
}

#[tauri::command]
async fn play_track(
    app: AppHandle,
    state: State<'_, AppState>,
    mut track: Track,
    alt_index: Option<usize>,
) -> Result<Track, String> {
    let alt = alt_index.unwrap_or(0);
    let my_seq = state.play_seq.fetch_add(1, Ordering::SeqCst) + 1;
    state.audio.stop();
    let settings = state.settings.lock().unwrap().clone();

    // Apply FckCensor metadata & audio overrides
    if settings.fckcensor_enabled {
        state.fckcensor.apply_to_track(&mut track);
    }

    // Check Slopless only when skip/dislike is enabled (do not block playback start in badge mode)
    if settings.slopless_enabled
        && track.source == TrackSource::Yandex
        && track.slopless.is_none()
        && (settings.slopless_behavior == "skip" || settings.slopless_behavior == "dislike")
    {
        let a_ids: Vec<String> = track.artists.iter().map(|a| a.id.clone()).collect();
        track.slopless = slopless::check_track(
            &state.ym_client,
            &state.db,
            &track.id,
            &a_ids,
            settings.slopless_threshold,
        )
        .await;
    }

    if state.play_seq.load(Ordering::SeqCst) != my_seq {
        return Err("CANCELLED".into());
    }

    if settings.slopless_enabled
        && track.slopless.as_ref().map(|s| s.is_ai).unwrap_or(false)
        && (settings.slopless_behavior == "skip" || settings.slopless_behavior == "dislike")
    {
        if settings.slopless_behavior == "dislike" && !settings.yandex_token.is_empty() {
            if let Ok(uid) = ensure_uid(&state, &settings.yandex_token).await {
                let _ = yandex::dislike_track(&state.ym_client, &settings.yandex_token, uid, &track.id).await;
            }
        }
        let _ = app.emit("slopless-skipped", &track);
        return Err("SLOPLESS_SKIP".into());
    }

    // Non-blocking background Slopless check for badge mode (so playback starts immediately)
    if settings.slopless_enabled && track.source == TrackSource::Yandex && track.slopless.is_none() {
        let ym_c = state.ym_client.clone();
        let db_c = state.db.clone();
        let tid = track.id.clone();
        let a_ids: Vec<String> = track.artists.iter().map(|a| a.id.clone()).collect();
        let thresh = settings.slopless_threshold;
        let app_c = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Some(res) = slopless::check_track(&ym_c, &db_c, &tid, &a_ids, thresh).await {
                let _ = app_c.emit(
                    "slopless-result",
                    serde_json::json!({ "track_id": tid, "result": res }),
                );
            }
        });
    }

    // The cache key includes whether a Yandex account is linked: a 30-second
    // anonymous Yandex preview must never be reused once the user logs in
    // (and vice versa).
    let yandex_auth_tag = if settings.yandex_token.trim().is_empty() { "anon" } else { "ym" };
    let cache_key = format!(
        "{:?}:{}:{}:{}",
        track.source, track.id, settings.audio_quality, yandex_auth_tag
    );

    let cached = if alt == 0 {
        let guard = state.audio_cache.lock().unwrap();
        guard
            .iter()
            .find(|(k, _, _, _)| k == &cache_key)
            .map(|(_, b, c, br)| (b.clone(), c.clone(), *br))
    } else {
        None
    };

    if track.source == TrackSource::Spotify && track.background_video_url.is_none() {
        let sp_c = state.sp_client.lock().unwrap().clone();
        let sp_tok = ensure_spotify_token(&state, &sp_c).await;
        if !sp_tok.is_empty() {
            let tid = track.id.clone();
            let app_c = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(url) = spotify::get_track_canvas(&sp_c, &sp_tok, &tid).await {
                    let _ = app_c.emit("track-video-ready", serde_json::json!({ "track_id": tid, "url": url }));
                }
            });
        }
    }

    // Fetch audio bytes and start native CPAL playback
    let bytes: Arc<[u8]> = if let Some((b, c, br)) = cached {
        track.codec = c;
        track.bitrate = br;
        b
    } else {
        let raw_bytes: Vec<u8> = match track.source {
        TrackSource::Soundcloud => {
            if alt > 0 {
                let (fb_bytes, fb_codec, fb_br) =
                    resolve_soundcloud_fallback_audio(&state, &settings, &track).await?;
                track.codec = Some(fb_codec);
                if fb_br.is_some() {
                    track.bitrate = fb_br;
                }
                fb_bytes
            } else {
            let (sc_c, sc_alt) = sc_clients(&state);
            let mut cid = settings.soundcloud_client_id.clone();
            if cid.is_empty() {
                if let Ok(discovered) = soundcloud::discover_client_id(&sc_c).await
                    .or_else(|_| Err(()))
                {
                    cid = discovered.clone();
                } else if let Ok(discovered) = soundcloud::discover_client_id(&sc_alt).await {
                    cid = discovered.clone();
                }
                if !cid.is_empty() {
                    let mut s = state.settings.lock().unwrap();
                    s.soundcloud_client_id = cid.clone();
                    let _ = state.db.save_settings(&s);
                }
            }
            match soundcloud::fetch_track_audio_bytes_with_fallback(
                &sc_c,
                Some(&sc_alt),
                &cid,
                &settings.soundcloud_oauth_token,
                &track.id,
                track.stream_url.as_deref(),
            )
            .await
            {
                Ok((sc_bytes, sc_codec)) => {
                    if is_truncated_preview(&sc_bytes, &sc_codec, track.duration_ms, false) {
                        if let Ok((fb_bytes, fb_codec, fb_br)) =
                            resolve_soundcloud_fallback_audio(&state, &settings, &track).await
                        {
                            track.codec = Some(fb_codec);
                            if fb_br.is_some() {
                                track.bitrate = fb_br;
                            }
                            fb_bytes
                        } else {
                            return Err("В SoundCloud доступно только 30с-превью, полная версия не найдена".into());
                        }
                    } else {
                        track.codec = Some(sc_codec);
                        sc_bytes
                    }
                }
                Err(sc_err) => {
                    if let Ok((fb_bytes, fb_codec, fb_br)) =
                        resolve_soundcloud_fallback_audio(&state, &settings, &track).await
                    {
                        track.codec = Some(fb_codec);
                        if fb_br.is_some() {
                            track.bitrate = fb_br;
                        }
                        fb_bytes
                    } else {
                        let msg = sc_err.to_string();
                        if msg.contains("Encrypted HLS") || msg.contains("unsupported") {
                            return Err("Трек SoundCloud недоступен и не найден в резервных источниках".into());
                        }
                        return Err(msg);
                    }
                }
            }
            }
        }
        TrackSource::Yandex => {
            let override_url = if settings.fckcensor_enabled {
                state.fckcensor.get_audio_replacement(&track.id)
            } else {
                None
            };
            if let Some(override_url) = override_url {
                let (sc_c, sc_alt) = sc_clients(&state);
                let resp = match sc_c.get(&override_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => sc_alt.get(&override_url).send().await.map_err(|e| e.to_string())?,
                };
                if !resp.status().is_success() {
                    return Err(format!("HTTP {} при загрузке FckCensor", resp.status()));
                }
                resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
            } else if settings.yandex_token.trim().is_empty() {
                let (sc_b, sc_codec) = resolve_via_soundcloud_fallback(&state, &settings, &track).await?;
                track.bitrate = Some(128);
                track.codec = Some(sc_codec);
                sc_b
            } else if let Ok((url, bitrate, codec, flagged_preview)) = yandex::get_stream_url_ex(
                &state.ym_client,
                &settings.yandex_token,
                &track.id,
                &settings.audio_quality,
            )
            .await
            {
                if flagged_preview {
                    let (sc_b, sc_codec) = resolve_via_soundcloud_fallback(&state, &settings, &track).await
                        .map_err(|_| "Без Яндекс Плюса трек недоступен в Яндексе, а бесплатные источники не ответили — включите «Обход DPI» в Настройках".to_string())?;
                    track.bitrate = Some(128);
                    track.codec = Some(sc_codec);
                    sc_b
                } else {
                    let ym_bytes = match state.ym_client.get(&url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            resp.bytes().await.ok().map(|b| b.to_vec())
                        }
                        _ => None,
                    };
                    if let Some(b) = ym_bytes {
                        if is_truncated_preview(&b, &codec, track.duration_ms, flagged_preview) {
                            let (sc_b, sc_codec) = resolve_via_soundcloud_fallback(&state, &settings, &track).await
                                .map_err(|_| "Без Яндекс Плюса трек недоступен в Яндексе, а бесплатные источники не ответили — включите «Обход DPI» в Настройках".to_string())?;
                            track.bitrate = Some(128);
                            track.codec = Some(sc_codec);
                            sc_b
                        } else {
                            track.bitrate = Some(bitrate);
                            track.codec = Some(codec);
                            b
                        }
                    } else {
                        let (sc_b, sc_codec) = resolve_via_soundcloud_fallback(&state, &settings, &track).await?;
                        track.bitrate = Some(128);
                        track.codec = Some(sc_codec);
                        sc_b
                    }
                }
            } else {
                let (sc_b, sc_codec) = resolve_via_soundcloud_fallback(&state, &settings, &track).await?;
                track.bitrate = Some(128);
                track.codec = Some(sc_codec);
                sc_b
            }
        }
        TrackSource::Spotify => resolve_spotify_audio_bytes(&state, &settings, &mut track, Some(my_seq), alt).await?,
        TrackSource::Youtube => {
            let client = state.sp_client.lock().unwrap().clone();
            match ytmusic::resolve_stream_url(&client, &track.id).await {
                Ok(url) => {
                    let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
                    resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
                }
                Err(_) => {
                    resolve_spotify_audio_bytes(&state, &settings, &mut track, Some(my_seq), alt).await?
                }
            }
        }
        TrackSource::Vk => {
            let url = track.stream_url.clone().ok_or_else(|| "VK: ссылка на аудиопоток отсутствует".to_string())?;
            let vk_dl = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .map_err(|e| e.to_string())?;
            let resp = vk_dl
                .get(&url)
                .header("User-Agent", vkmusic::VK_WEB_UA)
                .header("Origin", "https://vk.com")
                .header("Referer", "https://vk.com/")
                .send()
                .await
                .map_err(|e| e.to_string())?;
            resp.bytes().await.map_err(|e| e.to_string())?.to_vec()
        }
        };
        Arc::from(raw_bytes)
    };

    if state.play_seq.load(Ordering::SeqCst) != my_seq {
        return Err("CANCELLED".into());
    }

    {
        const MAX_AUDIO_CACHE_BYTES: usize = 48 * 1024 * 1024;
        let mut guard = state.audio_cache.lock().unwrap();
        if alt > 0 {
            guard.retain(|(k, _, _, _)| k != &cache_key);
        }
        if !guard.iter().any(|(k, _, _, _)| k == &cache_key) {
            guard.push((cache_key, Arc::clone(&bytes), track.codec.clone(), track.bitrate));
            while guard.len() > 3
                || (guard.len() > 1
                    && guard.iter().map(|(_, b, _, _)| b.len()).sum::<usize>() > MAX_AUDIO_CACHE_BYTES)
            {
                guard.remove(0);
            }
        }
    }

    state
        .audio
        .play_bytes(bytes, track.duration_ms, track.codec.clone())
        .map_err(|e| e.to_string())?;

    state.db.record_recent_track(&track);
    state.discord_rpc.set_track(&track, 0.0, true);
    taskbar_controls::set_playing(true);
    {
        let artist_str = track
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let album_str = track.album.as_ref().map(|a| a.title.as_str());
        media_controls::set_track(
            &track.title,
            if artist_str.is_empty() { "Volna" } else { &artist_str },
            album_str,
            track.cover_url.as_deref(),
            track.duration_ms,
        );
        media_controls::set_playback(true, 0);
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(tray) = app.tray_by_id("volna-tray") {
        let artist = track
            .artists
            .first()
            .map(|a| a.name.as_str())
            .unwrap_or("Volna");
        let _ = tray.set_tooltip(Some(format!("Volna — {} — {}", artist, track.title)));
    }

    // Extract dominant colors asynchronously
    if let Some(cover_url) = track.cover_url.clone() {
        let app_clone = app.clone();
        let c = pick_cover_client(&state, &cover_url);
        tauri::async_runtime::spawn(async move {
            let colors: DominantColors = cover::extract_dominant_colors(&c, &cover_url).await;
            let _ = app_clone.emit("dominant-colors", colors);
        });
    }

    Ok(track)
}

#[tauri::command]
async fn set_eq(
    state: State<'_, AppState>,
    enabled: bool,
    bands: Vec<f32>,
    preset: String,
    speed: Option<f32>,
    reverb_mix: Option<f32>,
) -> Result<(), String> {
    let norm_bands: Vec<f32> = (0..10)
        .map(|i| bands.get(i).copied().unwrap_or(0.0).clamp(-12.0, 12.0))
        .collect();
    state
        .audio
        .set_eq(enabled, &norm_bands, speed, reverb_mix);
    let mut s = state.settings.lock().unwrap();
    s.eq_enabled = enabled;
    s.eq_bands = norm_bands;
    s.eq_preset = preset;
    if let Some(sp) = speed {
        s.playback_speed = sp.clamp(0.70, 1.35);
    }
    if let Some(rv) = reverb_mix {
        s.reverb_mix = rv.clamp(0.0, 1.0);
    }
    state.db.save_settings(&s).map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_track(
    state: State<'_, AppState>,
    mut track: Track,
) -> Result<String, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.fckcensor_enabled {
        state.fckcensor.apply_to_track(&mut track);
    }

    let (bytes, ext) = match track.source {
        TrackSource::Soundcloud => {
            let (sc_c, sc_alt) = sc_clients(&state);
            let mut cid = settings.soundcloud_client_id.clone();
            if cid.is_empty() {
                if let Ok(discovered) = soundcloud::discover_client_id(&sc_c).await {
                    cid = discovered;
                } else if let Ok(discovered) = soundcloud::discover_client_id(&sc_alt).await {
                    cid = discovered;
                }
            }
            match soundcloud::fetch_track_audio_bytes_with_fallback(
                &sc_c,
                Some(&sc_alt),
                &cid,
                &settings.soundcloud_oauth_token,
                &track.id,
                track.stream_url.as_deref(),
            )
            .await
            {
                Ok((sc_bytes, sc_codec)) => (sc_bytes, sc_codec),
                Err(sc_err) => {
                    if let Ok((fb_bytes, fb_codec, _)) =
                        resolve_soundcloud_fallback_audio(&state, &settings, &track).await
                    {
                        (fb_bytes, fb_codec)
                    } else {
                        let msg = sc_err.to_string();
                        if msg.contains("Encrypted HLS") || msg.contains("unsupported") {
                            return Err("Трек SoundCloud недоступен и не найден в резервных источниках".into());
                        }
                        return Err(msg);
                    }
                }
            }
        }
        TrackSource::Yandex => {
            let override_url = if settings.fckcensor_enabled {
                state.fckcensor.get_audio_replacement(&track.id)
            } else {
                None
            };
            if let Some(override_url) = override_url {
                let (sc_c, sc_alt) = sc_clients(&state);
                let resp = match sc_c.get(&override_url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => {
                        let r = sc_alt.get(&override_url).send().await.map_err(|e| e.to_string())?;
                        if !r.status().is_success() {
                            return Err(format!("Ошибка скачивания трека: HTTP {}", r.status()));
                        }
                        r
                    }
                };
                let b = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
                (b, "mp3".to_string())
            } else if settings.yandex_token.trim().is_empty() {
                resolve_via_soundcloud_fallback(&state, &settings, &track).await?
            } else if let Ok((url, _, codec, flagged_preview)) = yandex::get_stream_url_ex(
                &state.ym_client,
                &settings.yandex_token,
                &track.id,
                &settings.audio_quality,
            )
            .await
            {
                if flagged_preview {
                    resolve_via_soundcloud_fallback(&state, &settings, &track).await
                        .map_err(|_| "Трек Яндекс Музыки доступен только с подпиской и не найден в бесплатных источниках".to_string())?
                } else {
                    let resp = state
                        .ym_client
                        .get(&url)
                        .send()
                        .await
                        .map_err(|e| e.to_string())?;
                    if !resp.status().is_success() {
                        return Err(format!("Ошибка скачивания трека: HTTP {}", resp.status()));
                    }
                    let b = resp
                        .bytes()
                        .await
                        .map_err(|e| e.to_string())?
                        .to_vec();
                    if is_truncated_preview(&b, &codec, track.duration_ms, flagged_preview) {
                        resolve_via_soundcloud_fallback(&state, &settings, &track).await
                            .map_err(|_| "Трек Яндекс Музыки доступен только с подпиской и не найден в бесплатных источниках".to_string())?
                    } else {
                        (b, codec)
                    }
                }
            } else {
                resolve_via_soundcloud_fallback(&state, &settings, &track).await?
            }
        }
        TrackSource::Spotify => {
            let b = resolve_spotify_audio_bytes(&state, &settings, &mut track, None, 0).await?;
            let codec = track.codec.clone().unwrap_or_else(|| "mp3".to_string());
            (b, codec)
        }
        TrackSource::Youtube => {
            let client = state.sp_client.lock().unwrap().clone();
            let url = ytmusic::resolve_stream_url(&client, &track.id).await?;
            let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
            let b = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
            (b, "m4a".to_string())
        }
        TrackSource::Vk => {
            let url = track.stream_url.clone().ok_or_else(|| "VK: ссылка отсутствует".to_string())?;
            let resp = state.ym_client.get(&url).send().await.map_err(|e| e.to_string())?;
            let b = resp.bytes().await.map_err(|e| e.to_string())?.to_vec();
            (b, "mp3".to_string())
        }
    };

    let clean_ext = match ext.as_str() {
        "aac" | "he-aac" => "m4a",
        other => other,
    };
    let artist_str = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let raw_name = if artist_str.is_empty() {
        track.title.clone()
    } else {
        format!("{artist_str} - {}", track.title)
    };
    let safe_name: String = raw_name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let mut dir = dirs::download_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.push("Volna");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{safe_name}.{clean_ext}"));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn set_mini_player(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, state, enabled);
        return Ok(());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
    let Some(win) = app.get_webview_window("main") else {
        return Err("Окно main не найдено".into());
    };
    if enabled {
        if let Ok(sz) = win.inner_size() {
            let sf = win.scale_factor().unwrap_or(1.0);
            let lw = (sz.width as f64 / sf).round() as u32;
            let lh = (sz.height as f64 / sf).round() as u32;
            if lw >= 640 && lh >= 400 {
                *state.prev_window_size.lock().unwrap() = Some((lw, lh));
            }
        }
        if win.is_maximized().unwrap_or(false) {
            let _ = win.unmaximize();
        }
        let _ = win.set_min_size(Some(tauri::LogicalSize::new(280.0, 110.0)));
        let _ = win.set_size(tauri::LogicalSize::new(380.0, 136.0));
        let _ = win.set_always_on_top(true);
    } else {
        let _ = win.set_always_on_top(false);
        let _ = win.set_min_size(Some(tauri::LogicalSize::new(960.0, 640.0)));
        let (w, h) = state.prev_window_size.lock().unwrap().unwrap_or((1280, 820));
        let _ = win.set_size(tauri::LogicalSize::new(w as f64, h as f64));
    }
    Ok(())
    }
}

#[tauri::command]
async fn audio_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.pause();
    state.discord_rpc.set_paused(true);
    taskbar_controls::set_playing(false);
    media_controls::set_playback(false, state.audio.position_ms());
    Ok(())
}

#[tauri::command]
async fn audio_resume(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.resume();
    state.discord_rpc.set_paused(false);
    taskbar_controls::set_playing(true);
    media_controls::set_playback(true, state.audio.position_ms());
    Ok(())
}

#[tauri::command]
async fn audio_seek(state: State<'_, AppState>, position_ms: u64) -> Result<(), String> {
    state.audio.seek(position_ms);
    state.discord_rpc.seek(position_ms as f64 / 1000.0);
    media_controls::set_playback(state.audio.is_playing(), position_ms);
    Ok(())
}

#[tauri::command]
async fn audio_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.audio.set_volume(volume);
    Ok(())
}

fn clean_genius_query(title: &str) -> String {
    let mut s = title.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(st) = s.find(open) {
            if let Some(rel_end) = s[st..].find(close) {
                let inner = s[st + 1..st + rel_end].to_lowercase();
                if inner.contains("feat")
                    || inner.contains("ft.")
                    || inner.contains("prod")
                    || inner.contains("official")
                    || inner.contains("video")
                    || inner.contains("audio")
                    || inner.contains("slowed")
                    || inner.contains("reverb")
                {
                    s.replace_range(st..=st + rel_end, " ");
                    continue;
                }
            }
            break;
        }
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&#8217;", "'")
        .replace("&#8211;", "–")
        .replace("&#8212;", "—")
        .replace("&#171;", "«")
        .replace("&#187;", "»")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

fn strip_excluded_divs(html_block: &str) -> String {
    let mut out = String::with_capacity(html_block.len());
    let mut rest = html_block;
    while let Some(pos) = rest.find("data-exclude-from-selection=\"true\"") {
        let before = &rest[..pos];
        if let Some(div_start) = before.rfind("<div") {
            out.push_str(&before[..div_start]);
            let mut depth = 0i32;
            let bytes = rest[div_start..].as_bytes();
            let mut i = 0usize;
            let mut end_rel = None;
            while i < bytes.len() {
                if bytes[i] == b'<' {
                    if bytes[i..].starts_with(b"<div") {
                        depth += 1;
                    } else if bytes[i..].starts_with(b"</div>") {
                        depth -= 1;
                        if depth == 0 {
                            end_rel = Some(i + 6);
                            break;
                        }
                    }
                }
                i += 1;
            }
            if let Some(end) = end_rel {
                rest = rest.get(div_start + end..).unwrap_or("");
                continue;
            }
        }
        out.push_str(&rest[..pos + 1]);
        rest = &rest[pos + 1..];
    }
    out.push_str(rest);
    out
}

fn extract_genius_lyrics_from_html(html: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = html;
    let marker = r#"data-lyrics-container="true""#;
    while let Some(pos) = rest.find(marker) {
        let after = &rest[pos + marker.len()..];
        let Some(gt) = after.find('>') else { break };
        let inner_start = &after[gt + 1..];
        let mut depth: i32 = 1;
        let mut i = 0;
        let bytes = inner_start.as_bytes();
        let mut end_idx = None;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                if bytes[i..].starts_with(b"<div") {
                    depth += 1;
                } else if bytes[i..].starts_with(b"</div>") {
                    depth -= 1;
                    if depth == 0 {
                        end_idx = Some(i);
                        break;
                    }
                }
            }
            i += 1;
        }
        let Some(end) = end_idx else { break };
        let block = strip_excluded_divs(&inner_start[..end]);
        let with_nl = block
            .replace("<br/>", "\n")
            .replace("<br />", "\n")
            .replace("<br>", "\n")
            .replace("&#x27;", "'")
            .replace("&#39;", "'")
            .replace("&#x200b;", "");
        let mut plain = String::with_capacity(with_nl.len());
        let mut in_tag = false;
        for ch in with_nl.chars() {
            match ch {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => plain.push(ch),
                _ => {}
            }
        }
        let decoded = decode_html_entities(&plain);
        if !decoded.trim().is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(decoded.trim());
        }
        rest = inner_start.get(end + 6..).unwrap_or("");
    }

    let cleaned: Vec<&str> = out
        .lines()
        .map(|l| l.trim())
        .filter(|l| {
            !l.is_empty()
                && !l.ends_with("Contributors")
                && *l != "Translations"
                && !l.ends_with("Lyrics")
                && *l != "Read More"
        })
        .collect();
    if cleaned.len() < 3 {
        None
    } else {
        Some(cleaned.join("\n"))
    }
}

fn extract_genius_lyrics_from_embed_js(js: &str) -> Option<String> {
    let marker = "JSON.parse('";
    let start = js.find(marker)? + marker.len();
    let rest = &js[start..];
    let bytes = rest.as_bytes();
    let mut raw_lit = String::with_capacity(rest.len().min(32768));
    let mut i = 0usize;
    let mut found_end = false;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next == b'\'' {
                raw_lit.push('\'');
            } else {
                raw_lit.push('\\');
                raw_lit.push(next as char);
            }
            i += 2;
            continue;
        }
        if bytes[i] == b'\'' {
            found_end = true;
            break;
        }
        let ch = rest[i..].chars().next()?;
        raw_lit.push(ch);
        i += ch.len_utf8();
    }
    if !found_end {
        return None;
    }

    let decoded_str: String = serde_json::from_str::<String>(&format!("\"{raw_lit}\""))
        .ok()
        .or_else(|| Some(raw_lit.replace("\\n", "\n").replace("\\/", "/").replace("\\\"", "\"")))?;

    let body_marker = "rg_embed_body";
    let body_pos = decoded_str.find(body_marker)?;
    let after_marker = &decoded_str[body_pos..];
    let gt = after_marker.find('>')?;
    let inner_start = &after_marker[gt + 1..];

    let mut depth: i32 = 1;
    let mut idx = 0usize;
    let b = inner_start.as_bytes();
    let mut end_idx = None;
    while idx < b.len() {
        if b[idx] == b'<' {
            if b[idx..].starts_with(b"<div") {
                depth += 1;
            } else if b[idx..].starts_with(b"</div>") {
                depth -= 1;
                if depth == 0 {
                    end_idx = Some(idx);
                    break;
                }
            }
        }
        idx += 1;
    }
    let body_html = match end_idx {
        Some(e) => &inner_start[..e],
        None => inner_start,
    };

    let with_nl = body_html
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<br>", "\n")
        .replace("</p>", "\n")
        .replace("&#x200b;", "");
    let mut plain = String::with_capacity(with_nl.len());
    let mut in_tag = false;
    for ch in with_nl.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => plain.push(ch),
            _ => {}
        }
    }
    let decoded = decode_html_entities(&plain);
    let cleaned: Vec<&str> = decoded
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "Powered by Genius")
        .collect();
    if cleaned.len() < 3 {
        None
    } else {
        Some(cleaned.join("\n"))
    }
}

fn clean_genius_artist(artist: &str) -> String {
    let primary = artist
        .split([',', '&', '×'])
        .next()
        .unwrap_or(artist)
        .trim();
    let mut s = primary.to_string();
    for (open, close) in [('(', ')'), ('[', ']')] {
        while let Some(st) = s.find(open) {
            if let Some(rel_end) = s[st..].find(close) {
                s.replace_range(st..=st + rel_end, " ");
                continue;
            }
            break;
        }
    }
    let mut words: Vec<String> = s
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .map(|w| w.to_string())
        .collect();
    while words.len() > 1 {
        let last = words.last().map(|w| w.to_lowercase()).unwrap_or_default();
        if matches!(
            last.as_str(),
            "archive" | "архив" | "repost" | "official" | "music" | "prod"
        ) {
            words.pop();
        } else {
            break;
        }
    }
    words.join(" ")
}

fn strip_genius_punctuation(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn latin_to_cyrillic_guess(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.chars().count() < 3
        || !trimmed.chars().all(|c| c.is_ascii_alphabetic() || c == ' ')
    {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut out = String::with_capacity(lower.len() * 2);
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &lower[i..];
        if rest.starts_with("shch") {
            out.push('щ');
            i += 4;
        } else if rest.starts_with("sh") {
            out.push('ш');
            i += 2;
        } else if rest.starts_with("ch") {
            out.push('ч');
            i += 2;
        } else if rest.starts_with("zh") {
            out.push('ж');
            i += 2;
        } else if rest.starts_with("kh") {
            out.push('х');
            i += 2;
        } else if rest.starts_with("ts") {
            out.push('ц');
            i += 2;
        } else if rest.starts_with("yu") {
            out.push('ю');
            i += 2;
        } else if rest.starts_with("ya") {
            out.push('я');
            i += 2;
        } else if rest.starts_with("yo") {
            out.push('ё');
            i += 2;
        } else {
            let mapped = match bytes[i] {
                b'a' => 'а',
                b'b' => 'б',
                b'v' => 'в',
                b'g' => 'г',
                b'd' => 'д',
                b'e' => 'е',
                b'z' => 'з',
                b'i' => 'и',
                b'y' => 'й',
                b'k' => 'к',
                b'l' => 'л',
                b'm' => 'м',
                b'n' => 'н',
                b'o' => 'о',
                b'p' => 'п',
                b'r' => 'р',
                b's' => 'с',
                b't' => 'т',
                b'u' => 'у',
                b'f' => 'ф',
                b'h' => 'х',
                b' ' => ' ',
                other => other as char,
            };
            out.push(mapped);
            i += 1;
        }
    }
    let res = out.split_whitespace().collect::<Vec<_>>().join(" ");
    if res.is_empty() { None } else { Some(res) }
}

fn genius_queries(title: &str, artist: &str) -> Vec<String> {
    let mut queries = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push_unique = |q: String| {
        let trimmed = q.trim().to_string();
        if !trimmed.is_empty() && seen.insert(trimmed.clone()) {
            queries.push(trimmed);
        }
    };

    let cleaned_title = clean_genius_query(title);
    let plain_title = strip_genius_punctuation(&cleaned_title);
    let raw_artist = artist
        .split([',', '&', '×'])
        .next()
        .unwrap_or(artist)
        .trim();
    let clean_artist = clean_genius_artist(artist);

    if let Some((_, right)) = cleaned_title
        .split_once(" - ")
        .or_else(|| cleaned_title.split_once(" — "))
    {
        push_unique(cleaned_title.clone());
        push_unique(strip_genius_punctuation(&cleaned_title));
        let bare = right.trim();
        let plain_bare = strip_genius_punctuation(bare);
        if !bare.is_empty() && !clean_artist.is_empty() {
            push_unique(format!("{clean_artist} {bare}"));
            push_unique(format!("{clean_artist} {plain_bare}"));
        }
        if !bare.is_empty() {
            push_unique(bare.to_string());
            push_unique(plain_bare.clone());
        }
        if let Some(cyr) = latin_to_cyrillic_guess(&plain_bare) {
            if !clean_artist.is_empty() {
                push_unique(format!("{clean_artist} {cyr}"));
            }
            push_unique(cyr);
        }
    } else {
        if !clean_artist.is_empty() && !cleaned_title.is_empty() {
            push_unique(format!("{clean_artist} {cleaned_title}"));
        }
        if !clean_artist.is_empty() && !plain_title.is_empty() {
            push_unique(format!("{clean_artist} {plain_title}"));
        }
        if !raw_artist.is_empty() && !cleaned_title.is_empty() {
            push_unique(format!("{raw_artist} {cleaned_title}"));
        }
        if !cleaned_title.is_empty() {
            push_unique(cleaned_title);
        }
        if !plain_title.is_empty() {
            push_unique(plain_title.clone());
        }
        if let Some(cyr) = latin_to_cyrillic_guess(&plain_title) {
            if !clean_artist.is_empty() {
                push_unique(format!("{clean_artist} {cyr}"));
            }
            push_unique(cyr);
        }
    }
    queries
}

async fn fetch_genius_lyrics(
    clients: &[&reqwest::Client],
    title: &str,
    artist: &str,
) -> Option<String> {
    let queries = genius_queries(title, artist);
    if queries.is_empty() {
        return None;
    }
    let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    let want_title = matching::normalize_text(&clean_genius_query(title));
    let want_artist = matching::normalize_text(&clean_genius_artist(artist));
    let req_timeout = std::time::Duration::from_secs(5);

    for q in queries {
        let search_url = format!("https://genius.com/api/search/multi?q={}", url_encode(&q));
        let mut resp_ok = None;
        for &client in clients {
            match client
                .get(&search_url)
                .timeout(req_timeout)
                .header("User-Agent", ua)
                .header("Accept", "application/json, text/plain, */*")
                .header("Accept-Language", "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7")
                .header("Referer", "https://genius.com/")
                .header("Origin", "https://genius.com")
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => {
                    resp_ok = Some((client, r));
                    break;
                }
                Ok(r) => {
                    eprintln!("[genius] search status {} for q='{}'", r.status(), q);
                }
                Err(e) => {
                    eprintln!("[genius] search err {} for q='{}'", e, q);
                }
            }
        }
        let Some((used_client, resp)) = resp_ok else { continue };
        let Ok(json) = resp.json::<serde_json::Value>().await else { continue };
        let Some(sections) = json.get("response").and_then(|r| r.get("sections")).and_then(|s| s.as_array()) else {
            continue;
        };

        let mut candidates: Vec<(f32, Option<u64>, String)> = Vec::new();
        for sec in sections {
            let sec_type = sec.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if sec_type != "song" && sec_type != "top_hit" {
                continue;
            }
            if let Some(hits) = sec.get("hits").and_then(|h| h.as_array()) {
                for hit in hits {
                    if hit.get("type").and_then(|t| t.as_str()) != Some("song") {
                        continue;
                    }
                    let Some(res) = hit.get("result") else { continue };
                    let Some(u) = res.get("url").and_then(|x| x.as_str()) else { continue };
                    let song_id = res.get("id").and_then(|x| x.as_u64());
                    let h_title = res.get("title").and_then(|x| x.as_str()).unwrap_or("");
                    let h_artist = res
                        .pointer("/primary_artist/name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("");
                    if h_artist.contains("Genius Translations") || h_artist.contains("Genius Romanizations") {
                        continue;
                    }
                    let t_sim = matching::similarity(&want_title, &matching::normalize_text(h_title));
                    let a_sim = if want_artist.is_empty() {
                        0.5
                    } else {
                        matching::similarity(&want_artist, &matching::normalize_text(h_artist))
                    };
                    let score = t_sim * 0.65 + a_sim * 0.35;
                    candidates.push((score, song_id, u.to_string()));
                }
            }
        }
        candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        for (_, song_id, page_url) in candidates.into_iter().take(3) {
            let ordered_clients: Vec<&reqwest::Client> = std::iter::once(used_client)
                .chain(clients.iter().copied().filter(|&c| !std::ptr::eq(c, used_client)))
                .collect();

            if let Some(sid) = song_id {
                let embed_url = format!("https://genius.com/songs/{sid}/embed.js");
                for &client in &ordered_clients {
                    if let Ok(emb_resp) = client
                        .get(&embed_url)
                        .timeout(req_timeout)
                        .header("User-Agent", ua)
                        .header("Accept", "*/*")
                        .header("Referer", "https://genius.com/")
                        .send()
                        .await
                    {
                        if emb_resp.status().is_success() {
                            if let Ok(js) = emb_resp.text().await {
                                if let Some(lyr) = extract_genius_lyrics_from_embed_js(&js) {
                                    return Some(lyr);
                                }
                            }
                            break;
                        }
                    }
                }
            }

            for &client in &ordered_clients {
                match client
                    .get(&page_url)
                    .timeout(req_timeout)
                    .header("User-Agent", ua)
                    .header("Accept", "text/html,application/xhtml+xml")
                    .header("Accept-Language", "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7")
                    .header("Referer", "https://genius.com/")
                    .send()
                    .await
                {
                    Ok(page_resp) if page_resp.status().is_success() => {
                        if let Ok(html) = page_resp.text().await {
                            if let Some(lyr) = extract_genius_lyrics_from_html(&html) {
                                return Some(lyr);
                            }
                        }
                        break;
                    }
                    Ok(page_resp) => {
                        eprintln!("[genius] page status {} for '{}'", page_resp.status(), page_url);
                    }
                    Err(e) => {
                        eprintln!("[genius] page err {} for '{}'", e, page_url);
                    }
                }
            }
        }
    }
    None
}

fn text_overlap_ratio(a: &str, b: &str) -> f64 {
    use std::collections::HashSet;
    let tokenize = |s: &str| -> HashSet<String> {
        s.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.chars().count() >= 2)
            .map(|w| w.to_string())
            .collect()
    };
    let a_words = tokenize(a);
    let b_words = tokenize(b);
    let denom = a_words.len().min(b_words.len());
    if denom < 10 {
        return 0.0;
    }
    let common = a_words.intersection(&b_words).count();
    common as f64 / denom as f64
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    title: String,
    artist: String,
    duration_ms: Option<u64>,
) -> Result<Option<LyricsData>, String> {
    let settings = state.settings.lock().unwrap().clone();
    let sc_c = state.sc_client.lock().unwrap().clone();
    let mut sp_plain_fallback: Option<LyricsData> = None;
    let mut lrclib_plain_fallback: Option<LyricsData> = None;

    // 0. Priority LRCLIB when enabled (default: true)
    if settings.prefer_lrclib_lyrics {
        if let Some(lrc) = yandex::get_lrclib_lyrics(
            &state.ym_client,
            &sc_c,
            &title,
            &artist,
            duration_ms,
        )
        .await
        {
            if lrc.synced && !lrc.lines.is_empty() {
                return Ok(Some(lrc));
            }
            lrclib_plain_fallback = Some(lrc);
        }
    }

    // 1. Native Spotify synced color-lyrics when playing a Spotify track
    if track_id.starts_with("sp:") && spotify_user_auth_present(&settings) {
        if let Ok(Some(sp_lyr)) = spotify_with_auth(&state, |c, tok| {
            let tid = track_id.clone();
            async move { Ok(spotify::get_color_lyrics(&c, &tok, &tid).await) }
        })
        .await
        {
            if sp_lyr.synced && !sp_lyr.lines.is_empty() {
                return Ok(Some(sp_lyr));
            }
            sp_plain_fallback = Some(sp_lyr);
        }
    }

    // 2. Direct Yandex LRC (for YM tracks) OR cross-matched Yandex LRC (for Spotify/SC tracks)
    let mut direct_ym_checked = false;
    if !settings.yandex_token.trim().is_empty() {
        if !track_id.starts_with("sc:") && !track_id.starts_with("sp:") {
            direct_ym_checked = true;
            let ym_found = if settings.prefer_lrclib_lyrics {
                yandex::get_yandex_only_lyrics(&state.ym_client, &settings.yandex_token, &track_id).await
            } else {
                yandex::get_lyrics_with_duration(
                    &state.ym_client,
                    &sc_c,
                    &settings.yandex_token,
                    &track_id,
                    &title,
                    &artist,
                    duration_ms,
                )
                .await
            };
            if let Some(found) = ym_found {
                return Ok(Some(found));
            }
        } else {
            let primary_artist = artist
                .split([',', '&', ';'])
                .next()
                .map(str::trim)
                .unwrap_or(artist.trim());
            let q = format!("{primary_artist} {}", clean_genius_query(&title))
                .trim()
                .to_string();
            if !q.is_empty() {
                if let Ok(found_tracks) = yandex::search(&state.ym_client, &settings.yandex_token, &q).await {
                    let target_dur = duration_ms.unwrap_or(0);
                    if let Some(idx) = matching::pick_best_match(&found_tracks, &title, &artist, target_dur) {
                        let best = &found_tracks[idx];
                        let dur_ok = target_dur == 0
                            || best.duration_ms == 0
                            || best.duration_ms.abs_diff(target_dur) <= 6000;
                        if dur_ok {
                            if let Some(ym_lyr) = yandex::get_yandex_only_lyrics(
                                &state.ym_client,
                                &settings.yandex_token,
                                &best.id,
                            )
                            .await
                            {
                                if ym_lyr.synced && !ym_lyr.lines.is_empty() {
                                    return Ok(Some(ym_lyr));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. LRCLIB (when not already checked in step 0) or plain LRCLIB fallback
    if settings.prefer_lrclib_lyrics {
        if let Some(plain_lrc) = lrclib_plain_fallback {
            if !track_id.starts_with("sc:") {
                return Ok(Some(plain_lrc));
            }
        }
    } else if !direct_ym_checked {
        if let Some(found) = yandex::get_lyrics_with_duration(
            &state.ym_client,
            &sc_c,
            &settings.yandex_token,
            &track_id,
            &title,
            &artist,
            duration_ms,
        )
        .await
        {
            if found.synced && !found.lines.is_empty() {
                return Ok(Some(found));
            }
            if !track_id.starts_with("sc:") {
                return Ok(Some(found));
            }
        }
    }

    if let Some(plain_sp) = sp_plain_fallback {
        return Ok(Some(plain_sp));
    }

    if track_id.starts_with("sc:") {
        let desc_fut = async {
            if settings.soundcloud_client_id.is_empty() {
                None
            } else {
                soundcloud::get_track_description(
                    &sc_c,
                    &settings.soundcloud_client_id,
                    &settings.soundcloud_oauth_token,
                    &track_id,
                )
                .await
            }
        };
        let (sc_g1, sc_g2) = sc_clients(&state);
        let genius_clients = [&sc_g1, &sc_g2, &state.ym_client];
        let genius_fut = fetch_genius_lyrics(&genius_clients, &title, &artist);
        let (desc_opt, genius_opt) = tokio::join!(desc_fut, genius_fut);

        match (desc_opt, genius_opt) {
            (Some(desc), Some(genius)) => {
                if text_overlap_ratio(&desc, &genius) >= 0.30 {
                    return Ok(Some(LyricsData {
                        synced: false,
                        lines: vec![],
                        plain: Some(desc),
                        source: "soundcloud-description".to_string(),
                    }));
                } else {
                    return Ok(Some(LyricsData {
                        synced: false,
                        lines: vec![],
                        plain: Some(genius),
                        source: "genius".to_string(),
                    }));
                }
            }
            (None, Some(genius)) => {
                return Ok(Some(LyricsData {
                    synced: false,
                    lines: vec![],
                    plain: Some(genius),
                    source: "genius".to_string(),
                }));
            }
            (Some(desc), None) => {
                if desc.lines().filter(|l| !l.trim().is_empty()).count() >= 4 {
                    return Ok(Some(LyricsData {
                        synced: false,
                        lines: vec![],
                        plain: Some(desc),
                        source: "soundcloud-description".to_string(),
                    }));
                }
            }
            (None, None) => {}
        }
    } else {
        let (sc_g1, sc_g2) = sc_clients(&state);
        if let Some(genius) = fetch_genius_lyrics(&[&sc_g1, &sc_g2, &state.ym_client], &title, &artist).await {
            return Ok(Some(LyricsData {
                synced: false,
                lines: vec![],
                plain: Some(genius),
                source: "genius".to_string(),
            }));
        }
    }

    Ok(None)
}

#[tauri::command]
async fn like_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    let uid = ensure_uid(&state, &token).await?;
    yandex::like_track(&state.ym_client, &token, uid, &track_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn unlike_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    let uid = ensure_uid(&state, &token).await?;
    yandex::unlike_track(&state.ym_client, &token, uid, &track_id, None)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_liked_track_ids(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let mut keys: Vec<String> = state.db.get_local_liked_keys();
    let token = state.settings.lock().unwrap().yandex_token.clone();
    if !token.is_empty() {
        if let Ok(uid) = ensure_uid(&state, &token).await {
            if let Ok(ym_ids) = yandex::get_liked_track_ids(&state.ym_client, &token, uid).await {
                for id in ym_ids {
                    let k = format!("yandex:{id}");
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
            }
        }
    }
    let unliked = state.db.get_local_unliked_keys(None);
    if !unliked.is_empty() {
        keys.retain(|k| !unliked.contains(k));
    }
    Ok(keys)
}

fn local_liked_key(track: &Track) -> String {
    let src = match track.source {
        TrackSource::Yandex => "yandex",
        TrackSource::Soundcloud => "soundcloud",
        TrackSource::Spotify => "spotify",
        TrackSource::Youtube => "youtube",
        TrackSource::Vk => "vk",
    };
    format!("{src}:{}", track.id)
}

/// Normalized search queries for fuzzy matching a track in another catalog:
/// raw titles often carry "(feat. …)", "Artist - " prefixes and decorations
/// that make catalog search return unrelated results.
fn mirror_search_queries(track: &Track) -> Vec<String> {
    let artist_main = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let artists_joined = track
        .artists
        .iter()
        .map(|a| a.name.clone())
        .collect::<Vec<_>>()
        .join(" ");
    let title_norm = matching::normalize_text(&track.title);
    vec![
        format!("{} {}", title_norm, matching::normalize_text(&artists_joined))
            .trim()
            .to_string(),
        format!("{} {}", title_norm, matching::normalize_text(&artist_main))
            .trim()
            .to_string(),
    ]
}

/// Likes/unlikes a track in the user's Spotify library.
/// Spotify tracks are updated directly by id; tracks from other sources are
/// matched via Spotify search (artist + title + duration) and the found id is
/// remembered in the DB so an unlike removes the same track.
/// Returns Ok(true) when Spotify was actually updated.
async fn mirror_like_to_spotify(state: &AppState, track: &Track, liked: bool) -> Result<bool, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !spotify_user_auth_present(&settings) {
        return Ok(false);
    }
    if matches!(track.source, TrackSource::Spotify) {
        let is_fallback_id = track
            .id
            .strip_prefix("sp:")
            .map(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
            .unwrap_or(true);
        if is_fallback_id {
            return Ok(false);
        }
        if liked {
            spotify_with_auth(state, |c, tok| {
                let id = track.id.clone();
                async move { spotify::like_track(&c, &tok, &id).await }
            })
            .await?;
        } else {
            spotify_with_auth(state, |c, tok| {
                let id = track.id.clone();
                async move { spotify::unlike_track(&c, &tok, &id).await }
            })
            .await?;
        }
        return Ok(true);
    }
    let key = local_liked_key(track);
    let sp_id = if let Some(linked) = state.db.get_like_link(&key) {
        linked
    } else if liked {
        let artist_main = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
        let mut found: Option<String> = None;
        for q in mirror_search_queries(track) {
            if q.is_empty() {
                continue;
            }
            let results = spotify_with_auth(state, |c, tok| {
                let q = q.clone();
                async move { spotify::search_tracks(&c, &tok, &q, 10).await }
            })
            .await?;
            if let Some(idx) =
                matching::pick_best_match(&results, &track.title, &track.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" "), track.duration_ms)
            {
                let raw = results[idx].id.strip_prefix("sp:").unwrap_or(&results[idx].id);
                found = Some(raw.to_string());
                break;
            }
        }
        let Some(id) = found else {
            eprintln!(
                "[spotify-like] no match for {} - {} ({})",
                track.title, artist_main, track.duration_ms
            );
            return Ok(false);
        };
        id
    } else {
        // Never mirrored → nothing to remove on Spotify.
        return Ok(false);
    };
    if liked {
        spotify_with_auth(state, |c, tok| {
            let id = sp_id.clone();
            async move { spotify::like_track(&c, &tok, &id).await }
        })
        .await?;
        let _ = state.db.set_like_link(&key, &sp_id);
        eprintln!("[spotify-like] mirrored like {} -> spotify:{}", key, sp_id);
    } else {
        spotify_with_auth(state, |c, tok| {
            let id = sp_id.clone();
            async move { spotify::unlike_track(&c, &tok, &id).await }
        })
        .await?;
        let _ = state.db.remove_like_link(&key);
        eprintln!("[spotify-like] mirrored unlike {} -> spotify:{}", key, sp_id);
    }
    Ok(true)
}

/// Likes/unlikes a track in the user's Яндекс Музыка likes.
/// Yandex tracks are updated directly by id; tracks from other sources are
/// matched via Yandex search (artist + title + duration) and linked in the DB.
/// Returns Ok(true) if Yandex was updated.
async fn mirror_like_to_yandex(state: &AppState, track: &Track, liked: bool) -> Result<bool, String> {
    let token = state.settings.lock().unwrap().yandex_token.trim().to_string();
    if token.is_empty() {
        return Ok(false);
    }
    if matches!(track.source, TrackSource::Yandex) {
        let uid = ensure_uid(state, &token).await?;
        if liked {
            yandex::like_track(&state.ym_client, &token, uid, &track.id)
                .await
                .map_err(|e| e.to_string())?;
        } else {
            let album_id = track.album.as_ref().map(|a| a.id.as_str());
            yandex::unlike_track(&state.ym_client, &token, uid, &track.id, album_id)
                .await
                .map_err(|e| e.to_string())?;
        }
        return Ok(true);
    }
    let key = local_liked_key(track);
    let ym_id = if let Some(linked) = state.db.get_yandex_like_link(&key) {
        linked
    } else if liked {
        let artist_main = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
        let mut found: Option<String> = None;
        for q in mirror_search_queries(track) {
            if q.is_empty() {
                continue;
            }
            let results = yandex::search(&state.ym_client, &token, &q)
                .await
                .map_err(|e| e.to_string())?;
            if let Some(idx) =
                matching::pick_best_match(&results, &track.title, &track.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" "), track.duration_ms)
            {
                found = Some(results[idx].id.clone());
                break;
            }
        }
        let Some(id) = found else {
            eprintln!(
                "[yandex-like] no match for {} - {} ({})",
                track.title, artist_main, track.duration_ms
            );
            return Ok(false);
        };
        id
    } else {
        return Ok(false);
    };
    let uid = ensure_uid(state, &token).await?;
    if liked {
        yandex::like_track(&state.ym_client, &token, uid, &ym_id)
            .await
            .map_err(|e| e.to_string())?;
        let _ = state.db.set_yandex_like_link(&key, &ym_id);
        eprintln!("[yandex-like] mirrored like {} -> yandex:{}", key, ym_id);
    } else {
        yandex::unlike_track(&state.ym_client, &token, uid, &ym_id, None)
            .await
            .map_err(|e| e.to_string())?;
        let _ = state.db.remove_yandex_like_link(&key);
        eprintln!("[yandex-like] mirrored unlike {} -> yandex:{}", key, ym_id);
    }
    Ok(true)
}

/// Likes/unlikes a track in the user's SoundCloud favorites.
/// SoundCloud tracks are updated directly; tracks from other sources are
/// matched via SoundCloud search and linked in the DB.
#[allow(dead_code)]
fn auth_webview_data_dir() -> std::path::PathBuf {
    let mut dir = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    dir.push("Volna");
    dir.push("auth-webview");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[allow(dead_code)]
fn sc_webview_data_dir() -> std::path::PathBuf {
    auth_webview_data_dir()
}

/// Returns Ok(true) if SoundCloud was updated.
async fn mirror_like_to_soundcloud(
    state: &AppState,
    track: &Track,
    liked: bool,
) -> Result<bool, String> {
    let (mut cid, token, cookies) = {
        let s = state.settings.lock().unwrap();
        (
            s.soundcloud_client_id.trim().to_string(),
            s.soundcloud_oauth_token.trim().to_string(),
            s.soundcloud_cookies.trim().to_string(),
        )
    };
    if token.is_empty() {
        return Ok(false);
    }
    let sc_client = state.sc_client.lock().unwrap().clone();
    if cid.is_empty() {
        if let Ok(discovered) = soundcloud::discover_client_id(&sc_client).await {
            cid = discovered.clone();
            let mut s = state.settings.lock().unwrap();
            s.soundcloud_client_id = discovered;
            let _ = state.db.save_settings(&s);
        }
    }
    if cid.is_empty() {
        return Err("client_id SoundCloud не найден — войдите в SoundCloud заново".to_string());
    }
    let key = local_liked_key(track);
    let target_id = if matches!(track.source, TrackSource::Soundcloud) {
        track.id.clone()
    } else if let Some(linked) = state.db.get_soundcloud_like_link(&key) {
        linked
    } else if liked {
        let artist_main = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
        let mut found: Option<String> = None;
        for q in mirror_search_queries(track) {
            if q.is_empty() {
                continue;
            }
            let mut results = soundcloud::search_tracks(&sc_client, &cid, &token, &q)
                .await
                .map_err(|e| e.to_string())?;
            for r in results.iter_mut() {
                r.available = true;
            }
            if let Some(idx) =
                matching::pick_best_match(&results, &track.title, &track.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(" "), track.duration_ms)
            {
                found = Some(results[idx].id.clone());
                break;
            }
        }
        let Some(id) = found else {
            eprintln!(
                "[soundcloud-like] no match for {} - {} ({})",
                track.title, artist_main, track.duration_ms
            );
            return Ok(false);
        };
        id
    } else {
        return Ok(false);
    };
    let (sc_primary, sc_alt) = sc_clients(state);
    let sc_list = [sc_primary, sc_alt];
    let cached_uid = *state.sc_user_id.lock().unwrap();
    let (active_sc, user_id) = if let Some(id) = cached_uid {
        (sc_list[0].clone(), id)
    } else {
        let mut account_res = Err(anyhow::anyhow!("SoundCloud клиент не доступен"));
        let mut chosen = sc_list[0].clone();
        for c in &sc_list {
            match soundcloud::verify_token(c, &cid, &token).await {
                Ok(acc) => {
                    chosen = c.clone();
                    account_res = Ok(acc);
                    break;
                }
                Err(e) => account_res = Err(e),
            }
        }
        let account = account_res.map_err(|e| e.to_string())?;
        *state.sc_user_id.lock().unwrap() = Some(account.id);
        (chosen, account.id)
    };
    let mut like_res = soundcloud::set_track_like(&active_sc, &cid, &token, &cookies, user_id, &target_id, liked).await;
    if like_res.is_err() && sc_list.len() > 1 {
        for c in &sc_list {
            if let Ok(()) = soundcloud::set_track_like(c, &cid, &token, &cookies, user_id, &target_id, liked).await {
                like_res = Ok(());
                break;
            }
        }
    }
    if let Err(ref err) = like_res {
        let err_s = err.to_string();
        if err_s.contains("401") || err_s.contains("403") {
            if let Ok(fresh_cid) = soundcloud::discover_client_id(&sc_list[0]).await {
                {
                    let mut s = state.settings.lock().unwrap();
                    s.soundcloud_client_id = fresh_cid.clone();
                    let _ = state.db.save_settings(&s);
                }
                for c in &sc_list {
                    if let Ok(()) = soundcloud::set_track_like(c, &fresh_cid, &token, &cookies, user_id, &target_id, liked).await {
                        like_res = Ok(());
                        break;
                    }
                }
            }
        }
    }
    like_res.map_err(|e| e.to_string())?;
    if !matches!(track.source, TrackSource::Soundcloud) {
        if liked {
            let _ = state.db.set_soundcloud_like_link(&key, &target_id);
        } else {
            let _ = state.db.remove_soundcloud_like_link(&key);
        }
    }
    eprintln!(
        "[soundcloud-like] {} {} -> {}",
        if liked { "liked" } else { "unliked" },
        key,
        target_id
    );
    Ok(true)
}

/// Toggles a like.
///
/// Default: the track is saved on the platform it was found on (Яндекс Музыка
/// track → Яндекс likes, Spotify → Spotify, SoundCloud → SoundCloud) plus in
/// Волна's own liked list. If the user enabled a priority like account in the
/// settings, every like goes to that account instead.
#[tauri::command]
fn focus_main_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Critical));
        let app_h = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(3500)).await;
            if let Some(win) = app_h.get_webview_window("main") {
                let _ = win.set_always_on_top(false);
            }
        });
    }
    Ok(())
}

#[tauri::command]
async fn resolve_track_share_url(state: State<'_, AppState>, track: Track) -> Result<String, String> {
    if let Some(ref existing) = track.share_url {
        let trimmed = existing.trim();
        if trimmed.starts_with("http") && !trimmed.contains("/search?q=") {
            return Ok(trimmed.to_string());
        }
    }
    match track.source {
        TrackSource::Yandex => {
            let clean_id = track.id.strip_prefix("ym:").unwrap_or(&track.id);
            if let Some(ref alb) = track.album {
                let alb_id = alb.id.trim();
                if !alb_id.is_empty() {
                    return Ok(format!("https://music.yandex.ru/album/{alb_id}/track/{clean_id}"));
                }
            }
            Ok(format!("https://music.yandex.ru/track/{clean_id}"))
        }
        TrackSource::Spotify => {
            let clean_id = track
                .id
                .strip_prefix("sp:")
                .or_else(|| track.id.strip_prefix("spotify:track:"))
                .unwrap_or(&track.id);
            Ok(format!("https://open.spotify.com/track/{clean_id}"))
        }
        TrackSource::Soundcloud => {
            let raw_id = track.id.strip_prefix("sc:").unwrap_or(&track.id);
            if !raw_id.is_empty() && raw_id.chars().all(|c| c.is_ascii_digit()) {
                let (mut cid, token) = {
                    let s = state.settings.lock().unwrap();
                    (
                        s.soundcloud_client_id.trim().to_string(),
                        s.soundcloud_oauth_token.trim().to_string(),
                    )
                };
                let (sc_primary, sc_alt) = sc_clients(&state);
                if cid.is_empty() {
                    if let Ok(discovered) = soundcloud::discover_client_id(&sc_primary).await {
                        cid = discovered.clone();
                        let mut s = state.settings.lock().unwrap();
                        s.soundcloud_client_id = discovered;
                        let _ = state.db.save_settings(&s);
                    }
                }
                if !cid.is_empty() {
                    for c in [&sc_primary, &sc_alt] {
                        if let Some(fetched) = soundcloud::get_track(c, &cid, &token, raw_id).await {
                            if let Some(url) = fetched.share_url {
                                if !url.trim().is_empty() {
                                    return Ok(url);
                                }
                            }
                        }
                    }
                }
            }
            let q = format!(
                "{} {}",
                track.artists.first().map(|a| a.name.as_str()).unwrap_or(""),
                track.title
            );
            let encoded: String = q
                .trim()
                .bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                        (b as char).to_string()
                    }
                    b' ' => "+".to_string(),
                    _ => format!("%{b:02X}"),
                })
                .collect();
            Ok(format!("https://soundcloud.com/search?q={encoded}"))
        }
        TrackSource::Youtube => {
            let vid = track.id.strip_prefix("yt:").unwrap_or(&track.id);
            Ok(format!("https://music.youtube.com/watch?v={vid}"))
        }
        TrackSource::Vk => {
            let clean = track.id.strip_prefix("vk:").unwrap_or(&track.id);
            Ok(format!("https://vk.com/audio{clean}"))
        }
    }
}

async fn refresh_vk_token(state: &AppState) -> Result<String, String> {
    if let Some(reason) = vkmusic::is_vk_cooldown_active() {
        return Err(reason);
    }
    static LAST_VK_REFRESH: once_cell::sync::Lazy<std::sync::Mutex<Option<std::time::Instant>>> =
        once_cell::sync::Lazy::new(|| std::sync::Mutex::new(None));
    {
        let mut g = LAST_VK_REFRESH.lock().unwrap();
        if let Some(prev) = *g {
            if prev.elapsed() < std::time::Duration::from_secs(900) {
                return Err("Сессия VK обновлялась недавно — подождите 15 минут или войдите заново.".to_string());
            }
        }
        *g = Some(std::time::Instant::now());
    }
    let cookies = state.settings.lock().unwrap().vk_cookies.clone();
    if cookies.trim().is_empty() {
        return Err("Сессия VK истекла — войдите заново через «Войти в VK».".to_string());
    }
    let web_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    for (login_url, origin, referer) in [
        ("https://login.vk.ru/?act=web_token&v=1&app_id=6287487", "https://vk.ru", "https://vk.ru/"),
        ("https://login.vk.com/?act=web_token&v=1&app_id=6287487", "https://vk.com", "https://vk.com/"),
    ] {
        let Ok(resp) = web_client
            .post(login_url)
            .header("Cookie", &cookies)
            .header("Origin", origin)
            .header("Referer", referer)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("User-Agent", vkmusic::VK_WEB_UA)
            .body("version=1&app_id=6287487")
            .send()
            .await
        else {
            continue;
        };
        let json: serde_json::Value = resp.json().await.unwrap_or_default();
        let tok = json
            .pointer("/data/access_token")
            .or_else(|| json.get("access_token"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if !tok.is_empty() {
            let mut s_guard = state.settings.lock().unwrap();
            s_guard.vk_token = tok.clone();
            let _ = state.db.save_settings(&s_guard);
            return Ok(tok);
        }
    }
    Err("Не удалось обновить сессию VK — войдите заново через «Войти в VK».".to_string())
}

#[derive(serde::Serialize)]
struct VkLikedPageResponse {
    tracks: Vec<Track>,
    total: usize,
    next_offset: usize,
    has_more: bool,
}

fn merge_vk_tracks(existing: &mut Vec<Track>, incoming: Vec<Track>) {
    let mut seen: std::collections::HashSet<String> = existing.iter().map(|t| t.id.clone()).collect();
    for tr in incoming {
        if seen.insert(tr.id.clone()) {
            existing.push(tr);
        }
    }
}

#[tauri::command]
async fn get_vk_liked_tracks_page(
    state: State<'_, AppState>,
    offset: Option<usize>,
    force_refresh: Option<bool>,
) -> Result<VkLikedPageResponse, String> {
    let tok = state.settings.lock().unwrap().vk_token.clone();
    if tok.trim().is_empty() {
        return Ok(VkLikedPageResponse {
            tracks: Vec::new(),
            total: 0,
            next_offset: 0,
            has_more: false,
        });
    }
    let _guard = state.vk_sync_lock.lock().await;
    let force = force_refresh.unwrap_or(false);
    let now_sec = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let db_cache = state.db.load_vk_liked_cache(&tok);

    // Если запрос не принудительный и offset == None (обычное открытие библиотеки) — отдаём SQLite-кэш (TTL 24ч)
    if !force && offset.is_none() {
        if let Some((tracks, total, next_offset, has_more, updated_at)) = db_cache.clone() {
            if !tracks.is_empty() && (now_sec - updated_at) < 86400 {
                *state.vk_liked_cache.lock().unwrap() =
                    Some((std::time::Instant::now(), tok.clone(), tracks.clone()));
                return Ok(VkLikedPageResponse {
                    tracks,
                    total,
                    next_offset,
                    has_more,
                });
            }
        }
    }

    let req_offset = offset.unwrap_or(0);
    let page = match vkmusic::get_liked_tracks_page(&tok, req_offset, 200).await {
        Ok(p) => Ok(p),
        Err(e) if e.starts_with("VK_AUTH_EXPIRED:") => {
            let fresh = refresh_vk_token(&state).await?;
            vkmusic::get_liked_tracks_page(&fresh, req_offset, 200).await
        }
        Err(e) => Err(e),
    };

    match page {
        Ok(p) => {
            let active_tok = state.settings.lock().unwrap().vk_token.clone();
            let mut merged = if req_offset > 0 {
                db_cache.map(|(t, _, _, _, _)| t).unwrap_or_default()
            } else {
                Vec::new()
            };
            merge_vk_tracks(&mut merged, p.items);
            let total = p.total.max(merged.len());
            let next_offset = p.next_offset;
            let has_more = p.has_more;
            let _ = state
                .db
                .save_vk_liked_cache(&active_tok, &merged, total, next_offset, has_more);
            *state.vk_liked_cache.lock().unwrap() =
                Some((std::time::Instant::now(), active_tok, merged.clone()));
            Ok(VkLikedPageResponse {
                tracks: merged,
                total,
                next_offset,
                has_more,
            })
        }
        Err(e) => {
            if req_offset == 0 {
                if let Some((tracks, total, next_offset, has_more, _)) = db_cache {
                    if !tracks.is_empty() {
                        return Ok(VkLikedPageResponse {
                            tracks,
                            total,
                            next_offset,
                            has_more,
                        });
                    }
                }
            }
            Err(e)
        }
    }
}

#[tauri::command]
async fn get_vk_liked_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let resp = get_vk_liked_tracks_page(state, None, Some(false)).await?;
    Ok(resp.tracks)
}

#[tauri::command]
async fn get_vk_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    let tok = state.settings.lock().unwrap().vk_token.clone();
    if tok.trim().is_empty() {
        return Ok(Vec::new());
    }
    match vkmusic::get_playlists(&state.ym_client, &tok).await {
        Ok(list) => Ok(list),
        Err(e) if e.starts_with("VK_AUTH_EXPIRED:") => {
            let fresh = refresh_vk_token(&state).await?;
            vkmusic::get_playlists(&state.ym_client, &fresh).await
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
async fn get_vk_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    let tok = state.settings.lock().unwrap().vk_token.clone();
    if tok.trim().is_empty() {
        return Err("Войдите в VK Музыку для загрузки плейлиста".into());
    }
    match vkmusic::get_playlist_tracks(&state.ym_client, &tok, &playlist_id).await {
        Ok(list) => Ok(list),
        Err(e) if e.starts_with("VK_AUTH_EXPIRED:") => {
            let fresh = refresh_vk_token(&state).await?;
            vkmusic::get_playlist_tracks(&state.ym_client, &fresh, &playlist_id).await
        }
        Err(e) => Err(e),
    }
}

async fn fetch_youtube_playlist(
    client: &reqwest::Client,
    list_id: &str,
) -> Result<(String, String, Vec<Track>), String> {
    let page_url = format!("https://www.youtube.com/playlist?list={list_id}&hl=ru");
    let html = client
        .get(&page_url)
        .header("User-Agent", vkmusic::VK_WEB_UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7")
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить плейлист YouTube: {e}"))?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let marker = "var ytInitialData = ";
    let alt_marker = "window[\"ytInitialData\"] = ";
    let start = html
        .find(marker)
        .map(|i| i + marker.len())
        .or_else(|| html.find(alt_marker).map(|i| i + alt_marker.len()))
        .ok_or_else(|| "Не удалось разобрать страницу плейлиста YouTube".to_string())?;
    let tail = &html[start..];
    let end = tail
        .find(";</script>")
        .or_else(|| tail.find(";\n"))
        .unwrap_or(tail.len());
    let json: serde_json::Value = serde_json::from_str(tail[..end].trim())
        .map_err(|e| format!("Ошибка парсинга YouTube плейлиста: {e}"))?;

    let pl_title = json
        .pointer("/metadata/playlistMetadataRenderer/title")
        .or_else(|| json.pointer("/header/playlistHeaderRenderer/title/simpleText"))
        .and_then(|v| v.as_str())
        .unwrap_or("Плейлист YouTube")
        .to_string();

    let mut tracks: Vec<Track> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    fn walk_yt(v: &serde_json::Value, out: &mut Vec<Track>, seen: &mut std::collections::HashSet<String>) {
        match v {
            serde_json::Value::Object(map) => {
                if let Some(vr) = map.get("playlistVideoRenderer") {
                    let vid = vr.get("videoId").and_then(|x| x.as_str()).unwrap_or("");
                    if !vid.is_empty() && seen.insert(vid.to_string()) {
                        let title = vr
                            .pointer("/title/runs/0/text")
                            .or_else(|| vr.pointer("/title/simpleText"))
                            .and_then(|x| x.as_str())
                            .unwrap_or("Unknown")
                            .to_string();
                        let artist_name = vr
                            .pointer("/shortBylineText/runs/0/text")
                            .and_then(|x| x.as_str())
                            .unwrap_or("YouTube")
                            .to_string();
                        let artist_id = vr
                            .pointer("/shortBylineText/runs/0/navigationEndpoint/browseEndpoint/browseId")
                            .and_then(|x| x.as_str())
                            .unwrap_or("youtube")
                            .to_string();
                        let sec: u64 = vr
                            .get("lengthSeconds")
                            .and_then(|x| x.as_str())
                            .and_then(|s| s.parse().ok())
                            .unwrap_or(0);
                        let cover = vr
                            .pointer("/thumbnail/thumbnails")
                            .and_then(|x| x.as_array())
                            .and_then(|arr| arr.last())
                            .and_then(|t| t.get("url"))
                            .and_then(|u| u.as_str())
                            .map(|s| s.to_string());
                        out.push(Track {
                            id: format!("yt:{vid}"),
                            source: TrackSource::Youtube,
                            title,
                            version: None,
                            artists: vec![Artist {
                                id: format!("yt:{artist_id}"),
                                name: artist_name,
                                cover_url: None,
                            }],
                            album: None,
                            cover_url: cover,
                            duration_ms: sec * 1000,
                            explicit: false,
                            available: true,
                            bitrate: Some(128),
                            codec: Some("opus".to_string()),
                            stream_url: None,
                            background_video_url: None,
                            share_url: Some(format!("https://music.youtube.com/watch?v={vid}")),
                            play_count: None,
                            fckcensor_applied: false,
                            slopless: None,
                        });
                    }
                }
                for val in map.values() {
                    walk_yt(val, out, seen);
                }
            }
            serde_json::Value::Array(arr) => {
                for item in arr {
                    walk_yt(item, out, seen);
                }
            }
            _ => {}
        }
    }
    walk_yt(&json, &mut tracks, &mut seen);
    if tracks.is_empty() {
        return Err("В плейлисте YouTube не найдено треков (возможно, он приватный)".into());
    }
    let cover = tracks.first().and_then(|t| t.cover_url.clone()).unwrap_or_default();
    Ok((pl_title, cover, tracks))
}

#[tauri::command]
async fn import_playlist_from_url(
    state: State<'_, AppState>,
    url: String,
    title: Option<String>,
) -> Result<CustomPlaylist, String> {
    let raw = url.trim();
    if raw.is_empty() {
        return Err("Вставьте ссылку на плейлист".into());
    }
    let lower = raw.to_ascii_lowercase();
    let settings = state.settings.lock().unwrap().clone();

    let (detected_title, cover_url, tracks): (String, String, Vec<Track>) =
        if lower.contains("spotify.com/playlist/") || lower.starts_with("spotify:playlist:") {
            let pid = if let Some(rest) = raw.strip_prefix("spotify:playlist:") {
                rest.split('?').next().unwrap_or(rest).trim().to_string()
            } else {
                raw.split("/playlist/")
                    .nth(1)
                    .unwrap_or("")
                    .split(&['?', '/'][..])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string()
            };
            if pid.is_empty() {
                return Err("Не удалось распознать ID плейлиста Spotify".into());
            }
            let pid_c = pid.clone();
            let list = spotify_with_auth(&state, move |c, tok| {
                let p = pid_c.clone();
                async move { spotify::get_playlist_tracks(&c, &tok, &p).await }
            })
            .await?;
            let cov = list.first().and_then(|t| t.cover_url.clone()).unwrap_or_default();
            ("Плейлист Spotify".to_string(), cov, list)
        } else if lower.contains("music.yandex.") && lower.contains("/playlists/") {
            let after_users = raw.split("/users/").nth(1).unwrap_or("");
            let uid_seg = after_users.split('/').next().unwrap_or("");
            let kind_seg = raw
                .split("/playlists/")
                .nth(1)
                .unwrap_or("")
                .split(&['?', '/'][..])
                .next()
                .unwrap_or("");
            let kind: i64 = kind_seg
                .parse()
                .map_err(|_| "Не удалось распознать номер плейлиста Яндекс Музыки".to_string())?;
            let uid: i64 = if let Ok(u) = uid_seg.parse::<i64>() {
                u
            } else if !settings.yandex_token.trim().is_empty() {
                let cached_uid = *state.uid.lock().unwrap();
                match cached_uid {
                    Some(u) => u,
                    None => yandex::verify_token(&state.ym_client, &settings.yandex_token)
                        .await
                        .map_err(|e| e.to_string())?
                        .uid,
                }
            } else {
                return Err("Для импорта плейлиста Яндекс Музыки по этой ссылке войдите в Яндекс Музыку".into());
            };
            let list = yandex::get_playlist_tracks(&state.ym_client, &settings.yandex_token, uid, kind)
                .await
                .map_err(|e| e.to_string())?;
            let cov = list.first().and_then(|t| t.cover_url.clone()).unwrap_or_default();
            ("Плейлист Яндекс Музыки".to_string(), cov, list)
        } else if lower.contains("soundcloud.com/") {
            let sc_c = state.sc_client.lock().unwrap().clone();
            let cid = if !settings.soundcloud_client_id.trim().is_empty() {
                settings.soundcloud_client_id.clone()
            } else {
                soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
            };
            let resolved = soundcloud::resolve_url(&sc_c, None, &cid, &settings.soundcloud_oauth_token, raw)
                .await
                .map_err(|e| e.to_string())?;
            let pl_id = resolved
                .get("id")
                .and_then(|v| v.as_i64())
                .map(|n| n.to_string())
                .ok_or_else(|| "Ссылка SoundCloud не является плейлистом".to_string())?;
            let detail = soundcloud::get_playlist_as_album(
                &sc_c,
                &cid,
                &settings.soundcloud_oauth_token,
                &pl_id,
            )
            .await
            .map_err(|e| e.to_string())?;
            let cov = detail.album.cover_url.unwrap_or_default();
            (detail.album.title, cov, detail.tracks)
        } else if lower.contains("vk.com/") || lower.contains("vk.ru/") {
            let tok = settings.vk_token.clone();
            if tok.trim().is_empty() {
                return Err("Для импорта плейлиста VK войдите в VK Музыку в настройках".into());
            }
            let pl_id = if let Some(part) = raw.split("/playlist/").nth(1) {
                part.split(&['?', '&', '#'][..]).next().unwrap_or("").trim().to_string()
            } else if let Some(part) = raw.split("audio_playlist").nth(1) {
                part.split(&['?', '&', '#', '/'][..]).next().unwrap_or("").trim().to_string()
            } else {
                String::new()
            };
            if pl_id.is_empty() {
                return Err("Укажите ссылку вида vk.com/music/playlist/...".into());
            }
            let list = match vkmusic::get_playlist_tracks(&state.ym_client, &tok, &pl_id).await {
                Ok(l) => l,
                Err(e) if e.starts_with("VK_AUTH_EXPIRED:") => {
                    let fresh = refresh_vk_token(&state).await?;
                    vkmusic::get_playlist_tracks(&state.ym_client, &fresh, &pl_id).await?
                }
                Err(e) => return Err(e),
            };
            let cov = list.first().and_then(|t| t.cover_url.clone()).unwrap_or_default();
            ("Плейлист VK".to_string(), cov, list)
        } else if lower.contains("youtube.com/") || lower.contains("youtu.be/") {
            let parsed_u = tauri::Url::parse(raw).map_err(|e| format!("Некорректная ссылка: {e}"))?;
            let list_id = parsed_u
                .query_pairs()
                .find(|(k, _)| k == "list")
                .map(|(_, v)| v.into_owned())
                .unwrap_or_default();
            if list_id.is_empty() {
                return Err("В ссылке YouTube отсутствует параметр ?list=...".into());
            }
            fetch_youtube_playlist(&state.ym_client, &list_id).await?
        } else {
            return Err("Поддерживаются ссылки на плейлисты Яндекс Музыки, Spotify, SoundCloud, YouTube/YT Music и VK".into());
        };

    if tracks.is_empty() {
        return Err("В плейлисте не найдено ни одного трека".into());
    }
    let final_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&detected_title)
        .to_string();

    state
        .db
        .create_custom_playlist_with_tracks(&final_title, &cover_url, &tracks)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn toggle_like_track(
    state: State<'_, AppState>,
    track: Track,
    liked: bool,
) -> Result<(), String> {
    let settings = state.settings.lock().unwrap().clone();
    let prio = settings.like_priority_enabled
        && matches!(
            settings.like_priority_account.trim(),
            "yandex" | "spotify" | "soundcloud"
        );
    let target: &str = if prio {
        settings.like_priority_account.trim()
    } else {
        match track.source {
            TrackSource::Yandex => "yandex",
            TrackSource::Soundcloud => "soundcloud",
            TrackSource::Spotify => "spotify",
            TrackSource::Youtube => "youtube",
            TrackSource::Vk => "vk",
        }
    };
    match target {
        "yandex" => {
            mirror_like_to_yandex(&state, &track, liked)
                .await
                .map_err(|e| format!("Яндекс Музыка: не удалось изменить лайк — {e}"))?;
        }
        "soundcloud" => {
            if let Err(e) = mirror_like_to_soundcloud(&state, &track, liked).await {
                if e.contains("некорректный id") {
                    return Err(format!("SoundCloud: {e}"));
                }
                eprintln!("[soundcloud-like] remote failed ({e}), saving locally only");
            }
        }
        _ => {
            mirror_like_to_spotify(&state, &track, liked)
                .await
                .map_err(|e| format!("Spotify: не удалось изменить лайк — {e}"))?;
        }
    }
    if !liked {
        if matches!(track.source, TrackSource::Yandex) && target != "yandex" {
            let _ = mirror_like_to_yandex(&state, &track, false).await;
        } else if matches!(track.source, TrackSource::Spotify) && target != "spotify" {
            let _ = mirror_like_to_spotify(&state, &track, false).await;
        } else if matches!(track.source, TrackSource::Soundcloud) && target != "soundcloud" {
            let _ = mirror_like_to_soundcloud(&state, &track, false).await;
        }
    }
    let src = match track.source {
        TrackSource::Yandex => "yandex",
        TrackSource::Soundcloud => "soundcloud",
        TrackSource::Spotify => "spotify",
        TrackSource::Youtube => "youtube",
        TrackSource::Vk => "vk",
    };
    if liked {
        let _ = state.db.clear_local_unliked(src, &track.id);
        state
            .db
            .save_local_liked_track(&track)
            .map_err(|e| e.to_string())?;
    } else {
        let _ = state.db.remove_local_liked_track(src, &track.id);
    }
    Ok(())
}

#[tauri::command]
async fn download_cover(
    state: State<'_, AppState>,
    cover_url: String,
    file_stem: String,
) -> Result<String, String> {
    let client = pick_cover_client(&state, &cover_url);
    cover::download_cover_to_downloads(&client, &cover_url, &file_stem)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn refresh_fckcensor_list(state: State<'_, AppState>) -> Result<usize, String> {
    let sc_c = state.sc_client.lock().unwrap().clone();
    match state.fckcensor.refresh_remote(&state.ym_client).await {
        Ok(n) => Ok(n),
        Err(_) => state
            .fckcensor
            .refresh_remote(&sc_c)
            .await
            .map_err(|e| e.to_string()),
    }
}

#[tauri::command]
async fn save_fckcensor_override(
    state: State<'_, AppState>,
    override_item: FckCensorOverride,
) -> Result<(), String> {
    state
        .db
        .save_fckcensor_override(&override_item)
        .map_err(|e| e.to_string())?;
    state.fckcensor.reload_local(&state.db);
    Ok(())
}

#[tauri::command]
async fn delete_fckcensor_override(
    state: State<'_, AppState>,
    entity_type: String,
    entity_id: String,
) -> Result<(), String> {
    state
        .db
        .delete_fckcensor_override(&entity_type, &entity_id)
        .map_err(|e| e.to_string())?;
    state.fckcensor.reload_local(&state.db);
    Ok(())
}

#[tauri::command]
async fn list_fckcensor_overrides(state: State<'_, AppState>) -> Result<Vec<FckCensorOverride>, String> {
    Ok(state.db.load_fckcensor_overrides())
}

#[tauri::command]
async fn check_slopless_track(
    state: State<'_, AppState>,
    track_id: String,
    artist_ids: Vec<String>,
) -> Result<Option<models::SloplessResult>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if !settings.slopless_enabled {
        return Ok(None);
    }
    Ok(slopless::check_track(
        &state.ym_client,
        &state.db,
        &track_id,
        &artist_ids,
        settings.slopless_threshold,
    )
    .await)
}

#[tauri::command]
async fn get_listening_stats(state: State<'_, AppState>) -> Result<ListeningStats, String> {
    Ok(state.db.get_listening_stats())
}

#[tauri::command]
async fn sync_cloud_stats(
    today_seconds: u64,
    total_seconds: u64,
    force_exact: bool,
    state: State<'_, AppState>,
) -> Result<ListeningStats, String> {
    Ok(state.db.apply_cloud_stats(today_seconds, total_seconds, force_exact))
}

fn open_in_system_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if url.starts_with("tg://") {
            if std::process::Command::new("explorer.exe")
                .arg(url)
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Не удалось открыть браузер: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Не удалось открыть браузер: {e}"))?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| format!("Не удалось открыть браузер: {e}"))?;
        return Ok(());
    }
}

fn extract_param_from_raw(raw: &str, keys: &[&str]) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(u) = reqwest::Url::parse(trimmed) {
        for (k, v) in u.query_pairs() {
            if keys.iter().any(|key| key.eq_ignore_ascii_case(&k)) && !v.is_empty() {
                return Some(v.into_owned());
            }
        }
        if let Some(frag) = u.fragment() {
            for pair in frag.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if keys.iter().any(|key| key.eq_ignore_ascii_case(k)) && !v.is_empty() {
                        return Some(percent_decode(v));
                    }
                }
            }
        }
    }
    for key in keys {
        for sep in ['=', ':'] {
            let pat = format!("{key}{sep}");
            if let Some(pos) = trimmed.find(&pat) {
                let rest = &trimmed[pos + pat.len()..];
                let val = rest
                    .split(['&', ';', ' ', '\n', '\r', '#'])
                    .next()
                    .unwrap_or("")
                    .trim();
                if !val.is_empty() {
                    return Some(percent_decode(val));
                }
            }
        }
    }
    None
}

async fn complete_yandex_token(app: &AppHandle, token: String) -> Result<String, String> {
    let state = app.state::<AppState>();
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err("Пустой токен Яндекс Музыки".to_string());
    }
    match yandex::verify_token(&state.ym_client, &token).await {
        Ok(account) => {
            {
                let mut s = state.settings.lock().unwrap();
                s.yandex_token = token.clone();
                let _ = state.db.save_settings(&s);
            }
            *state.uid.lock().unwrap() = Some(account.uid);
            let _ = app.emit(
                "yandex-auth-success",
                serde_json::json!({ "token": token, "account": account }),
            );
            Ok("ok".to_string())
        }
        Err(e) => {
            let msg = e.to_string();
            let _ = app.emit("yandex-auth-error", &msg);
            Err(msg)
        }
    }
}

async fn complete_soundcloud_token(
    app: &AppHandle,
    token: String,
    found_cid: String,
    found_cookies: String,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let token = token.trim().to_string();
    if token.is_empty() {
        return Err("Пустой токен SoundCloud".to_string());
    }
    let sc_c = state.sc_client.lock().unwrap().clone();
    let existing_cid = state.settings.lock().unwrap().soundcloud_client_id.clone();
    let cid = if !found_cid.is_empty() {
        found_cid
    } else if !existing_cid.is_empty() {
        existing_cid
    } else {
        soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
    };

    match soundcloud::verify_token(&sc_c, &cid, &token).await {
        Ok(account) => {
            {
                let mut s = state.settings.lock().unwrap();
                s.soundcloud_oauth_token = token.clone();
                if !cid.is_empty() {
                    s.soundcloud_client_id = cid.clone();
                }
                if !found_cookies.is_empty() {
                    s.soundcloud_cookies = found_cookies.clone();
                }
                let _ = state.db.save_settings(&s);
            }
            *state.sc_user_id.lock().unwrap() = Some(account.id);
            let _ = app.emit(
                "soundcloud-auth-success",
                serde_json::json!({
                    "token": token,
                    "client_id": cid,
                    "account": account
                }),
            );
            Ok("ok".to_string())
        }
        Err(e) => {
            let msg = e.to_string();
            let _ = app.emit("soundcloud-auth-error", &msg);
            Err(msg)
        }
    }
}

async fn handle_auth_deep_link(app: &AppHandle, link: &str) -> Result<String, String> {
    let parsed = reqwest::Url::parse(link.trim()).map_err(|e| format!("Некорректная ссылка: {e}"))?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    if host != "auth" {
        return Err("Не auth deep-link".to_string());
    }
    let platform = parsed.path().trim_matches('/').to_ascii_lowercase();
    let mut token = String::new();
    let mut client_id = String::new();
    let mut cookies = String::new();
    let mut sp_dc = String::new();
    let mut sp_t = String::new();
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "token" | "access_token" => token = v.into_owned(),
            "client_id" => client_id = v.into_owned(),
            "cookies" => cookies = v.into_owned(),
            "sp_dc" => sp_dc = v.into_owned(),
            "sp_t" => sp_t = v.into_owned(),
            _ => {}
        }
    }

    match platform.as_str() {
        "yandex" => complete_yandex_token(app, token).await,
        "soundcloud" => complete_soundcloud_token(app, token, client_id, cookies).await,
        "spotify" => {
            let state = app.state::<AppState>();
            if !sp_dc.is_empty() {
                let mut s = state.settings.lock().unwrap();
                s.spotify_sp_dc = sp_dc.clone();
                if !sp_t.is_empty() {
                    s.spotify_web_cookies = format!("sp_dc={sp_dc}; sp_t={sp_t}");
                } else {
                    s.spotify_web_cookies.clear();
                }
                let _ = state.db.save_settings(&s);
            }
            if !token.is_empty() {
                let res = finish_web_spotify_login(app, &token, None).await;
                if res == "ok" {
                    Ok(res)
                } else {
                    Err(res)
                }
            } else if !sp_dc.is_empty() {
                let tok = refresh_web_token_via_cookie(&state).await?;
                let res = finish_web_spotify_login(app, &tok, None).await;
                if res == "ok" {
                    Ok(res)
                } else {
                    Err(res)
                }
            } else {
                Err("В ссылке Spotify нет токена".to_string())
            }
        }
        _ => Err(format!("Неизвестная площадка авторизации: {platform}")),
    }
}

#[tauri::command]
fn open_browser_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://") || trimmed.starts_with("tg://")) {
        return Err("Unsupported URL scheme".to_string());
    }
    open_in_system_browser(trimmed)
}

#[derive(serde::Serialize)]
struct CloudHttpResponse {
    status: u16,
    body: String,
}

#[tauri::command]
async fn cloud_http_request(
    url: String,
    method: String,
    headers: std::collections::HashMap<String, String>,
    body: Option<String>,
    state: State<'_, AppState>,
) -> Result<CloudHttpResponse, String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Unsupported URL scheme".to_string());
    }
    let m = reqwest::Method::from_bytes(method.trim().to_ascii_uppercase().as_bytes())
        .unwrap_or(reqwest::Method::GET);
    let (proxied, direct) = sc_clients(&state);

    let send_with = |client: &reqwest::Client| {
        let mut req = client
            .request(m.clone(), trimmed)
            .timeout(std::time::Duration::from_secs(12));
        for (k, v) in &headers {
            req = req.header(k.as_str(), v.as_str());
        }
        if let Some(ref b) = body {
            req = req.body(b.clone());
        }
        req.send()
    };

    let resp = match send_with(&proxied).await {
        Ok(r) => r,
        Err(first_err) => match send_with(&direct).await {
            Ok(r) => r,
            Err(_) => return Err(first_err.to_string()),
        },
    };

    let status = resp.status().as_u16();
    let text = resp.text().await.map_err(|e| e.to_string())?;
    Ok(CloudHttpResponse { status, body: text })
}

#[tauri::command]
fn set_discord_rpc_jam(jam_url: Option<String>, state: State<'_, AppState>) {
    state.discord_rpc.set_jam_url(jam_url);
}

#[tauri::command]
async fn complete_browser_auth(
    app: AppHandle,
    _state: State<'_, AppState>,
    platform: String,
    raw_input: String,
) -> Result<String, String> {
    let trimmed = raw_input.trim();
    if trimmed.is_empty() {
        return Err("Вставьте ссылку или токен из браузера".to_string());
    }
    if trimmed.to_ascii_lowercase().starts_with("volna://auth/") {
        return handle_auth_deep_link(&app, trimmed).await;
    }

    match platform.trim().to_ascii_lowercase().as_str() {
        "yandex" => {
            let tok = extract_param_from_raw(trimmed, &["access_token", "token"])
                .unwrap_or_else(|| trimmed.to_string());
            complete_yandex_token(&app, tok).await
        }
        "soundcloud" => {
            let tok = extract_param_from_raw(trimmed, &["oauth_token", "token"])
                .unwrap_or_else(|| trimmed.to_string());
            let cid = extract_param_from_raw(trimmed, &["client_id"]).unwrap_or_default();
            complete_soundcloud_token(&app, tok, cid, String::new()).await
        }
        "spotify" => {
            if let Some(sp_dc) = extract_param_from_raw(trimmed, &["sp_dc"]) {
                return complete_spotify_sp_dc(&app, sp_dc, String::new(), String::new()).await;
            }
            if trimmed.starts_with("AQ") && !trimmed.contains('.') && trimmed.len() > 40 {
                return complete_spotify_sp_dc(&app, trimmed.to_string(), String::new(), String::new()).await;
            }
            let tok = extract_param_from_raw(trimmed, &["access_token", "token"])
                .unwrap_or_else(|| trimmed.to_string());
            let res = finish_web_spotify_login(&app, &tok, None).await;
            if res == "ok" {
                Ok(res)
            } else {
                Err(res)
            }
        }
        other => Err(format!("Неизвестная площадка: {other}")),
    }
}

static YM_DEVICE_AUTH_SEQ: AtomicU64 = AtomicU64::new(0);

#[tauri::command]
async fn open_vk_auth(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("vk-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }
    let parsed: tauri::Url = "https://vk.com/audios".parse().map_err(|e| format!("{e}"))?;
    let app_h = app.clone();
    let init_js = r#"
      (function(){
        let busy = false;
        let sent = false;

        function sendToken(tok) {
          if (sent) return;
          if (typeof tok !== 'string') return;
          const clean = tok.trim();
          if (clean.length <= 20) return;
          sent = true;
          try {
            location.replace('https://volna.local/vk-token?token=' + encodeURIComponent(clean));
          } catch {}
        }

        function extractFromObj(obj) {
          if (!obj || typeof obj !== 'object') return null;
          const nowSec = Math.floor(Date.now() / 1000);
          const candidates = [obj.data, obj];
          for (const c of candidates) {
            if (!c || typeof c !== 'object') continue;
            const tok = c.access_token;
            if (typeof tok === 'string' && tok.startsWith('vk1.') && tok.length > 20) {
              if (typeof c.expires === 'number' && c.expires > 0 && c.expires < nowSec + 30) {
                continue;
              }
              return tok;
            }
          }
          return null;
        }

        function scanStorage() {
          if (sent) return;
          const storages = [];
          try { storages.push(window.localStorage); } catch {}
          try { storages.push(window.sessionStorage); } catch {}
          for (const st of storages) {
            if (!st) continue;
            try {
              for (let i = 0; i < st.length; i++) {
                const k = st.key(i);
                if (!k) continue;
                const val = st.getItem(k);
                if (!val || val.indexOf('vk1.') === -1) continue;
                if (val.startsWith('vk1.') && val.length > 20 && val.indexOf('{') === -1) {
                  sendToken(val);
                  return;
                }
                try {
                  const parsed = JSON.parse(val);
                  const tok = extractFromObj(parsed);
                  if (tok) { sendToken(tok); return; }
                } catch {}
              }
            } catch {}
          }
        }

        function extractFromText(txt) {
          if (!txt || typeof txt !== 'string') return;
          const m = txt.match(/access_token=([^&\s]+)/);
          if (m && m[1]) {
            try {
              const dec = decodeURIComponent(m[1]);
              if (dec.startsWith('vk1.') && dec.length > 20) sendToken(dec);
            } catch {}
          }
        }

        try {
          const origFetch = window.fetch;
          if (typeof origFetch === 'function') {
            window.fetch = function(input, init) {
              try {
                const url = typeof input === 'string' ? input : (input && input.url) || '';
                if ((url.indexOf('api.vk.com') !== -1 || url.indexOf('api.vk.ru') !== -1) && init && init.body) {
                  if (typeof init.body === 'string') extractFromText(init.body);
                  else if (typeof URLSearchParams !== 'undefined' && init.body instanceof URLSearchParams) {
                    const t = init.body.get('access_token');
                    if (t && t.startsWith('vk1.')) sendToken(t);
                  }
                }
                if (url.indexOf('access_token=vk1.') !== -1) extractFromText(url);
              } catch {}
              const p = origFetch.apply(this, arguments);
              try {
                const url = typeof input === 'string' ? input : (input && input.url) || '';
                if (url.indexOf('web_token') !== -1 || url.indexOf('oauth') !== -1 || url.indexOf('token') !== -1) {
                  p.then(res => {
                    try {
                      res.clone().json().then(j => {
                        const tok = extractFromObj(j);
                        if (tok) sendToken(tok);
                      }).catch(() => {});
                    } catch {}
                  }).catch(() => {});
                }
              } catch {}
              return p;
            };
          }
        } catch {}

        try {
          const origOpen = XMLHttpRequest.prototype.open;
          const origSend = XMLHttpRequest.prototype.send;
          XMLHttpRequest.prototype.open = function(method, url) {
            try { this.__volnaUrl = String(url || ''); } catch {}
            return origOpen.apply(this, arguments);
          };
          XMLHttpRequest.prototype.send = function(body) {
            try {
              const url = this.__volnaUrl || '';
              if (typeof body === 'string' && (url.indexOf('api.vk.com') !== -1 || url.indexOf('api.vk.ru') !== -1)) {
                extractFromText(body);
              }
              if (url.indexOf('access_token=vk1.') !== -1) extractFromText(url);
              this.addEventListener('load', function() {
                try {
                  if (url.indexOf('web_token') !== -1 && typeof this.responseText === 'string' && this.responseText.indexOf('access_token') !== -1) {
                    const j = JSON.parse(this.responseText);
                    const tok = extractFromObj(j);
                    if (tok) sendToken(tok);
                  }
                } catch {}
              });
            } catch {}
            return origSend.apply(this, arguments);
          };
        } catch {}

        async function tryGrab() {
          if (busy || sent) return;
          scanStorage();
          if (sent) return;
          const host = (location && location.hostname || '').toLowerCase();
          if (host !== 'vk.com' && host !== 'm.vk.com' && host !== 'vk.ru' && host !== 'm.vk.ru') {
            return;
          }
          busy = true;
          try {
            const loginHost = host.endsWith('vk.ru') ? 'https://login.vk.ru' : 'https://login.vk.com';
            const r = await fetch(loginHost + '/?act=web_token&v=1&app_id=6287487', {
              method: 'POST',
              credentials: 'include',
              headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
              body: 'version=1&app_id=6287487'
            });
            const j = await r.json().catch(() => null);
            const tok = extractFromObj(j) || (j && ((j.data && j.data.access_token) || j.access_token));
            if (tok && typeof tok === 'string' && tok.length > 20) {
              sendToken(tok);
              return;
            }
          } catch {}
          busy = false;
        }

        setInterval(tryGrab, 2500);
        setTimeout(tryGrab, 1200);
      })();
    "#;
    let handled = Arc::new(AtomicBool::new(false));
    let handled_nav = handled.clone();
    let app_h2 = app.clone();
    tauri::WebviewWindowBuilder::new(&app, "vk-auth", tauri::WebviewUrl::External(parsed))
        .title("Вход в VK Музыку — Volna")
        .inner_size(940.0, 720.0)
        .resizable(true)
        .initialization_script(init_js)
        .on_navigation(move |url| {
            let s = url.as_str();
            if s.starts_with("https://volna.local/vk-token") {
                for (k, v) in url.query_pairs() {
                    if k == "token" && !v.trim().is_empty() {
                        if handled_nav.swap(true, Ordering::SeqCst) {
                            return false;
                        }
                        let tok = v.trim().to_string();
                        let st: State<'_, AppState> = app_h.state();
                        let mut vk_cookies_hdr = String::new();
                        if let Some(w) = app_h.get_webview_window("vk-auth") {
                            if let Ok(list) = w.cookies() {
                                let mut parts = Vec::new();
                                for c in list {
                                    let dom = c.domain().unwrap_or("").to_ascii_lowercase();
                                    if dom.ends_with("vk.ru") || dom.ends_with("vk.com") {
                                        if !c.value().is_empty() {
                                            parts.push(format!("{}={}", c.name(), c.value()));
                                        }
                                    }
                                }
                                vk_cookies_hdr = parts.join("; ");
                            }
                        }
                        {
                            let mut s_guard = st.settings.lock().unwrap();
                            s_guard.vk_token = tok.clone();
                            if !vk_cookies_hdr.is_empty() {
                                s_guard.vk_cookies = vk_cookies_hdr;
                            }
                            let _ = st.db.save_settings(&s_guard);
                        }
                        vkmusic::reset_vk_cooldown();
                        st.db.clear_vk_liked_cache();
                        *st.vk_liked_cache.lock().unwrap() = None;
                        let _ = app_h.emit("vk-auth-done", serde_json::json!({ "token": tok }));
                        if let Some(w) = app_h.get_webview_window("vk-auth") {
                            let _ = w.destroy();
                        }
                        return false;
                    }
                }
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let handled_poll = handled.clone();
    tauri::async_runtime::spawn(async move {
        let web_client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        for _ in 0..240 {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            if handled_poll.load(Ordering::SeqCst) {
                break;
            }
            let Some(w) = app_h2.get_webview_window("vk-auth") else {
                break;
            };
            let Ok(list) = w.cookies() else { continue; };
            let mut ru_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let mut com_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let mut all_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            let mut has_sid = false;
            for c in list {
                let val = c.value().trim();
                if val.is_empty() {
                    continue;
                }
                let dom = c.domain().unwrap_or("").to_ascii_lowercase();
                if !dom.ends_with("vk.ru") && !dom.ends_with("vk.com") {
                    continue;
                }
                let name = c.name().to_string();
                if matches!(name.as_str(), "remixsid" | "remixdsid" | "remixnsid") {
                    has_sid = true;
                }
                if dom.ends_with("vk.ru") {
                    ru_map.entry(name.clone()).or_insert_with(|| val.to_string());
                } else {
                    com_map.entry(name.clone()).or_insert_with(|| val.to_string());
                }
                all_map.entry(name).or_insert_with(|| val.to_string());
            }
            if !has_sid || all_map.is_empty() {
                continue;
            }
            let build_hdr = |m: &std::collections::HashMap<String, String>| -> String {
                m.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
            };
            let all_hdr = build_hdr(&all_map);
            let ru_hdr = if ru_map.is_empty() { all_hdr.clone() } else { build_hdr(&ru_map) };
            let com_hdr = if com_map.is_empty() { all_hdr.clone() } else { build_hdr(&com_map) };

            for (login_url, origin, referer, hdr) in [
                ("https://login.vk.ru/?act=web_token&v=1&app_id=6287487", "https://vk.ru", "https://vk.ru/", &ru_hdr),
                ("https://login.vk.com/?act=web_token&v=1&app_id=6287487", "https://vk.com", "https://vk.com/", &com_hdr),
            ] {
                if hdr.is_empty() || handled_poll.load(Ordering::SeqCst) {
                    continue;
                }
                let Ok(resp) = web_client
                    .post(login_url)
                    .header("Cookie", hdr)
                    .header("Origin", origin)
                    .header("Referer", referer)
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .header("User-Agent", vkmusic::VK_WEB_UA)
                    .body("version=1&app_id=6287487")
                    .send()
                    .await
                else {
                    continue;
                };
                let json: serde_json::Value = resp.json().await.unwrap_or_default();
                let tok = json
                    .pointer("/data/access_token")
                    .or_else(|| json.get("access_token"))
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();
                if tok.len() > 20 && !handled_poll.swap(true, Ordering::SeqCst) {
                    let st: State<'_, AppState> = app_h2.state();
                    {
                        let mut s_guard = st.settings.lock().unwrap();
                        s_guard.vk_token = tok.clone();
                        s_guard.vk_cookies = hdr.clone();
                        let _ = st.db.save_settings(&s_guard);
                    }
                    vkmusic::reset_vk_cooldown();
                    st.db.clear_vk_liked_cache();
                    *st.vk_liked_cache.lock().unwrap() = None;
                    let _ = app_h2.emit("vk-auth-done", serde_json::json!({ "token": tok }));
                    if let Some(win) = app_h2.get_webview_window("vk-auth") {
                        let _ = win.destroy();
                    }
                    return;
                }
            }
        }
    });
    Ok(())
}

#[tauri::command]
async fn grab_vk_browser_token(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let cookies: Vec<(String, String, String)> = tokio::task::spawn_blocking(|| {
        let mut all = Vec::new();
        #[cfg(target_os = "windows")]
        {
            all.extend(read_chromium_cookies_for_host("%vk.com"));
            all.extend(read_chromium_cookies_for_host("%vk.ru"));
        }
        let pid = std::process::id();
        let mut idx = 0usize;
        for profiles_dir in gecko_profile_dirs() {
            let Ok(entries) = std::fs::read_dir(&profiles_dir) else { continue; };
            for entry in entries.flatten() {
                let db_path = entry.path().join("cookies.sqlite");
                if !db_path.exists() { continue; }
                idx += 1;
                let tmp_db = std::env::temp_dir().join(format!("volna-ff-vk-{pid}-{idx}.sqlite"));
                if std::fs::copy(&db_path, &tmp_db).is_err() { continue; }
                if let Ok(conn) = rusqlite::Connection::open(&tmp_db) {
                    if let Ok(mut stmt) = conn.prepare("SELECT host, name, value FROM moz_cookies WHERE (host LIKE '%vk.com' OR host LIKE '%vk.ru') AND value != ''") {
                        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))) {
                            for row in rows.flatten() {
                                all.push(row);
                            }
                        }
                    }
                }
                let _ = std::fs::remove_file(&tmp_db);
            }
        }
        all
    })
    .await
    .map_err(|e| e.to_string())?;

    if cookies.is_empty() {
        return Err("В браузерах не найдена сессия VK (Chrome 127+/Edge шифруют куки через App-Bound v20). Нажмите «Войти в VK» для входа через встроенное окно.".into());
    }

    let mut ru_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut com_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut all_map: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for (host, name, val) in cookies {
        if val.is_empty() {
            continue;
        }
        let h_low = host.to_lowercase();
        if h_low.ends_with("vk.ru") {
            ru_map.entry(name.clone()).or_insert_with(|| val.clone());
        } else if h_low.ends_with("vk.com") {
            com_map.entry(name.clone()).or_insert_with(|| val.clone());
        }
        all_map.entry(name).or_insert(val);
    }
    let build_header = |m: &std::collections::HashMap<String, String>| -> String {
        m.iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("; ")
    };
    let all_header = build_header(&all_map);
    let ru_header = if ru_map.is_empty() { all_header.clone() } else { build_header(&ru_map) };
    let com_header = if com_map.is_empty() { all_header.clone() } else { build_header(&com_map) };

    let web_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut found_tok = String::new();
    let mut found_hdr = String::new();
    for (login_url, origin, referer, hdr) in [
        ("https://login.vk.ru/?act=web_token&v=1&app_id=6287487", "https://vk.ru", "https://vk.ru/", &ru_header),
        ("https://login.vk.com/?act=web_token&v=1&app_id=6287487", "https://vk.com", "https://vk.com/", &com_header),
    ] {
        if hdr.is_empty() {
            continue;
        }
        let Ok(resp) = web_client
            .post(login_url)
            .header("Cookie", hdr)
            .header("Origin", origin)
            .header("Referer", referer)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("User-Agent", vkmusic::VK_WEB_UA)
            .body("version=1&app_id=6287487")
            .send()
            .await
        else {
            continue;
        };
        let json: serde_json::Value = resp.json().await.unwrap_or_default();
        let tok = json
            .pointer("/data/access_token")
            .or_else(|| json.get("access_token"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if !tok.is_empty() {
            found_tok = tok;
            found_hdr = hdr.clone();
            break;
        }
    }

    if found_tok.is_empty() {
        return Err("Не удалось автоматически получить токен VK из браузера. Нажмите «Войти в VK» для подтверждения.".into());
    }

    {
        let mut s_guard = state.settings.lock().unwrap();
        s_guard.vk_token = found_tok.clone();
        if !found_hdr.is_empty() {
            s_guard.vk_cookies = found_hdr;
        }
        state.db.save_settings(&s_guard).map_err(|e| e.to_string())?;
    }
    vkmusic::reset_vk_cooldown();
    state.db.clear_vk_liked_cache();
    *state.vk_liked_cache.lock().unwrap() = None;
    let _ = app.emit("vk-auth-done", serde_json::json!({ "token": found_tok }));
    Ok(found_tok)
}

#[tauri::command]
async fn grab_ytmusic_browser_token(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let found = tokio::task::spawn_blocking(|| {
        #[cfg(target_os = "windows")]
        {
            for (_, name, val) in read_chromium_cookies_for_host("%youtube.com") {
                if matches!(name.as_str(), "SAPISID" | "__Secure-3PAPISID" | "SID") && !val.is_empty() {
                    return true;
                }
            }
        }
        let pid = std::process::id();
        let mut idx = 0usize;
        for profiles_dir in gecko_profile_dirs() {
            let Ok(entries) = std::fs::read_dir(&profiles_dir) else { continue; };
            for entry in entries.flatten() {
                let db_path = entry.path().join("cookies.sqlite");
                if !db_path.exists() { continue; }
                idx += 1;
                let tmp_db = std::env::temp_dir().join(format!("volna-ff-yt-{pid}-{idx}.sqlite"));
                if std::fs::copy(&db_path, &tmp_db).is_err() { continue; }
                let ok = rusqlite::Connection::open(&tmp_db)
                    .ok()
                    .and_then(|conn| {
                        conn.query_row(
                            "SELECT 1 FROM moz_cookies WHERE host LIKE '%youtube.com' AND name IN ('SAPISID', '__Secure-3PAPISID', 'SID') AND value != '' LIMIT 1",
                            [],
                            |_| Ok(true),
                        )
                        .ok()
                    })
                    .unwrap_or(false);
                let _ = std::fs::remove_file(&tmp_db);
                if ok {
                    return true;
                }
            }
        }
        false
    })
    .await
    .map_err(|e| e.to_string())?;

    if !found {
        return Err("В браузерах не найдена доступная сессия Google / YouTube Music (Chrome 127+/Edge шифруют куки через App-Bound v20). Нажмите «Войти» для входа через встроенное окно.".into());
    }

    {
        let mut s_guard = state.settings.lock().unwrap();
        s_guard.ytmusic_standalone = true;
        s_guard.ytmusic_account = "YouTube Music (браузер)".to_string();
        state.db.save_settings(&s_guard).map_err(|e| e.to_string())?;
    }
    let _ = app.emit("ytmusic-auth-done", serde_json::json!({ "account": "YouTube Music (браузер)" }));
    Ok("YouTube Music (браузер)".to_string())
}

#[tauri::command]
async fn open_ytmusic_auth(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("ytmusic-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }
    let parsed: tauri::Url = "https://music.youtube.com".parse().map_err(|e| format!("{e}"))?;
    let app_h = app.clone();
    let init_js = r#"
      (function(){
        const injectBar = () => {
          if (document.getElementById('volna-yt-bar')) return;
          const bar = document.createElement('div');
          bar.id = 'volna-yt-bar';
          bar.style.cssText = 'position:fixed;top:10px;right:14px;z-index:999999;display:flex;align-items:center;gap:10px;padding:8px 14px;border-radius:999px;background:#161822;color:#fff;font:600 12.5px Segoe UI,sans-serif;border:1px solid rgba(255,255,255,0.2);box-shadow:0 10px 28px rgba(0,0,0,0.55)';
          bar.innerHTML = '<span>Войдите в Google и нажмите:</span>';
          const btn = document.createElement('button');
          btn.textContent = 'Готово — подключить';
          btn.style.cssText = 'padding:6px 12px;border-radius:999px;border:none;background:#526eff;color:#fff;font:700 12px Segoe UI,sans-serif;cursor:pointer';
          btn.onclick = () => { location.href = 'https://volna.local/ytmusic-done'; };
          bar.appendChild(btn);
          document.body && document.body.appendChild(bar);
        };
        if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', injectBar);
        else injectBar();
        setInterval(injectBar, 1500);
      })();
    "#;
    tauri::WebviewWindowBuilder::new(&app, "ytmusic-auth", tauri::WebviewUrl::External(parsed))
        .title("Вход в YouTube Music — Volna")
        .inner_size(920.0, 720.0)
        .resizable(true)
        .initialization_script(init_js)
        .on_navigation(move |url| {
            let s = url.as_str();
            if s.starts_with("https://volna.local/ytmusic-done") {
                let st: State<'_, AppState> = app_h.state();
                {
                    let mut s_guard = st.settings.lock().unwrap();
                    s_guard.ytmusic_standalone = true;
                    s_guard.ytmusic_account = "YouTube Music".to_string();
                    let _ = st.db.save_settings(&s_guard);
                }
                let _ = app_h.emit("ytmusic-auth-done", serde_json::json!({ "account": "YouTube Music" }));
                if let Some(w) = app_h.get_webview_window("ytmusic-auth") {
                    let _ = w.close();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn open_yandex_auth(
    app: AppHandle,
    state: State<'_, AppState>,
    use_popup: Option<bool>,
) -> Result<(), String> {
    if use_popup != Some(true) {
        let client = state.ym_client.clone();
        let resp = client
            .post("https://oauth.yandex.ru/device/code")
            .form(&[("client_id", "23cabbbdc6cd418abb4b39c32c41195d")])
            .send()
            .await;

        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(v) = r.json::<serde_json::Value>().await {
                    let device_code = v
                        .get("device_code")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let user_code = v
                        .get("user_code")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string();
                    let verification_url = v
                        .get("verification_url")
                        .and_then(|x| x.as_str())
                        .unwrap_or("https://ya.ru/device")
                        .to_string();
                    let interval = v.get("interval").and_then(|x| x.as_u64()).unwrap_or(5).clamp(3, 10);
                    let expires_in = v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(300);

                    if !device_code.is_empty() && !user_code.is_empty() {
                        let open_url = format!(
                            "{}?user_code={}",
                            verification_url,
                            url_encode(&user_code)
                        );
                        open_in_system_browser(&open_url)?;
                        let _ = app.emit(
                            "yandex-device-code",
                            serde_json::json!({
                                "user_code": user_code,
                                "verification_url": verification_url,
                                "expires_in": expires_in,
                            }),
                        );

                        let seq = YM_DEVICE_AUTH_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
                        let app_c = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let deadline = tokio::time::Instant::now()
                                + std::time::Duration::from_secs(expires_in.min(600));
                            loop {
                                tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                                if YM_DEVICE_AUTH_SEQ.load(Ordering::SeqCst) != seq
                                    || tokio::time::Instant::now() >= deadline
                                {
                                    break;
                                }
                                let st = app_c.state::<AppState>();
                                let ym_c = st.ym_client.clone();
                                let poll_res = ym_c
                                    .post("https://oauth.yandex.ru/token")
                                    .form(&[
                                        ("grant_type", "device_code"),
                                        ("code", device_code.as_str()),
                                        ("client_id", "23cabbbdc6cd418abb4b39c32c41195d"),
                                        ("client_secret", "53bc75238f0c4d08a118e51fe9203300"),
                                    ])
                                    .send()
                                    .await;

                                let Ok(resp) = poll_res else {
                                    continue;
                                };
                                let Ok(body) = resp.json::<serde_json::Value>().await else {
                                    continue;
                                };
                                if let Some(tok) = body
                                    .get("access_token")
                                    .and_then(|x| x.as_str())
                                    .filter(|s| !s.is_empty())
                                {
                                    let _ = complete_yandex_token(&app_c, tok.to_string()).await;
                                    break;
                                }
                                let err = body
                                    .get("error")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or("");
                                if err == "authorization_pending" || err == "slow_down" || err.is_empty() {
                                    continue;
                                }
                                let desc = body
                                    .get("error_description")
                                    .and_then(|x| x.as_str())
                                    .unwrap_or(err);
                                let _ = app_c.emit("yandex-auth-error", desc.to_string());
                                break;
                            }
                        });

                        return Ok(());
                    }
                }
            }
        }

        return open_in_system_browser(
            "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d&force_confirm=yes",
        );
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, state, use_popup);
        return Err("На Android войдите через код устройства или вставьте токен Яндекса в настройках".into());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
    if let Some(existing) = app.get_webview_window("yandex-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let auth_url: tauri::Url = "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d&force_confirm=yes"
        .parse()
        .map_err(|e| format!("{e}"))?;

    let handled = Arc::new(AtomicBool::new(false));
    let app_handle = app.clone();

    let init_script = r#"
        (function() {
            function check() {
                var m = (location.hash + '&' + location.search).match(/access_token=([^&]+)/);
                if (m && m[1]) {
                    location.replace('https://volna.local/oauth-callback?token=' + encodeURIComponent(m[1]));
                }
            }
            check();
            window.addEventListener('hashchange', check);
            setInterval(check, 250);
        })();
    "#;

    WebviewWindowBuilder::new(&app, "yandex-auth", WebviewUrl::External(auth_url))
        .title("Вход через Яндекс ID")
        .inner_size(480.0, 680.0)
        .center()
        .initialization_script(init_script)
        .on_navigation(move |url| {
            let mut found_token: Option<String> = None;

            if url.host_str() == Some("volna.local") {
                for (k, v) in url.query_pairs() {
                    if k == "token" && !v.is_empty() {
                        found_token = Some(v.into_owned());
                        break;
                    }
                }
            } else if let Some(frag) = url.fragment() {
                for pair in frag.split('&') {
                    if let Some(val) = pair.strip_prefix("access_token=") {
                        if !val.is_empty() {
                            found_token = Some(val.to_string());
                            break;
                        }
                    }
                }
            }

            if let Some(token) = found_token {
                if !handled.swap(true, Ordering::SeqCst) {
                    let app_c = app_handle.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app_c.state::<AppState>();
                        match yandex::verify_token(&state.ym_client, &token).await {
                            Ok(account) => {
                                {
                                    let mut s = state.settings.lock().unwrap();
                                    s.yandex_token = token.clone();
                                    let _ = state.db.save_settings(&s);
                                }
                                *state.uid.lock().unwrap() = Some(account.uid);
                                let _ = app_c.emit(
                                    "yandex-auth-success",
                                    serde_json::json!({ "token": token, "account": account }),
                                );
                            }
                            Err(e) => {
                                let _ = app_c.emit("yandex-auth-error", e.to_string());
                            }
                        }
                        if let Some(w) = app_c.get_webview_window("yandex-auth") {
                            let _ = w.destroy();
                        }
                    });
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    Ok(())
    }
}

#[tauri::command]
async fn logout_yandex(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let old_token = {
        let mut s = state.settings.lock().unwrap();
        let tok = std::mem::take(&mut s.yandex_token);
        state.db.save_settings(&s).map_err(|e| e.to_string())?;
        tok
    };
    *state.uid.lock().unwrap() = None;

    if !old_token.trim().is_empty() {
        let ym_c = state.ym_client.clone();
        let _ = ym_c
            .post("https://oauth.yandex.ru/revoke_token")
            .timeout(std::time::Duration::from_secs(5))
            .form(&[
                ("access_token", old_token.as_str()),
                ("client_id", "23cabbbdc6cd418abb4b39c32c41195d"),
                ("client_secret", "53bc75238f0c4d08a118e51fe9203300"),
            ])
            .send()
            .await;
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    if let Some(w) = app.get_webview_window("yandex-auth") {
        let _ = w.clear_all_browsing_data();
        let _ = w.destroy();
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let _ = app;

    Ok(())
}

fn gecko_profile_dirs() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Some(cfg) = dirs::config_dir() else { return out; };
    for rel in [
        &["Mozilla", "Firefox", "Profiles"][..],
        &["Waterfox", "Profiles"][..],
        &["LibreWolf", "Profiles"][..],
        &["Zen", "Profiles"][..],
        &["Floorp", "Profiles"][..],
    ] {
        let mut p = cfg.clone();
        for seg in rel {
            p.push(seg);
        }
        if p.exists() {
            out.push(p);
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn dpapi_unprotect(data: &[u8]) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CryptUnprotectData};
    if data.is_empty() {
        return None;
    }
    unsafe {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        if CryptUnprotectData(&in_blob, None, None, None, None, 0, &mut out_blob).is_ok()
            && !out_blob.pbData.is_null()
        {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as _));
            return Some(slice);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn chromium_user_data_roots() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Some(local) = dirs::data_local_dir() {
        for rel in [
            &["Google", "Chrome", "User Data"][..],
            &["Microsoft", "Edge", "User Data"][..],
            &["Yandex", "YandexBrowser", "User Data"][..],
            &["BraveSoftware", "Brave-Browser", "User Data"][..],
            &["Vivaldi", "User Data"][..],
            &["Chromium", "User Data"][..],
            &["TheBrowserCompany", "Arc", "User Data"][..],
        ] {
            let mut p = local.clone();
            for s in rel {
                p.push(s);
            }
            if p.exists() {
                out.push(p);
            }
        }
    }
    if let Some(roam) = dirs::config_dir() {
        for rel in [
            &["Opera Software", "Opera Stable"][..],
            &["Opera Software", "Opera GX Stable"][..],
        ] {
            let mut p = roam.clone();
            for s in rel {
                p.push(s);
            }
            if p.exists() {
                out.push(p);
            }
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn decrypt_chromium_cookie_val(plain: &str, enc: &[u8], master_key: Option<&[u8]>) -> Option<String> {
    use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit, Nonce};
    if !plain.trim().is_empty() {
        return Some(plain.trim().to_string());
    }
    if enc.len() < 3 + 12 + 16 {
        return None;
    }
    let key = master_key?;
    if key.len() != 32 {
        return None;
    }
    if !enc.starts_with(b"v10") && !enc.starts_with(b"v11") {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = Nonce::from_slice(&enc[3..15]);
    let mut pt = cipher.decrypt(nonce, &enc[15..]).ok()?;
    // Chromium 130+ prepends a 32-byte SHA-256 domain hash before ASCII cookie values.
    if pt.len() > 32
        && pt[..32].iter().any(|&b| b < 0x20 || b >= 0x7f)
        && pt[32..].iter().all(|&b| (0x20..0x7f).contains(&b))
    {
        pt = pt.split_off(32);
    }
    String::from_utf8(pt).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

#[cfg(target_os = "windows")]
fn copy_file_shared(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    use std::io::{Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    let mut f_in = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x7) // FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
        .open(src)?;
    let mut buf = Vec::new();
    f_in.read_to_end(&mut buf)?;
    let mut f_out = std::fs::File::create(dst)?;
    f_out.write_all(&buf)?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn read_chromium_cookies_for_host(host_like: &str) -> Vec<(String, String, String)> {
    use base64::Engine as _;
    let mut results = Vec::new();
    let pid = std::process::id();
    for (r_idx, root) in chromium_user_data_roots().into_iter().enumerate() {
        let local_state_path = root.join("Local State");
        let local_state_txt = std::fs::read_to_string(&local_state_path).ok().or_else(|| {
            let tmp_ls = std::env::temp_dir().join(format!("volna-ls-{pid}-{r_idx}.json"));
            let _ = copy_file_shared(&local_state_path, &tmp_ls).ok()?;
            let s = std::fs::read_to_string(&tmp_ls).ok();
            let _ = std::fs::remove_file(&tmp_ls);
            s
        });
        let master_key = local_state_txt
            .and_then(|txt| serde_json::from_str::<serde_json::Value>(&txt).ok())
            .and_then(|v| v.get("os_crypt")?.get("encrypted_key")?.as_str().map(|s| s.to_string()))
            .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64).ok())
            .and_then(|raw| raw.strip_prefix(b"DPAPI").map(|s| s.to_vec()))
            .and_then(|enc| dpapi_unprotect(&enc));

        let mut profile_dirs = vec![root.clone(), root.join("Default")];
        if let Ok(entries) = std::fs::read_dir(&root) {
            for ent in entries.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if name.starts_with("Profile ") && ent.path().is_dir() {
                    profile_dirs.push(ent.path());
                }
            }
        }
        let mut cookie_dbs = Vec::new();
        for base in profile_dirs {
            for sub in [&["Network", "Cookies"][..], &["Cookies"][..]] {
                let mut cp = base.clone();
                for s in sub {
                    cp.push(s);
                }
                if cp.exists() {
                    cookie_dbs.push(cp);
                }
            }
        }
        for (c_idx, db_path) in cookie_dbs.into_iter().enumerate() {
            let tmp = std::env::temp_dir().join(format!("volna-chr-{pid}-{r_idx}-{c_idx}.sqlite"));
            let wal_src = db_path.with_file_name("Cookies-wal");
            let shm_src = db_path.with_file_name("Cookies-shm");
            let wal_tmp = tmp.with_file_name(format!("volna-chr-{pid}-{r_idx}-{c_idx}.sqlite-wal"));
            let shm_tmp = tmp.with_file_name(format!("volna-chr-{pid}-{r_idx}-{c_idx}.sqlite-shm"));
            if copy_file_shared(&db_path, &tmp).is_err() {
                continue;
            }
            if wal_src.exists() {
                let _ = copy_file_shared(&wal_src, &wal_tmp);
            }
            if shm_src.exists() {
                let _ = copy_file_shared(&shm_src, &shm_tmp);
            }
            if let Ok(conn) = rusqlite::Connection::open(&tmp) {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT host_key, name, value, encrypted_value FROM cookies WHERE host_key LIKE ?1 ORDER BY last_access_utc DESC",
                ) {
                    if let Ok(rows) = stmt.query_map([host_like], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, Vec<u8>>(3)?,
                        ))
                    }) {
                        for row in rows.flatten() {
                            let (h, n, val, enc) = row;
                            if let Some(dec) = decrypt_chromium_cookie_val(&val, &enc, master_key.as_deref()) {
                                results.push((h, n, dec));
                            }
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&wal_tmp);
            let _ = std::fs::remove_file(&shm_tmp);
        }
    }
    results
}

fn read_all_browsers_soundcloud_token() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        for (_, name, val) in read_chromium_cookies_for_host("%soundcloud.com") {
            if name == "oauth_token" && !val.is_empty() {
                return Some(val);
            }
        }
    }
    let mut candidates: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    for profiles_dir in gecko_profile_dirs() {
        let Ok(entries) = std::fs::read_dir(&profiles_dir) else { continue; };
        for entry in entries.flatten() {
            let p = entry.path().join("cookies.sqlite");
            if let Ok(meta) = std::fs::metadata(&p) {
                let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                candidates.push((mtime, p));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));

    let pid = std::process::id();
    for (idx, (_, db_path)) in candidates.into_iter().enumerate() {
        let tmp_db = std::env::temp_dir().join(format!("volna-ff-sc-{pid}-{idx}.sqlite"));
        let tmp_wal = std::env::temp_dir().join(format!("volna-ff-sc-{pid}-{idx}.sqlite-wal"));
        let tmp_shm = std::env::temp_dir().join(format!("volna-ff-sc-{pid}-{idx}.sqlite-shm"));
        if std::fs::copy(&db_path, &tmp_db).is_err() {
            continue;
        }
        let wal_src = db_path.with_file_name("cookies.sqlite-wal");
        if wal_src.exists() {
            let _ = std::fs::copy(&wal_src, &tmp_wal);
        }
        let shm_src = db_path.with_file_name("cookies.sqlite-shm");
        if shm_src.exists() {
            let _ = std::fs::copy(&shm_src, &tmp_shm);
        }

        let found = rusqlite::Connection::open(&tmp_db)
            .ok()
            .and_then(|conn| {
                conn.query_row(
                    "SELECT value FROM moz_cookies WHERE host LIKE '%soundcloud.com' AND name = 'oauth_token' AND value != '' ORDER BY lastAccessed DESC LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .ok()
            });

        let _ = std::fs::remove_file(&tmp_db);
        let _ = std::fs::remove_file(&tmp_wal);
        let _ = std::fs::remove_file(&tmp_shm);

        if let Some(tok) = found {
            let trimmed = tok.trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

#[tauri::command]
async fn import_soundcloud_from_browser(app: AppHandle) -> Result<String, String> {
    let tok = tokio::task::spawn_blocking(read_all_browsers_soundcloud_token)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            "Не удалось найти доступную сессию SoundCloud в браузерах (Chrome 127+/Edge шифруют куки через App-Bound v20; используйте расширение Volna для браузера или вход через встроенное окно).".to_string()
        })?;
    complete_soundcloud_token(&app, tok, String::new(), String::new()).await
}

fn read_firefox_soundcloud_token() -> Option<String> {
    read_all_browsers_soundcloud_token()
}

fn read_all_browsers_spotify_cookies() -> Option<(String, String, String)> {
    #[cfg(target_os = "windows")]
    {
        let mut sp_dc = String::new();
        let mut sp_key = String::new();
        let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut cookie_parts: Vec<String> = Vec::new();
        for (host, name, value) in read_chromium_cookies_for_host("%spotify.com") {
            let host_l = host.to_ascii_lowercase();
            if name == "sp_dc" && value.len() > 20 && sp_dc.is_empty() {
                sp_dc = value.clone();
            } else if name == "sp_key" && !value.is_empty() && sp_key.is_empty() {
                sp_key = value.clone();
            }
            if (host_l == "spotify.com" || host_l == ".spotify.com" || host_l == "open.spotify.com")
                && !name.starts_with("__Host-")
                && seen_names.insert(name.clone())
            {
                cookie_parts.push(format!("{name}={value}"));
            }
        }
        if !sp_dc.is_empty() {
            return Some((sp_dc, sp_key, cookie_parts.join("; ")));
        }
    }
    let mut candidates: Vec<(std::time::SystemTime, std::path::PathBuf)> = Vec::new();
    for profiles_dir in gecko_profile_dirs() {
        let Ok(entries) = std::fs::read_dir(&profiles_dir) else { continue; };
        for entry in entries.flatten() {
            let p = entry.path().join("cookies.sqlite");
            if let Ok(meta) = std::fs::metadata(&p) {
                let mtime = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                candidates.push((mtime, p));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));

    let pid = std::process::id();
    for (idx, (_, db_path)) in candidates.into_iter().enumerate() {
        let tmp_db = std::env::temp_dir().join(format!("volna-ff-sp-{pid}-{idx}.sqlite"));
        let tmp_wal = std::env::temp_dir().join(format!("volna-ff-sp-{pid}-{idx}.sqlite-wal"));
        let tmp_shm = std::env::temp_dir().join(format!("volna-ff-sp-{pid}-{idx}.sqlite-shm"));
        if std::fs::copy(&db_path, &tmp_db).is_err() {
            continue;
        }
        let wal_src = db_path.with_file_name("cookies.sqlite-wal");
        if wal_src.exists() {
            let _ = std::fs::copy(&wal_src, &tmp_wal);
        }
        let shm_src = db_path.with_file_name("cookies.sqlite-shm");
        if shm_src.exists() {
            let _ = std::fs::copy(&shm_src, &tmp_shm);
        }

        let mut sp_dc = String::new();
        let mut sp_key = String::new();
        let mut seen_names: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut cookie_parts: Vec<String> = Vec::new();

        if let Ok(conn) = rusqlite::Connection::open(&tmp_db) {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT host, name, value FROM moz_cookies WHERE host LIKE '%spotify.com' AND value != '' ORDER BY lastAccessed DESC",
            ) {
                if let Ok(rows) = stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        let (host, name, value) = row;
                        let host_l = host.to_ascii_lowercase();
                        if name == "sp_dc" && value.len() > 20 && sp_dc.is_empty() {
                            sp_dc = value.clone();
                        } else if name == "sp_key" && !value.is_empty() && sp_key.is_empty() {
                            sp_key = value.clone();
                        }
                        if (host_l == "spotify.com" || host_l == ".spotify.com" || host_l == "open.spotify.com")
                            && !name.starts_with("__Host-")
                            && seen_names.insert(name.clone())
                        {
                            cookie_parts.push(format!("{name}={value}"));
                        }
                    }
                }
            }
        }

        let _ = std::fs::remove_file(&tmp_db);
        let _ = std::fs::remove_file(&tmp_wal);
        let _ = std::fs::remove_file(&tmp_shm);

        if !sp_dc.is_empty() {
            return Some((sp_dc, sp_key, cookie_parts.join("; ")));
        }
    }
    None
}

async fn complete_spotify_sp_dc(
    app: &AppHandle,
    sp_dc: String,
    sp_key: String,
    cookie_header: String,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    {
        let mut s = state.settings.lock().unwrap();
        s.spotify_sp_dc = sp_dc;
        s.spotify_sp_key = sp_key;
        s.spotify_web_cookies = cookie_header;
        let _ = state.db.save_settings(&s);
    }
    let tok = refresh_web_token_via_cookie(&state).await?;
    let res = finish_web_spotify_login(app, &tok, None).await;
    if res == "ok" {
        Ok(res)
    } else {
        Err(res)
    }
}

#[tauri::command]
async fn import_spotify_from_browser(app: AppHandle) -> Result<String, String> {
    let (sp_dc, sp_key, cookie_header) = tokio::task::spawn_blocking(read_all_browsers_spotify_cookies)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            "Не удалось найти доступную сессию Spotify в браузерах (Chrome 127+/Edge шифруют куки через App-Bound v20; используйте расширение Volna для браузера или вход через встроенное окно).".to_string()
        })?;
    complete_spotify_sp_dc(&app, sp_dc, sp_key, cookie_header).await
}

fn read_firefox_spotify_cookies() -> Option<(String, String, String)> {
    read_all_browsers_spotify_cookies()
}

#[tauri::command]
async fn open_soundcloud_auth(
    app: AppHandle,
    state: State<'_, AppState>,
    use_popup: Option<bool>,
) -> Result<(), String> {
    if use_popup != Some(true) {
        open_in_system_browser("https://soundcloud.com/signin?volna_auth=1")?;
        let app_c = app.clone();
        tauri::async_runtime::spawn(async move {
            for _ in 0..45 {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                if app_c.state::<AppState>().sc_user_id.lock().unwrap().is_some() {
                    break;
                }
                if let Ok(Some(tok)) = tokio::task::spawn_blocking(read_firefox_soundcloud_token).await {
                    if complete_soundcloud_token(&app_c, tok, String::new(), String::new()).await.is_ok() {
                        break;
                    }
                }
            }
        });
        return Ok(());
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, state, use_popup);
        return Err("На Android вставьте OAuth-токен SoundCloud в настройках".into());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
    if let Some(existing) = app.get_webview_window("soundcloud-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let auth_url: tauri::Url = "https://soundcloud.com/signin"
        .parse()
        .map_err(|e| format!("{e}"))?;

    let proxy_str = {
        let s = state.settings.lock().unwrap();
        effective_proxy(&s.soundcloud_proxy, "", &s, &state.dpi_proxy)
    };
    let handled = Arc::new(AtomicBool::new(false));
    let app_handle = app.clone();

    let init_script = r#"
        (function() {
            var origFetch = window.fetch;
            if (origFetch) {
                window.fetch = function(input, init) {
                    try {
                        var u = typeof input === 'string' ? input : (input && input.url) || '';
                        var m = u.match(/client_id=([a-zA-Z0-9]{16,64})/);
                        if (m && m[1]) window.__volnaScCid = m[1];
                    } catch (_) {}
                    return origFetch.apply(this, arguments);
                };
            }
            function checkCookie() {
                var m = document.cookie.match(/(?:^|;\s*)oauth_token=([^;]+)/);
                if (m && m[1]) {
                    var tok = decodeURIComponent(m[1]);
                    var cid = window.__volnaScCid || '';
                    location.replace('https://volna.local/sc-callback?token=' + encodeURIComponent(tok) + '&client_id=' + encodeURIComponent(cid) + '&cookies=' + encodeURIComponent(document.cookie || ''));
                }
            }
            setInterval(checkCookie, 300);
        })();
    "#;

    let mut builder = WebviewWindowBuilder::new(&app, "soundcloud-auth", WebviewUrl::External(auth_url))
        .title("Вход в SoundCloud")
        .inner_size(500.0, 700.0)
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .on_new_window(|_url, _features| tauri::webview::NewWindowResponse::Allow)
        .center();
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.data_directory(sc_webview_data_dir());
    }
    let mut builder = builder.initialization_script(init_script);

    if let Ok(proxy_url) = proxy_str.trim().parse::<tauri::Url>() {
        if !proxy_str.trim().is_empty() {
            builder = builder.proxy_url(proxy_url);
        }
    }

    let handled_nav = handled.clone();
    builder
        .on_navigation(move |url| {
            if url.host_str() == Some("volna.local") {
                let mut found_token: Option<String> = None;
                let mut found_cid: String = String::new();
                let mut found_cookies: String = String::new();
                for (k, v) in url.query_pairs() {
                    if k == "token" && !v.is_empty() {
                        found_token = Some(v.into_owned());
                    } else if k == "client_id" && !v.is_empty() {
                        found_cid = v.into_owned();
                    } else if k == "cookies" && !v.is_empty() {
                        found_cookies = v.into_owned();
                    }
                }

                if let Some(token) = found_token {
                    if !handled_nav.swap(true, Ordering::SeqCst) {
                        let app_c = app_handle.clone();
                        tauri::async_runtime::spawn(async move {
                            let state = app_c.state::<AppState>();
                            let sc_c = state.sc_client.lock().unwrap().clone();
                            let existing_cid = state.settings.lock().unwrap().soundcloud_client_id.clone();
                            let cid = if !found_cid.is_empty() {
                                found_cid
                            } else if !existing_cid.is_empty() {
                                existing_cid
                            } else {
                                soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                            };

                            match soundcloud::verify_token(&sc_c, &cid, &token).await {
                                Ok(account) => {
                                    {
                                        let mut s = state.settings.lock().unwrap();
                                        s.soundcloud_oauth_token = token.clone();
                                        if !cid.is_empty() {
                                            s.soundcloud_client_id = cid.clone();
                                        }
                                        if !found_cookies.is_empty() {
                                            s.soundcloud_cookies = found_cookies.clone();
                                        }
                                        let _ = state.db.save_settings(&s);
                                    }
                                    *state.sc_user_id.lock().unwrap() = Some(account.id);
                                    let _ = app_c.emit(
                                        "soundcloud-auth-success",
                                        serde_json::json!({
                                            "token": token,
                                            "client_id": cid,
                                            "account": account
                                        }),
                                    );
                                }
                                Err(e) => {
                                    let _ = app_c.emit("soundcloud-auth-error", e.to_string());
                                }
                            }
                            if let Some(w) = app_c.get_webview_window("soundcloud-auth") {
                                let _ = w.destroy();
                            }
                        });
                    }
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let app_poll = app.clone();
    let handled_poll = handled.clone();
    tauri::async_runtime::spawn(async move {
        for _ in 0..500 {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            if handled_poll.load(Ordering::SeqCst) {
                break;
            }
            let Some(w) = app_poll.get_webview_window("soundcloud-auth") else {
                break;
            };
            if let Ok(list) = w.cookies() {
                let mut found_tok: Option<String> = None;
                let mut cookie_parts: Vec<String> = Vec::new();
                for c in list {
                    let domain = c.domain().unwrap_or("").to_ascii_lowercase();
                    if !domain.is_empty() && !domain.ends_with("soundcloud.com") {
                        continue;
                    }
                    if c.name() == "oauth_token" && !c.value().trim().is_empty() {
                        found_tok = Some(c.value().trim().to_string());
                    }
                    cookie_parts.push(format!("{}={}", c.name(), c.value()));
                }
                if let Some(tok) = found_tok {
                    if !handled_poll.swap(true, Ordering::SeqCst) {
                        let _ = complete_soundcloud_token(&app_poll, tok, String::new(), cookie_parts.join("; ")).await;
                        if let Some(win) = app_poll.get_webview_window("soundcloud-auth") {
                            let _ = win.destroy();
                        }
                        break;
                    }
                }
            }
        }
    });

    Ok(())
    }
}

#[tauri::command]
async fn verify_soundcloud_token(state: State<'_, AppState>) -> Result<SoundCloudAccountInfo, String> {
    let settings = state.settings.lock().unwrap().clone();
    let sc_c = state.sc_client.lock().unwrap().clone();
    let info = soundcloud::verify_token(
        &sc_c,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
    )
    .await
    .map_err(|e| e.to_string())?;
    *state.sc_user_id.lock().unwrap() = Some(info.id);
    Ok(info)
}

#[tauri::command]
async fn logout_soundcloud(state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut s = state.settings.lock().unwrap();
        s.soundcloud_oauth_token.clear();
        state.db.save_settings(&s).map_err(|e| e.to_string())?;
    }
    *state.sc_user_id.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
async fn get_soundcloud_liked_tracks(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    if settings.soundcloud_oauth_token.is_empty() {
        return Err("Не выполнен вход в SoundCloud".into());
    }
    let sc_c = state.sc_client.lock().unwrap().clone();
    if settings.soundcloud_client_id.is_empty() {
        if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
            settings.soundcloud_client_id = cid.clone();
            let mut s = state.settings.lock().unwrap();
            s.soundcloud_client_id = cid;
            let _ = state.db.save_settings(&s);
        }
    }
    let cached_uid = *state.sc_user_id.lock().unwrap();
    let user_id = match cached_uid {
        Some(id) => id,
        None => {
            let info = soundcloud::verify_token(
                &sc_c,
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
            )
            .await
            .map_err(|e| e.to_string())?;
            *state.sc_user_id.lock().unwrap() = Some(info.id);
            info.id
        }
    };
    let mut remote = soundcloud::get_liked_tracks(
        &sc_c,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
        user_id,
    )
    .await
    .unwrap_or_default();

    let local_sc = state.db.get_local_liked_tracks(Some("soundcloud"));
    let unliked_sc = state.db.get_local_unliked_keys(Some("soundcloud"));
    let mut seen: std::collections::HashSet<String> = remote.iter().map(|t| t.id.clone()).collect();
    let mut merged = Vec::with_capacity(local_sc.len() + remote.len());
    for lt in local_sc {
        if !unliked_sc.contains(&format!("soundcloud:{}", lt.id)) && seen.insert(lt.id.clone()) {
            merged.push(lt);
        }
    }
    for t in remote.drain(..) {
        if !unliked_sc.contains(&format!("soundcloud:{}", t.id)) {
            merged.push(t);
        }
    }
    Ok(merged)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

#[tauri::command]
async fn open_spotify_auth(
    app: AppHandle,
    state: State<'_, AppState>,
    use_popup: Option<bool>,
) -> Result<(), String> {
    start_spotify_auth(&app, &state, false, use_popup == Some(false)).await
}

/// Opens the Spotify login window (or system browser when `use_browser` is true) and starts the local
/// token listener on 127.0.0.1:18888. In silent mode the window is only used to refresh
/// the web-player token (login cookies live in the dedicated profile) and closes as soon
/// as a fresh token arrives — so no Spotify page stays loaded in the background.
async fn start_spotify_auth(
    app: &AppHandle,
    state: &AppState,
    silent: bool,
    use_browser: bool,
) -> Result<(), String> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, state, silent, use_browser);
        return Err("На Android вставьте cookie sp_dc Spotify в настройках".into());
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
    if !use_browser {
        if let Some(existing) = app.get_webview_window("spotify-auth") {
            if !silent {
                let _ = existing.show();
                let _ = existing.set_focus();
            }
            return Ok(());
        }
    }

    let s_snap = state.settings.lock().unwrap().clone();
    let proxy_str = spotify_effective_proxy(&s_snap, &state.dpi_proxy);

    // Dedicated WebView2 profile for the Spotify login window. A webview launched with
    // different browser args (--proxy-server, injected by proxy_url) MUST have its own
    // data directory, otherwise WebView2 refuses to create the environment and the
    // auth window never opens.
    let auth_data_dir = auth_webview_data_dir();

    if !s_snap.spotify_client_id.trim().is_empty() {
        use base64::Engine;
        use sha2::{Digest, Sha256};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let client_id = s_snap.spotify_client_id.trim().to_string();
        let redirect_uri = "http://127.0.0.1:18888/callback";
        let seed = format!(
            "volna-pkce-{}-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(1),
            std::process::id()
        );
        let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(seed.as_bytes()));
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let oauth_state = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(Sha256::digest(format!("state:{seed}").as_bytes()));
        let scope = "user-read-private user-read-email user-library-read user-library-modify playlist-read-private";

        let listener = tokio::net::TcpListener::bind("127.0.0.1:18888")
            .await
            .map_err(|e| format!("Порт 18888 занят (закройте другое окно входа Spotify и повторите): {e}"))?;

        let auth_url_str = format!(
            "https://accounts.spotify.com/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}&code_challenge_method=S256&code_challenge={}&state={}",
            url_encode(&client_id),
            url_encode(redirect_uri),
            url_encode(scope),
            url_encode(&challenge),
            url_encode(&oauth_state)
        );
        if use_browser {
            open_in_system_browser(&auth_url_str)?;
        } else {
            let auth_url: tauri::Url = auth_url_str.parse().map_err(|e| format!("{e}"))?;

            let geo_app = app.clone();
            let mut builder = WebviewWindowBuilder::new(app, "spotify-auth", WebviewUrl::External(auth_url))
                .title("Вход в Spotify (OAuth)")
                .inner_size(500.0, 720.0)
                .on_new_window(|_url, _features| tauri::webview::NewWindowResponse::Allow)
                .center();
            #[cfg(not(target_os = "macos"))]
            {
                builder = builder.data_directory(auth_data_dir.clone());
            }
            let mut builder = builder.on_navigation(move |url| {
                    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
                    let path = url.path().to_ascii_lowercase();
                    // Spotify geo-blocks the authorize/login pages in some regions (e.g. RU).
                    if host.ends_with("spotify.com")
                        && (path.contains("why-not-available") || path.contains("unavailable"))
                    {
                        let _ = geo_app.emit(
                            "spotify-auth-error",
                            "Spotify недоступен из вашей сети. Включите VPN на весь ПК или укажите зарубежный прокси в поле «Spotify прокси» и попробуйте снова.",
                        );
                    }
                    true
                });

            if silent {
                builder = builder.visible(false);
            }
            if !proxy_str.trim().is_empty() {
                if let Ok(proxy_url) = proxy_str.trim().parse::<tauri::Url>() {
                    builder = builder.proxy_url(proxy_url);
                }
            }
            builder.build().map_err(|e| e.to_string())?;
        }

        let app_c = app.clone();
        tauri::async_runtime::spawn(async move {
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(240);
            let mut outcome: Option<Result<String, String>> = None;

            loop {
                if !use_browser && app_c.get_webview_window("spotify-auth").is_none() {
                    break;
                }
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                if remaining.is_zero() {
                    break;
                }
                let wait = remaining.min(std::time::Duration::from_secs(1));
                let (mut socket, _) = match tokio::time::timeout(wait, listener.accept()).await {
                    Ok(Ok(conn)) => conn,
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                };
                let mut buf = [0u8; 8192];
                let n = match tokio::time::timeout(std::time::Duration::from_secs(5), socket.read(&mut buf)).await {
                    Ok(Ok(n)) => n,
                    _ => 0,
                };
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("").to_string();
                let path = first_line.split_whitespace().nth(1).unwrap_or("/").to_string();
                if !path.starts_with("/callback") {
                    // favicon / other stray requests: ignore and keep waiting for the real callback
                    let _ = socket
                        .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                        .await;
                    continue;
                }

                let mut code: Option<String> = None;
                let mut err: Option<String> = None;
                let mut got_state = String::new();
                if let Ok(u) = tauri::Url::parse(&format!("http://127.0.0.1{path}")) {
                    for (k, v) in u.query_pairs() {
                        match k.as_ref() {
                            "code" => code = Some(v.into_owned()),
                            "error" => err = Some(v.into_owned()),
                            "state" => got_state = v.into_owned(),
                            _ => {}
                        }
                    }
                }

                let page = |title: &str, msg: &str| {
                    format!(
                        "<html><body style='background:#0b0b12;color:#fff;font-family:sans-serif;text-align:center;padding-top:80px'><h2>{title}</h2><p>{msg}</p></body></html>"
                    )
                };
                let html = if let Some(e) = err.as_deref() {
                    outcome = Some(Err(if e == "access_denied" {
                        "Доступ запрещён (access_denied): вход отменён или приложение не одобрено в Spotify Dashboard.".to_string()
                    } else {
                        format!("Spotify вернул ошибку авторизации: {e}")
                    }));
                    page("Вход не выполнен", "Вернитесь в окно Volna.")
                } else if got_state != oauth_state {
                    outcome = Some(Err(
                        "OAuth state не совпал — запрос входа отклонён, попробуйте ещё раз.".to_string(),
                    ));
                    page("Вход отклонён", "Проверка безопасности не пройдена.")
                } else if let Some(c) = code {
                    outcome = Some(Ok(c));
                    page("Вход в Spotify выполнен", "Можно закрыть это окно и вернуться в Volna.")
                } else {
                    outcome = Some(Err("Spotify не вернул код авторизации.".to_string()));
                    page("Вход не выполнен", "Вернитесь в окно Volna.")
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    html.len(),
                    html
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
                break;
            }

            match outcome {
                Some(Ok(code)) => {
                    let st = app_c.state::<AppState>();
                    let sp_c = st.sp_client.lock().unwrap().clone();
                    match spotify::exchange_pkce_code(&sp_c, &client_id, &code, &verifier, redirect_uri).await {
                        Ok(bundle) => match spotify::verify_token(&sp_c, &bundle.access_token).await {
                            Ok(account) => {
                                {
                                    let mut s = st.settings.lock().unwrap();
                                    s.spotify_access_token = bundle.access_token.clone();
                                    if let Some(rt) = bundle.refresh_token {
                                        s.spotify_refresh_token = rt;
                                    }
                                    s.spotify_token_expires_at =
                                        chrono::Utc::now().timestamp() + bundle.expires_in as i64;
                                    let _ = st.db.save_settings(&s);
                                }
                                let _ = app_c.emit(
                                    "spotify-auth-success",
                                    serde_json::json!({ "token": bundle.access_token, "account": account }),
                                );
                            }
                            Err(e) => {
                                let _ = app_c.emit("spotify-auth-error", format!("Токен получен, но проверка не прошла: {e}"));
                            }
                        },
                        Err(e) => {
                            let _ = app_c.emit(
                                "spotify-auth-error",
                                format!("{e}. Проверьте, что в настройках приложения Spotify добавлен Redirect URI {redirect_uri}"),
                            );
                        }
                    }
                }
                Some(Err(e)) => {
                    let _ = app_c.emit("spotify-auth-error", e);
                }
                None => {
                    let _ = app_c.emit("spotify-auth-error", "Время ожидания входа в Spotify истекло");
                }
            }
            if let Some(w) = app_c.get_webview_window("spotify-auth") {
                let _ = w.destroy();
            }
        });

        return Ok(());
    }

    let auth_url: tauri::Url = "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F"
        .parse()
        .map_err(|e| format!("{e}"))?;

    // Local endpoint for the injected script: /diag (log lines) and /token (captured token).
    // Localhost is a "trustworthy origin" in Chromium, so the https Spotify page may POST here.
    // Spawned BEFORE the webview is built so the very first page load can already report.
    const SPOTIFY_TOKEN_PORT: u16 = 18888;
    let sp_handled = Arc::new(AtomicBool::new(false));
    if let Ok(listener) = tokio::net::TcpListener::bind(format!("127.0.0.1:{SPOTIFY_TOKEN_PORT}")).await {
        let app_l = app.clone();
        let handled_l = sp_handled.clone();
        tauri::async_runtime::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(240);
            loop {
                if (!use_browser && app_l.get_webview_window("spotify-auth").is_none())
                    || handled_l.load(Ordering::SeqCst)
                    || tokio::time::Instant::now() >= deadline
                {
                    break;
                }
                let (mut socket, _) = match tokio::time::timeout(
                    std::time::Duration::from_secs(1),
                    listener.accept(),
                )
                .await
                {
                    Ok(Ok(conn)) => conn,
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                };
                let mut buf = vec![0u8; 32 * 1024];
                let n = match tokio::time::timeout(std::time::Duration::from_secs(5), socket.read(&mut buf)).await {
                    Ok(Ok(n)) => n,
                    _ => 0,
                };
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let (head, mut body) = match req.split_once("\r\n\r\n") {
                    Some((h, b)) => (h.to_string(), b.to_string()),
                    None => (req.clone(), String::new()),
                };
                let first = head.lines().next().unwrap_or("").to_string();
                let mut parts = first.split_whitespace();
                let method = parts.next().unwrap_or("").to_string();
                let path = parts.next().unwrap_or("/").to_string();
                if let Some(cl) = head.lines().find_map(|l| {
                    l.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                }) {
                    let capped_cl = cl.min(65536);
                    while body.len() < capped_cl {
                        let mut more = [0u8; 8192];
                        match tokio::time::timeout(std::time::Duration::from_secs(2), socket.read(&mut more)).await {
                            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
                            Ok(Ok(k)) => body.push_str(&String::from_utf8_lossy(&more[..k])),
                        }
                    }
                }

                let (status, resp_body) = if method == "OPTIONS" {
                    ("204 No Content", String::new())
                } else if path.starts_with("/diag") {
                    eprintln!("[spotify-auth-diag] {}", body.chars().take(2000).collect::<String>());
                    ("200 OK", "ok".to_string())
                } else if let Some(rest) = path.strip_prefix("/token?") {
                    let mut tok = String::new();
                    let mut bundle: Option<String> = None;
                    for pair in rest.split('&') {
                        if let Some((k, v)) = pair.split_once('=') {
                            match k {
                                "token" => tok = percent_decode(v),
                                "bundle" => {
                                    let b = percent_decode(v);
                                    if b.starts_with("https://open.spotifycdn.com/") {
                                        bundle = Some(b);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    if tok.len() > 40 {
                        if !handled_l.swap(true, Ordering::SeqCst) {
                            ("200 OK", finish_web_spotify_login(&app_l, &tok, bundle).await)
                        } else {
                            ("200 OK", "ok".to_string())
                        }
                    } else {
                        ("400 Bad Request", "bad token".to_string())
                    }
                } else {
                    ("404 Not Found", "not found".to_string())
                };
                let resp = format!(
                    "HTTP/1.1 {status}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                    resp_body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
                let _ = socket.shutdown().await;
            }
        });
    } else {
        eprintln!("[spotify-auth] port {SPOTIFY_TOKEN_PORT} busy — falling back to volna.local navigation");
    }

    let init_script = r#"
        (function() {
            var sent = new Set();
            var tested = new Set();
            var verifiedTok = null;
            var readySent = false;

            function diag(msg) {
                try {
                    fetch('http://127.0.0.1:18888/diag', { method: 'POST', mode: 'no-cors', body: JSON.stringify(msg).slice(0, 1800) }).catch(function() {});
                } catch (_) {}
            }
            function reportReady() {
                if (readySent) return;
                var h = location.hostname;
                if (h !== 'open.spotify.com' && h !== 'accounts.spotify.com') return;
                readySent = true;
                diag('page ' + location.href.slice(0, 220) + ' | sessionEl=' + !!document.getElementById('session'));
            }
            function bundleUrl() {
                try {
                    var e = performance.getEntriesByType('resource');
                    for (var i = 0; i < e.length; i++) {
                        var n = e[i].name || '';
                        if (n.indexOf('open.spotifycdn.com/cdn/build/web-player/') !== -1 && n.indexOf('.js') !== -1) {
                            return n.split('?')[0];
                        }
                    }
                } catch (_) {}
                return '';
            }
            function sendToken(tok, source) {
                if (!tok || tok.length <= 40 || sent.has(tok)) return;
                sent.add(tok);
                var bu = bundleUrl();
                diag('SEND token from ' + source + ' len=' + tok.length + ' host=' + location.hostname + ' bundle=' + (bu ? 'yes' : 'no'));
                try {
                    fetch('http://127.0.0.1:18888/token?token=' + encodeURIComponent(tok) + (bu ? '&bundle=' + encodeURIComponent(bu) : ''), { method: 'POST', mode: 'no-cors' }).catch(function() {});
                } catch (_) {}
                try {
                    if (location.hostname === 'open.spotify.com') {
                        var f = document.createElement('iframe');
                        f.style.display = 'none';
                        f.src = 'https://volna.local/sp-callback?token=' + encodeURIComponent(tok);
                        document.documentElement.appendChild(f);
                    }
                } catch (_) {}
            }
            function tryVerify(tok, source) {
                if (!tok || tok.length <= 40 || tested.has(tok)) return;
                tested.add(tok);
                diag('candidate from ' + source + ' len=' + tok.length);
                // Verification is done by the app itself (POST /token): the page's own
                // api.spotify.com calls are rate-limited (429), so we do not probe from JS.
                sendToken(tok, source);
            }
            function grabSession() {
                try {
                    var el = document.getElementById('session');
                    if (el && el.textContent) {
                        var j = JSON.parse(el.textContent);
                        if (j && j.accessToken && j.isAnonymous === false) tryVerify(j.accessToken, 'session-el');
                    }
                } catch (_) {}
            }
            var origFetch = window.fetch;
            if (origFetch) {
                window.fetch = function(input, init) {
                    try {
                        var auth = '';
                        var h = init && init.headers;
                        if (h) {
                            if (typeof h.get === 'function') auth = h.get('Authorization') || h.get('authorization') || '';
                            else if (Array.isArray(h)) {
                                for (var i = 0; i < h.length; i++) {
                                    if (h[i] && String(h[i][0]).toLowerCase() === 'authorization') auth = String(h[i][1] || '');
                                }
                            } else auth = h.Authorization || h.authorization || '';
                        }
                        if (!auth && input && input.headers && typeof input.headers.get === 'function') {
                            auth = input.headers.get('Authorization') || input.headers.get('authorization') || '';
                        }
                        var u0 = typeof input === 'string' ? input : (input && input.url) || '';
                        if (auth && auth.indexOf('Bearer ') === 0) tryVerify(auth.slice(7).trim(), 'fetch-hdr ' + u0.slice(0, 110));
                    } catch (_) {}
                    var p = origFetch.apply(this, arguments);
                    try {
                        var u = typeof input === 'string' ? input : (input && input.url) || '';
                        if (u.indexOf('/api/token') !== -1 || u.indexOf('get_access_token') !== -1) {
                            diag('TOKENREQ ' + u.slice(0, 300));
                            p.then(function(resp) {
                                try {
                                    resp.clone().text().then(function(txt) {
                                        diag('TOKENRESP status=' + resp.status + ' body=' + String(txt).slice(0, 220));
                                    }).catch(function() {});
                                } catch (_) {}
                                try {
                                    resp.clone().json().then(function(d) {
                                        if (d && d.accessToken) {
                                            diag('token-endpoint isAnonymous=' + d.isAnonymous + ' len=' + String(d.accessToken).length);
                                            if (d.isAnonymous === false) tryVerify(d.accessToken, 'token-endpoint');
                                        }
                                    }).catch(function() {});
                                } catch (_) {}
                            }).catch(function() {});
                        }
                    } catch (_) {}
                    return p;
                };
            }
            var origHdr = XMLHttpRequest.prototype.setRequestHeader;
            if (origHdr) {
                XMLHttpRequest.prototype.setRequestHeader = function(k, v) {
                    try {
                        if (String(k).toLowerCase() === 'authorization' && String(v).indexOf('Bearer ') === 0) {
                            tryVerify(String(v).slice(7).trim(), 'xhr-hdr');
                        }
                    } catch (_) {}
                    return origHdr.apply(this, arguments);
                };
            }
            setInterval(function() {
                if (!readySent) reportReady();
                grabSession();
            }, 500);
            window.addEventListener('load', reportReady);
        })();
    "#;

    if use_browser {
        open_in_system_browser(
            "https://accounts.spotify.com/en/login?continue=https%3A%2F%2Fopen.spotify.com%2F%3Fvolna_auth%3D1",
        )?;
        let app_c = app.clone();
        let handled_b = sp_handled.clone();
        tauri::async_runtime::spawn(async move {
            let mut last_tried_sp_dc = String::new();
            for _ in 0..45 {
                tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                if handled_b.load(Ordering::SeqCst)
                    || !app_c.state::<AppState>().settings.lock().unwrap().spotify_access_token.is_empty()
                {
                    break;
                }
                if let Ok(Some((sp_dc, sp_key, cookie_header))) =
                    tokio::task::spawn_blocking(read_firefox_spotify_cookies).await
                {
                    if sp_dc != last_tried_sp_dc {
                        last_tried_sp_dc = sp_dc.clone();
                        if complete_spotify_sp_dc(&app_c, sp_dc, sp_key, cookie_header).await.is_ok() {
                            handled_b.store(true, Ordering::SeqCst);
                            break;
                        }
                    }
                }
            }
        });
        return Ok(());
    }

    let mut builder = WebviewWindowBuilder::new(app, "spotify-auth", WebviewUrl::External(auth_url))
        .title("Вход в Spotify")
        .inner_size(500.0, 720.0)
        .on_new_window(|_url, _features| tauri::webview::NewWindowResponse::Allow)
        .center();
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.data_directory(auth_data_dir);
    }
    let mut builder = builder.initialization_script(init_script);

    if silent {
        builder = builder.visible(false);
    }

    if !proxy_str.trim().is_empty() {
        if let Ok(proxy_url) = proxy_str.trim().parse::<tauri::Url>() {
            builder = builder.proxy_url(proxy_url);
        }
    }

    let app_nav = app.clone();
    let handled_nav = sp_handled.clone();
    builder
        .on_navigation(move |url| {
            let host_l = url.host_str().unwrap_or("").to_ascii_lowercase();
            let path_l = url.path().to_ascii_lowercase();
            if host_l.ends_with("spotify.com")
                && (path_l.contains("why-not-available") || path_l.contains("unavailable"))
            {
                let _ = app_nav.emit(
                    "spotify-auth-error",
                    "Spotify недоступен из вашей сети. Включите VPN на весь ПК или укажите зарубежный прокси в поле «Spotify прокси» и попробуйте снова.",
                );
                return true;
            }
            if url.host_str() == Some("volna.local") {
                let mut found_token: Option<String> = None;
                for (k, v) in url.query_pairs() {
                    if k == "token" && !v.is_empty() {
                        found_token = Some(v.into_owned());
                        break;
                    }
                }
                if let Some(token) = found_token {
                    if !handled_nav.swap(true, Ordering::SeqCst) {
                        let app_c = app_nav.clone();
                        tauri::async_runtime::spawn(async move {
                            let r = finish_web_spotify_login(&app_c, &token, None).await;
                            eprintln!("[spotify-auth] volna.local token: {r}");
                        });
                    }
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| e.to_string())?;

    let app_poll = app.clone();
    let handled_poll = sp_handled.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_tried_sp_dc = String::new();
        for _ in 0..300 {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            if handled_poll.load(Ordering::SeqCst) {
                break;
            }
            let Some(w) = app_poll.get_webview_window("spotify-auth") else {
                break;
            };
            if let Ok(list) = w.cookies() {
                let mut sp_dc = String::new();
                let mut sp_key = String::new();
                let mut cookie_parts: Vec<String> = Vec::new();
                for c in list {
                    let domain = c.domain().unwrap_or("").to_ascii_lowercase();
                    if !domain.is_empty() && !domain.ends_with("spotify.com") {
                        continue;
                    }
                    match c.name() {
                        "sp_dc" if c.value().len() > 20 => sp_dc = c.value().to_string(),
                        "sp_key" if !c.value().is_empty() => sp_key = c.value().to_string(),
                        _ => {}
                    }
                    let name = c.name();
                    if (domain == "spotify.com" || domain == ".spotify.com" || domain == "open.spotify.com")
                        && !name.starts_with("__Host-")
                    {
                        cookie_parts.push(format!("{name}={}", c.value()));
                    }
                }
                if !sp_dc.is_empty() && sp_dc != last_tried_sp_dc {
                    last_tried_sp_dc = sp_dc.clone();
                    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
                    if handled_poll.load(Ordering::SeqCst) {
                        break;
                    }
                    if complete_spotify_sp_dc(&app_poll, sp_dc, sp_key, cookie_parts.join("; ")).await.is_ok() {
                        handled_poll.store(true, Ordering::SeqCst);
                        break;
                    }
                }
            }
        }
    });

    Ok(())
    }
}

/// Verifies a web-player token captured from the Spotify login window, persists it and
/// notifies the UI. Returns "ok" on success or an error description (logged).
async fn finish_web_spotify_login(app: &AppHandle, token: &str, bundle_url: Option<String>) -> String {
    let state = app.state::<AppState>();
    let sp_c = state.sp_client.lock().unwrap().clone();
    // api.spotify.com is reachable without the proxy; a shared VPN exit IP is often
    // rate-limited (HTTP 429), so try the direct client as a fallback.
    let direct_c = spotify::build_spotify_client("", "").unwrap_or_else(|_| sp_c.clone());
    let mut account: Option<SpotifyAccountInfo> = None;
    let mut last_err = String::new();
    for attempt in 0..4u64 {
        let client = if attempt % 2 == 0 { direct_c.clone() } else { sp_c.clone() };
        match spotify::verify_token(&client, token).await {
            Ok(a) => {
                account = Some(a);
                break;
            }
            Err(e) => {
                last_err = e.to_string();
                if !last_err.contains("HTTP 429") {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1500 * (attempt + 1))).await;
            }
        }
    }
    match account {
        Some(account) => {
            // Grab the web session cookies while the login window is still alive:
            // sp_dc authenticates open.spotify.com/api/token, so with the TOTP
            // secret we can renew the token later without any window and without
            // VPN/proxy (the endpoint is reachable directly from geo-blocked regions).
            let mut sp_dc = String::new();
            let mut sp_key = String::new();
            let mut cookie_header: Vec<String> = Vec::new();
            if let Some(w) = app.get_webview_window("spotify-auth") {
                match w.cookies() {
                    Ok(list) => {
                        for c in list {
                            let domain = c.domain().unwrap_or("").to_ascii_lowercase();
                            if !domain.is_empty() && !domain.ends_with("spotify.com") {
                                continue;
                            }
                            match c.name() {
                                "sp_dc" if c.value().len() > 20 => sp_dc = c.value().to_string(),
                                "sp_key" if !c.value().is_empty() => sp_key = c.value().to_string(),
                                _ => {}
                            }
                            // Only cookies the web player itself sends to open.spotify.com
                            // (accounts.spotify.com cookies are host-only and must not leak here)
                            let name = c.name();
                            if (domain == "spotify.com"
                                || domain == ".spotify.com"
                                || domain == "open.spotify.com")
                                && !name.starts_with("__Host-")
                            {
                                cookie_header.push(format!("{}={}", name, c.value()));
                            }
                        }
                    }
                    Err(e) => eprintln!("[spotify-auth] cookies: {e}"),
                }
            }
            let cookie_header = cookie_header.join("; ");
            eprintln!(
                "[spotify-auth] cookie header: {} cookie(s), {} bytes",
                cookie_header.matches('=').count(),
                cookie_header.len()
            );
            eprintln!(
                "[spotify-auth] cookies captured: sp_dc={} sp_key={} bundle={}",
                if sp_dc.is_empty() { "no" } else { "yes" },
                if sp_key.is_empty() { "no" } else { "yes" },
                if bundle_url.is_some() { "yes" } else { "no" }
            );
            {
                let mut s = state.settings.lock().unwrap();
                s.spotify_access_token = token.to_string();
                s.spotify_token_expires_at = spotify::jwt_expiry(token)
                    .unwrap_or_else(|| chrono::Utc::now().timestamp() + 3300);
                if !sp_dc.is_empty() {
                    s.spotify_sp_dc = sp_dc.clone();
                }
                if !sp_key.is_empty() {
                    s.spotify_sp_key = sp_key.clone();
                }
                if !cookie_header.is_empty() {
                    s.spotify_web_cookies = cookie_header.clone();
                }
                if let Some(b) = bundle_url.as_deref() {
                    if b.starts_with("http") {
                        s.spotify_bundle_url = b.to_string();
                    }
                }
                let _ = state.db.save_settings(&s);
            }
            // The window is no longer needed: the token and cookies are stored.
            if let Some(w) = app.get_webview_window("spotify-auth") {
                let _ = w.destroy();
            }
            let _ = app.emit(
                "spotify-auth-success",
                serde_json::json!({ "token": token, "account": account }),
            );
            // Push the web-credential fields to the UI: the settings modal later
            // saves the whole settings object from the frontend, and these fields
            // must survive that round-trip.
            {
                let s = state.settings.lock().unwrap();
                let _ = app.emit(
                    "spotify-settings-updated",
                    serde_json::json!({
                        "spotify_sp_dc": s.spotify_sp_dc,
                        "spotify_sp_key": s.spotify_sp_key,
                        "spotify_web_cookies": s.spotify_web_cookies,
                        "spotify_totp_secrets": s.spotify_totp_secrets,
                        "spotify_bundle_url": s.spotify_bundle_url,
                        "spotify_token_expires_at": s.spotify_token_expires_at,
                    }),
                );
            }
            // Warm the TOTP secret cache in the background (CDN bundle download) so
            // the next token expiry can be renewed without any window or VPN.
            let need_warm = {
                let s = state.settings.lock().unwrap();
                !sp_dc.is_empty() && (s.spotify_totp_secrets.is_empty() || bundle_url.is_some())
            };
            if need_warm {
                let app_c = app.clone();
                tauri::async_runtime::spawn(async move {
                    prepare_web_token_cache(&app_c).await;
                });
            }
            "ok".to_string()
        }
        None => {
            eprintln!("[spotify-auth] token rejected: {last_err}");
            format!("invalid: {last_err}")
        }
    }
}

/// Minimal percent-decoder for query-string values captured from the injected JS.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Renews the web-player token using the saved sp_dc cookie + a TOTP code —
/// no webview window and no proxy/VPN required. Works after a single login for
/// as long as the sp_dc cookie stays valid.
async fn refresh_web_token_via_cookie(state: &AppState) -> Result<String, String> {
    let s = state.settings.lock().unwrap().clone();
    if s.spotify_sp_dc.trim().is_empty() {
        return Err("no sp_dc cookie saved".to_string());
    }
    let direct = spotify::build_spotify_client("", "").map_err(|e| e.to_string())?;
    let proxied = state.sp_client.lock().unwrap().clone();
    let now = chrono::Utc::now().timestamp() as u64;

    let mut secrets = web_token::parse_secrets_cache(&s.spotify_totp_secrets);
    let mut last_err = String::from("no TOTP secrets");
    for attempt in 0..2 {
        if secrets.is_empty() {
            match reload_web_token_secrets(state, &proxied, &direct).await {
                Ok(items) if !items.is_empty() => secrets = items,
                Ok(_) => return Err("no TOTP secrets found in bundle".to_string()),
                Err(e) => return Err(e),
            }
        }
        let cookie_header = if s.spotify_web_cookies.contains("sp_dc=") {
            s.spotify_web_cookies.clone()
        } else {
            let mut h = format!("sp_dc={}", s.spotify_sp_dc.trim());
            if !s.spotify_sp_key.trim().is_empty() {
                h.push_str(&format!("; sp_key={}", s.spotify_sp_key.trim()));
            }
            h
        };
        for client in [&direct, &proxied] {
            match web_token::fetch_token(client, &cookie_header, &secrets, now).await {
                Ok((tok, expires_at)) => {
                    let mut st = state.settings.lock().unwrap();
                    st.spotify_access_token = tok.clone();
                    st.spotify_token_expires_at = expires_at;
                    let _ = state.db.save_settings(&st);
                    eprintln!("[spotify-web-token] renewed via sp_dc+TOTP, expires_at={expires_at}");
                    return Ok(tok);
                }
                Err(e) => last_err = e,
            }
        }
        if attempt == 0 {
            // Secrets may be stale after a web player redeploy: reload once.
            match reload_web_token_secrets(state, &proxied, &direct).await {
                Ok(items) if !items.is_empty() && items != secrets => secrets = items,
                _ => break,
            }
        }
    }
    Err(last_err)
}

/// Downloads the web player bundle (cached CDN URL first, fresh discovery via
/// the proxy as fallback), parses its TOTP secrets and caches them in settings.
async fn reload_web_token_secrets(
    state: &AppState,
    proxied: &reqwest::Client,
    direct: &reqwest::Client,
) -> Result<Vec<(u32, Vec<u8>)>, String> {
    let mut bundle_url = state.settings.lock().unwrap().spotify_bundle_url.clone();
    if !bundle_url.starts_with("http") {
        bundle_url.clear();
    }
    let mut last_err = String::new();
    for attempt in 0..2 {
        if bundle_url.is_empty() {
            bundle_url = web_token::discover_bundle_url(proxied).await?;
        }
        let text = match web_token::download_bundle(direct, &bundle_url).await {
            Ok(t) => Some(t),
            Err(e1) => match web_token::download_bundle(proxied, &bundle_url).await {
                Ok(t) => Some(t),
                Err(e2) => {
                    last_err = format!("{e1}; {e2}");
                    None
                }
            },
        };
        if let Some(text) = text {
            let items = web_token::parse_bundle_secrets(&text);
            if !items.is_empty() {
                let mut s = state.settings.lock().unwrap();
                s.spotify_totp_secrets = web_token::format_secrets_cache(&items);
                s.spotify_bundle_url = bundle_url.clone();
                let _ = state.db.save_settings(&s);
                eprintln!(
                    "[spotify-web-token] parsed {} TOTP secret(s), newest v{}",
                    items.len(),
                    items[0].0
                );
                return Ok(items);
            }
            last_err = "no TOTP secrets in bundle".to_string();
        }
        if attempt == 0 {
            // The cached URL may point to an old deploy — rediscover through the proxy.
            match web_token::discover_bundle_url(proxied).await {
                Ok(u) if u != bundle_url => bundle_url = u,
                _ => break,
            }
        }
    }
    Err(if last_err.is_empty() { "bundle secrets unavailable".to_string() } else { last_err })
}

/// Background warm-up after login: downloads the web player bundle and caches
/// the TOTP secrets so the next expiry needs no window / no VPN.
async fn prepare_web_token_cache(app: &AppHandle) {
    let state = app.state::<AppState>();
    let proxied = state.sp_client.lock().unwrap().clone();
    let direct = match spotify::build_spotify_client("", "") {
        Ok(c) => c,
        Err(_) => return,
    };
    match reload_web_token_secrets(state.inner(), &proxied, &direct).await {
        Ok(items) => eprintln!("[spotify-web-token] cache warm: {} secret(s)", items.len()),
        Err(e) => eprintln!("[spotify-web-token] cache warm-up failed: {e}"),
    }
}

#[tauri::command]
async fn verify_spotify_token(state: State<'_, AppState>) -> Result<SpotifyAccountInfo, String> {
    let settings = state.settings.lock().unwrap().clone();
    let direct = spotify_direct_client();
    let tok = ensure_spotify_token(&state, &direct).await;
    if tok.is_empty() {
        return Err(
            "Spotify: нет токена. Войдите в аккаунт Spotify, укажите Client ID + Secret или sp_dc в настройках."
                .into(),
        );
    }
    match spotify::verify_token(&direct, &tok).await {
        Ok(acc) => Ok(acc),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("HTTP 401") || msg.contains("HTTP 403") {
                // Could be an expired user token: refresh once and retry.
                let tok2 = ensure_spotify_token_ex(&state, &direct, true).await;
                if !tok2.is_empty() && tok2 != tok {
                    if let Ok(acc) = spotify::verify_token(&direct, &tok2).await {
                        return Ok(acc);
                    }
                }
                if !spotify_user_auth_present(&settings)
                    && !settings.spotify_client_id.trim().is_empty()
                {
                    return Err(
                        "Client ID/Secret работают для поиска, но не дают доступа к аккаунту (лайки). Для входа нажмите «Войти в Spotify» или укажите refresh/access token."
                            .into(),
                    );
                }
                return Err(format!(
                    "Spotify: токен недействителен или истёк — войдите заново ({msg})"
                ));
            }
            Err(msg)
        }
    }
}

#[tauri::command]
async fn logout_spotify(state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut s = state.settings.lock().unwrap();
        s.spotify_access_token.clear();
        s.spotify_refresh_token.clear();
        s.spotify_sp_dc.clear();
        s.spotify_sp_key.clear();
        s.spotify_web_cookies.clear();
        s.spotify_token_expires_at = 0;
        state.db.save_settings(&s).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
async fn get_spotify_liked_tracks(app: AppHandle, state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    let settings = state.settings.lock().unwrap().clone();
    let mut remote = if spotify_user_auth_present(&settings) {
        match spotify_with_auth(&state, |c, tok| async move {
            spotify::get_liked_tracks(&c, &tok).await
        })
        .await
        {
            Ok(v) => v,
            Err(e) => {
                let _ = app.emit("spotify-error", format!("Не удалось загрузить лайки Spotify: {e}"));
                vec![]
            }
        }
    } else {
        vec![]
    };
    let local_sp = state.db.get_local_liked_tracks(Some("spotify"));
    let mut seen: std::collections::HashSet<String> = remote.iter().map(|t| t.id.clone()).collect();
    let mut merged = Vec::with_capacity(local_sp.len() + remote.len());
    for lt in local_sp {
        if lt.source == TrackSource::Spotify && seen.insert(lt.id.clone()) {
            merged.push(lt);
        }
    }
    merged.extend(remote.drain(..));
    Ok(merged)
}
#[tauri::command]
async fn get_spotify_playlists(state: State<'_, AppState>) -> Result<Vec<Playlist>, String> {
    spotify_with_auth(&state, |c, tok| async move {
        spotify::get_user_playlists(&c, &tok).await
    })
    .await
}

#[tauri::command]
async fn get_spotify_playlist_tracks(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<Vec<Track>, String> {
    spotify_with_auth(&state, |c, tok| {
        let id = playlist_id.clone();
        async move { spotify::get_playlist_tracks(&c, &tok, &id).await }
    })
    .await
}

#[tauri::command]
async fn spotify_playlist_add_track(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    spotify_with_auth(&state, |c, tok| {
        let p = playlist_id.clone();
        let t = track_id.clone();
        async move { spotify::add_track_to_playlist(&c, &tok, &p, &t).await }
    })
    .await
}

#[tauri::command]
async fn spotify_playlist_remove_track(
    state: State<'_, AppState>,
    playlist_id: String,
    track_id: String,
) -> Result<(), String> {
    spotify_with_auth(&state, |c, tok| {
        let p = playlist_id.clone();
        let t = track_id.clone();
        async move { spotify::remove_track_from_playlist(&c, &tok, &p, &t).await }
    })
    .await
}


/// Resolves audio bytes for a Spotify track through free sources.
///
/// Order:
///  1. Яндекс Музыка — full quality, but only with a saved Yandex token;
///  2. SoundCloud — strict fuzzy match (artist + title + duration);
///  3. Яндекс Музыка anonymous search — works without a token, but Yandex
///     only hands out a 30-second preview for anonymous requests;
///  4. Spotify's own preview URL, if the track carries one.
/// A wrong song is never played: the matcher rejects candidates whose artist
/// or duration doesn't fit.
async fn resolve_soundcloud_fallback_audio(
    state: &AppState,
    settings: &AppSettings,
    track: &Track,
) -> Result<(Vec<u8>, String, Option<u32>), String> {
    let artist_first = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let artist_all = track
        .artists
        .iter()
        .map(|a| a.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let artist_all = if artist_all.trim().is_empty() {
        artist_first.clone()
    } else {
        artist_all
    };
    let clean_t = clean_genius_query(&track.title);
    let q = if clean_t.contains(" - ") || clean_t.contains(" — ") || artist_first.is_empty() {
        clean_t
    } else {
        format!("{artist_first} {clean_t}").trim().to_string()
    };
    if q.is_empty() {
        return Err("Пустое название трека SoundCloud".into());
    }

    let match_dur = if track.duration_ms <= 35_000 { 0 } else { track.duration_ms };

    // 1) Yandex Music (full track when logged in)
    if !settings.yandex_token.is_empty() {
        if let Ok(found) = yandex::search(&state.ym_client, &settings.yandex_token, &q).await {
            for idx in matching::rank_matches(&found, &track.title, &artist_all, match_dur)
                .into_iter()
                .take(3)
            {
                let Some(best) = found.get(idx) else { continue; };
                if let Ok((url, bitrate, codec, flagged_preview)) = yandex::get_stream_url_ex(
                    &state.ym_client,
                    &settings.yandex_token,
                    &best.id,
                    &settings.audio_quality,
                )
                .await
                {
                    if let Ok(resp) = state.ym_client.get(&url).send().await {
                        if resp.status().is_success() {
                            if let Ok(b) = resp.bytes().await {
                                let bytes_vec = b.to_vec();
                                if !is_truncated_preview(&bytes_vec, &codec, match_dur, flagged_preview) {
                                    return Ok((bytes_vec, codec, Some(bitrate)));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2) Audius API fallback (free 320 kbps MP3)
    let (sc_c, sc_alt) = sc_clients(state);
    for aud_client in [&sc_c, &sc_alt] {
        if let Ok(found) = audius::search_tracks(aud_client, &q).await {
            for idx in matching::rank_matches(&found, &track.title, &artist_all, match_dur)
                .into_iter()
                .take(3)
            {
                let Some(best) = found.get(idx) else { continue; };
                if let Ok((aud_b, aud_codec)) = audius::fetch_audio_bytes(aud_client, &best.id).await {
                    if audio::probe_playable(&aud_b, Some(&aud_codec))
                        && !is_truncated_preview(&aud_b, &aud_codec, match_dur, false)
                    {
                        return Ok((aud_b, aud_codec, Some(320)));
                    }
                }
            }
        }
    }

    // 3) YouTube InnerTube Audio (DPI + Direct fallback)
    let yt_queries = [q.clone(), format!("{q} audio")];
    for yt_q in &yt_queries {
        for yt_client in [&sc_c, &sc_alt] {
            if let Ok(found) = youtube::search_tracks(yt_client, yt_q).await {
                for idx in matching::rank_matches(&found, &track.title, &artist_all, match_dur)
                    .into_iter()
                    .take(4)
                {
                    let Some(best) = found.get(idx) else { continue; };
                    if let Ok((yt_b, yt_codec)) = youtube::fetch_audio_bytes(yt_client, &best.id).await {
                        if audio::probe_playable(&yt_b, Some(&yt_codec))
                            && !is_truncated_preview(&yt_b, &yt_codec, match_dur, false)
                        {
                            return Ok((yt_b, yt_codec, Some(160)));
                        }
                    }
                }
            }
        }
    }

    Err("Трек недоступен в SoundCloud и не найден в резервных источниках".into())
}

async fn resolve_spotify_audio_bytes(
    state: &AppState,
    settings: &AppSettings,
    track: &mut Track,
    my_seq: Option<u64>,
    alt_index: usize,
) -> Result<Vec<u8>, String> {
    let check_cancelled = || -> Result<(), String> {
        if let Some(seq) = my_seq {
            if state.play_seq.load(Ordering::SeqCst) != seq {
                return Err("CANCELLED".into());
            }
        }
        Ok(())
    };
    check_cancelled()?;
    let artist_first = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let artist_all = track
        .artists
        .iter()
        .map(|a| a.name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let artist_all = if artist_all.trim().is_empty() {
        artist_first.clone()
    } else {
        artist_all
    };
    let q = format!("{artist_first} {}", track.title).trim().to_string();
    let clean_title = matching::normalize_text(&track.title);
    let q_clean = format!("{artist_first} {clean_title}").trim().to_string();
    let q_pair = if track.artists.len() > 1 {
        let second = track.artists[1].name.trim();
        let base_t = if clean_title.is_empty() { track.title.as_str() } else { clean_title.as_str() };
        format!("{artist_first} {second} {base_t}").trim().to_string()
    } else {
        String::new()
    };
    if q.is_empty() {
        return Err("Не удалось определить название трека Spotify".into());
    }

    // 1) Yandex Music with a token: full track / chosen quality (skip if only 30s preview returned).
    let mut ym_preview_fallback: Option<(Vec<u8>, u32, String)> = None;
    if alt_index == 0 && !settings.yandex_token.is_empty() {
        let mut ym_queries = vec![q.as_str()];
        if !q_clean.is_empty() && q_clean != q {
            ym_queries.push(q_clean.as_str());
        }
        if !q_pair.is_empty() && q_pair != q && q_pair != q_clean {
            ym_queries.push(q_pair.as_str());
        }
        'ym_loop: for yq in ym_queries {
            if let Ok(found) = yandex::search(&state.ym_client, &settings.yandex_token, yq).await {
                let ranked = matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms);
                if ranked.is_empty() {
                    continue;
                }
                for idx in ranked.into_iter().take(3) {
                    let Some(best) = found.get(idx) else { continue; };
                    if let Ok((url, bitrate, codec, flagged_preview)) = yandex::get_stream_url_ex(
                        &state.ym_client,
                        &settings.yandex_token,
                        &best.id,
                        &settings.audio_quality,
                    )
                    .await
                    {
                        if let Ok(resp) = state.ym_client.get(&url).send().await {
                            if resp.status().is_success() {
                                if let Ok(b) = resp.bytes().await {
                                    let bytes_vec = b.to_vec();
                                    if is_truncated_preview(&bytes_vec, &codec, track.duration_ms, flagged_preview) {
                                        if ym_preview_fallback.is_none() {
                                            ym_preview_fallback = Some((bytes_vec, bitrate, codec));
                                        }
                                    } else {
                                        track.bitrate = Some(bitrate);
                                        track.codec = Some(codec);
                                        if track.background_video_url.is_none() {
                                            track.background_video_url = best.background_video_url.clone();
                                        }
                                        return Ok(bytes_vec);
                                    }
                                }
                            }
                        }
                    }
                }
                break 'ym_loop;
            }
        }
    }

    // 2) SoundCloud with strict matching (dual-client DPI/Direct fallback).
    check_cancelled()?;
    let mut sc_preview_fallback: Option<(Vec<u8>, String, Option<String>)> = None;
    if alt_index == 0 || alt_index >= 3 {
        let (sc_c, sc_alt) = sc_clients(state);
        let mut cid = settings.soundcloud_client_id.clone();
        if cid.is_empty() {
            if let Ok(discovered) = soundcloud::discover_client_id(&sc_c).await {
                cid = discovered;
            } else if let Ok(discovered) = soundcloud::discover_client_id(&sc_alt).await {
                cid = discovered;
            }
        }
        if !cid.is_empty() {
            let mut sc_queries = vec![q.clone()];
            if !q_clean.is_empty() && q_clean != q {
                sc_queries.push(q_clean.clone());
            }
            if !q_pair.is_empty() && !sc_queries.contains(&q_pair) {
                sc_queries.push(q_pair.clone());
            }
            if track.title.contains(" - ") && track.artists.len() > 1 {
                if let Some(last_artist) = track.artists.last().map(|a| a.name.trim()).filter(|s| !s.is_empty()) {
                    let q_remixer = if !clean_title.is_empty() {
                        format!("{last_artist} {clean_title}")
                    } else {
                        format!("{last_artist} {}", track.title)
                    };
                    if !sc_queries.contains(&q_remixer) {
                        sc_queries.push(q_remixer);
                    }
                }
            }
            let mut cid_refreshed = false;
            'sc_loop: for sq in &sc_queries {
                let mut found_res = match soundcloud::search_tracks(&sc_c, &cid, &settings.soundcloud_oauth_token, sq).await {
                    Ok(v) => Ok(v),
                    Err(_) => soundcloud::search_tracks(&sc_alt, &cid, &settings.soundcloud_oauth_token, sq).await,
                };
                if found_res.is_err() && !cid_refreshed {
                    cid_refreshed = true;
                    if let Ok(new_cid) = soundcloud::discover_client_id(&sc_c).await.or_else(|_| Err(())) {
                        cid = new_cid;
                        found_res = soundcloud::search_tracks(&sc_c, &cid, &settings.soundcloud_oauth_token, sq).await;
                    } else if let Ok(new_cid) = soundcloud::discover_client_id(&sc_alt).await {
                        cid = new_cid;
                        found_res = soundcloud::search_tracks(&sc_alt, &cid, &settings.soundcloud_oauth_token, sq).await;
                    }
                }
                if let Ok(mut found) = found_res {
                    for t in found.iter_mut() {
                        t.available = true;
                    }
                    let ranked = matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms);
                    if ranked.is_empty() {
                        continue;
                    }
                    for idx in ranked.into_iter().take(3) {
                        let Some(best) = found.get(idx) else { continue; };
                        if let Ok((sc_b, sc_codec)) = soundcloud::fetch_track_audio_bytes_with_fallback(
                            &sc_c,
                            Some(&sc_alt),
                            &cid,
                            &settings.soundcloud_oauth_token,
                            &best.id,
                            best.stream_url.as_deref(),
                        )
                        .await
                        {
                            if is_truncated_preview(&sc_b, &sc_codec, track.duration_ms, false) {
                                if sc_preview_fallback.is_none() {
                                    sc_preview_fallback = Some((sc_b, sc_codec, best.background_video_url.clone()));
                                }
                            } else {
                                track.bitrate = Some(128);
                                track.codec = Some(sc_codec);
                                if track.background_video_url.is_none() {
                                    track.background_video_url = best.background_video_url.clone();
                                }
                                return Ok(sc_b);
                            }
                        }
                    }
                    break 'sc_loop;
                }
            }
        }
    }

    // 3) Audius API fallback (free 320 kbps MP3 without subscription)
    check_cancelled()?;
    if alt_index == 0 || alt_index >= 3 {
        let (sc_c, sc_alt) = sc_clients(state);
        let mut aud_queries = vec![q.as_str()];
        if !q_clean.is_empty() && q_clean != q {
            aud_queries.push(q_clean.as_str());
        }
        for aq in aud_queries {
            check_cancelled()?;
            for aud_client in [&sc_c, &sc_alt] {
                if let Ok(found) = audius::search_tracks(aud_client, aq).await {
                    for idx in matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms)
                        .into_iter()
                        .take(2)
                    {
                        let Some(best) = found.get(idx) else { continue; };
                        if let Ok((aud_b, aud_codec)) = audius::fetch_audio_bytes(aud_client, &best.id).await {
                            track.bitrate = Some(320);
                            track.codec = Some(aud_codec);
                            return Ok(aud_b);
                        }
                    }
                    break;
                }
            }
        }
    }

    // 4) YouTube Audio fallback (Topic / official audio first to avoid gameplay/MV audio).
    check_cancelled()?;
    {
        let (sc_c, sc_alt) = sc_clients(state);
        let skip_yt = if alt_index >= 1 { alt_index - 1 } else { 0 };
        let q_yt = if !clean_title.is_empty() {
            format!("{artist_first} {clean_title}").trim().to_string()
        } else {
            q.clone()
        };
        let q_topic = format!("{q_yt} Topic").trim().to_string();
        let q_official = format!("{q_yt} official audio").trim().to_string();
        let q_third = if !q_pair.is_empty() { q_pair.clone() } else { q_yt.clone() };
        let mut yt_queries: Vec<String> = vec![q_topic, q_official];
        if !yt_queries.contains(&q_third) {
            yt_queries.push(q_third);
        }
        let mut yt_seen_skip = 0usize;
        for yq in &yt_queries {
            check_cancelled()?;
            for yt_client in [&sc_c, &sc_alt] {
                if let Ok(found) = youtube::search_tracks(yt_client, yq).await {
                    for idx in matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms)
                        .into_iter()
                        .take(3)
                    {
                        if yt_seen_skip < skip_yt {
                            yt_seen_skip += 1;
                            continue;
                        }
                        let Some(best) = found.get(idx) else { continue; };
                        if let Ok((yt_b, yt_codec)) = youtube::fetch_audio_bytes(yt_client, &best.id).await {
                            track.bitrate = Some(160);
                            track.codec = Some(yt_codec);
                            return Ok(yt_b);
                        }
                    }
                    break;
                }
            }
        }
    }

    let (_, cloud_client) = sc_clients(state);
    if let Some((cloud_b, cloud_codec)) = resolve_via_volna_cloud(&cloud_client, &artist_all, &track.title, track.duration_ms).await {
        track.bitrate = Some(128);
        track.codec = Some(cloud_codec);
        return Ok(cloud_b);
    }

    if sc_preview_fallback.is_some() || ym_preview_fallback.is_some() {
        return Err("Полная версия трека не найдена (доступно только 30с-превью)".into());
    }

    Err("Не удалось найти аудиопоток для этого трека Spotify: нет подходящего совпадения в Яндекс Музыке, SoundCloud и YouTube.".into())
}

async fn resolve_via_volna_cloud(
    client: &reqwest::Client,
    artist: &str,
    title: &str,
    duration_ms: u64,
) -> Option<(Vec<u8>, String)> {
    let q = format!("{artist} {title}").trim().to_string();
    if q.is_empty() {
        return None;
    }
    for base in ["https://eu.volnamusic.online", "https://ru.volnamusic.online"] {
        let Ok(resp) = client
            .get(format!("{base}/music/resolve"))
            .header("X-Volna-App", "desktop")
            .query(&[("q", q.as_str()), ("sources", "soundcloud,audius")])
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        if !val["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let typ = val["type"].as_str().unwrap_or("mp3");
        if typ == "hls" {
            continue;
        }
        let Some(raw_url) = val["url"].as_str() else {
            continue;
        };
        let stream_url = if raw_url.starts_with("http") {
            raw_url.to_string()
        } else {
            format!("{base}{raw_url}")
        };
        let Ok(aud_resp) = client
            .get(&stream_url)
            .header("X-Volna-App", "desktop")
            .timeout(std::time::Duration::from_secs(20))
            .send()
            .await
        else {
            continue;
        };
        if !aud_resp.status().is_success() {
            continue;
        }
        let ct = aud_resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_lowercase();
        let Ok(bytes) = aud_resp.bytes().await else {
            continue;
        };
        let raw_vec = bytes.to_vec();
        let codec = if ct.contains("ogg") || raw_url.contains("ogg") {
            "ogg"
        } else if ct.contains("aac") || ct.contains("mp4") || raw_url.contains("aac") || raw_url.contains("m4a") {
            "aac"
        } else {
            "mp3"
        }
        .to_string();
        if audio::probe_playable(&raw_vec, Some(&codec))
            && !is_truncated_preview(&raw_vec, &codec, duration_ms, false)
        {
            return Some((raw_vec, codec));
        }
    }
    None
}

async fn resolve_via_soundcloud_fallback(
    state: &State<'_, AppState>,
    settings: &AppSettings,
    track: &Track,
) -> Result<(Vec<u8>, String), String> {
    let (sc_c, sc_alt) = sc_clients(state);
    let mut cid = settings.soundcloud_client_id.clone();
    if cid.is_empty() {
        if let Ok(discovered) = soundcloud::discover_client_id(&sc_c).await {
            cid = discovered;
        } else if let Ok(discovered) = soundcloud::discover_client_id(&sc_alt).await {
            cid = discovered;
        }
    }
    let artist_q = track.artists.first().map(|a| a.name.as_str()).unwrap_or("");
    let artist_all = track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let ver_trimmed = track.version.as_deref().unwrap_or("").trim();
    let wanted_title = if !ver_trimmed.is_empty()
        && !track.title.to_lowercase().contains(&ver_trimmed.to_lowercase())
    {
        format!("{} ({})", track.title, ver_trimmed)
    } else {
        track.title.clone()
    };
    let clean_title = matching::normalize_text(&track.title);
    let mut queries: Vec<String> = Vec::new();
    let mut push_q = |q: String| {
        let t = q.trim().to_string();
        if !t.is_empty() && !queries.contains(&t) {
            queries.push(t);
        }
    };
    if !ver_trimmed.is_empty() && !ver_trimmed.to_lowercase().starts_with("feat") {
        push_q(format!("{artist_q} {clean_title} {ver_trimmed}"));
    }
    push_q(format!("{artist_q} {clean_title}"));
    if artist_all != artist_q {
        push_q(format!("{artist_all} {clean_title}"));
    }
    push_q(format!("{artist_q} - {clean_title}"));
    push_q(format!("{artist_q} {}", track.title));

    if !cid.is_empty() {
        let mut cid_refreshed = false;
        for q in queries.iter().take(2) {
            if q.is_empty() {
                continue;
            }
            let mut found_res = match soundcloud::search_tracks(&sc_c, &cid, &settings.soundcloud_oauth_token, q).await {
                Ok(v) => Ok(v),
                Err(_) => soundcloud::search_tracks(&sc_alt, &cid, &settings.soundcloud_oauth_token, q).await,
            };
            if found_res.is_err() && !cid_refreshed {
                cid_refreshed = true;
                if let Ok(new_cid) = soundcloud::discover_client_id(&sc_c).await {
                    cid = new_cid;
                    found_res = soundcloud::search_tracks(&sc_c, &cid, &settings.soundcloud_oauth_token, q).await;
                } else if let Ok(new_cid) = soundcloud::discover_client_id(&sc_alt).await {
                    cid = new_cid;
                    found_res = soundcloud::search_tracks(&sc_alt, &cid, &settings.soundcloud_oauth_token, q).await;
                }
            }
            let mut found = found_res.unwrap_or_default();
            for t in found.iter_mut() {
                t.available = true;
            }
            for idx in matching::rank_matches(&found, &wanted_title, &artist_all, track.duration_ms)
                .into_iter()
                .take(4)
            {
                let best = &found[idx];
                if let Ok(res) = soundcloud::fetch_track_audio_bytes_with_fallback(
                    &sc_c,
                    Some(&sc_alt),
                    &cid,
                    &settings.soundcloud_oauth_token,
                    &best.id,
                    best.stream_url.as_deref(),
                )
                .await
                {
                    if audio::probe_playable(&res.0, Some(&res.1))
                        && !is_truncated_preview(&res.0, &res.1, track.duration_ms, false)
                    {
                        return Ok(res);
                    }
                }
            }
        }
    }

    let audio_q = format!("{artist_q} {clean_title} audio").trim().to_string();
    if !audio_q.is_empty() && !queries.contains(&audio_q) {
        queries.push(audio_q);
    }
    for q in &queries {
        if q.is_empty() {
            continue;
        }
        for yt_client in [&sc_c, &sc_alt] {
            if let Ok(found) = youtube::search_tracks(yt_client, q).await {
                for idx in matching::rank_matches(&found, &wanted_title, &artist_all, track.duration_ms)
                    .into_iter()
                    .take(4)
                {
                    let Some(best) = found.get(idx) else {
                        continue;
                    };
                    if track.duration_ms == 0 && best.duration_ms > 900_000 {
                        continue;
                    }
                    if let Ok((yt_b, yt_codec)) = youtube::fetch_audio_bytes(yt_client, &best.id).await {
                        if audio::probe_playable(&yt_b, Some(&yt_codec))
                            && !is_truncated_preview(&yt_b, &yt_codec, track.duration_ms, false)
                        {
                            return Ok((yt_b, yt_codec));
                        }
                    }
                }
            }
        }
    }

    for q in queries.iter().take(2) {
        if q.is_empty() {
            continue;
        }
        if let Ok(found) = audius::search_tracks(&sc_alt, q).await {
            for idx in matching::rank_matches(&found, &wanted_title, &artist_all, track.duration_ms)
                .into_iter()
                .take(3)
            {
                let Some(best) = found.get(idx) else {
                    continue;
                };
                if let Ok((au_b, au_codec)) = audius::fetch_audio_bytes(&sc_alt, &best.id).await {
                    if audio::probe_playable(&au_b, Some(&au_codec))
                        && !is_truncated_preview(&au_b, &au_codec, track.duration_ms, false)
                    {
                        return Ok((au_b, au_codec));
                    }
                }
            }
        }
    }

    let (_, cloud_client) = sc_clients(state);
    if let Some((cloud_b, cloud_codec)) = resolve_via_volna_cloud(&cloud_client, &artist_all, &track.title, track.duration_ms).await {
        return Ok((cloud_b, cloud_codec));
    }

    Err("Трек не найден в бесплатных источниках".to_string())
}

/// Direct client for Spotify API hosts (no proxy): api-partner.spotify.com,
/// api.spotify.com, accounts.spotify.com/api/token and i.scdn.co are reachable
/// from RU without VPN, so API calls should not depend on a working proxy.
fn spotify_direct_client() -> reqwest::Client {
    static DIRECT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    DIRECT
        .get_or_init(|| spotify::build_spotify_client("", "").unwrap_or_else(|_| reqwest::Client::new()))
        .clone()
}

fn spotify_user_auth_present(s: &AppSettings) -> bool {
    !s.spotify_access_token.trim().is_empty()
        || !s.spotify_refresh_token.trim().is_empty()
        || !s.spotify_sp_dc.trim().is_empty()
}

fn spotify_any_credentials(s: &AppSettings) -> bool {
    spotify_user_auth_present(s)
        || (!s.spotify_client_id.trim().is_empty() && !s.spotify_client_secret.trim().is_empty())
        || !s.spotify_client_id.trim().is_empty()
}

/// Returns a usable Spotify access token, refreshing it when it is expired.
/// Order: user PKCE token -> refresh token -> client credentials (cached in
/// memory, never persisted as a user token) -> web token via sp_dc cookie.
async fn ensure_spotify_token(state: &AppState, sp_client: &reqwest::Client) -> String {
    ensure_spotify_token_ex(state, sp_client, false).await
}

async fn ensure_spotify_token_ex(
    state: &AppState,
    _sp_client: &reqwest::Client,
    force_refresh: bool,
) -> String {
    let now = chrono::Utc::now().timestamp();
    let token_fresh = |exp: i64, cur: i64| exp == 0 || exp > cur + 45;
    {
        let s = state.settings.lock().unwrap();
        if !force_refresh
            && !s.spotify_access_token.trim().is_empty()
            && token_fresh(s.spotify_token_expires_at, now)
        {
            return s.spotify_access_token.trim().to_string();
        }
    }

    let _guard = state.spotify_refresh_lock.lock().await;
    let now = chrono::Utc::now().timestamp();
    let s = state.settings.lock().unwrap().clone();
    if !force_refresh
        && !s.spotify_access_token.trim().is_empty()
        && token_fresh(s.spotify_token_expires_at, now)
    {
        return s.spotify_access_token.trim().to_string();
    }

    // 1) PKCE refresh token (only if the user configured a Client ID)
    if !s.spotify_client_id.trim().is_empty() && !s.spotify_refresh_token.trim().is_empty() {
        let pkce_client = spotify_direct_client();
        match spotify::refresh_pkce_token(
            &pkce_client,
            &s.spotify_client_id,
            &s.spotify_refresh_token,
        )
        .await
        {
            Ok(bundle) => {
                let mut st = state.settings.lock().unwrap();
                st.spotify_access_token = bundle.access_token.clone();
                if let Some(rt) = bundle.refresh_token {
                    st.spotify_refresh_token = rt;
                }
                st.spotify_token_expires_at = now + bundle.expires_in as i64;
                let _ = state.db.save_settings(&st);
                return bundle.access_token;
            }
            Err(e) => eprintln!("[spotify] refresh_token failed: {e}"),
        }
    }

    // 2) Web-player token via the saved sp_dc cookie + TOTP code (reqwest-only, no hidden WebView2).
    if !s.spotify_sp_dc.trim().is_empty() {
        match refresh_web_token_via_cookie(state).await {
            Ok(tok) => return tok,
            Err(e) => eprintln!("[spotify] web-token cookie refresh failed: {e}"),
        }
    }

    // Never spawn a hidden WebView2 in background — return existing token if present,
    // otherwise require explicit user login.
    s.spotify_access_token.trim().to_string()
}

/// Runs a Spotify API call with the current token. API hosts are reachable
/// directly, so the direct client is tried first and the proxied client is only
/// used as a fallback (e.g. a network that blocks api-partner.spotify.com).
/// On HTTP 401 the token is force-refreshed and the call is retried once.
async fn spotify_with_auth<T, F, Fut>(state: &AppState, call: F) -> Result<T, String>
where
    F: Fn(reqwest::Client, String) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<T>>,
{
    let direct = spotify_direct_client();
    let proxied = state.sp_client.lock().unwrap().clone();
    let tok = ensure_spotify_token(state, &direct).await;
    if tok.is_empty() {
        return Err(
            "Spotify: нет токена. Войдите в аккаунт Spotify, укажите Client ID + Secret или sp_dc в настройках."
                .to_string(),
        );
    }
    let first = match call(direct.clone(), tok.clone()).await {
        Ok(v) => return Ok(v),
        Err(e) => e,
    };
    let msg = first.to_string();
    if msg.contains("HTTP 401") {
        let tok2 = ensure_spotify_token_ex(state, &direct, true).await;
        if !tok2.is_empty() && tok2 != tok {
            return call(direct.clone(), tok2).await.map_err(|e| e.to_string());
        }
    }
    // Direct call failed (network error, 429, …): try through the configured proxy.
    match call(proxied.clone(), tok.clone()).await {
        Ok(v) => Ok(v),
        Err(e2) => {
            let msg2 = e2.to_string();
            if msg2.contains("HTTP 401") {
                let tok2 = ensure_spotify_token_ex(state, &direct, true).await;
                if !tok2.is_empty() && tok2 != tok {
                    return call(proxied, tok2).await.map_err(|e3| e3.to_string());
                }
            }
            if msg2.contains("HTTP 429") { Err(msg2) } else { Err(msg) }
        }
    }
}

#[tauri::command]
async fn discover_sc_client_id(state: State<'_, AppState>) -> Result<String, String> {
    let sc_c = state.sc_client.lock().unwrap().clone();
    let cid = soundcloud::discover_client_id(&sc_c)
        .await
        .map_err(|e| e.to_string())?;
    let mut settings = state.settings.lock().unwrap();
    settings.soundcloud_client_id = cid.clone();
    let _ = state.db.save_settings(&settings);
    Ok(cid)
}

async fn ensure_uid(state: &AppState, token: &str) -> Result<i64, String> {
    if let Some(uid) = *state.uid.lock().unwrap() {
        return Ok(uid);
    }
    let info = yandex::verify_token(&state.ym_client, token)
        .await
        .map_err(|e| e.to_string())?;
    *state.uid.lock().unwrap() = Some(info.uid);
    Ok(info.uid)
}

async fn enrich_tracks(state: &State<'_, AppState>, settings: &AppSettings, tracks: &mut [Track]) {
    if settings.fckcensor_enabled {
        for t in tracks.iter_mut() {
            state.fckcensor.apply_to_track(t);
        }
    }
}

fn shortcut_candidates(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let parts: Vec<String> = trimmed
        .split('+')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| match p.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "CommandOrControl".to_string(),
            "cmd" | "super" | "meta" | "win" => "Super".to_string(),
            "alt" | "option" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "volumeup" | "audiovolumeup" => "AudioVolumeUp".to_string(),
            "volumedown" | "audiovolumedown" => "AudioVolumeDown".to_string(),
            "volumemute" | "audiovolumemute" => "AudioVolumeMute".to_string(),
            "mediaplaypause" | "playpause" | "mediaplay" | "mediapause" => "MediaPlayPause".to_string(),
            "mediatracknext" | "medianext" | "nexttrack" => "MediaTrackNext".to_string(),
            "mediatrackprevious" | "mediaprev" | "previoustrack" | "prevtrack" => "MediaTrackPrevious".to_string(),
            "mediastop" | "stop" => "MediaStop".to_string(),
            _ => p.to_string(),
        })
        .collect();
    let primary = parts.join("+");
    let mut out = vec![primary.clone()];
    if parts.len() == 1 {
        match parts[0].as_str() {
            "AudioVolumeUp" => out.push("VolumeUp".to_string()),
            "AudioVolumeDown" => out.push("VolumeDown".to_string()),
            "AudioVolumeMute" => out.push("VolumeMute".to_string()),
            "MediaTrackNext" => out.push("MediaNextTrack".to_string()),
            "MediaTrackPrevious" => out.push("MediaPrevTrack".to_string()),
            _ => {}
        }
    }
    out
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn register_shortcut_with_fallback(
    app: &AppHandle,
    raw: &str,
    payload: String,
) {
    let gs = app.global_shortcut();
    for cand in shortcut_candidates(raw) {
        let p = payload.clone();
        match gs.on_shortcut(cand.as_str(), move |app_h, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app_h.emit("hotkey-action", p.clone());
            }
        }) {
            Ok(_) => return,
            Err(e) => {
                eprintln!("[hotkeys] failed to register '{cand}' (from '{raw}'): {e}");
            }
        }
    }
}

fn apply_global_hotkeys(app: &AppHandle, cfg: &HotkeysConfig) {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (app, cfg);
        return;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if !cfg.enabled {
        return;
    }
    let pairs: [(&str, &str); 9] = [
        ("play_pause", &cfg.play_pause),
        ("next_track", &cfg.next_track),
        ("prev_track", &cfg.prev_track),
        ("like_track", &cfg.like_track),
        ("copy_track", &cfg.copy_track),
        ("toggle_stage", &cfg.toggle_stage),
        ("toggle_zen", &cfg.toggle_zen),
        ("vol_up", &cfg.vol_up),
        ("vol_down", &cfg.vol_down),
    ];
    for (action, shortcut) in pairs {
        if shortcut.trim().is_empty() {
            continue;
        }
        register_shortcut_with_fallback(app, shortcut, action.to_string());
    }
    for binding in &cfg.custom_bindings {
        let trimmed = binding.shortcut.trim();
        let act = binding.action.trim();
        if trimmed.is_empty() || act.is_empty() {
            continue;
        }
        let payload = if let Some(val) = binding.value {
            format!("{act}:{val}")
        } else {
            act.to_string()
        };
        register_shortcut_with_fallback(app, trimmed, payload);
    }
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct ExternalDrainWaveBundle {
    css: String,
    script: String,
    schema: serde_json::Value,
    settings: serde_json::Value,
    path: String,
}

#[tauri::command]
fn load_external_drainwave() -> Result<Option<ExternalDrainWaveBundle>, String> {
    let Some(cfg) = dirs::config_dir() else {
        return Ok(None);
    };
    let dw_dir = cfg.join("PulseSync").join("addons").join("drainwave");
    let css_path = dw_dir.join("style.css");
    let js_path = dw_dir.join("script.js");
    if !css_path.exists() || !js_path.exists() {
        return Ok(None);
    }
    let css = std::fs::read_to_string(&css_path).map_err(|e| e.to_string())?;
    let script = std::fs::read_to_string(&js_path).map_err(|e| e.to_string())?;
    let schema: serde_json::Value = std::fs::read_to_string(dw_dir.join("handleEvents.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({ "sections": [] }));
    let settings: serde_json::Value =
        std::fs::read_to_string(dw_dir.join("pulsesync.settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| serde_json::json!({}));
    Ok(Some(ExternalDrainWaveBundle {
        css,
        script,
        schema,
        settings,
        path: dw_dir.to_string_lossy().to_string(),
    }))
}

#[tauri::command]
fn save_external_drainwave_settings(settings: serde_json::Value) -> Result<(), String> {
    let Some(cfg) = dirs::config_dir() else {
        return Err("Config dir not found".into());
    };
    let dw_dir = cfg.join("PulseSync").join("addons").join("drainwave");
    if !dw_dir.exists() {
        return Err("DrainWave folder not found".into());
    }
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    std::fs::write(dw_dir.join("pulsesync.settings.json"), text).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_windivert_status(state: State<'_, AppState>) -> Result<WinDivertStatus, String> {
    let preset = state.settings.lock().unwrap().windivert_preset.clone();
    Ok(windivert_dpi::status(&preset))
}

#[tauri::command]
async fn install_windivert_dpi(state: State<'_, AppState>) -> Result<WinDivertStatus, String> {
    let preset = state.settings.lock().unwrap().windivert_preset.clone();
    let client = state.ym_client.clone();
    windivert_dpi::download_binaries(&client)
        .await
        .map_err(|e| e.to_string())?;
    Ok(windivert_dpi::status(&preset))
}

#[tauri::command]
async fn start_windivert_dpi(
    state: State<'_, AppState>,
    preset: Option<String>,
) -> Result<WinDivertStatus, String> {
    let chosen = {
        let mut s = state.settings.lock().unwrap();
        if let Some(p) = preset {
            s.windivert_preset = windivert_dpi::normalize_preset(&p).to_string();
        }
        s.dpi_bypass_enabled = true;
        s.dpi_mode = "windivert".to_string();
        state.dpi_proxy.update_config(false, &s.dpi_strategy, s.dpi_use_doh);
        let _ = state.db.save_settings(&s);
        s.windivert_preset.clone()
    };
    if !windivert_dpi::is_installed() {
        let client = state.ym_client.clone();
        windivert_dpi::download_binaries(&client)
            .await
            .map_err(|e| e.to_string())?;
    }
    windivert_dpi::start(&chosen).map_err(|e| e.to_string())?;
    let updated = state.settings.lock().unwrap().clone();
    if let Ok(new_sc) = soundcloud::build_soundcloud_client("") {
        *state.sc_client.lock().unwrap() = new_sc;
    }
    let sp_proxy = spotify_effective_proxy(&updated, &state.dpi_proxy);
    if let Ok(new_sp) = spotify::build_spotify_client(&sp_proxy, "") {
        *state.sp_client.lock().unwrap() = new_sp;
    }
    Ok(windivert_dpi::status(&chosen))
}

#[tauri::command]
async fn stop_windivert_dpi(state: State<'_, AppState>) -> Result<WinDivertStatus, String> {
    windivert_dpi::stop().map_err(|e| e.to_string())?;
    let preset = state.settings.lock().unwrap().windivert_preset.clone();
    Ok(windivert_dpi::status(&preset))
}

#[tauri::command]
async fn test_direct_connection() -> Result<Vec<models::DpiTargetProbe>, String> {
    Ok(dpi_proxy::probe_targets("").await)
}

#[tauri::command]
async fn get_dpi_status(state: State<'_, AppState>) -> Result<DpiStatus, String> {
    Ok(state.dpi_proxy.status())
}

#[tauri::command]
async fn test_dpi_connection(
    state: State<'_, AppState>,
    strategy: Option<String>,
) -> Result<DpiTestReport, String> {
    let prev = state.dpi_proxy.config_snapshot();
    let active_strategy = match strategy.as_deref() {
        Some(s) if !s.trim().is_empty() => {
            let st = dpi_proxy::DpiStrategy::from_str_lossy(s);
            state.dpi_proxy.update_config(true, st.as_str(), prev.use_doh);
            st.as_str().to_string()
        }
        _ => prev.strategy.as_str().to_string(),
    };

    let mut results = dpi_proxy::probe_targets(&state.dpi_proxy.proxy_url()).await;

    // Also probe EU VPS Relay availability
    let relay_t0 = std::time::Instant::now();
    let relay_client = state.ym_client.clone();
    let relay_res = relay_client
        .get("https://eu.volnamusic.online/health")
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await;
    let relay_ms = relay_t0.elapsed().as_millis() as u64;
    let (relay_ok, relay_status, relay_err) = match relay_res {
        Ok(r) => {
            let code = r.status().as_u16();
            if r.status().is_success() {
                (true, Some(code), None)
            } else {
                (false, Some(code), Some(format!("HTTP {code}")))
            }
        }
        Err(e) => (false, None, Some(e.to_string())),
    };
    results.push(models::DpiTargetProbe {
        name: "EU VPS Relay".to_string(),
        host: "eu.volnamusic.online".to_string(),
        ok: relay_ok,
        status_code: relay_status,
        latency_ms: relay_ms,
        error: relay_err,
    });

    // Always restore previous config after probing
    state
        .dpi_proxy
        .update_config(prev.enabled, prev.strategy.as_str(), prev.use_doh);

    Ok(DpiTestReport {
        strategy: active_strategy,
        results,
    })
}

#[tauri::command]
async fn auto_select_dpi_strategy(state: State<'_, AppState>) -> Result<DpiAutoResult, String> {
    let res = dpi_proxy::auto_select_strategy(&state.dpi_proxy).await;
    let updated = {
        let mut s = state.settings.lock().unwrap();
        s.dpi_bypass_enabled = true;
        s.dpi_strategy = res.selected_strategy.clone();
        let _ = state.db.save_settings(&s);
        s.clone()
    };
    let sc_proxy = effective_proxy(&updated.soundcloud_proxy, "", &updated, &state.dpi_proxy);
    if let Ok(new_sc) = soundcloud::build_soundcloud_client(&sc_proxy) {
        *state.sc_client.lock().unwrap() = new_sc;
    }
    let sp_proxy = spotify_effective_proxy(&updated, &state.dpi_proxy);
    if let Ok(new_sp) = spotify::build_spotify_client(&sp_proxy, "") {
        *state.sp_client.lock().unwrap() = new_sp;
    }
    Ok(res)
}

#[tauri::command]
async fn toggle_dpi_bypass(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<DpiToggleResult, String> {
    if !enabled {
        let updated = {
            let mut s = state.settings.lock().unwrap();
            s.dpi_bypass_enabled = false;
            state
                .dpi_proxy
                .update_config(false, &s.dpi_strategy, s.dpi_use_doh);
            let _ = state.db.save_settings(&s);
            s.clone()
        };
        let sc_proxy = effective_proxy(&updated.soundcloud_proxy, "", &updated, &state.dpi_proxy);
        if let Ok(new_sc) = soundcloud::build_soundcloud_client(&sc_proxy) {
            *state.sc_client.lock().unwrap() = new_sc;
        }
        let sp_proxy = spotify_effective_proxy(&updated, &state.dpi_proxy);
        if let Ok(new_sp) = spotify::build_spotify_client(&sp_proxy, "") {
            *state.sp_client.lock().unwrap() = new_sp;
        }
        let strat = dpi_proxy::DpiStrategy::from_str_lossy(&updated.dpi_strategy);
        return Ok(DpiToggleResult {
            enabled: false,
            strategy: strat.as_str().to_string(),
            strategy_label: strat.label().to_string(),
            address: state.dpi_proxy.proxy_url(),
            results: Vec::new(),
        });
    }

    let (cur_strat, cur_doh) = {
        let s = state.settings.lock().unwrap();
        (s.dpi_strategy.clone(), s.dpi_use_doh)
    };
    state.dpi_proxy.update_config(true, &cur_strat, cur_doh);

    let res = dpi_proxy::quick_verify_and_select(&state.dpi_proxy).await;

    let updated = {
        let mut s = state.settings.lock().unwrap();
        s.dpi_bypass_enabled = true;
        s.dpi_strategy = res.selected_strategy.clone();
        let _ = state.db.save_settings(&s);
        s.clone()
    };

    let sc_proxy = effective_proxy(&updated.soundcloud_proxy, "", &updated, &state.dpi_proxy);
    let new_sc = soundcloud::build_soundcloud_client(&sc_proxy).ok();
    if let Some(ref c) = new_sc {
        *state.sc_client.lock().unwrap() = c.clone();
    }
    let sp_proxy = spotify_effective_proxy(&updated, &state.dpi_proxy);
    if let Ok(new_sp) = spotify::build_spotify_client(&sp_proxy, "") {
        *state.sp_client.lock().unwrap() = new_sp;
    }

    if updated.soundcloud_client_id.is_empty() {
        let sc_c = new_sc.unwrap_or_else(|| state.sc_client.lock().unwrap().clone());
        let app_h = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                let st = app_h.state::<AppState>();
                let mut s = st.settings.lock().unwrap();
                if s.soundcloud_client_id.is_empty() {
                    s.soundcloud_client_id = cid;
                    let _ = st.db.save_settings(&s);
                }
            }
        });
    }

    Ok(DpiToggleResult {
        enabled: true,
        strategy: res.selected_strategy,
        strategy_label: res.selected_label,
        address: state.dpi_proxy.proxy_url(),
        results: res.results,
    })
}

#[derive(serde::Serialize)]
struct UpdateCheckResult {
    current_version: String,
    latest_version: String,
    has_update: bool,
    download_url: Option<String>,
    release_url: String,
    notes: String,
}

fn version_is_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> (u64, u64, u64, u8) {
        let trimmed = s.trim().trim_start_matches('v').to_ascii_lowercase();
        let (num_part, dash_suf) = match trimmed.split_once('-') {
            Some((a, b)) => (a, b),
            None => (trimmed.as_str(), ""),
        };
        let mut raw_parts = num_part.split('.');
        let major = raw_parts
            .next()
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0);
        let minor = raw_parts
            .next()
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0);
        let patch_str = raw_parts.next().unwrap_or("");
        let patch_digits: String = patch_str.chars().take_while(|c| c.is_ascii_digit()).collect();
        let patch = patch_digits.parse::<u64>().unwrap_or(0);
        let inline_suf = &patch_str[patch_digits.len()..];
        let suf_char = inline_suf
            .chars()
            .chain(dash_suf.chars())
            .find(|c| c.is_ascii_alphabetic());
        // Clean release without letter suffix (e.g. 0.4.3) is newest (100);
        // 'a' = 1, 'b' = 2, 'c' = 3 ... so 0.4.3a < 0.4.3b < 0.4.3c < 0.4.3.
        let suffix_rank = match suf_char {
            None => 100,
            Some(c) => ((c as u8) - b'a').saturating_add(1),
        };
        (major, minor, patch, suffix_rank)
    };
    parse(latest) > parse(current)
}

#[tauri::command]
async fn check_github_update() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .user_agent(format!("Volna/{current}"))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("https://api.github.com/repos/deloriantype/volna/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Ошибка запроса к GitHub: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API вернул HTTP {}", resp.status()));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка разбора ответа GitHub: {e}"))?;

    let latest = json
        .get("tag_name")
        .and_then(|t| t.as_str())
        .unwrap_or(&current)
        .trim_start_matches('v')
        .to_string();
    let release_url = json
        .get("html_url")
        .and_then(|u| u.as_str())
        .unwrap_or("https://github.com/deloriantype/volna/releases")
        .to_string();
    let notes = json
        .get("body")
        .and_then(|b| b.as_str())
        .unwrap_or("")
        .to_string();

    let assets = json.get("assets").and_then(|a| a.as_array());
    let pick_asset = |pred: &dyn Fn(&str) -> bool| -> Option<String> {
        assets?.iter().find_map(|a| {
            let name = a.get("name")?.as_str()?.to_lowercase();
            if pred(&name) {
                a.get("browser_download_url")?.as_str().map(|s| s.to_string())
            } else {
                None
            }
        })
    };

    #[cfg(target_os = "macos")]
    let download_url = pick_asset(&|n| n.ends_with(".dmg") && n.contains("universal"))
        .or_else(|| {
            if cfg!(target_arch = "aarch64") {
                pick_asset(&|n| n.ends_with(".dmg") && (n.contains("aarch64") || n.contains("arm64")))
            } else {
                pick_asset(&|n| n.ends_with(".dmg") && (n.contains("x64") || n.contains("x86_64")))
            }
        })
        .or_else(|| pick_asset(&|n| n.ends_with(".dmg")));

    #[cfg(not(target_os = "macos"))]
    let download_url = pick_asset(&|n| {
        n == "volna.exe" || (n.contains("volna") && n.ends_with(".exe") && !n.contains("setup"))
    })
    .or_else(|| pick_asset(&|n| n.ends_with(".exe")));

    let has_update = version_is_newer(&latest, &current) && download_url.is_some();

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest,
        has_update,
        download_url,
        release_url,
        notes,
    })
}

#[tauri::command]
async fn install_github_update(app: tauri::AppHandle, download_url: String) -> Result<String, String> {
    let parsed_dl = reqwest::Url::parse(download_url.trim())
        .map_err(|_| "Недопустимый URL обновления".to_string())?;
    let lower_raw = download_url.to_ascii_lowercase();
    if parsed_dl.scheme() != "https"
        || parsed_dl.host_str() != Some("github.com")
        || !parsed_dl.path().starts_with("/deloriantype/volna/releases/download/")
        || lower_raw.contains("..")
        || lower_raw.contains("%2e")
    {
        return Err("Недопустимый URL обновления".into());
    }
    let client = reqwest::Client::builder()
        .user_agent(format!("Volna/{}", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка скачивания: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} при скачивании обновления", resp.status()));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения файла: {e}"))?;
    if bytes.len() < 100_000 {
        return Err("Скачанный файл повреждён или слишком мал".into());
    }

    let file_name = download_url.rsplit('/').next().unwrap_or("").to_lowercase();
    #[cfg(target_os = "macos")]
    if file_name.ends_with(".dmg") {
        let dmg_path = dirs::download_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("Volna-Update.dmg");
        std::fs::write(&dmg_path, &bytes)
            .map_err(|e| format!("Не удалось сохранить образ обновления: {e}"))?;
        let _ = std::process::Command::new("open").arg(&dmg_path).spawn();
        return Ok("Образ Volna-Update.dmg открыт — перетащите Volna в Программы".into());
    }
    if file_name.contains("setup") {
        let setup_path = std::env::temp_dir().join("Volna-Setup-Update.exe");
        std::fs::write(&setup_path, &bytes)
            .map_err(|e| format!("Не удалось сохранить установщик: {e}"))?;
        let mut cmd = std::process::Command::new(&setup_path);
        cmd.arg("--auto-update");
        if let Ok(cur_exe) = std::env::current_exe() {
            if let Some(parent) = cur_exe.parent() {
                cmd.arg("--dir").arg(parent);
            }
        }
        cmd.spawn()
            .map_err(|e| format!("Не удалось запустить установщик: {e}"))?;
        app.exit(0);
        return Ok("Запуск автоматического обновления...".into());
    }

    let cur_exe = std::env::current_exe()
        .map_err(|e| format!("Не найден путь к текущему volna.exe: {e}"))?;
    let new_exe = cur_exe.with_extension("exe.new");
    std::fs::write(&new_exe, &bytes)
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let bat_path = std::env::temp_dir().join("volna_self_update.bat");
        let bat_body = "@echo off\r\nfor /L %%i in (1,1,15) do (\r\n  ping -n 2 127.0.0.1 >nul\r\n  move /Y \"%VOLNA_NEW_EXE%\" \"%VOLNA_CUR_EXE%\" >nul 2>&1\r\n  if not errorlevel 1 goto launch\r\n)\r\n:launch\r\nstart \"\" \"%VOLNA_CUR_EXE%\"\r\ndel \"%~f0\" >nul 2>&1\r\n";
        std::fs::write(&bat_path, bat_body)
            .map_err(|e| format!("Не удалось создать скрипт обновления: {e}"))?;
        std::process::Command::new("cmd")
            .args(["/C", &bat_path.to_string_lossy()])
            .env("VOLNA_CUR_EXE", cur_exe.as_os_str())
            .env("VOLNA_NEW_EXE", new_exe.as_os_str())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Не удалось запустить замену файла: {e}"))?;
    }

    app.exit(0);
    Ok("Перезапуск с новой версией...".into())
}

#[tauri::command]
fn force_exit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DeepLinkTarget {
    Track { track: Track },
    Album { album_id: String },
    Artist { source: TrackSource, artist_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ParsedDeepLink {
    Track { source: TrackSource, id: String },
    Album { id: String },
    Artist { source: TrackSource, id: String },
    SoundCloudUrl(String),
}

fn is_supported_deep_link(raw: &str) -> bool {
    let s = raw.trim().to_ascii_lowercase();
    s.starts_with("volna://")
        || s.contains("music.yandex.ru/")
        || s.contains("open.spotify.com/")
        || s.contains("soundcloud.com/")
        || s.contains("deloriantype.github.io/volna/open.html")
}

fn unwrap_volna_open_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(u) = reqwest::Url::parse(trimmed) {
        if u.scheme().eq_ignore_ascii_case("volna")
            && u.host_str().unwrap_or("").eq_ignore_ascii_case("open")
        {
            for (k, v) in u.query_pairs() {
                if k == "url" && !v.trim().is_empty() {
                    return v.into_owned();
                }
            }
        }
    }
    trimmed.to_string()
}

fn is_exact_or_subdomain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn parse_deep_link_url(raw: &str) -> Option<ParsedDeepLink> {
    let unwrapped = unwrap_volna_open_url(raw);
    let url = reqwest::Url::parse(unwrapped.trim()).ok()?;
    let scheme = url.scheme().to_ascii_lowercase();

    if scheme == "volna" {
        let host = url.host_str().unwrap_or("").to_ascii_lowercase();
        let segs: Vec<String> = url
            .path_segments()
            .map(|s| s.filter(|p| !p.is_empty()).map(|p| p.to_string()).collect())
            .unwrap_or_default();
        match host.as_str() {
            "track" if segs.len() >= 2 => {
                let src = match segs[0].to_ascii_lowercase().as_str() {
                    "yandex" | "ym" => TrackSource::Yandex,
                    "spotify" | "sp" => TrackSource::Spotify,
                    "soundcloud" | "sc" => TrackSource::Soundcloud,
                    _ => return None,
                };
                return Some(ParsedDeepLink::Track {
                    source: src,
                    id: segs[1].clone(),
                });
            }
            "album" if !segs.is_empty() => {
                return Some(ParsedDeepLink::Album { id: segs[0].clone() });
            }
            "artist" if segs.len() >= 2 => {
                let src = match segs[0].to_ascii_lowercase().as_str() {
                    "yandex" | "ym" => TrackSource::Yandex,
                    "spotify" | "sp" => TrackSource::Spotify,
                    "soundcloud" | "sc" => TrackSource::Soundcloud,
                    _ => return None,
                };
                return Some(ParsedDeepLink::Artist {
                    source: src,
                    id: segs[1].clone(),
                });
            }
            _ => return None,
        }
    }

    if scheme != "https" && scheme != "http" {
        return None;
    }

    let host = url.host_str().unwrap_or("").to_ascii_lowercase();

    if host == "deloriantype.github.io" && url.path() == "/volna/open.html" {
        let mut src_param = String::new();
        let mut id_param = String::new();
        let mut kind_param = String::from("track");
        let mut nested_url = String::new();
        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "s" => src_param = v.into_owned(),
                "id" => id_param = v.into_owned(),
                "type" => kind_param = v.into_owned(),
                "url" => nested_url = v.into_owned(),
                _ => {}
            }
        }
        if !nested_url.is_empty() {
            return parse_deep_link_url(&nested_url);
        }
        if id_param.is_empty() {
            return None;
        }
        if kind_param.eq_ignore_ascii_case("album") {
            return Some(ParsedDeepLink::Album { id: id_param });
        }
        let src = match src_param.to_ascii_lowercase().as_str() {
            "yandex" | "ym" => TrackSource::Yandex,
            "spotify" | "sp" => TrackSource::Spotify,
            "soundcloud" | "sc" => TrackSource::Soundcloud,
            _ => return None,
        };
        if kind_param.eq_ignore_ascii_case("artist") {
            return Some(ParsedDeepLink::Artist { source: src, id: id_param });
        }
        return Some(ParsedDeepLink::Track { source: src, id: id_param });
    }

    let segs: Vec<String> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(|p| p.to_string()).collect())
        .unwrap_or_default();

    if is_exact_or_subdomain(&host, "music.yandex.ru") || is_exact_or_subdomain(&host, "music.yandex.com") {
        if let Some(pos) = segs.iter().position(|s| s == "track") {
            if let Some(tid) = segs.get(pos + 1) {
                return Some(ParsedDeepLink::Track {
                    source: TrackSource::Yandex,
                    id: tid.clone(),
                });
            }
        }
        if let Some(pos) = segs.iter().position(|s| s == "album") {
            if let Some(aid) = segs.get(pos + 1) {
                return Some(ParsedDeepLink::Album { id: aid.clone() });
            }
        }
        if let Some(pos) = segs.iter().position(|s| s == "artist") {
            if let Some(arid) = segs.get(pos + 1) {
                return Some(ParsedDeepLink::Artist {
                    source: TrackSource::Yandex,
                    id: arid.clone(),
                });
            }
        }
        return None;
    }

    if host == "open.spotify.com" {
        let mut idx = 0;
        if segs.first().is_some_and(|s| s.starts_with("intl-")) {
            idx = 1;
        }
        let kind = segs.get(idx).map(|s| s.as_str()).unwrap_or("");
        let id = segs.get(idx + 1).cloned().unwrap_or_default();
        if id.is_empty() {
            return None;
        }
        match kind {
            "track" => {
                return Some(ParsedDeepLink::Track {
                    source: TrackSource::Spotify,
                    id,
                })
            }
            "artist" => {
                return Some(ParsedDeepLink::Artist {
                    source: TrackSource::Spotify,
                    id,
                })
            }
            _ => return None,
        }
    }

    if is_exact_or_subdomain(&host, "soundcloud.com") {
        return Some(ParsedDeepLink::SoundCloudUrl(unwrapped));
    }

    None
}

#[tauri::command]
fn export_browser_extension() -> Result<String, String> {
    let mut dir = dirs::data_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    dir.push("Volna");
    dir.push("browser-extension");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку расширения: {e}"))?;

    let files: [(&str, &str); 5] = [
        ("manifest.json", include_str!("../../extensions/volna-redirect/manifest.json")),
        ("content.js", include_str!("../../extensions/volna-redirect/content.js")),
        ("background.js", include_str!("../../extensions/volna-redirect/background.js")),
        ("popup.html", include_str!("../../extensions/volna-redirect/popup.html")),
        ("popup.js", include_str!("../../extensions/volna-redirect/popup.js")),
    ];
    for (name, content) in files {
        std::fs::write(dir.join(name), content)
            .map_err(|e| format!("Не удалось записать {name}: {e}"))?;
    }

    let icons_dir = dir.join("icons");
    std::fs::create_dir_all(&icons_dir)
        .map_err(|e| format!("Не удалось создать папку icons: {e}"))?;
    let icons: [(&str, &[u8]); 2] = [
        ("32x32.png", include_bytes!("../../extensions/volna-redirect/icons/32x32.png")),
        ("128x128.png", include_bytes!("../../extensions/volna-redirect/icons/128x128.png")),
    ];
    for (name, bytes) in icons {
        std::fs::write(icons_dir.join(name), bytes)
            .map_err(|e| format!("Не удалось записать icons/{name}: {e}"))?;
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        let _ = std::process::Command::new("explorer.exe")
            .arg(&dir)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(&dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
    }

    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
fn take_pending_deep_link(state: State<'_, AppState>) -> Option<String> {
    state.pending_deep_link.lock().unwrap().take()
}

#[tauri::command]
async fn resolve_external_url(
    url: String,
    state: State<'_, AppState>,
) -> Result<DeepLinkTarget, String> {
    let parsed = parse_deep_link_url(&url)
        .ok_or_else(|| "Неподдерживаемая ссылка. Поддерживаются Яндекс Музыка, Spotify, SoundCloud и volna://".to_string())?;
    let settings = state.settings.lock().unwrap().clone();

    match parsed {
        ParsedDeepLink::Album { id } => Ok(DeepLinkTarget::Album { album_id: id }),
        ParsedDeepLink::Artist { source, id } => Ok(DeepLinkTarget::Artist {
            source,
            artist_id: id,
        }),
        ParsedDeepLink::Track { source, id } => match source {
            TrackSource::Yandex => {
                let tracks = yandex::get_tracks_meta(&state.ym_client, &settings.yandex_token, &[id.clone()])
                    .await
                    .map_err(|e| format!("Не удалось загрузить трек Яндекс Музыки: {e}"))?;
                let mut track = tracks
                    .into_iter()
                    .next()
                    .ok_or_else(|| "Трек Яндекс Музыки не найден".to_string())?;
                if settings.fckcensor_enabled {
                    state.fckcensor.apply_to_track(&mut track);
                }
                Ok(DeepLinkTarget::Track { track })
            }
            TrackSource::Spotify => {
                let sp_c = state.sp_client.lock().unwrap().clone();
                let mut token = settings.spotify_access_token.clone();
                let fresh = ensure_spotify_token(&state, &sp_c).await;
                if !fresh.is_empty() {
                    token = fresh;
                }
                let track = spotify::get_track_by_id(&sp_c, &token, &id)
                    .await
                    .map_err(|e| format!("Не удалось открыть трек Spotify: {e}"))?;
                Ok(DeepLinkTarget::Track { track })
            }
            TrackSource::Soundcloud => {
                let (sc_c, sc_alt) = sc_clients(&state);
                let raw_id = id.strip_prefix("sc:").unwrap_or(&id);
                let api_url = format!("https://api-v2.soundcloud.com/tracks/{raw_id}");
                let mut cid = settings.soundcloud_client_id.clone();
                if cid.trim().is_empty() {
                    if let Ok(d) = soundcloud::discover_client_id(&sc_c).await {
                        cid = d;
                    } else if let Ok(d) = soundcloud::discover_client_id(&sc_alt).await {
                        cid = d;
                    }
                }
                let mut req = sc_c.get(&api_url).query(&[("client_id", cid.as_str())]);
                if !settings.soundcloud_oauth_token.trim().is_empty() {
                    req = req.header("Authorization", format!("OAuth {}", settings.soundcloud_oauth_token));
                }
                let resp = match req.send().await {
                    Ok(r) => r,
                    Err(_) => {
                        let mut alt_req = sc_alt.get(&api_url).query(&[("client_id", cid.as_str())]);
                        if !settings.soundcloud_oauth_token.trim().is_empty() {
                            alt_req = alt_req.header("Authorization", format!("OAuth {}", settings.soundcloud_oauth_token));
                        }
                        alt_req.send().await.map_err(|e| format!("Ошибка SoundCloud: {e}"))?
                    }
                };
                if !resp.status().is_success() {
                    return Err(format!("Трек SoundCloud недоступен (HTTP {})", resp.status()));
                }
                let val: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
                let track = soundcloud::parse_sc_track(&val)
                    .ok_or_else(|| "Не удалось разобрать трек SoundCloud".to_string())?;
                Ok(DeepLinkTarget::Track { track })
            }
            TrackSource::Youtube | TrackSource::Vk => {
                Err("Открытие ссылки для этого источника пока не поддерживается".to_string())
            }
        },
        ParsedDeepLink::SoundCloudUrl(sc_url) => {
            let (sc_c, sc_alt) = sc_clients(&state);
            let clean_sc = sc_url.split('?').next().unwrap_or(&sc_url).trim_end_matches('/');
            let is_likes_url = clean_sc.ends_with("/likes");
            let resolve_target = if is_likes_url {
                clean_sc.trim_end_matches("/likes").to_string()
            } else {
                sc_url.clone()
            };
            let val = soundcloud::resolve_url(
                &sc_c,
                Some(&sc_alt),
                &settings.soundcloud_client_id,
                &settings.soundcloud_oauth_token,
                &resolve_target,
            )
            .await
            .map_err(|e| format!("Не удалось открыть ссылку SoundCloud: {e}"))?;
            let kind = val.get("kind").and_then(|k| k.as_str()).unwrap_or("");
            if is_likes_url && kind == "user" {
                let id = val
                    .get("id")
                    .and_then(|x| x.as_u64())
                    .map(|n| n.to_string())
                    .ok_or_else(|| "Не удалось определить ID пользователя SoundCloud".to_string())?;
                return Ok(DeepLinkTarget::Album {
                    album_id: format!("sc_likes:{id}"),
                });
            }
            if kind == "track" {
                let track = soundcloud::parse_sc_track(&val)
                    .ok_or_else(|| "Не удалось разобрать трек SoundCloud".to_string())?;
                Ok(DeepLinkTarget::Track { track })
            } else if kind == "playlist" {
                let id = val
                    .get("id")
                    .and_then(|x| x.as_u64())
                    .map(|n| n.to_string())
                    .ok_or_else(|| "Не удалось определить ID плейлиста SoundCloud".to_string())?;
                Ok(DeepLinkTarget::Album {
                    album_id: format!("scpl:{id}"),
                })
            } else if kind == "user" {
                let id = val
                    .get("id")
                    .and_then(|x| x.as_u64())
                    .map(|n| n.to_string())
                    .ok_or_else(|| "Не удалось определить ID артиста SoundCloud".to_string())?;
                Ok(DeepLinkTarget::Artist {
                    source: TrackSource::Soundcloud,
                    artist_id: id,
                })
            } else {
                Err("Поддерживаются ссылки SoundCloud на трек, плейлист, лайки или артиста".into())
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn register_volna_protocol() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_str = exe.to_string_lossy().to_string();
    let proto_key = r"HKCU\Software\Classes\volna";
    let _ = std::process::Command::new("reg")
        .args(["add", proto_key, "/ve", "/t", "REG_SZ", "/d", "URL:Volna Music Protocol", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("reg")
        .args(["add", proto_key, "/v", "URL Protocol", "/t", "REG_SZ", "/d", "", "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("reg")
        .args(["add", r"HKCU\Software\Classes\volna\DefaultIcon", "/ve", "/t", "REG_SZ", "/d", &format!("\"{exe_str}\",0"), "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let _ = std::process::Command::new("reg")
        .args(["add", r"HKCU\Software\Classes\volna\shell\open\command", "/ve", "/t", "REG_SZ", "/d", &format!("\"{exe_str}\" \"%1\""), "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init());

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
                if let Some(link) = args.iter().skip(1).find(|a| is_supported_deep_link(a)) {
                    if link.trim().to_ascii_lowercase().starts_with("volna://auth/") {
                        let app_c = app.clone();
                        let link_c = link.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = handle_auth_deep_link(&app_c, &link_c).await;
                        });
                    } else {
                        let _ = app.emit("volna-deep-link", link.clone());
                    }
                }
            }))
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }

    builder
        .setup(|app| {
            #[cfg(target_os = "android")]
            {
                if let Ok(data_dir) = app.path().app_data_dir() {
                    db::set_app_data_dir(data_dir);
                }
            }
            let db = Arc::new(Database::open().expect("Failed to open SQLite DB"));
            let settings = db.load_settings();
            let mut ym_headers = reqwest::header::HeaderMap::new();
            ym_headers.insert(
                "X-Yandex-Music-Client",
                reqwest::header::HeaderValue::from_static("YandexMusicAndroid/24023621"),
            );
            let ym_client = reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(25))
                .user_agent("Yandex-Music-API")
                .default_headers(ym_headers)
                .build()
                .expect("Failed to build YM HTTP client");
            let dpi_cfg = dpi_proxy::DpiConfig {
                enabled: settings.dpi_bypass_enabled && (cfg!(not(target_os = "windows")) || settings.dpi_mode != "windivert"),
                strategy: dpi_proxy::DpiStrategy::from_str_lossy(&settings.dpi_strategy),
                use_doh: settings.dpi_use_doh,
            };
            let dpi_proxy = dpi_proxy::DpiProxy::start(settings.dpi_port, dpi_cfg.clone())
                .or_else(|_| dpi_proxy::DpiProxy::start(0, dpi_cfg))
                .expect("Failed to start built-in DPI proxy");

            let startup_dpi_auto = settings.dpi_bypass_enabled && (cfg!(not(target_os = "windows")) || settings.dpi_mode != "windivert");
            let startup_dpi_mode = settings.dpi_mode.clone();
            let startup_wd_preset = settings.windivert_preset.clone();

            let sc_proxy = effective_proxy(&settings.soundcloud_proxy, "", &settings, &dpi_proxy);
            let sc_client = soundcloud::build_soundcloud_client(&sc_proxy)
                .unwrap_or_else(|_| reqwest::Client::new());
            let sp_proxy = spotify_effective_proxy(&settings, &dpi_proxy);
            let sp_client = spotify::build_spotify_client(&sp_proxy, "")
                .unwrap_or_else(|_| reqwest::Client::new());
            let fckcensor = Arc::new(FckCensorEngine::new(&db));
            let audio = AudioEngine::new(app.handle().clone(), db.clone(), settings.volume);
            audio.set_eq(
                settings.eq_enabled,
                &settings.eq_bands,
                Some(settings.playback_speed),
                Some(settings.reverb_mix),
            );

            // Background load FckCensor remote list
            let fc_clone = fckcensor.clone();
            let ym_clone = ym_client.clone();
            let sc_clone = sc_client.clone();
            let sp_clone = sp_client.clone();
            tauri::async_runtime::spawn(async move {
                if fc_clone.refresh_remote(&ym_clone).await.is_err() {
                    if fc_clone.refresh_remote(&sc_clone).await.is_err() {
                        let _ = fc_clone.refresh_remote(&sp_clone).await;
                    }
                }
            });

            // Do not call window_vibrancy::apply_mica with shadow=false & transparent=true:
            // DWM Mica paints an unclipped gray square behind rounded CSS corners.

            let initial_hotkeys = settings.hotkeys.clone();
            let need_sc_cid = settings.soundcloud_client_id.is_empty();
            let sc_bg_client = sc_client.clone();
            let discord_rpc = Arc::new(discord_rpc::DiscordRpc::new(
                discord_rpc::RpcConfig::from_addons(&settings.addons_config),
            ));

            #[cfg(target_os = "windows")]
            register_volna_protocol();

            let initial_deep_link = std::env::args().skip(1).find(|a| is_supported_deep_link(a));

            app.manage(AppState {
                db,
                settings: Mutex::new(settings),
                app: Mutex::new(None),
                ym_client,
                sc_client: Mutex::new(sc_client),
                sp_client: Mutex::new(sp_client),
                dpi_proxy,
                fckcensor,
                audio,
                discord_rpc,
                uid: Mutex::new(None),
                sc_user_id: Mutex::new(None),
                prev_window_size: Mutex::new(None),
                play_seq: Arc::new(AtomicU64::new(0)),
                audio_cache: Mutex::new(Vec::new()),
                last_ym_wave_id: Mutex::new(None),
                last_ym_wave_batch_id: Mutex::new(None),
                last_ym_wave_mood: Mutex::new(None),
                wave_seen_ids: Mutex::new(std::collections::VecDeque::new()),
                vk_liked_cache: Mutex::new(None),
                vk_sync_lock: tokio::sync::Mutex::new(()),
                spotify_refresh_lock: tokio::sync::Mutex::new(()),
                pending_deep_link: Mutex::new(initial_deep_link),
            });
            {
                let st = app.state::<AppState>();
                *st.app.lock().unwrap() = Some(app.handle().clone());
            }

            // Build system tray icon and context menu (desktop only)
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

                let show_i = MenuItem::with_id(app, "show", "Открыть Volna", true, None::<&str>)?;
                let mini_i = MenuItem::with_id(app, "mini", "Мини-плеер", true, None::<&str>)?;
                let sep1 = PredefinedMenuItem::separator(app)?;
                let play_i = MenuItem::with_id(app, "play_pause", "Пауза / Продолжить", true, None::<&str>)?;
                let next_i = MenuItem::with_id(app, "next", "Следующий трек", true, None::<&str>)?;
                let prev_i = MenuItem::with_id(app, "prev", "Предыдущий трек", true, None::<&str>)?;
                let like_i = MenuItem::with_id(app, "like", "♥ Лайкнуть трек", true, None::<&str>)?;
                let sep2 = PredefinedMenuItem::separator(app)?;
                let quit_i = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;

                let menu = Menu::with_items(
                    app,
                    &[&show_i, &mini_i, &sep1, &play_i, &next_i, &prev_i, &like_i, &sep2, &quit_i],
                )?;

                let mut tray_builder = TrayIconBuilder::with_id("volna-tray")
                    .menu(&menu)
                    .tooltip("Volna")
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app_h, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(w) = app_h.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.set_focus();
                            }
                        }
                        "mini" => {
                            if let Some(w) = app_h.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.set_focus();
                            }
                            let _ = app_h.emit("tray-action", "toggle_mini");
                        }
                        "play_pause" => {
                            let _ = app_h.emit("hotkey-action", "play_pause");
                        }
                        "next" => {
                            let _ = app_h.emit("hotkey-action", "next_track");
                        }
                        "prev" => {
                            let _ = app_h.emit("hotkey-action", "prev_track");
                        }
                        "like" => {
                            let _ = app_h.emit("hotkey-action", "like_track");
                        }
                        "quit" => {
                            let _ = windivert_dpi::stop();
                            app_h.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app_h = tray.app_handle();
                            if let Some(w) = app_h.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.unminimize();
                                let _ = w.set_focus();
                            }
                        }
                    });

                if let Some(icon) = app.default_window_icon() {
                    tray_builder = tray_builder.icon(icon.clone());
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.set_icon(icon.clone());
                    }
                }
                let _ = tray_builder.build(app)?;
            }

            apply_global_hotkeys(app.handle(), &initial_hotkeys);

            if need_sc_cid {
                let app_h = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Ok(cid) = soundcloud::discover_client_id(&sc_bg_client).await {
                        let st = app_h.state::<AppState>();
                        let mut s = st.settings.lock().unwrap();
                        if s.soundcloud_client_id.is_empty() {
                            s.soundcloud_client_id = cid;
                            let _ = st.db.save_settings(&s);
                        }
                    }
                });
            }

            if startup_dpi_auto {
                let app_h = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    let st = app_h.state::<AppState>();
                    let res = dpi_proxy::quick_verify_and_select(&st.dpi_proxy).await;
                    let sc_ok = res.results.iter().any(|r| r.name == "SoundCloud" && r.ok);
                    if sc_ok {
                        let mut s = st.settings.lock().unwrap();
                        if s.dpi_strategy != res.selected_strategy {
                            s.dpi_strategy = res.selected_strategy.clone();
                            let _ = st.db.save_settings(&s);
                        }
                    } else if cfg!(target_os = "windows") && startup_dpi_mode == "auto" && windivert_dpi::is_installed() {
                        let _ = windivert_dpi::start(&startup_wd_preset);
                    }
                });
            }

            #[cfg(target_os = "windows")]
            if let Some(w) = app.get_webview_window("main") {
                win_round::apply_rounded_corners(&w, w.is_maximized().unwrap_or(false), 14.0);
                taskbar_controls::init(&w);
            }

            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            if let Some(w) = app.get_webview_window("main") {
                media_controls::init(&w);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                #[cfg(target_os = "windows")]
                match event {
                    tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. } => {
                        if let Some(w) = window.app_handle().get_webview_window("main") {
                            win_round::apply_rounded_corners(&w, w.is_maximized().unwrap_or(false), 14.0);
                        }
                    }
                    _ => {}
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let minimize = window
                        .app_handle()
                        .state::<AppState>()
                        .settings
                        .lock()
                        .unwrap()
                        .minimize_to_tray;
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                        #[cfg(target_os = "windows")]
                        win_round::trim_working_set();
                    } else {
                        window.app_handle().state::<AppState>().discord_rpc.clear();
                        let _ = windivert_dpi::stop();
                        let h = window.app_handle();
                        for lbl in ["yandex-auth", "soundcloud-auth", "spotify-auth"] {
                            if let Some(w) = h.get_webview_window(lbl) {
                                let _ = w.destroy();
                            }
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            force_exit_app,
            get_settings,
            get_cloud_token,
            set_cloud_token,
            save_settings,
            verify_yandex_token,
            get_wave_tracks,
            wave_feedback,
            get_landing,
            get_album_detail,
            get_recent_tracks,
            get_artist_detail,
            get_artist_detail_platform,
            dislike_track,
            list_custom_playlists,
            create_custom_playlist,
            set_custom_playlist_cover,
            add_track_to_custom_playlist,
            remove_track_from_custom_playlist,
            delete_custom_playlist,
            get_liked_tracks,
            get_playlists,
            get_vk_playlists,
            get_vk_playlist_tracks,
            import_playlist_from_url,
            get_pinned_artists,
            get_spotify_pinned_artists,
            get_soundcloud_pinned_artists,
            toggle_follow_artist,
            get_spotify_chart,
            get_spotify_recommendations,
            get_home_playlists,
            get_playlist_tracks,
            search_all,
            search_quick,
            play_track,
            get_cached_track_audio_b64,
            audio_pause,
            audio_resume,
            audio_seek,
            audio_volume,
            set_mini_player,
            set_eq,
            download_track,
            get_lyrics,
            like_track,
            unlike_track,
            toggle_like_track,
            resolve_track_share_url,
            get_vk_liked_tracks,
            get_vk_liked_tracks_page,
            focus_main_window,
            get_liked_track_ids,
            download_cover,
            refresh_fckcensor_list,
            save_fckcensor_override,
            delete_fckcensor_override,
            list_fckcensor_overrides,
            check_slopless_track,
            get_listening_stats,
            sync_cloud_stats,
            discover_sc_client_id,
            open_yandex_auth,
            open_vk_auth,
            grab_vk_browser_token,
            open_ytmusic_auth,
            grab_ytmusic_browser_token,
            logout_yandex,
            open_soundcloud_auth,
            import_soundcloud_from_browser,
            verify_soundcloud_token,
            logout_soundcloud,
            get_soundcloud_liked_tracks,
            open_spotify_auth,
            import_spotify_from_browser,
            open_browser_url,
            cloud_http_request,
            set_discord_rpc_jam,
            complete_browser_auth,
            verify_spotify_token,
            logout_spotify,
            get_spotify_liked_tracks,
            get_spotify_playlists,
            get_spotify_playlist_tracks,
            spotify_playlist_add_track,
            spotify_playlist_remove_track,
            load_external_drainwave,
            save_external_drainwave_settings,
            get_dpi_status,
            test_dpi_connection,
            auto_select_dpi_strategy,
            toggle_dpi_bypass,
            get_windivert_status,
            install_windivert_dpi,
            start_windivert_dpi,
            stop_windivert_dpi,
            test_direct_connection,
            check_github_update,
            install_github_update,
            take_pending_deep_link,
            resolve_external_url,
            export_browser_extension,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Volna");
}

#[cfg(test)]
mod genius_tests {
    use super::*;

    #[test]
    fn extract_genius_strips_header_junk_divs() {
        let html = r#"
            <div data-lyrics-container="true">
                <div data-exclude-from-selection="true"><div>12 Contributors</div>Translations<div>Русский</div>Holey Sock Lyrics</div>
                First line here<br/>Second line here<br/>Third line here<br/>Fourth line here
            </div>
        "#;
        let res = extract_genius_lyrics_from_html(html).expect("lyrics should be extracted");
        assert!(!res.contains("Contributors"));
        assert!(!res.contains("Translations"));
        assert!(res.contains("First line here"));
        assert!(res.contains("Fourth line here"));
    }

    #[test]
    fn genius_queries_strips_kaomoji_and_punctuation() {
        let q1 = genius_queries("дырявый (носок) + зизи", "печень xxl ('-ω-')");
        assert!(
            q1.iter().any(|q| q == "печень xxl дырявый носок зизи"),
            "unexpected queries: {:?}",
            q1
        );

        let q2 = genius_queries("D.R.A.C.O (prod.by ghettopsy)", "shalapey");
        assert!(
            q2.iter().any(|q| q == "shalapey D.R.A.C.O"),
            "unexpected queries: {:?}",
            q2
        );
    }

    #[test]
    fn clean_artist_strips_archive_suffix_and_translit_works() {
        assert_eq!(clean_genius_artist("Shalapey Archive"), "Shalapey");
        assert_eq!(latin_to_cyrillic_guess("strah"), Some("страх".to_string()));
    }

    #[test]
    fn extract_genius_embed_js_parses_real_snippet() {
        let js = r#"
if (document.getElementById('rg_embed_link_14268889')) {
  document.write(JSON.parse('"\n  <div class=\"rg_embed music\" id=\"rg_embed_14268889\">\n    <div class=\"rg_embed_body\">\n  <p>[Куплет 1: печень xxl]<br>\nПервая строка текста<br>\nВторая строка текста<br>\nТретья строка текста<\/p>\n</div>\n</div>\n"'));
}
"#;
        let parsed = extract_genius_lyrics_from_embed_js(js).expect("should parse embed.js");
        assert!(parsed.contains("Первая строка текста"));
        assert!(parsed.contains("Третья строка текста"));
    }

    #[test]
    fn parse_deep_link_url_supports_volna_and_platforms() {
        assert_eq!(
            parse_deep_link_url("volna://track/spotify/3n3Ppam7vgaVa1iaRUc9Lp"),
            Some(ParsedDeepLink::Track {
                source: TrackSource::Spotify,
                id: "3n3Ppam7vgaVa1iaRUc9Lp".into(),
            })
        );
        assert_eq!(
            parse_deep_link_url("volna://open?url=https%3A%2F%2Fmusic.yandex.ru%2Falbum%2F123%2Ftrack%2F456"),
            Some(ParsedDeepLink::Track {
                source: TrackSource::Yandex,
                id: "456".into(),
            })
        );
        assert_eq!(
            parse_deep_link_url("https://open.spotify.com/artist/1vCWHaC5f2uS3yhpwWbIA6"),
            Some(ParsedDeepLink::Artist {
                source: TrackSource::Spotify,
                id: "1vCWHaC5f2uS3yhpwWbIA6".into(),
            })
        );
        assert_eq!(
            parse_deep_link_url("https://soundcloud.com/lucianofficial/trndsttr"),
            Some(ParsedDeepLink::SoundCloudUrl(
                "https://soundcloud.com/lucianofficial/trndsttr".into()
            ))
        );
        assert_eq!(
            parse_deep_link_url("https://deloriantype.github.io/volna/open.html?s=spotify&id=3n3Ppam7vgaVa1iaRUc9Lp"),
            Some(ParsedDeepLink::Track {
                source: TrackSource::Spotify,
                id: "3n3Ppam7vgaVa1iaRUc9Lp".into(),
            })
        );
        assert_eq!(parse_deep_link_url("https://evilmusic.yandex.ru/track/123"), None);
    }
}
