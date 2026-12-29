<script lang="ts">
  import { onMount } from 'svelte';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import {
    Users,
    Radio,
    Plus,
    Heart,
    Play,
    BookmarkPlus,
    Search,
    Send,
    Mail,
    MessageSquare,
    LogOut,
    Settings2,
    Trash2,
    Edit3,
    UserPlus,
    UserCheck,
    ArrowLeft,
    RefreshCw,
    Upload,
    Check,
    X,
    Clock,
    Copy,
  } from 'lucide-svelte';
  import { player, formatDurationReadable } from '../stores/player.svelte';
  import { cloud } from '../stores/cloud.svelte';
  import { ACHIEVEMENTS, achievements, type AchievementDef } from '../stores/achievements.svelte';
  import TrackRow from '../components/TrackRow.svelte';

  const achById = new Map<string, AchievementDef>(ACHIEVEMENTS.map((a) => [a.id, a]));
  let dmText = $state('');
  async function handleSendDm() {
    if (!dmText.trim()) return;
    const txt = dmText;
    dmText = '';
    const ok = await cloud.sendDm(txt);
    if (!ok) dmText = txt;
  }
  function resolveEquipped(ids?: string[]): AchievementDef[] {
    if (!Array.isArray(ids)) return [];
    const out: AchievementDef[] = [];
    for (const id of ids) {
      const def = achById.get(id);
      if (def) out.push(def);
    }
    return out;
  }

  let subTab = $state<'popular' | 'recommended' | 'new' | 'people' | 'leaderboard'>('popular');
  let searchQ = $state('');
  let tagFilter = $state('');
  let peopleQ = $state('');
  let jamInput = $state('');
  let serverOpen = $state(false);
  let serverInput = $state(cloud.apiUrl);
  let avatarPreview = $state<{ url: string; name: string } | null>(null);

  // Auth modal
  let authOpen = $state(false);
  let authMode = $state<'login' | 'register'>('login');

  $effect(() => {
    if (authOpen && cloud.user) {
      authOpen = false;
    }
    if (linkEmailOpen && cloud.user?.has_email) {
      linkEmailOpen = false;
    }
  });
  let email = $state('');
  let password = $state('');
  let username = $state('');
  let regGender = $state<'male' | 'female'>('male');
  let authErr = $state('');

  // Publish modal
  let pubOpen = $state(false);
  let pubPlaylistId = $state('');
  let pubDesc = $state('');
  let pubTags = $state('');
  let pubCover = $state('');
  let pubBusy = $state(false);

  // Edit profile & account linking modal
  let editOpen = $state(false);
  let editTab = $state<'main' | 'badges' | 'links'>('main');
  let editName = $state('');
  let editAvatar = $state('');
  let editGender = $state<'male' | 'female' | ''>('');
  let editLikedPublic = $state(true);
  let editHiddenBadges = $state<string[]>([]);
  let editEquippedBadges = $state<string[]>([]);
  let editAchSearch = $state('');
  let editBusy = $state(false);
  let editErr = $state('');
  let linkEmailInput = $state('');
  let linkPassInput = $state('');
  let linkEmailOpen = $state(false);
  let deleteAccOpen = $state(false);
  let deleteAccConfirm = $state('');
  let deleteAccBusy = $state(false);
  let confirmRemoveFriend = $state<{ id: string; username: string } | null>(null);

  const linkedProvidersCount = $derived(
    (cloud.user?.has_telegram ? 1 : 0) +
      (cloud.user?.has_discord ? 1 : 0) +
      (cloud.user?.has_email ? 1 : 0)
  );

  const unlockedAchList = $derived.by(() => {
    const q = editAchSearch.trim().toLowerCase();
    return ACHIEVEMENTS.filter((a) => {
      if (!achievements.unlocked[a.id]) return false;
      if (!q) return true;
      return `${a.title} ${a.badgeLabel} ${a.desc}`.toLowerCase().includes(q);
    });
  });

  const visiblePlaylists = $derived(
    subTab === 'recommended' ? cloud.recommendedPlaylists : cloud.playlists
  );

  onMount(() => {
    cloud.loadPlaylists('popular');
    if (cloud.token) {
      cloud.loadFriends();
    }
  });

  function switchTab(next: 'popular' | 'recommended' | 'new' | 'people' | 'leaderboard') {
    subTab = next;
    if (next === 'recommended') cloud.loadRecommended();
    else if (next === 'leaderboard') cloud.loadLeaderboard();
    else if (next === 'people') {
      cloud.searchUsers(peopleQ);
      if (cloud.token) cloud.loadFriends();
    } else cloud.loadPlaylists(next, searchQ, tagFilter);
  }
  let lbMode = $state<'month' | 'likes'>('month');

  async function shareFriendInvite() {
    if (!cloud.user) return;
    const url = `${cloud.apiUrl}/invite/${cloud.user.id}`;
    try {
      await writeText(url);
    } catch {
      try {
        await navigator.clipboard.writeText(url);
      } catch {}
    }
    player.showToast('Ссылка дружбы скопирована! Отправь другу 🤝');
  }

  function openEditProfile() {
    if (!cloud.user) return;
    editTab = 'main';
    editName = cloud.user.username;
    editAvatar = cloud.user.avatar_url || '';
    editGender = cloud.user.gender || '';
    editLikedPublic = cloud.user.liked_public ?? true;
    editHiddenBadges = [...(cloud.user.hidden_badges ?? [])];
    editEquippedBadges = [...(achievements.equipped.length ? achievements.equipped : cloud.user.equipped_badges ?? [])];
    editAchSearch = '';
    editErr = '';
    linkEmailOpen = false;
    editOpen = true;
  }

  function toggleEditHideRole(id: string) {
    if (editHiddenBadges.includes(id)) {
      editHiddenBadges = editHiddenBadges.filter((x) => x !== id);
    } else {
      editHiddenBadges = [...editHiddenBadges, id];
    }
  }

  function toggleEditEquipAch(id: string) {
    if (editEquippedBadges.includes(id)) {
      editEquippedBadges = editEquippedBadges.filter((x) => x !== id);
    } else if (editEquippedBadges.length < 3) {
      editEquippedBadges = [...editEquippedBadges, id];
    } else {
      editEquippedBadges = [...editEquippedBadges.slice(1), id];
    }
  }

  async function onAvatarFileChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    editErr = '';
    try {
      if (file.type === 'image/gif' || /\.gif$/i.test(file.name)) {
        if (file.size > 650 * 1024) {
          editErr = 'GIF должен быть до 650 КБ (или вставь прямую https:// ссылку на GIF)';
          return;
        }
        const reader = new FileReader();
        reader.onload = () => {
          if (typeof reader.result === 'string') {
            editAvatar = reader.result;
          }
        };
        reader.readAsDataURL(file);
        return;
      }
      const url = URL.createObjectURL(file);
      const img = new Image();
      img.onload = () => {
        const size = 160;
        const cv = document.createElement('canvas');
        cv.width = size;
        cv.height = size;
        const ctx = cv.getContext('2d');
        if (ctx) {
          const minSide = Math.min(img.width, img.height);
          const sx = (img.width - minSide) / 2;
          const sy = (img.height - minSide) / 2;
          ctx.drawImage(img, sx, sy, minSide, minSide, 0, 0, size, size);
          let dataUrl = cv.toDataURL('image/webp', 0.82);
          if (!dataUrl.startsWith('data:image/webp') || dataUrl.length > 130_000) {
            dataUrl = cv.toDataURL('image/jpeg', 0.8);
          }
          editAvatar = dataUrl;
        }
        URL.revokeObjectURL(url);
      };
      img.onerror = () => URL.revokeObjectURL(url);
      img.src = url;
    } catch {
      editErr = 'Не удалось прочитать картинку';
    }
  }

  async function submitEditProfile() {
    if (editBusy) return;
    editErr = '';
    editBusy = true;
    try {
      await cloud.updateProfile({
        username: editName.trim(),
        avatar_url: editAvatar.trim(),
        gender: editGender,
        liked_public: editLikedPublic,
        hidden_badges: editHiddenBadges,
        equipped_badges: editEquippedBadges,
      });
      achievements.setEquipped(editEquippedBadges, false);
      editOpen = false;
    } catch (e) {
      editErr = String(e);
    } finally {
      editBusy = false;
    }
  }

  async function submitLinkEmail() {
    editErr = '';
    try {
      await cloud.linkEmail(linkEmailInput, linkPassInput);
      linkEmailOpen = false;
      linkEmailInput = '';
      linkPassInput = '';
    } catch (e) {
      editErr = String(e);
    }
  }

  async function handleUnlink(provider: 'telegram' | 'discord' | 'email') {
    editErr = '';
    try {
      await cloud.unlinkAuthProvider(provider);
    } catch (e) {
      editErr = e instanceof Error ? e.message : String(e);
    }
  }

  async function submitDeleteOwnAccount() {
    editErr = '';
    if (!cloud.user) return;
    if (deleteAccConfirm.trim().toLowerCase() !== cloud.user.username.trim().toLowerCase()) {
      editErr = 'Введённый никнейм не совпадает с твоим';
      return;
    }
    deleteAccBusy = true;
    try {
      await cloud.deleteOwnAccount(deleteAccConfirm.trim());
      editOpen = false;
      deleteAccOpen = false;
      deleteAccConfirm = '';
    } catch (e) {
      editErr = e instanceof Error ? e.message : String(e);
    } finally {
      deleteAccBusy = false;
    }
  }

  async function copyTgCmd() {
    if (!cloud.pendingTgCommand) return;
    try {
      await writeText(cloud.pendingTgCommand);
    } catch {
      await navigator.clipboard?.writeText(cloud.pendingTgCommand).catch(() => {});
    }
    player.showToast('Команда скопирована! Отправь её @volna_connectbot');
  }

  async function submitEmailAuth() {
    authErr = '';
    try {
      if (authMode === 'register') {
        await cloud.registerEmail(email, password, username, regGender);
      } else {
        await cloud.loginEmail(email, password);
      }
      authOpen = false;
    } catch (e) {
      authErr = String(e);
    }
  }

  function onPubCoverFileChange(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    if (file.type === 'image/gif' || /\.gif$/i.test(file.name)) {
      if (file.size > 650 * 1024) {
        player.showToast('GIF должен быть до 650 КБ');
        return;
      }
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === 'string') pubCover = reader.result;
      };
      reader.readAsDataURL(file);
      return;
    }
    const url = URL.createObjectURL(file);
    const img = new Image();
    img.onload = () => {
      const size = 320;
      const cv = document.createElement('canvas');
      cv.width = size;
      cv.height = size;
      const ctx = cv.getContext('2d');
      if (ctx) {
        const minSide = Math.min(img.width, img.height);
        const sx = (img.width - minSide) / 2;
        const sy = (img.height - minSide) / 2;
        ctx.drawImage(img, sx, sy, minSide, minSide, 0, 0, size, size);
        let dataUrl = cv.toDataURL('image/webp', 0.84);
        if (!dataUrl.startsWith('data:image/webp') || dataUrl.length > 130_000) {
          dataUrl = cv.toDataURL('image/jpeg', 0.8);
        }
        pubCover = dataUrl;
      }
      URL.revokeObjectURL(url);
    };
    img.onerror = () => URL.revokeObjectURL(url);
    img.src = url;
  }

  async function submitPublish() {
    const pl = player.customPlaylists.find((p) => p.id === pubPlaylistId);
    if (!pl || pubBusy) return;
    pubBusy = true;
    try {
      await cloud.publishCustomPlaylist(pl, pubDesc, pubTags, pubCover);
      pubOpen = false;
      pubDesc = '';
      pubTags = '';
      pubCover = '';
      subTab = 'new';
    } catch (e) {
      player.showToast(String(e));
    } finally {
      pubBusy = false;
    }
  }

  function parseTags(raw: string): string[] {
    try {
      const a = JSON.parse(raw || '[]');
      return Array.isArray(a) ? a : [];
    } catch {
      return [];
    }
  }

  function friendStatusFor(uid: string): 'friends' | 'outgoing' | 'incoming' | 'none' {
    if (cloud.friends.some((f) => f.id === uid)) return 'friends';
    if (cloud.outgoingRequests.some((f) => f.id === uid)) return 'outgoing';
    if (cloud.incomingRequests.some((f) => f.id === uid)) return 'incoming';
    return 'none';
  }
