<script lang="ts">
  import { X, RefreshCw, DownloadCloud, LogIn, LogOut, ShieldCheck, Copy, Zap, Plus, Trash2, ChevronDown } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import {
    player,
    AIR_THEMES,
    type AppSettings,
    type HotkeysConfig,
    type CustomHotkeyBinding,
    type DpiTargetProbe,
  } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { achievements } from '../stores/achievements.svelte';
  import AddonsView from '../views/AddonsView.svelte';

  interface DpiStatus {
    running: boolean;
    address: string;
    port: number;
    strategy: string;
    use_doh: boolean;
    active_connections: number;
    total_requests: number;
  }

  interface DpiTestReport {
    strategy: string;
    results: DpiTargetProbe[];
  }

  interface DpiAutoResult {
    selected_strategy: string;
    selected_label: string;
    results: DpiTargetProbe[];
  }

  type BuiltinHotkeyKey = Exclude<keyof HotkeysConfig, 'enabled' | 'custom_bindings'>;
  type RecordingTarget = { kind: 'builtin'; key: BuiltinHotkeyKey } | { kind: 'custom'; id: string } | null;

  const HOTKEY_ACTIONS: { id: string; label: string; desc: string; hasValue?: boolean; defaultVal?: number }[] = [
    { id: 'play_pause', label: 'Плей / Пауза', desc: 'Переключает воспроизведение и паузу' },
    { id: 'play', label: 'Плей', desc: 'Запускает воспроизведение' },
    { id: 'pause', label: 'Пауза', desc: 'Ставит воспроизведение на паузу' },
    { id: 'next_track', label: 'Следующий трек', desc: 'Переключает на следующий трек' },
    { id: 'prev_track', label: 'Предыдущий трек', desc: 'Переключает на предыдущий трек' },
    { id: 'repeat_toggle', label: 'Переключить Повтор', desc: 'Переключает режим повтора' },
    { id: 'repeat_off', label: 'Повтор выкл.', desc: 'Выключает повтор' },
    { id: 'repeat_all', label: 'Повтор плейлиста', desc: 'Включает повтор текущего списка' },
    { id: 'repeat_one', label: 'Повтор трека', desc: 'Включает повтор трека' },
    { id: 'shuffle_toggle', label: 'Переключить Шафл', desc: 'Переключает шафл' },
    { id: 'shuffle_on', label: 'Включить шафл', desc: 'Включает шафл' },
    { id: 'shuffle_off', label: 'Выключить шафл', desc: 'Выключает шафл' },
    { id: 'like_toggle', label: 'Переключить Лайк', desc: 'Ставит или снимает лайк' },
    { id: 'like_add', label: 'Поставить лайк', desc: 'Ставит лайк текущему треку' },
    { id: 'like_remove', label: 'Снять лайк', desc: 'Снимает лайк с текущего трека' },
    { id: 'dislike_track', label: 'Дизлайк', desc: 'Дизлайкает и пропускает трек' },
    { id: 'vol_up', label: 'Увеличить громкость', desc: 'Увеличивает громкость на заданный %', hasValue: true, defaultVal: 5 },
    { id: 'vol_down', label: 'Уменьшить громкость', desc: 'Уменьшает громкость на заданный %', hasValue: true, defaultVal: 5 },
    { id: 'vol_set', label: 'Громкость (%)', desc: 'Устанавливает громкость от 0 до 100%', hasValue: true, defaultVal: 50 },
    { id: 'mute_toggle', label: 'Вкл / выкл звук (Mute)', desc: 'Отключает или возвращает звук' },
    { id: 'seek_forward', label: 'Перемотка +10с', desc: 'Перематывает трек вперёд на 10 секунд' },
    { id: 'seek_backward', label: 'Перемотка -10с', desc: 'Перематывает трек назад на 10 секунд' },
    { id: 'copy_track', label: 'Копировать название', desc: 'Копирует исполнителя и название трека' },
    { id: 'toggle_stage', label: 'Сцена DrainWave', desc: 'Открывает или закрывает сцену' },
    { id: 'toggle_zen', label: 'Zen режим', desc: 'Скрывает интерфейс, оставляя обложку' },
    { id: 'toggle_mini', label: 'Мини-плеер', desc: 'Переключает компактный мини-плеер' },
  ];

  const HARDWARE_KEYS: { code: string; label: string }[] = [
    { code: 'AudioVolumeUp', label: 'Колёсико +' },
    { code: 'AudioVolumeDown', label: 'Колёсико -' },
    { code: 'AudioVolumeMute', label: 'Mute' },
    { code: 'MediaPlayPause', label: '⏯ Play/Pause' },
    { code: 'MediaTrackNext', label: '⏭ Next' },
    { code: 'MediaTrackPrevious', label: '⏮ Prev' },
    { code: 'MediaStop', label: '⏹ Stop' },
    { code: 'F7', label: 'F7' },
    { code: 'F8', label: 'F8' },
    { code: 'F9', label: 'F9' },
    { code: 'F10', label: 'F10' },
    { code: 'F11', label: 'F11' },
    { code: 'F12', label: 'F12' },
  ];

  let tab = $state<'addons' | 'skins' | 'features' | 'accounts' | 'hotkeys' | 'updates'>('addons');
  let draft = $state<AppSettings | null>(null);
  let recordingTarget = $state<RecordingTarget>(null);
  let checkingUpdate = $state(false);
  let installingUpdate = $state(false);
  let updateStatus = $state('');
  let updateInfo = $state<{
    current_version: string;
    latest_version: string;
    has_update: boolean;
    download_url: string | null;
    release_url: string;
    notes: string;
  } | null>(null);
  interface WinDivertStatus {
    installed: boolean;
    running: boolean;
    preset: string;
    dir: string;
  }

  let dpiStatus = $state<DpiStatus | null>(null);
  let winDivertStatus = $state<WinDivertStatus | null>(null);
  let winDivertBusy = $state(false);
  const isMac = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform || navigator.userAgent);
  let dpiProbes = $state<DpiTargetProbe[]>([]);
  let dpiTesting = $state(false);
  let dpiAutoSelecting = $state(false);

  // SoundCloud proxy field: collapsed by default, the input row slides out
  // when its title is clicked.
  let scProxyOpen = $state(false);

  let pendingAuth = $state<'yandex' | 'soundcloud' | 'spotify' | null>(null);
  let authPaste = $state('');
  let authBusy = $state(false);

  $effect(() => {
    if (pendingAuth === 'yandex' && player.account) {
      pendingAuth = null;
      authPaste = '';
    } else if (pendingAuth === 'soundcloud' && player.scAccount) {
      pendingAuth = null;
      authPaste = '';
    } else if (pendingAuth === 'spotify' && player.spAccount) {
      pendingAuth = null;
      authPaste = '';
    }
  });

  $effect(() => {
    const vkTok = player.settings?.vk_token;
    if (draft && vkTok && draft.vk_token !== vkTok) {
      draft = { ...draft, vk_token: vkTok };
    }
  });

  async function startBrowserAuth(platform: 'yandex' | 'soundcloud' | 'spotify') {
    pendingAuth = platform;
    authPaste = '';
    if (platform === 'yandex') await player.loginYandex(false);
    else if (platform === 'soundcloud') await player.loginSoundCloud(false);
    else await player.loginSpotify(true);
  }

  async function submitBrowserAuth(platform: 'yandex' | 'soundcloud' | 'spotify') {
    if (!authPaste.trim() || authBusy) return;
    authBusy = true;
    const ok = await player.completeBrowserAuth(platform, authPaste.trim());
    authBusy = false;
    if (ok) {
      pendingAuth = null;
      authPaste = '';
    }
  }

  function toggleScProxy() {
    scProxyOpen = !scProxyOpen;
  }

  // Priority like account dropdown (custom styled popover instead of a native select)
  let prioOpen = $state(false);
  let prioBtn = $state<HTMLButtonElement | undefined>();
  let prioPos = $state({ right: 0, top: 0, width: 220 });

  function prioOptions() {
    return [
      { id: 'yandex', label: 'Яндекс Музыка', connected: !!player.account },
      { id: 'spotify', label: 'Spotify', connected: !!player.spAccount },
      { id: 'soundcloud', label: 'SoundCloud', connected: !!player.scAccount },
    ];
  }

  function prioLabel(id: string): string {
    return prioOptions().find((o) => o.id === id)?.label || '— аккаунт —';
  }

  function togglePrioMenu() {
    if (!draft || !draft.like_priority_enabled) return;
    if (!prioOpen && prioBtn) {
      const r = prioBtn.getBoundingClientRect();
      prioPos = {
        right: Math.max(8, Math.round(window.innerWidth - r.right)),
        top: Math.round(r.bottom + 6),
        width: Math.max(210, Math.round(r.width)),
      };
    }
    prioOpen = !prioOpen;
  }

  function choosePrio(id: string) {
    if (draft) {
      draft.like_priority_account = id;
      // the dropdown is disabled until the checkbox is on — selecting enables it
      draft.like_priority_enabled = true;
    }
    prioOpen = false;
  }

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  $effect(() => {
    if (!draft) {
      prioOpen = false;
      scProxyOpen = false;
    }
  });

  $effect(() => {
    if (!prioOpen) return;
    const close = (e: PointerEvent) => {
      const t = e.target as Element | null;
      if (t && t.closest && (t.closest('[data-prio-pop]') || t.closest('[data-prio-btn]'))) return;
      prioOpen = false;
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && prioOpen) {
        e.stopPropagation();
        prioOpen = false;
      }
    };
    const onResize = () => {
      prioOpen = false;
    };
    window.addEventListener('pointerdown', close, true);
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('pointerdown', close, true);
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('resize', onResize);
    };
  });

  async function refreshDpiStatus() {
    try {
      dpiStatus = await invoke<DpiStatus>('get_dpi_status');
    } catch {
      dpiStatus = null;
    }
    if (!isMac) {
      try {
        winDivertStatus = await invoke<WinDivertStatus>('get_windivert_status');
      } catch {
        winDivertStatus = null;
      }
    }
  }

  async function startWinDivert() {
    if (!draft || winDivertBusy) return;
    winDivertBusy = true;
    try {
      const st = await invoke<WinDivertStatus>('start_windivert_dpi', {
        preset: draft.windivert_preset ?? 'fake_multisplit',
      });
      winDivertStatus = st;
      draft.dpi_mode = 'windivert';
      draft.dpi_bypass_enabled = true;
      await refreshDpiStatus();
      dpiProbes = await invoke<DpiTargetProbe[]>('test_direct_connection');
      player.showToast('WinDivert (Zapret) запущен');
    } catch (e) {
      player.showToast(`Ошибка WinDivert: ${e}`);
    } finally {
      winDivertBusy = false;
    }
  }

  async function stopWinDivert() {
    if (winDivertBusy) return;
    winDivertBusy = true;
    try {
      winDivertStatus = await invoke<WinDivertStatus>('stop_windivert_dpi');
      player.showToast('WinDivert остановлен');
    } catch (e) {
      player.showToast(`Ошибка остановки WinDivert: ${e}`);
    } finally {
      winDivertBusy = false;
    }
  }

  async function copyDpiAddress() {
    if (!dpiStatus) return;
    try {
      await navigator.clipboard.writeText(dpiStatus.address);
      player.showToast(`Скопировано: ${dpiStatus.address}`);
    } catch {
      player.showToast(dpiStatus.address);
    }
  }

  let extBusy = $state(false);
  let extPath = $state('');

  async function exportExtension() {
    if (extBusy) return;
    extBusy = true;
    try {
      const dir = await invoke<string>('export_browser_extension');
      extPath = dir;
      try {
        await navigator.clipboard.writeText(dir);
      } catch {}
      player.showToast('Папка расширения открыта и путь скопирован');
    } catch (e) {
      player.showToast(`Ошибка экспорта расширения: ${e}`);
    } finally {
      extBusy = false;
    }
  }

  async function testDpi() {
    if (!draft || dpiTesting || dpiAutoSelecting) return;
    dpiTesting = true;
    try {
      const report = await invoke<DpiTestReport>('test_dpi_connection', {
        strategy: draft.dpi_strategy,
      });
      dpiProbes = report.results;
      await refreshDpiStatus();
    } catch (e) {
      player.showToast(`Ошибка проверки DPI: ${e}`);
    } finally {
      dpiTesting = false;
    }
  }

  async function autoSelectDpi() {
    if (!draft || dpiTesting || dpiAutoSelecting) return;
    dpiAutoSelecting = true;
    try {
      const res = await invoke<DpiAutoResult>('auto_select_dpi_strategy');
      draft.dpi_strategy = res.selected_strategy;
      draft.dpi_bypass_enabled = true;
      dpiProbes = res.results;
      await refreshDpiStatus();
      player.showToast(`Выбрана стратегия: ${res.selected_label}`);
    } catch (e) {
      player.showToast(`Ошибка автоподбора: ${e}`);
    } finally {
      dpiAutoSelecting = false;
    }
  }

  let wasSettingsOpen = false;
  $effect(() => {
    const isOpen = player.settingsOpen;
    if (isOpen && !wasSettingsOpen && player.settings) {
      wasSettingsOpen = true;
      tab = player.settingsInitialTab;
      draft = structuredClone($state.snapshot(player.settings));
      if (!draft.hotkeys) {
        draft.hotkeys = {
          enabled: false,
          play_pause: 'Alt+P',
          next_track: 'Alt+Right',
          prev_track: 'Alt+Left',
          like_track: 'Alt+L',
          copy_track: 'Ctrl+Shift+C',
          toggle_stage: 'Ctrl+Shift+B',
          toggle_zen: 'Ctrl+Shift+Z',
          vol_up: 'Alt+Up',
          vol_down: 'Alt+Down',
          custom_bindings: [],
        };
      }
      recordingTarget = null;
      // show the SoundCloud proxy field right away if a proxy is already configured
      scProxyOpen = !!draft.soundcloud_proxy.trim();
      refreshDpiStatus();
    } else if (!isOpen) {
      wasSettingsOpen = false;
    }
  });

  function persistHotkeysNow() {
    if (!draft) return;
    const base = player.settings ?? draft;
    const next = structuredClone($state.snapshot({
      ...base,
      hotkeys: draft.hotkeys,
    }));
    player.saveSettingsDebounced(next, 120);
  }

  function applyShortcutString(val: string) {
    if (!draft || !recordingTarget) return;
    if (recordingTarget.kind === 'builtin') {
      draft.hotkeys[recordingTarget.key] = val;
    } else {
      const targetId = recordingTarget.id;
      const list = draft.hotkeys.custom_bindings ?? [];
      const item = list.find((b) => b.id === targetId);
      if (item) item.shortcut = val;
    }
    recordingTarget = null;
    persistHotkeysNow();
  }

  function formatShortcutFromEvent(e: KeyboardEvent): string | null {
    if (['Control', 'Alt', 'Shift', 'Meta'].includes(e.key)) return null;
    const parts: string[] = [];
    if (e.ctrlKey) parts.push('Ctrl');
    if (e.altKey) parts.push('Alt');
    if (e.shiftKey) parts.push('Shift');

    let k = e.key;
    const code = e.code || '';
    if (k === 'VolumeUp' || k === 'AudioVolumeUp' || code === 'AudioVolumeUp' || code === 'VolumeUp') {
      k = 'AudioVolumeUp';
    } else if (k === 'VolumeDown' || k === 'AudioVolumeDown' || code === 'AudioVolumeDown' || code === 'VolumeDown') {
      k = 'AudioVolumeDown';
    } else if (k === 'VolumeMute' || k === 'AudioVolumeMute' || code === 'AudioVolumeMute' || code === 'VolumeMute') {
      k = 'AudioVolumeMute';
    } else if (k === 'MediaPlayPause' || k === 'MediaPlay' || k === 'MediaPause' || code === 'MediaPlayPause') {
      k = 'MediaPlayPause';
    } else if (k === 'MediaTrackNext' || k === 'MediaNextTrack' || code === 'MediaTrackNext') {
      k = 'MediaTrackNext';
    } else if (k === 'MediaTrackPrevious' || k === 'MediaPrevTrack' || k === 'MediaPreviousTrack' || code === 'MediaTrackPrevious') {
      k = 'MediaTrackPrevious';
    } else if (k === 'MediaStop' || code === 'MediaStop') {
      k = 'MediaStop';
    } else if (/^F([1-9]|1[0-2])$/.test(code)) {
      k = code;
    } else if (k === ' ') {
      k = 'Space';
    } else if (k.startsWith('Arrow')) {
      k = k.slice(5);
    } else if (code.startsWith('Numpad')) {
      k = code;
    } else if (k.length === 1) {
      k = k.toUpperCase();
    }
    parts.push(k);
    return parts.join('+');
  }

  function captureHotkey(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (!draft || !recordingTarget) return;
    if (e.key === 'Escape') {
      applyShortcutString('');
      return;
    }
    const combo = formatShortcutFromEvent(e);
    if (combo) applyShortcutString(combo);
  }

  function addCustomHotkey() {
    if (!draft) return;
    const next: CustomHotkeyBinding = {
      id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      action: 'play_pause',
      shortcut: '',
    };
    draft.hotkeys.custom_bindings = [...(draft.hotkeys.custom_bindings ?? []), next];
    persistHotkeysNow();
  }

  function removeCustomHotkey(id: string) {
    if (!draft) return;
    draft.hotkeys.custom_bindings = (draft.hotkeys.custom_bindings ?? []).filter((b) => b.id !== id);
    if (recordingTarget?.kind === 'custom' && recordingTarget.id === id) {
      recordingTarget = null;
    }
    persistHotkeysNow();
  }

  async function save() {
    if (!draft) return;
    const base = player.settings;
    await player.saveSettings({
      ...(base ?? draft),
      ...draft,
      addons_config: player.addons,
      soundcloud_cookies: draft.soundcloud_cookies || base?.soundcloud_cookies || '',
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

  function onPriorityToggle(enabled: boolean) {
    if (!draft) return;
    draft.like_priority_enabled = enabled;
    if (enabled && !draft.like_priority_account) {
      draft.like_priority_account = player.spAccount
        ? 'spotify'
        : player.account
          ? 'yandex'
          : player.scAccount
            ? 'soundcloud'
            : '';
    }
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
      const res = await invoke<{
        current_version: string;
        latest_version: string;
        has_update: boolean;
        download_url: string | null;
        release_url: string;
        notes: string;
      }>('check_github_update');
      updateInfo = res;
      if (res.has_update && res.download_url) {
        updateStatus = `Доступна версия v${res.latest_version}!`;
      } else {
        updateStatus = `Установлена последняя версия Volna (v${res.current_version}).`;
      }
    } catch (e) {
      updateStatus = `Не удалось проверить обновления: ${e}`;
    } finally {
      checkingUpdate = false;
    }
  }

  async function installUpdate() {
    if (!updateInfo?.download_url || installingUpdate) return;
    installingUpdate = true;
    updateStatus = `Скачивание и установка v${updateInfo.latest_version}...`;
    try {
      await invoke<string>('install_github_update', {
        downloadUrl: updateInfo.download_url,
      });
    } catch (e) {
      updateStatus = `Ошибка установки обновления: ${e}`;
      installingUpdate = false;
    }
  }
</script>

{#if player.settingsOpen && draft}
  <div class="modal-backdrop" role="dialog" aria-modal="true">
    <div class="modal">
      <div class="modal-head">
        <h2>Настройки Volna</h2>
        <button class="btn-ghost" onclick={() => (player.settingsOpen = false)}>
          <X size={20} />
        </button>
      </div>

      <div class="tabs">
        <button class:active={tab === 'addons'} onclick={() => (tab = 'addons')}>Воспроизведение</button>
        <button class:active={tab === 'skins'} onclick={() => (tab = 'skins')}>Оформление</button>
        <button class:active={tab === 'features'} onclick={() => (tab = 'features')}>Функции</button>
        <button class:active={tab === 'accounts'} onclick={() => (tab = 'accounts')}>Аккаунты</button>
        <button class:active={tab === 'hotkeys'} onclick={() => (tab = 'hotkeys')}>Клавиши</button>
        <button class:active={tab === 'updates'} onclick={() => (tab = 'updates')}>О приложении</button>
      </div>

      <div class="modal-body">
        {#if tab === 'addons'}
          <div class="set-card">
            <div class="set-row">
              <div class="set-meta">
                <b>Качество аудио</b>
                <small>Предпочтительный битрейт аудиопотока</small>
              </div>
              <select
                class="v-select"
                value={draft.audio_quality}
                onchange={(e) => {
                  if (!draft) return;
                  const next: AppSettings = {
                    ...draft,
                    audio_quality: (e.currentTarget as HTMLSelectElement).value as 'lossless' | 'high' | 'normal',
                  };
                  draft = next;
                  player.saveSettings(next);
                }}
              >
                <option value="lossless">Lossless (FLAC)</option>
                <option value="high">Высокое (320 kbps)</option>
                <option value="normal">Обычное (192 kbps)</option>
              </select>
            </div>

            <label class="set-row">
              <div class="set-meta">
                <b>Обход DPI (EU-сервер Амстердам)</b>
                <small>Проксирование и обход блокировок для SoundCloud / Spotify / YT при пустом ручном прокси</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.dpi_bypass_enabled}
                onchange={() => {
                  if (!draft) return;
                  const next: AppSettings = { ...draft, dpi_bypass_enabled: !draft.dpi_bypass_enabled };
                  draft = next;
                  player.saveSettings(next);
                }}
              />
            </label>

            <label class="set-row">
              <div class="set-meta">
                <b>Приоритет текстов LRCLIB</b>
                <small>Брать синхронизированные тексты из открытой базы в первую очередь</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.prefer_lrclib_lyrics ?? true}
                onchange={(e) => {
                  if (!draft) return;
                  const next: AppSettings = { ...draft, prefer_lrclib_lyrics: (e.currentTarget as HTMLInputElement).checked };
                  draft = next;
                  player.saveSettings(next);
                }}
              />
            </label>

            <label class="set-row">
              <div class="set-meta">
                <b>Скрывать всплывающие ачивки</b>
                <small>Собирать достижения только в уведомлениях без баннера</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={achievements.muteToasts}
                onchange={(e) => achievements.setMuteToasts((e.currentTarget as HTMLInputElement).checked)}
              />
            </label>

            <label class="set-row">
              <div class="set-meta">
                <b>Сворачивать в трей при закрытии</b>
                <small>Продолжать воспроизведение в фоне, управление через иконку в трее</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.minimize_to_tray}
                onchange={(e) => {
                  if (!draft) return;
                  const next: AppSettings = { ...draft, minimize_to_tray: (e.currentTarget as HTMLInputElement).checked };
                  draft = next;
                  player.saveSettings(next);
                }}
              />
            </label>
          </div>
        {:else if tab === 'skins'}
          <p class="hint">Выберите тему оформления. «Адаптивная» автоматически окрашивает фон в цвета текущей обложки.</p>
          <div class="theme-grid">
            {#each AIR_THEMES as th (th.id)}
              <button
                type="button"
                class="theme-card"
                class:active={player.airTheme === th.id}
                onclick={() => player.setAirTheme(th.id)}
              >
                <span class="tc-swatch" style="background:{th.swatch}"></span>
                <div class="tc-meta">
                  <b>{th.name}</b>
                  <span>{th.desc}</span>
                </div>
                <span class="tc-tag">{th.mode === 'light' ? 'Светлая' : 'Тёмная'}</span>
              </button>
            {/each}
          </div>

          <div class="set-card" style="margin-top:14px">
            <label class="set-row">
              <div class="set-meta">
                <b>Адаптивный шейдер фона</b>
                <small>Плавное переливание цветов обложки позади интерфейса</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.shader_bg}
                onchange={(e) => {
                  if (!draft) return;
                  const next: AppSettings = { ...draft, shader_bg: (e.currentTarget as HTMLInputElement).checked };
                  draft = next;
                  player.saveSettings(next);
                }}
              />
            </label>

            <label class="set-row">
              <div class="set-meta">
                <b>Реакция на бас (Cover Pulse)</b>
                <small>Пульсация обложки и визуализации в такт низким частотам</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.cover_pulse}
                onchange={(e) => {
                  if (!draft) return;
                  const next: AppSettings = { ...draft, cover_pulse: (e.currentTarget as HTMLInputElement).checked };
                  draft = next;
                  player.saveSettings(next);
                }}
              />
            </label>

            <label class="set-row">
              <div class="set-meta">
                <b>Скрывать кнопки окна (Свернуть / Закрыть)</b>
                <small>Появляются при наведении на верхний правый угол</small>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={player.addons.hide_titlebar.enabled}
                onchange={(e) => player.toggleAddon('hide_titlebar', (e.currentTarget as HTMLInputElement).checked)}
              />
            </label>
          </div>
        {:else if tab === 'features'}
          <AddonsView />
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
                <button
                  class="sec-btn"
                  style="margin-left:auto"
                  onclick={async () => {
                    await player.logoutYandex();
                    if (draft) draft.yandex_token = '';
                  }}
                >
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">Яндекс Музыка</div>
                  <div class="ym-sub">Вход в 1 клик через Яндекс ID, без копирования токена</div>
                </div>
                <button class="ym-login-btn" style="margin-left:auto" onclick={() => startBrowserAuth('yandex')}>
                  <LogIn size={15} /> Войти через Яндекс ID
                </button>
              </div>
              {#if pendingAuth === 'yandex'}
                <div class="browser-auth-box">
                  {#if player.ymDeviceCode}
                    <div class="browser-auth-hint">
                      Браузер открыт! Подтвердите вход с кодом ниже (токен подхватится автоматически без расширений):
                    </div>
                    <div class="device-code-row">
                      <span class="device-code-val">{player.ymDeviceCode.user_code}</span>
                      <button
                        type="button"
                        class="sec-btn"
                        onclick={async () => {
                          if (player.ymDeviceCode) {
                            await writeText(player.ymDeviceCode.user_code);
                            player.showToast('Код скопирован');
                          }
                        }}
                      >
                        <Copy size={13} /> Копировать
                      </button>
                    </div>
                    <div class="browser-auth-hint">Ожидание подтверждения в браузере...</div>
                  {:else}
                    <div class="browser-auth-hint">
                      Открыто в вашем браузере. Если расширение Volna Redirect не установлено, вставьте итоговую ссылку или токен ниже:
                    </div>
                    <div class="row-inline">
                      <input bind:value={authPaste} placeholder="https://...#access_token=... или y0_..." />
                      <button class="sec-btn" disabled={authBusy || !authPaste.trim()} onclick={() => submitBrowserAuth('yandex')}>
                        {authBusy ? 'Проверка...' : 'Подтвердить'}
                      </button>
                    </div>
                  {/if}
                  <button type="button" class="link-fallback" onclick={() => player.loginYandex(true)}>
                    Открыть во встроенном окне
                  </button>
                </div>
              {/if}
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
                <button
                  class="sec-btn"
                  style="margin-left:auto"
                  onclick={async () => {
                    await player.logoutSoundCloud();
                    if (draft) draft.soundcloud_oauth_token = '';
                  }}
                >
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">SoundCloud</div>
                  <div class="ym-sub">Вход в аккаунт для доступа к лайкам и стримингу</div>
                </div>
                <button class="sc-login-btn" style="margin-left:auto" onclick={() => startBrowserAuth('soundcloud')}>
                  <LogIn size={15} /> Войти в SoundCloud
                </button>
              </div>
              {#if pendingAuth === 'soundcloud'}
                <div class="browser-auth-box">
                  <div class="browser-auth-hint">
                    Открыто в вашем браузере. Если расширение Volna Redirect не установлено, вставьте oauth_token из cookie или ссылку:
                  </div>
                  <div class="row-inline">
                    <input bind:value={authPaste} placeholder="oauth_token или volna://auth/..." />
                    <button class="sec-btn" disabled={authBusy || !authPaste.trim()} onclick={() => submitBrowserAuth('soundcloud')}>
                      {authBusy ? 'Проверка...' : 'Подтвердить'}
                    </button>
                  </div>
                  <div style="display:flex; gap:10px; flex-wrap:wrap; align-items:center;">
                    <button
                      type="button"
                      class="link-fallback"
                      onclick={async () => {
                        try {
                          await invoke('import_soundcloud_from_browser');
                          pendingAuth = null;
                        } catch (e) {
                          player.showToast(String(e));
                        }
                      }}
                    >
                      Подтянуть из браузера
                    </button>
                    <button type="button" class="link-fallback" onclick={() => player.loginSoundCloud(true)}>
                      Открыть во встроенном окне
                    </button>
                  </div>
                </div>
              {/if}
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

          <div class="ym-auth-card">
            {#if player.spAccount}
              <div class="ym-user">
                <span class="dot-on sp"></span>
                <div>
                  <div class="ym-name">{player.spAccount.display_name}</div>
                  <div class="ym-sub">Spotify {player.spAccount.product ? `• ${player.spAccount.product}` : ''}</div>
                </div>
                <button
                  class="sec-btn"
                  style="margin-left:auto"
                  onclick={async () => {
                    await player.logoutSpotify();
                    if (draft) {
                      draft.spotify_access_token = '';
                      draft.spotify_refresh_token = '';
                      draft.spotify_sp_dc = '';
                      draft.spotify_sp_key = '';
                      draft.spotify_web_cookies = '';
                      draft.spotify_token_expires_at = 0;
                    }
                  }}
                >
                  <LogOut size={14} /> Выйти
                </button>
              </div>
            {:else}
              <div class="ym-user">
                <div>
                  <div class="ym-name">Spotify</div>
                  <div class="ym-sub">Вход для доступа к вашим лайкам, поиску и миксу в Волну</div>
                </div>
                <button class="sp-login-btn" style="margin-left:auto" onclick={() => startBrowserAuth('spotify')}>
                  <LogIn size={15} /> Войти в Spotify
                </button>
              </div>
              {#if pendingAuth === 'spotify'}
                <div class="browser-auth-box">
                  <div class="browser-auth-hint">
                    Открыто в вашем браузере. Если расширение Volna Redirect не установлено, вставьте sp_dc cookie, токен или ссылку ниже:
                  </div>
                  <div class="row-inline">
                    <input bind:value={authPaste} placeholder="sp_dc / access_token / volna://auth/..." />
                    <button class="sec-btn" disabled={authBusy || !authPaste.trim()} onclick={() => submitBrowserAuth('spotify')}>
                      {authBusy ? 'Проверка...' : 'Подтвердить'}
                    </button>
                  </div>
                  <div style="display:flex; gap:10px; flex-wrap:wrap; align-items:center;">
                    <button
                      type="button"
                      class="link-fallback"
                      onclick={async () => {
                        try {
                          await invoke('import_spotify_from_browser');
                          pendingAuth = null;
                        } catch (e) {
                          player.showToast(String(e));
                        }
                      }}
                    >
                      Подтянуть из браузера
                    </button>
                    <button type="button" class="link-fallback" onclick={() => player.loginSpotify(true)}>
                      Открыть во встроенном окне
                    </button>
                  </div>
                </div>
              {/if}
            {/if}

            <details class="manual-token">
              <summary>Ручной Client ID / access_token / sp_dc и прокси Spotify</summary>
              <div style="font-size: 12px; opacity: 0.78; line-height: 1.5; margin-top: 8px">
                Обычный вход: нажмите «Войти в Spotify» и войдите в аккаунт. VPN или «Spotify прокси» из РФ нужны
                <b>только один раз</b> — для самой страницы входа Spotify. После входа Волна сохраняет сессию и сама
                продлевает токен без VPN (пока сессия жива). Лайки и плейлисты синхронизируются со Spotify.
                Поля Client ID / Secret / sp_dc — необязательные, для продвинутых.
              </div>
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

          <div class="ym-auth-card dpi-card">
            <div class="ym-user">
              <span class="dot-on" class:dot-off={!draft.dpi_bypass_enabled || !dpiStatus?.running}></span>
              <div>
                <div class="ym-name">
                  <ShieldCheck size={15} style="vertical-align:-2px;margin-right:4px" />
                  Обход DPI (Volna Proxy)
                </div>
                <div class="ym-sub">
                  {#if player.dpiBusy}
                    Подбор рабочей стратегии...
                  {:else if draft.dpi_bypass_enabled}
                    Включён • работает автоматически для SoundCloud, Spotify и Deezer
                  {:else}
                    Выключен • нажмите «Включить», работает сразу без перезапуска
                  {/if}
                </div>
              </div>
              <button
                class="dpi-main-btn"
                class:active={draft.dpi_bypass_enabled}
                disabled={player.dpiBusy || dpiAutoSelecting}
                style="margin-left:auto"
                onclick={async () => {
                  if (!draft) return;
                  await player.toggleDpiBypass(!draft.dpi_bypass_enabled);
                  if (player.settings) {
                    draft.dpi_bypass_enabled = player.settings.dpi_bypass_enabled;
                    draft.dpi_strategy = player.settings.dpi_strategy;
                  }
                  if (player.dpiProbes.length > 0) {
                    dpiProbes = player.dpiProbes;
                  }
                  await refreshDpiStatus();
                }}
              >
                {player.dpiBusy ? 'Включаем...' : draft.dpi_bypass_enabled ? 'Выключить' : 'Включить'}
              </button>
            </div>

            {#if !isMac}
              <div class="dpi-modes" role="group" aria-label="Режим обхода DPI">
                <button
                  type="button"
                  class="dpi-mode-btn"
                  class:active={(draft.dpi_mode ?? 'builtin') === 'builtin'}
                  onclick={() => {
                    if (!draft) return;
                    draft.dpi_mode = 'builtin';
                  }}
                >
                  Встроенный прокси
                </button>
                <button
                  type="button"
                  class="dpi-mode-btn"
                  class:active={draft.dpi_mode === 'windivert'}
                  onclick={() => {
                    if (!draft) return;
                    draft.dpi_mode = 'windivert';
                  }}
                >
                  WinDivert (Zapret)
                </button>
                <button
                  type="button"
                  class="dpi-mode-btn"
                  class:active={draft.dpi_mode === 'auto'}
                  onclick={() => {
                    if (!draft) return;
                    draft.dpi_mode = 'auto';
                  }}
                >
                  Авто (Прокси → WinDivert)
                </button>
              </div>

              {#if draft.dpi_mode === 'windivert' || draft.dpi_mode === 'auto'}
                <div class="wd-box">
                  <div class="row-inline" style="justify-content:space-between">
                    <span style="font-size:12px;opacity:0.85">
                      Драйвер ядра (Zapret): <b>{winDivertStatus?.running ? 'Запущен' : winDivertStatus?.installed ? 'Установлен, не запущен' : 'Не скачан'}</b>
                    </span>
                  </div>
                  <label>
                    Пресет WinDivert
                    <select class="dpi-select" bind:value={draft.windivert_preset}>
                      <option value="fake_multisplit">Fake + Multisplit (рекомендуется для РФ)</option>
                      <option value="fake_disorder">Fake + Disorder2 (альтернатива)</option>
                      <option value="split_badsum">Fake + Badsum (агрессивный)</option>
                    </select>
                  </label>
                  <div class="row-inline">
                    <button class="sec-btn" onclick={startWinDivert} disabled={winDivertBusy}>
                      {winDivertBusy ? 'Запуск...' : winDivertStatus?.installed ? 'Запустить (UAC)' : 'Скачать и запустить (UAC)'}
                    </button>
                    {#if winDivertStatus?.running}
                      <button class="sec-btn" onclick={stopWinDivert} disabled={winDivertBusy}>
                        Остановить
                      </button>
                    {/if}
                  </div>
                </div>
              {/if}
            {/if}

            {#if (dpiProbes.length > 0 ? dpiProbes : player.dpiProbes).length > 0}
              <div class="dpi-probes">
                {#each (dpiProbes.length > 0 ? dpiProbes : player.dpiProbes) as p}
                  <div class="dpi-probe" class:ok={p.ok} class:fail={!p.ok} title={p.error ?? ''}>
                    <span class="dpi-p-dot"></span>
                    <b>{p.name}</b>
                    <span>{p.ok ? `${p.latency_ms} мс` : 'недоступен'}</span>
                  </div>
                {/each}
              </div>
            {/if}

            <details class="manual-token">
              <summary>Тонкая настройка (стратегия, DoH, порт)</summary>
              <div style="display:flex;flex-direction:column;gap:8px;margin-top:8px">
                {#if dpiStatus}
                  <div class="row-inline" style="justify-content:space-between">
                    <span style="opacity:0.75">{dpiStatus.address} (HTTP + SOCKS5) • запросов: {dpiStatus.total_requests}</span>
                    <button class="sec-btn" onclick={copyDpiAddress} title="Скопировать адрес прокси">
                      <Copy size={13} /> Копировать
                    </button>
                  </div>
                {/if}

                <label class="chk">
                  <input type="checkbox" bind:checked={draft.dpi_use_doh} />
                  <span>DNS-over-HTTPS (1.1.1.1 / 8.8.8.8)</span>
                </label>

                <label>
                  Стратегия фрагментации TLS / TCP
                  <select class="dpi-select" bind:value={draft.dpi_strategy}>
                    <option value="tls_rec_sni">TLS Record Split (SNI) — рекомендуется</option>
                    <option value="tls_rec_sni_bytes">TLS Record SNI побайтово (усиленный)</option>
                    <option value="hybrid_tls_tcp">Гибрид TLS + TCP Split (12 мс)</option>
                    <option value="tls_rec_1byte">TLS Record Split (1 байт)</option>
                    <option value="tls_rec_multi">TLS Record Multi-split (3 части)</option>
                    <option value="tcp_sni_split">TCP Split по SNI</option>
                    <option value="tcp_1byte_first">TCP 1 байт + остаток (SpoofDPI)</option>
                    <option value="tcp_chunks">TCP мелкие чанки (2 байта)</option>
                  </select>
                </label>

                <div class="row-inline">
                  <button class="sec-btn" onclick={autoSelectDpi} disabled={dpiAutoSelecting || dpiTesting}>
                    <Zap size={14} /> {dpiAutoSelecting ? 'Подбор стратегии...' : 'Автоподбор стратегии'}
                  </button>
                  <button class="sec-btn" onclick={testDpi} disabled={dpiTesting || dpiAutoSelecting}>
                    <RefreshCw size={14} /> {dpiTesting ? 'Проверка...' : 'Проверить доступность'}
                  </button>
                </div>
              </div>
            </details>
          </div>

          <div class="ym-auth-card" style="margin-top:10px">
            <div class="ym-user">
              {#if draft.ytmusic_account}
                <span class="dot-on"></span>
              {/if}
              <div>
                <div class="ym-name">YouTube Music</div>
                <div class="ym-sub">
                  {draft.ytmusic_account
                    ? `Подключён (${draft.ytmusic_account})`
                    : 'Используется для поиска и фоновой подмены треков'}
                </div>
              </div>
              <div style="margin-left:auto;display:flex;gap:8px;align-items:center;flex-wrap:wrap">
                {#if draft.ytmusic_account}
                  <button
                    class="sec-btn"
                    onclick={() => {
                      if (!draft) return;
                      const next: AppSettings = { ...draft, ytmusic_account: '', ytmusic_cookies: '', ytmusic_standalone: false };
                      draft = next;
                      player.saveSettings(next);
                    }}
                  >
                    <LogOut size={14} /> Выйти
                  </button>
                {:else}
                  <button class="yt-login-btn" onclick={() => invoke('open_ytmusic_auth').catch((e) => player.showToast(String(e)))}>
                    <LogIn size={15} /> Войти в YT Music
                  </button>
                  <button
                    class="sec-btn"
                    onclick={() =>
                      invoke<string>('grab_ytmusic_browser_token')
                        .then((acc) => {
                          if (draft) {
                            draft = { ...draft, ytmusic_account: acc, ytmusic_standalone: true };
                          }
                          player.showToast(`Подключён: ${acc}`);
                        })
                        .catch((e) => player.showToast(String(e)))
                    }
                  >
                    Из браузера
                  </button>
                {/if}
              </div>
            </div>
          </div>

          <div class="ym-auth-card" style="margin-top:10px">
            <div class="ym-user">
              {#if draft.vk_token}
                <span class="dot-on"></span>
              {/if}
              <div>
                <div class="ym-name">VK Музыка</div>
                <div class="ym-sub">
                  {draft.vk_token ? 'Аккаунт VK подключён' : 'Вход через окно ВКонтакте или подхват из браузера'}
                </div>
              </div>
              <div style="margin-left:auto;display:flex;gap:8px;align-items:center;flex-wrap:wrap">
                {#if draft.vk_token}
                  <button
                    class="sec-btn"
                    onclick={() => {
                      if (!draft) return;
                      const next: AppSettings = { ...draft, vk_token: '' };
                      draft = next;
                      player.saveSettings(next);
                    }}
                  >
                    <LogOut size={14} /> Выйти
                  </button>
                {:else}
                  <button class="vk-login-btn" onclick={() => invoke('open_vk_auth').catch((e) => player.showToast(String(e)))}>
                    <LogIn size={15} /> Войти в VK
                  </button>
                  <button
                    class="sec-btn"
                    onclick={() => invoke('open_browser_url', { url: 'https://vk.com/audios' }).catch((e) => player.showToast(String(e)))}
                  >
                    Открыть в браузере
                  </button>
                  <button
                    class="sec-btn"
                    onclick={() =>
                      invoke<string>('grab_vk_browser_token')
                        .then((tok) => {
                          if (draft) {
                            draft = { ...draft, vk_token: tok };
                          }
                          player.showToast('VK Музыка подключена из браузера');
                        })
                        .catch((e) => player.showToast(String(e)))
                    }
                  >
                    Из браузера
                  </button>
                {/if}
              </div>
            </div>
            <details style="margin-top:8px">
              <summary style="cursor:pointer;font-size:12px;color:var(--muted)">Ввести токен вручную</summary>
              <input
                type="password"
                bind:value={draft.vk_token}
                placeholder="vk1.a.xxxx..."
                style="margin-top:8px;width:100%"
              />
            </details>
          </div>

          <div class="ym-auth-card" style="margin-top:10px">
            <div class="ym-user">
              <div style="min-width:0">
                <div class="ym-name">Куда сохранять лайки</div>
                <div class="ym-sub">
                  {#if draft.like_priority_enabled}
                    Все лайки дублируются в выбранный аккаунт — с какой бы площадки трек ни был.
                  {:else}
                    Лайк сохраняется на площадке, где найден трек: ЯМ → Яндекс Музыка, SP → Spotify, SC → SoundCloud.
                  {/if}
                </div>
              </div>
              <button
                type="button"
                class="sec-btn prio-select"
                class:open={prioOpen}
                class:off={!draft.like_priority_enabled}
                data-prio-btn
                bind:this={prioBtn}
                onclick={togglePrioMenu}
              >
                <span class="prio-val">{draft.like_priority_account ? prioLabel(draft.like_priority_account) : 'Выбрать аккаунт'}</span>
                <ChevronDown size={14} />
              </button>
            </div>
            <label class="set-row" style="padding:10px 0 2px;border-bottom:none">
              <div class="set-meta">
                <b>Приоритетный аккаунт для всех лайков</b>
              </div>
              <input
                type="checkbox"
                class="v-switch"
                checked={draft.like_priority_enabled}
                onchange={(e) => onPriorityToggle(e.currentTarget.checked)}
              />
            </label>
          </div>

          {#if prioOpen && draft}
            <div
              use:portal
              data-prio-pop
              class="prio-pop"
              style={`right:${prioPos.right}px; top:${prioPos.top}px; min-width:${prioPos.width}px`}
            >
              {#each prioOptions() as opt}
                <button
                  type="button"
                  class="prio-opt"
                  class:active={draft.like_priority_account === opt.id}
                  onclick={() => choosePrio(opt.id)}
                >
                  <span class="prio-opt-name">{opt.label}</span>
                  {#if !opt.connected}
                    <span class="prio-opt-note">не подключён</span>
                  {/if}
                  {#if draft.like_priority_account === opt.id}
                    <span class="prio-opt-tick">✓</span>
                  {/if}
                </button>
              {/each}
            </div>
          {/if}

          <div class="sc-proxy">
            <button
              type="button"
              class="sc-proxy-title"
              class:open={scProxyOpen}
              onclick={toggleScProxy}
              aria-expanded={scProxyOpen}
            >
              <span>Прокси только для SoundCloud (SOCKS5 / HTTP, опционально)</span>
              <span class="sc-proxy-chev"><ChevronDown size={13} /></span>
            </button>
            <div class="sc-proxy-slide" class:open={scProxyOpen}>
              <div class="sc-proxy-slide-inner">
                <input
                  bind:value={draft.soundcloud_proxy}
                  placeholder="socks5://127.0.0.1:10808 или http://127.0.0.1:8080"
                />
              </div>
            </div>
          </div>

          <div class="hint">
            Яндекс Музыка всегда работает напрямую. Для SoundCloud / Spotify / Deezer при пустом поле ручного прокси автоматически используется встроенный DPI-обход Volna (ручной прокси имеет приоритет).
          </div>
        {:else if tab === 'hotkeys'}
          <label class="set-row" style="margin-bottom:6px;padding:10px 4px">
            <div class="set-meta">
              <b>Глобальные хоткеи</b>
              <small>По умолчанию выключены; работают даже когда окно свёрнуто</small>
            </div>
            <input type="checkbox" class="v-switch" bind:checked={draft.hotkeys.enabled} onchange={persistHotkeysNow} />
          </label>

          {#if recordingTarget}
            <div class="hw-bar">
              <span class="hw-lbl">Аппаратные / медиа-клавиши (в т.ч. колёсико клавиатуры):</span>
              <div class="hw-chips">
                {#each HARDWARE_KEYS as hk}
                  <button type="button" class="hw-chip" onclick={() => applyShortcutString(hk.code)}>
                    {hk.label}
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <div class="hk-list">
            {#each [
              ['play_pause', 'Пауза / Продолжить'],
              ['next_track', 'Следующий трек'],
              ['prev_track', 'Предыдущий трек'],
              ['like_track', 'Лайкнуть трек'],
              ['copy_track', 'Копировать название (Быстрое копирование)'],
              ['toggle_stage', 'Сцена DrainWave (Ctrl+Shift+B)'],
              ['toggle_zen', 'Zen режим (Ctrl+Shift+Z)'],
              ['vol_up', 'Громкость +5%'],
              ['vol_down', 'Громкость -5%'],
            ] as [key, label]}
              {@const k = key as BuiltinHotkeyKey}
              {@const isRec = recordingTarget?.kind === 'builtin' && recordingTarget.key === k}
              <div class="hk-row">
                <span>{label}</span>
                <button
                  class="hk-btn"
                  class:rec={isRec}
                  onclick={() => (recordingTarget = { kind: 'builtin', key: k })}
                  onkeydown={(e) => isRec && captureHotkey(e)}
                >
                  {isRec ? 'Нажми клавиши / колёсико... (Esc — сброс)' : (draft.hotkeys[k] || 'Не назначено')}
                </button>
              </div>
            {/each}
          </div>

          <div class="hk-custom-head">
            <div>
              <b>Дополнительные хоткеи</b>
              <div class="hint" style="margin:2px 0 0">Любые действия: повтор, шафл, дизлайк, точная громкость, mute, перемотка, мини-плеер</div>
            </div>
            <button type="button" class="sec-btn" onclick={addCustomHotkey}>
              <Plus size={14} /> Добавить
            </button>
          </div>

          {#if (draft.hotkeys.custom_bindings ?? []).length > 0}
            <div class="hk-list">
              {#each draft.hotkeys.custom_bindings ?? [] as b (b.id)}
                {@const meta = HOTKEY_ACTIONS.find((a) => a.id === b.action)}
                {@const isRec = recordingTarget?.kind === 'custom' && recordingTarget.id === b.id}
                <div class="hk-custom-row">
                  <select
                    class="dpi-select hk-sel"
                    value={b.action}
                    onchange={(e) => {
                      const nextAct = (e.target as HTMLSelectElement).value;
                      b.action = nextAct;
                      const m = HOTKEY_ACTIONS.find((a) => a.id === nextAct);
                      b.value = m?.hasValue ? (b.value ?? m.defaultVal ?? 5) : undefined;
                      persistHotkeysNow();
                    }}
                    title={meta?.desc}
                  >
                    {#each HOTKEY_ACTIONS as act}
                      <option value={act.id}>{act.label}</option>
                    {/each}
                  </select>
                  {#if meta?.hasValue}
                    <input
                      type="number"
                      class="hk-val"
                      min="1"
                      max="100"
                      value={b.value ?? meta.defaultVal ?? 5}
                      oninput={(e) => { b.value = Number((e.target as HTMLInputElement).value); persistHotkeysNow(); }}
                      title="Значение (%)"
                    />
                  {/if}
                  <button
                    type="button"
                    class="hk-btn"
                    class:rec={isRec}
                    onclick={() => (recordingTarget = { kind: 'custom', id: b.id })}
                    onkeydown={(e) => isRec && captureHotkey(e)}
                  >
                    {isRec ? 'Нажми клавиши...' : (b.shortcut || 'Назначить')}
                  </button>
                  <button type="button" class="hk-del" onclick={() => removeCustomHotkey(b.id)} title="Удалить">
                    <Trash2 size={14} />
                  </button>
                </div>
              {/each}
            </div>
          {/if}
        {:else if tab === 'updates'}
          <div class="mod-box">
            <p class="hint">
              Текущая версия: <b>v{updateInfo?.current_version ?? __APP_VERSION__}</b>. Обновления подтягиваются напрямую из GitHub Releases.
            </p>
            <label class="chk" style="margin: 2px 0 6px;">
              <input
                type="checkbox"
                checked={draft.auto_update ?? true}
                onchange={(e) => {
                  if (!draft) return;
                  const val = (e.target as HTMLInputElement).checked;
                  draft = { ...draft, auto_update: val };
                  player.saveSettings(draft);
                }}
              />
              <span>Автоматически проверять и устанавливать обновления при запуске</span>
            </label>
            <div style="display:flex; gap:10px; flex-wrap:wrap;">
              <button class="sec-btn" onclick={checkUpdates} disabled={checkingUpdate || installingUpdate}>
                <DownloadCloud size={15} /> {checkingUpdate ? 'Проверка...' : 'Проверить обновления'}
              </button>
              {#if updateInfo?.has_update && updateInfo.download_url}
                <button class="save-btn" onclick={installUpdate} disabled={installingUpdate}>
                  {installingUpdate ? 'Установка...' : `Скачать и установить v${updateInfo.latest_version}`}
                </button>
              {/if}
            </div>
            {#if updateStatus}
              <p class="hint">{updateStatus}</p>
            {/if}
            {#if updateInfo?.has_update && updateInfo.notes}
              <pre class="hint" style="white-space:pre-wrap; font-family:inherit; opacity:0.85;">{updateInfo.notes}</pre>
            {/if}
          </div>

          <div class="mod-box" style="margin-top:12px;">
            <p class="hint" style="margin-bottom:8px;">
              <b>Расширение для браузера</b> — автоматически открывает ссылки Spotify, Яндекс Музыки и SoundCloud (из Telegram, Discord и др.) сразу в Volna и закрывает вкладку. В самом расширении есть переключатель Вкл/Выкл.
            </p>
            <div style="display:flex; gap:10px; flex-wrap:wrap;">
              <button class="sec-btn" onclick={exportExtension} disabled={extBusy}>
                {extBusy ? 'Подготовка...' : 'Установить расширение (открыть папку)'}
              </button>
            </div>
            {#if extPath}
              <p class="hint" style="margin-top:8px; word-break:break-all;">
                Папка: <code>{extPath}</code>
              </p>
            {/if}
            <p class="hint" style="margin-top:6px; opacity:0.85;">
              1. Нажми кнопку выше (откроется папка и скопируется путь).<br />
              2. Открой <code>chrome://extensions</code> (или <code>edge://extensions</code>) и включи «Режим разработчика».<br />
              3. Нажми «Загрузить распакованное расширение» и выбери открывшуюся папку.
            </p>
          </div>

          <div class="mod-box" style="margin-top:12px;">
            <p class="hint" style="margin-bottom:8px;">
              <b>О программе и правовая информация</b>
            </p>
            <div style="display:flex; gap:8px; flex-wrap:wrap;">
              <button class="sec-btn" onclick={() => (cloud.legalModalDoc = 'terms')}>Пользовательское соглашение</button>
              <button class="sec-btn" onclick={() => (cloud.legalModalDoc = 'privacy')}>Политика конфиденциальности</button>
              <button class="sec-btn" onclick={() => (cloud.legalModalDoc = 'license')}>Лицензия MIT</button>
              <button class="sec-btn" onclick={() => (cloud.bugReportOpen = true)}>Сообщить о проблеме</button>
            </div>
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
  .set-card {
    display: flex;
    flex-direction: column;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
    border-radius: 16px;
    padding: 4px 16px;
  }
  .set-row {
    display: flex;
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
    text-align: left;
    gap: 16px;
    padding: 13px 0;
    border-bottom: 1px solid var(--line);
    cursor: pointer;
  }
  .set-row:last-child {
    border-bottom: none;
  }
  .set-meta {
    min-width: 0;
  }
  .set-meta b {
    display: block;
    font-size: 13.5px;
    font-weight: 600;
    color: var(--ink);
  }
  .set-meta small {
    display: block;
    font-size: 12px;
    color: var(--muted);
    margin-top: 2px;
    line-height: 1.35;
  }
  .v-select {
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: rgba(16, 18, 28, 0.9);
    color: var(--ink);
    font-size: 12.5px;
    font-family: inherit;
    outline: none;
    cursor: pointer;
  }
  .v-select option {
    background: #141620;
    color: #f4f5f8;
  }
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px;
  }
  .theme-card {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 12px 14px;
    border-radius: 14px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.04);
    color: var(--ink);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    transition: border-color 0.16s ease, background-color 0.16s ease, transform 0.12s ease;
  }
  .theme-card:hover {
    background: var(--surface-hover);
    transform: translateY(-1px);
  }
  .theme-card.active {
    border-color: var(--accent-bright);
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .tc-swatch {
    width: 26px;
    height: 26px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.22);
    flex-shrink: 0;
  }
  .tc-meta {
    flex: 1;
    min-width: 0;
  }
  .tc-meta b {
    display: block;
    font-size: 13px;
    font-weight: 700;
  }
  .tc-meta span {
    display: block;
    font-size: 11px;
    color: var(--muted);
    margin-top: 2px;
    line-height: 1.3;
  }
  .tc-tag {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--muted);
    padding: 3px 8px;
    border-radius: 999px;
    border: 1px solid var(--line);
    flex-shrink: 0;
  }
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 450;
    background: rgba(3, 4, 10, 0.78);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .modal {
    width: min(760px, 94vw);
    max-height: 86vh;
    height: auto;
    border-radius: 22px;
    padding: 24px 28px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    background: linear-gradient(155deg, #161822, #0d0e14 68%);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow: 0 32px 96px rgba(0, 0, 0, 0.85);
    color: #f7f7fa;
  }

  :global(html[data-air-mode="light"]) .modal {
    background: #ffffff;
    color: #131316;
    border-color: rgba(23, 23, 40, 0.14);
    box-shadow: 0 28px 80px rgba(20, 22, 40, 0.22);
  }
  :global(html[data-air-mode="light"]) .set-card {
    background: rgba(15, 23, 42, 0.03);
  }
  :global(html[data-air-mode="light"]) .v-select {
    background: #fff;
    color: #131316;
  }

  :global(input.v-switch) {
    appearance: none;
    -webkit-appearance: none;
    position: relative;
    width: 44px;
    height: 24px;
    border-radius: 999px;
    background: rgba(137, 137, 155, 0.32);
    border: 1px solid rgba(255, 255, 255, 0.14);
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.2s ease, border-color 0.2s ease;
  }
  :global(input.v-switch::after) {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
    transition: transform 0.2s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  :global(input.v-switch:checked) {
    background: var(--accent, #526eff);
    border-color: transparent;
  }
  :global(input.v-switch:checked::after) {
    transform: translateX(20px);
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

  label:not(.set-row):not(.chk) {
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

  .sc-proxy {
    display: flex;
    flex-direction: column;
  }
  .sc-proxy-title {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.78);
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }
  .sc-proxy-title span:first-child {
    text-decoration: underline dotted rgba(255, 255, 255, 0.35);
    text-underline-offset: 3px;
  }
  .sc-proxy-title:hover span:first-child {
    color: #fff;
  }
  .sc-proxy-chev {
    display: inline-flex;
    opacity: 0.6;
    transition: transform 0.2s ease;
  }
  .sc-proxy-title.open .sc-proxy-chev {
    transform: rotate(180deg);
  }
  .sc-proxy-slide {
    display: grid;
    grid-template-rows: 0fr;
    margin-top: 0;
    opacity: 0;
    transition:
      grid-template-rows 0.24s ease,
      margin-top 0.24s ease,
      opacity 0.2s ease;
  }
  .sc-proxy-slide.open {
    grid-template-rows: 1fr;
    margin-top: 6px;
    opacity: 1;
  }
  .sc-proxy-slide-inner {
    overflow: hidden;
    min-height: 0;
    padding: 1px;
    margin: -1px;
  }
  .sc-proxy-slide input {
    width: 100%;
    box-sizing: border-box;
  }

  .prio-select {
    margin-left: auto;
    flex: none;
    justify-content: space-between;
    gap: 10px;
    min-width: 178px;
    padding: 9px 12px;
    font-size: 12.5px;
  }
  .prio-select.open {
    border-color: rgba(255, 255, 255, 0.3);
    background: rgba(255, 255, 255, 0.14);
  }
  .prio-select.off {
    opacity: 0.45;
    cursor: default;
  }
  .prio-val {
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .prio-check {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 8px;
    cursor: pointer;
    font-size: 12.5px;
    color: rgba(255, 255, 255, 0.85);
    width: fit-content;
  }
  .prio-pop {
    position: fixed;
    z-index: 10000;
    padding: 6px;
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    background: rgba(20, 20, 28, 0.97);
    -webkit-backdrop-filter: blur(18px);
    backdrop-filter: blur(18px);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow:
      0 18px 42px -12px rgba(0, 0, 0, 0.75),
      inset 0 1px 0 rgba(255, 255, 255, 0.1);
    animation: prioIn 0.14s ease-out;
  }
  @keyframes prioIn {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .prio-opt {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 9px 10px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: #fff;
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }
  .prio-opt:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .prio-opt.active {
    background: rgba(255, 255, 255, 0.1);
  }
  .prio-opt-name {
    flex: 1;
  }
  .prio-opt-note {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.42);
  }
  .prio-opt-tick {
    color: #ff5c8a;
    font-weight: 800;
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
  .sp-login-btn,
  .yt-login-btn,
  .vk-login-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 9px 16px;
    border-radius: 11px;
    border: none;
    background: #ff5500;
    color: #fff;
    font-weight: 700;
    font-size: 12.5px;
    font-family: inherit;
    cursor: pointer;
    flex-shrink: 0;
    transition: filter 0.16s ease, transform 0.12s ease;
  }

  .sp-login-btn {
    background: #1db954;
    color: #06180d;
  }

  .yt-login-btn {
    background: linear-gradient(135deg, #ff1e42, #cc0022);
    color: #fff;
    box-shadow: 0 4px 14px rgba(255, 30, 66, 0.3);
  }

  .vk-login-btn {
    background: linear-gradient(135deg, #0077ff, #0055cc);
    color: #fff;
    box-shadow: 0 4px 14px rgba(0, 119, 255, 0.3);
  }

  .sc-login-btn:hover {
    background: #ff6a1f;
  }

  .sp-login-btn:hover {
    background: #1ed760;
  }

  .yt-login-btn:hover,
  .vk-login-btn:hover {
    filter: brightness(1.1);
    transform: translateY(-1px);
  }

  .manual-token {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.5);
  }

  .manual-token summary {
    cursor: pointer;
    user-select: none;
  }

  .browser-auth-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }

  .browser-auth-hint {
    font-size: 11.5px;
    line-height: 1.4;
    color: rgba(255, 255, 255, 0.72);
  }

  .link-fallback {
    align-self: flex-start;
    background: none;
    border: none;
    padding: 0;
    color: rgba(255, 255, 255, 0.55);
    font-size: 11px;
    font-family: inherit;
    text-decoration: underline;
    cursor: pointer;
  }

  .link-fallback:hover {
    color: #fff;
  }

  .device-code-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 10px;
    border-radius: 8px;
    background: rgba(255, 219, 77, 0.08);
    border: 1px solid rgba(255, 219, 77, 0.28);
  }

  .device-code-val {
    font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 18px;
    font-weight: 800;
    letter-spacing: 0.14em;
    color: #ffdb4d;
  }

  .dot-on.dot-off {
    background: #888;
    box-shadow: none;
  }

  .dpi-main-btn {
    padding: 8px 16px;
    border-radius: 10px;
    border: none;
    background: #30d158;
    color: #06180d;
    font-weight: 700;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 0.15s ease, color 0.15s ease;
  }

  .dpi-main-btn:hover:not(:disabled) {
    background: #42e06b;
  }

  .dpi-main-btn.active {
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
  }

  .dpi-main-btn.active:hover:not(:disabled) {
    background: rgba(255, 69, 58, 0.25);
    color: #ff6961;
  }

  .dpi-main-btn:disabled {
    opacity: 0.65;
    cursor: wait;
  }

  .dpi-modes {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
    margin-top: 6px;
  }

  .dpi-mode-btn {
    padding: 7px 8px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(255, 255, 255, 0.04);
    color: rgba(255, 255, 255, 0.78);
    font-size: 11.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .dpi-mode-btn:hover {
    background: rgba(255, 255, 255, 0.09);
    color: #fff;
  }

  .dpi-mode-btn.active {
    background: rgba(var(--dw-b), 0.24);
    border-color: rgba(var(--dw-b), 0.7);
    color: #fff;
  }

  .wd-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 9px 11px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.08);
    margin-top: 4px;
  }

  .dpi-select {
    width: 100%;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(15, 16, 24, 0.85);
    color: #fff;
    font-size: 12.5px;
    font-family: inherit;
    outline: none;
  }

  .dpi-probes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    margin-top: 2px;
  }

  .dpi-probe {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 9px;
    border-radius: 8px;
    font-size: 11.5px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .dpi-probe b {
    font-weight: 600;
  }

  .dpi-probe span:last-child {
    margin-left: auto;
    opacity: 0.72;
  }

  .dpi-p-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .dpi-probe.ok .dpi-p-dot {
    background: #30d158;
    box-shadow: 0 0 6px #30d158;
  }

  .dpi-probe.fail .dpi-p-dot {
    background: #ff453a;
    box-shadow: 0 0 6px #ff453a;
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

  .hw-bar {
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(var(--dw-b), 0.12);
    border: 1px solid rgba(var(--dw-b), 0.35);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .hw-lbl {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.85);
    font-weight: 600;
  }
  .hw-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .hw-chip {
    padding: 5px 10px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font-size: 11.5px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
  }
  .hw-chip:hover {
    background: rgba(var(--dw-b), 0.35);
    border-color: rgb(var(--dw-b));
  }

  .hk-custom-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 8px;
    padding-top: 10px;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }
  .hk-custom-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.04);
  }
  .hk-sel {
    flex: 1;
    min-width: 160px;
  }
  .hk-val {
    width: 62px;
    padding: 6px 8px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(0, 0, 0, 0.25);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    text-align: center;
  }
  .hk-del {
    width: 30px;
    height: 30px;
    border-radius: 8px;
    border: none;
    background: rgba(239, 68, 68, 0.14);
    color: #fca5a5;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }
  .hk-del:hover {
    background: rgba(239, 68, 68, 0.32);
    color: #fff;
  }

  :global(:root[data-air-theme="light"]) .tabs button,
  :global(:root[data-air-theme="pearl"]) .tabs button {
    background: rgba(0, 0, 0, 0.05);
    color: var(--muted, #69696f);
  }
  :global(:root[data-air-theme="light"]) .tabs button.active,
  :global(:root[data-air-theme="pearl"]) .tabs button.active {
    background: rgba(var(--dw-b), 0.16);
    color: var(--ink, #131316);
  }
  :global(:root[data-air-theme="light"]) label:not(.set-row):not(.chk),
  :global(:root[data-air-theme="pearl"]) label:not(.set-row):not(.chk) {
    color: var(--ink, #131316);
  }
  :global(:root[data-air-theme="light"]) input:not([type='checkbox']):not([type='range']),
  :global(:root[data-air-theme="light"]) .hk-val,
  :global(:root[data-air-theme="pearl"]) input:not([type='checkbox']):not([type='range']),
  :global(:root[data-air-theme="pearl"]) .hk-val {
    background: #f3f4f6;
    border-color: rgba(0, 0, 0, 0.14);
    color: #131316;
  }
  :global(:root[data-air-theme="light"]) .sec-btn,
  :global(:root[data-air-theme="light"]) .hk-btn,
  :global(:root[data-air-theme="light"]) .hw-chip,
  :global(:root[data-air-theme="pearl"]) .sec-btn,
  :global(:root[data-air-theme="pearl"]) .hk-btn,
  :global(:root[data-air-theme="pearl"]) .hw-chip {
    background: rgba(0, 0, 0, 0.06);
    border-color: rgba(0, 0, 0, 0.14);
    color: #131316;
  }
  :global(:root[data-air-theme="light"]) .ym-auth-card,
  :global(:root[data-air-theme="light"]) .mod-box,
  :global(:root[data-air-theme="light"]) .hk-custom-row,
  :global(:root[data-air-theme="pearl"]) .ym-auth-card,
  :global(:root[data-air-theme="pearl"]) .mod-box,
  :global(:root[data-air-theme="pearl"]) .hk-custom-row {
    background: rgba(0, 0, 0, 0.035);
    border-color: rgba(0, 0, 0, 0.1);
  }
  :global(:root[data-air-theme="light"]) .ym-name,
  :global(:root[data-air-theme="light"]) .sc-proxy-title,
  :global(:root[data-air-theme="light"]) .sc-proxy-title:hover span:first-child,
  :global(:root[data-air-theme="light"]) .skin-card,
  :global(:root[data-air-theme="light"]) .hw-lbl,
  :global(:root[data-air-theme="pearl"]) .ym-name,
  :global(:root[data-air-theme="pearl"]) .sc-proxy-title,
  :global(:root[data-air-theme="pearl"]) .sc-proxy-title:hover span:first-child,
  :global(:root[data-air-theme="pearl"]) .skin-card,
  :global(:root[data-air-theme="pearl"]) .hw-lbl {
    color: #131316;
  }
  :global(:root[data-air-theme="light"]) .hint,
  :global(:root[data-air-theme="light"]) .ym-sub,
  :global(:root[data-air-theme="light"]) .skin-card span,
  :global(:root[data-air-theme="pearl"]) .hint,
  :global(:root[data-air-theme="pearl"]) .ym-sub,
  :global(:root[data-air-theme="pearl"]) .skin-card span {
    color: #69696f;
  }
  :global(:root[data-air-theme="light"]) .skin-card,
  :global(:root[data-air-theme="pearl"]) .skin-card {
    background: rgba(0, 0, 0, 0.03);
    border-color: rgba(0, 0, 0, 0.12);
  }
</style>
