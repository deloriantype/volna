use crate::audio_native::NativeAudio;
use crate::cover;
use crate::db::Database;
use crate::discord_rpc::{DiscordRpc, RpcConfig};
use crate::dpi_proxy::{DpiConfig, DpiProxy, DpiStrategy};
use crate::fckcensor::FckCensorEngine;
use crate::matching;
use crate::models::{AppSettings, LyricsLine, Playlist, Track, TrackSource};
use crate::soundcloud;
use crate::spotify;
use crate::vkmusic;
use crate::yandex;
use crate::youtube;
use gpui::RenderImage;
use smallvec::smallvec;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;

#[derive(Clone)]
pub struct UiSnapshot {
    pub revision: u64,
    pub loading_wave: bool,
    pub loading_track: bool,
    pub status_msg: String,
    pub ym_name: Option<String>,
    pub sp_name: Option<String>,
    pub sc_name: Option<String>,
    pub has_ym: bool,
    pub has_sp: bool,
    pub has_sc: bool,
    pub has_yt: bool,
    pub has_vk: bool,
    pub mix_ym: bool,
    pub mix_sp: bool,
    pub mix_sc: bool,
    pub mix_yt: bool,
    pub mix_vk: bool,
    pub dpi_enabled: bool,
    pub dpi_running: bool,
    pub audio_quality: String,
    pub volume: f32,
    pub repeat_mode: String,
    pub shuffle: bool,
    pub eq_enabled: bool,
    pub eq_bands: [f32; 10],
    pub eq_preset: String,
    pub playback_speed: f32,
    pub reverb_mix: f32,
    pub wave_tracks: Vec<Track>,
    pub recent_tracks: Vec<Track>,
    pub chart_tracks: Vec<Track>,
    pub search_tracks: Vec<Track>,
    pub search_loading: bool,
    pub search_query: String,
    pub collection_tracks: Vec<Track>,
    pub collection_loading: bool,
    pub selected_playlist: Option<Playlist>,
    pub playlists: Vec<Playlist>,
    pub current_queue: Vec<Track>,
    pub current_idx: Option<usize>,
    pub current_track: Option<Track>,
    pub lyrics: Vec<LyricsLine>,
    pub is_playing: bool,
    pub pos_secs: f64,
    pub dur_secs: f64,
    pub liked_keys: HashSet<String>,
    pub accent_a: [u8; 3],
    pub accent_b: [u8; 3],
    pub covers: HashMap<String, Arc<RenderImage>>,
}

impl Default for UiSnapshot {
    fn default() -> Self {
        Self {
            revision: 0,
            loading_wave: false,
            loading_track: false,
            status_msg: String::new(),
            ym_name: None,
            sp_name: None,
            sc_name: None,
            has_ym: false,
            has_sp: false,
            has_sc: false,
            has_yt: false,
            has_vk: false,
            mix_ym: true,
            mix_sp: true,
            mix_sc: true,
            mix_yt: false,
            mix_vk: false,
            dpi_enabled: false,
            dpi_running: false,
            audio_quality: "high".to_string(),
            volume: 0.8,
            repeat_mode: "none".to_string(),
            shuffle: false,
            eq_enabled: false,
            eq_bands: [0.0; 10],
            eq_preset: "flat".to_string(),
            playback_speed: 1.0,
            reverb_mix: 0.0,
            wave_tracks: Vec::new(),
            recent_tracks: Vec::new(),
            chart_tracks: Vec::new(),
            search_tracks: Vec::new(),
            search_loading: false,
            search_query: String::new(),
            collection_tracks: Vec::new(),
            collection_loading: false,
            selected_playlist: None,
            playlists: Vec::new(),
            current_queue: Vec::new(),
            current_idx: None,
            current_track: None,
            lyrics: Vec::new(),
            is_playing: false,
            pos_secs: 0.0,
            dur_secs: 0.0,
            liked_keys: HashSet::new(),
            accent_a: [108, 134, 255],
            accent_b: [130, 154, 255],
            covers: HashMap::new(),
        }
    }
}

pub struct Backend {
    pub rt: Runtime,
    pub db: Arc<Database>,
    pub settings: Mutex<AppSettings>,
    pub ym_client: reqwest::Client,
    pub sc_client: Mutex<reqwest::Client>,
    pub sp_client: Mutex<reqwest::Client>,
    pub dpi_proxy: Mutex<Option<Arc<DpiProxy>>>,
    pub fckcensor: Arc<FckCensorEngine>,
    pub audio: Arc<NativeAudio>,
    pub discord_rpc: Arc<DiscordRpc>,
    pub uid: Mutex<Option<i64>>,
    pub sc_uid: Mutex<Option<u64>>,
    pub play_seq: AtomicU64,
    pub snap: Mutex<UiSnapshot>,
    pub fetching_covers: Mutex<HashSet<String>>,
    pub wordmark: Option<Arc<RenderImage>>,
}

