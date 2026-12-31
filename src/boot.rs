//! Boot time analysis: how long the last boots took and what starts with the system.
//!
//! Windows reads the Diagnostics-Performance boot events (event 100), Linux reads
//! `systemd-analyze time` and `systemd-analyze blame`, macOS reports the last boot time
//! (macOS does not record past boot durations). Read-only.

use crate::uninstall::startup::{self, StartupItem};
use crate::util;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct BootSample {
    pub when: String,
    pub seconds: f64,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SlowItem {
    pub unit: String,
    pub seconds: f64,
}

/// One autostart entry as shown with the boot report, including a category and a hint.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StartupSummary {
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
    pub broken: bool,
    /// "registry", "startup folder", "launchd", "xdg autostart" or "systemd user"
    pub source: String,
    /// "script", "chat", "game launcher", "cloud sync", "media", "browser", "updater", "security" or "other"
    pub category: String,
    pub advice: Option<String>,
}

/// One concrete optimization idea for faster boots.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Suggestion {
    /// "high", "medium" or "info"
    pub severity: String,
    /// "boot", "startup", "script" or "service"
    pub area: String,
    pub title: String,
    pub detail: String,
    pub action: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct BootReport {
    pub source: String,
    /// Newest first.
    pub samples: Vec<BootSample>,
    pub average_secs: Option<f64>,
    pub last_secs: Option<f64>,
    pub slowest: Vec<SlowItem>,
    pub startup_enabled: usize,
    pub startup_total: usize,
    /// Every autostart entry with category and advice.
    pub startup: Vec<StartupSummary>,
    /// What to disable or inspect to boot faster, highest severity first.
    pub suggestions: Vec<Suggestion>,
    pub notes: Vec<String>,
}

impl BootReport {
    fn finish(mut self) -> Self {
        if !self.samples.is_empty() {
            let sum: f64 = self.samples.iter().map(|s| s.seconds).sum();
            self.average_secs = Some(sum / self.samples.len() as f64);
            self.last_secs = Some(self.samples[0].seconds);
        }
        self
    }
}

/// Parse a systemd duration: `1min 2.345s`, `345ms`, `3.210s`, `1h 2min 3s`.
pub fn parse_duration(s: &str) -> Option<f64> {
    let mut total = 0.0;
    let mut any = false;
    for tok in s.split_whitespace() {
        let (num, unit) = tok.split_at(tok.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(tok.len()));
        let Ok(v) = num.trim().parse::<f64>() else { continue };
        let mult = match unit.trim() {
            "ms" => 0.001,
            "s" | "sec" | "seconds" => 1.0,
            "min" | "m" => 60.0,
            "h" => 3600.0,
            _ => continue,
        };
        total += v * mult;
        any = true;
    }
    any.then_some(total)
}

/// Parse `systemd-analyze time` output. Returns total seconds and the phase breakdown.
pub fn parse_systemd_analyze(out: &str) -> Option<BootSample> {
    let line = out.lines().find(|l| l.trim_start().starts_with("Startup finished in"))?;
    let total_part = line.rsplit('=').next()?;
    let total = parse_duration(total_part.trim())?;
    let mut phases = Vec::new();
    for seg in line.split('=').next().unwrap_or("").split('+') {
        let seg = seg.trim().trim_start_matches("Startup finished in").trim();
        if let Some(open) = seg.find('(') {
            if let Some(close) = seg.find(')') {
                if let Some(t) = parse_duration(seg[..open].trim()) {
                    phases.push(format!("{} {:.1}s", seg[open + 1..close].trim(), t));
                }
            }
        }
    }
    Some(BootSample { when: String::new(), seconds: total, detail: phases.join(" · ") })
}

/// Parse `systemd-analyze blame --no-pager` lines: `12.345s NetworkManager-wait-online.service`.
pub fn parse_systemd_blame(out: &str, limit: usize) -> Vec<SlowItem> {
    let mut v: Vec<SlowItem> = Vec::new();
    for line in out.lines() {
        let mut it = line.split_whitespace();
        let (Some(t), Some(unit)) = (it.next(), it.next()) else { continue };
        let Some(seconds) = parse_duration(t) else { continue };
        v.push(SlowItem { unit: unit.to_string(), seconds });
    }
    v.sort_by(|a, b| b.seconds.partial_cmp(&a.seconds).unwrap_or(std::cmp::Ordering::Equal));
    v.truncate(limit);
    v
}

