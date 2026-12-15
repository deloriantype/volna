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
        .chunks(250)
        .enumerate()
        .map(|(i, c)| (i, c.join(",")))
        .collect();

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
    let mut set = tokio::task::JoinSet::new();
    for (idx, joined) in chunks {
        let c = client.clone();
        let tok = token.to_string();
        let sem_c = sem.clone();
        set.spawn(async move {
            let _permit = sem_c.acquire_owned().await.ok();
            let mut out = Vec::new();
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
                .filter_map(|x| x.get("id").and_then(|i| i.as_str()).map(|s| s.to_string()))
                .take(2000)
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
    // Сначала пробуем реальный десктопный эндпоинт закреплённых (/pins)
    let mut out = Vec::new();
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
                    for item in arr.iter().take(30) {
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
                        if id.is_empty() {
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
    if !out.is_empty() {
        return Ok(out);
    }

    // Фоллбэк: лайкнутые артисты
    let resp = client
        .get(format!("{YM_API}/users/{uid}/likes/artists"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
    let json: Value = resp.json().await?;
    if let Some(arr) = json.get("result").and_then(|r| r.as_array()) {
        for item in arr.iter().take(30) {
            let obj = item.get("artist").unwrap_or(item);
            let id = obj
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
    Ok(out)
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
    let station = match mood.unwrap_or("default") {
        "energetic" => "mood:energetic",
        "calm" => "mood:calm",
        "sad" => "mood:sad",
        "happy" => "mood:happy",
        _ => "user:onyourwave",
    };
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
    mood: Option<&str>,
    batch_id: Option<&str>,
    feedback_type: &str,
    track_id: Option<&str>,
    total_played_sec: Option<f64>,
) -> Result<()> {
    let station = match mood.unwrap_or("default") {
        "energetic" => "mood:energetic",
        "calm" => "mood:calm",
        "sad" => "mood:sad",
        "happy" => "mood:happy",
        _ => "user:onyourwave",
    };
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

    let mut tracks = Vec::new();
    if let Some(vols) = res.get("volumes").and_then(|v| v.as_array()) {
        for vol in vols {
            if let Some(arr) = vol.as_array() {
                for item in arr {
                    if let Some(t) = parse_ym_track(item) {
                        tracks.push(t);
                    }
                }
            }
        }
    }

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
    if quality == "lossless" {
        if let Ok((url, br, codec)) = get_lossless_file_info(client, token, track_id).await {
            return Ok((url, br, codec));
        }
    }

    let resp = client
        .get(format!("{YM_API}/tracks/{track_id}/download-info"))
        .header("Authorization", auth_header(token))
        .send()
        .await?;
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
    let sign_input = format!("{STREAM_SALT}{trimmed_path}{s}");
    let mut hasher = Md5::new();
    hasher.update(sign_input.as_bytes());
    let sign = hex::encode(hasher.finalize());

    let direct_url = format!("https://{host}/get-mp3/{sign}/{ts}/{trimmed_path}");
    Ok((direct_url, bitrate, codec))
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].to_string())
}

pub async fn get_lyrics(
    client: &reqwest::Client,
    fallback_client: &reqwest::Client,
    token: &str,
    track_id: &str,
    title: &str,
    artist: &str,
) -> Option<LyricsData> {
    if !token.is_empty() && !track_id.starts_with("sc:") && !track_id.starts_with("sp:") {
        let ts = chrono::Utc::now().timestamp();
        let msg = format!("{track_id}{ts}");
        if let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(LYRICS_SECRET) {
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
                .await;

            if let Ok(r) = resp {
                if r.status().is_success() {
                    if let Ok(json) = r.json::<Value>().await {
                        if let Some(dl) = json
                            .get("result")
                            .and_then(|r| r.get("downloadUrl"))
                            .and_then(|u| u.as_str())
                        {
                            if let Ok(lrc_resp) = client.get(dl).send().await {
                                if let Ok(lrc_text) = lrc_resp.text().await {
                                    let lines = parse_lrc(&lrc_text);
                                    if !lines.is_empty() {
                                        return Some(LyricsData {
                                            synced: true,
                                            lines,
                                            plain: Some(lrc_text),
                                            source: "yandex".to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let clean_title = clean_lyrics_query(title);
    let clean_artist = clean_lyrics_query(artist);

    // Step 2: LRCLIB exact match
    if let Ok(lrclib) = client
        .get("https://lrclib.net/api/get")
        .query(&[("track_name", clean_title.as_str()), ("artist_name", clean_artist.as_str())])
        .send()
        .await
    {
        if lrclib.status().is_success() {
            if let Ok(json) = lrclib.json::<Value>().await {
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

    // Step 3: LRCLIB fuzzy search
    let q = format!("{clean_artist} {clean_title}").trim().to_string();
    if !q.is_empty() {
        if let Ok(resp) = client
            .get("https://lrclib.net/api/search")
            .query(&[("q", q.as_str())])
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(arr) = resp.json::<Vec<Value>>().await {
                    for item in &arr {
                        if let Some(synced) = item.get("syncedLyrics").and_then(|s| s.as_str()) {
                            let lines = parse_lrc(synced);
                            if !lines.is_empty() {
                                return Some(LyricsData {
                                    synced: true,
                                    lines,
                                    plain: Some(synced.to_string()),
                                    source: "lrclib-search".to_string(),
                                });
                            }
                        }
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

    // Step 4: Genius search & lyrics page scrape
    if let Some(genius_lyrics) = fetch_genius_lyrics(client, fallback_client, &clean_artist, &clean_title).await {
        return Some(genius_lyrics);
    }

    None
}

fn clean_lyrics_query(s: &str) -> String {
    let re_parens = regex::Regex::new(r"\s*[\(\[][^\)\]]*[\)\]]").unwrap();
    let re_feat = regex::Regex::new(r"(?i)\s+(feat\.?|ft\.?)\s+.*$").unwrap();
    let no_p = re_parens.replace_all(s, "");
    let no_f = re_feat.replace_all(&no_p, "");
    no_f.split_whitespace().collect::<Vec<_>>().join(" ")
}

async fn fetch_genius_lyrics(
    client: &reqwest::Client,
    fallback_client: &reqwest::Client,
    artist: &str,
    title: &str,
) -> Option<LyricsData> {
    let q = format!("{artist} {title}").trim().to_string();
    if q.is_empty() {
        return None;
    }

    let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
    let search_url = "https://genius.com/api/search/multi";

    let resp = match client
        .get(search_url)
        .header("User-Agent", ua)
        .query(&[("per_page", "5"), ("q", q.as_str())])
        .send()
        .await
    {
        Ok(r) if r.status().is_success() => r,
        _ => {
            let r2 = fallback_client
                .get(search_url)
                .header("User-Agent", ua)
                .query(&[("per_page", "5"), ("q", q.as_str())])
                .send()
                .await
                .ok()?;
            if !r2.status().is_success() {
                return None;
            }
            r2
        }
    };

    let json: Value = resp.json().await.ok()?;
    let sections = json
        .get("response")
        .and_then(|r| r.get("sections"))
        .and_then(|s| s.as_array())?;

    let mut song_url: Option<String> = None;
    for sec in sections {
        if sec.get("type").and_then(|t| t.as_str()) == Some("song") {
            if let Some(hits) = sec.get("hits").and_then(|h| h.as_array()) {
                for hit in hits {
                    if let Some(u) = hit
                        .get("result")
                        .and_then(|r| r.get("url"))
                        .and_then(|u| u.as_str())
                    {
                        song_url = Some(u.to_string());
                        break;
                    }
                }
            }
        }
        if song_url.is_some() {
            break;
        }
    }

    let song_url = song_url?;
    let html = match client.get(&song_url).header("User-Agent", ua).send().await {
        Ok(r) if r.status().is_success() => r.text().await.ok()?,
        _ => fallback_client
            .get(&song_url)
            .header("User-Agent", ua)
            .send()
            .await
            .ok()?
            .text()
            .await
            .ok()?,
    };

    let text = extract_genius_containers(&html)?;
    if text.trim().is_empty() {
        return None;
    }

    Some(LyricsData {
        synced: false,
        lines: vec![],
        plain: Some(text),
        source: "genius".to_string(),
    })
}

fn extract_genius_containers(html: &str) -> Option<String> {
    let mut parts = Vec::new();
    let mut search_from = 0;
    let marker = "data-lyrics-container=\"true\"";

    while let Some(pos) = html[search_from..].find(marker) {
        let abs_pos = search_from + pos;
        let Some(gt_rel) = html[abs_pos..].find('>') else {
            break;
        };
        let content_start = abs_pos + gt_rel + 1;
        let mut depth = 1usize;
        let mut i = content_start;
        let bytes = html.as_bytes();

        while i < bytes.len() && depth > 0 {
            if bytes[i..].starts_with(b"<div") {
                depth += 1;
                i += 4;
            } else if bytes[i..].starts_with(b"</div>") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
                i += 6;
            } else {
                i += 1;
            }
        }

        if depth != 0 {
            break;
        }
        if i > content_start {
            parts.push(clean_html_lyrics(&html[content_start..i]));
        }
        search_from = (i + 6).min(bytes.len());
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

fn clean_html_lyrics(raw: &str) -> String {
    let br_re = regex::Regex::new(r"(?i)<br\s*/?>").unwrap();
    let tag_re = regex::Regex::new(r"<[^>]+>").unwrap();
    let with_nl = br_re.replace_all(raw, "\n");
    let no_tags = tag_re.replace_all(&with_nl, "");
    no_tags
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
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

fn parse_enhanced_lrc_words(raw_text: &str) -> (String, Vec<LyricsWord>) {
    if !raw_text.contains('<') {
        return (raw_text.trim().to_string(), Vec::new());
    }
    let mut clean = String::with_capacity(raw_text.len());
    let mut words = Vec::new();
    let mut rest = raw_text;
    let mut current_ts: Option<u64> = None;

    while let Some(lt) = rest.find('<') {
        let before = &rest[..lt];
        if !before.is_empty() {
            clean.push_str(before);
            if let Some(ts) = current_ts {
                for tok in before.split_whitespace() {
                    if !tok.is_empty() {
                        words.push(LyricsWord {
                            time_ms: ts,
                            text: tok.to_string(),
                        });
                    }
                }
            }
        }
        let after_lt = &rest[lt + 1..];
        if let Some(gt) = after_lt.find('>') {
            let tag = &after_lt[..gt];
            if let Some(ts) = parse_lrc_timestamp_ms(tag) {
                current_ts = Some(ts);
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
        if let Some(ts) = current_ts {
            for tok in rest.split_whitespace() {
                if !tok.is_empty() {
                    words.push(LyricsWord {
                        time_ms: ts,
                        text: tok.to_string(),
                    });
                }
            }
        }
    }

    let clean_text = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    (clean_text, words)
}

fn parse_lrc(raw: &str) -> Vec<LyricsLine> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let mut rest = line.trim();
        if !rest.starts_with('[') {
            continue;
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
        let (clean_text, words) = parse_enhanced_lrc_words(rest);
        for time_ms in timestamps {
            out.push(LyricsLine {
                time_ms,
                text: clean_text.clone(),
                words: words.clone(),
            });
        }
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

pub async fn like_track(client: &reqwest::Client, token: &str, uid: i64, track_id: &str) -> Result<()> {
    client
        .post(format!("{YM_API}/users/{uid}/likes/tracks/add-multiple"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_id)])
        .send()
        .await?;
    Ok(())
}

pub async fn unlike_track(client: &reqwest::Client, token: &str, uid: i64, track_id: &str) -> Result<()> {
    client
        .post(format!("{YM_API}/users/{uid}/likes/tracks/remove"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_id)])
        .send()
        .await?;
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
    client
        .post(format!("{YM_API}/users/{uid}/dislikes/tracks/add-multiple"))
        .header("Authorization", auth_header(token))
        .form(&[("track-ids", track_id)])
        .send()
        .await?;
    Ok(())
}
