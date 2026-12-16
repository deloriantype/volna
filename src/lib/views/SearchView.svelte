<script lang="ts">
  import { onMount } from 'svelte';
  import { Search, Clock, X, History } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { Track } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  const HISTORY_KEY = 'volna-search-history';

  let query = $state('');
  let filter = $state<'all' | 'yandex' | 'soundcloud' | 'spotify'>('all');
  let ymTracks = $state<Track[]>([]);
  let scTracks = $state<Track[]>([]);
  let spTracks = $state<Track[]>([]);
  let spError = $state<string | null>(null);
  let error = $state<string | null>(null);
  let searchSeq = 0;
  let recentTracks = $state<Track[]>([]);
  let searchHistory = $state<string[]>([]);
  let loading = $state(false);
  let hasSearched = $state(false);

  onMount(() => {
    try {
      const raw = localStorage.getItem(HISTORY_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          searchHistory = parsed.filter((x): x is string => typeof x === 'string' && x.trim().length > 0).slice(0, 10);
        }
      }
    } catch {}

    invoke<Track[]>('get_recent_tracks')
      .then((r) => (recentTracks = r))
      .catch(() => {});
  });

  function saveHistory(next: string[]) {
    searchHistory = next;
    try {
      localStorage.setItem(HISTORY_KEY, JSON.stringify(next));
    } catch {}
  }

  function pushHistory(q: string) {
    const clean = q.trim();
    if (!clean) return;
    const next = [clean, ...searchHistory.filter((item) => item.toLowerCase() !== clean.toLowerCase())].slice(0, 10);
    saveHistory(next);
  }

  function removeHistoryItem(q: string) {
    saveHistory(searchHistory.filter((item) => item !== q));
  }

  function clearSearch() {
    query = '';
    ymTracks = [];
    scTracks = [];
    spTracks = [];
    hasSearched = false;
    error = null;
  }

  async function runQuery(q: string) {
    query = q;
    await doSearch();
  }

  async function doSearch(e?: Event) {
    e?.preventDefault();
    const q = query.trim();
    if (!q) {
      clearSearch();
      return;
    }
    loading = true;
    hasSearched = true;
    pushHistory(q);
    spError = null;
    error = null;
    const my = ++searchSeq;
    try {
      const res = await invoke<{
        yandex_tracks: Track[];
        soundcloud_tracks: Track[];
        spotify_tracks: Track[];
        spotify_error?: string | null;
      }>('search_all', {
        query: q,
      });
      if (my !== searchSeq) return;
      ymTracks = res.yandex_tracks;
      scTracks = res.soundcloud_tracks;
      spTracks = res.spotify_tracks ?? [];
      spError = res.spotify_error ?? null;
    } catch (e) {
      if (my === searchSeq) {
        ymTracks = [];
        scTracks = [];
        spTracks = [];
        error = String(e);
      }
    } finally {
      if (my === searchSeq) loading = false;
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

  const showIdleHistory = $derived(!query.trim() && !hasSearched && combined.length === 0 && !loading);
</script>

<div class="search-view">
  <form class="search-bar liquid-glass" onsubmit={doSearch}>
    <Search size={18} />
    <input
      bind:value={query}
      placeholder="Поиск по Яндекс Музыке, Spotify и SoundCloud..."
      oninput={() => {
        if (!query.trim()) clearSearch();
      }}
    />
    {#if query}
      <button type="button" class="clear-btn" onclick={clearSearch} title="Очистить">
        <X size={15} />
      </button>
    {/if}
    <button type="submit" class="go-btn" disabled={loading}>
      {loading ? 'Поиск...' : 'Найти'}
    </button>
  </form>

  {#if hasSearched || combined.length > 0}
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
  {/if}

  {#if spError && (filter === 'all' || filter === 'spotify')}
    <div class="empty" style="font-size: 12px; opacity: 0.8">Spotify: {spError}</div>
  {/if}

  {#if showIdleHistory}
    {#if searchHistory.length > 0}
      <section class="idle-sec">
        <div class="idle-head">
          <span><History size={15} /> История поиска</span>
          <button type="button" class="text-btn" onclick={() => saveHistory([])}>Очистить</button>
        </div>
        <div class="hist-chips">
          {#each searchHistory as item}
            <div class="hist-chip">
              <button type="button" class="hist-go" onclick={() => runQuery(item)}>{item}</button>
              <button type="button" class="hist-del" onclick={() => removeHistoryItem(item)} title="Удалить">
                <X size={12} />
              </button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if recentTracks.length > 0}
      <section class="idle-sec">
        <div class="idle-head">
          <span><Clock size={15} /> Недавно прослушанные</span>
        </div>
        <div class="results">
          {#each recentTracks.slice(0, 15) as track, i}
            <TrackRow {track} index={i} list={recentTracks} />
          {/each}
        </div>
      </section>
    {/if}

    {#if searchHistory.length === 0 && recentTracks.length === 0}
      <div class="empty">Найди треки, артистов или альбомы в Яндекс Музыке, Spotify и SoundCloud</div>
    {/if}
  {:else}
    <div class="results">
      {#each combined as track, i}
        <TrackRow {track} index={i} list={combined} />
      {/each}
      {#if !loading && combined.length === 0 && hasSearched}
        <div class="empty">{error ? `Ошибка поиска: ${error}` : 'Ничего не найдено'}</div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .search-view {
    display: flex;
    flex-direction: column;
    gap: 16px;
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

  .clear-btn {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: none;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.7);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .clear-btn:hover {
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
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
    flex-wrap: wrap;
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

  .idle-sec {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .idle-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 13px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.78);
    padding: 0 2px;
  }

  .idle-head span {
    display: inline-flex;
    align-items: center;
    gap: 7px;
  }

  .text-btn {
    border: none;
    background: none;
    color: rgba(255, 255, 255, 0.5);
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }
  .text-btn:hover {
    color: #fff;
  }

  .hist-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .hist-chip {
    display: inline-flex;
    align-items: center;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.06);
    overflow: hidden;
  }

  .hist-go {
    padding: 6px 10px 6px 14px;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.88);
    font-size: 12.5px;
    font-family: inherit;
    cursor: pointer;
  }
  .hist-go:hover {
    color: #fff;
  }

  .hist-del {
    padding: 6px 10px 6px 4px;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.45);
    display: inline-flex;
    align-items: center;
    cursor: pointer;
  }
  .hist-del:hover {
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
