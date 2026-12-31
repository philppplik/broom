//! `broom monitor`: a read-only live dashboard.
//!
//! Shows CPU, RAM, top memory consumers, disks, a network summary and SMART health.
//! Nothing is written, nothing is killed and no network traffic happens beyond the
//! existing read-only checks (gateway/DNS/internet/connections), which are cached
//! and refreshed in a background thread so the screen stays responsive.

use serde::Serialize;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::util;

#[derive(Clone, Debug, Serialize, Default)]
pub struct TopProc {
    pub name: String,
    pub pid: u32,
    pub bytes: u64,
    pub cpu: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct DiskRow {
    pub mount: String,
    pub used: u64,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Snapshot {
    pub time: String,
    pub cpu_percent: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub mem_available: u64,
    pub top: Vec<TopProc>,
    pub disks: Vec<DiskRow>,
    pub net: Vec<String>,
    pub smart: Vec<String>,
}

/// Collect one read-only sample. Network and SMART summaries are cached and refreshed
/// in a background thread; the first call returns a "checking..." line for them.
pub fn sample() -> Snapshot {
    let mem = util::mem::info(8);
    let mut top: Vec<TopProc> =
        mem.processes.iter().map(|p| TopProc { name: p.name.clone(), pid: p.pid, bytes: p.bytes, cpu: None }).collect();
    top.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.cmp(&b.name)));
    top.truncate(8);

    let disks: Vec<DiskRow> = util::sys::disks()
        .into_iter()
        .filter(|d| d.total > 0)
        .map(|d| DiskRow { mount: d.mount.display().to_string(), used: d.total.saturating_sub(d.free), total: d.total, free: d.free })
        .collect();

    Snapshot {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        cpu_percent: cpu_percent(),
        mem_used: mem.used,
        mem_total: mem.total,
        mem_available: mem.available,
        top,
        disks,
        net: net_summary(),
        smart: smart_summary(),
    }
}

/// JSON form for `broom monitor --json`.
pub fn sample_json() -> serde_json::Value {
    serde_json::to_value(sample()).unwrap_or_default()
}

// ---------------------------------------------------------------- CPU

#[cfg(windows)]
fn system_times() -> Option<(u64, u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    let to_u64 = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    Some((to_u64(idle), to_u64(kernel), to_u64(user)))
}

#[cfg(windows)]
fn cpu_percent() -> f32 {
    let Some((i0, k0, u0)) = system_times() else { return 0.0 };
    std::thread::sleep(Duration::from_millis(120));
    let Some((i1, k1, u1)) = system_times() else { return 0.0 };
    let idle = i1.saturating_sub(i0);
    let kernel = k1.saturating_sub(k0);
    let user = u1.saturating_sub(u0);
    let total = kernel.saturating_add(user);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(idle);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

#[cfg(not(windows))]
fn cpu_percent() -> f32 {
    use sysinfo::{CpuRefreshKind, RefreshKind, System};
    let Ok(mut sys) = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::everything())) else { return 0.0 };
    sys.refresh_cpu_usage();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();
    sys.global_cpu_usage().clamp(0.0, 100.0)
}

// ---------------------------------------------------------------- cached background checks

#[derive(Default)]
struct Cache {
    at: Option<Instant>,
    lines: Vec<String>,
    running: bool,
}

fn net_summary() -> Vec<String> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let ttl = Duration::from_secs(15);
    let cell = CACHE.get_or_init(|| Mutex::new(Cache::default()));
    let mut c = cell.lock().unwrap_or_else(|e| e.into_inner());
    if c.at.is_some_and(|a| a.elapsed() < ttl) {
        return c.lines.clone();
    }
    if !c.running {
        c.running = true;
        std::thread::spawn(move || {
            let lines = compute_net();
            let cell = CACHE.get_or_init(|| Mutex::new(Cache::default()));
            let mut c = cell.lock().unwrap_or_else(|e| e.into_inner());
            c.lines = lines;
            c.at = Some(Instant::now());
            c.running = false;
        });
    }
    if c.at.is_some() {
        c.lines.clone()
    } else {
        vec!["Checking gateway, DNS, internet and connections...".into()]
    }
}

fn compute_net() -> Vec<String> {
    let r = crate::netdiag::diagnose();
    let mut lines = Vec::new();
    lines.push(format!("Gateway: {}", r.gateway.clone().unwrap_or_else(|| "none".into())));
    for c in &r.checks {
        if c.name == "Default gateway" {
            continue;
        }
        let sym = match c.ok {
            Some(true) => "ok",
            Some(false) => "!!",
            None => "--",
        };
        lines.push(format!("{:<18} [{}] {}", c.name, sym, c.detail));
    }
    if !r.dns.is_empty() {
        lines.push(format!("DNS servers: {}", r.dns.join(", ")));
    }
    lines.push(format!("Open connections: {}", r.connections.len()));
    lines
}

