//! Tools workbench: twelve read-first utilities in one tab.
//!
//! Left side: the tool list. Enter opens the pane, Esc returns. Every tool is read-only
//! until the user confirms an action (quarantine, install, update, rollback).
//!
//! Loading is lazy and per tool: opening the tab starts nothing, opening a tool starts that
//! tool's own background job, so other tools stay usable while one measures or hashes.

use super::list::ListView;
use super::theme::*;
use super::{Cmd, Confirm, Ctx, Job, Reporter, Tab};
use crate::boot::{self, BootReport};
use crate::dupes::{self, DupGroup};
use crate::explain::Explain;
use crate::history::{self, Snapshot, Trend};
use crate::install::{self, Plan};
use crate::locks::{self, LockHolder};
use crate::manifest::{self, Manifest, RestoreItem};
use crate::netdiag::{self, NetReport};
use crate::plan::{self, Plan as CarePlan, Report as PlanReport, Step as PlanStep};
use crate::session::{self, Session};
use crate::smart::{self, DiskMetrics, DiskTrend};
use crate::tree::{self, Entry};
use crate::treemap;
use crate::updates::{self, Outdated, Radar};
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::path::PathBuf;

const TOOLS: [(&str, &str); 12] = [
    ("Disk tree", "Biggest folders and files - read only, q moves to quarantine"),
    ("Duplicates", "Identical content by SHA-256 - keep one, quarantine the rest"),
    ("File locks", "Which process keeps this path open?"),
    ("Manifest", "Export installed apps, restore on a new PC after preview"),
    ("Updates", "Outdated apps from winget / brew / flatpak / apt"),
    ("Boot", "Boot duration and autostart load"),
    ("History", "Doctor snapshots and trends"),
    ("Network", "Gateway, DNS, internet and open connections per process"),
    ("Sessions", "All changes of one session, rolled back as a whole"),
    ("Disk trend", "SMART wear, temperature and errors over time"),
    ("Treemap", "Storage map: big folders and files as blocks - read only, q quarantines"),
    ("Plans", "Broom Plan: clean tier, tweaks and doctor check - preview first, then run"),
];

const T_TREE: usize = 0;
const T_DUPES: usize = 1;
const T_LOCKS: usize = 2;
const T_MANIFEST: usize = 3;
const T_UPDATES: usize = 4;
const T_BOOT: usize = 5;
const T_HISTORY: usize = 6;
const T_NET: usize = 7;
const T_SESSIONS: usize = 8;
const T_SMART: usize = 9;
const T_TREEMAP: usize = 10;
const T_PLANS: usize = 11;

/// Job slots: one per tool plus one for actions that are not tied to a tool.
const SLOT_ACTION: usize = 12;
const SLOTS: usize = 13;

const TAG_TREE_Q: u32 = 1;
const TAG_DUPES_Q: u32 = 2;
const TAG_MANIFEST_RESTORE: u32 = 3;
const TAG_MANIFEST_FG: u32 = 4;
const TAG_UPDATE: u32 = 5;
const TAG_UPDATE_FG: u32 = 6;
const TAG_SESSION_RB: u32 = 7;
const TAG_TREEMAP_Q: u32 = 8;
const TAG_PLAN_RUN: u32 = 9;

enum Ev {
    Tree { path: PathBuf, entries: Vec<Entry> },
    Treemap { path: PathBuf, entries: Vec<Entry> },
    Dupes(Vec<DupGroup>),
    Manifest(Box<Manifest>, Vec<RestoreItem>),
    Updates(Radar),
    Boot(Box<BootReport>),
    History(Vec<Snapshot>, Option<Trend>),
    HistorySaved(Result<Snapshot, String>),
    Net(Box<NetReport>),
    Smart { disks: Vec<DiskMetrics>, trends: Vec<DiskTrend>, history_len: usize },
    SmartSaved(Result<smart::SmartSnapshot, String>),
    Sessions(Vec<Session>),
    Plans(Vec<(String, CarePlan)>),
    PlanPreview(String, Vec<PlanStep>),
    PlanDone(Result<PlanReport, String>),
    Done(String, Result<String, String>),
}

struct TreeState {
    path: PathBuf,
    entries: Vec<Entry>,
    list: ListView,
    loading: bool,
    scanned: bool,
    pending: Option<PathBuf>,
}

struct TreemapState {
    path: PathBuf,
    entries: Vec<Entry>,
    list: ListView,
    loading: bool,
    scanned: bool,
    pending: Option<PathBuf>,
}

struct PlansState {
    plans: Vec<(String, CarePlan)>,
    list: ListView,
    preview: bool,
    preview_for: Option<String>,
    steps: Vec<PlanStep>,
    loading: bool,
    preview_loading: bool,
    running: bool,
    report: Option<PlanReport>,
    pending_run: Option<CarePlan>,
    loaded: bool,
}

struct DupesState {
    groups: Vec<DupGroup>,
    list: ListView,
    marks: Vec<bool>,
    scanned: bool,
    pending: Vec<DupGroup>,
}

struct LocksState {
    input: String,
    checked: Option<PathBuf>,
    holders: Vec<LockHolder>,
    list: ListView,
}

struct ManifestState {
    manifest: Option<Manifest>,
    items: Vec<RestoreItem>,
    list: ListView,
    loading: bool,
}

struct UpdatesState {
    radar: Option<Radar>,
    list: ListView,
    pending: Option<Plan>,
}

struct HistoryState {
    snaps: Vec<Snapshot>,
    trend: Option<Trend>,
    list: ListView,
    loaded: bool,
}

struct NetState {
    report: Option<NetReport>,
    list: ListView,
    loaded: bool,
}

struct SmartState {
    disks: Vec<DiskMetrics>,
    trends: Vec<DiskTrend>,
    history_len: usize,
    list: ListView,
    loaded: bool,
}

pub struct ToolsTab {
    focus: bool,
    tool: usize,
    nav: ListView,
    jobs: [Option<Job<Ev>>; SLOTS],
    tree: TreeState,
    dupes: DupesState,
    locks: LocksState,
    manifest: ManifestState,
    updates: UpdatesState,
    boot: Option<BootReport>,
    boot_scroll: u16,
    history: HistoryState,
    net: NetState,
    sessions: Vec<Session>,
    slist: ListView,
    session_pending: Option<String>,
    smart: SmartState,
    restore_queue: Vec<Plan>,
    treemap: TreemapState,
    plans: PlansState,
}

impl ToolsTab {
    pub fn new() -> Self {
        ToolsTab {
            focus: false,
            tool: 0,
            nav: ListView::default(),
            jobs: std::array::from_fn(|_| None),
            tree: TreeState {
                path: util::home(),
                entries: vec![],
                list: ListView::default(),
                loading: false,
                scanned: false,
                pending: None,
            },
            dupes: DupesState { groups: vec![], list: ListView::default(), marks: vec![], scanned: false, pending: vec![] },
            locks: LocksState { input: String::new(), checked: None, holders: vec![], list: ListView::default() },
            manifest: ManifestState { manifest: None, items: vec![], list: ListView::default(), loading: false },
            updates: UpdatesState { radar: None, list: ListView::default(), pending: None },
            boot: None,
            boot_scroll: 0,
            history: HistoryState { snaps: vec![], trend: None, list: ListView::default(), loaded: false },
            net: NetState { report: None, list: ListView::default(), loaded: false },
            sessions: vec![],
            slist: ListView::default(),
            session_pending: None,
            smart: SmartState { disks: vec![], trends: vec![], history_len: 0, list: ListView::default(), loaded: false },
            restore_queue: vec![],
            treemap: TreemapState {
                path: util::home(),
                entries: vec![],
                list: ListView::default(),
                loading: false,
                scanned: false,
                pending: None,
            },
            plans: PlansState {
                plans: vec![],
                list: ListView::default(),
                preview: false,
                preview_for: None,
                steps: vec![],
                loading: false,
                preview_loading: false,
                running: false,
                report: None,
                pending_run: None,
                loaded: false,
            },
        }
    }

    fn reload_history(&mut self) {
        let snaps = history::list();
        let now = chrono::Local::now().timestamp();
        self.history.trend = history::trend_for(&snaps, 7, now);
        self.history.snaps = snaps;
        self.history.loaded = true;
    }

    fn reload_sessions(&mut self) {
        self.sessions = session::list();
    }

    /// Start a background job in one slot; an older job in the same slot is cancelled first.
    fn spawn_job(&mut self, slot: usize, label: &str, f: impl FnOnce(Reporter<Ev>) + Send + 'static) {
        if let Some(j) = self.jobs.get_mut(slot) {
            if let Some(mut old) = j.take() {
                old.cancel();
            }
            *j = Some(Job::spawn(label, f));
        }
    }

    fn any_job(&self, slot: usize) -> bool {
        self.jobs.get(slot).map(|j| j.is_some()).unwrap_or(false)
    }

    fn cancel_slot(&mut self, slot: usize) {
        if let Some(j) = self.jobs.get_mut(slot) {
            if let Some(mut old) = j.take() {
                old.cancel();
            }
        }
    }

    fn running_jobs(&self) -> usize {
        self.jobs.iter().filter(|j| j.is_some()).count()
    }

