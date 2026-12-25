/**
 * Self-hosted Bun server adapter for Volna Cloud (`../src/index.ts`).
 *
 * Runs the existing Cloudflare Workers codebase (HTTP API, D1 SQLite,
 * JamRoom / LiveHub / Voice Durable Objects with WebSockets, and 5-min Cron)
 * directly on a standard Linux VPS with zero npm dependencies.
 *
 * Usage:
 *   bun run server/index.ts
 */

import { Database } from 'bun:sqlite';
import { readFileSync, existsSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import type { ServerWebSocket } from 'bun';

// ---------------------------------------------------------------------------
// 1. WebSocketPair + Response(null, { status: 101, webSocket }) shim for Bun
// ---------------------------------------------------------------------------

type WsListener = (ev: { data?: string | ArrayBuffer; code?: number; reason?: string }) => void;

class ServerWsShim {
  readyState = 1; // OPEN
  private listeners = new Map<string, Set<WsListener>>();
  private realWs: ServerWebSocket<WsUpgradeData> | null = null;
  private pendingOut: Array<string | ArrayBuffer | Uint8Array> = [];
  private closed = false;

  accept(): void {
    // No-op: Bun accepts automatically in server.upgrade()
  }

  attach(ws: ServerWebSocket<WsUpgradeData>): void {
    this.realWs = ws;
    if (this.closed) {
      try { ws.close(); } catch {}
      return;
    }
    for (const msg of this.pendingOut) {
      try { ws.send(msg); } catch {}
    }
    this.pendingOut = [];
  }

  send(data: string | ArrayBuffer | Uint8Array): void {
    if (this.closed) return;
    if (this.realWs) {
      try { this.realWs.send(data); } catch {}
    } else {
      this.pendingOut.push(data);
    }
  }

  close(code?: number, reason?: string): void {
    if (this.closed) return;
    this.closed = true;
    this.readyState = 3;
    if (this.realWs) {
      try { this.realWs.close(code, reason); } catch {}
    }
  }

  addEventListener(type: string, fn: WsListener): void {
    let set = this.listeners.get(type);
    if (!set) {
      set = new Set();
      this.listeners.set(type, set);
    }
    set.add(fn);
  }

  removeEventListener(type: string, fn: WsListener): void {
    this.listeners.get(type)?.delete(fn);
  }

  _emit(type: string, ev: { data?: string | ArrayBuffer; code?: number; reason?: string }): void {
    const set = this.listeners.get(type);
    if (!set) return;
    for (const fn of Array.from(set)) {
      try { fn(ev); } catch {}
    }
  }
}

class ClientWsBridge {
  readonly server: ServerWsShim;
  constructor(server: ServerWsShim) {
    this.server = server;
  }
}

type WsUpgradeData =
  | {
      kind?: 'worker';
      bridge: ClientWsBridge;
    }
  | {
      kind: 'tcp-relay';
      host: string;
      port: number;
      tcp: import('bun').Socket<unknown> | null;
      pending: Uint8Array[];
    };

const RELAY_ALLOWED_SUFFIXES = [
  'spotify.com',
  'scdn.co',
  'spotifycdn.com',
  'spoti.fi',
  'spotify-everywhere.com',
  'recaptcha.net',
  'gstatic.com',
  'google.com',
  'googleapis.com',
  'apple.com',
  'facebook.com',
  'fbcdn.net',
  'soundcloud.com',
  'sndcdn.com',
];

function isAllowedRelayHost(host: string): boolean {
  if (!host || host.length > 253) return false;
  if (!/^[a-z0-9.-]+$/.test(host)) return false;
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(host)) return false;
  return RELAY_ALLOWED_SUFFIXES.some((s) => host === s || host.endsWith('.' + s));
}

class WebSocketPairShim {
  0: ClientWsBridge;
  1: ServerWsShim;
  constructor() {
    const server = new ServerWsShim();
    const client = new ClientWsBridge(server);
    this[0] = client;
    this[1] = server;
  }
}

// Patch global WebSocketPair and Response so `new Response(null, { status: 101, webSocket: client })` works
(globalThis as Record<string, unknown>).WebSocketPair = WebSocketPairShim;

const NativeResponse = globalThis.Response;
const WS_UPGRADE_SYMBOL = Symbol('volna.ws.upgrade');

class PatchedResponse extends NativeResponse {
  [WS_UPGRADE_SYMBOL]?: ClientWsBridge;

