//! Setup wizard backend for the Broom desktop app (Linux "Breeze Dark Wizard").
//!
//! On Linux the desktop app ships as an AppImage. The wizard integrates the running
//! AppImage for the current user: `~/.local/bin/broom-desktop`, a `broom` launcher,
//! a freedesktop menu entry, the app icon, an optional desktop shortcut and a manifest
//! that the uninstaller uses. Nothing here needs root and nothing touches system folders.
//!
//! On Windows and macOS every action compiles but reports that the wizard is Linux-only:
//! the native installer (NSIS setup / DMG drag window) handles those platforms.

use broom::util;
use serde_json::{json, Value};

/// UTC time stamp for the install manifest, formatted with only the standard library
/// (the desktop backend does not depend on chrono itself).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn now_stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", year, month, day, rem / 3600, (rem % 3600) / 60, rem % 60)
}
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static UNINSTALL_HINT: AtomicBool = AtomicBool::new(false);

/// `broom-desktop --setup --uninstall` asks the wizard to open on the uninstall screen.
pub fn set_uninstall_hint() {
    UNINSTALL_HINT.store(true, Ordering::Relaxed);
}

fn uninstall_hint() -> bool {
    UNINSTALL_HINT.load(Ordering::Relaxed)
}

#[cfg(target_os = "linux")]
const APPLIES: bool = true;
#[cfg(not(target_os = "linux"))]
const APPLIES: bool = false;

// Embedded app icons: the wizard installs them as hicolor theme icons, so no external
// file next to the binary is needed. Only the Linux implementation reads them.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ICON_32: &[u8] = include_bytes!("../icons/32x32.png");
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ICON_128: &[u8] = include_bytes!("../icons/128x128.png");
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ICON_256: &[u8] = include_bytes!("../icons/128x128@2x.png");
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const ICONS: [(&str, &[u8]); 3] = [("32x32", ICON_32), ("128x128", ICON_128), ("256x256", ICON_256)];

// ---------------------------------------------------------------- paths (display on every OS)

fn install_dir() -> PathBuf {
    util::home().join(".local/bin")
}

fn binary_target() -> PathBuf {
    install_dir().join("broom-desktop")
}

fn command_path() -> PathBuf {
    install_dir().join("broom")
}

fn share_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| util::home().join(".local/share"))
}

fn apps_dir() -> PathBuf {
    share_dir().join("applications")
}

fn icons_root() -> PathBuf {
    share_dir().join("icons/hicolor")
}

fn desktop_entry_path() -> PathBuf {
    apps_dir().join("broom.desktop")
}

fn desktop_dir() -> PathBuf {
    let cfg = util::home().join(".config/user-dirs.dirs");
    if let Ok(text) = std::fs::read_to_string(&cfg) {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("XDG_DESKTOP_DIR=") {
                let raw = rest.trim().trim_matches('"');
                let home = util::home();
                let expanded = if let Some(sub) = raw.strip_prefix("$HOME/") {
                    home.join(sub)
                } else if raw == "$HOME" {
                    home
                } else if raw.starts_with('/') {
                    PathBuf::from(raw)
                } else {
                    continue;
                };
                return expanded;
            }
        }
    }
    util::home().join("Desktop")
}

fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

fn manifest_path() -> PathBuf {
    util::data_dir().join("setup-manifest.json")
}

fn dismissed_path() -> PathBuf {
    util::data_dir().join(".setup-dismissed")
}

fn read_manifest() -> Option<Value> {
    let text = std::fs::read_to_string(manifest_path()).ok()?;
    serde_json::from_str::<Value>(&text).ok().filter(|v| v.is_object())
}

fn manifest_version() -> Option<String> {
    read_manifest().and_then(|m| m["version"].as_str().map(str::to_string))
}

