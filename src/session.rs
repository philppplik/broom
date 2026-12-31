//! Session rollback: bundle every change of a Broom session (tweaks, registry backups,
//! quarantine sets) into one timeline and roll it back as a whole.
//!
//! Hooks in the tweak engine, registry backup and quarantine add entries lazily; a session
//! only exists when something was actually changed. Rollback restores tweak snapshots,
//! re-imports registry backups and puts quarantined files back.

use crate::util::{self, fs as bfs};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SessionTweak {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub id: String,
    pub started: String,
    pub started_unix: i64,
    #[serde(default)]
    pub tweaks: Vec<SessionTweak>,
    #[serde(default)]
    pub registry_sets: Vec<String>,
    #[serde(default)]
    pub quarantine_sets: Vec<String>,
    /// Broom Plan names that ran in this session.
    #[serde(default)]
    pub plans: Vec<String>,
    #[serde(default)]
    pub rolled_back_at: Option<String>,
}

impl Session {
    pub fn is_empty(&self) -> bool {
        self.tweaks.is_empty() && self.registry_sets.is_empty() && self.quarantine_sets.is_empty() && self.plans.is_empty()
    }
    pub fn change_count(&self) -> usize {
        self.tweaks.len() + self.registry_sets.len() + self.quarantine_sets.len() + self.plans.len()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub kind: &'static str,
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct RollbackReport {
    pub id: String,
    pub dry_run: bool,
    pub ok: bool,
    pub steps: Vec<Step>,
}

static CURRENT: Mutex<Option<String>> = Mutex::new(None);

fn sessions_dir() -> PathBuf {
    util::sub_dir("Sessions")
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn path_for(id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| sessions_dir().join(format!("{id}.json")))
}

/// Start a new session (called when the TUI starts or a new CLI action group begins).
/// The id is generated on the first real change, so read-only runs leave no file.
pub fn begin() {
    *CURRENT.lock().unwrap() = None;
}

fn fresh_id() -> String {
    let base = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut id = base.clone();
    let mut n = 2;
    while sessions_dir().join(format!("{id}.json")).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

fn current_id() -> String {
    let mut g = CURRENT.lock().unwrap();
    g.get_or_insert_with(fresh_id).clone()
}

fn save(s: &Session) {
    let Some(p) = path_for(&s.id) else { return };
    let body = serde_json::to_string_pretty(s).unwrap_or_default();
    let _ = std::fs::write(p, body + "\n");
}

fn with_current(f: impl FnOnce(&mut Session)) {
    let id = current_id();
    let mut s = load(&id).unwrap_or_else(|_| Session {
        id: id.clone(),
        started: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        started_unix: chrono::Local::now().timestamp(),
        tweaks: vec![],
        registry_sets: vec![],
        quarantine_sets: vec![],
        plans: vec![],
        rolled_back_at: None,
    });
    f(&mut s);
    if !s.is_empty() {
        save(&s);
    }
}

/// Record a tweak that was applied (or undone) in this session.
pub fn note_tweak(id: &str, name: &str) {
    if bfs::dry() {
        return;
    }
    with_current(|s| {
        if !s.tweaks.iter().any(|t| t.id == id) {
            s.tweaks.push(SessionTweak { id: id.to_string(), name: name.to_string() });
        }
    });
}

/// Remove a tweak from the session after it was undone directly.
pub fn forget_tweak(id: &str) {
    let cur = CURRENT.lock().unwrap().clone();
    let Some(cur) = cur else { return };
    if let Ok(mut s) = load(&cur) {
        let before = s.tweaks.len();
        s.tweaks.retain(|t| t.id != id);
        if s.tweaks.len() != before {
            if s.is_empty() && s.registry_sets.is_empty() && s.quarantine_sets.is_empty() {
                // keep the file as an empty record? remove it: nothing left to roll back
                if let Some(p) = path_for(&s.id) {
                    let _ = std::fs::remove_file(p);
                }
                *CURRENT.lock().unwrap() = None;
            } else {
                save(&s);
            }
        }
    }
}

fn set_name(dir: &Path) -> Option<String> {
    dir.file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| valid_id(n))
}

/// Record a Broom Plan that ran in this session.
pub fn note_plan(name: &str) {
    if bfs::dry() {
        return;
    }
    with_current(|s| {
        if !s.plans.iter().any(|p| p == name) {
            s.plans.push(name.to_string());
        }
    });
}

/// Record a registry backup set created in this session.
pub fn note_registry(dir: &Path) {
    if bfs::dry() {
        return;
    }
    let Some(name) = set_name(dir) else { return };
    with_current(|s| {
        if !s.registry_sets.iter().any(|x| x == &name) {
            s.registry_sets.push(name.clone());
        }
    });
}

/// Record a quarantine set created in this session.
pub fn note_quarantine(dir: &Path) {
    if bfs::dry() {
        return;
    }
    let Some(name) = set_name(dir) else { return };
    with_current(|s| {
        if !s.quarantine_sets.iter().any(|x| x == &name) {
            s.quarantine_sets.push(name.clone());
        }
    });
}

// ---------------------------------------------------------------- list / load / rollback

pub fn load(id: &str) -> Result<Session, String> {
    let Some(p) = path_for(id) else { return Err(format!("invalid session id '{id}'")) };
    let text = std::fs::read_to_string(&p).map_err(|e| format!("could not read {}: {e}", p.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("damaged session file {}: {e}", p.display()))
}

/// All sessions, newest first.
pub fn list() -> Vec<Session> {
    let mut v: Vec<Session> = std::fs::read_dir(sessions_dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
                .filter_map(|e| std::fs::read_to_string(e.path()).ok())
                .filter_map(|s| serde_json::from_str::<Session>(&s).ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.started_unix.cmp(&a.started_unix).then(b.id.cmp(&a.id)));
    v
}

/// Resolve an exact id or a unique prefix.
pub fn resolve<'a>(sessions: &'a [Session], key: &str) -> Result<&'a Session, String> {
    let k = key.trim();
    if k.is_empty() {
        return Err("no session id given".into());
    }
    if let Some(s) = sessions.iter().find(|s| s.id.eq_ignore_ascii_case(k)) {
        return Ok(s);
    }
    let hits: Vec<&Session> = sessions.iter().filter(|s| s.id.starts_with(k)).collect();
    match hits.len() {
        0 => Err(format!("no session matches '{key}'")),
        1 => Ok(hits[0]),
        n => Err(format!("'{key}' matches {n} sessions - give more characters")),
    }
}

fn set_dir(kind: &str, name: &str) -> Option<PathBuf> {
    if !valid_id(name) {
        return None;
    }
    Some(util::sub_dir(kind).join(name))
}

/// Roll back a whole session: undo its tweaks in reverse, re-import registry backup sets,
/// restore quarantine sets. Respects dry run. Never deletes a backup set - it restores it.
pub fn rollback(id: &str, dry: bool) -> Result<RollbackReport, String> {
    // A preview must not touch the file system: the quarantine restore checks the thread dry flag.
    let toggle = dry && !bfs::dry();
    if toggle {
        bfs::set_thread_dry(true);
    }
    let res = rollback_inner(id, dry);
    if toggle {
        bfs::set_thread_dry(false);
    }
    res
}

fn rollback_inner(id: &str, dry: bool) -> Result<RollbackReport, String> {
    let mut s = load(id)?;
    let mut steps = Vec::new();
    let mut ok = true;

    // 1. tweaks (newest first)
    let journal = crate::tweaks::journal();
    for t in s.tweaks.iter().rev() {
        if journal.iter().any(|e| e.id == t.id) {
            let res = if dry { Ok(()) } else { crate::tweaks::undo_journal_entry(&t.id) };
            let good = res.is_ok();
            ok &= good;
            steps.push(Step {
                kind: "tweak",
                label: format!("Undo tweak '{}'", t.name),
                ok: good,
                detail: if dry {
                    "would restore the recorded previous values".into()
                } else {
                    res.err().unwrap_or_else(|| "restored".into())
                },
            });
        } else {
            steps.push(Step { kind: "tweak", label: format!("Undo tweak '{}'", t.name), ok: true, detail: "already undone".into() });
        }
    }

    // 2. registry backup sets (newest first)
    for name in s.registry_sets.iter().rev() {
        let Some(dir) = set_dir("Backups", name) else {
            ok = false;
            steps.push(Step {
                kind: "registry",
                label: format!("Import registry backups {name}"),
                ok: false,
                detail: "invalid set name".into(),
            });
            continue;
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "reg").unwrap_or(false)).collect())
            .unwrap_or_default();
        files.sort();
        if files.is_empty() {
            steps.push(Step {
                kind: "registry",
                label: format!("Import registry backups {name}"),
                ok: true,
                detail: "no .reg files".into(),
            });
            continue;
        }
        if !cfg!(windows) {
            steps.push(Step {
                kind: "registry",
                label: format!("Import registry backups {name}"),
                ok: true,
                detail: "registry backups exist on Windows only".into(),
            });
            continue;
        }
        #[cfg(windows)]
        {
            let n = files.len();
            let imported = if dry { n } else { files.iter().filter(|f| util::reg::import(f)).count() };
            let good = imported == n;
            ok &= good;
            steps.push(Step {
                kind: "registry",
                label: format!("Import registry backups {name}"),
                ok: good,
                detail: if dry { format!("would import {n} file(s)") } else { format!("imported {imported} of {n} file(s)") },
            });
        }
    }

