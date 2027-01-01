/* Broom desktop frontend: shell, helpers and shared state. Views live in views.js, tools.js, live.js and views2.js. */
'use strict';

const invoke = (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) || (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke);
async function api(action, params = {}) {
  if (!invoke) throw new Error('Tauri runtime not available (open the app through Tauri)');
  return invoke('api', { action, params });
}

const $ = (id) => document.getElementById(id);
const view = $('view');
const HIST_MAX = 120;
const state = {
  tab: 'overview',
  sub: {},
  app: null,
  settings: null,
  dry: false,
  gen: 0,
  paletteVersion: 0,
  dashTimer: null,
  monitorTimer: null,
  dashData: null,
  dashExtra: null,
  dashExtraAt: 0,
  hist: { cpu: [], mem: [] },
  charts: [],
  cleanSel: new Set(),
  cleanAnalyze: null,
  tweakSel: new Set(),
  tweakData: null,
  uninstallData: null,
  dupesData: null,
  tool: 'tree',
};

const NAV = [
  ['overview', 'Overview', 'layout-dashboard'],
  ['monitor', 'Monitor', 'activity'],
  ['clean', 'Clean', 'trash-2'],
  ['uninstall', 'Applications', 'package'],
  ['tweaks', 'Tweaks', 'sliders-horizontal'],
  ['doctor', 'Doctor', 'stethoscope'],
  ['freeup', 'Free up', 'hard-drive-download'],
  ['backups', 'Backups', 'archive'],
  ['tools', 'Tools', 'wrench'],
  ['plans', 'Plans', 'list-checks'],
  ['timeline', 'Timeline', 'history'],
  ['rules', 'Rules', 'shield-check'],
  ['schedule', 'Schedule', 'calendar-clock'],
  ['profiles', 'Profiles', 'user-round'],
  ['report', 'Report', 'file-text'],
  ['settings', 'Settings', 'settings-2'],
];

const THEME_KEYS = ['slate', 'midnight', 'nord', 'gruvbox', 'solarized', 'dracula', 'matrix', 'amber', 'sunset', 'mono'];
const PALETTES = {
  slate: { bg: '#0e1018', bg2: '#121521', surface: '#181c2b', surface2: '#1f2437', border: '#2c334c', borderHi: '#3a4058', text: '#c7cde4', bright: '#e6ebfb', dim: '#7e88aa', accent: '#7ea8e8', accent2: '#e0b278', ok: '#96c88c', warn: '#e2b878', bad: '#e8828c' },
  midnight: { bg: '#090b12', bg2: '#0c0f1a', surface: '#12172a', surface2: '#181f38', border: '#222b4a', borderHi: '#303c64', text: '#b6c0de', bright: '#e0e6fa', dim: '#6c769a', accent: '#8fb0ea', accent2: '#d8a86e', ok: '#8fc98f', warn: '#e0b070', bad: '#e07885' },
  nord: { bg: '#2e3440', bg2: '#292e39', surface: '#3b4252', surface2: '#434c5e', border: '#4c566a', borderHi: '#5b677e', text: '#d8dee9', bright: '#eceff4', dim: '#8f9bb0', accent: '#88c0d0', accent2: '#d08770', ok: '#a3be8c', warn: '#ebcb8b', bad: '#bf616a' },
  gruvbox: { bg: '#1d2021', bg2: '#282828', surface: '#32302f', surface2: '#3c3836', border: '#504945', borderHi: '#665c54', text: '#d5c4a1', bright: '#fbf1c7', dim: '#928374', accent: '#83a598', accent2: '#d79921', ok: '#b8bb26', warn: '#fabd2f', bad: '#fb4934' },
  solarized: { bg: '#002b36', bg2: '#073642', surface: '#0a3a46', surface2: '#12444f', border: '#1b5260', borderHi: '#2a6473', text: '#93a1a1', bright: '#eee8d5', dim: '#657b83', accent: '#268bd2', accent2: '#b58900', ok: '#859900', warn: '#b58900', bad: '#dc322f' },
  dracula: { bg: '#21222c', bg2: '#282a36', surface: '#343746', surface2: '#424458', border: '#4d5166', borderHi: '#6272a4', text: '#d8dcf0', bright: '#f8f8f2', dim: '#7d84a3', accent: '#bd93f9', accent2: '#ffb86c', ok: '#50fa7b', warn: '#f1fa8c', bad: '#ff5555' },
  matrix: { bg: '#050a06', bg2: '#07110a', surface: '#0b1a10', surface2: '#10261a', border: '#1c3b28', borderHi: '#2a5a3d', text: '#9fd9b0', bright: '#d8ffe4', dim: '#5c8f6d', accent: '#49e07a', accent2: '#b8e07a', ok: '#49e07a', warn: '#d8e07a', bad: '#e05a5a' },
  amber: { bg: '#120d06', bg2: '#171109', surface: '#1f170c', surface2: '#2a1f11', border: '#3d2c17', borderHi: '#5a4220', text: '#e0b278', bright: '#ffd9a0', dim: '#94703f', accent: '#e0b278', accent2: '#ffcf87', ok: '#c8c878', warn: '#ffc45a', bad: '#e07a5a' },
  sunset: { bg: '#160d14', bg2: '#1d111a', surface: '#281824', surface2: '#34202f', border: '#472c40', borderHi: '#5f3d56', text: '#e0c2d0', bright: '#ffe3ee', dim: '#967385', accent: '#ff8a65', accent2: '#ffb74d', ok: '#a8d08d', warn: '#ffb74d', bad: '#ef5350' },
  mono: { bg: '#0b0b0b', bg2: '#111111', surface: '#191919', surface2: '#242424', border: '#303030', borderHi: '#4a4a4a', text: '#c8c8c8', bright: '#f2f2f2', dim: '#7a7a7a', accent: '#d0d0d0', accent2: '#a0a0a0', ok: '#b0b0b0', warn: '#d0d0d0', bad: '#909090' },
};
function applyPalette(key) {
  const p = PALETTES[key] || PALETTES.slate;
  const r = document.documentElement.style;
  Object.entries(p).forEach(([k, v]) => r.setProperty('--' + k, v));
  document.documentElement.dataset.theme = key;
  state.paletteVersion++;
}

