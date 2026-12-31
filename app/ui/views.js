/* Broom desktop: Clean, Applications, Tweaks, Doctor, Free up and Backups views. */
'use strict';

// ---------------------------------------------------------------- clean
async function viewClean(gen = state.gen) {
  let tier = state.sub.clean ?? 2;
  const catalog = await api('clean_catalog');
  if (!alive(gen)) return;
  view.innerHTML = `
    <h2>Clean</h2>
    <p class="sub">Junk cleaner with the same catalog as the TUI. Analyze first (read-only), then clean the selected items. Rules in <span class="mono">rules.json</span> protect paths before anything is touched.</p>
    <div class="toolbar">
      <span class="dim">Preset</span>
      <div class="seg" id="cleanTier"><button data-t="1" class="${tier === 1 ? 'active' : ''}">Quick</button><button data-t="2" class="${tier === 2 ? 'active' : ''}">Deep</button><button data-t="3" class="${tier === 3 ? 'active' : ''}">Nuclear</button><button data-t="0" class="${tier === 0 ? 'active' : ''}">All</button></div>
      <button class="btn btn-primary" id="cleanAnalyzeBtn">Analyze</button>
      <button class="btn btn-danger" id="cleanRunBtn">Clean selected</button>
    </div>
    <div id="cleanSummary" class="stat" style="margin-bottom:12px"><div class="label">Selection</div><div class="value" id="cleanSelCount" style="font-size:15px">0 items</div></div>
    <div class="toolbar"><input id="cleanSearch" class="input search" placeholder="Filter items…"></div>
    <div class="table-wrap"><table><thead><tr><th style="width:34px"></th><th>Name</th><th>Category</th><th>Tier</th><th>Risk</th><th class="num">Size</th><th>Note</th></tr></thead><tbody id="cleanBody"></tbody></table></div>
    <div id="cleanResult" style="margin-top:16px"></div>`;
  const items = catalog || [];
  const filtered = () => items.filter((i) => !tier || i.tier <= tier);
  const resultFor = (id) => state.cleanAnalyze && state.cleanAnalyze.items.find((x) => x.id === id);
  const draw = () => {
    const body = $('cleanBody');
    if (!body) return;
    const search = $('cleanSearch');
    const q = ((search && search.value) || '').toLowerCase();
    const list = filtered().filter((i) => !q || i.name.toLowerCase().includes(q) || i.category.toLowerCase().includes(q));
    body.innerHTML = list.map((i) => {
      const r = resultFor(i.id);
      return `<tr>
        <td><input type="checkbox" class="check clean-chk" data-id="${esc(i.id)}" ${state.cleanSel.has(i.id) ? 'checked' : ''}></td>
        <td><div class="item-title">${esc(i.name)}</div><div class="hint">${esc(i.desc)}</div></td>
        <td>${esc(i.category)}</td><td>${badge('T' + i.tier, i.tier === 1 ? 'ok' : i.tier === 2 ? 'warn' : 'bad')}</td>
        <td>${badge(i.risk_label || i.risk, i.risk === 'Safe' ? 'ok' : i.risk === 'Moderate' ? 'warn' : 'bad')}</td>
        <td class="num">${r ? fmtBytes(r.bytes) : '—'}</td><td class="hint">${esc(r && r.note ? r.note : (i.slow ? 'slow' : ''))}</td>
      </tr>`;
    }).join('') || '<tr><td colspan="7" class="empty">No items</td></tr>';
    setText('cleanSelCount', `${state.cleanSel.size} selected · ${filtered().length} items shown${state.cleanAnalyze ? ` · analyzed ${state.cleanAnalyze.items.length}` : ''}`);
    body.querySelectorAll('.clean-chk').forEach((c) => on(c, 'onchange', () => {
      if (c.checked) state.cleanSel.add(c.dataset.id); else state.cleanSel.delete(c.dataset.id);
      draw();
    }));
  };
  const setTier = (t) => {
    state.sub.clean = t;
    tier = t;
    state.cleanAnalyze = null;
    state.cleanSel = new Set(filtered().map((i) => i.id));
    view.querySelectorAll('#cleanTier button').forEach((b) => b.classList.toggle('active', Number(b.dataset.t) === t));
    draw();
  };
  state.cleanSel = new Set(filtered().map((i) => i.id));
  draw();
  view.querySelectorAll('#cleanTier button').forEach((b) => on(b, 'onclick', () => setTier(Number(b.dataset.t))));
  on('cleanSearch', 'oninput', draw);
  on('cleanAnalyzeBtn', 'onclick', (ev) => busy(ev.currentTarget, async () => {
    loading('table', 'Analyzing selected tier (read-only)…');
    const res = await api('clean_analyze', { tier: state.sub.clean ?? 2, ids: [...state.cleanSel] });
    if (!alive(gen)) return;
    state.cleanAnalyze = res;
    await viewClean(gen);
    if (alive(gen)) toast(`Analysis: ${fmtBytes(res.bytes)} in ${res.files} files`, 'ok');
  }));
  on('cleanRunBtn', 'onclick', async (ev) => {
    const btn = ev.currentTarget;
    const ids = [...state.cleanSel];
    if (!ids.length) return toast('Select at least one item', 'err');
    const ok = await confirmDialog('Clean selected items?', `${ids.length} item(s) will be cleaned${state.dry ? ' (dry run: nothing is changed)' : ''}. Leftovers and registry keys are backed up; no files are deleted permanently by Broom.`, 'Clean now');
    if (!ok || !alive(gen)) return;
    busy(btn, async () => {
      const r = await api('clean_run', { tier: state.sub.clean ?? 1, ids });
      if (!alive(gen)) return;
      toast(`${r.dry_run ? 'Dry run' : 'Cleaned'}: ${fmtBytes(r.bytes)} in ${r.files} files`, 'ok');
      setHTML('cleanResult', `<h3>Result</h3>${generic(r)}`);
    });
  });
}