fn dir_size(path: &Path) -> u64 {
    fn walk(p: &Path, depth: u8) -> u64 {
        if depth > 6 {
            return 0;
        }
        let Ok(rd) = std::fs::read_dir(p) else { return 0 };
        let mut sum = 0u64;
        for e in rd.flatten() {
            let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
            if md.file_type().is_symlink() {
                continue;
            }
            if md.is_dir() {
                sum += walk(&e.path(), depth + 1);
            } else {
                sum += md.len();
            }
        }
        sum
    }
    walk(path, 0)
}

#[cfg(target_os = "linux")]
fn cli_on_path() -> Option<PathBuf> {
    let wrapper = command_path();
    let (code, out) = util::run_status("which", &["broom"]);
    if code != 0 {
        return None;
    }
    let first = out.lines().next()?.trim();
    if first.is_empty() {
        return None;
    }
    let found = PathBuf::from(first);
    if found == wrapper {
        return None;
    }
    Some(found)
}

#[cfg(not(target_os = "linux"))]
fn cli_on_path() -> Option<PathBuf> {
    None
}

// ---------------------------------------------------------------- status

fn unsupported() -> Value {
    json!({
        "ok": false,
        "error": "The setup wizard is only available on Linux. Windows and macOS use the Broom installer for their platform.",
        "steps": [],
        "created": [],
        "removed": []
    })
}

