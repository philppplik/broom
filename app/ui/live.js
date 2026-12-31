/* Broom desktop: Overview dashboard and the live Monitor tab (in-place updates, live canvas charts). */
'use strict';

function clampPct(v) {
  v = Number(v || 0);
  if (!isFinite(v)) return 0;
  return Math.max(0, Math.min(100, v));
}
async function fetchDashboard() { return api('dashboard'); }
async function loadExtra(gen) {
  try {
    const ex = await api('dashboard_extra');
    if (!alive(gen)) return;
    state.dashExtra = ex;
    state.dashExtraAt = Date.now();
    if ($('ovRoot')) updateOverview();
    if ($('monRoot')) updateMonitor();
  } catch (_) { /* next poll retries */ }
}
function chartCard(p, kind, title, colorVar, big) {
  const id = p + kind;
  return `<div class="chart-card">
    <div class="chart-head">
      <div class="chart-title"><i class="chart-dot" style="background:var(${colorVar})"></i>${esc(title)}</div>
      <div class="chart-val"><span id="${id}Val">–</span><small>%</small></div>
    </div>
    <div class="chart-wrap${big ? ' big' : ''}"><canvas class="chart-canvas" id="${id}Canvas" role="img" aria-label="${esc(title)} live chart"></canvas></div>
    <div class="chart-foot" id="${id}Foot"></div>
  </div>`;
}
function mountCharts(p) {
  state.charts.push(new LiveChart($(p + 'CpuCanvas'), { source: () => state.hist.cpu, colorVar: '--accent', max: 100, unit: '%' }));
  state.charts.push(new LiveChart($(p + 'MemCanvas'), { source: () => state.hist.mem, colorVar: '--accent2', max: 100, unit: '%' }));
}
function diskRowsHTML(disks) {
  return disks.length ? disks.map((dk) => {
    const p = dk.total ? clampPct((dk.used / dk.total) * 100) : 0;
    return `<tr><td class="mono">${esc(dk.mount)}</td><td class="num">${fmtBytes(dk.used)}</td><td class="num">${fmtBytes(dk.free)}</td><td class="num">${fmtBytes(dk.total)}</td><td>${bar(p)}<span class="hint">${p.toFixed(0)}%</span></td></tr>`;
  }).join('') : '<tr><td colspan="5" class="empty">No disks reported</td></tr>';
}
function netLines(lines, emptyText) {
  const list = (lines || []).map((l) => `<div>${esc(l)}</div>`).join('');
  return `<div class="mono" style="font-size:12px">${list || `<span class="dim">${esc(emptyText)}</span>`}</div>`;
}
function animBar(pct) {
  return `<div class="bar ${pctClass(pct)}"><i style="width:${clampPct(pct)}%"></i></div>`;
}

