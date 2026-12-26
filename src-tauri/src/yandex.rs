use crate::models::{
    Album, AlbumDetail, Artist, ArtistDetail, LandingData, LyricsData, LyricsLine, LyricsWord,
    Playlist, Track,
    TrackSource, YandexAccountInfo,
};
use anyhow::{anyhow, Result};
use base64::Engine;
use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use serde_json::Value;
use sha2::Sha256;

const YM_API: &str = "https://api.music.yandex.net";
const LYRICS_SECRET: &[u8] = b"p93jhgh689SBReK6ghtw62";
const STREAM_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";

fn auth_header(token: &str) -> String {
    format!("OAuth {token}")
}

fn format_cover(uri: Option<&str>) -> Option<String> {
    uri.map(|u| {
        let clean = u.replace("%%", "400x400");
        if clean.starts_with("http") {
            clean
        } else {
            format!("https://{clean}")
        }
    })
}

pub fn parse_ym_track(v: &Value) -> Option<Track> {
    let id = v
        .get("id")
        .and_then(|x| {
            x.as_str()
                .map(|s| s.to_string())
                .or_else(|| x.as_i64().map(|n| n.to_string()))
        })?;

    let title = v
        .get("title")
        .and_then(|x| x.as_str())
        .unwrap_or("Без названия")
        .to_string();

    let version = v.get("version").and_then(|x| x.as_str()).map(|s| s.to_string());

    let artists = v
        .get("artists")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .map(|a| Artist {
                    id: a
                        .get("id")
                        .and_then(|i| i.as_i64().map(|n| n.to_string()).or_else(|| i.as_str().map(|s| s.to_string())))
                        .unwrap_or_default(),
                    name: a
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("Unknown")
                        .to_string(),
                    cover_url: format_cover(a.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str())),
                })
                .collect()
        })
        .unwrap_or_default();

    let album_val = v.get("albums").and_then(|x| x.as_array()).and_then(|a| a.first());
    let album = album_val.map(|al| Album {
        id: al
            .get("id")
            .and_then(|i| i.as_i64().map(|n| n.to_string()).or_else(|| i.as_str().map(|s| s.to_string())))
            .unwrap_or_default(),
        title: al
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string(),
        artist_name: al
            .get("artists")
            .and_then(|a| a.as_array())
            .and_then(|arr| arr.first())
            .and_then(|x| x.get("name"))
            .and_then(|n| n.as_str())
            .map(|s| s.to_string()),
        year: al.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
        release_date: al.get("releaseDate").and_then(|d| d.as_str()).map(|s| s.to_string()),
        genre: al.get("genre").and_then(|g| g.as_str()).map(|s| s.to_string()),
        cover_url: format_cover(al.get("coverUri").and_then(|u| u.as_str())),
        label: al
            .get("labels")
            .and_then(|l| l.as_array())
            .and_then(|a| a.first())
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str())
            .map(|s| s.to_string()),
    });

    let cover_url = format_cover(
        v.get("coverUri")
            .and_then(|u| u.as_str())
            .or_else(|| album_val.and_then(|al| al.get("coverUri")).and_then(|u| u.as_str())),
    );

    let duration_ms = v.get("durationMs").and_then(|d| d.as_u64()).unwrap_or(0);
    let explicit = v
        .get("contentWarning")
        .and_then(|c| c.as_str())
        .map(|s| s == "explicit")
        .unwrap_or(false);
    let available = v.get("available").and_then(|a| a.as_bool()).unwrap_or(true);

    let background_video_url = v
        .get("backgroundVideoUri")
        .and_then(|u| u.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.starts_with("http") {
                s
            } else {
                format!("https://{s}")
            }
        });

    Some(Track {
        id,
        source: TrackSource::Yandex,
        title,
        version,
        artists,
        album,
        cover_url,
        duration_ms,
        explicit,
        available,
        bitrate: None,
        codec: None,
        stream_url: None,
        background_video_url,
        share_url: None,
        play_count: v
            .get("playCount")
            .or_else(|| v.get("playsCount"))
            .and_then(|x| x.as_u64()),
        fckcensor_applied: false,
        slopless: None,
    })
}

