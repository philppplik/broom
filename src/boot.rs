//! Boot time analysis: how long the last boots took and what starts with the system.
//!
//! Windows reads the Diagnostics-Performance boot events (event 100), Linux reads
//! `systemd-analyze time` and `systemd-analyze blame`, macOS reports the last boot time
//! (macOS does not record past boot durations). Read-only.

use crate::uninstall::startup;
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

pub fn analyze() -> BootReport {
    let startup_items = startup::list();
    let startup_total = startup_items.len();
    let startup_enabled = startup_items.iter().filter(|s| s.enabled).count();
    let base = BootReport { startup_enabled, startup_total, ..Default::default() };
    #[cfg(windows)]
    let r = windows_report(base);
    #[cfg(target_os = "linux")]
    let r = linux_report(base);
    #[cfg(target_os = "macos")]
    let r = macos_report(base);
    r.finish()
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
