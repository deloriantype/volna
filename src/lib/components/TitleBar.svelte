<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Minus, Square, X } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { startWindowDrag } from '../utils/windowDrag';

  const appWindow = getCurrentWindow();
  let hovered = $state(false);
  let leaveTimer: ReturnType<typeof setTimeout> | null = null;

  function onEnter() {
    if (leaveTimer) {
      clearTimeout(leaveTimer);
      leaveTimer = null;
    }
    hovered = true;
  }

  function onLeave() {
    if (leaveTimer) clearTimeout(leaveTimer);
    leaveTimer = setTimeout(() => {
      hovered = false;
      leaveTimer = null;
    }, 160);
  }

  const hideButtons = $derived(player.addons.hide_titlebar.enabled);
</script>

<header
  class="titlebar"
  role="presentation"
  onmouseenter={onEnter}
  onmouseleave={onLeave}
>
  <div class="drag-area" data-tauri-drag-region role="presentation"></div>
  <div class="win-controls" class:auto-hide={hideButtons && !hovered} role="presentation" onmouseenter={onEnter} onmouseleave={onLeave}>
    <button class="win-btn" title="Свернуть" onclick={() => appWindow.minimize()}>
      <Minus size={14} />
    </button>
    <button class="win-btn" title="Развернуть" onclick={() => appWindow.toggleMaximize()}>
      <Square size={12} />
    </button>
    <button class="win-btn close" title="Закрыть" onclick={() => appWindow.close()}>
      <X size={14} />
    </button>
  </div>
</header>

<style>
  .titlebar {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 32px;
    z-index: 900;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding-right: 8px;
    pointer-events: none;
  }

  .drag-area {
    flex: 1;
    height: 100%;
    pointer-events: auto;
  }

  .win-controls {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 100%;
    pointer-events: auto;
    transition: opacity 0.2s ease;
  }

  .win-controls.auto-hide {
    opacity: 0;
  }

  .win-btn {
    width: 30px;
    height: 24px;
    border: none;
    border-radius: 7px;
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.8);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease;
  }

  .win-btn:hover {
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
  }

  .win-btn.close:hover {
    background: rgba(239, 68, 68, 0.85);
    color: #fff;
  }
</style>
