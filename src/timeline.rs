//! Activity timeline with rollback points.
//!
//! Read-only view over everything Broom recorded so far: plans, tweaks, registry
//! backups, quarantine sets, sessions and doctor snapshots. Every event carries its
//! date, size or score when known, and the session id when it can be rolled back.

use crate::backups;
use crate::history;
use crate::session;
use crate::util;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub at: String,
    pub at_unix: i64,
    /// plan / tweak / registry / quarantine / doctor
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub bytes: u64,
    pub score: Option<u32>,
    /// Session id that can be rolled back to for this event.
    pub rollback: Option<String>,
}

fn format_unix(unix: i64) -> String {
    chrono::DateTime::from_timestamp(unix, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// Parse `YYYYMMDD-HHMMSS-label` into a local unix timestamp.
fn parse_set_time(name: &str) -> Option<i64> {
    let b = name.as_bytes();
    if b.len() < 15 || b[8] != b'-' {
        return None;
    }
    if !b[..8].iter().all(|c| c.is_ascii_digit()) || !b[9..15].iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let naive = chrono::NaiveDateTime::parse_from_str(&name[..15], "%Y%m%d-%H%M%S").ok()?;
    naive.and_local_timezone(chrono::Local).single().map(|d| d.timestamp())
}

/// Folder modification time as a fallback timestamp.
fn dir_time(path: &std::path::Path) -> i64 {
    std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Build the timeline, newest first. Strictly read-only.
pub fn build() -> Vec<Event> {
    let mut events: Vec<Event> = Vec::new();
    let sessions = session::list();

    // Names of sets that belong to a session, so they are not listed twice.
    let mut claimed_registry: HashSet<String> = HashSet::new();
    let mut claimed_quarantine: HashSet<String> = HashSet::new();
    for s in &sessions {
        claimed_registry.extend(s.registry_sets.iter().cloned());
        claimed_quarantine.extend(s.quarantine_sets.iter().cloned());
    }

    let qsets = backups::list_quarantine();
    let find_q = |name: &str| qsets.iter().find(|q| q.name == name);

    for s in &sessions {
        let rolled = s.rolled_back_at.as_ref();
        let rollback = Some(s.id.clone());
        for plan in &s.plans {
            events.push(Event {
                at: s.started.clone(),
                at_unix: s.started_unix,
                kind: "plan".into(),
                title: format!("Plan: {plan}"),
                detail: if rolled.is_some() {
                    format!("care plan executed · session {} rolled back {}", s.id, rolled.map(|x| x.as_str()).unwrap_or(""))
                } else {
                    format!("care plan executed · session {}", s.id)
                },
                bytes: 0,
                score: None,
                rollback: rollback.clone(),
            });
        }
        for t in &s.tweaks {
            events.push(Event {
                at: s.started.clone(),
                at_unix: s.started_unix,
                kind: "tweak".into(),
                title: format!("Tweak: {}", t.name),
                detail: if rolled.is_some() {
                    format!("{} · session {} rolled back {}", t.id, s.id, rolled.map(|x| x.as_str()).unwrap_or(""))
                } else {
                    format!("{} · session {}", t.id, s.id)
                },
                bytes: 0,
                score: None,
                rollback: rollback.clone(),
            });
        }
        for name in &s.registry_sets {
            let count = backups::list("Backups").iter().find(|x| &x.name == name).map(|x| x.count).unwrap_or(0);
            events.push(Event {
                at: s.started.clone(),
                at_unix: s.started_unix,
                kind: "registry".into(),
                title: format!("Registry backup: {name}"),
                detail: format!("{count} .reg file(s) · session {}", s.id),
                bytes: 0,
                score: None,
                rollback: rollback.clone(),
            });
        }
        for name in &s.quarantine_sets {
            let (count, bytes) = find_q(name).map(|q| (q.count, q.bytes)).unwrap_or((0, 0));
            events.push(Event {
                at: s.started.clone(),
                at_unix: s.started_unix,
                kind: "quarantine".into(),
                title: format!("Quarantine: {}", backups::pretty(name)),
                detail: format!("{count} item(s) · session {}", s.id),
                bytes,
                score: None,
                rollback: rollback.clone(),
            });
        }
    }

    // Standalone quarantine sets (not created inside a recorded session).
    for q in &qsets {
        if claimed_quarantine.contains(&q.name) {
            continue;
        }
        let (at_unix, at) = match parse_set_time(&q.name) {
            Some(t) => (t, format_unix(t)),
            None => {
                let t = dir_time(&q.path);
                (t, format_unix(t))
            }
        };
        events.push(Event {
            at,
            at_unix,
            kind: "quarantine".into(),
            title: format!("Quarantine: {}", backups::pretty(&q.name)),
            detail: format!("{} item(s)", q.count),
            bytes: q.bytes,
            score: None,
            rollback: None,
        });
    }

    // Standalone registry backup folders.
    for set in backups::list("Backups") {
        if claimed_registry.contains(&set.name) {
            continue;
        }
        let (at_unix, at) = match parse_set_time(&set.name) {
            Some(t) => (t, format_unix(t)),
            None => {
                let t = dir_time(&set.path);
                (t, format_unix(t))
            }
        };
        events.push(Event {
            at,
            at_unix,
            kind: "registry".into(),
            title: format!("Registry backup: {}", set.name),
            detail: format!("{} file(s)", set.count),
            bytes: set.bytes,
            score: None,
            rollback: None,
        });
    }

    // Doctor snapshots.
    for snap in history::list() {
        events.push(Event {
            at: snap.time.clone(),
            at_unix: snap.time_unix,
            kind: "doctor".into(),
            title: "Doctor check".into(),
            detail: format!("{} critical, {} warning, {} advice", snap.critical, snap.warning, snap.advice),
            bytes: 0,
            score: Some(snap.score),
            rollback: None,
        });
    }

    // Newest first; equal timestamps keep their insertion order.
    events.sort_by(|a, b| b.at_unix.cmp(&a.at_unix));
    events
}

/// One compact line for lists: date, kind tag, title, size and score when present.
pub fn summary(e: &Event) -> String {
    let mut s = format!("{}  [{:<10}] {}", if e.at.is_empty() { "unknown time" } else { &e.at }, e.kind, e.title);
    if e.bytes > 0 {
        s.push_str(&format!("  {}", util::fmt_size(e.bytes)));
    }
    if let Some(score) = e.score {
        s.push_str(&format!("  score {score}/100"));
    }
    s
}

/// Plain text timeline for `broom timeline` and info modals.
pub fn render_text(events: &[Event]) -> String {
    if events.is_empty() {
        return "No activity recorded yet.\n".into();
    }
    let mut out = String::from("Activity timeline (newest first)\n\n");
    for e in events {
        out.push_str(&summary(e));
        if !e.detail.is_empty() {
            out.push_str(&format!("  ·  {}", e.detail));
        }
        if let Some(h) = rollback_hint(e) {
            out.push_str(&format!("\n    {h}"));
        }
        out.push('\n');
    }
    out
}

/// Handy hint shown next to a rollback point.
pub fn rollback_hint(e: &Event) -> Option<String> {
    e.rollback.as_ref().map(|id| format!("Enter rolls back session {id} (preview first)"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::fs as bfs;
    use std::path::PathBuf;

    fn temp_data(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("broom-timeline-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        std::env::set_var("BROOM_DATA_DIR", &base);
        session::begin();
        base
    }

    #[test]
    fn empty_data_dir_has_no_events() {
        let base = temp_data("empty");
        let ev = build();
        assert!(ev.is_empty(), "expected no events, got {ev:?}");
        let text = render_text(&ev);
        assert!(text.to_lowercase().contains("no activity"), "got: {text}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn session_changes_become_events_with_rollback_point() {
        let base = temp_data("session");
        session::note_plan("weekly-care");
        session::note_tweak("ads-off", "Ads off");
        session::note_registry(&util::sub_dir("Backups").join("20260101-100000"));
        session::note_quarantine(&util::sub_dir("Quarantine").join("20260101-100001-disk_tree"));
        let sessions = session::list();
        let id = sessions[0].id.clone();

        let ev = build();
        let kinds: Vec<&str> = ev.iter().map(|e| e.kind.as_str()).collect();
        for want in ["plan", "tweak", "registry", "quarantine"] {
            assert!(kinds.contains(&want), "missing kind {want} in {kinds:?}");
        }
        for e in &ev {
            assert_eq!(e.rollback.as_deref(), Some(id.as_str()), "event without rollback: {e:?}");
        }
        assert!(ev.windows(2).all(|w| w[0].at_unix >= w[1].at_unix), "not newest first: {ev:?}");
        let text = render_text(&ev);
        assert!(text.contains("Plan: weekly-care"));
        assert!(text.contains("Tweak: Ads off"));
        assert!(text.contains("[tweak"));
        assert!(text.contains(&id));
        assert!(summary(&ev[0]).contains(&ev[0].title));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn standalone_quarantine_set_appears_with_parsed_time() {
        let base = temp_data("standalone");
        let dir = util::sub_dir("Quarantine").join("20260102-120000-manual");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("file.bin"), b"1234567").unwrap();

        let ev = build();
        assert_eq!(ev.len(), 1, "expected one standalone event, got {ev:?}");
        let e = &ev[0];
        assert_eq!(e.kind, "quarantine");
        assert_eq!(e.at, "2026-01-02 12:00");
        assert!(e.at_unix > 0);
        assert_eq!(e.bytes, 7);
        assert!(e.rollback.is_none());
        assert!(e.title.contains("manual"), "title: {}", e.title);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn doctor_snapshot_is_listed_with_score() {
        let base = temp_data("doctor");
        let snap = crate::history::Snapshot {
            time: "2026-12-30 12:00".into(),
            time_unix: 1_800_000_000,
            score: 88,
            critical: 0,
            warning: 2,
            advice: 1,
            ok: 5,
            disks: vec![],
            findings: vec![],
        };
        let dir = util::sub_dir("History");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("doctor-1800000000.json"), serde_json::to_string(&snap).unwrap()).unwrap();

        let ev = build();
        assert_eq!(ev.len(), 1, "got {ev:?}");
        assert_eq!(ev[0].kind, "doctor");
        assert_eq!(ev[0].score, Some(88));
        assert_eq!(ev[0].at_unix, 1_800_000_000);
        assert!(render_text(&ev).contains("score 88/100"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rollback_hint_only_for_session_events() {
        let with = Event {
            at: "x".into(),
            at_unix: 1,
            kind: "tweak".into(),
            title: "t".into(),
            detail: String::new(),
            bytes: 0,
            score: None,
            rollback: Some("20260101-100000".into()),
        };
        assert!(rollback_hint(&with).unwrap().contains("20260101-100000"));
        let without = Event { rollback: None, ..with };
        assert!(rollback_hint(&without).is_none());
        let _ = bfs::dry();
    }
}
