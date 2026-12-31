//! Disk health trend: wear, temperature, reallocated sectors and power-on hours are stored
//! history and compared on later runs, so a degrading drive warns early.
//!
//! Data comes from Windows storage reliability counters and (on Linux/macOS) `smartctl -j`.
//! Read-only; `--record` only appends a sample to Broom's history file.

use crate::util;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct DiskMetrics {
    pub model: String,
    pub media: String,
    pub health: String,
    /// percentage of rated endurance used (0-100)
    pub wear_pct: Option<u64>,
    pub temp_c: Option<u64>,
    /// ATA attribute 5 (reallocated sectors)
    pub reallocated: Option<u64>,
    /// NVMe media errors
    pub media_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SmartSnapshot {
    pub time: String,
    pub time_unix: i64,
    pub disks: Vec<DiskMetrics>,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct DiskTrend {
    pub model: String,
    pub wear_first: Option<u64>,
    pub wear_last: Option<u64>,
    pub wear_delta: i64,
    pub reallocated_delta: i64,
    pub temp_c: Option<u64>,
    pub warnings: Vec<String>,
}

fn history_path() -> PathBuf {
    util::data_dir().join("smart-history.json")
}

pub fn load_history() -> Vec<SmartSnapshot> {
    std::fs::read_to_string(history_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_history(h: &[SmartSnapshot]) -> Result<(), String> {
    let body = serde_json::to_string_pretty(h).map_err(|e| e.to_string())?;
    std::fs::write(history_path(), body + "\n").map_err(|e| format!("could not save SMART history: {e}"))
}

pub fn record_now() -> Result<SmartSnapshot, String> {
    if util::fs::dry() {
        return Err("dry run: SMART sample not saved".into());
    }
    let disks = collect();
    let now = chrono::Local::now().timestamp();
    let snap = SmartSnapshot { time: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), time_unix: now, disks };
    let mut h = load_history();
    h.push(snap.clone());
    if h.len() > 500 {
        let drop = h.len() - 500;
        h.drain(..drop);
    }
    save_history(&h)?;
    Ok(snap)
}

// ---------------------------------------------------------------- smartctl JSON

/// Parse `smartctl -j -a` output for NVMe or ATA drives.
pub fn parse_smartctl_json(json: &str) -> Option<DiskMetrics> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let model = ["model_name", "model_family"]
        .iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()))
        .or_else(|| v.pointer("/device/model_name").and_then(|x| x.as_str()))
        .unwrap_or("disk")
        .trim()
        .to_string();
    let mut m = DiskMetrics { model, ..Default::default() };
    if let Some(passed) = v.pointer("/smart_status/passed").and_then(|x| x.as_bool()) {
        m.health = if passed { "Healthy".into() } else { "Failed".into() };
    }
    if let Some(n) = v.get("nvme_smart_health_information_log") {
        m.media = "NVMe".into();
        m.wear_pct = n.get("percentage_used").and_then(|x| x.as_u64());
        m.temp_c = n.get("temperature").and_then(|x| x.as_u64());
        m.power_on_hours = n.get("power_on_hours").and_then(|x| x.as_u64());
        m.media_errors = n.get("media_errors").and_then(|x| x.as_u64());
    }
    if m.temp_c.is_none() {
        m.temp_c = v.pointer("/temperature/current").and_then(|x| x.as_u64());
    }
    if m.power_on_hours.is_none() {
        m.power_on_hours = v.pointer("/power_on_time/hours").and_then(|x| x.as_u64());
    }
    if let Some(table) = v.pointer("/ata_smart_attributes/table").and_then(|x| x.as_array()) {
        for a in table {
            let id = a.get("id").and_then(|x| x.as_u64());
            let raw = a.pointer("/raw/value").and_then(|x| x.as_u64()).or_else(|| a.get("raw").and_then(|x| x.as_u64()));
            match (id, raw) {
                (Some(5), Some(val)) => m.reallocated = Some(val),
                (Some(9), Some(val)) if m.power_on_hours.is_none() => m.power_on_hours = Some(val),
                _ => {}
            }
        }
    }
    if m.media.is_empty() && v.get("rotation_rate").is_some() {
        m.media = if v.get("rotation_rate").and_then(|x| x.as_u64()) == Some(0) { "SSD".into() } else { "HDD".into() };
    }
    Some(m)
}

