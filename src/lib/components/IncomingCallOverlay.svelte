<script lang="ts">
  import { Phone, PhoneOff, Mic, MicOff, Volume2 } from 'lucide-svelte';
  import { cloud } from '../stores/cloud.svelte';

  let videoEl: HTMLVideoElement | undefined = $state();
  let elapsedSec = $state(0);

  $effect(() => {
    if (videoEl && cloud.callHasVideo && cloud.callRemoteStream) {
      videoEl.srcObject = cloud.callRemoteStream;
    } else if (videoEl) {
      videoEl.srcObject = null;
    }
  });

  $effect(() => {
    if (!cloud.activeCall || !cloud.callStartedAt) {
      elapsedSec = 0;
      return;
    }
    const update = () => {
      elapsedSec = Math.max(0, Math.floor((Date.now() - cloud.callStartedAt) / 1000));
    };
    update();
    const id = setInterval(update, 1000);
    return () => clearInterval(id);
  });

  function fmtDur(sec: number): string {
    const m = Math.floor(sec / 60);
    const s = sec % 60;
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }
</script>

{#if cloud.incomingCall}
  <div class="call-toast liquid-glass">
    <div class="c-av">
      {#if cloud.incomingCall.callerAvatar}
        <img src={cloud.incomingCall.callerAvatar} alt={cloud.incomingCall.callerName} />
      {:else}
        <Phone size={18} />
      {/if}
    </div>
    <div class="c-info">
      <div class="c-title">Входящий звонок</div>
      <div class="c-sub">{cloud.incomingCall.callerName}</div>
    </div>
    <div class="c-acts">
      <button type="button" class="c-btn ok" onclick={() => cloud.acceptIncomingCall()} title="Ответить">
        <Phone size={14} /> Ответить
      </button>
      <button type="button" class="c-btn no" onclick={() => cloud.declineIncomingCall()} title="Сбросить">
        <PhoneOff size={14} />
      </button>
    </div>
  </div>
{:else if cloud.activeCall}
  <div class="call-wrap">
    {#if cloud.callHasVideo && cloud.callRemoteStream}
      <div class="call-vid-box liquid-glass">
        <video bind:this={videoEl} autoplay playsinline muted></video>
      </div>
    {/if}
    <div class="call-toast liquid-glass active">
      <div class="c-av on"><Phone size={17} /></div>
      <div class="c-info">
        <div class="c-title">
          {cloud.activeCall.connected ? `На связи • ${fmtDur(elapsedSec)}` : 'Подключение...'}
        </div>
        <div class="c-sub">{cloud.activeCall.callerName}</div>
        <div class="c-vol">
          <Volume2 size={12} />
          <input
            type="range"
            min="0"
            max="1"
            step="0.05"
            value={cloud.callVolume}
            oninput={(e) => cloud.setCallVolume(Number(e.currentTarget.value))}
          />
        </div>
      </div>
      <div class="c-acts">
        <button type="button" class="c-btn sec" onclick={() => cloud.toggleCallMute()} title={cloud.activeCall.muted ? 'Включить микрофон' : 'Выключить микрофон'}>
          {#if cloud.activeCall.muted}<MicOff size={14} />{:else}<Mic size={14} />{/if}
        </button>
        <button type="button" class="c-btn no" onclick={() => cloud.endActiveCall()} title="Завершить звонок">
          <PhoneOff size={14} />
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .call-wrap {
    position: fixed;
    right: 20px;
    bottom: 92px;
    z-index: 9750;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 8px;
  }
  .call-vid-box {
    width: 260px;
    aspect-ratio: 16 / 10;
    border-radius: 16px;
    overflow: hidden;
    border: 1px solid rgba(168, 85, 247, 0.55);
    background: #0b0d14;
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.72);
  }
  .call-vid-box video {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .call-toast {
    position: fixed;
    right: 20px;
    bottom: 92px;
    z-index: 9750;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: 16px;
    background: rgba(14, 16, 26, 0.94);
    border: 1px solid rgba(74, 222, 128, 0.55);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.72);
    max-width: 360px;
  }
  .call-wrap .call-toast {
    position: static;
  }
  .call-toast.active { border-color: rgba(168, 85, 247, 0.6); }
  .c-av {
    width: 40px; height: 40px; border-radius: 50%; overflow: hidden; flex-shrink: 0;
    background: rgba(74, 222, 128, 0.22); color: #86efac;
    display: flex; align-items: center; justify-content: center;
  }
  .c-av.on { background: rgba(168, 85, 247, 0.26); color: #d8b4fe; }
  .c-av img { width: 100%; height: 100%; object-fit: cover; }
  .c-info { min-width: 0; flex: 1; }
  .c-title { font-size: 13px; font-weight: 800; color: #fff; }
  .c-sub { font-size: 11.5px; color: rgba(255, 255, 255, 0.68); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .c-vol {
    display: flex; align-items: center; gap: 6px; margin-top: 5px; color: rgba(255,255,255,0.65);
  }
  .c-vol input {
    width: 96px; height: 4px; accent-color: rgb(var(--dw-b)); cursor: pointer;
  }
  .c-acts { display: flex; gap: 6px; }
  .c-btn {
    display: inline-flex; align-items: center; gap: 5px; padding: 7px 11px; border-radius: 999px;
    border: none; font-size: 12px; font-weight: 700; cursor: pointer;
  }
  .c-btn.ok { background: #22c55e; color: #fff; }
  .c-btn.no { background: rgba(239, 68, 68, 0.24); color: #fca5a5; border: 1px solid rgba(239, 68, 68, 0.45); }
  .c-btn.sec { background: rgba(255, 255, 255, 0.1); color: #fff; border: 1px solid rgba(255, 255, 255, 0.18); }
</style>
