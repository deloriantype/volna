(() => {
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

  const defaults = { enabled: true, spotify: true, yandex: true, soundcloud: true };
  if (typeof chrome !== 'undefined' && chrome.storage?.local) {
    chrome.storage.local.get(defaults, (cfg) => {
      if (cfg.enabled === false || cfg[siteKey] === false) return;
      window.location.replace('volna://open?url=' + encodeURIComponent(url));
      try {
        chrome.runtime.sendMessage({ action: 'close_tab' });
      } catch (_) {}
    });
  } else {
    window.location.replace('volna://open?url=' + encodeURIComponent(url));
  }
})();
