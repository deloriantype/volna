import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { achievements } from './achievements.svelte';
import { notifications } from './notifications.svelte';
import {
  DEFAULT_ADDONS_CONFIG,
  mergeAddonsConfig,
  type AddonId,
  type AddonsConfig,
} from './addons';

export type AirThemeId = 'adaptive' | 'obsidian' | 'pearl' | 'cobalt' | 'sakura' | 'emerald' | 'classic';

export const AIR_THEMES: { id: AirThemeId; name: string; desc: string; swatch: string; mode: 'dark' | 'light' }[] = [
  { id: 'adaptive', name: 'Адаптивная', desc: 'Прозрачный фон с размытой обложкой и цветами трека', swatch: 'linear-gradient(135deg, #6c86ff, #ec4899)', mode: 'dark' },
  { id: 'classic', name: 'Классический дизайн Volna', desc: 'Оригинальный тёмный стиль со стеклом', swatch: '#0c0e17', mode: 'dark' },
  { id: 'obsidian', name: 'Obsidian Air', desc: 'Глубокий тёмный неон и кобальт', swatch: '#030304', mode: 'dark' },
  { id: 'pearl', name: 'Pearl Air', desc: 'Светлая студийная бумага', swatch: '#f6f5f4', mode: 'light' },
  { id: 'cobalt', name: 'Midnight Cobalt', desc: 'Ночной сапфир и синий градиент', swatch: '#070b1a', mode: 'dark' },
  { id: 'sakura', name: 'Sakura Mist', desc: 'Тёмный графит с розовым акцентом', swatch: '#120b14', mode: 'dark' },
  { id: 'emerald', name: 'Cyber Emerald', desc: 'Тёмный карбон и изумрудный свет', swatch: '#07120e', mode: 'dark' },
];

export interface Artist {
  id: string;
  name: string;
  cover_url?: string;
  source?: 'yandex' | 'soundcloud' | 'spotify' | 'youtube' | 'vk';
}

export interface Album {
  id: string;
  title: string;
  artist_name?: string;
  year?: number;
  release_date?: string;
  genre?: string;
  cover_url?: string;
  label?: string;
}

export interface LandingData {
  personal_playlists: Playlist[];
  chart_tracks: Track[];
  new_releases: Album[];
}

export interface AlbumDetail {
  album: Album;
  tracks: Track[];
}

export interface ArtistReleaseCard {
  id: string;
  source: 'yandex' | 'soundcloud' | 'spotify';
  title: string;
  artist_name: string;
  cover_url?: string;
  release_type: string;
  release_date?: string;
  upcoming: boolean;
  track?: Track | null;
}

export interface ArtistDetail {
  id: string;
  source: 'yandex' | 'soundcloud' | 'spotify';
  name: string;
  cover_url?: string;
  description?: string;
  genres: string[];
  followers?: number;
  monthly_listeners?: number | null;
  likes_count?: number;
  albums_count?: number;
  tracks_count?: number;
  top_tracks: Track[];
  albums: Album[];
  featured_releases?: ArtistReleaseCard[];
  similar_artists?: Artist[];
  photos?: string[];
}

export interface CustomPlaylist {
  id: string;
  title: string;
  tracks: Track[];
  cover_url?: string;
}

export interface SloplessResult {
  is_ai: boolean;
  score: number;
  ai_tracks?: number;
  total_tracks?: number;
  percent?: number;
}

export interface Track {
  id: string;
  source: 'yandex' | 'soundcloud' | 'spotify' | 'youtube' | 'vk';
  title: string;
  version?: string;
  artists: Artist[];
  album?: Album;
  cover_url?: string;
  duration_ms: number;
  explicit: boolean;
  available: boolean;
  bitrate?: number;
  codec?: string;
  stream_url?: string;
  background_video_url?: string;
  share_url?: string | null;
  play_count?: number;
  fckcensor_applied: boolean;
  slopless?: SloplessResult;
}

export interface Playlist {
  id: string;
  kind?: number;
  uid?: number;
  source: 'yandex' | 'soundcloud' | 'spotify' | 'youtube' | 'vk';
  title: string;
  description?: string;
  track_count: number;
  cover_url?: string;
}

export interface LyricsWord {
  time_ms: number;
  text: string;
}

export interface LyricsLine {
  time_ms: number;
  text: string;
  words?: LyricsWord[];
}

export interface LyricsData {
  synced: boolean;
  lines: LyricsLine[];
  plain?: string;
  source: string;
}

export interface AudioTelemetry {
  bass: number;
  mid: number;
  high: number;
  beat_impulse: number;
  spectrum: number[];
  position_sec: number;
  duration_sec: number;
  is_playing: boolean;
}

export interface DominantColors {
  a: [number, number, number];
  b: [number, number, number];
  c: [number, number, number];
}

export interface CustomHotkeyBinding {
  id: string;
  action: string;
  shortcut: string;
  value?: number;
}

export interface HotkeysConfig {
  enabled: boolean;
  play_pause: string;
  next_track: string;
  prev_track: string;
  like_track: string;
  copy_track: string;
  toggle_stage: string;
  toggle_zen: string;
  vol_up: string;
  vol_down: string;
  custom_bindings?: CustomHotkeyBinding[];
}

export interface AppSettings {
  yandex_token: string;
  vk_token?: string;
  vk_cookies?: string;
  ytmusic_standalone?: boolean;
  ytmusic_cookies?: string;
  ytmusic_account?: string;
  soundcloud_client_id: string;
  soundcloud_oauth_token: string;
  soundcloud_cookies?: string;
  soundcloud_proxy: string;
  spotify_access_token: string;
  spotify_refresh_token: string;
  spotify_sp_dc: string;
  spotify_sp_key?: string;
  spotify_web_cookies?: string;
  spotify_totp_secrets?: string;
  spotify_bundle_url?: string;
  like_priority_enabled: boolean;
  like_priority_account: string;
  spotify_client_id: string;
  spotify_client_secret: string;
  spotify_proxy: string;
  spotify_token_expires_at: number;
  dpi_bypass_enabled: boolean;
  dpi_strategy: string;
  dpi_mode?: 'builtin' | 'windivert' | 'auto';
  windivert_preset?: 'fake_multisplit' | 'fake_disorder' | 'split_badsum';
  dpi_use_doh: boolean;
  dpi_port: number;
  shader_bg: boolean;
  bass_quake: boolean;
  quake_amp: number;
  cover_pulse: boolean;
  edge_flash: boolean;
  particles: boolean;
  glass_blur: number;
  glass_opacity: number;
  vinyl_mode: boolean;
  hide_titlebar_buttons: boolean;
  stage_layout: 'sub' | 'minimal' | 'wall3d' | 'crt';
  lyrics_style: 'grad' | 'apple' | 'neon' | 'chrome' | 'hl';
  lyrics_blur_focus: boolean;
  lyrics_offset_ms: number;
  prefer_lrclib_lyrics?: boolean;
  player_glow: boolean;
  accent_borders: boolean;
  progress_bg: boolean;
  bg_style: 'none' | 'mesh' | 'aurora' | 'pulse' | 'prism' | 'cinema' | 'sunset';
  app_bg_cover: boolean;
  bg_brightness: number;
  bg_blur: number;
  bg_saturate: number;
  parallax: boolean;
  aura: boolean;
  noise: number;
  shockwaves: boolean;
  mirror_lyrics: boolean;
  fs_bg_mode: 'grad' | 'cover';
  fs_lyrics_anim: 'spring' | 'wave' | 'cinema' | 'neon' | 'clean';
  fs_cover_pulse: boolean;
  fs_glow: 'a' | 'b' | 'w' | 'off';
  lyrics_mode: 'words' | 'line';
  lyrics_layout: 'top' | 'stack' | 'punch' | 'karaoke' | 'wall';
  ghost_word: boolean;
  countdown: boolean;
  censor_fx: boolean;
  backing_fx: boolean;
  wave_mix_yandex?: boolean;
  wave_mix_soundcloud: boolean;
  wave_mix_spotify: boolean;
  wave_mix_youtube?: boolean;
  wave_mix_vk?: boolean;
  hotkeys: HotkeysConfig;
  custom_font_name: string;
  custom_font_path: string;
  font_weight: number;
  letter_spacing: number;
  fckcensor_enabled: boolean;
  slopless_enabled: boolean;
  slopless_behavior: string;
  slopless_threshold: number;
  volume: number;
  minimize_to_tray: boolean;
  audio_quality: 'lossless' | 'high' | 'normal';
  eq_enabled: boolean;
  eq_bands: number[];
  eq_preset: string;
  playback_speed?: number;
  reverb_mix?: number;
  auto_update?: boolean;
  addons_config?: any;
}

export interface DpiTargetProbe {
  name: string;
  host: string;
  ok: boolean;
  status_code?: number;
  latency_ms: number;
  error?: string;
}

export interface DpiToggleResult {
  enabled: boolean;
  strategy: string;
  strategy_label: string;
  address: string;
  results: DpiTargetProbe[];
}

export interface ListeningStats {
  today_seconds: number;
  total_seconds: number;
}

export interface YandexAccountInfo {
  uid: number;
  login: string;
  display_name: string;
  has_plus: boolean;
}

export interface SoundCloudAccountInfo {
  id: number;
  username: string;
  permalink: string;
  avatar_url?: string;
}

export interface SpotifyAccountInfo {
  id: string;
  display_name: string;
  email?: string;
  avatar_url?: string;
  product?: string;
}

export interface FckCensorOverride {
  entity_type: string;
  entity_id: string;
  title?: string;
  artist_name?: string;
  cover_url?: string;
  audio_url?: string;
}

class PlayerStore {
  currentTrack = $state<Track | null>(null);
  queue = $state.raw<Track[]>([]);
  queueIndex = $state<number>(-1);
  isPlaying = $state<boolean>(false);
  isLoadingTrack = $state<boolean>(false);
  shuffle = $state<boolean>(false);
  repeat = $state<'none' | 'all' | 'one'>('none');
  dpiBusy = $state<boolean>(false);
  dpiProbes = $state<DpiTargetProbe[]>([]);

  telemetry = $state<AudioTelemetry>({
    bass: 0,
    mid: 0,
    high: 0,
    beat_impulse: 0,
    spectrum: new Array(32).fill(0),
    position_sec: 0,
    duration_sec: 0,
    is_playing: false,
  });
  telemetryUpdatedAt = 0;

