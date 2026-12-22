<script lang="ts">
  import { achievements } from '../stores/achievements.svelte';
  import { Trophy } from 'lucide-svelte';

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
    pointer-events: none;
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
</style>
