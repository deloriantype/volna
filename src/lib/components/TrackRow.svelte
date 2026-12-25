<script lang="ts">
  import { Play, Pause, Copy, Check, Download, ArrowDownToLine, Info, Plus, Share2, ListPlus } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { player, formatTime, type Track } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { thumbCover } from '../utils/covers';
  import LikeButton from './LikeButton.svelte';

  let {
    track,
    index,
    list,
    fromWave = false,
  }: { track: Track; index: number; list: Track[]; fromWave?: boolean } = $props();

  const isActive = $derived(player.currentTrack?.id === track.id && player.currentTrack?.source === track.source);
  const slopless = $derived(track.slopless ?? player.sloplessMap[track.id]);
  let plMenuOpen = $state(false);
  let copied = $state(false);
  let dlDrop = $state(false);

  function handleActivate() {
    if (isActive && !player.isLoadingTrack) {
      player.togglePlay();
    } else {
      player.playTrack(track, list, index, fromWave);
    }
  }

  $effect(() => {
    if (track.source === 'yandex' && player.addons.slopless.enabled && player.addons.slopless.showLabels) {
      player.checkTrackSlopless(track);
    }
  });

  async function copyName(e: MouseEvent) {
    e.stopPropagation();
    const txt = `${track.artists.map((a) => a.name).join(', ')} — ${track.title}`;
    await writeText(txt);
    copied = true;
    setTimeout(() => (copied = false), 1000);
    player.showToast(`Скопировано: ${txt}`);
  }

  async function downloadCover(e: MouseEvent) {
    e.stopPropagation();
    if (!track.cover_url) return;
    dlDrop = true;
    setTimeout(() => (dlDrop = false), 600);
    try {
      const p = await invoke<string>('download_cover', {
        coverUrl: track.cover_url,
        fileStem: `${track.artists[0]?.name ?? 'track'} - ${track.title}`,
      });
      player.showToast(`Обложка сохранена: ${p}`);
    } catch (err) {
      player.showToast(`Ошибка: ${err}`);
    }
  }

  function openInfo(e: MouseEvent) {
    e.stopPropagation();
    player.infoTrack = track;
    player.betterInfoOpen = true;
  }

  function formatPlays(n: number): string {
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1).replace(/\.0$/, '')}M`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(1).replace(/\.0$/, '')}K`;
    return String(n);
  }
</script>

<div
  class="track-row"
  class:active={isActive}
  class:unavailable={!track.available}
  role="button"
  tabindex="0"
  onclick={handleActivate}
  onkeydown={(e) => e.key === 'Enter' && handleActivate()}
