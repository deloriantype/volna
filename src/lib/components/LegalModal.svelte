<script lang="ts">
  import { X, ShieldCheck, FileText } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';

  const TOS_KEY = 'volna_tos_accepted_v1';
  let tosAccepted = $state(localStorage.getItem(TOS_KEY) === '1');

  function acceptTos() {
    localStorage.setItem(TOS_KEY, '1');
    tosAccepted = true;
  }

  const docTitle = $derived(
    cloud.legalModalDoc === 'terms'
      ? 'Пользовательское соглашение'
      : cloud.legalModalDoc === 'privacy'
        ? 'Политика конфиденциальности'
        : 'Лицензия MIT'
  );
</script>

{#if !tosAccepted && !cloud.legalModalDoc}
  <div class="lg-bg" role="dialog" aria-modal="true" aria-label="Пользовательское соглашение">
    <div class="lg-modal sm liquid-glass">
      <div class="lg-head">
        <div class="lg-title"><ShieldCheck size={18} /> Добро пожаловать в Volna</div>
      </div>
      <p class="lg-p">
        Перед началом работы ознакомься с условиями использования клиента Volna и облачных сервисов Volna ID / Jam.
      </p>
      <div class="lg-links">
        <button type="button" class="lg-link" onclick={() => (cloud.legalModalDoc = 'terms')}>
          <FileText size={13} /> Пользовательское соглашение
        </button>
        <button type="button" class="lg-link" onclick={() => (cloud.legalModalDoc = 'privacy')}>
          <FileText size={13} /> Политика конфиденциальности
        </button>
        <button type="button" class="lg-link" onclick={() => (cloud.legalModalDoc = 'license')}>
          <FileText size={13} /> Лицензия MIT
        </button>
      </div>
      <button type="button" class="lg-accept" onclick={acceptTos}>Принять и продолжить</button>
    </div>
  </div>
{/if}

{#if cloud.legalModalDoc}
  <div
    class="lg-bg"
    role="dialog"
    aria-modal="true"
    aria-label={docTitle}
    tabindex="-1"
    onclick={() => (cloud.legalModalDoc = null)}
    onkeydown={(e) => e.key === 'Escape' && (cloud.legalModalDoc = null)}
  >
    <div class="lg-modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <div class="lg-head">
        <div class="lg-title"><FileText size={17} /> {docTitle}</div>
        <button type="button" class="lg-close" onclick={() => (cloud.legalModalDoc = null)}>
          <X size={16} />
        </button>
      </div>

      <div class="lg-body">
        {#if cloud.legalModalDoc === 'terms'}
          <h4>1. Общие положения</h4>
          <p>Volna — независимый музыкальный клиент с открытым исходным кодом, распространяемый по лицензии MIT «как есть» (AS IS).</p>
          <p>Приложение не является аффилированным продуктом Яндекс Музыки, Spotify, SoundCloud, Discord или Telegram. Все права на музыку и товарные знаки принадлежат их правообладателям.</p>
          <h4>2. Правила сообщества (Volna ID и Volna Jam)</h4>
          <p>Запрещается публиковать оскорбления, спам, шок-контент, фишинговые ссылки в никах, аватарках, названиях/обложках плейлистов и в чате комнат Jam, а также атаковать серверы Volna Cloud или выдавать себя за саппортов.</p>
          <h4>3. Модерация</h4>
          <p>Администрация вправе удалять плейлисты и обложки, сбрасывать никнеймы и аватарки, а также ограничивать доступ к Volna и Volna Cloud при нарушении правил.</p>
        {:else if cloud.legalModalDoc === 'privacy'}
          <h4>1. Локальное хранение</h4>
          <p>Настройки, эквалайзер, кэш аудио и токены музыкальных площадок (ЯМ, Spotify, SoundCloud) хранятся локально на вашем устройстве и передаются только соответствующим сервисам.</p>
          <h4>2. Облачное хранение (Volna Cloud)</h4>
          <p>При использовании Volna ID в базе Cloudflare D1 сохраняются ваш никнейм, аватарка, привязанный провайдер входа, достижения, публичные плейлисты и лайки (видимость лайков можно скрыть в настройках профиля).</p>
          <h4>3. Чат Jam и баг-репорты</h4>
          <p>Сообщения чата в Volna Jam хранятся только в оперативной памяти комнаты на время её работы (до 50 последних сообщений). Баг-репорты доставляются разработчику и саппортам в Telegram вместе с технической сводкой (версия, площадки, текущий трек).</p>
        {:else}
          <pre class="lg-pre">MIT License

Copyright (c) 2026 Volna (deloriantype)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.</pre>
        {/if}
      </div>

      <button type="button" class="lg-accept" onclick={() => (cloud.legalModalDoc = null)}>Закрыть</button>
    </div>
  </div>
{/if}

<style>
  .lg-bg {
    position: fixed;
    inset: 0;
    z-index: 9600;
    background: rgba(5, 7, 12, 0.78);
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .lg-modal {
    width: min(560px, 100%);
    max-height: 82vh;
    border-radius: 20px;
    padding: 22px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: var(--bg-elevated, rgba(16, 18, 28, 0.96));
    border: 1px solid var(--line, rgba(255, 255, 255, 0.14));
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.45);
    color: var(--ink, #fff);
  }
  .lg-modal.sm { width: min(430px, 100%); }
  .lg-head { display: flex; align-items: center; justify-content: space-between; }
  .lg-title { display: flex; align-items: center; gap: 8px; font-weight: 800; font-size: 16px; color: var(--ink, #fff); }
  .lg-close {
    width: 28px; height: 28px; border-radius: 50%; border: 1px solid var(--line, transparent);
    background: var(--glass, rgba(255, 255, 255, 0.08)); color: var(--ink, #fff); cursor: pointer;
    display: flex; align-items: center; justify-content: center;
  }
  .lg-p { margin: 0; font-size: 13px; color: var(--muted, rgba(255, 255, 255, 0.75)); line-height: 1.5; }
  .lg-links { display: flex; flex-direction: column; gap: 6px; }
  .lg-link {
    display: inline-flex; align-items: center; gap: 7px; padding: 8px 11px; border-radius: 10px;
    border: 1px solid var(--line, rgba(255,255,255,0.1)); background: var(--glass, rgba(255,255,255,0.05));
    color: var(--ink, rgba(255,255,255,0.9)); font-size: 12.5px; font-weight: 600; cursor: pointer; text-align: left;
  }
  .lg-link:hover { background: var(--surface-hover, rgba(255,255,255,0.1)); }
  .lg-body { overflow-y: auto; padding-right: 4px; font-size: 13px; color: var(--muted, rgba(255,255,255,0.8)); line-height: 1.55; }
  .lg-body h4 { margin: 12px 0 4px; font-size: 13.5px; color: var(--ink, #fff); }
  .lg-body h4:first-child { margin-top: 0; }
  .lg-body p { margin: 0 0 8px; }
  .lg-pre {
    margin: 0; white-space: pre-wrap; font-family: monospace; font-size: 11.5px;
    color: var(--ink, rgba(255,255,255,0.78)); background: var(--surface, rgba(0,0,0,0.3)); border: 1px solid var(--line, transparent); padding: 12px; border-radius: 10px;
  }
  .lg-accept {
    padding: 10px 16px; border-radius: 11px; border: none;
    background: rgb(var(--dw-a)); color: #fff; font-weight: 700; font-size: 13.5px; cursor: pointer;
  }
</style>
