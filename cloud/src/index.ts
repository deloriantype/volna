export interface Env {
  DB: D1Database;
  JAM_ROOM: DurableObjectNamespace;
  JWT_SECRET: string;
  TELEGRAM_BOT_TOKEN?: string;
  TELEGRAM_BOT_USERNAME?: string;
  TELEGRAM_WEBHOOK_SECRET?: string;
  DISCORD_CLIENT_ID?: string;
  DISCORD_CLIENT_SECRET?: string;
}

interface UserRow {
  id: string;
  username: string;
  avatar_url: string;
  email: string | null;
  password_hash: string | null;
  discord_id: string | null;
  telegram_id: string | null;
  equipped_badges: string;
  achievements_json: string;
  liked_tracks_json?: string;
  liked_public?: number;
  created_at: number;
}

const CORS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, PUT, PATCH, DELETE, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type, Authorization',
};

function json(data: unknown, status = 200): Response {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json; charset=utf-8', ...CORS },
  });
}

function html(body: string, status = 200): Response {
  return new Response(body, {
    status,
    headers: { 'Content-Type': 'text/html; charset=utf-8', ...CORS },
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

function publicUser(u: UserRow) {
  let badges: string[] = [];
  let achievements: Record<string, unknown> = {};
  try { badges = JSON.parse(u.equipped_badges || '[]'); } catch {}
  try { achievements = JSON.parse(u.achievements_json || '{}'); } catch {}
  return {
    id: u.id,
    username: u.username,
    avatar_url: u.avatar_url || '',
    equipped_badges: badges,
    achievements,
    has_discord: !!u.discord_id,
    has_telegram: !!u.telegram_id,
    has_email: !!u.email,
    liked_public: (u.liked_public ?? 1) !== 0,
  };
}

function summarizeUser(u: UserRow) {
  let badges: string[] = [];
  let likedCount = 0;
  try { badges = JSON.parse(u.equipped_badges || '[]'); } catch {}
  try {
    const arr = JSON.parse(u.liked_tracks_json || '[]');
    if (Array.isArray(arr)) likedCount = arr.length;
  } catch {}
  return {
    id: u.id,
    username: u.username,
    avatar_url: u.avatar_url || '',
    equipped_badges: badges,
    liked_count: likedCount,
  };
}

function sanitizeAvatarUrl(raw: unknown): string | null {
  if (typeof raw !== 'string') return null;
  const s = raw.trim();
  if (s === '') return '';
  if (s.startsWith('https://') && s.length <= 500) return s;
  if (/^data:image\/(png|jpeg|jpg|webp);base64,[A-Za-z0-9+/=]+$/i.test(s) && s.length <= 140_000) {
    return s;
  }
  return null;
}

async function requireUser(req: Request, env: Env): Promise<UserRow | null> {
  const auth = req.headers.get('Authorization') || '';
  const tok = auth.startsWith('Bearer ') ? auth.slice(7).trim() : '';
  if (!tok) return null;
  const uid = await verifyJwt(tok, env.JWT_SECRET);
  if (!uid) return null;
  return (await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(uid).first<UserRow>()) ?? null;
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    if (req.method === 'OPTIONS') return new Response(null, { status: 204, headers: CORS });

    const url = new URL(req.url);
    const path = url.pathname;
    const now = Math.floor(Date.now() / 1000);

    try {
      if (path === '/health') return json({ ok: true, service: 'volna-cloud' });

      // ── Email Auth ──
      if (path === '/auth/email/register' && req.method === 'POST') {
        const body = (await req.json()) as { email?: string; password?: string; username?: string };
        const email = (body.email || '').trim().toLowerCase();
        const password = body.password || '';
        const username = (body.username || email.split('@')[0] || 'Слушатель').trim().slice(0, 32);
        if (!email.includes('@') || password.length < 6 || password.length > 128) {
          return json({ error: 'Нужен корректный email и пароль от 6 до 128 символов' }, 400);
        }
        const exists = await env.DB.prepare('SELECT id FROM users WHERE email = ?').bind(email).first();
        if (exists) return json({ error: 'Этот email уже зарегистрирован' }, 409);

        const id = crypto.randomUUID();
        const pwHash = await hashPassword(password);
        await env.DB.prepare(
          'INSERT INTO users (id, username, email, password_hash, created_at) VALUES (?, ?, ?, ?, ?)'
        ).bind(id, username, email, pwHash, now).run();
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
        const nonce = crypto.randomUUID().replace(/-/g, '').slice(0, 20);
        await env.DB.prepare(
          'INSERT INTO auth_nonces (nonce, provider, expires_at) VALUES (?, ?, ?)'
        ).bind(nonce, 'telegram', now + 600).run();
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
          };
        };
        const msg = update.message;
        const text = (msg?.text || '').trim();
        if (msg && msg.from && text.startsWith('/start login_')) {
          const nonce = text.slice('/start login_'.length).trim();
          const row = await env.DB.prepare(
            'SELECT nonce FROM auth_nonces WHERE nonce = ? AND provider = ? AND expires_at > ? AND token IS NULL'
          ).bind(nonce, 'telegram', now).first();
          if (row) {
            const tgId = String(msg.from.id);
            const uname = (msg.from.username || msg.from.first_name || `tg_${tgId}`).slice(0, 32);
            let user = await env.DB.prepare('SELECT * FROM users WHERE telegram_id = ?').bind(tgId).first<UserRow>();
            if (!user) {
              const id = crypto.randomUUID();
              await env.DB.prepare(
                'INSERT INTO users (id, username, telegram_id, created_at) VALUES (?, ?, ?, ?)'
              ).bind(id, uname, tgId, now).run();
              user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(id).first<UserRow>();
            }
            if (user) {
              const token = await signJwt(user.id, env.JWT_SECRET);
              await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
                .bind(token, user.id, nonce).run();
              if (env.TELEGRAM_BOT_TOKEN) {
                await fetch(`https://api.telegram.org/bot${env.TELEGRAM_BOT_TOKEN}/sendMessage`, {
                  method: 'POST',
                  headers: { 'Content-Type': 'application/json' },
                  body: JSON.stringify({
                    chat_id: msg.chat.id,
                    text: `Вход в Volna подтверждён для @${uname}! Можно вернуться в приложение.`,
                  }),
                }).catch(() => {});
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
        await env.DB.prepare(
          'INSERT OR IGNORE INTO auth_nonces (nonce, provider, expires_at) VALUES (?, ?, ?)'
        ).bind(nonce, 'discord', now + 600).run();
        const cid = env.DISCORD_CLIENT_ID || '';
        const redirectUri = `${url.origin}/auth/discord/callback`;
        const authUrl = `https://discord.com/api/oauth2/authorize?client_id=${encodeURIComponent(cid)}&redirect_uri=${encodeURIComponent(redirectUri)}&response_type=code&scope=identify&state=${encodeURIComponent(nonce)}`;
        return Response.redirect(authUrl, 302);
      }

      if (path === '/auth/discord/callback' && req.method === 'GET') {
        const code = url.searchParams.get('code') || '';
        const nonce = url.searchParams.get('state') || '';
        if (!code || !nonce || !env.DISCORD_CLIENT_SECRET || !env.DISCORD_CLIENT_ID) {
          return html('<h2>Ошибка авторизации Discord</h2>', 400);
        }
        const pendingNonce = await env.DB.prepare(
          'SELECT nonce FROM auth_nonces WHERE nonce = ? AND provider = ? AND expires_at > ? AND token IS NULL'
        ).bind(nonce, 'discord', now).first();
        if (!pendingNonce) {
          return html('<h2>Сессия входа устарела или уже использована</h2>', 400);
        }
        const tokRes = await fetch('https://discord.com/api/oauth2/token', {
          method: 'POST',
          headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
          body: new URLSearchParams({
            client_id: env.DISCORD_CLIENT_ID,
            client_secret: env.DISCORD_CLIENT_SECRET,
            grant_type: 'authorization_code',
            code,
            redirect_uri: `${url.origin}/auth/discord/callback`,
          }),
        });
        const tokJson = (await tokRes.json()) as { access_token?: string };
        if (!tokJson.access_token) return html('<h2>Не удалось получить токен Discord</h2>', 400);

        const meRes = await fetch('https://discord.com/api/users/@me', {
          headers: { Authorization: `Bearer ${tokJson.access_token}` },
        });
        const me = (await meRes.json()) as { id?: string; username?: string; global_name?: string; avatar?: string };
        if (!me.id) return html('<h2>Не удалось прочитать профиль Discord</h2>', 400);

        const av = me.avatar ? `https://cdn.discordapp.com/avatars/${me.id}/${me.avatar}.png` : '';
        const uname = (me.global_name || me.username || 'Discord User').slice(0, 32);
        let user = await env.DB.prepare('SELECT * FROM users WHERE discord_id = ?').bind(me.id).first<UserRow>();
        if (!user) {
          const id = crypto.randomUUID();
          await env.DB.prepare(
            'INSERT INTO users (id, username, avatar_url, discord_id, created_at) VALUES (?, ?, ?, ?, ?)'
          ).bind(id, uname, av, me.id, now).run();
          user = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(id).first<UserRow>();
        }
        if (user) {
          const token = await signJwt(user.id, env.JWT_SECRET);
          await env.DB.prepare('UPDATE auth_nonces SET token = ?, user_id = ? WHERE nonce = ?')
            .bind(token, user.id, nonce).run();
        }
        return html(
          '<!doctype html><html><body style="background:#0d1018;color:#fff;font-family:sans-serif;display:grid;place-items:center;height:100vh"><div><h2>Вход в Volna выполнен!</h2><p>Эту вкладку можно закрыть и вернуться в приложение.</p></div></body></html>'
        );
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
        await env.DB.prepare('DELETE FROM auth_nonces WHERE nonce = ?').bind(nonce).run().catch(() => {});
        return json({ status: 'done', token: row.token, user: user ? publicUser(user) : null });
      }

      // ── Profile & Achievements Sync ──
      if (path === '/me' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        return json({ user: publicUser(user) });
      }

      if (path === '/me' && req.method === 'PATCH') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json()) as {
          username?: string;
          avatar_url?: string;
          liked_public?: boolean;
          equipped_badges?: unknown[];
          achievements?: Record<string, unknown>;
        };
        const nextName =
          typeof body.username === 'string' && body.username.trim().length > 0
            ? body.username.trim().slice(0, 32)
            : user.username;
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
        let nextAch = user.achievements_json;
        if (body.achievements && typeof body.achievements === 'object' && !Array.isArray(body.achievements)) {
          const serialized = JSON.stringify(body.achievements);
          if (serialized.length > 32768) {
            return json({ error: 'Achievements payload too large' }, 400);
          }
          nextAch = serialized;
        }
        await env.DB.prepare(
          'UPDATE users SET username = ?, avatar_url = ?, liked_public = ?, equipped_badges = ?, achievements_json = ? WHERE id = ?'
        ).bind(nextName, nextAvatar, nextLikedPublic, nextBadges, nextAch, user.id).run();
        if (nextName !== user.username) {
          await env.DB.prepare('UPDATE community_playlists SET author_name = ? WHERE author_id = ?')
            .bind(nextName, user.id).run().catch(() => {});
        }
        const updated = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(user.id).first<UserRow>();
        return json({ user: updated ? publicUser(updated) : null });
      }

      if (path === '/me/liked' && req.method === 'PUT') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const body = (await req.json()) as { tracks?: unknown[] };
        const tracks = Array.isArray(body.tracks) ? body.tracks.slice(0, 300) : [];
        const serialized = JSON.stringify(tracks);
        if (serialized.length > 350_000) {
          return json({ error: 'Список лайков слишком большой' }, 400);
        }
        await env.DB.prepare('UPDATE users SET liked_tracks_json = ? WHERE id = ?')
          .bind(serialized, user.id).run();
        return json({ ok: true, count: tracks.length });
      }

      // ── Users Search, Public Profiles & Friends ──
      if (path === '/users/search' && req.method === 'GET') {
        const q = (url.searchParams.get('q') || '').trim().toLowerCase();
        const rows = q
          ? (await env.DB.prepare(
              'SELECT * FROM users WHERE LOWER(username) LIKE ? ORDER BY created_at DESC LIMIT 25'
            ).bind(`%${q}%`).all<UserRow>()).results
          : (await env.DB.prepare(
              'SELECT * FROM users ORDER BY created_at DESC LIMIT 20'
            ).all<UserRow>()).results;
        return json({ users: rows.map(summarizeUser) });
      }

      const userProfileMatch = path.match(/^\/users\/([a-zA-Z0-9_-]+)$/);
      if (userProfileMatch && req.method === 'GET') {
        const targetId = userProfileMatch[1];
        const target = await env.DB.prepare('SELECT * FROM users WHERE id = ?').bind(targetId).first<UserRow>();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        const viewer = await requireUser(req, env);
        let isFriend = false;
        if (viewer && viewer.id !== target.id) {
          const fr = await env.DB.prepare(
            'SELECT 1 FROM friendships WHERE user_id = ? AND friend_id = ?'
          ).bind(viewer.id, target.id).first();
          isFriend = !!fr;
        }
        const playlists = (await env.DB.prepare(
          'SELECT id, author_id, author_name, author_badges, title, description, cover_url, tags_json, track_count, likes_count, plays_count, created_at FROM community_playlists WHERE author_id = ? ORDER BY created_at DESC LIMIT 30'
        ).bind(target.id).all<Record<string, unknown>>()).results;

        const likedPublic = (target.liked_public ?? 1) !== 0;
        let likedTracks: unknown[] = [];
        if (likedPublic || viewer?.id === target.id) {
          try {
            const parsed = JSON.parse(target.liked_tracks_json || '[]');
            if (Array.isArray(parsed)) likedTracks = parsed;
          } catch {}
        }
        let badges: string[] = [];
        try { badges = JSON.parse(target.equipped_badges || '[]'); } catch {}
        let achCount = 0;
        try {
          const rawAch = JSON.parse(target.achievements_json || '{}') as Record<string, unknown>;
          const unl = rawAch.v === 2 && rawAch.unlocked && typeof rawAch.unlocked === 'object'
            ? (rawAch.unlocked as Record<string, unknown>)
            : rawAch;
          achCount = Object.keys(unl).length;
        } catch {}

        return json({
          user: {
            id: target.id,
            username: target.username,
            avatar_url: target.avatar_url || '',
            equipped_badges: badges,
            achievements_count: achCount,
            liked_public: likedPublic,
          },
          playlists,
          liked_tracks: likedTracks,
          is_friend: isFriend,
        });
      }

      if (path === '/friends' && req.method === 'GET') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const rows = (await env.DB.prepare(
          'SELECT u.* FROM friendships f JOIN users u ON u.id = f.friend_id WHERE f.user_id = ? ORDER BY f.created_at DESC LIMIT 100'
        ).bind(user.id).all<UserRow>()).results;
        return json({ friends: rows.map(summarizeUser) });
      }

      const friendMatch = path.match(/^\/friends\/([a-zA-Z0-9_-]+)$/);
      if (friendMatch && req.method === 'POST') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        const fid = friendMatch[1];
        if (fid === user.id) return json({ error: 'Нельзя добавить себя в друзья' }, 400);
        const target = await env.DB.prepare('SELECT id FROM users WHERE id = ?').bind(fid).first();
        if (!target) return json({ error: 'Пользователь не найден' }, 404);
        await env.DB.prepare(
          'INSERT OR IGNORE INTO friendships (user_id, friend_id, created_at) VALUES (?, ?, ?)'
        ).bind(user.id, fid, now).run();
        return json({ ok: true });
      }
      if (friendMatch && req.method === 'DELETE') {
        const user = await requireUser(req, env);
        if (!user) return json({ error: 'Unauthorized' }, 401);
        await env.DB.prepare('DELETE FROM friendships WHERE user_id = ? AND friend_id = ?')
          .bind(user.id, friendMatch[1]).run();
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
        const coverUrl = rawCover === '' || (rawCover.startsWith('https://') && rawCover.length <= 500) ? rawCover : '';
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
        const stub = env.JAM_ROOM.get(env.JAM_ROOM.idFromName(code));
        return stub.fetch(req);
      }

      return json({ error: 'Not Found' }, 404);
    } catch (err) {
      console.error(err);
      return json({ error: 'Internal Server Error' }, 500);
    }
  },
};

