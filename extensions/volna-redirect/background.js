const api = typeof browser !== 'undefined' ? browser : chrome;

let cachedSpAccessToken = '';
let cachedSpAccessTokenTs = 0;

if (api.webRequest && api.webRequest.onBeforeSendHeaders) {
  try {
    api.webRequest.onBeforeSendHeaders.addListener(
      (details) => {
        if (!details || !Array.isArray(details.requestHeaders)) return;
        for (const h of details.requestHeaders) {
          if (!h || !h.name || !h.value) continue;
          if (h.name.toLowerCase() === 'authorization') {
            const val = h.value.trim();
            if (val.startsWith('Bearer BQ') && val.length > 47) {
              const tok = val.slice(7).trim();
              if (tok && tok !== cachedSpAccessToken) {
                cachedSpAccessToken = tok;
                cachedSpAccessTokenTs = Date.now();
                try {
                  api.storage.local.set({
                    __volna_sp_access_token: tok,
                    __volna_sp_access_token_ts: cachedSpAccessTokenTs,
                  });
                } catch (_) {}
              }
            }
          }
        }
      },
      { urls: ['*://api-partner.spotify.com/*', '*://api.spotify.com/*'] },
      ['requestHeaders']
    );
  } catch (_) {}
}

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
        let spDc = '';
        if (Array.isArray(cookies)) {
          for (const c of cookies) {
            if (c.name === 'sp_dc' && c.value && c.value.length > 20 && !spDc) {
              spDc = c.value;
            }
          }
        }
        api.storage.local.get(
          { __volna_sp_access_token: '', __volna_sp_access_token_ts: 0 },
          (st) => {
            const maxAgeMs = 55 * 60 * 1000;
            const now = Date.now();
            let accessToken = '';
            if (
              cachedSpAccessToken &&
              now - cachedSpAccessTokenTs < maxAgeMs
            ) {
              accessToken = cachedSpAccessToken;
            } else if (
              st &&
              typeof st.__volna_sp_access_token === 'string' &&
              st.__volna_sp_access_token.length > 40 &&
              now - Number(st.__volna_sp_access_token_ts || 0) < maxAgeMs
            ) {
              accessToken = st.__volna_sp_access_token;
            }
            if (spDc || accessToken) {
              sendResponse({ ok: true, sp_dc: spDc, access_token: accessToken });
            } else {
              sendResponse({
                ok: false,
                error: 'Сессия не найдена — откройте open.spotify.com и нажмите F5',
              });
            }
          }
        );
      });
    } catch (e) {
      sendResponse({ ok: false, error: String(e) });
    }
    return true;
  }
});
