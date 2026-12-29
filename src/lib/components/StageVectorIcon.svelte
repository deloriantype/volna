<script lang="ts">
  import type { SemanticIconToken } from '../stores/lyricSemantics';

  interface Props {
    token: SemanticIconToken;
    variant?: 'outline' | 'pixel' | 'stamp';
    size?: number;
  }

  let { token, variant = 'outline', size = 28 }: Props = $props();

  const sw = $derived(variant === 'outline' ? 1.9 : 0);
  const fill = $derived(variant === 'outline' ? 'none' : 'currentColor');
  const stroke = $derived(variant === 'outline' ? 'currentColor' : 'none');

  // Crisp 8x8 pixel-art matrices for every semantic token (zero fallback repetitions)
  const PIXEL_ART: Record<SemanticIconToken, { rows: string[]; col: string; acc: string }> = {
    heart: {
      col: '#ff3b6b', acc: '#ff9ec0',
      rows: ['. ##..##', '##a##.##', '########', '########', '.######.', '..####..', '...##...', '........'].map((r) => r.replace(' ', '')),
    },
    broken_heart: {
      col: '#ff3b6b', acc: '#ffffff',
      rows: ['.##..##.', '###..###', '##a.#a##', '##.a####', '.##.a##.', '..#..#..', '...##...', '........'],
    },
    star: {
      col: '#ffd644', acc: '#fff3a8',
      rows: ['...##...', '...##...', '..#a##..', '###a####', '.######.', '..####..', '.##..##.', '#......#'],
    },
    sparkles: {
      col: '#fde047', acc: '#ffffff',
      rows: ['...a....', '...#..a.', '..###...', 'a#####a.', '..###...', '...#....', '.a.#....', '........'],
    },
    fire: {
      col: '#ff5a1f', acc: '#ffda44',
      rows: ['...##...', '..###...', '..####..', '.##a###.', '##aaa###', '##aaa###', '.#aaa##.', '..####..'],
    },
    camera: {
      col: '#26293a', acc: '#7dd3fc',
      rows: ['..####..', '########', '#..aa..#', '#.a##a.#', '#.a##a.#', '#..aa..#', '########', '........'],
    },
    phone: {
      col: '#38bdf8', acc: '#1e293b',
      rows: ['..####..', '.#a##a#.', '.#aaaa#.', '.#aaaa#.', '.#aaaa#.', '.#a##a#.', '.##aa##.', '..####..'],
    },
    chat: {
      col: '#3b82f6', acc: '#ffffff',
      rows: ['.######.', '########', '#a#a#a##', '########', '########', '.######.', '..##....', '.#......'],
    },
    devil: {
      col: '#9333ea', acc: '#f472b6',
      rows: ['#......#', '##.##.##', '########', '#a####a#', '########', '##a##a##', '.######.', '..####..'],
    },
    diamond: {
      col: '#38bdf8', acc: '#e0f2fe',
      rows: ['..####..', '.#a###..', '##aaa###', '########', '.######.', '..####..', '...##...', '........'],
    },
    smirk: {
      col: '#facc15', acc: '#1c1917',
      rows: ['..####..', '.######.', '#a#aa###', '###a####', '##aaa###', '.#a##a#.', '.######.', '..####..'],
    },
    moon: {
      col: '#fde68a', acc: '#fef9c3',
      rows: ['..####..', '.###a...', '###.....', '###.....', '###.....', '.###a...', '..####..', '........'],
    },
    sun: {
      col: '#fb923c', acc: '#fef08a',
      rows: ['...#....', '.#.a.#..', '..aaa...', '#aaaaa#.', '..aaa...', '.#.a.#..', '...#....', '........'],
    },
    planet: {
      col: '#a78bfa', acc: '#f0abfc',
      rows: ['......aa', '..###a..', '.####a..', 'a#####a.', '.a###a..', 'a.###...', '........', '........'],
    },
    cloud_rain: {
      col: '#94a3b8', acc: '#38bdf8',
      rows: ['..####..', '.######.', '########', '.######.', '.a..a..a', 'a..a..a.', '........', '........'],
    },
    lightning: {
      col: '#facc15', acc: '#ffffff',
      rows: ['...###..', '..##a...', '.##a....', '######a.', '...##a..', '..##a...', '.##.....', '........'],
    },
    snow: {
      col: '#bae6fd', acc: '#ffffff',
      rows: ['#..a..#.', '.#.#.#..', '..###...', 'aa#a#aa.', '..###...', '.#.#.#..', '#..a..#.', '........'],
    },
    crown: {
      col: '#f59e0b', acc: '#fef08a',
      rows: ['........', '#..##..#', '##.##.##', '###aa###', '##a##a##', '########', '########', '........'],
    },
    money: {
      col: '#22c55e', acc: '#dcfce7',
      rows: ['........', '########', '#a#aa#a#', '#a####a#', '#a#aa#a#', '########', '........', '........'],
    },
    car: {
      col: '#ef4444', acc: '#93c5fd',
      rows: ['........', '..####..', '.#aaaa#.', '########', '########', '.a.##.a.', '........', '........'],
    },
    sneaker: {
      col: '#f97316', acc: '#ffffff',
      rows: ['........', '.##.....', '.###....', '.###a...', '.####aa.', '########', 'aaaaaaaa', '........'],
    },
    music: {
      col: '#ec4899', acc: '#fbcfe8',
      rows: ['...#####', '...#...#', '...#...#', '...#..a#', '.###..##', '###..###', '.#....#.', '........'],
    },
    headphones: {
      col: '#6366f1', acc: '#c7d2fe',
      rows: ['..####..', '.#....#.', '#......#', '#......#', 'aa....aa', 'aa....aa', '#a....a#', '........'],
    },
    mic: {
      col: '#e2e8f0', acc: '#94a3b8',
      rows: ['..####..', '..#aa#..', '..####..', '.a.##.a.', '..a##a..', '...##...', '..####..', '........'],
    },
    disc: {
      col: '#a855f7', acc: '#f8fafc',
      rows: ['..####..', '.######.', '###..###', '##.aa.##', '##.aa.##', '###..###', '.######.', '..####..'],
    },
    vinyl_disco: {
      col: '#60a5fa', acc: '#ffffff',
      rows: ['..####..', '.#a#a##.', '#a#a#a##', 'a#a#a#a#', '#a#a#a##', '.#a#a##.', '..####..', '........'],
    },
    eyes: {
      col: '#f8fafc', acc: '#0f172a',
      rows: ['........', '..####..', '.##aa##.', '##aaaa##', '##aaaa##', '.##aa##.', '..####..', '........'],
    },
    skull: {
      col: '#f1f5f9', acc: '#0f172a',
      rows: ['.######.', '########', '#aa##aa#', '#aa##aa#', '###aa###', '.######.', '.#a#a#..', '........'],
    },
    rose: {
      col: '#e11d48', acc: '#22c55e',
      rows: ['.######.', '########', '.######.', '..####..', '...aa...', '.aaa#...', '...aa...', '...a....'],
    },
    butterfly: {
      col: '#f472b6', acc: '#fbcfe8',
      rows: ['##.##.##', '#a####a#', '########', '.##aa##.', '.#a##a#.', '#a#..#a#', '##....##', '........'],
    },
    wine: {
      col: '#be123c', acc: '#f1f5f9',
      rows: ['.aaaaaa.', '.#a##a#.', '.######.', '..####..', '...aa...', '...aa...', '..aaaa..', '........'],
    },
    coffee: {
      col: '#b45309', acc: '#fef3c7',
      rows: ['..a..a..', '.a..a...', '######..', '#aaaa##.', '#aaaa#.#', '.####.#.', '..####..', '........'],
    },
    city: {
      col: '#334155', acc: '#fde047',
      rows: ['...##...', '...#a##.', '.#.#a#a.', '##a##a##', '#a####a#', '##a#a###', '########', '........'],
    },
    pin: {
      col: '#ef4444', acc: '#ffffff',
      rows: ['..####..', '.######.', '.##aa##.', '.##aa##.', '.######.', '..####..', '...##...', '...#....'],
    },
    wave: {
      col: '#0ea5e9', acc: '#e0f2fe',
      rows: ['........', '..aa....', '.a##a..a', 'a####aa#', '########', '##a####a', '########', '........'],
    },
    hourglass: {
      col: '#eab308', acc: '#fef9c3',
      rows: ['########', '.#aaaa#.', '..####..', '...aa...', '..#aa#..', '.#aaaa#.', '########', '........'],
    },
  };

  const pxArt = $derived(PIXEL_ART[token] ?? PIXEL_ART.sparkles);
