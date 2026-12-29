<script lang="ts">
  import { X, Bug, Send, MessageSquare, ArrowLeft, CheckCircle2, ImagePlus } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { player } from '../stores/player.svelte';

  const categories = [
    'Баг / Ошибка',
    'Не играет трек',
    'Проблема с Volna Jam / Cloud',
    'Предложение / Идея',
    'Уязвимость / Безопасность',
  ];

  let tab = $state<'new' | 'tickets'>('new');
  let category = $state(categories[0]);
  let message = $state('');
  let contact = $state('');
  let screenshots = $state<string[]>([]);
  let busy = $state(false);
  let err = $state('');
  let replyText = $state('');
  let replyBusy = $state(false);
  let chatFeed: HTMLDivElement | undefined = $state();
  let backdropPointerDown = false;

  $effect(() => {
    if (cloud.bugReportOpen) {
      if (cloud.ticketUnread > 0) {
        tab = 'tickets';
        cloud.clearTicketUnread();
      }
      if (cloud.token) {
        cloud.loadTickets();
      }
    }
  });

  function closeModal() {
    if (tab === 'tickets') {
      cloud.clearTicketUnread();
    }
    cloud.bugReportOpen = false;
  }

  $effect(() => {
    const _len = cloud.activeTicketMessages.length;
    if (tab === 'tickets' && cloud.activeTicket && chatFeed && _len >= 0) {
      queueMicrotask(() => {
        if (chatFeed) chatFeed.scrollTop = chatFeed.scrollHeight;
      });
    }
  });

  async function compressScreenshot(file: File): Promise<string | null> {
    return new Promise((resolve) => {
      const url = URL.createObjectURL(file);
      const img = new Image();
      img.onload = () => {
        const maxSide = 1280;
        const scale = Math.min(1, maxSide / Math.max(img.width, img.height));
        const w = Math.max(1, Math.round(img.width * scale));
        const h = Math.max(1, Math.round(img.height * scale));
        const cv = document.createElement('canvas');
        cv.width = w;
        cv.height = h;
        const ctx = cv.getContext('2d');
        if (ctx) {
          ctx.drawImage(img, 0, 0, w, h);
          const dataUrl = cv.toDataURL('image/jpeg', 0.78);
          URL.revokeObjectURL(url);
          resolve(dataUrl.length <= 310_000 ? dataUrl : null);
        } else {
          URL.revokeObjectURL(url);
          resolve(null);
        }
      };
      img.onerror = () => {
        URL.revokeObjectURL(url);
        resolve(null);
      };
      img.src = url;
    });
  }

  async function addScreenshotFiles(files: FileList | File[]) {
    for (const f of Array.from(files)) {
      if (screenshots.length >= 3) break;
      if (!f.type.startsWith('image/')) continue;
      const d = await compressScreenshot(f);
      if (d) screenshots = [...screenshots, d];
      else err = 'Скриншот слишком тяжёлый даже после сжатия';
    }
  }

  function onPaste(e: ClipboardEvent) {
    if (tab !== 'new' || !e.clipboardData?.files?.length) return;
    addScreenshotFiles(e.clipboardData.files);
  }

  async function submit() {
    if (busy) return;
    const msg = message.trim();
    if (msg.length < 5) {
      err = 'Опиши проблему чуть подробнее (минимум 5 символов)';
      return;
    }
    err = '';
    busy = true;
    try {
      const res = await cloud.submitBugReport({
        category,
        message: msg,
        contact: contact.trim(),
        screenshots,
      });
      message = '';
      screenshots = [];
      player.showToast('Репорт отправлен! Поддержка ответит в тикете ❤️');
      if (cloud.token && res?.id) {
        tab = 'tickets';
        await cloud.loadTickets();
        await cloud.openTicket(res.id);
      } else {
        cloud.bugReportOpen = false;
      }
    } catch (e) {
      err = String(e);
    } finally {
      busy = false;
    }
  }

  async function sendReply() {
    if (!cloud.activeTicket || replyBusy) return;
    const txt = replyText.trim();
    if (!txt) return;
    replyBusy = true;
    try {
      await cloud.sendTicketMessage(cloud.activeTicket.id, txt);
      replyText = '';
    } catch (e) {
      player.showToast(String(e));
    } finally {
      replyBusy = false;
    }
  }

  function fmtTime(tsMs: number): string {
    try {
      return new Date(tsMs).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
    } catch {
      return '';
    }
  }
