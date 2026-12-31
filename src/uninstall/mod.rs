//! Uninstaller: list installed software with real sizes, uninstall (quietly where safe),
//! then hunt down leftovers and quarantine them.
//!
//! Ideas credited to Bulk Crap Uninstaller (Apache-2.0, Marcin Szeniak) and Prune (MIT, jimman0I):
//! quiet-uninstall detection per installer type, per-program leftover scan with confidence levels,
//! quarantine instead of deletion.

mod demo;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
pub mod startup;
#[cfg(windows)]
mod windows;

use crate::util::{self, fs as bfs};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    Program,
    Msi,
    Store,
    App,
    Brew,
    Cask,
    Deb,
    Rpm,
    Pacman,
    Flatpak,
    Snap,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Program => "Win32",
            Kind::Msi => "MSI",
            Kind::Store => "Store",
            Kind::App => "App",
            Kind::Brew => "brew",
            Kind::Cask => "cask",
            Kind::Deb => "deb",
            Kind::Rpm => "rpm",
            Kind::Pacman => "pacman",
            Kind::Flatpak => "flatpak",
            Kind::Snap => "snap",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub kind: Kind,
    pub size: u64,
    /// true = measured on disk, false = what the installer claims (or unknown when 0)
    pub measured: bool,
    pub installed: String,
    pub location: Option<PathBuf>,
    pub uninstall_cmd: Option<String>,
    pub quiet_cmd: Option<String>,
    pub reg_key: Option<String>,
    /// System component / framework: listed but protected from removal
    pub protected: bool,
    pub running: bool,
}

impl Program {
    pub fn can_quiet(&self) -> bool {
        self.quiet_cmd.is_some()
    }
}

