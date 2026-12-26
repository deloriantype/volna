import { ADMIN_HTML } from './adminHtml';
import { MOD_HTML } from './modHtml';
import { REMOTE_HTML } from './remoteHtml';
import { APP_HTML } from './appHtml';
import { LANDING_HTML } from './landingHtml';
import { APP_ICON_PNG_B64 } from './appIconPng';

const APP_BUILD_ID = '2026-12-25-v19';

const APP_ICON_SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#1a1038"/>
      <stop offset="50%" stop-color="#0d0e1a"/>
      <stop offset="100%" stop-color="#1e1233"/>
    </linearGradient>
    <linearGradient id="wv" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#a855f7"/>
      <stop offset="55%" stop-color="#ec4899"/>
      <stop offset="100%" stop-color="#38bdf8"/>
    </linearGradient>
  </defs>
  <rect width="512" height="512" rx="116" fill="url(#bg)"/>
  <path d="M92 276 C140 160, 190 160, 232 256 C272 348, 316 348, 360 226 C384 162, 408 178, 424 236" fill="none" stroke="url(#wv)" stroke-width="44" stroke-linecap="round"/>
  <circle cx="424" cy="236" r="20" fill="#38bdf8"/>
</svg>`;

const PWA_MANIFEST = JSON.stringify({
  id: '/app',
  name: 'Volna',
  short_name: 'Volna',
  description: 'Volna — музыка, Jam, ЛС и Remote для ПК',
  start_url: '/app',
  scope: '/',
  display: 'standalone',
  display_override: ['standalone', 'fullscreen'],
  orientation: 'portrait',
  background_color: '#000000',
  theme_color: '#000000',
  icons: [
    { src: '/app-icon.png', sizes: '192x192', type: 'image/png', purpose: 'any' },
    { src: '/app-icon.png', sizes: '192x192', type: 'image/png', purpose: 'maskable' },
  ],
});

const SW_JS = `self.addEventListener('install', (e) => {
  self.skipWaiting();
});
self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.map((k) => caches.delete(k)))).then(() => self.clients.claim())
  );
});`;

const SC_FALLBACK_CLIENT_ID = 'wWpjnJprPZHR7iMxKjkXiVEcOEGPrC6t';
let cachedScClientId = '';
let cachedScClientIdAt = 0;

async function getScClientId(forceRefresh = false): Promise<string> {
  if (!forceRefresh && cachedScClientId && Date.now() - cachedScClientIdAt < 6 * 3600_000) {
    return cachedScClientId;
  }
  try {
    const page = await fetch('https://soundcloud.com', {
      headers: {
        'User-Agent': 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
      },
    });
    const htmlTxt = await page.text();
    const scripts = [...htmlTxt.matchAll(/src="(https:\/\/a-v2\.sndcdn\.com\/assets\/[^"]+\.js)"/g)].map((m) => m[1]);
    for (const sUrl of scripts.slice(-6).reverse()) {
      try {
        const js = await (await fetch(sUrl)).text();
        const m = js.match(/client_id\s*:\s*"([a-zA-Z0-9]{24,40})"/);
        if (m && m[1]) {
          cachedScClientId = m[1];
          cachedScClientIdAt = Date.now();
          return cachedScClientId;
        }
      } catch {}
    }
  } catch {}
  if (!cachedScClientId) {
    cachedScClientId = SC_FALLBACK_CLIENT_ID;
    cachedScClientIdAt = Date.now();
  }
  return cachedScClientId;
}

const AUDIUS_HOSTS = [
  'https://discoveryprovider.audius.co',
  'https://discoveryprovider2.audius.co',
  'https://api.audius.co',
];

async function searchAudiusTracks(q: string, limit = 15): Promise<Array<Record<string, unknown>>> {
  for (const host of AUDIUS_HOSTS) {
    try {
      const r = await fetch(`${host}/v1/tracks/search?query=${encodeURIComponent(q)}&limit=${limit}&app_name=volna`);
      if (!r.ok) continue;
      const d = (await r.json()) as { data?: Array<Record<string, unknown>> };
      if (!Array.isArray(d.data)) continue;
      return d.data.map((t) => {
        const u = (t.user || {}) as Record<string, unknown>;
        const art = (t.artwork || {}) as Record<string, unknown>;
        const cover = String(art['480x480'] || art['150x150'] || art['1000x1000'] || '');
        const artistName = String(u.name || u.handle || 'Unknown');
        return {
          id: `aud:${t.id}`,
          source: 'audius',
          title: String(t.title || 'Untitled'),
          artist: artistName,
          artists: [{ id: String(u.id || ''), name: artistName }],
          cover_url: cover,
          duration_ms: Math.round(Number(t.duration || 0) * 1000),
          play_count: Number(t.play_count || 0),
        };
      });
    } catch {}
  }
  return [];
}

async function searchSoundCloudTracks(q: string, limit = 15): Promise<Array<Record<string, unknown>>> {
  let cid = await getScClientId();
  if (!cid) return [];
  try {
    let r = await fetch(
      `https://api-v2.soundcloud.com/search/tracks?q=${encodeURIComponent(q)}&client_id=${encodeURIComponent(cid)}&limit=${limit}`
    );
    if (r.status === 401 || r.status === 403) {
      cachedScClientId = '';
      cid = await getScClientId(true);
      r = await fetch(
        `https://api-v2.soundcloud.com/search/tracks?q=${encodeURIComponent(q)}&client_id=${encodeURIComponent(cid)}&limit=${limit}`
      );
    }
    if (!r.ok) return [];
    const d = (await r.json()) as { collection?: Array<Record<string, unknown>> };
    if (!Array.isArray(d.collection)) return [];
    return d.collection
      .filter((t) => t && t.id && t.title)
      .map((t) => {
        const u = (t.user || {}) as Record<string, unknown>;
        const rawArt = String(t.artwork_url || u.avatar_url || '');
        const cover = rawArt ? rawArt.replace('-large.', '-t500x500.') : '';
        const artistName = String(u.username || 'Unknown');
        return {
          id: `sc:${t.id}`,
          source: 'soundcloud',
          title: String(t.title || 'Untitled'),
          artist: artistName,
          artists: [{ id: String(u.id || ''), name: artistName }],
          cover_url: cover,
          duration_ms: Number(t.full_duration || t.duration || 0),
          play_count: Number(t.playback_count || 0),
        };
      });
  } catch {
    return [];
  }
}

async function resolveScStreamUrl(rawId: string, preferHls = false): Promise<{ url: string; isHls: boolean } | null> {
  let cid = await getScClientId();
  if (!cid) return null;
  try {
    let r = await fetch(`https://api-v2.soundcloud.com/tracks/${encodeURIComponent(rawId)}?client_id=${encodeURIComponent(cid)}`);
    if (r.status === 401 || r.status === 403) {
      cachedScClientId = '';
      cid = await getScClientId(true);
      r = await fetch(`https://api-v2.soundcloud.com/tracks/${encodeURIComponent(rawId)}?client_id=${encodeURIComponent(cid)}`);
    }
    if (!r.ok) return null;
    const t = (await r.json()) as {
      track_authorization?: string;
      media?: { transcodings?: Array<{ url?: string; snipped?: boolean; format?: { protocol?: string; mime_type?: string } }> };
    };
    const all = (t.media?.transcodings || []).filter((x) => {
      if (!x?.url) return false;
      const mt = (x.format?.mime_type || '').toLowerCase();
      return !mt.includes('mpegurl');
    });
    const full = all.filter((x) => !x.snipped);
    const pool = full.length ? full : all;
    const ordered: typeof pool = [];
    const pushUnique = (item?: (typeof pool)[number]) => {
      if (item && !ordered.includes(item)) ordered.push(item);
    };
    if (preferHls) {
      for (const x of pool) if (x.format?.protocol === 'hls' && (x.format?.mime_type || '').includes('mp4')) pushUnique(x);
      pushUnique(pool.find((x) => x.format?.protocol === 'progressive' && (x.format?.mime_type || '').includes('mpeg')));
      for (const x of pool) if (x.format?.protocol === 'progressive') pushUnique(x);
      for (const x of pool) if (x.format?.protocol === 'hls' && (x.format?.mime_type || '').includes('mpeg')) pushUnique(x);
    } else {
      pushUnique(pool.find((x) => x.format?.protocol === 'progressive' && (x.format?.mime_type || '').includes('mpeg')));
      for (const x of pool) if (x.format?.protocol === 'progressive') pushUnique(x);
      for (const x of pool) if (x.format?.protocol === 'hls' && (x.format?.mime_type || '').includes('mp4')) pushUnique(x);
      for (const x of pool) if (x.format?.protocol === 'hls' && (x.format?.mime_type || '').includes('mpeg')) pushUnique(x);
    }
    for (const x of pool) pushUnique(x);

    for (const chosen of ordered) {
      if (!chosen?.url) continue;
      try {
        const sep = chosen.url.includes('?') ? '&' : '?';
        let trUrl = `${chosen.url}${sep}client_id=${encodeURIComponent(cid)}`;
        if (t.track_authorization) trUrl += `&track_authorization=${encodeURIComponent(t.track_authorization)}`;
        const trResp = await fetch(trUrl);
        if (!trResp.ok) continue;
        const trJson = (await trResp.json()) as { url?: string };
        if (trJson.url) {
          return { url: trJson.url, isHls: chosen.format?.protocol === 'hls' };
        }
      } catch {}
    }
    return null;
  } catch {
    return null;
  }
}

async function proxyAudioWithRange(targetUrl: string, req: Request): Promise<Response> {
  const headers: Record<string, string> = {
    'User-Agent': 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15',
  };
  const rng = req.headers.get('Range');
  if (rng) headers['Range'] = rng;
  const upstream = await fetch(targetUrl, { headers, redirect: 'follow' });
  const outHeaders = new Headers();
  outHeaders.set('Content-Type', upstream.headers.get('Content-Type') || 'audio/mpeg');
  outHeaders.set('Accept-Ranges', 'bytes');
  outHeaders.set('Cache-Control', 'public, max-age=300');
  outHeaders.set('Access-Control-Allow-Origin', '*');
  const cl = upstream.headers.get('Content-Length');
  if (cl) outHeaders.set('Content-Length', cl);
  const cr = upstream.headers.get('Content-Range');
  if (cr) outHeaders.set('Content-Range', cr);
  return new Response(upstream.body, { status: upstream.status, headers: outHeaders });
}

function parseLrcLines(lrc: string): Array<{ time_ms: number; text: string }> {
  const out: Array<{ time_ms: number; text: string }> = [];
  for (const rawLine of lrc.split(/\r?\n/)) {
    const matches = [...rawLine.matchAll(/\[(\d{1,2}):(\d{2})(?:[.,](\d{1,3}))?\]/g)];
    if (!matches.length) continue;
    const text = rawLine.replace(/\[(\d{1,2}):(\d{2})(?:[.,](\d{1,3}))?\]/g, '').trim();
    if (!text) continue;
    for (const m of matches) {
      const mins = Number(m[1] || 0);
      const secs = Number(m[2] || 0);
      const frac = m[3] ? Number(m[3].padEnd(3, '0').slice(0, 3)) : 0;
      out.push({ time_ms: mins * 60_000 + secs * 1000 + frac, text });
    }
  }
  out.sort((a, b) => a.time_ms - b.time_ms);
  return out;
}

export interface Env {
  DB: D1Database;
  JAM_ROOM: DurableObjectNamespace;
  JWT_SECRET: string;
  ADMIN_SECRET?: string;
  TELEGRAM_BOT_TOKEN?: string;
  TELEGRAM_BOT_USERNAME?: string;
  TELEGRAM_WEBHOOK_SECRET?: string;
  DISCORD_CLIENT_ID?: string;
  DISCORD_CLIENT_SECRET?: string;
  TURN_USER?: string;
  TURN_PASS?: string;
}

const ALL_ACHIEVEMENT_IDS = [
  'warm_up_5m','first_wave','meloman_10h','meloman_50h','meloman_100h','headphones_legend','ears_of_steel_500h','sound_god_1000h','night_shift','night_owl_5h','night_watch','dead_inside_50h','early_bird_1h','coffee_vibes_10h','weekend_warrior_5h','tracks_10','tracks_100','tracks_1000','stuck_record','officially_dolboeb','repeat_maniac_50','bipolar_skips_25','skip_machine_200','skip_god_1000','vibe_killer_10','vibe_killer_50','neighbors_hate_1','neighbors_hate_15','mute_ninja_10','mute_ninja_50','pause_master_50','pause_master_300','shuffle_dj_10','repeat_lover_10','eq_wizard_1','audiophile_flac','betterinfo_spy','copy_pasta_5','hoarder_dl_1','hoarder_dl_20','cover_art_lover','stalker_50','photo_viewer_5','night_poet','volna_id_login','jam_first','party_dj','jam_king_25','jam_host_1','jam_host_10','jam_guest_1','jam_guest_10','jam_crowd_3','jam_crowd_5','jam_democracy','community_star','community_producer_5','community_liker_1','community_liker_15','community_saver_1','share_dealer_1','share_dealer_25','ym_listener_25','ym_listener_300','sp_listener_25','sp_listener_300','sc_listener_10','sc_listener_100','sc_listener_500','multiverse','dpi_hacker','sc_feat_hunter','wave_rider_1','wave_rider_20','fckcensor_fan','album_explorer_10','first_like','collector_50','collector_200','collector_500','collector_1000','archivist_2000','collector_5000','first_playlist','curator_playlists','curator_10','explorer_artists','explorer_150','fs_first','fs_20','stage_first','stage_10','stage_50','lyrics_reader_1','lyrics_reader_25','search_detective_10','search_detective_100','zen_master','style_changer','badge_flexer','bug_snitch_1','bug_uncle_2','bug_free_qa_3','bug_crash_hunter_5','bug_dev_nightmare_10','bug_breaker_20','bug_dushnila_50','ticket_hello_1','ticket_talk_3','ticket_psychologist_10','ticket_spam_25','ticket_resident_50','ticket_twitch_100','ticket_fixed_itself_1','ticket_false_alarm_3','ticket_fixer_5','ticket_closer_10','troll_victim_1','troll_rat_3','troll_clown_5','meme_skip_1','meme_skip_5','meme_skip_10','meme_skip_50','meme_skip_100','meme_skip_350','meme_skip_500','meme_skip_1500','meme_skip_3000','meme_skip_5000','meme_fast_1','meme_fast_3','meme_fast_5','meme_fast_20','meme_fast_35','meme_fast_100','meme_fast_250','meme_fast_500','meme_pause_1','meme_pause_5','meme_pause_15','meme_pause_25','meme_pause_100','meme_pause_200','meme_pause_500','meme_pause_1000','meme_volmax_3','meme_volmax_5','meme_volmax_10','meme_volmax_25','meme_volmax_50','meme_volmax_100','meme_mute_1','meme_mute_3','meme_mute_5','meme_mute_25','meme_mute_100','meme_mute_250','meme_rep_3','meme_rep_5','meme_rep_10','meme_rep_15','meme_rep_20','meme_rep_40','meme_rep_75','meme_rep_100','meme_shuf_1','meme_shuf_3','meme_shuf_25','meme_shuf_50','meme_shuf_100','meme_repmode_1','meme_repmode_3','meme_repmode_25','meme_repmode_50','soc_jchat_1','soc_jchat_5','soc_jchat_15','soc_jchat_50','soc_jchat_100','soc_jchat_250','soc_jchat_500','soc_kick_1','soc_kick_3','soc_kick_10','soc_kick_25','soc_kicked_1','soc_kicked_3','soc_kicked_5','soc_kicked_10','soc_friend_1','soc_friend_3','soc_friend_10','soc_friend_25','soc_friend_50','soc_prof_1','soc_prof_5','soc_prof_15','soc_prof_50','soc_prof_100','soc_prof_250','soc_jam_3','soc_jam_10','soc_jam_50','soc_jam_100','lis_play_1','lis_play_5','lis_play_25','lis_play_50','lis_play_250','lis_play_500','lis_play_2500','lis_play_5000','lis_play_10000','lis_night_10m','lis_night_30m','lis_night_2h','lis_night_10h','lis_night_30h','lis_night_100h','lis_morn_10m','lis_morn_2h','lis_morn_5h','lis_morn_20h','lis_wknd_1h','lis_wknd_10h','lis_wknd_30h','lis_tot_30m','lis_tot_5h','lis_tot_25h','lis_tot_100h_2','lis_tot_200h','col_like_5','col_like_15','col_like_30','col_like_100','col_like_300','col_like_750','col_like_1500','col_like_3000','col_like_10000','src_1','src_3','src_25','src_50','src_250','src_500','wav_5','wav_50','wav_100','serega_pirat_1','serega_pirat_knight','dynasty_1','dynasty_knight',
];

interface UserRow {
  id: string;
  username: string;
  avatar_url: string;
  gender?: string;
  email: string | null;
  password_hash: string | null;
  discord_id: string | null;
  telegram_id: string | null;
  tg_username?: string | null;
  equipped_badges: string;
  custom_badges_json?: string;
  hidden_badges_json?: string;
  achievements_json: string;
  liked_tracks_json?: string;
  liked_count?: number;
  liked_public?: number;
  today_seconds?: number;
  total_seconds?: number;
  month_seconds?: number;
  stats_month?: string;
  stats_override_at?: number;
  is_support?: number;
  mod_token?: string;
  banned?: number;
  ban_reason?: string;
  troll_cmd_json?: string;
  ach_reset_at?: number;
  created_at: number;
}

interface CustomBadgeRow {
  id: string;
  label: string;
  icon: string;
  color: string;
  description: string;
  created_at: number;
}

const CORS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, PUT, PATCH, DELETE, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type, Authorization, X-Admin-Key, X-Mod-Token',
};

const SECURITY_HEADERS: Record<string, string> = {
  'X-Content-Type-Options': 'nosniff',
  'X-Frame-Options': 'DENY',
  'Referrer-Policy': 'no-referrer',
  'Permissions-Policy': 'camera=(self), microphone=(self), geolocation=()',
  'Strict-Transport-Security': 'max-age=31536000; includeSubDomains',
};

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', ...CORS, ...SECURITY_HEADERS },
  });
}

function html(body: string, status = 200, noStore = false): Response {
  const headers: Record<string, string> = {
    'Content-Type': 'text/html; charset=utf-8',
    ...CORS,
    ...SECURITY_HEADERS,
  };
  if (noStore) headers['Cache-Control'] = 'no-store';
  return new Response(body, { status, headers });
}

async function sha256Hex(input: string): Promise<string> {
  const buf = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(input));
  return Array.from(new Uint8Array(buf))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

async function deriveAesKey(secret: string): Promise<CryptoKey> {
  const raw = await crypto.subtle.digest('SHA-256', new TextEncoder().encode('volna-at-rest:' + secret));
  return crypto.subtle.importKey('raw', raw, { name: 'AES-GCM' }, false, ['encrypt', 'decrypt']);
}

async function encryptAtRest(plain: string, secret: string): Promise<string> {
  if (!plain || !secret || plain.startsWith('enc:v1:')) return plain;
  const key = await deriveAesKey(secret);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ct = new Uint8Array(
    await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, new TextEncoder().encode(plain))
  );
  return `enc:v1:${b64url(iv)}:${b64url(ct)}`;
}

async function decryptAtRest(stored: string, secret: string): Promise<string> {
  if (!stored || !stored.startsWith('enc:v1:') || !secret) return stored;
  try {
    const parts = stored.split(':');
    if (parts.length !== 4) return '';
    const iv = b64urlDecode(parts[2]);
    const ct = b64urlDecode(parts[3]);
    const key = await deriveAesKey(secret);
    const pt = await crypto.subtle.decrypt({ name: 'AES-GCM', iv }, key, ct);
    return new TextDecoder().decode(pt);
  } catch {
    return '';
  }
}

async function makeGateCookie(scope: 'admin' | 'mod', secret: string): Promise<string> {
  if (!secret) return '';
  const sig = await sha256Hex(`volna-gate:${scope}:${secret}`);
  return `v1.${sig.slice(0, 48)}`;
}

async function hasValidGateCookie(req: Request, scope: 'admin' | 'mod', secret: string): Promise<boolean> {
  if (!secret) return false;
  const cookieHdr = req.headers.get('Cookie') || '';
  const name = scope === 'admin' ? 'volna_admin_gate' : 'volna_mod_gate';
  const expected = await makeGateCookie(scope, secret);
  for (const part of cookieHdr.split(';')) {
    const idx = part.indexOf('=');
    if (idx < 0) continue;
    if (part.slice(0, idx).trim() === name) {
      const val = part.slice(idx + 1).trim();
      return val.length > 0 && timingSafeEqual(val, expected);
    }
  }
  return false;
}

function notFound404(): Response {
  return new Response('Not Found', {
    status: 404,
    headers: { 'Content-Type': 'text/plain; charset=utf-8', ...SECURITY_HEADERS },
  });
}

function b64url(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

function b64urlDecode(str: string): Uint8Array {
  const pad = '='.repeat((4 - (str.length % 4)) % 4);
  const bin = atob(str.replace(/-/g, '+').replace(/_/g, '/') + pad);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function timingSafeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i++) {
    diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  }
  return diff === 0;
}

async function signJwt(sub: string, secret: string): Promise<string> {
  if (!secret) throw new Error('JWT_SECRET is not configured');
  const enc = new TextEncoder();
  const header = b64url(enc.encode(JSON.stringify({ alg: 'HS256', typ: 'JWT' })));
  const payload = b64url(
    enc.encode(JSON.stringify({ sub, exp: Math.floor(Date.now() / 1000) + 60 * 60 * 24 * 60 }))
  );
  const data = `${header}.${payload}`;
  const key = await crypto.subtle.importKey(
    'raw',
    enc.encode(secret),
    { name: 'HMAC', hash: 'SHA-256' },
    false,
    ['sign']
  );
  const sig = new Uint8Array(await crypto.subtle.sign('HMAC', key, enc.encode(data)));
  return `${data}.${b64url(sig)}`;
}

async function verifyJwt(token: string, secret: string): Promise<string | null> {
  if (!secret) return null;
  try {
    const parts = token.split('.');
    if (parts.length !== 3) return null;
    const header = JSON.parse(new TextDecoder().decode(b64urlDecode(parts[0])));
    if (header?.alg !== 'HS256') return null;
    const enc = new TextEncoder();
    const key = await crypto.subtle.importKey(
      'raw',
      enc.encode(secret),
      { name: 'HMAC', hash: 'SHA-256' },
      false,
      ['verify']
    );
    const ok = await crypto.subtle.verify(
      'HMAC',
      key,
      b64urlDecode(parts[2]),
      enc.encode(`${parts[0]}.${parts[1]}`)
    );
    if (!ok) return null;
    const payload = JSON.parse(new TextDecoder().decode(b64urlDecode(parts[1])));
    if (!payload.sub || typeof payload.exp !== 'number' || payload.exp < Math.floor(Date.now() / 1000)) {
      return null;
    }
    return String(payload.sub);
  } catch {
    return null;
  }
}

async function deleteVolnaUserCompletely(env: Env, userId: string): Promise<void> {
  const stmts = [
    env.DB.prepare('DELETE FROM ticket_messages WHERE ticket_id IN (SELECT id FROM bug_reports WHERE user_id = ?)').bind(userId),
    env.DB.prepare('DELETE FROM tg_ticket_links WHERE ticket_id IN (SELECT id FROM bug_reports WHERE user_id = ?)').bind(userId),
    env.DB.prepare('DELETE FROM bug_reports WHERE user_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM direct_messages WHERE from_id = ? OR to_id = ?').bind(userId, userId),
    env.DB.prepare('DELETE FROM friendships WHERE user_id = ? OR friend_id = ?').bind(userId, userId),
    env.DB.prepare('DELETE FROM playlist_likes WHERE user_id = ? OR playlist_id IN (SELECT id FROM community_playlists WHERE author_id = ?)').bind(userId, userId),
    env.DB.prepare('DELETE FROM community_playlists WHERE author_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM user_liked_chunks WHERE user_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM user_presence WHERE user_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM auth_nonces WHERE user_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM pending_invites WHERE inviter_id = ?').bind(userId),
    env.DB.prepare('DELETE FROM users WHERE id = ?').bind(userId),
  ];
  for (const s of stmts) {
    await s.run().catch(() => {});
  }
  await pushLiveHub(env, { targetUserId: userId, event: { type: 'refresh_me' } });
}

async function hashPassword(password: string, existingSalt?: string): Promise<string> {
  const enc = new TextEncoder();
  const saltBytes = existingSalt
    ? b64urlDecode(existingSalt)
    : crypto.getRandomValues(new Uint8Array(16));
  const key = await crypto.subtle.importKey('raw', enc.encode(password), 'PBKDF2', false, ['deriveBits']);
  const bits = await crypto.subtle.deriveBits(
    { name: 'PBKDF2', salt: saltBytes, iterations: 100_000, hash: 'SHA-256' },
    key,
    256
  );
  return `${b64url(saltBytes)}.${b64url(new Uint8Array(bits))}`;
}

async function verifyPassword(password: string, stored: string): Promise<boolean> {
  const [salt] = stored.split('.');
  if (!salt) return false;
  return timingSafeEqual(await hashPassword(password, salt), stored);
}

function requireAdmin(req: Request, env: Env): boolean {
  if (!env.ADMIN_SECRET) return false;
  const got = (req.headers.get('X-Admin-Key') || '').trim();
  return timingSafeEqual(got, env.ADMIN_SECRET);
}

function isUserAdmin(u: UserRow | null | undefined): boolean {
  return !!(u && !u.banned && u.custom_badges_json?.includes('"creator"'));
}

function isUserMod(u: UserRow | null | undefined): boolean {
  return !!(u && !u.banned && (u.is_support || u.custom_badges_json?.includes('"support"') || isUserAdmin(u)));
}

async function getAdminAuth(req: Request, env: Env): Promise<{ ok: boolean; user?: UserRow }> {
  if (requireAdmin(req, env)) return { ok: true };
  const user = await requireUser(req, env);
  if (isUserAdmin(user)) return { ok: true, user: user! };
  return { ok: false };
}

const STAFF_VOICE_ROOMS = [
  { id: 'staff-hq', name: '🎙️ Штаб' },
  { id: 'staff-reports', name: '🐞 Разбор репортов' },
  { id: 'staff-chill', name: '☕ Чилл' },
];

async function getModAuthFromToken(
  token: string,
  env: Env,
): Promise<{ ok: boolean; role: 'admin' | 'mod'; user?: UserRow } | null> {
  const tok = token.trim();
  if (!tok) return null;
  if (env.ADMIN_SECRET && timingSafeEqual(tok, env.ADMIN_SECRET)) {
    return { ok: true, role: 'admin' };
  }
  if (tok.startsWith('vmod_')) {
    const tokHash = 'sha256:' + (await sha256Hex(tok));
    const user = await env.DB.prepare("SELECT * FROM users WHERE (mod_token = ? OR mod_token = ?) AND mod_token != ''")
      .bind(tokHash, tok).first<UserRow>();
    if (user && isUserMod(user)) {
      return { ok: true, role: isUserAdmin(user) ? 'admin' : 'mod', user };
    }
    return null;
  }
  const uid = await verifyJwt(tok, env.JWT_SECRET);
  if (!uid) return null;
  const user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(uid).first<UserRow>();
  if (user && isUserMod(user)) {
    return { ok: true, role: isUserAdmin(user) ? 'admin' : 'mod', user };
  }
  return null;
}

