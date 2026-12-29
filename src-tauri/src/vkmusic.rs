use crate::models::{Artist, Playlist, Track, TrackSource};
use once_cell::sync::Lazy;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const VK_API_BASE: &str = "https://api.vk.com/method";
const VK_API_VER: &str = "5.199";
pub const VK_WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const VK_API_UA: &str = "VKAndroidApp/8.49-18595 (Android 13; SDK 33; arm64-v8a; Pixel 7; ru; 2400x1080)";
const VK_COOLDOWN_SECS: u64 = 1800;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VkTracksPage {
    pub items: Vec<Track>,
    pub total: usize,
    pub next_offset: usize,
    pub has_more: bool,
}

static VK_API_GATE: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));
static VK_COOLDOWN_UNTIL: Lazy<std::sync::Mutex<Option<Instant>>> =
    Lazy::new(|| std::sync::Mutex::new(None));
static VK_COOLDOWN_REASON: Lazy<std::sync::Mutex<String>> =
    Lazy::new(|| std::sync::Mutex::new(String::new()));
static VK_HTTP_CLIENT: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .user_agent(VK_API_UA)
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

pub fn reset_vk_cooldown() {
    *VK_COOLDOWN_UNTIL.lock().unwrap() = None;
    VK_COOLDOWN_REASON.lock().unwrap().clear();
}

pub fn is_vk_cooldown_active() -> Option<String> {
    let mut until_g = VK_COOLDOWN_UNTIL.lock().unwrap();
    if let Some(until) = *until_g {
        if Instant::now() < until {
            let mins = (until - Instant::now()).as_secs().div_ceil(60).max(1);
            let reason = VK_COOLDOWN_REASON.lock().unwrap().clone();
            return Some(if reason.is_empty() {
                format!("Защита VK активна — пауза ещё ~{mins} мин., чтобы не заморозить аккаунт.")
            } else {
                format!("{reason} (пауза ~{mins} мин.)")
            });
        }
        *until_g = None;
        VK_COOLDOWN_REASON.lock().unwrap().clear();
    }
    None
}

fn trip_vk_cooldown(reason: &str) {
    *VK_COOLDOWN_UNTIL.lock().unwrap() = Some(Instant::now() + Duration::from_secs(VK_COOLDOWN_SECS));
    *VK_COOLDOWN_REASON.lock().unwrap() = reason.to_string();
}

fn handle_vk_error(err_obj: &Value) -> String {
    let code = err_obj.get("error_code").and_then(|v| v.as_i64()).unwrap_or(0);
    let msg = err_obj
        .get("error_msg")
        .and_then(|v| v.as_str())
        .unwrap_or("VK API error");
    match code {
        5 => {
            if msg.to_lowercase().contains("user is blocked") {
                let text = "Аккаунт ВКонтакте временно заморожен защитой VK — разморозьте страницу на vk.com и войдите заново".to_string();
                trip_vk_cooldown(&text);
                text
            } else {
                trip_vk_cooldown("Сессия VK истекла или отклонена — войдите заново");
                format!("VK_AUTH_EXPIRED:{msg}")
            }
        }
        6 | 29 => {
            let text = "VK ограничил частоту запросов — запросы приостановлены для защиты аккаунта.".to_string();
            trip_vk_cooldown(&text);
            text
        }
        14 => {
            let text = "VK запросил капчу — запросы приостановлены для защиты аккаунта.".to_string();
            trip_vk_cooldown(&text);
            text
        }
        17 => {
            let text = "VK требует подтверждение безопасности — откройте vk.com и повторите вход позже.".to_string();
            trip_vk_cooldown(&text);
            text
        }
        _ => format!("VK API: {msg}"),
    }
}

async fn vk_rate_gate() -> Result<(), String> {
    if let Some(reason) = is_vk_cooldown_active() {
        return Err(reason);
    }
    let mut last = VK_API_GATE.lock().await;
    if let Some(prev) = *last {
        let elapsed = prev.elapsed();
        let jitter_ms = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_millis() as u64)
            .unwrap_or(0)
            % 601)
            + 300;
        let min_gap = Duration::from_millis(2500 + jitter_ms);
        if elapsed < min_gap {
            tokio::time::sleep(min_gap - elapsed).await;
        }
    }
    if let Some(reason) = is_vk_cooldown_active() {
        return Err(reason);
    }
    *last = Some(Instant::now());
    Ok(())
}