pub fn track_key(t: &Track) -> String {
    let s = match t.source {
        TrackSource::Yandex => "ym",
        TrackSource::Spotify => "sp",
        TrackSource::Soundcloud => "sc",
        TrackSource::Youtube => "yt",
        TrackSource::Vk => "vk",
    };
    format!("{s}:{}", t.id)
}

pub fn format_dur(ms: u64) -> String {
    let sec = ms / 1000;
    format!("{}:{:02}", sec / 60, sec % 60)
}

pub fn format_sec(sec: f64) -> String {
    let s = sec.max(0.0).floor() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn rgba_to_render_image(mut rgba: image::RgbaImage) -> Arc<RenderImage> {
    for px in rgba.pixels_mut() {
        px.0.swap(0, 2); // RGBA -> BGRA
    }
    Arc::new(RenderImage::new(smallvec![image::Frame::new(rgba)]))
}

fn load_wordmark() -> Option<Arc<RenderImage>> {
    let bytes = include_bytes!("../../public/brand/wordmark-transparent.png");
    let dyn_img = image::load_from_memory(bytes).ok()?;
    let rgba = dyn_img.thumbnail(360, 100).to_rgba8();
    Some(rgba_to_render_image(rgba))
}

impl Backend {
    pub fn new() -> Arc<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        let db = Arc::new(Database::open().expect("open volna.db"));
        let settings = db.load_settings();

        let ym_client = reqwest::Client::builder()
            .user_agent("Yandex-Music-API")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap();

        let sc_base = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .unwrap();

        let audio = Arc::new(NativeAudio::new(settings.volume));
        let mut bands = [0.0f32; 10];
        for (i, b) in settings.eq_bands.iter().take(10).enumerate() {
            bands[i] = *b;
        }
        audio.set_eq(
            settings.eq_enabled,
            &bands,
            settings.playback_speed,
            settings.reverb_mix,
        );

        let initial_snap = UiSnapshot {
            revision: 1,
            has_ym: !settings.yandex_token.trim().is_empty(),
            has_sp: !settings.spotify_access_token.trim().is_empty()
                || !settings.spotify_sp_dc.trim().is_empty()
                || !settings.spotify_refresh_token.trim().is_empty(),
            has_sc: !settings.soundcloud_oauth_token.trim().is_empty(),
            has_yt: !settings.ytmusic_account.trim().is_empty() || settings.ytmusic_standalone,
            has_vk: !settings.vk_token.trim().is_empty(),
            mix_ym: settings.wave_mix_yandex,
            mix_sp: settings.wave_mix_spotify,
            mix_sc: settings.wave_mix_soundcloud,
            mix_yt: settings.wave_mix_youtube,
            mix_vk: settings.wave_mix_vk,
            dpi_enabled: settings.dpi_bypass_enabled,
            audio_quality: settings.audio_quality.clone(),
            volume: settings.volume,
            repeat_mode: "none".to_string(),
            eq_enabled: settings.eq_enabled,
            eq_bands: bands,
            eq_preset: settings.eq_preset.clone(),
            playback_speed: settings.playback_speed,
            reverb_mix: settings.reverb_mix,
            accent_a: [108, 134, 255],
            accent_b: [130, 154, 255],
            ..Default::default()
        };

        let discord_rpc = Arc::new(DiscordRpc::new(RpcConfig::from_addons(&settings.addons_config)));
        let fckcensor = Arc::new(FckCensorEngine::new(&db));

        Arc::new(Self {
            rt,
            db,
            settings: Mutex::new(settings),
            ym_client,
            sc_client: Mutex::new(sc_base.clone()),
            sp_client: Mutex::new(sc_base),
            dpi_proxy: Mutex::new(None),
            fckcensor,
            audio,
            discord_rpc,
            uid: Mutex::new(None),
            sc_uid: Mutex::new(None),
            play_seq: AtomicU64::new(0),
            snap: Mutex::new(initial_snap),
            fetching_covers: Mutex::new(HashSet::new()),
            wordmark: load_wordmark(),
        })
    }

    pub fn update_snap<F: FnOnce(&mut UiSnapshot)>(&self, f: F) {
        let mut g = self.snap.lock().unwrap();
        f(&mut g);
        g.revision = g.revision.wrapping_add(1);
    }

    pub fn start_init(self: &Arc<Self>) {
        let b = self.clone();
        self.rt.spawn(async move {
            let s = b.settings.lock().unwrap().clone();

            if s.dpi_bypass_enabled {
                b.start_dpi_inner(&s);
            }

            let rec = b.db.get_recent_tracks(24);
            if !rec.is_empty() {
                b.prefetch_covers(&rec);
                b.update_snap(|sn| sn.recent_tracks = rec);
            }

            if !s.yandex_token.trim().is_empty() {
                if let Ok(acc) = yandex::verify_token(&b.ym_client, &s.yandex_token).await {
                    *b.uid.lock().unwrap() = Some(acc.uid);
                    b.update_snap(|sn| {
                        sn.ym_name = Some(acc.display_name);
                        sn.has_ym = true;
                    });
                    if let Ok(liked) = yandex::get_liked_tracks(&b.ym_client, &s.yandex_token, acc.uid).await {
                        b.update_snap(|sn| {
                            for t in &liked {
                                sn.liked_keys.insert(track_key(t));
                            }
                        });
                    }
                    if let Ok(pls) = yandex::get_playlists(&b.ym_client, &s.yandex_token, acc.uid).await {
                        b.update_snap(|sn| sn.playlists.extend(pls));
                    }
                }
            }

            if !s.spotify_access_token.trim().is_empty() {
                let sp_c = b.sp_client.lock().unwrap().clone();
                if let Ok(acc) = spotify::verify_token(&sp_c, &s.spotify_access_token).await {
                    b.update_snap(|sn| {
                        sn.sp_name = Some(acc.display_name);
                        sn.has_sp = true;
                    });
                    if let Ok(pls) = spotify::get_user_playlists(&sp_c, &s.spotify_access_token).await {
                        b.update_snap(|sn| sn.playlists.extend(pls));
                    }
                }
            }

            if !s.soundcloud_oauth_token.trim().is_empty() {
                let sc_c = b.sc_client.lock().unwrap().clone();
                let cid = if s.soundcloud_client_id.trim().is_empty() {
                    soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                if let Ok(acc) = soundcloud::verify_token(&sc_c, &cid, &s.soundcloud_oauth_token).await {
                    *b.sc_uid.lock().unwrap() = Some(acc.id);
                    b.update_snap(|sn| {
                        sn.sc_name = Some(acc.username);
                        sn.has_sc = true;
                    });
                }
            }

            b.load_wave_inner("default").await;
            if !s.yandex_token.trim().is_empty() {
                if let Ok(landing) = yandex::get_landing(&b.ym_client, &s.yandex_token).await {
                    b.prefetch_covers(&landing.chart_tracks);
                    b.update_snap(|sn| sn.chart_tracks = landing.chart_tracks);
                }
            }
        });
    }

    fn start_dpi_inner(self: &Arc<Self>, s: &AppSettings) {
        let strat = DpiStrategy::from_str_lossy(&s.dpi_strategy);
        if let Ok(proxy) = DpiProxy::start(
            s.dpi_port,
            DpiConfig {
                enabled: true,
                strategy: strat,
                use_doh: true,
            },
        ) {
            let p_url = proxy.proxy_url();
            *self.dpi_proxy.lock().unwrap() = Some(proxy);
            if let Ok(cli) = reqwest::Client::builder()
                .proxy(reqwest::Proxy::all(&p_url).unwrap())
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
                .timeout(std::time::Duration::from_secs(20))
                .build()
            {
                *self.sc_client.lock().unwrap() = cli.clone();
                *self.sp_client.lock().unwrap() = cli;
            }
            self.update_snap(|sn| {
                sn.dpi_running = true;
                sn.dpi_enabled = true;
            });
        }
    }

    pub fn toggle_dpi(self: &Arc<Self>) {
        let mut s = self.settings.lock().unwrap();
        s.dpi_bypass_enabled = !s.dpi_bypass_enabled;
        let enabled = s.dpi_bypass_enabled;
        let copy = s.clone();
        let _ = self.db.save_settings(&s);
        drop(s);

        if enabled {
            self.start_dpi_inner(&copy);
        } else {
            *self.dpi_proxy.lock().unwrap() = None;
            let base = reqwest::Client::builder()
                .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
                .timeout(std::time::Duration::from_secs(20))
                .build()
                .unwrap();
            *self.sc_client.lock().unwrap() = base.clone();
            *self.sp_client.lock().unwrap() = base;
            self.update_snap(|sn| {
                sn.dpi_enabled = false;
                sn.dpi_running = false;
            });
        }
    }

    pub fn toggle_wave_source(self: &Arc<Self>, src: &str, current_mood: &str) {
        {
            let mut s = self.settings.lock().unwrap();
            match src {
                "ym" => s.wave_mix_yandex = !s.wave_mix_yandex,
                "sp" => s.wave_mix_spotify = !s.wave_mix_spotify,
                "sc" => s.wave_mix_soundcloud = !s.wave_mix_soundcloud,
                "yt" => s.wave_mix_youtube = !s.wave_mix_youtube,
                "vk" => s.wave_mix_vk = !s.wave_mix_vk,
                _ => {}
            }
            let _ = self.db.save_settings(&s);
            let (my, msp, msc, myt, mvk) = (
                s.wave_mix_yandex,
                s.wave_mix_spotify,
                s.wave_mix_soundcloud,
                s.wave_mix_youtube,
                s.wave_mix_vk,
            );
            drop(s);
            self.update_snap(|sn| {
                sn.mix_ym = my;
                sn.mix_sp = msp;
                sn.mix_sc = msc;
                sn.mix_yt = myt;
                sn.mix_vk = mvk;
            });
        }
        self.load_wave(current_mood);
    }

    pub fn load_wave(self: &Arc<Self>, mood: &str) {
        let b = self.clone();
        let m = mood.to_string();
        self.rt.spawn(async move {
            b.load_wave_inner(&m).await;
        });
    }

    async fn load_wave_inner(self: &Arc<Self>, mood: &str) {
        self.update_snap(|sn| sn.loading_wave = true);
        let s = self.settings.lock().unwrap().clone();
        let mut combined: Vec<Track> = Vec::new();

        if s.wave_mix_yandex && !s.yandex_token.trim().is_empty() {
            let mood_opt = if mood == "default" { None } else { Some(mood) };
            if let Ok((list, _)) = yandex::get_wave_tracks(&self.ym_client, &s.yandex_token, mood_opt, None).await {
                combined.extend(list.into_iter().take(15));
            }
        }
        if s.wave_mix_soundcloud && !s.soundcloud_oauth_token.trim().is_empty() {
            let sc_c = self.sc_client.lock().unwrap().clone();
            let cid = if s.soundcloud_client_id.trim().is_empty() {
                soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
            } else {
                s.soundcloud_client_id.clone()
            };
            let q = match mood {
                "energetic" => "phonk workout",
                "calm" => "chill lofi ambient",
                "happy" => "pop dance upbeat",
                "sad" => "sad indie",
                _ => "trending electronic",
            };
            if let Ok(list) = soundcloud::search_tracks(&sc_c, &cid, &s.soundcloud_oauth_token, q).await {
                combined.extend(list.into_iter().take(8));
            }
        }
        if s.wave_mix_vk && !s.vk_token.trim().is_empty() {
            if let Ok(list) = vkmusic::get_liked_tracks(&self.ym_client, &s.vk_token, 20).await {
                combined.extend(list.into_iter().take(8));
            }
        }
        if combined.is_empty() {
            let sc_c = self.sc_client.lock().unwrap().clone();
            if let Ok(list) = youtube::search_tracks(&sc_c, "top music hits 2025").await {
                combined.extend(list);
            }
        }

        if s.fckcensor_enabled {
            for t in &mut combined {
                if t.source == TrackSource::Yandex {
                    self.fckcensor.apply_to_track(t);
                }
            }
        }

        self.prefetch_covers(&combined);
        self.update_snap(|sn| {
            sn.wave_tracks = combined.clone();
            if sn.current_queue.is_empty() {
                sn.current_queue = combined;
            }
            sn.loading_wave = false;
        });
    }

    pub fn play_from_list(self: &Arc<Self>, list: Vec<Track>, idx: usize) {
        let Some(track) = list.get(idx).cloned() else { return; };
        let b = self.clone();
        self.update_snap(|sn| {
            sn.current_queue = list;
            sn.current_idx = Some(idx);
        });
        self.rt.spawn(async move {
            b.play_specific_track(track, Some(idx)).await;
        });
    }

    async fn play_specific_track(self: &Arc<Self>, track: Track, idx_opt: Option<usize>) {
        let seq = self.play_seq.fetch_add(1, Ordering::SeqCst) + 1;
        self.update_snap(|sn| {
            sn.current_track = Some(track.clone());
            sn.lyrics.clear();
            if let Some(i) = idx_opt {
                sn.current_idx = Some(i);
            }
            sn.loading_track = true;
            sn.status_msg = format!("Загрузка: {}...", track.title);
        });

        self.db.record_recent_track(&track);

        if let Some(cov_url) = track.cover_url.clone() {
            let b = self.clone();
            tokio::spawn(async move {
                b.ensure_cover(&cov_url).await;
                let colors = cover::extract_dominant_colors(&b.ym_client, &cov_url).await;
                b.update_snap(|sn| {
                    sn.accent_a = colors.a;
                    sn.accent_b = colors.b;
                });
            });
        }

        // Load lyrics in background
        {
            let b = self.clone();
            let t_lyr = track.clone();
            tokio::spawn(async move {
                let tok = b.settings.lock().unwrap().yandex_token.clone();
                let artist_first = t_lyr.artists.first().map(|a| a.name.clone()).unwrap_or_default();
                if t_lyr.source == TrackSource::Yandex && !tok.is_empty() {
                    if let Some(data) = yandex::get_lyrics_with_duration(
                        &b.ym_client,
                        &b.ym_client,
                        &t_lyr.id,
                        &tok,
                        &t_lyr.title,
                        &artist_first,
                        Some(t_lyr.duration_ms),
                    )
                    .await
                    {
                        b.update_snap(|sn| {
                            if sn.current_track.as_ref().map(|c| &c.id) == Some(&t_lyr.id) {
                                sn.lyrics = data.lines;
                            }
                        });
                    }
                }
            });
        }

        let s = self.settings.lock().unwrap().clone();
        let sc_c = self.sc_client.lock().unwrap().clone();

        let res: Result<(Vec<u8>, Option<String>), String> = match track.source {
            TrackSource::Yandex => {
                match yandex::get_stream_url_ex(&self.ym_client, &s.yandex_token, &track.id, &s.audio_quality).await {
                    Ok((url, _, codec, _)) => match self.ym_client.get(&url).send().await {
                        Ok(r) if r.status().is_success() => r
                            .bytes()
                            .await
                            .map(|b| (b.to_vec(), Some(codec)))
                            .map_err(|e| e.to_string()),
                        Ok(r) => Err(format!("HTTP {}", r.status())),
                        Err(e) => Err(e.to_string()),
                    },
                    Err(e) => Err(e.to_string()),
                }
            }
            TrackSource::Soundcloud => {
                let cid = if s.soundcloud_client_id.trim().is_empty() {
                    soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                soundcloud::fetch_track_audio_bytes_with_fallback(
                    &sc_c,
                    None,
                    &cid,
                    &s.soundcloud_oauth_token,
                    &track.id,
                    track.stream_url.as_deref(),
                )
                .await
                .map(|(b, c)| (b, Some(c)))
                .map_err(|e| e.to_string())
            }
            TrackSource::Youtube => {
                let vid = track.id.strip_prefix("yt:").unwrap_or(&track.id);
                youtube::fetch_audio_bytes(&sc_c, vid)
                    .await
                    .map(|(b, c)| (b, Some(c)))
                    .map_err(|e| e.to_string())
            }
            TrackSource::Vk => {
                if let Some(url) = track.stream_url.as_deref().filter(|u| !u.is_empty()) {
                    match sc_c.get(url).send().await {
                        Ok(r) if r.status().is_success() => r
                            .bytes()
                            .await
                            .map(|b| (b.to_vec(), Some("mp3".to_string())))
                            .map_err(|e| e.to_string()),
                        _ => Err("Ошибка загрузки VK аудио".into()),
                    }
                } else {
                    Err("Нет ссылки VK аудио".into())
                }
            }
            TrackSource::Spotify => {
                let artist_q = track.artists.first().map(|a| a.name.clone()).unwrap_or_default();
                let artist_all = track.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().join(", ");
                let q = format!("{artist_q} {}", track.title).trim().to_string();
                let mut out: Option<(Vec<u8>, Option<String>)> = None;
                if !s.yandex_token.trim().is_empty() {
                    if let Ok(found) = yandex::search(&self.ym_client, &s.yandex_token, &q).await {
                        if let Some(best) = matching::pick_best_match(&found, &track.title, &artist_all, track.duration_ms).and_then(|i| found.get(i)) {
                            if let Ok((url, _, codec, false)) = yandex::get_stream_url_ex(&self.ym_client, &s.yandex_token, &best.id, &s.audio_quality).await {
                                if let Ok(r) = self.ym_client.get(&url).send().await {
                                    if r.status().is_success() {
                                        if let Ok(bytes) = r.bytes().await {
                                            out = Some((bytes.to_vec(), Some(codec)));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if out.is_none() {
                    if let Ok(found) = youtube::search_tracks(&sc_c, &q).await {
                        for idx in matching::rank_matches(&found, &track.title, &artist_all, track.duration_ms).into_iter().take(2) {
                            if let Some(best) = found.get(idx) {
                                if let Ok((bytes, c)) = youtube::fetch_audio_bytes(&sc_c, &best.id).await {
                                    out = Some((bytes, Some(c)));
                                    break;
                                }
                            }
                        }
                    }
                }
                out.ok_or_else(|| "Не найден поток для Spotify".to_string())
            }
        };

        if self.play_seq.load(Ordering::SeqCst) != seq {
            return;
        }

        match res {
            Ok((bytes, hint)) => {
                if let Err(e) = self.audio.play_bytes(bytes, track.duration_ms, hint) {
                    self.update_snap(|sn| {
                        sn.loading_track = false;
                        sn.is_playing = false;
                        sn.status_msg = format!("Ошибка декодера: {e}");
                    });
                } else {
                    let (_, _, dur, _, _) = self.audio.snapshot();
                    self.update_snap(|sn| {
                        sn.loading_track = false;
                        sn.is_playing = true;
                        sn.dur_secs = dur;
                        sn.pos_secs = 0.0;
                        sn.status_msg.clear();
                    });
                    self.discord_rpc.set_track(&track, 0.0, true);
                }
            }
            Err(e) => {
                self.update_snap(|sn| {
                    sn.loading_track = false;
                    sn.is_playing = false;
                    sn.status_msg = e;
                });
            }
        }
    }

    pub fn search(self: &Arc<Self>, query: String) {
        let q = query.trim().to_string();
        if q.is_empty() {
            return;
        }
        let b = self.clone();
        self.update_snap(|sn| {
            sn.search_loading = true;
            sn.search_query = q.clone();
        });
        self.rt.spawn(async move {
            let s = b.settings.lock().unwrap().clone();
            let sc_c = b.sc_client.lock().unwrap().clone();
            let sp_c = b.sp_client.lock().unwrap().clone();
            let mut results: Vec<Track> = Vec::new();

            if !s.yandex_token.trim().is_empty() {
                if let Ok(list) = yandex::search(&b.ym_client, &s.yandex_token, &q).await {
                    results.extend(list.into_iter().take(15));
                }
            }
            if !s.spotify_access_token.trim().is_empty() {
                if let Ok(list) = spotify::search_tracks(&sp_c, &s.spotify_access_token, &q, 10).await {
                    results.extend(list);
                }
            }
            if !s.soundcloud_oauth_token.trim().is_empty() {
                let cid = if s.soundcloud_client_id.trim().is_empty() {
                    soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                } else {
                    s.soundcloud_client_id.clone()
                };
                if let Ok(list) = soundcloud::search_tracks(&sc_c, &cid, &s.soundcloud_oauth_token, &q).await {
                    results.extend(list);
                }
            }
            if let Ok(list) = youtube::search_tracks(&sc_c, &q).await {
                results.extend(list.into_iter().take(10));
            }

            b.prefetch_covers(&results);
            b.update_snap(|sn| {
                sn.search_tracks = results;
                sn.search_loading = false;
            });
        });
    }

    pub fn load_collection(self: &Arc<Self>, source: &'static str) {
        let b = self.clone();
        self.update_snap(|sn| {
            sn.collection_loading = true;
            sn.selected_playlist = None;
        });
        self.rt.spawn(async move {
            let s = b.settings.lock().unwrap().clone();
            let sc_c = b.sc_client.lock().unwrap().clone();
            let sp_c = b.sp_client.lock().unwrap().clone();
            let ym_uid = *b.uid.lock().unwrap();
            let sc_uid = *b.sc_uid.lock().unwrap();
            let mut list: Vec<Track> = Vec::new();

            match source {
                "yandex" => {
                    if let Some(uid) = ym_uid {
                        if let Ok(tr) = yandex::get_liked_tracks(&b.ym_client, &s.yandex_token, uid).await {
                            list = tr;
                        }
                    }
                }
                "spotify" => {
                    if !s.spotify_access_token.trim().is_empty() {
                        if let Ok(tr) = spotify::get_liked_tracks(&sp_c, &s.spotify_access_token).await {
                            list = tr;
                        }
                    }
                }
                "soundcloud" => {
                    if let Some(uid) = sc_uid {
                        let cid = if s.soundcloud_client_id.trim().is_empty() {
                            soundcloud::discover_client_id(&sc_c).await.unwrap_or_default()
                        } else {
                            s.soundcloud_client_id.clone()
                        };
                        if let Ok(tr) = soundcloud::get_liked_tracks(&sc_c, &cid, &s.soundcloud_oauth_token, uid).await {
                            list = tr;
                        }
                    }
                }
                "vk" => {
                    if !s.vk_token.trim().is_empty() {
                        if let Ok(tr) = vkmusic::get_liked_tracks(&b.ym_client, &s.vk_token, 200).await {
                            list = tr;
                        }
                    }
                }
                _ => {}
            }
            b.prefetch_covers(&list);
            b.update_snap(|sn| {
                sn.collection_tracks = list;
                sn.collection_loading = false;
            });
        });
    }

    pub fn open_playlist(self: &Arc<Self>, pl: Playlist) {
        let b = self.clone();
        self.update_snap(|sn| {
            sn.selected_playlist = Some(pl.clone());
            sn.collection_loading = true;
            sn.collection_tracks.clear();
        });
        self.rt.spawn(async move {
            let s = b.settings.lock().unwrap().clone();
            let sp_c = b.sp_client.lock().unwrap().clone();
            let mut list: Vec<Track> = Vec::new();
            match pl.source {
                TrackSource::Yandex => {
                    let uid = pl.uid.or_else(|| *b.uid.lock().unwrap()).unwrap_or(0);
                    let kind = pl.kind.unwrap_or(0);
                    if uid != 0 && kind != 0 {
                        if let Ok(tr) = yandex::get_playlist_tracks(&b.ym_client, &s.yandex_token, uid, kind).await {
                            list = tr;
                        }
                    }
                }
                TrackSource::Spotify => {
                    if !s.spotify_access_token.trim().is_empty() {
                        if let Ok(tr) = spotify::get_playlist_tracks(&sp_c, &s.spotify_access_token, &pl.id).await {
                            list = tr;
                        }
                    }
                }
                TrackSource::Vk => {
                    if !s.vk_token.trim().is_empty() {
                        if let Ok(tr) = vkmusic::get_playlist_tracks(&b.ym_client, &s.vk_token, &pl.id).await {
                            list = tr;
                        }
                    }
                }
                _ => {}
            }
            b.prefetch_covers(&list);
            b.update_snap(|sn| {
                sn.collection_tracks = list;
                sn.collection_loading = false;
            });
        });
    }

    pub fn toggle_like(self: &Arc<Self>, track: Track) {
        let key = track_key(&track);
        let currently_liked = self.snap.lock().unwrap().liked_keys.contains(&key);
        self.update_snap(|sn| {
            if currently_liked {
                sn.liked_keys.remove(&key);
            } else {
                sn.liked_keys.insert(key.clone());
            }
        });
        let b = self.clone();
        self.rt.spawn(async move {
            let s = b.settings.lock().unwrap().clone();
            if track.source == TrackSource::Yandex {
                let ym_uid = *b.uid.lock().unwrap();
                if let Some(uid) = ym_uid {
                    if currently_liked {
                        let alb = track.album.as_ref().map(|a| a.id.as_str());
                        let _ = yandex::unlike_track(&b.ym_client, &s.yandex_token, uid, &track.id, alb).await;
                    } else {
                        let _ = yandex::like_track(&b.ym_client, &s.yandex_token, uid, &track.id).await;
                    }
                }
            }
        });
    }

    pub fn dislike_current(self: &Arc<Self>) {
        let cur = self.snap.lock().unwrap().current_track.clone();
        if let Some(t) = cur {
            if t.source == TrackSource::Yandex {
                let b = self.clone();
                self.rt.spawn(async move {
                    let tok = b.settings.lock().unwrap().yandex_token.clone();
                    let ym_uid = *b.uid.lock().unwrap();
                    if let Some(uid) = ym_uid {
                        let _ = yandex::dislike_track(&b.ym_client, &tok, uid, &t.id).await;
                    }
                });
            }
        }
        self.next();
    }

    pub fn cycle_repeat(self: &Arc<Self>) {
        self.update_snap(|sn| {
            sn.repeat_mode = match sn.repeat_mode.as_str() {
                "none" => "all".to_string(),
                "all" => "one".to_string(),
                _ => "none".to_string(),
            };
        });
    }

    pub fn set_eq(self: &Arc<Self>, enabled: bool, bands: [f32; 10], preset: &str, speed: f32, reverb: f32) {
        self.audio.set_eq(enabled, &bands, speed, reverb);
        {
            let mut s = self.settings.lock().unwrap();
            s.eq_enabled = enabled;
            s.eq_bands = bands.to_vec();
            s.eq_preset = preset.to_string();
            s.playback_speed = speed;
            s.reverb_mix = reverb;
            let _ = self.db.save_settings(&s);
        }
        let p = preset.to_string();
        self.update_snap(|sn| {
            sn.eq_enabled = enabled;
            sn.eq_bands = bands;
            sn.eq_preset = p;
            sn.playback_speed = speed;
            sn.reverb_mix = reverb;
        });
    }

    pub fn set_audio_quality(self: &Arc<Self>, q: &str) {
        {
            let mut s = self.settings.lock().unwrap();
            s.audio_quality = q.to_string();
            let _ = self.db.save_settings(&s);
        }
        let q_s = q.to_string();
        self.update_snap(|sn| sn.audio_quality = q_s);
    }

    pub fn toggle_play(self: &Arc<Self>) {
        let playing = self.audio.toggle_play();
        self.discord_rpc.set_paused(!playing);
        self.update_snap(|sn| sn.is_playing = playing);
    }

    pub fn next(self: &Arc<Self>) {
        let (queue, cur_idx, shuffle, repeat) = {
            let sn = self.snap.lock().unwrap();
            (
                sn.current_queue.clone(),
                sn.current_idx,
                sn.shuffle,
                sn.repeat_mode.clone(),
            )
        };
        if queue.is_empty() {
            return;
        }
        if repeat == "one" {
            if let Some(i) = cur_idx {
                self.play_from_list(queue, i);
                return;
            }
        }
        let next_i = if shuffle && queue.len() > 1 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos() as usize)
                .unwrap_or(1);
            (cur_idx.unwrap_or(0) + 1 + (seed % (queue.len() - 1))) % queue.len()
        } else {
            cur_idx.map(|i| (i + 1) % queue.len()).unwrap_or(0)
        };
        self.play_from_list(queue, next_i);
    }

    pub fn prev(self: &Arc<Self>) {
        let (queue, cur_idx) = {
            let sn = self.snap.lock().unwrap();
            (sn.current_queue.clone(), sn.current_idx)
        };
        if queue.is_empty() {
            return;
        }
        let prev_i = match cur_idx {
            Some(0) | None => queue.len() - 1,
            Some(i) => i - 1,
        };
        self.play_from_list(queue, prev_i);
    }

    pub fn seek_fraction(self: &Arc<Self>, frac: f64) {
        self.audio.seek_fraction(frac as f32);
        let (_, pos, dur, _, _) = self.audio.snapshot();
        self.discord_rpc.seek(pos);
        self.update_snap(|sn| {
            sn.pos_secs = pos;
            if dur > 0.0 {
                sn.dur_secs = dur;
            }
        });
    }

    pub fn set_volume(self: &Arc<Self>, vol: f32) {
        let v = vol.clamp(0.0, 1.0);
        self.audio.set_volume(v);
        {
            let mut s = self.settings.lock().unwrap();
            s.volume = v;
            let _ = self.db.save_settings(&s);
        }
        self.update_snap(|sn| sn.volume = v);
    }

    pub fn prefetch_covers(self: &Arc<Self>, list: &[Track]) {
        let urls: Vec<String> = list
            .iter()
            .take(32)
            .filter_map(|t| t.cover_url.clone())
            .collect();
        for u in urls {
            let b = self.clone();
            self.rt.spawn(async move {
                b.ensure_cover(&u).await;
            });
        }
    }

    pub async fn ensure_cover(self: &Arc<Self>, url: &str) {
        let clean = url.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if self.snap.lock().unwrap().covers.contains_key(&clean) {
            return;
        }
        {
            let mut f = self.fetching_covers.lock().unwrap();
            if !f.insert(clean.clone()) {
                return;
            }
        }
        let client = if clean.contains("sndcdn.com") {
            self.sc_client.lock().unwrap().clone()
        } else if clean.contains("scdn.co") || clean.contains("dzcdn.net") {
            self.sp_client.lock().unwrap().clone()
        } else {
            self.ym_client.clone()
        };
        if let Ok(resp) = client.get(&clean).send().await {
            if resp.status().is_success() {
                if let Ok(bytes) = resp.bytes().await {
                    if let Ok(dyn_img) = image::load_from_memory(&bytes) {
                        let rgba = dyn_img.thumbnail(240, 240).to_rgba8();
                        let render_img = rgba_to_render_image(rgba);
                        self.update_snap(|sn| {
                            if sn.covers.len() > 280 {
                                sn.covers.clear();
                            }
                            sn.covers.insert(clean.clone(), render_img);
                        });
                    }
                }
            }
        }
        self.fetching_covers.lock().unwrap().remove(&clean);
    }

    pub fn poll_audio_tick(self: &Arc<Self>) -> bool {
        let (playing, pos, dur, _, finished) = self.audio.snapshot();
        let has_track = self.snap.lock().unwrap().current_track.is_some();

        if has_track && finished && dur > 0.5 {
            self.next();
            return true;
        }

        let mut changed = false;
        {
            let mut sn = self.snap.lock().unwrap();
            if (sn.pos_secs - pos).abs() > 0.15 || (sn.dur_secs - dur).abs() > 0.2 || sn.is_playing != playing {
                sn.pos_secs = pos;
                if dur > 0.0 {
                    sn.dur_secs = dur;
                }
                sn.is_playing = playing;
                changed = true;
            }
        }
        changed
    }
}
