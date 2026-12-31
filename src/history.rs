//! Doctor history: save health snapshots and show trends ("2 new warnings, 1.2 GB less free").
//!
//! Snapshots are plain JSON files in `data_dir/History/`. Only `broom history --record`
//! (or the save key in the History tool) writes one; doctor scans stay read-only.

use crate::doctor::{Report, Severity};
use crate::util;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DiskFree {
    pub mount: String,
    pub free: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SnapFinding {
    pub severity: String,
    pub area: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub time: String,
    pub time_unix: i64,
    pub score: u32,
    pub critical: usize,
    pub warning: usize,
    pub advice: usize,
    pub ok: usize,
    #[serde(default)]
    pub disks: Vec<DiskFree>,
    #[serde(default)]
    pub findings: Vec<SnapFinding>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct Trend {
    pub from_time: String,
    pub to_time: String,
    pub score_delta: i64,
    pub critical_delta: i64,
    pub warning_delta: i64,
    pub new_warnings: Vec<String>,
    pub resolved_warnings: Vec<String>,
    pub disk_deltas: Vec<(String, i64)>,
}

impl Trend {
    /// One short sentence, e.g. "since 2026-12-24: score +4, 2 new warnings, 1.2 GB less free".
    pub fn summary(&self) -> String {
        let mut parts = vec![format!("score {:+}", self.score_delta)];
        if !self.new_warnings.is_empty() {
            parts.push(format!("{} new warning(s)", self.new_warnings.len()));
        }
        if !self.resolved_warnings.is_empty() {
            parts.push(format!("{} resolved", self.resolved_warnings.len()));
        }
        for (mount, delta) in &self.disk_deltas {
            if *delta != 0 {
                let word = if *delta < 0 { "less" } else { "more" };
                parts.push(format!("{} {word} free on {mount}", util::fmt_size(delta.unsigned_abs())));
            }
        }
        format!("since {}: {}", self.from_time, parts.join(", "))
    }
}

/// Build a snapshot from a scan report. `now_unix` is passed in so the function is pure.
pub fn from_report(r: &Report, disks: Vec<DiskFree>, now_unix: i64) -> Snapshot {
    let count = |s: Severity| r.findings.iter().filter(|f| f.severity == s).count();
    let mut findings: Vec<SnapFinding> = r
        .findings
        .iter()
        .filter(|f| matches!(f.severity, Severity::Critical | Severity::Warning | Severity::Advice))
        .map(|f| SnapFinding { severity: f.severity.label().to_string(), area: f.area.to_string(), title: f.title.clone() })
        .collect();
    findings.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.title.cmp(&b.title)));
    Snapshot {
        time: chrono::DateTime::from_timestamp(now_unix, 0)
            .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default(),
        time_unix: now_unix,
        score: r.score,
        critical: count(Severity::Critical),
        warning: count(Severity::Warning),
        advice: count(Severity::Advice),
        ok: count(Severity::Ok),
        disks,
        findings,
    }
}

fn dir() -> PathBuf {
    util::sub_dir("History")
}

/// Scan the machine now and save a snapshot.
pub fn record() -> Result<Snapshot, String> {
    if util::fs::dry() {
        return Err("dry run: snapshot not saved".into());
    }
    let r = crate::doctor::scan();
    let disks: Vec<DiskFree> =
        util::sys::disks().into_iter().map(|d| DiskFree { mount: d.mount.display().to_string(), free: d.free, total: d.total }).collect();
    let now = chrono::Local::now().timestamp();
    let snap = from_report(&r, disks, now);
    let path = dir().join(format!("doctor-{now}.json"));
    let body = serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?;
    std::fs::write(&path, body + "\n").map_err(|e| format!("could not write {}: {e}", path.display()))?;
    util::log(format!("history snapshot recorded: score {}", snap.score));
    Ok(snap)
}

/// All saved snapshots, oldest first.
pub fn list() -> Vec<Snapshot> {
    let mut v: Vec<Snapshot> = std::fs::read_dir(dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().to_string();
                    n.starts_with("doctor-") && n.ends_with(".json")
                })
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|s| serde_json::from_str::<Snapshot>(&s).ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|s| s.time_unix);
    v
}

