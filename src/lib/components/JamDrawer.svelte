<script lang="ts">
  import { X, Radio, Copy, LogOut, Users, MessageCircle, Send, Mic, MicOff, ListMusic, Plus, Trash2, UserPlus, ChevronDown } from 'lucide-svelte';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { cloud } from '../stores/cloud.svelte';
  import { player } from '../stores/player.svelte';

  let chatInput = $state('');
  let joinInput = $state('');
  let inviteOpen = $state(false);
  let chatFeed: HTMLDivElement | undefined = $state();

  const invitableFriends = $derived.by(() => {
    const memberIds = new Set(cloud.jamMembers.map((m) => m.id).filter(Boolean));
    const memberNames = new Set(
      cloud.jamMembers.map((m) => m.name.trim().toLowerCase()).filter(Boolean)
    );
    return cloud.friends.filter((f) => {
      if (f.id && memberIds.has(f.id)) return false;
      if (f.username && memberNames.has(f.username.trim().toLowerCase())) return false;
      return true;
    });
  });

  $effect(() => {
    const _len = cloud.jamMessages.length;
    const _tab = cloud.jamActiveTab;
    if (_tab === 'chat' && chatFeed && _len >= 0) {
      queueMicrotask(() => {
        if (chatFeed) chatFeed.scrollTop = chatFeed.scrollHeight;
      });
    }
  });

  function sendChat() {
    const txt = chatInput.trim();
    if (!txt) return;
    cloud.sendJamChat(txt);
    chatInput = '';
  }

  function fmtTime(ts: number): string {
    try {
      return new Date(ts).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
    } catch {
      return '';
    }
  }
</script>

