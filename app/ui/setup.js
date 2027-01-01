/* Broom Setup wizard (Linux / KDE Breeze Dark). Standalone page: setup.html.
 * Talks to the Rust backend with the same `api(action, params)` IPC as the main app. */
'use strict';

const invoke = (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) || (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke);

async function api(action, params = {}) {
  if (!invoke) throw new Error('Tauri runtime not available (open the app through Tauri)');
  return invoke('api', { action, params });
}
async function cmd(name) {
  if (!invoke) throw new Error('Tauri runtime not available');
  return invoke(name);
}

const $ = (id) => document.getElementById(id);
const card = $('card');
const acts = $('acts');
const stepsEl = $('steps');

const IC = {
  check: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  warn: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 8v5m0 3.5h.01M10.3 4.2 2.9 17a2 2 0 0 0 1.7 3h14.8a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  cross: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/></svg>',
};

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function errText(e) {
  if (!e) return 'unknown error';
  return String(e.message ? e.message : e);
}
function fmtBytes(n) {
  n = Number(n || 0);
  if (!isFinite(n)) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return (i === 0 ? n.toFixed(0) : n.toFixed(n >= 100 ? 0 : 1)) + ' ' + u[i];
}

/* Render the GitHub release notes safely: headings, bullet lists, **bold** and `code`.
 * Everything is escaped first, so release text can never inject markup. */
function notesHtml(text) {
  const inline = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, '<b>$1</b>').replace(/`([^`]+)`/g, '<code>$1</code>');
  const lines = String(text || '').split(/\r?\n/);
  let out = '';
  let inList = false;
  const close = () => { if (inList) { out += '</ul>'; inList = false; } };
  for (const raw of lines) {
    const line = raw.trim();
    if (!line) { close(); continue; }
    if (/^#{1,6}\s/.test(line)) {
      close();
      out += `<div class="chg-t">${inline(line.replace(/^#{1,6}\s+/, ''))}</div>`;
    } else if (/^[-*]\s+/.test(line)) {
      if (!inList) { out += '<ul class="chg">'; inList = true; }
      out += `<li><span>${inline(line.replace(/^[-*]\s+/, ''))}</span></li>`;
    } else {
      close();
      out += `<p class="chg-p">${inline(line)}</p>`;
    }
  }
  close();
  return out;
}

/* ---------------------------------------------------------------- wizard state */

const S = {
  status: null,
  flow: 'install',
  screen: 'boot',
  opts: { menu: true, command: true, shortcut: false },
  keepData: true,
  confirmed: false,
  update: null,
  result: null,
};
let liveTimer = null;

const FLOWS = {
  install: ['Welcome', 'Options', 'Installation', 'Summary'],
  update: ['Update', 'Download', 'Install', 'Restart'],
  uninstall: ['Uninstall', 'Removing', 'Summary'],
};

function clearLive() {
  if (liveTimer) { clearInterval(liveTimer); liveTimer = null; }
}

function setFlow(flow, screen, idx) {
  S.flow = flow;
  S.screen = screen;
  const list = FLOWS[flow] || FLOWS.install;
  stepsEl.innerHTML = list
    .map((name, i) => `<div class="st ${i === idx ? 'on' : ''} ${idx >= 0 && i < idx ? 'done' : ''}"><span>${esc(name)}</span></div>`)
    .join('');
}

function setActs(items) {
  acts.innerHTML = '';
  (items || []).forEach((it) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.textContent = it.label;
    if (it.id) b.id = it.id;
    if (it.kind === 'link') {
      b.className = 'link' + (it.dan ? ' dan' : '');
    } else {
      b.className = 'b' + (it.kind ? ' ' + it.kind : '');
    }
    if (it.primary) b.dataset.primary = '1';
    if (it.disabled) b.disabled = true;
    if (it.run) b.addEventListener('click', it.run);
    acts.appendChild(b);
  });
}

/* ---------------------------------------------------------------- window helpers */

