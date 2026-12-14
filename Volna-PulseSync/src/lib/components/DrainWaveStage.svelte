<script lang="ts">
  import { X, Play, Pause, SkipBack, SkipForward, Heart } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
  import { ANIMS, FX_SVG, buildDirectorPlan, detectTag } from '../stores/drainwaveDirector';
  import { startWindowDrag } from '../utils/windowDrag';

  const dw = $derived(player.addons.drainwave);
  const track = $derived(player.currentTrack);
  const offsetMs = $derived(dw.lyricsOffset ?? 100);
  const posMs = $derived(player.telemetry.position_sec * 1000 + offsetMs);
  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);
  const impulse = $derived(player.isPlaying ? player.telemetry.beat_impulse : 0);
  const dur = $derived(player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 1));
  const progressRatio = $derived(Math.min(1, Math.max(0, player.telemetry.position_sec / Math.max(1, dur))));

  const layout = $derived(dw.stageLayout ?? 'crt');
  const lyrLayoutRaw = $derived(dw.lyricsLayout ?? 'mix');
  const lyrStyleRaw = $derived(dw.lyricsStyle ?? 'apple');
  const lyrAnimRaw = $derived(dw.lyricsAnim ?? 'mix');
  const lyrMode = $derived(dw.lyricsMode ?? 'words');
  const lyrSize = $derived((dw.lyricsSize ?? 100) / 100);
  const smartDirector = $derived(dw.smartDirector ?? true);
  const ghostOn = $derived(dw.ghostWord ?? true);
  const countdownOn = $derived(dw.countdown ?? true);
  const introPhraseOn = $derived(dw.introPhrase ?? true);
  const censorFx = $derived(dw.censorFx ?? true);
  const backingFx = $derived(dw.backingFx ?? true);
  const sceneBlur = $derived(dw.sceneBlur ?? 4);
  const bgIntensity = $derived((dw.bgIntensity ?? 85) / 100);
  const stageBgSource = $derived(dw.stageBgSource ?? 'video');
  const showControls = $derived(dw.controls ?? true);
  const showProgress = $derived(dw.stageProgress ?? true);

  const MIX_COMPS = ['top', 'stack', 'punch', 'karaoke', 'wall', 'kinetic', 'fly3d'] as const;

  let speakerCanvas: HTMLCanvasElement | undefined = $state();
  let stageBgCanvas: HTMLCanvasElement | undefined = $state();
  let camR = $state(0);
  let camRx = $state(0);
  let camRy = $state(0);

  let activeFx = $state<{ id: number; tag: string; left?: string } | null>(null);
  let activeFlash = $state<'white' | 'red' | null>(null);
  let fxSeq = 0;
  let lastFxMs = 0;
  let lastWordKey = '';

  const directorPlan = $derived.by(() => {
    const lines = player.lyrics?.lines;
    if (!lines || !lines.length || !smartDirector) return [];
    return buildDirectorPlan(lines);
  });

  const lineInfo = $derived.by(() => {
    const lines = player.lyrics?.lines;
    if (!lines || lines.length === 0) {
      return {
        idx: -1,
        text: '',
        words: [] as { text: string; isBack: boolean; isCensor: boolean; kw: string; state: 'past' | 'now' | 'in' }[],
        activeWord: '',
        activeTag: '',
      };
    }
    let idx = -1;
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].time_ms <= posMs) idx = i;
      else break;
    }
    if (idx < 0) {
      return { idx: -1, text: '', words: [], activeWord: '', activeTag: '' };
    }
    const cur = lines[idx];
    const nextMs = idx + 1 < lines.length ? lines[idx + 1].time_ms : cur.time_ms + 3800;
    const span = Math.max(600, Math.min(8000, nextMs - cur.time_ms));
    const progressInLine = Math.min(1, Math.max(0, (posMs - cur.time_ms) / span));

    const rawWords = (cur.text || '').split(/\s+/).filter(Boolean);
    const activeWIdx =
      lyrMode === 'words' && rawWords.length > 0
        ? Math.min(rawWords.length - 1, Math.floor(progressInLine * rawWords.length))
        : -1;

    let inParens = false;
    const words = rawWords.map((w, wi) => {
      if (w.startsWith('(')) inParens = true;
      const isBack = backingFx && (inParens || w.endsWith(')'));
      if (w.endsWith(')')) inParens = false;
      const isCensor = censorFx && /\*{2,}/.test(w);
      const kw = !isBack && !isCensor ? detectTag(w) : '';
      const state: 'past' | 'now' | 'in' =
        lyrMode === 'line' ? 'now' : wi < activeWIdx ? 'past' : wi === activeWIdx ? 'now' : 'in';
      return { text: isCensor ? 'СЕКРЕТНО' : w, isBack, isCensor, kw, state };
    });

    const activeObj = activeWIdx >= 0 ? words[activeWIdx] : null;
    const activeWord = activeObj ? activeObj.text : '';
    const activeTag = activeObj?.kw || '';
    return { idx, text: cur.text, words, activeWord, activeTag };
  });

  const linePlan = $derived(
    lineInfo.idx >= 0 && directorPlan[lineInfo.idx] ? directorPlan[lineInfo.idx] : null
  );

  const lyrLayout = $derived(
    linePlan
      ? linePlan.comp
      : lyrLayoutRaw === 'mix'
        ? MIX_COMPS[Math.max(0, lineInfo.idx) % MIX_COMPS.length]
        : lyrLayoutRaw
  );

  const lyrStyle = $derived(linePlan ? linePlan.style : lyrStyleRaw);
  const lyrAnim = $derived(
    linePlan
      ? linePlan.anim
      : lyrAnimRaw === 'mix'
        ? ANIMS[Math.max(0, lineInfo.idx) % ANIMS.length]
        : lyrAnimRaw
  );

  const countdownNum = $derived.by(() => {
    if (!countdownOn || !player.lyrics?.synced) return null;
    const lines = player.lyrics.lines;
    if (!lines.length) return null;
    if (lineInfo.idx === -1) {
      const rem = lines[0].time_ms - posMs;
      if (rem > 0 && rem <= 3400) return Math.ceil(rem / 1000);
    }
    return null;
  });

  const introPhraseText = $derived.by(() => {
    if (!introPhraseOn || !player.lyrics?.synced || lineInfo.idx !== -1) return null;
    const lines = player.lyrics.lines;
    if (!lines.length) return null;
    const rem = lines[0].time_ms - posMs;
    if (rem > 4000) return 'ЩА ЩА… ЧОТА СКАЖЕТ… ЩА';
    return null;
  });

  // Trigger 17 keyword SVG assets + flash & reactive 3D camera
  $effect(() => {
    if (!player.stageOpen) return;
    const tag = lineInfo.activeTag;
    const wk = `${lineInfo.idx}:${lineInfo.activeWord}`;
    if (tag && wk !== lastWordKey) {
      lastWordKey = wk;
      const now = performance.now();
      if (now - lastFxMs > 340) {
        lastFxMs = now;
        const id = ++fxSeq;
        const left = FX_SVG[tag]?.top0 ? `${(25 + Math.random() * 50).toFixed(1)}vw` : undefined;
        activeFx = { id, tag, left };
        if (tag === 'shot' || tag === 'skull') {
          activeFlash = tag === 'skull' ? 'red' : 'white';
          setTimeout(() => (activeFlash = null), 180);
        }
        setTimeout(() => {
          if (activeFx?.id === id) activeFx = null;
        }, 950);
      }
    }
  });

  $effect(() => {
    if (player.stageOpen && impulse > 0.36) {
      if (layout === 'crt') {
        camR = (Math.random() < 0.5 ? -1 : 1) * (0.8 + impulse * 1.4);
      }
      if (layout === 'wall3d' || lyrLayout === 'wall' || lyrLayout === 'fly3d') {
        camRx = (Math.random() * 2 - 1) * (2 + impulse * 5);
        camRy = (Math.random() * 2 - 1) * (3 + impulse * 7);
      }
    } else if (!player.isPlaying) {
      camR = 0;
      camRx = 0;
      camRy = 0;
    }
  });

  // Pre-bake blurred cover backdrop onto canvas once per track/blur change
  $effect(() => {
    const open = player.stageOpen;
    const url = track?.cover_url;
    const blurVal = sceneBlur;
    const briVal = bgIntensity * 0.78;
    const cv = stageBgCanvas;
    if (!open || !url || !cv) return;

    let cancelled = false;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (cancelled) return;
      const w = 512;
      const h = 288;
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
      const ctx = cv.getContext('2d', { alpha: false });
      if (!ctx) return;
      const sc = Math.max(w / img.width, h / img.height) * 1.1;
      const dwImg = img.width * sc;
      const dh = img.height * sc;
      const scaledBlur = Math.max(0, (blurVal / Math.max(1, window.innerWidth)) * w);
      ctx.filter = `blur(${scaledBlur.toFixed(1)}px) brightness(${briVal.toFixed(2)})`;
      ctx.drawImage(img, (w - dwImg) / 2, (h - dh) / 2, dwImg, dh);
      ctx.filter = 'none';
    };
    img.src = url.replace('400x400', '1000x1000');
    return () => {
      cancelled = true;
    };
  });

  // Run speaker rAF loop ONLY when Stage is open and in subwoofer mode
  $effect(() => {
    if (!player.stageOpen || layout !== 'sub' || !speakerCanvas) return;
    const cv = speakerCanvas;
    let raf = 0;
    const rings: { r: number; alpha: number }[] = [];
    let lastImpulse = 0;
    let lastDraw = 0;

    const onResize = () => {
      cv.width = window.innerWidth;
      cv.height = window.innerHeight;
    };
    onResize();
    window.addEventListener('resize', onResize);

    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      if (dw.animationDrawing === false || now - lastDraw < 1000 / Math.max(1, Number(dw.fpsLimit) || 60)) return;
      lastDraw = now;
      const ctx = cv.getContext('2d');
      if (!ctx) return;
      const w = cv.width;
      const h = cv.height;
      ctx.clearRect(0, 0, w, h);
      const cx = w / 2;
      const cy = h * 0.56;
      const baseR = Math.min(w, h) * 0.21;
      const b = player.isPlaying ? player.telemetry.bass : 0;
      const imp = player.isPlaying ? player.telemetry.beat_impulse : 0;
      const r = baseR * (1 + b * 0.14);

      if (imp > 0.35 && lastImpulse <= 0.35) {
        rings.push({ r, alpha: 0.85 });
      }
      lastImpulse = imp;

      const colA = player.colors.a.join(',');
      const colB = player.colors.b.join(',');

      for (let i = rings.length - 1; i >= 0; i--) {
        const rg = rings[i];
        rg.r += 5.5 + b * 6;
        rg.alpha *= 0.93;
        ctx.strokeStyle = `rgba(${colB}, ${rg.alpha})`;
        ctx.lineWidth = 2.5;
        ctx.beginPath();
        ctx.arc(cx, cy, rg.r, 0, Math.PI * 2);
        ctx.stroke();
        if (rg.alpha < 0.03) rings.splice(i, 1);
      }

      const grad = ctx.createRadialGradient(cx, cy, r * 0.15, cx, cy, r * 1.15);
      grad.addColorStop(0, `rgba(${colB}, 0.25)`);
      grad.addColorStop(0.75, `rgba(${colA}, 0.45)`);
      grad.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = grad;
      ctx.beginPath();
      ctx.arc(cx, cy, r * 1.15, 0, Math.PI * 2);
      ctx.fill();

      ctx.strokeStyle = `rgba(${colA}, 0.85)`;
      ctx.lineWidth = 4;
      ctx.beginPath();
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
      ctx.stroke();

      ctx.strokeStyle = `rgba(${colB}, 0.6)`;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(cx, cy, r * 0.65, 0, Math.PI * 2);
      ctx.stroke();

      const spec = player.telemetry.spectrum;
      const bars = spec.length;
      for (let i = 0; i < bars; i++) {
        const ang = (i / bars) * Math.PI * 2 - Math.PI / 2;
        const len = 8 + (spec[i] || 0) * 58;
        const x1 = cx + Math.cos(ang) * (r + 8);
        const y1 = cy + Math.sin(ang) * (r + 8);
        const x2 = cx + Math.cos(ang) * (r + 8 + len);
        const y2 = cy + Math.sin(ang) * (r + 8 + len);
        ctx.strokeStyle = `rgba(${colB}, ${0.35 + (spec[i] || 0) * 0.65})`;
        ctx.lineWidth = 4;
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.lineTo(x2, y2);
        ctx.stroke();
      }
    };

    raf = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener('resize', onResize);
    };
  });

  function onStageSeek(e: MouseEvent) {
    const el = e.currentTarget as HTMLElement;
    const rect = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    player.seek(ratio * dur);
  }
