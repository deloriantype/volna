<script lang="ts">
  import { Search, Home, Library, Heart, Flame, Disc, Settings, User, ShieldCheck, Users, Radio, Bug, MessageCircle } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { thumbCover } from '../utils/covers';

  const hasYm = $derived(!!(player.account || player.settings?.yandex_token?.trim()));
  const hasSp = $derived(
    !!(
      player.spAccount ||
      player.settings?.spotify_access_token?.trim() ||
      player.settings?.spotify_sp_dc?.trim() ||
      player.settings?.spotify_refresh_token?.trim()
    )
  );
  const hasSc = $derived(!!(player.scAccount || player.settings?.soundcloud_oauth_token?.trim()));
  const hasVk = $derived(!!player.settings?.vk_token?.trim());
  const totalDmUnread = $derived(
    Object.values(cloud.dmUnreadByUser ?? {}).reduce((sum, n) => sum + (Number(n) || 0), 0)
  );

  let artistPlatFilter = $state<'all' | 'yandex' | 'spotify' | 'soundcloud'>('all');
  const ymPinnedArtists = $derived(
    player.pinnedArtists.filter((a) => !a.source || a.source === 'yandex')
  );
  const showSpPins = $derived(hasSp && player.spPinnedArtists.length > 0);
  const showYmPins = $derived(hasYm && ymPinnedArtists.length > 0);
  const showScPins = $derived(hasSc && player.scPinnedArtists.length > 0);

  const quickArtists = $derived.by(() => {
    const out: { id: string; name: string; cover_url?: string; source: 'yandex' | 'spotify' | 'soundcloud' }[] = [];
    const seen = new Set<string>();
    if (artistPlatFilter === 'all' || artistPlatFilter === 'yandex') {
      for (const a of ymPinnedArtists) {
        const k = `yandex:${a.id}`;
        if (!seen.has(k)) { seen.add(k); out.push({ ...a, source: 'yandex' }); }
      }
    }
    if (artistPlatFilter === 'all' || artistPlatFilter === 'spotify') {
      for (const a of player.spPinnedArtists) {
        const k = `spotify:${a.id}`;
        if (!seen.has(k)) { seen.add(k); out.push({ ...a, source: 'spotify' }); }
      }
    }
    if (artistPlatFilter === 'all' || artistPlatFilter === 'soundcloud') {
      for (const a of player.scPinnedArtists) {
        const k = `soundcloud:${a.id}`;
        if (!seen.has(k)) { seen.add(k); out.push({ ...a, source: 'soundcloud' }); }
      }
    }
    return out.slice(0, 15);
  });
</script>

