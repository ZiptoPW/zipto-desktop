(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri.core.invoke;
  const $ = (id) => document.getElementById(id);

  const SLOW_AFTER = 10000;
  const WAITING = ['checking', 'connecting', 'loading'];
  let stage = { stage: 'checking' };
  let slow = false;
  let slowTimer = 0;
  const CONTINUE_AFTER = 6000;
  let continueTimer = 0;

  const mb = (bytes) => (bytes / 1048576).toFixed(1);

  const view = (s) => {
    switch (s.stage) {
      case 'connecting':
        return { tag: 'Starting', label: 'Connecting to zipto.pw', pct: 35, hint: 'This takes a few seconds' };
      case 'loading':
        return { tag: 'Starting', label: 'Loading the hotel', pct: 70, hint: 'This takes a few seconds' };
      case 'ready':
        return { tag: 'Ready', green: true, label: 'Opening Zipto', pct: 100, hint: 'This takes a few seconds' };
      case 'downloading': {
        const pct = s.total ? Math.min(100, Math.floor((s.done / s.total) * 100)) : null;
        return {
          tag: 'Updating',
          label: `Downloading v${s.version}`,
          pct,
          busy: pct === null,
          hint: s.total ? `${mb(s.done)} / ${mb(s.total)} MB` : `${mb(s.done)} MB`,
          secondary: 'Skip',
        };
      }
      case 'installing':
        return { tag: 'Updating', label: 'Installing update', pct: 100, busy: true, hint: 'Zipto restarts on its own' };
      case 'update-failed':
        return { tag: 'Update failed', msg: "The update couldn't download. Zipto will try again next launch.", primary: 'Continue' };
      case 'failed':
        return { tag: 'Offline', msg: "Can't reach zipto.pw. Check your internet, then try again.", secondary: 'Close', primary: 'Try again' };
      default:
        return { tag: 'Starting', label: 'Checking for updates', pct: 10, hint: 'This takes a few seconds' };
    }
  };

  const render = () => {
    let v = view(stage);
    if (slow && WAITING.includes(stage.stage)) {
      v = { ...v, pct: null, busy: true, hint: 'Taking longer than usual', primary: 'Open anyway' };
    }
    $('tag').textContent = v.tag;
    $('tag').classList.toggle('green', !!v.green);
    $('progress').hidden = !!v.msg;
    $('msg').hidden = !v.msg;
    $('msg').textContent = v.msg || '';
    if (!v.msg) {
      $('label').textContent = v.label;
      $('pct').textContent = v.pct == null || v.busy ? '' : `${v.pct}%`;
      $('bar').classList.toggle('busy', !!v.busy);
      $('fill').style.width = v.busy ? '' : `${v.pct || 0}%`;
    }
    $('hint').textContent = v.hint || '';
    $('secondary').hidden = !v.secondary;
    $('secondary').textContent = v.secondary || '';
    $('primary').hidden = !v.primary;
    $('primary').textContent = v.primary || '';
    $('ver').hidden = !!(v.primary || v.secondary);
  };

  const armSlow = () => {
    clearTimeout(slowTimer);
    slow = false;
    slowTimer = setTimeout(() => { slow = true; render(); }, SLOW_AFTER);
  };

  const set = (next) => {
    stage = next;
    if (!WAITING.includes(stage.stage)) clearTimeout(slowTimer);
    clearTimeout(continueTimer);
    if (stage.stage === 'update-failed') continueTimer = setTimeout(() => $('primary').click(), CONTINUE_AFTER);
    render();
  };

  $('primary').addEventListener('click', () => {
    if (stage.stage === 'failed') {
      armSlow();
      set({ stage: 'connecting' });
      invoke('launcher_action', { action: 'retry' });
    } else if (stage.stage === 'update-failed') {
      armSlow();
      invoke('launcher_action', { action: 'continue' });
    } else {
      invoke('launcher_action', { action: 'open' });
    }
  });
  $('secondary').addEventListener('click', () => {
    if (stage.stage === 'downloading') {
      armSlow();
      invoke('launcher_action', { action: 'skip' });
    } else {
      invoke('launcher_action', { action: 'quit' });
    }
  });

  let heard = false;
  tauri.event.listen('launcher-stage', (event) => { heard = true; set(event.payload); })
    .then(() => invoke('launcher_state'))
    .then((info) => {
      $('ver').textContent = `v${info.version}`;
      if (!heard) set(info.stage);
    });
  armSlow();
  render();
})();