/// Parse `smartctl --scan` output: lines starting with `/dev/...`.
pub fn parse_smartctl_scan(out: &str) -> Vec<String> {
    let mut v = Vec::new();
    for line in out.lines() {
        let l = line.trim();
        if l.starts_with("/dev/") {
            if let Some(dev) = l.split_whitespace().next() {
                if !v.iter().any(|x| x == dev) {
                    v.push(dev.to_string());
                }
            }
        }
    }
    v
}

// ---------------------------------------------------------------- Windows PS

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
struct WinSmart {
    model: String,
    media: String,
    health: String,
    wear: Option<u64>,
    temp: Option<u64>,
    power_on: Option<u64>,
    read_errors: Option<u64>,
    write_errors: Option<u64>,
}

/// Parse the JSON array/object from the Windows reliability counter query.
pub fn parse_windows_smart_json(out: &str) -> Vec<DiskMetrics> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) else { return Vec::new() };
    let arr = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => return Vec::new(),
    };
    arr.iter()
        .filter_map(|x| serde_json::from_value::<WinSmart>(x.clone()).ok())
        .filter(|r| !r.model.is_empty() || r.wear.is_some() || r.temp.is_some())
        .map(|r| DiskMetrics {
            model: r.model,
            media: r.media,
            health: r.health,
            wear_pct: r.wear,
            temp_c: r.temp,
            reallocated: None,
            media_errors: None,
            power_on_hours: r.power_on,
            read_errors: r.read_errors,
            write_errors: r.write_errors,
        })
        .collect()
}

// ---------------------------------------------------------------- live collect

pub fn collect() -> Vec<DiskMetrics> {
    #[cfg(windows)]
    {
        let script = r#"$ErrorActionPreference='SilentlyContinue';
$a=@(Get-PhysicalDisk | ForEach-Object {
  $rc=$_|Get-StorageReliabilityCounter;
  [pscustomobject]@{
    Model=[string]$_.FriendlyName; Media=[string]$_.MediaType; Health=[string]$_.HealthStatus;
    Wear=$(if($rc.Wear -ne $null){[int]$rc.Wear}else{$null});
    Temp=$(if($rc.Temperature){[int]$rc.Temperature}else{$null});
    PowerOn=$(if($rc.PowerOnHours){[int64]$rc.PowerOnHours}else{$null});
    ReadErrors=$(if($rc.ReadErrorsTotal -ne $null){[int64]$rc.ReadErrorsTotal}else{$null});
    WriteErrors=$(if($rc.WriteErrorsTotal -ne $null){[int64]$rc.WriteErrorsTotal}else{$null})
  }
});
[Console]::Out.Write((ConvertTo-Json -Compress -Depth 3 -InputObject @($a)))"#;
        let v = util::ps(script).map(|o| parse_windows_smart_json(&o)).unwrap_or_default();
        if !v.is_empty() {
            return v;
        }
    }
    #[cfg(unix)]
    {
        if util::has_cmd("smartctl") {
            let scan = util::run("smartctl", &["--scan"]).unwrap_or_default();
            let mut v = Vec::new();
            for dev in parse_smartctl_scan(&scan) {
                if let Ok(out) = util::run("smartctl", &["-j", "-a", &dev]) {
                    if let Some(m) = parse_smartctl_json(&out) {
                        v.push(m);
                    }
                }
            }
            if !v.is_empty() {
                return v;
            }
        }
    }
    // Fallback: whatever the doctor already knows about the physical disks.
    crate::doctor::hardware()
        .disks
        .into_iter()
        .map(|d| DiskMetrics {
            model: d.model,
            media: d.media,
            health: d.health,
            wear_pct: d.wear,
            temp_c: d.temperature,
            ..Default::default()
        })
        .collect()
}

// ---------------------------------------------------------------- warnings

