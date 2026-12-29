use crate::models::{AppSettings, CustomPlaylist, FckCensorOverride, ListeningStats, Track, TrackSource};
use anyhow::Result;
use chrono::Local;
use rusqlite::{params, Connection};
use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(target_os = "windows")]
mod dpapi {
    use base64::Engine;
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    pub fn encrypt(plain: &str) -> String {
        if plain.is_empty() {
            return String::new();
        }
        let mut input = plain.as_bytes().to_vec();
        let in_blob = DataBlob {
            cb_data: input.len() as u32,
            pb_data: input.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return plain.to_string();
        }
        let enc_slice = unsafe {
            std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize)
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(enc_slice);
        unsafe {
            LocalFree(out_blob.pb_data as *mut c_void);
        }
        format!("dpapi:{b64}")
    }

    pub fn decrypt(stored: &str) -> String {
        let Some(b64) = stored.strip_prefix("dpapi:") else {
            return stored.to_string();
        };
        let Ok(mut raw) = base64::engine::general_purpose::STANDARD.decode(b64) else {
            return String::new();
        };
        let in_blob = DataBlob {
            cb_data: raw.len() as u32,
            pb_data: raw.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return String::new();
        }
        let dec_slice = unsafe {
            std::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize)
        };
        let out = String::from_utf8_lossy(dec_slice).to_string();
        unsafe {
            LocalFree(out_blob.pb_data as *mut c_void);
        }
        out
    }
}

#[cfg(not(target_os = "windows"))]
mod dpapi {
    pub fn encrypt(plain: &str) -> String {
        plain.to_string()
    }
    pub fn decrypt(stored: &str) -> String {
        stored.to_string()
    }
}

