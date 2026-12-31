//! Command palette: one central registry of existing actions (tabs, tools, tweaks,
//! settings, themes, actions) and a deterministic fuzzy search over it.
//!
//! The palette holds no state of its own: every entry maps to an action string that the
//! TUI dispatches to existing code paths (`tab:N`, `tool:N`, `settings:N`, `theme:KEY`,
//! `setting:KEY`, `action:NAME`, `tweak:ID`).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub group: String,
    pub action: String,
    pub hint: String,
}

/// Extra search keywords (e.g. tweak descriptions) per entry id. `Entry` stays a plain
/// registry record; the keyword index is filled by `catalog()`.
static KEYWORDS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn kw_map() -> &'static Mutex<HashMap<String, String>> {
    KEYWORDS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn clip(s: &str, max: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let mut out: String = flat.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

struct Builder {
    entries: Vec<Entry>,
    kw: HashMap<String, String>,
}

impl Builder {
    fn push(&mut self, id: String, title: impl Into<String>, group: &str, action: String, hint: impl Into<String>, keywords: &str) {
        self.kw.insert(id.clone(), keywords.to_string());
        self.entries.push(Entry { id, title: title.into(), group: group.to_string(), action, hint: hint.into() });
    }
}

const TABS: [(&str, &str); 9] = [
    ("Home", "dashboard system facts quick actions"),
    ("Clean", "junk caches temporary files analyze sweep"),
    ("Applications", "uninstall programs apps startup leftovers quarantine install"),
    ("Tweaks", "privacy gaming performance debloat dns presets"),
    ("Doctor", "health score findings repairs security battery"),
    ("Free up", "quick free up ram memory disk junk"),
    ("Backups", "tweak journal registry quarantine restore timeline"),
    ("Tools", "disk tree duplicates locks manifest updates boot history network sessions smart treemap plans"),
    ("Settings", "preferences theme about overview developer credits license rules profile"),
];

const TOOLS: [(&str, &str); 12] = [
    ("Disk tree", "biggest folders files sizes disk usage path"),
    ("Duplicates", "identical duplicate files sha256 keep one quarantine"),
    ("File locks", "which process locks an open file handle"),
    ("Manifest", "export installed apps restore on a new pc"),
    ("Updates", "outdated apps winget brew flatpak apt update radar"),
    ("Boot", "boot time duration autostart startup load"),
    ("History", "doctor snapshots trends over time"),
    ("Network", "gateway dns internet open connections sockets"),
    ("Sessions", "all changes of one session rollback timeline"),
    ("Disk trend", "smart wear temperature errors health history"),
    ("Treemap", "storage map blocks areas biggest folders files zoom"),
    ("Plans", "broom plan weekly care playbook bundle run preview"),
];

const SETTINGS_VIEWS: [(&str, &str); 7] = [
    ("Settings", "switches toggles theme rules profile preferences"),
    ("Overview", "about broom what it does facts"),
    ("Developer", "about the developer author"),
    ("Credits", "third party notices licenses crates"),
    ("License", "mit license text"),
    ("Rules", "protected paths custom clean rules min age never touch"),
    ("Profiles", "portable profile export import gaming work laptop system profiles"),
];

const ACTIONS: [(&str, &str, &str, &str); 5] = [
    ("dryrun", "Toggle dry run", "F2", "dry run simulate preview nothing changed"),
    ("help", "Open help", "F1", "help keys shortcuts overlay"),
    ("report-html", "Create HTML report", "report card", "html report card export share doctor score clean"),
    ("timeline", "Show activity timeline", "Backups", "timeline activity history rollback journal clean tweak"),
    ("explain", "Explain selected item", "i", "explain why purpose risk undo source"),
];

/// Build the palette catalog from the existing catalogs. Order: tabs, tools, settings
/// views, themes, setting switches, actions, tweaks.
pub fn catalog() -> Vec<Entry> {
    let mut b = Builder { entries: Vec::new(), kw: HashMap::new() };

    for (i, (name, kws)) in TABS.iter().enumerate() {
        b.push(format!("tab-{i}"), format!("Go to {name}"), "Tabs", format!("tab:{i}"), format!("tab {}", i + 1), kws);
    }
    for (i, (name, kws)) in TOOLS.iter().enumerate() {
        b.push(format!("tool-{i}"), name.to_string(), "Tools", format!("tool:{i}"), "Tools", kws);
    }
    for (i, (name, kws)) in SETTINGS_VIEWS.iter().enumerate() {
        b.push(format!("settings-{i}"), name.to_string(), "Settings", format!("settings:{i}"), "Settings tab", kws);
    }
    for t in crate::tui::theme::THEMES.iter() {
        b.push(
            format!("theme-{}", t.key),
            format!("Theme: {}", t.label),
            "Themes",
            format!("theme:{}", t.key),
            "theme",
            "theme palette look color colors appearance",
        );
    }
    for (k, desc) in crate::settings::KEYS.iter() {
        b.push(
            format!("setting-{k}"),
            format!("Toggle: {k}"),
            "Settings",
            format!("setting:{k}"),
            clip(desc, 60),
            &format!("setting switch toggle on off {}", desc),
        );
    }
    for (key, title, hint, kws) in ACTIONS.iter() {
        b.push(format!("action-{key}"), title.to_string(), "Actions", format!("action:{key}"), hint.to_string(), kws);
    }
    for t in crate::tweaks::catalog() {
        b.push(
            format!("tweak-{}", t.id),
            t.name.clone(),
            "Tweaks",
            format!("tweak:{}", t.id),
            format!("{} · {}", t.category, t.risk.label()),
            &format!("{} {} {} {}", t.id, t.name, t.category, t.desc),
        );
    }

    if let Ok(mut m) = kw_map().lock() {
        *m = b.kw;
    }
    b.entries
}

/// Fuzzy score of `term` against a lowercase haystack. Exact substrings score higher
/// than spread-out subsequences; word starts and consecutive runs add bonus.
fn fuzzy_score(hay: &str, term: &str) -> Option<i64> {
    if hay.is_empty() || term.is_empty() {
        return None;
    }
    if let Some(pos) = hay.find(term) {
        let mut s = 120 - (pos.min(40) as i64);
        let starts_word = pos == 0 || hay[..pos].chars().last().is_some_and(|c| !c.is_alphanumeric());
        if starts_word {
            s += 30;
        }
        if pos == 0 {
            s += 20;
        }
        return Some(s + term.chars().count() as i64 * 2);
    }
    let h: Vec<char> = hay.chars().collect();
    let t: Vec<char> = term.chars().collect();
    let mut ti = 0usize;
    let mut last: Option<usize> = None;
    let mut bonus = 0i64;
    let mut gaps = 0i64;
    for (i, c) in h.iter().enumerate() {
        if ti >= t.len() {
            break;
        }
        if *c == t[ti] {
            let word_start = i == 0 || !h[i - 1].is_alphanumeric();
            let consecutive = last.is_some_and(|l| l + 1 == i);
            if word_start || consecutive {
                bonus += 8;
            }
            if let Some(l) = last {
                if i > l + 1 {
                    gaps += (i - l - 1) as i64;
                }
            }
            last = Some(i);
            ti += 1;
        }
    }
    if ti == t.len() {
        Some(60 + bonus - gaps.min(40))
    } else {
        None
    }
}

/// Search the catalog. Every whitespace-separated query term must match; an empty query
/// returns the first `limit` entries in catalog order.
pub fn search<'a>(entries: &'a [Entry], query: &str, limit: usize) -> Vec<&'a Entry> {
    if limit == 0 {
        return Vec::new();
    }
    let terms: Vec<String> = query.split_whitespace().map(|s| s.to_lowercase()).collect();
    if terms.is_empty() {
        return entries.iter().take(limit).collect();
    }
    let kws = kw_map().lock().ok();
    let mut scored: Vec<(i64, usize, &Entry)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let extra = kws.as_ref().and_then(|m| m.get(&e.id)).map(String::as_str).unwrap_or("");
        let title = e.title.to_lowercase();
        let id = e.id.to_lowercase();
        let group = e.group.to_lowercase();
        let hint = e.hint.to_lowercase();
        let extra_l = extra.to_lowercase();
        let fields: [(&str, i64); 5] = [(&title, 40), (&id, 22), (&group, 10), (&hint, 8), (&extra_l, 14)];
        let mut total = 0i64;
        let mut all = true;
        for term in &terms {
            let mut best: Option<i64> = None;
            for (hay, w) in fields {
                if let Some(s) = fuzzy_score(hay, term) {
                    let v = s + w;
                    if best.is_none_or(|b| v > b) {
                        best = Some(v);
                    }
                }
            }
            match best {
                Some(v) => total += v,
                None => {
                    all = false;
                    break;
                }
            }
        }
        if !all {
            continue;
        }
        let q = terms.join(" ");
        if title.contains(&q) {
            total += 60;
        }
        // Mild preference for short titles; catalog order breaks remaining ties.
        total -= (title.chars().count() as i64) / 6;
        scored.push((total, i, e));
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().take(limit).map(|(_, _, e)| e).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_covers_every_surface() {
        let cat = catalog();
        let ids: HashSet<&str> = cat.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids.len(), cat.len(), "entry ids must be unique");
        for i in 0..9 {
            assert!(cat.iter().any(|e| e.action == format!("tab:{i}")), "missing tab {i}");
        }
        for i in 0..12 {
            assert!(cat.iter().any(|e| e.action == format!("tool:{i}")), "missing tool {i}");
        }
        assert_eq!(cat.iter().filter(|e| e.action.starts_with("settings:")).count(), SETTINGS_VIEWS.len());
        assert_eq!(cat.iter().filter(|e| e.action == "settings:5").count(), 1, "Rules view sits in the palette");
        assert_eq!(cat.iter().filter(|e| e.action == "settings:6").count(), 1, "Profiles view sits in the palette");
        assert_eq!(cat.iter().filter(|e| e.group == "Themes").count(), crate::tui::theme::THEMES.len());
        assert_eq!(cat.iter().filter(|e| e.action.starts_with("setting:")).count(), crate::settings::KEYS.len());
        for key in ["dryrun", "help", "report-html", "timeline", "explain"] {
            assert!(cat.iter().any(|e| e.action == format!("action:{key}")), "missing action {key}");
        }
        let tweak_count = crate::tweaks::catalog().len();
        assert_eq!(cat.iter().filter(|e| e.group == "Tweaks").count(), tweak_count);
        // catalog order: tabs first, tweaks last
        assert_eq!(cat.first().map(|e| e.group.as_str()), Some("Tabs"));
        if tweak_count > 0 {
            assert_eq!(cat.last().map(|e| e.group.as_str()), Some("Tweaks"));
        }
        assert!(cat.iter().all(|e| !e.id.is_empty() && !e.title.is_empty() && !e.action.is_empty()));
        // every tool entry
        for i in 0..12 {
            let e = cat.iter().find(|e| e.action == format!("tool:{i}")).unwrap();
            assert_eq!(e.group, "Tools");
            assert_eq!(e.id, format!("tool-{i}"));
        }
        // tools list matches explain tool count
        for i in 0..12 {
            assert!(!crate::explain::tool(i).what.is_empty(), "explain tool {i} must have a purpose");
        }
    }

    #[test]
    fn search_finds_themes_actions_and_fuzzy_tools() {
        let cat = catalog();
        let nord = search(&cat, "nord", 50);
        assert!(nord.iter().any(|e| e.action == "theme:nord"), "theme nord must be found");
        let dry = search(&cat, "dry run", 20);
        assert!(dry.iter().any(|e| e.action == "action:dryrun"), "dry run action must be found");
        assert_eq!(dry[0].action, "action:dryrun");
        let fuzzy = search(&cat, "dtree", 50);
        assert!(fuzzy.iter().any(|e| e.action == "tool:0"), "fuzzy 'dtree' must find Disk tree");
        let plan = search(&cat, "weekly plan", 50);
        assert!(plan.iter().any(|e| e.action == "tool:11"), "plan tool must be found");
        assert!(search(&cat, "zzzzqqqq", 10).is_empty());
        assert!(search(&cat, "clean", 0).is_empty());
    }

    #[test]
    fn empty_query_returns_catalog_prefix_and_limit_is_respected() {
        let cat = catalog();
        let all = search(&cat, "   ", 10);
        assert_eq!(all.len(), 10.min(cat.len()));
        for (i, e) in all.iter().enumerate() {
            assert_eq!(e.id, cat[i].id);
        }
        let limited = search(&cat, "e", 7);
        assert_eq!(limited.len(), 7);
        assert!(search(&cat, "e", 1000).len() <= cat.len());
    }

    #[test]
    fn every_result_matches_all_terms() {
        let cat = catalog();
        // search() locks the keyword map itself, so collect results before taking the lock here
        let tool_hits: Vec<String> = search(&cat, "tool", 20).iter().map(|e| e.id.clone()).collect();
        let go_hits: Vec<Entry> = search(&cat, "go settings", 20).into_iter().cloned().collect();
        let kws = kw_map().lock().unwrap().clone();
        let matches = |e: &Entry, term: &str| {
            let extra = kws.get(&e.id).cloned().unwrap_or_default();
            [e.title.to_lowercase(), e.id.to_lowercase(), e.group.to_lowercase(), e.hint.to_lowercase(), extra.to_lowercase()]
                .iter()
                .any(|hay| fuzzy_score(hay, term).is_some())
        };
        for id in &tool_hits {
            let e = cat.iter().find(|e| &e.id == id).unwrap();
            assert!(matches(e, "tool"), "{id} does not match 'tool'");
        }
        // all terms must match (search matches terms across title, id, group, hint and keywords)
        for e in &go_hits {
            assert!(matches(e, "go") && matches(e, "settings"), "{} misses a term", e.id);
        }
        assert!(go_hits.iter().any(|e| e.action == "tab:8"));
    }

    #[test]
    fn fuzzy_scoring_prefers_substrings_and_word_starts() {
        assert!(fuzzy_score("disk tree", "disk").unwrap() > fuzzy_score("disk tree", "dtree").unwrap());
        assert!(fuzzy_score("disk tree", "tree").unwrap() > 0);
        assert!(fuzzy_score("disk tree", "xyz").is_none());
        assert!(fuzzy_score("", "a").is_none());
    }
}