  constructor(body?: BodyInit | null, init?: ResponseInit & { webSocket?: ClientWsBridge }) {
    if (init && init.status === 101 && init.webSocket instanceof ClientWsBridge) {
      super(null, { status: 200 });
      this[WS_UPGRADE_SYMBOL] = init.webSocket;
    } else {
      super(body, init);
    }
  }
}
(globalThis as Record<string, unknown>).Response = PatchedResponse;

// ---------------------------------------------------------------------------
// 2. D1-compatible SQLite adapter (`bun:sqlite` with WAL)
// ---------------------------------------------------------------------------

function normalizeBindParam(v: unknown): string | number | bigint | Uint8Array | null {
  if (v === undefined || v === null) return null;
  if (typeof v === 'boolean') return v ? 1 : 0;
  if (typeof v === 'string' || typeof v === 'number' || typeof v === 'bigint') return v;
  if (v instanceof Uint8Array) return v;
  if (v instanceof ArrayBuffer) return new Uint8Array(v);
  return String(v);
}

class D1PreparedStatementShim {
  private db: Database;
  readonly sql: string;
  readonly params: Array<string | number | bigint | Uint8Array | null>;

  constructor(db: Database, sql: string, params: Array<string | number | bigint | Uint8Array | null> = []) {
    this.db = db;
    this.sql = sql;
    this.params = params;
  }

  bind(...values: unknown[]): D1PreparedStatementShim {
    return new D1PreparedStatementShim(this.db, this.sql, values.map(normalizeBindParam));
  }

  async first<T = Record<string, unknown>>(colName?: string): Promise<T | null> {
    const stmt = this.db.query(this.sql);
    const row = stmt.get(...this.params) as Record<string, unknown> | null;
    if (!row) return null;
    if (colName !== undefined) return (row[colName] as T) ?? null;
    return row as T;
  }

  async all<T = Record<string, unknown>>(): Promise<{ results: T[]; success: boolean; meta: Record<string, unknown> }> {
    const stmt = this.db.query(this.sql);
    const results = stmt.all(...this.params) as T[];
    return { results, success: true, meta: { changes: 0 } };
  }

  async run(): Promise<{ results: unknown[]; success: boolean; meta: { changes: number; last_row_id: number | bigint } }> {
    const stmt = this.db.query(this.sql);
    const res = stmt.run(...this.params);
    return {
      results: [],
      success: true,
      meta: {
        changes: res.changes,
        last_row_id: res.lastInsertRowid,
      },
    };
  }

  async raw<T = unknown[]>(): Promise<T[]> {
    const stmt = this.db.query(this.sql);
    return stmt.values(...this.params) as T[];
  }
}

class D1DatabaseShim {
  readonly sqlite: Database;

  constructor(dbPath: string) {
    const dir = dirname(dbPath);
    if (!existsSync(dir)) mkdirSync(dir, { recursive: true });
    this.sqlite = new Database(dbPath, { create: true });
    this.sqlite.exec('PRAGMA journal_mode = WAL;');
    this.sqlite.exec('PRAGMA synchronous = NORMAL;');
    this.sqlite.exec('PRAGMA busy_timeout = 5000;');
    this.sqlite.exec('PRAGMA foreign_keys = ON;');
  }

  prepare(sql: string): D1PreparedStatementShim {
    return new D1PreparedStatementShim(this.sqlite, sql);
  }

  async batch(statements: D1PreparedStatementShim[]): Promise<Array<{ results: unknown[]; success: boolean; meta: Record<string, unknown> }>> {
    const tx = this.sqlite.transaction((stmts: D1PreparedStatementShim[]) => {
      const out: Array<{ results: unknown[]; success: boolean; meta: Record<string, unknown> }> = [];
      for (const s of stmts) {
        const q = this.sqlite.query(s.sql);
        const trimmed = s.sql.trim().toUpperCase();
        if (trimmed.startsWith('SELECT') || trimmed.startsWith('PRAGMA') || trimmed.includes('RETURNING')) {
          const rows = q.all(...s.params);
          out.push({ results: rows, success: true, meta: { changes: 0 } });
        } else {
          const res = q.run(...s.params);
          out.push({ results: [], success: true, meta: { changes: res.changes, last_row_id: res.lastInsertRowid } });
        }
      }
      return out;
    });
    return tx(statements);
  }

  async exec(sql: string): Promise<{ count: number; duration: number }> {
    const t0 = Date.now();
    this.sqlite.exec(sql);
    return { count: 1, duration: Date.now() - t0 };
  }
}

