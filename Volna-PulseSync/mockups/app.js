/* ==========================================================================
   VOLNA mockup v3 — логика, анимации, смена скинов из настроек
   ========================================================================== */
const $ = (id) => document.getElementById(id);
const fmt = (s) => `${Math.floor(s / 60)}:${Math.floor(s % 60) < 10 ? '0' : ''}${Math.floor(s % 60)}`;

function art(c1, c2, c3, code, kind = 'orb') {
  const g = {
    orb: `<circle cx="150" cy="145" r="82" fill="${c3}" opacity=".9"/><circle cx="116" cy="112" r="34" fill="#fff" opacity=".32"/>`,
    rings: `<circle cx="150" cy="150" r="102" fill="none" stroke="${c3}" stroke-width="12"/><circle cx="150" cy="150" r="62" fill="none" stroke="#fff" stroke-width="5"/><circle cx="150" cy="150" r="22" fill="${c3}"/>`,
    slash: `<polygon points="-10,300 175,0 310,0 125,300" fill="${c3}" opacity=".86"/><polygon points="195,300 300,115 300,300" fill="#000" opacity=".45"/>`,
    star: `<polygon points="150,24 182,108 272,108 198,162 226,252 150,196 74,252 102,162 28,108 118,108" fill="${c3}"/>`,
  };
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="320" viewBox="0 0 300 300"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="${c1}"/><stop offset="100%" stop-color="${c2}"/></linearGradient></defs><rect width="300" height="300" fill="url(#g)"/>${g[kind]}<text x="18" y="278" fill="#fff" font-family="Inter,Arial" font-weight="900" font-size="22" letter-spacing="1">${code}</text></svg>`;
  return 'data:image/svg+xml;utf8,' + encodeURIComponent(svg);
}

const ALBUMS = [
  { id: 'al1', title: 'Icedancer', artist_name: 'Bladee', year: 2018, genre: 'Drain / Cloud Rap', label: 'YEAR0001', cover: art('#1a0f36', '#3b82f6', '#ff5aa0', 'ICEDANCER', 'rings') },
  { id: 'al2', title: 'Persona 5 Royal OST', artist_name: 'Lyn / Shoji Meguro', year: 2019, genre: 'Acid Jazz / Funk', label: 'Atlus Sound Team', cover: art('#09090b', '#e60012', '#ffd400', 'P5 ROYAL', 'star') },
  { id: 'al3', title: 'NIGHT SHIFT (Uncensored)', artist_name: 'madk1d, FORTUNA 812', year: 2026, genre: 'Hypertrap', label: 'FckCensor Restore', cover: art('#290816', '#e11d48', '#fbbf24', 'RAW // 812', 'slash') },
  { id: 'al4', title: 'SoundCloud Vaults', artist_name: 'Playboi Carti × BNYX', year: 2025, genre: 'Rage', label: 'SC Exclusive', cover: art('#1c0b04', '#ff5500', '#fde047', 'SC // VAULT', 'orb') },
];
const TRACKS = [
  { id: '101', source: 'yandex', title: 'Be Nice 2 Me', artist: 'Bladee', albumId: 'al1', album: 'Icedancer', duration: 127, moods: ['energetic', 'happy'], likedYm: true, likedSc: false, fck: false, ai: false, codec: 'AAC 320 kbps', colors: [[138, 99, 179], [80, 160, 255], [255, 90, 160]], cover: ALBUMS[0].cover,
    lyrics: [[0, 'If I see weed, I gotta light it'], [7, 'If I get feelings, gotta hide it'], [15, "If it's illegal, I don't mind it"], [24, 'I broke my wrist, I gotta ice it'], [33, 'Talk to me nice, liquid glass']] },
  { id: '102', source: 'yandex', title: 'Beneath the Mask', artist: 'Lyn / Atlus Sound Team', albumId: 'al2', album: 'Persona 5 Royal OST', duration: 276, moods: ['calm', 'sad'], likedYm: true, likedSc: false, fck: false, ai: false, codec: 'FLAC Lossless', colors: [[230, 0, 18], [255, 200, 0], [60, 60, 80]], cover: ALBUMS[1].cover,
    lyrics: [[0, 'Where have you been?'], [8, 'Been searching all along'], [17, 'Came facing twilight on and on'], [26, 'Without a clue, without a sign'], [35, "I'm a shapeshifter at Poe's masquerade"]] },
  { id: '103', source: 'yandex', title: 'Last Surprise — Scramble', artist: 'Lyn', albumId: 'al2', album: 'Persona 5 Royal OST', duration: 234, moods: ['energetic', 'happy'], likedYm: true, likedSc: false, fck: false, ai: false, codec: 'AAC 320 kbps', colors: [[230, 0, 18], [255, 60, 80], [255, 212, 0]], cover: ALBUMS[1].cover,
    lyrics: [[0, 'You try to run me through — hold on!'], [10, "Think again, don't you know what you're starting?"], [20, "You'll never see it coming!"], [30, "You'll see that my mind is too fast for eyes!"]] },
  { id: '104', source: 'yandex', title: 'НЕ ВЕРЮ (Original Explicit)', artist: 'madk1d, FORTUNA 812', albumId: 'al3', album: 'NIGHT SHIFT (Uncensored)', duration: 158, moods: ['energetic'], likedYm: true, likedSc: false, fck: true, ai: false, codec: 'MP3 320 (FckCensor)', colors: [[225, 29, 72], [251, 191, 36], [124, 58, 237]], cover: ALBUMS[2].cover,
    lyrics: [[0, 'Сабвуфер качает через Rust FFT'], [9, 'FckCensor вернул оригинальную дорожку'], [19, 'Ночной город в жидком стекле'], [29, 'Никакого Electron — чистые 120 FPS']] },
  { id: '105', source: 'soundcloud', title: '2024 (SC Exclusive Flip)', artist: 'Playboi Carti × BNYX', albumId: 'al4', album: 'SoundCloud Vaults', duration: 211, moods: ['energetic', 'happy'], likedYm: false, likedSc: true, fck: false, ai: false, codec: 'MP3 128 (SoundCloud)', colors: [[255, 85, 0], [250, 204, 21], [120, 50, 220]], cover: ALBUMS[3].cover,
    lyrics: [[0, 'SoundCloud API v2 direct stream'], [11, 'Separate SOCKS5 proxy only for SC'], [22, 'Yandex Music works with zero VPN']] },
  { id: '106', source: 'soundcloud', title: 'Peroxide (Tokyo Rooftop Flip)', artist: 'Ecco2k × sc-archive', albumId: 'al1', album: 'SoundCloud Vaults', duration: 196, moods: ['calm', 'sad'], likedYm: false, likedSc: true, fck: false, ai: false, codec: 'OPUS (SoundCloud)', colors: [[56, 189, 248], [168, 85, 247], [244, 114, 182]], cover: art('#0c2d48', '#38bdf8', '#f472b6', 'PEROXIDE', 'rings'),
    lyrics: [[0, 'At the bus stop, crushing rocks'], [12, 'Frosted pearl glass in light mode'], [24, 'Every cover repaints the shader live']] },
  { id: '107', source: 'yandex', title: 'Cyber Drift Phonk #404', artist: 'AI_SLOP_FACTORY', albumId: 'al3', album: 'Generated Vol. 9', duration: 138, moods: ['energetic'], likedYm: false, likedSc: false, fck: false, ai: true, aiScore: 96, codec: 'MP3 320 kbps', colors: [[239, 68, 68], [120, 20, 40], [255, 130, 130]], cover: art('#1f080c', '#991b1b', '#ef4444', 'AI // 96%', 'slash'),
    lyrics: [[0, '[Slopless: обнаружен ИИ-трек — 96%]']] },
];
const PLAYLISTS = [
  { id: 'pl1', title: 'Плейлист дня', cover: ALBUMS[0].cover, ids: ['101', '104', '105', '106'] },
  { id: 'pl2', title: 'Café Leblanc & Shibuya', cover: ALBUMS[1].cover, ids: ['102', '103', '101'] },
  { id: 'pl3', title: 'Дежавю (ЯМ + SC)', cover: ALBUMS[3].cover, ids: ['105', '106', '102', '104'] },
  { id: 'pl4', title: 'Премьера Uncensored', cover: ALBUMS[2].cover, ids: ['104', '101', '103'] },
];
const byId = (id) => TRACKS.find((t) => t.id === id);

const PRESETS = {
  'apple-dark': { sub: 'DRAINWAVE', kick: '✦ ПЕРСОНАЛЬНЫЙ ПОТОК', wipe: 'radial-gradient(circle at 30% 30%, #1b1233, #06060b 70%)' },
  'apple-light': { sub: 'PEARL GLASS', kick: '✦ ПЕРСОНАЛЬНЫЙ ПОТОК', wipe: 'radial-gradient(circle at 30% 30%, #ffffff, #dde3f5 80%)' },
  'persona-dark': { sub: 'MIDNIGHT VELVET', kick: '★ VELVET JAZZ // SHOWTIME', wipe: '#0b0c12', text: 'MIDNIGHT VELVET' },
  'persona-light': { sub: 'SHIBUYA ZINE', kick: '★ AFTER SCHOOL // JAZZ PRINT', wipe: '#f1ece1', text: 'SHIBUYA ZINE' },
};

const state = {
  preset: 'apple-dark', style: 'apple', mode: 'dark', tab: 'wave', mood: 'default', src: 'all', likedSrc: 'yandex', likedFilter: '', query: '',
  cur: TRACKS[0], queue: [...TRACKS], qi: 0, playing: true, pos: 9, shuffle: false, repeat: false, volume: 0.8,
  layout: 'cover3d', lyricStyle: 'gradient', quake: true, progBg: true, blurFocus: true, synth: false,
  bass: 0, beat: 0, spec: new Array(32).fill(0), tiltX: 0, tiltY: 0, lastTrackId: null,
};
const animOn = () => $('opt-anim').checked;

/* ---------- toast / ripple / FX ---------- */
let toastT;
function showToast(msg) { const t = $('toast'); t.classList.add('hidden'); void t.offsetWidth; t.textContent = msg; t.classList.remove('hidden'); clearTimeout(toastT); toastT = setTimeout(() => t.classList.add('hidden'), 2400); }
window.showToast = showToast;

document.addEventListener('click', (e) => {
  const b = e.target.closest('[data-ripple]');
  if (!b || !animOn()) return;
  const r = b.getBoundingClientRect(), size = Math.max(r.width, r.height);
  const s = document.createElement('span'); s.className = 'ripple';
  s.style.cssText = `width:${size}px;height:${size}px;left:${e.clientX - r.left - size / 2}px;top:${e.clientY - r.top - size / 2}px`;
  b.appendChild(s); setTimeout(() => s.remove(), 650);
});

function animateIb(btn, cls) { if (!animOn()) return; btn.classList.remove(cls); void btn.offsetWidth; btn.classList.add(cls); setTimeout(() => btn.classList.remove(cls), 700); }

function burst(btn, on) {
  if (!animOn()) return;
  const r = btn.getBoundingClientRect(), x = r.left + r.width / 2, y = r.top + r.height / 2;
  btn.classList.remove('pop', 'unpop'); void btn.offsetWidth; btn.classList.add(on ? 'pop' : 'unpop'); setTimeout(() => btn.classList.remove('pop', 'unpop'), 700);
  const p5 = state.style === 'persona', light = state.mode === 'light';
  const cols = p5 ? (light ? ['#ff244c', '#243bff', '#12131a'] : ['#00d4ff', '#ff1e56', '#f4f1ea']) : ['#ff3b6b', '#ff8fb1', `rgb(${state.cur.colors[1].join(',')})`];
  const glyphs = p5 ? ['★', '◆', '✦'] : ['♥', '♥', '✦'];
  const ring = document.createElement('span'); ring.className = 'ring-fx'; ring.style.cssText = `--x:${x}px;--y:${y}px;--c:${on ? cols[0] : '#9aa0b4'}`; document.body.appendChild(ring); setTimeout(() => ring.remove(), 700);
  const n = on ? 13 : 5;
  for (let i = 0; i < n; i++) {
    const a = (Math.PI * 2 * i) / n + Math.random() * 0.5, d = on ? 38 + Math.random() * 46 : 14 + Math.random() * 18;
    const s = document.createElement('span'); s.className = 'particle' + (on ? '' : ' fall');
    s.textContent = on ? glyphs[i % glyphs.length] : '♥';
    s.style.cssText = `--x:${x}px;--y:${y}px;--dx:${Math.cos(a) * d}px;--dy:${Math.sin(a) * d - (on ? 12 : 0)}px;--rot:${(Math.random() - 0.5) * 140}deg;--s:${on ? 10 + Math.random() * 12 : 11}px;--c:${on ? cols[i % cols.length] : '#8b90a3'}`;
    document.body.appendChild(s); setTimeout(() => s.remove(), 900);
  }
}

/* ---------- likes ---------- */
const isLiked = (t) => (t.source === 'yandex' ? t.likedYm : t.likedSc);
const heartSvg = '<svg class="heart" viewBox="0 0 24 24"><path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/></svg>';
function toggleLike(t, btn) {
  if (t.source === 'yandex') t.likedYm = !t.likedYm; else t.likedSc = !t.likedSc;
  const on = isLiked(t);
  document.querySelectorAll(`.like-btn[data-like-id="${t.id}"]`).forEach((b) => b.classList.toggle('liked', on));
  burst(btn, on);
  updateBadge(true);
  showToast(on ? `♥ В любимых: ${t.title}` : `Убрано из любимых: ${t.title}`);
  if (state.tab === 'liked') setTimeout(renderLiked, 520);
}
function updateBadge(bump) {
  const n = TRACKS.filter((t) => t.likedYm || t.likedSc).length, b = $('liked-badge');
  b.textContent = n; if (bump && animOn()) { b.classList.remove('bump'); void b.offsetWidth; b.classList.add('bump'); }
}

/* ---------- rows / lists ---------- */
function makeRow(t, i, list) {
  const row = document.createElement('div'); const active = state.cur.id === t.id;
  row.className = 'row' + (active ? ' active' : ''); row.style.animationDelay = Math.min(i, 14) * 32 + 'ms';
  const fck = $('opt-fck').checked, slop = $('opt-slop').checked;
  row.innerHTML = `
    <div class="r-idx">${active && state.playing ? '<span class="eq" style="display:flex;align-items:flex-end;gap:2px"><i></i><i></i><i></i></span>' : i + 1}</div>
    <div class="r-cov"><img src="${t.cover}" alt=""/><div class="r-ov">▶</div></div>
    <div style="min-width:0"><div class="r-t-row"><span class="r-t">${t.title}</span><span class="badge ${t.source === 'yandex' ? 'ym' : 'sc'}">${t.source === 'yandex' ? 'YM' : 'SC'}</span>${t.fck && fck ? '<span class="badge fck">FCK</span>' : ''}${t.ai && slop ? `<span class="badge ai">ИИ ${t.aiScore}%</span>` : ''}</div><div class="r-a">${t.artist}</div></div>
    <div class="r-alb" title="Открыть альбом">${t.album}</div>
    <div class="r-acts ${isLiked(t) ? 'show' : ''}"><button class="ib like-btn ${isLiked(t) ? 'liked' : ''}" data-like-id="${t.id}" title="Нравится">${heartSvg}</button><button class="ib r-copy" title="CopyTrackName"><span class="ib-ico">⧉</span></button><button class="ib r-info" title="BetterInfo"><span class="ib-ico">ⓘ</span></button></div>
    <div class="r-dur">${fmt(t.duration)}</div>`;
  row.onclick = () => playTrack(t, list, i);
  row.querySelector('.r-alb').onclick = (e) => { e.stopPropagation(); openAlbum(t.albumId); };
  const lb = row.querySelector('.like-btn'); lb.onclick = (e) => { e.stopPropagation(); toggleLike(t, lb); row.querySelector('.r-acts').classList.toggle('show', isLiked(t)); };
  const cp = row.querySelector('.r-copy'); cp.onclick = (e) => { e.stopPropagation(); copyName(t, cp); };
  row.querySelector('.r-info').onclick = (e) => { e.stopPropagation(); state.cur = t; openInfo(); };
  return row;
}
function renderList(id, arr) {
  const el = $(id); el.innerHTML = '';
  if (!arr.length) { el.innerHTML = '<div style="padding:24px;color:var(--muted);font-size:13px">Ничего не найдено</div>'; return; }
  arr.forEach((t, i) => el.appendChild(makeRow(t, i, arr)));
}
function copyName(t, btn) {
  const s = `${t.artist} — ${t.title}`; navigator.clipboard?.writeText(s).catch(() => {});
  const ico = btn.querySelector('.ib-ico'), old = ico.textContent; ico.textContent = '✓'; btn.classList.add('done');
  setTimeout(() => { ico.textContent = old; btn.classList.remove('done'); }, 1000); showToast(`CopyTrackName: ${s}`);
}
function renderLiked() {
  const q = state.likedFilter.trim().toLowerCase();
  renderList('liked-list', TRACKS.filter((t) => (state.likedSrc === 'yandex' ? t.likedYm : t.likedSc) && (!q || (t.title + t.artist).toLowerCase().includes(q))));
}
function renderAll() {
  const rg = $('recent-grid'); rg.innerHTML = '';
  TRACKS.slice(0, 4).forEach((t, i) => { const b = document.createElement('button'); b.className = 'recent'; b.style.animation = `rowIn .5s var(--ease) ${i * 60}ms both`; b.innerHTML = `<img src="${t.cover}" alt=""/><div style="min-width:0"><div class="rt-t">${t.title}</div><div class="rt-a">${t.artist}</div></div>`; b.onclick = () => playTrack(t, TRACKS, i); rg.appendChild(b); });
  const fy = $('foryou-row'), pg = $('pl-grid'); fy.innerHTML = ''; pg.innerHTML = '';
  PLAYLISTS.forEach((pl, i) => { const mk = () => { const b = document.createElement('button'); b.className = 'tile'; b.style.animation = `rowIn .5s var(--ease) ${i * 70}ms both`; b.innerHTML = `<img src="${pl.cover}" alt=""/><div class="tile-t">${pl.title}</div><div class="tile-s">${pl.ids.length} треков</div>`; b.onclick = () => openPlaylist(pl); return b; }; fy.appendChild(mk()); pg.appendChild(mk()); });
  const rel = $('releases-row'); rel.innerHTML = '';
  ALBUMS.forEach((al, i) => { const b = document.createElement('button'); b.className = 'tile'; b.style.animation = `rowIn .5s var(--ease) ${i * 70}ms both`; b.innerHTML = `<img src="${al.cover}" alt=""/><div class="tile-t">${al.title}</div><div class="tile-s">${al.artist_name} • ${al.year}</div>`; b.onclick = () => openAlbum(al.id); rel.appendChild(b); });
  renderList('chart-list', TRACKS.slice(0, 5));
  renderList('wave-list', TRACKS.filter((t) => state.mood === 'default' || t.moods.includes(state.mood)));
  const q = state.query.trim().toLowerCase(), s = TRACKS.filter((t) => (state.src === 'all' || t.source === state.src) && (!q || (t.title + t.artist).toLowerCase().includes(q)));
  $('search-meta').textContent = `${s.length} треков`; renderList('search-list', s);
  renderLiked(); renderQueue(); renderPlayer(); updateBadge(false);
}
function openPlaylist(pl) { switchTab('playlists'); $('pl-title').textContent = pl.title; $('btn-pl-back').classList.remove('hidden'); $('pl-grid').classList.add('hidden'); $('pl-tracks').classList.remove('hidden'); renderList('pl-tracks', pl.ids.map(byId)); }
function openAlbum(id) {
  const al = ALBUMS.find((a) => a.id === id) || ALBUMS[0], tr = TRACKS.filter((t) => t.albumId === al.id);
  switchTab('album');
  $('album-hero').innerHTML = `<img src="${al.cover}" alt=""/><div><div class="hero-kicker">АЛЬБОМ</div><h1 class="hero-h1" style="font-size:34px"><span class="ransom">${al.title}</span></h1><p class="hero-sub">${al.artist_name} • ${al.year} • ${al.genre}</p><p class="sec-sub" style="margin-top:4px">Лейбл: ${al.label}</p><div class="hero-actions"><button class="cta" id="btn-play-album" data-ripple>▶ Слушать альбом</button></div></div>`;
  $('btn-play-album').onclick = () => tr.length && playTrack(tr[0], tr, 0); renderList('album-tracks', tr);
}

/* ---------- nav / segmented thumbs ---------- */
function placeThumb(seg) {
  const a = seg.querySelector('.seg-btn.active'), th = seg.querySelector('.seg-thumb'); if (!a || !th || !a.offsetWidth) return;
  th.style.width = a.offsetWidth + 'px'; th.style.transform = `translateX(${a.offsetLeft - 4}px)`;
}
function placeAllThumbs() { requestAnimationFrame(() => document.querySelectorAll('.seg').forEach(placeThumb)); }
function bindSeg(id, attr, cb) {
  const seg = $(id);
  seg.querySelectorAll('.seg-btn[data-' + attr + ']').forEach((b) => b.addEventListener('click', () => { seg.querySelectorAll('.seg-btn').forEach((x) => x.classList.toggle('active', x === b)); placeThumb(seg); cb(b.dataset[attr], b); }));
}
function placeNav() {
  const a = document.querySelector('.nav-btn.active'), ind = $('nav-ind'); if (!a) return;
  ind.style.height = a.offsetHeight + 'px'; ind.style.transform = `translateY(${a.offsetTop}px)`;
}
function switchTab(tab) {
  state.tab = tab;
  document.querySelectorAll('.nav-btn[data-tab]').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
  document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-' + tab));
  placeNav(); placeAllThumbs(); $('content').scrollTo({ top: 0, behavior: 'smooth' });
}

/* ---------- playback ---------- */
function syncColors(t) { const r = document.documentElement.style; r.setProperty('--dw-a', t.colors[0].join(',')); r.setProperty('--dw-b', t.colors[1].join(',')); r.setProperty('--dw-c', t.colors[2].join(',')); }
function playTrack(t, list, idx = 0) { state.cur = t; if (list) { state.queue = list; state.qi = idx; } state.pos = 0; state.playing = true; syncColors(t); renderAll(); renderLyrics(); }
function nextTrack() { const n = state.shuffle ? Math.floor(Math.random() * state.queue.length) : (state.qi + 1) % state.queue.length; playTrack(state.queue[n], state.queue, n); }
function prevTrack() { if (state.pos > 3) { state.pos = 0; return; } const p = (state.qi - 1 + state.queue.length) % state.queue.length; playTrack(state.queue[p], state.queue, p); }
function renderPlayer() {
  const t = state.cur, changed = state.lastTrackId !== t.id; state.lastTrackId = t.id;
  $('pb-cover-img').src = t.cover; $('hero-bg-img').src = t.cover; $('stage-art-img').src = t.cover;
  // Sync 3-cover preview stack in My Wave Hero
  const q = state.queue.length ? state.queue : TRACKS;
  const idx = q.findIndex((x) => x.id === t.id);
  const t1 = q[(idx >= 0 ? idx : 0) % q.length];
  const t2 = q[(idx + 1) % q.length];
  const t3 = q[(idx + 2) % q.length];
  if ($('stack-img-1')) {
    $('stack-img-1').src = t1.cover;
    $('stack-img-2').src = t2.cover;
    $('stack-img-3').src = t3.cover;
    $('hero-next-hint').textContent = `Далее: ${t2.title} — ${t2.artist}`;
  }
  $('pb-title').textContent = t.title; $('pb-artist').textContent = t.artist; $('st-title').textContent = t.title; $('st-artist').textContent = t.artist;
  const s = $('pb-src'); s.textContent = t.source === 'yandex' ? 'YM' : 'SC'; s.className = 'badge ' + (t.source === 'yandex' ? 'ym' : 'sc');
  $('pb-fck').classList.toggle('hidden', !(t.fck && $('opt-fck').checked)); $('pb-ai').classList.toggle('hidden', !(t.ai && $('opt-slop').checked));
  const lb = $('btn-like'); lb.dataset.likeId = t.id; lb.classList.toggle('liked', isLiked(t));
  $('btn-play').textContent = state.playing ? '⏸' : '▶'; $('st-play').textContent = state.playing ? '⏸' : '▶';
  $('t-dur').textContent = fmt(t.duration); $('st-dur').textContent = fmt(t.duration); $('seek-bar').max = t.duration;
  if (changed && animOn()) {
    ['pb-cover', 'stage-art'].forEach((id) => { const e = $(id); e.classList.remove('swap'); void e.offsetWidth; e.classList.add('swap'); });
    const m = document.querySelector('.pl-meta'); m.classList.remove('swap'); void m.offsetWidth; m.classList.add('swap');
  }
}
function renderQueue() {
  $('queue-title').textContent = `Очередь (${state.queue.length})`; const q = $('queue-list'); q.innerHTML = '';
  state.queue.forEach((t, i) => { const b = document.createElement('button'); b.className = 'q-item' + (i === state.qi ? ' active' : ''); b.style.animationDelay = i * 30 + 'ms'; b.innerHTML = `<img src="${t.cover}" alt=""/><div style="min-width:0;flex:1"><div class="rt-t">${t.title}</div><div class="rt-a">${t.artist}</div></div><span class="tl">${fmt(t.duration)}</span>`; b.onclick = () => playTrack(t, state.queue, i); q.appendChild(b); });
}
function openInfo() {
  const t = state.cur; $('queue-drawer').classList.add('hidden'); $('info-drawer').classList.remove('hidden');
  $('kv-list').innerHTML = `<div class="kv"><span>ID</span><b>${t.id}</b></div><div class="kv"><span>Источник</span><b>${t.source === 'yandex' ? 'Яндекс Музыка' : 'SoundCloud'}</b></div><div class="kv"><span>Качество</span><b>${t.codec}</b></div><div class="kv"><span>Альбом</span><b>${t.album}</b></div><div class="kv"><span>FckCensor</span><b>${t.fck ? 'Подмена активна' : 'Оригинал'}</b></div><div class="kv"><span>Slopless</span><b>${t.ai ? `ИИ (${t.aiScore}%)` : 'Живой артист'}</b></div>`;
  $('fck-title').value = t.title; $('fck-artist').value = t.artist;
}
function renderLyrics() {
  const box = $('lyrics'); box.innerHTML = '';
  (state.cur.lyrics || []).forEach(([sec, txt], i) => { const b = document.createElement('button'); b.className = 'ln'; b.dataset.sec = sec; b.dataset.i = i; b.textContent = txt; b.onclick = () => { state.pos = sec; }; box.appendChild(b); });
}

/* ---------- SKIN CHANGE with animated transition ---------- */
let skinBusy = false;
function setSkin(preset, ev) {
  if (preset === state.preset || skinBusy) return;
  const [st, md] = preset.split('-'), P = PRESETS[preset];
  const swap = () => {
    state.preset = preset; state.style = st; state.mode = md;
    document.documentElement.dataset.style = st; document.documentElement.dataset.mode = md;
    $('brand-sub').textContent = P.sub; $('hero-kicker').textContent = P.kick;
    document.querySelectorAll('.skin-card').forEach((c) => c.classList.toggle('active', c.dataset.preset === preset));
    placeNav(); placeAllThumbs(); setTimeout(() => { placeNav(); placeAllThumbs(); }, 380);
  };
  if (!animOn()) { swap(); return; }
  skinBusy = true;
  const w = $('wipe'); w.className = 'wipe ' + st; w.style.setProperty('--wipe-bg', P.wipe);
  const x = ev ? ev.clientX : innerWidth / 2, y = ev ? ev.clientY : innerHeight / 2;
  w.style.setProperty('--wx', x + 'px'); w.style.setProperty('--wy', y + 'px');
  if (P.text) $('wipe-text').textContent = P.text;
  void w.offsetWidth; w.classList.add('run');
  setTimeout(swap, st === 'apple' ? 400 : 430);
  setTimeout(() => { w.className = 'wipe'; skinBusy = false; }, 1050);
}

/* ---------- synth ---------- */
let actx = null, prevStep = -1;
function pulseSynth(kick) {
  if (!state.synth || !state.playing) return;
  try {
    actx = actx || new (window.AudioContext || window.webkitAudioContext)(); if (actx.state === 'suspended') actx.resume();
    const n = actx.currentTime, o = actx.createOscillator(), g = actx.createGain();
    o.type = kick ? 'sine' : 'triangle'; o.frequency.setValueAtTime(kick ? 120 : 392, n); o.frequency.exponentialRampToValueAtTime(kick ? 38 : 196, n + 0.14);
    g.gain.setValueAtTime((kick ? 0.13 : 0.03) * state.volume, n); g.gain.exponentialRampToValueAtTime(0.001, n + 0.16);
    o.connect(g); g.connect(actx.destination); o.start(n); o.stop(n + 0.17);
  } catch {}
}

/* ---------- main loop ---------- */
function startLoop() {
  const sp = $('spectrum'); for (let i = 0; i < 32; i++) sp.appendChild(document.createElement('i')); const bars = [...sp.children];
  const cv = $('bg-canvas'), ctx = cv.getContext('2d');
  const wcv = $('wave-canvas'), wctx = wcv.getContext('2d');
  const rs = () => {
    cv.width = innerWidth * 0.45 | 0; cv.height = innerHeight * 0.45 | 0;
    const hr = $('wave-hero')?.getBoundingClientRect();
    if (hr && hr.width > 0) { wcv.width = hr.width | 0; wcv.height = hr.height | 0; }
  };
  rs(); addEventListener('resize', () => { rs(); placeNav(); placeAllThumbs(); });
  let last = performance.now();
  (function frame(now) {
    const dt = Math.min(0.1, (now - last) / 1000); last = now; const t = now / 1000;
    if (state.playing) {
      state.pos += dt; if (state.pos >= state.cur.duration) { state.repeat ? (state.pos = 0) : nextTrack(); }
      const ph = (t * (122 / 60)) % 1, step = Math.floor(t * (122 / 60) * 2); if (step !== prevStep) { prevStep = step; pulseSynth(step % 2 === 0); }
      const k = Math.pow(Math.max(0, 1 - ph * 3.6), 2.3); state.bass = 0.16 + k * 0.84; state.beat = k;
      for (let i = 0; i < 32; i++) state.spec[i] = Math.min(1, 0.1 + (Math.sin(t * (4.2 + i * 0.4) + i) * 0.5 + 0.5) * 0.52 + (i < 7 ? k * 0.72 : 0));
    } else { state.bass *= 0.86; state.beat *= 0.82; for (let i = 0; i < 32; i++) state.spec[i] *= 0.86; }
    const dur = Math.max(1, state.cur.duration), ratio = Math.min(1, state.pos / dur);
    $('seek-bar').value = state.pos; $('t-cur').textContent = fmt(state.pos); $('st-cur').textContent = fmt(state.pos); $('prog-fill').style.transform = `scaleX(${ratio})`; $('bg-prog').style.transform = state.progBg ? `scaleX(${ratio})` : 'scaleX(0)';
    bars.forEach((b, i) => { b.style.height = Math.max(4, state.spec[i] * 52) + 'px'; });
    const ls = document.querySelectorAll('#lyrics .ln'); let act = 0; ls.forEach((e, i) => { if (+e.dataset.sec <= state.pos) act = i; });
    ls.forEach((e, i) => { const a = i === act, d = Math.abs(i - act); e.classList.toggle('active', a); e.style.opacity = a ? 1 : Math.max(0.2, 0.68 - d * 0.14); e.style.filter = !a && state.blurFocus && state.style === 'apple' ? `blur(${Math.min(2.4, d * 0.7)}px)` : 'none'; if (a && e._lastAct !== true) { e._lastAct = true; e.scrollIntoView({ behavior: 'smooth', block: 'center' }); } if (!a) e._lastAct = false; });
    const q = state.quake && state.playing ? state.bass : 0;
    $('pb-cover').style.transform = `scale(${1 + q * 0.085})`;
    if ($('hero-stack')) $('hero-stack').style.transform = `scale(${1 + q * 0.045})`;
    $('shell').style.transform = state.quake && state.beat > 0.45 ? `scale(${1 + state.beat * 0.004})` : 'none'; $('edge-flash').style.opacity = state.quake && state.beat > 0.35 ? state.beat * 0.55 : 0;
    const c3 = state.layout === 'cover3d'; $('stage-art').style.transform = `perspective(900px) rotateX(${c3 ? state.tiltX : 0}deg) rotateY(${c3 ? state.tiltY : 0}deg) scale(${1 + q * 0.08})`;

    // Live fluid wave canvas inside My Wave hero (Silk Aurora for Apple, Jagged Jazz Equalizer for Persona 5)
    if (wcv.width > 0 && state.tab === 'wave') {
      const ww = wcv.width, wh = wcv.height;
      wctx.clearRect(0, 0, ww, wh);
      if (state.style === 'apple') {
        const [c1, c2, c3c] = state.cur.colors;
        const cols = [c2, c1, c3c];
        cols.forEach((col, li) => {
          wctx.beginPath();
          const amp = (16 + li * 7) * (0.45 + q * 1.15);
          const freq = 0.0065 + li * 0.0022;
          const baseY = wh * (0.58 + li * 0.1);
          wctx.moveTo(0, wh);
          for (let x = 0; x <= ww; x += 10) {
            const y = baseY + Math.sin(x * freq + t * (1.5 + li * 0.45) + li * 1.7) * amp
                            + Math.cos(x * freq * 2.1 - t * 2.1) * (amp * 0.35);
            wctx.lineTo(x, y);
          }
          wctx.lineTo(ww, wh); wctx.closePath();
          const g = wctx.createLinearGradient(0, baseY - amp, 0, wh);
          g.addColorStop(0, `rgba(${col[0]},${col[1]},${col[2]},${state.mode === 'light' ? 0.22 : 0.32})`);
          g.addColorStop(1, 'rgba(0,0,0,0)');
          wctx.fillStyle = g; wctx.fill();
        });
      } else {
        // Persona 5: crisp jagged comic jazz frequency spikes along bottom right
        const n = 26, bw = (ww * 0.55) / n;
        for (let i = 0; i < n; i++) {
          const v = state.spec[i % 32] || 0.15;
          const bh = 12 + v * wh * 0.48;
          const x = ww * 0.44 + i * bw;
          wctx.save();
          wctx.translate(x, wh);
          wctx.transform(1, 0, -0.22, 1, 0, 0);
          wctx.fillStyle = i % 3 === 0 ? 'rgba(0,212,255,0.28)' : 'rgba(255,30,86,0.26)';
          wctx.fillRect(0, -bh, bw * 0.68, bh);
          wctx.restore();
        }
      }
    }

    const w = cv.width, h = cv.height, light = state.mode === 'light'; ctx.fillStyle = light ? '#edf0f8' : '#06060b'; ctx.fillRect(0, 0, w, h);
    if (state.style === 'apple') { const [c1, c2, c3c] = state.cur.colors, al = light ? 0.24 + q * 0.1 : 0.38 + q * 0.16;
      [[w * (0.24 + 0.16 * Math.sin(t * 0.28)), h * (0.28 + 0.16 * Math.cos(t * 0.22)), w * 0.52, c1], [w * (0.76 + 0.15 * Math.cos(t * 0.24)), h * (0.72 + 0.15 * Math.sin(t * 0.26)), w * 0.54, c2], [w * (0.5 + 0.18 * Math.sin(t * 0.19 + 2)), h * (0.48 + 0.18 * Math.cos(t * 0.21)), w * 0.42, c3c]].forEach(([x, y, r, c]) => { const g = ctx.createRadialGradient(x, y, 0, x, y, r); g.addColorStop(0, `rgba(${c[0]},${c[1]},${c[2]},${al})`); g.addColorStop(1, 'rgba(0,0,0,0)'); ctx.fillStyle = g; ctx.fillRect(0, 0, w, h); }); }
    requestAnimationFrame(frame);
  })(last);
}

/* ---------- events ---------- */
document.querySelectorAll('.nav-btn[data-tab]').forEach((b) => (b.onclick = () => switchTab(b.dataset.tab)));
bindSeg('mood-seg', 'mood', (m, b) => { state.mood = m; $('mood-label').textContent = 'Настроение: ' + b.textContent; renderAll(); });
bindSeg('src-seg', 'src', (s) => { state.src = s; renderAll(); });
bindSeg('liked-seg', 'liked', (s) => { state.likedSrc = s; renderLiked(); });
bindSeg('set-seg', 'pane', (p) => document.querySelectorAll('.pane').forEach((e) => e.classList.toggle('active', e.id === 'pane-' + p)));
$('search-input').oninput = (e) => { state.query = e.target.value; renderAll(); };
$('liked-filter').oninput = (e) => { state.likedFilter = e.target.value; renderLiked(); };
$('btn-launch').onclick = () => { const l = TRACKS.filter((t) => state.mood === 'default' || t.moods.includes(state.mood)); if (l.length) playTrack(l[0], l, 0); showToast('Моя волна запущена'); };
$('hero-stack').onclick = () => { nextTrack(); showToast('Следующий трек волны'); };
$('btn-refresh').onclick = () => { TRACKS.sort(() => Math.random() - 0.5); renderAll(); showToast('Подборка обновлена'); };
$('btn-pl-back').onclick = () => { $('pl-title').textContent = 'Плейлисты'; $('btn-pl-back').classList.add('hidden'); $('pl-grid').classList.remove('hidden'); $('pl-tracks').classList.add('hidden'); };
$('btn-album-back').onclick = () => switchTab('wave');
const togglePlay = () => { state.playing = !state.playing; renderPlayer(); renderAll(); animateIb($('btn-play'), 'beat'); };
$('btn-play').onclick = togglePlay; $('st-play').onclick = togglePlay;
$('btn-next').onclick = () => { animateIb($('btn-next'), 'wobble'); nextTrack(); }; $('st-next').onclick = nextTrack;
$('btn-prev').onclick = () => { animateIb($('btn-prev'), 'wobble'); prevTrack(); }; $('st-prev').onclick = prevTrack;
$('btn-shuffle').onclick = (e) => { state.shuffle = !state.shuffle; e.currentTarget.classList.toggle('on', state.shuffle); animateIb(e.currentTarget, 'spin'); showToast(state.shuffle ? 'Перемешивание включено' : 'Перемешивание выключено'); };
$('btn-repeat').onclick = (e) => { state.repeat = !state.repeat; e.currentTarget.classList.toggle('on', state.repeat); animateIb(e.currentTarget, 'spin'); };
$('seek-bar').oninput = (e) => (state.pos = +e.target.value); $('vol-bar').oninput = (e) => (state.volume = +e.target.value);
$('prog-hit').onclick = (e) => { const r = e.currentTarget.getBoundingClientRect(); state.pos = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * state.cur.duration; };
$('btn-like').onclick = (e) => toggleLike(state.cur, e.currentTarget);
$('btn-copy').onclick = (e) => copyName(state.cur, e.currentTarget);
$('btn-dl').onclick = (e) => { animateIb(e.currentTarget, 'drop'); const a = document.createElement('a'); a.href = state.cur.cover; a.download = state.cur.title + '.svg'; a.click(); showToast('CoverDownloader: обложка сохранена'); };
$('btn-queue').onclick = (e) => { animateIb(e.currentTarget, 'wobble'); $('info-drawer').classList.add('hidden'); $('queue-drawer').classList.toggle('hidden'); };
$('btn-close-queue').onclick = () => $('queue-drawer').classList.add('hidden');
$('btn-info').onclick = () => ($('info-drawer').classList.contains('hidden') ? openInfo() : $('info-drawer').classList.add('hidden'));
$('btn-close-info').onclick = () => $('info-drawer').classList.add('hidden');
$('btn-fck-save').onclick = () => { state.cur.title = $('fck-title').value.trim() || state.cur.title; state.cur.artist = $('fck-artist').value.trim() || state.cur.artist; state.cur.fck = true; renderAll(); openInfo(); showToast('Подмена FckCensor сохранена'); };
$('btn-fck-clear').onclick = () => { state.cur.fck = false; renderAll(); openInfo(); showToast('Подмена удалена'); };
$('btn-synth').onclick = (e) => { state.synth = !state.synth; e.currentTarget.classList.toggle('on', state.synth); animateIb(e.currentTarget, 'wobble'); showToast(state.synth ? 'Демо-бит включён' : 'Демо-бит выключен'); };

const openStage = () => $('stage').classList.remove('hidden');
$('pb-cover').onclick = openStage; $('btn-stage').onclick = openStage; $('btn-close-stage').onclick = () => $('stage').classList.add('hidden');
$('stage').onmousemove = (e) => { state.tiltY = (e.clientX / innerWidth - 0.5) * 22; state.tiltX = -(e.clientY / innerHeight - 0.5) * 22; };
document.querySelectorAll('#layout-pills .pill').forEach((b) => (b.onclick = () => { state.layout = b.dataset.layout; const s = $('stage'); s.className = s.className.replace(/layout-\S+/g, '').trim() + ' layout-' + state.layout; document.querySelectorAll('#layout-pills .pill').forEach((x) => x.classList.toggle('active', x === b)); }));
document.querySelectorAll('#lyric-pills .pill').forEach((b) => (b.onclick = () => { state.lyricStyle = b.dataset.ls; $('lyrics').className = 'lyrics style-' + b.dataset.ls; document.querySelectorAll('#lyric-pills .pill').forEach((x) => x.classList.toggle('active', x === b)); }));

const openSettings = () => { $('settings').classList.remove('hidden'); placeAllThumbs(); };
$('btn-settings').onclick = openSettings; $('acc-pill').onclick = () => { openSettings(); $('set-seg').querySelector('[data-pane="accounts"]').click(); };
$('btn-close-settings').onclick = () => $('settings').classList.add('hidden'); $('settings').onclick = (e) => { if (e.target.id === 'settings') $('settings').classList.add('hidden'); };
document.querySelectorAll('.skin-card').forEach((c) => (c.onclick = (e) => setSkin(c.dataset.preset, e)));
$('opt-anim').onchange = (e) => document.documentElement.classList.toggle('no-anim', !e.target.checked);
$('opt-quake').onchange = (e) => (state.quake = e.target.checked); $('opt-progbg').onchange = (e) => (state.progBg = e.target.checked);
$('opt-glow').onchange = (e) => { ['player'].forEach((id) => $(id).classList.toggle('glow', e.target.checked)); document.querySelectorAll('.panel').forEach((p) => p.classList.toggle('accent', e.target.checked)); };
$('opt-blur').onchange = (e) => (state.blurFocus = e.target.checked); $('opt-hidetb').onchange = (e) => $('tb-win').classList.toggle('auto-hide', e.target.checked);
$('opt-fck').onchange = renderAll; $('opt-slop').onchange = renderAll;

addEventListener('keydown', (e) => {
  if (e.target.tagName === 'INPUT') return;
  const keys = ['apple-dark', 'apple-light', 'persona-dark', 'persona-light'];
  if (e.key >= '1' && e.key <= '4') setSkin(keys[+e.key - 1]);
  if (e.code === 'Space') { e.preventDefault(); togglePlay(); }
  if (e.key.toLowerCase() === 'f') $('stage').classList.toggle('hidden');
  if (e.key === 'Escape') { $('stage').classList.add('hidden'); $('settings').classList.add('hidden'); }
});

/* ---------- boot ---------- */
$('player').classList.add('glow'); document.querySelectorAll('.panel').forEach((p) => p.classList.add('accent'));
syncColors(state.cur); renderAll(); renderLyrics(); placeNav(); placeAllThumbs(); startLoop();
document.fonts?.ready.then(() => { placeNav(); placeAllThumbs(); });
