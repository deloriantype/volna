<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import {
    X,
    Maximize2,
    Minimize2,
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Heart,
    Shuffle,
    Repeat,
    Volume1,
    Volume2,
    VolumeX,
    Pin,
    SlidersHorizontal,
    Sparkles,
  } from 'lucide-svelte';
  import { player, formatTime, type Track } from '../stores/player.svelte';
  import '../../styles/stageTemplates.css';
  import {
    LEGACY_STAGE_MODES,
    STAGE_CATEGORY_LABELS,
    STAGE_FONTS,
    STAGE_PALETTES,
    STAGE_PALETTE_MAP,
    STAGE_TEMPLATES,
    STAGE_TEMPLATE_IDS,
    STAGE_TEMPLATE_MAP,
    isStageTemplateId,
    normalizeStageTemplate,
    resolveStageFontStack,
    type StageTemplateCategory,
  } from '../stores/stageTemplates';
  import {
    ANIMS,
    INTROS,
    LYR_STYLES,
    MIX_COMPS,
    OUTS,
    P3D,
    SIDES,
    buildDirectorPlan,
    detectTag,
    parseRepeat,
    pickSmartStudioTemplate,
    type DirectorLinePlan,
    type RepeatInfo,
  } from '../stores/drainwaveDirector';
  import { detectLineIcons, detectWordIcon } from '../stores/lyricSemantics';
  import VoxelStageRenderer, { type StageLiveFrame } from './VoxelStageRenderer.svelte';
  import { startWindowDrag } from '../utils/windowDrag';
  import { drawBlurredCover } from '../utils/canvasBlur';

  const dw = $derived(player.addons.drainwave);
  const track = $derived(player.currentTrack);

  let stageFullscreen = $state(false);

  $effect(() => {
    const shouldFs = player.stageOpen && !player.miniMode && stageFullscreen;
    document.documentElement.classList.toggle('volna-stage-fs', shouldFs);
    getCurrentWindow().setFullscreen(shouldFs).catch(() => {});
    return () => {
      document.documentElement.classList.remove('volna-stage-fs');
      if (shouldFs) {
        getCurrentWindow().setFullscreen(false).catch(() => {});
      }
    };
  });

  function toggleStageFullscreen(e?: Event) {
    e?.stopPropagation();
    stageFullscreen = !stageFullscreen;
  }
  const layout = $derived<'crt' | 'minimal'>('crt');
  const stageBgSource = $derived(dw.stageBgSource ?? 'video');
  const stageStylePool = $derived((dw.stageStylePool ?? 'all') as 'classic' | 'studio' | 'all');
  const stageAutoMode = $derived((dw.stageAutoMode ?? 'smart') as 'off' | 'smart' | 'pinned');
  const stageTheme = $derived(dw.stageTheme ?? 'adaptive');
  const stageFont = $derived(dw.stageFont ?? 'auto');
  const stageMotionBlur = $derived(dw.stageMotionBlur ?? true);
  const stageStickers = $derived(dw.stageStickers ?? true);
  const stageGrain = $derived(dw.stageGrain ?? true);
  const stageRotateEvery = $derived((dw.stageRotateEvery ?? 'smart') as 'smart' | '4lines' | '8lines' | 'track');
  const stagePinnedTemplates = $derived(
    Array.isArray(dw.stagePinnedTemplates) ? (dw.stagePinnedTemplates as string[]) : []
  );
  const sceneBlur = $derived(dw.sceneBlur ?? 4);
  const bgIntensity = $derived((dw.bgIntensity ?? 85) / 100);
  const showControls = $derived(dw.controls ?? true);
  const showProgress = $derived(dw.stageProgress ?? true);
  const liveCamera = $derived(dw.liveCamera ?? true);

  let studioOpen = $state(false);
  let studioTab = $state<'templates' | 'look'>('templates');
  let studioCat = $state<'all' | StageTemplateCategory | 'classic'>('all');
  let studioQuery = $state('');
  let rotatedTemplateId = $state<string>('');
  let recentRotatedIds: string[] = [];
  let activeLineIdx = $state(-1);
  const voxelLiveFrame: StageLiveFrame = { pos: 0, bass: 0, kick: 0, vocal: 0, playing: false };
  let uiAwake = $state(true);
  let hudHovered = $state(false);
  let uiIdleTimer: ReturnType<typeof setTimeout> | null = null;
  let currentLineTextForIcons = $state('');

  function wakeUi() {
    uiAwake = true;
    if (uiIdleTimer) clearTimeout(uiIdleTimer);
    uiIdleTimer = setTimeout(() => {
      uiAwake = false;
      uiIdleTimer = null;
    }, 3000);
  }

  $effect(() => {
    if (player.stageOpen) wakeUi();
    return () => {
      if (uiIdleTimer) {
        clearTimeout(uiIdleTimer);
        uiIdleTimer = null;
      }
    };
  });

  const uiVisible = $derived(uiAwake || studioOpen || hudHovered);

  const effectiveStageMode = $derived.by(() => {
    if (stageAutoMode !== 'off' && rotatedTemplateId) {
      return rotatedTemplateId;
    }
    return normalizeStageTemplate(dw.lyricsLayout ?? 'mix');
  });

  const activeTemplateMeta = $derived(STAGE_TEMPLATE_MAP[effectiveStageMode] ?? null);
  const activeTemplateLabel = $derived(
    activeTemplateMeta
      ? `${activeTemplateMeta.ruName}`
      : LEGACY_STAGE_MODES.find((m) => m.value === effectiveStageMode)?.label ?? effectiveStageMode
  );

  const filteredStudioTemplates = $derived.by(() => {
    const q = studioQuery.trim().toLowerCase();
    const base =
      studioCat === 'all'
        ? STAGE_TEMPLATES
        : studioCat === 'classic'
          ? []
          : STAGE_TEMPLATES.filter((t) => t.category === studioCat);
    if (!q) return base;
    return base.filter(
      (t) =>
        t.name.toLowerCase().includes(q) ||
        t.ruName.toLowerCase().includes(q) ||
        t.id.toLowerCase().includes(q)
    );
  });

  const resolvedStageFont = $derived(resolveStageFontStack(stageFont, effectiveStageMode));

  const ALL_STEP_STYLES = [
    ...STAGE_TEMPLATES.map((t) => t.id),
    ...LEGACY_STAGE_MODES.map((m) => m.value),
  ];

  function stepStageStyle(dir: 1 | -1, e?: Event) {
    e?.stopPropagation();
    const cur = effectiveStageMode;
    const idx = ALL_STEP_STYLES.indexOf(cur as any);
    const nextIdx = idx < 0 ? 0 : (idx + dir + ALL_STEP_STYLES.length) % ALL_STEP_STYLES.length;
    setStageOpt('lyricsLayout', ALL_STEP_STYLES[nextIdx]);
    wakeUi();
  }

  function rgbToPastel(arr: number[], targetL: number, minS: number, maxS: number): string {
    const r = (arr[0] ?? 190) / 255;
    const g = (arr[1] ?? 140) / 255;
    const b = (arr[2] ?? 148) / 255;
    const max = Math.max(r, g, b);
    const min = Math.min(r, g, b);
    let h = 0;
    let s = 0;
    const l = (max + min) / 2;
    if (max !== min) {
      const d = max - min;
      s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
      if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
      else if (max === g) h = ((b - r) / d + 2) / 6;
      else h = ((r - g) / d + 4) / 6;
    }
    const ps = Math.round(Math.max(minS, Math.min(maxS, s * 0.85)) * 100);
    const pl = Math.round(targetL * 100);
    return `hsl(${Math.round(h * 360)}, ${ps}%, ${pl}%)`;
  }

  const activePalette = $derived(stageTheme !== 'adaptive' ? STAGE_PALETTE_MAP[stageTheme] ?? null : null);
  const paletteVarsStyle = $derived.by(() => {
    if (activePalette) {
      return (
        `--vv-text: ${activePalette.text}; ` +
        `--vv-hi: ${activePalette.hi}; ` +
        `--vv-sec: ${activePalette.sec}; ` +
        `--vv-ink: ${activePalette.ink}; ` +
        `--vv-bg: ${activePalette.bg};`
      );
    }
    const c = player.colors;
    return (
      `--vv-text: ${rgbToPastel(c.b, 0.90, 0.24, 0.48)}; ` +
      `--vv-hi: ${rgbToPastel(c.a, 0.72, 0.32, 0.58)}; ` +
      `--vv-sec: ${rgbToPastel(c.c, 0.78, 0.28, 0.56)}; ` +
      `--vv-ink: #161014; ` +
      `--vv-bg: transparent;`
    );
  });

  function setStageOpt(
    key:
      | 'lyricsLayout'
      | 'stageStylePool'
      | 'stageAutoMode'
      | 'stageTheme'
      | 'stageFont'
      | 'stageBgSource'
      | 'stageRotateEvery'
      | 'stageMotionBlur'
      | 'stageStickers'
      | 'stageGrain'
      | 'liveCamera'
      | 'lyricsSize'
      | 'lyricsOffset',
    value: any
  ) {
    if (key === 'lyricsLayout') {
      rotatedTemplateId = '';
      player.updateAddon('drainwave', {
        lyricsLayout: value,
        stageAutoMode: value === 'mix' ? 'smart' : 'off',
      });
      return;
    }
    if (key === 'stageStylePool' && value === 'classic' && isStageTemplateId(effectiveStageMode)) {
      rotatedTemplateId = 'wall';
    }
    player.updateAddon('drainwave', { [key]: value });
  }

  function togglePinTemplate(id: string, e: Event) {
    e.stopPropagation();
    const cur = new Set(stagePinnedTemplates);
    if (cur.has(id)) cur.delete(id);
    else cur.add(id);
    player.updateAddon('drainwave', { stagePinnedTemplates: Array.from(cur) });
  }

  function advanceSmartRotation(plan: DirectorLinePlan | null, lineText: string, lineIdx: number) {
    if (stageAutoMode === 'off') return;
    const pinnedValid =
      stageAutoMode === 'pinned'
        ? stagePinnedTemplates.filter((id) => isStageTemplateId(id))
        : [];
    const hasIcon = !!detectWordIcon(lineText);
    const prevId = rotatedTemplateId || effectiveStageMode;
    const picked = pickSmartStudioTemplate(
      plan,
      lineText,
      lineIdx,
      stageStylePool,
      prevId,
      hasIcon,
      pinnedValid,
      recentRotatedIds
    );
    rotatedTemplateId = picked;
    recentRotatedIds.push(picked);
    if (recentRotatedIds.length > 5) recentRotatedIds.shift();
  }

  let vidOk = $state(false);
  let seekDragging = $state(false);
  let seekPreviewRatio = $state<number | null>(null);
  let bottomControlsHover = $state(false);
  let hudText = $state('');

  const volValue = $derived(player.settings?.volume ?? 0.8);
  const volPct = $derived(Math.round(volValue * 100));
  let lastVolBeforeMute = $state(0.8);
  let volHover = $state(false);
  let volDragging = $state(false);
  let volWheelOpen = $state(false);
  let volWheelTimer: ReturnType<typeof setTimeout> | null = null;
  const volOpen = $derived(volHover || volDragging || volWheelOpen);

  function toggleMute() {
    if (volValue > 0) {
      lastVolBeforeMute = volValue;
      player.setVolume(0);
    } else {
      player.setVolume(lastVolBeforeMute > 0.02 ? lastVolBeforeMute : 0.8);
    }
  }

  function onVolInput(e: Event) {
    const v = Number((e.currentTarget as HTMLInputElement).value);
    if (Number.isFinite(v)) {
      player.setVolume(v);
    }
  }

  function onVolWheel(e: WheelEvent) {
    e.preventDefault();
    e.stopPropagation();
    const step = e.deltaY < 0 ? 0.05 : -0.05;
    const next = Math.min(1, Math.max(0, Math.round((volValue + step) * 100) / 100));
    player.setVolume(next);
    volWheelOpen = true;
    if (volWheelTimer) clearTimeout(volWheelTimer);
    volWheelTimer = setTimeout(() => {
      volWheelOpen = false;
      volWheelTimer = null;
    }, 1100);
  }

  $effect(() => {
    if (!volDragging) return;
    const endDrag = () => {
      volDragging = false;
    };
    window.addEventListener('pointerup', endDrag);
    window.addEventListener('pointercancel', endDrag);
    return () => {
      window.removeEventListener('pointerup', endDrag);
      window.removeEventListener('pointercancel', endDrag);
    };
  });

  function toggleRepeat() {
    player.repeat = player.repeat === 'none' ? 'all' : player.repeat === 'all' ? 'one' : 'none';
  }

  let stageRootEl: HTMLDivElement | undefined = $state();
  let dropLightEl: HTMLDivElement | undefined = $state();
  let backdropCanvas: HTMLCanvasElement | undefined = $state();
  let speakerCanvas: HTMLCanvasElement | undefined = $state();
  let lyrEl: HTMLDivElement | undefined = $state();
  let ghostEl: HTMLDivElement | undefined = $state();
  let kPrevEl: HTMLDivElement | undefined = $state();
  let kNextEl: HTMLDivElement | undefined = $state();
  let fxEl: HTMLDivElement | undefined = $state();
  let progBarEl: HTMLDivElement | undefined = $state();
  let progCurEl: HTMLSpanElement | undefined = $state();
  let progDurEl: HTMLSpanElement | undefined = $state();

  const dur = $derived(player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 1));
  const progressRatio = $derived(Math.min(1, Math.max(0, player.telemetry.position_sec / Math.max(1, dur))));
  const displayRatio = $derived(seekPreviewRatio ?? progressRatio);
  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);

  // #1 Auto-teleprompter for plain unsynced lyrics (SoundCloud / Genius)
  const effectiveLines = $derived.by(() => {
    const lyr = player.lyrics;
    if (lyr?.synced && lyr.lines.length > 0) return lyr.lines;
    if (lyr?.plain) {
      const rawLines = lyr.plain
        .split(/\r?\n/)
        .map((l) => l.trim())
        .filter((l) => l.length > 0 && !/^\[.*\]$/.test(l));
      if (rawLines.length > 0) {
        const totalMs = Math.max(15000, dur * 1000);
        const startMs = totalMs * 0.05;
        const spanMs = totalMs * 0.88;
        return rawLines.map((text, i) => ({
          time_ms: Math.round(startMs + (i / rawLines.length) * spanMs),
          text,
          words: undefined as { time_ms: number; text: string }[] | undefined,
        }));
      }
    }
    return [] as { time_ms: number; text: string; words?: { time_ms: number; text: string }[] }[];
  });

  // #6 Pure visualizer mode automatically activates when a track has no lyrics
  const allLyricsPlainText = $derived(effectiveLines.map((l) => l.text).join(' '));
  const contextualOrbitIcons = $derived(
    detectLineIcons(currentLineTextForIcons, track?.title ?? '', allLyricsPlainText, 10)
  );
  const contextualMedallions = $derived(
    detectLineIcons(currentLineTextForIcons, track?.title ?? '', allLyricsPlainText, 3)
  );
  const highlighterBgText = $derived.by(() => {
    const base = allLyricsPlainText.trim() || 'Music flows through the quiet night under city lights and stars';
    return `${base} `.repeat(18);
  });

  const effectiveLayout = $derived<'cinematic' | 'rings' | 'crt' | 'minimal' | 'vinyl' | 'visualizer'>(
    effectiveLines.length === 0 ? 'minimal' : layout
  );

  let circleImg: HTMLCanvasElement | null = null;
  let lastTrackKey = '';

  // Reset video readiness on track change
  $effect(() => {
    const key = track ? `${track.id}:${track.background_video_url ?? ''}` : '';
    if (key !== lastTrackKey) {
      lastTrackKey = key;
      vidOk = false;
    }
  });

  // Pre-bake circular cover for subwoofer dust-cap + blurred cover backdrop once per track/blur
  $effect(() => {
    const open = player.stageOpen;
    const url = track?.cover_url;
    const blurVal = sceneBlur;
    const cv = backdropCanvas;
    if (!open || !url) {
      circleImg = null;
      return;
    }

    let cancelled = false;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (cancelled) return;
      const ccv = document.createElement('canvas');
      ccv.width = ccv.height = 256;
      const cg = ccv.getContext('2d');
      if (cg) {
        cg.beginPath();
        cg.arc(128, 128, 128, 0, Math.PI * 2);
        cg.clip();
        cg.drawImage(img, 0, 0, 256, 256);
        circleImg = ccv;
      }
      if (cv) {
        const w = blurVal < 12 ? 384 : 288;
        const h = Math.max(64, Math.round((w * (window.innerHeight || 9)) / (window.innerWidth || 16)));
        if (cv.width !== w || cv.height !== h) {
          cv.width = w;
          cv.height = h;
        }
        const scale = ((window.innerWidth || 1600) * 1.2) / w;
        drawBlurredCover(cv, img, {
          blurPx: Math.max(0, blurVal / scale),
          saturate: 1.4,
          brightness: 0.55,
          scale: 1.08,
        });
      }
    };
    img.src = url.replace('400x400', '1000x1000');
    return () => {
      cancelled = true;
    };
  });

  // Main imperative Stage engine (runs ONLY while Stage is open)
  $effect(() => {
    if (!player.stageOpen) return;

    const fxTimers: ReturnType<typeof setTimeout>[] = [];
    const later = (fn: () => void, ms: number) => {
      const id = setTimeout(() => {
        const idx = fxTimers.indexOf(id);
        if (idx >= 0) fxTimers.splice(idx, 1);
        fn();
      }, ms);
      fxTimers.push(id);
    };

    const clamp = (v: number, lo: number, hi: number) => (v < lo ? lo : v > hi ? hi : v);
    const rgba = (c: [number, number, number], a: number) =>
      `rgba(${c[0]},${c[1]},${c[2]},${clamp(a, 0, 1).toFixed(3)})`;

    interface WordEntry {
      el: HTMLSpanElement;
      t: number;
      w: string;
      shown: boolean;
      rp: RepeatInfo | null;
      dur: number;
      runTail: boolean;
      cens: boolean;
      kw: string;
      exact?: boolean;
      bkText?: string;
      bkDur?: number;
    }

    interface ActiveLine {
      el: HTMLDivElement;
      words: WordEntry[];
      start: number;
      nowIdx: number;
    }

    interface ShockRing {
      r: number;
      v: number;
      a: number;
      w: number;
      k: number;
      ph: number;
      n: number;
      sp: [number, number, number][];
      c: number;
    }

    let curLine: ActiveLine | null = null;
    let curTrackId = '';
    let curLyricsRef: typeof player.lyrics = null;
    let lastLayoutRaw = '';
    let dirPlan: DirectorLinePlan[] = [];
    let lastIdx = -2;
    let lastRotatedIdx = -1;
    let lastMixComp = '';
    let last3dIdx = -1;
    let slot = 0;
    const durs: number[] = [];
    let lastLineChange = 0;

    let introState: { el: HTMLDivElement; words: { el: HTMLSpanElement; t: number; shown: boolean }[]; start: number } | null = null;
    let introKey = '';
    let cdNum = 0;
    let cdEl: HTMLDivElement | null = null;
    let hasStartedTrackLyrics = false;

    let lastDirFx = 0;
    const lastTagFx: Record<string, number> = Object.create(null);

    interface SpecParticle {
      ang: number;
      rad: number;
      spd: number;
      sz: number;
      a: number;
      c: number;
    }

    const specParticles: SpecParticle[] = [];
    let vinylAngle = 0;

    const hardResetLyrics = () => {
      dropLine();
      endIntro();
      clearFx();
      if (lyrEl) {
        lyrEl.querySelectorAll('.dws-line').forEach((n) => n.remove());
      }
      if (ghostEl) {
        ghostEl.classList.remove('go', 'gone');
        ghostEl.textContent = '';
      }
      if (kPrevEl) {
        kPrevEl.textContent = '';
        kPrevEl.style.opacity = '0';
      }
      if (kNextEl) {
        kNextEl.textContent = '';
        kNextEl.style.opacity = '0';
      }
      curLine = null;
      lastIdx = -2;
      lastRotatedIdx = -1;
      introKey = '';
      introState = null;
      cdNum = 0;
      hasStartedTrackLyrics = false;
      lastLineChange = 0;
      durs.length = 0;
    };

    const rings: ShockRing[] = [];
    let lastImpulse = 0;
    let lastLyrP = '';
    let lastProg = -1;
    let fpsFrames = 0;
    let fpsTimer = performance.now();
    let fpsVal = 0;

    const clearFx = () => {
      while (fxTimers.length) clearTimeout(fxTimers.pop());
      if (fxEl) fxEl.textContent = '';
      if (cdEl) {
        cdEl.remove();
        cdEl = null;
      }
      cdNum = 0;
    };

    const clearGhost = () => {
      if (!ghostEl) return;
      ghostEl.classList.remove('go');
      ghostEl.classList.add('gone');
      later(() => {
        if (ghostEl?.classList.contains('gone')) ghostEl.textContent = '';
      }, 600);
    };

    const dropLine = () => {
      const c = curLine;
      if (!c) return;
      curLine = null;
      // Immediately purge any previous exiting line so 3 lines never pile up
      if (lyrEl) {
        lyrEl.querySelectorAll('.dws-line.out').forEach((n) => n.remove());
      }
      if (c.el.classList.contains('vv-tpl')) {
        c.el.classList.add('out');
        later(() => c.el.remove(), 180);
        return;
      }
      const outCls = c.el.dataset.out3d
        ? `out-${c.el.dataset.out3d}`
        : `out-${OUTS[(Math.random() * OUTS.length) | 0]}`;
      c.el.classList.add('out', outCls);
      later(() => c.el.remove(), 260);
    };

    const endIntro = () => {
      if (!introState) return;
      const el = introState.el;
      el.classList.add('out', 'out-up');
      later(() => el.remove(), 900);
      introState = null;
    };

    const startIntro = (spanSec: number) => {
      if (!lyrEl) return;
      const words = INTROS[(Math.random() * INTROS.length) | 0].split(' ');
      const el = document.createElement('div');
      el.className = `dws-line dws-intro a-${['glitch', 'pop', 'rise'][(Math.random() * 3) | 0]}`;
      el.dataset.pos = 't1';
      const span = clamp(spanSec * 0.7, 1.2, 4.5);
      const list = words.map((w, i) => {
        const s = document.createElement('span');
        s.className = 'dws-w';
        s.textContent = w;
        el.appendChild(s);
        return { el: s, t: (i / words.length) * span, shown: false };
      });
      lyrEl.appendChild(el);
      introState = { el, words: list, start: performance.now() / 1000 };
    };

    const setCountdown = (n: number) => {
      if (n === cdNum) return;
      cdNum = n;
      if (cdEl) {
        const old = cdEl;
        old.classList.add('bye');
        later(() => old.remove(), 450);
        cdEl = null;
      }
      if (!n || !fxEl) return;
      const el = document.createElement('div');
      el.className = 'dws-cd';
      const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
      svg.setAttribute('viewBox', '0 0 100 100');
      const trk = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
      trk.setAttribute('class', 'trk');
      trk.setAttribute('cx', '50');
      trk.setAttribute('cy', '50');
      trk.setAttribute('r', '44');
      const arc = document.createElementNS('http://www.w3.org/2000/svg', 'circle');
      arc.setAttribute('class', 'arc');
      arc.setAttribute('cx', '50');
      arc.setAttribute('cy', '50');
      arc.setAttribute('r', '44');
      svg.appendChild(trk);
      svg.appendChild(arc);
      const bEl = document.createElement('b');
      bEl.textContent = String(n);
      const dots = document.createElement('i');
      for (let k = 0; k < 3; k++) {
        const sDot = document.createElement('s');
        if (k < n) sDot.classList.add('on');
        dots.appendChild(sDot);
      }
      el.appendChild(svg);
      el.appendChild(bEl);
      el.appendChild(dots);
      fxEl.appendChild(el);
      cdEl = el;
    };

    const fxChant = (rep: string, lineDur: number) => {
      if (!fxEl) return;
      const el = document.createElement('div');
      el.className = 'dws-chant';
      el.textContent = rep.toUpperCase().repeat(Math.max(18, Math.round(60 / Math.max(1, rep.length))));
      const animDur = Math.max(1.4, lineDur * 1.3);
      el.style.animationDuration = `${animDur.toFixed(2)}s`;
      fxEl.appendChild(el);
      later(() => el.remove(), animDur * 1000 + 200);
    };

    const fxGlitch = (rep: string, count: number, lineDur: number) => {
      if (!fxEl) return;
      const step = clamp(lineDur / Math.max(1, count), 0.14, 0.55);
      for (let i = 0; i < count; i++) {
        later(() => {
          if (!fxEl) return;
          const el = document.createElement('div');
          el.className = 'dws-gl';
          el.textContent = rep.toUpperCase();
          el.style.setProperty('--x', `${((Math.random() - 0.5) * 30).toFixed(1)}vw`);
          el.style.setProperty('--y', `${((Math.random() - 0.5) * 16).toFixed(1)}vh`);
          el.style.setProperty('--r', `${((Math.random() - 0.5) * 14).toFixed(1)}deg`);
          fxEl.appendChild(el);
          later(() => el.remove(), 520);
        }, i * step * 1000);
      }
    };

    const fxWords = (rep: string, count: number, lineDur: number) => {
      if (!fxEl) return;
      const step = clamp(lineDur / Math.max(1, count), 0.16, 0.5);
      const life = Math.max(1.3, lineDur + 0.9);
      const order = SIDES.map((_, i) => i).sort(() => Math.random() - 0.5);
      for (let i = 0; i < count; i++) {
        later(() => {
          if (!fxEl) return;
          const el = document.createElement('div');
          const sd = SIDES[order[i % order.length]];
          const d = Math.max(0.4, life - i * step);
          el.className = 'dws-fly';
          el.textContent = rep.toUpperCase();
          el.style.setProperty('--sx', sd[0]);
          el.style.setProperty('--sy', sd[1]);
          el.style.setProperty('--sr', sd[2]);
          el.style.setProperty('--y', `${(-18 + (i % 4) * 12 + (Math.random() - 0.5) * 4).toFixed(1)}vh`);
          el.style.setProperty('--x', `${((i % 2 ? 1 : -1) * (6 + Math.random() * 10)).toFixed(1)}vw`);
          el.style.setProperty('--rot', `${((Math.random() - 0.5) * 10).toFixed(1)}deg`);
          el.style.animationDuration = `${d.toFixed(2)}s`;
          fxEl.appendChild(el);
          later(() => el.remove(), d * 1000 + 100);
        }, i * step * 1000);
      }
    };

    const fxRedact = () => {
      if (!fxEl) return;
      const el = document.createElement('div');
      el.className = 'dws-tape';
      el.style.setProperty('--tr', `${((Math.random() < 0.5 ? -1 : 1) * (6 + Math.random() * 8)).toFixed(1)}deg`);
      el.style.setProperty('--ty', `${((Math.random() - 0.5) * 30).toFixed(1)}vh`);
      const tapeSpan = document.createElement('span');
      tapeSpan.textContent = '█ ЗАСЕКРЕЧЕНО █ ДАННЫЕ УДАЛЕНЫ '.repeat(6);
      el.appendChild(tapeSpan);
      fxEl.appendChild(el);
      later(() => el.remove(), 1300);
    };

    const fxBacking = (text: string, lineDur: number) => {
      if (!fxEl) return;
      const el = document.createElement('div');
      const side = Math.random() < 0.5;
      el.className = 'dws-bk';
      el.style.left = side ? `${4 + Math.random() * 10}vw` : 'auto';
      el.style.right = side ? 'auto' : `${4 + Math.random() * 10}vw`;
      el.style.top = `${(30 + Math.random() * 40).toFixed(1)}vh`;
      el.style.textAlign = side ? 'left' : 'right';
      el.style.setProperty('--dx', `${(side ? -1 : 1) * 3}vw`);
      const life = clamp(lineDur + 1.2, 1.4, 3.2);
      for (let i = 0; i < 4; i++) {
        const c = document.createElement('span');
        c.textContent = text;
        c.style.setProperty('--i', String(i));
        c.style.animationDuration = `${life}s`;
        el.appendChild(c);
      }
      fxEl.appendChild(el);
      later(() => el.remove(), life * 1000 + 600);
    };

    const fxDirector = (tag: string) => {
      if (!fxEl || !tag) return;
      const nowMs = performance.now();
      const globalCd = tag === 'shot' ? 1200 : 2200;
      const tagCd = tag === 'shot' ? 4500 : 11000;
      if (nowMs - lastDirFx < globalCd || nowMs - (lastTagFx[tag] || 0) < tagCd || fxEl.children.length >= 4) return;
      lastDirFx = nowMs;
      lastTagFx[tag] = nowMs;
      if (tag === 'shot' || tag === 'skull') {
        const fl = document.createElement('div');
        fl.className = `dws-fx-flash${tag === 'skull' ? ' red' : ''}`;
        fxEl.appendChild(fl);
        later(() => fl.remove(), 190);
        return;
      }
      if ((tag === 'bolt' || tag === 'speed') && lyrEl) {
        lyrEl.style.setProperty('--cam-r', `${((Math.random() < 0.5 ? -1 : 1) * 2.2).toFixed(2)}deg`);
      }
    };

    const triggerFx = (w: WordEntry) => {
      if (w.cens && (dw.censorFx ?? true)) fxRedact();
      if (w.bkText && (dw.backingFx ?? true)) fxBacking(w.bkText, w.bkDur || w.dur);
      if ((dw.smartDirector ?? true) && w.kw) fxDirector(w.kw);
      const r = w.rp;
      const cMode = dw.chantFx ?? 'auto';
      if (!r || w.runTail || cMode === 'off') return;
      if (r.kind === 'word') {
        fxWords(r.rep, r.count, w.dur);
        return;
      }
      const chant =
        cMode === 'chant' ||
        (cMode === 'auto' && !r.lead && !!r.vowel && (r.count >= 4 || w.dur >= 1.1));
      if (chant) fxChant(r.rep, w.dur);
      else fxGlitch(r.rep, r.count, w.dur);
    };

    const showLine = (
      text: string,
      lineDur: number,
      startAt: number,
      idx: number,
      lineWords?: { time_ms: number; text: string }[]
    ) => {
      if (!lyrEl) return;
      dropLine();

      const toks: { w: string; bk?: number; first?: boolean; grpText?: string }[] = [];
      let grp = 0;
      text.replace(/\(([^)]*)\)|([^()\s]+)/g, (m, inner, word) => {
        if (inner != null) {
          const ws = String(inner).split(/\s+/).filter(Boolean);
          grp++;
          ws.forEach((x, k) => toks.push({ w: x, bk: grp, first: k === 0, grpText: String(inner).trim() }));
        } else if (word) {
          toks.push({ w: word });
        }
        return m;
      });
      if (!toks.length) return;

      const words = toks.map((t) => t.w);
      const useDirector = dw.smartDirector ?? true;
      const plan = useDirector && idx >= 0 && dirPlan[idx] ? dirPlan[idx] : null;
      const animRaw = dw.lyricsAnim ?? 'mix';
      const anim = plan
        ? plan.anim
        : animRaw !== 'mix'
          ? animRaw
          : ANIMS[(Math.random() * ANIMS.length) | 0];
      const lst = plan ? plan.style : (dw.lyricsStyle ?? 'apple');

      const effModeRaw =
        stageAutoMode !== 'off' && rotatedTemplateId
          ? rotatedTemplateId
          : normalizeStageTemplate(dw.lyricsLayout ?? 'mix');
      const isVvTpl = isStageTemplateId(effModeRaw);
      let mc = '';
      if (isVvTpl) {
        mc = effModeRaw;
      } else if (stageAutoMode !== 'off' && rotatedTemplateId && MIX_COMPS.includes(rotatedTemplateId as any)) {
        mc = rotatedTemplateId;
      } else if (plan) {
        mc = plan.comp;
      } else if (effModeRaw === 'mix') {
        const pool = MIX_COMPS.filter((x) => x !== lastMixComp);
        mc = pool[(Math.random() * pool.length) | 0] || 'top';
        lastMixComp = mc;
      }
      const effComp = isVvTpl
        ? effModeRaw
        : stageAutoMode !== 'off' && rotatedTemplateId && MIX_COMPS.includes(rotatedTemplateId as any)
          ? rotatedTemplateId
          : plan
            ? plan.comp
            : effModeRaw === 'mix'
              ? mc
              : effModeRaw;

      const el = document.createElement('div');
      if (isVvTpl) {
        // Zero legacy a-*/s-* collisions on the 32 Studio templates!
        el.className = `dws-line vv-tpl t-${effComp}` + (plan?.isDrop ? ' dws-drop' : '');
      } else {
        el.className =
          `dws-line a-${anim} s-${lst}` +
          (mc ? ` c-${mc}` : '') +
          (plan?.isChorus ? ' dws-chorus' : '') +
          (plan?.isDrop ? ' dws-drop' : '') +
          (plan?.isShout ? ' dws-shout' : '') +
          (plan?.isWhisper ? ' dws-whisper' : '');
      }

      const align = text.length > 34 ? 1 : [0, 1, 2, 1][slot++ % 4];
      el.dataset.pos = `t${align}`;
      if (effComp === 'kinetic') el.dataset.kin = String(slot % 4);

      const ln = text.length;
      const maxWordLen = Math.max(...words.map((w) => w.length));
      let lenScale = ln <= 12 ? 1.12 : ln <= 22 ? 0.96 : ln <= 34 ? 0.78 : ln <= 48 ? 0.62 : 0.5;
      if (effComp === 'punch') {
        lenScale = maxWordLen <= 5 ? 1.0 : clamp(5.8 / maxWordLen, 0.34, 0.95);
      } else if (effComp === 'stack' || (effComp === 'kinetic' && el.dataset.kin === '3')) {
        if (words.length > 4) lenScale = Math.min(lenScale, 4.4 / words.length);
      }
      if (maxWordLen > 12) lenScale = Math.min(lenScale, 11 / maxWordLen);

      el.style.setProperty('--len', lenScale.toFixed(3));
      el.style.setProperty(
        '--rot',
        effComp !== 'top' ? '0deg' : `${((Math.random() - 0.5) * (words.length > 6 ? 2 : 6)).toFixed(2)}deg`
      );

      if (plan && (plan.isDrop || plan.isCount)) {
        fxDirector('shot');
        lyrEl.style.setProperty('--cam-rx', `${((Math.random() * 2 - 1) * 3.5).toFixed(2)}deg`);
        lyrEl.style.setProperty('--cam-ry', `${((Math.random() * 2 - 1) * 3.5).toFixed(2)}deg`);
      }

      const curLayout = layout;
      const use3d =
        effComp === 'wall' ||
        effComp === 'fly3d' ||
        (effComp === 'kinetic' && (el.dataset.kin === '0' || el.dataset.kin === '1'));

      let px = 50;
      let py = 50;
      if (use3d) {
        let idx3 = (Math.random() * P3D.length) | 0;
        if (idx3 === last3dIdx) idx3 = (idx3 + 1) % P3D.length;
        last3dIdx = idx3;
        const p = P3D[idx3];
        const tz0 = effComp === 'fly3d' ? -360 : p[9];
        const tzm = effComp === 'fly3d' ? -25 : p[10];
        const tz1 = effComp === 'fly3d' ? 58 : p[11];
        const outDir = effComp === 'fly3d' ? 'zfront' : p[12];
        const spreadX = ln > 24 ? 0 : ln > 14 ? 5 : 9;
        px = 50 + (Math.random() * 2 - 1) * spreadX;
        py = ln > 24 ? 50 : 40 + Math.random() * 20;
        el.style.setProperty('--x', `${px.toFixed(1)}vw`);
        el.style.setProperty('--y', `${py.toFixed(1)}vh`);
        el.style.setProperty('--ry0', `${p[0]}deg`);
        el.style.setProperty('--rym', `${p[1]}deg`);
        el.style.setProperty('--ry1', `${p[2]}deg`);
        el.style.setProperty('--rx0', `${p[3]}deg`);
        el.style.setProperty('--rxm', `${p[4]}deg`);
        el.style.setProperty('--rx1', `${p[5]}deg`);
        el.style.setProperty('--rz0', `${p[6]}deg`);
        el.style.setProperty('--rzm', `${p[7]}deg`);
        el.style.setProperty('--rz1', `${p[8]}deg`);
        el.style.setProperty('--tz0', `${tz0}px`);
        el.style.setProperty('--tzm', `${tzm}px`);
        el.style.setProperty('--tz1', `${tz1}px`);
        el.dataset.out3d = outDir;
      }

      let longest = 0;
      words.forEach((w, i) => {
        if (w.length > words[longest].length) longest = i;
      });
      const rps: (RepeatInfo | null)[] = words.map((w, i) => (toks[i].bk ? null : parseRepeat(w)));
      const norm = (w: string) => w.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
      const tail = new Array(words.length).fill(false);
      for (let i = 0; i < words.length; ) {
        let j = i + 1;
        while (j < words.length && !toks[i].bk && !toks[j].bk && norm(words[j]) && norm(words[j]) === norm(words[i])) {
          j++;
        }
        if (j - i >= 2 && norm(words[i]).length >= 2 && !rps[i]) {
          rps[i] = { kind: 'word', rep: words[i].replace(/[^а-яёa-z0-9]/gi, ''), count: j - i, run: true };
          for (let k = i + 1; k < j; k++) tail[k] = true;
        }
        i = j;
      }

      const SHORT_FUNC_WORDS = new Set([
        'в', 'с', 'к', 'и', 'а', 'у', 'о', 'я', 'на', 'не', 'но', 'да', 'то',
        'по', 'за', 'из', 'от', 'до', 'бы', 'же', 'ли', 'a', 'i', 'in', 'on',
        'to', 'of', 'it', 'is',
      ]);

      const wordWeight = (w: string, i: number): number => {
        const rp = rps[i];
        const clean = w.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
        let base: number;
        if (rp && !rp.run) {
          const syl = clean.match(/[аеёиоуыэюяaeiouy]+/gi)?.length ?? 0;
          base = Math.max(Math.max(1, syl), rp.count * 1.4);
        } else if (SHORT_FUNC_WORDS.has(clean)) {
          base = 0.55;
        } else {
          const syl = clean.match(/[аеёиоуыэюяaeiouy]+/gi)?.length ?? 0;
          base = Math.max(1, syl);
        }
        if (toks[i].bk) base *= 0.78;
        const lastCh = w.slice(-1);
        let pause = 0;
        if (i < words.length - 1) {
          if (lastCh === ',') pause = 0.52;
          else if (lastCh === '—' || lastCh === '–') pause = 0.42;
          else if (lastCh === ';' || lastCh === ':') pause = 0.6;
          else if (lastCh === '.' || lastCh === '!' || lastCh === '?' || lastCh === '…') pause = 0.72;
        }
        return base + pause;
      };

      const wt = words.map((w, i) => wordWeight(w, i));
      const totalWeight = wt.reduce((a, b) => a + b, 0) || 1;
      const naturalSpan = Math.max(0.75, totalWeight * 0.24);
      const phraseDur = Math.min(lineDur, Math.max(1.05, totalWeight * 0.44) + 0.3);
      const activeSpan = clamp(naturalSpan, phraseDur * 0.56, Math.min(phraseDur, lineDur) * 0.90);
      let acc = 0;
      const effMode = plan ? plan.mode : (dw.lyricsMode ?? 'words');
      const useCensor = dw.censorFx ?? true;

      // Align Enhanced LRC exact word timestamps if present
      const matchedExactTimes: (number | null)[] = new Array(words.length).fill(null);
      if (lineWords && lineWords.length > 0 && effMode !== 'line') {
        let lwPtr = 0;
        for (let i = 0; i < words.length; i++) {
          const tokNorm = norm(words[i]);
          if (lwPtr < lineWords.length) {
            let found = -1;
            const limit = Math.min(lineWords.length, lwPtr + 3);
            for (let j = lwPtr; j < limit; j++) {
              const lwNorm = norm(lineWords[j].text);
              if (lwNorm && tokNorm && (lwNorm === tokNorm || lwNorm.includes(tokNorm) || tokNorm.includes(lwNorm))) {
                found = j;
                break;
              }
            }
            if (found >= 0) {
              matchedExactTimes[i] = Math.max(0, lineWords[found].time_ms / 1000 - startAt);
              lwPtr = found + 1;
            } else if (lineWords.length === words.length) {
              matchedExactTimes[i] = Math.max(0, lineWords[i].time_ms / 1000 - startAt);
              lwPtr = i + 1;
            }
          }
        }
      }

      currentLineTextForIcons = text;

      // 100% word-by-word reveal for ALL 32 templates!
      const isArch = isVvTpl && (effComp === 'constellation' || effComp === 'mosaic');
      const archContainer = isArch ? document.createElement('div') : null;
      if (archContainer) {
        archContainer.className = 'vv-arch-row';
        el.appendChild(archContainer);
      }
      const typesetBox = isVvTpl && effComp === 'typeset' && words.length > 1 ? document.createElement('div') : null;
      if (typesetBox) typesetBox.className = 'vv-typeset-box';
      const bubbleStream = isVvTpl && effComp === 'storyboard' ? document.createElement('div') : null;
      if (bubbleStream) {
        bubbleStream.className = 'vv-bubble-stream';
        el.appendChild(bubbleStream);
      }

      const list: WordEntry[] = words.map((w, i) => {
        const s = document.createElement('span');
        const cens = useCensor && /\*{2,}/.test(w);
        const kw = useDirector && !toks[i].bk && !cens ? detectTag(w) : '';
        s.className =
          'dws-w' +
          (i === longest && w.length >= 4 && words.length > 1 && !toks[i].bk ? ' big' : '') +
          (rps[i] ? ' rp' : '') +
          (toks[i].bk ? ' bk' : '') +
          (cens ? ' cens' : '') +
          (kw ? ` kw-${kw}` : '');

        if (cens) {
          w.split(/(\*+)/).forEach((seg) => {
            if (!seg) return;
            if (seg[0] === '*') {
              const r = document.createElement('span');
              r.className = 'dws-redact';
              r.style.setProperty('--n', String(seg.length));
              const em = document.createElement('em');
              em.textContent = seg.length >= 3 ? 'ЦЕНЗУРА' : '18+';
              r.appendChild(em);
              s.appendChild(r);
            } else {
              s.appendChild(document.createTextNode(seg));
            }
          });
          const st = document.createElement('span');
          st.className = 'dws-stamp';
          st.textContent = 'СЕКРЕТНО';
          s.appendChild(st);
        } else {
          const rp = rps[i];
          const wordText = rp && rp.kind === 'word' && !rp.run ? w.split('-').join(' ') : w;
          if (effComp === 'fisheye') {
            [...wordText].forEach((ch, ci) => {
              const mid = (wordText.length - 1) / 2;
              const dist = Math.abs(ci - mid) / Math.max(1, mid);
              const fy = 1.28 - dist * 0.44;
              const ft = dist * 8;
              const cs = document.createElement('span');
              cs.className = 'vv-fish-ch';
              cs.style.setProperty('--fy', fy.toFixed(2));
              cs.style.setProperty('--ft', `${ft.toFixed(1)}px`);
              cs.textContent = ch;
              s.appendChild(cs);
            });
          } else {
            s.textContent = wordText;
          }
        }

        if (effComp === 'echo' || effComp === 'silverType' || effComp === 'prism') {
          s.dataset.echo = w;
        }
        if (isVvTpl) {
          const isLast = i === words.length - 1;
          const isFirst = i === 0;
          if (words.length > 1) {
            if (isLast) s.classList.add('vv-tail');
            else if (isFirst || i < Math.floor(words.length / 2)) s.classList.add('vv-lead');
            else s.classList.add('vv-mid');
          } else {
            s.classList.add('vv-tail');
          }
          if (effComp === 'broadside') {
            const ang = i % 2 === 0 ? -4.5 : 4.5;
            s.style.setProperty('--vv-rot', `${ang}deg`);
            s.style.setProperty('--vv-indent', `${i % 2 === 0 ? -4 : 4}vw`);
          } else if (effComp === 'stomp') {
            s.style.setProperty('--vv-rot', `${i % 2 === 0 ? -6 : 4}deg`);
          } else if (effComp === 'slant') {
            s.style.setProperty('--vv-rot', `${i % 2 === 0 ? -10 : 9}deg`);
          } else if (effComp === 'scatter') {
            const sx = [20, 68, 34, 58, 46, 74][i % 6];
            const sy = [24, 28, 56, 70, 44, 58][i % 6];
            s.style.setProperty('--sx', `${sx}%`);
            s.style.setProperty('--sy', `${sy}%`);
          } else if (isArch) {
            const mid = (words.length - 1) / 2;
            const normIdx = words.length > 1 ? (i - mid) / Math.max(1, mid) : 0;
            s.style.setProperty('--arc-deg', `${(normIdx * 12).toFixed(1)}deg`);
            s.style.setProperty('--arc-y', `${(normIdx * normIdx * 32).toFixed(1)}px`);
          }
        }
        if (stageStickers && !cens) {
          const stk = detectWordIcon(w);
          if (stk) {
            const stEl = document.createElement('span');
            stEl.className = 'vox-sticker';
            stEl.textContent = stk;
            s.appendChild(stEl);
          }
        }

        if (effComp === 'stack' || (effComp === 'kinetic' && el.dataset.kin === '3')) {
          s.style.setProperty('--sx', `${((i % 2 === 0 ? -1 : 1) * (2 + (i % 3) * 2.2)).toFixed(1)}vw`);
          s.style.setProperty('--sr', `${((i % 2 === 0 ? -1 : 1) * (1.5 + Math.random() * 2)).toFixed(1)}deg`);
        }

        if (archContainer) {
          archContainer.appendChild(s);
        } else if (bubbleStream) {
          bubbleStream.appendChild(s);
        } else if (typesetBox && i === words.length - 1) {
          typesetBox.appendChild(s);
          el.appendChild(typesetBox);
        } else {
          el.appendChild(s);
        }
        const exactT = matchedExactTimes[i];
        const fallbackT = effMode === 'line' ? i * 0.045 : (acc / totalWeight) * activeSpan;
        const t = exactT !== null ? exactT : fallbackT;
        acc += wt[i];
        let wd: number;
        if (exactT !== null) {
          const nextExact = matchedExactTimes.slice(i + 1).find((x): x is number => x !== null);
          wd = nextExact !== undefined ? Math.max(0.12, nextExact - exactT) : Math.max(0.2, lineDur - exactT);
        } else {
          wd = effMode === 'line' ? lineDur * 0.6 : (wt[i] / totalWeight) * activeSpan;
        }
        const entry: WordEntry = {
          el: s,
          t,
          w,
          shown: false,
          rp: rps[i],
          dur: wd,
          runTail: tail[i],
          cens,
          kw,
          exact: exactT !== null,
        };
        if (toks[i].bk && toks[i].first) entry.bkText = toks[i].grpText;
        return entry;
      });

      list.forEach((o, i) => {
        if (o.bkText) {
          let d = 0;
          for (let k = i; k < list.length && toks[k].bk === toks[i].bk; k++) d += list[k].dur;
          o.bkDur = d;
        }
      });
      list.forEach((o, i) => {
        if (o.rp && o.rp.run) {
          let d = 0;
          for (let k = i; k < i + o.rp.count; k++) d += list[k].dur;
          o.dur = d;
        }
      });

      lyrEl.appendChild(el);

      const W = window.innerWidth;
      const H = window.innerHeight;
      const skipAutoFit =
        effComp === 'punch' ||
        effComp === 'scatter' ||
        effComp === 'storyboard' ||
        effComp === 'clippings' ||
        effComp === 'constellation' ||
        effComp === 'mosaic' ||
        effComp === 'broadside' ||
        effComp === 'cutscene';
      if (!skipAutoFit && W > 0 && H > 0) {
        const ow = el.offsetWidth;
        const oh = el.offsetHeight;
        const maxW = W * (use3d ? 0.72 : 0.82);
        const maxH = H * (use3d ? 0.62 : 0.72);
        let fit = 1;
        if (ow > maxW || oh > maxH) {
          fit = Math.min(maxW / Math.max(1, ow), maxH / Math.max(1, oh));
          el.style.setProperty('--len', Math.max(0.32, lenScale * fit * 0.96).toFixed(3));
        }
        if (use3d) {
          const halfW = (ow * Math.min(1, fit) * 1.15) / 2;
          const halfH = (oh * Math.min(1, fit) * 1.15) / 2;
          const minX = ((halfW + W * 0.08) / W) * 100;
          const maxX = 100 - minX;
          const minY = ((halfH + H * 0.1) / H) * 100;
          const maxY = 100 - minY;
          const cx = minX <= maxX ? clamp(px, minX, maxX) : 50;
          const cy = minY <= maxY ? clamp(py, minY, maxY) : 50;
          el.style.setProperty('--x', `${cx.toFixed(1)}vw`);
          el.style.setProperty('--y', `${cy.toFixed(1)}vh`);
        }
      }

      if (isVvTpl && effComp === 'constellation') {
        const ec = document.createElement('div');
        ec.className = 'vv-eclipse';
        el.appendChild(ec);
      }
      if (bubbleStream) {
        const bar = document.createElement('div');
        bar.className = 'vv-chat-bar';
        const send = document.createElement('div');
        send.className = 'vv-chat-send';
        send.textContent = '↑';
        bar.appendChild(send);
        el.appendChild(bar);
      }
      curLine = { el, words: list, start: startAt, nowIdx: -1 };
    };

    const onResize = () => {
      if (speakerCanvas) {
        speakerCanvas.width = window.innerWidth;
        speakerCanvas.height = window.innerHeight;
      }
    };
    onResize();
    window.addEventListener('resize', onResize);

    const drawVinylAndSpectrum = (nowSec: number, dt: number, pulse: number, kick: number) => {
      const mode = effectiveLayout;
      if (!speakerCanvas || (mode !== 'vinyl' && mode !== 'visualizer')) return;
      if (speakerCanvas !== cachedSpeakerEl) {
        cachedSpeakerEl = speakerCanvas;
        cachedSpeakerCtx = speakerCanvas.getContext('2d');
      }
      const g = cachedSpeakerCtx;
      if (!g) return;
      if (speakerCanvas.width !== window.innerWidth || speakerCanvas.height !== window.innerHeight) {
        speakerCanvas.width = window.innerWidth;
        speakerCanvas.height = window.innerHeight;
      }
      const W = speakerCanvas.width;
      const H = speakerCanvas.height;
      g.clearRect(0, 0, W, H);

      let cx = W / 2;
      let cy = H * (effectiveLines.length > 0 ? 0.52 : 0.48);
      if (dw.shake ?? true) {
        const k = kick * kick * ((dw.quakeAmp ?? 100) / 100) * 6;
        cx += Math.sin(nowSec * 83) * k;
        cy += Math.cos(nowSec * 97) * k;
      }

      const R = Math.min(W, H) * (effectiveLines.length > 0 ? 0.165 : 0.21);
      const colA = player.colors.a;
      const colB = player.colors.b;
      const colC = player.colors.c;

      // Radial 64-band FFT spectrum ring
      const spec = player.telemetry.spectrum;
      const bars = 64;
      g.save();
      g.globalCompositeOperation = 'lighter';
      for (let i = 0; i < bars; i++) {
        const ang = (i / bars) * Math.PI * 2 - Math.PI / 2 + nowSec * 0.15;
        const raw = spec.length > 0 ? (spec[i % spec.length] ?? 0) : 0.06;
        const amp = (player.isPlaying ? raw : 0.05) * (0.65 + pulse * 0.85);
        const len = 6 + amp * R * 0.92;
        const r0 = R * (1.06 + pulse * 0.06);
        const r1 = r0 + len;
        const c = i % 3 === 0 ? colB : i % 3 === 1 ? colA : colC;
        g.strokeStyle = rgba(c, 0.38 + Math.min(0.55, amp));
        g.lineWidth = Math.max(2, R * 0.042);
        g.lineCap = 'round';
        g.beginPath();
        g.moveTo(cx + Math.cos(ang) * r0, cy + Math.sin(ang) * r0);
        g.lineTo(cx + Math.cos(ang) * r1, cy + Math.sin(ang) * r1);
        g.stroke();
      }
      g.restore();

      // Bass particle bursts flying outward from spectrum
      if (player.isPlaying && kick > 0.30 && specParticles.length < 48) {
        const count = 3 + ((kick * 5) | 0);
        for (let i = 0; i < count; i++) {
          specParticles.push({
            ang: Math.random() * Math.PI * 2,
            rad: R * 1.08,
            spd: 70 + Math.random() * 140 + kick * 120,
            sz: 2 + Math.random() * 3.5,
            a: 0.75 + Math.random() * 0.25,
            c: i % 2,
          });
        }
      }
      for (let i = specParticles.length - 1; i >= 0; i--) {
        const p = specParticles[i];
        p.rad += p.spd * dt;
        p.a *= Math.exp(-dt * 1.9);
        if (p.a < 0.03 || p.rad > Math.max(W, H) * 0.65) {
          specParticles.splice(i, 1);
          continue;
        }
        g.fillStyle = rgba(p.c ? colB : colA, p.a);
        g.beginPath();
        g.arc(cx + Math.cos(p.ang) * p.rad, cy + Math.sin(p.ang) * p.rad, p.sz, 0, Math.PI * 2);
        g.fill();
      }

      // Shockwave rings
      if ((dw.shockwaves ?? false) && kick > 0.35 && lastImpulse <= 0.35 && rings.length < 5) {
        const sp: [number, number, number][] = [];
        for (let i = 0; i < 8; i++) sp.push([Math.random() * 6.2832, 0.7 + Math.random() * 1.4, Math.random()]);
        rings.push({
          r: 1,
          v: 0.9 + kick * 1.6,
          a: 0.35 + kick * 0.6,
          w: 2 + kick * 6,
          k: kick,
          ph: Math.random() * 6.28,
          n: 3 + ((Math.random() * 3) | 0),
          sp,
          c: rings.length % 2,
        });
      }
      lastImpulse = kick;

      const maxR = Math.hypot(W, H) * 0.6;
      for (let i = rings.length - 1; i >= 0; i--) {
        const r = rings[i];
        r.r += r.v * dt * 1.6;
        r.a *= Math.exp(-dt * 1.85);
        const rad = R * r.r;
        if (r.a < 0.025 || rad > maxR) {
          rings.splice(i, 1);
          continue;
        }
        g.lineWidth = r.w * (1 + r.r * 0.35);
        g.strokeStyle = rgba(r.c ? colB : colA, r.a);
        g.beginPath();
        g.arc(cx, cy, rad, 0, 6.2832);
        g.stroke();
      }

      const discR = R * (1 + pulse * 0.05);
      if (player.isPlaying) {
        vinylAngle += dt * (1.2 + pulse * 0.9);
      }

      if (mode === 'vinyl') {
        g.save();
        g.translate(cx, cy);
        g.rotate(vinylAngle);

        const grad = g.createRadialGradient(0, 0, discR * 0.25, 0, 0, discR);
        grad.addColorStop(0, '#1c1c24');
        grad.addColorStop(0.65, '#0b0b10');
        grad.addColorStop(1, '#181822');
        g.fillStyle = grad;
        g.beginPath();
        g.arc(0, 0, discR, 0, Math.PI * 2);
        g.fill();

        g.strokeStyle = 'rgba(255,255,255,0.07)';
        g.lineWidth = 1;
        for (let gr = 0.48; gr < 0.95; gr += 0.09) {
          g.beginPath();
          g.arc(0, 0, discR * gr, 0, Math.PI * 2);
          g.stroke();
        }

        const sheen = g.createLinearGradient(-discR, -discR, discR, discR);
        sheen.addColorStop(0, 'rgba(255,255,255,0.14)');
        sheen.addColorStop(0.5, 'rgba(255,255,255,0)');
        sheen.addColorStop(1, 'rgba(255,255,255,0.10)');
        g.fillStyle = sheen;
        g.beginPath();
        g.arc(0, 0, discR, 0, Math.PI * 2);
        g.fill();

        const cap = discR * 0.44;
        if (circleImg) {
          g.drawImage(circleImg, -cap, -cap, cap * 2, cap * 2);
        } else {
          g.fillStyle = rgba(colA, 0.85);
          g.beginPath();
          g.arc(0, 0, cap, 0, Math.PI * 2);
          g.fill();
        }
        g.fillStyle = '#08080c';
        g.beginPath();
        g.arc(0, 0, discR * 0.055, 0, Math.PI * 2);
        g.fill();
        g.restore();
      } else {
        const cap = discR * 0.72;
        g.save();
        g.shadowColor = rgba(colA, 0.85);
        g.shadowBlur = 38 + pulse * 36;
        if (circleImg) {
          g.drawImage(circleImg, cx - cap, cy - cap, cap * 2, cap * 2);
        } else {
          g.fillStyle = rgba(colA, 0.8);
          g.beginPath();
          g.arc(cx, cy, cap, 0, Math.PI * 2);
          g.fill();
        }
        g.restore();
        g.lineWidth = Math.max(2, R * 0.03);
        g.strokeStyle = rgba(colB, 0.85);
        g.beginPath();
        g.arc(cx, cy, cap, 0, Math.PI * 2);
        g.stroke();
      }
    };

    let raf = 0;
    let prevTs = performance.now();
    let lastDrawTs = 0;
    let cachedSpeakerEl: HTMLCanvasElement | null = null;
    let cachedSpeakerCtx: CanvasRenderingContext2D | null = null;
    let smoothBass = 0;
    let smoothKick = 0;
    let smoothPos = 0;
    let lastTelPos = -1;
    let prevVocalEnergy = 0;
    let avgVocalFlux = 0.02;
    let lastCurText = '';
    let lastDurText = '';

    const frame = (ts: number) => {
      raf = 0;
      if (!player.stageOpen) return;
      raf = requestAnimationFrame(frame);

      const lim = dw.fpsLimit ?? 'native';
      const minStep =
        lim === '30' ? 32.0
        : lim === '60' ? 15.8
        : lim === '120' ? 7.8
        : lim === '144' ? 6.4
        : 0;
      if (minStep > 0 && ts - lastDrawTs < minStep) return;
      lastDrawTs = ts;

      const dt = Math.min(0.1, (ts - prevTs) / 1000 || 0.016);
      prevTs = ts;
      const nowSec = ts / 1000;

      // Interpolate audio position & extrapolate from telemetryUpdatedAt (fixes macOS lag)
      const telPos = player.telemetry.position_sec;
      const playSpeed = player.settings?.playback_speed ?? 1.0;
      if (player.isPlaying) {
        smoothPos += dt * playSpeed;
        const ageSec =
          player.telemetryUpdatedAt > 0
            ? Math.min(0.5, Math.max(0, (ts - player.telemetryUpdatedAt) / 1000))
            : 0;
        const targetPos = telPos + ageSec * playSpeed;
        if (Math.abs(targetPos - smoothPos) > 0.14) {
          smoothPos = targetPos;
        } else {
          smoothPos += (targetPos - smoothPos) * 0.25;
        }
      } else {
        smoothPos = telPos;
      }
      if (Math.abs(telPos - lastTelPos) > 0.001) {
        lastTelPos = telPos;
      }

      // Вычисляем реальную энергию вокальных формант (320 Гц - 3.3 кГц, полосы 12..24) и сибилянтов (3.3 - 7.8 кГц, 24..28)
      const spec = player.telemetry.spectrum;
      let vocalEnergy = 0;
      let attackEnergy = 0;
      if (player.isPlaying && spec && spec.length >= 28) {
        let lowSum = 0;
        for (let b = 0; b < 6; b++) lowSum += spec[b] ?? 0;
        const bassBleed = (lowSum / 6) * 0.22;

        let formSum = 0;
        for (let b = 12; b < 24; b++) formSum += spec[b] ?? 0;
        vocalEnergy = Math.max(0, formSum / 12 - bassBleed);

        let sibSum = 0;
        for (let b = 24; b < 28; b++) sibSum += spec[b] ?? 0;
        attackEnergy = vocalEnergy * 0.72 + (sibSum / 4) * 0.28;
      }
      const vocalFlux = Math.max(0, attackEnergy - prevVocalEnergy);
      prevVocalEnergy = attackEnergy;
      avgVocalFlux = avgVocalFlux * 0.92 + vocalFlux * 0.08;

      const rawPulse = player.isPlaying ? player.telemetry.bass : 0;
      const rawKick = player.isPlaying ? player.telemetry.beat_impulse : 0;
      const atk = 1 - Math.exp(-dt * 30);
      const rel = 1 - Math.exp(-dt * 12);
      smoothBass += (rawPulse - smoothBass) * (rawPulse > smoothBass ? atk : rel);
      smoothKick += (rawKick - smoothKick) * (rawKick > smoothKick ? atk : rel);
      const pulse = smoothBass;
      const kick = smoothKick;

      if (backdropCanvas && !vidOk) {
        backdropCanvas.style.transform = `translate3d(0,0,0) scale(${(1.2 + pulse * 0.06).toFixed(3)})`;
      }

      // #2 Live Camera & Drop Lights
      if (stageRootEl) {
        if (liveCamera && player.isPlaying) {
          const camZoom = (1 + pulse * 0.032 + kick * 0.018).toFixed(4);
          const camSx = (Math.sin(nowSec * 0.55) * (6 + pulse * 8)).toFixed(2);
          const camSy = (Math.cos(nowSec * 0.42) * (4 + pulse * 6)).toFixed(2);
          const camSr = (Math.sin(nowSec * 0.35) * (0.4 + pulse * 0.9)).toFixed(2);
          stageRootEl.style.setProperty('--cam-zoom', camZoom);
          stageRootEl.style.setProperty('--cam-sx', `${camSx}px`);
          stageRootEl.style.setProperty('--cam-sy', `${camSy}px`);
          stageRootEl.style.setProperty('--cam-sr', `${camSr}deg`);
        } else {
          stageRootEl.style.setProperty('--cam-zoom', '1');
          stageRootEl.style.setProperty('--cam-sx', '0px');
          stageRootEl.style.setProperty('--cam-sy', '0px');
          stageRootEl.style.setProperty('--cam-sr', '0deg');
        }
      }
      if (dropLightEl) {
        dropLightEl.style.opacity = liveCamera && player.isPlaying && kick > 0.28
          ? Math.min(0.85, kick * 0.9).toFixed(3)
          : '0';
      }

      // Track & lyrics change hard reset (prevents stale lines from previous tracks)
      const tk = track?.id ?? '';
      if (tk !== curTrackId) {
        if (stageAutoMode !== 'off' && stageRotateEvery === 'track' && curTrackId && tk) {
          advanceSmartRotation(null, track?.title ?? '', 0);
        }
        curTrackId = tk;
        hardResetLyrics();
        for (const k in lastTagFx) delete lastTagFx[k];
      }

      if (player.lyrics !== curLyricsRef) {
        curLyricsRef = player.lyrics;
        hardResetLyrics();
        dirPlan = effectiveLines.length ? buildDirectorPlan(effectiveLines) : [];
      }

      const curLayoutRaw = effectiveStageMode;
      if (curLayoutRaw !== lastLayoutRaw) {
        lastLayoutRaw = curLayoutRaw;
        lastIdx = -2;
      }

      // Camera reactive tilt + #5 Smart Typography drop energy
      if (lyrEl) {
        const curLay = effectiveLayout;
        const isDropNow = player.isPlaying && (pulse > 0.55 || kick > 0.38);
        lyrEl.classList.toggle('is-drop', isDropNow);
        if (stageRootEl) stageRootEl.classList.remove('dws-ed-invert');
        if (kick > 0.36 && curLay === 'crt') {
          lyrEl.style.setProperty('--cam-r', `${((Math.random() < 0.5 ? -1 : 1) * (0.8 + kick * 1.4)).toFixed(2)}deg`);
        }
        const pStr = pulse.toFixed(3);
        if (pStr !== lastLyrP) {
          lastLyrP = pStr;
          lyrEl.style.setProperty('--p', pStr);
          if (fxEl && cdEl) fxEl.style.setProperty('--p', pStr);
        }
      }

      // Progress bar direct update
      if ((dw.stageProgress ?? true) && progBarEl && progCurEl && progDurEl && !seekDragging) {
        const curT = smoothPos;
        const totT = player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 0);
        const r = totT > 0 ? clamp(curT / totT, 0, 1) : 0;
        const pr = Math.round(r * 2000) / 2000;
        if (pr !== lastProg) {
          lastProg = pr;
          progBarEl.style.transform = `scaleX(${pr})`;
        }
        const curTxt = formatTime(curT);
        if (curTxt !== lastCurText) {
          lastCurText = curTxt;
          progCurEl.textContent = curTxt;
        }
        const durTxt = formatTime(totT);
        if (durTxt !== lastDurText) {
          lastDurText = durTxt;
          progDurEl.textContent = durTxt;
        }
      }

      // Lyrics polling & waiting countdown / intro phrase (synced OR auto-teleprompter)
      const lines = effectiveLines.length > 0 ? effectiveLines : null;
      const offsetSec = (dw.lyricsOffset ?? 0) / 1000;
      const tPos = smoothPos + offsetSec;
      voxelLiveFrame.pos = tPos;
      voxelLiveFrame.bass = pulse;
      voxelLiveFrame.kick = kick;
      voxelLiveFrame.vocal = vocalEnergy;
      voxelLiveFrame.playing = player.isPlaying;

      if ((dw.lyrics ?? true) && lines && lines.length > 0) {
        let idx = -1;
        for (let i = 0; i < lines.length; i++) {
          if (lines[i].time_ms / 1000 <= tPos + 0.015) idx = i;
          else break;
        }
        if (idx < 0 && tPos < 0.6) {
          hasStartedTrackLyrics = false;
        } else if (idx >= 0) {
          hasStartedTrackLyrics = true;
        }

        // Karaoke context
        if (kPrevEl && kNextEl) {
          if ((dw.lyricsLayout ?? 'mix') === 'karaoke' && idx >= 0) {
            kPrevEl.textContent = idx > 0 ? lines[idx - 1].text : '';
            kNextEl.textContent = idx + 1 < lines.length ? lines[idx + 1].text : '';
            kPrevEl.style.opacity = kPrevEl.textContent ? '1' : '0';
            kNextEl.style.opacity = kNextEl.textContent ? '1' : '0';
          } else {
            kPrevEl.style.opacity = '0';
            kNextEl.style.opacity = '0';
          }
        }

        if (idx !== lastIdx) {
          if (lastLineChange && lastIdx >= 0) {
            const ldt = tPos - lastLineChange;
            if (ldt > 0.8 && ldt < 12) {
              durs.push(ldt);
              if (durs.length > 12) durs.shift();
            }
          }
          lastIdx = idx;
          activeLineIdx = idx;
          lastLineChange = tPos;
          if (stageAutoMode !== 'off' && idx >= 0 && idx !== lastRotatedIdx) {
            const p = dirPlan[idx] ?? null;
            const lnTxt = (lines[idx]?.text ?? '').trim();
            let rotated = false;
            if (!rotatedTemplateId) {
              advanceSmartRotation(p, lnTxt, idx);
              rotated = true;
            } else if (stageRotateEvery === 'smart') {
              if (p?.shouldSwitchSection || p?.isDrop || (kick > 0.52 && idx - lastRotatedIdx >= 2)) {
                advanceSmartRotation(p, lnTxt, idx);
                rotated = true;
              }
            } else if (stageRotateEvery === '4lines' && idx > 0 && idx % 4 === 0) {
              advanceSmartRotation(p, lnTxt, idx);
              rotated = true;
            } else if (stageRotateEvery === '8lines' && idx > 0 && idx % 8 === 0) {
              advanceSmartRotation(p, lnTxt, idx);
              rotated = true;
            }
            if (rotated) {
              lastRotatedIdx = idx;
              lastLayoutRaw = rotatedTemplateId || effectiveStageMode;
            }
          }
          const text = idx >= 0 ? (lines[idx].text || '').replace(/\s+/g, ' ').trim() : '';
          if (idx >= 0) {
            endIntro();
            setCountdown(0);
          }
          if (!text || /^[\s♪•.…-]*$/.test(text)) {
            dropLine();
          } else if (isStageTemplateId(effectiveStageMode)) {
            dropLine();
            clearGhost();
          } else {
            const curStartSec = lines[idx].time_ms / 1000;
            const nxStartSec = idx + 1 < lines.length ? lines[idx + 1].time_ms / 1000 : NaN;
            const med = durs.length ? durs.slice().sort((a, b) => a - b)[durs.length >> 1] : 3.2;
            const rawDur = Number.isFinite(nxStartSec) && nxStartSec - curStartSec > 0.4 ? nxStartSec - curStartSec : med;
            const lineDur = clamp(rawDur, 0.8, 9);
            showLine(text, lineDur, curStartSec, idx, lines[idx].words);
          }
        }

        // Waiting / countdown ONLY before the very first vocal line of the track
        if (!curLine && idx < 0 && !hasStartedTrackLyrics) {
          let nextLineT = NaN;
          for (const ln of lines) {
            const lt = ln.time_ms / 1000;
            if (lt > tPos + 0.05 && ln.text && !/^[\s♪•.…-]*$/.test(ln.text)) {
              nextLineT = lt;
              break;
            }
          }
          if (Number.isFinite(nextLineT)) {
            const gap = nextLineT - tPos;
            if ((dw.introPhrase ?? true) && !isStageTemplateId(effectiveStageMode) && introKey !== tk && gap >= 5 && tPos > 0.4) {
              introKey = tk;
              startIntro(gap - 3.4);
            }
            if (introState) {
              const elSec = nowSec - introState.start;
              for (const w of introState.words) {
                if (!w.shown && w.t <= elSec) {
                  w.shown = true;
                  w.el.classList.add('in');
                }
              }
              if (gap < 3.5) endIntro();
            }
            setCountdown((dw.countdown ?? true) && gap <= 3.05 && gap > 0.12 ? Math.ceil(gap - 0.05) : 0);
          } else {
            setCountdown(0);
          }
        } else {
          if (cdNum) setCountdown(0);
          if (introState) endIntro();
        }
      } else {
        if (curLine) {
          dropLine();
          clearGhost();
        }
        setCountdown(0);
        endIntro();
      }

      // Word-by-word progressive reveal inside current line (anchored to track time tPos + vocal FFT onset)
      if (curLine) {
        const elapsed = Math.max(0, tPos - curLine.start);
        const useVocalSnap = (dw.vocalSync ?? true) && (dw.lyricsMode ?? 'words') !== 'line';
        const vocalAttack = vocalFlux > Math.max(0.032, avgVocalFlux * 1.85);
        let lastShown = -1;
        for (let i = 0; i < curLine.words.length; i++) {
          const w = curLine.words[i];
          if (!w.shown) {
            if (w.exact || !useVocalSnap) {
              if (w.t <= elapsed) {
                w.shown = true;
                w.el.classList.add('in');
                if ((w.rp || w.cens || w.bkText || w.kw) && elapsed - w.t < 0.6) {
                  triggerFx(w);
                }
              }
            } else if (w.t <= elapsed) {
              const holdSilence = i > 0 && vocalEnergy < 0.035 && elapsed - w.t < 0.075;
              if (!holdSilence) {
                w.shown = true;
                w.el.classList.add('in');
                if ((w.rp || w.cens || w.bkText || w.kw) && elapsed - w.t < 0.6) {
                  triggerFx(w);
                }
              }
            } else if (
              i > 0 &&
              curLine.words[i - 1].shown &&
              w.t - elapsed <= 0.095 &&
              (vocalAttack || (kick > 0.35 && w.t - elapsed <= 0.06))
            ) {
              const delta = (w.t - elapsed) * 0.35;
              w.shown = true;
              w.el.classList.add('in');
              if ((w.rp || w.cens || w.bkText || w.kw) && elapsed - w.t < 0.6) {
                triggerFx(w);
              }
              for (let k = i + 1; k < curLine.words.length; k++) {
                const wk = curLine.words[k];
                if (!wk.exact && !wk.shown) {
                  wk.t = Math.max(elapsed + (k - i) * 0.05, wk.t - delta);
                }
              }
            }
          }
          if (w.shown) lastShown = i;
        }
        if (lastShown !== curLine.nowIdx) {
          if (curLine.nowIdx >= 0) {
            curLine.words[curLine.nowIdx].el.classList.remove('now');
            curLine.words[curLine.nowIdx].el.classList.add('past');
          }
          if (lastShown >= 0) {
            curLine.words[lastShown].el.classList.add('now');
            if ((dw.ghostWord ?? true) && ghostEl && !isStageTemplateId(effectiveStageMode) && (dw.lyricsMode ?? 'words') === 'words') {
              const gw = curLine.words[lastShown];
              ghostEl.textContent = gw.cens
                ? '█████'
                : gw.rp
                  ? gw.rp.kind === 'word'
                    ? gw.rp.rep
                    : gw.rp.kind === 'stretch' && gw.w.indexOf('-') < 0
                      ? gw.w.replace(/([а-яёa-z])\1{2,}/i, '$1')
                      : gw.w.split('-')[gw.rp.lead ? gw.w.split('-').length - 1 : 0]
                  : gw.w;
              ghostEl.classList.remove('go', 'gone');
              requestAnimationFrame(() => ghostEl?.classList.add('go'));
            }
          }
          curLine.nowIdx = lastShown;
        }
      }

      drawVinylAndSpectrum(nowSec, dt, pulse, kick);

      fpsFrames++;
      if (ts - fpsTimer > 1000) {
        fpsVal = fpsFrames;
        fpsFrames = 0;
        fpsTimer = ts;
        if (dw.debugHud) {
          hudText =
            `Сцена: ${dw.stageLayout ?? 'crt'}\n` +
            `Фон: ${vidOk ? 'видео трека' : 'обложка'}\n` +
            `Текст: ${player.lyrics?.source ?? '—'} (${lines?.length ?? 0})\n` +
            `Строка: ${lastIdx >= 0 ? lastIdx + 1 : '—'} | FPS: ${fpsVal}`;
        }
      }
    };

    $effect(() => {
      if (player.stageOpen && raf === 0) {
        raf = requestAnimationFrame(frame);
      }
    });

    if (player.stageOpen) {
      raf = requestAnimationFrame(frame);
    }

    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', onResize);
      clearFx();
      endIntro();
      if (curLine) {
        curLine.el.remove();
        curLine = null;
      }
      if (lyrEl) {
        lyrEl.querySelectorAll('.dws-line').forEach((n) => n.remove());
      }
    };
  });

  function calcRatio(el: HTMLElement, clientX: number) {
    const rect = el.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - rect.left) / Math.max(1, rect.width)));
  }

  function onSeekDown(e: PointerEvent) {
    e.stopPropagation();
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    seekDragging = true;
    seekPreviewRatio = calcRatio(el, e.clientX);
    if (progBarEl) progBarEl.style.transform = `scaleX(${seekPreviewRatio})`;
    if (progCurEl) progCurEl.textContent = formatTime(seekPreviewRatio * dur);
  }

  function onSeekMove(e: PointerEvent) {
    if (!seekDragging) return;
    e.stopPropagation();
    seekPreviewRatio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
    if (progBarEl) progBarEl.style.transform = `scaleX(${seekPreviewRatio})`;
    if (progCurEl) progCurEl.textContent = formatTime(seekPreviewRatio * dur);
  }

  function onSeekUp(e: PointerEvent) {
    if (!seekDragging) return;
    e.stopPropagation();
    const ratio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
    seekDragging = false;
    seekPreviewRatio = null;
    player.seek(ratio * dur);
  }

  let stageVolTimer: ReturnType<typeof setTimeout> | null = null;
  let stageVolPct = $state<number | null>(null);
  function onStageWheel(e: WheelEvent) {
    e.preventDefault();
    const cur = player.settings?.volume ?? 0.8;
    const step = e.deltaY < 0 ? 0.05 : -0.05;
    const next = Math.min(1, Math.max(0, Math.round((cur + step) * 100) / 100));
    player.setVolume(next);
    stageVolPct = Math.round(next * 100);
    if (stageVolTimer) clearTimeout(stageVolTimer);
    stageVolTimer = setTimeout(() => {
      stageVolPct = null;
      stageVolTimer = null;
    }, 1100);
  }
