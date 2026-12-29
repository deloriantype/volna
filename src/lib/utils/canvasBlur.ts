export interface BlurCoverOptions {
  blurPx?: number;
  saturate?: number;
  brightness?: number;
  scale?: number;
}

/**
 * Fast, cross-platform cover blur that avoids `ctx.filter` (which is broken / ignored
 * on macOS WKWebView and some WebKit versions).
 * Performs 3-pass separable box blur (Gaussian approximation) + saturation/brightness
 * adjustment in a single pass on an offscreen-sized canvas (typically 320x180).
 */
export function drawBlurredCover(
  canvas: HTMLCanvasElement,
  img: HTMLImageElement,
  opts: BlurCoverOptions = {}
): void {
  const ctx = canvas.getContext('2d', { alpha: false, willReadFrequently: true });
  if (!ctx) return;

  const w = canvas.width;
  const h = canvas.height;
  if (w <= 0 || h <= 0 || !img.naturalWidth || !img.naturalHeight) return;

  const sc = Math.max(w / img.naturalWidth, h / img.naturalHeight) * (opts.scale ?? 1.12);
  const dw = img.naturalWidth * sc;
  const dh = img.naturalHeight * sc;
  ctx.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh);

  const blurPx = Math.max(0, opts.blurPx ?? 0);
  const sat = opts.saturate ?? 1;
  const bri = opts.brightness ?? 1;

  let imgData: ImageData;
  try {
    imgData = ctx.getImageData(0, 0, w, h);
  } catch {
    // Tainted cross-origin canvas fallback — keep unblurred image without crashing
    return;
  }

  const data = imgData.data;
  const len = w * h;

  if (blurPx >= 0.6) {
    const radius = Math.max(1, Math.min(48, Math.round(blurPx)));
    const tmp = new Uint8ClampedArray(data.length);

    for (let pass = 0; pass < 3; pass++) {
      // Horizontal box blur
      const win = radius * 2 + 1;
      for (let y = 0; y < h; y++) {
        const rowOff = y * w;
        let rSum = 0;
        let gSum = 0;
        let bSum = 0;

        for (let i = -radius; i <= radius; i++) {
          const x = i < 0 ? 0 : i >= w ? w - 1 : i;
          const p = (rowOff + x) * 4;
          rSum += data[p];
          gSum += data[p + 1];
          bSum += data[p + 2];
        }

        for (let x = 0; x < w; x++) {
          const dst = (rowOff + x) * 4;
          tmp[dst] = (rSum / win) | 0;
          tmp[dst + 1] = (gSum / win) | 0;
          tmp[dst + 2] = (bSum / win) | 0;
          tmp[dst + 3] = 255;

          const xOut = x - radius < 0 ? 0 : x - radius;
          const xIn = x + radius + 1 >= w ? w - 1 : x + radius + 1;
          const pOut = (rowOff + xOut) * 4;
          const pIn = (rowOff + xIn) * 4;
          rSum += data[pIn] - data[pOut];
          gSum += data[pIn + 1] - data[pOut + 1];
          bSum += data[pIn + 2] - data[pOut + 2];
        }
      }

      // Vertical box blur
      for (let x = 0; x < w; x++) {
        let rSum = 0;
        let gSum = 0;
        let bSum = 0;

        for (let i = -radius; i <= radius; i++) {
          const y = i < 0 ? 0 : i >= h ? h - 1 : i;
          const p = (y * w + x) * 4;
          rSum += tmp[p];
          gSum += tmp[p + 1];
          bSum += tmp[p + 2];
        }

        for (let y = 0; y < h; y++) {
          const dst = (y * w + x) * 4;
          data[dst] = (rSum / win) | 0;
          data[dst + 1] = (gSum / win) | 0;
          data[dst + 2] = (bSum / win) | 0;
          data[dst + 3] = 255;

          const yOut = y - radius < 0 ? 0 : y - radius;
          const yIn = y + radius + 1 >= h ? h - 1 : y + radius + 1;
          const pOut = (yOut * w + x) * 4;
          const pIn = (yIn * w + x) * 4;
          rSum += tmp[pIn] - tmp[pOut];
          gSum += tmp[pIn + 1] - tmp[pOut + 1];
          bSum += tmp[pIn + 2] - tmp[pOut + 2];
        }
      }
    }
  }

  if (Math.abs(sat - 1) > 0.01 || Math.abs(bri - 1) > 0.01) {
    for (let i = 0; i < len * 4; i += 4) {
      let r = data[i];
      let g = data[i + 1];
      let b = data[i + 2];
      if (Math.abs(sat - 1) > 0.01) {
        const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = lum + (r - lum) * sat;
        g = lum + (g - lum) * sat;
        b = lum + (b - lum) * sat;
      }
      if (Math.abs(bri - 1) > 0.01) {
        r *= bri;
        g *= bri;
        b *= bri;
      }
      data[i] = r < 0 ? 0 : r > 255 ? 255 : r;
      data[i + 1] = g < 0 ? 0 : g > 255 ? 255 : g;
      data[i + 2] = b < 0 ? 0 : b > 255 ? 255 : b;
    }
  }

  ctx.putImageData(imgData, 0, 0);
}
