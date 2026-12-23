import {
  ACHIEVEMENTS,
  type AchievementCategory,
  type AchievementDef,
  type AchievementRarity,
} from './achievementsCatalog';
import { notifications } from './notifications.svelte';

export { ACHIEVEMENTS, type AchievementCategory, type AchievementDef, type AchievementRarity };

const STORAGE_KEY = 'volna_achievements_v1';

interface SavedAchievements {
  unlocked: Record<string, number>;
  progress: Record<string, number>;
  counters: Record<string, number>;
  equipped: string[];
  lastTrackKey: string;
  repeatStreak: number;
  nightSeconds: number;
  morningSeconds: number;
  weekendSeconds: number;
  artistsVisited: number;
  lastTotalSeconds: number;
}

export interface CloudAchievementsPayload {
  v: 2;
  unlocked: Record<string, number>;
  progress: Record<string, number>;
  counters: Record<string, number>;
}

function loadSaved(): SavedAchievements {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const p = JSON.parse(raw);
      return {
        unlocked: p.unlocked ?? {},
        progress: p.progress ?? {},
        counters: p.counters ?? {},
        equipped: Array.isArray(p.equipped) ? p.equipped : [],
        lastTrackKey: p.lastTrackKey ?? '',
        repeatStreak: Number(p.repeatStreak) || 0,
        nightSeconds: Number(p.nightSeconds) || 0,
        morningSeconds: Number(p.morningSeconds) || 0,
        weekendSeconds: Number(p.weekendSeconds) || 0,
        artistsVisited: Number(p.artistsVisited) || 0,
        lastTotalSeconds: Number(p.lastTotalSeconds) || 0,
      };
    }
  } catch {}
  return {
    unlocked: {},
    progress: {},
    counters: {},
    equipped: [],
    lastTrackKey: '',
    repeatStreak: 0,
    nightSeconds: 0,
    morningSeconds: 0,
    weekendSeconds: 0,
    artistsVisited: 0,
    lastTotalSeconds: 0,
  };
}

class AchievementsStore {
  unlocked = $state<Record<string, number>>({});
  progress = $state<Record<string, number>>({});
  counters = $state<Record<string, number>>({});
  equipped = $state<string[]>([]);
  toastQueue = $state<AchievementDef[]>([]);
  currentToast = $derived(this.toastQueue[0] ?? null);
  muteToasts = $state(typeof localStorage !== 'undefined' && localStorage.getItem('volna_mute_ach_toasts') === '1');
  specialPopup = $state<{ icon: string; title: string; text: string } | null>(null);

  private lastTrackKey = '';
  private repeatStreak = 0;
  private nightSeconds = 0;
  private morningSeconds = 0;
  private weekendSeconds = 0;
  private artistsVisited = 0;
  private lastTotalSeconds = 0;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private syncHandler: (() => void) | null = null;
  private syncDebounce: ReturnType<typeof setTimeout> | null = null;
  private lastAchResetAt = Number(localStorage.getItem('volna_ach_reset_at') || 0);

  constructor() {
    const s = loadSaved();
    this.unlocked = s.unlocked;
    this.progress = s.progress;
    this.counters = s.counters;
    this.equipped = s.equipped;
    this.lastTrackKey = s.lastTrackKey;
    this.repeatStreak = s.repeatStreak;
    this.nightSeconds = s.nightSeconds;
    this.morningSeconds = s.morningSeconds;
    this.weekendSeconds = s.weekendSeconds;
    this.artistsVisited = s.artistsVisited || s.progress.explorer_artists || 0;
    this.lastTotalSeconds = s.lastTotalSeconds;
  }

  setCloudSyncHandler(fn: () => void) {
    this.syncHandler = fn;
  }

  private scheduleCloudSync(immediate = false) {
    if (!this.syncHandler) return;
    if (immediate) {
      if (this.syncDebounce) {
        clearTimeout(this.syncDebounce);
        this.syncDebounce = null;
      }
      this.syncHandler();
      return;
    }
    if (this.syncDebounce) return;
    this.syncDebounce = setTimeout(() => {
      this.syncDebounce = null;
      this.syncHandler?.();
    }, 4500);
  }

