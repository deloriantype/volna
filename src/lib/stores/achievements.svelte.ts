export type AchievementRarity = 'common' | 'rare' | 'epic' | 'legendary';

export interface AchievementDef {
  id: string;
  title: string;
  desc: string;
  icon: string;
  rarity: AchievementRarity;
  target: number;
  badgeLabel: string;
  category: 'listening' | 'collection' | 'social' | 'fun';
}

export const ACHIEVEMENTS: AchievementDef[] = [
  {
    id: 'first_wave',
    title: 'Первая волна',
    desc: 'Наслушай 1 час музыки в Volna',
    icon: '🌊',
    rarity: 'common',
    target: 3600,
    badgeLabel: 'На волне',
    category: 'listening',
  },
  {
    id: 'meloman_50h',
    title: 'Меломан',
    desc: 'Наслушай 50 часов музыки суммарно',
    icon: '🎧',
    rarity: 'rare',
    target: 180_000,
    badgeLabel: 'Меломан',
    category: 'listening',
  },
  {
    id: 'headphones_legend',
    title: 'Легенда наушников',
    desc: 'Наслушай 250 часов музыки суммарно',
    icon: '👑',
    rarity: 'epic',
    target: 900_000,
    badgeLabel: '250ч+',
    category: 'listening',
  },
  {
    id: 'night_shift',
    title: 'Ночная смена',
    desc: 'Слушай музыку 1 час ночью (с 02:00 до 06:00)',
    icon: '🌙',
    rarity: 'common',
    target: 3600,
    badgeLabel: 'Полуночник',
    category: 'listening',
  },
  {
    id: 'night_watch',
    title: 'Ночной дозор',
    desc: 'Наслушай 20 часов ночью (с 02:00 до 06:00)',
    icon: '🦉',
    rarity: 'epic',
    target: 72_000,
    badgeLabel: 'Ночной дозор',
    category: 'listening',
  },
  {
    id: 'stuck_record',
    title: 'Пластинка заела',
    desc: 'Включи один и тот же трек 10 раз подряд',
    icon: '🔁',
    rarity: 'rare',
    target: 10,
    badgeLabel: 'На репите',
    category: 'fun',
  },
  {
    id: 'officially_dolboeb',
    title: 'Официально ты долбоёб',
    desc: 'Включи один и тот же трек 30 раз подряд или наслушай 150 часов за сессию/месяц',
    icon: '🤡',
    rarity: 'legendary',
    target: 30,
    badgeLabel: 'Долбоёб',
    category: 'fun',
  },
  {
    id: 'multiverse',
    title: 'Мультиверс',
    desc: 'Подключи сразу 3 площадки: ЯМ + Spotify + SoundCloud',
    icon: '✨',
    rarity: 'epic',
    target: 3,
    badgeLabel: 'Мультиверс',
    category: 'collection',
  },
  {
    id: 'collector_500',
    title: 'Коллекционер',
    desc: 'Собери 500 лайкнутых треков',
    icon: '💖',
    rarity: 'rare',
    target: 500,
    badgeLabel: '500♥',
    category: 'collection',
  },
  {
    id: 'archivist_2000',
    title: 'Архивариус',
    desc: 'Собери 2000 лайкнутых треков',
    icon: '🏛️',
    rarity: 'legendary',
    target: 2000,
    badgeLabel: 'Архивариус',
    category: 'collection',
  },
  {
    id: 'curator_playlists',
    title: 'Куратор',
    desc: 'Создай 3 собственных смешанных плейлиста',
    icon: '💿',
    rarity: 'common',
    target: 3,
    badgeLabel: 'Куратор',
    category: 'collection',
  },
  {
    id: 'explorer_artists',
    title: 'Исследователь',
    desc: 'Открой профили 10 разных артистов',
    icon: '🧭',
    rarity: 'common',
    target: 10,
    badgeLabel: 'Следопыт',
    category: 'collection',
  },
  {
    id: 'community_star',
    title: 'Звезда сообщества',
    desc: 'Опубликуй свой плейлист в каталог сообщества',
    icon: '🌟',
    rarity: 'rare',
    target: 1,
    badgeLabel: 'Автор',
    category: 'social',
  },
  {
    id: 'party_dj',
    title: 'Диджей на вписке',
    desc: 'Проведи 5 совместных Jam-сессий с друзьями',
    icon: '🎛️',
    rarity: 'epic',
    target: 5,
    badgeLabel: 'Jam DJ',
    category: 'social',
  },
];

const STORAGE_KEY = 'volna_achievements_v1';

