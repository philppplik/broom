//! RAM facts and memory cleaning: release reclaimable memory without killing anything.
//!
//! What "free memory" really does:
//! * Windows: empties the working sets of background processes (pages go to the standby/free list),
//!   then flushes the modified page list and purges the standby list when running as administrator.
//!   The foreground app, system-critical processes and Broom itself are left alone.
//! * Linux: `sync` and drops the page cache (/proc/sys/vm/drop_caches). Needs root.
//! * macOS: runs `sync` and `purge`.
//!
//! No process is terminated and no user data is touched. Everything respects the dry-run switch.

use super::fs as bfs;
use super::sys;

#[derive(Clone, Debug, serde::Serialize)]
pub struct ProcessMem {
    pub name: String,
    pub pid: u32,
    pub bytes: u64,
    /// left alone by "free memory" (system-critical, the shell, or Broom itself)
    pub protected: bool,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct MemInfo {
    pub total: u64,
    pub available: u64,
    pub used: u64,
    pub processes: Vec<ProcessMem>,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct FreeResult {
    pub dry_run: bool,
    pub before_available: u64,
    pub after_available: u64,
    /// increase in available RAM, in bytes
    pub freed: u64,
    /// sum of working sets that were emptied (Windows)
    pub trimmed_bytes: u64,
    /// number of background processes trimmed (Windows)
    pub processes: usize,
    pub note: String,
}

/// Processes that must never be trimmed: system-critical, the shell, and Broom itself.
const PROTECTED: &[&str] = &[
    // Windows
    "system",
    "system idle process",
    "registry",
    "memcompression",
    "secure system",
    "smss",
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "lsaiso",
    "fontdrvhost",
    "dwm",
    "explorer",
    "sihost",
    "msmpeng",
    "securityhealthservice",
    "msmpsvc",
    "broom",
    // macOS
    "kernel_task",
    "launchd",
    "windowserver",
    "loginwindow",
    "dock",
    "finder",
    // Linux
    "systemd",
    "init",
    "kthreadd",
    "gnome-shell",
    "plasmashell",
    "xdg-desktop-portal",
];

/// Should `free()` leave this process alone?
pub fn is_protected_name(name: &str) -> bool {
    let l = name.trim().to_ascii_lowercase();
    let n = l.strip_suffix(".exe").unwrap_or(&l);
    PROTECTED.contains(&n)
}

/// Memory facts plus the `top` biggest processes.
pub fn info(top: usize) -> MemInfo {
    let m = sys::memory();
    let mut v = imp::processes();
    v.sort_by_key(|p| std::cmp::Reverse(p.bytes));
    v.truncate(top);
    MemInfo { total: m.total, available: m.available, used: m.total.saturating_sub(m.available), processes: v }
}

/// Release reclaimable memory. Never kills a process; respects dry run.
pub fn free() -> FreeResult {
    imp::free()
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::time::Duration;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{K32EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::OpenProcess;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    const PROCESS_VM_READ: u32 = 0x0010;
    const PROCESS_SET_QUOTA: u32 = 0x0100;
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    /// Only trim processes holding at least this much: small ones are not worth the paging churn.
    const MIN_WORKING_SET: usize = 24 << 20;
    const SYSTEM_MEMORY_LIST_INFORMATION: u32 = 80;
    const MEMORY_FLUSH_MODIFIED_LIST: u32 = 3;
    const MEMORY_PURGE_STANDBY_LIST: u32 = 4;

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSetSystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32) -> i32;
    }

    fn open(pid: u32, access: u32) -> *mut core::ffi::c_void {
        unsafe { OpenProcess(access, 0, pid) }
    }

    fn working_set(pid: u32) -> Option<usize> {
        for access in [PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ] {
            let h = open(pid, access);
            if h.is_null() {
                continue;
            }
            let mut pmc: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
            pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let ok = unsafe { K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) } != 0;
            unsafe { CloseHandle(h) };
            if ok {
                return Some(pmc.WorkingSetSize);
            }
        }
        None
    }

    pub fn processes() -> Vec<ProcessMem> {
        let me = std::process::id();
        sys::processes()
            .into_iter()
            .filter_map(|(name, pid)| {
                let bytes = working_set(pid)? as u64;
                Some(ProcessMem { protected: pid == me || is_protected_name(&name), name, pid, bytes })
            })
            .collect()
    }

