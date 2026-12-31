//! Update radar: list outdated apps from winget, Homebrew, flatpak and apt, with an exact
//! update command per entry. Read-only listing; an update only runs after confirmation.

use crate::install::{Plan, Platform};
use crate::util;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outdated {
    pub name: String,
    /// Package id (winget id, brew name, flatpak application id, apt package)
    pub id: String,
    pub manager: &'static str,
    pub installed: String,
    pub available: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Radar {
    pub source: String,
    pub items: Vec<Outdated>,
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------- parsers

/// Parse `winget upgrade` table output. Finds the dashed separator, slices the columns and
/// takes name, id, installed and available version. Summary lines stop the loop.
pub fn parse_winget_upgrade(out: &str) -> Vec<Outdated> {
    let lines: Vec<&str> = out.lines().collect();
    let Some(si) = lines.iter().position(|l| {
        let t = l.trim();
        !t.is_empty() && t.chars().all(|c| c == '-' || c == ' ') && t.matches("---").count() >= 2
    }) else {
        return Vec::new();
    };
    if si == 0 {
        return Vec::new();
    }
    // winget prints one continuous dashed line; the column starts come from the header line
    // above it (Name, Id, Version, Available, Source in that order on every locale).
    let Some(hi) = lines[..si].iter().rposition(|l| !l.trim().is_empty()) else { return Vec::new() };
    let mut cols: Vec<usize> = Vec::new();
    let mut in_token = false;
    for (idx, ch) in lines[hi].char_indices() {
        if ch.is_whitespace() {
            in_token = false;
        } else if !in_token {
            cols.push(idx);
            in_token = true;
        }
    }
    if cols.len() < 4 {
        return Vec::new();
    }
    let slice = |line: &str, k: usize| -> String {
        let start = cols[k];
        let end = cols.get(k + 1).copied().unwrap_or(line.len());
        line.get(start..line.len().min(end)).unwrap_or("").trim().to_string()
    };
    let mut v = Vec::new();
    for line in &lines[si + 1..] {
        if line.trim().is_empty() {
            break;
        }
        let name = slice(line, 0);
        let id = slice(line, 1);
        let installed = slice(line, 2);
        let available = slice(line, 3);
        if id.is_empty() || id.split_whitespace().count() != 1 {
            break; // summary line ("N upgrades available.") or padding
        }
        if name.eq_ignore_ascii_case("Name") {
            continue;
        }
        v.push(Outdated { name, id, manager: "winget", installed, available });
    }
    v
}

/// Parse `brew outdated --json=v2` (formulae and casks).
pub fn parse_brew_outdated(json: &str) -> Vec<Outdated> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    for kind in ["formulae", "casks"] {
        let Some(arr) = v.get(kind).and_then(|x| x.as_array()) else { continue };
        for p in arr {
            let name = p.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let current = p.get("current_version").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if name.is_empty() || current.is_empty() {
                continue;
            }
            let installed = p
                .get("installed_versions")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "))
                .unwrap_or_default();
            out.push(Outdated {
                name,
                id: p.get("full_name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                manager: "brew",
                installed,
                available: current,
            });
        }
    }
    out.retain(|o| !o.name.is_empty());
    for o in &mut out {
        if o.id.is_empty() {
            o.id = o.name.clone();
        }
    }
    out
}

/// Parse `flatpak remote-ls --updates --columns=application,name,version` (tab or space separated).
pub fn parse_flatpak_updates(out: &str) -> Vec<Outdated> {
    let mut v = Vec::new();
    for line in out.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with("Application") || line.starts_with("ID") {
            continue;
        }
        let parts: Vec<&str> = if line.contains('\t') {
            line.split('\t').map(str::trim).filter(|s| !s.is_empty()).collect()
        } else {
            line.split_whitespace().collect()
        };
        if parts.len() < 2 {
            continue;
        }
        let id = parts[0].to_string();
        let version = parts.last().copied().unwrap_or("").to_string();
        let name = if parts.len() >= 3 { parts[1..parts.len() - 1].join(" ") } else { id.clone() };
        v.push(Outdated { name, id, manager: "flatpak", installed: String::new(), available: version });
    }
    v
}

/// Parse `apt list --upgradable` lines like
/// `firefox/jammy-updates 121.0 amd64 [upgradable from: 120.0]`.
pub fn parse_apt_upgradable(out: &str) -> Vec<Outdated> {
    let mut v = Vec::new();
    for line in out.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("Listing") || !line.contains('/') {
            continue;
        }
        let mut it = line.split_whitespace();
        let Some(first) = it.next() else { continue };
        let Some(available) = it.next() else { continue };
        let Some(pkg) = first.split('/').next().filter(|s| !s.is_empty()) else { continue };
        let installed =
            line.split("[upgradable from:").nth(1).and_then(|s| s.split(']').next()).map(|s| s.trim().to_string()).unwrap_or_default();
        v.push(Outdated { name: pkg.to_string(), id: pkg.to_string(), manager: "apt", installed, available: available.to_string() });
    }
    v
}

