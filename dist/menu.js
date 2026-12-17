(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;

  const icons = {
    reload: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
    external: '<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>',
    zoom: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    minus: '<path d="M5 12h14"/>',
    plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
    discord: '<path d="M8.5 7.5c2.3-.7 4.7-.7 7 0M8 16.5c2.6.9 5.4.9 8 0M15.5 17.5l1 2c1.9-.5 3.6-1.4 5-2.6.3-3.6-.6-7.1-2.6-10.1A15 15 0 0 0 15.2 5.5l-.6 1.3M8.5 17.5l-1 2c-1.9-.5-3.6-1.4-5-2.6-.3-3.6.6-7.1 2.6-10.1a15 15 0 0 1 3.7-1.3l.6 1.3"/><circle cx="9" cy="12.5" r="1"/><circle cx="15" cy="12.5" r="1"/>',
    trash: '<path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>',
    activity: '<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>',
    download: '<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/>'
  };

  const svg = (name) => `<svg viewBox="0 0 24 24">${icons[name]}</svg>`;

  for (const el of document.querySelectorAll('[data-icon]')) {
    if (el.classList.contains('step')) el.innerHTML = svg(el.dataset.icon);
    else el.insertAdjacentHTML('afterbegin', svg(el.dataset.icon));
  }

  const root = document.documentElement.style;
  const zoomEl = document.getElementById('zoom');
  const discordSwitch = document.getElementById('discord-switch');
  const discordRow = document.getElementById('discord-row');
  const versionEl = document.getElementById('version');
  const dropdown = document.getElementById('dropdown');
  const cacheEl = document.querySelector('[data-action="cache"]');
  const updateBlock = document.getElementById('update-block');
  const updateLabel = document.getElementById('update-label');

  const render = (info) => {
    if (!info) return;
    for (const [key, value] of Object.entries(info.theme || {})) root.setProperty(`--${key}`, value);
    zoomEl.textContent = `${Math.round(info.zoom * 100)}%`;
    discordSwitch.classList.toggle('on', !!info.discord);
    discordRow.setAttribute('aria-checked', info.discord ? 'true' : 'false');
    versionEl.textContent = `Zipto Desktop ${info.version}`;
    cacheEl.hidden = !info.can_clear_cache;
    updateBlock.hidden = !info.update;
    if (info.update) updateLabel.textContent = `Update to ${info.update}`;
  };

  const statsToggle = document.getElementById('stats-toggle');
  const statsBlock = document.getElementById('stats');
  const statEls = {};
  for (const key of ['memory', 'app', 'web', 'cpu', 'processes', 'uptime', 'webview', 'os']) statEls[key] = document.getElementById(`stat-${key}`);
  let statsTimer = null;

  const mb = (value) => value >= 1024 ? `${(value / 1024).toFixed(2)} GB` : `${value.toFixed(0)} MB`;
  const duration = (seconds) => {
    const h = Math.floor(seconds / 3600);
    const m = Math.floor((seconds % 3600) / 60);
    const s = seconds % 60;
    return h > 0 ? `${h}h ${m}m` : m > 0 ? `${m}m ${s}s` : `${s}s`;
  };

  const renderStats = (stats) => {
    if (!stats) return;
    statEls.memory.textContent = mb(stats.app_mb + stats.web_mb);
    statEls.app.textContent = mb(stats.app_mb);
    statEls.web.textContent = mb(stats.web_mb);
    statEls.cpu.textContent = `${stats.cpu.toFixed(1)}%`;
    statEls.processes.textContent = String(stats.processes);
    statEls.uptime.textContent = duration(stats.uptime);
    statEls.webview.textContent = stats.webview || '-';
    statEls.os.textContent = stats.os || '-';
  };

  const pollStats = () => invoke('menu_stats').then(renderStats).catch(() => {});
  const stopStats = () => { clearInterval(statsTimer); statsTimer = null; };
  const startStats = () => {
    stopStats();
    if (statsBlock.hidden) return;
    pollStats();
    statsTimer = setInterval(pollStats, 1000);
  };

  const reportSize = () => invoke('menu_size', { height: Math.ceil(dropdown.getBoundingClientRect().height) });

  const replay = () => {
    dropdown.style.animation = 'none';
    void dropdown.offsetHeight;
    dropdown.style.animation = '';
  };

  statsToggle.addEventListener('click', (event) => {
    event.stopPropagation();
    statsBlock.hidden = !statsBlock.hidden;
    statsToggle.setAttribute('aria-expanded', statsBlock.hidden ? 'false' : 'true');
    statsToggle.classList.toggle('open', !statsBlock.hidden);
    startStats();
    reportSize();
  });

  for (const el of document.querySelectorAll('[data-action]')) {
    el.addEventListener('click', (event) => {
      event.stopPropagation();
      invoke('menu_action', { name: el.dataset.action }).then(render);
    });
  }

  window.addEventListener('blur', () => { stopStats(); invoke('menu_close'); });
  window.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') invoke('menu_close');
  });
  document.addEventListener('contextmenu', (event) => event.preventDefault());

  tauri.event.listen('menu-open', (event) => {
    render(event.payload);
    replay();
    startStats();
    reportSize();
  });

  invoke('menu_state').then((info) => {
    render(info);
    reportSize();
  });
})();
