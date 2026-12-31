/* Broom desktop frontend: one page, every module of the CLI/TUI. */
'use strict';

const invoke = (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) || (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke);
async function api(action, params = {}) {
  if (!invoke) throw new Error('Tauri runtime not available (open the app through Tauri)');
  return invoke('api', { action, params });
}

const $ = (id) => document.getElementById(id);
const view = $('view');
const state = {
  tab: 'overview',
  sub: {},
  app: null,
  settings: null,
  dry: false,
  dashTimer: null,
  dashHistory: { cpu: [], mem: [] },
  dashExtra: null,
  dashExtraAt: 0,
  monitorTimer: null,
  cleanSel: new Set(),
  cleanAnalyze: null,
  tweakSel: new Set(),
  tweakData: null,
  uninstallData: null,
  uninstallSel: null,
  dupesData: null,
  tool: 'tree',
};

const NAV = [
  ['overview', 'Overview', '◈'],
  ['monitor', 'Monitor', '⌁'],
  ['clean', 'Clean', '⌫'],
  ['uninstall', 'Applications', '▣'],
  ['tweaks', 'Tweaks', '⚙'],
  ['doctor', 'Doctor', '✚'],
  ['freeup', 'Free up', '⏏'],
  ['backups', 'Backups', '⧉'],
  ['tools', 'Tools', '⚒'],
  ['plans', 'Plans', '☰'],
  ['timeline', 'Timeline', '⌛'],
  ['rules', 'Rules', '⊘'],
  ['schedule', 'Schedule', '◷'],
  ['profiles', 'Profiles', '❖'],
  ['report', 'Report', '⎙'],
  ['settings', 'Settings', '✦'],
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
  if (s.includes('critical') || s === 'high' || s === 'aggressive' || s === 'failed' || s === 'removed' === false && s === 'bad') return 'bad';
  if (s.includes('warning') || s === 'medium' || s === 'moderate') return 'warn';
  if (s.includes('ok') || s === 'healthy' || s === 'safe' || s === 'info' === false && s === 'applied') return 'ok';
  return 'accent';
}
function toast(msg, kind = '') {
  const t = document.createElement('div');
  t.className = 'toast ' + kind;
  t.textContent = msg;
  $('toasts').appendChild(t);
  setTimeout(() => { t.style.opacity = '0'; t.style.transition = 'opacity .25s'; setTimeout(() => t.remove(), 300); }, kind === 'err' ? 6000 : 3600);
}
function confirmDialog(title, body, okLabel = 'Confirm', danger = true) {
  return new Promise((resolve) => {
    $('modalTitle').textContent = title;
    $('modalBody').textContent = body;
    $('modalOk').textContent = okLabel;
    $('modalOk').className = 'btn ' + (danger ? 'btn-danger' : 'btn-primary');
    $('modal').classList.remove('hidden');
    const done = (v) => {
      $('modal').classList.add('hidden');
      $('modalOk').onclick = null; $('modalCancel').onclick = null;
      resolve(v);
    };
    $('modalOk').onclick = () => done(true);
    $('modalCancel').onclick = () => done(false);
  });
}
async function busy(btn, fn) {
  if (btn) { btn.disabled = true; btn.dataset.label = btn.textContent; btn.innerHTML = '<span class="spinner"></span>'; }
  try { return await fn(); }
  catch (e) { toast(String(e && e.message ? e.message : e), 'err'); return undefined; }
  finally { if (btn) { btn.disabled = false; btn.textContent = btn.dataset.label || 'Done'; } }
}
function loading(msg = 'Loading…') { view.innerHTML = `<div class="skeleton"><span class="spinner"></span>${esc(msg)}</div>`; }
function errBox(e) { view.innerHTML = `<div class="card sev-high"><div class="item-title">Could not load</div><div class="item-detail">${esc(e)}</div></div>`; }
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
      return `<div class="table-wrap"><table><thead><tr>${keys.map((k) => `<th>${esc(k.replace(/_/g, ' '))}</th>`).join('')}</tr></thead><tbody>${rows}</tbody></table>${more}</div>`;
    }
    return '<div class="stack">' + data.map((x) => `<div class="item">${generic(x, depth + 1)}</div>`).join('') + '</div>';
  }
  if (depth > 0 && Object.values(data).every((v) => v === null || typeof v !== 'object')) return kv(data);
  let html = '<dl class="kv">';
  for (const [k, v] of Object.entries(data)) {
    if (v && typeof v === 'object') {
      html += `<dt>${esc(k.replace(/_/g, ' '))}</dt><dd>${generic(v, depth + 1)}</dd>`;
    } else {
      html += `<dt>${esc(k.replace(/_/g, ' '))}</dt><dd>${esc(fmtScalar(k, v))}</dd>`;
    }
  }
  return html + '</dl>';
}

// ---------------------------------------------------------------- shell
function renderNav() {
  $('nav').innerHTML = NAV.map(([id, label, ico], i) =>
    `<button type="button" data-tab="${id}" class="${state.tab === id ? 'active' : ''}" title="${esc(label)}"><span class="ico">${ico}</span><span class="label">${esc(label)}</span><span class="num">${String(i + 1).padStart(2, '0')}</span></button>`
  ).join('');
  $('nav').querySelectorAll('button').forEach((b) => b.addEventListener('click', () => setTab(b.dataset.tab)));
}
function stopTimers() {
  if (state.dashTimer) { clearTimeout(state.dashTimer); state.dashTimer = null; }
  if (state.monitorTimer) { clearTimeout(state.monitorTimer); state.monitorTimer = null; }
}
function setTab(tab, sub) {
  stopTimers();
  state.tab = tab;
  if (sub !== undefined) state.sub[tab] = sub;
  const item = NAV.find((n) => n[0] === tab) || ['', 'Overview'];
  $('crumb').textContent = item[1];
  renderNav();
  renderTab();
}
async function renderTab() {
  const map = {
    overview: viewOverview, monitor: viewMonitor, clean: viewClean, uninstall: viewUninstall, tweaks: viewTweaks, doctor: viewDoctor,
    freeup: viewFreeUp, backups: viewBackups, tools: viewTools, plans: viewPlans, timeline: viewTimeline, rules: viewRules,
    schedule: viewSchedule, profiles: viewProfiles, report: viewReport, settings: viewSettings,
  };
  const fn = map[state.tab] || viewOverview;
  loading();
  try { await fn(); } catch (e) { errBox(String(e && e.message ? e.message : e)); }
}

// ---------------------------------------------------------------- overview dashboard
async function fetchDashboard() {
  return api('dashboard');
}
async function loadDashExtra(silent) {
  try {
    state.dashExtra = await api('dashboard_extra');
    state.dashExtraAt = Date.now();
    if (state.tab === 'overview') drawDash();
  } catch (e) { if (!silent) toast(String(e), 'err'); }
}
function drawDash() {
  const d = Object.assign({}, state.dashData || {}, state.dashExtra || {});
  const extraReady = !!state.dashExtra;
  if (!state.dashData) return;
  const m = d.monitor || {};
  const hw = d.hardware || {};
  const cpu = Math.round(Number(m.cpu_percent || 0) * 10) / 10;
  const memPct = m.mem_total ? (m.mem_used / m.mem_total) * 100 : 0;
  state.dashHistory.cpu.push(cpu);
  state.dashHistory.mem.push(memPct);
  if (state.dashHistory.cpu.length > 60) { state.dashHistory.cpu.shift(); state.dashHistory.mem.shift(); }
  const bat = d.battery_live && d.battery_live.percent != null ? d.battery_live : null;
  const batHealth = hw.battery && hw.battery.design_mwh ? Math.min(100, (hw.battery.full_mwh / hw.battery.design_mwh) * 100) : null;
  const up = Number(m.mem_total || 0);
  const disks = m.disks || [];
  const top = (m.top || []).slice(0, 8);
  const sec = d.security || {};
  const secRows = sec.rows || [];
  view.innerHTML = `
    <div class="spread"><div><h2>Dashboard</h2><p class="sub">Live system state — CPU, RAM, battery, disks and network. Read-only, refreshed every 2 seconds.</p></div>
      <div class="row"><button class="btn btn-ghost" id="dashScanDoc">Doctor scan</button><button class="btn" id="dashRefresh">Refresh now</button></div></div>
    <div class="grid cols-4">
      <div class="stat"><div class="label">CPU</div><div class="value">${cpu.toFixed(1)}%</div><div class="note">${esc(hw.cpu || 'CPU')}${hw.cores ? ' · ' + esc(hw.cores) + ' cores' : ''}</div>${bar(cpu)}</div>
      <div class="stat"><div class="label">Memory</div><div class="value">${fmtBytes(m.mem_used)}</div><div class="note">of ${fmtBytes(m.mem_total)} · ${fmtBytes(m.mem_available)} free</div>${bar(memPct)}</div>
      <div class="stat"><div class="label">Battery</div><div class="value">${bat ? bat.percent + '%' : (extraReady ? (batHealth != null ? '—' : 'n/a') : '…')}</div><div class="note">${bat ? esc(bat.status) : (extraReady ? (hw.is_laptop ? 'desktop / no live level' : 'AC powered') : 'reading battery…')}${batHealth != null ? ' · health ' + batHealth.toFixed(0) + '%' : ''}</div>${bat ? bar(bat.percent, bat.percent < 20 ? 'bad' : bat.percent < 40 ? 'warn' : 'ok') : ''}</div>
      <div class="stat"><div class="label">Uptime</div><div class="value">${extraReady ? fmtUptime(hw.uptime_secs) : '…'}</div><div class="note">${extraReady ? esc(hw.is_laptop ? 'Laptop' : 'Desktop') + ' · ' + esc(hw.manufacturer || '') + ' ' + esc(hw.model || '') : 'reading system details…'}</div></div>
    </div>
    <h3>Live trends</h3>
    <div class="grid cols-2">
      <div class="card"><h5>CPU load (last 60 samples)</h5>${spark(state.dashHistory.cpu, '#7ea8e8', 100)}<div class="chart-legend"><span><i style="background:var(--accent)"></i>CPU %</span><span>now ${cpu.toFixed(1)}%</span></div></div>
      <div class="card"><h5>Memory use (last 60 samples)</h5>${spark(state.dashHistory.mem, '#e0b278', 100)}<div class="chart-legend"><span><i style="background:var(--accent2)"></i>RAM %</span><span>now ${memPct.toFixed(1)}%</span></div></div>
    </div>
    <h3>Disks</h3>
    <div class="table-wrap"><table><thead><tr><th>Mount</th><th>Used</th><th>Free</th><th>Total</th><th style="width:180px">Use</th></tr></thead><tbody>
      ${disks.length ? disks.map((dk) => { const p = dk.total ? (dk.used / dk.total) * 100 : 0; return `<tr><td class="mono">${esc(dk.mount)}</td><td class="num">${fmtBytes(dk.used)}</td><td class="num">${fmtBytes(dk.free)}</td><td class="num">${fmtBytes(dk.total)}</td><td>${bar(p)}<span class="hint">${p.toFixed(0)}%</span></td></tr>`; }).join('') : '<tr><td colspan="5" class="empty">No disks reported</td></tr>'}
    </tbody></table></div>
    <div class="grid cols-2" style="margin-top:16px">
      <div class="card"><h5>Top processes by memory</h5>
        ${top.length ? `<table><thead><tr><th>Process</th><th class="num">PID</th><th class="num">RAM</th></tr></thead><tbody>${top.map((p) => `<tr><td>${esc(p.name)}</td><td class="num">${esc(p.pid)}</td><td class="num">${fmtBytes(p.bytes)}</td></tr>`).join('')}</tbody></table>` : '<div class="empty">No process data</div>'}
      </div>
      <div class="card"><h5>Network &amp; SMART</h5>
        <div class="mono" style="font-size:12px">${(m.net || []).map((l) => `<div>${esc(l)}</div>`).join('') || '<span class="dim">no network samples yet</span>'}</div>
        <div class="mono" style="font-size:12px;margin-top:8px">${(m.smart || []).map((l) => `<div>${esc(l)}</div>`).join('')}</div>
      </div>
    </div>
    <h3>System &amp; security</h3>
    <div class="grid cols-2">
      <div class="card"><h5>Hardware</h5>${extraReady ? '' : '<div class="dim" style="margin-bottom:8px">Reading hardware details…</div>'}<dl class="kv">
        <dt>OS</dt><dd>${esc(hw.os || d.os || '')}</dd>
        <dt>Architecture</dt><dd>${esc(hw.arch || d.arch || '')}</dd>
        <dt>CPU</dt><dd>${esc(hw.cpu || '')}</dd>
        <dt>RAM</dt><dd>${fmtBytes(hw.ram_total || 0)}${hw.ram_speed ? ` · rated ${hw.ram_speed[0]} MHz / running ${hw.ram_speed[1]} MHz` : ''}</dd>
        <dt>GPU</dt><dd>${esc((hw.gpus || []).join(', ') || 'unknown')}</dd>
        <dt>Firmware</dt><dd>${esc(hw.firmware || 'unknown')}</dd>
        <dt>Battery</dt><dd>${hw.battery ? `${(hw.battery.full_mwh / 1000).toFixed(1)} Wh of ${(hw.battery.design_mwh / 1000).toFixed(1)} Wh design` : 'none'}${batHealth != null ? ` · health ${batHealth.toFixed(0)}%` : ''}</dd>
      </dl></div>
      <div class="card"><h5>Security status ${badge(sec.source || 'system', 'accent')}</h5>
        ${secRows.length ? `<table><thead><tr><th>Check</th><th>Status</th><th>Detail</th></tr></thead><tbody>${secRows.map((r) => `<tr><td>${esc(r.label || r.name || '')}</td><td>${badge(r.state || r.status || (r.ok ? 'ok' : 'unknown'), r.ok === true ? 'ok' : r.ok === false ? 'bad' : '')}</td><td>${esc(r.detail || '')}</td></tr>`).join('')}</tbody></table>` : `<div class="dim">${extraReady ? esc(JSON.stringify(sec).slice(0, 400) || 'no security data') : 'Reading security status…'}</div>`}
      </div>
    </div>`;
  $('dashRefresh').onclick = () => refreshDash();
  $('dashScanDoc').onclick = () => setTab('doctor');
}
function fmtUptime(s) {
  s = Number(s || 0);
  const d = Math.floor(s / 86400), h = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  return d > 0 ? `${d}d ${h}h` : h > 0 ? `${h}h ${m}m` : `${m}m`;
}
function spark(vals, color, max) {
  const w = 300, h = 64, n = Math.max(vals.length, 2);
  const mx = max || Math.max(10, ...vals);
  const pts = vals.map((v, i) => `${(i / (n - 1)) * w},${h - 4 - (v / mx) * (h - 10)}`).join(' ');
  return `<svg class="spark" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none"><polyline fill="none" stroke="${color}" stroke-width="2" points="${pts}" vector-effect="non-scaling-stroke"/></svg>`;
}
async function refreshDash(silent) {
  try {
    state.dashData = await fetchDashboard();
    if (state.tab === 'overview') drawDash();
    else if (!silent) toast('Dashboard refreshed', 'ok');
    if (!state.dashExtra || Date.now() - (state.dashExtraAt || 0) > 15000) loadDashExtra(true);
  } catch (e) { if (!silent) toast(String(e), 'err'); }
}
async function viewOverview() {
  if (state.dashTimer) { clearTimeout(state.dashTimer); state.dashTimer = null; }
  if (!state.dashData) { loading('Reading system state…'); state.dashData = await fetchDashboard(); }
  drawDash();
  if (!state.dashExtra) loadDashExtra(true);
  const tick = async () => {
    if (state.tab !== 'overview') { state.dashTimer = null; return; }
    await refreshDash(true);
    if (state.tab === 'overview') state.dashTimer = setTimeout(tick, 2000);
  };
  state.dashTimer = setTimeout(tick, 2000);
}

