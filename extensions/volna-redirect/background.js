const api = typeof browser !== 'undefined' ? browser : chrome;

api.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (msg && msg.action === 'close_tab' && sender.tab && typeof sender.tab.id === 'number') {
    const tabId = sender.tab.id;
    setTimeout(() => {
      try {
        const res = api.tabs.remove(tabId);
        if (res && typeof res.catch === 'function') {
          res.catch(() => {});
        }
      } catch (_) {}
    }, 450);
    return;
  }

  if (msg && msg.action === 'grab_spotify_cookies') {
    try {
      api.cookies.getAll({ domain: 'spotify.com' }, (cookies) => {
        if (!Array.isArray(cookies)) {
          sendResponse({ ok: false, error: 'Не удалось прочитать cookies браузера' });
          return;
        }
        let spDc = '';
        let spT = '';
        for (const c of cookies) {
          if (c.name === 'sp_dc' && c.value && c.value.length > 20 && !spDc) {
            spDc = c.value;
          } else if (c.name === 'sp_t' && c.value && !spT) {
            spT = c.value;
          }
        }
        if (spDc) {
          sendResponse({ ok: true, sp_dc: spDc, sp_t: spT });
        } else {
          sendResponse({ ok: false, error: 'Кука sp_dc не найдена — войдите в open.spotify.com' });
        }
      });
    } catch (e) {
      sendResponse({ ok: false, error: String(e) });
    }
    return true;
  }
});
