<script lang="ts">
  import {
    X,
    ArrowLeftRight,
    Sparkles,
    Play,
    Pause,
    SkipBack,
    SkipForward,
    ThumbsDown,
    Shuffle,
    Repeat,
    AlignLeft,
    ListOrdered,
    Film,
    MoreHorizontal,
    Copy,
    Download,
    ArrowDownToLine,
    Info,
    Volume2,
  } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
  import { startWindowDrag } from '../utils/windowDrag';
  import LikeButton from './LikeButton.svelte';

  const dw = $derived(player.addons.drainwave);
  const track = $derived(player.currentTrack);
  const offsetMs = $derived(dw.lyricsOffset ?? 100);
  const posMs = $derived(player.telemetry.position_sec * 1000 + offsetMs);
  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);
  const dur = $derived(player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 1));
  const progressRatio = $derived(Math.min(1, Math.max(0, player.telemetry.position_sec / Math.max(1, dur))));

  let userPanelOverride = $state<'lyrics' | 'queue' | 'none' | null>(null);
  let showVideo = $state(true);
  let vidReady = $state(false);
  let menuOpen = $state(false);
  let seekDragging = $state(false);
  let seekPreviewRatio = $state<number | null>(null);
  let userScrolling = $state(false);
  let controlsHidden = $state(false);
  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let scrollRaf = 0;

  function bumpIdle() {
    controlsHidden = false;
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(() => {
      if (!menuOpen && !seekDragging) {
        controlsHidden = true;
      }
    }, 2400);
  }

  let spinBtn = $state<'shuffle' | 'repeat' | null>(null);
  let wobbleBtn = $state<'prev' | 'next' | 'queue' | null>(null);
  let beatPlay = $state(false);

  let scrollTimer: ReturnType<typeof setTimeout> | null = null;
  let lastTrackId = '';
  let lastScrolledTrack = '';
  let lastScrolledOpen = false;
  let swapKey = $state(0);

  let fsCoverCanvas: HTMLCanvasElement | undefined = $state();
  let lyricsBox: HTMLDivElement | undefined = $state();

  const hasLyrics = $derived(
    !!(player.lyrics && ((player.lyrics.synced && player.lyrics.lines.length > 0) || player.lyrics.plain))
  );
  const sidePanel = $derived<'lyrics' | 'queue' | 'none'>(
    userPanelOverride !== null
      ? userPanelOverride
      : hasLyrics && (dw.autoLyrics ?? true)
        ? 'lyrics'
        : 'none'
  );
  const isSplit = $derived(sidePanel !== 'none');

  const mirror = $derived(dw.mirrorLyrics ?? true);
  const bgMode = $derived(dw.fsBgMode ?? 'grad');
  const bgStyle = $derived(dw.bgStyle ?? 'mesh');
  const lyrAnim = $derived(dw.fsLyricsAnim ?? 'cinema');
  const lyrPulse = $derived(dw.fsLyricsPulse ?? 'glow');
  const fsGlow = $derived(dw.fsGlow ?? 'a');
  const coverPulse = $derived(dw.fsCoverPulse ?? true);

  const glowColor = $derived.by(() => {
    if (fsGlow === 'off') return 'transparent';
    if (fsGlow === 'w') return 'rgba(255, 255, 255, 0.78)';
    if (fsGlow === 'b') return 'rgba(var(--dw-b), 0.85)';
    return 'rgba(var(--dw-a), 0.82)';
  });

  const activeLineIdx = $derived.by(() => {
    const lines = player.lyrics?.lines;
    if (!lines || lines.length === 0) return -1;
    let idx = -1;
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].time_ms <= posMs) idx = i;
      else break;
    }
    return idx;
  });

  const introCountdown = $derived.by(() => {
    const lines = player.lyrics?.lines;
    if (!player.lyrics?.synced || !lines?.length || activeLineIdx !== -1) return null;
    const rem = (lines[0].time_ms - posMs) / 1000;
    if (rem > 0 && rem <= 3.0) return Math.ceil(rem);
    return 0;
  });

  const displayRatio = $derived(seekPreviewRatio ?? progressRatio);

  // Reset per-track UI state on track change
  $effect(() => {
    const id = track?.id ?? '';
    if (id && id !== lastTrackId) {
      lastTrackId = id;
      swapKey += 1;
      vidReady = false;
      userScrolling = false;
      if (userPanelOverride !== 'queue') userPanelOverride = null;
      menuOpen = false;
    }
  });

  // Pre-bake blurred cover once for cover-bg mode
  $effect(() => {
    const open = player.fullscreenOpen;
    const mode = bgMode;
    const url = track?.cover_url;
    const cv = fsCoverCanvas;
    if (!open || mode !== 'cover' || !url || !cv) return;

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
      ctx.filter = 'blur(22px) saturate(1.6) brightness(0.45)';
      ctx.drawImage(img, (w - dwImg) / 2, (h - dh) / 2, dwImg, dh);
      ctx.filter = 'none';
    };
    img.src = url.replace('400x400', '1000x1000');
    return () => {
      cancelled = true;
    };
  });

  // Bug-free SyncLyrics auto-centering with 3s manual-wheel pause & instant open jump
  $effect(() => {
    const open = player.fullscreenOpen;
    const panel = sidePanel;
    const idx = activeLineIdx;
    const tid = track?.id ?? '';
    if (!open || panel !== 'lyrics' || !lyricsBox) {
      lastScrolledOpen = open;
      return;
    }

    const needInstant = !lastScrolledOpen || lastScrolledTrack !== tid;
    lastScrolledOpen = open;
    lastScrolledTrack = tid;

    if (userScrolling || idx < 0) return;
    const el = lyricsBox.querySelector(`[data-line="${idx}"]`) as HTMLElement | null;
    if (el) {
      const boxRect = lyricsBox.getBoundingClientRect();
      const elRect = el.getBoundingClientRect();
      const targetTop = Math.max(
        0,
        lyricsBox.scrollTop + (elRect.top - boxRect.top) - boxRect.height / 2 + elRect.height / 2
      );
      if (needInstant) {
        if (scrollRaf) cancelAnimationFrame(scrollRaf);
        lyricsBox.scrollTop = targetTop;
      } else {
        if (scrollRaf) cancelAnimationFrame(scrollRaf);
        const startTop = lyricsBox.scrollTop;
        const delta = targetTop - startTop;
        if (Math.abs(delta) < 1) return;
        const startTs = performance.now();
        const durMs = 480;
        const box = lyricsBox;
        const step = (now: number) => {
          if (userScrolling) return;
          const p = Math.min(1, (now - startTs) / durMs);
          const ease = 1 - Math.pow(1 - p, 4);
          box.scrollTop = startTop + delta * ease;
          if (p < 1) scrollRaf = requestAnimationFrame(step);
        };
        scrollRaf = requestAnimationFrame(step);
      }
    }
  });

  $effect(() => {
    document.documentElement.classList.toggle('dw-fsopen', player.fullscreenOpen);
  });

  function onLyricsWheel() {
    userScrolling = true;
    if (scrollRaf) cancelAnimationFrame(scrollRaf);
    if (scrollTimer) clearTimeout(scrollTimer);
    scrollTimer = setTimeout(() => {
      userScrolling = false;
    }, 3000);
  }

  function togglePanel(p: 'lyrics' | 'queue') {
    if (p === 'queue') {
      wobbleBtn = 'queue';
      setTimeout(() => (wobbleBtn = null), 500);
    }
    userPanelOverride = sidePanel === p ? 'none' : p;
  }

  function toggleMirror() {
    player.updateAddon('drainwave', { mirrorLyrics: !mirror });
    menuOpen = false;
  }

  function openStage() {
    menuOpen = false;
    player.fullscreenOpen = false;
    player.stageOpen = true;
  }

  function toggleRepeat() {
    player.repeat = player.repeat === 'none' ? 'all' : player.repeat === 'all' ? 'one' : 'none';
    spinBtn = 'repeat';
    setTimeout(() => (spinBtn = null), 600);
  }

  function calcRatio(el: HTMLElement, clientX: number) {
    const rect = el.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - rect.left) / Math.max(1, rect.width)));
  }

  function onSeekDown(e: PointerEvent) {
    const el = e.currentTarget as HTMLElement;
    el.setPointerCapture(e.pointerId);
    seekDragging = true;
    seekPreviewRatio = calcRatio(el, e.clientX);
  }

  function onSeekMove(e: PointerEvent) {
    if (!seekDragging) return;
    seekPreviewRatio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
  }

  function onSeekUp(e: PointerEvent) {
    if (!seekDragging) return;
    const ratio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
    seekDragging = false;
    seekPreviewRatio = null;
    player.seek(ratio * dur);
  }
