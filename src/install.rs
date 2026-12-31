//! App catalog and install plans for winget (Windows), brew (macOS) and flatpak/apt (Linux).
//!
//! The catalog is data only: winutil's `applications.json` (MIT, Chris Titus Tech / CT Tech Group LLC)
//! is embedded unmodified from `third_party/winutil/`. Broom adds a small mapping table for macOS
//! and Linux package ids. Nothing here touches the network until the user confirms a plan.

use crate::util::{self, fs as bfs};
use serde::Deserialize;
use std::collections::BTreeMap;

const APPS: &str = include_str!("../third_party/winutil/applications.json");

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawApp {
    content: String,
    description: String,
    category: String,
    link: String,
    winget: String,
    foss: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrewKind {
    Formula,
    Cask,
}

impl BrewKind {
    pub fn label(self) -> &'static str {
        match self {
            BrewKind::Formula => "formula",
            BrewKind::Cask => "cask",
        }
    }
}

/// Package ids for macOS and Linux for a winutil catalog key.
struct Cross {
    key: &'static str,
    brew: Option<(BrewKind, &'static str)>,
    flatpak: Option<&'static str>,
    apt: Option<&'static str>,
}

use BrewKind::{Cask, Formula};

const CROSS: &[Cross] = &[
    Cross { key: "7zip", brew: Some((Formula, "sevenzip")), flatpak: None, apt: Some("p7zip-full") },
    Cross { key: "audacity", brew: Some((Cask, "audacity")), flatpak: Some("org.audacityteam.Audacity"), apt: Some("audacity") },
    Cross { key: "bitwarden", brew: Some((Cask, "bitwarden")), flatpak: Some("com.bitwarden.desktop"), apt: None },
    Cross { key: "blender", brew: Some((Cask, "blender")), flatpak: Some("org.blender.Blender"), apt: Some("blender") },
    Cross { key: "chrome", brew: Some((Cask, "google-chrome")), flatpak: None, apt: None },
    Cross { key: "discord", brew: Some((Cask, "discord")), flatpak: Some("com.discordapp.Discord"), apt: None },
    Cross { key: "firefox", brew: Some((Cask, "firefox")), flatpak: Some("org.mozilla.firefox"), apt: Some("firefox") },
    Cross { key: "gimp", brew: Some((Cask, "gimp")), flatpak: Some("org.gimp.GIMP"), apt: Some("gimp") },
    Cross { key: "git", brew: Some((Formula, "git")), flatpak: None, apt: Some("git") },
    Cross { key: "githubcli", brew: Some((Formula, "gh")), flatpak: None, apt: Some("gh") },
    Cross { key: "handbrake", brew: Some((Cask, "handbrake")), flatpak: Some("fr.handbrake.ghb"), apt: Some("handbrake") },
    Cross { key: "joplin", brew: Some((Cask, "joplin")), flatpak: Some("net.cozic.joplin_desktop"), apt: None },
    Cross { key: "keepassxc", brew: Some((Cask, "keepassxc")), flatpak: Some("org.keepassxc.KeePassXC"), apt: Some("keepassxc") },
    Cross { key: "libreoffice", brew: Some((Cask, "libreoffice")), flatpak: Some("org.libreoffice.LibreOffice"), apt: Some("libreoffice") },
    Cross { key: "nodejs", brew: Some((Formula, "node")), flatpak: None, apt: Some("nodejs") },
    Cross { key: "obs", brew: Some((Cask, "obs")), flatpak: Some("com.obsproject.Studio"), apt: None },
    Cross { key: "obsidian", brew: Some((Cask, "obsidian")), flatpak: Some("md.obsidian.Obsidian"), apt: None },
    Cross { key: "onlyoffice", brew: Some((Cask, "onlyoffice")), flatpak: Some("org.onlyoffice.desktopeditors"), apt: None },
    Cross { key: "python3", brew: Some((Formula, "python")), flatpak: None, apt: Some("python3") },
    Cross { key: "qbittorrent", brew: Some((Cask, "qbittorrent")), flatpak: Some("org.qbittorrent.qBittorrent"), apt: Some("qbittorrent") },
    Cross { key: "signal", brew: Some((Cask, "signal")), flatpak: Some("org.signal.Signal"), apt: None },
    Cross { key: "steam", brew: Some((Cask, "steam")), flatpak: Some("com.valvesoftware.Steam"), apt: Some("steam") },
    Cross { key: "telegram", brew: Some((Cask, "telegram")), flatpak: Some("org.telegram.desktop"), apt: None },
    Cross { key: "thunderbird", brew: Some((Cask, "thunderbird")), flatpak: Some("org.mozilla.Thunderbird"), apt: Some("thunderbird") },
    Cross { key: "vlc", brew: Some((Cask, "vlc")), flatpak: Some("org.videolan.VLC"), apt: Some("vlc") },
    Cross { key: "vscode", brew: Some((Cask, "visual-studio-code")), flatpak: Some("com.visualstudio.code"), apt: None },
    Cross { key: "vscodium", brew: Some((Cask, "vscodium")), flatpak: Some("com.vscodium.codium"), apt: None },
    Cross { key: "wireshark", brew: Some((Cask, "wireshark")), flatpak: Some("org.wireshark.Wireshark"), apt: Some("wireshark") },
    Cross { key: "zoom", brew: Some((Cask, "zoom")), flatpak: None, apt: None },
];

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub key: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub homepage: String,
    pub foss: bool,
    pub winget: Option<String>,
    pub brew: Option<(BrewKind, String)>,
    pub flatpak: Option<String>,
    pub apt: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Macos,
    Linux,
}

