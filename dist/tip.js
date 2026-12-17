(() => {
  const tauri = window.__TAURI__;
  const root = document.documentElement.style;
  const tip = document.getElementById('tip');
  const bubble = document.getElementById('bubble');
  const arrow = document.getElementById('arrow');

  const MARGIN = 4;
  const MAX_WIDTH = 220;
  const LOOK_VARS = { bar: '--bar', text: '--text', accent: '--accent', border: '--edge' };

  const applyLook = (theme, look) => {
    for (const [key, value] of Object.entries(theme || {})) root.setProperty(`--${key}`, value);
    const colors = (look && look.colors) || {};
    for (const [key, name] of Object.entries(LOOK_VARS)) {
      if (colors[key]) root.setProperty(name, colors[key]);
      else root.removeProperty(name);
    }
    const radius = look && look.radius;
    if (radius === null || radius === undefined) root.removeProperty('--radius');
    else root.setProperty('--radius', `${radius}px`);
  };

  const place = (center) => {
    const width = tip.offsetWidth;
    const room = window.innerWidth - MARGIN;
    const left = Math.min(Math.max(center - width / 2, MARGIN), Math.max(room - width, MARGIN));
    tip.style.left = `${left}px`;
    arrow.style.left = `${Math.min(Math.max(center - left, 10), width - 10)}px`;
  };

  tauri.event.listen('tip-show', (event) => {
    const { text, arrow: center, theme, look } = event.payload;
    applyLook(theme, look);
    bubble.textContent = text;
    bubble.classList.remove('wrap');
    if (bubble.offsetWidth > MAX_WIDTH) bubble.classList.add('wrap');
    place(center);
    tip.classList.remove('show');
    void tip.offsetWidth;
    tip.classList.add('show');
  });
})();
