use crate::models::{Artist, Track, TrackSource};
use serde_json::Value;

const VK_API_BASE: &str = "https://api.vk.com/method";
const VK_API_VER: &str = "5.131";
pub const VK_WEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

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
    client: &reqwest::Client,
    token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>, String> {
    let tok = token.trim();
    if tok.is_empty() || query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let resp = client
        .get(format!("{VK_API_BASE}/audio.search"))
        .header("User-Agent", VK_WEB_UA)
        .header("Origin", "https://vk.com")
        .header("Referer", "https://vk.com/")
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
    let safe_limit = limit.min(1000);
    let mut all: Vec<Track> = Vec::new();
    let mut offset: usize = 0;
    let page_size: usize = 200;

    while all.len() < safe_limit {
        let count = page_size.min(safe_limit - all.len());
        let resp = client
            .get(format!("{VK_API_BASE}/audio.get"))
            .header("User-Agent", VK_WEB_UA)
            .header("Origin", "https://vk.com")
            .header("Referer", "https://vk.com/")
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
            if matches!(code, 5 | 14 | 29) {
                return Err("Сессия VK требует перевхода — выйдите и войдите заново через VK Web.".to_string());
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
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    }

    Ok(all)
}
