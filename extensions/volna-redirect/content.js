(() => {
  const url = window.location.href;
  if (!url || /[?&]novolna=1\b/i.test(url)) return;

  window.location.replace('volna://open?url=' + encodeURIComponent(url));
  try {
    chrome.runtime.sendMessage({ action: 'close_tab' });
  } catch (_) {}
})();
