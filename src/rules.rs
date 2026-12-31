//! Protected paths and custom clean rules (`rules.json`).
//!
//! A rule can only make Broom *more* careful: protected paths are never cleaned, and
//! min-age rules keep files that are younger than N days. Rules never add cleaning.
//! `blocked()` is called for every candidate file before it is deleted (see `util::fs::clear`).

use crate::util;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AgeRule {
    pub path: String,
    pub days: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RuleSet {
    pub format: u32,
    /// Paths that must never be cleaned (folder or file, including everything below).
    pub protected: Vec<String>,
    /// Paths that may only be cleaned when the file is at least `days` days old.
    pub min_age: Vec<AgeRule>,
}

impl Default for RuleSet {
    fn default() -> Self {
        RuleSet { format: FORMAT, protected: Vec::new(), min_age: Vec::new() }
    }
}

struct CacheEntry {
    path: PathBuf,
    stamp: Option<(SystemTime, u64)>,
    rules: RuleSet,
}

static CACHE: Mutex<Option<CacheEntry>> = Mutex::new(None);

pub fn path() -> PathBuf {
    util::data_dir().join("rules.json")
}

fn file_stamp(p: &Path) -> Option<(SystemTime, u64)> {
    let md = std::fs::metadata(p).ok()?;
    let t = md.modified().ok()?;
    Some((t, md.len()))
}

/// Read the rules (cached by path + file stamp). Missing or corrupt files mean: no rules.
pub fn load() -> RuleSet {
    let p = path();
    let stamp = file_stamp(&p);
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = guard.as_ref() {
        if c.path == p && c.stamp == stamp {
            return c.rules.clone();
        }
    }
    let mut rules = if stamp.is_some() {
        std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str::<RuleSet>(&s).ok()).unwrap_or_default()
    } else {
        RuleSet::default()
    };
    rules.format = FORMAT;
    *guard = Some(CacheEntry { path: p, stamp, rules: rules.clone() });
    rules
}

/// Write the rules atomically (temp file + rename). Dry run only reports success.
pub fn save(r: &RuleSet) -> Result<(), String> {
    if crate::util::fs::dry() {
        return Ok(());
    }
    let p = path();
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("could not create {}: {e}", parent.display()))?;
    }
    let mut out = r.clone();
    out.format = FORMAT;
    let body = serde_json::to_string_pretty(&out).map_err(|e| e.to_string())? + "\n";
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("could not write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &p).map_err(|e| format!("could not save rules: {e}"))?;
    // Refresh the cache so the next check sees the new file immediately.
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(CacheEntry { path: p, stamp: file_stamp(&path()), rules: out });
    Ok(())
}

fn home_str() -> String {
    util::home().to_string_lossy().to_string()
}

/// Expand `~` to the home folder and use `/` separators. Does not trim or validate.
fn expand(raw: &str) -> String {
    let s = raw.trim();
    let expanded = if s == "~" {
        home_str()
    } else if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        format!("{}/{}", home_str().trim_end_matches(['/', '\\']), rest)
    } else {
        s.to_string()
    };
    expanded.replace('\\', "/")
}

