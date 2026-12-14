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
  source: 'yandex' | 'soundcloud';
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
  source: 'yandex' | 'soundcloud';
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
  source: 'yandex' | 'soundcloud';
  title: string;
  description?: string;
  track_count: number;
  cover_url?: string;
}

export interface LyricsLine {
  time_ms: number;
  text: string;
  translation?: string;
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
  mini_player_always_on_top: boolean;
  mini_player_position?: [number, number] | null;
  addons_config?: any;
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

  activeTab = $state<'wave' | 'search' | 'collection' | 'album' | 'artist'>('wave');
  collectionSubTab = $state<'overview' | 'liked_ym' | 'liked_sc' | 'playlists'>('overview');
  settingsInitialTab = $state<'addons' | 'skins' | 'accounts' | 'hotkeys' | 'updates'>('addons');
  skin = $state<
    | 'apple-dark'
    | 'apple-light'
    | 'persona-dark'
    | 'persona-light'
    | 'yandex-dark'
    | 'amoled-dark'
    | 'ocean-dark'
    | 'windows2000-dark'
  >('apple-dark');
  selectedAlbumId = $state<string | null>(null);
  selectedArtist = $state<{ source: 'yandex' | 'soundcloud'; id: string } | null>(null);
  selectedPlaylist = $state<Playlist | null>(null);
  ymPlaylists = $state<Playlist[]>([]);
  pinnedArtists = $state<Artist[]>([]);
  customPlaylists = $state<CustomPlaylist[]>([]);
  addons = $state<AddonsConfig>(mergeAddonsConfig({}));
  queueOpen = $state<boolean>(false);
  fullscreenOpen = $state<boolean>(false);
  stageOpen = $state<boolean>(false);
  zenMode = $state<boolean>(false);
  settingsOpen = $state<boolean>(false);
  betterInfoOpen = $state<boolean>(false);
  toastMsg = $state<string | null>(null);
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private playSeq = 0;
  private skinBusy = false;
  private skinApplyTimer: ReturnType<typeof setTimeout> | null = null;
  private skinFinishTimer: ReturnType<typeof setTimeout> | null = null;
  private lyricsTranslationController: AbortController | null = null;
  private lyricsTranslationCache = new Map<string, string>();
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

  private navHistory = $state<Array<{ tab: 'wave' | 'search' | 'collection' | 'album' | 'artist'; sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'playlists'; albumId?: string | null; artist?: { source: 'yandex' | 'soundcloud'; id: string } | null; playlist?: Playlist | null }>>([{ tab: 'wave' }]);
  private navIndex = $state<number>(0);

  get canGoBack(): boolean {
    return this.navIndex > 0;
  }

  get canGoForward(): boolean {
    return this.navIndex < this.navHistory.length - 1;
  }

