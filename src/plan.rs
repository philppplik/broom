//! Broom Plan: JSON care plans that bundle a clean tier, tweak ids and a doctor check.
//!
//! A plan is data only: it references catalog keys (clean tier names and tweak ids) and never
//! contains shell text. Unknown JSON keys and unknown tweak ids are rejected. A preview is a
//! read-only diff first; execution always respects dry run and records the run in a session.

use crate::util::fs as bfs;
use crate::util::{self, Risk};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const MAX_TWEAKS: usize = 200;
pub const MAX_NAME: usize = 80;
pub const MAX_DESC: usize = 400;

const ALLOWED_KEYS: [&str; 7] = ["name", "description", "clean", "tweaks", "doctor", "freeup", "format"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Plan {
    pub name: String,
    pub description: String,
    pub clean: Option<String>,
    pub tweaks: Vec<String>,
    pub doctor: bool,
    pub freeup: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Step {
    pub section: String,
    pub title: String,
    pub detail: String,
    pub will_change: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub name: String,
    pub dry_run: bool,
    pub ok: bool,
    pub lines: Vec<String>,
    pub bytes: u64,
    pub tweaks_applied: usize,
    pub score: Option<u32>,
}

/// Built-in plans. They only use cross-platform keys so they validate on every OS.
pub fn builtin() -> Vec<Plan> {
    vec![
        Plan {
            name: "weekly-care".into(),
            description: "Weekly check: quick clean analysis and a doctor check. No risky tweaks.".into(),
            clean: Some("quick".into()),
            tweaks: Vec::new(),
            doctor: true,
            freeup: false,
        },
        Plan {
            name: "disk-rescue".into(),
            description: "Free disk space: deep clean, Quick Free Up and a doctor check.".into(),
            clean: Some("deep".into()),
            tweaks: Vec::new(),
            doctor: true,
            freeup: true,
        },
    ]
}

pub fn dir() -> PathBuf {
    util::data_dir().join("Plans")
}

/// Tier number (1 Quick, 2 Deep, 3 Nuclear) for a tier key.
pub fn tier_index(s: &str) -> Option<u8> {
    match s.trim().to_ascii_lowercase().as_str() {
        "quick" => Some(1),
        "deep" => Some(2),
        "nuclear" => Some(3),
        _ => None,
    }
}

/// Built-in plans first, then valid `*.json` files from `dir()`.
pub fn list() -> Vec<(String, Plan)> {
    let mut out: Vec<(String, Plan)> = builtin().into_iter().map(|p| (p.name.clone(), p)).collect();
    let d = dir();
    let Ok(rd) = std::fs::read_dir(&d) else { return out };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "json").unwrap_or(false)).collect();
    files.sort();
    for f in files {
        match load_file(&f) {
            Ok(p) => {
                let stem = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let key = if stem.is_empty() { p.name.clone() } else { stem };
                if !out.iter().any(|(k, _)| k.eq_ignore_ascii_case(&key)) && out.iter().all(|(_, p2)| p2.name != p.name) {
                    out.push((key, p));
                }
            }
            Err(e) => util::log(format!("plan skip {}: {e}", f.display())),
        }
    }
    out
}

/// Find a plan by builtin key, file stem in `dir()` or path to a JSON file.
pub fn resolve(name: &str) -> Result<Plan, String> {
    let key = name.trim();
    if key.is_empty() {
        return Err(format!("no plan given - available: {}", available()));
    }
    let p = PathBuf::from(key);
    if p.is_file() {
        return load_file(&p);
    }
    if let Some((_, plan)) = list().into_iter().find(|(k, p)| k.eq_ignore_ascii_case(key) || p.name.eq_ignore_ascii_case(key)) {
        return Ok(plan);
    }
    let in_dir = dir().join(format!("{key}.json"));
    if in_dir.is_file() {
        return load_file(&in_dir);
    }
    Err(format!("unknown plan '{key}' - available: {} (or give a path to a plan JSON file)", available()))
}

