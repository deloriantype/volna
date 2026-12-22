<script lang="ts">
  import { onMount } from 'svelte';
  import { Users, Radio, Plus, Heart, Play, BookmarkPlus, Search, Send, Mail, MessageSquare, LogOut, Settings2, Trash2 } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';

  let subTab = $state<'popular' | 'recommended' | 'new'>('popular');
  let searchQ = $state('');
  let tagFilter = $state('');
  let jamInput = $state('');
  let serverOpen = $state(false);
  let serverInput = $state(cloud.apiUrl);

  // Auth modal
  let authOpen = $state(false);
  let authMode = $state<'login' | 'register'>('login');
  let email = $state('');
  let password = $state('');
  let username = $state('');
  let authErr = $state('');

  // Publish modal
  let pubOpen = $state(false);
  let pubPlaylistId = $state('');
  let pubDesc = $state('');
  let pubTags = $state('');
  let pubBusy = $state(false);

  const visiblePlaylists = $derived(
    subTab === 'recommended' ? cloud.recommendedPlaylists : cloud.playlists
  );

  onMount(() => {
    cloud.loadPlaylists('popular');
  });

  function switchTab(next: 'popular' | 'recommended' | 'new') {
    subTab = next;
    if (next === 'recommended') cloud.loadRecommended();
    else cloud.loadPlaylists(next, searchQ, tagFilter);
  }

  async function submitEmailAuth() {
    authErr = '';
    try {
      if (authMode === 'register') {
        await cloud.registerEmail(email, password, username);
      } else {
        await cloud.loginEmail(email, password);
      }
      authOpen = false;
    } catch (e) {
      authErr = String(e);
    }
  }

  async function submitPublish() {
    const pl = player.customPlaylists.find((p) => p.id === pubPlaylistId);
    if (!pl || pubBusy) return;
    pubBusy = true;
    try {
      await cloud.publishCustomPlaylist(pl, pubDesc, pubTags);
      pubOpen = false;
      pubDesc = '';
      pubTags = '';
      subTab = 'new';
    } catch (e) {
      player.showToast(String(e));
    } finally {
      pubBusy = false;
    }
  }

  function parseTags(raw: string): string[] {
    try {
      const a = JSON.parse(raw || '[]');
      return Array.isArray(a) ? a : [];
    } catch {
      return [];
    }
  }
</script>

