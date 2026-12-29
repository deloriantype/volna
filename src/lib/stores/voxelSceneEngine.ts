import { detectWordIconToken, type SemanticIconToken } from './lyricSemantics';

export interface RawLyricLine {
  time_ms: number;
  text: string;
  words?: { time_ms: number; text: string }[];
}

export interface TimedWord {
  index: number;
  text: string;
  clean: string;
  startSec: number;
  endSec: number;
  icon: SemanticIconToken | null;
  isBacking: boolean;
  isCensored: boolean;
  backingGroup: number;
}

export interface TimedLine {
  index: number;
  text: string;
  startSec: number;
  endSec: number;
  words: TimedWord[];
  icon: SemanticIconToken | null;
}

export interface TranscriptSample {
  lineIdx: number;
  wordIdx: number;
  lineProgress: number; // 0..1
  wordProgress: number; // 0..1
  wordAgeMs: number;
  lineRemMs: number;
  inLine: boolean;
}

export interface SpringState {
  value: number;
  vel: number;
}

export function stepSpring(
  s: SpringState,
  target: number,
  stiffness: number,
  damping: number,
  dt: number
): number {
  const clampedDt = Math.min(0.05, Math.max(0.001, dt));
  const acc = (target - s.value) * stiffness - s.vel * damping;
  s.vel += acc * clampedDt;
  s.value += s.vel * clampedDt;
  return s.value;
}

const FUNC_WORDS = new Set([
  'в', 'с', 'к', 'и', 'а', 'у', 'о', 'я', 'на', 'не', 'но', 'да', 'то',
  'по', 'за', 'из', 'от', 'до', 'бы', 'же', 'ли', 'a', 'i', 'in', 'on',
  'to', 'of', 'it', 'is', 'the',
]);

function normClean(w: string): string {
  return w.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
}

function wordWeight(w: string, isBacking: boolean, isLast: boolean): number {
  const clean = normClean(w);
  let base = FUNC_WORDS.has(clean)
    ? 0.56
    : Math.max(1, clean.match(/[аеёиоуыэюяaeiouy]+/gi)?.length ?? 1);
  if (isBacking) base *= 0.8;
  const tail = w.slice(-1);
  let pause = 0;
  if (!isLast) {
    if (tail === ',') pause = 0.48;
    else if (tail === '—' || tail === '–') pause = 0.38;
    else if (tail === ';' || tail === ':') pause = 0.56;
    else if (tail === '.' || tail === '!' || tail === '?' || tail === '…') pause = 0.65;
  }
  return base + pause;
}