// ---------------------------------------------------------------- uninstall + startup + install
async function viewUninstall(gen = state.gen) {
  const sub = state.sub.uninstall || 'programs';
  view.innerHTML = `
    <h2>Applications</h2>
    <p class="sub">Installed applications with measured sizes, quiet uninstall with timeout, leftover hunt into quarantine, startup manager and the embedded install catalogue (winget / brew / flatpak / apt).</p>
    <div class="seg" id="unSub"><button data-s="programs" class="${sub === 'programs' ? 'active' : ''}">Programs</button><button data-s="startup" class="${sub === 'startup' ? 'active' : ''}">Startup</button><button data-s="install" class="${sub === 'install' ? 'active' : ''}">Install apps</button></div>
    <div id="unBody" style="margin-top:14px"></div>`;
  view.querySelectorAll('#unSub button').forEach((b) => on(b, 'onclick', () => setTab('uninstall', b.dataset.s)));
  const body = $('unBody');
  if (!body) return;

  if (sub === 'programs') {
    body.innerHTML = `<div class="toolbar"><input id="progSearch" class="input search" placeholder="Filter programs…"><button class="btn" id="progMeasure">Measure sizes</button><button class="btn btn-ghost" id="progReload">Reload</button></div><div id="progList">${skelRows(8)}</div>`;
    on('progReload', 'onclick', () => setTab('uninstall', 'programs'));
    let data = await api('uninstall_list', { measure: false });
    if (!alive(gen) || !body.isConnected) return;
    state.uninstallData = data;
    const draw = () => {
      const listEl = $('progList'), search = $('progSearch');
      if (!listEl || !search) return;
      const q = (search.value || '').toLowerCase();
      const list = (data || []).filter((p) => !q || p.name.toLowerCase().includes(q) || (p.publisher || '').toLowerCase().includes(q));
      listEl._html = null;
      listEl.innerHTML = list.length ? `<div class="table-wrap"><table><thead><tr><th>Program</th><th>Version</th><th>Publisher</th><th>Kind</th><th class="num">Size</th><th></th></tr></thead><tbody>${list.slice(0, 500).map((p) => `<tr><td><div class="item-title">${esc(p.name)}</div>${p.protected ? badge('protected', 'warn') : ''}${p.running ? ' ' + badge('running', 'accent') : ''}</td><td>${esc(p.version || '')}</td><td>${esc(p.publisher || '')}</td><td>${esc(p.kind)}</td><td class="num">${fmtBytes(p.size)}${p.measured ? '' : ' *'}</td><td class="actions"><button class="btn btn-sm btn-danger unBtn" data-id="${esc(p.id)}" ${p.protected ? 'disabled' : ''}>Uninstall</button></td></tr>`).join('')}</tbody></table></div><p class="hint" style="margin-top:8px">* = size reported by the installer, not measured on disk. Uninstall uses the quiet command where safe, waits with a timeout, never force-closes an uninstaller, and moves leftovers to quarantine.</p>` : '<div class="empty">No programs found</div>';
      listEl.querySelectorAll('.unBtn').forEach((b) => on(b, 'onclick', async () => {
        const p = (data || []).find((x) => x.id === b.dataset.id);
        if (!p) return;
        const ok = await confirmDialog(`Uninstall ${p.name}?`, `${p.name} ${p.version || ''}\n${p.publisher || ''}\n\nBroom runs the vendor uninstaller, waits up to 5 minutes, then hunts leftovers and moves them to quarantine.`, 'Uninstall');
        if (!ok || !alive(gen)) return;
        busy(b, async () => {
          toast(`Uninstalling ${p.name}…`);
          const r = await api('uninstall_run', { id: p.id, mode: 'auto' });
          if (!alive(gen)) return;
          const rep = r.report || {};
          toast(`Uninstall finished: ${rep.status || (rep.ok ? 'ok' : 'check result')}\n${rep.message || ''}`, rep.ok ? 'ok' : 'err');
          setHTML('progList', `<h4>Uninstall result</h4>${generic(r)}`);
        });
      }));
    };
    on('progSearch', 'oninput', draw);
    on('progMeasure', 'onclick', (ev) => busy(ev.currentTarget, async () => {
      const m = await api('uninstall_list', { measure: true });
      if (!alive(gen) || !body.isConnected) return;
      data = m;
      draw();
      toast('Sizes measured', 'ok');
    }));
    draw();
  } else if (sub === 'startup') {
    body.innerHTML = `<div class="toolbar"><button class="btn btn-ghost" id="stReload">Reload</button><span class="hint">Disabling is reversible (same switch as Task Manager / autostart entry).</span></div><div id="stList">${skelRows(6)}</div>`;
    on('stReload', 'onclick', () => setTab('uninstall', 'startup'));
    const list = await api('startup_list');
    if (!alive(gen) || !body.isConnected) return;
    const box = $('stList');
    if (!box) return;
    box.innerHTML = (list && list.length) ? `<div class="table-wrap"><table><thead><tr><th>Name</th><th>Category</th><th>Source</th><th>Enabled</th><th>Command</th><th></th></tr></thead><tbody>${list.map((s, i) => `<tr><td><div class="item-title">${esc(s.name)}</div>${s.broken ? badge('missing file', 'bad') : ''}</td><td>${badge(s.category || 'other', s.category === 'script' ? 'warn' : s.category === 'other' ? '' : 'accent')}</td><td>${esc(s.location)}</td><td>${badge(s.enabled ? 'enabled' : 'disabled', s.enabled ? 'warn' : '')}</td><td class="mono" style="max-width:360px;overflow-wrap:anywhere">${esc(s.command)}</td><td class="actions"><button class="btn btn-sm stToggle" data-i="${i}" data-on="${s.enabled ? 0 : 1}">${s.enabled ? 'Disable' : 'Enable'}</button><button class="btn btn-sm btn-danger stDelete" data-i="${i}">Delete</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No startup entries found</div>';
    box.querySelectorAll('.stToggle').forEach((b) => on(b, 'onclick', () => busy(b, async () => {
      await api('startup_toggle', { index: Number(b.dataset.i), enabled: b.dataset.on === '1' });
      if (!alive(gen)) return;
      toast('Startup entry updated', 'ok');
      setTab('uninstall', 'startup');
    })));
    box.querySelectorAll('.stDelete').forEach((b) => on(b, 'onclick', async () => {
      const s = (list || [])[Number(b.dataset.i)];
      if (!s) return;
      const ok = await confirmDialog(`Delete startup entry ${s.name}?`, 'The entry is removed. A registry value is backed up and files go to quarantine.', 'Delete');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { await api('startup_delete', { index: Number(b.dataset.i) }); if (!alive(gen)) return; toast('Startup entry deleted', 'ok'); setTab('uninstall', 'startup'); });
    }));
  } else {
    body.innerHTML = `<div class="toolbar"><input id="instSearch" class="input search" placeholder="Search apps (Firefox, VLC, Git…)"><button class="btn btn-ghost" id="instReload">Reload</button></div><div id="instList">${skelRows(8)}</div>`;
    on('instReload', 'onclick', () => setTab('uninstall', 'install'));
    let offers = await api('install_catalog');
    if (!alive(gen) || !body.isConnected) return;
    offers = offers || [];
    const draw = () => {
      const listEl = $('instList'), search = $('instSearch');
      if (!listEl || !search) return;
      const q = (search.value || '').toLowerCase();
      const list = offers.filter((o) => !q || o.name.toLowerCase().includes(q) || o.key.toLowerCase().includes(q) || (o.category || '').toLowerCase().includes(q));
      listEl._html = null;
      listEl.innerHTML = list.length ? `<div class="table-wrap"><table><thead><tr><th>App</th><th>Category</th><th>Manager</th><th>Command</th><th></th></tr></thead><tbody>${list.slice(0, 400).map((o) => `<tr><td><div class="item-title">${esc(o.name)}</div><div class="hint">${esc(o.description || '')}</div></td><td>${esc(o.category || '')}</td><td>${o.available ? badge(o.manager || 'ready', 'ok') : badge('unavailable', 'warn')}<div class="hint">${esc(o.reason || '')}</div></td><td class="mono" style="max-width:300px;overflow-wrap:anywhere">${esc(o.command || '—')}</td><td class="actions"><button class="btn btn-sm btn-primary instBtn" data-key="${esc(o.key)}" ${o.available ? '' : 'disabled'}>Install</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No apps match</div>';
      listEl.querySelectorAll('.instBtn').forEach((b) => on(b, 'onclick', async () => {
        const o = offers.find((x) => x.key === b.dataset.key);
        if (!o) return;
        const ok = await confirmDialog(`Install ${o.name}?`, `Command:\n${o.command}\n\n${o.note || ''}\nNeeds internet.${o.needs_admin ? ' Needs administrator rights.' : ''}`, 'Install');
        if (!ok || !alive(gen)) return;
        busy(b, async () => {
          toast(`Running: ${o.command}`);
          const r = await api('install_run', { key: o.key });
          if (!alive(gen)) return;
          toast((r && r.output) || 'Done', 'ok');
        });
      }));
    };
    on('instSearch', 'oninput', draw);
    draw();
  }
}