/// `needed`: should the wizard open by itself on first start?
/// Linux only, not yet installed, not dismissed, and either running from an AppImage
/// or a release build started from outside `~/.local/bin`.
pub fn should_show() -> bool {
    #[cfg(target_os = "linux")]
    {
        if cfg!(debug_assertions) && appimage().is_none() {
            return false;
        }
        status()["needed"].as_bool().unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

pub fn status() -> Value {
    let src = appimage().unwrap_or_else(exe_path);
    let installed = APPLIES && (manifest_path().exists() || desktop_entry_path().exists());
    let dismissed = dismissed_path().exists();
    let mut needed = false;
    if APPLIES && !installed && !dismissed {
        needed = !cfg!(debug_assertions) || appimage().is_some();
    }
    let data = util::data_dir();
    json!({
        "needed": needed,
        "os_linux": APPLIES,
        "installed": installed,
        "installed_version": manifest_version(),
        "dismissed": dismissed,
        "appimage": appimage().map(|p| p.display().to_string()),
        "exe": src.display().to_string(),
        "install_dir": install_dir().display().to_string(),
        "binary_target": binary_target().display().to_string(),
        "command_path": command_path().display().to_string(),
        "desktop_entry": desktop_entry_path().display().to_string(),
        "icon_dir": icons_root().display().to_string(),
        "desktop_dir": desktop_dir().display().to_string(),
        "data_dir": data.display().to_string(),
        "data_bytes": dir_size(&data),
        "cli_on_path": cli_on_path().map(|p| p.display().to_string()),
        "version": util::VERSION,
        "arch": util::native_arch(),
        "os": util::os_name(),
        "uninstall_hint": uninstall_hint()
    })
}

pub fn check() -> Value {
    let m = read_manifest();
    json!({
        "installed": APPLIES && (m.is_some() || desktop_entry_path().exists()),
        "installed_version": manifest_version(),
        "manifest": m.unwrap_or(Value::Null)
    })
}

pub fn dismiss() -> Value {
    let path = dismissed_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(&path, b"dismissed\n") {
        Ok(()) => json!({"ok": true, "dismissed": true}),
        Err(e) => json!({"ok": false, "error": format!("Could not save the dismissal: {e}")}),
    }
}

pub fn open_url(url: &str) -> Result<Value, String> {
    if !url.starts_with("https://github.com/philppplik/broom") {
        return Err("only Broom release pages can be opened from the wizard".into());
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| format!("could not open the browser: {e}"))?;
        Ok(json!({"ok": true, "url": url}))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = url;
        Err("opening a browser from the wizard is only available on Linux".into())
    }
}

// ---------------------------------------------------------------- install / uninstall / update

pub fn install(menu: bool, command: bool, desktop_shortcut: bool) -> Value {
    #[cfg(target_os = "linux")]
    {
        linux::install(menu, command, desktop_shortcut)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (menu, command, desktop_shortcut);
        unsupported()
    }
}

pub fn uninstall(keep_data: bool, confirm: bool) -> Value {
    #[cfg(target_os = "linux")]
    {
        linux::uninstall(keep_data, confirm)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (keep_data, confirm);
        unsupported()
    }
}

pub fn update_run() -> Result<Value, String> {
    #[cfg(target_os = "linux")]
    {
        linux::update_run()
    }
    #[cfg(not(target_os = "linux"))]
    {
        Err("Wizard updates are only available on Linux.".into())
    }
}

// ---------------------------------------------------------------- Linux implementation

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    pub(super) fn step(id: &str, label: &str, status: &str, detail: impl Into<String>) -> Value {
        json!({"id": id, "label": label, "status": status, "detail": detail.into()})
    }

    fn io_msg(verb: &str, path: &Path, e: &std::io::Error) -> String {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            format!("Permission denied: cannot {verb} {}. Make sure the folder is writable.", path.display())
        } else if e.kind() == std::io::ErrorKind::StorageFull || e.raw_os_error() == Some(28) {
            format!("Not enough disk space to {verb} {}.", path.display())
        } else {
            format!("Could not {verb} {}: {e}", path.display())
        }
    }

    fn file_mode(path: &Path, mode: u32) -> Result<(), std::io::Error> {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
    }

    fn write_file(path: &Path, data: &[u8], mode: u32) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io_msg("create", dir, &e))?;
        }
        let tmp = path.with_file_name(format!(".{}.tmp", path.file_name().unwrap_or_default().to_string_lossy()));
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&tmp, data).map_err(|e| io_msg("write", &tmp, &e))?;
        file_mode(&tmp, mode).map_err(|e| io_msg("set permissions on", &tmp, &e))?;
        std::fs::rename(&tmp, path).map_err(|e| io_msg("write", path, &e))
    }

    fn desktop_entry_text(target: &Path) -> String {
        let raw = target.display().to_string();
        let exec = if raw.contains(' ') || raw.contains('"') {
            format!("\"{}\"", raw.replace('\\', "\\\\").replace('"', "\\\""))
        } else {
            raw
        };
        format!(
            "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Broom\nGenericName=PC Cleaner\n\
             Comment=Clean junk, free up RAM, uninstall apps, tweak and diagnose your PC\n\
             Exec={exec}\nIcon=broom\nTerminal=false\nCategories=Utility;System;\n\
             Keywords=cleaner;uninstall;tweaks;disk;memory;\nStartupNotify=true\nStartupWMClass=Broom\n"
        )
    }

    fn icon_files() -> Vec<(PathBuf, &'static [u8])> {
        ICONS.iter().map(|(size, bytes)| (icons_root().join(size).join("apps/broom.png"), *bytes)).collect()
    }

    fn run_desktop_db(apps: &Path) -> Option<bool> {
        if !util::has_cmd("update-desktop-database") {
            return None;
        }
        Some(util::run_status("update-desktop-database", &[&apps.to_string_lossy()]).0 == 0)
    }

    fn copy_binary(src: &Path, target: &Path) -> Result<bool, String> {
        if src == target {
            return Ok(true);
        }
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io_msg("create", dir, &e))?;
        }
        let tmp = target.with_file_name(".broom-desktop.new");
        let _ = std::fs::remove_file(&tmp);
        std::fs::copy(src, &tmp).map_err(|e| io_msg("copy to", &tmp, &e))?;
        file_mode(&tmp, 0o755).map_err(|e| io_msg("set permissions on", &tmp, &e))?;
        std::fs::rename(&tmp, target).map_err(|e| io_msg("replace", target, &e))?;
        Ok(false)
    }

    pub(super) fn install(menu: bool, command: bool, desktop_shortcut: bool) -> Value {
        let mut steps: Vec<Value> = Vec::new();
        let mut managed: Vec<String> = Vec::new();
        let mut created: Vec<String> = Vec::new();
        let src = appimage().unwrap_or_else(exe_path);
        let target = binary_target();
        let target_s = target.display().to_string();

        // 1. environment
        if !src.is_file() {
            steps.push(step("check", "Checking environment", "failed", format!("Running binary not found at {}", src.display())));
            return json!({
                "ok": false,
                "error": "Broom could not find its own binary on disk. Download the AppImage again from GitHub releases.",
                "steps": steps, "created": created, "managed": managed
            });
        }
        steps.push(step("check", "Checking environment", "ok", format!("Source: {}", src.display())));

        // 2. copy the binary (required)
        match copy_binary(&src, &target) {
            Ok(true) => steps.push(step("binary", "Copying Broom Desktop", "skipped", format!("Already in place: {target_s}"))),
            Ok(false) => {
                created.push(target_s.clone());
                steps.push(step("binary", "Copying Broom Desktop", "ok", target_s.clone()));
            }
            Err(e) => {
                steps.push(step("binary", "Copying Broom Desktop", "failed", e.clone()));
                return json!({
                    "ok": false,
                    "error": format!("Broom could not be installed: {e}"),
                    "steps": steps, "created": created, "managed": managed
                });
            }
        }
        let bytes = std::fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
        managed.push(target_s.clone());
        if let Some(last) = steps.last_mut() {
            if last["status"] == "ok" {
                last["detail"] = json!(format!("{target_s} · {} bytes", bytes));
            }
        }

        // 3. icons
        let mut icon_ok = true;
        for (path, data) in icon_files() {
            match write_file(&path, data, 0o644) {
                Ok(()) => managed.push(path.display().to_string()),
                Err(e) => {
                    icon_ok = false;
                    steps.push(step("icon", "Installing the app icon", "failed", e));
                    break;
                }
            }
        }
        if icon_ok {
            let root = icons_root().display().to_string();
            steps.push(step("icon", "Installing the app icon", "ok", format!("broom.png · 3 sizes in {root}")));
        }

        // 4. menu entry
        let entry = desktop_entry_path();
        let entry_s = entry.display().to_string();
        if menu {
            match write_file(&entry, desktop_entry_text(&target).as_bytes(), 0o755) {
                Ok(()) => {
                    created.push(entry_s.clone());
                    managed.push(entry_s.clone());
                    steps.push(step("desktop", "Writing the menu entry", "ok", entry_s));
                }
                Err(e) => steps.push(step("desktop", "Writing the menu entry", "failed", e)),
            }
        } else {
            steps.push(step("desktop", "Writing the menu entry", "skipped", "Menu entry not requested"));
        }

        // 5. `broom` launcher
        let wrapper = command_path();
        let wrapper_s = wrapper.display().to_string();
        if command {
            if let Some(cli) = cli_on_path() {
                steps.push(step(
                    "command",
                    "Creating the broom command",
                    "skipped",
                    format!("A broom CLI is already on PATH: {}", cli.display()),
                ));
            } else {
                let script = format!(
                    "#!/bin/sh\n# Broom launcher created by Broom Setup. Remove it with: broom-desktop --setup --uninstall\nexec \"{target_s}\" \"$@\"\n"
                );
                match write_file(&wrapper, script.as_bytes(), 0o755) {
                    Ok(()) => {
                        created.push(wrapper_s.clone());
                        managed.push(wrapper_s.clone());
                        steps.push(step("command", "Creating the broom command", "ok", format!("{wrapper_s} → Broom Desktop")));
                    }
                    Err(e) => steps.push(step("command", "Creating the broom command", "failed", e)),
                }
            }
        } else {
            steps.push(step("command", "Creating the broom command", "skipped", "Command not requested"));
        }

        // 6. desktop shortcut (optional)
        if desktop_shortcut {
            let shortcut = desktop_dir().join("broom.desktop");
            let shortcut_s = shortcut.display().to_string();
            match write_file(&shortcut, desktop_entry_text(&target).as_bytes(), 0o755) {
                Ok(()) => {
                    created.push(shortcut_s.clone());
                    managed.push(shortcut_s.clone());
                    // Mark the launcher as trusted for desktops that check it (GNOME); best effort.
                    if util::has_cmd("gio") {
                        let _ = util::run_status("gio", &["set", &shortcut_s, "metadata::trusted", "true"]);
                    }
                    steps.push(step("shortcut", "Creating the desktop shortcut", "ok", shortcut_s));
                }
                Err(e) => steps.push(step("shortcut", "Creating the desktop shortcut", "failed", e)),
            }
        } else {
            steps.push(step("shortcut", "Creating the desktop shortcut", "skipped", "Desktop shortcut not requested"));
        }

        // 7. register + manifest
        let db = run_desktop_db(&apps_dir());
        let db_ok = db != Some(false);
        let manifest = json!({
            "version": util::VERSION,
            "installed_at": now_stamp(),
            "source": src.display().to_string(),
            "binary": target_s,
            "managed": managed,
        });
        match serde_json::to_string_pretty(&manifest)
            .map_err(|e| e.to_string())
            .and_then(|text| write_file(&manifest_path(), text.as_bytes(), 0o644))
        {
            Ok(()) => {
                if db_ok {
                    let detail = match db {
                        Some(true) => "Desktop database updated".to_string(),
                        _ => "Menu entry written (update-desktop-database not installed; caches refresh on next login)".to_string(),
                    };
                    steps.push(step("register", "Registering with the desktop", "ok", detail));
                } else {
                    steps.push(step("register", "Registering with the desktop", "ok", "Install manifest saved; desktop database update failed (caches refresh on next login)"));
                }
            }
            Err(e) => steps.push(step("register", "Registering with the desktop", "failed", e)),
        }

        let _ = std::fs::remove_file(dismissed_path());

        let failed = steps.iter().find(|s| s["status"] == "failed").cloned();
        let ok = failed.is_none();
        json!({
            "ok": ok,
            "error": failed.as_ref().map(|s| format!("{}: {}", s["label"].as_str().unwrap_or("Step"), s["detail"].as_str().unwrap_or("failed"))),
            "steps": steps,
            "created": created,
            "managed": manifest["managed"],
            "version": util::VERSION
        })
    }

    fn under_home(path: &Path) -> bool {
        let home = util::home();
        path.starts_with(&home) && path != home
    }

    pub(super) fn uninstall(keep_data: bool, confirm: bool) -> Value {
        if !confirm {
            return json!({"ok": false, "error": "Uninstall was not confirmed.", "steps": [], "removed": [], "kept_data": keep_data});
        }
        let manifest = read_manifest();
        let data = util::data_dir();
        let mut steps: Vec<Value> = Vec::new();
        let mut removed: Vec<String> = Vec::new();
        let mut freed = 0u64;
        let mut failed: Option<String> = None;

        if manifest.is_none() && !desktop_entry_path().exists() && !binary_target().exists() {
            return json!({
                "ok": true,
                "steps": [step("files", "Looking for the installation", "skipped", "Nothing was installed by Broom Setup.")],
                "removed": [], "freed_bytes": 0, "kept_data": keep_data, "data_dir": data.display().to_string()
            });
        }

        // Managed paths come from the manifest; without one we only remove our own fixed paths.
        let mut managed: Vec<PathBuf> = manifest
            .as_ref()
            .and_then(|m| m["managed"].as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(PathBuf::from)).collect())
            .unwrap_or_default();
        if managed.is_empty() {
            managed.push(binary_target());
            managed.push(command_path());
            managed.push(desktop_entry_path());
            for (path, _) in icon_files() {
                managed.push(path);
            }
            managed.push(desktop_dir().join("broom.desktop"));
        }

        let mut removed_files = 0usize;
        for path in &managed {
            if !under_home(path) {
                continue;
            }
            let Ok(md) = std::fs::symlink_metadata(path) else { continue };
            if md.is_dir() {
                continue;
            }
            let size = md.len();
            match std::fs::remove_file(path) {
                Ok(()) => {
                    removed_files += 1;
                    freed += size;
                    removed.push(path.display().to_string());
                }
                Err(e) => {
                    let msg = io_msg("remove", path, &e);
                    if failed.is_none() {
                        failed = Some(msg);
                    }
                }
            }
        }
        if let Some(err) = &failed {
            steps.push(step("files", "Removing app files and shortcuts", "failed", err.clone()));
        } else if removed_files == 0 {
            steps.push(step("files", "Removing app files and shortcuts", "skipped", "Nothing left to remove"));
        } else {
            steps.push(step("files", "Removing app files and shortcuts", "ok", format!("{removed_files} file(s) removed · {freed} bytes")));
        }

        match run_desktop_db(&apps_dir()) {
            Some(true) => steps.push(step("database", "Refreshing the menu", "ok", "Desktop database updated")),
            Some(false) => steps.push(step("database", "Refreshing the menu", "skipped", "update-desktop-database failed; caches refresh on next login")),
            None => steps.push(step("database", "Refreshing the menu", "skipped", "update-desktop-database not installed; caches refresh on next login")),
        }

        // The manifest itself is metadata, not user data.
        let _ = std::fs::remove_file(manifest_path());
        if keep_data {
            steps.push(step("data", "Keeping your data", "skipped", format!("Kept: {} · {} bytes", data.display(), dir_size(&data))));
        } else if data.exists() {
            let size = dir_size(&data);
            match std::fs::remove_dir_all(&data) {
                Ok(()) => {
                    freed += size;
                    removed.push(data.display().to_string());
                    steps.push(step("data", "Removing your data", "ok", format!("{} removed · {size} bytes", data.display())));
                }
                Err(e) => {
                    let msg = io_msg("remove", &data, &e);
                    if failed.is_none() {
                        failed = Some(msg.clone());
                    }
                    steps.push(step("data", "Removing your data", "failed", msg));
                }
            }
        } else {
            steps.push(step("data", "Removing your data", "skipped", "No data folder found"));
        }

        let ok = failed.is_none();
        json!({
            "ok": ok,
            "error": failed,
            "steps": steps,
            "removed": removed,
            "freed_bytes": freed,
            "kept_data": keep_data,
            "data_dir": data.display().to_string()
        })
    }

    // ------------------------------------------------------------ verified AppImage update

    fn download(url: &str, dest: &Path) -> Result<(), String> {
        if !util::has_cmd("curl") {
            return Err("curl is not installed, so the update cannot be downloaded".into());
        }
        let (code, out) = util::run_status(
            "curl",
            &["-fsSL", "--max-time", "300", "-H", "User-Agent: broom", "-o", &dest.to_string_lossy(), url],
        );
        if code == 0 && dest.is_file() {
            Ok(())
        } else {
            let msg = out.trim();
            Err(format!("download failed: {}", if msg.is_empty() { "network error" } else { msg }))
        }
    }

    fn fetch_text(url: &str) -> Result<String, String> {
        if !util::has_cmd("curl") {
            return Err("curl is not installed".into());
        }
        let (code, out) = util::run_status("curl", &["-fsSL", "--max-time", "30", "-H", "User-Agent: broom", url]);
        if code == 0 {
            Ok(out)
        } else {
            Err(format!("request failed: {}", out.trim()))
        }
    }

    pub(super) fn update_run() -> Result<Value, String> {
        let rel = broom::update::latest_release()?;
        let arch = if util::native_arch().eq_ignore_ascii_case("ARM64") { "arm64" } else { "x64" };
        let asset_name = format!("broom-desktop-linux-{arch}.AppImage");
        let asset = rel
            .assets
            .iter()
            .find(|a| a.name == asset_name)
            .ok_or_else(|| format!("This release has no {asset_name} asset. Download it from the release page."))?
            .clone();
        let sums_url = rel
            .assets
            .iter()
            .find(|a| a.name == "SHA256SUMS.txt")
            .map(|a| a.url.clone())
            .ok_or("This release has no SHA256SUMS.txt, so the update cannot be verified")?;

        let target = read_manifest()
            .and_then(|m| m["binary"].as_str().map(PathBuf::from))
            .filter(|p| p.exists())
            .or_else(appimage)
            .unwrap_or_else(exe_path);
        if !target.is_file() {
            return Err("The installed Broom binary could not be found on disk.".into());
        }

        let mut steps: Vec<Value> = Vec::new();
        steps.push(step("check", "Checking the release", "ok", format!("{} → {}", util::VERSION, rel.tag)));

        let tmpdir = std::env::temp_dir().join(format!("broom-setup-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmpdir);
        std::fs::create_dir_all(&tmpdir).map_err(|e| io_msg("create", &tmpdir, &e))?;
        let download_path = tmpdir.join(&asset_name);
        let result = (|| -> Result<Value, String> {
            // download
            if let Err(e) = download(&asset.url, &download_path) {
                steps.push(step("download", "Downloading Broom", "failed", e.clone()));
                return Ok(json!({"ok": false, "error": e, "steps": steps, "version": rel.tag}));
            }
            let size = std::fs::metadata(&download_path).map(|m| m.len()).unwrap_or(0);
            steps.push(step("download", "Downloading Broom", "ok", format!("{} · {size} bytes", asset_name)));

            // checksum
            let sums = fetch_text(&sums_url)?;
            let expected = broom::update::checksum_for(&sums, &asset_name)
                .ok_or_else(|| format!("SHA256SUMS.txt has no entry for {asset_name}"))?;
            let got = broom::update::sha256_file(&download_path)?;
            if !got.eq_ignore_ascii_case(&expected) {
                steps.push(step("verify", "Verifying the download", "failed", format!("checksum mismatch: expected {expected}, got {got}")));
                return Ok(json!({
                    "ok": false,
                    "error": "The download does not match the published checksum. Broom stopped and changed nothing.",
                    "steps": steps, "version": rel.tag
                }));
            }
            // build provenance (where possible)
            let att_note = match broom::update::verify_attestation(&download_path) {
                broom::update::Attestation::Verified => "checksum ok · build provenance verified".to_string(),
                broom::update::Attestation::Skipped(why) => format!("checksum ok · provenance skipped ({why})"),
                broom::update::Attestation::Failed(why) => {
                    steps.push(step("verify", "Verifying the download", "failed", format!("build provenance check failed: {why}")));
                    return Ok(json!({
                        "ok": false,
                        "error": "The build provenance check failed. Broom stopped and changed nothing.",
                        "steps": steps, "version": rel.tag
                    }));
                }
            };
            steps.push(step("verify", "Verifying the download", "ok", att_note));

            // replace atomically in the same folder
            let tmp_target = target.with_file_name(".broom-desktop.update");
            let _ = std::fs::remove_file(&tmp_target);
            std::fs::copy(&download_path, &tmp_target).map_err(|e| io_msg("copy to", &tmp_target, &e))?;
            file_mode(&tmp_target, 0o755).map_err(|e| io_msg("set permissions on", &tmp_target, &e))?;
            std::fs::rename(&tmp_target, &target).map_err(|e| io_msg("replace", &target, &e))?;
            steps.push(step("replace", "Replacing Broom Desktop", "ok", format!("{} · restart Broom to use the new version", target.display())));

            // remember the new version in the manifest
            if let Some(mut m) = read_manifest() {
                m["version"] = json!(rel.tag.trim_start_matches(['v', 'V']));
                m["updated_at"] = json!(now_stamp());
                if let Ok(text) = serde_json::to_string_pretty(&m) {
                    let _ = write_file(&manifest_path(), text.as_bytes(), 0o644);
                }
            }
            Ok(json!({"ok": true, "version": rel.tag.trim_start_matches(['v', 'V']), "target": target.display().to_string(), "steps": steps, "bytes": size}))
        })();
        let _ = std::fs::remove_dir_all(&tmpdir);
        result
    }
}
