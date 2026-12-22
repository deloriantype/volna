<script lang="ts">
  import { ArrowLeft, Play } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, formatDurationReadable, type AlbumDetail } from '../stores/player.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  let detail = $state<AlbumDetail | null>(null);
  let loading = $state(false);
  let reqSeq = 0;
  const bi = $derived(player.addons.betterinfo);
  const totalDurSec = $derived(
    detail ? Math.round(detail.tracks.reduce((acc, t) => acc + t.duration_ms, 0) / 1000) : 0
  );

  $effect(() => {
    const id = player.selectedAlbumId;
    if (!id) return;
    const seq = ++reqSeq;
    loading = true;
    invoke<AlbumDetail>('get_album_detail', { albumId: id })
      .then((res) => {
        if (seq === reqSeq) detail = res;
      })
      .catch((e) => {
        if (seq === reqSeq) player.showToast(`Ошибка загрузки альбома: ${e}`);
      })
      .finally(() => {
        if (seq === reqSeq) loading = false;
      });
  });
</script>

<div class="album-view">
  <button class="btn-ghost back" onclick={() => (player.activeTab = 'wave')}>
    <ArrowLeft size={16} /> Назад
  </button>

  {#if loading}
    <div class="loading">Загрузка альбома...</div>
  {:else if detail}
    <div class="album-hero liquid-glass">
      <div class="cov">
        {#if detail.album.cover_url}
          <img src={detail.album.cover_url} alt={detail.album.title} />
        {:else}
          <div class="no-cov">♪</div>
        {/if}
      </div>
      <div class="meta">
        <div class="kicker">{detail.album.genre === 'Плейлист' ? 'ПЛЕЙЛИСТ' : 'АЛЬБОМ'}</div>
        <h1>{detail.album.title}</h1>
        <p class="sub">
          {detail.album.artist_name ?? ''}
          {#if bi.enabled && bi.releaseDate && detail.album.release_date}
            {' • '}{detail.album.release_date.slice(0, 10)}
          {:else if detail.album.year}
            {' • '}{detail.album.year}
          {/if}
          {#if bi.enabled && bi.albumGenre && detail.album.genre}
            {' • '}{detail.album.genre}
          {/if}
          {#if bi.enabled && bi.trackCount}
            {' • '}{detail.tracks.length} треков ({formatDurationReadable(totalDurSec)})
          {/if}
        </p>
        {#if detail.album.label}
          <p class="lbl">Лейбл: {detail.album.label}</p>
        {/if}
        <button
          class="play-all"
          onclick={() => detail && detail.tracks.length > 0 && player.playTrack(detail.tracks[0], detail.tracks, 0)}
        >
          <Play size={16} fill="currentColor" /> Слушать альбом
        </button>
      </div>
    </div>

    <div class="tracks">
      {#each detail.tracks as track, i}
        <TrackRow {track} index={i} list={detail.tracks} />
      {/each}
    </div>
  {/if}
</div>

<style>
  .album-view {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .back {
    width: fit-content;
    gap: 6px;
    padding: 6px 12px;
    font-size: 13px;
  }

  .album-hero {
    border-radius: 20px;
    padding: 24px;
    display: flex;
    align-items: center;
    gap: 24px;
  }

  .cov {
    width: 170px;
    height: 170px;
    border-radius: 16px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.06);
    box-shadow: 0 18px 46px rgba(0, 0, 0, 0.55);
  }

  .cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .no-cov {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 48px;
  }

  .kicker {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: rgb(var(--dw-b));
  }

  .meta h1 {
    font-size: 28px;
    font-weight: 800;
    letter-spacing: -0.02em;
    margin-top: 4px;
  }

  .sub {
    font-size: 14px;
    color: rgba(255, 255, 255, 0.72);
    margin-top: 6px;
  }

  .lbl {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.45);
    margin-top: 4px;
  }

  .play-all {
    margin-top: 16px;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px;
    border-radius: 99px;
    border: none;
    background: #fff;
    color: #0b0b12;
    font-weight: 700;
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
  }

  .tracks {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .loading {
    padding: 36px;
    text-align: center;
    color: rgba(255, 255, 255, 0.55);
  }
</style>
