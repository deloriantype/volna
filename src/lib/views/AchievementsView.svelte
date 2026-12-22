<script lang="ts">
  import { Trophy, Pin, Lock } from 'lucide-svelte';
  import { ACHIEVEMENTS, achievements, type AchievementRarity } from '../stores/achievements.svelte';

  let filter = $state<'all' | 'unlocked' | 'locked'>('all');

  const rarityLabel: Record<AchievementRarity, string> = {
    common: 'Обычное',
    rare: 'Редкое',
    epic: 'Эпическое',
    legendary: 'Легендарное',
  };

  const items = $derived.by(() => {
    return ACHIEVEMENTS.filter((a) => {
      const isUnl = !!achievements.unlocked[a.id];
      if (filter === 'unlocked') return isUnl;
      if (filter === 'locked') return !isUnl;
      return true;
    });
  });

  const equippedDefs = $derived(
    achievements.equipped
      .map((id) => ACHIEVEMENTS.find((a) => a.id === id))
      .filter((x): x is NonNullable<typeof x> => !!x)
  );

  function formatProgress(id: string, target: number): string {
    const val = Math.min(target, achievements.progress[id] ?? 0);
    if (target >= 3600) {
      return `${(val / 3600).toFixed(1)} / ${Math.round(target / 3600)} ч`;
    }
    return `${val} / ${target}`;
  }
</script>