fn smart_summary() -> Vec<String> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    let ttl = Duration::from_secs(30);
    let cell = CACHE.get_or_init(|| Mutex::new(Cache::default()));
    let mut c = cell.lock().unwrap_or_else(|e| e.into_inner());
    if c.at.is_some_and(|a| a.elapsed() < ttl) {
        return c.lines.clone();
    }
    if !c.running {
        c.running = true;
        std::thread::spawn(move || {
            let lines = compute_smart();
            let cell = CACHE.get_or_init(|| Mutex::new(Cache::default()));
            let mut c = cell.lock().unwrap_or_else(|e| e.into_inner());
            c.lines = lines;
            c.at = Some(Instant::now());
            c.running = false;
        });
    }
    if c.at.is_some() {
        c.lines.clone()
    } else {
        vec!["Reading SMART health and wear...".into()]
    }
}

fn compute_smart() -> Vec<String> {
    let disks = crate::smart::collect();
    if disks.is_empty() {
        return vec!["No SMART data available on this system".into()];
    }
    let mut lines = Vec::new();
    for d in &disks {
        let mut parts = vec![d.health.clone()];
        if let Some(t) = d.temp_c {
            parts.push(format!("{t} C"));
        }
        if let Some(w) = d.wear_pct {
            parts.push(format!("wear {w}%"));
        }
        lines.push(format!("{}: {}", d.model, parts.join(", ")));
    }
    let hist = crate::smart::load_history();
    for t in crate::smart::build_trends(&hist, &disks) {
        for w in t.warnings {
            lines.push(format!("Trend: {w}"));
        }
    }
    lines
}

// ---------------------------------------------------------------- rendering

fn clip(s: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    s.chars().take(width).collect()
}

fn bar(ratio: f64, width: usize) -> String {
    let w = width.max(4);
    let filled = ((ratio.clamp(0.0, 1.0)) * w as f64).round() as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(w - filled))
}

fn bar_width_for(width: usize, reserved: usize) -> usize {
    width.saturating_sub(reserved).clamp(6, 20)
}

/// Plain text frame that fits `width` columns.
pub fn render(s: &Snapshot, width: usize) -> String {
    let w = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("Broom monitor · {} · read-only", s.time));

    // CPU
    let cpu = s.cpu_percent.clamp(0.0, 100.0);
    let bw = bar_width_for(w, 22);
    lines.push(format!("CPU    {}  {:.1}%", bar(cpu as f64 / 100.0, bw), cpu));

    // RAM
    let mem_ratio = if s.mem_total > 0 { s.mem_used as f64 / s.mem_total as f64 } else { 0.0 };
    lines.push(format!(
        "RAM    {}  {:.0}%  {} / {}  ({} free)",
        bar(mem_ratio, bw),
        mem_ratio * 100.0,
        util::fmt_size(s.mem_used),
        util::fmt_size(s.mem_total),
        util::fmt_size(s.mem_available)
    ));

    // Processes
    lines.push(String::new());
    lines.push(format!("Processes (top {} by memory)", s.top.len()));
    if s.top.is_empty() {
        lines.push("  (no process data)".to_string());
    }
    for p in &s.top {
        let cpu = p.cpu.map(|c| format!("  {c:.1}% cpu")).unwrap_or_default();
        lines.push(format!("  {:>10}  {}  pid {}{}", util::fmt_size(p.bytes), p.name, p.pid, cpu));
    }

    // Disks
    lines.push(String::new());
    lines.push("Disks".to_string());
    if s.disks.is_empty() {
        lines.push("  (no disks reported)".to_string());
    }
    for d in &s.disks {
        let ratio = if d.total > 0 { d.used as f64 / d.total as f64 } else { 0.0 };
        let dbw = bar_width_for(w, 30);
        lines.push(format!(
            "  {}  {}  {:.0}%  {} / {}  free {}",
            d.mount,
            bar(ratio, dbw),
            ratio * 100.0,
            util::fmt_size(d.used),
            util::fmt_size(d.total),
            util::fmt_size(d.free)
        ));
    }

    // Network
    lines.push(String::new());
    lines.push("Network".to_string());
    if s.net.is_empty() {
        lines.push("  (no network data)".to_string());
    }
    for l in &s.net {
        lines.push(format!("  {l}"));
    }

    // SMART
    lines.push(String::new());
    lines.push("SMART".to_string());
    if s.smart.is_empty() {
        lines.push("  (no SMART data)".to_string());
    }
    for l in &s.smart {
        lines.push(format!("  {l}"));
    }

    // Footer
    lines.push(String::new());
    lines.push("q / Ctrl+C quits · read-only".to_string());

    lines.iter().map(|l| clip(l, w)).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------- live loop

