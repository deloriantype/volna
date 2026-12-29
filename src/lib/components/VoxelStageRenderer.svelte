<script lang="ts">
  import StageVectorIcon from './StageVectorIcon.svelte';
  import type { StageTemplateId } from '../stores/stageTemplates';
  import { detectLineIconTokens, type SemanticIconToken } from '../stores/lyricSemantics';
  import {
    buildTimedTranscript,
    sampleTranscriptAt,
    stepSpring,
    type RawLyricLine,
    type SpringState,
    type TimedLine,
    type TimedWord,
  } from '../stores/voxelSceneEngine';

  export interface StageLiveFrame {
    pos: number;
    bass: number;
    kick: number;
    vocal: number;
    playing: boolean;
  }

  interface Props {
    templateId: StageTemplateId;
    lines: RawLyricLine[];
    durationSec: number;
    liveFrame: StageLiveFrame;
    coverUrl?: string;
    trackTitle: string;
    trackArtist: string;
    fontScale: number;
    stickersEnabled: boolean;
    motionBlur: boolean;
  }

  interface CompactBeat {
    id: string;
    lineIdx: number;
    startWordIdx: number;
    endWordIdx: number;
    text: string;
    startSec: number;
    endSec: number;
  }

  const SHORT_PAIR_WORDS = new Set([
    'в', 'с', 'к', 'и', 'а', 'у', 'о', 'я', 'на', 'не', 'но', 'да', 'то',
    'по', 'за', 'из', 'от', 'до', 'бы', 'же', 'ли', 'мы', 'ты', 'он', 'ни',
    'ну', 'a', 'i', 'in', 'on', 'to', 'of', 'it', 'is', 'the',
  ]);

  function normWord(w: string): string {
    return w.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
  }

  function calcWordFit(word: string, idealChars = 7, minFit = 0.40): number {
    const len = Math.max(1, [...(word || '')].length);
    return len <= idealChars ? 1 : Math.max(minFit, (idealChars + 0.6) / len);
  }

  function calcLineFit(text: string, idealChars = 24, minFit = 0.48): number {
    const len = Math.max(1, [...(text || '')].length);
    return len <= idealChars ? 1 : Math.max(minFit, (idealChars + 2) / len);
  }

  // Group short 1–2 letter function words with their neighbor into punchy 1–2 word beats (used by Torque & Fisheye)
  function buildCompactBeats(tl: TimedLine[]): CompactBeat[] {
    const out: CompactBeat[] = [];
    for (const ln of tl) {
      let i = 0;
      while (i < ln.words.length) {
        const w0 = ln.words[i];
        const w1 = ln.words[i + 1];
        const c0 = normWord(w0.text);
        const shouldPair =
          !!w1 &&
          !w0.isBacking &&
          !w1.isBacking &&
          (SHORT_PAIR_WORDS.has(c0) || c0.length <= 2) &&
          (w0.text.length + w1.text.length <= 13);
        if (shouldPair) {
          out.push({
            id: `${ln.index}:${w0.index}-${w1.index}`,
            lineIdx: ln.index,
            startWordIdx: w0.index,
            endWordIdx: w1.index,
            text: `${w0.text} ${w1.text}`,
            startSec: w0.startSec,
            endSec: w1.endSec,
          });
          i += 2;
        } else {
          out.push({
            id: `${ln.index}:${w0.index}`,
            lineIdx: ln.index,
            startWordIdx: w0.index,
            endWordIdx: w0.index,
            text: w0.text,
            startSec: w0.startSec,
            endSec: w0.endSec,
          });
          i += 1;
        }
      }
    }
    return out;
  }

  function findBeatIdx(beats: CompactBeat[], lineIdx: number, wordIdx: number): number {
    if (!beats.length || lineIdx < 0) return -1;
    for (let i = 0; i < beats.length; i++) {
      const b = beats[i];
      if (b.lineIdx === lineIdx && wordIdx >= b.startWordIdx && wordIdx <= b.endWordIdx) {
        return i;
      }
      if (b.lineIdx > lineIdx) return Math.max(0, i - 1);
    }
    return beats.length - 1;
  }

  let {
    templateId,
    lines,
    durationSec,
    liveFrame,
    coverUrl = '',
    trackTitle,
    trackArtist,
    fontScale = 1,
    stickersEnabled = true,
    motionBlur = true,
  }: Props = $props();

  const timedLines = $derived<TimedLine[]>(buildTimedTranscript(lines, durationSec));
  const compactBeats = $derived<CompactBeat[]>(buildCompactBeats(timedLines));
  const allLyricsText = $derived(lines.map((l) => l.text).join(' '));

  // Reactive discrete indices (updated only when word/line/char changes — zero 120fps Svelte churn)
  let lineIdx = $state(-1);
  let wordIdx = $state(0);
  let charFrac = $state(1);
  let pulseVal = $state(0);
  let kickVal = $state(0);
  let lineRemMs = $state(2000);
  let wordAgeMs = $state(0);
  let introRemMs = $state(9999);
  let subScene = $state(0);

  // Refs for continuous 60/120fps GPU transforms & Canvas layers
  let rootEl: HTMLDivElement | undefined = $state();
  let hlPageEl: HTMLDivElement | undefined = $state();
  let clipWindowEl: HTMLDivElement | undefined = $state();
  let clipSheetEl: HTMLDivElement | undefined = $state();
  let ffStageEl: HTMLDivElement | undefined = $state();
  let ffPlaneEl: HTMLDivElement | undefined = $state();
  let starCanvas: HTMLCanvasElement | undefined = $state();
  let lensCanvas: HTMLCanvasElement | undefined = $state();
  let scatterBoxEl: HTMLDivElement | undefined = $state();
  let scatterContainerEl: HTMLDivElement | undefined = $state();
  let hlWordEls: Record<string, HTMLElement | null> = {};
  let clipWordEls: Record<string, HTMLElement | null> = {};
  let ffWordEls: Record<string, HTMLElement | null> = {};
  let scatterWordEls: Record<string, HTMLElement | null> = {};

  // Active & context slices
  const curLine = $derived(lineIdx >= 0 ? (timedLines[lineIdx] ?? null) : null);
  const prevLines = $derived(
    lineIdx > 0 ? timedLines.slice(Math.max(0, lineIdx - 8), lineIdx) : []
  );
  const curWords = $derived<TimedWord[]>(curLine?.words ?? []);
  const activeWord = $derived(curWords[wordIdx] ?? curWords[curWords.length - 1] ?? null);
  const prevLine = $derived(lineIdx > 0 ? timedLines[lineIdx - 1] : null);
  const nextLine = $derived(lineIdx >= 0 && lineIdx + 1 < timedLines.length ? timedLines[lineIdx + 1] : null);

  // Adaptive viewport scaling so long Russian words & sentences never clip off-screen
  const wFit = $derived(calcWordFit(activeWord?.text ?? '', 7, 0.40));
  const lFit = $derived(calcLineFit(curLine?.text ?? '', 24, 0.48));

  const activeBeatIdx = $derived(findBeatIdx(compactBeats, lineIdx, wordIdx));
  const torqueTiers = $derived(
    activeBeatIdx >= 0
      ? compactBeats.slice(Math.max(0, activeBeatIdx - 6), activeBeatIdx + 1)
      : []
  );

  const lineTokens = $derived<SemanticIconToken[]>(
    detectLineIconTokens(curLine?.text ?? '', trackTitle, allLyricsText, 12)
  );
  const primaryIcon = $derived<SemanticIconToken>(
    activeWord?.icon ?? curLine?.icon ?? lineTokens[0] ?? 'sparkles'
  );

  // Continuous 60/120fps camera & animation loop
  $effect(() => {
    const tpl = templateId;
    const tl = timedLines;
    const beats = compactBeats;

    const camX: SpringState = { value: 0, vel: 0 };
    const camY: SpringState = { value: 0, vel: 0 };
    const boxX: SpringState = { value: 0, vel: 0 };
    const boxY: SpringState = { value: 0, vel: 0 };
    const boxW: SpringState = { value: 180, vel: 0 };
    const boxH: SpringState = { value: 64, vel: 0 };
    const boxRot: SpringState = { value: -2, vel: 0 };
    let camInitialized = false;

    // Starfield particles for constellation
    const stars = Array.from({ length: 140 }, (_, i) => ({
      x: ((i * 73.13) % 100) / 100,
      y: ((i * 41.77) % 100) / 100,
      r: 0.7 + (i % 5) * 0.45,
      ph: i * 1.37,
      spd: 0.8 + (i % 4) * 0.5,
    }));

    // Precomputed 2D radial optical spherical barrel LUT for Fisheye (420x420)
    const FISH_SZ = 420;
    const FISH_CX = FISH_SZ / 2;
    const FISH_CY = FISH_SZ / 2;
    const FISH_R = 198;
    const fisheyeLut = new Int32Array(FISH_SZ * FISH_SZ);
    for (let y = 0; y < FISH_SZ; y++) {
      for (let x = 0; x < FISH_SZ; x++) {
        const nx = (x - FISH_CX) / FISH_R;
        const ny = (y - FISH_CY) / FISH_R;
        const r = Math.hypot(nx, ny);
        const idx = y * FISH_SZ + x;
        if (r > 1) {
          fisheyeLut[idx] = -1;
        } else {
          // Strong optical barrel distortion: ~2.5x center bulge + curved upper/lower rows
          const srcR = r * (0.40 + 0.60 * r * r);
          const scale = r > 0.0001 ? srcR / r : 0.4;
          const sx = Math.min(FISH_SZ - 1, Math.max(0, Math.round(FISH_CX + nx * scale * FISH_R)));
          const sy = Math.min(FISH_SZ - 1, Math.max(0, Math.round(FISH_CY + ny * scale * FISH_R)));
          fisheyeLut[idx] = sy * FISH_SZ + sx;
        }
      }
    }

    // Offscreen text buffer for spherical fisheye shader
    const offCv = document.createElement('canvas');
    offCv.width = FISH_SZ;
    offCv.height = FISH_SZ;
    const offCtx = offCv.getContext('2d', { willReadFrequently: true });
    let dstImageData: ImageData | null = null;

    let raf = 0;
    let prevTs = performance.now();
    let lastLine = -2;
    let lastWord = -2;
    let lastCharStep = -1;
    let lastIntroStep = -1;
    let scrollPhase = 0;
    let lastTpl = tpl;

    const renderStarfield = (tSec: number, b: number) => {
      const cv = starCanvas;
      if (!cv) return;
      const w = cv.clientWidth || window.innerWidth;
      const h = cv.clientHeight || window.innerHeight;
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
      const g = cv.getContext('2d');
      if (!g) return;
      g.clearRect(0, 0, w, h);
      for (let i = 0; i < stars.length; i++) {
        const s = stars[i];
        const tw = 0.25 + 0.75 * Math.pow(0.5 + 0.5 * Math.sin(tSec * s.spd + s.ph), 2.4);
        const rad = s.r * (1 + b * 0.45);
        const driftY = ((s.y - tSec * 0.012 * s.spd) % 1 + 1) % 1;
        g.fillStyle = i % 3 === 0
          ? `rgba(255,214,228,${(tw * 0.9).toFixed(3)})`
          : i % 3 === 1
            ? `rgba(255,246,214,${(tw * 0.9).toFixed(3)})`
            : `rgba(255,252,255,${(tw * 0.92).toFixed(3)})`;
        g.beginPath();
        g.arc(s.x * w, driftY * h, rad, 0, Math.PI * 2);
        g.fill();
      }
    };

    const renderFisheyeLens = (
      activeLi: number,
      activeWi: number,
      tSec: number,
      b: number
    ) => {
      const cv = lensCanvas;
      if (!cv || !offCtx || !beats.length || activeLi < 0) return;
      if (cv.width !== FISH_SZ || cv.height !== FISH_SZ) {
        cv.width = FISH_SZ;
        cv.height = FISH_SZ;
        dstImageData = null;
      }
      const g = cv.getContext('2d');
      if (!g) return;
      if (!dstImageData) dstImageData = g.createImageData(FISH_SZ, FISH_SZ);

      const styles = getComputedStyle(rootEl ?? document.documentElement);
      const hiCol = styles.getPropertyValue('--vv-hi').trim() || '#cc918e';
      const txtCol = styles.getPropertyValue('--vv-text').trim() || '#f2e4e6';
      const inkCol = styles.getPropertyValue('--vv-ink').trim() || '#161014';

      const bi = Math.max(0, findBeatIdx(beats, activeLi, activeWi));
      const rowStep = 86;
      const targetScroll = bi * rowStep;
      const scrollVel = targetScroll - scrollPhase;
      scrollPhase += scrollVel * 0.24;

      offCtx.clearRect(0, 0, FISH_SZ, FISH_SZ);
      const ox = FISH_CX;
      const oy = FISH_CY;
      const maxRowW = 340;
      offCtx.textAlign = 'center';
      offCtx.textBaseline = 'middle';

      const drawBeat = (i: number, yOffset: number, alphaMul: number, ghostOnly: boolean) => {
        const beat = beats[i];
        const y = oy + (i * rowStep - scrollPhase) + yOffset;
        if (y < -60 || y > FISH_SZ + 60) return;
        const isCur = i === bi;
        const dist = Math.abs(i - bi);
        let fsize = isCur ? 76 : Math.max(36, 58 - dist * 10);
        offCtx.font = `900 ${fsize}px "SF Pro Display", system-ui, sans-serif`;
        const measured = offCtx.measureText(beat.text).width;
        if (measured > maxRowW) {
          fsize = Math.max(24, Math.floor(fsize * (maxRowW / measured)));
          offCtx.font = `900 ${fsize}px "SF Pro Display", system-ui, sans-serif`;
        }
        if (ghostOnly) {
          offCtx.globalAlpha = alphaMul;
          offCtx.strokeStyle = hiCol;
          offCtx.lineWidth = 2.6;
          offCtx.strokeText(beat.text, ox, y);
        } else {
          const baseAlpha = isCur ? 1 : Math.max(0.22, 0.72 - dist * 0.18);
          offCtx.globalAlpha = baseAlpha * alphaMul;
          offCtx.lineWidth = isCur ? 6 : 3.5;
          offCtx.strokeStyle = isCur ? inkCol : `rgba(22,16,20,${(0.75 * alphaMul).toFixed(2)})`;
          offCtx.fillStyle = isCur ? hiCol : txtCol;
          offCtx.strokeText(beat.text, ox, y);
          offCtx.fillText(beat.text, ox, y);
        }
        offCtx.globalAlpha = 1;
      };

      const startB = Math.max(0, bi - 3);
      const endB = Math.min(beats.length - 1, bi + 3);
      if (motionBlur && Math.abs(scrollVel) > 2) {
        const dir = Math.sign(scrollVel);
        for (let gIdx = 4; gIdx >= 1; gIdx--) {
          const offY = dir * gIdx * Math.min(20, Math.abs(scrollVel) * 0.3);
          const ga = 0.24 - gIdx * 0.045;
          for (let i = startB; i <= endB; i++) drawBeat(i, offY, ga, true);
        }
      }
      for (let i = startB; i <= endB; i++) drawBeat(i, 0, 1, false);

      // Apply true 2D radial optical barrel warp via precomputed LUT
      const srcData = offCtx.getImageData(0, 0, FISH_SZ, FISH_SZ);
      const src32 = new Uint32Array(srcData.data.buffer);
      const dst32 = new Uint32Array(dstImageData.data.buffer);
      for (let i = 0; i < fisheyeLut.length; i++) {
        const sIdx = fisheyeLut[i];
        dst32[i] = sIdx >= 0 ? src32[sIdx] : 0;
      }
      g.putImageData(dstImageData, 0, 0);

      // Optical glass rim & subtle inner shadow
      g.globalCompositeOperation = 'source-over';
      const rimR = FISH_R * (1 + b * 0.015);
      const rimGrad = g.createRadialGradient(FISH_CX, FISH_CY, rimR * 0.62, FISH_CX, FISH_CY, rimR);
      rimGrad.addColorStop(0, 'rgba(0,0,0,0)');
      rimGrad.addColorStop(0.84, 'rgba(0,0,0,0.16)');
      rimGrad.addColorStop(1, 'rgba(255,244,248,0.18)');
      g.fillStyle = rimGrad;
      g.beginPath();
      g.arc(FISH_CX, FISH_CY, rimR, 0, Math.PI * 2);
      g.fill();

      // Signature VoxelVerse rotating dotted/dashed circular rim ring
      g.save();
      g.translate(FISH_CX, FISH_CY);
      g.rotate(tSec * 0.18);
      g.setLineDash([4, 8]);
      g.strokeStyle = 'rgba(255,244,248,0.52)';
      g.lineWidth = 2;
      g.beginPath();
      g.arc(0, 0, FISH_R - 2, 0, Math.PI * 2);
      g.stroke();
      g.restore();

      // Specular glass reflection arc
      g.strokeStyle = 'rgba(255,255,255,0.28)';
      g.lineWidth = 2.4;
      g.beginPath();
      g.arc(FISH_CX, FISH_CY, FISH_R * 0.91, Math.PI * 1.12, Math.PI * 1.46);
      g.stroke();
    };

    const tick = (ts: number) => {
      raf = requestAnimationFrame(tick);
      const dt = Math.min(0.05, Math.max(0.001, (ts - prevTs) / 1000));
      prevTs = ts;
      const tSec = ts / 1000;

      if (tpl !== lastTpl) {
        lastTpl = tpl;
        camInitialized = false;
      }

      const s = sampleTranscriptAt(tl, liveFrame.pos);
      const safeLi = s.lineIdx;
      const safeWi = Math.max(0, s.wordIdx);
      const charStep = Math.round(s.wordProgress * 18);
      const introStep = safeLi < 0 ? Math.round(s.lineRemMs / 100) : 0;

      if (safeLi !== lastLine) {
        lastLine = safeLi;
        lineIdx = safeLi;
        if (safeLi >= 0) subScene = safeLi % 5;
      }
      if (safeWi !== lastWord) {
        lastWord = safeWi;
        wordIdx = safeWi;
      }
      if (charStep !== lastCharStep) {
        lastCharStep = charStep;
        charFrac = s.wordProgress;
      }
      if (introStep !== lastIntroStep) {
        lastIntroStep = introStep;
        introRemMs = safeLi < 0 ? s.lineRemMs : 0;
      }
      pulseVal = liveFrame.bass;
      kickVal = liveFrame.kick;
      lineRemMs = s.lineRemMs;
      wordAgeMs = s.wordAgeMs;

      if (safeLi < 0) return;

      // 60/120fps spring camera for Highlighter page (whip-blur on line jumps)
      if (tpl === 'highlighter' && hlPageEl) {
        const el = hlWordEls[`${safeLi}:${safeWi}`];
        if (el) {
          const targetY = -el.offsetTop + window.innerHeight * 0.42;
          if (!camInitialized || Math.abs(targetY - camY.value) > 1200) {
            camY.value = targetY;
            camY.vel = 0;
            camInitialized = true;
          }
          const cy = stepSpring(camY, targetY, 115, 16, dt);
          const blurPx = motionBlur ? Math.min(7.5, Math.abs(camY.vel) * 0.0085) : 0;
          const stretchY = motionBlur ? 1 + Math.min(0.06, Math.abs(camY.vel) * 0.00004) : 1;
          hlPageEl.style.transform = `translate3d(0, ${cy.toFixed(1)}px, 0) scaleY(${stretchY.toFixed(3)})`;
          hlPageEl.style.filter = blurPx > 0.35 ? `blur(${blurPx.toFixed(1)}px)` : 'none';
        }
      }

      // 60/120fps spring camera for Clippings newsprint sheet (rect-delta center math, immune to blur offsetParent)
      if (tpl === 'clippings' && clipSheetEl) {
        const el = clipWordEls[`${safeLi}:${safeWi}`];
        if (el) {
          const sr = clipSheetEl.getBoundingClientRect();
          const er = el.getBoundingClientRect();
          const localX = er.left - sr.left + er.width / 2;
          const localY = er.top - sr.top + er.height / 2;
          const vw = window.innerWidth;
          const vh = window.innerHeight;
          const tx = vw / 2 - localX;
          const ty = vh / 2 - localY;
          if (!camInitialized || Math.hypot(tx - camX.value, ty - camY.value) > 1400) {
            camX.value = tx;
            camY.value = ty;
            camX.vel = 0;
            camY.vel = 0;
            camInitialized = true;
          }
          const cx = stepSpring(camX, tx, 105, 16, dt);
          const cy = stepSpring(camY, ty, 105, 16, dt);
          clipSheetEl.style.transform = `translate3d(${cx.toFixed(1)}px, ${cy.toFixed(1)}px, 0)`;
        }
      }

      // 60/120fps 3D rack-focus camera for Follow Focus (true center math)
      if (tpl === 'followFocus' && ffPlaneEl && ffStageEl) {
        const el = ffWordEls[`${safeLi}:${safeWi}`];
        if (el) {
          const fw = ffStageEl.clientWidth || window.innerWidth;
          const fh = ffStageEl.clientHeight || window.innerHeight;
          const tx = fw / 2 - (el.offsetLeft + el.offsetWidth / 2);
          const ty = fh / 2 - (el.offsetTop + el.offsetHeight / 2);
          if (!camInitialized || Math.hypot(tx - camX.value, ty - camY.value) > 1400) {
            camX.value = tx;
            camY.value = ty;
            camX.vel = 0;
            camY.vel = 0;
            camInitialized = true;
          }
          const cx = stepSpring(camX, tx, 82, 14.5, dt);
          const cy = stepSpring(camY, ty, 82, 14.5, dt);
          ffPlaneEl.style.transform = `perspective(1100px) rotateZ(-4.5deg) rotateY(7deg) translate3d(${cx.toFixed(1)}px, ${cy.toFixed(1)}px, 0)`;
        }
      }

      // 60/120fps gliding wireframe box for Scatter (center-safe bounds)
      if (tpl === 'scatter' && scatterBoxEl && scatterContainerEl) {
        const el = scatterWordEls[`${safeWi}`];
        if (el) {
          const pr = scatterContainerEl.getBoundingClientRect();
          const er = el.getBoundingClientRect();
          const tx = er.left - pr.left - 12;
          const ty = er.top - pr.top - 6;
          const tw = er.width + 24;
          const th = er.height + 12;
          const trot = safeWi % 2 === 0 ? -3 : 2.6;
          if (!camInitialized || Math.hypot(tx - boxX.value, ty - boxY.value) > 1200) {
            boxX.value = tx;
            boxY.value = ty;
            boxW.value = tw;
            boxH.value = th;
            boxRot.value = trot;
            camInitialized = true;
          }
          const x = stepSpring(boxX, tx, 150, 17, dt);
          const y = stepSpring(boxY, ty, 150, 17, dt);
          const w = stepSpring(boxW, tw, 150, 17, dt);
          const h = stepSpring(boxH, th, 150, 17, dt);
          const rot = stepSpring(boxRot, trot, 120, 15, dt);
          scatterBoxEl.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0) rotate(${rot.toFixed(2)}deg)`;
          scatterBoxEl.style.width = `${Math.max(40, w).toFixed(1)}px`;
          scatterBoxEl.style.height = `${Math.max(30, h).toFixed(1)}px`;
        }
      }

      if (tpl === 'constellation') renderStarfield(tSec, liveFrame.bass);
      if (tpl === 'fisheye' || tpl === 'fisheyeVisual') {
        renderFisheyeLens(safeLi, safeWi, tSec, liveFrame.bass);
      }
    };

    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });

  function typedSlice(word: string, frac: number): string {
    if (!word) return '';
    const count = Math.max(1, Math.ceil(word.length * Math.min(1, Math.max(0.05, frac))));
    return word.slice(0, count);
  }

  const exitCls = $derived(lineRemMs < 165 && lineIdx >= 0 && timedLines.length > 0 ? 'vx-exiting' : '');
  const constellationArtIdx = $derived(Math.max(0, lineIdx) % 8);
  const scatterPositions = [
    { x: 28, y: 24 },
    { x: 70, y: 22 },
    { x: 34, y: 50 },
    { x: 68, y: 54 },
    { x: 30, y: 74 },
    { x: 66, y: 76 },
  ];
  const scatterPageStart = $derived(Math.floor(Math.max(0, wordIdx) / 6) * 6);
  const scatterSlice = $derived(curWords.slice(scatterPageStart, scatterPageStart + 6));
  const arcadeSub = $derived(subScene % 5);
  const cutsceneSub = $derived(subScene % 5);
  const silverDark = $derived(Math.max(0, lineIdx) % 2 === 1);
  const portalIsLong = $derived((activeWord?.text ? [...activeWord.text].length : 0) >= 5);
  const torqueWhip = $derived(motionBlur && wordAgeMs < 95);
  const recoilSmear = $derived(motionBlur && lineRemMs < 150 && lineIdx >= 0);
  const glideInline = $derived(curWords.length <= 3 && wordIdx >= 1);
  const stompIsCard = $derived(curWords.length >= 2 && wordIdx === curWords.length - 1);
  const constMode = $derived(Math.max(0, lineIdx) % 4);
  const mosaicMode = $derived(Math.max(0, lineIdx) % 5);
  const constSpoken = $derived(curWords.slice(0, wordIdx + 1));
  const constTopTxt = $derived(constSpoken.slice(0, Math.ceil(constSpoken.length / 2)).map((w) => w.text).join(' '));
  const constBotTxt = $derived(constSpoken.slice(Math.ceil(constSpoken.length / 2)).map((w) => w.text).join(' '));
  const constAllTxt = $derived(constSpoken.map((w) => w.text).join(' · '));
  const typesetIsCard = $derived(curWords.length >= 2 && wordIdx === curWords.length - 1 && Math.max(0, lineIdx) % 2 === 1);
  const warpFlash = $derived(kickVal > 0.52 && wordIdx === curWords.length - 1);
</script>

<div
  bind:this={rootEl}
  class="vx-stage vx-t-{templateId} {exitCls}"
  style="--vx-sz: {fontScale}; --vx-wfit: {wFit.toFixed(3)}; --vx-lfit: {lFit.toFixed(3)}; --vx-p: {pulseVal.toFixed(3)}; --vx-k: {kickVal.toFixed(3)};"
  aria-hidden="true"
>
  {#if !curLine}
    {#if introRemMs > 3400}
      <div class="vx-empty">
        <div class="vx-empty-title">{trackTitle}</div>
        <div class="vx-empty-artist">{trackArtist}</div>
      </div>
    {/if}

  {:else if templateId === 'highlighter'}
    <!-- Continuous cream book page with pixel-by-pixel salmon pill marker sweep & whip-blur scroll -->
    <div class="vx-hl-backdrop">
      <div bind:this={hlPageEl} class="vx-hl-page">
        {#each timedLines.slice(Math.max(0, lineIdx - 6), Math.min(timedLines.length, lineIdx + 9)) as ln (ln.index)}
          <span class="vx-hl-line" class:active={ln.index === lineIdx}>
            {#each ln.words as w (`${ln.index}:${w.index}`)}
              <span
                bind:this={hlWordEls[`${ln.index}:${w.index}`]}
                class="vx-hl-w"
                class:past={ln.index === lineIdx && w.index < wordIdx}
                class:now={ln.index === lineIdx && w.index === wordIdx}
                style={ln.index === lineIdx && w.index === wordIdx ? `--hl-pct: ${(Math.min(1, Math.max(0.14, charFrac)) * 100).toFixed(1)}%;` : undefined}
              >{w.text}</span>{' '}
            {/each}
          </span>
        {/each}
      </div>
    </div>

  {:else if templateId === 'clippings'}
    <!-- Full-bleed newsprint sheet inside optical vignette, rect-delta centered camera -->
    <div class="vx-clip-vignette" bind:this={clipWindowEl}>
      <div bind:this={clipSheetEl} class="vx-clip-sheet">
        {#each timedLines.slice(Math.max(0, lineIdx - 3), Math.min(timedLines.length, lineIdx + 4)) as ln (ln.index)}
          {@const dist = Math.abs(ln.index - lineIdx)}
          <div
            class="vx-clip-row"
            style={dist === 0 ? 'opacity: 1;' : `filter: blur(${(dist * 2.3).toFixed(1)}px); opacity: ${Math.max(0.24, 1 - dist * 0.24).toFixed(2)};`}
          >
            {#each ln.words as w (`${ln.index}:${w.index}`)}
              <span
                bind:this={clipWordEls[`${ln.index}:${w.index}`]}
                class="vx-clip-w"
                class:now={ln.index === lineIdx && w.index === wordIdx}
                class:past={ln.index === lineIdx && w.index < wordIdx}
              >{w.text}</span>
            {/each}
          </div>
        {/each}
      </div>
      <div class="vx-clip-edge" aria-hidden="true"></div>
    </div>

  {:else if templateId === 'followFocus'}
    <!-- 3D tilted 5-line lyric plane with mathematically centered rack-focus camera -->
    <div bind:this={ffStageEl} class="vx-ff-stage">
      <div bind:this={ffPlaneEl} class="vx-ff-plane">
        {#each timedLines.slice(Math.max(0, lineIdx - 2), Math.min(timedLines.length, lineIdx + 3)) as ln (ln.index)}
          {@const ldist = Math.abs(ln.index - lineIdx)}
          <div class="vx-ff-row">
            {#each ln.words as w (`${ln.index}:${w.index}`)}
              {@const wdist = ldist === 0 ? Math.abs(w.index - wordIdx) : ldist + 1.5}
              <span
                bind:this={ffWordEls[`${ln.index}:${w.index}`]}
                class="vx-ff-w"
                class:now={ln.index === lineIdx && w.index === wordIdx}
                style={wdist === 0 ? 'opacity: 1;' : `filter: blur(${Math.min(7.5, wdist * 1.55).toFixed(1)}px); opacity: ${Math.max(0.22, 1 - wdist * 0.16).toFixed(2)};`}
              >{w.text}</span>
            {/each}
          </div>
        {/each}
      </div>
    </div>

  {:else if templateId === 'arcade'}
    <!-- 5-shot editorial/pixel montage with safe wrap & self-drawing oval -->
    {#if arcadeSub === 0}
      <div class="vx-paper">
        <div class="vx-orbit-ring">
          {#each Array.from({ length: 12 }, (_, i) => i) as di (di)}
            {@const ang = (di / 12) * Math.PI * 2}
            <div class="vx-orb-node" style="left: {50 + Math.cos(ang) * 43}%; top: {50 + Math.sin(ang) * 40}%;">
              {#if stickersEnabled && di % 3 === 0}
                <StageVectorIcon token={lineTokens[di % lineTokens.length]} variant="pixel" size={26} />
              {:else}
                <span class="vx-orb-dot"></span>
              {/if}
            </div>
          {/each}
        </div>
        <div class="vx-arc-type">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class="vx-arc-w" class:now={w.index === wordIdx}>
              {w.index === wordIdx ? typedSlice(w.text, charFrac) : w.text}
            </span>
          {/each}
          <span class="vx-cursor"></span>
        </div>
      </div>
    {:else if arcadeSub === 1}
      <div class="vx-dark-spot">
        <div class="vx-star-badge">
          <svg class="vx-four-star" viewBox="0 0 120 120">
            <path d="M60 4 C64 42 78 56 116 60 C78 64 64 78 60 116 C56 78 42 64 4 60 C42 56 56 42 60 4Z" />
          </svg>
          {#if stickersEnabled}
            <div class="vx-star-icon">
              <StageVectorIcon token={primaryIcon} variant="pixel" size={62} />
            </div>
          {/if}
        </div>
        <div class="vx-arc-dark-text">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class:now={w.index === wordIdx}>{w.index === wordIdx ? typedSlice(w.text, charFrac) : w.text}</span>
          {/each}
          <span class="vx-cursor light"></span>
        </div>
      </div>
    {:else if arcadeSub === 2}
      <div class="vx-paper ruled">
        <div class="vx-notebook-row">
          {#each curWords as w (w.index)}
            <span class="vx-nb-w" class:now={w.index === wordIdx} class:past={w.index < wordIdx}>
              {w.text}
            </span>
          {/each}
        </div>
      </div>
    {:else if arcadeSub === 3}
      <div class="vx-paper">
        <div class="vx-echo-serif top">{activeWord?.text ?? ''}</div>
        <div class="vx-arc-mid">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class:now={w.index === wordIdx}>{w.text}</span>
          {/each}
          <span class="vx-cursor"></span>
        </div>
        <div class="vx-echo-serif bot">{activeWord?.text ?? ''}</div>
      </div>
    {:else}
      <div class="vx-paper">
        <div class="vx-oval-wrap">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class="vx-oval-w" class:now={w.index === wordIdx}>
              {w.text}
              {#if w.index === wordIdx}
                {#key `${lineIdx}:${wordIdx}`}
                  <svg class="vx-pencil-oval" viewBox="0 0 180 76" fill="none">
                    <ellipse cx="90" cy="38" rx="82" ry="30" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" />
                  </svg>
                {/key}
              {/if}
            </span>
          {/each}
        </div>
      </div>
    {/if}

  {:else if templateId === 'cutscene'}
    <!-- 5-shot quick-cut montage with animated GPS dot & safe wrapping -->
    {#if cutsceneSub === 0}
      <div class="vx-map-scene">
        <div class="vx-map-plane">
          <div class="vx-map-route"></div>
          <div
            class="vx-map-dot"
            style="left: {24 + ((wordIdx + 1) / Math.max(1, curWords.length)) * 32}%;"
          ></div>
          <div class="vx-map-pin"></div>
        </div>
        <div class="vx-map-card">
          <span class="vx-map-tag">LIVE ROUTE</span>
          <div class="vx-map-text">
            {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
              <span class:now={w.index === wordIdx}>{w.text}</span>
            {/each}
          </div>
        </div>
      </div>
    {:else if cutsceneSub === 1}
      <div class="vx-paper">
        <div class="vx-pol-fan">
          {#if coverUrl}
            <div class="vx-pol p1"><img src={coverUrl} alt="" /></div>
            <div class="vx-pol p2"><img src={coverUrl} alt="" /></div>
            <div class="vx-pol p3"><img src={coverUrl} alt="" /></div>
          {/if}
        </div>
        <div class="vx-pol-cap">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class:now={w.index === wordIdx}>{w.text}</span>
          {/each}
        </div>
      </div>
    {:else if cutsceneSub === 2}
      <div class="vx-paper tilt-wall">
        <div class="vx-tilt-grid">
          {#each Array.from({ length: 7 }, (_, r) => r) as r (r)}
            <div class="vx-tilt-row" class:center={r === 3}>
              {#if r === 3}
                <span class="vx-tilt-pill">{curWords.slice(0, wordIdx + 1).map((w) => w.text).join(' ')}</span>
              {:else}
                {(curLine.text + ' · ').repeat(4)}
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {:else if cutsceneSub === 3}
      <div class="vx-paper imsg">
        <div class="vx-imsg-stack">
          {#if prevLine}<div class="vx-imsg-bub other">{prevLine.text}</div>{/if}
          <div class="vx-imsg-bub me">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ') || trackArtist}</div>
        </div>
        <div class="vx-imsg-bar">
          <span class="vx-imsg-typing">{typedSlice(activeWord?.text ?? '', charFrac)}<i class="vx-caret"></i></span>
          <b class="vx-imsg-send">↑</b>
        </div>
      </div>
    {:else}
      <div class="vx-paper">
        <div class="vx-sel-line">
          {#each curWords.slice(0, wordIdx + 1) as w (w.index)}
            <span class="vx-sel-w" class:now={w.index === wordIdx}>{w.text}</span>
          {/each}
        </div>
      </div>
    {/if}

  {:else if templateId === 'script'}
    <!-- Dot-chained code editor with outline monochrome vector icons & block cursor -->
    <div class="vx-script-scene">
      {#if prevLine}
        <div class="vx-script-prev">
          {prevLine.words.map((w) => w.text).join('.')}
        </div>
      {/if}
      <div class="vx-script-active">
        <span class="vx-script-slash">//</span>
        {#each curWords.slice(0, wordIdx + 1) as w, i (w.index)}
          {#if i > 0}<span class="vx-script-dot">.</span>{/if}
          <span class="vx-script-w" class:now={w.index === wordIdx} class:bk={w.isBacking}>
            {#if stickersEnabled && w.icon}
              <StageVectorIcon token={w.icon} variant="outline" size={34} />
            {/if}
            {w.index === wordIdx ? typedSlice(w.text, charFrac) : w.text}
          </span>
        {/each}
        <span class="vx-cursor accent"></span>
      </div>
    </div>

  {:else if templateId === 'storyboard'}
    <!-- Persistent chat stream + square cover pop-in + composer pill -->
    <div class="vx-sb-scene">
      <div class="vx-sb-stream">
        {#each prevLines.slice(-2) as pl (pl.index)}
          <div class="vx-sb-bubble prev">{pl.text}</div>
        {/each}
        {#if lineIdx % 3 === 1 && coverUrl}
          <div class="vx-sb-cover-card">
            <img src={coverUrl} alt="" />
            <div class="vx-sb-cover-cap">{activeWord?.text ?? ''}</div>
          </div>
        {/if}
        <div class="vx-sb-bubble me">
          {curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}
          <span class="vx-sb-now">{activeWord?.text ?? ''}</span>
        </div>
      </div>
      <div class="vx-sb-composer">
        <span class="vx-sb-typing">{typedSlice(activeWord?.text ?? '', charFrac)}</span>
        <b class="vx-sb-send">↑</b>
      </div>
    </div>

  {:else if templateId === 'portal'}
    <!-- 3D Z-tunnel: past pills keep mini ↗ badge; long active words tilt over straight wireframe rect -->
    <div class="vx-portal-scene">
      {#each curWords.slice(Math.max(0, wordIdx - 3), wordIdx) as pw (pw.index)}
        {@const age = wordIdx - pw.index}
        <div
          class="vx-portal-past"
          style="transform: translate3d({(age % 2 ? -1 : 1) * age * 14}px, {-age * 88}px, {-age * 160}px) scale({Math.max(0.54, 1 - age * 0.16)}); opacity: {Math.max(0.24, 0.8 - age * 0.2)}; filter: blur({Math.max(0, age * 0.9 - 0.3)}px);"
        >
          <span class="vx-portal-mini-arrow">↗</span>
          <span class="vx-portal-past-txt">{pw.text}</span>
        </div>
      {/each}
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-portal-hero" class:is-long={portalIsLong}>
            <span class="vx-portal-arrow">↗</span>
            <span class="vx-portal-pill" class:long={portalIsLong} class:rect={wordAgeMs < 110 && !portalIsLong}>
              {activeWord.text}
            </span>
            {#if stickersEnabled && activeWord.icon}
              <span class="vx-inline-badge"><StageVectorIcon token={activeWord.icon} variant="pixel" size={34} /></span>
            {/if}
          </div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'silverType'}
    <!-- White optical gallery vs pitch-black giant condensed spotlight -->
    <div class="vx-silver-scene" class:dark={silverDark}>
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-silver-word" data-ghost={activeWord.text}>
            {silverDark ? activeWord.text.toUpperCase() : activeWord.text}
          </div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'broadside'}
    <!-- Dual-action kinetic cut: left-panning pastel slab + giant 3D-extruded display word -->
    <div class="vx-broad-scene">
      {#if wordIdx > 0}
        <div class="vx-broad-prev-slab">
          {curWords.slice(Math.max(0, wordIdx - 2), wordIdx).map((w) => w.text.toUpperCase()).join(' ')}
        </div>
      {/if}
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-broad-hero">{activeWord.text.toUpperCase()}</div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'torque'}
    <!-- Isometric 3D corner pyramid of last 7 compact 1–2 word beats + 85ms horizontal whip smear -->
    <div class="vx-torque-scene">
      <div class="vx-torque-tower" class:whip={torqueWhip}>
        {#each torqueTiers as tier, idx (tier.id)}
          {@const dist = torqueTiers.length - 1 - idx}
          {@const face = idx % 2 === 0 ? 'left' : 'right'}
          {@const tierScale = Math.max(0.42, 1 - dist * 0.095)}
          {@const tierFit = calcWordFit(tier.text, 9, 0.54)}
          <div
            class="vx-torque-face {face}"
            class:active={dist === 0}
            style="font-size: calc(var(--vx-sz, 1) * clamp(30px, 6.8vw, 108px) * {(tierScale * tierFit).toFixed(3)}); opacity: {dist === 0 ? 1 : Math.max(0.28, 0.88 - dist * 0.1)};"
          >
            {tier.text.toUpperCase()}
          </div>
        {/each}
      </div>
    </div>

  {:else if templateId === 'constellation'}
    <!-- 4-mode VoxelVerse Celestial Choreography: curved textPath orbits, neon frame, dashed orbit, star-map lines -->
    <div class="vx-const-scene">
      <canvas bind:this={starCanvas} class="vx-star-cv"></canvas>
      {#if constMode === 0}
        <div class="vx-const-emblem">
          <div class="vx-const-art">
            {#if constellationArtIdx === 0}
              <svg viewBox="0 0 220 120" class="vx-cel-svg"><path d="M12 60 Q110 -8 208 60 Q110 128 12 60Z" fill="rgba(255,244,248,0.14)" stroke="#fff" stroke-width="3"/><circle cx="110" cy="60" r="24" fill="#fff"/><circle cx="110" cy="60" r="10" fill="#18101a"/></svg>
            {:else if constellationArtIdx === 1}
              <svg viewBox="0 0 220 160" class="vx-cel-svg"><circle cx="110" cy="80" r="42" fill="rgba(255,255,255,0.2)" stroke="#fff" stroke-width="3"/><ellipse cx="110" cy="80" rx="92" ry="22" transform="rotate(-18 110 80)" fill="none" stroke="#fff" stroke-width="3.5"/></svg>
            {:else if constellationArtIdx === 2}
              <svg viewBox="0 0 180 180" class="vx-cel-svg"><path d="M112 24 A66 66 0 1 0 144 134 A50 50 0 1 1 112 24Z" fill="rgba(255,255,255,0.24)" stroke="#fff" stroke-width="3"/></svg>
            {:else if constellationArtIdx === 3}
              <svg viewBox="0 0 220 140" class="vx-cel-svg"><path d="M14 108 C54 44 98 112 132 50 C156 12 190 48 206 108Z" fill="rgba(255,255,255,0.18)" stroke="#fff" stroke-width="3"/></svg>
            {:else if constellationArtIdx === 4}
              <svg viewBox="0 0 200 160" class="vx-cel-svg"><path d="M100 84 C60 22 18 46 38 92 C48 116 86 112 100 84Z M100 84 C140 22 182 46 162 92 C152 116 114 112 100 84Z" fill="rgba(255,255,255,0.2)" stroke="#fff" stroke-width="3"/></svg>
            {:else if constellationArtIdx === 5}
              <svg viewBox="0 0 240 160" class="vx-cel-svg"><line x1="12" y1="74" x2="96" y2="82" stroke="#fff" stroke-width="3"/><line x1="146" y1="78" x2="228" y2="56" stroke="#ff9ed8" stroke-width="2.5"/><line x1="148" y1="88" x2="228" y2="92" stroke="#fff" stroke-width="2.5"/><line x1="148" y1="98" x2="228" y2="128" stroke="#6ee7ff" stroke-width="2.5"/><polygon points="120,18 68,136 172,136" fill="rgba(255,255,255,0.14)" stroke="#fff" stroke-width="3"/></svg>
            {:else if constellationArtIdx === 6}
              <svg viewBox="0 0 180 180" class="vx-cel-svg"><circle cx="90" cy="90" r="68" fill="none" stroke="rgba(255,255,255,0.75)" stroke-width="2" stroke-dasharray="6 8"/><polygon points="90,34 116,90 90,146 64,90" fill="rgba(255,255,255,0.18)" stroke="#fff" stroke-width="2.5"/></svg>
            {:else}
              <svg viewBox="0 0 180 180" class="vx-cel-svg"><path d="M90 12 L102 72 L162 56 L112 90 L162 124 L102 108 L90 168 L78 108 L18 124 L68 90 L18 56 L78 72Z" fill="rgba(255,255,255,0.18)" stroke="#fff" stroke-width="2.5"/></svg>
            {/if}
          </div>
          <svg class="vx-const-orbit-svg" viewBox="0 0 520 520" aria-hidden="true">
            <defs>
              <path id="vx-ca-top" d="M 76,256 A 184,184 0 0,1 444,256" />
              <path id="vx-ca-bot" d="M 86,274 A 174,174 0 0,0 434,274" />
            </defs>
            <text class="vx-ca-text" dy="-6">
              <textPath href="#vx-ca-top" startOffset="50%" text-anchor="middle">{constTopTxt}</textPath>
            </text>
            {#if constBotTxt}
              <text class="vx-ca-text bot" dy="26">
                <textPath href="#vx-ca-bot" startOffset="50%" text-anchor="middle">{constBotTxt}</textPath>
              </text>
            {/if}
          </svg>
        </div>
      {:else if constMode === 1}
        <div class="vx-const-framed">
          {#if wordIdx > 0}
            <div class="vx-cf-prev">{curWords.slice(Math.max(0, wordIdx - 3), wordIdx).map((w) => w.text).join(' ')}</div>
          {/if}
          <div class="vx-cf-square" style="transform: rotate({lineIdx % 2 === 0 ? 14 : -16}deg);">
            <span class="vx-cf-word">{activeWord?.text ?? ''}</span>
          </div>
        </div>
      {:else if constMode === 2}
        <svg class="vx-const-dash-svg" viewBox="0 0 460 460" aria-hidden="true">
          <defs>
            <path id="vx-ca-ring" d="M 230,62 A 168,168 0 1,1 229.9,62" />
          </defs>
          <circle cx="230" cy="230" r="168" fill="none" stroke="rgba(255,255,255,0.48)" stroke-width="2" stroke-dasharray="10 14" />
          <text class="vx-ca-ring-text">
            <textPath href="#vx-ca-ring" startOffset="50%" text-anchor="middle">{constAllTxt}</textPath>
          </text>
        </svg>
      {:else}
        <div class="vx-const-map">
          <div class="vx-const-chroma" aria-hidden="true"></div>
          <svg class="vx-const-lines" viewBox="0 0 600 320" aria-hidden="true">
            {#each constSpoken.slice(0, 5) as _, i}
              {#if i > 0}
                {@const x1 = 90 + (i - 1) * 105}
                {@const y1 = (i - 1) % 2 === 0 ? 90 : 210}
                {@const x2 = 90 + i * 105}
                {@const y2 = i % 2 === 0 ? 90 : 210}
                <line x1={x1} y1={y1} x2={x2} y2={y2} stroke="rgba(255,255,255,0.62)" stroke-width="1.8" stroke-dasharray="5 5" />
              {/if}
              <circle cx={90 + i * 105} cy={i % 2 === 0 ? 90 : 210} r="4.5" fill="#fff" />
            {/each}
          </svg>
          <div class="vx-const-nodes">
            {#each constSpoken.slice(0, 5) as w, i (w.index)}
              <span
                class="vx-cn-w"
                class:now={w.index === wordIdx}
                style="left: {15 + i * 17.5}%; top: {i % 2 === 0 ? 28 : 66}%;"
              >
                <i class="vx-cn-star">✦</i>{w.text}
              </span>
            {/each}
          </div>
        </div>
      {/if}
    </div>

  {:else if templateId === 'fisheye' || templateId === 'fisheyeVisual'}
    <!-- High-DPI spherical hemisphere lens Canvas with 1–2 word rows & 4-layer vertical echo trail -->
    <div class="vx-lens-scene">
      <canvas bind:this={lensCanvas} class="vx-lens-cv"></canvas>
      {#if templateId === 'fisheyeVisual' && stickersEnabled}
        <div class="vx-lens-stamp">
          <StageVectorIcon token={primaryIcon} variant="stamp" size={56} />
        </div>
      {/if}
    </div>

  {:else if templateId === 'iris'}
    <!-- Deep breathing iris vignette + 3D perspective receding previous clause -->
    <div class="vx-iris-scene">
      <div class="vx-iris-crown">
        {#each curWords.slice(Math.max(0, wordIdx - 4), wordIdx) as pw, i (pw.index)}
          <span style="transform: rotate({(i - 1.5) * 14}deg) translateY(-8px);">{pw.text}</span>
        {/each}
      </div>
      <div class="vx-iris-row">
        {#if wordIdx > 0}
          <div class="vx-iris-recede">
            {curWords.slice(Math.max(0, wordIdx - 2), wordIdx).map((w) => w.text).join(' ')}
          </div>
        {/if}
        {#if activeWord}
          {#key `${lineIdx}:${wordIdx}`}
            <div class="vx-iris-hero">{activeWord.text}</div>
          {/key}
        {/if}
      </div>
    </div>

  {:else if templateId === 'scatter'}
    <!-- Rolling 6-slot center-anchored scatter nodes with spring-gliding wireframe [word]* box -->
    <div class="vx-scatter-scene" bind:this={scatterContainerEl}>
      <div bind:this={scatterBoxEl} class="vx-scatter-box"><i>*</i></div>
      {#each scatterSlice as w, i (w.index)}
        {@const pos = scatterPositions[i % scatterPositions.length]}
        {@const swFit = calcWordFit(w.text, 8, 0.48)}
        <span
          bind:this={scatterWordEls[`${w.index}`]}
          class="vx-scatter-w"
          class:shown={w.index <= wordIdx}
          class:now={w.index === wordIdx}
          style="left: {pos.x}%; top: {pos.y}%; --sw-fit: {swFit.toFixed(3)};"
        >{w.text}</span>
      {/each}
    </div>

  {:else if templateId === 'ship'}
    <!-- Keyed 3-slot vertical conveyor roll -->
    {#key `${lineIdx}:${wordIdx}`}
      <div class="vx-ship-scene">
        <div class="vx-ship-slot prev">{wordIdx > 0 ? curWords[wordIdx - 1]?.text ?? '' : prevLine?.words.slice(-1)[0]?.text ?? ''}</div>
        <div class="vx-ship-slot hero">{activeWord?.text ?? ''}</div>
        <div class="vx-ship-slot next">{curWords[wordIdx + 1]?.text ?? nextLine?.words[0]?.text ?? ''}</div>
      </div>
    {/key}

  {:else if templateId === 'typeset'}
    <!-- Clean editorial typography over live backdrop (zero gray flicker) + poster card / iOS handles -->
    <div class="vx-typeset-scene">
      {#if typesetIsCard && activeWord}
        <div class="vx-ts-poster-card">
          <span>{activeWord.text}</span>
        </div>
      {:else}
        {#if wordIdx > 0}
          <div class="vx-ts-lead">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}</div>
        {/if}
        {#if activeWord}
          <div class="vx-ts-box">
            <span class="vx-ts-h left"></span>
            <span class="vx-ts-txt">{activeWord.text}</span>
            <span class="vx-ts-h right"></span>
          </div>
          {#if stickersEnabled && activeWord.icon}
            <div class="vx-ts-badge"><StageVectorIcon token={activeWord.icon} variant="outline" size={30} /></div>
          {/if}
        {/if}
      {/if}
    </div>

  {:else if templateId === 'mosaic'}
    <!-- 5-shot VoxelVerse Mosaic choreography (switched per line, zero strobing) -->
    {#if mosaicMode === 0}
      <div class="vx-mosaic-wall">
        {#each [0, 1, 2, 3, 4] as r (r)}
          <div class="vx-mw-row" class:center={r === 2}>
            {#if r === 2}
              {#each curWords as w (w.index)}
                <span class="vx-mw-w" class:now={w.index === wordIdx}>{w.text}</span>
              {/each}
            {:else}
              {(curLine.text + ' · ').repeat(5)}
            {/if}
          </div>
        {/each}
      </div>
    {:else if mosaicMode === 1}
      <div class="vx-mosaic-ribbon-wrap">
        <div class="vx-mosaic-ribbon" style="transform: rotate({wordIdx % 2 === 0 ? 0 : -3.5}deg);">
          <span>{activeWord?.text ?? curLine.text}</span>
        </div>
      </div>
    {:else if mosaicMode === 2}
      <div class="vx-mosaic-ring-wrap">
        <svg class="vx-mosaic-ring-svg" viewBox="0 0 420 420" aria-hidden="true">
          <defs>
            <path id="vx-mos-circle" d="M 210,68 A 142,142 0 1,1 209.9,68" />
          </defs>
          <text class="vx-mos-ring-txt">
            <textPath href="#vx-mos-circle" startOffset="50%" text-anchor="middle">{curLine.text} · {curLine.text}</textPath>
          </text>
        </svg>
        <div class="vx-mos-ring-center">{activeWord?.text ?? ''}</div>
      </div>
    {:else if mosaicMode === 3}
      <div class="vx-mosaic-split">
        <div class="vx-ms-top-bg" aria-hidden="true"></div>
        <div class="vx-ms-word top-half">{activeWord?.text ?? ''}</div>
        <div class="vx-ms-word bot-half">{activeWord?.text ?? ''}</div>
      </div>
    {:else}
      <div class="vx-mosaic-scene">
        <div class="vx-mosaic-morse top"><span></span><span></span><span></span><span></span><span></span></div>
        <svg class="vx-mos-ast-svg a1" viewBox="0 0 100 100" aria-hidden="true">
          <g fill="currentColor">
            <rect x="44" y="6" width="12" height="88" rx="3" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(45 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(90 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(135 50 50)" />
          </g>
        </svg>
        <svg class="vx-mos-ast-svg a2" viewBox="0 0 100 100" aria-hidden="true">
          <g fill="currentColor">
            <rect x="44" y="6" width="12" height="88" rx="3" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(45 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(90 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(135 50 50)" />
          </g>
        </svg>
        <svg class="vx-mos-ast-svg a3" viewBox="0 0 100 100" aria-hidden="true">
          <g fill="currentColor">
            <rect x="44" y="6" width="12" height="88" rx="3" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(45 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(90 50 50)" />
            <rect x="44" y="6" width="12" height="88" rx="3" transform="rotate(135 50 50)" />
          </g>
        </svg>
        <div class="vx-mosaic-hero">{typedSlice(activeWord?.text ?? '', charFrac)}</div>
        <div class="vx-mosaic-morse bot"><span></span><span></span><span></span><span></span><span></span></div>
      </div>
    {/if}

  {:else if templateId === 'hinge'}
    <!-- Sliding 4-word mechanical corner-pivot swing -->
    <div class="vx-hinge-scene">
      {#each curWords.slice(Math.max(0, wordIdx - 3), wordIdx + 1) as w (w.index)}
        <span
          class="vx-hinge-w {w.index % 2 === 0 ? 'piv-l' : 'piv-r'}"
          class:now={w.index === wordIdx}
          style="rotate: {(w.index % 2 === 0 ? -9 : 7) + (wordIdx - w.index) * -1.8}deg;"
        >{w.text.toUpperCase()}</span>
      {/each}
    </div>

  {:else if templateId === 'prism'}
    <!-- White top lead + tilted 3D-extruded hero + 3 twinkling corner sparkles -->
    <div class="vx-prism-scene">
      <div class="vx-prism-lead">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}</div>
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-prism-wrap">
            <svg class="vx-spark s1" viewBox="0 0 24 24"><path d="M12 1 L14.8 9.2 L23 12 L14.8 14.8 L12 23 L9.2 14.8 L1 12 L9.2 9.2Z"/></svg>
            <svg class="vx-spark s2" viewBox="0 0 24 24"><path d="M12 1 L14.8 9.2 L23 12 L14.8 14.8 L12 23 L9.2 14.8 L1 12 L9.2 9.2Z"/></svg>
            <svg class="vx-spark s3" viewBox="0 0 24 24"><path d="M12 1 L14.8 9.2 L23 12 L14.8 14.8 L12 23 L9.2 14.8 L1 12 L9.2 9.2Z"/></svg>
            <div class="vx-prism-hero" data-echo={activeWord.text}>{activeWord.text}</div>
            {#if stickersEnabled && activeWord.icon}
              <span class="vx-prism-icon"><StageVectorIcon token={activeWord.icon} variant="stamp" size={38} /></span>
            {/if}
          </div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'echo'}
    <!-- Top lead + 5 concentric downward-fading zoom-ray ghost layers -->
    <div class="vx-echo-scene">
      <div class="vx-echo-lead">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}</div>
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-echo-stack">
            {#each [5, 4, 3, 2, 1] as layer (layer)}
              <span
                class="vx-echo-ray"
                style="transform: translateY({layer * 11}px) scale({(1 + layer * 0.068).toFixed(3)}); opacity: {(0.40 - layer * 0.068).toFixed(3)};"
              >{activeWord.text}</span>
            {/each}
            <div class="vx-echo-hero">{activeWord.text}</div>
          </div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'glide'}
    <!-- Smooth 2-tier rounded italic joining onto one horizontal baseline on short pairs -->
    <div class="vx-glide-scene" class:inline={glideInline}>
      {#if wordIdx > 0}
        <div class="vx-glide-lead">{curWords.slice(Math.max(0, wordIdx - 2), wordIdx).map((w) => w.text).join(' ')}</div>
      {/if}
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-glide-hero" data-echo={activeWord.text}>{activeWord.text}</div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'slant'}
    <div class="vx-slant-scene">
      <div class="vx-slant-lead">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}</div>
      <div class="vx-slant-tape">{typedSlice(activeWord?.text ?? '', charFrac)}</div>
    </div>

  {:else if templateId === 'elastic'}
    <!-- -5deg white lead + white-stroked dark ink over tight -6deg pastel tape + // comic ticks -->
    <div class="vx-elastic-scene">
      {#if wordIdx > 0}
        <div class="vx-el-lead">{curWords.slice(0, wordIdx).map((w) => w.text).join(' ')}</div>
      {/if}
      {#if activeWord}
        {#key `${lineIdx}:${wordIdx}`}
          <div class="vx-el-wrap">
            <span class="vx-el-ticks" aria-hidden="true"><i></i><i></i></span>
            <div class="vx-el-slab">{activeWord.text}</div>
            {#if stickersEnabled && activeWord.icon}
              <span class="vx-el-badge"><StageVectorIcon token={activeWord.icon} variant="pixel" size={32} /></span>
            {/if}
          </div>
        {/key}
      {/if}
    </div>

  {:else if templateId === 'stomp'}
    <!-- Beat impact pastel card on final word; sliding 4-word diagonal stomp stack otherwise -->
    {#if stompIsCard && activeWord}
      {#key `${lineIdx}:${wordIdx}`}
        <div class="vx-stomp-card">
          <div class="vx-stomp-card-txt">{activeWord.text}</div>
        </div>
      {/key}
    {:else}
      <div class="vx-stomp-scene">
        {#each curWords.slice(Math.max(0, wordIdx - 3), wordIdx + 1) as w (w.index)}
          <span class="vx-stomp-w" class:now={w.index === wordIdx} style="rotate: {w.index % 2 === 0 ? -7 : 4}deg;">{w.text.toUpperCase()}</span>
        {/each}
      </div>
    {/if}

  {:else if templateId === 'flex'}
    <!-- Rubber squash-and-stretch sliding word cluster -->
    <div class="vx-flex-scene">
      {#each curWords.slice(Math.max(0, wordIdx - 3), wordIdx + 1) as w (w.index)}
        <span class="vx-flex-w" class:now={w.index === wordIdx}>{w.text}</span>
      {/each}
    </div>

  {:else if templateId === 'warp'}
    <!-- Contrast-safe flash on real beat drops only (no strobing) -->
    <div class="vx-warp-scene" class:flash={warpFlash}>
      {#if activeWord}
        <div class="vx-warp-hero">{activeWord.text}</div>
      {/if}
    </div>

  {:else}
    <!-- recoil: -7deg 3-tier thick-outlined stacked cluster + diagonal down-right smear exit -->
    <div class="vx-recoil-scene">
      {#key `${lineIdx}:${wordIdx}`}
        <div class="vx-recoil-cluster" class:smear={recoilSmear}>
          {#if wordIdx >= 2}
            <div class="vx-recoil-tier t0">{curWords[wordIdx - 2]?.text.toUpperCase()}</div>
          {/if}
          {#if wordIdx >= 1}
            <div class="vx-recoil-tier t1">{curWords[wordIdx - 1]?.text.toUpperCase()}</div>
          {/if}
          {#if activeWord}
            <div class="vx-recoil-tier t2">
              {wordAgeMs < 110 ? typedSlice(activeWord.text.toUpperCase(), Math.max(0.55, charFrac)) : activeWord.text.toUpperCase()}
            </div>
          {/if}
        </div>
      {/key}
    </div>
  {/if}
</div>

<style>
  .vx-stage {
    position: fixed;
    inset: 0;
    z-index: 9;
    pointer-events: none;
    overflow: hidden;
    display: grid;
    place-items: center;
    padding: 6vh 5vw 12vh;
    box-sizing: border-box;
    font-family: var(--dws-font, 'SF Pro Display', system-ui, sans-serif);
    transition: opacity 0.16s ease, transform 0.16s ease;
  }
  .vx-stage.vx-exiting {
    opacity: 0.3;
    transform: scale(0.97) translateY(-8px);
  }
  .vx-empty { text-align: center; color: #fff; opacity: 0.72; max-width: 82vw; }
  .vx-empty-title { font-size: clamp(28px, 4vw, 52px); font-weight: 800; overflow-wrap: anywhere; }
  .vx-empty-artist { font-size: 16px; margin-top: 6px; opacity: 0.7; }

  /* ── Shared Paper / Dark backdrops ── */
  .vx-paper {
    position: fixed; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center;
    padding: 8vh 6vw 13vh; box-sizing: border-box;
    background: radial-gradient(circle at 50% 48%, #f4f1f2 0%, #dedadd 68%, #c9c4c8 100%);
    color: #161418;
  }
  .vx-dark-spot {
    position: fixed; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 20px;
    padding: 8vh 6vw 13vh; box-sizing: border-box;
    background: radial-gradient(circle at 50% 46%, #241920 0%, #0d0c10 74%);
    color: #fff;
  }

  /* ── 1. HIGHLIGHTER (pixel-by-pixel pill marker sweep) ── */
  .vx-hl-backdrop {
    position: fixed; inset: 0; overflow: hidden;
    background: radial-gradient(circle at 50% 50%, rgba(255,255,255,0.45), rgba(0,0,0,0.08)), #ece8e0;
  }
  .vx-hl-page {
    position: absolute; left: 7vw; right: 7vw; top: 0; padding-bottom: 22vh;
    font: 500 calc(var(--vx-sz, 1) * clamp(26px, 3.6vw, 52px)) / 1.52 'New York', Georgia, serif;
    color: rgba(20, 18, 22, 0.34);
    text-align: left;
    overflow-wrap: break-word;
    word-break: break-word;
    will-change: transform, filter;
  }
  .vx-hl-line.active { color: rgba(20, 18, 22, 0.9); }
  .vx-hl-w {
    display: inline-block; padding: 0.02em 0.12em; border-radius: 999px;
    transition: background-color 0.16s ease, color 0.14s ease;
  }
  .vx-hl-w.past {
    color: #161214;
    background: color-mix(in srgb, var(--vv-hi, #cc918e) 42%, transparent);
    padding: 0.02em 0.22em;
  }
  .vx-hl-w.now {
    background: linear-gradient(
      90deg,
      var(--vv-hi, #cc918e) 0%,
      var(--vv-hi, #cc918e) var(--hl-pct, 100%),
      rgba(204, 145, 142, 0.18) var(--hl-pct, 100%)
    );
    color: #161214;
    padding: 0.03em 0.26em;
    border-radius: 999px;
    box-shadow: 0 8px 22px rgba(0,0,0,0.12);
  }

  /* ── 2. CLIPPINGS (full-bleed newsprint sheet, rect-delta centered camera) ── */
  .vx-clip-vignette {
    position: fixed; inset: 0; overflow: hidden;
    background: radial-gradient(circle at 50% 50%, #f4f2f4 0%, #dfdcdf 58%, #9c979f 100%);
  }
  .vx-clip-edge {
    position: fixed; inset: 0; pointer-events: none;
    box-shadow: inset 0 0 140px rgba(10, 8, 14, 0.62);
  }
  .vx-clip-sheet {
    position: absolute; left: 0; top: 0;
    width: min(76vw, 920px);
    display: flex; flex-direction: column; gap: 22px; align-items: center;
    padding: 40px 24px;
    box-sizing: border-box;
    will-change: transform;
  }
  .vx-clip-row {
    display: flex; flex-wrap: wrap; justify-content: center; gap: 0.16em 0.3em;
    text-align: center; width: 100%;
    font-size: calc(var(--vx-sz, 1) * clamp(28px, 4.1vw, 58px));
    font-weight: 800; color: #161418;
  }
  .vx-clip-w { padding: 0.04em 0.18em; border-radius: 6px; transition: background 0.12s ease, transform 0.14s ease; }
  .vx-clip-w.now { background: var(--vv-hi, #cc918e); color: #141014; transform: rotate(-2deg) scale(1.06); }

  /* ── 3. FOLLOW FOCUS (true centered 3D rack-focus camera) ── */
  .vx-ff-stage { position: fixed; inset: 0; overflow: hidden; }
  .vx-ff-plane {
    position: absolute; left: 0; top: 0;
    display: flex; flex-direction: column; gap: 26px; align-items: flex-start;
    padding: 60px 80px;
    will-change: transform;
  }
  .vx-ff-row {
    display: flex; flex-wrap: wrap; gap: 0.16em 0.32em; max-width: min(80vw, 980px);
    font-size: calc(var(--vx-sz, 1) * clamp(34px, 5.4vw, 84px)); font-weight: 800;
  }
  .vx-ff-w {
    color: var(--vv-text, #eed8dc); -webkit-text-stroke: 1.5px rgba(16,12,16,0.7);
    paint-order: stroke fill;
    transition: filter 0.18s ease, opacity 0.18s ease, color 0.16s ease;
  }
  .vx-ff-w.now { color: var(--vv-hi, #cc918e); transform: scale(1.08); }

  /* ── 4. ARCADE ── */
  .vx-orbit-ring { position: absolute; width: min(74vw, 880px); height: min(58vh, 450px); animation: vxSpin 24s linear infinite; }
  .vx-orb-node { position: absolute; transform: translate(-50%, -50%); }
  .vx-orb-dot { display: block; width: 18px; height: 18px; border-radius: 50%; background: #161418; }
  .vx-arc-type {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(30px, 4.5vw, 70px));
    font-weight: 700; display: flex; flex-wrap: wrap; justify-content: center; gap: 0.2em;
    max-width: 72vw; text-align: center;
  }
  .vx-arc-w.now { color: var(--vv-hi, #995858); }
  .vx-cursor { display: inline-block; width: 0.42em; height: 0.88em; background: #161418; vertical-align: -0.1em; animation: vxBlink 0.7s steps(1,end) infinite; }
  .vx-cursor.light { background: #fff; }
  .vx-cursor.accent { background: var(--vv-hi, #cc918e); }
  .vx-star-badge { position: relative; width: 200px; height: 200px; display: grid; place-items: center; }
  .vx-four-star { width: 100%; height: 100%; fill: var(--vv-hi, #cc918e); animation: vxSpin 10s linear infinite; }
  .vx-star-icon { position: absolute; }
  .vx-arc-dark-text {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(32px, 4.8vw, 72px));
    font-weight: 800; display: flex; flex-wrap: wrap; justify-content: center;
    gap: 0.22em; align-items: center; max-width: 84vw; text-align: center;
  }
  .vx-arc-dark-text .now { color: var(--vv-hi, #cc918e); }
  .vx-paper.ruled { background-image: repeating-linear-gradient(0deg, transparent, transparent 43px, rgba(20,18,22,0.1) 44px), radial-gradient(circle at 50% 48%, #f4f1f2 0%, #dedadd 100%); }
  .vx-notebook-row {
    display: flex; gap: 0.28em; flex-wrap: wrap; justify-content: center;
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(34px, 4.8vw, 74px));
    font-weight: 800; max-width: 84vw;
  }
  .vx-nb-w { opacity: 0.3; padding: 0.04em 0.16em; }
  .vx-nb-w.past { opacity: 0.85; }
  .vx-nb-w.now { opacity: 1; border: 3px solid #161418; background: rgba(255,255,255,0.65); }
  .vx-echo-serif { font: italic 500 calc(var(--vx-wfit, 1) * clamp(30px, 4.5vw, 68px)) 'New York', Georgia, serif; opacity: 0.2; max-width: 86vw; overflow-wrap: anywhere; }
  .vx-arc-mid {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(34px, 5vw, 76px));
    font-weight: 800; display: flex; flex-wrap: wrap; justify-content: center;
    gap: 0.22em; align-items: center; max-width: 84vw; text-align: center;
  }
  .vx-oval-wrap {
    display: flex; flex-wrap: wrap; justify-content: center; gap: 0.26em; max-width: 84vw;
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(34px, 5vw, 76px)); font-weight: 800;
  }
  .vx-oval-w { position: relative; display: inline-block; padding: 0.05em 0.16em; }
  .vx-pencil-oval { position: absolute; inset: -14% -16%; width: 132%; height: 128%; color: var(--vv-hi, #cc918e); overflow: visible; }
  .vx-pencil-oval ellipse {
    stroke-dasharray: 460;
    stroke-dashoffset: 460;
    animation: vxOvalDraw 0.26s ease-out forwards;
  }

  /* ── 5. CUTSCENE ── */
  .vx-map-scene { position: fixed; inset: 0; background: #0e1017; overflow: hidden; }
  .vx-map-plane {
    position: absolute; inset: -10vh -10vw;
    background: linear-gradient(rgba(195,205,255,0.09) 1px, transparent 1px), linear-gradient(90deg, rgba(195,205,255,0.09) 1px, transparent 1px), #0e1017;
    background-size: 58px 58px;
    transform: perspective(700px) rotateX(48deg);
  }
  .vx-map-route { position: absolute; left: 18%; right: 20%; top: 48%; height: 4px; background: var(--vv-hi, #cc918e); box-shadow: 0 0 18px var(--vv-hi, #cc918e); }
  .vx-map-dot {
    position: absolute; top: 48%; width: 18px; height: 18px; border-radius: 50%;
    background: #38bdf8; box-shadow: 0 0 22px #38bdf8; transform: translate(-50%,-50%);
    transition: left 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .vx-map-pin {
    position: absolute; left: 58%; top: 47%; width: 22px; height: 22px;
    border-radius: 50% 50% 50% 0; background: #ff2d55;
    transform: translate(-50%,-100%) rotate(-45deg); box-shadow: 0 0 24px #ff2d55;
    animation: vxPinBounce 1.1s ease-in-out infinite;
  }
  .vx-map-card {
    position: absolute; left: 6vw; right: 6vw; bottom: 16vh; max-width: 80vw;
    background: rgba(14,16,24,0.9); border-left: 5px solid #ff2d55; border-radius: 10px;
    padding: 14px 22px; color: #fff; box-sizing: border-box;
  }
  .vx-map-tag { font: 700 10px monospace; letter-spacing: 0.14em; color: #ff2d55; }
  .vx-map-text {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(22px, 3.2vw, 44px));
    font-weight: 800; display: flex; flex-wrap: wrap; gap: 0.22em;
  }
  .vx-pol-fan { position: relative; width: 270px; height: 270px; margin-bottom: 18px; }
  .vx-pol { position: absolute; inset: 0; padding: 10px 10px 28px; background: #fff; border-radius: 4px; box-shadow: 0 22px 54px rgba(0,0,0,0.42); }
  .vx-pol img { width: 100%; height: 100%; object-fit: cover; }
  .vx-pol.p1 { transform: rotate(-10deg) translate(-18px, 6px); }
  .vx-pol.p2 { transform: rotate(8deg) translate(16px, -4px); }
  .vx-pol.p3 { transform: rotate(-1deg); }
  .vx-pol-cap {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(26px, 3.8vw, 52px));
    font-weight: 900; display: flex; flex-wrap: wrap; justify-content: center; gap: 0.22em; max-width: 84vw;
  }
  .vx-tilt-wall { overflow: hidden; }
  .vx-tilt-grid { transform: rotate(-7deg); display: flex; flex-direction: column; gap: 10px; width: 120vw; text-align: center; align-items: center; }
  .vx-tilt-row { font-size: clamp(24px, 3.6vw, 48px); font-weight: 800; color: rgba(20,18,22,0.2); white-space: nowrap; }
  .vx-tilt-row.center { white-space: normal; max-width: 84vw; }
  .vx-tilt-pill {
    display: inline-block; max-width: 82vw; overflow-wrap: anywhere;
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(26px, 3.8vw, 50px));
    background: var(--vv-hi, #cc918e); color: #161014; padding: 0.14em 0.56em; border-radius: 999px;
    box-shadow: 0 12px 32px rgba(0,0,0,0.24);
  }
  .vx-paper.imsg { justify-content: flex-end; gap: 16px; padding: 8vh 6vw 14vh; }
  .vx-imsg-stack { display: flex; flex-direction: column; gap: 10px; width: min(76vw, 680px); }
  .vx-imsg-bub { padding: 12px 20px; border-radius: 22px; font-size: clamp(19px, 2.6vw, 32px); font-weight: 700; max-width: 84%; overflow-wrap: anywhere; }
  .vx-imsg-bub.other { align-self: flex-start; background: rgba(20,18,22,0.1); }
  .vx-imsg-bub.me { align-self: flex-end; background: var(--vv-hi, #cc918e); color: #161014; }
  .vx-imsg-bar { width: min(76vw, 680px); height: 54px; border-radius: 999px; background: #fff; display: flex; align-items: center; justify-content: space-between; padding: 0 10px 0 22px; font-size: 22px; font-weight: 700; box-shadow: 0 12px 32px rgba(0,0,0,0.2); }
  .vx-imsg-typing { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vx-caret { display: inline-block; width: 2.5px; height: 22px; background: #2563eb; margin-left: 2px; vertical-align: -4px; animation: vxBlink 0.7s steps(1,end) infinite; }
  .vx-imsg-send { flex: 0 0 auto; width: 38px; height: 38px; border-radius: 50%; background: #2563eb; color: #fff; display: grid; place-items: center; }
  .vx-sel-line {
    display: flex; flex-wrap: wrap; justify-content: center; gap: 0.24em; max-width: 86vw;
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(34px, 5.4vw, 88px)); font-weight: 900;
  }
  .vx-sel-w.now { background: var(--vv-hi, #cc918e); padding: 0.04em 0.22em; border-left: 4px solid #161014; border-right: 4px solid #161014; }

  /* ── 6. SCRIPT ── */
  .vx-script-scene { display: flex; flex-direction: column; align-items: center; gap: 16px; max-width: 88vw; }
  .vx-script-prev { font-size: clamp(18px, 2.5vw, 32px); color: rgba(255,255,255,0.44); filter: blur(1.2px); font-weight: 600; text-align: center; max-width: 84vw; overflow-wrap: anywhere; }
  .vx-script-active {
    display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 0.08em;
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(30px, 4.6vw, 72px));
    font-weight: 800; color: #fff; max-width: 86vw; text-align: center;
  }
  .vx-script-slash { color: var(--vv-hi, #cc918e); margin-right: 0.2em; }
  .vx-script-dot { color: rgba(255,255,255,0.5); }
  .vx-script-w { display: inline-flex; align-items: center; gap: 0.16em; }
  .vx-script-w.now { color: var(--vv-hi, #cc918e); }
  .vx-script-w.bk { opacity: 0.68; font-size: 0.78em; }

  /* ── 7. STORYBOARD ── */
  .vx-sb-scene { display: flex; flex-direction: column; align-items: center; justify-content: flex-end; gap: 16px; width: min(76vw, 660px); height: 70vh; }
  .vx-sb-stream { display: flex; flex-direction: column; align-items: center; gap: 12px; width: 100%; }
  .vx-sb-bubble { padding: 12px 22px; border-radius: 22px; font-size: clamp(19px, 2.6vw, 32px); font-weight: 700; box-shadow: 0 12px 30px rgba(0,0,0,0.3); max-width: 90%; overflow-wrap: anywhere; }
  .vx-sb-bubble.prev { background: rgba(255,255,255,0.82); color: #161418; opacity: 0.7; }
  .vx-sb-bubble.me { background: var(--vv-hi, #cc918e); color: #161014; }
  .vx-sb-cover-card { position: relative; width: 196px; height: 196px; border-radius: 18px; overflow: hidden; box-shadow: 0 22px 54px rgba(0,0,0,0.48); }
  .vx-sb-cover-card img { width: 100%; height: 100%; object-fit: cover; }
  .vx-sb-cover-cap { position: absolute; inset: 0; display: grid; place-items: center; font-size: calc(var(--vx-wfit, 1) * 32px); font-weight: 900; color: #fff; text-shadow: 0 6px 20px rgba(0,0,0,0.75); }
  .vx-sb-composer { width: 100%; height: 50px; border-radius: 999px; background: rgba(255,255,255,0.95); display: flex; align-items: center; justify-content: space-between; padding: 0 8px 0 22px; font-size: 20px; font-weight: 700; color: #161418; box-shadow: 0 14px 36px rgba(0,0,0,0.32); }
  .vx-sb-typing { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .vx-sb-send { flex: 0 0 auto; width: 36px; height: 36px; border-radius: 50%; background: var(--vv-hi, #cc918e); color: #161014; display: grid; place-items: center; }

  /* ── 8. PORTAL (mini ↗ ghost pills + wireframe backing rect for long words) ── */
  .vx-portal-scene { position: relative; width: 100vw; height: 100vh; display: grid; place-items: center; perspective: 900px; }
  .vx-portal-past {
    position: absolute; display: inline-flex; align-items: center; gap: 10px;
    font-size: clamp(24px, 3.6vw, 54px); font-weight: 700;
    padding: 0.1em 0.52em 0.1em 0.16em; border-radius: 999px;
    background: rgba(255,255,255,0.12); border: 1.5px solid rgba(255,255,255,0.28); color: #fff;
    max-width: 82vw;
    transition: transform 0.24s cubic-bezier(0.2,1.2,0.36,1), opacity 0.22s ease;
  }
  .vx-portal-mini-arrow {
    width: 0.9em; height: 0.9em; border-radius: 50%;
    background: rgba(255,255,255,0.22); color: #fff;
    display: grid; place-items: center; font-size: 0.58em; font-weight: 900; flex: 0 0 auto;
  }
  .vx-portal-past-txt { overflow-wrap: anywhere; }
  .vx-portal-hero {
    position: relative; display: inline-flex; align-items: center; gap: 14px; max-width: 88vw;
    animation: vxPop 0.22s cubic-bezier(0.18,1.5,0.34,1) both;
  }
  .vx-portal-arrow {
    flex: 0 0 auto; width: clamp(46px, 5vw, 64px); height: clamp(46px, 5vw, 64px);
    border-radius: 50%; background: var(--vv-hi, #cc918e); color: #161014; border: 2px solid #2b1e1e;
    display: grid; place-items: center; font-size: clamp(24px, 2.8vw, 32px); font-weight: 900;
    box-shadow: 0 12px 30px rgba(0,0,0,0.38);
  }
  .vx-portal-pill {
    position: relative; max-width: 72vw; text-align: center; overflow-wrap: anywhere;
    padding: 0.14em 0.52em; border-radius: 999px;
    background: var(--vv-hi, #cc918e); color: #161014; border: 2.5px solid #2b1e1e;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(38px, 6.8vw, 112px)); font-weight: 900;
    box-shadow: 0 0 0 4px rgba(255,255,255,0.22), 0 22px 54px rgba(0,0,0,0.44);
    transition: border-radius 0.12s ease, transform 0.12s ease;
  }
  .vx-portal-pill.rect { border-radius: 14px; transform: rotate(-3.5deg) scale(0.95); }
  .vx-portal-pill.long {
    border-radius: 14px;
    transform: rotate(-4deg);
    box-shadow: 0 22px 54px rgba(0,0,0,0.44);
  }
  .vx-portal-pill.long::before {
    content: '';
    position: absolute;
    inset: -7px -10px;
    border: 1.5px solid rgba(255, 248, 244, 0.72);
    border-radius: 6px;
    transform: rotate(4deg);
    pointer-events: none;
  }

  /* ── 9. SILVER TYPE ── */
  .vx-silver-scene { position: fixed; inset: 0; display: grid; place-items: center; background: #fff; color: #141216; padding: 6vh 5vw 12vh; box-sizing: border-box; }
  .vx-silver-scene.dark { background: #070709; color: #fff; }
  .vx-silver-word {
    position: relative; max-width: 88vw; text-align: center; overflow-wrap: anywhere;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(52px, 10.6vw, 174px));
    font-weight: 900; letter-spacing: -0.04em; animation: vxPop 0.18s ease-out both;
  }
  .vx-silver-word::before { content: attr(data-ghost); position: absolute; left: 50%; top: 50%; transform: translate(-50%,-50%) scale(1.75, 2.3); opacity: 0.1; white-space: nowrap; pointer-events: none; }

  /* ── 10. BROADSIDE (left-panning pastel slab + giant 3D-extruded display word) ── */
  .vx-broad-scene {
    position: fixed; inset: 0; display: flex; flex-direction: column;
    align-items: center; justify-content: center; gap: 18px;
    padding: 8vh 5vw 13vh; box-sizing: border-box; overflow: hidden;
  }
  .vx-broad-prev-slab {
    align-self: flex-start;
    padding: 0.1em 0.38em;
    background: var(--vv-hi, #cc918e);
    color: #141014;
    border: 2px solid #2b2024;
    font-size: calc(var(--vx-sz, 1) * clamp(28px, 4.4vw, 66px));
    font-weight: 900;
    line-height: 0.96;
    rotate: -5deg;
    box-shadow: 5px 5px 0 #241c1f, 0 18px 36px rgba(0,0,0,0.42);
    max-width: 78vw;
    overflow-wrap: anywhere;
    animation: vxBroadPan 0.28s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  .vx-broad-hero {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(62px, 13.5vw, 220px));
    font-weight: 900;
    line-height: 0.88;
    letter-spacing: -0.04em;
    color: var(--vv-hi, #cc918e);
    text-align: center;
    max-width: 90vw;
    overflow-wrap: anywhere;
    text-shadow:
      3px 3px 0 #24191c,
      6px 6px 0 #24191c,
      9px 9px 0 #24191c,
      12px 12px 0 #24191c,
      0 26px 52px rgba(0,0,0,0.5);
    animation: vxPop 0.2s cubic-bezier(0.18, 1.45, 0.34, 1) both;
  }

  /* ── 11. TORQUE (isometric 3D corner pyramid + 85ms whip smear) ── */
  .vx-torque-scene { perspective: 1100px; width: 92vw; display: grid; place-items: center; }
  .vx-torque-tower {
    display: grid; grid-template-columns: 1fr 1fr; gap: 4px 0;
    width: min(88vw, 1080px); align-items: end;
    transform-style: preserve-3d;
    transition: transform 0.2s cubic-bezier(0.2,1.2,0.36,1);
  }
  .vx-torque-tower.whip .vx-torque-face {
    text-shadow:
      -24px 0 8px rgba(255,232,232,0.35),
      -12px 0 4px rgba(255,232,232,0.5),
      12px 0 4px rgba(204,145,142,0.5),
      24px 0 8px rgba(204,145,142,0.35);
  }
  .vx-torque-face {
    font-weight: 900; line-height: 0.96; color: rgba(255,236,236,0.92);
    text-shadow: 0 10px 24px rgba(0,0,0,0.48);
    max-width: 44vw; overflow-wrap: anywhere;
  }
  .vx-torque-face.left {
    grid-column: 1; justify-self: end; text-align: right;
    transform-origin: right center;
    transform: rotateY(-32deg) skewY(-12deg);
    padding-right: 10px;
  }
  .vx-torque-face.right {
    grid-column: 2; justify-self: start; text-align: left;
    transform-origin: left center;
    transform: rotateY(32deg) skewY(12deg);
    padding-left: 10px;
  }
  .vx-torque-face.active { color: var(--vv-hi, #cc918e); }

  /* ── 12. CONSTELLATION (4-mode celestial choreography) ── */
  .vx-const-scene { position: fixed; inset: 0; display: grid; place-items: center; padding: 6vh 5vw 12vh; box-sizing: border-box; }
  .vx-star-cv { position: fixed; inset: 0; width: 100vw; height: 100vh; }
  .vx-const-emblem { position: relative; width: min(68vmin, 520px); height: min(68vmin, 520px); display: grid; place-items: center; }
  .vx-const-art { position: relative; z-index: 2; }
  .vx-cel-svg { width: clamp(140px, 20vw, 240px); height: auto; filter: drop-shadow(0 0 24px rgba(255,255,255,0.48)); }
  .vx-const-orbit-svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; z-index: 3; }
  .vx-ca-text {
    font-size: 38px; font-weight: 800; fill: rgba(255,255,255,0.18);
    stroke: #fff; stroke-width: 1.8px; paint-order: stroke fill;
    filter: drop-shadow(0 0 10px rgba(255,244,248,0.55));
  }
  .vx-ca-text.bot { fill: rgba(255,220,232,0.22); stroke: var(--vv-hi, #cc918e); }
  .vx-const-framed { position: relative; display: flex; flex-direction: column; align-items: center; gap: 18px; }
  .vx-cf-prev {
    font-size: clamp(22px, 3vw, 40px); font-weight: 700; color: rgba(255,255,255,0.62);
    transform: rotate(-10deg) translateX(-10vw); max-width: 72vw; text-align: center;
  }
  .vx-cf-square {
    width: clamp(170px, 28vmin, 270px); height: clamp(170px, 28vmin, 270px);
    display: grid; place-items: center; padding: 16px; box-sizing: border-box;
    border: 2.5px solid rgba(255,255,255,0.92);
    box-shadow: 0 0 22px rgba(255,255,255,0.55), inset 0 0 18px rgba(255,255,255,0.28);
    transition: transform 0.28s cubic-bezier(0.2, 1.3, 0.35, 1);
  }
  .vx-cf-word {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(32px, 4.6vw, 68px));
    font-weight: 900; color: rgba(255,255,255,0.2); -webkit-text-stroke: 2px #fff; paint-order: stroke fill;
    text-align: center; overflow-wrap: anywhere;
  }
  .vx-const-dash-svg { width: min(68vmin, 460px); height: min(68vmin, 460px); overflow: visible; animation: vxSpin 26s linear infinite; }
  .vx-ca-ring-text {
    font-size: 32px; font-weight: 800; fill: #fff;
    filter: drop-shadow(0 0 10px var(--vv-hi, #cc918e));
  }
  .vx-const-map { position: relative; width: min(86vw, 920px); height: min(52vh, 400px); }
  .vx-const-chroma {
    position: absolute; left: 50%; top: 50%; width: 220px; height: 220px; border-radius: 50%;
    transform: translate(-50%, -50%);
    background: conic-gradient(from 0deg, #ff5ca8, #facc15, #4ade80, #38bdf8, #a855f7, #ff5ca8);
    opacity: 0.2; filter: blur(28px);
  }
  .vx-const-lines { position: absolute; inset: 0; width: 100%; height: 100%; }
  .vx-const-nodes { position: relative; width: 100%; height: 100%; }
  .vx-cn-w {
    position: absolute; transform: translate(-50%, -50%);
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(28px, 4.2vw, 64px));
    font-weight: 800; color: rgba(255,255,255,0.78); white-space: nowrap;
    text-shadow: 0 0 18px rgba(255,255,255,0.45);
  }
  .vx-cn-w.now { color: var(--vv-hi, #cc918e); -webkit-text-stroke: 1.5px #fff; paint-order: stroke fill; }
  .vx-cn-star { font-style: normal; font-size: 0.55em; margin-right: 6px; color: #fff; }

  /* ── 13. FISHEYE & LENS (true 2D radial optical sphere) ── */
  .vx-lens-scene { position: fixed; inset: 0; display: grid; place-items: center; }
  .vx-lens-cv { width: min(68vmin, 500px); height: min(68vmin, 500px); filter: drop-shadow(0 28px 64px rgba(0,0,0,0.52)); }
  .vx-lens-stamp { position: absolute; bottom: 15vh; color: var(--vv-hi, #cc918e); filter: drop-shadow(0 10px 26px rgba(0,0,0,0.5)); }

  /* ── 14. IRIS (3D perspective receding clause) ── */
  .vx-iris-scene {
    position: fixed; inset: 0; display: flex; flex-direction: column;
    align-items: center; justify-content: center; gap: 10px;
    padding: 8vh 5vw 12vh; box-sizing: border-box;
    background: radial-gradient(circle at 50% 50%, transparent 16%, rgba(0,0,0,0.65) 58%, rgba(0,0,0,0.94) 100%);
  }
  .vx-iris-crown { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.9em; max-width: 82vw; font-size: clamp(18px, 2.4vw, 34px); opacity: 0.5; color: var(--vv-text, #fff); filter: blur(1.2px); margin-bottom: 10px; }
  .vx-iris-row { display: flex; flex-wrap: wrap; align-items: baseline; justify-content: center; gap: 0.28em; max-width: 88vw; perspective: 900px; }
  .vx-iris-recede {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(32px, 5vw, 76px));
    font-weight: 800; color: rgba(255,244,244,0.8);
    transform: perspective(800px) rotateY(18deg) translateX(-1.5vw) scale(0.8);
    opacity: 0.44; filter: blur(1.4px);
    transition: transform 0.24s ease, opacity 0.24s ease;
  }
  .vx-iris-hero {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(52px, 9.2vw, 152px));
    font-weight: 900; color: var(--vv-text, #fff);
    text-shadow: 0 0 32px var(--vv-hi, #cc918e);
    max-width: 88vw; overflow-wrap: anywhere;
    animation: vxPop 0.2s cubic-bezier(0.2,1.5,0.34,1) both;
  }

  /* ── 15. SCATTER (center-anchored safe coordinates) ── */
  .vx-scatter-scene { position: relative; width: min(86vw, 1020px); height: min(64vh, 540px); }
  .vx-scatter-box { position: absolute; left: 0; top: 0; border: 3.5px solid var(--vv-hi, #cc918e); border-radius: 6px; box-shadow: 0 12px 32px rgba(0,0,0,0.32); will-change: transform, width, height; }
  .vx-scatter-box i { position: absolute; top: -0.6em; right: -0.35em; font-size: 32px; color: var(--vv-hi, #cc918e); font-style: normal; }
  .vx-scatter-w {
    position: absolute; transform: translate(-50%, -50%);
    max-width: 42vw; text-align: center; overflow-wrap: anywhere;
    font-size: calc(var(--vx-sz, 1) * var(--sw-fit, 1) * clamp(30px, 4.6vw, 76px));
    font-weight: 900; color: #fff; -webkit-text-stroke: 2px #161014; paint-order: stroke fill;
    opacity: 0; transition: opacity 0.2s ease;
  }
  .vx-scatter-w.shown { opacity: 0.72; }
  .vx-scatter-w.now { opacity: 1; color: var(--vv-hi, #cc918e); }

  /* ── 16. SHIP (keyed 3-slot conveyor roll) ── */
  .vx-ship-scene {
    display: flex; flex-direction: column; align-items: center; gap: 18px; max-width: 88vw;
    animation: vxShipRoll 0.22s cubic-bezier(0.2, 1.35, 0.35, 1) both;
  }
  .vx-ship-slot.prev { font-size: clamp(20px, 2.8vw, 38px); opacity: 0.45; color: #fff; max-width: 84vw; overflow-wrap: anywhere; text-align: center; }
  .vx-ship-slot.hero {
    padding: 0.1em 0.42em; border-radius: 8px; background: var(--vv-hi, #cc918e); color: #161014;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(44px, 7.8vw, 132px));
    font-weight: 900; rotate: -2deg; box-shadow: 0 18px 44px rgba(0,0,0,0.44);
    max-width: 86vw; text-align: center; overflow-wrap: anywhere;
  }
  .vx-ship-slot.next { font-size: clamp(20px, 2.6vw, 34px); opacity: 0.36; color: #fff; max-width: 84vw; overflow-wrap: anywhere; text-align: center; }

  /* ── 17. TYPESET (clean editorial over live backdrop, zero flicker) ── */
  .vx-typeset-scene {
    position: fixed; inset: 0; display: flex; flex-direction: column;
    align-items: center; justify-content: center; gap: 16px;
    padding: 8vh 6vw 12vh; box-sizing: border-box;
    background: transparent;
  }
  .vx-ts-lead {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(26px, 3.8vw, 54px));
    font-weight: 800; color: var(--vv-text, #fff); max-width: 84vw; text-align: center;
    text-shadow: 0 4px 20px rgba(0,0,0,0.48);
  }
  .vx-ts-box {
    position: relative; display: inline-flex; align-items: center; max-width: 86vw;
    padding: 0.08em 0.38em; background: var(--vv-hi, #cc918e); color: #161014;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(44px, 8vw, 134px));
    font-weight: 900;
    box-shadow: 0 18px 46px rgba(0,0,0,0.42);
    transition: transform 0.18s cubic-bezier(0.2, 1.35, 0.35, 1);
  }
  .vx-ts-poster-card {
    min-width: min(64vw, 720px); min-height: min(44vh, 360px); padding: 28px 42px;
    border-radius: 10px; background: var(--vv-hi, #cc918e); color: #161014;
    display: grid; place-items: center; box-sizing: border-box;
    box-shadow: 0 32px 84px rgba(0,0,0,0.52);
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(52px, 9.2vw, 148px));
    font-weight: 900; letter-spacing: -0.03em; text-align: center; overflow-wrap: anywhere;
  }
  .vx-ts-badge { color: var(--vv-hi, #cc918e); filter: drop-shadow(0 6px 16px rgba(0,0,0,0.45)); }
  .vx-ts-txt { overflow-wrap: anywhere; }
  .vx-ts-h { position: absolute; top: -6px; bottom: -6px; width: 5px; background: var(--vv-sec, #fff); }
  .vx-ts-h.left { left: -3px; }
  .vx-ts-h.right { right: -3px; }
  .vx-ts-h::before { content: ''; position: absolute; width: 14px; height: 14px; border-radius: 50%; background: var(--vv-sec, #fff); left: -4.5px; }
  .vx-ts-h.left::before { top: -8px; }
  .vx-ts-h.right::before { bottom: -8px; }

  /* ── 18. MOSAIC (5-shot kinetic montage) ── */
  .vx-mosaic-wall {
    position: fixed; inset: 0; display: flex; flex-direction: column;
    justify-content: center; gap: 10px; overflow: hidden;
    background: rgba(14, 12, 16, 0.42);
  }
  .vx-mw-row {
    font-size: clamp(26px, 4vw, 56px); font-weight: 900; white-space: nowrap;
    color: rgba(255,255,255,0.18); text-align: center;
  }
  .vx-mw-row.center {
    display: flex; flex-wrap: wrap; justify-content: center; gap: 0.24em;
    white-space: normal; padding: 14px 6vw; background: rgba(20,16,22,0.72);
    color: var(--vv-text, #f5e8ea);
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(32px, 5vw, 76px));
  }
  .vx-mw-w.now { color: var(--vv-hi, #cc918e); }

  .vx-mosaic-ribbon-wrap { position: fixed; inset: 0; display: grid; place-items: center; overflow: hidden; }
  .vx-mosaic-ribbon {
    width: 118vw; height: 34vh; background: var(--vv-hi, #cc918e); color: #161014;
    display: grid; place-items: center; padding: 0 12vw; box-sizing: border-box;
    box-shadow: 0 28px 72px rgba(0,0,0,0.48);
    transition: transform 0.24s cubic-bezier(0.2, 1.35, 0.35, 1);
  }
  .vx-mosaic-ribbon span {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(52px, 9.2vw, 152px));
    font-weight: 900; letter-spacing: -0.03em; max-width: 86vw; text-align: center; overflow-wrap: anywhere;
  }

  .vx-mosaic-ring-wrap { position: fixed; inset: 0; display: grid; place-items: center; }
  .vx-mosaic-ring-svg { width: min(72vmin, 480px); height: min(72vmin, 480px); overflow: visible; animation: vxSpin 18s linear infinite; }
  .vx-mos-ring-txt { font-size: 26px; font-weight: 900; fill: var(--vv-text, #fff); letter-spacing: 0.04em; }
  .vx-mos-ring-center {
    position: absolute; font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(36px, 5.4vw, 84px));
    font-weight: 900; color: var(--vv-hi, #cc918e); text-shadow: 0 8px 28px rgba(0,0,0,0.65);
    max-width: 56vw; text-align: center; overflow-wrap: anywhere;
  }

  .vx-mosaic-split { position: fixed; inset: 0; display: grid; place-items: center; overflow: hidden; }
  .vx-ms-top-bg { position: fixed; left: 0; right: 0; top: 0; height: 50vh; background: var(--vv-hi, #cc918e); }
  .vx-ms-word {
    position: fixed; left: 5vw; right: 5vw; top: 50%; transform: translateY(-50%);
    text-align: center; font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(60px, 12vw, 196px));
    font-weight: 900; letter-spacing: -0.04em; line-height: 0.95; overflow-wrap: anywhere;
  }
  .vx-ms-word.top-half { color: #161014; clip-path: inset(0 0 50% 0); }
  .vx-ms-word.bot-half { color: var(--vv-text, #f5e6e8); clip-path: inset(50% 0 0 0); text-shadow: 0 12px 34px rgba(0,0,0,0.5); }

  .vx-mosaic-scene { position: fixed; inset: 0; display: grid; place-items: center; overflow: hidden; }
  .vx-mosaic-morse { position: fixed; left: 9vw; right: 9vw; display: flex; justify-content: space-between; gap: 18px; opacity: 0.56; }
  .vx-mosaic-morse.top { top: 20vh; }
  .vx-mosaic-morse.bot { bottom: 20vh; }
  .vx-mosaic-morse span { flex: 1; height: 6px; border-radius: 99px; background: var(--vv-hi, #cc918e); }
  .vx-mosaic-morse span:nth-child(2n) { flex: 0.4; }
  .vx-mos-ast-svg { position: fixed; width: clamp(64px, 9.5vw, 128px); height: auto; color: var(--vv-hi, #cc918e); animation: vxSpin 7s linear infinite; }
  .vx-mos-ast-svg.a1 { left: 9vw; top: 14vh; }
  .vx-mos-ast-svg.a2 { right: 9vw; bottom: 16vh; animation-direction: reverse; }
  .vx-mos-ast-svg.a3 { right: 16vw; top: 18vh; width: clamp(42px, 5.5vw, 76px); animation-duration: 5s; }
  .vx-mosaic-hero {
    position: relative; max-width: 88vw; text-align: center; overflow-wrap: anywhere;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(52px, 9.6vw, 160px));
    font-weight: 900; color: #161014; -webkit-text-stroke: 3.5px #fff; paint-order: stroke fill;
  }

  .vx-inline-badge, .vx-prism-icon, .vx-el-badge {
    display: inline-flex; align-items: center; justify-content: center;
    filter: drop-shadow(0 8px 18px rgba(0,0,0,0.42));
  }
  .vx-prism-icon { position: absolute; left: -34px; bottom: -20px; color: var(--vv-hi, #cc918e); }
  .vx-el-badge { position: absolute; left: -24px; top: -22px; transform: rotate(-10deg); }

  /* ── 19. HINGE / PRISM / ECHO / GLIDE / SLANT / ELASTIC / STOMP / FLEX / WARP / RECOIL ── */
  .vx-hinge-scene, .vx-stomp-scene, .vx-flex-scene { display: flex; flex-wrap: wrap; align-items: center; justify-content: center; gap: 0.18em 0.28em; max-width: 86vw; }
  .vx-hinge-w, .vx-stomp-w {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(38px, 6.8vw, 114px));
    font-weight: 900; color: var(--vv-text, #eed8dc); -webkit-text-stroke: 3px #161014; paint-order: stroke fill;
    max-width: 84vw; overflow-wrap: anywhere;
  }
  .vx-hinge-w.piv-l { transform-origin: left bottom; }
  .vx-hinge-w.piv-r { transform-origin: right bottom; }
  .vx-hinge-w.now { color: var(--vv-hi, #cc918e); animation: vxHingeSwing 0.24s cubic-bezier(0.2,1.5,0.34,1) both; }
  .vx-stomp-w.now { color: var(--vv-hi, #cc918e); animation: vxPop 0.2s cubic-bezier(0.2,1.5,0.34,1) both; }
  .vx-stomp-card {
    width: min(74vw, 880px); min-height: min(50vh, 420px); border-radius: 26px;
    background: var(--vv-hi, #cc918e); color: #141014;
    display: grid; place-items: center; padding: 32px; box-sizing: border-box;
    box-shadow: 0 32px 88px rgba(0,0,0,0.52);
    animation: vxPop 0.16s cubic-bezier(0.18,1.5,0.34,1) both;
  }
  .vx-stomp-card-txt {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(54px, 9.6vw, 156px));
    font-weight: 900; letter-spacing: -0.04em; text-align: center; max-width: 100%; overflow-wrap: anywhere;
  }

  .vx-prism-scene, .vx-echo-scene, .vx-glide-scene, .vx-slant-scene, .vx-elastic-scene {
    display: flex; flex-direction: column; align-items: center; gap: 14px; max-width: 88vw;
  }
  .vx-glide-scene.inline { flex-direction: row; flex-wrap: wrap; justify-content: center; align-items: baseline; gap: 0.28em; }
  .vx-prism-lead, .vx-echo-lead, .vx-glide-lead, .vx-slant-lead, .vx-el-lead {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(22px, 3.4vw, 48px));
    font-weight: 700; color: rgba(255,244,244,0.92); text-align: center; max-width: 84vw; overflow-wrap: anywhere;
  }
  .vx-el-lead { rotate: -5deg; }
  .vx-prism-wrap { position: relative; display: inline-grid; place-items: center; }
  .vx-spark { position: absolute; width: 28px; height: 28px; fill: #fff; filter: drop-shadow(0 0 10px var(--vv-hi, #cc918e)); animation: vxTwinkle 0.9s ease-in-out infinite alternate; }
  .vx-spark.s1 { left: -24px; top: -18px; }
  .vx-spark.s2 { right: -22px; top: -10px; width: 22px; height: 22px; animation-delay: 0.25s; }
  .vx-spark.s3 { right: -12px; bottom: -18px; width: 24px; height: 24px; animation-delay: 0.5s; }
  .vx-prism-hero, .vx-echo-hero, .vx-glide-hero {
    position: relative; max-width: 88vw; text-align: center; overflow-wrap: anywhere;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(50px, 9.2vw, 152px));
    font-weight: 900; color: var(--vv-hi, #cc918e); -webkit-text-stroke: 2.5px #161014; paint-order: stroke fill;
    animation: vxPop 0.2s ease-out both;
  }
  .vx-glide-hero { font-style: italic; }
  .vx-prism-hero::before, .vx-glide-hero::before {
    content: attr(data-echo); position: absolute; left: 0; top: 0; width: 100%;
    color: transparent; -webkit-text-stroke: 1.6px rgba(255,255,255,0.48);
    transform: translate(-0.1em, 0.12em); z-index: -1;
  }
  .vx-echo-stack { position: relative; display: inline-grid; place-items: center; }
  .vx-echo-ray {
    position: absolute; font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(50px, 9.2vw, 152px));
    font-weight: 900; color: transparent; -webkit-text-stroke: 1.6px var(--vv-hi, #cc918e);
    white-space: nowrap; pointer-events: none; z-index: -1;
  }
  .vx-slant-tape {
    padding: 0.08em 0.38em; background: var(--vv-hi, #cc918e); color: #161014;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(44px, 7.8vw, 132px));
    font-weight: 900; rotate: -5.5deg; box-shadow: 0 16px 40px rgba(0,0,0,0.42);
    max-width: 86vw; overflow-wrap: anywhere;
  }
  .vx-el-wrap { position: relative; display: inline-block; animation: vxElasticSnap 0.28s cubic-bezier(0.2, 1.5, 0.36, 1) both; }
  .vx-el-slab {
    padding: 0.06em 0.32em; background: var(--vv-hi, #cc918e); color: #161014;
    -webkit-text-stroke: 4.5px #fff; paint-order: stroke fill;
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(46px, 8.2vw, 138px));
    font-weight: 900; border-radius: 8px;
    box-shadow: 0 16px 42px rgba(0,0,0,0.45);
    max-width: 86vw; overflow-wrap: anywhere; text-align: center;
  }
  .vx-el-ticks { position: absolute; right: -24px; top: -22px; display: flex; gap: 6px; transform: rotate(22deg); }
  .vx-el-ticks i { display: block; width: 4px; height: 22px; border-radius: 99px; background: #fff; box-shadow: 0 0 10px rgba(255,255,255,0.6); }
  .vx-el-ticks i:last-child { height: 15px; transform: translateY(6px) rotate(14deg); }

  .vx-flex-w {
    font-size: calc(var(--vx-sz, 1) * var(--vx-lfit, 1) * clamp(36px, 6vw, 102px));
    font-weight: 900; color: #fff; max-width: 84vw; overflow-wrap: anywhere;
  }
  .vx-flex-w.now {
    color: var(--vv-hi, #cc918e);
    animation: vxRubberFlex 0.28s cubic-bezier(0.22, 1.5, 0.36, 1) both;
  }
  .vx-warp-scene { position: fixed; inset: 0; display: grid; place-items: center; padding: 6vh 5vw 12vh; box-sizing: border-box; }
  .vx-warp-scene.flash { background: var(--vv-hi, #cc918e); }
  .vx-warp-scene.flash .vx-warp-hero { color: #161014; text-shadow: none; }
  .vx-warp-hero {
    font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(56px, 10.2vw, 168px));
    font-weight: 900; color: var(--vv-text, #fff); max-width: 88vw; text-align: center; overflow-wrap: anywhere;
    text-shadow: -3px 0 0 rgba(255,80,170,0.45), 3px 0 0 rgba(80,220,255,0.45);
    transform: scaleY(calc(1 + var(--vx-p, 0) * 0.24));
    animation: vxPop 0.18s ease-out both;
  }

  .vx-recoil-scene { display: grid; place-items: center; max-width: 90vw; }
  .vx-recoil-cluster {
    display: flex; flex-direction: column; align-items: flex-start; gap: 2px;
    transform: rotate(-7deg);
    animation: vxRecoil 0.2s cubic-bezier(0.18,1.65,0.34,1) both;
    transition: transform 0.14s ease;
  }
  .vx-recoil-cluster.smear {
    transform: rotate(-7deg) translate3d(32px, 22px, 0) scale(0.95);
    text-shadow:
      -10px -7px 3px rgba(204,145,142,0.55),
      -20px -14px 6px rgba(204,145,142,0.34),
      -30px -21px 9px rgba(204,145,142,0.18);
  }
  .vx-recoil-tier {
    font-weight: 900; line-height: 0.92; -webkit-text-stroke: 4px #161014; paint-order: stroke fill;
    max-width: 84vw; overflow-wrap: anywhere;
  }
  .vx-recoil-tier.t0 { font-size: calc(var(--vx-sz, 1) * clamp(28px, 4vw, 62px)); color: rgba(255,244,244,0.68); }
  .vx-recoil-tier.t1 { font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(48px, 7.6vw, 126px)); color: var(--vv-hi, #cc918e); }
  .vx-recoil-tier.t2 { font-size: calc(var(--vx-sz, 1) * var(--vx-wfit, 1) * clamp(56px, 9.2vw, 152px)); color: var(--vv-text, #f5e6e8); margin-left: 0.2em; }

  @keyframes vxSpin { to { transform: rotate(360deg); } }
  @keyframes vxBlink { 50% { opacity: 0; } }
  @keyframes vxOvalDraw { to { stroke-dashoffset: 0; } }
  @keyframes vxPinBounce { 0%, 100% { transform: translate(-50%,-100%) rotate(-45deg); } 50% { transform: translate(-50%,-118%) rotate(-45deg); } }
  @keyframes vxTwinkle { from { opacity: 0.35; transform: scale(0.75); } to { opacity: 1; transform: scale(1.15); } }
  @keyframes vxBroadPan { from { opacity: 0; transform: translateX(18vw); } to { opacity: 1; transform: translateX(0); } }
  @keyframes vxShipRoll { from { opacity: 0.4; transform: translateY(34px); } to { opacity: 1; transform: translateY(0); } }
  @keyframes vxHingeSwing { from { opacity: 0; transform: rotate(-28deg) scale(0.84); } to { opacity: 1; transform: rotate(0deg) scale(1); } }
  @keyframes vxElasticSnap {
    0% { opacity: 0; transform: rotate(-15deg) scaleX(1.2) scaleY(0.8); }
    65% { opacity: 1; transform: rotate(-4deg) scaleX(0.95) scaleY(1.06); }
    100% { opacity: 1; transform: rotate(-6deg) scale(1); }
  }
  @keyframes vxRubberFlex {
    0% { transform: scaleX(1.32) scaleY(0.74); }
    60% { transform: scaleX(0.92) scaleY(1.1); }
    100% { transform: scaleX(1) scaleY(1); }
  }
  @keyframes vxDoubleConverge {
    0% { opacity: 0.45; letter-spacing: 0.08em; text-shadow: -20px 0 0 rgba(255,255,255,0.6), 20px 0 0 rgba(204,145,142,0.6); }
    100% { opacity: 1; letter-spacing: 0; text-shadow: none; }
  }
  @keyframes vxPop {
    from { opacity: 0; transform: scale(0.76) translateY(0.2em); }
    to { opacity: 1; transform: scale(1) translateY(0); }
  }
  @keyframes vxRecoil {
    from { transform: rotate(-7deg) translateX(-28px) scale(1.1); }
    to { transform: rotate(-7deg) translateX(0) scale(1); }
  }
</style>