/// Parse the JSON produced by the Windows boot-event query (one object or an array).
pub fn parse_windows_boot_json(out: &str) -> Vec<BootSample> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) else { return Vec::new() };
    let arr = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => return Vec::new(),
    };
    let get = |o: &serde_json::Value, k: &str| o.get(k).and_then(|x| x.as_u64());
    let mut v: Vec<BootSample> = arr
        .iter()
        .filter_map(|o| {
            let ms = get(o, "BootMs").or_else(|| get(o, "bootMs"))?;
            let when = o.get("Time").or_else(|| o.get("time")).and_then(|x| x.as_str()).unwrap_or("").to_string();
            let main = get(o, "MainPathMs").or_else(|| get(o, "mainPathMs"));
            let post = get(o, "PostBootMs").or_else(|| get(o, "postBootMs"));
            let mut detail = Vec::new();
            if let Some(m) = main {
                detail.push(format!("main path {:.1}s", m as f64 / 1000.0));
            }
            if let Some(p) = post {
                detail.push(format!("after boot {:.1}s", p as f64 / 1000.0));
            }
            Some(BootSample { when, seconds: ms as f64 / 1000.0, detail: detail.join(" · ") })
        })
        .collect();
    v.sort_by(|a, b| b.when.cmp(&a.when));
    v
}

/// Parse `sysctl -n kern.boottime`: `{ sec = 1767225600, usec = 123 } ...`.
pub fn parse_boottime_secs(out: &str) -> Option<i64> {
    let sec = out.split("sec =").nth(1)?;
    let digits: String = sec.chars().skip_while(|c| c.is_whitespace()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

// ---------------------------------------------------------------- startup advice

fn source_label(s: &startup::Source) -> &'static str {
    match s {
        startup::Source::Registry { .. } => "registry",
        startup::Source::Folder { .. } => "startup folder",
        startup::Source::Launchd { .. } => "launchd",
        startup::Source::Desktop { .. } => "xdg autostart",
        startup::Source::Systemd { .. } => "systemd user",
    }
}

fn looks_like_script(low: &str) -> bool {
    const NEEDLES: [&str; 16] = [
        "powershell",
        "pwsh",
        "wscript",
        "cscript",
        "cmd.exe",
        "cmd /c",
        ".bat",
        ".cmd",
        ".vbs",
        ".ps1",
        ".psm1",
        "bash -c",
        "/sh -c",
        "osascript",
        "python.exe",
        "node.exe",
    ];
    NEEDLES.iter().any(|n| low.contains(n))
}

/// Classify an autostart entry so the report can give the right advice.
pub fn startup_category(name: &str, command: &str) -> &'static str {
    let low = format!("{name} {command}").to_lowercase();
    if looks_like_script(&low) {
        return "script";
    }
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if has(&["discord", "slack", "teams", "telegram", "whatsapp", "skype", "signal", "element", "zoom", "viber", "messenger"]) {
        "chat"
    } else if has(&[
        "steam",
        "epic games",
        "epicgameslauncher",
        "ea app",
        "eadesktop",
        "origin",
        "gog galaxy",
        "galaxyclient",
        "battle.net",
        "battlenet",
        "ubisoft",
        "uplay",
        "riot client",
        "riotclient",
        "xbox",
    ]) {
        "game launcher"
    } else if has(&[
        "onedrive",
        "dropbox",
        "google drive",
        "googledrivefs",
        "icloud",
        "megasync",
        "nextcloud",
        "owncloud",
        "box sync",
        "pcloud",
        "syncthing",
        "resilio",
    ]) {
        "cloud sync"
    } else if has(&["spotify", "itunes", "applemusic", "tidal", "deezer"]) {
        "media"
    } else if has(&["chrome", "msedge", "microsoft edge", "firefox", "brave", "opera", "vivaldi", "arc.exe"]) {
        "browser"
    } else if has(&["defender", "security", "antivirus", "eset", "kaspersky", "bitdefender", "1password", "bitwarden", "keepass"]) {
        "security"
    } else if has(&[
        "adobe",
        "creative cloud",
        "acrobat",
        "update",
        "updater",
        "realtek",
        "nvidia",
        "intel",
        "armoury",
        "myasus",
        "logi",
        "razer",
        "corsair",
        "steelseries",
        "mcafee",
        "norton",
        "lenovo",
        "dell ",
        "hp ",
        "office",
    ]) {
        "updater"
    } else {
        "other"
    }
}