async function closeWindow() {
  try { await cmd('setup_window_close'); } catch (_) { /* window already gone */ }
}
async function openMain() {
  try { await cmd('setup_window_show_main'); } catch (e) { showError({ title: 'Could not open the Broom window', body: errText(e), actions: [{ label: 'Close', kind: 'pri', run: closeWindow }] }); }
}
async function restartApp() {
  try { await cmd('setup_restart'); } catch (e) { showError({ title: 'Could not restart Broom', body: errText(e) + '\nQuit Broom and start it again to use the new version.', actions: [{ label: 'Close', kind: 'pri', run: closeWindow }] }); }
}
async function openUrl(url) {
  if (!url) return;
  try {
    await api('setup_open_url', { url });
  } catch (e) {
    showError({
      title: 'Could not open your browser',
      body: 'Open this page by hand:\n' + url,
      code: errText(e),
      rail: [S.flow, 0],
      actions: [{ label: 'Back', kind: 'pri', run: resume, primary: true }],
    });
  }
}
function resume() {
  const c = (S.update && S.update.check) || {};
  if (S.status && S.status.installed && c.newer) showUpdateAvail();
  else if (S.status && S.status.installed) startUpdateCheck();
  else showWelcome();
}

/* ---------------------------------------------------------------- shared pieces */

function phaseRow(p) {
  const mark = p.status === 'done' ? IC.check : p.status === 'run' ? '<span class="spin"></span>' : p.status === 'failed' ? IC.cross : p.status === 'skipped' ? '–' : '';
  return `<div class="ph ${esc(p.status)}"><span class="pd">${mark}</span><div><div class="pt">${esc(p.label)}</div>${p.detail ? `<div class="pmeta">${esc(p.detail)}</div>` : ''}</div></div>`;
}

function failedCode(r) {
  const steps = (r && r.steps) || [];
  const f = steps.find((s) => s && s.status === 'failed');
  if (f) return (f.label || f.id || 'step') + ': ' + (f.detail || 'failed');
  return (r && r.error) || '';
}

function showError(o) {
  clearLive();
  if (o.rail) setFlow(o.rail[0], 'error', o.rail[1]);
  else setFlow(S.flow, 'error', -1);
  card.innerHTML = `
    <p class="kicker bad">Stopped</p>
    <div class="card-body">
      <div class="errwrap">
        <div class="errico">${IC.warn}</div>
        <div>
          <div class="err-t">${esc(o.title)}</div>
          <p class="err-b">${esc(o.body)}</p>
          ${o.code ? `<div class="errcode">${esc(o.code)}</div>` : ''}
        </div>
      </div>
    </div>`;
  card.scrollTop = 0;
  setActs(o.actions || [{ label: 'Close', run: closeWindow }]);
}

/* Custom titlebar on Windows (the native frame is disabled in the Rust backend). */
function setupTitlebar(enabled) {
  if (!enabled) return;
  document.body.classList.add('has-titlebar');
  const tb = $('titlebar');
  const win = window.__TAURI__ && window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow ? window.__TAURI__.window.getCurrentWindow() : null;
  if (!tb || !win) return;
  const syncMax = () => { win.isMaximized().then((m) => tb.classList.toggle('maximized', !!m)).catch(() => {}); };
  const b = (id, fn) => { const el = $(id); if (el) el.addEventListener('click', fn); };
  b('tbMin', () => win.minimize().catch(() => {}));
  b('tbMax', () => win.toggleMaximize().then(syncMax).catch(() => {}));
  b('tbClose', () => win.close().catch(() => {}));
  tb.addEventListener('dblclick', (ev) => { if (ev.target === tb) win.toggleMaximize().then(syncMax).catch(() => {}); });
  window.addEventListener('resize', syncMax);
  syncMax();
}

function renderBoot() {
  setFlow('install', 'boot', -1);
  card.innerHTML = '<div class="bootcard"><span class="spin"></span><div class="bt">Starting Broom Setup…</div></div>';
  setActs([]);
}

/* ---------------------------------------------------------------- boot */

async function init() {
  renderBoot();
  try {
    S.status = await api('setup_status');
  } catch (e) {
    showError({
      title: 'Broom Setup could not start',
      body: 'The backend did not answer: ' + errText(e),
      code: 'setup_status',
      actions: [{ label: 'Close', run: closeWindow }, { label: 'Retry', kind: 'pri', run: init, primary: true }],
    });
    return;
  }
  const st = S.status;
  setupTitlebar(!!st.custom_titlebar);
  $('sideVer').textContent = 'v' + st.version + ' · ' + (st.os_linux ? 'Linux ' + st.arch : st.os);
  $('kbarMeta').textContent = (st.appimage ? 'AppImage' : 'Broom Desktop') + ' · ' + st.version;
  if (!st.os_linux) {
    showError({
      title: 'This wizard is for Linux',
      body: 'Windows and macOS use the Broom installer for their platform (setup .exe or the drag-to-Applications .dmg). There is nothing to set up here.',
      code: 'os: ' + st.os,
      rail: ['install', -1],
      actions: [{ label: 'Close', kind: 'pri', run: closeWindow }],
    });
    return;
  }
  if (st.uninstall_hint) { S.keepData = true; S.confirmed = false; showUninstall(); return; }
  if (st.installed) { startUpdateCheck(); return; }
  showWelcome();
}

