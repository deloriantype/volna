use crate::models::{Artist, ArtistDetail, SoundCloudAccountInfo, Track, TrackSource};
use anyhow::{anyhow, Result};
use regex::Regex;
use serde_json::Value;

const SC_API_V2: &str = "https://api-v2.soundcloud.com";

pub fn build_soundcloud_client(proxy_url: &str) -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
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
/// SoundCloud track ids are stored as "sc:<numeric>"; the favorites API takes
/// the numeric id in the URL path.
pub async fn set_track_like(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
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
    let url = format!("{SC_API_V2}/users/{user_id}/favorites/{raw_id}");
    let method = if liked { reqwest::Method::PUT } else { reqwest::Method::DELETE };
    let mut req = client
        .request(method, &url)
        .header("Authorization", format!("OAuth {oauth_token}"));
    if !client_id.trim().is_empty() {
        req = req.query(&[("client_id", client_id)]);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        let short: String = body.chars().take(160).collect();
        return Err(anyhow!(
            "SoundCloud favorite {} HTTP {}: {}",
            if liked { "add" } else { "remove" },
            status,
            short.trim()
        ));
    }
    Ok(())
}

pub async fn get_liked_tracks(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    user_id: u64,
) -> Result<Vec<Track>> {
    let mut req = client
        .get(format!("{SC_API_V2}/users/{user_id}/track_likes"))
        .query(&[
            ("client_id", client_id),
            ("limit", "100"),
            ("linked_partitioning", "1"),
        ]);
    if !oauth_token.trim().is_empty() {
        req = req.header("Authorization", format!("OAuth {oauth_token}"));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("SoundCloud track_likes status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    if let Some(arr) = json.get("collection").and_then(|c| c.as_array()) {
        for item in arr {
            if let Some(t_val) = item.get("track") {
                if let Some(t) = parse_sc_track(t_val) {
                    tracks.push(t);
                }
            }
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

pub fn parse_sc_track(v: &Value) -> Option<Track> {
    let raw_id = v.get("id").and_then(|i| i.as_u64())?;
    let title = v
        .get("title")
        .and_then(|t| t.as_str())
        .unwrap_or("Untitled")
        .to_string();
    let user = v.get("user");
    let artist_name = user
        .and_then(|u| u.get("username"))
        .and_then(|n| n.as_str())
        .unwrap_or("SoundCloud Artist")
        .to_string();
    let artist_id = user
        .and_then(|u| u.get("id"))
        .and_then(|i| i.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_default();

    let cover_url = v
        .get("artwork_url")
        .and_then(|a| a.as_str())
        .or_else(|| user.and_then(|u| u.get("avatar_url")).and_then(|a| a.as_str()))
        .map(|u| u.replace("-large.", "-t500x500."));

    let duration_ms = v.get("duration").and_then(|d| d.as_u64()).unwrap_or(0);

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
                    (allow_encrypted || !is_enc)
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
        artists: vec![Artist {
            id: artist_id,
            name: artist_name,
            cover_url: None,
        }],
        album: None,
        cover_url,
        duration_ms,
        explicit: false,
        available: transcoding_url.is_some(),
        bitrate: Some(128),
        codec: Some("mp3".to_string()),
        stream_url: transcoding_url,
        background_video_url: None,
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

async fn download_media_or_hls(client: &reqwest::Client, media_url: &str) -> Result<Vec<u8>> {
    let bytes = client.get(media_url).send().await?.bytes().await?.to_vec();

    if media_url.contains(".m3u8") || bytes.starts_with(b"#EXTM3U") {
        let playlist = String::from_utf8_lossy(&bytes);
        let mut init_url: Option<String> = None;
        let mut seg_urls: Vec<String> = Vec::new();
        for line in playlist.lines().map(str::trim) {
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
                if let Some(start) = rest.find("URI=\"") {
                    let after = &rest[start + 5..];
                    if let Some(end) = after.find('"') {
                        init_url = Some(after[..end].to_string());
                    }
                }
            } else if !line.starts_with('#') {
                seg_urls.push(line.to_string());
            }
        }

        if seg_urls.is_empty() {
            return Err(anyhow!("Empty SoundCloud HLS playlist"));
        }

        let mut out = Vec::new();
        if let Some(init) = init_url {
            if let Ok(resp) = client.get(&init).send().await {
                if let Ok(b) = resp.bytes().await {
                    out.extend_from_slice(&b);
                }
            }
        }
        for chunk in seg_urls.chunks(8) {
            let mut handles = Vec::with_capacity(chunk.len());
            for seg in chunk {
                let c = client.clone();
                let u = seg.clone();
                handles.push(tokio::spawn(async move {
                    let resp = c.get(&u).send().await?;
                    let b = resp.bytes().await?;
                    Ok::<Vec<u8>, reqwest::Error>(b.to_vec())
                }));
            }
            for h in handles {
                let seg_bytes = h.await.map_err(|e| anyhow!("{e}"))??;
                out.extend_from_slice(&seg_bytes);
            }
        }
        return Ok(out);
    }

    Ok(bytes)
}

pub async fn fetch_track_audio_bytes(
    client: &reqwest::Client,
    client_id: &str,
    oauth_token: &str,
    track_id: &str,
    fallback_transcoding_url: Option<&str>,
) -> Result<(Vec<u8>, String)> {
    let raw_id = track_id.strip_prefix("sc:").unwrap_or(track_id);

    let mut active_cid = client_id.to_string();
    let fetch_track = |cid_val: &str| {
        let mut r = client
            .get(format!("{SC_API_V2}/tracks/{raw_id}"))
            .query(&[("client_id", cid_val)]);
        if !oauth_token.trim().is_empty() {
            r = r.header("Authorization", format!("OAuth {oauth_token}"));
        }
        r
    };

    let mut candidates: Vec<(String, String)> = Vec::new();
    let mut track_auth: Option<String> = None;

    let mut resp_opt = fetch_track(&active_cid).send().await.ok();
    if let Some(ref r) = resp_opt {
        if r.status().as_u16() == 401 || r.status().as_u16() == 403 {
            if let Ok(fresh_cid) = discover_client_id(client).await {
                active_cid = fresh_cid;
                resp_opt = fetch_track(&active_cid).send().await.ok();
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
                        if u.contains("encrypted") || mime.contains("encrypted") {
                            continue;
                        }
                        let (prio, codec) = if proto == "progressive" && mime.contains("mpeg") {
                            (0, "mp3")
                        } else if proto == "hls" && mime.contains("mpeg") {
                            (1, "mp3")
                        } else if proto == "hls" && (mime.contains("mp4") || mime.contains("aac")) {
                            (2, "m4a")
                        } else if proto == "progressive" {
                            (3, "mp3")
                        } else {
                            (4, "mp3")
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

    if candidates.is_empty() {
        return Err(anyhow!("SoundCloud stream unavailable"));
    }

    let mut last_err = anyhow!("SoundCloud stream unavailable");
    for (url, codec) in candidates {
        let res = resolve_stream_url(
            client,
            &active_cid,
            oauth_token,
            &url,
            track_auth.as_deref(),
        )
        .await;
        let media_url = match res {
            Ok(m) => m,
            Err(e) => {
                // Retry once without OAuth header if 404/401
                if !oauth_token.trim().is_empty() {
                    match resolve_stream_url(client, &active_cid, "", &url, track_auth.as_deref())
                        .await
                    {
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

        match download_media_or_hls(client, &media_url).await {
            Ok(bytes) => {
                if crate::audio::probe_playable(&bytes, Some(&codec)) {
                    return Ok((bytes, codec));
                }
                last_err = anyhow!("Stream format '{codec}' unsupported by decoder, trying next");
            }
            Err(e) => last_err = e,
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
    let mut u_req = client
        .get(format!("{SC_API_V2}/users/{user_id}"))
        .query(&[("client_id", client_id)]);
    let mut t_req = client
        .get(format!("{SC_API_V2}/users/{user_id}/tracks"))
        .query(&[("client_id", client_id), ("limit", "40")]);
    if !oauth_token.trim().is_empty() {
        let auth = format!("OAuth {oauth_token}");
        u_req = u_req.header("Authorization", &auth);
        t_req = t_req.header("Authorization", &auth);
    }

    let (u_resp, t_resp) = tokio::join!(u_req.send(), t_req.send());
    let u_json: Value = u_resp?.json().await?;
    let t_json: Value = t_resp?.json().await?;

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
    if let Some(arr) = t_json.get("collection").and_then(|c| c.as_array()) {
        for item in arr {
            if let Some(t) = parse_sc_track(item) {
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

    Ok(ArtistDetail {
        id: user_id.to_string(),
        source: TrackSource::Soundcloud,
        name,
        cover_url,
        description,
        genres: vec![],
        followers,
        monthly_listeners: None,
        likes_count,
        albums_count: None,
        tracks_count,
        top_tracks,
        albums: vec![],
    })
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
        let followers = item.get("followers_count").and_then(|v| v.as_u64()).unwrap_or(0);
        if uname == needle {
            if exact.as_ref().is_none_or(|(_, f)| followers > *f) {
                exact = Some((id, followers));
            }
        } else if (uname.contains(&needle) || needle.contains(&uname))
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
