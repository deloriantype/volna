import { invoke } from '@tauri-apps/api/core';
import { player } from './player.svelte';

export interface ExternalDrainWaveBundle {
  css: string;
  script: string;
  schema: { sections?: any[] };
  settings: Record<string, any>;
  path: string;
}

class ExternalDrainWaveState {
  loaded = $state(false);
  path = $state('');
  schema = $state<{ sections?: any[] }>({ sections: [] });
  settings = $state<Record<string, any>>({});
}

export const externalDw = new ExternalDrainWaveState();

const changeListeners = new Set<(s: Record<string, any>) => void>();
let scriptInjected = false;
let attachTapTimer: ReturnType<typeof setTimeout> | null = null;

function buildTrackSnapshot() {
  const t = player.currentTrack;
  if (!t) return null;
  return {
    id: t.id,
    title: t.title,
    artists: t.artists.map((a) => ({ id: a.id, name: a.name })),
    coverUri: t.cover_url ?? '',
    cover_url: t.cover_url ?? '',
    backgroundVideoUri: t.background_video_url ?? '',
    durationMs: t.duration_ms,
    source: t.source,
    albums: t.album ? [{ id: t.album.id, title: t.album.title }] : [],
  };
}

function ensurePulseSyncApi() {
  const w = window as any;
  w.pulsesyncApi = {
    getCurrentTrack() {
      return buildTrackSnapshot();
    },
    getState() {
      const tr = buildTrackSnapshot();
      return {
        playerState: {
          track: tr,
          isPlaying: player.isPlaying,
          progress: {
            position: player.telemetry.position_sec,
            duration: player.telemetry.duration_sec || (tr ? tr.durationMs / 1000 : 0),
          },
        },
      };
    },
    isPlaying() {
      return player.isPlaying;
    },
    getSettings(_name: string) {
      return {
        getCurrent() {
          return externalDw.settings;
        },
        onChange(cb: (s: Record<string, any>) => void) {
          if (typeof cb === 'function') {
            changeListeners.add(cb);
          }
          return () => {
            changeListeners.delete(cb);
          };
        },
      };
    },
  };
}

function attachVirtualRustTap() {
  const w = window as any;
  const dw = w.__drainWave;
  if (!dw || !Array.isArray(dw.taps)) return;
  if (dw.taps.some((t: any) => t?.__volnaRustTap)) return;

  const sampleRate = 48000;
  const fftSize = 2048;
  const binCount = 1024;
  const hzPerBin = sampleRate / fftSize;

  const tap = {
    __volnaRustTap: true,
    ctx: { state: 'running', sampleRate },
    a: {
      fftSize,
      frequencyBinCount: binCount,
      getByteFrequencyData(buf: Uint8Array) {
        if (!player.isPlaying) {
          buf.fill(0);
          return;
        }
        const tel = player.telemetry;
        const spec = tel.spectrum || [];
        const bassByte = Math.min(255, Math.round((tel.bass * 0.8 + tel.beat_impulse * 0.4) * 255));
        const midByte = Math.min(255, Math.round(tel.mid * 255));
        const highByte = Math.min(255, Math.round(tel.high * 255));

        buf.fill(0);
        // Басовые бины (30-190 Гц -> бины 1..8)
        for (let i = 1; i <= 8; i++) {
          const sVal = spec[Math.min(5, i - 1)] ?? tel.bass;
          buf[i] = Math.min(255, Math.max(bassByte, Math.round(sVal * 255)));
        }
        // 32 логарифмические полосы как в DrainWave bandMap (40..14000 Гц)
        for (let b = 0; b < 32; b++) {
          const freq = 40 * Math.pow(14000 / 40, b / 32);
          const bin = Math.max(1, Math.min(binCount - 1, Math.round(freq / hzPerBin)));
          const val = Math.min(255, Math.round((spec[b] ?? 0) * 255));
          buf[bin] = Math.max(buf[bin], val);
          if (bin + 1 < binCount) buf[bin + 1] = Math.max(buf[bin + 1], val);
        }
        // Средние и высокие частоты для energyOf / mid / high
        for (let i = 13; i <= 85; i++) {
          if (buf[i] === 0) buf[i] = midByte;
        }
        for (let i = 170; i <= 512; i += 4) {
          if (buf[i] === 0) buf[i] = highByte;
        }
      },
      disconnect() {},
    },
    buf: new Uint8Array(binCount),
    prevBass: new Uint8Array(24),
  };

  dw.taps.push(tap);
  dw.A.tap = tap;
}

