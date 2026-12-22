<script lang="ts">
  import { Search, Home, Library, Heart, Flame, Disc, Settings, Clock, User, ShieldCheck, ChevronDown, Trophy, Users, Radio, Bug } from 'lucide-svelte';
  import { player, formatDurationReadable } from '../stores/player.svelte';
  import { achievements } from '../stores/achievements.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { thumbCover } from '../utils/covers';
  import { startWindowDrag } from '../utils/windowDrag';

  const dw = $derived(player.addons.drainwave);

  // Collapsible pinned-artist groups (one per connected platform)
  let spPinsOpen = $state(false);
  let ymPinsOpen = $state(false);
  let scPinsOpen = $state(false);
  const showSpPins = $derived(player.spPinnedArtists.length > 0 || !!player.spAccount);
  const ymPinnedArtists = $derived(
    player.pinnedArtists.filter((a) => !a.source || a.source === 'yandex')
  );
  const showYmPins = $derived(ymPinnedArtists.length > 0 || !!player.settings?.yandex_token);
  const showScPins = $derived(player.scPinnedArtists.length > 0 || !!player.scAccount);
</script>

<aside class="sidebar NavbarDesktop_root">
  <div class="brand" data-tauri-drag-region role="presentation">
    <div class="logo-box NavbarDesktop_logo__" class:tinted={dw.enabled && dw.logoAccent}>
      <svg class="logo" viewBox="0 0 40 40" aria-label="Volna">
        <defs>
          <linearGradient id="volnaLg" x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" style="stop-color: rgb(var(--dw-b))" />
            <stop offset="1" style="stop-color: rgb(var(--dw-c))" />
          </linearGradient>
          <clipPath id="volnaClip"><rect x="2" y="2" width="36" height="36" rx="11" /></clipPath>
        </defs>
        <rect x="2" y="2" width="36" height="36" rx="11" fill="url(#volnaLg)" />
        <g clip-path="url(#volnaClip)">
          <path class="lw lw1" d="M-12 24 C-6 12 0 12 6 24 S18 36 24 24 S36 12 42 24 S54 36 60 24" />
          <path class="lw lw2" d="M-12 19 C-6 8 0 8 6 19 S18 30 24 19 S36 8 42 19 S54 30 60 19" />
          <path class="lw lw3" d="M-12 29 C-6 18 0 18 6 29 S18 40 24 29 S36 18 42 29 S54 40 60 29" />
        </g>
        <rect x="2" y="2" width="36" height="36" rx="11" fill="none" stroke="rgba(255,255,255,.45)" stroke-width="1" />
      </svg>
    </div>
    <div class="brand-copy">
      <span class="brand-name" class:tinted={dw.enabled && dw.logoAccent}>Volna</span>
    </div>
  </div>

  <nav class="nav-list">
    <button
      class="nav-item"
      class:active={player.activeTab === 'search'}
      aria-current={player.activeTab === 'search' ? 'page' : undefined}
      onclick={() => player.navigate('search')}
    >
      <Search size={18} />
      <span>Поиск</span>
    </button>
    <button
      class="nav-item"
      class:active={player.activeTab === 'wave'}
      aria-current={player.activeTab === 'wave' ? 'page' : undefined}
      onclick={() => player.navigate('wave')}
    >
      <Home size={18} />
      <span>Главная</span>
    </button>
    <button
      class="nav-item"
      class:active={player.activeTab === 'collection' && player.collectionSubTab === 'overview' && !player.selectedPlaylist}
      aria-current={player.activeTab === 'collection' && player.collectionSubTab === 'overview' && !player.selectedPlaylist ? 'page' : undefined}
      onclick={() => player.openCollection('overview')}
    >
      <Library size={18} />
      <span>Коллекция</span>
    </button>
    <button
      class="nav-item"
      class:active={player.activeTab === 'community'}
      aria-current={player.activeTab === 'community' ? 'page' : undefined}
      onclick={() => player.navigate('community')}
    >
      <Users size={18} />
      <span>Сообщество</span>
      {#if cloud.jamConnected && cloud.jamCode}
        <span
          role="button"
          tabindex="0"
          style="margin-left:auto;display:inline-flex;align-items:center;gap:4px;font-size:10.5px;color:#86efac;font-weight:700"
          onclick={(e) => { e.stopPropagation(); cloud.jamDrawerOpen = !cloud.jamDrawerOpen; }}
          onkeydown={(e) => { if (e.key === 'Enter') { e.stopPropagation(); cloud.jamDrawerOpen = !cloud.jamDrawerOpen; } }}
        >
          <Radio size={11} /> {cloud.jamCode}
        </span>
      {/if}
    </button>
    <button
      class="nav-item"
      class:active={player.activeTab === 'achievements'}
      aria-current={player.activeTab === 'achievements' ? 'page' : undefined}
      onclick={() => player.navigate('achievements')}
    >
      <Trophy size={18} />
      <span>Достижения</span>
      {#if achievements.unlockedCount > 0}
        <span style="margin-left:auto;font-size:11px;opacity:.6">{achievements.unlockedCount}</span>
      {/if}
    </button>
  </nav>

  <div class="divider"></div>

  <div class="sidebar-scroll">
    <button
      class="pl-row"
      class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_ym' && !player.selectedPlaylist}
      onclick={() => player.openCollection('liked_ym')}
    >
      <span class="pl-mini heart"><Heart size={13} fill="currentColor" /></span>
      <span class="pl-name">Мне нравится</span>
    </button>

    {#if player.scAccount}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_sc' && !player.selectedPlaylist}
        onclick={() => player.openCollection('liked_sc')}
      >
        <span class="pl-mini sc"><Flame size={13} fill="currentColor" /></span>
        <span class="pl-name">SoundCloud Лайки</span>
      </button>
    {/if}

    <button
      class="pl-row"
      class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_sp' && !player.selectedPlaylist}
      onclick={() => player.openCollection('liked_sp')}
    >
      <span class="pl-mini sp"><Disc size={13} /></span>
      <span class="pl-name">Spotify Лайки</span>
    </button>

    <div class="sec-label" style="margin-top:8px">Закреплённые артисты</div>
    {#if showSpPins || showYmPins || showScPins}
      {#if showSpPins}
        <button
          class="pin-group"
          class:open={spPinsOpen}
          onclick={() => (spPinsOpen = !spPinsOpen)}
          aria-expanded={spPinsOpen}
        >
          <span class="pg-dot sp"></span>
          <span class="pg-name">Spotify</span>
          <span class="pg-count">{player.spPinnedArtists.length}</span>
          <span class="pg-chev"><ChevronDown size={13} /></span>
        </button>
        <div class="pin-slide" class:open={spPinsOpen}>
          <div class="pin-slide-inner">
            {#if player.spPinnedArtists.length > 0}
              {#each player.spPinnedArtists as artist (artist.id)}
                <button
                  class="pl-row"
                  class:active={player.activeTab === 'artist' && player.selectedArtist?.source === 'spotify' && player.selectedArtist?.id === artist.id}
                  onclick={() => player.openArtist('spotify', artist.id)}
                >
                  <span class="art-mini">
                    {#if artist.cover_url}
                      <img src={thumbCover(artist.cover_url, 100)} alt={artist.name} loading="lazy" decoding="async" />
                    {:else}
                      <User size={14} />
                    {/if}
                  </span>
                  <span class="pl-name">{artist.name}</span>
                </button>
              {/each}
            {:else}
              <div class="empty-artists">В библиотеке Spotify пока нет артистов</div>
            {/if}
          </div>
        </div>
      {/if}

      {#if showYmPins}
        <button
          class="pin-group"
          class:open={ymPinsOpen}
          onclick={() => (ymPinsOpen = !ymPinsOpen)}
          aria-expanded={ymPinsOpen}
        >
          <span class="pg-dot ym"></span>
          <span class="pg-name">Яндекс Музыка</span>
          <span class="pg-count">{ymPinnedArtists.length}</span>
          <span class="pg-chev"><ChevronDown size={13} /></span>
        </button>
        <div class="pin-slide" class:open={ymPinsOpen}>
          <div class="pin-slide-inner">
            {#if ymPinnedArtists.length > 0}
              {#each ymPinnedArtists as artist (`${artist.source ?? 'yandex'}:${artist.id}`)}
                <button
                  class="pl-row"
                  class:active={player.activeTab === 'artist' && player.selectedArtist?.source === (artist.source ?? 'yandex') && player.selectedArtist?.id === artist.id}
                  onclick={() => player.openArtist(artist.source ?? 'yandex', artist.id)}
                >
                  <span class="art-mini">
                    {#if artist.cover_url}
                      <img src={thumbCover(artist.cover_url, 100)} alt={artist.name} loading="lazy" decoding="async" />
                    {:else}
                      <User size={14} />
                    {/if}
                  </span>
                  <span class="pl-name">{artist.name}</span>
                </button>
              {/each}
            {:else}
              <div class="empty-artists">Лайкни артистов в ЯМ, чтобы они закрепились здесь</div>
            {/if}
          </div>
        </div>
      {/if}

      {#if showScPins}
        <button
          class="pin-group"
          class:open={scPinsOpen}
          onclick={() => (scPinsOpen = !scPinsOpen)}
          aria-expanded={scPinsOpen}
        >
          <span class="pg-dot sc"></span>
          <span class="pg-name">SoundCloud</span>
          <span class="pg-count">{player.scPinnedArtists.length}</span>
          <span class="pg-chev"><ChevronDown size={13} /></span>
        </button>
        <div class="pin-slide" class:open={scPinsOpen}>
          <div class="pin-slide-inner">
            {#if player.scPinnedArtists.length > 0}
              {#each player.scPinnedArtists as artist (artist.id)}
                <button
                  class="pl-row"
                  class:active={player.activeTab === 'artist' && player.selectedArtist?.source === 'soundcloud' && player.selectedArtist?.id === artist.id}
                  onclick={() => player.openArtist('soundcloud', artist.id)}
                >
                  <span class="art-mini">
                    {#if artist.cover_url}
                      <img src={thumbCover(artist.cover_url, 100)} alt={artist.name} loading="lazy" decoding="async" />
                    {:else}
                      <User size={14} />
                    {/if}
                  </span>
                  <span class="pl-name">{artist.name}</span>
                </button>
              {/each}
            {:else}
              <div class="empty-artists">Подпишись на артистов в SoundCloud</div>
            {/if}
          </div>
        </div>
      {/if}
    {:else}
      <div class="empty-artists">Войди в ЯМ, Spotify или SC для отображения подписок</div>
    {/if}
  </div>

  <div class="sidebar-footer">
    {#if player.addons.ym_time.enabled}
      <div class="time-card" title="YandexMusicTime — время прослушивания">
        <div class="time-row">
          <Clock size={14} />
          <span>Сегодня: <b>{formatDurationReadable(player.stats.today_seconds)}</b></span>
        </div>
        <div class="time-sub">Всего: {formatDurationReadable(player.stats.total_seconds)}</div>
      </div>
    {/if}

    <button
      class="dpi-pill"
      class:on={player.settings?.dpi_bypass_enabled ?? true}
      disabled={player.dpiBusy}
      onclick={() => player.toggleDpiBypass()}
      title="Включить или выключить встроенный обход DPI для SoundCloud и Spotify"
    >
      <ShieldCheck size={14} />
      <span class="dpi-pill-label">
        {player.dpiBusy ? 'Подбор DPI...' : 'Обход DPI'}
      </span>
      <span class="dpi-switch" class:on={player.settings?.dpi_bypass_enabled ?? true}>
        <i></i>
      </span>
    </button>

    {#if cloud.user}
      <button class="cloud-mini-card" onclick={() => { cloud.openUserProfile(cloud.user!.id); player.navigate('community'); }} title="Открыть мой профиль Volna ID">
        <span class="cmc-name">{cloud.user.username}</span>
        <span class="cmc-sub">Профиль Volna ID</span>
      </button>
    {/if}

    <button class="account-pill" onclick={() => player.openSettings('accounts')}>
      {#if player.account}
        <span class="acc-name">{player.account.display_name}</span>
      {:else}
        <span class="acc-name">Войти на ЯМ , SC или Spotify</span>
      {/if}
      <span class="acc-dots">
        <span
          class="adot sp"
          class:on={!!player.spAccount}
          title={player.spAccount ? `Spotify: ${player.spAccount.display_name}` : 'Spotify: не подключён'}
        ></span>
        <span
          class="adot ym"
          class:on={!!player.account}
          title={player.account ? `Яндекс Музыка: ${player.account.display_name}` : 'Яндекс Музыка: не подключена'}
        ></span>
        <span
          class="adot sc"
          class:on={!!player.scAccount}
          title={player.scAccount ? `SoundCloud: ${player.scAccount.username}` : 'SoundCloud: не подключён'}
        ></span>
      </span>
    </button>

    <button class="nav-item settings-btn" onclick={() => (cloud.bugReportOpen = true)}>
      <Bug size={17} />
      <span>Сообщить о проблеме</span>
      {#if cloud.ticketUnread > 0}
        <span class="sb-unread">{cloud.ticketUnread}</span>
      {/if}
    </button>

    <button class="nav-item settings-btn" onclick={() => player.openSettings('addons')}>
      <Settings size={18} />
      <span>Настройки и аддоны</span>
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: 238px;
    flex-shrink: 0;
    border-radius: 0;
    border-right: 1px solid rgba(255, 255, 255, 0.07);
    background: rgba(14, 14, 20, 0.54);
    backdrop-filter: blur(36px) saturate(1.9);
    padding: 36px 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    z-index: 10;
    min-height: 0;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 2px 6px 4px;
    flex-shrink: 0;
  }

  .logo-box {
    position: relative;
    width: 42px;
    height: 42px;
    flex-shrink: 0;
    filter: drop-shadow(0 6px 14px rgba(var(--dw-a), 0.55));
    transition: transform 0.35s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .logo-box:hover {
    transform: rotate(-8deg) scale(1.08);
  }

  .logo {
    width: 100%;
    height: 100%;
    display: block;
  }

  .lw {
    fill: none;
    stroke: #fff;
    stroke-width: 2.2;
    stroke-linecap: round;
    opacity: 0.95;
    animation: lwDrift 3.4s linear infinite;
  }
  .lw2 { opacity: 0.55; animation-duration: 4.6s; animation-direction: reverse; }
  .lw3 { opacity: 0.35; animation-duration: 5.8s; }
  @keyframes lwDrift { to { transform: translateX(-24px); } }

  .brand-copy {
    display: flex;
    flex-direction: column;
  }

  .brand-name {
    font-size: 21px;
    font-weight: 900;
    letter-spacing: -0.03em;
    line-height: 1;
    color: #fff;
  }

  .brand-name.tinted {
    background: linear-gradient(95deg, #fff 20%, rgb(var(--dw-b)) 70%, rgb(var(--dw-c)) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex-shrink: 0;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    padding: 9px 12px;
    border: none;
    border-radius: 12px;
    background: transparent;
    color: rgba(255, 255, 255, 0.72);
    font-size: 14px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.16s ease, color 0.16s ease;
  }

  .nav-item:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
  }

  .nav-item.active {
    background: rgba(var(--dw-b), 0.2);
    color: #fff;
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.18), 0 0 18px -6px rgba(var(--dw-b), 0.55);
  }

  .divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.08);
    margin: 2px 6px;
    flex-shrink: 0;
  }

  .sidebar-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-right: 2px;
  }

  .sec-label {
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: rgba(255, 255, 255, 0.38);
    padding: 4px 10px;
  }

  .pin-group {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 7px 9px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.07);
    background: rgba(255, 255, 255, 0.03);
    color: rgba(255, 255, 255, 0.82);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }
  .pin-group:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .pg-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex: none;
  }
  .pg-dot.sp {
    background: #1ed760;
    box-shadow: 0 0 6px #1ed760;
  }
  .pg-dot.ym {
    background: #ffcc00;
    box-shadow: 0 0 6px #ffcc00;
  }
  .pg-dot.sc {
    background: #fb923c;
    box-shadow: 0 0 6px #fb923c;
  }
  .pg-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pg-count {
    font-size: 10.5px;
    font-weight: 700;
    opacity: 0.5;
  }
  .pg-chev {
    display: inline-flex;
    opacity: 0.6;
    transition: transform 0.2s ease;
  }
  .pin-group.open .pg-chev {
    transform: rotate(180deg);
  }
  .pin-slide {
    display: grid;
    grid-template-rows: 0fr;
    opacity: 0;
    transition:
      grid-template-rows 0.24s ease,
      opacity 0.2s ease;
  }
  .pin-slide.open {
    grid-template-rows: 1fr;
    opacity: 1;
  }
  .pin-slide-inner {
    overflow: hidden;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .pl-row {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: rgba(255, 255, 255, 0.76);
    font-size: 13px;
    font-weight: 500;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.14s ease, color 0.14s ease;
  }

  .pl-row:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
  }

  .pl-row.active {
    background: rgba(255, 255, 255, 0.13);
    color: #fff;
  }

  .pl-mini {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    overflow: hidden;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #fff;
    background: rgba(255, 255, 255, 0.08);
  }

  .pl-mini.heart {
    background: linear-gradient(135deg, #ec4899, #8b5cf6);
  }

  .pl-mini.sc {
    background: linear-gradient(135deg, #ff5500, #f59e0b);
  }

  .pl-mini.sp {
    background: linear-gradient(135deg, #1db954, #10b981);
  }

  .art-mini {
    width: 30px;
    height: 30px;
    border-radius: 50%;
    overflow: hidden;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: rgba(255, 255, 255, 0.65);
    background: rgba(255, 255, 255, 0.09);
    border: 1px solid rgba(255, 255, 255, 0.14);
  }

  .art-mini img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .pl-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .empty-artists {
    padding: 6px 10px;
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.42);
    line-height: 1.4;
  }

  .sidebar-footer {
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex-shrink: 0;
    padding-top: 4px;
  }

  .time-card {
    padding: 9px 11px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.08);
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.8);
  }

  .time-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time-sub {
    margin-top: 2px;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.48);
  }

  .account-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    border: none;
    padding: 8px 9px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.24);
    border: 1px solid rgba(255, 255, 255, 0.08);
    font-size: 12px;
    font-family: inherit;
    color: rgba(255, 255, 255, 0.78);
    cursor: pointer;
    text-align: left;
  }

  .account-pill:hover {
    background: rgba(255, 255, 255, 0.09);
  }

  .acc-dots {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .adot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.16);
    transition: background 0.2s ease, box-shadow 0.2s ease;
  }

  .adot.sp.on {
    background: #1ed760;
    box-shadow: 0 0 7px #1ed760;
  }

  .adot.ym.on {
    background: #ffcc00;
    box-shadow: 0 0 7px #ffcc00;
  }

  .adot.sc.on {
    background: #ff5500;
    box-shadow: 0 0 7px #ff5500;
  }

  .acc-name {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dpi-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 7px 11px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
    font-size: 12px;
    font-family: inherit;
    color: rgba(255, 255, 255, 0.72);
    cursor: pointer;
    text-align: left;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .dpi-pill:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.09);
    color: #fff;
  }

  .dpi-pill.on {
    border-color: rgba(48, 209, 88, 0.35);
    color: #fff;
  }

  .dpi-pill:disabled {
    opacity: 0.7;
    cursor: wait;
  }

  .dpi-pill-label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dpi-switch {
    position: relative;
    width: 28px;
    height: 16px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    flex-shrink: 0;
    transition: background-color 0.18s ease;
  }

  .dpi-switch i {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.18s ease;
  }

  .dpi-switch.on {
    background: #30d158;
  }

  .dpi-switch.on i {
    transform: translateX(12px);
  }

  .cloud-mini-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.05);
    color: #fff;
    text-align: left;
    cursor: pointer;
    margin-bottom: 6px;
  }
  .cloud-mini-card:hover {
    background: rgba(255, 255, 255, 0.09);
  }
  .cmc-name {
    font-size: 12px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cmc-sub {
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.55);
  }
  .sb-unread {
    margin-left: auto;
    min-width: 17px;
    height: 17px;
    padding: 0 5px;
    border-radius: 999px;
    background: #ef4444;
    color: #fff;
    font-size: 10px;
    font-weight: 800;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
</style>
