/* BassQuake — аудиовизуализация и «удар сабвуфера» для Яндекс Музыки (PulseSync).
 * Написано с нуля. Весь анализ звука локальный, сети кроме обложек нет. */
(function () {
    'use strict';
    if (window.__bassQuake) return;

    const ADDON = 'BassQuake';
    const html = document.documentElement;
    const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);

    /* ───────────── Настройки ───────────── */
    const DEF = {
        enabled: true, vizMode: 1, vizOpacity: 35, vizSize: 100,
        particles: true, particleDensity: 50,
        quake: true, quakeAmp: 100, shake: true, coverPulse: true, edgeFlash: true,
        sensitivity: 100, smoothing: 40,
        colorSource: 1, customColor: '#8a63b3', aura: true, playerGlow: true,
        showButton: true, fps: 1, quality: 1, debugHud: false,
    };
    let S = { ...DEF };

    function unwrap(entry, fb) {
        if (entry && typeof entry === 'object' && !Array.isArray(entry)) {
            if (typeof entry.value !== 'undefined') return entry.value;
            if (typeof entry.default !== 'undefined') return entry.default;
            return fb;
        }
        return typeof entry !== 'undefined' ? entry : fb;
    }
    function readSettings(raw) {
        const out = {};
        for (const k in DEF) {
            const v = unwrap(raw ? raw[k] : undefined, DEF[k]);
            if (typeof DEF[k] === 'boolean') out[k] = v === true || v === 'true' || v === 1;
            else if (typeof DEF[k] === 'number') { const n = Number(v); out[k] = Number.isFinite(n) ? n : DEF[k]; }
            else out[k] = String(v || DEF[k]);
        }
        return out;
    }

    /* ───────────── Перехват звука ─────────────
     * 1) Web Audio граф плеера: всё, что подключается к выходу, дублируем в свой анализатор.
     * 2) Медиа-элемент плеера: снимаем копию потока через captureStream (на звук не влияет). */
    const taps = [];                 // {a, ctx, kind, buf, time}
    const ctxTaps = new WeakMap();
    const mediaEls = [];             // последние замеченные <audio>/<video>
    const elState = new WeakMap();
    let ownCtx = null, tapError = '';

    function makeAnalyser(ctx, kind) {
        const a = ctx.createAnalyser();
        a.fftSize = 2048; a.smoothingTimeConstant = 0.35; a.minDecibels = -85; a.maxDecibels = -12;
        const tap = { a, ctx, kind, buf: new Uint8Array(a.frequencyBinCount), time: null, bands: null };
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
        if (mediaEls.indexOf(el) !== -1) return;
        mediaEls.push(el);
        if (mediaEls.length > 6) mediaEls.shift();
    }
    try {
        const origPlay = HTMLMediaElement.prototype.play;
        HTMLMediaElement.prototype.play = function () { noteEl(this); return origPlay.apply(this, arguments); };
        // Плеер, созданный до аддона, всё равно постоянно читает эти свойства — так мы его и находим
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
            const tap = makeAnalyser(ownCtx, 'element');
            let src = null;
            const hook = () => {
                if (!stream.getAudioTracks().length) return;
                try { if (src) src.disconnect(); } catch (e) { /* уже отключён */ }
                src = ownCtx.createMediaStreamSource(stream);
                src.connect(tap.a);
            };
            hook();
            stream.addEventListener('addtrack', hook);
        } catch (e) { tapError = String(e); }
    }
    function scanElements() {
        document.querySelectorAll('audio,video').forEach(noteEl);
        for (const el of mediaEls) if (!el.paused && elState.get(el) !== 1) tapElement(el);
        if (ownCtx && ownCtx.state === 'suspended') ownCtx.resume().catch(() => {});
    }

    /* ───────────── Анализ ───────────── */
    const NB = 48;
    const A = {
        tap: null, silent: 9, bass: 0, slow: 0, peak: 0.12, kick: 0, mid: 0, high: 0, pulse: 0,
        lastKick: 0, kicks: 0, bands: new Float32Array(NB), hasSignal: false,
    };
    function bandMap(tap) {
        if (tap.bands) return tap.bands;
        const hz = tap.ctx.sampleRate / tap.a.fftSize, n = tap.a.frequencyBinCount, m = [];
        for (let i = 0; i <= NB; i++) m.push(clamp(Math.round(40 * Math.pow(14000 / 40, i / NB) / hz), 1, n - 1));
        tap.bands = { m, b0: Math.max(1, Math.round(35 / hz)), b1: Math.max(3, Math.round(150 / hz)),
            m0: Math.round(300 / hz), m1: Math.round(2000 / hz), h0: Math.round(4000 / hz), h1: Math.min(n - 1, Math.round(12000 / hz)) };
        return tap.bands;
    }
    const avg = (buf, a, b) => { let s = 0; for (let i = a; i <= b; i++) s += buf[i]; return s / ((b - a + 1) * 255); };
    function energyOf(tap) {
        if (tap.ctx.state === 'closed') return -1;
        tap.a.getByteFrequencyData(tap.buf);
        let s = 0; for (let i = 1; i < 96; i++) s += tap.buf[i];
        return s;
    }
    function analyse(dt, now) {
        let e = A.tap ? energyOf(A.tap) : 0;
        if (e <= 0) {
            A.silent += dt;
            if (A.silent > 0.5 || !A.tap) {
                for (let i = taps.length - 1; i >= 0; i--) {
                    const t = taps[i]; if (t === A.tap) continue;
                    const te = energyOf(t);
                    if (te < 0) { taps.splice(i, 1); continue; }
                    if (te > e) { e = te; A.tap = t; }
                }
            }
        }
        const f = dt * 60;
        A.kick *= Math.exp(-dt / 0.14);
        if (e <= 0 || !A.tap) {
            A.hasSignal = false;
            A.bass *= Math.pow(0.85, f); A.mid *= Math.pow(0.85, f); A.high *= Math.pow(0.85, f);
            for (let i = 0; i < NB; i++) A.bands[i] *= Math.pow(0.85, f);
            A.pulse = Math.min(1, A.bass * 0.55 + A.kick * 0.65);
            return;
        }
        A.silent = 0; A.hasSignal = true;
        const buf = A.tap.buf, B = bandMap(A.tap), sens = S.sensitivity / 100;
        const raw = avg(buf, B.b0, B.b1);
        A.peak = Math.max(A.peak * Math.pow(0.9997, f), raw, 0.12);
        let n = clamp((raw / A.peak) * (0.6 + 0.4 * sens), 0, 1); n *= n;
        A.slow += (n - A.slow) * Math.min(1, dt * 2.5);
        const flux = n - A.slow;
        if (flux > 0.16 / sens && n > 0.22 && now - A.lastKick > 0.13) {
            const k = clamp(0.45 + flux * 1.3, 0, 1);
            A.kick = Math.max(A.kick, k); A.lastKick = now; A.kicks++;
            onKick(k);
        }
        const rel = 0.6 + 0.37 * clamp(S.smoothing, 0, 90) / 90;
        A.bass = n > A.bass ? A.bass + (n - A.bass) * (1 - Math.pow(0.25, f)) : n + (A.bass - n) * Math.pow(rel, f);
        A.mid += (avg(buf, B.m0, B.m1) - A.mid) * Math.min(1, dt * 14);
        A.high += (avg(buf, B.h0, B.h1) - A.high) * Math.min(1, dt * 14);
        for (let i = 0; i < NB; i++) {
            const v = avg(buf, B.m[i], Math.max(B.m[i], B.m[i + 1] - 1)) * (0.75 + i / NB * 0.9);
            A.bands[i] = v > A.bands[i] ? v : A.bands[i] + (v - A.bands[i]) * Math.min(1, dt * 9);
        }
        A.pulse = Math.min(1, A.bass * 0.55 + A.kick * 0.65);
    }

    /* ───────────── Цвета из обложки ───────────── */
    const P = { a: [138, 99, 179], b: [80, 160, 255], img: null, key: '', title: '', artist: '' };
    function hsl2rgb(h, s, l) {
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
    function setPalette(a, b) {
        P.a = a; P.b = b;
        html.style.setProperty('--bq-a', a.join(','));
        html.style.setProperty('--bq-b', b.join(','));
    }
    function paletteFromImage(img) {
        const c = document.createElement('canvas'); c.width = c.height = 48;
        const x = c.getContext('2d', { willReadFrequently: true });
        x.drawImage(img, 0, 0, 48, 48);
        const d = x.getImageData(0, 0, 48, 48).data, HB = 18, w = new Float32Array(HB), hs = new Float32Array(HB);
        for (let i = 0; i < d.length; i += 4) {
            const [h, s, v] = rgbHue(d[i], d[i + 1], d[i + 2]);
            if (s < 0.18 || v < 0.15) continue;
            const bi = Math.min(HB - 1, (h * HB) | 0), wt = s * s * v;
            w[bi] += wt; hs[bi] += h * wt;
        }
        let i1 = -1, i2 = -1;
        for (let i = 0; i < HB; i++) if (i1 < 0 || w[i] > w[i1]) i1 = i;
        if (i1 < 0 || w[i1] < 2) return null;                       // чёрно-белая обложка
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
    function coverUrlOf(track) {
        let u = track && (track.coverUri || track.ogImage || (track.albums && track.albums[0] && track.albums[0].coverUri));
        if (!u) {
            const im = document.querySelector('[class*="PlayerBar"] img[src*="avatars.yandex.net"]');
            return im ? im.src.replace(/\/\d+x\d+$/, '/200x200') : '';
        }
        u = String(u).replace(/%%/g, '200x200');
        return /^https?:/.test(u) ? u : 'https://' + u.replace(/^\/\//, '');
    }
    function checkTrack() {
        let t = null;
        try { t = window.pulsesyncApi && window.pulsesyncApi.getCurrentTrack ? window.pulsesyncApi.getCurrentTrack() : null; } catch (e) { /* нет API */ }
        const url = coverUrlOf(t);
        if (t) {
            P.title = t.title || '';
            P.artist = (t.artists || []).map((x) => x.name).filter(Boolean).join(', ');
            if (ui.title) { ui.tTitle.textContent = P.title; ui.tArtist.textContent = P.artist; }
        }
        if (!url || url === P.key) return;
        P.key = url;
        const img = new Image(); img.crossOrigin = 'anonymous';
        img.onload = () => {
            if (P.key !== url) return;
            P.img = img;
            if (ui.backImg) ui.backImg.style.backgroundImage = 'url("' + url + '")';
            if (S.colorSource === 1) { try { const p = paletteFromImage(img); if (p) setPalette(p[0], p[1]); else applyCustomColor(); } catch (e) { applyCustomColor(); } }
        };
        img.src = url;
    }

    /* ───────────── DOM-слои ───────────── */
    const ui = {};
    function mk(tag, id, parent) { const e = document.createElement(tag); e.id = id; (parent || html).appendChild(e); return e; }
    function buildUi() {
        ui.aura = mk('div', 'bq-aura');
        ui.back = mk('div', 'bq-backdrop'); ui.backImg = mk('div', 'bq-backdrop-img', ui.back);
        ui.canvas = mk('canvas', 'bq-canvas'); ui.g = ui.canvas.getContext('2d');
        ui.edge = mk('div', 'bq-edge');
        ui.title = mk('div', 'bq-title'); ui.tTitle = mk('b', 'bq-t1', ui.title); ui.tArtist = mk('span', 'bq-t2', ui.title);
        ui.btn = mk('button', 'bq-btn'); ui.btn.title = 'BassQuake: сцена (Ctrl+Shift+B)';
        ui.btn.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18"><circle cx="12" cy="12" r="9.5" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="12" r="5.2" fill="none" stroke="currentColor" stroke-width="1.6"/><circle cx="12" cy="12" r="1.8" fill="currentColor"/></svg>';
        ui.btn.addEventListener('click', () => toggleScene());
        ui.back.addEventListener('dblclick', () => toggleScene(false));
        ui.hud = mk('pre', 'bq-hud');
        ui.toast = mk('div', 'bq-toast');
        window.addEventListener('resize', resize);
        window.addEventListener('keydown', (e) => {
            if (e.ctrlKey && e.shiftKey && e.code === 'KeyB') { e.preventDefault(); toggleScene(); }
            else if (e.key === 'Escape' && scene) toggleScene(false);
        }, true);
        resize();
    }
    let W = 0, H = 0, DPR = 1, scene = false;
    function resize() {
        const q = S.quality === 3 ? 0.6 : S.quality === 2 ? 0.8 : 1;
        DPR = Math.min(window.devicePixelRatio || 1, 1.5) * q;
        W = window.innerWidth; H = window.innerHeight;
        ui.canvas.width = Math.round(W * DPR); ui.canvas.height = Math.round(H * DPR);
    }
    function toggleScene(on) {
        scene = typeof on === 'boolean' ? on : !scene;
        html.classList.toggle('bq-scene', scene);
        resetDom();
    }
    let toastT = 0;
    function toast(msg) {
        ui.toast.textContent = msg; ui.toast.classList.add('show');
        clearTimeout(toastT); toastT = setTimeout(() => ui.toast.classList.remove('show'), 7000);
    }

    /* ───────────── Эффекты на интерфейсе (только transform/opacity) ───────────── */
    let covers = [], lastT = '', lastEdge = -1, lastAura = -1;
    function findCovers() {
        covers = Array.from(document.querySelectorAll(
            '[class*="PlayerBar"] img[src*="avatars.yandex.net"],[class*="FullscreenPlayer"] img[src*="avatars.yandex.net"]')).slice(0, 4);
    }
    function resetDom() {
        document.body.style.transform = ''; lastT = '';
        for (const c of covers) c.style.transform = '';
        ui.edge.style.opacity = '0'; lastEdge = 0;
    }
    function applyDom(now) {
        const amp = S.quakeAmp / 100;
        if (S.quake && !scene) {
            const z = 1 + A.pulse * 0.016 * amp;
            const k = S.shake ? A.kick * A.kick * amp * 5 : 0;
            const t = k > 0.05 || z > 1.0004
                ? 'translate3d(' + (Math.sin(now * 83) * k).toFixed(1) + 'px,' + (Math.cos(now * 97) * k).toFixed(1) + 'px,0) scale(' + z.toFixed(4) + ')' : '';
            if (t !== lastT) { document.body.style.transform = t; lastT = t; }
        }
        if (S.coverPulse && !scene) {
            const s = 'scale(' + (1 + A.pulse * 0.07 * amp).toFixed(3) + ')';
            for (const c of covers) c.style.transform = s;
        }
        const e = S.edgeFlash ? Math.round(clamp(A.kick * 0.75 + A.bass * 0.12, 0, 1) * 50) / 50 : 0;
        if (e !== lastEdge) { ui.edge.style.opacity = e; lastEdge = e; }
        if (S.aura) {
            const a = Math.round((0.08 + A.bass * 0.22 + A.mid * 0.1) * 50) / 50;
            if (a !== lastAura) { ui.aura.style.opacity = a; lastAura = a; }
        }
        if (scene) ui.backImg.style.transform = 'scale(' + (1.25 + A.pulse * 0.07).toFixed(3) + ')';
    }

    /* ───────────── Канвас ───────────── */
    const rings = [], parts = [];
    const rgba = (c, a) => 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + a.toFixed(3) + ')';
    function onKick(k) {
        if (rings.length < 10) rings.push({ r: 1, v: 0.9 + k * 1.6, a: 0.35 + k * 0.6, w: 2 + k * 7 });
        for (const p of parts) p.v += k * (0.5 + Math.random()) * 1.4;
    }
    function syncParticles() {
        const want = S.particles ? Math.round(S.particleDensity * (S.quality === 3 ? 0.6 : S.quality === 2 ? 1 : 1.8)) : 0;
        while (parts.length > want) parts.pop();
        while (parts.length < want) parts.push({ ang: Math.random() * 6.283, d: Math.random(), v: 0, s: 0.6 + Math.random() * 2, base: 0.02 + Math.random() * 0.05, c: Math.random() < 0.5 });
    }
    function drawSub(g, cx, cy, R, dt) {
        const e = A.pulse, maxR = Math.hypot(W, H) * 0.6;
        // ударные волны
        for (let i = rings.length - 1; i >= 0; i--) {
            const r = rings[i]; r.r += r.v * dt * 1.6; r.a *= Math.exp(-dt * 1.9);
            const rad = R * r.r;
            if (r.a < 0.02 || rad > maxR) { rings.splice(i, 1); continue; }
            g.lineWidth = r.w * (1 + r.r * 0.4); g.strokeStyle = rgba(i % 2 ? P.b : P.a, r.a);
            g.beginPath(); g.arc(cx, cy, rad, 0, 6.2832); g.stroke();
        }
        // частицы: разлетаются от мембраны на каждом ударе
        if (parts.length) {
            for (let pass = 0; pass < 2; pass++) {
                g.fillStyle = rgba(pass ? P.b : P.a, 0.75);
                for (const p of parts) {
                    if (p.c !== !!pass) continue;
                    p.d += (p.base + p.v) * dt; p.v *= Math.exp(-dt * 3.2);
                    if (p.d > 1) { p.d = 0.02; p.ang = Math.random() * 6.283; p.v = 0; }
                    const rad = R * 1.1 + p.d * (maxR - R), s = p.s * (0.6 + p.d);
                    g.globalAlpha = Math.min(1, p.d * 4) * (1 - p.d) * (0.35 + A.bass * 0.65);
                    g.fillRect(cx + Math.cos(p.ang) * rad, cy + Math.sin(p.ang) * rad, s, s);
                }
            }
            g.globalAlpha = 1;
        }
        // спектр вокруг динамика (зеркально, бас внизу)
        const n = S.quality === 3 ? 24 : NB, r0 = R * (1.12 + e * 0.1);
        g.lineCap = 'round';
        for (let layer = 0; layer < 2; layer++) {
            g.lineWidth = layer ? Math.max(1.5, R * 0.022) : Math.max(4, R * 0.06);
            g.strokeStyle = layer ? rgba(P.b, 0.95) : rgba(P.a, 0.22);
            g.beginPath();
            for (let i = 0; i < n; i++) {
                const v = A.bands[Math.floor(i * NB / n)], len = R * (0.03 + v * v * 1.15);
                for (let side = -1; side <= 1; side += 2) {
                    const ang = Math.PI / 2 + side * ((i + 0.5) / n) * Math.PI, c = Math.cos(ang), s = Math.sin(ang);
                    g.moveTo(cx + c * r0, cy + s * r0); g.lineTo(cx + c * (r0 + len), cy + s * (r0 + len));
                }
            }
            g.stroke();
        }
        // корпус и диффузор
        g.lineWidth = R * 0.07; g.strokeStyle = rgba(P.a, 0.55 + A.kick * 0.45);
        g.beginPath(); g.arc(cx, cy, R * 1.02, 0, 6.2832); g.stroke();
        const cone = R * (0.9 + e * 0.08);
        const gr = g.createRadialGradient(cx, cy, cone * 0.2, cx, cy, cone);
        gr.addColorStop(0, rgba(P.a, 0.10 + e * 0.35)); gr.addColorStop(0.75, 'rgba(8,8,12,0.82)'); gr.addColorStop(1, rgba(P.b, 0.35));
        g.fillStyle = gr; g.beginPath(); g.arc(cx, cy, cone, 0, 6.2832); g.fill();
        g.lineWidth = 1.5;
        for (let i = 1; i <= 3; i++) {
            g.strokeStyle = rgba(P.b, 0.10 + e * 0.25);
            g.beginPath(); g.arc(cx, cy, cone * (0.55 + i * 0.12 + e * 0.03 * i), 0, 6.2832); g.stroke();
        }
        // пылезащитный колпачок — обложка трека, «выталкивается» басом
        const cap = R * (0.42 + e * 0.16);
        g.save(); g.beginPath(); g.arc(cx, cy, cap, 0, 6.2832); g.clip();
        if (P.img) g.drawImage(P.img, cx - cap, cy - cap, cap * 2, cap * 2);
        else { g.fillStyle = rgba(P.a, 0.6); g.fillRect(cx - cap, cy - cap, cap * 2, cap * 2); }
        g.fillStyle = 'rgba(255,255,255,' + (A.kick * 0.22).toFixed(3) + ')'; g.fillRect(cx - cap, cy - cap, cap * 2, cap * 2);
        g.restore();
        g.lineWidth = Math.max(2, R * 0.025); g.strokeStyle = rgba(P.b, 0.85);
        g.beginPath(); g.arc(cx, cy, cap, 0, 6.2832); g.stroke();
    }
    function drawBars(g) {
        const n = S.quality === 3 ? 24 : NB, total = n * 2, bw = W / total, maxH = H * 0.36 * (S.vizSize / 100);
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
        for (let layer = 0; layer < 2; layer++) {
            g.lineWidth = layer ? 2 : 7; g.strokeStyle = layer ? rgba(P.b, 0.95) : rgba(P.a, 0.3);
            g.beginPath();
            for (let i = 0; i <= N; i++) {
                const v = (tap.time[Math.floor((i % N) * step)] - 128) / 128, ang = (i / N) * 6.2832 - 1.5708;
                const r = base + v * R * 0.7;
                if (i) g.lineTo(cx + Math.cos(ang) * r, cy + Math.sin(ang) * r); else g.moveTo(cx + Math.cos(ang) * r, cy + Math.sin(ang) * r);
            }
            g.closePath(); g.stroke();
        }
    }
    function draw(dt, now) {
        const g = ui.g;
        g.setTransform(DPR, 0, 0, DPR, 0, 0); g.clearRect(0, 0, W, H);
        const mode = S.vizMode;
        if (mode === 4 && !scene) return;
        let cx = W / 2, cy = H / 2;
        if (scene && S.shake) { const k = A.kick * A.kick * (S.quakeAmp / 100) * 7; cx += Math.sin(now * 83) * k; cy += Math.cos(now * 97) * k; }
        const R = Math.min(W, H) * (scene ? 0.2 : 0.15 * S.vizSize / 100);
        if (mode === 2) drawBars(g);
        else if (mode === 3) drawScope(g, cx, cy, R);
        else drawSub(g, cx, cy, R, dt);
    }

    /* ───────────── Цикл ───────────── */
    let raf = 0, last = 0, idle = 0, cleaned = false, frames = 0, fpsT = 0, fpsV = 0, skip = 0;
    function frame(ts) {
        raf = requestAnimationFrame(frame);
        const minDt = S.fps === 2 ? 1000 / 30 : 0;
        if (ts - last < minDt - 3) return;
        const dt = Math.min(0.1, (ts - last) / 1000 || 0.016); last = ts;
        const now = ts / 1000;
        if (cleaned && (skip = (skip + 1) % 12)) return;             // простой: проверяем звук ~5 раз/с
        analyse(dt, now);
        if (!A.hasSignal && A.bass < 0.004 && A.kick < 0.01 && !rings.length) {
            idle += dt;
            if (idle > 1.2) { if (!cleaned) { resetDom(); ui.g.setTransform(1, 0, 0, 1, 0, 0); ui.g.clearRect(0, 0, ui.canvas.width, ui.canvas.height); ui.aura.style.opacity = '0'; lastAura = 0; cleaned = true; } if (!scene) return; }
        } else { idle = 0; cleaned = false; }
        applyDom(now); draw(dt, now);
        frames++; if (ts - fpsT > 1000) { fpsV = frames; frames = 0; fpsT = ts; }
    }
    let noSignalFor = 0, warned = false;
    function slowTick() {
        if (!S.enabled) return;
        scanElements(); checkTrack(); findCovers();
        let playing = false;
        try { playing = !!(window.pulsesyncApi && window.pulsesyncApi.isPlaying && window.pulsesyncApi.isPlaying()); } catch (e) { /* нет API */ }
        if (!playing) playing = mediaEls.some((m) => !m.paused);
        noSignalFor = playing && !A.hasSignal ? noSignalFor + 1 : 0;
        if (noSignalFor > 8 && !warned) { warned = true; toast('BassQuake: не получается поймать звук плеера. Включите «Диагностику» в настройках аддона и пришлите, что в ней написано.'); }
        if (S.debugHud) {
            ui.hud.textContent = 'BassQuake\nисточник: ' + (A.tap ? A.tap.kind + ' ' + A.tap.ctx.sampleRate + ' Гц' : 'нет') +
                '\nанализаторов: ' + taps.length + ', медиа-элементов: ' + mediaEls.length +
                '\nсигнал: ' + (A.hasSignal ? 'есть' : 'нет') + ', бас ' + A.bass.toFixed(2) + ', удары ' + A.kicks +
                '\nfps: ' + fpsV + (tapError ? '\nошибка: ' + tapError.slice(0, 120) : '');
        }
    }

    function applySettings(raw) {
        const prev = S; S = readSettings(raw);
        const c = html.classList;
        c.toggle('bq-on', S.enabled); c.toggle('bq-quake', S.enabled && S.quake); c.toggle('bq-glow', S.enabled && S.playerGlow);
        c.toggle('bq-aura-on', S.enabled && S.aura); c.toggle('bq-btn-on', S.enabled && S.showButton); c.toggle('bq-hud-on', S.enabled && S.debugHud);
        ui.canvas.style.opacity = String(clamp(S.vizOpacity, 0, 100) / 100);
        if (S.colorSource === 2) applyCustomColor(); else if (prev.colorSource === 2) P.key = '';
        if (prev.quality !== S.quality) resize();
        syncParticles(); resetDom();
        if (S.enabled && !raf) raf = requestAnimationFrame(frame);
        if (!S.enabled) { cancelAnimationFrame(raf); raf = 0; if (scene) toggleScene(false); ui.g.setTransform(1, 0, 0, 1, 0, 0); ui.g.clearRect(0, 0, ui.canvas.width, ui.canvas.height); }
    }

    function init() {
        buildUi(); setPalette(P.a, P.b);
        const store = (window.pulsesyncApi && window.pulsesyncApi.getSettings && window.pulsesyncApi.getSettings(ADDON)) || { getCurrent: () => ({}), onChange: () => () => {} };
        let cur = {}; try { cur = store.getCurrent() || {}; } catch (e) { /* настройки по умолчанию */ }
        applySettings(cur);
        try { store.onChange((s) => applySettings(s)); } catch (e) { /* без живого обновления */ }
        setInterval(slowTick, 1000); slowTick();
        window.__bassQuake = { A, P, taps, mediaEls, toggleScene, get settings() { return S; } };
    }
    if (document.body) init(); else document.addEventListener('DOMContentLoaded', init);
})();
