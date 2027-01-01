//! TUI preferences stored in `data_dir/settings.json`.
//!
//! Settings only control comfort and effects in the terminal UI (animations, confetti, mouse).
//! They never change what Broom does to the system and never enable network traffic.

use crate::util;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub format: u32,
    /// Theme key from `tui::theme::THEMES` (one of ten looks, default `slate`).
    pub theme: String,
    /// 3-second boot intro when the TUI starts (any key skips it).
    pub intro: bool,
    /// Animated broom and dust while a background job runs.
    pub animations: bool,
    /// Short confetti burst after a clean run that freed space.
    pub confetti: bool,
    /// Mouse clicks and wheel scrolling in the TUI (takes effect on the next start).
    pub mouse: bool,
    /// Command palette (`Ctrl+P` or `:`) in the TUI.
    pub palette: bool,
    /// Theme key used by the HTML report card (`broom report --html`).
    pub report_theme: String,
    /// Dry run (F2 in the TUI, sidebar switch in the desktop app); kept across restarts.
    pub dry_run: bool,
    /// Last open tab in the desktop app.
    pub desktop_tab: String,
    /// Last open tool in the desktop Tools tab.
    pub desktop_tool: String,
    /// Last open tab in the TUI (0-based index).
    pub tui_tab: usize,
    /// Desktop window size (logical pixels) and maximized state.
    pub window_w: u32,
    pub window_h: u32,
    pub window_max: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            format: FORMAT,
            theme: crate::tui::theme::DEFAULT_THEME.to_string(),
            intro: true,
            animations: true,
            confetti: true,
            mouse: true,
            palette: true,
            report_theme: crate::tui::theme::DEFAULT_THEME.to_string(),
            dry_run: false,
            desktop_tab: "overview".to_string(),
            desktop_tool: "tree".to_string(),
            tui_tab: 0,
            window_w: 0,
            window_h: 0,
            window_max: false,
        }
    }
}

/// Keys accepted by the Settings view and `broom settings`.
pub const KEYS: [(&str, &str); 5] = [
    ("intro", "3-second boot intro when the TUI starts (any key skips it)"),
    ("animations", "Animated broom and dust while a job runs"),
    ("confetti", "Confetti burst after a clean run that freed space"),
    ("mouse", "Mouse clicks and wheel in the TUI (applies on next start)"),
    ("palette", "Command palette: Ctrl+P or : opens one field for tabs, tools and actions"),
];

pub fn path() -> PathBuf {
    util::data_dir().join("settings.json")
}

/// Read the settings. A missing or unreadable file means defaults, and keys missing from an older
/// file keep their default value.
pub fn load() -> Settings {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|mut s| {
            s.format = FORMAT;
            if !crate::tui::theme::is_theme(&s.theme) {
                s.theme = crate::tui::theme::DEFAULT_THEME.to_string();
            }
            if !crate::tui::theme::is_theme(&s.report_theme) {
                s.report_theme = crate::tui::theme::DEFAULT_THEME.to_string();
            }
            if s.tui_tab >= 9 {
                s.tui_tab = 0;
            }
            if s.desktop_tab.trim().is_empty() {
                s.desktop_tab = "overview".to_string();
            }
            if s.desktop_tool.trim().is_empty() {
                s.desktop_tool = "tree".to_string();
            }
            s
        })
        .unwrap_or_default()
}

/// Write the settings atomically (temp file + rename).
pub fn save(s: &Settings) -> Result<(), String> {
    let p = path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let body = serde_json::to_string_pretty(s).map_err(|e| e.to_string())? + "\n";
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("could not save settings: {e}"))
}

pub fn get(s: &Settings, key: &str) -> Option<bool> {
    match key.trim().to_ascii_lowercase().as_str() {
        "intro" => Some(s.intro),
        "animations" => Some(s.animations),
        "confetti" => Some(s.confetti),
        "mouse" => Some(s.mouse),
        "palette" => Some(s.palette),
        _ => None,
    }
}

