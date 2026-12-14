use crate::models::{Album, Artist, ArtistDetail, SpotifyAccountInfo, Track, TrackSource};
use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::Value;
use std::time::Duration;

const SP_API: &str = "https://api.spotify.com/v1";
const API_TIMEOUT: Duration = Duration::from_secs(12);

/// Result of any OAuth token exchange / refresh.
#[derive(Debug, Clone)]
pub struct TokenBundle {
    pub access_token: String,
    pub refresh_token: Option<String>,
    /// Lifetime of the access token in seconds (as reported by Spotify).
    pub expires_in: u64,
}

pub fn build_spotify_client(proxy_url: &str, fallback_proxy: &str) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
        .connect_timeout(Duration::from_secs(8));

    let chosen = if !proxy_url.trim().is_empty() {
        proxy_url.trim()
    } else {
        fallback_proxy.trim()
    };

    if !chosen.is_empty() {
        let proxy = reqwest::Proxy::all(chosen)?;
        builder = builder.proxy(proxy);
    }

    Ok(builder.build()?)
}

/// Spotify error with HTTP status embedded in the message ("HTTP 401" etc.) so
/// callers can detect an expired token and retry after a refresh.
async fn api_error(label: &str, resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let short: String = body.chars().take(300).collect();
    anyhow!("Spotify API {label} HTTP {}: {}", status.as_u16(), short.trim())
}

fn parse_token_bundle(json: &Value) -> Result<TokenBundle> {
    let access = json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Spotify: в ответе нет access_token"))?;
    let refresh = json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let expires_in = json.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
    Ok(TokenBundle { access_token: access, refresh_token: refresh, expires_in })
}

/// Decodes the `exp` claim of a JWT access token (open.spotify.com web tokens are JWTs).
pub fn jwt_expiry(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let trimmed = payload.trim_end_matches('=');
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed).ok()?;
    let v: Value = serde_json::from_slice(&decoded).ok()?;
    v.get("exp").and_then(|e| e.as_i64())
}

/// Returns the web-player access token and its expiry (unix seconds, 0 if unknown).
pub async fn get_web_access_token(client: &reqwest::Client, sp_dc: &str) -> Result<(String, i64)> {
    let expires_at_of = |tok: &str| jwt_expiry(tok).unwrap_or(0);

    if !sp_dc.trim().is_empty() {
        if let Ok(resp) = client
            .get("https://open.spotify.com/")
            .timeout(API_TIMEOUT)
            .header("Cookie", format!("sp_dc={}", sp_dc.trim()))
            .send()
            .await
        {
            if let Ok(html) = resp.text().await {
                if let Some(tok) = extract_token_from_html(&html) {
                    if jwt_expiry(&tok).map(|e| e > chrono::Utc::now().timestamp() + 30).unwrap_or(true) {
                        return Ok((tok.clone(), expires_at_of(&tok)));
                    }
                }
            }
        }
    }

    let mut req = client
        .get("https://open.spotify.com/get_access_token?reason=transport&productType=web_player")
        .timeout(API_TIMEOUT)
        .header("Accept", "application/json")
        .header("App-Platform", "WebPlayer");

    if !sp_dc.trim().is_empty() {
        req = req.header("Cookie", format!("sp_dc={}", sp_dc.trim()));
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Spotify get_access_token HTTP {} (нужен рабочий прокси или ручной токен)",
            resp.status().as_u16()
        ));
    }
    let json: Value = resp.json().await?;
    let tok = json
        .get("accessToken")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Spotify не вернул accessToken (проверьте прокси или sp_dc)"))?;
    let exp = expires_at_of(&tok);
    Ok((tok, exp))
}

fn extract_token_from_html(html: &str) -> Option<String> {
    let marker = r#"id="session""#;
    let pos = html.find(marker)?;
    let after = &html[pos..];
    let gt = after.find('>')?;
    let end = after[gt + 1..].find("</script>")?;
    let json_str = &after[gt + 1..gt + 1 + end];
    let v: Value = serde_json::from_str(json_str).ok()?;
    let tok = v.get("accessToken")?.as_str()?.trim().to_string();
    if tok.is_empty() {
        None
    } else {
        Some(tok)
    }
}

pub async fn get_client_credentials_token(
    client: &reqwest::Client,
    client_id: &str,
    client_secret: &str,
) -> Result<TokenBundle> {
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return Err(anyhow!("Spotify client_id/secret empty"));
    }
    let creds = format!("{}:{}", client_id.trim(), client_secret.trim());
    let b64 = base64::engine::general_purpose::STANDARD.encode(creds.as_bytes());
    let resp = client
        .post("https://accounts.spotify.com/api/token")
        .timeout(API_TIMEOUT)
        .header("Authorization", format!("Basic {b64}"))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let short: String = body.chars().take(300).collect();
        return Err(anyhow!(
            "Spotify client_credentials HTTP {}: {}",
            status.as_u16(),
            short.trim()
        ));
    }
    let json: Value = resp.json().await?;
    parse_token_bundle(&json)
}

