<script lang="ts">
  import { onMount } from 'svelte';
  import { ChevronLeft, ChevronRight, Search, SlidersHorizontal, Sparkles } from 'lucide-svelte';
  import { emitTo, listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { player } from './lib/stores/player.svelte';
  import { startWindowDrag } from './lib/utils/windowDrag';
  import LiquidShaderBg from './lib/components/LiquidShaderBg.svelte';
  import SkinWipe from './lib/components/SkinWipe.svelte';
  import TitleBar from './lib/components/TitleBar.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import PlayerBar from './lib/components/PlayerBar.svelte';
  import FullscreenStage from './lib/components/FullscreenStage.svelte';
  import DrainWaveStage from './lib/components/DrainWaveStage.svelte';
  import BetterInfoDrawer from './lib/components/BetterInfoDrawer.svelte';
  import QueueDrawer from './lib/components/QueueDrawer.svelte';
  import SettingsModal from './lib/components/SettingsModal.svelte';
  import WaveView from './lib/views/WaveView.svelte';
  import SearchView from './lib/views/SearchView.svelte';
  import LibraryView from './lib/views/LibraryView.svelte';
  import AlbumView from './lib/views/AlbumView.svelte';
  import ArtistView from './lib/views/ArtistView.svelte';
  import MiniPlayerWindow from './lib/components/MiniPlayerWindow.svelte';

  const isMiniWindow = getCurrentWindow().label === 'mini-player';
  let lastMiniStateKey = '';
  let lastMiniStateAt = 0;

  function sendMiniPlayerState(force = false) {
    if (isMiniWindow) return;
    const track = player.currentTrack;
    const key = track ? track.source + ':' + track.id : '';
    const now = performance.now();
    if (!force && key === lastMiniStateKey && now - lastMiniStateAt < 140) return;
    lastMiniStateKey = key;
    lastMiniStateAt = now;
    void emitTo('mini-player', 'mini-player-state', {
      track,
      playing: player.isPlaying,
      loading: player.isLoadingTrack,
      position: player.telemetry.position_sec,
      duration: player.telemetry.duration_sec || (track ? track.duration_ms / 1000 : 0),
      liked: player.isLiked(track),
      volume: player.settings?.volume ?? 0.8,
    }).catch(() => {});
  }

  onMount(() => {
    if (isMiniWindow) return;
    player.init();

    let unlistenMiniCommand: (() => void) | undefined;
    let unlistenMiniRequest: (() => void) | undefined;
    void listen<{ action: string; value?: number }>('mini-player-command', async ({ payload }) => {
      switch (payload.action) {
        case 'toggle-play': await player.togglePlay(); break;
        case 'previous': player.prev(); break;
        case 'next': player.next(); break;
        case 'seek': if (typeof payload.value === 'number') await player.seek(payload.value); break;
        case 'volume': if (typeof payload.value === 'number') await player.setVolume(payload.value); break;
        case 'like': if (player.currentTrack) await player.toggleLike(player.currentTrack); break;
        case 'open-stage':
          player.stageOpen = true;
          await getCurrentWindow().show();
          await getCurrentWindow().setFocus();
          break;
        case 'open-main': await getCurrentWindow().show(); await getCurrentWindow().setFocus(); break;
      }
      sendMiniPlayerState(true);
    }).then((fn) => (unlistenMiniCommand = fn));
    void listen('mini-player-request-state', () => sendMiniPlayerState(true))
      .then((fn) => (unlistenMiniRequest = fn));

    const onKeyDown = (e: KeyboardEvent) => {
      const tg = e.target as HTMLElement | null;
      const inInput = !!(tg && (tg.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(tg.tagName)));

      if (e.ctrlKey && e.shiftKey && e.code === 'KeyC') {
        e.preventDefault();
        player.copyCurrentTrackName();
        return;
      }
      if (e.ctrlKey && e.shiftKey && e.code === 'KeyB' && player.currentTrack) {
        e.preventDefault();
        player.stageOpen = !player.stageOpen;
        return;
      }
      if (e.ctrlKey && e.shiftKey && e.code === 'KeyZ' && !player.stageOpen) {
        e.preventDefault();
        player.zenMode = !player.zenMode;
        return;
      }
      if (e.key === 'Escape') {
        if (player.stageOpen) { player.stageOpen = false; return; }
        if (player.fullscreenOpen) { player.fullscreenOpen = false; return; }
        if (player.settingsOpen) { player.settingsOpen = false; return; }
        if (player.zenMode) { player.zenMode = false; return; }
        if (player.queueOpen) { player.queueOpen = false; return; }
        if (player.betterInfoOpen) { player.betterInfoOpen = false; return; }
      }
      if (!inInput && e.code === 'Space' && !e.ctrlKey && !e.altKey && !e.metaKey) {
        const isBtn = tg && tg.tagName === 'BUTTON';
        if (!isBtn && player.currentTrack) {
          e.preventDefault();
          player.togglePlay();
        }
      }
    };

    const onRippleClick = (e: MouseEvent) => {
      const b = (e.target as HTMLElement | null)?.closest('.cta, .play-btn, .pc-play, .fs-play') as HTMLElement | null;
      if (!b) return;
      const r = b.getBoundingClientRect();
      const size = Math.max(r.width, r.height);
      const s = document.createElement('span');
      s.className = 'ripple';
      s.style.cssText = `width:${size}px;height:${size}px;left:${e.clientX - r.left - size / 2}px;top:${e.clientY - r.top - size / 2}px`;
      b.style.position = b.style.position || 'relative';
      b.style.overflow = 'hidden';
      b.appendChild(s);
      setTimeout(() => s.remove(), 650);
    };

    window.addEventListener('keydown', onKeyDown);
    document.addEventListener('click', onRippleClick);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('click', onRippleClick);
      unlistenMiniCommand?.();
      unlistenMiniRequest?.();
    };
  });

  $effect(() => {
    if (isMiniWindow) return;
    const track = player.currentTrack;
    const playing = player.isPlaying;
    const loading = player.isLoadingTrack;
    const telemetry = player.telemetry;
    const volume = player.settings?.volume;
    const liked = player.isLiked(track);
    void [track, playing, loading, telemetry, volume, liked];
    sendMiniPlayerState();
  });

  const dw = $derived(player.addons.drainwave);

  const borderMode = $derived(
    dw.enabled && dw.bordersMain ? dw.borders : 'none'
  );