/* ---------------------------------------------------------------- install flow */

function dismiss() {
  api('setup_dismiss').then(closeWindow, closeWindow);
}

function showWelcome() {
  const st = S.status;
  setFlow('install', 'welcome', 0);
  card.innerHTML = `
    <p class="kicker">Broom Desktop · v${esc(st.version)} · Linux ${esc(st.arch)}</p>
    <h1 class="h1">Set up Broom Desktop</h1>
    <p class="lead">Clean junk, free up RAM, uninstall apps and diagnose your PC — from one app. Version ${esc(st.version)}. It installs for your user only, so no root password is needed.</p>
    <div class="card-body">
      <ul class="feat">
        <li><i class="ico">${IC.check}</i><span><b>Broom Desktop</b> — dashboard, clean, uninstall, tweaks, tools</span></li>
        <li><i class="ico">${IC.check}</i><span><b>App menu entry</b> — Broom shows up in your app grid with its icon</span></li>
        <li><i class="ico">${IC.check}</i><span><b>broom</b> command (optional) — starts Broom from a terminal</span></li>
        <li><i class="ico">${IC.check}</i><span>No telemetry · no account · uninstalls cleanly</span></li>
      </ul>
      <div class="chips">
        <span class="chip">user install</span>
        <span class="chip">${esc(st.binary_target)}</span>
        <span class="chip">MIT licence</span>
        <span class="chip">${esc(st.appimage ? 'AppImage' : 'Broom Desktop')}</span>
      </div>
    </div>`;
  card.scrollTop = 0;
  setActs([
    { label: 'Remove Broom…', kind: 'link', dan: true, run: () => { S.keepData = true; S.confirmed = false; showUninstall(); } },
    { label: 'Not now', run: dismiss },
    { label: 'Continue', kind: 'pri', run: showOptions, primary: true },
  ]);
}

function showOptions() {
  const st = S.status;
  setFlow('install', 'options', 1);
  const cli = st.cli_on_path;
  card.innerHTML = `
    <p class="kicker">Step 2 of 4</p>
    <h1 class="h1">Where should Broom go?</h1>
    <p class="lead">Pick what Broom should add for your user. You can change this later with <span class="mono">broom-desktop --setup</span>.</p>
    <div class="card-body">
      <div class="fieldrow">
        <div class="lbl">Install location</div>
        <div class="pathbox"><span class="mono">${esc(st.binary_target)}</span><span class="tag">user</span></div>
      </div>
      <div class="opts">
        <div class="opt">
          <input class="ck" type="checkbox" id="optMenu" ${S.opts.menu ? 'checked' : ''}>
          <div><label class="ot" for="optMenu" style="cursor:pointer">Create application menu entry</label>
          <div class="od">Broom appears in your app grid with its icon · <span class="mono">${esc(st.desktop_entry)}</span></div></div>
        </div>
        <div class="opt ${cli ? 'disabled' : ''}">
          <input class="ck" type="checkbox" id="optCommand" ${S.opts.command && !cli ? 'checked' : ''} ${cli ? 'disabled' : ''}>
          <div><label class="ot" for="optCommand" ${cli ? '' : 'style="cursor:pointer"'}>Add <code>broom</code> command to ~/.local/bin</label>
          <div class="od">${cli ? 'A broom CLI is already on PATH' + (typeof cli === 'string' ? ' (' + esc(cli) + ')' : '') + '. It will not be replaced.' : 'Starts Broom from a terminal · ' + esc(st.command_path)}</div></div>
        </div>
        <div class="opt">
          <input class="ck" type="checkbox" id="optShortcut" ${S.opts.shortcut ? 'checked' : ''}>
          <div><label class="ot" for="optShortcut" style="cursor:pointer">Create desktop shortcut</label>
          <div class="od">A Broom launcher on your desktop · <span class="mono">${esc(st.desktop_dir)}</span></div></div>
        </div>
      </div>
      <p class="note" style="margin-top:14px">Broom keeps your rules, quarantine and settings in <b class="mono">${esc(st.data_dir)}</b>. Nothing leaves this PC.</p>
    </div>`;
  card.scrollTop = 0;
  const bind = (id, key, locked) => {
    const el = $(id);
    if (el) el.addEventListener('change', () => { S.opts[key] = el.checked; });
    if (locked && el) S.opts[key] = false;
  };
  bind('optMenu', 'menu', false);
  bind('optCommand', 'command', !!cli);
  bind('optShortcut', 'shortcut', false);
  setActs([
    { label: 'Back', run: showWelcome },
    { label: 'Install Broom', kind: 'pri', run: startInstall, primary: true },
  ]);
}

