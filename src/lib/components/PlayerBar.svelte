<script lang="ts">
  import {
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Shuffle,
    Repeat,
    Repeat1,
    ThumbsDown,
    Copy,
    Check,
    Download,
    ArrowDownToLine,
    Sliders,
    Info,
    Maximize2,
    Sparkles,
    Eye,
    Volume1,
    Volume2,
    VolumeX,
    ListOrdered,
    AlignLeft,
    PictureInPicture2,
    MoreHorizontal,
    Share2,
    RefreshCw,
  } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
  import { thumbCover } from '../utils/covers';
  import LikeButton from './LikeButton.svelte';

  let seeking = $state(false);
  let seekPreview = $state(0);
  let copied = $state(false);
  let dlDrop = $state(false);
  let spinBtn = $state<'shuffle' | 'repeat' | null>(null);
  let wobbleBtn = $state<'prev' | 'next' | 'queue' | null>(null);
  let beatPlay = $state(false);
  let lastTrackId = '';
  let swapKey = $state(0);

  let titleBox: HTMLDivElement | undefined = $state();
  let titleOverflow = $state(false);
  let moreOpen = $state(false);
  let volHover = $state(false);
  let volLeaveTimer: ReturnType<typeof setTimeout> | null = null;
  let volDragging = $state(false);

  function onVolEnter() {
    if (volLeaveTimer) {
      clearTimeout(volLeaveTimer);
      volLeaveTimer = null;
    }
    volHover = true;
  }

  function onVolLeave() {
    if (volLeaveTimer) clearTimeout(volLeaveTimer);
    volLeaveTimer = setTimeout(() => {
      volHover = false;
      volLeaveTimer = null;
    }, 180);
  }
  let volWheelActive = $state(false);
  let volWheelTimer: ReturnType<typeof setTimeout> | null = null;

  const volValue = $derived(player.settings?.volume ?? 0.8);
  const volPct = $derived(Math.round(volValue * 100));
  const volOpen = $derived(volHover || volDragging || volWheelActive);

  $effect(() => {
    if (!volDragging) return;
    const stop = () => { volDragging = false; };
    window.addEventListener('pointerup', stop);
    window.addEventListener('blur', stop);
    return () => {
      window.removeEventListener('pointerup', stop);
      window.removeEventListener('blur', stop);
    };
  });
  let moreBtn: HTMLButtonElement | undefined = $state();
  let morePos = $state({ right: 12, bottom: 80 });

  function toggleMore() {
    if (!moreOpen && moreBtn) {
      const r = moreBtn.getBoundingClientRect();
      morePos = {
        right: Math.max(8, Math.round(window.innerWidth - r.right)),
        bottom: Math.max(8, Math.round(window.innerHeight - r.top + 6)),
      };
    }
    moreOpen = !moreOpen;
  }

  // Portal action: renders the menu directly under <body> instead of inside the
  // player bar. The player bar has its own backdrop-filter, which makes it a
  // "backdrop root" — a nested backdrop-filter cannot blur what's behind it
  // (the track list). Teleporting to <body> makes the blur real.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  $effect(() => {
    if (!moreOpen) return;
    const close = () => {
      moreOpen = false;
    };
    const onDown = (e: PointerEvent) => {
      const tg = e.target as HTMLElement | null;
      if (tg?.closest('.pb-more-menu, .pb-more-wrap')) return;
      moreOpen = false;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        moreOpen = false;
      }
    };
    window.addEventListener('resize', close);
    window.addEventListener('pointerdown', onDown, true);
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('resize', close);
      window.removeEventListener('pointerdown', onDown, true);
      window.removeEventListener('keydown', onKey, true);
    };
  });
  let showSourceBadge = $state(false);

  const track = $derived(player.currentTrack);
  const slopless = $derived(track ? (track.slopless ?? player.sloplessMap[track.id]) : undefined);
  const qualityBadge = $derived(
    player.settings?.audio_quality === 'lossless'
      ? 'FLAC'
      : player.settings?.audio_quality === 'normal'
        ? '192'
        : '320'
  );

  $effect(() => {
    const id = track?.id ?? '';
    if (id !== lastTrackId) {
      lastTrackId = id;
      if (id) swapKey += 1;
      titleOverflow = false;
      seeking = false;
    }
    const _t = track?.title;
    requestAnimationFrame(() => {
      if (titleBox) {
        titleOverflow = titleBox.scrollWidth > titleBox.clientWidth + 2;
      } else {
        titleOverflow = false;
      }
    });
  });
  const progress = $derived(seeking ? seekPreview : player.telemetry.position_sec);
  const duration = $derived(
    player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 0)
  );

  const dw = $derived(player.addons.drainwave);
  const coverScale = $derived(
    player.isPlaying && dw.enabled && dw.coverPulse
      ? 1 + player.telemetry.bass * 0.08
      : 1
  );
  const progressRatio = $derived(
    duration > 0 ? Math.min(1, Math.max(0, progress / duration)) : 0
  );
  const progressPct = $derived((progressRatio * 100).toFixed(3));

  function onSeekInput(e: Event) {
    seeking = true;
    seekPreview = Number((e.target as HTMLInputElement).value);
  }

  function onSeekCommit() {
    seeking = false;
    player.seek(seekPreview);
  }

  function onVolumeInput(e: Event) {
    const v = Number((e.target as HTMLInputElement).value);
    player.setVolume(v);
  }

  function onVolumeWheel(e: WheelEvent) {
    e.preventDefault();
    const step = e.deltaY < 0 ? 0.05 : -0.05;
    const next = Math.min(1, Math.max(0, Math.round((volValue + step) * 100) / 100));
    player.setVolume(next);
    volWheelActive = true;
    if (volWheelTimer) clearTimeout(volWheelTimer);
    volWheelTimer = setTimeout(() => {
      volWheelActive = false;
      volWheelTimer = null;
    }, 900);
  }

  function toggleRepeat() {
    player.repeat = player.repeat === 'none' ? 'all' : player.repeat === 'all' ? 'one' : 'none';
    spinBtn = 'repeat';
    setTimeout(() => (spinBtn = null), 600);
  }

  async function onCopyClick() {
    await player.copyCurrentTrackName();
    copied = true;
    setTimeout(() => (copied = false), 1000);
  }

  function onDlClick() {
    dlDrop = true;
    setTimeout(() => (dlDrop = false), 600);
    player.downloadCurrentCover();
  }
