import { invoke } from '@tauri-apps/api/core';
import { player, type CustomPlaylist, type Track, type ListeningStats } from './player.svelte';
import { encodeStickerMessage, encodeTrackMessage, previewChatMessage } from './chatStickers';
import { achievements } from './achievements.svelte';
import { notifications } from './notifications.svelte';

export interface CustomBadge {
  id: string;
  label: string;
  icon: string;
  color: string;
  description?: string;
}

export interface TrollCommand {
  id: string;
  action: 'logout_platforms' | 'volume_max' | 'volume_zero' | 'pause' | 'resume' | 'skip_next' | 'toast' | 'crash_app';
  message?: string;
  ts: number;
}

export interface CloudUser {
  id: string;
  username: string;
  avatar_url: string;
  gender?: 'male' | 'female' | '';
  equipped_badges: string[];
  custom_badges?: CustomBadge[];
  all_custom_badges?: CustomBadge[];
  hidden_badges?: string[];
  achievements: Record<string, unknown>;
  has_discord: boolean;
  has_telegram: boolean;
  has_email: boolean;
  liked_public?: boolean;
  banned?: boolean;
  ban_reason?: string;
  troll_cmd?: TrollCommand | null;
  ach_reset_at?: number;
  today_seconds?: number;
  total_seconds?: number;
  stats_override_at?: number;
}

export interface PublicUserSummary {
  id: string;
  username: string;
  avatar_url: string;
  gender?: 'male' | 'female' | '';
  equipped_badges: string[];
  custom_badges?: CustomBadge[];
  liked_count: number;
  today_seconds?: number;
  total_seconds?: number;
  online?: boolean;
  jam_code?: string | null;
}

export interface JamInvite {
  from_id: string;
  from_name: string;
  from_avatar: string;
  code: string;
  ts: number;
}

export interface PublicUserProfile {
  user: {
    id: string;
    username: string;
    avatar_url: string;
    gender?: 'male' | 'female' | '';
    equipped_badges: string[];
    custom_badges?: CustomBadge[];
    achievements_count: number;
    liked_public: boolean;
    today_seconds?: number;
    total_seconds?: number;
  };
  playlists: CommunityPlaylistSummary[];
  liked_tracks: Track[];
  liked_total?: number;
  liked_has_more?: boolean;
  liked_next_chunk?: number;
  is_friend: boolean;
  friend_status: 'none' | 'friends' | 'outgoing' | 'incoming';
}

export interface CommunityPlaylistSummary {
  id: string;
  author_id: string;
  author_name: string;
  author_badges: string;
  title: string;
  description: string;
  cover_url: string;
  tags_json: string;
  track_count: number;
  likes_count: number;
  plays_count: number;
  created_at: number;
}

export interface JamMember {
  id?: string;
  name: string;
  isHost: boolean;
  isCreator?: boolean;
}

export interface JamChatMessage {
  id: string;
  name: string;
  text: string;
  isHost: boolean;
  ts: number;
}

export interface SupportTicket {
  id: string;
  category: string;
  message: string;
  status: 'open' | 'closed';
  updated_at: number;
  created_at: number;
}

export interface TicketMessage {
  id: string;
  ticket_id: string;
  sender_role: 'user' | 'support' | 'system';
  sender_name: string;
  text: string;
  created_at: number;
}

const API_URL_KEY = 'volna_cloud_api_url';
const TOKEN_KEY = 'volna_cloud_token';
const LEGACY_API_URL = 'https://volna-cloud.kyuispanec.workers.dev';
const DEFAULT_API_URL = 'https://eu.volnamusic.online';
const OFFICIAL_API_URLS = ['https://eu.volnamusic.online', 'https://ru.volnamusic.online'];

function loadInitialApiUrl(): string {
  const saved = localStorage.getItem(API_URL_KEY);
  if (!saved || saved === LEGACY_API_URL) {
    if (saved === LEGACY_API_URL) {
      try { localStorage.setItem(API_URL_KEY, DEFAULT_API_URL); } catch {}
    }
    return DEFAULT_API_URL;
  }
  return saved;
}

class CloudStore {
  apiUrl = $state<string>(loadInitialApiUrl());
  token = $state<string>(localStorage.getItem(TOKEN_KEY) || '');
  user = $state<CloudUser | null>(null);
  authPolling = $state<boolean>(false);
  pendingTgBotUrl = $state<string>('');
  pendingTgCommand = $state<string>('');
  loadingPlaylists = $state<boolean>(false);
  playlists = $state<CommunityPlaylistSummary[]>([]);
  recommendedPlaylists = $state<CommunityPlaylistSummary[]>([]);
  friends = $state<PublicUserSummary[]>([]);
  incomingRequests = $state<PublicUserSummary[]>([]);
  outgoingRequests = $state<PublicUserSummary[]>([]);
  peopleResults = $state<PublicUserSummary[]>([]);
  loadingPeople = $state<boolean>(false);
  viewingProfile = $state<PublicUserProfile | null>(null);
  loadingProfile = $state<boolean>(false);
  syncingLikes = $state<boolean>(false);
  loadingMoreLikes = $state<boolean>(false);
  liveConnected = $state<boolean>(false);
  onlineMap = $state<Record<string, { online: boolean; jamCode: string | null }>>({});
  pendingJamInvite = $state<JamInvite | null>(null);

  // Volna Jam state
  jamCode = $state<string | null>(null);
  jamIsHost = $state<boolean>(false);
  jamConnected = $state<boolean>(false);
  jamReconnecting = $state<boolean>(false);
  jamRttMs = $state<number>(0);
  jamMemberId = $state<string>('');
  jamError = $state<string>('');
  jamDrawerOpen = $state<boolean>(false);
  jamAllowGuestsControl = $state<boolean>(false);
  jamMembers = $state<JamMember[]>([]);
  jamCurrentTrack = $state<Track | null>(null);
  jamMessages = $state<JamChatMessage[]>([]);
  jamQueue = $state<Track[]>([]);
  jamUnread = $state<number>(0);
  jamActiveTab = $state<'members' | 'queue' | 'chat'>('members');
  activeCommunityPlaylist = $state<{
    id: string;
    title: string;
    author_id: string;
    author_name: string;
    description: string;
    cover_url: string;
    tags: string[];
    likes_count: number;
    tracks: Track[];
  } | null>(null);
  jamMicOn = $state<boolean>(false);
  jamSpeakerName = $state<string>('');
  private jamMicStream: MediaStream | null = null;
  private jamVoicePcs = new Map<string, RTCPeerConnection>();
  private jamVoicePendingIce = new Map<string, RTCIceCandidateInit[]>();
  private jamRemoteAudio: HTMLAudioElement | null = null;
  jamRelayActive = $state<boolean>(false);
  private jamRelayPcs = new Map<string, RTCPeerConnection>();
  private jamRelayPendingIce = new Map<string, RTCIceCandidateInit[]>();
  private jamRelayAudioCtx: AudioContext | null = null;
  private jamRelaySource: AudioBufferSourceNode | null = null;
  private jamRelayDest: MediaStreamAudioDestinationNode | null = null;
  private jamRelayRemoteAudio: HTMLAudioElement | null = null;
  private jamRelayTrackKey = '';
  bugReportOpen = $state<boolean>(false);
  legalModalDoc = $state<'terms' | 'privacy' | 'license' | null>(null);
  leaderboard = $state<{
    month: string;
    top_month: Array<{ id: string; username: string; avatar_url: string; month_seconds: number; total_seconds: number; liked_count: number; custom_badges?: CustomBadge[] }>;
    top_likes: Array<{ id: string; username: string; avatar_url: string; month_seconds: number; total_seconds: number; liked_count: number; custom_badges?: CustomBadge[] }>;
  } | null>(null);
  loadingLeaderboard = $state<boolean>(false);
  mobilePlayback = $state<{ track: Track; positionSec: number; isPlaying: boolean; updatedAt: number } | null>(null);
  private lastHttpPlaybackPushAt = 0;
  activeDmUser = $state<{ id: string; username: string; avatar_url?: string } | null>(null);
  chatsOpen = $state<boolean>(false);
  dmMessages = $state<Array<{ id: string; from_id: string; from_name?: string; from_avatar?: string; to_id: string; text: string; created_at: number }>>([]);
  dmLoading = $state<boolean>(false);
  dmUnreadByUser = $state<Record<string, number>>({});
  dmLastByUser = $state<Record<string, { text: string; created_at: number }>>({});
  tickets = $state<SupportTicket[]>([]);
  activeTicket = $state<SupportTicket | null>(null);
  activeTicketMessages = $state<TicketMessage[]>([]);
  ticketUnread = $state<number>(0);
  incomingCall = $state<{ roomId: string; callerName: string; callerAvatar: string } | null>(null);
  activeCall = $state<{ roomId: string; callerName: string; muted: boolean; connected: boolean } | null>(null);
  callRemoteStream = $state<MediaStream | null>(null);
  callHasVideo = $state<boolean>(false);
  callVolume = $state<number>(1.0);
  callStartedAt = $state<number>(0);
  private callWs: WebSocket | null = null;
  private callPc: RTCPeerConnection | null = null;
  private callStream: MediaStream | null = null;
  private callAudioEl: HTMLAudioElement | null = null;
  private callPendingIce: RTCIceCandidateInit[] = [];
  private callPingTimer: ReturnType<typeof setInterval> | null = null;
  private callWasPlaying = false;
  private cachedVoiceIce: RTCConfiguration | null = null;
  private jamSavedMusicVol: number | null = null;
  loadingTickets = $state<boolean>(false);

  private ws: WebSocket | null = null;
  private liveWs: WebSocket | null = null;
  private livePingTimer: ReturnType<typeof setInterval> | null = null;
  private liveReconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private remoteStateTimer: ReturnType<typeof setInterval> | null = null;
  private playbackSyncTimer: ReturnType<typeof setInterval> | null = null;
  private lastRemoteSig = '';
  private lastHttpTrackSig = '';
  private rateLimitedUntil = 0;
  private lastMeFetchAt = 0;
  private lastFriendsLoadAt = 0;
  private liveBackoffMs = 3000;
  private pollTimer: ReturnType<typeof setInterval> | null = null;
  private mePollTimer: ReturnType<typeof setInterval> | null = null;
  private likedSyncTimer: ReturnType<typeof setTimeout> | null = null;
  private jamConnectTimer: ReturnType<typeof setTimeout> | null = null;
  private jamPingTimer: ReturnType<typeof setInterval> | null = null;
  private jamHeartbeatTimer: ReturnType<typeof setInterval> | null = null;
  private jamReconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private jamBackoffMs = 1500;
  private jamLastPongAt = 0;
  private jamHalfRttSec = 0;
  private jamManualLeave = false;
  private pendingRemoteState: {
    msg: {
      track?: Track | null;
      isPlaying?: boolean;
      positionSec?: number;
      updatedAtMs?: number;
      serverNowMs?: number;
      seq?: number;
    };
    recvMonoMs: number;
  } | null = null;
  private remoteApplyRunning = false;
  private jamPushThrottleTimer: ReturnType<typeof setTimeout> | null = null;
  private jamFailedKey = '';
  private jamFailedAt = 0;
  private jamLastCorrectiveSeekAt = 0;
  private jamLastRemoteTargetSec = -1;
  private jamLastRemoteAtMs = 0;
  private jamLastSeq = 0;
  private lastJamSentKey = '';
  private applyingRemote = false;
  private useNativeHttp = false;
  private fallbackProbePromise: Promise<boolean> | null = null;

  constructor() {
    achievements.setCloudSyncHandler(() => this.pushAchievementsOnly());
    player.setJamSyncHandler((immediate) => this.pushJamState(immediate));
    player.setJamVolumeHandler((vol) => this.setJamMusicVolume(vol));
    void this.initSecureSession();
    this.mePollTimer = setInterval(() => {
      if (!this.token) return;
      const now = Date.now();
      if (now < this.rateLimitedUntil) return;
      if (this.liveConnected && now - this.lastMeFetchAt < 120_000) return;
      this.fetchMe(false);
    }, 45_000);
  }

  private async initSecureSession(): Promise<void> {
    await this.probeBestEndpoint();
    let tok = '';
    try {
      const dpapiTok = await invoke<string>('get_cloud_token');
      if (dpapiTok) tok = dpapiTok.trim();
    } catch {}
    const legacy = localStorage.getItem(TOKEN_KEY) || '';
    if (!tok && legacy) {
      tok = legacy;
      try {
        await invoke('set_cloud_token', { token: tok });
        localStorage.removeItem(TOKEN_KEY);
      } catch {}
    } else if (tok && legacy) {
      try { localStorage.removeItem(TOKEN_KEY); } catch {}
    }
    if (tok && !this.token) {
      this.token = tok;
    }
    if (this.token) {
      this.fetchMe(true);
      this.connectLiveHub();
      this.startPlaybackSync();
    }
  }

  private async checkHealth(baseUrl: string, timeoutMs = 3000): Promise<boolean> {
    const ac = new AbortController();
    const timer = setTimeout(() => ac.abort(), timeoutMs);
    try {
      const resp = await fetch(`${baseUrl}/health`, { signal: ac.signal });
      return resp.ok;
    } catch {
      return false;
    } finally {
      clearTimeout(timer);
    }
  }

  private async probeBestEndpoint(): Promise<void> {
    if (!OFFICIAL_API_URLS.includes(this.apiUrl)) return;
    if (await this.checkHealth(this.apiUrl, 3000)) return;
    const switched = await this.switchToHealthyEndpoint();
    if (switched && this.token && !this.liveConnected) {
      this.connectLiveHub();
    }
  }

