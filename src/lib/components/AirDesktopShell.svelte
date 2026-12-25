<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, type Track } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { notifications } from '../stores/notifications.svelte';

  const BODY_HTML = '\n<aside><button class="brand" data-page="Главная" aria-label="Volna"><svg viewBox="50 65 2070 500" aria-hidden="true"><defs><clipPath id="letters"><path clip-rule="evenodd" d="\nM87 244 Q72 211 137 213 C218 209 222 232 267 300 L326 399 Q355 435 384 397 L458 274 Q502 201 599 216 Q627 220 602 243 C538 303 490 465 424 501 C384 526 284 532 236 471 Z\nM540 382 C540 262 650 206 778 207 C930 201 1026 254 1026 357 C1026 482 916 518 784 518 C637 523 540 491 540 382 Z\nM566 385 C633 337 690 338 773 371 S919 420 983 370 C1011 345 993 311 967 317 C882 337 829 290 752 290 C680 284 596 322 566 385 Z\nM571 396 C648 363 719 391 820 439 C717 459 613 464 571 396 Z\nM1034 148 Q1034 103 1078 104 H1109 Q1151 104 1151 147 L1150 378 Q1150 427 1197 429 Q1232 430 1232 457 V487 Q1232 515 1199 515 H1136 Q1037 514 1037 394 Z\nM1239 344 Q1239 209 1409 209 H1454 Q1637 209 1635 351 L1634 482 Q1634 515 1600 515 H1567 Q1532 515 1532 480 V351 Q1532 292 1470 292 H1399 Q1334 292 1334 352 V480 Q1334 515 1300 515 H1276 Q1242 515 1242 483 Z\nM1659 246 Q1659 216 1693 216 L1923 214 Q2077 214 2077 364 L2076 410 Q2076 515 1963 515 H1764 Q1646 515 1646 419 Q1646 326 1784 326 H1937 Q1963 326 1963 306 Q1963 282 1922 282 H1687 Q1659 282 1659 259 Z\nM1745 411 Q1745 366 1810 366 H1948 Q1969 366 1969 391 Q1969 454 1886 454 H1813 Q1745 454 1745 411 Z"/></clipPath></defs><image width="2172" height="724" clip-path="url(#letters)" href="/brand/wordmark-dark.jpg" preserveAspectRatio="xMidYMid slice"/></svg></button><div id="railScroll"><nav id="nav"></nav><hr><div id="shelf"></div><section id="pins"><h3>Закреплённые артисты</h3><div id="artists"></div></section></div><div id="account"></div><button id="settings" style="margin-top:auto"></button></aside>\n<main><header><div class="flex" id="historyBtns"></div><label id="find"><input id="query" role="combobox" aria-controls="hintBox" aria-expanded="false" aria-autocomplete="list" autocomplete="off" placeholder="Трек, артист, альбом, плейлист"></label><button id="pace" title="Сменить режим анимации">Кино · 1×</button><button class="jam" id="jam">Volna Jam <span class="faces flex" id="people"></span></button></header>\n<div class="hero" id="hero"><div id="wavePanel"><div class="waveName"><div class="eq"><i></i><i></i><i></i><i></i><i></i></div>Моя волна</div><div id="showcase"></div><div id="moods"></div><div id="sources"></div><div class="waveKeys"><button data-act="prev" id="wavePrev" title="Предыдущий трек"></button><button id="listen" aria-label="Слушать"></button><button data-act="next" id="waveNext" title="Следующий трек"></button><button id="shake" data-act="flow" title="Встряхнуть волну" aria-label="Встряхнуть волну"></button></div></div><div class="mist" id="fog0"></div><div class="mist" id="fog1"></div><div id="fan"></div></div>\n<div id="edition"></div><div id="content"></div></main>\n<footer><div class="record flex"><div id="now" class="flex"></div></div><div class="deck"><div class="controls flex"><button id="like" title="Нравится" aria-label="Нравится"></button><button id="shuffle" title="Перемешать"></button><button id="prev" title="Назад"></button><button class="round" id="play" title="Пуск / пауза"></button><button id="next" title="Далее"></button><button id="repeat" title="Повтор"></button><button id="dislike" title="Не нравится" aria-label="Не нравится"></button></div><div class="timeline flex"><span id="time"></span><div class="wave" id="wave"><input type="range" min="0" id="seek" aria-label="Перемотка"></div><span id="end"></span></div></div><div class="sound flex"><div id="extras" class="flex"></div><button id="flac" data-act="eq" title="Эквалайзер и качество звука">FLAC</button><button id="smallPlayer" data-act="mini" title="Мини-плеер"></button><button id="queue" title="Очередь"></button><button id="mute" title="Звук"></button><input id="volume" aria-label="Громкость" type="range" value="65"><output id="level"></output><button id="more" title="Дополнительно">•••</button></div></footer>\n<div id="hintBox" role="listbox" hidden></div><div id="undoBar" hidden></div><dialog id="modal"></dialog>\n';

  let hostEl: HTMLDivElement | undefined = $state();
  let linkEl: HTMLLinkElement | null = null;
  let scriptEl: HTMLScriptElement | null = null;
  let lastTrackListRef: Track[] = [];
  let recentTracks = $state.raw<Track[]>([]);
  let chartTracks = $state.raw<Track[]>([]);

  function fixCoverUrl(u?: string): string | undefined {
    if (!u) return undefined;
    let out = u.trim();
    if (!out) return undefined;
    if (out.startsWith('//')) out = 'https:' + out;
    out = out.replace('%%', '400x400');
    return out;
  }

  function toEngineTrack(t: Track) {
    const liked = player.likedIds.has(`${t.source}:${t.id}`);
    return {
      ...t,
      cover_url: fixCoverUrl(t.cover_url),
      __liked: liked,
      artist: t.artists?.map((a) => a.name).filter(Boolean).join(', ') || 'Исполнитель',
    };
  }

  async function fetchLiveExtras() {
    try {
      const rec = await invoke<Track[]>('get_recent_tracks', { limit: 12 });
      if (Array.isArray(rec)) recentTracks = rec;
    } catch {}
    for (const base of ['https://eu.volnamusic.online', 'https://ru.volnamusic.online']) {
      try {
        const r = await fetch(`${base}/music/chart?genre=all`);
        if (!r.ok) continue;
        const d = await r.json();
        if (Array.isArray(d?.tracks) && d.tracks.length > 0) {
          chartTracks = d.tracks.map((x: any) => ({
            id: String(x.id || ''),
            source: 'soundcloud' as const,
            title: String(x.title || 'Без названия'),
            artists: Array.isArray(x.artists) && x.artists.length
              ? x.artists
              : [{ id: '', name: String(x.artist || 'Исполнитель') }],
            cover_url: fixCoverUrl(x.cover_url),
            duration_ms: Number(x.duration_ms || 180000),
            available: true,
          }));
          break;
        }
      } catch {}
    }
  }

  onMount(() => {
    document.body.classList.add('dark');
    document.body.dataset.skin = '0';
    document.body.dataset.look = '1';
    document.body.dataset.orbit = '1';

    linkEl = document.createElement('link');
    linkEl.rel = 'stylesheet';
    linkEl.href = '/air-desktop.css';
    document.head.appendChild(linkEl);

    if (player.waveTracks.length === 0) {
      player.loadWave({ autoPlay: false });
    }
    fetchLiveExtras();

    (window as any).__volnaBridge = {
      playTrack(t: Track, list?: Track[], idx?: number) {
        if (t) player.playTrack(t, list && list.length ? list : [t], idx ?? 0, false);
      },
      playIndex(idx: number) {
        const list = (window as any).__airRealTracks as Track[] | undefined;
        const t = list?.[idx];
        if (t) player.playTrack(t, list, idx, player.isWaveMode);
      },
      togglePlay() {
        if (!player.currentTrack && player.waveTracks.length > 0) {
          player.playTrack(player.waveTracks[0], player.waveTracks, 0, true);
        } else {
          player.togglePlay();
        }
      },
      next() { player.next(); },
      prev() { player.prev(); },
      like() { if (player.currentTrack) player.toggleLike(player.currentTrack); },
      dislike() { player.dislikeCurrentTrack(); },
      toggleShuffle() {
        player.shuffle = !player.shuffle;
        player.showToast(`Шафл: ${player.shuffle ? 'вкл' : 'выкл'}`);
      },
      cycleRepeat() {
        player.repeat = player.repeat === 'none' ? 'all' : player.repeat === 'all' ? 'one' : 'none';
        player.showToast(`Повтор: ${player.repeat === 'none' ? 'выкл' : player.repeat === 'all' ? 'плейлист' : 'трек'}`);
      },
      seek(sec: number) { player.seek(sec); },
      volume(v: number) { player.setVolume(v); },
      loadWave(autoPlay = true, mood?: string) { player.loadWave({ autoPlay, mood }); },
      startArtistWave(name: string) { player.startArtistWave(name); },
      openSettings() { player.openSettings('addons'); },
      openBug() { cloud.bugReportOpen = true; },
      openJam() { cloud.jamDrawerOpen = !cloud.jamDrawerOpen; },
      openEq() { player.eqOpen = true; },
      openFullscreen() { if (player.currentTrack) player.fullscreenOpen = true; },
      openStage() { if (player.currentTrack) player.stageOpen = true; },
      openMini() { player.miniMode = true; },
      openQueue() { player.queueOpen = !player.queueOpen; },
      openNotifs() { notifications.togglePanel(); },
      openAchievements() { player.navigate('achievements'); },
      openCommunity() { player.navigate('community'); },
      openPlaylist(pl: any) {
        if (pl?.tracks && Array.isArray(pl.tracks) && pl.tracks.length > 0) {
          player.playTrack(pl.tracks[0], pl.tracks, 0, false);
        } else if (pl?.id) {
          player.openPlaylist(pl);
        }
      },
      async search(q: string) {
        try {
          const res = await invoke<{ yandex?: Track[]; soundcloud?: Track[]; spotify?: Track[] }>('search_all', { query: q });
          const merged = [
            ...(res?.yandex || []),
            ...(res?.soundcloud || []),
            ...(res?.spotify || []),
          ].map(toEngineTrack);
          if ((window as any).__airSyncSearch) {
            (window as any).__airSyncSearch(q, merged);
          }
        } catch {}
      },
      refreshAll() {
        player.loadWave({ autoPlay: false });
        fetchLiveExtras();
      },
    };

    scriptEl = document.createElement('script');
    scriptEl.src = '/air-desktop-engine.js';
    scriptEl.onload = () => {
      syncEngine(true);
    };
    document.body.appendChild(scriptEl);
  });

  function syncEngine(forceRender = false) {
    const fn = (window as any).__airSyncState;
    if (!fn) return;
    const wt = player.waveTracks.length ? player.waveTracks : player.queue;
    const ct = player.currentTrack;
    let tracksChanged = forceRender;
    if (wt.length > 0 && wt !== lastTrackListRef) {
      lastTrackListRef = wt;
      tracksChanged = true;
    }
    const list = ((window as any).__airRealTracks as Track[] | undefined) || wt;
    const curIdx = ct && list ? list.findIndex((t) => t.id === ct.id) : 0;

    fn({
      tracks: tracksChanged ? wt.map(toEngineTrack) : undefined,
      currentTrack: ct ? toEngineTrack(ct) : null,
      curIdx: curIdx >= 0 ? curIdx : 0,
      playing: player.isPlaying,
      shuffle: player.shuffle,
      repeat: player.repeat,
      sec: player.telemetry.position_sec,
      dur: player.telemetry.duration_sec,
      recent: recentTracks.map(toEngineTrack),
      chart: chartTracks.map(toEngineTrack),
      likesYm: player.likedYm.map(toEngineTrack),
      likesSp: player.likedSp.map(toEngineTrack),
      likesSc: player.likedSc.map(toEngineTrack),
      playlists: [
        ...player.customPlaylists.map((p) => ({ id: p.id, title: p.title, cover_url: fixCoverUrl(p.cover_url), tracks: p.tracks })),
        ...player.ymPlaylists.map((p) => ({ ...p, cover_url: fixCoverUrl(p.cover_url), source: 'yandex' })),
        ...player.spPlaylists.map((p) => ({ ...p, cover_url: fixCoverUrl(p.cover_url), source: 'spotify' })),
      ],
      pinnedArtists: [
        ...player.pinnedArtists,
        ...player.spPinnedArtists,
        ...player.scPinnedArtists,
      ].map((a) => ({ ...a, cover_url: fixCoverUrl(a.cover_url) })),
      queue: player.queue.map(toEngineTrack),
      jamMembers: cloud.jamMembers,
      user: cloud.user,
      skipRender: !tracksChanged && !forceRender,
    });
  }

  $effect(() => {
    void player.waveTracks;
    void player.currentTrack;
    void player.isPlaying;
    void player.shuffle;
    void player.repeat;
    void player.telemetry.position_sec;
    void player.telemetry.duration_sec;
    void player.likedYm;
    void player.likedSp;
    void player.likedSc;
    void player.ymPlaylists;
    void player.spPlaylists;
    void player.customPlaylists;
    void player.pinnedArtists;
    void player.spPinnedArtists;
    void player.scPinnedArtists;
    void player.queue;
    void recentTracks;
    void chartTracks;
    void cloud.jamMembers;
    syncEngine(false);
  });

  onDestroy(() => {
    linkEl?.remove();
    scriptEl?.remove();
    delete (window as any).__volnaBridge;
  });
</script>

<div
  class="air-root dark"
  class:playing={player.isPlaying}
  data-skin="0"
  data-look="1"
  data-orbit="1"
  bind:this={hostEl}
>
  {@html BODY_HTML}
</div>