  colors = $state<DominantColors>({
    a: [138, 99, 179],
    b: [80, 160, 255],
    c: [255, 90, 160],
  });

  lyrics = $state<LyricsData | null>(null);
  settings = $state<AppSettings | null>(null);
  stats = $state<ListeningStats>({ today_seconds: 0, total_seconds: 0 });
  account = $state<YandexAccountInfo | null>(null);
  scAccount = $state<SoundCloudAccountInfo | null>(null);
  spAccount = $state<SpotifyAccountInfo | null>(null);

  activeTab = $state<'wave' | 'search' | 'collection' | 'album' | 'artist' | 'achievements' | 'community'>('wave');
  globalSearchQuery = $state<string>('');
  airTheme = $state<AirThemeId>('adaptive');
  collectionSubTab = $state<'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'liked_yt' | 'liked_vk' | 'playlists' | 'achievements'>('overview');
  upNext = $state<Track[]>([]);
  settingsInitialTab = $state<'addons' | 'skins' | 'features' | 'accounts' | 'hotkeys' | 'updates'>('addons');
  skin = $state<'apple-dark' | 'apple-light' | 'persona-dark' | 'persona-light'>('apple-dark');
  selectedAlbumId = $state<string | null>(null);
  selectedArtist = $state<{ source: 'yandex' | 'soundcloud' | 'spotify'; id: string } | null>(null);
  selectedPlaylist = $state<Playlist | null>(null);
  ymPlaylists = $state.raw<Playlist[]>([]);
  spPlaylists = $state.raw<Playlist[]>([]);
  vkPlaylists = $state.raw<Playlist[]>([]);
  pinnedArtists = $state.raw<Artist[]>([]);
  /** Artists from the user's Spotify library (pinned first). */
  spPinnedArtists = $state.raw<Artist[]>([]);
  scPinnedArtists = $state.raw<Artist[]>([]);
  customPlaylists = $state<CustomPlaylist[]>([]);
  addons = $state<AddonsConfig>(mergeAddonsConfig({}));
  queueOpen = $state<boolean>(false);
  fullscreenOpen = $state<boolean>(false);
  stageOpen = $state<boolean>(false);
  zenMode = $state<boolean>(false);
  settingsOpen = $state<boolean>(false);
  eqOpen = $state<boolean>(false);
  miniMode = $state<boolean>(false);
  betterInfoOpen = $state<boolean>(false);
  infoTrack = $state<Track | null>(null);
  toastMsg = $state<string | null>(null);
  private saveSettingsTimer: ReturnType<typeof setTimeout> | null = null;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private playSeq = 0;
  private skinBusy = false;
  sloplessMap = $state<Record<string, SloplessResult>>({});
  private sloplessPending = new Set<string>();
  private sloplessQueue: Track[] = [];
  private sloplessActive = 0;
  isWaveMode = $state(false);
  waveArtistName = $state<string | null>(null);
  private dislikedKeys = new Set<string>();
  private dislikedSigs = new Set<string>();
  /** `source:id` последнего трека, закончившегося локально (нужно Jam, чтобы не перезапускать его с начала). */
  endedTrackKey = '';
  waveMood = $state('default');
  waveTracks = $state.raw<Track[]>([]);
  waveLoading = $state(false);
  waveError = $state('');
  waveLastFetchedAt = $state(0);
  private waveExtendPromise: Promise<boolean> | null = null;
  private waveLoadSeq = 0;
  private consecutiveErrors = 0;
  private prevVolume = 0.8;
  private autoUpdateChecked = false;
  availableUpdate = $state<{ version: string; downloadUrl: string } | null>(null);
  updateBannerVisible = $state(false);
  installingUpdate = $state(false);
  private updateBannerTimer: ReturnType<typeof setTimeout> | null = null;

  private jamSyncHandler: ((immediate?: boolean) => void) | null = null;
  private jamVolumeHandler: ((vol: number) => void) | null = null;

  setJamSyncHandler(fn: (immediate?: boolean) => void) {
    this.jamSyncHandler = fn;
  }

  setJamVolumeHandler(fn: (vol: number) => void) {
    this.jamVolumeHandler = fn;
  }

  private notifyJamSync(immediate = false) {
    this.jamSyncHandler?.(immediate);
  }
  ymDeviceCode = $state<{ user_code: string; verification_url: string; expires_in?: number } | null>(null);
  likedIds = $state.raw<Set<string>>(new Set());
  likedYm = $state.raw<Track[]>([]);
  likedSc = $state.raw<Track[]>([]);
  likedSp = $state.raw<Track[]>([]);
  likedLoading = $state<{ yandex: boolean; soundcloud: boolean; spotify: boolean }>({
    yandex: false,
    soundcloud: false,
    spotify: false,
  });
  likedLoaded = $state<{ yandex: boolean; soundcloud: boolean; spotify: boolean }>({
    yandex: false,
    soundcloud: false,
    spotify: false,
  });
  skinWipe = $state<{
    active: boolean;
    style: 'apple' | 'persona';
    bg: string;
    text: string;
    x: number;
    y: number;
  }>({
    active: false,
    style: 'apple',
    bg: '',
    text: '',
    x: 0,
    y: 0,
  });

  private navHistory = $state<Array<{ tab: 'wave' | 'search' | 'collection' | 'album' | 'artist' | 'achievements' | 'community'; sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'liked_yt' | 'liked_vk' | 'playlists' | 'achievements'; albumId?: string | null; artist?: { source: 'yandex' | 'soundcloud' | 'spotify'; id: string } | null; playlist?: Playlist | null }>>([{ tab: 'wave' }]);
  private navIndex = $state<number>(0);

  get canGoBack(): boolean {
    return this.navIndex > 0;
  }

  get canGoForward(): boolean {
    return this.navIndex < this.navHistory.length - 1;
  }

  private initialized = false;

  setAirTheme(theme: AirThemeId | 'dark' | 'light') {
    const mapped: AirThemeId =
      theme === 'dark'
        ? 'obsidian'
        : theme === 'light'
          ? 'pearl'
          : AIR_THEMES.some((t) => t.id === theme)
            ? theme
            : 'adaptive';
    this.airTheme = mapped;
    try {
      localStorage.setItem('volna_air_theme', mapped);
    } catch {}
    document.documentElement.dataset.airTheme = mapped;
    document.documentElement.dataset.airMode = mapped === 'pearl' ? 'light' : 'dark';
    document.documentElement.dataset.mode = mapped === 'pearl' ? 'light' : 'dark';
  }

  toggleAirTheme() {
    this.setAirTheme(this.airTheme === 'pearl' ? 'obsidian' : 'pearl');
  }

  enqueueNext(track: Track) {
    this.upNext = [track, ...this.upNext];
    this.showToast(`Добавлено следующим: ${track.title}`);
  }

  enqueueLater(track: Track) {
    this.upNext = [...this.upNext, track];
    this.showToast(`Добавлено в очередь: ${track.title}`);
  }

  removeFromUpNext(index: number) {
    this.upNext = this.upNext.filter((_, i) => i !== index);
  }

  clearUpNext() {
    this.upNext = [];
  }