fn category_advice(category: &str) -> Option<&'static str> {
    match category {
        "script" => Some("A logon script runs at every start and can wait on the network or other programs. Read it, then disable it or move it to Task Scheduler / a systemd timer with a delay."),
        "chat" => Some("Chat apps start hidden and keep RAM and network busy. Disable autostart and open the app when you need it."),
        "game launcher" => Some("Launchers are only needed when you play. Disable autostart."),
        "cloud sync" => Some("Sync can start when you open the app. Disabling autostart shortens logon and avoids disk and network load during boot."),
        "media" => Some("Media apps do not need to start with the system. Disable autostart."),
        "browser" => Some("A browser at logon slows the desktop ready time. Disable autostart and open it yourself."),
        "updater" => Some("Vendor helper or updater. Usually safe to disable or set to manual; keep security updates on."),
        "security" => Some("Security software: keep it enabled unless you use another tool for the same job."),
        _ => None,
    }
}

/// Shorten a command for display in one line.
pub fn short_command(command: &str, max: usize) -> String {
    let c = command.trim();
    if c.chars().count() <= max {
        c.to_string()
    } else {
        format!("{}...", c.chars().take(max.saturating_sub(3)).collect::<String>())
    }
}

/// Build the display form of the autostart list. Pure.
pub fn summarize_startup(items: &[StartupItem]) -> Vec<StartupSummary> {
    items
        .iter()
        .map(|s| {
            let category = startup_category(&s.name, &s.command).to_string();
            StartupSummary {
                name: s.name.clone(),
                command: short_command(&s.command, 160),
                location: s.location.clone(),
                enabled: s.enabled,
                broken: s.broken,
                source: source_label(&s.source).to_string(),
                advice: category_advice(&category).map(str::to_string),
                category,
            }
        })
        .collect()
}

fn severity_rank(s: &str) -> u8 {
    match s {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

fn unit_suggestion(item: &SlowItem) -> Option<Suggestion> {
    let u = item.unit.to_lowercase();
    let secs = item.seconds;
    let is = |parts: &[&str]| parts.iter().any(|p| u.contains(p));
    if is(&["networkmanager-wait-online"]) {
        return Some(Suggestion {
            severity: "medium".into(),
            area: "service".into(),
            title: format!("{} waited {secs:.1}s for a network connection", item.unit),
            detail:
                "The unit holds up boot until an address is ready. On a PC that does not need the network before login this is wasted time."
                    .into(),
            action: "If you do not need the network before login: sudo systemctl disable NetworkManager-wait-online.service".into(),
        });
    }
    if is(&["snapd"]) {
        return Some(Suggestion {
            severity: "medium".into(),
            area: "service".into(),
            title: format!("snapd took {secs:.1}s during boot"),
            detail: "Snap daemon start and snap auto-refresh tasks run early in boot.".into(),
            action: "Review snaps with `snap list` and remove unused ones. Do not mask snapd if you use snaps.".into(),
        });
    }
    if is(&["cups"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Printing service took {secs:.1}s"),
            detail: "CUPS starts even when no printer is used.".into(),
            action: "If you do not print: sudo systemctl disable --now cups.service cups-browsed.service".into(),
        });
    }
    if is(&["bluetooth"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Bluetooth service took {secs:.1}s"),
            detail: "Bluetooth starts at boot even on desktops without a Bluetooth adapter in use.".into(),
            action: "If you do not use Bluetooth at login: sudo systemctl disable bluetooth.service".into(),
        });
    }
    if is(&["modemmanager"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("ModemManager took {secs:.1}s"),
            detail: "ModemManager is only needed for mobile broadband modems.".into(),
            action: "If you have no mobile modem: sudo systemctl disable ModemManager.service".into(),
        });
    }
    if is(&["apt-daily", "unattended-upgrades", "dpkg-db-backup", "plocate-updatedb", "man-db"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Background maintenance took {secs:.1}s: {}", item.unit),
            detail: "Package lists, backups or the file index refresh during boot.".into(),
            action: "Move the timer later instead of disabling security updates: sudo systemctl edit --full --force the timer and add RandomizedDelaySec or OnCalendar settings.".into(),
        });
    }
    if is(&["docker", "containerd", "podman"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Container runtime took {secs:.1}s: {}", item.unit),
            detail: "Container services start containers at boot even when you do not work with them every day.".into(),
            action: "If you do not need them at login: sudo systemctl disable docker.service containerd.service".into(),
        });
    }
    if is(&["postgresql", "mysql", "mariadb", "mongod", "redis"]) {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Database server took {secs:.1}s: {}", item.unit),
            detail: "Database services start at boot and keep resources reserved.".into(),
            action: "If you only use it for development: sudo systemctl disable the unit and start it on demand.".into(),
        });
    }
    if secs >= 5.0 {
        return Some(Suggestion {
            severity: "info".into(),
            area: "service".into(),
            title: format!("Slow boot unit: {} ({secs:.1}s)", item.unit),
            detail: "This unit delays the boot by more than five seconds.".into(),
            action: format!("Inspect it with `systemctl status {}`; if you do not need it at login, disable it.", item.unit),
        });
    }
    None
}

