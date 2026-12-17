(() => {
  if (window.top !== window || window.__ziptoDesktop) return;

  const invoke = (cmd, args) => {
    const internals = window.__TAURI_INTERNALS__;
    if (!internals) return Promise.resolve();
    return internals.invoke(cmd, args).catch(() => {});
  };

  const SCROLLBAR_CSS = '*{scrollbar-width:auto!important;scrollbar-color:auto!important}';
  const addScrollbarStyle = () => {
    if (!document.documentElement || document.getElementById('zipto-desktop-scrollbar')) return;
    const style = document.createElement('style');
    style.id = 'zipto-desktop-scrollbar';
    style.textContent = SCROLLBAR_CSS;
    (document.head || document.documentElement).appendChild(style);
  };
  addScrollbarStyle();
  document.addEventListener('DOMContentLoaded', addScrollbarStyle);

  const isZiptoHost = (host) => host === 'zipto.pw' || host.endsWith('.zipto.pw') || host === 'localhost' || host === '127.0.0.1';

  const isZiptoOrigin = (origin) => {
    try { return isZiptoHost(new URL(origin).hostname); } catch { return false; }
  };

  let lastPath = null;
  let lastTitle = null;
  const reportPage = () => {
    const path = location.pathname;
    const title = document.title || '';
    if (path === lastPath && title === lastTitle) return;
    lastPath = path;
    lastTitle = title;
    invoke('set_page', { path, title });
  };

  for (const name of ['pushState', 'replaceState']) {
    const original = history[name];
    history[name] = function (...args) {
      const result = original.apply(this, args);
      reportPage();
      return result;
    };
  }
  const THEME_KEYS = ['background', 'foreground', 'navbar-bg', 'nav-text-color', 'border', 'muted', 'primary-color', 'primary-text-color', 'secondary-color', 'card', 'muted-foreground', 'input', 'primary-foreground', 'destructive'];
  let lastTheme = '';
  const reportTheme = () => {
    const style = getComputedStyle(document.documentElement);
    const theme = {};
    for (const key of THEME_KEYS) {
      const value = style.getPropertyValue(`--${key}`).trim();
      if (value) theme[key] = value;
    }
    const serialized = JSON.stringify(theme);
    if (serialized === lastTheme || serialized === '{}') return;
    lastTheme = serialized;
    invoke('set_theme', { theme });
  };

  const THEME_WAIT = 400;
  let themeTimer = 0;
  const scheduleTheme = () => {
    if (themeTimer) return;
    themeTimer = setTimeout(() => {
      themeTimer = 0;
      reportTheme();
    }, THEME_WAIT);
  };

  window.addEventListener('popstate', reportPage);
  document.addEventListener('DOMContentLoaded', () => {
    reportPage();
    reportTheme();
    new MutationObserver(() => {
      reportPage();
      scheduleTheme();
    }).observe(document.head, { childList: true });
    const title = document.querySelector('title');
    if (title) new MutationObserver(reportPage).observe(title, { childList: true, characterData: true, subtree: true });
    new MutationObserver(scheduleTheme).observe(document.documentElement, { attributes: true, attributeFilter: ['class', 'style', 'data-theme'] });
  });
  window.addEventListener('load', reportTheme);
  reportPage();

  window.addEventListener('message', (event) => {
    const data = event.data;
    if (!data || typeof data !== 'object' || !isZiptoOrigin(event.origin)) return;
    if (data.type === 'zipto:presence') invoke('set_client_presence', { presenceData: data.presence ?? null });
  });

  window.addEventListener('keydown', (event) => {
    if (event.key !== 'F11') return;
    event.preventDefault();
    invoke('toggle_fullscreen');
  }, true);

  document.addEventListener('click', (event) => {
    const link = event.target instanceof Element ? event.target.closest('a[href]') : null;
    if (!link) return;
    let url;
    try { url = new URL(link.href, location.href); } catch { return; }
    if (!/^https?:$/.test(url.protocol) || isZiptoHost(url.hostname)) return;
    if (link.target !== '_blank') return;
    event.preventDefault();
    invoke('open_external', { url: url.href });
  }, true);

  window.__ziptoDesktop = { version: 2 };
})();
