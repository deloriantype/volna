<script lang="ts">
  import { player } from '../stores/player.svelte';

  const wipe = $derived(player.skinWipe);
</script>

{#if wipe.active}
  <div
    class="wipe run {wipe.style}"
    style="--wipe-bg: {wipe.bg}; --wx: {wipe.x}px; --wy: {wipe.y}px;"
    aria-hidden="true"
  >
    <div class="wipe-bars"><i></i><i></i><i></i></div>
    <div class="wipe-text">{wipe.text}</div>
  </div>
{/if}

<style>
  .wipe {
    position: fixed;
    inset: 0;
    z-index: 600;
    pointer-events: none;
    overflow: hidden;
  }

  .wipe-bars,
  .wipe-text {
    display: none;
  }

  .wipe.apple::before {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--wipe-bg);
    clip-path: circle(0 at var(--wx, 50%) var(--wy, 50%));
    animation: circleWipe 0.95s cubic-bezier(0.65, 0, 0.35, 1) forwards;
  }

  @keyframes circleWipe {
    0% { clip-path: circle(0 at var(--wx) var(--wy)); opacity: 1; }
    42% { clip-path: circle(150vmax at var(--wx) var(--wy)); opacity: 1; }
    66% { clip-path: circle(150vmax at var(--wx) var(--wy)); opacity: 1; }
    100% { clip-path: circle(150vmax at var(--wx) var(--wy)); opacity: 0; }
  }

  .wipe.apple::after {
    content: '';
    position: absolute;
    left: var(--wx);
    top: var(--wy);
    width: 12px;
    height: 12px;
    margin: -6px;
    border-radius: 50%;
    border: 2px solid #fff;
    opacity: 0;
    animation: ringOut 0.8s ease-out;
  }

  @keyframes ringOut {
    0% { transform: scale(1); opacity: 0.9; }
    100% { transform: scale(160); opacity: 0; }
  }

  .wipe.persona .wipe-bars,
  .wipe.persona .wipe-text {
    display: block;
  }

  .wipe-bars i {
    position: absolute;
    left: -30%;
    width: 160%;
    height: 42vh;
    transform: skewY(-12deg) translateX(-115%);
    animation: barSweep 0.95s cubic-bezier(0.7, 0, 0.3, 1) forwards;
  }
  .wipe-bars i:nth-child(1) { top: -4vh; background: #0b0c12; }
  .wipe-bars i:nth-child(2) { top: 28vh; background: #ff1e56; border-block: 5px solid #f4f1ea; animation-delay: 0.06s; }
  .wipe-bars i:nth-child(3) { top: 58vh; background: #00d4ff; animation-delay: 0.12s; }

  @keyframes barSweep {
    0% { transform: skewY(-12deg) translateX(-115%); }
    38% { transform: skewY(-12deg) translateX(0); }
    62% { transform: skewY(-12deg) translateX(0); }
    100% { transform: skewY(-12deg) translateX(115%); }
  }

  .wipe-text {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: 'Anton', 'Oswald', Impact, sans-serif;
    font-size: clamp(54px, 11vw, 150px);
    font-weight: 900;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #fff;
    -webkit-text-stroke: 3px #000;
    text-shadow: 8px 8px 0 #000;
    opacity: 0;
    transform: skewX(-10deg) rotate(-4deg) scale(0.7);
    animation: wipeText 0.95s cubic-bezier(0.2, 0.9, 0.2, 1) forwards;
  }

  @keyframes wipeText {
    0%, 28% { opacity: 0; transform: skewX(-10deg) rotate(-4deg) scale(0.6); }
    42%, 62% { opacity: 1; transform: skewX(-10deg) rotate(-4deg) scale(1.05); }
    100% { opacity: 0; transform: skewX(-10deg) rotate(-4deg) scale(1.3); }
  }
</style>
