<script lang="ts">
  import { onMount } from 'svelte';
  import { player, type Track } from '../stores/player.svelte';

  let {
    track,
    size = 18,
    testId = true,
    variant = 'ghost',
  }: {
    track: Track | null | undefined;
    size?: number;
    testId?: boolean;
    variant?: 'ghost' | 'circle';
  } = $props();

  let anim = $state<'' | 'pop' | 'unpop'>('');
  let btn: HTMLButtonElement | undefined = $state();

  const liked = $derived(player.isLiked(track));

  function burst(on: boolean) {
    if (!btn) return;
    const r = btn.getBoundingClientRect();
    if (!r.width && !r.height) return;
    const x = r.left + r.width / 2;
    const y = r.top + r.height / 2;
    const p5 = player.skin.startsWith('persona');
    const light = player.skin.endsWith('light');
    const cols = on
      ? p5
        ? light
          ? ['#ff244c', '#243bff', '#12131a']
          : ['#00d4ff', '#ff1e56', '#f4f1ea']
        : ['#ff3b6b', '#ff8fb1', `rgb(${player.colors.b.join(',')})`]
      : ['#9aa0b4'];
    const glyphs = p5 ? ['★', '◆', '✦'] : ['♥', '♥', '✦'];
    const n = on ? 13 : 5;

    const ring = document.createElement('span');
    ring.className = 'like-ring';
    ring.style.cssText = `left:${x}px;top:${y}px;--c:${on ? cols[0] : '#9aa0b4'}`;
    document.body.appendChild(ring);
    setTimeout(() => ring.remove(), 700);

    for (let i = 0; i < n; i++) {
      const a = (Math.PI * 2 * i) / n + Math.random() * 0.5;
      const d = on ? 36 + Math.random() * 46 : 14 + Math.random() * 18;
      const s = document.createElement('span');
      s.className = 'like-particle' + (on ? '' : ' fall');
      s.textContent = on ? glyphs[i % glyphs.length] : '♥';
      s.style.cssText = `left:${x}px;top:${y}px;--dx:${Math.cos(a) * d}px;--dy:${Math.sin(a) * d - (on ? 12 : 0)}px;--rot:${(Math.random() - 0.5) * 140}deg;--s:${on ? 10 + Math.random() * 12 : 11}px;--c:${on ? cols[i % cols.length] : '#8b90a3'}`;
      document.body.appendChild(s);
      setTimeout(() => s.remove(), 900);
    }
  }

  onMount(() => {
    const onBurst = (ev: Event) => {
      const detail = (ev as CustomEvent<{ trackId: string; liked: boolean }>).detail;
      if (detail && track && detail.trackId === track.id) {
        anim = detail.liked ? 'pop' : 'unpop';
        burst(detail.liked);
        setTimeout(() => (anim = ''), 700);
      }
    };
    window.addEventListener('volna-like-burst', onBurst);
    return () => window.removeEventListener('volna-like-burst', onBurst);
  });

  async function onClick(e: MouseEvent) {
    e.stopPropagation();
    if (!track) return;
    const r = btn?.getBoundingClientRect();
    const anchor = r
      ? { left: r.left, right: r.right, top: r.top, bottom: r.bottom }
      : undefined;
    const result = await player.toggleLike(track, anchor);
    if (result === null) return; // account picker opened — animate after confirm
    anim = result ? 'pop' : 'unpop';
    burst(result);
    setTimeout(() => (anim = ''), 700);
  }
</script>

<button
  bind:this={btn}
  class="like-btn {variant}"
  class:liked
  class:pop={anim === 'pop'}
  class:unpop={anim === 'unpop'}
  data-test-id={testId ? 'LIKE_BUTTON' : undefined}
  aria-pressed={liked}
  title={liked ? 'Убрать из Любимых' : 'Нравится'}
  onclick={onClick}
>
  <svg class="heart" viewBox="0 0 24 24" width={size} height={size}>
    <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" />
  </svg>
</button>

<style>
  .like-btn {
    width: 32px;
    height: 32px;
    border: none;
    border-radius: 10px;
    background: transparent;
    color: rgba(255, 255, 255, 0.72);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 0.2s ease, color 0.2s ease, transform 0.2s ease;
  }
  .like-btn.circle {
    width: 42px;
    height: 42px;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.14);
    background: rgba(18, 18, 26, 0.58);
    backdrop-filter: blur(12px);
    color: rgba(255, 255, 255, 0.92);
  }
  .like-btn:hover { background: rgba(255, 255, 255, 0.14); color: #fff; }
  .like-btn.circle:hover { background: rgba(255, 255, 255, 0.22); transform: scale(1.07); }
  .like-btn:active { transform: scale(0.88); }
  .like-btn.liked { color: #ff3b6b; }
  .heart { fill: transparent; stroke: currentColor; stroke-width: 2; stroke-linejoin: round; transition: fill 0.25s ease; }
  .like-btn.liked .heart { fill: currentColor; }
  .like-btn.pop .heart { animation: heartPop 0.62s cubic-bezier(0.22, 1, 0.36, 1); }
  .like-btn.unpop .heart { animation: heartBreak 0.5s ease; }
  @keyframes heartPop {
    0% { transform: scale(1); }
    22% { transform: scale(0.65); }
    52% { transform: scale(1.55) rotate(-8deg); }
    76% { transform: scale(0.92) rotate(4deg); }
    100% { transform: scale(1); }
  }
  @keyframes heartBreak {
    0% { transform: scale(1); }
    25% { transform: scale(1.18) rotate(-10deg); }
    45% { transform: scale(0.85) rotate(9deg); }
    70% { transform: scale(0.95) rotate(-4deg); }
    100% { transform: scale(1); }
  }
</style>
