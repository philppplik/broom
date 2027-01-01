//! Broom desktop backend: one Tauri command (`api`) that dispatches every action to the
//! Broom library modules, so the desktop app has the same modules as the CLI and TUI.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use broom::util::{self, fs as bfs};
use broom::{
    about, backups, boot, clean, doctor, dupes, game, history, install, locks, manifest, monitor, netdiag, plan, profile, quick, report,
    report_html, rules, schedule, session, settings, smart, timeline, tree, tweaks, uninstall, update, updates,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::Manager;

mod setup;

static HW_CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
static SEC_CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
static BAT_CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);

fn sp(p: &Value, k: &str) -> String {
    p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}
fn bp(p: &Value, k: &str) -> bool {
    p.get(k).and_then(|v| v.as_bool()).unwrap_or(false)
}
fn up(p: &Value, k: &str, d: usize) -> usize {
    p.get(k).and_then(|v| v.as_u64()).map(|x| x as usize).unwrap_or(d)
}
fn u64p(p: &Value, k: &str, d: u64) -> u64 {
    p.get(k).and_then(|v| v.as_u64()).unwrap_or(d)
}
fn strs(p: &Value, k: &str) -> Vec<String> {
    p.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}
fn paths(p: &Value, k: &str) -> Vec<PathBuf> {
    strs(p, k).into_iter().map(|s| util::expand_env(&s)).filter(|s| !s.trim().is_empty()).map(PathBuf::from).collect()
}
fn j<T: serde::Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}
fn now_unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

// ---------------------------------------------------------------- cached hardware / battery

fn cached_hardware() -> Value {
    let mut g = HW_CACHE.lock().unwrap();
    if let Some((at, v)) = g.as_ref() {
        if at.elapsed() < Duration::from_secs(30) {
            return v.clone();
        }
    }
    let v = j(doctor::hardware()).unwrap_or(Value::Null);
    *g = Some((Instant::now(), v.clone()));
    v
}

fn cached_security() -> Value {
    let mut g = SEC_CACHE.lock().unwrap();
    if let Some((at, v)) = g.as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            return v.clone();
        }
    }
    let v = j(doctor::security()).unwrap_or(Value::Null);
    *g = Some((Instant::now(), v.clone()));
    v
}

#[cfg(windows)]
fn battery_live() -> Value {
    let script = r#"$ErrorActionPreference='SilentlyContinue';$b=Get-CimInstance Win32_Battery | Select-Object -First 1; if($b){$s=switch([int]$b.BatteryStatus){1{'Discharging'}2{'Charging (AC)'}3{'Fully charged'}4{'Low'}6{'Charging'}7{'Charging (high)'}8{'Charging (low)'}9{'Charging (critical)'}11{'Partially charged'}default{'On battery'}}; [pscustomobject]@{percent=[int]$b.EstimatedChargeRemaining;status=$s} | ConvertTo-Json -Compress}else{'null'}"#;
    util::ps(script).ok().and_then(|o| serde_json::from_str::<Value>(o.trim()).ok()).filter(|v| !v.is_null()).unwrap_or(Value::Null)
}

