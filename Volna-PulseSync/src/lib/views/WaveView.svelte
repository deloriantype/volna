<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Pause, RefreshCw, LogIn, Flame, Disc } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, formatTime, type Track, type LandingData } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';
  import spinSoundUrl from '../assets/yakubovich-spin.mp3?url';

  const moods = [
    { id: 'default', label: 'Моя волна' },
    { id: 'energetic', label: 'Бодрая' },
    { id: 'calm', label: 'Спокойная' },
    { id: 'happy', label: 'Весёлая' },
    { id: 'sad', label: 'Грустная' },
  ] as const;

  let activeMood = $state<string>('default');
  let mixSc = $state<boolean>(true);
  let waveTracks = $state<Track[]>([]);
  let recentTracks = $state<Track[]>([]);
  let landing = $state<LandingData | null>(null);
  let loading = $state(false);
  let error = $state('');
  let waveCanvas: HTMLCanvasElement | undefined = $state();
  let yakubovichSpinning = $state(false);
  let spinAudio: HTMLAudioElement | null = null;
  let spinTimer: ReturnType<typeof setTimeout> | null = null;
  let lastWaveFrame = 0;

  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);
  const dw = $derived(player.addons.drainwave);
  const yakubovich = $derived(player.addons.yakubovich);
  const oldHome = $derived(player.addons.ym_old_home);
  const hideVibeWheel = $derived(player.addons.hide_vibe_wheel);
  const tweakedDesign = $derived(player.addons.tweaked_ym_design);
  const moodSelectorVisible = $derived(
    !hideVibeWheel.enabled || !hideVibeWheel.hideByDefault || !!hideVibeWheel.showMoods
  );
  const hideOldHomeAnimation = $derived(oldHome.enabled && oldHome.hideVibeAnimation);
  const oldHomeCanvasFilter = $derived(
    oldHome.enabled
      ? `blur(${Number(oldHome.canvasBlur) || 0}px) saturate(${Number(oldHome.canvasSaturate) || 0}) contrast(${Number(oldHome.canvasContrast) || 0}) brightness(${Number(oldHome.canvasBrightness) || 0})`
      : 'none'
  );
  const oldHomeCanvasScale = $derived(
    oldHome.enabled ? Math.min(2, Math.max(0.5, Number(oldHome.canvasScale) / 100 || 1.2)) : 1
  );
  const hideVibeAnim = $derived(!!(dw.enabled && dw.vibeAnim === 'hide'));

  const stackCovers = $derived.by(() => {
    const q = player.queue.length ? player.queue : waveTracks;
    const cur = player.currentTrack;
    const idx = cur ? q.findIndex((t) => t.id === cur.id) : -1;
    const t1 = cur ?? q[0] ?? null;
    const t2 = q.length ? q[(Math.max(0, idx) + 1) % q.length] : null;
    const t3 = q.length ? q[(Math.max(0, idx) + 2) % q.length] : null;
    return { t1, t2, t3 };
  });

  async function loadWave(autoPlay = false, mood = activeMood, mix = mixSc) {
    activeMood = mood;
    mixSc = mix;
    loading = true;
    error = '';
    try {
      waveTracks = await invoke<Track[]>('get_wave_tracks', { mood, mixSoundcloud: mix });
      if (autoPlay && waveTracks.length > 0) {
        await player.playTrack(waveTracks[0], waveTracks, 0);
      }
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function spinYakubovich() {
    if (yakubovichSpinning || loading) return;
    if (!waveTracks.length) await loadWave(false);
    const pool = waveTracks;
    const candidates = pool.filter(
      (t) => t.id !== player.currentTrack?.id || t.source !== player.currentTrack?.source
    );
    const choices = candidates.length ? candidates : pool;
    if (!choices.length) {
      player.showToast('Сначала загрузи треки Моей волны');
      return;
    }

    const selectedTrack = choices[Math.floor(Math.random() * choices.length)];
    const chosen = pool.findIndex((t) => t.id === selectedTrack.id && t.source === selectedTrack.source);
    yakubovichSpinning = true;
    if (player.isPlaying) await player.togglePlay();

    const finish = () => {
      if (spinTimer) clearTimeout(spinTimer);
      spinTimer = null;
      spinAudio?.pause();
      spinAudio = null;
      yakubovichSpinning = false;
      player.playTrack(selectedTrack, pool, chosen);
    };

    const fallbackMs = Math.max(1, Math.min(15, Number(yakubovich.spinDuration) || 5)) * 1000;
    spinTimer = setTimeout(finish, fallbackMs);
    if (yakubovich.playMusic) {
      const audio = new Audio(spinSoundUrl);
      spinAudio = audio;
      audio.addEventListener('ended', finish, { once: true });
      audio.addEventListener(
        'loadedmetadata',
        () => {
          if (spinAudio !== audio || !Number.isFinite(audio.duration) || audio.duration <= 0) return;
          if (spinTimer) clearTimeout(spinTimer);
          spinTimer = setTimeout(finish, Math.min(15, audio.duration) * 1000);
        },
        { once: true }
      );
      audio.play().catch(() => {});
    }
  }

  async function loadHomeData() {
    invoke<Track[]>('get_recent_tracks')
      .then((r) => (recentTracks = r))
      .catch(() => {});

    if (player.settings?.yandex_token) {
      invoke<LandingData>('get_landing')
        .then((l) => (landing = l))
        .catch(() => {});
    }
  }

  $effect(() => {
    if (player.settings) {
      mixSc = player.settings.wave_mix_soundcloud ?? true;
    }
    loadHomeData();
    if (player.settings?.yandex_token && waveTracks.length === 0 && !loading) {
      loadWave(false);
    }
  });

  onMount(() => {
    let raf = 0;
    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      if (document.hidden || player.fullscreenOpen || player.stageOpen || hideVibeAnim || hideOldHomeAnimation || (dw.enabled && dw.animationDrawing === false)) return;
      const fps = Math.max(1, Number(dw.fpsLimit) || 60);
      if (now - lastWaveFrame < 1000 / fps) return;
      lastWaveFrame = now;
      if (waveCanvas) {
        const rect = waveCanvas.getBoundingClientRect();
        const quality = dw.waveResolution === 'low' ? 0.5 : dw.waveResolution === 'high' ? 1.5 : 1;
        const pixelRatio = Math.min(window.devicePixelRatio || 1, 2) * quality;
        const width = Math.floor(rect.width * pixelRatio);
        const height = Math.floor(rect.height * pixelRatio);
        if (rect.width > 0 && (waveCanvas.width !== width || waveCanvas.height !== height)) {
          waveCanvas.width = width;
          waveCanvas.height = height;
        }
        const ctx = waveCanvas.getContext('2d');
        if (ctx && waveCanvas.width > 0) {
          const ww = waveCanvas.width;
          const wh = waveCanvas.height;
          const t = now / 1000;
          const q = player.isPlaying ? player.telemetry.bass : 0.08;
          ctx.clearRect(0, 0, ww, wh);

          if (player.skin.startsWith('persona')) {
            const spec = player.telemetry.spectrum;
            const n = 26;
            const bw = (ww * 0.55) / n;
            for (let i = 0; i < n; i++) {
              const v = player.isPlaying ? (spec[i % spec.length] || 0.15) : 0.12 + 0.05 * Math.sin(t * 2 + i);
              const bh = 12 + v * wh * 0.48;
              const x = ww * 0.44 + i * bw;
              ctx.save();
              ctx.translate(x, wh);
              ctx.transform(1, 0, -0.22, 1, 0, 0);
              ctx.fillStyle = i % 3 === 0 ? 'rgba(0,212,255,0.28)' : 'rgba(255,30,86,0.26)';
              ctx.fillRect(0, -bh, bw * 0.68, bh);
              ctx.restore();
            }
          } else {
            const cols =
              dw.enabled && dw.vibeAnim === 'default'
                ? [[255, 204, 0], [255, 110, 0], [255, 60, 110]]
                : [player.colors.b, player.colors.a, player.colors.c];

            cols.forEach((col, li) => {
              ctx.beginPath();
              const amp = (15 + li * 7) * (0.45 + q * 1.15);
              const freq = 0.0065 + li * 0.0022;
              const baseY = wh * (0.58 + li * 0.1);
              ctx.moveTo(0, wh);
              for (let x = 0; x <= ww; x += 10) {
                const y =
                  baseY +
                  Math.sin(x * freq + t * (1.5 + li * 0.45) + li * 1.7) * amp +
                  Math.cos(x * freq * 2.1 - t * 2.1) * (amp * 0.35);
                ctx.lineTo(x, y);
              }
              ctx.lineTo(ww, wh);
              ctx.closePath();
              const g = ctx.createLinearGradient(0, baseY - amp, 0, wh);
              g.addColorStop(0, `rgba(${col[0]},${col[1]},${col[2]},0.32)`);
              g.addColorStop(1, 'rgba(0,0,0,0)');
              ctx.fillStyle = g;
              ctx.fill();
            });
          }
        }
      }
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  });

  function launchNextFromStack() {
    if (player.queue.length > 1) {
      player.next();
    } else if (waveTracks.length > 0) {
      player.playTrack(waveTracks[0], waveTracks, 0);
    } else {
      loadWave(true);
    }
  }
</script>

<div
  class="wave-view"
  class:classic-home={oldHome.enabled && oldHome.newHomeUiVariant === 'old'}
  class:alt-home={oldHome.enabled && oldHome.newHomeUiVariant === 'customWaveWheel'}
  class:tweaked-home={tweakedDesign.enabled}
  class:blur-tweaked-controls={tweakedDesign.enabled && tweakedDesign.blurButtons}
  class:hide-wave-meta={tweakedDesign.enabled && tweakedDesign.hideWaveMetadata}
  class:desaturate-artwork={tweakedDesign.enabled && tweakedDesign.desaturateArtwork}
>
  <section class="hero VibeBlock_">
    {#if !oldHome.enabled || !oldHome.hideVibeAnimation}
      <canvas
        bind:this={waveCanvas}
        data-test-id="VIBE_ANIMATION"
        class="wave-canvas VibeBlock_vibeAnimation"
        aria-hidden="true"
        style="filter: {oldHomeCanvasFilter}; transform: scale({oldHomeCanvasScale});"
      ></canvas>
    {/if}
    {#if stackCovers.t1?.cover_url}
      <div class="hero-bg">
        <img src={stackCovers.t1.cover_url} alt="" />
      </div>
    {/if}

    <div class="hero-text">
      <div class="hero-top-meta">
        <div class="hero-kicker">✦ ПЕРСОНАЛЬНЫЙ ПОТОК</div>
        <span class="hero-live">
          <i class="live-dot"></i>
          LIVE FFT {player.isPlaying ? `· ${Math.round(bass * 100)}% BASS` : ''}
        </span>
      </div>

      <h1 class="hero-h1">Моя волна</h1>
      <p class="hero-sub">Бесконечный поток ЯМ + SoundCloud, который дышит в такт твоему басу</p>

      {#if moodSelectorVisible}
        <div class="seg">
          {#each moods as m}
            <button
              class="seg-btn"
              class:active={activeMood === m.id}
              onclick={() => loadWave(false, m.id)}
            >
              {m.label}
            </button>
          {/each}
          <button
            class="seg-btn sc-mix"
            class:active={mixSc}
            onclick={() => {
              const next = !mixSc;
              if (player.settings) {
                player.saveSettings({ ...player.settings, wave_mix_soundcloud: next });
              }
              loadWave(false, activeMood, next);
            }}
          >
            + SC микс
          </button>
        </div>
      {/if}

      {#if hideVibeWheel.enabled && hideVibeWheel.hideByDefault}
        <button
          class="mood-toggle"
          onclick={() => player.updateAddon('hide_vibe_wheel', { showMoods: !hideVibeWheel.showMoods })}
        >
          {hideVibeWheel.showMoods ? 'Скрыть варианты' : 'Настроить волну'}
        </button>
      {/if}

      <div class="hero-actions">
        <button
          class="cta"
          onclick={() => (player.isPlaying ? player.togglePlay() : loadWave(true))}
          disabled={loading}
        >
          {#if player.isPlaying}
            <Pause size={16} fill="currentColor" />
            <span>Пауза</span>
          {:else}
            <Play size={16} fill="currentColor" />
            <span>{loading ? 'Загрузка...' : 'Слушать волну'}</span>
          {/if}
        </button>

        <button class="ghost-circle" onclick={() => loadWave(false)} title="Перемешать поток">
          <RefreshCw size={16} />
        </button>

        {#if yakubovich.enabled}
          <button
            class="ghost-circle yakubovich-button"
            class:spin-active={yakubovichSpinning}
            onclick={spinYakubovich}
            title="Барабан Якубовича — выбрать случайный трек волны"
            disabled={loading || !player.settings?.yandex_token}
          >
            <Disc size={16} />
          </button>
        {/if}

        {#if stackCovers.t2}
          <span class="hero-hint">Далее: {stackCovers.t2.title} — {stackCovers.t2.artists.map((a) => a.name).join(', ')}</span>
        {/if}
      </div>
    </div>

    {#if stackCovers.t1}
      <button
        class="hero-stack"
        data-cover-tilt
        style="transform: scale({1 + bass * 0.045});"
        onclick={launchNextFromStack}
        title="Кликни, чтобы переключить на следующий трек волны"
      >
        {#if stackCovers.t3?.cover_url}
          <div class="stack-card sc3"><img src={stackCovers.t3.cover_url} alt="" /></div>
        {/if}
        {#if stackCovers.t2?.cover_url}
          <div class="stack-card sc2"><img src={stackCovers.t2.cover_url} alt="" /></div>
        {/if}
        <div class="stack-card sc1">
          {#if stackCovers.t1.cover_url}
            <img src={stackCovers.t1.cover_url} alt={stackCovers.t1.title} />
          {/if}
          <span class="stack-play"><Play size={16} fill="currentColor" style="margin-left:2px" /></span>
        </div>
        <div class="stack-badge">ON AIR</div>
      </button>
    {/if}
  </section>

  {#if !player.settings?.yandex_token}
    <div class="notice liquid-glass">
      <div>
        <b>Войди в Яндекс Музыку</b>
        <div style="font-size:12px; opacity:.65; margin-top:2px">Откроется официальное окно Яндекс ID — токен подхватится сам</div>
      </div>
      <button class="open-set-btn" onclick={() => player.loginYandex()}>
        <LogIn size={14} /> Войти через Яндекс ID
      </button>
    </div>
  {:else if error}
    <div class="notice liquid-glass">
      <p>{error}</p>
    </div>
  {/if}

  {#if loading && waveTracks.length === 0}
    <section class="section wave-skeleton" aria-label="Загружаем персональную волну" aria-busy="true">
      <div class="sec-head"><h2>Подбираем треки для вас</h2></div>
      <div class="list">
        {#each Array(5) as _}
          <div class="skeleton-track"><span></span><i></i><i></i></div>
        {/each}
      </div>
    </section>
  {/if}

  {#if recentTracks.length > 0}
    <section class="section">
      <div class="sec-head">
        <h2>Недавно слушали</h2>
      </div>
      <div class="h-scroll">
        {#each recentTracks.slice(0, 12) as t, i}
          <button class="sq-card recent" onclick={() => player.playTrack(t, recentTracks, i)}>
            <div class="sq-cov">
              {#if t.cover_url}
                <img src={t.cover_url} alt={t.title} loading="lazy" />
              {:else}
                <div class="sq-empty">♪</div>
              {/if}
              <div class="sq-play"><Play size={18} fill="currentColor" /></div>
            </div>
            <div class="sq-title">{t.title}</div>
            <div class="sq-sub">{t.artists.map((a) => a.name).join(', ')}</div>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if landing && landing.personal_playlists.length > 0}
    <section class="section">
      <div class="sec-head">
        <h2>Для вас</h2>
        <span class="sec-sub">Персональные подборки</span>
      </div>
      <div class="h-scroll">
        {#each landing.personal_playlists as pl}
          <button class="sq-card" onclick={() => player.openPlaylist(pl)}>
            <div class="sq-cov">
              {#if pl.cover_url}
                <img src={pl.cover_url} alt={pl.title} loading="lazy" />
              {:else}
                <div class="sq-empty">♫</div>
              {/if}
              <div class="sq-play"><Play size={18} fill="currentColor" /></div>
            </div>
            <div class="sq-title">{pl.title}</div>
            <div class="sq-sub">{pl.track_count} треков</div>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if landing && landing.new_releases.length > 0}
    <section class="section">
      <div class="sec-head">
        <h2><Disc size={18} /> Новые релизы</h2>
        <span class="sec-sub">Клик открывает альбом</span>
      </div>
      <div class="h-scroll">
        {#each landing.new_releases.slice(0, 12) as al}
          <button class="sq-card" onclick={() => player.openAlbum(al.id)}>
            <div class="sq-cov">
              {#if al.cover_url}
                <img src={al.cover_url} alt={al.title} loading="lazy" />
              {:else}
                <div class="sq-empty">♪</div>
              {/if}
              <div class="sq-play"><Play size={18} fill="currentColor" /></div>
            </div>
            <div class="sq-title">{al.title}</div>
            <div class="sq-sub">{al.artist_name ?? (al.year ? String(al.year) : '')}</div>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if landing && landing.chart_tracks.length > 0}
    <section class="section">
      <div class="sec-head">
        <h2><Flame size={18} /> Чарт Яндекс Музыки</h2>
      </div>
      <div class="chart-grid">
        {#each landing.chart_tracks.slice(0, 10) as track, i}
          <button
            class="chart-row"
            class:active={player.currentTrack?.id === track.id}
            onclick={() => player.playTrack(track, landing?.chart_tracks ?? [], i)}
          >
            <span class="chart-pos">{i + 1}</span>
            <div class="chart-cov">
              {#if track.cover_url}
                <img src={track.cover_url} alt={track.title} loading="lazy" />
              {:else}
                <span>♪</span>
              {/if}
            </div>
            <div class="chart-meta">
              <div class="chart-title">{track.title}</div>
              <div class="chart-art">{track.artists.map((a) => a.name).join(', ')}</div>
            </div>
            <span class="chart-dur">{formatTime(track.duration_ms / 1000)}</span>
          </button>
        {/each}
      </div>
    </section>
  {/if}

  {#if waveTracks.length > 0}
    <section class="section">
      <div class="sec-head">
        <h2>Треки Моей волны</h2>
      </div>
      <div class="list">
        {#each waveTracks as track, i}
          <TrackRow {track} index={i} list={waveTracks} />
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .wave-view {
    display: flex;
    flex-direction: column;
    gap: 26px;
  }

  /* Hero макета: живые волны + веер из 3 обложек */
  .hero {
    position: relative;
    overflow: hidden;
    border-radius: 28px;
    padding: 28px 34px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 28px;
    min-height: 268px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.05);
  }

  .classic-home .hero {
    min-height: 238px;
    border-radius: 14px;
    padding: 24px 28px;
    background: rgba(22, 24, 31, 0.94);
    border-color: rgba(255, 255, 255, 0.1);
  }
  .classic-home .hero-h1 { font-size: 38px; }
  .classic-home .seg-btn { border-radius: 7px; }
  .alt-home .hero {
    min-height: 254px;
    border-radius: 20px;
    background: linear-gradient(125deg, rgba(28, 35, 54, .82), rgba(20, 17, 33, .64));
  }
  .alt-home .hero-h1 { font-size: 41px; }
  .hide-wave-meta .hero-top-meta,
  .hide-wave-meta .hero-sub { display: none; }
  .blur-tweaked-controls .seg-btn,
  .blur-tweaked-controls .cta,
  .blur-tweaked-controls .ghost-circle { backdrop-filter: blur(var(--tweaked-control-blur, 50px)); }
  .desaturate-artwork .hero-stack img,
  .desaturate-artwork .hero-bg img { filter: grayscale(1); }

  .hero::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: 1;
    background: linear-gradient(95deg, rgba(13, 13, 22, 0.72) 16%, transparent 78%);
    pointer-events: none;
  }

  .wave-canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    z-index: 1;
    pointer-events: none;
  }

  .hero-bg {
    position: absolute;
    inset: -30px;
    z-index: 0;
  }

  .hero-bg img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    filter: blur(54px) saturate(1.6);
    opacity: 0.45;
    transform: scale(1.22);
  }

  .hero-text,
  .hero-stack {
    position: relative;
    z-index: 2;
  }

  .hero-text {
    flex: 1;
    min-width: 0;
  }

  .hero-top-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .hero-kicker {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.1em;
    color: rgb(var(--dw-b));
  }

  .hero-live {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: 99px;
    font-family: monospace;
    font-size: 10px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.72);
    background: rgba(0, 0, 0, 0.34);
    border: 1px solid rgba(255, 255, 255, 0.14);
  }

  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #22c55e;
    box-shadow: 0 0 8px #22c55e;
    animation: liveBlink 1.5s infinite;
  }
  @keyframes liveBlink { 50% { opacity: 0.35; } }

  .hero-h1 {
    font-size: 44px;
    font-weight: 900;
    letter-spacing: -0.035em;
    line-height: 1.04;
    margin-top: 8px;
  }

  .hero-sub {
    font-size: 13.5px;
    color: rgba(255, 255, 255, 0.65);
    margin-top: 8px;
    max-width: 470px;
  }

  .seg {
    display: inline-flex;
    gap: 3px;
    padding: 4px;
    margin-top: 15px;
    border-radius: 99px;
    background: rgba(0, 0, 0, 0.34);
    border: 1px solid rgba(255, 255, 255, 0.14);
    flex-wrap: wrap;
  }

  .mood-toggle {
    margin-top: 8px;
    padding: 5px 10px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.24);
    color: rgba(255, 255, 255, 0.74);
    font: inherit;
    font-size: 11px;
    cursor: pointer;
    transition: background .16s ease, color .16s ease;
  }
  .mood-toggle:hover { background: rgba(255, 255, 255, .12); color: #fff; }

  .seg-btn {
    padding: 6px 14px;
    border: none;
    border-radius: 99px;
    background: transparent;
    color: rgba(255, 255, 255, 0.68);
    font-size: 12px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.2s ease, color 0.2s ease;
  }

  .seg-btn:hover {
    color: #fff;
  }

  .seg-btn.active {
    background: #fff;
    color: #0a0b10;
    box-shadow: 0 4px 14px rgba(0, 0, 0, 0.25);
  }

  .seg-btn.sc-mix.active {
    background: #ff5500;
    color: #fff;
  }

  .hero-actions {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 16px;
    flex-wrap: wrap;
  }

  .cta {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 11px 24px;
    border: none;
    border-radius: 99px;
    background: #fff;
    color: #0a0b10;
    font-weight: 800;
    font-size: 13.5px;
    font-family: inherit;
    cursor: pointer;
    box-shadow: 0 10px 28px rgba(0, 0, 0, 0.28);
    transition: transform 0.2s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .cta:hover:not(:disabled) {
    transform: scale(1.05) translateY(-1px);
  }

  .ghost-circle {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.3s cubic-bezier(0.22, 1, 0.36, 1), background-color 0.2s ease;
  }

  .ghost-circle:hover {
    transform: rotate(180deg) scale(1.08);
    background: rgba(255, 255, 255, 0.16);
  }

  .yakubovich-button.spin-active :global(svg) {
    animation: yakubovichSpin 0.35s linear infinite;
  }
  @keyframes yakubovichSpin { to { transform: rotate(360deg); } }

  .hero-hint {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.58);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 280px;
  }

  /* Интерактивный веер из 3 обложек */
  .hero-stack {
    position: relative;
    width: 220px;
    height: 196px;
    flex-shrink: 0;
    border: none;
    background: none;
    padding: 0;
    cursor: pointer;
    transition: transform 0.08s linear;
  }

  .stack-card {
    position: absolute;
    width: 154px;
    height: 154px;
    border-radius: 22px;
    overflow: hidden;
    border: 1.5px solid rgba(255, 255, 255, 0.28);
    box-shadow: 0 22px 46px -12px rgba(0, 0, 0, 0.65);
    transition: transform 0.4s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.35s ease;
  }

  .stack-card img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .stack-card.sc1 { right: 8px; top: 20px; z-index: 3; background: rgba(255, 255, 255, 0.08); }
  .stack-card.sc2 { right: 40px; top: 10px; z-index: 2; transform: rotate(-9deg) scale(0.9); opacity: 0.82; }
  .stack-card.sc3 { right: 70px; top: 2px; z-index: 1; transform: rotate(-18deg) scale(0.8); opacity: 0.55; }

  .hero-stack:hover .sc1 { transform: translateY(-6px) scale(1.04); box-shadow: 0 28px 60px -10px rgba(var(--dw-a), 0.75); }
  .hero-stack:hover .sc2 { transform: rotate(-13deg) translateX(-14px) scale(0.92); opacity: 0.95; }
  .hero-stack:hover .sc3 { transform: rotate(-24deg) translateX(-26px) scale(0.82); opacity: 0.75; }

  .stack-play {
    position: absolute;
    right: 12px;
    bottom: 12px;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: #fff;
    color: #0a0b10;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.45);
    transition: transform 0.25s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .hero-stack:hover .stack-play {
    transform: scale(1.12);
  }

  .stack-badge {
    position: absolute;
    left: 4px;
    bottom: 8px;
    z-index: 4;
    padding: 4px 10px;
    border-radius: 99px;
    font-family: monospace;
    font-size: 10px;
    font-weight: 800;
    background: rgba(12, 12, 18, 0.78);
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.22);
    backdrop-filter: blur(12px);
  }

  .notice {
    padding: 16px 20px;
    border-radius: 16px;
    font-size: 13px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .open-set-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 16px;
    border-radius: 10px;
    border: none;
    background: #ffcc00;
    color: #111;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }

  .section {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .sec-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }

  .sec-head h2 {
    font-size: 21px;
    font-weight: 800;
    letter-spacing: -0.025em;
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }

  .sec-sub {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
  }

  .h-scroll {
    display: flex;
    gap: 14px;
    overflow-x: auto;
    padding: 4px 2px 8px;
  }

  .sq-card {
    width: 168px;
    flex-shrink: 0;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.05);
    padding: 10px;
    border-radius: 20px;
    text-align: left;
    color: #fff;
    font-family: inherit;
    cursor: pointer;
    transition: transform 0.32s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.32s ease, background-color 0.2s ease;
  }

  .sq-card.recent {
    width: 156px;
  }

  .sq-card:hover {
    transform: translateY(-5px) rotate(-0.5deg);
    background: rgba(255, 255, 255, 0.09);
    box-shadow: 0 20px 34px -14px rgba(var(--dw-a), 0.6);
  }

  .sq-cov {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 14px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.06);
    margin-bottom: 9px;
  }

  .sq-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .sq-empty {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: rgba(255, 255, 255, 0.4);
  }

  .sq-play {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: rgba(var(--dw-a), 0.92);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
    transform: translateY(6px);
    transition: opacity 0.16s ease, transform 0.16s ease;
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.45);
  }

  .sq-card:hover .sq-play {
    opacity: 1;
    transform: translateY(0);
  }

  .sq-title {
    font-size: 13.5px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sq-sub {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.55);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .chart-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    grid-auto-flow: column;
    grid-template-rows: repeat(5, auto);
    gap: 6px 18px;
  }

  .chart-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 11px;
    border-radius: 14px;
    border: 1px solid transparent;
    background: transparent;
    color: #fff;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.16s ease, transform 0.25s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .chart-row:hover {
    background: rgba(255, 255, 255, 0.08);
    transform: translateX(3px);
  }

  .chart-row.active {
    background: rgba(var(--dw-b), 0.18);
    border-color: rgba(var(--dw-b), 0.4);
  }

  .chart-pos {
    width: 22px;
    text-align: center;
    font-size: 13px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.52);
    font-variant-numeric: tabular-nums;
  }

  .chart-cov {
    width: 42px;
    height: 42px;
    border-radius: 9px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.06);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .chart-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .chart-meta {
    flex: 1;
    min-width: 0;
  }

  .chart-title {
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chart-art {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.55);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chart-dur {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.45);
    font-variant-numeric: tabular-nums;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .skeleton-track { display: grid; grid-template-columns: 44px minmax(100px, 1fr) minmax(72px, 24%); align-items: center; gap: 12px; min-height: 56px; padding: 6px 12px; }
  .skeleton-track span, .skeleton-track i { display: block; height: 12px; border-radius: 8px; background: linear-gradient(90deg, rgba(255,255,255,.055), rgba(255,255,255,.14), rgba(255,255,255,.055)); background-size: 220% 100%; animation: wave-shimmer 1.5s ease-in-out infinite; }
  .skeleton-track span { width: 44px; height: 44px; border-radius: 10px; }
  .skeleton-track i:last-child { opacity: .65; }
  @keyframes wave-shimmer { to { background-position: -220% 0; } }
  @media (prefers-reduced-motion: reduce) { .skeleton-track span, .skeleton-track i { animation: none; } }
</style>
