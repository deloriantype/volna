(() => {
  const api = typeof browser !== 'undefined' ? browser : chrome;
  const url = window.location.href;
  if (!url || /[?&]novolna=1\b/i.test(url)) return;

  const host = window.location.hostname.toLowerCase();
  const path = window.location.pathname || '/';

  const finishRedirect = (target, cfg) => {
    if (cfg && cfg.keepTab === true) {
      window.location.href = target;
    } else {
      window.location.replace(target);
      try {
        api.runtime.sendMessage({ action: 'close_tab' });
      } catch (_) {}
    }
  };

  // 1) Auto-capture Yandex OAuth token
  if (host.includes('oauth.yandex.ru') || host.includes('music.yandex.ru')) {
    const checkYmToken = () => {
      const m = (window.location.hash + '&' + window.location.search).match(/access_token=([^&]+)/);
      if (m && m[1]) {
        const target = 'volna://auth/yandex?token=' + encodeURIComponent(m[1]);
        if (api && api.storage?.local) {
          api.storage.local.get({ keepTab: false }, (cfg) => finishRedirect(target, cfg));
        } else {
          window.location.replace(target);
        }
        return true;
      }
      return false;
    };
    if (checkYmToken()) return;
    window.addEventListener('hashchange', checkYmToken);
  }

  // 2) Auto-capture SoundCloud login (initiated with ?volna_auth=1)
  if (host.includes('soundcloud.com')) {
    if (/[?&]volna_auth=1\b/i.test(url)) {
      try { localStorage.setItem('__volna_sc_auth_ts', String(Date.now())); } catch (_) {}
    }
    let scAuth = false;
    try {
      const ts = Number(localStorage.getItem('__volna_sc_auth_ts') || '0');
      scAuth = ts > 0 && (Date.now() - ts) < 300000;
    } catch (_) {}
    if (scAuth) {
      const scTimer = setInterval(() => {
        const m = document.cookie.match(/(?:^|;\s*)oauth_token=([^;]+)/);
        if (m && m[1]) {
          clearInterval(scTimer);
          try { localStorage.removeItem('__volna_sc_auth_ts'); } catch (_) {}
          const tok = decodeURIComponent(m[1]);
          const target = 'volna://auth/soundcloud?token=' + encodeURIComponent(tok) + '&cookies=' + encodeURIComponent(document.cookie || '');
          if (api && api.storage?.local) {
            api.storage.local.get({ keepTab: false }, (cfg) => finishRedirect(target, cfg));
          } else {
            window.location.replace(target);
          }
        }
      }, 350);
      return;
    }
  }

  // 3) Auto-capture Spotify web-player token (initiated with ?volna_auth=1)
  if (host.includes('open.spotify.com')) {
    if (/[?&]volna_auth=1\b/i.test(url)) {
      try { localStorage.setItem('__volna_sp_auth_ts', String(Date.now())); } catch (_) {}
    }
    let spAuth = false;
    try {
      const ts = Number(localStorage.getItem('__volna_sp_auth_ts') || '0');
      spAuth = ts > 0 && (Date.now() - ts) < 300000;
    } catch (_) {}
    if (spAuth) {
      let spTimer = null;
      let spSent = false;
      const sendSpUrl = (target) => {
        if (spSent) return;
        spSent = true;
        if (spTimer) {
          clearInterval(spTimer);
          spTimer = null;
        }
        try { localStorage.removeItem('__volna_sp_auth_ts'); } catch (_) {}
        if (api && api.storage?.local) {
          api.storage.local.get({ keepTab: false }, (cfg) => finishRedirect(target, cfg));
        } else {
          window.location.replace(target);
        }
      };
      const sendSpToken = (token) => {
        sendSpUrl('volna://auth/spotify?token=' + encodeURIComponent(token));
      };
      try {
        api.runtime.sendMessage({ action: 'grab_spotify_cookies' }, (res) => {
          if (res && res.ok && (res.access_token || res.sp_dc)) {
            const params = [];
            if (res.access_token) params.push('token=' + encodeURIComponent(res.access_token));
            if (res.sp_dc) params.push('sp_dc=' + encodeURIComponent(res.sp_dc));
            sendSpUrl('volna://auth/spotify?' + params.join('&'));
          }
        });
      } catch (_) {}
      const grabSpToken = () => {
        try {
          const el = document.getElementById('session');
          if (el && el.textContent) {
            const j = JSON.parse(el.textContent);
            if (j && j.accessToken && j.accessToken.length > 40 && j.isAnonymous === false) {
              sendSpToken(j.accessToken);
              return true;
            }
          }
        } catch (_) {}
        return false;
      };
      if (grabSpToken()) return;
      let attempts = 0;
      spTimer = setInterval(() => {
        attempts += 1;
        if (grabSpToken() || attempts >= 120) {
          clearInterval(spTimer);
          spTimer = null;
        }
      }, 500);
      fetch('/get_access_token?reason=transport&productType=web_player', { credentials: 'include' })
        .then((r) => (r.ok ? r.json() : null))
        .then((j) => {
          if (j && j.accessToken && j.accessToken.length > 40 && j.isAnonymous === false) {
            sendSpToken(j.accessToken);
          }
        })
        .catch(() => {});
      return;
    }
  }

  // 4) Track / Artist / Album deep-link redirect
  let siteKey = null;
  if (host.includes('spotify.com') && /^\/(?:intl-[^/]+\/)?(?:track|artist)\//i.test(path)) {
    siteKey = 'spotify';
  } else if (host.includes('yandex.') && /^\/(?:album\/[^/]+\/track\/|album\/|track\/|artist\/)/i.test(path)) {
    siteKey = 'yandex';
  } else if (host.includes('soundcloud.com') && /^\/[^/]+\/[^/]+/i.test(path) && !/^\/signin/i.test(path)) {
    siteKey = 'soundcloud';
  }
  if (!siteKey) return;

  const defaults = { enabled: true, spotify: true, yandex: true, soundcloud: true, keepTab: false };
  if (api && api.storage?.local) {
    api.storage.local.get(defaults, (cfg) => {
      if (cfg.enabled === false || cfg[siteKey] === false) return;
      finishRedirect('volna://open?url=' + encodeURIComponent(url), cfg);
    });
  } else {
    window.location.replace('volna://open?url=' + encodeURIComponent(url));
  }
})();
