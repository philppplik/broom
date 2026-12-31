//! Installation manifest: export the apps this PC has (from the catalog) to a portable
//! JSON file and restore them on a new PC after a preview.
//!
//! The manifest stores catalog keys and display names only - no versions, no personal data.
//! Restoring maps each key to the package manager of the new machine (winget / brew /
//! flatpak / apt) and never downloads anything before the user confirms.

use crate::install::{self, App, Plan, Platform};
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const KIND: &str = "broom-manifest";
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ManifestApp {
    /// Catalog key (the same on every OS).
    pub key: String,
    pub name: String,
    /// Name the app had on the exporting PC (for the review list).
    #[serde(default)]
    pub installed_as: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub kind: String,
    pub format: u32,
    pub broom: String,
    pub exported_at: String,
    pub platform: String,
    pub apps: Vec<ManifestApp>,
}

/// Split a name into lowercase alphanumeric words ("7-Zip 24.09" -> ["7", "zip", "24", "09"]).
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect()
}

/// Does an installed display name refer to this catalog app? Every word of the app name
/// must appear as a whole word, so "Git" never matches "GitHub CLI".
pub fn name_matches(installed: &str, app_name: &str) -> bool {
    let app = words(app_name);
    if app.is_empty() {
        return false;
    }
    let inst = words(installed);
    if inst.len() < app.len() {
        return false;
    }
    app.iter().all(|w| inst.iter().any(|i| i == w))
}

/// Build a manifest from the installed program names on this PC. Only apps in the catalog
/// are included, because only they have a cross-platform install plan.
pub fn build_from_installed(installed: &[String]) -> Manifest {
    build_with_catalog(&install::catalog(), installed)
}

