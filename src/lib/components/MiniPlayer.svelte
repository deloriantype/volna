<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Play, Pause, SkipBack, SkipForward, Maximize2, Sparkles, X } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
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
  <div class="mini-glow"></div>

  <div class="mini-win">
    <button
      class="btn-ghost mbtn"
      title="Сцена (Stage)"
      onclick={async () => {
        await player.toggleMiniMode(false);
        if (track) player.stageOpen = true;
      }}
    >
      <Sparkles size={13} />
    </button>
    <button class="btn-ghost mbtn" title="Развернуть Volna" onclick={() => player.toggleMiniMode(false)}>
      <Maximize2 size={13} />
    </button>
    <button class="btn-ghost mbtn close" title="Свернуть в трей" onclick={() => appWindow.close()}>
      <X size={13} />
    </button>
  </div>

  <div class="mini-cover" style="transform: scale({1 + bass * 0.05});" data-tauri-drag-region>
    {#if track?.cover_url}
      <img src={track.cover_url} alt={track.title} />
    {:else}
      <div class="no-cov">♪</div>
    {/if}
  </div>

  <div class="mini-main" data-tauri-drag-region>
    <div class="mini-meta" data-tauri-drag-region>
      <div class="mini-title" title={track?.title ?? 'Volna'}>
        {track?.title ?? 'Нет активного трека'}
      </div>
      <div class="mini-art">
        {track ? track.artists.map((a) => a.name).join(', ') : 'Откройте Volna для выбора'}
      </div>
    </div>

    <div class="mini-controls">
      <div class="mc-side mc-left">
        {#if track}
          <LikeButton {track} size={15} testId={false} />
        {/if}
        <button class="btn-ghost mbtn" title="Назад" onclick={() => player.prev()}>
          <SkipBack size={16} fill="currentColor" />
        </button>
      </div>
      <button class="mplay" title={player.isPlaying ? 'Пауза' : 'Играть'} onclick={() => player.togglePlay()} disabled={!track}>
        {#if player.isPlaying}
          <Pause size={16} fill="currentColor" />
        {:else}
          <Play size={16} fill="currentColor" style="margin-left:2px" />
        {/if}
      </button>
      <div class="mc-side mc-right">
        <button class="btn-ghost mbtn" title="Вперёд" onclick={() => player.next()}>
          <SkipForward size={16} fill="currentColor" />
        </button>
        <button
          class="btn-ghost mbtn"
          title="Открыть сцену"
          onclick={async () => {
            await player.toggleMiniMode(false);
            if (track) player.stageOpen = true;
          }}
        >
          <Sparkles size={14} />
        </button>
      </div>
    </div>
  </div>

  <div
    class="mini-prog-hit"
    role="slider"
    tabindex="0"
    aria-label="Перемотка"
    aria-valuenow={Math.round(dispRatio * dur)}
    aria-valuemin={0}
    aria-valuemax={Math.round(dur)}
    aria-valuetext={`${formatTime(dispRatio * dur)} из ${formatTime(dur)}`}
    onkeydown={(e) => {
      const cur = dispRatio * dur;
      const step = e.shiftKey ? 15 : 5;
      if (e.key === 'ArrowRight') {
        e.preventDefault();
        player.seek(Math.min(dur, cur + step));
      } else if (e.key === 'ArrowLeft') {
        e.preventDefault();
        player.seek(Math.max(0, cur - step));
      } else if (e.key === 'Home') {
        e.preventDefault();
        player.seek(0);
      } else if (e.key === 'End') {
        e.preventDefault();
        player.seek(Math.max(0, dur - 1));
      }
    }}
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
    background: rgba(12, 12, 18, 0.92);
    backdrop-filter: blur(32px) saturate(1.9);
    padding: clamp(10px, 3vh, 18px) clamp(12px, 3vw, 20px) clamp(12px, 3.5vh, 20px);
    display: flex;
    align-items: center;
    gap: clamp(10px, 3vw, 18px);
    overflow: hidden;
    z-index: 600;
  }

  .mini-bg-art {
    position: absolute;
    inset: -24%;
    background-size: cover;
    background-position: center;
    filter: blur(34px) saturate(2.05) brightness(0.5);
    opacity: 0.56;
    pointer-events: none;
    z-index: 0;
  }

  .mini-glow {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(60% 60% at 15% 20%, rgba(var(--dw-a), 0.28), transparent 65%),
      radial-gradient(60% 60% at 85% 85%, rgba(var(--dw-b), 0.24), transparent 65%);
    pointer-events: none;
    z-index: 0;
  }

  .mini-win {
    position: absolute;
    top: 8px;
    right: 8px;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 2px;
    opacity: 0.48;
    transition: opacity 0.16s ease;
  }

  .mini-shell:hover .mini-win {
    opacity: 1;
  }

  .mini-cover,
  .mini-main {
    position: relative;
    z-index: 1;
  }

  .mini-cover {
    width: clamp(64px, calc(100vh - 28px), 124px);
    height: clamp(64px, calc(100vh - 28px), 124px);
    border-radius: 12px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.08);
    box-shadow: 0 10px 26px -8px rgba(var(--dw-a), 0.72), 0 0 0 1px rgba(255, 255, 255, 0.12);
    transition: transform 0.08s linear;
  }

  .mini-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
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
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: clamp(6px, 2vh, 12px);
  }

  .mini-meta {
    min-width: 0;
    padding-right: 76px;
  }

  .mini-title {
    font-size: clamp(12.5px, 2.8vw, 16px);
    font-weight: 800;
    letter-spacing: -0.015em;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mini-art {
    font-size: clamp(11px, 2.2vw, 13px);
    color: rgba(255, 255, 255, 0.62);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .mbtn {
    width: 26px;
    height: 26px;
    border-radius: 8px;
  }

  .mbtn.close:hover {
    background: rgba(239, 68, 68, 0.25);
    color: #fca5a5;
  }

  .mini-controls {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    gap: 8px;
    width: 100%;
  }

  .mc-side {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .mc-left {
    justify-content: flex-end;
  }
  .mc-right {
    justify-content: flex-start;
  }

  .mplay {
    width: clamp(32px, 6.5vh, 42px);
    height: clamp(32px, 6.5vh, 42px);
    border-radius: 50%;
    border: none;
    background: #fff;
    color: #0b0b12;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.45);
    transition: transform 0.14s ease;
  }
  .mplay:hover { transform: scale(1.07); }
  .mplay:disabled { opacity: 0.4; cursor: default; }

  .mini-prog-hit {
    position: absolute;
    left: 10px;
    right: 10px;
    bottom: 4px;
    height: 4px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.12);
    overflow: hidden;
    cursor: pointer;
    z-index: 4;
    transition: height 0.15s ease;
  }
  .mini-prog-hit:hover {
    height: 6px;
  }

  .mini-prog-fill {
    width: 100%;
    height: 100%;
    transform-origin: left center;
    background: linear-gradient(90deg, rgb(var(--dw-a)), rgb(var(--dw-b)));
    pointer-events: none;
  }

  /* Вертикальная карточка при увеличении высоты окна (>= 200px) */
  @media (min-height: 200px) {
    .mini-shell {
      flex-direction: column;
      justify-content: center;
      text-align: center;
      padding: 28px 18px 20px;
      gap: clamp(10px, 3vh, 16px);
    }

    .mini-cover {
      width: clamp(100px, min(50vh, 72vw), 240px);
      height: clamp(100px, min(50vh, 72vw), 240px);
      border-radius: 16px;
    }

    .mini-main {
      width: 100%;
      flex: 0 0 auto;
      gap: 12px;
    }

    .mini-meta {
      padding-right: 0;
    }
  }
</style>
