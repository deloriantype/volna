<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Play, Pause, SkipBack, SkipForward, Maximize2, Sparkles, X } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { startWindowDrag } from '../utils/windowDrag';
  import LikeButton from './LikeButton.svelte';

  const appWindow = getCurrentWindow();
  const track = $derived(player.currentTrack);
  const bass = $derived(player.isPlaying ? player.telemetry.bass : 0);
  const dur = $derived(player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 1));
  const ratio = $derived(Math.min(1, Math.max(0, player.telemetry.position_sec / Math.max(1, dur))));

  let seeking = $state(false);
  let seekRatio = $state<number | null>(null);
  const dispRatio = $derived(seekRatio ?? ratio);

  function calcRatio(el: HTMLElement, clientX: number) {
    const r = el.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - r.left) / Math.max(1, r.width)));
  }
</script>

<div class="mini-shell" data-tauri-drag-region role="presentation">
  {#if track?.cover_url}
    <div class="mini-bg-art" style="background-image: url('{track.cover_url}');"></div>
  {/if}
  <div class="mini-cover" style="transform: scale({1 + bass * 0.05});">
    {#if track?.cover_url}
      <img src={track.cover_url} alt={track.title} />
    {:else}
      <div class="no-cov">♪</div>
    {/if}
  </div>

  <div class="mini-main" data-tauri-drag-region>
    <div class="mini-top" data-tauri-drag-region>
      <div class="mini-meta" data-tauri-drag-region>
        <div class="mini-title" title={track?.title ?? 'Volna'}>
          {track?.title ?? 'Нет активного трека'}
        </div>
        <div class="mini-art">
          {track ? track.artists.map((a) => a.name).join(', ') : 'Откройте Volna для выбора'}
        </div>
      </div>
      <div class="mini-win">
        <button
          class="btn-ghost mbtn"
          title="Stage"
          onclick={async () => {
            await player.toggleMiniMode(false);
            if (track) player.stageOpen = true;
          }}
        >
          <Sparkles size={13} />
        </button>
        <button class="btn-ghost mbtn" title="Развернуть Volna" onclick={() => player.toggleMiniMode(false)}>
          <Maximize2 size={14} />
        </button>
        <button class="btn-ghost mbtn" title="Свернуть в трей" onclick={() => appWindow.close()}>
          <X size={14} />
        </button>
      </div>
    </div>

    <div class="mini-controls">
      <button class="btn-ghost mbtn" title="Назад" onclick={() => player.prev()}>
        <SkipBack size={16} fill="currentColor" />
      </button>
      <button class="mplay" title={player.isPlaying ? 'Пауза' : 'Играть'} onclick={() => player.togglePlay()} disabled={!track}>
        {#if player.isPlaying}
          <Pause size={16} fill="currentColor" />
        {:else}
          <Play size={16} fill="currentColor" style="margin-left:2px" />
        {/if}
      </button>
      <button class="btn-ghost mbtn" title="Вперёд" onclick={() => player.next()}>
        <SkipForward size={16} fill="currentColor" />
      </button>
      {#if track}
        <LikeButton {track} size={15} testId={false} />
      {/if}
    </div>
  </div>

  <div
    class="mini-prog-hit"
    role="slider"
    tabindex="0"
    aria-label="Перемотка"
    aria-valuenow={dispRatio}
    onpointerdown={(e) => {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
      seeking = true;
      seekRatio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
    }}
    onpointermove={(e) => {
      if (seeking) seekRatio = calcRatio(e.currentTarget as HTMLElement, e.clientX);
    }}
    onpointerup={(e) => {
      if (!seeking) return;
      const r = calcRatio(e.currentTarget as HTMLElement, e.clientX);
      seeking = false;
      seekRatio = null;
      player.seek(r * dur);
    }}
  >
    <div class="mini-prog-fill" style="transform: scaleX({dispRatio});"></div>
  </div>
</div>

<style>
  .mini-shell {
    position: fixed;
    inset: 0;
    border-radius: 14px;
    background: rgba(14, 14, 20, 0.9);
    backdrop-filter: blur(28px) saturate(1.8);
    padding: 12px 14px 14px;
    display: flex;
    align-items: center;
    gap: 12px;
    overflow: hidden;
    z-index: 600;
  }

  .mini-bg-art {
    position: absolute;
    inset: -20%;
    background-size: cover;
    background-position: center;
    filter: blur(28px) saturate(1.85) brightness(0.45);
    opacity: 0.42;
    pointer-events: none;
    z-index: 0;
  }

  .mini-cover,
  .mini-main {
    position: relative;
    z-index: 1;
  }

  .mini-cover {
    width: 78px;
    height: 78px;
    border-radius: 12px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.08);
    box-shadow: 0 10px 24px -8px rgba(var(--dw-a), 0.65);
    transition: transform 0.08s linear;
  }

  .mini-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .no-cov {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: rgba(255, 255, 255, 0.45);
  }

  .mini-main {
    flex: 1;
    min-width: 0;
    height: 78px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }

  .mini-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  .mini-meta {
    min-width: 0;
    flex: 1;
  }

  .mini-title {
    font-size: 13.5px;
    font-weight: 700;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-art {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.58);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .mini-win {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .mbtn {
    width: 26px;
    height: 26px;
    border-radius: 8px;
  }

  .mini-controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .mplay {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: none;
    background: #fff;
    color: #0b0b12;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 0.14s ease;
  }
  .mplay:hover { transform: scale(1.07); }
  .mplay:disabled { opacity: 0.4; cursor: default; }

  .mini-prog-hit {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 6px;
    background: rgba(255, 255, 255, 0.1);
    cursor: pointer;
  }

  .mini-prog-fill {
    width: 100%;
    height: 100%;
    transform-origin: left center;
    background: linear-gradient(90deg, rgb(var(--dw-a)), rgb(var(--dw-b)));
  }
</style>
