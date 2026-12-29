export type StageTemplateCategory = 'kinetics' | 'poster' | 'depth' | 'ui' | 'art';

export type StageTemplateId =
  // Kinetics (7)
  | 'recoil'
  | 'stomp'
  | 'slant'
  | 'elastic'
  | 'flex'
  | 'glide'
  | 'warp'
  // Poster / Editorial (8)
  | 'broadside'
  | 'typeset'
  | 'silverType'
  | 'clippings'
  | 'highlighter'
  | 'hinge'
  | 'iris'
  | 'followFocus'
  // 3D & Depth (7)
  | 'torque'
  | 'fisheye'
  | 'fisheyeVisual'
  | 'portal'
  | 'ship'
  | 'echo'
  | 'prism'
  // UI & Media (4)
  | 'storyboard'
  | 'cutscene'
  | 'script'
  | 'arcade'
  // Art & Effects (3)
  | 'constellation'
  | 'mosaic'
  | 'scatter';

export type StageFontId = 'auto' | 'sans' | 'serif' | 'bodoni' | 'display' | 'mono';

export interface StageTemplateMeta {
  id: StageTemplateId;
  name: string;
  ruName: string;
  category: StageTemplateCategory;
  defaultFont: Exclude<StageFontId, 'auto'>;
  accentHint: string;
}

export interface StagePaletteMeta {
  id: string;
  name: string;
  text: string;
  hi: string;
  sec: string;
  ink: string;
  bg: string;
}

export interface StageFontMeta {
  id: StageFontId;
  label: string;
  stack: string;
}

export const STAGE_CATEGORY_LABELS: { id: 'all' | StageTemplateCategory | 'classic'; label: string }[] = [
  { id: 'all', label: 'Все (29)' },
  { id: 'kinetics', label: 'Кинетика' },
  { id: 'poster', label: 'Постер' },
  { id: 'depth', label: '3D' },
  { id: 'ui', label: 'UI' },
  { id: 'art', label: 'Арт' },
  { id: 'classic', label: 'Классика' },
];