</script>

<div
  data-test-id="PLAYERBAR_DESKTOP"
  class="playerbar PlayerBarDesktop_root liquid-glass"
  class:glow={dw.enabled && dw.playerGlow}
  class:accent-bd={dw.enabled && dw.bordersPlayer && dw.borders !== 'none'}
>
  {#if dw.enabled && dw.progressBg}
    <div class="bg-prog-clip">
      <div class="bg-prog" style="transform: scaleX({progressRatio}); opacity: {(dw.progressOpacity ?? 22) / 100};"></div>
    </div>
  {/if}

  <div class="bar-body">
    <div class="left-info">
      {#if track}
        {#key swapKey}
          <button
            class="cover-wrap swap-cover"
            onclick={() => (player.fullscreenOpen = true)}
            title="Открыть полноэкранный плеер Apple Music"
            style="transform: scale({coverScale});"
          >
            {#if track.cover_url}
              <img src={thumbCover(track.cover_url, 100)} alt={track.title} class="cover-img" decoding="async" />
            {:else}
              <div class="cover-placeholder">♪</div>
            {/if}
            <span class="cover-expand" aria-hidden="true"><Maximize2 size={14} /></span>
          </button>

          <div class="meta swap-meta">
          <div
            class="title-row"
            role="button"
            tabindex="0"
            title="Нажмите, чтобы показать или скрыть источник"
            onclick={() => (showSourceBadge = !showSourceBadge)}
            onkeydown={(e) => {
              if (e.key === 'Enter' || e.key === ' ') {
                e.preventDefault();
                showSourceBadge = !showSourceBadge;
              }
            }}
          >
            <div class="title-viewport" bind:this={titleBox} class:marquee={titleOverflow} title={track.title}>
              <span class="title-track">
                <span class="title">{track.title}</span>
                {#if titleOverflow}
                  <span class="title-sep" aria-hidden="true"> • </span>
                  <span class="title" aria-hidden="true">{track.title}</span>
                {/if}
              </span>
            </div>
            {#if showSourceBadge}
              <span class="badge-src {track.source === 'yandex' ? 'ym' : track.source === 'spotify' ? 'sp' : track.source === 'youtube' ? 'yt' : track.source === 'vk' ? 'vk' : 'sc'}">
                {track.source === 'yandex' ? 'YM' : track.source === 'spotify' ? 'SP' : track.source === 'youtube' ? 'YT' : track.source === 'vk' ? 'VK' : 'SC'}
              </span>
            {/if}
            {#if slopless?.is_ai && player.addons.slopless.enabled && player.addons.slopless.showLabels}
              <span class="badge-ai" title="ИИ-трек ({slopless.score}%)">ИИ</span>
            {/if}
          </div>
          <div class="artist">
            {#each track.artists as a, idx}
              <button class="art-btn" onclick={() => player.openArtist(track.source, a.id)}>{a.name}</button>{idx < track.artists.length - 1 ? ', ' : ''}
            {/each}
          </div>
          </div>
        {/key}
      {:else}
        <div class="empty-track">Выбери трек или включи «Мою волну»</div>
      {/if}
    </div>

    <div class="center-controls">
      <div class="transport">
        {#if track}
          <LikeButton {track} size={17} />
        {/if}
        <button
          data-test-id={player.shuffle ? 'SHUFFLE_BUTTON_ON' : 'SHUFFLE_BUTTON_OFF'}
          class="btn-ghost icon-sm"
          class:active-toggle={player.shuffle}
          class:anim-spin={spinBtn === 'shuffle'}
          title="Перемешать"
          onclick={() => {
            player.shuffle = !player.shuffle;
            spinBtn = 'shuffle';
            setTimeout(() => (spinBtn = null), 600);
          }}
        >
          <Shuffle size={15} />
        </button>
        <button
          class="btn-ghost icon-md"
          class:anim-wobble={wobbleBtn === 'prev'}
          title="Назад"
          onclick={() => {
            wobbleBtn = 'prev';
            setTimeout(() => (wobbleBtn = null), 500);
            player.prev();
          }}
        >
          <SkipBack size={18} fill="currentColor" />
        </button>
        <button
          data-test-id={player.isPlaying ? 'PAUSE_BUTTON' : 'PLAY_BUTTON'}
          class="play-btn"
          class:accent={dw.enabled && dw.accentUi}
          class:anim-beat={beatPlay}
          title={player.isPlaying ? 'Пауза' : 'Играть'}
          onclick={() => {
            beatPlay = true;
            setTimeout(() => (beatPlay = false), 500);
            player.togglePlay();
          }}
          disabled={!track || player.isLoadingTrack}
        >
          {#if player.isPlaying}
            <Pause size={18} fill="currentColor" />
          {:else}
            <Play size={18} fill="currentColor" style="margin-left:2px" />
          {/if}
        </button>
        <button
          class="btn-ghost icon-md"
          class:anim-wobble={wobbleBtn === 'next'}
          title="Вперёд"
          onclick={() => {
            wobbleBtn = 'next';
            setTimeout(() => (wobbleBtn = null), 500);
            player.next();
          }}
        >
          <SkipForward size={18} fill="currentColor" />
        </button>
        <button
          data-test-id={player.repeat === 'one' ? 'REPEAT_BUTTON_REPEAT_ONE' : player.repeat === 'all' ? 'REPEAT_BUTTON_REPEAT_CONTEXT' : 'REPEAT_BUTTON_OFF'}
          class="btn-ghost icon-sm"
          class:active-toggle={player.repeat !== 'none'}
          class:repeat-one={player.repeat === 'one'}
          class:anim-spin={spinBtn === 'repeat'}
          title={player.repeat === 'one' ? 'Повтор: текущий трек' : player.repeat === 'all' ? 'Повтор: весь список' : 'Повтор выключен'}
          onclick={toggleRepeat}
        >
          {#if player.repeat === 'one'}
            <Repeat1 size={15} />
          {:else}
            <Repeat size={15} />
          {/if}
        </button>
        {#if track}
          <button
            class="btn-ghost icon-sm dislike-btn"
            title="Не нравится (пропустить)"
            onclick={() => player.dislikeCurrentTrack()}
          >
            <ThumbsDown size={15} />
          </button>
        {/if}
      </div>

      <div class="air-timeline">
        <span class="air-time">{formatTime(progress)}</span>
        <div class="air-scrub">
          <div class="air-scrub-fill" style="width: {progressPct}%;">
            <span class="air-scrub-thumb"></span>
          </div>
          <input
            type="range"
            min="0"
            max={Math.max(1, duration)}
            step="0.2"
            value={progress}
            oninput={onSeekInput}
            onchange={onSeekCommit}
            class="air-scrub-input"
            aria-label="Перемотка"
          />
        </div>
        <span class="air-time">{formatTime(duration)}</span>
      </div>
    </div>

    <div class="right-controls">
      <button
        class="qual-chip"
        class:eq-on={player.settings?.eq_enabled}
        title="Эквалайзер и качество звука"
        onclick={() => (player.eqOpen = true)}
      >
        <Sliders size={13} />
        <span>{qualityBadge}</span>
      </button>
      <button
        class="btn-ghost icon-sm"
        title="Мини-плеер"
        onclick={() => player.toggleMiniMode(true)}
      >
        <PictureInPicture2 size={15} />
      </button>
      <button
        class="btn-ghost icon-sm"
        title="Текст песни"
        onclick={() => (player.fullscreenOpen = true)}
        disabled={!track}
      >
        <AlignLeft size={15} />
      </button>
      <button
        class="btn-ghost icon-sm"
        title="Сцена DrainWave (Ctrl+Shift+B)"
        onclick={() => (player.stageOpen = true)}
        disabled={!track}
      >
        <Sparkles size={15} />
      </button>
      <button
        class="btn-ghost icon-sm queue-btn"
        class:active-toggle={player.queueOpen}
        class:anim-wobble={wobbleBtn === 'queue'}
        title="Очередь воспроизведения"
        onclick={() => {
          wobbleBtn = 'queue';
          setTimeout(() => (wobbleBtn = null), 500);
          player.betterInfoOpen = false;
          player.queueOpen = !player.queueOpen;
        }}
      >
        <ListOrdered size={16} />
        {#if player.upNext.length > 0}
          <span class="q-badge">{player.upNext.length}</span>
        {/if}
      </button>
      <div
        class="vol-control"
        class:open={volOpen}
        role="group"
        aria-label="Громкость"
        onmouseenter={onVolEnter}
        onmouseleave={onVolLeave}
        onwheel={onVolumeWheel}
      >
        <div class="vol-pct-pill" class:visible={volOpen} aria-hidden="true">{volPct}%</div>
        <button
          class="btn-ghost icon-sm"
          onclick={() => player.setVolume(volValue > 0 ? 0 : 0.8)}
          title="Звук"
        >
          {#if volPct === 0}
            <VolumeX size={16} />
          {:else if volPct < 50}
            <Volume1 size={16} />
          {:else}
            <Volume2 size={16} />
          {/if}
        </button>
        <div class="vol-slider-wrap">
          <input
            type="range"
            min="0"
            max="1"
            step="0.01"
            value={volValue}
            oninput={onVolumeInput}
            onpointerdown={() => (volDragging = true)}
            class="slider vol-slider"
            style={`--vol-pct: ${volPct}%`}
            aria-label="Громкость"
          />
        </div>
      </div>
      <div class="pb-more-wrap">
        <button
          bind:this={moreBtn}
          class="btn-ghost icon-sm"
          class:active-toggle={moreOpen}
          disabled={!track}
          title="Дополнительно"
          onclick={toggleMore}
        >
          <MoreHorizontal size={16} />
        </button>
        {#if moreOpen}
          <div use:portal class="pb-more-menu" role="menu" tabindex="-1" style={`right: ${morePos.right}px; bottom: ${morePos.bottom}px`}>
            {#if track}
              <button class="pb-mi" onclick={() => { moreOpen = false; player.downloadTrack(track); }}>
                <ArrowDownToLine size={14} /> Скачать трек
              </button>
              {#if player.addons.cover_downloader.enabled && track.cover_url}
                <button class="pb-mi" onclick={() => { moreOpen = false; onDlClick(); }}>
                  <Download size={14} /> Скачать обложку
                </button>
              {/if}
              {#if player.addons.copy_track_name.enabled}
                <button class="pb-mi" onclick={() => { moreOpen = false; onCopyClick(); }}>
                  <Copy size={14} /> Копировать название
                </button>
              {/if}
              <button class="pb-mi" onclick={() => { moreOpen = false; player.shareTrack(track); }}>
                <Share2 size={14} /> Поделиться ссылкой
              </button>
              {#if track.source === 'spotify' || track.source === 'soundcloud'}
                <button class="pb-mi" onclick={() => { moreOpen = false; player.switchAudioSource(); }}>
                  <RefreshCw size={14} /> Другой источник аудио
                </button>
              {/if}
              <button class="pb-mi" onclick={() => { moreOpen = false; player.fullscreenOpen = true; }}>
                <Maximize2 size={14} /> Полноэкранный плеер
              </button>
              <button class="pb-mi" onclick={() => { moreOpen = false; player.zenMode = !player.zenMode; }}>
                <Eye size={14} /> Zen режим
              </button>
              <button class="pb-mi" onclick={() => { moreOpen = false; player.betterInfoOpen = !player.betterInfoOpen; }}>
                <Info size={14} /> BetterInfo
              </button>
              {#if track.source === 'yandex'}
                <button class="pb-mi danger" onclick={() => { moreOpen = false; player.dislikeCurrentTrack(); }}>
                  <ThumbsDown size={14} /> Не нравится
                </button>
              {/if}
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .playerbar {
    position: relative;
    overflow: visible;
    width: 100%;
    margin: 0 auto;
    height: 90px;
    flex-shrink: 0;
    border-radius: 26px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background:
      radial-gradient(ellipse at 50% -40%, rgba(98, 117, 252, 0.22), transparent 60%),
      linear-gradient(115deg, rgba(28, 28, 32, 0.94), rgba(16, 16, 19, 0.96) 45%, rgba(24, 24, 27, 0.94));
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.12),
      0 14px 38px rgba(0, 0, 0, 0.65),
      0 -8px 34px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    z-index: 20;
    container-type: inline-size;
    container-name: playerbar;
  }

  :global(html[data-air-mode="light"]) .playerbar {
    background: rgba(252, 252, 254, 0.94);
    border-color: rgba(23, 23, 40, 0.12);
    color: #131316;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.12), inset 0 1px 0 rgba(255, 255, 255, 0.95);
  }
  :global(html[data-air-mode="light"]) .playerbar .btn-ghost {
    color: rgba(19, 19, 22, 0.72);
  }
  :global(html[data-air-mode="light"]) .playerbar .btn-ghost:hover {
    background: rgba(19, 19, 22, 0.08);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .playerbar .title {
    color: #131316 !important;
  }
  :global(html[data-air-mode="light"]) .playerbar .title-sep {
    color: rgba(19, 19, 22, 0.38);
  }
  :global(html[data-air-mode="light"]) .playerbar .artist {
    color: #5c5e6a !important;
  }
  :global(html[data-air-mode="light"]) .playerbar .art-btn:hover {
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .playerbar .air-time,
  :global(html[data-air-mode="light"]) .playerbar .empty-track {
    color: #69696f;
  }
  :global(html[data-air-mode="light"]) .playerbar .cover-placeholder {
    color: rgba(19, 19, 22, 0.5);
  }
  :global(html[data-air-mode="light"]) .playerbar .qual-chip {
    background: rgba(82, 110, 255, 0.12);
    border-color: rgba(82, 110, 255, 0.38);
    color: #1e293b;
    box-shadow: none;
  }
  :global(html[data-air-mode="light"]) .playerbar .vol-control.open {
    background: rgba(19, 19, 22, 0.06);
  }
  :global(html[data-air-mode="light"]) .playerbar .vol-slider {
    background: linear-gradient(
      90deg,
      rgb(var(--dw-a)) 0%,
      rgb(var(--dw-b)) var(--vol-pct, 80%),
      rgba(19, 19, 22, 0.16) var(--vol-pct, 80%)
    );
  }
  :global(html[data-air-mode="light"]) .pb-more-menu {
    background: rgba(255, 255, 255, 0.96);
    border-color: rgba(19, 19, 22, 0.12);
  }
  :global(html[data-air-mode="light"]) .pb-mi {
    color: #131316;
  }

  .bg-prog-clip {
    position: absolute;
    inset: 0;
    overflow: hidden;
    border-radius: inherit;
    pointer-events: none;
    z-index: 0;
  }

  .playerbar.glow {
    box-shadow: 0 0 30px -8px rgba(var(--dw-a), 0.75), inset 0 1px 0 rgba(255, 255, 255, 0.18), 0 14px 36px -12px rgba(0, 0, 0, 0.65);
  }

  .playerbar.accent-bd {
    outline: 1.5px solid rgba(var(--dw-a), 0.72);
    outline-offset: -2px;
  }

  .bg-prog {
    position: absolute;
    inset: 0;
    z-index: 0;
    pointer-events: none;
    transform-origin: left center;
    opacity: 0.22;
    background: linear-gradient(90deg, rgba(var(--dw-a), 0.18), rgba(var(--dw-a), 0.85) 85%, rgba(var(--dw-b), 1));
  }

  .bar-body {
    position: relative;
    z-index: 1;
    flex: 1;
    min-height: 0;
    padding: 8px 20px;
    display: grid;
    grid-template-columns: minmax(140px, 1fr) minmax(260px, 1.45fr) minmax(max-content, 1fr);
    align-items: center;
    gap: 16px;
  }

  .pb-more-wrap {
    position: relative;
  }

  .pb-more-menu {
    position: fixed;
    min-width: 210px;
    padding: 6px;
    border-radius: 14px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 9999;
    /* pure blur — no darkening tint, just frosted glass */
    background: transparent;
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    border: 1px solid rgba(255, 255, 255, 0.12);
    box-shadow:
      0 18px 44px -12px rgba(0, 0, 0, 0.78),
      inset 0 1px 0 rgba(255, 255, 255, 0.12);
  }

  .pb-mi {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 8px 10px;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: rgba(255, 255, 255, 0.9);
    font-size: 12.5px;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }
  .pb-mi:hover { background: rgba(255, 255, 255, 0.12); }
  .pb-mi.danger:hover { background: rgba(239, 68, 68, 0.22); color: #fca5a5; }

  .left-info,
  .center-controls,
  .right-controls {
    min-width: 0;
  }

  .left-info {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .cover-wrap {
    position: relative;
    width: 56px;
    height: 56px;
    border-radius: 15px;
    overflow: hidden;
    border: none;
    padding: 0;
    background: rgba(255, 255, 255, 0.08);
    cursor: pointer;
    flex-shrink: 0;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45), inset 0 0 0 1px rgba(255, 255, 255, 0.16);
    transition: transform 0.07s linear;
  }

  .cover-expand {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.52);
    color: #fff;
    opacity: 0;
    transition: opacity 0.16s ease;
  }
  .cover-wrap:hover .cover-expand {
    opacity: 1;
  }

  .cover-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .cover-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 22px;
    color: rgba(255, 255, 255, 0.5);
  }

  .meta {
    min-width: 0;
    flex: 1;
  }

  .title-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    cursor: pointer;
  }

  .title-viewport {
    flex: 0 1 auto;
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }

  .title-track {
    display: inline-flex;
    align-items: center;
    white-space: nowrap;
  }

  .title-viewport.marquee .title-track {
    animation: volnaTitleMarquee 13s linear infinite;
  }

  .title-viewport.marquee:hover .title-track {
    animation-play-state: paused;
  }

  @keyframes volnaTitleMarquee {
    0%, 15% { transform: translateX(0); }
    85%, 100% { transform: translateX(-50%); }
  }

  .title-sep {
    padding: 0 14px;
    color: rgba(255, 255, 255, 0.45);
  }

  .title {
    font-size: 14px;
    font-weight: 600;
    color: #fff;
    white-space: nowrap;
  }

  .qual-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: 8px;
    border: 1px solid rgba(var(--dw-b), 0.68);
    background: linear-gradient(135deg, rgba(var(--dw-b), 0.28), rgba(var(--dw-c), 0.22));
    color: #fff;
    font-size: 10.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    font-family: inherit;
    cursor: pointer;
    flex-shrink: 0;
    box-shadow:
      0 0 14px -4px rgba(var(--dw-b), 0.6),
      inset 0 1px 0 rgba(255, 255, 255, 0.24);
    transition: background-color 0.15s ease, border-color 0.15s ease, transform 0.12s ease, box-shadow 0.15s ease;
  }

  .qual-chip:hover {
    background: linear-gradient(135deg, rgba(var(--dw-b), 0.38), rgba(var(--dw-c), 0.3));
    border-color: rgb(var(--dw-b));
    transform: translateY(-1px);
  }

  .qual-chip.eq-on {
    border-color: rgb(var(--dw-c));
    background: linear-gradient(135deg, rgba(var(--dw-c), 0.32), rgba(var(--dw-b), 0.3));
    box-shadow:
      0 0 18px -3px rgba(var(--dw-c), 0.78),
      inset 0 1px 0 rgba(255, 255, 255, 0.28);
  }

  .artist {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.6);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .quick-actions {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .empty-track {
    font-size: 13px;
    color: rgba(255, 255, 255, 0.45);
  }

  .center-controls {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    height: 100%;
    width: 100%;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .dislike-btn:hover {
    color: #f87171 !important;
  }
  .queue-btn {
    position: relative;
  }
  .q-badge {
    position: absolute;
    top: 1px;
    right: 0;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    border-radius: 999px;
    background: var(--accent-bright);
    color: #fff;
    font-size: 9px;
    font-weight: 800;
    line-height: 14px;
    text-align: center;
  }
  .play-btn {
    width: 46px;
    height: 46px;
    border-radius: 50%;
    border: none;
    background: linear-gradient(145deg, #ffffff 22%, #ced3ff 85%);
    color: #0c0c14;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow:
      0 0 0 4px rgba(165, 170, 255, 0.1),
      0 4px 16px rgba(0, 0, 0, 0.35),
      inset 0 1px 2px #fff;
    transition: transform 0.25s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.14s ease, box-shadow 0.2s ease;
  }

  .play-btn.accent {
    background: linear-gradient(#526eff, #182cff);
    color: #fff;
    box-shadow: 0 4px 20px rgba(82, 110, 255, 0.52);
  }

  .play-btn:hover:not(:disabled) {
    transform: scale(1.07);
  }

  .play-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .air-timeline {
    width: 100%;
    max-width: 520px;
    display: flex;
    align-items: center;
    gap: 11px;
  }

  .air-time {
    font: 11.5px Consolas, monospace;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    min-width: 36px;
    text-align: center;
    pointer-events: none;
  }

  .air-scrub {
    position: relative;
    flex: 1;
    height: 4px;
    border-radius: 99px;
    background: rgba(137, 137, 155, 0.28);
    cursor: pointer;
    transition: height 0.14s ease;
  }

  .air-scrub:hover {
    height: 6px;
  }

  .air-scrub-fill {
    position: relative;
    height: 100%;
    border-radius: 99px;
    background: linear-gradient(90deg, #526eff, #a1ccff);
    pointer-events: none;
  }

  .air-scrub-thumb {
    position: absolute;
    right: -5px;
    top: 50%;
    transform: translateY(-50%) scale(0.85);
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #d3dfff;
    box-shadow: 0 0 9px #7191ff;
    transition: transform 0.14s ease;
  }

  .air-scrub:hover .air-scrub-thumb {
    transform: translateY(-50%) scale(1.15);
  }

  .air-scrub-input {
    position: absolute;
    inset: -7px 0;
    width: 100%;
    height: auto;
    opacity: 0;
    cursor: pointer;
    margin: 0;
  }

  .slider {
    -webkit-appearance: none;
    appearance: none;
    height: 4px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.18);
    outline: none;
    cursor: pointer;
  }

  .slider::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 8px rgba(var(--dw-b), 0.8);
  }

  .right-controls {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    flex-shrink: 0;
    flex-wrap: nowrap;
  }

  .vol-control {
    position: relative;
    display: inline-flex;
    align-items: center;
    border-radius: 99px;
    padding: 2px;
    transition: background-color 0.22s ease, padding 0.22s ease;
  }

  .vol-control.open {
    background: rgba(255, 255, 255, 0.08);
    padding-right: 8px;
  }

  .vol-slider-wrap {
    width: 0;
    opacity: 0;
    overflow: hidden;
    display: flex;
    align-items: center;
    margin-left: 0;
    transition:
      width 0.26s cubic-bezier(0.22, 1, 0.36, 1),
      opacity 0.18s ease,
      margin-left 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .vol-control.open .vol-slider-wrap {
    width: 88px;
    opacity: 1;
    margin-left: 4px;
  }

  .vol-slider {
    width: 88px;
    flex-shrink: 0;
    background: linear-gradient(
      90deg,
      rgb(var(--dw-a)) 0%,
      rgb(var(--dw-b)) var(--vol-pct, 80%),
      rgba(255, 255, 255, 0.18) var(--vol-pct, 80%)
    );
  }

  .vol-pct-pill {
    position: absolute;
    bottom: calc(100% + 10px);
    left: 50%;
    transform: translateX(-50%) translateY(6px) scale(0.9);
    opacity: 0;
    pointer-events: none;
    padding: 4px 9px;
    border-radius: 9px;
    font-size: 11px;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    color: #fff;
    background: rgba(16, 18, 26, 0.88);
    -webkit-backdrop-filter: blur(16px);
    backdrop-filter: blur(16px);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 8px 20px rgba(0, 0, 0, 0.45);
    transition: opacity 0.18s ease, transform 0.22s cubic-bezier(0.22, 1, 0.36, 1);
    white-space: nowrap;
  }

  .vol-pct-pill.visible {
    opacity: 1;
    transform: translateX(-50%) translateY(0) scale(1);
  }

  .icon-sm {
    width: 28px;
    height: 28px;
  }

  .icon-md {
    width: 32px;
    height: 32px;
  }

  .active-toggle {
    color: rgb(var(--dw-b)) !important;
  }

  .repeat-one {
    color: #fff !important;
    background: rgba(var(--dw-b), 0.24) !important;
    box-shadow: 0 0 0 1px rgba(var(--dw-b), 0.45);
  }

  .art-btn {
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .art-btn:hover {
    color: #fff;
    text-decoration: underline;
  }

  @container playerbar (max-width: 860px) {
    .bar-body {
      padding: 4px 12px 10px;
      gap: 10px;
    }
    .transport {
      gap: 5px;
    }
    .right-controls {
      gap: 3px;
    }
    .vol-control.open .vol-slider-wrap {
      width: 68px;
    }
    .vol-slider {
      width: 68px;
    }
    .qual-chip {
      padding: 3px 7px;
      font-size: 9.5px;
      gap: 4px;
    }
  }

  @container playerbar (max-width: 700px) {
    .bar-body {
      padding: 4px 10px 10px;
      gap: 8px;
      grid-template-columns: minmax(90px, 1fr) auto minmax(max-content, 1fr);
    }
    .left-info {
      gap: 8px;
    }
    .cover-wrap {
      width: 40px;
      height: 40px;
    }
    .vol-control.open .vol-slider-wrap {
      width: 56px;
    }
    .vol-slider {
      width: 56px;
    }
    .qual-chip span {
      display: none;
    }
    .qual-chip {
      padding: 5px 6px;
    }
    .transport {
      gap: 2px;
    }
    .dislike-btn:hover {
    color: #f87171 !important;
  }
  .queue-btn {
    position: relative;
  }
  .q-badge {
    position: absolute;
    top: 1px;
    right: 0;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    border-radius: 999px;
    background: var(--accent-bright);
    color: #fff;
    font-size: 9px;
    font-weight: 800;
    line-height: 14px;
    text-align: center;
  }
  .play-btn {
      width: 38px;
      height: 38px;
    }
  }
</style>
