<script lang="ts">
  import { ArrowLeft, Play, Shuffle, LogIn, Plus, Trash2, Heart, Flame, Disc, Trophy, Link } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    player,
    formatDurationReadable,
    type CustomPlaylist,
    type Playlist,
    type Track,
  } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';
  import AchievementsView from './AchievementsView.svelte';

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
  const hasYt = $derived(!!(player.settings?.ytmusic_account?.trim() || player.settings?.ytmusic_standalone));
  const hasVk = $derived(!!player.settings?.vk_token?.trim());

  let tracks = $state<Track[]>([]);
  let ytTracks = $state<Track[]>([]);
  let ytLoading = $state(false);
  let vkTracks = $state<Track[]>([]);
  let vkLoading = $state(false);
  let vkLoadingMore = $state(false);
  let vkTotal = $state(0);
  let vkNextOffset = $state(0);
  let vkHasMore = $state(false);

  async function loadVkPage(offset: number | null, forceRefresh = false) {
    if (offset !== null && offset > 0) {
      if (vkLoadingMore) return;
      vkLoadingMore = true;
    } else {
      vkLoading = true;
    }
    try {
      const resp = await invoke<{
        tracks: Track[];
        total: number;
        next_offset: number;
        has_more: boolean;
      }>('get_vk_liked_tracks_page', { offset, forceRefresh });
      vkTracks = resp.tracks;
      vkTotal = resp.total;
      vkNextOffset = resp.next_offset;
      vkHasMore = resp.has_more;
    } catch (e) {
      player.showToast(`VK Музыка: ${e}`);
      if (offset === null && vkTracks.length === 0) vkTracks = [];
    } finally {
      vkLoading = false;
      vkLoadingMore = false;
    }
  }
  let playlists = $state<Playlist[]>([]);
  let selectedCustomPl = $state<CustomPlaylist | null>(null);
  let newPlTitle = $state('');
  let importOpen = $state(false);
  let importUrl = $state('');
  let importTitle = $state('');
  let importing = $state(false);
  let filterText = $state('');
  let loading = $state(false);
  const ROW_HEIGHT = 56;
  const OVERSCAN = 12;
  let listEl = $state<HTMLDivElement | undefined>();
  let vStart = $state(0);
  let vEnd = $state(40);

  const subTab = $derived(player.collectionSubTab);
  const selectedPlaylist = $derived(player.selectedPlaylist);
  const bi = $derived(player.addons.betterinfo);

  function loadLiked(src: 'yandex' | 'soundcloud' | 'spotify') {
    player.loadLikedTracks(src, player.likedLoaded[src]);
  }

  async function loadPlaylists() {
    if (!player.settings?.yandex_token) return;
    loading = true;
    try {
      playlists = await invoke<Playlist[]>('get_playlists');
      player.ymPlaylists = playlists;
    } catch (e) {
      player.showToast(`Не удалось загрузить плейлисты: ${e}`);
    } finally {
      loading = false;
    }
  }

  async function loadPlaylistTracks(pl: Playlist) {
    loading = true;
    tracks = [];
    try {
      if (pl.source === 'spotify') {
        tracks = await invoke<Track[]>('get_spotify_playlist_tracks', { playlistId: pl.id });
      } else if (pl.source === 'vk') {
        tracks = await invoke<Track[]>('get_vk_playlist_tracks', { playlistId: pl.id });
      } else {
        tracks = await invoke<Track[]>('get_playlist_tracks', {
          uid: pl.uid ?? 0,
          kind: pl.kind ?? 0,
        });
      }
    } catch (e) {
      player.showToast(`Не удалось загрузить плейлист: ${e}`);
    } finally {
      loading = false;
    }
  }

  let lastLoadKey = '';
  $effect(() => {
    const _sub = player.collectionSubTab;
    const _pl = player.selectedPlaylist;
    const _ym = player.settings?.yandex_token ?? '';
    const _sc = player.settings?.soundcloud_oauth_token ?? '';
    const _sp = !!player.spAccount;
    const _vk = player.settings?.vk_token ?? '';
    const key = `${_sub}|${_pl ? `${_pl.source}:${_pl.id}` : ''}|${_ym ? '1' : '0'}|${_sc ? '1' : '0'}|${_sp ? '1' : '0'}|${_vk ? '1' : '0'}`;
    if (key === lastLoadKey) return;
    lastLoadKey = key;
    vStart = 0;
    vEnd = 40;

    if (_pl) {
      selectedCustomPl = null;
      loadPlaylistTracks(_pl);
    } else if (_sub === 'liked_ym') {
      selectedCustomPl = null;
      loadLiked('yandex');
    } else if (_sub === 'liked_sc') {
      selectedCustomPl = null;
      loadLiked('soundcloud');
    } else if (_sub === 'liked_sp') {
      selectedCustomPl = null;
      loadLiked('spotify');
    } else if (_sub === 'liked_yt') {
      selectedCustomPl = null;
      ytLoading = true;
      invoke<Track[]>('get_liked_tracks')
        .then((list) => (ytTracks = list.filter((t) => t.source === 'youtube')))
        .catch(() => (ytTracks = []))
        .finally(() => (ytLoading = false));
    } else if (_sub === 'liked_vk') {
      selectedCustomPl = null;
      loadVkPage(null, false);
    } else {
      selectedCustomPl = null;
      player.loadCustomPlaylists();
      if (_ym) loadPlaylists();
      if (player.spAccount) player.loadSpPlaylists();
      if (_vk) player.loadVkPlaylists();
    }
  });

  function openCustomPlaylist(cp: CustomPlaylist) {
    selectedCustomPl = cp;
    tracks = cp.tracks;
  }

  async function createCustomPl() {
    if (!newPlTitle.trim()) return;
    await player.createCustomPlaylist(newPlTitle);
    newPlTitle = '';
  }

  async function runImportPlaylist() {
    const u = importUrl.trim();
    if (!u || importing) return;
    importing = true;
    try {
      const cp = await invoke<CustomPlaylist>('import_playlist_from_url', {
        url: u,
        title: importTitle.trim() || null,
      });
      await player.loadCustomPlaylists();
      importUrl = '';
      importTitle = '';
      importOpen = false;
      player.showToast(`Импортировано ${cp.tracks.length} треков в «${cp.title}»`);
      openCustomPlaylist(cp);
    } catch (e) {
      player.showToast(`Ошибка импорта: ${e}`);
    } finally {
      importing = false;
    }
  }

  async function deleteCustomPl(id: string, e: MouseEvent) {
    e.stopPropagation();
    await invoke('delete_custom_playlist', { playlistId: id });
    await player.loadCustomPlaylists();
  }

  function playList(shuffled = false) {
    const list = filteredTracks;
    if (list.length === 0) return;
    player.shuffle = shuffled;
    const startIdx = shuffled ? Math.floor(Math.random() * list.length) : 0;
    player.playTrack(list[startIdx], list, startIdx);
  }

  const activeTracks = $derived.by(() => {
    if (!selectedPlaylist && !selectedCustomPl) {
      if (subTab === 'liked_ym') return player.likedYm;
      if (subTab === 'liked_sc') return player.likedSc;
      if (subTab === 'liked_sp') return player.likedSp;
      if (subTab === 'liked_yt') return ytTracks;
      if (subTab === 'liked_vk') return vkTracks;
    }
    return tracks;
  });

  const isLoading = $derived(
    !selectedPlaylist && !selectedCustomPl
      ? subTab === 'liked_ym'
        ? player.likedLoading.yandex
        : subTab === 'liked_sc'
          ? player.likedLoading.soundcloud
          : subTab === 'liked_sp'
            ? player.likedLoading.spotify
            : subTab === 'liked_yt'
              ? ytLoading
              : subTab === 'liked_vk'
                ? vkLoading
                : loading
      : loading
  );

  const filteredTracks = $derived.by(() => {
    const q = filterText.trim().toLowerCase();
    if (!q) return activeTracks;
    return activeTracks.filter(
      (t) =>
        t.title.toLowerCase().includes(q) ||
        t.artists.some((a) => a.name.toLowerCase().includes(q))
    );
  });

  const totalSec = $derived(
    Math.round(filteredTracks.reduce((acc, t) => acc + (t.duration_ms || 0), 0) / 1000)
  );

  function updateVirtualWindow() {
    const total = filteredTracks.length;
    if (!listEl || total <= 60) {
      vStart = 0;
      vEnd = total;
      return;
    }
    const scroller = listEl.closest('.content-scroll') as HTMLElement | null;
    const rect = listEl.getBoundingClientRect();
    const viewTop = scroller ? scroller.getBoundingClientRect().top : 0;
    const viewH = scroller ? scroller.clientHeight : window.innerHeight;
    const relTop = Math.max(0, viewTop - rect.top);
    const start = Math.max(0, Math.floor(relTop / ROW_HEIGHT) - OVERSCAN);
    const count = Math.ceil(viewH / ROW_HEIGHT) + OVERSCAN * 2;
    vStart = start;
    vEnd = Math.min(total, start + count);
  }

  $effect(() => {
    const _len = filteredTracks.length;
    const _q = filterText;
    updateVirtualWindow();
  });

  $effect(() => {
    const el = listEl;
    if (!el) return;
    const scroller = el.closest('.content-scroll') as HTMLElement | null;
    const target: EventTarget = scroller ?? window;
    let raf = 0;
    const onScroll = () => {
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        updateVirtualWindow();
      });
    };
    updateVirtualWindow();
    target.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', onScroll, { passive: true });
    return () => {
      if (raf) cancelAnimationFrame(raf);
      target.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', onScroll);
    };
  });

  const isDetailView = $derived(
    !!selectedPlaylist || !!selectedCustomPl || subTab === 'liked_ym' || subTab === 'liked_sc' || subTab === 'liked_sp' || subTab === 'liked_yt' || subTab === 'liked_vk'
  );

  const detailTitle = $derived(
    selectedPlaylist
      ? selectedPlaylist.title
      : selectedCustomPl
        ? selectedCustomPl.title
        : subTab === 'liked_sc'
          ? 'Лайки SoundCloud'
          : subTab === 'liked_sp'
            ? 'Лайки Spotify'
            : subTab === 'liked_yt'
              ? 'YouTube Music'
              : subTab === 'liked_vk'
                ? 'VK Музыка'
                : 'Мне нравится'
  );

  const detailCover = $derived(
    selectedPlaylist?.cover_url ?? (selectedCustomPl?.cover_url || selectedCustomPl?.tracks[0]?.cover_url) ?? null
  );

  async function onCustomPlCoverChange(e: Event) {
    if (!selectedCustomPl) return;
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    const plId = selectedCustomPl.id;
    try {
      if (file.type === 'image/gif' || /\.gif$/i.test(file.name)) {
        if (file.size > 650 * 1024) {
          player.showToast('GIF должен быть до 650 КБ');
          return;
        }
        const reader = new FileReader();
        reader.onload = async () => {
          if (typeof reader.result === 'string') {
            await player.setCustomPlaylistCover(plId, reader.result);
            if (selectedCustomPl?.id === plId) {
              selectedCustomPl = { ...selectedCustomPl, cover_url: reader.result };
            }
          }
        };
        reader.readAsDataURL(file);
        return;
      }
      const url = URL.createObjectURL(file);
      const img = new Image();
      img.onload = async () => {
        const size = 320;
        const cv = document.createElement('canvas');
        cv.width = size;
        cv.height = size;
        const ctx = cv.getContext('2d');
        if (ctx) {
          const minSide = Math.min(img.width, img.height);
          const sx = (img.width - minSide) / 2;
          const sy = (img.height - minSide) / 2;
          ctx.drawImage(img, sx, sy, minSide, minSide, 0, 0, size, size);
          let dataUrl = cv.toDataURL('image/webp', 0.84);
          if (!dataUrl.startsWith('data:image/webp') || dataUrl.length > 130_000) {
            dataUrl = cv.toDataURL('image/jpeg', 0.8);
          }
          await player.setCustomPlaylistCover(plId, dataUrl);
          if (selectedCustomPl?.id === plId) {
            selectedCustomPl = { ...selectedCustomPl, cover_url: dataUrl };
          }
        }
        URL.revokeObjectURL(url);
      };
      img.onerror = () => URL.revokeObjectURL(url);
      img.src = url;
    } catch {
      player.showToast('Не удалось загрузить обложку');
    }
  }

  async function resetCustomPlCover() {
    if (!selectedCustomPl) return;
    const plId = selectedCustomPl.id;
    await player.setCustomPlaylistCover(plId, '');
    if (selectedCustomPl?.id === plId) {
      selectedCustomPl = { ...selectedCustomPl, cover_url: undefined };
    }
  }