</script>

{#if variant === 'pixel'}
  <svg
    class="vv-vec-icon pixel"
    width={size}
    height={size}
    viewBox="0 0 8 8"
    shape-rendering="crispEdges"
    aria-hidden="true"
  >
    {#each pxArt.rows as row, ry}
      {#each row.split('') as ch, rx}
        {#if ch === '#'}
          <rect x={rx} y={ry} width="1" height="1" fill={pxArt.col} />
        {:else if ch === 'a'}
          <rect x={rx} y={ry} width="1" height="1" fill={pxArt.acc} />
        {/if}
      {/each}
    {/each}
  </svg>
{:else}
  <svg
    class="vv-vec-icon {variant}"
    width={size}
    height={size}
    viewBox="0 0 24 24"
    fill={fill}
    stroke={stroke}
    stroke-width={sw}
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    {#if token === 'heart'}
      <path d="M12 20.5s-7.5-4.7-9.2-9.2C1.6 7.8 4.2 4.5 7.7 4.5c2 0 3.5 1.1 4.3 2.6.8-1.5 2.3-2.6 4.3-2.6 3.5 0 6.1 3.3 4.9 6.8C19.5 15.8 12 20.5 12 20.5z" />
    {:else if token === 'broken_heart'}
      <path d="M12 20.5s-7.5-4.7-9.2-9.2C1.6 7.8 4.2 4.5 7.7 4.5c2 0 3.5 1.1 4.3 2.6.8-1.5 2.3-2.6 4.3-2.6 3.5 0 6.1 3.3 4.9 6.8C19.5 15.8 12 20.5 12 20.5z" />
      <path d="M12.3 7l-2.1 4 3 1.4-2 5.2" fill="none" stroke={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} stroke-width="1.8" />
    {:else if token === 'camera'}
      <path d="M4 8h3l1.8-2.5h6.4L17 8h3a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2z" />
      <circle cx="12" cy="13.5" r="3.4" fill={variant === 'outline' ? 'none' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'fire'}
      <path d="M12.5 2.5c.8 3.2-.8 5.2-2.2 6.8-1.1 1.2-1.8 2.4-1.8 4.1 0 1.4.8 2.6 2 3.1-.4-1.3.1-2.5 1-3.3.2 1.6 1.5 2.2 1.5 3.6 0 1-.5 1.9-1.2 2.5A7 7 0 0 0 19 13c0-3.4-2.1-6.5-6.5-10.5z" />
    {:else if token === 'star'}
      <path d="M12 2.5l2.5 6.4 6.8.5-5.2 4.4 1.6 6.7L12 16.9 6.3 20.5l1.6-6.7-5.2-4.4 6.8-.5z" />
    {:else if token === 'sparkles'}
      <path d="M12 2.5l1.9 5.6 5.6 1.9-5.6 1.9L12 17.5l-1.9-5.6L4.5 10l5.6-1.9z" />
      <path d="M18.5 15l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z" />
    {:else if token === 'moon'}
      <path d="M20.2 14.8A8.5 8.5 0 0 1 9.2 3.8a8.8 8.8 0 1 0 11 11z" />
    {:else if token === 'sun'}
      <circle cx="12" cy="12" r="4.5" />
      <path d="M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3L7 7M17 17l1.7 1.7M18.7 5.3L17 7M7 17l-1.7 1.7" />
    {:else if token === 'planet'}
      <circle cx="12" cy="12" r="5.5" />
      <ellipse cx="12" cy="12" rx="10.2" ry="3.2" transform="rotate(-22 12 12)" fill="none" stroke="currentColor" stroke-width="1.8" />
    {:else if token === 'cloud_rain'}
      <path d="M6.5 15.5h11a3.5 3.5 0 0 0 .5-7 5.5 5.5 0 0 0-10.6-1.3A4 4 0 0 0 6.5 15.5z" />
      <path d="M8.5 18l-1 3M12.5 18l-1 3M16.5 18l-1 3" fill="none" stroke="currentColor" stroke-width="1.8" />
    {:else if token === 'lightning'}
      <path d="M13.5 2L5 13h6l-1.5 9L19 10.5h-6.2z" />
    {:else if token === 'snow'}
      <path d="M12 2v20M2 12h20M4.9 4.9l14.2 14.2M19.1 4.9L4.9 19.1" fill="none" stroke="currentColor" stroke-width="1.9" />
    {:else if token === 'crown'}
      <path d="M3 18L4.5 7.5 9.5 12 12 5.5l2.5 6.5 5-4.5L21 18z" />
    {:else if token === 'diamond'}
      <path d="M6.5 4h11l4 5.5L12 20.5 2.5 9.5z" />
    {:else if token === 'money'}
      <rect x="2.5" y="6" width="19" height="12" rx="2" />
      <circle cx="12" cy="12" r="2.8" fill={variant === 'outline' ? 'none' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'phone'}
      <rect x="6.5" y="2.5" width="11" height="19" rx="2.5" />
      <line x1="10.5" y1="18.2" x2="13.5" y2="18.2" stroke={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} stroke-width="1.8" />
    {:else if token === 'chat'}
      <path d="M4 5.5h16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H9l-5 4v-4H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2z" />
    {:else if token === 'headphones'}
      <path d="M4 14v-2a8 8 0 0 1 16 0v2" fill="none" stroke="currentColor" stroke-width="2" />
      <rect x="3" y="13.5" width="4" height="6.5" rx="1.5" />
      <rect x="17" y="13.5" width="4" height="6.5" rx="1.5" />
    {:else if token === 'mic'}
      <rect x="9" y="3" width="6" height="11" rx="3" />
      <path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3.5M8.5 21.5h7" fill="none" stroke="currentColor" stroke-width="1.9" />
    {:else if token === 'music'}
      <path d="M9 17.5V6.5l10-2v11" fill="none" stroke="currentColor" stroke-width="2" />
      <circle cx="6.5" cy="17.5" r="2.5" />
      <circle cx="16.5" cy="15.5" r="2.5" />
    {:else if token === 'disc' || token === 'vinyl_disco'}
      <circle cx="12" cy="12" r="9" />
      <circle cx="12" cy="12" r="2.6" fill={variant === 'outline' ? 'none' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'eyes'}
      <path d="M2.2 12s3.7-6.5 9.8-6.5S21.8 12 21.8 12s-3.7 6.5-9.8 6.5S2.2 12 2.2 12z" />
      <circle cx="12" cy="12" r="3" fill={variant === 'outline' ? 'none' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'skull'}
      <path d="M12 3a7.5 7.5 0 0 0-7.5 7.5c0 2.6 1.3 4.8 3.3 6.2V20h8.4v-3.3c2-1.4 3.3-3.6 3.3-6.2A7.5 7.5 0 0 0 12 3z" />
      <circle cx="9.2" cy="11.2" r="1.4" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
      <circle cx="14.8" cy="11.2" r="1.4" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'pin'}
      <path d="M12 21.5s6.5-6.1 6.5-11.2a6.5 6.5 0 0 0-13 0c0 5.1 6.5 11.2 6.5 11.2z" />
      <circle cx="12" cy="10.2" r="2.3" fill={variant === 'outline' ? 'none' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'city'}
      <path d="M3 20V10h5v10M8 20V4h6v16M14 20v-8h7v8M2 20h20" fill="none" stroke="currentColor" stroke-width="1.9" />
    {:else if token === 'wave'}
      <path d="M2.5 15c2.2-2.2 4.3-2.2 6.5 0s4.3 2.2 6.5 0 4.3-2.2 6 0M2.5 10c2.2-2.2 4.3-2.2 6.5 0s4.3 2.2 6.5 0 4.3-2.2 6 0" fill="none" stroke="currentColor" stroke-width="2" />
    {:else if token === 'hourglass'}
      <path d="M6.5 3h11M6.5 21h11M7.5 3c0 5 4.5 6.5 4.5 9s-4.5 4-4.5 9M16.5 3c0 5-4.5 6.5-4.5 9s4.5 4 4.5 9" fill="none" stroke="currentColor" stroke-width="1.9" />
    {:else if token === 'rose'}
      <path d="M12 13v8.5M12 16c-2.5 0-4-1.5-4-3.5M12 18c2.2 0 3.6-1.2 3.8-3" fill="none" stroke="currentColor" stroke-width="1.8" />
      <path d="M8.5 7.5C8.5 4.8 10 3 12 3s3.5 1.8 3.5 4.5c0 2.7-1.5 5.2-3.5 5.2S8.5 10.2 8.5 7.5z" />
    {:else if token === 'butterfly'}
      <path d="M12 12C9 6.5 3.5 6.5 4.5 11.5 5 14 8.5 15.5 12 12zM12 12c3-5.5 8.5-5.5 7.5-.5-.5 2.5-4 4-7.5.5zM12 12.5c-2.5 2-4.5 5.5-2 7 1.4.8 2-.8 2-7zM12 12.5c2.5 2 4.5 5.5 2 7-1.4.8-2-.8-2-7z" />
    {:else if token === 'wine'}
      <path d="M7 3h10l-1 6.5a4.2 4.2 0 0 1-8 0zM12 13v7M8.5 20.5h7" />
    {:else if token === 'coffee'}
      <path d="M4.5 9h12v5.5a5 5 0 0 1-5 5h-2a5 5 0 0 1-5-5zM16.5 10h2a2.5 2.5 0 0 1 0 5h-2M8 5.5c0-1 .8-1.5 0-2.5M12 5.5c0-1 .8-1.5 0-2.5" fill="none" stroke="currentColor" stroke-width="1.9" />
    {:else if token === 'car'}
      <path d="M3 13l2-5.5h14L21 13v5h-2.5v-1.8h-13V18H3z" />
      <circle cx="7" cy="14" r="1.2" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
      <circle cx="17" cy="14" r="1.2" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
    {:else if token === 'sneaker'}
      <path d="M3 15.5V9.5l4-1 3.5 3.5H17c2.2 0 4 1.3 4 3.5v2H3z" />
      <line x1="3" y1="15.2" x2="21" y2="15.2" stroke={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} stroke-width="1.6" />
    {:else if token === 'devil'}
      <circle cx="12" cy="12.8" r="7.2" />
      <path d="M6.2 7.2L4.2 3.5l4 1.8M17.8 7.2l2-3.7-4 1.8" fill="none" stroke="currentColor" stroke-width="1.9" />
      <path d="M9.2 15.2c1.6 1.2 4 1.2 5.6 0" fill="none" stroke={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} stroke-width="1.8" />
    {:else if token === 'smirk'}
      <circle cx="12" cy="12" r="8.5" />
      <circle cx="9.2" cy="10" r="1.1" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
      <circle cx="14.8" cy="10" r="1.1" fill={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} />
      <path d="M9.5 15c2.2.8 4.4.4 6-1.2" fill="none" stroke={variant === 'outline' ? 'currentColor' : 'var(--vv-ink, #141014)'} stroke-width="1.8" />
    {:else}
      <path d="M12 2.5l2.1 6.9 7.4.1-5.9 4.4 2.2 7.1L12 16.8 6.2 21l2.2-7.1-5.9-4.4 7.4-.1z" />
    {/if}
  </svg>
{/if}

<style>
  .vv-vec-icon {
    display: inline-block;
    vertical-align: middle;
    flex: none;
  }
  .vv-vec-icon.pixel {
    image-rendering: pixelated;
    filter: drop-shadow(0 6px 14px rgba(0, 0, 0, 0.35));
  }
</style>