    fn foreground_pid() -> Option<u32> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            (pid != 0).then_some(pid)
        }
    }

    fn purge_lists() {
        for cmd in [MEMORY_FLUSH_MODIFIED_LIST, MEMORY_PURGE_STANDBY_LIST] {
            let mut c = cmd;
            unsafe {
                NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, &mut c as *mut u32 as *mut core::ffi::c_void, 4);
            }
        }
    }

    pub fn free() -> FreeResult {
        let before = sys::memory().available;
        let me = std::process::id();
        let fg = foreground_pid();
        let candidates: Vec<(String, u32)> =
            sys::processes().into_iter().filter(|(n, pid)| *pid != me && Some(*pid) != fg && !is_protected_name(n)).collect();
        if bfs::dry() {
            return FreeResult {
                dry_run: true,
                before_available: before,
                after_available: before,
                note: format!("would trim cached memory of up to {} background processes", candidates.len()),
                ..Default::default()
            };
        }
        let mut trimmed = 0usize;
        let mut trimmed_bytes = 0u64;
        for (_, pid) in &candidates {
            let Some(ws) = working_set(*pid) else { continue };
            if ws < MIN_WORKING_SET {
                continue;
            }
            let h = open(*pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA);
            if h.is_null() {
                continue;
            }
            let ok = unsafe { K32EmptyWorkingSet(h) } != 0;
            unsafe { CloseHandle(h) };
            if ok {
                trimmed += 1;
                trimmed_bytes += ws as u64;
            }
        }
        let note = if crate::util::is_admin() {
            purge_lists();
            "flushed modified pages and purged the standby list".to_string()
        } else {
            "standby list not purged (needs administrator)".to_string()
        };
        std::thread::sleep(Duration::from_millis(400));
        let after = sys::memory().available;
        FreeResult {
            dry_run: false,
            before_available: before,
            after_available: after,
            freed: after.saturating_sub(before),
            trimmed_bytes,
            processes: trimmed,
            note,
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::time::Duration;
    use sysinfo::{ProcessRefreshKind, RefreshKind, System};

    pub fn processes() -> Vec<ProcessMem> {
        let me = std::process::id();
        let Ok(s) = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing().with_memory())) else {
            return Vec::new();
        };
        s.processes()
            .iter()
            .map(|(pid, p)| {
                let name = p.name().to_string_lossy().to_string();
                ProcessMem { protected: pid.as_u32() == me || is_protected_name(&name), name, pid: pid.as_u32(), bytes: p.memory() }
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    pub fn free() -> FreeResult {
        let before = sys::memory().available;
        let admin = crate::util::is_admin();
        if bfs::dry() {
            return FreeResult {
                dry_run: true,
                before_available: before,
                after_available: before,
                note: if admin { "would sync and drop the page cache".into() } else { "would need root: run `sudo broom`".into() },
                ..Default::default()
            };
        }
        if !admin {
            return FreeResult {
                before_available: before,
                after_available: before,
                note: "needs root - run `sudo broom memory --free`".into(),
                ..Default::default()
            };
        }
        let _ = crate::util::run_status("sync", &[]);
        let wrote = std::fs::write("/proc/sys/vm/drop_caches", "3").is_ok();
        std::thread::sleep(Duration::from_millis(300));
        let after = sys::memory().available;
        FreeResult {
            dry_run: false,
            before_available: before,
            after_available: after,
            freed: after.saturating_sub(before),
            note: if wrote { "dropped page cache, dentries and inodes".into() } else { "could not write /proc/sys/vm/drop_caches".into() },
            ..Default::default()
        }
    }

    #[cfg(target_os = "macos")]
    pub fn free() -> FreeResult {
        let before = sys::memory().available;
        if bfs::dry() {
            return FreeResult {
                dry_run: true,
                before_available: before,
                after_available: before,
                note: "would run sync and purge".into(),
                ..Default::default()
            };
        }
        let _ = crate::util::run_status("sync", &[]);
        let (code, out) = if std::path::Path::new("/usr/sbin/purge").exists() {
            crate::util::run_status("/usr/sbin/purge", &[])
        } else {
            crate::util::run_status("purge", &[])
        };
        std::thread::sleep(Duration::from_millis(300));
        let after = sys::memory().available;
        FreeResult {
            dry_run: false,
            before_available: before,
            after_available: after,
            freed: after.saturating_sub(before),
            note: if code == 0 { "ran purge".into() } else { format!("purge failed ({code}): {}", out.trim()) },
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_critical_processes() {
        assert!(is_protected_name("System"));
        assert!(is_protected_name("MsMpEng.exe"));
        assert!(is_protected_name("EXPLORER.EXE"));
        assert!(is_protected_name("explorer"));
        assert!(is_protected_name("WindowServer"));
        assert!(!is_protected_name("chrome"));
        assert!(!is_protected_name("code"));
    }

    #[test]
    fn info_reports_memory_and_processes() {
        let i = info(5);
        assert!(i.total > 0);
        assert!(i.available <= i.total);
        assert_eq!(i.used, i.total - i.available);
        assert!(i.processes.len() <= 5);
        assert!(i.processes.windows(2).all(|w| w[0].bytes >= w[1].bytes));
    }
}
