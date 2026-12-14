import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));

const font = {
  V: ['10001','10001','10001','10001','01010','01010','00100'],
  O: ['01110','10001','10001','10001','10001','10001','01110'],
  L: ['10000','10000','10000','10000','10000','10000','11111'],
  E: ['11111','10000','10000','11110','10000','10000','11111'],
  N: ['10001','11001','11001','10101','10011','10011','10001'],
  A: ['01110','10001','10001','11111','10001','10001','10001'],
  P: ['11110','10001','10001','11110','10000','10000','10000'],
  U: ['10001','10001','10001','10001','10001','10001','01110'],
  S: ['01111','10000','10000','01110','00001','00001','11110'],
  Y: ['10001','10001','01010','00100','00100','00100','00100'],
  C: ['01111','10000','10000','10000','10000','10000','01111'],
};

function makeBmp(filename, width, height, style) {
  const stride = Math.ceil((width * 3) / 4) * 4;
  const pixels = Buffer.alloc(stride * height);
  const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
  const put = (x, y, color) => {
    if (x < 0 || y < 0 || x >= width || y >= height) return;
    const offset = (height - 1 - y) * stride + x * 3;
    pixels[offset] = color[2]; pixels[offset + 1] = color[1]; pixels[offset + 2] = color[0];
  };
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const t = Math.min(1, Math.max(0, x / Math.max(1, width - 1) * 0.68 + y / height * 0.32));
      const col = t < 0.52
        ? mix([18, 15, 31], [46, 34, 76], t / 0.52)
        : mix([46, 34, 76], [16, 29, 48], (t - 0.52) / 0.48);
      const glow = Math.max(0, 1 - Math.hypot((x - width * 0.78) / (width * 0.8), (y - height * 0.48) / (height * 0.6)));
      put(x, y, col.map((v, i) => Math.min(255, v + [13, 17, 29][i] * glow)));
    }
  }

  const waves = [
    { base: 0.62, amp: 0.11, phase: 0.0, color: [150, 103, 255], thickness: 2.0 },
    { base: 0.68, amp: 0.12, phase: 1.2, color: [77, 161, 255], thickness: 1.6 },
    { base: 0.72, amp: 0.09, phase: 2.5, color: [255, 91, 174], thickness: 1.1 },
    { base: 0.57, amp: 0.08, phase: 3.7, color: [197, 149, 255], thickness: 0.8 },
  ];
  for (let waveIndex = 0; waveIndex < waves.length; waveIndex++) {
    const wave = waves[waveIndex];
    const compactBase = [0.79, 0.86, 0.83, 0.92][waveIndex];
    const base = style.compact ? compactBase : wave.base;
    const amplitude = style.compact ? 0.035 : wave.amp;
    for (let x = 0; x < width; x++) {
      const nx = x / width;
      const center = height * (base + amplitude * Math.sin(nx * Math.PI * 2.1 + wave.phase));
      for (let dy = -Math.ceil(wave.thickness); dy <= Math.ceil(wave.thickness); dy++) {
        const falloff = Math.max(0, 1 - Math.abs(dy) / (wave.thickness + 0.75));
        const fade = Math.min(1, nx * 2.4) * Math.min(1, (1 - nx) * 3.2);
        if (falloff && fade) {
          const y = Math.round(center + dy);
          if (y >= 0 && y < height) {
            const offset = (height - 1 - y) * stride + x * 3;
            const under = [pixels[offset + 2], pixels[offset + 1], pixels[offset]];
            const strength = falloff * fade * 0.78;
            put(x, y, mix(under, wave.color, strength));
          }
        }
      }
    }
  }

  const scale = style.fontScale;
  const textWidth = (s, spacing) => s.length * 5 * scale + (s.length - 1) * spacing;
  const drawText = (value, x, y, spacing, color) => {
    for (const letter of value) {
      const glyph = font[letter];
      if (glyph) for (let gy = 0; gy < 7; gy++) for (let gx = 0; gx < 5; gx++) {
        if (glyph[gy][gx] === '1') for (let sy = 0; sy < scale; sy++) for (let sx = 0; sx < scale; sx++) put(x + gx * scale + sx, y + gy * scale + sy, color);
      }
      x += 5 * scale + spacing;
    }
  };
  const title = 'VOLNA';
  const titleWidth = textWidth(title, style.spacing);
  drawText(title, Math.round((width - titleWidth) / 2), style.titleY, style.spacing, [249, 246, 255]);
  const subtitle = 'PULSESYNC';
  const subScale = 1;
  const subWidth = subtitle.length * 5 * subScale + (subtitle.length - 1) * 1;
  drawText(subtitle, Math.round((width - subWidth) / 2), style.subtitleY, 1, [183, 166, 218]);

  const header = Buffer.alloc(54);
  header.write('BM', 0);
  header.writeUInt32LE(54 + pixels.length, 2);
  header.writeUInt32LE(54, 10);
  header.writeUInt32LE(40, 14);
  header.writeInt32LE(width, 18);
  header.writeInt32LE(height, 22);
  header.writeUInt16LE(1, 26);
  header.writeUInt16LE(24, 28);
  header.writeUInt32LE(0, 30);
  header.writeUInt32LE(pixels.length, 34);
  fs.writeFileSync(path.join(root, filename), Buffer.concat([header, pixels]));
}

makeBmp('sidebar.bmp', 164, 314, { fontScale: 3, spacing: 2, titleY: 72, subtitleY: 101 });
makeBmp('header.bmp', 150, 57, { fontScale: 2, spacing: 1, titleY: 5, subtitleY: 22, compact: true });
