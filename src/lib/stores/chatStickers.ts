import type { Track } from './player.svelte';

export type TrackSource = Track['source'];

export interface ChatStickerDef {
  id: string;
  file: string;
  label: string;
}

export interface ChatRichTrack {
  id: string;
  source: TrackSource;
  title: string;
  artist: string;
  cover_url?: string;
  duration_ms: number;
}

export type ParsedChatMessage =
  | { kind: 'text'; text: string }
  | { kind: 'sticker'; sticker: ChatStickerDef }
  | { kind: 'track'; track: ChatRichTrack };

export const CHAT_STICKERS: ChatStickerDef[] = [
  { id: '01_ne_dovolna', file: '01_ne_dovolna.png', label: 'Не довольна' },
  { id: '02_chto', file: '02_chto.png', label: 'Что?' },
  { id: '03_zlitsya', file: '03_zlitsya.png', label: 'Злится' },
  { id: '04_fuh', file: '04_fuh.png', label: 'Фух' },
  { id: '05_stesnyaetsya', file: '05_stesnyaetsya.png', label: 'Стесняется' },
  { id: '06_skuchno', file: '06_skuchno.png', label: 'Скучно' },
  { id: '07_ne_nado', file: '07_ne_nado.png', label: 'Не надо' },
  { id: '08_skryvaet_litso', file: '08_skryvaet_litso.png', label: 'Скрывает лицо' },
  { id: '09_obnimaet_plyusha', file: '09_obnimaet_plyusha.png', label: 'Обнимает плюша' },
  { id: '10_molcha', file: '10_molcha.png', label: 'Молча' },
  { id: '11_pyot', file: '11_pyot.png', label: 'Пьёт' },
  { id: '12_ustala', file: '12_ustala.png', label: 'Устала' },
  { id: '13_tattoo_back', file: '13_tattoo_back.png', label: 'Тату' },
  { id: '14_ok', file: '14_ok.png', label: 'Ок' },
  { id: '15_shok', file: '15_shok.png', label: 'Шок' },
  { id: '16_spit', file: '16_spit.png', label: 'Спит' },
  { id: '17_rada', file: '17_rada.png', label: 'Рада' },
  { id: '18_zadumalas', file: '18_zadumalas.png', label: 'Задумалась' },
  { id: '19_ne_ponyatno', file: '19_ne_ponyatno.png', label: 'Не понятно' },
  { id: '20_peek', file: '20_peek.png', label: 'Выглядывает' },
];

export const CHAT_STICKER_MAP: Record<string, ChatStickerDef> = Object.fromEntries(
  CHAT_STICKERS.map((s) => [s.id, s])
);

const STICKER_PREFIX = '[[volna-sticker:';
const TRACK_PREFIX = '[[volna-track:';
const SUFFIX = ']]';
const ALLOWED_SOURCES = new Set<string>(['yandex', 'soundcloud', 'spotify', 'audius', 'youtube', 'vk']);

function sanitizeHttpUrl(raw: unknown): string | undefined {
  if (typeof raw !== 'string') return undefined;
  const trimmed = raw.trim();
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  return undefined;
}

export function encodeStickerMessage(stickerId: string): string | null {
  if (!(stickerId in CHAT_STICKER_MAP)) return null;
  return `${STICKER_PREFIX}${stickerId}${SUFFIX}`;
}

export function encodeTrackMessage(track: Track): string {
  const payload: ChatRichTrack = {
    id: String(track.id),
    source: track.source,
    title: String(track.title || 'Unknown').slice(0, 140),
    artist: track.artists.map((a) => a.name).filter(Boolean).join(', ').slice(0, 140) || 'Unknown',
    cover_url: sanitizeHttpUrl(track.cover_url),
    duration_ms: Number.isFinite(track.duration_ms) ? Math.max(0, Math.round(track.duration_ms)) : 0,
  };
  return `${TRACK_PREFIX}${JSON.stringify(payload)}${SUFFIX}`;
}

export function parseChatMessage(raw: string): ParsedChatMessage {
  const text = String(raw ?? '');
  if (text.startsWith(STICKER_PREFIX) && text.endsWith(SUFFIX)) {
    const id = text.slice(STICKER_PREFIX.length, -SUFFIX.length).trim();
    const sticker = CHAT_STICKER_MAP[id];
    if (sticker) return { kind: 'sticker', sticker };
  }
  if (text.startsWith(TRACK_PREFIX) && text.endsWith(SUFFIX)) {
    const body = text.slice(TRACK_PREFIX.length, -SUFFIX.length);
    try {
      const parsed = JSON.parse(body) as Partial<ChatRichTrack>;
      if (
        typeof parsed.id === 'string' &&
        parsed.id.trim().length > 0 &&
        typeof parsed.source === 'string' &&
        ALLOWED_SOURCES.has(parsed.source) &&
        typeof parsed.title === 'string'
      ) {
        return {
          kind: 'track',
          track: {
            id: parsed.id,
            source: parsed.source as TrackSource,
            title: parsed.title,
            artist: typeof parsed.artist === 'string' ? parsed.artist : 'Unknown',
            cover_url: sanitizeHttpUrl(parsed.cover_url),
            duration_ms: typeof parsed.duration_ms === 'number' && Number.isFinite(parsed.duration_ms)
              ? Math.max(0, parsed.duration_ms)
              : 0,
          },
        };
      }
    } catch {
      // Fallback to plain text if JSON is malformed
    }
  }
  return { kind: 'text', text };
}

export function previewChatMessage(raw: string): string {
  const parsed = parseChatMessage(raw);
  if (parsed.kind === 'sticker') return `Стикер · ${parsed.sticker.label}`;
  if (parsed.kind === 'track') return `🎵 ${parsed.track.title} — ${parsed.track.artist}`;
  return parsed.text;
}
