use crate::models::{Album, Artist, Track, TrackSource};
use serde_json::{json, Value};

const INNERTUBE_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const INNERTUBE_PLAYER_URL: &str = "https://music.youtube.com/youtubei/v1/player?prettyPrint=false";

fn parse_duration_ms(s: &str) -> u64 {
    let parts: Vec<u64> = s.trim().split(':').filter_map(|p| p.parse::<u64>().ok()).collect();
    match parts.as_slice() {
        [m, sec] => (m * 60 + sec) * 1000,
        [h, m, sec] => (h * 3600 + m * 60 + sec) * 1000,
        _ => 0,
    }
}

fn collect_renderers<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            if let Some(r) = map.get("musicResponsiveListItemRenderer") {
                out.push(r);
            }
            for val in map.values() {
                collect_renderers(val, out);
            }
        }
        Value::Array(arr) => {
            for val in arr {
                collect_renderers(val, out);
            }
        }
        _ => {}
    }
}

pub async fn search_tracks(
    client: &reqwest::Client,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let body = json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": "1.20241118.01.00",
                "hl": "ru",
                "gl": "RU"
            }
        },
        "query": q,
        "params": "EgWKAQIIAWoMEAMQBBAJEAoQBRAV"
    });

    let resp = client
        .post(INNERTUBE_SEARCH_URL)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .header("Origin", "https://music.youtube.com")
        .header("Referer", "https://music.youtube.com/")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Err(format!("YouTube Music HTTP {}", resp.status().as_u16()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    let mut renderers = Vec::new();
    collect_renderers(&json, &mut renderers);

    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for r in renderers {
        if tracks.len() >= limit {
            break;
        }
        let video_id = r
            .pointer("/playlistItemData/videoId")
            .and_then(|v| v.as_str())
            .or_else(|| {
                r.pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                    .and_then(|v| v.as_str())
            });
        let Some(vid) = video_id.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        if !seen.insert(vid.to_string()) {
            continue;
        }

        let cols = r.get("flexColumns").and_then(|v| v.as_array());
        let title = cols
            .and_then(|c| c.first())
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();

        let mut artist_names = Vec::new();
        let mut duration_ms = 0u64;
        if let Some(runs) = cols
            .and_then(|c| c.get(1))
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs"))
            .and_then(|v| v.as_array())
        {
            for run in runs {
                let txt = run.get("text").and_then(|v| v.as_str()).unwrap_or("").trim();
                if txt.is_empty() || txt == "•" || txt == "," || txt == "&" || txt == "Песня" || txt == "Song" {
                    continue;
                }
                if txt.contains(':') && txt.chars().all(|ch| ch.is_ascii_digit() || ch == ':') {
                    duration_ms = parse_duration_ms(txt);
                } else if artist_names.is_empty()
                    || run.pointer("/navigationEndpoint/browseEndpoint").is_some()
                {
                    artist_names.push(txt.to_string());
                }
            }
        }
        if artist_names.is_empty() {
            artist_names.push("YouTube Music".to_string());
        }
        let artists = artist_names
            .into_iter()
            .enumerate()
            .map(|(idx, name)| Artist {
                id: format!("yt:{vid}:{idx}"),
                name,
                cover_url: None,
            })
            .collect();

        let cover_url = r
            .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.last())
            .and_then(|t| t.get("url"))
            .and_then(|u| u.as_str())
            .map(|s| s.to_string())
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")));

        tracks.push(Track {
            id: format!("yt:{vid}"),
            source: TrackSource::Youtube,
            title,
            version: None,
            artists,
            album: Some(Album {
                id: format!("yt:{vid}"),
                title: "YouTube Music".to_string(),
                artist_name: None,
                year: None,
                release_date: None,
                genre: None,
                cover_url: cover_url.clone(),
                label: None,
            }),
            cover_url,
            duration_ms,
            explicit: false,
            available: true,
            bitrate: Some(128),
            codec: Some("aac".to_string()),
            stream_url: None,
            background_video_url: None,
            share_url: Some(format!("https://music.youtube.com/watch?v={vid}")),
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        });
    }
    Ok(tracks)
}

pub async fn resolve_stream_url(
    client: &reqwest::Client,
    video_id: &str,
) -> Result<String, String> {
    let vid = video_id.strip_prefix("yt:").unwrap_or(video_id).trim();
    if vid.is_empty() {
        return Err("Empty YouTube videoId".to_string());
    }
    let body = json!({
        "context": {
            "client": {
                "clientName": "ANDROID_MUSIC",
                "clientVersion": "6.42.52",
                "androidSdkVersion": 34,
                "hl": "ru",
                "gl": "RU"
            }
        },
        "videoId": vid,
        "contentCheckOk": true,
        "racyCheckOk": true
    });
    let resp = client
        .post(INNERTUBE_PLAYER_URL)
        .header("User-Agent", "com.google.android.apps.youtube.music/6.42.52 (Linux; U; Android 14) gzip")
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("YT player HTTP {}", resp.status().as_u16()));
    }
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    let mut candidates: Vec<(u64, String)> = Vec::new();
    if let Some(arr) = json.pointer("/streamingData/adaptiveFormats").and_then(|v| v.as_array()) {
        for fmt in arr {
            let mime = fmt.get("mimeType").and_then(|v| v.as_str()).unwrap_or("");
            if !mime.starts_with("audio/") {
                continue;
            }
            if let Some(url) = fmt.get("url").and_then(|v| v.as_str()) {
                let bitrate = fmt.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
                let boost = if mime.contains("audio/mp4") { 1_000_000 } else { 0 };
                candidates.push((bitrate + boost, url.to_string()));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates
        .into_iter()
        .next()
        .map(|(_, u)| u)
        .ok_or_else(|| "YouTube Music: прямой аудиопоток не найден".to_string())
}