// ---------------------------------------------------------------- live scan

pub fn scan() -> Radar {
    #[cfg(windows)]
    {
        if !util::has_cmd("winget") {
            return Radar { source: "winget".into(), notes: vec!["winget not found (App Installer)".into()], ..Default::default() };
        }
        let (code, out) = util::run_status("winget", &["upgrade", "--include-unknown", "--disable-interactivity"]);
        let items = parse_winget_upgrade(&out);
        let mut notes = Vec::new();
        if items.is_empty() && code != 0 {
            notes.push(format!("winget upgrade ended with exit {code}"));
        }
        Radar { source: "winget upgrade".into(), items, notes }
    }
    #[cfg(target_os = "macos")]
    {
        if !util::has_cmd("brew") {
            return Radar { source: "Homebrew".into(), notes: vec!["brew not found (https://brew.sh)".into()], ..Default::default() };
        }
        let (code, out) = util::run_status("brew", &["outdated", "--json=v2"]);
        let items = parse_brew_outdated(&out);
        let mut notes = Vec::new();
        if items.is_empty() && code != 0 {
            notes.push(format!("brew outdated ended with exit {code}"));
        }
        Radar { source: "brew outdated".into(), items, notes }
    }
    #[cfg(target_os = "linux")]
    {
        let mut items = Vec::new();
        let mut notes = Vec::new();
        let mut sources = Vec::new();
        if util::has_cmd("flatpak") {
            let (_, out) = util::run_status("flatpak", &["remote-ls", "--updates", "--columns=application,name,version"]);
            items.extend(parse_flatpak_updates(&out));
            sources.push("flatpak");
        }
        if util::has_cmd("apt") {
            let (_, out) = util::run_status("apt", &["list", "--upgradable"]);
            items.extend(parse_apt_upgradable(&out));
            sources.push("apt");
        }
        if sources.is_empty() {
            notes.push("no supported package manager found (flatpak, apt)".into());
        }
        items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Radar { source: if sources.is_empty() { "package managers".into() } else { sources.join(", ") }, items, notes }
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        Radar { source: "unsupported OS".into(), notes: vec!["no update source on this OS".into()], items: vec![] }
    }
}

/// Exact update command for one entry on `platform`.
pub fn plan_for(o: &Outdated, platform: Platform, avail: &dyn Fn(&str) -> bool) -> Result<Plan, String> {
    match (platform, o.manager) {
        (Platform::Windows, "winget") => {
            if !avail("winget") {
                return Err("winget not found (install App Installer from the Microsoft Store)".into());
            }
            Ok(Plan {
                manager: "winget",
                command: vec![
                    "winget".into(),
                    "upgrade".into(),
                    "--id".into(),
                    o.id.clone(),
                    "--exact".into(),
                    "--accept-package-agreements".into(),
                    "--accept-source-agreements".into(),
                ],
                needs_admin: false,
                note: "winget updates this app. If it needs admin rights, Windows shows its own UAC prompt.".into(),
            })
        }
        (Platform::Macos, "brew") => {
            if !avail("brew") {
                return Err("brew not found (https://brew.sh)".into());
            }
            Ok(Plan {
                manager: "brew",
                command: vec!["brew".into(), "upgrade".into(), o.id.clone()],
                needs_admin: false,
                note: "Homebrew updates without administrator rights.".into(),
            })
        }
        (Platform::Linux, "flatpak") => {
            if !avail("flatpak") {
                return Err("flatpak not found".into());
            }
            Ok(Plan {
                manager: "flatpak",
                command: vec!["flatpak".into(), "update".into(), "--noninteractive".into(), "--assumeyes".into(), o.id.clone()],
                needs_admin: false,
                note: "Updates the Flatpak app. A system-wide installation may ask for admin rights through flatpak itself.".into(),
            })
        }
        (Platform::Linux, "apt") => {
            if !avail("apt-get") {
                return Err("apt-get not found".into());
            }
            Ok(Plan {
                manager: "apt",
                command: vec!["sudo".into(), "apt-get".into(), "install".into(), "--only-upgrade".into(), "-y".into(), o.id.clone()],
                needs_admin: true,
                note: "apt needs administrator rights. Broom runs sudo visibly in the terminal.".into(),
            })
        }
        _ => Err(format!("{} is not available on this platform", o.manager)),
    }
}