async function getModAuth(req: Request, env: Env): Promise<{ ok: boolean; role: 'admin' | 'mod'; user?: UserRow } | null> {
  if (requireAdmin(req, env)) return { ok: true, role: 'admin' };
  const auth = req.headers.get('Authorization') || '';
  const bearer = auth.startsWith('Bearer ') ? auth.slice(7).trim() : '';
  const xMod = (req.headers.get('X-Mod-Token') || '').trim();
  const modTok = xMod || (bearer.startsWith('vmod_') ? bearer : '');
  if (modTok && modTok.startsWith('vmod_')) {
    const tokHash = 'sha256:' + (await sha256Hex(modTok));
    const user = await env.DB.prepare("SELECT * FROM users WHERE (mod_token = ? OR mod_token = ?) AND mod_token != ''")
      .bind(tokHash, modTok).first<UserRow>();
    if (user && isUserMod(user)) {
      return { ok: true, role: isUserAdmin(user) ? 'admin' : 'mod', user };
    }
    return null;
  }
  const user = await requireUser(req, env);
  if (user && isUserMod(user)) {
    return { ok: true, role: isUserAdmin(user) ? 'admin' : 'mod', user };
  }
  return null;
}

async function issueAndSendModInvite(
  env: Env,
  uid: string,
  forceRegen: boolean,
): Promise<{ mod_token: string; tg_sent: boolean }> {
  const row = await env.DB.prepare('SELECT id, username, telegram_id, mod_token FROM users WHERE id = ?')
    .bind(uid)
    .first<{ id: string; username: string; telegram_id?: string | null; mod_token?: string | null }>();
  if (!row) return { mod_token: '', tg_sent: false };
  const modToken = !forceRegen && row.mod_token && row.mod_token.startsWith('vmod_')
    ? row.mod_token
    : 'vmod_' + crypto.randomUUID().replace(/-/g, '');
  const storedModToken = 'sha256:' + (await sha256Hex(modToken));
  await env.DB.prepare('UPDATE users SET is_support = 1, mod_token = ? WHERE id = ?')
    .bind(storedModToken, uid).run();
  let tgSent = false;
  if (row.telegram_id) {
    const msg =
      `🛡️ <b>Доступ к Модер-панели Volna</b>\n\n` +
      `Привет, <b>${escHtml(row.username)}</b>! Тебе выданы права саппорта и модератора.\n\n` +
      `🔗 <b>Модер-панель (EU):</b> https://eu.volnamusic.online/mod\n` +
      `🇷🇺 <b>Зеркало для РФ (без VPN):</b> https://ru.volnamusic.online/mod\n` +
      `⚡ <b>Вход в 1 клик (EU):</b>\n<code>https://eu.volnamusic.online/mod?token=${modToken}</code>\n` +
      `⚡ <b>Вход в 1 клик (РФ):</b>\n<code>https://ru.volnamusic.online/mod?token=${modToken}</code>\n\n` +
      `🔑 <b>Личный токен:</b> <code>${modToken}</code>\n\n` +
      `<i>Также можно войти на странице /mod через кнопку «Войти через Telegram». Никому не передавай свою ссылку!</i>`;
    tgSent = await sendTgAndLink(env, row.telegram_id, msg);
  }
  return { mod_token: modToken, tg_sent: tgSent };
}

async function loadBadgeMap(env: Env): Promise<Map<string, CustomBadgeRow>> {
  const map = new Map<string, CustomBadgeRow>();
  try {
    const rows = (await env.DB.prepare('SELECT * FROM custom_badges ORDER BY created_at ASC').all<CustomBadgeRow>()).results;
    for (const r of rows) map.set(r.id, r);
  } catch {}
  return map;
}

function resolveCustomBadges(rawJson: string | undefined, badgeMap: Map<string, CustomBadgeRow>) {
  let ids: string[] = [];
  try { ids = JSON.parse(rawJson || '[]'); } catch {}
  if (!Array.isArray(ids)) return [];
  const out: { id: string; label: string; icon: string; color: string; description: string }[] = [];
  for (const id of ids) {
    const b = badgeMap.get(id);
    if (b) out.push({ id: b.id, label: b.label, icon: b.icon, color: b.color, description: b.description || '' });
  }
  return out;
}

function parseHiddenBadges(raw?: string): string[] {
  try {
    const arr = JSON.parse(raw || '[]');
    if (Array.isArray(arr)) return arr.filter((x): x is string => typeof x === 'string').slice(0, 20);
  } catch {}
  return [];
}

function resolveVisibleCustomBadges(
  customJson: string | undefined,
  hiddenJson: string | undefined,
  badgeMap: Map<string, CustomBadgeRow>
) {
  const hidden = new Set(parseHiddenBadges(hiddenJson));
  return resolveCustomBadges(customJson, badgeMap).filter((b) => !hidden.has(b.id));
}

function countAchievements(rawJson: string | undefined): number {
  try {
    const rawAch = JSON.parse(rawJson || '{}') as Record<string, unknown>;
    const unl =
      rawAch.v === 2 && rawAch.unlocked && typeof rawAch.unlocked === 'object'
        ? (rawAch.unlocked as Record<string, unknown>)
        : rawAch;
    return Object.keys(unl).length;
  } catch {
    return 0;
  }
}

function publicUser(u: UserRow, badgeMap?: Map<string, CustomBadgeRow>) {
  let badges: string[] = [];
  let achievements: Record<string, unknown> = {};
  let trollCmd: unknown = null;
  try { badges = JSON.parse(u.equipped_badges || '[]'); } catch {}
  try { achievements = JSON.parse(u.achievements_json || '{}'); } catch {}
  try { if (u.troll_cmd_json) trollCmd = JSON.parse(u.troll_cmd_json); } catch {}
  return {
    id: u.id,
    username: u.username,
    avatar_url: u.avatar_url || '',
    gender: u.gender || '',
    equipped_badges: badges,
    custom_badges: badgeMap ? resolveVisibleCustomBadges(u.custom_badges_json, u.hidden_badges_json, badgeMap) : [],
    all_custom_badges: badgeMap ? resolveCustomBadges(u.custom_badges_json, badgeMap) : [],
    hidden_badges: parseHiddenBadges(u.hidden_badges_json),
    achievements,
    has_discord: !!u.discord_id,
    has_telegram: !!u.telegram_id,
    has_email: !!u.email,
    liked_public: (u.liked_public ?? 1) !== 0,
    today_seconds: u.today_seconds || 0,
    total_seconds: u.total_seconds || 0,
    stats_override_at: u.stats_override_at || 0,
    is_support: !!(u.is_support),
    banned: !!(u.banned),
    ban_reason: u.ban_reason || '',
    troll_cmd: trollCmd,
    ach_reset_at: u.ach_reset_at || 0,
  };
}

function summarizeUser(u: UserRow, badgeMap?: Map<string, CustomBadgeRow>) {
  let badges: string[] = [];
  let likedCount = u.liked_count && u.liked_count > 0 ? u.liked_count : 0;
  try { badges = JSON.parse(u.equipped_badges || '[]'); } catch {}
  if (likedCount === 0) {
    try {
      const arr = JSON.parse(u.liked_tracks_json || '[]');
      if (Array.isArray(arr)) likedCount = arr.length;
    } catch {}
  }
  return {
    id: u.id,
    username: u.username,
    avatar_url: u.avatar_url || '',
    gender: u.gender || '',
    equipped_badges: badges,
    custom_badges: badgeMap ? resolveVisibleCustomBadges(u.custom_badges_json, u.hidden_badges_json, badgeMap) : [],
    liked_count: likedCount,
    today_seconds: u.today_seconds || 0,
    total_seconds: u.total_seconds || 0,
  };
}

function sanitizeGender(raw: unknown): 'male' | 'female' | '' {
  return raw === 'male' || raw === 'female' ? raw : '';
}

function sanitizeAvatarUrl(raw: unknown): string | null {
  if (typeof raw !== 'string') return null;
  const s = raw.trim();
  if (s === '') return '';
  if (s.startsWith('https://') && s.length <= 500) return s;
  if (/^data:image\/(png|jpeg|jpg|webp|gif);base64,[A-Za-z0-9+/=]+$/i.test(s) && s.length <= 900_000) {
    return s;
  }
  return null;
}

