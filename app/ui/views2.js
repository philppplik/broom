/* Broom desktop: Plans, Timeline, Rules, Schedule, Profiles, Report and Settings views. */
'use strict';

// ---------------------------------------------------------------- plans
async function viewPlans(gen = state.gen) {
  view.innerHTML = `<h2>Plans</h2><p class="sub">Broom Plan: preview and run JSON care plans (built-ins <span class="mono">weekly-care</span> and <span class="mono">disk-rescue</span>, plus own plans in <span class="mono">data_dir/Plans/</span>).</p><div id="plansRoot">${skelRows(4)}</div>`;
  const root = $('plansRoot');
  if (!root) return;
  const plans = await api('plans');
  if (!alive(gen) || !root.isConnected) return;
  root.innerHTML = `<div class="stack">${(plans || []).map((p) => `<div class="item"><div class="spread"><div><div class="item-title">${esc(p.name)}</div><div class="item-detail">${esc((p.plan && p.plan.description) || '')}</div><div class="hint">clean: ${esc((p.plan && p.plan.clean) || 'none')} · tweaks: ${((p.plan && p.plan.tweaks) || []).length} · freeup: ${p.plan && p.plan.freeup ? 'yes' : 'no'} · doctor: ${p.plan && p.plan.doctor ? 'yes' : 'no'}</div></div><div class="row"><button class="btn btn-sm planShow" data-name="${esc(p.name)}">Preview</button><button class="btn btn-sm btn-primary planRun" data-name="${esc(p.name)}">Run</button></div></div></div>`).join('') || '<div class="empty">No plans</div>'}</div><div id="planOut"></div>`;
  root.querySelectorAll('.planShow').forEach((b) => on(b, 'onclick', () => busy(b, async () => { const r = await api('plan_show', { name: b.dataset.name }); if (!alive(gen)) return; setHTML('planOut', `<h3>Preview: ${esc(r.plan.name)}</h3>${generic(r.steps || [])}`); })));
  root.querySelectorAll('.planRun').forEach((b) => on(b, 'onclick', async () => {
    const prev = await api('plan_show', { name: b.dataset.name }).catch((e) => ({ error: String(e) }));
    if (!alive(gen)) return;
    if (prev.error) return toast(prev.error, 'err');
    const ok = await confirmDialog(`Run plan ${b.dataset.name}?`, `${prev.plan.description}\n\nSteps:\n${(prev.steps || []).map((s) => `[${s.will_change ? 'change' : 'read-only'}] ${s.section}: ${s.title}`).join('\n')}\n\n${state.dry ? 'Dry run is on: nothing changes.' : ''}`, 'Run plan');
    if (!ok || !alive(gen)) return;
    busy(b, async () => { const r = await api('plan_run', { name: b.dataset.name }); if (!alive(gen)) return; setHTML('planOut', `<h3>Plan report: ${esc(r.name)}</h3><pre class="out">${esc((r.lines || []).join('\n'))}</pre>`); toast(r.ok ? 'Plan finished' : 'Plan finished with errors', r.ok ? 'ok' : 'err'); });
  }));
}