fn trim_trailing(mut s: String) -> String {
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// Normal form used for matching: expanded, `/` separators, no trailing slash,
/// lowercase on Windows (paths are case-insensitive there).
fn norm(raw: &str) -> String {
    let s = trim_trailing(expand(raw));
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

/// Validate a user-entered path rule and return the stored pattern.
pub fn validate(path: &str) -> Result<String, String> {
    let raw = path.trim();
    if raw.is_empty() {
        return Err("path must not be empty".into());
    }
    let s = expand(raw);
    let t = trim_trailing(s);
    if t.is_empty() || t == "/" || t == "\\" {
        return Err("the filesystem root cannot be used as a rule".into());
    }
    let b = t.as_bytes();
    let drive_root = (b.len() == 2 && b[1] == b':') || (b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/');
    if drive_root {
        return Err("a drive root cannot be used as a rule".into());
    }
    if t.contains('\n') || t.contains('\r') || t.contains('\0') {
        return Err("path must be one line".into());
    }
    Ok(t)
}

fn under(candidate: &str, rule: &str) -> bool {
    if rule.is_empty() {
        return false;
    }
    candidate == rule
        || (candidate.len() > rule.len() && candidate.starts_with(rule) && candidate.as_bytes().get(rule.len()).copied() == Some(b'/'))
}

/// Must this path be left alone? `Some(reason)` means: do not clean it.
/// Protected paths always win. Rules are loaded from `rules.json` (cached by file stamp).
pub fn blocked(path: &Path, now_unix: i64) -> Option<String> {
    let r = load();
    blocked_with(&r, path, now_unix)
}

fn blocked_with(r: &RuleSet, path: &Path, now_unix: i64) -> Option<String> {
    if r.protected.is_empty() && r.min_age.is_empty() {
        return None;
    }
    let cand = norm(&path.to_string_lossy());
    for rule in &r.protected {
        let nr = norm(rule);
        if under(&cand, &nr) {
            return Some(format!("protected path {}", trim_trailing(expand(rule))));
        }
    }
    for age in &r.min_age {
        let nr = norm(&age.path);
        if under(&cand, &nr) {
            let Ok(md) = std::fs::metadata(path) else { continue };
            let Ok(mtime) = md.modified() else { continue };
            let secs = mtime.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            let age_secs = now_unix.saturating_sub(secs);
            let limit = age.days as i64 * 86_400;
            if age_secs < limit {
                let days = age_secs.max(0) as f64 / 86_400.0;
                return Some(format!("younger than {} day(s) (about {:.1} day(s) old)", age.days.max(1), days));
            }
        }
    }
    None
}

/// Add a protected path. Duplicates are ignored.
pub fn add_protected(r: &mut RuleSet, path: &str) -> Result<String, String> {
    let stored = validate(path)?;
    let key = norm(&stored);
    if !r.protected.iter().any(|p| norm(p) == key) {
        r.protected.push(stored.clone());
    }
    Ok(stored)
}

/// Remove a protected path. Returns the removed pattern.
pub fn remove_protected(r: &mut RuleSet, path: &str) -> Option<String> {
    let stored = validate(path).ok().or_else(|| Some(path.trim().to_string()))?;
    let key = norm(&stored);
    let before = r.protected.len();
    r.protected.retain(|p| norm(p) != key);
    (r.protected.len() != before).then_some(stored)
}

/// Add or replace a min-age rule (`days` >= 1).
pub fn add_age(r: &mut RuleSet, path: &str, days: u32) -> Result<String, String> {
    if days == 0 {
        return Err("days must be at least 1".into());
    }
    let stored = validate(path)?;
    let key = norm(&stored);
    r.min_age.retain(|a| norm(&a.path) != key);
    r.min_age.push(AgeRule { path: stored.clone(), days });
    Ok(stored)
}

/// Remove a min-age rule. Returns the removed pattern.
pub fn remove_age(r: &mut RuleSet, path: &str) -> Option<String> {
    let stored = validate(path).ok().or_else(|| Some(path.trim().to_string()))?;
    let key = norm(&stored);
    let before = r.min_age.len();
    r.min_age.retain(|a| norm(&a.path) != key);
    (r.min_age.len() != before).then_some(stored)
}

/// One-line summary.
pub fn summary(r: &RuleSet) -> String {
    format!("{} protected path(s), {} min-age rule(s)", r.protected.len(), r.min_age.len())
}

/// Human-readable list of all rules.
pub fn render_text(r: &RuleSet) -> String {
    let mut s = String::new();
    if r.protected.is_empty() && r.min_age.is_empty() {
        s.push_str("No rules set. Protected paths and min-age rules only restrict cleaning; they never add anything.\n");
        return s;
    }
    s.push_str("Protected paths (never cleaned):\n");
    if r.protected.is_empty() {
        s.push_str("  (none)\n");
    }
    for p in &r.protected {
        s.push_str(&format!("  {}\n", trim_trailing(expand(p))));
    }
    s.push_str("\nMin-age rules (cleaned only when older than N days):\n");
    if r.min_age.is_empty() {
        s.push_str("  (none)\n");
    }
    for a in &r.min_age {
        s.push_str(&format!("  {}  ({} day(s))\n", trim_trailing(expand(&a.path)), a.days));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-rules-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        base
    }

    #[test]
    fn save_load_roundtrip_and_corrupt_fallback() {
        let base = temp_data("roundtrip");
        let mut r = RuleSet::default();
        add_protected(&mut r, "C:\\game data\\").unwrap();
        add_age(&mut r, "/tmp/cache", 7).unwrap();
        save(&r).unwrap();
        assert!(base.join("rules.json").exists());
        let got = load();
        assert_eq!(got.protected, vec!["C:/game data"]);
        assert_eq!(got.min_age, vec![AgeRule { path: "/tmp/cache".into(), days: 7 }]);
        assert!(!base.join("rules.json.tmp").exists());
        // corrupt file -> no rules
        std::fs::write(base.join("rules.json"), "{ nope").unwrap();
        let empty = load();
        assert!(empty.protected.is_empty() && empty.min_age.is_empty());
        // partial file keeps defaults
        std::fs::write(base.join("rules.json"), r#"{"protected":["/keep"]}"#).unwrap();
        let partial = load();
        assert_eq!(partial.protected, vec!["/keep"]);
        assert_eq!(partial.format, FORMAT);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn protected_blocks_path_and_children_but_not_siblings() {
        let base = temp_data("blocked");
        let dir = base.join("x");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let f1 = dir.join("a.tmp");
        let f2 = dir.join("sub/b.tmp");
        let sibling = base.join("xyz/c.tmp");
        std::fs::create_dir_all(sibling.parent().unwrap()).unwrap();
        std::fs::write(&f1, b"a").unwrap();
        std::fs::write(&f2, b"b").unwrap();
        std::fs::write(&sibling, b"c").unwrap();

        let mut r = RuleSet::default();
        add_protected(&mut r, &dir.to_string_lossy()).unwrap();
        save(&r).unwrap();
        let now = 1_800_000_000i64;
        assert!(blocked(&f1, now).is_some(), "the protected path itself must block");
        assert!(blocked(&f2, now).is_some(), "children must block");
        assert!(blocked(&dir, now).is_some());
        assert!(blocked(&sibling, now).is_none(), "a sibling with a similar prefix must not block");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn tilde_and_backslash_normalisation() {
        let base = temp_data("tilde");
        let home = util::home();
        let stored = validate("~\\AppData\\Cache").unwrap();
        let expected = format!("{}/AppData/Cache", home.to_string_lossy().replace('\\', "/"));
        assert_eq!(stored, expected);
        let mut r = RuleSet::default();
        add_protected(&mut r, "~/Documents").unwrap();
        let child = home.join("Documents").join("report.txt");
        assert!(blocked_with(&r, &child, 1_800_000_000).is_some());
        let other = home.join("Documents2").join("x.txt");
        assert!(blocked_with(&r, &other, 1_800_000_000).is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn min_age_blocks_young_and_allows_old_files() {
        let base = temp_data("age");
        let dir = base.join("logs");
        std::fs::create_dir_all(&dir).unwrap();
        let young = dir.join("new.tmp");
        let old = dir.join("old.tmp");
        std::fs::write(&young, b"new").unwrap();
        std::fs::write(&old, b"old").unwrap();
        // age the old file 30 days into the past
        let past = SystemTime::now() - std::time::Duration::from_secs(30 * 86_400);
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(past).unwrap();

        let mut r = RuleSet::default();
        add_age(&mut r, &dir.to_string_lossy(), 7).unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
        assert!(blocked_with(&r, &young, now).is_some(), "young file must be kept");
        assert!(blocked_with(&r, &old, now).is_none(), "old file may be cleaned");
        // protected always wins, even for an old file
        add_protected(&mut r, &old.to_string_lossy()).unwrap();
        assert!(blocked_with(&r, &old, now).is_some());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn helpers_and_validation() {
        let _base = temp_data("helpers");
        let mut r = RuleSet::default();
        assert!(validate("").is_err());
        assert!(validate("   ").is_err());
        assert!(validate("/").is_err());
        assert!(validate("C:/").is_err());
        assert!(validate("C:").is_err());
        assert!(add_age(&mut r, "/tmp/x", 0).is_err());

        let a = add_protected(&mut r, "/tmp/keep").unwrap();
        assert_eq!(a, "/tmp/keep");
        add_protected(&mut r, "/tmp/keep").unwrap();
        assert_eq!(r.protected.len(), 1, "duplicates are ignored");
        assert_eq!(remove_protected(&mut r, "/tmp/keep").as_deref(), Some("/tmp/keep"));
        assert!(remove_protected(&mut r, "/tmp/keep").is_none());

        add_age(&mut r, "/tmp/cache", 3).unwrap();
        add_age(&mut r, "/tmp/cache", 9).unwrap();
        assert_eq!(r.min_age.len(), 1);
        assert_eq!(r.min_age[0].days, 9);
        assert_eq!(remove_age(&mut r, "/tmp/cache").as_deref(), Some("/tmp/cache"));
        assert!(r.min_age.is_empty());

        assert!(render_text(&r).contains("No rules"));
        add_protected(&mut r, "/tmp/keep").unwrap();
        add_age(&mut r, "/tmp/cache", 2).unwrap();
        let txt = render_text(&r);
        assert!(txt.contains("/tmp/keep") && txt.contains("/tmp/cache") && txt.contains("2 day"));
        assert_eq!(summary(&r), "1 protected path(s), 1 min-age rule(s)");
    }

    #[test]
    fn clean_loop_skips_protected_paths() {
        let base = temp_data("cleanhook");
        let keep = base.join("keep");
        let wipe = base.join("wipe");
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::create_dir_all(&wipe).unwrap();
        std::fs::write(keep.join("important.txt"), b"keep me").unwrap();
        std::fs::write(wipe.join("junk.tmp"), b"delete me").unwrap();
        let mut r = RuleSet::default();
        add_protected(&mut r, &keep.to_string_lossy()).unwrap();
        save(&r).unwrap();
        crate::util::fs::clear_all(&keep);
        crate::util::fs::clear_all(&wipe);
        assert!(keep.join("important.txt").exists(), "protected file must survive the clean loop");
        assert!(!wipe.join("junk.tmp").exists(), "unprotected junk is cleaned as usual");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn save_respects_dry_run() {
        let base = temp_data("dry");
        let mut r = RuleSet::default();
        add_protected(&mut r, "/tmp/keep").unwrap();
        crate::util::fs::set_thread_dry(true);
        save(&r).unwrap();
        crate::util::fs::set_thread_dry(false);
        assert!(!base.join("rules.json").exists(), "dry run must not write");
        save(&r).unwrap();
        assert!(base.join("rules.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
