//! Doctor: knows the machine, finds problems, recommends hardware-aware changes and repairs.
//!
//! A scan collects `Hardware` facts and produces `Finding`s. A finding may carry a `Fix`, which is
//! either a tweak from the Tweaks catalog or a repair action from `actions()`.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use crate::util::{self, Risk};

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Battery {
    pub design_mwh: u64,
    pub full_mwh: u64,
    pub cycles: Option<u64>,
}

impl Battery {
    pub fn health_pct(&self) -> Option<f64> {
        (self.design_mwh > 0).then(|| (self.full_mwh as f64 / self.design_mwh as f64 * 100.0).min(100.0))
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct PhysDisk {
    pub model: String,
    /// SSD, HDD, NVMe, Unknown
    pub media: String,
    pub size: u64,
    pub health: String,
    pub temperature: Option<u64>,
    /// percentage of rated endurance used (SSD)
    pub wear: Option<u64>,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Hardware {
    pub manufacturer: String,
    pub model: String,
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub cores: usize,
    pub ram_total: u64,
    pub ram_available: u64,
    /// (rated MHz, configured MHz)
    pub ram_speed: Option<(u64, u64)>,
    pub ram_slots: Option<(u64, u64)>,
    pub gpus: Vec<String>,
    pub gpu_vendors: Vec<String>,
    pub is_laptop: bool,
    pub battery: Option<Battery>,
    pub disks: Vec<PhysDisk>,
    pub system_disk_ssd: Option<bool>,
    pub uptime_secs: u64,
    pub firmware: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum Severity {
    Critical,
    Warning,
    Advice,
    Ok,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Critical => "CRITICAL",
            Severity::Warning => "WARNING",
            Severity::Advice => "ADVICE",
            Severity::Ok => "OK",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub enum Fix {
    /// apply this tweak id from the Tweaks catalog
    Tweak(String),
    /// run this repair action id
    Action(String),
    /// switch to a Broom tab (clean / uninstall / startup) - for things the user should review
    Open(String),
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Finding {
    pub area: &'static str,
    pub title: String,
    pub detail: String,
    pub severity: Severity,
    pub fix: Option<Fix>,
}

impl Finding {
    pub fn new(area: &'static str, severity: Severity, title: impl Into<String>, detail: impl Into<String>) -> Self {
        Finding { area, title: title.into(), detail: detail.into(), severity, fix: None }
    }
    pub fn fix(mut self, f: Fix) -> Self {
        self.fix = Some(f);
        self
    }
    pub fn action(self, id: &str) -> Self {
        self.fix(Fix::Action(id.into()))
    }
    pub fn tweak(self, id: &str) -> Self {
        self.fix(Fix::Tweak(id.into()))
    }
    pub fn open(self, tab: &str) -> Self {
        self.fix(Fix::Open(tab.into()))
    }
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Report {
    pub hardware: Hardware,
    pub findings: Vec<Finding>,
    /// Read-only snapshot of antivirus, signatures, last scan, firewall and OS protections.
    pub security: SecurityStatus,
    /// 0-100
    pub score: u32,
}

/// Read-only security facts. Every field is optional: whatever the OS does not expose stays empty.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct SecurityStatus {
    pub source: String,
    pub antivirus: Option<String>,
    pub realtime: Option<bool>,
    pub signature_age_days: Option<u64>,
    pub signature_updated: Option<String>,
    pub last_scan: Option<String>,
    pub last_scan_kind: Option<String>,
    pub firewall: Option<String>,
    pub firewall_active: Option<bool>,
    pub gatekeeper: Option<bool>,
    pub xprotect: Option<String>,
    pub xprotect_updated: Option<String>,
    pub clamav: Option<String>,
    pub clamav_db_age_days: Option<u64>,
}

/// One display line of the security status (CLI and TUI).
#[derive(Clone, Debug, PartialEq)]
pub struct SecurityRow {
    pub label: &'static str,
    pub value: String,
    pub ok: Option<bool>,
}

impl SecurityStatus {
    pub fn rows(&self) -> Vec<SecurityRow> {
        let mut v: Vec<SecurityRow> = Vec::new();
        let mut push = |label: &'static str, value: String, ok: Option<bool>| {
            if !value.is_empty() {
                v.push(SecurityRow { label, value, ok });
            }
        };
        if let Some(av) = &self.antivirus {
            let mut s = av.clone();
            match self.realtime {
                Some(true) => s.push_str(" · real-time protection on"),
                Some(false) => s.push_str(" · real-time protection off"),
                None => {}
            }
            push("Antivirus", s, self.realtime);
        }
        if let Some(age) = self.signature_age_days {
            let mut s = format!("{age} day(s) old");
            if let Some(u) = &self.signature_updated {
                s.push_str(&format!(" (updated {u})"));
            }
            push("Signatures", s, Some(age <= 7));
        } else if let Some(u) = &self.signature_updated {
            push("Signatures", format!("updated {u}"), None);
        }
        if let Some(scan) = &self.last_scan {
            let kind = self.last_scan_kind.clone().unwrap_or_else(|| "Scan".into());
            push("Last scan", format!("{kind} · {scan}"), None);
        } else if self.antivirus.is_some() && self.gatekeeper.is_none() && self.clamav.is_none() {
            push("Last scan", "no completed scan recorded".into(), None);
        }
        if let Some(fw) = &self.firewall {
            push("Firewall", fw.clone(), self.firewall_active);
        }
        if let Some(gk) = self.gatekeeper {
            let text = if gk { "on · only verified apps start" } else { "off · downloaded apps are not checked" };
            push("Gatekeeper", text.into(), Some(gk));
        }
        if self.xprotect.is_some() || self.xprotect_updated.is_some() {
            let mut s = self.xprotect.clone().unwrap_or_else(|| "installed".into());
            if let Some(u) = &self.xprotect_updated {
                s.push_str(&format!(" · updated {u}"));
            }
            push("XProtect", s, Some(true));
        }
        if let Some(c) = &self.clamav {
            let ok = if c.starts_with("not installed") { None } else { Some(!c.contains("no signature")) };
            push("ClamAV", c.clone(), ok);
        }
        if let Some(age) = self.clamav_db_age_days {
            push("ClamAV signatures", format!("{age} day(s) old"), Some(age <= 7));
        }
        v
    }
}

/// Pick the newer of the Windows quick and full scan times (format `yyyy-MM-dd HH:mm`).
pub fn pick_last_scan(quick: Option<&str>, full: Option<&str>) -> (Option<String>, Option<String>) {
    let q = quick.map(str::trim).filter(|s| !s.is_empty());
    let f = full.map(str::trim).filter(|s| !s.is_empty());
    match (q, f) {
        (Some(q), Some(f)) => {
            if f > q {
                (Some(f.into()), Some("Full scan".into()))
            } else {
                (Some(q.into()), Some("Quick scan".into()))
            }
        }
        (Some(q), None) => (Some(q.into()), Some("Quick scan".into())),
        (None, Some(f)) => (Some(f.into()), Some("Full scan".into())),
        (None, None) => (None, None),
    }
}

/// Parse `pkgutil --pkg-info` output: version and install date (yyyy-MM-dd).
pub fn parse_pkg_info(out: &str) -> (Option<String>, Option<String>) {
    let field = |k: &str| out.lines().find_map(|l| l.strip_prefix(k).map(|v| v.trim().to_string()));
    let version = field("version:").filter(|s| !s.is_empty());
    let updated = field("install-time:")
        .and_then(|s| s.parse::<i64>().ok())
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|d| d.format("%Y-%m-%d").to_string());
    (version, updated)
}

/// `/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate` -> on/off.
pub fn macos_firewall_state(out: &str) -> Option<bool> {
    let l = out.to_lowercase();
    if l.contains("disabled") || l.contains("state = 0") {
        return Some(false);
    }
    if l.contains("enabled") || l.contains("state = 1") || l.contains("state = 2") {
        return Some(true);
    }
    None
}

/// `ClamAV 1.0.5/27231/Tue Mar 12 ...` -> `1.0.5`.
pub fn parse_clamscan_version(out: &str) -> Option<String> {
    let line = out.lines().next()?.trim();
    let rest = line.strip_prefix("ClamAV ")?;
    let v = rest.split('/').next().unwrap_or(rest).trim();
    (!v.is_empty()).then(|| v.to_string())
}

/// Age of a signature database file in whole days.
pub fn db_age_days(modified_unix: i64, now_unix: i64) -> u64 {
    ((now_unix - modified_unix).max(0) / 86_400) as u64
}

/// Decide the Linux firewall state from the outputs of ufw, firewalld, nft and iptables.
pub fn linux_firewall_decision(
    ufw: Option<&str>,
    firewalld: Option<&str>,
    nft: Option<&str>,
    iptables: Option<&str>,
) -> (Option<bool>, Option<String>) {
    let ufw_l = ufw.map(|s| s.to_lowercase());
    let mut active: Vec<&str> = Vec::new();
    let mut inactive: Vec<&str> = Vec::new();
    match ufw_l.as_deref() {
        Some(s) if s.contains("status: active") => active.push("ufw"),
        Some(s) if s.contains("status: inactive") => inactive.push("ufw"),
        _ => {}
    }
    match firewalld.map(str::trim) {
        Some("running") => active.push("firewalld"),
        Some("not running") => inactive.push("firewalld"),
        _ => {}
    }
    if nft.is_some_and(|n| n.lines().any(|l| l.trim_start().starts_with("table "))) {
        active.push("nftables");
    }
    if iptables.is_some_and(|i| i.lines().any(|l| l.trim_start().starts_with("-A "))) {
        active.push("iptables");
    }
    if !active.is_empty() {
        (Some(true), Some(format!("active ({})", active.join(", "))))
    } else if !inactive.is_empty() {
        (Some(false), Some(format!("off ({})", inactive.join(", "))))
    } else {
        (None, Some("no firewall tool detected".into()))
    }
}

/// Read-only security snapshot for the current OS.
pub fn security() -> SecurityStatus {
    #[cfg(windows)]
    return windows::security();
    #[cfg(target_os = "macos")]
    return macos::security();
    #[cfg(target_os = "linux")]
    return linux::security();
}

/// A repair or maintenance tool.
pub struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub risk: Risk,
    pub slow: bool,
    pub needs_admin: bool,
    pub run: fn() -> Result<String, String>,
}

/// Facts every OS can provide without special tools.
pub fn base_hardware() -> Hardware {
    let mem = util::sys::memory();
    Hardware {
        os: util::sys::os_pretty(),
        arch: util::native_arch(),
        cpu: util::sys::cpu_name(),
        cores: util::sys::cpu_cores(),
        ram_total: mem.total,
        ram_available: mem.available,
        uptime_secs: util::sys::uptime_secs(),
        ..Default::default()
    }
}

pub fn hardware() -> Hardware {
    #[cfg(windows)]
    return windows::hardware();
    #[cfg(target_os = "macos")]
    return macos::hardware();
    #[cfg(target_os = "linux")]
    return linux::hardware();
}

/// Full scan. Takes a few seconds (one batched query per OS).
pub fn scan() -> Report {
    let hw = hardware();
    let mut f = common_findings(&hw);
    #[cfg(windows)]
    f.extend(windows::findings(&hw));
    #[cfg(target_os = "macos")]
    f.extend(macos::findings(&hw));
    #[cfg(target_os = "linux")]
    f.extend(linux::findings(&hw));
    let sched = crate::schedule::status();
    if sched.installed {
        f.push(Finding::new(
            "Care",
            Severity::Ok,
            "Scheduled care is active (read-only)",
            format!(
                "{} · {}. Scheduled runs only analyze and write a report; they never delete or change anything.",
                sched.flavor.as_deref().unwrap_or("analyze only"),
                sched.detail
            ),
        ));
    }
    f.sort_by_key(|x| x.severity);
    let penalty: u32 = f
        .iter()
        .map(|x| match x.severity {
            Severity::Critical => 15,
            Severity::Warning => 6,
            Severity::Advice => 2,
            Severity::Ok => 0,
        })
        .sum();
    util::log(format!("doctor scan: {} findings, score {}", f.len(), 100u32.saturating_sub(penalty)));
    Report { score: 100u32.saturating_sub(penalty), hardware: hw, findings: f, security: security() }
}

pub fn actions() -> Vec<Action> {
    #[allow(unused_mut)]
    let mut v: Vec<Action> = Vec::new();
    #[cfg(windows)]
    v.extend(windows::actions());
    #[cfg(target_os = "macos")]
    v.extend(macos::actions());
    #[cfg(target_os = "linux")]
    v.extend(linux::actions());
    v
}

pub fn run_action(id: &str) -> Result<String, String> {
    let Some(a) = actions().into_iter().find(|a| a.id == id) else { return Err(format!("unknown action {id}")) };
    if crate::util::fs::dry() {
        return Ok("dry run".into());
    }
    util::log(format!("doctor action {}", a.name));
    (a.run)()
}

/// Checks that read the same on every OS.
fn common_findings(hw: &Hardware) -> Vec<Finding> {
    let mut v = Vec::new();
    // disk space on every fixed volume
    for d in util::sys::disks().into_iter().filter(|d| !d.removable && d.total > 8 << 30) {
        let pct = d.free as f64 / d.total as f64 * 100.0;
        let label = format!("{} {} free of {} ({pct:.0}%)", d.mount.display(), util::fmt_size(d.free), util::fmt_size(d.total));
        if pct < 5.0 {
            v.push(
                Finding::new(
                    "Storage",
                    Severity::Critical,
                    "Disk almost full",
                    format!("{label}. Updates and apps may fail. Run Clean and check Uninstall."),
                )
                .open("clean"),
            );
        } else if pct < 12.0 {
            v.push(
                Finding::new(
                    "Storage",
                    Severity::Warning,
                    "Disk space is getting low",
                    format!("{label}. SSDs also slow down when nearly full."),
                )
                .open("clean"),
            );
        } else {
            v.push(Finding::new("Storage", Severity::Ok, "Enough free space", label));
        }
    }
    // memory
    let gb = hw.ram_total as f64 / (1u64 << 30) as f64;
    let used_pct = 100.0 - hw.ram_available as f64 / hw.ram_total.max(1) as f64 * 100.0;
    if gb < 7.5 {
        v.push(
            Finding::new(
                "Memory",
                Severity::Advice,
                format!("Only {gb:.0} GB RAM"),
                "Keep startup apps and browser tabs lean; consider an upgrade if the PC feels slow.",
            )
            .open("startup"),
        );
    }
    if used_pct > 90.0 {
        v.push(
            Finding::new(
                "Memory",
                Severity::Warning,
                format!("Memory {used_pct:.0}% in use right now"),
                "Something is using almost all RAM. Open Free up to trim cached memory, or close apps and startup items.",
            )
            .open("freeup"),
        );
    }
    if let Some((rated, configured)) = hw.ram_speed {
        if !hw.is_laptop && rated > 0 && configured > 0 && configured + 200 < rated {
            v.push(Finding::new(
                "Memory",
                Severity::Advice,
                format!("RAM runs at {configured} MT/s, rated for {rated}"),
                "The memory profile (XMP/EXPO) is probably off. Enable it in the BIOS/UEFI for free performance.",
            ));
        }
    }
    // uptime
    let days = hw.uptime_secs / 86_400;
    if days >= 14 {
        v.push(Finding::new(
            "Stability",
            Severity::Advice,
            format!("No restart for {days} days"),
            "A restart finishes updates and clears leaked memory.",
        ));
    }
    // battery
    if let Some(b) = &hw.battery {
        if let Some(h) = b.health_pct() {
            let cycles = b.cycles.map(|c| format!(", {c} cycles")).unwrap_or_default();
            if h < 70.0 {
                v.push(Finding::new(
                    "Battery",
                    Severity::Warning,
                    format!("Battery worn: {h:.0}% of original capacity{cycles}"),
                    "Expect noticeably shorter runtime. Consider a replacement battery.",
                ));
            } else {
                v.push(Finding::new("Battery", Severity::Ok, format!("Battery health {h:.0}%{cycles}"), "Within normal wear."));
            }
        }
    }
    // physical disks
    for d in &hw.disks {
        let h = d.health.to_lowercase();
        if !h.is_empty() && !["healthy", "ok", "passed", "verified", ""].contains(&h.as_str()) {
            v.push(Finding::new(
                "Storage",
                Severity::Critical,
                format!("Drive problem: {}", d.model),
                format!("Health reported as '{}'. Back up your data now.", d.health),
            ));
        }
        if let Some(w) = d.wear.filter(|w| *w >= 80) {
            v.push(Finding::new(
                "Storage",
                Severity::Warning,
                format!("SSD {} has used {w}% of its rated endurance", d.model),
                "Plan a replacement and keep backups current.",
            ));
        }
        if let Some(t) = d.temperature.filter(|t| *t >= 65) {
            v.push(Finding::new(
                "Storage",
                Severity::Warning,
                format!("Drive {} is hot: {t} °C", d.model),
                "Check airflow; NVMe drives throttle above ~70 °C.",
            ));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_scan_prefers_the_newer_scan() {
        let (s, k) = pick_last_scan(Some("2026-12-30 08:00"), Some("2026-12-31 09:15"));
        assert_eq!(s.as_deref(), Some("2026-12-31 09:15"));
        assert_eq!(k.as_deref(), Some("Full scan"));
        let (s, k) = pick_last_scan(Some("2026-12-31 10:00"), Some("2026-12-30 09:15"));
        assert_eq!(s.as_deref(), Some("2026-12-31 10:00"));
        assert_eq!(k.as_deref(), Some("Quick scan"));
        assert_eq!(pick_last_scan(Some(" "), None), (None, None));
        let (s, k) = pick_last_scan(None, Some("2026-12-01 07:00"));
        assert_eq!((s.as_deref(), k.as_deref()), (Some("2026-12-01 07:00"), Some("Full scan")));
    }

    #[test]
    fn pkg_info_parses_version_and_date() {
        let out = "package-id: com.apple.pkg.XProtectPlistConfigData\nversion: 5276\nvolume: /\nlocation: /\ninstall-time: 1704067200\n";
        let (v, u) = parse_pkg_info(out);
        assert_eq!(v.as_deref(), Some("5276"));
        assert_eq!(u.as_deref(), Some("2024-01-01"));
        assert_eq!(parse_pkg_info("no info"), (None, None));
    }

    #[test]
    fn macos_firewall_and_clamav_parsers() {
        assert_eq!(macos_firewall_state("Firewall is enabled. (State = 1)"), Some(true));
        assert_eq!(macos_firewall_state("Firewall is disabled. (State = 0)"), Some(false));
        assert_eq!(macos_firewall_state(""), None);
        assert_eq!(parse_clamscan_version("ClamAV 1.0.5/27231/Tue Mar 12 08:00:00 2026\n").as_deref(), Some("1.0.5"));
        assert_eq!(parse_clamscan_version("garbage"), None);
        assert_eq!(db_age_days(1_000_000, 1_000_000 + 3 * 86_400 + 500), 3);
        assert_eq!(db_age_days(2_000_000, 1_000_000), 0);
    }

    #[test]
    fn linux_firewall_decision_combines_tools() {
        let (ok, text) = linux_firewall_decision(Some("Status: active\n"), Some("not running"), None, None);
        assert_eq!(ok, Some(true));
        assert!(text.unwrap().contains("ufw"));
        let (ok, _) = linux_firewall_decision(Some("Status: inactive\n"), Some("running"), None, None);
        assert_eq!(ok, Some(true));
        let (ok, text) = linux_firewall_decision(Some("Status: inactive\n"), None, None, None);
        assert_eq!(ok, Some(false));
        assert!(text.unwrap().contains("off"));
        let (ok, _) = linux_firewall_decision(None, None, Some("table inet filter {\n}"), None);
        assert_eq!(ok, Some(true));
        let (ok, _) = linux_firewall_decision(None, None, Some(""), Some("-P INPUT ACCEPT\n"));
        assert_eq!(ok, None);
        assert_eq!(linux_firewall_decision(None, None, None, None).0, None);
    }

    #[test]
    fn security_rows_cover_all_fields() {
        let s = SecurityStatus {
            source: "test".into(),
            antivirus: Some("Microsoft Defender".into()),
            realtime: Some(true),
            signature_age_days: Some(12),
            signature_updated: Some("2026-12-19 07:30".into()),
            last_scan: Some("2026-12-30 08:00".into()),
            last_scan_kind: Some("Quick scan".into()),
            firewall: Some("on (Domain, Private, Public)".into()),
            firewall_active: Some(true),
            gatekeeper: None,
            xprotect: None,
            xprotect_updated: None,
            clamav: None,
            clamav_db_age_days: None,
        };
        let rows = s.rows();
        let labels: Vec<&str> = rows.iter().map(|r| r.label).collect();
        assert_eq!(labels, vec!["Antivirus", "Signatures", "Last scan", "Firewall"]);
        assert_eq!(rows[0].ok, Some(true));
        assert_eq!(rows[1].ok, Some(false), "12 day old signatures must be flagged");
        assert!(rows[1].value.contains("2026-12-19"));
        assert_eq!(rows[3].ok, Some(true));

        let mac = SecurityStatus {
            source: "macOS".into(),
            antivirus: Some("XProtect (built in)".into()),
            firewall: Some("on (application firewall)".into()),
            firewall_active: Some(true),
            gatekeeper: Some(false),
            xprotect: Some("5276".into()),
            xprotect_updated: Some("2026-12-01".into()),
            ..Default::default()
        };
        let rows = mac.rows();
        assert!(rows.iter().any(|r| r.label == "Gatekeeper" && r.ok == Some(false)));
        assert!(rows.iter().any(|r| r.label == "XProtect" && r.value.contains("5276")));

        let linux = SecurityStatus {
            source: "Linux".into(),
            firewall: Some("active (ufw)".into()),
            firewall_active: Some(true),
            clamav: Some("ClamAV 1.0.5".into()),
            clamav_db_age_days: Some(2),
            ..Default::default()
        };
        let rows = linux.rows();
        assert!(rows.iter().any(|r| r.label == "Firewall" && r.ok == Some(true)));
        assert!(rows.iter().any(|r| r.label == "ClamAV signatures" && r.ok == Some(true)));
        assert!(SecurityStatus::default().rows().is_empty());
    }
}
