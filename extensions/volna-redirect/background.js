chrome.runtime.onMessage.addListener((msg, sender) => {
  if (msg && msg.action === 'close_tab' && sender.tab && typeof sender.tab.id === 'number') {
    const tabId = sender.tab.id;
    setTimeout(() => {
      chrome.tabs.remove(tabId).catch(() => {});
    }, 450);
  }
});