<div class="comm-view">
  <div class="comm-hero liquid-glass">
    <div class="hero-left">
      <div class="kicker">VOLNA CLOUD • СОЦИАЛЬНЫЙ ХАБ</div>
      {#if cloud.user}
        <div class="user-row">
          <div class="u-av">
            {#if cloud.user.avatar_url}
              <img src={cloud.user.avatar_url} alt={cloud.user.username} />
            {:else}
              <span>{cloud.user.username.slice(0, 1).toUpperCase()}</span>
            {/if}
          </div>
          <div>
            <h1>{cloud.user.username}</h1>
            <div class="u-sub">Volna ID подключён • синхронизация ачивок и плейлистов</div>
          </div>
          <button type="button" class="sec-btn" onclick={() => cloud.logout()}>
            <LogOut size={14} /> Выйти
          </button>
        </div>
      {:else}
        <h1>Сообщество и Jam</h1>
        <div class="u-sub">
          Публикуй смешанные плейлисты, находи подборки других юзеров и слушайте музыку вместе в реальном времени.
        </div>
        <div class="hero-actions">
          <button type="button" class="cta" onclick={() => (authOpen = true)}>
            <Users size={15} /> Войти в Volna ID
          </button>
        </div>
      {/if}
    </div>

    <div class="jam-card">
      <div class="jam-title"><Radio size={15} /> Volna Jam</div>
      <div class="jam-desc">Совместное прослушивание как в Spotify</div>
      <div class="jam-row">
        <button type="button" class="cta sm" onclick={() => cloud.createJam()}>
          Создать комнату
        </button>
      </div>
      <div class="jam-join">
        <input bind:value={jamInput} placeholder="Код комнаты (ABC123)" />
        <button type="button" class="sec-btn" onclick={() => cloud.joinJam(jamInput)}>Войти</button>
      </div>
    </div>
  </div>

  <div class="toolbar">
    <div class="pills">
      <button class="pill" class:active={subTab === 'popular'} onclick={() => switchTab('popular')}>Популярные</button>
      <button class="pill" class:active={subTab === 'recommended'} onclick={() => switchTab('recommended')}>Для тебя</button>
      <button class="pill" class:active={subTab === 'new'} onclick={() => switchTab('new')}>Новые</button>
    </div>

    <div class="search-box">
      <Search size={14} />
      <input
        bind:value={searchQ}
        placeholder="Поиск плейлистов или тегов..."
        onkeydown={(e) => e.key === 'Enter' && cloud.loadPlaylists(subTab === 'new' ? 'new' : 'popular', searchQ, tagFilter)}
      />
    </div>

    <button
      type="button"
      class="cta sm"
      onclick={() => {
        if (!cloud.user) {
          authOpen = true;
          return;
        }
        pubPlaylistId = player.customPlaylists[0]?.id ?? '';
        pubOpen = true;
      }}
    >
      <Plus size={14} /> Опубликовать плейлист
    </button>

    <button type="button" class="sec-btn" onclick={() => (serverOpen = !serverOpen)} title="Адрес Cloudflare Worker">
      <Settings2 size={14} />
    </button>
  </div>

  {#if serverOpen}
    <div class="server-box liquid-glass">
      <span>Cloudflare Worker URL:</span>
      <input bind:value={serverInput} placeholder="https://volna-cloud.yourname.workers.dev" />
      <button type="button" class="sec-btn" onclick={() => { cloud.setApiUrl(serverInput); cloud.loadPlaylists('popular'); serverOpen = false; }}>
        Сохранить
      </button>
    </div>
  {/if}

  {#if cloud.loadingPlaylists}
    <div class="empty">Загрузка плейлистов сообщества...</div>
  {:else if visiblePlaylists.length === 0}
    <div class="empty">
      Плейлистов пока нет или сервер Cloudflare Worker ещё не привязан. Нажми на шестерёнку справа, чтобы указать URL воркера.
    </div>
  {:else}
    <div class="pl-grid">
      {#each visiblePlaylists as pl (pl.id)}
        <div class="pl-card liquid-glass">
          <div class="pl-cov">
            {#if pl.cover_url}
              <img src={pl.cover_url} alt={pl.title} loading="lazy" />
            {:else}
              <div class="no-cov">♫</div>
            {/if}
            <button type="button" class="pl-play" onclick={() => cloud.playCommunityPlaylist(pl.id)} title="Слушать">
              <Play size={18} fill="currentColor" />
            </button>
          </div>
          <div class="pl-title" title={pl.title}>{pl.title}</div>
          <div class="pl-author">от {pl.author_name} • {pl.track_count} треков</div>
          {#if pl.description}
            <div class="pl-desc">{pl.description}</div>
          {/if}
          {#if parseTags(pl.tags_json).length > 0}
            <div class="pl-tags">
              {#each parseTags(pl.tags_json) as tg}
                <button type="button" class="tag-chip" onclick={() => { tagFilter = tg; cloud.loadPlaylists('popular', searchQ, tg); }}>
                  #{tg}
                </button>
              {/each}
            </div>
          {/if}
          <div class="pl-foot">
            <button type="button" class="act-btn" onclick={() => cloud.toggleLikePlaylist(pl.id)}>
              <Heart size={13} /> {pl.likes_count}
            </button>
            <button type="button" class="act-btn" onclick={() => cloud.saveCommunityPlaylist(pl.id)} title="Сохранить к себе">
              <BookmarkPlus size={14} /> К себе
            </button>
            {#if cloud.user?.id === pl.author_id}
              <button type="button" class="act-btn danger" onclick={() => cloud.deletePlaylist(pl.id)} title="Удалить">
                <Trash2 size={13} />
              </button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if authOpen}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (authOpen = false)} onkeydown={(e) => e.key === 'Escape' && (authOpen = false)}>
    <div class="modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Вход в Volna ID</h2>
      <div class="oauth-btns">
        <button type="button" class="oauth-btn tg" onclick={() => cloud.startTelegramAuth()}>
          <Send size={15} /> Войти через Telegram-бота
        </button>
        <button type="button" class="oauth-btn dc" onclick={() => cloud.startDiscordAuth()}>
          <MessageSquare size={15} /> Войти через Discord
        </button>
      </div>
      {#if cloud.authPolling}
        <div class="poll-note">Ожидание подтверждения в Telegram / Discord...</div>
      {/if}
      <div class="sep-line">или по почте</div>
      <div class="mode-switch">
        <button type="button" class:active={authMode === 'login'} onclick={() => (authMode = 'login')}>Вход</button>
        <button type="button" class:active={authMode === 'register'} onclick={() => (authMode = 'register')}>Регистрация</button>
      </div>
      {#if authMode === 'register'}
        <input bind:value={username} placeholder="Никнейм" />
      {/if}
      <input type="email" bind:value={email} placeholder="Email" />
      <input type="password" bind:value={password} placeholder="Пароль (от 6 символов)" />
      {#if authErr}<div class="err">{authErr}</div>{/if}
      <button type="button" class="cta" onclick={submitEmailAuth}>
        <Mail size={14} /> {authMode === 'register' ? 'Создать аккаунт' : 'Войти'}
      </button>
    </div>
  </div>
{/if}

{#if pubOpen}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (pubOpen = false)} onkeydown={(e) => e.key === 'Escape' && (pubOpen = false)}>
    <div class="modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Опубликовать плейлист</h2>
      {#if player.customPlaylists.length === 0}
        <div class="err">Сначала создай смешанный плейлист во вкладке «Коллекция → Плейлисты».</div>
      {:else}
        <select bind:value={pubPlaylistId}>
          {#each player.customPlaylists as cp}
            <option value={cp.id}>{cp.title} ({cp.tracks.length} треков)</option>
          {/each}
        </select>
        <input bind:value={pubDesc} placeholder="Описание (например: для ночных каток)" />
        <input bind:value={pubTags} placeholder="Теги через запятую: ночь, фонк, вайб" />
        <button type="button" class="cta" disabled={pubBusy} onclick={submitPublish}>
          {pubBusy ? 'Публикация...' : 'Опубликовать в сообщество'}
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .comm-view { display: flex; flex-direction: column; gap: 18px; }
  .comm-hero { border-radius: 20px; padding: 22px 24px; display: flex; gap: 20px; flex-wrap: wrap; align-items: stretch; }
  .hero-left { flex: 1; min-width: 280px; display: flex; flex-direction: column; gap: 8px; }
  .kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; color: rgb(var(--dw-b)); }
  h1 { margin: 0; font-size: 28px; font-weight: 900; }
  .u-sub { font-size: 13px; color: rgba(255,255,255,0.68); line-height: 1.45; }
  .user-row { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; }
  .u-av {
    width: 52px; height: 52px; border-radius: 50%; overflow: hidden; background: rgba(var(--dw-a), 0.35);
    display: flex; align-items: center; justify-content: center; font-weight: 800; font-size: 20px;
  }
  .u-av img { width: 100%; height: 100%; object-fit: cover; }
  .hero-actions { margin-top: 6px; }

  .jam-card {
    width: 270px; padding: 14px; border-radius: 16px;
    background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.12);
    display: flex; flex-direction: column; gap: 8px;
  }
  .jam-title { display: flex; align-items: center; gap: 7px; font-weight: 800; font-size: 14px; color: #fff; }
  .jam-desc { font-size: 11.5px; color: rgba(255,255,255,0.62); }
  .jam-join { display: flex; gap: 6px; }
  .jam-join input {
    flex: 1; min-width: 0; padding: 6px 10px; border-radius: 9px;
    border: 1px solid rgba(255,255,255,0.14); background: rgba(0,0,0,0.28); color: #fff; font-size: 12px;
  }

  .toolbar { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .pills { display: flex; gap: 6px; }
  .pill {
    height: 32px; padding: 0 14px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.75); font-size: 12.5px; font-weight: 600; cursor: pointer;
  }
  .pill.active { background: #fff; color: #111; border-color: transparent; }
  .search-box {
    flex: 1; min-width: 180px; display: flex; align-items: center; gap: 8px;
    padding: 0 12px; height: 34px; border-radius: 999px;
    background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.12);
  }
  .search-box input { flex: 1; background: transparent; border: none; outline: none; color: #fff; font-size: 12.5px; }

  .server-box {
    padding: 10px 14px; border-radius: 12px; display: flex; align-items: center; gap: 10px; font-size: 12px;
  }
  .server-box input {
    flex: 1; padding: 6px 10px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.14);
    background: rgba(0,0,0,0.3); color: #fff; font-size: 12px;
  }

  .pl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 14px; }
  .pl-card { border-radius: 16px; padding: 12px; display: flex; flex-direction: column; gap: 7px; }
  .pl-cov {
    position: relative; aspect-ratio: 1; border-radius: 12px; overflow: hidden; background: rgba(255,255,255,0.06);
  }
  .pl-cov img { width: 100%; height: 100%; object-fit: cover; }
  .no-cov { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 36px; opacity: 0.4; }
  .pl-play {
    position: absolute; right: 8px; bottom: 8px; width: 38px; height: 38px; border-radius: 50%;
    border: none; background: #fff; color: #111; display: flex; align-items: center; justify-content: center;
    cursor: pointer; box-shadow: 0 8px 20px rgba(0,0,0,0.5);
  }
  .pl-title { font-size: 14px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pl-author { font-size: 11.5px; color: rgba(255,255,255,0.6); }
  .pl-desc { font-size: 11.5px; color: rgba(255,255,255,0.72); display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .pl-tags { display: flex; flex-wrap: wrap; gap: 4px; }
  .tag-chip {
    font-size: 10.5px; padding: 2px 7px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.72); cursor: pointer;
  }
  .pl-foot { display: flex; align-items: center; gap: 6px; margin-top: auto; padding-top: 4px; }
  .act-btn {
    display: inline-flex; align-items: center; gap: 4px; padding: 4px 8px; border-radius: 8px;
    border: 1px solid rgba(255,255,255,0.12); background: rgba(255,255,255,0.05);
    color: rgba(255,255,255,0.85); font-size: 11.5px; cursor: pointer;
  }
  .act-btn.danger:hover { color: #fca5a5; border-color: rgba(239,68,68,0.45); }

  .cta {
    display: inline-flex; align-items: center; gap: 7px; padding: 9px 16px; border-radius: 999px;
    border: none; background: #fff; color: #111; font-size: 13px; font-weight: 700; cursor: pointer;
  }
  .cta.sm { padding: 7px 13px; font-size: 12px; }
  .sec-btn {
    display: inline-flex; align-items: center; gap: 6px; padding: 7px 12px; border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.14); background: rgba(255,255,255,0.07);
    color: #fff; font-size: 12px; font-weight: 600; cursor: pointer;
  }
  .empty { padding: 36px; text-align: center; color: rgba(255,255,255,0.55); font-size: 13px; }

  .modal-bg {
    position: fixed; inset: 0; z-index: 9000; background: rgba(6,8,14,0.75);
    backdrop-filter: blur(12px); display: flex; align-items: center; justify-content: center;
  }
  .modal {
    width: 380px; max-width: 92vw; padding: 22px; border-radius: 20px;
    display: flex; flex-direction: column; gap: 10px; border: 1px solid rgba(255,255,255,0.16);
  }
  .modal h2 { margin: 0 0 4px; font-size: 18px; }
  .modal input, .modal select {
    padding: 9px 12px; border-radius: 10px; border: 1px solid rgba(255,255,255,0.14);
    background: rgba(0,0,0,0.35); color: #fff; font-size: 13px;
  }
  .oauth-btns { display: flex; flex-direction: column; gap: 8px; }
  .oauth-btn {
    display: flex; align-items: center; justify-content: center; gap: 8px;
    padding: 10px; border-radius: 10px; border: none; font-size: 13px; font-weight: 700; cursor: pointer;
  }
  .oauth-btn.tg { background: #229ED9; color: #fff; }
  .oauth-btn.dc { background: #5865F2; color: #fff; }
  .poll-note { font-size: 12px; color: #93c5fd; text-align: center; }
  .sep-line { text-align: center; font-size: 11px; color: rgba(255,255,255,0.45); margin: 4px 0; }
  .mode-switch { display: flex; gap: 6px; }
  .mode-switch button {
    flex: 1; padding: 6px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.7); cursor: pointer;
  }
  .mode-switch button.active { background: rgba(255,255,255,0.18); color: #fff; }
  .err { font-size: 12px; color: #fca5a5; }
</style>