// ---------------------------------------------------------------- monitor
async function viewMonitor() {
  const render = (d) => {
    const m = d.monitor || {};
    const cpu = Number(m.cpu_percent || 0);
    const memPct = m.mem_total ? (m.mem_used / m.mem_total) * 100 : 0;
    const hw = d.hardware || {};
    view.innerHTML = `
      <div class="spread"><div><h2>Live Monitor</h2><p class="sub">Same read-only snapshot as <span class="mono">broom monitor --once</span>, sampled live.</p></div></div>
      <div class="grid cols-4">
        <div class="stat"><div class="label">CPU</div><div class="value">${cpu.toFixed(1)}%</div>${bar(cpu)}</div>
        <div class="stat"><div class="label">RAM used</div><div class="value">${fmtBytes(m.mem_used)}</div><div class="note">of ${fmtBytes(m.mem_total)}</div>${bar(memPct)}</div>
        <div class="stat"><div class="label">RAM available</div><div class="value">${fmtBytes(m.mem_available)}</div></div>
        <div class="stat"><div class="label">Battery</div><div class="value">${d.battery_live && d.battery_live.percent != null ? d.battery_live.percent + '%' : 'n/a'}</div><div class="note">${esc((d.battery_live && d.battery_live.status) || '')}</div></div>
      </div>
      <div class="grid cols-2" style="margin-top:14px">
        <div class="card"><h5>CPU % history</h5>${spark(state.dashHistory.cpu, '#7ea8e8', 100)}</div>
        <div class="card"><h5>RAM % history</h5>${spark(state.dashHistory.mem, '#e0b278', 100)}</div>
      </div>
      <h3>Processes (top memory)</h3>
      ${generic(m.top || [])}
      <h3>Disks</h3>
      ${generic(m.disks || [])}
      <h3>Network</h3>
      <div class="item mono">${(m.net || []).map(esc).join('<br>') || '<span class="dim">no data</span>'}</div>
      <h3>SMART / disk health</h3>
      <div class="item mono">${(m.smart || []).map(esc).join('<br>') || '<span class="dim">no data</span>'}</div>`;
  };
  loading('Sampling…');
  if (state.monitorTimer) { clearTimeout(state.monitorTimer); state.monitorTimer = null; }
  render(Object.assign({}, await fetchDashboard(), state.dashExtra || {}));
  if (!state.dashExtra) loadDashExtra(true);
  const tick = async () => {
    if (state.tab !== 'monitor') { state.monitorTimer = null; return; }
    try {
      const d = await fetchDashboard();
      state.dashHistory.cpu.push(Number((d.monitor || {}).cpu_percent || 0));
      state.dashHistory.mem.push((d.monitor || {}).mem_total ? ((d.monitor || {}).mem_used / (d.monitor || {}).mem_total) * 100 : 0);
      if (state.dashHistory.cpu.length > 60) { state.dashHistory.cpu.shift(); state.dashHistory.mem.shift(); }
      if (state.tab === 'monitor') render(Object.assign({}, d, state.dashExtra || {}));
    } catch (_) { /* next tick retries */ }
    if (state.tab === 'monitor') state.monitorTimer = setTimeout(tick, 1500);
  };
  state.monitorTimer = setTimeout(tick, 1500);
}

// ---------------------------------------------------------------- clean
async function viewClean() {
  const tier = state.sub.clean || 2;
  const catalog = await api('clean_catalog');
  view.innerHTML = `
    <h2>Clean</h2>
    <p class="sub">Junk cleaner with the same catalog as the TUI. Analyze first (read-only), then clean the selected items. Rules in <span class="mono">rules.json</span> protect paths before anything is touched.</p>
    <div class="toolbar">
      <span class="dim">Preset</span>
      <div class="seg" id="cleanTier"><button data-t="1" class="${tier === 1 ? 'active' : ''}">Quick</button><button data-t="2" class="${tier === 2 ? 'active' : ''}">Deep</button><button data-t="3" class="${tier === 3 ? 'active' : ''}">Nuclear</button><button data-t="0" class="${tier === 0 ? 'active' : ''}">All</button></div>
      <button class="btn btn-primary" id="cleanAnalyzeBtn">Analyze</button>
      <button class="btn btn-danger" id="cleanRunBtn">Clean selected</button>
    </div>
    <div id="cleanSummary" class="stat" style="margin-bottom:12px"><div class="label">Selection</div><div class="value" id="cleanSelCount">0 items</div></div>
    <div class="toolbar"><input id="cleanSearch" class="input search" placeholder="Filter items…"></div>
    <div class="table-wrap"><table><thead><tr><th style="width:34px"></th><th>Name</th><th>Category</th><th>Tier</th><th>Risk</th><th class="num">Size</th><th>Note</th></tr></thead><tbody id="cleanBody"></tbody></table></div>
    <div id="cleanResult" style="margin-top:16px"></div>`;
  const items = catalog;
  const filtered = () => items.filter((i) => !tier || i.tier <= tier);
  const resultFor = (id) => { const r = state.cleanAnalyze && state.cleanAnalyze.items.find((x) => x.id === id); return r; };
  const draw = () => {
    const q = ($('cleanSearch').value || '').toLowerCase();
    const list = filtered().filter((i) => !q || i.name.toLowerCase().includes(q) || i.category.toLowerCase().includes(q));
    $('cleanBody').innerHTML = list.map((i) => {
      const r = resultFor(i.id);
      return `<tr>
        <td><input type="checkbox" class="check clean-chk" data-id="${esc(i.id)}" ${state.cleanSel.has(i.id) ? 'checked' : ''}></td>
        <td><div class="item-title">${esc(i.name)}</div><div class="hint">${esc(i.desc)}</div></td>
        <td>${esc(i.category)}</td><td>${badge('T' + i.tier, i.tier === 1 ? 'ok' : i.tier === 2 ? 'warn' : 'bad')}</td>
        <td>${badge(i.risk_label || i.risk, i.risk === 'Safe' ? 'ok' : i.risk === 'Moderate' ? 'warn' : 'bad')}</td>
        <td class="num">${r ? fmtBytes(r.bytes) : '—'}</td><td class="hint">${esc(r && r.note ? r.note : (i.slow ? 'slow' : ''))}</td>
      </tr>`;
    }).join('') || '<tr><td colspan="7" class="empty">No items</td></tr>';
    $('cleanSelCount').textContent = `${state.cleanSel.size} selected · ${filtered().length} items shown · analyzed ${state.cleanAnalyze ? filtered().length : 0}`;
    view.querySelectorAll('.clean-chk').forEach((c) => c.onchange = () => { if (c.checked) state.cleanSel.add(c.dataset.id); else state.cleanSel.delete(c.dataset.id); draw(); });
  };
  const setTier = (t) => {
    state.sub.clean = t;
    state.cleanAnalyze = null;
    state.cleanSel = new Set(filtered().map((i) => i.id));
    view.querySelectorAll('#cleanTier button').forEach((b) => b.classList.toggle('active', Number(b.dataset.t) === t));
    draw();
  };
  state.cleanSel = new Set(filtered().map((i) => i.id));
  draw();
  view.querySelectorAll('#cleanTier button').forEach((b) => b.onclick = () => setTier(Number(b.dataset.t)));
  $('cleanSearch').oninput = draw;
  $('cleanAnalyzeBtn').onclick = (ev) => busy(ev.currentTarget, async () => {
    loading('Analyzing selected tier (read-only)…');
    state.cleanAnalyze = await api('clean_analyze', { tier: state.sub.clean || 2, ids: [...state.cleanSel] });
    await viewClean();
    toast(`Analysis: ${fmtBytes(state.cleanAnalyze.bytes)} in ${state.cleanAnalyze.files} files`, 'ok');
  });
  $('cleanRunBtn').onclick = async (ev) => {
    const btn = ev.currentTarget;
    const ids = [...state.cleanSel];
    if (!ids.length) return toast('Select at least one item', 'err');
    const ok = await confirmDialog('Clean selected items?', `${ids.length} item(s) will be cleaned${state.dry ? ' (dry run: nothing is changed)' : ''}. Leftovers and registry keys are backed up; no files are deleted permanently by Broom.`, 'Clean now');
    if (!ok) return;
    busy(btn, async () => {
      const r = await api('clean_run', { tier: state.sub.clean || 1, ids });
      toast(`${r.dry_run ? 'Dry run' : 'Cleaned'}: ${fmtBytes(r.bytes)} in ${r.files} files`, 'ok');
      $('cleanResult').innerHTML = `<h3>Result</h3>${generic(r)}`;
    });
  };
}