// ---------------------------------------------------------------- timeline
async function viewTimeline(gen = state.gen) {
  const events = await api('timeline');
  if (!alive(gen)) return;
  view.innerHTML = `<h2>Activity timeline</h2><p class="sub">Everything Broom recorded so far — sessions, plans, tweaks, registry backups, quarantine sets and doctor snapshots — newest first, with rollback points.</p>
    <div class="table-wrap"><table><thead><tr><th>When</th><th>Kind</th><th>Title</th><th>Detail</th><th class="num">Size / score</th><th></th></tr></thead><tbody>${(events || []).map((e) => `<tr><td class="mono">${esc(e.at || '')}</td><td>${badge(e.kind, 'accent')}</td><td><div class="item-title">${esc(e.title)}</div></td><td>${esc(e.detail || '')}</td><td class="num">${e.bytes ? fmtBytes(e.bytes) : (e.score != null ? 'score ' + e.score : '')}</td><td class="actions">${e.rollback ? `<button class="btn btn-sm tlRb" data-id="${esc(e.rollback)}">Rollback</button>` : ''}</td></tr>`).join('') || '<tr><td colspan="6" class="empty">No activity recorded yet</td></tr>'}</tbody></table></div>`;
  view.querySelectorAll('.tlRb').forEach((b) => on(b, 'onclick', () => rollbackSession(b, b.dataset.id, gen)));
}
async function rollbackSession(btn, id, gen = state.gen) {
  const prev = await api('session_rollback', { id, preview: true }).catch((e) => ({ error: String(e) }));
  if (!alive(gen)) return;
  if (prev.error) return toast(prev.error, 'err');
  const ok = await confirmDialog(`Roll back session ${id}?`, `Preview:\n${(prev.steps || []).map((s) => `${s.ok ? 'OK' : 'X'} ${s.kind || ''} ${s.name || ''}`).join('\n') || JSON.stringify(prev).slice(0, 500)}\n\n${state.dry ? 'Dry run is on.' : 'Restores tweaks, registry keys and quarantine files.'}`, 'Roll back');
  if (!ok || !alive(gen)) return;
  busy(btn, async () => { const rep = await api('session_rollback', { id, preview: false }); if (!alive(gen)) return; toast(rep.ok ? 'Session rolled back' : 'Rollback finished with errors', rep.ok ? 'ok' : 'err'); renderTab(); });
}

// ---------------------------------------------------------------- rules
async function viewRules(gen = state.gen) {
  const r = await api('rules_get');
  if (!alive(gen)) return;
  view.innerHTML = `<h2>Rules</h2><p class="sub">Protected paths and min-age rules in <span class="mono">data_dir/rules.json</span>. Every clean run checks them before touching anything.</p>
    <div class="grid cols-2">
      <div class="card"><h5>Protected paths (${(r.protected || []).length})</h5>
        <div class="toolbar"><input class="input search" id="ruleProt" placeholder="Path to protect (file or folder)"><button class="btn btn-primary" id="ruleProtAdd">Protect</button></div>
        ${(r.protected || []).length ? (r.protected || []).map((p) => `<div class="spread" style="padding:6px 0;border-bottom:1px solid var(--border)"><span class="mono" style="min-width:0;overflow-wrap:anywhere">${esc(p)}</span><button class="btn btn-sm btn-danger ruleRm" data-path="${esc(p)}">Remove</button></div>`).join('') : '<div class="empty">No protected paths</div>'}
      </div>
      <div class="card"><h5>Min-age rules (${(r.min_age || []).length})</h5>
        <div class="toolbar"><input class="input" id="ruleAgePath" placeholder="Path" style="flex:1 1 160px"><input class="input" id="ruleAgeDays" type="number" min="1" value="7" style="width:80px" title="Days"><button class="btn btn-primary" id="ruleAgeAdd">Add</button></div>
        ${(r.min_age || []).length ? (r.min_age || []).map((a) => `<div class="spread" style="padding:6px 0;border-bottom:1px solid var(--border)"><span class="mono" style="min-width:0;overflow-wrap:anywhere">${esc(a.path)} <span class="tag accent">≥ ${a.days} days</span></span><button class="btn btn-sm btn-danger ruleAgeRm" data-path="${esc(a.path)}">Remove</button></div>`).join('') : '<div class="empty">No min-age rules</div>'}
      </div>
    </div>`;
  on('ruleProtAdd', 'onclick', (ev) => busy(ev.currentTarget, async () => { await api('rules_add_protected', { path: $('ruleProt').value.trim() }); if (!alive(gen)) return; toast('Path protected', 'ok'); setTab('rules'); }));
  on('ruleAgeAdd', 'onclick', (ev) => busy(ev.currentTarget, async () => { await api('rules_add_age', { path: $('ruleAgePath').value.trim(), days: Number($('ruleAgeDays').value) || 7 }); if (!alive(gen)) return; toast('Min-age rule added', 'ok'); setTab('rules'); }));
  view.querySelectorAll('.ruleRm').forEach((b) => on(b, 'onclick', () => busy(b, async () => { await api('rules_remove_protected', { path: b.dataset.path }); if (!alive(gen)) return; toast('Protection removed', 'ok'); setTab('rules'); })));
  view.querySelectorAll('.ruleAgeRm').forEach((b) => on(b, 'onclick', () => busy(b, async () => { await api('rules_remove_age', { path: b.dataset.path }); if (!alive(gen)) return; toast('Min-age rule removed', 'ok'); setTab('rules'); })));
}

