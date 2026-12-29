<script lang="ts">
  import { Search, SquarePen, MessageCirclePlus, X } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { player } from '../stores/player.svelte';
  import { previewChatMessage } from '../stores/chatStickers';

  let filterText = $state('');
  let tab = $state<'all' | 'friends' | 'communities'>('all');

  function formatShortTime(ts?: number): string {
    if (!ts) return '';
    const d = new Date(ts > 1e12 ? ts : ts * 1000);
    if (Number.isNaN(d.getTime())) return '';
    const now = new Date();
    const sameDay =
      d.getFullYear() === now.getFullYear() &&
      d.getMonth() === now.getMonth() &&
      d.getDate() === now.getDate();
    if (sameDay) {
      return d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
    }
    return d.toLocaleDateString('ru-RU', { day: '2-digit', month: '2-digit' });
  }

  const chatList = $derived.by(() => {
    const q = filterText.trim().toLowerCase();
    const list = cloud.friends ?? [];
    if (tab === 'communities') return [];
    const filtered = q
      ? list.filter((u) => u.username.toLowerCase().includes(q))
      : list;
    return [...filtered].sort((a, b) => {
      const ta = cloud.dmLastByUser[a.id]?.created_at ?? 0;
      const tb = cloud.dmLastByUser[b.id]?.created_at ?? 0;
      if (tb !== ta) return tb - ta;
      const ua = cloud.dmUnreadByUser[a.id] ?? 0;
      const ub = cloud.dmUnreadByUser[b.id] ?? 0;
      return ub - ua;
    });
  });

  function goFindFriends() {
    cloud.chatsOpen = false;
    player.navigate('community');
  }
</script>

