<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { ArrowLeft, Search, Phone, Radio, Smile, Music, Send, Play, Pause, CheckCheck, X } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { player, formatTime, type Track } from '../stores/player.svelte';
  import { CHAT_STICKERS, parseChatMessage, type ChatRichTrack } from '../stores/chatStickers';
  import { thumbCover } from '../utils/covers';

  const peer = $derived(cloud.activeDmUser);
  const myId = $derived(cloud.user?.id ?? '');
  const peerPresence = $derived(peer ? cloud.onlineMap[peer.id] : undefined);
  const peerFriend = $derived(peer ? cloud.friends.find((f) => f.id === peer.id) : undefined);
  const peerOnline = $derived(Boolean(peerPresence?.online || peerFriend?.online));

  let draft = $state('');
  let sending = $state(false);
  let stickerPickerOpen = $state(false);
  let trackPickerOpen = $state(false);
  let searchOpen = $state(false);
  let searchQuery = $state('');
  let recentTracks = $state<Track[]>([]);
  let msgListEl: HTMLDivElement | undefined = $state();

  const visibleMessages = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return cloud.dmMessages;
    return cloud.dmMessages.filter((m) => m.text.toLowerCase().includes(q));
  });

  $effect(() => {
    const _len = cloud.dmMessages.length;
    const _peer = peer?.id;
    queueMicrotask(() => {
      if (msgListEl) msgListEl.scrollTop = msgListEl.scrollHeight;
    });
  });

  function formatMsgTime(ts: number): string {
    const d = new Date(ts > 1e12 ? ts : ts * 1000);
    if (Number.isNaN(d.getTime())) return '';
    return d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
  }

  async function sendText() {
    const txt = draft.trim();
    if (!txt || sending) return;
    sending = true;
    const ok = await cloud.sendDm(txt);
    if (ok) draft = '';
    sending = false;
  }

  async function sendSticker(id: string) {
    stickerPickerOpen = false;
    await cloud.sendDmSticker(id);
  }

  async function openTrackPicker() {
    stickerPickerOpen = false;
    trackPickerOpen = !trackPickerOpen;
    if (trackPickerOpen && recentTracks.length === 0) {
      try {
        recentTracks = await invoke<Track[]>('get_recent_tracks');
      } catch {
        recentTracks = [];
      }
    }
  }

  async function sendTrack(tr: Track) {
    trackPickerOpen = false;
    await cloud.sendDmTrack(tr);
  }

  function playRichTrack(rt: ChatRichTrack) {
    const cur = player.currentTrack;
    if (cur && cur.id === rt.id && cur.source === rt.source) {
      player.togglePlay();
      return;
    }
    const playable: Track = {
      id: rt.id,
      source: rt.source,
      title: rt.title,
      artists: [{ id: rt.artist, name: rt.artist }],
      cover_url: rt.cover_url,
      duration_ms: rt.duration_ms || 0,
      explicit: false,
      fckcensor_applied: false,
      available: true,
    };
    player.playTrack(playable, [playable], 0);
  }

  function isRichTrackPlaying(rt: ChatRichTrack): boolean {
    return !!(
      player.isPlaying &&
      player.currentTrack &&
      player.currentTrack.id === rt.id &&
      player.currentTrack.source === rt.source
    );
  }

  const pickerTracks = $derived.by(() => {
    const out: Track[] = [];
    const seen = new Set<string>();
    if (player.currentTrack) {
      seen.add(`${player.currentTrack.source}:${player.currentTrack.id}`);
      out.push(player.currentTrack);
    }
    for (const t of recentTracks) {
      const k = `${t.source}:${t.id}`;
      if (!seen.has(k)) {
        seen.add(k);
        out.push(t);
      }
      if (out.length >= 16) break;
    }
    return out;
  });
</script>