// ---------------------------------------------------------------------------
// 3. Load worker + JamRoom after globals are patched
// ---------------------------------------------------------------------------

const { default: worker, JamRoom } = await import('../src/index.ts');

// Durable Object Namespace shim backed by in-memory JamRoom instances
const roomInstances = new Map<string, InstanceType<typeof JamRoom>>();

const jamRoomNamespace = {
  idFromName(name: string) {
    return { toString: () => name, name };
  },
  get(id: { toString(): string }) {
    const key = id.toString();
    let instance = roomInstances.get(key);
    if (!instance) {
      instance = new JamRoom();
      roomInstances.set(key, instance);
    }
    return {
      fetch(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
        const req = input instanceof Request ? input : new Request(input, init);
        return instance!.fetch(req);
      },
    };
  },
};

// ---------------------------------------------------------------------------
// 4. Initialize SQLite database & schema
// ---------------------------------------------------------------------------

const PORT = Number(process.env.PORT || '8787');
const HOST = process.env.HOST || '127.0.0.1';
const DB_PATH = resolve(process.env.DB_PATH || resolve(import.meta.dir, '../data/volna.sqlite'));
const SCHEMA_PATH = resolve(import.meta.dir, '../schema.sql');

const db = new D1DatabaseShim(DB_PATH);
if (existsSync(SCHEMA_PATH)) {
  const schemaSql = readFileSync(SCHEMA_PATH, 'utf8');
  db.sqlite.exec(schemaSql);
}

const env = {
  DB: db,
  JAM_ROOM: jamRoomNamespace,
  JWT_SECRET: process.env.JWT_SECRET || '',
  ADMIN_SECRET: process.env.ADMIN_SECRET || '',
  TELEGRAM_BOT_TOKEN: process.env.TELEGRAM_BOT_TOKEN || '',
  TELEGRAM_BOT_USERNAME: process.env.TELEGRAM_BOT_USERNAME || 'volna_connectbot',
  TELEGRAM_WEBHOOK_SECRET: process.env.TELEGRAM_WEBHOOK_SECRET || '',
  DISCORD_CLIENT_ID: process.env.DISCORD_CLIENT_ID || '1584795713475317862',
  DISCORD_CLIENT_SECRET: process.env.DISCORD_CLIENT_SECRET || '',
  TURN_USER: process.env.TURN_USER || '',
  TURN_PASS: process.env.TURN_PASS || '',
};

if (
  !env.JWT_SECRET ||
  env.JWT_SECRET === 'CHANGE_ME_IN_ENV' ||
  env.JWT_SECRET === 'replace_with_long_random_secret' ||
  env.JWT_SECRET.trim().length < 24
) {
  console.error('[volna-cloud] FATAL: JWT_SECRET must be configured in .env (min 24 chars).');
  process.exit(1);
}

const makeCtx = () => ({
  waitUntil(promise: Promise<unknown>) {
    promise.catch((err) => console.error('[waitUntil error]', err));
  },
  passThroughOnException() {},
});

// ---------------------------------------------------------------------------
// 5. Start Bun HTTP + WebSocket Server
// ---------------------------------------------------------------------------

