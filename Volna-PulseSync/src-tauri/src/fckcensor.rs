use crate::db::Database;
use crate::models::{AlbumDetail, Artist, FckCensorOverride, Track};
use anyhow::Result;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

const FCKCENSOR_LIST_URL: &str =
    "https://raw.githubusercontent.com/Hazzz895/FckCensorData/main/list_v2.json";

#[derive(Default)]
pub struct FckCensorEngine {
    pub remote_tracks: RwLock<HashMap<String, Value>>,
    pub remote_audio: RwLock<HashMap<String, String>>,
    pub remote_durations: RwLock<HashMap<String, u64>>,
    pub remote_artists: RwLock<HashMap<String, Value>>,
    pub remote_albums: RwLock<HashMap<String, Value>>,
    pub local_overrides: RwLock<HashMap<String, FckCensorOverride>>,
}

impl FckCensorEngine {
    pub fn new(db: &Arc<Database>) -> Self {
        let engine = Self::default();
        engine.reload_local(db);
        engine
    }

    pub fn reload_local(&self, db: &Arc<Database>) {
        let list = db.load_fckcensor_overrides();
        let mut map = self.local_overrides.write().unwrap();
        map.clear();
        for item in list {
            map.insert(format!("{}:{}", item.entity_type, item.entity_id), item);
        }
    }

    pub fn has_remote_data(&self) -> bool {
        !self.remote_albums.read().unwrap().is_empty()
    }

    /// Rebuilds a track from FckCensor data when Yandex's library endpoint no
    /// longer returns metadata for a liked, restored track.
    pub fn restore_track_by_id(&self, track_id: &str) -> Option<Track> {
        let tracks = self.remote_tracks.read().unwrap();
        let audio = self.remote_audio.read().unwrap();
        let durations = self.remote_durations.read().unwrap();
        let albums = self.remote_albums.read().unwrap();

        let metadata = tracks.get(track_id);
        let album_match = albums.iter().find(|(_, album)| {
            album.get("volumes").and_then(Value::as_array).is_some_and(|volumes| {
                volumes.iter().filter_map(Value::as_array).flatten().any(|item| {
                    item.get("id").and_then(|id| {
                        id.as_str().map(str::to_owned).or_else(|| id.as_i64().map(|n| n.to_string()))
                    }).as_deref() == Some(track_id)
                })
            })
        });
        if metadata.is_none() && album_match.is_none() {
            return None;
        }

        let mut raw = metadata.and_then(Value::as_object).cloned().unwrap_or_else(Map::new);
        raw.insert("id".into(), Value::String(track_id.to_string()));
        raw.entry("title").or_insert_with(|| Value::String("Трек без названия".into()));
        raw.entry("durationMs").or_insert_with(|| json!(durations.get(track_id).copied().unwrap_or(0)));
        raw.entry("available").or_insert_with(|| Value::Bool(audio.contains_key(track_id)));

        if let Some((album_id, album)) = album_match {
            let cover = album.get("coverUri").cloned().unwrap_or(Value::Null);
            if !raw.contains_key("coverUri") && !cover.is_null() {
                raw.insert("coverUri".into(), cover.clone());
            }
            if !raw.contains_key("artists") {
                if let Some(artists) = album.get("artists").and_then(Value::as_array) {
                    raw.insert("artists".into(), Value::Array(artists.clone()));
                }
            }
            let album_value = json!({
                "id": album_id,
                "title": album.get("title").and_then(Value::as_str).unwrap_or("Восстановленный альбом"),
                "coverUri": cover,
                "year": album.get("year"),
                "releaseDate": album.get("releaseDate"),
                "genre": album.get("genre"),
                "artists": album.get("artists"),
                "labels": album.get("labels"),
            });
            raw.insert("albums".into(), json!([album_value]));
        }

        let mut track = crate::yandex::parse_ym_track(&Value::Object(raw))?;
        if let Some(album) = track.album.clone() {
            track.cover_url = track.cover_url.or(album.cover_url.clone());
        }
        track.fckcensor_applied = true;
        drop(tracks);
        drop(audio);
        drop(durations);
        drop(albums);
        self.apply_to_track(&mut track);
        Some(track)
    }

