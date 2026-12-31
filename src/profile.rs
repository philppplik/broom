//! Portable Broom profile (export/import) and built-in system profiles.
//!
//! A portable profile contains user configuration only: settings (theme, TUI switches),
//! clean rules and the ids of tweaks that are currently applied. It carries no host name,
//! user name, machine facts or secrets. Importing never runs shell text: tweak ids are
//! resolved against the local catalog and only known ids are applied.
//!
//! Built-in system profiles (gaming, work, laptop) bundle a theme, a clean preset and a
//! small set of catalog tweaks. They are previewed first; applying is explicit and every
//! tweak stays undoable through the tweak journal / session rollback.

use crate::util::{self, fs as bfs};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FORMAT: u32 = 1;
pub const KIND: &str = "broom-profile";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortableProfile {
    pub format: u32,
    pub kind: String,
    pub broom: String,
    pub exported_at: String,
    pub settings: crate::settings::Settings,
    pub rules: crate::rules::RuleSet,
    pub tweaks: Vec<String>,
}

impl Default for PortableProfile {
    fn default() -> Self {
        PortableProfile {
            format: FORMAT,
            kind: KIND.into(),
            broom: util::VERSION.into(),
            exported_at: String::new(),
            settings: Default::default(),
            rules: Default::default(),
            tweaks: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SystemProfile {
    pub key: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub theme: &'static str,
    pub clean: &'static str,
    pub tweaks: Vec<&'static str>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ImportReport {
    pub dry_run: bool,
    pub settings_changed: Vec<String>,
    pub rules_added: usize,
    pub tweaks_known: Vec<String>,
    pub tweaks_unknown: Vec<String>,
}

// ---------------------------------------------------------------- built-in system profiles

pub fn system_profiles() -> Vec<SystemProfile> {
    #[cfg(windows)]
    let (gaming, work, laptop) = (
        vec!["game-mode-on", "game-dvr-off", "hags-on", "mmcss-games", "mouse-precision-off", "fso-off"],
        vec!["ads-id-off", "tailored-off", "suggestions-off", "feedback-off", "inking-off", "copilot-off"],
        vec!["power-throttling-off", "usb-suspend-off", "ultimate-plan"],
    );
    #[cfg(target_os = "macos")]
    let (gaming, work, laptop) = (
        vec!["window-anim-off", "dock-fast", "key-repeat"],
        vec!["finder-pathbar", "finder-list", "save-expanded", "no-autocorrect"],
        vec!["window-anim-off", "resize-fast", "dock-minimize-scale"],
    );
    #[cfg(target_os = "linux")]
    let (gaming, work, laptop) =
        (vec!["anim-off", "hot-corner-off"], vec!["recent-files-off", "anim-off", "weekday"], vec!["battery-pct", "anim-off"]);
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    let (gaming, work, laptop): (Vec<&'static str>, Vec<&'static str>, Vec<&'static str>) = (vec![], vec![], vec![]);
    vec![
        SystemProfile {
            key: "gaming",
            name: "Gaming",
            description: "Lower latency and fewer background interruptions for games.",
            theme: "amber",
            clean: "quick",
            tweaks: gaming,
        },
        SystemProfile {
            key: "work",
            name: "Work",
            description: "Quieter desktop: less telemetry, fewer ads and suggestions.",
            theme: "nord",
            clean: "quick",
            tweaks: work,
        },
        SystemProfile {
            key: "laptop",
            name: "Laptop",
            description: "Battery-friendly defaults with fewer background wakeups.",
            theme: "midnight",
            clean: "quick",
            tweaks: laptop,
        },
    ]
}

fn state_label(t: &crate::tweaks::Tweak) -> &'static str {
    match crate::tweaks::state(t) {
        crate::tweaks::State::Applied => "already applied",
        crate::tweaks::State::NotApplied => "will be applied",
        crate::tweaks::State::Unknown => "will be applied (journaled undo)",
    }
}

fn resolve_ids<'a>(ids: &[&'a str], catalog: &[crate::tweaks::Tweak]) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut known = Vec::new();
    let mut unknown = Vec::new();
    for id in ids {
        if catalog.iter().any(|t| t.id.eq_ignore_ascii_case(id)) {
            known.push(*id);
        } else {
            unknown.push(*id);
        }
    }
    (known, unknown)
}

