(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;
  const listen = tauri.event.listen;
  const win = tauri.window.getCurrentWindow();

  const $ = (id) => document.getElementById(id);
  const checks = { desktop: true, start_menu: true, agree: false, launch: true };
  let mode = 'install';
  let busy = false;

  const show = (name) => {
    for (const page of document.querySelectorAll('[data-page]')) page.hidden = page.dataset.page !== name;
  };

  for (const row of document.querySelectorAll('[data-check]')) {
    row.addEventListener('click', () => {
      const key = row.dataset.check;
      checks[key] = !checks[key];
      row.querySelector('.box').classList.toggle('on', checks[key]);
      if (key === 'agree') $('install').disabled = !checks.agree;
      if (key === 'launch') $('finish').textContent = checks.launch ? 'Enter Zipto' : 'Close';
    });
  }

  $('minimize').addEventListener('click', () => win.minimize());
  $('close').addEventListener('click', () => { if (!busy) win.close(); });
  for (const el of document.querySelectorAll('[data-close]')) el.addEventListener('click', () => { if (!busy) win.close(); });

  $('browse').addEventListener('click', async () => {
    const dir = await invoke('pick_folder');
    if (dir) $('dir').textContent = dir;
  });
  $('to-terms').addEventListener('click', () => show('terms'));
  $('back').addEventListener('click', () => show('welcome'));
  $('retry').addEventListener('click', () => show(mode === 'uninstall' ? 'uninstall' : 'welcome'));

  const begin = (title) => {
    busy = true;
    $('progress-title').textContent = title;
    $('progress-log').innerHTML = '';
    $('error').hidden = true;
    $('retry').hidden = true;
    $('progress-close').disabled = true;
    show('progress');
  };

  $('install').addEventListener('click', () => {
    begin('Installing');
    invoke('start_install', { desktop: checks.desktop, startMenu: checks.start_menu });
  });
  $('uninstall').addEventListener('click', () => {
    begin('Uninstalling');
    invoke('start_uninstall');
  });
  $('finish').addEventListener('click', () => invoke('finish', { launch: mode !== 'uninstall' && checks.launch }));

  listen('setup-progress', ({ payload }) => {
    $('progress-label').textContent = payload.label;
    $('progress-percent').textContent = `${payload.percent}%`;
    $('progress-bar').style.width = `${payload.percent}%`;
    $('progress-log').replaceChildren(...payload.done.map((line) => { const div = document.createElement('div'); div.textContent = line; return div; }));
  });

  listen('setup-done', () => {
    busy = false;
    setTimeout(() => show('done'), 350);
  });

  listen('setup-failed', ({ payload }) => {
    busy = false;
    $('error').textContent = payload.message;
    $('error').hidden = false;
    $('retry').hidden = false;
    $('progress-close').disabled = false;
    $('progress-hint').textContent = '';
  });

  invoke('setup_info').then((info) => {
    mode = info.mode;
    $('version').textContent = `Desktop ${info.version}`;
    $('dir').textContent = info.dir;
    $('uninstall-dir').textContent = info.dir;
    $('size').textContent = `About ${info.size_mb} MB`;
    if (mode === 'uninstall') {
      $('progress-steps').hidden = true;
      $('done-steps').hidden = true;
      $('launch-row').hidden = true;
      $('done-title').textContent = 'Removed';
      $('done-text').textContent = 'Zipto is uninstalled.';
      $('done-sub').textContent = 'Thanks for playing. Come back any time at zipto.pw.';
      $('finish').textContent = 'Close';
      show('uninstall');
      return;
    }
    if (info.upgrade) {
      $('welcome-title').textContent = info.upgrade === info.version ? 'Repair Zipto' : 'Update Zipto';
      const lead = $('welcome-lead');
      const bold = (text) => { const b = document.createElement('b'); b.textContent = text; return b; };
      lead.replaceChildren('Zipto ', bold(info.upgrade), ' is installed. This installs ', bold(info.version), ' in the same folder.');
      $('path-field').hidden = true;
      $('install').textContent = 'Update';
      $('done-text').textContent = 'Zipto is up to date.';
    }
    show('welcome');
  });
})();