function startInstall() {
  const st = S.status;
  const phases = [
    { id: 'check', label: 'Checking environment' },
    { id: 'binary', label: 'Copying Broom Desktop' },
    { id: 'icon', label: 'Installing the app icon' },
    { id: 'desktop', label: 'Writing the menu entry' },
    { id: 'command', label: 'Creating the broom command' },
    { id: 'shortcut', label: 'Creating the desktop shortcut' },
    { id: 'register', label: 'Registering with the desktop' },
  ];
  runPhases({
    flow: 'install',
    screen: 'progress',
    idx: 2,
    rail: ['install', 2],
    title: { kicker: 'Installing', h: 'Setting up Broom ' + st.version, lead: 'This takes a moment. You can keep using your PC.' },
    phases,
    run: () => api('setup_install', { menu: S.opts.menu, command: S.opts.command, desktop_shortcut: S.opts.shortcut }),
    onFinish: (r) => {
      if (r && r.ok) { S.result = r; showDone(); return; }
      const msg = (r && r.error) || 'Broom Setup could not finish the installation.';
      showError({
        title: 'Broom was not fully installed',
        body: msg,
        code: failedCode(r),
        rail: ['install', 2],
        actions: [
          { label: 'Close', run: closeWindow },
          { label: 'Back to options', kind: 'pri', run: showOptions, primary: true },
        ],
      });
    },
  });
}

function showDone() {
  const st = S.status;
  const r = S.result || {};
  const created = r.created || [];
  const steps = r.steps || [];
  const skipped = steps.filter((s) => s && s.status === 'skipped' && s.detail && !/not requested/i.test(s.detail));
  setFlow('install', 'done', 3);
  card.innerHTML = `
    <p class="kicker ok">Installed</p>
    <div class="card-body" style="display:flex;flex-direction:column;justify-content:center">
      <div class="done">
        <div class="done-badge">${IC.check}</div>
        <div>
          <div class="done-t">Broom is set up</div>
          <p class="lead">Version ${esc(r.version || st.version)} is ready. ${created.length ? created.length + ' item(s) were created for your user — no root password, no system folders.' : 'Everything was already in place. You can start Broom from your app grid.'}</p>
          ${created.length ? `<ul class="done-list">${created.map((p) => `<li>${IC.check}<span>${esc(p)}</span></li>`).join('')}</ul>` : ''}
        </div>
      </div>
      ${skipped.length ? `<p class="note" style="margin-top:16px">${skipped.map((s) => '• ' + esc(s.detail)).join('<br>')}</p>` : ''}
    </div>`;
  card.scrollTop = 0;
  setActs([
    { label: 'Remove Broom…', kind: 'link', dan: true, run: () => { S.keepData = true; S.confirmed = false; showUninstall(); } },
    { label: 'Close', run: closeWindow },
    { label: 'Open Broom', kind: 'pri', run: openMain, primary: true },
  ]);
}

/* ---------------------------------------------------------------- update flow */

async function startUpdateCheck() {
  clearLive();
  setFlow('update', 'updatecheck', 0);
  card.innerHTML = '<div class="bootcard"><span class="spin"></span><div class="bt">Checking for updates…</div></div>';
  setActs([{ label: 'Close', run: closeWindow }]);
  try {
    S.update = await api('update_check');
  } catch (e) {
    S.update = null;
    showError({
      title: 'Could not check for updates',
      body: 'Broom could not reach GitHub: ' + errText(e) + '. The app still works — you can close this window and start Broom.',
      code: 'update_check',
      rail: ['update', 0],
      actions: [
        { label: 'Close', run: closeWindow },
        { label: 'Retry', kind: 'pri', run: startUpdateCheck, primary: true },
      ],
    });
    return;
  }
  const c = (S.update && S.update.check) || {};
  if (c.newer) showUpdateAvail();
  else showUpToDate();
}