// ---------------------------------------------------------------- schedule
async function viewSchedule(gen = state.gen) {
  const s = await api('schedule_status');
  if (!alive(gen)) return;
  view.innerHTML = `<h2>Scheduled care</h2><p class="sub">Optional read-only analysis on a schedule (Windows Task Scheduler, systemd timers / cron, launchd). The scheduled task runs <span class="mono">broom --no-intro schedule run</span>, writes a report file and deletes nothing.</p>
    <div class="grid cols-2">
      <div class="card"><h5>Status</h5><dl class="kv"><dt>Installed</dt><dd>${badge(s.installed ? 'yes' : 'no', s.installed ? 'ok' : '')}</dd><dt>Schedule</dt><dd>${esc(s.flavor || 'none')}</dd><dt>Platform</dt><dd>${esc(s.platform || '')}</dd><dt>Detail</dt><dd>${esc(s.detail || '')}</dd></dl>
        <div class="toolbar" style="margin-top:12px"><button class="btn btn-primary" id="schWeekly">Install weekly (Sun 10:00)</button><button class="btn" id="schDaily">Install daily (10:00)</button><button class="btn btn-danger" id="schRemove" ${s.installed ? '' : 'disabled'}>Remove task</button><button class="btn btn-ghost" id="schRun">Run analysis now</button></div>
      </div>
      <div class="card"><h5>What it does</h5><p class="hint">The scheduled run is analysis only: clean preview, doctor check, history snapshot and a report file under <span class="mono">data_dir</span>. Nothing is deleted, no tweak is applied, no network is used.</p></div>
    </div><div id="schOut"></div>`;
  const act = (btn, fn) => busy(btn, async () => { const r = await fn(); if (!alive(gen)) return; toast(r.message || 'Done', 'ok'); setTab('schedule'); });
  on('schWeekly', 'onclick', (ev) => act(ev.currentTarget, () => api('schedule_install', { flavor: 'weekly' })));
  on('schDaily', 'onclick', (ev) => act(ev.currentTarget, () => api('schedule_install', { flavor: 'daily' })));
  on('schRemove', 'onclick', async (ev) => {
    const btn = ev.currentTarget;
    const ok = await confirmDialog('Remove scheduled task?', 'Removes the Broom analysis task from your scheduler. Reports already written stay.', 'Remove');
    if (ok && alive(gen)) act(btn, () => api('schedule_remove'));
  });
  on('schRun', 'onclick', (ev) => busy(ev.currentTarget, async () => { const r = await api('schedule_run'); if (!alive(gen)) return; setHTML('schOut', `<h3>Run output</h3><pre class="out">${esc(r.message || '')}</pre>`); toast('Analysis finished', 'ok'); }));
}

