<script lang="ts">
  import { X, Play, Trash2 } from 'lucide-svelte';
  import { player, formatTime } from '../stores/player.svelte';
  import { thumbCover } from '../utils/covers';
</script>

{#if player.queueOpen}
  <aside class="queue-drawer PlayQueue_root PlayQueue_content">
    <div class="q-head">
      <h3>{player.isWaveMode ? 'Очередь Волны' : `Очередь (${player.upNext.length + player.queue.length})`}</h3>
      <div class="q-head-acts">
        {#if player.upNext.length > 0}
          <button type="button" class="q-clear" onclick={() => player.clearUpNext()} title="Очистить добавленные">
            Очистить
          </button>
        {/if}
        <button class="btn-ghost" onclick={() => (player.queueOpen = false)}>
          <X size={18} />
        </button>
      </div>
    </div>

    <div class="q-list">
      {#if player.isWaveMode}
        {#if player.queueIndex > 0}
          <div class="q-sec">Ранее в волне</div>
          {#each player.queue.slice(Math.max(0, player.queueIndex - 10), player.queueIndex) as track, offset}
            {@const realIdx = Math.max(0, player.queueIndex - 10) + offset}
            <button
              class="q-item past"
              onclick={() => player.playTrack(track, player.queue, realIdx, true)}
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
        {/if}

        {#if player.currentTrack}
          <div class="q-sec">Сейчас играет</div>
          <div class="q-item active">
            <div class="q-cov">
              {#if player.currentTrack.cover_url}
                <img src={thumbCover(player.currentTrack.cover_url, 100)} alt={player.currentTrack.title} />
              {:else}
                <span>♪</span>
              {/if}
            </div>
            <div class="q-meta">
              <div class="q-title">{player.currentTrack.title}</div>
              <div class="q-art">{player.currentTrack.artists.map((a) => a.name).join(', ')}</div>
            </div>
            <span class="q-dur">{formatTime(player.currentTrack.duration_ms / 1000)}</span>
          </div>
        {/if}

        <div class="q-sec">Далее (ваша очередь)</div>
        {#each player.upNext as track, i}
          <div class="q-item-row">
            <button
              class="q-item"
              onclick={() => {
                player.removeFromUpNext(i);
                player.playTrack(track, player.queue, player.queueIndex, true);
              }}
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
            <button type="button" class="q-rm" onclick={() => player.removeFromUpNext(i)} title="Убрать">
              <Trash2 size={13} />
            </button>
          </div>
        {/each}
        <div class="q-wave-hint">
          {player.upNext.length > 0
            ? 'После этих треков Моя волна продолжит подбор автоматически.'
            : 'Следующий трек Моей волны подберётся автоматически. Добавляйте треки кнопкой «+ в очередь».'}
        </div>
      {:else}
        {#if player.upNext.length > 0}
          <div class="q-sec">Далее (добавлено вручную)</div>
          {#each player.upNext as track, i}
            <div class="q-item-row">
              <button
                class="q-item"
                onclick={() => {
                  player.removeFromUpNext(i);
                  player.playTrack(track, player.queue, player.queueIndex, false);
                }}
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
              <button type="button" class="q-rm" onclick={() => player.removeFromUpNext(i)} title="Убрать">
                <Trash2 size={13} />
              </button>
            </div>
          {/each}
          <div class="q-sec" style="margin-top:6px">Список воспроизведения</div>
        {/if}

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
        {#if player.queue.length === 0 && player.upNext.length === 0}
          <div class="q-empty">Очередь пока пуста</div>
        {/if}
      {/if}
    </div>
  </aside>
{/if}

<style>
  .queue-drawer {
    position: fixed;
    top: 68px;
    right: 18px;
    bottom: 112px;
    width: 350px;
    border-radius: 20px;
    padding: 16px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--line);
    box-shadow: 0 24px 56px rgba(0, 0, 0, 0.5);
    color: var(--ink);
  }

  .q-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .q-head-acts {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .q-clear {
    border: 1px solid var(--line);
    background: var(--glass);
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 9px;
    border-radius: 999px;
    cursor: pointer;
  }
  .q-clear:hover { color: var(--ink); border-color: var(--accent-bright); }
  .q-sec {
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--muted);
    padding: 6px 6px 2px;
  }
  .q-item-row {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .q-item-row .q-item { flex: 1; min-width: 0; }
  .q-rm {
    border: none;
    background: none;
    color: var(--muted);
    cursor: pointer;
    padding: 6px;
    border-radius: 8px;
    display: inline-flex;
    align-items: center;
  }
  .q-rm:hover { color: #fca5a5; background: rgba(239, 68, 68, 0.14); }
  .q-item.past { opacity: 0.65; }
  .q-wave-hint {
    margin-top: 8px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--glass);
    border: 1px solid var(--line);
    font-size: 11.5px;
    color: var(--muted);
    line-height: 1.4;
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
    color: var(--ink);
    font-family: inherit;
    text-align: left;
    cursor: pointer;
    width: 100%;
  }

  .q-item:hover {
    background: var(--glass);
  }

  .q-item.active {
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent);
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
