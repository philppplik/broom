//! Explain mode metadata: purpose, risk, source, undo path and doc link for clean
//! items, tweaks, doctor findings and tools. Assembled from existing catalog metadata.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explain {
    pub title: String,
    pub what: String,
    pub risk: String,
    pub source: String,
    pub undo: String,
    pub doc: String,
}

impl Explain {
    /// Short lines for a modal. Empty fields are skipped.
    pub fn lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (label, value) in
            [("Purpose", &self.what), ("Risk", &self.risk), ("Source", &self.source), ("Undo", &self.undo), ("Docs", &self.doc)]
        {
            if value.trim().is_empty() {
                continue;
            }
            out.push(format!("{label}: {}", value.trim()));
        }
        out
    }
}

pub fn clean_item(it: &crate::clean::Item) -> Explain {
    let tier = crate::clean::TIERS[(it.tier as usize).saturating_sub(1).min(crate::clean::TIERS.len() - 1)];
    Explain {
        title: it.name.to_string(),
        what: format!("{} ({})", it.desc, it.category),
        risk: format!("{} · {} tier", it.risk.label(), tier),
        source: "Broom clean catalog".into(),
        undo: "Files are deleted after confirmation. Turn on dry run (F2) to preview. Default paths are protected by Broom's built-in blocklist.".into(),
        doc: "https://github.com/philppplik/broom#clean".into(),
    }
}

pub fn tweak(t: &crate::tweaks::Tweak) -> Explain {
    let undo = match t.undo_kind() {
        crate::tweaks::Undo::Exact => "Exact: the previous value is journaled and restored by undo.",
        crate::tweaks::Undo::Script => "Script/fallback: undo exists but may not restore everything exactly.",
        crate::tweaks::Undo::None => "One-way: cannot be undone automatically (reinstall manually).",
    };
    let source = match &t.link {
        Some(link) if !link.is_empty() => format!("{} ({link})", t.source),
        _ => t.source.to_string(),
    };
    Explain {
        title: t.name.clone(),
        what: t.desc.clone(),
        risk: t.risk.label().to_string(),
        source,
        undo: undo.to_string(),
        doc: t.link.clone().filter(|l| !l.is_empty()).unwrap_or_else(|| "https://github.com/philppplik/broom#tweaks".into()),
    }
}

pub fn finding(f: &crate::doctor::Finding) -> Explain {
    let undo = match &f.fix {
        Some(crate::doctor::Fix::Tweak(id)) => format!("Fix uses tweak {id} (reversible)."),
        Some(crate::doctor::Fix::Action(id)) => format!("Fix uses repair action {id}."),
        Some(crate::doctor::Fix::Open(tab)) => format!("Opens the {tab} tab for review."),
        None => "Read-only finding; nothing was changed.".into(),
    };
    Explain {
        title: f.title.clone(),
        what: f.detail.clone(),
        risk: f.severity.label().to_string(),
        source: format!("Doctor · {}", f.area),
        undo,
        doc: "https://github.com/philppplik/broom#doctor".into(),
    }
}

/// The twelve Tools entries, in the same order as `palette::catalog` and the Tools tab:
/// (name, purpose, moves items to quarantine after confirmation).
const TOOLS: [(&str, &str, bool); 12] = [
    ("Disk tree", "Biggest folders and files below a path. Enter opens a folder, Backspace goes up.", true),
    ("Duplicates", "Identical files by size and SHA-256. Keep one, quarantine the rest.", true),
    ("File locks", "Shows which process keeps a path open.", false),
    ("Manifest", "Exports installed apps and restores them on a new PC after a preview.", false),
    ("Updates", "Outdated apps from winget, brew, flatpak or apt.", false),
    ("Boot", "Boot duration and autostart load.", false),
    ("History", "Doctor snapshots and trends over time.", false),
    ("Network", "Gateway, DNS, internet and open connections per process.", false),
    ("Sessions", "All changes of one session, rolled back as a whole.", false),
    ("Disk trend", "SMART wear, temperature and errors over time.", false),
    ("Treemap", "Storage map: big folders and files as blocks. Enter zooms in, q quarantines.", true),
    ("Plans", "Broom Plan: bundled clean tier, tweaks and doctor check, previewed before it runs.", false),
];

