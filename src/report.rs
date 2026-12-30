//! Issue-ready support report: environment, health summary and a redacted log tail.
//!
//! The report is built only when the user runs `broom report`. Personal data (home folder,
//! computer name) is removed before anything is printed or saved.

use crate::util;
use serde::Serialize;
use std::path::Path;

pub const LOG_TAIL_LINES: usize = 40;

#[derive(Clone, Debug, Serialize)]
pub struct Environment {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub admin: bool,
    pub data_dir: String,
    pub generated_at: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Health {
    pub score: u32,
    pub critical: usize,
    pub warning: usize,
    pub advice: usize,
    pub ok: usize,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Machine {
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub cores: usize,
    pub ram_total: u64,
    pub is_laptop: bool,
    pub gpus: Vec<String>,
    pub disks: Vec<DiskLine>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DiskLine {
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FindingLine {
    pub severity: String,
    pub area: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SupportReport {
    pub environment: Environment,
    pub health: Health,
    pub machine: Machine,
    pub findings: Vec<FindingLine>,
    pub log_tail: Vec<String>,
}

/// Remove the home folder, computer name and user folder name from a text.
pub fn redact(text: &str, home: &Path, host: &str) -> String {
    let mut out = text.to_string();
    let raw = home.to_string_lossy().to_string();
    if raw.len() > 2 {
        out = out.replace(&raw, "<home>");
        out = out.replace(&raw.replace('\\', "/"), "<home>");
        out = out.replace(&raw.replace('/', "\\"), "<home>");
        if cfg!(windows) {
            out = out.replace(&raw.to_lowercase(), "<home>");
        }
        if let Some(user) = home.file_name().and_then(|n| n.to_str()).filter(|u| u.len() >= 3) {
            out = out.replace(user, "<user>");
        }
    }
    let host = host.trim();
    if host.len() >= 3 {
        out = out.replace(host, "<host>");
    }
    out
}

fn hostname() -> String {
    #[cfg(windows)]
    {
        util::env_path("COMPUTERNAME")
            .map(|p| p.to_string_lossy().trim().to_string())
            .or_else(|| util::run("hostname", &[]).ok().map(|s| s.trim().to_string()))
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        util::env_path("HOSTNAME")
            .map(|p| p.to_string_lossy().trim().to_string())
            .or_else(|| util::run("hostname", &[]).ok().map(|s| s.trim().to_string()))
            .unwrap_or_default()
    }
}

fn tail_log() -> Vec<String> {
    let path = util::log_path();
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LOG_TAIL_LINES)..].iter().map(|l| l.to_string()).collect()
}

/// Collect the report from this machine. Read-only; takes a doctor scan.
pub fn build() -> SupportReport {
    let scan = crate::doctor::scan();
    let hw = &scan.hardware;
    let home = util::home();
    let host = hostname();
    let mut health = Health { score: scan.score, ..Default::default() };
    let findings: Vec<FindingLine> = scan
        .findings
        .iter()
        .map(|f| {
            match f.severity {
                crate::doctor::Severity::Critical => health.critical += 1,
                crate::doctor::Severity::Warning => health.warning += 1,
                crate::doctor::Severity::Advice => health.advice += 1,
                crate::doctor::Severity::Ok => health.ok += 1,
            }
            FindingLine { severity: f.severity.label().to_string(), area: f.area.to_string(), title: redact(&f.title, &home, &host) }
        })
        .collect();
    let machine = Machine {
        os: redact(&hw.os, &home, &host),
        arch: hw.arch.clone(),
        cpu: redact(&hw.cpu, &home, &host),
        cores: hw.cores,
        ram_total: hw.ram_total,
        is_laptop: hw.is_laptop,
        gpus: hw.gpus.iter().map(|g| redact(g, &home, &host)).collect(),
        disks: util::sys::disks()
            .into_iter()
            .map(|d| DiskLine { mount: redact(&d.mount.display().to_string(), &home, &host), total: d.total, free: d.free })
            .collect(),
    };
    SupportReport {
        environment: Environment {
            version: util::VERSION.to_string(),
            os: util::sys::os_pretty(),
            arch: util::native_arch(),
            admin: util::is_admin(),
            data_dir: redact(&util::data_dir().display().to_string(), &home, &host),
            generated_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        },
        health,
        machine,
        findings,
        log_tail: tail_log().iter().map(|l| redact(l, &home, &host)).collect(),
    }
}

/// Markdown for a GitHub issue.
pub fn render_markdown(r: &SupportReport) -> String {
    let mut s = String::from("### Environment\n");
    s.push_str(&format!(
        "- Broom **{}** on {} ({}){}\n- Data folder: `{}`\n- Report created: {}\n",
        r.environment.version,
        r.environment.os,
        r.environment.arch,
        if r.environment.admin { ", admin" } else { ", limited" },
        r.environment.data_dir,
        r.environment.generated_at
    ));
    s.push_str(&format!(
        "\n### Health\n- Score: **{} / 100**\n- Findings: {} critical, {} warning, {} advice, {} ok\n",
        r.health.score, r.health.critical, r.health.warning, r.health.advice, r.health.ok
    ));
    if !r.findings.is_empty() {
        s.push_str("\n| Severity | Area | Finding |\n|---|---|---|\n");
        for f in &r.findings {
            s.push_str(&format!("| {} | {} | {} |\n", f.severity, f.area, escape_cell(&f.title)));
        }
    }
    s.push_str(&format!(
        "\n### Machine\n- OS: {}\n- Architecture: {}\n- CPU: {} ({} threads)\n- RAM: {}\n- Device: {}\n- GPU: {}\n",
        r.machine.os,
        r.machine.arch,
        r.machine.cpu,
        r.machine.cores,
        util::fmt_size(r.machine.ram_total),
        if r.machine.is_laptop { "laptop" } else { "desktop" },
        if r.machine.gpus.is_empty() { "unknown".to_string() } else { r.machine.gpus.join(", ") }
    ));
    for d in &r.machine.disks {
        if d.total > 1 << 30 {
            s.push_str(&format!("- Disk {}: {} free of {}\n", d.mount, util::fmt_size(d.free), util::fmt_size(d.total)));
        }
    }
    s.push_str("\n### Recent log (redacted)\n```\n");
    for l in &r.log_tail {
        s.push_str(&l.replace("```", "'''"));
        s.push('\n');
    }
    s.push_str("```\n");
    s
}

fn escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn sample() -> SupportReport {
        SupportReport {
            environment: Environment {
                version: "9.9.9".into(),
                os: "TestOS".into(),
                arch: "x64".into(),
                admin: false,
                data_dir: "<home>/.local/share/broom".into(),
                generated_at: "2026-12-30 12:00:00".into(),
            },
            health: Health { score: 88, critical: 0, warning: 1, advice: 2, ok: 5 },
            machine: Machine {
                os: "TestOS".into(),
                arch: "x64".into(),
                cpu: "Test CPU".into(),
                cores: 8,
                ram_total: 16 << 30,
                is_laptop: true,
                gpus: vec!["Test GPU".into()],
                disks: vec![DiskLine { mount: "/".into(), total: 200 << 30, free: 50 << 30 }],
            },
            findings: vec![FindingLine { severity: "WARNING".into(), area: "Storage".into(), title: "Disk | low".into() }],
            log_tail: vec!["[12:00:00] === Broom 9.9.9 ===".into(), "```code```".into()],
        }
    }

    #[test]
    fn redact_removes_home_user_and_host() {
        let home = PathBuf::from(r"C:\Users\alice");
        let text = r"path C:\Users\alice\Documents and C:/Users/alice/tmp on ALICE-PC as alice";
        let out = redact(text, &home, "ALICE-PC");
        assert!(!out.contains("alice"), "user name must be gone: {out}");
        assert!(!out.contains("ALICE-PC"));
        assert!(out.contains("<home>"));
        assert!(out.contains("<host>"));
        assert_eq!(redact("nothing personal", &home, ""), "nothing personal");
    }

    #[test]
    fn markdown_has_sections_and_escaped_cells() {
        let md = render_markdown(&sample());
        for needle in ["### Environment", "### Health", "### Machine", "### Recent log (redacted)", "9.9.9", "88 / 100", "Disk \\| low"] {
            assert!(md.contains(needle), "missing {needle} in report:\n{md}");
        }
        assert!(md.contains("'''code'''"), "log fence must be escaped");
    }

    #[test]
    fn json_report_has_expected_shape() {
        let v = serde_json::to_value(sample()).unwrap();
        assert_eq!(v["environment"]["version"], "9.9.9");
        assert_eq!(v["health"]["score"], 88);
        assert_eq!(v["findings"][0]["severity"], "WARNING");
        assert_eq!(v["log_tail"].as_array().map(|a| a.len()), Some(2));
    }
}