    /// Start the background job for the selected tool if it has no data yet and no job running.
    /// Never blocks: everything happens in the tool's own job slot.
    fn load_current(&mut self) {
        match self.tool {
            T_TREE => {
                if !self.tree.scanned && !self.any_job(T_TREE) {
                    self.load_tree();
                }
            }
            T_DUPES => {
                if !self.dupes.scanned && !self.any_job(T_DUPES) {
                    self.spawn_job(T_DUPES, "Hashing duplicate candidates", |r| {
                        let roots = dupes::default_roots();
                        r.send(Ev::Dupes(dupes::find_duplicates(&roots, 1 << 20)));
                    });
                }
            }
            T_MANIFEST => {
                if self.manifest.manifest.is_none() && !self.any_job(T_MANIFEST) {
                    self.load_manifest();
                }
            }
            T_UPDATES => {
                if self.updates.radar.is_none() && !self.any_job(T_UPDATES) {
                    self.spawn_job(T_UPDATES, "Checking for outdated apps", |r| r.send(Ev::Updates(updates::scan())));
                }
            }
            T_BOOT => {
                if self.boot.is_none() && !self.any_job(T_BOOT) {
                    self.spawn_job(T_BOOT, "Reading boot times and autostart", |r| r.send(Ev::Boot(Box::new(boot::analyze()))));
                }
            }
            T_HISTORY => {
                if !self.history.loaded {
                    self.reload_history();
                }
            }
            T_NET => {
                if !self.net.loaded && self.net.report.is_none() && !self.any_job(T_NET) {
                    self.spawn_job(T_NET, "Testing gateway, DNS, internet and sockets", |r| r.send(Ev::Net(Box::new(netdiag::diagnose()))));
                }
            }
            T_SESSIONS => self.reload_sessions(),
            T_SMART => {
                if !self.smart.loaded && !self.any_job(T_SMART) {
                    self.spawn_job(T_SMART, "Reading SMART counters", |r| {
                        let disks = smart::collect();
                        let hist = smart::load_history();
                        let trends = smart::build_trends(&hist, &disks);
                        r.send(Ev::Smart { disks, trends, history_len: hist.len() });
                    });
                }
            }
            T_TREEMAP => {
                if !self.treemap.scanned && !self.any_job(T_TREEMAP) {
                    self.load_treemap();
                }
            }
            T_PLANS => {
                if !self.plans.loaded && !self.any_job(T_PLANS) {
                    self.load_plans();
                }
            }
            _ => {}
        }
    }

    fn load_tree(&mut self) {
        let path = self.tree.path.clone();
        self.tree.loading = true;
        self.spawn_job(T_TREE, "Measuring folders", move |r| {
            let entries = tree::children(&path, 200);
            r.send(Ev::Tree { path, entries });
        });
    }

    fn load_treemap(&mut self) {
        let path = self.treemap.path.clone();
        self.treemap.loading = true;
        self.spawn_job(T_TREEMAP, "Measuring treemap folders", move |r| {
            let entries = tree::children(&path, 200);
            r.send(Ev::Treemap { path, entries });
        });
    }

    fn load_plans(&mut self) {
        self.plans.loading = true;
        self.spawn_job(T_PLANS, "Reading care plans", |r| r.send(Ev::Plans(plan::list())));
    }

    fn load_manifest(&mut self) {
        self.manifest.loading = true;
        self.spawn_job(T_MANIFEST, "Reading manifest", |r| {
            let path = manifest::default_path();
            match manifest::load(&path) {
                Ok(m) => {
                    let items = manifest::restore_preview(&m);
                    r.send(Ev::Manifest(Box::new(m), items));
                }
                Err(_) => r.send(Ev::Manifest(
                    Box::new(manifest::Manifest {
                        kind: manifest::KIND.into(),
                        format: manifest::FORMAT,
                        broom: util::VERSION.into(),
                        exported_at: String::new(),
                        platform: String::new(),
                        apps: vec![],
                    }),
                    vec![],
                )),
            }
        });
    }

    fn spawn_manifest_export(&mut self) {
        self.manifest.loading = true;
        self.spawn_job(T_MANIFEST, "Exporting installed apps", |r| {
            let m = manifest::export();
            let _ = manifest::save(&m, &manifest::default_path());
            let items = manifest::restore_preview(&m);
            r.send(Ev::Manifest(Box::new(m), items));
        });
    }

    fn spawn_manifest_preview(&mut self) {
        self.spawn_job(T_MANIFEST, "Refreshing preview", |r| {
            let path = manifest::default_path();
            if let Ok(m) = manifest::load(&path) {
                let items = manifest::restore_preview(&m);
                r.send(Ev::Manifest(Box::new(m), items));
            }
        });
    }

    fn update_plan(o: &Outdated) -> Result<Plan, String> {
        let offers = install::offered();
        let avail = |name: &str| offers.iter().any(|x| x.plan.as_ref().is_some_and(|p| p.manager == name));
        updates::plan_for(o, install::platform(), &avail)
    }

    fn current_update(&self) -> Option<&Outdated> {
        self.updates.radar.as_ref().and_then(|r| r.items.get(self.updates.list.sel))
    }

    /// Run the queued manifest installs. sudo plans on Linux/macOS go through the real
    /// terminal one by one (visible prompt, no silent escalation).
    fn continue_restore(&mut self, ctx: &mut Ctx) -> Cmd {
        if let Some(plan) = self.restore_queue.first().cloned() {
            if plan.needs_admin && !util::is_admin() && !cfg!(windows) {
                self.restore_queue.remove(0);
                return Cmd::Foreground(plan.command.clone(), TAG_MANIFEST_FG);
            }
        }
        if self.restore_queue.is_empty() {
            self.spawn_manifest_preview();
            return Cmd::None;
        }
        let plans = std::mem::take(&mut self.restore_queue);
        let manifest = self.manifest.manifest.clone();
        self.spawn_job(SLOT_ACTION, "Installing apps from manifest", move |r| {
            let mut ok = 0;
            let mut fail = Vec::new();
            for p in &plans {
                r.progress(ok, plans.len(), format!("Installing via {}", p.manager));
                match install::run(p) {
                    Ok(_) => ok += 1,
                    Err(e) => fail.push(format!("{}: {e}", p.manager)),
                }
            }
            let msg = if fail.is_empty() {
                format!("Installed {ok} app(s)")
            } else {
                format!("Installed {ok} of {} app(s); failed: {}", plans.len(), fail.join(" / "))
            };
            r.send(Ev::Done("Manifest restore".into(), if fail.is_empty() { Ok(msg) } else { Err(msg) }));
            if let Some(m) = manifest {
                let installed: Vec<String> = crate::uninstall::list().into_iter().map(|p| p.name).collect();
                let offers = install::offered();
                let avail = |name: &str| offers.iter().any(|x| x.plan.as_ref().is_some_and(|p| p.manager == name));
                let items = manifest::restore_items(&m, &installed, install::platform(), &avail);
                r.send(Ev::Manifest(Box::new(m), items));
            }
        });
        let _ = ctx;
        Cmd::None
    }

    fn pane_list(&mut self) -> Option<&mut ListView> {
        match self.tool {
            T_TREE => Some(&mut self.tree.list),
            T_DUPES => Some(&mut self.dupes.list),
            T_LOCKS => Some(&mut self.locks.list),
            T_MANIFEST => Some(&mut self.manifest.list),
            T_UPDATES => Some(&mut self.updates.list),
            T_HISTORY => Some(&mut self.history.list),
            T_NET => Some(&mut self.net.list),
            T_SESSIONS => Some(&mut self.slist),
            T_SMART => Some(&mut self.smart.list),
            T_TREEMAP => Some(&mut self.treemap.list),
            T_PLANS => {
                if self.plans.preview {
                    None
                } else {
                    Some(&mut self.plans.list)
                }
            }
            _ => None,
        }
    }

    fn render_pane(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let border = if self.focus { focused_block } else { block };
        match self.tool {
            T_TREE => self.render_tree(f, area, border),
            T_DUPES => self.render_dupes(f, area, border),
            T_LOCKS => self.render_locks(f, area, border),
            T_MANIFEST => self.render_manifest(f, area, border),
            T_UPDATES => self.render_updates(f, area, border),
            T_BOOT => self.render_boot(f, area, border),
            T_HISTORY => self.render_history(f, area, border),
            T_NET => self.render_net(f, area, border),
            T_SESSIONS => self.render_sessions(f, area, border),
            T_SMART => self.render_smart(f, area, border),
            T_TREEMAP => self.render_treemap(f, area, border),
            T_PLANS => self.render_plans(f, area, border),
            _ => {}
        }
        let _ = ctx;
    }