pub fn build_with_catalog(catalog: &[App], installed: &[String]) -> Manifest {
    let mut apps: Vec<ManifestApp> = Vec::new();
    for a in catalog {
        if let Some(hit) = installed.iter().find(|i| name_matches(i, &a.name)) {
            if apps.iter().any(|x| x.key == a.key) {
                continue;
            }
            apps.push(ManifestApp { key: a.key.clone(), name: a.name.clone(), installed_as: hit.clone() });
        }
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Manifest {
        kind: KIND.to_string(),
        format: FORMAT,
        broom: util::VERSION.to_string(),
        exported_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        platform: util::os_name().to_string(),
        apps,
    }
}

/// Export a manifest of the installed software now.
pub fn export() -> Manifest {
    let installed: Vec<String> = crate::uninstall::list().into_iter().map(|p| p.name).collect();
    build_from_installed(&installed)
}

pub fn parse(text: &str) -> Result<Manifest, String> {
    let mut m: Manifest = serde_json::from_str(text).map_err(|e| format!("not a Broom manifest: {e}"))?;
    if m.kind != KIND {
        return Err(format!("not a Broom manifest (kind is '{}')", m.kind));
    }
    if m.format != FORMAT {
        return Err(format!("unsupported manifest format {} (this Broom reads format {FORMAT})", m.format));
    }
    m.apps.retain(|a| !a.key.trim().is_empty());
    Ok(m)
}

pub fn save(m: &Manifest, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(m).map_err(|e| e.to_string())?;
    std::fs::write(path, json + "\n").map_err(|e| format!("could not write {}: {e}", path.display()))
}

pub fn load(path: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    parse(&text)
}

/// Default export location inside the data folder.
pub fn default_path() -> PathBuf {
    util::data_dir().join("manifest.json")
}

#[derive(Clone, Debug)]
pub struct RestoreItem {
    pub app: ManifestApp,
    /// "install", "already installed" or "unavailable"
    pub status: &'static str,
    pub plan: Option<Plan>,
    pub reason: String,
}

impl RestoreItem {
    pub fn actionable(&self) -> bool {
        self.status == "install" && self.plan.is_some()
    }
}

/// Preview what restoring `m` would do on `platform`, given the installed names and the
/// package managers that exist there. Pure - no command is run.
pub fn restore_items(m: &Manifest, installed: &[String], platform: Platform, avail: &dyn Fn(&str) -> bool) -> Vec<RestoreItem> {
    let catalog = install::catalog();
    m.apps
        .iter()
        .map(|ma| {
            let already = installed.iter().any(|i| name_matches(i, &ma.name));
            if already {
                return RestoreItem { app: ma.clone(), status: "already installed", plan: None, reason: String::new() };
            }
            match catalog.iter().find(|a| a.key.eq_ignore_ascii_case(&ma.key)) {
                None => RestoreItem { app: ma.clone(), status: "unavailable", plan: None, reason: "not in this version's catalog".into() },
                Some(app) => match install::plan_for(platform, app, avail) {
                    Ok(plan) => RestoreItem { app: ma.clone(), status: "install", plan: Some(plan), reason: String::new() },
                    Err(reason) => RestoreItem { app: ma.clone(), status: "unavailable", plan: None, reason },
                },
            }
        })
        .collect()
}

/// Preview for this machine.
pub fn restore_preview(m: &Manifest) -> Vec<RestoreItem> {
    let installed: Vec<String> = crate::uninstall::list().into_iter().map(|p| p.name).collect();
    let offers = install::offered();
    let avail = |name: &str| offers.iter().any(|o| o.plan.as_ref().map(|p| p.manager == name).unwrap_or(false));
    restore_items(m, &installed, install::platform(), &avail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inst(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn whole_word_matching_avoids_false_positives() {
        assert!(name_matches("Mozilla Firefox (x64 en-US)", "Firefox"));
        assert!(name_matches("7-Zip 24.09 (x64)", "7-Zip"));
        assert!(name_matches("Microsoft Visual Studio Code", "Visual Studio Code"));
        assert!(!name_matches("GitHub CLI", "Git"), "Git must not match GitHub CLI");
        assert!(!name_matches("LibreOffice 7.6", "Office"));
        assert!(!name_matches("", "Firefox"));
        assert!(!name_matches("Firefox", ""));
    }

    #[test]
    fn export_maps_installed_names_to_catalog_keys() {
        let catalog = install::catalog();
        let m = build_with_catalog(&catalog, &inst(&["Mozilla Firefox (x64 en-US)", "GitHub CLI", "Totally Unknown App"]));
        let keys: Vec<&str> = m.apps.iter().map(|a| a.key.as_str()).collect();
        assert!(keys.contains(&"firefox"), "keys: {keys:?}");
        assert!(keys.contains(&"githubcli"), "keys: {keys:?}");
        assert!(!keys.contains(&"git"), "GitHub CLI must not add Git: {keys:?}");
        assert!(!keys.iter().any(|k| k.contains("unknown")));
        assert_eq!(m.kind, KIND);
        let fx = m.apps.iter().find(|a| a.key == "firefox").unwrap();
        assert_eq!(fx.installed_as, "Mozilla Firefox (x64 en-US)");
    }

    #[test]
    fn parse_rejects_foreign_or_unknown_formats() {
        let m = build_with_catalog(&install::catalog(), &inst(&["Firefox"]));
        let text = serde_json::to_string_pretty(&m).unwrap();
        assert_eq!(parse(&text).unwrap(), m);
        assert!(parse("{}").is_err());
        assert!(parse("nope").is_err());
        let mut bad = m.clone();
        bad.kind = "other".into();
        assert!(parse(&serde_json::to_string(&bad).unwrap()).is_err());
        let mut bad = m.clone();
        bad.format = 42;
        assert!(parse(&serde_json::to_string(&bad).unwrap()).is_err());
    }

    #[test]
    fn restore_preview_maps_keys_to_the_target_platform() {
        let catalog = install::catalog();
        let m = build_with_catalog(&catalog, &inst(&["Mozilla Firefox", "VLC media player"]));
        let all = |n: &str| matches!(n, "winget" | "brew" | "flatpak" | "apt-get");
        let linux = restore_items(&m, &[], Platform::Linux, &all);
        let ff = linux.iter().find(|r| r.app.key == "firefox").unwrap();
        assert!(ff.actionable());
        assert_eq!(ff.plan.as_ref().unwrap().manager, "flatpak");
        let win = restore_items(&m, &["Mozilla Firefox (x64)".into()], Platform::Windows, &all);
        let ff = win.iter().find(|r| r.app.key == "firefox").unwrap();
        assert_eq!(ff.status, "already installed");
        assert!(ff.plan.is_none());
        // missing package manager: unavailable with a reason, no plan
        let none = restore_items(&m, &[], Platform::Windows, &|_| false);
        assert!(none.iter().all(|r| r.status == "unavailable" && !r.reason.is_empty() && r.plan.is_none()));
        // unknown key in a manifest from a newer catalog
        let mut fut = m.clone();
        fut.apps.push(ManifestApp { key: "future-app".into(), name: "Future App".into(), installed_as: String::new() });
        let items = restore_items(&fut, &[], Platform::Linux, &all);
        assert!(items.iter().any(|r| r.app.key == "future-app" && r.status == "unavailable"));
    }

    #[test]
    fn save_and_load_roundtrip() {
        let base = std::env::temp_dir().join(format!("broom-manifest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let path = base.join("nested/manifest.json");
        let m = build_with_catalog(&install::catalog(), &inst(&["Firefox"]));
        save(&m, &path).unwrap();
        assert_eq!(load(&path).unwrap(), m);
        let _ = std::fs::remove_dir_all(&base);
    }
}
