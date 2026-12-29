import { STAGE_FONTS, STAGE_PALETTES, STAGE_TEMPLATES, LEGACY_STAGE_MODES } from './stageTemplates';

export type AddonId =
  | 'drainwave'
  | 'betterinfo'
  | 'fckcensor'
  | 'slopless'
  | 'custom_fonts'
  | 'ym_time'
  | 'cover_downloader'
  | 'copy_track_name'
  | 'hide_titlebar'
  | 'discord_rpc';

export interface AddonSettingDef {
  id: string;
  name: string;
  description?: string;
  type: 'boolean' | 'slider' | 'select' | 'color';
  min?: number;
  max?: number;
  step?: number;
  options?: { value: string; label: string }[];
}

export interface AddonSectionDef {
  num: number;
  title: string;
  items: AddonSettingDef[];
}

export interface AddonMeta {
  id: AddonId;
  name: string;
  version: string;
  author: string;
  description: string;
  tags: string[];
  accent: string;
  iconBg: string;
  iconLabel: string;
  sections: AddonSectionDef[];
}

export interface AddonsConfig {
  drainwave: Record<string, any>;
  betterinfo: Record<string, any>;
  fckcensor: Record<string, any>;
  slopless: Record<string, any>;
  custom_fonts: Record<string, any>;
  ym_time: Record<string, any>;
  cover_downloader: Record<string, any>;
  copy_track_name: Record<string, any>;
  hide_titlebar: Record<string, any>;
  discord_rpc: Record<string, any>;
}

export const DEFAULT_ADDONS_CONFIG: AddonsConfig = {
  drainwave: {
    enabled: true,
    vizMode: 'sub',
    speakerOutside: false,
    shockwaves: false,
    waveStyle: 'neon',
    vizOpacity: 35,
    vizSize: 100,
    pulseAlgo: 'bass',
    quake: false,
    quakeNavbar: false,
    quakeAmp: 100,
    shake: true,
    coverPulse: true,
    edgeFlash: true,
    sensitivity: 100,
    smoothing: 40,
    lowVolumeBoost: true,
    colorSource: 'cover',
    customColor: '#8a63b3',
    accentUi: true,
    logoAccent: true,
    vibeAnim: 'cover',
    aura: true,
    playerGlow: true,
    appleMusicFs: true,
    appleMusicUi: true,
    appBg: true,
    bgBrightness: 25,
    bgBlur: 15,
    bgSaturate: 150,
    bgPulse: true,
    parallax: true,
    parallaxAmt: 100,
    glass: true,
    glassStyle: 'liquid',
    liquidRefract: true,
    glassBlur: 18,
    glassOpacity: 45,
    radiusOn: true,
    radius: 16,
    borders: 'chameleon',
    bordersMain: true,
    bordersPlayer: true,
    vibeCoverSwap: true,
    progressBg: false,
    progressOpacity: 22,
    noise: 15,
    cover3d: true,
    cover3dAmt: 12,
    fsBgMode: 'grad',
    bgStyle: 'mesh',
    fsCoverPulse: true,
    fsLyricsPulse: 'glow',
    fsLyricsAnim: 'cinema',
    fsGlow: 'a',
    mirrorLyrics: true,
    particles: false,
    particleDensity: 50,
    particleSize: 100,
    particleSpeed: 100,
    particleOpacity: 80,
    pBlast: true,
    pBassSize: true,
    stageEnabled: true,
    controls: true,
    stageLayout: 'crt',
    stageStylePool: 'all',
    stageAutoMode: 'smart',
    stageTheme: 'adaptive',
    stageFont: 'auto',
    stageMotionBlur: true,
    stageStickers: true,
    stageGrain: true,
    stageAutoRotate: false,
    stageRotateEvery: 'smart',
    stagePinnedTemplates: [],
    liveCamera: true,
    stageProgress: true,
    sceneBlur: 4,
    bgIntensity: 85,
    stageBgSource: 'video',
    lyrics: true,
    extLyrics: true,
    autoLyrics: true,
    smartDirector: true,
    lyricsMode: 'words',
    lyricsLayout: 'mix',
    lyricsAnim: 'mix',
    lyricsSize: 100,
    ghostWord: true,
    countdown: true,
    introPhrase: true,
    censorFx: true,
    backingFx: true,
    chantFx: 'auto',
    lyricsStyle: 'apple',
    lyricsOffset: 0,
    lyricsOffsetCalibrated: true,
    vocalSync: true,
    hotkeys: true,
    showButton: false,
    perfProfile: 'max',
    fpsLimit: 'native',
    debugHud: false,
  },
  betterinfo: {
    enabled: true,
    trackNumbers: true,
    trackAddedDate: false,
    morePlaylists: true,
    savedDate: true,
    totalDuration: true,
    privateIcon: true,
    albumGenre: true,
    releaseDate: true,
    trackCount: true,
    artistDesc: true,
    likesCount: true,
    albumsCount: true,
    artistGenres: true,
    tracksCount: true,
  },
  fckcensor: {
    enabled: true,
    liteMode: false,
  },
  slopless: {
    enabled: true,
    showLabels: true,
    behavior: 'badge',
    artistThreshold: 10,
  },
  custom_fonts: {
    enabled: true,
  },
  ym_time: {
    enabled: true,
  },
  cover_downloader: {
    enabled: true,
  },
  copy_track_name: {
    enabled: true,
  },
  hide_titlebar: {
    enabled: true,
  },
  discord_rpc: {
    enabled: true,
    showButton: true,
    hideOnPause: true,
  },
};

