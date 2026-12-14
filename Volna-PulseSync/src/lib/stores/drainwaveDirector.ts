import type { LyricsLine } from './player.svelte';

export const ANIMS = [
  'rise',
  'pop',
  'glitch',
  'stretch',
  'drop',
  'flare',
  'wave',
  'flip',
  'cinema',
  'slam',
  'wallfly',
  'whip',
  'zrush',
] as const;

export const LYR_STYLES = ['grad', 'apple', 'neon', 'chrome', 'hl'] as const;
export const OUTS = ['up', 'zoom', 'side', 'sink', 'zfront'] as const;
export const MIX_COMPS = ['top', 'stack', 'punch', 'wall', 'kinetic', 'fly3d'] as const;

const svg = (body: string) => `<svg viewBox="0 0 240 160" xmlns="http://www.w3.org/2000/svg" fill="none">${body}</svg>`;
export const FX_SVG: Record<string, { svg: string; cls: string; w: string; h: string; x: string; y: string; top0?: boolean }> = {
  fire: { svg: svg('<path d="M120 145c-34 0-55-23-47-51 5-18 20-29 22-53 20 13 27 31 25 46 12-10 18-25 16-39 29 24 48 59 33 81-10 13-27 16-49 16Z" fill="#ff5a24"/><path d="M119 143c-17-1-26-13-20-27 4-9 13-15 13-29 16 13 25 29 19 43-2 7-6 10-12 13Z" fill="#ffd166"/>'), cls: 'fx-fire', w: '240px', h: '160px', x: '50%', y: '38%' },
  ice: { svg: svg('<path d="M120 15v130M64 47l112 66M64 113l112-66M120 15l-12 17m12-17 12 17M120 145l-12-17m12 17 12-17M64 47l21 2m-21-2 8 19m100 47-21-2m21 2-8-19M64 113l8-19m-8 19 21-2m91-66-8 19m8-19-21 2" stroke="#8eeaff" stroke-width="8" stroke-linecap="round"/>'), cls: 'fx-ice', w: '190px', h: '190px', x: '50%', y: '38%' },
  bolt: { svg: svg('<path d="m137 8-77 86h48l-8 58 80-91h-49l6-53Z" fill="#ffe45e" stroke="#fff" stroke-width="4"/>'), cls: 'fx-bolt', w: '190px', h: '190px', x: '50%', y: '34%' },
  heart: { svg: svg('<path d="M120 144 37 66C-3 15 61-4 120 47 179-4 243 15 203 66l-83 78Z" fill="#ff426d" stroke="#fff" stroke-width="5"/>'), cls: 'fx-heart', w: '220px', h: '160px', x: '50%', y: '37%' },
  skull: { svg: svg('<path d="M120 15c-43 0-70 29-70 67 0 23 12 38 29 49v20h82v-20c17-11 29-26 29-49 0-38-27-67-70-67Z" fill="#eee" stroke="#222" stroke-width="7"/><circle cx="94" cy="80" r="16" fill="#222"/><circle cx="146" cy="80" r="16" fill="#222"/><path d="m120 94-11 19h22l-11-19ZM91 132v19m20-19v19m20-19v19m20-19v19" stroke="#222" stroke-width="7"/>'), cls: 'fx-skull', w: '190px', h: '175px', x: '50%', y: '34%' },
};

export const P3D: [
  number, number, number,
  number, number, number,
  number, number, number,
  number, number, number,
  'wall-l' | 'wall-r' | 'wall-u' | 'zfront',
][] = [
  [34, 20, -6, 10, 5, -3, -3, -1, 1, -260, -15, 42, 'wall-l'],
  [-34, -20, 6, -10, -5, 3, 3, 1, -1, -260, -15, 42, 'wall-r'],
  [-14, -6, 8, 26, 14, -4, -2, 0, 2, -280, -20, 38, 'wall-u'],
  [14, 6, -8, -24, -12, 4, 2, 0, -2, -280, -20, 38, 'zfront'],
  [-32, -12, 16, 12, 4, -6, -5, -2, 2, -240, -10, 46, 'wall-r'],
  [32, 12, -16, -12, -4, 6, 5, 2, -2, -240, -10, 46, 'wall-l'],
  [-16, -4, 10, 16, 6, -6, -4, 0, 3, -340, -25, 55, 'zfront'],
  [28, 12, -12, -16, -6, 6, -5, -2, 3, -260, -15, 44, 'wall-l'],
];

