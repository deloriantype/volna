use crate::db::Database;
use crate::models::SloplessResult;
use serde::Deserialize;
use std::sync::Arc;

const SLOPLESS_API: &str = "https://slopless.art/api";
const CACHE_TTL_SECS: i64 = 3600;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiTrackResp {
    score: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiArtistResp {
    ai_tracks: Option<i32>,
    total_tracks: Option<i32>,
}

pub async fn check_track(
    client: &reqwest::Client,
    db: &Arc<Database>,
    track_id: &str,
    artist_ids: &[String],
    artist_threshold_percent: i32,
) -> Option<SloplessResult> {
    let cache_key = format!("track:{track_id}");
    if let Some(cached) = db.get_slopless_cache(&cache_key, CACHE_TTL_SECS) {
        if let Ok(parsed) = serde_json::from_str::<SloplessResult>(&cached) {
            return Some(parsed);
        }
    }

    // 1. Check track score directly
    let url = format!("{SLOPLESS_API}/track/{track_id}");
    if let Ok(resp) = client.get(&url).send().await {
        if resp.status().is_success() {
            if let Ok(data) = resp.json::<ApiTrackResp>().await {
                if let Some(score) = data.score {
                    let is_ai = score > 0.5;
                    let result = SloplessResult {
                        is_ai,
                        score: (score * 100.0).round() as i32,
                        ai_tracks: None,
                        total_tracks: None,
                        percent: None,
                    };
                    if let Ok(json) = serde_json::to_string(&result) {
                        db.set_slopless_cache(&cache_key, &json);
                    }
                    if is_ai {
                        return Some(result);
                    }
                }
            }
        }
    }

    // 2. Fallback check artist ratio
    for artist_id in artist_ids {
        // Порог входит в ключ кэша: иначе после смены порога до часа
        // возвращается результат, посчитанный по старому значению.
        let a_key = format!("artist:{artist_id}:{artist_threshold_percent}");
        if let Some(cached) = db.get_slopless_cache(&a_key, CACHE_TTL_SECS) {
            if let Ok(parsed) = serde_json::from_str::<SloplessResult>(&cached) {
                if parsed.is_ai {
                    return Some(parsed);
                }
                continue;
            }
        }

        let a_url = format!("{SLOPLESS_API}/artist/{artist_id}");
        if let Ok(resp) = client.get(&a_url).send().await {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<ApiArtistResp>().await {
                    let ai = data.ai_tracks.unwrap_or(0);
                    let total = data.total_tracks.unwrap_or(0);
                    let pct = if total > 0 {
                        ((ai as f64 / total as f64) * 100.0).round() as i32
                    } else {
                        0
                    };
                    let is_ai = total > 0 && pct >= artist_threshold_percent;
                    let result = SloplessResult {
                        is_ai,
                        score: pct,
                        ai_tracks: Some(ai),
                        total_tracks: Some(total),
                        percent: Some(pct),
                    };
                    if let Ok(json) = serde_json::to_string(&result) {
                        db.set_slopless_cache(&a_key, &json);
                    }
                    if is_ai {
                        return Some(result);
                    }
                }
            }
        }
    }

    None
}