/// Warnings when the current values got worse than the previous sample. Pure.
pub fn evaluate(prev: &DiskMetrics, cur: &DiskMetrics) -> Vec<String> {
    let mut w = Vec::new();
    if let (Some(a), Some(b)) = (prev.wear_pct, cur.wear_pct) {
        if b >= a && b - a >= 3 {
            w.push(format!("{}: wear rose from {a}% to {b}% (+{})", cur.model, b - a));
        }
    }
    if let (Some(a), Some(b)) = (prev.reallocated, cur.reallocated) {
        if b > a {
            w.push(format!("{}: reallocated sectors rose from {a} to {b}", cur.model));
        }
    }
    if let (Some(a), Some(b)) = (prev.media_errors, cur.media_errors) {
        if b > a {
            w.push(format!("{}: media errors rose from {a} to {b}", cur.model));
        }
    }
    if cur.temp_c.is_some_and(|t| t >= 65) {
        w.push(format!("{}: hot at {} °C", cur.model, cur.temp_c.unwrap_or(0)));
    }
    let bad = |h: &str| {
        let h = h.to_lowercase();
        !h.is_empty() && !["healthy", "ok", "passed", "verified"].contains(&h.as_str())
    };
    if cur.health.eq_ignore_ascii_case("failed") {
        w.push(format!("{}: drive reports FAILED", cur.model));
    } else if bad(&cur.health) && !bad(&prev.health) {
        w.push(format!("{}: drive health changed to '{}'", cur.model, cur.health));
    }
    w
}

