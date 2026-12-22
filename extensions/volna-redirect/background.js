const api = typeof browser !== 'undefined' ? browser : chrome;

api.runtime.onMessage.addListener((msg, sender) => {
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
  }
});