</script>

{#if player.stageOpen && track}
  <div
    bind:this={stageRootEl}
    class="dws-root dws-lay-{effectiveLayout} dws-comp-{effectiveStageMode}"
    class:dws-studio-active={isStageTemplateId(effectiveStageMode)}
    class:dws-vid-ok={vidOk}
    class:dws-fs={stageFullscreen}
    class:dws-no-mblur={!stageMotionBlur}
    data-theme={stageTheme}
    style="--dws-font: {resolvedStageFont}; {paletteVarsStyle}"
    role="dialog"
    tabindex="-1"
    onwheel={onStageWheel}
    onpointermove={wakeUi}
    onkeydown={(e) => { wakeUi(); if (e.key === 'F11') { e.preventDefault(); toggleStageFullscreen(); } else if (e.key === 'Escape' && studioOpen) { studioOpen = false; } }}
    ondblclick={() => (player.stageOpen = false)}
  >
    <div class="dws-top-drag" data-tauri-drag-region role="presentation"></div>
    <div bind:this={dropLightEl} class="dws-drop-lights"></div>
    {#if activePalette || stageBgSource === 'palette'}
      <div class="vv-palette-bg" aria-hidden="true"></div>
    {/if}
    {#if stageGrain && isStageTemplateId(effectiveStageMode)}
      <div class="vv-grain" aria-hidden="true"></div>
    {/if}
    {#if isStageTemplateId(effectiveStageMode)}
      <VoxelStageRenderer
        templateId={effectiveStageMode}
        lines={effectiveLines}
        durationSec={dur}
        liveFrame={voxelLiveFrame}
        coverUrl={track.cover_url ? track.cover_url.replace('400x400', '600x600') : ''}
        trackTitle={track.title}
        trackArtist={track.artists.map((a) => a.name).join(', ')}
        fontScale={(dw.lyricsSize ?? 100) / 100}
        stickersEnabled={stageStickers}
        motionBlur={stageMotionBlur}
      />
    {/if}

    <!-- Фон: видео трека или предзапечённая размытая обложка -->
    {#if stageBgSource === 'video' && track.background_video_url}
      <video
        class="dws-video"
        src={track.background_video_url}
        autoplay
        loop
        muted
        playsinline
        onplaying={() => (vidOk = true)}
        onerror={() => (vidOk = false)}
        style="--dws-bg-op: {bgIntensity}; --dws-vblur: {sceneBlur}px;"
      ></video>
    {/if}

    {#if track.cover_url && !vidOk}
      <canvas
        bind:this={backdropCanvas}
        class="dws-backdrop"
        style="opacity: {bgIntensity};"
      ></canvas>
    {/if}

    <div class="dws-lay-overlay"></div>

    {#if !isStageTemplateId(effectiveStageMode)}
      {#if effectiveLayout === 'cinematic'}
        <div class="dws-cinematic-stage">
          <div class="dws-cin-cover" style="transform: scale({1 + (player.isPlaying ? player.telemetry.bass * 0.06 : 0)})">
            {#if track.cover_url}
              <img src={track.cover_url.replace('400x400', '1000x1000')} alt={track.title} />
            {/if}
          </div>
        </div>
      {:else if effectiveLayout === 'rings'}
        <div class="dws-rings-stage" style="--b: {player.isPlaying ? player.telemetry.bass : 0.1}">
          <span class="dws-ring r1"></span>
          <span class="dws-ring r2"></span>
          <span class="dws-ring r3"></span>
          <div class="dws-rings-art" class:spinning={player.isPlaying}>
            {#if track.cover_url}
              <img src={track.cover_url.replace('400x400', '1000x1000')} alt={track.title} />
            {/if}
          </div>
        </div>
      {/if}
    {/if}

    {#if !isStageTemplateId(effectiveStageMode) && (effectiveLayout === 'vinyl' || effectiveLayout === 'visualizer')}
      <canvas bind:this={speakerCanvas} class="dws-canvas"></canvas>
      {#if showControls}
        <div class="dws-ctl" onclick={(e) => e.stopPropagation()} ondblclick={(e) => e.stopPropagation()} role="presentation">
          <div class="dws-panel">
            <div class="dws-row">
              <button class="dws-b" onclick={() => player.prev()} title="Предыдущий (←)">
                <SkipBack size={18} fill="currentColor" />
              </button>
              <button class="dws-b dws-play" onclick={() => player.togglePlay()} title="Пауза / играть (Пробел)">
                {#if player.isPlaying}
                  <Pause size={22} fill="currentColor" />
                {:else}
                  <Play size={22} fill="currentColor" style="margin-left:2px" />
                {/if}
              </button>
              <button class="dws-b" onclick={() => player.next()} title="Следующий (→)">
                <SkipForward size={18} fill="currentColor" />
              </button>
            </div>
            <button
              class="dws-b dws-like"
              class:on={player.isLiked(track)}
              onclick={() => player.toggleLike(track)}
              title="Нравится"
            >
              <Heart size={16} fill={player.isLiked(track) ? 'currentColor' : 'none'} />
            </button>
          </div>
        </div>
      {/if}
    {/if}

    <div bind:this={fxEl} class="dws-fx"></div>

    <div
      bind:this={lyrEl}
      class="dws-lyrics"
      style="--dws-sz: {(dw.lyricsSize ?? 100) / 100};"
    >
      <div bind:this={ghostEl} class="dws-ghost"></div>
      <div bind:this={kPrevEl} class="dws-k-ctx dws-k-prev"></div>
      <div bind:this={kNextEl} class="dws-k-ctx dws-k-next"></div>
    </div>

    <!-- Нижний HUD: название трека, скрытые кнопки при наведении между названием и прогресс-баром, полоса прогресса -->
    <div class="dws-bottom-hud" class:controls-open={bottomControlsHover || volDragging}>
      <div id="dw-title">
        <b id="dw-t1">{track.title}</b>
        <span id="dw-t2">{track.artists.map((a) => a.name).join(', ')}</span>
      </div>

      <div
        class="dws-between-hover"
        role="presentation"
        onpointerenter={() => (bottomControlsHover = true)}
        onpointerleave={() => (bottomControlsHover = false)}
        onclick={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
      >
        <div class="dws-hover-controls" class:visible={bottomControlsHover || volDragging}>
          <button
            class="dws-hb sm"
            class:on={player.shuffle}
            onclick={() => (player.shuffle = !player.shuffle)}
            title="Перемешать"
          >
            <Shuffle size={14} />
          </button>
          <button class="dws-hb" onclick={() => player.prev()} title="Предыдущий (←)">
            <SkipBack size={16} fill="currentColor" />
          </button>
          <button class="dws-hb dws-hb-play" onclick={() => player.togglePlay()} title="Пауза / играть (Пробел)">
            {#if player.isPlaying}
              <Pause size={18} fill="currentColor" />
            {:else}
              <Play size={18} fill="currentColor" style="margin-left:2px" />
            {/if}
          </button>
          <button class="dws-hb" onclick={() => player.next()} title="Следующий (→)">
            <SkipForward size={16} fill="currentColor" />
          </button>
          <button
            class="dws-hb sm"
            class:on={player.repeat !== 'none'}
            onclick={toggleRepeat}
            title="Повтор: {player.repeat}"
          >
            <Repeat size={14} />
          </button>
          <button
            class="dws-hb sm dws-hb-like"
            class:liked={player.isLiked(track)}
            onclick={() => player.toggleLike(track)}
            title="Нравится"
          >
            <Heart size={15} fill={player.isLiked(track) ? 'currentColor' : 'none'} />
          </button>
          <span class="dws-hb-sep" aria-hidden="true"></span>
          <div
            class="dws-vol"
            class:open={volOpen}
            role="group"
            aria-label="Громкость"
            onpointerenter={() => (volHover = true)}
            onpointerleave={() => (volHover = false)}
            onwheel={onVolWheel}
          >
            <button
              class="dws-hb sm"
              onclick={toggleMute}
              title={volPct === 0 ? 'Включить звук' : `Громкость ${volPct}% (клик — выкл)`}
            >
              {#if volPct === 0}
                <VolumeX size={15} />
              {:else if volPct < 50}
                <Volume1 size={15} />
              {:else}
                <Volume2 size={15} />
              {/if}
            </button>
            <div class="dws-vol-slider-wrap">
              <input
                type="range"
                min="0"
                max="1"
                step="0.01"
                value={volValue}
                oninput={onVolInput}
                onpointerdown={() => (volDragging = true)}
                class="dws-vol-slider"
                style={`--vol-pct: ${volPct}%`}
                aria-label="Громкость"
              />
              <span class="dws-vol-pct">{volPct}%</span>
            </div>
          </div>
        </div>
      </div>

      {#if showProgress}
        <div
          id="dws-prog"
          role="presentation"
          onclick={(e) => e.stopPropagation()}
          ondblclick={(e) => e.stopPropagation()}
        >
          <span bind:this={progCurEl}>{formatTime(displayRatio * dur)}</span>
          <div
            class="dws-prog-hit"
            role="slider"
            tabindex="0"
            aria-label="Перемотка"
            aria-valuenow={displayRatio}
            onpointerdown={onSeekDown}
            onpointermove={onSeekMove}
            onpointerup={onSeekUp}
          >
            <div class="dws-prog-trk">
              <div bind:this={progBarEl} class="dws-prog-bar" style="transform: scaleX({displayRatio});"></div>
            </div>
          </div>
          <span bind:this={progDurEl}>{formatTime(dur)}</span>
        </div>
      {/if}
    </div>

    {#if dw.debugHud && hudText}
      <pre class="dws-hud">{hudText}</pre>
    {/if}
    {#if stageVolPct !== null}
      <div class="dws-vol-hud">Громкость: {stageVolPct}%</div>
    {/if}

    <!-- Мини-кнопка студии + быстрый переключатель стилей: исчезают через 3 сек бездействия курсора -->
    <div
      class="dws-studio-hud"
      class:visible={uiVisible}
      onpointerenter={() => { hudHovered = true; wakeUi(); }}
      onpointerleave={() => (hudHovered = false)}
      onclick={(e) => e.stopPropagation()}
      ondblclick={(e) => e.stopPropagation()}
      role="presentation"
    >
      <button
        class="dws-studio-fab"
        class:active={studioOpen}
        onclick={(e) => { e.stopPropagation(); studioOpen = !studioOpen; wakeUi(); }}
        title="Студия сцены ({activeTemplateLabel})"
      >
        <SlidersHorizontal size={15} />
      </button>
      <div class="dws-style-stepper">
        <button type="button" onclick={(e) => stepStageStyle(-1, e)} title="Предыдущий стиль">‹</button>
        <button
          type="button"
          class="dws-step-label"
          onclick={(e) => { e.stopPropagation(); studioOpen = !studioOpen; studioTab = 'templates'; wakeUi(); }}
          title="Открыть список всех стилей"
        >
          {activeTemplateLabel}
        </button>
        <button type="button" onclick={(e) => stepStageStyle(1, e)} title="Следующий стиль">›</button>
      </div>
    </div>

    {#if studioOpen}
      <aside
        class="dws-studio-drawer"
        aria-label="Студия Volna Stage"
        onpointerenter={() => (hudHovered = true)}
        onpointerleave={() => (hudHovered = false)}
        onclick={(e) => e.stopPropagation()}
        ondblclick={(e) => e.stopPropagation()}
        onwheel={(e) => e.stopPropagation()}
      >
        <div class="dws-sd-head">
          <div>
            <b>Студия сцены</b>
            <span>{activeTemplateLabel} · {stageAutoMode === 'off' ? 'Фиксированный' : stageAutoMode === 'smart' ? 'Умная автосмена' : `Пины (${stagePinnedTemplates.length})`}</span>
          </div>
          <button class="dws-sd-close" onclick={() => (studioOpen = false)} title="Закрыть">
            <X size={15} />
          </button>
        </div>

        <div class="dws-sd-pills">
          <button class:active={studioTab === 'templates'} onclick={() => (studioTab = 'templates')}>Стили (37)</button>
          <button class:active={studioTab === 'look'} onclick={() => (studioTab = 'look')}>Тема и эффекты</button>
        </div>

        {#if studioTab === 'templates'}
          <div class="dws-sd-row">
            <div class="dws-sd-pills" style="flex:1">
              <button class:active={stageAutoMode === 'off'} onclick={() => setStageOpt('stageAutoMode', 'off')}>1 стиль</button>
              <button class:active={stageAutoMode === 'smart'} onclick={() => setStageOpt('stageAutoMode', 'smart')}>Авто</button>
              <button class:active={stageAutoMode === 'pinned'} onclick={() => setStageOpt('stageAutoMode', 'pinned')}>Пины ({stagePinnedTemplates.length})</button>
            </div>
          </div>
          {#if stageAutoMode !== 'off'}
            <div class="dws-sd-row">
              <div class="dws-sd-pills" style="flex:1">
                <button class:active={stageRotateEvery === 'smart'} onclick={() => setStageOpt('stageRotateEvery', 'smart')}>Мега-Авто</button>
                <button class:active={stageRotateEvery === '4lines'} onclick={() => setStageOpt('stageRotateEvery', '4lines')}>4 стр.</button>
                <button class:active={stageRotateEvery === '8lines'} onclick={() => setStageOpt('stageRotateEvery', '8lines')}>8 стр.</button>
                <button class:active={stageRotateEvery === 'track'} onclick={() => setStageOpt('stageRotateEvery', 'track')}>Трек</button>
              </div>
            </div>
          {/if}

          <input
            class="dws-sd-search"
            type="text"
            placeholder="Поиск стиля (portal, clippings, fisheye...)"
            bind:value={studioQuery}
          />

          <div class="dws-sd-cats">
            {#each STAGE_CATEGORY_LABELS as cat}
              <button
                class:active={studioCat === cat.id}
                onclick={() => (studioCat = cat.id)}
              >
                {cat.label}
              </button>
            {/each}
          </div>

          <div class="dws-sd-grid">
            {#if studioCat === 'classic'}
              {#each LEGACY_STAGE_MODES as m}
                <button
                  class="dws-sd-card"
                  class:active={stageAutoMode === 'off' && effectiveStageMode === m.value}
                  onclick={() => setStageOpt('lyricsLayout', m.value)}
                >
                  <span class="dws-sd-dot" style="background: rgb(var(--dw-b));"></span>
                  <span class="dws-sd-name">{m.label}</span>
                </button>
              {/each}
            {:else}
              {#each filteredStudioTemplates as tpl (tpl.id)}
                {@const pinned = stagePinnedTemplates.includes(tpl.id)}
                <div
                  class="dws-sd-card"
                  class:active={effectiveStageMode === tpl.id}
                  role="button"
                  tabindex="0"
                  onclick={() => setStageOpt('lyricsLayout', tpl.id)}
                  onkeydown={(e) => e.key === 'Enter' && setStageOpt('lyricsLayout', tpl.id)}
                >
                  <span class="dws-sd-dot" style="background: {tpl.accentHint};"></span>
                  <div class="dws-sd-meta">
                    <b>{tpl.ruName}</b>
                    <small>{tpl.name}</small>
                  </div>
                  <button
                    class="dws-sd-pin"
                    class:pinned
                    title={pinned ? 'Убрать из автосмены' : 'Закрепить в автосмене'}
                    onclick={(e) => togglePinTemplate(tpl.id, e)}
                  >
                    <Pin size={12} />
                  </button>
                </div>
              {/each}
            {/if}
          </div>
        {:else}
          <div class="dws-sd-scroll">
            <div class="dws-sd-section">
              <div class="dws-sd-label">Набор стилей и частота</div>
              <div class="dws-sd-row">
                <div class="dws-sd-pills" style="flex:1">
                  <button class:active={stageStylePool === 'classic'} onclick={() => setStageOpt('stageStylePool', 'classic')}>Классика</button>
                  <button class:active={stageStylePool === 'studio'} onclick={() => setStageOpt('stageStylePool', 'studio')}>Новые 29</button>
                  <button class:active={stageStylePool === 'all'} onclick={() => setStageOpt('stageStylePool', 'all')}>Все</button>
                </div>
                <select
                  class="dws-sd-select"
                  value={stageRotateEvery}
                  onchange={(e) => setStageOpt('stageRotateEvery', (e.currentTarget as HTMLSelectElement).value)}
                  title="Частота автосмены"
                >
                  <option value="smart">Авто (Режиссёр)</option>
                  <option value="4lines">4 стр.</option>
                  <option value="8lines">8 стр.</option>
                  <option value="track">Трек</option>
                </select>
              </div>
            </div>

            <div class="dws-sd-section">
              <div class="dws-sd-label">Фон</div>
              <div class="dws-sd-pills">
                <button class:active={stageBgSource === 'video'} onclick={() => setStageOpt('stageBgSource', 'video')}>Видео</button>
                <button class:active={stageBgSource === 'cover'} onclick={() => setStageOpt('stageBgSource', 'cover')}>Обложка</button>
                <button class:active={stageBgSource === 'palette'} onclick={() => setStageOpt('stageBgSource', 'palette')}>Палитра</button>
              </div>
            </div>

            <div class="dws-sd-section">
              <div class="dws-sd-label">Палитра (21)</div>
              <div class="dws-sd-swatches">
                <button
                  class="dws-sd-swatch"
                  class:active={stageTheme === 'adaptive'}
                  title="Адаптивная (пастель под обложку)"
                  onclick={() => setStageOpt('stageTheme', 'adaptive')}
                  style="background: conic-gradient(rgb(var(--dw-a)), rgb(var(--dw-b)), rgb(var(--dw-c)), rgb(var(--dw-a)));"
                ></button>
                {#each STAGE_PALETTES as pal (pal.id)}
                  <button
                    class="dws-sd-swatch"
                    class:active={stageTheme === pal.id}
                    title={pal.name}
                    onclick={() => setStageOpt('stageTheme', pal.id)}
                    style="background: linear-gradient(135deg, {pal.text} 0%, {pal.hi} 52%, {pal.sec} 100%);"
                  ></button>
                {/each}
              </div>
            </div>

            <div class="dws-sd-section">
              <div class="dws-sd-label">Шрифт</div>
              <div class="dws-sd-pills">
                {#each STAGE_FONTS as f (f.id)}
                  <button
                    class:active={stageFont === f.id}
                    onclick={() => setStageOpt('stageFont', f.id)}
                  >
                    {f.label}
                  </button>
                {/each}
              </div>
            </div>

            <div class="dws-sd-section dws-sd-sliders">
              <label class="dws-sd-slider">
                <span>Размер: {dw.lyricsSize ?? 100}%</span>
                <input
                  type="range"
                  min="60"
                  max="160"
                  step="5"
                  value={dw.lyricsSize ?? 100}
                  oninput={(e) => setStageOpt('lyricsSize', Number((e.currentTarget as HTMLInputElement).value))}
                />
              </label>
              <label class="dws-sd-slider">
                <span>Смещение: {dw.lyricsOffset ?? 0} мс</span>
                <input
                  type="range"
                  min="-500"
                  max="500"
                  step="10"
                  value={dw.lyricsOffset ?? 0}
                  oninput={(e) => setStageOpt('lyricsOffset', Number((e.currentTarget as HTMLInputElement).value))}
                />
              </label>
            </div>

            <div class="dws-sd-section dws-sd-toggles">
              <label class="dws-sd-check">
                <input type="checkbox" checked={stageMotionBlur} onchange={(e) => setStageOpt('stageMotionBlur', (e.currentTarget as HTMLInputElement).checked)} />
                Motion Blur
              </label>
              <label class="dws-sd-check">
                <input type="checkbox" checked={stageStickers} onchange={(e) => setStageOpt('stageStickers', (e.currentTarget as HTMLInputElement).checked)} />
                Стикеры
              </label>
              <label class="dws-sd-check">
                <input type="checkbox" checked={stageGrain} onchange={(e) => setStageOpt('stageGrain', (e.currentTarget as HTMLInputElement).checked)} />
                Зерно
              </label>
              <label class="dws-sd-check">
                <input type="checkbox" checked={liveCamera} onchange={(e) => setStageOpt('liveCamera', (e.currentTarget as HTMLInputElement).checked)} />
                Камера
              </label>
            </div>
          </div>
        {/if}
      </aside>
    {/if}

    <button
      class="dws-fs-btn"
      class:ui-hide={!uiVisible}
      onpointerenter={() => { hudHovered = true; wakeUi(); }}
      onpointerleave={() => (hudHovered = false)}
      onclick={toggleStageFullscreen}
      title={stageFullscreen ? 'Оконный режим (F11)' : 'Полный экран (F11)'}
    >
      {#if stageFullscreen}
        <Minimize2 size={16} />
      {:else}
        <Maximize2 size={16} />
      {/if}
    </button>
    <button
      class="dws-close"
      class:ui-hide={!uiVisible}
      onpointerenter={() => { hudHovered = true; wakeUi(); }}
      onpointerleave={() => (hudHovered = false)}
      onclick={() => (player.stageOpen = false)}
      title="Закрыть сцену (Esc / Ctrl+Shift+B)"
    >
      <X size={18} />
    </button>
  </div>
{/if}

<style>
  .dws-vol-hud {
    position: fixed;
    top: 26px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 460;
    padding: 7px 14px;
    border-radius: 999px;
    background: rgba(14, 16, 24, 0.86);
    -webkit-backdrop-filter: blur(18px);
    backdrop-filter: blur(18px);
    border: 1px solid rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 12px;
    font-weight: 700;
    pointer-events: none;
  }

  :global(html.volna-stage-fs),
  :global(html.volna-stage-fs body),
  :global(html.volna-stage-fs #app) {
    border-radius: 0 !important;
    margin: 0 !important;
    padding: 0 !important;
    background: #000 !important;
    overflow: hidden !important;
  }

  .dws-root {
    position: fixed;
    inset: 0;
    z-index: 420;
    background: #000;
    overflow: hidden;
    user-select: none;
  }

  .dws-root.dws-fs {
    inset: -2px;
    width: calc(100vw + 4px);
    height: calc(100vh + 4px);
    border-radius: 0 !important;
  }

  .dws-fs-btn {
    position: fixed;
    top: 40px;
    right: 68px;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(12, 12, 18, 0.55);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    z-index: 25;
    opacity: 0.12;
    transition: opacity 0.2s ease, transform 0.2s ease;
  }
  .dws-root:hover .dws-fs-btn {
    opacity: 0.45;
  }
  .dws-fs-btn:hover {
    opacity: 1 !important;
    transform: scale(1.06);
  }

  .dws-top-drag {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 44px;
    z-index: 20;
  }

  .dws-close {
    position: fixed;
    top: 40px;
    right: 24px;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(12, 12, 18, 0.55);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    z-index: 25;
    opacity: 0.12;
    transition: opacity 0.2s ease, transform 0.2s ease;
  }
  .dws-root:hover .dws-close {
    opacity: 0.45;
  }
  .dws-close:hover {
    opacity: 1 !important;
    background: rgba(255, 255, 255, 0.2);
  }

  .dws-backdrop,
  .dws-video {
    position: fixed;
    inset: -10%;
    width: 120%;
    height: 120%;
    object-fit: cover;
    pointer-events: none;
    z-index: 1;
    transform: translate3d(var(--cam-sx, 0px), var(--cam-sy, 0px), 0) scale(var(--cam-zoom, 1)) rotate(var(--cam-sr, 0deg));
    will-change: transform, opacity;
  }

  .dws-drop-lights {
    position: fixed;
    inset: 0;
    z-index: 2;
    pointer-events: none;
    opacity: 0;
    background:
      radial-gradient(50% 50% at 20% 25%, rgba(var(--dw-a), 0.42), transparent 65%),
      radial-gradient(50% 50% at 80% 75%, rgba(var(--dw-b), 0.38), transparent 65%);
    mix-blend-mode: screen;
    transition: opacity 0.1s linear;
  }

  .dws-video {
    inset: 0;
    width: 100vw;
    height: 100vh;
    opacity: 0;
    filter: blur(var(--dws-vblur, 0px)) brightness(0.75);
    transition: opacity 0.3s ease;
  }
  .dws-root.dws-vid-ok .dws-video {
    opacity: var(--dws-bg-op, 0.85);
  }

  .dws-lay-overlay {
    position: fixed;
    inset: 0;
    pointer-events: none;
    z-index: 2;
  }

  .dws-lay-crt:not(.dws-studio-active) .dws-lay-overlay {
    background: repeating-linear-gradient(0deg, rgba(0, 0, 0, 0.22) 0 2px, transparent 2px 4px);
    box-shadow: inset 0 0 140px rgba(0, 0, 0, 0.78);
  }

  .dws-lyrics.is-drop :global(.dws-line) {
    scale: calc(1 + var(--p, 0) * 0.04);
  }

  .dws-canvas {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    z-index: 3;
    pointer-events: none;
  }

  /* Кнопки на обложке сабвуфера */
  .dws-mode-switcher {
    position: fixed;
    top: 14px;
    left: 20px;
    z-index: 40;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    border-radius: 999px;
    background: rgba(10, 12, 20, 0.62);
    -webkit-backdrop-filter: blur(16px);
    backdrop-filter: blur(16px);
    border: 1px solid rgba(255, 255, 255, 0.14);
  }
  .dws-mode-switcher button {
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.72);
    font-size: 11px;
    font-weight: 700;
    padding: 5px 10px;
    border-radius: 999px;
    cursor: pointer;
    transition: background-color 0.14s ease, color 0.14s ease;
  }
  .dws-mode-switcher button.active {
    background: rgba(130, 154, 255, 0.34);
    color: #fff;
  }
  .dws-cinematic-stage,
  .dws-rings-stage {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
    z-index: 4;
  }
  .dws-cin-cover {
    width: min(46vh, 46vw);
    aspect-ratio: 1;
    border-radius: 26px;
    overflow: hidden;
    box-shadow: 0 32px 90px rgba(0, 0, 0, 0.78), 0 0 0 1px rgba(255, 255, 255, 0.14);
    transition: transform 0.08s linear;
  }
  .dws-cin-cover img,
  .dws-rings-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .dws-rings-stage .dws-ring {
    position: absolute;
    border-radius: 50%;
    border: 1.5px solid rgba(130, 154, 255, 0.38);
    transition: transform 0.08s linear;
  }
  .dws-rings-stage .r1 { width: calc(36vh + var(--b) * 8vh); height: calc(36vh + var(--b) * 8vh); }
  .dws-rings-stage .r2 { width: calc(48vh + var(--b) * 14vh); height: calc(48vh + var(--b) * 14vh); opacity: 0.6; }
  .dws-rings-stage .r3 { width: calc(62vh + var(--b) * 20vh); height: calc(62vh + var(--b) * 20vh); opacity: 0.35; }
  .dws-rings-art {
    width: min(30vh, 30vw);
    aspect-ratio: 1;
    border-radius: 50%;
    overflow: hidden;
    box-shadow: 0 0 60px rgba(108, 134, 255, 0.45), 0 0 0 2px rgba(255, 255, 255, 0.2);
    animation: dwsSpinSlow 18s linear infinite;
    animation-play-state: paused;
  }
  .dws-rings-art.spinning {
    animation-play-state: running;
  }
  @keyframes dwsSpinSlow { to { transform: rotate(360deg); } }

  .dws-ctl {
    position: fixed;
    left: 50%;
    top: 50%;
    width: min(24.8vh, 24.8vw);
    height: min(24.8vh, 24.8vw);
    transform: translate(-50%, -50%);
    border-radius: 50%;
    z-index: 12;
    display: grid;
    place-items: center;
  }
  .dws-panel {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    opacity: 0;
    transition: opacity 0.25s ease;
    background: radial-gradient(circle, rgba(0, 0, 0, 0.65) 0%, rgba(0, 0, 0, 0.45) 62%, rgba(0, 0, 0, 0) 72%);
  }
  .dws-ctl:hover .dws-panel {
    opacity: 1;
  }
  .dws-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .dws-b {
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: 50%;
    cursor: pointer;
    color: #fff;
    background: rgba(255, 255, 255, 0.14);
    width: 34px;
    height: 34px;
    transition: transform 0.15s ease, background-color 0.15s ease;
  }
  .dws-b:hover {
    transform: scale(1.12);
    background: rgba(255, 255, 255, 0.26);
  }
  .dws-play {
    width: 48px;
    height: 48px;
    background: rgb(var(--dw-a, 138, 99, 179));
    box-shadow: 0 0 24px rgba(var(--dw-a, 138, 99, 179), 0.8);
  }
  .dws-play:hover {
    background: rgb(var(--dw-a, 138, 99, 179));
  }
  .dws-like {
    width: 28px;
    height: 28px;
    background: transparent;
  }
  .dws-like.on {
    color: #ff4f7a;
  }

  .dws-fx {
    position: fixed;
    inset: 0;
    z-index: 5;
    pointer-events: none;
    overflow: hidden;
  }

  .dws-lyrics {
    position: fixed;
    inset: 0;
    z-index: 6;
    pointer-events: none;
    overflow: hidden;
    contain: layout style;
    perspective: 1000px;
    perspective-origin: 50% 50%;
    transform-style: preserve-3d;
    will-change: transform;
  }

  .dws-lay-tiktok .dws-lyrics {
    transform: translate3d(0, 0, 0) scale(calc(1 + var(--p, 0) * 0.085)) rotate(var(--cam-r, 0deg));
    transition: transform 0.09s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .dws-lay-wall3d .dws-lyrics {
    transform: perspective(1050px) rotateX(var(--cam-rx, 0deg)) rotateY(var(--cam-ry, 0deg)) scale(calc(1 + var(--p, 0) * 0.035));
    transition: transform 0.12s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .dws-lay-crt .dws-lyrics {
    transform: translate3d(0, 0, 0) scale(calc(1 + var(--p, 0) * 0.05)) rotate(var(--cam-r, 0deg));
    transition: transform 0.09s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .dws-ghost {
    position: absolute;
    left: 50%;
    top: 50%;
    translate: -50% -50%;
    white-space: nowrap;
    opacity: 0;
    font: 900 22vw/1 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    letter-spacing: -0.04em;
    color: rgba(var(--dw-b, 80, 160, 255), 0.07);
    scale: calc(1 + var(--p, 0) * 0.06);
  }
  .dws-ghost:global(.go) {
    animation: dwsGhost 1.1s ease-out forwards;
  }
  .dws-ghost:global(.gone) {
    animation: none;
    opacity: 0;
    transition: opacity 0.5s ease;
  }
  @keyframes dwsGhost {
    0% { opacity: 0; transform: scale(0.82); }
    18% { opacity: 1; }
    100% { opacity: 0.55; transform: scale(1.05); }
  }

  .dws-k-ctx {
    position: absolute;
    left: 50%;
    translate: -50% 0;
    max-width: 78vw;
    text-align: center;
    pointer-events: none;
    font: 700 calc(var(--dws-sz, 1) * clamp(18px, 2.3vw, 36px)) / 1.2 'SF Pro Display', 'Segoe UI Variable Display', system-ui, sans-serif;
    color: rgba(255, 255, 255, 0.3);
    filter: blur(1px);
    opacity: 0;
    transition: opacity 0.35s ease;
  }
  .dws-k-prev { top: 28vh; }
  .dws-k-next { top: 68vh; }

  .dws-bottom-hud {
    position: fixed;
    left: 50%;
    bottom: 2.2vh;
    transform: translateX(-50%);
    width: min(620px, 82vw);
    z-index: 15;
    display: flex;
    flex-direction: column;
    align-items: center;
    pointer-events: none;
  }

  #dw-title {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    pointer-events: none;
    color: #fff;
    font: 500 15px/1.2 'SF Pro Display', 'Segoe UI', system-ui, sans-serif;
    text-shadow: 0 2px 18px rgba(0, 0, 0, 0.85), 0 0 18px rgba(var(--dw-a), 0.7);
    transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .dws-bottom-hud.controls-open #dw-title {
    transform: translateY(-4px);
  }
  #dw-t1 {
    font-size: 22px;
    font-weight: 800;
    letter-spacing: 0.01em;
    text-align: center;
  }
  #dw-t2 {
    font-size: 13.5px;
    opacity: 0.78;
    text-align: center;
  }

  .dws-between-hover {
    width: min(520px, 84vw);
    min-height: 22px;
    padding: 4px 0;
    display: flex;
    align-items: center;
    justify-content: center;
    pointer-events: auto;
  }

  .dws-hover-controls {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 5px 12px;
    border-radius: 999px;
    background: rgba(14, 14, 22, 0.62);
    border: 1px solid rgba(255, 255, 255, 0.14);
    -webkit-backdrop-filter: blur(16px) saturate(160%);
    backdrop-filter: blur(16px) saturate(160%);
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.45);
    opacity: 0;
    transform: translateY(6px) scale(0.94);
    pointer-events: none;
    transition: opacity 0.22s ease, transform 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .dws-hover-controls.visible {
    opacity: 1;
    transform: translateY(0) scale(1);
    pointer-events: auto;
  }

  .dws-hb {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.86);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
    transition: transform 0.15s ease, background-color 0.15s ease, color 0.15s ease;
  }
  .dws-hb.sm {
    width: 28px;
    height: 28px;
    color: rgba(255, 255, 255, 0.68);
  }
  .dws-hb:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
    transform: scale(1.08);
  }
  .dws-hb.on {
    color: rgb(var(--dw-b));
  }
  .dws-hb-like.liked {
    color: #ff4f7a;
  }
  .dws-hb-play {
    width: 38px;
    height: 38px;
    background: rgba(255, 255, 255, 0.18);
    color: #fff;
  }
  .dws-hb-play:hover {
    background: rgba(255, 255, 255, 0.28);
  }
  .dws-hb-sep {
    width: 1px;
    height: 16px;
    background: rgba(255, 255, 255, 0.16);
    margin: 0 2px;
    flex-shrink: 0;
  }
  .dws-vol {
    display: inline-flex;
    align-items: center;
  }
  .dws-vol-slider-wrap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    width: 0;
    opacity: 0;
    overflow: hidden;
    transition: width 0.24s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.2s ease, margin-left 0.24s ease;
  }
  .dws-vol.open .dws-vol-slider-wrap {
    width: 112px;
    opacity: 1;
    margin-left: 4px;
  }
  .dws-vol-slider {
    -webkit-appearance: none;
    appearance: none;
    width: 72px;
    height: 4px;
    border-radius: 999px;
    background: linear-gradient(
      to right,
      rgb(var(--dw-a, 138, 99, 179)) 0%,
      rgb(var(--dw-a, 138, 99, 179)) var(--vol-pct, 80%),
      rgba(255, 255, 255, 0.22) var(--vol-pct, 80%),
      rgba(255, 255, 255, 0.22) 100%
    );
    outline: none;
    cursor: pointer;
    flex-shrink: 0;
  }
  .dws-vol-slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.55);
    cursor: pointer;
    transition: transform 0.14s ease;
  }
  .dws-vol-slider:hover::-webkit-slider-thumb {
    transform: scale(1.18);
  }
  .dws-vol-pct {
    font: 700 11px/1 'SF Pro Display', 'Segoe UI', system-ui, sans-serif;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.82);
    min-width: 30px;
    text-align: right;
    user-select: none;
  }

  #dws-prog {
    width: min(600px, 76vw);
    display: flex;
    align-items: center;
    gap: 12px;
    pointer-events: auto;
    font: 700 12px/1 'SF Pro Display', 'Segoe UI', system-ui, monospace;
    color: rgba(255, 255, 255, 0.82);
  }
  .dws-prog-hit {
    flex: 1;
    padding: 10px 0;
    cursor: pointer;
    display: flex;
    align-items: center;
  }
  .dws-prog-trk {
    position: relative;
    width: 100%;
    height: 4px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.2);
    transition: height 0.15s ease;
    overflow: hidden;
  }
  .dws-prog-hit:hover .dws-prog-trk {
    height: 7px;
  }
  .dws-prog-bar {
    width: 100%;
    height: 100%;
    border-radius: 99px;
    transform-origin: left center;
    background: linear-gradient(90deg, rgb(var(--dw-a)), rgb(var(--dw-b)));
    box-shadow: 0 0 14px rgba(var(--dw-b), 0.85);
  }

  .dws-hud {
    position: fixed;
    right: 12px;
    top: 44px;
    margin: 0;
    padding: 8px 10px;
    z-index: 22;
    pointer-events: none;
    font: 11px/1.45 Consolas, monospace;
    color: #ffe7c2;
    background: rgba(0, 0, 0, 0.78);
    border-radius: 6px;
    white-space: pre;
  }

  /* ── Динамические элементы текста и эффектов ── */
  .dws-root :global(.dws-line) {
    position: absolute;
    max-width: 86vw;
    margin: 0;
    top: 8vh;
    max-height: 24vh;
    perspective: 800px;
    will-change: transform, opacity;
    font: 800 calc(var(--dws-sz, 1) * var(--len, 1) * clamp(26px, 4.2vw, 70px)) / 1.14 var(--dws-font, 'SF Pro Display', 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif);
    letter-spacing: -0.012em;
    text-wrap: balance;
    color: #fff;
    transform: var(--pos-t, none) rotate(var(--rot, 0deg)) scale(calc(1 + var(--p, 0) * 0.045));
  }
  .dws-root :global(.dws-line[data-pos$='0']) { left: 5vw; text-align: left; transform-origin: left center; }
  .dws-root :global(.dws-line[data-pos$='1']) { left: 50%; text-align: center; --pos-t: translateX(-50%); }
  .dws-root :global(.dws-line[data-pos$='2']) { right: 5vw; text-align: right; transform-origin: right center; }

  .dws-root:not(.dws-lay-sub) :global(.dws-line) {
    top: 50%;
    left: 50% !important;
    right: auto !important;
    text-align: center !important;
    --pos-t: translate(-50%, -50%);
    max-height: none;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(32px, 5vw, 84px));
  }

  .dws-lay-tiktok :global(.dws-line) {
    text-transform: uppercase;
    letter-spacing: -0.03em;
    font-weight: 900;
  }

  .dws-lay-wall3d :global(.dws-line) {
    left: var(--x, 50%) !important;
    top: var(--y, 50%) !important;
    right: auto !important;
    width: auto;
    max-width: min(76vw, 920px);
    max-height: none;
    text-align: center !important;
    text-transform: uppercase;
    font-weight: 900;
    transform-style: preserve-3d;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(28px, 4.4vw, 76px));
    text-shadow: 0 2px 0 rgba(0, 0, 0, 0.45), 0 5px 0 rgba(0, 0, 0, 0.3), 0 16px 34px rgba(0, 0, 0, 0.72), 0 0 24px rgba(var(--dw-a), 0.48);
    scale: calc(1 + var(--p, 0) * 0.05);
    animation: dws3dDrift 3.6s cubic-bezier(0.18, 0.92, 0.26, 1) forwards;
  }
  .dws-lay-wall3d :global(.dws-line .dws-w) { white-space: normal; }

  .dws-lay-crt:not(.dws-studio-active) :global(.dws-line) {
    text-transform: uppercase;
    letter-spacing: 0.01em;
    text-shadow: -0.025em 0 rgba(var(--dw-a), 0.7), 0.025em 0 rgba(var(--dw-b), 0.7), 0 0 26px rgba(var(--dw-a), 0.85);
  }

  /* Композиции */
  .dws-comp-stack :global(.dws-line),
  .dws-root :global(.dws-line.c-stack) {
    top: 46% !important;
    left: 50% !important;
    right: auto !important;
    max-height: none;
    width: auto;
    max-width: min(74vw, 920px);
    --pos-t: translate(-50%, -50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.12em;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(26px, 4.4vw, 76px));
    text-transform: uppercase;
    letter-spacing: -0.025em;
  }
  .dws-comp-stack :global(.dws-w),
  .dws-root :global(.dws-line.c-stack .dws-w) {
    display: block;
    margin: 0;
    translate: var(--sx, 0vw) 0;
    rotate: var(--sr, 0deg);
    white-space: normal;
  }
  .dws-comp-stack :global(.dws-w.now),
  .dws-root :global(.dws-line.c-stack .dws-w.now) {
    scale: calc(1.08 + var(--p, 0) * 0.1);
  }

  .dws-comp-punch :global(.dws-line),
  .dws-root :global(.dws-line.c-punch) {
    top: 50% !important;
    left: 50% !important;
    right: auto !important;
    width: auto;
    max-width: 86vw;
    max-height: none;
    --pos-t: translate(-50%, -50%);
    text-align: center !important;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(48px, 9.5vw, 150px));
    font-weight: 900;
    text-transform: uppercase;
    letter-spacing: -0.03em;
  }
  .dws-comp-punch :global(.dws-w),
  .dws-root :global(.dws-line.c-punch .dws-w) { display: none; }
  .dws-comp-punch :global(.dws-w.now),
  .dws-root :global(.dws-line.c-punch .dws-w.now) {
    display: inline-block;
    opacity: 1;
    scale: calc(1 + var(--p, 0) * 0.1);
    text-shadow: 0 0 42px rgba(var(--dw-a), 0.95), 0 0 18px rgba(var(--dw-b), 0.65);
  }

  .dws-comp-karaoke :global(.dws-line) {
    top: 50% !important;
    left: 50% !important;
    right: auto !important;
    --pos-t: translate(-50%, -50%);
    text-align: center !important;
    max-height: none;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(30px, 4.4vw, 74px));
  }

  .dws-comp-wall :global(.dws-line),
  .dws-root :global(.dws-line.c-wall) {
    left: var(--x, 50%) !important;
    top: var(--y, 50%) !important;
    right: auto !important;
    width: auto;
    max-width: min(74vw, 900px);
    max-height: none;
    text-align: center !important;
    text-transform: uppercase;
    font-weight: 900;
    transform-style: preserve-3d;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(28px, 4.4vw, 76px));
    text-shadow: 0 2px 0 rgba(0, 0, 0, 0.45), 0 5px 0 rgba(0, 0, 0, 0.3), 0 16px 34px rgba(0, 0, 0, 0.72), 0 0 24px rgba(var(--dw-a), 0.48);
    scale: calc(1 + var(--p, 0) * 0.05);
    animation: dws3dDrift 3.6s cubic-bezier(0.18, 0.92, 0.26, 1) forwards;
  }
  .dws-comp-wall :global(.dws-w),
  .dws-root :global(.dws-line.c-wall .dws-w) { white-space: normal; }
  .dws-comp-wall :global(.dws-w.now),
  .dws-root :global(.dws-line.c-wall .dws-w.now),
  .dws-comp-fly3d :global(.dws-w.now),
  .dws-root :global(.dws-line.c-fly3d .dws-w.now),
  .dws-lay-wall3d :global(.dws-w.now) {
    transform: translateZ(26px);
    scale: calc(1.08 + var(--p, 0) * 0.08);
  }

  .dws-comp-kinetic :global(.dws-line),
  .dws-root :global(.dws-line.c-kinetic) {
    left: var(--x, 50%) !important;
    top: var(--y, 50%) !important;
    right: auto !important;
    width: auto;
    max-width: min(74vw, 900px);
    max-height: none;
    text-transform: uppercase;
    font-weight: 900;
    transform-style: preserve-3d;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(28px, 4.4vw, 76px));
  }
  .dws-comp-kinetic :global(.dws-w),
  .dws-root :global(.dws-line.c-kinetic .dws-w) { white-space: normal; }
  .dws-comp-kinetic :global(.dws-line[data-kin='0']),
  .dws-root :global(.dws-line.c-kinetic[data-kin='0']),
  .dws-comp-kinetic :global(.dws-line[data-kin='1']),
  .dws-root :global(.dws-line.c-kinetic[data-kin='1']) {
    text-align: center !important;
    scale: calc(1 + var(--p, 0) * 0.05);
    text-shadow: 0 2px 0 rgba(0, 0, 0, 0.45), 0 5px 0 rgba(0, 0, 0, 0.3), 0 16px 34px rgba(0, 0, 0, 0.72), 0 0 24px rgba(var(--dw-a), 0.48);
    animation: dws3dDrift 3.6s cubic-bezier(0.18, 0.92, 0.26, 1) forwards;
  }
  .dws-comp-kinetic :global(.dws-line[data-kin='2']),
  .dws-root :global(.dws-line.c-kinetic[data-kin='2']) {
    left: 50% !important;
    top: 50% !important;
    text-align: center !important;
    transform: translate(-50%, -50%) rotate(-7deg) skewX(-6deg) scale(calc(1.04 + var(--p, 0) * 0.06));
  }
  .dws-comp-kinetic :global(.dws-line[data-kin='3']),
  .dws-root :global(.dws-line.c-kinetic[data-kin='3']) {
    left: 50% !important;
    top: 46% !important;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.08em;
    text-align: center !important;
    transform: translate(-50%, -50%) scale(calc(1 + var(--p, 0) * 0.05));
  }
  .dws-comp-kinetic :global(.dws-line[data-kin='3'] .dws-w),
  .dws-root :global(.dws-line.c-kinetic[data-kin='3'] .dws-w) {
    display: block;
    margin: 0;
    translate: var(--sx, 0vw) 0;
    rotate: var(--sr, 0deg);
  }

  .dws-comp-fly3d :global(.dws-line),
  .dws-root :global(.dws-line.c-fly3d) {
    left: var(--x, 50%) !important;
    top: var(--y, 50%) !important;
    right: auto !important;
    width: auto;
    max-width: min(74vw, 900px);
    max-height: none;
    text-align: center !important;
    text-transform: uppercase;
    font-weight: 900;
    transform-style: preserve-3d;
    font-size: calc(var(--dws-sz, 1) * var(--len, 1) * clamp(30px, 4.6vw, 80px));
    text-shadow: 0 2px 0 rgba(0, 0, 0, 0.45), 0 5px 0 rgba(0, 0, 0, 0.3), 0 16px 34px rgba(0, 0, 0, 0.72), 0 0 24px rgba(var(--dw-a), 0.48);
    scale: calc(1 + var(--p, 0) * 0.06);
    animation: dws3dDrift 3.4s cubic-bezier(0.18, 0.92, 0.26, 1) forwards;
  }
  .dws-comp-fly3d :global(.dws-w),
  .dws-root :global(.dws-line.c-fly3d .dws-w) { white-space: normal; }

  @keyframes dws3dDrift {
    0% { opacity: 0; transform: translate(-50%, -50%) perspective(1050px) translate3d(0, 0, var(--tz0, -260px)) rotateY(var(--ry0, 32deg)) rotateX(var(--rx0, 10deg)) rotateZ(var(--rz0, 0deg)); }
    20% { opacity: 1; transform: translate(-50%, -50%) perspective(1050px) translate3d(0, 0, var(--tzm, -15px)) rotateY(var(--rym, 18deg)) rotateX(var(--rxm, 5deg)) rotateZ(var(--rzm, 0deg)); }
    100% { opacity: 1; transform: translate(-50%, -50%) perspective(1050px) translate3d(0, 0, var(--tz1, 42px)) rotateY(var(--ry1, -12deg)) rotateX(var(--rx1, -4deg)) rotateZ(var(--rz1, 0deg)); }
  }

  /* Слова и стили (гармонизированы с палитрой и шрифтом Studio) */
  .dws-root :global(.dws-w) {
    position: relative;
    display: inline-block;
    opacity: 0;
    margin: 0 0.14em;
    white-space: pre;
    background: linear-gradient(100deg, var(--vv-text, #fff) 0%, var(--vv-text, #fff) 35%, var(--vv-hi, rgb(var(--dw-b, 80, 160, 255))) 75%, var(--vv-sec, rgb(var(--dw-a, 138, 99, 179))) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    transition: opacity 0.22s ease, scale 0.1s ease, filter 0.18s ease;
  }
  .dws-root :global(.dws-w .vox-sticker) {
    position: absolute;
    top: -0.62em;
    right: -0.26em;
    font-size: 0.44em;
    opacity: 0;
    transform: scale(0.4) rotate(-14deg);
    transition: opacity 0.18s ease, transform 0.22s cubic-bezier(0.2, 1.5, 0.35, 1);
    pointer-events: none;
    -webkit-text-fill-color: initial;
    filter: drop-shadow(0 4px 10px rgba(0, 0, 0, 0.55));
  }
  .dws-root :global(.dws-w.now .vox-sticker) {
    opacity: 1;
    transform: scale(1) rotate(8deg);
  }
  .dws-root :global(.dws-w.big) { font-size: 1.18em; }
  .dws-root :global(.dws-w.in) { opacity: 0.96; }
  .dws-root:not(.dws-studio-active) :global(.dws-w.past) {
    opacity: 0.72;
    text-shadow: 0 2px 10px rgba(0, 0, 0, 0.65);
  }
  .dws-root :global(.dws-w.now) {
    opacity: 1;
    scale: calc(1 + var(--p, 0) * 0.12);
    filter: drop-shadow(0 0 calc(8px + var(--p, 0) * 22px) var(--vv-hi, rgba(var(--dw-a, 138, 99, 179), 0.95)));
  }

  .dws-root :global(.s-apple .dws-w:not(.bk):not(.cens)) { background: none; -webkit-text-fill-color: var(--vv-text, rgba(255, 255, 255, 0.92)); color: var(--vv-text, rgba(255, 255, 255, 0.92)); }
  .dws-root :global(.s-apple .dws-w:not(.bk):not(.cens).past) { opacity: 0.68; }
  .dws-root :global(.s-apple .dws-w:not(.bk):not(.cens).now) { -webkit-text-fill-color: #fff; color: #fff; filter: drop-shadow(0 0 22px rgba(255, 255, 255, 0.55)); }

  .dws-root :global(.s-neon .dws-w:not(.bk):not(.cens)) { background: none; -webkit-text-fill-color: transparent; -webkit-text-stroke: 1.8px rgba(var(--dw-b), 0.85); }
  .dws-root :global(.s-neon .dws-w:not(.bk):not(.cens).now) {
    -webkit-text-fill-color: #fff;
    -webkit-text-stroke-color: #fff;
    filter: drop-shadow(0 0 18px rgb(var(--dw-a))) drop-shadow(0 0 36px rgb(var(--dw-b)));
  }

  .dws-root :global(.s-chrome .dws-w:not(.bk):not(.cens)) {
    background: linear-gradient(180deg, #ffffff 0%, #d8dde6 22%, #6d7582 47%, #252930 51%, #8e97a6 66%, #e6ebf2 88%, #9aa3b2 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    -webkit-text-stroke: 0.7px rgba(255, 255, 255, 0.42);
    filter: drop-shadow(0 1px 0 rgba(255, 255, 255, 0.45)) drop-shadow(0 2px 0 #484e5a) drop-shadow(0 4px 0 #1c2028) drop-shadow(0 10px 18px rgba(0, 0, 0, 0.85));
  }
  .dws-root :global(.s-chrome .dws-w:not(.bk):not(.cens).now) {
    filter: brightness(1.22) drop-shadow(0 1px 0 rgba(255, 255, 255, 0.7)) drop-shadow(0 2px 0 #5a6270) drop-shadow(0 4px 0 #1c2028) drop-shadow(0 0 22px rgba(255, 255, 255, 0.45));
  }

  .dws-root :global(.s-hl .dws-w:not(.bk):not(.cens)) {
    background: none;
    -webkit-text-fill-color: transparent;
    color: transparent;
    -webkit-text-stroke: 1.8px rgba(255, 255, 255, 0.52);
    filter: none;
  }
  .dws-root :global(.s-hl .dws-w:not(.bk):not(.cens).past) { opacity: 0.38; }
  .dws-root :global(.s-hl .dws-w:not(.bk):not(.cens).now) {
    background: none;
    -webkit-text-fill-color: transparent;
    color: transparent;
    -webkit-text-stroke: 2.4px #fff;
    filter: drop-shadow(0 0 14px rgba(255, 255, 255, 0.65)) drop-shadow(0 0 28px rgba(var(--dw-a), 0.5));
  }

  /* 13 анимаций появления слов (быстрые, без мыльного блюра) */
  .dws-root :global(.a-rise .dws-w.in) { animation: dwsRise 0.36s cubic-bezier(0.2, 0.9, 0.2, 1) both; }
  .dws-root :global(.a-pop .dws-w.in) { animation: dwsPop 0.32s cubic-bezier(0.3, 1.6, 0.5, 1) both; }
  .dws-root :global(.a-glitch .dws-w.in) { animation: dwsGlitch 0.32s steps(1, end) both; }
  .dws-root :global(.a-stretch .dws-w.in) { animation: dwsStretch 0.36s cubic-bezier(0.2, 0.9, 0.2, 1) both; }
  .dws-root :global(.a-drop .dws-w.in) { animation: dwsDrop 0.4s cubic-bezier(0.3, 1.4, 0.5, 1) both; }
  .dws-root :global(.a-flare .dws-w.in) { animation: dwsFlare 0.38s ease-out both; }
  .dws-root :global(.a-wave .dws-w.in) { animation: dwsWave 0.4s cubic-bezier(0.2, 0.9, 0.3, 1) both; }
  .dws-root :global(.a-flip .dws-w.in) { animation: dwsFlip 0.38s cubic-bezier(0.2, 0.9, 0.3, 1) both; }
  .dws-root :global(.a-cinema .dws-w.in) { animation: dwsCinema 0.42s cubic-bezier(0.2, 0.8, 0.2, 1) both; }
  .dws-root :global(.a-slam .dws-w.in) { animation: dwsSlam 0.32s cubic-bezier(0.2, 1.5, 0.4, 1) both; }
  .dws-root :global(.a-wallfly .dws-w.in) { animation: dwsWallFly 0.38s cubic-bezier(0.16, 1, 0.3, 1) both; }
  .dws-root :global(.a-whip .dws-w.in) { animation: dwsWhip 0.32s cubic-bezier(0.15, 1, 0.3, 1) both; }
  .dws-root :global(.a-zrush .dws-w.in) { animation: dwsZRush 0.36s cubic-bezier(0.16, 1, 0.3, 1) both; }

  @keyframes dwsRise { from { opacity: 0; transform: translateY(0.55em) scale(0.94); filter: blur(2.5px); } }
  @keyframes dwsPop { from { opacity: 0; transform: scale(0.22); } 60% { opacity: 1; transform: scale(1.14); } }
  @keyframes dwsGlitch {
    0% { opacity: 1; clip-path: inset(0 100% 0 0); transform: translateX(-0.25em) skewX(-20deg); }
    25% { clip-path: inset(0 35% 0 0); transform: translateX(0.18em) skewX(14deg); }
    50% { clip-path: inset(45% 0 15% 0); transform: translateX(-0.1em); }
    75% { clip-path: inset(0 0 55% 0); transform: translateX(0.06em) skewX(-6deg); }
    100% { opacity: 1; clip-path: inset(0); transform: none; }
  }
  @keyframes dwsStretch { from { opacity: 0; transform: scaleX(2.0) scaleY(0.45); filter: blur(2px); } }
  @keyframes dwsDrop { from { opacity: 0; transform: translateY(-1.1em) rotate(-10deg); } 70% { opacity: 1; transform: translateY(0.06em) rotate(2deg); } }
  @keyframes dwsFlare { from { opacity: 0; transform: scale(1.32); filter: brightness(2.4) blur(3px); } }
  @keyframes dwsWave { 0% { opacity: 0; transform: translateY(0.48em) rotate(5deg) scale(0.92); } 55% { opacity: 1; transform: translateY(-0.12em) rotate(-2deg) scale(1.03); } 100% { transform: none; } }
  @keyframes dwsFlip { from { opacity: 0; transform: rotateX(75deg) translateY(0.32em) scale(0.88); filter: blur(2px); } to { transform: none; } }
  @keyframes dwsCinema { from { opacity: 0; letter-spacing: 0.18em; filter: blur(3px); transform: scale(1.08); } }
  @keyframes dwsSlam { 0% { opacity: 0; transform: scale(1.75); filter: blur(2.5px); } 65% { opacity: 1; transform: scale(0.94); } 100% { transform: scale(1); } }
  @keyframes dwsWallFly { from { opacity: 0; transform: translate3d(-1.0em, 0.18em, -200px) rotateY(42deg) scale(0.78); } to { opacity: 1; transform: none; } }
  @keyframes dwsWhip { 0% { opacity: 0; transform: translateX(-28%) skewX(-18deg) scale(1.6); } 65% { opacity: 1; transform: translateX(3%) skewX(4deg) scale(0.97); } 100% { transform: none; } }
  @keyframes dwsZRush { from { opacity: 0; transform: translate3d(0, 0, -340px) rotateX(18deg) scale(0.42); } to { opacity: 1; transform: none; } }

  /* Уход строки (короткий чистый переход без долгого размытого пятна) */
  .dws-root :global(.dws-line.out) { pointer-events: none; }
  .dws-root :global(.dws-line.out-up) { animation: dwsOutUp 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-zoom) { animation: dwsOutZoom 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-side) { animation: dwsOutSide 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-sink) { animation: dwsOutSink 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-zfront) { animation: dwsOutZFront 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-wall-l) { animation: dwsOutWallL 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-wall-r) { animation: dwsOutWallR 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }
  .dws-root :global(.dws-line.out-wall-u) { animation: dwsOutWallU 0.22s cubic-bezier(0.32, 0, 0.67, 0) forwards; }

  @keyframes dwsOutUp { to { opacity: 0; translate: 0 -0.55em; filter: blur(3px); } }
  @keyframes dwsOutZoom { to { opacity: 0; scale: 1.24; filter: blur(3px); } }
  @keyframes dwsOutSide { to { opacity: 0; translate: -1.1em 0; filter: blur(2.5px); letter-spacing: 0.14em; } }
  @keyframes dwsOutSink { to { opacity: 0; translate: 0 0.55em; scale: 0.9; filter: blur(2.5px); } }
  @keyframes dwsOutWallL { to { opacity: 0; filter: blur(2.5px); transform: translate(-50%, -50%) perspective(1050px) translate3d(-10vw, 0, 140px) rotateY(28deg) scale(1.1); } }
  @keyframes dwsOutWallR { to { opacity: 0; filter: blur(2.5px); transform: translate(-50%, -50%) perspective(1050px) translate3d(10vw, 0, 140px) rotateY(-28deg) scale(1.1); } }
  @keyframes dwsOutWallU { to { opacity: 0; filter: blur(2.5px); transform: translate(-50%, -50%) perspective(1050px) translate3d(0, -10vh, 130px) rotateX(22deg) scale(1.1); } }
  @keyframes dwsOutZFront { to { opacity: 0; filter: blur(3px); transform: translate(-50%, -50%) perspective(1050px) translate3d(0, 0, 160px) scale(1.16); } }

  /* Напевы, глитч-повторы, вылеты */
  .dws-root :global(.dws-chant) {
    position: absolute;
    top: 50%;
    left: 0;
    white-space: nowrap;
    translate: 0 -50%;
    font: 900 24vh/1 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    letter-spacing: -0.02em;
    opacity: 0.5;
    background: linear-gradient(90deg, rgba(var(--dw-a), 0), rgb(var(--dw-a)) 15%, #fff 50%, rgb(var(--dw-b)) 85%, rgba(var(--dw-b), 0));
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    filter: drop-shadow(0 0 30px rgba(var(--dw-a), 0.7));
    animation: dwsChant 2s linear forwards;
  }
  @keyframes dwsChant { from { transform: translateX(100vw) skewX(-8deg); } 12%, 85% { opacity: 0.55; } to { transform: translateX(-100%) skewX(-8deg); opacity: 0; } }

  .dws-root :global(.dws-gl) {
    position: absolute;
    left: 50%;
    top: 50%;
    translate: calc(-50% + var(--x, 0px)) calc(-50% + var(--y, 0px));
    rotate: var(--r, 0deg);
    font: 900 64vh/1 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    color: #fff;
    white-space: nowrap;
    text-shadow: -0.03em 0 rgba(var(--dw-a), 0.8), 0.03em 0 rgba(var(--dw-b), 0.8), 0 0 54px rgba(var(--dw-a), 0.9);
    animation: dwsGlPop 0.5s steps(1, end) forwards, dwsGlFade 0.5s ease-out forwards;
  }
  @keyframes dwsGlPop {
    0% { clip-path: inset(0 0 60% 0); transform: translateX(-0.06em) scale(1.12); }
    15% { clip-path: inset(30% 0 20% 0); transform: translateX(0.08em) skewX(10deg) scale(1.06); }
    30% { clip-path: inset(0); transform: none; }
    70% { clip-path: inset(55% 0 0 0); transform: translateX(-0.03em); }
    80% { clip-path: inset(0); transform: none; }
  }
  @keyframes dwsGlFade { 0% { opacity: 0; } 8% { opacity: 0.95; } 60% { opacity: 0.85; } 100% { opacity: 0; } }

  .dws-root :global(.dws-fly) {
    position: absolute;
    left: 50%;
    top: 50%;
    translate: calc(-50% + var(--x, 0px)) calc(-50% + var(--y, 0px));
    rotate: var(--rot, 0deg);
    font: 900 15vh/1 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    letter-spacing: -0.02em;
    white-space: nowrap;
    background: linear-gradient(100deg, #fff 10%, rgb(var(--dw-b)) 60%, rgb(var(--dw-a)) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    filter: drop-shadow(0 0 26px rgba(var(--dw-a), 0.75));
    animation: dwsFly 1.6s cubic-bezier(0.2, 0.9, 0.25, 1) forwards;
  }
  @keyframes dwsFly {
    0% { opacity: 0; transform: translate(var(--sx), var(--sy)) rotate(var(--sr)) scale(1.5); filter: blur(16px); }
    22% { opacity: 1; transform: translate(0, 0) rotate(0deg) scale(0.92); filter: blur(0); }
    30% { transform: scale(1.06); }
    38% { transform: scale(1); }
    78% { opacity: 1; transform: scale(1.02); }
    100% { opacity: 0; transform: scale(0.85) translateY(-0.3em); filter: blur(10px); }
  }

  /* Отсчёт, вступление, цензура, бэк-вокал */
  .dws-root :global(.dws-cd) {
    position: absolute;
    left: 50%;
    top: 8vh;
    width: 14vh;
    height: 14vh;
    translate: -50% 0;
    display: grid;
    place-items: center;
    animation: dwsCdIn 0.45s cubic-bezier(0.3, 1.6, 0.5, 1) both;
  }
  .dws-root :global(.dws-cd svg) { position: absolute; inset: 0; width: 100%; height: 100%; rotate: -90deg; overflow: visible; }
  .dws-root :global(.dws-cd circle) { fill: none; stroke-width: 3.5; }
  .dws-root :global(.dws-cd .trk) { stroke: rgba(255, 255, 255, 0.12); }
  .dws-root :global(.dws-cd .arc) {
    stroke: rgb(var(--dw-a, 138, 99, 179));
    stroke-linecap: round;
    stroke-dasharray: 276.5;
    stroke-dashoffset: 0;
    filter: drop-shadow(0 0 8px rgba(var(--dw-a, 138, 99, 179), 0.9));
    animation: dwsCdArc 1s linear forwards;
  }
  .dws-root :global(.dws-cd b) {
    font: 900 7.5vh/1 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    color: #fff;
    text-shadow: 0 0 calc(18px + var(--p, 0) * 30px) rgba(var(--dw-a, 138, 99, 179), 0.95);
    scale: calc(1 + var(--p, 0) * 0.12);
  }
  .dws-root :global(.dws-cd i) { position: absolute; bottom: -3vh; display: flex; gap: 1.1vh; }
  .dws-root :global(.dws-cd s) { width: 1.1vh; height: 1.1vh; border-radius: 50%; background: rgba(255, 255, 255, 0.18); }
  .dws-root :global(.dws-cd s.on) { background: rgb(var(--dw-b, 80, 160, 255)); box-shadow: 0 0 10px rgb(var(--dw-b, 80, 160, 255)); }
  .dws-root :global(.dws-cd.bye) { animation: dwsCdOut 0.45s ease-in forwards; }
  @keyframes dwsCdIn { from { opacity: 0; scale: 0.4; filter: blur(10px); } }
  @keyframes dwsCdOut { to { opacity: 0; scale: 1.7; filter: blur(14px); } }
  @keyframes dwsCdArc { to { stroke-dashoffset: 276.5; } }

  .dws-root :global(.dws-intro) {
    font-size: calc(var(--dws-sz, 1) * clamp(20px, 3vw, 46px)) !important;
    font-style: italic;
    letter-spacing: 0.06em;
    opacity: 0.85;
  }

  .dws-root :global(.dws-w.cens) { position: relative; }
  .dws-root :global(.dws-redact) {
    position: relative;
    display: inline-block;
    vertical-align: -0.08em;
    height: 0.86em;
    width: calc(var(--n, 4) * 0.5em + 0.2em);
    margin: 0 0.04em;
    background: repeating-linear-gradient(-45deg, #050505 0 7px, #151515 7px 9px), #000;
    border-radius: 2px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12), 0 0 0 1px rgba(0, 0, 0, 0.6);
    -webkit-text-fill-color: initial;
    transform-origin: left center;
    overflow: hidden;
  }
  .dws-root :global(.dws-redact em) {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font: 800 0.2em/1 Consolas, monospace;
    font-style: normal;
    letter-spacing: 0.18em;
    color: rgba(255, 70, 70, 0.92);
    -webkit-text-fill-color: rgba(255, 70, 70, 0.92);
  }
  .dws-root :global(.dws-w.cens.in .dws-redact) { animation: dwsRedact 0.45s cubic-bezier(0.6, 0, 0.2, 1) both; }
  @keyframes dwsRedact { from { transform: scaleX(0); } 70% { transform: scaleX(1.06); } }
  .dws-root :global(.dws-stamp) {
    position: absolute;
    left: 50%;
    top: -0.25em;
    translate: -50% 0;
    rotate: -11deg;
    padding: 0.06em 0.3em;
    white-space: nowrap;
    font: 900 0.26em/1.1 Consolas, monospace;
    letter-spacing: 0.14em;
    color: #ff3b4e;
    -webkit-text-fill-color: #ff3b4e;
    border: 0.09em solid #ff3b4e;
    border-radius: 0.12em;
    pointer-events: none;
  }
  .dws-root :global(.dws-w.cens.in .dws-stamp) { animation: dwsStamp 0.5s cubic-bezier(0.3, 1.6, 0.5, 1) 0.3s both; }
  @keyframes dwsStamp { from { opacity: 0; scale: 2.6; } to { opacity: 0.9; scale: 1; } }

  .dws-root :global(.dws-tape) {
    position: absolute;
    left: -10vw;
    right: -10vw;
    top: 50%;
    translate: 0 calc(-50% + var(--ty, 0px));
    rotate: var(--tr, -8deg);
    height: 7vh;
    overflow: hidden;
    background: #000;
    border-top: 2px solid #ff3b4e;
    border-bottom: 2px solid #ff3b4e;
    box-shadow: 0 0 40px rgba(255, 40, 60, 0.35);
    animation: dwsTape 1.25s cubic-bezier(0.2, 0.9, 0.3, 1) forwards;
  }
  .dws-root :global(.dws-tape span) {
    display: block;
    white-space: nowrap;
    font: 900 4.2vh/7vh Consolas, monospace;
    letter-spacing: 0.25em;
    color: #ff3b4e;
    animation: dwsTapeRun 1.25s linear forwards;
  }
  @keyframes dwsTape { 0% { opacity: 0; clip-path: inset(0 100% 0 0); } 18%, 75% { opacity: 0.92; clip-path: inset(0 0 0 0); } 100% { opacity: 0; clip-path: inset(0 0 0 100%); } }
  @keyframes dwsTapeRun { from { translate: 0 0; } to { translate: -25% 0; } }

  .dws-root :global(.dws-w.bk) {
    font-size: 0.62em;
    font-style: italic;
    font-weight: 700;
    vertical-align: 0.5em;
    letter-spacing: 0.03em;
    background: none;
    -webkit-text-fill-color: transparent;
    -webkit-text-stroke: 1.4px rgba(var(--dw-b, 80, 160, 255), 0.95);
  }
  .dws-root :global(.dws-w.bk.now) { -webkit-text-stroke-color: #fff; filter: drop-shadow(0 0 12px rgba(var(--dw-b, 80, 160, 255), 0.95)); }
  .dws-root :global(.dws-bk) { position: absolute; display: grid; max-width: 34vw; pointer-events: none; }
  .dws-root :global(.dws-bk span) {
    grid-area: 1 / 1;
    font: 800 italic 6.5vh/1.05 'Segoe UI Variable Display', 'Segoe UI', Inter, system-ui, sans-serif;
    letter-spacing: 0.02em;
    color: transparent;
    -webkit-text-stroke: 2px rgba(var(--dw-b, 80, 160, 255), calc(1 - var(--i) * 0.24));
    opacity: 0;
    animation: dwsBk 2s cubic-bezier(0.2, 0.8, 0.3, 1) forwards;
    animation-delay: calc(var(--i) * 0.11s);
  }
  .dws-root :global(.dws-bk span:first-child) {
    color: rgba(255, 255, 255, 0.92);
    -webkit-text-stroke: 0;
    filter: drop-shadow(0 0 16px rgba(var(--dw-b, 80, 160, 255), 0.9));
  }
  @keyframes dwsBk {
    0% { opacity: 0; transform: translateX(var(--dx)) scale(0.8); filter: blur(8px); }
    16% { opacity: 1; transform: translateX(0) scale(1); filter: blur(0); }
    70% { opacity: calc(1 - var(--i) * 0.22); transform: translateX(calc(var(--i) * var(--dx) * -0.35)) scale(calc(1 + var(--i) * 0.07)); }
    100% { opacity: 0; transform: translateX(calc(var(--i) * var(--dx) * -0.6)) scale(calc(1.05 + var(--i) * 0.1)); filter: blur(6px); }
  }

  .dws-root :global(.dws-line.dws-chorus) { filter: drop-shadow(0 0 22px rgba(var(--dw-a), 0.65)); }
  .dws-root :global(.dws-line.dws-drop .dws-w.now) { scale: calc(1.18 + var(--p, 0) * 0.16); filter: drop-shadow(0 0 34px rgba(var(--dw-a), 1)); }
  .dws-root :global(.dws-line.dws-shout .dws-w.now) { text-shadow: 0 0 28px rgba(var(--dw-a), 0.92), 0 0 14px rgba(255, 255, 255, 0.55); }
  .dws-root :global(.dws-line.dws-whisper .dws-w:not(.bk):not(.cens)) { font-style: italic; font-weight: 600; letter-spacing: 0.06em; }
  .dws-root :global(.dws-w[class*='kw-']:not(.bk):not(.cens)) { filter: drop-shadow(0 0 20px rgba(var(--dw-b), 0.85)) drop-shadow(0 0 34px rgba(var(--dw-a), 0.55)); }

  .dws-root :global(.dws-fx-flash) { position: absolute; inset: 0; background: #fff; pointer-events: none; animation: dwsFxFlash 0.16s ease-out forwards; }
  .dws-root :global(.dws-fx-flash.red) { background: radial-gradient(circle, rgba(255, 30, 65, 0.55), rgba(140, 0, 25, 0.75)); }
  @keyframes dwsFxFlash { from { opacity: 0.42; } to { opacity: 0; } }

  /* ── Stage Studio circular FAB (auto-hides after 3s idle) & drawer ── */
  .dws-fs-btn.ui-hide,
  .dws-close.ui-hide {
    opacity: 0 !important;
    pointer-events: none;
  }
  .dws-studio-hud {
    position: fixed;
    top: 40px;
    left: 24px;
    z-index: 45;
    display: flex;
    align-items: center;
    gap: 8px;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.4s ease;
  }
  .dws-studio-hud.visible {
    opacity: 0.92;
    pointer-events: auto;
  }
  .dws-studio-fab {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(12, 14, 22, 0.58);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    color: rgba(255, 255, 255, 0.9);
    cursor: pointer;
    transition: transform 0.2s ease, background-color 0.2s ease;
  }
  .dws-studio-fab:hover,
  .dws-studio-fab.active {
    transform: scale(1.06);
    background: rgba(var(--dw-a, 128, 96, 255), 0.45);
  }
  .dws-style-stepper {
    display: inline-flex;
    align-items: center;
    height: 34px;
    padding: 0 4px;
    border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(12, 14, 22, 0.58);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    color: #fff;
  }
  .dws-style-stepper button {
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.86);
    cursor: pointer;
    height: 26px;
    min-width: 24px;
    border-radius: 999px;
    font: 700 13px/1 'SF Pro Display', system-ui, sans-serif;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: background-color 0.14s ease;
  }
  .dws-style-stepper button:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
  }
  .dws-style-stepper .dws-step-label {
    padding: 0 10px;
    font-size: 11.5px;
    font-weight: 700;
    white-space: nowrap;
    max-width: 165px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dws-sd-search {
    width: 100%;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.06);
    color: #fff;
    font: 500 12px/1.2 'SF Pro Display', system-ui, sans-serif;
    outline: none;
  }
  .dws-sd-search::placeholder {
    color: rgba(255, 255, 255, 0.44);
  }
  .dws-sd-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-right: 4px;
  }
  .dws-sd-sliders {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .dws-sd-slider {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font: 600 10.5px/1 'SF Pro Display', system-ui, sans-serif;
    color: rgba(255, 255, 255, 0.74);
  }
  .dws-sd-slider input[type='range'] {
    width: 100%;
    accent-color: rgb(var(--dw-a, 128, 96, 255));
  }
  .dws-sd-toggles {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 8px 14px;
  }
  .dws-studio-drawer {
    position: fixed;
    top: 88px;
    left: 24px;
    bottom: 110px;
    width: min(370px, calc(100vw - 48px));
    z-index: 45;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    border-radius: 20px;
    background: rgba(14, 16, 24, 0.82);
    -webkit-backdrop-filter: blur(28px) saturate(165%);
    backdrop-filter: blur(28px) saturate(165%);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 28px 80px rgba(0, 0, 0, 0.58);
    color: #fff;
    overflow: hidden;
  }
  .dws-sd-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .dws-sd-head b {
    display: block;
    font: 800 15px/1.15 'SF Pro Display', system-ui, sans-serif;
  }
  .dws-sd-head span {
    font: 500 11px/1.3 'SF Pro Display', system-ui, sans-serif;
    color: rgba(255, 255, 255, 0.56);
  }
  .dws-sd-close {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .dws-sd-cats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dws-sd-cats button {
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.72);
    padding: 5px 10px;
    border-radius: 999px;
    font: 600 11px/1 'SF Pro Display', system-ui, sans-serif;
    cursor: pointer;
  }
  .dws-sd-cats button.active {
    background: rgba(255, 255, 255, 0.92);
    color: #121218;
    border-color: transparent;
  }
  .dws-sd-grid {
    flex: 1;
    min-height: 240px;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-content: start;
    gap: 8px;
    padding-right: 4px;
  }
  .dws-sd-card {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 10px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.045);
    color: #fff;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }
  .dws-sd-card:hover {
    background: rgba(255, 255, 255, 0.1);
  }
  .dws-sd-card.active {
    background: rgba(var(--dw-a, 128, 96, 255), 0.28);
    border-color: rgba(255, 255, 255, 0.42);
  }
  .dws-sd-dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex-shrink: 0;
    box-shadow: 0 0 8px rgba(255, 255, 255, 0.28);
  }
  .dws-sd-meta {
    min-width: 0;
    flex: 1;
  }
  .dws-sd-meta b {
    display: block;
    font: 700 12px/1.15 'SF Pro Display', system-ui, sans-serif;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dws-sd-meta small {
    display: block;
    font: 500 10px/1.2 'SF Pro Display', system-ui, sans-serif;
    color: rgba(255, 255, 255, 0.5);
  }
  .dws-sd-name {
    font: 600 12px/1.15 'SF Pro Display', system-ui, sans-serif;
  }
  .dws-sd-pin {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.35);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }
  .dws-sd-pin:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.12);
  }
  .dws-sd-pin.pinned {
    color: #ffe84d;
  }
  .dws-sd-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .dws-sd-label {
    font: 700 10.5px/1 'SF Pro Display', system-ui, sans-serif;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: rgba(255, 255, 255, 0.55);
  }
  .dws-sd-swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dws-sd-swatch {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 2px solid transparent;
    cursor: pointer;
    transition: transform 0.14s ease, border-color 0.14s ease;
  }
  .dws-sd-swatch:hover {
    transform: scale(1.14);
  }
  .dws-sd-swatch.active {
    border-color: #fff;
    transform: scale(1.18);
    box-shadow: 0 0 10px rgba(255, 255, 255, 0.5);
  }
  .dws-sd-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .dws-sd-pills button {
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.8);
    padding: 5px 10px;
    border-radius: 999px;
    font: 600 11px/1 'SF Pro Display', system-ui, sans-serif;
    cursor: pointer;
  }
  .dws-sd-pills button.active {
    background: #fff;
    color: #121218;
    border-color: transparent;
  }
  .dws-sd-row {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .dws-sd-check {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font: 600 11px/1 'SF Pro Display', system-ui, sans-serif;
    color: rgba(255, 255, 255, 0.8);
    cursor: pointer;
  }
  .dws-sd-select {
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    padding: 4px 8px;
    font: 600 11px/1.1 'SF Pro Display', system-ui, sans-serif;
    outline: none;
  }
  .dws-sd-select option {
    background: #141620;
    color: #fff;
  }
</style>