// ---------------------------------------------------------------- overview
async function viewOverview(gen = state.gen) {
  if (state.dashTimer) { clearTimeout(state.dashTimer); state.dashTimer = null; }
  if (!state.dashData) {
    loading('dashboard', 'Reading system state…');
    const d = await fetchDashboard();
    if (!alive(gen)) return;
    state.dashData = d;
    recordSample(d.monitor || {});
  }
  buildOverview();
  updateOverview();
  if (!state.dashExtra) loadExtra(gen);
  const tick = async () => {
    if (!alive(gen) || state.tab !== 'overview') { state.dashTimer = null; return; }
    try {
      const d = await fetchDashboard();
      if (!alive(gen) || state.tab !== 'overview' || !$('ovRoot')) return;
      state.dashData = d;
      recordSample(d.monitor || {});
      updateOverview();
      if (!state.dashExtra || Date.now() - (state.dashExtraAt || 0) > 15000) loadExtra(gen);
    } catch (_) { /* next tick retries */ }
    if (alive(gen) && state.tab === 'overview') state.dashTimer = setTimeout(tick, 2000);
  };
  state.dashTimer = setTimeout(tick, 2000);
}
function buildOverview() {
  view.innerHTML = `<div id="ovRoot">
    <div class="spread"><div><h2>Dashboard</h2><p class="sub">Live system state — CPU, RAM, battery, disks and network. Read-only, refreshed every 2 seconds.</p></div>
      <div class="row"><button class="btn btn-ghost" id="dashScanDoc">${ico('stethoscope')}Doctor scan</button><button class="btn" id="dashRefresh">${ico('refresh-cw')}Refresh now</button></div></div>
    <div class="grid cols-2">
      ${chartCard('ov', 'Cpu', 'CPU load', '--accent')}
      ${chartCard('ov', 'Mem', 'Memory use', '--accent2')}
    </div>
    <div class="grid cols-4" style="margin-top:12px">
      <div class="stat"><div class="label">CPU</div><div class="value" id="ovTCpu">–</div><div class="note" id="ovTCpuN"></div><div class="bar" id="ovTCpuB"><i style="width:0%"></i></div></div>
      <div class="stat"><div class="label">Memory</div><div class="value" id="ovTMem">–</div><div class="note" id="ovTMemN"></div><div class="bar" id="ovTMemB"><i style="width:0%"></i></div></div>
      <div class="stat"><div class="label">Battery</div><div class="value" id="ovTBat">–</div><div class="note" id="ovTBatN"></div><div class="bar" id="ovTBatB"><i style="width:0%"></i></div></div>
      <div class="stat"><div class="label">Uptime</div><div class="value" id="ovTUp">–</div><div class="note" id="ovTUpN"></div></div>
    </div>
    <h3>Disks</h3>
    <div class="table-wrap"><table><thead><tr><th>Mount</th><th class="num">Used</th><th class="num">Free</th><th class="num">Total</th><th style="width:180px">Use</th></tr></thead><tbody id="ovDisks"></tbody></table></div>
    <div class="grid cols-2" style="margin-top:16px">
      <div class="card"><h5>Top processes by memory</h5><div id="ovTop"></div></div>
      <div class="card"><h5>Network &amp; SMART</h5><div id="ovNet"></div></div>
    </div>
    <h3>System &amp; security</h3>
    <div class="grid cols-2">
      <div class="card"><h5>Hardware</h5><div id="ovHw"></div></div>
      <div class="card"><h5>Security status <span id="ovSecTag"></span></h5><div id="ovSec"></div></div>
    </div>
  </div>`;
  on('dashScanDoc', 'onclick', () => setTab('doctor'));
  on('dashRefresh', 'onclick', () => { state.dashData = null; state.dashExtra = null; state.dashExtraAt = 0; setTab('overview'); });
  mountCharts('ov');
}
function updateOverview() {
  if (!$('ovRoot') || !state.dashData) return;
  const d = Object.assign({}, state.dashData, state.dashExtra || {});
  const m = d.monitor || {};
  const hw = d.hardware || {};
  const extraReady = !!state.dashExtra;
  const cpu = clampPct(m.cpu_percent);
  const memPct = m.mem_total ? clampPct((m.mem_used / m.mem_total) * 100) : 0;
  const bat = d.battery_live && d.battery_live.percent != null ? d.battery_live : null;
  const batHealth = hw.battery && hw.battery.design_mwh ? Math.min(100, (hw.battery.full_mwh / hw.battery.design_mwh) * 100) : null;

  setText('ovCpuVal', cpu.toFixed(1));
  setText('ovMemVal', memPct.toFixed(1));
  setHTML('ovCpuFoot', chartFootHTML(seriesStats(state.hist.cpu), '--accent'));
  setHTML('ovMemFoot', chartFootHTML(seriesStats(state.hist.mem), '--accent2') + `<span>${fmtBytes(m.mem_used)} / ${fmtBytes(m.mem_total)}</span>`);

  setText('ovTCpu', cpu.toFixed(1) + '%');
  setText('ovTCpuN', (hw.cpu || 'CPU') + (hw.cores ? ` · ${hw.cores} cores` : ''));
  setBar('ovTCpuB', cpu);
  setText('ovTMem', fmtBytes(m.mem_used));
  setText('ovTMemN', `of ${fmtBytes(m.mem_total)} · ${fmtBytes(m.mem_available)} free`);
  setBar('ovTMemB', memPct);
  setText('ovTBat', bat ? bat.percent + '%' : (extraReady ? (batHealth != null ? '—' : 'n/a') : '…'));
  setText('ovTBatN', (bat ? String(bat.status || '') : (extraReady ? (hw.is_laptop ? 'desktop / no live level' : 'AC powered') : 'reading battery…')) + (batHealth != null ? ` · health ${batHealth.toFixed(0)}%` : ''));
  setBar('ovTBatB', bat ? bat.percent : 0);
  setText('ovTUp', extraReady ? fmtUptime(hw.uptime_secs) : '…');
  setText('ovTUpN', extraReady ? `${hw.is_laptop ? 'Laptop' : 'Desktop'} · ${hw.manufacturer || ''} ${hw.model || ''}`.trim() : 'reading system details…');

  setHTML('ovDisks', diskRowsHTML(m.disks || []));
  const top = (m.top || []).slice(0, 8);
  setHTML('ovTop', top.length ? `<div class="table-wrap"><table><thead><tr><th>Process</th><th class="num">PID</th><th class="num">RAM</th></tr></thead><tbody>${top.map((p) => `<tr><td>${esc(p.name)}</td><td class="num">${esc(p.pid)}</td><td class="num">${fmtBytes(p.bytes)}</td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No process data</div>');
  setHTML('ovNet', netLines(m.net, 'no network samples yet') + '<div style="height:8px"></div>' + netLines(m.smart, 'no SMART data yet'));

  setHTML('ovHw', extraReady ? `<dl class="kv">
      <dt>OS</dt><dd>${esc(hw.os || d.os || '')}</dd>
      <dt>Architecture</dt><dd>${esc(hw.arch || d.arch || '')}</dd>
      <dt>CPU</dt><dd>${esc(hw.cpu || 'unknown')}</dd>
      <dt>RAM</dt><dd>${fmtBytes(hw.ram_total || 0)}${hw.ram_speed ? ` · rated ${hw.ram_speed[0]} MHz / running ${hw.ram_speed[1]} MHz` : ''}</dd>
      <dt>GPU</dt><dd>${esc((hw.gpus || []).join(', ') || 'unknown')}</dd>
      <dt>Firmware</dt><dd>${esc(hw.firmware || 'unknown')}</dd>
      <dt>Battery</dt><dd>${hw.battery ? `${(hw.battery.full_mwh / 1000).toFixed(1)} Wh of ${(hw.battery.design_mwh / 1000).toFixed(1)} Wh design` : 'none'}${batHealth != null ? ` · health ${batHealth.toFixed(0)}%` : ''}</dd>
    </dl>` : `<div class="skel-note" style="margin-bottom:8px"><span class="spinner"></span>Reading hardware details…</div><div class="skel"><div class="sk sk-row short"></div><div class="sk sk-row mid"></div><div class="sk sk-row narrow"></div><div class="sk sk-row short"></div></div>`);

  const sec = d.security || {};
  const secRows = sec.rows || [];
  setHTML('ovSecTag', extraReady ? badge(sec.source || 'system', 'accent') : '');
  setHTML('ovSec', !extraReady
    ? `<div class="skel-note" style="margin-bottom:8px"><span class="spinner"></span>Reading security status…</div><div class="skel"><div class="sk sk-row mid"></div><div class="sk sk-row short"></div><div class="sk sk-row"></div></div>`
    : (secRows.length
      ? `<div class="table-wrap"><table><thead><tr><th>Check</th><th>Status</th><th>Detail</th></tr></thead><tbody>${secRows.map((r) => `<tr><td>${esc(r.label || r.name || '')}</td><td>${badge(r.state || r.status || (r.ok ? 'ok' : 'unknown'), r.ok === true ? 'ok' : r.ok === false ? 'bad' : '')}</td><td>${esc(r.detail || '')}</td></tr>`).join('')}</tbody></table></div>`
      : `<div class="dim">${esc(JSON.stringify(sec).slice(0, 400) || 'no security data')}</div>`));
}

// ---------------------------------------------------------------- monitor
async function viewMonitor(gen = state.gen) {
  if (state.monitorTimer) { clearTimeout(state.monitorTimer); state.monitorTimer = null; }
  if (!state.dashData) {
    loading('monitor', 'Sampling…');
    const d = await fetchDashboard();
    if (!alive(gen)) return;
    state.dashData = d;
    recordSample(d.monitor || {});
  }
  buildMonitor();
  updateMonitor();
  if (!state.dashExtra) loadExtra(gen);
  const tick = async () => {
    if (!alive(gen) || state.tab !== 'monitor') { state.monitorTimer = null; return; }
    try {
      const d = await fetchDashboard();
      if (!alive(gen) || state.tab !== 'monitor' || !$('monRoot')) return;
      state.dashData = d;
      recordSample(d.monitor || {});
      updateMonitor();
      if (!state.dashExtra || Date.now() - (state.dashExtraAt || 0) > 15000) loadExtra(gen);
    } catch (_) { /* next tick retries */ }
    if (alive(gen) && state.tab === 'monitor') state.monitorTimer = setTimeout(tick, 1500);
  };
  state.monitorTimer = setTimeout(tick, 1500);
}
function buildMonitor() {
  view.innerHTML = `<div id="monRoot">
    <div class="spread"><div><h2>Live Monitor</h2><p class="sub">Same read-only snapshot as <span class="mono">broom monitor --once</span>, sampled live every 1.5 seconds.</p></div>
      <div class="row"><button class="btn btn-ghost" id="monRefresh">${ico('refresh-cw')}Refresh now</button></div></div>
    <div class="grid cols-2">
      ${chartCard('mn', 'Cpu', 'CPU load', '--accent', true)}
      ${chartCard('mn', 'Mem', 'Memory use', '--accent2', true)}
    </div>
    <div class="grid cols-4" style="margin-top:12px">
      <div class="stat"><div class="label">CPU</div><div class="value" id="mnTCpu">–</div><div class="note" id="mnTCpuN"></div><div class="bar" id="mnTCpuB"><i style="width:0%"></i></div></div>
      <div class="stat"><div class="label">RAM used</div><div class="value" id="mnTMem">–</div><div class="note" id="mnTMemN"></div><div class="bar" id="mnTMemB"><i style="width:0%"></i></div></div>
      <div class="stat"><div class="label">RAM available</div><div class="value" id="mnTAvail">–</div><div class="note" id="mnTAvailN"></div></div>
      <div class="stat"><div class="label">Battery</div><div class="value" id="mnTBat">–</div><div class="note" id="mnTBatN"></div></div>
    </div>
    <h3>Processes</h3>
    <div class="card" style="padding:0;overflow:hidden">
      <div class="table-wrap" style="border:0;border-radius:0"><table><thead id="mnProcHead"></thead><tbody id="mnProcBody"></tbody></table></div>
    </div>
    <p class="hint" style="margin-top:6px" id="mnProcNote"></p>
    <h3>Disks</h3>
    <div class="table-wrap"><table><thead><tr><th>Mount</th><th class="num">Used</th><th class="num">Free</th><th class="num">Total</th><th style="width:180px">Use</th></tr></thead><tbody id="mnDisks"></tbody></table></div>
    <div class="grid cols-2" style="margin-top:16px">
      <div class="card"><h5>Network</h5><div id="mnNet"></div></div>
      <div class="card"><h5>SMART / disk health</h5><div id="mnSmart"></div></div>
    </div>
  </div>`;
  on('monRefresh', 'onclick', () => { state.dashData = null; setTab('monitor'); });
  mountCharts('mn');
}
function updateMonitor() {
  if (!$('monRoot') || !state.dashData) return;
  const d = Object.assign({}, state.dashData, state.dashExtra || {});
  const m = d.monitor || {};
  const cpu = clampPct(m.cpu_percent);
  const memPct = m.mem_total ? clampPct((m.mem_used / m.mem_total) * 100) : 0;
  const bat = d.battery_live && d.battery_live.percent != null ? d.battery_live : null;

  setText('mnCpuVal', cpu.toFixed(1));
  setText('mnMemVal', memPct.toFixed(1));
  setHTML('mnCpuFoot', chartFootHTML(seriesStats(state.hist.cpu), '--accent'));
  setHTML('mnMemFoot', chartFootHTML(seriesStats(state.hist.mem), '--accent2') + `<span>${fmtBytes(m.mem_used)} / ${fmtBytes(m.mem_total)}</span>`);
  setText('mnTCpu', cpu.toFixed(1) + '%');
  setText('mnTCpuN', d.loadavg ? `load average ${d.loadavg}` : 'sampled live');
  setBar('mnTCpuB', cpu);
  setText('mnTMem', fmtBytes(m.mem_used));
  setText('mnTMemN', `of ${fmtBytes(m.mem_total)}`);
  setBar('mnTMemB', memPct);
  setText('mnTAvail', fmtBytes(m.mem_available));
  setText('mnTAvailN', `${(100 - memPct).toFixed(1)}% of RAM free`);
  setText('mnTBat', bat ? bat.percent + '%' : 'n/a');
  setText('mnTBatN', bat ? String(bat.status || '') : 'AC powered / no battery');

  const top = (m.top || []).slice(0, 12);
  const hasCpu = top.some((p) => p.cpu != null);
  setHTML('mnProcHead', `<tr><th>Process</th><th class="num">PID</th><th class="num">Memory</th><th>Share of RAM</th>${hasCpu ? '<th class="num">CPU</th>' : ''}</tr>`);
  const tbody = $('mnProcBody');
  if (tbody) {
    const rows = top.map((p) => ({ key: String(p.pid) + ':' + p.name, name: String(p.name == null ? '' : p.name), pid: p.pid, bytes: Number(p.bytes || 0), cpu: p.cpu }));
    const maxBytes = Math.max(1, ...rows.map((r) => r.bytes));
    const existing = new Map();
    Array.from(tbody.children).forEach((tr) => existing.set(tr.dataset.key, tr));
    const keep = new Set(rows.map((r) => r.key));
    Array.from(tbody.children).forEach((tr) => { if (!keep.has(tr.dataset.key)) tr.remove(); });
    rows.forEach((r, idx) => {
      let tr = existing.get(r.key);
      if (!tr) {
        tr = document.createElement('tr');
        tr.dataset.key = r.key;
        tr.innerHTML = `<td data-label="Process"><span class="pname"><i class="dotp" style="background:var(--accent)"></i><span class="item-title"></span></span></td><td class="num" data-label="PID"></td><td class="num" data-label="Memory"></td><td data-label="Share of RAM"><span class="pbar"><span><i></i></span><span class="mono"></span></span></td><td class="num" data-label="CPU"></td>`;
      }
      const tds = tr.children;
      const nameEl = tds[0].querySelector('.item-title');
      if (nameEl && nameEl.textContent !== r.name) nameEl.textContent = r.name;
      if (tds[1].textContent !== String(r.pid)) tds[1].textContent = String(r.pid);
      if (tds[2].textContent !== fmtBytes(r.bytes)) tds[2].textContent = fmtBytes(r.bytes);
      const pbar = tds[3].querySelector('.pbar');
      if (pbar) {
        const fill = pbar.children[0].firstElementChild;
        if (fill) fill.style.width = Math.max(2, (r.bytes / maxBytes) * 100).toFixed(1) + '%';
        const txt = pbar.children[1];
        const share = m.mem_total ? (r.bytes / m.mem_total) * 100 : 0;
        const label = share.toFixed(1) + '%';
        if (txt && txt.textContent !== label) txt.textContent = label;
      }
      const cpuTxt = r.cpu != null ? Number(r.cpu).toFixed(1) + '%' : '—';
      if (tds[4]) {
        tds[4].style.display = hasCpu ? '' : 'none';
        if (hasCpu && tds[4].textContent !== cpuTxt) tds[4].textContent = cpuTxt;
      }
      const cur = tbody.children[idx];
      if (cur !== tr) tbody.insertBefore(tr, cur || null);
    });
  }
  setText('mnProcNote', top.length ? `${top.length} largest process${top.length === 1 ? '' : 'es'} by memory · list refreshes live` : 'No process data reported');

  setHTML('mnDisks', diskRowsHTML(m.disks || []));
  setHTML('mnNet', netLines(m.net, 'no data yet'));
  setHTML('mnSmart', netLines(m.smart, 'no data yet'));
}
