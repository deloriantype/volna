<script lang="ts">
  import { X, Radio, Copy, LogOut, Users } from 'lucide-svelte';
  import { writeText } from '@tauri-apps/plugin-clipboard-manager';
  import { cloud } from '../stores/cloud.svelte';
  import { player } from '../stores/player.svelte';
</script>

{#if cloud.jamDrawerOpen && cloud.jamCode}
  <aside class="jam-drawer liquid-glass" aria-label="Volna Jam">
    <div class="jd-head">
      <div class="jd-title"><Radio size={16} /> Volna Jam</div>
      <button type="button" class="jd-close" onclick={() => (cloud.jamDrawerOpen = false)}>
        <X size={16} />
      </button>
    </div>

    <div class="jd-code-box">
      <div>
        <div class="jd-lbl">КОД КОМНАТЫ</div>
        <div class="jd-code">{cloud.jamCode}</div>
      </div>
      <button
        type="button"
        class="jd-btn"
        onclick={async () => {
          const shareUrl = cloud.getJamShareUrl();
          if (shareUrl) {
            await writeText(shareUrl);
            player.showToast('Кликабельная ссылка на Jam скопирована');
          }
        }}
      >
        <Copy size={13} /> Ссылка
      </button>
    </div>

    <div class="jd-status" class:err={!!cloud.jamError}>
      {#if cloud.jamError}
        <span>{cloud.jamError}</span>
        <button type="button" class="jd-btn" onclick={() => cloud.reconnectJam()}>Повторить</button>
      {:else}
        {cloud.jamConnected ? 'Подключено • синхронизация активна' : 'Подключение...'}
      {/if}
    </div>

    {#if cloud.jamCurrentTrack}
      <div class="jd-now">
        {#if cloud.jamCurrentTrack.cover_url}
          <img src={cloud.jamCurrentTrack.cover_url} alt={cloud.jamCurrentTrack.title} />
        {/if}
        <div class="jd-now-info">
          <div class="jd-now-title">{cloud.jamCurrentTrack.title}</div>
          <div class="jd-now-art">{cloud.jamCurrentTrack.artists.map((a) => a.name).join(', ')}</div>
        </div>
      </div>
    {/if}

    {#if cloud.jamIsHost}
      <label class="jd-check">
        <input
          type="checkbox"
          checked={cloud.jamAllowGuestsControl}
          onchange={(e) => cloud.setJamGuestControl(e.currentTarget.checked)}
        />
        <span>Гости могут управлять плеером</span>
      </label>
    {/if}

    <div class="jd-sec">
      <div class="jd-lbl"><Users size={12} /> УЧАСТНИКИ ({cloud.jamMembers.length})</div>
      <div class="jd-members">
        {#each cloud.jamMembers as m}
          <div class="jd-mem">
            <span>{m.name}</span>
            {#if m.isHost}<span class="host-tag">ХОСТ</span>{/if}
          </div>
        {/each}
      </div>
    </div>

    {#if cloud.friends.length > 0}
      <div class="jd-sec jd-friends-sec">
        <div class="jd-lbl">ПОЗВАТЬ ДРУЗЕЙ</div>
        <div class="jd-members">
          {#each cloud.friends as f (f.id)}
            {@const isOn = !!(cloud.onlineMap[f.id]?.online || f.online)}
            <div class="jd-mem">
              <span class="jd-fname">
                <span class="jd-dot" class:on={isOn}></span>
                {f.username}
              </span>
              <button type="button" class="jd-btn" onclick={() => cloud.inviteFriendToJam(f.id, f.username)}>
                Позвать
              </button>
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <button type="button" class="jd-leave" onclick={() => cloud.leaveJam()}>
      <LogOut size={14} /> Покинуть Jam
    </button>
  </aside>
{/if}

<style>
  .jam-drawer {
    position: fixed;
    top: 56px;
    right: 16px;
    bottom: 98px;
    width: 300px;
    z-index: 60;
    border-radius: 18px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(13, 15, 23, 0.92);
    backdrop-filter: blur(24px);
    box-shadow: 0 22px 48px rgba(0, 0, 0, 0.65);
  }
  .jd-head { display: flex; align-items: center; justify-content: space-between; }
  .jd-title { display: flex; align-items: center; gap: 8px; font-weight: 800; font-size: 15px; color: #fff; }
  .jd-close {
    width: 28px; height: 28px; border-radius: 50%; border: none;
    background: rgba(255, 255, 255, 0.08); color: #fff; cursor: pointer;
    display: flex; align-items: center; justify-content: center;
  }
  .jd-code-box {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    padding: 10px 12px; border-radius: 12px;
    background: rgba(var(--dw-a), 0.18); border: 1px solid rgba(var(--dw-b), 0.35);
  }
  .jd-lbl { font-size: 10px; font-weight: 800; letter-spacing: 0.06em; color: rgba(255,255,255,0.6); display: flex; align-items: center; gap: 5px; }
  .jd-code { font-family: monospace; font-size: 18px; font-weight: 900; letter-spacing: 0.12em; color: #fff; }
  .jd-btn {
    display: inline-flex; align-items: center; gap: 5px; padding: 6px 10px; border-radius: 9px;
    border: 1px solid rgba(255,255,255,0.16); background: rgba(255,255,255,0.1);
    color: #fff; font-size: 11.5px; font-weight: 600; cursor: pointer;
  }
  .jd-status { font-size: 12px; color: #86efac; display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .jd-status.err { color: #fca5a5; }
  .jd-now {
    display: flex; align-items: center; gap: 10px; padding: 8px 10px;
    border-radius: 12px; background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.08);
  }
  .jd-now img { width: 38px; height: 38px; border-radius: 8px; object-fit: cover; flex-shrink: 0; }
  .jd-now-info { min-width: 0; flex: 1; }
  .jd-now-title { font-size: 12.5px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .jd-now-art { font-size: 11px; color: rgba(255,255,255,0.62); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .jd-check { display: flex; align-items: center; gap: 8px; font-size: 12px; color: rgba(255,255,255,0.85); cursor: pointer; }
  .jd-sec { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 8px; }
  .jd-members { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; }
  .jd-mem {
    display: flex; align-items: center; justify-content: space-between;
    padding: 7px 10px; border-radius: 10px; background: rgba(255,255,255,0.05); font-size: 12.5px;
  }
  .host-tag { font-size: 9.5px; font-weight: 800; padding: 2px 6px; border-radius: 99px; background: rgb(var(--dw-a)); color: #fff; }
  .jd-friends-sec { max-height: 150px; }
  .jd-fname { display: flex; align-items: center; gap: 6px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .jd-dot { width: 7px; height: 7px; border-radius: 50%; background: rgba(255,255,255,0.22); flex-shrink: 0; }
  .jd-dot.on { background: #4ade80; box-shadow: 0 0 6px #4ade80; }
  .jd-leave {
    display: flex; align-items: center; justify-content: center; gap: 6px;
    padding: 9px; border-radius: 10px; border: 1px solid rgba(239, 68, 68, 0.35);
    background: rgba(239, 68, 68, 0.14); color: #fca5a5; font-size: 12.5px; font-weight: 700; cursor: pointer;
  }
</style>