export class JamRoom {
  private sessions = new Map<WebSocket, { name: string; isHost: boolean }>();
  private roomState: {
    track: unknown | null;
    isPlaying: boolean;
    positionSec: number;
    updatedAtMs: number;
    allowGuestsControl: boolean;
  } = {
    track: null,
    isPlaying: false,
    positionSec: 0,
    updatedAtMs: Date.now(),
    allowGuestsControl: false,
  };

  async fetch(req: Request): Promise<Response> {
    if (req.headers.get('Upgrade') !== 'websocket') {
      return new Response('Expected WebSocket', { status: 426 });
    }
    if (this.sessions.size >= 50) {
      return new Response('Room full', { status: 429 });
    }
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    server.accept();

    const url = new URL(req.url);
    const name = (url.searchParams.get('name') || 'Слушатель').trim().slice(0, 28) || 'Слушатель';
    const isHost = this.sessions.size === 0;
    this.sessions.set(server, { name, isHost });

    server.send(JSON.stringify({ type: 'state', ...this.roomState, members: this.memberList() }));
    this.broadcast({ type: 'members', members: this.memberList() });

    server.addEventListener('message', (ev) => {
      try {
        const rawData = String(ev.data);
        if (rawData.length > 16384) return;
        const msg = JSON.parse(rawData) as {
          type: string;
          track?: unknown;
          isPlaying?: boolean;
          positionSec?: number;
          allowGuestsControl?: boolean;
        };
        const meta = this.sessions.get(server);
        if (!meta) return;
        const canControl = meta.isHost || this.roomState.allowGuestsControl;

        if (msg.type === 'set_guest_control' && meta.isHost) {
          this.roomState.allowGuestsControl = !!msg.allowGuestsControl;
          this.broadcast({ type: 'state', ...this.roomState, members: this.memberList() });
        } else if (msg.type === 'sync_state' && canControl) {
          if (msg.track !== undefined) this.roomState.track = msg.track;
          if (msg.isPlaying !== undefined) this.roomState.isPlaying = msg.isPlaying;
          if (msg.positionSec !== undefined && typeof msg.positionSec === 'number') {
            this.roomState.positionSec = msg.positionSec;
          }
          this.roomState.updatedAtMs = Date.now();
          this.broadcast({ type: 'state', ...this.roomState, members: this.memberList() }, server);
        }
      } catch {}
    });

    server.addEventListener('close', () => {
      const leaving = this.sessions.get(server);
      this.sessions.delete(server);
      if (leaving?.isHost && this.sessions.size > 0) {
        const next = this.sessions.values().next().value;
        if (next) next.isHost = true;
      }
      this.broadcast({ type: 'members', members: this.memberList() });
    });

    return new Response(null, { status: 101, webSocket: client });
  }

  private memberList() {
    return Array.from(this.sessions.values()).map((s) => ({ name: s.name, isHost: s.isHost }));
  }

  private broadcast(payload: unknown, exclude?: WebSocket) {
    const raw = JSON.stringify(payload);
    for (const ws of this.sessions.keys()) {
      if (ws === exclude) continue;
      try { ws.send(raw); } catch {}
    }
  }
}
