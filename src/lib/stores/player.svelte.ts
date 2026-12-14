import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import {
  DEFAULT_ADDONS_CONFIG,
  mergeAddonsConfig,
  type AddonId,
  type AddonsConfig,
} from './addons';

export interface Artist {
  id: string;
  name: string;
  cover_url?: string;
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

export interface ArtistDetail {
  id: string;
  source: 'yandex' | 'soundcloud' | 'spotify';
  name: string;
  cover_url?: string;
  description?: string;
  genres: string[];
  followers?: number;
  likes_count?: number;
  albums_count?: number;
  tracks_count?: number;
  top_tracks: Track[];
  albums: Album[];
}

export interface CustomPlaylist {
  id: string;
  title: string;
  tracks: Track[];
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
  source: 'yandex' | 'soundcloud' | 'spotify';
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
  fckcensor_applied: boolean;
  slopless?: SloplessResult;
}

export interface Playlist {
  id: string;
  kind?: number;
  uid?: number;
  source: 'yandex' | 'soundcloud' | 'spotify';
  title: string;
  description?: string;
  track_count: number;
  cover_url?: string;
}

export interface LyricsLine {
  time_ms: number;
  text: string;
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
}

export interface AppSettings {
  yandex_token: string;
  soundcloud_client_id: string;
  soundcloud_oauth_token: string;
  soundcloud_proxy: string;
  spotify_access_token: string;
  spotify_refresh_token: string;
  spotify_sp_dc: string;
  spotify_sp_key?: string;
  spotify_web_cookies?: string;
  spotify_totp_secrets?: string;
  spotify_bundle_url?: string;
  /** Saved like-destination choice, e.g. "local,spotify" */
  like_destinations?: string;
  spotify_client_id: string;
  spotify_client_secret: string;
  spotify_proxy: string;
  spotify_token_expires_at: number;
  dpi_bypass_enabled: boolean;
  dpi_strategy: string;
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
  wave_mix_soundcloud: boolean;
  wave_mix_spotify: boolean;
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

export interface LikeAnchor {
  left: number;
  right: number;
  top: number;
  bottom: number;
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
  queue = $state<Track[]>([]);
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
  /** Mini popup under the like button when several accounts are logged in. */
  likePicker = $state<{ track: Track; anchor: LikeAnchor | null } | null>(null);
  likePickBusy = $state(false);

  activeTab = $state<'wave' | 'search' | 'collection' | 'album' | 'artist'>('wave');
  collectionSubTab = $state<'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'playlists'>('overview');
  settingsInitialTab = $state<'addons' | 'skins' | 'accounts' | 'hotkeys' | 'updates'>('addons');
  skin = $state<'apple-dark' | 'apple-light' | 'persona-dark' | 'persona-light'>('apple-dark');
  selectedAlbumId = $state<string | null>(null);
  selectedArtist = $state<{ source: 'yandex' | 'soundcloud' | 'spotify'; id: string } | null>(null);
  selectedPlaylist = $state<Playlist | null>(null);
  ymPlaylists = $state<Playlist[]>([]);
  spPlaylists = $state<Playlist[]>([]);
  pinnedArtists = $state<Artist[]>([]);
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
  toastMsg = $state<string | null>(null);
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private playSeq = 0;
  private skinBusy = false;
  likedIds = $state<Set<string>>(new Set());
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

  private navHistory = $state<Array<{ tab: 'wave' | 'search' | 'collection' | 'album' | 'artist'; sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'playlists'; albumId?: string | null; artist?: { source: 'yandex' | 'soundcloud' | 'spotify'; id: string } | null; playlist?: Playlist | null }>>([{ tab: 'wave' }]);
  private navIndex = $state<number>(0);

  get canGoBack(): boolean {
    return this.navIndex > 0;
  }

  get canGoForward(): boolean {
    return this.navIndex < this.navHistory.length - 1;
  }

  async init() {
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
        })
        .catch(() => {});
    }

    if (s.spotify_access_token || s.spotify_sp_dc || s.spotify_refresh_token) {
      invoke<SpotifyAccountInfo>('verify_spotify_token')
        .then((acc) => {
          this.spAccount = acc;
          this.loadSpPlaylists();
        })
        .catch(() => {});
    }

    this.loadLikedIds();

    this.refreshStats();
    this.loadCustomPlaylists();
    setInterval(() => this.refreshStats(), 15000);

    await listen<AudioTelemetry>('audio-telemetry', (ev) => {
      this.telemetry = ev.payload;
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
      if (this.repeat === 'one' && this.currentTrack) {
        this.playTrack(this.currentTrack, this.queue, this.queueIndex);
      } else {
        this.next();
      }
    });