fn transform_secret_fields(s: &mut AppSettings, encrypt: bool) {
    let f = if encrypt { dpapi::encrypt } else { dpapi::decrypt };
    s.yandex_token = f(&s.yandex_token);
    s.soundcloud_oauth_token = f(&s.soundcloud_oauth_token);
    s.soundcloud_cookies = f(&s.soundcloud_cookies);
    s.spotify_access_token = f(&s.spotify_access_token);
    s.spotify_refresh_token = f(&s.spotify_refresh_token);
    s.spotify_sp_dc = f(&s.spotify_sp_dc);
    s.spotify_sp_key = f(&s.spotify_sp_key);
    s.spotify_web_cookies = f(&s.spotify_web_cookies);
    s.spotify_client_secret = f(&s.spotify_client_secret);
    s.volna_cloud_token = f(&s.volna_cloud_token);
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open() -> Result<Self> {
        let mut dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        dir.push("Volna");
        std::fs::create_dir_all(&dir)?;
        let db_path = dir.join("volna.db");
        let conn = Connection::open(db_path)?;

        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS listening_time (
                date TEXT PRIMARY KEY,
                seconds INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS slopless_cache (
                cache_key TEXT PRIMARY KEY,
                json TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS fckcensor_overrides (
                entity_type TEXT NOT NULL,
                entity_id TEXT NOT NULL,
                json TEXT NOT NULL,
                PRIMARY KEY (entity_type, entity_id)
            );
            CREATE TABLE IF NOT EXISTS recent_tracks (
                track_id TEXT PRIMARY KEY,
                json TEXT NOT NULL,
                played_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS custom_playlists (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                tracks_json TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS local_liked_tracks (
                track_key TEXT PRIMARY KEY,
                source TEXT NOT NULL,
                track_json TEXT NOT NULL,
                liked_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS spotify_like_links (
                track_key TEXT PRIMARY KEY,
                spotify_id TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS yandex_like_links (
                track_key TEXT PRIMARY KEY,
                yandex_id TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS soundcloud_like_links (
                track_key TEXT PRIMARY KEY,
                soundcloud_id TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS local_unliked_keys (
                track_key TEXT PRIMARY KEY
            );
            CREATE TABLE IF NOT EXISTS disliked_tracks (
                track_key TEXT PRIMARY KEY,
                norm_sig TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS vk_liked_cache (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                token_hash TEXT NOT NULL,
                tracks_json TEXT NOT NULL,
                total INTEGER NOT NULL DEFAULT 0,
                next_offset INTEGER NOT NULL DEFAULT 0,
                has_more INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );
            UPDATE local_liked_tracks SET source = 'vk' WHERE source = 'spotify' AND track_json LIKE '%\"source\":\"vk\"%';
            UPDATE local_liked_tracks SET source = 'youtube' WHERE source = 'spotify' AND track_json LIKE '%\"source\":\"youtube\"%';
            ",
        )?;
        let _ = conn.execute("ALTER TABLE custom_playlists ADD COLUMN cover_url TEXT DEFAULT ''", []);

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn load_settings(&self) -> AppSettings {
        let conn = self.conn.lock().unwrap();
        let res: rusqlite::Result<String> = conn.query_row(
            "SELECT value FROM settings WHERE key = 'app_settings'",
            [],
            |row| row.get(0),
        );
        match res {
            Ok(json) => {
                let mut s: AppSettings = serde_json::from_str(&json).unwrap_or_default();
                transform_secret_fields(&mut s, false);
                s
            }
            Err(_) => AppSettings::default(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let mut protected = settings.clone();
        transform_secret_fields(&mut protected, true);
        let json = serde_json::to_string(&protected)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    pub fn add_listening_seconds(&self, seconds: u64) -> Result<()> {
        if seconds == 0 {
            return Ok(());
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO listening_time (date, seconds) VALUES (?1, ?2)
             ON CONFLICT(date) DO UPDATE SET seconds = seconds + excluded.seconds",
            params![today, seconds as i64],
        )?;
        Ok(())
    }

    pub fn get_listening_stats(&self) -> ListeningStats {
        let today = Local::now().format("%Y-%m-%d").to_string();
        let conn = self.conn.lock().unwrap();
        let today_seconds: i64 = conn
            .query_row(
                "SELECT seconds FROM listening_time WHERE date = ?1",
                params![today],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let total_seconds: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(seconds), 0) FROM listening_time",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        ListeningStats {
            today_seconds: today_seconds.max(0) as u64,
            total_seconds: total_seconds.max(0) as u64,
        }
    }

    pub fn apply_cloud_stats(&self, cloud_today: u64, cloud_total: u64, force_exact: bool) -> ListeningStats {
        let today = Local::now().format("%Y-%m-%d").to_string();
        {
            let conn = self.conn.lock().unwrap();
            if force_exact {
                let _ = conn.execute("DELETE FROM listening_time", []);
                if cloud_today > 0 {
                    let _ = conn.execute(
                        "INSERT INTO listening_time (date, seconds) VALUES (?1, ?2)",
                        params![today, cloud_today as i64],
                    );
                }
                let base_prev = cloud_total.saturating_sub(cloud_today);
                if base_prev > 0 {
                    let _ = conn.execute(
                        "INSERT INTO listening_time (date, seconds) VALUES ('0000-cloud-sync', ?1)",
                        params![base_prev as i64],
                    );
                }
            } else {
                let cur_today: i64 = conn
                    .query_row(
                        "SELECT seconds FROM listening_time WHERE date = ?1",
                        params![today],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                if (cloud_today as i64) > cur_today {
                    let _ = conn.execute(
                        "INSERT INTO listening_time (date, seconds) VALUES (?1, ?2)
                         ON CONFLICT(date) DO UPDATE SET seconds = excluded.seconds",
                        params![today, cloud_today as i64],
                    );
                }
                let cur_total: i64 = conn
                    .query_row("SELECT COALESCE(SUM(seconds), 0) FROM listening_time", [], |r| r.get(0))
                    .unwrap_or(0);
                if (cloud_total as i64) > cur_total {
                    let diff = (cloud_total as i64) - cur_total;
                    let _ = conn.execute(
                        "INSERT INTO listening_time (date, seconds) VALUES ('0000-cloud-sync', ?1)
                         ON CONFLICT(date) DO UPDATE SET seconds = seconds + excluded.seconds",
                        params![diff],
                    );
                }
            }
        }
        self.get_listening_stats()
    }

    pub fn get_slopless_cache(&self, key: &str, max_age_secs: i64) -> Option<String> {
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        let res: rusqlite::Result<(String, i64)> = conn.query_row(
            "SELECT json, updated_at FROM slopless_cache WHERE cache_key = ?1",
            params![key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        );
        if let Ok((json, updated_at)) = res {
            if now - updated_at < max_age_secs {
                return Some(json);
            }
        }
        None
    }

    pub fn set_slopless_cache(&self, key: &str, json: &str) {
        let now = chrono::Utc::now().timestamp();
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO slopless_cache (cache_key, json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(cache_key) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
            params![key, json, now],
        );
    }

    pub fn save_fckcensor_override(&self, ov: &FckCensorOverride) -> Result<()> {
        let json = serde_json::to_string(ov)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO fckcensor_overrides (entity_type, entity_id, json) VALUES (?1, ?2, ?3)
             ON CONFLICT(entity_type, entity_id) DO UPDATE SET json = excluded.json",
            params![ov.entity_type, ov.entity_id, json],
        )?;
        Ok(())
    }

    pub fn delete_fckcensor_override(&self, entity_type: &str, entity_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM fckcensor_overrides WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
        )?;
        Ok(())
    }

    pub fn load_fckcensor_overrides(&self) -> Vec<FckCensorOverride> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare("SELECT json FROM fckcensor_overrides") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let rows = match stmt.query_map([], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return vec![],
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|j| serde_json::from_str::<FckCensorOverride>(&j).ok())
            .collect()
    }

    pub fn record_recent_track(&self, track: &Track) {
        let now = chrono::Utc::now().timestamp();
        let Ok(json) = serde_json::to_string(track) else {
            return;
        };
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO recent_tracks (track_id, json, played_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET json = excluded.json, played_at = excluded.played_at",
            params![track.id, json, now],
        );
    }

    pub fn get_recent_tracks(&self, limit: usize) -> Vec<Track> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT json FROM recent_tracks ORDER BY played_at DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let rows = match stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return vec![],
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|j| serde_json::from_str::<Track>(&j).ok())
            .collect()
    }

    pub fn list_custom_playlists(&self) -> Vec<CustomPlaylist> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, title, tracks_json, COALESCE(cover_url, '') FROM custom_playlists ORDER BY created_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let rows = match stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        }) {
            Ok(r) => r,
            Err(_) => return vec![],
        };
        rows.filter_map(|r| r.ok())
            .map(|(id, title, tracks_json, cov)| CustomPlaylist {
                id,
                title,
                tracks: serde_json::from_str(&tracks_json).unwrap_or_default(),
                cover_url: if cov.trim().is_empty() { None } else { Some(cov) },
            })
            .collect()
    }

    pub fn create_custom_playlist(&self, title: &str) -> Result<CustomPlaylist> {
        let now = chrono::Utc::now().timestamp_millis();
        let id = format!("cp_{now}");
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO custom_playlists (id, title, tracks_json, created_at) VALUES (?1, ?2, '[]', ?3)",
            params![id, title, now],
        )?;
        Ok(CustomPlaylist {
            id,
            title: title.to_string(),
            tracks: vec![],
            cover_url: None,
        })
    }

    pub fn create_custom_playlist_with_tracks(
        &self,
        title: &str,
        cover_url: &str,
        tracks: &[Track],
    ) -> Result<CustomPlaylist> {
        let now = chrono::Utc::now().timestamp_millis();
        let id = format!("cp_{now}");
        let tracks_json = serde_json::to_string(tracks).unwrap_or_else(|_| "[]".to_string());
        let cover_opt = if cover_url.trim().is_empty() {
            None
        } else {
            Some(cover_url.trim().to_string())
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO custom_playlists (id, title, tracks_json, cover_url, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, title, tracks_json, cover_opt.as_deref().unwrap_or(""), now],
        )?;
        Ok(CustomPlaylist {
            id,
            title: title.to_string(),
            tracks: tracks.to_vec(),
            cover_url: cover_opt,
        })
    }

    pub fn set_custom_playlist_cover(&self, playlist_id: &str, cover_url: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE custom_playlists SET cover_url = ?1 WHERE id = ?2",
            params![cover_url, playlist_id],
        )?;
        Ok(())
    }

    pub fn add_track_to_custom_playlist(&self, playlist_id: &str, track: &Track) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let raw: String = conn.query_row(
            "SELECT tracks_json FROM custom_playlists WHERE id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        let mut tracks: Vec<Track> = serde_json::from_str(&raw).unwrap_or_default();
        if !tracks.iter().any(|t| t.id == track.id) {
            tracks.push(track.clone());
        }
        let updated = serde_json::to_string(&tracks)?;
        conn.execute(
            "UPDATE custom_playlists SET tracks_json = ?1 WHERE id = ?2",
            params![updated, playlist_id],
        )?;
        Ok(())
    }

    pub fn remove_track_from_custom_playlist(&self, playlist_id: &str, track_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let raw: String = conn.query_row(
            "SELECT tracks_json FROM custom_playlists WHERE id = ?1",
            params![playlist_id],
            |r| r.get(0),
        )?;
        let mut tracks: Vec<Track> = serde_json::from_str(&raw).unwrap_or_default();
        tracks.retain(|t| t.id != track_id);
        let updated = serde_json::to_string(&tracks)?;
        conn.execute(
            "UPDATE custom_playlists SET tracks_json = ?1 WHERE id = ?2",
            params![updated, playlist_id],
        )?;
        Ok(())
    }

    pub fn delete_custom_playlist(&self, playlist_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM custom_playlists WHERE id = ?1", params![playlist_id])?;
        Ok(())
    }

    pub fn save_local_liked_track(&self, track: &Track) -> Result<()> {
        let src = match track.source {
            TrackSource::Yandex => "yandex",
            TrackSource::Soundcloud => "soundcloud",
            TrackSource::Spotify => "spotify",
            TrackSource::Youtube => "youtube",
            TrackSource::Vk => "vk",
        };
        let key = format!("{src}:{}", track.id);
        let json = serde_json::to_string(track)?;
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO local_liked_tracks (track_key, source, track_json, liked_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(track_key) DO UPDATE SET track_json = excluded.track_json, liked_at = excluded.liked_at",
            params![key, src, json, now],
        )?;
        conn.execute("DELETE FROM local_unliked_keys WHERE track_key = ?1", params![key])?;
        Ok(())
    }

    pub fn remove_local_liked_track(&self, source: &str, track_id: &str) -> Result<()> {
        let key = format!("{source}:{track_id}");
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM local_liked_tracks WHERE track_key = ?1",
            params![key],
        )?;
        conn.execute(
            "INSERT OR REPLACE INTO local_unliked_keys (track_key) VALUES (?1)",
            params![key],
        )?;
        Ok(())
    }

    pub fn clear_local_unliked(&self, source: &str, track_id: &str) -> Result<()> {
        let key = format!("{source}:{track_id}");
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM local_unliked_keys WHERE track_key = ?1", params![key])?;
        Ok(())
    }

    pub fn get_local_unliked_keys(&self, source: Option<&str>) -> std::collections::HashSet<String> {
        let conn = self.conn.lock().unwrap();
        let mut out = std::collections::HashSet::new();
        if let Some(src) = source {
            let prefix = format!("{src}:%");
            if let Ok(mut stmt) = conn.prepare("SELECT track_key FROM local_unliked_keys WHERE track_key LIKE ?1") {
                if let Ok(rows) = stmt.query_map(params![prefix], |r| r.get::<_, String>(0)) {
                    for row in rows.flatten() {
                        out.insert(row);
                    }
                }
            }
        } else if let Ok(mut stmt) = conn.prepare("SELECT track_key FROM local_unliked_keys") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for row in rows.flatten() {
                    out.insert(row);
                }
            }
        }
        out
    }

    pub fn get_local_liked_tracks(&self, source: Option<&str>) -> Vec<Track> {
        let conn = self.conn.lock().unwrap();
        let query = match source {
            Some(_) => "SELECT track_json FROM local_liked_tracks WHERE source = ?1 ORDER BY liked_at DESC",
            None => "SELECT track_json FROM local_liked_tracks ORDER BY liked_at DESC",
        };
        let mut stmt = match conn.prepare(query) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let out: Vec<Track> = if let Some(src) = source {
            stmt.query_map(params![src], |r| r.get::<_, String>(0))
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|r| r.ok())
                .filter_map(|j| serde_json::from_str::<Track>(&j).ok())
                .collect()
        } else {
            stmt.query_map([], |r| r.get::<_, String>(0))
                .ok()
                .into_iter()
                .flatten()
                .filter_map(|r| r.ok())
                .filter_map(|j| serde_json::from_str::<Track>(&j).ok())
                .collect()
        };
        out
    }

    /// Remembers which Spotify track a liked non-Spotify track (SoundCloud /
    /// Яндекс Музыка) was mirrored to, so an unlike removes the same track.
    pub fn set_like_link(&self, track_key: &str, spotify_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO spotify_like_links (track_key, spotify_id) VALUES (?1, ?2)
             ON CONFLICT(track_key) DO UPDATE SET spotify_id = excluded.spotify_id",
            params![track_key, spotify_id],
        )?;
        Ok(())
    }

    pub fn get_like_link(&self, track_key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT spotify_id FROM spotify_like_links WHERE track_key = ?1",
            params![track_key],
            |r| r.get::<_, String>(0),
        )
        .ok()
    }

    pub fn remove_like_link(&self, track_key: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM spotify_like_links WHERE track_key = ?1",
            params![track_key],
        )?;
        Ok(())
    }

    /// Remembers which Яндекс Музыка track a liked non-Yandex track was
    /// mirrored to, so an unlike removes the same track.
    pub fn set_yandex_like_link(&self, track_key: &str, yandex_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO yandex_like_links (track_key, yandex_id) VALUES (?1, ?2)
             ON CONFLICT(track_key) DO UPDATE SET yandex_id = excluded.yandex_id",
            params![track_key, yandex_id],
        )?;
        Ok(())
    }

    pub fn get_yandex_like_link(&self, track_key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT yandex_id FROM yandex_like_links WHERE track_key = ?1",
            params![track_key],
            |r| r.get::<_, String>(0),
        )
        .ok()
    }

    pub fn remove_yandex_like_link(&self, track_key: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM yandex_like_links WHERE track_key = ?1",
            params![track_key],
        )?;
        Ok(())
    }

    /// Remembers which SoundCloud track a liked track from another source was
    /// mirrored to, so an unlike removes the same track.
    pub fn set_soundcloud_like_link(&self, track_key: &str, soundcloud_id: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO soundcloud_like_links (track_key, soundcloud_id) VALUES (?1, ?2)
             ON CONFLICT(track_key) DO UPDATE SET soundcloud_id = excluded.soundcloud_id",
            params![track_key, soundcloud_id],
        )?;
        Ok(())
    }

    pub fn get_soundcloud_like_link(&self, track_key: &str) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT soundcloud_id FROM soundcloud_like_links WHERE track_key = ?1",
            params![track_key],
            |r| r.get::<_, String>(0),
        )
        .ok()
    }

    pub fn remove_soundcloud_like_link(&self, track_key: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM soundcloud_like_links WHERE track_key = ?1",
            params![track_key],
        )?;
        Ok(())
    }

    pub fn load_vk_liked_cache(&self, token: &str) -> Option<(Vec<Track>, usize, usize, bool, i64)> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(token.trim().as_bytes());
        let token_hash = hex::encode(h.finalize());
        let conn = self.conn.lock().unwrap();
        let row: rusqlite::Result<(String, i64, i64, i64, i64)> = conn.query_row(
            "SELECT tracks_json, total, next_offset, has_more, updated_at FROM vk_liked_cache WHERE id = 1 AND token_hash = ?1",
            params![token_hash],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        );
        let (json, total, next_offset, has_more, updated_at) = row.ok()?;
        let tracks: Vec<Track> = serde_json::from_str(&json).ok()?;
        Some((tracks, total.max(0) as usize, next_offset.max(0) as usize, has_more != 0, updated_at))
    }

    pub fn save_vk_liked_cache(
        &self,
        token: &str,
        tracks: &[Track],
        total: usize,
        next_offset: usize,
        has_more: bool,
    ) -> Result<()> {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(token.trim().as_bytes());
        let token_hash = hex::encode(h.finalize());
        let json = serde_json::to_string(tracks)?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO vk_liked_cache (id, token_hash, tracks_json, total, next_offset, has_more, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
            params![token_hash, json, total as i64, next_offset as i64, if has_more { 1 } else { 0 }, now],
        )?;
        Ok(())
    }

    pub fn clear_vk_liked_cache(&self) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute("DELETE FROM vk_liked_cache", []);
    }

    pub fn get_local_liked_keys(&self) -> Vec<String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare("SELECT track_key FROM local_liked_tracks") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        stmt.query_map([], |r| r.get::<_, String>(0))
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|r| r.ok())
            .collect()
    }

    pub fn add_disliked_track(
        &self,
        source: &str,
        track_id: &str,
        artist: &str,
        title: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let track_key = format!("{}:{}", source.trim().to_lowercase(), track_id.trim());
        let norm_sig = format!("{}|{}", artist.trim().to_lowercase(), title.trim().to_lowercase());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        conn.execute(
            "INSERT OR REPLACE INTO disliked_tracks (track_key, norm_sig, created_at) VALUES (?1, ?2, ?3)",
            params![track_key, norm_sig, now],
        )?;
        Ok(())
    }

    pub fn get_disliked_sets(
        &self,
    ) -> (std::collections::HashSet<String>, std::collections::HashSet<String>) {
        let mut keys = std::collections::HashSet::new();
        let mut sigs = std::collections::HashSet::new();
        let conn = self.conn.lock().unwrap();
        if let Ok(mut stmt) = conn.prepare("SELECT track_key, norm_sig FROM disliked_tracks") {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    if !row.0.is_empty() {
                        keys.insert(row.0);
                    }
                    if !row.1.is_empty() && row.1 != "|" {
                        sigs.insert(row.1);
                    }
                }
            }
        }
        (keys, sigs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_and_plaintext_compat() {
        let secret = "y0_AgAAAAB_test_token_12345";
        let enc = dpapi::encrypt(secret);
        #[cfg(target_os = "windows")]
        assert!(enc.starts_with("dpapi:"), "expected dpapi prefix, got {enc}");
        assert_eq!(dpapi::decrypt(&enc), secret);
        assert_eq!(dpapi::decrypt("legacy_plaintext_token"), "legacy_plaintext_token");
        assert_eq!(dpapi::encrypt(""), "");
    }
}
