use crate::models::{Album, Artist, ArtistDetail, SpotifyAccountInfo, Track, TrackSource};
use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::Value;

const SP_API: &str = "https://api.spotify.com/v1";

pub fn build_spotify_client(proxy_url: &str, fallback_proxy: &str) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");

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

pub async fn get_web_access_token(client: &reqwest::Client, sp_dc: &str) -> Result<String> {
    if !sp_dc.trim().is_empty() {
        if let Ok(resp) = client
            .get("https://open.spotify.com/")
            .header("Cookie", format!("sp_dc={}", sp_dc.trim()))
            .send()
            .await
        {
            if let Ok(html) = resp.text().await {
                if let Some(tok) = extract_token_from_html(&html) {
                    return Ok(tok);
                }
            }
        }
    }

    let mut req = client
        .get("https://open.spotify.com/get_access_token?reason=transport&productType=web_player")
        .header("Accept", "application/json")
        .header("App-Platform", "WebPlayer");

    if !sp_dc.trim().is_empty() {
        req = req.header("Cookie", format!("sp_dc={}", sp_dc.trim()));
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify get_access_token status {} (нужен рабочий прокси или ручной токен)", resp.status()));
    }
    let json: Value = resp.json().await?;
    let tok = json
        .get("accessToken")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Spotify не вернул accessToken (проверьте прокси или sp_dc)"))?;
    Ok(tok)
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
) -> Result<String> {
    if client_id.trim().is_empty() || client_secret.trim().is_empty() {
        return Err(anyhow!("Spotify client_id/secret empty"));
    }
    let creds = format!("{}:{}", client_id.trim(), client_secret.trim());
    let b64 = base64::engine::general_purpose::STANDARD.encode(creds.as_bytes());
    let resp = client
        .post("https://accounts.spotify.com/api/token")
        .header("Authorization", format!("Basic {b64}"))
        .form(&[("grant_type", "client_credentials")])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify client_credentials status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    json.get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Missing access_token in client_credentials"))
}

pub async fn exchange_pkce_code(
    client: &reqwest::Client,
    client_id: &str,
    code: &str,
    code_verifier: &str,
    redirect_uri: &str,
) -> Result<(String, Option<String>)> {
    let resp = client
        .post("https://accounts.spotify.com/api/token")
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
        return Err(anyhow!("Spotify PKCE exchange status {status}: {body}"));
    }
    let json: Value = resp.json().await?;
    let access = json
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Missing access_token in PKCE response"))?;
    let refresh = json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    Ok((access, refresh))
}