</script>

<div class="comm-view">
  {#if cloud.activeCommunityPlaylist}
    {@const apl = cloud.activeCommunityPlaylist}
    <div class="prof-view">
      <button type="button" class="sec-btn back-btn" onclick={() => (cloud.activeCommunityPlaylist = null)}>
        <ArrowLeft size={14} /> Назад к плейлистам
      </button>

      <div class="comm-hero liquid-glass">
        <div class="user-row" style="width:100%;align-items:flex-start">
          <div class="u-av lg" style="border-radius:16px">
            {#if apl.cover_url}
              <img src={apl.cover_url} alt={apl.title} />
            {:else}
              <span>♫</span>
            {/if}
          </div>
          <div style="flex:1;min-width:200px">
            <div class="kicker">ПЛЕЙЛИСТ СООБЩЕСТВА</div>
            <h1 style="margin:2px 0">{apl.title}</h1>
            <div class="u-sub">
              от <button type="button" class="author-link" onclick={() => { cloud.activeCommunityPlaylist = null; cloud.openUserProfile(apl.author_id); }}>{apl.author_name}</button> • {apl.tracks.length} треков • ♥ {apl.likes_count}
            </div>
            {#if apl.description}
              <div class="u-sub" style="margin-top:4px;color:rgba(255,255,255,0.8)">{apl.description}</div>
            {/if}
            {#if apl.tags.length > 0}
              <div class="pl-tags" style="margin-top:8px">
                {#each apl.tags as tg}
                  <span class="tag-pill">#{tg}</span>
                {/each}
              </div>
            {/if}
            <div class="user-btns" style="margin-top:12px">
              <button
                type="button"
                class="cta sm"
                disabled={apl.tracks.length === 0}
                onclick={() => player.playTrack(apl.tracks[0], apl.tracks, 0, false)}
              >
                <Play size={14} fill="currentColor" /> Слушать
              </button>
              <button
                type="button"
                class="sec-btn"
                disabled={apl.tracks.length === 0}
                onclick={() => {
                  const shuf = [...apl.tracks].sort(() => Math.random() - 0.5);
                  player.playTrack(shuf[0], shuf, 0, false);
                }}
              >
                Перемешать
              </button>
              <button type="button" class="sec-btn" onclick={() => cloud.toggleLikePlaylist(apl.id)}>
                <Heart size={14} /> {apl.likes_count}
              </button>
              <button type="button" class="sec-btn" onclick={() => cloud.saveCommunityPlaylist(apl.id)}>
                <BookmarkPlus size={14} /> К себе
              </button>
            </div>
          </div>
        </div>
      </div>

      <section class="prof-sec">
        <div class="tracks-list">
          {#each apl.tracks as track, i (`${track.source}:${track.id}:${i}`)}
            <TrackRow {track} index={i} list={apl.tracks} />
          {/each}
        </div>
      </section>
    </div>
  {:else if cloud.viewingProfile}
    {@const prof = cloud.viewingProfile}
    <div class="prof-view">
      <button type="button" class="sec-btn back-btn" onclick={() => (cloud.viewingProfile = null)}>
        <ArrowLeft size={14} /> Назад в сообщество
      </button>

      <div class="comm-hero liquid-glass">
        <div class="user-row" style="width:100%">
          {#if prof.user.avatar_url}
            <button
              type="button"
              class="u-av lg clickable"
              onclick={() => (avatarPreview = { url: prof.user.avatar_url, name: prof.user.username })}
              title="Открыть аватарку"
            >
              <img src={prof.user.avatar_url} alt={prof.user.username} />
            </button>
          {:else}
            <div class="u-av lg">
              <span>{prof.user.username.slice(0, 1).toUpperCase()}</span>
            </div>
          {/if}
          <div style="flex:1;min-width:180px">
            <h1>{prof.user.username}</h1>
            <div class="u-sub">
              Ачивок: {prof.user.achievements_count} • Плейлистов: {prof.playlists.length} • Лайков: {prof.liked_total ?? prof.liked_tracks.length} • Прослушано: {formatDurationReadable(prof.user.total_seconds || 0)}
              {#if prof.user.gender === 'male'} • ♂ Мужской{:else if prof.user.gender === 'female'} • ♀ Женский{/if}
            </div>
            {#if (prof.user.custom_badges?.length ?? 0) > 0 || resolveEquipped(prof.user.equipped_badges).length > 0}
              <div class="badges-row">
                {#each prof.user.custom_badges ?? [] as cb}
                  <span class="cbadge" style="color:{cb.color};background:{cb.color}22;border-color:{cb.color}66" title={cb.description || cb.label}>
                    {cb.icon} {cb.label}
                  </span>
                {/each}
                {#each resolveEquipped(prof.user.equipped_badges) as a}
                  <span class="b-chip r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                {/each}
              </div>
            {/if}
          </div>
          {#if cloud.user && cloud.user.id !== prof.user.id}
            {#if prof.friend_status === 'friends'}
              <button type="button" class="cta sm" onclick={() => cloud.openDm(prof.user)}>
                <MessageSquare size={14} /> Написать в ЛС
              </button>
              <button type="button" class="sec-btn" onclick={() => (confirmRemoveFriend = { id: prof.user.id, username: prof.user.username })}>
                <UserCheck size={14} /> В друзьях
              </button>
            {:else if prof.friend_status === 'outgoing'}
              <button type="button" class="sec-btn" onclick={() => cloud.removeFriend(prof.user.id)}>
                <Clock size={14} /> Заявка отправлена
              </button>
            {:else if prof.friend_status === 'incoming'}
              <div class="user-btns">
                <button type="button" class="cta sm" onclick={() => cloud.acceptFriendRequest(prof.user.id)}>
                  <Check size={14} /> Принять заявку
                </button>
                <button type="button" class="sec-btn" onclick={() => cloud.declineFriendRequest(prof.user.id)}>
                  <X size={14} />
                </button>
              </div>
            {:else}
              <button type="button" class="cta sm" onclick={() => cloud.addFriend(prof.user.id)}>
                <UserPlus size={14} /> Добавить в друзья
              </button>
            {/if}
          {:else if cloud.user && cloud.user.id === prof.user.id}
            <div class="user-btns">
              <button type="button" class="sec-btn" onclick={openEditProfile}>
                <Edit3 size={14} /> Редактировать профиль
              </button>
              <button type="button" class="sec-btn" onclick={shareFriendInvite} title="Скопировать ссылку-приглашение в Volna и в друзья">
                <UserPlus size={14} /> Ссылка дружбы
              </button>
              <button type="button" class="sec-btn" disabled={cloud.syncingLikes} onclick={() => cloud.syncLikedTracks(true)} title="Обновить мои лайки в облаке">
                <RefreshCw size={14} /> {cloud.syncingLikes ? 'Синхр...' : 'Синхр. лайки'}
              </button>
              <button type="button" class="sec-btn" onclick={() => { cloud.viewingProfile = null; cloud.logout(); }} title="Выйти">
                <LogOut size={14} /> Выйти
              </button>
            </div>
          {/if}
        </div>
      </div>

      <section class="prof-sec">
        <div class="sec-head">
          <h2>Лайкнутые треки ({prof.liked_total ?? prof.liked_tracks.length})</h2>
          {#if prof.liked_tracks.length > 0}
            <button
              type="button"
              class="cta sm"
              onclick={() => player.playTrack(prof.liked_tracks[0], prof.liked_tracks, 0, false)}
            >
              <Play size={14} fill="currentColor" /> Слушать всё
            </button>
          {/if}
        </div>
        {#if !prof.user.liked_public && cloud.user?.id !== prof.user.id}
          <div class="empty">Пользователь скрыл свои лайкнутые треки.</div>
        {:else if prof.liked_tracks.length === 0}
          <div class="empty">Лайкнутых треков пока нет или пользователь ещё не синхронизировал их с облаком.</div>
        {:else}
          <div class="tracks-list">
            {#each prof.liked_tracks as track, i}
              <TrackRow {track} index={i} list={prof.liked_tracks} />
            {/each}
          </div>
          {#if prof.liked_has_more && prof.liked_next_chunk !== undefined}
            <button
              type="button"
              class="sec-btn"
              style="align-self:center;margin-top:6px"
              disabled={cloud.loadingMoreLikes}
              onclick={() => cloud.loadMoreProfileLikes()}
            >
              {cloud.loadingMoreLikes ? 'Загрузка...' : 'Показать ещё'}
            </button>
          {/if}
        {/if}
      </section>

      {#if prof.playlists.length > 0}
        <section class="prof-sec">
          <h2>Плейлисты пользователя ({prof.playlists.length})</h2>
          <div class="pl-grid">
            {#each prof.playlists as pl (pl.id)}
              <div class="pl-card liquid-glass">
                <div class="pl-cov">
                  {#if pl.cover_url}
                    <img src={pl.cover_url} alt={pl.title} loading="lazy" />
                  {:else}
                    <div class="no-cov">♫</div>
                  {/if}
                  <button type="button" class="pl-play" onclick={() => cloud.playCommunityPlaylist(pl.id)} title="Слушать">
                    <Play size={18} fill="currentColor" />
                  </button>
                </div>
                <div class="pl-title" title={pl.title}>{pl.title}</div>
                <div class="pl-author">{pl.track_count} треков</div>
                <div class="pl-foot">
                  <button type="button" class="act-btn" onclick={() => cloud.toggleLikePlaylist(pl.id)}>
                    <Heart size={13} /> {pl.likes_count}
                  </button>
                  <button type="button" class="act-btn" onclick={() => cloud.saveCommunityPlaylist(pl.id)}>
                    <BookmarkPlus size={14} /> К себе
                  </button>
                </div>
              </div>
            {/each}
          </div>
        </section>
      {/if}
    </div>
  {:else}
  <div class="comm-hero liquid-glass">
    <div class="hero-left">
      <div class="kicker">VOLNA CLOUD • СОЦИАЛЬНЫЙ ХАБ</div>
      {#if cloud.user}
        <div class="user-row">
          <div class="u-av">
            {#if cloud.user.avatar_url}
              <img src={cloud.user.avatar_url} alt={cloud.user.username} />
            {:else}
              <span>{cloud.user.username.slice(0, 1).toUpperCase()}</span>
            {/if}
          </div>
          <div style="flex:1;min-width:180px">
            <button type="button" class="prof-name-btn" onclick={() => cloud.user && cloud.openUserProfile(cloud.user.id)} title="Открыть мой публичный профиль">
              <h1>{cloud.user.username}</h1>
            </button>
            <div class="u-sub">Volna ID подключён • синхронизация ачивок, лайков и плейлистов</div>
            <div class="u-listen-stat" title="Время прослушивания">
              <Clock size={12} />
              <span>Сегодня: <b>{formatDurationReadable(player.stats.today_seconds)}</b> · Всего: <b>{formatDurationReadable(player.stats.total_seconds)}</b></span>
            </div>
            {#if (cloud.user.custom_badges?.length ?? 0) > 0 || resolveEquipped(achievements.equipped.length ? achievements.equipped : cloud.user.equipped_badges).length > 0}
              <div class="badges-row">
                {#each cloud.user.custom_badges ?? [] as cb}
                  <span class="cbadge" style="color:{cb.color};background:{cb.color}22;border-color:{cb.color}66" title={cb.description || cb.label}>
                    {cb.icon} {cb.label}
                  </span>
                {/each}
                {#each resolveEquipped(achievements.equipped.length ? achievements.equipped : cloud.user.equipped_badges) as a}
                  <span class="b-chip r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                {/each}
              </div>
            {/if}
          </div>
          <div class="user-btns">
            <button type="button" class="cta sm" onclick={() => cloud.openUserProfile(cloud.user!.id)}>
              <UserCheck size={14} /> Мой профиль
            </button>
          </div>
        </div>
      {:else}
        <h1>Сообщество и Jam</h1>
        <div class="u-sub">
          Публикуй смешанные плейлисты, находи друзей, смотри их лайки и слушайте музыку вместе в реальном времени.
        </div>
        <div class="hero-actions">
          <button type="button" class="cta" onclick={() => (authOpen = true)}>
            <Users size={15} /> Войти в Volna ID
          </button>
        </div>
      {/if}
      {#if cloud.mobilePlayback?.track?.title}
        <div class="hero-actions" style="margin-top:6px">
          <button type="button" class="sec-btn" onclick={() => cloud.resumeFromMobile()}>
            <Play size={13} /> Продолжить с телефона: {cloud.mobilePlayback.track.title}
          </button>
        </div>
      {/if}
    </div>

    <div class="jam-card">
      <div class="jam-title"><Radio size={15} /> Volna Jam</div>
      <div class="jam-desc">Совместное прослушивание как в Spotify</div>
      <div class="jam-row">
        <button type="button" class="cta sm" onclick={() => cloud.createJam()}>
          Создать комнату
        </button>
      </div>
      <div class="jam-join">
        <input bind:value={jamInput} placeholder="Код комнаты (ABC123)" />
        <button type="button" class="sec-btn" onclick={() => cloud.joinJam(jamInput)}>Войти</button>
      </div>
    </div>
  </div>

  <div class="toolbar">
    <div class="pills">
      <button class="pill" class:active={subTab === 'popular'} onclick={() => switchTab('popular')}>Популярные</button>
      <button class="pill" class:active={subTab === 'recommended'} onclick={() => switchTab('recommended')}>Для тебя</button>
      <button class="pill" class:active={subTab === 'new'} onclick={() => switchTab('new')}>Новые</button>
      <button class="pill" class:active={subTab === 'leaderboard'} onclick={() => switchTab('leaderboard')}>🏆 Топ</button>
      <button class="pill" class:active={subTab === 'people'} onclick={() => switchTab('people')}>
        Люди и друзья
        {#if cloud.incomingRequests.length > 0}
          <span class="req-dot">{cloud.incomingRequests.length}</span>
        {/if}
      </button>
    </div>

    {#if subTab === 'people'}
      <div class="search-box">
        <Search size={14} />
        <input
          bind:value={peopleQ}
          placeholder="Поиск юзеров по нику..."
          onkeydown={(e) => e.key === 'Enter' && cloud.searchUsers(peopleQ)}
        />
      </div>
    {:else}
      <div class="search-box">
        <Search size={14} />
        <input
          bind:value={searchQ}
          placeholder="Поиск плейлистов или тегов..."
          onkeydown={(e) => e.key === 'Enter' && cloud.loadPlaylists(subTab === 'new' ? 'new' : 'popular', searchQ, tagFilter)}
        />
      </div>
    {/if}

    <button
      type="button"
      class="cta sm"
      onclick={() => {
        if (!cloud.user) {
          authOpen = true;
          return;
        }
        pubPlaylistId = player.customPlaylists[0]?.id ?? '';
        pubOpen = true;
      }}
    >
      <Plus size={14} /> Опубликовать плейлист
    </button>

    <button type="button" class="sec-btn" onclick={() => (serverOpen = !serverOpen)} title="Адрес Cloudflare Worker">
      <Settings2 size={14} />
    </button>
  </div>

  {#if serverOpen}
    <div class="server-box liquid-glass">
      <span>Cloudflare Worker URL:</span>
      <input bind:value={serverInput} placeholder="https://volna-cloud.yourname.workers.dev" />
      <button type="button" class="sec-btn" onclick={() => { cloud.setApiUrl(serverInput); cloud.loadPlaylists('popular'); serverOpen = false; }}>
        Сохранить
      </button>
    </div>
  {/if}

  {#if subTab === 'people'}
    {#if cloud.incomingRequests.length > 0}
      <div class="people-sec">
        <h3>Входящие заявки в друзья ({cloud.incomingRequests.length})</h3>
        <div class="people-grid">
          {#each cloud.incomingRequests as u (u.id)}
            <div class="user-card liquid-glass req-in">
              <button type="button" class="uc-main" onclick={() => cloud.openUserProfile(u.id)}>
                <div class="u-av sm">
                  {#if u.avatar_url}
                    <img src={u.avatar_url} alt={u.username} />
                  {:else}
                    <span>{u.username.slice(0, 1).toUpperCase()}</span>
                  {/if}
                </div>
                <div class="uc-info">
                  <div class="uc-name">{u.username}</div>
                  <div class="uc-sub">Хочет добавить тебя в друзья</div>
                  {#if resolveEquipped(u.equipped_badges).length > 0}
                    <div class="uc-badges">
                      {#each resolveEquipped(u.equipped_badges) as a}
                        <span class="b-chip sm r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                      {/each}
                    </div>
                  {/if}
                </div>
              </button>
              <button type="button" class="cta sm" onclick={() => cloud.acceptFriendRequest(u.id)} title="Принять">
                <Check size={14} />
              </button>
              <button type="button" class="sec-btn" onclick={() => cloud.declineFriendRequest(u.id)} title="Отклонить">
                <X size={14} />
              </button>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    {#if cloud.friends.length > 0}
      <div class="people-sec">
        <h3>Мои друзья ({cloud.friends.length})</h3>
        <div class="people-grid">
          {#each cloud.friends as u (u.id)}
            {@const st = cloud.onlineMap[u.id]}
            {@const isOn = !!(st?.online || u.online)}
            {@const fj = st?.jamCode ?? u.jam_code}
            <div class="user-card liquid-glass">
              <button type="button" class="uc-main" onclick={() => cloud.openUserProfile(u.id)}>
                <div class="u-av sm">
                  {#if u.avatar_url}
                    <img src={u.avatar_url} alt={u.username} />
                  {:else}
                    <span>{u.username.slice(0, 1).toUpperCase()}</span>
                  {/if}
                </div>
                <div class="uc-info">
                  <div class="uc-name">
                    <span class="on-dot" class:on={isOn} title={isOn ? 'В сети' : 'Не в сети'}></span>
                    {u.username}
                  </div>
                  <div class="uc-sub">♥ {u.liked_count} лайков{fj ? ` • В Jam (${fj})` : ''}</div>
                  {#if resolveEquipped(u.equipped_badges).length > 0}
                    <div class="uc-badges">
                      {#each resolveEquipped(u.equipped_badges) as a}
                        <span class="b-chip sm r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                      {/each}
                    </div>
                  {/if}
                </div>
              </button>
              <div class="uc-actions">
                <button
                  type="button"
                  class="sec-btn"
                  onclick={() => cloud.openDm({ id: u.id, username: u.username, avatar_url: u.avatar_url })}
                  title="Личные сообщения"
                >
                  <MessageSquare size={13} /> ЛС{#if cloud.dmUnreadByUser[u.id]}<span class="dm-unread">{cloud.dmUnreadByUser[u.id]}</span>{/if}
                </button>
                {#if fj}
                  <button type="button" class="cta sm" onclick={() => cloud.joinJam(fj)} title="Подключиться к Jam друга в 1 клик">
                    <Radio size={13} /> В Jam
                  </button>
                {:else}
                  <button type="button" class="sec-btn" onclick={() => cloud.inviteFriendToJam(u.id, u.username)} title="Создать/позвать в Jam в 1 клик">
                    <Radio size={13} /> Jam
                  </button>
                {/if}
                <button type="button" class="sec-btn" onclick={() => (confirmRemoveFriend = { id: u.id, username: u.username })} title="Удалить из друзей">
                  <UserCheck size={14} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    {#if cloud.outgoingRequests.length > 0}
      <div class="people-sec">
        <h3>Исходящие заявки ({cloud.outgoingRequests.length})</h3>
        <div class="people-grid">
          {#each cloud.outgoingRequests as u (u.id)}
            <div class="user-card liquid-glass">
              <button type="button" class="uc-main" onclick={() => cloud.openUserProfile(u.id)}>
                <div class="u-av sm">
                  {#if u.avatar_url}
                    <img src={u.avatar_url} alt={u.username} />
                  {:else}
                    <span>{u.username.slice(0, 1).toUpperCase()}</span>
                  {/if}
                </div>
                <div class="uc-info">
                  <div class="uc-name">{u.username}</div>
                  <div class="uc-sub">Ожидает подтверждения</div>
                  {#if resolveEquipped(u.equipped_badges).length > 0}
                    <div class="uc-badges">
                      {#each resolveEquipped(u.equipped_badges) as a}
                        <span class="b-chip sm r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                      {/each}
                    </div>
                  {/if}
                </div>
              </button>
              <div class="uc-actions">
                <button type="button" class="sec-btn" onclick={() => cloud.removeFriend(u.id)} title="Отменить заявку">
                  <X size={13} /> Отменить
                </button>
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <div class="people-sec">
      <h3>Пользователи Volna ID</h3>
      {#if cloud.loadingPeople}
        <div class="empty">Поиск пользователей...</div>
      {:else if cloud.peopleResults.length === 0}
        <div class="empty">Никого не найдено.</div>
      {:else}
        <div class="people-grid">
          {#each cloud.peopleResults as u (u.id)}
            {@const st = friendStatusFor(u.id)}
            <div class="user-card liquid-glass">
              <button type="button" class="uc-main" onclick={() => cloud.openUserProfile(u.id)}>
                <div class="u-av sm">
                  {#if u.avatar_url}
                    <img src={u.avatar_url} alt={u.username} />
                  {:else}
                    <span>{u.username.slice(0, 1).toUpperCase()}</span>
                  {/if}
                </div>
                <div class="uc-info">
                  <div class="uc-name">{u.username}</div>
                  <div class="uc-sub">♥ {u.liked_count} лайков</div>
                  {#if resolveEquipped(u.equipped_badges).length > 0}
                    <div class="uc-badges">
                      {#each resolveEquipped(u.equipped_badges) as a}
                        <span class="b-chip sm r-{a.rarity}" title="{a.title} — {a.desc}">{a.icon} {a.badgeLabel || a.title}</span>
                      {/each}
                    </div>
                  {/if}
                </div>
              </button>
              {#if cloud.user && cloud.user.id !== u.id}
                <div class="uc-actions">
                  {#if st === 'friends'}
                    <button type="button" class="sec-btn" onclick={() => (confirmRemoveFriend = { id: u.id, username: u.username })} title="Удалить из друзей">
                      <UserCheck size={13} /> В друзьях
                    </button>
                  {:else if st === 'outgoing'}
                    <button type="button" class="sec-btn" onclick={() => cloud.removeFriend(u.id)} title="Заявка отправлена">
                      <Clock size={13} /> Заявка
                    </button>
                  {:else if st === 'incoming'}
                    <button type="button" class="cta sm" onclick={() => cloud.acceptFriendRequest(u.id)} title="Принять заявку">
                      <Check size={13} /> Принять
                    </button>
                  {:else}
                    <button type="button" class="cta sm" onclick={() => cloud.addFriend(u.id)} title="Отправить заявку">
                      <UserPlus size={13} /> Добавить
                    </button>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {:else if subTab === 'leaderboard'}
    <div class="people-sec">
      <div class="sec-head">
        <h3>🏆 Лидерборд ({cloud.leaderboard?.month || 'текущий месяц'})</h3>
        <div class="pills">
          <button type="button" class="pill" class:active={lbMode === 'month'} onclick={() => (lbMode = 'month')}>⏱ За месяц</button>
          <button type="button" class="pill" class:active={lbMode === 'likes'} onclick={() => (lbMode = 'likes')}>♥ По лайкам</button>
        </div>
      </div>
      {#if cloud.loadingLeaderboard}
        <div class="empty">Загрузка лидерборда...</div>
      {:else}
        {@const rows = (lbMode === 'month' ? cloud.leaderboard?.top_month : cloud.leaderboard?.top_likes) || []}
        {#if rows.length === 0}
          <div class="empty">Пока нет данных за этот период.</div>
        {:else}
          <div class="people-grid">
            {#each rows as row, i (row.id)}
              <div class="user-card liquid-glass">
                <button type="button" class="uc-main" onclick={() => cloud.openUserProfile(row.id)}>
                  <div class="lb-rank">{i === 0 ? '🥇' : i === 1 ? '🥈' : i === 2 ? '🥉' : `${i + 1}`}</div>
                  <div class="u-av sm">
                    {#if row.avatar_url}
                      <img src={row.avatar_url} alt={row.username} />
                    {:else}
                      <span>{row.username.slice(0, 1).toUpperCase()}</span>
                    {/if}
                  </div>
                  <div class="uc-info">
                    <div class="uc-name">{row.username}</div>
                    <div class="uc-sub">
                      {#if lbMode === 'month'}
                        ⏱ {Math.floor(row.month_seconds / 3600)}ч {Math.floor((row.month_seconds % 3600) / 60)}м за месяц
                      {:else}
                        ♥ {row.liked_count} лайков
                      {/if}
                    </div>
                  </div>
                </button>
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    </div>
  {:else if cloud.loadingPlaylists}
    <div class="empty">Загрузка плейлистов сообщества...</div>
  {:else if visiblePlaylists.length === 0}
    <div class="empty">
      Плейлистов пока нет или сервер Cloudflare Worker ещё не привязан. Нажми на шестерёнку справа, чтобы указать URL воркера.
    </div>
  {:else}
    <div class="pl-grid">
      {#each visiblePlaylists as pl (pl.id)}
        <div class="pl-card liquid-glass">
          <div class="pl-cov" role="button" tabindex="0" onclick={() => cloud.openCommunityPlaylist(pl.id)} onkeydown={(e) => e.key === 'Enter' && cloud.openCommunityPlaylist(pl.id)} style="cursor:pointer">
            {#if pl.cover_url}
              <img src={pl.cover_url} alt={pl.title} loading="lazy" />
            {:else}
              <div class="no-cov">♫</div>
            {/if}
            <button type="button" class="pl-play" onclick={(e) => { e.stopPropagation(); cloud.playCommunityPlaylist(pl.id); }} title="Слушать">
              <Play size={18} fill="currentColor" />
            </button>
          </div>
          <div class="pl-title" role="button" tabindex="0" onclick={() => cloud.openCommunityPlaylist(pl.id)} onkeydown={(e) => e.key === 'Enter' && cloud.openCommunityPlaylist(pl.id)} style="cursor:pointer" title={pl.title}>{pl.title}</div>
          <div class="pl-author">
            от <button type="button" class="author-link" onclick={() => cloud.openUserProfile(pl.author_id)}>{pl.author_name}</button> • {pl.track_count} треков
          </div>
          {#if pl.description}
            <div class="pl-desc">{pl.description}</div>
          {/if}
          {#if parseTags(pl.tags_json).length > 0}
            <div class="pl-tags">
              {#each parseTags(pl.tags_json) as tg}
                <button type="button" class="tag-chip" onclick={() => { tagFilter = tg; cloud.loadPlaylists('popular', searchQ, tg); }}>
                  #{tg}
                </button>
              {/each}
            </div>
          {/if}
          <div class="pl-foot">
            <button type="button" class="act-btn" onclick={() => cloud.toggleLikePlaylist(pl.id)}>
              <Heart size={13} /> {pl.likes_count}
            </button>
            <button type="button" class="act-btn" onclick={() => cloud.saveCommunityPlaylist(pl.id)} title="Сохранить к себе">
              <BookmarkPlus size={14} /> К себе
            </button>
            {#if cloud.user?.id === pl.author_id}
              <button type="button" class="act-btn danger" onclick={() => cloud.deletePlaylist(pl.id)} title="Удалить">
                <Trash2 size={13} />
              </button>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
  {/if}
</div>

{#if editOpen && cloud.user}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (editOpen = false)} onkeydown={(e) => e.key === 'Escape' && (editOpen = false)}>
    <div class="modal liquid-glass modal-wide" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Редактировать профиль</h2>
      <div class="mode-switch">
        <button type="button" class:active={editTab === 'main'} onclick={() => (editTab = 'main')}>Основное</button>
        <button type="button" class:active={editTab === 'badges'} onclick={() => (editTab = 'badges')}>Роли и ачивки</button>
        <button type="button" class:active={editTab === 'links'} onclick={() => (editTab = 'links')}>Вход</button>
      </div>

      {#if editTab === 'main'}
        <div class="edit-av-row">
          <div class="u-av">
            {#if editAvatar}
              <img src={editAvatar} alt="preview" />
            {:else}
              <span>{(editName || 'V').slice(0, 1).toUpperCase()}</span>
            {/if}
          </div>
          <label class="sec-btn" style="cursor:pointer">
            <Upload size={14} /> Загрузить фото
            <input type="file" accept="image/*" style="display:none" onchange={onAvatarFileChange} />
          </label>
          {#if editAvatar}
            <button type="button" class="sec-btn" onclick={() => (editAvatar = '')}>Сбросить</button>
          {/if}
        </div>
        <input bind:value={editName} placeholder="Никнейм" maxlength="32" />
        <input bind:value={editAvatar} placeholder="Или прямая https:// ссылка на аватарку" />
        <div class="mode-switch">
          <button type="button" class:active={editGender === 'male'} onclick={() => (editGender = 'male')}>♂ Мужской</button>
          <button type="button" class:active={editGender === 'female'} onclick={() => (editGender = 'female')}>♀ Женский</button>
        </div>
        <label class="chk-row">
          <input type="checkbox" bind:checked={editLikedPublic} />
          <span>Показывать мои лайкнутые треки другим</span>
        </label>
      {:else if editTab === 'badges'}
        <div class="sep-line">Мои роли и бейджи (можно скрыть из профиля)</div>
        {#if (cloud.user.all_custom_badges ?? cloud.user.custom_badges ?? []).length === 0}
          <div class="muted-note">У тебя пока нет кастомных ролей</div>
        {:else}
          <div class="role-list">
            {#each (cloud.user.all_custom_badges ?? cloud.user.custom_badges ?? []) as cb}
              {@const isHidden = editHiddenBadges.includes(cb.id)}
              <div class="link-item">
                <div>
                  <span style="color:{cb.color};font-weight:700">{cb.icon} {cb.label}</span>
                  {#if cb.id === 'creator'}
                    <span class="muted-note"> · нельзя снять</span>
                  {/if}
                </div>
                <button type="button" class="sec-btn" onclick={() => toggleEditHideRole(cb.id)}>
                  {isHidden ? '🙈 Скрыт' : '👁️ Виден'}
                </button>
              </div>
            {/each}
          </div>
        {/if}

        <div class="sep-line">Закреплённые ачивки ({editEquippedBadges.length}/3)</div>
        <div class="eq-chips-row">
          {#each resolveEquipped(editEquippedBadges) as a}
            <button type="button" class="eq-chip" onclick={() => toggleEditEquipAch(a.id)} title="Убрать из профиля">
              {a.icon} {a.badgeLabel} <span>×</span>
            </button>
          {/each}
          {#if editEquippedBadges.length > 0}
            <button type="button" class="link-btn" onclick={() => (editEquippedBadges = [])}>Скрыть все</button>
          {:else}
            <span class="muted-note">Ничего не закреплено</span>
          {/if}
        </div>
        <input bind:value={editAchSearch} placeholder="Поиск по открытым ачивкам..." />
        <div class="ach-pick-list">
          {#each unlockedAchList.slice(0, 60) as a (a.id)}
            {@const pinned = editEquippedBadges.includes(a.id)}
            <button type="button" class="ach-pick-row" class:pinned onclick={() => toggleEditEquipAch(a.id)}>
              <span>{a.icon} <b>{a.badgeLabel}</b> <span class="muted-note">({a.title})</span></span>
              <span class="ach-pick-act">{pinned ? '✓ Закреплено' : 'Закрепить'}</span>
            </button>
          {/each}
          {#if unlockedAchList.length === 0}
            <div class="muted-note" style="text-align:center;padding:8px">Нет подходящих открытых ачивок</div>
          {/if}
        </div>
      {:else}
        <div class="sep-line">Способы входа (привязка к одному Volna ID)</div>
        <div class="link-grid">
          <div class="link-item">
            <span>Telegram</span>
            {#if cloud.user.has_telegram}
              <div class="row" style="gap:6px">
                <span class="linked-ok">✓ Привязан</span>
                {#if linkedProvidersCount > 1}
                  <button type="button" class="sec-btn danger-btn" onclick={() => handleUnlink('telegram')}>Отвязать</button>
                {/if}
              </div>
            {:else}
              <button type="button" class="sec-btn" onclick={() => cloud.linkTelegram()}>Привязать</button>
            {/if}
          </div>
          <div class="link-item">
            <span>Discord</span>
            {#if cloud.user.has_discord}
              <div class="row" style="gap:6px">
                <span class="linked-ok">✓ Привязан</span>
                {#if linkedProvidersCount > 1}
                  <button type="button" class="sec-btn danger-btn" onclick={() => handleUnlink('discord')}>Отвязать</button>
                {/if}
              </div>
            {:else}
              <button type="button" class="sec-btn" onclick={() => cloud.linkDiscord()}>Привязать</button>
            {/if}
          </div>
          <div class="link-item">
            <span>Почта</span>
            {#if cloud.user.has_email}
              <div class="row" style="gap:6px">
                <span class="linked-ok">✓ Привязана</span>
                {#if linkedProvidersCount > 1}
                  <button type="button" class="sec-btn danger-btn" onclick={() => handleUnlink('email')}>Отвязать</button>
                {/if}
              </div>
            {:else}
              <button type="button" class="sec-btn" onclick={() => (linkEmailOpen = !linkEmailOpen)}>Привязать</button>
            {/if}
          </div>
        </div>

        <div class="sep-line" style="color:#fca5a5">Опасная зона</div>
        {#if !deleteAccOpen}
          <button type="button" class="sec-btn danger-btn" onclick={() => { deleteAccOpen = true; deleteAccConfirm = ''; }}>
            Удалить аккаунт Volna ID
          </button>
        {:else}
          <div class="tg-box" style="border-color:rgba(239,68,68,0.4)">
            <div class="poll-note" style="color:#fca5a5">
              Удалит профиль, лайки, плейлисты и друзей навсегда. Введи свой ник <b>{cloud.user.username}</b>:
            </div>
            <input type="text" bind:value={deleteAccConfirm} placeholder={cloud.user.username} />
            <div class="row" style="gap:8px">
              <button type="button" class="sec-btn" onclick={() => (deleteAccOpen = false)}>Отмена</button>
              <button type="button" class="sec-btn danger-btn" disabled={deleteAccBusy} onclick={submitDeleteOwnAccount}>
                {deleteAccBusy ? 'Удаление...' : 'Подтвердить удаление'}
              </button>
            </div>
          </div>
        {/if}

        {#if linkEmailOpen && !cloud.user.has_email}
          <input type="email" bind:value={linkEmailInput} placeholder="Email для привязки" />
          <input type="password" bind:value={linkPassInput} placeholder="Пароль (от 6 символов)" />
          <button type="button" class="sec-btn" onclick={submitLinkEmail}>Подтвердить почту</button>
        {/if}

        {#if cloud.authPolling && cloud.pendingTgCommand}
          <div class="tg-box">
            <div class="poll-note">Отправь боту @volna_connectbot:</div>
            <button type="button" class="sec-btn" onclick={copyTgCmd}>
              <Copy size={13} /> Скопировать команду
            </button>
          </div>
        {/if}
      {/if}

      {#if editErr}<div class="err">{editErr}</div>{/if}
      <button type="button" class="cta" disabled={editBusy} onclick={submitEditProfile}>
        {editBusy ? 'Сохранение...' : 'Сохранить профиль'}
      </button>
    </div>
  </div>
{/if}

{#if confirmRemoveFriend}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (confirmRemoveFriend = null)} onkeydown={(e) => e.key === 'Escape' && (confirmRemoveFriend = null)}>
    <div class="modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Удалить из друзей?</h2>
      <p style="font-size:13.5px;color:var(--muted);line-height:1.45;margin:0">
        Вы уверены, что хотите удалить <b>{confirmRemoveFriend.username}</b> из списка друзей?
      </p>
      <div class="user-btns" style="justify-content:flex-end;margin-top:8px">
        <button type="button" class="sec-btn" onclick={() => (confirmRemoveFriend = null)}>Отмена</button>
        <button
          type="button"
          class="sec-btn danger-btn"
          onclick={() => {
            const id = confirmRemoveFriend!.id;
            confirmRemoveFriend = null;
            cloud.removeFriend(id);
          }}
        >
          Удалить
        </button>
      </div>
    </div>
  </div>
{/if}

{#if authOpen}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (authOpen = false)} onkeydown={(e) => e.key === 'Escape' && (authOpen = false)}>
    <div class="modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Вход в Volna ID</h2>
      <div class="oauth-btns">
        <button type="button" class="oauth-btn tg" onclick={() => cloud.startTelegramAuth()}>
          <Send size={15} /> Войти через Telegram-бота
        </button>
        <button type="button" class="oauth-btn dc" onclick={() => cloud.startDiscordAuth()}>
          <MessageSquare size={15} /> Войти через Discord
        </button>
      </div>
      {#if cloud.authPolling}
        <div class="poll-note">Ожидание подтверждения в Telegram / Discord...</div>
        {#if cloud.pendingTgCommand}
          <div class="tg-box">
            <button type="button" class="sec-btn" onclick={copyTgCmd} title="Скопируй и вставь в @volna_connectbot">
              <Copy size={13} /> Скопировать /start для бота
            </button>
            <div class="tg-links">
              <button type="button" class="link-btn" onclick={() => cloud.openPendingTelegramWeb()}>
                Открыть в браузере (t.me)
              </button>
              <button type="button" class="link-btn" onclick={() => cloud.openPendingTelegramDirect()}>
                через tg://
              </button>
            </div>
          </div>
        {/if}
      {/if}
      <div class="sep-line">или по почте</div>
      <div class="mode-switch">
        <button type="button" class:active={authMode === 'login'} onclick={() => (authMode = 'login')}>Вход</button>
        <button type="button" class:active={authMode === 'register'} onclick={() => (authMode = 'register')}>Регистрация</button>
      </div>
      {#if authMode === 'register'}
        <input bind:value={username} placeholder="Никнейм" />
        <div class="mode-switch">
          <button type="button" class:active={regGender === 'male'} onclick={() => (regGender = 'male')}>♂ Мужской</button>
          <button type="button" class:active={regGender === 'female'} onclick={() => (regGender = 'female')}>♀ Женский</button>
        </div>
      {/if}
      <input type="email" bind:value={email} placeholder="Email" />
      <input type="password" bind:value={password} placeholder="Пароль (от 6 символов)" />
      {#if authErr}<div class="err">{authErr}</div>{/if}
      <button type="button" class="cta" onclick={submitEmailAuth}>
        <Mail size={14} /> {authMode === 'register' ? 'Создать аккаунт' : 'Войти'}
      </button>
    </div>
  </div>
{/if}

{#if pubOpen}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => (pubOpen = false)} onkeydown={(e) => e.key === 'Escape' && (pubOpen = false)}>
    <div class="modal liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <h2>Опубликовать плейлист</h2>
      {#if player.customPlaylists.length === 0}
        <div class="err">Сначала создай смешанный плейлист во вкладке «Коллекция → Плейлисты».</div>
      {:else}
        <select
          bind:value={pubPlaylistId}
          onchange={() => {
            const sel = player.customPlaylists.find((p) => p.id === pubPlaylistId);
            pubCover = sel?.cover_url || '';
          }}
        >
          {#each player.customPlaylists as cp}
            <option value={cp.id}>{cp.title} ({cp.tracks.length} треков)</option>
          {/each}
        </select>
        <div class="edit-av-row">
          <div class="u-av" style="border-radius:12px">
            {#if pubCover || player.customPlaylists.find((p) => p.id === pubPlaylistId)?.cover_url || player.customPlaylists.find((p) => p.id === pubPlaylistId)?.tracks[0]?.cover_url}
              <img
                src={pubCover || player.customPlaylists.find((p) => p.id === pubPlaylistId)?.cover_url || player.customPlaylists.find((p) => p.id === pubPlaylistId)?.tracks[0]?.cover_url}
                alt="обложка"
              />
            {:else}
              <span>♫</span>
            {/if}
          </div>
          <label class="sec-btn" style="cursor:pointer">
            <Upload size={14} /> Своя обложка
            <input type="file" accept="image/*" style="display:none" onchange={onPubCoverFileChange} />
          </label>
          {#if pubCover}
            <button type="button" class="sec-btn" onclick={() => (pubCover = '')}>Сбросить</button>
          {/if}
        </div>
        <input bind:value={pubCover} placeholder="Или https:// ссылка на обложку (необязательно)" />
        <input bind:value={pubDesc} placeholder="Описание (например: для ночных каток)" />
        <input bind:value={pubTags} placeholder="Теги через запятую: ночь, фонк, вайб" />
        <button type="button" class="cta" disabled={pubBusy} onclick={submitPublish}>
          {pubBusy ? 'Публикация...' : 'Опубликовать в сообщество'}
        </button>
      {/if}
    </div>
  </div>
{/if}

{#if cloud.activeDmUser}
  <div class="modal-bg" role="dialog" tabindex="-1" onclick={() => cloud.closeDm()} onkeydown={(e) => e.key === 'Escape' && cloud.closeDm()}>
    <div class="modal liquid-glass dm-modal" role="presentation" onclick={(e) => e.stopPropagation()}>
      <div class="dm-head">
        <div class="u-av sm">
          {#if cloud.activeDmUser.avatar_url}
            <img src={cloud.activeDmUser.avatar_url} alt={cloud.activeDmUser.username} />
          {:else}
            <span>{cloud.activeDmUser.username.slice(0, 1).toUpperCase()}</span>
          {/if}
        </div>
        <div class="dm-title">{cloud.activeDmUser.username}</div>
        <button type="button" class="sec-btn" onclick={() => cloud.closeDm()} title="Закрыть"><X size={15} /></button>
      </div>
      <div class="dm-list">
        {#if cloud.dmLoading}
          <div class="muted-note">Загрузка сообщений...</div>
        {:else if cloud.dmMessages.length === 0}
          <div class="muted-note">Сообщений пока нет — напиши первым!</div>
        {:else}
          {#each cloud.dmMessages as m (m.id)}
            <div class="dm-msg" class:mine={m.from_id === cloud.user?.id}>
              <div class="dm-bubble">{m.text}</div>
              <div class="dm-time">{new Date(m.created_at).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' })}</div>
            </div>
          {/each}
        {/if}
      </div>
      <div class="dm-input-row">
        <input
          bind:value={dmText}
          placeholder="Написать сообщение..."
          maxlength="1000"
          onkeydown={(e) => e.key === 'Enter' && handleSendDm()}
        />
        <button type="button" class="cta sm" onclick={handleSendDm} disabled={!dmText.trim()}>
          <Send size={14} />
        </button>
      </div>
    </div>
  </div>
{/if}

{#if avatarPreview}
  <div
    class="av-lb-bg"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={() => (avatarPreview = null)}
    onkeydown={(e) => e.key === 'Escape' && (avatarPreview = null)}
  >
    <div class="av-lb-card" role="presentation" onclick={(e) => e.stopPropagation()}>
      <button type="button" class="av-lb-close" onclick={() => (avatarPreview = null)} title="Закрыть">
        <X size={18} />
      </button>
      <img src={avatarPreview.url} alt={avatarPreview.name} />
      <div class="av-lb-name">{avatarPreview.name}</div>
    </div>
  </div>
{/if}

<style>
  .comm-view { display: flex; flex-direction: column; gap: 18px; }
  .comm-hero { border-radius: 20px; padding: 18px 20px; display: flex; gap: 18px; flex-wrap: wrap; align-items: stretch; }
  .lb-rank { width: 24px; text-align: center; font-weight: 900; font-size: 14px; flex-shrink: 0; color: rgba(255,255,255,0.75); }
  .hero-left { flex: 1; min-width: 280px; display: flex; flex-direction: column; gap: 8px; }
  .kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; color: rgb(var(--dw-b)); }
  h1 { margin: 0; font-size: 28px; font-weight: 900; }
  .u-sub { font-size: 13px; color: var(--muted); line-height: 1.45; }
  .u-listen-stat {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
    padding: 4px 10px;
    border-radius: 999px;
    background: var(--glass);
    border: 1px solid var(--line);
    font-size: 12px;
    color: var(--muted);
  }
  .u-listen-stat b { color: var(--ink); }
  .user-row { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; }
  .user-btns { display: flex; gap: 6px; flex-wrap: wrap; }
  .u-av {
    width: 52px; height: 52px; border-radius: 50%; overflow: hidden; background: rgba(var(--dw-a), 0.35);
    display: flex; align-items: center; justify-content: center; font-weight: 800; font-size: 20px; flex-shrink: 0;
  }
  .u-av.lg { width: 72px; height: 72px; font-size: 26px; }
  .u-av.clickable { border: none; padding: 0; cursor: zoom-in; transition: transform 0.15s ease; }
  .u-av.clickable:hover { transform: scale(1.05); }
  .av-lb-bg {
    position: fixed; inset: 0; z-index: 9700;
    background: rgba(5, 7, 12, 0.84); -webkit-backdrop-filter: blur(12px); backdrop-filter: blur(12px);
    display: flex; align-items: center; justify-content: center; padding: 24px;
  }
  .av-lb-card {
    position: relative; display: flex; flex-direction: column; align-items: center; gap: 12px;
  }
  .av-lb-card img {
    max-width: min(86vw, 480px); max-height: 78vh; border-radius: 22px;
    object-fit: contain; box-shadow: 0 24px 64px rgba(0, 0, 0, 0.75);
    border: 1px solid rgba(255, 255, 255, 0.16);
  }
  .av-lb-name { font-size: 15px; font-weight: 800; color: #fff; }
  .av-lb-close {
    position: absolute; top: -12px; right: -12px; width: 34px; height: 34px; border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.2); background: rgba(18, 20, 30, 0.92); color: #fff;
    display: flex; align-items: center; justify-content: center; cursor: pointer;
  }
  .u-av.sm { width: 42px; height: 42px; font-size: 16px; }
  .u-av img { width: 100%; height: 100%; object-fit: cover; }
  .hero-actions { margin-top: 6px; }
  .badges-row { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px; }
  .b-chip {
    display: inline-flex; align-items: center; gap: 4px;
    font-size: 11px; font-weight: 600; padding: 2px 9px; border-radius: 999px;
    background: rgba(255,255,255,0.1); border: 1px solid rgba(255,255,255,0.16); color: #f3f4f6;
  }
  .b-chip.sm { font-size: 10px; padding: 1px 7px; }
  .b-chip.r-common { background: rgba(148,163,184,0.16); border-color: rgba(148,163,184,0.34); color: #e2e8f0; }
  .b-chip.r-rare { background: rgba(59,130,246,0.18); border-color: rgba(96,165,250,0.45); color: #bfdbfe; }
  .b-chip.r-epic { background: rgba(168,85,247,0.2); border-color: rgba(192,132,252,0.48); color: #e9d5ff; }
  .b-chip.r-legendary { background: rgba(245,158,11,0.2); border-color: rgba(251,191,36,0.52); color: #fde68a; }
  .uc-badges { display: flex; flex-wrap: wrap; gap: 4px; margin-top: 4px; }
  .cbadge {
    display: inline-flex; align-items: center; gap: 4px; font-size: 11px; font-weight: 700;
    padding: 2px 9px; border-radius: 999px; border: 1px solid;
  }
  .prof-name-btn {
    background: none; border: none; padding: 0; color: inherit; cursor: pointer; text-align: left;
  }
  .prof-name-btn:hover h1 { text-decoration: underline; }

  .prof-view { display: flex; flex-direction: column; gap: 16px; }
  .back-btn { width: fit-content; }
  .prof-sec { display: flex; flex-direction: column; gap: 10px; }
  .prof-sec h2 { margin: 0; font-size: 18px; }
  .sec-head { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .tracks-list { display: flex; flex-direction: column; gap: 4px; }

  .people-sec { display: flex; flex-direction: column; gap: 10px; }
  .people-sec h3 { margin: 0; font-size: 15px; color: rgba(255,255,255,0.85); }
  .people-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  .user-card { border-radius: 14px; padding: 11px 13px; display: flex; flex-direction: column; align-items: stretch; gap: 9px; }
  .user-card.req-in { border: 1px solid rgba(var(--dw-b), 0.45); }
  .uc-main {
    width: 100%; min-width: 0; display: flex; align-items: center; gap: 10px; background: none; border: none;
    color: inherit; text-align: left; cursor: pointer; padding: 0;
  }
  .uc-info { flex: 1; min-width: 0; }
  .uc-name {
    font-size: 13.5px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
    display: flex; align-items: center; gap: 5px;
  }
  .uc-sub {
    font-size: 11.5px; color: rgba(255,255,255,0.6);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .uc-actions {
    display: flex; align-items: center; justify-content: flex-end; gap: 6px;
    padding-top: 7px; border-top: 1px solid rgba(255,255,255,0.07);
  }
  .dm-unread {
    display: inline-flex; align-items: center; justify-content: center; min-width: 16px; height: 16px;
    padding: 0 4px; border-radius: 999px; background: #ef4444; color: #fff; font-size: 10px; font-weight: 800;
  }
  .dm-modal { width: 420px; max-width: 92vw; display: flex; flex-direction: column; gap: 10px; }
  .dm-head { display: flex; align-items: center; gap: 10px; }
  .dm-title { flex: 1; min-width: 0; font-size: 15px; font-weight: 800; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .dm-list {
    height: 300px; overflow-y: auto; display: flex; flex-direction: column; gap: 8px;
    padding: 10px; border-radius: 12px; background: rgba(0,0,0,0.26); border: 1px solid rgba(255,255,255,0.08);
  }
  .dm-msg { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; max-width: 82%; }
  .dm-msg.mine { align-self: flex-end; align-items: flex-end; }
  .dm-bubble {
    padding: 7px 11px; border-radius: 12px; font-size: 13px; line-height: 1.38;
    background: rgba(255,255,255,0.1); color: #fff; word-break: break-word;
  }
  .dm-msg.mine .dm-bubble { background: rgba(var(--dw-b), 0.35); border: 1px solid rgba(var(--dw-b), 0.45); }
  .dm-time { font-size: 10px; color: rgba(255,255,255,0.42); }
  .dm-input-row { display: flex; gap: 8px; align-items: center; }
  .dm-input-row input { flex: 1; min-width: 0; }
  .on-dot { width: 7px; height: 7px; border-radius: 50%; background: rgba(255,255,255,0.2); flex-shrink: 0; }
  .on-dot.on { background: #4ade80; box-shadow: 0 0 6px #4ade80; }

  .jam-card {
    width: 270px; padding: 14px; border-radius: 16px;
    background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.12);
    display: flex; flex-direction: column; gap: 8px;
  }
  .jam-title { display: flex; align-items: center; gap: 7px; font-weight: 800; font-size: 14px; color: #fff; }
  .jam-desc { font-size: 11.5px; color: rgba(255,255,255,0.62); }
  .jam-join { display: flex; gap: 6px; }
  .jam-join input {
    flex: 1; min-width: 0; padding: 6px 10px; border-radius: 9px;
    border: 1px solid rgba(255,255,255,0.14); background: rgba(0,0,0,0.28); color: #fff; font-size: 12px;
  }

  .toolbar { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .pills { display: flex; gap: 6px; flex-wrap: wrap; }
  .pill {
    display: inline-flex; align-items: center; gap: 6px;
    height: 32px; padding: 0 14px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.75); font-size: 12.5px; font-weight: 600; cursor: pointer;
  }
  .pill.active { background: #fff; color: #111; border-color: transparent; }
  .req-dot {
    background: #ef4444; color: #fff; font-size: 10.5px; font-weight: 800;
    padding: 1px 6px; border-radius: 999px; line-height: 1.3;
  }
  .search-box {
    flex: 1; min-width: 180px; display: flex; align-items: center; gap: 8px;
    padding: 0 12px; height: 34px; border-radius: 999px;
    background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.12);
  }
  .search-box input { flex: 1; background: transparent; border: none; outline: none; color: #fff; font-size: 12.5px; }

  .server-box {
    padding: 10px 14px; border-radius: 12px; display: flex; align-items: center; gap: 10px; font-size: 12px;
  }
  .server-box input {
    flex: 1; padding: 6px 10px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.14);
    background: rgba(0,0,0,0.3); color: #fff; font-size: 12px;
  }

  .pl-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 14px; }
  .pl-card { border-radius: 16px; padding: 12px; display: flex; flex-direction: column; gap: 7px; }
  .pl-cov {
    position: relative; aspect-ratio: 1; border-radius: 12px; overflow: hidden; background: rgba(255,255,255,0.06);
  }
  .pl-cov img { width: 100%; height: 100%; object-fit: cover; }
  .no-cov { width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; font-size: 36px; opacity: 0.4; }
  .pl-play {
    position: absolute; right: 8px; bottom: 8px; width: 38px; height: 38px; border-radius: 50%;
    border: none; background: #fff; color: #111; display: flex; align-items: center; justify-content: center;
    cursor: pointer; box-shadow: 0 8px 20px rgba(0,0,0,0.5);
  }
  .pl-title { font-size: 14px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pl-author { font-size: 11.5px; color: rgba(255,255,255,0.6); }
  .author-link {
    background: none; border: none; padding: 0; color: rgb(var(--dw-b)); font-size: inherit;
    font-weight: 600; cursor: pointer; text-decoration: underline;
  }
  .pl-desc {
    font-size: 11.5px; color: rgba(255,255,255,0.72);
    display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .pl-tags { display: flex; flex-wrap: wrap; gap: 4px; }
  .tag-chip {
    font-size: 10.5px; padding: 2px 7px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.72); cursor: pointer;
  }
  .pl-foot { display: flex; align-items: center; gap: 6px; margin-top: auto; padding-top: 4px; }
  .act-btn {
    display: inline-flex; align-items: center; gap: 4px; padding: 4px 8px; border-radius: 8px;
    border: 1px solid rgba(255,255,255,0.12); background: rgba(255,255,255,0.05);
    color: rgba(255,255,255,0.85); font-size: 11.5px; cursor: pointer;
  }
  .act-btn.danger:hover { color: #fca5a5; border-color: rgba(239,68,68,0.45); }

  .cta {
    display: inline-flex; align-items: center; gap: 7px; padding: 9px 16px; border-radius: 999px;
    border: none; background: #fff; color: #111; font-size: 13px; font-weight: 700; cursor: pointer;
  }
  .cta.sm { padding: 7px 13px; font-size: 12px; }
  .sec-btn {
    display: inline-flex; align-items: center; gap: 6px; padding: 7px 12px; border-radius: 10px;
    border: 1px solid rgba(255,255,255,0.14); background: rgba(255,255,255,0.07);
    color: #fff; font-size: 12px; font-weight: 600; cursor: pointer;
  }
  .empty { padding: 36px; text-align: center; color: rgba(255,255,255,0.55); font-size: 13px; }

  .modal-bg {
    position: fixed; inset: 0; z-index: 9000; background: rgba(6,8,14,0.75);
    -webkit-backdrop-filter: blur(12px); backdrop-filter: blur(12px); display: flex; align-items: center; justify-content: center;
  }
  .modal {
    width: 400px; max-width: 92vw; max-height: 90vh; overflow-y: auto; padding: 22px; border-radius: 20px;
    display: flex; flex-direction: column; gap: 10px; border: 1px solid rgba(255,255,255,0.16);
  }
  .modal h2 { margin: 0 0 4px; font-size: 18px; }
  .modal input:not([type='checkbox']), .modal select {
    padding: 9px 12px; border-radius: 10px; border: 1px solid rgba(255,255,255,0.14);
    background: rgba(0,0,0,0.35); color: #fff; font-size: 13px;
  }
  .edit-av-row { display: flex; align-items: center; gap: 10px; }
  .chk-row { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: rgba(255,255,255,0.85); cursor: pointer; }
  .link-grid { display: flex; flex-direction: column; gap: 6px; }
  .link-item {
    display: flex; align-items: center; justify-content: space-between; font-size: 12.5px;
    padding: 6px 10px; border-radius: 10px; background: rgba(255,255,255,0.04);
  }
  .linked-ok { color: #86efac; font-weight: 700; font-size: 12px; }
  .tg-box { display: flex; flex-direction: column; gap: 6px; align-items: center; }
  .tg-links { display: flex; gap: 12px; align-items: center; }
  .oauth-btns { display: flex; flex-direction: column; gap: 8px; }
  .oauth-btn {
    display: flex; align-items: center; justify-content: center; gap: 8px;
    padding: 10px; border-radius: 10px; border: none; font-size: 13px; font-weight: 700; cursor: pointer;
  }
  .oauth-btn.tg { background: #229ED9; color: #fff; }
  .oauth-btn.dc { background: #5865F2; color: #fff; }
  .poll-note { font-size: 12px; color: #93c5fd; text-align: center; }
  .link-btn {
    background: none; border: none; color: rgba(255,255,255,0.75); font-size: 11.5px;
    text-decoration: underline; cursor: pointer; padding: 0;
  }
  .sep-line { text-align: center; font-size: 11px; color: rgba(255,255,255,0.45); margin: 4px 0; }
  .mode-switch { display: flex; gap: 6px; }
  .mode-switch button {
    flex: 1; padding: 6px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.7); cursor: pointer;
  }
  .mode-switch button.active { background: rgba(255,255,255,0.18); color: #fff; }
  .modal-wide { width: 460px; }
  .muted-note { font-size: 11.5px; color: rgba(255,255,255,0.5); }
  .role-list { display: flex; flex-direction: column; gap: 6px; }
  .eq-chips-row { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .eq-chip {
    display: inline-flex; align-items: center; gap: 5px; padding: 4px 9px; border-radius: 999px;
    border: 1px solid rgba(255,255,255,0.2); background: rgba(255,255,255,0.1);
    color: #fff; font-size: 11.5px; cursor: pointer;
  }
  .ach-pick-list {
    display: flex; flex-direction: column; gap: 4px; max-height: 190px; overflow-y: auto;
    padding-right: 4px;
  }
  .ach-pick-row {
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
    padding: 7px 10px; border-radius: 10px; border: 1px solid rgba(255,255,255,0.08);
    background: rgba(255,255,255,0.03); color: #fff; font-size: 12px; text-align: left; cursor: pointer;
  }
  .ach-pick-row.pinned { border-color: rgba(168,85,247,0.65); background: rgba(168,85,247,0.16); }
  .ach-pick-act { font-size: 11px; color: rgba(255,255,255,0.65); white-space: nowrap; }
  .err { font-size: 12px; color: #fca5a5; }
</style>