#[cfg(target_os = "macos")]
fn battery_live() -> Value {
    let Ok(out) = util::run("pmset", &["-g", "batt"]) else { return Value::Null };
    let pct = out.split('%').next().and_then(|s| s.split_whitespace().last()).and_then(|n| n.parse::<u64>().ok());
    let low = out.to_lowercase();
    let status = if low.contains("charged") {
        "Fully charged"
    } else if low.contains("charging") {
        "Charging"
    } else if low.contains("discharging") {
        "Discharging"
    } else {
        "On battery"
    };
    match pct {
        Some(p) => json!({"percent": p, "status": status}),
        None => Value::Null,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn battery_live() -> Value {
    let base = Path::new("/sys/class/power_supply");
    let Ok(rd) = std::fs::read_dir(base) else { return Value::Null };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = e.path();
        let pct = std::fs::read_to_string(dir.join("capacity")).ok().and_then(|s| s.trim().parse::<u64>().ok());
        let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default().trim().to_string();
        if let Some(p) = pct {
            return json!({"percent": p, "status": status});
        }
    }
    Value::Null
}

fn cached_battery() -> Value {
    let mut g = BAT_CACHE.lock().unwrap();
    if let Some((at, v)) = g.as_ref() {
        if at.elapsed() < Duration::from_secs(15) {
            return v.clone();
        }
    }
    let v = battery_live();
    *g = Some((Instant::now(), v.clone()));
    v
}

// ---------------------------------------------------------------- helpers for lists

fn startup_json() -> Result<Value, String> {
    let items = uninstall::startup::list();
    let v: Vec<Value> = items
        .iter()
        .map(|s| {
            json!({
                "name": s.name, "command": s.command, "location": s.location,
                "enabled": s.enabled, "broken": s.broken,
                "source": j(&s.source).unwrap_or(Value::Null),
                "category": boot::startup_category(&s.name, &s.command),
            })
        })
        .collect();
    Ok(Value::Array(v))
}

fn offer_json(o: &install::Offer) -> Value {
    json!({
        "key": o.app.key, "name": o.app.name, "description": o.app.description,
        "category": o.app.category, "homepage": o.app.homepage, "foss": o.app.foss,
        "available": o.plan.is_some(),
        "manager": o.plan.as_ref().map(|p| p.manager),
        "command": o.plan.as_ref().map(|p| p.display()),
        "needs_admin": o.plan.as_ref().map(|p| p.needs_admin).unwrap_or(false),
        "note": o.plan.as_ref().map(|p| p.note.clone()),
        "reason": o.reason,
    })
}

fn clean_items_json(tier: u8) -> Value {
    let items: Vec<Value> = clean::catalog()
        .into_iter()
        .filter(|i| (i.tier as usize) <= tier as usize || tier == 0)
        .map(|i| {
            json!({
                "id": i.id, "category": i.category, "name": i.name, "tier": i.tier,
                "risk": i.risk, "risk_label": i.risk.label(), "desc": i.desc,
                "slow": i.slow, "delta": i.delta, "procs": i.procs,
            })
        })
        .collect();
    Value::Array(items)
}

fn backup_sets_json(dir: &str) -> Value {
    Value::Array(
        backups::list(dir)
            .iter()
            .map(|s| json!({"name": s.name, "pretty": backups::pretty(&s.name), "count": s.count, "bytes": s.bytes, "path": s.path}))
            .collect(),
    )
}

fn tweak_item_json(t: &tweaks::Tweak) -> Value {
    let state = match tweaks::state(t) {
        tweaks::State::Applied => "applied",
        tweaks::State::NotApplied => "not applied",
        tweaks::State::Unknown => "unknown",
    };
    let undo = format!("{:?}", t.undo_kind()).to_lowercase();
    let mut v = j(t).unwrap_or(Value::Null);
    v["state"] = json!(state);
    v["undo_kind"] = json!(undo);
    v
}

fn manifest_restore_json(items: &[manifest::RestoreItem]) -> Value {
    Value::Array(
        items
            .iter()
            .map(|r| {
                json!({
                    "key": r.app.key, "name": r.app.name, "installed_as": r.app.installed_as,
                    "status": r.status, "actionable": r.actionable(),
                    "manager": r.plan.as_ref().map(|p| p.manager),
                    "command": r.plan.as_ref().map(|p| p.display()),
                    "needs_admin": r.plan.as_ref().map(|p| p.needs_admin).unwrap_or(false),
                    "reason": r.reason,
                })
            })
            .collect(),
    )
}

fn ok_or_err<T>(r: Result<T, String>) -> Result<Value, String>
where
    T: serde::Serialize,
{
    r.and_then(j)
}

// ---------------------------------------------------------------- dispatch

fn dispatch(action: &str, p: &Value) -> Result<Value, String> {
    match action {
        "state" => Ok(json!({
            "version": util::VERSION,
            "os": util::sys::os_pretty(),
            "arch": util::native_arch(),
            "data_dir": util::data_dir().display().to_string(),
            "home": util::home().display().to_string(),
            "admin": util::is_admin(),
            "dry_run": bfs::dry(),
            "custom_titlebar": cfg!(windows),
            "settings": j(settings::load())?,
            "themes": broom::tui::theme::THEMES.iter().map(|t| json!({"key": t.key, "name": t.label})).collect::<Vec<_>>(),
        })),
        "set_dry_run" => {
            let on = bp(p, "on");
            bfs::DRY_RUN.store(on, Ordering::Relaxed);
            let mut s = settings::load();
            s.dry_run = on;
            settings::save(&s)?;
            Ok(json!({"dry_run": bfs::dry()}))
        }
        "ui_remember" => {
            let mut s = settings::load();
            if let Some(tab) = p.get("tab").and_then(|v| v.as_str()) {
                let tab = tab.trim();
                if !tab.is_empty() && tab.len() <= 32 {
                    s.desktop_tab = tab.to_string();
                }
            }
            if let Some(tool) = p.get("tool").and_then(|v| v.as_str()) {
                let tool = tool.trim();
                if !tool.is_empty() && tool.len() <= 32 {
                    s.desktop_tool = tool.to_string();
                }
            }
            if let Some(m) = p.get("maximized").and_then(|v| v.as_bool()) {
                s.window_max = m;
            }
            if let (Some(w), Some(h)) = (
                p.get("width").and_then(|v| v.as_u64()),
                p.get("height").and_then(|v| v.as_u64()),
            ) {
                if w >= 400 && h >= 300 && w <= 10000 && h <= 10000 {
                    s.window_w = w as u32;
                    s.window_h = h as u32;
                }
            }
            settings::save(&s)?;
            Ok(json!({"ok": true}))
        }
        "dashboard" => {
            let sample = monitor::sample();
            let load = std::fs::read_to_string("/proc/loadavg").ok().and_then(|s| s.split_whitespace().next().map(str::to_string));
            Ok(json!({
                "time": sample.time,
                "monitor": j(&sample)?,
                "loadavg": load,
                "dry_run": bfs::dry(),
                "admin": util::is_admin(),
                "version": util::VERSION,
                "os": util::sys::os_pretty(),
                "arch": util::native_arch(),
            }))
        }
        // Hardware, security and live battery use PowerShell/CIM and can take several seconds on
        // cold start, so the UI loads them separately and keeps showing CPU/RAM right away.
        "dashboard_extra" => Ok(json!({
            "hardware": cached_hardware(),
            "battery_live": cached_battery(),
            "security": cached_security(),
        })),
        "version" => Ok(json!({
            "name": "broom", "version": util::VERSION, "os": util::sys::os_pretty(),
            "arch": util::native_arch(), "data_dir": util::data_dir().display().to_string(),
            "repository": "https://github.com/philppplik/broom",
            "admin": util::is_admin(), "dry_run": bfs::dry(),
        })),
        "about" => {
            let mut v = about::info();
            if let Some(obj) = v.as_object_mut() {
                obj.insert("text".into(), json!(about::text()));
            }
            Ok(v)
        }
        "open_data_dir" => {
            util::open_in_file_manager(&util::data_dir());
            Ok(json!({"ok": true}))
        }

        // ------------------------------------------------ doctor
        "doctor" => {
            let r = doctor::scan();
            let actions: Vec<Value> = doctor::actions()
                .into_iter()
                .map(|a| json!({"id": a.id, "name": a.name, "desc": a.desc, "risk": a.risk, "risk_label": a.risk.label(), "slow": a.slow, "needs_admin": a.needs_admin}))
                .collect();
            Ok(json!({"report": j(&r)?, "actions": actions}))
        }
        "doctor_action" => {
            let id = sp(p, "id");
            let out = doctor::run_action(&id)?;
            Ok(json!({"output": out}))
        }
        "doctor_security" => Ok(cached_security()),
        "doctor_hardware" => Ok(cached_hardware()),

        // ------------------------------------------------ clean
        "clean_catalog" => Ok(clean_items_json(0)),
        "clean_analyze" => {
            let tier = up(p, "tier", 2) as u8;
            let ids = strs(p, "ids");
            let items = clean::catalog();
            let chosen: Vec<_> = items
                .into_iter()
                .filter(|i| !ids.is_empty() && ids.iter().any(|x| x == i.id) || ids.is_empty() && i.tier <= tier)
                .collect();
            bfs::set_thread_dry(true);
            let mut out = Vec::new();
            let mut bytes = 0u64;
            let mut files = 0u64;
            for it in &chosen {
                let o = clean::execute(it);
                bytes += o.bytes;
                files += o.files;
                out.push(json!({
                    "id": it.id, "name": it.name, "category": it.category, "tier": it.tier,
                    "risk": it.risk, "risk_label": it.risk.label(), "bytes": o.bytes,
                    "files": o.files, "note": o.note, "slow": it.slow,
                }));
            }
            bfs::set_thread_dry(false);
            Ok(json!({"dry_run": true, "tier": tier, "bytes": bytes, "files": files, "items": out}))
        }
        "clean_run" => {
            let tier = up(p, "tier", 1) as u8;
            let ids = strs(p, "ids");
            let items = clean::catalog();
            let chosen: Vec<_> = items
                .into_iter()
                .filter(|i| {
                    !ids.is_empty() && ids.iter().any(|x| x == i.id) || ids.is_empty() && i.tier <= tier && i.risk != util::Risk::Aggressive
                })
                .collect();
            let dry = bfs::dry();
            if !dry {
                #[cfg(windows)]
                {
                    util::reg::new_backup_set();
                    if util::is_admin() {
                        util::create_restore_point("Broom clean");
                    }
                }
            }
            let mut out = Vec::new();
            let mut bytes = 0u64;
            let mut files = 0u64;
            for it in &chosen {
                let o = clean::execute(it);
                bytes += o.bytes;
                files += o.files;
                out.push(json!({"id": it.id, "name": it.name, "bytes": o.bytes, "files": o.files, "note": o.note}));
            }
            Ok(
                json!({"dry_run": dry, "tier": tier, "bytes": bytes, "files": files, "restore_point": if dry { Value::Null } else { json!(cfg!(windows) && util::is_admin()) }, "items": out}),
            )
        }

        // ------------------------------------------------ uninstall + startup
        "uninstall_list" => {
            let mut v = uninstall::list();
            if bp(p, "measure") {
                uninstall::measure(&mut v);
            }
            j(v)
        }
        "uninstall_run" => {
            let id = sp(p, "id");
            let all = uninstall::list();
            let Some(prog) = all.iter().find(|x| x.id == id || x.name.eq_ignore_ascii_case(&id)).cloned() else {
                return Err(format!("unknown program '{id}'"));
            };
            if prog.protected {
                return Err(format!("{} is a protected system component", prog.name));
            }
            let mode = if sp(p, "mode") == "interactive" { uninstall::UninstallMode::Interactive } else { uninstall::UninstallMode::Auto };
            let rep = uninstall::uninstall(&prog, mode);
            let mut extra = json!({});
            if rep.ok() && !bfs::dry() {
                let now = uninstall::list();
                let rests = uninstall::scan_leftovers(&prog, &now);
                if !rests.is_empty() {
                    let (n, bytes, dir) = uninstall::remove_leftovers(&prog.name, &rests);
                    extra = json!({"leftovers_found": rests.len(), "leftovers_moved": n, "leftover_bytes": bytes, "quarantine_dir": dir.display().to_string()});
                }
            }
            Ok(json!({"report": j(&rep)?, "cleanup": extra}))
        }
        "uninstall_leftovers" => {
            let id = sp(p, "id");
            let all = uninstall::list();
            let Some(prog) = all.iter().find(|x| x.id == id || x.name.eq_ignore_ascii_case(&id)).cloned() else {
                return Err(format!("unknown program '{id}'"));
            };
            j(uninstall::scan_leftovers(&prog, &all))
        }
        "startup_list" => startup_json(),
        "startup_toggle" => {
            let idx = up(p, "index", usize::MAX);
            let on = bp(p, "enabled");
            let items = uninstall::startup::list();
            let Some(item) = items.get(idx) else { return Err("startup entry not found".into()) };
            uninstall::startup::set_enabled(item, on)?;
            startup_json()
        }
        "startup_delete" => {
            let idx = up(p, "index", usize::MAX);
            let items = uninstall::startup::list();
            let Some(item) = items.get(idx) else { return Err("startup entry not found".into()) };
            uninstall::startup::delete(item)?;
            startup_json()
        }

        // ------------------------------------------------ install catalogue
        "install_catalog" => {
            let offers = install::offered();
            let q = sp(p, "query").to_lowercase();
            let v: Vec<Value> = offers
                .iter()
                .filter(|o| {
                    q.is_empty()
                        || o.app.name.to_lowercase().contains(&q)
                        || o.app.key.to_lowercase().contains(&q)
                        || o.app.category.to_lowercase().contains(&q)
                })
                .map(offer_json)
                .collect();
            Ok(Value::Array(v))
        }
        "install_run" => {
            let key = sp(p, "key");
            let offers = install::offered();
            let Some(o) = install::find(&offers, &key) else { return Err(format!("app '{key}' not found in the catalog")) };
            let Some(plan) = o.plan.as_ref() else { return Err(o.reason.clone()) };
            let out = install::run(plan)?;
            Ok(json!({"output": out, "command": plan.display()}))
        }

        // ------------------------------------------------ tweaks + dns
        "tweaks_list" => {
            let catalog = tweaks::catalog();
            let v: Vec<Value> = catalog.iter().map(tweak_item_json).collect();
            let presets: Vec<Value> =
                tweaks::presets().into_iter().map(|(name, desc, ids)| json!({"name": name, "description": desc, "ids": ids})).collect();
            Ok(json!({
                "tweaks": v,
                "categories": tweaks::categories(),
                "presets": presets,
                "journal": j(tweaks::journal())?,
            }))
        }
        "tweak_apply" => {
            let ids = strs(p, "ids");
            let catalog = tweaks::catalog();
            let mut lines = Vec::new();
            let mut ok = true;
            for id in ids {
                match catalog.iter().find(|t| t.id.eq_ignore_ascii_case(&id)) {
                    Some(t) => match tweaks::apply(t) {
                        Ok(()) => lines.push(format!("applied {} ({})", t.name, t.id)),
                        Err(e) => {
                            ok = false;
                            lines.push(format!("failed {}: {e}", t.id));
                        }
                    },
                    None => {
                        ok = false;
                        lines.push(format!("unknown tweak '{id}'"));
                    }
                }
            }
            Ok(json!({"ok": ok, "lines": lines}))
        }
        "tweak_undo" => {
            let ids = strs(p, "ids");
            let catalog = tweaks::catalog();
            let mut lines = Vec::new();
            let mut ok = true;
            for id in ids {
                match catalog.iter().find(|t| t.id.eq_ignore_ascii_case(&id)) {
                    Some(t) => match tweaks::undo(t) {
                        Ok(()) => lines.push(format!("undone {} ({})", t.name, t.id)),
                        Err(e) => {
                            ok = false;
                            lines.push(format!("failed {}: {e}", t.id));
                        }
                    },
                    None => {
                        ok = false;
                        lines.push(format!("unknown tweak '{id}'"));
                    }
                }
            }
            Ok(json!({"ok": ok, "lines": lines}))
        }
        "tweak_journal" => j(tweaks::journal()),
        "tweak_undo_journal" => {
            let id = sp(p, "id");
            let out = tweaks::undo_journal_entry(&id)?;
            Ok(json!({"output": out}))
        }
        "dns_benchmark" => {
            let mut list = tweaks::dns::providers();
            tweaks::dns::benchmark(&mut list);
            Ok(json!({"current": tweaks::dns::current(), "providers": j(&list)?}))
        }

        // ------------------------------------------------ free up / memory
        "freeup_analyze" => j(quick::analyze()),
        "freeup_run" => j(quick::run(|_, _, _| {})),
        "memory_info" => j(util::mem::info(12)),
        "memory_free" => j(util::mem::free()),

        // ------------------------------------------------ backups
        "backups_list" => Ok(json!({
            "quarantine": backup_sets_json("Quarantine"),
            "registry": backup_sets_json("Backups"),
            "journal": j(tweaks::journal())?,
        })),
        "backups_restore_quarantine" => {
            let name = sp(p, "name");
            let sets = backups::list_quarantine();
            let set = backups::resolve(&sets, &name)?;
            if bfs::dry() {
                return Ok(json!({"dry_run": true, "restored": 0, "set": set.name}));
            }
            let n = bfs::restore_quarantine(&set.path);
            Ok(json!({"restored": n, "set": set.name}))
        }
        "backups_purge" => {
            let name = sp(p, "name");
            let sets = backups::list_quarantine();
            let set = backups::resolve(&sets, &name)?;
            backups::purge(set)?;
            Ok(json!({"ok": true, "set": set.name, "dry_run": bfs::dry()}))
        }
        "backups_restore_registry" => {
            let name = sp(p, "name");
            let sets = backups::list("Backups");
            let set = backups::resolve(&sets, &name)?;
            if bfs::dry() {
                return Ok(json!({"dry_run": true, "imported": 0}));
            }
            #[cfg(windows)]
            {
                let mut n = 0;
                if let Ok(rd) = std::fs::read_dir(&set.path) {
                    for f in rd.flatten() {
                        if f.path().extension().map(|x| x.eq_ignore_ascii_case("reg")).unwrap_or(false) && util::reg::import(&f.path()) {
                            n += 1;
                        }
                    }
                }
                Ok(json!({"imported": n, "set": set.name}))
            }
            #[cfg(not(windows))]
            {
                let _ = set;
                Err("registry backup import is only available on Windows".into())
            }
        }

        // ------------------------------------------------ tools
        "tree" => {
            let raw = sp(p, "path");
            let root = if raw.trim().is_empty() { util::home() } else { util::expand_env(&raw).into() };
            let top = up(p, "top", 40);
            let entries = tree::children(&root, top);
            let largest = tree::largest_files(&root, top);
            Ok(json!({"path": root.display().to_string(), "entries": j(&entries)?, "largest": j(&largest)?}))
        }
        "tree_quarantine" => {
            let path = util::expand_env(&sp(p, "path"));
            let e = tree::quarantine(Path::new(&path))?;
            j(e)
        }
        "treemap" => {
            let raw = sp(p, "path");
            let root = if raw.trim().is_empty() { util::home() } else { util::expand_env(&raw).into() };
            let entries = tree::children(&root, 300);
            Ok(json!({"path": root.display().to_string(), "entries": j(&entries)?}))
        }
        "dupes" => {
            let roots = paths(p, "paths");
            let roots = if roots.is_empty() { dupes::default_roots() } else { roots };
            let min_bytes = u64p(p, "min_mb", 1).saturating_mul(1024 * 1024);
            let groups = dupes::find_duplicates(&roots, min_bytes);
            let v: Vec<Value> = groups
                .iter()
                .map(|g| json!({"size": g.size, "hash": g.hash, "wasted": g.wasted(), "files": g.files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>(), "extras": g.extras().iter().map(|f| f.display().to_string()).collect::<Vec<_>>()}))
                .collect();
            Ok(
                json!({"roots": roots.iter().map(|r| r.display().to_string()).collect::<Vec<_>>(), "groups": v, "wasted": groups.iter().map(|g| g.wasted()).sum::<u64>()}),
            )
        }
        "dupes_quarantine" => {
            let roots = paths(p, "paths");
            let roots = if roots.is_empty() { dupes::default_roots() } else { roots };
            let min_bytes = u64p(p, "min_mb", 1).saturating_mul(1024 * 1024);
            let groups = dupes::find_duplicates(&roots, min_bytes);
            let sum = dupes::quarantine_extras(&groups);
            j(sum)
        }
        "locks" => {
            let list = paths(p, "paths");
            let mut out = Vec::new();
            for path in list {
                let holders = locks::who_locks(&path);
                out.push(json!({
                    "path": path.display().to_string(),
                    "holders": j(&holders)?,
                    "hint": locks::explain(&path, &holders),
                }));
            }
            Ok(Value::Array(out))
        }
        "manifest_info" => {
            let path = manifest::default_path();
            let m = if path.exists() { manifest::load(&path).ok() } else { None };
            let preview = m.as_ref().map(|x| manifest_restore_json(&manifest::restore_preview(x)));
            Ok(
                json!({"path": path.display().to_string(), "exists": m.is_some(), "manifest": m.map(|x| j(x)).transpose()?.unwrap_or(Value::Null), "restore_preview": preview.unwrap_or(Value::Null)}),
            )
        }
        "manifest_export" => {
            let m = manifest::export();
            let path = manifest::default_path();
            manifest::save(&m, &path)?;
            Ok(json!({"path": path.display().to_string(), "manifest": j(&m)?}))
        }
        "manifest_restore_run" => {
            let path = manifest::default_path();
            let m = manifest::load(&path)?;
            let items = manifest::restore_preview(&m);
            let mut results = Vec::new();
            for it in items {
                if it.actionable() {
                    if let Some(pl) = &it.plan {
                        let r = install::run(pl);
                        results.push(json!({"key": it.app.key, "name": it.app.name, "ok": r.is_ok(), "output": r.unwrap_or_else(|e| e), "command": pl.display()}));
                    }
                }
            }
            Ok(json!({"results": results, "dry_run": bfs::dry()}))
        }
        "outdated" => j(updates::scan()),
        "outdated_preview" => {
            let q = sp(p, "query");
            let radar = updates::scan();
            let Some(o) = updates::find(&radar, &q) else { return Err(format!("no outdated app matches '{q}'")) };
            let p = install::platform();
            let avail = |_name: &str| match p {
                install::Platform::Windows => cfg!(windows) && util::has_cmd("winget"),
                install::Platform::Macos => util::has_cmd("brew"),
                install::Platform::Linux => util::has_cmd("flatpak") || util::has_cmd("apt-get"),
            };
            match updates::plan_for(o, p, &avail) {
                Ok(plan) => Ok(
                    json!({"app": j(o)?, "manager": plan.manager, "command": plan.display(), "needs_admin": plan.needs_admin, "note": plan.note}),
                ),
                Err(e) => Ok(json!({"app": j(o)?, "error": e})),
            }
        }
        "outdated_run" => {
            let q = sp(p, "query");
            let radar = updates::scan();
            let Some(o) = updates::find(&radar, &q) else { return Err(format!("no outdated app matches '{q}'")) };
            let p = install::platform();
            let avail = |_name: &str| match p {
                install::Platform::Windows => cfg!(windows) && util::has_cmd("winget"),
                install::Platform::Macos => util::has_cmd("brew"),
                install::Platform::Linux => util::has_cmd("flatpak") || util::has_cmd("apt-get"),
            };
            let plan = updates::plan_for(o, p, &avail)?;
            let out = install::run(&plan)?;
            Ok(json!({"output": out, "command": plan.display()}))
        }
        "boot" => j(boot::analyze()),
        "history" => {
            let snaps = history::list();
            let trend = history::trend_for(&snaps, 7, now_unix());
            Ok(json!({"snapshots": j(&snaps)?, "trend": j(&trend)?}))
        }
        "history_record" => ok_or_err(history::record()),
        "net" => j(netdiag::diagnose()),
        "net_save_baseline" => {
            let r = netdiag::diagnose();
            let b = netdiag::save_baseline(&r)?;
            Ok(json!({"baseline": j(&b)?, "report": j(&r)?, "dry_run": bfs::dry()}))
        }
        "net_baseline" => Ok(json!({"baseline": j(netdiag::load_baseline())?})),
        "sessions" => j(session::list()),
        "session_show" => {
            let id = sp(p, "id");
            let all = session::list();
            let s = session::resolve(&all, &id)?;
            j(s)
        }
        "session_rollback" => {
            let id = sp(p, "id");
            let preview = bp(p, "preview");
            let all = session::list();
            let s = session::resolve(&all, &id)?;
            let rep = session::rollback(&s.id, preview)?;
            j(rep)
        }
        "smart" => {
            let hist = smart::load_history();
            let cur = smart::collect();
            let trends = smart::build_trends(&hist, &cur);
            Ok(json!({"disks": j(&cur)?, "trends": j(&trends)?, "history_len": hist.len()}))
        }
        "smart_record" => ok_or_err(smart::record_now()),
        "plans" => {
            let all = plan::list();
            let v: Vec<Value> = all.iter().map(|(name, pl)| json!({"name": name, "plan": pl})).collect();
            Ok(Value::Array(v))
        }
        "plan_show" => {
            let name = sp(p, "name");
            let pl = plan::resolve(&name)?;
            let steps = plan::preview(&pl);
            Ok(json!({"plan": j(&pl)?, "steps": j(&steps)?}))
        }
        "plan_run" => {
            let name = sp(p, "name");
            let pl = plan::resolve(&name)?;
            let rep = plan::run(&pl, false)?;
            j(rep)
        }
        "timeline" => j(timeline::build()),
        // ------------------------------------------------ rules, schedule, profiles
        "rules_get" => ok_or_err(Ok(rules::load())),
        "rules_add_protected" => {
            let mut r = rules::load();
            rules::add_protected(&mut r, &sp(p, "path"))?;
            rules::save(&r)?;
            ok_or_err(Ok(r))
        }
        "rules_remove_protected" => {
            let mut r = rules::load();
            rules::remove_protected(&mut r, &sp(p, "path"));
            rules::save(&r)?;
            ok_or_err(Ok(r))
        }
        "rules_add_age" => {
            let mut r = rules::load();
            let days = u64p(p, "days", 7).min(u32::MAX as u64) as u32;
            rules::add_age(&mut r, &sp(p, "path"), days)?;
            rules::save(&r)?;
            ok_or_err(Ok(r))
        }
        "rules_remove_age" => {
            let mut r = rules::load();
            rules::remove_age(&mut r, &sp(p, "path"));
            rules::save(&r)?;
            ok_or_err(Ok(r))
        }
        "schedule_status" => ok_or_err(Ok(schedule::status())),
        "schedule_install" => {
            let flavor = schedule::Flavor::from_key(&sp(p, "flavor")).ok_or("choose weekly or daily")?;
            let msg = schedule::install(flavor, bfs::dry())?;
            Ok(json!({"ok": true, "message": msg, "dry_run": bfs::dry(), "status": j(schedule::status())?}))
        }
        "schedule_remove" => {
            let msg = schedule::remove(bfs::dry())?;
            Ok(json!({"ok": true, "message": msg, "dry_run": bfs::dry(), "status": j(schedule::status())?}))
        }
        "schedule_run" => {
            let msg = schedule::run_now()?;
            Ok(json!({"ok": true, "message": msg}))
        }
        "profiles_list" => {
            let v: Vec<Value> = profile::system_profiles()
                .into_iter()
                .map(|s| json!({"key": s.key, "name": s.name, "description": s.description, "theme": s.theme, "clean": s.clean, "tweaks": s.tweaks}))
                .collect();
            Ok(json!({"system": v, "portable": j(profile::export())?}))
        }
        "profile_show" => {
            let key = sp(p, "key");
            let Some(pl) = profile::system_profiles().into_iter().find(|x| x.key.eq_ignore_ascii_case(&key)) else {
                return Err(format!("unknown profile '{key}'"));
            };
            Ok(
                json!({"key": pl.key, "name": pl.name, "description": pl.description, "theme": pl.theme, "clean": pl.clean, "tweaks": pl.tweaks, "lines": profile::preview_system(&pl)}),
            )
        }
        "profile_apply" => {
            let key = sp(p, "key");
            let lines = profile::apply_system(&key, true, bfs::dry())?;
            Ok(json!({"ok": true, "lines": lines, "dry_run": bfs::dry()}))
        }
        "profile_export" => ok_or_err(Ok(profile::export())),
        "profile_import" => {
            let text = sp(p, "text");
            let apply = bp(p, "apply");
            let dir = util::sub_dir("Profiles");
            std::fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
            let path = dir.join("import-temp.json");
            std::fs::write(&path, text).map_err(|e| format!("could not save import file: {e}"))?;
            let rep = profile::import_file(&path, apply, bfs::dry())?;
            j(rep)
        }

        // ------------------------------------------------ settings, report, update, games
        "settings_get" => ok_or_err(Ok(settings::load())),
        "settings_set" => {
            let key = sp(p, "key");
            let on = bp(p, "on");
            let mut s = settings::load();
            settings::set(&mut s, &key, on)?;
            settings::save(&s)?;
            ok_or_err(Ok(s))
        }
        "settings_theme" => {
            let name = sp(p, "theme");
            let mut s = settings::load();
            let key = settings::set_theme(&mut s, &name)?;
            settings::save(&s)?;
            Ok(json!({"settings": j(&s)?, "theme": key}))
        }
        "settings_report_theme" => {
            let name = sp(p, "theme");
            let mut s = settings::load();
            let key = settings::set_report_theme(&mut s, &name)?;
            settings::save(&s)?;
            Ok(json!({"settings": j(&s)?, "theme": key}))
        }
        "report" => {
            let fmt = sp(p, "format");
            if fmt == "html" {
                let mut theme = sp(p, "theme");
                if theme.trim().is_empty() {
                    theme = settings::load().report_theme;
                }
                let html = report_html::build_html(&theme)?;
                Ok(json!({"format": "html", "text": html, "theme": theme}))
            } else {
                let r = report::build();
                let md = report::render_markdown(&r);
                Ok(json!({"format": "markdown", "text": md, "report": j(&r)?}))
            }
        }
        "update_check" => {
            let (check, release) = update::check()?;
            Ok(json!({"check": j(&check)?, "release": j(&release)?}))
        }
        "games_list" => Ok(game::catalog_json()),
        "fonts_themes" => Ok(Value::Array(broom::tui::theme::THEMES.iter().map(|t| json!({"key": t.key, "name": t.label})).collect())),
        // ------------------------------------------------ setup wizard (Linux)
        "setup_status" => {
            let mut v = setup::status();
            if let Some(o) = v.as_object_mut() {
                o.insert("custom_titlebar".into(), json!(cfg!(windows)));
            }
            Ok(v)
        }
        "setup_check" => Ok(setup::check()),
        "setup_install" => Ok(setup::install(bp(p, "menu"), bp(p, "command"), bp(p, "desktop_shortcut"))),
        "setup_uninstall" => Ok(setup::uninstall(bp(p, "keep_data"), bp(p, "confirm"))),
        "setup_dismiss" => Ok(setup::dismiss()),
        "setup_update_run" => setup::update_run(),
        "setup_open_url" => setup::open_url(&sp(p, "url")),
        _ => Err(format!("unknown action '{action}'")),
    }
}

#[tauri::command]
async fn api(action: String, params: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || dispatch(&action, &params)).await.map_err(|e| format!("background task failed: {e}"))?
}

