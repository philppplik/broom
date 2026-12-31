//! Issue-ready support report: environment, health summary and a redacted log tail.
//!
//! The report is built only when the user runs `broom report`. Personal data (home folder,
//! data folder path, computer name) is removed by `SupportReport::sanitize()` before anything
//! is printed or saved.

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

impl SupportReport {
    /// Remove the home folder, user folder name and computer name from every text field,
    /// including the data folder path and the log tail.
    pub fn sanitize(&mut self, home: &Path, host: &str) {
        // A custom data folder (BROOM_DATA_DIR, or ProgramData on Windows) can live outside the
        // home folder, where the home-based redaction would not catch it. Replace it explicitly.
        let data = self.environment.data_dir.clone();
        let mut data_variants: Vec<String> = Vec::new();
        if data.len() > 2 {
            for v in [data.clone(), data.replace('\\', "/"), data.replace('/', "\\")] {
                if v.len() > 2 && !data_variants.iter().any(|x| x.eq_ignore_ascii_case(&v)) {
                    data_variants.push(v);
                }
            }
            data_variants.sort_by(|a, b| b.len().cmp(&a.len()));
        }
        let r = |t: &str| {
            let mut s = redact(t, home, host);
            for v in &data_variants {
                s = replace_ci(&s, v, "<data>");
            }
            s
        };
        self.environment.os = r(&self.environment.os);
        self.environment.data_dir = r(&self.environment.data_dir);
        self.machine.os = r(&self.machine.os);
        self.machine.cpu = r(&self.machine.cpu);
        self.machine.gpus = self.machine.gpus.iter().map(|g| r(g)).collect();
        for d in &mut self.machine.disks {
            d.mount = r(&d.mount);
        }
        for f in &mut self.findings {
            f.title = r(&f.title);
        }
        self.log_tail = self.log_tail.iter().map(|l| r(l)).collect();
    }
}

/// Replace `needle` with `with` ignoring ASCII case (keeps byte offsets stable).
fn replace_ci(text: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return text.to_string();
    }
    let hay = text.to_ascii_lowercase();
    let ndl = needle.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    while let Some(i) = hay[last..].find(&ndl) {
        let pos = last + i;
        out.push_str(&text[last..pos]);
        out.push_str(with);
        last = pos + ndl.len();
    }
    out.push_str(&text[last..]);
    out
}