</script>

<div class="col-view">
  {#if !isDetailView}
    <div class="col-header">
      <h1>Коллекция</h1>
      <div class="col-tabs">
        <button class:active={subTab === 'overview'} onclick={() => player.openCollection('overview')}>
          Обзор
        </button>
        {#if hasYm || (!hasSp && !hasSc && !hasVk)}
          <button class:active={subTab === 'liked_ym'} onclick={() => player.openCollection('liked_ym')}>
            {hasYm ? 'Мне нравится' : 'Любимые треки'}
          </button>
        {/if}
        {#if hasSc}
          <button class:active={subTab === 'liked_sc'} onclick={() => player.openCollection('liked_sc')}>
            SoundCloud
          </button>
        {/if}
        {#if hasSp}
          <button class:active={subTab === 'liked_sp'} onclick={() => player.openCollection('liked_sp')}>
            Spotify
          </button>
        {/if}
        {#if hasYt}
          <button class:active={subTab === 'liked_yt'} onclick={() => player.openCollection('liked_yt')}>
            YouTube
          </button>
        {/if}
        {#if hasVk}
          <button class:active={subTab === 'liked_vk'} onclick={() => player.openCollection('liked_vk')}>
            VK Музыка
          </button>
        {/if}
        <button class:active={subTab === 'playlists'} onclick={() => player.openCollection('playlists')}>
          Плейлисты
        </button>
        <button class:active={subTab === 'achievements'} onclick={() => player.openCollection('achievements')}>
          <Trophy size={13} style="display:inline;vertical-align:-2px;margin-right:4px" />Достижения
        </button>
      </div>
    </div>

    {#if subTab === 'achievements'}
      <AchievementsView />
    {:else}
    {#if subTab === 'overview'}
      <div class="hero-tiles">
        {#if hasYm || (!hasSp && !hasSc && !hasVk)}
          <button class="hero-tile ym-liked" onclick={() => player.openCollection('liked_ym')}>
            <div class="ht-icon"><Heart size={24} fill="currentColor" /></div>
            <div class="ht-meta">
              <div class="ht-kicker">КОЛЛЕКЦИЯ</div>
              <div class="ht-title">{hasYm ? 'Мне нравится' : 'Любимые треки'}</div>
              <div class="ht-sub">{hasYm ? 'Ваши любимые треки Яндекс Музыки' : 'Сохранённые локально треки'}</div>
            </div>
            <div class="ht-play"><Play size={18} fill="currentColor" /></div>
          </button>
        {/if}

        {#if hasSc}
          <button class="hero-tile sc-liked" onclick={() => player.openCollection('liked_sc')}>
            <div class="ht-icon"><Flame size={24} fill="currentColor" /></div>
            <div class="ht-meta">
              <div class="ht-kicker">SOUNDCLOUD</div>
              <div class="ht-title">Лайки SoundCloud</div>
              <div class="ht-sub">Стрим напрямую из вашего аккаунта SC</div>
            </div>
            <div class="ht-play"><Play size={18} fill="currentColor" /></div>
          </button>
        {/if}

        {#if hasSp}
          <button class="hero-tile sp-liked" onclick={() => player.openCollection('liked_sp')}>
            <div class="ht-icon"><Disc size={24} /></div>
            <div class="ht-meta">
              <div class="ht-kicker">SPOTIFY</div>
              <div class="ht-title">Лайки Spotify</div>
              <div class="ht-sub">Ваши сохранённые треки и локальные лайки</div>
            </div>
            <div class="ht-play"><Play size={18} fill="currentColor" /></div>
          </button>
        {/if}

        {#if hasYt}
          <button class="hero-tile yt-liked" onclick={() => player.openCollection('liked_yt')}>
            <div class="ht-icon"><Disc size={24} /></div>
            <div class="ht-meta">
              <div class="ht-kicker">YOUTUBE MUSIC</div>
              <div class="ht-title">Лайки YouTube Music</div>
              <div class="ht-sub">Сохранённые треки YouTube Music</div>
            </div>
            <div class="ht-play"><Play size={18} fill="currentColor" /></div>
          </button>
        {/if}

        {#if hasVk}
          <button class="hero-tile vk-liked" onclick={() => player.openCollection('liked_vk')}>
            <div class="ht-icon"><Disc size={24} /></div>
            <div class="ht-meta">
              <div class="ht-kicker">VK МУЗЫКА</div>
              <div class="ht-title">Аудиозаписи VK</div>
              <div class="ht-sub">Ваша медиатека ВКонтакте</div>
            </div>
            <div class="ht-play"><Play size={18} fill="currentColor" /></div>
          </button>
        {/if}
      </div>
    {/if}

    <div class="pl-top-row">
      <h2>Смешанные плейлисты (YM + SC + SP)</h2>
      <div class="new-pl-box">
        <input
          bind:value={newPlTitle}
          placeholder="Название плейлиста..."
          onkeydown={(e) => e.key === 'Enter' && createCustomPl()}
        />
        <button class="create-btn" onclick={createCustomPl}><Plus size={14} /> Создать</button>
        <button class="import-toggle-btn" onclick={() => (importOpen = !importOpen)} title="Импорт по ссылке (Яндекс, Spotify, SoundCloud, YouTube, VK)">
          <Link size={14} /> Импорт
        </button>
      </div>
    </div>

    {#if importOpen}
      <div class="import-pl-box">
        <input
          bind:value={importUrl}
          placeholder="Ссылка на плейлист (Яндекс, Spotify, SoundCloud, YouTube, VK)..."
          onkeydown={(e) => e.key === 'Enter' && runImportPlaylist()}
        />
        <input
          class="import-name-in"
          bind:value={importTitle}
          placeholder="Своё название (опц.)"
          onkeydown={(e) => e.key === 'Enter' && runImportPlaylist()}
        />
        <button class="create-btn" disabled={importing || !importUrl.trim()} onclick={runImportPlaylist}>
          {importing ? 'Импорт...' : 'Импортировать'}
        </button>
      </div>
    {/if}

    {#if player.customPlaylists.length > 0}
      <div class="pl-grid">
        {#each player.customPlaylists as cp}
          <div
            class="pl-card"
            role="button"
            tabindex="0"
            onclick={() => openCustomPlaylist(cp)}
            onkeydown={(e) => e.key === 'Enter' && openCustomPlaylist(cp)}
          >
            <div class="pl-cov">
              {#if cp.cover_url || cp.tracks[0]?.cover_url}
                <img src={cp.cover_url || cp.tracks[0]?.cover_url} alt={cp.title} />
              {:else}
                <div class="pl-empty">♫</div>
              {/if}
              <button class="del-pl" title="Удалить плейлист" onclick={(e) => deleteCustomPl(cp.id, e)}>
                <Trash2 size={13} />
              </button>
            </div>
            <div class="pl-title">{cp.title}</div>
            <div class="pl-sub">{cp.tracks.length} треков</div>
          </div>
        {/each}
      </div>
    {/if}

    <h2>Плейлисты Яндекс Музыки</h2>
    <div class="pl-grid">
      {#each playlists as pl}
        <button class="pl-card" onclick={() => player.openPlaylist(pl)}>
          <div class="pl-cov">
            {#if pl.cover_url}
              <img src={pl.cover_url} alt={pl.title} loading="lazy" />
            {:else}
              <div class="pl-empty">♫</div>
            {/if}
          </div>
          <div class="pl-title">{pl.title}</div>
          <div class="pl-sub">{pl.track_count} треков</div>
        </button>
      {/each}
    </div>

    {#if player.spPlaylists.length > 0}
      <h2>Плейлисты Spotify</h2>
      <div class="pl-grid">
        {#each player.spPlaylists as pl (pl.id)}
          <button class="pl-card" onclick={() => player.openPlaylist(pl)}>
            <div class="pl-cov">
              {#if pl.cover_url}
                <img src={pl.cover_url} alt={pl.title} loading="lazy" />
              {:else}
                <div class="pl-empty">♫</div>
              {/if}
            </div>
            <div class="pl-title">{pl.title}</div>
            <div class="pl-sub">{pl.description || 'Spotify'}</div>
          </button>
        {/each}
      </div>
    {/if}

    {#if hasVk && player.vkPlaylists.length > 0}
      <h2>Плейлисты VK Музыки</h2>
      <div class="pl-grid">
        {#each player.vkPlaylists as pl (pl.id)}
          <button class="pl-card" onclick={() => player.openPlaylist(pl)}>
            <div class="pl-cov">
              {#if pl.cover_url}
                <img src={pl.cover_url} alt={pl.title} loading="lazy" />
              {:else}
                <div class="pl-empty">♫</div>
              {/if}
            </div>
            <div class="pl-title">{pl.title}</div>
            <div class="pl-sub">{pl.track_count} треков · VK</div>
          </button>
        {/each}
      </div>
    {/if}
    {/if}
  {:else}
    <div class="detail-top">
      {#if selectedCustomPl}
        <button
          class="btn-ghost"
          onclick={() => {
            selectedCustomPl = null;
            player.openCollection('overview');
          }}
        >
          Все плейлисты
        </button>
      {/if}
      <div class="col-tabs">
        <button class:active={subTab === 'liked_ym' && !selectedPlaylist && !selectedCustomPl} onclick={() => player.openCollection('liked_ym')}>
          Мне нравится
        </button>
        <button class:active={subTab === 'liked_sc' && !selectedPlaylist && !selectedCustomPl} onclick={() => player.openCollection('liked_sc')}>
          SoundCloud
        </button>
        <button class:active={subTab === 'liked_sp' && !selectedPlaylist && !selectedCustomPl} onclick={() => player.openCollection('liked_sp')}>
          Spotify
        </button>
        {#if hasYt}
          <button class:active={subTab === 'liked_yt' && !selectedPlaylist && !selectedCustomPl} onclick={() => player.openCollection('liked_yt')}>
            YouTube
          </button>
        {/if}
        {#if hasVk}
          <button class:active={subTab === 'liked_vk' && !selectedPlaylist && !selectedCustomPl} onclick={() => player.openCollection('liked_vk')}>
            VK Музыка
          </button>
        {/if}
      </div>
    </div>

    <div class="detail-hero">
      <div
        class="detail-cov"
        class:ym={subTab === 'liked_ym' && !selectedPlaylist && !selectedCustomPl}
        class:sc={subTab === 'liked_sc' && !selectedPlaylist && !selectedCustomPl}
        class:sp={subTab === 'liked_sp' && !selectedPlaylist && !selectedCustomPl}
      >
        {#if detailCover}
          <img src={detailCover} alt={detailTitle} />
        {:else if subTab === 'liked_sc'}
          <Flame size={54} fill="currentColor" />
        {:else if subTab === 'liked_sp'}
          <Disc size={54} />
        {:else}
          <Heart size={54} fill="currentColor" />
        {/if}
      </div>

      <div class="detail-info">
        <div class="detail-kicker">
          {selectedPlaylist || selectedCustomPl ? 'ПЛЕЙЛИСТ' : 'КОЛЛЕКЦИЯ'}
        </div>
        <h1 class="detail-title">{detailTitle}</h1>
        <div class="detail-sub">
          {#if !selectedPlaylist && !selectedCustomPl && subTab === 'liked_vk' && vkTotal > 0}
            {filteredTracks.length} / {vkTotal} треков
          {:else}
            {filteredTracks.length} треков
          {/if}
          {#if bi.enabled && bi.totalDuration && totalSec > 0}
            • {formatDurationReadable(totalSec)}
          {/if}
        </div>

        <div class="detail-actions">
          <button class="act-play" onclick={() => playList(false)} disabled={filteredTracks.length === 0}>
            <Play size={16} fill="currentColor" /> Слушать
          </button>
          <button class="act-shuf" onclick={() => playList(true)} disabled={filteredTracks.length === 0}>
            <Shuffle size={15} /> Перемешать
          </button>
          {#if !selectedPlaylist && !selectedCustomPl && subTab === 'liked_vk' && hasVk}
            {#if vkHasMore}
              <button
                class="act-shuf"
                disabled={vkLoadingMore || vkLoading}
                onclick={() => loadVkPage(vkNextOffset, false)}
                title="Безопасная подгрузка следующей страницы (200 треков) с защитой от заморозки VK"
              >
                {vkLoadingMore ? 'Загрузка...' : 'Загрузить ещё 200'}
              </button>
            {/if}
            <button
              class="act-shuf"
              disabled={vkLoading || vkLoadingMore}
              onclick={() => loadVkPage(0, true)}
              title="Обновить список треков из VK (не чаще раза в сутки без необходимости)"
            >
              Обновить VK
            </button>
          {/if}
          {#if selectedCustomPl}
            <label class="act-shuf" style="cursor:pointer" title="Загрузить свою обложку для плейлиста">
              🖼️ Обложка
              <input type="file" accept="image/*" style="display:none" onchange={onCustomPlCoverChange} />
            </label>
            {#if selectedCustomPl.cover_url}
              <button class="act-shuf" onclick={resetCustomPlCover} title="Вернуть обложку первого трека">
                Сбросить обложку
              </button>
            {/if}
          {/if}
          <input
            class="filter-input"
            bind:value={filterText}
            placeholder="Поиск по трекам..."
          />
        </div>
      </div>
    </div>

    {#if !selectedPlaylist && !selectedCustomPl && subTab === 'liked_sc' && !player.settings?.soundcloud_oauth_token}
      <div class="sc-auth-prompt liquid-glass">
        <div>
          <b>Войди в SoundCloud</b>
          <div style="font-size:12px; opacity:.65; margin-top:2px">Чтобы видеть свои лайки из SoundCloud</div>
        </div>
        <button class="sc-btn" onclick={() => player.loginSoundCloud()}>
          <LogIn size={14} /> Войти в SoundCloud
        </button>
      </div>
    {:else if isLoading}
      <div class="loading">Загрузка...</div>
    {:else}
      <div class="track-list" bind:this={listEl}>
        {#if vStart > 0}
          <div style="height: {vStart * ROW_HEIGHT}px" aria-hidden="true"></div>
        {/if}
        {#each filteredTracks.slice(vStart, vEnd) as track, i (`${track.source}:${track.id}`)}
          <TrackRow {track} index={vStart + i} list={filteredTracks} />
        {/each}
        {#if vEnd < filteredTracks.length}
          <div style="height: {(filteredTracks.length - vEnd) * ROW_HEIGHT}px" aria-hidden="true"></div>
        {/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .col-view {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .col-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
  }

  .col-header h1 {
    font-size: 28px;
    font-weight: 900;
    letter-spacing: -0.025em;
  }

  h2 {
    font-size: 19px;
    font-weight: 800;
    letter-spacing: -0.015em;
  }

  .col-tabs {
    display: flex;
    gap: 6px;
  }

  .col-tabs button {
    padding: 7px 14px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.72);
    font-size: 12.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
  }

  .col-tabs button.active {
    background: rgba(255, 255, 255, 0.16);
    border-color: rgba(255, 255, 255, 0.28);
    color: #fff;
  }

  .hero-tiles {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 16px;
  }
  @media (max-width: 900px) {
    .hero-tiles {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  .hero-tile {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-end;
    gap: 10px;
    min-height: 148px;
    padding: 20px;
    border-radius: 20px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    transition: transform 0.2s cubic-bezier(0.2, 0.8, 0.2, 1), border-color 0.2s ease, box-shadow 0.2s ease;
  }

  .hero-tile:hover {
    transform: translateY(-3px);
    border-color: var(--accent-bright);
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.22);
  }

  .hero-tile.ym-liked {
    background: radial-gradient(circle at 92% 8%, rgba(255, 90, 140, 0.28), transparent 68%), var(--surface);
  }

  .hero-tile.sc-liked {
    background: radial-gradient(circle at 92% 8%, rgba(255, 85, 0, 0.28), transparent 68%), var(--surface);
  }

  .hero-tile.sp-liked {
    background: radial-gradient(circle at 92% 8%, rgba(29, 185, 84, 0.28), transparent 68%), var(--surface);
  }

  .hero-tile.vk-liked {
    background: radial-gradient(circle at 92% 8%, rgba(0, 119, 255, 0.28), transparent 68%), var(--surface);
  }

  .ht-icon {
    width: 46px;
    height: 46px;
    border-radius: 13px;
    background: var(--glass);
    border: 1px solid var(--line);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-bottom: auto;
  }

  .ht-play {
    position: absolute;
    right: 16px;
    bottom: 16px;
    opacity: 0;
    transform: translateY(4px);
    transition: opacity 0.16s ease, transform 0.16s ease;
  }
  .hero-tile:hover .ht-play {
    opacity: 1;
    transform: translateY(0);
  }

  .ht-meta {
    flex: 1;
    min-width: 0;
  }

  .ht-kicker {
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.08em;
    opacity: 0.7;
  }

  .ht-title {
    font-size: 18px;
    font-weight: 800;
    margin-top: 2px;
  }

  .ht-sub {
    font-size: 12px;
    opacity: 0.72;
    margin-top: 2px;
  }

  .ht-play {
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.2);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .pl-top-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .new-pl-box {
    display: flex;
    gap: 8px;
  }

  .new-pl-box input {
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(0, 0, 0, 0.3);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }

  .create-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 8px 14px;
    border-radius: 10px;
    border: none;
    background: rgb(var(--dw-b));
    color: #070910;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }
  .create-btn:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .import-toggle-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.06);
    color: #fff;
    font-weight: 600;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }
  .import-toggle-btn:hover {
    background: rgba(255, 255, 255, 0.12);
  }
  .import-pl-box {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.04);
    margin-bottom: 12px;
  }
  .import-pl-box input {
    flex: 1;
    min-width: 240px;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(0, 0, 0, 0.3);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }
  .import-pl-box .import-name-in {
    flex: 0 1 180px;
    min-width: 140px;
  }

  .pl-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: 14px;
  }

  .pl-card {
    border: none;
    background: transparent;
    border-radius: 14px;
    padding: 8px;
    text-align: left;
    color: #fff;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.16s ease, transform 0.16s ease;
  }

  .pl-card:hover {
    background: rgba(255, 255, 255, 0.06);
    transform: translateY(-2px);
  }

  .pl-cov {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 12px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.06);
    margin-bottom: 8px;
  }

  .pl-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .pl-empty {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 32px;
    color: rgba(255, 255, 255, 0.4);
  }

  .del-pl {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    border: none;
    background: rgba(0, 0, 0, 0.65);
    color: #ef4444;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
  }

  .pl-card:hover .del-pl {
    opacity: 1;
  }

  .pl-title {
    font-size: 13.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pl-sub {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.55);
    margin-top: 2px;
  }

  /* Детальная шапка плейлиста / лайков */
  .detail-top {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .back-btn {
    width: 34px;
    height: 34px;
  }

  .detail-hero {
    display: flex;
    align-items: flex-end;
    gap: 22px;
    padding: 8px 0 6px;
  }

  .detail-cov {
    width: 180px;
    height: 180px;
    border-radius: 18px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 18px 40px rgba(0, 0, 0, 0.5);
  }

  .detail-cov.ym {
    background: linear-gradient(135deg, #ec4899, #8b5cf6);
  }

  .detail-cov.sc {
    background: linear-gradient(135deg, #ff5500, #f59e0b);
  }

  .detail-cov.sp {
    background: linear-gradient(135deg, #1db954, #10b981);
  }

  .detail-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .detail-info {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .detail-kicker {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    color: rgba(255, 255, 255, 0.55);
  }

  .detail-title {
    font-size: 32px;
    font-weight: 900;
    letter-spacing: -0.025em;
    line-height: 1.1;
  }

  .detail-sub {
    font-size: 13px;
    color: rgba(255, 255, 255, 0.62);
  }

  .detail-actions {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 6px;
    flex-wrap: wrap;
  }

  .act-play {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 10px 22px;
    border-radius: 99px;
    border: none;
    background: rgb(var(--dw-a));
    color: #fff;
    font-weight: 700;
    font-size: 13.5px;
    font-family: inherit;
    cursor: pointer;
  }

  .act-shuf {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 10px 18px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font-weight: 600;
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
  }

  .filter-input {
    margin-left: auto;
    width: 220px;
    padding: 8px 13px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(0, 0, 0, 0.28);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }

  .track-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .loading {
    padding: 32px;
    text-align: center;
    color: rgba(255, 255, 255, 0.55);
  }

  .sc-auth-prompt {
    padding: 16px 20px;
    border-radius: 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
  }

  .sc-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 16px;
    border-radius: 10px;
    border: none;
    background: #ff5500;
    color: #fff;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }
</style>
