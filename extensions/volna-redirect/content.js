(() => {
  const api = typeof browser !== 'undefined' ? browser : chrome;
  const url = window.location.href;
  if (!url || /[?&]novolna=1\b/i.test(url)) return;

  const host = window.location.hostname.toLowerCase();
  const siteKey = host.includes('spotify.com')
    ? 'spotify'
    : host.includes('yandex.')
    ? 'yandex'
    : host.includes('soundcloud.com')
    ? 'soundcloud'
    : null;
  if (!siteKey) return;

  const defaults = { enabled: true, spotify: true, yandex: true, soundcloud: true, keepTab: false };
  if (api && api.storage?.local) {
    api.storage.local.get(defaults, (cfg) => {
      if (cfg.enabled === false || cfg[siteKey] === false) return;
      const target = 'volna://open?url=' + encodeURIComponent(url);
      if (cfg.keepTab === true) {
        window.location.href = target;
      } else {
        window.location.replace(target);
        try {
          api.runtime.sendMessage({ action: 'close_tab' });
        } catch (_) {}
      }
    });
  } else {
    window.location.replace('volna://open?url=' + encodeURIComponent(url));
  }
})();