/// Remove the home folder (both slash styles), computer name and user folder name from a text.
pub fn redact(text: &str, home: &Path, host: &str) -> String {
    let mut out = text.to_string();
    let raw = home.to_string_lossy().to_string();
    if raw.len() > 2 {
        // both slash styles, ignoring ASCII case on every platform: redaction must not depend
        // on whether the reported text came from a Windows, macOS or Linux path.
        for variant in [raw.clone(), raw.replace('\\', "/"), raw.replace('/', "\\")] {
            if variant.len() > 2 {
                out = replace_ci(&out, &variant, "<home>");
            }
        }
    }
    // The host name goes first: it often contains the user name (ALICE-PC), and replacing the
    // user name first would split the host name so it could no longer be removed.
    let host = host.trim();
    if host.len() >= 3 {
        out = replace_ci(&out, host, "<host>");
    }
    if raw.len() > 2 {
        // Derive the user folder name from either separator so a Windows-style path is also
        // redacted when the report test or log line is read on Linux/macOS.
        let user = home
            .to_string_lossy()
            .rsplit(['\\', '/'])
            .find(|s| !s.is_empty() && *s != "." && *s != "..")
            .filter(|u| u.len() >= 3)
            .map(str::to_string);
        if let Some(user) = user {
            out = replace_ci(&out, &user, "<user>");
        }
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
            FindingLine { severity: f.severity.label().to_string(), area: f.area.to_string(), title: f.title.clone() }
        })
        .collect();
    let machine = Machine {
        os: hw.os.clone(),
        arch: hw.arch.clone(),
        cpu: hw.cpu.clone(),
        cores: hw.cores,
        ram_total: hw.ram_total,
        is_laptop: hw.is_laptop,
        gpus: hw.gpus.clone(),
        disks: util::sys::disks()
            .into_iter()
            .map(|d| DiskLine { mount: d.mount.display().to_string(), total: d.total, free: d.free })
            .collect(),
    };
    let mut report = SupportReport {
        environment: Environment {
            version: util::VERSION.to_string(),
            os: util::sys::os_pretty(),
            arch: util::native_arch(),
            admin: util::is_admin(),
            data_dir: util::data_dir().display().to_string(),
            generated_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        },
        health,
        machine,
        findings,
        log_tail: tail_log(),
    };
    report.sanitize(&util::home(), &hostname());
    report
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
        assert_eq!(redact("nothing personal", &home, "",), "nothing personal");
    }

    #[test]
    fn redact_handles_case_and_slash_variants() {
        let home = PathBuf::from(r"C:\Users\alice");
        let text = r"c:\users\ALICE\AppData and C:/USERS/Alice/tmp";
        let out = redact(text, &home, "Alice-PC");
        assert!(!out.to_ascii_lowercase().contains(r"c:\users\alice"), "path leaked: {out}");
        assert!(!out.contains("Alice-PC"));
        assert!(out.contains("<home>"));
    }

    #[test]
    fn sanitize_redacts_data_folder_and_logs() {
        let home = if cfg!(windows) { PathBuf::from(r"C:\Users\alice") } else { PathBuf::from("/home/alice") };
        let host = "ALICE-LAPTOP";
        let data_dir = home.join("AppData").join("Local").join("broom");
        let mut r = sample();
        r.environment.data_dir = data_dir.display().to_string();
        r.environment.os = format!("TestOS on {host}");
        r.machine.cpu = format!("CPU in {}", home.display());
        r.findings =
            vec![FindingLine { severity: "WARNING".into(), area: "Storage".into(), title: format!("cache in {}", data_dir.display()) }];
        r.log_tail = vec![format!("[12:00:00] wrote {}", data_dir.join("Logs").display()), format!("host={host}")];
        r.sanitize(&home, host);
        let json = serde_json::to_string(&r).unwrap();
        let md = render_markdown(&r);
        for out in [&json, &md] {
            assert!(!out.contains("alice"), "user name leaked: {out}");
            assert!(!out.contains(host), "host leaked: {out}");
            assert!(out.contains("<home>"), "home marker missing: {out}");
        }
        assert!(r.environment.data_dir.starts_with("<home>"), "data folder not redacted: {}", r.environment.data_dir);
        assert!(r.log_tail[0].contains("<home>"), "log not redacted: {}", r.log_tail[0]);
        assert!(md.contains("Data folder: `<home>"), "markdown data folder not redacted:\n{md}");
    }

    #[test]
    fn sanitize_redacts_custom_data_folder_outside_home() {
        let home = if cfg!(windows) { PathBuf::from(r"C:\Users\alice") } else { PathBuf::from("/home/alice") };
        let data_dir =
            if cfg!(windows) { r"D:\BroomData\secret-profile".to_string() } else { "/srv/broom-data/secret-profile".to_string() };
        let mut r = sample();
        r.environment.data_dir = data_dir.clone();
        r.findings = vec![FindingLine { severity: "WARNING".into(), area: "Storage".into(), title: format!("cache in {data_dir}/cache") }];
        r.log_tail = vec![format!("[12:00:00] wrote {data_dir}/Logs/broom.log")];
        r.sanitize(&home, "HOST");
        let json = serde_json::to_string(&r).unwrap();
        let md = render_markdown(&r);
        for out in [&json, &md] {
            assert!(!out.contains("secret-profile") && !out.contains(&data_dir), "custom data folder leaked: {out}");
            assert!(out.contains("<data>"), "data marker missing: {out}");
        }
        assert_eq!(r.environment.data_dir, "<data>");
        assert!(r.log_tail[0].contains("<data>/Logs/broom.log"), "log data path not redacted: {}", r.log_tail[0]);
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
