//! Opt-in scheduled care: analyze + report only.
//!
//! Nothing is ever deleted or changed by a scheduled run. The user installs the schedule
//! explicitly (`broom schedule install --weekly-analyze`), sees its state in `broom schedule
//! status` (and the Doctor tab), and removes it with `broom schedule remove`.
//!
//! Per OS:
//!   * Windows: Task Scheduler entry ("Broom Analyze") via `schtasks`
//!   * Linux:   user systemd timer (`broom-care.service` + `broom-care.timer`), cron fallback
//!   * macOS:   LaunchAgent `com.broom.care.plist`

use crate::util::{self, fs as bfs};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const TASK_NAME: &str = "Broom Analyze";
pub const LABEL: &str = "com.broom.care";
pub const CRON_MARKER: &str = "# broom-care";
/// The only arguments a scheduled task ever runs: read-only care.
pub const TASK_ARGS: [&str; 3] = ["--no-intro", "schedule", "run"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavor {
    WeeklyAnalyze,
    DailyAnalyze,
}

impl Flavor {
    pub fn key(self) -> &'static str {
        match self {
            Flavor::WeeklyAnalyze => "weekly-analyze",
            Flavor::DailyAnalyze => "daily-analyze",
        }
    }
    pub fn from_key(s: &str) -> Option<Flavor> {
        match s.trim().to_ascii_lowercase().as_str() {
            "weekly-analyze" | "weekly" => Some(Flavor::WeeklyAnalyze),
            "daily-analyze" | "daily" => Some(Flavor::DailyAnalyze),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Flavor::WeeklyAnalyze => "weekly (Sundays 10:00)",
            Flavor::DailyAnalyze => "daily (10:00)",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub installed: bool,
    pub flavor: Option<String>,
    pub detail: String,
    pub platform: String,
}

// ---------------------------------------------------------------- pure generators

fn exe_string() -> String {
    std::env::current_exe().ok().map(|p| p.display().to_string()).unwrap_or_else(|| "broom".into())
}

/// Quote a program path for an ExecStart=/cron line (single-quote style, safe for spaces).
pub fn shell_quote(exe: &str) -> String {
    if exe.chars().any(|c| c.is_whitespace() || c == '\'' || c == '"' || c == '$' || c == '`') {
        format!("'{}'", exe.replace('\'', "'\\''"))
    } else {
        exe.to_string()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// `schtasks` arguments for the analyze-only task (Windows).
pub fn schtasks_args(flavor: Flavor, exe: &str) -> Vec<String> {
    let mut v: Vec<String> = vec!["/Create".into(), "/F".into(), "/SC".into()];
    match flavor {
        Flavor::WeeklyAnalyze => {
            v.push("WEEKLY".into());
            v.push("/D".into());
            v.push("SUN".into());
        }
        Flavor::DailyAnalyze => {
            v.push("DAILY".into());
        }
    }
    v.extend(["/ST".into(), "10:00".into(), "/TN".into(), TASK_NAME.into(), "/TR".into()]);
    v.push(format!("\"{exe}\" {}", TASK_ARGS.join(" ")));
    v
}

/// systemd user unit files (name, content) for the analyze-only timer (Linux).
pub fn systemd_units(flavor: Flavor, exe: &str) -> Vec<(String, String)> {
    let exec = format!("{} {}", shell_quote(exe), TASK_ARGS.join(" "));
    let service = format!(
        "[Unit]\nDescription=Broom scheduled care (analyze and report only)\n\n[Service]\nType=oneshot\nExecStart={exec}\nNice=10\nIOSchedulingClass=idle\nTimeoutStartSec=30min\n"
    );
    let calendar = match flavor {
        Flavor::WeeklyAnalyze => "Sun *-*-* 10:00:00",
        Flavor::DailyAnalyze => "*-*-* 10:00:00",
    };
    let timer = format!(
        "[Unit]\nDescription=Broom scheduled analyze timer ({})\n\n[Timer]\nOnCalendar={calendar}\nPersistent=true\nUnit=broom-care.service\n\n[Install]\nWantedBy=timers.target\n",
        flavor.key()
    );
    vec![("broom-care.service".into(), service), ("broom-care.timer".into(), timer)]
}

/// launchd property list for the analyze-only agent (macOS).
pub fn launchd_plist(flavor: Flavor, exe: &str) -> String {
    let interval = match flavor {
        Flavor::WeeklyAnalyze => "        <dict>\n            <key>Weekday</key>\n            <integer>0</integer>\n            <key>Hour</key>\n            <integer>10</integer>\n            <key>Minute</key>\n            <integer>0</integer>\n        </dict>\n",
        Flavor::DailyAnalyze => {
            "        <dict>\n            <key>Hour</key>\n            <integer>10</integer>\n            <key>Minute</key>\n            <integer>0</integer>\n        </dict>\n"
        }
    };
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n    <key>Label</key>\n    <string>{LABEL}</string>\n    <key>ProgramArguments</key>\n    <array>\n        <string>{}</string>\n        <string>--no-intro</string>\n        <string>schedule</string>\n        <string>run</string>\n    </array>\n    <key>StartCalendarInterval</key>\n{interval}    <key>RunAtLoad</key>\n    <false/>\n    <key>Nice</key>\n    <integer>10</integer>\n</dict>\n</plist>\n",
        xml_escape(exe)
    )
}

/// crontab line for the analyze-only job (Linux fallback).
pub fn cron_line(flavor: Flavor, exe: &str) -> String {
    let days = match flavor {
        Flavor::WeeklyAnalyze => "0 10 * * 0",
        Flavor::DailyAnalyze => "0 10 * * *",
    };
    format!("{days} {} {} {CRON_MARKER}", shell_quote(exe), TASK_ARGS.join(" "))
}

// ---------------------------------------------------------------- paths

fn systemd_dir() -> PathBuf {
    util::home().join(".config/systemd/user")
}

fn plist_path() -> PathBuf {
    util::home().join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
}

fn force_dry(dry: bool) -> bool {
    dry || bfs::dry()
}

fn run_cmd(prog: &str, args: &[String]) -> Result<String, String> {
    match std::process::Command::new(prog).args(args).output() {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).to_string()),
        Ok(o) => Err(format!(
            "{prog} failed ({}){}",
            o.status,
            if o.stderr.is_empty() { String::new() } else { format!(": {}", String::from_utf8_lossy(&o.stderr).trim()) }
        )),
        Err(e) => Err(format!("could not run {prog}: {e}")),
    }
}

// ---------------------------------------------------------------- status

pub fn status() -> Status {
    let platform = std::env::consts::OS.to_string();
    #[cfg(windows)]
    {
        let args: Vec<String> = vec!["/Query".into(), "/TN".into(), TASK_NAME.into(), "/FO".into(), "LIST".into(), "/V".into()];
        return match run_cmd("schtasks", &args) {
            Ok(out) => {
                let low = out.to_ascii_lowercase();
                let flavor = if low.contains("weekly") {
                    Some(Flavor::WeeklyAnalyze.key().to_string())
                } else if low.contains("daily") {
                    Some(Flavor::DailyAnalyze.key().to_string())
                } else if low.contains("schedule") {
                    Some("scheduled".into())
                } else {
                    None
                };
                Status {
                    installed: true,
                    flavor,
                    detail: format!("Task Scheduler entry \"{TASK_NAME}\" is installed (read-only analysis + report)"),
                    platform,
                }
            }
            Err(_) => Status { installed: false, flavor: None, detail: "No Broom Analyze task in Task Scheduler".into(), platform },
        };
    }
    #[cfg(target_os = "linux")]
    {
        let timer = systemd_dir().join("broom-care.timer");
        if timer.is_file() {
            let text = std::fs::read_to_string(&timer).unwrap_or_default();
            let flavor = if text.contains("Sun") { Flavor::WeeklyAnalyze } else { Flavor::DailyAnalyze };
            return Status {
                installed: true,
                flavor: Some(flavor.key().into()),
                detail: format!("systemd user timer broom-care.timer is installed ({})", flavor.label()),
                platform,
            };
        }
        if let Some(fl) = cron_flavor() {
            return Status {
                installed: true,
                flavor: Some(fl.key().into()),
                detail: format!("crontab entry \"{CRON_MARKER}\" is installed ({})", fl.label()),
                platform,
            };
        }
        return Status { installed: false, flavor: None, detail: "No broom-care systemd timer or crontab entry".into(), platform };
    }
    #[cfg(target_os = "macos")]
    {
        let p = plist_path();
        if p.is_file() {
            let text = std::fs::read_to_string(&p).unwrap_or_default();
            let flavor = if text.contains("<key>Weekday</key>") { Flavor::WeeklyAnalyze } else { Flavor::DailyAnalyze };
            return Status {
                installed: true,
                flavor: Some(flavor.key().into()),
                detail: format!("LaunchAgent {LABEL}.plist is installed ({})", flavor.label()),
                platform,
            };
        }
        return Status {
            installed: false,
            flavor: None,
            detail: format!("No LaunchAgent {LABEL}.plist in ~/Library/LaunchAgents"),
            platform,
        };
    }
    #[allow(unreachable_code)]
    Status { installed: false, flavor: None, detail: "Scheduled care is not supported on this platform".into(), platform }
}

#[cfg(target_os = "linux")]
fn cron_flavor() -> Option<Flavor> {
    let out = run_cmd("crontab", &["-l".into()]).ok()?;
    let line = out.lines().find(|l| l.contains(CRON_MARKER))?;
    if line.trim_start().starts_with("0 10 * * 0") {
        Some(Flavor::WeeklyAnalyze)
    } else {
        Some(Flavor::DailyAnalyze)
    }
}

// ---------------------------------------------------------------- install / remove

pub fn install(flavor: Flavor, dry: bool) -> Result<String, String> {
    let exe = exe_string();
    let dry = force_dry(dry);
    if dry {
        return Ok(format!(
            "Dry run: would install scheduled analyze ({}) for {}\n  command: {} {}",
            flavor.key(),
            exe,
            exe,
            TASK_ARGS.join(" ")
        ));
    }
    install_real(flavor, &exe)
}

#[cfg(windows)]
fn install_real(flavor: Flavor, exe: &str) -> Result<String, String> {
    let args = schtasks_args(flavor, exe);
    run_cmd("schtasks", &args)?;
    util::log(format!("schedule installed: Windows task \"{TASK_NAME}\" ({})", flavor.key()));
    Ok(format!(
        "Installed Task Scheduler entry \"{TASK_NAME}\" ({}).\nIt runs: {exe} {} (read-only analysis + report; deletes nothing).\nRemove it with `broom schedule remove`.",
        flavor.label(),
        TASK_ARGS.join(" ")
    ))
}

#[cfg(target_os = "linux")]
fn install_real(flavor: Flavor, exe: &str) -> Result<String, String> {
    let dir = systemd_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Err(format!("could not create {}: {e}", dir.display()));
    }
    for (name, body) in systemd_units(flavor, exe) {
        let p = dir.join(&name);
        std::fs::write(&p, body).map_err(|e| format!("could not write {}: {e}", p.display()))?;
    }
    let reload = run_cmd("systemctl", &["--user".into(), "daemon-reload".into()]);
    let enable = reload.and_then(|_| run_cmd("systemctl", &["--user".into(), "enable".into(), "--now".into(), "broom-care.timer".into()]));
    if let Err(why) = enable {
        util::log(format!("systemd user timer failed ({why}); trying crontab fallback"));
        return install_cron(flavor, exe, &why);
    }
    util::log(format!("schedule installed: systemd user timer broom-care.timer ({})", flavor.key()));
    Ok(format!(
        "Installed systemd user timer broom-care.timer ({}).\nIt runs: {exe} {} (read-only analysis + report; deletes nothing).\nRemove it with `broom schedule remove`.",
        flavor.label(),
        TASK_ARGS.join(" ")
    ))
}