async function sendTgPhoto(
  env: Env,
  chatId: string | number,
  dataUrl: string,
  caption: string,
  ticketId?: string,
): Promise<boolean> {
  if (!env.TELEGRAM_BOT_TOKEN || !chatId) return false;
  try {
    const m = dataUrl.match(/^data:image\/(png|jpeg|jpg|webp);base64,([A-Za-z0-9+/=]+)$/i);
    if (!m) return false;
    const ext = m[1].toLowerCase() === 'jpeg' ? 'jpg' : m[1].toLowerCase();
    const bin = atob(m[2]);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
    const form = new FormData();
    form.append('chat_id', String(chatId));
    form.append('photo', new Blob([bytes], { type: `image/${m[1].toLowerCase()}` }), `screenshot.${ext}`);
    form.append('caption', caption);
    form.append('parse_mode', 'HTML');
    const resp = await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendPhoto`, {
      method: 'POST',
      body: form,
    });
    const data = (await resp.json().catch(() => ({}))) as { ok?: boolean; result?: { message_id?: number } };
    if (data?.ok && data.result?.message_id && ticketId) {
      await env.DB.prepare(
        'INSERT OR REPLACE INTO tg_ticket_links (chat_id, message_id, ticket_id) VALUES (?, ?, ?)'
      ).bind(String(chatId), data.result.message_id, ticketId).run().catch(() => {});
    }
    return !!data?.ok;
  } catch {
    return false;
  }
}

async function requireUser(req: Request, env: Env): Promise<UserRow | null> {
  const auth = req.headers.get('Authorization') || '';
  const tok = auth.startsWith('Bearer ') ? auth.slice(7).trim() : '';
  if (!tok) return null;
  const uid = await verifyJwt(tok, env.JWT_SECRET);
  if (!uid) return null;
  return (await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(uid).first<UserRow>()) ?? null;
}

function getLiveHub(env: Env): DurableObjectStub {
  return env.JAM_ROOM.get(env.JAM_ROOM.idFromName('__VOLNA_LIVE_HUB__'));
}

async function pushLiveHub(env: Env, payload: unknown): Promise<{ delivered: number }> {
  try {
    const res = await getLiveHub(env).fetch('https://hub/internal/push', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = (await res.json().catch(() => ({}))) as { delivered?: number };
    return { delivered: Number(data.delivered || 0) };
  } catch {
    return { delivered: 0 };
  }
}

async function getLiveOnline(env: Env): Promise<{
  online_count: number;
  map: Record<string, { jamCode: string | null; username?: string }>;
  users: string[];
  active_jams: { code: string; members: string[] }[];
  now_playing: Record<string, { title: string; artist: string; source: string; cover_url: string; isPlaying: boolean; updatedAt: number }>;
}> {
  try {
    const res = await getLiveHub(env).fetch('https://hub/internal/online');
    const data = (await res.json().catch(() => ({}))) as {
      online_count?: number;
      map?: Record<string, { jamCode: string | null; username?: string }>;
      users?: string[];
      active_jams?: { code: string; members: string[] }[];
      now_playing?: Record<string, { title: string; artist: string; source: string; cover_url: string; isPlaying: boolean; updatedAt: number }>;
    };
    return {
      online_count: Number(data.online_count || 0),
      map: data.map || {},
      users: data.users || [],
      active_jams: data.active_jams || [],
      now_playing: data.now_playing || {},
    };
  } catch {
    return { online_count: 0, map: {}, users: [], active_jams: [], now_playing: {} };
  }
}

async function resolveRemoteTarget(env: Env, requestedUid: string): Promise<string> {
  const clean = requestedUid.trim();
  if (clean) return clean;
  const live = await getLiveOnline(env);
  if (live.users.length === 0) return '';
  for (const uid of live.users) {
    const row = await env.DB.prepare('SELECT custom_badges_json FROM users WHERE id = ?')
      .bind(uid).first<{ custom_badges_json?: string }>();
    if (row?.custom_badges_json?.includes('"creator"')) return uid;
  }
  return live.users[0];
}

function escHtml(s: string): string {
  return String(s || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

async function getSupportTelegramIds(env: Env): Promise<string[]> {
  try {
    const rows = (await env.DB.prepare(
      `SELECT DISTINCT telegram_id FROM users
       WHERE telegram_id IS NOT NULL AND telegram_id != ''
         AND COALESCE(banned, 0) = 0
         AND (
           custom_badges_json LIKE '%"creator"%'
           OR (is_support = 1 AND custom_badges_json LIKE '%"support"%')
         )`
    ).all<{ telegram_id: string }>()).results;
    return rows.map((r) => String(r.telegram_id)).filter(Boolean);
  } catch {
    return [];
  }
}

async function sendTgAndLink(env: Env, chatId: string | number, htmlText: string, ticketId?: string): Promise<boolean> {
  if (!env.TELEGRAM_BOT_TOKEN || !chatId) return false;
  try {
    const resp = await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ chat_id: chatId, text: htmlText, parse_mode: 'HTML' }),
    });
    const data = (await resp.json().catch(() => ({}))) as { ok?: boolean; result?: { message_id?: number } };
    if (data?.ok && data.result?.message_id && ticketId) {
      await env.DB.prepare(
        'INSERT OR REPLACE INTO tg_ticket_links (chat_id, message_id, ticket_id) VALUES (?, ?, ?)'
      ).bind(String(chatId), data.result.message_id, ticketId).run().catch(() => {});
    }
    return !!data?.ok;
  } catch {
    return false;
  }
}

const CLOSED_TICKET_TTL_SEC = 15 * 60;

async function hashInviteIp(req: Request, env: Env): Promise<string> {
  const ip = (req.headers.get('CF-Connecting-IP') || '').trim();
  if (!ip) return '';
  const data = new TextEncoder().encode(`${ip}:${env.JWT_SECRET}`);
  const buf = await crypto.subtle.digest('SHA-256', data);
  return Array.from(new Uint8Array(buf))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

async function backfillTgUsernames(env: Env, rows: UserRow[]): Promise<void> {
  if (!env.TELEGRAM_BOT_TOKEN) return;
  const targets = rows.filter((u) => u.telegram_id && !u.tg_username).slice(0, 15);
  if (!targets.length) return;
  await Promise.all(
    targets.map(async (u) => {
      try {
        const resp = await fetch(
          `https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/getChat?chat_id=${encodeURIComponent(u.telegram_id!)}`
        );
        const data = (await resp.json().catch(() => ({}))) as { ok?: boolean; result?: { username?: string } };
        if (data?.ok && data.result) {
          const val = data.result.username ? String(data.result.username).trim().slice(0, 64) : '-';
          u.tg_username = val;
          await env.DB.prepare('UPDATE users SET tg_username = ? WHERE id = ?').bind(val, u.id).run().catch(() => {});
        }
      } catch {}
    })
  );
}

async function purgeExpiredClosedTickets(env: Env, nowSec: number): Promise<void> {
  const cutoff = nowSec - CLOSED_TICKET_TTL_SEC;
  const expiredCond =
    "SELECT id FROM bug_reports WHERE status = 'closed' AND (CASE WHEN updated_at > 0 THEN updated_at ELSE created_at END) <= ?";
  try {
    await env.DB.batch([
      env.DB.prepare(`DELETE FROM ticket_messages WHERE ticket_id IN (${expiredCond})`).bind(cutoff),
      env.DB.prepare(`DELETE FROM tg_ticket_links WHERE ticket_id IN (${expiredCond})`).bind(cutoff),
      env.DB.prepare(
        "DELETE FROM bug_reports WHERE status = 'closed' AND (CASE WHEN updated_at > 0 THEN updated_at ELSE created_at END) <= ?"
      ).bind(cutoff),
    ]);
  } catch {}
}

export default {
  async fetch(req: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: CORS });

    const url = new URL(req.url);
    const path = url.pathname;
    const now = Math.floor(Date.now() / 1000);

    try {
      if ((path === '/' || path === '/index.html') && req.method === 'GET') {
        return html(LANDING_HTML);
      }
      if (path === '/health') return json({ ok: true, service: 'volna-cloud' });

      // ── Email Auth ──
      if (path === '/auth/email/register' && req.method === 'POST') {
        const body = (await req.json()) as { email?: string; password?: string; username?: string; gender?: string };
        const email = (body.email || '').trim().toLowerCase();
        const password = body.password || '';
        const username = (body.username || email.split('@')[0] || 'Слушатель').trim().slice(0, 32);
        const gender = sanitizeGender(body.gender);
        if (!email.includes('@') || password.length < 6 || password.length > 128) {
          return json({ error: 'Нужен корректный email и пароль от 6 до 128 символов' }, 400);
        }
        const exists = await env.DB.prepare('SELECT id FROM users WHERE email = ?').bind(email).first();
        if (exists) return json({ error: 'Этот email уже зарегистрирован' }, 409);

        const id = crypto.randomUUID();
        const pwHash = await hashPassword(password);
        await env.DB.prepare(
          'INSERT INTO users (id, username, email, password_hash, gender, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(id, username, email, pwHash, gender, now).run();
        const user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(id).first<UserRow>();
        const token = await signJwt(id, env.JWT_SECRET);
        return json({ token, user: user ? publicUser(user) : null });
      }

      if (path === '/auth/email/login' && req.method === 'POST') {
        const body = (await req.json()) as { email?: string; password?: string };
        const email = (body.email || '').trim().toLowerCase();
        const password = body.password || '';
        if (password.length > 128) {
          return json({ error: 'Неверный email или пароль' }, 401);
        }
        const user = await env.DB.prepare('SELECT * FROM users WHERE email = ?').bind(email).first<UserRow>();
        if (!user || !user.password_hash || !(await verifyPassword(password, user.password_hash))) {
          return json({ error: 'Неверный email или пароль' }, 401);
        }
        const token = await signJwt(user.id, env.JWT_SECRET);
        return json({ token, user: publicUser(user) });
      }

      // ── Telegram Bot Auth ──
      if (path === '/auth/telegram/start' && req.method === 'POST') {
        const viewer = await requireUser(req, env);
        const nonce = crypto.randomUUID().replace(/-/g, '').slice(0, 20);
        await env.DB.prepare(
          'INSERT INTO auth_nonces (nonce, provider, link_user_id, expires_at) VALUES (?, ?, ?, ?)'
        ).bind(nonce, 'telegram', viewer?.id ?? null, now + 600).run();
        const botUser = env.TELEGRAM_BOT_USERNAME || 'volna_auth_bot';
        return json({
          nonce,
          bot_url: `https://t.me/${botUser}?start=login_${nonce}`,
          tg_url: `tg://resolve?domain=${botUser}&start=login_${nonce}`,
        });
      }

      if (path === '/webhook/telegram' && req.method === 'POST') {
        if (env.TELEGRAM_WEBHOOK_SECRET) {
          const gotSecret = req.headers.get('X-Telegram-Bot-Api-Secret-Token') || '';
          if (!timingSafeEqual(gotSecret, env.TELEGRAM_WEBHOOK_SECRET)) {
            return json({ error: 'Forbidden' }, 403);
          }
        }
        const update = (await req.json()) as {
          message?: {
            chat: { id: number };
            from?: { id: number; username?: string; first_name?: string };
            text?: string;
            reply_to_message?: { message_id: number; text?: string };
          };
          callback_query?: {
            id: string;
            from: { id: number; username?: string; first_name?: string };
            message?: { chat: { id: number }; message_id: number };
            data?: string;
          };
        };
        const cb = update.callback_query;
        if (cb && cb.from && cb.data && cb.data.startsWith('gender_login:')) {
          const parts = cb.data.split(':');
          const cbNonce = (parts[1] || '').trim();
          const cbGender = sanitizeGender(parts[2]);
          const tgId = String(cb.from.id);
          if (cbNonce && cbGender) {
            const row = await env.DB.prepare(
              'SELECT nonce, link_user_id FROM auth_nonces WHERE nonce = ? AND provider = ? AND expires_at > ? AND token IS NULL'
            ).bind(cbNonce, 'telegram', now).first<{ nonce: string; link_user_id: string | null }>();
            if (row) {
              await env.DB.prepare('UPDATE users SET gender = ? WHERE telegram_id = ?').bind(cbGender, tgId).run();
              const user = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?').bind(tgId).first<UserRow>();
              if (user) {
                const token = await signJwt(user.id, env.JWT_SECRET);
                await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
                  .bind(token, user.id, cbNonce).run();
              }
              if (env.TELEGRAM_BOT_TOKEN) {
                await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/answerCallbackQuery`, {
                  method: 'POST',
                  headers: { 'Content-Type': 'application/json' },
                  body: JSON.stringify({ callback_query_id: cb.id, text: 'Пол сохранён!' }),
                }).catch(() => {});
                if (cb.message?.chat?.id) {
                  await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({
                      chat_id: cb.message.chat.id,
                      text: `✅ Пол выбран (${cbGender === 'male' ? '♂ Мужской' : '♀ Женский'})! Вход в Volna подтверждён — можно вернуться в приложение.`,
                    }),
                  }).catch(() => {});
                }
              }
            }
          }
          return json({ ok: true });
        }
        const msg = update.message;
        const text = (msg?.text || '').trim();
        if (msg?.from?.id) {
          const liveTgUname = (msg.from.username || '').trim().slice(0, 64);
          if (liveTgUname) {
            await env.DB.prepare('UPDATE users SET tg_username = ? WHERE telegram_id = ?')
              .bind(liveTgUname, String(msg.from.id)).run().catch(() => {});
          }
        }
        if (msg && msg.from && text.startsWith('/start login_')) {
          const nonce = text.slice('/start login_'.length).trim();
          const row = await env.DB.prepare(
            'SELECT nonce, link_user_id FROM auth_nonces WHERE nonce = ? AND provider = ? AND expires_at > ? AND token IS NULL'
          ).bind(nonce, 'telegram', now).first<{ nonce: string; link_user_id: string | null }>();
          if (row) {
            const tgId = String(msg.from.id);
            const tgUname = (msg.from.username || '').trim().slice(0, 64);
            const uname = (msg.from.username || msg.from.first_name || `tg_${tgId}`).slice(0, 32);
            let user: UserRow | null = null;
            let replyText = '';
            if (row.link_user_id) {
              const conflict = await env.DB.prepare('SELECT id FROM users WHERE telegram_id = ? AND id != ?')
                .bind(tgId, row.link_user_id).first();
              if (conflict) {
                replyText = 'Этот Telegram уже привязан к другому аккаунту Volna ID.';
              } else {
                await env.DB.prepare('UPDATE users SET telegram_id = ?, tg_username = ? WHERE id = ?')
                  .bind(tgId, tgUname, row.link_user_id).run();
                user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(row.link_user_id).first<UserRow>();
                replyText = `Telegram (@${uname}) успешно привязан к твоему Volna ID!`;
              }
            } else {
              user = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?').bind(tgId).first<UserRow>();
              if (!user) {
                const id = crypto.randomUUID();
                await env.DB.prepare(
                  'INSERT INTO users (id, username, telegram_id, tg_username, created_at) VALUES (?, ?, ?, ?, ?)'
                ).bind(id, uname, tgId, tgUname, now).run();
                user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(id).first<UserRow>();
              } else if (tgUname && user.tg_username !== tgUname) {
                await env.DB.prepare('UPDATE users SET tg_username = ? WHERE id = ?').bind(tgUname, user.id).run();
              }
              replyText = `Вход в Volna подтверждён для @${uname}! Можно вернуться в приложение.`;
            }
            if (user) {
              if (!row.link_user_id && !user.gender) {
                if (env.TELEGRAM_BOT_TOKEN) {
                  await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
                    method: 'POST',
                    headers: { 'Content-Type': 'application/json' },
                    body: JSON.stringify({
                      chat_id: msg.chat.id,
                      text: `Привет, @${uname}! Для завершения регистрации в Volna выбери свой пол:`,
                      reply_markup: {
                        inline_keyboard: [[
                          { text: '♂ Мужской', callback_data: `gender_login:${nonce}:male` },
                          { text: '♀ Женский', callback_data: `gender_login:${nonce}:female` },
                        ]],
                      },
                    }),
                  }).catch(() => {});
                }
                return json({ ok: true });
              }
              const token = await signJwt(user.id, env.JWT_SECRET);
              await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
                .bind(token, user.id, nonce).run();
            }
            if (env.TELEGRAM_BOT_TOKEN && replyText) {
              await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ chat_id: msg.chat.id, text: replyText }),
              }).catch(() => {});
            }
          }
        } else if (msg && msg.from && text.startsWith('/start staff_')) {
          const nonce = text.slice('/start staff_'.length).trim();
          const row = await env.DB.prepare(
            "SELECT nonce, provider FROM auth_nonces WHERE nonce = ? AND provider IN ('staff_admin', 'staff_mod') AND expires_at > ? AND token IS NULL"
          ).bind(nonce, now).first<{ nonce: string; provider: string }>();
          if (row) {
            const tgId = String(msg.from.id);
            const uname = (msg.from.username || msg.from.first_name || `tg_${tgId}`).slice(0, 32);
            const user = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?').bind(tgId).first<UserRow>();
            const allowed = row.provider === 'staff_admin' ? isUserAdmin(user) : isUserMod(user);
            let replyText = '⛔ У вас нет прав доступа к этой панели.';
            if (user && allowed) {
              const token = await signJwt(user.id, env.JWT_SECRET);
              await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
                .bind(token, user.id, nonce).run();
              const pName = row.provider === 'staff_admin' ? 'Admin' : 'Mod';
              replyText = `✅ Вход в панель Volna (${pName}) подтверждён для @${uname}! Можно вернуться в браузер.`;
            }
            if (env.TELEGRAM_BOT_TOKEN) {
              await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
                method: 'POST',
                headers: { 'Content-Type': 'application/json' },
                body: JSON.stringify({ chat_id: msg.chat.id, text: replyText }),
              }).catch(() => {});
            }
          }
        } else if (msg && msg.from && (text === '/admin' || text.startsWith('/admin ') || text === '/mod' || text.startsWith('/mod '))) {
          const tgId = String(msg.from.id);
          const user = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?').bind(tgId).first<UserRow>();
          const wantAdmin = text === '/admin' || text.startsWith('/admin ');
          const allowed = wantAdmin ? isUserAdmin(user) : isUserMod(user);
          let replyText = '⛔ У вас нет прав доступа к этой панели.';
          if (user && allowed) {
            const staffTok = await signJwt(user.id, env.JWT_SECRET);
            const route = wantAdmin ? 'admin' : 'mod';
            const title = wantAdmin ? '👑 Админ-панель Volna' : '🛡️ Модер-панель Volna';
            replyText =
              `${title}\n\n` +
              `🇪🇺 EU: https://eu.volnamusic.online/${route}?token=${staffTok}\n` +
              `🇷🇺 RU: https://ru.volnamusic.online/${route}?token=${staffTok}\n\n` +
              `Открой ссылку — доступ сохранится на 30 дней.`;
          }
          if (env.TELEGRAM_BOT_TOKEN) {
            await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify({ chat_id: msg.chat.id, text: replyText, disable_web_page_preview: true }),
            }).catch(() => {});
          }
        } else if (msg && msg.from && msg.reply_to_message && text) {
          const linkRow = await env.DB.prepare(
            'SELECT ticket_id FROM tg_ticket_links WHERE chat_id = ? AND message_id = ?'
          ).bind(String(msg.chat.id), msg.reply_to_message.message_id).first<{ ticket_id: string }>();
          let ticketId = linkRow?.ticket_id || '';
          if (!ticketId && msg.reply_to_message.text) {
            const m = msg.reply_to_message.text.match(/#([a-zA-Z0-9-]{6,16})/);
            if (m) ticketId = m[1];
          }
          if (ticketId) {
            const ticket = await env.DB.prepare('SELECT * FROM bug_reports WHERE id = ?')
              .bind(ticketId).first<{ id: string; user_id: string; username: string; category: string; status?: string }>();
            const sender = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?')
              .bind(String(msg.from.id)).first<UserRow>();
            if (ticket && sender) {
              const isSup = !!(
                sender.is_support ||
                sender.custom_badges_json?.includes('"creator"') ||
                sender.custom_badges_json?.includes('"support"')
              );
              const isAuthor = !!(ticket.user_id && sender.id === ticket.user_id);
              const isCloseCmd = text.toLowerCase() === '/close' || text.toLowerCase() === 'закрыть';
              const tsMs = Date.now();
              if (isSup) {
                if (isCloseCmd) {
                  await env.DB.prepare("UPDATE bug_reports SET status = 'closed', updated_at = ? WHERE id = ?")
                    .bind(now, ticket.id).run();
                  const sysMsg = {
                    id: crypto.randomUUID().slice(0, 12),
                    ticket_id: ticket.id,
                    sender_role: 'system',
                    sender_name: 'Система',
                    text: `Тикет закрыт поддержкой (${sender.username})`,
                    created_at: tsMs,
                  };
                  await env.DB.prepare(
                    'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
                  ).bind(sysMsg.id, ticket.id, 'system', 'Система', sysMsg.text, tsMs).run();
                  if (ticket.user_id) {
                    await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_update', ticket_id: ticket.id, status: 'closed', message: sysMsg } });
                    const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
                    if (author?.telegram_id && author.telegram_id !== String(msg.chat.id)) {
                      await sendTgAndLink(env, author.telegram_id, `✅ Тикет <code>#${escHtml(ticket.id)}</code> закрыт поддержкой.`);
                    }
                  }
                  await sendTgAndLink(env, msg.chat.id, `✅ Тикет <code>#${escHtml(ticket.id)}</code> закрыт.`);
                } else {
                  const cleanText = text.slice(0, 1500);
                  await env.DB.prepare("UPDATE bug_reports SET status = 'open', updated_at = ? WHERE id = ?")
                    .bind(now, ticket.id).run();
                  const supMsg = {
                    id: crypto.randomUUID().slice(0, 12),
                    ticket_id: ticket.id,
                    sender_role: 'support',
                    sender_name: sender.username,
                    text: cleanText,
                    created_at: tsMs,
                  };
                  await env.DB.prepare(
                    'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
                  ).bind(supMsg.id, ticket.id, 'support', sender.username, cleanText, tsMs).run();
                  if (ticket.user_id) {
                    await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_message', ticket_id: ticket.id, message: supMsg } });
                    const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
                    if (author?.telegram_id && author.telegram_id !== String(msg.chat.id)) {
                      await sendTgAndLink(
                        env,
                        author.telegram_id,
                        `🛟 <b>Ответ поддержки по тикету</b> <code>#${escHtml(ticket.id)}</code>\n👤 ${escHtml(sender.username)}:\n\n${escHtml(cleanText)}\n\n<i>↩️ Ответь Reply на это сообщение или напиши в приложении Volna</i>`,
                        ticket.id
                      );
                    }
                  }
                  await sendTgAndLink(env, msg.chat.id, `✅ Ответ доставлен в тикет <code>#${escHtml(ticket.id)}</code>.`);
                }
              } else if (isAuthor) {
                if (ticket.status === 'closed') {
                  await sendTgAndLink(env, msg.chat.id, `Тикет <code>#${escHtml(ticket.id)}</code> уже закрыт. Создай новое обращение в приложении.`);
                } else if (isCloseCmd) {
                  await env.DB.prepare("UPDATE bug_reports SET status = 'closed', updated_at = ? WHERE id = ?")
                    .bind(now, ticket.id).run();
                  const sysMsg = {
                    id: crypto.randomUUID().slice(0, 12),
                    ticket_id: ticket.id,
                    sender_role: 'system',
                    sender_name: 'Система',
                    text: 'Тикет закрыт пользователем',
                    created_at: tsMs,
                  };
                  await env.DB.prepare(
                    'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
                  ).bind(sysMsg.id, ticket.id, 'system', 'Система', sysMsg.text, tsMs).run();
                  await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_update', ticket_id: ticket.id, status: 'closed', message: sysMsg } });
                  const supIds = await getSupportTelegramIds(env);
                  await Promise.all(supIds.map((sid) => sendTgAndLink(env, sid, `⚫ Пользователь закрыл тикет <code>#${escHtml(ticket.id)}</code>.`)));
                  await sendTgAndLink(env, msg.chat.id, `✅ Тикет <code>#${escHtml(ticket.id)}</code> закрыт.`);
                } else {
                  const cleanText = text.slice(0, 1500);
                  await env.DB.prepare('UPDATE bug_reports SET updated_at = ? WHERE id = ?').bind(now, ticket.id).run();
                  const usrMsg = {
                    id: crypto.randomUUID().slice(0, 12),
                    ticket_id: ticket.id,
                    sender_role: 'user',
                    sender_name: sender.username,
                    text: cleanText,
                    created_at: tsMs,
                  };
                  await env.DB.prepare(
                    'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
                  ).bind(usrMsg.id, ticket.id, 'user', sender.username, cleanText, tsMs).run();
                  await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_message', ticket_id: ticket.id, message: usrMsg } });
                  const supIds = await getSupportTelegramIds(env);
                  await Promise.all(
                    supIds.map((sid) =>
                      sendTgAndLink(
                        env,
                        sid,
                        `💬 <b>Новое сообщение в тикете</b> <code>#${escHtml(ticket.id)}</code>\n👤 ${escHtml(sender.username)}:\n\n${escHtml(cleanText)}\n\n<i>↩️ Ответь Reply чтобы написать в чат (или /close)</i>`,
                        ticket.id
                      )
                    )
                  );
                  await sendTgAndLink(env, msg.chat.id, `✅ Отправлено в тикет <code>#${escHtml(ticket.id)}</code>.`);
                }
              }
            }
          }
        }
        return json({ ok: true });
      }

      // ── Discord OAuth2 Auth ──
      if (path === '/auth/discord/start' && req.method === 'GET') {
        const rawNonce = url.searchParams.get('nonce') || '';
        const nonce = /^[a-zA-Z0-9_-]{20,64}$/.test(rawNonce)
          ? rawNonce
          : crypto.randomUUID().replace(/-/g, '').slice(0, 24);
        const linkToken = url.searchParams.get('link_token') || '';
        const linkUid = linkToken ? await verifyJwt(linkToken, env.JWT_SECRET) : null;
        await env.DB.prepare(
          'INSERT OR IGNORE INTO auth_nonces (nonce, provider, link_user_id, expires_at) VALUES (?, ?, ?, ?)'
        ).bind(nonce, 'discord', linkUid, now + 600).run();
        const cid = env.DISCORD_CLIENT_ID || '';
        const isMobile = url.searchParams.get('mobile') === '1';
        const stateVal = isMobile ? `${nonce}:mobile` : nonce;
        const redirectUri = `${url.origin}/auth/discord/callback`;
        const authUrl = `https://discord.com/api/oauth2/authorize?client_id=${encodeURIComponent(cid)}&redirect_uri=${encodeURIComponent(redirectUri)}&response_type=code&scope=identify&state=${encodeURIComponent(stateVal)}`;
        return Response.redirect(authUrl, 302);
      }

      if (path === '/auth/discord/callback' && req.method === 'GET') {
        const code = url.searchParams.get('code') || '';
        const rawState = url.searchParams.get('state') || '';
        const isMobile = rawState.endsWith(':mobile');
        const nonce = isMobile ? rawState.slice(0, -7) : rawState;
        if (!code || !nonce || !env.DISCORD_CLIENT_SECRET || !env.DISCORD_CLIENT_ID) {
          return html('<h2>Ошибка авторизации Discord</h2>', 400);
        }
        const pendingNonce = await env.DB.prepare(
          'SELECT nonce, link_user_id FROM auth_nonces WHERE nonce = ? AND provider = ? AND expires_at > ? AND token IS NULL'
        ).bind(nonce, 'discord', now).first<{ nonce: string; link_user_id: string | null }>();
        if (!pendingNonce) {
          return html('<h2>Сессия входа устарела или уже использована</h2>', 400);
        }
        const tokRes = await fetch('https://discord.com/api/oauth2/token', {
          method: 'POST',
          headers: {
            'Content-Type': 'application/x-www-form-urlencoded',
            'Accept': 'application/json',
            'User-Agent': 'VolnaCloud/1.0 (+https://volnamusic.online)',
          },
          body: new URLSearchParams({
            client_id: env.DISCORD_CLIENT_ID,
            client_secret: env.DISCORD_CLIENT_SECRET,
            grant_type: 'authorization_code',
            code,
            redirect_uri: `${url.origin}/auth/discord/callback`,
          }),
        });
        const tokJson = (await tokRes.json().catch(() => ({}))) as {
          access_token?: string;
          error?: string;
          error_description?: string;
        };
        if (!tokJson.access_token) {
          console.error('[discord token error]', tokRes.status, tokJson.error, tokJson.error_description);
          const det = tokJson.error ? ` (${escHtml(tokJson.error)})` : '';
          return html(`<h2>Не удалось получить токен Discord${det}</h2>`, 400);
        }

        const meRes = await fetch('https://discord.com/api/users/@me', {
          headers: {
            Authorization: `Bearer ${tokJson.access_token}`,
            'User-Agent': 'VolnaCloud/1.0 (+https://volnamusic.online)',
          },
        });
        const me = (await meRes.json()) as { id?: string; username?: string; global_name?: string; avatar?: string };
        if (!me.id) return html('<h2>Не удалось прочитать профиль Discord</h2>', 400);

        const av = me.avatar ? `https://cdn.discordapp.com/avatars/${me.id}/${me.avatar}.png` : '';
        const uname = (me.global_name || me.username || 'Discord User').slice(0, 32);
        let user: UserRow | null = null;
        if (pendingNonce.link_user_id) {
          const conflict = await env.DB.prepare('SELECT id FROM users WHERE discord_id = ? AND id != ?')
            .bind(me.id, pendingNonce.link_user_id).first();
          if (conflict) {
            return html('<h2>Этот Discord уже привязан к другому аккаунту Volna ID</h2>', 409);
          }
          await env.DB.prepare(
            "UPDATE users SET discord_id = ?, avatar_url = CASE WHEN avatar_url = '' OR avatar_url IS NULL THEN ? ELSE avatar_url END WHERE id = ?"
          ).bind(me.id, av, pendingNonce.link_user_id).run();
          user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(pendingNonce.link_user_id).first<UserRow>();
        } else {
          user = await env.DB.prepare('SELECT * FROM users WHERE discord_id = ?').bind(me.id).first<UserRow>();
          if (!user) {
            const id = crypto.randomUUID();
            await env.DB.prepare(
              'INSERT INTO users (id, username, avatar_url, discord_id, created_at) VALUES (?, ?, ?, ?, ?)'
            ).bind(id, uname, av, me.id, now).run();
            user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(id).first<UserRow>();
          }
        }
        if (user && !pendingNonce.link_user_id && !user.gender) {
          await env.DB.prepare('UPDATE auth_nonces SET user_id = ? WHERE nonce = ?').bind(user.id, nonce).run();
          return html(`<!doctype html><html lang="ru"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Выбор пола — Volna</title>
<style>body{margin:0;min-height:100vh;display:grid;place-items:center;background:#0d1018;color:#fff;font-family:system-ui,sans-serif;padding:20px}.box{max-width:360px;width:100%;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.14);border-radius:20px;padding:24px;text-align:center;display:flex;flex-direction:column;gap:12px}.row{display:flex;gap:10px}.btn{flex:1;padding:12px;border-radius:12px;border:1px solid rgba(255,255,255,0.16);background:rgba(168,85,247,0.22);color:#fff;font-size:15px;font-weight:700;cursor:pointer}.btn:hover{background:rgba(168,85,247,0.42)}</style></head><body>
<div class="box" id="box"><h2 style="margin:0">Последний шаг!</h2><p style="margin:0;color:#a1a1b5;font-size:13.5px">Выбери пол для завершения регистрации в Volna:</p>
<div class="row"><button class="btn" onclick="pick('male')">♂ Мужской</button><button class="btn" onclick="pick('female')">♀ Женский</button></div></div>
<script>async function pick(g){const r=await fetch('/auth/complete-gender',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({nonce:${JSON.stringify(nonce)},gender:g})});if(r.ok){document.getElementById('box').innerHTML='<h2>Готово!</h2><p style="color:#a1a1b5">Эту вкладку можно закрыть и вернуться в Volna.</p>';}}</script></body></html>`);
        }
        if (user) {
          const token = await signJwt(user.id, env.JWT_SECRET);
          await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
            .bind(token, user.id, nonce).run();
          if (isMobile) {
            return Response.redirect(`${url.origin}/app?token=${encodeURIComponent(token)}`, 302);
          }
        }
        return html(
          '<!doctype html><html><body style="background:#0d1018;color:#fff;font-family:sans-serif;display:grid;place-items:center;height:100vh"><div><h2>Готово!</h2><p>Эту вкладку можно закрыть и вернуться в Volna.</p></div></body></html>'
        );
      }

      if (path === '/auth/complete-gender' && req.method === 'POST') {
        const body = (await req.json().catch(() => ({}))) as { nonce?: string; gender?: string };
        const nonce = (body.nonce || '').trim();
        const gender = sanitizeGender(body.gender);
        if (!nonce || !gender) return json({ error: 'Выберите пол' }, 400);
        const row = await env.DB.prepare(
          'SELECT nonce, user_id FROM auth_nonces WHERE nonce = ? AND token IS NULL AND user_id IS NOT NULL AND expires_at > ?'
        ).bind(nonce, now).first<{ nonce: string; user_id: string }>();
        if (!row) return json({ error: 'Сессия входа истекла' }, 400);
        await env.DB.prepare('UPDATE users SET gender = ? WHERE id = ?').bind(gender, row.user_id).run();
        const token = await signJwt(row.user_id, env.JWT_SECRET);
        await env.DB.prepare('UPDATE auth_nonces SET token = ? WHERE nonce = ?').bind(token, nonce).run();
        return json({ ok: true });
      }

      if (path === '/auth/poll' && req.method === 'GET') {
        const nonce = url.searchParams.get('nonce') || '';
        await env.DB.prepare('DELETE FROM auth_nonces WHERE expires_at < ?').bind(now).run().catch(() => {});
        const row = await env.DB.prepare('SELECT * FROM auth_nonces WHERE nonce = ?').bind(nonce).first<{
          token: string | null;
          user_id: string | null;
          expires_at: number;
        }>();
        if (!row || row.expires_at < now) return json({ status: 'expired' });
        if (!row.token || !row.user_id) return json({ status: 'pending' });
        const user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(row.user_id).first<UserRow>();
        const badgeMap = await loadBadgeMap(env);
        await env.DB.prepare('DELETE FROM auth_nonces WHERE nonce = ?').bind(nonce).run().catch(() => {});
        return json({ status: 'done', token: row.token, user: user ? publicUser(user, badgeMap) : null });
      }

      // ── Profile, Linking & Achievements Sync ──
      if (path === '/me' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const clientType = (url.searchParams.get('client') || 'desktop').trim();
        await env.DB.prepare(
          `INSERT INTO user_presence (user_id, username, client_type, last_seen_at)
           VALUES (?, ?, ?, ?)
           ON CONFLICT(user_id) DO UPDATE SET
             username = excluded.username,
             last_seen_at = excluded.last_seen_at,
             client_type = CASE WHEN excluded.client_type = 'desktop' THEN 'desktop' ELSE user_presence.client_type END`
        ).bind(user.id, user.username, clientType === 'mobile' ? 'mobile' : 'desktop', now).run().catch(() => {});

        let pendingCmd: unknown = null;
        let mobilePlayback: unknown = null;
        let activeJamCode: string | null = null;
        const pres = await env.DB.prepare('SELECT pending_cmd_json, now_playing_json, jam_code, last_seen_at FROM user_presence WHERE user_id = ?')
          .bind(user.id).first<{ pending_cmd_json?: string; now_playing_json?: string; jam_code?: string; last_seen_at?: number }>().catch(() => null);
        if (pres?.jam_code && now - Number(pres.last_seen_at || 0) < 300) {
          activeJamCode = pres.jam_code;
        }
        if (pres?.pending_cmd_json && clientType !== 'mobile') {
          try {
            pendingCmd = JSON.parse(pres.pending_cmd_json);
            await env.DB.prepare("UPDATE user_presence SET pending_cmd_json = '' WHERE user_id = ?").bind(user.id).run().catch(() => {});
          } catch {}
        }
        if (pres?.now_playing_json) {
          try {
            const np = JSON.parse(pres.now_playing_json) as { device?: string; updatedAt?: number };
            if (np?.device === 'mobile' && Date.now() - Number(np.updatedAt || 0) < 120_000) {
              mobilePlayback = np;
            }
          } catch {}
        }

        ctx.waitUntil(
          getLiveHub(env).fetch('https://hub/internal/heartbeat', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ userId: user.id, username: user.username, clientType }),
          }).catch(() => {})
        );
        const badgeMap = await loadBadgeMap(env);
        let devAnnouncement: unknown = null;
        try {
          const annRow = await env.DB.prepare("SELECT value FROM app_meta WHERE key = 'dev_announcement'")
            .first<{ value?: string }>();
          if (annRow?.value) devAnnouncement = JSON.parse(annRow.value);
        } catch {}
        return json({ user: publicUser(user, badgeMap), pending_remote_cmd: pendingCmd, mobile_playback: mobilePlayback, dev_announcement: devAnnouncement, active_jam_code: activeJamCode });
      }

      if (path === '/me/unlink' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json().catch(() => ({}))) as { provider?: string };
        const provider = (body.provider || '').trim().toLowerCase();
        if (!['telegram', 'discord', 'email'].includes(provider)) {
          return json({ error: 'Неизвестный способ входа' }, 400);
        }
        const hasTg = !!user.telegram_id;
        const hasDc = !!user.discord_id;
        const hasEm = !!(user.email && user.password_hash);
        const count = (hasTg ? 1 : 0) + (hasDc ? 1 : 0) + (hasEm ? 1 : 0);
        const isLinked =
          (provider === 'telegram' && hasTg) ||
          (provider === 'discord' && hasDc) ||
          (provider === 'email' && hasEm);
        if (!isLinked) return json({ error: 'Этот способ входа не привязан' }, 400);
        if (count <= 1) {
          return json({ error: 'Нельзя отвязать единственный способ входа. Сначала привяжи другой или удали аккаунт.' }, 400);
        }
        if (provider === 'telegram') {
          await env.DB.prepare('UPDATE users SET telegram_id = NULL, telegram_username = NULL WHERE id = ?').bind(user.id).run();
        } else if (provider === 'discord') {
          await env.DB.prepare('UPDATE users SET discord_id = NULL WHERE id = ?').bind(user.id).run();
        } else if (provider === 'email') {
          await env.DB.prepare('UPDATE users SET email = NULL, password_hash = NULL WHERE id = ?').bind(user.id).run();
        }
        const updated = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(user.id).first<UserRow>();
        const badgeMap = await loadBadgeMap(env);
        return json({ ok: true, user: updated ? publicUser(updated, badgeMap) : null });
      }

      if (path === '/me' && req.method === 'DELETE') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        let isCreator = false;
        try {
          const arr = JSON.parse(user.custom_badges_json || '[]');
          if (Array.isArray(arr) && arr.includes('creator')) isCreator = true;
        } catch {}
        if (isCreator) {
          return json({ error: 'Аккаунт Создателя нельзя удалить' }, 403);
        }
        const body = (await req.json().catch(() => ({}))) as { confirm_username?: string };
        if ((body.confirm_username || '').trim().toLowerCase() !== (user.username || '').trim().toLowerCase()) {
          return json({ error: 'Введённый никнейм не совпадает с вашим' }, 400);
        }
        await deleteVolnaUserCompletely(env, user.id);
        return json({ ok: true });
      }

      if (path === '/me/link/email' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json()) as { email?: string; password?: string };
        const email = (body.email || '').trim().toLowerCase();
        const password = body.password || '';
        if (!email.includes('@') || password.length < 6 || password.length > 128) {
          return json({ error: 'Нужен корректный email и пароль от 6 до 128 символов' }, 400);
        }
        const conflict = await env.DB.prepare('SELECT id FROM users WHERE email = ? AND id != ?').bind(email, user.id).first();
        if (conflict) return json({ error: 'Этот email уже занят другим аккаунтом' }, 409);
        const pwHash = await hashPassword(password);
        await env.DB.prepare('UPDATE users SET email = ?, password_hash = ? WHERE id = ?')
          .bind(email, pwHash, user.id).run();
        const updated = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(user.id).first<UserRow>();
        const badgeMap = await loadBadgeMap(env);
        return json({ user: updated ? publicUser(updated, badgeMap) : null });
      }

      if (path === '/me' && req.method === 'PATCH') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json()) as {
          username?: string;
          avatar_url?: string;
          gender?: string;
          liked_public?: boolean;
          equipped_badges?: unknown[];
          hidden_badges?: unknown[];
          achievements?: Record<string, unknown>;
          today_seconds?: number;
          total_seconds?: number;
        };
        const nextName =
          typeof body.username === 'string' && body.username.trim().length > 0
            ? body.username.trim().slice(0, 32)
            : user.username;
        const nextGender = body.gender !== undefined ? sanitizeGender(body.gender) : (user.gender || '');
        let nextAvatar = user.avatar_url || '';
        if (body.avatar_url !== undefined) {
          const cleanAv = sanitizeAvatarUrl(body.avatar_url);
          if (cleanAv === null) {
            return json({ error: 'Некорректная аватарка (нужен https:// URL или картинка до 100 КБ)' }, 400);
          }
          nextAvatar = cleanAv;
        }
        const nextLikedPublic =
          typeof body.liked_public === 'boolean'
            ? body.liked_public
              ? 1
              : 0
            : (user.liked_public ?? 1);
        let nextBadges = user.equipped_badges;
        if (Array.isArray(body.equipped_badges)) {
          const cleanBadges = body.equipped_badges
            .filter((b): b is string => typeof b === 'string')
            .map((b) => b.trim().slice(0, 40))
            .filter(Boolean)
            .slice(0, 3);
          nextBadges = JSON.stringify(cleanBadges);
        }
        let nextHiddenBadges = user.hidden_badges_json || '[]';
        if (Array.isArray(body.hidden_badges)) {
          const cleanHidden = body.hidden_badges
            .filter((b): b is string => typeof b === 'string')
            .map((b) => b.trim().slice(0, 40))
            .filter(Boolean)
            .slice(0, 20);
          nextHiddenBadges = JSON.stringify(cleanHidden);
        }
        let nextAch = user.achievements_json;
        if (body.achievements && typeof body.achievements === 'object' && !Array.isArray(body.achievements)) {
          const serialized = JSON.stringify(body.achievements);
          if (serialized.length > 32768) {
            return json({ error: 'Achievements payload too large' }, 400);
          }
          nextAch = serialized;
        }
        const nextTodaySec =
          typeof body.today_seconds === 'number' && Number.isFinite(body.today_seconds)
            ? Math.max(user.today_seconds || 0, Math.min(86_400, Math.floor(body.today_seconds)))
            : (user.today_seconds || 0);
        const nextTotalSec =
          typeof body.total_seconds === 'number' && Number.isFinite(body.total_seconds)
            ? Math.max(user.total_seconds || 0, Math.min(100_000_000, Math.floor(body.total_seconds)))
            : (user.total_seconds || 0);
        const curMonth = new Date().toISOString().slice(0, 7);
        const deltaSec = Math.max(0, nextTotalSec - (user.total_seconds || 0));
        const nextMonthSec = user.stats_month === curMonth
          ? (user.month_seconds || 0) + deltaSec
          : Math.max(deltaSec, nextTodaySec);
        await env.DB.prepare(
          'UPDATE users SET username = ?, avatar_url = ?, gender = ?, liked_public = ?, equipped_badges = ?, hidden_badges_json = ?, achievements_json = ?, today_seconds = ?, total_seconds = ?, month_seconds = ?, stats_month = ? WHERE id = ?'
        ).bind(nextName, nextAvatar, nextGender, nextLikedPublic, nextBadges, nextHiddenBadges, nextAch, nextTodaySec, nextTotalSec, nextMonthSec, curMonth, user.id).run();
        if (nextName !== user.username) {
          await env.DB.prepare('UPDATE community_playlists SET author_name = ? WHERE author_id = ?')
            .bind(nextName, user.id).run().catch(() => {});
        }
        const updated = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(user.id).first<UserRow>();
        const badgeMap = await loadBadgeMap(env);
        return json({ user: updated ? publicUser(updated, badgeMap) : null });
      }

      if (path === '/me/liked' && req.method === 'PUT') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json()) as {
          tracks?: unknown[];
          chunk_index?: number;
          total_chunks?: number;
          total_count?: number;
          force?: boolean;
        };
        const chunkIndex = Math.floor(Number(body.chunk_index ?? 0));
        const totalChunks = Math.floor(Number(body.total_chunks ?? 1));
        if (!Number.isInteger(chunkIndex) || chunkIndex < 0 || chunkIndex > 49 || !Number.isInteger(totalChunks) || totalChunks < 1 || totalChunks > 50 || chunkIndex >= totalChunks) {
          return json({ error: 'Некорректный индекс чанка' }, 400);
        }
        const tracks = Array.isArray(body.tracks) ? body.tracks.slice(0, 300) : [];
        const declaredTotal = Math.max(0, Math.min(15000, Math.floor(Number(body.total_count ?? tracks.length))));
        if (!body.force && (user.liked_count || 0) > 50 && declaredTotal < Math.floor((user.liked_count || 0) * 0.3)) {
          return json({ ok: true, skipped: 'shrink_guard', existing: user.liked_count });
        }
        const serialized = JSON.stringify(tracks);
        if (serialized.length > 450_000) {
          return json({ error: 'Чанк лайков слишком большой' }, 400);
        }
        await env.DB.prepare(
          'INSERT OR REPLACE INTO user_liked_chunks (user_id, chunk_idx, tracks_json) VALUES (?, ?, ?)'
        ).bind(user.id, chunkIndex, serialized).run();
        if (chunkIndex === 0) {
          await env.DB.prepare('DELETE FROM user_liked_chunks WHERE user_id = ? AND chunk_idx >= ?')
            .bind(user.id, totalChunks).run();
        }
        if (chunkIndex === totalChunks - 1) {
          const totalCount = Math.max(0, Math.min(15000, Math.floor(Number(body.total_count ?? tracks.length))));
          await env.DB.prepare("UPDATE users SET liked_count = ?, liked_tracks_json = '[]' WHERE id = ?")
            .bind(totalCount, user.id).run();
        }
        return json({ ok: true, chunk_index: chunkIndex, count: tracks.length });
      }

      if (path === '/me/liked/delta' && req.method === 'PATCH') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json().catch(() => ({}))) as {
          added?: unknown[];
          removed_ids?: string[];
          expected_total?: number;
        };
        const chunkRows = (
          await env.DB.prepare('SELECT chunk_idx, tracks_json FROM user_liked_chunks WHERE user_id = ? ORDER BY chunk_idx ASC')
            .bind(user.id)
            .all<{ chunk_idx: number; tracks_json: string }>()
        ).results;
        const existing: Array<{ id?: string; source?: string }> = [];
        for (const r of chunkRows) {
          try {
            const parsed = JSON.parse(r.tracks_json || '[]');
            if (Array.isArray(parsed)) existing.push(...parsed);
          } catch {}
        }
        const expectedTotal = Math.max(0, Math.min(15000, Math.floor(Number(body.expected_total ?? 0))));
        if (existing.length === 0 && expectedTotal > 0) {
          return json({ ok: true, need_full: true });
        }
        const removedSet = new Set(
          Array.isArray(body.removed_ids)
            ? body.removed_ids.filter((x): x is string => typeof x === 'string').slice(0, 1000)
            : []
        );
        const kept = existing.filter((t) => {
          const tid = String(t?.id || '');
          const key = `${String(t?.source || '')}:${tid}`;
          return !removedSet.has(tid) && !removedSet.has(key);
        });
        const addedRaw = Array.isArray(body.added) ? body.added.slice(0, 300) : [];
        const seen = new Set<string>();
        const merged: unknown[] = [];
        for (const t of [...addedRaw, ...kept]) {
          if (!t || typeof t !== 'object') continue;
          const rec = t as { id?: string; source?: string };
          const key = `${String(rec.source || '')}:${String(rec.id || '')}`;
          if (seen.has(key)) continue;
          seen.add(key);
          merged.push(t);
          if (merged.length >= 15000) break;
        }
        const chunkSize = 250;
        const totalChunks = Math.max(1, Math.ceil(merged.length / chunkSize));
        const stmts: D1PreparedStatement[] = [];
        for (let i = 0; i < totalChunks; i++) {
          const slice = merged.slice(i * chunkSize, (i + 1) * chunkSize);
          stmts.push(
            env.DB.prepare('INSERT OR REPLACE INTO user_liked_chunks (user_id, chunk_idx, tracks_json) VALUES (?, ?, ?)')
              .bind(user.id, i, JSON.stringify(slice))
          );
        }
        stmts.push(
          env.DB.prepare('DELETE FROM user_liked_chunks WHERE user_id = ? AND chunk_idx >= ?').bind(user.id, totalChunks),
          env.DB.prepare("UPDATE users SET liked_count = ?, liked_tracks_json = '[]' WHERE id = ?").bind(merged.length, user.id)
        );
        await env.DB.batch(stmts);
        return json({ ok: true, count: merged.length });
      }

      // ── Users Search, Public Profiles & Friends ──
      if (path === '/users/search' && req.method === 'GET') {
        const q = (url.searchParams.get('q') || '').trim().toLowerCase();
        const badgeMap = await loadBadgeMap(env);
        const rows = q
          ? (await env.DB.prepare(
              'SELECT * FROM users WHERE LOWER(username) LIKE ? ORDER BY created_at DESC LIMIT 25'
            ).bind(`%${q}%`).all<UserRow>()).results
          : (await env.DB.prepare(
              'SELECT * FROM users ORDER BY created_at DESC LIMIT 20'
            ).all<UserRow>()).results;
        return json({ users: rows.map((r) => summarizeUser(r, badgeMap)) });
      }

      const userProfileMatch = path.match(/^\/users\/([a-zA-Z0-9_-]+)$/);
      if (userProfileMatch && req.method === 'GET') {
        const targetId = userProfileMatch[1];
        const target = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(targetId).first<UserRow>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        const viewer = await requireUser(req, env);
        const badgeMap = await loadBadgeMap(env);
        let friendStatus: 'none' | 'friends' | 'outgoing' | 'incoming' = 'none';
        if (viewer && viewer.id !== target.id) {
          const outRow = await env.DB.prepare(
            'SELECT status FROM friendships WHERE user_id = ? AND friend_id = ?'
          ).bind(viewer.id, target.id).first<{ status: string }>();
          const inRow = await env.DB.prepare(
            'SELECT status FROM friendships WHERE user_id = ? AND friend_id = ?'
          ).bind(target.id, viewer.id).first<{ status: string }>();
          if (outRow?.status === 'accepted' || inRow?.status === 'accepted') friendStatus = 'friends';
          else if (outRow?.status === 'pending') friendStatus = 'outgoing';
          else if (inRow?.status === 'pending') friendStatus = 'incoming';
        }
        const playlists = (await env.DB.prepare(
          'SELECT id, author_id, author_name, author_badges, title, description, cover_url, tags_json, track_count, likes_count, plays_count, created_at FROM community_playlists WHERE author_id = ? ORDER BY created_at DESC LIMIT 30'
        ).bind(target.id).all<Record<string, unknown>>()).results;

        const likedPublic = (target.liked_public ?? 1) !== 0;
        let likedTracks: unknown[] = [];
        let hasMoreLikes = false;
        let likedTotal = target.liked_count || 0;
        if (likedTotal === 0) {
          try {
            const legacy = JSON.parse(target.liked_tracks_json || '[]');
            if (Array.isArray(legacy)) likedTotal = legacy.length;
          } catch {}
        }
        if (likedPublic || viewer?.id === target.id) {
          const chunk0 = await env.DB.prepare(
            'SELECT tracks_json FROM user_liked_chunks WHERE user_id = ? AND chunk_idx = 0'
          ).bind(target.id).first<{ tracks_json: string }>();
          if (chunk0) {
            try {
              const parsed = JSON.parse(chunk0.tracks_json || '[]');
              if (Array.isArray(parsed)) likedTracks = parsed;
            } catch {}
            const nextChunk = await env.DB.prepare(
              'SELECT 1 FROM user_liked_chunks WHERE user_id = ? AND chunk_idx = 1'
            ).bind(target.id).first();
            hasMoreLikes = !!nextChunk;
          } else {
            try {
              const parsed = JSON.parse(target.liked_tracks_json || '[]');
              if (Array.isArray(parsed)) likedTracks = parsed;
            } catch {}
          }
        }
        let badges: string[] = [];
        try { badges = JSON.parse(target.equipped_badges || '[]'); } catch {}

        return json({
          user: {
            id: target.id,
            username: target.username,
            avatar_url: target.avatar_url || '',
            gender: target.gender || '',
            equipped_badges: badges,
            custom_badges: resolveVisibleCustomBadges(target.custom_badges_json, target.hidden_badges_json, badgeMap),
            achievements_count: countAchievements(target.achievements_json),
            liked_public: likedPublic,
            today_seconds: target.today_seconds || 0,
            total_seconds: target.total_seconds || 0,
          },
          playlists,
          liked_tracks: likedTracks,
          liked_total: likedTotal || likedTracks.length,
          liked_has_more: hasMoreLikes,
          is_friend: friendStatus === 'friends',
          friend_status: friendStatus,
        });
      }

      const userLikedMatch = path.match(/^\/users\/([a-zA-Z0-9_-]+)\/liked$/);
      if (userLikedMatch && req.method === 'GET') {
        const targetId = userLikedMatch[1];
        const target = await env.DB.prepare('SELECT id, liked_public, liked_count, liked_tracks_json FROM users WHERE id = ?')
          .bind(targetId).first<{ id: string; liked_public?: number; liked_count?: number; liked_tracks_json?: string }>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        const viewer = await requireUser(req, env);
        const likedPublic = (target.liked_public ?? 1) !== 0;
        if (!likedPublic && viewer?.id !== target.id) {
          return json({ error: 'Лайки пользователя скрыты' }, 403);
        }
        const wantAll = url.searchParams.get('all') === '1' && viewer?.id === target.id;
        if (wantAll) {
          const allRows = (await env.DB.prepare(
            'SELECT tracks_json FROM user_liked_chunks WHERE user_id = ? ORDER BY chunk_idx ASC'
          ).bind(target.id).all<{ tracks_json: string }>()).results;
          const combined: unknown[] = [];
          for (const r of allRows) {
            try {
              const parsed = JSON.parse(r.tracks_json || '[]');
              if (Array.isArray(parsed)) combined.push(...parsed);
            } catch {}
            if (combined.length >= 5000) break;
          }
          if (combined.length === 0 && target.liked_tracks_json) {
            try {
              const legacy = JSON.parse(target.liked_tracks_json || '[]');
              if (Array.isArray(legacy)) combined.push(...legacy);
            } catch {}
          }
          return json({
            tracks: combined.slice(0, 5000),
            total: target.liked_count || combined.length,
          });
        }
        const chunk = Math.max(0, parseInt(url.searchParams.get('chunk') || '0', 10) || 0);
        const row = await env.DB.prepare(
          'SELECT tracks_json FROM user_liked_chunks WHERE user_id = ? AND chunk_idx = ?'
        ).bind(target.id, chunk).first<{ tracks_json: string }>();
        let tracks: unknown[] = [];
        if (row) {
          try {
            const parsed = JSON.parse(row.tracks_json || '[]');
            if (Array.isArray(parsed)) tracks = parsed;
          } catch {}
        }
        const nextRow = await env.DB.prepare(
          'SELECT 1 FROM user_liked_chunks WHERE user_id = ? AND chunk_idx = ?'
        ).bind(target.id, chunk + 1).first();
        return json({
          tracks,
          chunk,
          has_more: !!nextRow,
          total: target.liked_count || 0,
        });
      }

      if (path === '/me/likes/toggle' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json().catch(() => ({}))) as { track?: Record<string, unknown> };
        const tr = body.track;
        if (!tr || !tr.id) return json({ error: 'Missing track' }, 400);
        const tid = String(tr.id);
        const tsrc = String(tr.source || 'soundcloud').toLowerCase();
        const chunk0 = await env.DB.prepare(
          'SELECT tracks_json FROM user_liked_chunks WHERE user_id = ? AND chunk_idx = 0'
        ).bind(user.id).first<{ tracks_json: string }>();
        let list: Array<Record<string, unknown>> = [];
        if (chunk0?.tracks_json) {
          try {
            const parsed = JSON.parse(chunk0.tracks_json);
            if (Array.isArray(parsed)) list = parsed;
          } catch {}
        }
        const idx = list.findIndex((x) => String(x.id || '') === tid && String(x.source || '').toLowerCase() === tsrc);
        let liked = false;
        let delta = 0;
        if (idx >= 0) {
          list.splice(idx, 1);
          liked = false;
          delta = -1;
        } else {
          list.unshift(tr);
          if (list.length > 500) list = list.slice(0, 500);
          liked = true;
          delta = 1;
        }
        await env.DB.prepare(
          'INSERT OR REPLACE INTO user_liked_chunks (user_id, chunk_idx, tracks_json) VALUES (?, 0, ?)'
        ).bind(user.id, JSON.stringify(list)).run();
        const newTotal = Math.max(0, (user.liked_count || list.length) + delta);
        await env.DB.prepare('UPDATE users SET liked_count = ? WHERE id = ?').bind(newTotal, user.id).run();
        return json({ ok: true, liked, total: newTotal });
      }

      const inviteMatch = path.match(/^\/invite\/([a-zA-Z0-9_-]+)$/);
      if (inviteMatch && req.method === 'GET') {
        const inviter = await env.DB.prepare('SELECT id, username, avatar_url FROM users WHERE id = ? AND banned = 0')
          .bind(inviteMatch[1]).first<{ id: string; username: string; avatar_url?: string }>();
        if (!inviter) {
          return html('<!doctype html><html><body style="background:#0c0e16;color:#fff;font-family:system-ui;display:grid;place-items:center;min-height:100vh"><div>Приглашение не найдено</div></body></html>', 404);
        }
        const ipHash = await hashInviteIp(req, env);
        if (ipHash) {
          await env.DB.prepare('INSERT OR REPLACE INTO pending_invites (ip_hash, inviter_id, expires_at) VALUES (?, ?, ?)')
            .bind(ipHash, inviter.id, now + 86400).run().catch(() => {});
        }
        const safeName = escHtml(inviter.username || 'Друг');
        const safeAv = inviter.avatar_url && inviter.avatar_url.startsWith('https://') ? escHtml(inviter.avatar_url) : '';
        const avHtml = safeAv
          ? `<img src="${safeAv}" style="width:84px;height:84px;border-radius:50%;object-fit:cover;border:2px solid rgba(168,85,247,0.7)" />`
          : `<div style="width:84px;height:84px;border-radius:50%;background:linear-gradient(135deg,#ec4899,#8b5cf6);display:flex;align-items:center;justify-content:center;font-size:32px;font-weight:800">${escHtml((inviter.username || 'V')[0].toUpperCase())}</div>`;
        return html(`<!doctype html>
<html lang="ru"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${safeName} приглашает тебя в Volna</title>
<style>
  body{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(circle at top,#22143d,#0b0d14 60%);color:#f4f4f7;font-family:system-ui,-apple-system,sans-serif;padding:20px}
  .card{max-width:430px;width:100%;background:rgba(255,255,255,0.05);border:1px solid rgba(255,255,255,0.14);border-radius:24px;padding:28px;text-align:center;box-shadow:0 24px 60px rgba(0,0,0,0.5);display:flex;flex-direction:column;align-items:center;gap:14px}
  .btn{display:block;width:100%;box-sizing:border-box;padding:13px 18px;border-radius:14px;font-weight:700;font-size:15px;text-decoration:none;cursor:pointer}
  .dl{background:linear-gradient(135deg,#a855f7,#ec4899);color:#fff}
  .open{background:rgba(255,255,255,0.09);border:1px solid rgba(255,255,255,0.18);color:#fff;font-size:13.5px}
  .muted{color:#a1a1b5;font-size:13px;line-height:1.45}
</style></head><body>
<div class="card">
  ${avHtml}
  <h1 style="margin:0;font-size:22px">${safeName} приглашает тебя в Volna</h1>
  <div class="muted">Яндекс Музыка, Spotify и SoundCloud в одном быстром плеере + совместное прослушивание в Jam.</div>
  <a class="btn dl" href="https://github.com/deloriantype/volna/releases/latest/download/Volna-Setup.exe">⬇️ Скачать Volna для Windows</a>
  <div class="muted" style="font-size:12px">После установки и входа в Volna ID <b>${safeName}</b> сразу добавится к тебе в друзья 🤝</div>
  <a class="btn open" href="volna://friend/${encodeURIComponent(inviter.id)}">🚀 Уже установлена? Открыть в Volna</a>
</div></body></html>`);
      }

      if (path === '/friends/claim-invite' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json().catch(() => ({}))) as { inviter_id?: string };
        let inviterId = typeof body.inviter_id === 'string' ? body.inviter_id.trim() : '';
        const ipHash = await hashInviteIp(req, env);
        if (!inviterId && ipHash) {
          const pend = await env.DB.prepare('SELECT inviter_id FROM pending_invites WHERE ip_hash = ? AND expires_at > ?')
            .bind(ipHash, now).first<{ inviter_id: string }>();
          if (pend?.inviter_id) inviterId = pend.inviter_id;
        }
        if (ipHash) {
          await env.DB.prepare('DELETE FROM pending_invites WHERE ip_hash = ?').bind(ipHash).run().catch(() => {});
        }
        if (!inviterId || inviterId === user.id) {
          return json({ ok: true, added: false });
        }
        const inviter = await env.DB.prepare('SELECT id, username FROM users WHERE id = ? AND banned = 0')
          .bind(inviterId).first<{ id: string; username: string }>();
        if (!inviter) {
          return json({ ok: true, added: false });
        }
        const existing = await env.DB.prepare(
          "SELECT status FROM friendships WHERE user_id = ? AND friend_id = ? AND status = 'accepted'"
        ).bind(user.id, inviter.id).first();
        if (existing) {
          return json({ ok: true, added: false });
        }
        await env.DB.batch([
          env.DB.prepare("INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)")
            .bind(user.id, inviter.id, now),
          env.DB.prepare("INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)")
            .bind(inviter.id, user.id, now),
        ]);
        await pushLiveHub(env, { targetUserId: inviter.id, event: { type: 'refresh_me' } });
        return json({ ok: true, added: true, inviter: { id: inviter.id, username: inviter.username } });
      }

      if (path === '/friends' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const badgeMap = await loadBadgeMap(env);
        const friendsRows = (await env.DB.prepare(
          "SELECT DISTINCT u.* FROM friendships f JOIN users u ON u.id = f.friend_id WHERE f.user_id = ? AND f.status = 'accepted' ORDER BY f.created_at DESC LIMIT 100"
        ).bind(user.id).all<UserRow>()).results;
        const incomingRows = (await env.DB.prepare(
          "SELECT u.* FROM friendships f JOIN users u ON u.id = f.user_id WHERE f.friend_id = ? AND f.status = 'pending' ORDER BY f.created_at DESC LIMIT 50"
        ).bind(user.id).all<UserRow>()).results;
        const outgoingRows = (await env.DB.prepare(
          "SELECT u.* FROM friendships f JOIN users u ON u.id = f.friend_id WHERE f.user_id = ? AND f.status = 'pending' ORDER BY f.created_at DESC LIMIT 50"
        ).bind(user.id).all<UserRow>()).results;
        const live = await getLiveOnline(env);
        return json({
          friends: friendsRows.map((r) => {
            const st = live.map[r.id];
            return { ...summarizeUser(r, badgeMap), online: !!st, jam_code: st?.jamCode ?? null };
          }),
          incoming: incomingRows.map((r) => summarizeUser(r, badgeMap)),
          outgoing: outgoingRows.map((r) => summarizeUser(r, badgeMap)),
        });
      }

      const friendActMatch = path.match(/^\/friends\/([a-zA-Z0-9_-]+)\/(accept|decline)$/);
      if (friendActMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const fromId = friendActMatch[1];
        const act = friendActMatch[2];
        if (act === 'accept') {
          const reqRow = await env.DB.prepare(
            "SELECT 1 FROM friendships WHERE user_id = ? AND friend_id = ? AND status = 'pending'"
          ).bind(fromId, user.id).first();
          if (!reqRow) return json({ error: 'Заявка не найдена' }, 404);
          await env.DB.prepare(
            "INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)"
          ).bind(fromId, user.id, now).run();
          await env.DB.prepare(
            "INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)"
          ).bind(user.id, fromId, now).run();
          return json({ ok: true, status: 'friends' });
        } else {
          await env.DB.prepare(
            "DELETE FROM friendships WHERE user_id = ? AND friend_id = ? AND status = 'pending'"
          ).bind(fromId, user.id).run();
          return json({ ok: true, status: 'none' });
        }
      }

      const friendMatch = path.match(/^\/friends\/([a-zA-Z0-9_-]+)$/);
      if (friendMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const fid = friendMatch[1];
        if (fid === user.id) return json({ error: 'Нельзя добавить себя в друзья' }, 400);
        const target = await env.DB.prepare('SELECT id FROM users WHERE id = ?').bind(fid).first();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        const incoming = await env.DB.prepare(
          "SELECT 1 FROM friendships WHERE user_id = ? AND friend_id = ? AND status = 'pending'"
        ).bind(fid, user.id).first();
        if (incoming) {
          await env.DB.prepare(
            "INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)"
          ).bind(fid, user.id, now).run();
          await env.DB.prepare(
            "INSERT OR REPLACE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'accepted', ?)"
          ).bind(user.id, fid, now).run();
          return json({ ok: true, status: 'friends' });
        }
        await env.DB.prepare(
          "INSERT OR IGNORE INTO friendships (user_id, friend_id, status, created_at) VALUES (?, ?, 'pending', ?)"
        ).bind(user.id, fid, now).run();
        return json({ ok: true, status: 'outgoing' });
      }
      if (friendMatch && req.method === 'DELETE') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const fid = friendMatch[1];
        await env.DB.prepare('DELETE FROM friendships WHERE user_id = ? AND friend_id = ?').bind(user.id, fid).run();
        await env.DB.prepare('DELETE FROM friendships WHERE user_id = ? AND friend_id = ?').bind(fid, user.id).run();
        return json({ ok: true, status: 'none' });
      }

      // ── Badges & Admin Panel ──
      if (path === '/badges' && req.method === 'GET') {
        const rows = (await env.DB.prepare('SELECT * FROM custom_badges ORDER BY created_at ASC').all<CustomBadgeRow>()).results;
        return json({ badges: rows });
      }

      if (path === '/staff/auth/start' && req.method === 'POST') {
        const body = (await req.json().catch(() => ({}))) as { scope?: string };
        const scope = body.scope === 'admin' ? 'staff_admin' : 'staff_mod';
        const nonce = crypto.randomUUID().replace(/-/g, '').slice(0, 20);
        await env.DB.prepare(
          'INSERT INTO auth_nonces (nonce, provider, link_user_id, expires_at) VALUES (?, ?, NULL, ?)'
        ).bind(nonce, scope, now + 600).run();
        const botUser = env.TELEGRAM_BOT_USERNAME || 'volna_auth_bot';
        return json({
          nonce,
          bot_url: `https://t.me/${botUser}?start=staff_${nonce}`,
          tg_url: `tg://resolve?domain=${botUser}&start=staff_${nonce}`,
        });
      }

      if (path === '/staff/auth/poll' && req.method === 'GET') {
        const nonce = (url.searchParams.get('nonce') || '').trim();
        if (!nonce) return json({ ok: false, pending: false }, 400);
        const row = await env.DB.prepare(
          "SELECT nonce, token, user_id FROM auth_nonces WHERE nonce = ? AND provider IN ('staff_admin', 'staff_mod') AND expires_at > ?"
        ).bind(nonce, now).first<{ nonce: string; token: string | null; user_id: string | null }>();
        if (!row) return json({ ok: false, expired: true }, 404);
        if (!row.token || !row.user_id) return json({ ok: false, pending: true });
        const user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(row.user_id).first<UserRow>();
        await env.DB.prepare('DELETE FROM auth_nonces WHERE nonce = ?').bind(nonce).run();
        if (!user || !isUserMod(user)) return json({ error: 'Forbidden' }, 403);
        return json({
          ok: true,
          token: row.token,
          role: isUserAdmin(user) ? 'admin' : 'mod',
          user: { id: user.id, username: user.username, avatar_url: user.avatar_url || '' },
        });
      }

      if (path === '/staff/me' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        return json({
          ok: true,
          role: staff.role,
          user: staff.user
            ? { id: staff.user.id, username: staff.user.username, avatar_url: staff.user.avatar_url || '' }
            : { id: 'admin', username: 'Admin', avatar_url: '' },
        });
      }

      if (path === '/admin' && req.method === 'GET') {
        const keyParam = (url.searchParams.get('key') || '').trim();
        const tokParam = (url.searchParams.get('token') || '').trim();
        const hasCookie = await hasValidGateCookie(req, 'admin', env.JWT_SECRET);
        const keyOk = !!(env.ADMIN_SECRET && keyParam && timingSafeEqual(keyParam, env.ADMIN_SECRET));
        let tokOk = false;
        if (tokParam) {
          if (env.ADMIN_SECRET && timingSafeEqual(tokParam, env.ADMIN_SECRET)) {
            tokOk = true;
          } else {
            const uid = await verifyJwt(tokParam, env.JWT_SECRET);
            if (uid) {
              const u = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(uid).first<UserRow>();
              if (u && isUserAdmin(u)) tokOk = true;
            }
          }
        }
        if (!hasCookie && !keyOk && !tokOk) return notFound404();
        const res = html(ADMIN_HTML, 200, true);
        if (!hasCookie) {
          const g = await makeGateCookie('admin', env.JWT_SECRET);
          if (g) {
            res.headers.append('Set-Cookie', `volna_admin_gate=${g}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=2592000`);
          }
          const gm = await makeGateCookie('mod', env.JWT_SECRET);
          if (gm) {
            res.headers.append('Set-Cookie', `volna_mod_gate=${gm}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=2592000`);
          }
        }
        return res;
      }

      if (path.startsWith('/admin/')) {
        const hasAuthHdr = !!(req.headers.get('X-Admin-Key') || req.headers.get('Authorization'));
        if (!hasAuthHdr && !(await hasValidGateCookie(req, 'admin', env.JWT_SECRET))) {
          return notFound404();
        }
      }

      if (path === '/admin/users' && req.method === 'GET') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const q = (url.searchParams.get('q') || '').trim().toLowerCase();
        const badgeMap = await loadBadgeMap(env);
        const totalRow = await env.DB.prepare('SELECT COUNT(*) AS cnt FROM users').first<{ cnt: number }>();
        const rows = q
          ? (await env.DB.prepare(
              'SELECT * FROM users WHERE LOWER(username) LIKE ? OR LOWER(id) LIKE ? ORDER BY created_at DESC LIMIT 50'
            ).bind(`%${q}%`, `%${q}%`).all<UserRow>()).results
          : (await env.DB.prepare('SELECT * FROM users ORDER BY created_at DESC LIMIT 50').all<UserRow>()).results;
        await backfillTgUsernames(env, rows);
        return json({
          total_users: totalRow?.cnt ?? rows.length,
          users: rows.map((u) => ({
            id: u.id,
            username: u.username,
            avatar_url: u.avatar_url || '',
            gender: u.gender || '',
            email: u.email,
            has_telegram: !!u.telegram_id,
            telegram_id: u.telegram_id || '',
            tg_username: u.tg_username && u.tg_username !== '-' ? u.tg_username : '',
            has_discord: !!u.discord_id,
            custom_badges: resolveCustomBadges(u.custom_badges_json, badgeMap),
            hidden_badges: parseHiddenBadges(u.hidden_badges_json),
            achievements_count: countAchievements(u.achievements_json),
            today_seconds: u.today_seconds || 0,
            total_seconds: u.total_seconds || 0,
            is_support: !!(u.is_support),
            banned: !!(u.banned),
            ban_reason: u.ban_reason || '',
            created_at: u.created_at,
          })),
        });
      }

      if (path === '/admin/badges' && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json()) as { id?: string; label?: string; icon?: string; color?: string; description?: string };
        const id = (body.id || '').trim().toLowerCase().replace(/[^a-z0-9_-]/g, '').slice(0, 32);
        const label = (body.label || '').trim().slice(0, 32);
        const icon = (body.icon || '⭐').trim().slice(0, 8) || '⭐';
        const color = /^#[0-9a-fA-F]{6}$/.test(body.color || '') ? body.color! : '#a855f7';
        const desc = (body.description || '').trim().slice(0, 120);
        if (!id || !label) return json({ error: 'Нужны ID и название бейджа' }, 400);
        await env.DB.prepare(
          'INSERT OR REPLACE INTO custom_badges (id, label, icon, color, description, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(id, label, icon, color, desc, now).run();
        return json({ ok: true, id });
      }

      const admBadgeDel = path.match(/^\/admin\/badges\/([a-z0-9_-]+)$/);
      if (admBadgeDel && req.method === 'DELETE') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare('DELETE FROM custom_badges WHERE id = ?').bind(admBadgeDel[1]).run();
        return json({ ok: true });
      }

      const admUserBadges = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/badges$/);
      if (admUserBadges && req.method === 'PATCH') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const uid = admUserBadges[1];
        const body = (await req.json()) as { custom_badges?: unknown[]; hidden_badges?: unknown[] };
        const existing = await env.DB.prepare('SELECT custom_badges_json, hidden_badges_json FROM users WHERE id = ?')
          .bind(uid).first<{ custom_badges_json?: string; hidden_badges_json?: string }>();
        if (Array.isArray(body.custom_badges)) {
          const clean = body.custom_badges
            .filter((x): x is string => typeof x === 'string')
            .map((x) => x.trim())
            .filter(Boolean)
            .slice(0, 20);
          let hadCreator = false;
          try {
            const prev = JSON.parse(existing?.custom_badges_json || '[]');
            if (Array.isArray(prev) && prev.includes('creator')) hadCreator = true;
          } catch {}
          if (hadCreator && !clean.includes('creator')) clean.unshift('creator');
          await env.DB.prepare('UPDATE users SET custom_badges_json = ? WHERE id = ?')
            .bind(JSON.stringify(clean), uid).run();
        }
        if (Array.isArray(body.hidden_badges)) {
          const cleanHidden = body.hidden_badges
            .filter((x): x is string => typeof x === 'string')
            .map((x) => x.trim().slice(0, 40))
            .filter(Boolean)
            .slice(0, 20);
          await env.DB.prepare('UPDATE users SET hidden_badges_json = ? WHERE id = ?')
            .bind(JSON.stringify(cleanHidden), uid).run();
        }
        await pushLiveHub(env, { targetUserId: uid, event: { type: 'refresh_me' } });
        return json({ ok: true });
      }

      const admGrantAll = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/grant-all-achievements$/);
      if (admGrantAll && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const ts = Date.now();
        const unlocked: Record<string, number> = {};
        for (const id of ALL_ACHIEVEMENT_IDS) unlocked[id] = ts;
        const payload = { v: 2, unlocked, progress: {}, counters: {} };
        await env.DB.prepare('UPDATE users SET achievements_json = ? WHERE id = ?')
          .bind(JSON.stringify(payload), admGrantAll[1]).run();
        await pushLiveHub(env, { targetUserId: admGrantAll[1], event: { type: 'refresh_me' } });
        return json({ ok: true, count: ALL_ACHIEVEMENT_IDS.length });
      }

      const admResetAch = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/reset-achievements$/);
      if (admResetAch && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare("UPDATE users SET achievements_json = '{}', ach_reset_at = ? WHERE id = ?")
          .bind(Date.now(), admResetAch[1]).run();
        await pushLiveHub(env, { targetUserId: admResetAch[1], event: { type: 'refresh_me' } });
        return json({ ok: true });
      }

      const admDelUser = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)$/);
      if (admDelUser && req.method === 'DELETE') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const targetId = admDelUser[1];
        const target = await env.DB.prepare('SELECT id, custom_badges_json FROM users WHERE id = ?')
          .bind(targetId).first<{ id: string; custom_badges_json?: string }>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        let isCreator = false;
        try {
          const arr = JSON.parse(target.custom_badges_json || '[]');
          if (Array.isArray(arr) && arr.includes('creator')) isCreator = true;
        } catch {}
        if (isCreator || adm.user?.id === targetId) {
          return json({ error: 'Нельзя удалить аккаунт Создателя' }, 403);
        }
        await deleteVolnaUserCompletely(env, targetId);
        return json({ ok: true, deleted_id: targetId });
      }

      const admBan = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/ban$/);
      if (admBan && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json()) as { banned?: boolean; reason?: string };
        const isBan = body.banned ? 1 : 0;
        const reason = isBan ? (body.reason || 'Нарушение правил').trim().slice(0, 200) : '';
        await env.DB.prepare('UPDATE users SET banned = ?, ban_reason = ? WHERE id = ?')
          .bind(isBan, reason, admBan[1]).run();
        await pushLiveHub(env, { targetUserId: admBan[1], event: { type: 'refresh_me' } });
        return json({ ok: true, banned: !!isBan });
      }

      const admTroll = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/troll$/);
      if (admTroll && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json()) as { action?: string; message?: string };
        const action = (body.action || '').trim();
        const allowed = ['logout_platforms', 'volume_max', 'volume_zero', 'pause', 'resume', 'skip_next', 'toast', 'crash_app'];
        if (!allowed.includes(action)) return json({ error: 'Unknown troll action' }, 400);
        const cmd = {
          id: crypto.randomUUID(),
          action,
          message: (body.message || '').trim().slice(0, 140),
          ts: Date.now(),
        };
        await env.DB.prepare('UPDATE users SET troll_cmd_json = ? WHERE id = ?')
          .bind(JSON.stringify(cmd), admTroll[1]).run();
        const pushRes = await pushLiveHub(env, { targetUserId: admTroll[1], event: { type: 'troll', cmd } });
        return json({ ok: true, cmd, delivered: pushRes.delivered });
      }

      if (path === '/admin/online' && req.method === 'GET') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const live = await getLiveOnline(env);
        const cutoff = now - 180;
        const rows = (await env.DB.prepare(
          'SELECT user_id, username, now_playing_json FROM user_presence WHERE last_seen_at > ?'
        ).bind(cutoff).all<{ user_id: string; username: string; now_playing_json?: string }>()).results;
        const mergedMap: Record<string, { jamCode: string | null; username?: string }> = { ...live.map };
        const mergedNp: Record<string, { title: string; artist: string; source: string; cover_url: string; isPlaying: boolean; updatedAt: number }> = { ...live.now_playing };
        for (const r of rows) {
          if (!mergedMap[r.user_id]) {
            mergedMap[r.user_id] = { jamCode: null, username: r.username };
          }
          if (r.now_playing_json) {
            try {
              const st = JSON.parse(r.now_playing_json) as { track?: { title?: string; artist?: string; source?: string; cover_url?: string }; isPlaying?: boolean; updatedAt?: number };
              if (st?.track?.title && (!mergedNp[r.user_id] || Number(st.updatedAt || 0) >= Number(mergedNp[r.user_id].updatedAt || 0))) {
                mergedNp[r.user_id] = {
                  title: String(st.track.title || ''),
                  artist: String(st.track.artist || ''),
                  source: String(st.track.source || ''),
                  cover_url: String(st.track.cover_url || ''),
                  isPlaying: !!st.isPlaying,
                  updatedAt: Number(st.updatedAt || 0),
                };
              }
            } catch {}
          }
        }
        const mergedUsers = Object.keys(mergedMap);
        return json({
          online_count: mergedUsers.length,
          users: mergedUsers,
          map: mergedMap,
          active_jams: live.active_jams,
          now_playing: mergedNp,
        });
      }

      const admCallUser = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/call$/);
      if (admCallUser && req.method === 'POST') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const uid = admCallUser[1];
        const roomId = 'call-' + crypto.randomUUID().replace(/-/g, '').slice(0, 10);
        const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(`__VOLNA_VOICE_${roomId}__`));
        await stub.fetch('https://voice/voice/init-call', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ userId: uid }),
        });
        const pushRes = await pushLiveHub(env, {
          targetUserId: uid,
          event: {
            type: 'incoming_call',
            roomId,
            callerName: adm.user?.username || 'Создатель Volna',
            callerAvatar: adm.user?.avatar_url || '',
          },
        });
        return json({ ok: true, roomId, delivered: pushRes.delivered });
      }

      const admCallCancel = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/call-cancel$/);
      if (admCallCancel && req.method === 'POST') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json().catch(() => ({}))) as { roomId?: string };
        await pushLiveHub(env, {
          targetUserId: admCallCancel[1],
          event: { type: 'call_cancelled', roomId: body.roomId || '' },
        });
        return json({ ok: true });
      }

      if (path === '/voice/ice-config' && req.method === 'GET') {
        const u = await requireUser(req, env);
        const mod = u ? null : await getModAuth(req, env);
        const adm = u || mod ? { ok: true } : await getAdminAuth(req, env);
        if (!u && !mod && !adm.ok) return json({ error: 'Unauthorized' }, 401);
        const iceServers: Array<Record<string, unknown>> = [
          { urls: ['stun:91.186.214.184:3478', 'stun:stun.l.google.com:19302'] },
        ];
        if (env.TURN_USER && env.TURN_PASS) {
          iceServers.push({
            urls: [
              'turn:91.186.214.184:3478?transport=udp',
              'turn:91.186.214.184:3478?transport=tcp',
            ],
            username: env.TURN_USER,
            credential: env.TURN_PASS,
          });
        }
        return json({ iceServers });
      }

      const voiceDecline = path.match(/^\/voice\/(call-[a-z0-9]{6,20})\/decline$/);
      if (voiceDecline && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(`__VOLNA_VOICE_${voiceDecline[1]}__`));
        await stub.fetch('https://voice/voice/decline', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ userName: user.username }),
        });
        return json({ ok: true });
      }

      if (path === '/admin/broadcast/troll' && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json()) as { action?: string; message?: string };
        const action = (body.action || '').trim();
        const allowed = ['logout_platforms', 'volume_max', 'volume_zero', 'pause', 'resume', 'skip_next', 'toast', 'crash_app'];
        if (!allowed.includes(action)) return json({ error: 'Unknown troll action' }, 400);
        const cmd = {
          id: crypto.randomUUID(),
          action,
          message: (body.message || '').trim().slice(0, 140),
          ts: Date.now(),
        };
        const pushRes = await pushLiveHub(env, { broadcast: true, event: { type: 'troll', cmd } });
        return json({ ok: true, delivered: pushRes.delivered, cmd });
      }

      if (path === '/admin/announce' && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json().catch(() => ({}))) as {
          id?: string;
          title?: string;
          body?: string;
          url?: string;
          actionLabel?: string;
          send_telegram?: boolean;
          broadcast_toast?: boolean;
        };
        const title = (body.title || '').trim().slice(0, 120);
        const msgBody = (body.body || '').trim().slice(0, 500);
        if (!title || !msgBody) return json({ error: 'title and body required' }, 400);
        const ann = {
          id: (body.id || '').trim() || `ann_${Date.now()}`,
          title,
          body: msgBody,
          url: (body.url || '').trim(),
          actionLabel: (body.actionLabel || '').trim(),
          ts: Date.now(),
        };
        await env.DB.prepare("INSERT OR REPLACE INTO app_meta (key, value) VALUES ('dev_announcement', ?)")
          .bind(JSON.stringify(ann))
          .run();
        if (body.broadcast_toast !== false) {
          await pushLiveHub(env, {
            broadcast: true,
            event: {
              type: 'troll',
              cmd: {
                id: crypto.randomUUID(),
                action: 'toast',
                message: `${ann.title} — проверь колокольчик!`,
                ts: Date.now(),
              },
            },
          });
        }
        let tgTotal = 0;
        let tgSent = 0;
        if (body.send_telegram !== false) {
          const rows = (await env.DB.prepare(
            "SELECT DISTINCT telegram_id FROM users WHERE telegram_id IS NOT NULL AND telegram_id != ''"
          ).all<{ telegram_id: string }>()).results;
          tgTotal = rows.length;
          const tgText =
            `<b>${escHtml(ann.title)}</b>\n\n${escHtml(ann.body)}` +
            (ann.url ? `\n\n🔗 ${escHtml(ann.url)}` : '');
          for (let i = 0; i < rows.length; i += 10) {
            const batch = rows.slice(i, i + 10);
            const resBatch = await Promise.all(batch.map((r) => sendTgAndLink(env, r.telegram_id, tgText)));
            tgSent += resBatch.filter(Boolean).length;
          }
        }
        return json({ ok: true, announcement: ann, tg_total: tgTotal, tg_sent: tgSent });
      }

      if (path === '/remote' && req.method === 'GET') {
        return html(REMOTE_HTML, 200, true);
      }

      // ── Volna Mobile Web App (iOS PWA) ──
      if (path === '/app-version' && req.method === 'GET') {
        return new Response(JSON.stringify({ v: APP_BUILD_ID }), {
          headers: {
            'Content-Type': 'application/json; charset=utf-8',
            'Cache-Control': 'no-store, no-cache, must-revalidate, max-age=0',
            'Pragma': 'no-cache',
            ...CORS,
          },
        });
      }

      if ((path === '/app' || path === '/app/') && req.method === 'GET') {
        return new Response(APP_HTML, {
          headers: {
            'Content-Type': 'text/html; charset=utf-8',
            'Cache-Control': 'no-store, no-cache, must-revalidate, max-age=0',
            'Pragma': 'no-cache',
            'Expires': '0',
            ...CORS,
          },
        });
      }

      if (path === '/manifest.webmanifest' && req.method === 'GET') {
        return new Response(PWA_MANIFEST, {
          headers: {
            'Content-Type': 'application/manifest+json; charset=utf-8',
            'Cache-Control': 'no-cache',
            ...CORS,
          },
        });
      }

      if (path === '/app-icon.svg' && req.method === 'GET') {
        return new Response(APP_ICON_SVG, {
          headers: {
            'Content-Type': 'image/svg+xml; charset=utf-8',
            'Cache-Control': 'public, max-age=86400',
            ...CORS,
          },
        });
      }

      if (path === '/app-icon.png' && req.method === 'GET') {
        const bin = Uint8Array.from(atob(APP_ICON_PNG_B64), (c) => c.charCodeAt(0));
        return new Response(bin, {
          headers: {
            'Content-Type': 'image/png',
            'Cache-Control': 'public, max-age=86400',
            ...CORS,
          },
        });
      }

      if (path === '/sw.js' && req.method === 'GET') {
        return new Response(SW_JS, {
          headers: {
            'Content-Type': 'application/javascript; charset=utf-8',
            'Cache-Control': 'no-cache',
            ...CORS,
          },
        });
      }

      // ── Community Leaderboard ──
      if (path === '/leaderboard' && req.method === 'GET') {
        const curMonth = new Date().toISOString().slice(0, 7);
        const badgeMap = await loadBadgeMap(env);
        const topMonthRows = (await env.DB.prepare(
          `SELECT * FROM users WHERE banned = 0 AND stats_month = ? AND month_seconds > 0
           ORDER BY month_seconds DESC LIMIT 50`
        ).bind(curMonth).all<UserRow>()).results;
        const topLikesRows = (await env.DB.prepare(
          `SELECT * FROM users WHERE banned = 0 AND liked_count > 0
           ORDER BY liked_count DESC LIMIT 50`
        ).all<UserRow>()).results;
        const mapEntry = (u: UserRow) => ({
          id: u.id,
          username: u.username,
          avatar_url: u.avatar_url || '',
          month_seconds: u.stats_month === curMonth ? (u.month_seconds || 0) : 0,
          total_seconds: u.total_seconds || 0,
          liked_count: u.liked_count || 0,
          custom_badges: publicUser(u, badgeMap).custom_badges,
        });
        return json({
          month: curMonth,
          top_month: topMonthRows.map(mapEntry),
          top_likes: topLikesRows.map(mapEntry),
        });
      }

      // ── Playback Sync (Desktop <-> Mobile) & Personal Remote Control ──
      if (path === '/me/playback' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json().catch(() => ({}))) as Record<string, unknown>;
        const device = body.device === 'mobile' ? 'mobile' : 'desktop';
        const payload = JSON.stringify({ ...body, device, updatedAt: Date.now() }).slice(0, 8192);
        await env.DB.prepare(
          `INSERT INTO user_presence (user_id, username, client_type, last_seen_at, now_playing_json)
           VALUES (?, ?, ?, ?, ?)
           ON CONFLICT(user_id) DO UPDATE SET
             username = excluded.username,
             last_seen_at = excluded.last_seen_at,
             client_type = CASE WHEN excluded.client_type = 'desktop' THEN 'desktop' ELSE user_presence.client_type END,
             now_playing_json = excluded.now_playing_json`
        ).bind(user.id, user.username, device, now, payload).run().catch(() => {});
        return json({ ok: true });
      }

      if (path === '/me/playback' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const row = await env.DB.prepare('SELECT now_playing_json FROM user_presence WHERE user_id = ?')
          .bind(user.id).first<{ now_playing_json?: string }>().catch(() => null);
        let playback: unknown = null;
        if (row?.now_playing_json) {
          try { playback = JSON.parse(row.now_playing_json); } catch {}
        }
        return json({ playback });
      }

      if (path === '/me/jam' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json().catch(() => ({}))) as { code?: string | null };
        const rawCode = typeof body.code === 'string' ? body.code.trim().toUpperCase() : '';
        const cleanCode = /^[A-Z0-9]{4,12}$/.test(rawCode) ? rawCode : '';
        await env.DB.prepare(
          `INSERT INTO user_presence (user_id, username, last_seen_at, jam_code)
           VALUES (?, ?, ?, ?)
           ON CONFLICT(user_id) DO UPDATE SET
             username = excluded.username,
             last_seen_at = excluded.last_seen_at,
             jam_code = excluded.jam_code`
        ).bind(user.id, user.username, now, cleanCode).run().catch(() => {});
        await pushLiveHub(env, {
          targetUserId: user.id,
          event: { type: 'self_jam_sync', jamCode: cleanCode || null },
        });
        return json({ ok: true, jam_code: cleanCode || null });
      }

      if (path === '/me/remote/state' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        let hubData: { online?: boolean; state?: unknown; username?: string; updatedAt?: number } = {};
        try {
          const res = await getLiveHub(env).fetch(`https://hub/internal/remote-state?user_id=${encodeURIComponent(user.id)}`);
          if (res.ok) hubData = (await res.json().catch(() => ({}))) as typeof hubData;
        } catch {}
        const d1Row = await env.DB.prepare(
          'SELECT username, client_type, last_seen_at, now_playing_json FROM user_presence WHERE user_id = ?'
        ).bind(user.id).first<{ username?: string; client_type?: string; last_seen_at?: number; now_playing_json?: string }>().catch(() => null);
        const d1Online = !!(d1Row && (now - Number(d1Row.last_seen_at || 0) <= 180) && d1Row.client_type !== 'mobile');
        let d1State: unknown = null;
        if (d1Row?.now_playing_json) {
          try {
            const parsed = JSON.parse(d1Row.now_playing_json) as { device?: string };
            if (parsed?.device !== 'mobile') d1State = parsed;
          } catch {}
        }
        return json({
          online: !!(hubData.online || d1Online),
          user_id: user.id,
          username: hubData.username || d1Row?.username || user.username,
          state: hubData.state || d1State || null,
          updatedAt: hubData.updatedAt || 0,
        });
      }

      if (path === '/me/remote/cmd' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json().catch(() => ({}))) as { action?: string; value?: number };
        const action = (body.action || '').trim();
        const allowed = ['toggle_play', 'next', 'prev', 'seek', 'volume', 'like', 'dislike', 'mute'];
        if (!allowed.includes(action)) return json({ error: 'Unknown remote action' }, 400);
        let delivered = 0;
        try {
          const pushRes = await pushLiveHub(env, {
            targetUserId: user.id,
            onlyDesktop: true,
            event: { type: 'remote_cmd', action, value: body.value },
          });
          delivered = pushRes.delivered || 0;
        } catch {}
        if (!delivered) {
          const d1Row = await env.DB.prepare('SELECT client_type, last_seen_at FROM user_presence WHERE user_id = ?')
            .bind(user.id).first<{ client_type?: string; last_seen_at?: number }>().catch(() => null);
          if (d1Row && (now - Number(d1Row.last_seen_at || 0) <= 180) && d1Row.client_type !== 'mobile') {
            await env.DB.prepare('UPDATE user_presence SET pending_cmd_json = ? WHERE user_id = ?')
              .bind(JSON.stringify({ action, value: body.value, ts: Date.now() }), user.id).run().catch(() => {});
            delivered = 1;
          }
        }
        return json({ ok: true, delivered, user_id: user.id });
      }

      // ── Mobile Music Search, Resolve, Chart, Stream Proxy & Lyrics ──
      if (path === '/music/search' && req.method === 'GET') {
        const q = (url.searchParams.get('q') || '').trim();
        if (!q) return json({ tracks: [] });
        const srcParam = (url.searchParams.get('sources') || 'soundcloud,audius').toLowerCase();
        const enabled = new Set(srcParam.split(',').map((s) => s.trim()).filter(Boolean));
        const useSc = enabled.size === 0 || enabled.has('soundcloud');
        const useAud = enabled.size === 0 || enabled.has('audius');
        const [sc, aud] = await Promise.all([
          useSc ? searchSoundCloudTracks(q, 14) : Promise.resolve([]),
          useAud ? searchAudiusTracks(q, 10) : Promise.resolve([]),
        ]);
        return json({ tracks: [...sc, ...aud] });
      }

      if (path === '/music/chart' && req.method === 'GET') {
        const genre = (url.searchParams.get('genre') || 'all').trim().toLowerCase();
        const chartSrc = (url.searchParams.get('source') || 'deezer').trim().toLowerCase();
        const mapDzTrack = (t: Record<string, unknown>, outSource = 'deezer') => {
          const art = (t.artist || {}) as Record<string, unknown>;
          const alb = (t.album || {}) as Record<string, unknown>;
          return {
            id: `dz:${t.id}`,
            source: outSource,
            title: String(t.title || 'Untitled'),
            artist: String(art.name || 'Unknown'),
            artists: [{ id: String(art.id || ''), name: String(art.name || 'Unknown') }],
            cover_url: String(alb.cover_big || alb.cover_medium || art.picture_big || ''),
            duration_ms: Math.round(Number(t.duration || 0) * 1000),
            play_count: Number(t.rank || 0),
          };
        };
        if (chartSrc === 'soundcloud') {
          const scQMap: Record<string, string> = {
            all: 'top hits 2025 2026',
            phonk: 'drift phonk',
            rap: 'russian rap hip hop',
            electronic: 'electronic deep house dnb',
            pop: 'pop dance hits',
          };
          const bad = /slot|gacor|judi|togel|situs|casino|bet/i;
          const sc = (await searchSoundCloudTracks(scQMap[genre] || scQMap.all, 24))
            .filter((t) => !bad.test(String(t.title || '')) && !bad.test(String(t.artist || '')));
          return json({ tracks: sc.slice(0, 24), genre, source: chartSrc });
        }
        const dzUrl = chartSrc === 'yandex'
          ? (genre === 'phonk' ? 'https://api.deezer.com/search?q=russian+phonk&order=RANKING&limit=24'
            : genre === 'rap' ? 'https://api.deezer.com/search?q=russian+rap&order=RANKING&limit=24'
            : genre === 'electronic' ? 'https://api.deezer.com/search?q=russian+electronic&order=RANKING&limit=24'
            : 'https://api.deezer.com/search?q=russian+hits+2026&order=RANKING&limit=24')
          : chartSrc === 'spotify'
          ? (genre === 'phonk' ? 'https://api.deezer.com/search?q=phonk+viral&order=RANKING&limit=24'
            : genre === 'rap' ? 'https://api.deezer.com/chart/116/tracks?limit=24&index=12'
            : genre === 'pop' ? 'https://api.deezer.com/chart/132/tracks?limit=24&index=12'
            : genre === 'electronic' ? 'https://api.deezer.com/chart/106/tracks?limit=24&index=12'
            : 'https://api.deezer.com/chart/0/tracks?limit=24&index=10')
          : ({
              all: 'https://api.deezer.com/chart/0/tracks?limit=24',
              rap: 'https://api.deezer.com/chart/116/tracks?limit=24',
              pop: 'https://api.deezer.com/chart/132/tracks?limit=24',
              electronic: 'https://api.deezer.com/chart/106/tracks?limit=24',
              phonk: 'https://api.deezer.com/search?q=phonk&order=RANKING&limit=24',
            }[genre] || 'https://api.deezer.com/chart/0/tracks?limit=24');

        let dzTracks: Array<Record<string, unknown>> = [];
        try {
          const r = await fetch(dzUrl, { headers: { 'Accept': 'application/json', 'User-Agent': 'VolnaCloud/1.0' } });
          if (r.ok) {
            const d = (await r.json()) as { data?: Array<Record<string, unknown>> };
            const rows = Array.isArray(d.data) ? d.data : [];
            dzTracks = rows
              .filter((t) => t && t.id && t.title && (t.artist as Record<string, unknown> | undefined)?.name)
              .map((t) => mapDzTrack(t, chartSrc === 'yandex' || chartSrc === 'spotify' ? chartSrc : 'deezer'));
          }
        } catch {}
        if (dzTracks.length > 0) {
          return json({ tracks: dzTracks.slice(0, 24), genre, source: chartSrc });
        }
        const sc = await searchSoundCloudTracks(genre === 'phonk' ? 'drift phonk' : 'top hits 2026', 18);
        return json({ tracks: sc.slice(0, 24), genre, source: 'soundcloud' });
      }

      if (path === '/music/wave' && req.method === 'GET') {
        const mode = (url.searchParams.get('mode') || 'artist').trim().toLowerCase();
        const artistQ = (url.searchParams.get('artist') || '').split(',')[0].trim();
        const titleQ = (url.searchParams.get('title') || '').trim();
        const out: Array<Record<string, unknown>> = [];
        const seen = new Set<string>();
        const pushDz = (t: Record<string, unknown>) => {
          const art = (t.artist || {}) as Record<string, unknown>;
          const alb = (t.album || {}) as Record<string, unknown>;
          const aName = String(art.name || 'Unknown');
          const tTitle = String(t.title || 'Untitled');
          const sig = `${aName.toLowerCase()}|${tTitle.toLowerCase()}`;
          if (!t.id || seen.has(sig)) return;
          seen.add(sig);
          out.push({
            id: `dz:${t.id}`,
            source: 'deezer',
            title: tTitle,
            artist: aName,
            artists: [{ id: String(art.id || ''), name: aName }],
            cover_url: String(alb.cover_big || alb.cover_medium || art.picture_big || ''),
            duration_ms: Math.round(Number(t.duration || 0) * 1000),
            play_count: Number(t.rank || 0),
          });
        };
        if (artistQ) {
          try {
            const arRes = await fetch(`https://api.deezer.com/search/artist?q=${encodeURIComponent(artistQ)}&limit=1`);
            const arJson = (await arRes.json().catch(() => null)) as { data?: Array<{ id?: number }> } | null;
            const aid = arJson?.data?.[0]?.id;
            if (aid) {
              const [topRes, relRes] = await Promise.all([
                fetch(`https://api.deezer.com/artist/${aid}/top?limit=15`).then((r) => r.json() as Promise<{ data?: Array<Record<string, unknown>> }>).catch(() => null),
                fetch(`https://api.deezer.com/artist/${aid}/related?limit=6`).then((r) => r.json() as Promise<{ data?: Array<Record<string, unknown>> }>).catch(() => null),
              ]);
              if (mode === 'artist' && Array.isArray(topRes?.data)) {
                for (const t of topRes.data) pushDz(t);
              }
              const relArtists = Array.isArray(relRes?.data) ? relRes.data.slice(0, 5) : [];
              const relTops = await Promise.all(
                relArtists.map((ra) =>
                  ra.id ? fetch(`https://api.deezer.com/artist/${String(ra.id)}/top?limit=4`).then((r) => r.json() as Promise<{ data?: Array<Record<string, unknown>> }>).catch(() => null) : Promise.resolve(null)
                )
              );
              for (const rt of relTops) {
                if (Array.isArray(rt?.data)) for (const t of rt.data) pushDz(t);
              }
              if (mode === 'track' && Array.isArray(topRes?.data)) {
                for (const t of topRes.data.slice(0, 6)) pushDz(t);
              }
            }
          } catch {}
        }
        if (out.length === 0) {
          const fallbackQ = mode === 'track' ? `${artistQ} ${titleQ}`.trim() : artistQ;
          if (fallbackQ) {
            const sc = await searchSoundCloudTracks(fallbackQ, 18);
            for (const t of sc) {
              const sig = `${String(t.artist || '').toLowerCase()}|${String(t.title || '').toLowerCase()}`;
              if (!seen.has(sig)) { seen.add(sig); out.push(t); }
            }
          }
        }
        for (let i = out.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [out[i], out[j]] = [out[j], out[i]];
        }
        return json({ tracks: out.slice(0, 24), mode });
      }

      if (path === '/music/resolve' && req.method === 'GET') {
        const id = (url.searchParams.get('id') || '').trim();
        const source = (url.searchParams.get('source') || '').trim().toLowerCase();
        const q = (url.searchParams.get('q') || '').trim();
        const srcParam = (url.searchParams.get('sources') || 'soundcloud,audius').toLowerCase();
        const enabled = new Set(srcParam.split(',').map((s) => s.trim()).filter(Boolean));
        const useSc = enabled.size === 0 || enabled.has('soundcloud');
        const useAud = enabled.size === 0 || enabled.has('audius');

        if (id.startsWith('aud:') && useAud) {
          return json({ ok: true, type: 'mp3', url: `/music/stream?id=${encodeURIComponent(id)}` });
        }
        if ((id.startsWith('sc:') || (source === 'soundcloud' && /^\d+$/.test(id))) && useSc) {
          const rawScId = id.startsWith('sc:') ? id.slice(3) : id;
          const resolved = await resolveScStreamUrl(rawScId, false);
          if (resolved) {
            return json({
              ok: true,
              type: resolved.isHls ? 'hls' : 'mp3',
              url: resolved.isHls ? resolved.url : `/music/stream?id=sc:${encodeURIComponent(rawScId)}`,
            });
          }
        }
        if (q) {
          if (useSc) {
            const scList = await searchSoundCloudTracks(q, 5);
            for (const item of scList) {
              const sid = String(item.id || '');
              if (sid.startsWith('sc:')) {
                const rawScId = sid.slice(3);
                const resolved = await resolveScStreamUrl(rawScId, false);
                if (resolved) {
                  return json({
                    ok: true,
                    type: resolved.isHls ? 'hls' : 'mp3',
                    url: resolved.isHls ? resolved.url : `/music/stream?id=sc:${encodeURIComponent(rawScId)}`,
                  });
                }
              }
            }
          }
          if (useAud) {
            const audList = await searchAudiusTracks(q, 4);
            if (audList.length > 0) {
              const aid = String(audList[0].id || '');
              if (aid.startsWith('aud:')) {
                return json({ ok: true, type: 'mp3', url: `/music/stream?id=${encodeURIComponent(aid)}` });
              }
            }
          }
        }
        return json({ ok: false, error: 'Трек не найден для воспроизведения' }, 404);
      }

      if (path === '/proxy/eu' && req.method === 'GET') {
        const isDesktop = req.headers.get('X-Volna-App') === 'desktop';
        const authU = isDesktop ? null : await requireUser(req, env);
        if (!isDesktop && !authU) return json({ error: 'Unauthorized' }, 401);
        const targetRaw = (url.searchParams.get('url') || '').trim();
        let targetUrl: URL;
        try {
          targetUrl = new URL(targetRaw);
        } catch {
          return json({ error: 'Invalid URL' }, 400);
        }
        if (targetUrl.protocol !== 'https:') {
          return json({ error: 'HTTPS required' }, 403);
        }
        const host = targetUrl.hostname.toLowerCase();
        if (/^\d+\.\d+\.\d+\.\d+$/.test(host) || host.includes(':') || host === 'localhost') {
          return json({ error: 'Forbidden host' }, 403);
        }
        const ALLOWED_MUSIC_SUFFIXES = [
          'soundcloud.com', 'sndcdn.com', 'spotify.com', 'scdn.co',
          'youtube.com', 'googlevideo.com', 'deezer.com', 'audius.co',
          'lrclib.net', 'genius.com',
        ];
        const allowed = ALLOWED_MUSIC_SUFFIXES.some((s) => host === s || host.endsWith('.' + s));
        if (!allowed) {
          return json({ error: 'Host not allowlisted' }, 403);
        }
        return proxyAudioWithRange(targetUrl.toString(), req);
      }

      if (path === '/music/stream' && req.method === 'GET') {
        const id = (url.searchParams.get('id') || '').trim();
        const source = (url.searchParams.get('source') || '').trim().toLowerCase();
        const q = (url.searchParams.get('q') || '').trim();
        const serveSc = async (rawScId: string): Promise<Response | null> => {
          const resolved = await resolveScStreamUrl(rawScId);
          if (!resolved) return null;
          if (resolved.isHls) return Response.redirect(resolved.url, 302);
          const resp = await proxyAudioWithRange(resolved.url, req);
          return resp.status >= 200 && resp.status < 400 ? resp : null;
        };

        if (id.startsWith('aud:')) {
          const rawId = id.slice(4);
          for (const host of AUDIUS_HOSTS) {
            const resp = await proxyAudioWithRange(`${host}/v1/tracks/${encodeURIComponent(rawId)}/stream?app_name=volna`, req);
            if (resp.status >= 200 && resp.status < 400) return resp;
          }
        }
        if (id.startsWith('sc:') || (source === 'soundcloud' && /^\d+$/.test(id))) {
          const rawScId = id.startsWith('sc:') ? id.slice(3) : id;
          const resp = await serveSc(rawScId);
          if (resp) return resp;
        }
        if (q) {
          const scList = await searchSoundCloudTracks(q, 5);
          for (const item of scList) {
            const sid = String(item.id || '');
            if (sid.startsWith('sc:')) {
              const resp = await serveSc(sid.slice(3));
              if (resp) return resp;
            }
          }
          const audList = await searchAudiusTracks(q, 4);
          for (const item of audList) {
            const aid = String(item.id || '');
            if (aid.startsWith('aud:')) {
              for (const host of AUDIUS_HOSTS) {
                const resp = await proxyAudioWithRange(`${host}/v1/tracks/${encodeURIComponent(aid.slice(4))}/stream?app_name=volna`, req);
                if (resp.status >= 200 && resp.status < 400) return resp;
              }
            }
          }
        }
        return json({ error: 'Трек не найден для потокового воспроизведения' }, 404);
      }

      if (path === '/music/lyrics' && req.method === 'GET') {
        const title = (url.searchParams.get('title') || '').trim();
        const artist = (url.searchParams.get('artist') || '').trim();
        const dur = (url.searchParams.get('duration') || '').trim();
        if (!title) return json({ synced: false, lines: [], plain: '' });
        try {
          const params = new URLSearchParams({ track_name: title, artist_name: artist });
          if (dur && Number(dur) > 0) params.set('duration', String(Math.round(Number(dur))));
          let r = await fetch(`https://lrclib.net/api/get?${params.toString()}`);
          if (!r.ok && dur) {
            r = await fetch(`https://lrclib.net/api/get?${new URLSearchParams({ track_name: title, artist_name: artist }).toString()}`);
          }
          if (r.ok) {
            const d = (await r.json()) as { syncedLyrics?: string; plainLyrics?: string };
            if (d.syncedLyrics) {
              const lines = parseLrcLines(d.syncedLyrics);
              if (lines.length) return json({ synced: true, lines, plain: d.plainLyrics || d.syncedLyrics });
            }
            if (d.plainLyrics) return json({ synced: false, lines: [], plain: d.plainLyrics });
          }
          const q = `${artist} ${title}`.trim();
          const sr = await fetch(`https://lrclib.net/api/search?q=${encodeURIComponent(q)}`);
          if (sr.ok) {
            const arr = (await sr.json()) as Array<{ syncedLyrics?: string; plainLyrics?: string }>;
            const withSync = arr.find((x) => x.syncedLyrics);
            if (withSync?.syncedLyrics) {
              const lines = parseLrcLines(withSync.syncedLyrics);
              if (lines.length) return json({ synced: true, lines, plain: withSync.plainLyrics || withSync.syncedLyrics });
            }
            const withPlain = arr.find((x) => x.plainLyrics);
            if (withPlain?.plainLyrics) return json({ synced: false, lines: [], plain: withPlain.plainLyrics });
          }
        } catch {}
        return json({ synced: false, lines: [], plain: '' });
      }

      if (path === '/admin/remote/state' && req.method === 'GET') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const uid = await resolveRemoteTarget(env, url.searchParams.get('user_id') || '');
        if (!uid) return json({ online: false, user_id: '', username: '', state: null });
        const res = await getLiveHub(env).fetch(`https://hub/internal/remote-state?user_id=${encodeURIComponent(uid)}`);
        const data = await res.json().catch(() => ({ online: false, user_id: uid, username: '', state: null }));
        return json(data);
      }

      if (path === '/admin/remote/cmd' && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json()) as { user_id?: string; action?: string; value?: number };
        const action = (body.action || '').trim();
        const allowed = ['toggle_play', 'next', 'prev', 'seek', 'volume', 'like', 'dislike', 'mute'];
        if (!allowed.includes(action)) return json({ error: 'Unknown remote action' }, 400);
        const uid = await resolveRemoteTarget(env, body.user_id || '');
        if (!uid) return json({ ok: false, delivered: 0, error: 'Нет онлайн-клиентов' }, 404);
        const pushRes = await pushLiveHub(env, {
          targetUserId: uid,
          event: { type: 'remote_cmd', action, value: body.value },
        });
        return json({ ok: true, delivered: pushRes.delivered, user_id: uid });
      }

      const admUserStats = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/stats$/);
      if (admUserStats && req.method === 'PATCH') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const uid = admUserStats[1];
        const body = (await req.json()) as { total_seconds?: number; today_seconds?: number };
        const totalSec = Math.max(0, Math.min(100_000_000, Math.floor(Number(body.total_seconds ?? 0))));
        const todaySec = Math.max(0, Math.min(totalSec, Math.floor(Number(body.today_seconds ?? 0))));
        await env.DB.prepare('UPDATE users SET total_seconds = ?, today_seconds = ?, stats_override_at = ? WHERE id = ?')
          .bind(totalSec, todaySec, Date.now(), uid).run();
        await pushLiveHub(env, { targetUserId: uid, event: { type: 'refresh_me' } });
        return json({ ok: true, total_seconds: totalSec, today_seconds: todaySec });
      }

      // ── Admin Moderation (Users, Playlists, Reports) ──
      const admModUser = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/moderate$/);
      if (admModUser && req.method === 'PATCH') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const uid = admModUser[1];
        const body = (await req.json()) as { username?: string; clear_avatar?: boolean; is_support?: boolean; gender?: string };
        if (typeof body.username === 'string' && body.username.trim().length > 0) {
          const cleanName = body.username.trim().slice(0, 32);
          await env.DB.prepare('UPDATE users SET username = ? WHERE id = ?').bind(cleanName, uid).run();
          await env.DB.prepare('UPDATE community_playlists SET author_name = ? WHERE author_id = ?')
            .bind(cleanName, uid).run().catch(() => {});
        }
        if (body.clear_avatar) {
          await env.DB.prepare("UPDATE users SET avatar_url = '' WHERE id = ?").bind(uid).run();
        }
        if (typeof body.gender === 'string') {
          const normGender = body.gender === 'male' || body.gender === 'female' ? body.gender : '';
          await env.DB.prepare('UPDATE users SET gender = ? WHERE id = ?').bind(normGender, uid).run();
        }
        let tgSent = false;
        if (typeof body.is_support === 'boolean') {
          if (body.is_support) {
            const inv = await issueAndSendModInvite(env, uid, false);
            tgSent = inv.tg_sent;
          } else {
            await env.DB.prepare("UPDATE users SET is_support = 0, mod_token = '' WHERE id = ?").bind(uid).run();
          }
        }
        await pushLiveHub(env, { targetUserId: uid, event: { type: 'refresh_me' } });
        return json({ ok: true, tg_sent: tgSent });
      }

      const admSendModInv = path.match(/^\/admin\/users\/([a-zA-Z0-9_-]+)\/send-mod-invite$/);
      if (admSendModInv && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const inv = await issueAndSendModInvite(env, admSendModInv[1], true);
        return json({ ok: true, tg_sent: inv.tg_sent, mod_token: inv.mod_token });
      }

      if (path === '/admin/tinder' && req.method === 'GET') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const gParam = (url.searchParams.get('gender') || 'all').trim();
        const badgeMap = await loadBadgeMap(env);
        const cntRows = (await env.DB.prepare(
          "SELECT COALESCE(gender, '') AS g, COUNT(*) AS cnt FROM users WHERE COALESCE(banned, 0) = 0 GROUP BY g"
        ).all<{ g: string; cnt: number }>()).results;
        const counts = { all: 0, male: 0, female: 0, unset: 0 };
        for (const r of cntRows) {
          const n = Number(r.cnt || 0);
          counts.all += n;
          if (r.g === 'male') counts.male += n;
          else if (r.g === 'female') counts.female += n;
          else counts.unset += n;
        }
        type TinderRow = UserRow & { chunk0_tracks?: string | null };
        const baseSql =
          'SELECT u.*, c.tracks_json AS chunk0_tracks FROM users u LEFT JOIN user_liked_chunks c ON c.user_id = u.id AND c.chunk_idx = 0 WHERE COALESCE(u.banned, 0) = 0';
        const rows = (gParam === 'male' || gParam === 'female'
          ? await env.DB.prepare(`${baseSql} AND u.gender = ? ORDER BY u.total_seconds DESC, u.created_at DESC LIMIT 100`)
              .bind(gParam).all<TinderRow>()
          : gParam === 'unset'
          ? await env.DB.prepare(`${baseSql} AND COALESCE(u.gender, '') = '' ORDER BY u.total_seconds DESC, u.created_at DESC LIMIT 100`)
              .all<TinderRow>()
          : await env.DB.prepare(`${baseSql} ORDER BY u.total_seconds DESC, u.created_at DESC LIMIT 100`)
              .all<TinderRow>()
        ).results;
        await backfillTgUsernames(env, rows);
        const selfId = adm.user?.id || '';
        if (selfId && rows.length > 1) {
          rows.sort((a, b) => (a.id === selfId ? 1 : b.id === selfId ? -1 : 0));
        }
        const srcLabel = (s: string) => {
          const l = (s || '').toLowerCase();
          if (l.includes('yandex') || l === 'ym') return 'Яндекс Музыка';
          if (l.includes('spotify') || l === 'sp') return 'Spotify';
          if (l.includes('soundcloud') || l === 'sc') return 'SoundCloud';
          return '';
        };
        const profiles = rows.map((u) => {
          let likedArr: Array<{ title?: string; artist?: string; artists?: Array<{ name?: string } | string>; source?: string }> = [];
          try {
            const rawJson = u.chunk0_tracks || u.liked_tracks_json || '[]';
            const parsed = JSON.parse(rawJson);
            if (Array.isArray(parsed)) likedArr = parsed;
          } catch {}
          const counts = new Map<string, number>();
          let totalSrc = 0;
          for (const tr of likedArr) {
            const lbl = srcLabel(String(tr?.source || ''));
            if (lbl) {
              counts.set(lbl, (counts.get(lbl) || 0) + 1);
              totalSrc++;
            }
          }
          let topPlatform = '—';
          let topPct = 0;
          for (const [k, v] of counts.entries()) {
            if (v > topPct) { topPlatform = k; topPct = v; }
          }
          const topPlatformPct = totalSrc > 0 ? Math.round((topPct / totalSrc) * 100) : 0;
          const favTracks = likedArr.slice(0, 5).map((t) => {
            const art = Array.isArray(t?.artists)
              ? t.artists.map((a) => (typeof a === 'string' ? a : String(a?.name || ''))).filter(Boolean).join(', ')
              : String(t?.artist || '');
            return {
              title: String(t?.title || 'Без названия').slice(0, 80),
              artist: art.slice(0, 60),
              source: String(t?.source || '').toLowerCase(),
            };
          });
          return {
            id: u.id,
            username: u.username,
            avatar_url: u.avatar_url || '',
            gender: u.gender || '',
            total_seconds: u.total_seconds || 0,
            liked_count: u.liked_count && u.liked_count > 0 ? u.liked_count : likedArr.length,
            top_platform: topPlatform,
            top_platform_pct: topPlatformPct,
            fav_tracks: favTracks,
            telegram_id: u.telegram_id || '',
            tg_username: u.tg_username && u.tg_username !== '-' ? u.tg_username : '',
            custom_badges: resolveVisibleCustomBadges(u.custom_badges_json, u.hidden_badges_json, badgeMap),
          };
        });
        return json({ profiles, counts });
      }

      if (path === '/admin/playlists' && req.method === 'GET') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const rows = (await env.DB.prepare(
          'SELECT id, author_id, author_name, title, description, cover_url, track_count, likes_count, plays_count, created_at FROM community_playlists ORDER BY created_at DESC LIMIT 100'
        ).all<Record<string, unknown>>()).results;
        return json({ playlists: rows });
      }

      const admPlCover = path.match(/^\/admin\/playlists\/([a-zA-Z0-9_-]+)\/clear-cover$/);
      if (admPlCover && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare("UPDATE community_playlists SET cover_url = '' WHERE id = ?").bind(admPlCover[1]).run();
        return json({ ok: true });
      }

      const admPlSetCover = path.match(/^\/admin\/playlists\/([a-zA-Z0-9_-]+)\/set-cover$/);
      if (admPlSetCover && req.method === 'POST') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        const body = (await req.json().catch(() => ({}))) as { cover_url?: string };
        const raw = typeof body.cover_url === 'string' ? body.cover_url.trim() : '';
        const clean = raw === '' ? '' : sanitizeAvatarUrl(raw);
        if (clean === null) {
          return json({ error: 'Некорректная обложка (нужен https:// или картинка до 100 КБ)' }, 400);
        }
        await env.DB.prepare('UPDATE community_playlists SET cover_url = ? WHERE id = ?').bind(clean, admPlSetCover[1]).run();
        return json({ ok: true });
      }

      const admPlDel = path.match(/^\/admin\/playlists\/([a-zA-Z0-9_-]+)$/);
      if (admPlDel && req.method === 'DELETE') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare('DELETE FROM community_playlists WHERE id = ?').bind(admPlDel[1]).run();
        await env.DB.prepare('DELETE FROM playlist_likes WHERE playlist_id = ?').bind(admPlDel[1]).run().catch(() => {});
        return json({ ok: true });
      }

      if (path === '/admin/reports' && req.method === 'GET') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await purgeExpiredClosedTickets(env, now);
        const rows = (await env.DB.prepare(
          'SELECT *, (SELECT COUNT(*) FROM ticket_messages WHERE ticket_id = bug_reports.id) AS messages_count FROM bug_reports ORDER BY created_at DESC LIMIT 50'
        ).all<Record<string, unknown>>()).results;
        return json({ reports: rows });
      }

      const admRepDel = path.match(/^\/admin\/reports\/([a-zA-Z0-9_-]+)$/);
      if (admRepDel && req.method === 'DELETE') {
        if (!(await getAdminAuth(req, env)).ok) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare('DELETE FROM bug_reports WHERE id = ?').bind(admRepDel[1]).run();
        await env.DB.prepare('DELETE FROM ticket_messages WHERE ticket_id = ?').bind(admRepDel[1]).run().catch(() => {});
        await env.DB.prepare('DELETE FROM tg_ticket_links WHERE ticket_id = ?').bind(admRepDel[1]).run().catch(() => {});
        return json({ ok: true });
      }

      const admRepReply = path.match(/^\/admin\/reports\/([a-zA-Z0-9_-]+)\/reply$/);
      if (admRepReply && req.method === 'POST') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const tid = admRepReply[1];
        const ticket = await env.DB.prepare('SELECT id, user_id, username FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string; username: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        const body = (await req.json()) as { text?: string };
        const cleanText = (body.text || '').trim().slice(0, 1500);
        if (!cleanText) return json({ error: 'Введите текст ответа' }, 400);
        const tsMs = Date.now();
        await env.DB.prepare("UPDATE bug_reports SET status = 'open', updated_at = ? WHERE id = ?").bind(now, tid).run();
        const supMsg = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: 'support',
          sender_name: adm.user?.username || 'Поддержка Volna',
          text: cleanText,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(supMsg.id, tid, 'support', supMsg.sender_name, cleanText, tsMs).run();
        if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_message', ticket_id: tid, message: supMsg } });
          const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
          if (author?.telegram_id) {
            await sendTgAndLink(
              env,
              author.telegram_id,
              `🛟 <b>Ответ поддержки по тикету</b> <code>#${escHtml(tid)}</code>:\n\n${escHtml(cleanText)}\n\n<i>↩️ Ответь Reply или в приложении Volna</i>`,
              tid
            );
          }
        }
        return json({ ok: true, message: supMsg });
      }

      const admRepClose = path.match(/^\/admin\/reports\/([a-zA-Z0-9_-]+)\/close$/);
      if (admRepClose && req.method === 'POST') {
        const adm = await getAdminAuth(req, env);
        if (!adm.ok) return json({ error: 'Forbidden' }, 403);
        const tid = admRepClose[1];
        const ticket = await env.DB.prepare('SELECT id, user_id FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        const tsMs = Date.now();
        await env.DB.prepare("UPDATE bug_reports SET status = 'closed', updated_at = ? WHERE id = ?").bind(now, tid).run();
        const sysMsg = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: 'system',
          sender_name: 'Система',
          text: `Тикет закрыт (${adm.user?.username || 'Администратор'})`,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(sysMsg.id, tid, 'system', 'Система', sysMsg.text, tsMs).run();
        if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_update', ticket_id: tid, status: 'closed', message: sysMsg } });
          const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
          if (author?.telegram_id) {
            await sendTgAndLink(env, author.telegram_id, `✅ Тикет <code>#${escHtml(tid)}</code> закрыт администратором.`);
          }
        }
        return json({ ok: true });
      }

      // ── Moderator & Support Panel ──
      if (path === '/mod' && req.method === 'GET') {
        const tokParam = (url.searchParams.get('token') || '').trim();
        const hasCookie = await hasValidGateCookie(req, 'mod', env.JWT_SECRET);
        const tokOk = tokParam ? !!(await getModAuthFromToken(tokParam, env)) : false;
        if (!hasCookie && !tokOk) return notFound404();
        const res = html(MOD_HTML, 200, true);
        if (!hasCookie) {
          const g = await makeGateCookie('mod', env.JWT_SECRET);
          if (g) {
            res.headers.append('Set-Cookie', `volna_mod_gate=${g}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=2592000`);
          }
        }
        return res;
      }

      if (path.startsWith('/mod/')) {
        const hasAuthHdr = !!(req.headers.get('X-Mod-Token') || req.headers.get('X-Admin-Key') || req.headers.get('Authorization') || url.searchParams.get('token'));
        if (!hasAuthHdr && !(await hasValidGateCookie(req, 'mod', env.JWT_SECRET))) {
          return notFound404();
        }
      }

      if (path === '/mod/online' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const live = await getLiveOnline(env);
        const cutoff = now - 180;
        const rows = (await env.DB.prepare(
          'SELECT user_id, username, now_playing_json FROM user_presence WHERE last_seen_at > ?'
        ).bind(cutoff).all<{ user_id: string; username: string; now_playing_json?: string }>()).results;
        const mergedMap: Record<string, { jamCode: string | null; username?: string }> = { ...live.map };
        const mergedNp: Record<string, { title: string; artist: string; source: string; cover_url: string; isPlaying: boolean; updatedAt: number }> = { ...live.now_playing };
        for (const r of rows) {
          if (!mergedMap[r.user_id]) {
            mergedMap[r.user_id] = { jamCode: null, username: r.username };
          }
          if (r.now_playing_json) {
            try {
              const st = JSON.parse(r.now_playing_json) as { track?: { title?: string; artist?: string; source?: string; cover_url?: string }; isPlaying?: boolean; updatedAt?: number };
              if (st?.track?.title && (!mergedNp[r.user_id] || Number(st.updatedAt || 0) >= Number(mergedNp[r.user_id].updatedAt || 0))) {
                mergedNp[r.user_id] = {
                  title: String(st.track.title || ''),
                  artist: String(st.track.artist || ''),
                  source: String(st.track.source || ''),
                  cover_url: String(st.track.cover_url || ''),
                  isPlaying: !!st.isPlaying,
                  updatedAt: Number(st.updatedAt || 0),
                };
              }
            } catch {}
          }
        }
        const mergedUsers = Object.keys(mergedMap);
        return json({
          online_count: mergedUsers.length,
          users: mergedUsers,
          map: mergedMap,
          active_jams: live.active_jams,
          now_playing: mergedNp,
        });
      }

      if (path === '/mod/users' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const q = (url.searchParams.get('q') || '').trim().toLowerCase();
        const badgeMap = await loadBadgeMap(env);
        const totalRow = await env.DB.prepare('SELECT COUNT(*) AS cnt FROM users').first<{ cnt: number }>();
        const rows = q
          ? (await env.DB.prepare(
              'SELECT * FROM users WHERE LOWER(username) LIKE ? OR LOWER(id) LIKE ? ORDER BY created_at DESC LIMIT 50'
            ).bind(`%${q}%`, `%${q}%`).all<UserRow>()).results
          : (await env.DB.prepare('SELECT * FROM users ORDER BY created_at DESC LIMIT 50').all<UserRow>()).results;
        return json({
          total_users: totalRow?.cnt ?? rows.length,
          users: rows.map((u) => ({
            id: u.id,
            username: u.username,
            avatar_url: u.avatar_url || '',
            custom_badges: resolveCustomBadges(u.custom_badges_json, badgeMap),
            is_support: !!(u.is_support),
            is_creator: isUserAdmin(u),
            banned: !!(u.banned),
            created_at: u.created_at,
          })),
        });
      }

      const modUserRoute = path.match(/^\/mod\/users\/([a-zA-Z0-9_-]+)\/moderate$/);
      if (modUserRoute && req.method === 'PATCH') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const uid = modUserRoute[1];
        const target = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(uid).first<UserRow>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        if (isUserAdmin(target) && staff.role !== 'admin') {
          return json({ error: 'Нельзя модерировать создателя' }, 403);
        }
        const body = (await req.json()) as { username?: string; clear_avatar?: boolean };
        if (typeof body.username === 'string' && body.username.trim().length > 0) {
          const cleanName = body.username.trim().slice(0, 32);
          await env.DB.prepare('UPDATE users SET username = ? WHERE id = ?').bind(cleanName, uid).run();
          await env.DB.prepare('UPDATE community_playlists SET author_name = ? WHERE author_id = ?')
            .bind(cleanName, uid).run().catch(() => {});
        }
        if (body.clear_avatar) {
          await env.DB.prepare("UPDATE users SET avatar_url = '' WHERE id = ?").bind(uid).run();
        }
        await pushLiveHub(env, { targetUserId: uid, event: { type: 'refresh_me' } });
        return json({ ok: true });
      }

      if (path === '/mod/playlists' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const rows = (await env.DB.prepare(
          'SELECT id, author_id, author_name, title, description, cover_url, track_count, likes_count, plays_count, created_at FROM community_playlists ORDER BY created_at DESC LIMIT 100'
        ).all<Record<string, unknown>>()).results;
        return json({ playlists: rows });
      }

      const modPlEdit = path.match(/^\/mod\/playlists\/([a-zA-Z0-9_-]+)$/);
      if (modPlEdit && req.method === 'PATCH') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const pid = modPlEdit[1];
        const body = (await req.json()) as { title?: string; description?: string };
        const sets: string[] = [];
        const vals: unknown[] = [];
        if (typeof body.title === 'string') {
          const t = body.title.trim().slice(0, 80);
          if (!t) return json({ error: 'Название не может быть пустым' }, 400);
          sets.push('title = ?');
          vals.push(t);
        }
        if (typeof body.description === 'string') {
          sets.push('description = ?');
          vals.push(body.description.trim().slice(0, 400));
        }
        if (sets.length === 0) return json({ error: 'Нет данных для обновления' }, 400);
        vals.push(pid);
        await env.DB.prepare(`UPDATE community_playlists SET ${sets.join(', ')} WHERE id = ?`).bind(...vals).run();
        return json({ ok: true });
      }

      const modPlCover = path.match(/^\/mod\/playlists\/([a-zA-Z0-9_-]+)\/clear-cover$/);
      if (modPlCover && req.method === 'POST') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare("UPDATE community_playlists SET cover_url = '' WHERE id = ?").bind(modPlCover[1]).run();
        return json({ ok: true });
      }

      const modPlDel = path.match(/^\/mod\/playlists\/([a-zA-Z0-9_-]+)$/);
      if (modPlDel && req.method === 'DELETE') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        await env.DB.prepare('DELETE FROM community_playlists WHERE id = ?').bind(modPlDel[1]).run();
        await env.DB.prepare('DELETE FROM playlist_likes WHERE playlist_id = ?').bind(modPlDel[1]).run().catch(() => {});
        return json({ ok: true });
      }

      if (path === '/mod/reports' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        await purgeExpiredClosedTickets(env, now);
        const rows = (await env.DB.prepare(
          'SELECT *, (SELECT COUNT(*) FROM ticket_messages WHERE ticket_id = bug_reports.id) AS messages_count FROM bug_reports ORDER BY created_at DESC LIMIT 60'
        ).all<Record<string, unknown>>()).results;
        return json({ reports: rows });
      }

      const modRepMsgs = path.match(/^\/mod\/reports\/([a-zA-Z0-9_-]+)\/messages$/);
      if (modRepMsgs && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const tid = modRepMsgs[1];
        const ticket = await env.DB.prepare('SELECT * FROM bug_reports WHERE id = ?').bind(tid).first<Record<string, unknown>>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        const messages = (await env.DB.prepare(
          'SELECT * FROM ticket_messages WHERE ticket_id = ? ORDER BY created_at ASC'
        ).bind(tid).all<Record<string, unknown>>()).results;
        return json({ ticket, messages });
      }

      const modRepReply = path.match(/^\/mod\/reports\/([a-zA-Z0-9_-]+)\/reply$/);
      if (modRepReply && req.method === 'POST') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const tid = modRepReply[1];
        const ticket = await env.DB.prepare('SELECT id, user_id, username FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string; username: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        const body = (await req.json()) as { text?: string };
        const cleanText = (body.text || '').trim().slice(0, 1500);
        if (!cleanText) return json({ error: 'Введите текст ответа' }, 400);
        const tsMs = Date.now();
        await env.DB.prepare("UPDATE bug_reports SET status = 'open', updated_at = ? WHERE id = ?").bind(now, tid).run();
        const supMsg = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: 'support',
          sender_name: staff.user?.username || 'Поддержка Volna',
          text: cleanText,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(supMsg.id, tid, 'support', supMsg.sender_name, cleanText, tsMs).run();
        if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_message', ticket_id: tid, message: supMsg } });
          const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
          if (author?.telegram_id) {
            await sendTgAndLink(
              env,
              author.telegram_id,
              `🛟 <b>Ответ поддержки по тикету</b> <code>#${escHtml(tid)}</code>\n👤 ${escHtml(supMsg.sender_name)}:\n\n${escHtml(cleanText)}\n\n<i>↩️ Ответь Reply или в приложении Volna</i>`,
              tid
            );
          }
        }
        return json({ ok: true, message: supMsg });
      }

      const modRepClose = path.match(/^\/mod\/reports\/([a-zA-Z0-9_-]+)\/close$/);
      if (modRepClose && req.method === 'POST') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const tid = modRepClose[1];
        const ticket = await env.DB.prepare('SELECT id, user_id FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        const tsMs = Date.now();
        await env.DB.prepare("UPDATE bug_reports SET status = 'closed', updated_at = ? WHERE id = ?").bind(now, tid).run();
        const sysMsg = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: 'system',
          sender_name: 'Система',
          text: `Тикет закрыт (${staff.user?.username || 'Поддержка'})`,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(sysMsg.id, tid, 'system', 'Система', sysMsg.text, tsMs).run();
        if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_update', ticket_id: tid, status: 'closed', message: sysMsg } });
          const author = await env.DB.prepare('SELECT telegram_id FROM users WHERE id = ?').bind(ticket.user_id).first<{ telegram_id?: string }>();
          if (author?.telegram_id) {
            await sendTgAndLink(env, author.telegram_id, `✅ Тикет <code>#${escHtml(tid)}</code> закрыт поддержкой.`);
          }
        }
        return json({ ok: true });
      }

      // ── Support / Bug Reports & Tickets ──
      if (path === '/support/report' && req.method === 'POST') {
        const viewer = await requireUser(req, env);
        const body = (await req.json()) as {
          category?: string;
          message?: string;
          contact?: string;
          version?: string;
          screenshots?: unknown[];
          meta?: Record<string, unknown>;
        };
        const category = (body.category || 'Баг / Ошибка').trim().slice(0, 48);
        const message = (body.message || '').trim().slice(0, 1500);
        const contact = (body.contact || '').trim().slice(0, 100);
        const version = (body.version || '').trim().slice(0, 32);
        const screenshots = Array.isArray(body.screenshots)
          ? body.screenshots
              .filter(
                (x): x is string =>
                  typeof x === 'string' &&
                  x.length <= 320_000 &&
                  /^data:image\/(png|jpeg|jpg|webp);base64,[A-Za-z0-9+/=]+$/i.test(x)
              )
              .slice(0, 3)
          : [];
        if (message.length < 5) {
          return json({ error: 'Опиши проблему чуть подробнее (минимум 5 символов)' }, 400);
        }
        const repId = crypto.randomUUID().slice(0, 12);
        const metaObj: Record<string, unknown> = {
          version,
          ...(body.meta && typeof body.meta === 'object' ? body.meta : {}),
          ...(screenshots.length > 0 ? { screenshots } : {}),
        };
        await env.DB.prepare(
          "INSERT INTO bug_reports (id, user_id, username, category, message, contact, meta_json, status, updated_at, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, 'open', ?, ?)"
        ).bind(
          repId,
          viewer?.id ?? '',
          viewer?.username ?? 'Гость',
          category,
          message,
          contact,
          JSON.stringify(metaObj).slice(0, 1_000_000),
          now,
          now
        ).run();

        const initMsgId = crypto.randomUUID().slice(0, 12);
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(initMsgId, repId, 'user', viewer?.username ?? 'Гость', message, Date.now()).run();

        let notified = 0;
        if (env.TELEGRAM_BOT_TOKEN) {
          const supIds = await getSupportTelegramIds(env);
          const senderLine = viewer
            ? `${escHtml(viewer.username)} (<code>${escHtml(viewer.id)}</code>)`
            : 'Не авторизован в Volna ID';
          const trackInfo = typeof metaObj['track'] === 'string' && metaObj['track'] ? `\n🎵 Трек: ${escHtml(String(metaObj['track']))}` : '';
          const platInfo = typeof metaObj['platforms'] === 'string' && metaObj['platforms'] ? `\n🔌 Площадки: ${escHtml(String(metaObj['platforms']))}` : '';
          const tgText =
            `🐞 <b>Новый тикет Volna</b> <code>#${repId}</code>\n` +
            `📂 Категория: <b>${escHtml(category)}</b>\n` +
            `👤 От: ${senderLine}\n` +
            (contact ? `📬 Контакт: <code>${escHtml(contact)}</code>\n` : '') +
            (version ? `📦 Версия: <code>v${escHtml(version)}</code>` : '') +
            platInfo +
            trackInfo +
            `\n\n💬 <b>Описание:</b>\n${escHtml(message)}\n\n<i>↩️ Ответь Reply на это сообщение чтобы написать юзеру (или Reply "/close")</i>`;

          const results = await Promise.all(supIds.map((sid) => sendTgAndLink(env, sid, tgText, repId)));
          notified = results.filter(Boolean).length;
          if (screenshots.length > 0) {
            for (const sid of supIds) {
              for (let idx = 0; idx < screenshots.length; idx++) {
                await sendTgPhoto(
                  env,
                  sid,
                  screenshots[idx],
                  `📎 Скриншот ${idx + 1}/${screenshots.length} к тикету <code>#${repId}</code>`,
                  repId
                );
              }
            }
          }
        }
        return json({ ok: true, id: repId, notified });
      }

      if (path === '/support/tickets' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        await purgeExpiredClosedTickets(env, now);
        const rows = (await env.DB.prepare(
          'SELECT id, category, message, status, updated_at, created_at FROM bug_reports WHERE user_id = ? ORDER BY updated_at DESC, created_at DESC LIMIT 30'
        ).bind(user.id).all<Record<string, unknown>>()).results;
        return json({ tickets: rows });
      }

      const ticketMsgsMatch = path.match(/^\/support\/tickets\/([a-zA-Z0-9_-]+)\/messages$/);
      if (ticketMsgsMatch && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const tid = ticketMsgsMatch[1];
        const ticket = await env.DB.prepare('SELECT * FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string; username: string; category: string; message: string; status: string; created_at: number }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        if (ticket.user_id !== user.id && !user.is_support) return json({ error: 'Forbidden' }, 403);
        const messages = (await env.DB.prepare(
          'SELECT id, ticket_id, sender_role, sender_name, text, created_at FROM ticket_messages WHERE ticket_id = ? ORDER BY created_at ASC LIMIT 100'
        ).bind(tid).all<Record<string, unknown>>()).results;
        return json({ ticket, messages });
      }

      if (ticketMsgsMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const tid = ticketMsgsMatch[1];
        const ticket = await env.DB.prepare('SELECT id, user_id, status FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string; status: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        if (ticket.user_id !== user.id && !user.is_support) return json({ error: 'Forbidden' }, 403);
        if (ticket.status === 'closed') return json({ error: 'Тикет уже закрыт' }, 400);
        const body = (await req.json()) as { text?: string };
        const cleanText = (body.text || '').trim().slice(0, 1500);
        if (!cleanText) return json({ error: 'Введите сообщение' }, 400);
        const tsMs = Date.now();
        const role = ticket.user_id === user.id ? 'user' : 'support';
        const msgObj = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: role,
          sender_name: user.username,
          text: cleanText,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(msgObj.id, tid, role, user.username, cleanText, tsMs).run();
        await env.DB.prepare('UPDATE bug_reports SET updated_at = ? WHERE id = ?').bind(now, tid).run();
        if (role === 'user') {
          const supIds = await getSupportTelegramIds(env);
          await Promise.all(
            supIds.map((sid) =>
              sendTgAndLink(
                env,
                sid,
                `💬 <b>Сообщение в тикете</b> <code>#${escHtml(tid)}</code>\n👤 ${escHtml(user.username)}:\n\n${escHtml(cleanText)}\n\n<i>↩️ Ответь Reply чтобы написать в чат (или /close)</i>`,
                tid
              )
            )
          );
        } else if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_message', ticket_id: tid, message: msgObj } });
        }
        return json({ ok: true, message: msgObj });
      }

      const ticketCloseMatch = path.match(/^\/support\/tickets\/([a-zA-Z0-9_-]+)\/close$/);
      if (ticketCloseMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const tid = ticketCloseMatch[1];
        const ticket = await env.DB.prepare('SELECT id, user_id, status FROM bug_reports WHERE id = ?')
          .bind(tid).first<{ id: string; user_id: string; status: string }>();
        if (!ticket) return json({ error: 'Тикет не найден' }, 404);
        if (ticket.user_id !== user.id && !user.is_support) return json({ error: 'Forbidden' }, 403);
        const tsMs = Date.now();
        await env.DB.prepare("UPDATE bug_reports SET status = 'closed', updated_at = ? WHERE id = ?").bind(now, tid).run();
        const sysText = ticket.user_id === user.id ? 'Тикет закрыт пользователем' : `Тикет закрыт поддержкой (${user.username})`;
        const sysMsg = {
          id: crypto.randomUUID().slice(0, 12),
          ticket_id: tid,
          sender_role: 'system',
          sender_name: 'Система',
          text: sysText,
          created_at: tsMs,
        };
        await env.DB.prepare(
          'INSERT INTO ticket_messages (id, ticket_id, sender_role, sender_name, text, created_at) VALUES (?, ?, ?, ?, ?, ?)'
        ).bind(sysMsg.id, tid, 'system', 'Система', sysText, tsMs).run();
        if (ticket.user_id) {
          await pushLiveHub(env, { targetUserId: ticket.user_id, event: { type: 'ticket_update', ticket_id: tid, status: 'closed', message: sysMsg } });
        }
        const supIds = await getSupportTelegramIds(env);
        await Promise.all(supIds.map((sid) => sendTgAndLink(env, sid, `⚫ Тикет <code>#${escHtml(tid)}</code> закрыт (${escHtml(user.username)}).`)));
        return json({ ok: true });
      }

      // ── Community Playlists ──
      if (path === '/playlists' && req.method === 'GET') {
        const sort = url.searchParams.get('sort') === 'new' ? 'created_at DESC' : 'likes_count DESC, plays_count DESC, created_at DESC';
        const q = (url.searchParams.get('q') || '').trim().toLowerCase();
        const tag = (url.searchParams.get('tag') || '').trim().toLowerCase();
        const rows = (await env.DB.prepare(
          `SELECT id, author_id, author_name, author_badges, title, description, cover_url, tags_json, track_count, likes_count, plays_count, created_at FROM community_playlists ORDER BY ${sort} LIMIT 80`
        ).all<Record<string, unknown>>()).results;

        const filtered = rows.filter((r) => {
          if (q) {
            const hay = `${r.title} ${r.description} ${r.author_name} ${r.tags_json}`.toLowerCase();
            if (!hay.includes(q)) return false;
          }
          if (tag && !String(r.tags_json || '').toLowerCase().includes(tag)) return false;
          return true;
        });
        return json({ playlists: filtered });
      }

      if (path === '/playlists/recommended' && req.method === 'POST') {
        const body = (await req.json().catch(() => ({}))) as { artists?: string[] };
        const likedArtists = (body.artists || []).map((a) => a.toLowerCase()).filter(Boolean);
        const rows = (await env.DB.prepare(
          'SELECT id, author_id, author_name, author_badges, title, description, cover_url, tags_json, tracks_json, track_count, likes_count, plays_count, created_at FROM community_playlists ORDER BY likes_count DESC, created_at DESC LIMIT 80'
        ).all<Record<string, unknown>>()).results;

        const scored = rows.map((r) => {
          const blob = `${r.title} ${r.description} ${r.tracks_json}`.toLowerCase();
          let match = 0;
          for (const art of likedArtists) {
            if (art.length >= 3 && blob.includes(art)) match += 1;
          }
          const score = match * 10 + Number(r.likes_count || 0) * 0.5 + Number(r.plays_count || 0) * 0.1;
          const { tracks_json: _omit, ...summary } = r;
          return { summary, score };
        });
        scored.sort((a, b) => b.score - a.score);
        return json({ playlists: scored.slice(0, 30).map((s) => s.summary) });
      }

      if (path === '/playlists' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Войдите в Volna ID, чтобы публиковать плейлисты' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json()) as {
          title?: string;
          description?: string;
          cover_url?: string;
          tags?: string[];
          tracks?: unknown[];
        };
        const title = (body.title || '').trim().slice(0, 80);
        const tracks = Array.isArray(body.tracks) ? body.tracks.slice(0, 500) : [];
        if (!title || tracks.length === 0) return json({ error: 'Нужно название и хотя бы 1 трек' }, 400);
        const rawCover = typeof body.cover_url === 'string' ? body.cover_url.trim() : '';
        const coverUrl = rawCover === '' ? '' : (sanitizeAvatarUrl(rawCover) ?? '');
        const tracksJson = JSON.stringify(tracks);
        if (tracksJson.length > 524288) {
          return json({ error: 'Плейлист слишком большой (максимум 512 КБ)' }, 400);
        }

        const id = crypto.randomUUID().slice(0, 12);
        const tags = (body.tags || []).map((t) => String(t).trim().replace(/^#/, '')).filter(Boolean).slice(0, 8);
        await env.DB.prepare(
          'INSERT INTO community_playlists (id, author_id, author_name, author_badges, title, description, cover_url, tags_json, tracks_json, track_count, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)'
        ).bind(
          id,
          user.id,
          user.username,
          user.equipped_badges || '[]',
          title,
          (body.description || '').trim().slice(0, 240),
          coverUrl,
          JSON.stringify(tags),
          tracksJson,
          tracks.length,
          now
        ).run();
        return json({ id });
      }

      const plMatch = path.match(/^\/playlists\/([a-zA-Z0-9_-]+)(\/(like|play))?$/);
      if (plMatch) {
        const plId = plMatch[1];
        const action = plMatch[3];
        if (!action && req.method === 'GET') {
          const row = await env.DB.prepare('SELECT * FROM community_playlists WHERE id = ?').bind(plId).first();
          if (!row) return json({ error: 'Плейлист не найден' }, 404);
          return json({ playlist: row });
        }
        if (!action && req.method === 'DELETE') {
          const user = await requireUser(req, env);
          if (!user) return json({ error: 'Unauthorized' }, 401);
          const delRes = await env.DB.prepare('DELETE FROM community_playlists WHERE id = ? AND author_id = ?')
            .bind(plId, user.id).run();
          if ((delRes.meta?.changes ?? 0) > 0) {
            await env.DB.prepare('DELETE FROM playlist_likes WHERE playlist_id = ?').bind(plId).run().catch(() => {});
          }
          return json({ ok: true });
        }
        if (action === 'like' && req.method === 'POST') {
          const user = await requireUser(req, env);
          if (!user) return json({ error: 'Войдите в Volna ID' }, 401);
          const plExists = await env.DB.prepare('SELECT id FROM community_playlists WHERE id = ?').bind(plId).first();
          if (!plExists) return json({ error: 'Плейлист не найден' }, 404);
          const existing = await env.DB.prepare(
            'SELECT 1 FROM playlist_likes WHERE playlist_id = ? AND user_id = ?'
          ).bind(plId, user.id).first();
          if (existing) {
            await env.DB.prepare('DELETE FROM playlist_likes WHERE playlist_id = ? AND user_id = ?')
              .bind(plId, user.id).run();
            await env.DB.prepare('UPDATE community_playlists SET likes_count = MAX(0, likes_count - 1) WHERE id = ?')
              .bind(plId).run();
            return json({ liked: false });
          } else {
            await env.DB.prepare('INSERT INTO playlist_likes (playlist_id, user_id, created_at) VALUES (?, ?, ?)')
              .bind(plId, user.id, now).run();
            await env.DB.prepare('UPDATE community_playlists SET likes_count = likes_count + 1 WHERE id = ?')
              .bind(plId).run();
            return json({ liked: true });
          }
        }
        if (action === 'play' && req.method === 'POST') {
          await env.DB.prepare('UPDATE community_playlists SET plays_count = plays_count + 1 WHERE id = ?')
            .bind(plId).run();
          return json({ ok: true });
        }
      }

      // ── Live Hub & Jam Invites ──
      if (path === '/live/ws') {
        const tok = (url.searchParams.get('token') || '').trim();
        const uid = tok ? await verifyJwt(tok, env.JWT_SECRET) : null;
        if (!uid) return json({ error: 'Unauthorized' }, 401);
        const user = await env.DB.prepare('SELECT id, username, avatar_url FROM users WHERE id = ?')
          .bind(uid).first<{ id: string; username: string; avatar_url?: string }>();
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const headers = new Headers(req.headers);
        headers.set('X-User-Id', user.id);
        headers.set('X-Username', encodeURIComponent(user.username || 'Слушатель'));
        headers.set('X-Avatar-Url', user.avatar_url || '');
        headers.set('X-Client-Type', (url.searchParams.get('client') || 'desktop').trim());
        const fwd = new Request('https://hub/live/ws', { headers, method: req.method });
        return getLiveHub(env).fetch(fwd);
      }

      if (path === '/jam/invite' && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const body = (await req.json()) as { to_user_id?: string; code?: string };
        const toId = (body.to_user_id || '').trim();
        const code = (body.code || '').trim().toUpperCase();
        if (!toId || !/^[A-Z0-9]{4,12}$/.test(code)) {
          return json({ error: 'Некорректные данные приглашения' }, 400);
        }
        const pushRes = await pushLiveHub(env, {
          targetUserId: toId,
          event: {
            type: 'jam_invite',
            from_id: user.id,
            from_name: user.username,
            from_avatar: user.avatar_url || '',
            code,
            ts: Date.now(),
          },
        });
        return json({ ok: true, delivered: pushRes.delivered });
      }

      // ── Direct Messages (ЛС без Jam) ──
      const dmMatch = path.match(/^\/dm\/([a-zA-Z0-9_-]+)$/);
      if (dmMatch && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const friendId = dmMatch[1];
        const target = await env.DB.prepare('SELECT id FROM users WHERE id = ?').bind(friendId).first<{ id: string }>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        const rows = (await env.DB.prepare(
          `SELECT id, from_id, to_id, text, created_at FROM direct_messages
           WHERE (from_id = ? AND to_id = ?) OR (from_id = ? AND to_id = ?)
           ORDER BY created_at DESC LIMIT 80`
        ).bind(user.id, friendId, friendId, user.id).all<Record<string, unknown>>()).results;
        return json({ messages: rows.reverse() });
      }

      if (dmMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        if (user.banned) return json({ error: 'Аккаунт заблокирован' }, 403);
        const friendId = dmMatch[1];
        if (friendId === user.id) return json({ error: 'Нельзя написать самому себе' }, 400);
        const target = await env.DB.prepare('SELECT id FROM users WHERE id = ?').bind(friendId).first<{ id: string }>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        if (!isUserAdmin(user) && !user.is_support) {
          const fr = await env.DB.prepare(
            `SELECT 1 AS ok FROM friendships
             WHERE ((user_id = ? AND friend_id = ?) OR (user_id = ? AND friend_id = ?))
               AND status = 'accepted' LIMIT 1`
          ).bind(user.id, friendId, friendId, user.id).first<{ ok: number }>();
          if (!fr) return json({ error: 'Писать в ЛС можно только друзьям' }, 403);
        }
        const body = (await req.json()) as { text?: string };
        const cleanText = String(body.text || '').trim().slice(0, 1000);
        if (!cleanText) return json({ error: 'Пустое сообщение' }, 400);
        const msgObj = {
          id: crypto.randomUUID(),
          from_id: user.id,
          from_name: user.username,
          from_avatar: user.avatar_url || '',
          to_id: friendId,
          text: cleanText,
          created_at: Date.now(),
        };
        await env.DB.prepare(
          'INSERT INTO direct_messages (id, from_id, to_id, text, created_at) VALUES (?, ?, ?, ?, ?)'
        ).bind(msgObj.id, msgObj.from_id, msgObj.to_id, msgObj.text, msgObj.created_at).run();
        await pushLiveHub(env, { targetUserId: friendId, event: { type: 'dm', message: msgObj } });
        return json({ ok: true, message: msgObj });
      }

      const jamRedirectMatch = path.match(/^\/(?:j|jam)\/([A-Za-z0-9]{4,12})$/);
      if (jamRedirectMatch && req.method === 'GET') {
        const code = jamRedirectMatch[1].toUpperCase();
        const deepLink = `volna://jam/${code}`;
        return html(`<!doctype html>
<html lang="ru">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width,initial-scale=1" />
  <title>Volna Jam — Комната ${code}</title>
  <meta property="og:title" content="Volna Jam — Комната ${code}" />
  <meta property="og:description" content="Присоединяйся к совместному прослушиванию в Volna!" />
  <meta name="theme-color" content="#a855f7" />
  <style>
    body{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(circle at 25% 10%,#251548 0%,#0b0d14 60%);color:#f3f4f6;font-family:'Segoe UI',system-ui,sans-serif;padding:20px}
    .card{max-width:420px;width:100%;background:rgba(255,255,255,0.06);border:1px solid rgba(255,255,255,0.14);border-radius:22px;padding:28px 24px;text-align:center;backdrop-filter:blur(16px)}
    .badge{display:inline-block;padding:4px 12px;border-radius:999px;background:rgba(168,85,247,0.22);border:1px solid rgba(168,85,247,0.45);color:#d8b4fe;font-size:12px;font-weight:700;letter-spacing:.06em;margin-bottom:12px}
    h1{margin:0 0 8px;font-size:24px}
    .code{font-family:monospace;font-size:28px;font-weight:900;letter-spacing:.14em;background:rgba(0,0,0,0.35);padding:10px 16px;border-radius:12px;margin:14px 0}
    .btn{display:block;width:100%;box-sizing:border-box;padding:13px 18px;border-radius:12px;background:#fff;color:#111;font-weight:800;font-size:15px;text-decoration:none;border:none;cursor:pointer;margin-top:10px}
    .sec{background:rgba(255,255,255,0.1);color:#fff;border:1px solid rgba(255,255,255,0.16)}
    .sub{font-size:13px;color:#9ca3af;line-height:1.5;margin-top:12px}
    a.dl{color:#c084fc;text-decoration:none;font-weight:600}
  </style>
</head>
<body>
  <div class="card">
    <div class="badge">VOLNA JAM</div>
    <h1>Совместное прослушивание</h1>
    <div class="code">${code}</div>
    <a class="btn" href="${deepLink}">Открыть в Volna</a>
    <button class="btn sec" onclick="navigator.clipboard?.writeText('${code}');this.textContent='Код скопирован!'">Скопировать код комнаты</button>
    <p class="sub">Если приложение не открылось автоматически, нажми кнопку выше или вставь код в разделе «Сообщество → Jam».<br/><a class="dl" href="https://deloriantype.github.io/volna" target="_blank">Скачать Volna</a></p>
  </div>
  <script>setTimeout(function(){window.location.href='${deepLink}';},120);</script>
</body>
</html>`);
      }

      if (path === '/mod/voice/rooms' && req.method === 'GET') {
        const staff = await getModAuth(req, env);
        if (!staff) return json({ error: 'Forbidden' }, 403);
        const rooms = await Promise.all(
          STAFF_VOICE_ROOMS.map(async (r) => {
            try {
              const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(`__VOLNA_VOICE_${r.id}__`));
              const res = await stub.fetch('https://voice/voice/status');
              const data = (await res.json().catch(() => ({ count: 0, peers: [] }))) as { count: number; peers: unknown[] };
              return { id: r.id, name: r.name, count: data.count || 0, peers: data.peers || [] };
            } catch {
              return { id: r.id, name: r.name, count: 0, peers: [] };
            }
          })
        );
        return json({ rooms });
      }

      const modVoiceWs = path.match(/^\/(?:mod\/)?voice\/([a-z0-9-]+)\/ws$/);
      if (modVoiceWs) {
        const roomId = modVoiceWs[1];
        const isStaffRoom = STAFF_VOICE_ROOMS.some((r) => r.id === roomId);
        const isCallRoom = /^call-[a-z0-9]{6,20}$/.test(roomId);
        if (!isStaffRoom && !isCallRoom) {
          return json({ error: 'Unknown voice room' }, 404);
        }
        const tok = (url.searchParams.get('token') || '').trim();
        let userId = '';
        let userName = '';
        let userAvatar = '';
        let userRole = 'user';
        const staff = await getModAuthFromToken(tok, env);
        if (staff) {
          userId = staff.user?.id || 'admin';
          userName = staff.user?.username || 'Admin';
          userAvatar = staff.user?.avatar_url || '';
          userRole = staff.role;
        } else if (isCallRoom && tok) {
          const uid = await verifyJwt(tok, env.JWT_SECRET);
          if (uid) {
            const u = await env.DB.prepare('SELECT id, username, avatar_url, banned FROM users WHERE id = ?').bind(uid).first<UserRow>();
            if (u && !u.banned) {
              userId = u.id;
              userName = u.username;
              userAvatar = u.avatar_url || '';
              userRole = 'user';
            }
          }
        }
        if (!userId) return json({ error: 'Forbidden' }, 403);
        const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(`__VOLNA_VOICE_${roomId}__`));
        const headers = new Headers(req.headers);
        headers.set('X-User-Id', userId);
        headers.set('X-User-Name', encodeURIComponent(userName || 'Модератор'));
        headers.set('X-User-Avatar', userAvatar);
        headers.set('X-User-Role', userRole);
        return stub.fetch(new Request('https://voice/voice/ws', { headers }));
      }

      // ── Volna Jam ──
      if (path === '/jam/create' && req.method === 'POST') {
        const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';
        let code = '';
        const rnd = crypto.getRandomValues(new Uint8Array(6));
        for (let i = 0; i < 6; i++) code += chars[rnd[i] % chars.length];
        return json({ code });
      }

      const jamWsMatch = path.match(/^\/jam\/([A-Za-z0-9]{4,12})\/ws$/);
      if (jamWsMatch) {
        const code = jamWsMatch[1].toUpperCase();
        const tok = (url.searchParams.get('token') || '').trim();
        const uid = tok ? await verifyJwt(tok, env.JWT_SECRET) : null;
        let isCreator = false;
        if (uid) {
          const u = await env.DB.prepare('SELECT custom_badges_json FROM users WHERE id = ?')
            .bind(uid).first<{ custom_badges_json?: string }>();
          if (u?.custom_badges_json) {
            try {
              const arr = JSON.parse(u.custom_badges_json);
              if (Array.isArray(arr) && arr.includes('creator')) isCreator = true;
            } catch {}
          }
        }
        const headers = new Headers(req.headers);
        if (uid) {
          headers.set('X-User-Id', uid);
          ctx.waitUntil(
            env.DB.prepare(
              `INSERT INTO user_presence (user_id, last_seen_at, jam_code)
               VALUES (?, ?, ?)
               ON CONFLICT(user_id) DO UPDATE SET
                 last_seen_at = excluded.last_seen_at,
                 jam_code = excluded.jam_code`
            ).bind(uid, now, code).run().catch(() => {})
          );
        }
        headers.set('X-Is-Creator', isCreator ? '1' : '0');
        const fwd = new Request(req.url, { headers, method: req.method });
        const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(code));
        return stub.fetch(fwd);
      }

      return json({ error: 'Not Found' }, 404);
    } catch (err) {
      console.error(err);
      return json({ error: 'Internal Server Error' }, 500);
    }
  },
  async scheduled(_event: ScheduledEvent, env: Env, ctx: ExecutionContext): Promise<void> {
    ctx.waitUntil(
      Promise.all([
        purgeExpiredClosedTickets(env, Math.floor(Date.now() / 1000)),
        checkAndNotifyNewRelease(env),
      ])
    );
  },
};

