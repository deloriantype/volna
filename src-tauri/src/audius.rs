use crate::models::{Artist, Track, TrackSource};
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::time::Duration;

const AUDIUS_API: &str = "https://api.audius.co/v1";
const AUDIUS_TIMEOUT: Duration = Duration::from_secs(12);

pub fn parse_search_response(json: &Value) -> Vec<Track> {
    let mut out = Vec::new();
    let Some(items) = json.get("data").and_then(|d| d.as_array()) else {
        return out;
    };
    for item in items {
        let Some(id) = item.get("id").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let title = item
            .get("title")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled")
            .to_string();
        let artist_name = item
            .pointer("/user/name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Artist")
            .to_string();
        let artist_id = item
            .pointer("/user/id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let duration_ms = item
            .get("duration")
            .and_then(|x| x.as_u64())
            .unwrap_or(0)
            * 1000;
        let cover_url = item
            .pointer("/artwork/1000x1000")
            .or_else(|| item.pointer("/artwork/480x480"))
            .or_else(|| item.pointer("/artwork/150x150"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        let share_url = item
            .get("permalink")
            .and_then(|x| x.as_str())
            .map(|p| {
                if p.starts_with("http") {
                    p.to_string()
                } else {
                    format!("https://audius.co{p}")
                }
            });

        out.push(Track {
            id: format!("aud:{id}"),
            source: TrackSource::Soundcloud,
            title,
            version: None,
            artists: vec![Artist {
                id: artist_id,
                name: artist_name,
                cover_url: None,
            }],
            album: None,
            cover_url,
            duration_ms,
            explicit: false,
            available: true,
            bitrate: Some(320),
            codec: Some("mp3".to_string()),
            stream_url: Some(format!("{AUDIUS_API}/tracks/{id}/stream?app_name=volna")),
            background_video_url: None,
            share_url,
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        });
    }
    out
}

pub async fn search_tracks(client: &reqwest::Client, query: &str) -> Result<Vec<Track>> {
    let resp = client
        .get(format!("{AUDIUS_API}/tracks/search"))
        .query(&[("query", query), ("app_name", "volna")])
        .timeout(AUDIUS_TIMEOUT)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Audius search HTTP {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    Ok(parse_search_response(&json))
}

pub async fn fetch_audio_bytes(client: &reqwest::Client, track_id: &str) -> Result<(Vec<u8>, String)> {
    let raw_id = track_id.strip_prefix("aud:").unwrap_or(track_id).trim();
    if raw_id.is_empty() {
        return Err(anyhow!("Empty Audius track ID"));
    }
    let resp = client
        .get(format!("{AUDIUS_API}/tracks/{raw_id}/stream"))
        .query(&[("app_name", "volna")])
        .timeout(Duration::from_secs(30))
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Audius stream HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await?.to_vec();
    if bytes.len() <= 16_384 {
        return Err(anyhow!("Audius stream too small: {} bytes", bytes.len()));
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]).trim_start().to_ascii_lowercase();
    if head.starts_with("<!doctype") || head.starts_with("<html") || head.starts_with("{\"error") {
        return Err(anyhow!("Audius returned non-audio payload"));
    }
    Ok((bytes, "mp3".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_audius_search_response() {
        let json: Value = serde_json::from_str(
            r#"{
              "data": [
                {
                  "id": "G0wyE",
                  "title": "Kliptown Empyrean",
                  "duration": 226,
                  "permalink": "/skrillex/kliptown-empyrean",
                  "user": { "id": "u1", "name": "Skrillex" },
                  "artwork": { "480x480": "https://cdn.audius.co/480.jpg" }
                }
              ]
            }"#,
        )
        .unwrap();
        let tracks = parse_search_response(&json);
        assert_eq!(tracks.len(), 1);
        let t = &tracks[0];
        assert_eq!(t.id, "aud:G0wyE");
        assert_eq!(t.title, "Kliptown Empyrean");
        assert_eq!(t.artists[0].name, "Skrillex");
        assert_eq!(t.duration_ms, 226_000);
        assert_eq!(t.cover_url.as_deref(), Some("https://cdn.audius.co/480.jpg"));
    }
}