export const SIDES: [string, string, string][] = [
  ['-70vw', '0', '-14deg'],
  ['70vw', '0', '14deg'],
  ['0', '-70vh', '-6deg'],
  ['0', '70vh', '6deg'],
  ['-55vw', '-45vh', '-18deg'],
  ['55vw', '45vh', '18deg'],
];

export const INTROS = [
  'ЩА ЩА… ЧОТА СКАЖЕТ… ЩА',
  'ТИХО… ЩА НАЧНЁТ',
  'ДЫШИМ… ЖДЁМ… ВОТ ВОТ',
  'МИКРОФОН ГРЕЕТСЯ…',
  'ЩА БУДЕТ БАЗА',
  'ТАК ТАК… ЩА ВЫДАСТ',
];

export const KW_RULES: [string, RegExp][] = [
  ['fire', /огонь|огн|горит|горим|плам|пожар|пыла|жж[её]т|пепел|fire|burn|flame|blaze|lit\b|hell/i],
  ['ice', /л[её]д|лед|холод|мороз|снег|зима|вьюг|стуж|ice|cold|snow|frost|freez|chill/i],
  ['bolt', /молн|гром|ток\b|искр|разряд|электр|взрыв|бум|удар|thunder|lightn|bolt|shock|boom|spark/i],
  ['broken', /разбил|слом|боль|кровь|рана|шрам|предал|broken|pain|blood|scar|hurt|bleed/i],
  ['heart', /сердц|любовь|любл|душа|пульс|поцелу|heart|love|soul|kiss/i],
  ['shot', /выстрел|пул[яи]|пистол|ствол|стрел|патрон|бэнг|bang|shot|gun|bullet|trigger|kill/i],
  ['crown', /корол|цар|босс|легенд|корон|трон|импер|king|queen|boss|crown|legend|god\b/i],
  ['gold', /золот|деньг|кэш|бабл|рубл|доллар|богат|миллион|gold|cash|money|rich|diamond/i],
  ['space', /космос|зв[её]зд|луна|небо|орбит|галакт|space|star|moon|sky|galaxy|orbit/i],
  ['rain', /дожд|ливень|слёз|слез|плач|мокры|rain|tear|cry/i],
  ['smoke', /туман|дым|облак|сигарет|пелен|дымк|smoke|fog|mist|cloud|haze/i],
  ['skull', /смерт|м[её]ртв|череп|демон|дьявол|ад\b|мрак|dead|die|skull|demon|devil/i],
  ['speed', /скорост|тачк|газ\b|лечу|дрифт|гонк|быстр|мчу|fast|speed|drift|car|fly|turbo/i],
  ['time', /врем[яе]|час[ыо]|полноч|секунд|вечност|минут|time|clock|midnight|forever|hour/i],
  ['glitch', /глитч|матриц|ошибк|систем|фейк|псих|сбой|glitch|error|fake|psycho|crazy|matrix/i],
  ['eyes', /глаз|смотр|вижу|взгляд|очи|след[ия]|eyes|look|watch|see|gaze/i],
  ['music', /бит\b|бас\b|музык|громче|трек\b|саб|ритм|bass|beat|music|loud|sound|drop/i],
];

