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
    spStatus.textContent = 'Ищем токен и сессию Spotify...';
    spStatus.classList.add('show');
    api.runtime.sendMessage({ action: 'grab_spotify_cookies' }, (res) => {
      if (!res || !res.ok || (!res.sp_dc && !res.access_token)) {
        spStatus.textContent =
          (res && res.error) || 'Сессия не найдена — откройте open.spotify.com и нажмите F5';
        return;
      }
      const copyVal = res.access_token || res.sp_dc;
      if (copyVal && navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
        navigator.clipboard.writeText(copyVal).catch(() => {});
      }
      const params = [];
      if (res.access_token) params.push('token=' + encodeURIComponent(res.access_token));
      if (res.sp_dc) params.push('sp_dc=' + encodeURIComponent(res.sp_dc));
      const target = 'volna://auth/spotify?' + params.join('&');
      try {
        api.tabs.create({ url: target });
      } catch (_) {
        window.open(target);
      }
      if (res.access_token && res.sp_dc) {
        spStatus.textContent = 'Готово! Подтвердите открытие Volna (access_token + sp_dc отправлены).';
      } else if (res.access_token) {
        spStatus.textContent = 'Отправлен access_token (sp_dc не найден).';
      } else {
        spStatus.textContent = 'Отправлен sp_dc. Если не сработает — обновите open.spotify.com (F5) и нажмите снова.';
      }
    });
  });
}