pub fn tool(index: usize) -> Explain {
    let Some((name, purpose, quarantine)) = TOOLS.get(index) else {
        return Explain {
            title: "Tool".into(),
            what: "No tool selected.".into(),
            risk: "READ-ONLY".into(),
            source: "Broom Tools".into(),
            undo: "Read-only: changes nothing.".into(),
            doc: "https://github.com/philppplik/broom#tools".into(),
        };
    };
    let (risk, undo) = if *quarantine {
        ("Read-only until you confirm q (moves to quarantine)", "Removed items go to quarantine; restore them in Backups.")
    } else {
        ("READ-ONLY", "Read-only: changes nothing.")
    };
    Explain {
        title: (*name).to_string(),
        what: (*purpose).to_string(),
        risk: risk.to_string(),
        source: "Broom Tools".into(),
        undo: undo.to_string(),
        doc: "https://github.com/philppplik/broom#tools".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels_ok(e: &Explain) {
        let lines = e.lines();
        assert!(lines.iter().any(|l| l.starts_with("Purpose: ")), "missing purpose: {lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Risk: ")), "missing risk: {lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Source: ")), "missing source: {lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Undo: ")), "missing undo: {lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("Docs: ")), "missing docs: {lines:?}");
        assert!(lines.iter().all(|l| !l.contains(":  ") || !l.trim_end().ends_with(": ")));
    }

    #[test]
    fn clean_items_have_full_metadata() {
        let cat = crate::clean::catalog();
        assert!(!cat.is_empty(), "clean catalog must not be empty");
        for it in cat.iter().take(3) {
            let e = clean_item(it);
            assert_eq!(e.title, it.name);
            assert!(e.what.contains(it.desc));
            assert!(e.risk.contains("tier"));
            assert_eq!(e.source, "Broom clean catalog");
            assert!(e.undo.contains("dry run"));
            assert!(e.doc.ends_with("#clean"));
            labels_ok(&e);
        }
    }

    #[test]
    fn tweaks_report_undo_kind_and_source() {
        let cat = crate::tweaks::catalog();
        if let Some(t) = cat.first() {
            let e = tweak(t);
            assert_eq!(e.title, t.name);
            assert_eq!(e.what, t.desc);
            assert!(e.source.contains(t.source));
            let expected = match t.undo_kind() {
                crate::tweaks::Undo::Exact => "Exact:",
                crate::tweaks::Undo::Script => "Script/fallback:",
                crate::tweaks::Undo::None => "One-way:",
            };
            assert!(e.undo.starts_with(expected), "undo text: {}", e.undo);
            assert!(!e.doc.is_empty());
            labels_ok(&e);
        }
    }

    #[test]
    fn findings_mention_the_fix_path() {
        use crate::doctor::{Finding, Fix, Severity};
        let plain = Finding::new("Storage", Severity::Warning, "Low disk", "Only 5% free");
        let e = finding(&plain);
        assert_eq!(e.title, "Low disk");
        assert_eq!(e.risk, "WARNING");
        assert!(e.source.contains("Storage"));
        assert!(e.undo.contains("Read-only"));
        labels_ok(&e);
        let with_tweak = Finding::new("Privacy", Severity::Advice, "Ads", "Ads are on").fix(Fix::Tweak("ads-id-off".into()));
        assert!(finding(&with_tweak).undo.contains("ads-id-off"));
        let with_action = Finding::new("Disk", Severity::Warning, "Full", "Disk full").action("flush_dns");
        assert!(finding(&with_action).undo.contains("repair action flush_dns"));
        let with_open = Finding::new("Startup", Severity::Advice, "Many apps", "Too many").open("startup");
        assert!(finding(&with_open).undo.contains("startup tab"));
    }

    #[test]
    fn tools_have_purpose_and_quarantine_notes() {
        let tree = tool(0);
        assert_eq!(tree.title, "Disk tree");
        assert!(tree.title.to_lowercase().contains("disk"));
        assert!(tree.what.to_lowercase().contains("folders"));
        assert!(tree.risk.contains("quarantine"));
        assert!(tree.undo.to_lowercase().contains("quarantine"));
        labels_ok(&tree);
        let plans = tool(11);
        assert_eq!(plans.title, "Plans");
        assert!(plans.what.to_lowercase().contains("plan"));
        assert!(plans.risk.contains("READ-ONLY"));
        let neutral = tool(99);
        assert_eq!(neutral.title, "Tool");
        assert!(neutral.lines().iter().any(|l| l.starts_with("Purpose:")));
        for i in 0..12 {
            let e = tool(i);
            assert!(!e.what.is_empty(), "tool {i} purpose empty");
            assert!(!e.risk.is_empty(), "tool {i} risk empty");
            assert!(!e.undo.is_empty(), "tool {i} undo empty");
            labels_ok(&e);
        }
    }
}