</script>

{#if player.stageOpen && track}
  <div class="dws-root dws-lay-{layout} dws-comp-{lyrLayout} s-{lyrStyle} a-{lyrAnim}" role="dialog" tabindex="-1">
    <div class="dws-top-drag" role="presentation" onmousedown={startWindowDrag}></div>
    {#if stageBgSource === 'video' && track.background_video_url}
      <video
        class="dws-video"
        src={track.background_video_url}
        autoplay
        loop
        muted
        playsinline
        style="opacity: {bgIntensity}; filter: brightness(0.75) blur({sceneBlur > 1 ? Math.min(8, sceneBlur / 3) : 0}px);"
      ></video>
    {:else if track.cover_url}
      <canvas
        bind:this={stageBgCanvas}
        class="dws-backdrop"
        style="opacity: {bgIntensity}; transform: scale({1.08 + bass * 0.06});"
      ></canvas>
    {/if}

    {#if layout === 'crt'}
      <div class="dws-crt-ov"></div>
    {/if}

    {#if layout === 'sub'}
      <canvas bind:this={speakerCanvas} class="dws-canvas"></canvas>
    {/if}

    <!-- 17 Vector SVG FX layer -->
    <div class="dws-fx">
      {#if activeFlash}
        <div class="dws-fx-flash" class:red={activeFlash === 'red'}></div>
      {/if}
      {#if activeFx && FX_SVG[activeFx.tag]}
        {@const fx = FX_SVG[activeFx.tag]}
        <div
          class="dws-asset {fx.cls}"
          style="width:{fx.w}; height:{fx.h}; left:{activeFx.left ?? fx.x}; top:{fx.y}; {fx.top0 ? 'translate:-50% 0;' : ''}"
        >
          {@html fx.svg}
        </div>
      {/if}
    </div>

    {#if ghostOn && lineInfo.activeWord}
      <div class="dws-ghost" style="--p: {bass};">{lineInfo.activeWord}</div>
    {/if}

    <button class="btn-ghost dws-close" onclick={() => (player.stageOpen = false)} title="Закрыть сцену (Ctrl+Shift+B)">
      <X size={20} />
    </button>

    <div
      class="dws-lyrics"
      style="--dws-sz: {lyrSize}; --cam-r: {camR.toFixed(2)}deg; --cam-rx: {camRx.toFixed(2)}deg; --cam-ry: {camRy.toFixed(2)}deg; --p: {bass};"
    >
      {#if countdownNum !== null}
        {#key countdownNum}
          <div class="dws-cd" style="--p: {bass};">
            <svg viewBox="0 0 100 100">
              <circle class="trk" cx="50" cy="50" r="44" />
              <circle class="arc" cx="50" cy="50" r="44" />
            </svg>
            <b>{countdownNum}</b>
            <i>
              <s class:on={countdownNum <= 3}></s>
              <s class:on={countdownNum <= 2}></s>
              <s class:on={countdownNum <= 1}></s>
            </i>
          </div>
        {/key}
      {:else if introPhraseText}
        <div class="dws-line dws-intro" style="top:46%; left:50%; transform:translate(-50%,-50%);">
          <span class="dws-w in">{introPhraseText}</span>
        </div>
      {:else if lineInfo.idx >= 0}
        {#if lyrLayout === 'karaoke' && player.lyrics}
          {@const prevL = player.lyrics.lines[lineInfo.idx - 1]}
          {@const nextL = player.lyrics.lines[lineInfo.idx + 1]}
          {#if prevL}<div class="dws-k-ctx prev">{prevL.text}</div>{/if}
          {#if nextL}<div class="dws-k-ctx next">{nextL.text}</div>{/if}
        {/if}

        {#key lineInfo.idx}
          <div
            class="dws-line"
            class:dws-chorus={linePlan?.isChorus}
            class:dws-drop={linePlan?.isDrop}
            class:dws-shout={linePlan?.isShout}
            class:dws-whisper={linePlan?.isWhisper}
            data-kin={lineInfo.idx % 4}
            style="--p: {bass};"
          >
            {#each lineInfo.words as w, wi}
              {#if w.isCensor}
                <span class="dws-w cens in">
                  <span class="dws-redact" style="--n: 5;"><em>СЕКРЕТНО</em></span>
                  <span class="dws-stamp">СЕКРЕТНО</span>
                </span>
              {:else}
                <span
                  class="dws-w {w.state} {w.kw ? `kw-${w.kw}` : ''}"
                  class:bk={w.isBack}
                  class:big={w.text.length >= 6 && !w.isBack && lineInfo.words.length > 1 && wi === 0}
                >
                  {w.text}
                </span>
              {/if}
            {/each}
            {#if player.addons.lyrics_translation.enabled && player.lyrics?.lines[lineInfo.idx]?.translation}
              <span class="dws-translation">{player.lyrics?.lines[lineInfo.idx]?.translation}</span>
            {/if}
          </div>
        {/key}
      {:else if player.lyrics && !player.lyrics.synced && player.lyrics.plain}
        <div class="dws-plain-box">{player.lyrics.plain}</div>
      {/if}
    </div>

    <div class="dws-center-cover">
      {#if track.cover_url}
        <div class="dws-art" style="transform: scale({1 + bass * 0.08});">
          <img src={track.cover_url.replace('400x400', '1000x1000')} alt={track.title} />
          {#if showControls}
            <div class="dws-hover-ctl">
              <button class="ctl-b" onclick={() => player.prev()}><SkipBack size={18} /></button>
              <button class="ctl-b main" onclick={() => player.togglePlay()}>
                {#if player.isPlaying}<Pause size={20} fill="currentColor" />{:else}<Play size={20} fill="currentColor" />{/if}
              </button>
              <button class="ctl-b" onclick={() => player.next()}><SkipForward size={18} /></button>
              {#if track.source === 'yandex'}
                <button class="ctl-b" onclick={() => player.likeCurrentTrack()}><Heart size={16} /></button>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="dws-title">
      <div class="t1">{track.title}</div>
      <div class="t2">{track.artists.map((a) => a.name).join(', ')}</div>
    </div>

    {#if showProgress}
      <div class="dws-prog">
        <span>{formatTime(player.telemetry.position_sec)}</span>
        <div class="dws-prog-hit" role="slider" tabindex="0" aria-valuenow={progressRatio} onclick={onStageSeek} onkeydown={() => {}}>
          <div class="dws-prog-trk"><div class="dws-prog-bar" style="transform: scaleX({progressRatio});"></div></div>
        </div>
        <span>{formatTime(dur)}</span>
      </div>
    {/if}
  </div>
{/if}

<style>
  .dws-root {
    position: fixed;
    inset: 0;
    z-index: 420;
    background: #000;
    overflow: hidden;
  }

  .dws-top-drag {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 44px;
    z-index: 20;
  }

  .dws-backdrop,
  .dws-video {
    position: absolute;
    inset: -10%;
    width: 120%;
    height: 120%;
    object-fit: cover;
    pointer-events: none;
    transition: transform 0.08s linear;
  }

  .dws-crt-ov {
    position: absolute;
    inset: 0;
    z-index: 3;
    pointer-events: none;
    background: repeating-linear-gradient(0deg, rgba(0, 0, 0, 0.22) 0 2px, transparent 2px 4px);
    box-shadow: inset 0 0 140px rgba(0, 0, 0, 0.78);
  }

  .dws-canvas {
    position: absolute;
    inset: 0;
    width: 100vw;
    height: 100vh;
    z-index: 2;
    pointer-events: none;
  }

  .dws-fx {
    position: absolute;
    inset: 0;
    z-index: 4;
    pointer-events: none;
    overflow: hidden;
  }

  .dws-fx-flash {
    position: absolute;
    inset: 0;
    background: #fff;
    animation: dwsFxFlash 0.16s ease-out forwards;
  }
  .dws-fx-flash.red { background: radial-gradient(circle, rgba(255, 30, 65, 0.55), rgba(140, 0, 25, 0.75)); }
  @keyframes dwsFxFlash { from { opacity: 0.42; } to { opacity: 0; } }

  .dws-asset { position: absolute; pointer-events: none; will-change: transform, opacity; }
  .dws-asset :global(svg) { width: 100%; height: 100%; display: block; overflow: visible; }
  .dws-a-pop { animation: dwsAPop 0.82s cubic-bezier(0.16, 1, 0.3, 1) forwards; }
  .dws-a-rise { animation: dwsARise 0.95s cubic-bezier(0.16, 1, 0.3, 1) forwards; }
  .dws-a-fall { animation: dwsAFall 0.9s linear forwards; }
  .dws-a-bolt { animation: dwsABolt 0.34s ease-out forwards; }
  .dws-a-speed { animation: dwsASpeed 0.52s cubic-bezier(0.16, 1, 0.3, 1) forwards; }
  .dws-a-glitch { animation: dwsAGlitch 0.48s steps(2, end) forwards; }

  @keyframes dwsAPop {
    0% { opacity: 0; transform: translate(-50%, -50%) scale(0.45); }
    24% { opacity: 0.92; transform: translate(-50%, -50%) scale(1.08); }
    72% { opacity: 0.82; transform: translate(-50%, -50%) scale(1); }
    100% { opacity: 0; transform: translate(-50%, -50%) scale(0.92); }
  }
  @keyframes dwsARise {
    0% { opacity: 0; transform: translate(-50%, 18vh) scale(0.85); }
    22% { opacity: 0.88; }
    100% { opacity: 0; transform: translate(-50%, -10vh) scale(1.1); }
  }
  @keyframes dwsAFall {
    0% { opacity: 0; transform: translate(-50%, -14vh); }
    18% { opacity: 0.85; }
    100% { opacity: 0; transform: translate(-50%, 14vh); }
  }
  @keyframes dwsABolt { 0% { opacity: 0; } 20% { opacity: 1; } 50% { opacity: 0.75; } 100% { opacity: 0; } }
  @keyframes dwsASpeed { 0% { opacity: 0; transform: scale(1.22); } 30% { opacity: 0.88; transform: scale(1); } 100% { opacity: 0; transform: scale(1.12); } }
  @keyframes dwsAGlitch {
    0% { opacity: 0; transform: translate(-50%, -50%) skewX(-14deg) scale(1.08); }
    30% { opacity: 0.92; transform: translate(-48%, -50%) skewX(10deg); }
    65% { opacity: 0.85; transform: translate(-52%, -50%) skewX(-6deg); }
    100% { opacity: 0; transform: translate(-50%, -50%) scale(0.96); }
  }

  .dws-ghost {
    position: absolute;
    left: 50%;
    top: 50%;
    translate: -50% -50%;
    font-size: 22vw;
    font-weight: 900;
    letter-spacing: -0.04em;
    color: rgba(var(--dw-b), 0.07);
    scale: calc(1 + var(--p, 0) * 0.06);
    white-space: nowrap;
    pointer-events: none;
    z-index: 2;
  }

  .dws-close {
    position: fixed;
    top: 40px;
    right: 24px;
    width: 38px;
    height: 38px;
    z-index: 25;
  }

  .dws-lyrics {
    position: absolute;
    inset: 0;
    z-index: 6;
    pointer-events: none;
    perspective: 1000px;
    perspective-origin: 50% 50%;
    transform-style: preserve-3d;
  }

  .dws-lay-crt .dws-lyrics {
    transform: scale(calc(1 + var(--p, 0) * 0.05)) rotate(var(--cam-r, 0deg));
    transition: transform 0.12s ease-out;
  }

  .dws-lay-wall3d .dws-lyrics {
    transform: perspective(1000px) rotateX(var(--cam-rx, 0deg)) rotateY(var(--cam-ry, 0deg)) scale(calc(1 + var(--p, 0) * 0.05));
    transition: transform 0.16s cubic-bezier(0.2, 0.9, 0.3, 1);
  }

  .dws-line {
    position: absolute;
    left: 50%;
    top: 9vh;
    transform: translateX(-50%) scale(calc(1 + var(--p, 0) * 0.045));
    max-width: 86vw;
    text-align: center;
    font-size: calc(var(--dws-sz, 1) * clamp(26px, 4.2vw, 70px));
    font-weight: 800;
    line-height: 1.14;
    letter-spacing: -0.012em;
    text-wrap: balance;
  }

  .dws-translation {
    display: block;
    width: 100%;
    margin-top: 0.55em;
    color: rgba(235, 240, 255, 0.72);
    font-size: 0.34em;
    font-weight: 500;
    line-height: 1.35;
    letter-spacing: 0;
    text-transform: none;
    text-shadow: 0 2px 12px rgba(0, 0, 0, 0.82);
  }

  .dws-root:not(.dws-lay-sub) .dws-line,
  .dws-comp-stack .dws-line,
  .dws-comp-punch .dws-line,
  .dws-comp-karaoke .dws-line,
  .dws-comp-wall .dws-line,
  .dws-comp-kinetic .dws-line,
  .dws-comp-fly3d .dws-line {
    top: 50%;
    transform: translate(-50%, -50%) scale(calc(1 + var(--p, 0) * 0.05));
  }

  .dws-comp-stack .dws-line {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.12em;
    text-transform: uppercase;
    font-size: calc(var(--dws-sz, 1) * clamp(32px, 5vw, 86px));
  }

  .dws-comp-punch .dws-line {
    font-size: calc(var(--dws-sz, 1) * clamp(56px, 11vw, 170px));
    font-weight: 900;
    text-transform: uppercase;
  }
  .dws-comp-punch .dws-w { display: none; }
  .dws-comp-punch .dws-w.now { display: inline-block; }

  .dws-comp-wall .dws-line,
  .dws-comp-fly3d .dws-line,
  .dws-lay-wall3d .dws-line {
    text-transform: uppercase;
    font-weight: 900;
    transform-style: preserve-3d;
    text-shadow: 0 18px 42px rgba(0, 0, 0, 0.78), 0 0 28px rgba(var(--dw-a), 0.65);
    animation: dws3dDrift 3.6s cubic-bezier(0.16, 1, 0.3, 1) forwards;
  }

  @keyframes dws3dDrift {
    0% { opacity: 0; transform: translate3d(-50%, -50%, -240px) rotateY(28deg) rotateX(8deg); }
    18% { opacity: 1; }
    100% { opacity: 1; transform: translate3d(-50%, -50%, 60px) rotateY(-8deg) rotateX(-3deg); }
  }

  .dws-comp-kinetic .dws-line[data-kin="2"] {
    transform: translate(-50%, -50%) rotate(-7deg) skewX(-6deg) scale(calc(1.06 + var(--p, 0) * 0.08));
    text-transform: uppercase;
    font-weight: 900;
  }

  .dws-comp-kinetic .dws-line[data-kin="3"] {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.08em;
    text-transform: uppercase;
    font-weight: 900;
  }

  .dws-lay-crt .dws-line {
    text-transform: uppercase;
    letter-spacing: 0.01em;
    text-shadow: -0.035em 0 rgba(255, 35, 90, 0.75), 0.035em 0 rgba(0, 235, 255, 0.75), 0 0 26px rgba(var(--dw-a), 0.85);
  }

  .dws-chorus { filter: drop-shadow(0 0 22px rgba(var(--dw-a), 0.65)); }
  .dws-whisper .dws-w:not(.bk):not(.cens) { font-style: italic; font-weight: 600; letter-spacing: 0.06em; }

  .dws-k-ctx {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    max-width: 78vw;
    text-align: center;
    font-size: calc(var(--dws-sz, 1) * clamp(18px, 2.2vw, 32px));
    font-weight: 700;
    color: rgba(255, 255, 255, 0.3);
    filter: blur(1px);
  }
  .dws-k-ctx.prev { top: 27vh; }
  .dws-k-ctx.next { top: 64vh; }

  .dws-w {
    display: inline-block;
    margin: 0 0.14em;
    background: linear-gradient(100deg, #fff 0%, #fff 35%, rgb(var(--dw-b)) 75%, rgb(var(--dw-a)) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    transition: opacity 0.2s ease, scale 0.1s ease;
  }
  .dws-w.big { font-size: 1.24em; }
  .dws-w.in { opacity: 0.42; }
  .dws-w.past { opacity: 0.55; }
  .dws-w.now {
    opacity: 1;
    scale: calc(1 + var(--p, 0) * 0.14);
    filter: drop-shadow(0 0 18px rgba(var(--dw-a), 0.95));
  }

  /* Бэк-вокал с обводкой */
  .dws-w.bk {
    font-size: 0.62em;
    font-style: italic;
    font-weight: 700;
    vertical-align: 0.45em;
    background: none;
    -webkit-text-fill-color: transparent;
    -webkit-text-stroke: 1.4px rgba(var(--dw-b), 0.95);
  }

  /* Секретная цензура со штампом */
  .dws-w.cens { position: relative; background: none; -webkit-text-fill-color: initial; }
  .dws-redact {
    position: relative;
    display: inline-block;
    vertical-align: -0.08em;
    height: 0.86em;
    width: calc(var(--n, 5) * 0.5em + 0.2em);
    background: repeating-linear-gradient(-45deg, #050505 0 7px, #151515 7px 9px), #000;
    border-radius: 2px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.12);
    overflow: hidden;
  }
  .dws-redact em {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font: 800 0.2em/1 Consolas, monospace;
    font-style: normal;
    letter-spacing: 0.18em;
    color: rgba(255, 70, 70, 0.92);
  }
  .dws-stamp {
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
    border: 0.09em solid #ff3b4e;
    border-radius: 0.12em;
    animation: dwsStamp 0.45s cubic-bezier(0.3, 1.6, 0.5, 1) both;
  }
  @keyframes dwsStamp { from { opacity: 0; scale: 2.4; } to { opacity: 0.9; scale: 1; } }

  /* 5 стилей текста */
  .s-apple .dws-w:not(.bk):not(.cens) { background: none; -webkit-text-fill-color: rgba(255, 255, 255, 0.88); color: rgba(255, 255, 255, 0.88); }
  .s-apple .dws-w:not(.bk):not(.cens).now { -webkit-text-fill-color: #fff; color: #fff; filter: drop-shadow(0 0 22px rgba(255, 255, 255, 0.6)); }
  .s-neon .dws-w:not(.bk):not(.cens) { background: none; -webkit-text-fill-color: transparent; -webkit-text-stroke: 1.6px rgba(var(--dw-b), 0.85); }
  .s-neon .dws-w:not(.bk):not(.cens).now { -webkit-text-fill-color: #fff; -webkit-text-stroke-color: #fff; filter: drop-shadow(0 0 18px rgb(var(--dw-a))); }
  .s-chrome .dws-w:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #c8d6ff 48%, #5e6a8a 52%, #eef4ff 100%); -webkit-background-clip: text; background-clip: text; -webkit-text-fill-color: transparent; }
  .s-hl .dws-w:not(.bk):not(.cens) { background: none; -webkit-text-fill-color: #fff; padding: 0.04em 0.16em; border-radius: 0.18em; }
  .s-hl .dws-w:not(.bk):not(.cens).now { background: rgba(var(--dw-a), 0.88); box-shadow: 0 0 24px rgba(var(--dw-a), 0.75); }

  /* Раскраска ключевых слов */
  .dws-w.kw-fire:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff5c0 0%, #ff7a18 55%, #ff1e42 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-ice:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #9eeeff 52%, #38a8ff 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-bolt:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #fff066 55%, #70e8ff 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-heart:not(.bk):not(.cens), .dws-w.kw-broken:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #ff6ea8 55%, #ff1e56 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-gold:not(.bk):not(.cens), .dws-w.kw-crown:not(.bk):not(.cens) { background: linear-gradient(180deg, #fffbe0 0%, #ffd74a 45%, #b87b14 60%, #ffe885 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-space:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #c0a8ff 52%, #58d5ff 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-skull:not(.bk):not(.cens) { background: linear-gradient(180deg, #fff 0%, #ff4d6d 55%, #8a0826 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-glitch:not(.bk):not(.cens) { background: linear-gradient(90deg, #00f5d4 0%, #fff 50%, #ff2a85 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }
  .dws-w.kw-speed:not(.bk):not(.cens) { background: linear-gradient(100deg, #fff 0%, #70e8ff 65%, #3a86ff 100%) !important; -webkit-background-clip: text !important; background-clip: text !important; -webkit-text-fill-color: transparent !important; }

  /* 13 анимаций слов */
  .a-rise .dws-w.now { animation: dwsRise 0.55s cubic-bezier(0.2, 0.9, 0.2, 1) both; }
  .a-pop .dws-w.now { animation: dwsPop 0.45s cubic-bezier(0.3, 1.6, 0.5, 1) both; }
  .a-glitch .dws-w.now { animation: dwsGlitch 0.42s steps(1, end) both; }
  .a-stretch .dws-w.now { animation: dwsStretch 0.52s cubic-bezier(0.2, 0.9, 0.2, 1) both; }
  .a-drop .dws-w.now { animation: dwsDrop 0.55s cubic-bezier(0.3, 1.4, 0.5, 1) both; }
  .a-flare .dws-w.now { animation: dwsFlare 0.6s ease-out both; }
  .a-wave .dws-w.now { animation: dwsWave 0.55s cubic-bezier(0.2, 0.9, 0.3, 1) both; }
  .a-flip .dws-w.now { animation: dwsFlip 0.52s cubic-bezier(0.2, 0.9, 0.3, 1) both; }
  .a-cinema .dws-w.now { animation: dwsCinema 0.65s cubic-bezier(0.2, 0.8, 0.2, 1) both; }
  .a-slam .dws-w.now { animation: dwsSlam 0.4s cubic-bezier(0.2, 1.5, 0.4, 1) both; }
  .a-wallfly .dws-w.now { animation: dwsWallFly 0.5s cubic-bezier(0.16, 1, 0.3, 1) both; }
  .a-whip .dws-w.now { animation: dwsWhip 0.4s cubic-bezier(0.15, 1, 0.3, 1) both; }
  .a-zrush .dws-w.now { animation: dwsZRush 0.45s cubic-bezier(0.16, 1, 0.3, 1) both; }

  @keyframes dwsRise { from { opacity: 0; transform: translateY(0.6em) scale(0.94); filter: blur(10px); } }
  @keyframes dwsPop { from { opacity: 0; transform: scale(0.2); } 60% { opacity: 1; transform: scale(1.16); } }
  @keyframes dwsGlitch {
    0% { clip-path: inset(0 100% 0 0); transform: translateX(-0.2em) skewX(-18deg); }
    35% { clip-path: inset(0 30% 0 0); transform: translateX(0.14em) skewX(12deg); }
    100% { clip-path: inset(0); transform: none; }
  }
  @keyframes dwsStretch { from { opacity: 0; transform: scaleX(2.1) scaleY(0.4); filter: blur(6px); } }
  @keyframes dwsDrop { from { opacity: 0; transform: translateY(-1.1em) rotate(-12deg); } 70% { opacity: 1; transform: translateY(0.06em); } }
  @keyframes dwsFlare { from { opacity: 0; transform: scale(1.45); filter: brightness(3.5) blur(14px); } }
  @keyframes dwsWave { 0% { opacity: 0; transform: translateY(0.5em) rotate(6deg); } 55% { opacity: 1; transform: translateY(-0.12em) rotate(-2deg); } }
  @keyframes dwsFlip { from { opacity: 0; transform: rotateX(85deg) translateY(0.35em); filter: blur(6px); } }
  @keyframes dwsCinema { from { opacity: 0; letter-spacing: 0.25em; filter: blur(12px); } }
  @keyframes dwsSlam { 0% { opacity: 0; transform: scale(2); filter: blur(8px); } 65% { opacity: 1; transform: scale(0.94); } }
  @keyframes dwsWallFly { from { opacity: 0; transform: translate3d(-1em, 0.2em, -200px) rotateY(42deg) scale(0.75); } }
  @keyframes dwsWhip { 0% { opacity: 0; transform: translateX(-30%) skewX(-20deg) scale(1.7); } 65% { opacity: 1; transform: translateX(3%) skewX(4deg); } }
  @keyframes dwsZRush { from { opacity: 0; transform: translate3d(0, 0, -360px) rotateX(20deg) scale(0.35); } }

  /* Круговой SVG-отсчёт 3-2-1 */
  .dws-cd {
    position: absolute;
    left: 50%;
    top: 42%;
    width: 15vh;
    height: 15vh;
    translate: -50% -50%;
    display: grid;
    place-items: center;
    animation: dwsCdIn 0.4s cubic-bezier(0.3, 1.6, 0.5, 1) both;
  }
  @keyframes dwsCdIn { from { opacity: 0; scale: 0.4; filter: blur(10px); } }
  .dws-cd svg { position: absolute; inset: 0; width: 100%; height: 100%; rotate: -90deg; overflow: visible; }
  .dws-cd circle { fill: none; stroke-width: 3.5; }
  .dws-cd .trk { stroke: rgba(255, 255, 255, 0.14); }
  .dws-cd .arc {
    stroke: rgb(var(--dw-a));
    stroke-linecap: round;
    stroke-dasharray: 276.5;
    stroke-dashoffset: 0;
    filter: drop-shadow(0 0 8px rgba(var(--dw-a), 0.9));
    animation: dwsCdArc 1s linear forwards;
  }
  @keyframes dwsCdArc { to { stroke-dashoffset: 276.5; } }
  .dws-cd b {
    font-size: 7.5vh;
    font-weight: 900;
    color: #fff;
    text-shadow: 0 0 24px rgba(var(--dw-a), 0.95);
    scale: calc(1 + var(--p, 0) * 0.12);
  }
  .dws-cd i { position: absolute; bottom: -3vh; display: flex; gap: 1.1vh; }
  .dws-cd s { width: 1.1vh; height: 1.1vh; border-radius: 50%; background: rgba(255, 255, 255, 0.18); }
  .dws-cd s.on { background: rgb(var(--dw-b)); box-shadow: 0 0 10px rgb(var(--dw-b)); }

  .dws-intro { font-size: calc(var(--dws-sz, 1) * clamp(20px, 3vw, 44px)) !important; font-style: italic; opacity: 0.85; }

  .dws-center-cover {
    position: absolute;
    left: 50%;
    top: 56%;
    transform: translate(-50%, -50%);
    z-index: 8;
  }
  .dws-lay-minimal .dws-center-cover,
  .dws-lay-wall3d .dws-center-cover,
  .dws-lay-crt .dws-center-cover {
    display: none;
  }

  .dws-art {
    position: relative;
    width: min(240px, 28vh);
    aspect-ratio: 1;
    border-radius: 50%;
    overflow: hidden;
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.85), 0 0 0 3px rgba(255, 255, 255, 0.14);
    transition: transform 0.07s linear;
  }
  .dws-art img { width: 100%; height: 100%; object-fit: cover; }

  .dws-hover-ctl {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.56);
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    opacity: 0;
    transition: opacity 0.18s ease;
  }
  .dws-art:hover .dws-hover-ctl { opacity: 1; }
  .ctl-b {
    width: 34px; height: 34px; border-radius: 50%; border: none;
    background: rgba(255, 255, 255, 0.16); color: #fff;
    display: flex; align-items: center; justify-content: center; cursor: pointer;
  }
  .ctl-b.main { width: 42px; height: 42px; background: #fff; color: #0b0b12; }

  .dws-title {
    position: fixed;
    left: 0;
    right: 0;
    bottom: 8.5vh;
    text-align: center;
    z-index: 10;
    pointer-events: none;
    text-shadow: 0 2px 18px rgba(var(--dw-a), 0.9);
  }
  .dws-title .t1 { font-size: 26px; font-weight: 700; }
  .dws-title .t2 { font-size: 15px; opacity: 0.75; margin-top: 4px; }

  .dws-prog {
    position: fixed;
    left: 50%;
    bottom: 2.2vh;
    transform: translateX(-50%);
    width: min(600px, 76vw);
    display: flex;
    align-items: center;
    gap: 12px;
    z-index: 12;
    font-size: 12px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.82);
    font-variant-numeric: tabular-nums;
  }
  .dws-prog-hit { flex: 1; padding: 10px 0; cursor: pointer; }
  .dws-prog-trk { height: 5px; border-radius: 99px; background: rgba(255, 255, 255, 0.18); overflow: hidden; }
  .dws-prog-bar { width: 100%; height: 100%; transform-origin: left center; background: linear-gradient(90deg, rgb(var(--dw-a)), rgb(var(--dw-b))); }

  .dws-plain-box {
    position: absolute;
    left: 50%;
    top: 10vh;
    transform: translateX(-50%);
    width: min(680px, 84vw);
    max-height: 30vh;
    overflow-y: auto;
    pointer-events: auto;
    text-align: center;
    white-space: pre-wrap;
    font-size: 15px;
    line-height: 1.6;
    color: rgba(255, 255, 255, 0.86);
    padding: 12px 18px;
    border-radius: 14px;
    background: rgba(0, 0, 0, 0.42);
    backdrop-filter: blur(12px);
  }
</style>