/// Trend rows for the current disks, compared with the oldest stored sample of each model.
pub fn build_trends(history: &[SmartSnapshot], now: &[DiskMetrics]) -> Vec<DiskTrend> {
    now.iter()
        .map(|cur| {
            let first = history.iter().flat_map(|s| s.disks.iter()).find(|d| d.model == cur.model);
            let mut warnings = Vec::new();
            if let Some(f) = first {
                warnings.extend(evaluate(f, cur));
            } else if cur.temp_c.is_some_and(|t| t >= 65) || cur.health.to_lowercase() == "failed" {
                warnings.extend(evaluate(&DiskMetrics { model: cur.model.clone(), ..Default::default() }, cur));
            }
            DiskTrend {
                model: cur.model.clone(),
                wear_first: first.and_then(|d| d.wear_pct),
                wear_last: cur.wear_pct,
                wear_delta: match (first.and_then(|d| d.wear_pct), cur.wear_pct) {
                    (Some(a), Some(b)) => b as i64 - a as i64,
                    _ => 0,
                },
                reallocated_delta: match (first.and_then(|d| d.reallocated), cur.reallocated) {
                    (Some(a), Some(b)) => b as i64 - a as i64,
                    _ => 0,
                },
                temp_c: cur.temp_c,
                warnings,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvme_json_is_parsed() {
        let json = r#"{
          "model_name": "Samsung SSD 990 PRO 1TB",
          "smart_status": {"passed": true},
          "nvme_smart_health_information_log": {"percentage_used": 7, "temperature": 38, "power_on_hours": 1234, "media_errors": 0}
        }"#;
        let m = parse_smartctl_json(json).unwrap();
        assert_eq!(m.model, "Samsung SSD 990 PRO 1TB");
        assert_eq!(m.media, "NVMe");
        assert_eq!(m.health, "Healthy");
        assert_eq!(m.wear_pct, Some(7));
        assert_eq!(m.temp_c, Some(38));
        assert_eq!(m.power_on_hours, Some(1234));
        assert_eq!(m.media_errors, Some(0));
    }

    #[test]
    fn ata_json_reads_attributes() {
        let json = r#"{
          "model_name": "WDC WD40EFRX",
          "smart_status": {"passed": false},
          "temperature": {"current": 41},
          "power_on_time": {"hours": 20000},
          "rotation_rate": 5400,
          "ata_smart_attributes": {"table": [
            {"id": 5, "raw": {"value": 12}},
            {"id": 9, "raw": {"value": 20001}}
          ]}
        }"#;
        let m = parse_smartctl_json(json).unwrap();
        assert_eq!(m.health, "Failed");
        assert_eq!(m.media, "HDD");
        assert_eq!(m.reallocated, Some(12));
        assert_eq!(m.power_on_hours, Some(20000));
        assert_eq!(m.temp_c, Some(41));
        assert!(parse_smartctl_json("garbage").is_none());
        assert!(parse_smartctl_json("{}").is_some());
        assert_eq!(
            parse_smartctl_scan("/dev/sda -d scsi # /dev/sda\n/dev/nvme0 -d nvme # x\n/dev/sda -d scsi\n"),
            vec!["/dev/sda", "/dev/nvme0"]
        );
    }

    #[test]
    fn windows_json_is_parsed_leniently() {
        let json = r#"[{"Model":"SK hynix BC711","Media":"SSD","Health":"Healthy","Wear":4,"Temp":40,"PowerOn":812,"ReadErrors":0,"WriteErrors":3}]"#;
        let v = parse_windows_smart_json(json);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].model, "SK hynix BC711");
        assert_eq!(v[0].wear_pct, Some(4));
        assert_eq!(v[0].temp_c, Some(40));
        assert_eq!(v[0].power_on_hours, Some(812));
        assert_eq!(v[0].write_errors, Some(3));
        let one = r#"{"Model":"X","Wear":null,"Temp":41}"#;
        assert_eq!(parse_windows_smart_json(one)[0].temp_c, Some(41));
        assert!(parse_windows_smart_json("nope").is_empty());
    }

    #[test]
    fn evaluate_warns_on_degradation_only() {
        let prev = DiskMetrics {
            model: "SSD".into(),
            health: "Healthy".into(),
            wear_pct: Some(10),
            temp_c: Some(40),
            reallocated: Some(0),
            media_errors: Some(0),
            ..Default::default()
        };
        assert!(evaluate(&prev, &prev).is_empty(), "unchanged drive has no warnings");
        let mut worse = prev.clone();
        worse.wear_pct = Some(13);
        worse.reallocated = Some(4);
        worse.media_errors = Some(2);
        worse.temp_c = Some(70);
        worse.health = "Warning".into();
        let w = evaluate(&prev, &worse);
        assert_eq!(w.len(), 5, "wear, reallocated, media errors, temp, health: {w:?}");
        assert!(w.iter().any(|x| x.contains("wear rose from 10% to 13%")));
        assert!(w.iter().any(|x| x.contains("reallocated sectors rose")));
        assert!(w.iter().any(|x| x.contains("hot at 70")));
        let mut slight = prev.clone();
        slight.wear_pct = Some(12);
        assert!(evaluate(&prev, &slight).is_empty(), "a 2 point rise is normal use");
        let mut failed = DiskMetrics { model: "HDD".into(), health: "Failed".into(), ..Default::default() };
        assert!(evaluate(&DiskMetrics { model: "HDD".into(), ..Default::default() }, &failed).iter().any(|x| x.contains("FAILED")));
        failed.health = "Healthy".into();
        assert!(evaluate(&DiskMetrics { model: "HDD".into(), ..Default::default() }, &failed).is_empty());
    }

    #[test]
    fn trends_compare_with_the_oldest_sample() {
        let old = SmartSnapshot {
            time: "t1".into(),
            time_unix: 1,
            disks: vec![DiskMetrics { model: "SSD".into(), wear_pct: Some(5), reallocated: Some(0), ..Default::default() }],
        };
        let hist = vec![old];
        let now = vec![DiskMetrics {
            model: "SSD".into(),
            wear_pct: Some(9),
            reallocated: Some(1),
            temp_c: Some(40),
            health: "Healthy".into(),
            ..Default::default()
        }];
        let t = build_trends(&hist, &now);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].wear_delta, 4);
        assert_eq!(t[0].reallocated_delta, 1);
        assert!(!t[0].warnings.is_empty());
        // unknown model had no history: no wear warning, temp warning still applies
        let fresh = build_trends(&[], &[DiskMetrics { model: "New".into(), temp_c: Some(70), ..Default::default() }]);
        assert!(fresh[0].warnings.iter().any(|w| w.contains("hot at 70")));
        assert!(fresh[0].warnings.iter().all(|w| !w.contains("wear")));
    }

    #[test]
    fn record_roundtrip_in_temp_data_dir() {
        let base = std::env::temp_dir().join(format!("broom-smart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        assert!(load_history().is_empty());
        let snap = SmartSnapshot { time: "t".into(), time_unix: 5, disks: vec![DiskMetrics { model: "SSD".into(), ..Default::default() }] };
        save_history(&[snap.clone()]).unwrap();
        assert_eq!(load_history(), vec![snap]);
        let _ = std::fs::remove_dir_all(&base);
    }
}