/// Everything installed, sorted by size (largest first).
pub fn list() -> Vec<Program> {
    if demo::on() {
        return demo::programs();
    }
    #[allow(unused_mut)]
    let mut v: Vec<Program> = Vec::new();
    #[cfg(windows)]
    v.extend(windows::list());
    #[cfg(target_os = "macos")]
    v.extend(macos::list());
    #[cfg(target_os = "linux")]
    v.extend(linux::list());
    mark_running(&mut v);
    v.sort_by(|a, b| b.size.cmp(&a.size).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Measure folders of programs whose size is unknown or only claimed. Parallel.
pub fn measure(programs: &mut [Program]) {
    use rayon::prelude::*;
    if demo::on() {
        return;
    }
    programs.par_iter_mut().for_each(|p| {
        if p.measured {
            return;
        }
        if let Some(loc) = p.location.as_ref().filter(|l| l.is_dir() && bfs::is_safe(l)) {
            let s = bfs::size_of(loc);
            if s > 0 {
                p.size = s;
                p.measured = true;
            }
        }
    });
}

fn mark_running(v: &mut [Program]) {
    if demo::on() {
        return;
    }
    let procs: Vec<String> = util::sys::processes().into_iter().map(|(n, _)| n).collect();
    for p in v.iter_mut() {
        let Some(loc) = p.location.as_ref() else { continue };
        let Ok(rd) = std::fs::read_dir(loc) else { continue };
        let exes: Vec<String> = rd
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if cfg!(windows) {
                    n.strip_suffix(".exe").map(String::from)
                } else {
                    Some(n)
                }
            })
            .collect();
        p.running = exes.iter().any(|e| e.len() > 2 && procs.iter().any(|r| r == e));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UninstallMode {
    /// Silent where a silent command is known, else the program's own wizard.
    Auto,
    /// Always show the vendor's wizard.
    Interactive,
}

/// How long Broom waits for an uninstaller. Silent runs get 5 minutes, wizard runs 15.
/// On timeout Broom stops waiting and never force-closes the uninstaller process.
pub const SILENT_TIMEOUT_SECS: u64 = 300;
pub const WIZARD_TIMEOUT_SECS: u64 = 900;
/// After the uninstaller exits, how long Broom waits for the entry to disappear
/// (many uninstallers relaunch themselves from %TEMP% and exit early).
pub const POST_CHECK_SECS: u64 = 60;

pub fn timeout_for(mode: &UninstallMode) -> Duration {
    Duration::from_secs(match mode {
        UninstallMode::Auto => SILENT_TIMEOUT_SECS,
        UninstallMode::Interactive => WIZARD_TIMEOUT_SECS,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum UninstallStatus {
    Removed,
    /// The uninstaller finished, but the program is still in the installed list.
    StillInstalled,
    /// The uninstaller did not finish in time. Broom left it running.
    TimedOut,
    Failed,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct UninstallReport {
    pub status: UninstallStatus,
    pub message: String,
    /// The silent attempt ended with the program still installed, so the vendor wizard is worth a try.
    pub wizard_available: bool,
}

impl UninstallReport {
    pub fn removed(msg: impl Into<String>) -> Self {
        UninstallReport { status: UninstallStatus::Removed, message: msg.into(), wizard_available: false }
    }
    pub fn still(msg: impl Into<String>) -> Self {
        UninstallReport { status: UninstallStatus::StillInstalled, message: msg.into(), wizard_available: false }
    }
    pub fn timed_out(msg: impl Into<String>) -> Self {
        UninstallReport { status: UninstallStatus::TimedOut, message: msg.into(), wizard_available: false }
    }
    pub fn failed(msg: impl Into<String>) -> Self {
        UninstallReport { status: UninstallStatus::Failed, message: msg.into(), wizard_available: false }
    }
    pub fn ok(&self) -> bool {
        self.status == UninstallStatus::Removed
    }
}

/// Offer the vendor wizard only after a silent attempt finished with the program still installed.
pub fn wizard_fallback(mode: &UninstallMode, p: &Program, status: UninstallStatus) -> bool {
    matches!(mode, UninstallMode::Auto)
        && status == UninstallStatus::StillInstalled
        && !p.protected
        && p.quiet_cmd.is_some()
        && p.uninstall_cmd.is_some()
}

/// Run the uninstaller. Waits until it finishes or the timeout is reached, then checks
/// whether the program is really gone. A running uninstaller is never killed.
pub fn uninstall(p: &Program, mode: UninstallMode) -> UninstallReport {
    if p.protected {
        return UninstallReport::failed("protected system component");
    }
    if bfs::dry() {
        return UninstallReport::removed("dry run");
    }
    util::log(format!("uninstall {} {} [{:?}] {:?}", p.name, p.version, p.kind, mode));
    #[allow(unused_mut)]
    let mut r: UninstallReport = {
        #[cfg(windows)]
        {
            windows::uninstall(p, mode)
        }
        #[cfg(target_os = "macos")]
        {
            macos::uninstall(p, mode)
        }
        #[cfg(target_os = "linux")]
        {
            linux::uninstall(p, mode)
        }
    };
    r.wizard_available = wizard_fallback(&mode, p, r.status);
    r
}

/// Wait for a child process, but only up to `timeout`. Returns Ok(None) on timeout without
/// touching the process (no kill: a half-killed uninstaller can break licenses and leave files).
pub fn wait_with_timeout(child: &mut std::process::Child, timeout: Duration) -> Result<Option<std::process::ExitStatus>, String> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return Ok(Some(s)),
            Ok(None) if start.elapsed() >= timeout => return Ok(None),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Poll the installed list until the program is gone or `secs` passed. Returns true when gone.
pub fn wait_gone(p: &Program, secs: u64) -> bool {
    let start = Instant::now();
    loop {
        if !still_installed(p) {
            return true;
        }
        if start.elapsed() >= Duration::from_secs(secs) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Run a command and capture stdout/stderr, but stop waiting after `timeout`.
/// Returns Ok((None, "")) on timeout and leaves the command running.
pub fn run_captured_timeout(program: &str, args: &[&str], timeout: Duration) -> Result<(Option<i32>, String), String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start {program}: {e}"))?;
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_t = std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_end(&mut b);
        }
        b
    });
    let err_t = std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_end(&mut b);
        }
        b
    });
    let code = match wait_with_timeout(&mut child, timeout)? {
        Some(st) => Some(st.code().unwrap_or(-1)),
        None => return Ok((None, String::new())),
    };
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();
    let mut s = String::from_utf8_lossy(&out).into_owned();
    s.push_str(&String::from_utf8_lossy(&err));
    Ok((code, s))
}

/// Is the program gone after uninstalling?
pub fn still_installed(p: &Program) -> bool {
    #[cfg(windows)]
    return windows::still_installed(p);
    #[cfg(not(windows))]
    return list().iter().any(|q| q.id == p.id);
}

// ---------------------------------------------------------------- leftovers

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum Confidence {
    High,
    Medium,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum LeftoverKind {
    Folder,
    File,
    RegKey,
    RegValue { name: String },
    Service,
    Task,
    LaunchItem,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Leftover {
    pub kind: LeftoverKind,
    pub path: String,
    pub size: u64,
    pub confidence: Confidence,
    pub reason: String,
}

/// Normalize a product/publisher name for matching: lower-case alphanumerics, no versions,
/// no bitness markers, no legal suffixes.
pub fn norm_name(input: &str) -> String {
    // drop "(x64 en-US)", "[beta]" ...
    let mut s = String::new();
    let mut depth = 0i32;
    for c in input.to_lowercase().chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    for junk in [
        " x64",
        " x86",
        " arm64",
        "64-bit",
        "32-bit",
        " inc.",
        " inc",
        " llc",
        " ltd.",
        " ltd",
        " gmbh",
        " corporation",
        " corp.",
        " corp",
        " co.",
        " s.a.",
        " ag",
    ] {
        if let Some(stripped) = s.strip_suffix(junk) {
            s = stripped.to_string();
        }
        s = s.replace(&format!("{junk} "), " ");
    }
    // drop version-like words ("2.3.1", "v24")
    let is_version = |w: &str| {
        let w = w.trim_start_matches('v');
        !w.is_empty() && w.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-')
    };
    s.split_whitespace().filter(|w| !is_version(w)).collect::<String>().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Leftovers of `p`, given the full list of still-installed programs (to avoid touching shared vendor folders).
pub fn scan_leftovers(p: &Program, all: &[Program]) -> Vec<Leftover> {
    let others: Vec<&Program> = all.iter().filter(|o| o.id != p.id).collect();
    #[allow(unused_mut)]
    let mut v: Vec<Leftover> = Vec::new();
    #[cfg(windows)]
    v.extend(windows::leftovers(p, &others));
    #[cfg(target_os = "macos")]
    v.extend(macos::leftovers(p, &others));
    #[cfg(target_os = "linux")]
    v.extend(linux::leftovers(p, &others));
    // de-duplicate and drop children of already-listed folders
    v.sort_by_key(|a| a.path.to_lowercase());
    let mut out: Vec<Leftover> = Vec::new();
    for l in v {
        let lp = l.path.to_lowercase();
        if out.iter().any(|o| {
            let op = o.path.to_lowercase();
            lp == op
                || (matches!(o.kind, LeftoverKind::Folder | LeftoverKind::RegKey) && lp.starts_with(&format!("{op}{}", sep_for(&o.kind))))
        }) {
            continue;
        }
        out.push(l);
    }
    out.sort_by(|a, b| a.confidence.cmp(&b.confidence).then(b.size.cmp(&a.size)));
    out
}

fn sep_for(k: &LeftoverKind) -> char {
    match k {
        LeftoverKind::RegKey => '\\',
        _ => std::path::MAIN_SEPARATOR,
    }
}

/// Remove leftovers: files and folders go to quarantine, registry is exported first,
/// services/tasks are stopped and deleted. Returns (removed, bytes, quarantine folder).
pub fn remove_leftovers(label: &str, items: &[Leftover]) -> (usize, u64, PathBuf) {
    let qdir = bfs::quarantine_dir(label);
    let mut n = 0;
    let mut bytes = 0;
    for l in items {
        let ok = match &l.kind {
            LeftoverKind::Folder | LeftoverKind::File => {
                bfs::quarantine(std::path::Path::new(&l.path), &qdir).map(|e| bytes += e.bytes).is_some()
            }
            #[cfg(windows)]
            LeftoverKind::RegKey => crate::util::reg::delete_key(&l.path).is_ok(),
            #[cfg(windows)]
            LeftoverKind::RegValue { name } => crate::util::reg::delete_value(&l.path, name).is_ok(),
            #[cfg(windows)]
            LeftoverKind::Service => windows::delete_service(&l.path),
            #[cfg(windows)]
            LeftoverKind::Task => bfs::dry() || util::run_status("schtasks.exe", &["/delete", "/f", "/tn", &l.path]).0 == 0,
            #[cfg(not(windows))]
            LeftoverKind::LaunchItem => {
                if !bfs::dry() {
                    let _ = util::run_status("launchctl", &["unload", &l.path]);
                }
                bfs::quarantine(std::path::Path::new(&l.path), &qdir).is_some()
            }
            #[allow(unreachable_patterns)]
            _ => false,
        };
        util::log(format!("leftover {:?} {} -> {}", l.kind, l.path, if ok { "removed" } else { "failed" }));
        if ok {
            n += 1;
        }
    }
    (n, bytes, qdir)
}

/// Common file-system leftover search: `roots` are scanned one level deep for folders matching the
/// program (or `publisher/program`).
pub(crate) fn folder_leftovers(p: &Program, others: &[&Program], roots: &[PathBuf], out: &mut Vec<Leftover>) {
    let name = norm_name(&p.name);
    let publisher = norm_name(&p.publisher);
    if name.len() < 3 {
        return;
    }
    let publisher_shared = publisher.is_empty() || others.iter().any(|o| norm_name(&o.publisher) == publisher);
    let other_names: Vec<String> = others.iter().map(|o| norm_name(&o.name)).collect();
    // A folder name matching another installed program exactly is never ours.
    let ours = |folder: &str| -> bool {
        let f = norm_name(folder);
        f.len() >= 3 && (f == name || (name.starts_with(&f) && f.len() * 10 >= name.len() * 7)) && !other_names.contains(&f)
    };
    for root in roots {
        let Ok(rd) = std::fs::read_dir(root) else { continue };
        for e in rd.flatten() {
            let path = e.path();
            let Ok(md) = std::fs::symlink_metadata(&path) else { continue };
            if bfs::is_link(&md) {
                continue;
            }
            let fname = e.file_name().to_string_lossy().to_string();
            if md.is_dir() && ours(&fname) {
                out.push(Leftover {
                    kind: LeftoverKind::Folder,
                    size: bfs::size_of(&path),
                    path: path.to_string_lossy().into(),
                    confidence: Confidence::High,
                    reason: "folder named after the program".into(),
                });
                continue;
            }
            if md.is_dir() && !publisher.is_empty() && norm_name(&fname) == publisher {
                // vendor folder: look for the product inside
                if let Ok(inner) = std::fs::read_dir(&path) {
                    for i in inner.flatten() {
                        if i.path().is_dir() && ours(&i.file_name().to_string_lossy()) {
                            out.push(Leftover {
                                kind: LeftoverKind::Folder,
                                size: bfs::size_of(&i.path()),
                                path: i.path().to_string_lossy().into(),
                                confidence: Confidence::High,
                                reason: "vendor\\product folder".into(),
                            });
                        }
                    }
                }
                if !publisher_shared && bfs::tree_is_empty(&path) {
                    out.push(Leftover {
                        kind: LeftoverKind::Folder,
                        size: 0,
                        path: path.to_string_lossy().into(),
                        confidence: Confidence::Medium,
                        reason: "empty vendor folder, no other product of this vendor".into(),
                    });
                }
            }
            if md.is_file() && fname.to_lowercase().ends_with(".lnk") && ours(fname.trim_end_matches(".lnk")) {
                out.push(Leftover {
                    kind: LeftoverKind::File,
                    size: md.len(),
                    path: path.to_string_lossy().into(),
                    confidence: Confidence::High,
                    reason: "shortcut named after the program".into(),
                });
            }
        }
    }
    if let Some(loc) = p.location.as_ref().filter(|l| l.exists() && bfs::is_safe(l)) {
        out.push(Leftover {
            kind: LeftoverKind::Folder,
            size: bfs::size_of(loc),
            path: loc.to_string_lossy().into(),
            confidence: Confidence::High,
            reason: "install folder still exists".into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(quiet: bool, uninstall: bool) -> Program {
        Program {
            id: "test".into(),
            name: "Test App".into(),
            version: "1.0".into(),
            publisher: "Test".into(),
            kind: Kind::Program,
            size: 0,
            measured: false,
            installed: String::new(),
            location: None,
            uninstall_cmd: uninstall.then(|| "uninstall.exe".to_string()),
            quiet_cmd: quiet.then(|| "uninstall.exe /S".to_string()),
            reg_key: None,
            protected: false,
            running: false,
        }
    }

    #[test]
    fn names() {
        assert_eq!(norm_name("Mozilla Firefox (x64 en-US)"), norm_name("Mozilla Firefox"));
        assert_eq!(norm_name("7-Zip 24.08 (x64)"), "7zip");
        assert_eq!(norm_name("Discord Inc."), "discord");
    }

    #[test]
    fn timeouts_and_wizard_fallback_rules() {
        assert!(timeout_for(&UninstallMode::Auto) < timeout_for(&UninstallMode::Interactive));
        assert_eq!(timeout_for(&UninstallMode::Auto).as_secs(), SILENT_TIMEOUT_SECS);
        let p = sample(true, true);
        assert!(wizard_fallback(&UninstallMode::Auto, &p, UninstallStatus::StillInstalled));
        // no silent command means Auto already used the wizard
        assert!(!wizard_fallback(&UninstallMode::Auto, &sample(false, true), UninstallStatus::StillInstalled));
        // no wizard registered -> nothing to offer
        assert!(!wizard_fallback(&UninstallMode::Auto, &sample(true, false), UninstallStatus::StillInstalled));
        // timeout: the old uninstaller may still run, do not start a second one
        assert!(!wizard_fallback(&UninstallMode::Auto, &p, UninstallStatus::TimedOut));
        assert!(!wizard_fallback(&UninstallMode::Interactive, &p, UninstallStatus::StillInstalled));
        let mut prot = sample(true, true);
        prot.protected = true;
        assert!(!wizard_fallback(&UninstallMode::Auto, &prot, UninstallStatus::StillInstalled));
        assert!(UninstallReport::removed("ok").ok());
        assert!(!UninstallReport::still("x").ok());
        assert!(!UninstallReport::timed_out("x").ok());
    }

    fn fast_cmd() -> (&'static str, &'static [&'static str]) {
        if cfg!(windows) {
            ("cmd.exe", &["/C", "exit", "0"])
        } else {
            ("sh", &["-c", "exit 0"])
        }
    }

    fn slow_cmd() -> (&'static str, &'static [&'static str]) {
        if cfg!(windows) {
            ("cmd.exe", &["/C", "ping", "-n", "2", "127.0.0.1"])
        } else {
            ("sh", &["-c", "sleep 0.6"])
        }
    }

    #[test]
    fn wait_with_timeout_returns_fast_exit_status() {
        let (prog, args) = fast_cmd();
        let mut child = std::process::Command::new(prog).args(args).spawn().expect("spawn fast child");
        let st = wait_with_timeout(&mut child, Duration::from_secs(5)).unwrap();
        assert_eq!(st.and_then(|s| s.code()), Some(0));
    }

    #[test]
    fn wait_with_timeout_leaves_slow_child_running() {
        let (prog, args) = slow_cmd();
        let mut child = std::process::Command::new(prog).args(args).spawn().expect("spawn slow child");
        let start = Instant::now();
        let st = wait_with_timeout(&mut child, Duration::from_millis(120)).unwrap();
        assert!(st.is_none(), "slow child must time out");
        assert!(start.elapsed() < Duration::from_millis(900), "timeout returned too late");
        // still running (not killed) right after the timeout
        assert!(child.try_wait().unwrap().is_none(), "timed-out child must not be killed");
        let _ = child.wait();
    }

    #[test]
    fn captured_timeout_reads_output_and_times_out() {
        let (prog, args) = fast_cmd();
        let (code, out) = run_captured_timeout(prog, args, Duration::from_secs(5)).unwrap();
        assert_eq!(code, Some(0));
        assert!(out.is_empty());
        let (prog, args) = slow_cmd();
        let start = Instant::now();
        let (code, _) = run_captured_timeout(prog, args, Duration::from_millis(120)).unwrap();
        assert!(code.is_none(), "slow command must time out");
        assert!(start.elapsed() < Duration::from_millis(900));
        std::thread::sleep(Duration::from_millis(700));
    }
}
