<script lang="ts">
  import { onMount } from 'svelte';
  import { Search, Clock, X, History } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, type Artist, type Track } from '../stores/player.svelte';
  import { achievements } from '../stores/achievements.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  const HISTORY_KEY = 'volna-search-history';

  type SearchArtist = Artist & { source: 'yandex' | 'soundcloud' | 'spotify' };

  let query = $state('');
  let filter = $state<'all' | 'yandex' | 'soundcloud' | 'spotify' | 'youtube' | 'vk'>('all');
  let ymTracks = $state<Track[]>([]);
  let scTracks = $state<Track[]>([]);
  let spTracks = $state<Track[]>([]);
  let ytTracks = $state<Track[]>([]);
  let vkTracks = $state<Track[]>([]);
  let ymArtists = $state<SearchArtist[]>([]);
  let scArtists = $state<SearchArtist[]>([]);
  let spArtists = $state<SearchArtist[]>([]);
  let spError = $state<string | null>(null);
  let recentTracks = $state<Track[]>([]);
  let searchHistory = $state<string[]>([]);
  let loading = $state(false);
  let hasSearched = $state(false);
  let searchSeq = 0;
  let liveTimer: ReturnType<typeof setTimeout> | null = null;
  let hintsDismissed = $state(false);
  let lastSyncedGlobal = '';
  const searchCache = new Map<string, {
    ymTracks: Track[];
    scTracks: Track[];
    spTracks: Track[];
    ytTracks: Track[];
    vkTracks: Track[];
    ymArtists: SearchArtist[];
    scArtists: SearchArtist[];
    spArtists: SearchArtist[];
    spError: string | null;
  }>();

  $effect(() => {
    const gq = player.globalSearchQuery;
    if (gq === lastSyncedGlobal) return;
    lastSyncedGlobal = gq;
    if (gq !== query) {
      query = gq;
      hintsDismissed = false;
      if (liveTimer) clearTimeout(liveTimer);
      const q = gq.trim();
      if (!q) {
        clearSearch();
      } else if (q.length >= 2) {
        liveTimer = setTimeout(() => {
          void doSearch(undefined, false);
        }, 160);
      }
    }
  });

  const liveSuggestions = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q || hintsDismissed) return { hist: [] as string[], recent: [] as Track[] };
    const hist = searchHistory
      .filter((h) => h.toLowerCase().includes(q) && h.toLowerCase() !== q)
      .slice(0, 4);
    const recent = recentTracks
      .filter((t) => {
        const txt = `${t.title} ${t.artists.map((a) => a.name).join(' ')}`.toLowerCase();
        return txt.includes(q);
      })
      .slice(0, 4);
    return { hist, recent };
  });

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
    lastSyncedGlobal = '';
    player.globalSearchQuery = '';
    ymTracks = [];
    scTracks = [];
    spTracks = [];
    ytTracks = [];
    vkTracks = [];
    ymArtists = [];
    scArtists = [];
    spArtists = [];
    hasSearched = false;
  }

  async function runQuery(q: string) {
    query = q;
    hintsDismissed = true;
    await doSearch(undefined, true);
  }

  async function doSearch(e?: Event, saveToHistory = true) {
    e?.preventDefault();
    if (e) hintsDismissed = true;
    const q = query.trim();
    if (!q) {
      clearSearch();
      return;
    }
    const lower = q.toLowerCase();
    if (
      lower.startsWith('volna://') ||
      /^https?:\/\/(open\.spotify\.com|music\.yandex\.(ru|com)|([^/]+\.)?soundcloud\.com)\//i.test(q) ||
      /^https?:\/\/deloriantype\.github\.io\/volna\/open\.html(\?|$)/i.test(q)
    ) {
      await player.openExternalUrl(q);
      return;
    }
    const cacheKey = q.toLowerCase();
    const cached = searchCache.get(cacheKey);
    if (cached && !e) {
      ymTracks = cached.ymTracks;
      scTracks = cached.scTracks;
      spTracks = cached.spTracks;
      ytTracks = cached.ytTracks;
      vkTracks = cached.vkTracks;
      ymArtists = cached.ymArtists;
      scArtists = cached.scArtists;
      spArtists = cached.spArtists;
      spError = cached.spError;
      hasSearched = true;
      loading = false;
      return;
    }
    const seq = ++searchSeq;
    loading = true;
    hasSearched = true;
    if (saveToHistory) {
      pushHistory(q);
    }
    achievements.recordEvent('search');
    spError = null;
    try {
      const res = await invoke<{
        yandex_tracks: Track[];
        soundcloud_tracks: Track[];
        spotify_tracks: Track[];
        youtube_tracks?: Track[];
        vk_tracks?: Track[];
        yandex_artists?: Artist[];
        soundcloud_artists?: Artist[];
        spotify_artists?: Artist[];
        spotify_error?: string | null;
      }>('search_all', {
        query: q,
      });
      if (seq !== searchSeq) return;
      ymTracks = res.yandex_tracks;
      scTracks = res.soundcloud_tracks;
      spTracks = res.spotify_tracks ?? [];
      ytTracks = res.youtube_tracks ?? [];
      vkTracks = res.vk_tracks ?? [];
      ymArtists = (res.yandex_artists ?? []).map((a) => ({ ...a, source: 'yandex' as const }));
      scArtists = (res.soundcloud_artists ?? []).map((a) => ({ ...a, source: 'soundcloud' as const }));
      spArtists = (res.spotify_artists ?? []).map((a) => ({ ...a, source: 'spotify' as const }));
      spError = res.spotify_error ?? null;
      searchCache.set(q.toLowerCase(), {
        ymTracks,
        scTracks,
        spTracks,
        ytTracks,
        vkTracks,
        ymArtists,
        scArtists,
        spArtists,
        spError,
      });
    } finally {
      if (seq === searchSeq) {
        loading = false;
      }
    }
  }

  const combined = $derived.by(() => {
    if (filter === 'yandex') return ymTracks;
    if (filter === 'soundcloud') return scTracks;
    if (filter === 'spotify') return spTracks;
    if (filter === 'youtube') return ytTracks;
    if (filter === 'vk') return vkTracks;
    const out: Track[] = [];
    const maxLen = Math.max(ymTracks.length, scTracks.length, spTracks.length, ytTracks.length, vkTracks.length);
    for (let i = 0; i < maxLen; i++) {
      if (ymTracks[i]) out.push(ymTracks[i]);
      if (spTracks[i]) out.push(spTracks[i]);
      if (scTracks[i]) out.push(scTracks[i]);
      if (ytTracks[i]) out.push(ytTracks[i]);
      if (vkTracks[i]) out.push(vkTracks[i]);
    }
    return out;
  });

  const combinedArtists = $derived.by(() => {
    if (filter === 'yandex') return ymArtists;
    if (filter === 'soundcloud') return scArtists;
    if (filter === 'spotify') return spArtists;
    const out: SearchArtist[] = [];
    const maxLen = Math.max(ymArtists.length, scArtists.length, spArtists.length);
    for (let i = 0; i < maxLen; i++) {
      if (ymArtists[i]) out.push(ymArtists[i]);
      if (spArtists[i]) out.push(spArtists[i]);
      if (scArtists[i]) out.push(scArtists[i]);
    }
    return out;
  });

  const showIdleHistory = $derived(!query.trim() && !hasSearched && combined.length === 0 && combinedArtists.length === 0 && !loading);