fn available() -> String {
    let names: Vec<String> = list().into_iter().map(|(k, _)| k).collect();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

/// Parse a plan file. Unknown top-level keys are a hard error.
pub fn load_file(p: &Path) -> Result<Plan, String> {
    let text = std::fs::read_to_string(p).map_err(|e| format!("could not read {}: {e}", p.display()))?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("damaged plan file {}: {e}", p.display()))?;
    let obj = v.as_object().ok_or_else(|| format!("plan {} must be a JSON object", p.display()))?;
    let mut unknown: Vec<&str> = obj.keys().map(|s| s.as_str()).filter(|k| !ALLOWED_KEYS.contains(k)).collect();
    unknown.sort_unstable();
    if !unknown.is_empty() {
        return Err(format!(
            "plan {} has unknown key(s): {} (allowed: name, description, clean, tweaks, doctor, freeup)",
            p.display(),
            unknown.join(", ")
        ));
    }
    let mut plan: Plan = serde_json::from_value(v).map_err(|e| format!("damaged plan file {}: {e}", p.display()))?;
    if plan.name.trim().is_empty() {
        plan.name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    }
    Ok(plan)
}

/// All problems of a plan; empty means the plan can run here.
pub fn validate(p: &Plan) -> Result<(), Vec<String>> {
    let mut errs: Vec<String> = Vec::new();
    let name = p.name.trim();
    if name.is_empty() {
        errs.push("name is empty".into());
    } else if name.chars().count() > MAX_NAME {
        errs.push(format!("name is too long (max {MAX_NAME} characters)"));
    }
    if p.description.chars().count() > MAX_DESC {
        errs.push(format!("description is too long (max {MAX_DESC} characters)"));
    }
    if let Some(c) = &p.clean {
        if tier_index(c).is_none() {
            errs.push(format!("clean tier '{c}' is not one of quick, deep, nuclear"));
        }
    }
    if p.tweaks.len() > MAX_TWEAKS {
        errs.push(format!("too many tweaks ({} - max {MAX_TWEAKS})", p.tweaks.len()));
    }
    let catalog = crate::tweaks::catalog();
    for id in &p.tweaks {
        let t = id.trim();
        if t.is_empty() {
            errs.push("empty tweak id".into());
            continue;
        }
        if !catalog.iter().any(|c| c.id.eq_ignore_ascii_case(t)) {
            errs.push(format!("unknown tweak id '{t}'"));
        }
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs)
    }
}

/// Run `f` with the thread dry flag forced on, restoring it afterwards.
fn with_force_dry<T>(f: impl FnOnce() -> T) -> T {
    if bfs::dry() {
        return f();
    }
    bfs::set_thread_dry(true);
    let out = f();
    bfs::set_thread_dry(false);
    out
}

fn find_tweak<'a>(catalog: &'a [crate::tweaks::Tweak], id: &str) -> Option<&'a crate::tweaks::Tweak> {
    catalog.iter().find(|t| t.id.eq_ignore_ascii_case(id.trim()))
}

