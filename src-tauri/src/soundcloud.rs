use crate::models::{Album, AlbumDetail, Artist, ArtistDetail, SoundCloudAccountInfo, Track, TrackSource};
use anyhow::{anyhow, Result};
use cbc::cipher::{
    block_padding::{NoPadding, Pkcs7},
    BlockDecryptMut, KeyIvInit,
};
use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;

const SC_API_V2: &str = "https://api-v2.soundcloud.com";

pub fn build_soundcloud_client(proxy_url: &str) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");

    let trimmed = proxy_url.trim();
    if !trimmed.is_empty() {
        let proxy = reqwest::Proxy::all(trimmed)?;
        builder = builder.proxy(proxy);
    }

    Ok(builder.build()?)
}

pub async fn discover_client_id(client: &reqwest::Client) -> Result<String> {
    let html = client.get("https://soundcloud.com/").send().await?.text().await?;
    let script_re = Regex::new(r#"src="(https://a-v2\.sndcdn\.com/assets/[^"]+\.js)""#)?;
    let cid_re = Regex::new(r#"client_id["']?\s*[:=]\s*["']([a-zA-Z0-9]{32})["']"#)?;

    let urls: Vec<String> = script_re
        .captures_iter(&html)
        .filter_map(|cap| cap.get(1).map(|m| m.as_str().to_string()))
        .collect();

    for js_url in urls.into_iter().rev() {
        if let Ok(resp) = client.get(&js_url).send().await {
            if let Ok(js) = resp.text().await {
                if let Some(cid) = cid_re.captures(&js).and_then(|c| c.get(1)) {
                    return Ok(cid.as_str().to_string());
                }
            }
        }
    }
    Err(anyhow!("Could not auto-discover SoundCloud client_id"))
}

pub async fn verify_token(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
) -> Result<SoundCloudAccountInfo> {
    if oauth_token.trim().is_empty() {
        return Err(anyhow!("SoundCloud oauth_token is empty"));
    }
    let mut req = client
        .get(format!("{SC_API_V2}/me"))
        .header("Authorization", format!("OAuth {oauth_token}"));
    if !client_id.trim().is_empty() {
        req = req.query(&[("client_id", client_id)]);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud /me status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let id = json
        .get("id")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| anyhow!("Missing SoundCloud user id"))?;
    let username = json
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("SoundCloud User")
        .to_string();
    let permalink = json
        .get("permalink")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let avatar_url = json
        .get("avatar_url")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    Ok(SoundCloudAccountInfo {
        id,
        username,
        permalink,
        avatar_url,
    })
}

/// Adds or removes a track from the user's SoundCloud favorites (track likes).
/// SoundCloud track ids are stored as "sc:<numeric>"; API v2 uses `/users/{id}/track_likes/{track_id}`
/// (with `/me/track_likes/{track_id}` and legacy `/users/{id}/favorites/{track_id}` as fallbacks).
pub async fn set_track_like(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    cookies: &str,
    user_id: u64,
    track_id: &str,
    liked: bool,
) -> Result<()> {
    if oauth_token.trim().is_empty() {
        return Err(anyhow!("SoundCloud oauth_token is empty"));
    }
    let raw_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
    if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(anyhow!("SoundCloud: некорректный id трека для лайка: {track_id}"));
    }
    let method = if liked { reqwest::Method::PUT } else { reqwest::Method::DELETE };
    let urls = [
        (format!("{SC_API_V2}/users/{user_id}/track_likes/{raw_id}"), false),
        (format!("{SC_API_V2}/me/track_likes/{raw_id}"), false),
        (format!("{SC_API_V2}/users/{user_id}/favorites/{raw_id}"), false),
        (format!("https://api-mobi.soundcloud.com/users/{user_id}/track_likes/{raw_id}"), true),
        (format!("https://api.soundcloud.com/me/likes/tracks/{raw_id}"), true),
    ];
    let mut last_err = String::new();
    let mut saw_captcha = false;
    for (url, is_mobile) in &urls {
        let mut req = client
            .request(method.clone(), url)
            .header("Authorization", format!("OAuth {oauth_token}"))
            .header("Accept", "application/json, text/javascript, */*; q=0.01");
        if *is_mobile {
            req = req.header("User-Agent", "SoundCloud/2024.11.07-release (Android 14)");
        } else {
            req = req
                .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                .header("Origin", "https://soundcloud.com")
                .header("Referer", "https://soundcloud.com/");
            if !cookies.trim().is_empty() {
                req = req.header("Cookie", cookies.trim());
            }
        }
        if !client_id.trim().is_empty() {
            req = req.query(&[("client_id", client_id)]);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("SoundCloud network error: {e}");
                continue;
            }
        };
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let code = status.as_u16();
        if !liked && code == 404 {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        if code == 403 && (body.contains("captcha") || body.contains("captcha-delivery")) {
            saw_captcha = true;
            last_err = "SC_CAPTCHA_REQUIRED".to_string();
            continue;
        }
        let short: String = body.chars().take(160).collect();
        last_err = format!(
            "SoundCloud favorite {} HTTP {}: {}",
            if liked { "add" } else { "remove" },
            code,
            short.trim()
        );
        if code != 404 && code != 405 && code != 403 && code != 429 && code < 500 {
            return Err(anyhow!(last_err));
        }
    }
    if saw_captcha {
        return Err(anyhow!("SC_CAPTCHA_REQUIRED"));
    }
    Err(anyhow!(last_err))
}

pub async fn get_liked_tracks(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    user_id: u64,
) -> Result<Vec<Track>> {
    let mut tracks = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut next_url: Option<String> = None;

    for page in 0..50 {
        let mut req = if let Some(ref url) = next_url {
            let mut r = client.get(url);
            if !url.contains("client_id=") && !client_id.trim().is_empty() {
                r = r.query(&[("client_id", client_id)]);
            }
            r
        } else {
            client
                .get(format!("{SC_API_V2}/users/{user_id}/track_likes"))
                .query(&[
                    ("client_id", client_id),
                    ("limit", "100"),
                    ("linked_partitioning", "1"),
                ])
        };
        if !oauth_token.trim().is_empty() {
            req = req.header("Authorization", format!("OAuth {oauth_token}"));
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            if page == 0 {
                return Err(anyhow!("SoundCloud track_likes status {}", resp.status()));
            }
            break;
        }
        let json: Value = resp.json().await?;
        let mut added = 0usize;
        if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
            for item in arr {
                if let Some(t_val) = item.get("track") {
                    if let Some(t) = parse_sc_track(t_val) {
                        if seen.insert(t.id.clone()) {
                            tracks.push(t);
                            added += 1;
                        }
                    }
                }
            }
        }
        next_url = json
            .get("next_href")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if next_url.is_none() || added == 0 {
            break;
        }
    }
    Ok(tracks)
}

pub async fn search_tracks(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    query: &str,
) -> Result<Vec<Track>> {
    if client_id.is_empty() {
        return Err(anyhow!("SoundCloud client_id is empty"));
    }

    let mut req = client
        .get(format!("{SC_API_V2}/search/tracks"))
        .query(&[
            ("q", query),
            ("client_id", client_id),
            ("limit", "25"),
            ("linked_partitioning", "1"),
        ]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;

    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud search status {}", resp.status()));
    }

    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
        for item in arr {
            if let Some(t) = parse_sc_track(item) {
                tracks.push(t);
            }
        }
    }
    Ok(tracks)
}

pub async fn get_related_tracks(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    track_id: &str,
    limit: usize,
) -> Result<Vec<Track>> {
    if client_id.is_empty() {
        return Err(anyhow!("SoundCloud client_id is empty"));
    }
    let clean_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
    if clean_id.is_empty() {
        return Ok(Vec::new());
    }
    let lim_str = limit.clamp(1, 50).to_string();
    let mut req = client
        .get(format!("{SC_API_V2}/tracks/{clean_id}/related"))
        .query(&[("client_id", client_id), ("limit", lim_str.as_str())]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud related status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
        for item in arr {
            if let Some(t) = parse_sc_track(item) {
                tracks.push(t);
            }
        }
    }
    Ok(tracks)
}