    // 3. quarantine sets (newest first)
    for name in s.quarantine_sets.iter().rev() {
        let Some(dir) = set_dir("Quarantine", name) else {
            ok = false;
            steps.push(Step {
                kind: "quarantine",
                label: format!("Restore quarantine {name}"),
                ok: false,
                detail: "invalid set name".into(),
            });
            continue;
        };
        if !dir.is_dir() {
            steps.push(Step {
                kind: "quarantine",
                label: format!("Restore quarantine {name}"),
                ok: false,
                detail: "set no longer exists".into(),
            });
            ok = false;
            continue;
        }
        let n = bfs::restore_quarantine(&dir);
        let left = dir.is_dir();
        let good = n > 0 && (dry || !left);
        ok &= good;
        steps.push(Step {
            kind: "quarantine",
            label: format!("Restore quarantine {name}"),
            ok: good,
            detail: if dry {
                format!("would restore {n} item(s)")
            } else if good {
                format!("restored {n} item(s)")
            } else {
                format!("restored {n} item(s), set kept for manual recovery")
            },
        });
    }

    if steps.is_empty() {
        steps.push(Step { kind: "none", label: "Nothing to roll back".into(), ok: true, detail: String::new() });
    }
    if !dry && ok {
        s.rolled_back_at = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        save(&s);
    }
    util::log(format!("session rollback {}: {}", id, if ok { "ok" } else { "partial" }));
    Ok(RollbackReport { id: id.to_string(), dry_run: dry, ok, steps })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-session-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        begin();
        base
    }

    #[test]
    fn session_records_changes_and_lists_newest_first() {
        let base = temp_data("record");
        assert!(list().is_empty(), "read-only runs leave no session");
        note_tweak("t1", "Tweak one");
        note_tweak("t1", "Tweak one");
        note_registry(&util::sub_dir("Backups").join("20260101-100000"));
        note_quarantine(&util::sub_dir("Quarantine").join("20260101-100001-disk_tree"));
        let s = list();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].tweaks.len(), 1, "duplicates are ignored");
        assert_eq!(s[0].change_count(), 3);
        assert!(!s[0].is_empty());
        assert!(path_for("../evil").is_none());
        assert!(path_for("").is_none());
        assert!(load("../evil").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn forget_tweak_removes_it_and_empty_session_file() {
        let base = temp_data("forget");
        note_tweak("t1", "Tweak one");
        let id = list()[0].id.clone();
        forget_tweak("t1");
        assert!(list().is_empty(), "session with nothing left is removed");
        assert!(load(&id).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rollback_restores_tweak_file_and_quarantined_file() {
        let base = temp_data("rollback");
        // a file tweak journal entry, as the tweak engine writes it
        let target = base.join("app.conf");
        std::fs::write(&target, "changed\n").unwrap();
        let entry = crate::tweaks::JournalEntry {
            id: "session-tweak".into(),
            name: "Session tweak".into(),
            time: "2026-01-01 00:00".into(),
            restore: vec![crate::tweaks::Op::File { path: target.to_string_lossy().to_string(), content: Some("original\n".into()) }],
        };
        std::fs::write(base.join("tweak-journal.json"), serde_json::to_string(&[entry]).unwrap()).unwrap();
        note_tweak("session-tweak", "Session tweak");
        // a quarantined file
        let file = base.join("leftover.txt");
        std::fs::write(&file, b"keep").unwrap();
        let qdir = bfs::quarantine_dir("session_test");
        bfs::quarantine_any(&file, &qdir).unwrap();
        assert!(!file.exists());
        let id = list()[0].id.clone();
        let s = load(&id).unwrap();
        assert!(s.quarantine_sets.len() >= 1, "quarantine hook recorded the set");

        // dry run changes nothing
        let dry = rollback(&id, true).unwrap();
        assert!(dry.ok && dry.dry_run);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "changed\n");
        assert!(!file.exists());

        let rep = rollback(&id, false).unwrap();
        assert!(rep.ok, "steps: {:?}", rep.steps);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "original\n");
        assert_eq!(std::fs::read(&file).unwrap(), b"keep");
        assert!(load(&id).unwrap().rolled_back_at.is_some());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_accepts_exact_and_unique_prefix() {
        let mk = |id: &str| Session {
            id: id.into(),
            started: String::new(),
            started_unix: 0,
            tweaks: vec![],
            registry_sets: vec![],
            quarantine_sets: vec![],
            plans: vec![],
            rolled_back_at: None,
        };
        let v = vec![mk("20260101-100000"), mk("20260101-110000"), mk("20260102-100000")];
        assert_eq!(resolve(&v, "20260102-100000").unwrap().id, "20260102-100000");
        assert_eq!(resolve(&v, "20260102").unwrap().id, "20260102-100000");
        assert!(resolve(&v, "20260101").is_err());
        assert!(resolve(&v, "").is_err());
    }
}
