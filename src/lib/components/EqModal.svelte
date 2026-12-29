<script lang="ts">
  import { X, Sliders, RotateCcw, Sparkles, Waves, Save, Trash2, Download, Upload } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';

  const FORCE_TUNECRAFT = (import.meta as unknown as { env?: Record<string, string> }).env?.VITE_FORCE_TUNECRAFT === '1';
  const isTuneCraftUser = $derived(
    FORCE_TUNECRAFT ||
      cloud.user?.id === '071fd7db-a25e-4c24-96f6-51d1a17218c3' ||
      cloud.user?.username?.toLowerCase() === 'wredcrystalsswarovski' ||
      (cloud.user as { tg_username?: string } | null)?.tg_username?.toLowerCase() === 'wredcrystalsswarovski'
  );

  const TC_PRESETS: Record<string, { label: string; bands: number[]; bass?: number }> = {
    flat: { label: 'Flat', bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], bass: 0 },
    bass: { label: 'Bass Boost', bands: [8, 7, 5, 2, 0, 0, 1, 2, 2, 1], bass: 6 },
    deepsub: { label: 'Deep Sub', bands: [10, 8, 4, 0, -2, -1, 1, 2, 3, 2], bass: 8 },
    club: { label: 'Club', bands: [5, 4, 2, 0, 1, 3, 4, 4, 3, 2], bass: 4 },
    electronic: { label: 'Electronic', bands: [6, 5, 2, 0, -2, 0, 2, 4, 5, 6], bass: 4 },
    rock: { label: 'Rock', bands: [5, 4, 2, 0, -1, 0, 2, 4, 4, 3], bass: 2 },
    pop: { label: 'Pop', bands: [-1, 2, 4, 4, 2, 0, -1, 1, 2, 3], bass: 1 },
    vocal: { label: 'Vocal', bands: [-3, -2, -1, 1, 4, 5, 5, 3, 1, 0], bass: 0 },
    acoustic: { label: 'Acoustic', bands: [3, 2, 1, 1, 2, 2, 3, 3, 2, 1], bass: 1 },
    night: { label: 'Night', bands: [-4, -2, 0, 2, 3, 3, 2, 1, -1, -3], bass: 0 },
  };

  const TC_CUSTOM_KEY = 'volna_tunecraft_custom_presets_v1';
  type TcCustomPreset = { name: string; bands: number[]; preamp: number; bassBoost: number };
  let tcCustomPresets = $state<TcCustomPreset[]>(
    (() => {
      try {
        const raw = localStorage.getItem(TC_CUSTOM_KEY);
        const arr = raw ? JSON.parse(raw) : [];
        return Array.isArray(arr) ? arr : [];
      } catch {
        return [];
      }
    })()
  );
  let tcPreamp = $state(0);
  let tcBassBoost = $state(0);
  let tcTrebleBoost = $state(0);
  let tcBypass = $state(false);
  let tcRawBands = $state<number[]>([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
  let tcNewPresetName = $state('');
  let tcCanvas: HTMLCanvasElement | undefined = $state();

  function saveTcPresets(next: TcCustomPreset[]) {
    tcCustomPresets = next;
    try {
      localStorage.setItem(TC_CUSTOM_KEY, JSON.stringify(next));
    } catch {}
  }

  function pushTuneCraftToEngine(
    raw: number[],
    preamp: number,
    bass: number,
    treble = tcTrebleBoost,
    presetKey = 'custom',
    turnOn = true
  ) {
    const bassWeights = [1.0, 0.75, 0.4, 0.1, 0, 0, 0, 0, 0, 0];
    const trebleWeights = [0, 0, 0, 0, 0, 0.1, 0.35, 0.65, 0.9, 1.0];
    const computed = raw.map((v, i) =>
      Math.max(-12, Math.min(12, Math.round(v + preamp + bass * bassWeights[i] + treble * trebleWeights[i])))
    );
    player.setEq(turnOn && !tcBypass, computed, presetKey, speed, reverb);
  }

  function applyTcPreset(key: string) {
    const p = TC_PRESETS[key];
    if (!p) return;
    tcRawBands = [...p.bands];
    tcPreamp = 0;
    tcBassBoost = p.bass ?? 0;
    tcTrebleBoost = 0;
    tcBypass = false;
    pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost, key, true);
  }

  function resetTc() {
    tcRawBands = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    tcPreamp = 0;
    tcBassBoost = 0;
    tcTrebleBoost = 0;
    tcBypass = false;
    pushTuneCraftToEngine(tcRawBands, 0, 0, 0, 'flat', true);
  }

  function toggleTcBypass() {
    tcBypass = !tcBypass;
    pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost, preset, true);
  }

  function saveTcCustom() {
    const name = tcNewPresetName.trim();
    if (!name) return;
    const next = [
      ...tcCustomPresets.filter((p) => p.name.toLowerCase() !== name.toLowerCase()),
      { name, bands: [...tcRawBands], preamp: tcPreamp, bassBoost: tcBassBoost },
    ];
    saveTcPresets(next);
    tcNewPresetName = '';
    player.showToast(`Пресет «${name}» сохранён`);
  }

  function loadTcCustom(p: TcCustomPreset) {
    tcRawBands = [...p.bands];
    tcPreamp = p.preamp;
    tcBassBoost = p.bassBoost;
    pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost, `tc:${p.name}`, true);
  }

  function exportTcJson() {
    const data = JSON.stringify({ bands: tcRawBands, preamp: tcPreamp, bassBoost: tcBassBoost, custom: tcCustomPresets }, null, 2);
    navigator.clipboard?.writeText(data).then(() => player.showToast('Настройки TuneCraft скопированы в буфер')).catch(() => {});
  }

  function importTcJson() {
    const raw = window.prompt('Вставьте JSON пресета TuneCraft:');
    if (!raw) return;
    try {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed.bands) && parsed.bands.length === 10) {
        tcRawBands = parsed.bands.map((n: unknown) => Math.max(-12, Math.min(12, Number(n) || 0)));
        tcPreamp = Number(parsed.preamp) || 0;
        tcBassBoost = Number(parsed.bassBoost) || 0;
        if (Array.isArray(parsed.custom)) saveTcPresets(parsed.custom);
        pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost, 'custom', true);
        player.showToast('Пресет TuneCraft импортирован');
      }
    } catch {
      player.showToast('Некорректный JSON');
    }
  }

  $effect(() => {
    if (!player.eqOpen || !isTuneCraftUser || !tcCanvas) return;
    let raf = 0;
    const draw = () => {
      raf = requestAnimationFrame(draw);
      if (!tcCanvas) return;
      const ctx = tcCanvas.getContext('2d');
      if (!ctx) return;
      const w = tcCanvas.width;
      const h = tcCanvas.height;
      ctx.clearRect(0, 0, w, h);
      const spec = player.telemetry.spectrum || [];
      const bars = 32;
      const bw = w / bars;
      for (let i = 0; i < bars; i++) {
        const val = player.isPlaying ? Math.min(1, (spec[i] ?? 0) * 0.75) : 0.05;
        const bh = Math.max(3, val * (h - 8));
        const grad = ctx.createLinearGradient(0, h - bh, 0, h);
        grad.addColorStop(0, '#00f5a0');
        grad.addColorStop(1, '#00d9f5');
        ctx.fillStyle = grad;
        ctx.fillRect(i * bw + 2, h - bh, Math.max(2, bw - 4), bh);
      }
    };
    raf = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(raf);
  });

  const BAND_LABELS = ['32', '64', '125', '250', '500', '1K', '2K', '4K', '8K', '16K'];

  const PRESETS: Record<string, { label: string; bands: number[] }> = {
    flat: { label: 'Ровный', bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
    bass: { label: 'Bass Boost', bands: [7, 6, 4, 2, 0, 0, 1, 2, 2, 1] },
    vocal: { label: 'Вокал', bands: [-3, -2, -1, 1, 3, 5, 5, 3, 1, 0] },
    electronic: { label: 'Электроника', bands: [6, 5, 2, 0, -2, 0, 2, 4, 5, 6] },
    rock: { label: 'Рок', bands: [5, 4, 2, 0, -1, 0, 2, 4, 4, 3] },
    lofi: { label: 'Lo-Fi', bands: [3, 4, 2, 1, 0, -1, -3, -5, -7, -9] },
    latenight: { label: 'Ночной', bands: [-4, -2, 0, 2, 3, 3, 2, 1, -1, -3] },
  };

  const FX_MODES = [
    { id: 'normal', label: 'Обычный', speed: 1.0, reverb: 0.0 },
    { id: 'slowed', label: 'Slowed + Reverb', speed: 0.85, reverb: 0.42 },
    { id: 'deep', label: 'Deep Slowed', speed: 0.78, reverb: 0.58 },
    { id: 'nightcore', label: 'Nightcore', speed: 1.20, reverb: 0.08 },
  ] as const;

  function normalizeBands(raw?: number[]): number[] {
    if (!raw || raw.length === 0) return [0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    if (raw.length === 5) {
      return Array.from({ length: 10 }, (_, i) => raw[Math.floor(i / 2)] ?? 0);
    }
    return Array.from({ length: 10 }, (_, i) => raw[i] ?? 0);
  }

  let enabled = $derived(player.settings?.eq_enabled ?? false);
  let bands = $derived(normalizeBands(player.settings?.eq_bands));
  let preset = $derived(player.settings?.eq_preset ?? 'flat');
  let quality = $derived(player.settings?.audio_quality ?? 'lossless');
  let speed = $derived(player.settings?.playback_speed ?? 1.0);
  let reverb = $derived(player.settings?.reverb_mix ?? 0.0);

  const svgCurve = $derived.by(() => {
    const w = 560;
    const h = 76;
    const padX = 16;
    const padY = 10;
    const innerW = w - padX * 2;
    const innerH = h - padY * 2;
    const pts = bands.map((db, i) => {
      const x = padX + (i / 9) * innerW;
      const y = padY + ((12 - (enabled ? db : 0)) / 24) * innerH;
      return { x, y };
    });
    let line = `M ${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
    for (let i = 0; i < pts.length - 1; i++) {
      const p0 = pts[i];
      const p1 = pts[i + 1];
      const cx = (p0.x + p1.x) / 2;
      line += ` C ${cx.toFixed(1)} ${p0.y.toFixed(1)}, ${cx.toFixed(1)} ${p1.y.toFixed(1)}, ${p1.x.toFixed(1)} ${p1.y.toFixed(1)}`;
    }
    const area = `${line} L ${pts[pts.length - 1].x.toFixed(1)} ${h} L ${pts[0].x.toFixed(1)} ${h} Z`;
    return { line, area, pts };
  });

  function toggleEq() {
    player.setEq(!enabled, [...bands], preset, speed, reverb);
  }

  function applyPreset(key: string) {
    const p = PRESETS[key];
    if (!p) return;
    player.setEq(true, [...p.bands], key, speed, reverb);
  }

  function onBandInput(idx: number, val: number) {
    const next = [...bands];
    next[idx] = val;
    player.setEq(true, next, 'custom', speed, reverb);
  }

  function applyFx(sp: number, rv: number) {
    player.setEq(enabled, [...bands], preset, sp, rv);
  }
</script>

{#if player.eqOpen}
  <div
    class="eq-backdrop"
    role="presentation"
    onclick={(e) => e.target === e.currentTarget && (player.eqOpen = false)}
  >
    {#if isTuneCraftUser}
      <div class="eq-modal tc-modal liquid-glass" role="dialog" aria-modal="true" aria-label="TuneCraft Audio EQ & Bass">
        <div class="eq-head">
          <div class="eq-title">
            <span class="eq-icon-badge tc-badge"><Sliders size={16} /></span>
            <div>
              <h3>TuneCraft · Audio EQ &amp; Bass</h3>
              <p>Студийный EQ, Bass/Treble Boost, спектральный анализатор и Slowed + Reverb</p>
            </div>
          </div>
          <div class="eq-actions">
            <button
              class="preset-btn"
              class:active={tcBypass}
              onclick={toggleTcBypass}
              title="Мгновенное сравнение с оригинальным звуком (A/B)"
            >
              {tcBypass ? 'A/B: Оригинал' : 'A/B: EQ'}
            </button>
            <button class="reset-btn" onclick={resetTc} title="Сброс"><RotateCcw size={13} /> Сброс</button>
            <button
              class="toggle-pill"
              class:on={enabled && !tcBypass}
              onclick={() => pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost, preset, !enabled)}
            >
              {enabled && !tcBypass ? 'Вкл' : 'Выкл'}
            </button>
            <button class="btn-ghost" onclick={() => (player.eqOpen = false)} title="Закрыть"><X size={18} /></button>
          </div>
        </div>

        <div class="qual-sec">
          <div class="sec-label">Качество аудиопотока</div>
          <div class="qual-pills">
            <button class:active={quality === 'lossless'} onclick={() => player.setAudioQuality('lossless')}>
              <Sparkles size={13} /> Lossless (FLAC)
            </button>
            <button class:active={quality === 'high'} onclick={() => player.setAudioQuality('high')}>
              Высокое (320 kbps)
            </button>
            <button class:active={quality === 'normal'} onclick={() => player.setAudioQuality('normal')}>
              Обычное (192 kbps)
            </button>
          </div>
        </div>

        <div class="fx-card">
          <div class="eq-sec-head">
            <div class="sec-label" style="margin:0"><Waves size={12} /> Эффекты · Slowed + Reverb</div>
            <div class="fx-pills">
              {#each FX_MODES as mode}
                {@const active = Math.abs(speed - mode.speed) < 0.02 && Math.abs(reverb - mode.reverb) < 0.03}
                <button class="preset-btn" class:active onclick={() => applyFx(mode.speed, mode.reverb)}>
                  {mode.label}
                </button>
              {/each}
            </div>
          </div>
          <div class="fx-sliders">
            <label class="fx-row">
              <span class="fx-name">Скорость / Pitch</span>
              <input
                type="range"
                min="0.70"
                max="1.30"
                step="0.01"
                value={speed}
                oninput={(e) => applyFx(Number((e.target as HTMLInputElement).value), reverb)}
              />
              <span class="fx-val">{speed.toFixed(2)}×</span>
            </label>
            <label class="fx-row">
              <span class="fx-name">Reverb (эхо)</span>
              <input
                type="range"
                min="0"
                max="1"
                step="0.02"
                value={reverb}
                oninput={(e) => applyFx(speed, Number((e.target as HTMLInputElement).value))}
              />
              <span class="fx-val">{Math.round(reverb * 100)}%</span>
            </label>
          </div>
        </div>

        <div class="tc-spec-box">
          <canvas bind:this={tcCanvas} width="600" height="84" class="tc-spec-canvas"></canvas>
          <svg class="tc-curve-overlay" viewBox="0 0 560 76" preserveAspectRatio="none">
            <defs>
              <linearGradient id="tcCurveGrad" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stop-color="#00f5a0" />
                <stop offset="100%" stop-color="#00d9f5" />
              </linearGradient>
            </defs>
            <line x1="16" y1="38" x2="544" y2="38" stroke="rgba(255,255,255,0.12)" stroke-dasharray="4 4" />
            <path d={svgCurve.line} fill="none" stroke="url(#tcCurveGrad)" stroke-width="2.4" stroke-linecap="round" />
            {#each svgCurve.pts as pt}
              <circle cx={pt.x} cy={pt.y} r="3" fill="#fff" stroke="#00f5a0" stroke-width="1.5" />
            {/each}
          </svg>
        </div>

        <div class="tc-trio">
          <div class="tc-knob-card">
            <div class="tc-knob-head">
              <span>Preamp</span>
              <b>{tcPreamp > 0 ? `+${tcPreamp}` : tcPreamp} dB</b>
            </div>
            <input
              type="range"
              min="-12"
              max="12"
              step="1"
              value={tcPreamp}
              oninput={(e) => {
                tcPreamp = Number((e.target as HTMLInputElement).value);
                pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost);
              }}
            />
          </div>
          <div class="tc-knob-card">
            <div class="tc-knob-head">
              <span>Bass Boost</span>
              <b>+{tcBassBoost} dB</b>
            </div>
            <input
              type="range"
              min="0"
              max="12"
              step="1"
              value={tcBassBoost}
              oninput={(e) => {
                tcBassBoost = Number((e.target as HTMLInputElement).value);
                pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost);
              }}
            />
          </div>
          <div class="tc-knob-card">
            <div class="tc-knob-head">
              <span>Treble Boost</span>
              <b>{tcTrebleBoost > 0 ? `+${tcTrebleBoost}` : tcTrebleBoost} dB</b>
            </div>
            <input
              type="range"
              min="-6"
              max="12"
              step="1"
              value={tcTrebleBoost}
              oninput={(e) => {
                tcTrebleBoost = Number((e.target as HTMLInputElement).value);
                pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost);
              }}
            />
          </div>
        </div>

        <div class="preset-row">
          {#each Object.entries(TC_PRESETS) as [key, p]}
            <button class="preset-btn" class:active={preset === key} onclick={() => applyTcPreset(key)}>{p.label}</button>
          {/each}
          {#each tcCustomPresets as cp}
            <span class="tc-cust-chip">
              <button class="preset-btn" class:active={preset === `tc:${cp.name}`} onclick={() => loadTcCustom(cp)}>{cp.name}</button>
              <button class="tc-del" onclick={() => saveTcPresets(tcCustomPresets.filter((x) => x.name !== cp.name))} title="Удалить"><Trash2 size={11} /></button>
            </span>
          {/each}
        </div>

        <div class="bands-grid" class:disabled={!enabled || tcBypass}>
          {#each BAND_LABELS as lbl, i}
            {@const pct = ((bands[i] + 12) / 24) * 100}
            <div class="band-col">
              <span class="band-db">{bands[i] > 0 ? `+${bands[i].toFixed(0)}` : bands[i].toFixed(0)}</span>
              <div class="band-slider-wrap">
                <div class="band-track">
                  <div class="band-level tc-level" style="height: {pct}%;"></div>
                </div>
                <input
                  type="range"
                  min="-12"
                  max="12"
                  step="1"
                  value={tcRawBands[i]}
                  oninput={(e) => {
                    const next = [...tcRawBands];
                    next[i] = Number((e.target as HTMLInputElement).value);
                    tcRawBands = next;
                    pushTuneCraftToEngine(tcRawBands, tcPreamp, tcBassBoost, tcTrebleBoost);
                  }}
                  aria-label="{lbl} Гц"
                />
              </div>
              <span class="band-hz">{lbl}</span>
            </div>
          {/each}
        </div>

        <div class="tc-footer">
          <div class="tc-save-row">
            <input class="tc-input" bind:value={tcNewPresetName} placeholder="Название пресета..." />
            <button class="preset-btn" onclick={saveTcCustom}><Save size={12} /> Сохранить</button>
          </div>
          <div class="tc-io">
            <button class="preset-btn" onclick={exportTcJson}><Download size={12} /> Экспорт</button>
            <button class="preset-btn" onclick={importTcJson}><Upload size={12} /> Импорт</button>
          </div>
        </div>
      </div>
    {:else}
    <div class="eq-modal liquid-glass" role="dialog" aria-modal="true" aria-label="Звук, эквалайзер и FX">
      <div class="eq-head">
        <div class="eq-title">
          <span class="eq-icon-badge"><Sliders size={16} /></span>
          <div>
            <h3>Звук и студийный EQ</h3>
            <p>10-полосный эквалайзер, качество потока и Slowed + Reverb в реальном времени</p>
          </div>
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

      <div class="fx-card">
        <div class="eq-sec-head">
          <div class="sec-label" style="margin:0"><Waves size={12} /> Эффекты · Slowed + Reverb</div>
          <div class="fx-pills">
            {#each FX_MODES as mode}
              {@const active = Math.abs(speed - mode.speed) < 0.02 && Math.abs(reverb - mode.reverb) < 0.03}
              <button
                class="preset-btn"
                class:active
                onclick={() => applyFx(mode.speed, mode.reverb)}
              >
                {mode.label}
              </button>
            {/each}
          </div>
        </div>

        <div class="fx-sliders">
          <label class="fx-row">
            <span class="fx-name">Скорость / Pitch</span>
            <input
              type="range"
              min="0.70"
              max="1.30"
              step="0.01"
              value={speed}
              oninput={(e) => applyFx(Number((e.target as HTMLInputElement).value), reverb)}
            />
            <span class="fx-val">{speed.toFixed(2)}×</span>
          </label>
          <label class="fx-row">
            <span class="fx-name">Reverb (эхо)</span>
            <input
              type="range"
              min="0"
              max="1"
              step="0.02"
              value={reverb}
              oninput={(e) => applyFx(speed, Number((e.target as HTMLInputElement).value))}
            />
            <span class="fx-val">{Math.round(reverb * 100)}%</span>
          </label>
        </div>
      </div>

      <div class="eq-sec">
        <div class="eq-sec-head">
          <div class="sec-label" style="margin:0">10-полосный графический эквалайзер</div>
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

        <div class="curve-box" class:disabled={!enabled}>
          <svg viewBox="0 0 560 76" preserveAspectRatio="none">
            <defs>
              <linearGradient id="eqCurveGrad" x1="0" y1="0" x2="1" y2="0">
                <stop offset="0%" stop-color="rgb(var(--dw-a))" />
                <stop offset="50%" stop-color="rgb(var(--dw-b))" />
                <stop offset="100%" stop-color="rgb(var(--dw-c))" />
              </linearGradient>
              <linearGradient id="eqAreaGrad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stop-color="rgb(var(--dw-b))" stop-opacity="0.34" />
                <stop offset="100%" stop-color="rgb(var(--dw-a))" stop-opacity="0.02" />
              </linearGradient>
            </defs>
            <line x1="16" y1="38" x2="544" y2="38" stroke="rgba(255,255,255,0.12)" stroke-dasharray="4 4" />
            <path d={svgCurve.area} fill="url(#eqAreaGrad)" />
            <path d={svgCurve.line} fill="none" stroke="url(#eqCurveGrad)" stroke-width="2.6" stroke-linecap="round" />
            {#each svgCurve.pts as pt}
              <circle cx={pt.x} cy={pt.y} r="3.4" fill="#fff" stroke="rgb(var(--dw-b))" stroke-width="1.5" />
            {/each}
          </svg>
        </div>

        <div class="bands-grid" class:disabled={!enabled}>
          {#each BAND_LABELS as lbl, i}
            {@const pct = ((bands[i] + 12) / 24) * 100}
            <div class="band-col">
              <span class="band-db">{bands[i] > 0 ? `+${bands[i].toFixed(0)}` : bands[i].toFixed(0)}</span>
              <div class="band-slider-wrap">
                <div class="band-track">
                  <div class="band-level" style="height: {pct}%;"></div>
                </div>
                <input
                  type="range"
                  min="-12"
                  max="12"
                  step="1"
                  value={bands[i]}
                  oninput={(e) => onBandInput(i, Number((e.target as HTMLInputElement).value))}
                  aria-label="{lbl} Гц"
                />
              </div>
              <span class="band-hz">{lbl}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>
    {/if}
  </div>
{/if}

<style>
  .eq-backdrop {
    position: fixed;
    inset: 0;
    z-index: 460;
    background: rgba(0, 0, 0, 0.52);
    -webkit-backdrop-filter: blur(10px);
    backdrop-filter: blur(10px);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .eq-modal {
    width: min(680px, 94vw);
    max-height: 90vh;
    overflow-y: auto;
    border-radius: 22px;
    padding: 20px 22px 22px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .eq-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .eq-title {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .eq-icon-badge {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: linear-gradient(135deg, rgba(var(--dw-a), 0.35), rgba(var(--dw-b), 0.35));
    border: 1px solid var(--line, rgba(255, 255, 255, 0.16));
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ink, #fff);
  }

  .eq-title h3 {
    font-size: 16px;
    font-weight: 800;
    letter-spacing: -0.01em;
    color: var(--ink, #fff);
  }

  .eq-title p {
    font-size: 11.5px;
    color: var(--muted, rgba(255, 255, 255, 0.55));
    margin-top: 2px;
  }

  .sec-label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted, rgba(255, 255, 255, 0.5));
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
    border: 1px solid var(--line, rgba(255, 255, 255, 0.1));
    background: var(--glass, rgba(255, 255, 255, 0.05));
    color: var(--ink, rgba(255, 255, 255, 0.76));
    font-size: 12px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: background-color 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }

  .qual-pills button.active {
    background: rgba(var(--dw-b), 0.24);
    border-color: rgba(var(--dw-b), 0.55);
    color: var(--ink, #fff);
  }

  .fx-card,
  .eq-sec {
    background: var(--glass, rgba(255, 255, 255, 0.035));
    border: 1px solid var(--line, rgba(255, 255, 255, 0.08));
    border-radius: 16px;
    padding: 13px 15px;
    display: flex;
    flex-direction: column;
    gap: 11px;
  }

  .eq-sec-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }

  .fx-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .fx-sliders {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }

  .fx-row {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 12px;
    color: var(--ink, rgba(255, 255, 255, 0.8));
  }

  .fx-name {
    white-space: nowrap;
    font-weight: 600;
  }

  .fx-row input[type='range'] {
    flex: 1;
    accent-color: rgb(var(--dw-b));
    cursor: pointer;
  }

  .fx-val {
    min-width: 40px;
    text-align: right;
    font-variant-numeric: tabular-nums;
    font-weight: 700;
    color: rgb(var(--dw-b));
  }

  .eq-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .reset-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border-radius: 9px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.1));
    background: var(--glass, rgba(255, 255, 255, 0.05));
    color: var(--muted, rgba(255, 255, 255, 0.72));
    font-size: 11.5px;
    font-family: inherit;
    cursor: pointer;
  }

  .toggle-pill {
    padding: 5px 14px;
    border-radius: 99px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.14));
    background: var(--glass, rgba(255, 255, 255, 0.08));
    color: var(--muted, rgba(255, 255, 255, 0.72));
    font-size: 12px;
    font-weight: 700;
    font-family: inherit;
    cursor: pointer;
  }

  .toggle-pill.on {
    background: rgb(var(--dw-b));
    border-color: rgb(var(--dw-b));
    color: #fff;
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .preset-btn {
    padding: 5px 11px;
    border-radius: 99px;
    border: 1px solid var(--line, rgba(255, 255, 255, 0.1));
    background: var(--glass, rgba(255, 255, 255, 0.04));
    color: var(--muted, rgba(255, 255, 255, 0.72));
    font-size: 11.5px;
    font-family: inherit;
    cursor: pointer;
  }

  .preset-btn.active {
    background: rgba(var(--dw-a), 0.34);
    border-color: rgba(var(--dw-a), 0.75);
    color: var(--ink, #fff);
  }

  .curve-box {
    height: 76px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--line, rgba(255, 255, 255, 0.07));
    overflow: hidden;
    transition: opacity 0.2s ease;
  }
  .curve-box.disabled {
    opacity: 0.35;
  }
  .curve-box svg {
    width: 100%;
    height: 100%;
    display: block;
  }

  .bands-grid {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 6px;
    padding: 4px 2px 0;
    transition: opacity 0.2s ease;
  }

  .bands-grid.disabled {
    opacity: 0.4;
  }

  .band-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .band-db {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--ink, rgba(255, 255, 255, 0.78));
    font-variant-numeric: tabular-nums;
  }

  .band-slider-wrap {
    position: relative;
    height: 116px;
    width: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .band-track {
    position: absolute;
    width: 6px;
    height: 104px;
    border-radius: 99px;
    background: var(--line, rgba(255, 255, 255, 0.09));
    overflow: hidden;
    display: flex;
    align-items: flex-end;
    pointer-events: none;
  }

  .band-level {
    width: 100%;
    border-radius: 99px;
    background: linear-gradient(to top, rgb(var(--dw-a)), rgb(var(--dw-b)));
    box-shadow: 0 0 12px rgba(var(--dw-b), 0.55);
    transition: height 0.08s ease;
  }

  .band-slider-wrap input[type='range'] {
    position: relative;
    z-index: 2;
    writing-mode: vertical-lr;
    direction: rtl;
    width: 26px;
    height: 110px;
    opacity: 0.01;
    cursor: pointer;
  }

  .band-hz {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--muted, rgba(255, 255, 255, 0.55));
  }

  :global(:root[data-air-theme="light"]) .curve-box,
  :global(:root[data-air-theme="pearl"]) .curve-box {
    background: rgba(15, 23, 42, 0.06);
  }
  :global(:root[data-air-theme="light"]) .band-track,
  :global(:root[data-air-theme="pearl"]) .band-track {
    background: rgba(0, 0, 0, 0.12);
  }

  .tc-modal {
    border: 1px solid rgba(0, 245, 160, 0.25);
  }
  .tc-badge {
    background: linear-gradient(135deg, rgba(0, 245, 160, 0.22), rgba(0, 217, 245, 0.22));
    color: #00f5a0;
  }
  .tc-spec-box {
    position: relative;
    border-radius: 14px;
    background: rgba(6, 10, 14, 0.65);
    border: 1px solid rgba(0, 245, 160, 0.16);
    padding: 8px 10px 4px;
    overflow: hidden;
  }
  .tc-spec-canvas {
    width: 100%;
    height: 84px;
    display: block;
    opacity: 0.72;
  }
  .tc-curve-overlay {
    position: absolute;
    inset: 6px 8px 4px;
    width: calc(100% - 16px);
    height: calc(100% - 10px);
    pointer-events: none;
  }
  .tc-trio {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }
  .tc-knob-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.09);
  }
  .tc-knob-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
  }
  .tc-knob-head span {
    color: rgba(255, 255, 255, 0.68);
    font-weight: 600;
  }
  .tc-knob-head b {
    color: #00f5a0;
    font-variant-numeric: tabular-nums;
  }
  .tc-knob-card input[type='range'] {
    width: 100%;
    accent-color: #00f5a0;
    cursor: pointer;
  }
  .tc-level {
    background: linear-gradient(to top, #00f5a0, #00d9f5);
    box-shadow: 0 0 12px rgba(0, 245, 160, 0.5);
  }
  .tc-cust-chip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .tc-del {
    border: none;
    background: rgba(239, 68, 68, 0.16);
    color: #fca5a5;
    border-radius: 6px;
    padding: 4px;
    cursor: pointer;
    display: inline-flex;
  }
  .tc-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
  .tc-save-row,
  .tc-io {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tc-input {
    padding: 6px 10px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(0, 0, 0, 0.35);
    color: #fff;
    font-size: 12px;
    outline: none;
  }
</style>
