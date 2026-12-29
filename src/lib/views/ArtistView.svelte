<script lang="ts">
  import { ArrowLeft, Play, Loader2, Heart, Check, ChevronRight, ChevronLeft, X, ZoomIn } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, type ArtistDetail, type ArtistReleaseCard } from '../stores/player.svelte';
  import { achievements } from '../stores/achievements.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  type Platform = 'spotify' | 'yandex' | 'soundcloud';

  const PLATFORMS: { id: Platform; label: string; name: string }[] = [
    { id: 'spotify', label: 'SP', name: 'Spotify' },
    { id: 'yandex', label: 'ЯМ', name: 'Яндекс Музыка' },
    { id: 'soundcloud', label: 'SC', name: 'SoundCloud' },
  ];

  let detail = $state<ArtistDetail | null>(null);
  let activePlatform = $state<Platform>('yandex');
  let baseArtistName = $state<string>('');
  let loading = $state(false);
  let switchLoading = $state(false);
  let switchError = $state<string | null>(null);
  let unavailable = $state<Partial<Record<Platform, string>>>({});
  let followBusy = $state(false);
  let showAllTracks = $state(false);
  let albumSort = $state<'popular' | 'date_desc' | 'date_asc'>('popular');
  let releaseIdx = $state(0);
  const bi = $derived(player.addons.betterinfo);

  const featuredReleases = $derived(detail?.featured_releases ?? []);
  const activeRelease = $derived(featuredReleases[releaseIdx] ?? featuredReleases[0] ?? null);
  const similarArtists = $derived(detail?.similar_artists ?? []);

  let photoIdx = $state<number | null>(null);
  const artistPhotos = $derived.by(() => {
    const out: string[] = [];
    const push = (u?: string | null) => {
      if (!u) return;
      const hi = u.replace(/\/\d+x\d+$/, '/1000x1000').replace('400x400', '1000x1000');
      if (!out.includes(hi)) out.push(hi);
    };
    for (const p of detail?.photos ?? []) push(p);
    push(detail?.cover_url);
    return out;
  });

  function onLightboxKey(e: KeyboardEvent) {
    if (photoIdx === null) return;
    if (e.key === 'Escape') {
      e.stopPropagation();
      photoIdx = null;
    } else if (e.key === 'ArrowRight' && artistPhotos.length > 1) {
      photoIdx = (photoIdx + 1) % artistPhotos.length;
    } else if (e.key === 'ArrowLeft' && artistPhotos.length > 1) {
      photoIdx = (photoIdx - 1 + artistPhotos.length) % artistPhotos.length;
    }
  }

  function formatReleaseDate(raw?: string): string {
    if (!raw) return '';
    const m = raw.match(/^(\d{4})-(\d{2})-(\d{2})/);
    if (!m) return raw;
    const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
    if (Number.isNaN(d.getTime())) return raw;
    const now = new Date();
    const today = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const diffDays = Math.round((d.getTime() - today.getTime()) / 86_400_000);
    if (diffDays === 0) return 'Сегодня';
    if (diffDays === -1) return 'Вчера';
    if (diffDays === 1) return 'Завтра';
    return d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function nextRelease() {
    if (featuredReleases.length <= 1) return;
    releaseIdx = (releaseIdx + 1) % featuredReleases.length;
  }

  function playFeaturedRelease(rel: ArtistReleaseCard) {
    if (rel.upcoming) return;
    if (rel.track) {
      player.playTrack(rel.track, [rel.track], 0);
      return;
    }
    if (rel.source === 'yandex') {
      player.openAlbum(rel.id);
      return;
    }
    const matchingTrack = detail?.top_tracks.find(
      (t) =>
        t.album?.id === rel.id ||
        t.title.toLowerCase() === rel.title.toLowerCase()
    );
    if (matchingTrack) {
      player.playTrack(matchingTrack, detail?.top_tracks ?? [matchingTrack], 0);
    } else {
      player.openAlbum(rel.id);
    }
  }

  const sortedAlbums = $derived.by(() => {
    const list = detail?.albums ?? [];
    if (albumSort === 'popular' || list.length <= 1) return list;
    return [...list].sort((a, b) => {
      const ya = a.year ?? 0;
      const yb = b.year ?? 0;
      return albumSort === 'date_desc' ? yb - ya : ya - yb;
    });
  });

  const isFollowed = $derived(detail ? player.isArtistFollowed(detail.source, detail.id) : false);
  const canFollowCurrent = $derived.by(() => {
    if (!detail) return false;
    if (detail.source === 'yandex') return !!player.settings?.yandex_token?.trim();
    if (detail.source === 'soundcloud') return !!player.settings?.soundcloud_oauth_token?.trim();
    return hasSpotifyAuth;
  });

  async function onFollowClick() {
    if (!detail || followBusy || !canFollowCurrent) return;
    followBusy = true;
    try {
      await player.toggleFollowArtist({
        id: detail.id,
        name: detail.name,
        cover_url: detail.cover_url,
        source: detail.source,
      });
    } finally {
      followBusy = false;
    }
  }

  const platformCache = new Map<string, ArtistDetail | 'not_found'>();
  let reqSeq = 0;

  const hasSpotifyAuth = $derived(
    !!(
      player.spAccount ||
      player.settings?.spotify_access_token?.trim() ||
      player.settings?.spotify_sp_dc?.trim() ||
      player.settings?.spotify_refresh_token?.trim()
    )
  );

  function unavailableReason(p: Platform): string | null {
    if (p === 'spotify' && !hasSpotifyAuth && player.selectedArtist?.source !== 'spotify') {
      return 'Войдите в Spotify';
    }
    return unavailable[p] ?? null;
  }

  $effect(() => {
    const sel = player.selectedArtist;
    if (!sel) return;
    const seq = ++reqSeq;
    activePlatform = sel.source;
    baseArtistName = '';
    switchError = null;
    switchLoading = false;
    unavailable = {};
    showAllTracks = false;
    releaseIdx = 0;

    const cacheKey = `${sel.source}:${sel.id}:${sel.source}`;
    const cached = platformCache.get(cacheKey);
    if (cached && cached !== 'not_found') {
      detail = cached;
      baseArtistName = cached.name;
      loading = false;
      return;
    }

    loading = true;
    detail = null;
    invoke<ArtistDetail>('get_artist_detail', {
      source: sel.source,
      artistId: sel.id,
    })
      .then((res) => {
        if (seq !== reqSeq) return;
        platformCache.set(cacheKey, res);
        detail = res;
        baseArtistName = res.name;
      })
      .catch((e) => {
        if (seq !== reqSeq) return;
        player.showToast(`Ошибка загрузки артиста: ${e}`);
      })
      .finally(() => {
        if (seq === reqSeq) loading = false;
      });
  });

  async function selectPlatform(p: Platform) {
    const sel = player.selectedArtist;
    if (!sel || p === activePlatform) return;
    if (unavailableReason(p)) return;

    const seq = ++reqSeq;
    activePlatform = p;
    switchError = null;
    showAllTracks = false;
    releaseIdx = 0;

    const cacheKey = `${sel.source}:${sel.id}:${p}`;
    const cached = platformCache.get(cacheKey);
    if (cached === 'not_found') {
      unavailable = {
        ...unavailable,
        [p]: p === 'spotify' ? 'Нет в Spotify' : p === 'yandex' ? 'Нет в Яндекс Музыке' : 'Нет в SoundCloud',
      };
      switchError = `Артист не найден на площадке ${PLATFORMS.find((x) => x.id === p)?.name ?? p}`;
      return;
    }
    if (cached) {
      detail = cached;
      switchLoading = false;
      return;
    }

    switchLoading = true;
    try {
      const res = await invoke<ArtistDetail | null>('get_artist_detail_platform', {
        artistId: sel.id,
        source: sel.source,
        platform: p,
        artistName: baseArtistName || detail?.name || null,
      });
      if (seq !== reqSeq) return;
      if (!res) {
        platformCache.set(cacheKey, 'not_found');
        const notFoundMsg =
          p === 'spotify' ? 'Нет в Spotify' : p === 'yandex' ? 'Нет в Яндекс Музыке' : 'Нет в SoundCloud';
        unavailable = { ...unavailable, [p]: notFoundMsg };
        switchError = `Артист не найден на площадке ${PLATFORMS.find((x) => x.id === p)?.name ?? p}`;
        return;
      }
      platformCache.set(cacheKey, res);
      detail = res;
    } catch (e) {
      if (seq !== reqSeq) return;
      const msg = String(e);
      if (msg.includes('AUTH_REQUIRED:Spotify')) {
        unavailable = { ...unavailable, spotify: 'Войдите в Spotify' };
        switchError = 'Войдите в Spotify в настройках, чтобы открыть профиль';
      } else {
        switchError = `Не удалось загрузить данные (${PLATFORMS.find((x) => x.id === p)?.label ?? p}): ${msg}`;
      }
    } finally {
      if (seq === reqSeq) switchLoading = false;
    }
  }
</script>

<div class="artist-view">
  {#if loading}
    <div class="loading">Загрузка профиля артиста...</div>
  {:else if detail}
    <div class="artist-layout" class:has-rail={featuredReleases.length > 0 || similarArtists.length > 0}>
      <div class="artist-main">
    <div class="art-hero liquid-glass" class:is-switching={switchLoading}>
      <button
        type="button"
        class="cov"
        class:clickable={artistPhotos.length > 0}
        disabled={artistPhotos.length === 0}
        onclick={() => { if (artistPhotos.length > 0) { photoIdx = 0; achievements.recordEvent('artist_photo'); } }}
        title={artistPhotos.length > 1 ? `Открыть фото (${artistPhotos.length})` : 'Открыть фото'}
      >
        {#if detail.cover_url}
          <img src={detail.cover_url} alt={detail.name} />
        {:else}
          <div class="no-cov">♪</div>
        {/if}
        {#if artistPhotos.length > 0}
          <span class="cov-zoom"><ZoomIn size={20} /></span>
        {/if}
        {#if artistPhotos.length > 1}
          <span class="cov-count">{artistPhotos.length} фото</span>
        {/if}
      </button>
      <div class="meta">
        <div class="kicker-row">
          <div class="kicker">
            {detail.source === 'yandex'
              ? 'ЯНДЕКС МУЗЫКА • АРТИСТ'
              : detail.source === 'spotify'
                ? 'SPOTIFY • АРТИСТ'
                : 'SOUNDCLOUD • АРТИСТ'}
          </div>
          <div class="plat-pills" role="tablist" aria-label="Площадка артиста">
            {#each PLATFORMS as p}
              {@const reason = unavailableReason(p.id)}
              <button
                type="button"
                class="plat-pill p-{p.id}"
                class:active={activePlatform === p.id}
                disabled={!!reason}
                title={reason ?? `Открыть профиль в ${p.name}`}
                onclick={() => selectPlatform(p.id)}
              >
                {p.label}
              </button>
            {/each}
            {#if switchLoading}
              <span class="plat-spin" title="Загрузка..."><Loader2 size={14} class="spin" /></span>
            {/if}
          </div>
        </div>

        {#if switchError}
          <div class="switch-err">{switchError}</div>
        {/if}

        <h1>{detail.name}</h1>

        {#if detail.source === 'spotify'}
          {#if detail.monthly_listeners || detail.followers}
            <p class="sub">
              {#if detail.monthly_listeners}
                {detail.monthly_listeners.toLocaleString('ru-RU')} слушателей в месяц
              {/if}
              {#if detail.monthly_listeners && detail.followers} • {/if}
              {#if detail.followers}
                {detail.followers.toLocaleString('ru-RU')} подписчиков
              {/if}
            </p>
          {/if}
        {:else if detail.source === 'yandex'}
          {#if detail.monthly_listeners || (bi.enabled && bi.artistGenres && detail.genres.length > 0)}
            <p class="sub">
              {#if detail.monthly_listeners}
                {detail.monthly_listeners.toLocaleString('ru-RU')} слушателей в месяц
              {/if}
              {#if detail.monthly_listeners && bi.enabled && bi.artistGenres && detail.genres.length > 0} • {/if}
              {#if bi.enabled && bi.artistGenres && detail.genres.length > 0}
                {detail.genres.join(' • ')}
              {/if}
            </p>
          {/if}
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
        <div class="hero-actions-row">
          {#if detail.top_tracks.length > 0}
            <button
              class="play-all"
              onclick={() => detail && player.playTrack(detail.top_tracks[0], detail.top_tracks, 0)}
            >
              <Play size={16} fill="currentColor" /> Слушать популярное
            </button>
          {/if}
          <button
            type="button"
            class="follow-btn p-{detail.source}"
            onclick={() => detail && player.startArtistWave(detail.name, detail.top_tracks)}
            title="Запустить бесконечную волну по трекам артиста"
          >
            <Play size={15} />
            <span>Волна по артисту</span>
          </button>
          {#if detail.source === 'soundcloud'}
            <button
              type="button"
              class="follow-btn p-soundcloud"
              onclick={() => detail && player.openAlbum(`sc_likes:${detail.id}`)}
              title="Открыть и слушать публичные лайки этого пользователя SoundCloud"
            >
              <Heart size={15} />
              <span>Лайки пользователя</span>
            </button>
          {/if}
          <button
            type="button"
            class="follow-btn p-{detail.source}"
            class:followed={isFollowed}
            disabled={followBusy || !canFollowCurrent}
            title={!canFollowCurrent
              ? `Войдите в ${detail.source === 'yandex' ? 'Яндекс Музыку' : detail.source === 'spotify' ? 'Spotify' : 'SoundCloud'}`
              : isFollowed
                ? 'Убрать подписку / открепить'
                : 'Подписаться / закрепить артиста'}
            onclick={onFollowClick}
          >
            {#if isFollowed}
              <Check size={15} />
            {:else}
              <Heart size={15} />
            {/if}
            <span>
              {#if detail.source === 'yandex'}
                {isFollowed ? 'В закрепе ЯМ' : 'Закрепить в ЯМ'}
              {:else if detail.source === 'spotify'}
                {isFollowed ? 'Вы подписаны' : 'Follow в Spotify'}
              {:else}
                {isFollowed ? 'Вы подписаны' : 'Подписаться в SC'}
              {/if}
            </span>
          </button>
        </div>
      </div>
    </div>

    {#if detail.top_tracks.length > 0}
      {@const visibleTracks = showAllTracks ? detail.top_tracks : detail.top_tracks.slice(0, 15)}
      <section class="sec">
        <div class="sec-head-row">
          <h2>Популярные треки ({detail.top_tracks.length})</h2>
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
        <div class="sec-head-row">
          <h2>{detail.source === 'soundcloud' ? 'Альбомы и плейлисты' : 'Альбомы и синглы'} ({detail.albums.length})</h2>
          <div class="sort-pills">
            <button
              type="button"
              class="sort-pill"
              class:active={albumSort === 'popular'}
              onclick={() => (albumSort = 'popular')}
            >Популярные</button>
            <button
              type="button"
              class="sort-pill"
              class:active={albumSort === 'date_desc'}
              onclick={() => (albumSort = 'date_desc')}
            >Сначала новые</button>
            <button
              type="button"
              class="sort-pill"
              class:active={albumSort === 'date_asc'}
              onclick={() => (albumSort = 'date_asc')}
            >Сначала старые</button>
          </div>
        </div>
        <div class="alb-grid">
          {#each sortedAlbums as al}
            <button class="alb-card liquid-glass" onclick={() => player.openAlbum(al.id)}>
              <div class="alb-cov">
                {#if al.cover_url}
                  <img src={al.cover_url} alt={al.title} loading="lazy" />
                {:else}
                  <div class="no-cov">♪</div>
                {/if}
              </div>
              <div class="alb-t">{al.title}</div>
              <div class="alb-s">
                {detail.source === 'soundcloud' && al.genre
                  ? `${al.genre}${al.year ? ` • ${al.year}` : ''}`
                  : (al.year ?? '')}
              </div>
            </button>
          {/each}
        </div>
      </section>
    {/if}
      </div>

      {#if featuredReleases.length > 0 || similarArtists.length > 0}
        <aside class="artist-rail">
          {#if activeRelease}
            <div class="rail-card release-card liquid-glass">
              <div class="rail-head">
                <span class="rail-title">{activeRelease.upcoming ? 'Скоро выйдет' : 'Новый релиз'}</span>
                {#if featuredReleases.length > 1}
                  <button type="button" class="rail-next" onclick={nextRelease} title="Следующий релиз">
                    <ChevronRight size={16} />
                  </button>
                {/if}
              </div>

              <button
                type="button"
                class="rel-cov-btn"
                disabled={activeRelease.upcoming}
                onclick={() => playFeaturedRelease(activeRelease)}
              >
                {#if activeRelease.cover_url}
                  <img src={activeRelease.cover_url} alt={activeRelease.title} />
                {:else}
                  <div class="no-cov">♪</div>
                {/if}
                {#if activeRelease.upcoming}
                  <span class="soon-badge">СКОРО</span>
                {/if}
              </button>

              <div class="rel-name" title={activeRelease.title}>{activeRelease.title}</div>
              <div class="rel-artist">{activeRelease.artist_name}</div>
              <div class="rel-meta">
                {activeRelease.release_type}
                {#if activeRelease.release_date}
                  • {formatReleaseDate(activeRelease.release_date)}
                {/if}
              </div>

              <button
                type="button"
                class="rel-play-btn"
                disabled={activeRelease.upcoming}
                onclick={() => playFeaturedRelease(activeRelease)}
              >
                {#if activeRelease.upcoming}
                  Скоро выйдет
                {:else}
                  <Play size={14} fill="currentColor" /> Слушать
                {/if}
              </button>

              {#if featuredReleases.length > 1}
                <div class="rel-dots">
                  {#each featuredReleases as _, idx}
                    <button
                      type="button"
                      class="rel-dot"
                      class:active={idx === releaseIdx}
                      aria-label={`Релиз ${idx + 1}`}
                      onclick={() => (releaseIdx = idx)}
                    ></button>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

          {#if similarArtists.length > 0}
            <div class="rail-card similar-card liquid-glass">
              <div class="rail-head">
                <span class="rail-title">Похожие артисты</span>
              </div>
              <div class="sim-grid">
                {#each similarArtists as sa}
                  <button
                    type="button"
                    class="sim-item"
                    onclick={() => detail && player.openArtist(detail.source, sa.id)}
                  >
                    <div class="sim-av">
                      {#if sa.cover_url}
                        <img src={sa.cover_url} alt={sa.name} loading="lazy" />
                      {:else}
                        <div class="no-cov">♪</div>
                      {/if}
                    </div>
                    <span class="sim-name">{sa.name}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </aside>
      {/if}
    </div>
  {/if}
</div>

<svelte:window onkeydown={onLightboxKey} />

{#if photoIdx !== null && artistPhotos[photoIdx]}
  <div
    class="photo-lightbox"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={() => (photoIdx = null)}
    onkeydown={onLightboxKey}
  >
    <button type="button" class="lb-close" onclick={() => (photoIdx = null)} title="Закрыть (Esc)">
      <X size={20} />
    </button>
    {#if artistPhotos.length > 1}
      <button
        type="button"
        class="lb-nav lb-prev"
        onclick={(e) => { e.stopPropagation(); photoIdx = ((photoIdx ?? 0) - 1 + artistPhotos.length) % artistPhotos.length; }}
        title="Предыдущее фото"
      >
        <ChevronLeft size={24} />
      </button>
    {/if}
    <div class="lb-stage" role="presentation" onclick={(e) => e.stopPropagation()}>
      <img class="lb-img" src={artistPhotos[photoIdx]} alt={detail?.name ?? 'Фото'} />
      {#if artistPhotos.length > 1}
        <div class="lb-counter">{photoIdx + 1} / {artistPhotos.length}</div>
        <div class="lb-thumbs">
          {#each artistPhotos as p, idx}
            <button
              type="button"
              class="lb-thumb"
              class:active={idx === photoIdx}
              onclick={() => (photoIdx = idx)}
            >
              <img src={p} alt="" />
            </button>
          {/each}
        </div>
      {/if}
    </div>
    {#if artistPhotos.length > 1}
      <button
        type="button"
        class="lb-nav lb-next"
        onclick={(e) => { e.stopPropagation(); photoIdx = ((photoIdx ?? 0) + 1) % artistPhotos.length; }}
        title="Следующее фото"
      >
        <ChevronRight size={24} />
      </button>
    {/if}
  </div>
{/if}

<style>
  .artist-view { display: flex; flex-direction: column; gap: 20px; }
  .back { width: fit-content; gap: 6px; padding: 6px 12px; font-size: 13px; }
  .art-hero { border-radius: 20px; padding: 24px; display: flex; align-items: center; gap: 24px; transition: opacity 0.18s ease; }
  .sort-pills { display: inline-flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .sort-pill {
    height: 26px; padding: 0 11px; border-radius: 999px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.72);
    font-size: 12px; font-weight: 500; cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
  }
  .sort-pill:hover { background: rgba(255, 255, 255, 0.1); color: #fff; }
  .sort-pill.active {
    background: rgba(255, 255, 255, 0.92);
    color: #111;
    border-color: transparent;
  }
  .art-hero.is-switching .meta > h1,
  .art-hero.is-switching .sub,
  .art-hero.is-switching .bi-stats,
  .art-hero.is-switching .desc { opacity: 0.55; }
  .cov {
    position: relative;
    padding: 0;
    border: none;
    width: 150px; height: 150px; border-radius: 50%; overflow: hidden; flex-shrink: 0;
    background: rgba(255,255,255,0.06); box-shadow: 0 18px 46px rgba(0,0,0,0.55);
  }
  .cov.clickable { cursor: pointer; }
  .cov-zoom {
    position: absolute; inset: 0; display: flex; align-items: center; justify-content: center;
    background: rgba(0,0,0,0.45); color: #fff; opacity: 0; transition: opacity 0.18s ease;
  }
  .cov.clickable:hover .cov-zoom { opacity: 1; }
  .cov-count {
    position: absolute; bottom: 8px; left: 50%; transform: translateX(-50%);
    padding: 2px 8px; border-radius: 999px; font-size: 10.5px; font-weight: 700;
    background: rgba(12, 14, 22, 0.78); color: #fff; border: 1px solid rgba(255,255,255,0.18);
    white-space: nowrap;
  }
  .photo-lightbox {
    position: fixed; inset: 0; z-index: 9000;
    background: rgba(6, 8, 14, 0.88); -webkit-backdrop-filter: blur(22px); backdrop-filter: blur(22px);
    display: flex; align-items: center; justify-content: center; padding: 32px;
  }
  .lb-stage { display: flex; flex-direction: column; align-items: center; gap: 14px; max-width: 90vw; max-height: 90vh; }
  .lb-img {
    max-width: min(82vw, 760px); max-height: 74vh; border-radius: 18px; object-fit: contain;
    box-shadow: 0 24px 64px rgba(0,0,0,0.75);
  }
  .lb-counter { font-size: 12.5px; font-weight: 700; color: rgba(255,255,255,0.75); }
  .lb-thumbs { display: flex; gap: 8px; flex-wrap: wrap; justify-content: center; max-width: 80vw; }
  .lb-thumb {
    width: 46px; height: 46px; border-radius: 10px; overflow: hidden; padding: 0;
    border: 2px solid transparent; background: rgba(255,255,255,0.08); cursor: pointer; opacity: 0.65;
  }
  .lb-thumb.active { border-color: #fff; opacity: 1; }
  .lb-thumb img { width: 100%; height: 100%; object-fit: cover; }
  .lb-close, .lb-nav {
    position: fixed; width: 42px; height: 42px; border-radius: 50%;
    border: 1px solid rgba(255,255,255,0.18); background: rgba(20, 22, 32, 0.8);
    color: #fff; display: flex; align-items: center; justify-content: center; cursor: pointer;
  }
  .lb-close { top: 22px; right: 24px; }
  .lb-prev { left: 24px; top: 50%; transform: translateY(-50%); }
  .lb-next { right: 24px; top: 50%; transform: translateY(-50%); }
  .lb-close:hover, .lb-nav:hover { background: rgba(255,255,255,0.18); }
  .cov img { width: 100%; height: 100%; object-fit: cover; }
  .no-cov { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 46px; }
  .meta { flex: 1; min-width: 0; }
  .kicker-row { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 10px; }
  .kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; color: rgb(var(--dw-b)); }
  .plat-pills { display: inline-flex; align-items: center; gap: 6px; }
  .plat-pill {
    height: 24px;
    padding: 0 10px;
    border-radius: 99px;
    border: 1px solid rgba(255,255,255,0.14);
    background: rgba(255,255,255,0.06);
    color: rgba(255,255,255,0.62);
    font-size: 11.5px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease, border-color 0.15s ease, transform 0.12s ease;
  }
  .plat-pill:hover:not(:disabled):not(.active) {
    background: rgba(255,255,255,0.14);
    color: #fff;
  }
  .plat-pill.active.p-spotify {
    background: #1db954;
    border-color: #1db954;
    color: #08120b;
  }
  .plat-pill.active.p-yandex {
    background: #ffdb4d;
    border-color: #ffdb4d;
    color: #111;
  }
  .plat-pill.active.p-soundcloud {
    background: #fb923c;
    border-color: #fb923c;
    color: #180b04;
  }
  .plat-pill:disabled {
    opacity: 0.34;
    cursor: not-allowed;
  }
  .plat-spin { display: inline-flex; align-items: center; color: rgba(255,255,255,0.75); }
  .plat-spin :global(.spin) { animation: artSpin 0.8s linear infinite; }
  @keyframes artSpin { to { transform: rotate(360deg); } }
  .switch-err {
    margin-top: 6px;
    font-size: 12px;
    color: #fca5a5;
    background: rgba(239,68,68,0.12);
    border: 1px solid rgba(239,68,68,0.28);
    border-radius: 8px;
    padding: 5px 10px;
    width: fit-content;
  }
  .meta h1 { font-size: 28px; font-weight: 800; letter-spacing: -0.02em; margin-top: 4px; }
  .sub { font-size: 13px; color: rgba(255,255,255,0.7); margin-top: 4px; }
  .bi-stats { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 6px; font-size: 12px; color: rgba(255,255,255,0.62); }
  .desc {
    font-size: 12px; color: rgba(255,255,255,0.52); margin-top: 6px;
    display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .hero-actions-row {
    margin-top: 14px;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
  }
  .play-all {
    display: inline-flex; align-items: center; gap: 8px; padding: 10px 20px;
    border-radius: 99px; border: none; background: #fff; color: #0b0b12; font-weight: 700; font-size: 13px; font-family: inherit; cursor: pointer;
  }
  .follow-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 9px 16px;
    border-radius: 99px;
    border: 1px solid rgba(255,255,255,0.2);
    background: rgba(255,255,255,0.08);
    color: #fff;
    font-weight: 700;
    font-size: 12.5px;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.16s ease, border-color 0.16s ease, color 0.16s ease, transform 0.12s ease;
  }
  .follow-btn:hover:not(:disabled) {
    background: rgba(255,255,255,0.16);
    transform: translateY(-1px);
  }
  .follow-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }
  .follow-btn.followed.p-yandex {
    background: #ffdb4d;
    border-color: #ffdb4d;
    color: #111;
  }
  .follow-btn.followed.p-spotify {
    background: #1db954;
    border-color: #1db954;
    color: #08120b;
  }
  .follow-btn.followed.p-soundcloud {
    background: #fb923c;
    border-color: #fb923c;
    color: #180b04;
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

  .artist-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
    align-items: start;
  }
  .artist-layout.has-rail {
    grid-template-columns: minmax(0, 1fr) 268px;
  }
  .artist-main {
    display: flex;
    flex-direction: column;
    gap: 20px;
    min-width: 0;
  }
  .artist-rail {
    display: flex;
    flex-direction: column;
    gap: 16px;
    position: sticky;
    top: 12px;
  }
  .rail-card {
    border-radius: 20px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .rail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .rail-title {
    font-size: 15px;
    font-weight: 800;
  }
  .rail-next {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: none;
    background: rgba(255,255,255,0.08);
    color: rgba(255,255,255,0.8);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .rail-next:hover {
    background: rgba(255,255,255,0.16);
    color: #fff;
  }
  .rel-cov-btn {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 14px;
    overflow: hidden;
    border: none;
    padding: 0;
    background: rgba(255,255,255,0.06);
    cursor: pointer;
  }
  .rel-cov-btn:disabled { cursor: default; }
  .rel-cov-btn img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .soon-badge {
    position: absolute;
    top: 10px;
    left: 10px;
    padding: 4px 9px;
    border-radius: 99px;
    background: rgba(139, 92, 246, 0.92);
    color: #fff;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.05em;
  }
  .rel-name {
    font-size: 18px;
    font-weight: 800;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rel-artist {
    font-size: 13px;
    color: rgba(255,255,255,0.72);
    margin-top: -4px;
  }
  .rel-meta {
    font-size: 12px;
    color: rgba(255,255,255,0.52);
    margin-top: -4px;
  }
  .rel-play-btn {
    margin-top: 4px;
    width: 100%;
    height: 40px;
    border-radius: 99px;
    border: none;
    background: #fff;
    color: #0b0b12;
    font-family: inherit;
    font-size: 13px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    cursor: pointer;
  }
  .rel-play-btn:disabled {
    background: rgba(255,255,255,0.14);
    color: rgba(255,255,255,0.65);
    cursor: not-allowed;
  }
  .rel-dots {
    display: flex;
    justify-content: center;
    gap: 6px;
    margin-top: 2px;
  }
  .rel-dot {
    width: 6px;
    height: 6px;
    border-radius: 99px;
    border: none;
    padding: 0;
    background: rgba(255,255,255,0.25);
    cursor: pointer;
    transition: width 0.16s ease, background-color 0.16s ease;
  }
  .rel-dot.active {
    width: 18px;
    background: #fff;
  }
  .sim-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .sim-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: none;
    padding: 4px 2px;
    color: #fff;
    font-family: inherit;
    cursor: pointer;
  }
  .sim-av {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    overflow: hidden;
    background: rgba(255,255,255,0.08);
  }
  .sim-av img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .sim-name {
    font-size: 11.5px;
    font-weight: 600;
    color: rgba(255,255,255,0.82);
    max-width: 100%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @media (max-width: 1080px) {
    .artist-layout.has-rail {
      grid-template-columns: minmax(0, 1fr);
    }
    .artist-rail {
      position: static;
      flex-direction: row;
      flex-wrap: wrap;
    }
    .rail-card {
      flex: 1 1 260px;
    }
  }
</style>