function showUpdateAvail() {
  const st = S.status;
  const c = S.update.check;
  const notes = String(c.notes || '').trim();
  setFlow('update', 'updateavail', 0);
  card.innerHTML = `
    <p class="kicker">Update available</p>
    <h1 class="h1">Broom ${esc(c.latest)} is ready to install</h1>
    <p class="lead">Version ${esc(c.current)} is installed. Updating replaces the app file and keeps your settings, rules, quarantine and history.</p>
    <div class="card-body">
      <div class="vercmp">
        <span class="vfrom">${esc(c.current)}</span><span class="varrow">→</span><span class="vto">${esc(c.latest)}</span>
        ${c.asset ? `<span class="chip">${esc(c.asset)}</span>` : ''}
        <span class="chip">SHA-256 checked</span>
      </div>
      ${notes ? `<div class="notes" tabindex="0">${notesHtml(notes.slice(0, 2400))}</div>` : '<p class="note">The release notes are on the GitHub release page.</p>'}
      <p class="note" style="margin-top:14px">Your data stays in <b class="mono">${esc(st.data_dir)}</b>. Broom never deletes rules or quarantine during an update.</p>
    </div>`;
  card.scrollTop = 0;
  setActs([
    { label: 'Release page', kind: 'link', run: () => openUrl(c.release_url) },
    { label: 'Later', run: closeWindow },
    { label: 'Install update', kind: 'pri', run: runUpdate, primary: true },
  ]);
}

function runUpdate() {
  const c = (S.update && S.update.check) || {};
  const latest = c.latest || 'new';
  const phases = [
    { id: 'check', label: 'Checking the release' },
    { id: 'download', label: 'Downloading Broom ' + latest },
    { id: 'verify', label: 'Verifying SHA-256 checksum and build provenance' },
    { id: 'replace', label: 'Replacing Broom Desktop' },
  ];
  runPhases({
    flow: 'update',
    screen: 'updateprogress',
    idx: 1,
    rail: ['update', 1],
    title: { kicker: 'Updating', h: 'Installing Broom ' + latest, lead: 'Downloading and verifying the update. Do not close Broom.' },
    phases,
    run: () => api('setup_update_run'),
    onFinish: (r) => {
      if (r && r.ok) { showUpdated(r); return; }
      showError({
        title: 'The update did not complete',
        body: ((r && r.error) || 'The update stopped. Nothing was replaced.') + ' Your current version still works.',
        code: failedCode(r),
        rail: ['update', 1],
        actions: [
          { label: 'Release page', kind: 'link', run: () => openUrl(c.release_url) },
          { label: 'Close', run: closeWindow },
          { label: 'Retry update', kind: 'pri', run: runUpdate, primary: true },
        ],
      });
    },
  });
}

function showUpdated(r) {
  const st = S.status;
  setFlow('update', 'updated', 3);
  card.innerHTML = `
    <p class="kicker ok">Update installed</p>
    <div class="card-body" style="display:flex;flex-direction:column;justify-content:center">
      <div class="done">
        <div class="done-badge">${IC.check}</div>
        <div>
          <div class="done-t">Update installed — restart Broom</div>
          <p class="lead">Broom ${esc(r.version || '')} is in place at <span class="mono">${esc(r.target || st.binary_target)}</span>. Restart Broom to use the new version. Settings, rules and quarantine were kept.</p>
        </div>
      </div>
    </div>`;
  card.scrollTop = 0;
  setActs([
    { label: 'Close', run: closeWindow },
    { label: 'Restart Broom', kind: 'pri', run: restartApp, primary: true },
  ]);
}

function showUpToDate() {
  const c = (S.update && S.update.check) || {};
  setFlow('update', 'uptodate', 0);
  card.innerHTML = `
    <p class="kicker ok">Up to date</p>
    <div class="card-body" style="display:flex;flex-direction:column;justify-content:center">
      <div class="done">
        <div class="done-badge info">${IC.check}</div>
        <div>
          <div class="done-t">Broom is up to date</div>
          <p class="lead">Version ${esc(c.current || S.status.version)} is the latest release${c.latest ? ' (latest: ' + esc(c.latest) + ')' : ''}. Everything is set up.</p>
        </div>
      </div>
    </div>`;
  card.scrollTop = 0;
  setActs([
    { label: 'Remove Broom…', kind: 'link', dan: true, run: () => { S.keepData = true; S.confirmed = false; showUninstall(); } },
    { label: 'Close', run: closeWindow },
    { label: 'Open Broom', kind: 'pri', run: openMain, primary: true },
  ]);
}

