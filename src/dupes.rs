//! Duplicate finder: groups files with identical content by size and SHA-256.
//!
//! Read-only scan. Suggested extra copies are only moved into quarantine after review and
//! confirmation, so a false positive can always be put back.

use crate::util::fs as bfs;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DupGroup {
    pub size: u64,
    pub hash: String,
    /// Sorted by path; the first entry is the copy Broom suggests to keep.
    pub files: Vec<PathBuf>,
}

impl DupGroup {
    /// All copies except the first (suggested keep).
    pub fn extras(&self) -> Vec<PathBuf> {
        self.files.iter().skip(1).cloned().collect()
    }
    pub fn wasted(&self) -> u64 {
        self.size.saturating_mul((self.files.len() as u64).saturating_sub(1))
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct QuarantineSummary {
    pub qdir: PathBuf,
    pub moved: usize,
    pub bytes: u64,
    pub failed: Vec<String>,
}

/// Find duplicate files below the given roots. Sizes are compared first, then the full
/// content hash, so files are only read fully when another file has the same size.
pub fn find_duplicates(roots: &[PathBuf], min_bytes: u64) -> Vec<DupGroup> {
    let mut by_size: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    for root in roots {
        let Ok(md) = std::fs::symlink_metadata(root) else { continue };
        if bfs::is_link(&md) {
            continue;
        }
        if md.is_file() {
            if md.len() >= min_bytes {
                by_size.entry(md.len()).or_default().push(root.clone());
            }
            continue;
        }
        bfs::walk_files(root, &bfs::Walk::all(), &mut |p, m| {
            if m.len() >= min_bytes {
                by_size.entry(m.len()).or_default().push(p.to_path_buf());
            }
        });
    }
    let mut groups = Vec::new();
    for (size, mut paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        paths.sort();
        paths.dedup();
        let mut by_hash: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for p in paths {
            if let Ok(h) = crate::hash::sha256_file(&p) {
                by_hash.entry(crate::hash::hex(&h)).or_default().push(p);
            }
        }
        for (hash, files) in by_hash {
            if files.len() >= 2 {
                groups.push(DupGroup { size, hash, files });
            }
        }
    }
    groups.sort_by(|a, b| b.wasted().cmp(&a.wasted()).then(a.hash.cmp(&b.hash)));
    groups
}

/// Move the extra copies of the selected groups into quarantine. The first copy of each
/// group (suggested keep) is never touched.
pub fn quarantine_extras(groups: &[DupGroup]) -> QuarantineSummary {
    let qdir = bfs::quarantine_dir("duplicates");
    let mut sum = QuarantineSummary { qdir: qdir.clone(), ..Default::default() };
    for g in groups {
        for p in g.extras() {
            match bfs::quarantine_any(&p, &qdir) {
                Some(e) => {
                    sum.moved += 1;
                    sum.bytes += e.bytes;
                }
                None => sum.failed.push(p.display().to_string()),
            }
        }
    }
    sum
}

/// Root folder for a scan when the user gave none: the home folder.
pub fn default_roots() -> Vec<PathBuf> {
    vec![crate::util::home()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-dupes-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn groups_identical_files_by_content_not_by_name() {
        let base = temp("find");
        std::fs::create_dir_all(base.join("a")).unwrap();
        std::fs::create_dir_all(base.join("b")).unwrap();
        let payload = vec![b'z'; 8192];
        std::fs::write(base.join("a/one.bin"), &payload).unwrap();
        std::fs::write(base.join("b/two.bin"), &payload).unwrap();
        std::fs::write(base.join("a/three.bin"), vec![b'z'; 8190]).unwrap();
        std::fs::write(base.join("a/three2.bin"), vec![b'z'; 8190]).unwrap();
        std::fs::write(base.join("unique.bin"), b"unique").unwrap();

        let groups = find_duplicates(&[base.clone()], 0);
        assert_eq!(groups.len(), 2, "two different contents: {groups:?}");
        let g = groups.iter().find(|g| g.files.len() == 2 && g.size == 8192).unwrap();
        assert_eq!(g.files, vec![base.join("a/one.bin"), base.join("b/two.bin")]);
        assert_eq!(g.extras(), vec![base.join("b/two.bin")]);
        assert_eq!(g.wasted(), 8192);
        assert_eq!(g.hash.len(), 64);
        assert!(groups.iter().all(|g| g.files.len() >= 2));
        // min size filters smaller groups
        let filtered = find_duplicates(&[base.clone()], 8000);
        assert!(filtered.iter().all(|g| g.size >= 8000));
        assert!(find_duplicates(&[base.join("missing")], 0).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn min_size_and_single_files_are_handled() {
        let base = temp("min");
        let p = base.join("file.bin");
        std::fs::write(&p, b"same").unwrap();
        // a single root file cannot have a duplicate in the same list
        assert!(find_duplicates(&[p.clone()], 0).is_empty());
        std::fs::write(base.join("copy.bin"), b"same").unwrap();
        let groups = find_duplicates(&[base.clone()], 5);
        assert!(groups.is_empty(), "file is smaller than min_bytes");
        let groups = find_duplicates(&[base.clone()], 4);
        assert_eq!(groups.len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quarantine_extras_keeps_the_first_copy_and_is_restorable() {
        let base = temp("quarantine");
        std::env::set_var("BROOM_DATA_DIR", base.join("data"));
        let a = base.join("scan/a/x.bin");
        let b = base.join("scan/b/x-copy.bin");
        std::fs::create_dir_all(a.parent().unwrap()).unwrap();
        std::fs::create_dir_all(b.parent().unwrap()).unwrap();
        std::fs::write(&a, b"duplicate-content").unwrap();
        std::fs::write(&b, b"duplicate-content").unwrap();
        let groups = find_duplicates(&[base.join("scan")], 0);
        assert_eq!(groups.len(), 1);
        let sum = quarantine_extras(&groups);
        assert_eq!(sum.moved, 1);
        assert!(a.exists(), "kept copy stays");
        assert!(!b.exists(), "extra copy is moved to quarantine");
        let sets = crate::backups::list_quarantine();
        assert_eq!(sets.len(), 1);
        assert_eq!(bfs::restore_quarantine(&sets[0].path), 1);
        assert!(b.exists(), "extra copy can be restored");
        let _ = std::fs::remove_dir_all(&base);
    }
}
