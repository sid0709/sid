// Chromium's extension manager (chrome://extensions, which Sid shows as sid://extensions) draws
// Chromium's logo at the left of its toolbar: cr-toolbar's product logo, inside three shadow
// roots. Sid's own pages wear Sid's mark, so the logo's picture is swapped for it. The page draws
// itself after it loads, so the logo is looked for until it is there, for a few seconds at most.
(() => {
  if (window.__sidManagerLogo) return;
  window.__sidManagerLogo = true;
  const mark = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(__SID_MARK__);
  const deadline = Date.now() + 15000;
  const toolbarRoot = () =>
    document.querySelector('extensions-manager')?.shadowRoot
      ?.querySelector('extensions-toolbar')?.shadowRoot
      ?.querySelector('cr-toolbar')?.shadowRoot;
  const swap = () => {
    const root = toolbarRoot();
    const logo = root?.querySelector('#product-logo');
    if (!logo) return false;
    // The dark-mode source would win over the picture's image when the system is dark.
    for (const source of root.querySelectorAll('picture source')) source.srcset = mark;
    logo.srcset = mark;
    logo.removeAttribute('src');
    return true;
  };
  const retry = () => {
    if (!swap() && Date.now() < deadline) setTimeout(retry, 100);
  };
  retry();
})();