pub fn preview_system(p: &SystemProfile) -> Vec<String> {
    let catalog = crate::tweaks::catalog();
    let mut lines = Vec::new();
    lines.push(format!("Profile: {} — {}", p.name, p.description));
    lines.push(format!("Theme: {}", p.theme));
    lines.push(format!("Clean preset: {} (disk junk is swept after confirmation)", p.clean));
    for id in &p.tweaks {
        match catalog.iter().find(|t| t.id.eq_ignore_ascii_case(id)) {
            Some(t) => lines.push(format!("Tweak: {} — {} [{}]", t.name, t.category, state_label(t))),
            None => lines.push(format!("Tweak: {id} — not available on this PC (skipped)")),
        }
    }
    lines.push("Preview only: nothing is changed until you confirm.".into());
    lines
}

pub fn apply_system(key: &str, yes: bool, dry: bool) -> Result<Vec<String>, String> {
    let Some(p) = system_profiles().into_iter().find(|p| p.key.eq_ignore_ascii_case(key)) else {
        return Err(format!("unknown profile '{key}' (known: {})", system_profiles().iter().map(|p| p.key).collect::<Vec<_>>().join(", ")));
    };
    let mut lines = preview_system(&p);
    if !yes || dry || bfs::dry() {
        if yes && !dry {
            lines.push("Dry run: nothing was changed.".into());
        } else if !yes {
            lines.push("Preview only - add --yes to apply this profile.".into());
        }
        return Ok(lines);
    }

    // 1. Theme
    let mut settings = crate::settings::load();
    let theme = crate::settings::set_theme(&mut settings, p.theme)?;
    crate::settings::save(&settings)?;
    lines.push(format!("Theme set: {theme}"));

    // 2. Tweaks (journaled, undoable)
    let catalog = crate::tweaks::catalog();
    let (known, unknown) = resolve_ids(&p.tweaks, &catalog);
    let mut applied = 0usize;
    let mut already = 0usize;
    let mut failed = Vec::new();
    for id in &known {
        let Some(t) = catalog.iter().find(|t| t.id.eq_ignore_ascii_case(id)) else { continue };
        if crate::tweaks::state(t) == crate::tweaks::State::Applied {
            already += 1;
            continue;
        }
        match crate::tweaks::apply(t) {
            Ok(()) => {
                applied += 1;
                lines.push(format!("Applied tweak: {} ({})", t.name, t.id));
            }
            Err(e) => failed.push(format!("{}: {e}", t.id)),
        }
    }
    for id in &unknown {
        lines.push(format!("Skipped tweak: {id} — not available on this PC"));
    }

    // 3. Clean preset (tier filter, respects the dry-run flag; off in real runs because we checked above)
    let max = match p.clean.to_ascii_lowercase().as_str() {
        "deep" => 2,
        "nuclear" => 3,
        _ => 1,
    };
    let mut bytes = 0u64;
    let mut files = 0u64;
    for item in crate::clean::catalog().into_iter().filter(|i| i.tier <= max) {
        let o = crate::clean::execute(&item);
        bytes += o.bytes;
        files += o.files;
    }

    crate::session::note_plan(&format!("profile:{}", p.key));

    lines.push(format!(
        "Tweaks: {applied} applied, {already} already applied{}",
        if failed.is_empty() { String::new() } else { format!(", {} failed", failed.len()) }
    ));
    lines.push(format!("Clean preset '{}': freed {} in {} file(s)", p.clean, util::fmt_size(bytes), files));
    lines.push(format!("Undo tweaks: `broom tweaks undo <id>` · rollback all: `broom sessions rollback`"));
    if !failed.is_empty() {
        lines.push(format!("Failed tweaks: {}", failed.join(" / ")));
    }
    Ok(lines)
}

// ---------------------------------------------------------------- portable profile