/// Derive optimization ideas from boot samples, slow units and autostart entries. Pure.
pub fn suggestions(samples: &[BootSample], slowest: &[SlowItem], startup: &[StartupSummary]) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    let enabled: Vec<&StartupSummary> = startup.iter().filter(|s| s.enabled).collect();

    for s in &enabled {
        if s.broken {
            out.push(Suggestion {
                severity: "high".into(),
                area: "startup".into(),
                title: format!("Startup entry points to a missing file: {}", s.name),
                detail: format!("{} · {}", s.location, short_command(&s.command, 100)),
                action: "Delete or disable this entry in Applications -> Startup.".into(),
            });
        }
        match s.category.as_str() {
            "script" => out.push(Suggestion {
                severity: "medium".into(),
                area: "script".into(),
                title: format!("Logon script starts with the system: {}", s.name),
                detail: format!("{} · {}", category_advice("script").unwrap_or(""), short_command(&s.command, 100)),
                action: "Read the script first. If it is not required before login, disable it in Applications -> Startup or run it delayed from Task Scheduler / a systemd timer.".into(),
            }),
            "chat" | "game launcher" | "cloud sync" | "media" | "browser" => out.push(Suggestion {
                severity: "medium".into(),
                area: "startup".into(),
                title: format!("Optional autostart: {} ({})", s.name, s.category),
                detail: format!("{} · {}", category_advice(&s.category).unwrap_or(""), s.location),
                action: "Disable it in Applications -> Startup if you do not need it directly after login.".into(),
            }),
            "updater" => out.push(Suggestion {
                severity: "info".into(),
                area: "startup".into(),
                title: format!("Vendor helper at logon: {}", s.name),
                detail: format!("{} · {}", category_advice("updater").unwrap_or(""), s.location),
                action: "Keep security updates on; other helpers can be disabled in Applications -> Startup.".into(),
            }),
            _ => {}
        }
    }

    if enabled.len() >= 15 {
        out.push(Suggestion {
            severity: "high".into(),
            area: "startup".into(),
            title: format!("{} programs start automatically", enabled.len()),
            detail: "Every autostart entry adds logon time, RAM and background work. A lean desktop needs only a few essential entries."
                .into(),
            action: "Open Applications -> Startup and disable everything you do not need right after login.".into(),
        });
    } else if enabled.len() >= 8 {
        out.push(Suggestion {
            severity: "medium".into(),
            area: "startup".into(),
            title: format!("{} programs start automatically", enabled.len()),
            detail: "Each enabled entry competes for disk and CPU during logon.".into(),
            action: "Open Applications -> Startup and keep only what you need every day.".into(),
        });
    }

    if let (Some(last), Some(avg)) =
        (samples.first(), samples.get(1).map(|_| samples.iter().map(|s| s.seconds).sum::<f64>() / samples.len() as f64))
    {
        if samples.len() >= 2 && last.seconds >= avg + 2.0 {
            out.push(Suggestion {
                severity: "medium".into(),
                area: "boot".into(),
                title: format!("Last boot was {:.1}s slower than the average", last.seconds - avg),
                detail: format!("Last {:.1}s against an average of {:.1}s over {} boots.", last.seconds, avg, samples.len()),
                action: "Check what changed: new startup entries, Windows updates, a driver install or a full update queue.".into(),
            });
        }
        let oldest = samples.last().unwrap();
        if samples.len() >= 2 && last.seconds >= oldest.seconds + 2.0 {
            out.push(Suggestion {
                severity: "medium".into(),
                area: "boot".into(),
                title: format!("Boot time is rising: +{:.1}s since the oldest sample", last.seconds - oldest.seconds),
                detail: format!("Oldest {:.1}s ({}), newest {:.1}s ({}).", oldest.seconds, oldest.when, last.seconds, last.when),
                action: "Compare the autostart list below and check scheduled tasks, driver updates and full update queues.".into(),
            });
        }
    }
    if let Some(last) = samples.first() {
        if last.seconds > 30.0 {
            out.push(Suggestion {
                severity: "medium".into(),
                area: "boot".into(),
                title: format!("Last boot took {:.1}s", last.seconds),
                detail: "Boots above 30 seconds usually come from autostart apps, logon scripts, slow services or waiting on the network."
                    .into(),
                action: "Start with the startup suggestions below. On Windows also check Fast Startup and storage health (Doctor).".into(),
            });
        }
    }

    for item in slowest {
        if let Some(s) = unit_suggestion(item) {
            out.push(s);
        }
    }

    out.sort_by(|a, b| severity_rank(&a.severity).cmp(&severity_rank(&b.severity)).then(a.area.cmp(&b.area)).then(a.title.cmp(&b.title)));
    out
}

