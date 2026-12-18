<script lang="ts">
  import { X, Play } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
  import { thumbCover } from '../utils/covers';
</script>

{#if player.queueOpen && !player.isWaveMode}
  <aside class="queue-drawer PlayQueue_root PlayQueue_content liquid-glass">
    <div class="q-head">
      <h3>Очередь ({player.queue.length})</h3>
      <button class="btn-ghost" onclick={() => (player.queueOpen = false)}>
        <X size={18} />
      </button>
    </div>

    <div class="q-list">
      {#each player.queue as track, i}
        <button
          class="q-item"
          class:active={i === player.queueIndex}
          onclick={() => player.playTrack(track, player.queue, i)}
        >
          <div class="q-cov">
            {#if track.cover_url}
              <img src={thumbCover(track.cover_url, 100)} alt={track.title} loading="lazy" decoding="async" />
            {:else}
              <span>♪</span>
            {/if}
            <div class="q-ov"><Play size={12} fill="currentColor" /></div>
          </div>
          <div class="q-meta">
            <div class="q-title">{track.title}</div>
            <div class="q-art">{track.artists.map((a) => a.name).join(', ')}</div>
          </div>
          <span class="q-dur">{formatTime(track.duration_ms / 1000)}</span>
        </button>
      {/each}
      {#if player.queue.length === 0}
        <div class="q-empty">Очередь пока пуста</div>
      {/if}
    </div>
  </aside>
{/if}

<style>
  .queue-drawer {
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

  .q-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .q-head h3 {
    font-size: 15px;
    font-weight: 700;
  }

  .q-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .q-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 9px;
    border-radius: 10px;
    border: none;
    background: transparent;
    color: #fff;
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    width: 100%;
  }

  .q-item:hover {
    background: rgba(255, 255, 255, 0.08);
  }

  .q-item.active {
    background: rgba(var(--dw-b), 0.18);
    box-shadow: inset 0 0 0 1px rgba(var(--dw-b), 0.35);
  }

  .q-cov {
    position: relative;
    width: 36px;
    height: 36px;
    border-radius: 7px;
    overflow: hidden;
    flex-shrink: 0;
    background: rgba(255, 255, 255, 0.06);
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .q-cov img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .q-ov {
    position: absolute;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    opacity: 0;
  }

  .q-item:hover .q-ov {
    opacity: 1;
  }

  .q-meta {
    min-width: 0;
    flex: 1;
  }

  .q-title {
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .q-art {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.55);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .q-dur {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.45);
    font-variant-numeric: tabular-nums;
  }

  .q-empty {
    padding: 32px 0;
    text-align: center;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.45);
  }
</style>