fn parse_vk_items(items: &[Value]) -> Vec<Track> {
    let mut out = Vec::new();
    for item in items {
        let id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let owner_id = item.get("owner_id").and_then(|v| v.as_i64()).unwrap_or(0);
        if id == 0 {
            continue;
        }
        let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
        let artist_name = item.get("artist").and_then(|v| v.as_str()).unwrap_or("VK Музыка").to_string();
        let duration_sec = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
        let stream_url = item
            .get("url")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let cover_url = item
            .pointer("/album/thumb/photo_600")
            .or_else(|| item.pointer("/album/thumb/photo_300"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        out.push(Track {
            id: format!("vk:{owner_id}_{id}"),
            source: TrackSource::Vk,
            title,
            version: None,
            artists: vec![Artist {
                id: format!("vk:{owner_id}"),
                name: artist_name,
                cover_url: None,
            }],
            album: None,
            cover_url,
            duration_ms: duration_sec * 1000,
            explicit: false,
            available: stream_url.is_some(),
            bitrate: Some(320),
            codec: Some("mp3".to_string()),
            stream_url,
            background_video_url: None,
            share_url: Some(format!("https://vk.com/audio{owner_id}_{id}")),
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        });
    }
    out
}

pub async fn search_tracks(
    _client: &reqwest::Client,
    token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>, String> {
    let tok = token.trim();
    if tok.is_empty() || query.trim().is_empty() {
        return Ok(Vec::new());
    }
    vk_rate_gate().await?;
    let resp = VK_HTTP_CLIENT
        .get(format!("{VK_API_BASE}/audio.search"))
        .header("User-Agent", VK_API_UA)
        .header("Accept", "application/json")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .query(&[
            ("access_token", tok),
            ("v", VK_API_VER),
            ("q", query.trim()),
            ("count", &limit.min(50).to_string()),
            ("auto_complete", "1"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(err_obj) = json.get("error") {
        return Err(handle_vk_error(err_obj));
    }
    let items = json
        .pointer("/response/items")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    Ok(parse_vk_items(items))
}

/// Загружает ровно ОДНУ страницу аудиозаписей VK (максимум 200 треков за запрос).
/// Никогда не делает автоматических циклов пагинации, чтобы не вызывать заморозку аккаунта.
pub async fn get_liked_tracks_page(
    token: &str,
    offset: usize,
    count: usize,
) -> Result<VkTracksPage, String> {
    let tok = token.trim();
    if tok.is_empty() {
        return Ok(VkTracksPage {
            items: Vec::new(),
            total: 0,
            next_offset: offset,
            has_more: false,
        });
    }
    let safe_count = count.clamp(1, 200);
    vk_rate_gate().await?;
    let resp = VK_HTTP_CLIENT
        .get(format!("{VK_API_BASE}/audio.get"))
        .header("User-Agent", VK_API_UA)
        .header("Accept", "application/json")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .query(&[
            ("access_token", tok),
            ("v", VK_API_VER),
            ("count", &safe_count.to_string()),
            ("offset", &offset.to_string()),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(err_obj) = json.get("error") {
        return Err(handle_vk_error(err_obj));
    }
    let raw_items = json
        .pointer("/response/items")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let fetched_raw = raw_items.len();
    let total = json
        .pointer("/response/count")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .unwrap_or(offset + fetched_raw);
    let next_offset = offset + fetched_raw;
    let has_more = fetched_raw > 0 && next_offset < total;
    Ok(VkTracksPage {
        items: parse_vk_items(raw_items),
        total,
        next_offset,
        has_more,
    })
}

pub async fn get_liked_tracks(
    _client: &reqwest::Client,
    token: &str,
    limit: usize,
) -> Result<Vec<Track>, String> {
    let page = get_liked_tracks_page(token, 0, limit.clamp(1, 200)).await?;
    Ok(page.items)
}

pub async fn get_playlists(
    client: &reqwest::Client,
    token: &str,
) -> Result<Vec<Playlist>, String> {
    let _ = client;
    let tok = token.trim();
    if tok.is_empty() {
        return Ok(Vec::new());
    }
    vk_rate_gate().await?;
    let resp = VK_HTTP_CLIENT
        .get(format!("{VK_API_BASE}/audio.getPlaylists"))
        .header("User-Agent", VK_API_UA)
        .header("Accept", "application/json")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .query(&[
            ("access_token", tok),
            ("v", VK_API_VER),
            ("count", "100"),
            ("extended", "1"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(err_obj) = json.get("error") {
        return Err(handle_vk_error(err_obj));
    }
    let items = json
        .pointer("/response/items")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in items {
        let id = item.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
        let owner_id = item.get("owner_id").and_then(|v| v.as_i64()).unwrap_or(0);
        if id == 0 {
            continue;
        }
        let access_key = item
            .get("access_key")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        let full_id = if access_key.is_empty() {
            format!("{owner_id}_{id}")
        } else {
            format!("{owner_id}_{id}_{access_key}")
        };
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Плейлист VK")
            .to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let track_count = item.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let cover_url = item
            .pointer("/photo/photo_600")
            .or_else(|| item.pointer("/photo/photo_300"))
            .or_else(|| item.pointer("/thumbs/0/photo_600"))
            .or_else(|| item.pointer("/thumbs/0/photo_300"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        out.push(Playlist {
            id: full_id,
            kind: Some(id),
            uid: Some(owner_id),
            source: TrackSource::Vk,
            title,
            description,
            track_count,
            cover_url,
        });
    }
    Ok(out)
}

pub async fn get_playlist_tracks(
    _client: &reqwest::Client,
    token: &str,
    playlist_id: &str,
) -> Result<Vec<Track>, String> {
    let tok = token.trim();
    if tok.is_empty() {
        return Err("Войдите в VK Музыку для загрузки плейлиста".into());
    }
    let clean = playlist_id.trim();
    let parts: Vec<&str> = clean.split('_').collect();
    if parts.len() < 2 {
        return Err("Некорректный ID плейлиста VK".into());
    }
    let owner_id = parts[0];
    let album_id = parts[1];
    let access_key = parts.get(2).copied().unwrap_or("");

    let safe_limit: usize = 2000;
    let mut all: Vec<Track> = Vec::new();
    let mut offset: usize = 0;
    let page_size: usize = 200;

    while all.len() < safe_limit {
        let count = page_size.min(safe_limit - all.len());
        let count_s = count.to_string();
        let offset_s = offset.to_string();
        let mut params: Vec<(&str, &str)> = vec![
            ("access_token", tok),
            ("v", VK_API_VER),
            ("owner_id", owner_id),
            ("album_id", album_id),
            ("count", &count_s),
            ("offset", &offset_s),
        ];
        if !access_key.is_empty() {
            params.push(("access_key", access_key));
        }
        vk_rate_gate().await?;
        let resp = VK_HTTP_CLIENT
            .get(format!("{VK_API_BASE}/audio.get"))
            .header("User-Agent", VK_API_UA)
            .header("Accept", "application/json")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .query(&params)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(err_obj) = json.get("error") {
            let text = handle_vk_error(err_obj);
            let code = err_obj.get("error_code").and_then(|v| v.as_i64()).unwrap_or(0);
            if !all.is_empty() && !matches!(code, 5 | 6 | 14 | 17 | 29) {
                break;
            }
            return Err(text);
        }
        let total = json
            .pointer("/response/count")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize);
        let items = json
            .pointer("/response/items")
            .and_then(|v| v.as_array())
            .map(|a| a.as_slice())
            .unwrap_or(&[]);
        if items.is_empty() {
            break;
        }
        let fetched_raw = items.len();
        all.extend(parse_vk_items(items));
        offset += fetched_raw;
        if let Some(t) = total {
            if offset >= t {
                break;
            }
        }
        if fetched_raw < count || all.len() >= safe_limit {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(850)).await;
    }

    Ok(all)
}