    await listen<Track>('slopless-skipped', (ev) => {
      this.showToast(`Slopless: пропущен ИИ-трек «${ev.payload.title}»`);
    });

    await listen<{ token: string; account: YandexAccountInfo }>('yandex-auth-success', (ev) => {
      this.account = ev.payload.account;
      if (this.settings) {
        this.settings = { ...this.settings, yandex_token: ev.payload.token };
      }
      this.loadYmPlaylists();
      this.loadPinnedArtists();
      this.showToast(`Вход выполнен: ${ev.payload.account.display_name}`);
    });

    await listen<string>('yandex-auth-error', (ev) => {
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
        this.loadSpPlaylists();
        this.showToast(`Spotify: вход выполнен (${ev.payload.account.display_name})`);
      }
    );

    await listen<string>('spotify-auth-error', (ev) => {
      this.showToast(`Ошибка входа Spotify: ${ev.payload}`);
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
      switch (ev.payload) {
        case 'play_pause':
          this.togglePlay();
          break;
        case 'next_track':
          this.next();
          break;
        case 'prev_track':
          this.prev();
          break;
        case 'like_track':
          this.likeCurrentTrack();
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
        case 'vol_up':
          this.setVolume(Math.min(1, (this.settings?.volume ?? 0.8) + 0.05));
          break;
        case 'vol_down':
          this.setVolume(Math.max(0, (this.settings?.volume ?? 0.8) - 0.05));
          break;
      }
    });

    await listen<string>('tray-action', (ev) => {
      if (ev.payload === 'toggle_mini') {
        this.toggleMiniMode();
      }
    });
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

  async loginSoundCloud() {
    try {
      await invoke('open_soundcloud_auth');
    } catch (e) {
      this.showToast(`Не удалось открыть окно SoundCloud: ${e}`);
    }
  }

  async loginSpotify() {
    try {
      await invoke('open_spotify_auth');
    } catch (e) {
      this.showToast(`Не удалось открыть окно Spotify: ${e}`);
    }
  }