<aside class="sidebar NavbarDesktop_root" class:collapsed={cloud.chatsOpen}>
  <div class="brand-wrap" data-tauri-drag-region role="presentation">
    {#if player.airTheme === 'classic'}
      <button
        type="button"
        class="brand-btn classic-brand"
        class:playing={player.isPlaying}
        onclick={() => player.navigate('wave')}
        title="На главную"
      >
        <div class="classic-logo-box">
          <svg class="classic-logo" viewBox="0 0 40 40" aria-label="Volna">
            <defs>
              <linearGradient id="volnaClassicLg" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" style="stop-color: rgb(var(--dw-b))" />
                <stop offset="1" style="stop-color: rgb(var(--dw-c))" />
              </linearGradient>
              <clipPath id="volnaClassicClip"><rect x="2" y="2" width="36" height="36" rx="11" /></clipPath>
            </defs>
            <rect x="2" y="2" width="36" height="36" rx="11" fill="url(#volnaClassicLg)" />
            <g clip-path="url(#volnaClassicClip)">
              <path class="lw lw1" d="M-12 24 C-6 12 0 12 6 24 S18 36 24 24 S36 12 42 24 S54 36 60 24" />
              <path class="lw lw2" d="M-12 19 C-6 8 0 8 6 19 S18 30 24 19 S36 8 42 19 S54 30 60 19" />
              <path class="lw lw3" d="M-12 29 C-6 18 0 18 6 29 S18 40 24 29 S36 18 42 29 S54 40 60 29" />
            </g>
            <rect x="2" y="2" width="36" height="36" rx="11" fill="none" stroke="rgba(255,255,255,.45)" stroke-width="1" />
          </svg>
        </div>
        <span class="classic-brand-name">Volna</span>
      </button>
    {:else}
      <button
        type="button"
        class="brand-btn"
        class:playing={player.isPlaying}
        onclick={() => player.navigate('wave')}
        title="На главную"
      >
        <img
          class="air-wordmark"
          src="/brand/wordmark-transparent.png"
          alt="Volna"
          draggable="false"
        />
      </button>
    {/if}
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
      class="nav-item chats-nav-btn"
      class:active={cloud.chatsOpen}
      aria-pressed={cloud.chatsOpen}
      title="Чаты"
      onclick={() => cloud.toggleChats()}
    >
      <MessageCircle size={18} />
      <span>Чаты</span>
      {#if totalDmUnread > 0}
        <span class="sb-unread">{totalDmUnread > 99 ? '99+' : totalDmUnread}</span>
      {/if}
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
  </nav>

  <div class="divider"></div>

  <div class="sidebar-scroll">
    <div class="sec-label">Моя полка</div>
    {#if hasYm || (!hasSp && !hasSc && !hasVk)}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_ym' && !player.selectedPlaylist}
        onclick={() => player.openCollection('liked_ym')}
      >
        <span class="pl-mini heart"><Heart size={13} fill="currentColor" /></span>
        <span class="pl-name">{hasYm ? 'Мне нравится' : 'Любимые треки'}</span>
      </button>
    {/if}

    {#if hasSc}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_sc' && !player.selectedPlaylist}
        onclick={() => player.openCollection('liked_sc')}
      >
        <span class="pl-mini sc"><Flame size={13} fill="currentColor" /></span>
        <span class="pl-name">SoundCloud Лайки</span>
      </button>
    {/if}

    {#if hasSp}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_sp' && !player.selectedPlaylist}
        onclick={() => player.openCollection('liked_sp')}
      >
        <span class="pl-mini sp"><Disc size={13} /></span>
        <span class="pl-name">Spotify Лайки</span>
      </button>
    {/if}

    {#if hasVk}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'liked_vk' && !player.selectedPlaylist}
        onclick={() => player.openCollection('liked_vk')}
      >
        <span class="pl-mini vk"><Disc size={13} /></span>
        <span class="pl-name">VK Музыка</span>
      </button>
    {/if}

    {#each player.customPlaylists.slice(0, 6) as pl (pl.id)}
      <button
        class="pl-row"
        class:active={player.activeTab === 'collection' && player.collectionSubTab === 'playlists'}
        onclick={() => player.openCollection('playlists')}
      >
        {#if pl.cover_url || pl.tracks[0]?.cover_url}
          <img class="pl-mini-img" src={thumbCover(pl.cover_url || pl.tracks[0]?.cover_url || '', 100)} alt="" />
        {:else}
          <span class="pl-mini"><Disc size={13} /></span>
        {/if}
        <span class="pl-name">{pl.title}</span>
      </button>
    {/each}

    {#if showYmPins || showSpPins || showScPins}
      <div class="air-art-head">
        <div class="sec-label" style="padding:0">Артисты</div>
        <div class="air-art-plats">
          <button type="button" class:active={artistPlatFilter === 'all'} onclick={() => (artistPlatFilter = 'all')}>Все</button>
          {#if showYmPins}
            <button type="button" class:active={artistPlatFilter === 'yandex'} onclick={() => (artistPlatFilter = 'yandex')}>ЯМ</button>
          {/if}
          {#if showSpPins}
            <button type="button" class:active={artistPlatFilter === 'spotify'} onclick={() => (artistPlatFilter = 'spotify')}>SP</button>
          {/if}
          {#if showScPins}
            <button type="button" class:active={artistPlatFilter === 'soundcloud'} onclick={() => (artistPlatFilter = 'soundcloud')}>SC</button>
          {/if}
        </div>
      </div>

      {#if quickArtists.length > 0}
        <div class="air-artist-faces">
          {#each quickArtists as artist (`${artist.source}:${artist.id}`)}
            <button
              type="button"
              class="air-face-btn"
              class:active={player.activeTab === 'artist' && player.selectedArtist?.source === artist.source && player.selectedArtist?.id === artist.id}
              title={artist.name}
              onclick={() => player.openArtist(artist.source, artist.id)}
            >
              {#if artist.cover_url}
                <img src={thumbCover(artist.cover_url, 100)} alt={artist.name} loading="lazy" />
              {:else}
                <span>{artist.name.slice(0, 1).toUpperCase()}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  <div class="sidebar-footer">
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

    <button class="nav-item settings-btn" onclick={() => (cloud.bugReportOpen = true)}>
      <Bug size={17} />
      <span>Сообщить о проблеме</span>
      {#if cloud.ticketUnread > 0}
        <span class="sb-unread">{cloud.ticketUnread}</span>
      {/if}
    </button>

    <button class="nav-item settings-btn" onclick={() => player.openSettings('addons')}>
      <Settings size={18} />
      <span>Настройки</span>
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: 236px;
    min-width: 236px;
    flex-shrink: 0;
    border-radius: 0;
    border-right: 1px solid var(--line);
    background: var(--bg);
    padding: 36px 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    z-index: 10;
    min-height: 0;
    overflow: hidden;
    transition:
      width 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      min-width 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      padding 0.28s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .brand-wrap {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    padding: 2px 6px 8px;
    flex-shrink: 0;
  }

  .brand-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px 6px;
    border: none;
    border-radius: 14px;
    background: transparent;
    cursor: pointer;
    transition: transform 0.32s cubic-bezier(0.22, 1, 0.36, 1), filter 0.32s ease;
  }

  .brand-btn:hover {
    transform: translateY(-2px) scale(1.05) rotate(-2deg);
  }

  .brand-btn:active {
    transform: scale(0.96);
  }

  .air-wordmark {
    height: 44px;
    width: auto;
    max-width: 186px;
    object-fit: contain;
    display: block;
    filter: drop-shadow(0 6px 18px rgba(108, 134, 255, 0.42));
    animation: airLogoFloat 4.6s ease-in-out infinite;
    transition:
      width 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      height 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      max-width 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      filter 0.3s ease;
  }

  .brand-btn.playing .air-wordmark {
    animation: airLogoFloat 3.2s ease-in-out infinite, airLogoGlow 2.8s ease-in-out infinite;
  }

  .brand-btn:hover .air-wordmark {
    filter: drop-shadow(0 8px 22px rgba(130, 154, 255, 0.65));
  }

  @keyframes airLogoFloat {
    0%, 100% { transform: translateY(0px); }
    50% { transform: translateY(-2.5px); }
  }

  @keyframes airLogoGlow {
    0%, 100% { filter: drop-shadow(0 5px 14px rgba(108, 134, 255, 0.36)); }
    50% { filter: drop-shadow(0 8px 24px rgba(168, 125, 255, 0.64)); }
  }

  .classic-brand {
    gap: 11px;
    padding: 4px 8px;
  }
  .classic-logo-box {
    width: 38px;
    height: 38px;
    flex-shrink: 0;
    filter: drop-shadow(0 6px 14px rgba(var(--dw-a), 0.55));
  }
  .classic-logo {
    width: 100%;
    height: 100%;
    display: block;
  }
  .lw {
    fill: none;
    stroke: #fff;
    stroke-width: 2.2;
    stroke-linecap: round;
    animation: lwDrift 3.4s linear infinite;
  }
  .lw2 { opacity: 0.55; animation-duration: 4.6s; animation-direction: reverse; }
  .lw3 { opacity: 0.35; animation-duration: 5.8s; }
  @keyframes lwDrift {
    to { transform: translateX(-24px); }
  }
  .classic-brand-name {
    font-size: 21px;
    font-weight: 900;
    letter-spacing: -0.03em;
    line-height: 1;
    max-width: 120px;
    overflow: hidden;
    white-space: nowrap;
    opacity: 1;
    transition: opacity 0.2s ease, max-width 0.28s cubic-bezier(0.22, 1, 0.36, 1);
    background: linear-gradient(95deg, #fff 20%, rgb(var(--dw-b)) 70%, rgb(var(--dw-c)) 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
  }

  .air-wordmark:hover {
    transform: scale(1.03);
  }

  .nav-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
    flex-shrink: 0;
  }

  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    padding: 9px 12px;
    border: none;
    border-radius: 12px;
    background: transparent;
    color: var(--muted);
    font-size: 13.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition:
      background-color 0.18s ease,
      color 0.18s ease,
      width 0.24s cubic-bezier(0.22, 1, 0.36, 1),
      padding 0.24s cubic-bezier(0.22, 1, 0.36, 1),
      transform 0.16s ease,
      box-shadow 0.2s ease;
  }

  .nav-item > span:not(.sb-unread) {
    max-width: 150px;
    overflow: hidden;
    white-space: nowrap;
    opacity: 1;
    transform: translateX(0);
    transition:
      opacity 0.18s ease,
      max-width 0.28s cubic-bezier(0.22, 1, 0.36, 1),
      transform 0.22s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .nav-item :global(svg) {
    flex-shrink: 0;
  }

  .nav-item:hover {
    background: var(--glass);
    color: var(--ink);
  }

  .nav-item.active {
    background: color-mix(in srgb, var(--accent) 28%, rgba(255, 255, 255, 0.14));
    color: #ffffff;
    font-weight: 700;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 45%, rgba(255, 255, 255, 0.18));
  }

  :global(html[data-air-mode="light"]) .nav-item.active {
    background: color-mix(in srgb, var(--accent) 16%, rgba(15, 23, 42, 0.08));
    color: var(--accent-deep);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 28%, transparent);
  }

  .nav-item.active::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 22%;
    bottom: 22%;
    width: 3px;
    border-radius: 99px;
    background: var(--accent-bright);
    box-shadow: 0 0 10px var(--accent-bright);
  }

  .divider {
    height: 1px;
    background: var(--line);
    margin: 2px 6px;
    flex-shrink: 0;
    opacity: 1;
    transition: opacity 0.2s ease, margin 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .sidebar-scroll {
    flex: 1 1 0%;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-right: 2px;
    opacity: 1;
    transition: flex 0.28s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.18s ease;
  }

  .sec-label {
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: var(--muted);
    padding: 4px 10px;
  }

  .pl-mini-img {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    object-fit: cover;
    flex-shrink: 0;
  }

  .air-art-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 10px 10px 4px;
  }
  .air-art-plats {
    display: flex;
    align-items: center;
    gap: 3px;
  }
  .air-art-plats button {
    padding: 2px 6px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: transparent;
    color: var(--muted);
    font-size: 9.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .air-art-plats button.active {
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    border-color: var(--accent-bright);
    color: var(--accent-bright);
  }
  .pl-mini.vk {
    background: linear-gradient(135deg, #0077ff, #3b82f6);
  }
  .air-artist-faces {
    display: flex;
    flex-wrap: wrap;
    gap: 7px;
    padding: 4px 10px 8px;
  }

  .air-face-btn {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--ink);
    padding: 0;
    overflow: hidden;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 700;
    transition: transform 0.16s ease, border-color 0.16s ease;
  }

  .air-face-btn:hover,
  .air-face-btn.active {
    transform: translateY(-2px) scale(1.06);
    border-color: var(--accent-bright);
  }

  .air-face-btn img {
    width: 100%;
    height: 100%;
    object-fit: cover;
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
    color: var(--muted);
    font-size: 13px;
    font-weight: 500;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.14s ease, color 0.14s ease;
  }

  .pl-row:hover {
    background: var(--glass);
    color: var(--ink);
  }

  .pl-row.active {
    background: rgba(130, 154, 255, 0.13);
    color: var(--accent-bright);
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
    margin-top: auto;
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
    background: var(--glass);
    border: 1px solid var(--line);
    font-size: 12px;
    font-family: inherit;
    color: var(--ink);
    cursor: pointer;
    text-align: left;
  }

  .account-pill:hover {
    background: var(--surface-hover);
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
    background: var(--glass);
    border: 1px solid var(--line);
    font-size: 12px;
    font-family: inherit;
    color: var(--muted);
    cursor: pointer;
    text-align: left;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .dpi-pill:hover:not(:disabled) {
    background: var(--surface-hover);
    color: var(--ink);
  }

  .dpi-pill.on {
    border-color: rgba(48, 209, 88, 0.35);
    color: var(--ink);
  }

  .dpi-pill:disabled {
    opacity: 0.7;
    cursor: wait;
  }

  .dpi-pill-label {
    flex: 1;
    max-width: 140px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    opacity: 1;
    transition: opacity 0.18s ease, max-width 0.28s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .dpi-switch {
    position: relative;
    width: 28px;
    height: 16px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.16);
    flex-shrink: 0;
    opacity: 1;
    overflow: hidden;
    transition: background-color 0.18s ease, opacity 0.18s ease, width 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .dpi-switch i {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.28);
    transition: transform 0.18s ease;
  }

  :global(html[data-air-mode="light"]) .dpi-switch:not(.on) {
    background: rgba(19, 19, 22, 0.24);
  }
  :global(html[data-air-mode="light"]) .pl-row {
    color: rgba(19, 19, 22, 0.78);
  }
  :global(html[data-air-mode="light"]) .pl-row:hover,
  :global(html[data-air-mode="light"]) .pl-row.active {
    color: #131316;
    background: rgba(19, 19, 22, 0.07);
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
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    margin-bottom: 6px;
  }
  .cloud-mini-card:hover {
    background: var(--surface-hover);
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
    color: var(--muted);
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

  .chats-nav-btn.active {
    background: linear-gradient(135deg, rgba(124, 108, 255, 0.92), rgba(108, 92, 231, 0.85)) !important;
    color: #fff !important;
    box-shadow: 0 8px 22px rgba(124, 108, 255, 0.36);
  }

  .sidebar.collapsed {
    width: 68px;
    min-width: 68px;
    padding-left: 10px;
    padding-right: 10px;
    align-items: center;
  }
  .sidebar.collapsed .brand-wrap {
    width: 100%;
    justify-content: center;
    padding: 0 0 6px;
  }
  .sidebar.collapsed .brand-btn {
    padding: 4px 0;
  }
  .sidebar.collapsed .air-wordmark {
    width: 52px;
    height: auto;
    max-width: 52px;
    object-fit: contain;
  }
  .sidebar.collapsed .classic-brand {
    padding: 4px 0;
    gap: 0;
  }
  .sidebar.collapsed .classic-brand-name {
    opacity: 0;
    max-width: 0;
    pointer-events: none;
  }
  .sidebar.collapsed .divider {
    opacity: 0;
    margin: 0;
  }
  .sidebar.collapsed .sidebar-scroll {
    flex: 0 0 0px;
    opacity: 0;
    overflow: hidden;
    pointer-events: none;
    padding: 0;
  }
  .sidebar.collapsed .nav-item > span:not(.sb-unread) {
    opacity: 0;
    max-width: 0;
    transform: translateX(-6px);
    pointer-events: none;
  }
  .sidebar.collapsed .dpi-pill-label {
    flex: 0 0 0px;
    max-width: 0;
    opacity: 0;
    pointer-events: none;
  }
  .sidebar.collapsed .dpi-switch {
    width: 0;
    opacity: 0;
    pointer-events: none;
  }
  .sidebar.collapsed .nav-list {
    width: 100%;
    align-items: center;
  }
  .sidebar.collapsed .nav-item {
    width: 44px;
    height: 44px;
    gap: 0;
    padding: 0;
    justify-content: center;
    border-radius: 14px;
    position: relative;
  }
  .sidebar.collapsed .nav-item.active::before {
    display: none;
  }
  .sidebar.collapsed .sidebar-footer {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .sidebar.collapsed .dpi-pill {
    width: 44px;
    height: 44px;
    gap: 0;
    padding: 0;
    justify-content: center;
    border-radius: 14px;
    transition: background-color 0.18s ease, border-color 0.18s ease, color 0.18s ease, box-shadow 0.2s ease, width 0.26s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .sidebar.collapsed .dpi-pill.on {
    color: #4ade80;
    border-color: rgba(48, 209, 88, 0.36);
    background: rgba(48, 209, 88, 0.14);
    box-shadow: 0 0 14px rgba(48, 209, 88, 0.2);
  }
  .sidebar.collapsed .sb-unread {
    position: absolute;
    top: 4px;
    right: 4px;
    margin-left: 0;
    min-width: 15px;
    height: 15px;
    font-size: 9px;
    padding: 0 4px;
  }
</style>