export function detectTag(w: string): string {
  const clean = String(w || '').replace(/[«»"'.,!?…:;()[\]]/g, '');
  if (clean.length < 3) return '';
  for (const [tag, re] of KW_RULES) {
    if (re.test(clean)) return tag;
  }
  return '';
}

const VOWELS = /^[аеёиоуыэюяaeiouy]+$/i;

export interface RepeatInfo {
  kind: 'word' | 'stretch' | 'stutter';
  rep: string;
  count: number;
  vowel?: boolean;
  lead?: boolean;
  run?: boolean;
}

export function parseRepeat(word: string): RepeatInfo | null {
  const w = word.replace(/^[«"'(\[]+|[»"'.,!?…:;)\]]+$/g, '');
  if (/\*/.test(w)) return null;
  const st = /([а-яёa-z])\1{2,}/i.exec(w);
  if (st && w.indexOf('-') < 0) {
    const v = /[аеёиоуыэюяaeiouy]/i.test(st[1]);
    if (v || st[0].length >= 4) {
      return { kind: 'stretch', rep: st[1], count: st[0].length - 1, vowel: true, lead: false };
    }
  }
  const parts = w.split('-');
  if (parts.length < 2 || parts.some((p) => !p)) return null;
  const lo = parts.map((p) => p.toLowerCase());
  if (lo.every((p) => p === lo[0]) && (lo[0].length >= 3 || parts.length === 2)) {
    return { kind: 'word', rep: parts[0], count: parts.length };
  }
  if (parts.length < 3) return null;
  const tail = lo.slice(1);
  if (tail.every((p) => p === tail[0]) && tail[0].length <= 3) {
    return { kind: 'stretch', rep: parts[1], count: tail.length, vowel: VOWELS.test(tail[0]), lead: false };
  }
  const head = lo.slice(0, -1);
  if (head.every((p) => p === head[0]) && head[0].length <= 3 && lo[lo.length - 1].startsWith(head[0])) {
    return { kind: 'stutter', rep: parts[0], count: head.length, vowel: VOWELS.test(head[0]), lead: true };
  }
  return null;
}

export interface DirectorLinePlan {
  comp: 'top' | 'stack' | 'punch' | 'karaoke' | 'wall' | 'kinetic' | 'fly3d';
  style: (typeof LYR_STYLES)[number];
  anim: (typeof ANIMS)[number];
  mode: 'words' | 'line';
  isChorus: boolean;
  isDrop: boolean;
  isPreDrop: boolean;
  isBuildUp: boolean;
  isCount: boolean;
  isQuestion: boolean;
  isAnswer: boolean;
  isShout: boolean;
  isWhisper: boolean;
  isOutro: boolean;
  mood: string;
}

const COUNT_RE = /\b(раз|два|три|один|погнали|поехали|one|two|three|go|ready|set)\b/i;
const WHISP_RE = /тихо|ш[её]пот|молч|сон\b|тишин|\.{3}|quiet|whisper|silence|dream|hush/i;

export function buildDirectorPlan(lines: LyricsLine[]): DirectorLinePlan[] {
  if (!lines.length) return [];
  const freq: Record<string, number> = {};
  const raw = lines.map((it) => {
    const txt = it.text || '';
    const key = txt.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
    if (key.length >= 4) freq[key] = (freq[key] || 0) + 1;
    return { txt, t: it.time_ms / 1000, key };
  });

  const plan: DirectorLinePlan[] = [];
  let prevComp = '';
  let prevChorus = false;
  let fastRun = 0;

  const fastComps: DirectorLinePlan['comp'][] = ['punch', 'kinetic', 'fly3d', 'stack'];
  const normComps: DirectorLinePlan['comp'][] = ['wall', 'kinetic', 'stack', 'fly3d', 'top'];
  const fastAnims: (typeof ANIMS)[number][] = ['whip', 'slam', 'glitch', 'zrush', 'pop'];
  const slowAnims: (typeof ANIMS)[number][] = ['cinema', 'wallfly', 'flare', 'rise', 'wave'];

  for (let i = 0; i < raw.length; i++) {
    const cur = raw[i];
    const nxt = raw[i + 1];
    const prv = raw[i - 1];
    const isChorus = cur.key.length >= 4 && (freq[cur.key] || 0) >= 2;
    const gapBefore = prv ? cur.t - prv.t : 2.5;
    const dur = nxt ? Math.max(0.4, nxt.t - cur.t) : 2.8;
    const nxtGap = nxt ? nxt.t - cur.t : 2.5;
    const isDrop = gapBefore >= 3.5 || (isChorus && !prevChorus);
    const isPreDrop = !isDrop && nxtGap >= 3.5;
    prevChorus = isChorus;
    const wcnt = cur.txt.trim().split(/\s+/).filter(Boolean).length;
    const isFast = dur < 1.35 || (wcnt <= 3 && /[!?A-ZА-ЯЁ]{2}/.test(cur.txt));
    fastRun = isFast ? fastRun + 1 : 0;
    const isBuildUp = fastRun >= 3;
    const isCount = wcnt <= 4 && COUNT_RE.test(cur.txt);
    const isQuestion = /\?\s*$/.test(cur.txt.trim());
    const isAnswer = !isQuestion && !!(prv && /\?\s*$/.test(prv.txt.trim()));
    const isShout = /!/.test(cur.txt) || /[A-ZА-ЯЁ]{4,}/.test(cur.txt);
    const isWhisper = WHISP_RE.test(cur.txt);
    const isOutro = i >= raw.length - 2 && raw.length >= 4;
    const isSlow = (dur > 3.6 || isWhisper || isPreDrop) && !isDrop;

    let mood = '';
    for (const w of cur.txt.split(/\s+/)) {
      const tg = detectTag(w);
      if (tg) {
        mood = tg;
        break;
      }
    }

    let comp: DirectorLinePlan['comp'] = 'wall';
    if (isCount) comp = 'punch';
    else if (isPreDrop || isOutro) comp = isOutro ? 'top' : 'wall';
    else if (isQuestion || isAnswer) comp = 'wall';
    else if (isBuildUp) comp = (['stack', 'kinetic', 'punch'] as const)[fastRun % 3];
    else {
      let pool = isDrop ? (['punch', 'fly3d', 'wall'] as const) : isFast ? fastComps : normComps;
      let filtered = cur.txt.length > 36 ? pool.filter((x) => x !== 'punch') : [...pool];
      if (!filtered.length) filtered = ['wall', 'top'];
      const pickPool = filtered.filter((x) => x !== prevComp);
      const list = pickPool.length ? pickPool : filtered;
      comp = list[(i + cur.txt.length) % list.length];
    }
    if (comp === 'punch' && cur.txt.length > 36) comp = 'wall';
    prevComp = comp;

    let style: DirectorLinePlan['style'] = 'grad';
    if (isPreDrop || isWhisper || isOutro) style = 'apple';
    else if (mood === 'gold' || mood === 'crown') style = 'chrome';
    else if (mood === 'bolt' || mood === 'space' || isChorus) style = i % 3 === 0 ? 'chrome' : 'neon';
    else if (isShout) style = i % 2 === 0 ? 'chrome' : 'neon';
    else if (isFast && i % 2 === 0) style = 'hl';
    else style = (['grad', 'neon', 'apple', 'chrome'] as const)[i % 4];

    const aPool = isDrop || isFast || isShout || isCount ? fastAnims : isSlow ? slowAnims : ANIMS;
    const anim =
      mood === 'bolt' || mood === 'glitch'
        ? 'glitch'
        : mood === 'shot' || isCount
          ? 'whip'
          : aPool[(i * 3 + cur.txt.length) % aPool.length];
    const mode: 'words' | 'line' = isFast || isCount ? 'line' : 'words';

    plan.push({
      comp,
      style,
      anim,
      mode,
      isChorus,
      isDrop,
      isPreDrop,
      isBuildUp,
      isCount,
      isQuestion,
      isAnswer,
      isShout,
      isWhisper,
      isOutro,
      mood,
    });
  }
  return plan;
}