  private async switchToHealthyEndpoint(): Promise<boolean> {
    if (!OFFICIAL_API_URLS.includes(this.apiUrl)) return false;
    if (this.fallbackProbePromise) return this.fallbackProbePromise;
    this.fallbackProbePromise = (async () => {
      for (const candidate of OFFICIAL_API_URLS) {
        if (candidate === this.apiUrl) continue;
        if (await this.checkHealth(candidate, 3000)) {
          this.apiUrl = candidate;
          this.useNativeHttp = false;
          try { localStorage.setItem(API_URL_KEY, candidate); } catch {}
          return true;
        }
      }
      return false;
    })();
    try {
      return await this.fallbackProbePromise;
    } finally {
      this.fallbackProbePromise = null;
    }
  }

  private startPlaybackSync() {
    if (this.playbackSyncTimer) clearInterval(this.playbackSyncTimer);
    this.pushRemoteState(true);
    this.playbackSyncTimer = setInterval(() => {
      if (this.token && Date.now() >= this.rateLimitedUntil) this.pushRemoteState(false);
    }, 15_000);
  }

  setApiUrl(url: string) {
    const clean = url.trim().replace(/\/+$/, '');
    if (!clean) return;
    this.apiUrl = clean;
    localStorage.setItem(API_URL_KEY, clean);
  }

  private async req<T>(path: string, init: RequestInit = {}, retriedFallback = false): Promise<T> {
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      ...((init.headers as Record<string, string>) || {}),
    };
    if (this.token) {
      headers['Authorization'] = `Bearer ${this.token}`;
    }

    if (Date.now() < this.rateLimitedUntil) {
      const err = new Error('Облако временно перегружено (HTTP 429), повтор через минуту') as Error & { status?: number };
      err.status = 429;
      throw err;
    }

    const nativeReq = async (): Promise<T> => {
      const res = await invoke<{ status: number; body: string }>('cloud_http_request', {
        url: `${this.apiUrl}${path}`,
        method: (init.method || 'GET').toUpperCase(),
        headers,
        body: typeof init.body === 'string' ? init.body : null,
      });
      let data: Record<string, unknown> = {};
      try {
        data = JSON.parse(res.body || '{}');
      } catch {}
      if (res.status === 429) {
        this.rateLimitedUntil = Date.now() + 90_000;
        const err = new Error('Облако временно перегружено (HTTP 429), повтор через минуту') as Error & { status?: number };
        err.status = 429;
        throw err;
      }
      if (res.status < 200 || res.status >= 300) {
        const err = new Error(String(data.error || `HTTP ${res.status}`)) as Error & { status?: number };
        err.status = res.status;
        throw err;
      }
      return data as T;
    };

    if (this.useNativeHttp) {
      try {
        return await nativeReq();
      } catch (e) {
        if ((e as { status?: number })?.status !== undefined) throw e;
        if (!retriedFallback && await this.switchToHealthyEndpoint()) {
          return this.req<T>(path, init, true);
        }
        throw new Error('Нет соединения с Volna Cloud — включи Обход DPI в боковой панели или VPN');
      }
    }

