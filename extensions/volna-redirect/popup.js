const KEYS = ['enabled', 'spotify', 'yandex', 'soundcloud'];
const DEFAULTS = { enabled: true, spotify: true, yandex: true, soundcloud: true };

chrome.storage.local.get(DEFAULTS, (cfg) => {
  for (const k of KEYS) {
    const el = document.getElementById(k);
    if (!el) continue;
    el.checked = cfg[k] !== false;
    el.addEventListener('change', () => {
      chrome.storage.local.set({ [k]: el.checked });
    });
  }
});