pub async fn verify_token(client: &reqwest::Client, token: &str) -> Result<YandexAccountInfo> {
    let resp = client
        .get(format!("{YM_API}/account/status"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(anyhow!("Yandex status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let acc = json
        .get("result")
        .and_then(|r| r.get("account"))
        .ok_or_else(|| anyhow!("Invalid account response"))?;

    let uid = acc.get("uid").and_then(|u| u.as_i64()).unwrap_or(0);
    let login = acc
        .get("login")
        .and_then(|l| l.as_str())
        .unwrap_or("")
        .to_string();
    let display_name = acc
        .get("displayName")
        .or_else(|| acc.get("fullName"))
        .and_then(|d| d.as_str())
        .unwrap_or(&login)
        .to_string();
    let has_plus = json
        .get("result")
        .and_then(|r| r.get("plus"))
        .and_then(|p| p.get("hasPlus"))
        .and_then(|h| h.as_bool())
        .unwrap_or(false);

    Ok(YandexAccountInfo {
        uid,
        login,
        display_name,
        has_plus,
    })
}

pub async fn get_tracks_meta(
    client: &reqwest::Client,
    token: &str,
    ids: &[String],
) -> Result<Vec<Track>> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let chunks: Vec<(usize, String)> = ids
        .chunks(150)
        .enumerate()
        .map(|(i, c)| (i, c.join(",")))
        .collect();

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(4));
    let mut set = tokio::task::JoinSet::new();
    for (idx, joined) in chunks {
        let c = client.clone();
        let tok = token.to_string();
        let sem_c = sem.clone();
        set.spawn(async move {
            let _permit = sem_c.acquire_owned().await.ok();
            let mut out = Vec::new();
            for attempt in 0..2 {
                if attempt > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                }
                if let Ok(resp) = c
                    .post(format!("{YM_API}/tracks"))
                    .header("Authorization", auth_header(&tok))
                    .form(&[("track-ids", joined.as_str())])
                    .send()
                    .await
                {
                    if resp.status().is_success() {
                        if let Ok(json) = resp.json::<Value>().await {
                            if let Some(arr) = json.get("result").and_then(|r| r.as_array()) {
                                for item in arr {
                                    if let Some(t) = parse_ym_track(item) {
                                        out.push(t);
                                    }
                                }
                            }
                            break;
                        }
                    }
                }
            }
            (idx, out)
        });
    }

    let mut parts: Vec<(usize, Vec<Track>)> = Vec::new();
    while let Some(res) = set.join_next().await {
        if let Ok(pair) = res {
            parts.push(pair);
        }
    }
    parts.sort_by_key(|(idx, _)| *idx);
    let total_len: usize = parts.iter().map(|(_, v)| v.len()).sum();
    let mut all = Vec::with_capacity(total_len);
    for (_, v) in parts {
        all.extend(v);
    }
    Ok(all)
}

pub async fn get_liked_tracks(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
) -> Result<Vec<Track>> {
    let resp = client
        .get(format!("{YM_API}/users/{uid}/likes/tracks"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
    let json: Value = resp.json().await?;
    let ids: Vec<String> = json
        .get("result")
        .and_then(|r| r.get("library"))
        .and_then(|l| l.get("tracks"))
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| {
                    x.get("id").and_then(|i| {
                        i.as_str()
                            .map(|s| s.to_string())
                            .or_else(|| i.as_i64().map(|n| n.to_string()))
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    get_tracks_meta(client, token, &ids).await
}

pub async fn get_playlists(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
) -> Result<Vec<Playlist>> {
    let resp = client
        .get(format!("{YM_API}/users/{uid}/playlists/list"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
    let json: Value = resp.json().await?;
    let mut list = Vec::new();
    if let Some(arr) = json.get("result").and_then(|r| r.as_array()) {
        for p in arr {
            let kind = p.get("kind").and_then(|k| k.as_i64());
            let owner_uid = p
                .get("owner")
                .and_then(|o| o.get("uid"))
                .and_then(|u| u.as_i64())
                .unwrap_or(uid);
            let title = p
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("Плейлист")
                .to_string();
            let track_count = p.get("trackCount").and_then(|c| c.as_u64()).unwrap_or(0) as u32;
            let cover_url = format_cover(
                p.get("cover")
                    .and_then(|c| c.get("uri").or_else(|| c.get("itemsUri").and_then(|a| a.as_array()).and_then(|v| v.first())))
                    .and_then(|u| u.as_str()),
            );
            list.push(Playlist {
                id: format!("{owner_uid}:{}", kind.unwrap_or(0)),
                kind,
                uid: Some(owner_uid),
                source: TrackSource::Yandex,
                title,
                description: p.get("description").and_then(|d| d.as_str()).map(|s| s.to_string()),
                track_count,
                cover_url,
            });
        }
    }
    Ok(list)
}

pub async fn get_liked_artists(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
) -> Result<Vec<Artist>> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(resp) = client
        .get(format!("{YM_API}/pins"))
        .header("Authorization", auth_header(token))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(json) = resp.json::<Value>().await {
                if let Some(arr) = json
                    .get("result")
                    .and_then(|r| r.get("pins"))
                    .or_else(|| json.get("pins"))
                    .and_then(|p| p.as_array())
                {
                    for item in arr.iter() {
                        let ptype = item.get("type").and_then(|t| t.as_str()).unwrap_or("");
                        let data = item.get("data").unwrap_or(item);
                        if !ptype.is_empty() && ptype != "artist" {
                            continue;
                        }
                        let id = data
                            .get("id")
                            .and_then(|i| {
                                i.as_i64()
                                    .map(|n| n.to_string())
                                    .or_else(|| i.as_str().map(|s| s.to_string()))
                            })
                            .unwrap_or_default();
                        if id.is_empty() || !seen.insert(id.clone()) {
                            continue;
                        }
                        let name = data
                            .get("name")
                            .and_then(|n| n.as_str())
                            .unwrap_or("Артист")
                            .to_string();
                        let cover_url = format_cover(
                            data.get("coverUri")
                                .or_else(|| data.get("cover").and_then(|c| c.get("uri")))
                                .and_then(|u| u.as_str()),
                        );
                        out.push(Artist {
                            id,
                            name,
                            cover_url,
                        });
                    }
                }
            }
        }
    }

    if let Ok(resp) = client
        .get(format!("{YM_API}/users/{uid}/likes/artists"))
        .header("Authorization", auth_header(token))
        .send()
        .await
    {
        if let Ok(json) = resp.json::<Value>().await {
            if let Some(arr) = json.get("result").and_then(|r| r.as_array()) {
                for item in arr.iter() {
                    let obj = item.get("artist").unwrap_or(item);
                    let id = obj
                        .get("id")
                        .and_then(|i| {
                            i.as_i64()
                                .map(|n| n.to_string())
                                .or_else(|| i.as_str().map(|s| s.to_string()))
                        })
                        .unwrap_or_default();
                    if id.is_empty() || !seen.insert(id.clone()) {
                        continue;
                    }
                    let name = obj
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("Артист")
                        .to_string();
                    let cover_url = format_cover(
                        obj.get("cover")
                            .and_then(|c| c.get("uri"))
                            .and_then(|u| u.as_str()),
                    );
                    out.push(Artist {
                        id,
                        name,
                        cover_url,
                    });
                }
            }
        }
    }
    Ok(out)
}

pub async fn set_artist_like(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
    artist_id: &str,
    liked: bool,
) -> Result<()> {
    let clean_id = artist_id.trim();
    if clean_id.is_empty() {
        return Err(anyhow!("Empty Yandex artist id"));
    }
    let endpoint = if liked {
        format!("{YM_API}/users/{uid}/likes/artists/add-multiple")
    } else {
        format!("{YM_API}/users/{uid}/likes/artists/remove")
    };
    let resp = client
        .post(&endpoint)
        .header("Authorization", auth_header(token))
        .form(&[("artist-ids", clean_id)])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("Yandex artist like HTTP {}", resp.status()));
    }
    Ok(())
}

pub async fn get_playlist_tracks(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
    kind: i64,
) -> Result<Vec<Track>> {
    let resp = client
        .get(format!("{YM_API}/users/{uid}/playlists/{kind}"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    if let Some(arr) = json
        .get("result")
        .and_then(|r| r.get("tracks"))
        .and_then(|t| t.as_array())
    {
        for item in arr {
            let t_val = item.get("track").unwrap_or(item);
            if let Some(t) = parse_ym_track(t_val) {
                tracks.push(t);
            }
        }
    }
    Ok(tracks)
}

pub async fn get_wave_tracks(
    client: &reqwest::Client,
    token: &str,
    mood: Option<&str>,
    queue_track_id: Option<&str>,
) -> Result<(Vec<Track>, Option<String>)> {
    let station = "user:onyourwave";
    if queue_track_id.is_none() {
        let mood_energy = match mood.unwrap_or("default") {
            "energetic" => "active",
            "happy" => "fun",
            "sad" => "sad",
            "calm" => "calm",
            _ => "all",
        };
        let _ = client
            .post(format!("{YM_API}/rotor/station/{station}/settings2"))
            .header("Authorization", auth_header(token))
            .json(&serde_json::json!({
                "moodEnergy": mood_energy,
                "diversity": "default",
                "language": "any"
            }))
            .send()
            .await;
    }
    let mut req = client
        .get(format!("{YM_API}/rotor/station/{station}/tracks"))
        .header("Authorization", auth_header(token))
        .query(&[("settings2", "true")]);
    if let Some(qid) = queue_track_id.filter(|s| !s.trim().is_empty()) {
        req = req.query(&[("queue", qid)]);
    }
    let resp = req.send().await?;
    let json: Value = resp.json().await?;
    let batch_id = json
        .get("result")
        .and_then(|r| r.get("batchId"))
        .and_then(|b| b.as_str())
        .map(|s| s.to_string());
    let mut tracks = Vec::new();
    if let Some(seq) = json
        .get("result")
        .and_then(|r| r.get("sequence"))
        .and_then(|s| s.as_array())
    {
        for item in seq {
            if let Some(t_val) = item.get("track") {
                if let Some(t) = parse_ym_track(t_val) {
                    tracks.push(t);
                }
            }
        }
    }
    Ok((tracks, batch_id))
}

pub async fn send_wave_feedback(
    client: &reqwest::Client,
    token: &str,
    _mood: Option<&str>,
    batch_id: Option<&str>,
    feedback_type: &str,
    track_id: Option<&str>,
    total_played_sec: Option<f64>,
) -> Result<()> {
    let station = "user:onyourwave";
    let mut body = serde_json::Map::new();
    body.insert("type".to_string(), Value::String(feedback_type.to_string()));
    body.insert("timestamp".to_string(), Value::String(chrono::Utc::now().to_rfc3339()));
    if let Some(tid) = track_id.filter(|s| !s.is_empty()) {
        body.insert("trackId".to_string(), Value::String(tid.to_string()));
    }
    if let Some(sec) = total_played_sec {
        if let Some(num) = serde_json::Number::from_f64(sec.max(0.0)) {
            body.insert("totalPlayedSeconds".to_string(), Value::Number(num));
        }
    }
    let mut req = client
        .post(format!("{YM_API}/rotor/station/{station}/feedback"))
        .header("Authorization", auth_header(token))
        .json(&Value::Object(body));
    if let Some(bid) = batch_id.filter(|s| !s.is_empty()) {
        req = req.query(&[("batch-id", bid)]);
    }
    let _ = req.send().await?;
    Ok(())
}

pub async fn get_landing(client: &reqwest::Client, token: &str) -> Result<LandingData> {
    let resp = client
        .get(format!("{YM_API}/landing3"))
        .header("Authorization", auth_header(token))
        .query(&[("blocks", "personalplaylists,new-releases,chart")])
        .send()
        .await?;
    let json: Value = resp.json().await?;

    let mut personal_playlists = Vec::new();
    let mut chart_tracks = Vec::new();
    let mut new_releases = Vec::new();

    if let Some(blocks) = json
        .get("result")
        .and_then(|r| r.get("blocks"))
        .and_then(|b| b.as_array())
    {
        for block in blocks {
            let b_type = block.get("type").and_then(|t| t.as_str()).unwrap_or("");
            let Some(entities) = block.get("entities").and_then(|e| e.as_array()) else {
                continue;
            };
            match b_type {
                "personal-playlists" => {
                    for ent in entities {
                        let data = ent.get("data").and_then(|d| d.get("data")).or_else(|| ent.get("data"));
                        let Some(p) = data else { continue };
                        let kind = p.get("kind").and_then(|k| k.as_i64());
                        let owner_uid = p
                            .get("owner")
                            .and_then(|o| o.get("uid"))
                            .and_then(|u| u.as_i64());
                        let title = p
                            .get("title")
                            .and_then(|t| t.as_str())
                            .unwrap_or("Плейлист")
                            .to_string();
                        let track_count =
                            p.get("trackCount").and_then(|c| c.as_u64()).unwrap_or(0) as u32;
                        let cover_url = format_cover(
                            p.get("cover")
                                .and_then(|c| {
                                    c.get("uri").or_else(|| {
                                        c.get("itemsUri")
                                            .and_then(|a| a.as_array())
                                            .and_then(|v| v.first())
                                    })
                                })
                                .and_then(|u| u.as_str()),
                        );
                        if kind.is_some() {
                            personal_playlists.push(Playlist {
                                id: format!("{}:{}", owner_uid.unwrap_or(0), kind.unwrap_or(0)),
                                kind,
                                uid: owner_uid,
                                source: TrackSource::Yandex,
                                title,
                                description: p
                                    .get("description")
                                    .and_then(|d| d.as_str())
                                    .map(|s| s.to_string()),
                                track_count,
                                cover_url,
                            });
                        }
                    }
                }
                "new-releases" => {
                    for ent in entities {
                        let Some(al) = ent.get("data") else { continue };
                        let id = al
                            .get("id")
                            .and_then(|i| {
                                i.as_i64()
                                    .map(|n| n.to_string())
                                    .or_else(|| i.as_str().map(|s| s.to_string()))
                            })
                            .unwrap_or_default();
                        if id.is_empty() {
                            continue;
                        }
                        let artist_name = al
                            .get("artists")
                            .and_then(|a| a.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .filter(|s| !s.is_empty());
                        new_releases.push(Album {
                            id,
                            title: al
                                .get("title")
                                .and_then(|t| t.as_str())
                                .unwrap_or("")
                                .to_string(),
                            artist_name,
                            year: al.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
                            release_date: al.get("releaseDate").and_then(|d| d.as_str()).map(|s| s.to_string()),
                            genre: al.get("genre").and_then(|g| g.as_str()).map(|s| s.to_string()),
                            cover_url: format_cover(al.get("coverUri").and_then(|u| u.as_str())),
                            label: None,
                        });
                    }
                }
                "chart" => {
                    for ent in entities {
                        if let Some(t_val) = ent.get("data").and_then(|d| d.get("track")) {
                            if let Some(t) = parse_ym_track(t_val) {
                                chart_tracks.push(t);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(LandingData {
        personal_playlists,
        chart_tracks,
        new_releases,
    })
}

pub async fn get_album_tracks(
    client: &reqwest::Client,
    token: &str,
    album_id: &str,
) -> Result<AlbumDetail> {
    let mut req = client.get(format!("{YM_API}/albums/{album_id}/with-tracks"));
    if !token.is_empty() {
        req = req.header("Authorization", auth_header(token));
    }
    let resp = req.send().await?;
    let json: Value = resp.json().await?;
    let res = json
        .get("result")
        .ok_or_else(|| anyhow!("Missing album result"))?;

    let artist_name = res
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());

    let album = Album {
        id: album_id.to_string(),
        title: res
            .get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("Альбом")
            .to_string(),
        artist_name,
        year: res.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
        release_date: res.get("releaseDate").and_then(|d| d.as_str()).map(|s| s.to_string()),
        genre: res.get("genre").and_then(|g| g.as_str()).map(|s| s.to_string()),
        cover_url: format_cover(res.get("coverUri").and_then(|u| u.as_str())),
        label: res
            .get("labels")
            .and_then(|l| l.as_array())
            .and_then(|a| a.first())
            .and_then(|l| l.get("name"))
            .and_then(|n| n.as_str())
            .map(|s| s.to_string()),
    };

    let mut indexed_tracks: Vec<(usize, i64, usize, Track)> = Vec::new();
    let mut orig_idx = 0usize;
    if let Some(vols) = res.get("volumes").and_then(|v| v.as_array()) {
        for (vol_idx, vol) in vols.iter().enumerate() {
            if let Some(arr) = vol.as_array() {
                for item in arr {
                    if let Some(t) = parse_ym_track(item) {
                        let pos_idx = item
                            .get("albums")
                            .and_then(|a| a.as_array())
                            .and_then(|albs| {
                                albs.iter().find(|al| {
                                    al.get("id")
                                        .and_then(|id| {
                                            id.as_i64()
                                                .map(|n| n.to_string())
                                                .or_else(|| id.as_str().map(|s| s.to_string()))
                                        })
                                        .as_deref()
                                        == Some(album_id)
                                })
                            })
                            .and_then(|al| al.pointer("/trackPosition/index"))
                            .and_then(|i| i.as_i64())
                            .unwrap_or(orig_idx as i64);
                        indexed_tracks.push((vol_idx, pos_idx, orig_idx, t));
                        orig_idx += 1;
                    }
                }
            }
        }
    }
    indexed_tracks.sort_by_key(|x| (x.0, x.1, x.2));
    let tracks: Vec<Track> = indexed_tracks.into_iter().map(|x| x.3).collect();

    Ok(AlbumDetail { album, tracks })
}

pub async fn get_artist_detail(
    client: &reqwest::Client,
    token: &str,
    artist_id: &str,
) -> Result<ArtistDetail> {
    let build_req = |url: String| {
        let mut r = client.get(url);
        if !token.is_empty() {
            r = r.header("Authorization", auth_header(token));
        }
        r.send()
    };

    let (brief_res, tracks_res, albums_res) = tokio::join!(
        build_req(format!("{YM_API}/artists/{artist_id}/brief-info")),
        build_req(format!("{YM_API}/artists/{artist_id}/tracks?page=0&page-size=200")),
        build_req(format!(
            "{YM_API}/artists/{artist_id}/direct-albums?page=0&page-size=200&sort-by=year"
        )),
    );

    let resp = brief_res?;
    let json: Value = resp.json().await?;
    let res = json
        .get("result")
        .ok_or_else(|| anyhow!("Missing artist brief-info"))?;
    let artist_obj = res.get("artist").unwrap_or(res);

    let name = artist_obj
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("Исполнитель")
        .to_string();
    let cover_url = format_cover(
        artist_obj
            .get("cover")
            .and_then(|c| c.get("uri"))
            .and_then(|u| u.as_str())
            .or_else(|| artist_obj.get("ogImage").and_then(|u| u.as_str())),
    );
    let description = artist_obj
        .get("description")
        .and_then(|d| d.get("text"))
        .and_then(|t| t.as_str())
        .map(|s| s.to_string());
    let genres = artist_obj
        .get("genres")
        .and_then(|g| g.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let mut seen_tracks = std::collections::HashSet::new();
    let mut top_tracks = Vec::new();
    if let Some(arr) = res.get("popularTracks").and_then(|p| p.as_array()) {
        for item in arr {
            if let Some(t) = parse_ym_track(item) {
                if seen_tracks.insert(t.id.clone()) {
                    top_tracks.push(t);
                }
            }
        }
    }
    if let Ok(tr_resp) = tracks_res {
        if let Ok(tr_json) = tr_resp.json::<Value>().await {
            if let Some(arr) = tr_json
                .get("result")
                .and_then(|r| r.get("tracks"))
                .and_then(|t| t.as_array())
            {
                for item in arr {
                    if let Some(t) = parse_ym_track(item) {
                        if seen_tracks.insert(t.id.clone()) {
                            top_tracks.push(t);
                        }
                    }
                }
            }
        }
    }

    let mut seen_albums = std::collections::HashSet::new();
    let mut albums = Vec::new();
    let mut push_album = |al: &Value| {
        let id = al
            .get("id")
            .and_then(|i| {
                i.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| i.as_str().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        if id.is_empty() || !seen_albums.insert(id.clone()) {
            return;
        }
        albums.push(Album {
            id,
            title: al
                .get("title")
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string(),
            artist_name: Some(name.clone()),
            year: al.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
            release_date: al
                .get("releaseDate")
                .and_then(|d| d.as_str())
                .map(|s| s.to_string()),
            genre: al
                .get("genre")
                .and_then(|g| g.as_str())
                .map(|s| s.to_string()),
            cover_url: format_cover(al.get("coverUri").and_then(|u| u.as_str())),
            label: None,
        });
    };

    if let Ok(al_resp) = albums_res {
        if let Ok(al_json) = al_resp.json::<Value>().await {
            if let Some(arr) = al_json
                .get("result")
                .and_then(|r| r.get("albums"))
                .and_then(|a| a.as_array())
            {
                for al in arr {
                    push_album(al);
                }
            }
        }
    }
    if let Some(arr) = res.get("albums").and_then(|a| a.as_array()) {
        for al in arr {
            push_album(al);
        }
    }
    if let Some(arr) = res.get("alsoAlbums").and_then(|a| a.as_array()) {
        for al in arr {
            push_album(al);
        }
    }

    let monthly_listeners = res
        .get("stats")
        .and_then(|s| s.get("lastMonthListeners"))
        .and_then(|v| v.as_u64());
    let likes_count = artist_obj.get("likesCount").and_then(|v| v.as_u64());
    let counts = artist_obj.get("counts");
    let albums_count = counts
        .and_then(|c| c.get("directAlbums"))
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);
    let tracks_count = counts
        .and_then(|c| c.get("tracks"))
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);

    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let mut featured_releases: Vec<crate::models::ArtistReleaseCard> = Vec::new();
    let mut seen_rel = std::collections::HashSet::new();

    let parse_ym_release = |al: &Value, force_upcoming: bool| -> Option<crate::models::ArtistReleaseCard> {
        let id = al
            .get("id")
            .and_then(|i| {
                i.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| i.as_str().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        if id.is_empty() {
            return None;
        }
        let title = al.get("title").and_then(|t| t.as_str()).unwrap_or("").trim().to_string();
        if title.is_empty() {
            return None;
        }
        let rdate = al
            .get("releaseDate")
            .and_then(|d| d.as_str())
            .map(|s| s.chars().take(10).collect::<String>())
            .or_else(|| al.get("year").and_then(|y| y.as_i64()).map(|y| y.to_string()));
        let upcoming = force_upcoming
            || rdate
                .as_deref()
                .map(|d| d.len() >= 10 && d > today.as_str())
                .unwrap_or(false);
        let rtype = match al.get("type").and_then(|t| t.as_str()).unwrap_or("") {
            "single" => "Сингл",
            "podcast" => "Подкаст",
            _ => "Альбом",
        }
        .to_string();
        let cover_url = format_cover(al.get("coverUri").and_then(|u| u.as_str()));
        Some(crate::models::ArtistReleaseCard {
            id,
            source: TrackSource::Yandex,
            title,
            artist_name: name.clone(),
            cover_url,
            release_type: rtype,
            release_date: rdate,
            upcoming,
            track: None,
        })
    };

    if let Some(up) = res.get("upcomingAlbum") {
        if let Some(card) = parse_ym_release(up, true) {
            if seen_rel.insert(card.id.clone()) {
                featured_releases.push(card);
            }
        }
    }
    if let Some(arr) = res.get("upcomingReleases").and_then(|v| v.as_array()) {
        for up in arr {
            if let Some(card) = parse_ym_release(up, true) {
                if seen_rel.insert(card.id.clone()) {
                    featured_releases.push(card);
                }
            }
        }
    }

    let mut ym_candidates: Vec<crate::models::ArtistReleaseCard> = Vec::new();
    for al in &albums {
        let rdate = al
            .release_date
            .as_deref()
            .map(|s| s.chars().take(10).collect::<String>())
            .or_else(|| al.year.map(|y| y.to_string()));
        let upcoming = rdate
            .as_deref()
            .map(|d| d.len() >= 10 && d > today.as_str())
            .unwrap_or(false);
        ym_candidates.push(crate::models::ArtistReleaseCard {
            id: al.id.clone(),
            source: TrackSource::Yandex,
            title: al.title.clone(),
            artist_name: al.artist_name.clone().unwrap_or_else(|| name.clone()),
            cover_url: al.cover_url.clone(),
            release_type: "Альбом".to_string(),
            release_date: rdate,
            upcoming,
            track: None,
        });
    }
    ym_candidates.sort_by(|a, b| {
        b.upcoming
            .cmp(&a.upcoming)
            .then_with(|| b.release_date.cmp(&a.release_date))
    });
    for card in ym_candidates {
        if featured_releases.len() >= 4 {
            break;
        }
        if seen_rel.insert(card.id.clone()) {
            featured_releases.push(card);
        }
    }

    let mut similar_artists: Vec<Artist> = Vec::new();
    if let Some(arr) = res.get("similarArtists").and_then(|v| v.as_array()) {
        for sa in arr.iter().take(6) {
            let sid = sa
                .get("id")
                .and_then(|i| i.as_i64().map(|n| n.to_string()).or_else(|| i.as_str().map(|s| s.to_string())))
                .unwrap_or_default();
            let sname = sa.get("name").and_then(|n| n.as_str()).unwrap_or("").trim().to_string();
            if sid.is_empty() || sname.is_empty() {
                continue;
            }
            let scov = format_cover(
                sa.get("cover")
                    .and_then(|c| c.get("uri"))
                    .and_then(|u| u.as_str())
                    .or_else(|| sa.get("ogImage").and_then(|u| u.as_str())),
            );
            similar_artists.push(Artist {
                id: sid,
                name: sname,
                cover_url: scov,
            });
        }
    }

    let mut photos: Vec<String> = Vec::new();
    let mut push_photo = |raw: Option<&str>| {
        if let Some(u) = raw.map(str::trim).filter(|s| !s.is_empty()) {
            let formatted = format!("https://{}", u.replace("%%", "1000x1000"));
            if !photos.contains(&formatted) {
                photos.push(formatted);
            }
        }
    };
    push_photo(artist_obj.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str()));
    push_photo(artist_obj.get("ogImage").and_then(|u| u.as_str()));
    if let Some(arr) = res.get("allCovers").and_then(|c| c.as_array()) {
        for item in arr {
            push_photo(item.get("uri").and_then(|u| u.as_str()));
        }
    }

    Ok(ArtistDetail {
        id: artist_id.to_string(),
        source: TrackSource::Yandex,
        name,
        cover_url,
        description,
        genres,
        followers: None,
        monthly_listeners,
        likes_count,
        albums_count,
        tracks_count,
        top_tracks,
        albums,
        featured_releases,
        similar_artists,
        photos,
    })
}

pub async fn search_artist_id(
    client: &reqwest::Client,
    token: &str,
    name: &str,
) -> Result<Option<String>> {
    let q = name.trim();
    if q.is_empty() {
        return Ok(None);
    }
    let mut req = client
        .get(format!("{YM_API}/search"))
        .query(&[("type", "artist"), ("text", q), ("page", "0")]);
    if !token.trim().is_empty() {
        req = req.header("Authorization", auth_header(token));
    }
    let resp = req.send().await?;
    let json: Value = resp.json().await?;
    let Some(arr) = json
        .pointer("/result/artists/results")
        .and_then(|a| a.as_array())
    else {
        return Ok(None);
    };
    let needle = q.to_lowercase();
    let mut first_id: Option<String> = None;
    let mut contains_id: Option<String> = None;
    for item in arr {
        let id = item
            .get("id")
            .and_then(|i| {
                i.as_i64()
                    .map(|n| n.to_string())
                    .or_else(|| i.as_str().map(|s| s.to_string()))
            })
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        if first_id.is_none() {
            first_id = Some(id.clone());
        }
        let aname = item
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("")
            .trim()
            .to_lowercase();
        if aname == needle {
            return Ok(Some(id));
        }
        if contains_id.is_none() && (aname.contains(&needle) || needle.contains(&aname)) {
            contains_id = Some(id);
        }
    }
    Ok(contains_id.or(first_id))
}

pub async fn search_artists(
    client: &reqwest::Client,
    token: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<Artist>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let mut req = client
        .get(format!("{YM_API}/search"))
        .query(&[("type", "artist"), ("text", q), ("page", "0")]);
    if !token.trim().is_empty() {
        req = req.header("Authorization", auth_header(token));
    }
    let resp = req.send().await?;
    let json: Value = resp.json().await?;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(arr) = json
        .pointer("/result/artists/results")
        .and_then(|a| a.as_array())
    {
        for item in arr.iter().take(limit) {
            let id = item
                .get("id")
                .and_then(|i| {
                    i.as_i64()
                        .map(|n| n.to_string())
                        .or_else(|| i.as_str().map(|s| s.to_string()))
                })
                .unwrap_or_default();
            if id.is_empty() || !seen.insert(id.clone()) {
                continue;
            }
            let name = item
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("Артист")
                .trim()
                .to_string();
            let cover_url = format_cover(
                item.get("cover")
                    .and_then(|c| c.get("uri"))
                    .and_then(|u| u.as_str())
                    .or_else(|| item.get("ogImage").and_then(|u| u.as_str())),
            );
            out.push(Artist { id, name, cover_url });
        }
    }
    Ok(out)
}

pub async fn search(client: &reqwest::Client, token: &str, query: &str) -> Result<Vec<Track>> {
    let mut req = client
        .get(format!("{YM_API}/search"))
        .query(&[("text", query), ("type", "track"), ("page", "0")]);
    if !token.is_empty() {
        req = req.header("Authorization", auth_header(token));
    }
    let resp = req.send().await?;
    let json: Value = resp.json().await?;
    let mut tracks = Vec::new();
    if let Some(arr) = json
        .get("result")
        .and_then(|r| r.get("tracks"))
        .and_then(|t| t.get("results"))
        .and_then(|r| r.as_array())
    {
        for item in arr {
            if let Some(t) = parse_ym_track(item) {
                tracks.push(t);
            }
        }
    }
    Ok(tracks)
}

pub async fn get_lossless_file_info(
    client: &reqwest::Client,
    token: &str,
    track_id: &str,
) -> Result<(String, u32, String)> {
    let ts = chrono::Utc::now().timestamp();
    let codecs = "flac,aac,he-aac,mp3";
    let quality = "lossless";
    let transport = "raw";
    let msg = format!("{ts}{track_id}{quality}{codecs}{transport}");
    let mut mac = Hmac::<Sha256>::new_from_slice(LYRICS_SECRET)?;
    mac.update(msg.as_bytes());
    let sig = base64::engine::general_purpose::STANDARD_NO_PAD.encode(mac.finalize().into_bytes());

    let resp = client
        .get(format!("{YM_API}/get-file-info"))
        .header("Authorization", auth_header(token))
        .query(&[
            ("ts", ts.to_string()),
            ("trackId", track_id.to_string()),
            ("quality", quality.to_string()),
            ("codecs", codecs.to_string()),
            ("transports", transport.to_string()),
            ("sign", sig),
        ])
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(anyhow!("get-file-info status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let info = json
        .get("result")
        .and_then(|r| r.get("downloadInfo"))
        .ok_or_else(|| anyhow!("No downloadInfo in get-file-info"))?;
    let url = info
        .get("url")
        .and_then(|u| u.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Empty url in get-file-info"))?
        .to_string();
    let codec = info
        .get("codec")
        .and_then(|c| c.as_str())
        .unwrap_or("flac")
        .to_string();
    let bitrate = info
        .get("bitrate")
        .and_then(|b| b.as_u64())
        .unwrap_or(if codec == "flac" { 1000 } else { 320 }) as u32;
    Ok((url, bitrate, codec))
}

pub async fn get_stream_url(
    client: &reqwest::Client,
    token: &str,
    track_id: &str,
    quality: &str,
) -> Result<(String, u32, String)> {
    let (url, br, codec, _) = get_stream_url_ex(client, token, track_id, quality).await?;
    Ok((url, br, codec))
}

pub async fn get_stream_url_ex(
    client: &reqwest::Client,
    token: &str,
    track_id: &str,
    quality: &str,
) -> Result<(String, u32, String, bool)> {
    if quality == "lossless" {
        if let Ok((url, br, codec)) = get_lossless_file_info(client, token, track_id).await {
            let low_u = url.to_ascii_lowercase();
            let is_prev = low_u.contains("preview") || low_u.contains("promo") || low_u.contains("advert");
            return Ok((url, br, codec, is_prev));
        }
    }

    let mut req = client.get(format!("{YM_API}/tracks/{track_id}/download-info"));
    if !token.trim().is_empty() {
        req = req.header("Authorization", auth_header(token));
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("download-info status {}", resp.status()));
    }
    let json: Value = resp.json().await?;
    let list = json
        .get("result")
        .and_then(|r| r.as_array())
        .ok_or_else(|| anyhow!("No download-info results"))?;

    let best = if quality == "normal" {
        list.iter()
            .filter(|item| {
                item.get("codec").and_then(|c| c.as_str()) == Some("mp3")
                    && item.get("bitrateInKbps").and_then(|b| b.as_u64()).unwrap_or(0) <= 192
            })
            .max_by_key(|item| item.get("bitrateInKbps").and_then(|b| b.as_u64()).unwrap_or(0))
            .or_else(|| {
                list.iter()
                    .filter(|item| item.get("codec").and_then(|c| c.as_str()) == Some("mp3"))
                    .min_by_key(|item| item.get("bitrateInKbps").and_then(|b| b.as_u64()).unwrap_or(999))
            })
    } else {
        list.iter()
            .filter(|item| item.get("codec").and_then(|c| c.as_str()) == Some("mp3"))
            .max_by_key(|item| item.get("bitrateInKbps").and_then(|b| b.as_u64()).unwrap_or(0))
            .or_else(|| {
                list.iter()
                    .filter(|item| item.get("codec").and_then(|c| c.as_str()) == Some("aac"))
                    .max_by_key(|item| item.get("bitrateInKbps").and_then(|b| b.as_u64()).unwrap_or(0))
            })
    }
    .or_else(|| list.first())
    .ok_or_else(|| anyhow!("Empty download-info"))?;

    let info_url = best
        .get("downloadInfoUrl")
        .and_then(|u| u.as_str())
        .ok_or_else(|| anyhow!("Missing downloadInfoUrl"))?;
    let bitrate = best
        .get("bitrateInKbps")
        .and_then(|b| b.as_u64())
        .unwrap_or(192) as u32;
    let codec = best
        .get("codec")
        .and_then(|c| c.as_str())
        .unwrap_or("mp3")
        .to_string();
    let info_low = info_url.to_ascii_lowercase();
    let flagged_preview = best
        .get("preview")
        .and_then(|p| p.as_bool())
        .unwrap_or(false)
        || info_low.contains("preview")
        || info_low.contains("promo")
        || info_low.contains("advert");

    let sep = if info_url.contains('?') { "&" } else { "?" };
    let xml_resp = client
        .get(format!("{info_url}{sep}format=json"))
        .send()
        .await?;
    let text = xml_resp.text().await?;

    let (host, path, ts, s) = if text.trim_start().starts_with('{') {
        let v: Value = serde_json::from_str(&text)?;
        (
            v.get("host").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            v.get("path").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            v.get("ts").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            v.get("s").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        )
    } else {
        (
            extract_xml_tag(&text, "host").unwrap_or_default(),
            extract_xml_tag(&text, "path").unwrap_or_default(),
            extract_xml_tag(&text, "ts").unwrap_or_default(),
            extract_xml_tag(&text, "s").unwrap_or_default(),
        )
    };

    if host.is_empty() || path.is_empty() {
        return Err(anyhow!("Invalid download info payload"));
    }

    let trimmed_path = path.trim_start_matches('/');
    let path_low = trimmed_path.to_ascii_lowercase();
    let is_preview = flagged_preview
        || path_low.contains("preview")
        || path_low.contains("promo")
        || path_low.contains("advert");
    let sign_input = format!("{STREAM_SALT}{trimmed_path}{s}");
    let mut hasher = Md5::new();
    hasher.update(sign_input.as_bytes());
    let sign = hex::encode(hasher.finalize());

    let direct_url = format!("https://{host}/get-mp3/{sign}/{ts}/{trimmed_path}");
    Ok((direct_url, bitrate, codec, is_preview))
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

fn is_promo_lyrics(raw: &str, lines: &[LyricsLine]) -> bool {
    let mut joined = raw.to_lowercase();
    if !lines.is_empty() {
        joined.push(' ');
        for l in lines {
            joined.push_str(&l.text.to_lowercase());
            joined.push(' ');
        }
    }
    const PROMO_MARKERS: &[&str] = &[
        "подключите плюс",
        "подключи плюс",
        "оформите плюс",
        "оформи плюс",
        "яндекс плюс",
        "подписка плюс",
        "подписку плюс",
        "доступно в плюсе",
        "доступно с плюсом",
        "доступно по подписке",
        "yandex plus",
        "subscribe to plus",
        "plus.yandex",
    ];
    PROMO_MARKERS.iter().any(|m| joined.contains(m))
}

pub async fn get_yandex_only_lyrics(
    client: &reqwest::Client,
    token: &str,
    track_id: &str,
) -> Option<LyricsData> {
    if token.is_empty() || track_id.starts_with("sc:") || track_id.starts_with("sp:") {
        return None;
    }
    let ts = chrono::Utc::now().timestamp();
    let msg = format!("{track_id}{ts}");
    let mut mac = Hmac::<Sha256>::new_from_slice(LYRICS_SECRET).ok()?;
    mac.update(msg.as_bytes());
    let sig = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    let resp = client
        .get(format!("{YM_API}/tracks/{track_id}/lyrics"))
        .header("Authorization", auth_header(token))
        .query(&[
            ("format", "LRC"),
            ("timeStamp", &ts.to_string()),
            ("sign", &sig),
        ])
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: Value = resp.json().await.ok()?;
    let dl = json
        .get("result")
        .and_then(|r| r.get("downloadUrl"))
        .and_then(|u| u.as_str())?;
    let lrc_resp = client.get(dl).send().await.ok()?;
    let lrc_text = lrc_resp.text().await.ok()?;
    let lines = parse_lrc(&lrc_text);
    if !lines.is_empty() && !is_promo_lyrics(&lrc_text, &lines) {
        return Some(LyricsData {
            synced: true,
            lines,
            plain: Some(lrc_text),
            source: "yandex".to_string(),
        });
    }
    None
}

pub async fn get_lrclib_lyrics(
    client: &reqwest::Client,
    fallback_client: &reqwest::Client,
    title: &str,
    artist: &str,
    duration_ms: Option<u64>,
) -> Option<LyricsData> {

    let clean_title = clean_lyrics_query(title);
    let clean_artist = clean_lyrics_query(artist);
    let primary_artist = clean_artist
        .split([',', '&', ';'])
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(clean_artist.as_str())
        .to_string();
    let target_dur_sec = duration_ms.filter(|&d| d > 0).map(|d| (d as f64) / 1000.0);

    // Step 2: LRCLIB exact match (try with duration first, then without)
    for artist_cand in [&primary_artist, &clean_artist] {
        if artist_cand.is_empty() || clean_title.is_empty() {
            continue;
        }
        let dur_param = target_dur_sec.map(|s| format!("{}", s.round() as u64));
        let mut lrclib_res = None;
        for c in [client, fallback_client] {
            let mut req = c.get("https://lrclib.net/api/get").query(&[
                ("track_name", clean_title.as_str()),
                ("artist_name", artist_cand.as_str()),
            ]);
            if let Some(ref dp) = dur_param {
                req = req.query(&[("duration", dp.as_str())]);
            }
            let mut r = req.send().await.ok();
            if r.as_ref().is_none_or(|x| !x.status().is_success()) && dur_param.is_some() {
                r = c
                    .get("https://lrclib.net/api/get")
                    .query(&[
                        ("track_name", clean_title.as_str()),
                        ("artist_name", artist_cand.as_str()),
                    ])
                    .send()
                    .await
                    .ok();
            }
            if let Some(resp) = r {
                let st = resp.status();
                lrclib_res = Some(resp);
                if st.is_success() || st == reqwest::StatusCode::NOT_FOUND {
                    break;
                }
            }
        }
        if let Some(lrclib) = lrclib_res {
            if lrclib.status().is_success() {
                if let Ok(json) = lrclib.json::<Value>().await {
                    let dur_ok = match (target_dur_sec, json.get("duration").and_then(|d| d.as_f64())) {
                        (Some(t), Some(c)) if c > 0.0 => (t - c).abs() <= 10.0,
                        _ => true,
                    };
                    if dur_ok {
                        if let Some(synced) = json.get("syncedLyrics").and_then(|s| s.as_str()) {
                            let lines = parse_lrc(synced);
                            if !lines.is_empty() {
                                return Some(LyricsData {
                                    synced: true,
                                    lines,
                                    plain: Some(synced.to_string()),
                                    source: "lrclib".to_string(),
                                });
                            }
                        }
                        if let Some(plain) = json.get("plainLyrics").and_then(|s| s.as_str()) {
                            if !plain.trim().is_empty() {
                                return Some(LyricsData {
                                    synced: false,
                                    lines: vec![],
                                    plain: Some(plain.to_string()),
                                    source: "lrclib".to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
        if primary_artist == clean_artist {
            break;
        }
    }

    // Step 3: LRCLIB fuzzy search ranked by duration proximity
    let q = format!("{primary_artist} {clean_title}").trim().to_string();
    if !q.is_empty() {
        let mut search_resp = None;
        for c in [client, fallback_client] {
            if let Ok(resp) = c
                .get("https://lrclib.net/api/search")
                .query(&[("q", q.as_str())])
                .send()
                .await
            {
                let st = resp.status();
                search_resp = Some(resp);
                if st.is_success() || st == reqwest::StatusCode::NOT_FOUND {
                    break;
                }
            }
        }
        if let Some(resp) = search_resp {
            if resp.status().is_success() {
                if let Ok(arr) = resp.json::<Vec<Value>>().await {
                    let mut best_synced: Option<(f64, String, Vec<LyricsLine>)> = None;
                    for item in &arr {
                        let Some(synced) = item.get("syncedLyrics").and_then(|s| s.as_str()) else {
                            continue;
                        };
                        let lines = parse_lrc(synced);
                        if lines.is_empty() {
                            continue;
                        }
                        let delta = match (target_dur_sec, item.get("duration").and_then(|d| d.as_f64())) {
                            (Some(t), Some(c)) if c > 0.0 => {
                                let diff = (t - c).abs();
                                if diff > 10.0 {
                                    continue;
                                }
                                diff
                            }
                            _ => 5.0,
                        };
                        if best_synced.as_ref().is_none_or(|(bd, _, _)| delta < *bd) {
                            best_synced = Some((delta, synced.to_string(), lines));
                        }
                    }
                    if let Some((_, raw_lrc, lines)) = best_synced {
                        return Some(LyricsData {
                            synced: true,
                            lines,
                            plain: Some(raw_lrc),
                            source: "lrclib-search".to_string(),
                        });
                    }
                    for item in &arr {
                        if let Some(plain) = item.get("plainLyrics").and_then(|s| s.as_str()) {
                            if !plain.trim().is_empty() {
                                return Some(LyricsData {
                                    synced: false,
                                    lines: vec![],
                                    plain: Some(plain.to_string()),
                                    source: "lrclib-search".to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

pub async fn get_lyrics_with_duration(
    client: &reqwest::Client,
    fallback_client: &reqwest::Client,
    token: &str,
    track_id: &str,
    title: &str,
    artist: &str,
    duration_ms: Option<u64>,
) -> Option<LyricsData> {
    if let Some(ym) = get_yandex_only_lyrics(client, token, track_id).await {
        return Some(ym);
    }
    get_lrclib_lyrics(client, fallback_client, title, artist, duration_ms).await
}

fn clean_lyrics_query(s: &str) -> String {
    let re_parens = regex::Regex::new(r"\s*[\(\[][^\)\]]*[\)\]]").unwrap();
    let re_feat = regex::Regex::new(r"(?i)\s+(feat\.?|ft\.?)\s+.*$").unwrap();
    let no_p = re_parens.replace_all(s, "");
    let no_f = re_feat.replace_all(&no_p, "");
    no_f.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_lrc_timestamp_ms(ts: &str) -> Option<u64> {
    let parts: Vec<&str> = ts.trim().split(':').collect();
    if parts.len() != 2 {
        return None;
    }
    let mins = parts[0].parse::<u64>().ok()?;
    let secs = parts[1].replace(',', ".").parse::<f64>().ok()?;
    Some(mins * 60_000 + (secs * 1000.0).round() as u64)
}

fn parse_enhanced_lrc_words(raw_text: &str, line_start_ms: u64) -> (String, Vec<LyricsWord>) {
    if !raw_text.contains('<') {
        return (raw_text.trim().to_string(), Vec::new());
    }
    let mut clean = String::with_capacity(raw_text.len());
    let mut segments: Vec<(u64, Vec<String>)> = Vec::new();
    let mut rest = raw_text;
    let mut current_ts: u64 = line_start_ms;

    while let Some(lt) = rest.find('<') {
        let before = &rest[..lt];
        if !before.is_empty() {
            clean.push_str(before);
            let toks: Vec<String> = before
                .split_whitespace()
                .filter(|t| !t.is_empty())
                .map(|t| t.to_string())
                .collect();
            if !toks.is_empty() {
                segments.push((current_ts, toks));
            }
        }
        let after_lt = &rest[lt + 1..];
        if let Some(gt) = after_lt.find('>') {
            let tag = &after_lt[..gt];
            if let Some(ts) = parse_lrc_timestamp_ms(tag) {
                current_ts = ts;
            } else {
                // Keep non-timestamp angle brackets intact
                clean.push('<');
                clean.push_str(tag);
                clean.push('>');
            }
            rest = &after_lt[gt + 1..];
        } else {
            clean.push_str(&rest[lt..]);
            rest = "";
            break;
        }
    }
    if !rest.is_empty() {
        clean.push_str(rest);
        let toks: Vec<String> = rest
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| t.to_string())
            .collect();
        if !toks.is_empty() {
            segments.push((current_ts, toks));
        }
    }

    let mut words = Vec::new();
    for (idx, (ts, toks)) in segments.iter().enumerate() {
        let next_ts = segments.get(idx + 1).map(|(nt, _)| *nt);
        let count = toks.len() as u64;
        for (k, tok) in toks.iter().enumerate() {
            let word_ts = if count > 1 {
                if let Some(nt) = next_ts {
                    if nt > *ts {
                        ts + ((nt - ts) * k as u64) / count
                    } else {
                        *ts
                    }
                } else {
                    *ts + (k as u64) * 180
                }
            } else {
                *ts
            };
            words.push(LyricsWord {
                time_ms: word_ts,
                text: tok.clone(),
            });
        }
    }

    let clean_text = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    (clean_text, words)
}

fn shift_ms(ms: u64, offset_ms: i64) -> u64 {
    (ms as i64 - offset_ms).max(0) as u64
}

fn parse_lrc(raw: &str) -> Vec<LyricsLine> {
    let mut out = Vec::new();
    let mut offset_ms: i64 = 0;

    for line in raw.lines() {
        let mut rest = line.trim();
        if !rest.starts_with('[') {
            continue;
        }
        if let Some(end) = rest.find(']') {
            let tag = rest[1..end].trim();
            if let Some(val) = tag
                .strip_prefix("offset:")
                .or_else(|| tag.strip_prefix("OFFSET:"))
            {
                if let Ok(parsed) = val.trim().parse::<i64>() {
                    offset_ms = parsed;
                }
                continue;
            }
        }

        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let ts_str = &rest[1..end];
            if let Some(ms) = parse_lrc_timestamp_ms(ts_str) {
                timestamps.push(ms);
                rest = rest[end + 1..].trim_start();
            } else {
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        for time_ms in timestamps {
            let (clean_text, mut words) = parse_enhanced_lrc_words(rest, time_ms);
            let shifted_line_ms = shift_ms(time_ms, offset_ms);
            for w in &mut words {
                w.time_ms = shift_ms(w.time_ms, offset_ms);
            }
            out.push(LyricsLine {
                time_ms: shifted_line_ms,
                text: clean_text,
                words,
            });
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_lrc_applies_offset_and_keeps_pause_markers() {
        let raw = "[offset:150]\n[00:01.50]Первая строка\n[00:04.00]\n[00:08.00]Вторая строка";
        let lines = parse_lrc(raw);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].time_ms, 1350);
        assert_eq!(lines[0].text, "Первая строка");
        assert_eq!(lines[1].time_ms, 3850);
        assert_eq!(lines[1].text, "");
        assert_eq!(lines[2].time_ms, 7850);
    }

    #[test]
    fn parse_enhanced_lrc_preserves_first_word_without_inline_tag() {
        let (clean, words) = parse_enhanced_lrc_words("Привет <00:02.50>мир <00:03.00>мой", 2000);
        assert_eq!(clean, "Привет мир мой");
        assert_eq!(words.len(), 3);
        assert_eq!(words[0].text, "Привет");
        assert_eq!(words[0].time_ms, 2000);
        assert_eq!(words[1].text, "мир");
        assert_eq!(words[1].time_ms, 2500);
        assert_eq!(words[2].text, "мой");
        assert_eq!(words[2].time_ms, 3000);
    }
}

pub async fn like_track(client: &reqwest::Client, token: &str, uid: i64, track_id: &str) -> Result<()> {
    let resp = client
        .post(format!("{YM_API}/users/{uid}/likes/tracks/add-multiple"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_id)])
        .send()
        .await?;
    if !resp.status().is_success() {
        let st = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Yandex like failed ({st}): {body}");
    }
    Ok(())
}

pub async fn unlike_track(
    client: &reqwest::Client,
    token: &str,
    uid: i64,
    track_id: &str,
    album_id: Option<&str>,
) -> Result<()> {
    let clean_id = track_id
        .trim()
        .strip_prefix("ym:")
        .unwrap_or(track_id.trim())
        .split(':')
        .next()
        .unwrap_or("")
        .trim();
    if clean_id.is_empty() {
        anyhow::bail!("empty track_id");
    }
    let clean_album = album_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.strip_prefix("ym:").unwrap_or(s));
    let track_ids_param = match clean_album {
        Some(aid) => format!("{clean_id}:{aid},{clean_id}"),
        None => clean_id.to_string(),
    };
    let resp = client
        .post(format!("{YM_API}/users/{uid}/likes/tracks/remove"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_ids_param.as_str())])
        .send()
        .await?;
    let st = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if !st.is_success() {
        anyhow::bail!("Yandex unlike failed ({st}): {body}");
    }
    if let Ok(v) = serde_json::from_str::<Value>(&body) {
        if let Some(err) = v.get("error") {
            anyhow::bail!("Yandex unlike error: {err}");
        }
    }
    Ok(())
}

pub async fn get_liked_track_ids(client: &reqwest::Client, token: &str, uid: i64) -> Result<Vec<String>> {
    let resp = client
        .get(format!("{YM_API}/users/{uid}/likes/tracks"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
    let json: Value = resp.json().await?;
    Ok(json
        .get("result")
        .and_then(|r| r.get("library"))
        .and_then(|l| l.get("tracks"))
        .and_then(|t| t.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| {
                    x.get("id").and_then(|i| {
                        i.as_str()
                            .map(|s| s.to_string())
                            .or_else(|| i.as_i64().map(|n| n.to_string()))
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

pub async fn dislike_track(client: &reqwest::Client, token: &str, uid: i64, track_id: &str) -> Result<()> {
    let resp = client
        .post(format!("{YM_API}/users/{uid}/dislikes/tracks/add-multiple"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_id)])
        .send()
        .await?;
    if !resp.status().is_success() {
        let st = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Yandex dislike failed ({st}): {body}");
    }
    Ok(())
}
