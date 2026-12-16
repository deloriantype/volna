<script lang="ts">
  import { X, ShieldCheck, Sparkles, Save, Trash2 } from 'lucide-svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { player, formatTime } from '../stores/player.svelte';

  const track = $derived(player.betterInfoTrack ?? player.currentTrack);
  const slopless = $derived(track ? (track.slopless ?? player.sloplessMap[track.id]) : undefined);

  let ovTitle = $state('');
  let ovArtist = $state('');
  let ovCover = $state('');
  let ovAudio = $state('');

  $effect(() => {
    if (track) {
      ovTitle = track.title;
      ovArtist = track.artists.map((a) => a.name).join(', ');
      ovCover = track.cover_url ?? '';
      ovAudio = '';
    }
  });

  async function saveOverride() {
    if (!track) return;
    await invoke('save_fckcensor_override', {
      overrideItem: {
        entity_type: 'track',
        entity_id: track.id,
        title: ovTitle.trim() || null,
        artist_name: ovArtist.trim() || null,
        cover_url: ovCover.trim() || null,
        audio_url: ovAudio.trim() || null,
      },
    });
    player.showToast('Подмена FckCensor сохранена');
  }

  async function clearOverride() {
    if (!track) return;
    await invoke('delete_fckcensor_override', {
      entityType: 'track',
      entityId: track.id,
    });
    player.showToast('Пользовательская подмена удалена');
  }
</script>

{#if player.betterInfoOpen && track}
  <aside class="drawer liquid-glass">
    <div class="drawer-head">
      <h3>BetterInfo & FckCensor</h3>
      <button class="btn-ghost" onclick={() => (player.betterInfoOpen = false)}>
        <X size={18} />
      </button>
    </div>

    <div class="drawer-body">
      <div class="info-grid">
        <div class="kv"><span>ID</span><b>{track.id}</b></div>
        <div class="kv"><span>Источник</span><b>{track.source === 'yandex' ? 'Яндекс Музыка' : track.source === 'spotify' ? 'Spotify' : 'SoundCloud'}</b></div>
        <div class="kv"><span>Длительность</span><b>{formatTime(track.duration_ms / 1000)}</b></div>
        <div class="kv"><span>Качество</span><b>{track.codec ?? 'mp3'} {track.bitrate ? `${track.bitrate} kbps` : ''}</b></div>
        {#if track.album}
          <div class="kv"><span>Альбом</span><b>{track.album.title} {track.album.year ? `(${track.album.year})` : ''}</b></div>
          {#if track.album.genre}
            <div class="kv"><span>Жанр</span><b>{track.album.genre}</b></div>
          {/if}
          {#if track.album.label}
            <div class="kv"><span>Лейбл</span><b>{track.album.label}</b></div>
          {/if}
        {/if}
        <div class="kv">
          <span><ShieldCheck size={13} /> FckCensor</span>
          <b>{track.fckcensor_applied ? 'Подмена активна' : 'Оригинал'}</b>
        </div>
        <div class="kv">
          <span><Sparkles size={13} /> Slopless</span>
          <b>
            {#if slopless}
              {slopless.is_ai ? `ИИ (${slopless.score}%)` : 'Живой артист'}
            {:else}
              Не проверено / Чисто
            {/if}
          </b>
        </div>
      </div>

      <div class="divider"></div>

      <h4>Ручная подмена (FckCensor)</h4>
      <div class="form">
        <label>
          Название трека
          <input bind:value={ovTitle} />
        </label>
        <label>
          Исполнитель
          <input bind:value={ovArtist} />
        </label>
        <label>
          URL обложки
          <input bind:value={ovCover} placeholder="https://..." />
        </label>
        <label>
          Прямой URL аудио (MP3/AAC)
          <input bind:value={ovAudio} placeholder="https://... (опционально)" />
        </label>
        <div class="form-btns">
          <button class="primary-btn" onclick={saveOverride}>
            <Save size={14} /> Сохранить подмену
          </button>
          <button class="danger-btn" onclick={clearOverride} title="Сбросить подмену">
            <Trash2 size={14} />
          </button>
        </div>
      </div>
    </div>
  </aside>
{/if}

<style>
  .drawer {
    position: fixed;
    top: 42px;
    right: 14px;
    bottom: 108px;
    width: 340px;
    border-radius: 18px;
    padding: 16px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .drawer-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .drawer-head h3 {
    font-size: 15px;
    font-weight: 700;
  }

  .drawer-body {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .info-grid {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .kv {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 12px;
    padding: 6px 10px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.04);
  }

  .kv span {
    color: rgba(255, 255, 255, 0.55);
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .kv b {
    color: #fff;
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .divider {
    height: 1px;
    background: rgba(255, 255, 255, 0.1);
  }

  h4 {
    font-size: 13px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.88);
  }

  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 11px;
    color: rgba(255, 255, 255, 0.6);
  }

  input {
    padding: 8px 10px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.12);
    background: rgba(0, 0, 0, 0.32);
    color: #fff;
    font-size: 12px;
    font-family: inherit;
    outline: none;
  }

  input:focus {
    border-color: rgb(var(--dw-b));
  }

  .form-btns {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }

  .primary-btn {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 9px 12px;
    border-radius: 10px;
    border: none;
    background: rgb(var(--dw-b));
    color: #070910;
    font-weight: 700;
    font-size: 12px;
    cursor: pointer;
  }

  .danger-btn {
    padding: 9px 11px;
    border-radius: 10px;
    border: 1px solid rgba(239, 68, 68, 0.35);
    background: rgba(239, 68, 68, 0.14);
    color: #ef4444;
    cursor: pointer;
  }
</style>