pub fn platform() -> Platform {
    if cfg!(windows) {
        Platform::Windows
    } else if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// One concrete install command. It is shown to the user before anything runs.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Plan {
    pub manager: &'static str,
    pub command: Vec<String>,
    /// true when the command needs root (apt), so Broom runs it visibly in the terminal
    pub needs_admin: bool,
    pub note: String,
}

impl Plan {
    pub fn display(&self) -> String {
        self.command.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect::<Vec<_>>().join(" ")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub app: App,
    pub plan: Option<Plan>,
    /// why there is no plan (package manager missing)
    pub reason: String,
}

/// The full embedded catalog: every winutil entry, enriched with macOS/Linux ids where known.
pub fn catalog() -> Vec<App> {
    let map: BTreeMap<String, RawApp> = serde_json::from_str(APPS).unwrap_or_default();
    let mut v = Vec::new();
    for (key, raw) in map {
        if key.starts_with('_') || raw.content.trim().is_empty() {
            continue;
        }
        let cross = CROSS.iter().find(|c| c.key == key);
        let winget = (!raw.winget.trim().is_empty()).then(|| raw.winget.trim().to_string());
        if winget.is_none() && cross.is_none() {
            continue;
        }
        v.push(App {
            key,
            name: raw.content.trim().to_string(),
            description: raw.description.trim().to_string(),
            category: raw.category.trim().to_string(),
            homepage: raw.link.trim().to_string(),
            foss: raw.foss,
            winget,
            brew: cross.and_then(|c| c.brew).map(|(k, n)| (k, n.to_string())),
            flatpak: cross.and_then(|c| c.flatpak).map(String::from),
            apt: cross.and_then(|c| c.apt).map(String::from),
        });
    }
    v
}

fn has_mapping(p: Platform, a: &App) -> bool {
    match p {
        Platform::Windows => a.winget.is_some(),
        Platform::Macos => a.brew.is_some(),
        Platform::Linux => a.flatpak.is_some() || a.apt.is_some(),
    }
}

/// Plan for one app on one platform, given which package managers exist (`avail("winget")`, ...).
pub fn plan_for(p: Platform, a: &App, avail: &dyn Fn(&str) -> bool) -> Result<Plan, String> {
    match p {
        Platform::Windows => {
            let raw = a.winget.as_deref().ok_or("no winget id for this app")?;
            if !avail("winget") {
                return Err("winget not found (install App Installer from the Microsoft Store)".into());
            }
            let (source, id) = match raw.strip_prefix("msstore:") {
                Some(id) => ("msstore", id),
                None => ("winget", raw),
            };
            Ok(Plan {
                manager: "winget",
                command: vec![
                    "winget".into(),
                    "install".into(),
                    "--id".into(),
                    id.into(),
                    "--exact".into(),
                    "--source".into(),
                    source.into(),
                    "--accept-package-agreements".into(),
                    "--accept-source-agreements".into(),
                ],
                needs_admin: false,
                note: "winget installs for the current user where the package allows it. If a package needs admin rights, Windows shows its own UAC prompt.".into(),
            })
        }
        Platform::Macos => {
            let (kind, name) = a.brew.as_ref().ok_or("no Homebrew package for this app")?;
            if !avail("brew") {
                return Err("brew not found (install Homebrew first: https://brew.sh)".into());
            }
            let mut command = vec!["brew".to_string(), "install".to_string()];
            if *kind == Cask {
                command.push("--cask".into());
            }
            command.push(name.clone());
            Ok(Plan {
                manager: "brew",
                command,
                needs_admin: false,
                note: "Homebrew installs without administrator rights. Broom never runs sudo here.".into(),
            })
        }
        Platform::Linux => {
            if let Some(id) = &a.flatpak {
                if avail("flatpak") {
                    return Ok(Plan {
                        manager: "flatpak",
                        command: vec![
                            "flatpak".into(),
                            "install".into(),
                            "--user".into(),
                            "--noninteractive".into(),
                            "--assumeyes".into(),
                            "flathub".into(),
                            id.clone(),
                        ],
                        needs_admin: false,
                        note: "Installs for the current user from Flathub. The Flathub remote must be added already (`flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo`).".into(),
                    });
                }
            }
            if let Some(pkg) = &a.apt {
                if avail("apt-get") {
                    return Ok(Plan {
                        manager: "apt",
                        command: vec!["sudo".into(), "apt-get".into(), "install".into(), "-y".into(), pkg.clone()],
                        needs_admin: true,
                        note: "apt needs administrator rights. Broom runs sudo in the terminal, so you see the password prompt; it never elevates silently.".into(),
                    });
                }
            }
            let missing = if a.flatpak.is_some() && a.apt.is_some() {
                "flatpak and apt-get not found"
            } else if a.flatpak.is_some() {
                "flatpak not found"
            } else {
                "apt-get not found"
            };
            Err(missing.into())
        }
    }
}

/// Apps for this platform (with or without an available package manager) and their plans.
pub fn offered_with(p: Platform, avail: &dyn Fn(&str) -> bool) -> Vec<Offer> {
    catalog()
        .into_iter()
        .filter(|a| has_mapping(p, a))
        .map(|app| {
            let (plan, reason) = match plan_for(p, &app, avail) {
                Ok(plan) => (Some(plan), String::new()),
                Err(reason) => (None, reason),
            };
            Offer { app, plan, reason }
        })
        .collect()
}

/// Catalog entries installable on this machine's platform. Package-manager lookups run once.
pub fn offered() -> Vec<Offer> {
    let p = platform();
    let (winget, brew, flatpak, apt) = match p {
        Platform::Windows => (on_path("winget"), false, false, false),
        Platform::Macos => (false, on_path("brew"), false, false),
        Platform::Linux => (false, false, on_path("flatpak"), on_path("apt-get")),
    };
    offered_with(p, &move |name: &str| match name {
        "winget" => winget,
        "brew" => brew,
        "flatpak" => flatpak,
        "apt-get" => apt,
        _ => false,
    })
}

/// Fast PATH lookup without spawning a process (winget on Windows is slow to resolve via `where`).
fn on_path(prog: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else { return false };
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(|s| s.trim_start_matches('.').to_ascii_lowercase())
            .collect()
    } else {
        Vec::new()
    };
    for dir in std::env::split_paths(&path) {
        if cfg!(windows) {
            if exts.iter().any(|e| dir.join(format!("{prog}.{e}")).is_file()) {
                return true;
            }
        }
        if dir.join(prog).is_file() {
            return true;
        }
    }
    false
}

