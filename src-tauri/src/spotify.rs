use crate::models::{
    Album, AlbumDetail, Artist, ArtistDetail, LyricsData, LyricsLine, LyricsWord, Playlist,
    SpotifyAccountInfo, Track, TrackSource,
};
use anyhow::{anyhow, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::time::Duration;

const API_TIMEOUT: Duration = Duration::from_secs(12);
const PF_URL: &str = "https://api-partner.spotify.com/pathfinder/v2/query";
const SP_API: &str = "https://api.spotify.com/v1";

// Persisted GraphQL query hashes used by the official Spotify web player
// (api-partner.spotify.com/pathfinder/v2/query). They are shared per document, so
// several operation names map to the same hash. If Spotify ships a new web player
// build these hashes may change (they live in the web player JS bundle).
const H_PROFILE: &str = "08ffb4730af3746e04a8301396f20875dbbce10c75243803091a9274eacc8ac0";
const H_ACCOUNT: &str = "be4ce359daee01463ddb8e77536220e108e3d28105e12199f244d7a5954e9d14";
const H_SEARCH: &str = "dd4baf2c2759133c5422531bda654eadd8363589991778e0496abb8b9d9a40bc";
const H_LIKED: &str = "087278b20b743578a6262c2b0b4bcd20d879c503cc359a2285baf083ef944240";
const H_LIB_MUT: &str = "896ebcb47815681340860d121cb5d494e157e2a78d3950385cd54e0393c67148";
const H_LIB_V3: &str = "83c39c86ce0bd2f045ba068154ef1bf7a75483951fa1c7f1bf28a77b9540f38c";
const H_FETCH_PL: &str = "9d10e82a075b6d371a5a8161fc8b1b802ca55971d52bb79d127a0251a432c57e";
const H_PL_MUT: &str = "b907ad6b088d5bf7680fa81198996d58398c2d55dfcdf59fcc959e0be98a418a";
const H_ARTIST: &str = "eafb1620d783ece118e72fbfede2b0064483e029d3c1aafafa1c2de0e25a89e7";
const H_CANVAS: &str = "575138ab27cd5c1b3e54da54d0a7cc8d85485402de26340c2145f0f6bb5e7a51";
const H_HOME: &str = "b15801631eddd11480e2ffff75f2e7e68678c3f2fa4e9893829ee6b7dff1ff0b";
/// Spotify "Top 50 - Global" chart playlist.
const CHART_PLAYLIST_ID: &str = "37i9dQZEVXbMDoHDwVN2tF";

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

/// Decodes the `exp` claim of a JWT access token.
pub fn jwt_expiry(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let trimmed = payload.trim_end_matches('=');
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(trimmed).ok()?;
    let v: Value = serde_json::from_slice(&decoded).ok()?;
    v.get("exp").and_then(|e| e.as_i64())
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

// ---------------------------------------------------------------------------
// Pathfinder (web player GraphQL): likes, library, playlists, search, profile.
// Works with the regular account session captured from the Spotify login window —
// no developer app / Client ID needed.
// ---------------------------------------------------------------------------

async fn pathfinder(
    client: &reqwest::Client,
    token: &str,
    op: &str,
    hash: &str,
    variables: Value,
) -> Result<Value> {
    if token.trim().is_empty() {
        return Err(anyhow!("Spotify token is empty"));
    }
    let body = json!({
        "variables": variables,
        "operationName": op,
        "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } }
    });
    let resp = client
        .post(PF_URL)
        .timeout(API_TIMEOUT)
        .bearer_auth(token.trim())
        .header("app-platform", "WebPlayer")
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error(&format!("pathfinder {op}"), resp).await);
    }
    let json: Value = resp.json().await?;
    if let Some(errs) = json.get("errors").and_then(|e| e.as_array()) {
        if !errs.is_empty() {
            let msg = errs
                .iter()
                .filter_map(|e| e.get("message").and_then(|m| m.as_str()))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(anyhow!("Spotify GraphQL {op}: {msg}"));
        }
    }
    Ok(json)
}

/// Pathfinder mutations may return `{ "data": { "<field>": { "__typename": "...Error", "message": "..." } } }`
/// with HTTP 200; surface those as errors.
fn check_mutation(v: &Value, field: &str) -> Result<()> {
    let node = v.pointer(&format!("/data/{field}"));
    match node {
        None => Err(anyhow!("Spotify: пустой ответ операции {field}")),
        Some(n) => {
            let tn = n.get("__typename").and_then(|t| t.as_str()).unwrap_or("");
            if tn.contains("Error") {
                let msg = n.get("message").and_then(|m| m.as_str()).unwrap_or("unknown error");
                return Err(anyhow!("Spotify {field}: {msg}"));
            }
            Ok(())
        }
    }
}

/// Normalizes Spotify image references to a loadable https URL.
fn normalize_spotify_image_url(url: &str) -> String {
    if let Some(hash) = url.strip_prefix("spotify:image:") {
        format!("https://i.scdn.co/image/{hash}")
    } else if url.starts_with("//") {
        format!("https:{url}")
    } else {
        url.to_string()
    }
}

/// Picks the largest image URL from a `sources: [{url,width,height}]` array.
fn cover_from_sources(sources: Option<&Value>) -> Option<String> {
    let arr = sources?.as_array()?;
    arr.iter()
        .filter_map(|s| {
            let url = s.get("url").and_then(|u| u.as_str())?;
            let w = s
                .get("width")
                .and_then(|w| w.as_u64())
                .or_else(|| s.get("height").and_then(|h| h.as_u64()))
                .unwrap_or(0);
            Some((w, normalize_spotify_image_url(url)))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, u)| u)
}