interface SavedAchievements {
  unlocked: Record<string, number>;
  progress: Record<string, number>;
  equipped: string[];
  lastTrackKey: string;
  repeatStreak: number;
  nightSeconds: number;
  artistsVisited: number;
  lastTotalSeconds: number;
}

function loadSaved(): SavedAchievements {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const p = JSON.parse(raw);
      return {
        unlocked: p.unlocked ?? {},
        progress: p.progress ?? {},
        equipped: Array.isArray(p.equipped) ? p.equipped : [],
        lastTrackKey: p.lastTrackKey ?? '',
        repeatStreak: Number(p.repeatStreak) || 0,
        nightSeconds: Number(p.nightSeconds) || 0,
        artistsVisited: Number(p.artistsVisited) || 0,
        lastTotalSeconds: Number(p.lastTotalSeconds) || 0,
      };
    }
  } catch {}
  return {
    unlocked: {},
    progress: {},
    equipped: [],
    lastTrackKey: '',
    repeatStreak: 0,
    nightSeconds: 0,
    artistsVisited: 0,
    lastTotalSeconds: 0,
  };
}

class AchievementsStore {
  unlocked = $state<Record<string, number>>({});
  progress = $state<Record<string, number>>({});
  equipped = $state<string[]>([]);
  toastQueue = $state<AchievementDef[]>([]);
  currentToast = $derived(this.toastQueue[0] ?? null);

  private lastTrackKey = '';
  private repeatStreak = 0;
  private nightSeconds = 0;
  private artistsVisited = 0;
  private lastTotalSeconds = 0;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    const s = loadSaved();
    this.unlocked = s.unlocked;
    this.progress = s.progress;
    this.equipped = s.equipped;
    this.lastTrackKey = s.lastTrackKey;
    this.repeatStreak = s.repeatStreak;
    this.nightSeconds = s.nightSeconds;
    this.artistsVisited = s.artistsVisited;
    this.lastTotalSeconds = s.lastTotalSeconds;
  }

  private persist() {
    try {
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          unlocked: this.unlocked,
          progress: this.progress,
          equipped: this.equipped,
          lastTrackKey: this.lastTrackKey,
          repeatStreak: this.repeatStreak,
          nightSeconds: this.nightSeconds,
          artistsVisited: this.artistsVisited,
          lastTotalSeconds: this.lastTotalSeconds,
        })
      );
    } catch {}
  }

  private enqueueToast(def: AchievementDef) {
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
    if (next !== prev) {
      this.progress = { ...this.progress, [id]: next };
    }
    if (!this.unlocked[id] && next >= def.target) {
      this.unlocked = { ...this.unlocked, [id]: Date.now() };
      if (this.equipped.length < 3 && !this.equipped.includes(id)) {
        this.equipped = [...this.equipped, id];
      }
      this.enqueueToast(def);
    }
    this.persist();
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
      const hr = new Date().getHours();
      if (hr >= 2 && hr < 6) {
        this.nightSeconds += delta;
      }
    }
    if (opts.totalSeconds > this.lastTotalSeconds) {
      this.lastTotalSeconds = opts.totalSeconds;
    }

    this.setProgress('first_wave', opts.totalSeconds);
    this.setProgress('meloman_50h', opts.totalSeconds);
    this.setProgress('headphones_legend', opts.totalSeconds);
    this.setProgress('night_shift', this.nightSeconds);
    this.setProgress('night_watch', this.nightSeconds);
    this.setProgress('multiverse', opts.platformsCount);
    this.setProgress('collector_500', opts.likedCount);
    this.setProgress('archivist_2000', opts.likedCount);
    this.setProgress('curator_playlists', opts.customPlaylistsCount);
    if (opts.totalSeconds >= 540_000) {
      this.setProgress('officially_dolboeb', 30);
    }
  }

  recordTrackPlay(trackKey: string) {
    if (!trackKey) return;
    if (trackKey === this.lastTrackKey) {
      this.repeatStreak += 1;
    } else {
      this.lastTrackKey = trackKey;
      this.repeatStreak = 1;
    }
    this.setProgress('stuck_record', this.repeatStreak);
    this.setProgress('officially_dolboeb', this.repeatStreak);
    this.persist();
  }

  recordArtistVisit() {
    this.artistsVisited += 1;
    this.setProgress('explorer_artists', this.artistsVisited);
    this.persist();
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
    this.persist();
  }

  get unlockedCount(): number {
    return Object.keys(this.unlocked).length;
  }
}

export const achievements = new AchievementsStore();