fn warn_keys(s: &Snapshot) -> Vec<String> {
    let mut v: Vec<String> = s
        .findings
        .iter()
        .filter(|f| f.severity == "CRITICAL" || f.severity == "WARNING")
        .map(|f| format!("[{}] {}: {}", if f.severity == "CRITICAL" { "CRITICAL" } else { "WARNING" }, f.area, f.title))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Compare two snapshots. Pure.
pub fn diff(older: &Snapshot, newer: &Snapshot) -> Trend {
    let old = warn_keys(older);
    let new = warn_keys(newer);
    let mut disk_deltas = Vec::new();
    for d in &newer.disks {
        if let Some(o) = older.disks.iter().find(|x| x.mount == d.mount) {
            disk_deltas.push((d.mount.clone(), d.free as i64 - o.free as i64));
        }
    }
    Trend {
        from_time: older.time.clone(),
        to_time: newer.time.clone(),
        score_delta: newer.score as i64 - older.score as i64,
        critical_delta: newer.critical as i64 - older.critical as i64,
        warning_delta: newer.warning as i64 - older.warning as i64,
        new_warnings: new.iter().filter(|k| !old.contains(k)).cloned().collect(),
        resolved_warnings: old.iter().filter(|k| !new.contains(k)).cloned().collect(),
        disk_deltas,
    }
}

/// Index of the snapshot to compare the newest one with: the latest one that is at least
/// `days` old, otherwise the oldest available. None when fewer than two snapshots exist.
pub fn baseline_index(snaps: &[Snapshot], days: i64, now_unix: i64) -> Option<usize> {
    if snaps.len() < 2 {
        return None;
    }
    let cutoff = now_unix - days.max(1) * 86_400;
    let latest = snaps.len() - 1;
    let mut pick = None;
    for (i, s) in snaps.iter().enumerate().take(latest) {
        if s.time_unix <= cutoff {
            pick = Some(i);
        }
    }
    Some(pick.unwrap_or(0))
}

/// Trend of the newest snapshot against the baseline (default: 7 days back).
pub fn trend_for(snaps: &[Snapshot], days: i64, now_unix: i64) -> Option<Trend> {
    let bi = baseline_index(snaps, days, now_unix)?;
    let newest = snaps.last()?;
    Some(diff(&snaps[bi], newest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::{Finding, Hardware};

    fn snap(time_unix: i64, score: u32, free: u64, warnings: &[&str]) -> Snapshot {
        Snapshot {
            time: format!("t{time_unix}"),
            time_unix,
            score,
            critical: 0,
            warning: warnings.len(),
            advice: 0,
            ok: 1,
            disks: vec![DiskFree { mount: "/".into(), free, total: 100 << 30 }],
            findings: warnings
                .iter()
                .map(|w| SnapFinding { severity: "WARNING".into(), area: "Storage".into(), title: w.to_string() })
                .collect(),
        }
    }

    #[test]
    fn diff_reports_new_and_resolved_warnings_and_disk_delta() {
        let old = snap(1000, 80, 10 << 30, &["Disk low", "Old issue"]);
        let new = snap(2000, 86, 8 << 30, &["Disk low", "New issue"]);
        let t = diff(&old, &new);
        assert_eq!(t.score_delta, 6);
        assert_eq!(t.new_warnings, vec!["[WARNING] Storage: New issue".to_string()]);
        assert_eq!(t.resolved_warnings, vec!["[WARNING] Storage: Old issue".to_string()]);
        assert_eq!(t.disk_deltas, vec![("/".to_string(), -(2i64 << 30))]);
        let s = t.summary();
        assert!(s.contains("score +6"));
        assert!(s.contains("1 new warning(s)"));
        assert!(s.contains("less free on /"));
        let same = diff(&old, &old);
        assert_eq!(same.score_delta, 0);
        assert!(same.new_warnings.is_empty());
    }

    #[test]
    fn baseline_prefers_a_week_old_snapshot_else_the_oldest() {
        let day = 86_400;
        let now = 10 * day;
        let snaps = vec![snap(day, 70, 1, &[]), snap(5 * day, 75, 1, &[]), snap(9 * day, 80, 1, &[]), snap(now, 82, 1, &[])];
        assert_eq!(baseline_index(&snaps, 7, now), Some(0), "only the first is at least 7 days old");
        let snaps2 = vec![snap(now - 2 * day, 1, 1, &[]), snap(now, 2, 1, &[])];
        assert_eq!(baseline_index(&snaps2, 7, now), Some(0), "falls back to the oldest");
        assert_eq!(baseline_index(&snaps2[..1], 7, now), None, "need two snapshots");
        let t = trend_for(&snaps, 7, now).unwrap();
        assert_eq!(t.score_delta, 12);
    }

    #[test]
    fn from_report_counts_findings_and_record_roundtrip() {
        let r = Report {
            hardware: Hardware::default(),
            findings: vec![
                Finding::new("Storage", Severity::Critical, "Bad", "x"),
                Finding::new("Storage", Severity::Warning, "Meh", "y"),
                Finding::new("Memory", Severity::Advice, "Tip", "z"),
                Finding::new("Security", Severity::Ok, "Fine", "w"),
            ],
            security: Default::default(),
            score: 77,
        };
        let s = from_report(&r, vec![DiskFree { mount: "/".into(), free: 5, total: 10 }], 1_000);
        assert_eq!((s.critical, s.warning, s.advice, s.ok), (1, 1, 1, 1));
        assert_eq!(s.score, 77);
        assert_eq!(s.findings.len(), 3, "OK findings are not stored as issues");

        let base = std::env::temp_dir().join(format!("broom-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        let p = base.join("History");
        std::fs::create_dir_all(&p).unwrap();
        let a = snap(100, 70, 1, &["a"]);
        let b = snap(200, 75, 2, &["b"]);
        std::fs::write(p.join("doctor-100.json"), serde_json::to_string(&a).unwrap()).unwrap();
        std::fs::write(p.join("doctor-200.json"), serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(list(), vec![a, b], "oldest first");
        let _ = std::fs::remove_dir_all(&base);
    }
}