const server = Bun.serve<WsUpgradeData>({
  hostname: HOST,
  port: PORT,
  async fetch(req, srv) {
    // Normalize client IP header only when behind our trusted local Caddy proxy
    const headers = new Headers(req.headers);
    const peerIp = srv.requestIP(req)?.address || '127.0.0.1';
    const isLocalProxy = peerIp === '127.0.0.1' || peerIp === '::1' || peerIp === '::ffff:127.0.0.1';
    if (isLocalProxy) {
      const xff = headers.get('X-Forwarded-For') || '';
      const hops = xff.split(',').map((s) => s.trim()).filter(Boolean);
      const clientIp = headers.get('X-Real-IP')?.trim() || (hops.length ? hops[hops.length - 1] : '') || peerIp;
      headers.set('CF-Connecting-IP', clientIp);
    } else {
      headers.set('CF-Connecting-IP', peerIp);
    }

    // Reconstruct request with normalized headers & HTTPS proto behind Caddy
    const parsedUrl = new URL(req.url);
    if (isLocalProxy) {
      const proto = headers.get('X-Forwarded-Proto')?.split(',')[0]?.trim().toLowerCase();
      if (proto === 'https' || proto === 'http') {
        parsedUrl.protocol = proto + ':';
      }
      const fwdHost = headers.get('X-Forwarded-Host')?.split(',')[0]?.trim();
      if (fwdHost) {
        parsedUrl.host = fwdHost;
      }
    }
    if (parsedUrl.pathname === '/relay/tcp') {
      if (headers.get('X-Volna-App') !== 'desktop') {
        return new NativeResponse('Forbidden', { status: 403 });
      }
      const host = (parsedUrl.searchParams.get('host') || '').trim().toLowerCase();
      const portNum = Number(parsedUrl.searchParams.get('port') || '443');
      if ((portNum !== 443 && portNum !== 80) || !isAllowedRelayHost(host)) {
        return new NativeResponse('Forbidden target', { status: 403 });
      }
      const upgraded = srv.upgrade(req, {
        data: { kind: 'tcp-relay', host, port: portNum, tcp: null, pending: [] },
      });
      if (upgraded) return undefined;
      return new NativeResponse('WebSocket upgrade failed', { status: 400 });
    }

    const hasBody = req.method !== 'GET' && req.method !== 'HEAD';
    const wrappedReq = new Request(parsedUrl.toString(), {
      method: req.method,
      headers,
      body: hasBody ? req.body : undefined,
    });

    const res = await worker.fetch(wrappedReq, env as never, makeCtx() as never);
    const upgradeBridge = (res as PatchedResponse)[WS_UPGRADE_SYMBOL];

    if (upgradeBridge) {
      const upgraded = srv.upgrade(req, { data: { kind: 'worker', bridge: upgradeBridge } });
      if (upgraded) return undefined;
      return new NativeResponse('WebSocket upgrade failed', { status: 400 });
    }

    return res;
  },
  websocket: {
    idleTimeout: 120,
    sendPings: true,
    maxPayloadLength: 1024 * 1024,
    open(ws) {
      if (ws.data.kind === 'tcp-relay') {
        const relay = ws.data;
        Bun.connect({
          hostname: relay.host,
          port: relay.port,
          socket: {
            open(sock) {
              relay.tcp = sock;
              for (const chunk of relay.pending) {
                try { sock.write(chunk); } catch {}
              }
              relay.pending = [];
            },
            data(_sock, data) {
              try { ws.sendBinary(data); } catch {}
            },
            close() {
              try { ws.close(); } catch {}
            },
            error() {
              try { ws.close(); } catch {}
            },
          },
        }).catch(() => {
          try { ws.close(); } catch {}
        });
        return;
      }
      ws.data.bridge.server.attach(ws);
    },
    message(ws, message) {
      if (ws.data.kind === 'tcp-relay') {
        const chunk =
          typeof message === 'string'
            ? new TextEncoder().encode(message)
            : message instanceof Uint8Array
              ? message
              : new Uint8Array(message);
        if (ws.data.tcp) {
          try { ws.data.tcp.write(chunk); } catch {}
        } else {
          ws.data.pending.push(chunk);
        }
        return;
      }
      const data = typeof message === 'string' ? message : new TextDecoder().decode(message);
      ws.data.bridge.server._emit('message', { data });
    },
    close(ws, code, reason) {
      if (ws.data.kind === 'tcp-relay') {
        try { ws.data.tcp?.end(); } catch {}
        ws.data.tcp = null;
        return;
      }
      ws.data.bridge.server._emit('close', { code, reason });
    },
    error(ws) {
      if (ws.data.kind === 'tcp-relay') {
        try { ws.data.tcp?.end(); } catch {}
        ws.data.tcp = null;
        return;
      }
      ws.data.bridge.server._emit('error', {});
    },
  },
});

console.log(`[volna-cloud] listening on http://${HOST}:${server.port} (DB: ${DB_PATH})`);

// ---------------------------------------------------------------------------
// 6. 5-minute Cron trigger (mirrors wrangler.toml `*/5 * * * *`)
// ---------------------------------------------------------------------------

if (typeof worker.scheduled === 'function') {
  setInterval(() => {
    worker.scheduled({} as never, env as never, makeCtx() as never).catch((err) => {
      console.error('[scheduled error]', err);
    });
  }, 5 * 60 * 1000);
}

// Graceful shutdown
for (const sig of ['SIGINT', 'SIGTERM'] as const) {
  process.on(sig, () => {
    console.log(`[volna-cloud] received ${sig}, shutting down...`);
    try { server.stop(); } catch {}
    try { db.sqlite.close(); } catch {}
    process.exit(0);
  });
}