pub async fn refresh_pkce_token(
    client: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<String> {
    let resp = client
        .post("https://accounts.spotify.com/api/token")
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.trim()),
            ("client_id", client_id.trim()),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify refresh status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    json.get("access_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Missing access_token in refresh response"))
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
        .query(&[("q", query), ("limit", &limit.min(30).to_string())])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Fallback search status {}", resp.status()));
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
        .bearer_auth(access_token.trim())
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify /me status {}", resp.status()));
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
        .bearer_auth(access_token.trim())
        .query(&[
            ("q", query),
            ("type", "track"),
            ("limit", &limit.min(50).to_string()),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify search status {}", resp.status()));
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
    let resp = client
        .get(format!("{SP_API}/me/tracks"))
        .bearer_auth(access_token.trim())
        .query(&[("limit", "50")])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Spotify /me/tracks status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(items) = json.get("items").and_then(|i| i.as_array()) {
        for item in items {
            if let Some(t_val) = item.get("track") {
                if let Some(t) = parse_sp_track(t_val) {
                    out.push(t);
                }
            }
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
        return Ok(());
    }
    let clean_id = raw_id.strip_prefix("sp:").unwrap_or(raw_id);
    let _ = client
        .put(format!("{SP_API}/me/tracks"))
        .bearer_auth(access_token.trim())
        .query(&[("ids", clean_id)])
        .header("Content-Length", "0")
        .send()
        .await?;
    Ok(())
}

pub async fn unlike_track(
    client: &reqwest::Client,
    access_token: &str,
    raw_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Ok(());
    }
    let clean_id = raw_id.strip_prefix("sp:").unwrap_or(raw_id);
    let _ = client
        .delete(format!("{SP_API}/me/tracks"))
        .bearer_auth(access_token.trim())
        .query(&[("ids", clean_id)])
        .send()
        .await?;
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
        .bearer_auth(access_token.trim())
        .send();
    let top_fut = client
        .get(format!("{SP_API}/artists/{clean_id}/top-tracks"))
        .bearer_auth(access_token.trim())
        .query(&[("market", "US")])
        .send();
    let alb_fut = client
        .get(format!("{SP_API}/artists/{clean_id}/albums"))
        .bearer_auth(access_token.trim())
        .query(&[("include_groups", "album,single"), ("limit", "20")])
        .send();

    let (art_r, top_r, alb_r) = tokio::join!(art_fut, top_fut, alb_fut);
    let art_json: Value = art_r?.json().await?;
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

    let mut albums = Vec::new();
    if let Ok(ar) = alb_r {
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

fn parse_deezer_track(item: &Value) -> Option<Track> {
    let id = item.get("id").and_then(|i| i.as_u64())?;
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
    Some(Track {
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
    })
}

pub async fn get_related_tracks_for_artist(
    client: &reqwest::Client,
    access_token: &str,
    artist_id: &str,
) -> Result<Vec<Track>> {
    let clean = artist_id.strip_prefix("sp:").unwrap_or(artist_id);
    if access_token.trim().is_empty() || clean.is_empty() || clean.chars().all(|c| c.is_ascii_digit()) {
        return Ok(Vec::new());
    }
    let resp = client
        .get(format!("{SP_API}/artists/{clean}/related-artists"))
        .bearer_auth(access_token.trim())
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    if let Some(artists) = json.get("artists").and_then(|a| a.as_array()) {
        for art in artists.iter().take(3) {
            let Some(rel_id) = art.get("id").and_then(|i| i.as_str()) else { continue };
            if let Ok(top_resp) = client
                .get(format!("{SP_API}/artists/{rel_id}/top-tracks"))
                .query(&[("market", "US")])
                .bearer_auth(access_token.trim())
                .send()
                .await
            {
                if top_resp.status().is_success() {
                    if let Ok(tj) = top_resp.json::<Value>().await {
                        if let Some(arr) = tj.get("tracks").and_then(|t| t.as_array()) {
                            for item in arr.iter().take(4) {
                                if let Some(t) = parse_sp_track(item) {
                                    out.push(t);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

pub async fn get_deezer_discovery(
    client: &reqwest::Client,
    seed_query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let resp = client
        .get("https://api.deezer.com/search/artist")
        .query(&[("q", seed_query), ("limit", "3")])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let json: Value = resp.json().await?;
    let Some(artist_id) = json
        .get("data")
        .and_then(|d| d.as_array())
        .and_then(|arr| arr.first())
        .and_then(|a| a.get("id"))
        .and_then(|i| i.as_u64())
    else {
        return Ok(Vec::new());
    };

    let rel_resp = client
        .get(format!("https://api.deezer.com/artist/{artist_id}/related"))
        .query(&[("limit", "6")])
        .send()
        .await?;
    if !rel_resp.status().is_success() {
        return Ok(Vec::new());
    }
    let rel_json: Value = rel_resp.json().await?;
    let mut out = Vec::new();
    if let Some(rel_arr) = rel_json.get("data").and_then(|d| d.as_array()) {
        for rel in rel_arr.iter().take(4) {
            let Some(rid) = rel.get("id").and_then(|i| i.as_u64()) else { continue };
            if let Ok(top_resp) = client
                .get(format!("https://api.deezer.com/artist/{rid}/top"))
                .query(&[("limit", "4")])
                .send()
                .await
            {
                if top_resp.status().is_success() {
                    if let Ok(tj) = top_resp.json::<Value>().await {
                        if let Some(tracks) = tj.get("data").and_then(|d| d.as_array()) {
                            for item in tracks {
                                if let Some(t) = parse_deezer_track(item) {
                                    out.push(t);
                                    if out.len() >= limit {
                                        return Ok(out);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}
