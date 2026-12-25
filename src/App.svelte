<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { ChevronLeft, Search, SlidersHorizontal, Sparkles, RefreshCw, Bell, CheckCheck, Trash2, X } from 'lucide-svelte';
  import { player } from './lib/stores/player.svelte';
  import { notifications, type AppNotification } from './lib/stores/notifications.svelte';
  import { startWindowDrag } from './lib/utils/windowDrag';
  import LiquidShaderBg from './lib/components/LiquidShaderBg.svelte';
  import SkinWipe from './lib/components/SkinWipe.svelte';
  import TitleBar from './lib/components/TitleBar.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import AirDesktopShell from './lib/components/AirDesktopShell.svelte';
  import PlayerBar from './lib/components/PlayerBar.svelte';
  import FullscreenStage from './lib/components/FullscreenStage.svelte';
  import DrainWaveStage from './lib/components/DrainWaveStage.svelte';
  import BetterInfoDrawer from './lib/components/BetterInfoDrawer.svelte';
  import QueueDrawer from './lib/components/QueueDrawer.svelte';
  import BugReportModal from './lib/components/BugReportModal.svelte';
  import LegalModal from './lib/components/LegalModal.svelte';
  import SettingsModal from './lib/components/SettingsModal.svelte';
  import EqModal from './lib/components/EqModal.svelte';
  import MiniPlayer from './lib/components/MiniPlayer.svelte';
  import WaveView from './lib/views/WaveView.svelte';
  import SearchView from './lib/views/SearchView.svelte';
  import LibraryView from './lib/views/LibraryView.svelte';
  import AlbumView from './lib/views/AlbumView.svelte';
  import ArtistView from './lib/views/ArtistView.svelte';
  import AchievementsView from './lib/views/AchievementsView.svelte';
  import AchievementToast from './lib/components/AchievementToast.svelte';
  import IncomingCallOverlay from './lib/components/IncomingCallOverlay.svelte';
  import { achievements } from './lib/stores/achievements.svelte';
  import CommunityView from './lib/views/CommunityView.svelte';
  import JamDrawer from './lib/components/JamDrawer.svelte';
  import { cloud } from './lib/stores/cloud.svelte';

  onMount(() => {
    player.init();

    const onKeyDown = (e: KeyboardEvent) => {
      if (cloud.user?.banned) return;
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
        if (player.eqOpen) { player.eqOpen = false; return; }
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

    const syncMaxClass = () => {
      getCurrentWindow()
        .isMaximized()
        .then((m) => document.documentElement.classList.toggle('win-maximized', m))
        .catch(() => {});
    };
    syncMaxClass();

    const syncVisibility = () => {
      document.documentElement.classList.toggle('volna-hidden', document.hidden);
    };
    syncVisibility();

    const onPaste = (e: ClipboardEvent) => {
      const tg = e.target as HTMLElement | null;
      const inInput = !!(tg && (tg.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(tg.tagName)));
      if (inInput) return;
      const text = e.clipboardData?.getData('text')?.trim() ?? '';
      if (!text) return;
      const lower = text.toLowerCase();
      if (
        lower.startsWith('volna://') ||
        /^https?:\/\/(open\.spotify\.com|music\.yandex\.(ru|com)|([^/]+\.)?soundcloud\.com|deloriantype\.github\.io\/volna\/open\.html)\//i.test(text) ||
        /^https?:\/\/deloriantype\.github\.io\/volna\/open\.html(\?|$)/i.test(text) ||
        /^https?:\/\/[^/]+\/(?:j|jam)\/[A-Za-z0-9]{4,12}(?:[?#]|$)/i.test(text) ||
        /^https?:\/\/[^/]+\/invite\/[A-Za-z0-9_-]+(?:[?#]|$)/i.test(text)
      ) {
        e.preventDefault();
        player.openExternalUrl(text);
      }
    };

    window.addEventListener('resize', syncMaxClass);
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('paste', onPaste);
    document.addEventListener('click', onRippleClick);
    document.addEventListener('visibilitychange', syncVisibility);
    return () => {
      window.removeEventListener('resize', syncMaxClass);
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('paste', onPaste);
      document.removeEventListener('click', onRippleClick);
      document.removeEventListener('visibilitychange', syncVisibility);
    };
  });

  let notifFilter = $state<'all' | 'social' | 'achievement' | 'update'>('all');
  const filteredNotifs = $derived(
    notifications.items.filter((n) => {
      if (notifFilter === 'all') return true;
      if (notifFilter === 'social') return n.kind === 'jam' || n.kind === 'friend' || n.kind === 'dm' || n.kind === 'support';
      return n.kind === notifFilter;
    })
  );

  function fmtNotifTime(ts: number): string {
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
    } else if (n.kind === 'dm' && n.actionData?.dmUserId) {
      player.navigate('community');
      cloud.openDm({
        id: n.actionData.dmUserId,
        username: n.actionData.dmUsername || 'Друг',
        avatar_url: n.actionData.dmAvatar || '',
      });
    } else if (n.kind === 'dm' && n.actionData?.jamChat) {
      cloud.jamDrawerOpen = true;
      cloud.jamActiveTab = 'chat';
      cloud.jamUnread = 0;
    } else if (n.kind === 'friend') {
      player.navigate('community');
    } else if (n.actionData?.openUrl) {
      cloud.openExternalUrl(n.actionData.openUrl);
    } else if (n.kind === 'update') {
      player.installAvailableUpdate();
    } else if (n.kind === 'achievement') {
      player.navigate('achievements');
    }
  }

  async function refreshCurrentView() {
    player.showToast('Обновление...');
    if (player.activeTab === 'community') {
      await Promise.all([
        cloud.loadPlaylists(),
        cloud.token ? cloud.loadFriends() : Promise.resolve(),
        cloud.token ? cloud.fetchMe() : Promise.resolve(),
      ]);
    } else if (player.activeTab === 'collection') {
      await Promise.all([
        player.loadCustomPlaylists(),
        player.account ? player.loadLikedTracks('yandex', true) : Promise.resolve(),
        player.spAccount ? player.loadLikedTracks('spotify', true) : Promise.resolve(),
        player.scAccount ? player.loadLikedTracks('soundcloud', true) : Promise.resolve(),
      ]);
    } else if (player.activeTab === 'album' && player.selectedAlbumId) {
      player.openAlbum(player.selectedAlbumId);
    } else if (player.activeTab === 'artist' && player.selectedArtist) {
      player.openArtist(player.selectedArtist.source, player.selectedArtist.id);
    } else {
      await player.loadCustomPlaylists();
      if (cloud.token) await cloud.fetchMe();
    }
  }

  const dw = $derived(player.addons.drainwave);

  const borderMode = $derived(
    dw.enabled && dw.bordersMain ? dw.borders : 'none'
  );

  let prevFs = false;
  let prevStage = false;
  let prevLyrics = false;
  let prevEq = false;
  let prevZen = false;
  let prevBi = false;
  let prevShuffle = player.shuffle;
  let prevRepeat = player.repeat;

  $effect(() => {
    const fs = player.fullscreenOpen;
    if (fs && !prevFs) achievements.recordEvent('fullscreen_open');
    prevFs = fs;

    const st = player.stageOpen;
    if (st && !prevStage) achievements.recordEvent('stage_open');
    prevStage = st;

    const lyr = (fs || st) && !!player.lyrics;
    if (lyr && !prevLyrics) achievements.recordEvent('lyrics_open');
    prevLyrics = lyr;

    const eq = player.eqOpen;
    if (eq && !prevEq) achievements.recordEvent('eq_open');
    prevEq = eq;

    const zen = player.zenMode;
    if (zen && !prevZen) achievements.recordEvent('zen_open');
    prevZen = zen;

    const bi = player.betterInfoOpen;
    if (bi && !prevBi) achievements.recordEvent('betterinfo_open');
    prevBi = bi;

    const sh = player.shuffle;
    if (sh !== prevShuffle) {
      prevShuffle = sh;
      achievements.recordEvent('shuffle_toggle');
    }

    const rep = player.repeat;
    if (rep !== prevRepeat) {
      prevRepeat = rep;
      achievements.recordEvent('repeat_toggle');
    }
  });
</script>

<LiquidShaderBg />
{#if player.miniMode}
  <MiniPlayer />
{:else}
<TitleBar />
<SkinWipe />

{#if player.updateBannerVisible && player.availableUpdate}
  <div class="upd-pill liquid-glass" role="status">
    <span>✨ Доступно обновление <b>Volna v{player.availableUpdate.version}</b></span>
    <button
      type="button"
      class="upd-btn"
      disabled={player.installingUpdate}
      onclick={() => player.installAvailableUpdate()}
    >
      {player.installingUpdate ? 'Установка...' : 'Обновить'}
    </button>
    <button type="button" class="upd-x" onclick={() => player.dismissUpdateBanner()} title="Скрыть">×</button>
  </div>
{/if}

{#if dw.enabled && dw.debugHud}
  <div class="dw-hud">
    <div>PULSE: {(player.telemetry.bass * 100).toFixed(0)}% | IMP: {(player.telemetry.beat_impulse * 100).toFixed(0)}%</div>
    <div>SRC: {player.currentTrack?.source ?? '-'} | LYR: {player.lyrics?.source ?? '-'}</div>
  </div>
{/if}

<div class="shell DefaultLayout_root" style:display={!player.zenMode && player.activeTab !== 'community' && player.activeTab !== 'achievements' ? 'none' : undefined}>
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
    <PlayerBar />
  {:else}
    <div class="main-row DefaultLayout_content">
      <Sidebar />
      <div class="right-col">
        <main class="content Content_main__ border-{borderMode}">
          <div class="content-topbar" data-tauri-drag-region role="presentation">
            <div class="nav-arrows">
              {#if player.canGoBack}
                <button
                  class="btn-ghost nav-arr"
                  onclick={() => player.goBack()}
                  title="Назад"
                >
                  <ChevronLeft size={18} />
                </button>
              {/if}
              <button
                class="btn-ghost nav-arr"
                onclick={refreshCurrentView}
                title="Обновить"
              >
                <RefreshCw size={15} />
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
                class="btn-ghost nav-arr bell-btn"
                title="Уведомления"
                onclick={() => notifications.togglePanel()}
              >
                <Bell size={16} />
                {#if notifications.unreadCount > 0}
                  <span class="bell-badge">{notifications.unreadCount > 99 ? '99+' : notifications.unreadCount}</span>
                {/if}
              </button>
              <button
                class="btn-ghost nav-arr"
                title="Настройки и аддоны"
                onclick={() => player.openSettings('addons')}
              >
                <SlidersHorizontal size={16} />
              </button>
            </div>
          </div>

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
                  <button type="button" class:active={notifFilter === 'all'} onclick={() => (notifFilter = 'all')}>Все</button>
                  <button type="button" class:active={notifFilter === 'social'} onclick={() => (notifFilter = 'social')}>Соц.</button>
                  <button type="button" class:active={notifFilter === 'achievement'} onclick={() => (notifFilter = 'achievement')}>Ачивки</button>
                  <button type="button" class:active={notifFilter === 'update'} onclick={() => (notifFilter = 'update')}>Апдейты</button>
                </div>
                <div class="notif-list">
                  {#if filteredNotifs.length === 0}
                    <div class="notif-empty">Пока нет уведомлений</div>
                  {:else}
                    {#each filteredNotifs as n (n.id)}
                      <div class="notif-item" class:unread={!n.read}>
                        <div class="notif-item-top">
                          <span class="notif-title">{n.title}</span>
                          <span class="notif-time">{fmtNotifTime(n.ts)}</span>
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
            {:else if player.activeTab === 'achievements'}
              <AchievementsView />
            {:else if player.activeTab === 'community'}
              <CommunityView />
            {/if}
          </div>
        </main>
        <div class="pb-dock">
          <PlayerBar />
        </div>
      </div>
    </div>
  {/if}
</div>

{#if !player.zenMode && player.activeTab !== 'community' && player.activeTab !== 'achievements'}
  <AirDesktopShell />
{/if}

<FullscreenStage />
<DrainWaveStage />
{#if player.betterInfoOpen}<BetterInfoDrawer />{/if}
<QueueDrawer />
<JamDrawer />
<BugReportModal />
<LegalModal />
{#if player.settingsOpen}<SettingsModal />{/if}
{#if player.eqOpen}<EqModal />{/if}
{/if}

{#if cloud.user?.banned}
  <div class="ban-overlay" role="alertdialog" aria-modal="true">
    <div class="ban-card liquid-glass">
      <div class="ban-ico">🚫</div>
      <h1>Доступ к Volna заблокирован</h1>
      <p class="ban-reason">{cloud.user.ban_reason || 'Нарушение правил сообщества'}</p>
      <div class="ban-actions">
        <button type="button" class="ban-btn" onclick={() => cloud.fetchMe()}>Проверить статус</button>
        <button type="button" class="ban-btn sec" onclick={() => cloud.logout()}>Выйти из Volna ID</button>
      </div>
    </div>
  </div>
{/if}

{#if dw.enabled && dw.showButton && player.currentTrack && !player.stageOpen && !player.fullscreenOpen}
  <button
    class="dw-float-btn"
    title="Открыть сцену DrainWave (Ctrl+Shift+B)"
    onclick={() => (player.stageOpen = true)}
  >
    <Sparkles size={16} />
  </button>
{/if}

{#if cloud.pendingJamInvite}
  <div class="jam-invite-toast liquid-glass" role="dialog" aria-label="Приглашение в Jam">
    <div class="ji-av">
      {#if cloud.pendingJamInvite.from_avatar}
        <img src={cloud.pendingJamInvite.from_avatar} alt={cloud.pendingJamInvite.from_name} />
      {:else}
        <span>{cloud.pendingJamInvite.from_name.slice(0, 1).toUpperCase()}</span>
      {/if}
    </div>
    <div class="ji-info">
      <div class="ji-title">{cloud.pendingJamInvite.from_name} зовёт в Volna Jam</div>
      <div class="ji-sub">Комната {cloud.pendingJamInvite.code}</div>
    </div>
    <div class="ji-actions">
      <button type="button" class="ji-btn accept" onclick={() => cloud.acceptJamInvite()}>Подключиться</button>
      <button type="button" class="ji-btn" onclick={() => cloud.dismissJamInvite()}>✕</button>
    </div>
  </div>
{/if}

{#if player.toastMsg}
  <div class="toast liquid-glass">{player.toastMsg}</div>
{/if}
<AchievementToast />
<IncomingCallOverlay />

<style>
  .shell {
    position: relative;
    z-index: 10;
    width: 100%;
    height: 100%;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0;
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
    gap: 0;
  }

  .right-col {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 0;
    background: rgba(10, 10, 16, 0.28);
  }

  .pb-dock {
    padding: 0 16px 14px;
    flex-shrink: 0;
  }

  .content {
    flex: 1;
    min-width: 0;
    border-radius: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .content-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 36px 26px 12px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    background: rgba(255, 255, 255, 0.015);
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
    padding: 7px 14px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.055);
    color: rgba(255, 255, 255, 0.58);
    font-size: 12.5px;
    font-family: inherit;
    cursor: pointer;
    min-width: 230px;
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }

  .topbar-search:hover {
    background: rgba(255, 255, 255, 0.09);
    color: rgba(255, 255, 255, 0.85);
  }

  .content-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 24px 22px;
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

  :global(html.volna-hidden) *,
  :global(html.volna-hidden) *::before,
  :global(html.volna-hidden) *::after {
    animation-play-state: paused !important;
    transition: none !important;
  }

  .ban-overlay {
    position: fixed;
    inset: 0;
    z-index: 999999;
    background: rgba(6, 8, 14, 0.96);
    backdrop-filter: blur(22px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }
  .ban-card {
    max-width: 440px;
    width: 100%;
    padding: 32px 28px;
    border-radius: 22px;
    text-align: center;
    border: 1px solid rgba(239, 68, 68, 0.45);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }
  .ban-ico { font-size: 46px; }
  .ban-card h1 { margin: 0; font-size: 22px; color: #fca5a5; }
  .ban-reason { margin: 0; font-size: 14px; color: rgba(255, 255, 255, 0.8); }
  .ban-actions { display: flex; gap: 10px; margin-top: 8px; }
  .ban-btn {
    padding: 9px 16px; border-radius: 999px; border: none; background: #fff; color: #111;
    font-weight: 700; font-size: 13px; cursor: pointer;
  }
  .ban-btn.sec {
    background: rgba(255,255,255,0.1); color: #fff; border: 1px solid rgba(255,255,255,0.18);
  }
  .jam-invite-toast {
    position: fixed;
    top: 48px;
    right: 18px;
    z-index: 260;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 16px;
    border: 1px solid rgba(var(--dw-b), 0.48);
    box-shadow: 0 18px 42px rgba(0, 0, 0, 0.65);
    max-width: 390px;
  }
  .ji-av {
    width: 38px; height: 38px; border-radius: 50%; overflow: hidden; flex-shrink: 0;
    background: rgba(var(--dw-a), 0.4); display: flex; align-items: center; justify-content: center;
    font-weight: 800; color: #fff;
  }
  .ji-av img { width: 100%; height: 100%; object-fit: cover; }
  .ji-info { min-width: 0; flex: 1; }
  .ji-title { font-size: 13px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ji-sub { font-size: 11.5px; color: rgba(255,255,255,0.65); }
  .ji-actions { display: flex; gap: 6px; }
  .ji-btn {
    padding: 6px 11px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.16);
    background: rgba(255,255,255,0.08); color: #fff; font-size: 12px; font-weight: 700; cursor: pointer;
  }
  .ji-btn.accept { background: rgb(var(--dw-a)); border-color: transparent; }
  .upd-pill {
    position: fixed;
    top: 38px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 9300;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 12px;
    border-radius: 999px;
    background: rgba(16, 18, 28, 0.88);
    border: 1px solid rgba(168, 85, 247, 0.45);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.5);
    font-size: 12px;
    color: #fff;
    animation: updDrop 0.25s ease-out;
  }
  .upd-btn {
    padding: 4px 10px;
    border-radius: 999px;
    border: none;
    background: linear-gradient(135deg, #a855f7, #ec4899);
    color: #fff;
    font-size: 11.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .upd-x {
    background: none;
    border: none;
    color: rgba(255, 255, 255, 0.65);
    font-size: 15px;
    line-height: 1;
    cursor: pointer;
    padding: 0 2px;
  }
  @keyframes updDrop {
    from { opacity: 0; transform: translate(-50%, -8px); }
    to { opacity: 1; transform: translate(-50%, 0); }
  }
  .bell-btn { position: relative; }
  .bell-badge {
    position: absolute; top: 2px; right: 2px; min-width: 14px; height: 14px; padding: 0 3px;
    border-radius: 999px; background: #ef4444; color: #fff; font-size: 9px; font-weight: 800;
    line-height: 14px; text-align: center;
  }
  .notif-backdrop { position: fixed; inset: 0; z-index: 9400; }
  .notif-pop {
    position: fixed; top: 82px; right: 24px; width: 340px; max-width: calc(100vw - 24px); max-height: 460px;
    display: flex; flex-direction: column; border-radius: 16px; background: rgba(14, 16, 24, 0.94);
    border: 1px solid rgba(255, 255, 255, 0.16); box-shadow: 0 18px 42px rgba(0, 0, 0, 0.65);
    overflow: hidden; color: #fff;
  }
  .notif-head {
    display: flex; align-items: center; justify-content: space-between; padding: 10px 12px;
    font-size: 13px; font-weight: 700; border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .notif-head-btns { display: flex; gap: 4px; }
  .notif-icon-btn {
    width: 26px; height: 24px; border: none; border-radius: 7px; background: rgba(255, 255, 255, 0.07);
    color: rgba(255, 255, 255, 0.78); display: inline-flex; align-items: center; justify-content: center; cursor: pointer;
  }
  .notif-icon-btn:hover { background: rgba(255, 255, 255, 0.16); color: #fff; }
  .notif-tabs { display: flex; gap: 4px; padding: 8px 10px; border-bottom: 1px solid rgba(255, 255, 255, 0.08); }
  .notif-tabs button {
    flex: 1; padding: 5px 6px; border-radius: 8px; border: none; background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.68); font-size: 11px; font-weight: 600; cursor: pointer;
  }
  .notif-tabs button.active { background: rgba(168, 85, 247, 0.28); color: #fff; }
  .notif-list { overflow-y: auto; padding: 8px; display: flex; flex-direction: column; gap: 6px; }
  .notif-empty { padding: 28px 12px; text-align: center; font-size: 12px; color: rgba(255, 255, 255, 0.5); }
  .notif-item {
    padding: 8px 10px; border-radius: 10px; background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.07); display: flex; flex-direction: column; gap: 4px;
  }
  .notif-item.unread { border-color: rgba(168, 85, 247, 0.45); background: rgba(168, 85, 247, 0.08); }
  .notif-item-top { display: flex; align-items: center; gap: 6px; }
  .notif-title { font-size: 12px; font-weight: 700; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .notif-time { font-size: 10px; color: rgba(255, 255, 255, 0.45); }
  .notif-del { background: none; border: none; color: rgba(255, 255, 255, 0.45); cursor: pointer; font-size: 14px; line-height: 1; padding: 0 2px; }
  .notif-del:hover { color: #fca5a5; }
  .notif-body { font-size: 11.5px; color: rgba(255, 255, 255, 0.72); line-height: 1.35; }
  .notif-act {
    align-self: flex-start; margin-top: 2px; padding: 3px 9px; border-radius: 999px; border: none;
    background: rgba(168, 85, 247, 0.35); color: #fff; font-size: 11px; font-weight: 600; cursor: pointer;
  }
</style>
