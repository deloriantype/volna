<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Pause, RefreshCw, LogIn, Flame, Disc } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, formatTime, type Track, type LandingData, type Playlist } from '../stores/player.svelte';

  type ForYouPlatform = 'yandex' | 'spotify' | 'soundcloud';
  const FOR_YOU_PLATFORMS: { id: ForYouPlatform; label: string; name: string }[] = [
    { id: 'yandex', label: 'ЯМ', name: 'Яндекс Музыка' },
    { id: 'spotify', label: 'SP', name: 'Spotify' },
    { id: 'soundcloud', label: 'SC', name: 'SoundCloud' },
  ];

  function readInitialForYouPlatform(): ForYouPlatform {
    try {
      const saved = localStorage.getItem('volna_for_you_platform');
      if (saved === 'yandex' || saved === 'spotify' || saved === 'soundcloud') return saved;
    } catch {}
    return 'yandex';
  }

  let forYouPlatform = $state<ForYouPlatform>(readInitialForYouPlatform());
  let forYouPlaylists = $state<Playlist[]>([]);
  let forYouLoading = $state(false);
  let forYouError = $state('');
  const forYouCache = new Map<string, Playlist[]>();
  let forYouSeq = 0;

  const hasYmAuth = $derived(!!player.settings?.yandex_token?.trim());
  const hasSpAuth = $derived(
    !!(
      player.spAccount ||
      player.settings?.spotify_access_token?.trim() ||
      player.settings?.spotify_sp_dc?.trim() ||
      player.settings?.spotify_refresh_token?.trim()
    )
  );

  function forYouDisabledReason(p: ForYouPlatform): string | null {
    if (p === 'yandex' && !hasYmAuth) return 'Войдите в Яндекс Музыку';
    if (p === 'spotify' && !hasSpAuth) return 'Войдите в Spotify';
    if (p === 'soundcloud') return 'Нет подборок SoundCloud';
    return null;
  }

  function selectForYouPlatform(p: ForYouPlatform) {
    if (forYouDisabledReason(p)) return;
    forYouPlatform = p;
    try {
      localStorage.setItem('volna_for_you_platform', p);
    } catch {}
  }

  $effect(() => {
    const p = forYouPlatform;
    const ymKey = `${player.account?.uid ?? ''}:${player.settings?.yandex_token?.slice(0, 12) ?? ''}`;
    const spKey = `${player.spAccount?.id ?? ''}:${player.settings?.spotify_sp_dc?.slice(0, 12) ?? ''}`;
    const _ymAuth = hasYmAuth;
    const _spAuth = hasSpAuth;

    if (!_ymAuth && !_spAuth) {
      forYouPlaylists = [];
      forYouError = '';
      forYouLoading = false;
      return;
    }

    if (forYouDisabledReason(p)) {
      const fallback: ForYouPlatform | null = _ymAuth ? 'yandex' : _spAuth ? 'spotify' : null;
      if (fallback && fallback !== p) {
        forYouPlatform = fallback;
      } else {
        forYouPlaylists = [];
        forYouLoading = false;
      }
      return;
    }

    const acctKey = p === 'yandex' ? ymKey : p === 'spotify' ? spKey : 'none';
    const cacheKey = `${p}:${acctKey}`;
    const cached = forYouCache.get(cacheKey);
    if (cached) {
      forYouPlaylists = cached;
      forYouError = '';
      forYouLoading = false;
      return;
    }

    const seq = ++forYouSeq;
    forYouLoading = true;
    forYouError = '';
    invoke<Playlist[]>('get_home_playlists', { platform: p })
      .then((list) => {
        if (seq !== forYouSeq || forYouPlatform !== p) return;
        forYouCache.set(cacheKey, list);
        forYouPlaylists = list;
      })
      .catch((e) => {
        if (seq !== forYouSeq || forYouPlatform !== p) return;
        forYouPlaylists = [];
        forYouError = String(e);
      })
      .finally(() => {
        if (seq === forYouSeq) forYouLoading = false;
      });
  });

  const moods = [
    { id: 'default', label: 'Моя волна' },
    { id: 'energetic', label: 'Бодрая' },
    { id: 'calm', label: 'Спокойная' },
    { id: 'happy', label: 'Весёлая' },
    { id: 'sad', label: 'Грустная' },
  ] as const;

  let mixYm = $state<boolean>(true);
  let mixSc = $state<boolean>(true);
  let mixSp = $state<boolean>(true);
  let recentTracks = $state<Track[]>([]);
  let landing = $state<LandingData | null>(null);
  let spChart = $state<Track[]>([]);
  let waveCanvas: HTMLCanvasElement | undefined = $state();
  let initialized = false;

  const activeMood = $derived(player.waveMood);
  const waveTracks = $derived(player.waveTracks);
  const loading = $derived(player.waveLoading);
  const error = $derived(player.waveError);

  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);
  const dw = $derived(player.addons.drainwave);
  const hideVibeAnim = $derived(!!(dw.enabled && dw.vibeAnim === 'hide'));
  const hasLeftCol = $derived(!!landing && landing.chart_tracks.length > 0);
  const hasRightCol = $derived(spChart.length > 0);

  const isPlayingWave = $derived(player.isPlaying && player.isWaveMode);

  const stackCovers = $derived.by(() => ({
    t1: waveTracks[0] ?? null,
    t2: waveTracks[1] ?? null,
    t3: waveTracks[2] ?? null,
    t4: waveTracks[3] ?? null,
    t5: waveTracks[4] ?? null,
  }));

  async function loadWave(
    autoPlay = false,
    mood = activeMood,
    ym = mixYm,
    mix = mixSc,
    mixSpotify = mixSp
  ) {
    mixYm = ym;
    mixSc = mix;
    mixSp = mixSpotify;
    await player.loadWave({
      autoPlay,
      mood,
      mixYm: ym,
      mixSc: mix,
      mixSp: mixSpotify,
    });
  }

  function toggleMixSource(src: 'ym' | 'sc' | 'sp') {
    const nextYm = src === 'ym' ? !mixYm : mixYm;
    const nextSc = src === 'sc' ? !mixSc : mixSc;
    const nextSp = src === 'sp' ? !mixSp : mixSp;
    if (!nextYm && !nextSc && !nextSp) {
      player.showToast('Оставьте хотя бы один источник');
      return;
    }
    mixYm = nextYm;
    mixSc = nextSc;
    mixSp = nextSp;
    if (player.settings) {
      player.saveSettings({
        ...player.settings,
        wave_mix_yandex: nextYm,
        wave_mix_soundcloud: nextSc,
        wave_mix_spotify: nextSp,
      });
    }
    loadWave(false, activeMood, nextYm, nextSc, nextSp);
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
    const ss = player.settings;
    if (ss && (ss.spotify_access_token || ss.spotify_sp_dc || ss.spotify_refresh_token)) {
      invoke<Track[]>('get_spotify_chart')
        .then((r) => (spChart = r))
        .catch(() => {});
    }
  }

  $effect(() => {
    const s = player.settings;
    if (!s || initialized) return;
    initialized = true;
    const ym = s.wave_mix_yandex ?? true;
    const sc = s.wave_mix_soundcloud ?? true;
    const sp = s.wave_mix_spotify ?? true;
    mixYm = ym;
    mixSc = sc;
    mixSp = sp;
    loadHomeData();
    if (
      player.waveTracks.length === 0 ||
      (!player.isWaveMode && Date.now() - player.waveLastFetchedAt > 45_000)
    ) {
      loadWave(false, player.waveMood, ym, sc, sp);
    }
  });

  onMount(() => {
    let raf = 0;
    let lastDraw = 0;
    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      if (document.hidden || player.fullscreenOpen || player.stageOpen || hideVibeAnim) return;
      const minStep = player.isPlaying ? 16 : 66;
      if (now - lastDraw < minStep) return;
      if (waveCanvas) {
        const rect = waveCanvas.getBoundingClientRect();
        if (rect.width <= 0 || rect.bottom < 0 || rect.top > window.innerHeight) return;
        lastDraw = now;
        const targetW = Math.max(120, Math.floor(rect.width * 0.75));
        const targetH = Math.max(60, Math.floor(rect.height * 0.75));
        if (waveCanvas.width !== targetW || waveCanvas.height !== targetH) {
          waveCanvas.width = targetW;
          waveCanvas.height = targetH;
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

  function launchWaveFromStack() {
    if (waveTracks.length > 0) {
      player.waveMood = activeMood;
      player.playTrack(waveTracks[0], waveTracks, 0, true);
    } else {
      loadWave(true);
    }
  }
</script>

<div class="wave-view">
  <section class="hero VibeBlock_">
    <canvas bind:this={waveCanvas} data-test-id="VIBE_ANIMATION" class="wave-canvas VibeBlock_vibeAnimation" aria-hidden="true"></canvas>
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
      <p class="hero-sub">Бесконечный поток ЯМ + SoundCloud + Spotify, который дышит в такт твоему басу</p>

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
          class="seg-btn ym-mix"
          class:active={mixYm}
          onclick={() => toggleMixSource('ym')}
        >
          ЯМ
        </button>
        <button
          class="seg-btn sc-mix"
          class:active={mixSc}
          onclick={() => toggleMixSource('sc')}
        >
          SC
        </button>
        <button
          class="seg-btn sp-mix"
          class:active={mixSp}
          onclick={() => toggleMixSource('sp')}
        >
          Spotify
        </button>
      </div>

      <div class="hero-actions">
        <button
          class="cta"
          onclick={() => {
            if (isPlayingWave) {
              player.togglePlay();
            } else if (waveTracks.length > 0) {
              player.waveMood = activeMood;
              player.playTrack(waveTracks[0], waveTracks, 0, true);
            } else {
              loadWave(true);
            }
          }}
          disabled={loading}
        >
          {#if isPlayingWave}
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

        {#if stackCovers.t1}
          <span class="hero-hint">В волне: {stackCovers.t1.title} — {stackCovers.t1.artists.map((a) => a.name).join(', ')}</span>
        {/if}
      </div>
    </div>

    {#if stackCovers.t1}
      <div
        class="hero-stack hero-fan-5"
        data-cover-tilt
        style="transform: scale({1 + bass * 0.045});"
      >
        {#if stackCovers.t5}
          <button
            type="button"
            class="stack-card sc5"
            onclick={() => stackCovers.t5 && player.playTrack(stackCovers.t5, waveTracks, 4, true)}
            title={stackCovers.t5.title}
          >
            {#if stackCovers.t5.cover_url}<img src={stackCovers.t5.cover_url} alt="" />{/if}
          </button>
        {/if}
        {#if stackCovers.t4}
          <button
            type="button"
            class="stack-card sc4"
            onclick={() => stackCovers.t4 && player.playTrack(stackCovers.t4, waveTracks, 3, true)}
            title={stackCovers.t4.title}
          >
            {#if stackCovers.t4.cover_url}<img src={stackCovers.t4.cover_url} alt="" />{/if}
          </button>
        {/if}
        {#if stackCovers.t3}
          <button
            type="button"
            class="stack-card sc3"
            onclick={() => stackCovers.t3 && player.playTrack(stackCovers.t3, waveTracks, 2, true)}
            title={stackCovers.t3.title}
          >
            {#if stackCovers.t3.cover_url}<img src={stackCovers.t3.cover_url} alt="" />{/if}
          </button>
        {/if}
        {#if stackCovers.t2}
          <button
            type="button"
            class="stack-card sc2"
            onclick={() => stackCovers.t2 && player.playTrack(stackCovers.t2, waveTracks, 1, true)}
            title={stackCovers.t2.title}
          >
            {#if stackCovers.t2.cover_url}<img src={stackCovers.t2.cover_url} alt="" />{/if}
          </button>
        {/if}
        <button
          type="button"
          class="stack-card sc1"
          onclick={launchWaveFromStack}
          title="Нажми, чтобы включить волну"
        >
          <span class="cd-peek" aria-hidden="true"></span>
          {#if stackCovers.t1.cover_url}
            <img src={stackCovers.t1.cover_url} alt={stackCovers.t1.title} />
          {/if}
          <span class="stack-play"><Play size={16} fill="currentColor" style="margin-left:2px" /></span>
        </button>
        <div class="stack-badge">ON AIR</div>
      </div>
    {/if}
  </section>

  {#if error}
    <div class="notice liquid-glass">
      <p>{error}</p>
    </div>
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

  {#if hasYmAuth || hasSpAuth}
    <section class="section">
      <div class="sec-head">
        <div class="sec-head-left">
          <h2>Для вас</h2>
          <div class="fy-pills" role="tablist" aria-label="Площадка подборок">
            {#each FOR_YOU_PLATFORMS as fp}
              {@const reason = forYouDisabledReason(fp.id)}
              <button
                type="button"
                class="fy-pill p-{fp.id}"
                class:active={forYouPlatform === fp.id}
                disabled={!!reason}
                title={reason ?? `Подборки ${fp.name}`}
                onclick={() => selectForYouPlatform(fp.id)}
              >
                {fp.label}
              </button>
            {/each}
          </div>
        </div>
        <span class="sec-sub">Персональные подборки</span>
      </div>
      {#if forYouLoading}
        <div class="h-scroll">
          {#each Array(5) as _}
            <div class="sq-card skel" aria-hidden="true">
              <div class="sq-cov skel-box"></div>
              <div class="skel-line"></div>
              <div class="skel-line short"></div>
            </div>
          {/each}
        </div>
      {:else if forYouError}
        <div class="fy-empty">{forYouError}</div>
      {:else if forYouPlaylists.length > 0}
        <div class="h-scroll">
          {#each forYouPlaylists as pl (pl.id)}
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
              <div class="sq-sub">{pl.track_count > 0 ? `${pl.track_count} треков` : 'Подборка'}</div>
            </button>
          {/each}
        </div>
      {:else}
        <div class="fy-empty">Нет подборок</div>
      {/if}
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

  {#if hasLeftCol || hasRightCol}
    <div class="dual-col" class:single={!(hasLeftCol && hasRightCol)}>
      <div class="col">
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
      </div>

      {#if hasRightCol}
        <div class="col">
          {#if spChart.length > 0}
            <section class="section">
              <div class="sec-head">
                <h2><Disc size={18} /> Чарт Spotify</h2>
              </div>
              <div class="chart-grid">
                {#each spChart as track, i}
                  <button
                    class="chart-row"
                    class:active={player.currentTrack?.id === track.id}
                    onclick={() => player.playTrack(track, spChart, i)}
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
        </div>
      {/if}
    </div>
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

  .seg-btn.ym-mix.active {
    background: #ffcc00;
    color: #111;
  }

  .seg-btn.sc-mix.active {
    background: #ff5500;
    color: #fff;
  }

  .seg-btn.sp-mix.active {
    background: #1db954;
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

  .hero-hint {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.58);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 280px;
  }

  /* Интерактивный 3D-веер из 5 jewel-case обложек (Volna Air) */
  .hero-stack {
    position: relative;
    width: 310px;
    height: 204px;
    flex-shrink: 0;
    perspective: 1200px;
    transition: transform 0.08s linear;
  }

  .stack-card {
    position: absolute;
    width: 158px;
    height: 158px;
    border-radius: 14px;
    padding: 4px 4px 4px 12px;
    border: 1px solid rgba(255, 255, 255, 0.38);
    background: linear-gradient(125deg, rgba(255, 255, 255, 0.28), rgba(40, 42, 54, 0.65) 45%, rgba(255, 255, 255, 0.16));
    box-shadow: inset 0 0 0 1.5px rgba(14, 14, 20, 0.72), 0 22px 46px -12px rgba(0, 0, 0, 0.72);
    cursor: pointer;
    overflow: visible;
    transition: transform 0.4s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.35s ease, opacity 0.3s ease;
  }

  .stack-card::before {
    content: '';
    position: absolute;
    left: 3px;
    top: 6px;
    bottom: 6px;
    width: 6px;
    border-radius: 2px;
    background: repeating-linear-gradient(90deg, rgba(255, 255, 255, 0.65), rgba(70, 72, 88, 0.5) 2px, rgba(255, 255, 255, 0.3) 3px);
  }

  .stack-card img {
    width: 100%;
    height: 100%;
    border-radius: 8px;
    object-fit: cover;
    display: block;
  }

  .cd-peek {
    position: absolute;
    right: -34px;
    top: 11px;
    width: 136px;
    height: 136px;
    border-radius: 50%;
    z-index: -1;
    background:
      repeating-radial-gradient(circle, rgba(255, 255, 255, 0.14) 0 1px, transparent 1.5px 3px),
      conic-gradient(#877ae3, #fafaff, #68ddf4, #aba0aa, #f4c9ff, #fff, #8a99d2, #88fffc, #e089ff, #fafaff, #877ae3);
    -webkit-mask-image: radial-gradient(transparent 14%, #000 14.5%);
    mask-image: radial-gradient(transparent 14%, #000 14.5%);
    box-shadow: inset 0 0 0 2px rgba(255, 255, 255, 0.55), 0 14px 28px rgba(0, 0, 0, 0.5);
    transition: transform 0.45s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .stack-card.sc1 { left: 72px; top: 22px; z-index: 5; transform: translateZ(0) scale(1); }
  .stack-card.sc2 { left: 16px; top: 22px; z-index: 4; transform: rotateY(28deg) scale(0.86); opacity: 0.9; }
  .stack-card.sc3 { left: 132px; top: 22px; z-index: 3; transform: rotateY(-28deg) scale(0.86); opacity: 0.85; }
  .stack-card.sc4 { left: -24px; top: 24px; z-index: 2; transform: rotateY(38deg) scale(0.74); opacity: 0.62; }
  .stack-card.sc5 { left: 172px; top: 24px; z-index: 1; transform: rotateY(-38deg) scale(0.74); opacity: 0.55; }

  .stack-card.sc1:hover { transform: translateY(-6px) scale(1.05); box-shadow: 0 28px 60px -10px rgba(var(--dw-a), 0.85); }
  .stack-card.sc1:hover .cd-peek { transform: translateX(10px) rotate(42deg); }
  .stack-card.sc2:hover { transform: rotateY(16deg) translateX(-10px) scale(0.92); opacity: 1; z-index: 6; }
  .stack-card.sc3:hover { transform: rotateY(-16deg) translateX(10px) scale(0.92); opacity: 1; z-index: 6; }
  .stack-card.sc4:hover { transform: rotateY(24deg) translateX(-12px) scale(0.82); opacity: 0.92; z-index: 6; }
  .stack-card.sc5:hover { transform: rotateY(-24deg) translateX(12px) scale(0.82); opacity: 0.92; z-index: 6; }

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

  .sec-head-left {
    display: inline-flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }

  .fy-pills {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .fy-pill {
    height: 24px;
    padding: 0 10px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.62);
    font-size: 11.5px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }
  .fy-pill:hover:not(:disabled):not(.active) {
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
  }
  .fy-pill.active.p-yandex {
    background: #ffdb4d;
    border-color: #ffdb4d;
    color: #111;
  }
  .fy-pill.active.p-spotify {
    background: #1db954;
    border-color: #1db954;
    color: #08120b;
  }
  .fy-pill.active.p-soundcloud {
    background: #fb923c;
    border-color: #fb923c;
    color: #180b04;
  }
  .fy-pill:disabled {
    opacity: 0.34;
    cursor: not-allowed;
  }

  .sq-card.skel {
    pointer-events: none;
    cursor: default;
  }
  .skel-box {
    background: rgba(255, 255, 255, 0.07);
    animation: fyPulse 1.3s ease-in-out infinite;
  }
  .skel-line {
    height: 12px;
    border-radius: 6px;
    margin-top: 8px;
    background: rgba(255, 255, 255, 0.08);
    animation: fyPulse 1.3s ease-in-out infinite;
  }
  .skel-line.short {
    width: 60%;
    height: 10px;
    margin-top: 6px;
  }
  @keyframes fyPulse {
    50% { opacity: 0.45; }
  }
  .fy-empty {
    padding: 18px 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.58);
    font-size: 13px;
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
    padding: 10px 6px 26px;
    margin: -6px -4px -18px;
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
    transition: transform 0.32s cubic-bezier(0.22, 1, 0.36, 1), box-shadow 0.32s ease, background-color 0.2s ease, border-color 0.22s ease;
  }

  .sq-card.recent {
    width: 156px;
  }

  .sq-card:hover {
    transform: translateY(-4px);
    background: rgba(255, 255, 255, 0.09);
    border-color: rgba(var(--dw-a), 0.45);
    box-shadow: 0 12px 24px -10px rgba(var(--dw-a), 0.45), 0 0 0 1px rgba(var(--dw-a), 0.16);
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

  .dual-col {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 22px;
    align-items: start;
  }

  .dual-col.single {
    grid-template-columns: minmax(0, 1fr);
  }

  .dual-col .col {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }

  .chart-grid {
    display: grid;
    grid-template-columns: 1fr;
    grid-auto-flow: row;
    gap: 6px;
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
</style>
