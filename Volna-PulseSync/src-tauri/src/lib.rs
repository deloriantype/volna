mod audio;
mod cover;
mod db;
mod fckcensor;
mod models;
mod slopless;
mod soundcloud;
mod yandex;

use audio::AudioEngine;
use db::Database;
use fckcensor::FckCensorEngine;
use models::{
    AlbumDetail, AppSettings, Artist, ArtistDetail, CustomPlaylist, DominantColors,
    FckCensorOverride, HotkeysConfig, LandingData, ListeningStats, LyricsData, Playlist,
    SearchResults, SoundCloudAccountInfo, Track, TrackSource, YandexAccountInfo,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub db: Arc<Database>,
    pub settings: Mutex<AppSettings>,
    pub ym_client: reqwest::Client,
    pub sc_client: Mutex<reqwest::Client>,
    pub fckcensor: Arc<FckCensorEngine>,
    pub audio: AudioEngine,
    pub uid: Mutex<Option<i64>>,
    pub sc_user_id: Mutex<Option<u64>>,
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    Ok(state.settings.lock().unwrap().clone())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<(), String> {
    let mut settings = settings;
    {
        let current = state.settings.lock().unwrap();
        settings.mini_player_always_on_top = current.mini_player_always_on_top;
        settings.mini_player_position = current.mini_player_position;
    }
    state.db.save_settings(&settings).map_err(|e| e.to_string())?;
    state.audio.set_volume(settings.volume);
    if let Ok(new_sc) = soundcloud::build_soundcloud_client(&settings.soundcloud_proxy) {
        *state.sc_client.lock().unwrap() = new_sc;
    }
    apply_global_hotkeys(&app, &settings.hotkeys);
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
async fn open_mini_player(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("mini-player") {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }

    let settings = state.settings.lock().unwrap().clone();
    let mut builder = WebviewWindowBuilder::new(
        &app,
        "mini-player",
        WebviewUrl::App("index.html".into()),
    )
    .title("Volna Mini Player")
    .inner_size(360.0, 104.0)
    .min_inner_size(320.0, 96.0)
    .max_inner_size(520.0, 220.0)
    .resizable(true)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .always_on_top(settings.mini_player_always_on_top);

    if let Some((x, y)) = settings.mini_player_position {
        builder = builder.position(x as f64, y as f64);
    }

    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn set_mini_player_always_on_top(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("mini-player") {
        window.set_always_on_top(enabled).map_err(|e| e.to_string())?;
    }
    let mut settings = state.settings.lock().unwrap();
    settings.mini_player_always_on_top = enabled;
    state.db.save_settings(&settings).map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_mini_player_position(
    state: State<'_, AppState>,
    x: i32,
    y: i32,
) -> Result<(), String> {
    let mut settings = state.settings.lock().unwrap();
    settings.mini_player_position = Some((x, y));
    state.db.save_settings(&settings).map_err(|e| e.to_string())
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
    mix_soundcloud: Option<bool>,
) -> Result<Vec<Track>, String> {
    let mut settings = state.settings.lock().unwrap().clone();
    if settings.yandex_token.is_empty() {
        return Err("Токен Яндекс Музыки не задан".into());
    }
    let mut tracks = yandex::get_wave_tracks(&state.ym_client, &settings.yandex_token, mood.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    enrich_tracks(&state, &settings, &mut tracks).await;

    let should_mix = mix_soundcloud.unwrap_or(settings.wave_mix_soundcloud);
    if should_mix && !tracks.is_empty() {
        let sc_c = state.sc_client.lock().unwrap().clone();
        if settings.soundcloud_client_id.is_empty() {
            if let Ok(cid) = soundcloud::discover_client_id(&sc_c).await {
                settings.soundcloud_client_id = cid.clone();
                let mut s = state.settings.lock().unwrap();
                s.soundcloud_client_id = cid;
                let _ = state.db.save_settings(&s);
            }
        }
        if !settings.soundcloud_client_id.is_empty() {
            let mut queries: Vec<String> = Vec::new();
            for t in &tracks {
                if let Some(a) = t.artists.first() {
                    if !a.name.is_empty() && !queries.contains(&a.name) {
                        queries.push(a.name.clone());
                        if queries.len() >= 2 {
                            break;
                        }
                    }
                }
            }
            let mut sc_pool: Vec<Track> = Vec::new();
            for q in queries {
                if let Ok(found) = soundcloud::search_tracks(
                    &sc_c,
                    &settings.soundcloud_client_id,
                    &settings.soundcloud_oauth_token,
                    &q,
                )
                .await
                {
                    sc_pool.extend(found.into_iter().filter(|t| t.available).take(3));
                }
            }
            if !sc_pool.is_empty() {
                let mut mixed = Vec::with_capacity(tracks.len() + sc_pool.len());
                let mut sc_iter = sc_pool.into_iter();
                for (i, t) in tracks.into_iter().enumerate() {
                    mixed.push(t);
                    if (i + 1) % 3 == 0 {
                        if let Some(sc_t) = sc_iter.next() {
                            mixed.push(sc_t);
                        }
                    }
                }
                tracks = mixed;
            }
        }
    }

    Ok(tracks)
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
    let settings = state.settings.lock().unwrap().clone();
    if settings.fckcensor_enabled && !state.fckcensor.has_remote_data() {
        if state.fckcensor.refresh_remote(&state.ym_client).await.is_err() {
            let sc_client = state.sc_client.lock().unwrap().clone();
            let _ = state.fckcensor.refresh_remote(&sc_client).await;
        }
    }
    let mut detail = yandex::get_album_tracks(&state.ym_client, &settings.yandex_token, &album_id)
        .await
        .map_err(|e| e.to_string())?;
    if settings.fckcensor_enabled {
        state.fckcensor.apply_to_album(&mut detail);
        let ids = detail.tracks.iter().map(|track| track.id.clone()).collect::<Vec<_>>();
        if let Ok(metadata) = yandex::get_tracks_meta(&state.ym_client, &settings.yandex_token, &ids).await {
            let mut by_id = metadata.into_iter().map(|track| (track.id.clone(), track)).collect::<std::collections::HashMap<_, _>>();
            for track in &mut detail.tracks {
                if let Some(mut full) = by_id.remove(&track.id) {
                    full.album = Some(detail.album.clone());
                    state.fckcensor.apply_to_track(&mut full);
                    *track = full;
                }
            }
        }
    }
    enrich_tracks(&state, &settings, &mut detail.tracks).await;
    for track in &mut detail.tracks {
        if track.cover_url.is_none() {
            track.cover_url = detail.album.cover_url.clone();
        }
    }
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
    }
}

#[tauri::command]
async fn dislike_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    let uid = ensure_uid(&state, &token).await?;
    yandex::dislike_track(&state.ym_client, &token, uid, &track_id)
        .await
        .map_err(|e| e.to_string())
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
    if settings.yandex_token.is_empty() {
        return Err("Токен Яндекс Музыки не задан".into());
    }
    let uid = ensure_uid(&state, &settings.yandex_token).await?;
    let liked_ids = yandex::get_liked_track_ids(&state.ym_client, &settings.yandex_token, uid)
        .await
        .map_err(|e| e.to_string())?;
    let metadata = yandex::get_tracks_meta(&state.ym_client, &settings.yandex_token, &liked_ids)
        .await
        .map_err(|e| e.to_string())?;
    let mut by_id = metadata.into_iter().map(|track| (track.id.clone(), track)).collect::<std::collections::HashMap<_, _>>();
    let mut tracks = Vec::with_capacity(liked_ids.len());
    if settings.fckcensor_enabled && !state.fckcensor.has_remote_data() {
        if state.fckcensor.refresh_remote(&state.ym_client).await.is_err() {
            let sc_client = state.sc_client.lock().unwrap().clone();
            let _ = state.fckcensor.refresh_remote(&sc_client).await;
        }
    }
    for id in liked_ids {
        if let Some(track) = by_id.remove(&id) {
            tracks.push(track);
        } else if settings.fckcensor_enabled {
            if let Some(track) = state.fckcensor.restore_track_by_id(&id) {
                tracks.push(track);
            }
        }
    }
    enrich_tracks(&state, &settings, &mut tracks).await;
    Ok(tracks)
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
async fn get_pinned_artists(state: State<'_, AppState>) -> Result<Vec<Artist>, String> {
    let settings = state.settings.lock().unwrap().clone();
    if settings.yandex_token.is_empty() {
        return Ok(vec![]);
    }
    let uid = ensure_uid(&state, &settings.yandex_token).await?;
    yandex::get_liked_artists(&state.ym_client, &settings.yandex_token, uid)
        .await
        .map_err(|e| e.to_string())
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

    if settings.soundcloud_client_id.is_empty() {
        if let Ok(cid) = soundcloud::discover_client_id(&sc_client).await {
            settings.soundcloud_client_id = cid.clone();
            *state.settings.lock().unwrap() = settings.clone();
            let _ = state.db.save_settings(&settings);
        }
    }

    let ym_fut = yandex::search(&state.ym_client, &settings.yandex_token, &query);
    let sc_fut = soundcloud::search_tracks(
        &sc_client,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
        &query,
    );

    let (ym_res, sc_res) = tokio::join!(ym_fut, sc_fut);
    let mut yandex_tracks = ym_res.unwrap_or_default();
    let soundcloud_tracks = sc_res.unwrap_or_default();

    enrich_tracks(&state, &settings, &mut yandex_tracks).await;

    Ok(SearchResults {
        yandex_tracks,
        soundcloud_tracks,
    })
}

#[tauri::command]
async fn play_track(app: AppHandle, state: State<'_, AppState>, mut track: Track) -> Result<Track, String> {
    let settings = state.settings.lock().unwrap().clone();

    // Apply FckCensor metadata & audio overrides
    if settings.fckcensor_enabled {
        state.fckcensor.apply_to_track(&mut track);
    }

    // Check Slopless if enabled
    if settings.slopless_enabled && track.source == TrackSource::Yandex && track.slopless.is_none() {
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

    // Fetch audio bytes and start native CPAL playback
    let bytes = match track.source {
        TrackSource::Soundcloud => {
            let sc_c = state.sc_client.lock().unwrap().clone();
            let mut cid = settings.soundcloud_client_id.clone();
            if cid.is_empty() {
                if let Ok(discovered) = soundcloud::discover_client_id(&sc_c).await {
                    cid = discovered.clone();
                    let mut s = state.settings.lock().unwrap();
                    s.soundcloud_client_id = discovered;
                    let _ = state.db.save_settings(&s);
                }
            }
            let (sc_bytes, sc_codec) = soundcloud::fetch_track_audio_bytes(
                &sc_c,
                &cid,
                &settings.soundcloud_oauth_token,
                &track.id,
                track.stream_url.as_deref(),
            )
            .await
            .map_err(|e| e.to_string())?;
            track.codec = Some(sc_codec);
            sc_bytes
        }
        TrackSource::Yandex => {
            let (stream_url, client_to_use) =
                if settings.fckcensor_enabled {
                    if let Some(override_url) = state.fckcensor.get_audio_replacement(&track.id) {
                        let sc_c = state.sc_client.lock().unwrap().clone();
                        (override_url, sc_c)
                    } else {
                        let (url, bitrate, codec) =
                            yandex::get_stream_url(&state.ym_client, &settings.yandex_token, &track.id)
                                .await
                                .map_err(|e| e.to_string())?;
                        track.bitrate = Some(bitrate);
                        track.codec = Some(codec);
                        (url, state.ym_client.clone())
                    }
                } else {
                    let (url, bitrate, codec) =
                        yandex::get_stream_url(&state.ym_client, &settings.yandex_token, &track.id)
                            .await
                            .map_err(|e| e.to_string())?;
                    track.bitrate = Some(bitrate);
                    track.codec = Some(codec);
                    (url, state.ym_client.clone())
                };

            client_to_use
                .get(&stream_url)
                .send()
                .await
                .map_err(|e| e.to_string())?
                .bytes()
                .await
                .map_err(|e| e.to_string())?
                .to_vec()
        }
    };

    state
        .audio
        .play_bytes(bytes, track.duration_ms, track.codec.clone())
        .map_err(|e| e.to_string())?;

    state.db.record_recent_track(&track);

    // Extract dominant colors asynchronously
    if let Some(cover_url) = track.cover_url.clone() {
        let app_clone = app.clone();
        let c = state.ym_client.clone();
        tauri::async_runtime::spawn(async move {
            let colors: DominantColors = cover::extract_dominant_colors(&c, &cover_url).await;
            let _ = app_clone.emit("dominant-colors", colors);
        });
    }

    Ok(track)
}

#[tauri::command]
async fn audio_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.pause();
    Ok(())
}

#[tauri::command]
async fn audio_resume(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.resume();
    Ok(())
}

#[tauri::command]
async fn audio_seek(state: State<'_, AppState>, position_ms: u64) -> Result<(), String> {
    state.audio.seek(position_ms);
    Ok(())
}

#[tauri::command]
async fn audio_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.audio.set_volume(volume);
    Ok(())
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    track_id: String,
    title: String,
    artist: String,
) -> Result<Option<LyricsData>, String> {
    let settings = state.settings.lock().unwrap().clone();
    let sc_c = state.sc_client.lock().unwrap().clone();

    if let Some(found) = yandex::get_lyrics(
        &state.ym_client,
        &sc_c,
        &settings.yandex_token,
        &track_id,
        &title,
        &artist,
    )
    .await
    {
        return Ok(Some(found));
    }

    if track_id.starts_with("sc:") && !settings.soundcloud_client_id.is_empty() {
        if let Some(desc) = soundcloud::get_track_description(
            &sc_c,
            &settings.soundcloud_client_id,
            &settings.soundcloud_oauth_token,
            &track_id,
        )
        .await
        {
            return Ok(Some(LyricsData {
                synced: false,
                lines: vec![],
                plain: Some(desc),
                source: "soundcloud-description".to_string(),
            }));
        }
    }

    Ok(None)
}

#[tauri::command]
async fn translate_lyric_line(text: String, target_language: String) -> Result<String, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 800 {
        return Err("Строка текста пустая или слишком длинная".into());
    }
    const LANGUAGES: &[&str] = &[
        "ru", "en", "uk", "be", "kk", "uz", "de", "fr", "es", "it", "pt", "pl",
        "tr", "cs", "ro", "hu", "nl", "sv", "el", "ar", "hi", "ja", "ko", "zh-CN",
        "zh-TW", "vi", "id", "th",
    ];
    if !LANGUAGES.contains(&target_language.as_str()) {
        return Err("Этот язык перевода не поддерживается".into());
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target_language.as_str()),
            ("dt", "t"),
            ("q", text),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Сервис перевода ответил с кодом {}", response.status()));
    }
    let payload: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    let segments = payload
        .get(0)
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "Не удалось разобрать ответ сервиса перевода".to_string())?;
    let translated = segments
        .iter()
        .filter_map(|segment| segment.get(0).and_then(serde_json::Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    if translated.trim().is_empty() {
        return Err("Сервис перевода вернул пустой результат".into());
    }
    Ok(translated)
}

#[tauri::command]
async fn like_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    let uid = ensure_uid(&state, &token).await?;
    yandex::like_track(&state.ym_client, &token, uid, &track_id)
        .await
        .map_err(|e| e.to_string())?;
    for attempt in 0..3 {
        let ids = yandex::get_liked_track_ids(&state.ym_client, &token, uid)
            .await
            .map_err(|e| e.to_string())?;
        if ids.iter().any(|id| id == &track_id) {
            return Ok(());
        }
        if attempt < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }
    Err("Яндекс не подтвердил добавление трека в «Мне нравится»".into())
}

#[tauri::command]
async fn unlike_track(state: State<'_, AppState>, track_id: String) -> Result<(), String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    let uid = ensure_uid(&state, &token).await?;
    yandex::unlike_track(&state.ym_client, &token, uid, &track_id)
        .await
        .map_err(|e| e.to_string())?;
    for attempt in 0..3 {
        let ids = yandex::get_liked_track_ids(&state.ym_client, &token, uid)
            .await
            .map_err(|e| e.to_string())?;
        if !ids.iter().any(|id| id == &track_id) {
            return Ok(());
        }
        if attempt < 2 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    }
    Err("Яндекс не подтвердил удаление трека из «Мне нравится»".into())
}

#[tauri::command]
async fn get_liked_track_ids(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let token = state.settings.lock().unwrap().yandex_token.clone();
    if token.is_empty() {
        return Ok(vec![]);
    }
    let uid = ensure_uid(&state, &token).await?;
    yandex::get_liked_track_ids(&state.ym_client, &token, uid)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn download_cover(
    state: State<'_, AppState>,
    cover_url: String,
    file_stem: String,
) -> Result<String, String> {
    cover::download_cover_to_downloads(&state.ym_client, &cover_url, &file_stem)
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
async fn get_listening_stats(state: State<'_, AppState>) -> Result<ListeningStats, String> {
    Ok(state.db.get_listening_stats())
}

#[tauri::command]
async fn open_yandex_auth(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("yandex-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let auth_url: tauri::Url = "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d"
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
                            let _ = w.close();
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

#[tauri::command]
async fn logout_yandex(state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut s = state.settings.lock().unwrap();
        s.yandex_token.clear();
        state.db.save_settings(&s).map_err(|e| e.to_string())?;
    }
    *state.uid.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
async fn open_soundcloud_auth(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("soundcloud-auth") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let auth_url: tauri::Url = "https://soundcloud.com/signin"
        .parse()
        .map_err(|e| format!("{e}"))?;

    let proxy_str = state.settings.lock().unwrap().soundcloud_proxy.clone();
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
                    location.replace('https://volna.local/sc-callback?token=' + encodeURIComponent(tok) + '&client_id=' + encodeURIComponent(cid));
                }
            }
            setInterval(checkCookie, 300);
        })();
    "#;

    let mut builder = WebviewWindowBuilder::new(&app, "soundcloud-auth", WebviewUrl::External(auth_url))
        .title("Вход в SoundCloud")
        .inner_size(500.0, 700.0)
        .center()
        .initialization_script(init_script);

    if let Ok(proxy_url) = proxy_str.trim().parse::<tauri::Url>() {
        if !proxy_str.trim().is_empty() {
            builder = builder.proxy_url(proxy_url);
        }
    }

    builder
        .on_navigation(move |url| {
            if url.host_str() == Some("volna.local") {
                let mut found_token: Option<String> = None;
                let mut found_cid: String = String::new();
                for (k, v) in url.query_pairs() {
                    if k == "token" && !v.is_empty() {
                        found_token = Some(v.into_owned());
                    } else if k == "client_id" && !v.is_empty() {
                        found_cid = v.into_owned();
                    }
                }

                if let Some(token) = found_token {
                    if !handled.swap(true, Ordering::SeqCst) {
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
                                let _ = w.close();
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

    Ok(())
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
            *state.settings.lock().unwrap() = settings.clone();
            let _ = state.db.save_settings(&settings);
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
    soundcloud::get_liked_tracks(
        &sc_c,
        &settings.soundcloud_client_id,
        &settings.soundcloud_oauth_token,
        user_id,
    )
    .await
    .map_err(|e| e.to_string())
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

async fn ensure_uid(state: &State<'_, AppState>, token: &str) -> Result<i64, String> {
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

fn apply_global_hotkeys(app: &AppHandle, cfg: &HotkeysConfig) {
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
        let trimmed = shortcut.trim();
        if trimmed.is_empty() {
            continue;
        }
        let action_name = action.to_string();
        let _ = gs.on_shortcut(trimmed, move |app_h, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = app_h.emit("hotkey-action", action_name.clone());
            }
        });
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let db = Arc::new(Database::open().expect("Failed to open SQLite DB"));
            let settings = db.load_settings();
            let mut ym_headers = reqwest::header::HeaderMap::new();
            ym_headers.insert(
                "X-Yandex-Music-Client",
                reqwest::header::HeaderValue::from_static("YandexMusicAndroid/24023621"),
            );
            let ym_client = reqwest::Client::builder()
                .user_agent("Yandex-Music-API")
                .default_headers(ym_headers)
                .build()
                .expect("Failed to build YM HTTP client");
            let sc_client = soundcloud::build_soundcloud_client(&settings.soundcloud_proxy)
                .unwrap_or_else(|_| reqwest::Client::new());
            let fckcensor = Arc::new(FckCensorEngine::new(&db));
            let audio = AudioEngine::new(app.handle().clone(), db.clone(), settings.volume);

            // Background load FckCensor remote list
            let fc_clone = fckcensor.clone();
            let ym_clone = ym_client.clone();
            let sc_clone = sc_client.clone();
            tauri::async_runtime::spawn(async move {
                if fc_clone.refresh_remote(&ym_clone).await.is_err() {
                    let _ = fc_clone.refresh_remote(&sc_clone).await;
                }
            });

            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    if window_vibrancy::apply_mica(&window, Some(true)).is_err() {
                        let _ = window_vibrancy::apply_acrylic(&window, Some((14, 14, 22, 190)));
                    }
                }
            }

            let initial_hotkeys = settings.hotkeys.clone();
            let need_sc_cid = settings.soundcloud_client_id.is_empty();
            let sc_bg_client = sc_client.clone();

            app.manage(AppState {
                db,
                settings: Mutex::new(settings),
                ym_client,
                sc_client: Mutex::new(sc_client),
                fckcensor,
                audio,
                uid: Mutex::new(None),
                sc_user_id: Mutex::new(None),
            });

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

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            open_mini_player,
            set_mini_player_always_on_top,
            save_mini_player_position,
            verify_yandex_token,
            get_wave_tracks,
            get_landing,
            get_album_detail,
            get_recent_tracks,
            get_artist_detail,
            dislike_track,
            list_custom_playlists,
            create_custom_playlist,
            add_track_to_custom_playlist,
            remove_track_from_custom_playlist,
            delete_custom_playlist,
            get_liked_tracks,
            get_playlists,
            get_pinned_artists,
            get_playlist_tracks,
            search_all,
            play_track,
            audio_pause,
            audio_resume,
            audio_seek,
            audio_volume,
            get_lyrics,
            translate_lyric_line,
            like_track,
            unlike_track,
            get_liked_track_ids,
            download_cover,
            refresh_fckcensor_list,
            save_fckcensor_override,
            delete_fckcensor_override,
            list_fckcensor_overrides,
            get_listening_stats,
            discover_sc_client_id,
            open_yandex_auth,
            logout_yandex,
            open_soundcloud_auth,
            verify_soundcloud_token,
            logout_soundcloud,
            get_soundcloud_liked_tracks,
            load_external_drainwave,
            save_external_drainwave_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Volna");
}
