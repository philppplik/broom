/* Broom desktop: Tools tab and its twelve helpers. */
'use strict';

const TOOLS = [
  ['tree', 'Disk tree', 'Biggest folders and files', 'folder-tree'],
  ['dupes', 'Duplicates', 'Identical files by size + SHA-256', 'copy'],
  ['locks', 'File locks', 'Which process holds a path', 'lock'],
  ['manifest', 'Manifest', 'Export / restore installed catalog apps', 'file-json'],
  ['updates', 'Update radar', 'Outdated apps from package managers', 'refresh-cw'],
  ['boot', 'Boot', 'Boot times, autostart and advice', 'power'],
  ['history', 'History', 'Doctor snapshots and trends', 'history'],
  ['net', 'Network', 'Gateway, DNS, internet and connections', 'wifi'],
  ['sessions', 'Sessions', 'Rollback whole Broom sessions', 'rotate-ccw'],
  ['smart', 'Disk trend', 'SMART wear, temperature and errors', 'hard-drive'],
  ['treemap', 'Treemap', 'Storage map as blocks', 'layout-grid'],
  ['plans', 'Plans', 'Broom Plan: preview and run', 'list-checks'],
];
function paneSkeleton(note) {
  const rows = ['', ' short', ' mid', ' narrow', '', ' mid'];
  return `${note ? `<div class="skel-note" style="margin-bottom:10px"><span class="spinner"></span>${esc(note)}</div>` : ''}<div class="skel"><div class="sk sk-title"></div><div class="sk sk-toolbar"></div><div class="sk-table">${rows.map((w) => `<div class="sk sk-row${w}"></div>`).join('')}</div></div>`;
}
function loadingPane(pane, msg = 'Loading…') {
  if (!pane || !pane.isConnected) return;
  pane.innerHTML = paneSkeleton(msg);
}
async function viewTools(gen = state.gen) {
  const tool = state.tool;
  view.innerHTML = `<h2>Tools</h2><p class="sub">Twelve read-first helpers — same modules and JSON data as the CLI commands and TUI Tools tab.</p>
    <div class="tools-layout">
      <div class="tool-list" id="toolList">${TOOLS.map(([id, label, desc, icon]) => `<button type="button" data-t="${id}" class="${tool === id ? 'active' : ''}" title="${esc(desc)}">${ico(icon)}<span>${esc(label)}</span></button>`).join('')}</div>
      <div class="tool-pane" id="toolPane"></div>
    </div>`;
  const pane = $('toolPane');
  if (!pane) return;
  view.querySelectorAll('#toolList button').forEach((b) => on(b, 'onclick', () => {
    if (state.tool === b.dataset.t) return;
    state.tool = b.dataset.t;
    if (state.app) api('ui_remember', { tool: state.tool }).catch(() => {});
    view.querySelectorAll('#toolList button').forEach((x) => x.classList.toggle('active', x === b));
    const g = ++state.gen;
    const now = $('toolPane');
    if (!now) return;
    loadingPane(now, 'Loading…');
    runTool(b.dataset.t, now, g).catch((e) => paneError(now, String(e && e.message ? e.message : e)));
  }));
  pane.innerHTML = paneSkeleton('Loading…');
  await runTool(tool, pane, gen);
}
async function runTool(tool, pane, gen) {
  switch (tool) {
    case 'tree': return toolTree(pane, gen);
    case 'dupes': return toolDupes(pane, gen);
    case 'locks': return toolLocks(pane, gen);
    case 'manifest': return toolManifest(pane, gen);
    case 'updates': return toolUpdates(pane, gen);
    case 'boot': return toolBoot(pane, gen);
    case 'history': return toolHistory(pane, gen);
    case 'net': return toolNet(pane, gen);
    case 'sessions': return toolSessions(pane, gen);
    case 'smart': return toolSmart(pane, gen);
    case 'treemap': return toolTreemap(pane, gen);
    case 'plans': return toolPlans(pane, gen);
    default: return undefined;
  }
}