>
  <div class="idx">
    {#if isActive && player.isPlaying}
      <span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>
    {:else}
      {player.addons.betterinfo.enabled && player.addons.betterinfo.trackNumbers ? index + 1 : '•'}
    {/if}
  </div>
  <div class="cover-box">
    {#if track.cover_url}
      <img src={thumbCover(track.cover_url, 100)} alt={track.title} loading="lazy" decoding="async" />
    {:else}
      <div class="no-cov">♪</div>
    {/if}
    <div class="play-ov">
      {#if isActive && player.isPlaying}
        <Pause size={14} fill="currentColor" />
      {:else}
        <Play size={14} fill="currentColor" />
      {/if}
    </div>
  </div>

  <div class="info">
    <div class="name-line">
      <span class="name">{track.title}</span>
      {#if track.version}
        <span class="ver">({track.version})</span>
      {/if}
      <span class="badge-src {track.source === 'yandex' ? 'ym' : track.source === 'spotify' ? 'sp' : track.source === 'youtube' ? 'yt' : track.source === 'vk' ? 'vk' : 'sc'}">
        {track.source === 'yandex' ? 'YM' : track.source === 'spotify' ? 'SP' : track.source === 'youtube' ? 'YT' : track.source === 'vk' ? 'VK' : 'SC'}
      </span>
      {#if slopless?.is_ai && player.addons.slopless.enabled && player.addons.slopless.showLabels}
        <span class="badge-ai" title="ИИ-трек ({slopless.score}%)">ИИ</span>
      {/if}
    </div>
    <div class="artists">
      {#each track.artists as a, idx}
        <button
          class="art-btn"
          onclick={(e) => {
            e.stopPropagation();
            player.openArtist(track.source, a.id);
          }}
        >{a.name}</button>{idx < track.artists.length - 1 ? ', ' : ''}
      {/each}
    </div>
  </div>

  {#if track.album?.id}
    <button
      class="album album-link"
      onclick={(e) => {
        e.stopPropagation();
        if (track.album?.id) player.openAlbum(track.album.id);
      }}
      title="Открыть альбом"
    >
      {track.album.title ?? ''}
    </button>
  {:else}
    <div class="album">{track.album?.title ?? ''}</div>
  {/if}

  <div class="row-actions" class:liked-show={player.isLiked(track)}>
    <LikeButton {track} size={15} testId={false} />
    <div class="pl-pop-wrap">
      <button
        class="btn-ghost act"
        title="Добавить в смешанный плейлист"
        onclick={(e) => {
          e.stopPropagation();
          plMenuOpen = !plMenuOpen;
        }}
      >
        <Plus size={14} />
      </button>
      {#if plMenuOpen}
        <div class="pl-pop liquid-glass" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
          {#each player.customPlaylists as pl}
            <button
              class="pl-pop-item"
              onclick={() => {
                player.addToCustomPlaylist(pl.id, track);
                plMenuOpen = false;
              }}
            >
              {pl.title}
            </button>
          {/each}
          {#if player.customPlaylists.length === 0}
            <div class="pl-pop-empty">Создай плейлист во вкладке «Плейлисты»</div>
          {/if}
          {#if track.source === 'spotify' && player.selectedPlaylist?.source === 'spotify'}
            <button
              class="pl-pop-item"
              onclick={() => {
                if (player.selectedPlaylist) player.removeFromSpotifyPlaylist(player.selectedPlaylist.id, track);
                plMenuOpen = false;
              }}
            >
              − Убрать из «{player.selectedPlaylist.title}»
            </button>
          {/if}
          {#if track.source === 'spotify' && player.spPlaylists.length > 0}
            <div class="pl-pop-empty" style="padding-top: 6px">Spotify:</div>
            {#each player.spPlaylists.slice(0, 15) as spl (spl.id)}
              <button
                class="pl-pop-item"
                onclick={() => {
                  player.addToSpotifyPlaylist(spl.id, track);
                  plMenuOpen = false;
                }}
              >
                ♥ {spl.title}
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
    {#if cloud.jamCode}
      <button
        class="btn-ghost act"
        style="width:auto;padding:0 6px;font-size:10.5px;font-weight:700"
        title="Добавить в очередь Jam"
        onclick={(e) => {
          e.stopPropagation();
          cloud.addToJamQueue(track);
        }}
      >
        + Jam
      </button>
    {/if}
    {#if player.addons.copy_track_name.enabled}
      <button class="btn-ghost act" class:anim-done={copied} title="Копировать название" onclick={copyName}>
        {#if copied}<Check size={14} />{:else}<Copy size={14} />{/if}
      </button>
    {/if}
    {#if track.cover_url && player.addons.cover_downloader.enabled}
      <button class="btn-ghost act" class:anim-drop={dlDrop} title="Скачать обложку" onclick={downloadCover}>
        <Download size={14} />
      </button>
    {/if}
    <button
      class="btn-ghost act"
      title="Поделиться ссылкой"
      onclick={(e) => {
        e.stopPropagation();
        player.shareTrack(track);
      }}
    >
      <Share2 size={14} />
    </button>
    <button
      class="btn-ghost act"
      title="Скачать трек"
      onclick={(e) => {
        e.stopPropagation();
        player.downloadTrack(track);
      }}
    >
      <ArrowDownToLine size={14} />
    </button>
    <button
      class="btn-ghost act"
      title="Добавить в очередь (следующим)"
      onclick={(e) => {
        e.stopPropagation();
        player.enqueueNext(track);
      }}
    >
      <ListPlus size={14} />
    </button>
    <button class="btn-ghost act" title="BetterInfo" onclick={openInfo}>
      <Info size={14} />
    </button>
  </div>

  <div class="dur-wrap">
    {#if track.play_count && track.play_count > 0}
      <span class="plays" title="{track.play_count.toLocaleString('ru-RU')} прослушиваний">▶ {formatPlays(track.play_count)}</span>
    {/if}
    <div class="dur">{formatTime(track.duration_ms / 1000)}</div>
  </div>
</div>

<style>
  .track-row {
    display: grid;
    grid-template-columns: 32px 44px 1.6fr 1fr 122px auto;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 13px;
    cursor: pointer;
    transition: background-color 0.14s ease, box-shadow 0.14s ease;
  }

  .track-row:hover {
    background: rgba(130, 154, 255, 0.08);
  }

  .track-row.active {
    background: rgba(130, 154, 255, 0.14);
    box-shadow: inset 0 0 0 1px rgba(130, 154, 255, 0.34);
  }

  .track-row.unavailable {
    opacity: 0.45;
  }

  .idx {
    font-size: 12px;
    color: var(--muted);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }

  .cover-box {
    position: relative;
    width: 40px;
    height: 40px;
    border-radius: 9px;
    overflow: hidden;
    background: var(--glass);
  }

  .cover-box img {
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
    color: var(--muted);
  }

  .play-ov {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.52);
    color: #fff;
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
    transition: opacity 0.14s ease;
  }

  .track-row:hover .play-ov {
    opacity: 1;
  }

  .info {
    min-width: 0;
  }

  .name-line {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .name {
    font-size: 14px;
    font-weight: 550;
    color: var(--ink);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ver {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
  }

  .artists {
    font-size: 12px;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    margin-top: 2px;
  }

  .album {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.45);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .album-link {
    background: none;
    border: none;
    padding: 0;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }

  .album-link:hover {
    color: rgb(var(--dw-b));
    text-decoration: underline;
  }

  .row-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    opacity: 0;
    transition: opacity 0.14s ease;
  }

  .track-row:hover .row-actions {
    opacity: 1;
  }

  .row-actions.liked-show {
    opacity: 1;
  }

  .art-btn {
    background: none;
    border: none;
    padding: 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .art-btn:hover {
    color: #fff;
    text-decoration: underline;
  }

  .pl-pop-wrap {
    position: relative;
  }

  .pl-pop {
    position: absolute;
    right: 0;
    bottom: 28px;
    min-width: 180px;
    border-radius: 12px;
    padding: 6px;
    z-index: 50;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .pl-pop-item {
    padding: 6px 10px;
    border-radius: 8px;
    border: none;
    background: transparent;
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
  }

  .pl-pop-item:hover {
    background: rgba(255, 255, 255, 0.12);
  }

  .pl-pop-empty {
    padding: 6px 8px;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.55);
  }

  .act {
    width: 26px;
    height: 26px;
  }

  .dur-wrap {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    min-width: 52px;
  }

  .plays {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.45);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .dur {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
    text-align: right;
    font-variant-numeric: tabular-nums;
    min-width: 38px;
  }
</style>