export const STAGE_TEMPLATES: StageTemplateMeta[] = [
  // Kinetics (7)
  { id: 'recoil', name: 'Recoil', ruName: 'Отдача', category: 'kinetics', defaultFont: 'sans', accentHint: '#66C2FF' },
  { id: 'stomp', name: 'Stomp', ruName: 'Стомп', category: 'kinetics', defaultFont: 'display', accentHint: '#CB9DFF' },
  { id: 'slant', name: 'Slant', ruName: 'Наклон', category: 'kinetics', defaultFont: 'display', accentHint: '#00F5D4' },
  { id: 'elastic', name: 'Elastic', ruName: 'Эластик', category: 'kinetics', defaultFont: 'sans', accentHint: '#C79CFF' },
  { id: 'flex', name: 'Flex', ruName: 'Растяжка', category: 'kinetics', defaultFont: 'sans', accentHint: '#FFB52E' },
  { id: 'glide', name: 'Glide', ruName: 'Скольжение', category: 'kinetics', defaultFont: 'sans', accentHint: '#C77BFF' },
  { id: 'warp', name: 'Warp', ruName: 'Волна-варп', category: 'kinetics', defaultFont: 'sans', accentHint: '#67C4FF' },

  // Poster / Editorial (8)
  { id: 'broadside', name: 'Broadside', ruName: 'Стикер-плакат', category: 'poster', defaultFont: 'display', accentHint: '#D09CFF' },
  { id: 'typeset', name: 'Typeset', ruName: 'Тайпсет', category: 'poster', defaultFont: 'sans', accentHint: '#FFFFFF' },
  { id: 'silverType', name: 'Silver Type', ruName: 'Галерея Bodoni', category: 'poster', defaultFont: 'bodoni', accentHint: '#111114' },
  { id: 'clippings', name: 'Clippings', ruName: 'Вырезка', category: 'poster', defaultFont: 'sans', accentHint: '#C79CFF' },
  { id: 'highlighter', name: 'Highlighter', ruName: 'Книжный маркер', category: 'poster', defaultFont: 'serif', accentHint: '#D09CFF' },
  { id: 'hinge', name: 'Hinge', ruName: 'Петля', category: 'poster', defaultFont: 'display', accentHint: '#C79CFF' },
  { id: 'iris', name: 'Iris', ruName: 'Ирис', category: 'poster', defaultFont: 'sans', accentHint: '#FF9DE8' },
  { id: 'followFocus', name: 'Follow Focus', ruName: 'Фокус камеры', category: 'poster', defaultFont: 'sans', accentHint: '#FFB52E' },

  // 3D & Depth (7)
  { id: 'torque', name: 'Torque', ruName: '3D Торк', category: 'depth', defaultFont: 'display', accentHint: '#B15CFF' },
  { id: 'fisheye', name: 'Fisheye', ruName: 'Рыбий глаз', category: 'depth', defaultFont: 'sans', accentHint: '#C79CFF' },
  { id: 'fisheyeVisual', name: 'Fisheye Visual', ruName: 'Линза + Иконки', category: 'depth', defaultFont: 'sans', accentHint: '#D09CFF' },
  { id: 'portal', name: 'Portal', ruName: 'Портал-пилюля', category: 'depth', defaultFont: 'sans', accentHint: '#CB9DFF' },
  { id: 'ship', name: 'Ship', ruName: 'Плашка (3 ряда)', category: 'depth', defaultFont: 'sans', accentHint: '#D09CFF' },
  { id: 'echo', name: 'Echo', ruName: 'Контурное эхо', category: 'depth', defaultFont: 'sans', accentHint: '#66C2FF' },
  { id: 'prism', name: 'Prism', ruName: 'Хромо-призма', category: 'depth', defaultFont: 'sans', accentHint: '#00F0FF' },

  // UI & Media (4)
  { id: 'storyboard', name: 'Storyboard', ruName: 'Чат-пузыри', category: 'ui', defaultFont: 'sans', accentHint: '#9C6CFF' },
  { id: 'cutscene', name: 'Cutscene', ruName: 'Карта / Титр', category: 'ui', defaultFont: 'mono', accentHint: '#FF3B5C' },
  { id: 'script', name: 'Script', ruName: 'Сценарий', category: 'ui', defaultFont: 'sans', accentHint: '#FFA8DE' },
  { id: 'arcade', name: 'Arcade', ruName: 'Монтаж-орбита', category: 'ui', defaultFont: 'sans', accentHint: '#7E8CFF' },

  // Art & Effects (3)
  { id: 'constellation', name: 'Constellation', ruName: 'Созвездие', category: 'art', defaultFont: 'bodoni', accentHint: '#C79CFF' },
  { id: 'mosaic', name: 'Mosaic', ruName: 'Мозаика-дуга', category: 'art', defaultFont: 'sans', accentHint: '#FF7DC8' },
  { id: 'scatter', name: 'Scatter', ruName: 'Рамка-разброс', category: 'art', defaultFont: 'sans', accentHint: '#D09CFF' },
];

export const STAGE_TEMPLATE_MAP: Record<string, StageTemplateMeta> = Object.fromEntries(
  STAGE_TEMPLATES.map((t) => [t.id, t])
);

export const STAGE_TEMPLATE_IDS: StageTemplateId[] = STAGE_TEMPLATES.map((t) => t.id);

export const LEGACY_STAGE_MODES = [
  { value: 'mix', label: 'Авто-микс (классика)' },
  { value: 'wall', label: '3D-Стена' },
  { value: 'kinetic', label: 'Кинетик' },
  { value: 'fly3d', label: '3D-Коридор' },
  { value: 'stack', label: 'Эдит-стек' },
  { value: 'punch', label: 'Центр-удар' },
  { value: 'karaoke', label: 'Караоке' },
  { value: 'top', label: 'Классика (полоса)' },
] as const;

const TEMPLATE_ALIASES: Record<string, string> = {
  arcade3d: 'torque',
  editorial: 'script',
  tower3d: 'ship',
  tunnel3d: 'punch',
  swiss: 'typeset',
  rush: 'punch',
  visual: 'fisheyeVisual',
  reel: 'ship',
};