pub fn analyze() -> BootReport {
    let startup_items = startup::list();
    let startup_total = startup_items.len();
    let startup_enabled = startup_items.iter().filter(|s| s.enabled).count();
    let summaries = summarize_startup(&startup_items);
    let base = BootReport { startup_enabled, startup_total, startup: summaries, ..Default::default() };
    #[cfg(windows)]
    let r = windows_report(base);
    #[cfg(target_os = "linux")]
    let r = linux_report(base);
    #[cfg(target_os = "macos")]
    let r = macos_report(base);
    let mut r = r.finish();
    r.suggestions = suggestions(&r.samples, &r.slowest, &r.startup);
    r
}

#[cfg(windows)]
fn windows_report(mut r: BootReport) -> BootReport {
    r.source = "Windows boot events (Diagnostics-Performance)".into();
    let script = r#"$ErrorActionPreference='SilentlyContinue';
$a=@(Get-WinEvent -FilterHashtable @{LogName='Microsoft-Windows-Diagnostics-Performance/Operational';Id=100} -MaxEvents 8 | ForEach-Object {
  try { $x=[xml]$_.ToXml(); $d=@{}; foreach($i in $x.Event.EventData.Data){ $d[$i.Name]=$i.'#text' }
    [pscustomobject]@{ Time=$_.TimeCreated.ToString('yyyy-MM-dd HH:mm'); BootMs=[int64]$d['BootTime']; MainPathMs=[int64]$d['MainPathBootTime']; PostBootMs=[int64]$d['BootPostBootTime'] }
  } catch {}
});
[Console]::Out.Write((ConvertTo-Json -Compress -Depth 3 -InputObject @($a)))"#;
    match util::ps(script) {
        Ok(out) => {
            r.samples = parse_windows_boot_json(&out);
            if r.samples.is_empty() {
                r.notes.push("No boot events found. Windows records them after a few restarts when boot tracing is on.".into());
            }
        }
        Err(e) => r.notes.push(format!("Could not read boot events: {e}")),
    }
    r
}

#[cfg(target_os = "linux")]
fn linux_report(mut r: BootReport) -> BootReport {
    r.source = "systemd-analyze".into();
    let when = util::run("uptime", &["-s"]).unwrap_or_default().trim().to_string();
    if let Ok(out) = util::run("systemd-analyze", &["time"]) {
        if let Some(mut s) = parse_systemd_analyze(&out) {
            s.when = when;
            r.samples.push(s);
        } else {
            r.notes.push("systemd-analyze returned no boot timings".into());
        }
    } else {
        r.notes.push("systemd-analyze not found (system not using systemd?)".into());
    }
    if let Ok(out) = util::run("systemd-analyze", &["blame", "--no-pager"]) {
        r.slowest = parse_systemd_blame(&out, 8);
    }
    r
}

