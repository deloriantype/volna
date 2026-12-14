<script lang="ts">
  import { X, RefreshCw, DownloadCloud, LogIn, LogOut } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { check } from '@tauri-apps/plugin-updater';
  import { player, type AppSettings, type HotkeysConfig } from '../stores/player.svelte';
  import AddonsView from '../views/AddonsView.svelte';

  let tab = $state<'addons' | 'skins' | 'accounts' | 'hotkeys' | 'updates'>('addons');
  let draft = $state<AppSettings | null>(null);
  let recordingKey = $state<keyof Omit<HotkeysConfig, 'enabled'> | null>(null);
  let checkingUpdate = $state(false);
  let updateStatus = $state('');

  $effect(() => {
    if (player.settingsOpen && player.settings) {
      tab = player.settingsInitialTab;
      draft = {
        ...player.settings,
        hotkeys: {
          ...(player.settings.hotkeys ?? {
            enabled: true,
            play_pause: 'Alt+P',
            next_track: 'Alt+Right',
            prev_track: 'Alt+Left',
            like_track: 'Alt+L',
            copy_track: 'Ctrl+Shift+C',
            toggle_stage: 'Ctrl+Shift+B',
            toggle_zen: 'Ctrl+Shift+Z',
            vol_up: 'Alt+Up',
            vol_down: 'Alt+Down',
          }),
        },
      };
      recordingKey = null;
    }
  });

  function captureHotkey(e: KeyboardEvent, field: keyof Omit<HotkeysConfig, 'enabled'>) {
    e.preventDefault();
    e.stopPropagation();
    if (!draft) return;
    if (e.key === 'Escape') {
      draft.hotkeys[field] = '';
      recordingKey = null;
      return;
    }
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) return;
    const parts: string[] = [];
    if (e.ctrlKey) parts.push('Ctrl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');
    let k = e.key;
    if (k === ' ') k = 'Space';
    else if (k.startsWith('Arrow')) k = k.slice(5);
    else if (k.length === 1) k = k.toUpperCase();
    parts.push(k);
    draft.hotkeys[field] = parts.join('+');
    recordingKey = null;
  }

  async function save() {
    if (!draft) return;
    await player.saveSettings({
      ...draft,
      addons_config: player.addons,
    });
    if (draft.yandex_token) {
      try {
        player.account = await invoke('verify_yandex_token', { token: draft.yandex_token });
      } catch {
        player.showToast('Неверный OAuth-токен Яндекс Музыки');
      }
    }
    player.showToast('Настройки сохранены');
    player.settingsOpen = false;
  }

  async function discoverSc() {
    if (!draft) return;
    try {
      const cid = await invoke<string>('discover_sc_client_id');
      draft.soundcloud_client_id = cid;
      player.showToast(`Найден SoundCloud client_id: ${cid}`);
    } catch (e) {
      player.showToast(`Не удалось получить client_id: ${e}`);
    }
  }

  async function checkUpdates() {
    checkingUpdate = true;
    updateStatus = 'Проверка релизов на GitHub...';
    try {
      const upd = await check();
      if (upd) {
        updateStatus = `Доступна версия ${upd.version}! Нажмите для установки.`;
        await upd.downloadAndInstall();
      } else {
        updateStatus = 'Установлена последняя версия Volna.';
      }
    } catch (e) {
      updateStatus = `Не удалось проверить обновления: ${e}`;
    } finally {
      checkingUpdate = false;
    }
  }
</script>