  async init() {
    if (this.initialized) return;
    this.initialized = true;
    try {
      const savedAir = localStorage.getItem('volna_air_theme') as AirThemeId | 'dark' | 'light' | null;
      this.setAirTheme(savedAir ?? 'adaptive');
    } catch {
      this.setAirTheme('adaptive');
    }
    try {
      const savedSkin = localStorage.getItem('volna-skin') as typeof this.skin | null;
      if (savedSkin && ['apple-dark', 'apple-light', 'persona-dark', 'persona-light'].includes(savedSkin)) {
        this.setSkin(savedSkin);
      } else {
        this.setSkin('apple-dark');
      }
    } catch {
      this.setSkin('apple-dark');
    }

    const s = await invoke<AppSettings>('get_settings');
    this.settings = s;
    this.addons = mergeAddonsConfig(s.addons_config);
    this.applyVisualSettings(s);
    if (s.audio_quality === 'lossless') {
      achievements.setProgress('audiophile_flac', 1);
    }

    if (s.yandex_token) {
      invoke<YandexAccountInfo>('verify_yandex_token', { token: s.yandex_token })
        .then((acc) => {
          this.account = acc;
          this.loadYmPlaylists();
          this.loadPinnedArtists();
          this.loadLikedIds();
        })
        .catch(() => {});
    }

    if (s.soundcloud_oauth_token) {
      invoke<SoundCloudAccountInfo>('verify_soundcloud_token')
        .then((acc) => {
          this.scAccount = acc;
          this.loadScPinnedArtists();
        })
        .catch(() => {});
    }

    if (s.spotify_access_token || s.spotify_sp_dc || s.spotify_refresh_token) {
      invoke<SpotifyAccountInfo>('verify_spotify_token')
        .then((acc) => {
          this.spAccount = acc;
          this.loadSpPlaylists();
          this.loadSpPinnedArtists();
        })
        .catch(() => {});
    }

    this.loadLikedIds();

    this.refreshStats();
    this.loadCustomPlaylists();
    setInterval(() => this.refreshStats(), 15000);
    if (s.auto_update !== false) {
      setTimeout(() => this.checkAndAutoUpdate(), 2500);
    }

    await listen<string>('volna-deep-link', (ev) => {
      if (ev.payload) {
        this.openExternalUrl(ev.payload);
      }
    });

    invoke<string | null>('take_pending_deep_link')
      .then((pending) => {
        if (pending) {
          this.openExternalUrl(pending);
        }
      })
      .catch(() => {});

    await listen<AudioTelemetry>('audio-telemetry', (ev) => {
      this.telemetry = ev.payload;
      this.telemetryUpdatedAt = performance.now();
      this.isPlaying = ev.payload.is_playing;
    });

    await listen<DominantColors>('dominant-colors', (ev) => {
      this.colors = ev.payload;
      const root = document.documentElement.style;
      root.setProperty('--dw-a', ev.payload.a.join(','));
      root.setProperty('--dw-b', ev.payload.b.join(','));
      root.setProperty('--dw-c', ev.payload.c.join(','));
    });

    await listen('track-ended', () => {
      if (this.currentTrack) this.endedTrackKey = `${this.currentTrack.source}:${this.currentTrack.id}`;
      if (this.isWaveMode && this.currentTrack) {
        invoke('wave_feedback', {
          mood: this.waveMood,
          feedbackType: 'trackFinished',
          trackId: this.currentTrack.id,
          totalPlayedSec: this.telemetry.duration_sec || this.currentTrack.duration_ms / 1000,
        }).catch(() => {});
      }
      if (this.repeat === 'one' && this.currentTrack) {
        this.playTrack(this.currentTrack, this.queue, this.queueIndex, this.isWaveMode);
      } else {
        this.next(true);
      }
    });

    await listen<Track>('slopless-skipped', (ev) => {
      this.showToast(`Slopless: пропущен ИИ-трек «${ev.payload.title}»`);
    });

    await listen<{ track_id: string; result: SloplessResult }>('slopless-result', (ev) => {
      const { track_id, result } = ev.payload;
      this.sloplessMap = { ...this.sloplessMap, [track_id]: result };
      if (this.currentTrack?.id === track_id) {
        this.currentTrack = { ...this.currentTrack, slopless: result };
      }
    });

    await listen<{ user_code: string; verification_url: string; expires_in?: number }>(
      'yandex-device-code',
      (ev) => {
        this.ymDeviceCode = ev.payload;
      }
    );

    await listen<{ token: string; account: YandexAccountInfo }>('yandex-auth-success', (ev) => {
      this.ymDeviceCode = null;
      this.account = ev.payload.account;
      if (this.settings) {
        this.settings = { ...this.settings, yandex_token: ev.payload.token };
      }
      this.loadYmPlaylists();
      this.loadPinnedArtists();
      this.showToast(`Вход выполнен: ${ev.payload.account.display_name}`);
    });

    await listen<string>('yandex-auth-error', (ev) => {
      this.ymDeviceCode = null;
      this.showToast(`Ошибка входа Яндекс ID: ${ev.payload}`);
    });

    await listen<{ token: string; client_id: string; account: SoundCloudAccountInfo }>(
      'soundcloud-auth-success',
      (ev) => {
        this.scAccount = ev.payload.account;
        if (this.settings) {
          this.settings = {
            ...this.settings,
            soundcloud_oauth_token: ev.payload.token,
            soundcloud_client_id: ev.payload.client_id || this.settings.soundcloud_client_id,
          };
        }
        this.loadPinnedArtists();
        this.loadScPinnedArtists();
        this.showToast(`SoundCloud: вход выполнен (${ev.payload.account.username})`);
      }
    );

    await listen<string>('soundcloud-auth-error', (ev) => {
      this.showToast(`Ошибка входа SoundCloud: ${ev.payload}`);
    });

    await listen<{ token: string; account: SpotifyAccountInfo }>(
      'spotify-auth-success',
      (ev) => {
        this.spAccount = ev.payload.account;
        if (this.settings) {
          this.settings = { ...this.settings, spotify_access_token: ev.payload.token };
        }
        this.loadPinnedArtists();
        this.loadSpPlaylists();
        this.loadSpPinnedArtists();
        this.showToast(`Spotify: вход выполнен (${ev.payload.account.display_name})`);
      }
    );

    await listen<string>('spotify-auth-error', (ev) => {
      this.showToast(`Ошибка входа Spotify: ${ev.payload}`);
    });

    await listen<{ token: string }>('vk-auth-done', (ev) => {
      if (this.settings) {
        this.settings = { ...this.settings, vk_token: ev.payload.token };
      }
      this.showToast('VK Музыка подключена!');
    });

    await listen<{ account: string }>('ytmusic-auth-done', (ev) => {
      if (this.settings) {
        this.settings = {
          ...this.settings,
          ytmusic_standalone: true,
          ytmusic_account: ev.payload.account || 'YouTube Music',
        };
      }
      this.showToast('YouTube Music подключён!');
    });

    await listen<Partial<AppSettings>>('spotify-settings-updated', (ev) => {
      if (this.settings) {
        this.settings = { ...this.settings, ...ev.payload };
      }
    });

    await listen<string>('spotify-error', (ev) => {
      this.showToast(ev.payload);
    });

    await listen<string>('audio-error', (ev) => {
      this.isPlaying = false;
      this.showToast(`Ошибка аудио: ${ev.payload}`);
    });

    await listen<{ track_id: string; url: string }>('track-video-ready', (ev) => {
      if (this.currentTrack?.id === ev.payload.track_id && !this.currentTrack.background_video_url) {
        this.currentTrack = { ...this.currentTrack, background_video_url: ev.payload.url };
      }
    });

    await listen<string>('hotkey-action', (ev) => {
      this.dispatchHotkeyAction(ev.payload);
    });

    if (typeof window !== 'undefined') {
      window.addEventListener('keydown', (e) => {
        const tag = (e.target as HTMLElement | null)?.tagName;
        if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || (e.target as HTMLElement | null)?.isContentEditable) {
          return;
        }
        const hk = this.settings?.hotkeys;
        if (!hk) return;
        const parts: string[] = [];
        if (e.ctrlKey) parts.push('Ctrl');
        if (e.altKey) parts.push('Alt');
        if (e.shiftKey) parts.push('Shift');
        let k = e.key;
        const code = e.code || '';
        if (k === 'VolumeUp' || k === 'AudioVolumeUp' || code === 'AudioVolumeUp' || code === 'VolumeUp') k = 'AudioVolumeUp';
        else if (k === 'VolumeDown' || k === 'AudioVolumeDown' || code === 'AudioVolumeDown' || code === 'VolumeDown') k = 'AudioVolumeDown';
        else if (k === 'VolumeMute' || k === 'AudioVolumeMute' || code === 'AudioVolumeMute' || code === 'VolumeMute') k = 'AudioVolumeMute';
        else if (k === 'MediaPlayPause' || k === 'MediaPlay' || k === 'MediaPause' || code === 'MediaPlayPause') k = 'MediaPlayPause';
        else if (k === 'MediaTrackNext' || k === 'MediaNextTrack' || code === 'MediaTrackNext') k = 'MediaTrackNext';
        else if (k === 'MediaTrackPrevious' || k === 'MediaPrevTrack' || k === 'MediaPreviousTrack' || code === 'MediaTrackPrevious') k = 'MediaTrackPrevious';
        else if (k === 'MediaStop' || code === 'MediaStop') k = 'MediaStop';
        else if (/^F([1-9]|1[0-2])$/.test(code)) k = code;
        else if (k === ' ') k = 'Space';
        else if (k.startsWith('Arrow')) k = k.slice(5);
        else if (code.startsWith('Numpad')) k = code;
        else if (k.length === 1) k = k.toUpperCase();
        parts.push(k);
        const combo = parts.join('+').toLowerCase();
        const builtin: Array<[string, string]> = [
          ['play_pause', hk.play_pause],
          ['next_track', hk.next_track],
          ['prev_track', hk.prev_track],
          ['like_track', hk.like_track],
          ['copy_track', hk.copy_track],
          ['toggle_stage', hk.toggle_stage],
          ['toggle_zen', hk.toggle_zen],
          ['vol_up', hk.vol_up],
          ['vol_down', hk.vol_down],
        ];
        for (const [act, sc] of builtin) {
          if (sc && sc.trim().toLowerCase() === combo) {
            e.preventDefault();
            this.dispatchHotkeyAction(act);
            return;
          }
        }
        for (const b of hk.custom_bindings ?? []) {
          if (b.shortcut && b.shortcut.trim().toLowerCase() === combo) {
            e.preventDefault();
            this.dispatchHotkeyAction(b.value !== undefined ? `${b.action}:${b.value}` : b.action);
            return;
          }
        }
      });
    }

    await listen<string>('tray-action', (ev) => {
      if (ev.payload === 'toggle_mini') {
        this.toggleMiniMode();
      }
    });

