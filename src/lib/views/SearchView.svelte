<script lang="ts">
  import { Search } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { Track } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  let query = $state('');
  let filter = $state<'all' | 'yandex' | 'soundcloud' | 'spotify'>('all');
  let ymTracks = $state<Track[]>([]);
  let scTracks = $state<Track[]>([]);
  let spTracks = $state<Track[]>([]);
  let spError = $state<string | null>(null);
  let loading = $state(false);

  async function doSearch(e?: Event) {
    e?.preventDefault();
    if (!query.trim()) return;
    loading = true;
    spError = null;
    try {
      const res = await invoke<{
        yandex_tracks: Track[];
        soundcloud_tracks: Track[];
        spotify_tracks: Track[];
        spotify_error?: string | null;
      }>('search_all', {
        query: query.trim(),
      });
      ymTracks = res.yandex_tracks;
      scTracks = res.soundcloud_tracks;
      spTracks = res.spotify_tracks ?? [];
      spError = res.spotify_error ?? null;
    } finally {
      loading = false;
    }
  }

  const combined = $derived.by(() => {
    if (filter === 'yandex') return ymTracks;
    if (filter === 'soundcloud') return scTracks;
    if (filter === 'spotify') return spTracks;
    const out: Track[] = [];
    const maxLen = Math.max(ymTracks.length, scTracks.length, spTracks.length);
    for (let i = 0; i < maxLen; i++) {
      if (ymTracks[i]) out.push(ymTracks[i]);
      if (spTracks[i]) out.push(spTracks[i]);
      if (scTracks[i]) out.push(scTracks[i]);
    }
    return out;
  });
</script>

<div class="search-view">
  <form class="search-bar liquid-glass" onsubmit={doSearch}>
    <Search size={18} />
    <input
      bind:value={query}
      placeholder="Поиск по Яндекс Музыке, Spotify и SoundCloud..."
    />
    <button type="submit" class="go-btn" disabled={loading}>
      {loading ? 'Поиск...' : 'Найти'}
    </button>
  </form>

  <div class="filter-pills">
    <button class:active={filter === 'all'} onclick={() => (filter = 'all')}>
      Всё ({ymTracks.length + scTracks.length + spTracks.length})
    </button>
    <button class:active={filter === 'yandex'} onclick={() => (filter = 'yandex')}>
      Яндекс Музыка ({ymTracks.length})
    </button>
    <button class:active={filter === 'spotify'} onclick={() => (filter = 'spotify')}>
      Spotify ({spTracks.length})
    </button>
    <button class:active={filter === 'soundcloud'} onclick={() => (filter = 'soundcloud')}>
      SoundCloud ({scTracks.length})
    </button>
  </div>

  {#if spError && (filter === 'all' || filter === 'spotify')}
    <div class="empty" style="font-size: 12px; opacity: 0.8">Spotify: {spError}</div>
  {/if}

  <div class="results">
    {#each combined as track, i}
      <TrackRow {track} index={i} list={combined} />
    {/each}
    {#if !loading && combined.length === 0 && query}
      <div class="empty">Ничего не найдено</div>
    {/if}
  </div>
</div>

<style>
  .search-view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .search-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px 8px 16px;
    border-radius: 14px;
  }

  .search-bar input {
    flex: 1;
    background: none;
    border: none;
    color: #fff;
    font-size: 14px;
    font-family: inherit;
    outline: none;
  }

  .go-btn {
    padding: 8px 18px;
    border-radius: 10px;
    border: none;
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
    font-weight: 600;
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
  }

  .filter-pills {
    display: flex;
    gap: 8px;
  }

  .filter-pills button {
    padding: 6px 14px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.7);
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }

  .filter-pills button.active {
    background: rgba(var(--dw-b), 0.24);
    border-color: rgba(var(--dw-b), 0.5);
    color: #fff;
  }

  .results {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .empty {
    padding: 36px;
    text-align: center;
    color: rgba(255, 255, 255, 0.45);
    font-size: 14px;
  }
</style>