</script>

<div class="search-view">
  <form class="search-bar liquid-glass" onsubmit={(e) => doSearch(e, true)}>
    <Search size={18} />
    <input
      bind:value={query}
      placeholder="Поиск по Яндекс Музыке, Spotify и SoundCloud..."
      oninput={() => {
        hintsDismissed = false;
        lastSyncedGlobal = query;
        player.globalSearchQuery = query;
        if (liveTimer) clearTimeout(liveTimer);
        const q = query.trim();
        if (!q) {
          clearSearch();
          return;
        }
        if (q.length >= 2) {
          liveTimer = setTimeout(() => {
            void doSearch(undefined, false);
          }, 160);
        }
      }}
      onkeydown={(e) => {
        if (e.key === 'Escape') hintsDismissed = true;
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

  {#if liveSuggestions.hist.length > 0 || liveSuggestions.recent.length > 0}
    <div class="live-hints liquid-glass">
      {#each liveSuggestions.hist as item}
        <button type="button" class="lh-pill" onclick={() => runQuery(item)}>
          <History size={12} />
          <span>{item}</span>
        </button>
      {/each}
      {#each liveSuggestions.recent as t}
        <button
          type="button"
          class="lh-pill track"
          onclick={() => {
            hintsDismissed = true;
            player.playTrack(t, liveSuggestions.recent, liveSuggestions.recent.indexOf(t));
          }}
        >
          {#if t.cover_url}
            <img src={t.cover_url} alt="" />
          {/if}
          <span>{t.title} — {t.artists.map((a) => a.name).join(', ')}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if hasSearched || combined.length > 0}
    <div class="filter-pills">
      <button class:active={filter === 'all'} onclick={() => (filter = 'all')}>
        Всё ({ymTracks.length + scTracks.length + spTracks.length + ytTracks.length + vkTracks.length})
      </button>
      <button class:active={filter === 'yandex'} onclick={() => (filter = 'yandex')}>
        Яндекс ({ymTracks.length})
      </button>
      <button class:active={filter === 'spotify'} onclick={() => (filter = 'spotify')}>
        Spotify ({spTracks.length})
      </button>
      <button class:active={filter === 'soundcloud'} onclick={() => (filter = 'soundcloud')}>
        SoundCloud ({scTracks.length})
      </button>
      {#if ytTracks.length > 0 || player.settings?.ytmusic_standalone || !!player.settings?.ytmusic_account}
        <button class:active={filter === 'youtube'} onclick={() => (filter = 'youtube')}>
          YouTube ({ytTracks.length})
        </button>
      {/if}
      {#if vkTracks.length > 0 || player.settings?.vk_token?.trim()}
        <button class:active={filter === 'vk'} onclick={() => (filter = 'vk')}>
          VK ({vkTracks.length})
        </button>
      {/if}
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
    {#if combinedArtists.length > 0}
      <section class="art-sec">
        <div class="sec-label">Исполнители</div>
        <div class="art-strip">
          {#each combinedArtists as art (`${art.source}:${art.id}`)}
            <button
              type="button"
              class="art-card liquid-glass"
              onclick={() => player.openArtist(art.source, art.id)}
            >
              <div class="art-ava">
                {#if art.cover_url}
                  <img src={art.cover_url} alt={art.name} loading="lazy" />
                {:else}
                  <span>♪</span>
                {/if}
                <span class="art-badge {art.source === 'yandex' ? 'ym' : art.source === 'spotify' ? 'sp' : 'sc'}">
                  {art.source === 'yandex' ? 'YM' : art.source === 'spotify' ? 'SP' : 'SC'}
                </span>
              </div>
              <div class="art-name" title={art.name}>{art.name}</div>
            </button>
          {/each}
        </div>
      </section>
    {/if}

    <div class="results">
      {#each combined as track, i}
        <TrackRow {track} index={i} list={combined} />
      {/each}
      {#if !loading && combined.length === 0 && combinedArtists.length === 0 && hasSearched}
        <div class="empty">Ничего не найдено</div>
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

  .live-hints {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 10px;
    border-radius: 14px;
  }

  .lh-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 11px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.88);
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    max-width: 260px;
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }

  .lh-pill:hover {
    background: rgba(255, 255, 255, 0.14);
    border-color: rgba(255, 255, 255, 0.25);
  }

  .lh-pill img {
    width: 18px;
    height: 18px;
    border-radius: 4px;
    object-fit: cover;
    flex-shrink: 0;
  }

  .lh-pill span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .results {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .art-sec {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .sec-label {
    font-size: 13px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.78);
    padding: 0 2px;
  }

  .art-strip {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding-bottom: 4px;
  }

  .art-card {
    flex: 0 0 116px;
    padding: 12px 10px;
    border-radius: 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    color: inherit;
    text-align: center;
    transition: transform 0.16s ease, background 0.16s ease;
  }

  .art-card:hover {
    transform: translateY(-2px);
    background: rgba(255, 255, 255, 0.1);
  }

  .art-ava {
    position: relative;
    width: 68px;
    height: 68px;
    border-radius: 50%;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.08);
    display: grid;
    place-items: center;
    font-size: 22px;
    color: rgba(255, 255, 255, 0.45);
  }

  .art-ava img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .art-badge {
    position: absolute;
    right: 2px;
    bottom: 2px;
    font-size: 9px;
    font-weight: 800;
    padding: 1px 5px;
    border-radius: 999px;
    line-height: 1.25;
  }

  .art-badge.ym { background: #ffdb4d; color: #111; }
  .art-badge.sp { background: #1db954; color: #111; }
  .art-badge.sc { background: #fb923c; color: #111; }

  .art-name {
    width: 100%;
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .empty {
    padding: 36px;
    text-align: center;
    color: rgba(255, 255, 255, 0.45);
    font-size: 14px;
  }
</style>
