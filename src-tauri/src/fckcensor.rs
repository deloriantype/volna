use crate::db::Database;
use crate::models::{Album, AlbumDetail, Artist, FckCensorOverride, Track, TrackSource};
use anyhow::Result;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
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
        if let Some(cache_path) = cache_file_path() {
            if let Ok(raw) = std::fs::read_to_string(cache_path) {
                if let Ok(json) = serde_json::from_str::<Value>(&raw) {
                    let _ = engine.load_from_json(&json);
                }
            }
        }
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

    pub async fn refresh_remote(&self, client: &reqwest::Client) -> Result<usize> {
        let resp = client.get(FCKCENSOR_LIST_URL).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("fckcensor HTTP {}", resp.status());
        }
        let text = resp.text().await?;
        let json: Value = serde_json::from_str(&text)?;
        let valid_sources = json
            .get("sources")
            .and_then(|s| s.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false);
        if !valid_sources {
            anyhow::bail!("fckcensor invalid payload: missing non-empty sources");
        }
        let count = self.load_from_json(&json);
        if count > 0 {
            if let Some(cache_path) = cache_file_path() {
                if let Some(parent) = cache_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(cache_path, text);
            }
        }
        Ok(count)
    }

    pub fn load_from_json(&self, json: &Value) -> usize {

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
                                    if let Some(dur) = item.get("durationMs").and_then(|v| v.as_u64()).filter(|&d| d > 0) {
                                        durations_map.entry(id.clone()).or_insert(dur);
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
        count
    }

    pub fn apply_to_track(&self, track: &mut Track) {
        let remote_tracks = self.remote_tracks.read().unwrap();
        let remote_audio = self.remote_audio.read().unwrap();
        let remote_durations = self.remote_durations.read().unwrap();
        let remote_artists = self.remote_artists.read().unwrap();
        let remote_albums = self.remote_albums.read().unwrap();
        let local = self.local_overrides.read().unwrap();

        let mut applied = false;

        if track.duration_ms == 0 {
            if let Some(&dur) = remote_durations.get(&track.id) {
                track.duration_ms = dur;
                applied = true;
            }
        }

        if let Some(val) = remote_tracks.get(&track.id) {
            if let Some(title) = val.get("title").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                track.title = title.to_string();
                applied = true;
            }
            if let Some(ver) = val.get("version").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                track.version = Some(ver.to_string());
                applied = true;
            }
            if let Some(dur) = val.get("durationMs").and_then(|v| v.as_u64()).filter(|&d| d > 0) {
                if track.duration_ms == 0 {
                    track.duration_ms = dur;
                    applied = true;
                }
            }
            let cover = val
                .get("coverUri")
                .and_then(|v| v.as_str())
                .or_else(|| val.get("ogImage").and_then(|v| v.as_str()))
                .or_else(|| val.get("cover").and_then(|c| c.get("uri")).and_then(|v| v.as_str()));
            if let Some(c) = cover.filter(|s| !s.trim().is_empty()) {
                track.cover_url = Some(format_ym_cover(c));
                applied = true;
            }
            if let Some(artists_arr) = val.get("artists").and_then(|v| v.as_array()) {
                let parsed: Vec<Artist> = artists_arr
                    .iter()
                    .filter_map(|a| {
                        let name = a.get("name").and_then(|n| n.as_str())?.trim().to_string();
                        if name.is_empty() {
                            return None;
                        }
                        let id = a
                            .get("id")
                            .and_then(|i| i.as_i64().map(|n| n.to_string()).or_else(|| i.as_str().map(|s| s.to_string())))
                            .unwrap_or_default();
                        let cov = a
                            .get("cover")
                            .and_then(|c| c.get("uri"))
                            .and_then(|u| u.as_str())
                            .map(format_ym_cover);
                        Some(Artist { id, name, cover_url: cov })
                    })
                    .collect();
                if !parsed.is_empty() {
                    track.artists = parsed;
                    applied = true;
                }
            }
            if track.album.as_ref().is_none_or(|a| a.title.trim().is_empty()) {
                if let Some(alb_val) = val
                    .get("albums")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                {
                    let alb_id = alb_val
                        .get("id")
                        .and_then(|i| i.as_i64().map(|n| n.to_string()).or_else(|| i.as_str().map(|s| s.to_string())))
                        .unwrap_or_else(|| track.album.as_ref().map(|a| a.id.clone()).unwrap_or_default());
                    let alb_title = alb_val
                        .get("title")
                        .and_then(|t| t.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| track.album.as_ref().map(|a| a.title.clone()))
                        .unwrap_or_default();
                    let alb_year = alb_val
                        .get("year")
                        .and_then(|y| y.as_i64())
                        .map(|y| y as i32)
                        .or_else(|| track.album.as_ref().and_then(|a| a.year));
                    let alb_cov = alb_val
                        .get("coverUri")
                        .and_then(|u| u.as_str())
                        .or_else(|| alb_val.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str()))
                        .map(format_ym_cover)
                        .or_else(|| track.album.as_ref().and_then(|a| a.cover_url.clone()));
                    if !alb_title.is_empty() || alb_cov.is_some() {
                        track.album = Some(Album {
                            id: alb_id,
                            title: alb_title,
                            artist_name: track.artists.first().map(|a| a.name.clone()),
                            year: alb_year,
                            release_date: track.album.as_ref().and_then(|a| a.release_date.clone()),
                            genre: track.album.as_ref().and_then(|a| a.genre.clone()),
                            cover_url: alb_cov.clone(),
                            label: track.album.as_ref().and_then(|a| a.label.clone()),
                        });
                        if track.cover_url.is_none() {
                            track.cover_url = alb_cov;
                        }
                        applied = true;
                    }
                }
            }
            if val.get("available").and_then(|v| v.as_bool()).unwrap_or(true) {
                track.available = true;
                applied = true;
            }
        }

        // Apply remote_artists overrides
        for art in track.artists.iter_mut() {
            if let Some(aval) = remote_artists.get(&art.id) {
                if let Some(name) = aval.get("name").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    art.name = name.to_string();
                    applied = true;
                }
                if let Some(cov) = aval
                    .get("cover")
                    .and_then(|c| c.get("uri"))
                    .and_then(|u| u.as_str())
                    .or_else(|| aval.get("coverUri").and_then(|u| u.as_str()))
                {
                    art.cover_url = Some(format_ym_cover(cov));
                    applied = true;
                }
            }
        }

        // Apply remote_albums overrides
        if let Some(alb) = track.album.as_mut() {
            if let Some(alval) = remote_albums.get(&alb.id) {
                if let Some(title) = alval.get("title").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    alb.title = title.to_string();
                    applied = true;
                }
                if let Some(year) = alval.get("year").and_then(|v| v.as_i64()) {
                    alb.year = Some(year as i32);
                }
                if let Some(cov) = alval
                    .get("coverUri")
                    .and_then(|u| u.as_str())
                    .or_else(|| alval.get("ogImage").and_then(|u| u.as_str()))
                    .or_else(|| alval.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str()))
                {
                    let formatted = format_ym_cover(cov);
                    alb.cover_url = Some(formatted.clone());
                    if track.cover_url.is_none() {
                        track.cover_url = Some(formatted);
                    }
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
                    } else {
                        track.artists.push(Artist {
                            id: String::new(),
                            name: artist_name.clone(),
                            cover_url: None,
                        });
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

    pub fn get_album_missing_track_ids(
        &self,
        album_id: &str,
        existing_ids: &HashSet<String>,
    ) -> Vec<String> {
        let mut ordered = Vec::new();
        let mut seen = HashSet::new();

        {
            let remote_albums = self.remote_albums.read().unwrap();
            if let Some(alb) = remote_albums.get(album_id) {
                if let Some(vols) = alb.get("volumes").and_then(|v| v.as_array()) {
                    for vol in vols {
                        if let Some(arr) = vol.as_array() {
                            for item in arr {
                                if let Some(tid) = extract_id_str(item) {
                                    if !existing_ids.contains(&tid) && seen.insert(tid.clone()) {
                                        ordered.push(tid);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        {
            let remote_tracks = self.remote_tracks.read().unwrap();
            for (tid, tval) in remote_tracks.iter() {
                let in_album = tval
                    .get("albums")
                    .and_then(|a| a.as_array())
                    .map(|arr| arr.iter().any(|al| extract_id_str(al).as_deref() == Some(album_id)))
                    .unwrap_or(false);
                if in_album && !existing_ids.contains(tid) && seen.insert(tid.clone()) {
                    ordered.push(tid.clone());
                }
            }
        }

        ordered
    }

    pub fn parse_remote_track(&self, track_id: &str, fallback_album: Option<&Album>) -> Option<Track> {
        let has_track = self.remote_tracks.read().unwrap().contains_key(track_id);
        let has_audio = self.remote_audio.read().unwrap().contains_key(track_id);
        let has_local = self
            .local_overrides
            .read()
            .unwrap()
            .contains_key(&format!("track:{track_id}"));
        if !has_track && !has_audio && !has_local {
            return None;
        }

        let mut t = Track {
            id: track_id.to_string(),
            source: TrackSource::Yandex,
            title: format!("Трек #{track_id}"),
            version: None,
            artists: fallback_album
                .and_then(|a| a.artist_name.as_ref())
                .map(|n| {
                    vec![Artist {
                        id: String::new(),
                        name: n.clone(),
                        cover_url: None,
                    }]
                })
                .unwrap_or_default(),
            album: fallback_album.cloned(),
            cover_url: fallback_album.and_then(|a| a.cover_url.clone()),
            duration_ms: 0,
            explicit: false,
            available: has_audio || has_local,
            bitrate: None,
            codec: None,
            stream_url: None,
            background_video_url: None,
            share_url: None,
            play_count: None,
            fckcensor_applied: true,
            slopless: None,
        };
        self.apply_to_track(&mut t);
        Some(t)
    }

    pub fn apply_to_album_detail(&self, detail: &mut AlbumDetail, fetched_missing: Vec<Track>) {
        // Patch album metadata from remote_albums if present
        {
            let remote_albums = self.remote_albums.read().unwrap();
            if let Some(alval) = remote_albums.get(&detail.album.id) {
                if let Some(title) = alval.get("title").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    detail.album.title = title.to_string();
                }
                if let Some(year) = alval.get("year").and_then(|v| v.as_i64()) {
                    detail.album.year = Some(year as i32);
                }
                if let Some(rd) = alval.get("releaseDate").and_then(|v| v.as_str()) {
                    detail.album.release_date = Some(rd.to_string());
                }
                if let Some(genre) = alval.get("genre").and_then(|v| v.as_str()) {
                    detail.album.genre = Some(genre.to_string());
                }
                if let Some(cov) = alval
                    .get("coverUri")
                    .and_then(|u| u.as_str())
                    .or_else(|| alval.get("ogImage").and_then(|u| u.as_str()))
                    .or_else(|| alval.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str()))
                {
                    detail.album.cover_url = Some(format_ym_cover(cov));
                }
            }
        }

        let normalize_album_track = |t: &mut Track, is_restored: bool| {
            if is_restored {
                let alb_title = t.album.as_ref().map(|a| a.title.trim()).unwrap_or("");
                if !detail.album.title.trim().is_empty() && alb_title != detail.album.title.trim() {
                    t.album = Some(detail.album.clone());
                    if detail.album.cover_url.is_some() {
                        t.cover_url = detail.album.cover_url.clone();
                    }
                    if let Some(ref album_artist) = detail.album.artist_name {
                        let needle = album_artist.trim().to_lowercase();
                        if !needle.is_empty()
                            && !t.artists.iter().any(|a| a.name.trim().to_lowercase() == needle)
                        {
                            t.artists = vec![Artist {
                                id: String::new(),
                                name: album_artist.clone(),
                                cover_url: None,
                            }];
                        }
                    }
                }
            }
            if t.cover_url.is_none() {
                t.cover_url = detail.album.cover_url.clone();
            }
        };

        let original_order: Vec<String> = detail.tracks.iter().map(|t| t.id.clone()).collect();
        let fetched_order: Vec<String> = fetched_missing.iter().map(|t| t.id.clone()).collect();

        let mut by_id: HashMap<String, (Track, bool)> = HashMap::new();
        for mut t in detail.tracks.drain(..) {
            normalize_album_track(&mut t, false);
            by_id.insert(t.id.clone(), (t, false));
        }
        for mut t in fetched_missing {
            if t.album.is_none() {
                t.album = Some(detail.album.clone());
            }
            normalize_album_track(&mut t, true);
            by_id.entry(t.id.clone()).or_insert((t, true));
        }

        let mut ordered_tracks = Vec::new();
        let mut used = HashSet::new();

        // 1. Follow remote_albums[id].volumes order if available
        let vol_ids: Vec<String> = {
            let remote_albums = self.remote_albums.read().unwrap();
            remote_albums
                .get(&detail.album.id)
                .and_then(|a| a.get("volumes"))
                .and_then(|v| v.as_array())
                .map(|vols| {
                    vols.iter()
                        .filter_map(|v| v.as_array())
                        .flatten()
                        .filter_map(extract_id_str)
                        .collect()
                })
                .unwrap_or_default()
        };

        for tid in vol_ids {
            if !used.insert(tid.clone()) {
                continue;
            }
            if let Some((t, _)) = by_id.remove(&tid) {
                ordered_tracks.push(t);
            } else if let Some(mut t) = self.parse_remote_track(&tid, Some(&detail.album)) {
                normalize_album_track(&mut t, true);
                ordered_tracks.push(t);
            }
        }

        // 2. Preserve original album order, then fetched missing order, then any leftover
        for tid in original_order.into_iter().chain(fetched_order) {
            if let Some((t, _)) = by_id.remove(&tid) {
                if used.insert(tid) {
                    ordered_tracks.push(t);
                }
            }
        }
        for (tid, (t, _)) in by_id.drain() {
            if used.insert(tid) {
                ordered_tracks.push(t);
            }
        }

        // 3. Append any extra tracks from remote_tracks pointing to this album
        let extra_ids = self.get_album_missing_track_ids(&detail.album.id, &used);
        for tid in extra_ids {
            if used.insert(tid.clone()) {
                if let Some(mut t) = self.parse_remote_track(&tid, Some(&detail.album)) {
                    normalize_album_track(&mut t, true);
                    ordered_tracks.push(t);
                }
            }
        }

        detail.tracks = ordered_tracks;
    }

    pub fn build_album_detail_from_remote(&self, album_id: &str) -> Option<AlbumDetail> {
        let remote_albums = self.remote_albums.read().unwrap();
        let alval = remote_albums.get(album_id)?;
        let title = alval
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("Восстановленный альбом")
            .to_string();
        let cover_url = alval
            .get("coverUri")
            .and_then(|u| u.as_str())
            .or_else(|| alval.get("ogImage").and_then(|u| u.as_str()))
            .or_else(|| alval.get("cover").and_then(|c| c.get("uri")).and_then(|u| u.as_str()))
            .map(format_ym_cover);
        let artist_name = alval
            .get("artists")
            .and_then(|a| a.as_array())
            .and_then(|arr| arr.first())
            .and_then(|a| a.get("name"))
            .and_then(|n| n.as_str())
            .map(|s| s.to_string());
        let album = Album {
            id: album_id.to_string(),
            title,
            artist_name,
            year: alval.get("year").and_then(|y| y.as_i64()).map(|y| y as i32),
            release_date: alval.get("releaseDate").and_then(|d| d.as_str()).map(|s| s.to_string()),
            genre: alval.get("genre").and_then(|g| g.as_str()).map(|s| s.to_string()),
            cover_url,
            label: None,
        };
        drop(remote_albums);

        let mut detail = AlbumDetail {
            album,
            tracks: Vec::new(),
        };
        self.apply_to_album_detail(&mut detail, Vec::new());
        if detail.tracks.is_empty() {
            None
        } else {
            Some(detail)
        }
    }
}

fn cache_file_path() -> Option<PathBuf> {
    let mut dir = dirs::data_dir()?;
    dir.push("Volna");
    dir.push("fckcensor_list_v2.json");
    Some(dir)
}

fn extract_id_str(v: &Value) -> Option<String> {
    if let Some(n) = v.as_i64() {
        return Some(n.to_string());
    }
    if let Some(s) = v.as_str() {
        return Some(s.split(':').next().unwrap_or(s).to_string());
    }
    v.get("id").and_then(|id| {
        id.as_i64()
            .map(|n| n.to_string())
            .or_else(|| id.as_str().map(|s| s.split(':').next().unwrap_or(s).to_string()))
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Album, Artist, Track, TrackSource};

    fn dummy_track(id: &str) -> Track {
        Track {
            id: id.to_string(),
            source: TrackSource::Yandex,
            title: id.to_string(),
            version: None,
            artists: vec![Artist {
                id: "1".into(),
                name: "Artist".into(),
                cover_url: None,
            }],
            album: None,
            cover_url: None,
            duration_ms: 1000,
            explicit: false,
            available: true,
            bitrate: None,
            codec: None,
            stream_url: None,
            background_video_url: None,
            share_url: None,
            play_count: None,
            fckcensor_applied: false,
            slopless: None,
        }
    }

    #[test]
    fn apply_to_album_detail_preserves_track_order() {
        let state = FckCensorEngine::default();
        let mut detail = AlbumDetail {
            album: Album {
                id: "99999".into(),
                title: "Test Album".into(),
                artist_name: Some("Artist".into()),
                year: None,
                release_date: None,
                genre: None,
                cover_url: None,
                label: None,
            },
            tracks: (1..=12).map(|i| dummy_track(&format!("t{i}"))).collect(),
        };
        state.apply_to_album_detail(&mut detail, Vec::new());
        let ids: Vec<String> = detail.tracks.into_iter().map(|t| t.id).collect();
        let expected: Vec<String> = (1..=12).map(|i| format!("t{i}")).collect();
        assert_eq!(ids, expected);
    }
}