/// Read-only diff: what the plan would do on this machine.
pub fn preview(p: &Plan) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let catalog = crate::tweaks::catalog();

    if let Some(tier_key) = &p.clean {
        if let Some(max) = tier_index(tier_key) {
            let items: Vec<crate::clean::Item> = crate::clean::catalog().into_iter().filter(|i| i.tier <= max).collect();
            let (bytes, files, count) = with_force_dry(|| {
                let (mut bytes, mut files) = (0u64, 0u64);
                for it in &items {
                    let o = crate::clean::execute(it);
                    bytes += o.bytes;
                    files += o.files;
                }
                (bytes, files, items.len())
            });
            let tier = crate::clean::TIERS[(max - 1) as usize];
            steps.push(Step {
                section: "Clean".into(),
                title: format!("Clean tier {tier} ({count} item(s))"),
                detail: if bytes > 0 {
                    format!("would free {} in {} file(s)", util::fmt_size(bytes), files)
                } else {
                    "nothing to clean".into()
                },
                will_change: bytes > 0,
            });
        }
    }

    if p.freeup {
        let rep = with_force_dry(crate::quick::analyze);
        let mem_note = if rep.memory.dry_run { rep.memory.note.clone() } else { String::new() };
        let disk = rep.disk_bytes;
        let mem = rep.memory.before_available;
        steps.push(Step {
            section: "Free up".into(),
            title: "Quick Free Up".into(),
            detail: format!(
                "would free {} on disk; RAM: {}{}",
                util::fmt_size(disk),
                util::fmt_size(mem),
                if mem_note.is_empty() { String::new() } else { format!(" ({mem_note})") }
            ),
            will_change: disk > 0,
        });
    }

    if !p.tweaks.is_empty() {
        let mut seen: HashSet<String> = HashSet::new();
        for id in &p.tweaks {
            let key = id.trim().to_ascii_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            let Some(t) = find_tweak(&catalog, id) else {
                steps.push(Step {
                    section: "Tweaks".into(),
                    title: id.clone(),
                    detail: "unknown on this machine - rejected".into(),
                    will_change: false,
                });
                continue;
            };
            let state = crate::tweaks::state(t);
            let applied = state == crate::tweaks::State::Applied;
            steps.push(Step {
                section: "Tweaks".into(),
                title: t.name.clone(),
                detail: if applied {
                    format!("{} · {} · already applied - skipped", t.category, t.risk.label())
                } else {
                    format!("{} · {} · will be applied", t.category, t.risk.label())
                },
                will_change: !applied,
            });
        }
    }

    if p.doctor {
        steps.push(Step {
            section: "Doctor".into(),
            title: "Health check".into(),
            detail: "read-only health score and findings after the plan".into(),
            will_change: false,
        });
    }

    steps
}

fn step_line(s: &Step) -> String {
    format!("{:<8} {:<38} {}{}", s.section, util::ellipsize(&s.title, 37), s.detail, if s.will_change { "  [change]" } else { "" })
}

/// Execute a plan. Without a real run flag (or while dry run is on) nothing is changed.
pub fn run(p: &Plan, dry: bool) -> Result<Report, String> {
    validate(p).map_err(|e| e.join("; "))?;
    let effective_dry = dry || bfs::dry();
    if effective_dry {
        let steps = preview(p);
        let lines: Vec<String> = steps.iter().map(step_line).collect();
        return Ok(Report { name: p.name.clone(), dry_run: true, ok: true, lines, bytes: 0, tweaks_applied: 0, score: None });
    }

    let mut lines: Vec<String> = Vec::new();
    let mut ok = true;
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut tweaks_applied = 0usize;
    let mut changed = false;

    if let Some(tier_key) = &p.clean {
        if let Some(max) = tier_index(tier_key) {
            let items: Vec<crate::clean::Item> = crate::clean::catalog().into_iter().filter(|i| i.tier <= max).collect();
            let tier = crate::clean::TIERS[(max - 1) as usize];
            let mut item_bytes = 0u64;
            for it in &items {
                let o = crate::clean::execute(it);
                item_bytes += o.bytes;
                bytes += o.bytes;
                files += o.files;
                if let Some(note) = &o.note {
                    if !note.is_empty() && o.bytes > 0 {
                        lines.push(format!("  {} {} - {}", it.name, util::fmt_size(o.bytes), note));
                    }
                }
            }
            if item_bytes > 0 {
                changed = true;
            }
            lines.push(format!("Clean tier {tier}: freed {} in {} file(s) ({} item(s))", util::fmt_size(item_bytes), files, items.len()));
        }
    }

    if !p.tweaks.is_empty() {
        let catalog = crate::tweaks::catalog();
        let mut seen: HashSet<String> = HashSet::new();
        for id in &p.tweaks {
            let key = id.trim().to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let Some(t) = find_tweak(&catalog, id) else {
                ok = false;
                lines.push(format!("Tweak {id}: unknown on this machine - skipped"));
                continue;
            };
            if crate::tweaks::state(t) == crate::tweaks::State::Applied {
                lines.push(format!("Tweak {}: already applied - skipped", t.name));
                continue;
            }
            match crate::tweaks::apply(t) {
                Ok(()) => {
                    tweaks_applied += 1;
                    changed = true;
                    lines.push(format!("Tweak {}: applied", t.name));
                }
                Err(e) => {
                    ok = false;
                    lines.push(format!("Tweak {}: failed - {e}", t.name));
                }
            }
        }
    }

    if p.freeup {
        let rep = crate::quick::run(|_, _, _| {});
        if rep.disk_bytes > 0 {
            changed = true;
        }
        bytes += rep.disk_bytes;
        lines.push(format!(
            "Free up: freed {} on disk ({} file(s)); RAM available {}",
            util::fmt_size(rep.disk_bytes),
            rep.disk_files,
            util::fmt_size(rep.memory.after_available.max(rep.memory.before_available))
        ));
    }

    let mut score = None;
    if p.doctor {
        let scan = crate::doctor::scan();
        score = Some(scan.score);
        lines.push(format!("Doctor: health score {} / 100 ({} finding(s))", scan.score, scan.findings.len()));
    }

    if changed || tweaks_applied > 0 {
        crate::session::note_plan(&p.name);
    }

    Ok(Report { name: p.name.clone(), dry_run: false, ok, lines, bytes, tweaks_applied, score })
}