  private persist() {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          unlocked: this.unlocked,
          progress: this.progress,
          counters: this.counters,
          equipped: this.equipped,
          lastTrackKey: this.lastTrackKey,
          repeatStreak: this.repeatStreak,
          nightSeconds: this.nightSeconds,
          morningSeconds: this.morningSeconds,
          weekendSeconds: this.weekendSeconds,
          artistsVisited: this.artistsVisited,
          lastTotalSeconds: this.lastTotalSeconds,
        })
      );
    } catch {}
  }

  setMuteToasts(v: boolean) {
    this.muteToasts = v;
    try {
      localStorage.setItem('volna_mute_ach_toasts', v ? '1' : '0');
    } catch {}
    if (v) {
      if (this.toastTimer) {
        clearTimeout(this.toastTimer);
        this.toastTimer = null;
      }
      this.toastQueue = [];
    }
  }

  dismissToast() {
    if (this.toastTimer) {
      clearTimeout(this.toastTimer);
      this.toastTimer = null;
    }
    this.toastQueue = this.toastQueue.slice(1);
    if (this.toastQueue.length > 0) {
      this.scheduleNextToast();
    }
  }

  private enqueueToast(def: AchievementDef) {
    notifications.push({
      kind: 'achievement',
      title: `${def.icon} ${def.title}`,
      body: def.desc,
      dedupeKey: `ach:${def.id}`,
    });
    if (this.muteToasts) return;
    this.toastQueue = [...this.toastQueue, def];
    if (!this.toastTimer) {
      this.scheduleNextToast();
    }
  }

  private scheduleNextToast() {
    if (this.toastQueue.length === 0) {
      this.toastTimer = null;
      return;
    }
    this.toastTimer = setTimeout(() => {
      this.toastQueue = this.toastQueue.slice(1);
      if (this.toastQueue.length > 0) {
        this.scheduleNextToast();
      } else {
        this.toastTimer = null;
      }
    }, 4200);
  }

  setProgress(id: string, value: number) {
    const def = ACHIEVEMENTS.find((a) => a.id === id);
    if (!def) return;
    const prev = this.progress[id] ?? 0;
    const next = Math.max(prev, Math.floor(value));
    let changed = false;
    let newlyUnlocked = false;
    if (next !== prev) {
      this.progress = { ...this.progress, [id]: next };
      changed = true;
    }
    if (!this.unlocked[id] && next >= def.target) {
      this.unlocked = { ...this.unlocked, [id]: Date.now() };
      if (this.equipped.length < 3 && !this.equipped.includes(id)) {
        this.equipped = [...this.equipped, id];
      }
      this.enqueueToast(def);
      changed = true;
      newlyUnlocked = true;
    }
    if (changed) {
      this.persist();
      this.scheduleCloudSync(newlyUnlocked);
    }
  }

  private syncMetric(metric: string, value: number) {
    for (const a of ACHIEVEMENTS) {
      if (a.metric === metric) {
        this.setProgress(a.id, value);
      }
    }
  }

  private incCounter(key: string, delta = 1): number {
    const next = (this.counters[key] ?? 0) + delta;
    this.counters = { ...this.counters, [key]: next };
    this.persist();
    return next;
  }

  recordEvent(event: string, value?: number) {
    switch (event) {
      case 'volna_id_login':
        this.setProgress('volna_id_login', 1);
        break;
      case 'jam_session': {
        const n = this.incCounter('jam_sessions');
        this.setProgress('jam_first', n);
        this.setProgress('party_dj', n);
        this.setProgress('jam_king_25', n);
        this.syncMetric('jam_sessions', n);
        break;
      }
      case 'jam_host': {
        const n = this.incCounter('jam_hosts');
        this.setProgress('jam_host_1', n);
        this.setProgress('jam_host_10', n);
        break;
      }
      case 'jam_guest': {
        const n = this.incCounter('jam_guests');
        this.setProgress('jam_guest_1', n);
        this.setProgress('jam_guest_10', n);
        break;
      }
      case 'jam_members': {
        const cnt = Math.floor(value ?? 0);
        this.setProgress('jam_crowd_3', cnt);
        this.setProgress('jam_crowd_5', cnt);
        break;
      }
      case 'jam_democracy':
        this.setProgress('jam_democracy', 1);
        break;
      case 'playlist_published': {
        const n = this.incCounter('playlists_published');
        this.setProgress('community_star', n);
        this.setProgress('community_producer_5', n);
        break;
      }
      case 'playlist_liked': {
        const n = this.incCounter('playlists_liked');
        this.setProgress('community_liker_1', n);
        this.setProgress('community_liker_15', n);
        break;
      }
      case 'playlist_saved':
        this.setProgress('community_saver_1', 1);
        break;
      case 'share': {
        const n = this.incCounter('shares');
        this.setProgress('share_dealer_1', n);
        this.setProgress('share_dealer_25', n);
        break;
      }
      case 'skip': {
        const n = this.incCounter('skips');
        this.setProgress('bipolar_skips_25', n);
        this.setProgress('skip_machine_200', n);
        this.setProgress('skip_god_1000', n);
        this.syncMetric('skips', n);
        if (typeof value === 'number' && value > 0 && value < 5) {
          const fast = this.incCounter('fast_skips');
          this.setProgress('vibe_killer_10', fast);
          this.setProgress('vibe_killer_50', fast);
          this.syncMetric('fast_skips', fast);
        }
        break;
      }
      case 'pause_toggle': {
        const n = this.incCounter('pauses');
        this.setProgress('pause_master_50', n);
        this.setProgress('pause_master_300', n);
        this.syncMetric('pauses', n);
        break;
      }
      case 'volume_max': {
        const n = this.incCounter('vol_max');
        this.setProgress('neighbors_hate_1', n);
        this.setProgress('neighbors_hate_15', n);
        this.syncMetric('vol_max', n);
        break;
      }
      case 'volume_mute': {
        const n = this.incCounter('vol_mute');
        this.setProgress('mute_ninja_10', n);
        this.setProgress('mute_ninja_50', n);
        this.syncMetric('vol_mute', n);
        break;
      }
      case 'shuffle_toggle': {
        const n = this.incCounter('shuffles');
        this.setProgress('shuffle_dj_10', n);
        this.syncMetric('shuffles', n);
        break;
      }
      case 'repeat_toggle': {
        const n = this.incCounter('repeats');
        this.setProgress('repeat_lover_10', n);
        this.syncMetric('repeats', n);
        break;
      }
      case 'eq_open':
        this.setProgress('eq_wizard_1', 1);
        break;
      case 'betterinfo_open':
        this.setProgress('betterinfo_spy', 1);
        break;
      case 'copy_name': {
        const n = this.incCounter('copies');
        this.setProgress('copy_pasta_5', n);
        break;
      }
      case 'download_track': {
        const n = this.incCounter('downloads');
        this.setProgress('hoarder_dl_1', n);
        this.setProgress('hoarder_dl_20', n);
        break;
      }
      case 'download_cover':
        this.setProgress('cover_art_lover', 1);
        break;
      case 'artist_photo': {
        const n = this.incCounter('artist_photos');
        this.setProgress('photo_viewer_5', n);
        break;
      }
      case 'lyrics_open': {
        const n = this.incCounter('lyrics_opens');
        this.setProgress('lyrics_reader_1', n);
        this.setProgress('lyrics_reader_25', n);
        const hr = new Date().getHours();
        if (hr >= 0 && hr < 6) {
          this.setProgress('night_poet', 1);
        }
        break;
      }
      case 'dpi_enable':
        this.setProgress('dpi_hacker', 1);
        break;
      case 'sc_feat_open':
        this.setProgress('sc_feat_hunter', 1);
        break;
      case 'wave_start': {
        const n = this.incCounter('wave_starts');
        this.setProgress('wave_rider_1', n);
        this.setProgress('wave_rider_20', n);
        this.syncMetric('wave_starts', n);
        break;
      }
      case 'album_open': {
        const n = this.incCounter('albums_opened');
        this.setProgress('album_explorer_10', n);
        break;
      }
      case 'like_track':
        this.setProgress('first_like', 1);
        break;
      case 'fullscreen_open': {
        const n = this.incCounter('fs_opens');
        this.setProgress('fs_first', n);
        this.setProgress('fs_20', n);
        break;
      }
      case 'stage_open': {
        const n = this.incCounter('stage_opens');
        this.setProgress('stage_first', n);
        this.setProgress('stage_10', n);
        this.setProgress('stage_50', n);
        break;
      }
      case 'search': {
        const n = this.incCounter('searches');
        this.setProgress('search_detective_10', n);
        this.setProgress('search_detective_100', n);
        this.syncMetric('searches', n);
        break;
      }
      case 'zen_open':
        this.setProgress('zen_master', 1);
        break;
      case 'skin_change':
        this.setProgress('style_changer', 1);
        break;
      case 'bug_report': {
        const n = this.incCounter('bug_reports');
        this.syncMetric('bug_reports', n);
        break;
      }
      case 'ticket_message': {
        const n = this.incCounter('ticket_msgs');
        this.syncMetric('ticket_msgs', n);
        break;
      }
      case 'ticket_close': {
        const n = this.incCounter('ticket_closes');
        this.syncMetric('ticket_closes', n);
        break;
      }
      case 'jam_chat': {
        const n = this.incCounter('jam_chat');
        this.syncMetric('jam_chat', n);
        break;
      }
      case 'jam_kick': {
        const n = this.incCounter('jam_kicks');
        this.syncMetric('jam_kicks', n);
        break;
      }
      case 'jam_kicked': {
        const n = this.incCounter('jam_kicked');
        this.syncMetric('jam_kicked', n);
        break;
      }
      case 'friend_add': {
        const n = this.incCounter('friends_added');
        this.syncMetric('friends_added', n);
        break;
      }
      case 'profile_view': {
        const n = this.incCounter('profiles_viewed');
        this.syncMetric('profiles_viewed', n);
        break;
      }
      case 'troll_received': {
        const n = this.incCounter('troll_hits');
        this.syncMetric('troll_hits', n);
        break;
      }
    }
  }

  syncFromPlayer(opts: {
    totalSeconds: number;
    likedCount: number;
    platformsCount: number;
    customPlaylistsCount: number;
    isPlaying: boolean;
  }) {
    if (this.lastTotalSeconds > 0 && opts.totalSeconds > this.lastTotalSeconds && opts.isPlaying) {
      const delta = Math.min(60, opts.totalSeconds - this.lastTotalSeconds);
      const now = new Date();
      const hr = now.getHours();
      const day = now.getDay();
      if (hr >= 2 && hr < 6) {
        this.nightSeconds += delta;
      } else if (hr >= 6 && hr < 10) {
        this.morningSeconds += delta;
      }
      if (day === 0 || day === 6) {
        this.weekendSeconds += delta;
      }
    }
    if (opts.totalSeconds > this.lastTotalSeconds) {
      this.lastTotalSeconds = opts.totalSeconds;
    }

    this.setProgress('warm_up_5m', opts.totalSeconds);
    this.setProgress('first_wave', opts.totalSeconds);
    this.setProgress('meloman_10h', opts.totalSeconds);
    this.setProgress('meloman_50h', opts.totalSeconds);
    this.setProgress('meloman_100h', opts.totalSeconds);
    this.setProgress('headphones_legend', opts.totalSeconds);
    this.setProgress('ears_of_steel_500h', opts.totalSeconds);
    this.setProgress('sound_god_1000h', opts.totalSeconds);
    this.syncMetric('total_sec', opts.totalSeconds);

    this.setProgress('night_shift', this.nightSeconds);
    this.setProgress('night_owl_5h', this.nightSeconds);
    this.setProgress('night_watch', this.nightSeconds);
    this.setProgress('dead_inside_50h', this.nightSeconds);
    this.syncMetric('night_sec', this.nightSeconds);

    this.setProgress('early_bird_1h', this.morningSeconds);
    this.setProgress('coffee_vibes_10h', this.morningSeconds);
    this.syncMetric('morning_sec', this.morningSeconds);
    this.setProgress('weekend_warrior_5h', this.weekendSeconds);
    this.syncMetric('weekend_sec', this.weekendSeconds);

    this.setProgress('multiverse', opts.platformsCount);

    if (opts.likedCount >= 1) this.setProgress('first_like', 1);
    this.setProgress('collector_50', opts.likedCount);
    this.setProgress('collector_200', opts.likedCount);
    this.setProgress('collector_500', opts.likedCount);
    this.setProgress('collector_1000', opts.likedCount);
    this.setProgress('archivist_2000', opts.likedCount);
    this.setProgress('collector_5000', opts.likedCount);
    this.syncMetric('likes', opts.likedCount);

    this.setProgress('first_playlist', opts.customPlaylistsCount);
    this.setProgress('curator_playlists', opts.customPlaylistsCount);
    this.setProgress('curator_10', opts.customPlaylistsCount);

    if (opts.totalSeconds >= 540_000) {
      this.setProgress('officially_dolboeb', 30);
    }
  }

  dismissSpecialPopup() {
    this.specialPopup = null;
  }

  recordTrackPlay(
    trackKey: string,
    meta?: { source?: string; codec?: string | null; fckcensor?: boolean; title?: string; artists?: string }
  ) {
    if (!trackKey) return;
    if (trackKey === this.lastTrackKey) {
      this.repeatStreak += 1;
    } else {
      this.lastTrackKey = trackKey;
      this.repeatStreak = 1;
    }
    this.setProgress('stuck_record', this.repeatStreak);
    this.setProgress('officially_dolboeb', this.repeatStreak);
    this.setProgress('repeat_maniac_50', this.repeatStreak);
    this.syncMetric('repeat_streak', this.repeatStreak);

    const totalTracks = this.incCounter('tracks_played');
    this.setProgress('tracks_10', totalTracks);
    this.setProgress('tracks_100', totalTracks);
    this.setProgress('tracks_1000', totalTracks);
    this.syncMetric('tracks_played', totalTracks);

    if (meta?.source === 'yandex') {
      const ym = this.incCounter('ym_tracks');
      this.setProgress('ym_listener_25', ym);
      this.setProgress('ym_listener_300', ym);
    } else if (meta?.source === 'spotify') {
      const sp = this.incCounter('sp_tracks');
      this.setProgress('sp_listener_25', sp);
      this.setProgress('sp_listener_300', sp);
    } else if (meta?.source === 'soundcloud') {
      const sc = this.incCounter('sc_tracks');
      this.setProgress('sc_listener_10', sc);
      this.setProgress('sc_listener_100', sc);
      this.setProgress('sc_listener_500', sc);
    }

    if (meta?.codec?.toLowerCase().includes('flac')) {
      this.setProgress('audiophile_flac', 1);
    }
    if (meta?.fckcensor) {
      this.setProgress('fckcensor_fan', 1);
    }

    const hay = `${meta?.artists || ''} ${meta?.title || ''}`.toLowerCase();
    if (/сер[её]га\s*пират|ser(?:eg|yog)a\s*pirat/i.test(hay)) {
      const n = this.incCounter('serega_pirat');
      this.syncMetric('serega_pirat', n);
      if (n === 6) {
        this.specialPopup = {
          icon: '⚔️',
          title: 'Посвящение в рыцари!',
          text: 'Ты послушал Серёгу Пирата больше 5 раз и теперь официально посвящён в рыцари круглого долбоёба с отвратительным музыкальным вкусом!',
        };
      }
    }
    if (/(династи[яию]|dynasty)/i.test(hay) && /(madk[i1]d|мэдкид|vil+iat|виль+ят|вилиат)/i.test(hay)) {
      const n = this.incCounter('dynasty_plays');
      this.syncMetric('dynasty_plays', n);
      if (n === 6) {
        this.specialPopup = {
          icon: '🛡️',
          title: 'Посвящение в рыцари Династии!',
          text: 'Ты послушал «Династию» больше 5 раз и теперь официально посвящён в рыцари круглого долбоёба с отвратительным музыкальным вкусом!',
        };
      }
    }
  }

  recordArtistVisit() {
    this.artistsVisited += 1;
    this.setProgress('explorer_artists', this.artistsVisited);
    this.setProgress('stalker_50', this.artistsVisited);
    this.setProgress('explorer_150', this.artistsVisited);
  }

  toggleEquip(id: string) {
    if (!this.unlocked[id]) return;
    if (this.equipped.includes(id)) {
      this.equipped = this.equipped.filter((x) => x !== id);
    } else if (this.equipped.length < 3) {
      this.equipped = [...this.equipped, id];
    } else {
      this.equipped = [...this.equipped.slice(1), id];
    }
    this.setProgress('badge_flexer', this.equipped.length);
    this.persist();
    this.scheduleCloudSync(true);
  }

  setEquipped(ids: string[], syncCloud = true) {
    this.equipped = ids.filter((id) => !!this.unlocked[id]).slice(0, 3);
    this.setProgress('badge_flexer', this.equipped.length);
    this.persist();
    if (syncCloud) this.scheduleCloudSync(true);
  }

  exportCloudPayload(): CloudAchievementsPayload {
    return {
      v: 2,
      unlocked: this.unlocked,
      progress: this.progress,
      counters: this.counters,
    };
  }

  mergeFromCloud(raw: unknown, cloudEquipped?: string[], achResetAt?: number): boolean {
    if (typeof achResetAt === 'number' && achResetAt > this.lastAchResetAt) {
      this.lastAchResetAt = achResetAt;
      try { localStorage.setItem('volna_ach_reset_at', String(achResetAt)); } catch {}
      this.unlocked = {};
      this.progress = {};
      this.counters = {};
      this.equipped = [];
      this.persist();
    }
    if (!raw || typeof raw !== 'object') return false;
    const obj = raw as Record<string, unknown>;
    const remoteUnlocked: Record<string, number> =
      obj.v === 2 && obj.unlocked && typeof obj.unlocked === 'object'
        ? (obj.unlocked as Record<string, number>)
        : !('v' in obj)
          ? (obj as Record<string, number>)
          : {};
    const remoteProgress: Record<string, number> =
      obj.v === 2 && obj.progress && typeof obj.progress === 'object'
        ? (obj.progress as Record<string, number>)
        : {};
    const remoteCounters: Record<string, number> =
      obj.v === 2 && obj.counters && typeof obj.counters === 'object'
        ? (obj.counters as Record<string, number>)
        : {};

    let localHasMore = false;
    const nextUnlocked = { ...this.unlocked };
    for (const [id, ts] of Object.entries(remoteUnlocked)) {
      if (typeof ts === 'number' && ts > 0) {
        if (!nextUnlocked[id] || ts < nextUnlocked[id]) {
          nextUnlocked[id] = ts;
        }
      }
    }
    for (const id of Object.keys(this.unlocked)) {
      if (!remoteUnlocked[id]) localHasMore = true;
    }

    const nextProgress = { ...this.progress };
    for (const [id, val] of Object.entries(remoteProgress)) {
      if (typeof val === 'number' && val > (nextProgress[id] ?? 0)) {
        nextProgress[id] = Math.floor(val);
      }
    }
    for (const id of Object.keys(nextUnlocked)) {
      const def = ACHIEVEMENTS.find((a) => a.id === id);
      if (def && (nextProgress[id] ?? 0) < def.target) {
        nextProgress[id] = def.target;
      }
    }
    for (const [id, val] of Object.entries(this.progress)) {
      if (val > (remoteProgress[id] ?? 0)) localHasMore = true;
    }

    const nextCounters = { ...this.counters };
    for (const [k, val] of Object.entries(remoteCounters)) {
      if (typeof val === 'number' && val > (nextCounters[k] ?? 0)) {
        nextCounters[k] = Math.floor(val);
      }
    }
    for (const [k, val] of Object.entries(this.counters)) {
      if (val > (remoteCounters[k] ?? 0)) localHasMore = true;
    }

    this.unlocked = nextUnlocked;
    this.progress = nextProgress;
    this.counters = nextCounters;

    if (nextProgress.explorer_artists && nextProgress.explorer_artists > this.artistsVisited) {
      this.artistsVisited = nextProgress.explorer_artists;
    }
    if (this.equipped.length === 0 && Array.isArray(cloudEquipped) && cloudEquipped.length > 0) {
      this.equipped = cloudEquipped.filter((id) => !!nextUnlocked[id]).slice(0, 3);
    }

    this.persist();
    return localHasMore || (this.equipped.length > 0 && (!cloudEquipped || cloudEquipped.length === 0));
  }

  get unlockedCount(): number {
    return Object.keys(this.unlocked).length;
  }
}

export const achievements = new AchievementsStore();
