export type AddonId =
  | 'drainwave'
  | 'betterinfo'
  | 'fckcensor'
  | 'slopless'
  | 'custom_fonts'
  | 'ym_time'
  | 'cover_downloader'
  | 'track_follow'
  | 'yakubovich'
  | 'lyrics_translation'
  | 'ym_old_home'
  | 'hide_vibe_wheel'
  | 'hide_yandex_logo'
  | 'version_mover'
  | 'tweaked_ym_design'
  | 'copy_track_name'
  | 'hide_titlebar';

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
  track_follow: Record<string, any>;
  yakubovich: Record<string, any>;
  lyrics_translation: Record<string, any>;
  ym_old_home: Record<string, any>;
  hide_vibe_wheel: Record<string, any>;
  hide_yandex_logo: Record<string, any>;
  version_mover: Record<string, any>;
  tweaked_ym_design: Record<string, any>;
  copy_track_name: Record<string, any>;
  hide_titlebar: Record<string, any>;
}

export const DEFAULT_ADDONS_CONFIG: AddonsConfig = {
  drainwave: {
    enabled: true,
    vizMode: 'sub',
    speakerOutside: false,
    shockwaves: true,
    waveStyle: 'neon',
    vizOpacity: 35,
    vizSize: 100,
    pulseAlgo: 'bass',
    quake: true,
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
    stageLayout: 'sub',
    stageProgress: true,
    sceneBlur: 0,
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
    lyricsStyle: 'grad',
    lyricsOffset: 100,
    hotkeys: true,
    showButton: false,
    perfProfile: 'max',
    animationDrawing: true,
    waveResolution: 'medium',
    fpsLimit: '60',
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
  track_follow: {
    enabled: true,
    slotPaths: Array.from({ length: 12 }, () => ''),
    activeSlot: 0,
    imageSize: 32,
    offsetX: 0,
    offsetY: 0,
  },
  yakubovich: {
    enabled: true,
    playMusic: true,
    spinDuration: 5,
  },
  lyrics_translation: {
    enabled: true,
    targetLanguage: 'ru',
  },
  ym_old_home: {
    enabled: true,
    hideVibeAnimation: false,
    newHomeUiVariant: 'old',
    canvasBlur: 0,
    canvasSaturate: 1,
    canvasContrast: 1,
    canvasBrightness: 1,
    canvasScale: 120,
  },
  hide_vibe_wheel: {
    enabled: true,
    hideByDefault: true,
    showMoods: false,
  },
  hide_yandex_logo: {
    enabled: true,
    hideLogo: true,
    hideCollectionAccent: true,
  },
  version_mover: {
    enabled: true,
    hidden: false,
    position: 'center',
    bgColor: '#292933',
    opacity: 35,
  },
  tweaked_ym_design: {
    enabled: true,
    blurButtons: true,
    controlBlur: 50,
    hideWaveMetadata: false,
    desaturateArtwork: false,
  },
  copy_track_name: {
    enabled: true,
  },
  hide_titlebar: {
    enabled: true,
  },
};

export const ADDONS_META: AddonMeta[] = [
  {
    id: 'drainwave',
    name: 'DrainWave',
    version: '1.0.0',
    author: 'пападрейн',
    description:
      'Аудиовизуализация, удар сабвуфера, рескин Apple Music (macOS), брендинг и расширенная сцена с винилом, фонами и кинетическим текстом по словам.',
    tags: ['visualizer', 'bass', 'apple-music', 'lyrics', 'stage'],
    accent: '#6366f1',
    iconBg: 'linear-gradient(135deg, #2563eb, #9333ea)',
    iconLabel: 'DW',
    sections: [
      {
        num: 1,
        title: 'Визуализация',
        items: [
          { id: 'speakerOutside', name: 'Динамик вне сцены', description: 'Показывать сабвуфер и волны вне сцены', type: 'boolean' },
          { id: 'shockwaves', name: 'Ударные волны', description: 'Кольца, расходящиеся на ударах бочки', type: 'boolean' },
          {
            id: 'waveStyle',
            name: 'Вид волн',
            type: 'select',
            options: [
              { value: 'neon', label: 'Неон' },
              { value: 'classic', label: 'Классика' },
            ],
          },
          { id: 'vizOpacity', name: 'Яркость визуализации (%)', type: 'slider', min: 0, max: 100, step: 5 },
          { id: 'vizSize', name: 'Размер (%)', type: 'slider', min: 40, max: 220, step: 10 },
        ],
      },
      {
        num: 2,
        title: 'Пульсация',
        items: [
          { id: 'quake', name: 'Качать интерфейс', description: 'Интерфейс слегка увеличивается в такт', type: 'boolean' },
          { id: 'quakeNavbar', name: 'Качать и меню слева', type: 'boolean' },
          { id: 'quakeAmp', name: 'Сила (%)', type: 'slider', min: 0, max: 300, step: 10 },
          { id: 'shake', name: 'Тряска на ударах', type: 'boolean' },
          { id: 'coverPulse', name: 'Пульсация обложки в плеере', type: 'boolean' },
          { id: 'edgeFlash', name: 'Вспышка по краям', type: 'boolean' },
          { id: 'sensitivity', name: 'Чувствительность (%)', type: 'slider', min: 50, max: 200, step: 10 },
        ],
      },
      {
        num: 3,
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
        num: 4,
        title: 'Apple Music и интерфейс',
        items: [
          { id: 'appleMusicFs', name: 'Полноэкранный плеер Apple Music (macOS)', type: 'boolean' },
          { id: 'appleMusicUi', name: 'Стиль Apple Music (macOS) для интерфейса', type: 'boolean' },
        ],
      },
      {
        num: 5,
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
        num: 6,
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
          { id: 'vibeCoverSwap', name: '«Моя волна»: обложка вместо фото', type: 'boolean' },
          { id: 'progressBg', name: 'Прогресс на фоне плеера', type: 'boolean' },
          { id: 'progressOpacity', name: 'Яркость прогресса (%)', type: 'slider', min: 5, max: 80, step: 5 },
        ],
      },
      {
        num: 7,
        title: 'Эффекты фона',
        items: [
          { id: 'noise', name: 'Зерно', type: 'slider', min: 0, max: 50, step: 5 },
          { id: 'cover3d', name: '3D-наклон обложек', type: 'boolean' },
          { id: 'cover3dAmt', name: 'Сила наклона', type: 'slider', min: 2, max: 30, step: 1 },
        ],
      },
      {
        num: 8,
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
        num: 9,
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
        num: 10,
        title: 'Сцена',
        items: [
          { id: 'stageEnabled', name: 'Расширенная сцена', type: 'boolean' },
          { id: 'controls', name: 'Кнопки на обложке', type: 'boolean' },
          {
            id: 'stageLayout',
            name: 'Режим сцены',
            type: 'select',
            options: [
              { value: 'sub', label: 'Сабвуфер (классика)' },
              { value: 'minimal', label: 'Минимал (только текст)' },
              { value: 'tiktok', label: 'TikTok Edit (камера + бас-зум)' },
              { value: 'wall3d', label: '3D-Стена (перспектива)' },
              { value: 'crt', label: 'Кибер VHS / CRT (эдит)' },
            ],
          },
          { id: 'stageProgress', name: 'Полоса прогресса и время в сцене', type: 'boolean' },
        ],
      },
      {
        num: 11,
        title: 'Сцена: фон',
        items: [
          {
            id: 'stageBgSource',
            name: 'Что на фоне сцены',
            type: 'select',
            options: [
              { value: 'video', label: 'Видео трека' },
              { value: 'cover', label: 'Обложка трека' },
            ],
          },
          { id: 'sceneBlur', name: 'Размытие фона сцены', type: 'slider', min: 0, max: 40, step: 2 },
          { id: 'bgIntensity', name: 'Яркость фона (%)', type: 'slider', min: 10, max: 100, step: 5 },
        ],
      },
      {
        num: 12,
        title: 'Сцена: текст песни',
        items: [
          { id: 'lyrics', name: 'Показывать текст', type: 'boolean' },
          { id: 'extLyrics', name: 'Текст из LRCLIB / Genius', type: 'boolean' },
          { id: 'autoLyrics', name: 'Открывать текст автоматически', type: 'boolean' },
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
            name: 'Композиция текста',
            type: 'select',
            options: [
              { value: 'top', label: 'Классика (полоса сверху)' },
              { value: 'stack', label: 'Эдит-стек (лесенка)' },
              { value: 'punch', label: 'Центр-удар (по 1 слову)' },
              { value: 'karaoke', label: 'Караоке-лента (3 строки)' },
              { value: 'wall', label: '3D-Стена (улетает вперёд)' },
              { value: 'kinetic', label: 'TikTok Кинетик' },
              { value: 'fly3d', label: '3D-Коридор' },
              { value: 'mix', label: 'Микс всех композиций (авто)' },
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
          { id: 'lyricsOffset', name: 'Опережение текста (мс)', type: 'slider', min: -500, max: 500, step: 25 },
        ],
      },
      {
        num: 13,
        title: 'Управление и производительность',
        items: [
          { id: 'hotkeys', name: 'Горячие клавиши', type: 'boolean' },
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
              { value: '30', label: '30 кадров/с' },
              { value: '60', label: '60 кадров/с' },
              { value: '90', label: '90 кадров/с' },
              { value: '120', label: '120 кадров/с' },
              { value: '144', label: '144 кадра/с' },
            ],
          },
          { id: 'animationDrawing', name: 'Отрисовка анимаций', type: 'boolean' },
          {
            id: 'waveResolution',
            name: 'Разрешение волны',
            type: 'select',
            options: [
              { value: 'low', label: 'Низкое' },
              { value: 'medium', label: 'Среднее' },
              { value: 'high', label: 'Высокое' },
            ],
          },
          { id: 'debugHud', name: 'Диагностика (FPS, пульс, источник)', type: 'boolean' },
        ],
      },
    ],
  },
  {
    id: 'betterinfo',
    name: 'BetterInfo',
    version: '3.0.1',
    author: 'Hazzz895 & forea.adoxid',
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
          { id: 'trackAddedDate', name: 'Дата добавления трека', type: 'boolean' },
          { id: 'totalDuration', name: 'Количество и длительность треков', type: 'boolean' },
          { id: 'privateIcon', name: 'Иконка приватного плейлиста', type: 'boolean' },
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
    name: 'FckCensor',
    version: '2.1.2',
    author: 'Hazzz895 & forea.adoxid',
    description: 'Автоматически убирает цензуру по базе FckCensorData и позволяет делать ручные подмены названий, обложек и аудиопотоков.',
    tags: ['Info', 'Script', 'Tools'],
    accent: '#22c55e',
    iconBg: 'linear-gradient(135deg, #27272a, #09090b)',
    iconLabel: 'FCK',
    sections: [
      {
        num: 1,
        title: 'Основные',
        items: [
          { id: 'liteMode', name: 'Упрощённый режим (подменять только аудио)', type: 'boolean' },
        ],
      },
    ],
  },
  {
    id: 'slopless',
    name: 'Slopless',
    version: '1.3.0',
    author: 'slyf & alexeyfv',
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
    name: 'Custom Fonts',
    version: '1.0.0',
    author: 'PulseSync',
    description: 'Позволяет загрузить любой локальный шрифт (.ttf, .otf, .woff2) и настроить жирность и межбуквенный интервал.',
    tags: ['UI', 'Typography'],
    accent: '#a855f7',
    iconBg: 'linear-gradient(135deg, #7c3aed, #4c1d95)',
    iconLabel: 'Aa',
    sections: [],
  },
  {
    id: 'ym_time',
    name: 'YandexMusicTime',
    version: '1.0.0',
    author: 'PulseSync',
    description: 'Отслеживает время, проведённое за прослушиванием музыки за сегодня и за всё время.',
    tags: ['Stats'],
    accent: '#3b82f6',
    iconBg: 'linear-gradient(135deg, #3b82f6, #1d4ed8)',
    iconLabel: '⏱',
    sections: [],
  },
  {
    id: 'cover_downloader',
    name: 'CoverDownloader',
    version: '1.0.0',
    author: 'PulseSync',
    description: 'Добавляет кнопку скачивания обложек треков в максимальном качестве (1000×1000) в папку Загрузки.',
    tags: ['Utility'],
    accent: '#14b8a6',
    iconBg: 'linear-gradient(135deg, #14b8a6, #0f766e)',
    iconLabel: '⬇',
    sections: [],
  },
  {
    id: 'track_follow',
    name: 'TrackFollow',
    version: '1.3.2',
    author: 'Le_pexun',
    description: 'Показывает выбранное изображение или GIF на полосе прогресса. Поддерживает до 12 локальных слотов.',
    tags: ['Player', 'Animation', 'GIF'],
    accent: '#38bdf8',
    iconBg: 'linear-gradient(135deg, #0ea5e9, #1d4ed8)',
    iconLabel: 'GIF',
    sections: [],
  },
  {
    id: 'yakubovich',
    name: 'Yakubovich',
    version: '2.0.0',
    author: 'Xrisofor',
    description: 'Крутит барабан и случайно выбирает следующий трек из текущей волны.',
    tags: ['Vibe', 'Random', 'Player'],
    accent: '#f59e0b',
    iconBg: 'linear-gradient(135deg, #f59e0b, #b45309)',
    iconLabel: 'Б',
    sections: [
      {
        num: 1,
        title: 'Барабан',
        items: [
          { id: 'playMusic', name: 'Звук вращения барабана', type: 'boolean' },
          { id: 'spinDuration', name: 'Длительность вращения (сек)', type: 'slider', min: 1, max: 15, step: 1 },
        ],
      },
    ],
  },
  {
    id: 'lyrics_translation',
    name: 'Lyrics Translation',
    version: '1.2.0',
    author: 'maks1mio & forea.adoxid',
    description: 'Показывает перевод синхронных строк под оригиналом через Google Translate.',
    tags: ['Lyrics', 'Translation', 'Utility'],
    accent: '#a78bfa',
    iconBg: 'linear-gradient(135deg, #7c3aed, #2563eb)',
    iconLabel: '文',
    sections: [
      {
        num: 1,
        title: 'Перевод',
        items: [
          {
            id: 'targetLanguage',
            name: 'Язык перевода',
            description: 'Перевод синхронных строк загружается с Google Translate.',
            type: 'select',
            options: [
              { value: 'ru', label: 'Русский' }, { value: 'en', label: 'English' },
              { value: 'uk', label: 'Украинский' }, { value: 'be', label: 'Белорусский' },
              { value: 'kk', label: 'Казахский' }, { value: 'uz', label: 'Узбекский' },
              { value: 'de', label: 'Deutsch' }, { value: 'fr', label: 'Français' },
              { value: 'es', label: 'Español' }, { value: 'it', label: 'Italiano' },
              { value: 'pt', label: 'Português' }, { value: 'pl', label: 'Polski' },
              { value: 'tr', label: 'Türkçe' }, { value: 'cs', label: 'Čeština' },
              { value: 'ro', label: 'Română' }, { value: 'hu', label: 'Magyar' },
              { value: 'nl', label: 'Nederlands' }, { value: 'sv', label: 'Svenska' },
              { value: 'el', label: 'Ελληνικά' }, { value: 'ar', label: 'العربية' },
              { value: 'hi', label: 'हिन्दी' }, { value: 'ja', label: '日本語' },
              { value: 'ko', label: '한국어' }, { value: 'zh-CN', label: '简体中文' },
              { value: 'zh-TW', label: '繁體中文' }, { value: 'vi', label: 'Tiếng Việt' },
              { value: 'id', label: 'Bahasa Indonesia' }, { value: 'th', label: 'ไทย' },
            ],
          },
        ],
      },
    ],
  },
  {
    id: 'ym_old_home',
    name: 'YM Old Home UI',
    version: '1.5.2',
    author: 'desaichk & thekingoftime',
    description: 'Возвращает более спокойный классический вид страницы Моей волны и даёт настроить её анимацию.',
    tags: ['Wave', 'Classic', 'Design'],
    accent: '#eab308',
    iconBg: 'linear-gradient(135deg, #f59e0b, #b45309)',
    iconLabel: 'YM',
    sections: [
      {
        num: 1,
        title: 'Домашняя волна',
        items: [
          { id: 'newHomeUiVariant', name: 'Вид страницы', type: 'select', options: [
            { value: 'old', label: 'Классический' },
            { value: 'customWaveWheel', label: 'Альтернативный' },
            { value: 'new', label: 'Современный' },
          ] },
          { id: 'hideVibeAnimation', name: 'Скрыть анимацию волны', type: 'boolean' },
          { id: 'canvasBlur', name: 'Размытие анимации', type: 'slider', min: 0, max: 20, step: 1 },
          { id: 'canvasSaturate', name: 'Насыщенность', type: 'slider', min: 0, max: 5, step: 0.1 },
          { id: 'canvasContrast', name: 'Контраст', type: 'slider', min: 0, max: 5, step: 0.1 },
          { id: 'canvasBrightness', name: 'Яркость', type: 'slider', min: 0, max: 3, step: 0.1 },
          { id: 'canvasScale', name: 'Размер анимации (%)', type: 'slider', min: 50, max: 200, step: 5 },
        ],
      },
    ],
  },
  {
    id: 'hide_vibe_wheel',
    name: 'HideVibeWheel',
    version: '1.0.3',
    author: 'dobryjigrok & dieugh',
    description: 'Скрывает выбор настроения волны, оставляя кнопку, чтобы открыть его по необходимости.',
    tags: ['Wave', 'Minimal'],
    accent: '#818cf8',
    iconBg: 'linear-gradient(135deg, #6366f1, #3730a3)',
    iconLabel: '◉',
    sections: [{ num: 1, title: 'Настроение волны', items: [
      { id: 'hideByDefault', name: 'Скрывать варианты настроения', type: 'boolean' },
    ] }],
  },
  {
    id: 'hide_yandex_logo',
    name: 'HideYandexLogo',
    version: '1.0.4',
    author: 'dobryjigrok',
    description: 'Управляет отображением логотипа и цветного акцента в боковой панели.',
    tags: ['Branding', 'UI'],
    accent: '#94a3b8',
    iconBg: 'linear-gradient(135deg, #64748b, #334155)',
    iconLabel: '◌',
    sections: [{ num: 1, title: 'Боковая панель', items: [
      { id: 'hideLogo', name: 'Скрыть логотип Volna', type: 'boolean' },
      { id: 'hideCollectionAccent', name: 'Убрать цветной акцент коллекции', type: 'boolean' },
    ] }],
  },
  {
    id: 'version_mover',
    name: 'VersionMover',
    version: '2.0.3',
    author: 'dobryjigrok',
    description: 'Показывает номер версии в заголовке окна и настраивает его вид.',
    tags: ['UI', 'Version'],
    accent: '#64748b',
    iconBg: 'linear-gradient(135deg, #475569, #1e293b)',
    iconLabel: 'v',
    sections: [{ num: 1, title: 'Номер версии', items: [
      { id: 'hidden', name: 'Скрыть номер версии', type: 'boolean' },
      { id: 'position', name: 'Положение', type: 'select', options: [
        { value: 'top', label: 'Сверху' }, { value: 'center', label: 'По центру' }, { value: 'bottom', label: 'Снизу' },
      ] },
      { id: 'bgColor', name: 'Цвет фона', type: 'color' },
      { id: 'opacity', name: 'Прозрачность (%)', type: 'slider', min: 10, max: 100, step: 5 },
    ] }],
  },
  {
    id: 'tweaked_ym_design',
    name: 'Tweaked YM Design',
    version: '1.0.0',
    author: 'nelifs',
    description: 'Мягкое размытие элементов плеера и дополнительные правки страницы волны.',
    tags: ['Design', 'Player', 'Visual'],
    accent: '#38bdf8',
    iconBg: 'linear-gradient(135deg, #0ea5e9, #164e63)',
    iconLabel: 'T',
    sections: [{ num: 1, title: 'Правки интерфейса', items: [
      { id: 'blurButtons', name: 'Размывать фон кнопок', type: 'boolean' },
      { id: 'controlBlur', name: 'Сила размытия (px)', type: 'slider', min: 0, max: 50, step: 2 },
      { id: 'hideWaveMetadata', name: 'Скрыть служебные подписи страницы волны', type: 'boolean' },
      { id: 'desaturateArtwork', name: 'Приглушить цвета обложек', type: 'boolean' },
    ] }],
  },
  {
    id: 'copy_track_name',
    name: 'CopyTrackName',
    version: '1.0.0',
    author: 'PulseSync',
    description: 'Копирование исполнителя и названия трека по кнопке или горячей клавише (Ctrl+Shift+C).',
    tags: ['Utility'],
    accent: '#10b981',
    iconBg: 'linear-gradient(135deg, #10b981, #047857)',
    iconLabel: '📋',
    sections: [],
  },
  {
    id: 'hide_titlebar',
    name: 'Hide TitleBar Buttons',
    version: '1.0.0',
    author: 'PulseSync',
    description: 'Скрывает кнопки управления окном и показывает их только при наведении на верхний правый угол.',
    tags: ['UI'],
    accent: '#64748b',
    iconBg: 'linear-gradient(135deg, #475569, #1e293b)',
    iconLabel: '—',
    sections: [],
  },
];

export function mergeAddonsConfig(raw: any): AddonsConfig {
  const out: any = {};
  for (const key of Object.keys(DEFAULT_ADDONS_CONFIG) as AddonId[]) {
    out[key] = { ...DEFAULT_ADDONS_CONFIG[key], ...(raw?.[key] ?? {}) };
  }
  return out as AddonsConfig;
}
