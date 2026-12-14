/* DrainWave — аудиовизуализация, удар сабвуфера, рескин Apple Music (macOS), брендинг пападрейн и расширенная сцена */
(function () {
    'use strict';
    if (window.__drainWave) return;

    const ADDON = 'DrainWave';
    const html = document.documentElement;
    const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);

    /* ═════════════ Селекторы Яндекс Музыки ═════════════ */
    const SEL = {
        navbar: '[class*="NavbarDesktop_root"]',
        logoWrapper: '[class*="NavbarDesktop_logoWrapper"]',
        logo: '[class*="NavbarDesktop_logo"]',
        content: '[class*="Content_main"], [class*="Content_root"], [class*="DefaultLayout_content"]',
        playerBar: '[data-test-id="PLAYERBAR_DESKTOP"], [class*="PlayerBarDesktop_root"], [class*="PlayerBar_root"]',
        playerCover: '[class*="PlayerBar"] img[src*="avatars.yandex.net"]',
        fsModal: '[data-test-id="FULLSCREEN_PLAYER_MODAL"]',
        fsPoster: '[data-test-id="FULLSCREEN_PLAYER_POSTER_CONTENT"]',
        fsSide: 'div[class*="FullscreenPlayerDesktopContent_additionalContent"]',
        fsClose: '[data-test-id="FULLSCREEN_PLAYER_CLOSE_BUTTON"]',
        lyricsBtn: '[data-test-id="PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON"]',
        lyricsContent: '[data-test-id="SYNC_LYRICS_CONTENT"]',
        lyricsLine: '[data-test-id="SYNC_LYRICS_LINE"]',
        playQueue: '[data-test-id="PLAY_QUEUE"]',
        vibePage: '[class*="VibePage_root"]',
        vibeArtBox: '[class*="VibeArtistCover_cover"]',
    };

    /* ═════════════ Настройки ═════════════ */
    const DEF = {
        enabled: true,
        // визуализация поверх интерфейса
        vizMode: 1, vizOpacity: 35, vizSize: 100, speakerOutside: true, shockwaves: true, waveStyle: 1,
        // пульсация
        pulseAlgo: 1, quake: true, quakeNavbar: false, quakeAmp: 100, shake: true, coverPulse: true, edgeFlash: true,
        sensitivity: 100, smoothing: 40, lowVolumeBoost: true,
        // цвета
        colorSource: 1, customColor: '#8a63b3', aura: true, playerGlow: true, accentUi: true, logoAccent: true, vibeAnim: 1,
        // Apple Music и интерфейс
        appleMusicFs: true, appleMusicUi: true,
        // фон и стекло
        appBg: true, bgBrightness: 35, bgBlur: 40, bgSaturate: 150, bgTransition: 1, bgPulse: true, parallax: true, parallaxAmt: 100,
        glass: true, glassStyle: 1, glassRefract: false, glassBlur: 18, glassOpacity: 45, transparentPages: true, vibeSwap: false,
        radiusOn: false, radius: 16, borders: 1, bordersMain: true, bordersPlayer: true,
        progressBg: true, progressOpacity: 22,
        // эффекты фона
        noise: 0, pixelate: 0, glitch: 0,
        cover3d: true, cover3dAmt: 12,
        // полноэкранный плеер
        fsBgMode: 1, bgStyle: 2, fsCoverPulse: true, fsLyricsPulse: 1, fsLyricsAnim: 1, fsGlow: 1, mirrorLyrics: false,
        // частицы
        particles: true, particleType: 1, particleBehavior: 3, particleDensity: 50, particleSize: 100, particleSpeed: 100,
        particleOpacity: 80, particleColor: 1, pBlast: true, pUpdraft: false, pRepel: true, pBassSize: true,
        // сцена
        stageEnabled: true, controls: true, stageLayout: 1, stageProgress: true,
        sceneBg: 2, sceneBlur: 0, bgIntensity: 85,
        lyrics: true, extLyrics: true, smartDirector: true, lyricsMode: 1, lyricsLayout: 1, lyricsAnim: 1, lyricsStyle: 1, lyricsSize: 100, lyricsOffset: 100,
        ghostWord: true, autoOpenLyrics: true, countdown: true, introPhrase: true, censorFx: true, backingFx: true, chantFx: 1,
        // управление и производительность
        hotkeys: true, showButton: true, fps: 1, quality: 2, debugHud: false,
    };
    let S = { ...DEF };

    function unwrap(e, fb) {
        if (e && typeof e === 'object' && !Array.isArray(e)) {
            if (typeof e.value !== 'undefined') return e.value;
            if (typeof e.default !== 'undefined') return e.default;
            return fb;
        }
        return typeof e !== 'undefined' ? e : fb;
    }
    function readSettings(raw) {
        const o = {};
        for (const k in DEF) {
            const v = unwrap(raw ? raw[k] : undefined, DEF[k]);
            if (typeof DEF[k] === 'boolean') o[k] = v === true || v === 'true' || v === 1;
            else if (typeof DEF[k] === 'number') { const n = Number(v); o[k] = Number.isFinite(n) ? n : DEF[k]; }
            else o[k] = String(v || DEF[k]);
        }
        return o;
    }
    const prof = () => (S.quality === 3 ? { dpr: 0.6, parts: 0.45, cap: 30 } : S.quality === 2 ? { dpr: 0.85, parts: 0.75, cap: 0 } : { dpr: 1, parts: 1, cap: 0 });

    /* ═════════════ Перехват звука ═════════════ */
    const taps = [];
    const ctxTaps = new WeakMap();
    const mediaEls = [];
    const elState = new WeakMap();
    let ownCtx = null, tapError = '';

    function makeAnalyser(ctx, kind, el) {
        const a = ctx.createAnalyser();
        a.fftSize = 2048; a.smoothingTimeConstant = 0.2; a.minDecibels = -85; a.maxDecibels = -12;
        const tap = { a, ctx, kind, el: el || null, buf: new Uint8Array(a.frequencyBinCount), prevBass: new Uint8Array(64), time: null, bands: null };
        taps.push(tap);
        return tap;
    }
    try {
        const origConnect = AudioNode.prototype.connect;
        AudioNode.prototype.connect = function (dest) {
            const res = origConnect.apply(this, arguments);
            try {
                if (dest instanceof AudioDestinationNode && this.context === dest.context &&
                    !(typeof OfflineAudioContext !== 'undefined' && this.context instanceof OfflineAudioContext)) {
                    let tap = ctxTaps.get(this.context);
                    if (!tap) { tap = makeAnalyser(this.context, 'graph'); ctxTaps.set(this.context, tap); }
                    origConnect.call(this, tap.a);
                }
            } catch (e) { tapError = String(e); }
            return res;
        };
    } catch (e) { tapError = String(e); }

    function noteEl(el) {
        if (el.muted || (el.id && el.id.indexOf('dw') === 0) || mediaEls.indexOf(el) !== -1) return;
        mediaEls.push(el);
        if (mediaEls.length > 6) {
            const dropped = mediaEls.shift();
            if (dropped && elState.get(dropped) === 1) elState.set(dropped, 0);
        }
    }
    try {
        const origPlay = HTMLMediaElement.prototype.play;
        HTMLMediaElement.prototype.play = function () { noteEl(this); return origPlay.apply(this, arguments); };
        for (const prop of ['currentTime', 'paused', 'duration', 'volume', 'buffered']) {
            const d = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, prop);
            if (!d || !d.get || !d.configurable) continue;
            Object.defineProperty(HTMLMediaElement.prototype, prop, {
                configurable: true, enumerable: d.enumerable, set: d.set,
                get() { if (!elState.has(this)) { elState.set(this, 0); noteEl(this); } return d.get.call(this); },
            });
        }
    } catch (e) { tapError = String(e); }

    function tapElement(el) {
        if (elState.get(el) === 1) return;
        elState.set(el, 1);
        try {
            const stream = el.captureStream ? el.captureStream() : null;
            if (!stream) return;
            if (!ownCtx) ownCtx = new (window.AudioContext || window.webkitAudioContext)({ latencyHint: 'playback' });
            const tap = makeAnalyser(ownCtx, 'element', el);
            let src = null;
            const hook = () => {
                if (!stream.getAudioTracks().length) return;
                try { if (src) src.disconnect(); } catch (e) { /* уже отключён */ }
                src = ownCtx.createMediaStreamSource(stream);
                src.connect(tap.a);
            };
            hook();
            stream.addEventListener('addtrack', hook);
        } catch (e) { if (!/cross-origin/i.test(String(e))) tapError = String(e); }
    }
    function scanElements() {
        document.querySelectorAll('audio,video').forEach(noteEl);
        for (let i = mediaEls.length - 1; i >= 0; i--) {
            if (!mediaEls[i].isConnected && mediaEls[i].paused) mediaEls.splice(i, 1);
        }
        for (const el of mediaEls) if (!el.paused && !el.muted && elState.get(el) !== 1) tapElement(el);
        if (ownCtx && ownCtx.state === 'suspended') ownCtx.resume().catch(() => {});
    }
    function playingEl() { for (const m of mediaEls) if (!m.paused && m.duration > 0 && Number.isFinite(m.duration)) return m; return null; }

    /* ═════════════ Анализ и 4 алгоритма пульсации ═════════════ */
    const NB = 48;
    const A = {
        tap: null, silent: 9, bass: 0, slow: 0, peak: 0.12, kick: 0, mid: 0, high: 0, pulse: 0, energy: 0, epeak: 0.1, onset: 0, fpeak: 0.05,
        lastKick: 0, kicks: 0, fluxHist: new Float32Array(48), fluxI: 0, fluxPrev: 0, fluxPrev2: 0, bands: new Float32Array(NB), prev: new Float32Array(NB), hasSignal: false,
    };
    function bandMap(tap) {
        if (tap.bands) return tap.bands;
        const hz = tap.ctx.sampleRate / tap.a.fftSize, n = tap.a.frequencyBinCount, m = [], f = [];
        for (let i = 0; i <= NB; i++) {
            const exact = clamp((40 * Math.pow(14000 / 40, i / NB)) / hz, 1, n - 1);
            f.push(exact);
            m.push(Math.round(exact));
        }
        tap.bands = {
            m, f,
            b0: Math.max(1, Math.round(35 / hz)), b1: Math.max(3, Math.round(150 / hz)),
            k0: Math.max(1, Math.round(30 / hz)), k1: Math.max(4, Math.round(190 / hz)),
            m0: Math.round(300 / hz), m1: Math.round(2000 / hz),
            h0: Math.round(4000 / hz), h1: Math.min(n - 1, Math.round(12000 / hz)),
        };
        return tap.bands;
    }
    const avg = (buf, a, b) => { let s = 0; for (let i = a; i <= b; i++) s += buf[i]; return s / ((b - a + 1) * 255); };
    function energyOf(tap) {
        if (tap.ctx.state === 'closed') return -1;
        if (tap.el && !tap.el.isConnected && tap.el.paused && mediaEls.indexOf(tap.el) === -1) return -1;
        tap.a.getByteFrequencyData(tap.buf);
        let s = 0; for (let i = 1; i < 96; i++) s += tap.buf[i];
        return s;
    }
    function analyse(dt, now) {
        let e = A.tap ? energyOf(A.tap) : 0;
        if (e < 0) A.tap = null;
        if (e <= 0) {
            A.silent += dt;
            if (A.silent > 0.5 || !A.tap) {
                for (let i = taps.length - 1; i >= 0; i--) {
                    const t = taps[i]; if (t === A.tap) continue;
                    const te = energyOf(t);
                    if (te < 0) { try { t.a.disconnect(); } catch (err) {} taps.splice(i, 1); continue; }
                    if (te > e) { e = te; A.tap = t; }
                }
            }
        }
        const f = dt * 60;
        A.kick *= Math.exp(-dt / 0.14);
        A.onset *= Math.exp(-dt / 0.12);
        if (e <= 0 || !A.tap) {
            A.hasSignal = false;
            const k = Math.pow(0.85, f);
            A.bass *= k; A.mid *= k; A.high *= k; A.energy *= k;
            for (let i = 0; i < NB; i++) A.bands[i] *= k;
            computePulse();
            return;
        }
        A.silent = 0; A.hasSignal = true;
        const buf = A.tap.buf, B = bandMap(A.tap), sens = S.sensitivity / 100;
        const raw = avg(buf, B.b0, B.b1);
        let n;
        if (S.lowVolumeBoost) {
            A.peak = Math.max(A.peak * Math.pow(0.9997, f), raw, 0.12);
            n = clamp((raw / A.peak) * (0.6 + 0.4 * sens), 0, 1);
        } else n = clamp(raw * 1.25 * sens, 0, 1);
        n *= n;
        A.slow += (n - A.slow) * Math.min(1, dt * 2.5);

        let fx = 0;
        const pb = A.tap.prevBass, k1 = Math.min(B.k1, B.k0 + pb.length - 1);
        for (let i = B.k0; i <= k1; i++) { const d = buf[i] - pb[i - B.k0]; if (d > 0) fx += d; pb[i - B.k0] = buf[i]; }
        fx /= (k1 - B.k0 + 1) * 255;
        const H = A.fluxHist; let mean = 0; for (let i = 0; i < H.length; i++) mean += H[i]; mean /= H.length;
        let sd = 0; for (let i = 0; i < H.length; i++) sd += (H[i] - mean) * (H[i] - mean); sd = Math.sqrt(sd / H.length);
        const thr = mean + sd * (1.5 / sens) + 0.006;
        if (A.fluxPrev > thr && A.fluxPrev >= fx && A.fluxPrev >= A.fluxPrev2 && raw > 0.05 && now - A.lastKick > 0.11) {
            const k = clamp(0.45 + (A.fluxPrev - thr) / (sd * 3 + 0.02) * 0.55, 0.45, 1);
            A.kick = Math.max(A.kick, k); A.lastKick = now; A.kicks++;
            onKick(k);
        }
        H[A.fluxI] = fx; A.fluxI = (A.fluxI + 1) % H.length;
        A.fluxPrev2 = A.fluxPrev; A.fluxPrev = fx;

        const rel = 0.6 + 0.37 * clamp(S.smoothing, 0, 90) / 90;
        A.bass = n > A.bass ? A.bass + (n - A.bass) * (1 - Math.pow(0.25, f)) : n + (A.bass - n) * Math.pow(rel, f);
        A.mid += (avg(buf, B.m0, B.m1) - A.mid) * Math.min(1, dt * 14);
        A.high += (avg(buf, B.h0, B.h1) - A.high) * Math.min(1, dt * 14);

        let sum = 0, fl = 0;
        const maxBin = buf.length - 1;
        for (let i = 0; i < NB; i++) {
            let v;
            const lo = B.m[i], hi = Math.max(lo, B.m[i + 1] - 1);
            if (lo === hi) {
                const pos = B.f[i], i0 = pos | 0, frac = pos - i0;
                const v0 = buf[i0], v1 = buf[Math.min(maxBin, i0 + 1)];
                v = ((v0 + (v1 - v0) * frac) / 255) * (0.75 + i / NB * 0.9);
            } else {
                v = avg(buf, lo, hi) * (0.75 + i / NB * 0.9);
            }
            sum += v; const d = v - A.prev[i]; if (d > 0) fl += d; A.prev[i] = v;
            A.bands[i] = v > A.bands[i] ? v : A.bands[i] + (v - A.bands[i]) * Math.min(1, dt * 9);
        }
        const en = sum / NB;
        A.epeak = Math.max(A.epeak * Math.pow(0.9995, f), en, 0.05);
        const en2 = clamp(S.lowVolumeBoost ? en / A.epeak : en * 2.2 * sens, 0, 1);
        A.energy += (en2 * en2 - A.energy) * Math.min(1, dt * (3 + (90 - S.smoothing) / 10));
        A.fpeak = Math.max(A.fpeak * Math.pow(0.999, f), fl, 0.05);
        const on = clamp((fl / A.fpeak) * sens, 0, 1);
        if (on > 0.5) A.onset = Math.max(A.onset, on);
        computePulse();
    }
    function computePulse() {
        const p = S.pulseAlgo === 2 ? A.kick : S.pulseAlgo === 3 ? A.energy : S.pulseAlgo === 4 ? A.onset * 0.85 + A.bass * 0.15 : A.bass * 0.55 + A.kick * 0.65;
        A.pulse = Math.min(1, p);
    }

    /* ═════════════ Цвета и хеш трека ═════════════ */
    const P = { a: [138, 99, 179], b: [80, 160, 255], c: [255, 90, 160], base: [10, 8, 18], bDark: [8, 14, 28], cDark: [36, 12, 32], img: null, circleImg: null, url: '', key: '', title: '', artist: '', pix: null };
    function bakeCircleCover(img) {
        const cv = document.createElement('canvas'); cv.width = cv.height = 256;
        const g = cv.getContext('2d');
        g.beginPath(); g.arc(128, 128, 128, 0, 6.2832); g.clip();
        g.drawImage(img, 0, 0, 256, 256);
        return cv;
    }
    function hsl2rgb(h, s, l) {
        h = ((h % 1) + 1) % 1;
        const k = (n) => (n + h * 12) % 12, a = s * Math.min(l, 1 - l);
        const f = (n) => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1))));
        return [f(0), f(8), f(4)];
    }
    function hexRgb(hex) {
        const m = /^#?([0-9a-f]{6})/i.exec(hex || ''); if (!m) return [138, 99, 179];
        const n = parseInt(m[1], 16); return [n >> 16, (n >> 8) & 255, n & 255];
    }
    function rgbHue(r, g, b) {
        const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
        if (!d) return [0, 0, mx / 255];
        let h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
        h /= 6; if (h < 0) h += 1;
        return [h, d / mx, mx / 255];
    }
    const rgba = (c, a) => 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + (a < 0 ? 0 : a > 1 ? 1 : a).toFixed(3) + ')';
    function setPalette(a, b, rnd) {
        P.a = a; P.b = b;
        const [h, s] = rgbHue(a[0], a[1], a[2]);
        const shift = rnd ? (rnd() < 0.5 ? 0.33 : -0.28) : 0.33;
        P.c = hsl2rgb(h + shift, Math.max(0.6, s), 0.62);
        P.base = hsl2rgb(h, 0.45, 0.045);
        P.bDark = hsl2rgb(rgbHue(b[0], b[1], b[2])[0], 0.5, 0.06);
        P.cDark = hsl2rgb(rgbHue(P.c[0], P.c[1], P.c[2])[0], 0.6, 0.22);
        html.style.setProperty('--dw-a', a.join(','));
        html.style.setProperty('--dw-b', b.join(','));
        html.style.setProperty('--dw-c', P.c.join(','));
        const vh = S.vibeAnim === 3 ? rgbHue(b[0], b[1], b[2])[0] : h;
        html.style.setProperty('--dw-vibe-hue', Math.round(vh * 360 - 38) + 'deg');
        PT.spriteKey = '';
    }
    function paletteFromImage(img) {
        const c = document.createElement('canvas'); c.width = c.height = 48;
        const x = c.getContext('2d', { willReadFrequently: true });
        x.drawImage(img, 0, 0, 48, 48);
        const d = x.getImageData(0, 0, 48, 48).data, HB = 18, w = new Float32Array(HB), hs = new Float32Array(HB);
        P.pix = [];
        for (let y = 2; y < 48; y += 5) for (let xx = 2; xx < 48; xx += 5) { const i = (y * 48 + xx) * 4; P.pix.push('rgb(' + d[i] + ',' + d[i + 1] + ',' + d[i + 2] + ')'); }
        for (let i = 0; i < d.length; i += 4) {
            const [h, s, v] = rgbHue(d[i], d[i + 1], d[i + 2]);
            if (s < 0.18 || v < 0.15) continue;
            const bi = Math.min(HB - 1, (h * HB) | 0), wt = s * s * v;
            w[bi] += wt; hs[bi] += h * wt;
        }
        let i1 = -1, i2 = -1;
        for (let i = 0; i < HB; i++) if (i1 < 0 || w[i] > w[i1]) i1 = i;
        if (i1 < 0 || w[i1] < 2) return null;
        for (let i = 0; i < HB; i++) {
            const dist = Math.min(Math.abs(i - i1), HB - Math.abs(i - i1));
            if (dist >= 3 && w[i] > w[i1] * 0.12 && (i2 < 0 || w[i] > w[i2])) i2 = i;
        }
        const h1 = hs[i1] / w[i1], h2 = i2 >= 0 ? hs[i2] / w[i2] : (h1 + 0.12) % 1;
        return [hsl2rgb(h1, 0.85, 0.6), hsl2rgb(h2, 0.85, 0.62)];
    }
    function applyCustomColor() {
        const a = hexRgb(S.customColor), [h] = rgbHue(a[0], a[1], a[2]);
        setPalette(a, hsl2rgb((h + 0.12) % 1, 0.8, 0.62));
    }
    function curTrack() { try { return window.pulsesyncApi && window.pulsesyncApi.getCurrentTrack ? window.pulsesyncApi.getCurrentTrack() : null; } catch (e) { return null; } }
    function coverUrlOf(track) {
        let u = track && (track.coverUri || track.ogImage || (track.albums && track.albums[0] && track.albums[0].coverUri));
        if (!u) {
            const im = document.querySelector(SEL.playerCover);
            return im ? im.src.replace(/\/\d+x\d+$/, '/800x800') : '';
        }
        u = String(u).replace(/%%/g, '800x800');
        return /^https?:/.test(u) ? u : 'https://' + u.replace(/^\/\//, '');
    }
    const bigSrc = (u) => String(u || '').replace(/\/\d+x\d+(?=$|\?)/, '/1000x1000');

    function checkTrack() {
        const t = curTrack();
        const url = coverUrlOf(t);
        if (t) {
            P.title = t.title || '';
            P.artist = (t.artists || []).map((x) => x.name).filter(Boolean).join(', ');
            if (ui.title) {
                ui.tTitle.textContent = P.title; ui.tArtist.textContent = P.artist;
                ui.zT.textContent = P.title; ui.zA.textContent = P.artist;
            }
        }
        if (!url || url === P.key) return;
        P.key = url;
        const img = new Image(); img.crossOrigin = 'anonymous';
        img.onload = () => {
            if (P.key !== url) return;
            P.img = img; P.circleImg = bakeCircleCover(img); P.url = url;
            paintBackdrop(img);
            ui.zImg.src = url;
            if (S.colorSource === 1) { try { const p = paletteFromImage(img); if (p) setPalette(p[0], p[1]); else applyCustomColor(); } catch (e) { applyCustomColor(); } }
            appBgNewCover(img);
            if (fsBg.cv) fsBg.track = '';
            if (S.enabled && S.vibeSwap && !scene) vibeSwap();
        };
        img.src = url;
    }

    /* ═════════════ DOM-слои ═════════════ */
    const ui = {};
    function mk(tag, id, parent, cls) {
        const e = document.createElement(tag);
        if (id) e.id = id;
        if (cls) e.className = cls;
        if (parent) parent.appendChild(e);
        return e;
    }
    const ICON = {
        prev: '<svg viewBox="0 0 24 24"><path d="M6 5h2v14H6zM20 5v14L9 12z" fill="currentColor"/></svg>',
        next: '<svg viewBox="0 0 24 24"><path d="M16 5h2v14h-2zM4 5v14l11-7z" fill="currentColor"/></svg>',
        play: '<svg viewBox="0 0 24 24"><path d="M7 4v16l13-8z" fill="currentColor"/></svg>',
        pause: '<svg viewBox="0 0 24 24"><path d="M6 4h4.5v16H6zM13.5 4H18v16h-4.5z" fill="currentColor"/></svg>',
        like: '<svg viewBox="0 0 24 24"><path d="M12 20.5s-7.5-4.6-9.3-9.2C1.4 8 3.4 4.5 7 4.5c2.1 0 3.6 1.2 5 3 1.4-1.8 2.9-3 5-3 3.6 0 5.6 3.5 4.3 6.8-1.8 4.6-9.3 9.2-9.3 9.2z" fill="none" stroke="currentColor" stroke-width="1.8"/></svg>',
    };

    function buildUi() {
        ui.app = mk('div', 'dw-appbg');
        ui.appMove = mk('div', null, ui.app, 'dw-appbg-move');
        ui.bgl = [mk('canvas', null, ui.appMove, 'dw-bgl'), mk('canvas', null, ui.appMove, 'dw-bgl')];
        ui.glitch = mk('canvas', null, ui.appMove, 'dw-bgl dw-glitch');
        ui.noise = mk('div', null, ui.app, 'dw-noise');
        html.insertBefore(ui.app, html.firstChild);

        ui.aura = mk('div', 'dw-aura', html);
        ui.prog = mk('div', 'dw-prog', html); ui.progFill = mk('div', null, ui.prog, 'dw-prog-fill');
        ui.zen = mk('div', 'dw-zen', html); ui.zImg = mk('img', null, ui.zen); ui.zT = mk('b', null, ui.zen); ui.zA = mk('span', null, ui.zen);
        ui.zImg.alt = ''; ui.zImg.addEventListener('click', () => toggleZen(false));

        // Сцена (общий стек z-index)
        ui.back = mk('div', 'dw-backdrop', html); ui.backImg = mk('canvas', 'dw-backdrop-img', ui.back);
        ui.vid = mk('video', 'dws-video', html); ui.vid.muted = true; ui.vid.loop = true; ui.vid.playsInline = true; ui.vid.autoplay = true;
        ui.vid.addEventListener('playing', () => html.classList.add('dws-vid-ok'));
        ui.vid.addEventListener('error', () => { html.classList.remove('dws-vid-ok'); VID.state = 'видео не загрузилось — показываю обложку'; });

        ui.lyr = mk('div', 'dws-lyrics', html); ui.ghost = mk('div', 'dws-ghost', ui.lyr);
        ui.kPrev = mk('div', null, ui.lyr, 'dws-k-ctx dws-k-prev');
        ui.kNext = mk('div', null, ui.lyr, 'dws-k-ctx dws-k-next');
        ui.parts = mk('canvas', 'dw-parts', html); ui.pg = ui.parts.getContext('2d');
        ui.canvas = mk('canvas', 'dw-canvas', html); ui.g = ui.canvas.getContext('2d');
        ui.edge = mk('div', 'dw-edge', html);
        ui.fx = mk('div', 'dws-fx', html);

        // Интерактивный прогресс-бар сцены (перемотка кликом и драгом)
        ui.sProg = mk('div', 'dws-prog', html);
        ui.sProgCur = mk('span', null, ui.sProg); ui.sProgCur.textContent = '0:00';
        const hit = mk('div', null, ui.sProg, 'dws-prog-hit');
        const trk = mk('div', null, hit, 'dws-prog-trk');
        ui.sProgBar = mk('div', null, trk, 'dws-prog-bar');
        ui.sProgDur = mk('span', null, ui.sProg); ui.sProgDur.textContent = '0:00';
        let seeking = false;
        const doSeek = (e) => {
            const r = trk.getBoundingClientRect();
            if (!r.width) return;
            const frac = clamp((e.clientX - r.left) / r.width, 0, 1);
            seekTrack(frac);
        };
        hit.addEventListener('pointerdown', (e) => { e.stopPropagation(); seeking = true; hit.setPointerCapture(e.pointerId); doSeek(e); });
        hit.addEventListener('pointermove', (e) => { if (seeking) { e.stopPropagation(); doSeek(e); } });
        hit.addEventListener('pointerup', (e) => { if (seeking) { e.stopPropagation(); seeking = false; } });
        hit.addEventListener('dblclick', (e) => e.stopPropagation());

        ui.title = mk('div', 'dw-title', html); ui.tTitle = mk('b', 'dw-t1', ui.title); ui.tArtist = mk('span', 'dw-t2', ui.title);

        // Кнопки на обложке в сцене
        ui.ctl = mk('div', 'dws-ctl', html);
        const panel = mk('div', null, ui.ctl, 'dws-panel');
        const cbtn = (k, ic) => {
            const b = mk('button', null, null, 'dws-b dws-' + k); b.innerHTML = ic;
            b.title = { prev: 'Предыдущий (←)', next: 'Следующий (→)', play: 'Пауза / играть (пробел)', like: 'Нравится' }[k];
            b.addEventListener('click', (e) => { e.stopPropagation(); act[k](); setTimeout(updateControls, 150); });
            b.addEventListener('dblclick', (e) => e.stopPropagation());
            return b;
        };
        const row = mk('div', null, panel, 'dws-row');
        row.append(cbtn('prev', ICON.prev), (ui.bPlay = cbtn('play', ICON.play)), cbtn('next', ICON.next));
        ui.bLike = cbtn('like', ICON.like);
        panel.append(row, ui.bLike);
        ui.ctl.addEventListener('dblclick', (e) => e.stopPropagation());

        ui.btn = mk('button', 'dw-btn', html); ui.btn.title = 'DrainWave: сцена (Ctrl+Shift+B)';
        ui.btn.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18"><circle cx="12" cy="12" r="9.5" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="12" r="5.2" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="12" r="1.8" fill="currentColor"/></svg>';
        ui.btn.addEventListener('click', () => toggleScene());
        ui.back.addEventListener('dblclick', () => toggleScene(false));

        ui.hud = mk('pre', 'dw-hud', html);
        ui.shud = mk('pre', 'dws-hud', html);
        ui.toast = mk('div', 'dw-toast', html);

        window.addEventListener('resize', () => { resize(); syncFsBg(); });
        window.addEventListener('keydown', onKey, true);
        document.addEventListener('pointermove', onPointer, { passive: true, capture: true });
        document.addEventListener('pointerleave', () => { mouse.x = mouse.y = -1e4; }, { passive: true });
        document.addEventListener('visibilitychange', () => { if (!document.hidden && S.enabled && !raf) { last = 0; raf = requestAnimationFrame(frame); } });
        resize();
    }

    let W = 0, H = 0, DPR = 1, scene = false, zen = false;
    function resize() {
        DPR = Math.min(window.devicePixelRatio || 1, 1.5) * prof().dpr;
        W = window.innerWidth; H = window.innerHeight;
        ui.canvas.width = ui.parts.width = Math.round(W * DPR); ui.canvas.height = ui.parts.height = Math.round(H * DPR);
        PT.w = W; PT.h = H;
        if (P.img) { appBgNewCover(P.img, true); paintBackdrop(P.img); }
        placeControls();
    }
    function toggleScene(on) {
        const next = typeof on === 'boolean' ? on : !scene;
        if (next === scene) return;
        scene = next;
        if (scene && zen) toggleZen(false);
        html.classList.toggle('dw-scene', scene);
        resetDom(); PT.reset = true;
        checkStage();
    }
    function toggleZen(on) {
        zen = typeof on === 'boolean' ? on : !zen;
        html.classList.toggle('dw-zen-on', zen);
        if (zen) toast('Zen: Ctrl+Shift+Z или Esc — выйти', 2500);
    }
    function findBtn(id) {
        const sel = '[data-test-id="' + id + '"]';
        const root = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"]') || document.querySelector('[data-test-id="PLAYER_BAR"]');
        return (root && root.querySelector(sel)) || document.querySelector(SEL.fsModal + ' ' + sel) || null;
    }
    function press(id) { const b = findBtn(id); if (b && !b.disabled) { b.click(); return true; } return false; }
    const act = {
        prev: () => press('PREVIOUS_TRACK_BUTTON'),
        next: () => press('NEXT_TRACK_BUTTON'),
        play: () => press('PAUSE_BUTTON') || press('PLAY_BUTTON'),
        like: () => press('LIKE_BUTTON'),
    };
    function onKey(e) {
        if (!S.enabled) return;
        const tg = e.target; if (tg && (tg.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(tg.tagName))) return;
        if (inStage && S.controls && !e.ctrlKey && !e.altKey && !e.metaKey) {
            const k = e.code === 'ArrowRight' ? 'next' : e.code === 'ArrowLeft' ? 'prev' : e.code === 'Space' ? 'play' : '';
            if (k) { e.preventDefault(); e.stopPropagation(); act[k](); setTimeout(updateControls, 150); return; }
        }
        if (e.ctrlKey && e.shiftKey && !e.altKey) {
            const k = e.code;
            if (k === 'KeyB') { e.preventDefault(); toggleScene(); return; }
            if (!S.hotkeys) return;
            if (k === 'KeyZ') { e.preventDefault(); if (!scene) toggleZen(); }
            else if (k === 'ArrowRight') { e.preventDefault(); press('NEXT_TRACK_BUTTON'); }
            else if (k === 'ArrowLeft') { e.preventDefault(); press('PREVIOUS_TRACK_BUTTON'); }
        } else if (e.key === 'Escape') { if (scene) toggleScene(false); else if (zen) toggleZen(false); }
    }
    let toastT = 0;
    function toast(msg, ms) {
        ui.toast.textContent = msg; ui.toast.classList.add('show');
        clearTimeout(toastT); toastT = setTimeout(() => ui.toast.classList.remove('show'), ms || 7000);
    }

    /* ═════════════ Фон обложки за интерфейсом (высокое разрешение) ═════════════ */
    let bgFront = 0, bgSnap = null;
    function bgFilterStr(scale) {
        const blur = S.pixelate > 0 ? 0 : S.bgBlur / scale;
        return 'blur(' + blur.toFixed(1) + 'px) saturate(' + S.bgSaturate / 100 + ') brightness(' + (S.bgBrightness / 100).toFixed(2) + ')';
    }
    function renderCover(cv, img) {
        const pix = S.pixelate > 0;
        const targetW = S.bgBlur < 15 ? Math.min(1280, Math.round((W || 1600) * 0.75)) : S.bgBlur < 35 ? 640 : 384;
        const w = pix ? Math.max(6, Math.round(70 - S.pixelate * 1.6)) : targetW;
        const h = Math.max(4, Math.round(w * (H || 9) / (W || 16)));
        cv.width = w; cv.height = h;
        cv.classList.toggle('px', pix);
        const g = cv.getContext('2d');
        const sc = Math.max(w / img.width, h / img.height) * (pix ? 1 : 1.12);
        const dw = img.width * sc, dh = img.height * sc;
        g.filter = bgFilterStr((W || 1600) / w);
        g.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh);
        g.filter = 'none';
        bgSnap = cv;
    }
    function appBgNewCover(img, instant) {
        if (!ui.bgl) return;
        if (instant) { renderCover(ui.bgl[bgFront], img); return; }
        const next = 1 - bgFront, nc = ui.bgl[next], oc = ui.bgl[bgFront];
        renderCover(nc, img);
        const mode = ['fade', 'slide', 'zoom'][clamp(S.bgTransition, 1, 3) - 1];
        nc.className = 'dw-bgl enter-' + mode + (nc.classList.contains('px') ? ' px' : '');
        oc.className = 'dw-bgl front' + (oc.classList.contains('px') ? ' px' : '');
        void nc.offsetWidth;
        nc.classList.add('front'); nc.classList.remove('enter-' + mode);
        oc.classList.remove('front'); oc.classList.add('leave-' + mode);
        bgFront = next;
    }
    let glitchT = 0;
    function clearGlitch() {
        if (ui.glitch && ui.glitch.dataset.on) {
            ui.glitch.getContext('2d').clearRect(0, 0, ui.glitch.width, ui.glitch.height);
            delete ui.glitch.dataset.on;
        }
    }
    function drawGlitch(dt) {
        if (glitchT <= 0 || !bgSnap) { clearGlitch(); return; }
        const g = ui.glitch.getContext('2d');
        glitchT -= dt;
        const w = bgSnap.width, h = bgSnap.height;
        if (ui.glitch.width !== w || ui.glitch.height !== h) { ui.glitch.width = w; ui.glitch.height = h; }
        ui.glitch.dataset.on = '1';
        g.clearRect(0, 0, w, h);
        const amt = S.glitch / 100, slices = 3 + ((Math.random() * 6 * amt) | 0);
        for (let i = 0; i < slices; i++) {
            const y = (Math.random() * h) | 0, sh = Math.max(1, (Math.random() * h * 0.12) | 0), dx = (Math.random() - 0.5) * w * 0.18 * amt;
            g.globalAlpha = 0.9; g.drawImage(bgSnap, 0, y, w, sh, dx, y, w, sh);
        }
        g.globalCompositeOperation = 'lighter'; g.globalAlpha = 0.35 * amt;
        g.fillStyle = 'rgba(255,0,60,1)'; g.fillRect((Math.random() * 6 - 3) | 0, (Math.random() * h) | 0, w, Math.max(1, h * 0.04));
        g.fillStyle = 'rgba(0,220,255,1)'; g.fillRect((Math.random() * 6 - 3) | 0, (Math.random() * h) | 0, w, Math.max(1, h * 0.03));
        g.globalCompositeOperation = 'source-over'; g.globalAlpha = 1;
    }
    const mouse = { x: -1e4, y: -1e4, moved: false, target: null };
    let parX = 0, parY = 0, lastBgT = '';
    function updateAppBg(dt) {
        if (!S.appBg || scene || fsOpen) return;
        let tx = 0, ty = 0;
        if (S.parallax && mouse.x > -1e3) { tx = -(mouse.x / W - 0.5) * 2.4 * S.parallaxAmt / 100; ty = -(mouse.y / H - 0.5) * 2.4 * S.parallaxAmt / 100; }
        parX += (tx - parX) * Math.min(1, dt * 4); parY += (ty - parY) * Math.min(1, dt * 4);
        const sc = 1.07 + (S.bgPulse ? A.pulse * 0.045 * (S.quakeAmp / 100) : 0);
        const t = 'translate3d(' + parX.toFixed(2) + '%,' + parY.toFixed(2) + '%,0) scale(' + sc.toFixed(4) + ')';
        if (t !== lastBgT) { lastBgT = t; ui.appMove.style.transform = t; }
        if (S.glitch > 0) drawGlitch(dt);
    }
    function paintBackdrop(img) {
        if (!img) return;
        try {
            const cv = ui.backImg;
            const w = S.sceneBlur < 12 ? Math.min(1280, Math.round((W || 1600) * 0.75)) : 512;
            const h = Math.max(64, Math.round(w * (H || 9) / (W || 16)));
            if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
            const g = cv.getContext('2d'), scale = (W || 1600) * 1.2 / w;
            const blur = S.sceneBlur;
            const sc = Math.max(w / img.width, h / img.height) * 1.08, dw = img.width * sc, dh = img.height * sc;
            g.filter = 'blur(' + (blur / scale).toFixed(2) + 'px) saturate(1.4) brightness(0.55)';
            g.clearRect(0, 0, w, h); g.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh);
            g.filter = 'none';
        } catch (e) { /* без фона */ }
    }

    /* ═════════════ 3D-наклон обложек ═════════════ */
    let tiltEl = null;
    function onPointer(e) { mouse.x = e.clientX; mouse.y = e.clientY; mouse.moved = true; mouse.target = e.target; }
    function findCover(t) {
        for (let i = 0; t && i < 6; i++, t = t.parentElement) {
            if (t === html || t === document.body || (t.id && t.id.indexOf('dw') === 0)) return null;
            const c = typeof t.className === 'string' ? t.className : '';
            if (/cover/i.test(c) && !/button|overlay/i.test(c)) {
                const r = t.getBoundingClientRect();
                if (r.width >= 80 && r.width <= 720 && Math.abs(r.width - r.height) < r.width * 0.25 && t.querySelector('img')) return { el: t, r };
            }
        }
        return null;
    }
    function untilt() { if (tiltEl) { tiltEl.style.transform = ''; tiltEl.style.transition = ''; tiltEl.style.willChange = ''; tiltEl = null; } }
    function updateTilt() {
        if (!mouse.moved) return;
        mouse.moved = false;
        if (!S.cover3d || scene) { untilt(); return; }
        const hit = findCover(mouse.target);
        if (!hit || hit.el !== tiltEl) untilt();
        if (!hit) return;
        tiltEl = hit.el;
        const r = hit.r, nx = (mouse.x - r.left) / r.width - 0.5, ny = (mouse.y - r.top) / r.height - 0.5;
        const a = S.cover3dAmt;
        tiltEl.style.willChange = 'transform'; tiltEl.style.transition = 'transform .12s ease-out';
        tiltEl.style.transform = 'perspective(700px) rotateX(' + (-ny * a).toFixed(2) + 'deg) rotateY(' + (nx * a).toFixed(2) + 'deg) scale(1.03)';
    }

    /* ═════════════ Полноэкранный плеер (размытая обложка .dw-fs-bg, градиент в CSS) ═════════════ */
    let fsOpen = false, fsModal = null;
    const fsBg = { cv: null, g: null, track: '' };
    function syncFsBg() {
        const want = fsOpen && !scene && S.enabled && S.appleMusicFs && S.fsBgMode >= 2 && fsModal;
        if (!want) {
            if (fsBg.cv) { fsBg.cv.remove(); fsBg.cv = null; fsBg.g = null; fsBg.track = ''; }
            return;
        }
        if (!fsBg.cv) {
            fsBg.cv = document.createElement('canvas');
            fsBg.cv.className = 'dw-fs-bg';
            fsBg.g = fsBg.cv.getContext('2d', { alpha: false });
        }
        if (fsBg.cv.parentElement !== fsModal) fsModal.appendChild(fsBg.cv);
        const tk = currentTrackKey();
        if (P.img) {
            const w = Math.min(1024, Math.round((W || 1600) * 0.65)), h = Math.max(64, Math.round(w * (H || 9) / (W || 16)));
            if (fsBg.cv.width !== w || fsBg.cv.height !== h || fsBg.track !== tk) {
                fsBg.cv.width = w; fsBg.cv.height = h; fsBg.track = tk;
                const sc = Math.max(w / P.img.width, h / P.img.height) * 1.08, dw = P.img.width * sc, dh = P.img.height * sc;
                fsBg.g.filter = 'blur(26px) saturate(1.6) brightness(0.46)';
                fsBg.g.drawImage(P.img, (w - dw) / 2, (h - dh) / 2, dw, dh);
                fsBg.g.filter = 'none';
            }
        }
    }
    function checkFs() {
        const m = S.enabled ? document.querySelector(SEL.fsModal) : null;
        fsModal = m;
        if (!!m !== fsOpen) { fsOpen = !!m; html.classList.toggle('dw-fsopen', fsOpen); }
        syncFsBg();
    }

    /* ═════════════ Прозрачные вкладки (без постоянного MutationObserver!) ═════════════ */
    const cleared = new Set();
    let lastClearHref = '', clearTick = 0;
    const alphaOf = (c) => { const m = /rgba?\(([^)]+)\)/.exec(c || ''); if (!m) return 0; const p = m[1].split(/[ ,/]+/).filter(Boolean); return p.length > 3 ? parseFloat(p[3]) : 1; };
    function clearPageBackgrounds(force) {
        const href = location.href;
        if (!force && href === lastClearHref && (++clearTick % 4 !== 0)) return;
        lastClearHref = href;
        const root = document.querySelector(SEL.content);
        if (!root) return;
        const rw = root.getBoundingClientRect().width || window.innerWidth;
        const toGlass = [], toClear = [];
        let level = [root], depth = 0, checked = 0;
        while (level.length && depth < 6 && checked < 140) {
            const next = [];
            for (const el of level) {
                for (const ch of el.children) {
                    if (ch.id && ch.id.indexOf('dw') === 0) continue;
                    if (ch.matches && ch.matches('[class*="NavbarDesktop_root"]')) continue;
                    const r = ch.getBoundingClientRect();
                    if (r.width < rw * 0.45 || r.height < 36) continue;
                    checked++;
                    if (!cleared.has(ch)) {
                        const cs = getComputedStyle(ch);
                        if (alphaOf(cs.backgroundColor) >= 0.35 && cs.backgroundImage === 'none') {
                            if (cs.position === 'sticky' || cs.position === 'fixed') toGlass.push(ch);
                            else toClear.push(ch);
                        }
                    }
                    next.push(ch);
                }
            }
            level = next; depth++;
        }
        for (const ch of toGlass) { ch.classList.add('dw-glassify'); cleared.add(ch); }
        for (const ch of toClear) { ch.style.setProperty('background-color', 'transparent', 'important'); cleared.add(ch); }
        for (const el of cleared) if (!el.isConnected) cleared.delete(el);
    }
    function restorePageBackgrounds() {
        if (!cleared.size) return;
        for (const el of cleared) { el.style.removeProperty('background-color'); el.classList.remove('dw-glassify'); }
        cleared.clear();
    }

    /* ═════════════ «Моя волна»: чистый обмен src между штатной обложкой и фото артиста (1-в-1 как в ChromaSync) ═════════════ */
    let swapped = [];
    function vibeSwap() {
        const page = document.querySelector(SEL.vibePage);
        if (!page || !P.url) { vibeUnswap(); return; }
        const smallImg = page.querySelector('[class*="AlbumCover_coverContainer"] img, [class*="AlbumCover_root"] img');
        const bigImg = page.querySelector('[class*="VibeArtistCover_root"] img');
        if (!smallImg || !bigImg) { vibeUnswap(); return; }

        const curBig = bigImg.getAttribute('src') || '';
        const curSmall = smallImg.getAttribute('src') || '';
        // Если React обновил src (сменился трек или перерендер) — сохраняем новые родные src/srcset
        if (curBig !== (bigImg.dataset.dwAppliedSrc || '')) {
            bigImg.dataset.dwOrigSrc = curBig || bigImg.currentSrc || '';
            bigImg.dataset.dwOrigSrcset = bigImg.getAttribute('srcset') || '';
        }
        if (curSmall !== (smallImg.dataset.dwAppliedSrc || '')) {
            smallImg.dataset.dwOrigSrc = curSmall || smallImg.currentSrc || '';
            smallImg.dataset.dwOrigSrcset = smallImg.getAttribute('srcset') || '';
        }

        const artOrig = bigImg.dataset.dwOrigSrc;
        const artOrigSet = bigImg.dataset.dwOrigSrcset;
        const covOrig = smallImg.dataset.dwOrigSrc || P.url;
        if (!artOrig || !covOrig) return;

        const targetBig = bigSrc(covOrig);
        const targetSmall = artOrig.replace(/\/\d+x\d+$/, '/400x400');
        smallImg.setAttribute('data-dw-vibe-artist', '1');
        if (curBig === targetBig && curSmall === targetSmall) { swapped = [bigImg, smallImg]; return; }

        bigImg.setAttribute('src', targetBig);
        bigImg.removeAttribute('srcset');
        bigImg.dataset.dwAppliedSrc = targetBig;

        smallImg.setAttribute('src', targetSmall);
        smallImg.removeAttribute('srcset');
        smallImg.dataset.dwAppliedSrc = targetSmall;

        swapped = [bigImg, smallImg];
    }
    function vibeUnswap() {
        if (!swapped.length) return;
        for (const img of swapped) {
            if (!img) continue;
            if (img.dataset.dwOrigSrc) img.setAttribute('src', img.dataset.dwOrigSrc);
            if (img.dataset.dwOrigSrcset) img.setAttribute('srcset', img.dataset.dwOrigSrcset);
            else img.removeAttribute('srcset');
            delete img.dataset.dwOrigSrc;
            delete img.dataset.dwOrigSrcset;
            delete img.dataset.dwAppliedSrc;
            img.removeAttribute('data-dw-vibe-artist');
        }
        swapped = [];
    }

    /* ═════════════ Эффекты на интерфейсе ═════════════ */
    let quakeEls = [];
    function findQuakeTargets() {
        if (S.quakeNavbar) return [document.body];
        const nav = document.querySelector(SEL.navbar);
        let cand = document.querySelector('[class*="Content_main"]') || document.querySelector('[class*="Content_root"]');
        if (!cand) {
            const dl = document.querySelector('[class*="DefaultLayout_content"]');
            if (dl && !(nav && dl.contains(nav))) cand = dl;
        }
        const out = cand && !(nav && cand.contains(nav)) ? [cand] : [];
        const pb = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"]') || document.querySelector('[class*="PlayerBarDesktop_root"]');
        if (pb && !(cand && cand.contains(pb)) && !(nav && nav.contains(pb))) out.push(pb);
        return out;
    }
    function setQuake(t) { for (const el of quakeEls) el.style.transform = t; }
    let covers = [], panels = [], playerRect = null, lastT = '', lastEdge = -1, lastAura = -1, lastProg = -1, lastFp = '', lastCoverS = '', lastZenS = '';

    function scanDom() {
        covers = Array.from(document.querySelectorAll(SEL.playerCover)).slice(0, 3);
        const pb = document.querySelector(SEL.playerBar);
        panels = [];
        if (S.enabled && S.bordersPlayer && pb) panels.push(pb);
        if (S.enabled && S.bordersMain) document.querySelectorAll('[class*="NavbarDesktop_root"],[class*="Content_main"]').forEach((e) => panels.push(e));
        playerRect = pb ? pb.getBoundingClientRect() : null;
        const qt = S.enabled && S.quake && !scene && !fsOpen ? findQuakeTargets() : [];
        if (qt.length !== quakeEls.length || qt.some((e, i) => e !== quakeEls[i])) {
            setQuake(''); quakeEls.forEach((e) => e.classList.remove('dw-qt'));
            quakeEls = qt; quakeEls.forEach((e) => e.classList.add('dw-qt')); lastT = '';
        }
        if (S.enabled && S.transparentPages && S.appBg && !scene) clearPageBackgrounds(); else restorePageBackgrounds();
        if (S.enabled && S.vibeSwap && !scene) vibeSwap(); else vibeUnswap();
        if (S.enabled && S.progressBg && playerRect && playerRect.width > 100 && !scene && !fsOpen) {
            Object.assign(ui.prog.style, { left: playerRect.left + 'px', top: playerRect.top + 'px', width: playerRect.width + 'px', height: playerRect.height + 'px' });
            ui.prog.classList.add('show');
        } else ui.prog.classList.remove('show');
    }
    function resetDom() {
        setQuake(''); document.body.style.transform = ''; lastT = '';
        for (const c of covers) c.style.scale = '';
        lastCoverS = ''; lastZenS = ''; lastFp = '';
        ui.edge.style.opacity = '0'; lastEdge = 0;
    }
    let borderT = 0;
    function applyDom(now, dt) {
        if (fsOpen && !scene) {
            if (fsModal && (S.fsCoverPulse || S.fsLyricsPulse === 2 || (S.appleMusicFs && S.fsBgMode === 1 && S.bgStyle === 4))) {
                const fp = A.pulse.toFixed(2);
                if (fp !== lastFp) { lastFp = fp; fsModal.style.setProperty('--dw-fp', fp); }
            }
            return;
        }
        const amp = S.quakeAmp / 100;
        if (S.quake && !scene && !fsOpen) {
            const z = 1 + A.pulse * 0.016 * amp;
            const k = S.shake ? A.kick * A.kick * amp * 5 : 0;
            const t = k > 0.05 || z > 1.0004
                ? 'translate3d(' + (Math.sin(now * 83) * k).toFixed(1) + 'px,' + (Math.cos(now * 97) * k).toFixed(1) + 'px,0) scale(' + z.toFixed(4) + ')' : '';
            if (t !== lastT) { setQuake(t); lastT = t; }
        }
        if (S.coverPulse && !scene) {
            const s = (1 + A.pulse * 0.07 * amp).toFixed(3);
            if (s !== lastCoverS) { lastCoverS = s; for (const c of covers) c.style.scale = s; }
        }
        const e = S.edgeFlash ? Math.round(clamp(A.kick * 0.75 + A.bass * 0.12, 0, 1) * 50) / 50 : 0;
        if (e !== lastEdge) { ui.edge.style.opacity = e; lastEdge = e; }
        if (S.aura) {
            const a = Math.round((0.08 + A.bass * 0.22 + A.mid * 0.1) * 50) / 50;
            if (a !== lastAura) { ui.aura.style.opacity = a; lastAura = a; }
        }
        if (fsModal && (S.fsCoverPulse || S.fsLyricsPulse !== 3 || (S.appleMusicFs && S.fsBgMode === 1 && S.bgStyle === 4))) {
            const fp = A.pulse.toFixed(3);
            if (fp !== lastFp) { lastFp = fp; fsModal.style.setProperty('--dw-fp', fp); }
        }
        if (zen) {
            const zs = (1 + A.pulse * 0.05 * amp).toFixed(3);
            if (zs !== lastZenS) { lastZenS = zs; ui.zImg.style.scale = zs; }
        }
        if (S.progressBg && !scene && !fsOpen) {
            const m = playingEl(), p = m ? Math.round((m.currentTime / m.duration) * 1000) / 1000 : 0;
            if (p !== lastProg) { ui.progFill.style.transform = 'scaleX(' + p + ')'; lastProg = p; }
        }
        if ((S.borders === 3 || S.borders === 4) && (borderT += dt) > 0.066) {
            borderT = 0;
            let c;
            if (S.borders === 4) c = 'hsl(' + ((now * 50) % 360).toFixed(0) + ' 90% 62%)';
            else { const u = (now * 0.12) % 3, i = u | 0, f = u - i, x = [P.a, P.b, P.c][i], y = [P.a, P.b, P.c][(i + 1) % 3]; c = 'rgb(' + x.map((v, j) => Math.round(v + (y[j] - v) * f)).join(',') + ')'; }
            for (const p of panels) p.style.setProperty('--dw-border', c);
        }
        if (scene) {
            const backdropHidden = inStage && S.sceneBg >= 2 && html.classList.contains('dws-vid-ok');
            if (!backdropHidden) ui.backImg.style.transform = 'scale(' + (1.25 + A.pulse * 0.07).toFixed(3) + ')';
        }
    }

    /* ═════════════ Визуализация (быстрый сабвуфер, столбики, осциллограф) ═════════════ */
    const rings = [];
    function onKick(k) {
        if (S.shockwaves && (scene || S.speakerOutside) && (!inStage || S.stageLayout === 1) && rings.length < 5) {
            const sp = []; for (let i = 0; i < 8; i++) sp.push([Math.random() * 6.2832, 0.7 + Math.random() * 1.4, Math.random()]);
            rings.push({ r: 1, v: 0.9 + k * 1.6, a: 0.35 + k * 0.6, w: 2 + k * 6, k, ph: Math.random() * 6.28, n: 3 + ((Math.random() * 3) | 0), sp, c: rings.length % 2 });
        }
        if (S.glitch > 0 && k > 0.55) glitchT = 0.1 + k * 0.2 * (S.glitch / 100);
        if (inStage && (S.stageLayout === 3 || S.stageLayout === 5) && ui.lyr) {
            ui.lyr.style.setProperty('--cam-r', ((Math.random() < 0.5 ? -1 : 1) * (0.8 + k * 1.4)).toFixed(2) + 'deg');
        }
        if (inStage && (S.stageLayout === 4 || S.lyricsLayout >= 5) && ui.lyr) {
            ui.lyr.style.setProperty('--cam-rx', ((Math.random() * 2 - 1) * (2 + k * 5)).toFixed(2) + 'deg');
            ui.lyr.style.setProperty('--cam-ry', ((Math.random() * 2 - 1) * (3 + k * 7)).toFixed(2) + 'deg');
        }
        particlesKick(k);
    }
    function drawWave(g, cx, cy, rad, r, R) {
        const a = r.a, c1 = r.c ? P.b : P.a, c2 = r.c ? P.a : P.b, life = Math.min(1, (r.r - 1) / 4);
        const front = Math.max(6, R * 0.11 * (0.6 + r.k));
        g.globalCompositeOperation = 'lighter';
        const seg = S.quality === 3 ? 32 : 48, wob = R * 0.016 * (1 - life) * (0.5 + r.k);
        g.beginPath();
        for (let j = 0; j <= seg; j++) {
            const t = (j / seg) * 6.2832, rr = rad + Math.sin(t * r.n + r.ph + r.r * 2) * wob;
            const x = cx + Math.cos(t) * rr, y = cy + Math.sin(t) * rr;
            j ? g.lineTo(x, y) : g.moveTo(x, y);
        }
        g.lineWidth = r.w * 2.6; g.strokeStyle = rgba(c1, a * 0.18); g.stroke();
        g.lineWidth = r.w * 1.1; g.strokeStyle = rgba(c2, a * 0.58); g.stroke();
        g.lineWidth = Math.max(1, r.w * 0.35); g.strokeStyle = 'rgba(255,255,255,' + (a * 0.85).toFixed(3) + ')'; g.stroke();
        if (S.quality === 1) {
            g.lineWidth = Math.max(1, r.w * 0.45);
            g.strokeStyle = rgba(P.c, a * 0.3); g.beginPath(); g.arc(cx + 2, cy, rad * 1.01, 0, 6.2832); g.stroke();
        }
        g.fillStyle = 'rgba(255,255,255,' + Math.min(1, a * 1.2).toFixed(3) + ')';
        for (const [ang, sz, off] of r.sp) {
            const rr = rad + (off - 0.5) * front * 0.8, s = sz * (1 + r.k) * (1 - life * 0.6);
            g.fillRect(cx + Math.cos(ang + r.r * 0.05) * rr - s / 2, cy + Math.sin(ang + r.r * 0.05) * rr - s / 2, s, s);
        }
        g.globalCompositeOperation = 'source-over';
    }
    function stepRings(g, cx, cy, R, dt) {
        const maxR = Math.hypot(W, H) * 0.6;
        for (let i = rings.length - 1; i >= 0; i--) {
            const r = rings[i]; r.r += r.v * dt * 1.6 * (1.25 - Math.min(0.5, r.r * 0.06)); r.a *= Math.exp(-dt * 1.85);
            const rad = R * r.r;
            if (r.a < 0.025 || rad > maxR) { rings.splice(i, 1); continue; }
            if (S.waveStyle === 2) { g.lineWidth = r.w * (1 + r.r * 0.4); g.strokeStyle = rgba(r.c ? P.b : P.a, r.a); g.beginPath(); g.arc(cx, cy, rad, 0, 6.2832); g.stroke(); continue; }
            drawWave(g, cx, cy, rad, r, R);
        }
    }
    function drawSub(g, cx, cy, R, dt, speaker) {
        stepRings(g, cx, cy, R, dt);
        if (!speaker) return;
        const e = A.pulse, n = S.quality === 3 ? 24 : S.quality === 2 ? 32 : NB, r0 = R * (1.12 + e * 0.1);
        g.lineCap = 'round';
        g.beginPath();
        for (let i = 0; i < n; i++) {
            const v = A.bands[Math.floor(i * NB / n)], len = R * (0.03 + v * v * 1.15);
            for (let side = -1; side <= 1; side += 2) {
                const ang = Math.PI / 2 + side * ((i + 0.5) / n) * Math.PI, c = Math.cos(ang), s = Math.sin(ang);
                g.moveTo(cx + c * r0, cy + s * r0); g.lineTo(cx + c * (r0 + len), cy + s * (r0 + len));
            }
        }
        g.lineWidth = Math.max(4, R * 0.06); g.strokeStyle = rgba(P.a, 0.22); g.stroke();
        g.lineWidth = Math.max(1.5, R * 0.022); g.strokeStyle = rgba(P.b, 0.95); g.stroke();

        g.lineWidth = R * 0.07; g.strokeStyle = rgba(P.a, 0.55 + A.kick * 0.45);
        g.beginPath(); g.arc(cx, cy, R * 1.02, 0, 6.2832); g.stroke();
        const cone = R * (0.9 + e * 0.08);
        g.fillStyle = 'rgba(10,10,15,0.82)'; g.beginPath(); g.arc(cx, cy, cone, 0, 6.2832); g.fill();
        g.lineWidth = 1.5;
        g.strokeStyle = rgba(P.b, 0.14 + e * 0.25);
        g.beginPath();
        for (let i = 1; i <= 3; i++) { const rr = cone * (0.55 + i * 0.12 + e * 0.03 * i); g.moveTo(cx + rr, cy); g.arc(cx, cy, rr, 0, 6.2832); }
        g.stroke();

        const cap = R * (0.42 + e * 0.16);
        if (P.circleImg) g.drawImage(P.circleImg, cx - cap, cy - cap, cap * 2, cap * 2);
        else { g.fillStyle = rgba(P.a, 0.6); g.beginPath(); g.arc(cx, cy, cap, 0, 6.2832); g.fill(); }
        if (A.kick > 0.08) { g.fillStyle = 'rgba(255,255,255,' + (A.kick * 0.22).toFixed(3) + ')'; g.beginPath(); g.arc(cx, cy, cap, 0, 6.2832); g.fill(); }
        g.lineWidth = Math.max(2, R * 0.025); g.strokeStyle = rgba(P.b, 0.85);
        g.beginPath(); g.arc(cx, cy, cap, 0, 6.2832); g.stroke();
    }
    function drawBars(g) {
        const n = S.quality === 3 ? 24 : NB, bw = W / (n * 2), maxH = H * 0.36 * (S.vizSize / 100);
        const gr = g.createLinearGradient(0, H, 0, H - maxH);
        gr.addColorStop(0, rgba(P.a, 0.95)); gr.addColorStop(1, rgba(P.b, 0.9));
        g.fillStyle = gr;
        for (let i = 0; i < n; i++) {
            const v = A.bands[Math.floor(i * NB / n)], h = Math.max(2, v * v * maxH * (1 + A.kick * 0.25));
            g.fillRect(W / 2 + i * bw + 1, H - h, bw - 2, h);
            g.fillRect(W / 2 - (i + 1) * bw + 1, H - h, bw - 2, h);
        }
    }
    function drawScope(g, cx, cy, R) {
        const tap = A.tap; if (!tap) return;
        if (!tap.time) tap.time = new Uint8Array(1024);
        tap.a.getByteTimeDomainData(tap.time);
        const N = 256, step = tap.time.length / N, base = R * (1.15 + A.pulse * 0.25);
        g.beginPath();
        for (let i = 0; i <= N; i++) {
            const v = (tap.time[Math.floor((i % N) * step)] - 128) / 128, ang = (i / N) * 6.2832 - 1.5708, r = base + v * R * 0.7;
            if (i) g.lineTo(cx + Math.cos(ang) * r, cy + Math.sin(ang) * r); else g.moveTo(cx + Math.cos(ang) * r, cy + Math.sin(ang) * r);
        }
        g.closePath();
        g.lineWidth = 7; g.strokeStyle = rgba(P.a, 0.3); g.stroke();
        g.lineWidth = 2; g.strokeStyle = rgba(P.b, 0.95); g.stroke();
    }
    function center(now) {
        let cx = W / 2, cy = H / 2;
        if (scene && S.shake) { const k = A.kick * A.kick * (S.quakeAmp / 100) * 7; cx += Math.sin(now * 83) * k; cy += Math.cos(now * 97) * k; }
        return [cx, cy, Math.min(W, H) * (scene ? 0.2 : 0.15 * S.vizSize / 100)];
    }
    function draw(dt, now) {
        const g = ui.g, mode = S.vizMode, speaker = scene || S.speakerOutside;
        const hideCenterInStage = inStage && S.stageLayout >= 2;
        const empty = (!scene && (mode === 4 || (mode === 1 && !speaker) || fsOpen)) || hideCenterInStage;
        if (empty) rings.length = 0;
        if (empty && !vizDirty) return;
        g.setTransform(DPR, 0, 0, DPR, 0, 0); g.clearRect(0, 0, W, H);
        vizDirty = !empty;
        if (empty) return;
        const [cx, cy, R] = center(now);
        if (mode === 2 && !scene) drawBars(g);
        else if (mode === 3 && !scene) drawScope(g, cx, cy, R);
        else drawSub(g, cx, cy, R, dt, speaker);
    }

    /* ═════════════ Частицы ═════════════ */
    const PT = { list: [], spr: [], spriteKey: '', w: 0, h: 0, reset: true, drawn: false };
    const ADD = { 3: 1, 4: 1, 9: 1, 5: 0 };
    const NO_ROT = { 1: 1, 6: 1, 9: 1 };
    const BASE_SIZE = { 1: 7, 2: 13, 3: 10, 4: 11, 5: 9, 6: 14, 7: 14, 8: 18, 9: 7, 10: 14, 11: 7 };
    const STRETCH = { 3: [2.6, 0.45], 10: [0.35, 2.4] };

    function sprite(type, c) {
        const s = 48, cv = document.createElement('canvas'); cv.width = cv.height = s;
        const g = cv.getContext('2d'), m = s / 2, col = (a) => rgba(c, a);
        g.translate(m, m);
        if (type === 1) { const r = g.createRadialGradient(0, 0, 0, 0, 0, m); r.addColorStop(0, 'rgba(255,255,255,1)'); r.addColorStop(0.35, col(0.9)); r.addColorStop(1, col(0)); g.fillStyle = r; g.beginPath(); g.arc(0, 0, m, 0, 6.29); g.fill(); }
        else if (type === 2) { const r = g.createLinearGradient(-m, 0, m, 0); r.addColorStop(0, col(0.95)); r.addColorStop(1, 'rgba(255,255,255,0.85)'); g.fillStyle = r; g.beginPath(); g.ellipse(0, 0, m * 0.95, m * 0.45, 0, 0, 6.29); g.fill(); g.strokeStyle = col(0.6); g.lineWidth = 1.5; g.beginPath(); g.moveTo(-m * 0.8, 0); g.lineTo(m * 0.8, 0); g.stroke(); }
        else if (type === 3 || type === 10) { const r = g.createRadialGradient(0, 0, 0, 0, 0, m); r.addColorStop(0, type === 3 ? 'rgba(255,255,255,1)' : col(0.9)); r.addColorStop(0.3, col(type === 3 ? 0.9 : 0.5)); r.addColorStop(1, col(0)); g.fillStyle = r; g.fillRect(-m, -m, s, s); }
        else if (type === 4) { g.fillStyle = col(1); g.shadowColor = col(1); g.shadowBlur = 10; g.beginPath(); for (let i = 0; i < 8; i++) { const r = i % 2 ? m * 0.16 : m * 0.8, a = i * Math.PI / 4; g.lineTo(Math.cos(a) * r, Math.sin(a) * r); } g.closePath(); g.fill(); g.fillStyle = '#fff'; g.beginPath(); g.arc(0, 0, m * 0.12, 0, 6.29); g.fill(); }
        else if (type === 5) { g.fillStyle = col(1); g.fillRect(-m * 0.55, -m * 0.3, m * 1.1, m * 0.6); g.fillStyle = 'rgba(255,255,255,.35)'; g.fillRect(-m * 0.55, -m * 0.3, m * 1.1, m * 0.15); }
        else if (type === 6) { g.strokeStyle = col(0.85); g.lineWidth = 3; g.beginPath(); g.arc(0, 0, m * 0.82, 0, 6.29); g.stroke(); const r = g.createRadialGradient(-m * 0.3, -m * 0.3, 0, 0, 0, m); r.addColorStop(0, 'rgba(255,255,255,.55)'); r.addColorStop(0.5, col(0.12)); r.addColorStop(1, col(0)); g.fillStyle = r; g.beginPath(); g.arc(0, 0, m * 0.82, 0, 6.29); g.fill(); }
        else if (type === 7) { g.fillStyle = col(1); g.shadowColor = col(0.8); g.shadowBlur = 6; g.beginPath(); g.moveTo(0, m * 0.75); g.bezierCurveTo(-m * 1.05, 0, -m * 0.55, -m * 0.85, 0, -m * 0.3); g.bezierCurveTo(m * 0.55, -m * 0.85, m * 1.05, 0, 0, m * 0.75); g.fill(); }
        else if (type === 8) { g.fillStyle = col(1); g.shadowColor = col(0.9); g.shadowBlur = 8; g.font = '700 ' + Math.round(s * 0.8) + 'px "Segoe UI Symbol","Segoe UI",sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText('♪', 0, 2); }
        else if (type === 9) { const r = g.createRadialGradient(0, 0, 0, 0, 0, m); r.addColorStop(0, 'rgba(255,240,200,1)'); r.addColorStop(0.25, col(1)); r.addColorStop(0.6, col(0.35)); r.addColorStop(1, col(0)); g.fillStyle = r; g.beginPath(); g.arc(0, 0, m, 0, 6.29); g.fill(); }
        return cv;
    }
    function buildSprites() {
        const t = S.particleType, key = t + '|' + S.particleColor + '|' + P.a + '|' + P.b + '|' + P.c;
        if (key === PT.spriteKey) return;
        PT.spriteKey = key;
        if (t === 11) { PT.spr = []; return; }
        let cols;
        if (S.particleColor === 2) cols = [[255, 255, 255]];
        else if (S.particleColor === 3) { cols = []; for (let i = 0; i < 7; i++) cols.push(hsl2rgb(i / 7, 0.9, 0.62)); }
        else cols = t === 9 ? [[255, 140, 50], P.a, [255, 90, 40]] : [P.a, P.b, P.c];
        PT.spr = cols.map((c) => sprite(t, c));
    }
    function spawn(p, initial) {
        const w = PT.w, h = PT.h, b = S.particleBehavior, rnd = Math.random;
        p.s = 0.55 + rnd() * 0.9; p.r = rnd() * 6.28; p.vr = (rnd() - 0.5) * 3; p.ph = rnd() * 6.28; p.c = (rnd() * 64) | 0; p.life = 0; p.fl = 0.7 + rnd() * 0.6;
        p.vx = 0; p.vy = 0;
        if (b === 1) { p.x = rnd() * w; p.y = initial ? rnd() * h : -20; p.vy = 30 + rnd() * 40; }
        else if (b === 2) { p.x = rnd() * w; p.y = initial ? rnd() * h : h + 20; p.vy = -(30 + rnd() * 40); }
        else if (b === 3) { p.ang = rnd() * 6.28; p.d = initial ? rnd() : 0.02; p.base = 0.02 + rnd() * 0.05; p.v = 0; }
        else if (b === 4) { p.ang = rnd() * 6.28; p.rad = (0.2 + (initial ? rnd() : 0.95 + rnd() * 0.05) * 0.8) * Math.hypot(w, h) * 0.55; p.av = 0.15 + rnd() * 0.35; }
        else if (b === 6) { p.x = initial ? rnd() * w : -20; p.y = rnd() * h; p.vx = 60 + rnd() * 60; }
        else { p.x = rnd() * w; p.y = rnd() * h; p.vx = (rnd() - 0.5) * 30; p.vy = (rnd() - 0.5) * 30; }
    }
    function syncParticles() {
        const want = S.particles ? Math.round(S.particleDensity * 3 * prof().parts) : 0;
        if (PT.reset) { PT.list.length = 0; PT.reset = false; }
        while (PT.list.length > want) PT.list.pop();
        while (PT.list.length < want) { const p = {}; spawn(p, true); PT.list.push(p); }
    }
    function particlesKick(k) {
        if (!S.particles) return;
        const cx = PT.w / 2, cy = PT.h / 2, sp = S.particleSpeed / 100;
        for (const p of PT.list) {
            if (S.particleBehavior === 3) { p.v += k * (0.5 + Math.random()) * 1.4; continue; }
            if (S.particleBehavior === 4) { p.av2 = (p.av2 || 0) + k * 2.5; continue; }
            if (S.pBlast) { const dx = p.x - cx, dy = p.y - cy, d = Math.hypot(dx, dy) || 1, f = k * 420 * sp * (0.4 + 0.6 * Math.min(1, 300 / d)); p.vx += dx / d * f; p.vy += dy / d * f; }
            if (S.pUpdraft) p.vy -= k * 260 * sp;
            if (S.particleBehavior === 5) p.fl = 2.2;
        }
    }
    function stepParticles(dt, now) {
        const w = PT.w, h = PT.h, b = S.particleBehavior, sp = S.particleSpeed / 100, bass = A.bass, M = 40;
        const cx = w / 2, cy = h / 2, R = Math.min(w, h) * (scene ? 0.2 : 0.15 * S.vizSize / 100), maxR = Math.hypot(w, h) * 0.6;
        const relax = Math.min(1, dt * 1.6);
        for (const p of PT.list) {
            p.life += dt; p.r += p.vr * dt * sp;
            if (b === 3) {
                p.d += (p.base + p.v) * dt * sp; p.v *= Math.exp(-dt * 3.2);
                if (p.d > 1) spawn(p, false);
                const rad = R * 1.1 + p.d * (maxR - R); p.x = cx + Math.cos(p.ang) * rad; p.y = cy + Math.sin(p.ang) * rad; p.alpha = Math.min(1, p.d * 4) * (1 - p.d);
                continue;
            }
            if (b === 4) {
                p.av2 = (p.av2 || 0) * Math.exp(-dt * 2);
                p.ang += (p.av * (1 + bass * 2) + p.av2) * dt * sp; p.rad -= (12 + bass * 40) * dt * sp;
                if (p.rad < R * 1.15) spawn(p, false);
                p.x = cx + Math.cos(p.ang) * p.rad; p.y = cy + Math.sin(p.ang) * p.rad * 0.92; p.alpha = Math.min(1, (p.rad - R * 1.15) / 80);
                continue;
            }
            let bx = 0, by = 0;
            if (b === 1) { by = (30 + p.s * 40) * sp; bx = Math.sin(now * 0.8 + p.ph) * 18 * sp; }
            else if (b === 2) { by = -(30 + p.s * 40) * sp * (1 + bass); bx = Math.sin(now * 0.9 + p.ph) * 14 * sp; }
            else if (b === 5) { bx = Math.sin(now * 0.7 + p.ph) * 30 * sp + Math.sin(now * 1.9 + p.ph * 2) * 15; by = Math.cos(now * 0.6 + p.ph * 1.7) * 30 * sp; p.fl += (0.75 + Math.sin(now * 3 + p.ph) * 0.25 - p.fl) * Math.min(1, dt * 2.5); }
            else if (b === 6) { bx = (80 + p.s * 60) * sp * (1 + bass * 3); by = Math.sin(now * 1.3 + p.ph) * 25 * sp; }
            else if (b === 7) {
                const tx = mouse.x > -1e3 ? mouse.x : cx + Math.cos(now * 0.4) * w * 0.25, ty = mouse.y > -1e3 ? mouse.y : cy + Math.sin(now * 0.55) * h * 0.2;
                const dx = tx - p.x, dy = ty - p.y, d = Math.hypot(dx, dy) || 1, orb = 60 + p.s * 90;
                bx = dx / d * Math.min(260, d * 1.5) * sp - dy / d * orb * sp; by = dy / d * Math.min(260, d * 1.5) * sp + dx / d * orb * sp;
            }
            else if (b === 8) { bx = Math.sin(now * 0.3 + p.ph) * 10 * sp; by = Math.cos(now * 0.27 + p.ph * 1.3) * 10 * sp; }
            p.vx += (bx - p.vx) * relax; p.vy += (by - p.vy) * relax;
            if (S.pRepel && mouse.x > -1e3) {
                const dx = p.x - mouse.x, dy = p.y - mouse.y, d2 = dx * dx + dy * dy;
                if (d2 < 22500) { const d = Math.sqrt(d2) || 1, f = (1 - d / 150) * 900 * dt; p.vx += dx / d * f * 8; p.vy += dy / d * f * 8; }
            }
            p.x += p.vx * dt; p.y += p.vy * dt;
            p.alpha = Math.min(1, p.life * 2);
            if (p.x < -M || p.x > w + M || p.y < -M || p.y > h + M) {
                if (b === 1 && p.y > h + M) spawn(p, false);
                else if (b === 2 && p.y < -M) spawn(p, false);
                else if (b === 6 && p.x > w + M) spawn(p, false);
                else if (b === 1 || b === 2 || b === 6) { if (p.y < -M * 4 || p.y > h + M * 4 || p.x < -M * 4 || p.x > w + M * 4) spawn(p, false); }
                else { p.x = (p.x + w + M * 2) % (w + M * 2) - M; p.y = (p.y + h + M * 2) % (h + M * 2) - M; }
            }
        }
    }
    function drawParticles(dt, now) {
        if (!S.particles && !PT.drawn) return;
        const g = ui.pg;
        g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, ui.parts.width, ui.parts.height);
        syncParticles();
        if (!S.particles || !PT.list.length) { PT.drawn = false; return; }
        buildSprites(); stepParticles(dt, now);
        const t = S.particleType, base = BASE_SIZE[t] * (S.particleSize / 100) * DPR, op = S.particleOpacity / 100;
        const pulse = S.pBassSize ? 1 + A.bass * 0.6 + A.kick * 0.3 : 1, st = STRETCH[t], orient = t === 3 || t === 10, noRot = !!NO_ROT[t];
        g.globalCompositeOperation = ADD[t] ? 'lighter' : 'source-over';
        const spr = PT.spr, pix = P.pix && P.pix.length ? P.pix : null;
        for (const p of PT.list) {
            const a = (p.alpha == null ? 1 : p.alpha) * op * (S.particleBehavior === 5 ? p.fl : 1);
            if (a <= 0.01) continue;
            const d = base * p.s * pulse, x = p.x * DPR, y = p.y * DPR;
            g.globalAlpha = a > 1 ? 1 : a;
            if (t === 11) {
                g.setTransform(1, 0, 0, 1, x, y);
                g.fillStyle = pix ? pix[p.c % pix.length] : rgba(P.a, 1);
                g.fillRect(-d / 2, -d / 2, d, d);
                continue;
            }
            if (noRot) {
                g.setTransform(1, 0, 0, 1, 0, 0);
                g.drawImage(spr[p.c % spr.length], x - d / 2, y - d / 2, d, d);
                continue;
            }
            const rot = orient ? Math.atan2(p.vy || 1, p.vx || 0.0001) : p.r;
            const c = Math.cos(rot), s = Math.sin(rot);
            g.setTransform(c, s, -s, c, x, y);
            const sw = st ? d * st[0] : d, sh = st ? d * st[1] : d;
            g.drawImage(spr[p.c % spr.length], -sw / 2, -sh / 2, sw, sh);
        }
        g.setTransform(1, 0, 0, 1, 0, 0); g.globalAlpha = 1; g.globalCompositeOperation = 'source-over';
        PT.drawn = true;
    }

    /* ═════════════ Кнопки на обложке в сцене ═════════════ */
    function updateControls() {
        if (!ui.ctl) return;
        const playing = !!findBtn('PAUSE_BUTTON');
        if (ui.bPlay.dataset.s !== String(playing)) { ui.bPlay.dataset.s = String(playing); ui.bPlay.innerHTML = playing ? ICON.pause : ICON.play; }
        const lb = findBtn('LIKE_BUTTON');
        const liked = !!lb && (lb.getAttribute('aria-pressed') === 'true' || /(?:^|[\s_-])(?:liked|active|checked)(?:[\s_-]|$)/i.test(String(lb.className)));
        ui.bLike.classList.toggle('on', liked);
        ui.bLike.style.display = lb ? '' : 'none';
    }
    function placeControls() {
        if (!ui.ctl) return;
        const w = window.innerWidth, h = window.innerHeight;
        const R = Math.min(w, h) * 0.2, r = R * 0.62;
        Object.assign(ui.ctl.style, { left: w / 2 - r + 'px', top: h / 2 - r + 'px', width: r * 2 + 'px', height: r * 2 + 'px' });
        ui.ctl.style.setProperty('--r', r + 'px');
    }
    function seekTrack(frac) {
        const m = playingEl() || mediaEls.find((x) => x.duration > 0 && Number.isFinite(x.duration));
        const t = curTrack();
        const dur = (m && m.duration) || (t && t.durationMs ? t.durationMs / 1000 : 0);
        if (m && dur > 0) {
            try { m.currentTime = frac * dur; } catch (e) {}
        }
        const sl = document.querySelector('input[data-test-id="TIMECODE_SLIDER"]');
        if (sl && dur > 0) {
            const max = parseFloat(sl.max) || dur;
            const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set;
            if (setter) setter.call(sl, String(frac * max)); else sl.value = String(frac * max);
            sl.dispatchEvent(new Event('input', { bubbles: true }));
            sl.dispatchEvent(new Event('change', { bubbles: true }));
        }
        ui.sProgBar.style.transform = 'scaleX(' + frac.toFixed(3) + ')';
        if (dur > 0) ui.sProgCur.textContent = fmtTime(frac * dur);
    }

    /* ═════════════ Текст песни (Яндекс Музыка + LRCLIB + спецэффекты) ═════════════ */
    const ACTIVE_RE = /(?:^|[\s_-])(?:active|current|highlighted|playing|selected)(?:[\s_-]|$)/i;
    const L = { source: '—', method: 'нет', count: 0, idx: -1, text: '', cur: null, lastChange: 0, durs: [], openedByUs: false, openTried: '', wasFs: false, slot: 0 };
    const lineEls = () => document.querySelectorAll(SEL.lyricsLine);
    const lineText = (el) => (el.textContent || '').replace(/\s+/g, ' ').trim();
    function tsOf(el) {
        for (const at of el.attributes) {
            if (!/time|start|ms|stamp/i.test(at.name)) continue;
            const n = parseFloat(at.value);
            if (Number.isFinite(n)) return /ms/i.test(at.name) || n > 5000 ? n / 1000 : n;
        }
        return NaN;
    }
    function mediaTime() {
        const m = playingEl();
        return m ? m.currentTime : NaN;
    }
    function isActive(el) {
        if (el.getAttribute('aria-current') === 'true' || el.getAttribute('data-active') === 'true') return true;
        if (ACTIVE_RE.test(String(el.className))) return true;
        const f = el.firstElementChild;
        return !!f && ACTIVE_RE.test(String(f.className));
    }
    function detectActive(els) {
        const n = els.length, t = mediaTime(), off = S.lyricsOffset / 1000;
        if (Number.isFinite(t)) {
            const ts0 = tsOf(els[0]);
            if (Number.isFinite(ts0)) {
                let best = -1;
                for (let i = 0; i < n; i++) { const ts = tsOf(els[i]); if (Number.isFinite(ts) && ts <= t + 0.05 + off) best = i; }
                if (best >= 0) {
                    const nx = best + 1 < n ? tsOf(els[best + 1]) : NaN;
                    return { i: best, method: 'метки времени', dur: Number.isFinite(nx) ? nx - tsOf(els[best]) : NaN, elapsed: (t + off) - tsOf(els[best]) };
                }
            }
        }
        for (let i = 0; i < n; i++) if (isActive(els[i])) return { i, method: 'класс строки', dur: NaN, elapsed: NaN };
        if (n <= 120) {
            let bi = -1, bo = -1, sum = 0;
            for (let i = 0; i < n; i++) { const o = parseFloat(getComputedStyle(els[i]).opacity); sum += o; if (o > bo) { bo = o; bi = i; } }
            if (bi >= 0 && bo > (sum / n) + 0.15) return { i: bi, method: 'прозрачность', dur: NaN, elapsed: NaN };
        }
        return { i: -1, method: 'не найдена активная строка', dur: NaN, elapsed: NaN };
    }
    function medianDur() {
        if (!L.durs.length) return 3.2;
        const s = L.durs.slice().sort((a, b) => a - b); return s[s.length >> 1];
    }
    function tryOpenLyrics(tk) {
        if (!S.autoOpenLyrics || L.openTried === tk) return;
        L.openTried = tk;
        const b = findBtn('PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON') || document.querySelector(SEL.lyricsBtn);
        if (!b || b.disabled || b.getAttribute('aria-disabled') === 'true') return;
        if (!L.openedByUs) L.wasFs = !!document.querySelector(SEL.fsModal);
        b.click(); L.openedByUs = true;
    }
    function closeLyricsIfOurs() {
        if (!L.openedByUs) return;
        L.openedByUs = false; L.openTried = '';
        if (!lineEls().length) return;
        const fsClose = document.querySelector(SEL.fsClose);
        if (!L.wasFs && fsClose) fsClose.click();
        else { const b = document.querySelector(SEL.lyricsBtn); if (b) b.click(); }
    }

    const EXT = { cache: new Map(), state: 'нет', lines: null, key: '', pending: '', acc: 0, lastWall: 0 };
    function parseLrc(txt) {
        const out = [];
        for (const raw of String(txt || '').split(/\r?\n/)) {
            const tags = [...raw.matchAll(/\[(\d{1,3}):(\d{1,2}(?:[.,]\d{1,3})?)\]/g)];
            if (!tags.length) continue;
            const text = raw.replace(/\[[^\]]*\]/g, '').trim();
            for (const m of tags) out.push({ t: (+m[1]) * 60 + parseFloat(m[2].replace(',', '.')), text });
        }
        return out.sort((a, b) => a.t - b.t);
    }
    async function fetchExt(key) {
        if (EXT.pending === key || EXT.cache.has(key)) return;
        const t = curTrack(); if (!t || !t.title) { EXT.cache.set(key, null); return; }
        EXT.pending = key; EXT.state = 'ищу в LRCLIB…';
        const artist = (t.artists || []).map((a) => a.name).filter(Boolean)[0] || '';
        const album = (t.albums && t.albums[0] && t.albums[0].title) || '';
        const dur = t.durationMs ? Math.round(t.durationMs / 1000) : 0;
        const q = (o) => Object.entries(o).filter(([, v]) => v).map(([k, v]) => k + '=' + encodeURIComponent(v)).join('&');
        let lines = null;
        try {
            let r = await fetch('https://lrclib.net/api/get?' + q({ track_name: t.title, artist_name: artist, album_name: album, duration: dur }));
            let j = r.ok ? await r.json() : null;
            if (!j || !j.syncedLyrics) {
                r = await fetch('https://lrclib.net/api/search?' + q({ track_name: t.title, artist_name: artist }));
                const arr = r.ok ? await r.json() : [];
                j = (Array.isArray(arr) ? arr : []).find((x) => x.syncedLyrics && (!dur || !x.duration || Math.abs(x.duration - dur) <= 4)) || null;
            }
            if (j && j.syncedLyrics) lines = parseLrc(j.syncedLyrics);
        } catch (e) { EXT.state = 'LRCLIB недоступен'; }
        if (EXT.cache.size > 40) EXT.cache.delete(EXT.cache.keys().next().value);
        EXT.cache.set(key, lines && lines.length ? lines : null);
        if (EXT.pending === key) EXT.pending = '';
        if (key === trackKey) { EXT.lines = EXT.cache.get(key); EXT.state = EXT.lines ? 'LRCLIB: ' + EXT.lines.length + ' строк' : (EXT.state === 'LRCLIB недоступен' ? EXT.state : 'в LRCLIB не найден'); }
    }
    function trackTime() {
        const m = mediaTime(); if (Number.isFinite(m)) return m;
        try {
            const ps = window.pulsesyncApi && window.pulsesyncApi.getState && window.pulsesyncApi.getState();
            const pl = ps && ps.playerState, pr = pl && pl.progress;
            const v = pr ? ((pr.value ? (pr.value.position ?? pr.value.current) : undefined) ?? pr.position ?? pr.current) : undefined;
            if (Number.isFinite(+v)) return +v > 5000 ? v / 1000 : +v;
        } catch (e) {}
        const nowW = performance.now() / 1000;
        let playing = true;
        try { playing = window.pulsesyncApi && window.pulsesyncApi.isPlaying ? !!window.pulsesyncApi.isPlaying() : true; } catch (e) {}
        if (EXT.lastWall && playing) EXT.acc += nowW - EXT.lastWall;
        EXT.lastWall = nowW;
        return EXT.acc;
    }
    function lineTimes() {
        const els = lineEls();
        if (els.length && Number.isFinite(tsOf(els[0]))) {
            const out = []; els.forEach((e) => { const t = tsOf(e); if (Number.isFinite(t)) out.push({ t, text: lineText(e) }); });
            return out;
        }
        return EXT.key === trackKey && EXT.lines ? EXT.lines : null;
    }
    function nextLineAt(t) {
        const ls = lineTimes(); if (!ls) return NaN;
        for (const l of ls) if (l.t > t + 0.05 && l.text && !/^[\s♪•.…-]*$/.test(l.text)) return l.t;
        return NaN;
    }
    function firstLineAt() {
        const ls = lineTimes(); if (!ls) return NaN;
        for (const l of ls) if (l.text && !/^[\s♪•.…-]*$/.test(l.text)) return l.t;
        return NaN;
    }
    function extActive() {
        const ls = EXT.lines; if (!ls) return null;
        const t = trackTime() + 0.08 + S.lyricsOffset / 1000;
        let i = -1; for (let k = 0; k < ls.length; k++) { if (ls[k].t <= t) i = k; else break; }
        if (i < 0) return { i: -1, method: 'LRCLIB, до первой строки', dur: NaN, elapsed: NaN, text: '' };
        const nx = i + 1 < ls.length ? ls[i + 1].t : ls[i].t + 4;
        return { i, method: 'LRCLIB по времени трека', dur: nx - ls[i].t, elapsed: t - ls[i].t, text: ls[i].text };
    }

    const ANIMS = ['rise', 'pop', 'glitch', 'stretch', 'drop', 'flare', 'wave', 'flip', 'cinema', 'slam', 'wallfly', 'whip', 'zrush'];
    const LYR_STYLES = ['grad', 'apple', 'neon', 'chrome', 'hl'];
    const OUTS = ['up', 'zoom', 'side', 'sink', 'zfront'];
    let noLinesSince = 0;

    /* ── Умный режиссёр по тексту v2 (8 сценариев + 16 векторных SVG-ассетов) ── */
    const DIR = { sig: '', plan: [] };
    let lastDirFx = 0;
    const lastTagFx = Object.create(null);
    const KW_RULES = [
        ['fire', /огонь|огн|горит|горим|плам|пожар|пыла|жж[её]т|пепел|fire|burn|flame|blaze|lit\b|hell/i],
        ['ice', /л[её]д|лед|холод|мороз|снег|зима|вьюг|стуж|ice|cold|snow|frost|freez|chill/i],
        ['bolt', /молн|гром|ток\b|искр|разряд|электр|взрыв|бум|удар|thunder|lightn|bolt|shock|boom|spark/i],
        ['broken', /разбил|слом|боль|кровь|рана|шрам|предал|broken|pain|blood|scar|hurt|bleed/i],
        ['heart', /сердц|любовь|любл|душа|пульс|поцелу|heart|love|soul|kiss/i],
        ['shot', /выстрел|пул[яи]|пистол|ствол|стрел|патрон|бэнг|bang|shot|gun|bullet|trigger|kill/i],
        ['crown', /корол|цар|босс|легенд|корон|трон|импер|king|queen|boss|crown|legend|god\b/i],
        ['gold', /золот|деньг|кэш|бабл|рубл|доллар|богат|миллион|gold|cash|money|rich|diamond/i],
        ['space', /космос|зв[её]зд|луна|небо|орбит|галакт|space|star|moon|sky|galaxy|orbit/i],
        ['rain', /дожд|ливень|слёз|слез|плач|мокры|rain|tear|cry/i],
        ['smoke', /туман|дым|облак|сигарет|пелен|дымк|smoke|fog|mist|cloud|haze/i],
        ['skull', /смерт|м[её]ртв|череп|демон|дьявол|ад\b|мрак|dead|die|skull|demon|devil/i],
        ['speed', /скорост|тачк|газ\b|лечу|дрифт|гонк|быстр|мчу|fast|speed|drift|car|fly|turbo/i],
        ['time', /врем[яе]|час[ыо]|полноч|секунд|вечност|минут|time|clock|midnight|forever|hour/i],
        ['glitch', /глитч|матриц|ошибк|систем|фейк|псих|сбой|glitch|error|fake|psycho|crazy|matrix/i],
        ['eyes', /глаз|смотр|вижу|взгляд|очи|след[ия]|eyes|look|watch|see|gaze/i],
        ['music', /бит\b|бас\b|музык|громче|трек\b|саб|ритм|bass|beat|music|loud|sound|drop/i],
    ];
    function detectTag(w) {
        const clean = String(w || '').replace(/[«»"'.,!?…:;()[\]]/g, '');
        if (clean.length < 3) return '';
        for (const [tag, re] of KW_RULES) if (re.test(clean)) return tag;
        return '';
    }
    function buildDirectorPlan(srcLines, isDom) {
        if (!srcLines || !srcLines.length) return;
        const sig = (trackKey || 'x') + '|' + srcLines.length + '|' + (isDom ? 'd' : 'e');
        if (DIR.sig === sig) return;
        DIR.sig = sig;
        const raw = [], freq = Object.create(null);
        for (let i = 0; i < srcLines.length; i++) {
            const it = srcLines[i];
            const txt = isDom ? lineText(it) : String((it && it.text) || '');
            const t = isDom ? tsOf(it) : Number(it && it.t);
            const key = txt.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
            if (key.length >= 4) freq[key] = (freq[key] || 0) + 1;
            raw.push({ txt, t, key });
        }
        const plan = [];
        let prevComp = '', prevChorus = false, fastRun = 0;
        const fastComps = ['punch', 'kinetic', 'fly3d', 'stack'];
        const normComps = ['wall', 'kinetic', 'stack', 'fly3d', 'top'];
        const fastAnims = ['whip', 'slam', 'glitch', 'zrush', 'pop'];
        const slowAnims = ['cinema', 'wallfly', 'flare', 'rise', 'wave'];
        const COUNT_RE = /\b(раз|два|три|один|погнали|поехали|one|two|three|go|ready|set)\b/i;
        const WHISP_RE = /тихо|ш[её]пот|молч|сон\b|тишин|\.{3}|quiet|whisper|silence|dream|hush/i;
        for (let i = 0; i < raw.length; i++) {
            const cur = raw[i], nxt = raw[i + 1], prv = raw[i - 1];
            const isChorus = cur.key.length >= 4 && (freq[cur.key] || 0) >= 2;
            const gapBefore = (Number.isFinite(cur.t) && prv && Number.isFinite(prv.t)) ? cur.t - prv.t : 2.5;
            const dur = (Number.isFinite(cur.t) && nxt && Number.isFinite(nxt.t)) ? Math.max(0.4, nxt.t - cur.t) : 2.8;
            const nxtGap = (nxt && Number.isFinite(cur.t) && Number.isFinite(nxt.t)) ? nxt.t - cur.t : 2.5;
            const isDrop = gapBefore >= 3.5 || (isChorus && !prevChorus);
            const isPreDrop = !isDrop && nxtGap >= 3.5;
            prevChorus = isChorus;
            const wcnt = cur.txt.trim().split(/\s+/).filter(Boolean).length;
            const isFast = dur < 1.35 || (wcnt <= 3 && /[!?A-ZА-ЯЁ]{2}/.test(cur.txt));
            fastRun = isFast ? fastRun + 1 : 0;
            const isBuildUp = fastRun >= 3;
            const isCount = wcnt <= 4 && COUNT_RE.test(cur.txt);
            const isQuestion = /\?\s*$/.test(cur.txt.trim());
            const isAnswer = !isQuestion && !!(prv && /\?\s*$/.test(prv.txt.trim()));
            const isShout = /!/.test(cur.txt) || /[A-ZА-ЯЁ]{4,}/.test(cur.txt);
            const isWhisper = WHISP_RE.test(cur.txt);
            const isOutro = i >= raw.length - 2 && raw.length >= 4;
            const isSlow = (dur > 3.6 || isWhisper || isPreDrop) && !isDrop;
            let mood = '';
            for (const w of cur.txt.split(/\s+/)) { const tg = detectTag(w); if (tg) { mood = tg; break; } }

            let comp = '';
            if (isCount) comp = 'punch';
            else if (isPreDrop || isOutro) comp = isOutro ? 'top' : 'wall';
            else if (isQuestion || isAnswer) comp = 'wall';
            else if (isBuildUp) comp = ['stack', 'kinetic', 'punch'][fastRun % 3];
            else {
                let pool = isDrop ? ['punch', 'fly3d', 'wall'] : isFast ? fastComps : normComps;
                if (cur.txt.length > 36) pool = pool.filter((x) => x !== 'punch');
                if (!pool.length) pool = ['wall', 'top'];
                const pickPool = pool.filter((x) => x !== prevComp);
                comp = (pickPool.length ? pickPool : pool)[(i + cur.txt.length) % (pickPool.length ? pickPool.length : pool.length)];
            }
            if (comp === 'punch' && cur.txt.length > 36) comp = 'wall';
            prevComp = comp;

            let style = 'grad';
            if (isPreDrop || isWhisper || isOutro) style = 'apple';
            else if (mood === 'gold' || mood === 'crown') style = 'chrome';
            else if (mood === 'bolt' || mood === 'space' || isChorus) style = (i % 3 === 0 ? 'chrome' : 'neon');
            else if (isShout) style = (i % 2 === 0 ? 'chrome' : 'neon');
            else if (isFast && i % 2 === 0) style = 'hl';
            else style = ['grad', 'neon', 'apple', 'chrome'][i % 4];

            const aPool = (isDrop || isFast || isShout || isCount) ? fastAnims : isSlow ? slowAnims : ANIMS;
            const anim = mood === 'bolt' || mood === 'glitch' ? 'glitch' : (mood === 'shot' || isCount) ? 'whip' : aPool[(i * 3 + cur.txt.length) % aPool.length];
            const mode = (isFast || isCount) ? 2 : 1;
            plan.push({ comp, style, anim, mode, isChorus, isDrop, isPreDrop, isBuildUp, isCount, isQuestion, isAnswer, isShout, isWhisper, isOutro, mood });
        }
        DIR.plan = plan;
    }
    function fxDirector(tag) {
        if (!ui.fx || !tag) return;
        const nowMs = performance.now();
        const globalCd = tag === 'shot' ? 1200 : 2200;
        const tagCd = tag === 'shot' ? 4500 : 11000;
        if (nowMs - lastDirFx < globalCd || nowMs - (lastTagFx[tag] || 0) < tagCd || ui.fx.children.length >= 4) return;
        lastDirFx = nowMs;
        lastTagFx[tag] = nowMs;
        if (tag === 'shot' || tag === 'skull') {
            const fl = document.createElement('div');
            fl.className = 'dws-fx-flash' + (tag === 'skull' ? ' red' : '');
            ui.fx.appendChild(fl);
            later(() => fl.remove(), 190);
            return;
        }
        if ((tag === 'bolt' || tag === 'speed') && ui.lyr) {
            ui.lyr.style.setProperty('--cam-r', ((Math.random() < 0.5 ? -1 : 1) * 2.2).toFixed(2) + 'deg');
        }
    }

    function pollLyrics(now) {
        if (!S.lyrics) { if (L.cur) dropLine(); return; }
        const els = lineEls();
        L.count = els.length;
        let d, text;
        if (!els.length) {
            if (!noLinesSince) noLinesSince = now;
            if (now - noLinesSince > 0.6) tryOpenLyrics(trackKey);
            if (S.extLyrics && now - noLinesSince > 1.5 && trackKey) {
                if (EXT.key !== trackKey) { EXT.key = trackKey; EXT.lines = EXT.cache.get(trackKey) || null; if (!EXT.cache.has(trackKey)) fetchExt(trackKey); else EXT.state = EXT.lines ? 'LRCLIB: ' + EXT.lines.length + ' строк' : 'в LRCLIB не найден'; }
            }
            d = S.extLyrics ? extActive() : null;
            if (!d) {
                L.method = S.extLyrics && EXT.key === trackKey ? EXT.state : 'панель текста закрыта или у трека нет текста';
                if (L.cur && now - noLinesSince > 1.5) { dropLine(); clearGhost(); }
                return;
            }
            L.method = d.method; L.source = 'LRCLIB';
            if (d.i === L.idx && d.text === L.text) return;
            text = d.text;
        } else {
            noLinesSince = 0; L.source = 'Яндекс Музыка';
            // Всегда подтягиваем тайминги LRCLIB один раз на трек (кэш в EXT.cache), чтобы отсчёт 3-2-1 работал надёжно
            if (S.extLyrics && trackKey && EXT.key !== trackKey) {
                EXT.key = trackKey; EXT.lines = EXT.cache.get(trackKey) || null;
                if (!EXT.cache.has(trackKey)) fetchExt(trackKey);
            }
            d = detectActive(els);
            L.method = d.method;
            if (d.i === 0) { const f = firstLineAt(), t = trackTime(); if (Number.isFinite(f) && t < f - 0.35) { d = { i: -1, method: 'ждём первую строку', dur: NaN, elapsed: NaN }; L.method = d.method; } }
            if (d.i === L.idx && (d.i < 0 || lineText(els[d.i]) === L.text)) return;
            text = d.i >= 0 ? lineText(els[d.i]) : '';
        }
        if (S.smartDirector) {
            const src = els.length ? els : (EXT.lines || []);
            if (src.length) buildDirectorPlan(src, !!els.length);
        }
        // Контекст для караоке-ленты (прошлая / следующая строка)
        if (ui.kPrev && ui.kNext) {
            if (S.lyricsLayout === 4 && d.i >= 0) {
                const srcLines = els.length ? els : (EXT.lines || []);
                const getTxt = (idx) => idx >= 0 && idx < srcLines.length ? (els.length ? lineText(srcLines[idx]) : srcLines[idx].text) : '';
                ui.kPrev.textContent = getTxt(d.i - 1);
                ui.kNext.textContent = getTxt(d.i + 1);
                ui.kPrev.style.opacity = ui.kPrev.textContent ? '1' : '0';
                ui.kNext.style.opacity = ui.kNext.textContent ? '1' : '0';
            } else { ui.kPrev.style.opacity = '0'; ui.kNext.style.opacity = '0'; }
        }
        if (d.i >= 0) waitingDone();
        if (L.lastChange && L.idx >= 0) { const dt = now - L.lastChange; if (dt > 0.8 && dt < 12) { L.durs.push(dt); if (L.durs.length > 12) L.durs.shift(); } }
        L.idx = d.i; L.text = text; L.lastChange = now;
        if (!text || /^[\s♪•.…-]*$/.test(text)) { dropLine(); return; }
        let dur = Number.isFinite(d.dur) && d.dur > 0.4 ? d.dur : medianDur();
        dur = clamp(dur, 0.8, 9);
        const started = Number.isFinite(d.elapsed) ? clamp(d.elapsed, 0, dur) : 0;
        showLine(text, dur, now - started, d.i);
    }

    const INTROS = ['ЩА ЩА… ЧОТА СКАЖЕТ… ЩА', 'ТИХО… ЩА НАЧНЁТ', 'ДЫШИМ… ЖДЁМ… ВОТ ВОТ', 'МИКРОФОН ГРЕЕТСЯ…', 'ЩА БУДЕТ БАЗА', 'ТАК ТАК… ЩА ВЫДАСТ'];
    const W8 = { intro: null, introKey: '', cd: 0, cdEl: null };
    function waitingDone() { endIntro(); setCountdown(0); }
    function endIntro() { if (W8.intro) { const el = W8.intro.el; el.classList.add('out', 'out-up'); setTimeout(() => el.remove(), 900); W8.intro = null; } }
    function startIntro(spanSec) {
        const words = INTROS[(Math.random() * INTROS.length) | 0].split(' ');
        const el = document.createElement('div');
        el.className = 'dws-line dws-intro a-' + ['glitch', 'pop', 'rise'][(Math.random() * 3) | 0];
        el.dataset.pos = 't1';
        const span = clamp(spanSec * 0.7, 1.2, 4.5);
        const list = words.map((w, i) => { const s = document.createElement('span'); s.className = 'dws-w'; s.textContent = w; el.appendChild(s); return { el: s, t: (i / words.length) * span, shown: false }; });
        ui.lyr.appendChild(el);
        W8.intro = { el, words: list, start: performance.now() / 1000 };
    }
    function setCountdown(n) {
        if (n === W8.cd) return;
        W8.cd = n;
        if (W8.cdEl) { const old = W8.cdEl; old.classList.add('bye'); setTimeout(() => old.remove(), 450); W8.cdEl = null; }
        if (!n) return;
        const el = document.createElement('div');
        el.className = 'dws-cd';
        el.innerHTML = '<svg viewBox="0 0 100 100"><circle class="trk" cx="50" cy="50" r="44"/><circle class="arc" cx="50" cy="50" r="44"/></svg><b>' + n + '</b><i>' + '<s></s>'.repeat(3) + '</i>';
        el.querySelectorAll('i s').forEach((d, k) => { if (k < n) d.classList.add('on'); });
        ui.fx.appendChild(el);
        W8.cdEl = el;
    }
    function tickWaiting() {
        if (!S.lyrics || L.cur) { if (W8.cd) setCountdown(0); if (W8.intro && L.cur) endIntro(); return; }
        const t = trackTime(), nt = nextLineAt(t);
        if (!Number.isFinite(nt)) { setCountdown(0); return; }
        const gap = nt - t;
        if (S.introPhrase && L.idx < 0 && W8.introKey !== trackKey && gap >= 5 && t > 0.4) { W8.introKey = trackKey; startIntro(gap - 3.4); }
        if (W8.intro) {
            const el = performance.now() / 1000 - W8.intro.start;
            for (const w of W8.intro.words) if (!w.shown && w.t <= el) { w.shown = true; w.el.classList.add('in'); }
            if (gap < 3.5) endIntro();
        }
        setCountdown(S.countdown && gap <= 3.05 && gap > 0.12 ? Math.ceil(gap - 0.05) : 0);
    }

    const VOWELS = /^[аеёиоуыэюяaeiouy]+$/i;
    function parseRepeat(word) {
        const w = word.replace(/^[«"'(\[]+|[»"'.,!?…:;)\]]+$/g, '');
        if (/\*/.test(w)) return null;
        const st = /([а-яёa-z])\1{2,}/i.exec(w);
        if (st && w.indexOf('-') < 0) {
            const v = /[аеёиоуыэюяaeiouy]/i.test(st[1]);
            if (v || st[0].length >= 4) return { kind: 'stretch', rep: st[1], count: st[0].length - 1, vowel: true, lead: false };
        }
        const parts = w.split('-');
        if (parts.length < 2 || parts.some((p) => !p)) return null;
        const lo = parts.map((p) => p.toLowerCase());
        if (lo.every((p) => p === lo[0]) && (lo[0].length >= 3 || parts.length === 2)) return { kind: 'word', rep: parts[0], count: parts.length };
        if (parts.length < 3) return null;
        const tail = lo.slice(1);
        if (tail.every((p) => p === tail[0]) && tail[0].length <= 3) return { kind: 'stretch', rep: parts[1], count: tail.length, vowel: VOWELS.test(tail[0]), lead: false };
        const head = lo.slice(0, -1);
        if (head.every((p) => p === head[0]) && head[0].length <= 3 && lo[lo.length - 1].startsWith(head[0])) return { kind: 'stutter', rep: parts[0], count: head.length, vowel: VOWELS.test(head[0]), lead: true };
        return null;
    }
    const fxTimers = [];
    function clearFx() { while (fxTimers.length) clearTimeout(fxTimers.pop()); if (ui.fx) ui.fx.textContent = ''; }
    function later(fn, ms) { const id = setTimeout(() => { const i = fxTimers.indexOf(id); if (i >= 0) fxTimers.splice(i, 1); fn(); }, ms); fxTimers.push(id); }
    function fxChant(rep, dur) {
        const el = document.createElement('div');
        el.className = 'dws-chant';
        el.textContent = rep.toUpperCase().repeat(Math.max(18, Math.round(60 / rep.length)));
        el.style.animationDuration = Math.max(1.4, dur * 1.3).toFixed(2) + 's';
        ui.fx.appendChild(el);
        later(() => el.remove(), Math.max(1.4, dur * 1.3) * 1000 + 200);
    }
    function fxGlitch(rep, count, dur) {
        const step = clamp(dur / Math.max(1, count), 0.14, 0.55);
        for (let i = 0; i < count; i++) later(() => {
            const el = document.createElement('div');
            el.className = 'dws-gl';
            el.textContent = rep.toUpperCase();
            el.style.setProperty('--x', ((Math.random() - 0.5) * 30).toFixed(1) + 'vw');
            el.style.setProperty('--y', ((Math.random() - 0.5) * 16).toFixed(1) + 'vh');
            el.style.setProperty('--r', ((Math.random() - 0.5) * 14).toFixed(1) + 'deg');
            ui.fx.appendChild(el);
            setTimeout(() => el.remove(), 520);
        }, i * step * 1000);
    }
    const SIDES = [['-70vw', '0', '-14deg'], ['70vw', '0', '14deg'], ['0', '-70vh', '-6deg'], ['0', '70vh', '6deg'], ['-55vw', '-45vh', '-18deg'], ['55vw', '45vh', '18deg']];
    function fxWords(rep, count, dur) {
        const step = clamp(dur / Math.max(1, count), 0.16, 0.5), life = Math.max(1.3, dur + 0.9);
        const order = SIDES.map((x, i) => i).sort(() => Math.random() - 0.5);
        for (let i = 0; i < count; i++) later(() => {
            const el = document.createElement('div'), sd = SIDES[order[i % order.length]];
            const d = Math.max(0.4, life - i * step);
            el.className = 'dws-fly';
            el.textContent = rep.toUpperCase();
            el.style.setProperty('--sx', sd[0]); el.style.setProperty('--sy', sd[1]); el.style.setProperty('--sr', sd[2]);
            el.style.setProperty('--y', (-18 + (i % 4) * 12 + (Math.random() - 0.5) * 4).toFixed(1) + 'vh');
            el.style.setProperty('--x', ((i % 2 ? 1 : -1) * (6 + Math.random() * 10)).toFixed(1) + 'vw');
            el.style.setProperty('--rot', ((Math.random() - 0.5) * 10).toFixed(1) + 'deg');
            el.style.animationDuration = d.toFixed(2) + 's';
            ui.fx.appendChild(el);
            setTimeout(() => el.remove(), d * 1000 + 100);
        }, i * step * 1000);
    }
    function fxRedact() {
        const el = document.createElement('div');
        el.className = 'dws-tape';
        el.style.setProperty('--tr', ((Math.random() < 0.5 ? -1 : 1) * (6 + Math.random() * 8)).toFixed(1) + 'deg');
        el.style.setProperty('--ty', ((Math.random() - 0.5) * 30).toFixed(1) + 'vh');
        el.innerHTML = '<span>' + '█ ЗАСЕКРЕЧЕНО █ ДАННЫЕ УДАЛЕНЫ '.repeat(6) + '</span>';
        ui.fx.appendChild(el);
        later(() => el.remove(), 1300);
    }
    function fxBacking(text, dur) {
        const el = document.createElement('div'), side = Math.random() < 0.5;
        el.className = 'dws-bk';
        el.style.left = side ? (4 + Math.random() * 10) + 'vw' : 'auto';
        el.style.right = side ? 'auto' : (4 + Math.random() * 10) + 'vw';
        el.style.top = (30 + Math.random() * 40).toFixed(1) + 'vh';
        el.style.textAlign = side ? 'left' : 'right';
        el.style.setProperty('--dx', (side ? -1 : 1) * 3 + 'vw');
        const life = clamp(dur + 1.2, 1.4, 3.2);
        for (let i = 0; i < 4; i++) {
            const c = document.createElement('span');
            c.textContent = text; c.style.setProperty('--i', i); c.style.animationDuration = life + 's';
            el.appendChild(c);
        }
        ui.fx.appendChild(el);
        later(() => el.remove(), life * 1000 + 600);
    }
    function triggerFx(w) {
        if (w.cens && S.censorFx) fxRedact();
        if (w.bkText && S.backingFx) fxBacking(w.bkText, w.bkDur || w.dur);
        if (S.smartDirector && w.kw) fxDirector(w.kw);
        const r = w.rp; if (!r || w.runTail || S.chantFx === 4) return;
        if (r.kind === 'word') { fxWords(r.rep, r.count, w.dur); return; }
        const chant = S.chantFx === 2 || (S.chantFx === 1 && !r.lead && r.vowel && (r.count >= 4 || w.dur >= 1.1));
        if (chant) fxChant(r.rep, w.dur); else fxGlitch(r.rep, r.count, w.dur);
    }
    function clearGhost() {
        if (!ui.ghost) return;
        ui.ghost.classList.remove('go'); ui.ghost.classList.add('gone');
        setTimeout(() => { if (ui.ghost.classList.contains('gone')) ui.ghost.textContent = ''; }, 600);
    }
    const MIX_COMPS = ['top', 'stack', 'punch', 'wall', 'kinetic', 'fly3d'];
    let lastMixComp = '', last3dIdx = -1;
    const P3D = [
        [34, 20, -6, 10, 5, -3, -3, -1, 1, -260, -15, 42, 'wall-l'],
        [-34, -20, 6, -10, -5, 3, 3, 1, -1, -260, -15, 42, 'wall-r'],
        [-14, -6, 8, 26, 14, -4, -2, 0, 2, -280, -20, 38, 'wall-u'],
        [14, 6, -8, -24, -12, 4, 2, 0, -2, -280, -20, 38, 'zfront'],
        [-32, -12, 16, 12, 4, -6, -5, -2, 2, -240, -10, 46, 'wall-r'],
        [32, 12, -16, -12, -4, 6, 5, 2, -2, -240, -10, 46, 'wall-l'],
        [-16, -4, 10, 16, 6, -6, -4, 0, 3, -340, -25, 55, 'zfront'],
        [28, 12, -12, -16, -6, 6, -5, -2, 3, -260, -15, 44, 'wall-l'],
    ];
    function dropLine() {
        const c = L.cur; if (!c) return;
        L.cur = null;
        let outCls = 'out-' + OUTS[(Math.random() * OUTS.length) | 0];
        if (c.el.dataset.out3d) outCls = 'out-' + c.el.dataset.out3d;
        c.el.classList.add('out', outCls);
        setTimeout(() => c.el.remove(), 1100);
    }
    function showLine(text, dur, startAt, idx) {
        dropLine();
        const toks = []; let grp = 0;
        text.replace(/\(([^)]*)\)|([^()\s]+)/g, (m, inner, word) => {
            if (inner != null) { const ws = inner.split(/\s+/).filter(Boolean); grp++; ws.forEach((x, k) => toks.push({ w: x, bk: grp, first: k === 0, grpText: inner.trim() })); }
            else toks.push({ w: word });
            return m;
        });
        if (!toks.length) return;
        const words = toks.map((t) => t.w);
        const plan = (S.smartDirector && idx >= 0 && DIR.plan[idx]) ? DIR.plan[idx] : null;
        const anim = plan ? plan.anim : (S.lyricsAnim >= 2 ? ANIMS[S.lyricsAnim - 2] : ANIMS[(Math.random() * ANIMS.length) | 0]);
        const lst = plan ? plan.style : LYR_STYLES[clamp(S.lyricsStyle, 1, LYR_STYLES.length) - 1];
        const el = document.createElement('div');
        const compNames = ['top', 'stack', 'punch', 'karaoke', 'wall', 'kinetic', 'fly3d', 'mix'];
        let mc = '';
        if (plan) {
            mc = plan.comp;
        } else if (S.lyricsLayout === 8) {
            const pool = MIX_COMPS.filter((x) => x !== lastMixComp);
            mc = pool[(Math.random() * pool.length) | 0] || 'top';
            lastMixComp = mc;
        }
        const effComp = plan ? plan.comp : (S.lyricsLayout === 8 ? mc : (compNames[S.lyricsLayout - 1] || 'top'));
        el.className = 'dws-line a-' + anim + ' s-' + lst + (mc ? ' c-' + mc : '') +
            (plan && plan.isChorus ? ' dws-chorus' : '') + (plan && plan.isDrop ? ' dws-drop' : '') +
            (plan && plan.isShout ? ' dws-shout' : '') + (plan && plan.isWhisper ? ' dws-whisper' : '');
        if (mc) el.dataset.comp = mc;
        const align = text.length > 34 ? 1 : [0, 1, 2, 1][L.slot++ % 4];
        el.dataset.pos = 't' + align;
        el.dataset.wall = plan && plan.isQuestion ? 'l' : plan && plan.isAnswer ? 'r' : (L.slot % 2 === 0 ? 'l' : 'r');
        if (effComp === 'kinetic') el.dataset.kin = String(L.slot % 4);
        const ln = text.length;
        const maxWordLen = Math.max(...words.map((w) => w.length));
        let lenScale = ln <= 12 ? 1.12 : ln <= 22 ? 0.96 : ln <= 34 ? 0.78 : ln <= 48 ? 0.62 : 0.50;
        if (effComp === 'punch') {
            lenScale = maxWordLen <= 5 ? 1.0 : clamp(5.8 / maxWordLen, 0.34, 0.95);
        } else if (effComp === 'stack' || (effComp === 'kinetic' && el.dataset.kin === '3')) {
            if (words.length > 4) lenScale = Math.min(lenScale, 4.4 / words.length);
        }
        if (maxWordLen > 12) lenScale = Math.min(lenScale, 11 / maxWordLen);
        el.style.setProperty('--len', lenScale.toFixed(3));
        el.style.setProperty('--rot', effComp !== 'top' ? '0deg' : ((Math.random() - 0.5) * (words.length > 6 ? 2 : 6)).toFixed(2) + 'deg');

        if (plan && (plan.isDrop || plan.isCount) && ui.lyr) {
            fxDirector('shot');
            ui.lyr.style.setProperty('--cam-rx', ((Math.random() * 2 - 1) * 3.5).toFixed(2) + 'deg');
            ui.lyr.style.setProperty('--cam-ry', ((Math.random() * 2 - 1) * 3.5).toFixed(2) + 'deg');
        }

        const use3d = S.stageLayout === 4 || effComp === 'wall' || effComp === 'fly3d' || (effComp === 'kinetic' && (el.dataset.kin === '0' || el.dataset.kin === '1'));
        let px = 50, py = 50;
        if (use3d) {
            let idx3 = (Math.random() * P3D.length) | 0;
            if (idx3 === last3dIdx) idx3 = (idx3 + 1) % P3D.length;
            last3dIdx = idx3;
            const p = P3D[idx3];
            const tz0 = effComp === 'fly3d' ? -360 : p[9], tzm = effComp === 'fly3d' ? -25 : p[10], tz1 = effComp === 'fly3d' ? 58 : p[11];
            const outDir = effComp === 'fly3d' ? 'zfront' : p[12];
            const spreadX = ln > 24 ? 0 : ln > 14 ? 5 : 9;
            px = 50 + (Math.random() * 2 - 1) * spreadX;
            py = ln > 24 ? 50 : (40 + Math.random() * 20);
            el.style.setProperty('--x', px.toFixed(1) + 'vw');
            el.style.setProperty('--y', py.toFixed(1) + 'vh');
            el.style.setProperty('--ry0', p[0] + 'deg'); el.style.setProperty('--rym', p[1] + 'deg'); el.style.setProperty('--ry1', p[2] + 'deg');
            el.style.setProperty('--rx0', p[3] + 'deg'); el.style.setProperty('--rxm', p[4] + 'deg'); el.style.setProperty('--rx1', p[5] + 'deg');
            el.style.setProperty('--rz0', p[6] + 'deg'); el.style.setProperty('--rzm', p[7] + 'deg'); el.style.setProperty('--rz1', p[8] + 'deg');
            el.style.setProperty('--tz0', tz0 + 'px'); el.style.setProperty('--tzm', tzm + 'px'); el.style.setProperty('--tz1', tz1 + 'px');
            el.dataset.out3d = outDir;
        }

        let longest = 0; words.forEach((w, i) => { if (w.length > words[longest].length) longest = i; });
        const rps = words.map((w, i) => (toks[i].bk ? null : parseRepeat(w)));
        const norm = (w) => w.toLowerCase().replace(/[^а-яёa-z0-9]/gi, '');
        const tail = new Array(words.length).fill(false);
        for (let i = 0; i < words.length;) {
            let j = i + 1;
            while (j < words.length && !toks[i].bk && !toks[j].bk && norm(words[j]) && norm(words[j]) === norm(words[i])) j++;
            if (j - i >= 2 && norm(words[i]).length >= 2 && !rps[i]) { rps[i] = { kind: 'word', rep: words[i].replace(/[^а-яёa-z0-9]/gi, ''), count: j - i, run: true }; for (let k = i + 1; k < j; k++) tail[k] = true; }
            i = j;
        }
        const wt = words.map((w, i) => (rps[i] && !rps[i].run ? rps[i].count * 3 + 2 : w.length + 2) * (toks[i].bk ? 0.8 : 1));
        const total = wt.reduce((a, b) => a + b, 0);
        let acc = 0;
        const effMode = plan ? plan.mode : S.lyricsMode;
        const list = words.map((w, i) => {
            const s = document.createElement('span');
            const cens = /\*{2,}/.test(w);
            const kw = S.smartDirector && !toks[i].bk && !cens ? detectTag(w) : '';
            s.className = 'dws-w' + (i === longest && w.length >= 4 && words.length > 1 && !toks[i].bk ? ' big' : '') + (rps[i] ? ' rp' : '') + (toks[i].bk ? ' bk' : '') + (cens ? ' cens' : '') + (kw ? ' kw-' + kw : '');
            if (cens) {
                w.split(/(\*+)/).forEach((seg) => {
                    if (!seg) return;
                    if (seg[0] === '*') { const r = document.createElement('span'); r.className = 'dws-redact'; r.style.setProperty('--n', seg.length); r.innerHTML = '<em>' + (seg.length >= 3 ? 'ЦЕНЗУРА' : '18+') + '</em>'; s.appendChild(r); }
                    else s.appendChild(document.createTextNode(seg));
                });
                const st = document.createElement('span'); st.className = 'dws-stamp'; st.textContent = 'СЕКРЕТНО'; s.appendChild(st);
            } else s.textContent = rps[i] && rps[i].kind === 'word' && !rps[i].run ? w.split('-').join(' ') : w;
            if (effComp === 'stack' || (effComp === 'kinetic' && el.dataset.kin === '3')) {
                s.style.setProperty('--sx', ((i % 2 === 0 ? -1 : 1) * (2 + (i % 3) * 2.2)).toFixed(1) + 'vw');
                s.style.setProperty('--sr', ((i % 2 === 0 ? -1 : 1) * (1.5 + Math.random() * 2)).toFixed(1) + 'deg');
            }
            el.appendChild(s);
            const t = effMode === 2 ? i * 0.045 : (acc / total) * dur * 0.82;
            acc += wt[i];
            const wd = effMode === 2 ? dur * 0.6 : (wt[i] / total) * dur * 0.82;
            const o = { el: s, t, w, shown: false, rp: rps[i], dur: wd, runTail: tail[i], cens, kw };
            if (toks[i].bk && toks[i].first) o.bkText = toks[i].grpText;
            return o;
        });
        list.forEach((o, i) => { if (o.bkText) { let d = 0; for (let k = i; k < list.length && toks[k].bk === toks[i].bk; k++) d += list[k].dur; o.bkDur = d; } });
        list.forEach((o, i) => { if (o.rp && o.rp.run) { let d = 0; for (let k = i; k < i + o.rp.count; k++) d += list[k].dur; o.dur = d; } });
        ui.lyr.appendChild(el);
        if (effComp !== 'punch' && W > 0 && H > 0) {
            const ow = el.offsetWidth, oh = el.offsetHeight;
            const maxW = W * (use3d ? 0.72 : 0.82);
            const maxH = H * (use3d ? 0.62 : (effComp === 'top' && S.stageLayout === 1 ? 0.28 : 0.72));
            let fit = 1;
            if (ow > maxW || oh > maxH) {
                fit = Math.min(maxW / Math.max(1, ow), maxH / Math.max(1, oh));
                el.style.setProperty('--len', Math.max(0.32, lenScale * fit * 0.96).toFixed(3));
            }
            if (use3d) {
                const halfW = (ow * Math.min(1, fit) * 1.15) / 2;
                const halfH = (oh * Math.min(1, fit) * 1.15) / 2;
                const minX = ((halfW + W * 0.08) / W) * 100, maxX = 100 - minX;
                const minY = ((halfH + H * 0.10) / H) * 100, maxY = 100 - minY;
                const cx = minX <= maxX ? clamp(px, minX, maxX) : 50;
                const cy = minY <= maxY ? clamp(py, minY, maxY) : 50;
                el.style.setProperty('--x', cx.toFixed(1) + 'vw');
                el.style.setProperty('--y', cy.toFixed(1) + 'vh');
            }
        }
        L.cur = { el, words: list, start: startAt, nowIdx: -1 };
    }
    let lastLyrP = '';
    function tickLyrics(now) {
        const pStr = A.pulse.toFixed(3);
        if (pStr !== lastLyrP) {
            lastLyrP = pStr;
            ui.lyr.style.setProperty('--p', pStr);
            if (W8.cdEl) ui.fx.style.setProperty('--p', pStr);
        }
        const c = L.cur; if (!c) return;
        const el = now - c.start;
        let last = -1;
        for (let i = 0; i < c.words.length; i++) {
            const w = c.words[i];
            if (!w.shown && w.t <= el) { w.shown = true; w.el.classList.add('in'); if ((w.rp || w.cens || w.bkText || w.kw) && el - w.t < 0.6) triggerFx(w); }
            if (w.shown) last = i;
        }
        if (last !== c.nowIdx) {
            if (c.nowIdx >= 0) { c.words[c.nowIdx].el.classList.remove('now'); c.words[c.nowIdx].el.classList.add('past'); }
            if (last >= 0) {
                c.words[last].el.classList.add('now');
                if (S.ghostWord && S.lyricsMode === 1 && S.lyricsLayout === 1) {
                    const gw = c.words[last];
                    ui.ghost.textContent = gw.cens ? '█████' : gw.rp ? (gw.rp.kind === 'word' ? gw.rp.rep : gw.rp.kind === 'stretch' && gw.w.indexOf('-') < 0 ? gw.w.replace(/([а-яёa-z])\1{2,}/i, '$1') : gw.w.split('-')[gw.rp.lead ? gw.w.split('-').length - 1 : 0]) : gw.w;
                    ui.ghost.classList.remove('go', 'gone'); void ui.ghost.offsetWidth; ui.ghost.classList.add('go');
                }
            }
            c.nowIdx = last;
        }
    }

    /* ═════════════ Видео трека и Stage-цикл ═════════════ */
    const VID = { src: '', state: '—' };
    let vidTimer = 0, inStage = false, trackKey = '', stageSlowT = 0, stageLyrT = 0, stageVidT = 0, lastSProg = -1;
    function fmtTime(sec) {
        if (!Number.isFinite(sec) || sec < 0) return '0:00';
        const m = (sec / 60) | 0, s = (sec % 60) | 0;
        return m + ':' + (s < 10 ? '0' : '') + s;
    }
    function findVideoSrc() {
        const t = curTrack();
        if (t) for (const k of ['backgroundVideoUri', 'backgroundVideoUrl', 'videoUri', 'videoUrl', 'shortVideoUri']) {
            const v = t[k]; if (v && typeof v === 'string') return /^https?:/.test(v) ? v : 'https://' + v.replace(/^\/\//, '');
        }
        for (const v of document.querySelectorAll('video')) {
            if (v === ui.vid) continue;
            const s = v.currentSrc || v.src;
            if (s && /^https?:/.test(s) && (v.videoWidth > 0 || v.closest(SEL.fsModal))) return s;
        }
        return '';
    }
    function updateVideo() {
        if (S.sceneBg < 2 || !inStage) { if (VID.src) { ui.vid.pause(); ui.vid.removeAttribute('src'); ui.vid.load(); VID.src = ''; } html.classList.remove('dws-vid-ok'); return; }
        const s = findVideoSrc();
        if (!s) { VID.state = 'у трека нет видео — показываю обложку'; if (VID.src) { ui.vid.removeAttribute('src'); ui.vid.load(); VID.src = ''; html.classList.remove('dws-vid-ok'); } return; }
        if (s !== VID.src) { VID.src = s; VID.state = 'видео трека'; html.classList.remove('dws-vid-ok'); ui.vid.src = s; ui.vid.play().catch(() => {}); }
    }
    function currentTrackKey() {
        const t = curTrack();
        if (t) return String(t.id || t.realId || '') + '|' + (t.title || '') + '|' + ((t.artists || []).map((a) => a.name).join(','));
        return (P.key || '') + '|' + (P.title || '');
    }
    function onTrackChange(k) {
        trackKey = k;
        L.idx = -1; L.text = ''; L.durs = []; L.lastChange = 0; dropLine(); clearFx(); clearGhost(); waitingDone();
        EXT.key = ''; EXT.lines = null; EXT.acc = 0; EXT.lastWall = 0; noLinesSince = 0;
        DIR.sig = ''; DIR.plan = [];
        for (const t in lastTagFx) delete lastTagFx[t];
        clearTimeout(vidTimer);
        vidTimer = setTimeout(updateVideo, 600);
    }
    function enterStage() {
        html.classList.add('dws-scene');
        placeControls();
        trackKey = currentTrackKey();
        L.openTried = '';
        updateVideo();
    }
    function exitStage() {
        html.classList.remove('dws-scene');
        clearTimeout(vidTimer);
        dropLine(); L.idx = -1; L.text = ''; clearFx(); clearGhost(); waitingDone();
        closeLyricsIfOurs(); updateVideo();
    }
    function checkStage() {
        const s = S.enabled && S.stageEnabled && scene;
        if (s === inStage) return;
        inStage = s; s ? enterStage() : exitStage();
    }
    function stepStage(dt, now) {
        if (now - stageLyrT > 0.045) {
            stageLyrT = now;
            pollLyrics(now);
            tickWaiting();
        }
        if (now - stageSlowT > 0.15) {
            stageSlowT = now;
            const k = currentTrackKey();
            if (k && k !== trackKey) onTrackChange(k);
            if ((stageVidT += 0.15) > 2) { stageVidT = 0; updateVideo(); }
            if (S.stageProgress) {
                const m = playingEl();
                const t = curTrack();
                const dur = m ? m.duration : (t && t.durationMs ? t.durationMs / 1000 : 0);
                const cur = m ? m.currentTime : trackTime();
                const p = dur > 0 ? clamp(cur / dur, 0, 1) : 0;
                const pr = Math.round(p * 1000) / 1000;
                if (pr !== lastSProg) { lastSProg = pr; ui.sProgBar.style.transform = 'scaleX(' + pr + ')'; }
                ui.sProgCur.textContent = fmtTime(cur);
                ui.sProgDur.textContent = fmtTime(dur);
            }
        }
        tickLyrics(now);
    }

    /* ═════════════ Единый цикл rAF и slowTick ═════════════ */
    let vizDirty = true;
    let raf = 0, last = 0, idle = 0, cleaned = false, frames = 0, fpsT = 0, fpsV = 0, skip = 0;

    function frame(ts) {
        if (document.hidden) { raf = 0; return; }
        raf = requestAnimationFrame(frame);
        const cap = S.fps === 2 || prof().cap ? 1000 / 30 : 0;
        if (ts - last < cap - 3) return;
        const dt = Math.min(0.1, (ts - last) / 1000 || 0.016); last = ts;
        const now = ts / 1000;
        if (!fsOpen) updateTilt();
        if (cleaned && !inStage && (skip = (skip + 1) % 12)) return;
        analyse(dt, now);
        if (!A.hasSignal && A.bass < 0.004 && A.kick < 0.01 && !rings.length) {
            idle += dt;
            if (idle > 1.2) {
                if (!cleaned) {
                    resetDom();
                    for (const c of [ui.canvas, ui.parts]) { const g = c.getContext('2d'); g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, c.width, c.height); }
                    ui.aura.style.opacity = '0'; lastAura = 0; glitchT = 0; drawGlitch(0); cleaned = true;
                }
                if (!scene) return;
            }
        } else { idle = 0; cleaned = false; }
        applyDom(now, dt); updateAppBg(dt); draw(dt, now); drawParticles(dt, now);
        if (inStage) stepStage(dt, now);
        frames++;
        if (ts - fpsT > 1000) {
            fpsV = frames; frames = 0; fpsT = ts;
            if (inStage && S.debugHud) stageHud();
            if (inStage && S.controls) updateControls();
        }
    }

    let noSignalFor = 0, warned = false;
    function stageHud() {
        ui.shud.textContent = 'Сцена\nрежим: ' + ['сабвуфер', 'минимал', 'TikTok Edit', '3D-стена', 'VHS/CRT'][clamp(S.stageLayout, 1, 5) - 1] +
            '\nфон: ' + (S.sceneBg >= 2 ? VID.state : 'обложка') +
            '\nтекст: ' + L.source + ', строк: ' + L.count + '\nактивная: ' + (L.idx >= 0 ? L.idx + 1 : '—') + ' — ' + L.method +
            '\nсредняя строка: ' + medianDur().toFixed(1) + ' с\nfps: ' + fpsV;
    }
    function slowTick() {
        if (!S.enabled) return;
        scanElements(); checkTrack(); scanDom();
        let playing = false;
        try { playing = !!(window.pulsesyncApi && window.pulsesyncApi.isPlaying && window.pulsesyncApi.isPlaying()); } catch (e) {}
        if (!playing) playing = mediaEls.some((m) => !m.paused);
        noSignalFor = playing && !A.hasSignal ? noSignalFor + 1 : 0;
        if (noSignalFor > 8 && !warned) { warned = true; toast('DrainWave: не получается поймать звук плеера. Включите «Диагностику» в настройках аддона и пришлите, что в ней написано.'); }
        if (S.debugHud) {
            ui.hud.textContent = 'DrainWave\nисточник: ' + (A.tap ? A.tap.kind + ' ' + A.tap.ctx.sampleRate + ' Гц' : 'нет') +
                '\nанализаторов: ' + taps.length + ', медиа-элементов: ' + mediaEls.length +
                '\nсигнал: ' + (A.hasSignal ? 'есть' : 'нет') + ', бас ' + A.bass.toFixed(2) + ', пульс ' + A.pulse.toFixed(2) + ', удары ' + A.kicks +
                '\nчастиц: ' + PT.list.length + ', панелей: ' + panels.length + (fsModal ? ', полноэкранный плеер' : '') +
                '\nкачается: ' + (quakeEls[0] === document.body ? 'весь интерфейс' : quakeEls.length ? 'контент' + (quakeEls.length > 1 ? ' + плеер' : '') : '—') +
                ', прозрачных блоков: ' + cleared.size + (S.vibeSwap ? ', Моя волна: ' + (swapped.length ? 'обложка сверху' : 'страница не найдена') : '') +
                '\nfps: ' + fpsV + (tapError ? '\nошибка: ' + tapError.slice(0, 120) : '');
        }
    }

    function applySettings(raw) {
        const prev = S; S = readSettings(raw);
        const c = html.classList, on = S.enabled;
        const flags = {
            'dw-on': on, 'dw-quake': on && S.quake, 'dw-glow': on && S.playerGlow, 'dw-aura-on': on && S.aura,
            'dw-btn-on': on && S.showButton, 'dw-hud-on': on && S.debugHud,
            'dw-appbg-on': on && S.appBg,
            'dw-glass': on && S.glass && S.quality !== 3,
            'dw-lg': on && S.glass && S.glassStyle === 2 && S.quality !== 3,
            'dw-lg-refract': on && S.glass && S.glassStyle === 2 && S.glassRefract && S.quality !== 3,
            'dw-glass-blur': on && S.glass && S.glassBlur > 0 && S.quality !== 3,
            'dw-glass-eco': on && S.glass && S.quality === 3,
            'dw-am-fs': on && S.appleMusicFs, 'dw-am-ui': on && S.appleMusicUi,
            'dw-fsbg-canvas': on && S.appleMusicFs && S.fsBgMode >= 2,
            'dws-vblur-0': S.sceneBlur === 0,
            'dw-vibe-swap': on && S.vibeSwap,
            'dw-radius': on && S.radiusOn, 'dw-bd': on && S.borders > 1,
            'dw-bd-main': on && S.borders > 1 && S.bordersMain, 'dw-bd-player': on && S.borders > 1 && S.bordersPlayer,
            'dw-accent': on && S.accentUi, 'dw-logo': on && S.logoAccent,
            'dw-vibe-tint': on && (S.vibeAnim === 2 || S.vibeAnim === 3), 'dw-vibe-hide': on && S.vibeAnim === 4,
            'dw-fs-cover': on && S.fsCoverPulse,
            'dw-fs-lyr-glow': on && S.fsLyricsPulse === 1,
            'dw-fs-lyr-pulse': on && S.fsLyricsPulse === 2,
            'dw-mirror': on && S.mirrorLyrics,
            'dw-prog-on': on && S.progressBg, 'dw-noise-on': on && S.noise > 0,
            // Stage flags
            'dws-on': on && S.stageEnabled, 'dws-lyr-on': on && S.lyrics,
            'dws-ctl-on': on && S.controls, 'dws-hud-on': on && S.debugHud, 'dws-prog-on': on && S.stageProgress,
        };
        for (const k in flags) c.toggle(k, flags[k]);
        for (let i = 1; i <= 5; i++) c.toggle('dw-fs-la-' + i, on && S.fsLyricsAnim === i);
        for (let i = 1; i <= 7; i++) c.toggle('dw-fs-grad-' + i, on && S.appleMusicFs && S.fsBgMode === 1 && S.bgStyle === i);
        c.toggle('dws-src-1', on && S.sceneBg === 1);
        c.toggle('dws-src-2', on && S.sceneBg >= 2);
        c.remove('dws-src-3');
        for (let i = 1; i <= 5; i++) c.toggle('dws-lay-' + i, on && S.stageLayout === i);
        if (S.stageLayout !== 3 && S.stageLayout !== 5 && ui.lyr) ui.lyr.style.removeProperty('--cam-r');
        if (S.stageLayout !== 4 && S.lyricsLayout < 5 && ui.lyr) { ui.lyr.style.removeProperty('--cam-rx'); ui.lyr.style.removeProperty('--cam-ry'); }
        const compNames = ['top', 'stack', 'punch', 'karaoke', 'wall', 'kinetic', 'fly3d', 'mix'];
        compNames.forEach((nm, idx) => ui.lyr.classList.toggle('dws-comp-' + nm, S.lyricsLayout === idx + 1));

        const st = html.style;
        st.setProperty('--dw-glass-blur', S.glassBlur + 'px');
        st.setProperty('--dw-glass-op', String(S.glassOpacity / 100));
        st.setProperty('--dw-r', S.radius + 'px');
        st.setProperty('--dw-noise', String((S.noise / 100) * 0.5));
        st.setProperty('--dw-prog-op', String(S.progressOpacity / 100));
        st.setProperty('--dw-glowc', S.fsGlow === 4 ? 'transparent' : S.fsGlow === 3 ? 'rgba(255,255,255,.85)' : S.fsGlow === 2 ? 'rgba(var(--dw-b),.9)' : 'rgba(var(--dw-a),.95)');
        st.setProperty('--dws-blur', (S.sceneBlur * 0.15).toFixed(1) + 'px');
        st.setProperty('--dws-vblur', S.sceneBlur + 'px');
        st.setProperty('--dws-bg-op', String(clamp(S.bgIntensity, 0, 100) / 100));
        st.setProperty('--dws-sz', String(clamp(S.lyricsSize, 40, 250) / 100));

        if (S.borders === 2) panels.forEach((p) => p.style.removeProperty('--dw-border'));
        ui.canvas.style.opacity = String(clamp(S.vizOpacity, 0, 100) / 100);
        ui.parts.style.opacity = '1';

        if (S.colorSource === 2) applyCustomColor(); else if (prev.colorSource === 2) P.key = ''; else setPalette(P.a, P.b);
        if (prev.quality !== S.quality) resize();
        const bgKeys = ['bgBrightness', 'bgBlur', 'bgSaturate', 'pixelate'];
        if (P.img && bgKeys.some((k) => prev[k] !== S[k])) appBgNewCover(P.img, true);
        if (S.glitch === 0 || !on) { glitchT = 0; clearGlitch(); }
        if (prev.particleBehavior !== S.particleBehavior || prev.particleType !== S.particleType) PT.reset = true;
        if (!S.cover3d) untilt();
        if (!S.quake || prev.quakeNavbar !== S.quakeNavbar) { setQuake(''); quakeEls.forEach((e) => e.classList.remove('dw-qt')); quakeEls = []; }
        if (P.img && (prev.sceneBlur !== S.sceneBlur || prev.sceneBg !== S.sceneBg)) paintBackdrop(P.img);
        if (prev.sceneBg !== S.sceneBg) setTimeout(updateVideo, 0);
        if (prev.fsBgMode !== S.fsBgMode) { fsBg.track = ''; syncFsBg(); }
        if (prev.stageLayout !== S.stageLayout) placeControls();
        if (!S.lyrics) dropLine();
        if (!S.hotkeys && zen) toggleZen(false);

        checkFs(); checkStage(); resetDom(); scanDom();
        if (S.enabled && !raf) { last = 0; raf = requestAnimationFrame(frame); }
        if (!S.enabled) {
            cancelAnimationFrame(raf); raf = 0;
            if (scene) toggleScene(false);
            if (zen) toggleZen(false);
            untilt(); restorePageBackgrounds(); vibeUnswap();
            for (const cv of [ui.canvas, ui.parts]) { const g = cv.getContext('2d'); g.setTransform(1, 0, 0, 1, 0, 0); g.clearRect(0, 0, cv.width, cv.height); }
        }
    }

    function init() {
        buildUi(); setPalette(P.a, P.b);
        const store = (window.pulsesyncApi && window.pulsesyncApi.getSettings && window.pulsesyncApi.getSettings(ADDON)) || { getCurrent: () => ({}), onChange: () => () => {} };
        let cur = {}; try { cur = store.getCurrent() || {}; } catch (e) {}
        applySettings(cur);
        try { store.onChange((s) => applySettings(s)); } catch (e) {}
        setInterval(slowTick, 1000); slowTick();
        setInterval(checkFs, 300);
        window.__drainWave = { A, P, PT, taps, mediaEls, L, act, toggleScene, toggleZen, apply: applySettings, get settings() { return S; } };
        setTimeout(() => {
            const old = [window.__bassQuake && 'BassQuake', window.__bqStage && 'BassQuake Stage', window.__bassQuake2 && 'BassQuake 2'].filter(Boolean);
            if (old.length && S.enabled) toast('DrainWave включает всё сам. Выключите в PulseSync: ' + old.join(', ') + ' — иначе эффекты будут двоиться.');
        }, 4000);
    }
    if (document.body) init(); else document.addEventListener('DOMContentLoaded', init);
})();
