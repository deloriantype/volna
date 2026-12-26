use crate::models::{Artist, Playlist, Track, TrackSource};
use once_cell::sync::Lazy;
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const VK_API_BASE: &str = "https://api.vk.com/method";
const VK_API_VER: &str = "5.199";
pub const VK_WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

static VK_API_GATE: Lazy<Mutex<Option<Instant>>> = Lazy::new(|| Mutex::new(None));
static VK_HTTP_CLIENT: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .user_agent(VK_WEB_UA)
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
});

async fn vk_rate_gate() {
    let mut last = VK_API_GATE.lock().await;
    if let Some(prev) = *last {
        let elapsed = prev.elapsed();
        let min_gap = Duration::from_millis(1500);
        if elapsed < min_gap {
            tokio::time::sleep(min_gap - elapsed).await;
        }
    }
    *last = Some(Instant::now());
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
    vk_rate_gate().await;
    let resp = VK_HTTP_CLIENT
        .get(format!("{VK_API_BASE}/audio.search"))
        .header("User-Agent", VK_WEB_UA)
        .header("Accept", "*/*")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Origin", "https://vk.com")
        .header("Referer", "https://vk.com/")
        .header("Sec-Fetch-Site", "same-site")
        .header("Sec-Fetch-Mode", "cors")
        .query(&[
            ("access_token", tok),
            ("v", VK_API_VER),
            ("q", query.trim()),
            ("count", &limit.to_string()),
            ("auto_complete", "1"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(err) = json.pointer("/error/error_msg").and_then(|v| v.as_str()) {
        return Err(format!("VK API: {err}"));
    }
    let items = json
        .pointer("/response/items")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    Ok(parse_vk_items(items))
}

pub async fn get_liked_tracks(
    client: &reqwest::Client,
    token: &str,
    limit: usize,
) -> Result<Vec<Track>, String> {
    let tok = token.trim();
    if tok.is_empty() {
        return Ok(Vec::new());
    }
    let _ = client;
    let safe_limit = limit.min(400);
    let mut all: Vec<Track> = Vec::new();
    let mut offset: usize = 0;
    let page_size: usize = 100;

    while all.len() < safe_limit {
        let count = page_size.min(safe_limit - all.len());
        vk_rate_gate().await;
        let resp = VK_HTTP_CLIENT
            .get(format!("{VK_API_BASE}/audio.get"))
            .header("User-Agent", VK_WEB_UA)
            .header("Accept", "*/*")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .header("Origin", "https://vk.com")
            .header("Referer", "https://vk.com/")
            .header("Sec-Fetch-Site", "same-site")
            .header("Sec-Fetch-Mode", "cors")
            .query(&[
                ("access_token", tok),
                ("v", VK_API_VER),
                ("count", &count.to_string()),
                ("offset", &offset.to_string()),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(err_obj) = json.get("error") {
            let code = err_obj.get("error_code").and_then(|v| v.as_i64()).unwrap_or(0);
            let msg = err_obj.get("error_msg").and_then(|v| v.as_str()).unwrap_or("VK API error");
            if code == 5 {
                if msg.to_lowercase().contains("user is blocked") {
                    return Err("Аккаунт ВКонтакте временно заморожен защитой VK — разморозьте страницу на vk.com и войдите заново".to_string());
                }
                return Err(format!("VK_AUTH_EXPIRED:{msg}"));
            }
            if matches!(code, 14 | 29) {
                return Err("VK временно ограничил запросы — подождите немного и попробуйте снова.".to_string());
            }
            if !all.is_empty() {
                break;
            }
            return Err(format!("VK API: {msg}"));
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
        tokio::time::sleep(std::time::Duration::from_millis(1600)).await;
    }

    Ok(all)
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
    vk_rate_gate().await;
    let resp = VK_HTTP_CLIENT
        .get(format!("{VK_API_BASE}/audio.getPlaylists"))
        .header("User-Agent", VK_WEB_UA)
        .header("Accept", "*/*")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Origin", "https://vk.com")
        .header("Referer", "https://vk.com/")
        .header("Sec-Fetch-Site", "same-site")
        .header("Sec-Fetch-Mode", "cors")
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
        let code = err_obj.get("error_code").and_then(|v| v.as_i64()).unwrap_or(0);
        let msg = err_obj.get("error_msg").and_then(|v| v.as_str()).unwrap_or("VK API error");
        if code == 5 {
            if msg.to_lowercase().contains("user is blocked") {
                return Err("Аккаунт ВКонтакте временно заморожен защитой VK — разморозьте страницу на vk.com и войдите заново".to_string());
            }
            return Err(format!("VK_AUTH_EXPIRED:{msg}"));
        }
        return Err(format!("VK API: {msg}"));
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
        vk_rate_gate().await;
        let resp = VK_HTTP_CLIENT
            .get(format!("{VK_API_BASE}/audio.get"))
            .header("User-Agent", VK_WEB_UA)
            .header("Accept", "*/*")
            .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
            .header("Origin", "https://vk.com")
            .header("Referer", "https://vk.com/")
            .header("Sec-Fetch-Site", "same-site")
            .header("Sec-Fetch-Mode", "cors")
            .query(&params)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let json: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(err_obj) = json.get("error") {
            let code = err_obj.get("error_code").and_then(|v| v.as_i64()).unwrap_or(0);
            let msg = err_obj.get("error_msg").and_then(|v| v.as_str()).unwrap_or("VK API error");
            if code == 5 {
                if msg.to_lowercase().contains("user is blocked") {
                    return Err("Аккаунт ВКонтакте временно заморожен защитой VK — разморозьте страницу на vk.com и войдите заново".to_string());
                }
                return Err(format!("VK_AUTH_EXPIRED:{msg}"));
            }
            if matches!(code, 14 | 29) {
                return Err("VK временно ограничил запросы — подождите немного.".to_string());
            }
            if !all.is_empty() {
                break;
            }
            return Err(format!("VK API: {msg}"));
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
