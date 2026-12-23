<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Minus, Square, X, Bell, Trash2, CheckCheck } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { notifications, type AppNotification } from '../stores/notifications.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { startWindowDrag } from '../utils/windowDrag';

  const appWindow = getCurrentWindow();
  let hovered = $state(false);
  let filter = $state<'all' | 'social' | 'achievement' | 'update'>('all');

  const hideButtons = $derived(player.addons.hide_titlebar.enabled);

  const filteredItems = $derived(
    notifications.items.filter((n) => {
      if (filter === 'all') return true;
      if (filter === 'social') return n.kind === 'jam' || n.kind === 'friend' || n.kind === 'dm' || n.kind === 'support';
      return n.kind === filter;
    })
  );

  function formatNotifTime(ts: number): string {
    const diff = Math.max(0, Math.floor((Date.now() - ts) / 60000));
    if (diff < 1) return 'только что';
    if (diff < 60) return `${diff}м назад`;
    const h = Math.floor(diff / 60);
    if (h < 24) return `${h}ч назад`;
    return `${Math.floor(h / 24)}д назад`;
  }

  function handleNotifAction(n: AppNotification) {
    notifications.closePanel();
    if (n.kind === 'jam' && n.actionData?.code) {
      cloud.joinJam(n.actionData.code);
    } else if (n.kind === 'dm' && n.actionData?.jamChat) {
      cloud.jamDrawerOpen = true;
      cloud.jamActiveTab = 'chat';
      cloud.jamUnread = 0;
    } else if (n.kind === 'friend') {
      player.navigate('community');
    } else if (n.kind === 'update') {
      player.installAvailableUpdate();
    } else if (n.kind === 'achievement') {
      player.navigate('achievements');
    }
  }
</script>

<header
  class="titlebar"
  role="presentation"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
>
  <div class="drag-area" data-tauri-drag-region role="presentation"></div>
  <div class="win-controls" class:auto-hide={hideButtons && !hovered}>
    <button
      class="win-btn bell-btn"
      title="Уведомления"
      onclick={() => notifications.togglePanel()}
    >
      <Bell size={13} />
      {#if notifications.unreadCount > 0}
        <span class="bell-badge">{notifications.unreadCount > 99 ? '99+' : notifications.unreadCount}</span>
      {/if}
    </button>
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

{#if notifications.panelOpen}
  <div
    class="notif-backdrop"
    role="presentation"
    onclick={() => notifications.closePanel()}
  >
    <div
      class="notif-pop liquid-glass"
      role="dialog"
      tabindex="-1"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.key === 'Escape' && notifications.closePanel()}
    >
      <div class="notif-head">
        <span>Уведомления</span>
        <div class="notif-head-btns">
          <button type="button" class="notif-icon-btn" onclick={() => notifications.markAllRead()} title="Прочитать все">
            <CheckCheck size={14} />
          </button>
          <button type="button" class="notif-icon-btn" onclick={() => notifications.clearAll()} title="Очистить всё">
            <Trash2 size={14} />
          </button>
          <button type="button" class="notif-icon-btn" onclick={() => notifications.closePanel()} title="Закрыть">
            <X size={14} />
          </button>
        </div>
      </div>
      <div class="notif-tabs">
        <button type="button" class:active={filter === 'all'} onclick={() => (filter = 'all')}>Все</button>
        <button type="button" class:active={filter === 'social'} onclick={() => (filter = 'social')}>Соц.</button>
        <button type="button" class:active={filter === 'achievement'} onclick={() => (filter = 'achievement')}>Ачивки</button>
        <button type="button" class:active={filter === 'update'} onclick={() => (filter = 'update')}>Апдейты</button>
      </div>
      <div class="notif-list">
        {#if filteredItems.length === 0}
          <div class="notif-empty">Пока нет уведомлений</div>
        {:else}
          {#each filteredItems as n (n.id)}
            <div class="notif-item" class:unread={!n.read}>
              <div class="notif-item-top">
                <span class="notif-title">{n.title}</span>
                <span class="notif-time">{formatNotifTime(n.ts)}</span>
                <button type="button" class="notif-del" onclick={() => notifications.remove(n.id)} title="Удалить">×</button>
              </div>
              <div class="notif-body">{n.body}</div>
              {#if n.actionLabel}
                <button type="button" class="notif-act" onclick={() => handleNotifAction(n)}>{n.actionLabel}</button>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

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
  .bell-btn {
    position: relative;
  }
  .bell-badge {
    position: absolute;
    top: -3px;
    right: -3px;
    min-width: 14px;
    height: 14px;
    padding: 0 3px;
    border-radius: 999px;
    background: #ef4444;
    color: #fff;
    font-size: 9px;
    font-weight: 800;
    line-height: 14px;
    text-align: center;
  }
  .notif-backdrop {
    position: fixed;
    inset: 0;
    z-index: 9400;
  }
  .notif-pop {
    position: fixed;
    top: 38px;
    right: 12px;
    width: 340px;
    max-width: calc(100vw - 24px);
    max-height: 460px;
    display: flex;
    flex-direction: column;
    border-radius: 16px;
    background: rgba(14, 16, 24, 0.94);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow: 0 18px 42px rgba(0, 0, 0, 0.65);
    overflow: hidden;
    color: #fff;
  }
  .notif-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    font-size: 13px;
    font-weight: 700;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .notif-head-btns { display: flex; gap: 4px; }
  .notif-icon-btn {
    width: 26px;
    height: 24px;
    border: none;
    border-radius: 7px;
    background: rgba(255, 255, 255, 0.07);
    color: rgba(255, 255, 255, 0.78);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .notif-icon-btn:hover { background: rgba(255, 255, 255, 0.16); color: #fff; }
  .notif-tabs {
    display: flex;
    gap: 4px;
    padding: 8px 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .notif-tabs button {
    flex: 1;
    padding: 5px 6px;
    border-radius: 8px;
    border: none;
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.68);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
  .notif-tabs button.active { background: rgba(168, 85, 247, 0.28); color: #fff; }
  .notif-list {
    overflow-y: auto;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .notif-empty {
    padding: 28px 12px;
    text-align: center;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
  }
  .notif-item {
    padding: 8px 10px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.07);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .notif-item.unread { border-color: rgba(168, 85, 247, 0.45); background: rgba(168, 85, 247, 0.08); }
  .notif-item-top { display: flex; align-items: center; gap: 6px; }
  .notif-title { font-size: 12px; font-weight: 700; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .notif-time { font-size: 10px; color: rgba(255, 255, 255, 0.45); }
  .notif-del {
    background: none;
    border: none;
    color: rgba(255, 255, 255, 0.45);
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
    padding: 0 2px;
  }
  .notif-del:hover { color: #fca5a5; }
  .notif-body { font-size: 11.5px; color: rgba(255, 255, 255, 0.72); line-height: 1.35; }
  .notif-act {
    align-self: flex-start;
    margin-top: 2px;
    padding: 3px 9px;
    border-radius: 999px;
    border: none;
    background: rgba(168, 85, 247, 0.35);
    color: #fff;
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }
</style>
