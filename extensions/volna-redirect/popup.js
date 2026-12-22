const api = typeof browser !== 'undefined' ? browser : chrome;
const KEYS = ['enabled', 'spotify', 'yandex', 'soundcloud', 'keepTab'];
const DEFAULTS = { enabled: true, spotify: true, yandex: true, soundcloud: true, keepTab: false };

api.storage.local.get(DEFAULTS, (cfg) => {
  for (const k of KEYS) {
    const el = document.getElementById(k);
    if (!el) continue;
    el.checked = Boolean(cfg[k]);
    el.addEventListener('change', () => {
      api.storage.local.set({ [k]: el.checked });
    });
  }
});
