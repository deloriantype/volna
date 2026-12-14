<script lang="ts">
  import { onMount } from 'svelte';
  import { player } from '../stores/player.svelte';

  type SvcId = 'yandex' | 'spotify';

  let selected = $state<SvcId[]>([]);
  let el = $state<HTMLDivElement | undefined>();

  const services = $derived(player.likeServices());

  // (Re)initialise the selection every time the picker opens for a track.
  $effect(() => {
    const pk = player.likePicker;
    if (pk) {
      selected = player.defaultLikeSelection(pk.track, services);
    }
  });

  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }

  function toggle(id: SvcId) {
    selected = selected.includes(id) ? selected.filter((x) => x !== id) : [...selected, id];
  }

  function onDocPointerDown(e: PointerEvent) {
    if (!player.likePicker) return;
    const t = e.target as Element | null;
    if (t && t.closest && t.closest('[data-like-pop]')) return;
    player.cancelLikePicker();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && player.likePicker) {
      e.stopPropagation();
      player.cancelLikePicker();
    }
  }

  onMount(() => {
    window.addEventListener('pointerdown', onDocPointerDown, true);
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('pointerdown', onDocPointerDown, true);
      window.removeEventListener('keydown', onKey, true);
    };
  });

  function pos(): { left: number; top: number } {
    const pk = player.likePicker;
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const w = 236;
    const h = 84 + services.length * 36;
    if (pk?.anchor) {
      const a = pk.anchor;
      const left = Math.max(8, Math.min(a.left - 8, vw - w - 8));
      let top = a.bottom + 8;
      if (top + h > vh - 8) top = Math.max(8, a.top - h - 8);
      return { left, top };
    }
    return { left: Math.round(vw / 2 - w / 2), top: Math.max(8, vh - 360 - h) };
  }
</script>

{#if player.likePicker}
  <div
    use:portal
    bind:this={el}
    data-like-pop
    class="like-pop"
    role="dialog"
    aria-label="Куда сохранить лайк"
    style={`left:${pos().left}px; top:${pos().top}px; width:236px`}
  >
    <div class="lp-title">Куда сохранить лайк?</div>

    <div class="lp-row lp-always">
      <span class="lp-check"></span>
      <span class="lp-dot lp-volna">♥</span>
      <span class="lp-name">Волна</span>
      <span class="lp-always-note">всегда</span>
    </div>

    {#each services as svc}
      <button
        type="button"
        class="lp-row lp-opt"
        class:on={selected.includes(svc.id)}
        onclick={() => toggle(svc.id)}
      >
        <span class="lp-check" class:on={selected.includes(svc.id)}>
          {selected.includes(svc.id) ? '✓' : ''}
        </span>
        <span class="lp-dot" class:lp-ym={svc.id === 'yandex'} class:lp-sp={svc.id === 'spotify'}>
          {svc.id === 'yandex' ? 'Я' : 'S'}
        </span>
        <span class="lp-name">{svc.label}</span>
      </button>
    {/each}

    <div class="lp-actions">
      <button
        type="button"
        class="lp-go"
        disabled={player.likePickBusy}
        onclick={() => player.confirmLikePicker(selected)}
      >
        ♥ Лайкнуть
      </button>
      <button type="button" class="lp-cancel" onclick={() => player.cancelLikePicker()}>
        Отмена
      </button>
    </div>
  </div>
{/if}

<style>
  .like-pop {
    position: fixed;
    z-index: 10000;
    padding: 10px 10px 10px;
    border-radius: 14px;
    background: rgba(20, 20, 28, 0.97);
    backdrop-filter: blur(18px);
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow:
      0 18px 42px -12px rgba(0, 0, 0, 0.75),
      inset 0 1px 0 rgba(255, 255, 255, 0.1);
    color: #fff;
    font-family: inherit;
    animation: lpIn 0.16s ease-out;
  }
  @keyframes lpIn {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.97);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  .lp-title {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.02em;
    opacity: 0.7;
    padding: 2px 6px 8px;
  }
  .lp-row {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 6px 6px;
    border-radius: 9px;
    border: none;
    background: transparent;
    color: #fff;
    font: inherit;
    font-size: 13.5px;
    text-align: left;
  }
  .lp-always {
    opacity: 0.9;
  }
  .lp-opt {
    cursor: pointer;
  }
  .lp-opt:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .lp-check {
    width: 17px;
    height: 17px;
    flex: none;
    border-radius: 5px;
    border: 1.5px solid rgba(255, 255, 255, 0.35);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    font-weight: 800;
    line-height: 1;
  }
  .lp-check.on {
    border-color: #ff3b6b;
    background: #ff3b6b;
    color: #fff;
  }
  .lp-always .lp-check {
    border-color: #ff3b6b;
    background: #ff3b6b;
  }
  .lp-dot {
    width: 22px;
    height: 22px;
    flex: none;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    font-weight: 800;
    color: #111;
  }
  .lp-volna {
    background: linear-gradient(135deg, #ff4d7d, #ff8fb1);
    color: #fff;
  }
  .lp-ym {
    background: #ffd60a;
    color: #1a1a1a;
  }
  .lp-sp {
    background: #1db954;
    color: #0b0b0b;
  }
  .lp-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lp-always-note {
    font-size: 11px;
    opacity: 0.45;
  }
  .lp-actions {
    display: flex;
    gap: 7px;
    margin-top: 8px;
    padding: 0 2px;
  }
  .lp-go {
    flex: 1;
    height: 32px;
    border: none;
    border-radius: 9px;
    background: linear-gradient(135deg, #ff3b6b, #ff5c8a);
    color: #fff;
    font: inherit;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
  }
  .lp-go:hover {
    filter: brightness(1.08);
  }
  .lp-go:disabled {
    opacity: 0.6;
    cursor: default;
  }
  .lp-cancel {
    height: 32px;
    padding: 0 10px;
    border-radius: 9px;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: transparent;
    color: rgba(255, 255, 255, 0.75);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .lp-cancel:hover {
    background: rgba(255, 255, 255, 0.08);
  }
</style>
