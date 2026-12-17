(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;
  const appWindow = tauri.window.getCurrentWindow();

  const icons = {
    back: '<path d="m15 18-6-6 6-6"/>',
    forward: '<path d="m9 18 6-6-6-6"/>',
    reload: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
    fullscreen: '<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="m21 3-7 7"/><path d="m3 21 7-7"/>',
    settings: '<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
    update: '<path d="M12 3v12"/><path d="m7 10 5 5 5-5"/><path d="M5 21h14"/>',
    minimize: '<path d="M5 12h14"/>',
    maximize: '<rect x="5" y="5" width="14" height="14" rx="1.5"/>',
    restore: '<rect x="4" y="8" width="12" height="12" rx="1.5"/><path d="M8 8V5.5A1.5 1.5 0 0 1 9.5 4h9A1.5 1.5 0 0 1 20 5.5v9a1.5 1.5 0 0 1-1.5 1.5H16"/>',
    close: '<path d="M18 6 6 18"/><path d="m6 6 12 12"/>'
  };

  const setIcon = (el, name) => {
    el.innerHTML = `<svg viewBox="0 0 24 24">${icons[name]}</svg>`;
  };

  for (const el of document.querySelectorAll('[data-icon]')) setIcon(el, el.dataset.icon);

  const titleEl = document.getElementById('title');
  const progress = document.getElementById('progress');
  const root = document.documentElement.style;

  const applyContent = (state) => {
    const title = (state.title || '').trim().replace(/^Zipto\s*[~|:-]\s*/i, '');
    titleEl.textContent = title || 'Zipto';
    progress.classList.toggle('active', !!state.loading);
    for (const [key, value] of Object.entries(state.theme || {})) root.setProperty(`--${key}`, value);
  };

  const maximizeButton = document.getElementById('maximize');
  const applyWindow = ({ fullscreen, maximized }) => {
    document.body.classList.toggle('fullscreen', fullscreen);
    document.body.classList.toggle('maximized', maximized);
    setIcon(maximizeButton, maximized ? 'restore' : 'maximize');
    maximizeButton.setAttribute('aria-label', maximized ? 'Restore' : 'Maximize');
  };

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

  const tip = document.getElementById('tip');
  let tipTimer = 0;
  for (const el of document.querySelectorAll('[data-tip]')) {
    el.addEventListener('mouseenter', () => {
      clearTimeout(tipTimer);
      tipTimer = setTimeout(() => {
        tip.textContent = el.dataset.tip;
        const rect = el.getBoundingClientRect();
        tip.style.left = `${Math.max(4, Math.min(rect.left, window.innerWidth - tip.offsetWidth - 4))}px`;
        tip.style.top = `${rect.bottom + 6}px`;
        tip.classList.add('show');
      }, 500);
    });
    el.addEventListener('mouseleave', () => {
      clearTimeout(tipTimer);
      tip.classList.remove('show');
    });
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

  document.addEventListener('mousemove', (event) => {
    const edge = edgeAt(event.clientX, event.clientY);
    document.documentElement.style.cursor = edge ? edge[1] : '';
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
  tauri.event.listen('update-available', (event) => showUpdate(event.payload));
  tauri.event.listen('update-installing', () => { updateButton.classList.add('installing'); updateButton.dataset.tip = 'Updating...'; });
  tauri.event.listen('update-failed', () => { updateButton.hidden = true; updateButton.classList.remove('installing'); });
  tauri.event.listen('window-state', (event) => applyWindow(event.payload));

  invoke('shell_info').then((info) => {
    applyContent(info.state);
    applyWindow(info);
    showUpdate(info.update);
  });
})();