fn norm_artist_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn split_sc_artist_list(raw: &str) -> Vec<String> {
    let stop_re = Regex::new(r"(?i)\s*(?:[\(\[]\s*)?(?:\bprod\.?\b|\bprod\s+by\b|\bbeat\s+by\b|\bremix\b|\bslowed\b|\bsped\s+up\b|\bnightcore\b|\bbass\s+boosted\b|\||//).*$").unwrap();
    let cleaned = stop_re.replace(raw, "");
    let sep_re = Regex::new(r"(?i)\s*(?:,|&|;|×|\bfeat\.?\b|\bft\.?\b|\bfeaturing\b|\bwith\b|\bw/|\bw\.|/w\b)\s*|\s*\+\s*").unwrap();
    let mut out = Vec::new();
    for part in sep_re.split(cleaned.trim()) {
        let name = part
            .trim()
            .trim_start_matches('+')
            .trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | '"' | '\''))
            .trim();
        let low = name.to_lowercase();
        if name.chars().count() < 2
            || matches!(
                low.as_str(),
                "prod" | "remix" | "edit" | "vip" | "demo" | "snippet" | "leak" | "with"
            )
            || name.chars().all(|c| c.is_ascii_digit())
        {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

pub fn extract_sc_artists(v: &Value, raw_title: &str) -> Vec<Artist> {
    let user = v.get("user");
    let uploader_name = user
        .and_then(|u| u.get("username"))
        .and_then(|n| n.as_str())
        .unwrap_or("SoundCloud Artist")
        .trim()
        .to_string();
    let uploader_id = user
        .and_then(|u| u.get("id"))
        .and_then(|i| i.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_default();
    let uploader_key = norm_artist_key(&uploader_name);

    let mut artists: Vec<Artist> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut push_artist = |name: String, prefer_uploader_id: bool| {
        let key = name.trim().to_lowercase();
        if key.is_empty() || !seen.insert(key) {
            return;
        }
        let id = if prefer_uploader_id
            && !uploader_id.is_empty()
            && !uploader_key.is_empty()
            && norm_artist_key(&name) == uploader_key
        {
            uploader_id.clone()
        } else {
            format!("scname:{}", name.trim())
        };
        artists.push(Artist {
            id,
            name: name.trim().to_string(),
            cover_url: None,
        });
    };

    let pub_artist = v
        .pointer("/publisher_metadata/artist")
        .and_then(|x| x.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());

    if let Some(pa) = pub_artist {
        let parsed = split_sc_artist_list(pa);
        if parsed.is_empty() {
            push_artist(pa.to_string(), true);
        } else {
            for name in parsed {
                push_artist(name, true);
            }
        }
    } else {
        push_artist(uploader_name.clone(), true);
    }

    // Extract feats from title:
    // 1) Bracketed: (feat. A), [ft. A & B], (+akiko!), (+akiko! +boba)
    let bracket_re = Regex::new(r"(?i)[\(\[]\s*(?:(?:feat\.?|ft\.?|featuring|w/|/w|w\.|with)\s+|\+|w/|/w)([^\)\]]+)[\)\]]").unwrap();
    for cap in bracket_re.captures_iter(raw_title) {
        if let Some(m) = cap.get(1) {
            for name in split_sc_artist_list(m.as_str()) {
                push_artist(name, false);
            }
        }
    }

    // 2) Unbracketed after removing bracketed chunks: "track feat. A", "track +akiko!", "track + akiko! + boba"
    let without_brackets = Regex::new(r"[\(\[][^\)\]]*[\)\]]").unwrap().replace_all(raw_title, " ");
    let feat_tail_re = Regex::new(r"(?i)(?:^|\s)(?:(?:feat\.?|ft\.?|featuring|w/|/w|w\.|with)\s+|(?:w/|/w))([^\s].+)$").unwrap();
    if let Some(cap) = feat_tail_re.captures(&without_brackets) {
        if let Some(m) = cap.get(1) {
            for name in split_sc_artist_list(m.as_str()) {
                push_artist(name, false);
            }
        }
    }
    let plus_tail_re = Regex::new(r"(?:^|\s)\+\s*([^\s].+)$").unwrap();
    if let Some(cap) = plus_tail_re.captures(&without_brackets) {
        if let Some(m) = cap.get(1) {
            for name in split_sc_artist_list(m.as_str()) {
                push_artist(name, false);
            }
        }
    }

    artists
}

pub fn parse_sc_track(v: &Value) -> Option<Track> {
    let raw_id = v.get("id").and_then(|i| i.as_u64())?;
    let title = v
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or("Untitled")
        .to_string();
    let user = v.get("user");
    let artists = extract_sc_artists(v, &title);

    let cover_url = v
        .get("artwork_url")
        .and_then(|a| a.as_str())
        .or_else(|| user.and_then(|u| u.get("avatar_url")).and_then(|a| a.as_str()))
        .map(|u| u.replace("-large.", "-t500x500."));

    let full_dur = v.get("full_duration").and_then(|d| d.as_u64()).unwrap_or(0);
    let raw_dur = v.get("duration").and_then(|d| d.as_u64()).unwrap_or(0);
    let duration_ms = if full_dur > raw_dur { full_dur } else { raw_dur };

    // Pick transcoding in priority: non-encrypted progressive mpeg -> hls mpeg -> progressive -> hls -> fallback
    let transcoding_url = v
        .get("media")
        .and_then(|m| m.get("transcodings"))
        .and_then(|t| t.as_array())
        .and_then(|arr| {
            let pick = |proto: Option<&str>, mime_substr: Option<&str>, allow_encrypted: bool| {
                arr.iter().find(|tr| {
                    let p = tr
                        .get("format")
                        .and_then(|f| f.get("protocol"))
                        .and_then(|p| p.as_str());
                    let m = tr
                        .get("format")
                        .and_then(|f| f.get("mime_type"))
                        .and_then(|m| m.as_str())
                        .unwrap_or("");
                    let u = tr.get("url").and_then(|u| u.as_str()).unwrap_or("");
                    let is_enc = u.contains("encrypted") || m.contains("encrypted");
                    let is_opus = m.contains("opus");
                    !is_opus
                        && (allow_encrypted || !is_enc)
                        && proto.map(|pr| p == Some(pr)).unwrap_or(true)
                        && mime_substr.map(|sub| m.contains(sub)).unwrap_or(true)
                })
            };
            pick(Some("progressive"), Some("mpeg"), false)
                .or_else(|| pick(Some("hls"), Some("mpeg"), false))
                .or_else(|| pick(Some("progressive"), None, false))
                .or_else(|| pick(Some("hls"), None, false))
                .or_else(|| pick(None, None, true))
                .and_then(|tr| tr.get("url"))
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
        });

    Some(Track {
        id: format!("sc:{raw_id}"),
        source: TrackSource::Soundcloud,
        title,
        version: None,
        artists,
        album: None,
        cover_url,
        duration_ms,
        explicit: false,
        available: true,
        bitrate: Some(128),
        codec: Some("mp3".to_string()),
        stream_url: transcoding_url,
        background_video_url: None,
        share_url: v
            .get("permalink_url")
            .and_then(|u| u.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .or_else(|| {
                let user_p = v
                    .get("user")
                    .and_then(|u| u.get("permalink"))
                    .and_then(|p| p.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())?;
                let tr_p = v
                    .get("permalink")
                    .and_then(|p| p.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())?;
                Some(format!("https://soundcloud.com/{user_p}/{tr_p}"))
            }),
        play_count: v.get("playback_count").and_then(|x| x.as_u64()),
        fckcensor_applied: false,
        slopless: None,
    })
}

pub async fn resolve_stream_url(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    transcoding_url: &str,
    track_auth: Option<&str>,
) -> Result<String> {
    let mut query: Vec<(&str, &str)> = vec![("client_id", client_id)];
    if let Some(auth) = track_auth {
        if !auth.is_empty() {
            query.push(("track_authorization", auth));
        }
    }
    let mut req = client.get(transcoding_url).query(&query);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if !status.is_success() {
        return Err(anyhow!("SoundCloud stream HTTP {status}: {body}"));
    }
    let json: Value = serde_json::from_str(&body)?;
    json.get("url")
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow!("Missing SoundCloud resolved stream url ({body})"))
}

fn resolve_hls_url(base: Option<&reqwest::Url>, raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_string();
    }
    if let Some(b) = base {
        if let Ok(joined) = b.join(trimmed) {
            return joined.to_string();
        }
    }
    trimmed.to_string()
}

fn demux_mpeg_ts_audio(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 376 || data[0] != 0x47 || data[188] != 0x47 {
        return None;
    }
    let mut audio_pid: Option<u16> = None;
    let mut out = Vec::with_capacity(data.len());

    for pkt in data.chunks_exact(188) {
        if pkt[0] != 0x47 {
            continue;
        }
        let pusi = (pkt[1] & 0x40) != 0;
        let pid = (((pkt[1] & 0x1F) as u16) << 8) | (pkt[2] as u16);
        if pid == 0 || pid == 0x1FFF {
            continue;
        }
        let afc = (pkt[3] >> 4) & 0x03;
        if afc == 0 || afc == 2 {
            continue;
        }
        let mut offset = 4usize;
        if afc == 3 {
            let af_len = pkt[4] as usize;
            offset = 5 + af_len;
        }
        if offset >= 188 {
            continue;
        }
        let payload = &pkt[offset..];
        if pusi {
            if payload.len() >= 9
                && payload[0] == 0x00
                && payload[1] == 0x00
                && payload[2] == 0x01
            {
                let stream_id = payload[3];
                if (0xC0..=0xDF).contains(&stream_id) {
                    audio_pid = Some(pid);
                    let hdr_len = payload[8] as usize;
                    let es_start = 9 + hdr_len;
                    if es_start < payload.len() {
                        out.extend_from_slice(&payload[es_start..]);
                    }
                }
            }
        } else if audio_pid == Some(pid) {
            out.extend_from_slice(payload);
        }
    }

    if out.len() > 256 {
        Some(out)
    } else {
        None
    }
}

fn decrypt_aes128_cbc_segment(mut buf: Vec<u8>, key: &[u8; 16], iv: &[u8; 16]) -> Result<Vec<u8>> {
    if buf.is_empty() {
        return Ok(buf);
    }
    if buf.len() % 16 != 0 {
        return Err(anyhow!("Invalid AES-128 HLS segment length: {}", buf.len()));
    }
    let mut pkcs_buf = buf.clone();
    if let Ok(decrypted) = cbc::Decryptor::<aes::Aes128>::new_from_slices(key, iv)
        .map_err(|e| anyhow!("AES-128 init failed: {e}"))?
        .decrypt_padded_mut::<Pkcs7>(&mut pkcs_buf)
    {
        return Ok(decrypted.to_vec());
    }
    let decrypted = cbc::Decryptor::<aes::Aes128>::new_from_slices(key, iv)
        .map_err(|e| anyhow!("AES-128 init failed: {e}"))?
        .decrypt_padded_mut::<NoPadding>(&mut buf)
        .map_err(|e| anyhow!("AES-128 decrypt failed: {e}"))?;
    Ok(decrypted.to_vec())
}

async fn download_media_or_hls(client: &reqwest::Client, media_url: &str) -> Result<Vec<u8>> {
    let resp = client.get(media_url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud media HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await?.to_vec();

    if media_url.contains(".m3u8") || bytes.starts_with(b"#EXTM3U") {
        let mut active_url = media_url.to_string();
        let mut playlist = String::from_utf8_lossy(&bytes).to_string();

        // Follow master playlist (#EXT-X-STREAM-INF) if present
        if playlist.contains("#EXT-X-STREAM-INF") {
            let base = reqwest::Url::parse(&active_url).ok();
            if let Some(variant_raw) = playlist
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
            {
                active_url = resolve_hls_url(base.as_ref(), variant_raw);
                let vresp = client.get(&active_url).send().await?;
                if !vresp.status().is_success() {
                    return Err(anyhow!("SoundCloud HLS variant HTTP {}", vresp.status()));
                }
                let vbytes = vresp.bytes().await?.to_vec();
                playlist = String::from_utf8_lossy(&vbytes).to_string();
            }
        }

        #[derive(Clone)]
        struct HlsKeySpec {
            uri: String,
            iv: Option<[u8; 16]>,
        }

        fn parse_ext_x_key(rest: &str, base: Option<&reqwest::Url>) -> Result<Option<HlsKeySpec>> {
            let method = rest
                .split(',')
                .find_map(|part| part.trim().strip_prefix("METHOD="))
                .map(|m| m.trim_matches('"').trim())
                .unwrap_or("");
            if method.eq_ignore_ascii_case("NONE") || method.is_empty() {
                return Ok(None);
            }
            if !method.eq_ignore_ascii_case("AES-128") {
                return Err(anyhow!("Поток SoundCloud защищён неподдерживаемым шифрованием"));
            }
            let uri_raw = rest
                .find("URI=\"")
                .and_then(|start| {
                    let after = &rest[start + 5..];
                    after.find('"').map(|end| &after[..end])
                })
                .ok_or_else(|| anyhow!("В HLS-потоке SoundCloud отсутствует URI ключа"))?;
            let uri = resolve_hls_url(base, uri_raw);

            let iv = rest.split(',').find_map(|part| {
                let val = part.trim().strip_prefix("IV=")?;
                let hex_str = val.trim().trim_start_matches("0x").trim_start_matches("0X");
                let padded = format!("{hex_str:0>32}");
                let decoded = hex::decode(&padded).ok()?;
                if decoded.len() == 16 {
                    let mut arr = [0u8; 16];
                    arr.copy_from_slice(&decoded);
                    Some(arr)
                } else {
                    None
                }
            });

            Ok(Some(HlsKeySpec { uri, iv }))
        }

        let base = reqwest::Url::parse(&active_url).ok();
        let mut init_url: Option<String> = None;
        let mut media_seq: u64 = 0;
        let mut current_key: Option<HlsKeySpec> = None;
        let mut segs: Vec<(String, u64, Option<HlsKeySpec>)> = Vec::new();
        for line in playlist.lines().map(str::trim) {
            if line.is_empty() {
                continue;
            }
            if let Some(seq_str) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
                if let Ok(parsed) = seq_str.trim().parse::<u64>() {
                    media_seq = parsed;
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
                current_key = parse_ext_x_key(rest, base.as_ref())?;
                continue;
            }
            if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
                if let Some(start) = rest.find("URI=\"") {
                    let after = &rest[start + 5..];
                    if let Some(end) = after.find('"') {
                        init_url = Some(resolve_hls_url(base.as_ref(), &after[..end]));
                    }
                }
            } else if !line.starts_with('#') {
                let seq_num = media_seq + segs.len() as u64;
                segs.push((resolve_hls_url(base.as_ref(), line), seq_num, current_key.clone()));
            }
        }

        if segs.is_empty() {
            return Err(anyhow!("Empty SoundCloud HLS playlist"));
        }

        let mut key_cache: HashMap<String, [u8; 16]> = HashMap::new();
        for (_, _, key_opt) in &segs {
            if let Some(spec) = key_opt {
                if !key_cache.contains_key(&spec.uri) {
                    let kresp = client.get(&spec.uri).send().await?;
                    if !kresp.status().is_success() {
                        return Err(anyhow!("SoundCloud HLS key HTTP {}", kresp.status()));
                    }
                    let kbytes = kresp.bytes().await?;
                    if kbytes.len() != 16 {
                        return Err(anyhow!("Invalid SoundCloud HLS key length: {}", kbytes.len()));
                    }
                    let mut arr = [0u8; 16];
                    arr.copy_from_slice(&kbytes);
                    key_cache.insert(spec.uri.clone(), arr);
                }
            }
        }

        let mut out = Vec::new();
        if let Some(init) = init_url {
            let init_resp = client.get(&init).send().await?;
            if !init_resp.status().is_success() {
                return Err(anyhow!("SoundCloud HLS init HTTP {}", init_resp.status()));
            }
            let b = init_resp.bytes().await?;
            out.extend_from_slice(&b);
        }
        for chunk in segs.chunks(16) {
            let mut handles = Vec::with_capacity(chunk.len());
            for (seg, seq_num, key_opt) in chunk {
                let c = client.clone();
                let u = seg.clone();
                let seq = *seq_num;
                let kspec = key_opt.clone().and_then(|s| {
                    key_cache.get(&s.uri).map(|k| (*k, s.iv))
                });
                handles.push(tokio::spawn(async move {
                    let resp = c
                        .get(&u)
                        .timeout(std::time::Duration::from_secs(12))
                        .send()
                        .await?;
                    if !resp.status().is_success() {
                        return Err(anyhow!("SoundCloud HLS seg HTTP {}", resp.status()));
                    }
                    let mut b = resp.bytes().await?.to_vec();
                    if let Some((key, iv_opt)) = kspec {
                        let iv = iv_opt.unwrap_or_else(|| (seq as u128).to_be_bytes());
                        b = decrypt_aes128_cbc_segment(b, &key, &iv)?;
                    }
                    Ok::<Vec<u8>, anyhow::Error>(b)
                }));
            }
            for h in handles {
                let seg_bytes = h.await.map_err(|e| anyhow!("{e}"))??;
                out.extend_from_slice(&seg_bytes);
            }
        }
        if let Some(demuxed) = demux_mpeg_ts_audio(&out) {
            return Ok(demuxed);
        }
        return Ok(out);
    }

    if let Some(demuxed) = demux_mpeg_ts_audio(&bytes) {
        return Ok(demuxed);
    }
    Ok(bytes)
}

pub async fn fetch_track_audio_bytes_with_fallback(
    client: &reqwest::Client,
    alt_client: Option<&reqwest::Client>,
    client_id: &str,
    oauth_token: &str,
    track_id: &str,
    fallback_transcoding_url: Option<&str>,
) -> Result<(Vec<u8>, String)> {
    let raw_id = track_id.strip_prefix("sc:").unwrap_or(track_id);

    let mut active_cid = client_id.to_string();
    let fetch_track = |c: &reqwest::Client, cid_val: &str, tok_val: &str| {
        let mut r = c
            .get(format!("{SC_API_V2}/tracks/{raw_id}"))
            .timeout(std::time::Duration::from_secs(7))
            .query(&[("client_id", cid_val)]);
        if !tok_val.trim().is_empty() {
            r = r.header("Authorization", format!("OAuth {tok_val}"));
        }
        r
    };

    let mut candidates: Vec<(String, String)> = Vec::new();
    let mut track_auth: Option<String> = None;

    let mut api_client = client;
    let mut resp_opt = fetch_track(api_client, &active_cid, oauth_token).send().await.ok();
    if !oauth_token.trim().is_empty()
        && resp_opt
            .as_ref()
            .is_some_and(|r| r.status().as_u16() == 401 || r.status().as_u16() == 403)
    {
        if let Ok(r) = fetch_track(api_client, &active_cid, "").send().await {
            resp_opt = Some(r);
        }
    }
    if resp_opt.as_ref().is_none_or(|r| !r.status().is_success()) {
        if let Some(alt) = alt_client {
            if let Ok(r) = fetch_track(alt, &active_cid, oauth_token).send().await {
                if r.status().is_success() {
                    api_client = alt;
                    resp_opt = Some(r);
                } else if !oauth_token.trim().is_empty()
                    && (r.status().as_u16() == 401 || r.status().as_u16() == 403)
                {
                    if let Ok(r2) = fetch_track(alt, &active_cid, "").send().await {
                        api_client = alt;
                        resp_opt = Some(r2);
                    } else {
                        api_client = alt;
                        resp_opt = Some(r);
                    }
                } else if resp_opt.is_none() {
                    api_client = alt;
                    resp_opt = Some(r);
                }
            }
        }
    }
    if resp_opt
        .as_ref()
        .is_some_and(|r| r.status().as_u16() == 401 || r.status().as_u16() == 403)
    {
        let fresh = match discover_client_id(api_client).await {
            Ok(c) if !c.is_empty() => Ok(c),
            _ => match alt_client {
                Some(alt) => discover_client_id(alt).await,
                None => Err(anyhow!("no cid")),
            },
        };
        if let Ok(fresh_cid) = fresh {
            active_cid = fresh_cid;
            let retry = fetch_track(api_client, &active_cid, oauth_token).send().await.ok();
            if !oauth_token.trim().is_empty()
                && retry
                    .as_ref()
                    .is_some_and(|r| r.status().as_u16() == 401 || r.status().as_u16() == 403)
            {
                resp_opt = fetch_track(api_client, &active_cid, "").send().await.ok().or(retry);
            } else {
                resp_opt = retry.or(resp_opt);
            }
        }
    }

    if let Some(resp) = resp_opt {
        if resp.status().is_success() {
            if let Ok(v) = resp.json::<Value>().await {
                track_auth = v
                    .get("track_authorization")
                    .and_then(|x| x.as_str())
                    .map(|s| s.to_string());

                if let Some(arr) = v
                    .get("media")
                    .and_then(|m| m.get("transcodings"))
                    .and_then(|t| t.as_array())
                {
                    let mut scored: Vec<(u8, String, String)> = Vec::new();
                    for tr in arr {
                        let Some(u) = tr.get("url").and_then(|x| x.as_str()) else {
                            continue;
                        };
                        let proto = tr
                            .get("format")
                            .and_then(|f| f.get("protocol"))
                            .and_then(|p| p.as_str())
                            .unwrap_or("");
                        let mime = tr
                            .get("format")
                            .and_then(|f| f.get("mime_type"))
                            .and_then(|m| m.as_str())
                            .unwrap_or("");
                        let is_encrypted = u.contains("encrypted") || mime.contains("encrypted");
                        let (prio, codec) = if is_encrypted && (mime.contains("mpeg") || mime.contains("mp3")) {
                            (8, "mp3")
                        } else if is_encrypted {
                            (9, "m4a")
                        } else if mime.contains("opus") {
                            (10, "ogg")
                        } else if proto == "progressive" && (mime.contains("mpeg") || mime.contains("mp3")) {
                            (0, "mp3")
                        } else if proto == "hls" && (mime.contains("mpeg") || mime.contains("mp3")) {
                            (1, "mp3")
                        } else if proto == "progressive" && (mime.contains("mp4") || mime.contains("aac") || mime.contains("m4a")) {
                            (2, "m4a")
                        } else if proto == "hls" && (mime.contains("mp4") || mime.contains("aac") || mime.contains("m4a")) {
                            (3, "m4a")
                        } else if mime.contains("flac") {
                            (4, "flac")
                        } else if mime.contains("vorbis") {
                            (5, "ogg")
                        } else if proto == "progressive" {
                            (6, "mp3")
                        } else {
                            (7, "m4a")
                        };
                        scored.push((prio, u.to_string(), codec.to_string()));
                    }
                    scored.sort_by_key(|x| x.0);
                    for (_, u, c) in scored {
                        candidates.push((u, c));
                    }
                }
            }
        }
    }

    if candidates.is_empty() {
        if let Some(fb) = fallback_transcoding_url {
            candidates.push((fb.to_string(), "mp3".to_string()));
        }
    }

    let mut last_err = anyhow!("SoundCloud stream unavailable");
    for (url, codec) in candidates {
        let mut used_client = api_client;
        let res = resolve_stream_url(
            used_client,
            &active_cid,
            oauth_token,
            &url,
            track_auth.as_deref(),
        )
        .await;
        let media_url = match res {
            Ok(m) => m,
            Err(e) => {
                if !oauth_token.trim().is_empty() {
                    match resolve_stream_url(used_client, &active_cid, "", &url, track_auth.as_deref())
                        .await
                    {
                        Ok(m) => m,
                        Err(e2) => {
                            if let Some(alt) = alt_client {
                                used_client = alt;
                                match resolve_stream_url(alt, &active_cid, oauth_token, &url, track_auth.as_deref()).await {
                                    Ok(m) => m,
                                    Err(e3) => {
                                        last_err = e3;
                                        continue;
                                    }
                                }
                            } else {
                                last_err = e2;
                                continue;
                            }
                        }
                    }
                } else if let Some(alt) = alt_client {
                    used_client = alt;
                    match resolve_stream_url(alt, &active_cid, "", &url, track_auth.as_deref()).await {
                        Ok(m) => m,
                        Err(e2) => {
                            last_err = e2;
                            continue;
                        }
                    }
                } else {
                    last_err = e;
                    continue;
                }
            }
        };

        let dl_res = match download_media_or_hls(used_client, &media_url).await {
            Ok(b) => Ok(b),
            Err(e1) => {
                let fb = if std::ptr::eq(used_client, client) {
                    alt_client
                } else {
                    Some(client)
                };
                if let Some(c2) = fb {
                    download_media_or_hls(c2, &media_url).await.map_err(|_| e1)
                } else {
                    Err(e1)
                }
            }
        };

        match dl_res {
            Ok(bytes) => {
                if crate::audio::probe_playable(&bytes, Some(&codec)) {
                    return Ok((bytes, codec));
                }
                last_err = anyhow!("Stream format '{codec}' unsupported by decoder, trying next");
            }
            Err(e) => last_err = e,
        }
    }

    // EU VPS (Amsterdam) fallback for geo-blocked / ISP-blocked SoundCloud tracks
    if let Ok(direct_c) = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(20))
        .build()
    {
        if let Ok(resp) = direct_c
            .get("https://eu.volnamusic.online/music/resolve")
            .query(&[("id", format!("sc:{raw_id}"))])
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    if let Some(u) = val.get("url").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
                        let resolved_bytes = if u.starts_with('/') {
                            match direct_c.get(format!("https://eu.volnamusic.online{u}")).send().await {
                                Ok(r) if r.status().is_success() => r.bytes().await.ok().map(|b| b.to_vec()),
                                _ => None,
                            }
                        } else {
                            match download_media_or_hls(client, u).await {
                                Ok(b) => Some(b),
                                Err(_) => match alt_client {
                                    Some(alt) => match download_media_or_hls(alt, u).await {
                                        Ok(b) => Some(b),
                                        Err(_) => download_media_or_hls(&direct_c, u).await.ok(),
                                    },
                                    None => download_media_or_hls(&direct_c, u).await.ok(),
                                },
                            }
                        };
                        if let Some(bytes) = resolved_bytes {
                            if crate::audio::probe_playable(&bytes, Some("mp3")) {
                                return Ok((bytes, "mp3".to_string()));
                            }
                        }
                    }
                }
            }
        }
    }

    Err(last_err)
}