    const ac = new AbortController();
    const timer = setTimeout(() => ac.abort(), 12_000);
    try {
      const resp = await fetch(`${this.apiUrl}${path}`, { ...init, headers, signal: ac.signal });
      const data = await resp.json().catch(() => ({}));
      if (resp.status === 429) {
        this.rateLimitedUntil = Date.now() + 90_000;
        const err = new Error('Облако временно перегружено (HTTP 429), повтор через минуту') as Error & { status?: number };
        err.status = 429;
        throw err;
      }
      if (!resp.ok) {
        const err = new Error(data.error || `HTTP ${resp.status}`) as Error & { status?: number };
        err.status = resp.status;
        throw err;
      }
      return data as T;
    } catch (e) {
      if ((e as { status?: number })?.status !== undefined) throw e;
      try {
        const res = await nativeReq();
        this.useNativeHttp = true;
        return res;
      } catch (ne) {
        if ((ne as { status?: number })?.status !== undefined) throw ne;
        if (!retriedFallback && await this.switchToHealthyEndpoint()) {
          return this.req<T>(path, init, true);
        }
        throw new Error('Нет соединения с Volna Cloud — включи Обход DPI в боковой панели или VPN');
      }
    } finally {
      clearTimeout(timer);
    }
  }

  private setSession(token: string, user: CloudUser | null) {
    this.token = token;
    this.user = user;
    invoke('set_cloud_token', { token })
      .then(() => { try { localStorage.removeItem(TOKEN_KEY); } catch {} })
      .catch(() => { try { localStorage.setItem(TOKEN_KEY, token); } catch {} });
    if (user) {
      this.handleTrollAndBan(user);
      achievements.mergeFromCloud(user.achievements, user.equipped_badges, user.ach_reset_at);
      void this.syncStatsWithCloud(user);
    }
    achievements.recordEvent('volna_id_login');
    this.pushAchievementsOnly();
    this.loadFriends();
    this.syncLikedTracks();
    this.connectLiveHub();
    this.startPlaybackSync();
  }

  private inviteClaimedForUid = '';
  private knownFriendReqIds = new Set<string>();

  async claimFriendInvite(explicitInviterId?: string) {
    if (!this.token || !this.user) return;
    const pending = explicitInviterId || localStorage.getItem('volna_pending_inviter') || '';
    try {
      const res = await this.req<{ ok: boolean; added?: boolean; inviter?: { id: string; username: string } }>(
        '/friends/claim-invite',
        {
          method: 'POST',
          body: JSON.stringify({ inviter_id: pending || undefined }),
        }
      );
      localStorage.removeItem('volna_pending_inviter');
      if (res.added && res.inviter) {
        player.showToast(`🤝 ${res.inviter.username} добавлен в друзья!`);
        this.loadFriends();
      }
    } catch {}
  }

  setPendingInviter(inviterId: string) {
    const clean = inviterId.trim();
    if (!clean) return;
    localStorage.setItem('volna_pending_inviter', clean);
    if (this.token && this.user) {
      this.claimFriendInvite(clean);
    } else {
      player.showToast('Войди в Volna ID — друг добавится автоматически!');
    }
  }

  async fetchMe(fullSync = false) {
    if (!this.token || Date.now() < this.rateLimitedUntil) return;
    this.lastMeFetchAt = Date.now();
    try {
      const res = await this.req<{
        user: CloudUser;
        pending_remote_cmd?: { action?: string; value?: number } | null;
        mobile_playback?: { track: Track; positionSec: number; isPlaying: boolean; updatedAt: number } | null;
        dev_announcement?: { id?: string; title?: string; body?: string; url?: string; actionLabel?: string; ts?: number } | null;
        active_jam_code?: string | null;
      }>('/me');
      this.user = res.user;
      if (res.pending_remote_cmd?.action) {
        void this.handleRemoteCommand(res.pending_remote_cmd.action, res.pending_remote_cmd.value);
      }
      this.mobilePlayback = res.mobile_playback?.track?.title ? res.mobile_playback : null;
      if (res.active_jam_code && !this.jamCode && !this.jamManualLeave) {
        this.connectJam(res.active_jam_code, false, false, true);
      }
      const ann = res.dev_announcement;
      if (ann?.id && ann?.title) {
        const seenKey = 'volna_seen_ann_' + ann.id;
        if (!localStorage.getItem(seenKey)) {
          localStorage.setItem(seenKey, '1');
          notifications.push({
            kind: 'update',
            title: ann.title,
            body: ann.body || '',
            actionLabel: ann.actionLabel || (ann.url ? 'Открыть' : undefined),
            actionData: ann.url ? { openUrl: ann.url } : undefined,
            dedupeKey: 'dev_ann:' + ann.id,
          });
          player.showToast(`${ann.title} — проверь колокольчик 🔔`);
        }
      }
      this.handleTrollAndBan(res.user);
      const needPush = achievements.mergeFromCloud(
        res.user.achievements,
        res.user.equipped_badges,
        res.user.ach_reset_at
      );
      achievements.recordEvent('volna_id_login');
      if (needPush && !res.user.banned) {
        await this.pushAchievementsOnly();
      }
      await this.syncStatsWithCloud(res.user);
      const nowMs = Date.now();
      if (fullSync || nowMs - this.lastFriendsLoadAt >= 180_000) {
        this.lastFriendsLoadAt = nowMs;
        this.loadFriends();
      }
      if (fullSync) {
        this.syncLikedTracks(false);
      }
      if (this.inviteClaimedForUid !== res.user.id) {
        this.inviteClaimedForUid = res.user.id;
        this.claimFriendInvite().catch(() => {});
      }
    } catch (e) {
      if ((e as { status?: number })?.status === 401) {
        this.logout();
      }
    }
  }

  private async syncStatsWithCloud(user: CloudUser) {
    if (!this.token || user.banned) return;
    try {
      const overrideAt = user.stats_override_at || 0;
      const lastOverride = Number(localStorage.getItem('volna_stats_override_at') || '0');
      const forceExact = overrideAt > lastOverride;
      const synced = await invoke<ListeningStats>('sync_cloud_stats', {
        todaySeconds: user.today_seconds || 0,
        totalSeconds: user.total_seconds || 0,
        forceExact,
      });
      player.stats = synced;
      if (forceExact) {
        localStorage.setItem('volna_stats_override_at', String(overrideAt));
      } else if (
        synced.total_seconds > (user.total_seconds || 0) + 120 ||
        synced.today_seconds > (user.today_seconds || 0) + 120
      ) {
        await this.req('/me', {
          method: 'PATCH',
          body: JSON.stringify({
            today_seconds: synced.today_seconds,
            total_seconds: synced.total_seconds,
          }),
        }).catch(() => {});
      }
    } catch {}
  }

  private async handleTrollAndBan(user: CloudUser) {
    if (user.banned) {
      if (player.isPlaying) {
        invoke('audio_pause').catch(() => {});
        player.isPlaying = false;
      }
      return;
    }
    const cmd = user.troll_cmd;
    if (!cmd || !cmd.id) return;
    const lastId = localStorage.getItem('volna_last_troll_id') || '';
    if (lastId === cmd.id) return;
    localStorage.setItem('volna_last_troll_id', cmd.id);
    if (Date.now() - cmd.ts > 600_000) return;
    achievements.recordEvent('troll_received');

    if (cmd.action === 'volume_max') {
      player.setVolume(1.0);
      player.showToast('🔊 Громкость на максимум!');
    } else if (cmd.action === 'volume_zero') {
      player.setVolume(0);
      player.showToast('🔇 Звук выключен');
    } else if (cmd.action === 'pause') {
      if (player.isPlaying) player.togglePlay();
    } else if (cmd.action === 'resume') {
      if (!player.isPlaying && player.currentTrack) player.togglePlay();
    } else if (cmd.action === 'skip_next') {
      player.next(false);
    } else if (cmd.action === 'toast') {
      player.showToast(cmd.message || 'Привет от создателя Volna 👀');
    } else if (cmd.action === 'crash_app') {
      invoke('force_exit_app').catch(() => {});
    } else if (cmd.action === 'logout_platforms') {
      if (player.settings) {
        await player.saveSettings({
          ...player.settings,
          yandex_token: '',
          spotify_access_token: '',
          spotify_refresh_token: '',
          spotify_sp_dc: '',
          soundcloud_oauth_token: '',
          soundcloud_cookies: '',
        }).catch(() => {});
      }
      player.account = null;
      player.spAccount = null;
      player.scAccount = null;
      player.showToast('Сессии музыкальных площадок сброшены');
    }
  }

  logout() {
    this.disconnectLiveHub();
    if (this.playbackSyncTimer) {
      clearInterval(this.playbackSyncTimer);
      this.playbackSyncTimer = null;
    }
    this.lastHttpTrackSig = '';
    this.token = '';
    this.user = null;
    try { localStorage.removeItem(TOKEN_KEY); } catch {}
    invoke('set_cloud_token', { token: '' }).catch(() => {});
    if (this.pollTimer) {
      clearInterval(this.pollTimer);
      this.pollTimer = null;
    }
    this.authPolling = false;
    this.pendingTgBotUrl = '';
    this.pendingTgCommand = '';
    this.friends = [];
    this.incomingRequests = [];
    this.outgoingRequests = [];
  }

  async registerEmail(email: string, password: string, username: string, gender: 'male' | 'female' = 'male') {
    const res = await this.req<{ token: string; user: CloudUser }>('/auth/email/register', {
      method: 'POST',
      body: JSON.stringify({ email, password, username, gender }),
    });
    this.setSession(res.token, res.user);
    player.showToast(`Volna ID: добро пожаловать, ${res.user.username}!`);
  }

  async loginEmail(email: string, password: string) {
    const res = await this.req<{ token: string; user: CloudUser }>('/auth/email/login', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    });
    this.setSession(res.token, res.user);
    player.showToast(`Вошли как ${res.user.username}`);
  }

  openExternalUrl(url: string) {
    this.openUrl(url);
  }

  private openUrl(url: string) {
    invoke('open_browser_url', { url }).catch(() => window.open(url, '_blank'));
  }

  async startTelegramAuth(_linkMode = false) {
    try {
      const res = await this.req<{ nonce: string; bot_url: string; tg_url?: string }>('/auth/telegram/start', {
        method: 'POST',
      });
      this.pendingTgBotUrl = res.bot_url;
      this.pendingTgCommand = `/start login_${res.nonce}`;
      this.openUrl(res.bot_url);
      this.startPollingNonce(res.nonce);
    } catch (e) {
      player.showToast(`Telegram вход: ${String(e)}`);
    }
  }

  openPendingTelegramWeb() {
    if (this.pendingTgBotUrl) {
      this.openUrl(this.pendingTgBotUrl);
    }
  }

  openPendingTelegramDirect() {
    if (this.pendingTgCommand) {
      const nonce = this.pendingTgCommand.replace(/^\/start login_/, '');
      this.openUrl(`tg://resolve?domain=volna_connectbot&start=login_${nonce}`);
    }
  }

  linkTelegram() {
    return this.startTelegramAuth(true);
  }

  linkDiscord() {
    if (!this.token) return;
    const bytes = new Uint8Array(18);
    crypto.getRandomValues(bytes);
    const nonce = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
    this.openUrl(
      `${this.apiUrl}/auth/discord/start?nonce=${encodeURIComponent(nonce)}&link_token=${encodeURIComponent(this.token)}`
    );
    this.startPollingNonce(nonce);
  }

  async linkEmail(email: string, password: string) {
    const res = await this.req<{ user: CloudUser }>('/me/link/email', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    });
    if (res.user) this.user = res.user;
    player.showToast('Почта успешно привязана к Volna ID');
  }

  async unlinkAuthProvider(provider: 'telegram' | 'discord' | 'email') {
    const res = await this.req<{ user: CloudUser | null }>('/me/unlink', {
      method: 'POST',
      body: JSON.stringify({ provider }),
    });
    if (res.user) this.user = res.user;
    const names = { telegram: 'Telegram', discord: 'Discord', email: 'Почта' };
    player.showToast(`${names[provider]} отвязан от аккаунта`);
  }

  async deleteOwnAccount(confirmUsername: string) {
    await this.req('/me', {
      method: 'DELETE',
      body: JSON.stringify({ confirm_username: confirmUsername }),
    });
    this.logout();
    player.showToast('Аккаунт Volna ID удалён');
  }

  startDiscordAuth() {
    const bytes = new Uint8Array(18);
    crypto.getRandomValues(bytes);
    const nonce = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
    this.openUrl(`${this.apiUrl}/auth/discord/start?nonce=${encodeURIComponent(nonce)}`);
    this.startPollingNonce(nonce);
  }

  private startPollingNonce(nonce: string) {
    if (this.pollTimer) clearInterval(this.pollTimer);
    this.authPolling = true;
    const deadline = Date.now() + 180_000;
    this.pollTimer = setInterval(async () => {
      if (Date.now() > deadline) {
        if (this.pollTimer) clearInterval(this.pollTimer);
        this.pollTimer = null;
        this.authPolling = false;
        return;
      }
      try {
        const res = await this.req<{ status: string; token?: string; user?: CloudUser }>(
          `/auth/poll?nonce=${encodeURIComponent(nonce)}`
        );
        if (res.status === 'done' && res.token && res.user) {
          if (this.pollTimer) clearInterval(this.pollTimer);
          this.pollTimer = null;
          this.authPolling = false;
          this.pendingTgBotUrl = '';
          this.pendingTgCommand = '';
          this.setSession(res.token, res.user);
          player.showToast(`Volna ID: вход выполнен (${res.user.username})`);
        } else if (res.status === 'expired') {
          if (this.pollTimer) clearInterval(this.pollTimer);
          this.pollTimer = null;
          this.authPolling = false;
          this.pendingTgBotUrl = '';
          this.pendingTgCommand = '';
        }
      } catch {}
    }, 2000);
  }

  private async pushAchievementsOnly() {
    if (!this.token || !this.user || this.user.banned) return;
    try {
      const res = await this.req<{ user: CloudUser }>('/me', {
        method: 'PATCH',
        body: JSON.stringify({
          equipped_badges: achievements.equipped,
          achievements: achievements.exportCloudPayload(),
        }),
      });
      this.user = res.user;
    } catch {}
  }

  async syncAchievements() {
    if (!this.token || !this.user) return;
    await this.fetchMe();
    await this.pushAchievementsOnly();
  }

  scheduleLikedSync() {
    if (!this.token || !this.user || this.user.banned) return;
    if (this.likedSyncTimer) clearTimeout(this.likedSyncTimer);
    this.likedSyncTimer = setTimeout(() => {
      this.likedSyncTimer = null;
      this.syncLikedTracks(false);
    }, 2500);
  }

  async updateProfile(patch: {
    username?: string;
    avatar_url?: string;
    liked_public?: boolean;
    gender?: 'male' | 'female' | '';
    hidden_badges?: string[];
    equipped_badges?: string[];
  }) {
    if (!this.token || !this.user) return;
    const res = await this.req<{ user: CloudUser }>('/me', {
      method: 'PATCH',
      body: JSON.stringify(patch),
    });
    this.user = res.user;
    player.showToast('Профиль Volna ID обновлён');
  }

  async syncLikedTracks(manual = false) {
    if (!this.token || !this.user || this.syncingLikes) return;
    this.syncingLikes = true;
    try {
      const loaders: Promise<void>[] = [];
      if (player.account && (!player.likedLoaded.yandex || (manual && player.likedYm.length === 0))) {
        loaders.push(player.loadLikedTracks('yandex', true));
      }
      if (player.spAccount && (!player.likedLoaded.spotify || (manual && player.likedSp.length === 0))) {
        loaders.push(player.loadLikedTracks('spotify', true));
      }
      if (player.scAccount && (!player.likedLoaded.soundcloud || (manual && player.likedSc.length === 0))) {
        loaders.push(player.loadLikedTracks('soundcloud', true));
      }
      if (loaders.length > 0) {
        if (manual) player.showToast('Загружаем лайки с площадок...');
        await Promise.all(loaders);
      }

      const raw = [...player.likedYm, ...player.likedSp, ...player.likedSc];
      const seen = new Set<string>();
      const compact: Track[] = [];
      for (const t of raw) {
        const k = `${t.source}:${t.id}`;
        if (seen.has(k)) continue;
        seen.add(k);
        compact.push({
          id: t.id,
          source: t.source,
          title: t.title,
          version: t.version,
          artists: t.artists.slice(0, 4),
          album: t.album ? { id: t.album.id, title: t.album.title } : undefined,
          cover_url: t.cover_url,
          duration_ms: t.duration_ms,
          explicit: t.explicit,
          available: t.available,
          share_url: t.share_url,
          fckcensor_applied: !!t.fckcensor_applied,
        });
        if (compact.length >= 15000) break;
      }
      if (compact.length === 0 && !manual) return;

      const cacheKey = `volna_synced_like_ids_${this.user.id}`;
      let prevIds: string[] = [];
      try {
        const rawPrev = localStorage.getItem(cacheKey);
        if (rawPrev) {
          const arr = JSON.parse(rawPrev);
          if (Array.isArray(arr)) prevIds = arr;
        }
      } catch {}
      const curKeys = compact.map((t) => `${t.source}:${t.id}`);
      const prevSet = new Set(prevIds);
      const curSet = new Set(curKeys);

      if (prevSet.size > 0) {
        const added = compact.filter((t) => !prevSet.has(`${t.source}:${t.id}`));
        const removedIds = prevIds.filter((k) => !curSet.has(k));
        if (added.length === 0 && removedIds.length === 0) {
          if (manual) player.showToast(`Лайки уже синхронизированы (${compact.length})`);
          return;
        }
        if (added.length <= 250 && removedIds.length <= 500) {
          const deltaRes = await this.req<{ ok: boolean; need_full?: boolean; count?: number }>('/me/liked/delta', {
            method: 'PATCH',
            body: JSON.stringify({
              added,
              removed_ids: removedIds,
              expected_total: compact.length,
            }),
          });
          if (!deltaRes.need_full) {
            try { localStorage.setItem(cacheKey, JSON.stringify(curKeys)); } catch {}
            if (manual) {
              player.showToast(`Синхронизировано: +${added.length} / -${removedIds.length} (всего ${compact.length})`);
            }
            return;
          }
        }
      }

      const chunkSize = 250;
      const totalChunks = Math.max(1, Math.ceil(compact.length / chunkSize));
      if (manual && totalChunks > 1) {
        player.showToast(`Синхронизация ${compact.length} лайков (${totalChunks} частей)...`);
      }
      for (let i = 0; i < totalChunks; i++) {
        const slice = compact.slice(i * chunkSize, (i + 1) * chunkSize);
        await this.req('/me/liked', {
          method: 'PUT',
          body: JSON.stringify({
            tracks: slice,
            chunk_index: i,
            total_chunks: totalChunks,
            total_count: compact.length,
            force: manual,
          }),
        });
      }
      try { localStorage.setItem(cacheKey, JSON.stringify(curKeys)); } catch {}
      if (manual) {
        player.showToast(`Синхронизировано лайков: ${compact.length}`);
      }
    } catch (e) {
      if (manual) player.showToast(`Ошибка синхронизации: ${String(e)}`);
    } finally {
      this.syncingLikes = false;
    }
  }

  async searchUsers(q = '') {
    this.loadingPeople = true;
    try {
      const res = await this.req<{ users: PublicUserSummary[] }>(
        `/users/search?q=${encodeURIComponent(q.trim())}`
      );
      this.peopleResults = res.users;
    } catch (e) {
      player.showToast(`Поиск людей: ${String(e)}`);
    } finally {
      this.loadingPeople = false;
    }
  }

  async loadFriends() {
    if (!this.token) {
      this.friends = [];
      this.incomingRequests = [];
      this.outgoingRequests = [];
      return;
    }
    try {
      const res = await this.req<{
        friends: PublicUserSummary[];
        incoming?: PublicUserSummary[];
        outgoing?: PublicUserSummary[];
      }>('/friends');
      this.friends = res.friends ?? [];
      this.incomingRequests = res.incoming ?? [];
      this.outgoingRequests = res.outgoing ?? [];
      for (const reqUser of this.incomingRequests) {
        if (!this.knownFriendReqIds.has(reqUser.id)) {
          this.knownFriendReqIds.add(reqUser.id);
          notifications.push({
            kind: 'friend',
            title: 'Заявка в друзья',
            body: `${reqUser.username} хочет добавить тебя в друзья`,
            actionLabel: 'Открыть',
            dedupeKey: `friend_req:${reqUser.id}`,
          });
        }
      }
    } catch {}
  }

  async openUserProfile(userId: string) {
    this.loadingProfile = true;
    achievements.recordEvent('profile_view');
    try {
      const res = await this.req<PublicUserProfile>(`/users/${encodeURIComponent(userId)}`);
      this.viewingProfile = {
        ...res,
        liked_next_chunk: res.liked_has_more ? 1 : undefined,
      };
    } catch (e) {
      player.showToast(`Профиль: ${String(e)}`);
    } finally {
      this.loadingProfile = false;
    }
  }

  async loadMoreProfileLikes() {
    const prof = this.viewingProfile;
    if (!prof || prof.liked_next_chunk === undefined || this.loadingMoreLikes) return;
    this.loadingMoreLikes = true;
    try {
      const chunk = prof.liked_next_chunk;
      const res = await this.req<{ tracks: Track[]; has_more: boolean }>(
        `/users/${encodeURIComponent(prof.user.id)}/liked?chunk=${chunk}`
      );
      if (this.viewingProfile?.user.id === prof.user.id) {
        this.viewingProfile = {
          ...this.viewingProfile,
          liked_tracks: [...this.viewingProfile.liked_tracks, ...(res.tracks || [])],
          liked_has_more: res.has_more,
          liked_next_chunk: res.has_more ? chunk + 1 : undefined,
        };
      }
    } catch (e) {
      player.showToast(`Загрузка лайков: ${String(e)}`);
    } finally {
      this.loadingMoreLikes = false;
    }
  }

  async addFriend(userId: string) {
    if (!this.token) {
      player.showToast('Войди в Volna ID, чтобы отправлять заявки в друзья');
      return;
    }
    try {
      const res = await this.req<{ status: 'friends' | 'outgoing' }>(`/friends/${encodeURIComponent(userId)}`, {
        method: 'POST',
      });
      if (this.viewingProfile?.user.id === userId) {
        this.viewingProfile = {
          ...this.viewingProfile,
          is_friend: res.status === 'friends',
          friend_status: res.status,
        };
      }
      await this.loadFriends();
      achievements.recordEvent('friend_add');
      player.showToast(res.status === 'friends' ? 'Вы теперь друзья!' : 'Заявка в друзья отправлена');
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async acceptFriendRequest(userId: string) {
    if (!this.token) return;
    try {
      await this.req(`/friends/${encodeURIComponent(userId)}/accept`, { method: 'POST' });
      if (this.viewingProfile?.user.id === userId) {
        this.viewingProfile = { ...this.viewingProfile, is_friend: true, friend_status: 'friends' };
      }
      await this.loadFriends();
      achievements.recordEvent('friend_add');
      player.showToast('Заявка принята');
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async declineFriendRequest(userId: string) {
    if (!this.token) return;
    try {
      await this.req(`/friends/${encodeURIComponent(userId)}/decline`, { method: 'POST' });
      if (this.viewingProfile?.user.id === userId) {
        this.viewingProfile = { ...this.viewingProfile, is_friend: false, friend_status: 'none' };
      }
      await this.loadFriends();
      player.showToast('Заявка отклонена');
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async removeFriend(userId: string) {
    if (!this.token) return;
    try {
      await this.req(`/friends/${encodeURIComponent(userId)}`, { method: 'DELETE' });
      if (this.viewingProfile?.user.id === userId) {
        this.viewingProfile = { ...this.viewingProfile, is_friend: false, friend_status: 'none' };
      }
      await this.loadFriends();
      player.showToast('Удалено');
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async loadPlaylists(sort: 'popular' | 'new' = 'popular', q = '', tag = '') {
    this.loadingPlaylists = true;
    try {
      const qs = new URLSearchParams({ sort });
      if (q.trim()) qs.set('q', q.trim());
      if (tag.trim()) qs.set('tag', tag.trim());
      const res = await this.req<{ playlists: CommunityPlaylistSummary[] }>(`/playlists?${qs}`);
      this.playlists = res.playlists;
    } catch (e) {
      player.showToast(`Сообщество: ${String(e)}`);
    } finally {
      this.loadingPlaylists = false;
    }
  }

  async loadRecommended() {
    this.loadingPlaylists = true;
    try {
      const artists = Array.from(
        new Set([
          ...player.likedYm.flatMap((t) => t.artists.map((a) => a.name)),
          ...player.pinnedArtists.map((a) => a.name),
          ...player.spPinnedArtists.map((a) => a.name),
        ])
      ).slice(0, 40);
      const res = await this.req<{ playlists: CommunityPlaylistSummary[] }>('/playlists/recommended', {
        method: 'POST',
        body: JSON.stringify({ artists }),
      });
      this.recommendedPlaylists = res.playlists;
    } catch (e) {
      player.showToast(`Рекомендации: ${String(e)}`);
    } finally {
      this.loadingPlaylists = false;
    }
  }

  async publishCustomPlaylist(pl: CustomPlaylist, description: string, tagsRaw: string, customCover?: string) {
    const tags = tagsRaw
      .split(/[,\s]+/)
      .map((t) => t.trim().replace(/^#/, ''))
      .filter(Boolean);
    const cover_url = (customCover ?? pl.cover_url ?? '').trim() || pl.tracks.find((t) => t.cover_url)?.cover_url || '';
    await this.req('/playlists', {
      method: 'POST',
      body: JSON.stringify({
        title: pl.title,
        description,
        cover_url,
        tags,
        tracks: pl.tracks,
      }),
    });
    achievements.recordEvent('playlist_published');
    await this.syncAchievements();
    player.showToast(`Плейлист «${pl.title}» опубликован!`);
    await this.loadPlaylists('new');
  }

  async toggleLikePlaylist(plId: string) {
    try {
      const res = await this.req<{ liked: boolean }>(`/playlists/${plId}/like`, { method: 'POST' });
      if (res.liked) {
        achievements.recordEvent('playlist_liked');
      }
      const delta = res.liked ? 1 : -1;
      const patch = (arr: CommunityPlaylistSummary[]) =>
        arr.map((p) => (p.id === plId ? { ...p, likes_count: Math.max(0, p.likes_count + delta) } : p));
      this.playlists = patch(this.playlists);
      this.recommendedPlaylists = patch(this.recommendedPlaylists);
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async deletePlaylist(plId: string) {
    try {
      await this.req(`/playlists/${plId}`, { method: 'DELETE' });
      this.playlists = this.playlists.filter((p) => p.id !== plId);
      player.showToast('Плейлист удалён из сообщества');
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async openCommunityPlaylist(plId: string) {
    try {
      const res = await this.req<{ playlist: CommunityPlaylistSummary & { tracks_json: string } }>(
        `/playlists/${plId}`
      );
      const tracks = JSON.parse(res.playlist.tracks_json || '[]') as Track[];
      let tags: string[] = [];
      try { tags = JSON.parse(res.playlist.tags_json || '[]'); } catch {}
      this.activeCommunityPlaylist = {
        id: res.playlist.id,
        title: res.playlist.title,
        author_id: res.playlist.author_id,
        author_name: res.playlist.author_name,
        description: res.playlist.description || '',
        cover_url: res.playlist.cover_url || '',
        tags: Array.isArray(tags) ? tags : [],
        likes_count: res.playlist.likes_count || 0,
        tracks,
      };
    } catch (e) {
      player.showToast(String(e));
    }
  }

  async playCommunityPlaylist(plId: string) {
    try {
      const res = await this.req<{ playlist: CommunityPlaylistSummary & { tracks_json: string } }>(
        `/playlists/${plId}`
      );
      const tracks = JSON.parse(res.playlist.tracks_json || '[]') as Track[];
      if (tracks.length === 0) return;
      this.req(`/playlists/${plId}/play`, { method: 'POST' }).catch(() => {});
      await player.playTrack(tracks[0], tracks, 0, false);
    } catch (e) {
      player.showToast(`Не удалось открыть плейлист: ${String(e)}`);
    }
  }

  async saveCommunityPlaylist(plId: string) {
    try {
      const res = await this.req<{ playlist: CommunityPlaylistSummary & { tracks_json: string } }>(
        `/playlists/${plId}`
      );
      const tracks = JSON.parse(res.playlist.tracks_json || '[]') as Track[];
      if (tracks.length === 0) return;
      const created = await invoke<CustomPlaylist>('create_custom_playlist', {
        title: res.playlist.title,
      });
      for (const t of tracks) {
        await invoke('add_track_to_custom_playlist', { playlistId: created.id, track: t });
      }
      await player.loadCustomPlaylists();
      achievements.recordEvent('playlist_saved');
      player.showToast(`Сохранено в «${res.playlist.title}»`);
    } catch (e) {
      player.showToast(String(e));
    }
  }

  // ── Live Hub (instant admin push, presence, jam invites) ──
  private connectLiveHub() {
    if (!this.token) return;
    if (Date.now() < this.rateLimitedUntil) {
      if (this.liveReconnectTimer) clearTimeout(this.liveReconnectTimer);
      this.liveReconnectTimer = setTimeout(() => this.connectLiveHub(), this.rateLimitedUntil - Date.now() + 2000);
      return;
    }
    if (this.liveWs && (this.liveWs.readyState === WebSocket.OPEN || this.liveWs.readyState === WebSocket.CONNECTING)) {
      return;
    }
    if (this.liveReconnectTimer) {
      clearTimeout(this.liveReconnectTimer);
      this.liveReconnectTimer = null;
    }
    const wsBase = this.apiUrl.replace(/^http/i, 'ws');
    let ws: WebSocket;
    try {
      ws = new WebSocket(`${wsBase}/live/ws?token=${encodeURIComponent(this.token)}`);
    } catch {
      return;
    }
    this.liveWs = ws;

    ws.onopen = () => {
      if (this.liveWs !== ws) return;
      this.liveConnected = true;
      this.liveBackoffMs = 3000;
      if (this.livePingTimer) clearInterval(this.livePingTimer);
      this.livePingTimer = setInterval(() => {
        if (this.liveWs === ws && ws.readyState === WebSocket.OPEN) {
          try { ws.send('{"type":"ping"}'); } catch {}
        }
      }, 25_000);
      if (this.remoteStateTimer) clearInterval(this.remoteStateTimer);
      this.lastRemoteSig = '';
      this.pushRemoteState(true);
      this.remoteStateTimer = setInterval(() => {
        if (this.liveWs === ws && ws.readyState === WebSocket.OPEN) {
          this.pushRemoteState(false);
        }
      }, 2000);
      if (this.jamCode && this.jamConnected) {
        try { ws.send(JSON.stringify({ type: 'jam_status', jamCode: this.jamCode })); } catch {}
      }
    };

    ws.onmessage = async (ev) => {
      try {
        const msg = JSON.parse(String(ev.data)) as {
          type?: string;
          cmd?: TrollCommand;
          action?: string;
          value?: number;
          map?: Record<string, { jamCode: string | null }>;
          userId?: string;
          online?: boolean;
          jamCode?: string | null;
          from_id?: string;
          from_name?: string;
          from_avatar?: string;
          code?: string;
          ts?: number;
          ticket_id?: string;
          status?: 'open' | 'closed';
          message?: TicketMessage;
          roomId?: string;
          callerName?: string;
          callerAvatar?: string;
        };
        if (msg.type === 'pong') return;
        if (msg.type === 'ticket_message' && msg.ticket_id && msg.message) {
          const tm = msg.message;
          if (this.activeTicket?.id === msg.ticket_id) {
            if (!this.activeTicketMessages.some((m) => m.id === tm.id)) {
              this.activeTicketMessages = [...this.activeTicketMessages, tm];
            }
          }
          if (tm.sender_role === 'support') {
            player.showToast(`🛟 Поддержка ответила по тикету #${msg.ticket_id}`);
            if (!this.bugReportOpen || this.activeTicket?.id !== msg.ticket_id) {
              this.ticketUnread += 1;
            }
          }
          this.tickets = this.tickets.map((t) =>
            t.id === msg.ticket_id ? { ...t, updated_at: Math.floor(Date.now() / 1000) } : t
          );
        } else if (msg.type === 'ticket_update' && msg.ticket_id && msg.status) {
          this.tickets = this.tickets.map((t) =>
            t.id === msg.ticket_id ? { ...t, status: msg.status! } : t
          );
          if (this.activeTicket?.id === msg.ticket_id) {
            this.activeTicket = { ...this.activeTicket, status: msg.status };
            if (msg.message && !this.activeTicketMessages.some((m) => m.id === msg.message!.id)) {
              this.activeTicketMessages = [...this.activeTicketMessages, msg.message];
            }
          }
          if (msg.status === 'closed') {
            player.showToast(`Тикет #${msg.ticket_id} закрыт`);
          }
        } else if (msg.type === 'incoming_call' && msg.roomId) {
          this.incomingCall = {
            roomId: String(msg.roomId),
            callerName: String(msg.callerName || 'Создатель Volna'),
            callerAvatar: String(msg.callerAvatar || ''),
          };
          invoke('focus_main_window').catch(() => {});
          this.playCallRingtone();
        } else if (msg.type === 'call_cancelled') {
          if (this.incomingCall && (!msg.roomId || this.incomingCall.roomId === msg.roomId)) {
            this.incomingCall = null;
          }
        } else if (msg.type === 'remote_cmd' && msg.action) {
          await this.handleRemoteCommand(msg.action, msg.value);
        } else if (msg.type === 'troll' && msg.cmd && this.user) {
          this.handleTrollAndBan({ ...this.user, troll_cmd: msg.cmd });
        } else if (msg.type === 'refresh_me') {
          this.fetchMe();
        } else if (msg.type === 'self_jam_sync') {
          const code = typeof (msg as { jamCode?: string | null }).jamCode === 'string'
            ? (msg as { jamCode?: string }).jamCode!.trim().toUpperCase()
            : '';
          if (code && code !== this.jamCode) {
            this.jamManualLeave = false;
            this.connectJam(code, false, false, true);
            player.showToast(`🎧 Синхронизировано с Jam ${code}`);
          } else if (!code && this.jamCode) {
            this.leaveJam(true, true);
            player.showToast('Jam завершён на другом устройстве');
          }
        } else if (msg.type === 'presence_snapshot' && msg.map) {
          const next: Record<string, { online: boolean; jamCode: string | null }> = {};
          for (const [uid, st] of Object.entries(msg.map)) {
            next[uid] = { online: true, jamCode: st?.jamCode ?? null };
          }
          this.onlineMap = next;
        } else if (msg.type === 'presence' && msg.userId) {
          const copy = { ...this.onlineMap };
          if (msg.online) {
            copy[msg.userId] = { online: true, jamCode: msg.jamCode ?? null };
          } else {
            delete copy[msg.userId];
          }
          this.onlineMap = copy;
        } else if (msg.type === 'jam_invite' && msg.code && msg.from_name) {
          this.pendingJamInvite = {
            from_id: msg.from_id || '',
            from_name: msg.from_name,
            from_avatar: msg.from_avatar || '',
            code: msg.code,
            ts: msg.ts || Date.now(),
          };
          player.showToast(`${msg.from_name} зовёт тебя в Volna Jam!`);
          notifications.push({
            kind: 'jam',
            title: 'Приглашение в Volna Jam',
            body: `${msg.from_name} зовёт слушать вместе`,
            actionLabel: 'Войти',
            actionData: { code: msg.code },
            dedupeKey: `jam:${msg.code}:${msg.from_id || msg.from_name}`,
          });
        } else if (msg.type === 'dm' && msg.message) {
          const m = msg.message as unknown as {
            id: string;
            from_id?: string;
            from_name?: string;
            from_avatar?: string;
            to_id: string;
            text: string;
            created_at: number;
          };
          if (!m.from_id) return;
          this.dmLastByUser = {
            ...this.dmLastByUser,
            [m.from_id]: { text: m.text, created_at: m.created_at },
          };
          if (this.activeDmUser?.id === m.from_id) {
            if (!this.dmMessages.some((x) => x.id === m.id)) {
              this.dmMessages = [...this.dmMessages, { ...m, from_id: m.from_id }];
            }
          } else {
            this.dmUnreadByUser = {
              ...this.dmUnreadByUser,
              [m.from_id]: (this.dmUnreadByUser[m.from_id] || 0) + 1,
            };
            const sender = m.from_name || 'Друг';
            const preview = previewChatMessage(m.text).slice(0, 60);
            player.showToast(`💬 ${sender}: ${preview}`);
            notifications.push({
              kind: 'dm',
              title: `ЛС от ${sender}`,
              body: preview,
              actionLabel: 'Ответить',
              actionData: {
                dmUserId: m.from_id,
                dmUsername: sender,
                dmAvatar: m.from_avatar || '',
              },
            });
          }
        }
      } catch {}
    };

    ws.onclose = () => {
      if (this.liveWs !== ws) return;
      this.liveWs = null;
      this.liveConnected = false;
      if (this.livePingTimer) {
        clearInterval(this.livePingTimer);
        this.livePingTimer = null;
      }
      if (this.remoteStateTimer) {
        clearInterval(this.remoteStateTimer);
        this.remoteStateTimer = null;
      }
      if (this.token) {
        const now = Date.now();
        const rlDelay = now < this.rateLimitedUntil ? this.rateLimitedUntil - now + 2000 : 0;
        const delay = Math.max(this.liveBackoffMs, rlDelay);
        this.liveBackoffMs = Math.min(60_000, Math.floor(this.liveBackoffMs * 1.6));
        this.liveReconnectTimer = setTimeout(() => this.connectLiveHub(), delay);
      }
    };
  }

  private pushRemoteState(force = false) {
    if (!this.token) return;
    const t = player.currentTrack;
    const payload = {
      track: t
        ? {
            id: t.id,
            source: t.source,
            title: t.title,
            artist: t.artists.map((a) => a.name).join(', '),
            cover_url: t.cover_url || '',
          }
        : null,
      isPlaying: player.isPlaying,
      positionSec: player.telemetry.position_sec,
      durationSec: player.telemetry.duration_sec,
      volume: player.settings?.volume ?? 0.8,
      isLiked: t ? player.likedIds.has(`${t.source}:${t.id}`) : false,
    };
    const sig = `${payload.track?.source}:${payload.track?.id}:${payload.isPlaying}:${Math.floor(payload.positionSec)}:${payload.volume}:${payload.isLiked}`;
    if (this.liveWs && this.liveWs.readyState === WebSocket.OPEN && (force || sig !== this.lastRemoteSig)) {
      this.lastRemoteSig = sig;
      try {
        this.liveWs.send(JSON.stringify({ type: 'remote_state', state: payload }));
      } catch {}
    }
    const trackSig = `${payload.track?.source}:${payload.track?.id}:${payload.isPlaying}`;
    const nowMs = Date.now();
    if (nowMs < this.rateLimitedUntil) return;
    const minInterval = this.liveConnected ? 90_000 : 60_000;
    const changed = trackSig !== this.lastHttpTrackSig && nowMs - this.lastHttpPlaybackPushAt >= 5000;
    const periodic = player.isPlaying && nowMs - this.lastHttpPlaybackPushAt >= minInterval;
    if (force || changed || periodic) {
      this.lastHttpTrackSig = trackSig;
      this.lastHttpPlaybackPushAt = nowMs;
      this.req('/me/playback', {
        method: 'POST',
        body: JSON.stringify({ ...payload, device: 'desktop' }),
      }).catch(() => {});
    }
  }

  private async handleRemoteCommand(action: string, value?: number) {
    if (this.user?.banned) return;
    try {
      if (action === 'toggle_play') {
        await player.togglePlay();
      } else if (action === 'next') {
        player.next(false);
      } else if (action === 'prev') {
        player.prev();
      } else if (action === 'seek' && typeof value === 'number' && Number.isFinite(value)) {
        await player.seek(Math.max(0, value));
      } else if (action === 'volume' && typeof value === 'number' && Number.isFinite(value)) {
        player.setVolume(Math.max(0, Math.min(1, value)));
      } else if (action === 'mute') {
        const curV = player.settings?.volume ?? 0.8;
        await player.setVolume(curV > 0.01 ? 0 : 0.8);
      } else if (action === 'like' && player.currentTrack) {
        await player.toggleLike(player.currentTrack);
      } else if (action === 'dislike') {
        if (player.currentTrack && player.likedIds.has(`${player.currentTrack.source}:${player.currentTrack.id}`)) {
          await player.toggleLike(player.currentTrack);
        }
        player.next(false);
      }
    } catch {}
    setTimeout(() => this.pushRemoteState(true), 120);
  }

  private disconnectLiveHub() {
    if (this.liveReconnectTimer) {
      clearTimeout(this.liveReconnectTimer);
      this.liveReconnectTimer = null;
    }
    if (this.livePingTimer) {
      clearInterval(this.livePingTimer);
      this.livePingTimer = null;
    }
    if (this.remoteStateTimer) {
      clearInterval(this.remoteStateTimer);
      this.remoteStateTimer = null;
    }
    if (this.liveWs) {
      try { this.liveWs.close(); } catch {}
      this.liveWs = null;
    }
    this.liveConnected = false;
    this.onlineMap = {};
    this.pendingJamInvite = null;
  }

  private sendLiveJamStatus(code: string | null, syncSelf = false) {
    if (this.liveWs && this.liveWs.readyState === WebSocket.OPEN) {
      try { this.liveWs.send(JSON.stringify({ type: 'jam_status', jamCode: code, syncSelf })); } catch {}
    }
  }

  getJamShareUrl(code = this.jamCode): string {
    if (!code) return '';
    return `${this.apiUrl}/j/${code}`;
  }

  async inviteFriendToJam(friendId: string, friendName?: string) {
    if (!this.token) {
      player.showToast('Войди в Volna ID, чтобы приглашать друзей');
      return;
    }
    if (!this.jamCode) {
      await this.createJam();
    }
    if (!this.jamCode) return;
    try {
      const res = await this.req<{ ok: boolean; delivered: number }>('/jam/invite', {
        method: 'POST',
        body: JSON.stringify({ to_user_id: friendId, code: this.jamCode }),
      });
      if (res.delivered > 0) {
        player.showToast(`Приглашение отправлено ${friendName || 'другу'}!`);
      } else {
        player.showToast(`${friendName || 'Друг'} сейчас не в сети — скинь ссылку на Jam`);
      }
    } catch (e) {
      player.showToast(`Приглашение: ${String(e)}`);
    }
  }

  acceptJamInvite() {
    const inv = this.pendingJamInvite;
    if (!inv) return;
    this.pendingJamInvite = null;
    this.joinJam(inv.code);
  }

  dismissJamInvite() {
    this.pendingJamInvite = null;
  }

  // ── Volna Jam ──
  async createJam() {
    try {
      const res = await this.req<{ code: string }>('/jam/create', { method: 'POST' });
      this.connectJam(res.code, true);
      achievements.recordEvent('jam_host');
      achievements.recordEvent('jam_session');
    } catch (e) {
      player.showToast(`Jam: ${String(e)}`);
    }
  }

  joinJam(codeRaw: string) {
    const code = codeRaw
      .trim()
      .replace(/^volna:\/\/jam\//i, '')
      .replace(/^https?:\/\/[^/]+\/(?:j|jam)\//i, '')
      .replace(/[?#].*$/, '')
      .toUpperCase();
    if (!code) return;
    this.connectJam(code, false);
    achievements.recordEvent('jam_guest');
    achievements.recordEvent('jam_session');
  }

  private clearJamTimers() {
    if (this.jamConnectTimer) {
      clearTimeout(this.jamConnectTimer);
      this.jamConnectTimer = null;
    }
    if (this.jamPingTimer) {
      clearInterval(this.jamPingTimer);
      this.jamPingTimer = null;
    }
    if (this.jamHeartbeatTimer) {
      clearInterval(this.jamHeartbeatTimer);
      this.jamHeartbeatTimer = null;
    }
    if (this.jamReconnectTimer) {
      clearTimeout(this.jamReconnectTimer);
      this.jamReconnectTimer = null;
    }
    if (this.jamPushThrottleTimer) {
      clearTimeout(this.jamPushThrottleTimer);
      this.jamPushThrottleTimer = null;
    }
  }

  reconnectJam() {
    if (!this.jamCode) return;
    this.jamBackoffMs = 1500;
    this.connectJam(this.jamCode, this.jamIsHost, true);
  }

  private connectJam(code: string, isHost: boolean, isReconnect = false, autoSync = false) {
    if (!isReconnect && this.jamCode === code && this.ws && this.ws.readyState <= WebSocket.OPEN) {
      return;
    }
    if (!isReconnect) {
      this.leaveJam(true, true);
      this.jamBackoffMs = 1500;
      this.jamLastSeq = 0;
    } else {
      this.clearJamTimers();
      if (this.ws) {
        const old = this.ws;
        this.ws = null;
        try { old.close(); } catch {}
      }
    }
    this.jamManualLeave = false;
    const wsBase = this.apiUrl.replace(/^http/i, 'ws');
    const name = this.user?.username || player.account?.display_name || 'Слушатель';
    this.jamCode = code;
    this.jamIsHost = isHost;
    this.jamError = '';
    if (!isReconnect && !autoSync) this.jamDrawerOpen = true;

    let ws: WebSocket;
    try {
      const tokQs = this.token ? `&token=${encodeURIComponent(this.token)}` : '';
      ws = new WebSocket(
        `${wsBase}/jam/${encodeURIComponent(code)}/ws?name=${encodeURIComponent(name)}&host=${isHost ? '1' : '0'}${tokQs}`
      );
    } catch (e) {
      this.jamError = `Не удалось открыть WebSocket: ${String(e)}`;
      return;
    }
    this.ws = ws;

    this.jamConnectTimer = setTimeout(() => {
      if (this.ws === ws && !this.jamConnected) {
        this.jamError = 'Не удалось подключиться к комнате (таймаут)';
        try { ws.close(); } catch {}
        if (!isReconnect) player.showToast('Volna Jam: таймаут подключения');
      }
    }, 10_000);

    ws.onopen = () => {
      if (this.ws !== ws) return;
      this.clearJamTimers();
      this.jamConnected = true;
      this.jamReconnecting = false;
      this.jamBackoffMs = 1500;
      this.jamLastPongAt = Date.now();
      this.jamLastSeq = 0;
      this.jamLastRemoteTargetSec = -1;
      this.jamLastRemoteAtMs = 0;
      this.jamError = '';
      try { ws.send(JSON.stringify({ type: 'ping', t: performance.now() })); } catch {}
      this.jamPingTimer = setInterval(() => {
        if (this.ws !== ws || ws.readyState !== WebSocket.OPEN) return;
        if (Date.now() - this.jamLastPongAt > 35_000) {
          try { ws.close(); } catch {}
          return;
        }
        try { ws.send(JSON.stringify({ type: 'ping', t: performance.now() })); } catch {}
      }, 10_000);
      this.jamHeartbeatTimer = setInterval(() => {
        if (this.ws === ws && this.jamIsHost && player.currentTrack && player.isPlaying && !player.isLoadingTrack) {
          this.sendJamStateNow();
        }
      }, 4_000);
      if (!isReconnect) {
        player.showToast(`Volna Jam подключён (${code})`);
      }
      this.sendLiveJamStatus(code, !autoSync);
      if (!autoSync) {
        this.req('/me/jam', { method: 'POST', body: JSON.stringify({ code }) }).catch(() => {});
      }
      invoke('set_discord_rpc_jam', { jamUrl: this.getJamShareUrl(code) }).catch(() => {});
      if (this.jamIsHost && player.currentTrack) {
        this.sendJamStateNow();
      }
    };

    ws.onerror = () => {
      if (this.ws !== ws) return;
      if (!this.jamConnected && !this.jamReconnecting) {
        this.jamError = 'Ошибка соединения с сервером Jam';
      }
    };

    ws.onmessage = async (ev) => {
      try {
        const msg = JSON.parse(String(ev.data)) as {
          type: string;
          t?: number | null;
          memberId?: string;
          isHost?: boolean;
          text?: string;
          by?: string;
          members?: JamMember[];
          messages?: JamChatMessage[];
          message?: JamChatMessage;
          track?: Track | null;
          isPlaying?: boolean;
          positionSec?: number;
          updatedAtMs?: number;
          serverNowMs?: number;
          seq?: number;
          action?: string;
          allowGuestsControl?: boolean;
          name?: string;
          fromId?: string;
          from?: string;
          data?: { sdp?: RTCSessionDescriptionInit; candidate?: RTCIceCandidateInit };
          queue?: Track[];
        };
        if (msg.type === 'pong') {
          this.jamLastPongAt = Date.now();
          if (typeof msg.t === 'number') {
            const rtt = Math.max(0, Math.min(3000, performance.now() - msg.t));
            this.jamRttMs = Math.round(rtt);
            const half = rtt / 2000;
            this.jamHalfRttSec = this.jamHalfRttSec > 0 ? this.jamHalfRttSec * 0.65 + half * 0.35 : half;
          }
          return;
        }
        if (msg.type === 'welcome' && msg.memberId) {
          this.jamMemberId = msg.memberId;
          this.jamIsHost = !!msg.isHost;
          if (this.jamIsHost && player.currentTrack) {
            this.sendJamStateNow();
          }
          return;
        }
        if (msg.type === 'kicked') {
          achievements.recordEvent('jam_kicked');
          this.leaveJam(true);
          player.showToast(`Тебя кикнули из Volna Jam${msg.by ? ` (${msg.by})` : ''}`);
          return;
        }
        if (msg.type === 'system' && msg.text) {
          player.showToast(msg.text);
          return;
        }
        if (msg.type === 'jam_voice_start') {
          this.jamSpeakerName = msg.name || 'Создатель 👑';
          if (this.jamSavedMusicVol === null) {
            const curVol = player.settings?.volume ?? 0.8;
            this.jamSavedMusicVol = curVol;
            player.setVolume(Math.max(0.05, curVol * 0.25));
          }
          return;
        }
        if (msg.type === 'jam_voice_stop') {
          this.jamSpeakerName = '';
          if (this.jamSavedMusicVol !== null) {
            player.setVolume(this.jamSavedMusicVol);
            this.jamSavedMusicVol = null;
          }
          const pc = this.jamVoicePcs.get(msg.fromId || '');
          if (pc) { try { pc.close(); } catch {} this.jamVoicePcs.delete(msg.fromId || ''); }
          if (this.jamRemoteAudio) {
            try { this.jamRemoteAudio.pause(); this.jamRemoteAudio.srcObject = null; this.jamRemoteAudio.remove(); } catch {}
            this.jamRemoteAudio = null;
          }
          return;
        }
        if (msg.type === 'jam_voice_signal' && msg.from && msg.data) {
          this.handleJamVoiceSignal(msg.from, msg.data);
          return;
        }
        if (msg.type === 'jam_relay_request' && (msg as { from?: string }).from) {
          void this.handleJamRelayRequest(String((msg as { from?: string }).from), String((msg as { trackKey?: string }).trackKey || ''));
          return;
        }
        if (msg.type === 'jam_relay_stop') {
          this.stopJamRelay(false);
          return;
        }
        if (msg.type === 'jam_relay_signal' && msg.from && msg.data) {
          void this.handleJamRelaySignal(msg.from, msg.data);
          return;
        }
        if (msg.type === 'chat_history' && Array.isArray(msg.messages)) {
          this.jamMessages = msg.messages;
        }
        if (msg.type === 'jam_queue' && Array.isArray(msg.queue)) {
          this.jamQueue = msg.queue;
        }
        if (Array.isArray(msg.queue)) {
          this.jamQueue = msg.queue;
        }
        if (msg.type === 'chat' && msg.message) {
          this.jamMessages = [...this.jamMessages.slice(-49), msg.message];
          if (!this.jamDrawerOpen || this.jamActiveTab !== 'chat') {
            this.jamUnread += 1;
          }
          if (msg.message.name !== (this.user?.username || '')) {
            notifications.push({
              kind: 'dm',
              title: `Чат Jam • ${msg.message.name}`,
              body: msg.message.text,
              actionLabel: 'Открыть',
              actionData: { jamChat: '1' },
            });
          }
        }
        if (msg.members) {
          this.jamMembers = msg.members;
          achievements.recordEvent('jam_members', msg.members.length);
          if (this.jamMemberId) {
            const me = msg.members.find((m) => m.id === this.jamMemberId);
            if (me) {
              const promoted = !this.jamIsHost && !!me.isHost;
              this.jamIsHost = !!me.isHost;
              if (promoted) {
                player.showToast('Ты стал хостом Volna Jam');
                if (player.currentTrack) this.sendJamStateNow();
              }
            }
          }
        }
        if (msg.allowGuestsControl !== undefined) {
          this.jamAllowGuestsControl = msg.allowGuestsControl;
        }
        if (msg.type === 'guest_control') {
          this.jamAllowGuestsControl = !!msg.allowGuestsControl;
          return;
        }
        if (msg.type === 'jam_action') {
          if (this.jamIsHost) {
            if (msg.action === 'next') void player.next(false);
            else if (msg.action === 'prev') player.prev();
          }
          return;
        }
        if (msg.type === 'state') {
          this.pendingRemoteState = { msg, recvMonoMs: performance.now() };
          void this.drainRemoteState();
        }
      } catch {}
    };

    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.clearJamTimers();
      const wasConnected = this.jamConnected;
      this.jamConnected = false;
      if (!this.jamManualLeave && this.jamCode === code) {
        this.jamReconnecting = true;
        const delay = this.jamBackoffMs;
        this.jamBackoffMs = Math.min(10_000, Math.floor(this.jamBackoffMs * 1.5));
        this.jamReconnectTimer = setTimeout(() => {
          if (!this.jamManualLeave && this.jamCode === code) {
            this.connectJam(code, this.jamIsHost, true);
          }
        }, delay);
      } else if (!wasConnected && !this.jamError) {
        this.jamError = 'Соединение с комнатой прервано';
      }
    };
  }

  private async drainRemoteState() {
    if (this.remoteApplyRunning) return;
    this.remoteApplyRunning = true;
    this.applyingRemote = true;
    try {
      while (this.pendingRemoteState) {
        const item = this.pendingRemoteState;
        this.pendingRemoteState = null;
        const msg = item.msg;
        if (typeof msg.seq === 'number') {
          if (msg.seq < this.jamLastSeq) continue;
          this.jamLastSeq = msg.seq;
        }
        if (!msg.track || !msg.track.id) continue;

        this.jamCurrentTrack = msg.track;
        const trackKey = `${msg.track.source}:${msg.track.id}`;
        const sameTrack =
          player.currentTrack?.id === msg.track.id &&
          player.currentTrack?.source === msg.track.source;
        const failedRecently = this.jamFailedKey === trackKey && Date.now() - this.jamFailedAt < 90_000;
        let loadedNewTrack = false;
        if (!sameTrack) {
          this.stopJamRelay(false);
          if (failedRecently) continue;
          await player.playTrack(msg.track, [msg.track], 0, false, false);
          loadedNewTrack = true;
          if (this.pendingRemoteState) continue;
          if (msg.isPlaying !== false && !player.isPlaying && !player.isLoadingTrack) {
            this.jamFailedKey = trackKey;
            this.jamFailedAt = Date.now();
            if (this.ws?.readyState === WebSocket.OPEN && !this.jamIsHost) {
              this.ws.send(JSON.stringify({ type: 'jam_relay_request', trackKey }));
            } else {
              player.showToast('Не удалось воспроизвести трек из Jam: войди в площадку или выбери другой источник');
            }
            continue;
          }
          this.jamFailedKey = '';
          if (msg.isPlaying === false) {
            await player.applyRemotePlayback(false);
          }
        } else if (failedRecently) {
          if (this.jamRelayRemoteAudio && typeof msg.isPlaying === 'boolean') {
            try {
              if (msg.isPlaying) void this.jamRelayRemoteAudio.play();
              else this.jamRelayRemoteAudio.pause();
            } catch {}
          }
          continue;
        }

        let targetSec = 0;
        if (typeof msg.positionSec === 'number') {
          const serverNow = msg.serverNowMs || Date.now();
          const serverElapsed = msg.isPlaying && msg.updatedAtMs
            ? Math.max(0, (serverNow - msg.updatedAtMs) / 1000)
            : 0;
          const localLoadSec = msg.isPlaying
            ? Math.max(0, (performance.now() - item.recvMonoMs) / 1000)
            : 0;
          const durSec = msg.track.duration_ms > 0 ? msg.track.duration_ms / 1000 : Infinity;
          targetSec = Math.max(
            0,
            Math.min(
              durSec,
              msg.positionSec + serverElapsed + localLoadSec + (msg.isPlaying ? this.jamHalfRttSec : 0)
            )
          );
        }

        const endedLocally = player.endedTrackKey === trackKey;
        if (endedLocally && targetSec > 3) continue;
        if (endedLocally && targetSec <= 3) player.endedTrackKey = '';

        if (typeof msg.positionSec === 'number') {
          const nowMs = performance.now();
          const expectedHostSec =
            this.jamLastRemoteAtMs > 0 && this.jamLastRemoteTargetSec >= 0
              ? this.jamLastRemoteTargetSec + (msg.isPlaying ? (nowMs - this.jamLastRemoteAtMs) / 1000 : 0)
              : targetSec;
          const isExplicitSeek =
            !loadedNewTrack &&
            this.jamLastRemoteAtMs > 0 &&
            Math.abs(targetSec - expectedHostSec) > 1.5;
          const threshold = loadedNewTrack || isExplicitSeek ? 0.35 : 0.65;
          const sinceSeek = Date.now() - this.jamLastCorrectiveSeekAt;
          const localSec = this.getLocalPlaybackSec();
          if (
            Math.abs(localSec - targetSec) > threshold &&
            (loadedNewTrack || isExplicitSeek || sinceSeek > 3000)
          ) {
            this.jamLastCorrectiveSeekAt = Date.now();
            await player.seekRemote(targetSec);
          }
          this.jamLastRemoteTargetSec = targetSec;
          this.jamLastRemoteAtMs = nowMs;
        }
        if (typeof msg.isPlaying === 'boolean' && !player.isLoadingTrack) {
          await player.applyRemotePlayback(msg.isPlaying);
        }
      }
    } finally {
      this.remoteApplyRunning = false;
      this.applyingRemote = false;
    }
  }

  private getLocalPlaybackSec(): number {
    let pos = player.telemetry.position_sec;
    if (player.isPlaying && player.telemetryUpdatedAt > 0) {
      const dt = Math.max(0, Math.min(0.5, (performance.now() - player.telemetryUpdatedAt) / 1000));
      pos += dt;
    }
    return Math.max(0, pos);
  }

  private sendJamStateNow() {
    if (this.applyingRemote) return;
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    if (!this.jamIsHost && !this.jamAllowGuestsControl) return;
    const t = player.currentTrack;
    const compactTrack: Track | null = t
      ? {
          id: t.id,
          source: t.source,
          title: t.title,
          version: t.version,
          artists: t.artists.slice(0, 6),
          album: t.album ? { id: t.album.id, title: t.album.title } : undefined,
          cover_url: t.cover_url,
          duration_ms: t.duration_ms,
          explicit: t.explicit,
          available: t.available,
          share_url: t.share_url,
          fckcensor_applied: !!t.fckcensor_applied,
        }
      : null;
    if (compactTrack) this.jamCurrentTrack = compactTrack;
    this.lastJamSentKey = `${compactTrack?.source ?? ''}:${compactTrack?.id ?? ''}:${player.isPlaying}`;
    this.ws.send(
      JSON.stringify({
        type: 'sync_state',
        track: compactTrack,
        isPlaying: player.isPlaying,
        positionSec: this.getLocalPlaybackSec(),
      })
    );
  }

  sendJamAction(action: 'next' | 'prev') {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    if (!this.jamIsHost && !this.jamAllowGuestsControl) return;
    this.ws.send(JSON.stringify({ type: 'jam_action', action }));
  }

  pushJamState(immediate = false) {
    if (this.applyingRemote) return;
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    if (!this.jamIsHost && !this.jamAllowGuestsControl) return;
    const key = `${player.currentTrack?.source ?? ''}:${player.currentTrack?.id ?? ''}:${player.isPlaying}`;
    if (immediate || key !== this.lastJamSentKey) {
      if (this.jamPushThrottleTimer) {
        clearTimeout(this.jamPushThrottleTimer);
        this.jamPushThrottleTimer = null;
      }
      this.sendJamStateNow();
      return;
    }
    if (this.jamPushThrottleTimer) return;
    this.jamPushThrottleTimer = setTimeout(() => {
      this.jamPushThrottleTimer = null;
      this.sendJamStateNow();
    }, 180);
  }

  setJamMusicVolume(v: number) {
    const vol = Math.max(0, Math.min(1, v));
    if (this.jamRelayRemoteAudio) {
      this.jamRelayRemoteAudio.volume = vol;
    }
  }

  setJamGuestControl(allow: boolean) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN || !this.jamIsHost) return;
    this.jamAllowGuestsControl = allow;
    if (allow) achievements.recordEvent('jam_democracy');
    this.ws.send(JSON.stringify({ type: 'set_guest_control', allowGuestsControl: allow }));
  }

  sendJamChat(text: string) {
    const clean = text.trim().slice(0, 300);
    if (!clean || !this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    this.ws.send(JSON.stringify({ type: 'chat', text: clean }));
    achievements.recordEvent('jam_chat');
  }

  kickJamMember(memberId: string) {
    if (!memberId || !this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    this.ws.send(JSON.stringify({ type: 'kick', memberId }));
    achievements.recordEvent('jam_kick');
  }

  private playCallRingtone() {
    try {
      const ctx = new AudioContext();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = 'sine';
      gain.gain.value = 0.08;
      osc.connect(gain);
      gain.connect(ctx.destination);
      const t0 = ctx.currentTime;
      osc.frequency.setValueAtTime(523.25, t0);
      osc.frequency.setValueAtTime(659.25, t0 + 0.16);
      osc.frequency.setValueAtTime(783.99, t0 + 0.32);
      osc.start(t0);
      osc.stop(t0 + 0.52);
    } catch {}
  }

  declineIncomingCall() {
    const call = this.incomingCall;
    this.incomingCall = null;
    if (call && this.token) {
      this.req(`/voice/${encodeURIComponent(call.roomId)}/decline`, { method: 'POST' }).catch(() => {});
    }
  }

  setCallVolume(v: number) {
    this.callVolume = Math.max(0, Math.min(1, v));
    if (this.callAudioEl) {
      this.callAudioEl.volume = this.callVolume;
    }
  }

  private async getVoiceIceConfig(): Promise<RTCConfiguration> {
    if (this.cachedVoiceIce) return this.cachedVoiceIce;
    const fallback: RTCConfiguration = {
      iceServers: [{ urls: 'stun:91.186.214.184:3478' }, { urls: 'stun:stun.l.google.com:19302' }],
    };
    try {
      const r = await fetch(`${this.apiUrl}/voice/ice-config`, {
        headers: this.token ? { Authorization: `Bearer ${this.token}` } : {},
      });
      const d = (await r.json().catch(() => null)) as { iceServers?: RTCIceServer[] } | null;
      if (d && Array.isArray(d.iceServers) && d.iceServers.length > 0) {
        this.cachedVoiceIce = { iceServers: d.iceServers };
        return this.cachedVoiceIce;
      }
    } catch {}
    return fallback;
  }

  async acceptIncomingCall() {
    const call = this.incomingCall;
    if (!call || !this.token) return;
    this.incomingCall = null;
    this.endActiveCall();

    if (player.isPlaying) {
      this.callWasPlaying = true;
      player.togglePlay();
    } else {
      this.callWasPlaying = false;
    }

    try {
      this.callStream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
        video: false,
      });
    } catch (e) {
      player.showToast(`Нет доступа к микрофону: ${String(e)}`);
      return;
    }

    this.activeCall = { roomId: call.roomId, callerName: call.callerName, muted: false, connected: false };
    this.callPendingIce = [];
    const wsUrl = `${this.apiUrl.replace(/^http/, 'ws')}/voice/${encodeURIComponent(call.roomId)}/ws?token=${encodeURIComponent(this.token)}`;
    const ws = new WebSocket(wsUrl);
    this.callWs = ws;
    ws.onopen = () => {
      if (this.callPingTimer) clearInterval(this.callPingTimer);
      this.callPingTimer = setInterval(() => {
        if (ws.readyState === WebSocket.OPEN) {
          try { ws.send(JSON.stringify({ type: 'ping', t: Date.now() })); } catch {}
        }
      }, 15000);
    };

    const iceCfg = await this.getVoiceIceConfig();
    const setupPc = async (peerId: string, initiator: boolean) => {
      if (this.callPc) { try { this.callPc.close(); } catch {} }
      const pc = new RTCPeerConnection(iceCfg);
      this.callPc = pc;
      if (this.callStream) {
        for (const tr of this.callStream.getTracks()) pc.addTrack(tr, this.callStream);
      }
      pc.onicecandidate = (ev) => {
        if (ev.candidate && ws.readyState === WebSocket.OPEN) {
          ws.send(JSON.stringify({ type: 'signal', to: peerId, data: { candidate: ev.candidate } }));
        }
      };
      pc.onconnectionstatechange = () => {
        if (pc.connectionState === 'connected' && this.activeCall && !this.activeCall.connected) {
          this.activeCall = { ...this.activeCall, connected: true };
          if (!this.callStartedAt) this.callStartedAt = Date.now();
        } else if (pc.connectionState === 'failed') {
          player.showToast('Не удалось установить голосовое соединение (ICE failed)');
        }
      };
      pc.ontrack = (ev) => {
        const existing = this.callRemoteStream ? this.callRemoteStream.getTracks() : [];
        const tracks = existing.some((t) => t.id === ev.track.id) ? existing : [...existing, ev.track];
        this.callRemoteStream = new MediaStream(tracks);
        if (ev.track.kind === 'video') {
          this.callHasVideo = true;
          ev.track.onended = () => {
            this.callHasVideo = this.callRemoteStream
              ? this.callRemoteStream.getVideoTracks().some((t) => t.readyState === 'live')
              : false;
          };
        }
        if (!this.callAudioEl) {
          this.callAudioEl = document.createElement('audio');
          this.callAudioEl.autoplay = true;
          this.callAudioEl.style.display = 'none';
          document.body.appendChild(this.callAudioEl);
        }
        this.callAudioEl.volume = this.callVolume;
        this.callAudioEl.srcObject = this.callRemoteStream;
        this.callAudioEl.play().catch(() => {});
        if (this.activeCall && !this.activeCall.connected) {
          this.activeCall = { ...this.activeCall, connected: true };
        }
        if (!this.callStartedAt) this.callStartedAt = Date.now();
      };
      if (initiator) {
        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);
        ws.send(JSON.stringify({ type: 'signal', to: peerId, data: { sdp: pc.localDescription } }));
      }
      return pc;
    };

    ws.onmessage = async (ev) => {
      try {
        const msg = JSON.parse(String(ev.data)) as { type?: string; cam?: boolean; peers?: { peerId: string }[]; from?: string; data?: { sdp?: RTCSessionDescriptionInit; candidate?: RTCIceCandidateInit } };
        if (msg.type === 'voice_welcome' && Array.isArray(msg.peers) && msg.peers.length > 0) {
          await setupPc(msg.peers[0].peerId, true);
        } else if (msg.type === 'voice_state' && typeof msg.cam === 'boolean') {
          this.callHasVideo = msg.cam;
        } else if (msg.type === 'voice_peer_left') {
          this.endActiveCall();
          player.showToast('Звонок завершён');
        } else if (msg.type === 'signal' && msg.from && msg.data) {
          if (!this.callPc) await setupPc(msg.from, false);
          const pc = this.callPc!;
          if (msg.data.sdp) {
            await pc.setRemoteDescription(new RTCSessionDescription(msg.data.sdp));
            for (const c of this.callPendingIce) {
              await pc.addIceCandidate(new RTCIceCandidate(c)).catch(() => {});
            }
            this.callPendingIce = [];
            if (msg.data.sdp.type === 'offer') {
              const ans = await pc.createAnswer();
              await pc.setLocalDescription(ans);
              ws.send(JSON.stringify({ type: 'signal', to: msg.from, data: { sdp: pc.localDescription } }));
            }
          } else if (msg.data.candidate) {
            if (pc.remoteDescription) {
              await pc.addIceCandidate(new RTCIceCandidate(msg.data.candidate)).catch(() => {});
            } else {
              this.callPendingIce.push(msg.data.candidate);
            }
          }
        }
      } catch {}
    };
    ws.onclose = () => {
      if (this.callWs === ws) this.endActiveCall();
    };
  }

  toggleCallMute() {
    if (!this.activeCall || !this.callStream) return;
    const muted = !this.activeCall.muted;
    this.callStream.getAudioTracks().forEach((t) => (t.enabled = !muted));
    this.activeCall = { ...this.activeCall, muted };
    if (this.callWs?.readyState === WebSocket.OPEN) {
      this.callWs.send(JSON.stringify({ type: 'voice_state', muted }));
    }
  }

  endActiveCall() {
    if (this.callPingTimer) { clearInterval(this.callPingTimer); this.callPingTimer = null; }
    if (this.callWs) { try { this.callWs.close(); } catch {} this.callWs = null; }
    if (this.callPc) { try { this.callPc.close(); } catch {} this.callPc = null; }
    if (this.callStream) { this.callStream.getTracks().forEach((t) => t.stop()); this.callStream = null; }
    if (this.callAudioEl) {
      try { this.callAudioEl.pause(); this.callAudioEl.srcObject = null; this.callAudioEl.remove(); } catch {}
      this.callAudioEl = null;
    }
    this.callPendingIce = [];
    this.callRemoteStream = null;
    this.callHasVideo = false;
    this.callStartedAt = 0;
    this.activeCall = null;
    if (this.callWasPlaying) {
      this.callWasPlaying = false;
      if (!player.isPlaying && player.currentTrack) player.togglePlay();
    }
  }

  clearJamUnread() {
    this.jamUnread = 0;
  }

  clearTicketUnread() {
    this.ticketUnread = 0;
  }

  async loadTickets() {
    if (!this.token) {
      this.tickets = [];
      return;
    }
    this.loadingTickets = true;
    try {
      const res = await this.req<{ tickets: SupportTicket[] }>('/support/tickets');
      this.tickets = res.tickets || [];
    } catch {} finally {
      this.loadingTickets = false;
    }
  }

  async openTicket(ticketId: string) {
    if (!this.token) return;
    this.ticketUnread = 0;
    try {
      const res = await this.req<{ ticket: SupportTicket; messages: TicketMessage[] }>(
        `/support/tickets/${encodeURIComponent(ticketId)}/messages`
      );
      this.activeTicket = res.ticket;
      this.activeTicketMessages = res.messages || [];
      this.ticketUnread = 0;
    } catch (e) {
      player.showToast(`Тикет: ${String(e)}`);
    }
  }

  async sendTicketMessage(ticketId: string, text: string) {
    const clean = text.trim().slice(0, 1500);
    if (!clean || !this.token) return;
    const res = await this.req<{ ok: boolean; message: TicketMessage }>(
      `/support/tickets/${encodeURIComponent(ticketId)}/messages`,
      { method: 'POST', body: JSON.stringify({ text: clean }) }
    );
    if (res.message && !this.activeTicketMessages.some((m) => m.id === res.message.id)) {
      this.activeTicketMessages = [...this.activeTicketMessages, res.message];
    }
    achievements.recordEvent('ticket_message');
  }

  async closeTicket(ticketId: string) {
    if (!this.token) return;
    await this.req(`/support/tickets/${encodeURIComponent(ticketId)}/close`, { method: 'POST' });
    achievements.recordEvent('ticket_close');
    this.tickets = this.tickets.map((t) => (t.id === ticketId ? { ...t, status: 'closed' } : t));
    if (this.activeTicket?.id === ticketId) {
      this.activeTicket = { ...this.activeTicket, status: 'closed' };
    }
    player.showToast('Тикет закрыт');
  }

  async submitBugReport(payload: { category: string; message: string; contact: string; screenshots?: string[] }) {
    achievements.recordEvent('bug_report');
    const plats = [
      player.account ? 'ЯМ' : '',
      player.spAccount ? 'Spotify' : '',
      player.scAccount ? 'SoundCloud' : '',
    ].filter(Boolean).join(', ') || 'нет';
    const track = player.currentTrack
      ? `${player.currentTrack.artists.map((a) => a.name).join(', ')} — ${player.currentTrack.title} (${player.currentTrack.source})`
      : '';
    return this.req<{ ok: boolean; id: string; notified: number }>('/support/report', {
      method: 'POST',
      body: JSON.stringify({
        category: payload.category,
        message: payload.message,
        contact: payload.contact,
        screenshots: payload.screenshots || [],
        version: __APP_VERSION__,
        meta: {
          platforms: plats,
          dpi: player.settings?.dpi_bypass_enabled ?? true,
          track,
        },
      }),
    });
  }

  private async handleJamVoiceSignal(fromId: string, data: { sdp?: RTCSessionDescriptionInit; candidate?: RTCIceCandidateInit }) {
    try {
      let pc = this.jamVoicePcs.get(fromId);
      if (!pc) {
        const iceCfg = await this.getVoiceIceConfig();
        pc = new RTCPeerConnection(iceCfg);
        this.jamVoicePcs.set(fromId, pc);
        pc.onicecandidate = (e) => {
          if (e.candidate && this.ws?.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify({ type: 'jam_voice_signal', to: fromId, data: { candidate: e.candidate } }));
          }
        };
        pc.ontrack = (e) => {
          const stream = e.streams?.[0] || new MediaStream([e.track]);
          if (this.jamRemoteAudio) {
            try { this.jamRemoteAudio.pause(); this.jamRemoteAudio.srcObject = null; this.jamRemoteAudio.remove(); } catch {}
          }
          const audio = document.createElement('audio');
          audio.srcObject = stream;
          audio.autoplay = true;
          audio.volume = 1.0;
          audio.style.display = 'none';
          document.body.appendChild(audio);
          audio.play().catch(() => {});
          this.jamRemoteAudio = audio;
        };
      }
      if (data.sdp) {
        await pc.setRemoteDescription(new RTCSessionDescription(data.sdp));
        const pend = this.jamVoicePendingIce.get(fromId) || [];
        for (const c of pend) {
          try { await pc.addIceCandidate(new RTCIceCandidate(c)); } catch {}
        }
        this.jamVoicePendingIce.delete(fromId);
        if (data.sdp.type === 'offer') {
          const ans = await pc.createAnswer();
          await pc.setLocalDescription(ans);
          if (this.ws?.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify({ type: 'jam_voice_signal', to: fromId, data: { sdp: pc.localDescription } }));
          }
        }
      } else if (data.candidate) {
        if (pc.remoteDescription) {
          try { await pc.addIceCandidate(new RTCIceCandidate(data.candidate)); } catch {}
        } else {
          const arr = this.jamVoicePendingIce.get(fromId) || [];
          arr.push(data.candidate);
          this.jamVoicePendingIce.set(fromId, arr);
        }
      }
    } catch {}
  }

  async toggleJamCreatorMic() {
    if (this.jamMicOn) {
      this.stopJamCreatorMic();
      return;
    }
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true },
      });
      const iceCfg = await this.getVoiceIceConfig();
      this.jamMicStream = stream;
      this.jamMicOn = true;
      this.ws.send(JSON.stringify({ type: 'jam_voice_start' }));
      if (this.jamMembers.length <= 1) {
        player.showToast('🎙️ Микрофон включён (в комнате пока никого нет кроме тебя)');
      }
      for (const m of this.jamMembers) {
        if (!m.id || m.id === this.jamMemberId) continue;
        const pc = new RTCPeerConnection(iceCfg);
        this.jamVoicePcs.set(m.id, pc);
        for (const tr of stream.getTracks()) pc.addTrack(tr, stream);
        pc.onicecandidate = (e) => {
          if (e.candidate && this.ws?.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify({ type: 'jam_voice_signal', to: m.id, data: { candidate: e.candidate } }));
          }
        };
        const offer = await pc.createOffer();
        await pc.setLocalDescription(offer);
        this.ws.send(JSON.stringify({ type: 'jam_voice_signal', to: m.id, data: { sdp: pc.localDescription } }));
      }
      player.showToast('🎙️ Микрофон включён для всего джема');
    } catch (e) {
      this.stopJamCreatorMic();
      player.showToast(`Не удалось включить микрофон: ${String(e)}`);
    }
  }

  stopJamCreatorMic() {
    const wasOn = this.jamMicOn;
    this.jamMicOn = false;
    if (this.jamMicStream) {
      this.jamMicStream.getTracks().forEach((t) => t.stop());
      this.jamMicStream = null;
    }
    for (const pc of this.jamVoicePcs.values()) {
      try { pc.close(); } catch {}
    }
    this.jamVoicePcs.clear();
    this.jamVoicePendingIce.clear();
    if (wasOn && this.ws?.readyState === WebSocket.OPEN) {
      try { this.ws.send(JSON.stringify({ type: 'jam_voice_stop' })); } catch {}
      player.showToast('🔇 Микрофон выключен');
    }
  }

  addToJamQueue(track: Track) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    const compact: Track = {
      id: track.id,
      source: track.source,
      title: track.title,
      version: track.version,
      artists: track.artists.slice(0, 4),
      album: track.album ? { id: track.album.id, title: track.album.title } : undefined,
      cover_url: track.cover_url,
      duration_ms: track.duration_ms,
      explicit: track.explicit,
      available: track.available,
      share_url: track.share_url,
      fckcensor_applied: !!track.fckcensor_applied,
    };
    this.ws.send(JSON.stringify({ type: 'jam_queue_add', track: compact }));
    player.showToast(`Добавлено в очередь Jam: ${track.title}`);
  }

  removeFromJamQueue(index: number) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    this.ws.send(JSON.stringify({ type: 'jam_queue_remove', index }));
  }

  playFromJamQueue(index: number) {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    this.ws.send(JSON.stringify({ type: 'jam_queue_play', index }));
  }

  clearJamQueue() {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    this.ws.send(JSON.stringify({ type: 'jam_queue_clear' }));
  }

  private boostMusicOpusSdp(sdp: string): string {
    try {
      const m = sdp.match(/a=rtpmap:(\d+)\s+opus\/48000\/2/i);
      if (!m) return sdp;
      const pt = m[1];
      const re = new RegExp(`(a=fmtp:${pt}\\s+[^\\r\\n]+)`, 'i');
      if (re.test(sdp)) {
        return sdp.replace(re, '$1;stereo=1;sprop-stereo=1;maxaveragebitrate=256000;useinbandfec=1');
      }
      return sdp.replace(m[0], `${m[0]}\r\na=fmtp:${pt} stereo=1;sprop-stereo=1;maxaveragebitrate=256000;useinbandfec=1`);
    } catch {
      return sdp;
    }
  }

  private async handleJamRelayRequest(fromId: string, trackKey: string) {
    if (!this.jamIsHost || !this.ws || this.ws.readyState !== WebSocket.OPEN) return;
    try {
      if (!this.jamRelayDest || this.jamRelayTrackKey !== trackKey) {
        this.stopJamRelay(false);
        this.jamRelayTrackKey = trackKey;
        const b64 = await invoke<string>('get_cached_track_audio_b64', { trackKey });
        const bin = atob(b64);
        const bytes = new Uint8Array(bin.length);
        for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
        const AC = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
        const ctx = new AC();
        this.jamRelayAudioCtx = ctx;
        const decoded = await ctx.decodeAudioData(bytes.buffer.slice(0));
        const dest = ctx.createMediaStreamDestination();
        const src = ctx.createBufferSource();
        src.buffer = decoded;
        src.connect(dest);
        const offset = Math.max(0, Math.min(decoded.duration - 0.5, player.telemetry.position_sec || 0));
        src.start(0, offset);
        this.jamRelaySource = src;
        this.jamRelayDest = dest;
      }
      const oldPc = this.jamRelayPcs.get(fromId);
      if (oldPc) { try { oldPc.close(); } catch {} }
      const iceCfg = await this.getVoiceIceConfig();
      const pc = new RTCPeerConnection(iceCfg);
      this.jamRelayPcs.set(fromId, pc);
      for (const tr of this.jamRelayDest.stream.getTracks()) {
        pc.addTrack(tr, this.jamRelayDest.stream);
      }
      pc.onicecandidate = (e) => {
        if (e.candidate && this.ws?.readyState === WebSocket.OPEN) {
          this.ws.send(JSON.stringify({ type: 'jam_relay_signal', to: fromId, data: { candidate: e.candidate } }));
        }
      };
      const offer = await pc.createOffer();
      const hdSdp = this.boostMusicOpusSdp(offer.sdp || '');
      await pc.setLocalDescription({ type: offer.type, sdp: hdSdp });
      this.ws.send(JSON.stringify({ type: 'jam_relay_signal', to: fromId, data: { sdp: pc.localDescription } }));
    } catch {}
  }

  private async handleJamRelaySignal(fromId: string, data: { sdp?: RTCSessionDescriptionInit; candidate?: RTCIceCandidateInit }) {
    try {
      let pc = this.jamRelayPcs.get(fromId);
      if (!pc) {
        const iceCfg = await this.getVoiceIceConfig();
        pc = new RTCPeerConnection(iceCfg);
        this.jamRelayPcs.set(fromId, pc);
        pc.onicecandidate = (e) => {
          if (e.candidate && this.ws?.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify({ type: 'jam_relay_signal', to: fromId, data: { candidate: e.candidate } }));
          }
        };
        pc.ontrack = (e) => {
          const stream = e.streams?.[0] || new MediaStream([e.track]);
          if (this.jamRelayRemoteAudio) {
            try { this.jamRelayRemoteAudio.pause(); this.jamRelayRemoteAudio.srcObject = null; this.jamRelayRemoteAudio.remove(); } catch {}
          }
          const audio = document.createElement('audio');
          audio.srcObject = stream;
          audio.autoplay = true;
          audio.volume = player.settings?.volume ?? 0.8;
          audio.style.display = 'none';
          document.body.appendChild(audio);
          audio.play().catch(() => {});
          this.jamRelayRemoteAudio = audio;
          this.jamRelayActive = true;
          player.showToast('🎧 Стрим от хоста (Opus HD)');
        };
      }
      if (data.sdp) {
        await pc.setRemoteDescription(new RTCSessionDescription(data.sdp));
        const pend = this.jamRelayPendingIce.get(fromId) || [];
        for (const c of pend) {
          try { await pc.addIceCandidate(new RTCIceCandidate(c)); } catch {}
        }
        this.jamRelayPendingIce.delete(fromId);
        if (data.sdp.type === 'offer') {
          const ans = await pc.createAnswer();
          const hdSdp = this.boostMusicOpusSdp(ans.sdp || '');
          await pc.setLocalDescription({ type: ans.type, sdp: hdSdp });
          if (this.ws?.readyState === WebSocket.OPEN) {
            this.ws.send(JSON.stringify({ type: 'jam_relay_signal', to: fromId, data: { sdp: pc.localDescription } }));
          }
        }
      } else if (data.candidate) {
        if (pc.remoteDescription) {
          try { await pc.addIceCandidate(new RTCIceCandidate(data.candidate)); } catch {}
        } else {
          const arr = this.jamRelayPendingIce.get(fromId) || [];
          arr.push(data.candidate);
          this.jamRelayPendingIce.set(fromId, arr);
        }
      }
    } catch {}
  }

  stopJamRelay(notify = true) {
    this.jamRelayActive = false;
    this.jamRelayTrackKey = '';
    if (this.jamRelaySource) {
      try { this.jamRelaySource.stop(); } catch {}
      this.jamRelaySource = null;
    }
    this.jamRelayDest = null;
    if (this.jamRelayAudioCtx) {
      try { this.jamRelayAudioCtx.close(); } catch {}
      this.jamRelayAudioCtx = null;
    }
    if (this.jamRelayRemoteAudio) {
      try { this.jamRelayRemoteAudio.pause(); this.jamRelayRemoteAudio.srcObject = null; this.jamRelayRemoteAudio.remove(); } catch {}
      this.jamRelayRemoteAudio = null;
    }
    for (const pc of this.jamRelayPcs.values()) {
      try { pc.close(); } catch {}
    }
    this.jamRelayPcs.clear();
    this.jamRelayPendingIce.clear();
    if (notify && this.ws?.readyState === WebSocket.OPEN) {
      try { this.ws.send(JSON.stringify({ type: 'jam_relay_stop' })); } catch {}
    }
  }

  leaveJam(silent = false, fromSync = false) {
    this.stopJamCreatorMic();
    this.stopJamRelay(false);
    if (this.jamRemoteAudio) {
      try { this.jamRemoteAudio.pause(); this.jamRemoteAudio.srcObject = null; } catch {}
      this.jamRemoteAudio = null;
    }
    this.jamSpeakerName = '';
    this.jamManualLeave = !fromSync;
    this.clearJamTimers();
    this.pendingRemoteState = null;
    this.remoteApplyRunning = false;
    this.applyingRemote = false;
    this.jamLastSeq = 0;
    this.jamLastRemoteTargetSec = -1;
    this.jamLastRemoteAtMs = 0;
    if (this.ws) {
      try { this.ws.close(); } catch {}
      this.ws = null;
    }
    this.jamCode = null;
    this.jamConnected = false;
    this.jamReconnecting = false;
    this.jamRttMs = 0;
    this.jamHalfRttSec = 0;
    this.jamMemberId = '';
    this.jamError = '';
    this.jamIsHost = false;
    this.jamMembers = [];
    this.jamMessages = [];
    this.jamQueue = [];
    this.jamUnread = 0;
    this.jamActiveTab = 'members';
    this.jamDrawerOpen = false;
    this.sendLiveJamStatus(null, !silent && !fromSync);
    if (!silent && !fromSync) {
      this.req('/me/jam', { method: 'POST', body: JSON.stringify({ code: null }) }).catch(() => {});
    }
    invoke('set_discord_rpc_jam', { jamUrl: null }).catch(() => {});
    if (!silent) player.showToast('Вы вышли из Volna Jam');
  }

  toggleChats(force?: boolean) {
    const next = force !== undefined ? force : !this.chatsOpen;
    this.chatsOpen = next;
    if (next && this.token) {
      this.loadFriends();
    }
  }

  async openDm(u: { id: string; username: string; avatar_url?: string }) {
    if (!this.token || !u?.id) return;
    this.chatsOpen = true;
    this.activeDmUser = { id: u.id, username: u.username, avatar_url: u.avatar_url || '' };
    if (this.dmUnreadByUser[u.id]) {
      const next = { ...this.dmUnreadByUser };
      delete next[u.id];
      this.dmUnreadByUser = next;
    }
    this.dmLoading = true;
    this.dmMessages = [];
    try {
      const data = await this.req<{ messages?: Array<{ id: string; from_id: string; from_name?: string; from_avatar?: string; to_id: string; text: string; created_at: number }> }>(`/dm/${encodeURIComponent(u.id)}`);
      if (Array.isArray(data.messages) && this.activeDmUser?.id === u.id) {
        this.dmMessages = data.messages;
        const last = data.messages[data.messages.length - 1];
        if (last) {
          this.dmLastByUser = {
            ...this.dmLastByUser,
            [u.id]: { text: last.text, created_at: last.created_at },
          };
        }
      }
    } catch {
      player.showToast('Не удалось загрузить сообщения');
    } finally {
      this.dmLoading = false;
    }
  }

  closeDm() {
    this.activeDmUser = null;
    this.dmMessages = [];
  }

  async sendDm(text: string): Promise<boolean> {
    const clean = text.trim();
    const target = this.activeDmUser;
    if (!clean || !target || !this.token) return false;
    try {
      const data = await this.req<{ ok?: boolean; message?: { id: string; from_id: string; from_name?: string; from_avatar?: string; to_id: string; text: string; created_at: number } }>(`/dm/${encodeURIComponent(target.id)}`, {
        method: 'POST',
        body: JSON.stringify({ text: clean }),
      });
      if (data.message && !this.dmMessages.some((x) => x.id === data.message!.id)) {
        this.dmMessages = [...this.dmMessages, data.message];
        this.dmLastByUser = {
          ...this.dmLastByUser,
          [target.id]: { text: data.message.text, created_at: data.message.created_at },
        };
      }
      return true;
    } catch (e) {
      player.showToast(e instanceof Error ? e.message : 'Не удалось отправить сообщение');
      return false;
    }
  }

  async sendDmSticker(stickerId: string): Promise<boolean> {
    const encoded = encodeStickerMessage(stickerId);
    if (!encoded) return false;
    return this.sendDm(encoded);
  }

  async sendDmTrack(track: Track): Promise<boolean> {
    const encoded = encodeTrackMessage(track);
    return this.sendDm(encoded);
  }

  async loadLeaderboard() {
    this.loadingLeaderboard = true;
    try {
      const d = await this.req<{
        month: string;
        top_month: Array<{ id: string; username: string; avatar_url: string; month_seconds: number; total_seconds: number; liked_count: number; custom_badges?: CustomBadge[] }>;
        top_likes: Array<{ id: string; username: string; avatar_url: string; month_seconds: number; total_seconds: number; liked_count: number; custom_badges?: CustomBadge[] }>;
      }>('/leaderboard');
      this.leaderboard = d;
    } catch {
    } finally {
      this.loadingLeaderboard = false;
    }
  }

  async resumeFromMobile() {
    const mp = this.mobilePlayback;
    if (!mp?.track) return;
    await player.playTrack(mp.track, [mp.track], 0, false);
    if (typeof mp.positionSec === 'number' && mp.positionSec > 2) {
      setTimeout(() => {
        player.seek(mp.positionSec).catch(() => {});
      }, 600);
    }
    this.mobilePlayback = null;
    player.showToast('Продолжаем трек с телефона');
  }
}

export const cloud = new CloudStore();