  async init() {
    try {
      const savedSkin = localStorage.getItem('volna-pulsesync-skin') as typeof this.skin | null;
      if (
        savedSkin &&
        ['apple-dark', 'apple-light', 'persona-dark', 'persona-light', 'yandex-dark', 'amoled-dark', 'ocean-dark', 'windows2000-dark'].includes(savedSkin)
      ) {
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

    await listen<string>('audio-error', (ev) => {
      this.isPlaying = false;
      this.showToast(`Ошибка аудио: ${ev.payload}`);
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
  }

  async loginSoundCloud() {
    try {
      await invoke('open_soundcloud_auth');
    } catch (e) {
      this.showToast(`Не удалось открыть окно SoundCloud: ${e}`);
    }
  }

  navigate(
    tab: 'wave' | 'search' | 'collection' | 'album' | 'artist',
    opts?: {
      sub?: 'overview' | 'liked_ym' | 'liked_sc' | 'playlists';
      albumId?: string | null;
      artist?: { source: 'yandex' | 'soundcloud'; id: string } | null;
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

  openCollection(sub: 'overview' | 'liked_ym' | 'liked_sc' | 'playlists' = 'overview') {
    this.selectedPlaylist = null;
    this.navigate('collection', { sub, playlist: null });
  }

  openSettings(tab: 'addons' | 'skins' | 'accounts' | 'hotkeys' | 'updates' = 'addons') {
    this.settingsInitialTab = tab;
    this.settingsOpen = true;
  }

  setSkin(
    preset:
      | 'apple-dark'
      | 'apple-light'
      | 'persona-dark'
      | 'persona-light'
      | 'yandex-dark'
      | 'amoled-dark'
      | 'ocean-dark'
      | 'windows2000-dark',
    ev?: MouseEvent,
    animate = false
  ) {
    if (this.skinApplyTimer) clearTimeout(this.skinApplyTimer);
    if (this.skinFinishTimer) clearTimeout(this.skinFinishTimer);
    if (this.skinBusy) this.skinWipe = { ...this.skinWipe, active: false };
    this.skinApplyTimer = null;
    this.skinFinishTimer = null;
    this.skinBusy = false;

    const apply = () => {
      this.skin = preset;
      const [st, md] = preset.split('-');
      document.documentElement.dataset.style = st;
      document.documentElement.dataset.mode = md;
      document.documentElement.dataset.skin = preset;
      try {
        localStorage.setItem('volna-pulsesync-skin', preset);
      } catch {}
    };

    if (!animate || preset === this.skin) {
      apply();
      return;
    }

    this.skinBusy = true;
    const st: 'apple' | 'persona' = preset.startsWith('persona') ? 'persona' : 'apple';
    const bgMap = {
      'apple-dark': 'radial-gradient(circle at 30% 30%, #1b1233, #06060b 70%)',
      'apple-light': 'radial-gradient(circle at 30% 30%, #ffffff, #dde3f5 80%)',
      'persona-dark': '#0b0c12',
      'persona-light': '#f1ece1',
      'yandex-dark': 'radial-gradient(circle at 20% 20%, #321a1b, #101012 72%)',
      'amoled-dark': '#000000',
      'ocean-dark': 'radial-gradient(circle at 20% 20%, #102c3c, #070b12 72%)',
      'windows2000-dark': '#008080',
    };
    const textMap = {
      'apple-dark': '',
      'apple-light': '',
      'persona-dark': 'MIDNIGHT VELVET',
      'persona-light': 'SHIBUYA ZINE',
      'yandex-dark': 'ЯНДЕКС · НОЧНОЙ РЕЖИМ',
      'amoled-dark': 'AMOLED · TRUE BLACK',
      'ocean-dark': 'OCEAN · DEEP BLUE',
      'windows2000-dark': 'WINDOWS 2000 CLASSIC',
    };
    this.skinWipe = {
      active: true,
      style: st,
      bg: bgMap[preset],
      text: textMap[preset],
      x: ev ? ev.clientX : window.innerWidth / 2,
      y: ev ? ev.clientY : window.innerHeight / 2,
    };
    this.skinApplyTimer = setTimeout(() => {
      apply();
      this.skinApplyTimer = null;
    }, st === 'apple' ? 400 : 430);
    this.skinFinishTimer = setTimeout(() => {
      this.skinWipe = { ...this.skinWipe, active: false };
      this.skinBusy = false;
      this.skinFinishTimer = null;
    }, 1020);
  }

  async loadYmPlaylists() {
    if (!this.settings?.yandex_token) return;
    try {
      this.ymPlaylists = await invoke<Playlist[]>('get_playlists');
    } catch {}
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

  openArtist(source: 'yandex' | 'soundcloud', id: string) {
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

    const tweaked = this.addons.tweaked_ym_design;
    html.classList.toggle('tweaked-ym-design', !!tweaked?.enabled);
    html.classList.toggle('tweaked-ym-blur', !!(tweaked?.enabled && tweaked?.blurButtons));
    html.classList.toggle('tweaked-ym-desaturate', !!(tweaked?.enabled && tweaked?.desaturateArtwork));
    root.setProperty('--tweaked-control-blur', `${tweaked?.enabled ? Math.max(0, Math.min(50, Number(tweaked.controlBlur) || 0)) : 0}px`);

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
    if (id === 'lyrics_translation') await this.translateCurrentLyrics();
  }

  private async translateCurrentLyrics() {
    this.lyricsTranslationController?.abort();
    this.lyricsTranslationController = null;
    const lyrics = this.lyrics;
    if (!this.addons.lyrics_translation.enabled || !lyrics?.synced || !lyrics.lines.length) {
      if (lyrics?.lines.some((line) => line.translation)) {
        this.lyrics = {
          ...lyrics,
          lines: lyrics.lines.map(({ translation: _translation, ...line }) => line),
        };
      }
      return;
    }

    const target = String(this.addons.lyrics_translation.targetLanguage || 'ru');
    const trackId = this.currentTrack?.id;
    const playSequence = this.playSeq;
    if (!trackId) return;
    const controller = new AbortController();
    this.lyricsTranslationController = controller;
    const sourceLines = lyrics.lines.map(({ translation: _translation, ...line }) => line);
    this.lyrics = { ...lyrics, lines: sourceLines };

    let cursor = 0;
    const worker = async () => {
      while (!controller.signal.aborted) {
        const index = cursor++;
        if (index >= sourceLines.length) return;
        const text = sourceLines[index].text.trim();
        if (!text) continue;
        const cacheKey = `${target}\u0000${text}`;
        let translated = this.lyricsTranslationCache.get(cacheKey);
        if (!translated) {
          try {
            translated = await invoke<string>('translate_lyric_line', {
              text,
              targetLanguage: target,
            });
          } catch {
            await new Promise((resolve) => setTimeout(resolve, 500));
            continue;
          }
          this.lyricsTranslationCache.set(cacheKey, translated);
          if (this.lyricsTranslationCache.size > 1500) {
            const oldest = this.lyricsTranslationCache.keys().next().value;
            if (oldest) this.lyricsTranslationCache.delete(oldest);
          }
        }

        if (
          controller.signal.aborted ||
          this.playSeq !== playSequence ||
          this.currentTrack?.id !== trackId ||
          this.lyricsTranslationController !== controller
        ) return;
        const current = this.lyrics;
        if (!current?.synced || current.lines[index]?.text !== sourceLines[index].text) return;
        this.lyrics = {
          ...current,
          lines: current.lines.map((line, i) =>
            i === index ? { ...line, translation: translated } : line
          ),
        };
        await new Promise((resolve) => setTimeout(resolve, 350));
      }
    };
    await Promise.all([worker(), worker()]);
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
    this.lyricsTranslationController?.abort();
    this.lyricsTranslationController = null;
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
          if (seq === this.playSeq && this.currentTrack?.id === updated.id) {
            this.lyrics = l;
            void this.translateCurrentLyrics();
          }
        })
        .catch(() => {});
    } catch (err) {
      if (seq !== this.playSeq) return;
      const msg = String(err);
      if (msg.includes('SLOPLESS_SKIP')) {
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
    if (!this.settings?.yandex_token) return;
    try {
      const ids = await invoke<string[]>('get_liked_track_ids');
      const next = new Set<string>([...this.likedIds].filter((id) => !id.startsWith('yandex:')));
      for (const id of ids) next.add(`yandex:${id}`);
      this.likedIds = next;
    } catch {}
  }

  async toggleLike(track: Track): Promise<boolean> {
    if (track.source !== 'yandex') {
      this.showToast('Лайки SoundCloud пока только через сайт');
      return false;
    }
    const key = `yandex:${track.id}`;
    const was = this.likedIds.has(key);
    try {
      await invoke(was ? 'unlike_track' : 'like_track', { trackId: track.id });
      const next = new Set(this.likedIds);
      if (was) next.delete(key);
      else next.add(key);
      this.likedIds = next;
      this.showToast(was ? 'Убрано из Любимых' : '♥ Добавлено в Любимые');
      return !was;
    } catch (e) {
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
