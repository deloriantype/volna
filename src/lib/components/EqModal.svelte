<script lang="ts">
  import { X, Sliders, RotateCcw, Sparkles } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';

  const BAND_LABELS = ['60 Гц', '230 Гц', '910 Гц', '3.6 кГц', '14 кГц'];

  const PRESETS: Record<string, { label: string; bands: number[] }> = {
    flat: { label: 'Ровный', bands: [0, 0, 0, 0, 0] },
    bass: { label: 'Bass Boost', bands: [6, 4, 0, 1, 2] },
    vocal: { label: 'Вокал', bands: [-2, 0, 4, 5, 2] },
    electronic: { label: 'Электроника', bands: [5, 2, -1, 3, 5] },
    rock: { label: 'Рок', bands: [4, 2, -1, 3, 4] },
    latenight: { label: 'Ночной', bands: [-3, 1, 3, 2, -2] },
  };

  let enabled = $derived(player.settings?.eq_enabled ?? false);
  let bands = $derived(player.settings?.eq_bands ?? [0, 0, 0, 0, 0]);
  let preset = $derived(player.settings?.eq_preset ?? 'flat');
  let quality = $derived(player.settings?.audio_quality ?? 'lossless');

  function toggleEq() {
    player.setEq(!enabled, [...bands], preset);
  }

  function applyPreset(key: string) {
    const p = PRESETS[key];
    if (!p) return;
    player.setEq(true, [...p.bands], key);
  }

  function onBandInput(idx: number, val: number) {
    const next = [...bands];
    next[idx] = val;
    player.setEq(true, next, 'custom');
  }
</script>

{#if player.eqOpen}
  <div
    class="eq-backdrop"
    role="presentation"
    onclick={(e) => e.target === e.currentTarget && (player.eqOpen = false)}
  >
    <div class="eq-modal liquid-glass" role="dialog" aria-modal="true" aria-label="Звук и эквалайзер">
      <div class="eq-head">
        <div class="eq-title">
          <Sliders size={18} />
          <h3>Звук и качество</h3>
        </div>
        <button class="btn-ghost" onclick={() => (player.eqOpen = false)} title="Закрыть">
          <X size={18} />
        </button>
      </div>

      <div class="qual-sec">
        <div class="sec-label">Качество аудиопотока</div>
        <div class="qual-pills">
          <button
            class:active={quality === 'lossless'}
            onclick={() => player.setAudioQuality('lossless')}
          >
            <Sparkles size={13} /> Lossless (FLAC)
          </button>
          <button
            class:active={quality === 'high'}
            onclick={() => player.setAudioQuality('high')}
          >
            Высокое (320 kbps)
          </button>
          <button
            class:active={quality === 'normal'}
            onclick={() => player.setAudioQuality('normal')}
          >
            Обычное (192 kbps)
          </button>
        </div>
      </div>

      <div class="eq-sec">
        <div class="eq-sec-head">
          <div class="sec-label">5-полосный эквалайзер</div>
          <div class="eq-actions">
            <button class="reset-btn" onclick={() => applyPreset('flat')} title="Сбросить">
              <RotateCcw size={13} /> Сброс
            </button>
            <button class="toggle-pill" class:on={enabled} onclick={toggleEq}>
              {enabled ? 'Вкл' : 'Выкл'}
            </button>
          </div>
        </div>

        <div class="preset-row">
          {#each Object.entries(PRESETS) as [key, p]}
            <button
              class="preset-btn"
              class:active={preset === key}
              onclick={() => applyPreset(key)}
            >
              {p.label}
            </button>
          {/each}
        </div>

        <div class="bands-grid" class:disabled={!enabled}>
          {#each BAND_LABELS as lbl, i}
            <div class="band-col">
              <span class="band-db">{bands[i] > 0 ? `+${bands[i].toFixed(0)}` : bands[i].toFixed(0)} дБ</span>
              <div class="band-slider-wrap">
                <input
                  type="range"
                  min="-12"
                  max="12"
                  step="1"
                  value={bands[i]}
                  oninput={(e) => onBandInput(i, Number((e.target as HTMLInputElement).value))}
                  aria-label={lbl}
                />
              </div>
              <span class="band-hz">{lbl}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

<style>
  .eq-backdrop {
    position: fixed;
    inset: 0;
    z-index: 460;
    background: rgba(0, 0, 0, 0.45);
    backdrop-filter: blur(8px);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .eq-modal {
    width: min(520px, 92vw);
    border-radius: 22px;
    padding: 20px 22px 22px;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .eq-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .eq-title {
    display: flex;
    align-items: center;
    gap: 9px;
  }

  .eq-title h3 {
    font-size: 16px;
    font-weight: 700;
  }

  .sec-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: rgba(255, 255, 255, 0.5);
    margin-bottom: 8px;
  }

  .qual-pills {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }

  .qual-pills button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 9px 10px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.76);
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .qual-pills button.active {
    background: rgba(var(--dw-b), 0.24);
    border-color: rgba(var(--dw-b), 0.55);
    color: #fff;
  }

  .eq-sec-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .eq-sec-head .sec-label {
    margin-bottom: 0;
  }

  .eq-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .reset-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 4px 9px;
    border-radius: 8px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.05);
    color: rgba(255, 255, 255, 0.72);
    font-size: 11px;
    font-family: inherit;
    cursor: pointer;
  }

  .toggle-pill {
    padding: 4px 12px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.72);
    font-size: 11px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
  }

  .toggle-pill.on {
    background: #22c55e;
    border-color: #22c55e;
    color: #05180c;
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 14px;
  }

  .preset-btn {
    padding: 5px 11px;
    border-radius: 99px;
    border: 1px solid rgba(255, 255, 255, 0.1);
    background: rgba(255, 255, 255, 0.04);
    color: rgba(255, 255, 255, 0.72);
    font-size: 11.5px;
    font-family: inherit;
    cursor: pointer;
  }

  .preset-btn.active {
    background: rgba(255, 255, 255, 0.18);
    color: #fff;
    border-color: rgba(255, 255, 255, 0.35);
  }

  .bands-grid {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 10px;
    padding: 14px 10px;
    border-radius: 16px;
    background: rgba(0, 0, 0, 0.24);
    border: 1px solid rgba(255, 255, 255, 0.07);
    transition: opacity 0.2s ease;
  }

  .bands-grid.disabled {
    opacity: 0.55;
  }

  .band-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }

  .band-db {
    font-size: 11px;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.7);
  }

  .band-slider-wrap {
    height: 110px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .band-slider-wrap input[type='range'] {
    width: 102px;
    transform: rotate(-90deg);
    accent-color: rgb(var(--dw-b));
    cursor: pointer;
  }

  .band-hz {
    font-size: 11px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.52);
  }
</style>