pub fn find<'a>(radar: &'a Radar, q: &str) -> Option<&'a Outdated> {
    let q = q.trim();
    radar.items.iter().find(|o| o.id.eq_ignore_ascii_case(q) || o.name.eq_ignore_ascii_case(q))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_table_is_parsed_and_summary_stops_it() {
        let out = "\
Name                              Id                        Version      Available    Source
------------------------------------------------------------------------------------------------
Mozilla Firefox                   Mozilla.Firefox           120.0        121.0        winget
7-Zip 24.09 (x64)                 7zip.7zip                 24.09        24.10        winget

2 upgrades available.
";
        let v = parse_winget_upgrade(out);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "Mozilla Firefox");
        assert_eq!(v[0].id, "Mozilla.Firefox");
        assert_eq!(v[0].installed, "120.0");
        assert_eq!(v[0].available, "121.0");
        assert_eq!(v[1].id, "7zip.7zip");
        assert!(v.iter().all(|o| o.manager == "winget"));
        assert!(parse_winget_upgrade("no table here").is_empty());
        assert!(parse_winget_upgrade("garbage\n---\nmore").is_empty());
    }

    #[test]
    fn brew_json_handles_formulae_and_casks() {
        let json = r#"{
          "formulae": [{"name":"git","installed_versions":["2.42.0"],"current_version":"2.43.0"}],
          "casks": [{"name":"firefox","full_name":"firefox","installed_versions":["120.0"],"current_version":"121.0"}]
        }"#;
        let v = parse_brew_outdated(json);
        assert_eq!(v.len(), 2);
        let ff = v.iter().find(|o| o.name == "firefox").unwrap();
        assert_eq!(ff.id, "firefox");
        assert_eq!(ff.installed, "120.0");
        assert_eq!(ff.available, "121.0");
        let git = v.iter().find(|o| o.name == "git").unwrap();
        assert_eq!(git.id, "git");
        assert!(parse_brew_outdated("not json").is_empty());
    }

    #[test]
    fn flatpak_and_apt_outputs_are_parsed() {
        let fp = "org.mozilla.firefox\tFirefox\t121.0\ncom.valvesoftware.Steam\tSteam\t1.0.5\n";
        let v = parse_flatpak_updates(fp);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, "org.mozilla.firefox");
        assert_eq!(v[0].name, "Firefox");
        assert_eq!(v[0].available, "121.0");
        assert!(parse_flatpak_updates("").is_empty());

        let apt = "Listing...\nfirefox/jammy-updates 121.0+build1 amd64 [upgradable from: 120.0+build1]\nvim/jammy 2:8.2 amd64 [upgradable from: 2:8.1]\n";
        let v = parse_apt_upgradable(apt);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].id, "firefox");
        assert_eq!(v[0].available, "121.0+build1");
        assert_eq!(v[0].installed, "120.0+build1");
        assert_eq!(v[1].installed, "2:8.1");
        assert!(parse_apt_upgradable("").is_empty());
    }

    #[test]
    fn update_plans_are_exact_and_platform_specific() {
        let all = |n: &str| matches!(n, "winget" | "brew" | "flatpak" | "apt-get");
        let w = Outdated {
            name: "Firefox".into(),
            id: "Mozilla.Firefox".into(),
            manager: "winget",
            installed: "1".into(),
            available: "2".into(),
        };
        let p = plan_for(&w, Platform::Windows, &all).unwrap();
        assert_eq!(p.manager, "winget");
        assert!(p.command.contains(&"Mozilla.Firefox".to_string()));
        assert!(p.command.contains(&"upgrade".to_string()));
        assert!(!p.needs_admin);

        let a = Outdated { name: "curl".into(), id: "curl".into(), manager: "apt", installed: "1".into(), available: "2".into() };
        let p = plan_for(&a, Platform::Linux, &all).unwrap();
        assert!(p.needs_admin);
        assert_eq!(p.command, vec!["sudo", "apt-get", "install", "--only-upgrade", "-y", "curl"]);
        assert!(plan_for(&a, Platform::Windows, &all).is_err());
        assert!(plan_for(&w, Platform::Windows, &|_| false).unwrap_err().contains("winget not found"));
    }

    #[test]
    fn find_matches_id_or_name() {
        let r = Radar {
            source: "test".into(),
            items: vec![Outdated {
                name: "Firefox".into(),
                id: "Mozilla.Firefox".into(),
                manager: "winget",
                installed: "1".into(),
                available: "2".into(),
            }],
            notes: vec![],
        };
        assert!(find(&r, "mozilla.firefox").is_some());
        assert!(find(&r, "Firefox").is_some());
        assert!(find(&r, "nope").is_none());
    }
}