    pub async fn refresh_remote(&self, client: &reqwest::Client) -> Result<usize> {
        let resp = client.get(FCKCENSOR_LIST_URL).send().await?;
        let json: Value = resp.json().await?;

        let mut tracks_map = HashMap::new();
        let mut audio_map = HashMap::new();
        let mut durations_map = HashMap::new();
        let mut artists_map = HashMap::new();
        let mut albums_map = HashMap::new();

        if let Some(sources) = json.get("sources").and_then(|s| s.as_array()) {
            for src in sources {
                if let Some(obj) = src.get("tracks").and_then(|v| v.as_object()) {
                    for (id, val) in obj {
                        tracks_map.entry(id.clone()).or_insert_with(|| val.clone());
                    }
                }
                if let Some(obj) = src.get("albums").and_then(|v| v.as_object()) {
                    for (id, val) in obj {
                        albums_map.entry(id.clone()).or_insert_with(|| val.clone());
                    }
                }
                if let Some(obj) = src.get("artists").and_then(|v| v.as_object()) {
                    for (id, val) in obj {
                        artists_map.entry(id.clone()).or_insert_with(|| val.clone());
                    }
                }
                if let Some(storages) = src.get("tracksStorages").and_then(|v| v.as_array()) {
                    for storage in storages {
                        let template = storage
                            .get("urlTemplate")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if let Some(t_ids) = storage.get("trackIds").and_then(|v| v.as_array()) {
                            for item in t_ids {
                                let id_str = if let Some(num) = item.as_i64() {
                                    Some(num.to_string())
                                } else {
                                    item.get("id").and_then(|v| v.as_i64()).map(|n| n.to_string())
                                        .or_else(|| item.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
                                };
                                if let Some(id) = id_str {
                                    if let Some(duration) = item.get("durationMs").and_then(Value::as_u64) {
                                        durations_map.entry(id.clone()).or_insert(duration);
                                    }
                                    if !template.is_empty() {
                                        let url = normalize_url(&template.replace("%%", &id));
                                        audio_map.entry(id).or_insert(url);
                                    }
                                }
                            }
                        }
                        if let Some(t_obj) = storage.get("tracks").and_then(|v| v.as_object()) {
                            for (id, val) in t_obj {
                                let raw = val
                                    .as_str()
                                    .map(|s| s.to_string())
                                    .or_else(|| val.as_i64().map(|n| n.to_string()))
                                    .or_else(|| {
                                        val.get("url").and_then(|u| u.as_str()).map(|s| s.to_string())
                                    });
                                if let Some(r) = raw {
                                    let resolved = if !r.contains("://") && !template.is_empty() {
                                        template.replace("%%", &r)
                                    } else {
                                        r
                                    };
                                    audio_map.entry(id.clone()).or_insert(normalize_url(&resolved));
                                }
                            }
                        }
                    }
                }
            }
        }

        let count = tracks_map.len() + audio_map.len();
        *self.remote_tracks.write().unwrap() = tracks_map;
        *self.remote_audio.write().unwrap() = audio_map;
        *self.remote_durations.write().unwrap() = durations_map;
        *self.remote_artists.write().unwrap() = artists_map;
        *self.remote_albums.write().unwrap() = albums_map;
        Ok(count)
    }

    pub fn apply_to_track(&self, track: &mut Track) {
        let remote_tracks = self.remote_tracks.read().unwrap();
        let remote_audio = self.remote_audio.read().unwrap();
        let local = self.local_overrides.read().unwrap();

        let mut applied = false;

        if let Some(val) = remote_tracks.get(&track.id) {
            if let Some(title) = val.get("title").and_then(|v| v.as_str()) {
                track.title = title.to_string();
                applied = true;
            }
            if let Some(cover) = val.get("coverUri").and_then(|v| v.as_str()) {
                track.cover_url = Some(format_ym_cover(cover));
                applied = true;
            }
            if let Some(avail) = val.get("available").and_then(|v| v.as_bool()) {
                track.available = avail;
            }
            if let Some(duration) = val.get("durationMs").and_then(Value::as_u64) {
                track.duration_ms = duration;
                applied = true;
            }
            if let Some(artists) = val.get("artists").and_then(Value::as_array) {
                let replacement = artists
                    .iter()
                    .filter_map(|artist| {
                        let name = artist.get("name").and_then(Value::as_str)?;
                        let id = artist
                            .get("id")
                            .and_then(|value| value.as_str().map(str::to_owned).or_else(|| value.as_i64().map(|n| n.to_string())))
                            .unwrap_or_default();
                        Some(Artist { id, name: name.to_string(), cover_url: None })
                    })
                    .collect::<Vec<_>>();
                if !replacement.is_empty() {
                    track.artists = replacement;
                    applied = true;
                }
            }
        }

        if let Some(audio_url) = remote_audio.get(&track.id) {
            track.stream_url = Some(audio_url.clone());
            track.available = true;
            applied = true;
        }

        if let Some(ov) = local.get(&format!("track:{}", track.id)) {
            if let Some(title) = &ov.title {
                if !title.is_empty() {
                    track.title = title.clone();
                    applied = true;
                }
            }
            if let Some(artist_name) = &ov.artist_name {
                if !artist_name.is_empty() {
                    if let Some(first) = track.artists.first_mut() {
                        first.name = artist_name.clone();
                    }
                    applied = true;
                }
            }
            if let Some(cover) = &ov.cover_url {
                if !cover.is_empty() {
                    track.cover_url = Some(cover.clone());
                    applied = true;
                }
            }
            if let Some(audio) = &ov.audio_url {
                if !audio.is_empty() {
                    track.stream_url = Some(audio.clone());
                    track.available = true;
                    applied = true;
                }
            }
        }

        track.fckcensor_applied = applied;
    }

    /// Apply the canonical album track list from FckCensorData, including tracks
    /// that Yandex no longer returns in the album response.
    pub fn apply_to_album(&self, detail: &mut AlbumDetail) {
        let albums = self.remote_albums.read().unwrap();
        let Some(remote_album) = albums.get(&detail.album.id) else {
            return;
        };
        let Some(volumes) = remote_album.get("volumes").and_then(Value::as_array) else {
            return;
        };

        if let Some(title) = remote_album.get("title").and_then(Value::as_str) {
            if !title.is_empty() {
                detail.album.title = title.to_string();
            }
        }
        if let Some(cover) = remote_album.get("coverUri").and_then(Value::as_str) {
            detail.album.cover_url = Some(format_ym_cover(cover));
        }
        if let Some(artists) = remote_album.get("artists").and_then(Value::as_array) {
            let names = artists
                .iter()
                .filter_map(|artist| artist.get("name").and_then(Value::as_str))
                .collect::<Vec<_>>();
            if !names.is_empty() {
                detail.album.artist_name = Some(names.join(", "));
            }
        }
        if let Some(year) = remote_album.get("year").and_then(Value::as_i64) {
            detail.album.year = Some(year as i32);
        }
        if let Some(genre) = remote_album.get("genre").and_then(Value::as_str) {
            detail.album.genre = Some(genre.to_string());
        }
        if let Some(date) = remote_album.get("releaseDate").and_then(Value::as_str) {
            detail.album.release_date = Some(date.to_string());
        }

        let tracks = self.remote_tracks.read().unwrap();
        let audio = self.remote_audio.read().unwrap();
        let durations = self.remote_durations.read().unwrap();
        let current_order = std::mem::take(&mut detail.tracks);
        let original_ids = current_order.iter().map(|track| track.id.clone()).collect::<HashSet<_>>();
        let mut current = current_order
            .iter()
            .cloned()
            .map(|track| (track.id.clone(), track))
            .collect::<HashMap<_, _>>();
        let mut ordered = Vec::new();
        let mut seen = HashSet::new();

        for volume in volumes {
            let Some(items) = volume.as_array() else { continue };
            for item in items {
                let Some(id) = item
                    .get("id")
                    .and_then(|value| value.as_str().map(str::to_owned).or_else(|| value.as_i64().map(|n| n.to_string())))
                else {
                    continue;
                };
                if !seen.insert(id.clone()) {
                    continue;
                }

                let existing = current.remove(&id);
                let restored = existing.is_none();
                let track = existing.or_else(|| {
                    let metadata = tracks.get(&id);
                    let mut raw = metadata.and_then(Value::as_object).cloned().unwrap_or_else(Map::new);
                    raw.insert("id".into(), Value::String(id.clone()));
                    raw.entry("title").or_insert_with(|| Value::String("Трек без названия".into()));
                    let duration = item.get("durationMs").and_then(Value::as_u64)
                        .or_else(|| durations.get(&id).copied()).unwrap_or(0);
                    raw.entry("durationMs").or_insert_with(|| json!(duration));
                    raw.entry("available").or_insert_with(|| Value::Bool(audio.contains_key(&id)));
                    if !raw.contains_key("artists") {
                        if let Some(artists) = remote_album.get("artists").and_then(Value::as_array) {
                            raw.insert("artists".into(), Value::Array(artists.clone()));
                        }
                    }
                    raw.entry("albums").or_insert_with(|| json!([{
                        "id": detail.album.id,
                        "title": detail.album.title,
                        "coverUri": detail.album.cover_url,
                        "year": detail.album.year
                    }]));
                    if !raw.contains_key("coverUri") {
                        if let Some(cover) = &detail.album.cover_url {
                            raw.insert("coverUri".into(), Value::String(cover.clone()));
                        }
                    }
                    let mut restored = crate::yandex::parse_ym_track(&Value::Object(raw))?;
                    restored.album = Some(detail.album.clone());
                    Some(restored)
                });

                if let Some(mut track) = track {
                    track.album = Some(detail.album.clone());
                    if restored {
                        track.fckcensor_applied = true;
                    }
                    ordered.push(track);
                }
            }
        }

        // Keep any tracks returned by Yandex but not listed in the remote catalog.
        for original in current_order {
            if let Some(mut track) = current.remove(&original.id) {
                track.album = Some(detail.album.clone());
                ordered.push(track);
            }
        }
        drop(tracks);
        drop(audio);
        drop(durations);
        drop(albums);
        if !ordered.is_empty() {
            for track in &mut ordered {
                self.apply_to_track(track);
                if !original_ids.contains(&track.id) {
                    track.fckcensor_applied = true;
                }
            }
            detail.tracks = ordered;
        }
    }

    pub fn get_audio_replacement(&self, track_id: &str) -> Option<String> {
        if let Some(ov) = self.local_overrides.read().unwrap().get(&format!("track:{track_id}")) {
            if let Some(url) = &ov.audio_url {
                if !url.is_empty() {
                    return Some(url.clone());
                }
            }
        }
        self.remote_audio.read().unwrap().get(track_id).cloned()
    }
}

fn normalize_url(url: &str) -> String {
    if url.contains("://") {
        url.to_string()
    } else {
        format!("https://{url}")
    }
}

fn format_ym_cover(uri: &str) -> String {
    if uri.starts_with("http") {
        uri.replace("%%", "400x400")
    } else {
        format!("https://{}", uri.replace("%%", "400x400"))
    }
}