async function toolTree(pane, gen = state.gen) {
  pane.innerHTML = `<h3>Disk tree</h3><p class="sub">Measures folder sizes and the largest files below a path without following links.</p><div class="toolbar"><input class="input search" id="treePath" value="${esc(state.sub.treePath || '')}" placeholder="Folder (default: home)"><button class="btn btn-primary" id="treeGo">Measure</button></div><div id="treeOut"></div>`;
  const paint = async () => {
    const input = $('treePath'), out = $('treeOut');
    if (!input || !out) return;
    state.sub.treePath = input.value.trim();
    out.innerHTML = paneSkeleton(`Measuring ${state.sub.treePath || 'home'}…`);
    try {
      const r = await api('tree', { path: state.sub.treePath || '', top: 50 });
      if (!alive(gen) || !pane.isConnected) return;
      const outNow = $('treeOut');
      if (!outNow) return;
      const rows = (r.entries || []).map((e) => `<tr><td><div class="item-title">${esc(e.name)}</div></td><td>${badge(e.kind || (e.dir ? 'folder' : 'file'), e.dir ? 'accent' : '')}</td><td class="num">${fmtBytes(e.bytes)}</td><td class="actions"><button class="btn btn-sm btn-danger qBtn" data-path="${esc(e.path)}">Quarantine</button></td></tr>`).join('');
      outNow.innerHTML = `<p class="hint mono">Path: ${esc(r.path)}</p><h4>Folders and files</h4><div class="table-wrap"><table><thead><tr><th>Entry</th><th>Kind</th><th class="num">Size</th><th></th></tr></thead><tbody>${rows || '<tr><td colspan="4" class="empty">Empty folder</td></tr>'}</tbody></table></div><h4>Largest files</h4>${generic(r.largest || [])}`;
      outNow.querySelectorAll('.qBtn').forEach((b) => on(b, 'onclick', async () => {
        const ok = await confirmDialog('Move to quarantine?', `${b.dataset.path}\n\nThe item is moved, not deleted, and can be restored from Backups.`, 'Quarantine');
        if (!ok || !alive(gen)) return;
        busy(b, async () => { await api('tree_quarantine', { path: b.dataset.path }); if (!alive(gen)) return; toast('Moved to quarantine', 'ok'); await paint(); });
      }));
    } catch (e) { const o = $('treeOut'); if (o && alive(gen)) o.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  on($('treeGo'), 'onclick', paint);
  on($('treePath'), 'onkeydown', (e) => { if (e.key === 'Enter') paint(); });
  await paint();
}

async function toolDupes(pane, gen = state.gen) {
  pane.innerHTML = `<h3>Duplicates</h3><p class="sub">Groups files by size first, then compares SHA-256. The first copy of a group is kept; the others can go to quarantine.</p>
    <div class="toolbar"><input class="input search" id="dupPaths" value="${esc(state.sub.dupPaths || '')}" placeholder="Folders (comma separated; default: user folders)"><label class="hint">min MiB <input class="input" id="dupMin" type="number" min="0" value="${esc(state.sub.dupMin || 1)}" style="width:76px"></label><button class="btn btn-primary" id="dupGo">Scan</button><button class="btn btn-danger" id="dupQ" disabled>Quarantine extras</button></div><div id="dupOut">${paneSkeleton('Scanning…')}</div>`;
  let roots = [];
  let min = 1;
  const load = async () => {
    const out = $('dupOut'), qb = $('dupQ');
    if (!out || !qb) return;
    try {
      const r = await api('dupes', { paths: roots, min_mb: min });
      if (!alive(gen) || !pane.isConnected || !$('dupOut')) return;
      state.dupesData = r;
      const groups = r.groups || [];
      qb.disabled = groups.length === 0;
      $('dupOut').innerHTML = `<p class="hint">${groups.length} group(s) · ${fmtBytes(r.wasted)} wasted · roots: ${esc((r.roots || []).join(', '))}</p>` + (groups.length ? groups.map((g) => `<div class="item"><div class="spread"><div class="item-title">${g.files.length} copies · ${fmtBytes(g.size)} each · ${fmtBytes(g.wasted)} wasted</div>${badge('SHA-256 ' + String(g.hash || '').slice(0, 12), 'accent')}</div><div class="mono" style="font-size:11.5px;margin-top:6px">${g.files.map((f, j) => `<div>${j === 0 ? '<span class="tag ok">keep</span> ' : '<span class="tag warn">extra</span> '}${esc(f)}</div>`).join('')}</div></div>`).join('') : '<div class="empty">No duplicates found</div>');
    } catch (e) { const o = $('dupOut'); if (o && alive(gen)) o.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  on($('dupGo'), 'onclick', () => {
    const p = $('dupPaths'), m = $('dupMin'), out = $('dupOut');
    if (!p || !m || !out) return;
    state.sub.dupPaths = p.value;
    state.sub.dupMin = m.value;
    roots = state.sub.dupPaths.split(',').map((s) => s.trim()).filter(Boolean);
    min = Number(state.sub.dupMin) || 1;
    out.innerHTML = paneSkeleton('Scanning and hashing…');
    load();
  });
  on($('dupQ'), 'onclick', async () => {
    const r = state.dupesData;
    if (!r) return;
    const ok = await confirmDialog('Quarantine duplicate extras?', `${(r.groups || []).reduce((n, g) => n + g.extras.length, 0)} extra copies (${fmtBytes(r.wasted)}) move to quarantine. The first copy of each group stays.`, 'Quarantine extras');
    if (!ok || !alive(gen)) return;
    const qb = $('dupQ');
    if (qb) busy(qb, async () => { const s = await api('dupes_quarantine', { paths: roots, min_mb: min }); if (!alive(gen)) return; toast(`Moved ${s.moved} file(s), ${fmtBytes(s.bytes)} to quarantine`, 'ok'); load(); });
  });
  await load();
}

async function toolLocks(pane, gen = state.gen) {
  pane.innerHTML = `<h3>File locks</h3><p class="sub">Shows which processes keep a path open and gives a short hint (Windows Restart Manager, lsof/fuser on Unix).</p><div class="toolbar"><input class="input search" id="lockPath" placeholder="Path to check (e.g. C:\\file or /path)"><button class="btn btn-primary" id="lockGo">Check</button></div><div id="lockOut"></div>`;
  on($('lockGo'), 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const inp = $('lockPath'), out = $('lockOut');
    if (!inp || !out) return;
    const list = inp.value.split(',').map((s) => s.trim()).filter(Boolean);
    if (!list.length) return toast('Enter a path', 'err');
    out.innerHTML = paneSkeleton('Checking…');
    const r = await api('locks', { paths: list });
    if (!alive(gen)) return;
    setHTML('lockOut', (r || []).map((x) => `<div class="item"><div class="item-title mono">${esc(x.path)}</div>${x.hint ? `<div class="item-detail">${esc(x.hint)}</div>` : ''}${(x.holders || []).length ? generic(x.holders) : '<div class="hint">No process holds this path.</div>'}</div>`).join(''));
  }));
}

async function toolManifest(pane, gen = state.gen) {
  const paint = async () => {
    loadingPane(pane, 'Reading manifest…');
    const info = await api('manifest_info');
    if (!alive(gen) || !pane.isConnected) return;
    pane.innerHTML = `<h3>Manifest</h3><p class="sub">Exports installed apps from the catalog to <span class="mono">data_dir/manifest.json</span> and restores them on another PC after a preview. No versions, no personal data.</p>
      <div class="toolbar"><button class="btn btn-primary" id="mfExport">Export manifest</button><button class="btn btn-ghost" id="mfReload">Reload</button><button class="btn btn-danger" id="mfRestore" ${(info.restore_preview || []).some((x) => x.actionable) ? '' : 'disabled'}>Restore actionable apps</button></div>
      <p class="hint mono">${esc(info.path)}</p>
      <h4>Installed catalog apps in the manifest (${(info.manifest && info.manifest.apps || []).length})</h4>${info.manifest && info.manifest.apps && info.manifest.apps.length ? generic(info.manifest.apps) : '<div class="empty">No manifest exported yet</div>'}
      <h4>Restore preview</h4>${(info.restore_preview || []).length ? generic(info.restore_preview) : '<div class="empty">Export a manifest first</div>'}
      <div id="mfOut"></div>`;
    on($('mfReload'), 'onclick', paint);
    on($('mfExport'), 'onclick', (ev) => busy(ev.currentTarget, async () => {
      const r = await api('manifest_export');
      if (!alive(gen)) return;
      toast(`Manifest saved (${(r.manifest.apps || []).length} apps)`, 'ok');
      await paint();
    }));
    on($('mfRestore'), 'onclick', async (ev) => {
      const ok = await confirmDialog('Restore manifest?', 'Every actionable app is installed with the exact package-manager command. Needs internet.', 'Install apps');
      if (!ok || !alive(gen)) return;
      busy(ev.currentTarget, async () => { const r = await api('manifest_restore_run'); if (!alive(gen)) return; setHTML('mfOut', `<h4>Restore result</h4>${generic(r.results || [])}`); toast('Restore finished', 'ok'); });
    });
  };
  await paint();
}

async function toolUpdates(pane, gen = state.gen) {
  const paint = async () => {
    if (!pane.isConnected) return;
    pane.innerHTML = `<h3>Update radar</h3><p class="sub">Asks the local package manager for outdated apps (winget / brew / flatpak / apt). Shows the exact update command; nothing downloads without confirmation.</p><div class="toolbar"><button class="btn btn-primary" id="upScan">Scan for updates</button></div><div id="upOut">${paneSkeleton('Asking package manager…')}</div>`;
    on($('upScan'), 'onclick', paint);
    try {
      const r = await api('outdated');
      if (!alive(gen) || !pane.isConnected || !$('upOut')) return;
      const apps = r.apps || [];
      $('upOut').innerHTML = `<p class="hint">Manager: ${esc(r.manager || '')} ${r.notes && r.notes.length ? '· ' + esc(r.notes.join(' ')) : ''}</p>${apps.length ? `<div class="table-wrap"><table><thead><tr><th>App</th><th>Current</th><th>New</th><th></th></tr></thead><tbody>${apps.map((a) => `<tr><td>${esc(a.name)}<div class="hint mono">${esc(a.id || '')}</div></td><td>${esc(a.current || '')}</td><td>${esc(a.available || a.new || '')}</td><td class="actions"><button class="btn btn-sm updBtn" data-q="${esc(a.id || a.name)}">Update</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No outdated apps reported</div>'}<div id="upRes"></div>`;
      $('upOut').querySelectorAll('.updBtn').forEach((b) => on(b, 'onclick', async () => {
        const ev = await api('outdated_preview', { query: b.dataset.q }).catch((e) => ({ error: String(e) }));
        if (!alive(gen)) return;
        if (ev.error) return toast(ev.error, 'err');
        const ok = await confirmDialog(`Update ${b.dataset.q}?`, `Command:\n${ev.command}\n\n${ev.note || ''}\nNeeds internet.`, 'Update');
        if (!ok || !alive(gen)) return;
        busy(b, async () => { const r = await api('outdated_run', { query: b.dataset.q }); if (!alive(gen)) return; setHTML('upRes', `<h4>Update output</h4><pre class="out">${esc(r.output || '')}</pre>`); toast('Update finished', 'ok'); });
      }));
    } catch (e) { const o = $('upOut'); if (o && alive(gen)) o.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  await paint();
}

async function toolBoot(pane, gen = state.gen) {
  pane.innerHTML = `<h3>Boot time &amp; optimization advice</h3><p class="sub">Boot durations, slow boot units, autostart entries categorized as script / app / service and ranked suggestions for faster boots.</p><div class="toolbar"><button class="btn btn-primary" id="bootReload">Reload boot analysis</button></div><div id="bootOut">${paneSkeleton('Reading boot times and autostart…')}</div>`;
  const reload = on($('bootReload'), 'onclick', () => { if (alive(gen)) toolBoot(pane, gen).catch((e) => paneError(pane, String(e && e.message ? e.message : e))); });
  void reload;
  const r = await api('boot');
  if (!alive(gen) || !pane.isConnected || !$('bootOut')) return;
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
  on($('bootManage'), 'onclick', () => setTab('uninstall', 'startup'));
}

async function toolHistory(pane, gen = state.gen) {
  const paint = async () => {
    loadingPane(pane, 'Loading history…');
    const r = await api('history');
    if (!alive(gen) || !pane.isConnected) return;
    const snaps = r.snapshots || [];
    pane.innerHTML = `<h3>History</h3><p class="sub">Doctor snapshots with score, counts and free space. “Save snapshot” runs a doctor scan and stores it under <span class="mono">data_dir/History/</span>.</p>
      <div class="toolbar"><button class="btn btn-primary" id="histSave">Save snapshot</button><button class="btn btn-ghost" id="histReload">Reload</button></div>
      ${r.trend ? `<div class="card" style="margin-bottom:12px"><h5>7-day trend</h5>${generic(r.trend)}</div>` : ''}
      <h4>Snapshots (${snaps.length})</h4>${snaps.length ? generic(snaps) : '<div class="empty">No snapshots yet</div>'}`;
    on($('histReload'), 'onclick', paint);
    on($('histSave'), 'onclick', (ev) => busy(ev.currentTarget, async () => { const s = await api('history_record'); if (!alive(gen)) return; toast(`Snapshot saved: score ${s.score} / 100`, 'ok'); await paint(); }));
  };
  await paint();
}

async function toolNet(pane, gen = state.gen) {
  pane.innerHTML = `<h3>Network</h3><p class="sub">Checks gateway, gateway ping, configured DNS, example.com lookup and a TCP connection to 1.1.1.1:443, plus open connections per process. This sends network probes when run.</p>
    <div class="toolbar"><button class="btn btn-primary" id="netRun">Run diagnosis</button><button class="btn" id="netBase">Save baseline</button><button class="btn btn-ghost" id="netLoadBase">Show saved baseline</button></div>
    <div id="netBaseOut" class="net-base-out"></div>
    <div id="netOut"></div>`;
  const diagnose = async () => {
    const out = $('netOut');
    if (!out) return;
    out.innerHTML = paneSkeleton('Diagnosing network…');
    try {
      const r = await api('net');
      if (!alive(gen) || !pane.isConnected) return;
      const outNow = $('netOut');
      if (!outNow) return;
      const checks = r.checks || [];
      const conns = r.connections || [];
      outNow.innerHTML = `
        <div class="grid cols-3" style="margin-bottom:12px">
          <div class="stat net-stat"><div class="label">Gateway</div><div class="value mono">${esc(r.gateway || 'none')}</div></div>
          <div class="stat net-stat"><div class="label">DNS servers</div><div class="value mono">${esc((r.dns || []).join(', ') || 'none')}</div></div>
          <div class="stat"><div class="label">Connections</div><div class="value">${conns.length}</div><div class="note">${conns.filter((c) => String(c.state || '').toLowerCase().includes('listen')).length} listening</div></div>
        </div>
        ${(r.baseline_diff || []).length ? `<div class="card sev-medium" style="margin-bottom:12px"><h5>Baseline diff</h5>${r.baseline_diff.map((d) => `<div>• ${esc(d)}</div>`).join('')}</div>` : ''}
        <h4>Checks</h4><div class="stack">${checks.map((c) => `<div class="item ${c.ok === true ? 'sev-ok' : c.ok === false ? 'sev-high' : ''}"><div class="item-title">${esc(c.name)} ${c.ok === true ? badge('ok', 'ok') : c.ok === false ? badge('failed', 'bad') : badge('info', '')}</div><div class="item-detail">${esc(c.detail || '')}</div></div>`).join('')}</div>
        <h4>Connections per process</h4>${conns.length ? generic(conns) : '<div class="empty">No connections listed</div>'}
        ${(r.notes || []).length ? `<h4>Notes</h4>${r.notes.map((n) => `<div class="hint">• ${esc(n)}</div>`).join('')}` : ''}`;
    } catch (e) { const o = $('netOut'); if (o && alive(gen)) o.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  on($('netRun'), 'onclick', () => { if (alive(gen)) diagnose(); });
  on($('netLoadBase'), 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const box = $('netBaseOut');
    if (!box) return;
    box.innerHTML = paneSkeleton('Loading saved baseline…');
    try {
      const b = await api('net_baseline');
      if (!alive(gen) || !box.isConnected) return;
      box.innerHTML = `<div class="card"><h5>Saved baseline</h5>${generic(b.baseline)}</div>`;
    } catch (e) { if (box.isConnected) box.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  }));
  on($('netBase'), 'onclick', (ev) => busy(ev.currentTarget, async () => {
    try {
      const b = await api('net_save_baseline');
      const box = $('netBaseOut');
      if (alive(gen) && box && box.isConnected) box.innerHTML = `<div class="card"><h5>Baseline saved</h5>${generic(b.baseline)}</div>`;
      if (alive(gen)) toast('Network baseline saved', 'ok');
    } catch (e) { toast(String(e && e.message ? e.message : e), 'err'); }
  }));
  await diagnose();
}

async function toolSessions(pane, gen = state.gen) {
  const paint = async () => {
    loadingPane(pane, 'Loading sessions…');
    const list = await api('sessions');
    if (!alive(gen) || !pane.isConnected) return;
    const listArr = list || [];
    pane.innerHTML = `<h3>Sessions</h3><p class="sub">Every session bundles its tweaks, registry backups and quarantine sets. Rollback previews first and restores all of them together.</p><div class="toolbar"><button class="btn btn-ghost" id="sesReload">Reload</button></div>
      ${listArr.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Started</th><th>Tweaks</th><th>Registry</th><th>Quarantine</th><th>Plans</th><th></th></tr></thead><tbody>${listArr.map((s) => `<tr><td class="mono">${esc(s.id)}</td><td>${esc(s.started || s.started_unix || '')}</td><td>${(s.tweaks || []).length}</td><td>${(s.registry || []).length}</td><td>${(s.quarantine || []).length}</td><td>${(s.plans || []).length}</td><td class="actions"><button class="btn btn-sm sesShow" data-id="${esc(s.id)}">Show</button><button class="btn btn-sm btn-danger sesRb" data-id="${esc(s.id)}">Rollback</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No sessions recorded yet</div>'}<div id="sesOut"></div>`;
    on($('sesReload'), 'onclick', paint);
    pane.querySelectorAll('.sesShow').forEach((b) => on(b, 'onclick', () => busy(b, async () => { const s = await api('session_show', { id: b.dataset.id }); if (!alive(gen)) return; setHTML('sesOut', `<h4>Session ${esc(s.id)}</h4>${generic(s)}`); })));
    pane.querySelectorAll('.sesRb').forEach((b) => on(b, 'onclick', async () => {
      const prev = await api('session_rollback', { id: b.dataset.id, preview: true }).catch((e) => ({ error: String(e) }));
      if (!alive(gen)) return;
      if (prev.error) return toast(prev.error, 'err');
      const ok = await confirmDialog(`Roll back session ${b.dataset.id}?`, `Preview:\n${(prev.steps || []).map((s) => `${s.ok ? 'OK' : 'X'} ${s.kind || ''} ${s.name || ''} — ${s.detail || ''}`).join('\n') || JSON.stringify(prev).slice(0, 600)}\n\n${state.dry ? 'Dry run is on.' : 'Undone tweaks are restored newest first; quarantine sets are restored, never deleted.'}`, 'Roll back');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { const rep = await api('session_rollback', { id: b.dataset.id, preview: false }); if (!alive(gen)) return; setHTML('sesOut', `<h4>Rollback report</h4>${generic(rep)}`); toast(rep.ok ? 'Session rolled back' : 'Rollback finished with errors', rep.ok ? 'ok' : 'err'); });
    }));
  };
  await paint();
}

async function toolSmart(pane, gen = state.gen) {
  const paint = async () => {
    loadingPane(pane, 'Reading SMART data…');
    const r = await api('smart');
    if (!alive(gen) || !pane.isConnected) return;
    pane.innerHTML = `<h3>Disk trend (SMART)</h3><p class="sub">Wear, temperature, reallocated sectors, media errors and power-on hours from smartctl (Linux/macOS) or Windows reliability counters. Warnings compare against the oldest stored sample.</p>
      <div class="toolbar"><button class="btn btn-primary" id="smartRec">Record sample</button><button class="btn btn-ghost" id="smartReload">Reload</button><span class="hint">${r.history_len || 0} stored sample(s)</span></div>
      <h4>Trends</h4>${(r.trends || []).length ? (r.trends || []).map((t) => `<div class="item ${t.warnings && t.warnings.length ? 'sev-medium' : ''}"><div class="item-title">${esc(t.model)} ${t.wear_pct != null ? badge('wear ' + t.wear_pct + '%', (t.wear_pct || 0) >= 80 ? 'bad' : 'ok') : ''}</div><div class="item-detail">wear first → last: ${t.wear_first != null ? t.wear_first + '%' : '—'} → ${t.wear_last != null ? t.wear_last + '%' : '—'} (${t.wear_delta >= 0 ? '+' : ''}${t.wear_delta}) · reallocated Δ ${t.reallocated_delta >= 0 ? '+' : ''}${t.reallocated_delta}${t.temp_c != null ? ' · ' + t.temp_c + ' °C' : ''}</div>${(t.warnings || []).map((w) => `<div class="item-action" style="color:var(--warn)">! ${esc(w)}</div>`).join('')}</div>`).join('') : '<div class="empty">No trend data yet</div>'}
      <h4>Current disks</h4>${generic(r.disks || [])}`;
    on($('smartReload'), 'onclick', paint);
    on($('smartRec'), 'onclick', (ev) => busy(ev.currentTarget, async () => { await api('smart_record'); if (!alive(gen)) return; toast('SMART sample recorded', 'ok'); await paint(); }));
  };
  await paint();
}

async function toolTreemap(pane, gen = state.gen) {
  pane.innerHTML = `<h3>Treemap</h3><p class="sub">Folders and files below a path as proportional blocks. Read-only.</p><div class="toolbar"><input class="input search" id="tmPath" value="${esc(state.sub.tmPath || '')}" placeholder="Folder (default: home)"><button class="btn btn-primary" id="tmGo">Map folder</button></div><div id="tmOut"></div>`;
  let ro = null;
  let entries = null;
  const layout = () => {
    const stage = $('tmStage');
    if (stage && stage.isConnected && entries) paintTreemap(stage, entries);
  };
  const run = async () => {
    const input = $('tmPath'), out = $('tmOut');
    if (!input || !out) return;
    state.sub.tmPath = input.value.trim();
    out.innerHTML = `<div class="skel-note" style="margin-bottom:10px"><span class="spinner"></span>Measuring folder sizes…</div><div class="skel"><div class="sk sk-chart" style="height:300px"></div></div>`;
    try {
      const r = await api('treemap', { path: state.sub.tmPath || '' });
      if (!alive(gen) || !pane.isConnected) return;
      const outNow = $('tmOut');
      if (!outNow) return;
      const list = (r.entries || []).filter((e) => e.bytes > 0).sort((a, b) => b.bytes - a.bytes).slice(0, 80);
      if (!list.length) { entries = null; outNow.innerHTML = '<div class="empty">No entries with content in this folder</div>'; return; }
      entries = list;
      const total = list.reduce((n, e) => n + e.bytes, 0) || 1;
      outNow.innerHTML = `<p class="hint mono">Path: ${esc(r.path)} · ${list.length} entries · total ${fmtBytes(total)}</p>
        <div class="treemap-stage" id="tmStage" role="img" aria-label="Storage treemap of ${esc(r.path)}"></div>
        <div class="tm-legend">${list.slice(0, 8).map((e, i) => `<span><i style="display:inline-block;width:8px;height:8px;border-radius:2px;margin-right:5px;background:${TM_COLORS_CSS[i % TM_COLORS_CSS.length]}"></i>${esc(e.name)} · ${fmtBytes(e.bytes)}</span>`).join('')}</div>
        <h4>Entries</h4><div class="table-wrap"><table><thead><tr><th>Name</th><th>Kind</th><th class="num">Size</th><th class="num">Share</th></tr></thead><tbody>${list.map((e) => `<tr><td>${esc(e.name)}</td><td>${badge(e.kind || (e.dir ? 'folder' : 'file'), e.dir ? 'accent' : '')}</td><td class="num">${fmtBytes(e.bytes)}</td><td class="num">${((e.bytes / total) * 100).toFixed(1)}%</td></tr>`).join('')}</tbody></table></div>`;
      layout();
      if (ro) { ro.disconnect(); ro = null; }
      const stage = $('tmStage');
      if (stage && window.ResizeObserver) {
        ro = new ResizeObserver(() => {
          if (!stage.isConnected) { if (ro) { ro.disconnect(); ro = null; } return; }
          layout();
        });
        ro.observe(stage);
      }
    } catch (e) { const o = $('tmOut'); if (o && alive(gen)) o.innerHTML = `<div class="item sev-high">${esc(e)}</div>`; }
  };
  on($('tmGo'), 'onclick', run);
  on($('tmPath'), 'onkeydown', (e) => { if (e.key === 'Enter') run(); });
  await run();
}

async function toolPlans(pane, gen = state.gen) {
  const paint = async () => {
    loadingPane(pane, 'Loading plans…');
    const plans = await api('plans');
    if (!alive(gen) || !pane.isConnected) return;
    pane.innerHTML = `<h3>Broom Plan</h3><p class="sub">JSON care plans that bundle a clean tier, tweaks, Quick Free Up and a doctor check. Running previews every step first and needs confirmation.</p>
      <div class="stack">${(plans || []).map((p) => `<div class="item"><div class="spread"><div><div class="item-title">${esc(p.name)}</div><div class="item-detail">${esc((p.plan && p.plan.description) || '')}</div><div class="hint">clean: ${esc((p.plan && p.plan.clean) || 'none')} · tweaks: ${((p.plan && p.plan.tweaks) || []).length} · freeup: ${p.plan && p.plan.freeup ? 'yes' : 'no'} · doctor: ${p.plan && p.plan.doctor ? 'yes' : 'no'}</div></div><div class="row"><button class="btn btn-sm planShow" data-name="${esc(p.name)}">Preview</button><button class="btn btn-sm btn-primary planRun" data-name="${esc(p.name)}">Run</button></div></div></div>`).join('') || '<div class="empty">No plans</div>'}</div><div id="planOut"></div>`;
    pane.querySelectorAll('.planShow').forEach((b) => on(b, 'onclick', () => busy(b, async () => { const r = await api('plan_show', { name: b.dataset.name }); if (!alive(gen)) return; setHTML('planOut', `<h4>Preview: ${esc(r.plan.name)}</h4>${generic(r.steps || [])}`); })));
    pane.querySelectorAll('.planRun').forEach((b) => on(b, 'onclick', async () => {
      const prev = await api('plan_show', { name: b.dataset.name }).catch((e) => ({ error: String(e) }));
      if (!alive(gen)) return;
      if (prev.error) return toast(prev.error, 'err');
      const ok = await confirmDialog(`Run plan ${b.dataset.name}?`, `${prev.plan.description}\n\nSteps:\n${(prev.steps || []).map((s) => `[${s.will_change ? 'change' : 'read-only'}] ${s.section}: ${s.title}`).join('\n')}\n\n${state.dry ? 'Dry run is on: nothing changes.' : 'Cleanups respect rules and backups.'}`, 'Run plan');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { const r = await api('plan_run', { name: b.dataset.name }); if (!alive(gen)) return; setHTML('planOut', `<h4>Plan report: ${esc(r.name)}</h4><pre class="out">${esc((r.lines || []).join('\n'))}</pre>`); toast(r.ok ? 'Plan finished' : 'Plan finished with errors', r.ok ? 'ok' : 'err'); });
    }));
  };
  await paint();
}