fn draw_frame(s: &Snapshot, width: usize, interval_ms: u64) {
    let mut out = String::from("\x1b[2J\x1b[H");
    out.push_str(&render(s, width));
    out.push_str(&format!("\nRefreshing every {:.1}s\n", interval_ms as f64 / 1000.0));
    print!("{out}");
    let _ = std::io::stdout().flush();
}

/// Run the dashboard. `frames = Some(n)` prints n frames and exits (tests/CI).
/// Without frames it runs until q, Esc or Ctrl+C is pressed.
pub fn run(interval_ms: u64, frames: Option<usize>) -> anyhow::Result<()> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};

    let interval = Duration::from_millis(interval_ms.max(50));
    let width = crossterm::terminal::size().map(|(c, _)| c as usize).unwrap_or(100).max(20);

    if let Some(n) = frames {
        for i in 0..n {
            let snap = sample();
            draw_frame(&snap, width, interval.as_millis() as u64);
            if i + 1 < n {
                std::thread::sleep(interval);
            }
        }
        return Ok(());
    }

    loop {
        let snap = sample();
        draw_frame(&snap, width, interval.as_millis() as u64);
        let start = Instant::now();
        while start.elapsed() < interval {
            let left = interval.saturating_sub(start.elapsed());
            let slice = left.min(Duration::from_millis(100));
            if event::poll(slice)? {
                if let Event::Key(k) = event::read()? {
                    if k.kind != KeyEventKind::Release {
                        let ctrl_c =
                            k.modifiers.contains(KeyModifiers::CONTROL) && matches!(k.code, KeyCode::Char('c') | KeyCode::Char('C'));
                        if ctrl_c || matches!(k.code, KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc) {
                            return Ok(());
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Snapshot {
        Snapshot {
            time: "2026-12-31 12:00:00".into(),
            cpu_percent: 12.3,
            mem_used: 6 << 30,
            mem_total: 16 << 30,
            mem_available: 10 << 30,
            top: vec![
                TopProc { name: "bigproc.exe".into(), pid: 42, bytes: 1 << 30, cpu: None },
                TopProc { name: "small.exe".into(), pid: 7, bytes: 4 << 20, cpu: Some(3.5) },
            ],
            disks: vec![DiskRow { mount: "C:\\".into(), used: 120 << 30, total: 200 << 30, free: 80 << 30 }],
            net: vec!["Gateway: 192.168.1.1".into(), "Internet           [ok] TCP ok".into(), "Open connections: 12".into()],
            smart: vec!["Test SSD: OK, 38 C, wear 2%".into()],
        }
    }

    #[test]
    fn render_has_all_sections_and_fits_width() {
        let s = demo();
        for w in [80usize, 40] {
            let out = render(&s, w);
            for label in ["CPU", "RAM", "Processes", "Disks", "Network", "SMART", "bigproc.exe", "C:\\", "q / Ctrl+C"] {
                assert!(out.lines().any(|l| l.contains(label)), "width {w}: missing '{label}' in:\n{out}");
            }
            for line in out.lines() {
                assert!(line.chars().count() <= w, "line wider than {w}: {line:?}");
            }
        }
        let out = render(&s, 80);
        assert!(out.contains("12.3%"), "cpu percent missing: {out}");
        assert!(out.contains(&util::fmt_size(6 << 30)), "used RAM missing: {out}");
        assert!(out.contains(&util::fmt_size(16 << 30)), "total RAM missing: {out}");
        assert!(out.contains(&util::fmt_size(1 << 30)), "process size missing: {out}");
        assert!(out.contains("3.5% cpu"), "process cpu missing: {out}");
        assert!(out.contains("192.168.1.1"), "network line missing: {out}");
        assert!(out.contains("Test SSD"), "smart line missing: {out}");
    }

    #[test]
    fn render_handles_empty_snapshot_and_zero_width() {
        let s = Snapshot::default();
        let out = render(&s, 60);
        for label in ["CPU", "RAM", "Processes", "Disks", "Network", "SMART", "read-only"] {
            assert!(out.contains(label), "missing {label} in:\n{out}");
        }
        for line in out.lines() {
            assert!(line.chars().count() <= 60);
        }
        assert!(render(&s, 0).lines().all(|l| l.chars().count() <= 1), "width 0 must clamp to one column");
    }

    #[test]
    fn sample_collects_real_facts_without_panicking() {
        let s = sample();
        assert!(!s.time.is_empty());
        assert!(s.mem_total > 0, "memory total should be available");
        assert!(s.mem_used <= s.mem_total);
        assert!(s.cpu_percent.is_finite());
        assert!(s.top.len() <= 8);
        let v = sample_json();
        assert!(v["mem_total"].as_u64().unwrap_or(0) > 0);
        assert!(v["time"].is_string());
    }
}