// ---------------------------------------------------------------- uninstall + startup + install
async function viewUninstall() {
  const sub = state.sub.uninstall || 'programs';
  view.innerHTML = `
    <h2>Applications</h2>
    <p class="sub">Installed applications with measured sizes, quiet uninstall with timeout, leftover hunt into quarantine, startup manager and the embedded install catalogue (winget / brew / flatpak / apt).</p>
    <div class="seg" id="unSub"><button data-s="programs" class="${sub === 'programs' ? 'active' : ''}">Programs</button><button data-s="startup" class="${sub === 'startup' ? 'active' : ''}">Startup</button><button data-s="install" class="${sub === 'install' ? 'active' : ''}">Install apps</button></div>
    <div id="unBody" style="margin-top:14px"></div>`;
  view.querySelectorAll('#unSub button').forEach((b) => b.onclick = () => setTab('uninstall', b.dataset.s));
  const body = $('unBody');
  if (sub === 'programs') {
    body.innerHTML = `<div class="toolbar"><input id="progSearch" class="input search" placeholder="Filter programs…"><button class="btn" id="progMeasure">Measure sizes</button><button class="btn btn-ghost" id="progReload">Reload</button></div><div id="progList" class="skeleton"><span class="spinner"></span>Reading installed software…</div>`;
    let data = await api('uninstall_list', { measure: false });
    state.uninstallData = data;
    const draw = () => {
      const q = ($('progSearch').value || '').toLowerCase();
      const list = data.filter((p) => !q || p.name.toLowerCase().includes(q) || (p.publisher || '').toLowerCase().includes(q));
      $('progList').innerHTML = list.length ? `<div class="table-wrap"><table><thead><tr><th>Program</th><th>Version</th><th>Publisher</th><th>Kind</th><th class="num">Size</th><th></th></tr></thead><tbody>${list.slice(0, 500).map((p) => `<tr><td><div class="item-title">${esc(p.name)}</div>${p.protected ? badge('protected', 'warn') : ''}${p.running ? ' ' + badge('running', 'accent') : ''}</td><td>${esc(p.version || '')}</td><td>${esc(p.publisher || '')}</td><td>${esc(p.kind)}</td><td class="num">${fmtBytes(p.size)}${p.measured ? '' : ' *'}</td><td class="actions"><button class="btn btn-sm btn-danger unBtn" data-id="${esc(p.id)}" ${p.protected ? 'disabled' : ''}>Uninstall</button></td></tr>`).join('')}</tbody></table></div><p class="hint" style="margin-top:8px">* = size reported by the installer, not measured on disk. Uninstall uses the quiet command where safe, waits with a timeout, never force-closes an uninstaller, and moves leftovers to quarantine.</p>` : '<div class="empty">No programs found</div>';
      $('progList').querySelectorAll('.unBtn').forEach((b) => b.onclick = async () => {
        const p = data.find((x) => x.id === b.dataset.id);
        const ok = await confirmDialog(`Uninstall ${p.name}?`, `${p.name} ${p.version || ''}\n${p.publisher || ''}\n\nBroom runs the vendor uninstaller, waits up to 5 minutes, then hunts leftovers and moves them to quarantine.`, 'Uninstall');
        if (!ok) return;
        busy(b, async () => {
          toast(`Uninstalling ${p.name}…`);
          const r = await api('uninstall_run', { id: p.id, mode: 'auto' });
          const rep = r.report || {};
          toast(`Uninstall finished: ${rep.status || (rep.ok ? 'ok' : 'check result')}\n${rep.message || ''}`, rep.ok ? 'ok' : 'err');
          $('progList').innerHTML = `<h4>Uninstall result</h4>${generic(r)}`;
        });
      });
    };
    $('progSearch').oninput = draw;
    $('progReload').onclick = () => setTab('uninstall', 'programs');
    $('progMeasure').onclick = (ev) => busy(ev.currentTarget, async () => {
      const m = await api('uninstall_list', { measure: true });
      data = m; draw(); toast('Sizes measured', 'ok');
    });
    draw();
  } else if (sub === 'startup') {
    const list = await api('startup_list');
    body.innerHTML = `<div class="toolbar"><button class="btn btn-ghost" id="stReload">Reload</button><span class="hint">Disabling is reversible (same switch as Task Manager / autostart entry).</span></div>${list.length ? `<div class="table-wrap"><table><thead><tr><th>Name</th><th>Category</th><th>Source</th><th>Enabled</th><th>Command</th><th></th></tr></thead><tbody>${list.map((s, i) => `<tr><td><div class="item-title">${esc(s.name)}</div>${s.broken ? badge('missing file', 'bad') : ''}</td><td>${badge(s.category || 'other', s.category === 'script' ? 'warn' : s.category === 'other' ? '' : 'accent')}</td><td>${esc(s.location)}</td><td>${badge(s.enabled ? 'enabled' : 'disabled', s.enabled ? 'warn' : '')}</td><td class="mono" style="max-width:360px;overflow-wrap:anywhere">${esc(s.command)}</td><td class="actions"><button class="btn btn-sm stToggle" data-i="${i}" data-on="${s.enabled ? 0 : 1}">${s.enabled ? 'Disable' : 'Enable'}</button><button class="btn btn-sm btn-danger stDelete" data-i="${i}">Delete</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No startup entries found</div>'}`;
    $('stReload').onclick = () => setTab('uninstall', 'startup');
    body.querySelectorAll('.stToggle').forEach((b) => b.onclick = () => busy(b, async () => {
      await api('startup_toggle', { index: Number(b.dataset.i), enabled: b.dataset.on === '1' });
      toast('Startup entry updated', 'ok');
      setTab('uninstall', 'startup');
    }));
    body.querySelectorAll('.stDelete').forEach((b) => b.onclick = async () => {
      const s = list[Number(b.dataset.i)];
      const ok = await confirmDialog(`Delete startup entry ${s.name}?`, 'The entry is removed. A registry value is backed up and files go to quarantine.', 'Delete');
      if (!ok) return;
      busy(b, async () => { await api('startup_delete', { index: Number(b.dataset.i) }); toast('Startup entry deleted', 'ok'); setTab('uninstall', 'startup'); });
    });
  } else {
    body.innerHTML = `<div class="toolbar"><input id="instSearch" class="input search" placeholder="Search apps (Firefox, VLC, Git…)"><button class="btn btn-ghost" id="instReload">Reload</button></div><div id="instList" class="skeleton"><span class="spinner"></span>Reading catalog…</div>`;
    let offers = await api('install_catalog');
    const draw = () => {
      const q = ($('instSearch').value || '').toLowerCase();
      const list = offers.filter((o) => !q || o.name.toLowerCase().includes(q) || o.key.toLowerCase().includes(q) || (o.category || '').toLowerCase().includes(q));
      $('instList').innerHTML = list.length ? `<div class="table-wrap"><table><thead><tr><th>App</th><th>Category</th><th>Manager</th><th>Command</th><th></th></tr></thead><tbody>${list.slice(0, 400).map((o) => `<tr><td><div class="item-title">${esc(o.name)}</div><div class="hint">${esc(o.description || '')}</div></td><td>${esc(o.category || '')}</td><td>${o.available ? badge(o.manager || 'ready', 'ok') : badge('unavailable', 'warn')}<div class="hint">${esc(o.reason || '')}</div></td><td class="mono" style="max-width:300px;overflow-wrap:anywhere">${esc(o.command || '—')}</td><td class="actions"><button class="btn btn-sm btn-primary instBtn" data-key="${esc(o.key)}" ${o.available ? '' : 'disabled'}>Install</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No apps match</div>';
      $('instList').querySelectorAll('.instBtn').forEach((b) => b.onclick = async () => {
        const o = offers.find((x) => x.key === b.dataset.key);
        const ok = await confirmDialog(`Install ${o.name}?`, `Command:\n${o.command}\n\n${o.note || ''}\nNeeds internet.${o.needs_admin ? ' Needs administrator rights.' : ''}`, 'Install');
        if (!ok) return;
        busy(b, async () => { toast(`Running: ${o.command}`); const r = await api('install_run', { key: o.key }); toast(r.output || 'Done', 'ok'); });
      });
    };
    $('instSearch').oninput = draw;
    $('instReload').onclick = () => setTab('uninstall', 'install');
    draw();
  }
}

// ---------------------------------------------------------------- tweaks
async function viewTweaks() {
  const data = await api('tweaks_list');
  state.tweakData = data;
  const cat = state.sub.tweakCat || '';
  view.innerHTML = `
    <h2>Tweaks</h2>
    <p class="sub">Reversible system tweaks with exact undo where possible (journal restores the previous value). Presets apply a group of related tweaks. Dry run blocks every change.</p>
    <div class="toolbar">
      <input id="twSearch" class="input search" placeholder="Search tweaks…">
      <select id="twCat" class="input"><option value="">All categories</option>${(data.categories || []).map((c) => `<option ${cat === c ? 'selected' : ''}>${esc(c)}</option>`).join('')}</select>
      <button class="btn btn-primary" id="twApply">Apply selected</button>
      <button class="btn" id="twUndo">Undo selected</button>
    </div>
    <div class="toolbar" id="twPresets">${(data.presets || []).map((p, i) => `<button class="btn btn-ghost btn-sm presetBtn" data-i="${i}" title="${esc(p.description || '')}">${esc(p.name)}</button>`).join('')}<span class="hint" id="twCount"></span></div>
    <div class="table-wrap"><table><thead><tr><th style="width:34px"></th><th>Tweak</th><th>Category</th><th>Risk</th><th>State</th><th>Undo</th></tr></thead><tbody id="twBody"></tbody></table></div>
    <h3>DNS benchmark</h3>
    <div class="toolbar"><button class="btn" id="dnsRun">Benchmark public DNS resolvers</button><span class="hint" id="dnsCurrent"></span></div>
    <div id="dnsOut"></div>
    <h3>Tweak journal (undo history)</h3>
    <div id="twJournal"></div>`;
  const draw = () => {
    const q = ($('twSearch').value || '').toLowerCase();
    const list = data.tweaks.filter((t) => (!cat || t.category === cat) && (!q || t.name.toLowerCase().includes(q) || t.id.toLowerCase().includes(q) || (t.desc || '').toLowerCase().includes(q)));
    $('twBody').innerHTML = list.slice(0, 400).map((t) => `<tr>
      <td><input type="checkbox" class="check twChk" data-id="${esc(t.id)}" ${state.tweakSel.has(t.id) ? 'checked' : ''}></td>
      <td><div class="item-title">${esc(t.name)}</div><div class="hint">${esc(t.desc || '')} <span class="mono">${esc(t.id)}</span></div>${t.hint ? `<div class="hint" style="color:var(--warn)">${esc(t.hint)}</div>` : ''}</td>
      <td>${esc(t.category)}</td><td>${badge(t.risk, t.risk === 'Safe' ? 'ok' : t.risk === 'Moderate' ? 'warn' : 'bad')}</td>
      <td>${badge(t.state, t.state === 'applied' ? 'ok' : t.state === 'unknown' ? 'warn' : '')}</td><td>${badge(t.undo_kind, t.undo_kind === 'exact' ? 'ok' : '')}</td></tr>`).join('') || '<tr><td colspan="6" class="empty">No tweaks match</td></tr>';
    $('twCount').textContent = `${state.tweakSel.size} selected of ${data.tweaks.length}`;
    view.querySelectorAll('.twChk').forEach((c) => c.onchange = () => { if (c.checked) state.tweakSel.add(c.dataset.id); else state.tweakSel.delete(c.dataset.id); $('twCount').textContent = `${state.tweakSel.size} selected of ${data.tweaks.length}`; });
    const jr = data.journal || [];
    $('twJournal').innerHTML = jr.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Name</th><th>When</th><th></th></tr></thead><tbody>${jr.map((e) => `<tr><td class="mono">${esc(e.id)}</td><td>${esc(e.name || '')}</td><td>${esc(e.time || e.at || '')}</td><td class="actions"><button class="btn btn-sm jUndo" data-id="${esc(e.id)}">Undo</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No journal entries yet</div>';
    view.querySelectorAll('.jUndo').forEach((b) => b.onclick = async () => {
      const ok = await confirmDialog('Undo journal entry?', `Restore the recorded previous value for ${b.dataset.id}?`, 'Undo');
      if (!ok) return;
      busy(b, async () => { const r = await api('tweak_undo_journal', { id: b.dataset.id }); toast(r.output || 'Undone', 'ok'); const d = await api('tweak_journal'); state.tweakData.journal = d; data.journal = d; draw(); });
    });
  };
  draw();
  $('twSearch').oninput = draw;
  $('twCat').onchange = (e) => { state.sub.tweakCat = e.target.value; draw(); };
  const act = async (btn, action, verb) => {
    const ids = [...state.tweakSel];
    if (!ids.length) return toast('Select at least one tweak', 'err');
    const ok = await confirmDialog(`${verb} ${ids.length} tweak(s)?`, `${ids.join('\n')}\n${state.dry ? '\nDry run is on: nothing will change.' : ''}`, verb);
    if (!ok) return;
    busy(btn, async () => {
      const r = await api(action, { ids });
      (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err'));
      state.tweakSel.clear();
      await viewTweaks();
    });
  };
  $('twApply').onclick = (ev) => act(ev.currentTarget, 'tweak_apply', 'Apply');
  $('twUndo').onclick = (ev) => act(ev.currentTarget, 'tweak_undo', 'Undo');
  view.querySelectorAll('.presetBtn').forEach((b) => b.onclick = async () => {
    const p = data.presets[Number(b.dataset.i)];
    const ok = await confirmDialog(`Apply preset ${p.name}?`, `${p.description || ''}\n\n${p.ids.length} tweak(s):\n${p.ids.join('\n')}`, 'Apply preset');
    if (!ok) return;
    busy(b, async () => { const r = await api('tweak_apply', { ids: p.ids }); (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err')); await viewTweaks(); });
  });
  $('dnsRun').onclick = (ev) => busy(ev.currentTarget, async () => {
    const r = await api('dns_benchmark');
    $('dnsCurrent').textContent = 'Current: ' + ((r.current || []).join(', ') || 'unknown');
    $('dnsOut').innerHTML = generic(r.providers || []);
  });
}

// ---------------------------------------------------------------- doctor
async function viewDoctor() {
  loading('Running doctor scan…');
  const data = await api('doctor');
  const rep = data.report || {};
  const hw = rep.hardware || {};
  const sec = rep.security || {};
  const findings = rep.findings || [];
  const actions = data.actions || [];
  const scoreCls = rep.score >= 80 ? 'ok' : rep.score >= 55 ? 'warn' : 'bad';
  view.innerHTML = `
    <div class="spread"><div><h2>Doctor</h2><p class="sub">Hardware facts, health findings with fixes, read-only security status and the repair toolbox.</p></div><button class="btn" id="docRescan">Rescan</button></div>
    <div class="grid cols-4">
      <div class="stat"><div class="label">Health score</div><div class="value" style="color:var(--${scoreCls})">${esc(rep.score)}<span style="font-size:13px;color:var(--dim)"> / 100</span></div>${bar(rep.score, scoreCls)}</div>
      <div class="stat"><div class="label">Findings</div><div class="value">${findings.length}</div><div class="note">${findings.filter((f) => String(f.severity).toLowerCase() === 'critical').length} critical · ${findings.filter((f) => String(f.severity).toLowerCase() === 'warning').length} warning</div></div>
      <div class="stat"><div class="label">Machine</div><div class="value" style="font-size:16px;line-height:1.35">${esc(hw.is_laptop ? 'Laptop' : 'Desktop')}</div><div class="note">${esc(hw.manufacturer || '')} ${esc(hw.model || '')}</div></div>
      <div class="stat"><div class="label">Uptime</div><div class="value">${fmtUptime(hw.uptime_secs)}</div><div class="note">${esc(hw.os || '')} · ${esc(hw.arch || '')}</div></div>
    </div>
    <h3>Findings</h3>
    <div class="stack">${findings.length ? findings.map((f) => {
      const sev = String(f.severity || '').toLowerCase();
      const fix = f.fix;
      let action = '';
      if (fix && fix.Action) action = `<button class="btn btn-sm docAction" data-id="${esc(fix.Action)}">Run repair: ${esc(fix.Action)}</button>`;
      else if (fix && fix.Tweak) action = `<button class="btn btn-sm docTweak" data-id="${esc(fix.Tweak)}">Apply tweak ${esc(fix.Tweak)}</button>`;
      else if (fix && fix.Open) action = `<button class="btn btn-sm docOpen" data-tab="${esc(fix.Open)}">Open ${esc(fix.Open)}</button>`;
      return `<div class="item sev-${esc(sev)}"><div class="spread"><div><div class="item-title">${esc(f.title)} ${badge(String(f.severity || '').toUpperCase(), sev === 'critical' ? 'bad' : sev === 'warning' ? 'warn' : sev === 'ok' ? 'ok' : 'accent')}</div><div class="item-detail">${esc(f.detail || '')}</div><div class="item-action">${esc(f.area || '')}</div></div><div>${action}</div></div></div>`;
    }).join('') : '<div class="empty">No findings — everything looks good.</div>'}</div>
    <h3>Hardware</h3>
    <div class="grid cols-2">
      <div class="card"><h5>System</h5><dl class="kv"><dt>CPU</dt><dd>${esc(hw.cpu || '')} (${esc(hw.cores || '?')} cores)</dd><dt>RAM</dt><dd>${fmtBytes(hw.ram_total || 0)} total · ${fmtBytes(hw.ram_available || 0)} available${hw.ram_speed ? ` · ${hw.ram_speed[0]} / ${hw.ram_speed[1]} MHz` : ''}</dd><dt>GPU</dt><dd>${esc((hw.gpus || []).join(', ') || 'unknown')}</dd><dt>Firmware</dt><dd>${esc(hw.firmware || 'unknown')}</dd><dt>Battery</dt><dd>${hw.battery ? `${fmtBytes(hw.battery.full_mwh)} / ${fmtBytes(hw.battery.design_mwh)}${hw.battery.cycles != null ? ` · ${hw.battery.cycles} cycles` : ''}` : 'none'}</dd></dl></div>
      <div class="card"><h5>Disks</h5>${(hw.disks || []).length ? `<table><thead><tr><th>Model</th><th>Media</th><th class="num">Size</th><th>Health</th><th class="num">Temp</th><th class="num">Wear</th></tr></thead><tbody>${hw.disks.map((d) => `<tr><td>${esc(d.model)}</td><td>${esc(d.media)}</td><td class="num">${fmtBytes(d.size)}</td><td>${esc(d.health)}</td><td class="num">${d.temperature != null ? d.temperature + ' °C' : '—'}</td><td class="num">${d.wear != null ? d.wear + '%' : '—'}</td></tr>`).join('')}</tbody></table>` : '<div class="empty">No disks reported</div>'}</div>
    </div>
    <h3>Security status <span class="hint">${esc(sec.source || '')}</span></h3>
    <div class="card">${sec.state || sec.checked || sec.summary ? `<p class="hint">${esc(sec.state || sec.summary || '')}</p>` : ''}${generic(sec)}</div>
    <h3>Repair toolbox</h3>
    <div class="table-wrap"><table><thead><tr><th>Action</th><th>Description</th><th>Risk</th><th></th></tr></thead><tbody>${actions.map((a) => `<tr><td><div class="item-title">${esc(a.name)}</div>${a.slow ? '<span class="hint">slow</span>' : ''} ${a.needs_admin ? '<span class="hint">needs admin</span>' : ''}</td><td>${esc(a.desc)}</td><td>${badge(a.risk_label || a.risk, a.risk === 'Safe' ? 'ok' : a.risk === 'Moderate' ? 'warn' : 'bad')}</td><td class="actions"><button class="btn btn-sm docAction" data-id="${esc(a.id)}">Run</button></td></tr>`).join('')}</tbody></table></div>
    <div id="docOut"></div>`;
  $('docRescan').onclick = () => setTab('doctor');
  const runAction = async (btn, id) => {
    const ok = await confirmDialog(`Run repair action ${id}?`, 'This runs a maintenance command on your system. Dry run blocks it.', 'Run');
    if (!ok) return;
    busy(btn, async () => { const r = await api('doctor_action', { id }); $('docOut').innerHTML = `<h3>Output</h3><pre class="out">${esc(r.output || '')}</pre>`; toast('Repair action finished', 'ok'); });
  };
  view.querySelectorAll('.docAction').forEach((b) => b.onclick = () => runAction(b, b.dataset.id));
  view.querySelectorAll('.docTweak').forEach((b) => b.onclick = async () => {
    const ok = await confirmDialog(`Apply tweak ${b.dataset.id}?`, 'The previous value is recorded in the journal so it can be undone.', 'Apply');
    if (!ok) return;
    busy(b, async () => { const r = await api('tweak_apply', { ids: [b.dataset.id] }); (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err')); });
  });
  view.querySelectorAll('.docOpen').forEach((b) => b.onclick = () => setTab(b.dataset.tab));
}

// ---------------------------------------------------------------- free up / memory
async function viewFreeUp() {
  const sub = state.sub.freeup || 'quick';
  view.innerHTML = `<h2>Free up</h2><p class="sub">Quick Free Up combines the Quick-tier clean with RAM release. Memory view shows RAM use, top consumers and frees cached/standby memory without closing apps.</p>
    <div class="seg" id="fuSub"><button data-s="quick" class="${sub === 'quick' ? 'active' : ''}">Quick Free Up</button><button data-s="memory" class="${sub === 'memory' ? 'active' : ''}">Memory</button></div><div id="fuBody" style="margin-top:14px"></div>`;
  view.querySelectorAll('#fuSub button').forEach((b) => b.onclick = () => setTab('freeup', b.dataset.s));
  const body = $('fuBody');
  loading();
  if (sub === 'quick') {
    const r = await api('freeup_analyze');
    body.innerHTML = `<div class="grid cols-4">
      <div class="stat"><div class="label">Disk junk (Quick tier)</div><div class="value">${fmtBytes(r.disk_bytes)}</div><div class="note">${r.disk_files} files in ${r.items.length} items</div></div>
      <div class="stat"><div class="label">Reclaimable RAM</div><div class="value">${fmtBytes(r.memory.reclaimable || Math.max(0, r.memory.after_available - r.memory.before_available))}</div><div class="note">analysis only</div></div>
      <div class="stat"><div class="label">Mode</div><div class="value" style="font-size:16px">${r.dry_run ? 'Dry run' : 'Analysis'}</div></div>
      <div class="stat" style="display:flex;align-items:center"><button class="btn btn-primary" id="fuRun" style="width:100%">Run Quick Free Up</button></div>
    </div><h3>Items</h3>${generic(r.items || [])}`;
    $('fuRun').onclick = async (ev) => {
      const ok = await confirmDialog('Run Quick Free Up?', `Cleans ${r.items.length} Quick-tier items (${fmtBytes(r.disk_bytes)}) and releases reclaimable memory.${state.dry ? '\nDry run is on: nothing changes.' : ''}`, 'Run now');
      if (!ok) return;
      busy(ev.currentTarget, async () => {
        const res = await api('freeup_run');
        toast(`${res.dry_run ? 'Dry run' : 'Done'}: ${fmtBytes(res.disk_bytes)} disk, RAM +${fmtBytes(Math.max(0, (res.memory.after_available || 0) - (res.memory.before_available || 0)))}`, 'ok');
        setTab('freeup', 'quick');
      });
    };
  } else {
    const r = await api('memory_info');
    const usedPct = r.total ? (r.used / r.total) * 100 : 0;
    body.innerHTML = `<div class="grid cols-3">
      <div class="stat"><div class="label">RAM used</div><div class="value">${fmtBytes(r.used)}</div><div class="note">of ${fmtBytes(r.total)}</div>${bar(usedPct)}</div>
      <div class="stat"><div class="label">Available</div><div class="value">${fmtBytes(r.available)}</div></div>
      <div class="stat" style="display:flex;align-items:center"><button class="btn btn-primary" id="memFree" style="width:100%">Free cached memory</button></div>
    </div><h3>Top memory consumers</h3>${generic(r.processes || [])}`;
    $('memFree').onclick = async (ev) => {
      const ok = await confirmDialog('Release cached / standby memory?', 'Does not close apps. Dry run blocks it.', 'Free memory');
      if (!ok) return;
      busy(ev.currentTarget, async () => { const res = await api('memory_free'); toast(`Memory freed: +${fmtBytes(Math.max(0, (res.after_available || 0) - (res.before_available || 0)))}`, 'ok'); setTab('freeup', 'memory'); });
    };
  }
}

// ---------------------------------------------------------------- backups
async function viewBackups() {
  const sub = state.sub.backups || 'quarantine';
  const data = await api('backups_list');
  view.innerHTML = `<h2>Backups</h2><p class="sub">Quarantine sets (restore or purge), registry backup sets (re-import) and the tweak journal (undo any recorded change).</p>
    <div class="seg" id="bkSub"><button data-s="quarantine" class="${sub === 'quarantine' ? 'active' : ''}">Quarantine (${(data.quarantine || []).length})</button><button data-s="registry" class="${sub === 'registry' ? 'active' : ''}">Registry backups (${(data.registry || []).length})</button><button data-s="journal" class="${sub === 'journal' ? 'active' : ''}">Tweak journal (${(data.journal || []).length})</button></div>
    <div id="bkBody" style="margin-top:14px"></div>`;
  view.querySelectorAll('#bkSub button').forEach((b) => b.onclick = () => setTab('backups', b.dataset.s));
  const body = $('bkBody');
  const setTable = (list, kind) => list.length ? `<div class="table-wrap"><table><thead><tr><th>Set</th><th class="num">Items</th><th class="num">Size</th><th>Path</th><th></th></tr></thead><tbody>${list.map((s) => `<tr><td>${esc(s.pretty || s.name)}<div class="hint mono">${esc(s.name)}</div></td><td class="num">${s.count}</td><td class="num">${fmtBytes(s.bytes)}</td><td class="hint mono">${esc(s.path || '')}</td><td class="actions">${kind === 'quarantine' ? `<button class="btn btn-sm bkRestore" data-name="${esc(s.name)}">Restore</button><button class="btn btn-sm btn-danger bkPurge" data-name="${esc(s.name)}">Purge</button>` : `<button class="btn btn-sm bkReg" data-name="${esc(s.name)}">Re-import</button>`}</td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No sets</div>';
  if (sub === 'quarantine') {
    body.innerHTML = setTable(data.quarantine || [], 'quarantine');
    body.querySelectorAll('.bkRestore').forEach((b) => b.onclick = async () => {
      const ok = await confirmDialog('Restore quarantine set?', `Put every file of ${b.dataset.name} back in its original place?${state.dry ? '\nDry run is on.' : ''}`, 'Restore');
      if (!ok) return;
      busy(b, async () => { const r = await api('backups_restore_quarantine', { name: b.dataset.name }); toast(r.dry_run ? 'Dry run: nothing restored' : `Restored ${r.restored} item(s)`, 'ok'); setTab('backups', 'quarantine'); });
    });
    body.querySelectorAll('.bkPurge').forEach((b) => b.onclick = async () => {
      const ok = await confirmDialog('Purge quarantine set for good?', `This deletes ${b.dataset.name} permanently (link-safe). This cannot be undone.`, 'Purge');
      if (!ok) return;
      busy(b, async () => { await api('backups_purge', { name: b.dataset.name }); toast('Quarantine set purged', 'ok'); setTab('backups', 'quarantine'); });
    });
  } else if (sub === 'registry') {
    body.innerHTML = setTable(data.registry || [], 'registry');
    body.querySelectorAll('.bkReg').forEach((b) => b.onclick = async () => {
      const ok = await confirmDialog('Re-import registry backup?', `Import every .reg file of ${b.dataset.name}?`, 'Re-import');
      if (!ok) return;
      busy(b, async () => { const r = await api('backups_restore_registry', { name: b.dataset.name }); toast(r.dry_run ? 'Dry run' : `Imported ${r.imported} registry file(s)`, 'ok'); });
    });
  } else {
    const jr = data.journal || [];
    body.innerHTML = jr.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Name</th><th>When</th><th></th></tr></thead><tbody>${jr.map((e) => `<tr><td class="mono">${esc(e.id)}</td><td>${esc(e.name || '')}</td><td>${esc(e.time || e.at || '')}</td><td class="actions"><button class="btn btn-sm jUndo" data-id="${esc(e.id)}">Undo</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No journal entries</div>';
    body.querySelectorAll('.jUndo').forEach((b) => b.onclick = async () => {
      const ok = await confirmDialog('Undo journal entry?', `Restore the recorded previous value for ${b.dataset.id}?`, 'Undo');
      if (!ok) return;
      busy(b, async () => { const r = await api('tweak_undo_journal', { id: b.dataset.id }); toast(r.output || 'Undone', 'ok'); setTab('backups', 'journal'); });
    });
  }
}

// ---------------------------------------------------------------- tools
const TOOLS = [
  ['tree', 'Disk tree', 'Biggest folders and files'],
  ['dupes', 'Duplicates', 'Identical files by size + SHA-256'],
  ['locks', 'File locks', 'Which process holds a path'],
  ['manifest', 'Manifest', 'Export / restore installed catalog apps'],
  ['updates', 'Update radar', 'Outdated apps from package managers'],
  ['boot', 'Boot', 'Boot times, autostart and advice'],
  ['history', 'History', 'Doctor snapshots and trends'],
  ['net', 'Network', 'Gateway, DNS, internet and connections'],
  ['sessions', 'Sessions', 'Rollback whole Broom sessions'],
  ['smart', 'Disk trend', 'SMART wear, temperature and errors'],
  ['treemap', 'Treemap', 'Storage map as blocks'],
  ['plans', 'Plans', 'Broom Plan: preview and run'],
];
async function viewTools() {
  const tool = state.tool;
  view.innerHTML = `<h2>Tools</h2><p class="sub">Twelve read-first helpers — same modules and JSON data as the CLI commands and TUI Tools tab.</p>
    <div class="tools-layout">
      <div class="tool-list" id="toolList">${TOOLS.map(([id, label, desc], i) => `<button type="button" data-t="${id}" class="${tool === id ? 'active' : ''}" title="${esc(desc)}"><span class="tnum">${String(i + 1).padStart(2, '0')}</span><span>${esc(label)}</span></button>`).join('')}</div>
      <div class="tool-pane" id="toolPane"><div class="skeleton"><span class="spinner"></span>Loading…</div></div>
    </div>`;
  view.querySelectorAll('#toolList button').forEach((b) => b.onclick = () => { state.tool = b.dataset.t; viewTools().catch((e) => errBox(String(e))); });
  const pane = $('toolPane');
  const setPane = (html) => { pane.innerHTML = html; };
  loadingPane(pane);
  switch (tool) {
    case 'tree': return toolTree(pane);
    case 'dupes': return toolDupes(pane);
    case 'locks': return toolLocks(pane);
    case 'manifest': return toolManifest(pane);
    case 'updates': return toolUpdates(pane);
    case 'boot': return toolBoot(pane);
    case 'history': return toolHistory(pane);
    case 'net': return toolNet(pane);
    case 'sessions': return toolSessions(pane);
    case 'smart': return toolSmart(pane);
    case 'treemap': return toolTreemap(pane);
    case 'plans': return toolPlans(pane);
  }
}
function loadingPane(pane, msg = 'Loading…') { pane.innerHTML = `<div class="skeleton"><span class="spinner"></span>${esc(msg)}</div>`; }

async function toolTree(pane) {
  pane.innerHTML = `<h3>Disk tree</h3><p class="sub">Measures folder sizes and the largest files below a path without following links.</p><div class="toolbar"><input class="input search" id="treePath" value="${esc(state.sub.treePath || '')}" placeholder="Folder (default: home)"><button class="btn btn-primary" id="treeGo">Measure</button></div><div id="treeOut"></div>`;
  const run = async () => {
    state.sub.treePath = $('treePath').value.trim();
    loadingPane(pane);
    await toolTreeRender(pane);
  };
  const paint = async () => {
    pane.innerHTML = `<h3>Disk tree</h3><p class="sub">Measures folder sizes and the largest files below a path without following links.</p><div class="toolbar"><input class="input search" id="treePath" value="${esc(state.sub.treePath || '')}" placeholder="Folder (default: home)"><button class="btn btn-primary" id="treeGo">Measure</button></div><div id="treeOut" class="skeleton"><span class="spinner"></span>Measuring ${esc(state.sub.treePath || 'home')}…</div>`;
    $('treeGo').onclick = run;
    $('treePath').onkeydown = (e) => { if (e.key === 'Enter') run(); };
    try {
      const r = await api('tree', { path: state.sub.treePath || '', top: 50 });
      const rows = (r.entries || []).map((e) => `<tr><td><div class="item-title">${esc(e.name)}</div></td><td>${badge(e.kind || (e.dir ? 'folder' : 'file'), e.dir ? 'accent' : '')}</td><td class="num">${fmtBytes(e.bytes)}</td><td class="actions"><button class="btn btn-sm btn-danger qBtn" data-path="${esc(e.path)}">Quarantine</button></td></tr>`).join('');
      $('treeOut').innerHTML = `<p class="hint mono">Path: ${esc(r.path)}</p><h4>Folders and files</h4><div class="table-wrap"><table><thead><tr><th>Entry</th><th>Kind</th><th class="num">Size</th><th></th></tr></thead><tbody>${rows || '<tr><td colspan="4" class="empty">Empty folder</td></tr>'}</tbody></table></div><h4>Largest files</h4>${generic(r.largest || [])}`;
      $('treeOut').querySelectorAll('.qBtn').forEach((b) => b.onclick = async () => {
        const ok = await confirmDialog('Move to quarantine?', `${b.dataset.path}\n\nThe item is moved, not deleted, and can be restored from Backups.`, 'Quarantine');
        if (!ok) return;
        busy(b, async () => { await api('tree_quarantine', { path: b.dataset.path }); toast('Moved to quarantine', 'ok'); paint(); });
      });
    } catch (e) { $('treeOut').innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  $('treeGo').onclick = run;
  $('treePath').onkeydown = (e) => { if (e.key === 'Enter') run(); };
  await paint();
}
async function toolTreeRender(pane) { await toolTree(pane); }

async function toolDupes(pane) {
  pane.innerHTML = `<h3>Duplicates</h3><p class="sub">Groups files by size first, then compares SHA-256. The first copy of a group is kept; the others can go to quarantine.</p>
    <div class="toolbar"><input class="input search" id="dupPaths" value="${esc(state.sub.dupPaths || '')}" placeholder="Folders (comma separated; default: user folders)"><label class="hint">min MiB <input class="input" id="dupMin" type="number" min="0" value="${esc(state.sub.dupMin || 1)}" style="width:76px"></label><button class="btn btn-primary" id="dupGo">Scan</button><button class="btn btn-danger" id="dupQ" disabled>Quarantine extras</button></div><div id="dupOut" class="skeleton"><span class="spinner"></span>Scanning…</div>`;
  let roots = [];
  let min = 1;
  const load = async () => {
    try {
      const r = await api('dupes', { paths: roots, min_mb: min });
      state.dupesData = r;
      const groups = r.groups || [];
      $('dupQ').disabled = groups.length === 0;
      $('dupOut').innerHTML = `<p class="hint">${groups.length} group(s) · ${fmtBytes(r.wasted)} wasted · roots: ${esc((r.roots || []).join(', '))}</p>` + (groups.length ? groups.map((g, i) => `<div class="item"><div class="spread"><div class="item-title">${g.files.length} copies · ${fmtBytes(g.size)} each · ${fmtBytes(g.wasted)} wasted</div>${badge('SHA-256 ' + String(g.hash || '').slice(0, 12), 'accent')}</div><div class="mono" style="font-size:11.5px;margin-top:6px">${g.files.map((f, j) => `<div>${j === 0 ? '<span class="tag ok">keep</span> ' : '<span class="tag warn">extra</span> '}${esc(f)}</div>`).join('')}</div></div>`).join('') : '<div class="empty">No duplicates found</div>');
    } catch (e) { $('dupOut').innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  $('dupGo').onclick = () => {
    state.sub.dupPaths = $('dupPaths').value;
    state.sub.dupMin = $('dupMin').value;
    roots = state.sub.dupPaths.split(',').map((s) => s.trim()).filter(Boolean);
    min = Number(state.sub.dupMin) || 1;
    $('dupOut').innerHTML = '<div class="skeleton"><span class="spinner"></span>Scanning and hashing…</div>';
    load();
  };
  $('dupQ').onclick = async () => {
    const r = state.dupesData;
    const ok = await confirmDialog('Quarantine duplicate extras?', `${(r.groups || []).reduce((n, g) => n + g.extras.length, 0)} extra copies (${fmtBytes(r.wasted)}) move to quarantine. The first copy of each group stays.`, 'Quarantine extras');
    if (!ok) return;
    busy($('dupQ'), async () => { const s = await api('dupes_quarantine', { paths: roots, min_mb: min }); toast(`Moved ${s.moved} file(s), ${fmtBytes(s.bytes)} to quarantine`, 'ok'); load(); });
  };
  await load();
}

async function toolLocks(pane) {
  pane.innerHTML = `<h3>File locks</h3><p class="sub">Shows which processes keep a path open and gives a short hint (Windows Restart Manager, lsof/fuser on Unix).</p><div class="toolbar"><input class="input search" id="lockPath" placeholder="Path to check (e.g. C:\\file or /path)"><button class="btn btn-primary" id="lockGo">Check</button></div><div id="lockOut"></div>`;
  $('lockGo').onclick = (ev) => busy(ev.currentTarget, async () => {
    const list = $('lockPath').value.split(',').map((s) => s.trim()).filter(Boolean);
    if (!list.length) return toast('Enter a path', 'err');
    $('lockOut').innerHTML = '<div class="skeleton"><span class="spinner"></span>Checking…</div>';
    const r = await api('locks', { paths: list });
    $('lockOut').innerHTML = (r || []).map((x) => `<div class="item"><div class="item-title mono">${esc(x.path)}</div>${x.hint ? `<div class="item-detail">${esc(x.hint)}</div>` : ''}${(x.holders || []).length ? generic(x.holders) : '<div class="hint">No process holds this path.</div>'}</div>`).join('');
  });
}

async function toolManifest(pane) {
  const paint = async () => {
    loadingPane(pane);
    const info = await api('manifest_info');
    pane.innerHTML = `<h3>Manifest</h3><p class="sub">Exports installed apps from the catalog to <span class="mono">data_dir/manifest.json</span> and restores them on another PC after a preview. No versions, no personal data.</p>
      <div class="toolbar"><button class="btn btn-primary" id="mfExport">Export manifest</button><button class="btn btn-ghost" id="mfReload">Reload</button><button class="btn btn-danger" id="mfRestore" ${(info.restore_preview || []).some((x) => x.actionable) ? '' : 'disabled'}>Restore actionable apps</button></div>
      <p class="hint mono">${esc(info.path)}</p>
      <h4>Installed catalog apps in the manifest (${(info.manifest && info.manifest.apps || []).length})</h4>${info.manifest && info.manifest.apps && info.manifest.apps.length ? generic(info.manifest.apps) : '<div class="empty">No manifest exported yet</div>'}
      <h4>Restore preview</h4>${(info.restore_preview || []).length ? generic(info.restore_preview) : '<div class="empty">Export a manifest first</div>'}
      <div id="mfOut"></div>`;
    $('mfReload').onclick = paint;
    $('mfExport').onclick = (ev) => busy(ev.currentTarget, async () => { const r = await api('manifest_export'); toast(`Manifest saved (${(r.manifest.apps || []).length} apps)`, 'ok'); paint(); });
    $('mfRestore').onclick = async (ev) => {
      const ok = await confirmDialog('Restore manifest?', 'Every actionable app is installed with the exact package-manager command. Needs internet.', 'Install apps');
      if (!ok) return;
      busy(ev.currentTarget, async () => { const r = await api('manifest_restore_run'); $('mfOut').innerHTML = `<h4>Restore result</h4>${generic(r.results || [])}`; toast('Restore finished', 'ok'); });
    };
  };
  await paint();
}

async function toolUpdates(pane) {
  const paint = async () => {
    pane.innerHTML = `<h3>Update radar</h3><p class="sub">Asks the local package manager for outdated apps (winget / brew / flatpak / apt). Shows the exact update command; nothing downloads without confirmation.</p><div class="toolbar"><button class="btn btn-primary" id="upScan">Scan for updates</button></div><div id="upOut" class="skeleton"><span class="spinner"></span>Asking package manager…</div>`;
    $('upScan').onclick = paint;
    try {
      const r = await api('outdated');
      const apps = r.apps || [];
      $('upOut').innerHTML = `<p class="hint">Manager: ${esc(r.manager || '')} ${r.notes && r.notes.length ? '· ' + esc(r.notes.join(' ')) : ''}</p>${apps.length ? `<div class="table-wrap"><table><thead><tr><th>App</th><th>Current</th><th>New</th><th></th></tr></thead><tbody>${apps.map((a) => `<tr><td>${esc(a.name)}<div class="hint mono">${esc(a.id || '')}</div></td><td>${esc(a.current || '')}</td><td>${esc(a.available || a.new || '')}</td><td class="actions"><button class="btn btn-sm updBtn" data-q="${esc(a.id || a.name)}">Update</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No outdated apps reported</div>'}<div id="upRes"></div>`;
      $('upOut').querySelectorAll('.updBtn').forEach((b) => b.onclick = async () => {
        const ev = await api('outdated_preview', { query: b.dataset.q }).catch((e) => ({ error: String(e) }));
        if (ev.error) return toast(ev.error, 'err');
        const ok = await confirmDialog(`Update ${b.dataset.q}?`, `Command:\n${ev.command}\n\n${ev.note || ''}\nNeeds internet.`, 'Update');
        if (!ok) return;
        busy(b, async () => { const r = await api('outdated_run', { query: b.dataset.q }); $('upRes').innerHTML = `<h4>Update output</h4><pre class="out">${esc(r.output || '')}</pre>`; toast('Update finished', 'ok'); });
      });
    } catch (e) { $('upOut').innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  await paint();
}

async function toolBoot(pane) {
  pane.innerHTML = `<h3>Boot time &amp; optimization advice</h3><p class="sub">Boot durations, slow boot units, autostart entries categorized as script / app / service and ranked suggestions for faster boots.</p><div class="toolbar"><button class="btn btn-primary" id="bootReload">Reload boot analysis</button></div><div id="bootOut" class="skeleton"><span class="spinner"></span>Reading boot times and autostart…</div>`;
  $('bootReload').onclick = () => toolBoot(pane);
  const r = await api('boot');
  const sevTag = (s) => badge(String(s || 'info').toUpperCase(), s === 'high' ? 'bad' : s === 'medium' ? 'warn' : 'accent');
  const samples = r.samples || [];
  const suggestions = r.suggestions || [];
  const startup = r.startup || [];
  $('bootOut').innerHTML = `
    <div class="grid cols-4">
      <div class="stat"><div class="label">Last boot</div><div class="value">${r.last_secs != null ? r.last_secs.toFixed(1) + 's' : 'n/a'}</div><div class="note">source: ${esc(r.source || '')}</div></div>
      <div class="stat"><div class="label">Average</div><div class="value">${r.average_secs != null ? r.average_secs.toFixed(1) + 's' : 'n/a'}</div><div class="note">${samples.length} sample(s)</div></div>
      <div class="stat"><div class="label">Autostart enabled</div><div class="value">${r.startup_enabled} / ${r.startup_total}</div></div>
      <div class="stat"><div class="label">Ideas</div><div class="value">${suggestions.length}</div><div class="note">ranked high → info</div></div>
    </div>
    ${(r.notes || []).length ? `<div class="item" style="margin-top:12px">${r.notes.map((n) => `<div class="hint">• ${esc(n)}</div>`).join('')}</div>` : ''}
    <h4>Optimization ideas (${suggestions.length})</h4>
    ${suggestions.length ? `<div class="stack">${suggestions.map((s) => `<div class="item sev-${esc(s.severity)}"><div class="spread"><div><div class="item-title">${esc(s.title)} ${sevTag(s.severity)} ${badge(s.area, 'accent')}</div><div class="item-detail">${esc(s.detail)}</div><div class="item-action">→ ${esc(s.action)}</div></div></div></div>`).join('')}</div>` : '<div class="empty">No startup or boot problems found. Keep the autostart list small.</div>'}
    <h4>Recent boots</h4>
    ${samples.length ? `<div class="table-wrap"><table><thead><tr><th>When</th><th class="num">Duration</th><th>Detail</th></tr></thead><tbody>${samples.map((s) => `<tr><td>${esc(s.when || '')}</td><td class="num" style="color:var(--${s.seconds > 30 ? 'warn' : 'ok'})">${s.seconds.toFixed(1)}s</td><td>${esc(s.detail || '')}</td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No boot samples recorded on this system yet.</div>'}
    <h4>Slowest boot units</h4>
    ${(r.slowest || []).length ? generic(r.slowest) : '<div class="empty">No unit breakdown available</div>'}
    <h4>Autostart entries (${startup.filter((s) => s.enabled).length} enabled of ${startup.length})</h4>
    ${startup.length ? `<div class="table-wrap"><table><thead><tr><th>Name</th><th>Category</th><th>Enabled</th><th>Source</th><th>Command</th></tr></thead><tbody>${startup.map((s) => `<tr><td><div class="item-title">${esc(s.name)}</div>${s.broken ? badge('missing file', 'bad') : ''}</td><td>${badge(s.category || 'other', s.category === 'script' ? 'warn' : s.category === 'other' ? '' : 'accent')}</td><td>${s.enabled ? badge('enabled', 'warn') : badge('disabled', '')}</td><td>${esc(s.location || '')}</td><td class="mono" style="max-width:340px;overflow-wrap:anywhere">${esc(s.command || '')}</td></tr>`).join('')}</tbody></table></div><div class="toolbar" style="margin-top:10px"><button class="btn" id="bootManage">Manage autostart in Applications → Startup</button></div>` : '<div class="empty">No autostart entries found</div>'}
    ${(r.startup && r.startup.some((s) => s.advice)) ? `<p class="hint" style="margin-top:8px">Advice is guidance only. Broom never disables a startup entry from this view — use Applications → Startup.</p>` : ''}`;
  const bm = $('bootManage');
  if (bm) bm.onclick = () => setTab('uninstall', 'startup');
}

async function toolHistory(pane) {
  const paint = async () => {
    loadingPane(pane);
    const r = await api('history');
    const snaps = r.snapshots || [];
    pane.innerHTML = `<h3>History</h3><p class="sub">Doctor snapshots with score, counts and free space. “Save snapshot” runs a doctor scan and stores it under <span class="mono">data_dir/History/</span>.</p>
      <div class="toolbar"><button class="btn btn-primary" id="histSave">Save snapshot</button><button class="btn btn-ghost" id="histReload">Reload</button></div>
      ${r.trend ? `<div class="card" style="margin-bottom:12px"><h5>7-day trend</h5>${generic(r.trend)}</div>` : ''}
      <h4>Snapshots (${snaps.length})</h4>${snaps.length ? generic(snaps) : '<div class="empty">No snapshots yet</div>'}`;
    $('histReload').onclick = paint;
    $('histSave').onclick = (ev) => busy(ev.currentTarget, async () => { const s = await api('history_record'); toast(`Snapshot saved: score ${s.score} / 100`, 'ok'); paint(); });
  };
  await paint();
}

async function toolNet(pane) {
  const paint = async () => {
    pane.innerHTML = `<h3>Network</h3><p class="sub">Checks gateway, gateway ping, configured DNS, example.com lookup and a TCP connection to 1.1.1.1:443, plus open connections per process. This sends network probes when run.</p><div class="toolbar"><button class="btn btn-primary" id="netRun">Run diagnosis</button><button class="btn" id="netBase">Save baseline</button><button class="btn btn-ghost" id="netLoadBase">Show saved baseline</button></div><div id="netOut" class="skeleton"><span class="spinner"></span>Diagnosing network…</div>`;
    $('netRun').onclick = paint;
    $('netLoadBase').onclick = (ev) => busy(ev.currentTarget, async () => { const b = await api('net_baseline'); $('netBaseOut').innerHTML = `<h4>Saved baseline</h4>${generic(b.baseline)}`; });
    try {
      const r = await api('net');
      const checks = r.checks || [];
      const conns = r.connections || [];
      $('netOut').innerHTML = `
        <div class="grid cols-3" style="margin-bottom:12px">
          <div class="stat"><div class="label">Gateway</div><div class="value mono" style="font-size:15px">${esc(r.gateway || 'none')}</div></div>
          <div class="stat"><div class="label">DNS servers</div><div class="value mono" style="font-size:14px">${esc((r.dns || []).join(', ') || 'none')}</div></div>
          <div class="stat"><div class="label">Connections</div><div class="value">${conns.length}</div><div class="note">${conns.filter((c) => String(c.state || '').toLowerCase().includes('listen')).length} listening</div></div>
        </div>
        ${(r.baseline_diff || []).length ? `<div class="card sev-medium" style="margin-bottom:12px"><h5>Baseline diff</h5>${r.baseline_diff.map((d) => `<div>• ${esc(d)}</div>`).join('')}</div>` : ''}
        <h4>Checks</h4><div class="stack">${checks.map((c) => `<div class="item ${c.ok === true ? 'sev-ok' : c.ok === false ? 'sev-high' : ''}"><div class="item-title">${esc(c.name)} ${c.ok === true ? badge('ok', 'ok') : c.ok === false ? badge('failed', 'bad') : badge('info', '')}</div><div class="item-detail">${esc(c.detail || '')}</div></div>`).join('')}</div>
        <h4>Connections per process</h4>${conns.length ? generic(conns) : '<div class="empty">No connections listed</div>'}
        ${(r.notes || []).length ? `<h4>Notes</h4>${r.notes.map((n) => `<div class="hint">• ${esc(n)}</div>`).join('')}` : ''}
        <div id="netBaseOut"></div>`;
      $('netBase').onclick = (ev) => busy(ev.currentTarget, async () => { const b = await api('net_save_baseline'); $('netBaseOut').innerHTML = `<h4>Baseline saved</h4>${generic(b.baseline)}`; toast('Network baseline saved', 'ok'); });
    } catch (e) { $('netOut').innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  await paint();
}

async function toolSessions(pane) {
  const paint = async () => {
    loadingPane(pane);
    const list = await api('sessions');
    pane.innerHTML = `<h3>Sessions</h3><p class="sub">Every session bundles its tweaks, registry backups and quarantine sets. Rollback previews first and restores all of them together.</p><div class="toolbar"><button class="btn btn-ghost" id="sesReload">Reload</button></div>
      ${list.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Started</th><th>Tweaks</th><th>Registry</th><th>Quarantine</th><th>Plans</th><th></th></tr></thead><tbody>${list.map((s) => `<tr><td class="mono">${esc(s.id)}</td><td>${esc(s.started || s.started_unix || '')}</td><td>${(s.tweaks || []).length}</td><td>${(s.registry || []).length}</td><td>${(s.quarantine || []).length}</td><td>${(s.plans || []).length}</td><td class="actions"><button class="btn btn-sm sesShow" data-id="${esc(s.id)}">Show</button><button class="btn btn-sm btn-danger sesRb" data-id="${esc(s.id)}">Rollback</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No sessions recorded yet</div>'}<div id="sesOut"></div>`;
    $('sesReload').onclick = paint;
    pane.querySelectorAll('.sesShow').forEach((b) => b.onclick = () => busy(b, async () => { const s = await api('session_show', { id: b.dataset.id }); $('sesOut').innerHTML = `<h4>Session ${esc(s.id)}</h4>${generic(s)}`; }));
    pane.querySelectorAll('.sesRb').forEach((b) => b.onclick = async () => {
      const prev = await api('session_rollback', { id: b.dataset.id, preview: true }).catch((e) => ({ error: String(e) }));
      if (prev.error) return toast(prev.error, 'err');
      const ok = await confirmDialog(`Roll back session ${b.dataset.id}?`, `Preview:\n${(prev.steps || []).map((s) => `${s.ok ? '✓' : '✗'} ${s.kind || ''} ${s.name || ''} — ${s.detail || ''}`).join('\n') || JSON.stringify(prev).slice(0, 600)}\n\n${state.dry ? 'Dry run is on.' : 'Undone tweaks are restored newest first; quarantine sets are restored, never deleted.'}`, 'Roll back');
      if (!ok) return;
      busy(b, async () => { const rep = await api('session_rollback', { id: b.dataset.id, preview: false }); $('sesOut').innerHTML = `<h4>Rollback report</h4>${generic(rep)}`; toast(rep.ok ? 'Session rolled back' : 'Rollback finished with errors', rep.ok ? 'ok' : 'err'); });
    });
  };
  await paint();
}

async function toolSmart(pane) {
  const paint = async () => {
    loadingPane(pane);
    const r = await api('smart');
    pane.innerHTML = `<h3>Disk trend (SMART)</h3><p class="sub">Wear, temperature, reallocated sectors, media errors and power-on hours from smartctl (Linux/macOS) or Windows reliability counters. Warnings compare against the oldest stored sample.</p>
      <div class="toolbar"><button class="btn btn-primary" id="smartRec">Record sample</button><button class="btn btn-ghost" id="smartReload">Reload</button><span class="hint">${r.history_len || 0} stored sample(s)</span></div>
      <h4>Trends</h4>${(r.trends || []).length ? (r.trends || []).map((t) => `<div class="item ${t.warnings && t.warnings.length ? 'sev-medium' : ''}"><div class="item-title">${esc(t.model)} ${t.wear_pct != null ? badge('wear ' + t.wear_pct + '%', (t.wear_pct || 0) >= 80 ? 'bad' : 'ok') : ''}</div><div class="item-detail">wear first → last: ${t.wear_first != null ? t.wear_first + '%' : '—'} → ${t.wear_last != null ? t.wear_last + '%' : '—'} (${t.wear_delta >= 0 ? '+' : ''}${t.wear_delta}) · reallocated Δ ${t.reallocated_delta >= 0 ? '+' : ''}${t.reallocated_delta}${t.temp_c != null ? ' · ' + t.temp_c + ' °C' : ''}</div>${(t.warnings || []).map((w) => `<div class="item-action" style="color:var(--warn)">! ${esc(w)}</div>`).join('')}</div>`).join('') : '<div class="empty">No trend data yet</div>'}
      <h4>Current disks</h4>${generic(r.disks || [])}`;
    $('smartReload').onclick = paint;
    $('smartRec').onclick = (ev) => busy(ev.currentTarget, async () => { await api('smart_record'); toast('SMART sample recorded', 'ok'); paint(); });
  };
  await paint();
}

async function toolTreemap(pane) {
  pane.innerHTML = `<h3>Treemap</h3><p class="sub">Folders and files below a path as proportional blocks. Read-only.</p><div class="toolbar"><input class="input search" id="tmPath" value="${esc(state.sub.tmPath || '')}" placeholder="Folder (default: home)"><button class="btn btn-primary" id="tmGo">Map folder</button></div><div id="tmOut" class="skeleton"><span class="spinner"></span>Measuring folder sizes…</div>`;
  const colors = ['#7ea8e8', '#e0b278', '#96c88c', '#c79be8', '#e88a9b', '#7fd3d0', '#e8c95f'];
  const run = async () => {
    state.sub.tmPath = $('tmPath').value.trim();
    $('tmOut').innerHTML = '<div class="skeleton"><span class="spinner"></span>Measuring folder sizes…</div>';
    try {
      const r = await api('treemap', { path: state.sub.tmPath || '' });
      const entries = (r.entries || []).filter((e) => e.bytes > 0).slice(0, 60);
      const total = entries.reduce((n, e) => n + e.bytes, 0) || 1;
      $('tmOut').innerHTML = `<p class="hint mono">Path: ${esc(r.path)} · ${entries.length} biggest entries · total ${fmtBytes(total)}</p>
        <div class="treemap">${entries.map((e, i) => { const p = Math.max(1.4, (e.bytes / total) * 100); const bg = colors[i % colors.length]; return `<div class="tm-cell" style="flex:${p} 1 ${Math.max(90, p * 7)}px;background:${bg}" title="${esc(e.path || e.name)} — ${fmtBytes(e.bytes)}"><div>${esc(e.name)}</div><small>${fmtBytes(e.bytes)}</small></div>`; }).join('')}</div>
        <h4>Entries</h4><div class="table-wrap"><table><thead><tr><th>Name</th><th>Kind</th><th class="num">Size</th></tr></thead><tbody>${entries.map((e) => `<tr><td>${esc(e.name)}</td><td>${badge(e.kind || (e.dir ? 'folder' : 'file'), e.dir ? 'accent' : '')}</td><td class="num">${fmtBytes(e.bytes)}</td></tr>`).join('')}</tbody></table></div>`;
    } catch (e) { $('tmOut').innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  $('tmGo').onclick = run;
  $('tmPath').onkeydown = (e) => { if (e.key === 'Enter') run(); };
  await run();
}

async function toolPlans(pane) {
  const paint = async () => {
    loadingPane(pane);
    const plans = await api('plans');
    pane.innerHTML = `<h3>Broom Plan</h3><p class="sub">JSON care plans that bundle a clean tier, tweaks, Quick Free Up and a doctor check. Running previews every step first and needs confirmation.</p>
      <div class="stack">${(plans || []).map((p) => `<div class="item"><div class="spread"><div><div class="item-title">${esc(p.name)}</div><div class="item-detail">${esc((p.plan && p.plan.description) || '')}</div><div class="hint">clean: ${esc((p.plan && p.plan.clean) || 'none')} · tweaks: ${((p.plan && p.plan.tweaks) || []).length} · freeup: ${p.plan && p.plan.freeup ? 'yes' : 'no'} · doctor: ${p.plan && p.plan.doctor ? 'yes' : 'no'}</div></div><div class="row"><button class="btn btn-sm planShow" data-name="${esc(p.name)}">Preview</button><button class="btn btn-sm btn-primary planRun" data-name="${esc(p.name)}">Run</button></div></div></div>`).join('') || '<div class="empty">No plans</div>'}</div><div id="planOut"></div>`;
    pane.querySelectorAll('.planShow').forEach((b) => b.onclick = () => busy(b, async () => { const r = await api('plan_show', { name: b.dataset.name }); $('planOut').innerHTML = `<h4>Preview: ${esc(r.plan.name)}</h4>${generic(r.steps || [])}`; }));
    pane.querySelectorAll('.planRun').forEach((b) => b.onclick = async () => {
      const prev = await api('plan_show', { name: b.dataset.name }).catch((e) => ({ error: String(e) }));
      if (prev.error) return toast(prev.error, 'err');
      const ok = await confirmDialog(`Run plan ${b.dataset.name}?`, `${prev.plan.description}\n\nSteps:\n${(prev.steps || []).map((s) => `[${s.will_change ? 'change' : 'read-only'}] ${s.section}: ${s.title}`).join('\n')}\n\n${state.dry ? 'Dry run is on: nothing changes.' : 'Cleanups respect rules and backups.'}`, 'Run plan');
      if (!ok) return;
      busy(b, async () => { const r = await api('plan_run', { name: b.dataset.name }); $('planOut').innerHTML = `<h4>Plan report: ${esc(r.name)}</h4><pre class="out">${esc((r.lines || []).join('\n'))}</pre>`; toast(r.ok ? 'Plan finished' : 'Plan finished with errors', r.ok ? 'ok' : 'err'); });
    });
  };
  await paint();
}

// ---------------------------------------------------------------- standalone tabs
async function viewPlans() { return tabPlans(); }
async function tabPlans() {
  view.innerHTML = `<h2>Plans</h2><p class="sub">Broom Plan: preview and run JSON care plans (built-ins <span class="mono">weekly-care</span> and <span class="mono">disk-rescue</span>, plus own plans in <span class="mono">data_dir/Plans/</span>).</p><div id="plansRoot"><div class="skeleton"><span class="spinner"></span>Loading plans…</div></div>`;
  const root = $('plansRoot');
  const plans = await api('plans');
  root.innerHTML = `<div class="stack">${(plans || []).map((p) => `<div class="item"><div class="spread"><div><div class="item-title">${esc(p.name)}</div><div class="item-detail">${esc((p.plan && p.plan.description) || '')}</div><div class="hint">clean: ${esc((p.plan && p.plan.clean) || 'none')} · tweaks: ${((p.plan && p.plan.tweaks) || []).length} · freeup: ${p.plan && p.plan.freeup ? 'yes' : 'no'} · doctor: ${p.plan && p.plan.doctor ? 'yes' : 'no'}</div></div><div class="row"><button class="btn btn-sm planShow" data-name="${esc(p.name)}">Preview</button><button class="btn btn-sm btn-primary planRun" data-name="${esc(p.name)}">Run</button></div></div></div>`).join('') || '<div class="empty">No plans</div>'}</div><div id="planOut"></div>`;
  root.querySelectorAll('.planShow').forEach((b) => b.onclick = () => busy(b, async () => { const r = await api('plan_show', { name: b.dataset.name }); $('planOut').innerHTML = `<h3>Preview: ${esc(r.plan.name)}</h3>${generic(r.steps || [])}`; }));
  root.querySelectorAll('.planRun').forEach((b) => b.onclick = async () => {
    const prev = await api('plan_show', { name: b.dataset.name }).catch((e) => ({ error: String(e) }));
    if (prev.error) return toast(prev.error, 'err');
    const ok = await confirmDialog(`Run plan ${b.dataset.name}?`, `${prev.plan.description}\n\nSteps:\n${(prev.steps || []).map((s) => `[${s.will_change ? 'change' : 'read-only'}] ${s.section}: ${s.title}`).join('\n')}\n\n${state.dry ? 'Dry run is on: nothing changes.' : ''}`, 'Run plan');
    if (!ok) return;
    busy(b, async () => { const r = await api('plan_run', { name: b.dataset.name }); $('planOut').innerHTML = `<h3>Plan report: ${esc(r.name)}</h3><pre class="out">${esc((r.lines || []).join('\n'))}</pre>`; toast(r.ok ? 'Plan finished' : 'Plan finished with errors', r.ok ? 'ok' : 'err'); });
  });
}

async function viewTimeline() {
  const events = await api('timeline');
  view.innerHTML = `<h2>Activity timeline</h2><p class="sub">Everything Broom recorded so far — sessions, plans, tweaks, registry backups, quarantine sets and doctor snapshots — newest first, with rollback points.</p>
    <div class="table-wrap"><table><thead><tr><th>When</th><th>Kind</th><th>Title</th><th>Detail</th><th class="num">Size / score</th><th></th></tr></thead><tbody>${(events || []).map((e) => `<tr><td class="mono">${esc(e.at || '')}</td><td>${badge(e.kind, 'accent')}</td><td><div class="item-title">${esc(e.title)}</div></td><td>${esc(e.detail || '')}</td><td class="num">${e.bytes ? fmtBytes(e.bytes) : (e.score != null ? 'score ' + e.score : '')}</td><td class="actions">${e.rollback ? `<button class="btn btn-sm tlRb" data-id="${esc(e.rollback)}">Rollback</button>` : ''}</td></tr>`).join('') || '<tr><td colspan="6" class="empty">No activity recorded yet</td></tr>'}</tbody></table></div>`;
  view.querySelectorAll('.tlRb').forEach((b) => b.onclick = () => rollbackSession(b, b.dataset.id));
}
async function rollbackSession(btn, id) {
  const prev = await api('session_rollback', { id, preview: true }).catch((e) => ({ error: String(e) }));
  if (prev.error) return toast(prev.error, 'err');
  const ok = await confirmDialog(`Roll back session ${id}?`, `Preview:\n${(prev.steps || []).map((s) => `${s.ok ? '✓' : '✗'} ${s.kind || ''} ${s.name || ''}`).join('\n') || JSON.stringify(prev).slice(0, 500)}\n\n${state.dry ? 'Dry run is on.' : 'Restores tweaks, registry keys and quarantine files.'}`, 'Roll back');
  if (!ok) return;
  busy(btn, async () => { const rep = await api('session_rollback', { id, preview: false }); toast(rep.ok ? 'Session rolled back' : 'Rollback finished with errors', rep.ok ? 'ok' : 'err'); renderTab(); });
}

async function viewRules() {
  const r = await api('rules_get');
  view.innerHTML = `<h2>Rules</h2><p class="sub">Protected paths and min-age rules in <span class="mono">data_dir/rules.json</span>. Every clean run checks them before touching anything.</p>
    <div class="grid cols-2">
      <div class="card"><h5>Protected paths (${(r.protected || []).length})</h5>
        <div class="toolbar"><input class="input search" id="ruleProt" placeholder="Path to protect (file or folder)"><button class="btn btn-primary" id="ruleProtAdd">Protect</button></div>
        ${(r.protected || []).length ? (r.protected || []).map((p) => `<div class="spread" style="padding:6px 0;border-bottom:1px solid var(--border)"><span class="mono">${esc(p)}</span><button class="btn btn-sm btn-danger ruleRm" data-path="${esc(p)}">Remove</button></div>`).join('') : '<div class="empty">No protected paths</div>'}
      </div>
      <div class="card"><h5>Min-age rules (${(r.min_age || []).length})</h5>
        <div class="toolbar"><input class="input" id="ruleAgePath" placeholder="Path" style="flex:1"><input class="input" id="ruleAgeDays" type="number" min="1" value="7" style="width:80px" title="Days"><button class="btn btn-primary" id="ruleAgeAdd">Add</button></div>
        ${(r.min_age || []).length ? (r.min_age || []).map((a) => `<div class="spread" style="padding:6px 0;border-bottom:1px solid var(--border)"><span class="mono">${esc(a.path)} <span class="tag accent">≥ ${a.days} days</span></span><button class="btn btn-sm btn-danger ruleAgeRm" data-path="${esc(a.path)}">Remove</button></div>`).join('') : '<div class="empty">No min-age rules</div>'}
      </div>
    </div>`;
  $('ruleProtAdd').onclick = (ev) => busy(ev.currentTarget, async () => { await api('rules_add_protected', { path: $('ruleProt').value.trim() }); toast('Path protected', 'ok'); setTab('rules'); });
  $('ruleAgeAdd').onclick = (ev) => busy(ev.currentTarget, async () => { await api('rules_add_age', { path: $('ruleAgePath').value.trim(), days: Number($('ruleAgeDays').value) || 7 }); toast('Min-age rule added', 'ok'); setTab('rules'); });
  view.querySelectorAll('.ruleRm').forEach((b) => b.onclick = (ev) => busy(b, async () => { await api('rules_remove_protected', { path: b.dataset.path }); toast('Protection removed', 'ok'); setTab('rules'); }));
  view.querySelectorAll('.ruleAgeRm').forEach((b) => b.onclick = (ev) => busy(b, async () => { await api('rules_remove_age', { path: b.dataset.path }); toast('Min-age rule removed', 'ok'); setTab('rules'); }));
}

async function viewSchedule() {
  const s = await api('schedule_status');
  view.innerHTML = `<h2>Scheduled care</h2><p class="sub">Optional read-only analysis on a schedule (Windows Task Scheduler, systemd timers / cron, launchd). The scheduled task runs <span class="mono">broom --no-intro schedule run</span>, writes a report file and deletes nothing.</p>
    <div class="grid cols-2">
      <div class="card"><h5>Status</h5><dl class="kv"><dt>Installed</dt><dd>${badge(s.installed ? 'yes' : 'no', s.installed ? 'ok' : '')}</dd><dt>Schedule</dt><dd>${esc(s.flavor || 'none')}</dd><dt>Platform</dt><dd>${esc(s.platform || '')}</dd><dt>Detail</dt><dd>${esc(s.detail || '')}</dd></dl>
        <div class="toolbar" style="margin-top:12px"><button class="btn btn-primary" id="schWeekly">Install weekly (Sun 10:00)</button><button class="btn" id="schDaily">Install daily (10:00)</button><button class="btn btn-danger" id="schRemove" ${s.installed ? '' : 'disabled'}>Remove task</button><button class="btn btn-ghost" id="schRun">Run analysis now</button></div>
      </div>
      <div class="card"><h5>What it does</h5><p class="hint">The scheduled run is analysis only: clean preview, doctor check, history snapshot and a report file under <span class="mono">data_dir</span>. Nothing is deleted, no tweak is applied, no network is used.</p></div>
    </div><div id="schOut"></div>`;
  const act = (btn, fn) => busy(btn, async () => { const r = await fn(); toast(r.message || 'Done', 'ok'); setTab('schedule'); });
  $('schWeekly').onclick = (ev) => act(ev.currentTarget, () => api('schedule_install', { flavor: 'weekly' }));
  $('schDaily').onclick = (ev) => act(ev.currentTarget, () => api('schedule_install', { flavor: 'daily' }));
  $('schRemove').onclick = async (ev) => {
    const ok = await confirmDialog('Remove scheduled task?', 'Removes the Broom analysis task from your scheduler. Reports already written stay.', 'Remove');
    if (ok) act(ev.currentTarget, () => api('schedule_remove'));
  };
  $('schRun').onclick = (ev) => busy(ev.currentTarget, async () => { const r = await api('schedule_run'); $('schOut').innerHTML = `<h3>Run output</h3><pre class="out">${esc(r.message || '')}</pre>`; toast('Analysis finished', 'ok'); });
}

async function viewProfiles() {
  const data = await api('profiles_list');
  const sys = data.system || [];
  view.innerHTML = `<h2>Profiles</h2><p class="sub">Built-in system profiles set a theme, clean tier and matching tweaks. The portable profile carries settings, theme, rules and applied tweak ids to another PC.</p>
    <div class="grid cols-3">${sys.map((p) => `<div class="card"><h5>${esc(p.name)} ${badge(p.theme, 'accent')}</h5><div class="item-detail">${esc(p.description)}</div><div class="hint" style="margin-top:6px">clean: ${esc(p.clean)} · tweaks: ${p.tweaks.length}</div><div class="hint mono" style="margin-top:6px;overflow-wrap:anywhere">${esc(p.tweaks.join(', '))}</div><div class="toolbar" style="margin-top:10px"><button class="btn btn-sm profShow" data-key="${esc(p.key)}">Preview</button><button class="btn btn-sm btn-primary profApply" data-key="${esc(p.key)}">Apply</button></div></div>`).join('')}</div>
    <div id="profOut"></div>
    <h3>Portable profile</h3>
    <div class="grid cols-2">
      <div class="card"><h5>Export current profile</h5><textarea class="input" id="profExport" readonly>${esc(JSON.stringify(data.portable || {}, null, 2))}</textarea><div class="toolbar" style="margin-top:8px"><button class="btn" id="profCopy">Copy JSON</button></div></div>
      <div class="card"><h5>Import profile JSON</h5><textarea class="input" id="profImport" placeholder="Paste a Broom profile JSON here…"></textarea><div class="toolbar" style="margin-top:8px"><button class="btn" id="profPreview">Preview import</button><button class="btn btn-primary" id="profApplyImport">Import and apply</button></div></div>
    </div>`;
  view.querySelectorAll('.profShow').forEach((b) => b.onclick = () => busy(b, async () => { const r = await api('profile_show', { key: b.dataset.key }); $('profOut').innerHTML = `<h3>Preview: ${esc(r.name)}</h3><div class="item">${(r.lines || []).map((l) => `<div>${esc(l)}</div>`).join('')}</div>`; }));
  view.querySelectorAll('.profApply').forEach((b) => b.onclick = async () => {
    const ok = await confirmDialog(`Apply profile ${b.dataset.key}?`, `Applies the profile theme, clean tier and matching tweaks.${state.dry ? '\nDry run is on: nothing changes.' : ''}`, 'Apply profile');
    if (!ok) return;
    busy(b, async () => { const r = await api('profile_apply', { key: b.dataset.key }); $('profOut').innerHTML = `<h3>Result</h3><div class="item">${(r.lines || []).map((l) => `<div>${esc(l)}</div>`).join('')}</div>`; toast('Profile applied', 'ok'); });
  });
  $('profCopy').onclick = () => { $('profExport').select(); document.execCommand('copy'); toast('Profile JSON copied', 'ok'); };
  $('profPreview').onclick = (ev) => busy(ev.currentTarget, async () => { const rep = await api('profile_import', { text: $('profImport').value, apply: false }); $('profOut').innerHTML = `<h3>Import preview</h3>${generic(rep)}`; });
  $('profApplyImport').onclick = async (ev) => {
    const ok = await confirmDialog('Import and apply profile?', `Settings, rules and known tweaks from the pasted profile are applied.${state.dry ? '\nDry run is on.' : ''}`, 'Import and apply');
    if (!ok) return;
    busy(ev.currentTarget, async () => { const rep = await api('profile_import', { text: $('profImport').value, apply: true }); $('profOut').innerHTML = `<h3>Import result</h3>${generic(rep)}`; toast('Profile imported', 'ok'); });
  };
}

async function viewReport() {
  const s = await api('settings_get');
  view.innerHTML = `<h2>Report</h2><p class="sub">Issue-ready support report (home folder, user name, host name and data folder path are redacted). Markdown for GitHub issues, or a self-contained HTML card in the TUI look.</p>
    <div class="toolbar"><select class="input" id="repFmt"><option value="markdown">Markdown</option><option value="html">HTML report card</option></select><select class="input" id="repTheme">${THEME_KEYS.map((k) => `<option value="${k}" ${k === (s.report_theme || 'slate') ? 'selected' : ''}>${k}</option>`).join('')}</select><button class="btn btn-primary" id="repGo">Generate report</button><button class="btn" id="repCopy" disabled>Copy</button></div>
    <div id="repOut"></div>`;
  let current = '';
  $('repGo').onclick = (ev) => busy(ev.currentTarget, async () => {
    const fmt = $('repFmt').value;
    const r = await api('report', { format: fmt, theme: $('repTheme').value });
    current = r.text || '';
    $('repCopy').disabled = false;
    if (fmt === 'html') {
      $('repOut').innerHTML = `<iframe class="report-frame" id="repFrame" sandbox="allow-same-origin"></iframe>`;
      $('repFrame').srcdoc = current;
    } else {
      $('repOut').innerHTML = `<pre class="out" id="repPre" style="max-height:560px"></pre>`;
      $('repPre').textContent = current;
    }
    toast('Report generated', 'ok');
  });
  $('repCopy').onclick = () => { navigator.clipboard.writeText(current).then(() => toast('Copied', 'ok'), () => toast('Copy failed', 'err')); };
  $('repGo').click();
}

async function viewSettings() {
  const s = await api('settings_get');
  const about = await api('about');
  state.settings = s;
  applyPalette(s.theme || 'slate');
  const keys = [['intro', 'Boot intro (TUI)'], ['animations', 'Animations (TUI)'], ['confetti', 'Confetti (TUI)'], ['mouse', 'Mouse (TUI)'], ['palette', 'Command palette (TUI)']];
  view.innerHTML = `<h2>Settings &amp; About</h2><p class="sub">Settings are shared with the CLI/TUI (<span class="mono">settings.json</span>). The theme changes both the terminal UI and this window.</p>
    <div class="grid cols-2">
      <div class="card"><h5>Settings</h5>
        ${keys.map(([k, label]) => `<div class="spread" style="padding:7px 0;border-bottom:1px solid var(--border)"><span>${esc(label)}</span><button class="btn btn-sm setToggle ${s[k] ? 'btn-primary' : ''}" data-key="${k}" data-on="${s[k] ? 0 : 1}">${s[k] ? 'on' : 'off'}</button></div>`).join('')}
        <div class="spread" style="padding:9px 0 0"><span>Theme (TUI + desktop)</span><select class="input" id="setTheme">${THEME_KEYS.map((k) => `<option value="${k}" ${s.theme === k ? 'selected' : ''}>${k}</option>`).join('')}</select></div>
        <div class="spread" style="padding:9px 0 0"><span>Report card theme</span><select class="input" id="setRepTheme">${THEME_KEYS.map((k) => `<option value="${k}" ${s.report_theme === k ? 'selected' : ''}>${k}</option>`).join('')}</select></div>
      </div>
      <div class="card"><h5>About Broom</h5><dl class="kv">
        <dt>Version</dt><dd>${esc((state.app && state.app.version) || '')}</dd>
        <dt>OS / arch</dt><dd>${esc(((state.app && state.app.os) || '') + ' · ' + ((state.app && state.app.arch) || ''))}</dd>
        <dt>Data folder</dt><dd class="mono">${esc((state.app && state.app.data_dir) || '')}</dd>
        <dt>Administrator</dt><dd>${state.app && state.app.admin ? 'yes' : 'no'}</dd>
        <dt>Author</dt><dd>${esc(((about.author && about.author.name) || 'Philipp Paulik') + ' · @' + ((about.author && about.author.handle) || 'philppplik'))}</dd>
        <dt>Repository</dt><dd class="mono">https://github.com/philppplik/broom</dd>
        <dt>Licence</dt><dd>MIT</dd></dl>
        <div class="toolbar" style="margin-top:12px"><button class="btn" id="updCheck">Check for updates</button><button class="btn btn-ghost" id="openData2">Open data folder</button></div>
        <div id="updOut"></div>
      </div>
    </div>
    <h3>About text</h3><div id="aboutText" class="item"></div>`;
  $('aboutText').textContent = (about.text || JSON.stringify(about, null, 2)).slice(0, 4000);
  view.querySelectorAll('.setToggle').forEach((b) => b.onclick = () => busy(b, async () => { await api('settings_set', { key: b.dataset.key, on: b.dataset.on === '1' }); toast('Setting saved', 'ok'); setTab('settings'); }));
  $('setTheme').onchange = (ev) => busy(null, async () => { const r = await api('settings_theme', { theme: ev.target.value }); applyPalette(r.theme); toast('Theme: ' + r.theme, 'ok'); });
  $('setRepTheme').onchange = (ev) => busy(null, async () => { await api('settings_report_theme', { theme: ev.target.value }); toast('Report theme saved', 'ok'); });
  $('openData2').onclick = () => api('open_data_dir');
  $('updCheck').onclick = (ev) => busy(ev.currentTarget, async () => {
    try { const r = await api('update_check'); const c = r.check || {}; $('updOut').innerHTML = c.newer ? `<div class="item sev-medium" style="margin-top:10px">New version available: <b>${esc(c.latest)}</b> (current ${esc(c.current)})<div class="hint">${esc(c.release_url || '')}</div></div>` : `<div class="item sev-ok" style="margin-top:10px">Broom is current (${esc(c.current || '')}).</div>`; }
    catch (e) { $('updOut').innerHTML = `<div class="item sev-high" style="margin-top:10px">Update check failed: ${esc(e)}</div>`; }
  });
}

// ---------------------------------------------------------------- init
async function init() {
  $('boot').classList.remove('hidden');
  try {
    state.app = await api('state');
    state.settings = state.app.settings || {};
    state.dry = !!state.app.dry_run;
    applyPalette(state.settings.theme || 'slate');
    $('brandSub').textContent = 'v' + state.app.version;
    $('brandSub').classList.add('mono');
    $('osTag').textContent = (state.app.os || '') + ' · ' + (state.app.arch || '');
    $('verTag').textContent = 'v' + state.app.version;
    $('adminLine').textContent = state.app.admin ? 'Running as administrator' : 'Standard user rights (some items need admin)';
    updateDryUI();
    renderNav();
    $('dryToggle').onclick = async () => {
      state.dry = !state.dry;
      try { const r = await api('set_dry_run', { on: state.dry }); state.dry = !!r.dry_run; } catch (e) { toast(String(e), 'err'); }
      updateDryUI();
      toast(state.dry ? 'Dry run ON: actions only report what they would do' : 'Dry run OFF: actions change the system', state.dry ? '' : 'err');
    };
    $('openData').onclick = () => api('open_data_dir');
    $('refreshBtn').onclick = () => { state.dashData = null; state.dashExtra = null; state.dashExtraAt = 0; renderTab(); };
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !$('modal').classList.contains('hidden')) $('modalCancel').click();
      if (e.key === 'F2' && !/INPUT|TEXTAREA|SELECT/.test((e.target && e.target.tagName) || '')) { e.preventDefault(); $('dryToggle').click(); }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') { e.preventDefault(); renderTab(); }
    });
    $('boot').classList.add('hidden');
    setTab('overview');
  } catch (e) {
    $('boot').classList.add('hidden');
    view.innerHTML = `<div class="card sev-high"><div class="item-title">Broom could not start</div><div class="item-detail">${esc(String(e && e.message ? e.message : e))}</div><div class="hint" style="margin-top:8px">Start the desktop app through Tauri (dev: cargo run in app/src-tauri). Opening index.html directly in a browser has no backend.</div></div>`;
  }
}
function updateDryUI() {
  $('dryToggle').classList.toggle('on', state.dry);
  $('dryState').textContent = state.dry ? 'ON' : 'off';
  $('dryState').className = 'tag ' + (state.dry ? 'warn' : '');
}
document.addEventListener('DOMContentLoaded', init);
