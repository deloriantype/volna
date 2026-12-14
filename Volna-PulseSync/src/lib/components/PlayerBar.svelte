<script lang="ts">
  import {
    Play,
    Pause,
    SkipBack,
    SkipForward,
    Shuffle,
    Repeat,
    ThumbsDown,
    Copy,
    Check,
    Download,
    Info,
    Maximize2,
    Sparkles,
    Eye,
    Volume2,
    VolumeX,
    ListOrdered,
    MonitorPlay,
  } from 'lucide-svelte';
  import { convertFileSrc, invoke } from '@tauri-apps/api/core';
  import { player, formatTime } from '../stores/player.svelte';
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

  const track = $derived(player.currentTrack);
  $effect(() => {
    const id = track?.id ?? '';
    if (id && id !== lastTrackId) {
      lastTrackId = id;
      swapKey += 1;
    }
  });
  const progress = $derived(seeking ? seekPreview : player.telemetry.position_sec);
  const duration = $derived(
    player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 0)
  );

  const dw = $derived(player.addons.drainwave);
  const trackFollow = $derived(player.addons.track_follow);
  const trackFollowPath = $derived(
    trackFollow.enabled ? String(trackFollow.slotPaths?.[trackFollow.activeSlot ?? 0] ?? '') : ''
  );
  const trackFollowSize = $derived(Math.min(64, Math.max(16, Number(trackFollow.imageSize) || 32)));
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
    <div class="bg-prog" style="transform: scaleX({progressRatio}); opacity: {(dw.progressOpacity ?? 22) / 100};"></div>
  {/if}

  <!-- Полоса прогресса по всей ширине верхнего края плеера (как в десктопной ЯМ) -->
  <div class="top-progress" style="height: {trackFollowPath ? trackFollowSize + 6 : 4}px;">
    <div class="top-prog-fill" style="width: {progressPct}%;">
      <span class="top-prog-thumb"></span>
    </div>
    <input
      type="range"
      min="0"
      max={Math.max(1, duration)}
      step="0.2"
      value={progress}
      oninput={onSeekInput}
      onchange={onSeekCommit}
      class="top-prog-input"
      aria-label="Перемотка"
    />
    {#if trackFollowPath}
      <img
        class="track-follow-marker"
        src={convertFileSrc(trackFollowPath)}
        alt=""
        aria-hidden="true"
        style="left: calc({progressPct}% + {Number(trackFollow.offsetX) || 0}px); top: calc(50% + {Number(trackFollow.offsetY) || 0}px); width: {trackFollowSize}px; height: {trackFollowSize}px;"
      />
    {/if}
  </div>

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
              <img src={track.cover_url} alt={track.title} class="cover-img" />
            {:else}
              <div class="cover-placeholder">♪</div>
            {/if}
          </button>

          <div class="meta swap-meta">
          <div class="title-row">
            <span class="title">{track.title}</span>
            <span class="badge-src {track.source === 'yandex' ? 'ym' : 'sc'}">
              {track.source === 'yandex' ? 'YM' : 'SC'}
            </span>
            {#if track.fckcensor_applied}
              <span class="badge-fck" title="Подмена FckCensor активна">FCK</span>
            {/if}
            {#if track.slopless?.is_ai && player.addons.slopless.enabled && player.addons.slopless.showLabels}
              <span class="badge-ai" title="ИИ-трек ({track.slopless.score}%)">ИИ</span>
            {/if}
          </div>
          <div class="artist">
            {#each track.artists as a, idx}
              <button class="art-btn" onclick={() => player.openArtist(track.source, a.id)}>{a.name}</button>{idx < track.artists.length - 1 ? ', ' : ''}
            {/each}
          </div>
          </div>
        {/key}

        <div class="quick-actions">
          {#if track.source === 'yandex'}
            <LikeButton {track} size={17} />
            <button class="btn-ghost icon-sm" title="Не нравится (пропустить)" onclick={() => player.dislikeCurrentTrack()}>
              <ThumbsDown size={15} />
            </button>
          {/if}
          {#if player.addons.copy_track_name.enabled}
            <button
              class="btn-ghost icon-sm"
              class:anim-done={copied}
              title="CopyTrackName (Ctrl+Shift+C)"
              onclick={onCopyClick}
            >
              {#if copied}<Check size={14} />{:else}<Copy size={14} />{/if}
            </button>
          {/if}
          {#if player.addons.cover_downloader.enabled}
            <button
              class="btn-ghost icon-sm"
              class:anim-drop={dlDrop}
              title="CoverDownloader (скачать обложку)"
              onclick={onDlClick}
            >
              <Download size={14} />
            </button>
          {/if}
          <button
            class="btn-ghost icon-sm"
            title="BetterInfo / FckCensor"
            onclick={() => (player.betterInfoOpen = !player.betterInfoOpen)}
          >
            <Info size={14} />
          </button>
        </div>
      {:else}
        <div class="empty-track">Выбери трек или включи «Мою волну»</div>
      {/if}
    </div>

    <div class="center-controls">
      <div class="transport">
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
          class:anim-spin={spinBtn === 'repeat'}
          title="Повтор: {player.repeat}"
          onclick={toggleRepeat}
        >
          <Repeat size={15} />
        </button>
      </div>

      <div class="time-readout">
        <span>{formatTime(progress)}</span>
        <span class="sep">/</span>
        <span>{formatTime(duration)}</span>
      </div>
    </div>

    <div class="right-controls">
      <button
        class="btn-ghost icon-sm"
        title="Открыть миниплеер"
        onclick={() => invoke('open_mini_player').catch((e) => player.showToast(`Миниплеер: ${e}`))}
      >
        <MonitorPlay size={15} />
      </button>
      <button
        class="btn-ghost icon-sm"
        title="Полноэкранный плеер Apple Music"
        onclick={() => (player.fullscreenOpen = true)}
        disabled={!track}
      >
        <Maximize2 size={15} />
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
        class="btn-ghost icon-sm"
        class:active-toggle={player.zenMode}
        title="Zen режим (Ctrl+Shift+Z)"
        onclick={() => (player.zenMode = !player.zenMode)}
        disabled={!track}
      >
        <Eye size={15} />
      </button>
      <button
        class="btn-ghost icon-sm"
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
      </button>
      <button
        class="btn-ghost icon-sm"
        onclick={() => player.setVolume((player.settings?.volume ?? 0.8) > 0 ? 0 : 0.8)}
        title="Звук"
      >
        {#if (player.settings?.volume ?? 0.8) === 0}
          <VolumeX size={16} />
        {:else}
          <Volume2 size={16} />
        {/if}
      </button>
      <input
        type="range"
        min="0"
        max="1"
        step="0.01"
        value={player.settings?.volume ?? 0.8}
        oninput={onVolumeInput}
        class="slider vol-slider"
        aria-label="Громкость"
      />
    </div>
  </div>
</div>

<style>
  .playerbar {
    position: relative;
    overflow: hidden;
    width: min(1160px, 100%);
    margin: 0 auto;
    height: 86px;
    flex-shrink: 0;
    border-radius: var(--dw-r, 26px);
    display: flex;
    flex-direction: column;
    z-index: 20;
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

  /* Верхняя полоса прогресса во всю ширину */
  .top-progress {
    position: relative;
    width: 100%;
    height: 4px;
    background: rgba(255, 255, 255, 0.1);
    z-index: 5;
    cursor: pointer;
    transition: height 0.15s ease;
    flex-shrink: 0;
  }

  .top-progress:hover {
    height: 6px;
  }

  .top-prog-fill {
    position: absolute;
    top: 50%;
    left: 0;
    height: 4px;
    transform: translateY(-50%);
    background: linear-gradient(90deg, rgb(var(--dw-a)), rgb(var(--dw-b)));
    pointer-events: none;
  }

  .top-prog-thumb {
    position: absolute;
    right: -5px;
    top: 50%;
    transform: translateY(-50%) scale(0);
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 10px rgba(var(--dw-b), 0.9);
    transition: transform 0.14s ease;
  }

  .track-follow-marker {
    position: absolute;
    z-index: 6;
    transform: translate(-50%, -50%);
    object-fit: contain;
    border-radius: 50%;
    pointer-events: none;
    filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.55));
  }

  .top-progress:hover .top-prog-thumb {
    transform: translateY(-50%) scale(1);
  }

  .top-prog-input {
    position: absolute;
    inset: -6px 0;
    width: 100%;
    opacity: 0;
    cursor: pointer;
    margin: 0;
  }

  .bar-body {
    position: relative;
    z-index: 1;
    flex: 1;
    min-height: 0;
    padding: 0 18px;
    display: grid;
    grid-template-columns: 25% 50% 25%;
    align-items: center;
    gap: 8px;
  }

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
    width: 52px;
    height: 52px;
    border-radius: 9px;
    overflow: hidden;
    border: none;
    padding: 0;
    background: rgba(255, 255, 255, 0.08);
    cursor: pointer;
    flex-shrink: 0;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.5);
    transition: transform 0.07s linear;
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
  }

  .title {
    font-size: 14px;
    font-weight: 600;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
  }

  .transport {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .play-btn {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    border: none;
    background: #fff;
    color: #0b0b12;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.3);
    transition: transform 0.25s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.14s ease;
  }

  .play-btn.accent {
    background: rgb(var(--dw-a));
    color: #fff;
    box-shadow: 0 4px 18px rgba(var(--dw-a), 0.55);
  }

  .play-btn:hover:not(:disabled) {
    transform: scale(1.07);
  }

  .play-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .time-readout {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.5);
    font-variant-numeric: tabular-nums;
  }

  .time-readout .sep {
    opacity: 0.5;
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
  }

  .vol-slider {
    width: 86px;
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
</style>