/// Set the theme by key or label; returns the stored lowercase key.
pub fn set_theme(s: &mut Settings, name: &str) -> Result<String, String> {
    let Some(i) = crate::tui::theme::theme_index(name) else {
        return Err(format!("unknown theme '{name}' (known: {})", crate::tui::theme::theme_keys().join(", ")));
    };
    s.theme = crate::tui::theme::THEMES[i].key.to_string();
    Ok(s.theme.clone())
}

pub fn set(s: &mut Settings, key: &str, on: bool) -> Result<(), String> {
    match key.trim().to_ascii_lowercase().as_str() {
        "intro" => s.intro = on,
        "animations" => s.animations = on,
        "confetti" => s.confetti = on,
        "mouse" => s.mouse = on,
        "palette" => s.palette = on,
        _ => return Err(format!("unknown setting '{key}' (known: intro, animations, confetti, mouse, palette)")),
    }
    Ok(())
}

/// Set the theme used by the HTML report card; returns the stored lowercase key.
pub fn set_report_theme(s: &mut Settings, name: &str) -> Result<String, String> {
    let Some(i) = crate::tui::theme::theme_index(name) else {
        return Err(format!("unknown theme '{name}' (known: {})", crate::tui::theme::theme_keys().join(", ")));
    };
    s.report_theme = crate::tui::theme::THEMES[i].key.to_string();
    Ok(s.report_theme.clone())
}

/// Parse a boolean switch: on/off, true/false, yes/no, 1/0.
pub fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "yes" | "1" | "enable" | "enabled" => Some(true),
        "off" | "false" | "no" | "0" | "disable" | "disabled" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("broom-settings-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &dir);
        dir
    }

    #[test]
    fn defaults_are_enabled_and_toggles_work() {
        let mut s = Settings::default();
        assert!(s.intro && s.animations && s.confetti && s.mouse);
        assert_eq!(get(&s, "intro"), Some(true));
        assert_eq!(get(&s, "confetti"), Some(true));
        set(&mut s, "intro", false).unwrap();
        assert!(!s.intro && s.animations);
        set(&mut s, "confetti", false).unwrap();
        assert!(!s.confetti && s.animations);
        set(&mut s, "animations", false).unwrap();
        set(&mut s, "mouse", false).unwrap();
        assert!(!s.animations && !s.mouse);
        assert_eq!(get(&s, "nope"), None);
        assert!(set(&mut s, "nope", true).is_err());
        assert_eq!(parse_bool(" ON "), Some(true));
        assert_eq!(parse_bool("off"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let base = temp_data("roundtrip");
        let s = Settings { theme: "nord".into(), intro: false, animations: false, confetti: false, ..Default::default() };
        save(&s).unwrap();
        assert_eq!(load(), s);
        assert!(base.join("settings.json").exists());
        assert!(!base.join("settings.json.tmp").exists(), "temp file must be renamed away");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_or_corrupt_file_falls_back_to_defaults() {
        let base = temp_data("corrupt");
        assert_eq!(load(), Settings::default());
        std::fs::write(base.join("settings.json"), "{ not json").unwrap();
        assert_eq!(load(), Settings::default());
        // partial file: missing keys keep their default
        std::fs::write(base.join("settings.json"), r#"{"confetti": false}"#).unwrap();
        let s = load();
        assert!(!s.confetti);
        assert!(s.intro && s.animations && s.mouse && s.format == FORMAT);
        assert_eq!(s.theme, "slate");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn theme_names_are_validated_and_stored_as_keys() {
        let mut s = Settings::default();
        assert_eq!(set_theme(&mut s, "Nord").unwrap(), "nord");
        assert_eq!(s.theme, "nord");
        assert_eq!(set_theme(&mut s, " amber ").unwrap(), "amber");
        assert!(set_theme(&mut s, "neon").is_err());
        assert_eq!(s.theme, "amber");
        // an unknown theme in an old or edited file falls back to the default
        let base = temp_data("badtheme");
        std::fs::write(base.join("settings.json"), r#"{"theme": "neon"}"#).unwrap();
        assert_eq!(load().theme, "slate");
        let _ = std::fs::remove_dir_all(&base);
    }
}