{#if cloud.jamDrawerOpen}
  <aside class="jam-drawer" aria-label="Volna Jam">
    <div class="jd-head">
      <div class="jd-title"><Radio size={16} /> Volna Jam</div>
      <button type="button" class="jd-close" onclick={() => (cloud.jamDrawerOpen = false)}>
        <X size={16} />
      </button>
    </div>

    {#if !cloud.jamCode}
      <div class="jd-empty-lobby">
        <div class="jd-lobby-ico"><Radio size={28} /></div>
        <div class="jd-lobby-title">Слушайте музыку вместе</div>
        <p class="jd-lobby-sub">Создайте комнату Volna Jam и пригласите друзей по ссылке или подключитесь по коду.</p>
        <button type="button" class="jd-create-btn" onclick={() => cloud.createJam()}>
          Создать комнату Jam
        </button>
        <div class="jd-join-row">
          <input
            bind:value={joinInput}
            placeholder="Код комнаты (напр. AB12CD)"
            onkeydown={(e) => {
              if (e.key === 'Enter' && joinInput.trim()) {
                cloud.joinJam(joinInput.trim());
                joinInput = '';
              }
            }}
          />
          <button
            type="button"
            class="jd-btn"
            onclick={() => {
              if (joinInput.trim()) {
                cloud.joinJam(joinInput.trim());
                joinInput = '';
              }
            }}
          >
            Войти
          </button>
        </div>
      </div>
    {:else}

    <div class="jd-code-box">
      <div>
        <div class="jd-lbl">КОД КОМНАТЫ</div>
        <div class="jd-code">{cloud.jamCode}</div>
      </div>
      <button
        type="button"
        class="jd-btn"
        onclick={async () => {
          const shareUrl = cloud.getJamShareUrl();
          if (shareUrl) {
            await writeText(shareUrl);
            player.showToast('Кликабельная ссылка на Jam скопирована');
          }
        }}
      >
        <Copy size={13} /> Ссылка
      </button>
    </div>

    <div class="jd-status" class:err={!!cloud.jamError}>
      {#if cloud.jamError}
        <span>{cloud.jamError}</span>
        <button type="button" class="jd-btn" onclick={() => cloud.reconnectJam()}>Повторить</button>
      {:else if cloud.jamReconnecting}
        <span>Переподключение...</span>
      {:else}
        {cloud.jamConnected
          ? `Подключено • ${cloud.jamRttMs > 0 ? `${cloud.jamRttMs} мс` : 'синхронизация активна'}`
          : 'Подключение...'}
      {/if}
    </div>

    {#if cloud.jamCurrentTrack}
      <div class="jd-now">
        {#if cloud.jamCurrentTrack.cover_url}
          <img src={cloud.jamCurrentTrack.cover_url} alt={cloud.jamCurrentTrack.title} />
        {/if}
        <div class="jd-now-info">
          <div class="jd-now-title">{cloud.jamCurrentTrack.title}</div>
          <div class="jd-now-art">{cloud.jamCurrentTrack.artists.map((a) => a.name).join(', ')}</div>
        </div>
      </div>
    {/if}

    <div class="jd-tabs">
      <button
        type="button"
        class="jd-tab"
        class:active={cloud.jamActiveTab === 'members'}
        onclick={() => (cloud.jamActiveTab = 'members')}
      >
        <Users size={13} /> ({cloud.jamMembers.length})
      </button>
      <button
        type="button"
        class="jd-tab"
        class:active={cloud.jamActiveTab === 'queue'}
        onclick={() => (cloud.jamActiveTab = 'queue')}
      >
        <ListMusic size={13} /> Очередь ({cloud.jamQueue.length})
      </button>
      <button
        type="button"
        class="jd-tab"
        class:active={cloud.jamActiveTab === 'chat'}
        onclick={() => {
          cloud.jamActiveTab = 'chat';
          cloud.clearJamUnread();
        }}
      >
        <MessageCircle size={13} /> Чат
        {#if cloud.jamUnread > 0}
          <span class="jd-unread">{cloud.jamUnread}</span>
        {/if}
      </button>
    </div>

    {#if cloud.jamActiveTab === 'queue'}
      <div class="jd-queue-wrap">
        <div class="jd-q-actions">
          {#if player.currentTrack}
            <button
              type="button"
              class="jd-btn"
              style="flex:1;justify-content:center"
              onclick={() => player.currentTrack && cloud.addToJamQueue(player.currentTrack)}
            >
              <Plus size={13} /> Текущий трек
            </button>
          {/if}
          {#if cloud.jamQueue.length > 0 && (cloud.jamIsHost || cloud.jamMembers.some((m) => m.id === cloud.jamMemberId && m.isCreator))}
            <button
              type="button"
              class="jd-btn"
              onclick={() => cloud.clearJamQueue()}
              title="Очистить очередь"
            >
              <Trash2 size={13} />
            </button>
          {/if}
        </div>
        <div class="jd-q-list">
          {#if cloud.jamQueue.length === 0}
            <div class="jd-chat-empty">Очередь комнаты пуста. Нажми «+ Jam» на любом треке.</div>
          {:else}
            {#each cloud.jamQueue as qt, idx (`${qt.source}:${qt.id}:${idx}`)}
              <div class="jd-q-row">
                <button
                  type="button"
                  class="jd-q-play"
                  onclick={() => cloud.playFromJamQueue(idx)}
                  title="Включить сейчас"
                >
                  <span class="jd-q-title">{qt.title}</span>
                  <span class="jd-q-art">{qt.artists.map((a) => a.name).join(', ')}</span>
                </button>
                {#if cloud.jamIsHost || cloud.jamAllowGuestsControl || cloud.jamMembers.some((m) => m.id === cloud.jamMemberId && m.isCreator)}
                  <button
                    type="button"
                    class="jd-kick"
                    onclick={() => cloud.removeFromJamQueue(idx)}
                    title="Убрать"
                  >
                    ×
                  </button>
                {/if}
              </div>
            {/each}
          {/if}
        </div>
      </div>
    {/if}

    {#if cloud.jamActiveTab === 'members'}
      {#if cloud.jamIsHost}
        <button
          type="button"
          class="jd-toggle-row"
          role="switch"
          aria-checked={cloud.jamAllowGuestsControl}
          onclick={() => cloud.setJamGuestControl(!cloud.jamAllowGuestsControl)}
        >
          <span>Гости могут управлять плеером</span>
          <span class="jd-switch" class:on={cloud.jamAllowGuestsControl}>
            <span class="jd-knob"></span>
          </span>
        </button>
      {/if}

      <div class="jd-sec">
        <div class="jd-lbl"><Users size={12} /> УЧАСТНИКИ ({cloud.jamMembers.length})</div>
        <div class="jd-members">
          {#each cloud.jamMembers as m}
            {@const isMeCreator = !!(cloud.user?.custom_badges?.some((b) => b.id === 'creator'))}
            {@const isSelf = !!(m.id && cloud.jamMemberId && m.id === cloud.jamMemberId)}
            {@const showKick = !isSelf && !!m.id && (isMeCreator || (cloud.jamIsHost && !m.isHost && !m.isCreator))}
            <div class="jd-mem">
              <span class="jd-fname">
                <span class="jd-fname-txt">{m.name}</span>
              </span>
              <span class="jd-tags">
                {#if m.isCreator}<span class="creator-tag">👑</span>{/if}
                {#if m.isHost}<span class="host-tag">ХОСТ</span>{/if}
                {#if showKick}
                  <button
                    type="button"
                    class="jd-kick"
                    title="Кикнуть из комнаты"
                    onclick={() => m.id && cloud.kickJamMember(m.id)}
                  >✕</button>
                {/if}
              </span>
            </div>
          {/each}
        </div>
      </div>

      {#if cloud.friends.length > 0}
        <div class="jd-invite-wrap">
          <button
            type="button"
            class="jd-invite-toggle"
            class:open={inviteOpen}
            onclick={() => (inviteOpen = !inviteOpen)}
          >
            <span class="jd-invite-lbl">
              <UserPlus size={13} />
              Позвать друзей
              {#if invitableFriends.length > 0}
                <span class="jd-invite-cnt">{invitableFriends.length}</span>
              {/if}
            </span>
            <ChevronDown size={14} class="jd-chev" />
          </button>
          {#if inviteOpen}
            <div class="jd-invite-list">
              {#if invitableFriends.length === 0}
                <div class="jd-invite-empty">Все друзья уже в комнате</div>
              {:else}
                {#each invitableFriends as f (f.id)}
                  {@const isOn = !!(cloud.onlineMap[f.id]?.online || f.online)}
                  <div class="jd-mem">
                    <span class="jd-fname">
                      <span class="jd-dot" class:on={isOn}></span>
                      <span class="jd-fname-txt">{f.username}</span>
                    </span>
                    <button type="button" class="jd-btn" onclick={() => cloud.inviteFriendToJam(f.id, f.username)}>
                      Позвать
                    </button>
                  </div>
                {/each}
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    {:else if cloud.jamActiveTab === 'chat'}
      <div class="jd-chat-wrap">
        <div class="jd-chat-feed" bind:this={chatFeed}>
          {#if cloud.jamMessages.length === 0}
            <div class="jd-chat-empty">Сообщений пока нет. Напиши первым!</div>
          {:else}
            {#each cloud.jamMessages as msg (msg.id)}
              <div class="jd-msg">
                <div class="jd-msg-head">
                  <span class="jd-msg-name">{msg.name}</span>
                  {#if msg.isHost}<span class="host-tag">ХОСТ</span>{/if}
                  <span class="jd-msg-time">{fmtTime(msg.ts)}</span>
                </div>
                <div class="jd-msg-text">{msg.text}</div>
              </div>
            {/each}
          {/if}
        </div>
        <div class="jd-chat-in">
          <input
            bind:value={chatInput}
            maxlength="300"
            placeholder="Написать в чат..."
            onkeydown={(e) => e.key === 'Enter' && sendChat()}
          />
          <button type="button" class="jd-send" onclick={sendChat} title="Отправить">
            <Send size={14} />
          </button>
        </div>
      </div>
    {/if}

    {#if cloud.jamSpeakerName}
      <div class="jd-live-voice">🎙️ В эфире: <b>{cloud.jamSpeakerName}</b></div>
    {/if}

    {#if cloud.jamMembers.some((m) => m.id === cloud.jamMemberId && m.isCreator)}
      <button
        type="button"
        class="jd-mic-btn"
        class:active={cloud.jamMicOn}
        onclick={() => cloud.toggleJamCreatorMic()}
      >
        {#if cloud.jamMicOn}
          <MicOff size={14} /> Выключить микрофон (в эфире)
        {:else}
          <Mic size={14} /> Сказать всему джему
        {/if}
      </button>
    {/if}

    <button type="button" class="jd-leave" onclick={() => cloud.leaveJam()}>
      <LogOut size={14} /> Покинуть Jam
    </button>
    {/if}
  </aside>
{/if}

<style>
  .jam-drawer {
    position: fixed;
    top: 68px;
    right: 18px;
    bottom: 112px;
    width: 316px;
    z-index: 60;
    border-radius: 20px;
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    border: 1px solid var(--line);
    background: var(--bg-elevated);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    box-shadow: 0 24px 56px rgba(0, 0, 0, 0.55);
    color: var(--ink);
  }
  .jd-empty-lobby {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
    margin: auto 0;
    padding: 12px 6px;
  }
  .jd-lobby-ico {
    width: 60px;
    height: 60px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent) 38%, transparent);
    color: var(--accent-bright);
    display: grid;
    place-items: center;
  }
  .jd-lobby-title { font-size: 16px; font-weight: 800; color: var(--ink); }
  .jd-lobby-sub { font-size: 12.5px; color: var(--muted); line-height: 1.45; }
  .jd-create-btn {
    width: 100%;
    padding: 11px 16px;
    border-radius: 12px;
    border: none;
    background: linear-gradient(135deg, var(--accent-bright), var(--accent-deep));
    color: #fff;
    font-size: 13.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .jd-join-row {
    width: 100%;
    display: flex;
    gap: 6px;
    margin-top: 4px;
  }
  .jd-join-row input {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--ink);
    font-size: 12.5px;
    outline: none;
  }
  .jd-head { display: flex; align-items: center; justify-content: space-between; }
  .jd-title { display: flex; align-items: center; gap: 8px; font-weight: 800; font-size: 15px; color: var(--ink); }
  .jd-close {
    width: 28px; height: 28px; border-radius: 50%; border: 1px solid var(--line);
    background: var(--glass); color: var(--ink); cursor: pointer;
    display: flex; align-items: center; justify-content: center;
  }
  .jd-code-box {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    padding: 10px 12px; border-radius: 12px;
    background: rgba(var(--dw-a), 0.18); border: 1px solid rgba(var(--dw-b), 0.35);
  }
  .jd-lbl { font-size: 10px; font-weight: 800; letter-spacing: 0.06em; color: var(--muted, rgba(255,255,255,0.6)); display: flex; align-items: center; gap: 5px; }
  .jd-code { font-family: monospace; font-size: 18px; font-weight: 900; letter-spacing: 0.12em; color: var(--ink, #fff); }
  .jd-btn {
    display: inline-flex; align-items: center; gap: 5px; padding: 6px 10px; border-radius: 9px;
    border: 1px solid var(--line, rgba(255,255,255,0.16)); background: var(--glass, rgba(255,255,255,0.1));
    color: var(--ink, #fff); font-size: 11.5px; font-weight: 600; cursor: pointer;
  }
  .jd-status { font-size: 12px; color: #86efac; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .jd-status.err { color: #fca5a5; }
  .jd-now {
    display: flex; align-items: center; gap: 10px; padding: 8px 10px;
    border-radius: 12px; background: var(--glass, rgba(255,255,255,0.06)); border: 1px solid var(--line, rgba(255,255,255,0.08));
  }
  .jd-now img { width: 38px; height: 38px; border-radius: 8px; object-fit: cover; flex-shrink: 0; }
  .jd-now-info { min-width: 0; flex: 1; }
  .jd-now-title { font-size: 12.5px; font-weight: 700; color: var(--ink, #fff); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .jd-now-art { font-size: 11px; color: var(--muted, rgba(255,255,255,0.62)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .jd-toggle-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 11px;
    border-radius: 11px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.09));
    background: var(--glass, rgba(255, 255, 255, 0.045));
    color: var(--ink, rgba(255, 255, 255, 0.88));
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.15s ease, border-color 0.15s ease;
  }
  .jd-toggle-row:hover {
    background: var(--surface-hover, rgba(255, 255, 255, 0.08));
    border-color: var(--line, rgba(255, 255, 255, 0.16));
  }
  .jd-switch {
    position: relative;
    width: 34px;
    height: 19px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.18);
    flex-shrink: 0;
    transition: background-color 0.18s ease;
  }
  .jd-switch.on {
    background: rgb(var(--dw-a));
  }
  .jd-knob {
    position: absolute;
    top: 2.5px;
    left: 2.5px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.35);
    transition: transform 0.18s ease;
  }
  .jd-switch.on .jd-knob {
    transform: translateX(15px);
  }
  .jd-sec { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .jd-members { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; padding-bottom: 6px; padding-right: 2px; }
  .jd-mem {
    display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-shrink: 0;
    padding: 7px 10px; border-radius: 10px; background: var(--glass, rgba(255,255,255,0.05)); border: 1px solid var(--line, transparent); font-size: 12.5px;
    color: var(--ink, #fff);
  }
  .jd-tags { display: inline-flex; align-items: center; gap: 5px; flex-shrink: 0; }
  .host-tag { font-size: 9.5px; font-weight: 800; padding: 2px 6px; border-radius: 99px; background: rgb(var(--dw-a)); color: #fff; }
  .creator-tag { font-size: 11px; line-height: 1; }
  .jd-kick {
    width: 20px; height: 20px; border-radius: 50%; border: 1px solid rgba(239,68,68,0.35);
    background: rgba(239,68,68,0.16); color: #fca5a5; font-size: 10px; font-weight: 800;
    cursor: pointer; display: inline-flex; align-items: center; justify-content: center; padding: 0;
  }
  .jd-invite-wrap { display: flex; flex-direction: column; gap: 7px; flex-shrink: 0; }
  .jd-invite-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 11px;
    border-radius: 11px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.12));
    background: var(--glass, rgba(255, 255, 255, 0.06));
    color: var(--ink, #fff);
    font-size: 12px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease;
  }
  .jd-invite-toggle:hover { background: var(--surface-hover, rgba(255, 255, 255, 0.11)); }
  .jd-invite-lbl { display: inline-flex; align-items: center; gap: 6px; }
  .jd-invite-cnt {
    min-width: 17px;
    height: 17px;
    padding: 0 5px;
    border-radius: 999px;
    background: rgba(var(--dw-a), 0.75);
    color: #fff;
    font-size: 10px;
    font-weight: 800;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .jd-invite-toggle :global(.jd-chev) {
    transition: transform 0.18s ease;
    opacity: 0.75;
  }
  .jd-invite-toggle.open :global(.jd-chev) {
    transform: rotate(180deg);
  }
  .jd-invite-list {
    max-height: 150px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 2px;
  }
  .jd-invite-empty {
    font-size: 11.5px;
    color: var(--muted, rgba(255, 255, 255, 0.5));
    text-align: center;
    padding: 8px 6px;
  }
  .jd-fname { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; }
  .jd-fname-txt { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .jd-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--muted, rgba(255,255,255,0.22)); opacity: 0.4; flex-shrink: 0; }
  .jd-dot.on { background: #4ade80; box-shadow: 0 0 6px #4ade80; opacity: 1; }
  .jd-tabs {
    display: grid; grid-template-columns: repeat(3, 1fr); gap: 4px;
    padding: 4px; border-radius: 12px; background: var(--glass, rgba(255,255,255,0.05));
    border: 1px solid var(--line, transparent);
  }
  .jd-tab {
    display: inline-flex; align-items: center; justify-content: center; gap: 6px;
    padding: 6px 8px; border-radius: 9px; border: none; background: transparent;
    color: var(--muted, rgba(255,255,255,0.68)); font-size: 12px; font-weight: 700; cursor: pointer;
  }
  .jd-tab.active { background: var(--surface-hover, rgba(255,255,255,0.14)); color: var(--ink, #fff); }
  .jd-unread {
    min-width: 16px; height: 16px; padding: 0 5px; border-radius: 999px;
    background: #ef4444; color: #fff; font-size: 10px; font-weight: 800;
    display: inline-flex; align-items: center; justify-content: center;
  }
  .jd-chat-wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .jd-chat-feed {
    flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 7px;
    padding-right: 2px;
  }
  .jd-chat-empty {
    margin: auto; text-align: center; font-size: 12px; color: var(--muted, rgba(255,255,255,0.45)); padding: 16px;
  }
  .jd-msg {
    padding: 7px 10px; border-radius: 11px; background: var(--glass, rgba(255,255,255,0.06));
    border: 1px solid var(--line, rgba(255,255,255,0.07)); display: flex; flex-direction: column; gap: 3px;
  }
  .jd-msg-head { display: flex; align-items: center; gap: 6px; font-size: 11px; }
  .jd-msg-name { font-weight: 700; color: var(--ink, #fff); }
  .jd-msg-time { margin-left: auto; color: var(--muted, rgba(255,255,255,0.4)); font-size: 10px; }
  .jd-msg-text { font-size: 12.5px; color: var(--ink, rgba(255,255,255,0.9)); line-height: 1.38; word-break: break-word; }
  .jd-chat-in { display: flex; gap: 6px; }
  .jd-chat-in input {
    flex: 1; min-width: 0; padding: 8px 10px; border-radius: 10px;
    border: 1px solid var(--line, rgba(255,255,255,0.14)); background: var(--surface, rgba(0,0,0,0.32));
    color: var(--ink, #fff); font-size: 12.5px; outline: none;
  }
  .jd-send {
    width: 34px; height: 34px; border-radius: 10px; border: none;
    background: rgb(var(--dw-a)); color: #fff; cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  }
  .jd-leave {
    display: flex; align-items: center; justify-content: center; gap: 6px;
    padding: 9px; border-radius: 10px; border: 1px solid rgba(239, 68, 68, 0.35);
    background: rgba(239, 68, 68, 0.14); color: #fca5a5; font-size: 12.5px; font-weight: 700; cursor: pointer;
  }
  .jd-live-voice {
    padding: 7px 10px;
    border-radius: 10px;
    background: rgba(34, 197, 94, 0.16);
    border: 1px solid rgba(74, 222, 128, 0.4);
    color: #bbf7d0;
    font-size: 12px;
  }
  .jd-mic-btn {
    width: 100%;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 9px 12px;
    border-radius: 11px;
    border: 1px solid rgba(168, 85, 247, 0.45);
    background: rgba(168, 85, 247, 0.18);
    color: #f3e8ff;
    font-size: 12.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .jd-mic-btn.active {
    background: rgba(239, 68, 68, 0.28);
    border-color: rgba(248, 113, 113, 0.6);
    color: #fecaca;
  }
  .jd-queue-wrap { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .jd-q-actions { display: flex; gap: 6px; }
  .jd-q-list { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 5px; }
  .jd-q-row {
    display: flex; align-items: center; gap: 6px; padding: 6px 8px; border-radius: 10px;
    background: var(--glass, rgba(255,255,255,0.04)); border: 1px solid var(--line, rgba(255,255,255,0.06));
  }
  .jd-q-play {
    flex: 1; min-width: 0; background: none; border: none; color: var(--ink, #fff); text-align: left;
    cursor: pointer; display: flex; flex-direction: column; gap: 1px; padding: 0;
  }
  .jd-q-title { font-size: 12px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .jd-q-art { font-size: 10.5px; color: var(--muted, rgba(255,255,255,0.6)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  :global(:root[data-air-theme="light"]) .jd-status,
  :global(:root[data-air-theme="pearl"]) .jd-status { color: #15803d; }
  :global(:root[data-air-theme="light"]) .jd-status.err,
  :global(:root[data-air-theme="pearl"]) .jd-status.err { color: #dc2626; }
  :global(:root[data-air-theme="light"]) .jd-switch,
  :global(:root[data-air-theme="pearl"]) .jd-switch { background: rgba(0, 0, 0, 0.16); }
  :global(:root[data-air-theme="light"]) .jd-tabs,
  :global(:root[data-air-theme="pearl"]) .jd-tabs { background: rgba(0, 0, 0, 0.05); }
  :global(:root[data-air-theme="light"]) .jd-tab.active,
  :global(:root[data-air-theme="pearl"]) .jd-tab.active { background: #ffffff; box-shadow: 0 1px 4px rgba(0,0,0,0.08); }
  :global(:root[data-air-theme="light"]) .jd-leave,
  :global(:root[data-air-theme="pearl"]) .jd-leave { color: #dc2626; }
  :global(:root[data-air-theme="light"]) .jd-kick,
  :global(:root[data-air-theme="pearl"]) .jd-kick { color: #dc2626; }
  :global(:root[data-air-theme="light"]) .jd-live-voice,
  :global(:root[data-air-theme="pearl"]) .jd-live-voice { color: #15803d; }
  :global(:root[data-air-theme="light"]) .jd-mic-btn,
  :global(:root[data-air-theme="pearl"]) .jd-mic-btn { color: #6d28d9; }
  :global(:root[data-air-theme="light"]) .jd-mic-btn.active,
  :global(:root[data-air-theme="pearl"]) .jd-mic-btn.active { color: #dc2626; }
</style>