/// Find an offer by key or by display name (ASCII case-insensitive).
pub fn find<'a>(offers: &'a [Offer], query: &str) -> Option<&'a Offer> {
    let q = query.trim();
    offers.iter().find(|o| o.app.key.eq_ignore_ascii_case(q) || o.app.name.eq_ignore_ascii_case(q))
}

/// Run a confirmed plan. Needs `--yes` on the CLI or a confirmed dialog in the TUI before this.
pub fn run(plan: &Plan) -> Result<String, String> {
    if bfs::dry() {
        return Ok(format!("dry run: would run {}", plan.display()));
    }
    util::log(format!("install via {}: {}", plan.manager, plan.display()));
    let Some((prog, args)) = plan.command.split_first() else { return Err("empty install command".into()) };
    // sudo needs the real terminal: inherited stdio so the password prompt is visible.
    if plan.needs_admin && !util::is_admin() {
        match std::process::Command::new(prog).args(args).status() {
            Ok(s) if s.success() => return Ok(format!("installed via {}", plan.manager)),
            Ok(s) => return Err(format!("{} failed ({s})", plan.manager)),
            Err(e) => return Err(format!("could not start {prog}: {e}")),
        }
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, out) = util::run_status(prog, &refs);
    let tail = out
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join(" / ");
    if code == 0 {
        Ok(if tail.is_empty() { format!("installed via {}", plan.manager) } else { format!("installed via {}: {}", plan.manager, tail) })
    } else {
        Err(format!("{} failed (exit {code}){}", plan.manager, if tail.is_empty() { String::new() } else { format!(": {tail}") }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn avail_all(m: &str) -> bool {
        matches!(m, "winget" | "brew" | "flatpak" | "apt-get")
    }

    fn none(_: &str) -> bool {
        false
    }

    #[test]
    fn catalog_parses_winutil_apps() {
        let c = catalog();
        assert!(c.len() > 200, "only {} apps parsed", c.len());
        let seven = c.iter().find(|a| a.key == "7zip").expect("7zip entry");
        assert_eq!(seven.winget.as_deref(), Some("7zip.7zip"));
        assert!(seven.foss);
        assert!(c.iter().all(|a| !a.key.starts_with('_') && !a.name.is_empty()));
    }

    #[test]
    fn every_cross_entry_exists_in_the_catalog() {
        let c = catalog();
        for x in CROSS {
            assert!(c.iter().any(|a| a.key == x.key), "cross key {} is not in the winutil catalog", x.key);
        }
    }

    #[test]
    fn plans_use_expected_commands_per_platform() {
        let c = catalog();
        let firefox = c.iter().find(|a| a.key == "firefox").unwrap();
        let w = plan_for(Platform::Windows, firefox, &avail_all).unwrap();
        assert_eq!(w.manager, "winget");
        assert!(w.command.contains(&"Mozilla.Firefox".to_string()));
        assert!(!w.needs_admin);

        let m = plan_for(Platform::Macos, firefox, &avail_all).unwrap();
        assert_eq!(m.command, vec!["brew", "install", "--cask", "firefox"]);

        let git = c.iter().find(|a| a.key == "git").unwrap();
        let m2 = plan_for(Platform::Macos, git, &avail_all).unwrap();
        assert_eq!(m2.command, vec!["brew", "install", "git"]);

        let l = plan_for(Platform::Linux, firefox, &avail_all).unwrap();
        assert_eq!(l.manager, "flatpak");
        assert!(l.command.contains(&"--user".to_string()));
        assert!(!l.needs_admin);

        let apt_only = plan_for(Platform::Linux, firefox, &|m| m == "apt-get").unwrap();
        assert_eq!(apt_only.manager, "apt");
        assert_eq!(apt_only.command, vec!["sudo", "apt-get", "install", "-y", "firefox"]);
        assert!(apt_only.needs_admin);
    }

    #[test]
    fn msstore_ids_use_the_store_source() {
        let c = catalog();
        let whatsapp = c.iter().find(|a| a.key == "whatsapp").unwrap();
        let p = plan_for(Platform::Windows, whatsapp, &avail_all).unwrap();
        let source = p.command.iter().position(|x| x == "--source").unwrap();
        assert_eq!(p.command[source + 1], "msstore");
        assert!(p.command.iter().any(|x| x == "9NKSQGP7F2NH"));
    }

    #[test]
    fn missing_managers_give_a_reason_and_no_plan() {
        let c = catalog();
        let firefox = c.iter().find(|a| a.key == "firefox").unwrap();
        assert!(plan_for(Platform::Windows, firefox, &none).unwrap_err().contains("winget not found"));
        assert!(plan_for(Platform::Macos, firefox, &none).unwrap_err().contains("brew not found"));
        assert!(plan_for(Platform::Linux, firefox, &none).unwrap_err().contains("flatpak"));
        let offers = offered_with(Platform::Macos, &none);
        assert!(!offers.is_empty());
        assert!(offers.iter().all(|o| o.plan.is_none() && !o.reason.is_empty()));
        let linux = offered_with(Platform::Linux, &avail_all);
        assert!(linux.iter().all(|o| o.app.flatpak.is_some() || o.app.apt.is_some()));
        let win = offered_with(Platform::Windows, &avail_all);
        assert!(win.len() > 200 && win.iter().all(|o| o.plan.is_some()));
    }

    #[test]
    fn find_matches_key_and_name() {
        let offers = offered_with(Platform::Windows, &avail_all);
        assert_eq!(find(&offers, "7ZIP").map(|o| o.app.key.as_str()), Some("7zip"));
        assert_eq!(find(&offers, "Firefox").map(|o| o.app.key.as_str()), Some("firefox"));
        assert!(find(&offers, "does-not-exist").is_none());
    }

    #[test]
    fn plan_display_quotes_spaces() {
        let p = Plan { manager: "x", command: vec!["a".into(), "b c".into()], needs_admin: false, note: String::new() };
        assert_eq!(p.display(), "a \"b c\"");
    }
}