<div class="ach-view">
  <div class="ach-hero liquid-glass">
    <div class="ach-hero-icon"><Trophy size={30} /></div>
    <div class="ach-hero-meta">
      <div class="ach-kicker">ПРОФИЛЬ И БЕЙДЖИ</div>
      <h1>Достижения</h1>
      <div class="ach-sub">
        Открыто {achievements.unlockedCount} из {ACHIEVEMENTS.length} • можно закрепить до 3 бейджей в сайдбаре
      </div>
      {#if equippedDefs.length > 0}
        <div class="equipped-row">
          {#each equippedDefs as eq}
            <span class="eq-badge rarity-{eq.rarity}">{eq.icon} {eq.badgeLabel}</span>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <div class="filter-pills">
    <button class="pill" class:active={filter === 'all'} onclick={() => (filter = 'all')}>
      Все ({ACHIEVEMENTS.length})
    </button>
    <button class="pill" class:active={filter === 'unlocked'} onclick={() => (filter = 'unlocked')}>
      Открытые ({achievements.unlockedCount})
    </button>
    <button class="pill" class:active={filter === 'locked'} onclick={() => (filter = 'locked')}>
      В процессе ({ACHIEVEMENTS.length - achievements.unlockedCount})
    </button>
  </div>

  <div class="ach-grid">
    {#each items as a (a.id)}
      {@const unlockedAt = achievements.unlocked[a.id]}
      {@const cur = Math.min(a.target, achievements.progress[a.id] ?? 0)}
      {@const pct = Math.round((cur / Math.max(1, a.target)) * 100)}
      {@const isEq = achievements.equipped.includes(a.id)}
      <div class="ach-card liquid-glass rarity-{a.rarity}" class:locked={!unlockedAt}>
        <div class="card-top">
          <div class="card-ico">{a.icon}</div>
          <div class="card-info">
            <div class="card-title-row">
              <span class="card-title">{a.title}</span>
              <span class="rar-tag rarity-{a.rarity}">{rarityLabel[a.rarity]}</span>
            </div>
            <div class="card-desc">{a.desc}</div>
          </div>
        </div>

        <div class="prog-row">
          <div class="prog-bar">
            <div class="prog-fill rarity-{a.rarity}" style="width: {unlockedAt ? 100 : pct}%"></div>
          </div>
          <span class="prog-txt">{unlockedAt ? 'Открыто' : formatProgress(a.id, a.target)}</span>
        </div>

        <div class="card-foot">
          {#if unlockedAt}
            <button
              type="button"
              class="pin-btn"
              class:active={isEq}
              onclick={() => achievements.toggleEquip(a.id)}
            >
              <Pin size={12} /> {isEq ? 'Закреплено в профиле' : `Закрепить «${a.badgeLabel}»`}
            </button>
          {:else}
            <span class="lock-hint"><Lock size={12} /> Бейдж: {a.badgeLabel}</span>
          {/if}
        </div>
      </div>
    {/each}
  </div>
</div>

<style>
  .ach-view { display: flex; flex-direction: column; gap: 18px; }
  .ach-hero {
    border-radius: 20px; padding: 22px 24px; display: flex; align-items: center; gap: 20px;
  }
  .ach-hero-icon {
    width: 64px; height: 64px; border-radius: 18px; flex-shrink: 0;
    background: linear-gradient(135deg, rgba(250, 204, 21, 0.25), rgba(168, 85, 247, 0.25));
    border: 1px solid rgba(250, 204, 21, 0.35);
    color: #fbbf24; display: flex; align-items: center; justify-content: center;
  }
  .ach-kicker { font-size: 11px; font-weight: 700; letter-spacing: 0.08em; color: rgb(var(--dw-b)); }
  .ach-hero-meta h1 { margin: 4px 0 6px; font-size: 28px; font-weight: 900; }
  .ach-sub { font-size: 13px; color: rgba(255, 255, 255, 0.65); }
  .equipped-row { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .eq-badge {
    font-size: 11.5px; font-weight: 700; padding: 4px 10px; border-radius: 999px;
    background: rgba(255, 255, 255, 0.1); border: 1px solid rgba(255, 255, 255, 0.18);
  }
  .filter-pills { display: flex; gap: 8px; flex-wrap: wrap; }
  .pill {
    height: 30px; padding: 0 14px; border-radius: 999px; border: 1px solid rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05); color: rgba(255,255,255,0.75);
    font-size: 12.5px; font-weight: 600; cursor: pointer;
  }
  .pill.active { background: #fff; color: #111; border-color: transparent; }

  .ach-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 12px;
  }
  .ach-card {
    border-radius: 16px; padding: 14px 16px; display: flex; flex-direction: column; gap: 10px;
    border: 1px solid rgba(255,255,255,0.1);
  }
  .ach-card.locked { opacity: 0.62; }
  .ach-card.rarity-legendary:not(.locked) { border-color: rgba(250, 204, 21, 0.4); }
  .ach-card.rarity-epic:not(.locked) { border-color: rgba(168, 85, 247, 0.35); }
  .card-top { display: flex; gap: 12px; align-items: flex-start; }
  .card-ico {
    width: 42px; height: 42px; border-radius: 12px; font-size: 20px; flex-shrink: 0;
    background: rgba(255,255,255,0.07); display: flex; align-items: center; justify-content: center;
  }
  .card-info { flex: 1; min-width: 0; }
  .card-title-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .card-title { font-size: 14px; font-weight: 700; color: #fff; }
  .rar-tag { font-size: 10px; font-weight: 700; padding: 2px 7px; border-radius: 999px; background: rgba(255,255,255,0.08); }
  .rar-tag.rarity-rare { color: #38bdf8; }
  .rar-tag.rarity-epic { color: #c084fc; }
  .rar-tag.rarity-legendary { color: #facc15; }
  .card-desc { font-size: 12px; color: rgba(255,255,255,0.65); margin-top: 3px; line-height: 1.35; }
  .prog-row { display: flex; align-items: center; gap: 10px; }
  .prog-bar { flex: 1; height: 5px; border-radius: 99px; background: rgba(255,255,255,0.1); overflow: hidden; }
  .prog-fill { height: 100%; border-radius: 99px; background: rgb(var(--dw-b)); }
  .prog-fill.rarity-legendary { background: #facc15; }
  .prog-fill.rarity-epic { background: #a855f7; }
  .prog-txt { font-size: 11px; color: rgba(255,255,255,0.6); font-variant-numeric: tabular-nums; white-space: nowrap; }
  .card-foot { display: flex; align-items: center; justify-content: space-between; }
  .pin-btn {
    display: inline-flex; align-items: center; gap: 5px; font-size: 11.5px; font-weight: 600;
    padding: 5px 10px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.14);
    background: rgba(255,255,255,0.06); color: rgba(255,255,255,0.85); cursor: pointer;
  }
  .pin-btn.active { background: rgba(var(--dw-a), 0.35); border-color: rgb(var(--dw-b)); color: #fff; }
  .lock-hint { display: inline-flex; align-items: center; gap: 5px; font-size: 11px; color: rgba(255,255,255,0.45); }
</style>