export function buildTimedTranscript(lines: RawLyricLine[], durationSec: number): TimedLine[] {
  if (!lines.length) return [];
  const safeDur = Math.max(10, durationSec);

  return lines.map((line, lineIdx) => {
    const startSec = Math.max(0, line.time_ms / 1000);
    const nextStart =
      lineIdx + 1 < lines.length
        ? Math.max(startSec + 0.45, lines[lineIdx + 1].time_ms / 1000)
        : Math.max(startSec + 3.2, safeDur);
    const endSec = Math.min(startSec + 9.0, nextStart);
    const lineDur = Math.max(0.45, endSec - startSec);

    const toks: { w: string; bk: number }[] = [];
    let grp = 0;
    const text = (line.text || '').replace(/\s+/g, ' ').trim();
    text.replace(/\(([^)]*)\)|([^()\s]+)/g, (m, inner, word) => {
      if (inner != null) {
        grp++;
        String(inner)
          .split(/\s+/)
          .filter(Boolean)
          .forEach((x) => toks.push({ w: x, bk: grp }));
      } else if (word) {
        toks.push({ w: word, bk: 0 });
      }
      return m;
    });

    const exactTimes: (number | null)[] = new Array(toks.length).fill(null);
    if (line.words && line.words.length > 0) {
      let ptr = 0;
      for (let i = 0; i < toks.length; i++) {
        const tn = normClean(toks[i].w);
        if (ptr < line.words.length) {
          let found = -1;
          for (let j = ptr; j < Math.min(line.words.length, ptr + 3); j++) {
            const ln = normClean(line.words[j].text);
            if (ln && tn && (ln === tn || ln.includes(tn) || tn.includes(ln))) {
              found = j;
              break;
            }
          }
          if (found >= 0) {
            exactTimes[i] = Math.max(startSec, line.words[found].time_ms / 1000);
            ptr = found + 1;
          } else if (line.words.length === toks.length) {
            exactTimes[i] = Math.max(startSec, line.words[i].time_ms / 1000);
            ptr = i + 1;
          }
        }
      }
    }

    const weights = toks.map((tk, i) => wordWeight(tk.w, tk.bk > 0, i === toks.length - 1));
    const totalW = weights.reduce((a, b) => a + b, 0) || 1;
    const activeSpan = Math.min(lineDur * 0.9, Math.max(0.7, totalW * 0.28));
    let acc = 0;

    const words: TimedWord[] = toks.map((tk, i) => {
      const wStart =
        exactTimes[i] !== null
          ? exactTimes[i]!
          : startSec + (acc / totalW) * activeSpan;
      acc += weights[i];
      const nextExact = exactTimes.slice(i + 1).find((x): x is number => x !== null);
      const wEnd =
        exactTimes[i] !== null
          ? nextExact !== undefined
            ? Math.max(wStart + 0.12, nextExact)
            : endSec
          : startSec + (acc / totalW) * activeSpan;
      const icon = tk.bk > 0 ? null : detectWordIconToken(tk.w);
      return {
        index: i,
        text: tk.w,
        clean: normClean(tk.w),
        startSec: wStart,
        endSec: Math.max(wStart + 0.1, wEnd),
        icon,
        isBacking: tk.bk > 0,
        isCensored: /\*{2,}/.test(tk.w),
        backingGroup: tk.bk,
      };
    });

    const lineIcon = words.find((w) => w.icon !== null)?.icon ?? null;
    return {
      index: lineIdx,
      text,
      startSec,
      endSec,
      words,
      icon: lineIcon,
    };
  });
}

export function sampleTranscriptAt(lines: TimedLine[], tPos: number): TranscriptSample {
  if (!lines.length) {
    return {
      lineIdx: -1,
      wordIdx: -1,
      lineProgress: 0,
      wordProgress: 0,
      wordAgeMs: 0,
      lineRemMs: 9999,
      inLine: false,
    };
  }

  // Binary search for last line with startSec <= tPos + 0.02
  let lo = 0;
  let hi = lines.length - 1;
  let found = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].startSec <= tPos + 0.02) {
      found = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  if (found < 0) {
    return {
      lineIdx: -1,
      wordIdx: -1,
      lineProgress: 0,
      wordProgress: 0,
      wordAgeMs: 0,
      lineRemMs: Math.max(0, (lines[0].startSec - tPos) * 1000),
      inLine: false,
    };
  }

  const line = lines[found];
  const lineDur = Math.max(0.25, line.endSec - line.startSec);
  const lineProgress = Math.min(1, Math.max(0, (tPos - line.startSec) / lineDur));
  const lineRemMs = Math.max(0, (line.endSec - tPos) * 1000);

  let wordIdx = -1;
  for (let i = 0; i < line.words.length; i++) {
    if (line.words[i].startSec <= tPos + 0.02) wordIdx = i;
    else break;
  }
  if (wordIdx < 0) wordIdx = 0;
  const word = line.words[wordIdx];
  const wordDur = word ? Math.max(0.12, word.endSec - word.startSec) : 0.4;
  const wordProgress = word
    ? Math.min(1, Math.max(0, (tPos - word.startSec) / wordDur))
    : 0;
  const wordAgeMs = word ? Math.max(0, (tPos - word.startSec) * 1000) : 0;

  return {
    lineIdx: found,
    wordIdx,
    lineProgress,
    wordProgress,
    wordAgeMs,
    lineRemMs,
    inLine: true,
  };
}
