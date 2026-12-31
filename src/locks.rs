//! File lock finder: "which process keeps this file open?"
//!
//! Windows uses the Restart Manager API (the same list Task Manager shows), Linux and macOS
//! use `lsof` with a `fuser` fallback. Read-only: Broom never closes the process it finds.

use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LockHolder {
    pub pid: Option<u32>,
    pub name: String,
    /// App or service name reported by the OS (may be empty).
    pub app: String,
    /// "process", "service" or "user"
    pub kind: &'static str,
}

/// Processes that keep `path` open right now.
pub fn who_locks(path: &Path) -> Vec<LockHolder> {
    let p = path.to_path_buf();
    #[cfg(windows)]
    {
        windows_locks(&p)
    }
    #[cfg(not(windows))]
    {
        unix_locks(&p)
    }
}

/// Human hint for a failed delete/uninstall, or None when nothing holds the path.
pub fn explain(path: &Path, holders: &[LockHolder]) -> Option<String> {
    if holders.is_empty() {
        return None;
    }
    let names: Vec<String> = holders
        .iter()
        .map(|h| match h.pid {
            Some(pid) => format!("{} (pid {pid})", h.name),
            None => h.name.clone(),
        })
        .collect();
    Some(format!("{} is in use by {}. Close it, then try again. Broom never force-closes it for you.", path.display(), names.join(", ")))
}

// ---------------------------------------------------------------- Windows: Restart Manager

#[cfg(windows)]
fn windows_locks(path: &Path) -> Vec<LockHolder> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::RestartManager::{
        RmEndSession, RmGetList, RmRegisterResources, RmService, RmStartSession, CCH_RM_SESSION_KEY, RM_PROCESS_INFO,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let files = [wide.as_ptr()];
    unsafe {
        let mut session = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return Vec::new();
        }
        let reg = RmRegisterResources(session, 1, files.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null());
        let mut out = Vec::new();
        if reg == 0 {
            let mut needed = 0u32;
            let mut count = 0u32;
            let mut reasons = 0u32;
            // first call returns ERROR_MORE_DATA (234) and sets `needed`
            let first = RmGetList(session, &mut needed, &mut count, std::ptr::null_mut(), &mut reasons);
            if first == 0 || first == 234 {
                if needed > 0 {
                    let mut infos: Vec<RM_PROCESS_INFO> = vec![Default::default(); needed as usize];
                    count = needed;
                    let r = RmGetList(session, &mut needed, &mut count, infos.as_mut_ptr(), &mut reasons);
                    if r == 0 {
                        infos.truncate(count as usize);
                        for i in &infos {
                            let app = utf16(&i.strAppName);
                            let svc = utf16(&i.strServiceShortName);
                            let is_service = i.ApplicationType == RmService || app.is_empty();
                            let name = if app.is_empty() { svc.clone() } else { app.clone() };
                            out.push(LockHolder {
                                pid: Some(i.Process.dwProcessId),
                                name: if name.is_empty() { format!("pid {}", i.Process.dwProcessId) } else { name },
                                app: if app.is_empty() { svc } else { String::new() },
                                kind: if is_service { "service" } else { "process" },
                            });
                        }
                    }
                }
            }
        }
        RmEndSession(session);
        out
    }
}

#[cfg(windows)]
fn utf16(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

// ---------------------------------------------------------------- Linux / macOS: lsof + fuser

#[cfg(not(windows))]
fn unix_locks(path: &Path) -> Vec<LockHolder> {
    use crate::util;
    let p = path.to_string_lossy().to_string();
    let (code, out) = util::run_status("lsof", &["-Fpc", &p]);
    if code == 0 || !out.trim().is_empty() {
        let v = parse_lsof_locks(&out);
        if !v.is_empty() {
            return v;
        }
    }
    let (_, fout) = util::run_status("fuser", &[&p]);
    parse_fuser(&fout)
}

/// Parse `lsof -Fpc` output: lines `p<pid>` and `c<command>`.
#[cfg(any(not(windows), test))]
pub fn parse_lsof_locks(out: &str) -> Vec<LockHolder> {
    let mut v = Vec::new();
    let mut pid: Option<u32> = None;
    for line in out.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix('p') {
            pid = rest.trim().parse::<u32>().ok();
        } else if let Some(rest) = l.strip_prefix('c') {
            let name = rest.trim().to_string();
            if !name.is_empty() || pid.is_some() {
                v.push(LockHolder {
                    pid,
                    name: if name.is_empty() { format!("pid {}", pid.unwrap_or(0)) } else { name },
                    app: String::new(),
                    kind: "process",
                });
            }
            pid = None;
        }
    }
    v
}

/// Parse `fuser` output (pids may be on stdout or stderr): digits separated by spaces.
#[cfg(any(not(windows), test))]
pub fn parse_fuser(out: &str) -> Vec<LockHolder> {
    let mut v = Vec::new();
    for tok in out.split(|c: char| !c.is_ascii_digit()) {
        if tok.is_empty() {
            continue;
        }
        if let Ok(pid) = tok.parse::<u32>() {
            if !v.iter().any(|h: &LockHolder| h.pid == Some(pid)) {
                v.push(LockHolder { pid: Some(pid), name: format!("pid {pid}"), app: String::new(), kind: "process" });
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsof_output_groups_pid_and_command() {
        let out = "p1234\ncfirefox\np5678\nclinux\n";
        let v = parse_lsof_locks(out);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], LockHolder { pid: Some(1234), name: "firefox".into(), app: String::new(), kind: "process" });
        assert_eq!(v[1].pid, Some(5678));
        assert_eq!(v[1].name, "linux");
        assert!(parse_lsof_locks("").is_empty());
    }

    #[test]
    fn fuser_digits_are_deduplicated() {
        let v = parse_fuser("/tmp/file: 4321 9876 4321\n");
        let pids: Vec<Option<u32>> = v.iter().map(|h| h.pid).collect();
        assert_eq!(pids, vec![Some(4321), Some(9876)]);
        assert!(parse_fuser("no pids here").is_empty());
    }

    #[test]
    fn explain_names_processes_or_stays_quiet() {
        assert!(explain(Path::new("C:/x/file.txt"), &[]).is_none());
        let h = vec![LockHolder { pid: Some(42), name: "notepad".into(), app: String::new(), kind: "process" }];
        let text = explain(Path::new("file.txt"), &h).unwrap();
        assert!(text.contains("notepad (pid 42)"));
        assert!(text.contains("force-closes"));
    }

    #[test]
    fn who_locks_returns_a_list_for_an_unlocked_file() {
        let base = std::env::temp_dir().join(format!("broom-locks-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&base);
        let f = base.join("free.txt");
        std::fs::write(&f, b"x").unwrap();
        let _ = who_locks(&f);
        let _ = std::fs::remove_file(&f);
    }
}
