//! Quick Free Up: the Quick-tier cleaning items plus RAM cleaning in one step.
//!
//! Analysis is read-only. A real run creates a restore point and registry backup on Windows
//! (as admin), cleans only tier-1 items, then releases reclaimable memory.

use crate::clean::{self, Outcome};
use crate::util::{self, fs as bfs, mem, Risk};

#[derive(Clone, Debug, serde::Serialize)]
pub struct QuickItem {
    pub id: String,
    pub name: String,
    pub category: String,
    pub risk: Risk,
    pub bytes: u64,
    pub files: u64,
    pub note: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct QuickReport {
    pub dry_run: bool,
    pub disk_bytes: u64,
    pub disk_files: u64,
    pub items: Vec<QuickItem>,
    pub memory: mem::FreeResult,
    pub restore_point: Option<bool>,
}

/// Read-only analysis of what Quick Free Up would free.
pub fn analyze() -> QuickReport {
    build(false, |_, _, _| {})
}

/// Run Quick Free Up for real (or only simulate when global dry run is on).
pub fn run(progress: impl FnMut(usize, usize, String)) -> QuickReport {
    build(true, progress)
}

fn build(real: bool, mut progress: impl FnMut(usize, usize, String)) -> QuickReport {
    let global_dry = bfs::dry();
    let dry_run = !real || global_dry;
    let simulate = !real && !global_dry;
    if simulate {
        bfs::set_thread_dry(true);
    }
    #[allow(unused_mut)]
    let mut restore_point: Option<bool> = None;
    #[cfg(windows)]
    if real && !bfs::dry() {
        util::reg::new_backup_set();
        if util::is_admin() {
            progress(0, 1, "Creating restore point".into());
            restore_point = Some(util::create_restore_point("Broom Quick Free Up"));
        }
    }
    let items = clean::quick_items();
    let total = items.len() + 1;
    let mut out = Vec::with_capacity(items.len());
    let (mut bytes, mut files) = (0u64, 0u64);
    for (i, it) in items.iter().enumerate() {
        progress(i, total, it.name.to_string());
        let o: Outcome = clean::execute(it);
        bytes += o.bytes;
        files += o.files;
        out.push(QuickItem {
            id: it.id.into(),
            name: it.name.into(),
            category: it.category.into(),
            risk: it.risk,
            bytes: o.bytes,
            files: o.files,
            note: o.note,
        });
    }
    progress(items.len(), total, "Freeing memory".into());
    let memory = mem::free();
    if simulate {
        bfs::set_thread_dry(false);
    }
    util::log(format!(
        "{}Quick Free Up: disk {} in {} files, RAM {}",
        if dry_run { "[dry] " } else { "" },
        util::fmt_size(bytes),
        files,
        util::fmt_size(memory.freed)
    ));
    QuickReport { dry_run, disk_bytes: bytes, disk_files: files, items: out, memory, restore_point }
}

#[cfg(test)]
mod tests {
    #[test]
    fn quick_items_are_tier_one_and_never_aggressive() {
        let items = super::clean::quick_items();
        assert!(!items.is_empty());
        assert!(items.iter().all(|i| i.tier == 1 && i.risk != super::Risk::Aggressive));
    }
}