async function checkAndNotifyNewRelease(env: Env): Promise<void> {
  try {
    const resp = await fetch('https://api.github.com/repos/deloriantype/volna/releases/latest', {
      headers: { 'User-Agent': 'Volna-Cloud' },
    });
    if (!resp.ok) return;
    const data = (await resp.json().catch(() => ({}))) as { tag_name?: string; html_url?: string };
    const tag = (data.tag_name || '').trim();
    const htmlUrl = (data.html_url || '').trim();
    if (!tag || !htmlUrl) return;
    const meta = await env.DB.prepare("SELECT value FROM app_meta WHERE key = 'last_notified_release'")
      .first<{ value?: string }>();
    if (meta?.value === tag) return;
    await env.DB.prepare("INSERT OR REPLACE INTO app_meta (key, value) VALUES ('last_notified_release', ?)")
      .bind(tag)
      .run();
    await sendTgAndLink(
      env,
      '534216839',
      `🚀 <b>Вышел новый релиз Volna ${escHtml(tag)}!</b>\n\n🔗 Релиз на GitHub: ${escHtml(htmlUrl)}\n⬇️ Скачать установщик: https://github.com/deloriantype/volna/releases/latest/download/Volna-Setup.exe`
    );
  } catch {}
}

export class JamRoom {
  private sessions = new Map<WebSocket, { id: string; userId: string; name: string; isHost: boolean; isCreator: boolean }>();
  private liveSessions = new Map<WebSocket, { userId: string; username: string; jamCode: string | null; clientType: string }>();
  private httpHeartbeats = new Map<string, { username: string; seenAt: number; clientType: string }>();
  private voiceSessions = new Map<
    WebSocket,
    { peerId: string; userId: string; name: string; avatar: string; role: string; muted: boolean; cam: boolean; deafened: boolean }
  >();
  private remoteStates = new Map<string, { state: unknown; updatedAt: number; username: string }>();
  private allowedCallUserId = '';
  private originalHostUserId = '';
  private hostGraceTimer: ReturnType<typeof setTimeout> | null = null;
  private chatHistory: { id: string; name: string; text: string; isHost: boolean; ts: number }[] = [];
  private jamQueue: unknown[] = [];
  private roomState: {
    track: unknown | null;
    isPlaying: boolean;
    positionSec: number;
    updatedAtMs: number;
    allowGuestsControl: boolean;
    seq: number;
  } = {
    track: null,
    isPlaying: false,
    positionSec: 0,
    updatedAtMs: Date.now(),
    allowGuestsControl: false,
    seq: 0,
  };

