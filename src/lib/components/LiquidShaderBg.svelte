<script lang="ts">
  import { onMount } from 'svelte';
  import { player } from '../stores/player.svelte';

  const dw = $derived(player.addons.drainwave);
  const isPersona = $derived(player.skin.startsWith('persona'));
  const isLight = $derived(player.skin.endsWith('light'));
  const wantAppBg = $derived((dw.enabled && dw.appBg) || player.airTheme === 'adaptive' || player.airTheme === 'classic');
  const hasAppBg = $derived(!!(wantAppBg && player.currentTrack?.cover_url));

  let glCanvas: HTMLCanvasElement;
  let partCanvas: HTMLCanvasElement;
  let coverCanvas: HTMLCanvasElement | undefined = $state();
  let coverWrapEl: HTMLDivElement | undefined = $state();
  let shockwaveEl: HTMLDivElement | undefined = $state();
  let edgeFlashEl: HTMLDivElement | undefined = $state();
  let noiseBgUrl = $state('');

  // Pre-bake blurred cover once per track/setting change -> 0ms blur cost per frame!
  $effect(() => {
    const url = player.currentTrack?.cover_url;
    const enabled = (dw.enabled && dw.appBg) || player.airTheme === 'adaptive' || player.airTheme === 'classic';
    const blurVal = dw.bgBlur ?? 15;
    const satVal = (dw.bgSaturate ?? 150) / 100;
    const briVal = (dw.bgBrightness ?? 25) / 100;
    const cv = coverCanvas;
    if (!enabled || !url || !cv) return;

    let cancelled = false;
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (cancelled) return;
      const w = 480;
      const h = 270;
      if (cv.width !== w || cv.height !== h) {
        cv.width = w;
        cv.height = h;
      }
      const ctx = cv.getContext('2d', { alpha: false });
      if (!ctx) return;
      const sc = Math.max(w / img.width, h / img.height) * 1.12;
      const dwImg = img.width * sc;
      const dh = img.height * sc;
      const scaledBlur = Math.max(0, (blurVal / Math.max(1, window.innerWidth)) * w);
      ctx.filter = `blur(${scaledBlur.toFixed(1)}px) saturate(${satVal.toFixed(2)}) brightness(${briVal.toFixed(2)})`;
      ctx.drawImage(img, (w - dwImg) / 2, (h - dh) / 2, dwImg, dh);
      ctx.filter = 'none';
    };
    img.src = url;
    return () => {
      cancelled = true;
    };
  });

  onMount(() => {
    try {
      const nc = document.createElement('canvas');
      nc.width = 64;
      nc.height = 64;
      const nctx = nc.getContext('2d');
      if (nctx) {
        const imgData = nctx.createImageData(64, 64);
        const d = imgData.data;
        for (let i = 0; i < d.length; i += 4) {
          const v = (Math.random() * 255) | 0;
          d[i] = v;
          d[i + 1] = v;
          d[i + 2] = v;
          d[i + 3] = 28;
        }
        nctx.putImageData(imgData, 0, 0);
        noiseBgUrl = nc.toDataURL('image/png');
      }
    } catch {}
    let targetPx = 0;
    let targetPy = 0;
    let curPx = 0;
    let curPy = 0;
    let lastCoverT = '';
    let tiltEl: HTMLElement | null = null;

    const untilt = () => {
      if (tiltEl) {
        tiltEl.style.transform = '';
        tiltEl.style.transition = '';
        tiltEl = null;
      }
    };

    const onMove = (e: MouseEvent) => {
      if (dw.enabled && dw.parallax && !player.fullscreenOpen && !player.stageOpen) {
        const amt = ((dw.parallaxAmt ?? 100) / 100) * -22;
        targetPx = (e.clientX / window.innerWidth - 0.5) * amt;
        targetPy = (e.clientY / window.innerHeight - 0.5) * amt;
      } else {
        targetPx = 0;
        targetPy = 0;
      }

      if (dw.enabled && dw.cover3d && !player.fullscreenOpen && !player.stageOpen) {
        const hit = (e.target as HTMLElement | null)?.closest('[data-cover-tilt]') as HTMLElement | null;
        if (hit !== tiltEl) untilt();
        if (hit) {
          tiltEl = hit;
          const r = hit.getBoundingClientRect();
          const nx = (e.clientX - r.left) / Math.max(1, r.width) - 0.5;
          const ny = (e.clientY - r.top) / Math.max(1, r.height) - 0.5;
          const a = dw.cover3dAmt ?? 12;
          hit.style.transition = 'transform 0.12s ease-out';
          hit.style.transform = `perspective(700px) rotateX(${(-ny * a).toFixed(2)}deg) rotateY(${(nx * a).toFixed(2)}deg) scale(1.03)`;
        }
      } else {
        untilt();
      }
    };
    window.addEventListener('mousemove', onMove, { passive: true });
    window.addEventListener('mouseleave', untilt, { passive: true });

    const gl = glCanvas.getContext('webgl2', { alpha: false, antialias: false });
    if (!gl) return;
    let isIntelGpu = false;
    try {
      const dbg = gl.getExtension('WEBGL_debug_renderer_info');
      if (dbg) {
        const rend = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || '');
        isIntelGpu = /intel|arc|uhd|iris/i.test(rend);
      }
    } catch {}

    const vsSrc = `#version 300 es
      in vec2 a_pos;
      out vec2 v_uv;
      void main() {
        v_uv = a_pos * 0.5 + 0.5;
        gl_Position = vec4(a_pos, 0.0, 1.0);
      }
    `;

    const fsSrc = `#version 300 es
      precision mediump float;
      in vec2 v_uv;
      out vec4 fragColor;
      uniform float u_time;
      uniform float u_bass;
      uniform vec3 u_colA;
      uniform vec3 u_colB;
      uniform vec3 u_colC;

      void main() {
        vec2 uv = v_uv;
        float t = u_time * 0.22;
        vec2 p1 = vec2(0.25 + 0.18 * sin(t * 1.1), 0.72 + 0.16 * cos(t * 0.9));
        vec2 p2 = vec2(0.76 + 0.16 * cos(t * 0.8), 0.26 + 0.18 * sin(t * 1.2));
        vec2 p3 = vec2(0.5 + 0.22 * sin(t * 0.6 + 2.0), 0.5 + 0.22 * cos(t * 0.7));

        float d1 = exp(-3.4 * distance(uv, p1));
        float d2 = exp(-3.2 * distance(uv, p2));
        float d3 = exp(-3.8 * distance(uv, p3));

        vec3 base = vec3(0.035, 0.035, 0.055);
        vec3 col = base
          + u_colA * d1 * (0.42 + u_bass * 0.35)
          + u_colB * d2 * (0.38 + u_bass * 0.25)
          + u_colC * d3 * (0.28 + u_bass * 0.22);

        float vig = smoothstep(1.15, 0.25, distance(uv, vec2(0.5)));
        col *= mix(0.65, 1.0, vig);
        fragColor = vec4(col, 1.0);
      }
    `;

    const compile = (type: number, src: string) => {
      const sh = gl.createShader(type)!;
      gl.shaderSource(sh, src);
      gl.compileShader(sh);
      return sh;
    };

    const prog = gl.createProgram()!;
    gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
    gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
    gl.linkProgram(prog);
    gl.useProgram(prog);

    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

    const loc = gl.getAttribLocation(prog, 'a_pos');
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    const uTime = gl.getUniformLocation(prog, 'u_time');
    const uBass = gl.getUniformLocation(prog, 'u_bass');
    const uColA = gl.getUniformLocation(prog, 'u_colA');
    const uColB = gl.getUniformLocation(prog, 'u_colB');
    const uColC = gl.getUniformLocation(prog, 'u_colC');

    const pCtx = partCanvas.getContext('2d');
    const particles = Array.from({ length: 42 }, () => ({
      x: Math.random(),
      y: Math.random(),
      vx: (Math.random() - 0.5) * 0.0005,
      vy: -0.0002 - Math.random() * 0.0006,
      r: 1 + Math.random() * 2.2,
      alpha: 0.2 + Math.random() * 0.5,
    }));

    const resize = () => {
      const eco = dw.perfProfile === 'eco' || isIntelGpu;
      const scale = eco ? 0.16 : 0.24;
      const maxW = isIntelGpu ? 240 : 320;
      const maxH = isIntelGpu ? 135 : 180;
      glCanvas.width = Math.min(maxW, Math.max(120, Math.floor(window.innerWidth * scale)));
      glCanvas.height = Math.min(maxH, Math.max(68, Math.floor(window.innerHeight * scale)));
      gl.viewport(0, 0, glCanvas.width, glCanvas.height);
      const wantPartBuf = dw.enabled && dw.particles && dw.perfProfile !== 'eco' && !isPersona && !isLight;
      if (wantPartBuf) {
        const pMaxW = isIntelGpu ? 480 : 640;
        const pMaxH = isIntelGpu ? 270 : 360;
        partCanvas.width = Math.min(pMaxW, Math.max(160, Math.floor(window.innerWidth * (isIntelGpu ? 0.35 : 0.5))));
        partCanvas.height = Math.min(pMaxH, Math.max(90, Math.floor(window.innerHeight * (isIntelGpu ? 0.35 : 0.5))));
      } else {
        partCanvas.width = 1;
        partCanvas.height = 1;
      }
    };
    resize();
    window.addEventListener('resize', resize);

    let raf = 0;
    let smoothBass = 0;
    let lastDraw = 0;
    let lastIdleColorKey = '';
    let particlesWasDrawn = false;
    const start = performance.now();

    const frame = (now: number) => {
      raf = 0;
      if (document.hidden) return;
      raf = requestAnimationFrame(frame);
      if (player.fullscreenOpen || player.stageOpen) return;

      const enabled = dw.enabled;
      const focused = typeof document !== 'undefined' && document.hasFocus();
      if (!focused) return;

      const idleLow = !player.isPlaying && smoothBass < 0.004 && Math.abs(targetPx - curPx) < 0.1;
      const c = player.colors;
      const colorKey = `${c.a[0]},${c.a[1]},${c.a[2]}|${c.b[0]},${c.b[1]},${c.b[2]}|${c.c[0]},${c.c[1]},${c.c[2]}|${enabled}|${isPersona}|${isLight}`;
      if (idleLow && colorKey === lastIdleColorKey) {
        return;
      }

      const lim = dw.fpsLimit ?? 'native';
      let minStep =
        lim === '30' ? 32.0
        : lim === '60' ? 15.8
        : lim === '120' ? 7.8
        : lim === '144' ? 6.4
        : 41.0;
      if (!player.isPlaying || idleLow) {
        minStep = Math.max(minStep, 66.0);
      }
      if (minStep > 0 && now - lastDraw < minStep) return;
      const dt = Math.min(0.1, (now - (lastDraw || now)) / 1000 || 0.016);
      lastDraw = now;

      const targetBass = player.isPlaying ? player.telemetry.bass : 0;
      const bassAlpha = 1 - Math.exp(-dt * 12);
      smoothBass += (targetBass - smoothBass) * bassAlpha;

      if (enabled && !isPersona && !isLight) {
        const t = (now - start) / 1000;
        gl.uniform1f(uTime, t);
        gl.uniform1f(uBass, smoothBass);
        gl.uniform3f(uColA, c.a[0] / 255, c.a[1] / 255, c.a[2] / 255);
        gl.uniform3f(uColB, c.b[0] / 255, c.b[1] / 255, c.b[2] / 255);
        gl.uniform3f(uColC, c.c[0] / 255, c.c[1] / 255, c.c[2] / 255);
        gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      }
      if (idleLow) {
        lastIdleColorKey = colorKey;
      } else {
        lastIdleColorKey = '';
      }

      if (coverWrapEl && wantAppBg) {
        const panAlpha = 1 - Math.exp(-dt * 8);
        curPx += (targetPx - curPx) * panAlpha;
        curPy += (targetPy - curPy) * panAlpha;
        const sc = 1.1 + (dw.bgPulse && player.isPlaying ? smoothBass * 0.05 : 0);
        const tr = `translate3d(${curPx.toFixed(2)}px, ${curPy.toFixed(2)}px, 0) scale(${sc.toFixed(4)})`;
        if (tr !== lastCoverT) {
          lastCoverT = tr;
          coverWrapEl.style.transform = tr;
        }
      }

      const wantParticles = !!(pCtx && enabled && dw.particles && dw.perfProfile !== 'eco' && player.isPlaying && !isPersona && !isLight);
      if (wantParticles && pCtx) {
        const pMaxW = isIntelGpu ? 480 : 640;
        const pMaxH = isIntelGpu ? 270 : 360;
        const pw = Math.min(pMaxW, Math.max(160, Math.floor(window.innerWidth * (isIntelGpu ? 0.35 : 0.5))));
        const ph = Math.min(pMaxH, Math.max(90, Math.floor(window.innerHeight * (isIntelGpu ? 0.35 : 0.5))));
        if (partCanvas.width !== pw || partCanvas.height !== ph) {
          partCanvas.width = pw;
          partCanvas.height = ph;
        }
        particlesWasDrawn = true;
        const w = partCanvas.width;
        const h = partCanvas.height;
        pCtx.clearRect(0, 0, w, h);
        const spd = (dw.particleSpeed ?? 100) / 100;
        const sz = (dw.particleSize ?? 100) / 100;
        const op = (dw.particleOpacity ?? 80) / 100;
        const boost = (1 + smoothBass * 2.2) * spd;
        const col = player.colors.b;
        pCtx.fillStyle = `rgba(${col[0]}, ${col[1]}, ${col[2]}, ${0.65 * op})`;
        const maxCount = isIntelGpu ? 18 : particles.length;
        const count = Math.min(maxCount, Math.max(5, Math.round((dw.particleDensity ?? 50) * 0.8)));
        for (let idx = 0; idx < count; idx++) {
          const p = particles[idx];
          p.x += p.vx * boost;
          p.y += p.vy * boost;
          if (p.y < -0.02) {
            p.y = 1.02;
            p.x = Math.random();
          }
          if (p.x < 0) p.x = 1;
          if (p.x > 1) p.x = 0;
          pCtx.globalAlpha = p.alpha * (0.4 + smoothBass * 0.6) * op;
          pCtx.beginPath();
          const rad = p.r * sz * (dw.pBassSize ? 1 + smoothBass * 0.8 : 1);
          pCtx.arc(p.x * w, p.y * h, rad, 0, Math.PI * 2);
          pCtx.fill();
        }
      } else if (particlesWasDrawn && pCtx) {
        pCtx.clearRect(0, 0, partCanvas.width, partCanvas.height);
        partCanvas.width = 1;
        partCanvas.height = 1;
        particlesWasDrawn = false;
      }

      const imp = player.isPlaying ? player.telemetry.beat_impulse : 0;
      if (shockwaveEl) {
        const showSw = enabled && dw.shockwaves && imp > 0.32;
        shockwaveEl.style.opacity = showSw ? String(Math.min(0.65, imp).toFixed(2)) : '0';
        if (showSw) {
          shockwaveEl.style.transform = `translate(-50%, -50%) scale(${(0.6 + imp * 1.1).toFixed(3)})`;
        }
      }
      if (edgeFlashEl) {
        const showEf = enabled && dw.edgeFlash && imp > 0.25;
        edgeFlashEl.style.opacity = showEf ? String(Math.min(0.85, imp * 1.1).toFixed(2)) : '0';
      }
    };
    const onVisibility = () => {
      if (!document.hidden && !raf) {
        raf = requestAnimationFrame(frame);
      }
    };
    document.addEventListener('visibilitychange', onVisibility);
    raf = requestAnimationFrame(frame);

    return () => {
      cancelAnimationFrame(raf);
      document.removeEventListener('visibilitychange', onVisibility);
      window.removeEventListener('resize', resize);
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseleave', untilt);
    };
  });