export function isExternalDrainWaveAllowed(): boolean {
  try {
    return localStorage.getItem('volna-external-dw') === '1';
  } catch {
    return false;
  }
}

export function setExternalDrainWaveAllowed(on: boolean) {
  try {
    localStorage.setItem('volna-external-dw', on ? '1' : '0');
  } catch {}
}

export async function initExternalDrainWave(forceReload = false): Promise<boolean> {
  if (!isExternalDrainWaveAllowed()) {
    externalDw.loaded = false;
    return false;
  }
  try {
    const bundle = await invoke<ExternalDrainWaveBundle | null>('load_external_drainwave');
    if (!bundle) {
      externalDw.loaded = false;
      return false;
    }

    externalDw.path = bundle.path;
    externalDw.schema = bundle.schema ?? { sections: [] };
    externalDw.settings = bundle.settings ?? {};
    externalDw.loaded = true;

    ensurePulseSyncApi();

    let styleEl = document.getElementById('volna-external-dw-css') as HTMLStyleElement | null;
    if (!styleEl) {
      styleEl = document.createElement('style');
      styleEl.id = 'volna-external-dw-css';
      document.head.appendChild(styleEl);
    }
    styleEl.textContent = bundle.css;

    if (!scriptInjected) {
      scriptInjected = true;
      const fn = new Function(bundle.script);
      fn();
      attachVirtualRustTap();
      if (attachTapTimer) clearTimeout(attachTapTimer);
      attachTapTimer = setTimeout(() => {
        attachTapTimer = null;
        attachVirtualRustTap();
      }, 350);
    } else if (forceReload) {
      const w = window as any;
      if (w.__drainWave?.apply) {
        w.__drainWave.apply(externalDw.settings);
      }
      for (const cb of changeListeners) {
        try {
          cb(externalDw.settings);
        } catch {}
      }
    }

    return true;
  } catch (e) {
    console.warn('[Volna] Failed to load external DrainWave:', e);
    return false;
  }
}

export async function updateExternalDrainWaveSetting(key: string, val: any) {
  const next = { ...externalDw.settings, [key]: val };
  externalDw.settings = next;

  const w = window as any;
  if (w.__drainWave?.apply) {
    try {
      w.__drainWave.apply(next);
    } catch {}
  }
  for (const cb of changeListeners) {
    try {
      cb(next);
    } catch {}
  }

  try {
    await invoke('save_external_drainwave_settings', { settings: next });
  } catch {}
}

export async function resetExternalDrainWaveSection(items: { id: string; defaultParameter?: any }[]) {
  const next = { ...externalDw.settings };
  for (const item of items) {
    if (item.defaultParameter !== undefined) {
      next[item.id] = item.defaultParameter;
    }
  }
  externalDw.settings = next;

  const w = window as any;
  if (w.__drainWave?.apply) {
    try {
      w.__drainWave.apply(next);
    } catch {}
  }
  for (const cb of changeListeners) {
    try {
      cb(next);
    } catch {}
  }

  try {
    await invoke('save_external_drainwave_settings', { settings: next });
  } catch {}
}

export function toggleExternalStage(): boolean {
  const w = window as any;
  if (externalDw.loaded && externalDw.settings?.enabled !== false && w.__drainWave?.toggleScene) {
    w.__drainWave.toggleScene();
    return true;
  }
  return false;
}

export function toggleExternalZen(): boolean {
  const w = window as any;
  if (externalDw.loaded && externalDw.settings?.enabled !== false && w.__drainWave?.toggleZen) {
    w.__drainWave.toggleZen();
    return true;
  }
  return false;
}