pub async fn get_artist_detail(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    user_id: &str,
) -> Result<ArtistDetail> {
    let resolved_id = if let Some(name) = user_id.strip_prefix("scname:") {
        search_artist_id(client, client_id, oauth_token, name)
            .await?
            .ok_or_else(|| anyhow!("Артист «{name}» не найден на SoundCloud"))?
    } else {
        user_id.to_string()
    };

    let mut u_req = client
        .get(format!("{SC_API_V2}/users/{resolved_id}"))
        .query(&[("client_id", client_id)]);
    let mut t_req = client
        .get(format!("{SC_API_V2}/users/{resolved_id}/tracks"))
        .query(&[("client_id", client_id), ("limit", "40")]);
    let mut alb_req = client
        .get(format!("{SC_API_V2}/users/{resolved_id}/albums"))
        .query(&[("client_id", client_id), ("limit", "30")]);
    let mut pl_req = client
        .get(format!("{SC_API_V2}/users/{resolved_id}/playlists_without_albums"))
        .query(&[("client_id", client_id), ("limit", "30")]);
    if !oauth_token.trim().is_empty() {
        let auth = format!("OAuth {oauth_token}");
        u_req = u_req.header("Authorization", &auth);
        t_req = t_req.header("Authorization", &auth);
        alb_req = alb_req.header("Authorization", &auth);
        pl_req = pl_req.header("Authorization", &auth);
    }

    let (u_resp, t_resp, alb_resp, pl_resp) =
        tokio::join!(u_req.send(), t_req.send(), alb_req.send(), pl_req.send());
    let u_json: Value = u_resp?.json().await?;
    let t_json: Value = t_resp?.json().await?;
    let alb_json: Option<Value> = match alb_resp {
        Ok(r) if r.status().is_success() => r.json().await.ok(),
        _ => None,
    };
    let pl_json: Option<Value> = match pl_resp {
        Ok(r) if r.status().is_success() => r.json().await.ok(),
        _ => None,
    };

    let name = u_json
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or("SoundCloud Artist")
        .to_string();
    let cover_url = u_json
        .get("avatar_url")
        .and_then(|v| v.as_str())
        .map(|s| s.replace("-large.", "-t500x500."));
    let description = u_json
        .get("description")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let followers = u_json.get("followers_count").and_then(|v| v.as_u64());

    let mut top_tracks = Vec::new();
    let mut featured_releases = Vec::new();
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    if let Some(arr) = t_json.get("collection").and_then(|c| c.as_array()) {
        for item in arr {
            if let Some(t) = parse_sc_track(item) {
                if featured_releases.len() < 3 {
                    let rdate = item
                        .get("release_date")
                        .or_else(|| item.get("display_date"))
                        .or_else(|| item.get("created_at"))
                        .and_then(|v| v.as_str())
                        .map(|s| s.chars().take(10).collect::<String>());
                    let upcoming = rdate
                        .as_deref()
                        .map(|d| d.len() >= 10 && d > today.as_str())
                        .unwrap_or(false);
                    featured_releases.push(crate::models::ArtistReleaseCard {
                        id: t.id.clone(),
                        source: TrackSource::Soundcloud,
                        title: t.title.clone(),
                        artist_name: name.clone(),
                        cover_url: t.cover_url.clone(),
                        release_type: "Трек".to_string(),
                        release_date: rdate,
                        upcoming,
                        track: Some(t.clone()),
                    });
                }
                top_tracks.push(t);
            }
        }
    }

    let likes_count = u_json.get("likes_count").and_then(|v| v.as_u64());
    let tracks_count = u_json
        .get("track_count")
        .and_then(|v| v.as_u64())
        .map(|n| n as u32)
        .or(Some(top_tracks.len() as u32));

    let mut photos: Vec<String> = Vec::new();
    if let Some(ref c) = cover_url {
        photos.push(c.clone());
    }
    if let Some(arr) = u_json.pointer("/visuals/visuals").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(vu) = item.get("visual_url").and_then(|v| v.as_str()).map(str::trim) {
                if !vu.is_empty() && !photos.contains(&vu.to_string()) {
                    photos.push(vu.to_string());
                }
            }
        }
    }

    let mut albums: Vec<Album> = Vec::new();
    let mut seen_pl: std::collections::HashSet<u64> = std::collections::HashSet::new();
    let mut collect_sets = |json_opt: Option<Value>, default_is_album: bool| {
        let Some(j) = json_opt else { return };
        let Some(arr) = j.get("collection").and_then(|c| c.as_array()) else {
            return;
        };
        for item in arr {
            let Some(pl_id) = item.get("id").and_then(|i| i.as_u64()) else {
                continue;
            };
            if !seen_pl.insert(pl_id) {
                continue;
            }
            let pl_title = item
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("Playlist")
                .to_string();
            let is_album = item
                .get("is_album")
                .and_then(|b| b.as_bool())
                .unwrap_or(default_is_album);
            let rdate = item
                .get("release_date")
                .or_else(|| item.get("display_date"))
                .or_else(|| item.get("created_at"))
                .and_then(|v| v.as_str())
                .map(|s| s.chars().take(10).collect::<String>());
            let year = rdate
                .as_deref()
                .and_then(|d| d.get(..4))
                .and_then(|y| y.parse::<i32>().ok());
            let first_track_art = item
                .get("tracks")
                .and_then(|t| t.as_array())
                .and_then(|arr| arr.first())
                .and_then(|t| t.get("artwork_url"))
                .and_then(|a| a.as_str());
            let pl_cover = item
                .get("artwork_url")
                .and_then(|a| a.as_str())
                .or(first_track_art)
                .map(|s| s.replace("-large.", "-t500x500."))
                .or_else(|| cover_url.clone());
            let pl_artist = item
                .pointer("/user/username")
                .and_then(|u| u.as_str())
                .map(|s| s.to_string())
                .or_else(|| Some(name.clone()));
            albums.push(Album {
                id: format!("scpl:{pl_id}"),
                title: pl_title,
                artist_name: pl_artist,
                year,
                release_date: rdate,
                genre: Some(if is_album { "Альбом" } else { "Плейлист" }.to_string()),
                cover_url: pl_cover,
                label: None,
            });
        }
    };
    collect_sets(alb_json, true);
    collect_sets(pl_json, false);

    let albums_count = if albums.is_empty() {
        None
    } else {
        Some(albums.len() as u32)
    };

    Ok(ArtistDetail {
        id: resolved_id,
        source: TrackSource::Soundcloud,
        name,
        cover_url,
        description,
        genres: vec![],
        followers,
        monthly_listeners: None,
        likes_count,
        albums_count,
        tracks_count,
        top_tracks,
        albums,
        featured_releases,
        similar_artists: vec![],
        photos,
    })
}