// ---------------------------------------------------------------- tiny DOM helpers
/* Null-safe event binding: never throws when the element is gone. */
function on(target, evt, fn) {
  const el = typeof target === 'string' ? $(target) : target;
  if (!el) return null;
  el[evt] = fn;
  return el;
}
/* True while the render generation is still current (tab not switched, view not re-rendered). */
function alive(gen) { return gen === state.gen; }
function setText(id, text) {
  const el = $(id);
  if (!el || el.textContent === text) return;
  el.textContent = text;
}
/* Only touch innerHTML when the markup really changed, so live updates do not flicker. */
function setHTML(id, html) {
  const el = $(id);
  if (!el || el._html === html) return false;
  el._html = html;
  el.innerHTML = html;
  return true;
}
function setBar(id, pct) {
  const el = $(id);
  if (!el) return;
  const p = Math.max(0, Math.min(100, Number(pct) || 0));
  const i = el.querySelector('i');
  if (i) i.style.width = p + '%';
  el.className = 'bar ' + pctClass(p);
}
function ico(name, cls = '') {
  return `<svg class="ico${cls ? ' ' + cls : ''}" aria-hidden="true" focusable="false"><use href="#ic-${name}"/></svg>`;
}

// ---------------------------------------------------------------- formatting helpers
function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}
function fmtBytes(n) {
  n = Number(n || 0);
  if (!isFinite(n)) return '0 B';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return (i === 0 ? n.toFixed(0) : n.toFixed(n >= 100 ? 0 : 1)) + ' ' + u[i];
}
function bytesKey(k) {
  return /(bytes|size|wasted|mem_|ram_|total|free|available|disk_bytes|before_available|after_available|freed|_mwh)$/i.test(k);
}
function pctClass(v) { return v >= 90 ? 'bad' : v >= 70 ? 'warn' : 'ok'; }
function bar(pct, cls) {
  const p = Math.max(0, Math.min(100, Number(pct || 0)));
  return `<div class="bar ${cls || pctClass(p)}"><i style="width:${p}%"></i></div>`;
}
function badge(text, cls) { return `<span class="tag ${cls || ''}">${esc(text)}</span>`; }
function sevClass(s) {
  s = String(s || '').toLowerCase();
  if (s.includes('critical') || s === 'high' || s === 'aggressive' || s === 'failed' || s === 'bad') return 'bad';
  if (s.includes('warning') || s === 'medium' || s === 'moderate') return 'warn';
  if (s.includes('ok') || s === 'healthy' || s === 'safe' || s === 'applied') return 'ok';
  return 'accent';
}
function fmtUptime(s) {
  s = Number(s || 0);
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  return d > 0 ? `${d}d ${h}h` : h > 0 ? `${h}h ${m}m` : `${m}m`;
}