export function normalizeStageTemplate(id: string | undefined | null): string {
  const raw = (id || 'mix').trim();
  return TEMPLATE_ALIASES[raw] ?? raw;
}

export function isStageTemplateId(id: string): id is StageTemplateId {
  return id in STAGE_TEMPLATE_MAP;
}

export const STAGE_PALETTES: StagePaletteMeta[] = [
  {
    id: 'fauve',
    name: 'Фовизм',
    text: '#00C2C7',
    hi: '#3A92FF',
    sec: '#B9E22E',
    ink: '#000F28',
    bg: 'radial-gradient(circle at 20% 20%, #1d3557 0%, #091524 70%)',
  },
  {
    id: 'bauhaus',
    name: 'Баухаус',
    text: '#FF7DA0',
    hi: '#26C281',
    sec: '#FFF3DC',
    ink: '#001409',
    bg: 'radial-gradient(circle at 80% 20%, #2b2140 0%, #0d1321 72%)',
  },
  {
    id: 'memphis',
    name: 'Мемфис',
    text: '#6FC3FF',
    hi: '#C79CFF',
    sec: '#FF4FA3',
    ink: '#13062A',
    bg: 'radial-gradient(circle at 18% 75%, #2a1848 0%, #10162c 68%)',
  },
  {
    id: 'pop-art',
    name: 'Поп-арт',
    text: '#66C2FF',
    hi: '#FF2D55',
    sec: '#FFE600',
    ink: '#170427',
    bg: 'radial-gradient(circle at 75% 25%, #3c1444 0%, #130b24 72%)',
  },
  {
    id: 'risograph',
    name: 'Ризограф',
    text: '#6FE8B0',
    hi: '#FF48B0',
    sec: '#FFB511',
    ink: '#001506',
    bg: 'radial-gradient(circle at 30% 25%, #163042 0%, #0d1620 72%)',
  },
  {
    id: 'psychedelic',
    name: 'Психоделика',
    text: '#B45CFF',
    hi: '#8FE000',
    sec: '#FF2FA0',
    ink: '#170427',
    bg: 'radial-gradient(circle at 25% 25%, #46175c 0%, #140f36 68%)',
  },
  {
    id: 'synthwave',
    name: 'Синтвейв',
    text: '#00F0FF',
    hi: '#CB9DFF',
    sec: '#FF2E97',
    ink: '#170427',
    bg: 'linear-gradient(155deg, #1b0838 0%, #3d125d 52%, #0a1430 100%)',
  },
  {
    id: 'acid',
    name: 'Кислота',
    text: '#39FF6A',
    hi: '#FF3DF2',
    sec: '#FFF200',
    ink: '#091300',
    bg: 'linear-gradient(145deg, #0b1c12 0%, #261038 58%, #070b0f 100%)',
  },
  {
    id: 'barragan',
    name: 'Барраган',
    text: '#FF7A2F',
    hi: '#FF3F8E',
    sec: '#4FD6C4',
    ink: '#25000E',
    bg: 'linear-gradient(145deg, #3c1428 0%, #1b1734 62%, #0e101c 100%)',
  },
  {
    id: 'mexico-68',
    name: 'Мехико 68',
    text: '#12C4B8',
    hi: '#FFA6D0',
    sec: '#B6E63A',
    ink: '#230013',
    bg: 'linear-gradient(150deg, #123c42 0%, #2e193a 60%, #0d1220 100%)',
  },
  {
    id: 'wax-print',
    name: 'Текстиль',
    text: '#FFE75C',
    hi: '#19B85A',
    sec: '#F04A2C',
    ink: '#001505',
    bg: 'linear-gradient(145deg, #2b1812 0%, #132820 58%, #091112 100%)',
  },
  {
    id: 'dunhuang',
    name: 'Фреска',
    text: '#FFC928',
    hi: '#C8A0F8',
    sec: '#2FBF8F',
    ink: '#170427',
    bg: 'linear-gradient(150deg, #1e283b 0%, #341d36 56%, #11181c 100%)',
  },
  {
    id: 'holi',
    name: 'Холи',
    text: '#FF7DC8',
    hi: '#B04DFF',
    sec: '#FF9100',
    ink: '#170427',
    bg: 'linear-gradient(145deg, #4b1558 0%, #73203d 52%, #1a0c2c 100%)',
  },
  {
    id: 'city-pop',
    name: 'Сити-поп',
    text: '#C77BFF',
    hi: '#3FE0CB',
    sec: '#FFF0C9',
    ink: '#001410',
    bg: 'linear-gradient(160deg, #1e2c5c 0%, #4d265f 55%, #12172c 100%)',
  },
  {
    id: 'couture',
    name: 'Кутюр',
    text: '#FF5A1F',
    hi: '#FF9BD0',
    sec: '#00C27A',
    ink: '#230015',
    bg: 'linear-gradient(150deg, #2c1420 0%, #101d28 60%, #0a0c12 100%)',
  },
  {
    id: 'duotone',
    name: 'Дуотон',
    text: '#1ED760',
    hi: '#F037A5',
    sec: '#67C4FF',
    ink: '#00111E',
    bg: 'linear-gradient(145deg, #161844 0%, #3e1446 58%, #0a1420 100%)',
  },
  {
    id: 'tropical',
    name: 'Тропики',
    text: '#00B89E',
    hi: '#B77BFF',
    sec: '#F2FF70',
    ink: '#160528',
    bg: 'linear-gradient(150deg, #0b3a40 0%, #2b1d4a 58%, #091318 100%)',
  },
  {
    id: 'candy',
    name: 'Кэнди',
    text: '#5CF2DF',
    hi: '#FFA8DE',
    sec: '#FFF06A',
    ink: '#210119',
    bg: 'linear-gradient(145deg, #3e1e4e 0%, #522d5a 48%, #1e2444 100%)',
  },
  {
    id: 'neon-noir',
    name: 'Неон-нуар',
    text: '#FFB000',
    hi: '#FF3FB4',
    sec: '#9A62FF',
    ink: '#230014',
    bg: 'linear-gradient(155deg, #1c0b24 0%, #260a14 55%, #07070c 100%)',
  },
  {
    id: 'stage-light',
    name: 'Софиты',
    text: '#00CFFF',
    hi: '#E8FF3C',
    sec: '#FF4FD8',
    ink: '#0F1100',
    bg: 'linear-gradient(145deg, #0e2440 0%, #2b1038 56%, #080b14 100%)',
  },
];