fn artists_from_items(d: &Value) -> Vec<Artist> {
    d.pointer("/artists/items")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    let name = a.pointer("/profile/name").and_then(|n| n.as_str())?.to_string();
                    let uri = a.get("uri").and_then(|u| u.as_str()).unwrap_or("");
                    let id = uri.strip_prefix("spotify:artist:").unwrap_or(uri).to_string();
                    Some(Artist { id, name, cover_url: None })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn duration_ms_from(d: &Value) -> u64 {
    d.pointer("/trackDuration/totalMilliseconds")
        .and_then(|v| v.as_u64())
        .or_else(|| d.pointer("/duration/totalMilliseconds").and_then(|v| v.as_u64()))
        .unwrap_or(0)
}

/// Builds a Track from a pathfinder Track object (search / playlist / library share the shape).
fn pf_track_data(uri: Option<&str>, data: &Value) -> Option<Track> {
    let uri = uri
        .map(|s| s.to_string())
        .or_else(|| data.get("uri").and_then(|u| u.as_str()).map(|s| s.to_string()))?;
    let id = uri.strip_prefix("spotify:track:").unwrap_or(&uri).to_string();
    if id.is_empty() || id.contains(':') {
        return None;
    }
    let title = data
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("Untitled")
        .to_string();
    let artists = artists_from_items(data);
    let album_v = data.get("albumOfTrack");
    let album_name = album_v
        .and_then(|a| a.get("name"))
        .and_then(|n| n.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let album_id = album_v
        .and_then(|a| a.get("uri"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .strip_prefix("spotify:album:")
        .unwrap_or("")
        .to_string();
    let cover_url = cover_from_sources(album_v.and_then(|a| a.pointer("/coverArt/sources")));
    let duration_ms = duration_ms_from(data);
    let explicit = data
        .pointer("/contentRating/label")
        .and_then(|l| l.as_str())
        .map(|l| l.eq_ignore_ascii_case("EXPLICIT"))
        .unwrap_or(false);
    let album = album_name.map(|t| Album {
        id: album_id,
        title: t,
        artist_name: artists.first().map(|a| a.name.clone()),
        year: None,
        release_date: None,
        genre: None,
        cover_url: cover_url.clone(),
        label: None,
    });

    Some(Track {
        id: format!("sp:{id}"),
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
        stream_url: None,
        background_video_url: None,
        share_url: None,
        play_count: None,
        fckcensor_applied: false,
        slopless: None,
    })
}

fn clean_track_id(raw_id: &str) -> String {
    raw_id.strip_prefix("sp:").unwrap_or(raw_id).to_string()
}

fn playlist_uri(playlist_id: &str) -> String {
    let p = playlist_id.trim();
    if p.starts_with("spotify:") {
        p.to_string()
    } else if let Some(rest) = p.strip_prefix("sp:") {
        format!("spotify:playlist:{rest}")
    } else {
        format!("spotify:playlist:{p}")
    }
}

pub async fn verify_token(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<SpotifyAccountInfo> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let prof = pathfinder(client, access_token, "profileAttributes", H_PROFILE, json!({})).await?;
    let p = prof
        .pointer("/data/me/profile")
        .ok_or_else(|| anyhow!("Spotify: не удалось получить профиль пользователя"))?;
    let username = p.get("username").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let display_name = p
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&username)
        .to_string();
    let uri = p.get("uri").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let id = if !username.is_empty() {
        username
    } else {
        uri.rsplit(':').next().unwrap_or("").to_string()
    };
    let product = match pathfinder(client, access_token, "accountAttributes", H_ACCOUNT, json!({})).await {
        Ok(a) => a
            .pointer("/data/me/account/attributes/catalogue")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        Err(_) => None,
    };
    Ok(SpotifyAccountInfo {
        id,
        display_name,
        email: None,
        avatar_url: None,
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
    let lim = limit.clamp(1, 10);
    let vars = json!({
        "searchTerm": query,
        "offset": 0,
        "limit": lim,
        "numberOfTopResults": lim,
        "includeAudiobooks": false
    });
    let v = pathfinder(client, access_token, "searchDesktop", H_SEARCH, vars).await?;
    let mut out = Vec::new();
    if let Some(items) = v.pointer("/data/searchV2/tracksV2/items").and_then(|a| a.as_array()) {
        for it in items {
            let wrapper = it.get("item").unwrap_or(it);
            let data = wrapper.get("data").unwrap_or(&Value::Null);
            let uri = wrapper
                .get("_uri")
                .or_else(|| wrapper.get("uri"))
                .and_then(|u| u.as_str())
                .or_else(|| data.get("uri").and_then(|u| u.as_str()));
            if let Some(t) = pf_track_data(uri, data) {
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
    let mut offset = 0u64;
    for _page in 0..200 {
        let vars = json!({ "offset": offset, "limit": 50 });
        let v = pathfinder(client, access_token, "fetchLibraryTracks", H_LIKED, vars).await?;
        let page = v.pointer("/data/me/library/tracks");
        let items = page
            .and_then(|t| t.get("items"))
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();
        let total = page.and_then(|t| t.get("totalCount")).and_then(|t| t.as_u64()).unwrap_or(0);
        for it in &items {
            let track = it.get("track").unwrap_or(&Value::Null);
            let uri = track.get("_uri").and_then(|u| u.as_str());
            let data = track.get("data").unwrap_or(&Value::Null);
            if let Some(t) = pf_track_data(uri, data) {
                out.push(t);
            }
        }
        offset += items.len() as u64;
        if items.is_empty() || (total > 0 && offset >= total) {
            break;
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
    let uri = format!("spotify:track:{}", clean_track_id(raw_id));
    let v = pathfinder(
        client,
        access_token,
        "addToLibrary",
        H_LIB_MUT,
        json!({ "libraryItemUris": [uri] }),
    )
    .await?;
    check_mutation(&v, "addLibraryItems")
}

pub async fn unlike_track(
    client: &reqwest::Client,
    access_token: &str,
    raw_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let uri = format!("spotify:track:{}", clean_track_id(raw_id));
    let v = pathfinder(
        client,
        access_token,
        "removeFromLibrary",
        H_LIB_MUT,
        json!({ "libraryItemUris": [uri] }),
    )
    .await?;
    check_mutation(&v, "removeLibraryItems")
}

/// User's library playlists (playlists only, from libraryV3).
pub async fn get_user_playlists(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<Vec<Playlist>> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let mut out: Vec<Playlist> = Vec::new();
    let mut offset = 0u64;
    for _page in 0..20 {
        let vars = json!({
            "order": null,
            "textFilter": "",
            "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "PRERELEASES_V2", "CLIPS", "EVENTS"],
            "limit": 50,
            "offset": offset,
            "flatten": false,
            "expandedFolders": [],
            "folderUri": null,
            "includeFoldersWhenFlattening": true
        });
        let v = pathfinder(client, access_token, "libraryV3", H_LIB_V3, vars).await?;
        let lib = v.pointer("/data/me/libraryV3");
        let items = lib
            .and_then(|l| l.get("items"))
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();
        let total = lib.and_then(|l| l.get("totalCount")).and_then(|t| t.as_u64()).unwrap_or(0);
        for it in &items {
            let item = it.get("item").unwrap_or(it);
            if item.get("__typename").and_then(|t| t.as_str()) != Some("PlaylistResponseWrapper") {
                continue;
            }
            let data = item.get("data").unwrap_or(&Value::Null);
            let uri = item
                .get("_uri")
                .and_then(|u| u.as_str())
                .or_else(|| data.get("uri").and_then(|u| u.as_str()))
                .unwrap_or("");
            let id = uri.strip_prefix("spotify:playlist:").unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let title = data
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("Плейлист")
                .to_string();
            let description = data
                .get("description")
                .and_then(|d| d.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let cover_url = data
                .pointer("/images/items/0/sources")
                .and_then(|s| cover_from_sources(Some(s)));
            out.push(Playlist {
                id: format!("sp:{}", id),
                kind: None,
                uid: None,
                source: TrackSource::Spotify,
                title,
                description,
                track_count: 0,
                cover_url,
            });
        }
        offset += items.len() as u64;
        if items.is_empty() || (total > 0 && offset >= total) {
            break;
        }
    }
    Ok(out)
}

/// Artists saved in the user's Spotify library ("Your Library" → Artists).
/// Pinned artists come first (Spotify returns them in library order; `pinned`
/// marks the ones the user pinned), then the rest.
pub async fn get_library_artists(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<Vec<Artist>> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let mut pinned: Vec<Artist> = Vec::new();
    let mut rest: Vec<Artist> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut offset = 0u64;
    for _page in 0..20 {
        let vars = json!({
            "order": null,
            "textFilter": "",
            "features": ["LIKED_SONGS", "YOUR_EPISODES_V2", "PRERELEASES", "PRERELEASES_V2", "CLIPS", "EVENTS"],
            "limit": 50,
            "offset": offset,
            "flatten": false,
            "expandedFolders": [],
            "folderUri": null,
            "includeFoldersWhenFlattening": true
        });
        let v = pathfinder(client, access_token, "libraryV3", H_LIB_V3, vars).await?;
        let lib = v.pointer("/data/me/libraryV3");
        let items = lib
            .and_then(|l| l.get("items"))
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();
        let total = lib.and_then(|l| l.get("totalCount")).and_then(|t| t.as_u64()).unwrap_or(0);
        for it in &items {
            let item = it.get("item").unwrap_or(it);
            if item.get("__typename").and_then(|t| t.as_str()) != Some("ArtistResponseWrapper") {
                continue;
            }
            let data = item.get("data").unwrap_or(&Value::Null);
            let uri = item
                .get("_uri")
                .and_then(|u| u.as_str())
                .or_else(|| data.get("uri").and_then(|u| u.as_str()))
                .unwrap_or("");
            let id = uri.strip_prefix("spotify:artist:").unwrap_or("").to_string();
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let name = data
                .pointer("/profile/name")
                .and_then(|n| n.as_str())
                .unwrap_or("Артист")
                .to_string();
            let cover_url = cover_from_sources(data.pointer("/visuals/avatarImage/sources"));
            let artist = Artist { id, name, cover_url };
            if it.get("pinned").and_then(|p| p.as_bool()).unwrap_or(false) {
                pinned.push(artist);
            } else {
                rest.push(artist);
            }
        }
        offset += items.len() as u64;
        if items.is_empty() || (total > 0 && offset >= total) {
            break;
        }
    }
    pinned.extend(rest);
    Ok(pinned)
}

async fn playlist_page(
    client: &reqwest::Client,
    access_token: &str,
    uri: &str,
    offset: u64,
    limit: u64,
) -> Result<(Vec<Value>, u64)> {
    let vars = json!({
        "uri": uri,
        "offset": offset,
        "limit": limit,
        "includeEpisodeContentRatingsV2": true,
        "enableWatchFeedEntrypoint": false
    });
    let v = pathfinder(client, access_token, "fetchPlaylistContents", H_FETCH_PL, vars).await?;
    let content = v
        .pointer("/data/playlistV2/content")
        .ok_or_else(|| anyhow!("Spotify: плейлист не найден"))?;
    let items = content
        .get("items")
        .and_then(|a| a.as_array())
        .cloned()
        .unwrap_or_default();
    let total = content.get("totalCount").and_then(|t| t.as_u64()).unwrap_or(0);
    Ok((items, total))
}

pub async fn get_playlist_tracks(
    client: &reqwest::Client,
    access_token: &str,
    playlist_id: &str,
) -> Result<Vec<Track>> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let uri = playlist_uri(playlist_id);
    let mut out = Vec::new();
    let mut offset = 0u64;
    for _page in 0..20 {
        let (items, total) = playlist_page(client, access_token, &uri, offset, 50).await?;
        for it in &items {
            let item = it.get("itemV2").or_else(|| it.get("itemV3")).unwrap_or(&Value::Null);
            let data = item.get("data").unwrap_or(&Value::Null);
            let tn = data.get("__typename").and_then(|t| t.as_str()).unwrap_or("");
            if tn != "Track" {
                continue;
            }
            let turi = data
                .get("uri")
                .and_then(|u| u.as_str())
                .or_else(|| item.get("_uri").and_then(|u| u.as_str()))
                .or_else(|| item.get("uri").and_then(|u| u.as_str()));
            if let Some(t) = pf_track_data(turi, data) {
                out.push(t);
            }
        }
        offset += items.len() as u64;
        if items.is_empty() || (total > 0 && offset >= total) {
            break;
        }
    }
    Ok(out)
}

pub async fn add_track_to_playlist(
    client: &reqwest::Client,
    access_token: &str,
    playlist_id: &str,
    track_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let uri = playlist_uri(playlist_id);
    let track_uri = format!("spotify:track:{}", clean_track_id(track_id));
    let vars = json!({
        "playlistUri": uri,
        "playlistItemUris": [track_uri],
        "newPosition": { "moveType": "BOTTOM_OF_PLAYLIST", "fromUid": null },
        "interactionId": null
    });
    let v = pathfinder(client, access_token, "addToPlaylist", H_PL_MUT, vars).await?;
    check_mutation(&v, "addItemsToPlaylist").map_err(|e| {
        let msg = e.to_string();
        if msg.to_ascii_lowercase().contains("not found") {
            anyhow!("В этот плейлист нельзя добавлять треки (Spotify разрешает менять только свои плейлисты)")
        } else {
            e
        }
    })
}

pub async fn remove_track_from_playlist(
    client: &reqwest::Client,
    access_token: &str,
    playlist_id: &str,
    track_id: &str,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let uri = playlist_uri(playlist_id);
    let want = format!("spotify:track:{}", clean_track_id(track_id));
    let mut offset = 0u64;
    let mut uid: Option<String> = None;
    'outer: for _page in 0..20 {
        let (items, total) = playlist_page(client, access_token, &uri, offset, 50).await?;
        for it in &items {
            let item = it.get("itemV2").or_else(|| it.get("itemV3")).unwrap_or(&Value::Null);
            let data = item.get("data").unwrap_or(&Value::Null);
            let turi = data
                .get("uri")
                .and_then(|u| u.as_str())
                .or_else(|| item.get("_uri").and_then(|u| u.as_str()))
                .unwrap_or("");
            if turi == want {
                uid = it.get("uid").and_then(|u| u.as_str()).map(|s| s.to_string());
                if uid.is_some() {
                    break 'outer;
                }
            }
        }
        offset += items.len() as u64;
        if items.is_empty() || (total > 0 && offset >= total) {
            break;
        }
    }
    let uid = uid.ok_or_else(|| anyhow!("Трек не найден в этом плейлисте Spotify"))?;
    let vars = json!({ "playlistUri": uri, "uids": [uid] });
    let v = pathfinder(client, access_token, "removeFromPlaylist", H_PL_MUT, vars).await?;
    check_mutation(&v, "removeItemsFromPlaylist")
}

pub async fn get_track_canvas(
    client: &reqwest::Client,
    access_token: &str,
    track_id: &str,
) -> Option<String> {
    let clean_id = clean_track_id(track_id);
    if clean_id.is_empty() || clean_id.contains(':') || clean_id.chars().all(|c| c.is_ascii_digit()) {
        // Numeric IDs are Deezer fallback tracks, not Spotify base62 URIs
        return None;
    }
    let v = pathfinder(
        client,
        access_token,
        "canvas",
        H_CANVAS,
        json!({ "trackUri": format!("spotify:track:{clean_id}") }),
    )
    .await
    .ok()?;
    find_mp4_url(&v)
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
                share_url: None,
                play_count: None,
                fckcensor_applied: false,
                slopless: None,
            });
        }
    }
    Ok(out)
}

/// Spotify chart — "Top 50 - Global" playlist, first 10 tracks.
pub async fn get_chart_tracks(
    client: &reqwest::Client,
    access_token: &str,
) -> Result<Vec<Track>> {
    let mut tracks = get_playlist_tracks(client, access_token, CHART_PLAYLIST_ID).await?;
    tracks.truncate(10);
    Ok(tracks)
}

/// Personal Spotify recommendations: takes the first "Made For <user>" mix
/// (Discover Weekly / Daily Mix) from the web player home page and returns its
/// first 10 tracks.
pub async fn get_home_recommended_tracks(
    client: &reqwest::Client,
    access_token: &str,
    sp_t: &str,
) -> Result<Vec<Track>> {
    let vars = json!({
        "includeHomeChapterVideoCards": false,
        "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
        "timeZone": "Europe/Moscow",
        "sp_t": sp_t,
        "facet": "",
        "sectionItemsLimit": 10,
        "includeEpisodeContentRatingsV2": true
    });
    let v = pathfinder(client, access_token, "home", H_HOME, vars).await?;
    let sections = v
        .pointer("/data/home/sectionContainer/sections/items")
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();
    let mut playlist_uri: Option<String> = None;
    // pass 0: personal mixes ("Made For …", "Your top mixes"); pass 1: any playlist shelf
    for pass in 0..2 {
        for sec in &sections {
            let title = sec
                .pointer("/data/title/transformedLabel")
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let preferred = title.starts_with("Made For") || title.contains("Your top mixes");
            if pass == 0 && !preferred {
                continue;
            }
            let items = sec
                .pointer("/sectionItems/items")
                .and_then(|i| i.as_array())
                .cloned()
                .unwrap_or_default();
            for it in items {
                let cont = it.get("content").unwrap_or(&Value::Null);
                if cont.get("__typename").and_then(|t| t.as_str()) != Some("PlaylistResponseWrapper") {
                    continue;
                }
                let uri = cont
                    .get("_uri")
                    .and_then(|u| u.as_str())
                    .or_else(|| cont.pointer("/data/uri").and_then(|u| u.as_str()))
                    .unwrap_or("");
                if uri.starts_with("spotify:playlist:") {
                    playlist_uri = Some(uri.to_string());
                    break;
                }
            }
            if playlist_uri.is_some() {
                break;
            }
        }
        if playlist_uri.is_some() {
            break;
        }
    }
    let uri = playlist_uri.ok_or_else(|| anyhow!("Spotify: рекомендации на главной не найдены"))?;
    let id = uri.strip_prefix("spotify:playlist:").unwrap_or("");
    let mut tracks = get_playlist_tracks(client, access_token, id).await?;
    tracks.truncate(10);
    Ok(tracks)
}

pub async fn get_home_playlists(
    client: &reqwest::Client,
    access_token: &str,
    sp_t: &str,
) -> Result<Vec<Playlist>> {
    let vars = json!({
        "includeHomeChapterVideoCards": false,
        "homeEndUserIntegration": "INTEGRATION_WEB_PLAYER",
        "timeZone": "Europe/Moscow",
        "sp_t": sp_t,
        "facet": "",
        "sectionItemsLimit": 12,
        "includeEpisodeContentRatingsV2": true
    });
    let v = pathfinder(client, access_token, "home", H_HOME, vars).await?;
    let sections = v
        .pointer("/data/home/sectionContainer/sections/items")
        .and_then(|s| s.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();

    for pass in 0..2 {
        for sec in &sections {
            let sec_title = sec
                .pointer("/data/title/transformedLabel")
                .and_then(|t| t.as_str())
                .unwrap_or("");
            let preferred = sec_title.starts_with("Made For")
                || sec_title.contains("Your top mixes")
                || sec_title.contains("More like")
                || sec_title.contains("Jump back in")
                || sec_title.contains("Discover")
                || sec_title.contains("Daily")
                || sec_title.contains("Recommended")
                || sec_title.contains("Создано для")
                || sec_title.contains("Микс дня")
                || sec_title.contains("Топ-миксы");
            if pass == 0 && !preferred {
                continue;
            }
            let items = sec
                .pointer("/sectionItems/items")
                .and_then(|i| i.as_array())
                .cloned()
                .unwrap_or_default();
            for it in items {
                let cont = it.get("content").unwrap_or(&Value::Null);
                if cont.get("__typename").and_then(|t| t.as_str()) != Some("PlaylistResponseWrapper") {
                    continue;
                }
                let data = cont.get("data").unwrap_or(&Value::Null);
                let uri = cont
                    .get("_uri")
                    .and_then(|u| u.as_str())
                    .or_else(|| data.get("uri").and_then(|u| u.as_str()))
                    .unwrap_or("");
                let raw_id = uri.strip_prefix("spotify:playlist:").unwrap_or("").trim();
                if raw_id.is_empty() || !seen_ids.insert(raw_id.to_string()) {
                    continue;
                }
                let title = data
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("Плейлист")
                    .trim()
                    .to_string();
                let description = data
                    .get("description")
                    .and_then(|d| d.as_str())
                    .map(|s| decode_html_entities(s))
                    .filter(|s| !s.trim().is_empty());
                let track_count = data
                    .pointer("/content/totalCount")
                    .or_else(|| data.pointer("/tracks/totalCount"))
                    .and_then(|c| c.as_u64())
                    .unwrap_or(0) as u32;
                let cover_url = data
                    .pointer("/images/items/0/sources")
                    .and_then(|s| cover_from_sources(Some(s)))
                    .map(|u| {
                        if let Some(hash) = u.strip_prefix("spotify:image:") {
                            format!("https://i.scdn.co/image/{hash}")
                        } else {
                            u
                        }
                    });

                out.push(Playlist {
                    id: format!("sp:{raw_id}"),
                    kind: None,
                    uid: None,
                    source: TrackSource::Spotify,
                    title,
                    description,
                    track_count,
                    cover_url,
                });
                if out.len() >= 16 {
                    return Ok(out);
                }
            }
        }
    }

    Ok(out)
}

/// Decodes the HTML entities Spotify puts in biography text (`&#64;`, `&amp;`, …).
fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find('&') {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        if let Some(semi) = tail.find(';') {
            let entity = &tail[1..semi];
            let decoded: Option<String> = if let Some(num) = entity.strip_prefix('#') {
                let code = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    num.parse::<u32>().ok()
                };
                code.and_then(char::from_u32).map(|c| c.to_string())
            } else {
                match entity {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" | "#39" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    _ => None,
                }
            };
            if let Some(text) = decoded {
                out.push_str(&text);
                rest = &tail[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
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
    let clean_id = clean_id.strip_prefix("spotify:artist:").unwrap_or(clean_id);
    let v = pathfinder(
        client,
        access_token,
        "queryArtistOverview",
        H_ARTIST,
        json!({ "uri": format!("spotify:artist:{clean_id}") }),
    )
    .await?;
    let a = v
        .pointer("/data/artistUnion")
        .ok_or_else(|| anyhow!("Spotify: исполнитель не найден"))?;
    let name = a
        .pointer("/profile/name")
        .and_then(|n| n.as_str())
        .unwrap_or("Spotify Artist")
        .to_string();
    let cover_url = cover_from_sources(a.pointer("/visuals/avatarImage/sources"));
    let followers = a.pointer("/stats/followers").and_then(|f| f.as_u64());
    let monthly_listeners = a.pointer("/stats/monthlyListeners").and_then(|f| f.as_u64());
    let description = a
        .pointer("/profile/biography/text")
        .and_then(|b| b.as_str())
        .map(decode_html_entities)
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());

    let mut top_tracks = Vec::new();
    if let Some(items) = a
        .pointer("/discography/topTracks/items")
        .and_then(|i| i.as_array())
    {
        for it in items {
            let tr = it.get("track").unwrap_or(&Value::Null);
            let uri = tr.get("uri").and_then(|u| u.as_str());
            if let Some(t) = pf_track_data(uri, tr) {
                top_tracks.push(t);
            }
        }
    }

    let mut albums = Vec::new();
    if let Some(items) = a
        .pointer("/discography/popularReleasesAlbums/items")
        .and_then(|i| i.as_array())
    {
        for it in items {
            let uri = it.get("uri").and_then(|u| u.as_str()).unwrap_or("");
            let id = uri.strip_prefix("spotify:album:").unwrap_or("").to_string();
            if id.is_empty() {
                continue;
            }
            let title = it.get("name").and_then(|n| n.as_str()).unwrap_or("Album").to_string();
            let cover_url = cover_from_sources(it.get("coverArt").and_then(|c| c.get("sources")));
            albums.push(Album {
                id: format!("sp:{id}"),
                title,
                artist_name: Some(name.clone()),
                year: it
                    .pointer("/date/year")
                    .and_then(|y| y.as_i64())
                    .map(|y| y as i32),
                release_date: None,
                genre: None,
                cover_url,
                label: None,
            });
        }
    }

    // Real release totals from the Spotify discography (albums + singles + compilations);
    // topTracks is capped at 10 by Spotify, so it is not a track count.
    let count_of = |key: &str| -> u64 {
        a.pointer(&format!("/discography/{key}/totalCount"))
            .and_then(|t| t.as_u64())
            .unwrap_or(0)
    };
    let releases_total = count_of("albums") + count_of("singles") + count_of("compilations");
    let albums_count = if releases_total > 0 {
        Some(releases_total as u32)
    } else if !albums.is_empty() {
        Some(albums.len() as u32)
    } else {
        None
    };

    let mut featured_releases: Vec<crate::models::ArtistReleaseCard> = Vec::new();
    let mut seen_rel = std::collections::HashSet::new();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();

    if let Some(pre) = a.pointer("/preRelease") {
        let pre_content = pre.get("preReleaseContent").unwrap_or(pre);
        let uri = pre
            .get("uri")
            .or_else(|| pre_content.get("uri"))
            .and_then(|u| u.as_str())
            .unwrap_or("");
        let pre_id = uri
            .strip_prefix("spotify:prerelease:")
            .or_else(|| uri.strip_prefix("spotify:album:"))
            .unwrap_or(uri)
            .to_string();
        let pre_title = pre_content
            .get("name")
            .and_then(|n| n.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        if let Some(title) = pre_title {
            let cov = cover_from_sources(pre_content.pointer("/coverArt/sources"));
            let rdate = pre
                .pointer("/releaseDate/isoString")
                .and_then(|d| d.as_str())
                .map(|s| s.chars().take(10).collect::<String>());
            let rtype = match pre_content.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                "SINGLE" => "Сингл",
                "EP" => "EP",
                _ => "Релиз",
            }
            .to_string();
            let id_key = if pre_id.is_empty() { title.clone() } else { format!("sp:{pre_id}") };
            if seen_rel.insert(id_key.clone()) {
                featured_releases.push(crate::models::ArtistReleaseCard {
                    id: id_key,
                    source: TrackSource::Spotify,
                    title,
                    artist_name: name.clone(),
                    cover_url: cov,
                    release_type: rtype,
                    release_date: rdate,
                    upcoming: true,
                    track: None,
                });
            }
        }
    }

    let parse_sp_release = |it: &Value| -> Option<crate::models::ArtistReleaseCard> {
        let uri = it.get("uri").and_then(|u| u.as_str()).unwrap_or("");
        let id = uri.strip_prefix("spotify:album:").unwrap_or("").to_string();
        if id.is_empty() {
            return None;
        }
        let title = it.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
        if title.is_empty() {
            return None;
        }
        let cov = cover_from_sources(it.pointer("/coverArt/sources"));
        let rdate = it
            .pointer("/date/isoString")
            .and_then(|d| d.as_str())
            .map(|s| s.chars().take(10).collect::<String>())
            .or_else(|| it.pointer("/date/year").and_then(|y| y.as_i64()).map(|y| y.to_string()));
        let upcoming = rdate
            .as_deref()
            .map(|d| d.len() >= 10 && d > today.as_str())
            .unwrap_or(false);
        let rtype = match it.get("type").and_then(|t| t.as_str()).unwrap_or("") {
            "SINGLE" => "Сингл",
            "EP" => "EP",
            _ => "Альбом",
        }
        .to_string();
        Some(crate::models::ArtistReleaseCard {
            id: format!("sp:{id}"),
            source: TrackSource::Spotify,
            title,
            artist_name: name.clone(),
            cover_url: cov,
            release_type: rtype,
            release_date: rdate,
            upcoming,
            track: None,
        })
    };

    if let Some(latest) = a.pointer("/discography/latest") {
        if let Some(card) = parse_sp_release(latest) {
            if seen_rel.insert(card.id.clone()) {
                featured_releases.push(card);
            }
        }
    }

    let mut sp_candidates: Vec<crate::models::ArtistReleaseCard> = Vec::new();
    for path in ["/discography/singles/items", "/discography/albums/items", "/discography/popularReleasesAlbums/items"] {
        if let Some(items) = a.pointer(path).and_then(|i| i.as_array()) {
            for it in items {
                let node = it
                    .pointer("/releases/items/0")
                    .unwrap_or(it);
                if let Some(card) = parse_sp_release(node) {
                    sp_candidates.push(card);
                }
            }
        }
    }
    sp_candidates.sort_by(|a, b| {
        b.upcoming
            .cmp(&a.upcoming)
            .then_with(|| b.release_date.cmp(&a.release_date))
    });
    for card in sp_candidates {
        if featured_releases.len() >= 4 {
            break;
        }
        if seen_rel.insert(card.id.clone()) {
            featured_releases.push(card);
        }
    }

    let mut similar_artists: Vec<Artist> = Vec::new();
    if let Some(items) = a
        .pointer("/relatedContent/relatedArtists/items")
        .and_then(|i| i.as_array())
    {
        for it in items.iter().take(6) {
            let uri = it.get("uri").and_then(|u| u.as_str()).unwrap_or("");
            let sid = uri.strip_prefix("spotify:artist:").unwrap_or("").to_string();
            let sname = it
                .pointer("/profile/name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if sid.is_empty() || sname.is_empty() {
                continue;
            }
            let scov = cover_from_sources(it.pointer("/visuals/avatarImage/sources"));
            similar_artists.push(Artist {
                id: sid,
                name: sname,
                cover_url: scov,
            });
        }
    }

    let mut photos: Vec<String> = Vec::new();
    let mut push_sp_photo = |src: Option<&Value>| {
        if let Some(u) = cover_from_sources(src) {
            if !photos.contains(&u) {
                photos.push(u);
            }
        }
    };
    push_sp_photo(a.pointer("/visuals/avatarImage/sources"));
    push_sp_photo(a.pointer("/visuals/headerImage/sources"));
    if let Some(items) = a.pointer("/visuals/gallery/items").and_then(|g| g.as_array()) {
        for item in items {
            push_sp_photo(item.get("sources"));
        }
    }

    Ok(ArtistDetail {
        id: clean_id.to_string(),
        source: TrackSource::Spotify,
        name,
        cover_url,
        description,
        genres: Vec::new(),
        followers,
        monthly_listeners,
        likes_count: None,
        albums_count,
        tracks_count: None,
        top_tracks,
        albums,
        featured_releases,
        similar_artists,
        photos,
    })
}

pub async fn get_album_detail(
    client: &reqwest::Client,
    access_token: &str,
    album_id: &str,
) -> Result<AlbumDetail> {
    let clean_id = album_id
        .trim()
        .strip_prefix("sp:")
        .unwrap_or(album_id.trim())
        .strip_prefix("spotify:album:")
        .unwrap_or_else(|| album_id.trim().strip_prefix("sp:").unwrap_or(album_id.trim()));

    let api_url = format!("{SP_API}/albums/{clean_id}");
    let mut resp_opt = client
        .get(&api_url)
        .header("Authorization", format!("Bearer {access_token}"))
        .timeout(API_TIMEOUT)
        .send()
        .await
        .ok();

    if let Some(ref r) = resp_opt {
        if r.status().as_u16() == 429 {
            let wait_ms = r
                .headers()
                .get("retry-after")
                .and_then(|h| h.to_str().ok())
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|sec| (sec * 1000).min(1500))
                .unwrap_or(900);
            tokio::time::sleep(std::time::Duration::from_millis(wait_ms)).await;
            resp_opt = client
                .get(&api_url)
                .header("Authorization", format!("Bearer {access_token}"))
                .timeout(API_TIMEOUT)
                .send()
                .await
                .ok();
        }
    }

    let need_eu_fallback = match &resp_opt {
        Some(r) => !r.status().is_success(),
        None => true,
    };

    if need_eu_fallback {
        let mut enc = String::with_capacity(api_url.len() * 2);
        for b in api_url.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                enc.push(*b as char);
            } else {
                enc.push_str(&format!("%{:02X}", b));
            }
        }
        let eu_url = format!("https://volnamusic.online/proxy/eu?url={enc}");
        if let Ok(eu_resp) = client
            .get(&eu_url)
            .header("X-Volna-App", "desktop")
            .header("Authorization", format!("Bearer {access_token}"))
            .timeout(API_TIMEOUT)
            .send()
            .await
        {
            if eu_resp.status().is_success() {
                resp_opt = Some(eu_resp);
            }
        }
    }

    let v: Value = match resp_opt {
        Some(resp) if resp.status().is_success() => resp.json().await?,
        Some(resp) => {
            if let Some(embed_detail) = fetch_embed_album_detail(client, clean_id).await {
                return Ok(embed_detail);
            }
            return Err(api_error("spotify album", resp).await);
        }
        None => {
            if let Some(embed_detail) = fetch_embed_album_detail(client, clean_id).await {
                return Ok(embed_detail);
            }
            return Err(anyhow!("spotify album: network error"));
        }
    };

    let title = v
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("Album")
        .to_string();
    let artist_name = v
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    let release_date = v
        .get("release_date")
        .and_then(|d| d.as_str())
        .map(|s| s.to_string());
    let year = release_date
        .as_deref()
        .and_then(|d| d.get(..4))
        .and_then(|y| y.parse::<i32>().ok());
    let cover_url = v
        .get("images")
        .and_then(|im| im.as_array())
        .and_then(|arr| arr.first())
        .and_then(|i| i.get("url"))
        .and_then(|u| u.as_str())
        .map(|u| u.to_string());
    let label = v
        .get("label")
        .and_then(|l| l.as_str())
        .map(|s| s.to_string());

    let album = Album {
        id: clean_id.to_string(),
        title,
        artist_name,
        year,
        release_date,
        genre: None,
        cover_url: cover_url.clone(),
        label,
    };

    let mut indexed: Vec<(u64, u64, usize, Track)> = Vec::new();
    let mut seq = 0usize;
    let mut next_url = v
        .pointer("/tracks/next")
        .and_then(|n| n.as_str())
        .map(|s| s.to_string());

    let push_items = |items: &[Value],
                      indexed: &mut Vec<(u64, u64, usize, Track)>,
                      seq: &mut usize| {
        for item in items {
            if let Some(mut t) = parse_sp_track(item) {
                t.album = Some(album.clone());
                if t.cover_url.is_none() {
                    t.cover_url = album.cover_url.clone();
                }
                let disc = item.get("disc_number").and_then(|d| d.as_u64()).unwrap_or(1);
                let num = item.get("track_number").and_then(|n| n.as_u64()).unwrap_or((*seq + 1) as u64);
                indexed.push((disc, num, *seq, t));
                *seq += 1;
            }
        }
    };

    if let Some(items) = v.pointer("/tracks/items").and_then(|i| i.as_array()) {
        push_items(items, &mut indexed, &mut seq);
    }

    for _ in 0..10 {
        let Some(url) = next_url.take() else {
            break;
        };
        let p_resp = client
            .get(&url)
            .header("Authorization", format!("Bearer {access_token}"))
            .timeout(API_TIMEOUT)
            .send()
            .await?;
        if !p_resp.status().is_success() {
            break;
        }
        let p_json: Value = p_resp.json().await?;
        if let Some(items) = p_json.get("items").and_then(|i| i.as_array()) {
            push_items(items, &mut indexed, &mut seq);
        }
        next_url = p_json
            .get("next")
            .and_then(|n| n.as_str())
            .map(|s| s.to_string());
    }

    indexed.sort_by_key(|x| (x.0, x.1, x.2));
    let tracks = indexed.into_iter().map(|x| x.3).collect();

    Ok(AlbumDetail { album, tracks })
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

    #[test]
    fn cover_picks_largest_source() {
        let v: Value = serde_json::from_str(
            r#"[{"url":"https://a/64","width":64},{"url":"https://a/640","width":640},{"url":"https://a/300","width":300}]"#,
        )
        .unwrap();
        assert_eq!(cover_from_sources(Some(&v)).as_deref(), Some("https://a/640"));
    }

    #[test]
    fn cover_normalizes_spotify_image_uri() {
        let v: Value = serde_json::from_str(r#"[{"url":"spotify:image:ab67616d0000b273abc","width":640}]"#).unwrap();
        assert_eq!(
            cover_from_sources(Some(&v)).as_deref(),
            Some("https://i.scdn.co/image/ab67616d0000b273abc")
        );
    }

    #[test]
    fn playlist_uri_normalizes_ids() {
        assert_eq!(playlist_uri("6zENd5JEVYSShsdOLNucv5"), "spotify:playlist:6zENd5JEVYSShsdOLNucv5");
        assert_eq!(playlist_uri("sp:6zENd5JEVYSShsdOLNucv5"), "spotify:playlist:6zENd5JEVYSShsdOLNucv5");
        assert_eq!(playlist_uri("spotify:playlist:abc"), "spotify:playlist:abc");
    }

    #[test]
    fn decodes_biography_html_entities() {
        assert_eq!(
            decode_html_entities("taxodus&#64;mail.ru &amp; IG:taxodus &#34;Atomic&#34; &#x2713;"),
            "taxodus@mail.ru & IG:taxodus \"Atomic\" \u{2713}"
        );
        assert_eq!(decode_html_entities("no entities & unknown &x; here"), "no entities & unknown &x; here");
    }

    #[test]
    fn parses_pathfinder_track() {
        let data: Value = serde_json::from_str(
            r#"{
              "name":"Go Fast",
              "uri":"spotify:track:74eX7BRKDXGW8ry9eK1ENb",
              "artists":{"items":[{"profile":{"name":"Daumat"},"uri":"spotify:artist:6g87KNeLUZSlNNcW4GjbaB"}]},
              "albumOfTrack":{"name":"Go Fast","coverArt":{"sources":[{"url":"https://i/300","width":300},{"url":"https://i/640","width":640}]}},
              "trackDuration":{"totalMilliseconds":184680},
              "contentRating":{"label":"NONE"}
            }"#,
        )
        .unwrap();
        let t = pf_track_data(None, &data).unwrap();
        assert_eq!(t.id, "sp:74eX7BRKDXGW8ry9eK1ENb");
        assert_eq!(t.title, "Go Fast");
        assert_eq!(t.artists[0].name, "Daumat");
        assert_eq!(t.artists[0].id, "6g87KNeLUZSlNNcW4GjbaB");
        assert_eq!(t.duration_ms, 184680);
        assert_eq!(t.cover_url.as_deref(), Some("https://i/640"));
        assert_eq!(t.album.as_ref().unwrap().title, "Go Fast");
    }

    #[test]
    fn parse_embed_track_html_extracts_exact_track() {
        let html = r#"<html><body><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"bedrot","uri":"spotify:track:5G8qwT3nD4f4x2jQhYhZBU","duration":114626,"isExplicit":true,"artists":[{"name":"sobe","uri":"spotify:artist:1CEKzjCDTH6PQVEyaLUHLW"}],"visualIdentity":{"image":[{"url":"https://i/300","maxWidth":300},{"url":"https://i/640","maxWidth":640}]}}}}}}}</script></body></html>"#;
        let t = parse_embed_track_html(html, "5G8qwT3nD4f4x2jQhYhZBU").unwrap();
        assert_eq!(t.id, "sp:5G8qwT3nD4f4x2jQhYhZBU");
        assert_eq!(t.title, "bedrot");
        assert_eq!(t.artists.len(), 1);
        assert_eq!(t.artists[0].name, "sobe");
        assert_eq!(t.artists[0].id, "1CEKzjCDTH6PQVEyaLUHLW");
        assert_eq!(t.duration_ms, 114626);
        assert!(t.explicit);
        assert_eq!(t.cover_url.as_deref(), Some("https://i/640"));
    }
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
        share_url: None,
        play_count: None,
        fckcensor_applied: false,
        slopless: None,
    })
}

/// Maps a classic Web API track JSON (api.spotify.com) into our `Track`.
fn parse_sp_track(item: &Value) -> Option<Track> {
    let id = item.get("id")?.as_str()?;
    if id.is_empty() {
        return None;
    }
    let title = item.get("name")?.as_str()?.to_string();
    let artists: Vec<Artist> = item
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|a| {
                    Some(Artist {
                        id: a.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        name: a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        cover_url: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if artists.is_empty() {
        return None;
    }
    let album = item.get("album");
    let cover_url = album
        .and_then(|al| al.get("images"))
        .and_then(|im| im.as_array())
        .and_then(|arr| arr.first())
        .and_then(|i| i.get("url"))
        .and_then(|u| u.as_str())
        .map(|u| u.to_string());
    let album_obj = album.map(|al| Album {
        id: al.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        title: al.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        artist_name: None,
        year: None,
        release_date: None,
        genre: None,
        cover_url: cover_url.clone(),
        label: None,
    });
    Some(Track {
        id: format!("sp:{id}"),
        source: TrackSource::Spotify,
        title,
        version: None,
        artists,
        album: album_obj,
        cover_url,
        duration_ms: item.get("duration_ms").and_then(|d| d.as_u64()).unwrap_or(0),
        explicit: item.get("explicit").and_then(|e| e.as_bool()).unwrap_or(false),
        available: true,
        bitrate: Some(320),
        codec: Some("mp3".to_string()),
        stream_url: item
            .get("preview_url")
            .and_then(|u| u.as_str())
            .map(|u| u.to_string()),
        background_video_url: None,
        share_url: None,
        play_count: None,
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
        .timeout(std::time::Duration::from_secs(12))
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
                .timeout(std::time::Duration::from_secs(12))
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

fn parse_embed_track_html(html: &str, clean_id: &str) -> Option<Track> {
    let marker = r#"<script id="__NEXT_DATA__" type="application/json">"#;
    let start = html.find(marker)? + marker.len();
    let end = html[start..].find("</script>")? + start;
    let json: Value = serde_json::from_str(&html[start..end]).ok()?;
    let entity = json.pointer("/props/pageProps/state/data/entity")?;
    let title = entity
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let artists = entity
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|ar| {
                    let name = ar.get("name")?.as_str()?.trim().to_string();
                    if name.is_empty() {
                        return None;
                    }
                    let uri = ar.get("uri").and_then(|u| u.as_str()).unwrap_or("");
                    let id = uri.strip_prefix("spotify:artist:").unwrap_or("").to_string();
                    Some(Artist { id, name, cover_url: None })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let duration_ms = entity.get("duration").and_then(|d| d.as_u64()).unwrap_or(0);
    let explicit = entity
        .get("isExplicit")
        .and_then(|e| e.as_bool())
        .unwrap_or(false);

    let cover_url = entity
        .pointer("/visualIdentity/image")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .max_by_key(|img| img.get("maxWidth").and_then(|w| w.as_u64()).unwrap_or(0))
                .or_else(|| arr.first())
                .and_then(|img| img.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
        })
        .or_else(|| {
            entity
                .pointer("/coverArt/sources")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .max_by_key(|img| img.get("width").and_then(|w| w.as_u64()).unwrap_or(0))
                        .or_else(|| arr.first())
                        .and_then(|img| img.get("url"))
                        .and_then(|u| u.as_str())
                        .map(|s| s.to_string())
                })
        });

    Some(Track {
        id: format!("sp:{clean_id}"),
        source: TrackSource::Spotify,
        title,
        version: None,
        artists,
        album: None,
        cover_url,
        duration_ms,
        explicit,
        available: true,
        bitrate: None,
        codec: None,
        stream_url: None,
        background_video_url: None,
        share_url: Some(format!("https://open.spotify.com/track/{clean_id}")),
        play_count: None,
        fckcensor_applied: false,
        slopless: None,
    })
}

pub async fn get_track_by_id(
    client: &reqwest::Client,
    access_token: &str,
    track_id: &str,
) -> Result<Track> {
    let clean_id = track_id
        .trim()
        .strip_prefix("sp:")
        .unwrap_or(track_id.trim())
        .strip_prefix("spotify:track:")
        .unwrap_or(track_id.trim());
    if clean_id.is_empty() {
        return Err(anyhow!("Пустой ID трека Spotify"));
    }

    if !access_token.trim().is_empty() {
        let resp = client
            .get(format!("https://api.spotify.com/v1/tracks/{clean_id}"))
            .bearer_auth(access_token)
            .send()
            .await;
        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    let title = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    if !title.is_empty() {
                        let artists = v
                            .get("artists")
                            .and_then(|a| a.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|ar| {
                                        let name = ar.get("name")?.as_str()?.to_string();
                                        let id = ar.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                                        Some(Artist { id, name, cover_url: None })
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default();
                        let album = v.get("album").and_then(|al| {
                            let al_title = al.get("name")?.as_str()?.to_string();
                            let al_id = al.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            let cov = al
                                .get("images")
                                .and_then(|i| i.as_array())
                                .and_then(|arr| arr.first())
                                .and_then(|img| img.get("url"))
                                .and_then(|u| u.as_str())
                                .map(|s| s.to_string());
                            Some(Album {
                                id: al_id,
                                title: al_title,
                                artist_name: None,
                                year: None,
                                release_date: None,
                                genre: None,
                                cover_url: cov,
                                label: None,
                            })
                        });
                        let cover_url = album.as_ref().and_then(|a| a.cover_url.clone());
                        let duration_ms = v.get("duration_ms").and_then(|d| d.as_u64()).unwrap_or(0);
                        let explicit = v.get("explicit").and_then(|e| e.as_bool()).unwrap_or(false);
                        return Ok(Track {
                            id: format!("sp:{clean_id}"),
                            source: TrackSource::Spotify,
                            title,
                            version: None,
                            artists,
                            album,
                            cover_url,
                            duration_ms,
                            explicit,
                            available: true,
                            bitrate: None,
                            codec: None,
                            stream_url: None,
                            background_video_url: None,
                            share_url: Some(format!("https://open.spotify.com/track/{clean_id}")),
                            play_count: None,
                            fckcensor_applied: false,
                            slopless: None,
                        });
                    }
                }
            }
        }
    }

    // 2) Public Spotify embed page (__NEXT_DATA__ contains exact title, artists, duration, cover)
    let embed_url = format!("https://open.spotify.com/embed/track/{clean_id}");
    if let Ok(r) = client.get(&embed_url).send().await {
        if r.status().is_success() {
            if let Ok(html) = r.text().await {
                if let Some(track) = parse_embed_track_html(&html, clean_id) {
                    return Ok(track);
                }
            }
        }
    }

    // 3) Fallback via public Spotify oEmbed (never substitute a random Deezer search result)
    let oembed_url = format!("https://open.spotify.com/oembed?url=https://open.spotify.com/track/{clean_id}");
    if let Ok(r) = client.get(&oembed_url).send().await {
        if r.status().is_success() {
            if let Ok(v) = r.json::<Value>().await {
                if let Some(title) = v.get("title").and_then(|t| t.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    let cover = v.get("thumbnail_url").and_then(|u| u.as_str()).map(|s| s.to_string());
                    if !access_token.trim().is_empty() {
                        if let Ok(list) = search_tracks(client, access_token, title, 5).await {
                            if let Some(found) = list.into_iter().find(|t| t.id == format!("sp:{clean_id}")) {
                                return Ok(found);
                            }
                        }
                    }
                    return Ok(Track {
                        id: format!("sp:{clean_id}"),
                        source: TrackSource::Spotify,
                        title: title.to_string(),
                        version: None,
                        artists: Vec::new(),
                        album: None,
                        cover_url: cover,
                        duration_ms: 0,
                        explicit: false,
                        available: true,
                        bitrate: None,
                        codec: None,
                        stream_url: None,
                        background_video_url: None,
                        share_url: Some(format!("https://open.spotify.com/track/{clean_id}")),
                        play_count: None,
                        fckcensor_applied: false,
                        slopless: None,
                    });
                }
            }
        }
    }

    Err(anyhow!("Не удалось получить данные трека Spotify ({clean_id})"))
}

pub async fn get_deezer_discovery(
    client: &reqwest::Client,
    seed_query: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    let resp = client
        .get("https://api.deezer.com/search/artist")
        .query(&[("q", seed_query), ("limit", "3")])
        .timeout(std::time::Duration::from_secs(12))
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
        .timeout(std::time::Duration::from_secs(12))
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
                .timeout(std::time::Duration::from_secs(12))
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

pub async fn search_artist_id(
    client: &reqwest::Client,
    access_token: &str,
    name: &str,
) -> Result<Option<String>> {
    let q = name.trim();
    if access_token.trim().is_empty() || q.is_empty() {
        return Ok(None);
    }
    let vars = json!({
        "searchTerm": q,
        "offset": 0,
        "limit": 8,
        "numberOfTopResults": 5,
        "includeAudiobooks": false
    });
    let v = pathfinder(client, access_token, "searchDesktop", H_SEARCH, vars).await?;
    let needle = q.to_lowercase();

    let mut candidates: Vec<(String, String)> = Vec::new();
    for ptr in [
        "/data/searchV2/artists/items",
        "/data/searchV2/topResultsV2/itemsV2",
    ] {
        if let Some(items) = v.pointer(ptr).and_then(|a| a.as_array()) {
            for it in items {
                let wrapper = it.get("item").unwrap_or(it);
                let data = wrapper.get("data").unwrap_or(&Value::Null);
                let uri = wrapper
                    .get("_uri")
                    .or_else(|| wrapper.get("uri"))
                    .and_then(|u| u.as_str())
                    .or_else(|| data.get("uri").and_then(|u| u.as_str()))
                    .unwrap_or("");
                if !uri.starts_with("spotify:artist:") {
                    continue;
                }
                let id = uri.trim_start_matches("spotify:artist:").to_string();
                let aname = data
                    .pointer("/profile/name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if !id.is_empty() && !aname.is_empty() {
                    candidates.push((id, aname));
                }
            }
        }
    }

    if let Some((id, _)) = candidates.iter().find(|(_, n)| n.to_lowercase() == needle) {
        return Ok(Some(id.clone()));
    }
    if let Some((id, _)) = candidates
        .iter()
        .find(|(_, n)| n.to_lowercase().contains(&needle) || needle.contains(&n.to_lowercase()))
    {
        return Ok(Some(id.clone()));
    }
    Ok(candidates.into_iter().next().map(|(id, _)| id))
}

pub async fn search_artists(
    client: &reqwest::Client,
    access_token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Artist>> {
    let q = query.trim();
    if access_token.trim().is_empty() || q.is_empty() {
        return Ok(Vec::new());
    }
    let vars = json!({
        "searchTerm": q,
        "offset": 0,
        "limit": limit.clamp(1, 20),
        "numberOfTopResults": 5,
        "includeAudiobooks": false
    });
    let v = pathfinder(client, access_token, "searchDesktop", H_SEARCH, vars).await?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(items) = v.pointer("/data/searchV2/artists/items").and_then(|a| a.as_array()) {
        for it in items.iter().take(limit) {
            let wrapper = it.get("item").unwrap_or(it);
            let data = wrapper.get("data").unwrap_or(&Value::Null);
            let uri = wrapper
                .get("_uri")
                .or_else(|| wrapper.get("uri"))
                .and_then(|u| u.as_str())
                .or_else(|| data.get("uri").and_then(|u| u.as_str()))
                .unwrap_or("");
            let id = uri.strip_prefix("spotify:artist:").unwrap_or("").to_string();
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let name = data
                .pointer("/profile/name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let cover_url = cover_from_sources(data.pointer("/visuals/avatarImage/sources"));
            out.push(Artist { id, name, cover_url });
        }
    }
    Ok(out)
}

pub async fn set_artist_follow(
    client: &reqwest::Client,
    access_token: &str,
    artist_id: &str,
    follow: bool,
) -> Result<()> {
    if access_token.trim().is_empty() {
        return Err(anyhow!("Spotify access_token is empty"));
    }
    let clean_id = artist_id
        .trim()
        .strip_prefix("sp:")
        .unwrap_or(artist_id.trim());
    let clean_id = clean_id.strip_prefix("spotify:artist:").unwrap_or(clean_id);
    if clean_id.is_empty() || clean_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(anyhow!("Spotify: некорректный id артиста"));
    }

    let uri = format!("spotify:artist:{clean_id}");
    let (op, field) = if follow {
        ("addToLibrary", "addLibraryItems")
    } else {
        ("removeFromLibrary", "removeLibraryItems")
    };
    if let Ok(v) = pathfinder(
        client,
        access_token,
        op,
        H_LIB_MUT,
        json!({ "libraryItemUris": [uri] }),
    )
    .await
    {
        if check_mutation(&v, field).is_ok() {
            return Ok(());
        }
    }

    let method = if follow { reqwest::Method::PUT } else { reqwest::Method::DELETE };
    let resp = client
        .request(method, format!("{SP_API}/me/following"))
        .bearer_auth(access_token.trim())
        .timeout(API_TIMEOUT)
        .query(&[("type", "artist"), ("ids", clean_id)])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(api_error("follow artist", resp).await);
    }
    Ok(())
}

pub async fn get_color_lyrics(
    client: &reqwest::Client,
    access_token: &str,
    track_id: &str,
) -> Option<LyricsData> {
    if access_token.trim().is_empty() {
        return None;
    }
    let clean_id = clean_track_id(track_id);
    if clean_id.is_empty() || clean_id.contains(':') || clean_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let url = format!(
        "https://spclient.wg.spotify.com/color-lyrics/v2/track/{clean_id}?format=json&vocalRemoval=false&market=from_token"
    );
    let resp = client
        .get(&url)
        .timeout(API_TIMEOUT)
        .bearer_auth(access_token.trim())
        .header("app-platform", "WebPlayer")
        .header("Accept", "application/json")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    let lyr = json.get("lyrics")?;
    let sync_type = lyr.get("syncType").and_then(|s| s.as_str()).unwrap_or("");
    let raw_lines = lyr.get("lines").and_then(|l| l.as_array())?;
    let is_synced_type = sync_type == "LINE_SYNCED" || sync_type == "SYLLABLE_SYNCED";
    let mut parsed_entries: Vec<(LyricsLine, Option<u64>)> = Vec::new();
    let mut plain_lines: Vec<String> = Vec::new();

    for item in raw_lines {
        let text = item
            .get("words")
            .and_then(|w| w.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let is_pause_marker = text.is_empty() || text.chars().all(|c| "♪♫•.…- ".contains(c));
        if is_pause_marker && !is_synced_type {
            continue;
        }
        if !is_pause_marker {
            plain_lines.push(text.clone());
        }
        let start_ms = item
            .get("startTimeMs")
            .and_then(|v| {
                v.as_u64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
            })
            .unwrap_or(0);
        let end_ms = item.get("endTimeMs").and_then(|v| {
            v.as_u64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
        });
        let words: Vec<LyricsWord> = if is_pause_marker {
            Vec::new()
        } else {
            item.get("syllables")
                .and_then(|s| s.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|sy| {
                            let w_txt = sy.get("words").and_then(|w| w.as_str())?.trim();
                            if w_txt.is_empty() {
                                return None;
                            }
                            let t = sy
                                .get("startTimeMs")
                                .and_then(|v| {
                                    v.as_u64()
                                        .or_else(|| v.as_str().and_then(|s| s.parse::<u64>().ok()))
                                })
                                .unwrap_or(start_ms);
                            Some(LyricsWord {
                                time_ms: t,
                                text: w_txt.to_string(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        parsed_entries.push((
            LyricsLine {
                time_ms: start_ms,
                text: if is_pause_marker { String::new() } else { text },
                words,
            },
            end_ms,
        ));
    }

    let mut lines: Vec<LyricsLine> = Vec::with_capacity(parsed_entries.len());
    for (idx, (line, end_ms)) in parsed_entries.iter().enumerate() {
        lines.push(line.clone());
        if let Some(end_t) = end_ms {
            if *end_t > line.time_ms && !line.text.is_empty() {
                let next_start = parsed_entries.get(idx + 1).map(|(nl, _)| nl.time_ms);
                let gap = next_start.map(|ns| ns.saturating_sub(*end_t)).unwrap_or(1000);
                if gap > 600 {
                    lines.push(LyricsLine {
                        time_ms: *end_t,
                        text: String::new(),
                        words: Vec::new(),
                    });
                }
            }
        }
    }

    if plain_lines.is_empty() {
        return None;
    }
    let is_synced = is_synced_type && !lines.is_empty();
    Some(LyricsData {
        synced: is_synced,
        lines: if is_synced { lines } else { Vec::new() },
        plain: Some(plain_lines.join("\n")),
        source: "spotify".to_string(),
    })
}

async fn fetch_embed_album_detail(client: &reqwest::Client, clean_id: &str) -> Option<AlbumDetail> {
    let embed_url = format!("https://open.spotify.com/embed/album/{clean_id}");
    let mut html_opt: Option<String> = None;
    if let Ok(r) = client.get(&embed_url).timeout(API_TIMEOUT).send().await {
        if r.status().is_success() {
            html_opt = r.text().await.ok();
        }
    }
    if html_opt.is_none() {
        let eu_url = format!("https://volnamusic.online/proxy/eu?url=https%3A%2F%2Fopen.spotify.com%2Fembed%2Falbum%2F{clean_id}");
        if let Ok(r) = client.get(&eu_url).header("X-Volna-App", "desktop").timeout(API_TIMEOUT).send().await {
            if r.status().is_success() {
                html_opt = r.text().await.ok();
            }
        }
    }
    let html = html_opt?;
    let marker = "<script id=\"__NEXT_DATA__\" type=\"application/json\">";
    let start = html.find(marker)? + marker.len();
    let rest = &html[start..];
    let end = rest.find("</script>")?;
    let json: Value = serde_json::from_str(&rest[..end]).ok()?;
    let entity = json.pointer("/props/pageProps/state/data/entity")?;

    let title = entity.get("name").and_then(|v| v.as_str()).unwrap_or("Album").to_string();
    let artist_name = entity
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty())
        .or_else(|| entity.get("subtitle").and_then(|v| v.as_str()).map(|s| s.to_string()));
    let cover_url = entity
        .pointer("/visualIdentity/image/0/url")
        .or_else(|| entity.pointer("/coverArt/sources/0/url"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let tracks_arr = entity.get("trackList").and_then(|v| v.as_array())?;
    let mut tracks = Vec::with_capacity(tracks_arr.len());
    for (_idx, item) in tracks_arr.iter().enumerate() {
        let uri = item.get("uri").and_then(|v| v.as_str()).unwrap_or("");
        let tid = uri.rsplit(':').next().unwrap_or("").trim();
        if tid.is_empty() {
            continue;
        }
        let t_title = item.get("title").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
        let t_artists = item.get("subtitle").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let dur_ms = item.get("duration").and_then(|v| v.as_u64()).unwrap_or(0);
        let artist_label = if t_artists.is_empty() {
            artist_name.clone().unwrap_or_default()
        } else {
            t_artists
        };
        tracks.push(Track {
            id: format!("sp:{tid}"),
            source: TrackSource::Spotify,
            title: t_title,
            version: None,
            artists: vec![Artist {
                id: String::new(),
                name: artist_label,
                cover_url: None,
            }],
            album: Some(Album {
                id: clean_id.to_string(),
                title: title.clone(),
                artist_name: artist_name.clone(),
                year: None,
                release_date: None,
                genre: None,
                cover_url: cover_url.clone(),
                label: None,
            }),
            cover_url: cover_url.clone(),
            duration_ms: dur_ms,
            explicit: false,
            available: true,
            bitrate: None,
            codec: None,
            stream_url: None,
            background_video_url: None,
            share_url: Some(format!("https://open.spotify.com/track/{tid}")),
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        });
    }

    if tracks.is_empty() {
        return None;
    }

    Some(AlbumDetail {
        album: Album {
            id: clean_id.to_string(),
            title,
            artist_name,
            year: None,
            release_date: None,
            genre: None,
            cover_url,
            label: None,
        },
        tracks,
    })
}