</script>

{#if player.fullscreenOpen && track}
  <div
    class="fs-root bg-{bgMode} fx-{bgStyle} lp-{lyrPulse}"
    class:is-split={isSplit}
    class:is-mirror={isSplit && mirror}
    class:controls-hidden={controlsHidden && !menuOpen && !seekDragging}
    style="--dw-fp: {bass}; --dw-glowc: {glowColor};"
    role="dialog"
    tabindex="-1"
    onmousemove={bumpIdle}
    onclick={() => { menuOpen = false; bumpIdle(); }}
    onkeydown={(e) => { bumpIdle(); if (e.key === 'Escape') player.fullscreenOpen = false; }}
  >
    {#if bgMode === 'cover' && track.cover_url}
      <canvas
        bind:this={fsCoverCanvas}
        class="fs-cover-bg"
        style="transform: scale({1.1 + bass * 0.05});"
      ></canvas>
    {:else}
      {#if track.cover_url}
        <div
          class="fs-am-ambient"
          style="background-image: url('{track.cover_url.replace('400x400', '1000x1000')}');"
        ></div>
      {/if}
      <div
        class="fs-grad-bg"
        style={bgStyle === 'pulse' ? `transform: scale(${1 + bass * 0.22}); opacity: ${0.52 + bass * 0.48};` : ''}
      ></div>
    {/if}

    <!-- Верхняя полоса перетаскивания окна + единственная кнопка закрытия справа (1-в-1 ЯМ) -->
    <div class="fs-top-drag" data-tauri-drag-region role="presentation">
      <button
        class="fs-close-btn"
        onclick={() => (player.fullscreenOpen = false)}
        title="Свернуть плеер (Esc)"
      >
        <X size={18} />
      </button>
    </div>

    <!-- 1-в-1 скользящий контейнер FullscreenPlayerDesktopContent -->
    <div class="fs-content-pane">
      <div
        class="poster-box"
        class:paused={!player.isPlaying}
        style="transform: scale({(player.isPlaying ? 1 : 0.92) * (coverPulse && player.isPlaying ? 1 + bass * 0.035 : 1)});"
      >
        <div class="poster-media">
          {#key swapKey}
            {#if track.cover_url}
              <img
                class="poster-img swap-cover"
                src={track.cover_url.replace('400x400', '1000x1000')}
                alt={track.title}
              />
            {:else}
              <div class="no-art">♪</div>
            {/if}
          {/key}

          {#if showVideo && track.background_video_url}
            <video
              class="poster-video"
              class:ready={vidReady}
              src={track.background_video_url}
              autoplay
              loop
              muted
              playsinline
              onplaying={() => (vidReady = true)}
              onerror={() => (vidReady = false)}
            ></video>
          {/if}

          <!-- Оверлей управления ТОЛЬКО при наведении на постер или открытом меню -->
          <div
            class="poster-controls"
            class:menu-open={menuOpen}
            role="presentation"
            onclick={(e) => {
              if (e.target === e.currentTarget) player.togglePlay();
            }}
          >
            <!-- Top-Left: пусто (1-в-1 как в десктопной ЯМ) -->
            <div class="pc-tl"></div>

            <!-- Top-Right: Очередь (playQueueButton) -->
            <div class="pc-tr">
              <button
                class="pc-btn"
                class:active={sidePanel === 'queue'}
                class:anim-wobble={wobbleBtn === 'queue'}
                onclick={() => togglePanel('queue')}
                title="Очередь воспроизведения"
              >
                <ListOrdered size={18} />
              </button>
            </div>

            <!-- Center: SonataFullscreenControlsDesktop -->
            <div class="pc-center">
              <button
                class="pc-btn sm"
                class:active={player.shuffle}
                class:anim-spin={spinBtn === 'shuffle'}
                onclick={() => {
                  player.shuffle = !player.shuffle;
                  spinBtn = 'shuffle';
                  setTimeout(() => (spinBtn = null), 600);
                }}
                title="Перемешать"
              >
                <Shuffle size={15} />
              </button>
              <button
                class="pc-btn"
                class:anim-wobble={wobbleBtn === 'prev'}
                onclick={() => {
                  wobbleBtn = 'prev';
                  setTimeout(() => (wobbleBtn = null), 500);
                  player.prev();
                }}
                title="Предыдущий трек"
              >
                <SkipBack size={20} fill="currentColor" />
              </button>
              <button
                class="pc-play"
                class:anim-beat={beatPlay}
                onclick={() => {
                  beatPlay = true;
                  setTimeout(() => (beatPlay = false), 500);
                  player.togglePlay();
                }}
                title={player.isPlaying ? 'Пауза' : 'Играть'}
              >
                {#if player.isPlaying}
                  <Pause size={22} fill="currentColor" />
                {:else}
                  <Play size={22} fill="currentColor" style="margin-left:2px" />
                {/if}
              </button>
              <button
                class="pc-btn"
                class:anim-wobble={wobbleBtn === 'next'}
                onclick={() => {
                  wobbleBtn = 'next';
                  setTimeout(() => (wobbleBtn = null), 500);
                  player.next();
                }}
                title="Следующий трек"
              >
                <SkipForward size={20} fill="currentColor" />
              </button>
              <button
                class="pc-btn sm"
                class:active={player.repeat !== 'none'}
                class:anim-spin={spinBtn === 'repeat'}
                onclick={toggleRepeat}
                title="Повтор: {player.repeat}"
              >
                <Repeat size={15} />
              </button>
            </div>

            <!-- Bottom-Left: Контекстное меню ••• -->
            <div class="pc-bl">
              <button
                class="pc-btn"
                class:active={menuOpen}
                onclick={(e) => {
                  e.stopPropagation();
                  menuOpen = !menuOpen;
                }}
                title="Ещё"
              >
                <MoreHorizontal size={18} />
              </button>
            </div>

            <!-- Bottom-Center: Текст песни (syncLyricsButton) -->
            <div class="pc-bc">
              <button
                class="pc-btn"
                class:active={sidePanel === 'lyrics'}
                onclick={() => togglePanel('lyrics')}
                title="Текст песни"
              >
                <AlignLeft size={18} />
              </button>
            </div>

            <!-- Bottom-Right: Лайк -->
            <div class="pc-br">
              <LikeButton {track} size={19} variant="circle" />
            </div>
          </div>
        </div>

        <!-- Выпадающее меню ВНЕ .poster-media (чтобы никогда не обрезалось) -->
        {#if menuOpen}
          <div
            class="pc-menu liquid-glass"
            role="menu"
            tabindex="-1"
            onclick={(e) => e.stopPropagation()}
            onkeydown={() => {}}
          >
            <button class="pc-menu-item" onclick={toggleMirror}>
              <ArrowLeftRight size={14} /> Зеркальный режим {mirror ? '✓' : ''}
            </button>
            <button class="pc-menu-item" onclick={openStage}>
              <Sparkles size={14} /> Открыть сцену DrainWave
            </button>
            {#if track.background_video_url}
              <button
                class="pc-menu-item"
                onclick={() => {
                  showVideo = !showVideo;
                  menuOpen = false;
                }}
              >
                <Film size={14} /> Видео-обложка {showVideo ? '✓' : ''}
              </button>
            {/if}
            <button
              class="pc-menu-item"
              onclick={() => {
                menuOpen = false;
                player.copyCurrentTrackName();
              }}
            >
              <Copy size={14} /> Копировать название
            </button>
            {#if track.cover_url}
              <button
                class="pc-menu-item"
                onclick={() => {
                  menuOpen = false;
                  player.downloadCurrentCover();
                }}
              >
                <Download size={14} /> Скачать обложку
              </button>
            {/if}
            <button
              class="pc-menu-item"
              onclick={() => {
                menuOpen = false;
                player.downloadTrack(track);
              }}
            >
              <ArrowDownToLine size={14} /> Скачать трек
            </button>
            <button
              class="pc-menu-item"
              onclick={() => {
                menuOpen = false;
                player.betterInfoOpen = true;
              }}
            >
              <Info size={14} /> BetterInfo
            </button>
            {#if track.source === 'yandex'}
              <button
                class="pc-menu-item danger"
                onclick={() => {
                  menuOpen = false;
                  player.dislikeCurrentTrack();
                }}
              >
                <ThumbsDown size={14} /> Не нравится
              </button>
            {/if}
          </div>
        {/if}
      </div>

      <!-- Центрированные метаданные под постером -->
      {#key swapKey}
        <div class="fs-meta swap-meta">
          <div class="fs-title-line">
            <h2>{track.title}</h2>
            <span class="badge-src {track.source === 'yandex' ? 'ym' : track.source === 'spotify' ? 'sp' : 'sc'}">
              {track.source === 'yandex' ? 'YM' : track.source === 'spotify' ? 'SP' : 'SC'}
            </span>
            {#if track.explicit}
              <span class="badge-e">E</span>
            {/if}
          </div>
          <p>
            {#each track.artists as a, idx}
              <button class="art-link" onclick={() => player.openArtist(track.source, a.id)}>{a.name}</button>{idx < track.artists.length - 1 ? ', ' : ''}
            {/each}
          </p>
        </div>
      {/key}

      <!-- Слайдер прогресса 1-в-1 ChangeTimecode -->
      <div class="fs-timecode" class:dragging={seekDragging}>
        <span class="tc-time tc-start">{formatTime(displayRatio * dur)}</span>
        <div
          class="prog-hit"
          role="slider"
          tabindex="0"
          aria-label="Перемотка"
          aria-valuenow={displayRatio}
          onpointerdown={onSeekDown}
          onpointermove={onSeekMove}
          onpointerup={onSeekUp}
        >
          <div class="prog-trk">
            <div class="prog-fill" style="transform: scaleX({displayRatio});"></div>
          </div>
        </div>
        <span class="tc-time tc-end">{formatTime(dur)}</span>
      </div>

      <!-- Чистые контролы Apple Music под прогресс-баром -->
      <div class="fs-am-controls" role="presentation" onclick={(e) => e.stopPropagation()}>
        <button
          class="am-ctl sm"
          class:active={sidePanel === 'lyrics'}
          onclick={() => togglePanel('lyrics')}
          title="Текст песни"
        >
          <AlignLeft size={16} />
        </button>
        <button
          class="am-ctl"
          onclick={() => {
            wobbleBtn = 'prev';
            setTimeout(() => (wobbleBtn = null), 500);
            player.prev();
          }}
          title="Предыдущий трек"
        >
          <SkipBack size={21} fill="currentColor" />
        </button>
        <button
          class="am-play"
          onclick={() => {
            beatPlay = true;
            setTimeout(() => (beatPlay = false), 500);
            player.togglePlay();
          }}
          title={player.isPlaying ? 'Пауза' : 'Играть'}
        >
          {#if player.isPlaying}
            <Pause size={24} fill="currentColor" />
          {:else}
            <Play size={24} fill="currentColor" style="margin-left:2px" />
          {/if}
        </button>
        <button
          class="am-ctl"
          onclick={() => {
            wobbleBtn = 'next';
            setTimeout(() => (wobbleBtn = null), 500);
            player.next();
          }}
          title="Следующий трек"
        >
          <SkipForward size={21} fill="currentColor" />
        </button>
        <LikeButton {track} size={18} />
      </div>

      <div class="fs-am-vol" role="presentation" onclick={(e) => e.stopPropagation()}>
        <Volume2 size={14} />
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={player.settings?.volume ?? 0.8}
          oninput={(e) => player.setVolume(Number((e.target as HTMLInputElement).value))}
          aria-label="Громкость"
        />
      </div>
    </div>

    <!-- Боковая панель: Текст или Очередь (FullscreenPlayerDesktopContent_additionalContent) -->
    {#if isSplit}
      <div class="fs-additional-pane">
        {#if sidePanel === 'lyrics'}
          <div
            class="fs-lyrics-scroller anim-{lyrAnim}"
            class:user-scrolling={userScrolling}
            bind:this={lyricsBox}
            onwheel={onLyricsWheel}
          >
            {#if player.lyrics?.synced && player.lyrics.lines.length > 0}
              <div class="lyrics-list">
                {#if introCountdown !== null}
                  <div class="lyrics-intro">
                    {#if introCountdown > 0}
                      <span class="intro-cd">{introCountdown}</span>
                    {:else}
                      <span class="intro-dots"><i></i><i></i><i></i></span>
                    {/if}
                  </div>
                {/if}
                {#each player.lyrics.lines as line, i}
                  <button
                    data-line={i}
                    class="fs-line"
                    class:active={i === activeLineIdx}
                    class:inactive={i !== activeLineIdx}
                    onclick={() => {
                      userScrolling = false;
                      player.seek(line.time_ms / 1000);
                    }}
                  >
                    {line.text || '•••'}
                  </button>
                {/each}
              </div>
            {:else if player.lyrics?.plain}
              <div class="lyrics-plain">{player.lyrics.plain}</div>
            {:else}
              <div class="lyrics-empty">Текст для этого трека не найден</div>
            {/if}
            {#if player.lyrics}
              <div class="lyrics-src">
                Источник текста: {player.lyrics.source === 'yandex'
                  ? 'Яндекс Музыка'
                  : player.lyrics.source === 'genius'
                    ? 'Genius'
                    : player.lyrics.source === 'soundcloud-description'
                      ? 'Описание SoundCloud'
                      : 'LRCLIB'}
              </div>
            {/if}
          </div>
        {:else if sidePanel === 'queue'}
          <div class="queue-pane">
            <div class="q-header">Очередь воспроизведения ({player.queue.length})</div>
            <div class="q-scroll">
              {#each player.queue as qt, qi}
                <button
                  class="q-row"
                  class:active={qi === player.queueIndex}
                  onclick={() => player.playTrack(qt, player.queue, qi)}
                >
                  <div class="q-cov">
                    {#if qt.cover_url}<img src={qt.cover_url} alt={qt.title} />{:else}<span>♪</span>{/if}
                  </div>
                  <div class="q-meta">
                    <div class="q-t">{qt.title}</div>
                    <div class="q-a">{qt.artists.map((a) => a.name).join(', ')}</div>
                  </div>
                  <span class="q-d">{formatTime(qt.duration_ms / 1000)}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}

    <!-- Незаметная кнопка быстрого перехода в DrainWave Stage (Ctrl+Shift+B) -->
    <button class="fs-stage-pill" onclick={openStage} title="Сцена DrainWave (Ctrl+Shift+B)">
      <Sparkles size={15} />
    </button>
  </div>
{/if}

<style>
  .fs-root {
    position: fixed;
    inset: 0;
    z-index: 400;
    --poster-size: min(400px, 46vh, 38vw);
    --content-size: calc(var(--poster-size) + 72px);
    background: radial-gradient(65% 65% at 18% 22%, rgba(var(--dw-a), 0.28), transparent 60%),
      radial-gradient(65% 65% at 82% 78%, rgba(var(--dw-b), 0.24), transparent 60%),
      rgba(8, 8, 14, 0.52);
    backdrop-filter: blur(42px) saturate(1.75);
    overflow: hidden;
    isolation: isolate;
    animation: fsIn 0.28s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes fsIn {
    from { opacity: 0; transform: scale(0.985); }
    to { opacity: 1; transform: scale(1); }
  }

  .fs-am-ambient {
    position: absolute;
    inset: -15%;
    z-index: -2;
    background-size: cover;
    background-position: center;
    filter: blur(84px) saturate(1.8) brightness(0.42);
    opacity: 0.38;
    pointer-events: none;
    transform: translate3d(0, 0, 0) scale(1.15);
    animation: amAmbientDrift 28s ease-in-out infinite alternate;
  }

  @keyframes amAmbientDrift {
    0% { transform: translate3d(-2%, -2%, 0) scale(1.14) rotate(0deg); }
    100% { transform: translate3d(2%, 2%, 0) scale(1.22) rotate(5deg); }
  }

  .fs-cover-bg {
    position: absolute;
    inset: -32px;
    width: calc(100% + 64px);
    height: calc(100% + 64px);
    z-index: -1;
    pointer-events: none;
    transition: transform 0.1s linear;
  }

  .fs-grad-bg {
    position: absolute;
    inset: -30%;
    z-index: -1;
    opacity: 0.68;
    pointer-events: none;
    will-change: transform, opacity;
    background:
      radial-gradient(50% 50% at 22% 28%, rgba(var(--dw-a), 0.52), transparent 68%),
      radial-gradient(48% 48% at 78% 72%, rgba(var(--dw-b), 0.45), transparent 68%);
  }

  .fx-none .fs-grad-bg { display: none; }
  .fx-mesh .fs-grad-bg {
    background:
      radial-gradient(42% 42% at 24% 28%, rgba(var(--dw-a), 0.58), transparent 68%),
      radial-gradient(40% 40% at 78% 24%, rgba(var(--dw-b), 0.52), transparent 68%),
      radial-gradient(44% 44% at 68% 76%, rgba(var(--dw-c), 0.42), transparent 70%),
      radial-gradient(36% 36% at 26% 74%, rgba(var(--dw-b), 0.34), transparent 68%);
    animation: dwFsMesh 22s ease-in-out infinite alternate;
  }
  @keyframes dwFsMesh {
    0% { transform: translate3d(-4%, -3%, 0) scale(1) rotate(0deg); }
    50% { transform: translate3d(4%, 3%, 0) scale(1.08) rotate(8deg); }
    100% { transform: translate3d(-2%, 5%, 0) scale(1.03) rotate(-6deg); }
  }
  .fx-aurora .fs-grad-bg {
    background:
      radial-gradient(60% 45% at 32% 28%, rgba(var(--dw-a), 0.42), transparent 72%),
      radial-gradient(60% 45% at 72% 36%, rgba(var(--dw-b), 0.38), transparent 72%),
      radial-gradient(70% 50% at 50% 72%, rgba(var(--dw-c), 0.32), transparent 76%);
    animation: dwFsAurora 18s ease-in-out infinite alternate;
  }
  @keyframes dwFsAurora {
    0% { transform: translate3d(-5%, -2%, 0) rotate(-8deg) scale(1.04); opacity: 0.78; }
    100% { transform: translate3d(5%, 3%, 0) rotate(10deg) scale(1.12); opacity: 1; }
  }
  .fx-pulse .fs-grad-bg {
    inset: -12%;
    background:
      radial-gradient(56% 56% at 50% 50%, rgba(var(--dw-a), 0.56), rgba(var(--dw-b), 0.26) 44%, transparent 74%),
      radial-gradient(85% 85% at 50% 50%, transparent 55%, rgba(var(--dw-b), 0.32) 100%);
    transition: transform 0.08s linear, opacity 0.08s linear;
  }
  .fx-prism .fs-grad-bg {
    background:
      linear-gradient(125deg, transparent 10%, rgba(var(--dw-a), 0.28) 32%, rgba(var(--dw-b), 0.26) 50%, transparent 72%),
      linear-gradient(-40deg, transparent 14%, rgba(var(--dw-c), 0.26) 40%, rgba(var(--dw-a), 0.22) 58%, transparent 80%);
    animation: dwFsPrism 16s ease-in-out infinite alternate;
  }
  @keyframes dwFsPrism {
    0% { transform: translate3d(-7%, -4%, 0) scale(1.04); }
    100% { transform: translate3d(7%, 4%, 0) scale(1.1); }
  }
  .fx-cinema .fs-grad-bg {
    inset: 0;
    background: radial-gradient(48% 54% at 32% 48%, rgba(var(--dw-a), 0.42), rgba(var(--dw-b), 0.18) 46%, transparent 74%);
    box-shadow: inset 0 0 190px 45px rgba(0, 0, 0, 0.82);
  }
  .fx-sunset .fs-grad-bg {
    inset: 0;
    background:
      radial-gradient(75% 48% at 50% 100%, rgba(var(--dw-c), 0.46), rgba(var(--dw-b), 0.24) 48%, transparent 76%),
      radial-gradient(38% 38% at 50% 76%, rgba(var(--dw-b), 0.36), transparent 68%),
      linear-gradient(180deg, rgba(6, 5, 14, 0.42) 0%, transparent 45%, rgba(var(--dw-a), 0.24) 100%);
  }

  .fs-top-drag {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 76px;
    z-index: 20;
  }

  .fs-close-btn {
    position: fixed;
    top: 40px;
    right: 36px;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.1);
    backdrop-filter: saturate(180%) blur(14px);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.18s ease, background-color 0.18s ease;
  }
  .fs-close-btn:hover {
    background: rgba(255, 255, 255, 0.22);
    transform: scale(1.06);
  }

  .fs-stage-pill {
    position: fixed;
    right: 36px;
    bottom: 24px;
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.08);
    backdrop-filter: blur(12px);
    color: rgba(255, 255, 255, 0.72);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    z-index: 20;
    opacity: 0.45;
    transition: opacity 0.2s ease, transform 0.2s ease, background-color 0.2s ease;
  }
  .fs-stage-pill:hover {
    opacity: 1;
    transform: scale(1.08);
    background: rgba(var(--dw-b), 0.35);
    color: #fff;
  }

  /* ── 1-в-1 геометрия FullscreenPlayerDesktopContent ── */
  .fs-content-pane {
    position: absolute;
    top: 50%;
    left: 0;
    width: var(--content-size);
    display: flex;
    flex-direction: column;
    align-items: center;
    z-index: 5;
    will-change: transform;
    --pane-y: 0px;
    transform: translate3d(calc(50vw - var(--content-size) / 2), calc(-50% + var(--pane-y)), 0);
    transition: transform 0.65s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .fs-root.controls-hidden .fs-content-pane {
    --pane-y: 28px;
  }

  .fs-root.is-split .fs-content-pane {
    transform: translate3d(calc(25vw - var(--content-size) / 2), calc(-50% + var(--pane-y)), 0);
  }

  .fs-root.is-split.is-mirror .fs-content-pane {
    transform: translate3d(calc(75vw - var(--content-size) / 2), calc(-50% + var(--pane-y)), 0);
  }

  .poster-box {
    position: relative;
    width: var(--poster-size);
    height: var(--poster-size);
    overflow: visible;
    transition: transform 0.55s cubic-bezier(0.34, 1.56, 0.64, 1);
    will-change: transform;
  }

  .poster-box.paused .poster-media {
    box-shadow:
      0 14px 36px -12px rgba(0, 0, 0, 0.68),
      0 0 0 1px rgba(255, 255, 255, 0.12);
  }

  .poster-media {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 20px;
    overflow: hidden;
    box-shadow:
      0 32px 90px -16px rgba(var(--dw-a), 0.55),
      0 22px 50px rgba(0, 0, 0, 0.72),
      0 0 0 1px rgba(255, 255, 255, 0.15);
  }

  .poster-img,
  .poster-video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    border-radius: 20px;
    display: block;
  }

  .poster-video {
    position: absolute;
    inset: 0;
    opacity: 0;
    transition: opacity 0.3s ease;
  }
  .poster-video.ready {
    opacity: 1;
  }

  .no-art {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 72px;
    background: rgba(255, 255, 255, 0.06);
  }

  /* 3x3 оверлей кнопок только при наведении на постер */
  .poster-controls {
    position: absolute;
    inset: 0;
    z-index: 4;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    grid-template-rows: 1fr auto 1fr;
    padding: 16px;
    background: radial-gradient(circle, rgba(0, 0, 0, 0.25) 0%, rgba(0, 0, 0, 0.54) 100%);
    opacity: 0;
    pointer-events: none;
    cursor: pointer;
    transition: opacity 0.22s ease;
  }

  .poster-box:hover .poster-controls,
  .poster-box:focus-within .poster-controls,
  .poster-controls.menu-open {
    opacity: 1;
    pointer-events: auto;
  }

  .pc-tl { grid-column: 1; grid-row: 1; }
  .pc-tr { grid-column: 3; grid-row: 1; display: flex; justify-content: flex-end; align-items: flex-start; }
  .pc-center { grid-column: 1 / 4; grid-row: 2; display: flex; align-items: center; justify-content: center; gap: 10px; }
  .pc-bl { grid-column: 1; grid-row: 3; display: flex; align-items: flex-end; }
  .pc-bc { grid-column: 2; grid-row: 3; display: flex; align-items: flex-end; justify-content: center; }
  .pc-br { grid-column: 3; grid-row: 3; display: flex; align-items: flex-end; justify-content: flex-end; }

  .pc-btn {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    border: none;
    background: rgba(255, 255, 255, 0.14);
    backdrop-filter: blur(10px);
    color: rgba(255, 255, 255, 0.92);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.16s ease, background-color 0.16s ease, color 0.16s ease;
  }
  .pc-btn.sm {
    width: 32px;
    height: 32px;
  }
  .pc-btn:hover {
    background: rgba(255, 255, 255, 0.26);
    transform: scale(1.06);
    color: #fff;
  }
  .pc-btn.active {
    background: rgba(255, 255, 255, 0.28);
    color: rgb(var(--dw-b));
  }

  .pc-play {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    border: none;
    background: rgba(255, 255, 255, 0.22);
    backdrop-filter: blur(12px);
    color: #fff;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1), background-color 0.18s ease;
  }
  .pc-play:hover {
    background: rgba(255, 255, 255, 0.34);
    transform: scale(1.06);
  }

  .pc-menu {
    position: absolute;
    left: 16px;
    bottom: 64px;
    min-width: 224px;
    padding: 6px;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 30;
  }

  .pc-menu-item {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 8px 11px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: rgba(255, 255, 255, 0.92);
    font-size: 12.5px;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pc-menu-item:hover { background: rgba(255, 255, 255, 0.12); }
  .pc-menu-item.danger:hover { background: rgba(239, 68, 68, 0.22); color: #fca5a5; }

  .fs-meta {
    width: 100%;
    max-width: var(--poster-size);
    text-align: center;
    padding-top: 22px;
    padding-bottom: 12px;
  }
  .fs-title-line {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-width: 0;
  }
  .fs-meta h2 {
    font-size: 22px;
    font-weight: 800;
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .badge-e {
    font-size: 10px;
    font-weight: 800;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.16);
    color: rgba(255, 255, 255, 0.85);
    flex-shrink: 0;
  }
  .fs-meta p {
    font-size: 14.5px;
    color: hsla(0, 0%, 86%, 0.56);
    margin-top: 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .art-link { background: none; border: none; color: inherit; font: inherit; cursor: pointer; padding: 0; }
  .art-link:hover { color: #fff; text-decoration: underline; }

  /* 1-в-1 ChangeTimecode */
  .fs-timecode {
    width: var(--poster-size);
    display: grid;
    align-items: center;
    grid-template: 'start slider end' auto / min-content 1fr min-content;
    column-gap: 10px;
  }
  .fs-root.is-split .fs-timecode {
    grid-template: 'slider slider slider' auto 'start auto end' auto / min-content 1fr min-content;
    row-gap: 6px;
    column-gap: 0;
  }

  .tc-time {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.56);
    font-variant-numeric: tabular-nums;
    opacity: 0;
    transition: opacity 0.2s ease;
  }
  .fs-timecode:hover .tc-time,
  .fs-timecode.dragging .tc-time,
  .fs-root.is-split .tc-time {
    opacity: 1;
  }
  .tc-start { grid-area: start; }
  .tc-end { grid-area: end; justify-self: end; }

  .prog-hit {
    grid-area: slider;
    width: 100%;
    padding: 8px 0;
    cursor: pointer;
  }
  .prog-trk {
    height: 4px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.22);
    overflow: hidden;
    transition: height 0.15s ease;
  }
  .prog-hit:hover .prog-trk,
  .fs-timecode.dragging .prog-trk {
    height: 6px;
  }
  .prog-fill {
    width: 100%;
    height: 100%;
    transform-origin: left center;
    background: #fff;
  }

  .fs-am-controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 18px;
    margin-top: 16px;
    transition: opacity 0.38s ease, transform 0.42s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .fs-root.controls-hidden .fs-am-controls,
  .fs-root.controls-hidden .fs-am-vol {
    opacity: 0;
    transform: translateY(14px);
    pointer-events: none;
  }

  .am-ctl {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.8);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.16s ease, color 0.16s ease, background-color 0.16s ease;
  }
  .am-ctl:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
    transform: scale(1.06);
  }
  .am-ctl.active {
    color: rgb(var(--dw-b));
    background: rgba(255, 255, 255, 0.12);
  }

  .am-play {
    width: 52px;
    height: 52px;
    border-radius: 50%;
    border: none;
    background: rgba(255, 255, 255, 0.18);
    backdrop-filter: blur(12px);
    color: #fff;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: 0 8px 24px -8px rgba(0, 0, 0, 0.6), inset 0 1px 0 rgba(255, 255, 255, 0.28);
    transition: transform 0.2s cubic-bezier(0.34, 1.56, 0.64, 1), background-color 0.16s ease;
  }
  .am-play:hover {
    background: rgba(255, 255, 255, 0.28);
    transform: scale(1.08);
  }

  .fs-am-vol {
    display: flex;
    align-items: center;
    gap: 10px;
    width: min(220px, var(--poster-size));
    margin-top: 12px;
    color: rgba(255, 255, 255, 0.6);
    opacity: 0.72;
    transition: opacity 0.2s ease;
  }
  .fs-am-vol:hover {
    opacity: 1;
  }
  .fs-am-vol input[type='range'] {
    flex: 1;
    height: 4px;
    accent-color: #fff;
    cursor: pointer;
  }

  /* ── Дополнительная панель (Текст / Очередь) ── */
  .fs-additional-pane {
    position: absolute;
    top: 56px;
    bottom: 28px;
    left: 50vw;
    width: 47vw;
    z-index: 4;
    animation: addFadeIn 0.55s cubic-bezier(0.16, 1, 0.3, 1);
  }
  .fs-root.is-mirror .fs-additional-pane {
    left: 3vw;
  }
  @keyframes addFadeIn {
    from { opacity: 0; transform: translateY(10px); }
    to { opacity: 1; transform: none; }
  }

  .fs-lyrics-scroller {
    position: relative;
    height: 100%;
    overflow-x: hidden;
    overflow-y: auto;
    padding: 0 24px;
    mask-image: linear-gradient(to bottom, transparent 0%, #000 14%, #000 86%, transparent 100%);
    -webkit-mask-image: linear-gradient(to bottom, transparent 0%, #000 14%, #000 86%, transparent 100%);
  }

  .lyrics-list {
    display: flex;
    flex-direction: column;
    gap: 26px;
    padding: 42vh 6%;
  }

  .lyrics-intro {
    display: flex;
    justify-content: center;
    align-items: center;
    min-height: 40px;
  }
  .intro-cd {
    font-size: 32px;
    font-weight: 900;
    color: #fff;
    text-shadow: 0 0 24px var(--dw-glowc);
  }
  .intro-dots {
    display: inline-flex;
    gap: 8px;
  }
  .intro-dots i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.72);
    animation: introDot 1.2s ease-in-out infinite;
  }
  .intro-dots i:nth-child(2) { animation-delay: 0.2s; }
  .intro-dots i:nth-child(3) { animation-delay: 0.4s; }
  @keyframes introDot {
    0%, 100% { opacity: 0.3; transform: scale(0.85); }
    50% { opacity: 1; transform: scale(1.15); }
  }

  .fs-line {
    background: none;
    border: none;
    display: block;
    width: 100%;
    max-width: 86%;
    margin: 0 auto;
    text-align: center;
    font-family: 'SF Pro Display', 'Segoe UI Variable Display', 'Segoe UI', system-ui, sans-serif;
    font-size: clamp(28px, 2.75vw, 44px);
    font-weight: 800;
    letter-spacing: -0.022em;
    line-height: 1.24;
    text-wrap: balance;
    overflow-wrap: break-word;
    color: #fff;
    cursor: pointer;
    opacity: 0.24;
    filter: blur(1.3px);
    transform-origin: center center;
    transition: transform 0.52s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.42s ease, filter 0.42s ease;
  }

  .fs-lyrics-scroller:hover .fs-line,
  .fs-lyrics-scroller.user-scrolling .fs-line {
    filter: none !important;
    opacity: 0.78;
  }

  .fs-line.active {
    opacity: 1 !important;
    filter: none !important;
    color: #fff !important;
    transform: scale(1.13);
    text-shadow: 0 0 34px var(--dw-glowc), 0 2px 22px rgba(0, 0, 0, 0.65);
  }

  .lp-pulse .fs-line.active {
    transform: scale(calc(1.13 + var(--dw-fp, 0) * 0.03));
    text-shadow: 0 0 28px var(--dw-glowc);
  }

  .anim-spring .fs-line { transform: scale(0.92); }
  .anim-spring .fs-line.active { transform: scale(1.13); }

  .anim-wave .fs-line { transform: scale(0.92); }
  .anim-wave .fs-line.active {
    transform: scale(1.12);
    background: linear-gradient(105deg, rgba(255, 255, 255, 0.92) 30%, #fff 50%, rgb(var(--dw-b)) 65%, rgba(255, 255, 255, 0.95) 80%);
    background-size: 240% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    animation: dwFsWaveSweep 0.95s cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  @keyframes dwFsWaveSweep { from { background-position: 100% 0; } to { background-position: 0% 0; } }

  .anim-cinema .fs-line { opacity: 0.2; filter: blur(1.8px); transform: scale(0.91); }
  .anim-cinema .fs-line.active { transform: scale(1.13); }

  .anim-neon .fs-line { position: relative; padding-bottom: 8px; transform: scale(0.92); }
  .anim-neon .fs-line::after {
    content: '';
    position: absolute;
    left: 50%;
    bottom: 0;
    width: 42%;
    height: 3px;
    border-radius: 99px;
    background: linear-gradient(90deg, rgb(var(--dw-b)), rgb(var(--dw-a)));
    box-shadow: 0 0 16px rgba(var(--dw-a), 0.9);
    opacity: 0;
    transform: translateX(-50%) scaleX(0);
    transition: transform 0.28s cubic-bezier(0.22, 1.22, 0.36, 1), opacity 0.18s ease;
  }
  .anim-neon .fs-line.active { transform: scale(1.12); }
  .anim-neon .fs-line.active::after { opacity: 1; transform: translateX(-50%) scaleX(1); }

  .anim-clean .fs-line { transform: scale(0.94); }
  .anim-clean .fs-line.active { transform: scale(1.11); }

  .lyrics-plain { padding: 48px 0; white-space: pre-wrap; font-size: 18px; line-height: 1.65; color: rgba(255, 255, 255, 0.85); text-align: center; }
  .lyrics-empty { height: 100%; display: flex; align-items: center; justify-content: center; font-size: 16px; color: rgba(255, 255, 255, 0.45); }
  .lyrics-src { margin-top: 24px; padding-bottom: 36px; text-align: center; font-size: 11px; color: rgba(255, 255, 255, 0.4); }

  .queue-pane {
    height: 100%;
    padding: 18px;
    border-radius: 20px;
    background: rgba(0, 0, 0, 0.28);
    border: 1px solid rgba(255, 255, 255, 0.1);
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .q-header { font-size: 15px; font-weight: 800; padding: 0 4px; }
  .q-scroll { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  .q-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 9px;
    border-radius: 10px;
    border: none;
    background: transparent;
    color: #fff;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }
  .q-row:hover { background: rgba(255, 255, 255, 0.08); }
  .q-row.active { background: rgba(var(--dw-b), 0.22); }
  .q-cov {
    width: 38px;
    height: 38px;
    border-radius: 8px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .q-cov img { width: 100%; height: 100%; object-fit: cover; }
  .q-meta { flex: 1; min-width: 0; }
  .q-t { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .q-a { font-size: 11.5px; color: rgba(255, 255, 255, 0.58); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .q-d { font-size: 11px; color: rgba(255, 255, 255, 0.48); font-variant-numeric: tabular-nums; }
</style>
