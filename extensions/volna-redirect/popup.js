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

const spBtn = document.getElementById('sendSpotify');
const spStatus = document.getElementById('spStatus');

if (spBtn && spStatus) {
  spBtn.addEventListener('click', () => {
    spStatus.textContent = 'Ищем сессию Spotify...';
    spStatus.classList.add('show');
    api.runtime.sendMessage({ action: 'grab_spotify_cookies' }, (res) => {
      if (!res || !res.ok || !res.sp_dc) {
        spStatus.textContent = (res && res.error) || 'Кука sp_dc не найдена — войдите в open.spotify.com';
        return;
      }
      if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
        navigator.clipboard.writeText(res.sp_dc).catch(() => {});
      }
      let target = 'volna://auth/spotify?sp_dc=' + encodeURIComponent(res.sp_dc);
      if (res.sp_t) target += '&sp_t=' + encodeURIComponent(res.sp_t);
      try {
        api.tabs.create({ url: target });
      } catch (_) {
        window.open(target);
      }
      spStatus.textContent = 'Готово! Подтвердите открытие Volna (sp_dc также скопирован в буфер).';
    });
  });
}
