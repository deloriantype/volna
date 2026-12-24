CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  username TEXT NOT NULL,
  avatar_url TEXT DEFAULT '',
  gender TEXT DEFAULT '',
  email TEXT UNIQUE,
  password_hash TEXT,
  discord_id TEXT UNIQUE,
  telegram_id TEXT UNIQUE,
  tg_username TEXT DEFAULT '',
  equipped_badges TEXT DEFAULT '[]',
  custom_badges_json TEXT DEFAULT '[]',
  hidden_badges_json TEXT DEFAULT '[]',
  achievements_json TEXT DEFAULT '{}',
  liked_tracks_json TEXT DEFAULT '[]',
  liked_count INTEGER DEFAULT 0,
  liked_public INTEGER DEFAULT 1,
  today_seconds INTEGER DEFAULT 0,
  total_seconds INTEGER DEFAULT 0,
  stats_override_at INTEGER DEFAULT 0,
  is_support INTEGER DEFAULT 0,
  mod_token TEXT DEFAULT '',
  banned INTEGER DEFAULT 0,
  ban_reason TEXT DEFAULT '',
  troll_cmd_json TEXT DEFAULT '',
  ach_reset_at INTEGER DEFAULT 0,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS auth_nonces (
  nonce TEXT PRIMARY KEY,
  provider TEXT NOT NULL,
  token TEXT,
  user_id TEXT,
  link_user_id TEXT DEFAULT NULL,
  expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS community_playlists (
  id TEXT PRIMARY KEY,
  author_id TEXT NOT NULL,
  author_name TEXT NOT NULL,
  author_badges TEXT DEFAULT '[]',
  title TEXT NOT NULL,
  description TEXT DEFAULT '',
  cover_url TEXT DEFAULT '',
  tags_json TEXT DEFAULT '[]',
  tracks_json TEXT NOT NULL,
  track_count INTEGER NOT NULL DEFAULT 0,
  likes_count INTEGER NOT NULL DEFAULT 0,
  plays_count INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pl_created ON community_playlists(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_pl_likes ON community_playlists(likes_count DESC);

CREATE TABLE IF NOT EXISTS playlist_likes (
  playlist_id TEXT NOT NULL,
  user_id TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (playlist_id, user_id)
);

CREATE TABLE IF NOT EXISTS friendships (
  user_id TEXT NOT NULL,
  friend_id TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'accepted',
  created_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, friend_id)
);

CREATE TABLE IF NOT EXISTS custom_badges (
  id TEXT PRIMARY KEY,
  label TEXT NOT NULL,
  icon TEXT NOT NULL DEFAULT '⭐',
  color TEXT NOT NULL DEFAULT '#a855f7',
  description TEXT DEFAULT '',
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS user_liked_chunks (
  user_id TEXT NOT NULL,
  chunk_idx INTEGER NOT NULL,
  tracks_json TEXT NOT NULL,
  PRIMARY KEY (user_id, chunk_idx)
);

CREATE TABLE IF NOT EXISTS bug_reports (
  id TEXT PRIMARY KEY,
  user_id TEXT DEFAULT '',
  username TEXT DEFAULT '',
  category TEXT NOT NULL,
  message TEXT NOT NULL,
  contact TEXT DEFAULT '',
  meta_json TEXT DEFAULT '{}',
  status TEXT NOT NULL DEFAULT 'open',
  updated_at INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ticket_messages (
  id TEXT PRIMARY KEY,
  ticket_id TEXT NOT NULL,
  sender_role TEXT NOT NULL,
  sender_name TEXT NOT NULL,
  text TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ticket_msgs ON ticket_messages(ticket_id, created_at ASC);

CREATE TABLE IF NOT EXISTS tg_ticket_links (
  chat_id TEXT NOT NULL,
  message_id INTEGER NOT NULL,
  ticket_id TEXT NOT NULL,
  PRIMARY KEY (chat_id, message_id)
);

CREATE TABLE IF NOT EXISTS pending_invites (
  ip_hash TEXT PRIMARY KEY,
  inviter_id TEXT NOT NULL,
  expires_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS app_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS direct_messages (
  id TEXT PRIMARY KEY,
  from_id TEXT NOT NULL,
  to_id TEXT NOT NULL,
  text TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dm_pair ON direct_messages(from_id, to_id, created_at);
CREATE INDEX IF NOT EXISTS idx_dm_to ON direct_messages(to_id, created_at);

CREATE TABLE IF NOT EXISTS user_presence (
  user_id TEXT PRIMARY KEY,
  username TEXT NOT NULL,
  client_type TEXT NOT NULL DEFAULT 'desktop',
  last_seen_at INTEGER NOT NULL,
  now_playing_json TEXT DEFAULT '',
  pending_cmd_json TEXT DEFAULT ''
);