// ---------------------------------------------------------------- modal / toast / busy
function toast(msg, kind = '') {
  const box = $('toasts');
  if (!box) return;
  const t = document.createElement('div');
  t.className = 'toast ' + kind;
  t.textContent = msg;
  box.appendChild(t);
  setTimeout(() => { t.style.opacity = '0'; t.style.transition = 'opacity .25s'; setTimeout(() => t.remove(), 300); }, kind === 'err' ? 6000 : 3600);
}
function confirmDialog(title, body, okLabel = 'Confirm', danger = true) {
  return new Promise((resolve) => {
    const modal = $('modal'), okBtn = $('modalOk'), cancelBtn = $('modalCancel');
    if (!modal || !okBtn || !cancelBtn) return resolve(false);
    $('modalTitle').textContent = title;
    $('modalBody').textContent = body;
    okBtn.textContent = okLabel;
    okBtn.className = 'btn ' + (danger ? 'btn-danger' : 'btn-primary');
    modal.classList.remove('hidden');
    const done = (v) => {
      modal.classList.add('hidden');
      okBtn.onclick = null; cancelBtn.onclick = null;
      resolve(v);
    };
    okBtn.onclick = () => done(true);
    cancelBtn.onclick = () => done(false);
  });
}
async function busy(btn, fn) {
  if (btn) { btn.disabled = true; btn.dataset.label = btn.textContent; btn.innerHTML = '<span class="spinner"></span>'; }
  try { return await fn(); }
  catch (e) { toast(String(e && e.message ? e.message : e), 'err'); return undefined; }
  finally { if (btn && btn.isConnected) { btn.disabled = false; btn.textContent = btn.dataset.label || 'Done'; } }
}

// ---------------------------------------------------------------- skeleton loaders
function skelRows(n = 6) {
  const widths = ['', ' short', ' mid', ' narrow'];
  let out = '<div class="skel"><div class="sk-table">';
  for (let i = 0; i < n; i++) out += `<div class="sk sk-row${widths[i % widths.length]}"></div>`;
  return out + '</div></div>';
}
function skeleton(kind, note = 'Loading…') {
  const head = `<div class="skel-note"><span class="spinner"></span>${esc(note)}</div>`;
  const grid = (n, tall) => `<div class="sk-grid">${Array.from({ length: n }).map(() => `<div class="sk sk-card${tall ? ' tall' : ''}"></div>`).join('')}</div>`;
  const rows = (n) => `<div class="sk-table">${Array.from({ length: n }).map((_, i) => `<div class="sk sk-row${['', ' short', ' mid', ' narrow'][i % 4]}"></div>`).join('')}</div>`;
  if (kind === 'dashboard') {
    return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk-grid two"><div class="sk sk-chart"></div><div class="sk sk-chart"></div></div>${grid(4)}${rows(5)}</div>`;
  }
  if (kind === 'monitor') {
    return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk-grid two"><div class="sk sk-chart big"></div><div class="sk sk-chart big"></div></div>${grid(4)}${rows(7)}</div>`;
  }
  if (kind === 'cards') {
    return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk-grid two">${Array.from({ length: 4 }).map(() => '<div class="sk sk-card tall"></div>').join('')}</div></div>`;
  }
  if (kind === 'form') {
    return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk-grid two"><div class="sk sk-card tall"></div><div class="sk sk-card tall"></div></div>${rows(3)}</div>`;
  }
  if (kind === 'tools') {
    return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk-tools"><div class="sk-tool-nav">${Array.from({ length: 12 }).map(() => '<div class="sk"></div>').join('')}</div><div class="skel"><div class="sk sk-title"></div><div class="sk sk-toolbar"></div>${rows(6)}</div></div></div>`;
  }
  return `<div class="skel">${head}<div class="sk sk-title"></div><div class="sk sk-sub"></div><div class="sk sk-toolbar"></div>${rows(8)}</div>`;
}
function loading(kind = 'table', note = 'Loading…') {
  view.innerHTML = skeleton(kind, note);
}
function errBox(e) {
  view.innerHTML = `<div class="err-card">${ico('triangle-alert')}<div><div class="item-title">Could not load</div><div class="item-detail">${esc(e)}</div><div class="toolbar" style="margin:10px 0 0"><button class="btn btn-sm" id="errRetry">Try again</button></div></div></div>`;
  on('errRetry', 'onclick', () => renderTab());
}
function paneError(pane, e) {
  if (!pane || !pane.isConnected) return;
  pane.innerHTML = `<div class="err-card">${ico('triangle-alert')}<div><div class="item-title">Could not load</div><div class="item-detail">${esc(e)}</div></div></div>`;
}

