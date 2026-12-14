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
    Info,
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
  let menuOpen = $state(false);
  let controlsActive = $state(false);
  let seekDragging = $state(false);
  let seekPreviewRatio = $state<number | null>(null);

  let spinBtn = $state<'shuffle' | 'repeat' | null>(null);
  let wobbleBtn = $state<'prev' | 'next' | 'queue' | null>(null);
  let beatPlay = $state(false);

  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let lastTrackId = '';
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

  const displayRatio = $derived(seekPreviewRatio ?? progressRatio);
  const controlsVisible = $derived(controlsActive || !player.isPlaying || menuOpen);

  // Track change reset & cover swap trigger
  $effect(() => {
    const id = track?.id ?? '';
    if (id && id !== lastTrackId) {
      lastTrackId = id;
      swapKey += 1;
      if (userPanelOverride !== 'queue') userPanelOverride = null;
      menuOpen = false;
    }
  });

  // Pre-bake blurred cover for Fullscreen cover-bg mode (0ms per frame!)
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

  // Bug-free lyrics centering inside lyricsBox ONLY (never scrolls parent/fs-root!)
  $effect(() => {
    if (player.fullscreenOpen && sidePanel === 'lyrics' && activeLineIdx >= 0 && lyricsBox) {
      const el = lyricsBox.querySelector(`[data-line="${activeLineIdx}"]`) as HTMLElement | null;
      if (el) {
        const targetTop = Math.max(0, el.offsetTop - lyricsBox.clientHeight / 2 + el.offsetHeight / 2);
        lyricsBox.scrollTo({ top: targetTop, behavior: 'smooth' });
      }
    }
  });

  $effect(() => {
    document.documentElement.classList.toggle('dw-fsopen', player.fullscreenOpen);
  });

  function pokeControls() {
    controlsActive = true;
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(() => {
      controlsActive = false;
    }, 1700);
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
    style="--dw-fp: {bass}; --dw-glowc: {glowColor};"
    role="dialog"
    tabindex="-1"
    onmousemove={pokeControls}
    onclick={() => (menuOpen = false)}
    onkeydown={(e) => e.key === 'Escape' && (player.fullscreenOpen = false)}
  >
    {#if bgMode === 'cover' && track.cover_url}
      <canvas
        bind:this={fsCoverCanvas}
        class="fs-cover-bg"
        style="transform: scale({1.1 + bass * 0.05});"
      ></canvas>
    {:else}
      <div
        class="fs-grad-bg"
        style={bgStyle === 'pulse' ? `transform: scale(${1 + bass * 0.22}); opacity: ${0.52 + bass * 0.48};` : ''}
      ></div>
    {/if}

    <!-- Полоса перетаскивания окна + кнопка закрытия справа сверху (как в ЯМ) -->
    <div class="fs-top-drag" role="presentation" onmousedown={startWindowDrag}>
      <button
        class="fs-close-btn"
        onclick={() => (player.fullscreenOpen = false)}
        title="Свернуть плеер (Esc)"
      >
        <X size={18} />
      </button>
    </div>

    <div
      class="fs-stage-layout"
      class:centered={sidePanel === 'none'}
      class:mirror={sidePanel !== 'none' && mirror}
    >
      <div class="fs-poster-pane">
        <!-- Постер с 3x3 оверлеем управления как в десктопной Яндекс Музыке -->
        <div
          class="poster-box"
          style="transform: scale({coverPulse ? 1 + bass * 0.04 : 1});"
        >
          {#key swapKey}
            {#if track.cover_url}
              <img class="poster-img swap-cover" src={track.cover_url.replace('400x400', '1000x1000')} alt={track.title} />
            {:else}
              <div class="no-art">♪</div>
            {/if}
          {/key}

          {#if showVideo && track.background_video_url}
            <video
              class="poster-video"
              src={track.background_video_url}
              autoplay
              loop
              muted
              playsinline
            ></video>
          {/if}

          <div
            class="poster-controls"
            class:visible={controlsVisible}
            role="presentation"
            onclick={(e) => {
              if (e.target === e.currentTarget) player.togglePlay();
            }}
          >
            <!-- Top-Left: DrainWave Stage & Video toggle -->
            <div class="pc-tl">
              <button class="pc-btn" onclick={openStage} title="Сцена DrainWave (Ctrl+Shift+B)">
                <Sparkles size={17} />
              </button>
              {#if track.background_video_url}
                <button
                  class="pc-btn"
                  class:active={showVideo}
                  onclick={() => (showVideo = !showVideo)}
                  title="Видео-обложка трека"
                >
                  <Film size={17} />
                </button>
              {/if}
            </div>

            <!-- Top-Right: Queue toggle (как playQueueButton в ЯМ) -->
            <div class="pc-tr">
              <button
                class="pc-btn"
                class:active={sidePanel === 'queue'}
                class:anim-wobble={wobbleBtn === 'queue'}
                onclick={() => togglePanel('queue')}
                title="Очередь"
              >
                <ListOrdered size={18} />
              </button>
            </div>

            <!-- Center: Sonata Transport Controls -->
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
                <Shuffle size={16} />
              </button>
              <button
                class="pc-btn"
                class:anim-wobble={wobbleBtn === 'prev'}
                onclick={() => {
                  wobbleBtn = 'prev';
                  setTimeout(() => (wobbleBtn = null), 500);
                  player.prev();
                }}
                title="Назад"
              >
                <SkipBack size={21} fill="currentColor" />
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
                  <Pause size={24} fill="currentColor" />
                {:else}
                  <Play size={24} fill="currentColor" style="margin-left:2px" />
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
                title="Вперёд"
              >
                <SkipForward size={21} fill="currentColor" />
              </button>
              <button
                class="pc-btn sm"
                class:active={player.repeat !== 'none'}
                class:anim-spin={spinBtn === 'repeat'}
                onclick={toggleRepeat}
                title="Повтор: {player.repeat}"
              >
                <Repeat size={16} />
              </button>
            </div>

            <!-- Bottom-Left: Context Menu ••• (как menuWrapper в ЯМ) -->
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
                      player.betterInfoOpen = true;
                    }}
                  >
                    <Info size={14} /> BetterInfo / FckCensor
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

            <!-- Bottom-Center: SyncLyrics toggle (как syncLyricsButton в ЯМ) -->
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

            <!-- Bottom-Right: Like Button (как likeButton в ЯМ) -->
            <div class="pc-br">
              {#if track.source === 'yandex'}
                <LikeButton {track} size={19} variant="circle" />
              {/if}
            </div>
          </div>
        </div>

        <!-- Метаданные по центру под постером (1-в-1 как в ЯМ) -->
        {#key swapKey}
          <div class="fs-meta swap-meta">
            <div class="fs-title-line">
              <h2>{track.title}</h2>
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

        <!-- Слайдер прогресса шириной строго в постер -->
        <div class="fs-prog-wrap">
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
          <div class="prog-times">
            <span>{formatTime(displayRatio * dur)}</span>
            <span>{formatTime(dur)}</span>
          </div>
        </div>
      </div>

      {#if sidePanel === 'lyrics'}
        <div class="fs-side-pane anim-{lyrAnim}" bind:this={lyricsBox}>
          {#if player.lyrics?.synced && player.lyrics.lines.length > 0}
            <div class="lyrics-list">
              {#each player.lyrics.lines as line, i}
                <button
                  data-line={i}
                  class="fs-line"
                  class:active={i === activeLineIdx}
                  class:inactive={i !== activeLineIdx}
                  onclick={() => player.seek(line.time_ms / 1000)}
                >
                  <span>{line.text || '•••'}</span>
                  {#if player.addons.lyrics_translation.enabled && line.translation}
                    <small class="fs-line-translation">{line.translation}</small>
                  {/if}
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
        <div class="fs-side-pane queue-pane">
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
  </div>
{/if}

<style>
  .fs-root {
    position: fixed;
    inset: 0;
    z-index: 400;
    --poster-size: min(390px, 46vh, 38vw);
    background: radial-gradient(65% 65% at 18% 22%, rgba(var(--dw-a), 0.44), transparent 60%),
      radial-gradient(65% 65% at 82% 78%, rgba(var(--dw-b), 0.38), transparent 60%),
      #08080e;
    overflow: hidden;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    padding: 52px 56px 28px;
    animation: fsIn 0.28s cubic-bezier(0.16, 1, 0.3, 1);
  }

  @keyframes fsIn {
    from { opacity: 0; transform: scale(0.985); }
    to { opacity: 1; transform: scale(1); }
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
    pointer-events: auto;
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

  .fs-stage-layout {
    position: relative;
    z-index: 5;
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 48px;
    align-items: center;
    transition: all 0.35s cubic-bezier(0.16, 1, 0.3, 1);
  }

  .fs-stage-layout.centered {
    grid-template-columns: 1fr;
    justify-items: center;
  }

  .fs-stage-layout.mirror .fs-poster-pane { order: 2; }
  .fs-stage-layout.mirror .fs-side-pane { order: 1; }

  .fs-poster-pane {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
    width: var(--poster-size);
    margin: 0 auto;
  }

  .poster-box {
    position: relative;
    width: var(--poster-size);
    height: var(--poster-size);
    border-radius: 20px;
    overflow: hidden;
    box-shadow:
      0 32px 90px -16px rgba(var(--dw-a), 0.55),
      0 22px 50px rgba(0, 0, 0, 0.72),
      0 0 0 1px rgba(255, 255, 255, 0.15);
    transition: transform 0.1s linear;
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

  /* 1-в-1 3x3 оверлей управления на постере как FullscreenPlayerDesktopControls */
  .poster-controls {
    position: absolute;
    inset: 0;
    z-index: 4;
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    grid-template-rows: 1fr auto 1fr;
    padding: 16px;
    background: radial-gradient(circle, rgba(0, 0, 0, 0.32) 0%, rgba(0, 0, 0, 0.56) 100%);
    opacity: 0;
    cursor: pointer;
    transition: opacity 0.22s ease;
  }

  .poster-box:hover .poster-controls,
  .poster-controls.visible {
    opacity: 1;
  }

  .pc-tl {
    grid-column: 1;
    grid-row: 1;
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }

  .pc-tr {
    grid-column: 3;
    grid-row: 1;
    display: flex;
    align-items: flex-start;
    justify-content: flex-end;
  }

  .pc-center {
    grid-column: 1 / 4;
    grid-row: 2;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }

  .pc-bl {
    position: relative;
    grid-column: 1;
    grid-row: 3;
    display: flex;
    align-items: flex-end;
  }

  .pc-bc {
    grid-column: 2;
    grid-row: 3;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }

  .pc-br {
    grid-column: 3;
    grid-row: 3;
    display: flex;
    align-items: flex-end;
    justify-content: flex-end;
  }

  .pc-btn {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(18, 18, 26, 0.58);
    backdrop-filter: blur(12px);
    color: rgba(255, 255, 255, 0.92);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.18s ease, background-color 0.18s ease, color 0.18s ease;
  }
  .pc-btn.sm {
    width: 34px;
    height: 34px;
  }
  .pc-btn:hover {
    background: rgba(255, 255, 255, 0.22);
    transform: scale(1.07);
    color: #fff;
  }
  .pc-btn.active {
    background: rgba(var(--dw-b), 0.45);
    border-color: rgba(var(--dw-b), 0.78);
    color: #fff;
  }

  .pc-play {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    border: none;
    background: #fff;
    color: #0b0b12;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    transition: transform 0.18s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .pc-play:hover {
    transform: scale(1.08);
  }

  .pc-menu {
    position: absolute;
    left: 0;
    bottom: 50px;
    min-width: 220px;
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
    color: rgba(255, 255, 255, 0.9);
    font-size: 12.5px;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pc-menu-item:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .pc-menu-item.danger:hover {
    background: rgba(239, 68, 68, 0.2);
    color: #fca5a5;
  }

  /* Центрированные метаданные под постером (как FullscreenPlayerDesktopContent_meta) */
  .fs-meta {
    width: var(--poster-size);
    text-align: center;
    margin-top: 8px;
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
    color: rgba(255, 255, 255, 0.62);
    margin-top: 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .art-link {
    background: none;
    border: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
    padding: 0;
  }
  .art-link:hover {
    color: #fff;
    text-decoration: underline;
  }

  .fs-prog-wrap {
    width: var(--poster-size);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .prog-hit { width: 100%; padding: 6px 0; cursor: pointer; }
  .prog-trk { height: 4px; border-radius: 99px; background: rgba(255, 255, 255, 0.22); overflow: hidden; transition: height 0.15s ease; }
  .prog-hit:hover .prog-trk { height: 6px; }
  .prog-fill { width: 100%; height: 100%; transform-origin: left center; background: #fff; }
  .prog-times {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.56);
    font-variant-numeric: tabular-nums;
  }

  .fs-side-pane {
    position: relative;
    height: 100%;
    max-height: 78vh;
    overflow-y: auto;
    padding: 0 24px;
    scroll-behavior: smooth;
    mask-image: linear-gradient(to bottom, transparent 0%, #000 14%, #000 86%, transparent 100%);
    -webkit-mask-image: linear-gradient(to bottom, transparent 0%, #000 14%, #000 86%, transparent 100%);
  }

  .fs-side-pane.queue-pane {
    mask-image: none;
    -webkit-mask-image: none;
    padding: 16px;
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

  .lyrics-list {
    display: flex;
    flex-direction: column;
    gap: 20px;
    padding: 36vh 0;
  }

  .fs-line {
    background: none;
    border: none;
    text-align: center;
    font-family: "SF Pro Display", "Segoe UI Variable Display", "Segoe UI", system-ui, sans-serif;
    font-size: clamp(24px, 2.25vw, 38px);
    font-weight: 800;
    letter-spacing: -0.02em;
    line-height: 1.28;
    text-wrap: balance;
    color: #fff;
    cursor: pointer;
    opacity: 0.24;
    transform-origin: center center;
    transition: transform 0.36s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.26s ease, filter 0.26s ease;
  }

  .fs-line-translation {
    display: block;
    margin-top: 5px;
    font-size: clamp(12px, 1vw, 18px);
    font-weight: 500;
    line-height: 1.35;
    letter-spacing: 0;
    color: rgba(235, 240, 255, 0.68);
  }

  .fs-side-pane:hover .fs-line {
    filter: none !important;
    opacity: 0.78;
  }

  .fs-line.active {
    opacity: 1 !important;
    filter: none !important;
    color: #fff !important;
    text-shadow: 0 0 28px var(--dw-glowc), 0 2px 18px rgba(0, 0, 0, 0.6);
  }

  .lp-pulse .fs-line.active {
    transform: scale(calc(1 + var(--dw-fp, 0) * 0.035));
    text-shadow: 0 0 24px var(--dw-glowc);
  }

  .anim-spring .fs-line { transform: scale(0.88); }
  .anim-spring .fs-line.active { transform: scale(1.15); }

  .anim-wave .fs-line { transform: scale(0.88); }
  .anim-wave .fs-line.active {
    transform: scale(1.14);
    background: linear-gradient(105deg, rgba(255, 255, 255, 0.92) 30%, #fff 50%, rgb(var(--dw-b)) 65%, rgba(255, 255, 255, 0.95) 80%);
    background-size: 240% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
    animation: dwFsWaveSweep 0.95s cubic-bezier(0.2, 0.8, 0.2, 1) both;
  }
  @keyframes dwFsWaveSweep {
    from { background-position: 100% 0; }
    to { background-position: 0% 0; }
  }

  .anim-cinema .fs-line { opacity: 0.2; filter: blur(1.8px); transform: scale(0.88); }
  .anim-cinema .fs-line.active { transform: scale(1.16); }

  .anim-neon .fs-line { position: relative; padding-bottom: 8px; transform: scale(0.88); }
  .anim-neon .fs-line::after {
    content: "";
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
  .anim-neon .fs-line.active { transform: scale(1.14); }
  .anim-neon .fs-line.active::after { opacity: 1; transform: translateX(-50%) scaleX(1); }

  .anim-clean .fs-line { transform: scale(0.92); }
  .anim-clean .fs-line.active { transform: scale(1.1); }

  .lyrics-plain { padding: 48px 0; white-space: pre-wrap; font-size: 18px; line-height: 1.65; color: rgba(255, 255, 255, 0.85); text-align: center; }
  .lyrics-empty { height: 100%; display: flex; align-items: center; justify-content: center; font-size: 16px; color: rgba(255, 255, 255, 0.45); }
  .lyrics-src { margin-top: 24px; padding-bottom: 36px; text-align: center; font-size: 11px; color: rgba(255, 255, 255, 0.4); }
</style>