{#if player.settingsOpen && draft}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div class="modal liquid-glass">
      <div class="modal-head">
        <h2>Настройки Volna</h2>
        <button class="btn-ghost" onclick={() => (player.settingsOpen = false)}>
          <X size={20} />
        </button>
      </div>

      <div class="tabs">
        <button class:active={tab === 'addons'} onclick={() => (tab = 'addons')}>Аддоны</button>
        <button class:active={tab === 'skins'} onclick={() => (tab = 'skins')}>Оформление</button>
        <button class:active={tab === 'accounts'} onclick={() => (tab = 'accounts')}>Аккаунты и сеть</button>
        <button class:active={tab === 'hotkeys'} onclick={() => (tab = 'hotkeys')}>Хоткеи</button>
        <button class:active={tab === 'updates'} onclick={() => (tab = 'updates')}>Обновления</button>
      </div>

      <div class="modal-body" class:addons-body={tab === 'addons'}>
        {#if tab === 'addons'}
          <AddonsView />
        {:else if tab === 'skins'}
          <p class="hint">Выбери стиль оформления интерфейса (сохраняется автоматически).</p>
          <div class="skin-grid">
            <button class="skin-card" class:active={player.skin === 'apple-dark'} onclick={(e) => player.setSkin('apple-dark', e, true)}>
              <div class="sk-prev sk-ad"><i></i><i></i><i></i></div>
              <b>Apple × DrainWave</b>
              <span>Dark · Aurora Glass</span>
            </button>
            <button class="skin-card" class:active={player.skin === 'apple-light'} onclick={(e) => player.setSkin('apple-light', e, true)}>
              <div class="sk-prev sk-al"><i></i><i></i><i></i></div>
              <b>Apple × DrainWave</b>
              <span>Light · Pearl Glass</span>
            </button>
            <button class="skin-card" class:active={player.skin === 'persona-dark'} onclick={(e) => player.setSkin('persona-dark', e, true)}>
              <div class="sk-prev sk-pd"><i></i><i></i><i></i></div>
              <b>Persona Jazz</b>
              <span>Dark · Midnight Velvet</span>
            </button>
            <button class="skin-card" class:active={player.skin === 'persona-light'} onclick={(e) => player.setSkin('persona-light', e, true)}>
              <div class="sk-prev sk-pl"><i></i><i></i><i></i></div>
              <b>Persona Jazz</b>
              <span>Light · Shibuya Zine</span>
            </button>
          </div>
        {:else if tab === 'accounts'}
          <div class="ym-auth-card">
            {#if player.account}
              <div class="ym-user">
                <span class="dot-on"></span>
                <div>
                  <div class="ym-name">{player.account.display_name}</div>
                  <div class="ym-sub">
                    @{player.account.login} {player.account.has_plus ? '• Яндекс Плюс' : ''}
                  </div>
                </div>
                <button class="sec-btn" style="margin-left:auto" onclick={() => player.logoutYandex()}>
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">Яндекс Музыка</div>
                  <div class="ym-sub">Вход в 1 клик через Яндекс ID, без копирования токена</div>
                </div>
                <button class="ym-login-btn" style="margin-left:auto" onclick={() => player.loginYandex()}>
                  <LogIn size={15} /> Войти через Яндекс ID
                </button>
              </div>
            {/if}

            <details class="manual-token">
              <summary>Ввести токен вручную (для продвинутых)</summary>
              <label style="margin-top:8px">
                OAuth-токен Яндекс Музыки
                <input type="password" bind:value={draft.yandex_token} placeholder="y0_AgAAAA..." />
              </label>
            </details>
          </div>

          <div class="ym-auth-card">
            {#if player.scAccount}
              <div class="ym-user">
                <span class="dot-on sc"></span>
                <div>
                  <div class="ym-name">{player.scAccount.username}</div>
                  <div class="ym-sub">@{player.scAccount.permalink} • SoundCloud</div>
                </div>
                <button class="sec-btn" style="margin-left:auto" onclick={() => player.logoutSoundCloud()}>
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">SoundCloud</div>
                  <div class="ym-sub">Вход в аккаунт для доступа к лайкам и стримингу</div>
                </div>
                <button class="sc-login-btn" style="margin-left:auto" onclick={() => player.loginSoundCloud()}>
                  <LogIn size={15} /> Войти в SoundCloud
                </button>
              </div>
            {/if}

            <details class="manual-token">
              <summary>Ручной client_id / OAuth (опционально)</summary>
              <div class="row-inline" style="margin-top:8px">
                <label style="flex:1">
                  SoundCloud client_id
                  <input bind:value={draft.soundcloud_client_id} placeholder="Автоопределение или вручную" />
                </label>
                <button class="sec-btn" onclick={discoverSc}>
                  <RefreshCw size={14} /> Авто
                </button>
              </div>
            </details>
          </div>

          <label>
            Прокси только для SoundCloud (SOCKS5 / HTTP, опционально)
            <input bind:value={draft.soundcloud_proxy} placeholder="socks5://127.0.0.1:10808 или http://127.0.0.1:8080" />
          </label>

          <div class="ym-auth-card">
            {#if player.spAccount}
              <div class="ym-user">
                <span class="dot-on sp"></span>
                <div>
                  <div class="ym-name">{player.spAccount.display_name}</div>
                  <div class="ym-sub">Spotify {player.spAccount.product ? `• ${player.spAccount.product}` : ''}</div>
                </div>
                <button class="sec-btn" style="margin-left:auto" onclick={() => player.logoutSpotify()}>
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">Spotify</div>
                  <div class="ym-sub">Вход для доступа к вашим лайкам, поиску и миксу в Волну</div>
                </div>
                <button class="sp-login-btn" style="margin-left:auto" onclick={() => player.loginSpotify()}>
                  <LogIn size={15} /> Войти в Spotify
                </button>
              </div>
            {/if}

            <details class="manual-token">
              <summary>Ручной Client ID / access_token / sp_dc и прокси Spotify</summary>
              <label style="margin-top:8px">
                Spotify Client ID (бесплатный, с developer.spotify.com)
                <input bind:value={draft.spotify_client_id} placeholder="32-символьный Client ID" />
              </label>
              <label style="margin-top:8px">
                Spotify Client Secret
                <input type="password" bind:value={draft.spotify_client_secret} placeholder="Client Secret" />
              </label>
              <label style="margin-top:8px">
                Spotify access_token (Bearer, опционально)
                <input type="password" bind:value={draft.spotify_access_token} placeholder="BQ..." />
              </label>
              <label style="margin-top:8px">
                Spotify sp_dc cookie (для автообновления токена)
                <input type="password" bind:value={draft.spotify_sp_dc} placeholder="AQ..." />
              </label>
              <label style="margin-top:8px">
                Spotify прокси (если пусто — используется прокси SoundCloud)
                <input bind:value={draft.spotify_proxy} placeholder="socks5://127.0.0.1:10808" />
              </label>
              <div class="row-inline" style="margin-top:8px">
                <button
                  class="sec-btn"
                  onclick={async () => {
                    if (!draft) return;
                    await player.saveSettings({ ...draft, addons_config: player.addons });
                    try {
                      player.spAccount = await invoke('verify_spotify_token');
                      player.showToast(`Spotify подключён: ${player.spAccount?.display_name}`);
                    } catch (e) {
                      player.showToast(`Spotify не подключён: ${e}`);
                    }
                  }}
                >
                  <RefreshCw size={14} /> Проверить подключение Spotify
                </button>
              </div>
            </details>
          </div>

          <label class="chk" style="margin-top:6px">
            <input type="checkbox" bind:checked={draft.minimize_to_tray} />
            <span><b>Сворачивать в трей при закрытии окна</b> (управление по ПКМ на иконке в трее)</span>
          </label>

          <div class="hint">
            Яндекс Музыка всегда работает напрямую. Прокси применяется к SoundCloud и Spotify.
          </div>
        {:else if tab === 'hotkeys'}
          <label class="chk">
            <input type="checkbox" bind:checked={draft.hotkeys.enabled} />
            <b>Глобальные хоткеи</b> (работают даже когда окно свёрнуто)
          </label>
          <div class="hk-list">
            {#each [
              ['play_pause', 'Пауза / Продолжить'],
              ['next_track', 'Следующий трек'],
              ['prev_track', 'Предыдущий трек'],
              ['like_track', 'Лайкнуть трек'],
              ['copy_track', 'Копировать название (CopyTrackName)'],
              ['toggle_stage', 'Сцена DrainWave (Ctrl+Shift+B)'],
              ['toggle_zen', 'Zen режим (Ctrl+Shift+Z)'],
              ['vol_up', 'Громкость +5%'],
              ['vol_down', 'Громкость -5%'],
            ] as [key, label]}
              {@const k = key as keyof Omit<HotkeysConfig, 'enabled'>}
              <div class="hk-row">
                <span>{label}</span>
                <button
                  class="hk-btn"
                  class:rec={recordingKey === k}
                  onclick={() => (recordingKey = k)}
                  onkeydown={(e) => recordingKey === k && captureHotkey(e, k)}
                >
                  {recordingKey === k ? 'Нажми клавиши... (Esc — сброс)' : (draft.hotkeys[k] || 'Не назначено')}
                </button>
              </div>
            {/each}
          </div>
        {:else if tab === 'updates'}
          <div class="mod-box">
            <p class="hint">Текущая версия: <b>0.1.0</b>. Автообновления подтягиваются из GitHub Releases.</p>
            <button class="sec-btn" onclick={checkUpdates} disabled={checkingUpdate}>
              <DownloadCloud size={15} /> Проверить обновления
            </button>
            {#if updateStatus}
              <p class="hint">{updateStatus}</p>
            {/if}
          </div>
        {/if}
      </div>

      {#if tab === 'accounts' || tab === 'hotkeys'}
        <div class="modal-foot">
          <button class="save-btn" onclick={save}>Сохранить</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 450;
    background: rgba(0, 0, 0, 0.62);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .modal {
    width: 980px;
    max-width: 94vw;
    height: 84vh;
    border-radius: 20px;
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .modal-head h2 {
    font-size: 18px;
    font-weight: 700;
  }

  .tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .tabs button {
    padding: 7px 14px;
    border-radius: 9px;
    border: none;
    background: rgba(255, 255, 255, 0.06);
    color: rgba(255, 255, 255, 0.7);
    font-size: 12.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
  }

  .tabs button.active {
    background: rgba(var(--dw-b), 0.25);
    color: #fff;
  }

  .modal-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-right: 4px;
  }

  .modal-body.addons-body {
    overflow: hidden;
    padding-right: 0;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.75);
  }

  label.chk {
    flex-direction: row;
    align-items: center;
    gap: 9px;
    cursor: pointer;
    font-size: 13px;
  }

  input:not([type='checkbox']):not([type='range']) {
    padding: 9px 11px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(0, 0, 0, 0.35);
    color: #fff;
    font-size: 13px;
    font-family: inherit;
    outline: none;
  }

  .row-inline {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }

  .sec-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    width: fit-content;
  }

  .mod-box {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
  }

  .hint {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.52);
    line-height: 1.45;
  }

  .modal-foot {
    display: flex;
    justify-content: flex-end;
  }

  .save-btn {
    padding: 10px 22px;
    border-radius: 11px;
    border: none;
    background: linear-gradient(90deg, rgb(var(--dw-b)), rgb(var(--dw-a)));
    color: #fff;
    font-weight: 700;
    font-size: 13px;
    font-family: inherit;
    cursor: pointer;
  }

  .ym-auth-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }

  .ym-user {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .dot-on {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: #22c55e;
    box-shadow: 0 0 10px #22c55e;
  }

  .ym-name {
    font-size: 14px;
    font-weight: 700;
    color: #fff;
  }

  .ym-sub {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.58);
    margin-top: 2px;
  }

  .ym-login-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 9px 16px;
    border-radius: 10px;
    border: none;
    background: #ffcc00;
    color: #111;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
  }

  .ym-login-btn:hover {
    background: #ffd633;
  }

  .dot-on.sc {
    background: #ff5500;
    box-shadow: 0 0 10px #ff5500;
  }

  .dot-on.sp {
    background: #1db954;
    box-shadow: 0 0 10px #1db954;
  }

  .sc-login-btn,
  .sp-login-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 9px 16px;
    border-radius: 10px;
    border: none;
    background: #ff5500;
    color: #fff;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    flex-shrink: 0;
  }

  .sp-login-btn {
    background: #1db954;
    color: #06180d;
  }

  .sc-login-btn:hover {
    background: #ff6a1f;
  }

  .sp-login-btn:hover {
    background: #1ed760;
  }

  .manual-token {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.5);
  }

  .manual-token summary {
    cursor: pointer;
    user-select: none;
  }

  .hk-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .hk-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 8px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.04);
    font-size: 12px;
  }

  .hk-btn {
    min-width: 150px;
    padding: 6px 12px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(0, 0, 0, 0.35);
    color: #fff;
    font-size: 12px;
    font-family: monospace;
    cursor: pointer;
  }

  .hk-btn.rec {
    border-color: rgb(var(--dw-b));
    background: rgba(var(--dw-b), 0.2);
  }

  .skin-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    margin-top: 6px;
  }

  .skin-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    text-align: left;
    border-radius: 18px;
    border: 2px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.04);
    color: #fff;
    font-family: inherit;
    cursor: pointer;
    transition: transform 0.2s ease, border-color 0.2s ease;
  }

  .skin-card:hover {
    transform: translateY(-3px);
  }

  .skin-card.active {
    border-color: rgb(var(--dw-b));
    box-shadow: 0 0 0 3px rgba(var(--dw-b), 0.28);
  }

  .skin-card b {
    font-size: 13.5px;
    margin-top: 6px;
  }

  .skin-card span {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.56);
  }

  .sk-prev {
    position: relative;
    height: 92px;
    border-radius: 12px;
    overflow: hidden;
  }

  .sk-prev i {
    position: absolute;
    display: block;
  }

  .sk-ad { background: radial-gradient(circle at 25% 30%, #6a3fd0, transparent 55%), radial-gradient(circle at 80% 80%, #2a8cff, transparent 55%), #080812; }
  .sk-ad i:nth-child(1) { inset: 12px 60% 12px 12px; border-radius: 10px; background: rgba(255,255,255,.14); }
  .sk-ad i:nth-child(2) { inset: 12px 12px 42px 44%; border-radius: 10px; background: rgba(255,255,255,.1); }
  .sk-ad i:nth-child(3) { left: 30%; right: 30%; bottom: 10px; height: 20px; border-radius: 99px; background: rgba(255,255,255,.2); }

  .sk-al { background: radial-gradient(circle at 25% 30%, #ffc7e3, transparent 55%), radial-gradient(circle at 80% 80%, #b6d4ff, transparent 55%), #f1f3fb; }
  .sk-al i:nth-child(1) { inset: 12px 60% 12px 12px; border-radius: 10px; background: rgba(255,255,255,.85); }
  .sk-al i:nth-child(2) { inset: 12px 12px 42px 44%; border-radius: 10px; background: rgba(255,255,255,.75); }
  .sk-al i:nth-child(3) { left: 30%; right: 30%; bottom: 10px; height: 20px; border-radius: 99px; background: rgba(255,255,255,.95); }

  .sk-pd { background: #0b0c12; }
  .sk-pd i:nth-child(1) { inset: 10px 62% 10px 10px; background: #161926; border: 2px solid #00d4ff; transform: skewX(-8deg); }
  .sk-pd i:nth-child(2) { inset: 12px 12px 44px 42%; background: #ff1e56; transform: skewX(-8deg); }
  .sk-pd i:nth-child(3) { left: 24%; right: 12%; bottom: 10px; height: 20px; background: #00d4ff; transform: skewX(-8deg); }

  .sk-pl { background: #f1ece1; }
  .sk-pl i:nth-child(1) { inset: 10px 62% 10px 10px; background: #243bff; border: 2px solid #12131a; transform: skewX(-8deg); }
  .sk-pl i:nth-child(2) { inset: 12px 12px 44px 42%; background: #12131a; transform: skewX(-8deg); }
  .sk-pl i:nth-child(3) { left: 24%; right: 12%; bottom: 10px; height: 20px; background: #ff244c; transform: skewX(-8deg); }
</style>