/// Close the setup wizard window ("Not now", "Close", "Done"). The main app keeps running.
#[tauri::command]
fn setup_window_close(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("setup") {
        let _ = w.close();
    }
}

/// Close the wizard and bring the Broom dashboard to the front ("Open Broom").
#[tauri::command]
fn setup_window_show_main(app: tauri::AppHandle) {
    if let Some(m) = app.get_webview_window("main") {
        let _ = m.show();
        let _ = m.unminimize();
        let _ = m.set_focus();
    }
    if let Some(s) = app.get_webview_window("setup") {
        let _ = s.close();
    }
}

/// Start the (newly updated) binary again and quit this process ("Restart Broom" after an update).
#[tauri::command]
fn setup_restart(app: tauri::AppHandle) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let saved = settings::load();
            if saved.dry_run {
                bfs::DRY_RUN.store(true, Ordering::Relaxed);
            }
            let args: Vec<String> = std::env::args().collect();
            if args.iter().any(|a| a == "--uninstall") {
                setup::set_uninstall_hint();
            }
            // Windows: draw our own titlebar (app-native window controls, no native frame).
            #[cfg(windows)]
            for label in ["main", "setup"] {
                if let Some(w) = app.get_webview_window(label) {
                    let _ = w.set_decorations(false);
                }
            }
            if let Some(m) = app.get_webview_window("main") {
                if saved.window_w >= 980 && saved.window_h >= 640 {
                    let _ = m.set_size(tauri::Size::Logical(tauri::LogicalSize::new(saved.window_w as f64, saved.window_h as f64)));
                }
                if saved.window_max {
                    let _ = m.maximize();
                }
            }
            let forced = args.iter().any(|a| a == "--setup");
            if forced || setup::should_show() {
                if let Some(w) = app.get_webview_window("setup") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    let mut s = settings::load();
                    s.window_max = window.is_maximized().unwrap_or(false);
                    if !s.window_max {
                        if let Ok(sz) = window.inner_size() {
                            let l = sz.to_logical::<f64>(window.scale_factor().unwrap_or(1.0));
                            s.window_w = l.width.round().max(0.0) as u32;
                            s.window_h = l.height.round().max(0.0) as u32;
                        }
                    }
                    let _ = settings::save(&s);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![api, setup_window_close, setup_window_show_main, setup_restart])
        .run(tauri::generate_context!())
        .expect("error while running Broom desktop");
}

#[cfg(test)]
mod tests;