// ---------------------------------------------------------------- profiles
async function viewProfiles(gen = state.gen) {
  const data = await api('profiles_list');
  if (!alive(gen)) return;
  const sys = data.system || [];
  view.innerHTML = `<h2>Profiles</h2><p class="sub">Built-in system profiles set a theme, clean tier and matching tweaks. The portable profile carries settings, theme, rules and applied tweak ids to another PC.</p>
    <div class="grid cols-3">${sys.map((p) => `<div class="card"><h5>${esc(p.name)} ${badge(p.theme, 'accent')}</h5><div class="item-detail">${esc(p.description)}</div><div class="hint" style="margin-top:6px">clean: ${esc(p.clean)} · tweaks: ${(p.tweaks || []).length}</div><div class="hint mono" style="margin-top:6px;overflow-wrap:anywhere">${esc((p.tweaks || []).join(', '))}</div><div class="toolbar" style="margin-top:10px"><button class="btn btn-sm profShow" data-key="${esc(p.key)}">Preview</button><button class="btn btn-sm btn-primary profApply" data-key="${esc(p.key)}">Apply</button></div></div>`).join('')}</div>
    <div id="profOut"></div>
    <h3>Portable profile</h3>
    <div class="grid cols-2">
      <div class="card"><h5>Export current profile</h5><textarea class="input" id="profExport" readonly>${esc(JSON.stringify(data.portable || {}, null, 2))}</textarea><div class="toolbar" style="margin-top:8px"><button class="btn" id="profCopy">Copy JSON</button></div></div>
      <div class="card"><h5>Import profile JSON</h5><textarea class="input" id="profImport" placeholder="Paste a Broom profile JSON here…"></textarea><div class="toolbar" style="margin-top:8px"><button class="btn" id="profPreview">Preview import</button><button class="btn btn-primary" id="profApplyImport">Import and apply</button></div></div>
    </div>`;
  view.querySelectorAll('.profShow').forEach((b) => on(b, 'onclick', () => busy(b, async () => { const r = await api('profile_show', { key: b.dataset.key }); if (!alive(gen)) return; setHTML('profOut', `<h3>Preview: ${esc(r.name)}</h3><div class="item">${(r.lines || []).map((l) => `<div>${esc(l)}</div>`).join('')}</div>`); })));
  view.querySelectorAll('.profApply').forEach((b) => on(b, 'onclick', async () => {
    const ok = await confirmDialog(`Apply profile ${b.dataset.key}?`, `Applies the profile theme, clean tier and matching tweaks.${state.dry ? '\nDry run is on: nothing changes.' : ''}`, 'Apply profile');
    if (!ok || !alive(gen)) return;
    busy(b, async () => { const r = await api('profile_apply', { key: b.dataset.key }); if (!alive(gen)) return; setHTML('profOut', `<h3>Result</h3><div class="item">${(r.lines || []).map((l) => `<div>${esc(l)}</div>`).join('')}</div>`); toast('Profile applied', 'ok'); });
  }));
  on('profCopy', 'onclick', () => {
    const ta = $('profExport');
    if (!ta) return;
    ta.select();
    try { document.execCommand('copy'); } catch (_) {}
    toast('Profile JSON copied', 'ok');
  });
  on('profPreview', 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const ta = $('profImport');
    if (!ta) return;
    const rep = await api('profile_import', { text: ta.value, apply: false });
    if (!alive(gen)) return;
    setHTML('profOut', `<h3>Import preview</h3>${generic(rep)}`);
  }));
  on('profApplyImport', 'onclick', async (ev) => {
    const btn = ev.currentTarget;
    const ok = await confirmDialog('Import and apply profile?', `Settings, rules and known tweaks from the pasted profile are applied.${state.dry ? '\nDry run is on.' : ''}`, 'Import and apply');
    if (!ok || !alive(gen)) return;
    busy(btn, async () => {
      const ta = $('profImport');
      if (!ta) return;
      const rep = await api('profile_import', { text: ta.value, apply: true });
      if (!alive(gen)) return;
      setHTML('profOut', `<h3>Import result</h3>${generic(rep)}`);
      toast('Profile imported', 'ok');
    });
  });
}