pub async fn exchange_pkce_code(
    client: &reqwest::Client,
    client_id: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<TokenBundle> {
    let resp = client
        .post("https://accounts.spotify.com/api/token")
        .timeout(API_TIMEOUT)
        .form(&[
            ("client_id", client_id.trim()),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let short: String = body.chars().take(400).collect();
        return Err(anyhow!("Spotify PKCE exchange HTTP {}: {}", status.as_u16(), short.trim()));
    }
    let json: Value = resp.json().await?;
    parse_token_bundle(&json)
}

pub async fn refresh_pkce_token(
    client: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<TokenBundle> {
    let resp = client
        .post("https://accounts.spotify.com/api/token")
        .timeout(API_TIMEOUT)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.trim()),
            ("client_id", client_id.trim()),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let short: String = body.chars().take(400).collect();
        return Err(anyhow!("Spotify refresh HTTP {}: {}", status.as_u16(), short.trim()));
    }
    let json: Value = resp.json().await?;
    // Spotify may rotate the refresh token; keep the old one if the response has none.
    let mut bundle = parse_token_bundle(&json)?;
    if bundle.refresh_token.is_none() {
        bundle.refresh_token = Some(refresh_token.trim().to_string());
    }
    Ok(bundle)
}

pub async fn get_track_canvas(
    client: &reqwest::Client,
    access_token: &str,
    track_id: &str,
) -> Option<String> {
    if access_token.trim().is_empty() {
        return None;
    }
    let clean_id = track_id.strip_prefix("sp:").unwrap_or(track_id);
    if clean_id.is_empty() || clean_id.chars().all(|c| c.is_ascii_digit()) {
        // Numeric IDs are Deezer fallback tracks, not Spotify base62 URIs
        return None;
    }
    let body = serde_json::json!({
        "variables": { "trackUri": format!("spotify:track:{clean_id}") },
        "operationName": "canvas",
        "extensions": {
            "persistedQuery": {
                "version": 1,
                "sha256Hash": "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a51"
            }
        }
    });
    let resp = client
        .post("https://api-partner.spotify.com/pathfinder/v1/query")
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .json(&body)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    find_mp4_url(&json)
}

fn find_mp4_url(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            if s.starts_with("http") && (s.contains(".mp4") || s.contains("canvaz.scdn.co")) {
                Some(s.clone())
            } else {
                None
            }
        }
        Value::Array(arr) => arr.iter().find_map(find_mp4_url),
        Value::Object(map) => {
            if let Some(u) = map.get("canvasUrl").or_else(|| map.get("url")).and_then(|x| x.as_str()) {
                if u.starts_with("http") && (u.contains(".mp4") || u.contains("canvaz.scdn.co")) {
                    return Some(u.to_string());
                }
            }
            map.values().find_map(find_mp4_url)
        }
        _ => None,
    }
}

pub async fn search_tracks_fallback(
    client: &reqwest::Client,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let resp = client
        .get("https://api.deezer.com/search")
        .timeout(API_TIMEOUT)
        .query(&[("q", query), ("limit", &limit.min(30).to_string())])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Fallback search HTTP {}", resp.status().as_u16()));
    }
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(arr) = json.get("data").and_then(|d| d.as_array()) {
        for item in arr {
            let Some(id) = item.get("id").and_then(|i| i.as_u64()) else { continue };
            let title = item.get("title").and_then(|t| t.as_str()).unwrap_or("Untitled").to_string();
            let art_id = item.get("artist").and_then(|a| a.get("id")).and_then(|i| i.as_u64()).map(|n| n.to_string()).unwrap_or_default();
            let art_name = item.get("artist").and_then(|a| a.get("name")).and_then(|n| n.as_str()).unwrap_or("Artist").to_string();
            let alb_id = item.get("album").and_then(|a| a.get("id")).and_then(|i| i.as_u64()).map(|n| format!("sp:{n}")).unwrap_or_default();
            let alb_title = item.get("album").and_then(|a| a.get("title")).and_then(|t| t.as_str()).unwrap_or("").to_string();
            let cover_url = item
                .get("album")
                .and_then(|a| a.get("cover_xl").or_else(|| a.get("cover_big")).or_else(|| a.get("cover_medium")))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string());
            let duration_ms = item.get("duration").and_then(|d| d.as_u64()).unwrap_or(0) * 1000;
            let explicit = item.get("explicit_lyrics").and_then(|e| e.as_bool()).unwrap_or(false);
            let preview = item.get("preview").and_then(|u| u.as_str()).map(|s| s.to_string());
            out.push(Track {
                id: format!("sp:{id}"),
                source: TrackSource::Spotify,
                title,
                version: None,
                artists: vec![Artist { id: art_id, name: art_name, cover_url: None }],
                album: if alb_title.is_empty() {
                    None
                } else {
                    Some(Album {
                        id: alb_id,
                        title: alb_title,
                        artist_name: None,
                        year: None,
                        release_date: None,
                        genre: None,
                        cover_url: cover_url.clone(),
                        label: None,
                    })
                },
                cover_url,
                duration_ms,
                explicit,
                available: true,
                bitrate: Some(320),
                codec: Some("mp3".to_string()),
                stream_url: preview,
                background_video_url: None,
                fckcensor_applied: false,
                slopless: None,
            });
        }
    }
    Ok(out)
}