  async fetch(req: Request): Promise<Response> {
    const url = new URL(req.url);

    if (url.pathname === '/voice/init-call' && req.method === 'POST') {
      const body = (await req.json().catch(() => ({}))) as { userId?: string };
      this.allowedCallUserId = (body.userId || '').trim();
      return new Response(JSON.stringify({ ok: true }), { headers: { 'Content-Type': 'application/json' } });
    }

    if (url.pathname === '/voice/decline' && req.method === 'POST') {
      const body = (await req.json().catch(() => ({}))) as { userName?: string };
      const raw = JSON.stringify({ type: 'voice_declined', by: body.userName || 'Пользователь' });
      for (const ws of this.voiceSessions.keys()) {
        try { ws.send(raw); } catch {}
      }
      return new Response(JSON.stringify({ ok: true }), { headers: { 'Content-Type': 'application/json' } });
    }

    if (url.pathname === '/voice/status') {
      const peers = Array.from(this.voiceSessions.values());
      return new Response(JSON.stringify({ count: peers.length, peers }), {
        headers: { 'Content-Type': 'application/json' },
      });
    }

    if (url.pathname === '/voice/ws') {
      if (req.headers.get('Upgrade') !== 'websocket') {
        return new Response('Expected WebSocket', { status: 426 });
      }
      const hdrUid = req.headers.get('X-User-Id') || '';
      const hdrRole = req.headers.get('X-User-Role') || 'mod';
      if (hdrRole === 'user' && this.allowedCallUserId && hdrUid !== this.allowedCallUserId) {
        return new Response('Forbidden', { status: 403 });
      }
      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      server.accept();

      const peerId = crypto.randomUUID().slice(0, 10);
      const userId = req.headers.get('X-User-Id') || peerId;
      const rawUname = req.headers.get('X-User-Name') || '';
      let decodedUname = rawUname;
      try { if (rawUname) decodedUname = decodeURIComponent(rawUname); } catch {}
      const name = (decodedUname || 'Модератор').slice(0, 32);
      const avatar = req.headers.get('X-User-Avatar') || '';
      const role = req.headers.get('X-User-Role') || 'mod';

      const peerMeta = { peerId, userId, name, avatar, role, muted: false, cam: false, deafened: false };
      const existingPeers = Array.from(this.voiceSessions.values());
      this.voiceSessions.set(server, peerMeta);

      server.send(JSON.stringify({ type: 'voice_welcome', peerId, peers: existingPeers }));
      for (const ws of this.voiceSessions.keys()) {
        if (ws === server) continue;
        try { ws.send(JSON.stringify({ type: 'voice_peer_joined', peer: peerMeta })); } catch {}
      }

      server.addEventListener('message', (ev) => {
        try {
          const msg = JSON.parse(String(ev.data)) as {
            type?: string;
            to?: string;
            data?: unknown;
            muted?: boolean;
            cam?: boolean;
            deafened?: boolean;
            t?: unknown;
          };
          const me = this.voiceSessions.get(server);
          if (!me) return;
          if (msg.type === 'ping') {
            try { server.send(JSON.stringify({ type: 'pong', t: msg.t ?? null })); } catch {}
            return;
          }
          if (msg.type === 'voice_state') {
            if (typeof msg.muted === 'boolean') me.muted = msg.muted;
            if (typeof msg.cam === 'boolean') me.cam = msg.cam;
            if (typeof msg.deafened === 'boolean') me.deafened = msg.deafened;
            const raw = JSON.stringify({ type: 'voice_state', peerId: me.peerId, muted: me.muted, cam: me.cam, deafened: me.deafened });
            for (const ws of this.voiceSessions.keys()) {
              if (ws === server) continue;
              try { ws.send(raw); } catch {}
            }
            return;
          }
          if (msg.type === 'signal' && msg.to) {
            for (const [targetWs, targetMeta] of this.voiceSessions.entries()) {
              if (targetMeta.peerId === msg.to) {
                try { targetWs.send(JSON.stringify({ type: 'signal', from: me.peerId, data: msg.data })); } catch {}
                break;
              }
            }
          }
        } catch {}
      });

      const cleanupVoice = () => {
        const left = this.voiceSessions.get(server);
        if (!left) return;
        this.voiceSessions.delete(server);
        const raw = JSON.stringify({ type: 'voice_peer_left', peerId: left.peerId });
        for (const ws of this.voiceSessions.keys()) {
          try { ws.send(raw); } catch {}
        }
      };
      server.addEventListener('close', cleanupVoice);
      server.addEventListener('error', cleanupVoice);

      return new Response(null, { status: 101, webSocket: client });
    }

    if (url.pathname === '/internal/heartbeat' && req.method === 'POST') {
      const body = (await req.json().catch(() => ({}))) as { userId?: string; username?: string; clientType?: string };
      const uid = (body.userId || '').trim();
      if (uid) {
        const prev = this.httpHeartbeats.get(uid);
        const ct = (body.clientType || 'desktop').trim();
        const mergedCt = (ct === 'desktop' || prev?.clientType === 'desktop') ? 'desktop' : ct;
        this.httpHeartbeats.set(uid, {
          username: (body.username || prev?.username || 'Слушатель').trim(),
          seenAt: Date.now(),
          clientType: mergedCt,
        });
      }
      return new Response(JSON.stringify({ ok: true }), { headers: { 'Content-Type': 'application/json' } });
    }

    if (url.pathname === '/internal/online') {
      const now = Date.now();
      const map: Record<string, { jamCode: string | null; username: string }> = {};
      const jamGroups = new Map<string, Set<string>>();
      for (const meta of this.liveSessions.values()) {
        const prev = map[meta.userId];
        const jc = meta.jamCode || prev?.jamCode || null;
        map[meta.userId] = { jamCode: jc, username: meta.username };
        if (jc) {
          if (!jamGroups.has(jc)) jamGroups.set(jc, new Set());
          jamGroups.get(jc)!.add(meta.username);
        }
      }
      for (const [uid, hb] of this.httpHeartbeats.entries()) {
        if (now - hb.seenAt > 75_000) {
          this.httpHeartbeats.delete(uid);
          continue;
        }
        if (!map[uid]) {
          map[uid] = { jamCode: null, username: hb.username };
        }
      }
      const users = Object.keys(map);
      const active_jams = Array.from(jamGroups.entries()).map(([code, set]) => ({
        code,
        members: Array.from(set),
      }));
      const now_playing: Record<string, { title: string; artist: string; source: string; cover_url: string; isPlaying: boolean; updatedAt: number }> = {};
      for (const uid of users) {
        const saved = this.remoteStates.get(uid);
        const st = saved?.state as { track?: { title?: string; artist?: string; source?: string; cover_url?: string }; isPlaying?: boolean } | null;
        if (st?.track?.title) {
          now_playing[uid] = {
            title: String(st.track.title || ''),
            artist: String(st.track.artist || ''),
            source: String(st.track.source || ''),
            cover_url: String(st.track.cover_url || ''),
            isPlaying: !!st.isPlaying,
            updatedAt: saved?.updatedAt || 0,
          };
        }
      }
      return new Response(JSON.stringify({ online_count: users.length, map, users, active_jams, now_playing }), {
        headers: { 'Content-Type': 'application/json' },
      });
    }

    if (url.pathname === '/internal/remote-state') {
      const uid = (url.searchParams.get('user_id') || '').trim();
      let online = false;
      let username = '';
      for (const meta of this.liveSessions.values()) {
        if (meta.userId === uid && meta.clientType !== 'mobile') {
          online = true;
          username = meta.username;
          break;
        }
      }
      if (!online) {
        const hb = this.httpHeartbeats.get(uid);
        if (hb && Date.now() - hb.seenAt <= 180_000 && hb.clientType !== 'mobile') {
          online = true;
          username = hb.username;
        }
      }
      const saved = this.remoteStates.get(uid);
      return new Response(
        JSON.stringify({
          online,
          user_id: uid,
          username: username || saved?.username || '',
          state: saved?.state ?? null,
          updatedAt: saved?.updatedAt ?? 0,
        }),
        { headers: { 'Content-Type': 'application/json' } }
      );
    }

    if (url.pathname === '/internal/push' && req.method === 'POST') {
      const body = (await req.json().catch(() => ({}))) as {
        targetUserId?: string;
        broadcast?: boolean;
        onlyDesktop?: boolean;
        event?: unknown;
      };
      const raw = JSON.stringify(body.event ?? {});
      const deliveredUsers = new Set<string>();
      for (const [ws, meta] of this.liveSessions.entries()) {
        if (body.onlyDesktop && meta.clientType === 'mobile') continue;
        if (body.broadcast || (body.targetUserId && meta.userId === body.targetUserId)) {
          try {
            ws.send(raw);
            deliveredUsers.add(meta.userId);
          } catch {}
        }
      }
      return new Response(JSON.stringify({ delivered: deliveredUsers.size }), {
        headers: { 'Content-Type': 'application/json' },
      });
    }

    if (url.pathname === '/live/ws') {
      if (req.headers.get('Upgrade') !== 'websocket') {
        return new Response('Expected WebSocket', { status: 426 });
      }
      const userId = (req.headers.get('X-User-Id') || '').trim();
      const rawLiveName = req.headers.get('X-Username') || '';
      let decodedLiveName = rawLiveName;
      try { if (rawLiveName) decodedLiveName = decodeURIComponent(rawLiveName); } catch {}
      const username = (decodedLiveName || 'Слушатель').trim();
      const clientType = (req.headers.get('X-Client-Type') || 'desktop').trim();
      if (!userId) return new Response('Unauthorized', { status: 401 });

      const pair = new WebSocketPair();
      const [client, server] = Object.values(pair);
      server.accept();

      this.liveSessions.set(server, { userId, username, jamCode: null, clientType });
      const snapshot: Record<string, { jamCode: string | null }> = {};
      for (const meta of this.liveSessions.values()) {
        snapshot[meta.userId] = { jamCode: meta.jamCode || snapshot[meta.userId]?.jamCode || null };
      }
      try {
        server.send(JSON.stringify({ type: 'presence_snapshot', map: snapshot }));
      } catch {}
      this.broadcastLive({ type: 'presence', userId, online: true, jamCode: null }, server);

      server.addEventListener('message', (ev) => {
        try {
          const rawData = String(ev.data);
          if (rawData.length > 4096) return;
          const msg = JSON.parse(rawData) as { type?: string; jamCode?: string | null; state?: unknown };
          const meta = this.liveSessions.get(server);
          if (!meta) return;
          if (msg.type === 'ping') {
            try { server.send('{"type":"pong"}'); } catch {}
            return;
          }
          if (msg.type === 'remote_state' && msg.state !== undefined) {
            this.remoteStates.set(meta.userId, {
              state: msg.state,
              updatedAt: Date.now(),
              username: meta.username,
            });
            return;
          }
          if (msg.type === 'jam_status') {
            const cleanCode = typeof msg.jamCode === 'string' && /^[A-Za-z0-9]{4,12}$/.test(msg.jamCode)
              ? msg.jamCode.toUpperCase()
              : null;
            meta.jamCode = cleanCode;
            this.broadcastLive({ type: 'presence', userId: meta.userId, online: true, jamCode: cleanCode }, server);
            if ((msg as { syncSelf?: boolean }).syncSelf && meta.userId) {
              const syncRaw = JSON.stringify({ type: 'self_jam_sync', jamCode: cleanCode });
              for (const [otherWs, otherMeta] of this.liveSessions.entries()) {
                if (otherWs !== server && otherMeta.userId === meta.userId) {
                  try { otherWs.send(syncRaw); } catch {}
                }
              }
            }
          }
        } catch {}
      });

      server.addEventListener('close', () => {
        const leaving = this.liveSessions.get(server);
        this.liveSessions.delete(server);
        if (leaving) {
          let stillOnline = false;
          for (const m of this.liveSessions.values()) {
            if (m.userId === leaving.userId) {
              stillOnline = true;
              break;
            }
          }
          if (!stillOnline) {
            this.broadcastLive({ type: 'presence', userId: leaving.userId, online: false, jamCode: null });
          }
        }
      });

      return new Response(null, { status: 101, webSocket: client });
    }

    if (req.headers.get('Upgrade') !== 'websocket') {
      return new Response('Expected WebSocket', { status: 426 });
    }
    if (this.sessions.size >= 50) {
      return new Response('Room full', { status: 429 });
    }
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    server.accept();

    const name = (url.searchParams.get('name') || 'Слушатель').trim().slice(0, 28) || 'Слушатель';
    const userId = (req.headers.get('X-User-Id') || '').trim();
    const isCreator = req.headers.get('X-Is-Creator') === '1';
    const memberId = crypto.randomUUID().slice(0, 8);
    if (!this.originalHostUserId && userId) {
      this.originalHostUserId = userId;
    }
    let isHost = false;
    if (userId && userId === this.originalHostUserId) {
      if (this.hostGraceTimer) { clearTimeout(this.hostGraceTimer); this.hostGraceTimer = null; }
      for (const s of this.sessions.values()) {
        if (s.userId !== userId) s.isHost = false;
      }
      isHost = true;
    } else {
      const sameUserIsHost = !!userId && Array.from(this.sessions.values()).some((s) => s.userId === userId && s.isHost);
      isHost = this.sessions.size === 0 || sameUserIsHost;
    }
    this.sessions.set(server, { id: memberId, userId, name, isHost, isCreator });

    server.send(JSON.stringify({ type: 'welcome', memberId, isHost, isCreator }));
    server.send(JSON.stringify({ type: 'state', ...this.roomState, queue: this.jamQueue, serverNowMs: Date.now(), members: this.memberList() }));
    if (this.chatHistory.length > 0) {
      server.send(JSON.stringify({ type: 'chat_history', messages: this.chatHistory }));
    }
    this.broadcast({ type: 'members', members: this.memberList() });

    server.addEventListener('message', (ev) => {
      try {
        const rawData = String(ev.data);
        if (rawData.length > 16384) return;
        const msg = JSON.parse(rawData) as {
          type: string;
          t?: number;
          track?: unknown;
          isPlaying?: boolean;
          positionSec?: number;
          allowGuestsControl?: boolean;
          text?: string;
          memberId?: string;
          to?: string;
          data?: unknown;
          index?: number;
        };
        const meta = this.sessions.get(server);
        if (!meta) return;
        if (msg.type === 'ping') {
          try {
            server.send(JSON.stringify({ type: 'pong', t: msg.t ?? null, serverNowMs: Date.now() }));
          } catch {}
          return;
        }
        if (msg.type === 'kick' && msg.memberId && (meta.isHost || meta.isCreator)) {
          let matchedTarget: { id: string; userId: string; name: string; isHost: boolean; isCreator: boolean } | null = null;
          for (const [, targetMeta] of this.sessions.entries()) {
            if (targetMeta.id === msg.memberId) {
              matchedTarget = targetMeta;
              break;
            }
          }
          if (!matchedTarget) return;
          if (matchedTarget.isCreator && !meta.isCreator) {
            try { server.send(JSON.stringify({ type: 'system', text: 'Нельзя кикнуть Создателя 👑' })); } catch {}
            return;
          }
          if (matchedTarget.isHost && !meta.isCreator) return;
          for (const [targetWs, targetMeta] of this.sessions.entries()) {
            const sameTarget = matchedTarget.userId
              ? targetMeta.userId === matchedTarget.userId
              : targetMeta.id === matchedTarget.id;
            if (!sameTarget || targetWs === server) continue;
            try { targetWs.send(JSON.stringify({ type: 'kicked', by: meta.name })); } catch {}
            this.sessions.delete(targetWs);
            try { targetWs.close(4001, 'Kicked'); } catch {}
          }
          const stillHasHost = Array.from(this.sessions.values()).some((s) => s.isHost);
          if (!stillHasHost && this.sessions.size > 0) {
            const next = this.sessions.values().next().value;
            if (next) next.isHost = true;
          }
          this.broadcast({ type: 'members', members: this.memberList() });
          return;
        }
        if (msg.type === 'chat') {
          const text = String(msg.text || '').trim().slice(0, 300);
          if (!text) return;
          const chatMsg = {
            id: crypto.randomUUID().slice(0, 8),
            name: meta.name,
            text,
            isHost: meta.isHost,
            ts: Date.now(),
          };
          this.chatHistory.push(chatMsg);
          if (this.chatHistory.length > 50) this.chatHistory.shift();
          this.broadcast({ type: 'chat', message: chatMsg });
          return;
        }
        if (msg.type === 'jam_voice_start' && meta.isCreator) {
          this.broadcast({ type: 'jam_voice_start', fromId: meta.id, name: meta.name }, server);
          return;
        }
        if (msg.type === 'jam_voice_stop' && meta.isCreator) {
          this.broadcast({ type: 'jam_voice_stop', fromId: meta.id }, server);
          return;
        }
        if (msg.type === 'jam_voice_signal' && msg.to && msg.data) {
          for (const [targetWs, targetMeta] of this.sessions.entries()) {
            if (targetMeta.id === msg.to && (meta.isCreator || targetMeta.isCreator)) {
              try {
                targetWs.send(JSON.stringify({ type: 'jam_voice_signal', from: meta.id, data: msg.data }));
              } catch {}
              return;
            }
          }
          return;
        }
        if (msg.type === 'jam_relay_request') {
          const trackKey = String((msg as { trackKey?: string }).trackKey || '');
          for (const [targetWs, targetMeta] of this.sessions.entries()) {
            if (targetMeta.isHost && targetWs !== server) {
              try {
                targetWs.send(JSON.stringify({ type: 'jam_relay_request', from: meta.id, trackKey }));
              } catch {}
            }
          }
          return;
        }
        if (msg.type === 'jam_relay_stop') {
          this.broadcast({ type: 'jam_relay_stop', from: meta.id }, server);
          return;
        }
        if (msg.type === 'jam_relay_signal' && msg.to && msg.data) {
          for (const [targetWs, targetMeta] of this.sessions.entries()) {
            if (targetMeta.id === msg.to) {
              try {
                targetWs.send(JSON.stringify({ type: 'jam_relay_signal', from: meta.id, data: msg.data }));
              } catch {}
              return;
            }
          }
          return;
        }
        const canControl = meta.isHost || this.roomState.allowGuestsControl;

        if (msg.type === 'jam_queue_add' && msg.track) {
          if (this.jamQueue.length < 100) {
            this.jamQueue.push(msg.track);
            this.broadcast({ type: 'jam_queue', queue: this.jamQueue });
          }
          return;
        }
        if (msg.type === 'jam_queue_remove' && typeof msg.index === 'number' && (canControl || meta.isCreator)) {
          if (msg.index >= 0 && msg.index < this.jamQueue.length) {
            this.jamQueue.splice(msg.index, 1);
            this.broadcast({ type: 'jam_queue', queue: this.jamQueue });
          }
          return;
        }
        if (msg.type === 'jam_queue_play' && typeof msg.index === 'number' && (canControl || meta.isCreator)) {
          if (msg.index >= 0 && msg.index < this.jamQueue.length) {
            const [tr] = this.jamQueue.splice(msg.index, 1);
            this.roomState.track = tr;
            this.roomState.isPlaying = true;
            this.roomState.positionSec = 0;
            this.roomState.updatedAtMs = Date.now();
            this.roomState.seq += 1;
            this.broadcast({ type: 'jam_queue', queue: this.jamQueue });
            this.broadcast({ type: 'state', ...this.roomState, serverNowMs: Date.now(), members: this.memberList() });
          }
          return;
        }
        if (msg.type === 'jam_queue_clear' && (meta.isHost || meta.isCreator)) {
          this.jamQueue = [];
          this.broadcast({ type: 'jam_queue', queue: this.jamQueue });
          return;
        }

        if (msg.type === 'jam_action' && canControl && (msg.action === 'next' || msg.action === 'prev')) {
          for (const [ws, m] of this.sessions.entries()) {
            if (m.isHost && ws !== server) {
              try {
                ws.send(JSON.stringify({ type: 'jam_action', action: msg.action, by: meta.name }));
              } catch {}
            }
          }
          return;
        }

        if (msg.type === 'set_guest_control' && meta.isHost) {
          this.roomState.allowGuestsControl = !!msg.allowGuestsControl;
          this.broadcast({
            type: 'guest_control',
            allowGuestsControl: this.roomState.allowGuestsControl,
            members: this.memberList(),
          });
        } else if (msg.type === 'sync_state' && canControl) {
          if (msg.track !== undefined) this.roomState.track = msg.track;
          if (msg.isPlaying !== undefined) this.roomState.isPlaying = msg.isPlaying;
          if (msg.positionSec !== undefined && typeof msg.positionSec === 'number') {
            this.roomState.positionSec = msg.positionSec;
          }
          this.roomState.updatedAtMs = Date.now();
          this.roomState.seq += 1;
          this.broadcast({ type: 'state', ...this.roomState, serverNowMs: Date.now(), members: this.memberList() }, server);
        }
      } catch {}
    });

    server.addEventListener('close', () => this.cleanupSession(server));
    server.addEventListener('error', () => this.cleanupSession(server));

    return new Response(null, { status: 101, webSocket: client });
  }