#[cfg(target_os = "macos")]
fn macos_report(mut r: BootReport) -> BootReport {
    r.source = "macOS boot time".into();
    match util::run("sysctl", &["-n", "kern.boottime"]) {
        Ok(out) => match parse_boottime_secs(&out) {
            Some(sec) => {
                let when = chrono::DateTime::from_timestamp(sec, 0).map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
                r.notes.push(format!("Last boot: {when}. macOS does not record past boot durations."));
            }
            None => r.notes.push("Could not read kern.boottime".into()),
        },
        Err(e) => r.notes.push(format!("Could not read boot time: {e}")),
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemd_time_and_blame_are_parsed() {
        let out = "Startup finished in 5.123s (firmware) + 2.000s (loader) + 4.567s (kernel) + 12.345s (userspace) = 24.035s\n";
        let s = parse_systemd_analyze(out).unwrap();
        assert!((s.seconds - 24.035).abs() < 0.001);
        assert!(s.detail.contains("firmware 5.1s"));
        assert!(s.detail.contains("userspace 12.3s"));
        assert!(parse_systemd_analyze("Startup finished in 1min 2.500s = 1min 2.500s").unwrap().seconds > 62.4);
        assert!(parse_systemd_analyze("nothing").is_none());

        let blame = "12.345s NetworkManager-wait-online.service\n1.5s snapd.service\n300ms app.service\nnot a line\n";
        let v = parse_systemd_blame(blame, 2);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].unit, "NetworkManager-wait-online.service");
        assert!((v[0].seconds - 12.345).abs() < 0.001);
        assert_eq!(v[1].unit, "snapd.service");
    }

    fn summary(name: &str, command: &str, enabled: bool, broken: bool, category: &str) -> StartupSummary {
        StartupSummary {
            name: name.into(),
            command: command.into(),
            location: "Run".into(),
            enabled,
            broken,
            source: "registry".into(),
            category: category.into(),
            advice: category_advice(category).map(str::to_string),
        }
    }

    #[test]
    fn startup_entries_are_categorized() {
        assert_eq!(startup_category("Updater", r"cmd.exe /c C:\\tools\\sync.bat"), "script");
        assert_eq!(startup_category("Windows PowerShell", "powershell.exe -File logon.ps1"), "script");
        assert_eq!(startup_category("Discord", "C:\\Discord\\Update.exe --processStart Discord.exe"), "chat");
        assert_eq!(startup_category("Steam", "C:\\Steam\\steam.exe -silent"), "game launcher");
        assert_eq!(startup_category("OneDrive", "C:\\OneDrive\\OneDrive.exe /background"), "cloud sync");
        assert_eq!(startup_category("Spotify", "spotify.exe --autostart"), "media");
        assert_eq!(startup_category("Google Chrome", "chrome.exe --no-startup-window"), "browser");
        assert_eq!(startup_category("Realtek Audio", "rtkngui.exe"), "updater");
        assert_eq!(startup_category("Bitwarden", "bitwarden.exe"), "security");
        assert_eq!(startup_category("BackupTool", "backup.exe"), "other");
        assert!(looks_like_script("osascript -e 'tell application'"));
        assert!(!looks_like_script("firefox.exe"));
        assert_eq!(short_command("abcdefghij", 7), "abcd...");
    }

    #[test]
    fn suggestions_point_at_startup_scripts_and_optional_apps() {
        let startup = vec![
            summary("Broken helper", r"C:\\gone\\helper.exe", true, true, "other"),
            summary("Nightly script", r"powershell.exe -File C:\\scripts\\login.ps1", true, false, "script"),
            summary("Discord", "Discord.exe --startup", true, false, "chat"),
            summary("Steam", "steam.exe -silent", false, false, "game launcher"),
            summary("Bitwarden", "bitwarden.exe", true, false, "security"),
        ];
        let s = suggestions(&[], &[], &startup);
        assert!(s.iter().any(|x| x.severity == "high" && x.title.contains("missing file: Broken helper")));
        assert!(s.iter().any(|x| x.area == "script" && x.title.contains("Nightly script")));
        assert!(s.iter().any(|x| x.area == "startup" && x.title.contains("Discord") && x.severity == "medium"));
        assert!(s.iter().all(|x| !x.title.contains("Steam")), "disabled entries are not suggested");
        assert!(s.iter().all(|x| !x.title.contains("Bitwarden")), "security software is not flagged for disabling");
        assert_eq!(s[0].severity, "high", "highest severity first");
        // summarize_startup carries category and advice
        let items = vec![StartupItem {
            name: "Logon script".into(),
            command: "bash -c 'echo hi'".into(),
            location: "~/.config/autostart".into(),
            enabled: true,
            broken: false,
            source: startup::Source::Desktop { path: std::path::PathBuf::from("x.desktop") },
        }];
        let sum = summarize_startup(&items);
        assert_eq!(sum[0].category, "script");
        assert_eq!(sum[0].source, "xdg autostart");
        assert!(sum[0].advice.as_deref().unwrap().contains("logon script"));
    }

    #[test]
    fn suggestions_cover_many_entries_trends_and_slow_units() {
        let many: Vec<StartupSummary> = (0..9).map(|i| summary(&format!("Tool {i}"), "tool.exe", true, false, "other")).collect();
        let s = suggestions(&[], &[], &many);
        assert!(s.iter().any(|x| x.title.contains("9 programs start automatically")));
        let huge: Vec<StartupSummary> = (0..16).map(|i| summary(&format!("Tool {i}"), "tool.exe", true, false, "other")).collect();
        assert!(suggestions(&[], &[], &huge).iter().any(|x| x.severity == "high" && x.title.contains("16 programs")));

        let samples = vec![
            BootSample { when: "2026-12-31 09:00".into(), seconds: 22.0, detail: String::new() },
            BootSample { when: "2026-12-30 09:00".into(), seconds: 12.0, detail: String::new() },
            BootSample { when: "2026-12-29 09:00".into(), seconds: 11.0, detail: String::new() },
        ];
        let slow = vec![
            SlowItem { unit: "NetworkManager-wait-online.service".into(), seconds: 9.5 },
            SlowItem { unit: "cups.service".into(), seconds: 1.2 },
            SlowItem { unit: "custom.service".into(), seconds: 7.0 },
            SlowItem { unit: "tiny.service".into(), seconds: 0.2 },
        ];
        let s = suggestions(&samples, &slow, &[]);
        assert!(s.iter().any(|x| x.title.contains("slower than the average")));
        assert!(s.iter().any(|x| x.title.contains("Boot time is rising")));
        assert!(!s.iter().any(|x| x.title.contains("took 22")), "under 30 s needs no extra threshold hint");
        assert!(s.iter().any(|x| x.title.contains("NetworkManager") && x.action.contains("systemctl disable")));
        assert!(s.iter().any(|x| x.title.contains("Printing service") && x.action.contains("cups")));
        assert!(s.iter().any(|x| x.title.contains("custom.service")));
        assert!(s.iter().all(|x| !x.title.contains("tiny")));
        let very_slow = vec![BootSample { when: "t".into(), seconds: 41.0, detail: String::new() }];
        assert!(suggestions(&very_slow, &[], &[]).iter().any(|x| x.title.contains("Last boot took 41.0s")));
    }

    #[test]
    fn duration_units_and_windows_json_work() {
        assert_eq!(parse_duration("300ms"), Some(0.3));
        assert_eq!(parse_duration("1min 2s"), Some(62.0));
        assert_eq!(parse_duration("garbage"), None);
        let json = r#"[
          {"Time":"2026-12-30 08:00","BootMs":15200,"MainPathMs":9000,"PostBootMs":6200},
          {"Time":"2026-12-31 09:00","BootMs":12000,"MainPathMs":7000,"PostBootMs":5000}
        ]"#;
        let v = parse_windows_boot_json(json);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].when, "2026-12-31 09:00", "newest first");
        assert!((v[0].seconds - 12.0).abs() < 0.001);
        assert!(v[0].detail.contains("main path 7.0s"));
        let single = r#"{"Time":"2026-12-31 09:00","BootMs":9000}"#;
        assert_eq!(parse_windows_boot_json(single).len(), 1);
        assert!(parse_windows_boot_json("nope").is_empty());
        assert_eq!(parse_boottime_secs("{ sec = 1767225600, usec = 0 } Wed Dec 31"), Some(1_767_225_600));
        assert_eq!(parse_boottime_secs("garbage"), None);
    }
}