{#if peer}
  <section class="chat-room" aria-label="Чат с {peer.username}">
    <header class="cr-head">
      <div class="cr-peer">
        <button type="button" class="cr-ico-btn" onclick={() => cloud.closeDm()} title="Назад">
          <ArrowLeft size={16} />
        </button>
        <div class="cr-av-wrap">
          {#if peer.avatar_url}
            <img src={peer.avatar_url} alt={peer.username} />
          {:else}
            <div class="cr-av-fb">{(peer.username || 'U').slice(0, 1).toUpperCase()}</div>
          {/if}
          {#if peerOnline}
            <span class="cr-online-dot"></span>
          {/if}
        </div>
        <div class="cr-peer-meta">
          <b>{peer.username}</b>
          <span class:online={peerOnline}>{peerOnline ? (peerPresence?.jamCode ? `В сети · Jam ${peerPresence.jamCode}` : 'В сети') : 'Не в сети'}</span>
        </div>
      </div>

      <div class="cr-actions">
        {#if searchOpen}
          <div class="cr-search-box">
            <input bind:value={searchQuery} type="text" placeholder="Поиск в чате..." />
            <button type="button" onclick={() => { searchQuery = ''; searchOpen = false; }}><X size={13} /></button>
          </div>
        {/if}
        <button type="button" class="cr-ico-btn" onclick={() => (searchOpen = !searchOpen)} title="Поиск сообщений">
          <Search size={16} />
        </button>
        <button
          type="button"
          class="cr-ico-btn"
          onclick={() => cloud.inviteFriendToJam(peer.id, peer.username)}
          title="Пригласить в Volna Jam"
        >
          <Radio size={16} />
        </button>
        <button
          type="button"
          class="cr-ico-btn"
          onclick={() => player.showToast('Звонки доступны в комнате Jam')}
          title="Позвонить"
        >
          <Phone size={16} />
        </button>
      </div>
    </header>

    <div class="cr-messages" bind:this={msgListEl}>
      {#if cloud.dmLoading}
        <div class="cr-empty">Загрузка сообщений...</div>
      {:else if visibleMessages.length === 0}
        <div class="cr-empty">
          <b>Начните диалог с {peer.username}</b>
          <span>Отправьте сообщение, трек или стикер.</span>
        </div>
      {:else}
        {#each visibleMessages as m (m.id)}
          {@const mine = m.from_id === myId}
          {@const parsed = parseChatMessage(m.text)}
          <div class="cr-msg-row" class:mine>
            {#if !mine}
              <div class="cr-mini-av">
                {#if m.from_avatar || peer.avatar_url}
                  <img src={m.from_avatar || peer.avatar_url} alt="" />
                {:else}
                  <span>{(peer.username || 'U').slice(0, 1).toUpperCase()}</span>
                {/if}
              </div>
            {/if}

            {#if parsed.kind === 'sticker'}
              <div class="cr-sticker-wrap">
                <img
                  src="/stickers/{parsed.sticker.file}"
                  alt={parsed.sticker.label}
                  class="cr-sticker-img"
                  loading="lazy"
                />
                <span class="cr-sticker-time">{formatMsgTime(m.created_at)}</span>
              </div>
            {:else if parsed.kind === 'track'}
              <div class="cr-track-card" class:mine>
                <div class="cr-tc-cov">
                  {#if parsed.track.cover_url}
                    <img src={thumbCover(parsed.track.cover_url)} alt={parsed.track.title} />
                  {:else}
                    <div class="cr-tc-empty">♪</div>
                  {/if}
                </div>
                <div class="cr-tc-meta">
                  <b>{parsed.track.title}</b>
                  <span>{parsed.track.artist}</span>
                  <div class="cr-tc-sub">
                    <span>{parsed.track.duration_ms > 0 ? formatTime(parsed.track.duration_ms / 1000) : parsed.track.source}</span>
                    <span class="cr-tc-time">{formatMsgTime(m.created_at)}</span>
                  </div>
                </div>
                <button
                  type="button"
                  class="cr-tc-play"
                  onclick={() => playRichTrack(parsed.track)}
                  title={isRichTrackPlaying(parsed.track) ? 'Пауза' : 'Слушать'}
                >
                  {#if isRichTrackPlaying(parsed.track)}
                    <Pause size={16} fill="currentColor" />
                  {:else}
                    <Play size={16} fill="currentColor" style="margin-left:2px" />
                  {/if}
                </button>
              </div>
            {:else}
              <div class="cr-bubble" class:mine>
                <span class="cr-b-text">{parsed.text}</span>
                <span class="cr-b-meta">
                  {formatMsgTime(m.created_at)}
                  {#if mine}
                    <CheckCheck size={12} />
                  {/if}
                </span>
              </div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>

    <footer class="cr-foot">
      {#if stickerPickerOpen}
        <div class="cr-popover cr-stickers-pop" role="dialog" aria-label="Стикеры">
          <div class="cr-pop-head">
            <span>Стикеры (20)</span>
            <button type="button" onclick={() => (stickerPickerOpen = false)}><X size={13} /></button>
          </div>
          <div class="cr-stickers-grid">
            {#each CHAT_STICKERS as st (st.id)}
              <button type="button" class="cr-st-btn" onclick={() => sendSticker(st.id)} title={st.label}>
                <img src="/stickers/{st.file}" alt={st.label} loading="lazy" />
              </button>
            {/each}
          </div>
        </div>
      {/if}

      {#if trackPickerOpen}
        <div class="cr-popover cr-tracks-pop" role="dialog" aria-label="Отправить трек">
          <div class="cr-pop-head">
            <span>Поделиться треком</span>
            <button type="button" onclick={() => (trackPickerOpen = false)}><X size={13} /></button>
          </div>
          <div class="cr-tracks-list">
            {#if pickerTracks.length === 0}
              <div class="cr-empty-sm">Нет недавних треков</div>
            {:else}
              {#each pickerTracks as tr (`${tr.source}:${tr.id}`)}
                <button type="button" class="cr-tp-row" onclick={() => sendTrack(tr)}>
                  {#if tr.cover_url}
                    <img src={thumbCover(tr.cover_url)} alt="" />
                  {:else}
                    <div class="cr-tc-empty sm">♪</div>
                  {/if}
                  <div class="cr-tp-meta">
                    <b>{tr.title}</b>
                    <span>{tr.artists.map((a) => a.name).join(', ')}</span>
                  </div>
                  <Send size={13} />
                </button>
              {/each}
            {/if}
          </div>
        </div>
      {/if}

      <div class="cr-input-bar">
        <button
          type="button"
          class="cr-bar-btn"
          class:active={stickerPickerOpen}
          onclick={() => { trackPickerOpen = false; stickerPickerOpen = !stickerPickerOpen; }}
          title="Стикеры"
        >
          <Smile size={18} />
        </button>
        <input
          bind:value={draft}
          type="text"
          placeholder="Написать сообщение..."
          onkeydown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault();
              sendText();
            }
          }}
        />
        <button
          type="button"
          class="cr-bar-btn"
          class:active={trackPickerOpen}
          onclick={openTrackPicker}
          title="Отправить трек"
        >
          <Music size={18} />
        </button>
        <button
          type="button"
          class="cr-send-btn"
          disabled={!draft.trim() || sending}
          onclick={sendText}
          title="Отправить"
        >
          <Send size={16} />
        </button>
      </div>
    </footer>
  </section>
{/if}

<style>
  .chat-room {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: linear-gradient(180deg, rgba(16, 17, 28, 0.72) 0%, rgba(10, 11, 18, 0.84) 100%);
    -webkit-backdrop-filter: blur(24px);
    backdrop-filter: blur(24px);
    border-radius: 16px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow: hidden;
    position: relative;
  }

  .cr-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    background: rgba(16, 17, 28, 0.56);
    gap: 12px;
  }
  .cr-peer {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .cr-av-wrap {
    position: relative;
    width: 38px;
    height: 38px;
    flex-shrink: 0;
  }
  .cr-online-dot {
    position: absolute;
    right: 0;
    bottom: 0;
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #22c55e;
    border: 2px solid #12131f;
  }
  .cr-av-wrap img,
  .cr-av-fb {
    width: 100%;
    height: 100%;
    border-radius: 50%;
    object-fit: cover;
  }
  .cr-av-fb {
    background: linear-gradient(135deg, #6c5ce7, #a29bfe);
    display: grid;
    place-items: center;
    font-weight: 800;
  }
  .cr-peer-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .cr-peer-meta b {
    font-size: 14.5px;
    color: #fff;
  }
  .cr-peer-meta span {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.48);
  }
  .cr-peer-meta span.online {
    color: #4ade80;
  }
  .cr-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .cr-ico-btn {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.82);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .cr-ico-btn:hover {
    background: rgba(255, 255, 255, 0.14);
    color: #fff;
  }
  .cr-search-box {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.12);
  }
  .cr-search-box input {
    border: none;
    background: transparent;
    color: #fff;
    font-size: 12px;
    width: 140px;
    outline: none;
  }
  .cr-search-box button {
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.6);
    cursor: pointer;
    display: grid;
    place-items: center;
  }

  .cr-messages {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .cr-empty {
    margin: auto;
    text-align: center;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: rgba(255, 255, 255, 0.55);
    font-size: 13px;
  }
  .cr-empty b {
    color: #fff;
    font-size: 15px;
  }

  .cr-msg-row {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    max-width: 78%;
    animation: dmMsgIn 0.22s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes dmMsgIn {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }
  .cr-msg-row.mine {
    align-self: flex-end;
    flex-direction: row-reverse;
  }
  .cr-mini-av {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(124, 108, 255, 0.3);
    display: grid;
    place-items: center;
    font-size: 11px;
    font-weight: 800;
  }
  .cr-mini-av img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .cr-bubble {
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.08);
    padding: 9px 13px;
    border-radius: 16px 16px 16px 5px;
    display: inline-flex;
    align-items: flex-end;
    gap: 10px;
    color: #fff;
    line-height: 1.4;
    font-size: 13.5px;
    word-break: break-word;
  }
  .cr-bubble.mine {
    background: linear-gradient(135deg, #6c5ce7, #7c6cff);
    border-color: rgba(255, 255, 255, 0.16);
    border-radius: 16px 16px 5px 16px;
  }
  .cr-b-meta {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.62);
    flex-shrink: 0;
  }

  .cr-sticker-wrap {
    position: relative;
    display: inline-block;
  }
  .cr-sticker-img {
    width: 176px;
    height: 176px;
    object-fit: contain;
    border-radius: 16px;
    filter: drop-shadow(0 8px 20px rgba(0, 0, 0, 0.42));
  }
  .cr-sticker-time {
    position: absolute;
    right: 6px;
    bottom: 6px;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgba(10, 12, 20, 0.72);
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.85);
  }

  .cr-track-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    min-width: 260px;
    max-width: 340px;
    border-radius: 16px;
    background: rgba(26, 28, 44, 0.92);
    border: 1px solid rgba(255, 255, 255, 0.12);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.34);
  }
  .cr-track-card.mine {
    background: linear-gradient(135deg, rgba(108, 92, 231, 0.45), rgba(32, 34, 56, 0.94));
  }
  .cr-tc-cov {
    width: 54px;
    height: 54px;
    border-radius: 10px;
    overflow: hidden;
    flex-shrink: 0;
  }
  .cr-tc-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .cr-tc-empty {
    width: 100%;
    height: 100%;
    background: rgba(255, 255, 255, 0.08);
    display: grid;
    place-items: center;
    font-size: 20px;
  }
  .cr-tc-empty.sm {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    font-size: 14px;
  }
  .cr-tc-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cr-tc-meta b {
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cr-tc-meta > span {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.65);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cr-tc-sub {
    display: flex;
    justify-content: space-between;
    font-size: 10.5px;
    color: rgba(255, 255, 255, 0.46);
    margin-top: 2px;
  }
  .cr-tc-play {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    border: none;
    background: #fff;
    color: #141418;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }
  .cr-tc-play:hover {
    transform: scale(1.06);
  }

  .cr-foot {
    position: relative;
    padding: 12px 16px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    background: rgba(14, 15, 24, 0.68);
  }
  .cr-input-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }
  .cr-input-bar input {
    flex: 1;
    border: none;
    background: transparent;
    color: #fff;
    font-size: 13.5px;
    outline: none;
  }
  .cr-input-bar input::placeholder {
    color: rgba(255, 255, 255, 0.42);
  }
  .cr-bar-btn {
    width: 34px;
    height: 34px;
    border-radius: 50%;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.7);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .cr-bar-btn:hover,
  .cr-bar-btn.active {
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
  }
  .cr-send-btn {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    border: none;
    background: #7c6cff;
    color: #fff;
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
  }
  .cr-send-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .cr-popover {
    position: absolute;
    bottom: calc(100% + 10px);
    background: rgba(18, 19, 30, 0.92);
    -webkit-backdrop-filter: blur(26px) saturate(160%);
    backdrop-filter: blur(26px) saturate(160%);
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 18px;
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.56);
    padding: 12px;
    z-index: 30;
    transform-origin: bottom left;
    animation: dmPopIn 0.18s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes dmPopIn {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }
  .cr-stickers-pop {
    left: 16px;
    width: 320px;
  }
  .cr-tracks-pop {
    right: 16px;
    width: 320px;
  }
  .cr-pop-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
    font-size: 12px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.8);
  }
  .cr-pop-head button {
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.6);
    cursor: pointer;
    display: grid;
    place-items: center;
  }
  .cr-stickers-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
    max-height: 260px;
    overflow-y: auto;
  }
  .cr-st-btn {
    border: none;
    background: rgba(255, 255, 255, 0.04);
    border-radius: 12px;
    padding: 4px;
    cursor: pointer;
    transition: transform 0.14s ease, background-color 0.14s ease;
  }
  .cr-st-btn:hover {
    background: rgba(124, 108, 255, 0.25);
    transform: scale(1.08);
  }
  .cr-st-btn img {
    width: 100%;
    aspect-ratio: 1;
    object-fit: contain;
    display: block;
  }
  .cr-tracks-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 280px;
    overflow-y: auto;
  }
  .cr-tp-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px;
    border-radius: 10px;
    border: none;
    background: rgba(255, 255, 255, 0.04);
    color: #fff;
    cursor: pointer;
    text-align: left;
  }
  .cr-tp-row:hover {
    background: rgba(124, 108, 255, 0.24);
  }
  .cr-tp-row img {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    object-fit: cover;
    flex-shrink: 0;
  }
  .cr-tp-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .cr-tp-meta b {
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cr-tp-meta span {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.56);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .cr-empty-sm {
    text-align: center;
    padding: 18px 8px;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.5);
  }

  :global(html[data-air-mode="light"]) .chat-room {
    background: rgba(250, 250, 253, 0.94);
    border-color: rgba(19, 19, 22, 0.1);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cr-head {
    background: rgba(255, 255, 255, 0.84);
    border-bottom-color: rgba(19, 19, 22, 0.08);
  }
  :global(html[data-air-mode="light"]) .cr-peer-meta b,
  :global(html[data-air-mode="light"]) .cr-tp-row {
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cr-peer-meta span:not(.online),
  :global(html[data-air-mode="light"]) .cr-tp-meta span,
  :global(html[data-air-mode="light"]) .cr-empty-sm {
    color: #646674;
  }
  :global(html[data-air-mode="light"]) .cr-ico-btn,
  :global(html[data-air-mode="light"]) .cr-search-box,
  :global(html[data-air-mode="light"]) .cr-input-bar {
    background: rgba(255, 255, 255, 0.92);
    border-color: rgba(19, 19, 22, 0.12);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cr-input-bar input,
  :global(html[data-air-mode="light"]) .cr-search-box input {
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cr-online-dot {
    border-color: #fafafd;
  }
  :global(html[data-air-mode="light"]) .cr-popover {
    background: rgba(255, 255, 255, 0.98);
    border-color: rgba(19, 19, 22, 0.12);
    color: #131316;
  }
  :global(html[data-air-mode="light"]) .cr-tp-row {
    background: rgba(19, 19, 22, 0.04);
  }
</style>
