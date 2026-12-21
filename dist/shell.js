(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;
  const appWindow = tauri.window.getCurrentWindow();

  const SPEAKER = '<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/>';

  const icons = {
    back: '<path d="m15 18-6-6 6-6"/>',
    forward: '<path d="m9 18 6-6-6-6"/>',
    reload: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
    cache: '<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M10 11v6"/><path d="M14 11v6"/>',
    cookie: '<path d="M12 2a10 10 0 1 0 10 10 4 4 0 0 1-5-5 4 4 0 0 1-5-5"/><path d="M8.5 8.5v.01"/><path d="M16 15.5v.01"/><path d="M12 12v.01"/><path d="M11 17v.01"/><path d="M7 14v.01"/>',
    fullscreen: '<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="m21 3-7 7"/><path d="m3 21 7-7"/>',
    settings: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
    sound: SPEAKER + '<path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>',
    muted: SPEAKER + '<path d="m22 9-6 6"/><path d="m16 9 6 6"/>',
    update: '<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/>',
    minimize: '<path d="M5 12h14"/>',
    maximize: '<rect x="5" y="5" width="14" height="14" rx="1.5"/>',
    restore: '<rect x="4" y="8" width="12" height="12" rx="1.5"/><path d="M8 8V5.5A1.5 1.5 0 0 1 9.5 4h9A1.5 1.5 0 0 1 20 5.5v9a1.5 1.5 0 0 1-1.5 1.5H16"/>',
    close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>'
  };

  const svg = (name) => `<svg viewBox="0 0 24 24">${icons[name]}</svg>`;

  const setIcon = (el, name) => {
    el.innerHTML = svg(name);
  };

  for (const el of document.querySelectorAll('[data-icon]')) setIcon(el, el.dataset.icon);

  const titleEl = document.getElementById('title');
  const strip = document.getElementById('strip');
  const progress = document.getElementById('progress');
  const root = document.documentElement.style;

  const COLOR_VARS = { bar: '--bar', text: '--text', accent: '--accent', border: '--edge' };
  const body = document.body.classList;

  let pageTitle = 'Zipto';
  let tabs = { active: null, tabs: [] };

  const cleanTitle = (title) => (title || '').trim().replace(/^Zipto\s*[~|:-]\s*/i, '') || 'Zipto';

  const tabButton = (id, title, active, loading) => {
    const tab = document.createElement('div');
    tab.className = `page${active ? ' active' : ''}${loading ? ' loading' : ''}`;
    const name = document.createElement('button');
    name.className = 'page-name';
    name.textContent = title;
    name.dataset.tip = title;
    name.addEventListener('click', () => invoke('tab_select', { id }));
    tab.appendChild(name);
    if (id !== null) {
      const close = document.createElement('button');
      close.className = 'page-action';
      close.setAttribute('aria-label', 'Close tab');
      close.dataset.tip = 'Close tab';
      close.innerHTML = svg('close');
      close.addEventListener('click', () => invoke('tab_close', { id }));
      tab.append(close);
    }
    return tab;
  };

  const renderTabs = () => {
    const open = tabs.tabs.length > 0;
    document.body.classList.toggle('has-tabs', open);
    if (!open) {
      if (strip.childElementCount > 0) strip.replaceChildren();
      return;
    }
    strip.replaceChildren();
    strip.appendChild(tabButton(null, pageTitle, tabs.active === null, false));
    for (const tab of tabs.tabs) strip.appendChild(tabButton(tab.id, tab.title, tabs.active === tab.id, tab.loading));
  };

  const applyContent = (state) => {
    const nextTitle = cleanTitle(state.title);
    const titleChanged = nextTitle !== pageTitle;
    pageTitle = nextTitle;
    if (titleChanged || titleEl.textContent !== pageTitle) titleEl.textContent = pageTitle;
    progress.classList.toggle('active', !!state.loading);
    for (const [key, value] of Object.entries(state.theme || {})) root.setProperty(`--${key}`, value);
    if (titleChanged && tabs.tabs.length > 0) renderTabs();
  };

  const applyLook = (look) => {
    const colors = (look && look.colors) || {};
    for (const [key, name] of Object.entries(COLOR_VARS)) {
      if (colors[key]) root.setProperty(name, colors[key]);
      else root.removeProperty(name);
    }
    const radius = look && look.radius;
    const custom = radius !== null && radius !== undefined;
    body.toggle('rounded', custom);
    if (custom) root.setProperty('--radius', `${radius}px`);
    else root.removeProperty('--radius');
  };

  const applyTabs = (state) => {
    tabs = state || { active: null, tabs: [] };
    renderTabs();
  };

  const maximizeButton = document.getElementById('maximize');
  const HIDE_DELAY = 400;
  let barHovered = false;
  let revealing = false;
  let hideTimer = 0;
  const hiddenBar = () => body.contains('fullscreen') && !body.contains('revealed');
  const enterBar = () => {
    barHovered = true;
    clearTimeout(hideTimer);
    if (!hiddenBar() || revealing) return;
    revealing = true;
    invoke('shell_reveal', { show: true }).finally(() => { revealing = false; });
  };
  const leaveBar = () => {
    barHovered = false;
    clearTimeout(hideTimer);
    if (!body.contains('revealed')) return;
    hideTimer = setTimeout(() => {
      if (!barHovered) invoke('shell_reveal', { show: false });
    }, HIDE_DELAY);
  };
  document.addEventListener('mouseenter', enterBar);
  document.addEventListener('mousemove', () => {
    if (!barHovered || hiddenBar()) enterBar();
  });
  document.addEventListener('mouseleave', () => {
    hideTip();
    leaveBar();
  });

  let lastMaximized = null;
  const applyWindow = ({ fullscreen, revealed, maximized, framed }) => {
    if (body.contains('fullscreen') !== !!fullscreen) {
      barHovered = false;
      clearTimeout(hideTimer);
      hideTip();
    }
    body.toggle('fullscreen', !!fullscreen);
    body.toggle('revealed', !!revealed);
    body.toggle('maximized', !!maximized);
    body.toggle('framed', !!framed);
    const isMax = !!maximized;
    if (isMax !== lastMaximized) {
      lastMaximized = isMax;
      setIcon(maximizeButton, isMax ? 'restore' : 'maximize');
      maximizeButton.setAttribute('aria-label', isMax ? 'Restore' : 'Maximize');
      maximizeButton.dataset.tip = isMax ? 'Restore' : 'Maximize';
    }
  };

  const TIP_DELAY = 350;
  let tipTimer = 0;
  let tipTarget = null;
  let tipShown = false;

  const showTip = (el, text) => {
    const rect = el.getBoundingClientRect();
    tipShown = true;
    invoke('shell_tip', { text, x: rect.left + rect.width / 2, y: rect.bottom });
  };

  function hideTip() {
    clearTimeout(tipTimer);
    tipTarget = null;
    if (!tipShown) return;
    tipShown = false;
    invoke('shell_tip_hide');
  }

  const say = (el, text) => {
    if (tipTarget === el) showTip(el, text);
  };

  document.addEventListener('mouseover', (event) => {
    const el = event.target.closest('[data-tip]');
    if (el === tipTarget) return;
    if (!el) {
      hideTip();
      return;
    }
    clearTimeout(tipTimer);
    tipTarget = el;
    if (tipShown) showTip(el, el.dataset.tip);
    else tipTimer = setTimeout(() => showTip(el, el.dataset.tip), TIP_DELAY);
  });
  document.addEventListener('mousedown', (event) => {
    if (event.target.closest('#settings, .caption')) hideTip();
  });

  const CONFIRM_FOR = 3000;
  const cookiesButton = document.getElementById('clear-cookies');
  let cookiesTimer = 0;
  const resetCookies = () => {
    clearTimeout(cookiesTimer);
    cookiesButton.classList.remove('confirm');
  };

  cookiesButton.addEventListener('click', () => {
    if (!cookiesButton.classList.contains('confirm')) {
      cookiesButton.classList.add('confirm');
      say(cookiesButton, 'Click again to clear cookies. This signs you out.');
      cookiesTimer = setTimeout(() => {
        resetCookies();
        say(cookiesButton, cookiesButton.dataset.tip);
      }, CONFIRM_FOR);
      return;
    }
    resetCookies();
    say(cookiesButton, 'Cookies cleared');
    invoke('shell_clear', { data: 'cookies' });
  });

  const cacheButton = document.getElementById('clear-cache');
  cacheButton.addEventListener('click', () => {
    say(cacheButton, 'Cache cleared');
    invoke('shell_clear', { data: 'cache' });
  });

  document.getElementById('home').addEventListener('click', () => invoke('shell_home'));
  document.getElementById('minimize').addEventListener('click', () => appWindow.minimize());
  maximizeButton.addEventListener('click', () => appWindow.toggleMaximize());
  document.getElementById('close').addEventListener('click', () => appWindow.close());
  const settingsButton = document.getElementById('settings');
  settingsButton.addEventListener('click', () => {
    const rect = settingsButton.getBoundingClientRect();
    invoke('shell_settings_menu', { right: Math.min(window.innerWidth - 8, rect.right + 40), top: rect.bottom + 6 });
  });
  document.getElementById('fullscreen').addEventListener('click', () => invoke('toggle_fullscreen'));
  window.addEventListener('keydown', (event) => {
    if (event.key !== 'F11') return;
    event.preventDefault();
    invoke('toggle_fullscreen');
  });
  for (const button of document.querySelectorAll('[data-history]')) {
    button.addEventListener('click', () => invoke('shell_history', { action: button.dataset.history }));
  }

  const EDGE = 5;
  const edgeAt = (x, y) => {
    if (document.body.classList.contains('maximized') || document.body.classList.contains('fullscreen')) return null;
    const w = window.innerWidth;
    const h = window.innerHeight;
    const north = y < EDGE;
    const south = y > h - EDGE;
    const west = x < EDGE;
    const east = x > w - EDGE;
    if (north && west) return ['NorthWest', 'nwse-resize'];
    if (north && east) return ['NorthEast', 'nesw-resize'];
    if (south && west) return ['SouthWest', 'nesw-resize'];
    if (south && east) return ['SouthEast', 'nwse-resize'];
    if (north) return ['North', 'ns-resize'];
    if (south) return ['South', 'ns-resize'];
    if (west) return ['West', 'ew-resize'];
    if (east) return ['East', 'ew-resize'];
    return null;
  };

  let lastCursor = '';
  document.addEventListener('mousemove', (event) => {
    const edge = edgeAt(event.clientX, event.clientY);
    const next = edge ? edge[1] : '';
    if (next !== lastCursor) {
      lastCursor = next;
      document.documentElement.style.cursor = next;
    }
  });

  document.addEventListener('mousedown', (event) => {
    if (event.button !== 0) return;
    const edge = edgeAt(event.clientX, event.clientY);
    if (!edge) return;
    event.preventDefault();
    event.stopPropagation();
    appWindow.startResizeDragging(edge[0]);
  }, true);

  document.addEventListener('contextmenu', (event) => event.preventDefault());

  tauri.event.listen('content-state', (event) => applyContent(event.payload));
  const updateButton = document.getElementById('update');
  const showUpdate = (version) => {
    if (!version) return;
    updateButton.hidden = false;
    updateButton.classList.remove('installing');
    updateButton.dataset.tip = `Update to ${version} (restarts Zipto)`;
  };
  updateButton.addEventListener('click', () => {
    if (updateButton.classList.contains('installing')) return;
    updateButton.classList.add('installing');
    updateButton.dataset.tip = 'Updating...';
    invoke('shell_update');
  });
  const muteButton = document.getElementById('mute');
  const applyMuted = (muted) => {
    setIcon(muteButton, muted ? 'muted' : 'sound');
    muteButton.classList.toggle('muted', !!muted);
    muteButton.dataset.tip = muted ? 'Unmute sound' : 'Mute sound';
  };
  muteButton.addEventListener('click', () => invoke('shell_mute').then(applyMuted));
  tauri.event.listen('update-available', (event) => showUpdate(event.payload));
  tauri.event.listen('update-installing', () => { updateButton.classList.add('installing'); updateButton.dataset.tip = 'Updating...'; });
  tauri.event.listen('update-failed', () => { updateButton.hidden = true; updateButton.classList.remove('installing'); });
  tauri.event.listen('tabs-state', (event) => applyTabs(event.payload));
  tauri.event.listen('shell-look', (event) => applyLook(event.payload));
  tauri.event.listen('menu-closed', () => {
    if (!barHovered) leaveBar();
  });
  tauri.event.listen('window-state', (event) => applyWindow(event.payload));

  invoke('shell_info').then((info) => {
    applyLook(info.look);
    applyTabs(info.tabs);
    applyContent(info.state);
    applyWindow(info);
    showUpdate(info.update);
    applyMuted(info.muted);
  });
})();