pub async fn verify_token(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<SpotifyAccountInfo> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let resp = client
        .get(format!("{SP_API}/me"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error("GET /me", resp).await);
    }
    let json: Value = resp.json().await?;
    let id = json
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("Missing Spotify user id"))?
        .to_string();
    let display_name = json
        .get("display_name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&id)
        .to_string();
    let email = json
        .get("email")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let product = json
        .get("product")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let avatar_url = json
        .get("images")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Ok(SpotifyAccountInfo {
        id,
        display_name,
        email,
        avatar_url,
        product,
    })
}

pub async fn search_tracks(
    client: &reqwest::Client,
    access_token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let resp = client
        .get(format!("{SP_API}/search"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .query(&[
            ("q", query),
            ("type", "track"),
            // Spotify rejects limit > 10 for /search with HTTP 400 "Invalid limit".
            ("limit", &limit.clamp(1, 10).to_string()),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error("GET /search", resp).await);
    }
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = json
        .get("tracks")
        .and_then(|t| t.get("items"))
        .and_then(|i| i.as_array())
    {
        for item in items {
            if let Some(t) = parse_sp_track(item) {
                out.push(t);
            }
        }
    }
    Ok(out)
}

pub async fn get_liked_tracks(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<Vec<Track>> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let mut out = Vec::new();
    let mut url = format!("{SP_API}/me/tracks?limit=50&offset=0");
    // Spotify paginates liked songs: follow `next` for up to 4 pages (200 tracks).
    for _page in 0..4 {
        let resp = client
            .get(&url)
            .timeout(API_TIMEOUT)
            .bearer_auth(access_token.trim())
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(api_error("GET /me/tracks", resp).await);
        }
        let json: Value = resp.json().await?;
        if let Some(items) = json.get("items").and_then(|i| i.as_array()) {
            for item in items {
                if let Some(t_val) = item.get("track").or_else(|| Some(item)) {
                    if let Some(t) = parse_sp_track(t_val) {
                        out.push(t);
                    }
                }
            }
        }
        match json.get("next").and_then(|n| n.as_str()) {
            Some(next) if !next.is_empty() => url = next.to_string(),
            _ => break,
        }
    }
    Ok(out)
}

pub async fn like_track(
    client: &reqwest::Client,
    access_token: &str,
    raw_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let clean_id = raw_id.strip_prefix("sp:").unwrap_or(raw_id);
    let resp = client
        .put(format!("{SP_API}/me/tracks"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .query(&[("ids", clean_id)])
        .header("Content-Length", "0")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error("PUT /me/tracks", resp).await);
    }
    Ok(())
}

pub async fn unlike_track(
    client: &reqwest::Client,
    access_token: &str,
    raw_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let clean_id = raw_id.strip_prefix("sp:").unwrap_or(raw_id);
    let resp = client
        .delete(format!("{SP_API}/me/tracks"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .query(&[("ids", clean_id)])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error("DELETE /me/tracks", resp).await);
    }
    Ok(())
}

pub async fn get_artist_detail(
    client: &reqwest::Client,
    access_token: &str,
    artist_id: &str,
) -> Result<ArtistDetail> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let clean_id = artist_id.strip_prefix("sp:").unwrap_or(artist_id);
    let art_fut = client
        .get(format!("{SP_API}/artists/{clean_id}"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .send();
    let top_fut = client
        .get(format!("{SP_API}/artists/{clean_id}/top-tracks"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .query(&[("market", "US")])
        .send();
    let alb_fut = client
        .get(format!("{SP_API}/artists/{clean_id}/albums"))
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .query(&[("include_groups", "album,single"), ("limit", "20")])
        .send();

    let (art_r, top_r, alb_r) = tokio::join!(art_fut, top_fut, alb_fut);
    let art_resp = art_r?;
    if !art_resp.status().is_success() {
        return Err(api_error("GET /artists", art_resp).await);
    }
    let art_json: Value = art_resp.json().await?;
    let name = art_json
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("Spotify Artist")
        .to_string();
    let cover_url = pick_best_image(art_json.get("images"));
    let genres: Vec<String> = art_json
        .get("genres")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let followers = art_json
        .get("followers")
        .and_then(|f| f.get("total"))
        .and_then(|t| t.as_u64());

    let mut top_tracks = Vec::new();
    if let Ok(tr) = top_r {
        if tr.status().is_success() {
            if let Ok(tjson) = tr.json::<Value>().await {
                if let Some(arr) = tjson.get("tracks").and_then(|t| t.as_array()) {
                    for item in arr {
                        if let Some(t) = parse_sp_track(item) {
                            top_tracks.push(t);
                        }
                    }
                }
            }
        }
    }

    let mut albums = Vec::new();
    if let Ok(ar) = alb_r {
        if ar.status().is_success() {
            if let Ok(ajson) = ar.json::<Value>().await {
                if let Some(arr) = ajson.get("items").and_then(|i| i.as_array()) {
                    for item in arr {
                        if let Some(alb) = parse_sp_album(item) {
                            albums.push(alb);
                        }
                    }
                }
            }
        }
    }

    Ok(ArtistDetail {
        id: clean_id.to_string(),
        source: TrackSource::Spotify,
        name,
        cover_url,
        description: None,
        genres,
        followers,
        likes_count: None,
        albums_count: Some(albums.len() as u32),
        tracks_count: Some(top_tracks.len() as u32),
        top_tracks,
        albums,
    })
}

fn pick_best_image(images: Option<&Value>) -> Option<String> {
    images
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
}

fn parse_sp_album(v: &Value) -> Option<Album> {
    let id = v.get("id").and_then(|i| i.as_str())?.to_string();
    let title = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("Album")
        .to_string();
    let release_date = v
        .get("release_date")
        .and_then(|d| d.as_str())
        .map(|s| s.to_string());
    let year = release_date
        .as_deref()
        .and_then(|d| d.split('-').next())
        .and_then(|y| y.parse::<i32>().ok());
    let artist_name = v
        .get("artists")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|a| a.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string());
    let cover_url = pick_best_image(v.get("images"));
    Some(Album {
        id: format!("sp:{id}"),
        title,
        artist_name,
        year,
        release_date,
        genre: None,
        cover_url,
        label: None,
    })
}

pub fn parse_sp_track(v: &Value) -> Option<Track> {
    let raw_id = v.get("id").and_then(|i| i.as_str())?;
    let title = v
        .get("name")
        .and_then(|t| t.as_str())
        .unwrap_or("Untitled")
        .to_string();

    let artists: Vec<Artist> = v
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let id = a.get("id").and_then(|i| i.as_str()).unwrap_or("").to_string();
                    let name = a.get("name").and_then(|n| n.as_str())?.to_string();
                    Some(Artist {
                        id,
                        name,
                        cover_url: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let album = v.get("album").and_then(parse_sp_album);
    let cover_url = album.as_ref().and_then(|a| a.cover_url.clone());
    let duration_ms = v.get("duration_ms").and_then(|d| d.as_u64()).unwrap_or(0);
    let explicit = v.get("explicit").and_then(|e| e.as_bool()).unwrap_or(false);
    let preview_url = v
        .get("preview_url")
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());

    Some(Track {
        id: format!("sp:{raw_id}"),
        source: TrackSource::Spotify,
        title,
        version: None,
        artists,
        album,
        cover_url,
        duration_ms,
        explicit,
        available: true,
        bitrate: Some(320),
        codec: Some("mp3".to_string()),
        stream_url: preview_url,
        background_video_url: None,
        fckcensor_applied: false,
        slopless: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_expiry_reads_exp_claim() {
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(r#"{"exp":1893456000,"sub":"x"}"#);
        let tok = format!("eyJhbGciOiJub25lIn0.{payload}.sig");
        assert_eq!(jwt_expiry(&tok), Some(1893456000));
        assert_eq!(jwt_expiry("opaque-token"), None);
    }

    #[test]
    fn token_bundle_parses_refresh_and_expiry() {
        let v: Value = serde_json::from_str(
            r#"{"access_token":"a","refresh_token":"r","expires_in":3600}"#,
        )
        .unwrap();
        let b = parse_token_bundle(&v).unwrap();
        assert_eq!(b.access_token, "a");
        assert_eq!(b.refresh_token.as_deref(), Some("r"));
        assert_eq!(b.expires_in, 3600);
    }

    #[test]
    fn token_bundle_requires_access_token() {
        let v: Value = serde_json::from_str(r#"{"error":"invalid_client"}"#).unwrap();
        assert!(parse_token_bundle(&v).is_err());
    }
}
