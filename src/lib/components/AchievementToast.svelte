<script lang="ts">
  import { achievements } from '../stores/achievements.svelte';
  import { Trophy, X } from 'lucide-svelte';

  const item = $derived(achievements.currentToast);
</script>

{#if item}
  <div class="ach-toast liquid-glass rarity-{item.rarity}" role="status" aria-live="polite">
    <div class="ach-icon">{item.icon}</div>
    <div class="ach-body">
      <div class="ach-kicker">
        <Trophy size={11} /> ДОСТИЖЕНИЕ ПОЛУЧЕНО
      </div>
      <div class="ach-title">{item.title}</div>
      <div class="ach-desc">{item.desc}</div>
    </div>
    <button
      type="button"
      class="ach-close"
      onclick={() => achievements.dismissToast()}
      title="Закрыть уведомление"
    >
      <X size={14} />
    </button>
  </div>
{/if}

{#if achievements.specialPopup}
  {@const sp = achievements.specialPopup}
  <div
    class="sp-bg"
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onclick={() => achievements.dismissSpecialPopup()}
    onkeydown={(e) => e.key === 'Escape' && achievements.dismissSpecialPopup()}
  >
    <div class="sp-card liquid-glass" role="presentation" onclick={(e) => e.stopPropagation()}>
      <div class="sp-icon">{sp.icon}</div>
      <div class="sp-kicker">ОСОБОЕ ПОСВЯЩЕНИЕ</div>
      <div class="sp-title">{sp.title}</div>
      <div class="sp-text">{sp.text}</div>
      <button type="button" class="sp-btn" onclick={() => achievements.dismissSpecialPopup()}>
        Принять титул ⚔️
      </button>
    </div>
  </div>
{/if}

<style>
  .ach-toast {
    position: fixed;
    top: 52px;
    right: 22px;
    z-index: 9500;
    width: 320px;
    padding: 12px 14px;
    border-radius: 16px;
    display: flex;
    align-items: center;
    gap: 12px;
    background: rgba(14, 16, 24, 0.9);
    border: 1px solid rgba(255, 255, 255, 0.16);
    box-shadow: 0 18px 42px rgba(0, 0, 0, 0.65);
    animation: achSlideIn 0.32s cubic-bezier(0.22, 1, 0.36, 1);
    pointer-events: auto;
  }
  .ach-close {
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.08);
    color: rgba(255, 255, 255, 0.72);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex-shrink: 0;
    align-self: flex-start;
  }
  .ach-close:hover {
    background: rgba(255, 255, 255, 0.18);
    color: #fff;
  }
  .ach-toast.rarity-rare { border-color: rgba(56, 189, 248, 0.5); }
  .ach-toast.rarity-epic { border-color: rgba(168, 85, 247, 0.55); }
  .ach-toast.rarity-legendary {
    border-color: rgba(250, 204, 21, 0.68);
    box-shadow: 0 18px 44px rgba(250, 204, 21, 0.18);
  }
  .ach-icon {
    width: 44px;
    height: 44px;
    border-radius: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 22px;
    background: rgba(255, 255, 255, 0.08);
    flex-shrink: 0;
  }
  .ach-body { min-width: 0; flex: 1; }
  .ach-kicker {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.06em;
    color: #fbbf24;
  }
  .ach-title {
    font-size: 14px;
    font-weight: 800;
    color: #fff;
    margin-top: 2px;
  }
  .ach-desc {
    font-size: 11.5px;
    color: rgba(255, 255, 255, 0.68);
    margin-top: 2px;
    line-height: 1.3;
  }
  @keyframes achSlideIn {
    from { opacity: 0; transform: translateX(24px) scale(0.96); }
    to { opacity: 1; transform: translateX(0) scale(1); }
  }
  .sp-bg {
    position: fixed;
    inset: 0;
    z-index: 9800;
    background: rgba(5, 7, 12, 0.78);
    -webkit-backdrop-filter: blur(12px);
    backdrop-filter: blur(12px);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 20px;
  }
  .sp-card {
    width: min(440px, 100%);
    padding: 26px 24px;
    border-radius: 22px;
    text-align: center;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    background: rgba(16, 18, 28, 0.96);
    border: 1px solid rgba(250, 204, 21, 0.55);
    box-shadow: 0 24px 64px rgba(250, 204, 21, 0.22);
    animation: achSlideIn 0.28s cubic-bezier(0.22, 1, 0.36, 1);
  }
  .sp-icon {
    width: 64px;
    height: 64px;
    border-radius: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 34px;
    background: rgba(250, 204, 21, 0.14);
    border: 1px solid rgba(250, 204, 21, 0.35);
  }
  .sp-kicker {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.1em;
    color: #fbbf24;
  }
  .sp-title {
    font-size: 20px;
    font-weight: 900;
    color: #fff;
  }
  .sp-text {
    font-size: 13.5px;
    line-height: 1.5;
    color: rgba(255, 255, 255, 0.86);
  }
  .sp-btn {
    margin-top: 6px;
    padding: 10px 20px;
    border-radius: 999px;
    border: none;
    background: #fbbf24;
    color: #111;
    font-size: 13.5px;
    font-weight: 800;
    cursor: pointer;
  }
</style>
