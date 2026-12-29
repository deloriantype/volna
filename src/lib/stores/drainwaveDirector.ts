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
export const CLASSIC_STAGE_IDS = new Set<string>(MIX_COMPS);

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
  ['fire', /(^|\s)(огонь|огн|горит|горим|плам|пожар|fire|burn|flame|lit\b)/i],
  ['ice', /(^|\s)(л[её]д|холод|мороз|снег|зима|ice|cold|snow|frost)/i],
  ['bolt', /(^|\s)(молн|гром|искр|взрыв|бум|удар|thunder|lightn|bolt|shock|boom)/i],
  ['broken', /(^|\s)(разбил|слом|боль|кровь|рана|шрам|broken|pain|blood|scar|hurt)/i],
  ['heart', /(^|\s)(сердц|любов|любл|душа|поцелу|heart|love|soul|kiss)/i],
  ['shot', /(^|\s)(выстрел|пул[яи]|пистол|ствол|стрел|бэнг|bang|shot|gun|bullet|trigger)/i],
  ['crown', /(^|\s)(корол|цар|босс|легенд|корон|чемпион|king|queen|boss|crown|legend)/i],
  ['gold', /(^|\s)(золот|деньг|кэш|доллар|миллион|gold|cash|money|rich|diamond)/i],
  ['space', /(^|\s)(космос|зв[её]зд|луна|небо|орбит|space|star|moon|sky|galaxy)/i],
  ['rain', /(^|\s)(дожд|ливень|слёз|слез|плач|rain|tear|cry)/i],
  ['smoke', /(^|\s)(туман|дым|облак|сигарет|smoke|fog|mist|cloud)/i],
  ['skull', /(^|\s)(смерт|м[её]ртв|череп|демон|дьявол|dead|die|skull|demon|devil)/i],
  ['speed', /(^|\s)(скорост|тачк|дрифт|гонк|быстр|fast|speed|drift|car|turbo)/i],
  ['time', /(^|\s)(врем[яе]|полноч|секунд|вечност|time|clock|midnight|forever)/i],
  ['glitch', /(^|\s)(глитч|матриц|ошибк|фейк|псих|сбой|glitch|error|fake|psycho)/i],
  ['eyes', /(^|\s)(глаз|смотр|вижу|взгляд|eyes|look|watch|gaze)/i],
  ['music', /(^|\s)(бит\b|бас\b|музык|трек\b|ритм|bass|beat|music|loud|drop)/i],
];

