<script lang="ts">
  import { onMount } from 'svelte';
  import { getVersion } from '@tauri-apps/api/app';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Minus, Square, X } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { startWindowDrag } from '../utils/windowDrag';

  const appWindow = getCurrentWindow();
  let hovered = $state(false);
  let version = $state('0.1.0');

  const hideButtons = $derived(player.addons.hide_titlebar.enabled);
  const versionMover = $derived(player.addons.version_mover);

  onMount(() => {
    getVersion().then((value) => (version = value)).catch(() => {});
  });
</script>

<header
  class="titlebar"
  role="presentation"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
>
  <div class="drag-area" role="presentation" onmousedown={startWindowDrag}></div>
  {#if versionMover.enabled && !versionMover.hidden}
    <span
      class="version-label pos-{versionMover.position}"
      style="background: {versionMover.bgColor}; opacity: {Math.max(0.1, Math.min(1, Number(versionMover.opacity) / 100))};"
      title="Версия Volna PulseSync"
    >v{version}</span>
  {/if}
  <div class="win-controls" class:auto-hide={hideButtons && !hovered}>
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
    z-index: 550;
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

  .version-label {
    position: absolute;
    left: 12px;
    z-index: 1;
    padding: 2px 7px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    border-radius: 5px;
    color: rgba(255, 255, 255, 0.78);
    font: 9px/1.3 ui-monospace, Consolas, monospace;
    pointer-events: none;
  }
  .version-label.pos-top { top: 2px; }
  .version-label.pos-center { top: 50%; transform: translateY(-50%); }
  .version-label.pos-bottom { bottom: 2px; }

  .win-controls {
    display: flex;
    align-items: center;
    gap: 4px;
    pointer-events: auto;
    transition: opacity 0.22s ease, transform 0.22s ease;
  }

  .win-controls.auto-hide {
    opacity: 0;
    transform: translateY(-4px);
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