export const STAGE_PALETTE_MAP: Record<string, StagePaletteMeta> = Object.fromEntries(
  STAGE_PALETTES.map((p) => [p.id, p])
);

export const STAGE_FONTS: StageFontMeta[] = [
  { id: 'auto', label: 'Авто', stack: "'SF Pro Display', 'Helvetica Neue', 'Segoe UI Variable Display', system-ui, sans-serif" },
  { id: 'sans', label: 'Sans', stack: "'SF Pro Display', 'Helvetica Neue', 'Segoe UI Variable Display', Inter, system-ui, sans-serif" },
  { id: 'serif', label: 'Serif', stack: "'New York', Georgia, 'Times New Roman', serif" },
  { id: 'bodoni', label: 'Bodoni', stack: "'Bodoni 72', 'Didot', 'New York', Georgia, serif" },
  { id: 'display', label: 'Display', stack: "'Impact', 'Arial Black', 'SF Pro Display', sans-serif" },
  { id: 'mono', label: 'Mono', stack: "'SF Mono', 'JetBrains Mono', ui-monospace, Menlo, Consolas, monospace" },
];

export const STAGE_FONT_MAP: Record<StageFontId, StageFontMeta> = Object.fromEntries(
  STAGE_FONTS.map((f) => [f.id, f])
) as Record<StageFontId, StageFontMeta>;

export function resolveStageFontStack(fontId: string | undefined, templateId: string): string {
  if (fontId && fontId !== 'auto' && fontId in STAGE_FONT_MAP) {
    return STAGE_FONT_MAP[fontId as StageFontId].stack;
  }
  const tpl = STAGE_TEMPLATE_MAP[normalizeStageTemplate(templateId)];
  const key = tpl?.defaultFont ?? 'sans';
  return STAGE_FONT_MAP[key].stack;
}
