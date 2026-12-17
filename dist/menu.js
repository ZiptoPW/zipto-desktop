(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;

  const icons = {
    reload: '<path d="M21 12a9 9 0 1 1-9-9c2.52 0 4.93 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/>',
    zoom: '<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>',
    minus: '<path d="M5 12h14"/>',
    plus: '<path d="M5 12h14"/><path d="M12 5v14"/>',
    discord: '<path d="M8.5 7.5c2.3-.7 4.7-.7 7 0M8 16.5c2.6.9 5.4.9 8 0M15.5 17.5l1 2c1.9-.5 3.6-1.4 5-2.6.3-3.6-.6-7.1-2.6-10.1A15 15 0 0 0 15.2 5.5l-.6 1.3M8.5 17.5l-1 2c-1.9-.5-3.6-1.4-5-2.6-.3-3.6.6-7.1 2.6-10.1a15 15 0 0 1 3.7-1.3l.6 1.3"/><circle cx="9" cy="12.5" r="1"/><circle cx="15" cy="12.5" r="1"/>',
    fullscreen: '<path d="M15 3h6v6"/><path d="M9 21H3v-6"/><path d="m21 3-7 7"/><path d="m3 21 7-7"/>',
    palette: '<circle cx="13.5" cy="6.5" r=".5"/><circle cx="17.5" cy="10.5" r=".5"/><circle cx="8.5" cy="7.5" r=".5"/><circle cx="6.5" cy="12.5" r=".5"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.93 0 1.65-.75 1.65-1.69 0-.44-.18-.84-.44-1.13-.29-.29-.44-.65-.44-1.13a1.64 1.64 0 0 1 1.67-1.67h2c3.05 0 5.55-2.5 5.55-5.55C21.97 6.01 17.46 2 12 2z"/>',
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
  const fullscreenSwitch = document.getElementById('fullscreen-switch');
  const fullscreenRow = document.getElementById('fullscreen-row');
  const updateBlock = document.getElementById('update-block');
  const updateLabel = document.getElementById('update-label');

  const HEX = /^#?([0-9a-f]{6})$/i;
  const SITE_KEYS = { bar: 'navbar-bg', text: 'nav-text-color', accent: 'secondary-color', border: 'border' };
  const SITE_FALLBACK = { bar: '#1a1a1a', text: '#a1a1aa', accent: '#e0443a', border: '#2e2e33' };
  const MAX_RADIUS = 16;
  const DEFAULT_RADIUS = 5;
  const colorsToggle = document.getElementById('colors-toggle');
  const colorsBlock = document.getElementById('colors');
  const picker = document.getElementById('picker');
  const sv = document.getElementById('sv');
  const svThumb = document.getElementById('sv-thumb');
  const hue = document.getElementById('hue');
  const hueThumb = document.getElementById('hue-thumb');
  const preview = document.getElementById('preview');
  const hexInput = document.getElementById('hex');
  const radiusSlider = document.getElementById('radius');
  const radiusFill = document.getElementById('radius-fill');
  const radiusThumb = document.getElementById('radius-thumb');
  const radiusValue = document.getElementById('radius-value');
  const rows = Array.from(document.querySelectorAll('.color-row'));
  let colors = {};
  let theme = {};
  let radius = null;
  let editing = null;
  let hsv = { h: 0, s: 0, v: 0 };
  let dragging = false;

  const clamp = (value) => Math.min(1, Math.max(0, value));

  const toHex = ({ h, s, v }) => {
    const f = (n) => {
      const k = (n + h / 60) % 6;
      const c = v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
      return Math.round(c * 255).toString(16).padStart(2, '0');
    };
    return `#${f(5)}${f(3)}${f(1)}`;
  };

  const toHsv = (hex) => {
    const n = parseInt(hex.slice(1), 16);
    const r = (n >> 16 & 255) / 255;
    const g = (n >> 8 & 255) / 255;
    const b = (n & 255) / 255;
    const max = Math.max(r, g, b);
    const d = max - Math.min(r, g, b);
    let h = 0;
    if (d) h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return { h: (h * 60 + 360) % 360, s: max ? d / max : 0, v: max };
  };

  const siteColor = (key) => {
    const value = (theme[SITE_KEYS[key]] || '').trim();
    return HEX.test(value) ? `#${HEX.exec(value)[1].toLowerCase()}` : SITE_FALLBACK[key];
  };

  const shown = (key) => colors[key] || siteColor(key);

  const live = (() => {
    let busy = false;
    let queued = null;
    const send = (command, args) => {
      if (busy) {
        queued = [command, args];
        return;
      }
      busy = true;
      invoke(command, { ...args, save: false }).catch(() => {}).finally(() => {
        busy = false;
        if (!queued) return;
        const next = queued;
        queued = null;
        send(...next);
      });
    };
    send.flush = () => { queued = null; };
    return send;
  })();

  const commit = (command, args) => {
    live.flush();
    return invoke(command, { ...args, save: true }).then(render);
  };

  const renderRows = () => {
    for (const row of rows) {
      const key = row.dataset.color;
      row.querySelector('.chip').style.background = shown(key);
      row.querySelector('.color-hex').textContent = colors[key] || 'Site';
      row.classList.toggle('site', !colors[key]);
      row.classList.toggle('active', key === editing);
    }
  };

  const renderPicker = () => {
    const hex = toHex(hsv);
    sv.style.backgroundColor = `hsl(${hsv.h}, 100%, 50%)`;
    svThumb.style.left = `${hsv.s * 100}%`;
    svThumb.style.top = `${(1 - hsv.v) * 100}%`;
    svThumb.style.background = hex;
    hueThumb.style.left = `${hsv.h / 3.6}%`;
    hueThumb.style.background = `hsl(${hsv.h}, 100%, 50%)`;
    preview.style.background = hex;
    if (document.activeElement !== hexInput) hexInput.value = hex;
  };

  const renderRadius = () => {
    const value = radius === null ? DEFAULT_RADIUS : radius;
    const at = `${(value / MAX_RADIUS) * 100}%`;
    radiusFill.style.width = at;
    radiusThumb.style.left = at;
    radiusValue.textContent = radius === null ? 'Zipto' : `${radius}px`;
    document.body.classList.toggle('rounded', radius !== null);
    if (radius === null) root.removeProperty('--radius');
    else root.setProperty('--radius', `${radius}px`);
  };

  const renderLook = (info) => {
    colors = info.colors || {};
    theme = info.theme || {};
    if (!dragging) {
      radius = info.radius === undefined ? null : info.radius;
      if (editing && toHex(hsv) !== shown(editing)) hsv = toHsv(shown(editing));
    }
    renderRows();
    renderRadius();
    if (editing && !dragging) renderPicker();
  };

  const drag = (el, move, end) => {
    el.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      event.stopPropagation();
      el.setPointerCapture(event.pointerId);
      dragging = true;
      const at = (e) => {
        const rect = el.getBoundingClientRect();
        move(clamp((e.clientX - rect.left) / rect.width), clamp((e.clientY - rect.top) / rect.height));
      };
      const up = () => {
        el.removeEventListener('pointermove', at);
        el.removeEventListener('pointerup', up);
        el.removeEventListener('pointercancel', up);
        dragging = false;
        end();
      };
      el.addEventListener('pointermove', at);
      el.addEventListener('pointerup', up);
      el.addEventListener('pointercancel', up);
      at(event);
    });
  };

  const pickColor = () => {
    const value = toHex(hsv);
    colors = { ...colors, [editing]: value };
    hexInput.classList.remove('bad');
    renderRows();
    renderPicker();
    live('menu_color', { key: editing, value });
  };

  const saveColor = () => {
    if (editing) commit('menu_color', { key: editing, value: toHex(hsv) });
  };

  drag(sv, (x, y) => {
    hsv = { ...hsv, s: x, v: 1 - y };
    pickColor();
  }, saveColor);

  drag(hue, (x) => {
    hsv = { ...hsv, h: Math.min(x * 360, 359.9) };
    pickColor();
  }, saveColor);

  drag(radiusSlider, (x) => {
    radius = Math.round(x * MAX_RADIUS);
    renderRadius();
    live('menu_radius', { value: radius });
  }, () => commit('menu_radius', { value: radius }));

  for (const row of rows) {
    row.addEventListener('click', (event) => {
      event.stopPropagation();
      editing = editing === row.dataset.color ? null : row.dataset.color;
      picker.hidden = !editing;
      if (editing) {
        row.after(picker);
        hsv = toHsv(shown(editing));
        hexInput.classList.remove('bad');
        renderPicker();
      }
      renderRows();
      reportSize();
    });
  }

  const applyHex = () => {
    const match = HEX.exec(hexInput.value.trim());
    if (!match) {
      hexInput.classList.add('bad');
      return;
    }
    hexInput.classList.remove('bad');
    hsv = toHsv(`#${match[1].toLowerCase()}`);
    renderPicker();
    saveColor();
  };

  hexInput.addEventListener('input', () => {
    hexInput.classList.remove('bad');
    if (HEX.test(hexInput.value.trim())) applyHex();
  });
  hexInput.addEventListener('keydown', (event) => {
    if (event.key === 'Enter') applyHex();
  });
  hexInput.addEventListener('blur', () => {
    if (!HEX.test(hexInput.value.trim())) hexInput.value = toHex(hsv);
    hexInput.classList.remove('bad');
  });

  document.getElementById('hex-clear').addEventListener('click', (event) => {
    event.stopPropagation();
    if (!editing) return;
    commit('menu_color', { key: editing, value: null });
  });

  document.getElementById('radius-reset').addEventListener('click', (event) => {
    event.stopPropagation();
    commit('menu_radius', { value: null });
  });

  colorsToggle.addEventListener('click', (event) => {
    event.stopPropagation();
    colorsBlock.hidden = !colorsBlock.hidden;
    colorsToggle.setAttribute('aria-expanded', colorsBlock.hidden ? 'false' : 'true');
    colorsToggle.classList.toggle('open', !colorsBlock.hidden);
    reportSize();
  });

  const render = (info) => {
    if (!info) return;
    for (const [key, value] of Object.entries(info.theme || {})) root.setProperty(`--${key}`, value);
    zoomEl.textContent = `${Math.round(info.zoom * 100)}%`;
    discordSwitch.classList.toggle('on', !!info.discord);
    discordRow.setAttribute('aria-checked', info.discord ? 'true' : 'false');
    versionEl.textContent = `Zipto Desktop ${info.version}`;
    fullscreenSwitch.classList.toggle('on', !!info.start_fullscreen);
    fullscreenRow.setAttribute('aria-checked', info.start_fullscreen ? 'true' : 'false');
    renderLook(info);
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

  const reportSize = () => invoke('menu_size', { height: Math.ceil(dropdown.scrollHeight + dropdown.offsetHeight - dropdown.clientHeight) });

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