export function detectTag(w: string): string {
  const clean = String(w || '').replace(/[«»"'.,!?…:;()[\]]/g, '').trim();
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

export type SectionKind = 'intro' | 'verse' | 'build' | 'drop' | 'chorus' | 'dialogue' | 'bridge' | 'outro';

export interface DirectorLinePlan {
  comp: string;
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
  wordsPerSec: number;
  hasQuoteOrDialog: boolean;
  sectionId: number;
  sectionKind: SectionKind;
  shouldSwitchSection: boolean;
}

const COUNT_RE = /\b(раз|два|три|один|погнали|поехали|one|two|three|go|ready|set)\b/i;
const WHISP_RE = /тихо|ш[её]пот|молч|сон\b|тишин|\.{3}|quiet|whisper|silence|dream|hush/i;
const DIALOG_RE = /[«»""—]|^\s*[-–]|\?\s*$/;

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
  let prevShout = false;
  let prevWps = 1.8;
  let prevSectionKind: SectionKind = 'intro';
  let sectionId = 0;
  let linesInSection = 0;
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
    const dur = nxt ? Math.max(0.55, Math.min(9.0, nxt.t - cur.t)) : 2.8;
    const nxtGap = nxt ? nxt.t - cur.t : 2.5;
    const isDrop = gapBefore >= 3.6 || (isChorus && !prevChorus);
    const isPreDrop = !isDrop && nxtGap >= 3.6;
    prevChorus = isChorus;

    const wcnt = cur.txt.trim().split(/\s+/).filter(Boolean).length;
    const wordsPerSec = wcnt / Math.max(0.55, dur);
    const isFast = dur < 1.35 || wordsPerSec >= 2.85 || (wcnt <= 3 && /[!?A-ZА-ЯЁ]{2}/.test(cur.txt));
    fastRun = isFast ? fastRun + 1 : 0;
    const isBuildUp = fastRun >= 3;
    const isCount = wcnt <= 4 && COUNT_RE.test(cur.txt);
    const isQuestion = /\?\s*$/.test(cur.txt.trim());
    const isAnswer = !isQuestion && !!(prv && /\?\s*$/.test(prv.txt.trim()));
    const hasQuoteOrDialog = DIALOG_RE.test(cur.txt) || isQuestion || isAnswer;
    const isShout = /!/.test(cur.txt) || /[A-ZА-ЯЁ]{4,}/.test(cur.txt);
    const isWhisper = WHISP_RE.test(cur.txt);
    const isOutro = i >= raw.length - 2 && raw.length >= 4;
    const isSlow = (dur > 3.5 || isWhisper || isPreDrop) && !isDrop;
    const wpsJump = Math.abs(wordsPerSec - prevWps) >= 1.35;
    const shoutEnter = isShout && !prevShout;
    const pauseCut = gapBefore >= 2.2;

    let sectionKind: SectionKind = 'verse';
    if (i === 0 && raw.length >= 6) sectionKind = 'intro';
    else if (isOutro) sectionKind = 'outro';
    else if (isDrop || isCount) sectionKind = 'drop';
    else if (isChorus) sectionKind = 'chorus';
    else if (isBuildUp) sectionKind = 'build';
    else if (hasQuoteOrDialog) sectionKind = 'dialogue';
    else if (isWhisper || isPreDrop) sectionKind = 'bridge';

    // Mega-smart variable phrasing (1 to 7 lines, never mechanical fixed counts)
    const shouldSwitchSection =
      i === 0 ||
      isDrop ||
      isCount ||
      shoutEnter ||
      pauseCut ||
      (wpsJump && linesInSection >= 1) ||
      (sectionKind !== prevSectionKind && linesInSection >= 2) ||
      linesInSection >= (sectionKind === 'verse' ? 6 : 4);

    if (shouldSwitchSection) {
      if (i > 0) sectionId++;
      linesInSection = 1;
    } else {
      linesInSection++;
    }
    prevSectionKind = sectionKind;
    prevShout = isShout;
    prevWps = wordsPerSec;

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
      wordsPerSec,
      hasQuoteOrDialog,
      sectionId,
      sectionKind,
      shouldSwitchSection,
    });
  }
  return plan;
}

const CLASSIC_POOL = ['wall', 'fly3d', 'punch', 'kinetic', 'stack', 'top'] as const;