pub async fn get_playlist_as_album(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    playlist_id: &str,
) -> Result<AlbumDetail> {
    let clean_id = playlist_id.trim().strip_prefix("scpl:").unwrap_or(playlist_id.trim());
    let mut req = client
        .get(format!("{SC_API_V2}/playlists/{clean_id}"))
        .query(&[("client_id", client_id), ("representation", "full")]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud playlist status {}", resp.status()));
    }
    let json: Value = resp.json().await?;

    let title = json
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or("Playlist")
        .to_string();
    let is_album = json.get("is_album").and_then(|b| b.as_bool()).unwrap_or(false);
    let artist_name = json
        .pointer("/user/username")
        .and_then(|u| u.as_str())
        .map(|s| s.to_string());
    let rdate = json
        .get("release_date")
        .or_else(|| json.get("display_date"))
        .or_else(|| json.get("created_at"))
        .and_then(|v| v.as_str())
        .map(|s| s.chars().take(10).collect::<String>());
    let year = rdate
        .as_deref()
        .and_then(|d| d.get(..4))
        .and_then(|y| y.parse::<i32>().ok());
    let cover_url = json
        .get("artwork_url")
        .and_then(|a| a.as_str())
        .or_else(|| json.pointer("/user/avatar_url").and_then(|a| a.as_str()))
        .map(|s| s.replace("-large.", "-t500x500."));

    let album = Album {
        id: format!("scpl:{clean_id}"),
        title,
        artist_name,
        year,
        release_date: rdate,
        genre: Some(if is_album { "Альбом" } else { "Плейлист" }.to_string()),
        cover_url: cover_url.clone(),
        label: None,
    };

    let mut ordered_ids: Vec<u64> = Vec::new();
    let mut parsed_map: HashMap<u64, Track> = HashMap::new();
    let mut missing_ids: Vec<u64> = Vec::new();

    if let Some(arr) = json.get("tracks").and_then(|t| t.as_array()) {
        for item in arr {
            let Some(tid) = item.get("id").and_then(|i| i.as_u64()) else {
                continue;
            };
            ordered_ids.push(tid);
            let has_media = item.pointer("/media/transcodings").and_then(|m| m.as_array()).is_some();
            let has_title = item.get("title").and_then(|t| t.as_str()).is_some();
            if has_title && has_media {
                if let Some(t) = parse_sc_track(item) {
                    parsed_map.insert(tid, t);
                    continue;
                }
            }
            missing_ids.push(tid);
        }
    }

    for chunk in missing_ids.chunks(50) {
        let ids_str = chunk
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut t_req = client
            .get(format!("{SC_API_V2}/tracks"))
            .query(&[("ids", ids_str.as_str()), ("client_id", client_id)]);
        if !oauth_token.trim().is_empty() {
            t_req = t_req.header("Authorization", format!("OAuth {oauth_token}"));
        }
        if let Ok(t_resp) = t_req.send().await {
            if t_resp.status().is_success() {
                if let Ok(arr) = t_resp.json::<Vec<Value>>().await {
                    for item in arr {
                        if let Some(tid) = item.get("id").and_then(|i| i.as_u64()) {
                            if let Some(t) = parse_sc_track(&item) {
                                parsed_map.insert(tid, t);
                            }
                        }
                    }
                }
            }
        }
    }

    let mut tracks = Vec::new();
    for tid in ordered_ids {
        if let Some(mut t) = parsed_map.remove(&tid) {
            if t.album.is_none() {
                t.album = Some(album.clone());
            }
            if t.cover_url.is_none() {
                t.cover_url = album.cover_url.clone();
            }
            tracks.push(t);
        }
    }

    Ok(AlbumDetail { album, tracks })
}

