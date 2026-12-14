<script lang="ts">
  import { Search, RotateCcw, RefreshCw, FolderOpen, Check } from 'lucide-svelte';
  import { convertFileSrc } from '@tauri-apps/api/core';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { ADDONS_META, DEFAULT_ADDONS_CONFIG, type AddonId } from '../stores/addons';
  import { player } from '../stores/player.svelte';

  let search = $state('');
  let selectedId = $state<AddonId>('drainwave');
  let collapsed = $state<Record<string, boolean>>({});
  let selectedTrackFollowSlot = $state(0);

  const filteredAddons = $derived.by(() => {
    const q = search.trim().toLowerCase();
    if (!q) return ADDONS_META;
    return ADDONS_META.filter(
      (a) => a.name.toLowerCase().includes(q) || a.description.toLowerCase().includes(q)
    );
  });

  const activeMeta = $derived(ADDONS_META.find((a) => a.id === selectedId) ?? ADDONS_META[0]);
  const activeCfg = $derived(player.addons[selectedId] ?? {});
  const trackFollowCfg = $derived(player.addons.track_follow);
  const trackFollowPath = $derived(String(trackFollowCfg.slotPaths?.[selectedTrackFollowSlot] ?? ''));

  $effect(() => {
    if (selectedId === 'track_follow') {
      selectedTrackFollowSlot = Math.min(11, Math.max(0, Number(trackFollowCfg.activeSlot) || 0));
    }
  });

  function toggleSection(key: string) {
    collapsed = { ...collapsed, [key]: !collapsed[key] };
  }

  function resetSection(items: { id: string }[]) {
    const keys = items.map((i) => i.id);
    player.resetAddonKeys(selectedId, keys);
    player.showToast('Секция сброшена к значениям по умолчанию');
  }

  async function refreshFckCensor() {
    try {
      const count = await invoke<number>('refresh_fckcensor_list');
      player.showToast(`FckCensor: загружено ${count} правил`);
    } catch (e) {
      player.showToast(`Ошибка FckCensor: ${e}`);
    }
  }

  async function pickCustomFont() {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Шрифты', extensions: ['ttf', 'otf', 'woff', 'woff2'] }],
    });
    if (typeof selected === 'string' && player.settings) {
      await player.saveSettings({
        ...player.settings,
        custom_font_path: selected,
        custom_font_name: selected.split(/[\\/]/).pop() ?? 'Custom',
      });
    }
  }

  async function pickTrackFollowImage() {
    const selected = await open({
      multiple: false,
      filters: [{ name: 'Изображение или GIF', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
    });
    if (typeof selected !== 'string') return;
    const slotPaths = Array.from({ length: 12 }, (_, i) => String(trackFollowCfg.slotPaths?.[i] ?? ''));
    slotPaths[selectedTrackFollowSlot] = selected;
    await player.updateAddon('track_follow', { slotPaths });
  }

  async function clearTrackFollowSlot() {
    const slotPaths = Array.from({ length: 12 }, (_, i) => String(trackFollowCfg.slotPaths?.[i] ?? ''));
    slotPaths[selectedTrackFollowSlot] = '';
    await player.updateAddon('track_follow', { slotPaths });
  }
</script>

<div class="ps-shell">
  <!-- Колонка 1: Список аддонов -->
  <div class="ps-left">
    <div class="ps-search">
      <Search size={14} />
      <input bind:value={search} placeholder="Поиск аддона..." />
    </div>

    <div class="ps-cat-label">Аддоны ({filteredAddons.length})</div>

    <div class="ps-list">
      {#each filteredAddons as addon}
        {@const enabled = player.addons[addon.id]?.enabled ?? true}
        <div
          class="ps-row"
          class:selected={selectedId === addon.id}
          role="button"
          tabindex="0"
          onclick={() => (selectedId = addon.id)}
          onkeydown={(e) => e.key === 'Enter' && (selectedId = addon.id)}
        >
          <button
            type="button"
            class="ps-check"
            class:on={enabled}
            title={enabled ? 'Выключить' : 'Включить'}
            onclick={(e) => {
              e.stopPropagation();
              player.updateAddon(addon.id, { enabled: !enabled });
            }}
          >
            {#if enabled}<Check size={11} strokeWidth={3} />{/if}
          </button>
          <span class="ps-mini-icon" style="background: {addon.iconBg};">{addon.iconLabel}</span>
          <span class="ps-row-name">{addon.name}</span>
        </div>
      {/each}
    </div>
  </div>

  <!-- Колонка 2: Настройки выбранного аддона -->
  <div class="ps-right">
    <div class="ps-right-head">
      <div class="ps-head-info">
        <span class="ps-head-icon" style="background: {activeMeta.iconBg};">{activeMeta.iconLabel}</span>
        <div class="ps-head-text">
          <div class="ps-title">{activeMeta.name}</div>
          <div class="ps-desc">{activeMeta.description}</div>
        </div>
      </div>
      <button
        type="button"
        class="ps-toggle-btn"
        class:off={!activeCfg.enabled}
        onclick={() => player.updateAddon(selectedId, { enabled: !activeCfg.enabled })}
      >
        {activeCfg.enabled ? 'Выключить' : 'Включить'}
      </button>
    </div>

    <div class="ps-scroll">
      {#if selectedId === 'custom_fonts' && player.settings}
        <div class="ps-card">
          <div class="ps-card-head">Шрифт</div>
          <div class="ps-font-box">
            <div>{player.settings.custom_font_name || 'Системный SF Pro / Segoe UI'}</div>
            <div style="display:flex; gap:8px; margin-top:8px">
              <button type="button" class="ps-act-btn" onclick={pickCustomFont}><FolderOpen size={14} /> Выбрать файл</button>
              {#if player.settings.custom_font_path}
                <button
                  type="button"
                  class="ps-act-btn"
                  onclick={() => player.settings && player.saveSettings({ ...player.settings, custom_font_path: '', custom_font_name: '' })}
                >Сброс</button>
              {/if}
            </div>
          </div>
        </div>
        <div class="ps-card">
          <div class="ps-card-head">Жирность ({player.settings.font_weight})</div>
          <input
            type="range" min="300" max="800" step="100"
            value={player.settings.font_weight}
            oninput={(e) => player.settings && player.saveSettings({ ...player.settings, font_weight: Number((e.target as HTMLInputElement).value) })}
            class="ps-slider"
          />
        </div>
        <div class="ps-card">
          <div class="ps-card-head">Межбуквенный интервал ({player.settings.letter_spacing}px)</div>
          <input
            type="range" min="-1" max="3" step="0.2"
            value={player.settings.letter_spacing}
            oninput={(e) => player.settings && player.saveSettings({ ...player.settings, letter_spacing: Number((e.target as HTMLInputElement).value) })}
            class="ps-slider"
          />
        </div>
      {:else if selectedId === 'fckcensor'}
        <div class="ps-card">
          <button type="button" class="ps-act-btn" onclick={refreshFckCensor}>
            <RefreshCw size={14} /> Обновить удалённую базу FckCensorData
          </button>
        </div>
      {:else if selectedId === 'track_follow'}
        <div class="ps-card">
          <div class="ps-card-head">Слоты изображений · до 12 файлов</div>
          <div class="tf-slots">
            {#each Array.from({ length: 12 }, (_, i) => i) as slot}
              <button
                type="button"
                class="tf-slot"
                class:active={selectedTrackFollowSlot === slot}
                class:filled={!!trackFollowCfg.slotPaths?.[slot]}
                onclick={() => {
                  selectedTrackFollowSlot = slot;
                  player.updateAddon('track_follow', { activeSlot: slot });
                }}
                aria-label="Слот {slot + 1}{trackFollowCfg.slotPaths?.[slot] ? ', заполнен' : ', пустой'}"
              >{slot + 1}</button>
            {/each}
          </div>
          <div class="ps-font-box">
            {#if trackFollowPath}
              <div class="tf-file">{trackFollowPath.split(/[\\/]/).pop()}</div>
              <img class="tf-preview" src={convertFileSrc(trackFollowPath)} alt="Предпросмотр слота {selectedTrackFollowSlot + 1}" />
            {:else}
              <div class="tf-file">Слот {selectedTrackFollowSlot + 1} пуст</div>
            {/if}
            <div class="tf-actions">
              <button type="button" class="ps-act-btn" onclick={pickTrackFollowImage}><FolderOpen size={14} /> Выбрать GIF или изображение</button>
              {#if trackFollowPath}<button type="button" class="ps-act-btn" onclick={clearTrackFollowSlot}>Очистить слот</button>{/if}
            </div>
          </div>
        </div>
        <div class="ps-card">
          <div class="ps-card-head">Размер маркера ({trackFollowCfg.imageSize}px)</div>
          <input type="range" min="16" max="64" step="2" value={trackFollowCfg.imageSize} oninput={(e) => player.updateAddon('track_follow', { imageSize: Number((e.target as HTMLInputElement).value) })} class="ps-slider" />
        </div>
        <div class="ps-card">
          <div class="ps-card-head">Смещение по X ({trackFollowCfg.offsetX}px)</div>
          <input type="range" min="-80" max="80" step="2" value={trackFollowCfg.offsetX} oninput={(e) => player.updateAddon('track_follow', { offsetX: Number((e.target as HTMLInputElement).value) })} class="ps-slider" />
        </div>
        <div class="ps-card">
          <div class="ps-card-head">Смещение по Y ({trackFollowCfg.offsetY}px)</div>
          <input type="range" min="-28" max="28" step="2" value={trackFollowCfg.offsetY} oninput={(e) => player.updateAddon('track_follow', { offsetY: Number((e.target as HTMLInputElement).value) })} class="ps-slider" />
        </div>
      {/if}

      {#each activeMeta.sections as sec}
        {@const secKey = `${selectedId}:${sec.num}`}
        <div class="ps-sec">
          <button type="button" class="ps-sec-head" onclick={() => toggleSection(secKey)}>
            <span class="ps-sec-num">{sec.num}</span>
            <span class="ps-sec-title">{sec.title}</span>
            <span class="ps-sec-chev">{collapsed[secKey] ? '▸' : '▾'}</span>
          </button>

          {#if !collapsed[secKey]}
            <div class="ps-sec-items">
              {#each sec.items as item}
                {@const val = activeCfg[item.id] ?? (DEFAULT_ADDONS_CONFIG[selectedId] as any)[item.id]}
                <div class="ps-card">
                  <div class="ps-card-top">
                    <div>
                      <div class="ps-card-name">{item.name}</div>
                      {#if item.description}
                        <div class="ps-card-desc">{item.description}</div>
                      {/if}
                    </div>
                    {#if item.type === 'slider'}
                      <button
                        type="button"
                        class="ps-reset-btn"
                        onclick={() => player.resetAddonKeys(selectedId, [item.id])}
                      >
                        <RotateCcw size={11} /> Сбросить
                      </button>
                    {/if}
                  </div>

                  {#if item.type === 'boolean'}
                    <button
                      type="button"
                      class="ps-bool-val"
                      class:on={!!val}
                      onclick={() => player.updateAddon(selectedId, { [item.id]: !val })}
                    >
                      {val ? 'Включено' : 'Выключено'}
                    </button>
                  {:else if item.type === 'select' && item.options}
                    <select
                      class="ps-select"
                      value={String(val)}
                      onchange={(e) => player.updateAddon(selectedId, { [item.id]: (e.target as HTMLSelectElement).value })}
                    >
                      {#each item.options as opt}
                        <option value={opt.value}>{opt.label}</option>
                      {/each}
                    </select>
                  {:else if item.type === 'slider'}
                    <div class="ps-slider-row">
                      <span class="ps-slider-val">{val}</span>
                      <input
                        type="range"
                        class="ps-slider"
                        min={item.min ?? 0}
                        max={item.max ?? 100}
                        step={item.step ?? 1}
                        value={Number(val)}
                        oninput={(e) => player.updateAddon(selectedId, { [item.id]: Number((e.target as HTMLInputElement).value) })}
                      />
                    </div>
                  {:else if item.type === 'color'}
                    <div class="ps-color-row">
                      <input
                        type="color"
                        value={String(val || '#8a63b3')}
                        oninput={(e) => player.updateAddon(selectedId, { [item.id]: (e.target as HTMLInputElement).value })}
                      />
                      <span>{String(val || '#8a63b3').toUpperCase()}</span>
                    </div>
                  {/if}
                </div>
              {/each}

              <div class="ps-sec-foot">
                <button type="button" class="ps-reset-btn" onclick={() => resetSection(sec.items)}>
                  <RotateCcw size={11} /> Сбросить секцию
                </button>
              </div>
            </div>
          {/if}
        </div>
      {/each}

      {#if activeMeta.sections.length === 0 && selectedId !== 'custom_fonts'}
        <div class="ps-empty-set">
          <p>У этого аддона нет дополнительных параметров — используй переключатель сверху или слева.</p>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .ps-shell {
    display: grid;
    grid-template-columns: 230px 1fr;
    gap: 14px;
    height: 100%;
    min-height: 0;
  }

  .ps-left,
  .ps-right {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: 14px;
    background: rgba(10, 10, 14, 0.56);
    border: 1px solid rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }

  .ps-left {
    padding: 10px;
    gap: 8px;
  }

  .ps-search {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 10px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.55);
  }

  .ps-search input {
    flex: 1;
    min-width: 0;
    background: none;
    border: none;
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }

  .ps-cat-label {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.45);
    padding: 2px 6px;
  }

  .ps-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ps-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 8px;
    border-radius: 9px;
    color: rgba(255, 255, 255, 0.78);
    font-size: 12.5px;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    user-select: none;
  }

  .ps-row:hover {
    background: rgba(255, 255, 255, 0.06);
  }

  .ps-row.selected {
    background: rgba(255, 255, 255, 0.11);
    color: #fff;
    font-weight: 600;
  }

  .ps-check {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1.5px solid rgba(255, 255, 255, 0.25);
    background: transparent;
    padding: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    cursor: pointer;
  }

  .ps-check.on {
    background: #22c55e;
    border-color: #22c55e;
    color: #05130a;
  }

  .ps-mini-icon {
    width: 20px;
    height: 20px;
    border-radius: 5px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 9px;
    font-weight: 800;
    color: #fff;
    flex-shrink: 0;
  }

  .ps-row-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Правая колонка */
  .ps-right {
    padding: 12px 14px;
    gap: 10px;
  }

  .ps-right-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 10px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    flex-shrink: 0;
  }

  .ps-head-info {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
  }

  .ps-head-icon {
    width: 36px;
    height: 36px;
    border-radius: 9px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 900;
    color: #fff;
    flex-shrink: 0;
  }

  .ps-head-text {
    min-width: 0;
  }

  .ps-title {
    font-size: 16px;
    font-weight: 800;
    letter-spacing: -0.015em;
  }

  .ps-desc {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.56);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ps-toggle-btn {
    padding: 7px 15px;
    border-radius: 9px;
    border: none;
    background: rgba(255, 255, 255, 0.92);
    color: #0b0b10;
    font-size: 12px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    flex-shrink: 0;
  }

  .ps-toggle-btn.off {
    background: #22c55e;
    color: #05130a;
  }

  .ps-scroll {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-right: 4px;
  }

  .ps-sec {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ps-sec-head {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 9px 12px;
    border-radius: 10px;
    border: 1px solid rgba(255, 255, 255, 0.08);
    background: rgba(255, 255, 255, 0.03);
    color: #fff;
    font-size: 13px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
    text-align: left;
  }

  .ps-sec-num {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.1);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
  }

  .ps-sec-chev {
    margin-left: auto;
    color: rgba(255, 255, 255, 0.5);
  }

  .ps-sec-items {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ps-card {
    padding: 11px 14px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.07);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ps-card-top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    gap: 8px;
  }

  .ps-card-name {
    font-size: 12.5px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.9);
  }

  .ps-card-desc {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.48);
    margin-top: 2px;
  }

  .ps-bool-val {
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    font-size: 12.5px;
    font-weight: 700;
    font-family: inherit;
    color: #ef4444;
    cursor: pointer;
    width: fit-content;
  }

  .ps-bool-val.on {
    color: #22c55e;
  }

  .ps-select {
    width: 100%;
    padding: 7px 10px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }

  .ps-slider-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .ps-slider-val {
    font-size: 12px;
    font-weight: 700;
    min-width: 34px;
    font-variant-numeric: tabular-nums;
  }

  .ps-slider {
    flex: 1;
    accent-color: #fff;
    cursor: pointer;
  }

  .ps-reset-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: none;
    border: none;
    color: rgba(255, 255, 255, 0.52);
    font-size: 11px;
    font-family: inherit;
    cursor: pointer;
  }

  .ps-reset-btn:hover {
    color: #fff;
  }

  .ps-sec-foot {
    display: flex;
    justify-content: flex-end;
  }

  .ps-color-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    font-family: monospace;
  }

  .ps-color-row input[type='color'] {
    width: 28px;
    height: 24px;
    border: none;
    background: none;
    cursor: pointer;
  }

  .ps-act-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    cursor: pointer;
    width: fit-content;
  }

  .ps-empty-set {
    padding: 14px;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.65);
    line-height: 1.5;
  }

  .ps-card-head {
    font-size: 12.5px;
    font-weight: 600;
  }

  .ps-font-box {
    font-size: 12px;
    color: rgba(255, 255, 255, 0.75);
  }

  .tf-slots {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
    margin: 10px 0;
  }

  .tf-slot {
    height: 30px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.65);
    cursor: pointer;
    font: inherit;
    font-size: 11px;
  }

  .tf-slot.filled { color: #7dd3fc; }
  .tf-slot.active { border-color: #38bdf8; background: rgba(56, 189, 248, 0.16); color: #fff; }
  .tf-file { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tf-preview { display: block; width: 52px; height: 52px; margin-top: 8px; object-fit: contain; border-radius: 8px; background: rgba(0,0,0,.2); }
  .tf-actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 8px; }
</style>