    fn render_tree(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(3)]).areas(area);
        let title = format!(
            "Disk tree · {} · {} entries{}",
            self.tree.path.display(),
            self.tree.entries.len(),
            if self.tree.loading { " · measuring..." } else { "" }
        );
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  read-only: Enter opens a folder, Backspace goes up, q moves the selected item to quarantine",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let budget = content_width(main);
        let size_w = 12;
        let kind_w = 3;
        let name_w = budget.saturating_sub(1 + kind_w + 1 + size_w);
        let rows: Vec<Line<'static>> = self
            .tree
            .entries
            .iter()
            .map(|e| {
                Line::from(vec![
                    Span::styled(format!(" {} ", if e.is_dir { "▸" } else { "·" }), Style::new().fg(if e.is_dir { ACCENT } else { DIM })),
                    size_span(e.bytes, true),
                    Span::raw("  "),
                    Span::styled(fit(&e.name, name_w), Style::new().fg(BRIGHT)),
                ])
            })
            .collect();
        self.tree.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(e) = self.tree.entries.get(self.tree.list.sel) {
            d.push(Line::from(e.path.display().to_string()).fg(ACCENT));
            d.push(Line::from(format!("{} · {}", if e.is_dir { "folder" } else { "file" }, util::fmt_size(e.bytes))).fg(TEXT));
            d.push(Line::from("q moves it to quarantine (restorable in Backups). Nothing is deleted for good.").fg(DIM));
        } else if self.tree.loading {
            d.push(Line::from("Measuring folders...").fg(DIM));
        } else {
            d.push(Line::from("This folder is empty or not readable.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Selected")), detail);
    }

    fn render_dupes(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(4)]).areas(area);
        let total_wasted: u64 = self.dupes.groups.iter().map(|g| g.wasted()).sum();
        let title = format!(
            "Duplicates · home folder, files from 1 MiB{} · {} group(s) · {} reclaimable",
            if self.dupes.scanned { "" } else { " · scanning..." },
            self.dupes.groups.len(),
            util::fmt_size(total_wasted)
        );
        let marked = self.dupes.marks.iter().filter(|m| **m).count();
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                format!(
                    "  {marked} group(s) marked · Space marks · a all · n none · q moves extra copies to quarantine (first copy stays)"
                ),
                Style::new().fg(DIM),
            ))),
            head,
        );
        let budget = content_width(main);
        let size_w = 12;
        let waste_w = 13;
        let name_w = budget.saturating_sub(4 + 2 + size_w + waste_w);
        let rows: Vec<Line<'static>> = self
            .dupes
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let first = g.files.first().map(|p| p.display().to_string()).unwrap_or_default();
                Line::from(vec![
                    checkbox(*self.dupes.marks.get(i).unwrap_or(&false)),
                    size_span(g.size, true),
                    Span::styled(format!(" {} copies", fit(&format!("{}", g.files.len()), 7)), Style::new().fg(ACCENT)),
                    Span::styled(format!(" {:>8} ", util::fmt_size(g.wasted())), Style::new().fg(WARN)),
                    Span::styled(fit(&first, name_w.saturating_sub(10)), Style::new().fg(BRIGHT)),
                ])
            })
            .collect();
        self.dupes.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(g) = self.dupes.groups.get(self.dupes.list.sel) {
            d.push(Line::from(format!("SHA-256 {}… · {} byte(s) each", &g.hash[..16.min(g.hash.len())], g.size)).fg(DIM));
            for (i, p) in g.files.iter().enumerate().take(3) {
                d.push(Line::from(vec![
                    Span::styled(if i == 0 { " keep   " } else { " extra  " }, Style::new().fg(if i == 0 { OK } else { WARN })),
                    Span::raw(p.display().to_string()),
                ]));
            }
            if g.files.len() > 3 {
                d.push(Line::from(format!(" ... and {} more copy/copies", g.files.len() - 3)).fg(DIM));
            }
        } else if !self.dupes.scanned {
            d.push(Line::from("Scanning the home folder for equal-size files and hashing them...").fg(DIM));
        } else {
            d.push(Line::from("No duplicate files found.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Group")), detail);
    }

    fn render_locks(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(3), Constraint::Min(4), Constraint::Length(3)]).areas(area);
        let cursor = if self.focus { "▏" } else { "" };
        let input = Line::from(vec![
            Span::styled(" Path  ", Style::new().fg(DIM)),
            Span::styled(format!("{}{cursor}", self.locks.input), Style::new().fg(BRIGHT)),
        ]);
        f.render_widget(
            Paragraph::new(vec![input, Line::from("  type a file or folder path, Enter checks who keeps it open".to_string()).fg(DIM)])
                .block(block("Which process blocks this path?")),
            head,
        );
        let budget = content_width(main);
        let pid_w = 8;
        let kind_w = 9;
        let name_w = budget.saturating_sub(4 + pid_w + kind_w).max(12);
        let rows: Vec<Line<'static>> = self
            .locks
            .holders
            .iter()
            .map(|h| {
                Line::from(vec![
                    Span::styled(format!(" pid {:<6}", h.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".into())), Style::new().fg(DIM)),
                    Span::styled(format!(" {:<9}", h.kind), Style::new().fg(if h.kind == "service" { WARN } else { ACCENT })),
                    Span::styled(fit(&h.name, name_w), Style::new().fg(BRIGHT)),
                ])
            })
            .collect();
        let title = match &self.locks.checked {
            Some(p) if self.locks.holders.is_empty() => format!("No lock found · {}", util::ellipsize(&p.display().to_string(), 60)),
            Some(p) => format!("In use by {} process(es) · {}", self.locks.holders.len(), util::ellipsize(&p.display().to_string(), 60)),
            None => "No path checked yet".to_string(),
        };
        self.locks.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(p) = &self.locks.checked {
            d.push(
                Line::from(locks::explain(p, &self.locks.holders).unwrap_or_else(|| "Nothing keeps this path open right now.".into()))
                    .fg(if self.locks.holders.is_empty() { OK } else { WARN }),
            );
        }
        d.push(
            Line::from("Uses the Windows Restart Manager (same list as Task Manager) or lsof/fuser. Broom never force-closes anything.")
                .fg(DIM),
        );
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Result")), detail);
    }

    fn render_manifest(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(5)]).areas(area);
        let count = self.manifest.manifest.as_ref().map(|m| m.apps.len()).unwrap_or(0);
        let when = self.manifest.manifest.as_ref().map(|m| m.exported_at.clone()).unwrap_or_default();
        let title = if self.manifest.loading {
            "Manifest · working...".to_string()
        } else if count == 0 {
            "Manifest · no export yet - press e to export the installed apps".to_string()
        } else {
            format!("Manifest · {count} catalog app(s) · exported {when}")
        };
        f.render_widget(Paragraph::new(Line::from(Span::styled("  e exports the installed catalog apps to the data folder · i restores the applicable ones after a preview (network only after confirm)", Style::new().fg(DIM)))), head);
        let budget = content_width(main);
        let status_w = 22;
        let name_w = budget.saturating_sub(4 + 1 + status_w).max(16);
        let rows: Vec<Line<'static>> = self
            .manifest
            .items
            .iter()
            .map(|it| {
                let (mark, color, text) = match it.status {
                    "install" => ("+", OK, format!("install via {}", it.plan.as_ref().map(|p| p.manager).unwrap_or("?"))),
                    "already installed" => ("=", DIM, "already installed".to_string()),
                    _ => ("-", WARN, "unavailable".to_string()),
                };
                Line::from(vec![
                    Span::styled(format!(" {mark} "), Style::new().fg(color).bold()),
                    Span::styled(fit(&it.app.name, name_w), Style::new().fg(BRIGHT)),
                    Span::styled(fit(&format!(" ({})", it.app.installed_as), 26), Style::new().fg(DIM)),
                    Span::styled(fit(&text, status_w), Style::new().fg(color)),
                ])
            })
            .collect();
        self.manifest.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(it) = self.manifest.items.get(self.manifest.list.sel) {
            d.push(Line::from(it.app.name.clone()).fg(ACCENT).bold());
            if let Some(p) = &it.plan {
                d.push(Line::from(p.display()).fg(ACCENT2));
                d.push(Line::from(p.note.clone()).fg(DIM));
            } else if !it.reason.is_empty() {
                d.push(Line::from(it.reason.clone()).fg(WARN));
            } else {
                d.push(Line::from("Already installed on this machine.").fg(DIM));
            }
        } else {
            d.push(Line::from("The manifest stores catalog keys and names only - no versions, no personal data.").fg(DIM));
            d.push(Line::from("Restoring maps each key to this PC's package manager (winget / brew / flatpak / apt).").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn render_updates(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(4)]).areas(area);
        let (title, notes) = match &self.updates.radar {
            Some(r) => (format!("Updates · {} outdated · source: {}", r.items.len(), r.source), r.notes.clone()),
            None => ("Updates · checking...".to_string(), vec![]),
        };
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  Enter shows the exact update command and asks for confirmation before anything runs",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let budget = content_width(main);
        let ver_w = 23;
        let mgr_w = 8;
        let name_w = budget.saturating_sub(4 + mgr_w + ver_w + 16).max(16);
        let rows: Vec<Line<'static>> = self
            .updates
            .radar
            .as_ref()
            .map(|r| {
                r.items
                    .iter()
                    .map(|o| {
                        Line::from(vec![
                            Span::styled(format!(" {} ", o.manager), Style::new().fg(if o.manager == "apt" { WARN } else { ACCENT })),
                            Span::styled(fit(&o.name, name_w), Style::new().fg(BRIGHT)),
                            Span::styled(format!(" {}", fit(&o.id, 26)), Style::new().fg(DIM)),
                            Span::styled(
                                format!(" {} -> {}", if o.installed.is_empty() { "?" } else { &o.installed }, o.available),
                                Style::new().fg(OK),
                            ),
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.updates.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(o) = self.current_update() {
            d.push(Line::from(format!("{}  ({})", o.name, o.id)).fg(ACCENT).bold());
            match Self::update_plan(o) {
                Ok(p) => {
                    d.push(Line::from(p.display()).fg(ACCENT2));
                    d.push(Line::from(p.note).fg(DIM));
                }
                Err(e) => d.push(Line::from(e).fg(WARN)),
            }
        } else if !notes.is_empty() {
            for n in notes {
                d.push(Line::from(n).fg(DIM));
            }
        } else if self.updates.radar.is_some() {
            d.push(Line::from("All apps are up to date, or no package manager was found.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn render_boot(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let mut l: Vec<Line> = Vec::new();
        let title = match &self.boot {
            None => "Boot time · reading...".to_string(),
            Some(r) => format!(
                "Boot time · {} · {} of {} startup item(s) enabled · {} idea(s)",
                r.source,
                r.startup_enabled,
                r.startup_total,
                r.suggestions.len()
            ),
        };
        if let Some(r) = &self.boot {
            l.push(Line::from("Recent boots").fg(ACCENT).bold());
            if r.samples.is_empty() {
                l.push(Line::from("  no boot samples recorded").fg(DIM));
            }
            for s in &r.samples {
                let ratio = (s.seconds / 60.0).clamp(0.05, 1.0);
                l.push(Line::from(vec![
                    Span::styled(format!("  {:<16} ", s.when), Style::new().fg(DIM)),
                    Span::styled(format!("{:>6.1}s ", s.seconds), Style::new().fg(if s.seconds > 30.0 { WARN } else { OK })),
                    Span::styled(bar(ratio, 16), Style::new().fg(if s.seconds > 30.0 { WARN } else { ACCENT })),
                    Span::styled(format!(" {}", s.detail), Style::new().fg(TEXT)),
                ]));
            }
            if let (Some(last), Some(avg)) = (r.last_secs, r.average_secs) {
                l.push(Line::from(format!("  Last {last:.1}s · average {avg:.1}s")).fg(TEXT));
            }
            if !r.slowest.is_empty() {
                l.push(Line::default());
                l.push(Line::from("Slowest boot units").fg(ACCENT).bold());
                for s in &r.slowest {
                    l.push(Line::from(vec![
                        Span::styled(format!("  {:>7.2}s ", s.seconds), Style::new().fg(if s.seconds > 5.0 { WARN } else { TEXT })),
                        Span::raw(s.unit.clone()),
                    ]));
                }
            }
            l.push(Line::default());
            l.push(Line::from("Optimization ideas").fg(ACCENT).bold());
            if r.suggestions.is_empty() {
                l.push(Line::from("  No startup or boot problems found. Keep the autostart list small.").fg(DIM));
            }
            for s in &r.suggestions {
                let col = match s.severity.as_str() {
                    "high" => BAD,
                    "medium" => WARN,
                    _ => ACCENT,
                };
                l.push(Line::from(vec![
                    Span::styled(format!("  [{}] ", s.severity), Style::new().fg(col).bold()),
                    Span::styled(s.title.clone(), Style::new().fg(TEXT).bold()),
                ]));
                l.push(Line::from(format!("        {}", s.detail)).fg(TEXT));
                l.push(Line::from(format!("        -> {}", s.action)).fg(DIM));
            }
            l.push(Line::default());
            l.push(
                Line::from(format!(
                    "  Autostart: {} of {} entries enabled. Slow boots often come from these apps; manage them in Applications -> Startup.",
                    r.startup_enabled, r.startup_total
                ))
                .fg(TEXT),
            );
            for a in r.startup.iter().filter(|s| s.enabled) {
                let cat = if a.broken { "missing file".to_string() } else { a.category.clone() };
                l.push(Line::from(vec![
                    Span::styled(format!("  - {} ", a.name), Style::new().fg(TEXT)),
                    Span::styled(format!("({cat}) "), Style::new().fg(if a.broken { BAD } else { DIM })),
                    Span::styled(boot::short_command(&a.command, 70), Style::new().fg(DIM)),
                ]));
            }
            for n in &r.notes {
                l.push(Line::from(format!("  {n}")).fg(DIM));
            }
        }
        f.render_widget(Paragraph::new(l).scroll((self.boot_scroll, 0)).wrap(Wrap { trim: true }).block(b(&title)), area);
    }

    fn render_history(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(6)]).areas(area);
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  s records a new doctor snapshot now · doctor scans stay read-only",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let budget = content_width(main);
        let rows: Vec<Line<'static>> = self
            .history
            .snaps
            .iter()
            .map(|s| {
                let free: u64 = s.disks.iter().filter(|d| d.total > 1 << 30).map(|d| d.free).sum();
                let c = if s.score >= 85 {
                    OK
                } else if s.score >= 65 {
                    WARN
                } else {
                    BAD
                };
                Line::from(vec![
                    Span::styled(format!(" {} ", fit(&s.time, 16)), Style::new().fg(DIM)),
                    Span::styled(format!(" {:>3} ", s.score), Style::new().fg(INK).bg(c).add_modifier(Modifier::BOLD)),
                    Span::styled(format!("  {} critical · {} warning · {} advice", s.critical, s.warning, s.advice), Style::new().fg(TEXT)),
                    Span::styled(format!(" · {} free", util::fmt_size(free)), Style::new().fg(DIM)),
                ])
            })
            .collect();
        let title = format!("History · {} snapshot(s) · Enter none, ↑↓ scrolls the list", self.history.snaps.len());
        self.history.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(t) = &self.history.trend {
            d.push(Line::from(t.summary()).fg(ACCENT).bold());
            for w in t.new_warnings.iter().take(2) {
                d.push(Line::from(format!("+ {w}")).fg(BAD));
            }
            for w in t.resolved_warnings.iter().take(2) {
                d.push(Line::from(format!("- {w}")).fg(OK));
            }
        } else if self.history.snaps.is_empty() {
            d.push(Line::from("No snapshots yet. Press s to save the first one; later runs compare against it.").fg(DIM));
        } else {
            d.push(Line::from("One snapshot saved. Save another one later to see a trend.").fg(DIM));
        }
        let _ = budget;
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Trend")), detail);
    }

    fn render_net(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [checks_area, main, detail] = Layout::vertical([Constraint::Length(7), Constraint::Min(4), Constraint::Length(3)]).areas(area);
        let mut checks: Vec<Line> = Vec::new();
        if let Some(r) = &self.net.report {
            for c in &r.checks {
                let (mark, color) = match c.ok {
                    Some(true) => ("ok", OK),
                    Some(false) => ("!!", BAD),
                    None => ("--", DIM),
                };
                checks.push(Line::from(vec![
                    Span::styled(format!("  [{mark:<2}] {:<16}", c.name), Style::new().fg(color)),
                    Span::raw(c.detail.clone()),
                ]));
            }
        } else {
            checks.push(Line::from("  testing gateway, DNS, internet and open sockets...").fg(DIM));
        }
        let title = match &self.net.report {
            Some(r) => format!("Checks · {} · gateway {}", r.time, r.gateway.clone().unwrap_or_else(|| "-".into())),
            None => "Checks".to_string(),
        };
        f.render_widget(Paragraph::new(checks).block(b(&title)), checks_area);
        let budget = content_width(main);
        let proc_w = 18;
        let state_w = 11;
        let addr_w = budget.saturating_sub(1 + 4 + state_w + proc_w + 1).max(20);
        let rows: Vec<Line<'static>> = self
            .net
            .report
            .as_ref()
            .map(|r| {
                r.connections
                    .iter()
                    .map(|c| {
                        Line::from(vec![
                            Span::styled(format!(" {:<4}", c.proto), Style::new().fg(DIM)),
                            Span::styled(
                                fit(&c.state, state_w),
                                Style::new().fg(if c.state.eq_ignore_ascii_case("listen") { ACCENT } else { TEXT }),
                            ),
                            Span::styled(fit(&format!("{} -> {}", c.local, c.remote), addr_w), Style::new().fg(TEXT)),
                            Span::styled(format!(" {:<18}", c.process), Style::new().fg(BRIGHT)),
                            Span::styled(
                                match c.pid {
                                    Some(p) => format!(" {p}"),
                                    None => String::new(),
                                },
                                Style::new().fg(DIM),
                            ),
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        let n = self.net.report.as_ref().map(|r| r.connections.len()).unwrap_or(0);
        self.net.list.render(f, main, b(&format!("Connections · {n} open socket(s)")), rows);
        let mut d = Vec::new();
        if let Some(r) = &self.net.report {
            if r.baseline_diff.is_empty() {
                d.push(
                    Line::from("b saves a baseline; the next run compares against it (before/after a repair). r reruns the tests.").fg(DIM),
                );
            } else {
                for line in r.baseline_diff.iter().take(2) {
                    d.push(Line::from(format!("  {line}")).fg(WARN));
                }
            }
            for n in r.notes.iter().take(1) {
                d.push(Line::from(format!("  {n}")).fg(DIM));
            }
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Before / after")), detail);
    }

    fn render_sessions(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [main, detail] = Layout::vertical([Constraint::Min(4), Constraint::Length(5)]).areas(area);
        let rows: Vec<Line<'static>> = self
            .sessions
            .iter()
            .map(|s| {
                let state = if s.rolled_back_at.is_some() {
                    Span::styled(" rolled back", Style::new().fg(OK))
                } else {
                    Span::styled(" open", Style::new().fg(ACCENT))
                };
                Line::from(vec![
                    Span::styled(format!(" {} ", fit(&s.started, 19)), Style::new().fg(BRIGHT)),
                    Span::styled(
                        format!(
                            "{} tweak(s) · {} registry set(s) · {} quarantine set(s)",
                            s.tweaks.len(),
                            s.registry_sets.len(),
                            s.quarantine_sets.len()
                        ),
                        Style::new().fg(TEXT),
                    ),
                    state,
                ])
            })
            .collect();
        let title = format!("Sessions · {} · Enter rolls back the whole session", self.sessions.len());
        self.slist.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(s) = self.sessions.get(self.slist.sel) {
            d.push(Line::from(format!("Session {} · started {}", s.id, s.started)).fg(ACCENT).bold());
            for t in &s.tweaks {
                d.push(Line::from(format!("  tweak  {}", t.name)).fg(TEXT));
            }
            for r in &s.registry_sets {
                d.push(Line::from(format!("  registry backup  {r}")).fg(TEXT));
            }
            for q in &s.quarantine_sets {
                d.push(Line::from(format!("  quarantine  {q}")).fg(TEXT));
            }
            if s.is_empty() {
                d.push(Line::from("  no rollbackable change recorded").fg(DIM));
            }
        } else {
            d.push(Line::from("Every tweak, registry backup and quarantine set of a session is bundled here.").fg(DIM));
            d.push(Line::from("Rollback restores them together: tweaks undone, registry re-imported, files put back.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Timeline")), detail);
    }

    fn render_smart(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(5)]).areas(area);
        let warnings: usize = self.smart.trends.iter().map(|t| t.warnings.len()).sum();
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  s records a sample in the SMART history · warnings appear when values get worse than the oldest sample",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let budget = content_width(main);
        let rows: Vec<Line<'static>> = self
            .smart
            .trends
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let d = self.smart.disks.get(i);
                let warn = if t.warnings.is_empty() { "" } else { "!" };
                Line::from(vec![
                    Span::styled(format!(" {warn:<2}"), Style::new().fg(if t.warnings.is_empty() { OK } else { BAD }).bold()),
                    Span::styled(fit(&t.model, budget.saturating_sub(58).max(16)), Style::new().fg(BRIGHT)),
                    Span::styled(format!(" {:<5}", d.map(|x| x.media.as_str()).unwrap_or("")), Style::new().fg(ACCENT)),
                    Span::styled(format!(" {:<10}", d.map(|x| x.health.as_str()).unwrap_or("")), Style::new().fg(TEXT)),
                    Span::styled(
                        format!(" wear {}", t.wear_last.map(|w| format!("{w}%")).unwrap_or_else(|| "-".into())),
                        Style::new().fg(if t.wear_last.is_some_and(|w| w >= 80) { BAD } else { TEXT }),
                    ),
                    Span::styled(
                        format!("  temp {}", t.temp_c.map(|c| format!("{c} °C")).unwrap_or_else(|| "-".into())),
                        Style::new().fg(if t.temp_c.is_some_and(|c| c >= 65) { WARN } else { TEXT }),
                    ),
                    Span::styled(
                        format!("  realloc {}", d.and_then(|x| x.reallocated).map(|r| r.to_string()).unwrap_or_else(|| "-".into())),
                        Style::new().fg(TEXT),
                    ),
                ])
            })
            .collect();
        let title = format!(
            "Disk trend · {} drive(s) · {warnings} warning(s) · {} stored sample(s){}",
            self.smart.disks.len(),
            self.smart.history_len,
            if self.smart.loaded { "" } else { " · reading..." }
        );
        self.smart.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some(t) = self.smart.trends.get(self.smart.list.sel) {
            if t.warnings.is_empty() {
                d.push(Line::from("No degradation since the oldest stored sample.").fg(OK));
            } else {
                for w in &t.warnings {
                    d.push(Line::from(format!("! {w}")).fg(BAD));
                }
            }
            d.push(
                Line::from(format!("Since history: wear {:+} point(s), reallocated {:+} sector(s)", t.wear_delta, t.reallocated_delta))
                    .fg(if t.wear_delta > 0 { WARN } else { DIM }),
            );
        } else {
            d.push(
                Line::from(
                    "No disk metrics available. Windows reads storage reliability counters; Linux/macOS use smartctl when installed.",
                )
                .fg(DIM),
            );
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn handle_event(&mut self, e: Ev, ctx: &mut Ctx) {
        match e {
            Ev::Tree { path, entries } => {
                if self.tree.path == path {
                    self.tree.loading = false;
                    self.tree.scanned = true;
                    self.tree.entries = entries;
                    self.tree.list.set_len(self.tree.entries.len());
                    self.tree.list.sel = 0;
                    self.tree.list.offset = 0;
                }
            }
            Ev::Treemap { path, entries } => {
                if self.treemap.path == path {
                    self.treemap.loading = false;
                    self.treemap.scanned = true;
                    self.treemap.entries = entries;
                    self.treemap.list.set_len(self.treemap.entries.len());
                    self.treemap.list.sel = 0;
                    self.treemap.list.offset = 0;
                }
            }
            Ev::Dupes(groups) => {
                self.dupes.marks = vec![false; groups.len()];
                self.dupes.groups = groups;
                self.dupes.scanned = true;
                self.dupes.list.sel = 0;
                self.dupes.list.offset = 0;
            }
            Ev::Manifest(m, items) => {
                self.manifest.loading = false;
                self.manifest.manifest = Some(*m);
                self.manifest.items = items;
                self.manifest.list.sel = 0;
            }
            Ev::Updates(r) => {
                let n = r.items.len();
                self.updates.radar = Some(r);
                self.updates.list.sel = 0;
                ctx.toast(format!("Update radar: {n} outdated app(s)"));
            }
            Ev::Boot(r) => self.boot = Some(*r),
            Ev::History(snaps, trend) => {
                self.history.loaded = true;
                self.history.snaps = snaps;
                self.history.trend = trend;
                self.history.list.sel = self.history.snaps.len().saturating_sub(1);
            }
            Ev::HistorySaved(Ok(s)) => {
                ctx.toast(format!("Snapshot saved · score {} / 100", s.score));
                self.reload_history();
                self.history.list.sel = self.history.snaps.len().saturating_sub(1);
            }
            Ev::HistorySaved(Err(e)) => ctx.error(e),
            Ev::Net(r) => {
                self.net.loaded = true;
                self.net.report = Some(*r);
                self.net.list.sel = 0;
            }
            Ev::Smart { disks, trends, history_len } => {
                self.smart.loaded = true;
                self.smart.disks = disks;
                self.smart.trends = trends;
                self.smart.history_len = history_len;
                self.smart.list.sel = 0;
            }
            Ev::SmartSaved(Ok(snap)) => {
                let hist = smart::load_history();
                let trends = smart::build_trends(&hist, &snap.disks);
                let n = snap.disks.len();
                self.smart.disks = snap.disks;
                self.smart.trends = trends;
                self.smart.history_len = hist.len();
                self.smart.loaded = true;
                ctx.toast(format!("SMART sample stored ({n} drive(s))"));
            }
            Ev::SmartSaved(Err(e)) => ctx.error(e),
            Ev::Sessions(s) => self.sessions = s,
            Ev::Plans(list) => {
                self.plans.plans = list;
                self.plans.loaded = true;
                self.plans.loading = false;
                self.plans.list.set_len(self.plans.plans.len());
                self.plans.list.sel = self.plans.list.sel.min(self.plans.plans.len().saturating_sub(1));
            }
            Ev::PlanPreview(key, steps) => {
                if self.plans.preview && self.plans.preview_for.as_deref() == Some(key.as_str()) {
                    self.plans.steps = steps;
                    self.plans.preview_loading = false;
                }
            }
            Ev::PlanDone(res) => {
                self.plans.running = false;
                match res {
                    Ok(rep) => {
                        let score = rep.score.map(|s| format!(" · score {s} / 100")).unwrap_or_default();
                        ctx.toast(format!(
                            "Plan {} {}: {} freed · {} tweak(s){}",
                            rep.name,
                            if rep.dry_run { "preview" } else { "done" },
                            util::fmt_size(rep.bytes),
                            rep.tweaks_applied,
                            score
                        ));
                        self.plans.preview = true;
                        self.plans.preview_loading = false;
                        self.plans.preview_for = Some(rep.name.clone());
                        self.plans.report = Some(rep);
                    }
                    Err(e) => ctx.error(format!("Plan failed: {e}")),
                }
            }
            Ev::Done(label, Ok(m)) => ctx.toast(format!("{label}: {m}")),
            Ev::Done(label, Err(e)) => ctx.error(format!("{label}: {e}")),
        }
    }

    fn job_finished(&mut self, slot: usize) {
        match slot {
            T_TREE => self.tree.loading = false,
            T_MANIFEST => self.manifest.loading = false,
            T_TREEMAP => self.treemap.loading = false,
            T_PLANS => {
                self.plans.loading = false;
                self.plans.preview_loading = false;
                self.plans.running = false;
            }
            _ => {}
        }
    }

    fn render_treemap(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(3)]).areas(area);
        let title = format!(
            "Treemap · {} · {} entries{}",
            util::ellipsize(&self.treemap.path.display().to_string(), 60),
            self.treemap.entries.len(),
            if self.treemap.loading { " · measuring..." } else { "" }
        );
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  read-only: Enter zooms into a folder, Backspace goes up, ↑↓ selects by size, q moves the selected item to quarantine",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let rows: Vec<Line<'static>> = if self.treemap.entries.is_empty() {
            let msg = if self.treemap.loading {
                "Measuring folder sizes in the background... (other tools stay usable, Esc goes back)"
            } else {
                "This folder is empty, not readable or has no sized entries."
            };
            vec![Line::default(), Line::from(format!("  {msg}")).fg(DIM)]
        } else {
            self.treemap.list.set_len(self.treemap.entries.len());
            let inner = b(&title).inner(main);
            treemap::render(&self.treemap.entries, inner.width, inner.height)
                .into_iter()
                .map(|s| Line::from(Span::styled(s, Style::new().fg(TEXT))))
                .collect()
        };
        f.render_widget(Paragraph::new(rows).block(b(&title)), main);
        let mut d = Vec::new();
        if let Some(e) = self.treemap.entries.get(self.treemap.list.sel) {
            d.push(Line::from(util::ellipsize(&e.path.display().to_string(), content_width(area))).fg(ACCENT));
            d.push(
                Line::from(format!(
                    "{} · {} · selected {} of {} (largest first)",
                    if e.is_dir { "folder" } else { "file" },
                    util::fmt_size(e.bytes),
                    self.treemap.list.sel + 1,
                    self.treemap.entries.len()
                ))
                .fg(TEXT),
            );
            d.push(Line::from("q moves it to quarantine (restorable in Backups). Nothing is deleted for good.").fg(DIM));
        } else if self.treemap.loading {
            d.push(Line::from("Measuring folder sizes in the background...").fg(DIM));
        } else {
            d.push(Line::from("No entries to show.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Selected")), detail);
    }

    fn render_plans(&mut self, f: &mut Frame, area: Rect, b: fn(&str) -> ratatui::widgets::Block<'static>) {
        if self.plans.preview {
            let name = self.plans.preview_for.clone().unwrap_or_else(|| "Plan".into());
            let state = if self.plans.preview_loading {
                " · building preview..."
            } else if self.plans.running {
                " · running..."
            } else if self.plans.report.is_some() {
                " · result"
            } else {
                ""
            };
            let title = format!("Plan · {name}{state}");
            let mut l: Vec<Line<'static>> = Vec::new();
            if let Some(rep) = &self.plans.report {
                l.push(
                    Line::from(if rep.dry_run {
                        "Dry run - nothing was changed"
                    } else if rep.ok {
                        "Result - plan finished"
                    } else {
                        "Result - finished with problems"
                    })
                    .fg(ACCENT)
                    .bold(),
                );
                for line in &rep.lines {
                    l.push(Line::from(format!("  {line}")).fg(TEXT));
                }
                l.push(Line::default());
                l.push(
                    Line::from(format!(
                        "Freed {} · {} tweak(s) applied · health score {}",
                        util::fmt_size(rep.bytes),
                        rep.tweaks_applied,
                        rep.score.map(|s| format!("{s} / 100")).unwrap_or_else(|| "-".into())
                    ))
                    .fg(OK),
                );
                l.push(Line::default());
            }
            if self.plans.preview_loading && self.plans.steps.is_empty() {
                l.push(Line::from("Analyzing what this plan would change (read-only, runs in the background)...").fg(DIM));
                l.push(Line::from("You can press Esc and use another tool while it loads.").fg(DIM));
            } else if self.plans.steps.is_empty() && self.plans.report.is_none() {
                l.push(Line::from("No preview steps.").fg(DIM));
            }
            for s in &self.plans.steps {
                l.push(Line::from(vec![
                    Span::styled(format!(" {:<10}", s.section), Style::new().fg(ACCENT2)),
                    Span::styled(
                        if s.will_change { " changes " } else { " read-only " },
                        Style::new().fg(if s.will_change { WARN } else { OK }),
                    ),
                    Span::styled(s.title.clone(), Style::new().fg(BRIGHT)),
                ]));
                if !s.detail.is_empty() {
                    l.push(Line::from(format!("            {}", s.detail)).fg(DIM));
                }
            }
            f.render_widget(
                Paragraph::new(l)
                    .wrap(Wrap { trim: true })
                    .block(b(&title).title_bottom(Line::from(" x / Enter run plan · Esc back ").fg(DIM))),
                area,
            );
            return;
        }
        let [head, main, detail] = Layout::vertical([Constraint::Length(1), Constraint::Min(4), Constraint::Length(4)]).areas(area);
        f.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "  Enter previews a plan (read-only diff) · x in the preview runs it after confirmation · custom plans: data_dir/Plans/*.json",
                Style::new().fg(DIM),
            ))),
            head,
        );
        let rows: Vec<Line<'static>> = self
            .plans
            .plans
            .iter()
            .map(|(key, p)| {
                Line::from(vec![
                    Span::styled(format!(" {} ", if p.name == *key { "plan" } else { "file" }), Style::new().fg(ACCENT2)),
                    Span::styled(fit(key, 22), Style::new().fg(BRIGHT)),
                    Span::styled(fit(&p.description, content_width(main).saturating_sub(40).max(16)), Style::new().fg(DIM)),
                ])
            })
            .collect();
        let title = format!(
            "Plans · {} · preview first, run only after confirmation{}",
            self.plans.plans.len(),
            if self.plans.loading { " · reading..." } else { "" }
        );
        self.plans.list.render(f, main, b(&title), rows);
        let mut d = Vec::new();
        if let Some((_, p)) = self.plans.plans.get(self.plans.list.sel) {
            d.push(Line::from(format!("{}: {}", p.name, p.description)).fg(ACCENT));
            d.push(
                Line::from(format!(
                    "clean tier: {} · tweaks: {} · free up: {} · doctor check: {}",
                    p.clean.clone().unwrap_or_else(|| "none".into()),
                    if p.tweaks.is_empty() { "none".to_string() } else { p.tweaks.join(", ") },
                    if p.freeup { "yes" } else { "no" },
                    if p.doctor { "yes" } else { "no" }
                ))
                .fg(TEXT),
            );
            d.push(Line::from("Plans reference catalog keys only - no shell text. Unknown keys are rejected.").fg(DIM));
        } else {
            d.push(Line::from("No plans found. Built-ins: weekly-care, disk-rescue.").fg(DIM));
            d.push(Line::from(format!("Add your own JSON to {}", plan::dir().display())).fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }
}

impl Tab for ToolsTab {
    fn title(&self) -> &'static str {
        "Tools"
    }

    fn description(&self) -> &'static str {
        "Workbench: disk tree, treemap, duplicates, files, manifest, updates, boot, history, network, sessions, disk trend, plans."
    }

    fn activate(&mut self, _ctx: &mut Ctx) {
        // Nothing heavy happens when the tab opens: the tool list is instant.
    }

    fn busy(&self, tick: usize) -> Option<String> {
        if let Some(j) = self.jobs.get(self.tool).and_then(|j| j.as_ref()) {
            return Some(j.status(tick));
        }
        let running = self.running_jobs();
        if running == 0 {
            None
        } else if running == 1 {
            self.jobs.iter().flatten().next().map(|j| j.status(tick))
        } else {
            Some(format!("{running} background tool job(s) running - the UI stays responsive"))
        }
    }

    fn typing(&self) -> bool {
        self.focus && self.tool == T_LOCKS
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        for slot in 0..SLOTS {
            let (events, done) = match self.jobs.get_mut(slot).and_then(|j| j.as_mut()) {
                Some(j) => (j.poll(), j.is_finished()),
                None => (Vec::new(), false),
            };
            for e in events {
                self.handle_event(e, ctx);
            }
            if done {
                self.cancel_slot(slot);
                self.job_finished(slot);
            }
        }
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        let mut did = self.running_jobs() > 0;
        for slot in 0..SLOTS {
            self.cancel_slot(slot);
        }
        self.tree.loading = false;
        self.manifest.loading = false;
        self.treemap.loading = false;
        self.plans.loading = false;
        self.plans.preview_loading = false;
        self.plans.running = false;
        self.tree.pending = None;
        self.treemap.pending = None;
        self.dupes.pending.clear();
        self.updates.pending = None;
        self.plans.pending_run = None;
        self.session_pending = None;
        self.restore_queue.clear();
        if self.focus {
            self.focus = false;
            did = true;
        }
        did
    }

    fn explain(&self) -> Option<Explain> {
        Some(crate::explain::tool(self.tool))
    }

    fn command(&mut self, cmd: &str, _ctx: &mut Ctx) -> Cmd {
        let cmd = cmd.trim();
        if let Some(n) = cmd.strip_prefix("open ") {
            if let Ok(i) = n.trim().parse::<usize>() {
                if i < TOOLS.len() {
                    self.tool = i;
                    self.nav.sel = i;
                    self.focus = true;
                    self.load_current();
                }
            }
        } else if cmd == "reload" {
            self.load_current();
        } else if cmd == "list" {
            self.focus = false;
        }
        Cmd::None
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let nav_w = if area.width >= 96 { 24 } else { 20 };
        let [left, right] = Layout::horizontal([Constraint::Length(nav_w), Constraint::Min(24)]).areas(area);
        let rows: Vec<Line<'static>> = TOOLS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| {
                Line::from(vec![
                    Span::styled(format!(" {} ", i + 1), Style::new().fg(ACCENT2).bg(SURFACE).add_modifier(Modifier::BOLD)),
                    Span::styled(format!(" {name}"), Style::new().fg(BRIGHT)),
                ])
            })
            .collect();
        let nav_block = if self.focus { block("Tools · Esc back") } else { focused_block("Tools") };
        self.nav.render(f, left, nav_block, rows);
        self.render_pane(f, right, ctx);
    }

    fn sub(&mut self, dir: i32, _ctx: &mut Ctx) {
        if !self.focus {
            self.nav.move_by(dir);
            if self.tool != self.nav.sel {
                self.tool = self.nav.sel;
            }
        }
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        if !self.focus {
            if self.nav.nav(&k) {
                self.tool = self.nav.sel;
                return Cmd::None;
            }
            if matches!(k.code, KeyCode::Enter | KeyCode::Char('l') | KeyCode::Char(' ')) {
                self.focus = true;
                self.load_current();
            }
            return Cmd::None;
        }
        if k.code == KeyCode::Esc {
            self.focus = false;
            return Cmd::None;
        }
        match self.tool {
            T_TREE => {
                if self.tree.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Enter => {
                        if let Some(e) = self.tree.entries.get(self.tree.list.sel).filter(|e| e.is_dir) {
                            self.tree.path = e.path.clone();
                            self.load_tree();
                        }
                    }
                    KeyCode::Backspace => {
                        if let Some(parent) = self.tree.path.parent().filter(|p| *p != self.tree.path) {
                            self.tree.path = parent.to_path_buf();
                            self.load_tree();
                        }
                    }
                    KeyCode::Char('r') => self.load_tree(),
                    KeyCode::Char('q') | KeyCode::Delete => {
                        if let Some(e) = self.tree.entries.get(self.tree.list.sel).cloned() {
                            self.tree.pending = Some(e.path.clone());
                            return Cmd::Confirm(Confirm {
                                title: "Move to quarantine".into(),
                                body: vec![
                                    Line::from(format!(
                                        "Move '{}' ({}) to quarantine?",
                                        util::ellipsize(&e.name, 50),
                                        util::fmt_size(e.bytes)
                                    )),
                                    Line::from("It leaves this folder, but stays restorable in Backups -> Quarantine.").fg(OK),
                                ],
                                yes: "Quarantine".into(),
                                danger: false,
                                tag: TAG_TREE_Q,
                            });
                        }
                    }
                    _ => {}
                }
            }
            T_DUPES => {
                if self.dupes.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char(' ') => {
                        if let Some(m) = self.dupes.marks.get_mut(self.dupes.list.sel) {
                            *m = !*m;
                        }
                    }
                    KeyCode::Char('a') => self.dupes.marks.iter_mut().for_each(|m| *m = true),
                    KeyCode::Char('n') => self.dupes.marks.iter_mut().for_each(|m| *m = false),
                    KeyCode::Char('r') => {
                        self.cancel_slot(T_DUPES);
                        self.dupes.scanned = false;
                        self.dupes.groups.clear();
                        self.load_current();
                    }
                    KeyCode::Char('q') | KeyCode::Delete => {
                        let picked: Vec<DupGroup> =
                            self.dupes.groups.iter().zip(&self.dupes.marks).filter(|(_, m)| **m).map(|(g, _)| g.clone()).collect();
                        if picked.is_empty() {
                            ctx.toast("Mark duplicate groups with Space first");
                            return Cmd::None;
                        }
                        let extras: usize = picked.iter().map(|g| g.extras().len()).sum();
                        let bytes: u64 = picked.iter().map(|g| g.wasted()).sum();
                        self.dupes.pending = picked;
                        return Cmd::Confirm(Confirm {
                            title: "Quarantine duplicate copies".into(),
                            body: vec![
                                Line::from(format!("Move {extras} extra copy/copies ({}) to quarantine?", util::fmt_size(bytes))),
                                Line::from("The first copy of each group stays where it is.").fg(OK),
                                Line::from("Everything moved can be restored in Backups -> Quarantine.").fg(OK),
                            ],
                            yes: "Quarantine".into(),
                            danger: false,
                            tag: TAG_DUPES_Q,
                        });
                    }
                    _ => {}
                }
            }
            T_LOCKS => match k.code {
                KeyCode::Enter => {
                    let p = PathBuf::from(self.locks.input.trim());
                    if !self.locks.input.trim().is_empty() {
                        let abs = if p.is_absolute() { p } else { std::env::current_dir().unwrap_or_default().join(p) };
                        self.locks.holders = locks::who_locks(&abs);
                        self.locks.checked = Some(abs);
                        self.locks.list.sel = 0;
                    }
                }
                KeyCode::Backspace => {
                    self.locks.input.pop();
                }
                KeyCode::Char(c) => self.locks.input.push(c),
                KeyCode::Up | KeyCode::Down => {
                    let _ = self.locks.list.nav(&k);
                }
                _ => {}
            },
            T_MANIFEST => {
                if self.manifest.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('e') => self.spawn_manifest_export(),
                    KeyCode::Char('r') => self.load_manifest(),
                    KeyCode::Char('i') | KeyCode::Enter => {
                        let plans: Vec<Plan> =
                            self.manifest.items.iter().filter(|it| it.actionable()).filter_map(|it| it.plan.clone()).collect();
                        if plans.is_empty() {
                            ctx.toast("Nothing to restore - all applicable apps are already installed or unavailable");
                            return Cmd::None;
                        }
                        let names: Vec<String> =
                            self.manifest.items.iter().filter(|it| it.actionable()).map(|it| it.app.name.clone()).collect();
                        let mut body =
                            vec![Line::from(format!("Install {} app(s) from the manifest with this PC's package managers?", plans.len()))];
                        for n in names.iter().take(6) {
                            body.push(Line::from(format!("  • {n}")).fg(TEXT));
                        }
                        if names.len() > 6 {
                            body.push(Line::from(format!("  ... and {} more", names.len() - 6)).fg(DIM));
                        }
                        body.push(Line::default());
                        body.push(
                            Line::from("Downloads the packages from the internet. Exact commands are listed in the preview.").fg(WARN),
                        );
                        self.restore_queue = plans;
                        return Cmd::Confirm(Confirm {
                            title: "Restore apps".into(),
                            body,
                            yes: "Install".into(),
                            danger: false,
                            tag: TAG_MANIFEST_RESTORE,
                        });
                    }
                    _ => {}
                }
            }
            T_UPDATES => {
                if self.updates.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('r') => {
                        self.cancel_slot(T_UPDATES);
                        self.updates.radar = None;
                        self.load_current();
                    }
                    KeyCode::Enter => {
                        let Some(o) = self.current_update().cloned() else { return Cmd::None };
                        match Self::update_plan(&o) {
                            Err(e) => ctx.error(e),
                            Ok(plan) => {
                                let mut body = vec![
                                    Line::from(format!(
                                        "Update '{}' ({} -> {}) with {}?",
                                        o.name,
                                        if o.installed.is_empty() { "?" } else { &o.installed },
                                        o.available,
                                        plan.manager
                                    )),
                                    Line::from(plan.display()).fg(ACCENT2),
                                    Line::default(),
                                    Line::from("Downloads and updates the app from the internet.").fg(WARN),
                                    Line::from(plan.note.clone()).fg(DIM),
                                ];
                                if plan.needs_admin && !util::is_admin() && !cfg!(windows) {
                                    body.push(Line::from("The command runs visibly in the terminal (sudo prompt).").fg(WARN));
                                }
                                self.updates.pending = Some(plan);
                                return Cmd::Confirm(Confirm {
                                    title: "Update app".into(),
                                    body,
                                    yes: "Update".into(),
                                    danger: false,
                                    tag: TAG_UPDATE,
                                });
                            }
                        }
                    }
                    _ => {}
                }
            }
            T_BOOT => match k.code {
                KeyCode::Down | KeyCode::Char('j') => self.boot_scroll = self.boot_scroll.saturating_add(1),
                KeyCode::Up | KeyCode::Char('k') => self.boot_scroll = self.boot_scroll.saturating_sub(1),
                KeyCode::PageDown => self.boot_scroll = self.boot_scroll.saturating_add(10),
                KeyCode::PageUp => self.boot_scroll = self.boot_scroll.saturating_sub(10),
                KeyCode::Char('r') => {
                    self.cancel_slot(T_BOOT);
                    self.boot = None;
                    self.boot_scroll = 0;
                    self.load_current();
                }
                _ => {}
            },
            T_HISTORY => {
                if self.history.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('s') => {
                        if !self.any_job(SLOT_ACTION) {
                            self.spawn_job(SLOT_ACTION, "Running doctor scan and saving snapshot", |r| {
                                r.send(Ev::HistorySaved(history::record()))
                            });
                        }
                    }
                    KeyCode::Char('r') => self.reload_history(),
                    _ => {}
                }
            }
            T_NET => {
                if self.net.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('b') => match &self.net.report {
                        Some(r) => match netdiag::save_baseline(r) {
                            Ok(b) => {
                                ctx.toast(format!(
                                    "Baseline saved ({} connections). Changes after a repair will show up here.",
                                    b.connections
                                ));
                                self.net.report = None;
                                self.net.loaded = false;
                                self.load_current();
                            }
                            Err(e) => ctx.error(e),
                        },
                        None => ctx.toast("Run the checks first"),
                    },
                    KeyCode::Char('r') => {
                        self.cancel_slot(T_NET);
                        self.net.report = None;
                        self.net.loaded = false;
                        self.load_current();
                    }
                    _ => {}
                }
            }
            T_SESSIONS => {
                if self.slist.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('r') => self.reload_sessions(),
                    KeyCode::Enter => {
                        let Some(s) = self.sessions.get(self.slist.sel).cloned() else { return Cmd::None };
                        if s.is_empty() {
                            ctx.toast("This session has no rollbackable change");
                            return Cmd::None;
                        }
                        if s.rolled_back_at.is_some() {
                            ctx.toast("This session is already rolled back");
                            return Cmd::None;
                        }
                        self.session_pending = Some(s.id.clone());
                        return Cmd::Confirm(Confirm {
                            title: "Roll back session".into(),
                            body: vec![
                                Line::from(format!("Roll back session {} from {}?", s.id, s.started)),
                                Line::from(format!(
                                    "{} tweak(s) undone, {} registry backup set(s) re-imported, {} quarantine set(s) restored.",
                                    s.tweaks.len(),
                                    s.registry_sets.len(),
                                    s.quarantine_sets.len()
                                )),
                                Line::from("Backup sets are restored, never deleted.").fg(OK),
                            ],
                            yes: "Roll back".into(),
                            danger: true,
                            tag: TAG_SESSION_RB,
                        });
                    }
                    _ => {}
                }
            }
            T_SMART => {
                if self.smart.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Char('s') => {
                        if !self.any_job(SLOT_ACTION) {
                            self.spawn_job(SLOT_ACTION, "Recording SMART sample", |r| r.send(Ev::SmartSaved(smart::record_now())));
                        }
                    }
                    KeyCode::Char('r') => {
                        self.cancel_slot(T_SMART);
                        self.smart.loaded = false;
                        self.smart.disks.clear();
                        self.smart.trends.clear();
                        self.load_current();
                    }
                    _ => {}
                }
            }
            T_TREEMAP => {
                if self.treemap.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Enter => {
                        if let Some(e) = self.treemap.entries.get(self.treemap.list.sel).filter(|e| e.is_dir).cloned() {
                            self.treemap.path = e.path;
                            self.treemap.entries.clear();
                            self.treemap.list.sel = 0;
                            self.treemap.list.offset = 0;
                            self.treemap.scanned = false;
                            self.load_treemap();
                        }
                    }
                    KeyCode::Backspace => {
                        if let Some(parent) = self.treemap.path.parent().filter(|p| *p != self.treemap.path) {
                            self.treemap.path = parent.to_path_buf();
                            self.treemap.entries.clear();
                            self.treemap.list.sel = 0;
                            self.treemap.list.offset = 0;
                            self.treemap.scanned = false;
                            self.load_treemap();
                        }
                    }
                    KeyCode::Char('r') => {
                        self.treemap.scanned = false;
                        self.load_treemap();
                    }
                    KeyCode::Char('q') | KeyCode::Delete => {
                        if let Some(e) = self.treemap.entries.get(self.treemap.list.sel).cloned() {
                            self.treemap.pending = Some(e.path.clone());
                            return Cmd::Confirm(Confirm {
                                title: "Move to quarantine".into(),
                                body: vec![
                                    Line::from(format!(
                                        "Move '{}' ({}) to quarantine?",
                                        util::ellipsize(&e.name, 50),
                                        util::fmt_size(e.bytes)
                                    )),
                                    Line::from("It leaves this folder, but stays restorable in Backups -> Quarantine.").fg(OK),
                                ],
                                yes: "Quarantine".into(),
                                danger: false,
                                tag: TAG_TREEMAP_Q,
                            });
                        }
                    }
                    _ => {}
                }
            }
            T_PLANS => {
                if self.plans.preview {
                    match k.code {
                        KeyCode::Esc | KeyCode::Left | KeyCode::Backspace => {
                            if !self.plans.running {
                                self.cancel_slot(T_PLANS);
                                self.plans.preview_loading = false;
                            }
                            self.plans.preview = false;
                            self.plans.preview_for = None;
                            self.plans.steps.clear();
                            self.plans.report = None;
                        }
                        KeyCode::Char('x') | KeyCode::Enter => {
                            if self.plans.report.is_some() {
                                self.plans.preview = false;
                                self.plans.preview_for = None;
                                self.plans.steps.clear();
                                self.plans.report = None;
                                return Cmd::None;
                            }
                            if self.plans.preview_loading || self.plans.running {
                                ctx.toast(if self.plans.running { "Plan is already running" } else { "Preview is still loading" });
                                return Cmd::None;
                            }
                            let Some(key) = self.plans.preview_for.clone() else { return Cmd::None };
                            let Some((_, plan)) = self.plans.plans.iter().find(|(k, _)| k == &key).cloned() else {
                                return Cmd::None;
                            };
                            if let Err(errs) = plan::validate(&plan) {
                                ctx.error(format!("Plan rejected: {}", errs.join("; ")));
                                return Cmd::None;
                            }
                            let will = self.plans.steps.iter().filter(|s| s.will_change).count();
                            let mut body = vec![
                                Line::from(format!("Run plan '{}'?", plan.name)),
                                Line::from(format!("{} step(s) will change this PC; the rest are read-only checks.", will)).fg(TEXT),
                            ];
                            if !plan.description.is_empty() {
                                body.push(Line::from(plan.description.clone()).fg(DIM));
                            }
                            body.push(Line::default());
                            if bfs::dry() {
                                body.push(Line::from("Dry run is ON: the plan only reports what it would do.").fg(OK));
                            } else {
                                body.push(
                                    Line::from(
                                        "Clean items are removed, tweaks are journaled and reversible. Every run is recorded in a session.",
                                    )
                                    .fg(WARN),
                                );
                            }
                            self.plans.pending_run = Some(plan);
                            return Cmd::Confirm(Confirm {
                                title: "Run plan".into(),
                                body,
                                yes: "Run plan".into(),
                                danger: false,
                                tag: TAG_PLAN_RUN,
                            });
                        }
                        _ => {}
                    }
                } else {
                    if self.plans.list.nav(&k) {
                        return Cmd::None;
                    }
                    match k.code {
                        KeyCode::Enter => {
                            if let Some((key, plan)) = self.plans.plans.get(self.plans.list.sel).cloned() {
                                if let Err(errs) = plan::validate(&plan) {
                                    ctx.error(format!("Plan rejected: {}", errs.join("; ")));
                                    return Cmd::None;
                                }
                                self.cancel_slot(T_PLANS);
                                self.plans.preview = true;
                                self.plans.preview_for = Some(key.clone());
                                self.plans.steps.clear();
                                self.plans.report = None;
                                self.plans.preview_loading = true;
                                self.spawn_job(T_PLANS, "Building plan preview", move |r| {
                                    let steps = plan::preview(&plan);
                                    r.send(Ev::PlanPreview(key, steps));
                                });
                            }
                        }
                        KeyCode::Char('r') => {
                            self.plans.loaded = false;
                            self.load_plans();
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Cmd::None
    }

    fn confirmed(&mut self, tag: u32, ctx: &mut Ctx) -> Cmd {
        match tag {
            TAG_TREE_Q => {
                if let Some(p) = self.tree.pending.take() {
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would move {} to quarantine", p.display()));
                    } else {
                        match tree::quarantine(&p) {
                            Ok(e) => {
                                ctx.toast(format!(
                                    "Quarantined {} ({}) - restore in Backups",
                                    e.original.display(),
                                    util::fmt_size(e.bytes)
                                ));
                                self.load_tree();
                            }
                            Err(e) => ctx.error(e),
                        }
                    }
                }
            }
            TAG_DUPES_Q => {
                let groups = std::mem::take(&mut self.dupes.pending);
                if groups.is_empty() {
                    return Cmd::None;
                }
                if bfs::dry() {
                    let extras: usize = groups.iter().map(|g| g.extras().len()).sum();
                    ctx.toast(format!("Dry run: would move {extras} extra copy/copies to quarantine"));
                } else {
                    let sum = dupes::quarantine_extras(&groups);
                    if sum.failed.is_empty() {
                        ctx.toast(format!("Quarantined {} copy/copies ({}) - restore in Backups", sum.moved, util::fmt_size(sum.bytes)));
                    } else {
                        ctx.error(format!("Quarantined {} copy/copies, {} failed", sum.moved, sum.failed.len()));
                    }
                    self.dupes.scanned = false;
                    self.dupes.groups.clear();
                    self.load_current();
                }
            }
            TAG_MANIFEST_RESTORE => return self.continue_restore(ctx),
            TAG_MANIFEST_FG => {
                ctx.toast("Install command finished in the terminal - check its output there");
                return self.continue_restore(ctx);
            }
            TAG_UPDATE => {
                if let Some(plan) = self.updates.pending.take() {
                    if plan.needs_admin && !util::is_admin() && !cfg!(windows) {
                        return Cmd::Foreground(plan.command.clone(), TAG_UPDATE_FG);
                    }
                    self.spawn_job(SLOT_ACTION, "Updating app", move |r| {
                        r.progress(0, 0, format!("Updating via {}", plan.manager));
                        let res = install::run(&plan);
                        r.send(Ev::Done("Update".into(), res));
                        r.progress(0, 0, "Refreshing update radar");
                        r.send(Ev::Updates(updates::scan()));
                    });
                }
            }
            TAG_UPDATE_FG => {
                ctx.toast("Update command finished in the terminal - check its output there");
                if !self.any_job(SLOT_ACTION) {
                    self.spawn_job(SLOT_ACTION, "Refreshing update radar", |r| r.send(Ev::Updates(updates::scan())));
                }
            }
            TAG_SESSION_RB => {
                if let Some(id) = self.session_pending.take() {
                    match session::rollback(&id, bfs::dry()) {
                        Ok(rep) if rep.dry_run => ctx.toast(format!("Dry run: {} step(s) would be rolled back", rep.steps.len())),
                        Ok(rep) if rep.ok => {
                            ctx.toast(format!("Session {} rolled back ({} step(s))", id, rep.steps.len()));
                            self.reload_sessions();
                        }
                        Ok(rep) => {
                            let bad: Vec<String> = rep.steps.iter().filter(|s| !s.ok).map(|s| s.label.clone()).collect();
                            ctx.error(format!("Rollback partial - failed: {}", bad.join(", ")));
                            self.reload_sessions();
                        }
                        Err(e) => ctx.error(e),
                    }
                }
            }
            TAG_TREEMAP_Q => {
                if let Some(p) = self.treemap.pending.take() {
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would move {} to quarantine", p.display()));
                    } else {
                        match tree::quarantine(&p) {
                            Ok(e) => {
                                ctx.toast(format!(
                                    "Quarantined {} ({}) - restore in Backups",
                                    e.original.display(),
                                    util::fmt_size(e.bytes)
                                ));
                                self.treemap.entries.clear();
                                self.treemap.list.sel = 0;
                                self.load_treemap();
                            }
                            Err(e) => ctx.error(e),
                        }
                    }
                }
            }
            TAG_PLAN_RUN => {
                if let Some(plan) = self.plans.pending_run.take() {
                    let dry = bfs::dry();
                    self.plans.running = true;
                    self.plans.report = None;
                    self.plans.preview = true;
                    self.spawn_job(T_PLANS, "Running plan", move |r| {
                        let res = plan::run(&plan, dry);
                        r.send(Ev::PlanDone(res));
                    });
                }
            }
            _ => {}
        }
        Cmd::None
    }

    fn click(&mut self, col: u16, row: u16) {
        if self.nav.inner.contains((col, row).into()) {
            self.nav.click(row);
            self.tool = self.nav.sel;
            self.focus = true;
            self.load_current();
            return;
        }
        if let Some(l) = self.pane_list() {
            l.click(row);
        }
    }

    fn scroll(&mut self, d: i32) {
        if !self.focus {
            return;
        }
        if self.tool == T_BOOT {
            self.boot_scroll = (self.boot_scroll as i32 + d).max(0) as u16;
        } else if let Some(l) = self.pane_list() {
            l.scroll(d);
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        if !self.focus {
            return vec![("↑↓", "tool"), ("Enter", "open")];
        }
        match self.tool {
            T_TREE => vec![("Enter", "open folder"), ("Backspace", "up"), ("q", "quarantine"), ("r", "reload"), ("Esc", "tools")],
            T_DUPES => vec![("Space", "mark"), ("a/n", "all/none"), ("q", "quarantine extras"), ("r", "rescan"), ("Esc", "tools")],
            T_LOCKS => vec![("Enter", "check path"), ("Esc", "tools")],
            T_MANIFEST => vec![("e", "export"), ("i", "restore"), ("r", "reload"), ("Esc", "tools")],
            T_UPDATES => vec![("Enter", "update"), ("r", "rescan"), ("Esc", "tools")],
            T_BOOT => vec![("↑↓", "scroll"), ("r", "reload"), ("Esc", "tools")],
            T_HISTORY => vec![("s", "save snapshot"), ("r", "reload"), ("Esc", "tools")],
            T_NET => vec![("b", "save baseline"), ("r", "rerun"), ("Esc", "tools")],
            T_SESSIONS => vec![("Enter", "roll back"), ("r", "reload"), ("Esc", "tools")],
            T_SMART => vec![("s", "record sample"), ("r", "reload"), ("Esc", "tools")],
            T_TREEMAP => vec![("Enter", "zoom"), ("Backspace", "up"), ("q", "quarantine"), ("r", "reload"), ("Esc", "tools")],
            T_PLANS => {
                if self.plans.preview {
                    vec![("x", "run plan"), ("Esc", "back")]
                } else {
                    vec![("Enter", "preview"), ("r", "reload"), ("Esc", "tools")]
                }
            }
            _ => vec![("Esc", "tools")],
        }
    }
}

// Keep the tool descriptions reachable for the help overlay / docs without extra plumbing.
pub fn tool_catalog() -> &'static [(&'static str, &'static str)] {
    &TOOLS
}
