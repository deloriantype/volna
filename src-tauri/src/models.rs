use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum TrackSource {
    Yandex,
    Soundcloud,
    Spotify,
    Youtube,
    Vk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinnedArtist {
    pub id: String,
    pub name: String,
    pub cover_url: Option<String>,
    pub source: TrackSource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub artist_name: Option<String>,
    pub year: Option<i32>,
    pub release_date: Option<String>,
    pub genre: Option<String>,
    pub cover_url: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LandingData {
    pub personal_playlists: Vec<Playlist>,
    pub chart_tracks: Vec<Track>,
    pub new_releases: Vec<Album>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistReleaseCard {
    pub id: String,
    pub source: TrackSource,
    pub title: String,
    pub artist_name: String,
    pub cover_url: Option<String>,
    pub release_type: String,
    pub release_date: Option<String>,
    pub upcoming: bool,
    pub track: Option<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtistDetail {
    pub id: String,
    pub source: TrackSource,
    pub name: String,
    pub cover_url: Option<String>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub followers: Option<u64>,
    /// Spotify-style monthly listeners (слушателей в месяц).
    #[serde(default)]
    pub monthly_listeners: Option<u64>,
    pub likes_count: Option<u64>,
    pub albums_count: Option<u32>,
    pub tracks_count: Option<u32>,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<Album>,
    #[serde(default)]
    pub featured_releases: Vec<ArtistReleaseCard>,
    #[serde(default)]
    pub similar_artists: Vec<Artist>,
    #[serde(default)]
    pub photos: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPlaylist {
    pub id: String,
    pub title: String,
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SloplessResult {
    pub is_ai: bool,
    pub score: i32,
    pub ai_tracks: Option<i32>,
    pub total_tracks: Option<i32>,
    pub percent: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub source: TrackSource,
    pub title: String,
    pub version: Option<String>,
    pub artists: Vec<Artist>,
    pub album: Option<Album>,
    pub cover_url: Option<String>,
    pub duration_ms: u64,
    pub explicit: bool,
    pub available: bool,
    pub bitrate: Option<u32>,
    pub codec: Option<String>,
    pub stream_url: Option<String>,
    #[serde(default)]
    pub background_video_url: Option<String>,
    #[serde(default)]
    pub share_url: Option<String>,
    #[serde(default)]
    pub play_count: Option<u64>,
    pub fckcensor_applied: bool,
    pub slopless: Option<SloplessResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: String,
    pub kind: Option<i64>,
    pub uid: Option<i64>,
    pub source: TrackSource,
    pub title: String,
    pub description: Option<String>,
    pub track_count: u32,
    pub cover_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsWord {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsLine {
    pub time_ms: u64,
    pub text: String,
    #[serde(default)]
    pub words: Vec<LyricsWord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsData {
    pub synced: bool,
    pub lines: Vec<LyricsLine>,
    pub plain: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioTelemetry {
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub beat_impulse: f32,
    pub spectrum: Vec<f32>,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DominantColors {
    pub a: [u8; 3],
    pub b: [u8; 3],
    pub c: [u8; 3],
}

impl Default for DominantColors {
    fn default() -> Self {
        Self {
            a: [138, 99, 179],
            b: [80, 160, 255],
            c: [255, 90, 160],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CustomHotkeyBinding {
    pub id: String,
    pub action: String,
    pub shortcut: String,
    pub value: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HotkeysConfig {
    pub enabled: bool,
    pub play_pause: String,
    pub next_track: String,
    pub prev_track: String,
    pub like_track: String,
    pub copy_track: String,
    pub toggle_stage: String,
    pub toggle_zen: String,
    pub vol_up: String,
    pub vol_down: String,
    #[serde(default)]
    pub custom_bindings: Vec<CustomHotkeyBinding>,
}

impl Default for HotkeysConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            play_pause: "Alt+P".to_string(),
            next_track: "Alt+Right".to_string(),
            prev_track: "Alt+Left".to_string(),
            like_track: "Alt+L".to_string(),
            copy_track: "Ctrl+Shift+C".to_string(),
            toggle_stage: "Ctrl+Shift+B".to_string(),
            toggle_zen: "Ctrl+Shift+Z".to_string(),
            vol_up: "Alt+Up".to_string(),
            vol_down: "Alt+Down".to_string(),
            custom_bindings: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub yandex_token: String,
    #[serde(default)]
    pub vk_token: String,
    #[serde(default)]
    pub vk_cookies: String,
    #[serde(default)]
    pub ytmusic_standalone: bool,
    #[serde(default)]
    pub ytmusic_cookies: String,
    #[serde(default)]
    pub ytmusic_account: String,
    pub soundcloud_client_id: String,
    pub soundcloud_oauth_token: String,
    #[serde(default)]
    pub soundcloud_cookies: String,
    pub soundcloud_proxy: String,
    pub spotify_access_token: String,
    pub spotify_refresh_token: String,
    pub spotify_sp_dc: String,
    /// Secondary web cookie saved at login (sp_key), sent alongside sp_dc.
    pub spotify_sp_key: String,
    /// Cookie header captured from the login window (all *.spotify.com cookies).
    pub spotify_web_cookies: String,
    /// Cached TOTP secrets parsed from the web player bundle: "61:<hex>;60:<hex>;…"
    pub spotify_totp_secrets: String,
    /// CDN URL of the web player bundle the TOTP secrets came from.
    pub spotify_bundle_url: String,
    pub spotify_client_id: String,
    pub spotify_client_secret: String,
    pub spotify_proxy: String,
    #[serde(default)]
    pub volna_cloud_token: String,
    /// Unix time (seconds) when spotify_access_token expires; 0 = unknown.
    pub spotify_token_expires_at: i64,
    /// When true, every like is duplicated to `like_priority_account` instead of
    /// the platform the track was found on.
    pub like_priority_enabled: bool,
    /// Priority like account: "yandex" | "spotify" | "soundcloud" ("" = none).
    pub like_priority_account: String,
    // Built-in DPI bypass proxy
    pub dpi_bypass_enabled: bool,
    pub dpi_strategy: String,
    #[serde(default = "default_dpi_mode")]
    pub dpi_mode: String, // "builtin" | "windivert" | "auto"
    #[serde(default = "default_windivert_preset")]
    pub windivert_preset: String, // "fake_multisplit" | "fake_disorder" | "split_badsum"
    pub dpi_use_doh: bool,
    pub dpi_port: u16,
    // DrainWave Visuals
    pub shader_bg: bool,
    pub bass_quake: bool,
    pub quake_amp: f32,
    pub cover_pulse: bool,
    pub edge_flash: bool,
    pub particles: bool,
    pub glass_blur: u32,
    pub glass_opacity: f32,
    pub vinyl_mode: bool,
    pub hide_titlebar_buttons: bool,
    pub stage_layout: String,
    pub lyrics_style: String,
    pub lyrics_blur_focus: bool,
    pub lyrics_offset_ms: i32,
    pub prefer_lrclib_lyrics: bool,
    pub player_glow: bool,
    pub accent_borders: bool,
    pub progress_bg: bool,
    pub bg_style: String,
    pub app_bg_cover: bool,
    pub bg_brightness: u32,
    pub bg_blur: u32,
    pub bg_saturate: u32,
    pub parallax: bool,
    pub aura: bool,
    pub noise: u32,
    pub shockwaves: bool,
    pub mirror_lyrics: bool,
    pub fs_bg_mode: String,
    pub fs_lyrics_anim: String,
    pub fs_cover_pulse: bool,
    pub fs_glow: String,
    pub lyrics_mode: String,
    pub lyrics_layout: String,
    pub ghost_word: bool,
    pub countdown: bool,
    pub censor_fx: bool,
    pub backing_fx: bool,
    pub wave_mix_yandex: bool,
    pub wave_mix_soundcloud: bool,
    pub wave_mix_spotify: bool,
    #[serde(default)]
    pub wave_mix_youtube: bool,
    #[serde(default)]
    pub wave_mix_vk: bool,
    pub hotkeys: HotkeysConfig,
    // Custom Fonts
    pub custom_font_name: String,
    pub custom_font_path: String,
    pub font_weight: u32,
    pub letter_spacing: f32,
    // Modules
    pub fckcensor_enabled: bool,
    pub slopless_enabled: bool,
    pub slopless_behavior: String, // "badge" | "skip" | "dislike"
    pub slopless_threshold: i32,
    pub volume: f32,
    pub minimize_to_tray: bool,
    pub audio_quality: String, // "lossless" | "high" | "normal"
    pub eq_enabled: bool,
    pub eq_bands: Vec<f32>,
    pub eq_preset: String,
    pub playback_speed: f32,
    pub reverb_mix: f32,
    #[serde(default = "default_true")]
    pub auto_update: bool,
    pub addons_config: serde_json::Value,
}

fn default_true() -> bool {
    true
}

fn default_dpi_mode() -> String {
    "builtin".to_string()
}

fn default_windivert_preset() -> String {
    "fake_multisplit".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            yandex_token: String::new(),
            vk_token: String::new(),
            vk_cookies: String::new(),
            ytmusic_standalone: false,
            ytmusic_cookies: String::new(),
            ytmusic_account: String::new(),
            soundcloud_client_id: String::new(),
            soundcloud_oauth_token: String::new(),
            soundcloud_cookies: String::new(),
            soundcloud_proxy: String::new(),
            spotify_access_token: String::new(),
            spotify_refresh_token: String::new(),
            spotify_sp_dc: String::new(),
            spotify_sp_key: String::new(),
            spotify_web_cookies: String::new(),
            spotify_totp_secrets: String::new(),
            spotify_bundle_url: String::new(),
            spotify_client_id: String::new(),
            spotify_client_secret: String::new(),
            spotify_proxy: String::new(),
            volna_cloud_token: String::new(),
            spotify_token_expires_at: 0,
            like_priority_enabled: false,
            like_priority_account: String::new(),
            dpi_bypass_enabled: true,
            dpi_strategy: "tls_rec_sni".to_string(),
            dpi_mode: "builtin".to_string(),
            windivert_preset: "fake_multisplit".to_string(),
            dpi_use_doh: true,
            dpi_port: 18080,
            shader_bg: true,
            bass_quake: true,
            quake_amp: 1.0,
            cover_pulse: true,
            edge_flash: true,
            particles: true,
            glass_blur: 20,
            glass_opacity: 0.45,
            vinyl_mode: true,
            hide_titlebar_buttons: true,
            stage_layout: "crt".to_string(),
            lyrics_style: "grad".to_string(),
            lyrics_blur_focus: true,
            lyrics_offset_ms: 0,
            prefer_lrclib_lyrics: true,
            player_glow: true,
            accent_borders: true,
            progress_bg: false,
            bg_style: "mesh".to_string(),
            app_bg_cover: true,
            bg_brightness: 28,
            bg_blur: 24,
            bg_saturate: 150,
            parallax: true,
            aura: true,
            noise: 12,
            shockwaves: true,
            mirror_lyrics: true,
            fs_bg_mode: "grad".to_string(),
            fs_lyrics_anim: "cinema".to_string(),
            fs_cover_pulse: true,
            fs_glow: "a".to_string(),
            lyrics_mode: "words".to_string(),
            lyrics_layout: "top".to_string(),
            ghost_word: true,
            countdown: true,
            censor_fx: true,
            backing_fx: true,
            wave_mix_yandex: true,
            wave_mix_soundcloud: true,
            wave_mix_spotify: true,
            wave_mix_youtube: false,
            wave_mix_vk: false,
            hotkeys: HotkeysConfig::default(),
            custom_font_name: String::new(),
            custom_font_path: String::new(),
            font_weight: 500,
            letter_spacing: 0.0,
            fckcensor_enabled: true,
            slopless_enabled: true,
            slopless_behavior: "badge".to_string(),
            slopless_threshold: 10,
            volume: 0.8,
            minimize_to_tray: true,
            audio_quality: "lossless".to_string(),
            eq_enabled: false,
            eq_bands: vec![0.0; 10],
            eq_preset: "flat".to_string(),
            playback_speed: 1.0,
            reverb_mix: 0.0,
            auto_update: true,
            addons_config: serde_json::json!({}),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListeningStats {
    pub today_seconds: u64,
    pub total_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FckCensorOverride {
    pub entity_type: String,
    pub entity_id: String,
    pub title: Option<String>,
    pub artist_name: Option<String>,
    pub cover_url: Option<String>,
    pub audio_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResults {
    pub yandex_tracks: Vec<Track>,
    pub soundcloud_tracks: Vec<Track>,
    pub spotify_tracks: Vec<Track>,
    #[serde(default)]
    pub youtube_tracks: Vec<Track>,
    #[serde(default)]
    pub vk_tracks: Vec<Track>,
    #[serde(default)]
    pub yandex_artists: Vec<Artist>,
    #[serde(default)]
    pub soundcloud_artists: Vec<Artist>,
    #[serde(default)]
    pub spotify_artists: Vec<Artist>,
    /// Non-empty when the Spotify part of the search failed (token missing/expired, geo-block, ...).
    #[serde(default)]
    pub spotify_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YandexAccountInfo {
    pub uid: i64,
    pub login: String,
    pub display_name: String,
    pub has_plus: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundCloudAccountInfo {
    pub id: u64,
    pub username: String,
    pub permalink: String,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyAccountInfo {
    pub id: String,
    pub display_name: String,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
    pub product: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiStatus {
    pub running: bool,
    pub address: String,
    pub port: u16,
    pub strategy: String,
    pub use_doh: bool,
    pub active_connections: u64,
    pub total_requests: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinDivertStatus {
    pub installed: bool,
    pub running: bool,
    pub preset: String,
    pub dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiTargetProbe {
    pub name: String,
    pub host: String,
    pub ok: bool,
    pub status_code: Option<u16>,
    pub latency_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiTestReport {
    pub strategy: String,
    pub results: Vec<DpiTargetProbe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiAutoResult {
    pub selected_strategy: String,
    pub selected_label: String,
    pub results: Vec<DpiTargetProbe>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DpiToggleResult {
    pub enabled: bool,
    pub strategy: String,
    pub strategy_label: String,
    pub address: String,
    pub results: Vec<DpiTargetProbe>,
}