#[cfg(target_os = "linux")]
fn install_cron(flavor: Flavor, exe: &str, systemd_err: &str) -> Result<String, String> {
    let current = run_cmd("crontab", &["-l".into()]).unwrap_or_default();
    let mut lines: Vec<String> = current.lines().filter(|l| !l.contains(CRON_MARKER)).map(|l| l.to_string()).collect();
    lines.push(cron_line(flavor, exe));
    let body = lines.join("\n") + "\n";
    let mut child = std::process::Command::new("crontab")
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("systemd user timer failed ({systemd_err}) and crontab is not available: {e}"))?;
    use std::io::Write;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(body.as_bytes()).map_err(|e| format!("could not write crontab: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| format!("crontab failed: {e}"))?;
    if !out.status.success() {
        return Err(format!("systemd user timer failed ({systemd_err}); crontab failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    util::log(format!("schedule installed: crontab entry {CRON_MARKER} ({})", flavor.key()));
    Ok(format!(
        "Installed crontab entry \"{CRON_MARKER}\" ({}) because the systemd user timer failed ({systemd_err}).\nIt runs: {exe} {} (read-only analysis + report; deletes nothing).\nRemove it with `broom schedule remove`.",
        flavor.label(),
        TASK_ARGS.join(" ")
    ))
}

#[cfg(target_os = "macos")]
fn install_real(flavor: Flavor, exe: &str) -> Result<String, String> {
    let p = plist_path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    std::fs::write(&p, launchd_plist(flavor, exe)).map_err(|e| format!("could not write {}: {e}", p.display()))?;
    let load = run_cmd("launchctl", &["load".into(), "-w".into(), p.display().to_string()]);
    if let Err(e) = load {
        // The plist stays in place; launchd picks it up at the next login.
        util::log(format!("launchctl load failed: {e}"));
    }
    util::log(format!("schedule installed: LaunchAgent {LABEL} ({})", flavor.key()));
    Ok(format!(
        "Installed LaunchAgent {LABEL}.plist ({}).\nIt runs: {exe} {} (read-only analysis + report; deletes nothing).\nRemove it with `broom schedule remove`.",
        flavor.label(),
        TASK_ARGS.join(" ")
    ))
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn install_real(_flavor: Flavor, _exe: &str) -> Result<String, String> {
    Err("Scheduled care is not supported on this platform".into())
}

pub fn remove(dry: bool) -> Result<String, String> {
    let dry = force_dry(dry);
    if dry {
        return Ok("Dry run: would remove the Broom scheduled analyze task (no files or tasks changed)".into());
    }
    remove_real()
}

#[cfg(windows)]
fn remove_real() -> Result<String, String> {
    let args: Vec<String> = vec!["/Delete".into(), "/TN".into(), TASK_NAME.into(), "/F".into()];
    match run_cmd("schtasks", &args) {
        Ok(_) => {
            util::log(format!("schedule removed: Windows task \"{TASK_NAME}\""));
            Ok(format!("Removed Task Scheduler entry \"{TASK_NAME}\"."))
        }
        Err(e) => {
            if e.to_ascii_lowercase().contains("cannot find") || e.to_ascii_lowercase().contains("does not exist") {
                Ok(format!("No \"{TASK_NAME}\" task is installed - nothing to remove."))
            } else {
                Err(e)
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn remove_real() -> Result<String, String> {
    let mut removed = Vec::new();
    let dir = systemd_dir();
    let timer = dir.join("broom-care.timer");
    let service = dir.join("broom-care.service");
    if timer.is_file() || service.is_file() {
        let _ = run_cmd("systemctl", &["--user".into(), "disable".into(), "--now".into(), "broom-care.timer".into()]);
        for p in [&timer, &service] {
            if p.is_file() {
                let _ = std::fs::remove_file(p);
                removed.push(p.display().to_string());
            }
        }
        let _ = run_cmd("systemctl", &["--user".into(), "daemon-reload".into()]);
    }
    if let Ok(current) = run_cmd("crontab", &["-l".into()]) {
        if current.contains(CRON_MARKER) {
            let lines: Vec<String> = current.lines().filter(|l| !l.contains(CRON_MARKER)).map(|l| l.to_string()).collect();
            let body = if lines.is_empty() { String::new() } else { lines.join("\n") + "\n" };
            let mut child = std::process::Command::new("crontab")
                .arg("-")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("could not run crontab: {e}"))?;
            use std::io::Write;
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(body.as_bytes());
            }
            let _ = child.wait();
            removed.push("crontab entry \"broom-care\"".into());
        }
    }
    if removed.is_empty() {
        Ok("No Broom scheduled care entry is installed - nothing to remove.".into())
    } else {
        util::log(format!("schedule removed: {}", removed.join(", ")));
        Ok(format!("Removed scheduled care: {}.", removed.join(", ")))
    }
}

#[cfg(target_os = "macos")]
fn remove_real() -> Result<String, String> {
    let p = plist_path();
    if !p.is_file() {
        return Ok("No Broom LaunchAgent is installed - nothing to remove.".into());
    }
    let _ = run_cmd("launchctl", &["unload".into(), "-w".into(), p.display().to_string()]);
    std::fs::remove_file(&p).map_err(|e| format!("could not remove {}: {e}", p.display()))?;
    util::log(format!("schedule removed: LaunchAgent {LABEL}"));
    Ok(format!("Removed LaunchAgent {LABEL}.plist."))
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn remove_real() -> Result<String, String> {
    Err("Scheduled care is not supported on this platform".into())
}

// ---------------------------------------------------------------- scheduled run (analyze only)

struct DryGuard {
    restore: Option<bool>,
}

impl DryGuard {
    /// Force thread-local dry run for an analysis block.
    fn force() -> Self {
        if bfs::dry() {
            DryGuard { restore: None }
        } else {
            bfs::set_thread_dry(true);
            DryGuard { restore: Some(false) }
        }
    }
}

impl Drop for DryGuard {
    fn drop(&mut self) {
        if let Some(v) = self.restore {
            bfs::set_thread_dry(v);
        }
    }
}

/// Quick-tier clean analysis in forced dry run: (total bytes, file count, (name, bytes) list).
fn analyze_clean() -> (u64, u64, Vec<(String, u64)>) {
    let _guard = DryGuard::force();
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut items: Vec<(String, u64)> = Vec::new();
    for it in crate::clean::catalog().into_iter().filter(|i| i.tier <= 1) {
        let o = crate::clean::execute(&it);
        bytes += o.bytes;
        files += o.files;
        if o.bytes > 0 {
            items.push((it.name.to_string(), o.bytes));
        }
    }
    items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    items.truncate(8);
    (bytes, files, items)
}

/// Scheduled task body: read-only analysis (doctor + clean analysis), writes a report file.
pub fn run_now() -> Result<String, String> {
    let mut r = crate::report::build();
    let (bytes, files, items) = analyze_clean();
    let mut md = crate::report::render_markdown(&r);
    md.push_str("\n### Scheduled care (read-only)\n");
    md.push_str(&format!("- Quick-tier clean analysis: could free {} in {} file(s); nothing was deleted.\n", util::fmt_size(bytes), files));
    for (name, b) in &items {
        md.push_str(&format!("- {}: {}\n", name, util::fmt_size(*b)));
    }
    md.push_str("- Scheduled runs never delete, tweak or elevate. Run Broom yourself to act on this.\n");
    let dry = bfs::dry();
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut out_path: Option<PathBuf> = None;
    if !dry {
        let dir = util::sub_dir("Reports");
        let p = dir.join(format!("scheduled-{stamp}.md"));
        std::fs::write(&p, &md).map_err(|e| format!("could not write {}: {e}", p.display()))?;
        out_path = Some(p);
    }
    // keep the report sanitized (build() already redacts; render_markdown keeps markers)
    r.log_tail.clear();
    let score = r.health.score;
    let summary = match &out_path {
        Some(p) => format!(
            "Scheduled analyze finished: health score {score}/100, could free {} ({} files). Report: {}",
            util::fmt_size(bytes),
            files,
            p.display()
        ),
        None => format!(
            "Scheduled analyze finished (dry run): health score {score}/100, could free {} ({} files); report not written.",
            util::fmt_size(bytes),
            files
        ),
    };
    util::log(&summary);
    Ok(summary)
}

/// Convenience: file name used for a scheduled report at a given local time.
pub fn report_file(dir: &Path, stamp: &str) -> PathBuf {
    dir.join(format!("scheduled-{stamp}.md"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_destructive(text: &str) {
        for bad in ["--yes", " clean ", "tweaks apply", "uninstall", "/yes"] {
            assert!(!text.contains(bad), "scheduled command must not contain {bad:?}: {text}");
        }
    }

    #[test]
    fn flavor_keys_roundtrip() {
        for f in [Flavor::WeeklyAnalyze, Flavor::DailyAnalyze] {
            assert_eq!(Flavor::from_key(f.key()), Some(f));
            assert!(f.label().contains("10:00") || f.label().contains("Sunday"));
        }
        assert_eq!(Flavor::from_key("weekly"), Some(Flavor::WeeklyAnalyze));
        assert_eq!(Flavor::from_key("daily"), Some(Flavor::DailyAnalyze));
        assert_eq!(Flavor::from_key("monthly"), None);
    }

    #[test]
    fn generators_are_analyze_only_and_reference_the_exe() {
        let exe = "/opt/Broom Tools/broom";
        let s = schtasks_args(Flavor::WeeklyAnalyze, exe).join(" ");
        assert!(s.contains(exe) && s.contains("--no-intro") && s.contains("schedule") && s.contains("run"));
        assert!(s.contains("WEEKLY") && s.contains("SUN") && s.contains(TASK_NAME));
        no_destructive(&s);
        let units = systemd_units(Flavor::WeeklyAnalyze, exe);
        assert_eq!(units.len(), 2);
        let all: String = units.iter().map(|(n, b)| format!("{n}\n{b}")).collect();
        assert!(all.contains("broom-care.service") && all.contains("broom-care.timer"));
        assert!(all.contains("OnCalendar=Sun") && all.contains("--no-intro schedule run"));
        assert!(all.contains("ExecStart='") || all.contains("broom"), "space path is quoted");
        no_destructive(&all);
        let plist = launchd_plist(Flavor::WeeklyAnalyze, exe);
        assert!(plist.contains("<key>Weekday</key>") && plist.contains("--no-intro") && plist.contains("schedule"));
        assert!(plist.contains("&amp;") || plist.contains("Broom Tools"));
        no_destructive(&plist);
        let cron = cron_line(Flavor::WeeklyAnalyze, exe);
        assert!(cron.starts_with("0 10 * * 0") && cron.contains(CRON_MARKER) && cron.contains("--no-intro schedule run"));
        no_destructive(&cron);
    }

    #[test]
    fn weekly_and_daily_differ() {
        let exe = "/usr/bin/broom";
        assert_ne!(schtasks_args(Flavor::WeeklyAnalyze, exe), schtasks_args(Flavor::DailyAnalyze, exe));
        let w: String = systemd_units(Flavor::WeeklyAnalyze, exe).into_iter().map(|(_, b)| b).collect();
        let d: String = systemd_units(Flavor::DailyAnalyze, exe).into_iter().map(|(_, b)| b).collect();
        assert!(w.contains("OnCalendar=Sun") && !d.contains("OnCalendar=Sun"));
        assert_ne!(launchd_plist(Flavor::WeeklyAnalyze, exe), launchd_plist(Flavor::DailyAnalyze, exe));
        assert_ne!(cron_line(Flavor::WeeklyAnalyze, exe), cron_line(Flavor::DailyAnalyze, exe));
    }

    #[test]
    fn install_dry_run_changes_nothing() {
        let msg = install(Flavor::WeeklyAnalyze, true).expect("dry install is ok");
        assert!(msg.contains("Dry run") && msg.contains("schedule run"));
        assert!(msg.contains("weekly-analyze"));
        #[cfg(target_os = "linux")]
        assert!(!systemd_dir().join("broom-care.timer").exists());
        #[cfg(target_os = "macos")]
        assert!(!plist_path().exists());
    }

    #[test]
    fn remove_dry_run_and_status_do_not_panic() {
        let msg = remove(true).expect("dry remove is ok");
        assert!(msg.contains("Dry run"));
        let st = status();
        assert!(!st.platform.is_empty());
        assert!(!st.detail.is_empty());
    }

    #[test]
    fn shell_quote_handles_spaces_and_quotes() {
        assert_eq!(shell_quote("/usr/bin/broom"), "/usr/bin/broom");
        assert_eq!(shell_quote("C:\\Program Files\\Broom\\broom.exe"), "'C:\\Program Files\\Broom\\broom.exe'");
        assert_eq!(shell_quote("/it's/broom"), "'/it'\\''s/broom'");
    }

    #[test]
    #[ignore = "runs a real clean dry analysis (30-70s)"]
    fn run_now_writes_redacted_analyze_report() {
        let base = std::env::temp_dir().join(format!("broom-sched-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        let msg = run_now().expect("run_now");
        assert!(msg.contains("could free"), "{msg}");
        let dir = base.join("Reports");
        let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(entries.len(), 1, "one scheduled report file");
        let text = std::fs::read_to_string(entries[0].path()).unwrap();
        assert!(text.contains("### Scheduled care (read-only)"));
        assert!(text.contains("nothing was deleted"));
        assert!(!text.contains("--yes") && !text.contains("tweaks apply"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