  private cleanupSession(ws: WebSocket) {
    const leaving = this.sessions.get(ws);
    if (!leaving) return;
    this.sessions.delete(ws);
    const stillHasHost = Array.from(this.sessions.values()).some((s) => s.isHost);
    if (!stillHasHost && this.sessions.size > 0) {
      if (leaving.userId && leaving.userId === this.originalHostUserId) {
        if (this.hostGraceTimer) clearTimeout(this.hostGraceTimer);
        this.hostGraceTimer = setTimeout(() => {
          this.hostGraceTimer = null;
          const hasHostNow = Array.from(this.sessions.values()).some((s) => s.isHost);
          if (!hasHostNow && this.sessions.size > 0) {
            const next = this.sessions.values().next().value;
            if (next) next.isHost = true;
            this.broadcast({ type: 'members', members: this.memberList() });
          }
        }, 20_000);
      } else {
        const next = this.sessions.values().next().value;
        if (next) next.isHost = true;
      }
    }
    this.broadcast({ type: 'members', members: this.memberList() });
  }

  private memberList() {
    const byKey = new Map<string, { id: string; name: string; isHost: boolean; isCreator: boolean }>();
    for (const s of this.sessions.values()) {
      const key = s.userId ? `u:${s.userId}` : `s:${s.id}`;
      const prev = byKey.get(key);
      if (!prev) {
        byKey.set(key, { id: s.id, name: s.name, isHost: s.isHost, isCreator: s.isCreator });
      } else {
        prev.name = s.name;
        if (s.isHost) prev.isHost = true;
        if (s.isCreator) prev.isCreator = true;
      }
    }
    return Array.from(byKey.values());
  }

  private broadcast(payload: unknown, exclude?: WebSocket) {
    const raw = JSON.stringify(payload);
    const dead: WebSocket[] = [];
    for (const ws of this.sessions.keys()) {
      if (ws === exclude) continue;
      try {
        ws.send(raw);
      } catch {
        dead.push(ws);
      }
    }
    for (const d of dead) {
      this.cleanupSession(d);
    }
  }

  private broadcastLive(payload: unknown, exclude?: WebSocket) {
    const raw = JSON.stringify(payload);
    for (const ws of this.liveSessions.keys()) {
      if (ws === exclude) continue;
      try { ws.send(raw); } catch {}
    }
  }
}
