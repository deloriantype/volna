<script lang="ts">
  import { X, Bug, Send } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { player } from '../stores/player.svelte';

  const categories = [
    'Баг / Ошибка',
    'Не играет трек',
    'Проблема с Volna Jam / Cloud',
    'Предложение / Идея',
    'Уязвимость / Безопасность',
  ];

  let category = $state(categories[0]);
  let message = $state('');
  let contact = $state('');
  let busy = $state(false);
  let err = $state('');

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
      await cloud.submitBugReport({ category, message: msg, contact: contact.trim() });
      message = '';
      cloud.bugReportOpen = false;
      player.showToast('Репорт отправлен! Спасибо за фидбек ❤️');
    } catch (e) {
      err = String(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if cloud.bugReportOpen}
  <div
    class="br-bg"
    role="dialog"
    aria-modal="true"
    aria-label="Сообщить о проблеме"
    tabindex="-1"
    onclick={() => (cloud.bugReportOpen = false)}
    onkeydown={(e) => e.key === 'Escape' && (cloud.bugReportOpen = false)}
  >
    <div class="br-modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <div class="br-head">
        <div class="br-title"><Bug size={17} /> Сообщить о проблеме</div>
        <button type="button" class="br-close" onclick={() => (cloud.bugReportOpen = false)}>
          <X size={16} />
        </button>
      </div>

      <p class="br-note">
        Сообщение уйдёт напрямую создателю и саппортам в Telegram. К репорту автоматически приложится версия Volna, активные площадки и текущий трек.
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

      {#if err}
        <div class="br-err">{err}</div>
      {/if}

      <button type="button" class="br-submit" disabled={busy} onclick={submit}>
        <Send size={14} /> {busy ? 'Отправка...' : 'Отправить репорт'}
      </button>
    </div>
  </div>
{/if}

<style>
  .br-bg {
    position: fixed;
    inset: 0;
    z-index: 9500;
    background: rgba(5, 7, 12, 0.72);
    backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .br-modal {
    width: min(460px, 100%);
    border-radius: 20px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: rgba(16, 18, 28, 0.95);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.7);
  }
  .br-head { display: flex; align-items: center; justify-content: space-between; }
  .br-title { display: flex; align-items: center; gap: 8px; font-weight: 800; font-size: 16px; color: #fff; }
  .br-close {
    width: 28px; height: 28px; border-radius: 50%; border: none;
    background: rgba(255, 255, 255, 0.08); color: #fff; cursor: pointer;
    display: flex; align-items: center; justify-content: center;
  }
  .br-note { margin: 0; font-size: 12px; color: rgba(255, 255, 255, 0.62); line-height: 1.45; }
  .br-lbl { display: flex; flex-direction: column; gap: 5px; font-size: 12px; font-weight: 600; color: rgba(255,255,255,0.8); }
  .br-lbl select, .br-lbl input, .br-lbl textarea {
    width: 100%; box-sizing: border-box; padding: 9px 12px; border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14); background: rgba(0, 0, 0, 0.35);
    color: #fff; font-family: inherit; font-size: 13px; resize: vertical;
  }
  .br-lbl select option { background: #141622; color: #fff; }
  .br-err { font-size: 12.5px; color: #fca5a5; }
  .br-submit {
    display: inline-flex; align-items: center; justify-content: center; gap: 8px;
    padding: 10px 16px; border-radius: 11px; border: none;
    background: rgb(var(--dw-a)); color: #fff; font-weight: 700; font-size: 13.5px; cursor: pointer;
  }
  .br-submit:disabled { opacity: 0.6; cursor: default; }
</style>
