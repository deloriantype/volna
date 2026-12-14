/* BassQuake Stage — надстройка над сценой BassQuake.
 * Кнопки управления на обложке, свой генеративный фон для каждого трека,
 * текст песни по словам с анимациями. BassQuake не изменяется: аддон только
 * читает его данные (window.__bassQuake) и рисует свои слои. */
(function () {
    'use strict';
    if (window.__bqStage) return;

    const ADDON = 'BassQuake Stage';
    const html = document.documentElement;
    const clamp = (v, a, b) => (v < a ? a : v > b ? b : v);
    const ZERO = { bass: 0, kick: 0, pulse: 0, mid: 0, high: 0, bands: new Float32Array(48) };
    const BQ = () => window.__bassQuake || null;
    const audio = () => (BQ() && BQ().A) || ZERO;

    /* ───────────── Настройки ───────────── */
    const DEF = {
        enabled: true, bg: true, bgStyle: 1, bgIntensity: 85,
        lyrics: true, lyricsMode: 1, lyricsAnim: 1, lyricsSize: 100, ghostWord: true, autoOpenLyrics: true,
        controls: true, debug: false,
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
            else { const n = Number(v); o[k] = Number.isFinite(n) ? n : DEF[k]; }
        }
        return o;
    }

    /* ───────────── Цвета и случайность по треку ───────────── */
    function hash(str) { let h = 2166136261; for (let i = 0; i < str.length; i++) { h ^= str.charCodeAt(i); h = Math.imul(h, 16777619); } return h >>> 0; }
    function prng(seed) {
        let a = seed || 1;
        return () => { a |= 0; a = (a + 0x6D2B79F5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
    }
    function rgb2hsl(c) {
        const r = c[0] / 255, g = c[1] / 255, b = c[2] / 255, mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2;
        if (mx === mn) return [0, 0, l];
        const d = mx - mn, s = l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn);
        let h = mx === r ? (g - b) / d + (g < b ? 6 : 0) : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
        return [h / 6, s, l];
    }
    function hsl2rgb(h, s, l) {
        h = ((h % 1) + 1) % 1;
        const k = (n) => (n + h * 12) % 12, a = s * Math.min(l, 1 - l);
        const f = (n) => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1))));
        return [f(0), f(8), f(4)];
    }
    const rgba = (c, a) => 'rgba(' + c[0] + ',' + c[1] + ',' + c[2] + ',' + (a < 0 ? 0 : a > 1 ? 1 : a).toFixed(3) + ')';
    const pal = { a: [138, 99, 179], b: [80, 160, 255], c: [255, 90, 160], base: [10, 8, 18] };
    function updatePalette(rnd) {
        const p = BQ() && BQ().P;
        if (p && p.a) { pal.a = p.a; pal.b = p.b; }
        const [h, s] = rgb2hsl(pal.a), shift = rnd ? (rnd() < 0.5 ? 0.33 : -0.28) : 0.33;
        pal.c = hsl2rgb(h + shift, Math.max(0.6, s), 0.6);
        pal.base = hsl2rgb(h, 0.45, 0.045);
    }

    /* ───────────── Генеративный фон ───────────── */
    const STYLES = ['nebula', 'aurora', 'tunnel', 'terrain', 'warp', 'synth'];
    const STYLE_RU = { nebula: 'туманность', aurora: 'сияние', tunnel: 'тоннель', terrain: 'горы спектра', warp: 'гиперпрыжок', synth: 'ретро-закат' };
    const RES = { nebula: 0.28, aurora: 0.4, tunnel: 0.6, terrain: 0.6, warp: 0.6, synth: 0.6 };
    const bg = { style: 'nebula', st: null, t: 0, phase: 0, w: 0, h: 0, seed: 0 };

    function initStyle(style, rnd) {
        const st = {};
        if (style === 'nebula') {
            st.blobs = [];
            for (let i = 0; i < 7; i++) st.blobs.push({ x: rnd(), y: rnd(), r: 0.25 + rnd() * 0.3, fx: 0.05 + rnd() * 0.12, fy: 0.05 + rnd() * 0.12, ph: rnd() * 6.28, c: i % 3 });
        } else if (style === 'aurora') {
            st.rib = [];
            const n = 3 + ((rnd() * 2) | 0);
            for (let i = 0; i < n; i++) st.rib.push({ y0: 0.2 + rnd() * 0.6, amp: 0.05 + rnd() * 0.1, f1: 0.6 + rnd() * 1.4, f2: 1.5 + rnd() * 2.5, sp: 0.15 + rnd() * 0.35, ph: rnd() * 6.28, c: i % 3 });
        } else if (style === 'tunnel') {
            st.sides = 3 + ((rnd() * 6) | 0); st.rot = (rnd() - 0.5) * 0.6; st.twist = (rnd() - 0.5) * 0.5; st.n = 16;
        } else if (style === 'terrain') {
            st.f1 = 10 + rnd() * 14; st.f2 = 30 + rnd() * 25; st.rows = 26;
        } else if (style === 'warp') {
            st.stars = [];
            for (let i = 0; i < 320; i++) st.stars.push({ x: rnd() * 2 - 1, y: rnd() * 2 - 1, z: rnd(), c: i % 3 });
        } else if (style === 'synth') {
            st.mtn = []; for (let i = 0; i <= 14; i++) st.mtn.push(0.25 + rnd() * 0.75);
            st.sunY = 0.4 + rnd() * 0.08;
        }
        return st;
    }
    const col = (i) => (i === 0 ? pal.a : i === 1 ? pal.b : pal.c);

    function drawBg(g, w, h, dt, A) {
        const t = (bg.t += dt), st = bg.st;
        g.globalCompositeOperation = 'source-over';
        if (bg.style === 'nebula') {
            const gr = g.createLinearGradient(0, 0, w, h);
            gr.addColorStop(0, rgba(pal.base, 1)); gr.addColorStop(1, rgba(hsl2rgb(rgb2hsl(pal.b)[0], 0.5, 0.06), 1));
            g.fillStyle = gr; g.fillRect(0, 0, w, h);
            g.globalCompositeOperation = 'lighter';
            const M = Math.max(w, h);
            st.blobs.forEach((b, i) => {
                const x = (b.x + 0.2 * Math.sin(t * b.fx + b.ph)) * w, y = (b.y + 0.2 * Math.cos(t * b.fy + b.ph * 1.3)) * h;
                const r = b.r * M * (1 + A.bass * 0.3 + (i === 0 ? A.kick * 0.25 : 0));
                const rg = g.createRadialGradient(x, y, 0, x, y, r);
                rg.addColorStop(0, rgba(col(b.c), 0.42 + A.mid * 0.3)); rg.addColorStop(1, rgba(col(b.c), 0));
                g.fillStyle = rg; g.fillRect(0, 0, w, h);
            });
        } else if (bg.style === 'aurora') {
            g.fillStyle = rgba(pal.base, 1); g.fillRect(0, 0, w, h);
            g.globalCompositeOperation = 'lighter'; g.lineCap = 'round';
            for (const r of st.rib) {
                const lg = g.createLinearGradient(0, 0, w, 0);
                lg.addColorStop(0, rgba(col(r.c), 0)); lg.addColorStop(0.3, rgba(col(r.c), 1)); lg.addColorStop(0.7, rgba(col((r.c + 1) % 3), 1)); lg.addColorStop(1, rgba(col((r.c + 1) % 3), 0));
                g.strokeStyle = lg;
                for (const [wd, al] of [[0.16, 0.07], [0.07, 0.14], [0.015, 0.6]]) {
                    g.lineWidth = h * wd * (1 + A.bass * 0.7); g.globalAlpha = al;
                    g.beginPath();
                    for (let i = 0; i <= 48; i++) {
                        const u = i / 48, x = u * w;
                        const y = h * (r.y0 + r.amp * Math.sin(u * r.f1 * 6.28 + t * r.sp + r.ph) + r.amp * 0.5 * Math.sin(u * r.f2 * 6.28 - t * r.sp * 1.4)
                            + A.bass * 0.05 * Math.sin(u * 9 + t * 3 + r.ph));
                        i ? g.lineTo(x, y) : g.moveTo(x, y);
                    }
                    g.stroke();
                }
            }
            g.globalAlpha = 1;
        } else if (bg.style === 'tunnel') {
            g.fillStyle = rgba(pal.base, 0.3); g.fillRect(0, 0, w, h);
            bg.phase += dt * (0.18 + A.bass * 0.7 + A.kick * 1.6);
            const cx = w / 2, cy = h / 2, M = Math.max(w, h) * 0.95;
            g.globalCompositeOperation = 'lighter';
            for (let i = 0; i < st.n; i++) {
                const d = ((i + bg.phase) % st.n) / st.n, size = Math.pow(d, 2.2) * M, rot = t * st.rot + (i - bg.phase) * st.twist;
                g.strokeStyle = rgba(col(i % 3), d * 0.9); g.lineWidth = 1 + d * 7 * (w / 1000);
                g.beginPath();
                for (let k = 0; k <= st.sides; k++) {
                    const a = rot + (k / st.sides) * 6.2832, x = cx + Math.cos(a) * size, y = cy + Math.sin(a) * size;
                    k ? g.lineTo(x, y) : g.moveTo(x, y);
                }
                g.stroke();
            }
        } else if (bg.style === 'terrain') {
            g.fillStyle = rgba(pal.base, 1); g.fillRect(0, 0, w, h);
            const N = st.rows, B = A.bands, nb = B.length;
            for (let r = 0; r < N; r++) {
                const k = r / N, py = h * (0.3 + Math.pow(k, 1.5) * 0.78), amp = h * 0.24 * (0.3 + k * 0.7);
                g.beginPath(); g.moveTo(0, h);
                for (let i = 0; i <= 64; i++) {
                    const u = i / 64, env = Math.exp(-Math.pow((u - 0.5) / 0.2, 2));
                    const bi = Math.min(nb - 1, (Math.abs(u - 0.5) * 2 * (nb - 1)) | 0);
                    const nz = Math.sin(u * st.f1 + r * 1.7 + t * 0.8) * 0.5 + Math.sin(u * st.f2 - t * 1.2 + r) * 0.25;
                    const y = py - env * (0.12 + B[bi] * 1.1 + nz * 0.25) * amp - (1 - env) * (nz + 0.5) * amp * 0.06;
                    g.lineTo(u * w, y);
                }
                g.lineTo(w, h); g.closePath();
                g.fillStyle = rgba(pal.base, 1); g.fill();
                const c = k < 0.5 ? pal.c : pal.b;
                g.strokeStyle = rgba(c, 0.25 + k * 0.75); g.lineWidth = 1 + k * 1.6 * (w / 900); g.stroke();
            }
        } else if (bg.style === 'warp') {
            g.fillStyle = rgba(pal.base, 0.35); g.fillRect(0, 0, w, h);
            const sp = 0.12 + A.bass * 1.1 + A.kick * 2.2, cx = w / 2, cy = h / 2, sc = Math.max(w, h) * 0.5;
            g.globalCompositeOperation = 'lighter'; g.lineCap = 'round';
            for (const s of st.stars) {
                const z0 = s.z; s.z -= sp * dt;
                if (s.z <= 0.03) { s.z = 1; s.x = Math.random() * 2 - 1; s.y = Math.random() * 2 - 1; continue; }
                const x1 = cx + (s.x / z0) * sc, y1 = cy + (s.y / z0) * sc, x2 = cx + (s.x / s.z) * sc, y2 = cy + (s.y / s.z) * sc;
                g.strokeStyle = rgba(col(s.c), 1 - s.z); g.lineWidth = (1 - s.z) * 3 * (w / 900);
                g.beginPath(); g.moveTo(x1, y1); g.lineTo(x2, y2); g.stroke();
            }
        } else if (bg.style === 'synth') {
            const hz = h * 0.6;
            const sky = g.createLinearGradient(0, 0, 0, hz);
            sky.addColorStop(0, rgba(pal.base, 1)); sky.addColorStop(1, rgba(hsl2rgb(rgb2hsl(pal.c)[0], 0.6, 0.22), 1));
            g.fillStyle = sky; g.fillRect(0, 0, w, hz);
            const cy = h * st.sunY, r = h * 0.2 * (1 + A.bass * 0.07);
            const sg = g.createLinearGradient(0, cy - r, 0, cy + r);
            sg.addColorStop(0, rgba(pal.b, 1)); sg.addColorStop(1, rgba(pal.c, 1));
            g.fillStyle = sg; g.beginPath(); g.arc(w / 2, cy, r, 0, 6.2832); g.fill();
            g.fillStyle = sky;
            for (let k = 0; k < 7; k++) { const y = cy + r * (0.05 + k * 0.14) + ((t * 6) % (r * 0.14)); g.fillRect(w / 2 - r, y, r * 2, r * 0.018 * (k + 1)); }
            g.beginPath(); g.moveTo(0, hz);
            st.mtn.forEach((m, i) => g.lineTo((i / (st.mtn.length - 1)) * w, hz - m * h * 0.11 * (Math.abs(i / (st.mtn.length - 1) - 0.5) * 1.6 + 0.2)));
            g.lineTo(w, hz); g.closePath(); g.fillStyle = 'rgb(6,5,12)'; g.fill();
            g.strokeStyle = rgba(pal.b, 0.5); g.lineWidth = 1.5; g.stroke();
            g.fillStyle = 'rgb(6,5,12)'; g.fillRect(0, hz, w, h - hz);
            bg.phase += dt * (0.5 + A.bass * 2 + A.kick * 3);
            g.globalCompositeOperation = 'lighter';
            for (const [lw, al] of [[6, 0.15], [1.6, 0.85]]) {
                g.strokeStyle = rgba(pal.c, al * (0.7 + A.bass * 0.3)); g.lineWidth = lw * (w / 1200);
                g.beginPath();
                for (let i = 0; i < 16; i++) { const d = ((i + bg.phase) % 16) / 16, y = hz + (h - hz) * Math.pow(d, 2.3); g.moveTo(0, y); g.lineTo(w, y); }
                for (let k = -16; k <= 16; k++) { g.moveTo(w / 2 + k * w * 0.012, hz); g.lineTo(w / 2 + k * w * 0.12, h); }
                g.stroke();
            }
        }
        g.globalCompositeOperation = 'source-over';
    }

    function setStyleForTrack(key) {
        bg.seed = hash(key || 'x');
        const rnd = prng(bg.seed);
        const pick = S.bgStyle >= 2 ? STYLES[S.bgStyle - 2] : STYLES[(rnd() * STYLES.length) | 0];
        bg.style = pick || 'nebula';
        updatePalette(rnd);
        bg.st = initStyle(bg.style, rnd);
        bg.t = rnd() * 100; bg.phase = 0;
        resizeBg();
    }
    function resizeBg() {
        if (!ui.bg) return;
        const s = RES[bg.style] || 0.5;
        bg.w = Math.max(64, Math.round(window.innerWidth * s)); bg.h = Math.max(64, Math.round(window.innerHeight * s));
        ui.bg.width = bg.w; ui.bg.height = bg.h;
    }

    /* ───────────── Кнопки плеера ───────────── */
    function findBtn(id) {
        const sel = '[data-test-id="' + id + '"]';
        const root = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP"]') || document.querySelector('[data-test-id="PLAYER_BAR"]');
        return (root && root.querySelector(sel)) || document.querySelector('[data-test-id="FULLSCREEN_PLAYER_MODAL"] ' + sel) || null;
    }
    function press(id) { const b = findBtn(id); if (b && !b.disabled) { b.click(); return true; } return false; }
    const act = {
        prev: () => press('PREVIOUS_TRACK_BUTTON'),
        next: () => press('NEXT_TRACK_BUTTON'),
        play: () => press('PAUSE_BUTTON') || press('PLAY_BUTTON'),
        like: () => press('LIKE_BUTTON'),
    };
    const ICON = {
        prev: '<svg viewBox="0 0 24 24"><path d="M6 5h2v14H6zM20 5v14L9 12z" fill="currentColor"/></svg>',
        next: '<svg viewBox="0 0 24 24"><path d="M16 5h2v14h-2zM4 5v14l11-7z" fill="currentColor"/></svg>',
        play: '<svg viewBox="0 0 24 24"><path d="M7 4v16l13-8z" fill="currentColor"/></svg>',
        pause: '<svg viewBox="0 0 24 24"><path d="M6 4h4.5v16H6zM13.5 4H18v16h-4.5z" fill="currentColor"/></svg>',
        like: '<svg viewBox="0 0 24 24"><path d="M12 20.5s-7.5-4.6-9.3-9.2C1.4 8 3.4 4.5 7 4.5c2.1 0 3.6 1.2 5 3 1.4-1.8 2.9-3 5-3 3.6 0 5.6 3.5 4.3 6.8-1.8 4.6-9.3 9.2-9.3 9.2z" fill="none" stroke="currentColor" stroke-width="1.8"/></svg>',
    };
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
        const W = window.innerWidth, H = window.innerHeight, R = Math.min(W, H) * 0.2, r = R * 0.62;
        Object.assign(ui.ctl.style, { left: W / 2 - r + 'px', top: H / 2 - r + 'px', width: r * 2 + 'px', height: r * 2 + 'px' });
        ui.ctl.style.setProperty('--r', r + 'px');
    }

    /* ───────────── Текст песни ───────────── */
    const ACTIVE_RE = /(?:^|[\s_-])(?:active|current|highlighted|playing|selected)(?:[\s_-]|$)/i;
    const L = { method: 'нет', count: 0, idx: -1, text: '', cur: null, lastChange: 0, durs: [], openedByUs: false, openTried: '', wasFs: false, slot: 0 };
    const lineEls = () => document.querySelectorAll('[data-test-id="SYNC_LYRICS_LINE"]');
    function lineText(el) { return (el.textContent || '').replace(/\s+/g, ' ').trim(); }
    function tsOf(el) {
        for (const at of el.attributes) {
            if (!/time|start|ms|stamp/i.test(at.name)) continue;
            const n = parseFloat(at.value);
            if (Number.isFinite(n)) return /ms/i.test(at.name) || n > 5000 ? n / 1000 : n;
        }
        return NaN;
    }
    function mediaTime() {
        const b = BQ(); if (!b || !b.mediaEls) return NaN;
        for (const m of b.mediaEls) if (!m.paused && m.duration > 0) return m.currentTime;
        return NaN;
    }
    function isActive(el) {
        if (el.getAttribute('aria-current') === 'true' || el.getAttribute('data-active') === 'true') return true;
        if (ACTIVE_RE.test(String(el.className))) return true;
        const f = el.firstElementChild;
        return !!f && ACTIVE_RE.test(String(f.className));
    }
    function detectActive(els) {
        const n = els.length;
        // 1) временные метки + время плеера
        const t = mediaTime();
        if (Number.isFinite(t)) {
            const ts0 = tsOf(els[0]);
            if (Number.isFinite(ts0)) {
                let best = -1;
                for (let i = 0; i < n; i++) { const ts = tsOf(els[i]); if (Number.isFinite(ts) && ts <= t + 0.05) best = i; }
                if (best >= 0) {
                    const nx = best + 1 < n ? tsOf(els[best + 1]) : NaN;
                    return { i: best, method: 'метки времени', dur: Number.isFinite(nx) ? nx - tsOf(els[best]) : NaN, elapsed: t - tsOf(els[best]) };
                }
            }
        }
        // 2) класс активной строки
        for (let i = 0; i < n; i++) if (isActive(els[i])) return { i, method: 'класс строки', dur: NaN, elapsed: NaN };
        // 3) самая непрозрачная строка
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
    function tryOpenLyrics(trackKey) {
        if (!S.autoOpenLyrics || L.openTried === trackKey) return;
        L.openTried = trackKey;
        const b = findBtn('PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON') || document.querySelector('[data-test-id="PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON"]');
        if (!b || b.disabled || b.getAttribute('aria-disabled') === 'true') return;
        if (!L.openedByUs) L.wasFs = !!document.querySelector('[data-test-id="FULLSCREEN_PLAYER_MODAL"]');
        b.click(); L.openedByUs = true;
    }
    function closeLyricsIfOurs() {
        if (!L.openedByUs) return;
        L.openedByUs = false; L.openTried = '';
        if (!lineEls().length) return;
        const fsClose = document.querySelector('[data-test-id="FULLSCREEN_PLAYER_CLOSE_BUTTON"]');
        if (!L.wasFs && fsClose) fsClose.click();
        else { const b = document.querySelector('[data-test-id="PLAYERBAR_DESKTOP_SYNC_LYRICS_BUTTON"]'); if (b) b.click(); }
    }

    const ANIMS = ['rise', 'pop', 'glitch', 'stretch', 'drop', 'flare'];
    const OUTS = ['up', 'zoom', 'side', 'sink'];
    let noLinesSince = 0;
    function pollLyrics(now) {
        if (!S.lyrics) { if (L.cur) dropLine(); return; }
        const els = lineEls();
        L.count = els.length;
        if (!els.length) {
            L.method = 'панель текста закрыта или у трека нет текста';
            if (!noLinesSince) noLinesSince = now;
            if (now - noLinesSince > 0.6) tryOpenLyrics(trackKey);
            if (L.cur && now - noLinesSince > 1.5) dropLine();
            return;
        }
        noLinesSince = 0;
        const d = detectActive(els);
        L.method = d.method;
        if (d.i === L.idx && (d.i < 0 || lineText(els[d.i]) === L.text)) return;
        const text = d.i >= 0 ? lineText(els[d.i]) : '';
        if (L.lastChange && L.idx >= 0) { const dt = now - L.lastChange; if (dt > 0.8 && dt < 12) { L.durs.push(dt); if (L.durs.length > 12) L.durs.shift(); } }
        L.idx = d.i; L.text = text; L.lastChange = now;
        if (!text || /^[\s♪•.…-]*$/.test(text)) { dropLine(); return; }
        let dur = Number.isFinite(d.dur) && d.dur > 0.4 ? d.dur : medianDur();
        dur = clamp(dur, 0.8, 9);
        const started = Number.isFinite(d.elapsed) ? clamp(d.elapsed, 0, dur) : 0;
        showLine(text, dur, now - started);
    }

    function dropLine() {
        const c = L.cur; if (!c) return;
        L.cur = null;
        c.el.classList.add('out', 'out-' + OUTS[(Math.random() * OUTS.length) | 0]);
        setTimeout(() => c.el.remove(), 1100);
    }
    function showLine(text, dur, startAt) {
        dropLine();
        const words = text.split(' ').filter(Boolean);
        const anim = S.lyricsAnim >= 2 ? ANIMS[S.lyricsAnim - 2] : ANIMS[(Math.random() * ANIMS.length) | 0];
        const el = document.createElement('div');
        el.className = 'bqs-line a-' + anim;
        // текст живёт в верхней полосе над динамиком; выравнивание чередуется, длинные строки мельче
        const align = text.length > 34 ? 1 : [0, 1, 2, 1][L.slot++ % 4];
        el.dataset.pos = 't' + align;
        el.style.setProperty('--len', String(text.length > 48 ? 0.66 : text.length > 30 ? 0.8 : 1));
        el.style.setProperty('--rot', ((Math.random() - 0.5) * (words.length > 6 ? 2 : 6)).toFixed(2) + 'deg');
        let longest = 0; words.forEach((w, i) => { if (w.length > words[longest].length) longest = i; });
        const total = words.reduce((s, w) => s + w.length + 2, 0);
        let acc = 0;
        const list = words.map((w, i) => {
            const s = document.createElement('span');
            s.className = 'bqs-w' + (i === longest && w.length >= 4 && words.length > 1 ? ' big' : '');
            s.textContent = w;
            el.appendChild(s);
            const t = S.lyricsMode === 2 ? i * 0.045 : (acc / total) * dur * 0.82;
            acc += w.length + 2;
            return { el: s, t, w, shown: false };
        });
        ui.lyr.appendChild(el);
        L.cur = { el, words: list, start: startAt, nowIdx: -1 };
    }
    function tickLyrics(now, A) {
        ui.lyr.style.setProperty('--p', A.pulse.toFixed(3));
        const c = L.cur; if (!c) return;
        const el = now - c.start;
        let last = -1;
        for (let i = 0; i < c.words.length; i++) {
            const w = c.words[i];
            if (!w.shown && w.t <= el) { w.shown = true; w.el.classList.add('in'); }
            if (w.shown) last = i;
        }
        if (last !== c.nowIdx) {
            if (c.nowIdx >= 0) { c.words[c.nowIdx].el.classList.remove('now'); c.words[c.nowIdx].el.classList.add('past'); }
            if (last >= 0) {
                c.words[last].el.classList.add('now');
                if (S.ghostWord && S.lyricsMode === 1) {
                    ui.ghost.textContent = c.words[last].w;
                    ui.ghost.classList.remove('go'); void ui.ghost.offsetWidth; ui.ghost.classList.add('go');
                }
            }
            c.nowIdx = last;
        }
    }

    /* ───────────── DOM ───────────── */
    const ui = {};
    function mk(tag, id, cls) { const e = document.createElement(tag); if (id) e.id = id; if (cls) e.className = cls; return e; }
    function buildUi() {
        ui.bg = mk('canvas', 'bqs-bg'); ui.g = ui.bg.getContext('2d', { alpha: false });
        ui.lyr = mk('div', 'bqs-lyrics'); ui.ghost = mk('div', 'bqs-ghost'); ui.lyr.appendChild(ui.ghost);
        ui.ctl = mk('div', 'bqs-ctl');
        const panel = mk('div', null, 'bqs-panel');
        const btn = (k, ic) => { const b = mk('button', null, 'bqs-b bqs-' + k); b.innerHTML = ic; b.title = { prev: 'Предыдущий (←)', next: 'Следующий (→)', play: 'Пауза / играть (пробел)', like: 'Нравится' }[k];
            b.addEventListener('click', (e) => { e.stopPropagation(); act[k](); setTimeout(updateControls, 150); }); b.addEventListener('dblclick', (e) => e.stopPropagation()); return b; };
        const row = mk('div', null, 'bqs-row');
        row.append(btn('prev', ICON.prev), (ui.bPlay = btn('play', ICON.play)), btn('next', ICON.next));
        ui.bLike = btn('like', ICON.like);
        panel.append(row, ui.bLike); ui.ctl.appendChild(panel);
        ui.ctl.addEventListener('dblclick', (e) => e.stopPropagation());
        ui.hud = mk('pre', 'bqs-hud');
        // свои слои вставляем сразу после фона BassQuake, чтобы оказаться под его динамиком
        const anchor = document.getElementById('bq-backdrop');
        if (anchor && anchor.parentNode === html) { anchor.after(ui.bg); ui.bg.after(ui.lyr); } else html.append(ui.bg, ui.lyr);
        html.append(ui.ctl, ui.hud);
        window.addEventListener('resize', () => { resizeBg(); placeControls(); });
        window.addEventListener('keydown', onKey, true);
        placeControls();
    }
    function onKey(e) {
        if (!inScene || !S.enabled || !S.controls || e.ctrlKey || e.altKey || e.metaKey) return;
        const tg = e.target; if (tg && (tg.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(tg.tagName))) return;
        const k = e.code === 'ArrowRight' ? 'next' : e.code === 'ArrowLeft' ? 'prev' : e.code === 'Space' ? 'play' : '';
        if (!k) return;
        e.preventDefault(); e.stopPropagation(); act[k](); setTimeout(updateControls, 150);
    }

    /* ───────────── Сцена и цикл ───────────── */
    let inScene = false, raf = 0, last = 0, trackKey = '', fps = 0, frames = 0, fpsT = 0, slowT = 0;
    function currentTrackKey() {
        let t = null;
        try { t = window.pulsesyncApi && window.pulsesyncApi.getCurrentTrack ? window.pulsesyncApi.getCurrentTrack() : null; } catch (e) { /* нет API */ }
        if (t) return String(t.id || t.realId || '') + '|' + (t.title || '') + '|' + ((t.artists || []).map((a) => a.name).join(','));
        const p = BQ() && BQ().P; return p ? (p.key || '') + '|' + (p.title || '') : '';
    }
    function onTrackChange(k) {
        trackKey = k;
        L.idx = -1; L.text = ''; L.durs = []; L.lastChange = 0; dropLine();
        ui.bg.classList.add('fade');
        setTimeout(() => { setStyleForTrack(k); ui.bg.classList.remove('fade'); }, 450);
    }
    function frame(ts) {
        raf = requestAnimationFrame(frame);
        const cap = BQ() && BQ().settings && BQ().settings.fps === 2 ? 1000 / 30 : 0;
        if (ts - last < cap - 3) return;
        const dt = Math.min(0.1, (ts - last) / 1000 || 0.016); last = ts;
        const now = ts / 1000, A = audio();
        if (now - slowT > 0.12) {
            slowT = now;
            const k = currentTrackKey();
            if (k && k !== trackKey) onTrackChange(k);
            pollLyrics(now);
        }
        if (S.bg && bg.st) drawBg(ui.g, bg.w, bg.h, dt, A);
        tickLyrics(now, A);
        frames++; if (ts - fpsT > 1000) { fps = frames; frames = 0; fpsT = ts; if (S.debug) hud(); if (S.controls) updateControls(); }
    }
    function hud() {
        ui.hud.textContent = 'BassQuake Stage\nBassQuake: ' + (BQ() ? 'найден' : 'НЕ НАЙДЕН') +
            '\nфон: ' + STYLE_RU[bg.style] + ' (#' + (bg.seed % 10000) + ')' +
            '\nстрок текста: ' + L.count + '\nактивная: ' + (L.idx >= 0 ? L.idx + 1 : '—') + ' — ' + L.method +
            '\nсредняя строка: ' + medianDur().toFixed(1) + ' с\nfps: ' + fps;
    }
    function enterScene() {
        html.classList.add('bqs-scene');
        placeControls(); resizeBg();
        if (!bg.st || !trackKey) { trackKey = currentTrackKey(); setStyleForTrack(trackKey); }
        L.openTried = '';
        if (!raf) { last = 0; raf = requestAnimationFrame(frame); }
    }
    function exitScene() {
        html.classList.remove('bqs-scene');
        cancelAnimationFrame(raf); raf = 0;
        dropLine(); L.idx = -1; L.text = '';
        closeLyricsIfOurs();
    }
    function checkScene() {
        const s = S.enabled && html.classList.contains('bq-scene');
        if (s === inScene) return;
        inScene = s; s ? enterScene() : exitScene();
    }

    function applySettings(raw) {
        const prev = S; S = readSettings(raw);
        const c = html.classList;
        c.toggle('bqs-on', S.enabled); c.toggle('bqs-bg-on', S.bg); c.toggle('bqs-lyr-on', S.lyrics);
        c.toggle('bqs-ctl-on', S.controls); c.toggle('bqs-hud-on', S.debug);
        html.style.setProperty('--bqs-bg-op', String(clamp(S.bgIntensity, 0, 100) / 100));
        html.style.setProperty('--bqs-sz', String(clamp(S.lyricsSize, 40, 250) / 100));
        if (prev.bgStyle !== S.bgStyle && trackKey) setStyleForTrack(trackKey);
        if (!S.lyrics) dropLine();
        checkScene();
    }

    function init() {
        buildUi();
        const store = (window.pulsesyncApi && window.pulsesyncApi.getSettings && window.pulsesyncApi.getSettings(ADDON)) || { getCurrent: () => ({}), onChange: () => () => {} };
        let cur = {}; try { cur = store.getCurrent() || {}; } catch (e) { /* по умолчанию */ }
        applySettings(cur);
        try { store.onChange((s) => applySettings(s)); } catch (e) { /* без живого обновления */ }
        new MutationObserver(checkScene).observe(html, { attributes: true, attributeFilter: ['class'] });
        // BassQuake может загрузиться позже — тогда переставим слои под его динамик
        const relink = setInterval(() => {
            const anchor = document.getElementById('bq-backdrop');
            if (anchor && anchor.nextSibling !== ui.bg) { anchor.after(ui.bg); ui.bg.after(ui.lyr); }
            if (anchor) clearInterval(relink);
        }, 1000);
        checkScene();
        window.__bqStage = { L, bg, act, apply: applySettings, get settings() { return S; } };
    }
    if (document.body) init(); else document.addEventListener('DOMContentLoaded', init);
})();