</script>

<canvas bind:this={glCanvas} class="bg-canvas" class:hidden={!dw.enabled || isPersona || isLight}></canvas>

{#if hasAppBg && !isPersona && !isLight}
  <div bind:this={coverWrapEl} class="cover-backdrop-wrap">
    <canvas bind:this={coverCanvas} class="cover-backdrop-canvas"></canvas>
  </div>
{/if}

{#if isPersona}
  <div id="p5-decor" aria-hidden="true">
    <div class="p5-halftone"></div>
    <div class="p5-slash s1"></div>
    <div class="p5-slash s2"></div>
    <div class="p5-slash s3"></div>
    <svg class="p5-ink-art" viewBox="0 0 1600 900" preserveAspectRatio="xMidYMid slice">
      <polygon class="ink-shard a" points="-40,140 520,25 410,205 -40,295" />
      <polygon class="ink-shard b" points="1640,560 1050,695 1170,920 1640,860" />
      <polygon class="ink-star" points="1450,82 1468,132 1520,132 1478,164 1494,214 1450,183 1406,214 1422,164 1380,132 1432,132" />
    </svg>
  </div>
{/if}

{#if dw.enabled && dw.aura && !isPersona}
  <div class="dw-aura" style="opacity: {(player.isPlaying ? 0.25 + player.telemetry.bass * 0.55 : 0.22) * (isLight ? 0.28 : 1)};"></div>
{/if}
{#if dw.enabled && (dw.noise ?? 15) > 0 && !isPersona && noiseBgUrl}
  <div
    class="dw-noise"
    style="opacity: {(dw.noise ?? 15) / 100}; background-image: url('{noiseBgUrl}');"
  ></div>
{/if}
<canvas bind:this={partCanvas} class="part-canvas"></canvas>

<div bind:this={shockwaveEl} class="shockwave-ring"></div>
<div bind:this={edgeFlashEl} class="edge-flash"></div>

<style>
  .bg-canvas,
  .part-canvas,
  .edge-flash,
  #p5-decor {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    pointer-events: none;
  }

  .bg-canvas {
    z-index: 0;
    transition: opacity 0.4s ease;
  }

  .bg-canvas.hidden {
    opacity: 0;
  }

  .part-canvas {
    z-index: 1;
  }

  .cover-backdrop-wrap {
    position: fixed;
    inset: -32px;
    z-index: 0;
    opacity: 0.78;
    pointer-events: none;
    will-change: transform;
  }

  .cover-backdrop-canvas {
    width: 100%;
    height: 100%;
    display: block;
  }

  .dw-aura {
    position: fixed;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background:
      radial-gradient(60% 55% at 12% 108%, rgba(var(--dw-a), 0.85), transparent 70%),
      radial-gradient(55% 50% at 92% -8%, rgba(var(--dw-b), 0.75), transparent 70%);
    transition: opacity 0.12s linear;
  }

  .dw-noise {
    position: fixed;
    inset: 0;
    z-index: 2;
    pointer-events: none;
    mix-blend-mode: overlay;
    background-repeat: repeat;
    background-size: 64px 64px;
  }

  .shockwave-ring {
    position: fixed;
    left: 50%;
    top: 50%;
    width: 62vmin;
    height: 62vmin;
    border-radius: 50%;
    border: 2px solid rgba(var(--dw-b), 0.55);
    box-shadow: 0 0 42px rgba(var(--dw-a), 0.45);
    z-index: 2;
    opacity: 0;
    pointer-events: none;
    transition: transform 0.09s ease-out, opacity 0.1s linear;
  }

  .edge-flash {
    z-index: 90;
    opacity: 0;
    box-shadow:
      inset 0 0 110px 18px rgba(var(--dw-a), 0.7),
      inset 0 0 36px 4px rgba(var(--dw-b), 0.55);
    transition: opacity 0.08s linear;
  }

  #p5-decor {
    z-index: 1;
    overflow: hidden;
  }

  .p5-halftone {
    position: absolute;
    inset: 0;
    background-image: radial-gradient(currentColor 1.4px, transparent 1.5px);
    background-size: 12px 12px;
  }
  :global(html[data-mode='dark']) .p5-halftone { color: #00d4ff; opacity: 0.09; }
  :global(html[data-mode='light']) .p5-halftone { color: #243bff; opacity: 0.1; }

  .p5-ink-art { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0.9; }
  :global(html[data-mode='dark']) .ink-shard.a { fill: #151828; stroke: #00d4ff; stroke-width: 3; }
  :global(html[data-mode='dark']) .ink-shard.b { fill: #19101f; stroke: #ff1e56; stroke-width: 3; }
  :global(html[data-mode='dark']) .ink-star { fill: #00d4ff; stroke: #0b0c12; stroke-width: 5; opacity: 0.85; }
  :global(html[data-mode='light']) .ink-shard.a { fill: #e3dbca; stroke: #243bff; stroke-width: 3; }
  :global(html[data-mode='light']) .ink-shard.b { fill: #12131a; stroke: #ff244c; stroke-width: 4; }
  :global(html[data-mode='light']) .ink-star { fill: #ff244c; stroke: #f1ece1; stroke-width: 4; }

  .p5-slash { position: absolute; transform: rotate(-13deg); }
  :global(html[data-mode='dark']) .p5-slash { opacity: 0.45; }
  :global(html[data-mode='light']) .p5-slash { opacity: 0.18; }
  :global(html[data-mode='dark']) .p5-slash.s1 { width: 145vw; height: 22vh; top: -10vh; left: -20vw; background: linear-gradient(90deg, #171c36, #0d0f1a); border-bottom: 4px solid #00d4ff; }
  :global(html[data-mode='dark']) .p5-slash.s2 { width: 145vw; height: 18vh; bottom: -9vh; left: -12vw; background: #140c18; border-top: 4px solid #ff1e56; }
  :global(html[data-mode='dark']) .p5-slash.s3 { width: 140vw; height: 10px; top: 44vh; left: -15vw; background: rgba(59, 75, 255, 0.22); transform: rotate(-5deg); }
  :global(html[data-mode='light']) .p5-slash.s1 { width: 145vw; height: 18vh; top: -10vh; left: -20vw; background: #243bff; border-bottom: 5px solid #12131a; }
  :global(html[data-mode='light']) .p5-slash.s2 { width: 145vw; height: 15vh; bottom: -9vh; left: -12vw; background: #12131a; border-top: 4px solid #ff244c; }
  :global(html[data-mode='light']) .p5-slash.s3 { width: 140vw; height: 10px; top: 46vh; left: -15vw; background: rgba(36, 59, 255, 0.12); transform: rotate(-5deg); }
</style>