pub fn export() -> PortableProfile {
    let applied: Vec<String> =
        crate::tweaks::catalog().into_iter().filter(|t| crate::tweaks::state(t) == crate::tweaks::State::Applied).map(|t| t.id).collect();
    PortableProfile {
        format: FORMAT,
        kind: KIND.into(),
        broom: util::VERSION.into(),
        exported_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        settings: crate::settings::load(),
        rules: crate::rules::load(),
        tweaks: applied,
    }
}

pub fn export_json() -> Result<String, String> {
    serde_json::to_string_pretty(&export()).map_err(|e| e.to_string())
}

pub fn save(p: &PortableProfile, path: &Path) -> Result<(), String> {
    if bfs::dry() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
        }
    }
    let body = serde_json::to_string_pretty(p).map_err(|e| e.to_string())? + "\n";
    let name = path.file_name().ok_or_else(|| format!("invalid profile path {}", path.display()))?;
    let tmp = path.with_file_name(format!("{}.tmp", name.to_string_lossy()));
    std::fs::write(&tmp, body).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("could not save profile: {e}"))
}

/// Normalise imported settings: unknown themes fall back to the current (valid) values.
fn normalized_settings(imported: &crate::settings::Settings, current: &crate::settings::Settings) -> crate::settings::Settings {
    let mut s = imported.clone();
    s.format = crate::settings::FORMAT;
    if !crate::tui::theme::is_theme(&s.theme) {
        s.theme = current.theme.clone();
    }
    if !crate::tui::theme::is_theme(&s.report_theme) {
        s.report_theme = current.report_theme.clone();
    }
    s
}

fn settings_diff(cur: &crate::settings::Settings, new: &crate::settings::Settings) -> Vec<String> {
    let mut out = Vec::new();
    if cur.theme != new.theme {
        out.push(format!("theme: {} -> {}", cur.theme, new.theme));
    }
    if cur.report_theme != new.report_theme {
        out.push(format!("report_theme: {} -> {}", cur.report_theme, new.report_theme));
    }
    for (name, a, b) in [
        ("intro", cur.intro, new.intro),
        ("animations", cur.animations, new.animations),
        ("confetti", cur.confetti, new.confetti),
        ("mouse", cur.mouse, new.mouse),
        ("palette", cur.palette, new.palette),
    ] {
        if a != b {
            out.push(format!("{name}: {} -> {}", if a { "on" } else { "off" }, if b { "on" } else { "off" }));
        }
    }
    out
}

fn rules_merge(current: &crate::rules::RuleSet, imported: &crate::rules::RuleSet) -> (crate::rules::RuleSet, usize) {
    let mut merged = current.clone();
    merged.format = crate::rules::FORMAT;
    let mut added = 0usize;
    for p in &imported.protected {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        if !merged.protected.iter().any(|x| x.eq_ignore_ascii_case(p)) {
            merged.protected.push(p.to_string());
            added += 1;
        }
    }
    for a in &imported.min_age {
        let p = a.path.trim();
        if p.is_empty() || a.days == 0 {
            continue;
        }
        if !merged.min_age.iter().any(|x| x.path.eq_ignore_ascii_case(p)) {
            merged.min_age.push(crate::rules::AgeRule { path: p.to_string(), days: a.days });
            added += 1;
        }
    }
    (merged, added)
}