export const ADDONS_META: AddonMeta[] = [
  {
    id: 'drainwave',
    name: 'Volna Stage & Glass',
    version: '2.0.0',
    author: 'Volna Studio',
    description:
      'Аудиовизуализация, удар сабвуфера, рескин Apple Music (macOS), брендинг и расширенная сцена с винилом, фонами и кинетическим текстом по словам.',
    tags: ['visualizer', 'bass', 'apple-music', 'lyrics', 'stage'],
    accent: '#6366f1',
    iconBg: 'linear-gradient(135deg, #2563eb, #9333ea)',
    iconLabel: 'DW',
    sections: [
      {
        num: 1,
        title: 'Пульсация и реакция на звук',
        items: [
          { id: 'shockwaves', name: 'Ударные волны', description: 'Кольца, расходящиеся на ударах бочки', type: 'boolean' },
          { id: 'quakeAmp', name: 'Сила тряски (%)', type: 'slider', min: 0, max: 300, step: 10 },
          { id: 'shake', name: 'Тряска на ударах', type: 'boolean' },
          { id: 'coverPulse', name: 'Пульсация обложки в плеере', type: 'boolean' },
          { id: 'edgeFlash', name: 'Вспышка по краям', type: 'boolean' },
        ],
      },
      {
        num: 2,
        title: 'Цвета',
        items: [
          {
            id: 'colorSource',
            name: 'Источник цвета',
            type: 'select',
            options: [
              { value: 'cover', label: 'Обложка трека' },
              { value: 'custom', label: 'Свой цвет' },
            ],
          },
          { id: 'customColor', name: 'Свой цвет', type: 'color' },
          { id: 'accentUi', name: 'Акцентные кнопки', type: 'boolean' },
          { id: 'logoAccent', name: 'Логотип в цвет обложки', type: 'boolean' },
          {
            id: 'vibeAnim',
            name: 'Анимация «Моей волны»',
            type: 'select',
            options: [
              { value: 'cover', label: 'Цвет обложки' },
              { value: 'default', label: 'Обычная' },
              { value: 'hide', label: 'Скрыть' },
            ],
          },
          { id: 'aura', name: 'Аура', description: 'Цветное свечение по углам окна', type: 'boolean' },
          { id: 'playerGlow', name: 'Свечение плеера', type: 'boolean' },
        ],
      },
      {
        num: 3,
        title: 'Фон и стекло',
        items: [
          { id: 'appBg', name: 'Обложка на фоне', description: 'Обложка текущего трека за всем интерфейсом', type: 'boolean' },
          { id: 'bgBrightness', name: 'Яркость фона (%)', type: 'slider', min: 5, max: 100, step: 5 },
          { id: 'bgBlur', name: 'Размытие фона', type: 'slider', min: 0, max: 80, step: 5 },
          { id: 'bgSaturate', name: 'Насыщенность фона (%)', type: 'slider', min: 50, max: 300, step: 10 },
          { id: 'bgPulse', name: 'Фон пульсирует', type: 'boolean' },
          { id: 'parallax', name: 'Параллакс', description: 'Фон смещается вслед за курсором', type: 'boolean' },
          { id: 'parallaxAmt', name: 'Сила параллакса (%)', type: 'slider', min: 20, max: 300, step: 10 },
          { id: 'glass', name: 'Стеклянные панели', type: 'boolean' },
          {
            id: 'glassStyle',
            name: 'Вид стекла',
            type: 'select',
            options: [
              { value: 'liquid', label: 'Liquid glass' },
              { value: 'classic', label: 'Классическое' },
              { value: 'eco', label: 'Эко (без размытия)' },
            ],
          },
          { id: 'liquidRefract', name: 'Преломление (Liquid glass)', type: 'boolean' },
          { id: 'glassBlur', name: 'Размытие стекла', type: 'slider', min: 0, max: 60, step: 2 },
          { id: 'glassOpacity', name: 'Плотность стекла (%)', type: 'slider', min: 5, max: 95, step: 5 },
        ],
      },
      {
        num: 4,
        title: 'Форма и границы',
        items: [
          { id: 'radiusOn', name: 'Своё скругление', type: 'boolean' },
          { id: 'radius', name: 'Скругление', type: 'slider', min: 0, max: 32, step: 1 },
          {
            id: 'borders',
            name: 'Границы',
            type: 'select',
            options: [
              { value: 'none', label: 'Нет' },
              { value: 'accent', label: 'Акцентные' },
              { value: 'chameleon', label: 'Хамелеон' },
              { value: 'rainbow', label: 'Радуга' },
            ],
          },
          { id: 'bordersMain', name: 'Границы у панелей', type: 'boolean' },
          { id: 'bordersPlayer', name: 'Граница у плеера', type: 'boolean' },
          { id: 'progressBg', name: 'Прогресс на фоне плеера', type: 'boolean' },
          { id: 'progressOpacity', name: 'Яркость прогресса (%)', type: 'slider', min: 5, max: 80, step: 5 },
        ],
      },
      {
        num: 5,
        title: 'Эффекты фона',
        items: [
          { id: 'noise', name: 'Зерно', type: 'slider', min: 0, max: 50, step: 5 },
          { id: 'cover3d', name: '3D-наклон обложек', type: 'boolean' },
          { id: 'cover3dAmt', name: 'Сила наклона', type: 'slider', min: 2, max: 30, step: 1 },
        ],
      },
      {
        num: 6,
        title: 'Полноэкранный плеер',
        items: [
          {
            id: 'fsBgMode',
            name: 'Фон полноэкранного плеера',
            type: 'select',
            options: [
              { value: 'grad', label: 'Градиент обложки (лёгкий)' },
              { value: 'cover', label: 'Обложка трека (размытая)' },
            ],
          },
          {
            id: 'bgStyle',
            name: 'Эффект поверх градиента',
            type: 'select',
            options: [
              { value: 'none', label: 'Только градиент (чистый)' },
              { value: 'mesh', label: 'Жидкий Apple Mesh' },
              { value: 'aurora', label: 'Северное сияние (Aurora)' },
              { value: 'pulse', label: 'Дыхание баса (Пульс)' },
              { value: 'prism', label: 'Неоновая призма (Лучи)' },
              { value: 'cinema', label: 'Кино-виньетка (Прожектор)' },
              { value: 'sunset', label: 'Ретро-закат (Горизонт)' },
            ],
          },
          { id: 'fsCoverPulse', name: 'Пульс обложки', type: 'boolean' },
          {
            id: 'fsLyricsAnim',
            name: 'Анимация переключения строк',
            type: 'select',
            options: [
              { value: 'spring', label: 'Apple Spring (пружина)' },
              { value: 'wave', label: 'Световая волна (блик)' },
              { value: 'cinema', label: 'Кино-фокус (глубина)' },
              { value: 'neon', label: 'Неон-слайд (индикатор)' },
              { value: 'clean', label: 'Плавный минимум' },
            ],
          },
          { id: 'mirrorLyrics', name: 'Зеркальный режим', description: 'Текст песни слева, обложка справа', type: 'boolean' },
        ],
      },
      {
        num: 7,
        title: 'Частицы',
        items: [
          { id: 'particles', name: 'Частицы', type: 'boolean' },
          { id: 'particleDensity', name: 'Количество', type: 'slider', min: 10, max: 120, step: 10 },
          { id: 'particleSize', name: 'Размер (%)', type: 'slider', min: 30, max: 250, step: 10 },
          { id: 'particleSpeed', name: 'Скорость (%)', type: 'slider', min: 20, max: 250, step: 10 },
          { id: 'particleOpacity', name: 'Яркость (%)', type: 'slider', min: 10, max: 100, step: 5 },
          { id: 'pBassSize', name: 'Размер под бас', type: 'boolean' },
        ],
      },
      {
        num: 8,
        title: 'Сцена',
        items: [
          { id: 'controls', name: 'Кнопки на виниле в центре', type: 'boolean' },
          {
            id: 'stageLayout',
            name: 'Режим сцены',
            type: 'select',
            options: [
              { value: 'crt', label: 'Кибер VHS / CRT' },
              { value: 'minimal', label: 'Минимал (только текст)' },
              { value: 'vinyl', label: '3D-Винил + 64-FFT спектр' },
              { value: 'visualizer', label: 'Чистый визуализатор' },
            ],
          },
          {
            id: 'stageStylePool',
            name: 'Набор стилей',
            type: 'select',
            options: [
              { value: 'classic', label: 'Только старые (Volna)' },
              { value: 'studio', label: 'Только новые 29 (Студия)' },
              { value: 'all', label: 'Все стили вместе' },
            ],
          },
          {
            id: 'stageAutoMode',
            name: 'Авторежим переключения',
            type: 'select',
            options: [
              { value: 'off', label: 'Выкл (один выбранный)' },
              { value: 'smart', label: 'Умный (под энергию строки)' },
              { value: 'pinned', label: 'Только закреплённые (пины)' },
            ],
          },
          { id: 'stageGrain', name: 'Плёночное зерно (Grain)', type: 'boolean' },
          {
            id: 'stageTheme',
            name: 'Палитра сцены',
            type: 'select',
            options: [
              { value: 'adaptive', label: 'Адаптивная (под обложку)' },
              ...STAGE_PALETTES.map((p) => ({ value: p.id, label: p.name })),
            ],
          },
          {
            id: 'stageFont',
            name: 'Шрифт сцены',
            type: 'select',
            options: STAGE_FONTS.map((f) => ({ value: f.id, label: f.label })),
          },
          {
            id: 'stageRotateEvery',
            name: 'Частота автосмены',
            type: 'select',
            options: [
              { value: 'smart', label: 'Умно по секциям песни' },
              { value: '4lines', label: 'Каждые 4 строки' },
              { value: '8lines', label: 'Каждые 8 строк' },
              { value: 'track', label: 'Каждый трек' },
            ],
          },
          { id: 'stageMotionBlur', name: 'Размытие движения (Motion Blur)', type: 'boolean' },
          { id: 'stageStickers', name: 'Контекстные стикеры и иконки к словам', type: 'boolean' },
          { id: 'liveCamera', name: 'Живая камера и световые дропы', type: 'boolean' },
          { id: 'stageProgress', name: 'Полоса прогресса и время в сцене', type: 'boolean' },
        ],
      },
      {
        num: 9,
        title: 'Сцена: фон',
        items: [
          {
            id: 'stageBgSource',
            name: 'Что на фоне сцены',
            type: 'select',
            options: [
              { value: 'video', label: 'Видео трека' },
              { value: 'cover', label: 'Обложка трека' },
              { value: 'palette', label: 'Градиент палитры' },
            ],
          },
          { id: 'sceneBlur', name: 'Размытие фона сцены', type: 'slider', min: 0, max: 40, step: 2 },
          { id: 'bgIntensity', name: 'Яркость фона (%)', type: 'slider', min: 10, max: 100, step: 5 },
        ],
      },
      {
        num: 10,
        title: 'Сцена: текст песни',
        items: [
          { id: 'lyrics', name: 'Показывать текст', type: 'boolean' },
          { id: 'autoLyrics', name: 'Открывать текст автоматически', type: 'boolean' },
          {
            id: 'vocalSync',
            name: 'Аудио-привязка слов к вокалу',
            description: 'Точная синхронизация слов по слогам, паузам и атакам вокала в FFT-спектре',
            type: 'boolean',
          },
          { id: 'smartDirector', name: 'Умный режиссёр по тексту', description: 'Анализ припевов, дропов, вопросов/ответов, криков и шёпота — автоподбор композиции, стиля и анимации слов', type: 'boolean' },
          {
            id: 'lyricsMode',
            name: 'Как появляется',
            type: 'select',
            options: [
              { value: 'words', label: 'По словам' },
              { value: 'line', label: 'Строкой' },
            ],
          },
          {
            id: 'lyricsLayout',
            name: 'Композиция текста / Шаблон',
            type: 'select',
            options: [
              ...LEGACY_STAGE_MODES.map((m) => ({ value: m.value, label: m.label })),
              ...STAGE_TEMPLATES.map((t) => ({ value: t.id, label: `${t.ruName} (${t.name})` })),
            ],
          },
          {
            id: 'lyricsAnim',
            name: 'Анимация появления слов',
            type: 'select',
            options: [
              { value: 'mix', label: 'Авто-микс (13 эффектов)' },
              { value: 'rise', label: 'Плавный подъём' },
              { value: 'pop', label: 'Пружинный поп' },
              { value: 'glitch', label: 'Глитч-срез' },
              { value: 'stretch', label: 'Растяжение' },
              { value: 'drop', label: 'Падение сверху' },
              { value: 'flare', label: 'Вспышка' },
              { value: 'wave', label: 'Волна' },
              { value: 'flip', label: '3D-переворот' },
              { value: 'cinema', label: 'Кино-трекинг' },
              { value: 'slam', label: 'Удар (Slam)' },
              { value: 'wallfly', label: 'Вылет со стены' },
              { value: 'whip', label: 'Хлыст (Whip)' },
              { value: 'zrush', label: 'Рывок из глубины' },
            ],
          },
          { id: 'lyricsSize', name: 'Размер текста (%)', type: 'slider', min: 60, max: 160, step: 10 },
          { id: 'ghostWord', name: 'Эхо слова', type: 'boolean' },
          { id: 'countdown', name: 'Отсчёт 3-2-1', type: 'boolean' },
          { id: 'introPhrase', name: 'Шуточная фраза во вступлении', type: 'boolean' },
          { id: 'censorFx', name: 'Цензура как секретный документ', type: 'boolean' },
          { id: 'backingFx', name: 'Бэк-вокал и эдлибы', type: 'boolean' },
          {
            id: 'chantFx',
            name: 'Напевы и повторы',
            type: 'select',
            options: [
              { value: 'auto', label: 'Определять сами' },
              { value: 'chant', label: 'Всегда напев' },
              { value: 'glitch', label: 'Всегда глитч' },
              { value: 'off', label: 'Выключить' },
            ],
          },
          {
            id: 'lyricsStyle',
            name: 'Стиль текста',
            type: 'select',
            options: [
              { value: 'grad', label: 'Градиент (классика)' },
              { value: 'apple', label: 'Apple Clean' },
              { value: 'neon', label: 'Неон-контур' },
              { value: 'chrome', label: 'Железное тиснение' },
              { value: 'hl', label: 'Пустые буквы (контур)' },
            ],
          },
          { id: 'lyricsOffset', name: 'Смещение синхронизации текста (мс)', type: 'slider', min: -500, max: 500, step: 10 },
        ],
      },
      {
        num: 11,
        title: 'Производительность и отладка',
        items: [
          { id: 'showButton', name: 'Кнопка «Сцена»', type: 'boolean' },
          {
            id: 'perfProfile',
            name: 'Профиль',
            type: 'select',
            options: [
              { value: 'max', label: 'Максимум' },
              { value: 'balanced', label: 'Баланс' },
              { value: 'eco', label: 'Эко' },
            ],
          },
          {
            id: 'fpsLimit',
            name: 'Частота кадров',
            type: 'select',
            options: [
              { value: 'native', label: 'Частота монитора (Авто)' },
              { value: '144', label: '144 кадров/с' },
              { value: '120', label: '120 кадров/с' },
              { value: '60', label: '60 кадров/с' },
              { value: '30', label: '30 кадров/с' },
            ],
          },
          { id: 'debugHud', name: 'Диагностика (FPS, пульс, источник)', type: 'boolean' },
        ],
      },
    ],
  },
  {
    id: 'betterinfo',
    name: 'Инспектор трека',
    version: '3.0.1',
    author: 'Volna Studio',
    description: 'Добавляет больше информации об исполнителях, плейлистах и альбомах.',
    tags: ['Utility'],
    accent: '#eab308',
    iconBg: 'linear-gradient(135deg, #facc15, #ca8a04)',
    iconLabel: 'i',
    sections: [
      {
        num: 1,
        title: 'Плейлисты',
        items: [
          { id: 'trackNumbers', name: 'Порядковый номер треков', type: 'boolean' },
          { id: 'totalDuration', name: 'Количество и длительность треков', type: 'boolean' },
        ],
      },
      {
        num: 2,
        title: 'Альбомы',
        items: [
          { id: 'albumGenre', name: 'Жанр', type: 'boolean' },
          { id: 'releaseDate', name: 'Полная дата релиза', type: 'boolean' },
          { id: 'trackCount', name: 'Количество треков', type: 'boolean' },
        ],
      },
      {
        num: 3,
        title: 'Артисты',
        items: [
          { id: 'artistDesc', name: 'Описание', type: 'boolean' },
          { id: 'likesCount', name: 'Количество лайков', type: 'boolean' },
          { id: 'albumsCount', name: 'Количество альбомов (если доступно)', type: 'boolean' },
          { id: 'artistGenres', name: 'Жанры (если доступно)', type: 'boolean' },
          { id: 'tracksCount', name: 'Количество треков (если доступно)', type: 'boolean' },
        ],
      },
    ],
  },
  {
    id: 'fckcensor',
    name: 'Восстановление каталога',
    version: '2.1.2',
    author: 'Volna Studio',
    description: 'Автоматически восстанавливает скрытые треки и альбомы из базы и позволяет делать ручные подмены названий, обложек и аудиопотоков.',
    tags: ['Info', 'Script', 'Tools'],
    accent: '#22c55e',
    iconBg: 'linear-gradient(135deg, #27272a, #09090b)',
    iconLabel: 'FCK',
    sections: [],
  },
  {
    id: 'slopless',
    name: 'ИИ-фильтр',
    version: '1.3.0',
    author: 'Volna Studio',
    description: 'Очищает медиатеку от ИИ-музыки: помечает ИИ-треки и артистов красными бейджами и умеет автоматически их пропускать или дизлайкать.',
    tags: ['tools', 'ai'],
    accent: '#ef4444',
    iconBg: 'linear-gradient(135deg, #ef4444, #991b1b)',
    iconLabel: 'AI',
    sections: [
      {
        num: 1,
        title: 'Детекция и поведение',
        items: [
          { id: 'showLabels', name: 'Показывать красные бейджи «ИИ»', type: 'boolean' },
          {
            id: 'behavior',
            name: 'Действие при ИИ-треке',
            type: 'select',
            options: [
              { value: 'badge', label: 'Только бейдж' },
              { value: 'skip', label: 'Пропускать' },
              { value: 'dislike', label: 'Дизлайкать и пропускать' },
            ],
          },
          { id: 'artistThreshold', name: 'Порог ИИ-треков артиста (%)', type: 'slider', min: 5, max: 50, step: 5 },
        ],
      },
    ],
  },
  {
    id: 'custom_fonts',
    name: 'Типографика',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Позволяет загрузить любой локальный шрифт (.ttf, .otf, .woff2) и настроить жирность и межбуквенный интервал.',
    tags: ['UI', 'Typography'],
    accent: '#a855f7',
    iconBg: 'linear-gradient(135deg, #7c3aed, #4c1d95)',
    iconLabel: 'Aa',
    sections: [],
  },
  {
    id: 'ym_time',
    name: 'Статистика прослушивания',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Отслеживает время, проведённое за прослушиванием музыки за сегодня и за всё время.',
    tags: ['Stats'],
    accent: '#3b82f6',
    iconBg: 'linear-gradient(135deg, #3b82f6, #1d4ed8)',
    iconLabel: '⏱',
    sections: [],
  },
  {
    id: 'cover_downloader',
    name: 'Сохранение обложек',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Добавляет кнопку скачивания обложек треков в максимальном качестве (1000×1000) в папку Загрузки.',
    tags: ['Utility'],
    accent: '#14b8a6',
    iconBg: 'linear-gradient(135deg, #14b8a6, #0f766e)',
    iconLabel: '⬇',
    sections: [],
  },
  {
    id: 'copy_track_name',
    name: 'Быстрое копирование',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Копирование исполнителя и названия трека по кнопке или горячей клавише (Ctrl+Shift+C).',
    tags: ['Utility'],
    accent: '#10b981',
    iconBg: 'linear-gradient(135deg, #10b981, #047857)',
    iconLabel: '📋',
    sections: [],
  },
  {
    id: 'hide_titlebar',
    name: 'Чистый заголовок',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Скрывает кнопки управления окном и показывает их только при наведении на верхний правый угол.',
    tags: ['UI'],
    accent: '#64748b',
    iconBg: 'linear-gradient(135deg, #475569, #1e293b)',
    iconLabel: '—',
    sections: [],
  },
  {
    id: 'discord_rpc',
    name: 'Discord Rich Presence',
    version: '1.0.0',
    author: 'Volna Studio',
    description: 'Показывает текущий трек, обложку, таймер и кнопку «Открыть трек» в профиле Discord («Слушает Volna»).',
    tags: ['Social', 'Discord', 'RPC'],
    accent: '#5865f2',
    iconBg: 'linear-gradient(135deg, #5865f2, #4752c4)',
    iconLabel: 'DC',
    sections: [
      {
        num: 1,
        title: 'Отображение статуса',
        items: [
          {
            id: 'showButton',
            name: 'Показывать кнопку ссылки',
            description: 'Кнопка «Открыть трек» со ссылкой на Яндекс Музыку, Spotify или SoundCloud',
            type: 'boolean',
          },
          {
            id: 'hideOnPause',
            name: 'Скрывать статус на паузе',
            description: 'Очищать активность в Discord, пока воспроизведение поставлено на паузу',
            type: 'boolean',
          },
        ],
      },
    ],
  },
];

export function mergeAddonsConfig(raw: any): AddonsConfig {
  const out: any = {};
  for (const key of Object.keys(DEFAULT_ADDONS_CONFIG) as AddonId[]) {
    out[key] = { ...DEFAULT_ADDONS_CONFIG[key], ...(raw?.[key] ?? {}) };
  }
  // Сброс старого захардкоженного сдвига +100ms на 0ms при первом обновлении до откалиброванной версии
  if (out.drainwave && !raw?.drainwave?.lyricsOffsetCalibrated) {
    if (out.drainwave.lyricsOffset === 100 || out.drainwave.lyricsOffset == null) {
      out.drainwave.lyricsOffset = 0;
    }
    out.drainwave.lyricsOffsetCalibrated = true;
  }
  return out as AddonsConfig;
}