// ---------------------------------------------------------------- tweaks
async function viewTweaks(gen = state.gen) {
  const data = await api('tweaks_list');
  if (!alive(gen)) return;
  state.tweakData = data;
  let cat = state.sub.tweakCat || '';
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
    const body = $('twBody'), search = $('twSearch'), journal = $('twJournal');
    if (!body || !search || !journal) return;
    const q = (search.value || '').toLowerCase();
    const list = (data.tweaks || []).filter((t) => (!cat || t.category === cat) && (!q || t.name.toLowerCase().includes(q) || t.id.toLowerCase().includes(q) || (t.desc || '').toLowerCase().includes(q)));
    body.innerHTML = list.slice(0, 400).map((t) => `<tr>
      <td><input type="checkbox" class="check twChk" data-id="${esc(t.id)}" ${state.tweakSel.has(t.id) ? 'checked' : ''}></td>
      <td><div class="item-title">${esc(t.name)}</div><div class="hint">${esc(t.desc || '')} <span class="mono">${esc(t.id)}</span></div>${t.hint ? `<div class="hint" style="color:var(--warn)">${esc(t.hint)}</div>` : ''}</td>
      <td>${esc(t.category)}</td><td>${badge(t.risk, t.risk === 'Safe' ? 'ok' : t.risk === 'Moderate' ? 'warn' : 'bad')}</td>
      <td>${badge(t.state, t.state === 'applied' ? 'ok' : t.state === 'unknown' ? 'warn' : '')}</td><td>${badge(t.undo_kind, t.undo_kind === 'exact' ? 'ok' : '')}</td></tr>`).join('') || '<tr><td colspan="6" class="empty">No tweaks match</td></tr>';
    setText('twCount', `${state.tweakSel.size} selected of ${(data.tweaks || []).length}`);
    body.querySelectorAll('.twChk').forEach((c) => on(c, 'onchange', () => {
      if (c.checked) state.tweakSel.add(c.dataset.id); else state.tweakSel.delete(c.dataset.id);
      setText('twCount', `${state.tweakSel.size} selected of ${(data.tweaks || []).length}`);
    }));
    const jr = data.journal || [];
    journal.innerHTML = jr.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Name</th><th>When</th><th></th></tr></thead><tbody>${jr.map((e) => `<tr><td class="mono">${esc(e.id)}</td><td>${esc(e.name || '')}</td><td>${esc(e.time || e.at || '')}</td><td class="actions"><button class="btn btn-sm jUndo" data-id="${esc(e.id)}">Undo</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No journal entries yet</div>';
    journal.querySelectorAll('.jUndo').forEach((b) => on(b, 'onclick', async () => {
      const ok = await confirmDialog('Undo journal entry?', `Restore the recorded previous value for ${b.dataset.id}?`, 'Undo');
      if (!ok || !alive(gen)) return;
      busy(b, async () => {
        const r = await api('tweak_undo_journal', { id: b.dataset.id });
        if (!alive(gen)) return;
        toast((r && r.output) || 'Undone', 'ok');
        const d = await api('tweak_journal');
        if (!alive(gen)) return;
        state.tweakData.journal = d; data.journal = d;
        draw();
      });
    }));
  };
  draw();
  on('twSearch', 'oninput', draw);
  on('twCat', 'onchange', (e) => { state.sub.tweakCat = e.target.value; cat = e.target.value; draw(); });
  const act = async (btn, action, verb) => {
    const ids = [...state.tweakSel];
    if (!ids.length) return toast('Select at least one tweak', 'err');
    const ok = await confirmDialog(`${verb} ${ids.length} tweak(s)?`, `${ids.join('\n')}${state.dry ? '\nDry run is on: nothing will change.' : ''}`, verb);
    if (!ok || !alive(gen)) return;
    busy(btn, async () => {
      const r = await api(action, { ids });
      if (!alive(gen)) return;
      (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err'));
      state.tweakSel.clear();
      await viewTweaks(gen);
    });
  };
  on('twApply', 'onclick', (ev) => act(ev.currentTarget, 'tweak_apply', 'Apply'));
  on('twUndo', 'onclick', (ev) => act(ev.currentTarget, 'tweak_undo', 'Undo'));
  view.querySelectorAll('.presetBtn').forEach((b) => on(b, 'onclick', async () => {
    const p = (data.presets || [])[Number(b.dataset.i)];
    if (!p) return;
    const ok = await confirmDialog(`Apply preset ${p.name}?`, `${p.description || ''}\n\n${p.ids.length} tweak(s):\n${p.ids.join('\n')}`, 'Apply preset');
    if (!ok || !alive(gen)) return;
    busy(b, async () => {
      const r = await api('tweak_apply', { ids: p.ids });
      if (!alive(gen)) return;
      (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err'));
      await viewTweaks(gen);
    });
  }));
  on('dnsRun', 'onclick', (ev) => busy(ev.currentTarget, async () => {
    const r = await api('dns_benchmark');
    if (!alive(gen)) return;
    setText('dnsCurrent', 'Current: ' + ((r.current || []).join(', ') || 'unknown'));
    setHTML('dnsOut', generic(r.providers || []));
  }));
}

// ---------------------------------------------------------------- doctor
async function viewDoctor(gen = state.gen) {
  loading('dashboard', 'Running doctor scan…');
  const data = await api('doctor');
  if (!alive(gen)) return;
  const rep = data.report || {};
  const hw = rep.hardware || {};
  const sec = rep.security || {};
  const findings = rep.findings || [];
  const actions = data.actions || [];
  const scoreCls = rep.score >= 80 ? 'ok' : rep.score >= 55 ? 'warn' : 'bad';
  view.innerHTML = `
    <div class="spread"><div><h2>Doctor</h2><p class="sub">Hardware facts, health findings with fixes, read-only security status and the repair toolbox.</p></div><button class="btn" id="docRescan">${ico('refresh-cw')}Rescan</button></div>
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
      <div class="card"><h5>Disks</h5>${(hw.disks || []).length ? `<div class="table-wrap"><table><thead><tr><th>Model</th><th>Media</th><th class="num">Size</th><th>Health</th><th class="num">Temp</th><th class="num">Wear</th></tr></thead><tbody>${hw.disks.map((d) => `<tr><td>${esc(d.model)}</td><td>${esc(d.media)}</td><td class="num">${fmtBytes(d.size)}</td><td>${esc(d.health)}</td><td class="num">${d.temperature != null ? d.temperature + ' °C' : '—'}</td><td class="num">${d.wear != null ? d.wear + '%' : '—'}</td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No disks reported</div>'}</div>
    </div>
    <h3>Security status <span class="hint">${esc(sec.source || '')}</span></h3>
    <div class="card">${sec.state || sec.checked || sec.summary ? `<p class="hint">${esc(sec.state || sec.summary || '')}</p>` : ''}${generic(sec)}</div>
    <h3>Repair toolbox</h3>
    <div class="table-wrap"><table><thead><tr><th>Action</th><th>Description</th><th>Risk</th><th></th></tr></thead><tbody>${actions.map((a) => `<tr><td><div class="item-title">${esc(a.name)}</div>${a.slow ? '<span class="hint">slow</span>' : ''} ${a.needs_admin ? '<span class="hint">needs admin</span>' : ''}</td><td>${esc(a.desc)}</td><td>${badge(a.risk_label || a.risk, a.risk === 'Safe' ? 'ok' : a.risk === 'Moderate' ? 'warn' : 'bad')}</td><td class="actions"><button class="btn btn-sm docAction" data-id="${esc(a.id)}">Run</button></td></tr>`).join('')}</tbody></table></div>
    <div id="docOut"></div>`;
  on('docRescan', 'onclick', () => setTab('doctor'));
  const runAction = async (btn, id) => {
    const ok = await confirmDialog(`Run repair action ${id}?`, 'This runs a maintenance command on your system. Dry run blocks it.', 'Run');
    if (!ok || !alive(gen)) return;
    busy(btn, async () => {
      const r = await api('doctor_action', { id });
      if (!alive(gen)) return;
      setHTML('docOut', `<h3>Output</h3><pre class="out">${esc(r.output || '')}</pre>`);
      toast('Repair action finished', 'ok');
    });
  };
  view.querySelectorAll('.docAction').forEach((b) => on(b, 'onclick', () => runAction(b, b.dataset.id)));
  view.querySelectorAll('.docTweak').forEach((b) => on(b, 'onclick', async () => {
    const ok = await confirmDialog(`Apply tweak ${b.dataset.id}?`, 'The previous value is recorded in the journal so it can be undone.', 'Apply');
    if (!ok || !alive(gen)) return;
    busy(b, async () => {
      const r = await api('tweak_apply', { ids: [b.dataset.id] });
      if (!alive(gen)) return;
      (r.lines || []).forEach((l) => toast(l, r.ok ? 'ok' : 'err'));
    });
  }));
  view.querySelectorAll('.docOpen').forEach((b) => on(b, 'onclick', () => setTab(b.dataset.tab)));
}

// ---------------------------------------------------------------- free up / memory
async function viewFreeUp(gen = state.gen) {
  const sub = state.sub.freeup || 'quick';
  view.innerHTML = `<h2>Free up</h2><p class="sub">Quick Free Up combines the Quick-tier clean with RAM release. Memory view shows RAM use, top consumers and frees cached/standby memory without closing apps.</p>
    <div class="seg" id="fuSub"><button data-s="quick" class="${sub === 'quick' ? 'active' : ''}">Quick Free Up</button><button data-s="memory" class="${sub === 'memory' ? 'active' : ''}">Memory</button></div><div id="fuBody" style="margin-top:14px">${skelRows(5)}</div>`;
  view.querySelectorAll('#fuSub button').forEach((b) => on(b, 'onclick', () => setTab('freeup', b.dataset.s)));
  const body = $('fuBody');
  if (!body) return;
  if (sub === 'quick') {
    const r = await api('freeup_analyze');
    if (!alive(gen) || !body.isConnected) return;
    const mem = r.memory || {};
    body.innerHTML = `<div class="grid cols-4">
      <div class="stat"><div class="label">Disk junk (Quick tier)</div><div class="value">${fmtBytes(r.disk_bytes)}</div><div class="note">${r.disk_files} files in ${(r.items || []).length} items</div></div>
      <div class="stat"><div class="label">Reclaimable RAM</div><div class="value">${fmtBytes(mem.reclaimable || Math.max(0, (mem.after_available || 0) - (mem.before_available || 0)))}</div><div class="note">analysis only</div></div>
      <div class="stat"><div class="label">Mode</div><div class="value" style="font-size:16px">${r.dry_run ? 'Dry run' : 'Analysis'}</div></div>
      <div class="stat" style="display:flex;align-items:center"><button class="btn btn-primary" id="fuRun" style="width:100%">Run Quick Free Up</button></div>
    </div><h3>Items</h3>${generic(r.items || [])}`;
    on('fuRun', 'onclick', async (ev) => {
      const ok = await confirmDialog('Run Quick Free Up?', `Cleans ${(r.items || []).length} Quick-tier items (${fmtBytes(r.disk_bytes)}) and releases reclaimable memory.${state.dry ? '\nDry run is on: nothing changes.' : ''}`, 'Run now');
      if (!ok || !alive(gen)) return;
      busy(ev.currentTarget, async () => {
        const res = await api('freeup_run');
        if (!alive(gen)) return;
        const mres = res.memory || {};
        toast(`${res.dry_run ? 'Dry run' : 'Done'}: ${fmtBytes(res.disk_bytes)} disk, RAM +${fmtBytes(Math.max(0, (mres.after_available || 0) - (mres.before_available || 0)))}`, 'ok');
        setTab('freeup', 'quick');
      });
    });
  } else {
    const r = await api('memory_info');
    if (!alive(gen) || !body.isConnected) return;
    const usedPct = r.total ? (r.used / r.total) * 100 : 0;
    body.innerHTML = `<div class="grid cols-3">
      <div class="stat"><div class="label">RAM used</div><div class="value">${fmtBytes(r.used)}</div><div class="note">of ${fmtBytes(r.total)}</div>${bar(usedPct)}</div>
      <div class="stat"><div class="label">Available</div><div class="value">${fmtBytes(r.available)}</div></div>
      <div class="stat" style="display:flex;align-items:center"><button class="btn btn-primary" id="memFree" style="width:100%">Free cached memory</button></div>
    </div><h3>Top memory consumers</h3>${generic(r.processes || [])}`;
    on('memFree', 'onclick', async (ev) => {
      const ok = await confirmDialog('Release cached / standby memory?', 'Does not close apps. Dry run blocks it.', 'Free memory');
      if (!ok || !alive(gen)) return;
      busy(ev.currentTarget, async () => {
        const res = await api('memory_free');
        if (!alive(gen)) return;
        toast(`Memory freed: +${fmtBytes(Math.max(0, (res.after_available || 0) - (res.before_available || 0)))}`, 'ok');
        setTab('freeup', 'memory');
      });
    });
  }
}

// ---------------------------------------------------------------- backups
async function viewBackups(gen = state.gen) {
  const sub = state.sub.backups || 'quarantine';
  const data = await api('backups_list');
  if (!alive(gen)) return;
  view.innerHTML = `<h2>Backups</h2><p class="sub">Quarantine sets (restore or purge), registry backup sets (re-import) and the tweak journal (undo any recorded change).</p>
    <div class="seg" id="bkSub"><button data-s="quarantine" class="${sub === 'quarantine' ? 'active' : ''}">Quarantine (${(data.quarantine || []).length})</button><button data-s="registry" class="${sub === 'registry' ? 'active' : ''}">Registry backups (${(data.registry || []).length})</button><button data-s="journal" class="${sub === 'journal' ? 'active' : ''}">Tweak journal (${(data.journal || []).length})</button></div>
    <div id="bkBody" style="margin-top:14px"></div>`;
  view.querySelectorAll('#bkSub button').forEach((b) => on(b, 'onclick', () => setTab('backups', b.dataset.s)));
  const body = $('bkBody');
  if (!body) return;
  const setTable = (list, kind) => list.length ? `<div class="table-wrap"><table><thead><tr><th>Set</th><th class="num">Items</th><th class="num">Size</th><th>Path</th><th></th></tr></thead><tbody>${list.map((s) => `<tr><td>${esc(s.pretty || s.name)}<div class="hint mono">${esc(s.name)}</div></td><td class="num">${s.count}</td><td class="num">${fmtBytes(s.bytes)}</td><td class="hint mono">${esc(s.path || '')}</td><td class="actions">${kind === 'quarantine' ? `<button class="btn btn-sm bkRestore" data-name="${esc(s.name)}">Restore</button><button class="btn btn-sm btn-danger bkPurge" data-name="${esc(s.name)}">Purge</button>` : `<button class="btn btn-sm bkReg" data-name="${esc(s.name)}">Re-import</button>`}</td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No sets</div>';
  if (sub === 'quarantine') {
    body.innerHTML = setTable(data.quarantine || [], 'quarantine');
    body.querySelectorAll('.bkRestore').forEach((b) => on(b, 'onclick', async () => {
      const ok = await confirmDialog('Restore quarantine set?', `Put every file of ${b.dataset.name} back in its original place?${state.dry ? '\nDry run is on.' : ''}`, 'Restore');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { const r = await api('backups_restore_quarantine', { name: b.dataset.name }); if (!alive(gen)) return; toast(r.dry_run ? 'Dry run: nothing restored' : `Restored ${r.restored} item(s)`, 'ok'); setTab('backups', 'quarantine'); });
    }));
    body.querySelectorAll('.bkPurge').forEach((b) => on(b, 'onclick', async () => {
      const ok = await confirmDialog('Purge quarantine set for good?', `This deletes ${b.dataset.name} permanently (link-safe). This cannot be undone.`, 'Purge');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { await api('backups_purge', { name: b.dataset.name }); if (!alive(gen)) return; toast('Quarantine set purged', 'ok'); setTab('backups', 'quarantine'); });
    }));
  } else if (sub === 'registry') {
    body.innerHTML = setTable(data.registry || [], 'registry');
    body.querySelectorAll('.bkReg').forEach((b) => on(b, 'onclick', async () => {
      const ok = await confirmDialog('Re-import registry backup?', `Import every .reg file of ${b.dataset.name}?`, 'Re-import');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { const r = await api('backups_restore_registry', { name: b.dataset.name }); if (!alive(gen)) return; toast(r.dry_run ? 'Dry run' : `Imported ${r.imported} registry file(s)`, 'ok'); });
    }));
  } else {
    const jr = data.journal || [];
    body.innerHTML = jr.length ? `<div class="table-wrap"><table><thead><tr><th>ID</th><th>Name</th><th>When</th><th></th></tr></thead><tbody>${jr.map((e) => `<tr><td class="mono">${esc(e.id)}</td><td>${esc(e.name || '')}</td><td>${esc(e.time || e.at || '')}</td><td class="actions"><button class="btn btn-sm jUndo" data-id="${esc(e.id)}">Undo</button></td></tr>`).join('')}</tbody></table></div>` : '<div class="empty">No journal entries</div>';
    body.querySelectorAll('.jUndo').forEach((b) => on(b, 'onclick', async () => {
      const ok = await confirmDialog('Undo journal entry?', `Restore the recorded previous value for ${b.dataset.id}?`, 'Undo');
      if (!ok || !alive(gen)) return;
      busy(b, async () => { const r = await api('tweak_undo_journal', { id: b.dataset.id }); if (!alive(gen)) return; toast(r.output || 'Undone', 'ok'); setTab('backups', 'journal'); });
    }));
  }
}