/* ---------------------------------------------------------------- uninstall flow */

function keepNote(st) {
  return S.keepData
    ? 'Rules, quarantine, settings and history · ' + fmtBytes(st.data_bytes) + ' · ' + st.data_dir
    : 'The whole data folder will be deleted: ' + st.data_dir;
}

function showUninstall() {
  const st = S.status;
  setFlow('uninstall', 'uninstall', 0);
  const removed = [
    'Broom Desktop · ' + st.binary_target,
    'broom launcher · ' + st.command_path + ' (only if Broom Setup created it)',
    'Menu entry · ' + st.desktop_entry,
    'App icons · ' + st.icon_dir,
    'Desktop shortcut · ' + st.desktop_dir + '/broom.desktop (if created)',
    'Broom Setup manifest',
  ];
  const kept = ['Your rules and protected paths', 'Quarantine sets and backups', 'Settings, history and profiles'];
  setCardUninstall(st, removed, kept);
  card.scrollTop = 0;
  const sw = $('keepData'), ck = $('confirmUn'), note = $('keepNote');
  sw.addEventListener('change', () => { S.keepData = sw.checked; note.textContent = keepNote(st); });
  ck.addEventListener('change', () => { S.confirmed = ck.checked; syncRemove(); });
  S.confirmed = false;
  syncRemove();
  setActs([
    { label: 'Cancel', run: closeWindow },
    { label: 'Remove Broom', kind: 'dan', id: 'btnRemove', disabled: true, run: runUninstall },
  ]);
  syncRemove();
}

function syncRemove() {
  const b = $('btnRemove');
  if (b) b.disabled = !S.confirmed;
}

function setCardUninstall(st, removed, kept) {
  card.innerHTML = `
    <p class="kicker bad">Uninstall</p>
    <h1 class="h1">Remove Broom from this PC</h1>
    <p class="lead">Broom removes the files and shortcuts Broom Setup created for your user. Your rules, quarantine and settings are kept unless you turn that off.</p>
    <div class="card-body">
      <div class="cols2">
        <div class="panel"><div class="pk">Will be removed</div><ul class="ul">${removed.map((x) => `<li><span>${esc(x)}</span></li>`).join('')}</ul></div>
        <div class="panel keep"><div class="pk">Kept on this PC</div><ul class="ul keep">${kept.map((x) => `<li><span>${esc(x)}</span></li>`).join('')}</ul></div>
      </div>
      <div class="opts" style="gap:12px">
        <div class="opt">
          <input class="sw" type="checkbox" id="keepData" ${S.keepData ? 'checked' : ''}>
          <div><label class="ot" for="keepData" style="cursor:pointer">Keep my Broom data</label><div class="od" id="keepNote">${esc(keepNote(st))}</div></div>
        </div>
        <div class="opt">
          <input class="ck" type="checkbox" id="confirmUn">
          <div><label class="ot" for="confirmUn" style="cursor:pointer">I understand Broom removes the app and its shortcuts</label></div>
        </div>
      </div>
    </div>`;
}

function runUninstall() {
  const phases = [
    { id: 'files', label: 'Removing app files, menu entry and icons' },
    { id: 'database', label: 'Refreshing the app menu' },
    { id: 'data', label: S.keepData ? 'Keeping your data' : 'Removing your data folder' },
  ];
  runPhases({
    flow: 'uninstall',
    screen: 'uninstallprogress',
    idx: 1,
    rail: ['uninstall', 1],
    title: { kicker: 'Removing', h: 'Removing Broom…', lead: 'Broom removes the files created by Broom Setup, then updates the app menu.' },
    phases,
    run: () => api('setup_uninstall', { keep_data: S.keepData, confirm: true }),
    onFinish: (r) => {
      if (r && r.ok) { showUninstalled(r); return; }
      showError({
        title: 'Broom could not be removed completely',
        body: (r && r.error) || 'One or more files could not be removed.',
        code: failedCode(r),
        rail: ['uninstall', 1],
        actions: [
          { label: 'Close', run: closeWindow },
          { label: 'Try again', kind: 'pri', run: runUninstall, primary: true },
        ],
      });
    },
  });
}

