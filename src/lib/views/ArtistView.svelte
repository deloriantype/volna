<script lang="ts">
  import { ArrowLeft, Play } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, type ArtistDetail } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  let detail = $state<ArtistDetail | null>(null);
  let loading = $state(false);
  let showAllTracks = $state(false);
  const bi = $derived(player.addons.betterinfo);

  $effect(() => {
    const sel = player.selectedArtist;
    if (!sel) return;
    loading = true;
    detail = null;
    showAllTracks = false;
    invoke<ArtistDetail>('get_artist_detail', {
      source: sel.source,
      artistId: sel.id,
    })
      .then((res) => {
        detail = res;
      })
      .catch((e) => player.showToast(`Ошибка загрузки артиста: ${e}`))
      .finally(() => {
        loading = false;
      });
  });
</script>

<div class="artist-view">
  <button class="btn-ghost back" onclick={() => (player.activeTab = 'wave')}>
    <ArrowLeft size={16} /> Назад
  </button>

  {#if loading}
    <div class="loading">Загрузка профиля артиста...</div>
  {:else if detail}
    <div class="art-hero liquid-glass">
      <div class="cov">
        {#if detail.cover_url}
          <img src={detail.cover_url} alt={detail.name} />
        {:else}
          <div class="no-cov">♪</div>
        {/if}
      </div>
      <div class="meta">
        <div class="kicker">
          {detail.source === 'yandex' ? 'ЯНДЕКС МУЗЫКА • АРТИСТ' : detail.source === 'spotify' ? 'SPOTIFY • АРТИСТ' : 'SOUNDCLOUD • ПРОФИЛЬ'}
        </div>
        <h1>{detail.name}</h1>
        {#if detail.source === 'spotify' && detail.monthly_listeners}
          <p class="sub">
            {detail.monthly_listeners.toLocaleString('ru-RU')} слушателей в месяц
            {#if detail.followers}
              • {detail.followers.toLocaleString('ru-RU')} подписчиков
            {/if}
          </p>
        {:else if bi.enabled && bi.artistGenres && detail.genres.length > 0}
          <p class="sub">{detail.genres.join(' • ')}</p>
        {:else if detail.followers !== undefined && detail.followers !== null}
          <p class="sub">{detail.followers.toLocaleString('ru-RU')} подписчиков</p>
        {/if}
        {#if bi.enabled}
          <div class="bi-stats">
            {#if bi.likesCount && detail.likes_count}
              <span>♥ {detail.likes_count.toLocaleString('ru-RU')} лайков</span>
            {/if}
            {#if bi.albumsCount && detail.albums_count}
              <span>💿 {detail.albums_count} {detail.source === 'spotify' ? 'релизов' : 'альбомов'}</span>
            {/if}
            {#if bi.tracksCount && detail.tracks_count}
              <span>♪ {detail.tracks_count} треков</span>
            {/if}
          </div>
        {/if}
        {#if bi.enabled && bi.artistDesc && detail.description}
          <p class="desc">{detail.description}</p>
        {/if}
        {#if detail.top_tracks.length > 0}
          <button
            class="play-all"
            onclick={() => detail && player.playTrack(detail.top_tracks[0], detail.top_tracks, 0)}
          >
            <Play size={16} fill="currentColor" /> Слушать популярное
          </button>
        {/if}
      </div>
    </div>

    {#if detail.top_tracks.length > 0}
      {@const visibleTracks = showAllTracks ? detail.top_tracks : detail.top_tracks.slice(0, 15)}
      <section class="sec">
        <div class="sec-head-row">
          <h2>Треки ({detail.top_tracks.length})</h2>
          {#if detail.top_tracks.length > 15}
            <button class="btn-ghost more-btn" onclick={() => (showAllTracks = !showAllTracks)}>
              {showAllTracks ? 'Свернуть' : `Показать все (${detail.top_tracks.length})`}
            </button>
          {/if}
        </div>
        <div class="tracks">
          {#each visibleTracks as track, i}
            <TrackRow {track} index={i} list={detail.top_tracks} />
          {/each}
        </div>
      </section>
    {/if}

    {#if detail.albums.length > 0}
      <section class="sec">
        <h2>Альбомы и синглы ({detail.albums.length})</h2>
        <div class="alb-grid">
          {#each detail.albums as al}
            <button class="alb-card liquid-glass" onclick={() => player.openAlbum(al.id)}>
              <div class="alb-cov">
                {#if al.cover_url}
                  <img src={al.cover_url} alt={al.title} loading="lazy" />
                {:else}
                  <div class="no-cov">♪</div>
                {/if}
              </div>
              <div class="alb-t">{al.title}</div>
              <div class="alb-s">{al.year ?? ''}</div>
            </button>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .artist-view { display: flex; flex-direction: column; gap: 20px; }
  .back { width: fit-content; gap: 6px; padding: 6px 12px; font-size: 13px; }
  .art-hero { border-radius: 20px; padding: 24px; display: flex; align-items: center; gap: 24px; }
  .cov {
    width: 150px; height: 150px; border-radius: 50%; overflow: hidden; flex-shrink: 0;
    background: rgba(255,255,255,0.06); box-shadow: 0 18px 46px rgba(0,0,0,0.55);
  }
  .cov img { width: 100%; height: 100%; object-fit: cover; }
  .no-cov { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 46px; }
  .kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; color: rgb(var(--dw-b)); }
  .meta h1 { font-size: 28px; font-weight: 800; letter-spacing: -0.02em; margin-top: 4px; }
  .sub { font-size: 13px; color: rgba(255,255,255,0.7); margin-top: 4px; }
  .bi-stats { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 6px; font-size: 12px; color: rgba(255,255,255,0.62); }
  .desc {
    font-size: 12px; color: rgba(255,255,255,0.52); margin-top: 6px;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .play-all {
    margin-top: 14px; display: inline-flex; align-items: center; gap: 8px; padding: 10px 20px;
    border-radius: 99px; border: none; background: #fff; color: #0b0b12; font-weight: 700; font-size: 13px; font-family: inherit; cursor: pointer;
  }
  .sec { display: flex; flex-direction: column; gap: 10px; }
  .sec-head-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .more-btn { padding: 5px 12px; font-size: 12px; font-weight: 600; }
  .sec h2 { font-size: 18px; font-weight: 800; }
  .tracks { display: flex; flex-direction: column; gap: 2px; }
  .alb-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(156px, 1fr)); gap: 12px; }
  .alb-card { border-radius: 14px; padding: 10px; text-align: left; color: #fff; font-family: inherit; cursor: pointer; }
  .alb-cov { width: 100%; aspect-ratio: 1; border-radius: 10px; overflow: hidden; background: rgba(255,255,255,0.06); margin-bottom: 8px; }
  .alb-cov img { width: 100%; height: 100%; object-fit: cover; }
  .alb-t { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .alb-s { font-size: 11px; color: rgba(255,255,255,0.5); margin-top: 2px; }
  .loading { padding: 36px; text-align: center; color: rgba(255,255,255,0.55); }
</style>