export function pickSmartStudioTemplate(
  plan: DirectorLinePlan | null,
  lineText: string,
  lineIdx: number,
  pool: 'classic' | 'studio' | 'all',
  lastId: string,
  hasContextualIcon: boolean,
  pinned: string[],
  recentIds: string[] = []
): string {
  if (pool === 'classic') {
    const avoid = new Set(recentIds.slice(-3));
    if (lastId) avoid.add(lastId);
    let cand: string[];
    if (plan?.isDrop || plan?.isCount) cand = ['punch', 'fly3d', 'wall'];
    else if (plan?.isBuildUp || (plan?.wordsPerSec ?? 0) >= 2.8) cand = ['kinetic', 'stack', 'punch'];
    else if (plan?.isWhisper || plan?.isOutro) cand = ['top', 'wall'];
    else cand = [...CLASSIC_POOL];
    const avail = cand.filter((x) => !avoid.has(x));
    const list = avail.length ? avail : cand.filter((x) => x !== lastId);
    return (list.length ? list : [...CLASSIC_POOL])[Math.abs(lineIdx + lineText.length) % Math.max(1, list.length || CLASSIC_POOL.length)];
  }

  if (pinned.length > 0) {
    const avoid = new Set(recentIds.slice(-Math.min(2, pinned.length - 1)));
    if (lastId && pinned.length > 1) avoid.add(lastId);
    const avail = pinned.filter((x) => !avoid.has(x));
    const list = avail.length ? avail : pinned;
    return list[Math.abs(lineIdx) % list.length];
  }

  const wordCount = lineText.trim().split(/\s+/).filter(Boolean).length;
  const wps = plan?.wordsPerSec ?? 1.8;

  // Cadence balancer: when pool === 'all', keep Classic styles appearing ~40% of the time in harmony with Studio styles
  const classicSet = new Set<string>(CLASSIC_POOL);
  const lastTwoWereStudio =
    pool === 'all' &&
    recentIds.length >= 2 &&
    !classicSet.has(recentIds[recentIds.length - 1]) &&
    !classicSet.has(recentIds[recentIds.length - 2]);

  if (lastTwoWereStudio) {
    let clsCand: string[];
    if (plan?.isDrop || plan?.isCount) clsCand = ['punch', 'fly3d', 'wall'];
    else if (wps >= 2.8 || plan?.isBuildUp) clsCand = ['kinetic', 'stack', 'punch'];
    else if (plan?.isWhisper || plan?.isOutro) clsCand = ['top', 'wall'];
    else clsCand = [...CLASSIC_POOL];
    const availCls = clsCand.filter((x) => x !== lastId && !recentIds.slice(-3).includes(x));
    const listCls = availCls.length ? availCls : clsCand.filter((x) => x !== lastId);
    return (listCls.length ? listCls : [...CLASSIC_POOL])[Math.abs(lineIdx * 3 + lineText.length) % (listCls.length || CLASSIC_POOL.length)];
  }

  let candidates: string[];
  if (plan?.isDrop || plan?.isCount || (plan?.isShout && wps > 2.2)) {
    candidates =
      pool === 'all'
        ? ['punch', 'fly3d', 'wall', 'stomp', 'broadside', 'silverType', 'recoil', 'hinge']
        : ['stomp', 'broadside', 'silverType', 'recoil', 'hinge', 'elastic'];
  } else if (wps >= 3.0 || plan?.isBuildUp) {
    candidates =
      pool === 'all'
        ? ['kinetic', 'stack', 'punch', 'typeset', 'portal', 'slant', 'torque', 'arcade']
        : ['typeset', 'portal', 'slant', 'torque', 'arcade', 'flex'];
  } else if (plan?.hasQuoteOrDialog || plan?.isQuestion || plan?.isAnswer) {
    candidates =
      pool === 'all'
        ? ['wall', 'top', 'storyboard', 'cutscene', 'script', 'arcade', 'scatter']
        : ['storyboard', 'cutscene', 'script', 'arcade', 'scatter'];
  } else if (plan?.isChorus) {
    candidates =
      pool === 'all'
        ? ['fly3d', 'wall', 'punch', 'portal', 'mosaic', 'fisheye', 'silverType', 'prism', 'warp']
        : ['portal', 'mosaic', 'fisheye', 'silverType', 'prism', 'warp'];
  } else if (hasContextualIcon && wordCount <= 8) {
    candidates =
      pool === 'all'
        ? ['kinetic', 'arcade', 'fisheyeVisual', 'script', 'constellation', 'cutscene', 'mosaic']
        : ['arcade', 'fisheyeVisual', 'script', 'constellation', 'cutscene', 'mosaic'];
  } else if (wordCount >= 7) {
    candidates =
      pool === 'all'
        ? ['wall', 'top', 'highlighter', 'clippings', 'followFocus', 'storyboard', 'torque']
        : ['highlighter', 'clippings', 'followFocus', 'storyboard', 'cutscene', 'torque'];
  } else if (plan?.isWhisper || plan?.isPreDrop || plan?.isOutro) {
    candidates =
      pool === 'all'
        ? ['top', 'wall', 'constellation', 'followFocus', 'iris', 'highlighter', 'glide', 'echo']
        : ['constellation', 'followFocus', 'iris', 'highlighter', 'glide', 'echo'];
  } else {
    candidates =
      pool === 'all'
        ? [
            'wall', 'fly3d', 'kinetic', 'stack', 'punch', 'top',
            'portal', 'broadside', 'cutscene', 'storyboard', 'script', 'arcade',
            'constellation', 'highlighter', 'clippings', 'followFocus', 'torque',
            'fisheye', 'silverType', 'ship', 'scatter', 'prism', 'echo', 'recoil',
            'glide', 'typeset',
          ]
        : [
            'portal', 'broadside', 'cutscene', 'storyboard', 'script', 'arcade',
            'constellation', 'highlighter', 'clippings', 'followFocus', 'torque',
            'fisheye', 'silverType', 'ship', 'scatter', 'prism', 'echo', 'recoil',
            'glide', 'typeset',
          ];
  }

  const avoid = new Set(recentIds.slice(-4));
  if (lastId) avoid.add(lastId);
  const fresh = candidates.filter((x) => !avoid.has(x));
  const pickList = fresh.length ? fresh : candidates.filter((x) => x !== lastId);
  const finalPool = pickList.length ? pickList : candidates;
  const seed = Math.abs(lineIdx * 7 + (plan?.sectionId ?? 0) * 5 + lineText.length * 3);
  return finalPool[seed % finalPool.length];
}