function showUninstalled(r) {
  const removed = r.removed || [];
  setFlow('uninstall', 'uninstalled', 2);
  card.innerHTML = `
    <p class="kicker ok">Removed</p>
    <div class="card-body" style="display:flex;flex-direction:column;justify-content:center">
      <div class="done">
        <div class="done-badge">${IC.check}</div>
        <div>
          <div class="done-t">Broom was removed</div>
          <p class="lead">${removed.length ? removed.length + ' item(s) removed · ' + fmtBytes(r.freed_bytes) + ' freed.' : 'Nothing had to be removed.'}
          ${r.kept_data ? ' Your data stays in <span class="mono">' + esc(r.data_dir) + '</span>. Delete that folder by hand to remove it too.' : ' Your data folder was removed as well.'}</p>
          ${removed.length ? `<ul class="done-list">${removed.slice(0, 12).map((p) => `<li>${IC.check}<span>${esc(p)}</span></li>`).join('')}</ul>` : ''}
        </div>
      </div>
    </div>`;
  card.scrollTop = 0;
  setActs([{ label: 'Close', kind: 'pri', run: closeWindow, primary: true }]);
}

/* ---------------------------------------------------------------- progress runner */

async function runPhases({ flow, screen, title, phases, rail, run, onFinish }) {
  clearLive();
  setFlow(flow, screen, rail ? rail[1] : 0);
  const live = phases.map((p) => ({ id: p.id, label: p.label, status: 'wait', detail: '' }));
  let cur = 0;
  const paint = (mode, pct) => {
    card.innerHTML = `
      <p class="kicker">${esc(title.kicker)}</p>
      <h1 class="h1">${esc(title.h)}</h1>
      <p class="lead">${esc(title.lead)}</p>
      <div class="card-body">
        <div class="phases">${live.map(phaseRow).join('')}</div>
        <div style="margin-top:20px">
          <div class="prog ${mode}"><i style="${pct == null ? '' : 'width:' + pct + '%'}"></i></div>
          <div class="prog-meta"><span>${mode === 'run' ? 'Working…' : mode === 'ok' ? 'Finished' : 'Stopped'}</span><span class="mono">${pct == null ? '' : pct + '%'}</span></div>
        </div>
      </div>`;
  };
  live[0].status = 'run';
  paint('run', null);
  card.scrollTop = 0;
  setActs([{ label: 'Please wait…', disabled: true }]);
  liveTimer = setInterval(() => {
    if (cur < live.length - 1) {
      live[cur].status = 'done';
      cur += 1;
      live[cur].status = 'run';
      paint('run', null);
    }
  }, 340);

  let r;
  try {
    r = await run();
  } catch (e) {
    r = { ok: false, error: errText(e) };
  }
  clearLive();
  const steps = Array.isArray(r && r.steps) ? r.steps : [];
  live.forEach((p) => {
    const got = steps.find((s) => s && s.id === p.id);
    if (!got) { p.status = 'skipped'; return; }
    p.status = got.status === 'ok' ? 'done' : got.status === 'failed' ? 'failed' : got.status === 'skipped' ? 'skipped' : 'done';
    p.detail = got.detail || '';
  });
  const ok = !!(r && r.ok);
  const doneCount = live.filter((p) => p.status === 'done').length;
  const pct = ok ? 100 : Math.round((doneCount / live.length) * 100);
  paint(ok ? 'ok' : 'fail', pct);
  setActs([{ label: ok ? 'Finishing…' : 'Stopped', disabled: true }]);
  await new Promise((res) => setTimeout(res, 420));
  onFinish(r || { ok: false, error: 'No result from the backend.' });
}

/* ---------------------------------------------------------------- keyboard */

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    const s = S.screen;
    if (s === 'welcome') { e.preventDefault(); dismiss(); }
    else if (s === 'options') { e.preventDefault(); showWelcome(); }
    else if (s === 'done' || s === 'updated' || s === 'uninstalled' || s === 'uptodate' || s === 'updateavail' || s === 'uninstall') { e.preventDefault(); closeWindow(); }
  } else if (e.key === 'Enter' && !/INPUT|TEXTAREA|BUTTON/.test((e.target && e.target.tagName) || '')) {
    const p = acts.querySelector('[data-primary="1"]');
    if (p && !p.disabled) { e.preventDefault(); p.click(); }
  }
});

document.addEventListener('DOMContentLoaded', init);
