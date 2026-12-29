<script lang="ts">
  import { onMount } from 'svelte';
  import { Play, Pause, RefreshCw, LogIn, Flame, Disc, SkipForward, ChevronLeft, ChevronRight } from 'lucide-svelte';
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

  const hasYmAuth = $derived(!!(player.account || player.settings?.yandex_token?.trim()));
  const hasSpAuth = $derived(
    !!(
      player.spAccount ||
      player.settings?.spotify_access_token?.trim() ||
      player.settings?.spotify_sp_dc?.trim() ||
      player.settings?.spotify_refresh_token?.trim()
    )
  );
  const hasScAuth = $derived(!!(player.scAccount || player.settings?.soundcloud_oauth_token?.trim()));
  const hasYtAuth = $derived(!!(player.settings?.ytmusic_account?.trim() || player.settings?.ytmusic_standalone));
  const hasVkAuth = $derived(!!player.settings?.vk_token?.trim());
  const hasAnyWaveAuth = $derived(hasYmAuth || hasSpAuth || hasScAuth || hasYtAuth || hasVkAuth);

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
  let mixYt = $state<boolean>(false);
  let mixVk = $state<boolean>(false);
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

  const fanPool = $derived.by(() => {
    const pool: Track[] = [];
    const seen = new Set<string>();
    const push = (t: Track | null | undefined) => {
      if (!t || !t.cover_url) return;
      const k = `${t.source}:${t.id}`;
      if (seen.has(k)) return;
      seen.add(k);
      pool.push(t);
    };
    for (const t of waveTracks) push(t);
    for (const t of recentTracks) push(t);
    if (pool.length < 3) {
      for (const t of landing?.chart_tracks ?? []) push(t);
      for (const t of spChart) push(t);
    }
    return pool;
  });

  let fanIndex = $state(0);

  $effect(() => {
    const cur = player.currentTrack;
    if (!cur || fanPool.length === 0) return;
    const idx = fanPool.findIndex((t) => t.id === cur.id && t.source === cur.source);
    if (idx >= 0) {
      fanIndex = idx;
    }
  });

  $effect(() => {
    if (fanPool.length === 0) return;
    if (fanIndex >= fanPool.length) fanIndex = 0;
    // Preload adjacent covers so switching is instantaneous
    for (const offset of [-2, -1, 0, 1, 2]) {
      const idx = (fanIndex + offset + fanPool.length) % fanPool.length;
      const url = fanPool[idx]?.cover_url;
      if (url) {
        const img = new Image();
        img.src = url;
      }
    }
  });

  const fanCards = $derived.by(() => {
    const n = fanPool.length;
    if (n === 0) return [];
    const slots = n >= 5 ? [-2, -1, 0, 1, 2] : n >= 3 ? [-1, 0, 1] : [0];
    const used = new Set<number>();
    const out: { key: string; track: Track; poolIdx: number; slot: number }[] = [];
    for (const slot of slots) {
      const idx = ((fanIndex + slot) % n + n) % n;
      if (used.has(idx)) continue;
      used.add(idx);
      const t = fanPool[idx];
      out.push({ key: `${t.source}:${t.id}`, track: t, poolIdx: idx, slot });
    }
    return out;
  });

  const heroTrack = $derived(
    fanPool[fanIndex] ?? ((player.isWaveMode && player.currentTrack) ? player.currentTrack : waveTracks[0] ?? null)
  );

  function stepFan(delta: number) {
    if (fanPool.length === 0) return;
    const nextIdx = ((fanIndex + delta) % fanPool.length + fanPool.length) % fanPool.length;
    fanIndex = nextIdx;
    const target = fanPool[nextIdx];
    if (target) {
      const list = waveTracks.length > 0 ? waveTracks : fanPool;
      const wIdx = list.findIndex((t) => t.id === target.id && t.source === target.source);
      player.waveMood = activeMood;
      player.playTrack(target, list, wIdx >= 0 ? wIdx : 0, true);
    }
  }

  function activateFanCard(card: { track: Track; slot: number; poolIdx: number }) {
    if (card.slot === 0) {
      const isCur = player.currentTrack?.id === card.track.id && player.currentTrack?.source === card.track.source;
      if (isCur) {
        player.togglePlay();
      } else {
        const list = waveTracks.length > 0 ? waveTracks : fanPool;
        const wIdx = list.findIndex((t) => t.id === card.track.id && t.source === card.track.source);
        player.waveMood = activeMood;
        player.playTrack(card.track, list, wIdx >= 0 ? wIdx : 0, true);
      }
    } else {
      fanIndex = card.poolIdx;
      const list = waveTracks.length > 0 ? waveTracks : fanPool;
      const wIdx = list.findIndex((t) => t.id === card.track.id && t.source === card.track.source);
      player.waveMood = activeMood;
      player.playTrack(card.track, list, wIdx >= 0 ? wIdx : 0, true);
    }
  }

  async function loadWave(
    autoPlay = false,
    mood = activeMood,
    ym = mixYm,
    mix = mixSc,
    mixSpotify = mixSp,
    mixYoutube = mixYt,
    mixVkMusic = mixVk
  ) {
    mixYm = ym;
    mixSc = mix;
    mixSp = mixSpotify;
    mixYt = mixYoutube;
    mixVk = mixVkMusic;
    await player.loadWave({
      autoPlay,
      mood,
      mixYm: ym,
      mixSc: mix,
      mixSp: mixSpotify,
      mixYt: mixYoutube,
      mixVk: mixVkMusic,
    });
  }

  function toggleMixSource(src: 'ym' | 'sc' | 'sp' | 'yt' | 'vk') {
    const nextYm = src === 'ym' ? !mixYm : mixYm;
    const nextSc = src === 'sc' ? !mixSc : mixSc;
    const nextSp = src === 'sp' ? !mixSp : mixSp;
    const nextYt = src === 'yt' ? !mixYt : mixYt;
    const nextVk = src === 'vk' ? !mixVk : mixVk;
    const activeVisibleCount =
      (hasYmAuth && nextYm ? 1 : 0) +
      (hasSpAuth && nextSp ? 1 : 0) +
      (hasScAuth && nextSc ? 1 : 0) +
      (hasYtAuth && nextYt ? 1 : 0) +
      (hasVkAuth && nextVk ? 1 : 0);
    if (activeVisibleCount === 0) {
      player.showToast('Оставьте хотя бы один источник');
      return;
    }
    mixYm = nextYm;
    mixSc = nextSc;
    mixSp = nextSp;
    mixYt = nextYt;
    mixVk = nextVk;
    if (player.settings) {
      player.saveSettings({
        ...player.settings,
        wave_mix_yandex: nextYm,
        wave_mix_soundcloud: nextSc,
        wave_mix_spotify: nextSp,
        wave_mix_youtube: nextYt,
        wave_mix_vk: nextVk,
      });
    }
    loadWave(false, activeMood, nextYm, nextSc, nextSp, nextYt, nextVk);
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
    const yt = s.wave_mix_youtube ?? false;
    const vk = s.wave_mix_vk ?? false;
    mixYm = ym;
    mixSc = sc;
    mixSp = sp;
    mixYt = yt;
    mixVk = vk;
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
    let cachedW = 0;
    let cachedH = 0;
    let canvasVisible = true;
    const ro = typeof ResizeObserver !== 'undefined' && waveCanvas
      ? new ResizeObserver((entries) => {
          for (const ent of entries) {
            cachedW = ent.contentRect.width;
            cachedH = ent.contentRect.height;
          }
        })
      : null;
    if (ro && waveCanvas) ro.observe(waveCanvas);
    const io = typeof IntersectionObserver !== 'undefined' && waveCanvas
      ? new IntersectionObserver((entries) => {
          canvasVisible = entries[0]?.isIntersecting ?? true;
        })
      : null;
    if (io && waveCanvas) io.observe(waveCanvas);

    let idleDrawn = false;
    const draw = (now: number) => {
      raf = requestAnimationFrame(draw);
      if (
        document.hidden ||
        player.activeTab !== 'wave' ||
        player.fullscreenOpen ||
        player.stageOpen ||
        hideVibeAnim ||
        !canvasVisible
      ) return;
      const focused = typeof document !== 'undefined' && document.hasFocus();
      if (!focused) return;
      if (!player.isPlaying) {
        if (idleDrawn) return;
        idleDrawn = true;
      } else {
        idleDrawn = false;
      }
      const minStep = 42;
      if (now - lastDraw < minStep) return;
      if (waveCanvas) {
        if (cachedW <= 0) {
          const rect = waveCanvas.getBoundingClientRect();
          cachedW = rect.width;
          cachedH = rect.height;
        }
        if (cachedW <= 0) return;
        lastDraw = now;
        const targetW = Math.max(120, Math.floor(cachedW * 0.4));
        const targetH = Math.max(60, Math.floor(cachedH * 0.4));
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
    return () => {
      cancelAnimationFrame(raf);
      ro?.disconnect();
      io?.disconnect();
    };
  });
</script>

<div class="wave-view">
  <section class="air-hero VibeBlock_" class:playing={player.isPlaying}>
    <canvas bind:this={waveCanvas} data-test-id="VIBE_ANIMATION" class="wave-canvas VibeBlock_vibeAnimation" aria-hidden="true"></canvas>

    <div class="air-hero-left">
      <div class="air-eq" aria-hidden="true">
        <i></i><i></i><i></i><i></i><i></i>
      </div>

      <h1 class="air-hero-h1">
        {player.isWaveMode && heroTrack ? heroTrack.title : 'Моя волна'}
      </h1>
      {#if player.isWaveMode && heroTrack}
        <button
          type="button"
          class="air-hero-artist"
          onclick={() => {
            const art = heroTrack.artists[0];
            if (art?.id) player.openArtist(heroTrack.source, art.id);
          }}
        >
          {heroTrack.artists.map((a) => a.name).join(', ')}
        </button>
      {:else}
        <p class="air-hero-sub">Бесконечный поток ЯМ · SoundCloud · Spotify</p>
      {/if}

      {#if hasAnyWaveAuth}
        <div class="air-sources">
          {#if hasYmAuth}
            <button type="button" class="air-src-pill" class:chosen={mixYm} onclick={() => toggleMixSource('ym')}>
              <span class="sdot ym"></span> Яндекс
            </button>
          {/if}
          {#if hasSpAuth}
            <button type="button" class="air-src-pill" class:chosen={mixSp} onclick={() => toggleMixSource('sp')}>
              <span class="sdot sp"></span> Spotify
            </button>
          {/if}
          {#if hasScAuth}
            <button type="button" class="air-src-pill" class:chosen={mixSc} onclick={() => toggleMixSource('sc')}>
              <span class="sdot sc"></span> SoundCloud
            </button>
          {/if}
          {#if hasYtAuth}
            <button type="button" class="air-src-pill" class:chosen={mixYt} onclick={() => toggleMixSource('yt')}>
              <span class="sdot yt"></span> YouTube
            </button>
          {/if}
          {#if hasVkAuth}
            <button type="button" class="air-src-pill" class:chosen={mixVk} onclick={() => toggleMixSource('vk')}>
              <span class="sdot vk"></span> VK
            </button>
          {/if}
        </div>
      {/if}

      <div class="air-moods">
        {#each moods as m}
          <button
            type="button"
            class="air-mood-pill"
            class:chosen={activeMood === m.id}
            onclick={() => loadWave(false, m.id)}
          >
            {m.label}
          </button>
        {/each}
      </div>

      <div class="air-hero-actions">
        <button
          type="button"
          class="air-primary-cta"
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
            <Pause size={17} fill="currentColor" />
            <span>Пауза</span>
          {:else}
            <Play size={17} fill="currentColor" />
            <span>{loading ? 'Загрузка...' : 'Слушать волну'}</span>
          {/if}
        </button>

        <button
          type="button"
          class="air-round-btn"
          onclick={() => player.next()}
          title="Следующий трек"
        >
          <SkipForward size={16} />
        </button>

        <button
          type="button"
          class="air-round-btn"
          onclick={() => loadWave(false)}
          title="Обновить поток"
        >
          <RefreshCw size={16} />
        </button>
      </div>
    </div>

    {#if fanCards.length > 0}
      <div class="air-fan-stage">
        <div id="air-fan" class="air-fan" data-cover-tilt>
          {#each fanCards as card (card.key)}
            {@const isCenter = card.slot === 0}
            {@const isCardPlaying = player.isPlaying && player.currentTrack?.id === card.track.id && player.currentTrack?.source === card.track.source}
            <button
              type="button"
              class="jewel-case"
              class:center={isCenter}
              data-slot={card.slot}
              onclick={() => activateFanCard(card)}
              title={`${card.track.title} — ${card.track.artists.map((a) => a.name).join(', ')}`}
            >
              {#if isCenter}
                <span class="cd-peek" aria-hidden="true"></span>
              {/if}
              <i>
                {#if card.track.cover_url}
                  <img src={card.track.cover_url} alt={card.track.title} decoding="async" />
                {/if}
              </i>
              {#if isCenter}
                <span class="jc-center-orb" aria-hidden="true">
                  {#if isCardPlaying}
                    <Pause size={18} fill="currentColor" />
                  {:else}
                    <Play size={18} fill="currentColor" style="margin-left:2px" />
                  {/if}
                </span>
              {:else}
                <span class="jc-side-pill" aria-hidden="true">
                  <Play size={11} fill="currentColor" />
                  <span>{card.track.title}</span>
                </span>
              {/if}
            </button>
          {/each}
        </div>

        <div class="air-fan-controls">
          <button type="button" class="fan-nav-btn" onclick={() => stepFan(-1)} title="Предыдущий трек">
            <ChevronLeft size={16} />
          </button>
          <div class="fan-dots" aria-hidden="true">
            {#each [-2, -1, 0, 1, 2] as d}
              <i class:active={d === 0}></i>
            {/each}
          </div>
          <button type="button" class="fan-nav-btn" onclick={() => stepFan(1)} title="Следующий трек">
            <ChevronRight size={16} />
          </button>
        </div>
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
      <div class="air-cards">
        {#each recentTracks.slice(0, 12) as t, i}
          <button class="air-tile" onclick={() => player.playTrack(t, recentTracks, i)}>
            <div class="air-tile-cov">
              {#if t.cover_url}
                <img src={t.cover_url} alt={t.title} loading="lazy" />
              {:else}
                <div class="sq-empty">♪</div>
              {/if}
              <div class="air-tile-play"><Play size={16} fill="currentColor" /></div>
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
        <div class="air-mixes">
          {#each Array(3) as _}
            <div class="air-mix skel" aria-hidden="true">
              <div class="air-mix-cov skel-box"></div>
              <div class="air-mix-meta"><div class="skel-line"></div><div class="skel-line short"></div></div>
            </div>
          {/each}
        </div>
      {:else if forYouError}
        <div class="fy-empty">{forYouError}</div>
      {:else if forYouPlaylists.length > 0}
        <div class="air-mixes">
          {#each forYouPlaylists.slice(0, 9) as pl (pl.id)}
            <button class="air-mix" onclick={() => player.openPlaylist(pl)}>
              <div class="air-mix-cov">
                {#if pl.cover_url}
                  <img src={pl.cover_url} alt={pl.title} loading="lazy" />
                {:else}
                  <div class="sq-empty">♫</div>
                {/if}
              </div>
              <div class="air-mix-meta">
                <div class="sq-title">{pl.title}</div>
                <div class="sq-sub">{pl.track_count > 0 ? `${pl.track_count} треков` : 'Персональный микс'}</div>
              </div>
              <span class="air-mix-play"><Play size={14} fill="currentColor" /></span>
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
      <div class="air-cards">
        {#each landing.new_releases.slice(0, 12) as al}
          <button class="air-tile" onclick={() => player.openAlbum(al.id)}>
            <div class="air-tile-cov">
              {#if al.cover_url}
                <img src={al.cover_url} alt={al.title} loading="lazy" />
              {:else}
                <div class="sq-empty">♪</div>
              {/if}
              <div class="air-tile-play"><Play size={16} fill="currentColor" /></div>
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
            <div class="chart-grid air-chart-2col">
              {#each landing.chart_tracks.slice(0, 10) as track, i}
                <button
                  class="chart-row"
                  class:active={player.currentTrack?.id === track.id}
                  onclick={() => player.playTrack(track, landing?.chart_tracks ?? [], i)}
                >
                  <span class="chart-pos">{String(i + 1).padStart(2, '0')}</span>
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
              <div class="chart-grid air-chart-2col">
                {#each spChart as track, i}
                  <button
                    class="chart-row"
                    class:active={player.currentTrack?.id === track.id}
                    onclick={() => player.playTrack(track, spChart, i)}
                  >
                    <span class="chart-pos">{String(i + 1).padStart(2, '0')}</span>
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
    gap: 28px;
  }

  /* ── Full-Bleed Studio Hero Stage ── */
  .air-hero {
    position: relative;
    overflow: hidden;
    margin: -16px -28px 2px;
    min-height: 356px;
    padding: 32px 38px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 28px;
    border-bottom: 1px solid var(--line);
    background:
      linear-gradient(to bottom, transparent 81%, rgba(255, 255, 255, 0.06) 82%, var(--bg) 100%),
      radial-gradient(ellipse at 68% 82%, rgba(var(--dw-b), 0.34), transparent 54%),
      linear-gradient(120deg, #030304 20%, #101015 58%, #030304);
  }

  :global(html[data-air-theme="adaptive"]) .air-hero,
  :global(html[data-air-theme="classic"]) .air-hero {
    background:
      linear-gradient(to bottom, transparent 78%, rgba(255, 255, 255, 0.05) 80%, transparent 100%),
      radial-gradient(ellipse at 68% 82%, rgba(var(--dw-b), 0.42), transparent 56%),
      radial-gradient(ellipse at 20% 22%, rgba(var(--dw-a), 0.32), transparent 58%),
      rgba(10, 11, 18, 0.42);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
  }

  :global(html[data-air-mode="light"]) .air-hero,
  :global(html[data-air-theme="pearl"]) .air-hero,
  :global(html[data-air-theme="light"]) .air-hero {
    background:
      linear-gradient(180deg, rgba(255, 255, 255, 0.74) 0%, rgba(244, 242, 246, 0.92) 78%, var(--bg) 100%),
      radial-gradient(ellipse at 68% 86%, rgba(124, 136, 255, 0.24), transparent 56%),
      #efedf1;
  }
  :global(html[data-air-mode="light"]) .air-src-pill,
  :global(html[data-air-mode="light"]) .air-mood-pill {
    background: rgba(19, 19, 22, 0.055);
    border-color: rgba(19, 19, 22, 0.12);
    color: rgba(19, 19, 22, 0.74);
  }
  :global(html[data-air-mode="light"]) .air-src-pill:hover,
  :global(html[data-air-mode="light"]) .air-mood-pill:hover {
    color: #131316;
    border-color: rgba(19, 19, 22, 0.28);
  }
  :global(html[data-air-mode="light"]) .air-round-btn {
    background: rgba(255, 255, 255, 0.78);
    border-color: rgba(19, 19, 22, 0.14);
    color: #131316;
  }

  .wave-canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    z-index: 1;
    opacity: 0.55;
  }

  .air-hero-left {
    position: relative;
    z-index: 6;
    max-width: 440px;
    min-width: 0;
  }

  .air-eq {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    height: 22px;
    margin-bottom: 12px;
  }
  .air-eq i {
    display: block;
    width: 4px;
    border-radius: 99px;
    background: var(--accent-bright);
    height: 40%;
  }
  .air-eq i:nth-child(even) { height: 74%; animation-delay: -0.22s; }
  .air-eq i:nth-child(3) { height: 100%; animation-delay: -0.4s; }
  .air-hero.playing .air-eq i {
    animation: airEqBounce 0.54s ease-in-out infinite alternate;
  }
  @keyframes airEqBounce {
    to { height: 20%; }
  }

  .air-hero-h1 {
    font-size: clamp(30px, 3vw, 44px);
    font-weight: 780;
    letter-spacing: -0.055em;
    line-height: 1.08;
    color: var(--ink);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .air-hero-artist {
    display: inline-block;
    margin-top: 6px;
    border: none;
    background: none;
    padding: 0;
    color: var(--muted);
    font-size: 14.5px;
    font-weight: 500;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
  }
  .air-hero-artist:hover {
    color: var(--accent-bright);
  }

  .air-hero-sub {
    margin-top: 8px;
    font-size: 14px;
    color: var(--muted);
  }

  .air-sources,
  .air-moods {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 14px;
  }
  .air-moods {
    margin-top: 8px;
  }

  .air-src-pill,
  .air-mood-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.16s ease, border-color 0.16s ease, color 0.16s ease;
  }
  .air-src-pill:hover,
  .air-mood-pill:hover {
    color: var(--ink);
    border-color: rgba(255, 255, 255, 0.28);
  }
  .air-src-pill.chosen,
  .air-mood-pill.chosen {
    background: rgba(18, 20, 30, 0.72);
    border-color: rgba(255, 255, 255, 0.42);
    color: #ffffff;
    font-weight: 700;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.16), 0 4px 12px rgba(0, 0, 0, 0.25);
  }
  :global(html[data-air-mode="light"]) .air-src-pill.chosen,
  :global(html[data-air-mode="light"]) .air-mood-pill.chosen,
  :global([data-theme='light']) .air-src-pill.chosen,
  :global([data-theme='light']) .air-mood-pill.chosen {
    background: #18181f;
    border-color: #18181f;
    color: #ffffff;
    box-shadow: 0 4px 12px rgba(19, 19, 22, 0.18);
  }
  .air-src-pill.chosen .sdot {
    box-shadow: 0 0 8px currentColor;
  }

  .sdot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }
  .sdot.ym { background: #ffcc00; color: #ffcc00; }
  .sdot.sp { background: #1db954; color: #1db954; }
  .sdot.sc { background: #ff5500; color: #ff5500; }
  .sdot.yt { background: #ff1e42; color: #ff1e42; }
  .sdot.vk { background: #0077ff; color: #0077ff; }

  .air-hero-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 20px;
  }

  .air-primary-cta {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    height: 44px;
    padding: 0 22px;
    border: none;
    border-radius: 13px;
    background: linear-gradient(135deg, rgb(var(--dw-a)), rgb(var(--dw-b)));
    box-shadow:
      inset 0 1px 2px rgba(255, 255, 255, 0.52),
      0 4px 20px rgba(var(--dw-b), 0.42);
    color: #fff;
    font-size: 14px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    transition: filter 0.16s ease, transform 0.14s ease;
  }
  .air-primary-cta:hover:not(:disabled) {
    filter: brightness(1.14);
    transform: translateY(-1px);
  }
  .air-primary-cta:active:not(:disabled) {
    transform: scale(0.96);
  }
  .air-primary-cta:disabled {
    opacity: 0.65;
    cursor: wait;
  }

  .air-round-btn {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--ink);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: inset 0 1px 1px rgba(255, 255, 255, 0.25), 0 4px 12px rgba(0, 0, 0, 0.18);
    transition: transform 0.16s ease, border-color 0.16s ease, color 0.16s ease;
  }
  .air-round-btn:hover {
    border-color: var(--accent-bright);
    color: var(--accent-bright);
    transform: translateY(-1px);
  }

  /* ── 5-Card 3D Jewel-Case Carousel (60fps GPU-composited) ── */
  .air-fan-stage {
    position: relative;
    width: 550px;
    max-width: 54%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    z-index: 4;
  }

  .air-fan {
    position: relative;
    width: 100%;
    height: 300px;
    background: radial-gradient(ellipse at 50% 94%, rgba(var(--dw-b), 0.28), transparent 62%);
  }

  .jewel-case {
    position: absolute;
    width: clamp(234px, 21vw, 272px);
    aspect-ratio: 1.15;
    left: 50%;
    bottom: 16px;
    margin-left: calc(clamp(234px, 21vw, 272px) * -0.5);
    padding: 6px 8px 7px 26px;
    background: linear-gradient(130deg, rgba(255, 255, 255, 0.58), rgba(166, 164, 177, 0.35) 28%, rgba(255, 255, 255, 0.55) 60%, rgba(119, 118, 129, 0.58));
    border: 1px solid rgba(255, 255, 255, 0.78);
    border-radius: 6px;
    box-shadow:
      inset 0 0 0 2px rgba(40, 41, 56, 0.85),
      inset 0 0 0 3px rgba(255, 255, 255, 0.78),
      0 14px 28px rgba(0, 0, 0, 0.58),
      0 18px 36px -14px rgba(131, 142, 255, 0.48);
    cursor: pointer;
    will-change: transform, opacity;
    transition: transform 0.6s cubic-bezier(0.2, 0.8, 0.2, 1), opacity 0.42s ease, box-shadow 0.3s ease;
  }

  .jewel-case::before,
  .jewel-case::after {
    content: '';
    position: absolute;
    pointer-events: none;
  }
  .jewel-case::before {
    inset: 4% auto 4% 2px;
    width: 12px;
    background: repeating-linear-gradient(90deg, rgba(255, 255, 255, 0.85), rgba(69, 69, 81, 0.68) 2px, #fff 3px);
    border: 1px solid rgba(255, 255, 255, 0.75);
  }
  .jewel-case::after {
    inset: 0;
    background:
      linear-gradient(127deg, rgba(255, 255, 255, 0.52), transparent 16%, transparent 62%, rgba(255, 255, 255, 0.14) 68%, transparent 78%),
      linear-gradient(90deg, transparent 9%, rgba(255, 255, 255, 0.5) 9.5%, transparent 10%, transparent 97%, rgba(255, 255, 255, 0.56) 98%, transparent);
  }

  .jewel-case i {
    display: block;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: #14141a;
    box-shadow: 0 0 0 1px rgba(20, 20, 25, 0.55);
  }
  .jewel-case i img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .jewel-case[data-slot="0"] {
    z-index: 6;
    transform: translate3d(0, 0, 0) perspective(680px) rotateY(-3deg) scale(1);
    opacity: 1;
  }
  .jewel-case[data-slot="0"]:hover {
    transform: translate3d(0, -6px, 0) perspective(680px) rotateY(-1deg) scale(1.03);
  }
  .jewel-case[data-slot="1"] {
    z-index: 4;
    transform: translate3d(96px, 0, 0) perspective(680px) rotateY(-18deg) scale(0.86);
    opacity: 0.92;
  }
  .jewel-case[data-slot="1"]:hover {
    z-index: 5;
    transform: translate3d(96px, -6px, 0) perspective(680px) rotateY(-12deg) scale(0.9);
    opacity: 1;
  }
  .jewel-case[data-slot="-1"] {
    z-index: 4;
    transform: translate3d(-96px, 0, 0) perspective(680px) rotateY(18deg) scale(0.86);
    opacity: 0.92;
  }
  .jewel-case[data-slot="-1"]:hover {
    z-index: 5;
    transform: translate3d(-96px, -6px, 0) perspective(680px) rotateY(12deg) scale(0.9);
    opacity: 1;
  }
  .jewel-case[data-slot="2"] {
    z-index: 2;
    transform: translate3d(172px, 0, 0) perspective(680px) rotateY(-30deg) scale(0.72);
    opacity: 0.72;
  }
  .jewel-case[data-slot="2"]:hover {
    z-index: 5;
    transform: translate3d(172px, -5px, 0) perspective(680px) rotateY(-22deg) scale(0.78);
    opacity: 0.95;
  }
  .jewel-case[data-slot="-2"] {
    z-index: 2;
    transform: translate3d(-172px, 0, 0) perspective(680px) rotateY(30deg) scale(0.72);
    opacity: 0.72;
  }
  .jewel-case[data-slot="-2"]:hover {
    z-index: 5;
    transform: translate3d(-172px, -5px, 0) perspective(680px) rotateY(22deg) scale(0.78);
    opacity: 0.95;
  }

  .jc-center-orb {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-42%, -50%) scale(0.85);
    width: 48px;
    height: 48px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.94);
    color: #0b0d18;
    display: grid;
    place-items: center;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.18s ease, transform 0.18s ease;
    z-index: 8;
  }
  .jewel-case.center:hover .jc-center-orb {
    opacity: 1;
    transform: translate(-42%, -50%) scale(1);
  }

  .jc-side-pill {
    position: absolute;
    left: 26px;
    right: 10px;
    bottom: 10px;
    padding: 5px 9px;
    border-radius: 999px;
    background: rgba(10, 12, 20, 0.84);
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
    border: 1px solid rgba(255, 255, 255, 0.22);
    color: #fff;
    font-size: 11px;
    font-weight: 650;
    display: flex;
    align-items: center;
    gap: 5px;
    opacity: 0;
    transform: translateY(4px);
    pointer-events: none;
    transition: opacity 0.16s ease, transform 0.16s ease;
    z-index: 8;
  }
  .jc-side-pill span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .jewel-case:not(.center):hover .jc-side-pill {
    opacity: 1;
    transform: translateY(0);
  }

  .air-fan-controls {
    display: flex;
    align-items: center;
    gap: 12px;
    z-index: 7;
  }
  .fan-nav-btn {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--ink);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: border-color 0.16s ease, color 0.16s ease, transform 0.14s ease;
  }
  .fan-nav-btn:hover {
    border-color: var(--accent-bright);
    color: var(--accent-bright);
    transform: scale(1.08);
  }
  .fan-dots {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .fan-dots i {
    display: block;
    width: 5px;
    height: 5px;
    border-radius: 99px;
    background: var(--line);
    transition: width 0.2s ease, background-color 0.2s ease;
  }
  .fan-dots i.active {
    width: 16px;
    background: var(--accent-bright);
  }

  .cd-peek {
    position: absolute;
    top: 8%;
    right: -32px;
    width: 152px;
    height: 152px;
    border-radius: 50%;
    z-index: -1;
    background:
      radial-gradient(circle, #0b0c12 0 18%, rgba(255, 255, 255, 0.75) 18.5% 21%, transparent 22%),
      conic-gradient(from 35deg, #c5d2ff, #ffd0ec, #b5ffe8, #d0d7ff, #ffe9b8, #c5d2ff);
    box-shadow: 0 8px 22px rgba(0, 0, 0, 0.45);
    animation: airCdSpin 10s linear infinite;
    animation-play-state: paused;
  }
  .air-hero.playing .cd-peek {
    animation-play-state: running;
  }
  @keyframes airCdSpin {
    to { transform: rotate(360deg); }
  }

  /* ── Editorial Shelves ── */
  .section {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .sec-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
  .sec-head-left {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .sec-head h2 {
    font-size: 21px;
    font-weight: 760;
    letter-spacing: -0.04em;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--ink);
  }
  .sec-sub {
    font-size: 12px;
    color: var(--muted);
  }

  .fy-pills {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .fy-pill {
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 4px 11px;
    font-size: 11.5px;
    font-weight: 700;
    font-family: inherit;
    background: var(--glass);
    color: var(--muted);
    cursor: pointer;
    transition: all 0.16s ease;
  }
  .fy-pill:hover:not(:disabled) {
    color: var(--ink);
    border-color: var(--accent-bright);
  }
  .fy-pill.active {
    background: rgba(100, 123, 255, 0.2);
    border-color: rgba(121, 148, 255, 0.6);
    color: var(--accent-bright);
  }
  .fy-pill:disabled {
    opacity: 0.36;
    cursor: not-allowed;
  }
  .fy-empty {
    font-size: 13px;
    color: var(--muted);
    padding: 12px 2px;
  }

  /* Compact Album Cover Shelf */
  .air-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
    gap: 12px;
  }

  .air-tile {
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    color: inherit;
    font-family: inherit;
    cursor: pointer;
    min-width: 0;
  }

  .air-tile-cov {
    position: relative;
    width: 100%;
    aspect-ratio: 1.08;
    border-radius: 14px;
    overflow: hidden;
    background: var(--glass);
    border: 1px solid var(--line);
    margin-bottom: 8px;
    transition: transform 0.24s cubic-bezier(0.2, 0.8, 0.2, 1), box-shadow 0.24s ease;
  }
  .air-tile:hover .air-tile-cov {
    transform: translateY(-5px);
    box-shadow: 0 14px 28px rgba(0, 0, 0, 0.32);
  }
  .air-tile-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .air-tile-play {
    position: absolute;
    right: 9px;
    bottom: 9px;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    background: #fff;
    color: #111;
    display: grid;
    place-items: center;
    opacity: 0;
    transform: translateY(6px) scale(0.9);
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.35);
    transition: opacity 0.18s ease, transform 0.18s ease;
  }
  .air-tile:hover .air-tile-play {
    opacity: 1;
    transform: translateY(0) scale(1);
  }

  .sq-empty {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 32px;
    color: var(--muted);
  }
  .sq-title {
    font-size: 13.5px;
    font-weight: 650;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sq-sub {
    margin-top: 2px;
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* 3-Column Wide Editorial Mix Banners */
  .air-mixes {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  @media (max-width: 980px) {
    .air-mixes {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .air-mix {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 8px 14px 8px 8px;
    border-radius: 16px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    text-align: left;
    font-family: inherit;
    cursor: pointer;
    min-width: 0;
    transition: background-color 0.18s ease, border-color 0.18s ease, transform 0.18s ease;
  }
  .air-mix:hover {
    background: var(--surface-hover);
    border-color: rgba(130, 154, 255, 0.35);
    transform: translateY(-2px);
  }
  .air-mix-cov {
    width: 78px;
    height: 68px;
    border-radius: 12px;
    overflow: hidden;
    flex-shrink: 0;
    background: var(--glass);
  }
  .air-mix-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .air-mix-meta {
    flex: 1;
    min-width: 0;
  }
  .air-mix-play {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--glass);
    color: var(--ink);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    opacity: 0;
    transition: opacity 0.16s ease, background-color 0.16s ease;
  }
  .air-mix:hover .air-mix-play {
    opacity: 1;
    background: var(--accent);
    color: #fff;
  }

  .skel-box { background: var(--glass); animation: skelPulse 1.3s ease-in-out infinite; }
  .skel-line { height: 12px; border-radius: 6px; width: 82%; background: var(--glass); animation: skelPulse 1.3s ease-in-out infinite; }
  .skel-line.short { height: 10px; margin-top: 6px; width: 54%; }
  @keyframes skelPulse { 0%,100%{opacity:0.45} 50%{opacity:0.9} }

  /* ── Charts (2-col Ranked Grid) ── */
  .dual-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 24px;
    align-items: start;
  }
  .dual-col.single {
    grid-template-columns: 1fr;
  }
  @media (max-width: 1060px) {
    .dual-col {
      grid-template-columns: 1fr;
    }
  }
  .col {
    min-width: 0;
  }

  .chart-grid {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .dual-col.single .air-chart-2col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px 18px;
  }

  .chart-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 13px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--ink);
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.14s ease, border-color 0.14s ease;
  }
  .chart-row:hover {
    background: var(--glass);
    border-color: var(--line);
  }
  .chart-row.active {
    background: rgba(130, 154, 255, 0.14);
    border-color: rgba(130, 154, 255, 0.3);
  }

  .chart-pos {
    width: 24px;
    font-size: 13px;
    font-weight: 800;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .chart-row.active .chart-pos {
    color: var(--accent-bright);
  }
  .chart-cov {
    width: 44px;
    height: 44px;
    border-radius: 10px;
    overflow: hidden;
    flex-shrink: 0;
    background: var(--glass);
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
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chart-dur {
    font-size: 12px;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .notice {
    padding: 12px 16px;
    border-radius: 14px;
    font-size: 13px;
  }
</style>