    await listen<string>('media-control', (ev) => {
      this.dispatchHotkeyAction(ev.payload);
    });
  }

  private dispatchHotkeyAction(payload: string) {
      const [act, rawVal] = payload.split(':');
      const numVal = rawVal !== undefined && rawVal !== '' ? Number(rawVal) : undefined;
      switch (act) {
        case 'play_pause':
          this.togglePlay();
          break;
        case 'play':
          if (!this.isPlaying && this.currentTrack) this.togglePlay();
          break;
        case 'pause':
          if (this.isPlaying) this.togglePlay();
          break;
        case 'next_track':
          this.next();
          break;
        case 'prev_track':
          this.prev();
          break;
        case 'seek':
          if (numVal !== undefined && Number.isFinite(numVal)) {
            this.seek(Math.max(0, numVal));
          }
          break;
        case 'repeat_toggle':
          this.repeat = this.repeat === 'none' ? 'all' : this.repeat === 'all' ? 'one' : 'none';
          this.showToast(`Повтор: ${this.repeat === 'none' ? 'выкл' : this.repeat === 'all' ? 'плейлист' : 'трек'}`);
          break;
        case 'repeat_off':
          this.repeat = 'none';
          this.showToast('Повтор выключен');
          break;
        case 'repeat_all':
          this.repeat = 'all';
          this.showToast('Повтор плейлиста');
          break;
        case 'repeat_one':
          this.repeat = 'one';
          this.showToast('Повтор трека');
          break;
        case 'shuffle_toggle':
          this.shuffle = !this.shuffle;
          this.showToast(`Шафл: ${this.shuffle ? 'вкл' : 'выкл'}`);
          break;
        case 'shuffle_on':
          this.shuffle = true;
          this.showToast('Шафл включён');
          break;
        case 'shuffle_off':
          this.shuffle = false;
          this.showToast('Шафл выключен');
          break;
        case 'like_track':
        case 'like_toggle':
          this.likeCurrentTrack();
          break;
        case 'like_add':
          if (this.currentTrack && !this.isLiked(this.currentTrack)) {
            this.likeCurrentTrack();
          }
          break;
        case 'like_remove':
          if (this.currentTrack && this.isLiked(this.currentTrack)) {
            this.likeCurrentTrack();
          }
          break;
        case 'dislike_track':
          this.dislikeCurrentTrack();
          break;
        case 'copy_track':
          this.copyCurrentTrackName();
          break;
        case 'toggle_stage':
          if (this.currentTrack) {
            this.stageOpen = !this.stageOpen;
          }
          break;
        case 'toggle_zen':
          this.zenMode = !this.zenMode;
          break;
        case 'toggle_mini':
          this.toggleMiniMode();
          break;
        case 'vol_up': {
          const step = (Number.isFinite(numVal) ? numVal! : 5) / 100;
          this.setVolume(Math.min(1, (this.settings?.volume ?? 0.8) + step));
          break;
        }
        case 'vol_down': {
          const step = (Number.isFinite(numVal) ? numVal! : 5) / 100;
          this.setVolume(Math.max(0, (this.settings?.volume ?? 0.8) - step));
          break;
        }
        case 'vol_set': {
          const target = Math.max(0, Math.min(1, (Number.isFinite(numVal) ? numVal! : 50) / 100));
          this.setVolume(target);
          break;
        }
        case 'mute_toggle': {
          const cur = this.settings?.volume ?? 0.8;
          if (cur > 0.005) {
            this.prevVolume = cur;
            this.setVolume(0);
          } else {
            this.setVolume(this.prevVolume > 0.05 ? this.prevVolume : 0.8);
          }
          break;
        }
        case 'seek_forward':
          if (this.currentTrack) {
            const dur = this.telemetry.duration_sec || this.currentTrack.duration_ms / 1000;
            this.seek(Math.min(dur, this.telemetry.position_sec + 10));
          }
          break;
        case 'seek_backward':
          if (this.currentTrack) {
            this.seek(Math.max(0, this.telemetry.position_sec - 10));
          }
          break;
      }
  }

  async toggleMiniMode(force?: boolean) {
    const next = force ?? !this.miniMode;
    try {
      await invoke('set_mini_player', { enabled: next });
      if (next) {
        this.fullscreenOpen = false;
        this.stageOpen = false;
        this.zenMode = false;
        this.settingsOpen = false;
      }
      this.miniMode = next;
    } catch {}
  }

  async loginSoundCloud(usePopup = false) {
    try {
      await invoke('open_soundcloud_auth', { usePopup });
    } catch (e) {
      this.showToast(`Не удалось открыть вход SoundCloud: ${e}`);
    }
  }

  async loginSpotify(usePopup = false) {
    try {
      await invoke('open_spotify_auth', { usePopup });
    } catch (e) {
      this.showToast(`Не удалось открыть вход Spotify: ${e}`);
    }
  }

  async completeBrowserAuth(platform: 'yandex' | 'soundcloud' | 'spotify', rawInput: string): Promise<boolean> {
    try {
      await invoke('complete_browser_auth', { platform, rawInput });
      return true;
    } catch (e) {
      this.showToast(`Ошибка входа: ${e}`);
      return false;
    }
  }

  async logoutSpotify() {
    await invoke('logout_spotify');
    this.spAccount = null;
    this.spPlaylists = [];
    this.spPinnedArtists = [];
    if (this.settings) {
      this.settings = {
        ...this.settings,
        spotify_access_token: '',
        spotify_refresh_token: '',
        spotify_sp_dc: '',
        spotify_sp_key: '',
        spotify_web_cookies: '',
        spotify_token_expires_at: 0,
      };
    }
    this.showToast('Вышли из аккаунта Spotify');
  }

  navigate(
    tab: 'wave' | 'search' | 'collection' | 'album' | 'artist' | 'achievements' | 'community',
    opts?: {
      sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'liked_yt' | 'liked_vk' | 'playlists' | 'achievements';
      albumId?: string | null;
      artist?: { source: 'yandex' | 'soundcloud' | 'spotify'; id: string } | null;
      playlist?: Playlist | null;
    }
  ) {
    this.activeTab = tab;
    if (opts?.sub !== undefined) this.collectionSubTab = opts.sub;
    if (opts?.albumId !== undefined) this.selectedAlbumId = opts.albumId;
    if (opts?.artist !== undefined) this.selectedArtist = opts.artist;
    if (opts?.playlist !== undefined) this.selectedPlaylist = opts.playlist;

    const entry = {
      tab,
      sub: opts?.sub,
      albumId: opts?.albumId ?? this.selectedAlbumId,
      artist: opts?.artist ?? this.selectedArtist,
      playlist: opts?.playlist ?? null,
    };
    const sliced = this.navHistory.slice(0, this.navIndex + 1);
    this.navHistory = [...sliced, entry];
    this.navIndex = this.navHistory.length - 1;
  }

  private applyHistoryEntry(entry: (typeof this.navHistory)[number]) {
    this.activeTab = entry.tab;
    if (entry.sub !== undefined) this.collectionSubTab = entry.sub;
    if (entry.albumId !== undefined) this.selectedAlbumId = entry.albumId;
    if (entry.artist !== undefined) this.selectedArtist = entry.artist;
    this.selectedPlaylist = entry.playlist ?? null;
  }

  goBack() {
    if (!this.canGoBack) return;
    this.navIndex -= 1;
    this.applyHistoryEntry(this.navHistory[this.navIndex]);
  }

  goForward() {
    if (!this.canGoForward) return;
    this.navIndex += 1;
    this.applyHistoryEntry(this.navHistory[this.navIndex]);
  }

  openCollection(sub: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'liked_yt' | 'liked_vk' | 'playlists' | 'achievements' = 'overview') {
    this.selectedPlaylist = null;
    this.navigate('collection', { sub, playlist: null });
  }

  openSettings(tab: 'addons' | 'skins' | 'features' | 'accounts' | 'hotkeys' | 'updates' = 'addons') {
    this.settingsInitialTab = tab;
    this.settingsOpen = true;
  }

  setSkin(
    preset: 'apple-dark' | 'apple-light' | 'persona-dark' | 'persona-light',
    ev?: MouseEvent,
    animate = false
  ) {
    const apply = () => {
      if (this.skin !== preset) achievements.recordEvent('skin_change');
      this.skin = preset;
      const [st, md] = preset.split('-');
      document.documentElement.dataset.style = st;
      document.documentElement.dataset.mode = md;
      try {
        localStorage.setItem('volna-skin', preset);
      } catch {}
    };

    if (!animate || preset === this.skin || this.skinBusy) {
      apply();
      return;
    }

    this.skinBusy = true;
    const st = preset.startsWith('persona') ? 'persona' : 'apple';
    const bgMap = {
      'apple-dark': 'radial-gradient(circle at 30% 30%, #1b1233, #06060b 70%)',
      'apple-light': 'radial-gradient(circle at 30% 30%, #ffffff, #dde3f5 80%)',
      'persona-dark': '#0b0c12',
      'persona-light': '#f1ece1',
    };
    const textMap = {
      'apple-dark': '',
      'apple-light': '',
      'persona-dark': 'MIDNIGHT VELVET',
      'persona-light': 'SHIBUYA ZINE',
    };
    this.skinWipe = {
      active: true,
      style: st,
      bg: bgMap[preset],
      text: textMap[preset],
      x: ev ? ev.clientX : window.innerWidth / 2,
      y: ev ? ev.clientY : window.innerHeight / 2,
    };
    setTimeout(apply, st === 'apple' ? 400 : 430);
    setTimeout(() => {
      this.skinWipe = { ...this.skinWipe, active: false };
      this.skinBusy = false;
    }, 1020);
  }

  checkTrackSlopless(track: Track) {
    if (track.source !== 'yandex' || !this.addons.slopless.enabled) return;
    if (track.slopless || this.sloplessMap[track.id] !== undefined) return;
    if (this.sloplessPending.has(track.id)) return;
    this.sloplessPending.add(track.id);
    this.sloplessQueue.push(track);
    this.pumpSloplessQueue();
  }

  private pumpSloplessQueue() {
    while (this.sloplessActive < 4 && this.sloplessQueue.length > 0) {
      const t = this.sloplessQueue.shift()!;
      this.sloplessActive += 1;
      invoke<SloplessResult | null>('check_slopless_track', {
        trackId: t.id,
        artistIds: t.artists.map((a) => a.id),
      })
        .then((res) => {
          const val: SloplessResult = res ?? { is_ai: false, score: 0 };
          this.sloplessMap = { ...this.sloplessMap, [t.id]: val };
          if (this.currentTrack?.id === t.id) {
            this.currentTrack = { ...this.currentTrack, slopless: val };
          }
        })
        .catch(() => {})
        .finally(() => {
          this.sloplessPending.delete(t.id);
          this.sloplessActive = Math.max(0, this.sloplessActive - 1);
          this.pumpSloplessQueue();
        });
    }
  }

  async loadYmPlaylists() {
    if (!this.settings?.yandex_token) return;
    try {
      this.ymPlaylists = await invoke<Playlist[]>('get_playlists');
    } catch {}
  }

  async loadVkPlaylists() {
    if (!this.settings?.vk_token?.trim()) {
      this.vkPlaylists = [];
      return;
    }
    try {
      this.vkPlaylists = await invoke<Playlist[]>('get_vk_playlists');
    } catch {
      this.vkPlaylists = [];
    }
  }

  async loadSpPlaylists() {
    if (!this.spAccount) {
      this.spPlaylists = [];
      return;
    }
    try {
      this.spPlaylists = await invoke<Playlist[]>('get_spotify_playlists');
    } catch (e) {
      this.spPlaylists = [];
    }
    try {
      // Sync "liked" state with the real Spotify library so hearts are accurate.
      const liked = await invoke<Track[]>('get_spotify_liked_tracks');
      const next = new Set(this.likedIds);
      for (const t of liked) next.add(`${t.source}:${t.id}`);
      this.likedIds = next;
    } catch {}
  }

  async addToSpotifyPlaylist(playlistId: string, track: Track) {
    try {
      await invoke('spotify_playlist_add_track', { playlistId, trackId: track.id });
      this.showToast(`Добавлено в Spotify: ${track.title}`);
    } catch (e) {
      this.showToast(`Spotify: ${e}`);
    }
  }

  async removeFromSpotifyPlaylist(playlistId: string, track: Track) {
    try {
      await invoke('spotify_playlist_remove_track', { playlistId, trackId: track.id });
      this.showToast(`Убрано из плейлиста Spotify: ${track.title}`);
    } catch (e) {
      this.showToast(`Spotify: ${e}`);
    }
  }

  async loadPinnedArtists() {
    if (!this.settings) return;
    try {
      this.pinnedArtists = await invoke<Artist[]>('get_pinned_artists');
    } catch {}
  }

  async loadSpPinnedArtists() {
    try {
      this.spPinnedArtists = await invoke<Artist[]>('get_spotify_pinned_artists');
    } catch {
      this.spPinnedArtists = [];
    }
  }

  async loadScPinnedArtists() {
    try {
      this.scPinnedArtists = await invoke<Artist[]>('get_soundcloud_pinned_artists');
    } catch {
      this.scPinnedArtists = [];
    }
  }

  private cleanArtistId(source: 'yandex' | 'soundcloud' | 'spotify', id: string): string {
    if (source === 'spotify') return id.replace(/^sp:/, '').replace(/^spotify:artist:/, '');
    if (source === 'soundcloud') return id.replace(/^sc:/, '');
    return id;
  }

  isArtistFollowed(source: 'yandex' | 'soundcloud' | 'spotify', id: string): boolean {
    const clean = this.cleanArtistId(source, id);
    if (!clean) return false;
    if (source === 'spotify') {
      return this.spPinnedArtists.some((a) => this.cleanArtistId('spotify', a.id) === clean);
    }
    if (source === 'soundcloud') {
      return this.scPinnedArtists.some((a) => this.cleanArtistId('soundcloud', a.id) === clean);
    }
    return this.pinnedArtists.some((a) => (!a.source || a.source === 'yandex') && a.id === clean);
  }

  async toggleFollowArtist(artist: {
    id: string;
    name: string;
    cover_url?: string;
    source: 'yandex' | 'soundcloud' | 'spotify';
  }): Promise<boolean> {
    const clean = this.cleanArtistId(artist.source, artist.id);
    const was = this.isArtistFollowed(artist.source, clean);
    const follow = !was;
    const item: Artist = {
      id: clean,
      name: artist.name,
      cover_url: artist.cover_url,
      source: artist.source,
    };

    const applyList = (list: Artist[], add: boolean) =>
      add
        ? [item, ...list.filter((a) => this.cleanArtistId(artist.source, a.id) !== clean)]
        : list.filter((a) => this.cleanArtistId(artist.source, a.id) !== clean);

    const prevYm = this.pinnedArtists;
    const prevSp = this.spPinnedArtists;
    const prevSc = this.scPinnedArtists;

    if (artist.source === 'spotify') {
      this.spPinnedArtists = applyList(this.spPinnedArtists, follow);
    } else if (artist.source === 'soundcloud') {
      this.scPinnedArtists = applyList(this.scPinnedArtists, follow);
    } else {
      this.pinnedArtists = applyList(this.pinnedArtists, follow);
    }

    try {
      await invoke('toggle_follow_artist', {
        source: artist.source,
        artistId: clean,
        follow,
      });
      const platLabel =
        artist.source === 'yandex' ? 'Яндекс Музыка' : artist.source === 'spotify' ? 'Spotify' : 'SoundCloud';
      this.showToast(
        follow
          ? `${artist.source === 'yandex' ? 'Закреплено' : 'Подписка оформлена'}: ${artist.name} (${platLabel})`
          : `Отписка: ${artist.name} (${platLabel})`
      );
      return follow;
    } catch (e) {
      this.pinnedArtists = prevYm;
      this.spPinnedArtists = prevSp;
      this.scPinnedArtists = prevSc;
      this.showToast(`Не удалось обновить подписку: ${e}`);
      return was;
    }
  }

  openAlbum(albumId: string) {
    achievements.recordEvent('album_open');
    this.navigate('album', { albumId });
  }

  openPlaylist(pl: Playlist) {
    this.navigate('collection', { sub: 'playlists', playlist: pl });
  }

  openArtist(source: 'yandex' | 'soundcloud' | 'spotify' | 'youtube' | 'vk', id: string) {
    if (!id) return;
    if (source === 'youtube' || source === 'vk') {
      this.showToast('Профиль артиста пока доступен для ЯМ, Spotify и SoundCloud');
      return;
    }
    this.fullscreenOpen = false;
    this.stageOpen = false;
    achievements.recordArtistVisit();
    if (source === 'soundcloud' && id.startsWith('scname:')) {
      achievements.recordEvent('sc_feat_open');
    }
    this.navigate('artist', { artist: { source, id } });
  }

  async loadCustomPlaylists() {
    try {
      this.customPlaylists = await invoke<CustomPlaylist[]>('list_custom_playlists');
    } catch {}
  }

  async createCustomPlaylist(title: string) {
    if (!title.trim()) return;
    const pl = await invoke<CustomPlaylist>('create_custom_playlist', { title: title.trim() });
    this.customPlaylists = [pl, ...this.customPlaylists];
    this.showToast(`Плейлист «${pl.title}» создан`);
  }

  async addToCustomPlaylist(playlistId: string, track: Track) {
    await invoke('add_track_to_custom_playlist', { playlistId, track });
    await this.loadCustomPlaylists();
    this.showToast(`Добавлено в плейлист: ${track.title}`);
  }

  async setCustomPlaylistCover(playlistId: string, coverUrl: string) {
    const clean = coverUrl.trim();
    await invoke('set_custom_playlist_cover', { playlistId, coverUrl: clean });
    this.customPlaylists = this.customPlaylists.map((p) =>
      p.id === playlistId ? { ...p, cover_url: clean || undefined } : p
    );
    this.showToast(clean ? 'Обложка плейлиста обновлена' : 'Обложка плейлиста сброшена');
  }

  isDislikedTrack(t: Track): boolean {
    const dk = `${(t.source || '').toLowerCase()}:${t.id}`;
    const sig = `${(t.artists?.[0]?.name || '').trim().toLowerCase()}|${(t.title || '').trim().toLowerCase()}`;
    return this.dislikedKeys.has(dk) || this.dislikedSigs.has(sig);
  }

  async dislikeCurrentTrack() {
    const t = this.currentTrack;
    if (!t) return;
    const artist = t.artists?.[0]?.name ?? '';
    this.dislikedKeys.add(`${(t.source || '').toLowerCase()}:${t.id}`);
    const sig = `${artist.trim().toLowerCase()}|${(t.title || '').trim().toLowerCase()}`;
    if (sig !== '|') this.dislikedSigs.add(sig);
    this.waveTracks = this.waveTracks.filter((x) => !this.isDislikedTrack(x));
    const oldIdx = this.queueIndex;
    this.queue = this.queue.filter((x, i) => i === oldIdx || !this.isDislikedTrack(x));
    try {
      await invoke('dislike_track', {
        trackId: t.id,
        source: t.source,
        title: t.title,
        artist,
      });
    } catch {}
    this.showToast('Трек скрыт из рекомендаций');
    this.next();
  }

  async logoutSoundCloud() {
    await invoke('logout_soundcloud');
    this.scAccount = null;
    this.scPinnedArtists = [];
    if (this.settings) {
      this.settings = { ...this.settings, soundcloud_oauth_token: '' };
    }
    this.showToast('Вышли из аккаунта SoundCloud');
  }

  async loginYandex(usePopup = false) {
    try {
      await invoke('open_yandex_auth', { usePopup });
    } catch (e) {
      this.showToast(`Не удалось открыть вход Яндекс ID: ${e}`);
    }
  }

  async logoutYandex() {
    await invoke('logout_yandex');
    this.account = null;
    this.ymPlaylists = [];
    this.likedYm = [];
    this.likedLoaded = { ...this.likedLoaded, yandex: false };
    if (this.settings) {
      this.settings = { ...this.settings, yandex_token: '' };
    }
    this.showToast('Вышли из аккаунта Яндекс Музыки');
  }

  applyVisualSettings(s: AppSettings) {
    const html = document.documentElement;
    const root = html.style;
    const dw = this.addons.drainwave;

    const glassOn = !!(dw.enabled && dw.glass);
    const isLiquid = glassOn && dw.glassStyle === 'liquid';
    const isEco = glassOn && dw.glassStyle === 'eco';
    html.classList.toggle('dw-lg', isLiquid);
    html.classList.toggle('dw-lg-refract', isLiquid && !!dw.liquidRefract);
    html.classList.toggle('dw-glass-eco', isEco);
    html.classList.toggle('dw-no-glass', !glassOn);
    html.classList.toggle('dw-accent', !!(dw.enabled && dw.accentUi));
    html.classList.toggle('dw-logo', !!(dw.enabled && dw.logoAccent));

    root.setProperty('--glass-blur', `${glassOn && !isEco ? (dw.glassBlur ?? s.glass_blur) : 0}px`);
    root.setProperty('--glass-opacity', `${(dw.glassOpacity ?? s.glass_opacity * 100) / 100}`);
    root.setProperty('--dw-r', `${dw.radiusOn ? dw.radius : 18}px`);
    if (dw.colorSource === 'custom' && typeof dw.customColor === 'string') {
      const hex = dw.customColor.replace('#', '');
      if (hex.length === 6) {
        const r = parseInt(hex.slice(0, 2), 16);
        const g = parseInt(hex.slice(2, 4), 16);
        const b = parseInt(hex.slice(4, 6), 16);
        root.setProperty('--dw-a', `${r},${g},${b}`);
      }
    }
    root.setProperty('--volna-weight', `${s.font_weight}`);
    root.setProperty('--volna-tracking', `${s.letter_spacing}px`);

    const fontsEnabled = this.addons.custom_fonts?.enabled ?? true;
    if (fontsEnabled && s.custom_font_path) {
      const fontUrl = convertFileSrc(s.custom_font_path);
      const styleId = 'volna-custom-font-style';
      let el = document.getElementById(styleId) as HTMLStyleElement | null;
      if (!el) {
        el = document.createElement('style');
        el.id = styleId;
        document.head.appendChild(el);
      }
      el.textContent = `@font-face { font-family: 'VolnaCustomFont'; src: url('${fontUrl}'); font-display: swap; }`;
      root.setProperty('--volna-font', `'VolnaCustomFont', 'SF Pro Display', system-ui, sans-serif`);
    } else {
      root.setProperty('--volna-font', `'SF Pro Display', 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif`);
    }
  }

  async toggleAddon(id: AddonId, enabled: boolean) {
    await this.updateAddon(id, { enabled });
  }

  async updateAddon(id: AddonId, patch: Record<string, any>) {
    const resolvedPatch =
      id === 'drainwave' && 'lyricsLayout' in patch && !('stageAutoMode' in patch)
        ? { ...patch, stageAutoMode: patch.lyricsLayout === 'mix' ? 'smart' : 'off' }
        : patch;
    const nextAddons: AddonsConfig = {
      ...this.addons,
      [id]: { ...this.addons[id], ...resolvedPatch },
    };
    this.addons = nextAddons;
    if (!this.settings) return;
    const nextSettings: AppSettings = {
      ...this.settings,
      addons_config: nextAddons,
      fckcensor_enabled: nextAddons.fckcensor.enabled,
      slopless_enabled: nextAddons.slopless.enabled,
      slopless_behavior: nextAddons.slopless.behavior,
      slopless_threshold: nextAddons.slopless.artistThreshold,
      hide_titlebar_buttons: nextAddons.hide_titlebar.enabled,
      lyrics_offset_ms: nextAddons.drainwave.lyricsOffset,
    };
    await this.saveSettingsDebounced(nextSettings);
  }

  async resetAddonKeys(id: AddonId, keys: string[]) {
    const patch: Record<string, any> = {};
    const def = DEFAULT_ADDONS_CONFIG[id] as Record<string, any>;
    for (const k of keys) {
      if (k in def) patch[k] = def[k];
    }
    await this.updateAddon(id, patch);
  }

  async saveSettings(next: AppSettings) {
    if (this.saveSettingsTimer) {
      clearTimeout(this.saveSettingsTimer);
      this.saveSettingsTimer = null;
    }
    this.settings = next;
    this.applyVisualSettings(next);
    await invoke('save_settings', { settings: next });
  }

  saveSettingsDebounced(next: AppSettings, delayMs = 250) {
    this.settings = next;
    this.applyVisualSettings(next);
    if (this.saveSettingsTimer) {
      clearTimeout(this.saveSettingsTimer);
    }
    this.saveSettingsTimer = setTimeout(() => {
      this.saveSettingsTimer = null;
      invoke('save_settings', { settings: this.settings ?? next }).catch(() => {});
    }, delayMs);
  }

  async toggleDpiBypass(target?: boolean) {
    if (this.dpiBusy) return;
    const next = target ?? !(this.settings?.dpi_bypass_enabled ?? true);
    this.dpiBusy = true;
    try {
      const res = await invoke<DpiToggleResult>('toggle_dpi_bypass', { enabled: next });
      if (this.settings) {
        this.settings = {
          ...this.settings,
          dpi_bypass_enabled: res.enabled,
          dpi_strategy: res.strategy,
        };
      }
      this.dpiProbes = res.results;
      if (res.enabled) {
        achievements.recordEvent('dpi_enable');
        const okCount = res.results.filter((r) => r.ok).length;
        this.showToast(
          okCount > 0
            ? `Обход DPI включён (${res.strategy_label} · ${okCount}/${res.results.length})`
            : `Обход DPI включён (${res.strategy_label})`,
        );
      } else {
        this.showToast('Обход DPI выключен');
      }
    } catch (e) {
      this.showToast(`Не удалось переключить обход DPI: ${e}`);
    } finally {
      this.dpiBusy = false;
    }
  }

  dismissUpdateBanner() {
    if (this.updateBannerTimer) {
      clearTimeout(this.updateBannerTimer);
      this.updateBannerTimer = null;
    }
    this.updateBannerVisible = false;
  }

  async installAvailableUpdate() {
    const upd = this.availableUpdate;
    if (!upd || this.installingUpdate) return;
    this.installingUpdate = true;
    this.dismissUpdateBanner();
    this.showToast(`Скачиваем обновление v${upd.version}...`);
    try {
      await invoke('install_github_update', { downloadUrl: upd.downloadUrl });
    } catch (e) {
      this.showToast(`Ошибка обновления: ${String(e)}`);
    } finally {
      this.installingUpdate = false;
    }
  }

  async checkAndAutoUpdate() {
    if (this.autoUpdateChecked) return;
    this.autoUpdateChecked = true;
    try {
      const res = await invoke<{
        current_version: string;
        latest_version: string;
        has_update: boolean;
        download_url?: string;
      }>('check_github_update');
      if (res.has_update && res.download_url) {
        this.availableUpdate = { version: res.latest_version, downloadUrl: res.download_url };
      }
    } catch {
      // Тихо игнорируем сетевые ошибки автопроверки при старте
    }
  }

  async refreshStats() {
    try {
      this.stats = await invoke<ListeningStats>('get_listening_stats');
      const platformsCount =
        (this.account ? 1 : 0) + (this.scAccount ? 1 : 0) + (this.spAccount ? 1 : 0);
      achievements.syncFromPlayer({
        totalSeconds: this.stats.total_seconds,
        likedCount: this.likedIds.size,
        platformsCount,
        customPlaylistsCount: this.customPlaylists.length,
        isPlaying: this.isPlaying,
      });
    } catch {}
  }

  showToast(msg: string) {
    this.toastMsg = msg;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastMsg = null;
    }, 2800);
  }

  async loadWave(opts?: {
    autoPlay?: boolean;
    mood?: string;
    mixYm?: boolean;
    mixSc?: boolean;
    mixSp?: boolean;
    mixYt?: boolean;
    mixVk?: boolean;
  }) {
    const seq = ++this.waveLoadSeq;
    const mood = opts?.mood ?? this.waveMood;
    const mixYm = opts?.mixYm ?? this.settings?.wave_mix_yandex ?? true;
    const mixSc = opts?.mixSc ?? this.settings?.wave_mix_soundcloud ?? true;
    const mixSp = opts?.mixSp ?? this.settings?.wave_mix_spotify ?? true;
    const mixYt = opts?.mixYt ?? this.settings?.wave_mix_youtube ?? false;
    const mixVk = opts?.mixVk ?? this.settings?.wave_mix_vk ?? false;
    this.waveArtistName = null;
    this.waveMood = mood;
    this.waveLoading = true;
    this.waveError = '';
    if (opts?.autoPlay && this.isWaveMode) {
      achievements.recordEvent('wave_start');
    }
    try {
      const rawTracks = await invoke<Track[]>('get_wave_tracks', {
        mood,
        mixYandex: mixYm,
        mixSoundcloud: mixSc,
        mixSpotify: mixSp,
        mixYoutube: mixYt,
        mixVk: mixVk,
      });
      const tracks = rawTracks.filter((t) => !this.isDislikedTrack(t));
      if (seq !== this.waveLoadSeq) return;
      this.waveTracks = tracks;
      this.waveLastFetchedAt = Date.now();
      if (opts?.autoPlay && tracks.length > 0) {
        await this.playTrack(tracks[0], [...tracks], 0, true);
      } else if (this.isWaveMode && this.currentTrack && tracks.length > 0) {
        const cur = this.currentTrack;
        this.queue = [cur, ...tracks.filter((t) => t.id !== cur.id)];
        this.queueIndex = 0;
      }
    } catch (e) {
      if (seq === this.waveLoadSeq) {
        this.waveError = String(e);
      }
    } finally {
      if (seq === this.waveLoadSeq) {
        this.waveLoading = false;
      }
    }
  }

  async startArtistWave(artistName: string, seedTracks: Track[] = []) {
    const clean = artistName.trim();
    if (!clean) return;
    this.waveArtistName = clean;
    this.waveLoading = true;
    this.waveError = '';
    try {
      const res = await invoke<{ yandex: Track[]; soundcloud: Track[]; spotify: Track[] }>('search_all', {
        query: clean,
      }).catch(() => ({ yandex: [], soundcloud: [], spotify: [] }));
      const combined = [...seedTracks, ...res.yandex, ...res.soundcloud, ...res.spotify];
      const seen = new Set<string>();
      const fresh: Track[] = [];
      for (const t of combined) {
        if (this.isDislikedTrack(t)) continue;
        const k = `${t.source}:${t.id}`;
        if (seen.has(k)) continue;
        seen.add(k);
        fresh.push(t);
      }
      if (fresh.length === 0) {
        this.showToast(`Не удалось запустить волну по артисту ${clean}`);
        return;
      }
      // Keep first seed track or shuffle tail for variety
      const head = fresh[0];
      const tail = fresh.slice(1).sort(() => Math.random() - 0.5);
      const list = [head, ...tail];
      this.waveTracks = list;
      this.waveLastFetchedAt = Date.now();
      this.showToast(`Волна по артисту: ${clean}`);
      await this.playTrack(list[0], list, 0, true);
    } finally {
      this.waveLoading = false;
    }
  }

  async extendWaveQueue(): Promise<boolean> {
    if (this.waveExtendPromise) return this.waveExtendPromise;
    this.waveExtendPromise = (async () => {
      try {
        let more: Track[] = [];
        if (this.waveArtistName) {
          const res = await invoke<{ yandex: Track[]; soundcloud: Track[]; spotify: Track[] }>('search_all', {
            query: this.waveArtistName,
          }).catch(() => ({ yandex: [], soundcloud: [], spotify: [] }));
          more = [...res.yandex, ...res.soundcloud, ...res.spotify];
        } else {
          more = await invoke<Track[]>('get_wave_tracks', {
            mood: this.waveMood,
            mixYandex: this.settings?.wave_mix_yandex ?? true,
            mixSoundcloud: this.settings?.wave_mix_soundcloud ?? true,
            mixSpotify: this.settings?.wave_mix_spotify ?? true,
            mixYoutube: this.settings?.wave_mix_youtube ?? false,
            mixVk: this.settings?.wave_mix_vk ?? false,
          });
        }
        if (!this.isWaveMode) return false;
        const existing = new Set(this.queue.map((t) => t.id));
        let fresh = more.filter((t) => !existing.has(t.id) && !this.isDislikedTrack(t));
        if (fresh.length === 0) {
          const curId = this.currentTrack?.id;
          fresh = more.filter((t) => t.id !== curId && !this.isDislikedTrack(t));
        }
        if (fresh.length > 0) {
          this.queue = [...this.queue, ...fresh];
          this.waveTracks = [...this.waveTracks, ...fresh].slice(-60);
          return true;
        }
        return false;
      } catch {
        return false;
      } finally {
        this.waveExtendPromise = null;
      }
    })();
    return this.waveExtendPromise;
  }

  private altSourceIndex = 0;

  async playTrack(track: Track, list?: Track[], idx?: number, fromWave?: boolean, notifyJam = true) {
    const seq = ++this.playSeq;
    this.altSourceIndex = 0;
    this.endedTrackKey = '';
    achievements.recordTrackPlay(`${track.source}:${track.id}`, {
      source: track.source,
      codec: track.codec,
      fckcensor: track.fckcensor_applied,
      title: track.title,
      artists: track.artists.map((a) => a.name).join(' '),
    });
    if (this.settings?.audio_quality === 'lossless') {
      achievements.setProgress('audiophile_flac', 1);
    }
    if (list) {
      const sameQueue = list === this.queue;
      const wasWave = this.isWaveMode;
      this.queue = list;
      this.queueIndex = idx ?? list.findIndex((t) => t.id === track.id);
      if (fromWave !== undefined) {
        this.isWaveMode = fromWave;
        if (fromWave) {
          this.queueOpen = false;
          if (!wasWave) achievements.recordEvent('wave_start');
        }
      } else if (!sameQueue) {
        this.isWaveMode = false;
      }
    }
    this.isLoadingTrack = true;
    this.currentTrack = track;
    this.lyrics = null;
    this.telemetry = {
      ...this.telemetry,
      position_sec: 0,
      duration_sec: track.duration_ms / 1000,
    };
    this.telemetryUpdatedAt = performance.now();

    try {
      const updated = await invoke<Track>('play_track', { track });
      if (seq !== this.playSeq) return;
      this.consecutiveErrors = 0;
      this.currentTrack = updated;
      this.isPlaying = true;
      if (notifyJam) this.notifyJamSync(true);
      if (this.isWaveMode) {
        this.waveTracks = this.queue.slice(this.queueIndex, this.queueIndex + 24);
        if (this.queue.length - this.queueIndex <= 6) {
          this.extendWaveQueue();
        }
        invoke('wave_feedback', {
          mood: this.waveMood,
          feedbackType: 'trackStarted',
          trackId: updated.id,
        }).catch(() => {});
      }
      const artistName = updated.artists.map((a) => a.name).join(', ');
      invoke<LyricsData | null>('get_lyrics', {
        trackId: updated.id,
        title: updated.title,
        artist: artistName,
        durationMs: updated.duration_ms || null,
      })
        .then((l) => {
          if (seq === this.playSeq && this.currentTrack?.id === updated.id) this.lyrics = l;
        })
        .catch(() => {});
    } catch (err) {
      if (seq !== this.playSeq) return;
      const msg = String(err);
      if (msg.includes('CANCELLED')) {
        return;
      } else if (msg.includes('SLOPLESS_SKIP')) {
        const maxSkips = Math.min(this.queue.length, 10);
        if (this.consecutiveErrors < maxSkips && this.queue.length > 1) {
          this.consecutiveErrors += 1;
          this.next();
        } else {
          this.isPlaying = false;
        }
      } else {
        this.showToast(`Ошибка воспроизведения: ${msg}`);
        if (this.consecutiveErrors < 3 && this.queue.length > 1) {
          this.consecutiveErrors += 1;
          setTimeout(() => {
            if (seq === this.playSeq) this.next();
          }, 350);
        } else {
          this.isPlaying = false;
        }
      }
    } finally {
      if (seq === this.playSeq) {
        this.isLoadingTrack = false;
      }
    }
  }

  async switchAudioSource() {
    const track = this.currentTrack;
    if (!track) return;
    const seq = ++this.playSeq;
    this.altSourceIndex += 1;
    this.isLoadingTrack = true;
    this.showToast(`Пробую другой источник аудио (#${this.altSourceIndex})...`);
    try {
      const updated = await invoke<Track>('play_track', {
        track,
        altIndex: this.altSourceIndex,
      });
      if (seq !== this.playSeq) return;
      this.currentTrack = updated;
      this.isPlaying = true;
      this.notifyJamSync(true);
      this.showToast('Источник аудио переключён');
    } catch (e) {
      if (seq !== this.playSeq) return;
      this.showToast(`Другой источник не найден: ${String(e)}`);
    } finally {
      if (seq === this.playSeq) {
        this.isLoadingTrack = false;
      }
    }
  }

  async togglePlay() {
    if (!this.currentTrack) return;
    achievements.recordEvent('pause_toggle');
    if (this.isPlaying) {
      await invoke('audio_pause');
      this.isPlaying = false;
      this.telemetry = { ...this.telemetry, is_playing: false, bass: 0, beat_impulse: 0 };
    } else {
      await invoke('audio_resume');
      this.isPlaying = true;
    }
    this.notifyJamSync(true);
  }

  async applyRemotePlayback(shouldPlay: boolean) {
    if (!this.currentTrack || this.isPlaying === shouldPlay) return;
    if (shouldPlay) {
      await invoke('audio_resume');
      this.isPlaying = true;
    } else {
      await invoke('audio_pause');
      this.isPlaying = false;
      this.telemetry = { ...this.telemetry, is_playing: false, bass: 0, beat_impulse: 0 };
    }
  }

  async seek(sec: number) {
    this.telemetry = { ...this.telemetry, position_sec: sec };
    this.telemetryUpdatedAt = performance.now();
    try {
      await invoke('audio_seek', { positionMs: Math.round(sec * 1000) });
    } catch {}
    this.telemetryUpdatedAt = performance.now();
    this.notifyJamSync(true);
  }

  async seekRemote(sec: number) {
    this.telemetry = { ...this.telemetry, position_sec: sec };
    this.telemetryUpdatedAt = performance.now();
    try {
      await invoke('audio_seek', { positionMs: Math.round(sec * 1000) });
    } catch {}
  }

  private volSaveTimer: ReturnType<typeof setTimeout> | null = null;

  async setVolume(vol: number) {
    this.jamVolumeHandler?.(vol);
    try {
      await invoke('audio_volume', { volume: vol });
    } catch {}
    if (vol <= 0.001 && (this.settings?.volume ?? 0.8) > 0.001) {
      achievements.recordEvent('volume_mute');
    } else if (vol >= 0.99 && (this.settings?.volume ?? 0.8) < 0.99) {
      achievements.recordEvent('volume_max');
    }
    if (this.settings) {
      this.settings.volume = vol;
      if (this.volSaveTimer) clearTimeout(this.volSaveTimer);
      this.volSaveTimer = setTimeout(() => {
        if (this.settings) {
          invoke('save_settings', { settings: this.settings }).catch(() => {});
        }
      }, 350);
    }
  }

  async setEq(enabled: boolean, bands: number[], preset: string, speed?: number, reverbMix?: number) {
    const norm = Array.from({ length: 10 }, (_, i) => {
      const raw = bands.length === 5 ? bands[Math.floor(i / 2)] : (bands[i] ?? 0);
      return Math.max(-12, Math.min(12, raw));
    });
    await invoke('set_eq', {
      enabled,
      bands: norm,
      preset,
      speed: speed ?? this.settings?.playback_speed ?? 1.0,
      reverbMix: reverbMix ?? this.settings?.reverb_mix ?? 0.0,
    });
    if (this.settings) {
      this.settings = {
        ...this.settings,
        eq_enabled: enabled,
        eq_bands: norm,
        eq_preset: preset,
        playback_speed: speed ?? this.settings.playback_speed ?? 1.0,
        reverb_mix: reverbMix ?? this.settings.reverb_mix ?? 0.0,
      };
    }
  }

  async setAudioQuality(quality: 'lossless' | 'high' | 'normal') {
    if (!this.settings) return;
    await this.saveSettings({ ...this.settings, audio_quality: quality });
    if (quality === 'lossless') {
      achievements.setProgress('audiophile_flac', 1);
    }
    const label = quality === 'lossless' ? 'Lossless (FLAC)' : quality === 'high' ? 'Высокое (320 kbps)' : 'Обычное (192 kbps)';
    this.showToast(`Качество звука: ${label}`);
  }

  async downloadTrack(track: Track) {
    this.showToast(`Скачивание: ${track.title}...`);
    try {
      const path = await invoke<string>('download_track', { track });
      achievements.recordEvent('download_track');
      this.showToast(`Сохранено: ${path}`);
    } catch (e) {
      this.showToast(`Ошибка скачивания: ${e}`);
    }
  }

  async next(fromEnded = false) {
    try {
      const { cloud } = await import('./cloud.svelte');
      if (cloud.jamConnected) {
        if (cloud.jamQueue.length > 0) {
          if (fromEnded) {
            if (cloud.jamIsHost) {
              cloud.playFromJamQueue(0);
            }
            return;
          }
          if (cloud.jamIsHost || cloud.jamAllowGuestsControl) {
            cloud.playFromJamQueue(0);
          } else {
            this.showToast('Управление плеером доступно только хосту');
          }
          return;
        }
        if (!cloud.jamIsHost) {
          if (fromEnded) return;
          if (cloud.jamAllowGuestsControl) {
            cloud.sendJamAction('next');
          } else {
            this.showToast('Управление плеером доступно только хосту');
          }
          return;
        }
      }
    } catch {}
    if (this.upNext.length > 0) {
      const [nextTrack, ...rest] = this.upNext;
      this.upNext = rest;
      await this.playTrack(nextTrack, this.queue, this.queueIndex, this.isWaveMode);
      return;
    }
    if (this.queue.length === 0) return;
    if (!fromEnded) {
      achievements.recordEvent('skip', this.telemetry.position_sec);
    }
    if (!fromEnded && this.isWaveMode && this.currentTrack) {
      const dur = this.telemetry.duration_sec || this.currentTrack.duration_ms / 1000 || 60;
      const played = this.telemetry.position_sec || 0;
      const isSkip = played < Math.max(15, dur * 0.75);
      invoke('wave_feedback', {
        mood: this.waveMood,
        feedbackType: isSkip ? 'skip' : 'trackFinished',
        trackId: this.currentTrack.id,
        totalPlayedSec: played,
      }).catch(() => {});
    }
    let nextIdx: number;
    if (this.shuffle) {
      if (this.queue.length <= 1) {
        nextIdx = 0;
      } else {
        do {
          nextIdx = Math.floor(Math.random() * this.queue.length);
        } while (nextIdx === this.queueIndex);
      }
    } else {
      nextIdx = this.queueIndex + 1;
      if (nextIdx >= this.queue.length) {
        if (this.isWaveMode) {
          const added = await this.extendWaveQueue();
          if (added && nextIdx < this.queue.length) {
            this.playTrack(this.queue[nextIdx], this.queue, nextIdx, true);
            return;
          }
        }
        if (this.repeat === 'all') nextIdx = 0;
        else return;
      }
    }
    this.playTrack(this.queue[nextIdx], this.queue, nextIdx, this.isWaveMode);
  }

  prev() {
    void (async () => {
      try {
        const { cloud } = await import('./cloud.svelte');
        if (cloud.jamConnected && !cloud.jamIsHost) {
          if (cloud.jamAllowGuestsControl) {
            cloud.sendJamAction('prev');
          } else {
            this.showToast('Управление плеером доступно только хосту');
          }
          return;
        }
      } catch {}
      if (this.queue.length === 0) return;
      if (this.telemetry.position_sec > 3) {
        this.seek(0);
        return;
      }
      achievements.recordEvent('skip', this.telemetry.position_sec);
      const prevIdx = this.queueIndex > 0 ? this.queueIndex - 1 : this.queue.length - 1;
      this.playTrack(this.queue[prevIdx], this.queue, prevIdx, this.isWaveMode);
    })();
  }

  async copyCurrentTrackName() {
    if (!this.currentTrack) return;
    const text = `${this.currentTrack.artists.map((a) => a.name).join(', ')} — ${this.currentTrack.title}`;
    await writeText(text);
    achievements.recordEvent('copy_name');
    this.showToast(`Скопировано: ${text}`);
  }

  getTrackShareUrl(track: Track): string {
    if (track.source === 'yandex') {
      const cleanId = track.id.replace(/^ym:/, '');
      const albId = track.album?.id?.trim();
      return albId
        ? `https://music.yandex.ru/album/${albId}/track/${cleanId}`
        : `https://music.yandex.ru/track/${cleanId}`;
    }
    if (track.source === 'spotify') {
      const cleanId = track.id.replace(/^sp:/, '').replace(/^spotify:track:/, '');
      return `https://open.spotify.com/track/${cleanId}`;
    }
    if (track.share_url && track.share_url.trim().length > 0) {
      return track.share_url.trim();
    }
    const q = encodeURIComponent(`${track.artists[0]?.name ?? ''} ${track.title}`.trim());
    return `https://soundcloud.com/search?q=${q}`;
  }

  getTrackVolnaUrl(track: Track): string {
    if (track.source === 'yandex') {
      const cleanId = track.id.replace(/^ym:/, '');
      return `volna://track/yandex/${cleanId}`;
    }
    if (track.source === 'spotify') {
      const cleanId = track.id.replace(/^sp:/, '').replace(/^spotify:track:/, '');
      return `volna://track/spotify/${cleanId}`;
    }
    const cleanId = track.id.replace(/^sc:/, '');
    return `volna://track/soundcloud/${cleanId}`;
  }

  async openExternalUrl(rawUrl: string) {
    const trimmed = rawUrl.trim();
    if (!trimmed) return;
    const jamMatch = trimmed.match(/^volna:\/\/jam\/([A-Za-z0-9]{4,12})/i)
      || trimmed.match(/^https?:\/\/[^/]+\/(?:j|jam)\/([A-Za-z0-9]{4,12})(?:[?#]|$)/i);
    if (jamMatch) {
      const { cloud } = await import('./cloud.svelte');
      cloud.joinJam(jamMatch[1]);
      return;
    }
    const friendMatch = trimmed.match(/^volna:\/\/friend\/([A-Za-z0-9_-]+)/i)
      || trimmed.match(/^https?:\/\/[^/]+\/invite\/([A-Za-z0-9_-]+)(?:[?#]|$)/i);
    if (friendMatch) {
      const { cloud } = await import('./cloud.svelte');
      cloud.setPendingInviter(friendMatch[1]);
      return;
    }
    this.showToast('Открытие ссылки в Volna...');
    try {
      const res = await invoke<
        | { kind: 'track'; track: Track }
        | { kind: 'album'; album_id: string }
        | { kind: 'artist'; source: 'yandex' | 'soundcloud' | 'spotify'; artist_id: string }
      >('resolve_external_url', { url: trimmed });

      if (res.kind === 'track') {
        await this.playTrack(res.track, [res.track], 0, false);
      } else if (res.kind === 'album') {
        this.openAlbum(res.album_id);
      } else if (res.kind === 'artist') {
        this.openArtist(res.source, res.artist_id);
      }
    } catch (e) {
      this.showToast(`Не удалось открыть ссылку: ${String(e)}`);
    }
  }

  async shareTrack(track: Track) {
    let url = this.getTrackShareUrl(track);
    if (track.source === 'soundcloud' && (!track.share_url || url.includes('/search?q='))) {
      try {
        const resolved = await invoke<string>('resolve_track_share_url', { track });
        if (resolved && resolved.startsWith('http') && !resolved.includes('/search?q=')) {
          url = resolved;
          track.share_url = resolved;
        }
      } catch {}
    }
    try {
      await writeText(url);
    } catch {
      try {
        await navigator.clipboard.writeText(url);
      } catch {}
    }
    achievements.recordEvent('share');
    this.showToast('Ссылка скопирована');
  }

  async downloadCurrentCover() {
    if (!this.currentTrack?.cover_url) {
      this.showToast('У трека нет обложки');
      return;
    }
    try {
      const stem = `${this.currentTrack.artists[0]?.name ?? 'track'} - ${this.currentTrack.title}`;
      const path = await invoke<string>('download_cover', {
        coverUrl: this.currentTrack.cover_url,
        fileStem: stem,
      });
      achievements.recordEvent('download_cover');
      this.showToast(`Обложка сохранена: ${path}`);
    } catch (e) {
      this.showToast(`Ошибка: ${e}`);
    }
  }

  async likeCurrentTrack() {
    if (!this.currentTrack) return;
    const liked = await this.toggleLike(this.currentTrack);
    window.dispatchEvent(
      new CustomEvent('volna-like-burst', {
        detail: { trackId: this.currentTrack.id, liked },
      })
    );
  }

  isLiked(track: Track | null | undefined): boolean {
    return !!track && this.likedIds.has(`${track.source}:${track.id}`);
  }

  async loadLikedIds() {
    try {
      const keys = await invoke<string[]>('get_liked_track_ids');
      const next = new Set<string>(this.likedIds);
      for (const k of keys) next.add(k.includes(':') ? k : `yandex:${k}`);
      this.likedIds = next;
    } catch {}
  }

  async loadLikedTracks(src: 'yandex' | 'soundcloud' | 'spotify', silent = false) {
    if (!silent && !this.likedLoaded[src]) {
      this.likedLoading = { ...this.likedLoading, [src]: true };
    }
    try {
      const cmd =
        src === 'yandex'
          ? 'get_liked_tracks'
          : src === 'spotify'
            ? 'get_spotify_liked_tracks'
            : 'get_soundcloud_liked_tracks';
      const list = await invoke<Track[]>(cmd);
      if (src === 'yandex') this.likedYm = list;
      else if (src === 'spotify') this.likedSp = list;
      else this.likedSc = list;
      this.likedLoaded = { ...this.likedLoaded, [src]: true };

      const nextIds = new Set(this.likedIds);
      for (const t of list) nextIds.add(`${t.source}:${t.id}`);
      this.likedIds = nextIds;
      import('./cloud.svelte').then(({ cloud }) => cloud.scheduleLikedSync()).catch(() => {});
    } catch (e) {
      if (!silent) {
        this.showToast(`Не удалось загрузить Любимые: ${e}`);
      }
    } finally {
      this.likedLoading = { ...this.likedLoading, [src]: false };
    }
  }

  private updateLikedListCache(track: Track, liked: boolean) {
    const apply = (arr: Track[]) =>
      liked ? [track, ...arr.filter((t) => t.id !== track.id)] : arr.filter((t) => t.id !== track.id);
    if (track.source === 'yandex') this.likedYm = apply(this.likedYm);
    else if (track.source === 'spotify') this.likedSp = apply(this.likedSp);
    else this.likedSc = apply(this.likedSc);
  }

  /** Which service receives a like for this track (priority account or its own platform). */
  likeTargetLabel(track: Track): string | null {
    const s = this.settings;
    if (!s) return null;
    const prio = s.like_priority_enabled ? s.like_priority_account : '';
    const target =
      prio === 'yandex' || prio === 'spotify' || prio === 'soundcloud' ? prio : track.source;
    if (target === 'yandex') return s.yandex_token ? 'Яндекс Музыка' : null;
    if (target === 'spotify') {
      return s.spotify_access_token || s.spotify_refresh_token || s.spotify_sp_dc ? 'Spotify' : null;
    }
    if (target === 'soundcloud') return s.soundcloud_oauth_token ? 'SoundCloud' : null;
    return null;
  }

  async toggleLike(track: Track): Promise<boolean> {
    const key = `${track.source}:${track.id}`;
    const was = this.likedIds.has(key);
    const next = new Set(this.likedIds);
    if (was) next.delete(key);
    else next.add(key);
    this.likedIds = next;
    this.updateLikedListCache(track, !was);
    try {
      await invoke('toggle_like_track', { track, liked: !was });
      if (!was) achievements.recordEvent('like_track');
      import('./cloud.svelte').then(({ cloud }) => cloud.scheduleLikedSync()).catch(() => {});
      const label = this.likeTargetLabel(track);
      const suffix = label ? ` (${label})` : '';
      this.showToast((was ? 'Убрано из Любимых' : '♥ Добавлено в Любимые') + suffix);
    } catch (e) {
      const rollback = new Set(this.likedIds);
      if (was) rollback.add(key);
      else rollback.delete(key);
      this.likedIds = rollback;
      this.updateLikedListCache(track, was);
      this.showToast(`Ошибка лайка: ${e}`);
      return was;
    }
    return !was;
  }
}

export const player = new PlayerStore();

export function formatTime(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return '0:00';
  const m = Math.floor(sec / 60);
  const s = Math.floor(sec % 60);
  return `${m}:${s < 10 ? '0' : ''}${s}`;
}

export function formatDurationReadable(totalSec: number): string {
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  if (h > 0) return `${h}ч ${m}м`;
  return `${m}м`;
}
