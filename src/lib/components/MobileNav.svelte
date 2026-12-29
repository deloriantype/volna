<script lang="ts">
  import { Home, Search, Library, Users, Settings } from 'lucide-svelte';
  import { player } from '../stores/player.svelte';
</script>

<nav class="mobile-nav liquid-glass" aria-label="Навигация">
  <button
    type="button"
    class="mnav-btn"
    class:active={player.activeTab === 'wave'}
    onclick={() => player.navigate('wave')}
  >
    <Home size={20} />
    <span>Главная</span>
  </button>
  <button
    type="button"
    class="mnav-btn"
    class:active={player.activeTab === 'search'}
    onclick={() => player.navigate('search')}
  >
    <Search size={20} />
    <span>Поиск</span>
  </button>
  <button
    type="button"
    class="mnav-btn"
    class:active={player.activeTab === 'collection'}
    onclick={() => player.openCollection('overview')}
  >
    <Library size={20} />
    <span>Коллекция</span>
  </button>
  <button
    type="button"
    class="mnav-btn"
    class:active={player.activeTab === 'community'}
    onclick={() => player.navigate('community')}
  >
    <Users size={20} />
    <span>Сообщество</span>
  </button>
  <button
    type="button"
    class="mnav-btn"
    class:active={player.settingsOpen}
    onclick={() => player.openSettings()}
  >
    <Settings size={20} />
    <span>Настройки</span>
  </button>
</nav>

<style>
  .mobile-nav {
    display: none;
  }

  @media (max-width: 768px) {
    .mobile-nav {
      display: grid;
      grid-template-columns: repeat(5, 1fr);
      align-items: center;
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 40;
      padding: 6px 4px calc(6px + env(safe-area-inset-bottom, 0px));
      border-radius: 18px 18px 0 0;
      border-left: none;
      border-right: none;
      border-bottom: none;
      background: rgba(12, 12, 18, 0.92);
      -webkit-backdrop-filter: blur(22px);
      backdrop-filter: blur(22px);
    }

    .mnav-btn {
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 3px;
      padding: 5px 2px;
      border: none;
      background: transparent;
      color: rgba(255, 255, 255, 0.58);
      font-family: inherit;
      font-size: 10px;
      font-weight: 600;
      cursor: pointer;
      -webkit-tap-highlight-color: transparent;
      transition: color 0.15s ease, transform 0.12s ease;
    }

    .mnav-btn:active {
      transform: scale(0.94);
    }

    .mnav-btn.active {
      color: rgb(var(--dw-b));
    }
  }
</style>
