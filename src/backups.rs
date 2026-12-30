//! Backup and quarantine folders in the data directory.
//!
//! Shared by the Backups tab and `broom backups ...`. Every set is a timestamped folder
//! (`YYYYMMDD-HHMMSS-label`) below `Quarantine/` or `Backups/`.

use crate::util::{self, fs as bfs};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Set {
    pub path: PathBuf,
    pub name: String,
    pub count: usize,
    pub bytes: u64,
}

/// List the timestamped folders below `data_dir/<dir>`, newest first.
pub fn list(dir: &str) -> Vec<Set> {
    let base = util::sub_dir(dir);
    let mut v: Vec<Set> = std::fs::read_dir(&base)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| {
                    let p = e.path();
                    Set {
                        name: e.file_name().to_string_lossy().to_string(),
                        count: std::fs::read_dir(&p).map(|r| r.count()).unwrap_or(0),
                        bytes: bfs::size_of(&p),
                        path: p,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

pub fn list_quarantine() -> Vec<Set> {
    list("Quarantine")
}

/// Find a set by exact folder name or unambiguous prefix (case-insensitive).
pub fn resolve<'a>(sets: &'a [Set], key: &str) -> Result<&'a Set, String> {
    let k = key.trim();
    if k.is_empty() {
        return Err("no quarantine set given".into());
    }
    if let Some(s) = sets.iter().find(|s| s.name.eq_ignore_ascii_case(k)) {
        return Ok(s);
    }
    let hits: Vec<&Set> = sets.iter().filter(|s| s.name.to_lowercase().starts_with(&k.to_lowercase())).collect();
    match hits.len() {
        0 => Err(format!("no quarantine set matches '{key}'")),
        1 => Ok(hits[0]),
        n => Err(format!("'{key}' matches {n} sets - give more characters")),
    }
}

/// `20261004-153012-label` -> `2026-10-04 15:30  label`.
pub fn pretty(name: &str) -> String {
    if name.len() >= 15 && name.as_bytes()[8] == b'-' {
        let (d, t) = (&name[..8], &name[9..13]);
        let rest = name.get(16..).unwrap_or("").trim_start_matches('-');
        format!("{}-{}-{} {}:{}  {}", &d[..4], &d[4..6], &d[6..], &t[..2], &t[2..], rest)
    } else {
        name.to_string()
    }
}

/// Delete a quarantine set for good. Uses the safe tree deletion (no link following)
/// and respects dry run.
pub fn purge(set: &Set) -> Result<(), String> {
    if bfs::dry() {
        return Ok(());
    }
    let qroot = util::sub_dir("Quarantine");
    if set.path.parent() != Some(qroot.as_path()) {
        return Err(format!("refusing to delete outside the quarantine folder: {}", set.path.display()));
    }
    let freed = bfs::remove_dir_all_safe(&set.path);
    if set.path.exists() {
        Err(format!("could not remove {} ({} file(s) left)", set.name, set.count.saturating_sub(freed.files as usize)))
    } else {
        util::log(format!("quarantine purge {}", set.name));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-backups-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        base
    }

    #[test]
    fn lists_quarantine_sets_newest_first() {
        let base = temp_data("list");
        let qroot = base.join("Quarantine");
        for (name, files) in [("20260101-100000-old", 1), ("20260102-100000-new", 2)] {
            let d = qroot.join(name);
            fs::create_dir_all(&d).unwrap();
            for i in 0..files {
                fs::write(d.join(format!("{i:04}-f.bin")), b"data").unwrap();
            }
        }
        let sets = list_quarantine();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].name, "20260102-100000-new");
        assert_eq!(sets[0].count, 2);
        assert_eq!(sets[0].bytes, 8);
        assert_eq!(pretty(&sets[0].name), "2026-01-02 10:00  new");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_accepts_exact_and_unique_prefix_only() {
        let sets: Vec<Set> = ["20260101-100000-alpha", "20260101-110000-alpine", "20260102-100000-beta"]
            .iter()
            .map(|n| Set { path: PathBuf::from(n), name: n.to_string(), count: 1, bytes: 1 })
            .collect();
        assert_eq!(resolve(&sets, "20260102-100000-beta").unwrap().name, "20260102-100000-beta");
        assert_eq!(resolve(&sets, "20260102").unwrap().name, "20260102-100000-beta");
        assert!(resolve(&sets, "").is_err());
        assert!(resolve(&sets, "nope").is_err());
        assert!(resolve(&sets, "20260101").is_err(), "ambiguous prefix must be rejected");
    }

    #[test]
    fn restore_then_purge_quarantine_set() {
        let base = temp_data("restore");
        let target = base.join("leftover.txt");
        fs::write(&target, b"important").unwrap();
        let qdir = bfs::quarantine_dir("test app");
        bfs::quarantine(&target, &qdir).unwrap();
        assert!(!target.exists());
        let sets = list_quarantine();
        assert_eq!(sets.len(), 1);
        let set = resolve(&sets, &sets[0].name[..8]).unwrap();
        assert_eq!(bfs::restore_quarantine(&set.path), 1);
        assert_eq!(fs::read(&target).unwrap(), b"important");
        assert!(list_quarantine().is_empty(), "restored set is cleaned up");
        // purge removes a set completely
        let q2 = bfs::quarantine_dir("second app");
        fs::create_dir_all(&q2).unwrap();
        fs::write(q2.join("0000-a.bin"), b"junk").unwrap();
        let sets = list_quarantine();
        assert_eq!(sets.len(), 1);
        purge(&sets[0]).unwrap();
        assert!(list_quarantine().is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn purge_refuses_paths_outside_quarantine() {
        let base = temp_data("outside");
        let victim = base.join("elsewhere");
        fs::create_dir_all(&victim).unwrap();
        fs::write(victim.join("keep.txt"), b"x").unwrap();
        let fake = Set { path: victim.clone(), name: "fake".into(), count: 1, bytes: 1 };
        assert!(purge(&fake).is_err());
        assert!(victim.join("keep.txt").exists());
        let _ = fs::remove_dir_all(&base);
    }
}