</script>

{#if isMiniWindow}
  <MiniPlayerWindow />
{:else}
<LiquidShaderBg />
<TitleBar />
<SkinWipe />

{#if dw.enabled && dw.debugHud}
  <div class="dw-hud">
    <div>PULSE: {(player.telemetry.bass * 100).toFixed(0)}% | IMP: {(player.telemetry.beat_impulse * 100).toFixed(0)}%</div>
    <div>SRC: {player.currentTrack?.source ?? '-'} | LYR: {player.lyrics?.source ?? '-'}</div>
  </div>
{/if}

<div class="shell DefaultLayout_root">
  {#if player.zenMode && player.currentTrack}
    <div class="zen-center">
      <button class="zen-cover" onclick={() => (player.zenMode = false)} title="Выйти из Zen режима (Ctrl+Shift+Z)">
        {#if player.currentTrack.cover_url}
          <img
            src={player.currentTrack.cover_url.replace('400x400', '1000x1000')}
            alt={player.currentTrack.title}
            style="transform: scale({1 + (player.isPlaying ? player.telemetry.bass * 0.06 : 0)});"
          />
        {:else}
          <div class="zen-empty">♪</div>
        {/if}
      </button>
      <div class="zen-title">{player.currentTrack.title}</div>
      <div class="zen-art">{player.currentTrack.artists.map((a) => a.name).join(', ')}</div>
    </div>
  {:else}
    <div class="main-row DefaultLayout_content">
      <Sidebar />
      <main
        class="content Content_main__ liquid-glass border-{borderMode}"
      >
        <div class="content-topbar" role="presentation" onmousedown={startWindowDrag}>
          <div class="nav-arrows">
            <button
              class="btn-ghost nav-arr"
              disabled={!player.canGoBack}
              onclick={() => player.goBack()}
              title="Назад"
            >
              <ChevronLeft size={18} />
            </button>
            <button
              class="btn-ghost nav-arr"
              disabled={!player.canGoForward}
              onclick={() => player.goForward()}
              title="Вперёд"
            >
              <ChevronRight size={18} />
            </button>
          </div>
          <div class="topbar-actions">
            {#if player.activeTab !== 'search'}
              <button class="topbar-search" onclick={() => player.navigate('search')}>
                <Search size={14} />
                <span>Трек, альбом, исполнитель...</span>
              </button>
            {/if}
            <button
              class="btn-ghost nav-arr"
              title="Настройки и аддоны"
              onclick={() => player.openSettings('addons')}
            >
              <SlidersHorizontal size={16} />
            </button>
          </div>
        </div>

        <div class="content-scroll">
          {#if player.activeTab === 'wave'}
            <WaveView />
          {:else if player.activeTab === 'search'}
            <SearchView />
          {:else if player.activeTab === 'collection'}
            <LibraryView />
          {:else if player.activeTab === 'album'}
            <AlbumView />
          {:else if player.activeTab === 'artist'}
            <ArtistView />
          {/if}
        </div>
      </main>
    </div>
  {/if}

  <PlayerBar />
</div>

<FullscreenStage />
<DrainWaveStage />
<BetterInfoDrawer />
<QueueDrawer />
<SettingsModal />

{#if dw.enabled && dw.showButton && player.currentTrack && !player.stageOpen && !player.fullscreenOpen}
  <button
    class="dw-float-btn"
    title="Открыть сцену DrainWave (Ctrl+Shift+B)"
    onclick={() => (player.stageOpen = true)}
  >
    <Sparkles size={16} />
  </button>
{/if}

{#if player.toastMsg}
  <div class="toast liquid-glass">{player.toastMsg}</div>
{/if}
{/if}

<style>
  .shell {
    position: relative;
    z-index: 10;
    width: 100%;
    height: 100%;
    padding: 34px 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .dw-float-btn {
    position: fixed;
    right: 22px;
    bottom: 112px;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    border: 1px solid rgba(var(--dw-a), 0.6);
    background: rgba(10, 10, 14, 0.72);
    color: rgb(var(--dw-b));
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    z-index: 30;
    opacity: 0.45;
    transition: opacity 0.2s ease, transform 0.2s ease;
  }
  .dw-float-btn:hover {
    opacity: 1;
    transform: scale(1.1);
  }

  .main-row {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 12px;
  }

  .content {
    flex: 1;
    min-width: 0;
    border-radius: var(--dw-r, 18px);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .content-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 22px 8px;
    flex-shrink: 0;
  }

  .nav-arrows {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .nav-arr {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.06);
  }

  .nav-arr:disabled {
    opacity: 0.3;
    cursor: default;
  }

  .topbar-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .topbar-search {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.55);
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    min-width: 210px;
  }

  .topbar-search:hover {
    background: rgba(255, 255, 255, 0.09);
    color: rgba(255, 255, 255, 0.85);
  }

  .content-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px 24px 24px;
  }

  .content.border-accent,
  .content.border-chameleon {
    outline: 1.5px solid rgba(var(--dw-a), 0.55);
    outline-offset: -2px;
  }

  .content.border-rainbow {
    outline: 1.5px solid rgba(var(--dw-b), 0.65);
    outline-offset: -2px;
  }

  .dw-hud {
    position: fixed;
    left: 12px;
    top: 40px;
    z-index: 250;
    padding: 6px 10px;
    border-radius: 7px;
    background: rgba(0, 0, 0, 0.78);
    color: #b7ffbd;
    font: 11px/1.4 Consolas, monospace;
    pointer-events: none;
  }

  .toast {
    position: fixed;
    bottom: 112px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 200;
    padding: 9px 18px;
    border-radius: 99px;
    font-size: 13px;
    font-weight: 600;
    color: #fff;
    pointer-events: none;
  }

  .zen-center {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }

  .zen-cover {
    width: min(42vh, 42vw);
    aspect-ratio: 1;
    border-radius: 18px;
    overflow: hidden;
    border: none;
    padding: 0;
    background: rgba(255, 255, 255, 0.06);
    box-shadow: 0 30px 80px -20px rgba(var(--dw-a), 0.8), 0 0 0 1px rgba(255, 255, 255, 0.08);
    cursor: pointer;
  }

  .zen-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: transform 0.08s linear;
  }

  .zen-empty {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 64px;
  }

  .zen-title {
    margin-top: 10px;
    font-size: 26px;
    font-weight: 800;
    text-shadow: 0 2px 18px rgba(0, 0, 0, 0.6);
  }

  .zen-art {
    font-size: 15px;
    opacity: 0.72;
  }
</style>