<aside class="chats-panel" aria-label="Чаты">
  <div class="cp-head">
    <h2>Чаты</h2>
    <div class="cp-head-actions">
      <button type="button" class="cp-ico-btn" onclick={goFindFriends} title="Найти друга / новый чат">
        <SquarePen size={16} />
      </button>
      <button type="button" class="cp-ico-btn" onclick={() => (cloud.chatsOpen = false)} title="Закрыть панель чатов">
        <X size={16} />
      </button>
    </div>
  </div>

  <div class="cp-search">
    <Search size={14} class="cp-search-ico" />
    <input bind:value={filterText} type="text" placeholder="Поиск в чатах..." />
  </div>

  <div class="cp-tabs">
    <button type="button" class:active={tab === 'all'} onclick={() => (tab = 'all')}>Все</button>
    <button type="button" class:active={tab === 'friends'} onclick={() => (tab = 'friends')}>Друзья</button>
    <button type="button" class:active={tab === 'communities'} onclick={() => (tab = 'communities')}>Сообщества</button>
  </div>

  <div class="cp-list">
    {#if !cloud.token}
      <div class="cp-empty">
        <b>Войдите в Volna ID</b>
        <span>Чтобы переписываться с друзьями, кидать треки и стикеры.</span>
        <button type="button" class="cp-cta" onclick={goFindFriends}>Открыть Сообщество</button>
      </div>
    {:else if tab === 'communities'}
      <div class="cp-empty">
        <span>Групповые сообщества скоро появятся.</span>
      </div>
    {:else if chatList.length === 0}
      <div class="cp-empty">
        <span>{filterText.trim() ? 'Ничего не найдено' : 'Пока нет чатов с друзьями'}</span>
        <button type="button" class="cp-cta" onclick={goFindFriends}>Найти друзей</button>
      </div>
    {:else}
      {#each chatList as u (u.id)}
        {@const last = cloud.dmLastByUser[u.id]}
        {@const unread = cloud.dmUnreadByUser[u.id] ?? 0}
        {@const isActive = cloud.activeDmUser?.id === u.id}
        <button
          type="button"
          class="cp-row"
          class:active={isActive}
          onclick={() => cloud.openDm({ id: u.id, username: u.username, avatar_url: u.avatar_url })}
        >
          <div class="cp-av-wrap">
            {#if u.avatar_url}
              <img src={u.avatar_url} alt={u.username} />
            {:else}
              <div class="cp-av-fallback">{(u.username || 'U').slice(0, 1).toUpperCase()}</div>
            {/if}
            {#if !!(cloud.onlineMap[u.id]?.online || u.online)}
              <span class="cp-online"></span>
            {/if}
          </div>
          <div class="cp-meta">
            <div class="cp-top">
              <span class="cp-name">{u.username}</span>
              {#if last?.created_at}
                <span class="cp-time">{formatShortTime(last.created_at)}</span>
              {/if}
            </div>
            <div class="cp-bot">
              <span class="cp-prev">{last ? previewChatMessage(last.text) : 'Начать переписку'}</span>
              {#if unread > 0}
                <span class="cp-badge">{unread > 99 ? '99+' : unread}</span>
              {/if}
            </div>
          </div>
        </button>
      {/each}
    {/if}
  </div>

  <div class="cp-foot">
    <button type="button" class="cp-create-btn" onclick={goFindFriends}>
      <MessageCirclePlus size={15} />
      <span>Создать чат</span>
    </button>
  </div>
</aside>

<style>
  .chats-panel {
    width: 268px;
    min-width: 268px;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 18px 14px 14px;
    background: rgba(14, 15, 24, 0.72);
    -webkit-backdrop-filter: blur(26px) saturate(150%);
    backdrop-filter: blur(26px) saturate(150%);
    border-right: 1px solid rgba(255, 255, 255, 0.08);
    color: var(--ink, #f7f7fa);
    flex-shrink: 0;
  }

  .cp-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
  }
  .cp-head h2 {
    font-size: 20px;
    font-weight: 800;
    letter-spacing: -0.02em;
  }
  .cp-head-actions {
    display: flex;
    gap: 4px;
  }
  .cp-ico-btn {
    width: 30px;
    height: 30px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.09);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.8);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background-color 0.15s ease, color 0.15s ease;
  }
  .cp-ico-btn:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
  }

  .cp-search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }
  .cp-search :global(.cp-search-ico) {
    color: rgba(255, 255, 255, 0.48);
    flex-shrink: 0;
  }
  .cp-search input {
    width: 100%;
    border: none;
    background: transparent;
    color: #fff;
    font-size: 13px;
    outline: none;
  }
  .cp-search input::placeholder {
    color: rgba(255, 255, 255, 0.42);
  }

  .cp-tabs {
    display: flex;
    gap: 14px;
    padding: 0 4px 6px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .cp-tabs button {
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.56);
    font-size: 12.5px;
    font-weight: 700;
    padding: 4px 0 6px;
    cursor: pointer;
    position: relative;
  }
  .cp-tabs button.active {
    color: #fff;
  }
  .cp-tabs button.active::after {
    content: '';
    position: absolute;
    left: 0;
    right: 0;
    bottom: -7px;
    height: 2px;
    border-radius: 2px;
    background: var(--accent, #7c6cff);
  }

  .cp-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-right: 2px;
  }

  .cp-row {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 9px 10px;
    border-radius: 14px;
    border: 1px solid transparent;
    background: transparent;
    color: #fff;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.16s ease, border-color 0.16s ease, transform 0.16s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .cp-row:hover {
    background: rgba(255, 255, 255, 0.06);
    transform: translateX(2px);
  }
  .cp-row:active {
    transform: scale(0.985);
  }
  .cp-row.active {
    background: rgba(124, 108, 255, 0.22);
    border-color: rgba(140, 128, 255, 0.34);
  }

  .cp-av-wrap {
    position: relative;
    width: 42px;
    height: 42px;
    flex-shrink: 0;
  }
  .cp-av-wrap img,
  .cp-av-fallback {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: cover;
  }
  .cp-av-fallback {
    background: linear-gradient(135deg, #6c5ce7, #a29bfe);
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 16px;
  }
  .cp-online {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #22c55e;
    border: 2px solid #12131f;
  }

  .cp-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .cp-top,
  .cp-bot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
  }
  .cp-name {
    font-size: 13.5px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cp-time {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.45);
    flex-shrink: 0;
  }
  .cp-prev {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.56);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cp-badge {
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: #7c6cff;
    color: #fff;
    font-size: 10.5px;
    font-weight: 800;
    display: inline-grid;
    place-items: center;
    flex-shrink: 0;
  }

  .cp-empty {
    padding: 28px 14px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    color: rgba(255, 255, 255, 0.58);
    font-size: 12.5px;
  }
  .cp-empty b {
    color: #fff;
    font-size: 14px;
  }
  .cp-cta {
    margin-top: 6px;
    padding: 8px 14px;
    border-radius: 999px;
    border: none;
    background: #7c6cff;
    color: #fff;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
  }

  .cp-foot {
    padding-top: 8px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .cp-create-btn {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: 14px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.06);
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
    transition: background-color 0.15s ease;
  }
  .cp-create-btn:hover {
    background: rgba(124, 108, 255, 0.28);
  }

  :global(html[data-air-mode="light"]) .chats-panel {
    background: rgba(250, 250, 253, 0.94);
    border-right-color: rgba(19, 19, 22, 0.1);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cp-ico-btn,
  :global(html[data-air-mode="light"]) .cp-search,
  :global(html[data-air-mode="light"]) .cp-create-btn {
    background: rgba(19, 19, 22, 0.055);
    border-color: rgba(19, 19, 22, 0.1);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cp-search input,
  :global(html[data-air-mode="light"]) .cp-row,
  :global(html[data-air-mode="light"]) .cp-tabs button.active,
  :global(html[data-air-mode="light"]) .cp-empty b {
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cp-search input::placeholder,
  :global(html[data-air-mode="light"]) .cp-tabs button,
  :global(html[data-air-mode="light"]) .cp-empty {
    color: #646674;
  }
  :global(html[data-air-mode="light"]) .cp-tabs,
  :global(html[data-air-mode="light"]) .cp-foot {
    border-color: rgba(19, 19, 22, 0.08);
  }
  :global(html[data-air-mode="light"]) .cp-row:hover {
    background: rgba(19, 19, 22, 0.05);
  }
  :global(html[data-air-mode="light"]) .cp-online {
    border-color: #fafafd;
  }
</style>