// ---------------------------------------------------------------- report
async function viewReport(gen = state.gen) {
  const s = await api('settings_get');
  if (!alive(gen)) return;
  view.innerHTML = `<h2>Report</h2><p class="sub">Issue-ready support report (home folder, user name, host name and data folder path are redacted). Markdown for GitHub issues, or a self-contained HTML card in the TUI look.</p>
    <div class="toolbar"><select class="input" id="repFmt"><option value="markdown">Markdown</option><option value="html">HTML report card</option></select><select class="input" id="repTheme">${THEME_KEYS.map((k) => `<option value="${k}" ${k === (s.report_theme || 'slate') ? 'selected' : ''}>${k}</option>`).join('')}</select><button class="btn btn-primary" id="repGo">Generate report</button><button class="btn" id="repCopy" disabled>Copy</button></div>
    <div id="repOut"></div>`;
  let current = '';
  on('repGo', 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const fmtEl = $('repFmt'), thEl = $('repTheme');
    if (!fmtEl || !thEl) return;
    const fmt = fmtEl.value;
    const r = await api('report', { format: fmt, theme: thEl.value });
    if (!alive(gen)) return;
    current = r.text || '';
    const copyBtn = $('repCopy');
    if (copyBtn) copyBtn.disabled = false;
    const out = $('repOut');
    if (!out) return;
    if (fmt === 'html') {
      out.innerHTML = `<iframe class="report-frame" id="repFrame" sandbox="allow-same-origin"></iframe>`;
      const fr = $('repFrame');
      if (fr) fr.srcdoc = current;
    } else {
      out.innerHTML = `<pre class="out" id="repPre" style="max-height:560px"></pre>`;
      const pre = $('repPre');
      if (pre) pre.textContent = current;
    }
    toast('Report generated', 'ok');
  }));
  on('repCopy', 'onclick', () => { navigator.clipboard.writeText(current).then(() => toast('Copied', 'ok'), () => toast('Copy failed', 'err')); });
  const go = $('repGo');
  if (go) go.click();
}

// ---------------------------------------------------------------- settings
async function viewSettings(gen = state.gen) {
  const s = await api('settings_get');
  if (!alive(gen)) return;
  const about = await api('about');
  if (!alive(gen)) return;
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
  setText('aboutText', (about.text || JSON.stringify(about, null, 2)).slice(0, 4000));
  view.querySelectorAll('.setToggle').forEach((b) => on(b, 'onclick', () => busy(b, async () => { await api('settings_set', { key: b.dataset.key, on: b.dataset.on === '1' }); if (!alive(gen)) return; toast('Setting saved', 'ok'); setTab('settings'); })));
  on('setTheme', 'onchange', (ev) => busy(null, async () => { try { const r = await api('settings_theme', { theme: ev.target.value }); applyPalette(r.theme); toast('Theme: ' + r.theme, 'ok'); } catch (e) { toast(String(e), 'err'); } }));
  on('setRepTheme', 'onchange', (ev) => busy(null, async () => { try { await api('settings_report_theme', { theme: ev.target.value }); toast('Report theme saved', 'ok'); } catch (e) { toast(String(e), 'err'); } }));
  on('openData2', 'onclick', () => api('open_data_dir'));
  on('updCheck', 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const out = $('updOut');
    try {
      const r = await api('update_check');
      if (!alive(gen)) return;
      const c = r.check || {};
      const html = c.newer
        ? `<div class="item sev-medium" style="margin-top:10px">New version available: <b>${esc(c.latest)}</b> (current ${esc(c.current)})<div class="hint">${esc(c.release_url || '')}</div></div>`
        : `<div class="item sev-ok" style="margin-top:10px">Broom is current (${esc(c.current || '')}).</div>`;
      if (out) out.innerHTML = html;
    } catch (e) {
      if (out && alive(gen)) out.innerHTML = `<div class="item sev-high" style="margin-top:10px">Update check failed: ${esc(e && e.message ? e.message : e)}</div>`;
    }
  }));
}