  async logoutSpotify() {
    await invoke('logout_spotify');
    this.spAccount = null;
    this.spPlaylists = [];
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
    tab: 'wave' | 'search' | 'collection' | 'album' | 'artist',
    opts?: {
      sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'playlists';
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

  openCollection(sub: 'overview' | 'liked_ym' | 'liked_sc' | 'liked_sp' | 'playlists' = 'overview') {
    this.selectedPlaylist = null;
    this.navigate('collection', { sub, playlist: null });
  }

  openSettings(tab: 'addons' | 'skins' | 'accounts' | 'hotkeys' | 'updates' = 'addons') {
    this.settingsInitialTab = tab;
    this.settingsOpen = true;
  }

  setSkin(
    preset: 'apple-dark' | 'apple-light' | 'persona-dark' | 'persona-light',
    ev?: MouseEvent,
    animate = false
  ) {
    const apply = () => {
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

  async loadYmPlaylists() {
    if (!this.settings?.yandex_token) return;
    try {
      this.ymPlaylists = await invoke<Playlist[]>('get_playlists');
    } catch {}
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
    if (!this.settings?.yandex_token) return;
    try {
      this.pinnedArtists = await invoke<Artist[]>('get_pinned_artists');
    } catch {}
  }

  openAlbum(albumId: string) {
    this.navigate('album', { albumId });
  }

  openPlaylist(pl: Playlist) {
    this.navigate('collection', { sub: 'playlists', playlist: pl });
  }

  openArtist(source: 'yandex' | 'soundcloud' | 'spotify', id: string) {
    if (!id) return;
    this.fullscreenOpen = false;
    this.stageOpen = false;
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

  async dislikeCurrentTrack() {
    if (!this.currentTrack) return;
    if (this.currentTrack.source === 'yandex') {
      try {
        await invoke('dislike_track', { trackId: this.currentTrack.id });
      } catch {}
    }
    this.showToast('Дизлайк отправлен');
    this.next();
  }

  async logoutSoundCloud() {
    await invoke('logout_soundcloud');
    this.scAccount = null;
    if (this.settings) {
      this.settings = { ...this.settings, soundcloud_oauth_token: '' };
    }
    this.showToast('Вышли из аккаунта SoundCloud');
  }

  async loginYandex() {
    try {
      await invoke('open_yandex_auth');
    } catch (e) {
      this.showToast(`Не удалось открыть окно входа: ${e}`);
    }
  }

  async logoutYandex() {
    await invoke('logout_yandex');
    this.account = null;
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

  async updateAddon(id: AddonId, patch: Record<string, any>) {
    const nextAddons: AddonsConfig = {
      ...this.addons,
      [id]: { ...this.addons[id], ...patch },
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
    await this.saveSettings(nextSettings);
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
    this.settings = next;
    this.applyVisualSettings(next);
    await invoke('save_settings', { settings: next });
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

  async refreshStats() {
    try {
      this.stats = await invoke<ListeningStats>('get_listening_stats');
    } catch {}
  }

  showToast(msg: string) {
    this.toastMsg = msg;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastMsg = null;
    }, 2800);
  }

  async playTrack(track: Track, list?: Track[], idx?: number) {
    const seq = ++this.playSeq;
    if (list) {
      this.queue = list;
      this.queueIndex = idx ?? list.findIndex((t) => t.id === track.id);
    }
    this.isLoadingTrack = true;
    this.currentTrack = track;
    this.lyrics = null;
    this.telemetry = {
      ...this.telemetry,
      position_sec: 0,
      duration_sec: track.duration_ms / 1000,
    };

    try {
      const updated = await invoke<Track>('play_track', { track });
      if (seq !== this.playSeq) return;
      this.currentTrack = updated;
      this.isPlaying = true;
      const artistName = updated.artists.map((a) => a.name).join(', ');
      invoke<LyricsData | null>('get_lyrics', {
        trackId: updated.id,
        title: updated.title,
        artist: artistName,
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
        this.next();
      } else {
        this.showToast(`Ошибка воспроизведения: ${msg}`);
      }
    } finally {
      if (seq === this.playSeq) {
        this.isLoadingTrack = false;
      }
    }
  }

  async togglePlay() {
    if (!this.currentTrack) return;
    if (this.isPlaying) {
      await invoke('audio_pause');
      this.isPlaying = false;
      this.telemetry = { ...this.telemetry, is_playing: false, bass: 0, beat_impulse: 0 };
    } else {
      await invoke('audio_resume');
      this.isPlaying = true;
    }
  }

  async seek(sec: number) {
    await invoke('audio_seek', { positionMs: Math.round(sec * 1000) });
    this.telemetry = { ...this.telemetry, position_sec: sec };
  }

  async setVolume(vol: number) {
    await invoke('audio_volume', { volume: vol });
    if (this.settings) {
      this.settings.volume = vol;
      invoke('save_settings', { settings: this.settings }).catch(() => {});
    }
  }

  async setEq(enabled: boolean, bands: number[], preset: string) {
    const clamped = bands.slice(0, 5).map((v) => Math.max(-12, Math.min(12, v)));
    await invoke('set_eq', { enabled, bands: clamped, preset });
    if (this.settings) {
      this.settings = {
        ...this.settings,
        eq_enabled: enabled,
        eq_bands: clamped,
        eq_preset: preset,
      };
    }
  }

  async setAudioQuality(quality: 'lossless' | 'high' | 'normal') {
    if (!this.settings) return;
    await this.saveSettings({ ...this.settings, audio_quality: quality });
    const label = quality === 'lossless' ? 'Lossless (FLAC)' : quality === 'high' ? 'Высокое (320 kbps)' : 'Обычное (192 kbps)';
    this.showToast(`Качество звука: ${label}`);
  }

  async downloadTrack(track: Track) {
    this.showToast(`Скачивание: ${track.title}...`);
    try {
      const path = await invoke<string>('download_track', { track });
      this.showToast(`Сохранено: ${path}`);
    } catch (e) {
      this.showToast(`Ошибка скачивания: ${e}`);
    }
  }

  next() {
    if (this.queue.length === 0) return;
    let nextIdx: number;
    if (this.shuffle) {
      nextIdx = Math.floor(Math.random() * this.queue.length);
    } else {
      nextIdx = this.queueIndex + 1;
      if (nextIdx >= this.queue.length) {
        if (this.repeat === 'all') nextIdx = 0;
        else return;
      }
    }
    this.playTrack(this.queue[nextIdx], this.queue, nextIdx);
  }

  prev() {
    if (this.queue.length === 0) return;
    if (this.telemetry.position_sec > 3) {
      this.seek(0);
      return;
    }
    const prevIdx = this.queueIndex > 0 ? this.queueIndex - 1 : this.queue.length - 1;
    this.playTrack(this.queue[prevIdx], this.queue, prevIdx);
  }

  async copyCurrentTrackName() {
    if (!this.currentTrack) return;
    const text = `${this.currentTrack.artists.map((a) => a.name).join(', ')} — ${this.currentTrack.title}`;
    await writeText(text);
    this.showToast(`Скопировано: ${text}`);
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
      this.showToast(`Обложка сохранена: ${path}`);
    } catch (e) {
      this.showToast(`Ошибка: ${e}`);
    }
  }

  async likeCurrentTrack() {
    if (!this.currentTrack) return;
    const result = await this.toggleLike(this.currentTrack);
    if (result === null) return; // account picker opened
    window.dispatchEvent(
      new CustomEvent('volna-like-burst', {
        detail: { trackId: this.currentTrack.id, liked: result },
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

  /** Linked accounts that can receive a like (Яндекс Музыка / Spotify). */
  likeServices(): { id: 'yandex' | 'spotify'; label: string }[] {
    const s = this.settings;
    const out: { id: 'yandex' | 'spotify'; label: string }[] = [];
    if (!s) return out;
    if (s.yandex_token) out.push({ id: 'yandex', label: 'Яндекс Музыка' });
    if (s.spotify_access_token || s.spotify_refresh_token || s.spotify_sp_dc) {
      out.push({ id: 'spotify', label: 'Spotify' });
    }
    return out;
  }

  /** Default destinations for the picker: saved choice, else track's own platform. */
  defaultLikeSelection(track: Track, services: { id: 'yandex' | 'spotify' }[]): ('yandex' | 'spotify')[] {
    const ids = services.map((s) => s.id);
    const saved = (this.settings?.like_destinations || '')
      .split(',')
      .map((x) => x.trim())
      .filter((x): x is 'yandex' | 'spotify' => (x === 'yandex' || x === 'spotify') && ids.includes(x as any));
    if (saved.length) return saved;
    if (track.source === 'yandex' && ids.includes('yandex')) return ['yandex'];
    if (track.source === 'spotify' && ids.includes('spotify')) return ['spotify'];
    if (track.source === 'soundcloud' && ids.includes('spotify')) return ['spotify'];
    return [...ids];
  }

  /**
   * Likes a track. When more than one account is linked, opens a mini picker
   * under the button so the user chooses where the like is duplicated.
   * Returns the new liked state, or null when the picker was opened instead.
   */
  async toggleLike(track: Track, anchor?: LikeAnchor): Promise<boolean | null> {
    const key = `${track.source}:${track.id}`;
    const was = this.likedIds.has(key);
    if (!was) {
      const svcs = this.likeServices();
      if (svcs.length > 1) {
        this.likePicker = { track, anchor: anchor ?? null };
        return null;
      }
      const targets = ['local', ...svcs.map((s) => s.id)];
      return await this.performLike(track, targets);
    }
    // Unlike: remove everywhere, no picker.
    return await this.performLike(track, undefined);
  }

  cancelLikePicker() {
    if (this.likePickBusy) return;
    this.likePicker = null;
  }

  async confirmLikePicker(selected: ('yandex' | 'spotify')[]) {
    const pk = this.likePicker;
    if (!pk || this.likePickBusy) return;
    this.likePickBusy = true;
    try {
      const targets = ['local', ...selected];
      const saved = targets.join(',');
      if (this.settings && this.settings.like_destinations !== saved) {
        this.settings = { ...this.settings, like_destinations: saved };
        invoke('save_settings', { settings: this.settings }).catch(() => {});
      }
      this.likePicker = null;
      const liked = await this.performLike(pk.track, targets);
      window.dispatchEvent(
        new CustomEvent('volna-like-burst', { detail: { trackId: pk.track.id, liked } })
      );
    } finally {
      this.likePickBusy = false;
    }
  }

  private async performLike(track: Track, targets?: string[]): Promise<boolean> {
    const key = `${track.source}:${track.id}`;
    const was = this.likedIds.has(key);
    const next = new Set(this.likedIds);
    if (was) next.delete(key);
    else next.add(key);
    this.likedIds = next;
    try {
      const synced = await invoke<boolean>('toggle_like_track', {
        track,
        liked: !was,
        targets: targets ?? null,
      });
      let msg = was ? 'Убрано из Любимых' : '♥ Добавлено в Любимые';
      if (!was && synced) {
        const svcs = this.likeServices();
        const names = (targets || [])
          .filter((t) => t !== 'local')
          .map((t) => svcs.find((s) => s.id === t)?.label)
          .filter((x): x is string => !!x);
        msg += ` → ${names.length ? names.join(' + ') : 'аккаунты'}`;
      }
      this.showToast(msg);
      return !was;
    } catch (e) {
      const rollback = new Set(this.likedIds);
      if (was) rollback.add(key);
      else rollback.delete(key);
      this.likedIds = rollback;
      this.showToast(`Ошибка лайка: ${e}`);
      return was;
    }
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
