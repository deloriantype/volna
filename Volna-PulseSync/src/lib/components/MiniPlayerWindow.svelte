<script lang="ts">
  import { onMount } from 'svelte';
  import { emitTo, listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { LogicalSize } from '@tauri-apps/api/dpi';
  import { ChevronDown, ChevronUp, ExternalLink, Heart, Pause, Pin, Play, SkipBack, SkipForward, Sparkles, Volume2, X } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { Track } from '../stores/player.svelte';

  interface MiniSnapshot {
    track: Track | null;
    playing: boolean;
    loading: boolean;
    position: number;
    duration: number;
    liked: boolean;
    volume: number;
  }

  const win = getCurrentWindow();
  let snapshot = $state<MiniSnapshot>({ track: null, playing: false, loading: false, position: 0, duration: 0, liked: false, volume: 0.8 });
  let expanded = $state(false);
  let pinned = $state(true);
  let seekValue = $state(0);
  let savePositionTimer: ReturnType<typeof setTimeout> | null = null;
  let trackKey = $state('');

  function send(action: string, value?: number) {
    return emitTo('main', 'mini-player-command', { action, value });
  }

  function format(seconds: number) {
    const safe = Math.max(0, Math.floor(seconds || 0));
    return Math.floor(safe / 60) + ':' + String(safe % 60).padStart(2, '0');
  }

  async function togglePin() {
    pinned = !pinned;
    try {
      await invoke('set_mini_player_always_on_top', { enabled: pinned });
    } catch {
      pinned = !pinned;
    }
  }

  async function toggleExpanded() {
    expanded = !expanded;
    await win.setSize(new LogicalSize(360, expanded ? 168 : 104));
  }

  async function onSeekCommit() {
    await send('seek', seekValue);
  }

  onMount(() => {
    let disposed = false;
    let unlistenState: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;

    void listen<MiniSnapshot>('mini-player-state', (event) => {
      if (disposed) return;
      snapshot = event.payload;
      seekValue = event.payload.position;
      const nextKey = event.payload.track ? event.payload.track.source + ':' + event.payload.track.id : '';
      if (nextKey !== trackKey) trackKey = nextKey;
    }).then((fn) => {
      unlistenState = fn;
      void emitTo('main', 'mini-player-request-state');
    });

    void invoke<{ mini_player_always_on_top: boolean }>('get_settings')
      .then((settings) => {
        pinned = settings.mini_player_always_on_top;
        return win.setAlwaysOnTop(pinned);
      })
      .catch(() => {});

    void win.onMoved(({ payload }) => {
      if (savePositionTimer) clearTimeout(savePositionTimer);
      savePositionTimer = setTimeout(() => {
        void win.scaleFactor().then((scale) =>
          invoke('save_mini_player_position', {
            x: Math.round(payload.x / scale),
            y: Math.round(payload.y / scale),
          }),
        ).catch(() => {});
      }, 350);
    }).then((fn) => (unlistenMove = fn));

    return () => {
      disposed = true;
      if (savePositionTimer) clearTimeout(savePositionTimer);
      unlistenState?.();
      unlistenMove?.();
    };
  });
</script>

<div class="mini-window" class:expanded data-tauri-drag-region>
  <div class="mini-main" data-tauri-drag-region>
    <button class="mini-cover" onclick={() => send('open-main')} title="Открыть Volna" data-no-drag>
      {#if snapshot.track?.cover_url}
        <img src={snapshot.track.cover_url} alt={snapshot.track.title} />
      {:else}
        <span>♫</span>
      {/if}
    </button>

    <div class="mini-info" data-tauri-drag-region>
      <div class="mini-title-line">
        <div class="mini-title" title={snapshot.track?.title ?? 'Volna'}>
          {snapshot.loading ? 'Загружаем трек…' : snapshot.track?.title ?? 'Выбери музыку в Volna'}
        </div>
        {#if snapshot.track?.source === 'yandex'}
          <button class="mini-icon like" class:active={snapshot.liked} onclick={() => send('like')} title={snapshot.liked ? 'Убрать из Любимых' : 'Добавить в Любимые'} data-no-drag>
            <Heart size={14} fill={snapshot.liked ? 'currentColor' : 'none'} />
          </button>
        {/if}
      </div>
      <div class="mini-artist" title={snapshot.track?.artists.map((a) => a.name).join(', ') ?? ''}>
        {snapshot.track?.artists.map((a) => a.name).join(', ') || (snapshot.track ? 'Исполнитель не указан' : 'Миниплеер подключён к Volna')}
      </div>
      <input class="mini-progress" type="range" min="0" max={Math.max(1, snapshot.duration)} step="0.25" bind:value={seekValue} onchange={onSeekCommit} aria-label="Перемотка" data-no-drag />
      <div class="mini-time"><span>{format(seekValue)}</span><span>{format(snapshot.duration)}</span></div>
    </div>

    <div class="mini-controls" data-no-drag>
      <button class="mini-icon" onclick={() => send('previous')} title="Предыдущий трек" disabled={!snapshot.track}><SkipBack size={16} fill="currentColor" /></button>
      <button class="mini-play" onclick={() => send('toggle-play')} title={snapshot.playing ? 'Пауза' : 'Играть'} disabled={!snapshot.track || snapshot.loading}>
        {#if snapshot.playing}<Pause size={17} fill="currentColor" />{:else}<Play size={17} fill="currentColor" />{/if}
      </button>
      <button class="mini-icon" onclick={() => send('next')} title="Следующий трек" disabled={!snapshot.track}><SkipForward size={16} fill="currentColor" /></button>
    </div>
  </div>

  <div class="mini-tools" data-no-drag>
    {#if expanded}
      <button class="mini-tool" onclick={() => send('open-main')} title="Открыть Volna"><ExternalLink size={14} /><span>Volna</span></button>
      <button class="mini-tool" onclick={() => send('open-stage')} title="Открыть Stage" disabled={!snapshot.track}><Sparkles size={14} /><span>Stage</span></button>
      <label class="mini-volume" title="Громкость"><Volume2 size={14} /><input type="range" min="0" max="1" step="0.01" value={snapshot.volume} oninput={(e) => send('volume', Number((e.currentTarget as HTMLInputElement).value))} aria-label="Громкость" /></label>
    {/if}
    <button class="mini-tool pin" class:active={pinned} onclick={togglePin} title={pinned ? 'Открепить от всех окон' : 'Поверх всех окон'}><Pin size={14} /><span>{pinned ? 'Поверх окон' : 'Закрепить'}</span></button>
    <button class="mini-tool" onclick={toggleExpanded} title={expanded ? 'Свернуть миниплеер' : 'Развернуть миниплеер'}>{#if expanded}<ChevronDown size={14} />{:else}<ChevronUp size={14} />{/if}<span>{expanded ? 'Компактно' : 'Ещё'}</span></button>
    <button class="mini-tool close" onclick={() => win.close()} title="Закрыть миниплеер"><X size={14} /><span>Закрыть</span></button>
  </div>
</div>

<style>
  :global(html), :global(body), :global(#app) { width: 100%; height: 100%; margin: 0; overflow: hidden; background: transparent !important; }
  .mini-window { box-sizing: border-box; width: 100%; height: 100%; padding: 10px 12px 8px; overflow: hidden; color: #f7f6fb; background: linear-gradient(145deg, rgba(30, 29, 38, .96), rgba(15, 15, 21, .97)); border: 1px solid rgba(255,255,255,.13); border-radius: 17px; box-shadow: 0 14px 36px rgba(0,0,0,.42), inset 0 1px 0 rgba(255,255,255,.08); font-family: Inter, "Segoe UI", sans-serif; user-select: none; }
  .mini-main { height: 55px; min-height: 0; display: flex; align-items: center; gap: 11px; }
  .expanded .mini-main { height: 82px; }
  .mini-cover { width: 56px; height: 56px; flex: 0 0 56px; display: grid; place-items: center; overflow: hidden; border: 0; border-radius: 12px; color: rgba(255,255,255,.66); background: rgba(255,255,255,.08); cursor: pointer; font-size: 24px; }
  .mini-cover img { width: 100%; height: 100%; object-fit: cover; }
  .mini-info { flex: 1; min-width: 0; }
  .mini-title-line { display: flex; align-items: center; gap: 5px; }
  .mini-title { min-width: 0; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-size: 13px; font-weight: 650; letter-spacing: -.01em; }
  .mini-artist { margin-top: 3px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: rgba(245,243,250,.62); font-size: 11px; }
  .mini-progress { display: block; width: 100%; height: 3px; margin: 8px 0 3px; accent-color: #e8c84a; cursor: pointer; }
  .mini-time { display: flex; justify-content: space-between; color: rgba(245,243,250,.42); font-size: 9px; font-variant-numeric: tabular-nums; }
  .mini-controls { display: flex; align-items: center; gap: 5px; margin-top: 16px; }
  .mini-icon, .mini-play { display: grid; place-items: center; flex: 0 0 auto; border: 0; cursor: pointer; color: rgba(255,255,255,.8); background: transparent; }
  .mini-icon { width: 24px; height: 28px; border-radius: 8px; }
  .mini-icon:hover, .mini-tool:hover { color: #fff; background: rgba(255,255,255,.1); }
  .mini-icon.like { width: 20px; height: 20px; color: rgba(255,255,255,.55); }
  .mini-icon.like.active { color: #f17b9c; }
  .mini-play { width: 32px; height: 32px; border-radius: 50%; color: #1b1a1e; background: #e8c84a; }
  button:disabled { opacity: .35; cursor: default; }
  .mini-tools { display: flex; align-items: center; justify-content: flex-end; gap: 5px; height: 31px; }
  .mini-tool { display: inline-flex; align-items: center; justify-content: center; gap: 5px; min-width: 26px; height: 26px; padding: 0 7px; border: 0; border-radius: 8px; color: rgba(255,255,255,.6); background: transparent; cursor: pointer; font: inherit; font-size: 10px; }
  .mini-tool.active { color: #e8c84a; }
  .mini-tool.close:hover { color: #ff8296; }
  .mini-volume { display: flex; align-items: center; gap: 5px; width: 95px; margin-right: auto; color: rgba(255,255,255,.62); }
  .mini-volume input { width: 65px; height: 3px; accent-color: #e8c84a; }
</style>