// ---------------------------------------------------------------- generic data renderer
function kv(obj) {
  const rows = Object.entries(obj || {}).map(([k, v]) => `<dt>${esc(k)}</dt><dd>${typeof v === 'object' && v !== null ? generic(v) : esc(fmtScalar(k, v))}</dd>`).join('');
  return `<dl class="kv">${rows}</dl>`;
}
function fmtScalar(k, v) {
  if (v === null || v === undefined) return '—';
  if (typeof v === 'boolean') return v ? 'yes' : 'no';
  if (typeof v === 'number' && bytesKey(k)) return fmtBytes(v);
  if (typeof v === 'object') return JSON.stringify(v);
  return String(v);
}
function isObjArray(a) { return Array.isArray(a) && a.length > 0 && a.every((x) => x && typeof x === 'object' && !Array.isArray(x)); }
function generic(data, depth = 0) {
  if (data === null || data === undefined) return '<span class="dim">none</span>';
  if (typeof data !== 'object') return esc(String(data));
  if (Array.isArray(data)) {
    if (data.length === 0) return '<span class="dim">none</span>';
    if (isObjArray(data)) {
      const keys = [];
      data.forEach((o) => Object.keys(o).forEach((k) => { if (!keys.includes(k) && keys.length < 9) keys.push(k); }));
      const rows = data.slice(0, 300).map((o) => '<tr>' + keys.map((k) => {
        const v = o[k];
        if (v && typeof v === 'object') return `<td class="mono">${esc(JSON.stringify(v).slice(0, 120))}</td>`;
        const cls = typeof v === 'number' ? ' class="num"' : '';
        return `<td${cls}>${esc(fmtScalar(k, v))}</td>`;
      }).join('') + '</tr>').join('');
      const more = data.length > 300 ? `<div class="empty">… ${data.length - 300} more rows</div>` : '';
      return `<div class="table-wrap"><table><thead><tr>${keys.map((k) => `<th>${esc(k.replace(/_/g, ' '))}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table></div>${more}`;
    }
    return '<div class="stack">' + data.map((x) => `<div class="item">${generic(x, depth + 1)}</div>`).join('') + '</div>';
  }
  if (depth > 0 && Object.values(data).every((v) => v === null || typeof v !== 'object')) return kv(data);
  let html = '<dl class="kv">';
  for (const [k, v] of Object.entries(data)) {
    if (v && typeof v === 'object') html += `<dt>${esc(k.replace(/_/g, ' '))}</dt><dd>${generic(v, depth + 1)}</dd>`;
    else html += `<dt>${esc(k.replace(/_/g, ' '))}</dt><dd>${esc(fmtScalar(k, v))}</dd>`;
  }
  return html + '</dl>';
}

// ---------------------------------------------------------------- responsive tables
/* Copy header texts onto every body cell as data-label, so CSS can stack rows as cards on narrow views. */
function labelTables(root) {
  if (!root) return;
  root.querySelectorAll('table').forEach((t) => {
    const ths = Array.from(t.querySelectorAll('thead th'));
    if (!ths.length) return;
    const labels = ths.map((th) => th.textContent.trim());
    t.querySelectorAll('tbody tr').forEach((tr) => {
      const cells = Array.from(tr.children);
      if (cells.length === 1 && cells[0].colSpan > 1) return;
      cells.forEach((td, i) => {
        const label = labels[i] || '';
        if (td.dataset.label !== label) td.dataset.label = label;
      });
    });
  });
}
let tableLabelQueued = false;
const tableObserver = new MutationObserver(() => {
  if (tableLabelQueued) return;
  tableLabelQueued = true;
  queueMicrotask(() => { tableLabelQueued = false; labelTables(view); });
});
tableObserver.observe(view, { childList: true, subtree: true });

// ---------------------------------------------------------------- live sample history
function recordSample(m) {
  m = m || {};
  const t = Date.now();
  const cpu = Math.max(0, Math.min(100, Number(m.cpu_percent || 0)));
  const memPct = m.mem_total ? Math.max(0, Math.min(100, (m.mem_used / m.mem_total) * 100)) : 0;
  state.hist.cpu.push({ t, v: cpu });
  state.hist.mem.push({ t, v: memPct });
  while (state.hist.cpu.length > HIST_MAX) state.hist.cpu.shift();
  while (state.hist.mem.length > HIST_MAX) state.hist.mem.shift();
}
function seriesStats(arr) {
  if (!arr || !arr.length) return { min: 0, avg: 0, max: 0, last: 0 };
  let min = Infinity, max = -Infinity, sum = 0;
  for (const s of arr) { if (s.v < min) min = s.v; if (s.v > max) max = s.v; sum += s.v; }
  return { min, avg: sum / arr.length, max, last: arr[arr.length - 1].v };
}
function chartFootHTML(stats, colorVar) {
  return `<span><i style="background:var(${colorVar})"></i>now <b>${stats.last.toFixed(1)}%</b></span><span>min <b>${stats.min.toFixed(1)}%</b></span><span>avg <b>${stats.avg.toFixed(1)}%</b></span><span>peak <b>${stats.max.toFixed(1)}%</b></span>`;
}
function destroyCharts() {
  state.charts.forEach((c) => { try { c.destroy(); } catch (_) {} });
  state.charts = [];
}

// ---------------------------------------------------------------- shell
function renderNav() {
  const nav = $('nav');
  if (!nav) return;
  nav.innerHTML = NAV.map(([id, label, icon]) =>
    `<button type="button" data-tab="${id}" class="${state.tab === id ? 'active' : ''}" title="${esc(label)}"${state.tab === id ? ' aria-current="page"' : ''}>${ico(icon)}<span class="label">${esc(label)}</span></button>`
  ).join('');
  nav.querySelectorAll('button').forEach((b) => b.addEventListener('click', () => setTab(b.dataset.tab)));
}
function stopTimers() {
  if (state.dashTimer) { clearTimeout(state.dashTimer); state.dashTimer = null; }
  if (state.monitorTimer) { clearTimeout(state.monitorTimer); state.monitorTimer = null; }
  destroyCharts();
}
function setTab(tab, sub) {
  stopTimers();
  state.gen++;
  state.tab = tab;
  if (sub !== undefined) state.sub[tab] = sub;
  const item = NAV.find((n) => n[0] === tab) || ['', 'Overview'];
  setText('crumb', item[1]);
  renderNav();
  renderTab(state.gen);
  if (state.app) api('ui_remember', { tab }).catch(() => {});
}
const TAB_SKELETON = {
  overview: ['dashboard', 'Reading system state…'],
  monitor: ['monitor', 'Sampling…'],
  clean: ['table', 'Reading clean catalogue…'],
  uninstall: ['table', 'Reading installed software…'],
  tweaks: ['table', 'Loading tweaks…'],
  doctor: ['dashboard', 'Running doctor scan…'],
  freeup: ['cards', 'Measuring junk and memory…'],
  backups: ['table', 'Loading backups…'],
  tools: ['tools', 'Loading tool…'],
  plans: ['cards', 'Loading plans…'],
  timeline: ['table', 'Loading activity…'],
  rules: ['form', 'Loading rules…'],
  schedule: ['cards', 'Reading schedule…'],
  profiles: ['cards', 'Loading profiles…'],
  report: ['form', 'Preparing report…'],
  settings: ['form', 'Loading settings…'],
};
async function renderTab(gen = state.gen) {
  if (gen !== state.gen) gen = state.gen;
  const map = {
    overview: viewOverview, monitor: viewMonitor, clean: viewClean, uninstall: viewUninstall, tweaks: viewTweaks, doctor: viewDoctor,
    freeup: viewFreeUp, backups: viewBackups, tools: viewTools, plans: viewPlans, timeline: viewTimeline, rules: viewRules,
    schedule: viewSchedule, profiles: viewProfiles, report: viewReport, settings: viewSettings,
  };
  const fn = map[state.tab] || viewOverview;
  const [kind, note] = TAB_SKELETON[state.tab] || ['table', 'Loading…'];
  loading(kind, note);
  try { await fn(gen); } catch (e) { if (alive(gen)) errBox(String(e && e.message ? e.message : e)); }
}

// ---------------------------------------------------------------- custom titlebar (Windows)
function setupTitlebar(enabled) {
  if (!enabled) return;
  document.body.classList.add('has-titlebar');
  const tb = $('titlebar');
  const win = window.__TAURI__ && window.__TAURI__.window && window.__TAURI__.window.getCurrentWindow ? window.__TAURI__.window.getCurrentWindow() : null;
  if (!tb || !win) return;
  const syncMax = () => { win.isMaximized().then((m) => tb.classList.toggle('maximized', !!m)).catch(() => {}); };
  on('tbMin', 'onclick', () => win.minimize().catch(() => {}));
  on('tbMax', 'onclick', () => win.toggleMaximize().then(syncMax).catch(() => {}));
  on('tbClose', 'onclick', () => win.close().catch(() => {}));
  on(tb, 'dblclick', (ev) => { if (ev.target === tb) win.toggleMaximize().then(syncMax).catch(() => {}); });
  window.addEventListener('resize', syncMax);
  syncMax();
}

// ---------------------------------------------------------------- init
async function init() {
  const boot = $('boot');
  if (boot) boot.classList.remove('hidden');
  try {
    state.app = await api('state');
    state.settings = state.app.settings || {};
    if (state.settings.desktop_tool && typeof TOOLS !== 'undefined' && TOOLS.some((t) => t[0] === state.settings.desktop_tool)) state.tool = state.settings.desktop_tool;
    setupTitlebar(!!state.app.custom_titlebar);
    state.dry = !!state.app.dry_run;
    applyPalette(state.settings.theme || 'slate');
    setText('brandSub', 'v' + state.app.version);
    const bs = $('brandSub');
    if (bs) bs.classList.add('mono');
    setText('osTag', (state.app.os || '') + ' · ' + (state.app.arch || ''));
    setText('verTag', 'v' + state.app.version);
    setText('adminLine', state.app.admin ? 'Running as administrator' : 'Standard user rights (some items need admin)');
    updateDryUI();
    renderNav();
    on('dryToggle', 'onclick', async () => {
      state.dry = !state.dry;
      try { const r = await api('set_dry_run', { on: state.dry }); state.dry = !!r.dry_run; } catch (e) { toast(String(e), 'err'); }
      updateDryUI();
      toast(state.dry ? 'Dry run ON: actions only report what they would do' : 'Dry run OFF: actions change the system', state.dry ? '' : 'err');
    });
    on('openData', 'onclick', () => api('open_data_dir'));
    on('refreshBtn', 'onclick', () => { state.dashData = null; state.dashExtra = null; state.dashExtraAt = 0; renderTab(); });
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && $('modal') && !$('modal').classList.contains('hidden')) { const c = $('modalCancel'); if (c) c.click(); }
      if (e.key === 'F2' && !/INPUT|TEXTAREA|SELECT/.test((e.target && e.target.tagName) || '')) { e.preventDefault(); const d = $('dryToggle'); if (d) d.click(); }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') { e.preventDefault(); renderTab(); }
    });
    if (boot) boot.classList.add('hidden');
    const savedTab = state.settings.desktop_tab;
    setTab(NAV.some((n) => n[0] === savedTab) ? savedTab : 'overview');
  } catch (e) {
    if (boot) boot.classList.add('hidden');
    view.innerHTML = `<div class="card sev-high"><div class="item-title">Broom could not start</div><div class="item-detail">${esc(String(e && e.message ? e.message : e))}</div><div class="hint" style="margin-top:8px">Start the desktop app through Tauri (dev: cargo run in app/src-tauri). Opening index.html directly in a browser has no backend.</div></div>`;
  }
}
function updateDryUI() {
  const t = $('dryToggle');
  if (t) t.classList.toggle('on', state.dry);
  setText('dryState', state.dry ? 'ON' : 'off');
  const s = $('dryState');
  if (s) s.className = 'tag ' + (state.dry ? 'warn' : '');
}
document.addEventListener('DOMContentLoaded', () => {
  labelTables(view);
  init();
});