pub async fn get_user_likes_as_album(
    client: &reqwest::Client,
    alt_client: Option<&reqwest::Client>,
    client_id: &str,
    oauth_token: &str,
    user_id: &str,
) -> Result<AlbumDetail> {
    let clean_uid = user_id.trim_start_matches("sc_likes:").trim();
    let mut active_cid = client_id.to_string();
    if active_cid.trim().is_empty() {
        if let Ok(found) = discover_client_id(client).await {
            active_cid = found;
        } else if let Some(alt) = alt_client {
            if let Ok(found) = discover_client_id(alt).await {
                active_cid = found;
            }
        }
    }

    let send_get = |c: &reqwest::Client, url: &str, cid_val: &str, limit: Option<&str>| {
        let mut r = c.get(url).query(&[("client_id", cid_val)]);
        if let Some(lim) = limit {
            r = r.query(&[("limit", lim)]);
        }
        if !oauth_token.trim().is_empty() {
            r = r.header("Authorization", format!("OAuth {oauth_token}"));
        }
        r
    };

    let user_url = format!("{SC_API_V2}/users/{clean_uid}");
    let mut api_client = client;
    let mut u_resp = send_get(api_client, &user_url, &active_cid, None).send().await;
    if u_resp.is_err() {
        if let Some(alt) = alt_client {
            api_client = alt;
            u_resp = send_get(api_client, &user_url, &active_cid, None).send().await;
        }
    }
    let mut username = format!("User {clean_uid}");
    let mut avatar_url: Option<String> = None;
    if let Ok(resp) = u_resp {
        if resp.status().is_success() {
            if let Ok(ujson) = resp.json::<Value>().await {
                if let Some(name) = ujson.get("username").and_then(|v| v.as_str()) {
                    if !name.trim().is_empty() {
                        username = name.trim().to_string();
                    }
                }
                avatar_url = ujson
                    .get("avatar_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.replace("-large.", "-t500x500."));
            }
        }
    }

    let likes_url = format!("{SC_API_V2}/users/{clean_uid}/track_likes");
    let mut l_resp = send_get(api_client, &likes_url, &active_cid, Some("100")).send().await?;
    if l_resp.status().as_u16() == 401 || l_resp.status().as_u16() == 403 {
        if let Ok(fresh_cid) = discover_client_id(api_client).await {
            active_cid = fresh_cid;
            l_resp = send_get(api_client, &likes_url, &active_cid, Some("100")).send().await?;
        }
    }
    if !l_resp.status().is_success() {
        return Err(anyhow!("SoundCloud user likes HTTP {}", l_resp.status()));
    }
    let ljson = l_resp.json::<Value>().await?;
    let mut tracks = Vec::new();
    if let Some(coll) = ljson.get("collection").and_then(|v| v.as_array()) {
        for item in coll {
            let t_val = item.get("track").unwrap_or(item);
            if let Some(t) = parse_sc_track(t_val) {
                tracks.push(t);
            }
        }
    }

    let album = Album {
        id: format!("sc_likes:{clean_uid}"),
        title: format!("Лайки {username}"),
        artist_name: Some(username),
        year: None,
        release_date: None,
        genre: Some("Лайки SoundCloud".to_string()),
        cover_url: avatar_url,
        label: None,
    };

    Ok(AlbumDetail { album, tracks })
}

pub async fn search_artist_id(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    name: &str,
) -> Result<Option<String>> {
    let q = name.trim();
    if client_id.is_empty() || q.is_empty() {
        return Ok(None);
    }
    let mut req = client
        .get(format!("{SC_API_V2}/search/users"))
        .query(&[("q", q), ("limit", "10"), ("client_id", client_id)]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Ok(None);
    }
    let json: Value = resp.json().await?;
    let Some(arr) = json.get("collection").and_then(|c| c.as_array()) else {
        return Ok(None);
    };
    let needle = q.to_lowercase();
    let needle_norm = norm_artist_key(q);
    let mut exact: Option<(String, u64)> = None;
    let mut contains: Option<(String, u64)> = None;
    let mut first: Option<String> = None;

    for item in arr {
        let Some(id_num) = item.get("id").and_then(|i| i.as_u64()) else {
            continue;
        };
        let id = id_num.to_string();
        if first.is_none() {
            first = Some(id.clone());
        }
        let uname = item
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let permalink = item
            .get("permalink")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let uname_norm = norm_artist_key(&uname);
        let followers = item.get("followers_count").and_then(|v| v.as_u64()).unwrap_or(0);
        if uname == needle || permalink == needle || (!needle_norm.is_empty() && uname_norm == needle_norm) {
            if exact.as_ref().is_none_or(|(_, f)| followers > *f) {
                exact = Some((id, followers));
            }
        } else if (uname.contains(&needle) || needle.contains(&uname) || (!needle_norm.is_empty() && uname_norm.contains(&needle_norm)))
            && contains.as_ref().is_none_or(|(_, f)| followers > *f)
        {
            contains = Some((id, followers));
        }
    }

    Ok(exact
        .map(|(id, _)| id)
        .or_else(|| contains.map(|(id, _)| id))
        .or(first))
}

pub async fn search_artists(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Artist>> {
    let q = query.trim();
    if client_id.is_empty() || q.is_empty() {
        return Ok(Vec::new());
    }
    let lim = limit.clamp(1, 20).to_string();
    let mut req = client
        .get(format!("{SC_API_V2}/search/users"))
        .query(&[("q", q), ("limit", lim.as_str()), ("client_id", client_id)]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Ok(Vec::new());
    }
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
        for item in arr.iter().take(limit) {
            let Some(id_num) = item.get("id").and_then(|i| i.as_u64()) else {
                continue;
            };
            let id = id_num.to_string();
            if !seen.insert(id.clone()) {
                continue;
            }
            let name = item
                .get("username")
                .and_then(|v| v.as_str())
                .unwrap_or("SoundCloud Artist")
                .trim()
                .to_string();
            let cover_url = item
                .get("avatar_url")
                .and_then(|v| v.as_str())
                .map(|s| s.replace("-large.", "-t500x500."));
            out.push(Artist { id, name, cover_url });
        }
    }
    Ok(out)
}

pub async fn get_track(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    track_id: &str,
) -> Option<Track> {
    let raw_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
    if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut req = client
        .get(format!("{SC_API_V2}/tracks/{raw_id}"))
        .query(&[("client_id", client_id)]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    parse_sc_track(&json)
}

pub async fn get_track_description(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    track_id: &str,
) -> Option<String> {
    let raw_id = track_id.strip_prefix("sc:").unwrap_or(track_id);
    let mut req = client
        .get(format!("{SC_API_V2}/tracks/{raw_id}"))
        .query(&[("client_id", client_id)]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    let desc = json.get("description")?.as_str()?.trim();
    let lines: Vec<&str> = desc.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() < 4 || desc.len() < 60 {
        return None;
    }
    let url_lines = lines.iter().filter(|l| l.starts_with("http://") || l.starts_with("https://")).count();
    if url_lines * 2 >= lines.len() {
        return None;
    }
    Some(desc.to_string())
}

pub async fn get_followed_artists(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    user_id: u64,
) -> Result<Vec<Artist>> {
    if oauth_token.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut next_url: Option<String> = None;

    for page in 0..50 {
        let req = if let Some(ref url) = next_url {
            let mut r = client
                .get(url)
                .header("Authorization", format!("OAuth {oauth_token}"));
            if !url.contains("client_id=") && !client_id.trim().is_empty() {
                r = r.query(&[("client_id", client_id)]);
            }
            r
        } else {
            let mut r = client
                .get(format!("{SC_API_V2}/users/{user_id}/followings"))
                .header("Authorization", format!("OAuth {oauth_token}"))
                .query(&[("limit", "100"), ("linked_partitioning", "1")]);
            if !client_id.trim().is_empty() {
                r = r.query(&[("client_id", client_id)]);
            }
            r
        };
        let resp = req.send().await?;
        if !resp.status().is_success() {
            if page == 0 {
                return Err(anyhow!("SoundCloud followings status {}", resp.status()));
            }
            break;
        }
        let json: Value = resp.json().await?;
        let mut added = 0usize;
        if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
            for item in arr {
                let Some(id_num) = item.get("id").and_then(|i| i.as_u64()) else {
                    continue;
                };
                let id = id_num.to_string();
                if !seen.insert(id.clone()) {
                    continue;
                }
                let name = item
                    .get("username")
                    .and_then(|v| v.as_str())
                    .unwrap_or("SoundCloud Artist")
                    .to_string();
                let cover_url = item
                    .get("avatar_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.replace("-large.", "-t500x500."));
                out.push(Artist { id, name, cover_url });
                added += 1;
            }
        }
        next_url = json
            .get("next_href")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if next_url.is_none() || added == 0 {
            break;
        }
    }
    Ok(out)
}

pub async fn set_artist_follow(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    user_id: u64,
    artist_id: &str,
    follow: bool,
) -> Result<()> {
    if oauth_token.trim().is_empty() {
        return Err(anyhow!("Войдите в SoundCloud, чтобы подписываться на артистов"));
    }
    let raw_id = artist_id.strip_prefix("sc:").unwrap_or(artist_id).trim();
    if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_digit()) {
        return Err(anyhow!("SoundCloud: некорректный id артиста: {artist_id}"));
    }
    let method = if follow { reqwest::Method::PUT } else { reqwest::Method::DELETE };
    let urls = [
        format!("{SC_API_V2}/me/followings/{raw_id}"),
        format!("{SC_API_V2}/users/{user_id}/followings/{raw_id}"),
        format!("https://api-mobi.soundcloud.com/users/{user_id}/followings/{raw_id}"),
        format!("https://api.soundcloud.com/me/followings/{raw_id}"),
    ];
    let mut last_err = anyhow!("SoundCloud follow error");
    for url in urls {
        let mut req = client
            .request(method.clone(), &url)
            .header("Authorization", format!("OAuth {oauth_token}"))
            .header("Origin", "https://soundcloud.com")
            .header("Referer", "https://soundcloud.com/")
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36");
        if !client_id.trim().is_empty() {
            req = req.query(&[("client_id", client_id)]);
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = anyhow!("SoundCloud follow network error: {e}");
                continue;
            }
        };
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let code = status.as_u16();
        if !follow && code == 404 {
            return Ok(());
        }
        let body = resp.text().await.unwrap_or_default();
        last_err = anyhow!("SoundCloud follow HTTP {}: {}", code, body.chars().take(140).collect::<String>().trim());
        if matches!(code, 403 | 404 | 405 | 429) || code >= 500 {
            continue;
        }
        break;
    }
    Err(last_err)
}

pub async fn resolve_url(
    client: &reqwest::Client,
    alt_client: Option<&reqwest::Client>,
    client_id: &str,
    oauth_token: &str,
    url: &str,
) -> Result<Value> {
    let mut active_cid = client_id.to_string();
    if active_cid.trim().is_empty() {
        if let Ok(found) = discover_client_id(client).await {
            active_cid = found;
        } else if let Some(alt) = alt_client {
            if let Ok(found) = discover_client_id(alt).await {
                active_cid = found;
            }
        }
    }

    let send_req = |c: &reqwest::Client, cid_val: &str| {
        let mut r = c
            .get(format!("{SC_API_V2}/resolve"))
            .query(&[("url", url), ("client_id", cid_val)]);
        if !oauth_token.trim().is_empty() {
            r = r.header("Authorization", format!("OAuth {oauth_token}"));
        }
        r
    };

    let mut api_client = client;
    let mut resp_res = send_req(api_client, &active_cid).send().await;
    if resp_res.is_err() {
        if let Some(alt) = alt_client {
            api_client = alt;
            resp_res = send_req(api_client, &active_cid).send().await;
        }
    }
    let mut resp = resp_res?;
    if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
        if let Ok(fresh_cid) = discover_client_id(api_client).await {
            active_cid = fresh_cid;
            resp = send_req(api_client, &active_cid).send().await?;
        }
    }
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud resolve HTTP {}", resp.status()));
    }
    Ok(resp.json::<Value>().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demux_mpeg_ts_extracts_audio_es() {
        let mut ts = Vec::new();
        // Packet 1: PUSI audio PES packet on PID 0x0100 with 270 bytes of 0xFF 0xFB MP3 payload
        let mut p1 = vec![0xFFu8; 188];
        p1[0] = 0x47;
        p1[1] = 0x41; // PUSI + PID hi 0x01
        p1[2] = 0x00; // PID lo 0x00
        p1[3] = 0x10; // payload only
        // PES header (9 bytes)
        p1[4] = 0x00;
        p1[5] = 0x00;
        p1[6] = 0x01;
        p1[7] = 0xC0; // MPEG audio stream
        p1[8] = 0x00;
        p1[9] = 0x00;
        p1[10] = 0x80;
        p1[11] = 0x00;
        p1[12] = 0x00; // header_data_len = 0
        p1[13] = 0xFF;
        p1[14] = 0xFB;
        ts.extend_from_slice(&p1);

        let mut p2 = vec![0xAAu8; 188];
        p2[0] = 0x47;
        p2[1] = 0x01;
        p2[2] = 0x00;
        p2[3] = 0x10;
        ts.extend_from_slice(&p2);

        let es = demux_mpeg_ts_audio(&ts).expect("should demux MPEG-TS audio");
        assert_eq!(es[0], 0xFF);
        assert_eq!(es[1], 0xFB);
        assert_eq!(es.len(), (188 - 13) + (188 - 4));
    }

    #[test]
    fn aes128_hls_decrypt_roundtrip() {
        use cbc::cipher::BlockEncryptMut;
        let key: [u8; 16] = *b"0123456789abcdef";
        let seq: u64 = 42;
        let iv: [u8; 16] = (seq as u128).to_be_bytes();
        let plain = b"Hello SoundCloud AES-128 HLS audio segment!";
        let mut buf = vec![0u8; plain.len() + 16];
        buf[..plain.len()].copy_from_slice(plain);
        let enc_len = cbc::Encryptor::<aes::Aes128>::new_from_slices(&key, &iv)
            .unwrap()
            .encrypt_padded_mut::<Pkcs7>(&mut buf, plain.len())
            .unwrap()
            .len();
        buf.truncate(enc_len);

        let dec = decrypt_aes128_cbc_segment(buf, &key, &iv).expect("decrypt should succeed");
        assert_eq!(dec, plain);
    }

    #[test]
    fn parse_sc_plus_feat_and_publisher_artist() {
        let v1 = serde_json::json!({
            "id": 101,
            "title": "track name +akiko!",
            "user": { "id": 11, "username": "mainuser" }
        });
        let t1 = parse_sc_track(&v1).unwrap();
        assert_eq!(t1.artists.len(), 2);
        assert_eq!(t1.artists[0].name, "mainuser");
        assert_eq!(t1.artists[0].id, "11");
        assert_eq!(t1.artists[1].name, "akiko!");
        assert_eq!(t1.artists[1].id, "scname:akiko!");

        let v2 = serde_json::json!({
            "id": 102,
            "title": "song (+akiko! & boba) [prod. xyz]",
            "user": { "id": 22, "username": "reupload_acc" },
            "publisher_metadata": { "artist": "Real Artist" }
        });
        let t2 = parse_sc_track(&v2).unwrap();
        assert_eq!(t2.artists.len(), 3);
        assert_eq!(t2.artists[0].name, "Real Artist");
        assert_eq!(t2.artists[0].id, "scname:Real Artist");
        assert_eq!(t2.artists[1].name, "akiko!");
        assert_eq!(t2.artists[2].name, "boba");

        let v3 = serde_json::json!({
            "id": 103,
            "title": "anthem (feat. Guest One)",
            "user": { "id": 33, "username": "Artist Main" },
            "publisher_metadata": { "artist": "Artist Main" }
        });
        let t3 = parse_sc_track(&v3).unwrap();
        assert_eq!(t3.artists.len(), 2);
        assert_eq!(t3.artists[0].id, "33");
        assert_eq!(t3.artists[1].name, "Guest One");
    }

    #[test]
    fn parse_sc_slash_w_and_with_variants() {
        let a = serde_json::json!({
            "id": 201,
            "title": "track /w akiko!",
            "user": { "id": 1, "username": "host" }
        });
        let ta = parse_sc_track(&a).unwrap();
        assert_eq!(ta.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["host", "akiko!"]);

        let b = serde_json::json!({
            "id": 202,
            "title": "song (w/boba & kiki)",
            "user": { "id": 2, "username": "host2" }
        });
        let tb = parse_sc_track(&b).unwrap();
        assert_eq!(tb.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["host2", "boba", "kiki"]);

        let c = serde_json::json!({
            "id": 203,
            "title": "vibe (/w guest)",
            "user": { "id": 3, "username": "host3" }
        });
        let tc = parse_sc_track(&c).unwrap();
        assert_eq!(tc.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["host3", "guest"]);

        let d = serde_json::json!({
            "id": 204,
            "title": "night w. guest2",
            "user": { "id": 4, "username": "host4" }
        });
        let td = parse_sc_track(&d).unwrap();
        assert_eq!(td.artists.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["host4", "guest2"]);
    }
}