</script>

{#if cloud.bugReportOpen}
  <div
    class="br-bg"
    role="dialog"
    aria-modal="true"
    aria-label="Поддержка и баг-репорты"
    tabindex="-1"
    onpointerdown={(e) => {
      backdropPointerDown = e.target === e.currentTarget;
    }}
    onclick={(e) => {
      if (backdropPointerDown && e.target === e.currentTarget) {
        closeModal();
      }
      backdropPointerDown = false;
    }}
    onkeydown={(e) => e.key === 'Escape' && closeModal()}
  >
    <div class="br-modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()} onpaste={onPaste}>
      <div class="br-head">
        <div class="br-title"><Bug size={17} /> Поддержка Volna</div>
        <button type="button" class="br-close" onclick={closeModal}>
          <X size={16} />
        </button>
      </div>

      <div class="br-tabs">
        <button
          type="button"
          class="br-tab"
          class:active={tab === 'new'}
          onclick={() => (tab = 'new')}
        >
          Новый репорт
        </button>
        <button
          type="button"
          class="br-tab"
          class:active={tab === 'tickets'}
          onclick={() => {
            tab = 'tickets';
            cloud.clearTicketUnread();
            if (cloud.token) cloud.loadTickets();
          }}
        >
          <MessageSquare size={13} /> Мои тикеты
          {#if cloud.ticketUnread > 0}
            <span class="br-badge">{cloud.ticketUnread}</span>
          {/if}
        </button>
      </div>

      {#if tab === 'new'}
        <p class="br-note">
          Сообщение уйдёт напрямую создателю и саппортам в Telegram. Если ты вошёл в Volna ID, переписка откроется в тикете.
        </p>

        <label class="br-lbl">
          <span>Категория</span>
          <select bind:value={category}>
            {#each categories as c}
              <option value={c}>{c}</option>
            {/each}
          </select>
        </label>

        <label class="br-lbl">
          <span>Что пошло не так?</span>
          <textarea
            bind:value={message}
            rows="4"
            maxlength="1500"
            placeholder="Опиши баг, шаги воспроизведения или идею..."
          ></textarea>
        </label>

        <label class="br-lbl">
          <span>Контакт для ответа (необязательно)</span>
          <input bind:value={contact} maxlength="100" placeholder="@telegram или Discord" />
        </label>

        <div class="br-shots-sec">
          <label class="br-shot-add">
            <ImagePlus size={14} /> Прикрепить скриншоты (до 3 шт., или Ctrl+V)
            <input
              type="file"
              accept="image/*"
              multiple
              style="display:none"
              onchange={(e) => {
                if (e.currentTarget.files) addScreenshotFiles(e.currentTarget.files);
                e.currentTarget.value = '';
              }}
            />
          </label>
          {#if screenshots.length > 0}
            <div class="br-shots-grid">
              {#each screenshots as src, idx}
                <div class="br-shot-thumb">
                  <img {src} alt="Скриншот" />
                  <button type="button" onclick={() => (screenshots = screenshots.filter((_, i) => i !== idx))}>✕</button>
                </div>
              {/each}
            </div>
          {/if}
        </div>

        {#if err}
          <div class="br-err">{err}</div>
        {/if}

        <button type="button" class="br-submit" disabled={busy} onclick={submit}>
          <Send size={14} /> {busy ? 'Отправка...' : 'Отправить репорт'}
        </button>
      {:else if !cloud.token}
        <div class="br-empty">Войди в Volna ID во вкладке «Сообщество», чтобы вести переписку с поддержкой по тикетам.</div>
      {:else if cloud.activeTicket}
        {@const tk = cloud.activeTicket}
        <div class="tk-bar">
          <button type="button" class="tk-back" onclick={() => (cloud.activeTicket = null)}>
            <ArrowLeft size={14} /> Назад
          </button>
          <span class="tk-id">#{tk.id} • {tk.category}</span>
          {#if tk.status === 'open'}
            <button type="button" class="tk-close-btn" onclick={() => cloud.closeTicket(tk.id)}>
              <CheckCircle2 size={13} /> Закрыть
            </button>
          {:else}
            <span class="tk-closed-pill">Закрыт</span>
          {/if}
        </div>

        <div class="tk-feed" bind:this={chatFeed}>
          {#each cloud.activeTicketMessages as m (m.id)}
            {#if m.sender_role === 'system'}
              <div class="tk-sys">{m.text}</div>
            {:else}
              <div class="tk-msg" class:sup={m.sender_role === 'support'} class:usr={m.sender_role === 'user'}>
                <div class="tk-mhead">
                  <span>{m.sender_role === 'support' ? `🛟 ${m.sender_name}` : m.sender_name}</span>
                  <span>{fmtTime(m.created_at)}</span>
                </div>
                <div class="tk-mtxt">{m.text}</div>
              </div>
            {/if}
          {/each}
        </div>

        {#if tk.status === 'open'}
          <div class="tk-in-row">
            <input
              bind:value={replyText}
              maxlength="1500"
              placeholder="Написать в поддержку..."
              onkeydown={(e) => e.key === 'Enter' && sendReply()}
            />
            <button type="button" class="tk-send" disabled={replyBusy} onclick={sendReply}>
              <Send size={14} />
            </button>
          </div>
        {:else}
          <div class="br-empty" style="padding:10px">Тикет закрыт. Если проблема осталась — создай новый репорт.</div>
        {/if}
      {:else}
        <div class="tk-list">
          {#if cloud.loadingTickets}
            <div class="br-empty">Загрузка тикетов...</div>
          {:else if cloud.tickets.length === 0}
            <div class="br-empty">Тикетов пока нет.</div>
          {:else}
            {#each cloud.tickets as t (t.id)}
              <button type="button" class="tk-item" onclick={() => cloud.openTicket(t.id)}>
                <div class="tk-item-top">
                  <span class="tk-item-cat">{t.category}</span>
                  <span class="tk-st" class:open={t.status === 'open'}>
                    {t.status === 'open' ? 'Открыт' : 'Закрыт'}
                  </span>
                </div>
                <div class="tk-item-msg">{t.message}</div>
              </button>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .br-bg {
    position: fixed;
    inset: 0;
    z-index: 9500;
    background: rgba(5, 7, 12, 0.72);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .br-modal {
    width: min(490px, 100%);
    max-height: 84vh;
    border-radius: 20px;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--bg-elevated, rgba(16, 18, 28, 0.96));
    border: 1px solid var(--line, rgba(255, 255, 255, 0.14));
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.45);
    color: var(--ink, #fff);
  }
  .br-head { display: flex; align-items: center; justify-content: space-between; }
  .br-title { display: flex; align-items: center; gap: 8px; font-weight: 800; font-size: 16px; color: var(--ink, #fff); }
  .br-close {
    width: 28px; height: 28px; border-radius: 50%; border: 1px solid var(--line, transparent);
    background: var(--glass, rgba(255, 255, 255, 0.08)); color: var(--ink, #fff); cursor: pointer;
    display: flex; align-items: center; justify-content: center;
  }
  .br-tabs {
    display: grid; grid-template-columns: 1fr 1fr; gap: 6px; padding: 4px;
    border-radius: 12px; background: var(--glass, rgba(255,255,255,0.05));
    border: 1px solid var(--line, transparent);
  }
  .br-tab {
    display: inline-flex; align-items: center; justify-content: center; gap: 6px;
    padding: 7px 10px; border-radius: 9px; border: none; background: transparent;
    color: var(--muted, rgba(255,255,255,0.68)); font-size: 12.5px; font-weight: 700; cursor: pointer;
  }
  .br-tab.active { background: var(--surface-hover, rgba(255,255,255,0.14)); color: var(--ink, #fff); }
  .br-badge {
    min-width: 16px; height: 16px; padding: 0 5px; border-radius: 999px;
    background: #ef4444; color: #fff; font-size: 10px; font-weight: 800;
    display: inline-flex; align-items: center; justify-content: center;
  }
  .br-note { margin: 0; font-size: 12px; color: var(--muted, rgba(255, 255, 255, 0.62)); line-height: 1.45; }
  .br-lbl { display: flex; flex-direction: column; gap: 5px; font-size: 12px; font-weight: 600; color: var(--ink, rgba(255,255,255,0.8)); }
  .br-lbl select, .br-lbl input, .br-lbl textarea {
    width: 100%; box-sizing: border-box; padding: 9px 12px; border-radius: 10px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.14)); background: var(--surface, rgba(0, 0, 0, 0.35));
    color: var(--ink, #fff); font-family: inherit; font-size: 13px; resize: vertical;
  }
  .br-lbl select option { background: var(--bg-elevated, #141622); color: var(--ink, #fff); }
  .br-err { font-size: 12.5px; color: #fca5a5; }
  .br-shots-sec { display: flex; flex-direction: column; gap: 8px; }
  .br-shot-add {
    display: inline-flex; align-items: center; gap: 6px; width: fit-content;
    padding: 6px 11px; border-radius: 9px; border: 1px dashed var(--line, rgba(255,255,255,0.24));
    background: var(--glass, rgba(255,255,255,0.04)); color: var(--ink, rgba(255,255,255,0.82));
    font-size: 12px; font-weight: 600; cursor: pointer;
  }
  .br-shots-grid { display: flex; gap: 8px; flex-wrap: wrap; }
  .br-shot-thumb {
    position: relative; width: 78px; height: 56px; border-radius: 8px; overflow: hidden;
    border: 1px solid var(--line, rgba(255,255,255,0.18));
  }
  .br-shot-thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .br-shot-thumb button {
    position: absolute; top: 2px; right: 2px; width: 18px; height: 18px; border-radius: 50%;
    border: none; background: rgba(0,0,0,0.75); color: #fff; font-size: 10px; cursor: pointer;
    display: flex; align-items: center; justify-content: center; padding: 0;
  }
  .br-submit {
    display: inline-flex; align-items: center; justify-content: center; gap: 8px;
    padding: 10px 16px; border-radius: 11px; border: none;
    background: rgb(var(--dw-a)); color: #fff; font-weight: 700; font-size: 13.5px; cursor: pointer;
  }
  .br-submit:disabled { opacity: 0.6; cursor: default; }
  .br-empty { text-align: center; font-size: 12.5px; color: var(--muted, rgba(255,255,255,0.6)); padding: 24px 12px; }
  .tk-list { display: flex; flex-direction: column; gap: 8px; overflow-y: auto; max-height: 360px; }
  .tk-item {
    display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border-radius: 12px;
    border: 1px solid var(--line, rgba(255,255,255,0.1)); background: var(--glass, rgba(255,255,255,0.05));
    color: var(--ink, #fff); text-align: left; cursor: pointer;
  }
  .tk-item:hover { background: var(--surface-hover, rgba(255,255,255,0.09)); }
  .tk-item-top { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .tk-item-cat { font-size: 12.5px; font-weight: 700; }
  .tk-st { font-size: 10.5px; font-weight: 700; padding: 2px 7px; border-radius: 999px; background: rgba(156,163,175,0.18); color: var(--muted, #9ca3af); }
  .tk-st.open { background: rgba(34,197,94,0.18); color: #86efac; }
  .tk-item-msg { font-size: 12px; color: var(--muted, rgba(255,255,255,0.65)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tk-bar { display: flex; align-items: center; gap: 8px; }
  .tk-back, .tk-close-btn {
    display: inline-flex; align-items: center; gap: 4px; padding: 5px 9px; border-radius: 8px;
    border: 1px solid var(--line, rgba(255,255,255,0.14)); background: var(--glass, rgba(255,255,255,0.08));
    color: var(--ink, #fff); font-size: 11.5px; font-weight: 600; cursor: pointer;
  }
  .tk-id { flex: 1; font-size: 12px; font-weight: 700; color: var(--muted, rgba(255,255,255,0.8)); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tk-closed-pill { font-size: 11px; padding: 3px 8px; border-radius: 999px; background: rgba(156,163,175,0.18); color: var(--muted, #9ca3af); }
  .tk-feed {
    display: flex; flex-direction: column; gap: 8px; overflow-y: auto; max-height: 280px; min-height: 140px;
    padding: 4px 2px;
  }
  .tk-sys { text-align: center; font-size: 11px; color: var(--muted, rgba(255,255,255,0.45)); padding: 2px 8px; }
  .tk-msg {
    max-width: 86%; padding: 8px 11px; border-radius: 12px; font-size: 12.5px; line-height: 1.4;
    display: flex; flex-direction: column; gap: 3px;
  }
  .tk-msg.usr { align-self: flex-end; background: rgba(var(--dw-a), 0.25); border: 1px solid rgba(var(--dw-b), 0.35); }
  .tk-msg.sup { align-self: flex-start; background: rgba(59, 130, 246, 0.2); border: 1px solid rgba(96, 165, 250, 0.38); }
  .tk-mhead { display: flex; justify-content: space-between; gap: 10px; font-size: 10.5px; color: var(--muted, rgba(255,255,255,0.65)); font-weight: 700; }
  .tk-mtxt { color: var(--ink, #fff); white-space: pre-wrap; word-break: break-word; }
  .tk-in-row { display: flex; gap: 6px; }
  .tk-in-row input {
    flex: 1; min-width: 0; padding: 9px 11px; border-radius: 10px;
    border: 1px solid var(--line, rgba(255,255,255,0.14)); background: var(--surface, rgba(0,0,0,0.34)); color: var(--ink, #fff); font-size: 13px; outline: none;
  }
  .tk-send {
    width: 36px; height: 36px; border-radius: 10px; border: none;
    background: rgb(var(--dw-a)); color: #fff; cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0;
  }

  :global(:root[data-air-theme="light"]) .br-tabs,
  :global(:root[data-air-theme="pearl"]) .br-tabs {
    background: rgba(0, 0, 0, 0.05);
  }
  :global(:root[data-air-theme="light"]) .br-tab.active,
  :global(:root[data-air-theme="pearl"]) .br-tab.active {
    background: #ffffff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.1);
  }
  :global(:root[data-air-theme="light"]) .br-lbl select,
  :global(:root[data-air-theme="light"]) .br-lbl input,
  :global(:root[data-air-theme="light"]) .br-lbl textarea,
  :global(:root[data-air-theme="light"]) .tk-in-row input,
  :global(:root[data-air-theme="pearl"]) .br-lbl select,
  :global(:root[data-air-theme="pearl"]) .br-lbl input,
  :global(:root[data-air-theme="pearl"]) .br-lbl textarea,
  :global(:root[data-air-theme="pearl"]) .tk-in-row input {
    background: #f3f4f6;
    border-color: rgba(0, 0, 0, 0.14);
    color: #131316;
  }
  :global(:root[data-air-theme="light"]) .br-err,
  :global(:root[data-air-theme="pearl"]) .br-err {
    color: #dc2626;
  }
  :global(:root[data-air-theme="light"]) .tk-st.open,
  :global(:root[data-air-theme="pearl"]) .tk-st.open {
    color: #15803d;
  }
  :global(:root[data-air-theme="light"]) .tk-msg.usr,
  :global(:root[data-air-theme="pearl"]) .tk-msg.usr {
    background: rgba(var(--dw-a), 0.14);
  }
  :global(:root[data-air-theme="light"]) .tk-msg.sup,
  :global(:root[data-air-theme="pearl"]) .tk-msg.sup {
    background: rgba(59, 130, 246, 0.12);
  }
</style>