pub fn import_file(path: &Path, apply: bool, dry: bool) -> Result<ImportReport, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let raw: PortableProfile = serde_json::from_str(&text).map_err(|e| format!("not a Broom profile ({}): {e}", path.display()))?;
    if !raw.kind.eq_ignore_ascii_case(KIND) {
        return Err(format!("not a Broom profile: kind '{}' (expected '{KIND}')", raw.kind));
    }
    if raw.format != FORMAT {
        return Err(format!("unsupported profile format {} (this Broom reads format {FORMAT})", raw.format));
    }

    let current_settings = crate::settings::load();
    let new_settings = normalized_settings(&raw.settings, &current_settings);
    let settings_changed = settings_diff(&current_settings, &new_settings);

    let catalog = crate::tweaks::catalog();
    let mut known: Vec<String> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for id in &raw.tweaks {
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        match catalog.iter().find(|t| t.id.eq_ignore_ascii_case(id)) {
            Some(t) => {
                if !known.iter().any(|k| k.eq_ignore_ascii_case(&t.id)) {
                    known.push(t.id.clone());
                }
            }
            None => {
                if !unknown.iter().any(|u| u.eq_ignore_ascii_case(id)) {
                    unknown.push(id.to_string());
                }
            }
        }
    }

    let current_rules = crate::rules::load();
    let (merged_rules, rules_added) = rules_merge(&current_rules, &raw.rules);

    let dry_run = dry || !apply;
    let mut tweak_errors: Vec<String> = Vec::new();
    if !dry_run {
        // Settings first, then rules, then the known tweaks that are not applied yet.
        crate::settings::save(&new_settings)?;
        if rules_added > 0 {
            crate::rules::save(&merged_rules)?;
        }
        for id in &known {
            if let Some(t) = catalog.iter().find(|t| t.id.eq_ignore_ascii_case(id)) {
                if crate::tweaks::state(t) == crate::tweaks::State::Applied {
                    continue;
                }
                if let Err(e) = crate::tweaks::apply(t) {
                    tweak_errors.push(format!("{}: {e}", t.id));
                }
            }
        }
    }
    if !tweak_errors.is_empty() {
        return Err(format!("profile applied partly; failed tweaks: {}", tweak_errors.join(" / ")));
    }

    Ok(ImportReport { dry_run, settings_changed, rules_added, tweaks_known: known, tweaks_unknown: unknown })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-profile-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        base
    }

    #[test]
    fn system_profiles_have_valid_shape_and_known_tweaks() {
        let base = temp_data("sysprofiles");
        let profiles = system_profiles();
        let keys: Vec<&str> = profiles.iter().map(|p| p.key).collect();
        assert_eq!(keys, vec!["gaming", "work", "laptop"]);
        let catalog = crate::tweaks::catalog();
        for p in &profiles {
            assert!(crate::tui::theme::is_theme(p.theme), "theme {} must exist", p.theme);
            assert!(["quick", "deep", "nuclear"].contains(&p.clean), "clean preset {}", p.clean);
            assert!(!p.name.is_empty() && !p.description.is_empty());
            assert!(
                p.tweaks.iter().any(|id| catalog.iter().any(|t| t.id.eq_ignore_ascii_case(id))),
                "profile {} must reference at least one tweak that exists on this platform",
                p.key
            );
            let lines = preview_system(p);
            let text = lines.join("\n");
            assert!(text.contains("Theme:"), "preview must mention the theme: {text}");
            assert!(text.contains("Clean preset:"), "preview must mention the clean preset: {text}");
            assert!(text.contains("Preview only"), "preview must say nothing changed: {text}");
        }
        assert_eq!(crate::settings::load(), crate::settings::Settings::default(), "preview must not change settings");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn export_has_no_machine_data_and_valid_fields() {
        let base = temp_data("export");
        let mut s = crate::settings::Settings::default();
        s.theme = "nord".into();
        crate::settings::save(&s).unwrap();
        let p = export();
        assert_eq!(p.kind, KIND);
        assert_eq!(p.format, FORMAT);
        assert_eq!(p.broom, util::VERSION);
        assert_eq!(p.settings.theme, "nord");
        assert!(!p.exported_at.is_empty());
        for id in &p.tweaks {
            assert!(crate::tweaks::catalog().iter().any(|t| t.id == *id), "exported tweak id {id} must exist");
        }
        let json = export_json().unwrap();
        assert!(json.contains("\"kind\": \"broom-profile\""));
        let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
        if host.len() >= 3 {
            assert!(!json.to_lowercase().contains(&host.to_lowercase()), "host name leaked into export");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn save_and_import_dry_run_change_nothing() {
        let base = temp_data("dryimport");
        let mut profile = PortableProfile::default();
        profile.settings.theme = "amber".into();
        profile.settings.intro = false;
        profile.rules.protected.push("~/.cache/keep".into());
        profile.rules.min_age.push(crate::rules::AgeRule { path: "~/.cache/tmp".into(), days: 7 });
        profile.tweaks.push("definitely-not-a-tweak".into());
        let path = base.join("out").join("profile.json");
        save(&profile, &path).unwrap();
        assert!(path.exists());
        assert!(!path.with_file_name("profile.json.tmp").exists(), "temp file must be renamed away");

        let rep = import_file(&path, false, false).unwrap();
        assert!(rep.dry_run);
        assert_eq!(rep.tweaks_unknown, vec!["definitely-not-a-tweak".to_string()]);
        assert!(rep.tweaks_known.is_empty());
        assert!(rep.settings_changed.iter().any(|c| c.contains("theme")), "diff: {:?}", rep.settings_changed);
        assert_eq!(rep.rules_added, 2);
        assert_eq!(crate::settings::load().theme, "slate", "dry import must not change settings");
        assert!(crate::rules::load().protected.is_empty(), "dry import must not change rules");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn import_apply_sets_theme_and_merges_rules_without_system_tweaks() {
        let base = temp_data("applyimport");
        let mut profile = PortableProfile::default();
        profile.settings.theme = "dracula".into();
        profile.settings.confetti = false;
        profile.rules.protected.push("C:/Users/example/keep".into());
        profile.rules.min_age.push(crate::rules::AgeRule { path: "C:/Users/example/slow".into(), days: 3 });
        profile.tweaks.push("unknown-a".into());
        let path = base.join("p.json");
        save(&profile, &path).unwrap();

        let rep = import_file(&path, true, false).unwrap();
        assert!(!rep.dry_run);
        assert_eq!(rep.rules_added, 2);
        assert_eq!(rep.tweaks_unknown, vec!["unknown-a".to_string()]);
        assert!(rep.tweaks_known.is_empty());
        let loaded = crate::settings::load();
        assert_eq!(loaded.theme, "dracula");
        assert!(!loaded.confetti);
        let rules = crate::rules::load();
        assert!(rules.protected.contains(&"C:/Users/example/keep".to_string()));
        assert!(rules.min_age.iter().any(|a| a.path == "C:/Users/example/slow" && a.days == 3));

        // Importing the same file again adds nothing new.
        let rep2 = import_file(&path, true, false).unwrap();
        assert_eq!(rep2.rules_added, 0);
        assert!(rep2.settings_changed.is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn import_rejects_foreign_or_unknown_format() {
        let base = temp_data("reject");
        let path = base.join("bad.json");
        std::fs::write(&path, r#"{"kind":"something","format":1}"#).unwrap();
        assert!(import_file(&path, false, false).unwrap_err().contains("not a Broom profile"));
        std::fs::write(&path, r#"{"kind":"broom-profile","format":99}"#).unwrap();
        assert!(import_file(&path, false, false).unwrap_err().contains("unsupported profile format"));
        assert!(import_file(&base.join("missing.json"), false, false).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn apply_system_preview_and_unknown_key() {
        let base = temp_data("applyprof");
        let lines = apply_system("gaming", false, false).unwrap();
        let text = lines.join("\n");
        assert!(text.contains("Theme:"), "{text}");
        assert!(text.contains("Preview only"), "{text}");
        assert_eq!(crate::settings::load().theme, "slate");
        assert!(!base.join("settings.json").exists(), "preview must not write settings");

        let dry = apply_system("GAMING", true, true).unwrap();
        assert_eq!(crate::settings::load().theme, "slate");
        assert!(!dry.is_empty());

        let err = apply_system("nope", true, false).unwrap_err();
        assert!(err.contains("gaming") && err.contains("work") && err.contains("laptop"), "{err}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn save_respects_dry_run() {
        let base = temp_data("savedry");
        let path = base.join("p.json");
        bfs::set_thread_dry(true);
        save(&PortableProfile::default(), &path).unwrap();
        bfs::set_thread_dry(false);
        assert!(!path.exists(), "dry run must not write the profile");
        save(&PortableProfile::default(), &path).unwrap();
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
