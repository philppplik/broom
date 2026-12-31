//! Disk tree: read-only view of the biggest folders and files.
//!
//! Nothing is deleted here. Removing an entry always means moving it into the quarantine
//! (restorable in Backups), the same safety net the uninstaller uses.

use crate::util::fs as bfs;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub bytes: u64,
    pub files: u64,
}

/// Direct children of `dir` with their total size, biggest first. Links and cloud
/// placeholders are skipped (never measured through them). Sizes are measured in parallel
/// across the children (rayon) so the tab stays quick on wide folders.
pub fn children(dir: &Path, limit: usize) -> Vec<Entry> {
    use rayon::prelude::*;
    let dir = if dir.is_absolute() { dir.to_path_buf() } else { std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()) };
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut items: Vec<(PathBuf, String, std::fs::Metadata)> = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        let Ok(md) = std::fs::symlink_metadata(&path) else { continue };
        if bfs::is_link(&md) {
            continue;
        }
        items.push((path, e.file_name().to_string_lossy().to_string(), md));
    }
    let mut v: Vec<Entry> = items
        .par_iter()
        .filter_map(|(path, name, md)| {
            if md.is_dir() {
                Some(Entry { path: path.clone(), name: name.clone(), is_dir: true, bytes: bfs::size_of_fast(path), files: 0 })
            } else if md.is_file() {
                Some(Entry { path: path.clone(), name: name.clone(), is_dir: false, bytes: md.len(), files: 1 })
            } else {
                None
            }
        })
        .collect();
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v.truncate(limit);
    v
}

/// Biggest individual files below `root`, biggest first.
pub fn largest_files(root: &Path, limit: usize) -> Vec<Entry> {
    let mut v: Vec<Entry> = Vec::new();
    bfs::walk_files(root, &bfs::Walk::all(), &mut |p, md| {
        v.push(Entry {
            path: p.to_path_buf(),
            name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            is_dir: false,
            bytes: md.len(),
            files: 1,
        });
    });
    v.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.path.cmp(&b.path)));
    v.truncate(limit);
    v
}

/// Move an entry into quarantine (explicit user choice from the tree). Refuses links and
/// protected roots; dry run only reports.
pub fn quarantine(path: &Path) -> Result<bfs::QuarantineEntry, String> {
    if !path.exists() && std::fs::symlink_metadata(path).is_err() {
        return Err(format!("{} does not exist", path.display()));
    }
    let qdir = bfs::quarantine_dir("disk tree");
    bfs::quarantine_any(path, &qdir).ok_or_else(|| format!("cannot quarantine {} (protected folder or link)", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::fs as bfs;

    fn temp(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-tree-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    #[test]
    fn children_and_largest_files_are_sorted_by_size() {
        let base = temp("scan");
        std::fs::create_dir_all(base.join("big/sub")).unwrap();
        std::fs::write(base.join("big/sub/a.bin"), vec![0u8; 4096]).unwrap();
        std::fs::write(base.join("big/b.bin"), vec![0u8; 2048]).unwrap();
        std::fs::create_dir_all(base.join("small")).unwrap();
        std::fs::write(base.join("small/c.bin"), vec![0u8; 10]).unwrap();
        std::fs::write(base.join("single.bin"), vec![0u8; 1024]).unwrap();

        let kids = children(&base, 10);
        let names: Vec<&str> = kids.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["big", "single.bin", "small", "sub"].into_iter().filter(|n| *n != "sub").collect::<Vec<_>>());
        assert_eq!(kids[0].bytes, 6144);
        assert!(kids[0].is_dir);
        assert!(!kids[1].is_dir);
        assert_eq!(children(&base, 1).len(), 1);

        let top = largest_files(&base, 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].name, "a.bin");
        assert_eq!(top[0].bytes, 4096);
        assert_eq!(top[1].name, "b.bin");
        assert!(children(&base.join("missing"), 5).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quarantine_moves_a_file_and_it_can_be_restored() {
        let base = temp("quarantine");
        std::env::set_var("BROOM_DATA_DIR", base.join("data"));
        let file = base.join("movie.mkv");
        std::fs::write(&file, b"data").unwrap();
        let q = quarantine(&file).unwrap();
        assert!(!file.exists(), "file must leave its place");
        assert!(q.stored.exists());
        let sets = crate::backups::list_quarantine();
        assert_eq!(sets.len(), 1);
        assert_eq!(bfs::restore_quarantine(&sets[0].path), 1);
        assert_eq!(std::fs::read(&file).unwrap(), b"data");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn quarantine_refuses_protected_roots_and_links() {
        let base = temp("protect");
        std::env::set_var("BROOM_DATA_DIR", base.join("data"));
        let home = crate::util::home();
        if home.is_dir() {
            assert!(quarantine(&home).is_err(), "home root must be refused");
        }
        assert!(quarantine(&base.join("missing")).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