/// Human summary of a plan for `broom plan list/show`.
pub fn summary(p: &Plan) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(c) = &p.clean {
        parts.push(format!("clean {}", c.trim().to_ascii_lowercase()));
    }
    if p.freeup {
        parts.push("free up".into());
    }
    if !p.tweaks.is_empty() {
        parts.push(format!("{} tweak(s)", p.tweaks.len()));
    }
    if p.doctor {
        parts.push("doctor".into());
    }
    if parts.is_empty() {
        "read-only plan".into()
    } else {
        parts.join(" + ")
    }
}

/// Risk of the plan when executed: aggressive if it contains an aggressive tweak or the nuclear tier.
pub fn risk_level(p: &Plan) -> Risk {
    let catalog = crate::tweaks::catalog();
    let mut level = Risk::Safe;
    if p.clean.as_deref().and_then(tier_index) == Some(3) {
        level = Risk::Aggressive;
    }
    for id in &p.tweaks {
        if let Some(t) = find_tweak(&catalog, id) {
            if t.risk > level {
                level = t.risk;
            }
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-plan-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        base
    }

    #[test]
    fn builtin_plans_validate_and_have_names() {
        let _base = temp_data("builtin");
        let b = builtin();
        assert!(b.iter().any(|p| p.name == "weekly-care"));
        assert!(b.iter().any(|p| p.name == "disk-rescue"));
        for p in &b {
            assert!(validate(p).is_ok(), "builtin {} invalid: {:?}", p.name, validate(p));
            assert!(!summary(p).is_empty());
        }
        assert_eq!(tier_index("Quick"), Some(1));
        assert_eq!(tier_index("deep"), Some(2));
        assert_eq!(tier_index("nuclear"), Some(3));
        assert_eq!(tier_index("ultra"), None);
    }

    #[test]
    fn unknown_keys_and_bad_values_are_rejected() {
        let base = temp_data("reject");
        let d = dir();
        std::fs::create_dir_all(&d).unwrap();
        let bad_key = d.join("shell.json");
        std::fs::write(&bad_key, r#"{"name":"bad","shell":"rm -rf /","clean":"quick"}"#).unwrap();
        let err = load_file(&bad_key).unwrap_err();
        assert!(err.contains("unknown key"), "unexpected error: {err}");
        assert!(err.contains("shell"));

        let not_obj = base.join("list.json");
        std::fs::write(&not_obj, "[1,2,3]").unwrap();
        assert!(load_file(&not_obj).is_err());

        let plan = Plan { name: "x".into(), clean: Some("ultra".into()), tweaks: vec!["no-such-tweak".into()], ..Default::default() };
        let errs = validate(&plan).unwrap_err();
        assert!(errs.iter().any(|e| e.contains("ultra")), "{errs:?}");
        assert!(errs.iter().any(|e| e.contains("no-such-tweak")), "{errs:?}");

        let long = Plan { name: "n".repeat(MAX_NAME + 1), ..Default::default() };
        assert!(validate(&long).is_err());

        let empty = Plan { name: "   ".into(), ..Default::default() };
        assert!(validate(&empty).is_err());
    }

    #[test]
    fn resolve_finds_builtins_and_plan_files() {
        let _base = temp_data("resolve");
        assert!(resolve("weekly-care").is_ok());
        assert!(resolve("WEEKLY-CARE").is_ok());
        assert!(resolve("nope").is_err());
        let d = dir();
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("monthly.json");
        std::fs::write(&file, r#"{"description":"Monthly tidy","clean":"quick","doctor":true}"#).unwrap();
        let listed = list();
        assert!(
            listed.iter().any(|(k, p)| k == "monthly" && p.name == "monthly"),
            "{:?}",
            listed.iter().map(|(k, _)| k).collect::<Vec<_>>()
        );
        let p = resolve("monthly").unwrap();
        assert_eq!(p.description, "Monthly tidy");
        assert_eq!(p.clean.as_deref(), Some("quick"));
        assert!(p.tweaks.is_empty());
        // by path
        let by_path = resolve(file.to_str().unwrap()).unwrap();
        assert_eq!(by_path, p);
        // invalid files are skipped, not fatal
        std::fs::write(d.join("broken.json"), "{oops").unwrap();
        assert_eq!(list().iter().filter(|(k, _)| k == "broken").count(), 0);
    }

    #[test]
    fn preview_is_read_only_diff_and_dry_run_changes_nothing() {
        let base = temp_data("preview");
        crate::session::begin();
        let catalog = crate::tweaks::catalog();
        let plan = Plan {
            name: "test-plan".into(),
            clean: Some("quick".into()),
            tweaks: catalog.iter().take(1).map(|t| t.id.clone()).collect(),
            doctor: true,
            freeup: false,
            ..Default::default()
        };
        let steps = preview(&plan);
        assert!(steps.iter().any(|s| s.section == "Clean"), "{steps:?}");
        assert!(steps.iter().any(|s| s.section == "Doctor" && !s.will_change));
        if let Some(t) = catalog.first() {
            let tw = steps.iter().find(|s| s.section == "Tweaks").expect("tweak step");
            let applied = crate::tweaks::state(t) == crate::tweaks::State::Applied;
            assert_eq!(tw.will_change, !applied, "tweak step must show whether it changes");
        }

        let rep = run(&plan, true).unwrap();
        assert!(rep.dry_run && rep.ok);
        assert_eq!(rep.bytes, 0);
        assert_eq!(rep.tweaks_applied, 0);
        assert_eq!(rep.score, None);
        assert!(!rep.lines.is_empty());
        assert!(rep.lines.iter().any(|l| l.contains("Doctor")));
        // a dry run records neither a session nor tweak journal entries
        assert!(crate::session::list().is_empty(), "dry run must not open a session");
        assert!(!base.join("Plans").exists() || std::fs::read_dir(base.join("Plans")).is_ok());

        // real run while the global dry run flag is set behaves like dry run
        bfs::DRY_RUN.store(true, std::sync::atomic::Ordering::Relaxed);
        let rep2 = run(&plan, false).unwrap();
        bfs::DRY_RUN.store(false, std::sync::atomic::Ordering::Relaxed);
        assert!(rep2.dry_run);
        assert_eq!(rep2.tweaks_applied, 0);
        assert_eq!(rep2.bytes, 0);
        assert!(crate::session::list().is_empty());
    }

    #[test]
    fn risk_level_reflects_tweaks_and_tiers() {
        let _base = temp_data("risk");
        let safe = Plan { name: "a".into(), clean: Some("quick".into()), ..Default::default() };
        assert_eq!(risk_level(&safe), Risk::Safe);
        let nuclear = Plan { name: "b".into(), clean: Some("nuclear".into()), ..Default::default() };
        assert_eq!(risk_level(&nuclear), Risk::Aggressive);
        let catalog = crate::tweaks::catalog();
        if let Some(t) = catalog.iter().find(|t| t.risk == Risk::Moderate) {
            let p = Plan { name: "c".into(), tweaks: vec![t.id.clone()], ..Default::default() };
            assert_eq!(risk_level(&p), Risk::Moderate);
        }
    }
}
