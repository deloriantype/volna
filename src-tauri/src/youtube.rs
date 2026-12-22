//! Lightweight YouTube InnerTube audio fallback for Spotify tracks that are
//! missing on Yandex Music and SoundCloud. Pure reqwest + serde_json, zero
//! external binaries.

use crate::models::{Artist, Track, TrackSource};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::time::Duration;

const YT_SEARCH_URL: &str = "https://www.youtube.com/youtubei/v1/search?prettyPrint=false";
const YT_PLAYER_URL: &str = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false";
const YT_TIMEOUT: Duration = Duration::from_secs(12);

pub fn parse_yt_duration_ms(text: &str) -> u64 {
    let parts: Vec<u64> = text
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    let secs = match parts.as_slice() {
        [m, s] => m * 60 + s,
        [h, m, s] => h * 3600 + m * 60 + s,
        [s] => *s,
        _ => 0,
    };
    secs * 1000
}

fn extract_text(val: Option<&Value>) -> String {
    let Some(v) = val else { return String::new() };
    if let Some(s) = v.get("simpleText").and_then(|x| x.as_str()) {
        return s.trim().to_string();
    }
    if let Some(runs) = v.get("runs").and_then(|x| x.as_array()) {
        return runs
            .iter()
            .filter_map(|r| r.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("")
            .trim()
            .to_string();
    }
    String::new()
}

fn collect_video_renderers(val: &Value, out: &mut Vec<Track>) {
    if out.len() >= 12 {
        return;
    }
    match val {
        Value::Object(map) => {
            if let Some(vr) = map.get("videoRenderer") {
                if let Some(vid) = vr.get("videoId").and_then(|v| v.as_str()) {
                    let title = extract_text(vr.get("title"));
                    let author = extract_text(
                        vr.get("ownerText")
                            .or_else(|| vr.get("longBylineText"))
                            .or_else(|| vr.get("shortBylineText")),
                    );
                    let dur_text = extract_text(vr.get("lengthText"));
                    let duration_ms = parse_yt_duration_ms(&dur_text);
                    if !vid.is_empty() && !title.is_empty() && duration_ms >= 30_000 {
                        let clean_author = author
                            .strip_suffix(" - Topic")
                            .unwrap_or(&author)
                            .trim()
                            .to_string();
                        out.push(Track {
                            id: format!("yt:{vid}"),
                            source: TrackSource::Soundcloud,
                            title,
                            version: None,
                            artists: vec![Artist {
                                id: String::new(),
                                name: clean_author,
                                cover_url: None,
                            }],
                            album: None,
                            cover_url: None,
                            duration_ms,
                            explicit: false,
                            available: true,
                            bitrate: None,
                            codec: Some("m4a".to_string()),
                            stream_url: None,
                            background_video_url: None,
                            share_url: None,
                            fckcensor_applied: false,
                            slopless: None,
                        });
                    }
                }
                return;
            }
            for v in map.values() {
                collect_video_renderers(v, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_video_renderers(v, out);
            }
        }
        _ => {}
    }
}

pub async fn search_tracks(client: &reqwest::Client, query: &str) -> Result<Vec<Track>> {
    let ql = query.to_ascii_lowercase();
    let final_query = if ql.contains("audio") || ql.contains("topic") {
        query.to_string()
    } else {
        format!("{query} audio")
    };
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": "2.20250201.00.00",
                "hl": "en",
                "gl": "US"
            }
        },
        "query": final_query
    });

    let resp = client
        .post(YT_SEARCH_URL)
        .timeout(YT_TIMEOUT)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .header("Origin", "https://www.youtube.com")
        .header("Referer", "https://www.youtube.com/")
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(anyhow!("YouTube search HTTP {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    collect_video_renderers(&json, &mut tracks);
    Ok(tracks)
}

async fn resolve_player_stream(
    client: &reqwest::Client,
    video_id: &str,
    client_name: &str,
    client_version: &str,
    ua: &str,
) -> Result<(String, String)> {
    let body = json!({
        "videoId": video_id,
        "context": {
            "client": {
                "clientName": client_name,
                "clientVersion": client_version,
                "hl": "en",
                "gl": "US"
            }
        },
        "contentCheckOk": true,
        "racyCheckOk": true
    });

    let resp = client
        .post(YT_PLAYER_URL)
        .timeout(YT_TIMEOUT)
        .header("User-Agent", ua)
        .json(&body)
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(anyhow!("YouTube player HTTP {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(|f| f.as_array())
        .ok_or_else(|| anyhow!("No adaptiveFormats in YouTube player response"))?;

    let mut best_m4a: Option<(u64, String)> = None;
    for fmt in formats {
        let mime = fmt.get("mimeType").and_then(|m| m.as_str()).unwrap_or("");
        let Some(url) = fmt.get("url").and_then(|u| u.as_str()) else {
            continue;
        };
        if url.is_empty() {
            continue;
        }
        let bitrate = fmt.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0);
        if mime.starts_with("audio/mp4") {
            if best_m4a.as_ref().map_or(true, |(b, _)| bitrate > *b) {
                best_m4a = Some((bitrate, url.to_string()));
            }
        }
    }

    if let Some((_, url)) = best_m4a {
        return Ok((url, "m4a".to_string()));
    }
    Err(anyhow!("No direct audio/mp4 stream found for {video_id}"))
}

pub async fn fetch_audio_bytes(
    client: &reqwest::Client,
    track_id: &str,
) -> Result<(Vec<u8>, String)> {
    let video_id = track_id.strip_prefix("yt:").unwrap_or(track_id);
    if video_id.is_empty() {
        return Err(anyhow!("Empty YouTube video_id"));
    }

    let profiles = [
        (
            "ANDROID_VR",
            "1.60.19",
            "com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        ),
        (
            "IOS",
            "20.10.4",
            "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        ),
    ];

    let mut last_err = anyhow!("YouTube stream resolution failed");
    for (cname, cver, ua) in profiles {
        match resolve_player_stream(client, video_id, cname, cver, ua).await {
            Ok((url, codec)) => {
                if let Ok(resp) = client
                    .get(&url)
                    .timeout(Duration::from_secs(30))
                    .header("User-Agent", ua)
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(bytes) = resp.bytes().await {
                            if bytes.len() > 16_384 {
                                return Ok((bytes.to_vec(), codec));
                            }
                        }
                    }
                }
            }
            Err(e) => last_err = e,
        }
    }

    Err(last_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_youtube_durations() {
        assert_eq!(parse_yt_duration_ms("2:45"), 165_000);
        assert_eq!(parse_yt_duration_ms("1:02:03"), 3_723_000);
        assert_eq!(parse_yt_duration_ms("invalid"), 0);
    }
}
