//! Applications tab: programs (with leftovers review), startup manager and install catalog.

use super::list::{ListView, Search};
use super::theme::*;
use super::{Cmd, Confirm, Ctx, Job, Tab};
use crate::install::{self, Offer, Plan};
use crate::uninstall::{self, startup, Confidence, Kind, Leftover, Program, UninstallMode, UninstallReport};
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// Cached list is reused on tab switches for this long before a background refresh starts.
const REFRESH_AFTER: Duration = Duration::from_secs(60);

enum Ev {
    List(Vec<Program>),
    Measured(Vec<Program>),
    Done(String, UninstallReport),
    /// program name, leftovers, pre-select only high-confidence items
    Leftovers(String, Vec<Leftover>, bool),
    Removed(usize, u64, std::path::PathBuf),
    Startup(Vec<startup::StartupItem>),
    /// Silent uninstall finished but the program is still installed: offer the vendor wizard.
    WizardOffer(Program, String),
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Size,
    Name,
    Date,
    Kind,
}

struct Review {
    program: String,
    items: Vec<Leftover>,
    sel: Vec<bool>,
    list: ListView,
}

pub struct UninstallTab {
    view: usize,
    programs: Vec<Program>,
    shown: Vec<usize>,
    marks: HashSet<String>,
    list: ListView,
    search: Search,
    sort: Sort,
    job: Option<Job<Ev>>,
    /// Separate background job for the install catalog (never blocks the program list).
    offers_job: Option<Job<Vec<Offer>>>,
    loaded: bool,
    loaded_at: Option<Instant>,
    offers_loaded: bool,
    queue: Vec<Program>,
    mode: UninstallMode,
    review: Option<Review>,
    reviews_pending: Vec<Review>,
    startup: Vec<startup::StartupItem>,
    slist: ListView,
    /// Programs whose silent uninstall did not remove them (program, reason).
    wizards: Vec<(Program, String)>,
    wizard_pending: Option<Program>,
    offers: Vec<Offer>,
    shown_i: Vec<usize>,
    ilist: ListView,
    isearch: Search,
    install_pending: Option<Plan>,
}

const TAG_UNINSTALL: u32 = 1;
const TAG_REMOVE_LEFTOVERS: u32 = 2;
const TAG_DELETE_STARTUP: u32 = 3;
const TAG_AFTER_FOREGROUND: u32 = 4;
const TAG_WIZARD: u32 = 5;
const TAG_INSTALL: u32 = 6;
const TAG_INSTALL_FG: u32 = 7;

impl UninstallTab {
    pub fn new() -> Self {
        UninstallTab {
            view: 0,
            programs: vec![],
            shown: vec![],
            marks: HashSet::new(),
            list: ListView::default(),
            search: Search::default(),
            sort: Sort::Size,
            job: None,
            offers_job: None,
            loaded: false,
            loaded_at: None,
            offers_loaded: false,
            queue: vec![],
            mode: UninstallMode::Auto,
            review: None,
            reviews_pending: vec![],
            startup: vec![],
            slist: ListView::default(),
            wizards: vec![],
            wizard_pending: None,
            offers: vec![],
            shown_i: vec![],
            ilist: ListView::default(),
            isearch: Search::default(),
            install_pending: None,
        }
    }

    /// Start reading the install catalog in its own background job (never in render).
    fn request_install_catalog(&mut self) {
        if self.offers_loaded || self.offers_job.is_some() {
            return;
        }
        self.offers_job = Some(Job::spawn("Reading install catalog", |r| {
            r.progress(0, 0, "Reading install catalog");
            r.send(install::offered());
        }));
    }

    fn refilter_install(&mut self) {
        self.shown_i = (0..self.offers.len())
            .filter(|i| {
                let o = &self.offers[*i];
                self.isearch.matches(&format!("{} {} {} {}", o.app.key, o.app.name, o.app.category, o.app.description))
            })
            .collect();
    }

    fn current_offer(&self) -> Option<&Offer> {
        self.shown_i.get(self.ilist.sel).and_then(|i| self.offers.get(*i))
    }

    /// Read the program list and startup entries in the background. Folder sizes are NOT
    /// measured here; press `m` for that. The previous list stays visible while refreshing.
    fn load(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.job = Some(Job::spawn("Reading installed software", |r| {
            r.send(Ev::Startup(startup::list()));
            let v = uninstall::list();
            r.send(Ev::List(v));
        }));
    }

    /// Refresh only when nothing is loaded yet or the cached list is older than REFRESH_AFTER.
    fn refresh_if_stale(&mut self) {
        if self.job.is_some() {
            return;
        }
        let stale = self.loaded_at.map(|t| t.elapsed() >= REFRESH_AFTER).unwrap_or(true);
        if !self.loaded || stale {
            self.load();
        }
    }

    /// Explicit user action: measure program folder sizes in the background.
    fn measure_sizes(&mut self) {
        if self.job.is_some() {
            return;
        }
        let mut v = self.programs.clone();
        if v.is_empty() {
            return;
        }
        self.job = Some(Job::spawn("Measuring program folders", move |r| {
            r.progress(0, 0, "Measuring program folders");
            uninstall::measure(&mut v);
            r.send(Ev::Measured(v));
        }));
    }

    fn refilter(&mut self) {
        let mut idx: Vec<usize> = (0..self.programs.len())
            .filter(|i| {
                let p = &self.programs[*i];
                self.search.matches(&format!("{} {} {}", p.name, p.publisher, p.kind.label()))
            })
            .collect();
        let p = &self.programs;
        match self.sort {
            Sort::Size => idx.sort_by(|a, b| p[*b].size.cmp(&p[*a].size)),
            Sort::Name => idx.sort_by(|a, b| p[*a].name.to_lowercase().cmp(&p[*b].name.to_lowercase())),
            Sort::Date => idx.sort_by(|a, b| p[*b].installed.cmp(&p[*a].installed)),
            Sort::Kind => idx.sort_by(|a, b| p[*a].kind.label().cmp(p[*b].kind.label()).then(p[*b].size.cmp(&p[*a].size))),
        }
        self.shown = idx;
    }

    fn current(&self) -> Option<&Program> {
        self.shown.get(self.list.sel).map(|i| &self.programs[*i])
    }

    fn targets(&self) -> Vec<Program> {
        if self.marks.is_empty() {
            self.current().cloned().into_iter().collect()
        } else {
            self.programs.iter().filter(|p| self.marks.contains(&p.id)).cloned().collect()
        }
    }

    fn spawn_uninstall(&mut self, queue: Vec<Program>, mode: UninstallMode) {
        let all = self.programs.clone();
        self.job = Some(Job::spawn("Uninstalling", move |r| {
            let n = queue.len();
            for (i, p) in queue.iter().enumerate() {
                r.progress(i, n, format!("Uninstalling {}", p.name));
                let rep = uninstall::uninstall(p, mode.clone());
                let ok = rep.ok();
                r.send(Ev::Done(p.name.clone(), rep.clone()));
                if ok {
                    r.progress(i, n, format!("Looking for leftovers of {}", p.name));
                    let rest: Vec<Program> = all.iter().filter(|o| o.id != p.id).cloned().collect();
                    let l = uninstall::scan_leftovers(p, &rest);
                    if !l.is_empty() {
                        r.send(Ev::Leftovers(p.name.clone(), l, true));
                    }
                } else if rep.wizard_available {
                    r.send(Ev::WizardOffer(p.clone(), rep.message.clone()));
                }
            }
            r.progress(n, n, "Refreshing list");
            let v = uninstall::list();
            r.send(Ev::List(v));
        }));
    }

    fn start_uninstall(&mut self) {
        let queue = std::mem::take(&mut self.queue);
        let mode = self.mode.clone();
        self.spawn_uninstall(queue, mode);
    }

    fn render_programs(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [main, detail] = Layout::vertical([Constraint::Min(6), Constraint::Length(7)]).areas(area);
        let budget = content_width(main);
        let flags_w = 8;
        let date_w = if budget >= 86 { 12 } else { 0 };
        let pub_w = if budget >= 108 { 24 } else { 0 };
        let name_w = budget.saturating_sub(4 + 1 + 7 + 10 + date_w + pub_w + if pub_w > 0 { 1 } else { 0 } + flags_w);
        let rows: Vec<Line<'static>> = self
            .shown
            .iter()
            .map(|i| {
                let p = &self.programs[*i];
                let name_style = if p.protected { Style::new().fg(DIM) } else { Style::new().fg(BRIGHT) };
                let flag = if p.running {
                    Span::styled(format!(" {}", fit("running", 7)), Style::new().fg(WARN))
                } else if p.protected {
                    Span::styled(format!(" {}", fit("system", 7)), Style::new().fg(DIM))
                } else if p.can_quiet() {
                    Span::styled(format!(" {}", fit("silent", 7)), Style::new().fg(OK))
                } else {
                    Span::raw(fit("", flags_w))
                };
                let mut spans = vec![
                    checkbox(self.marks.contains(&p.id)),
                    Span::styled(fit(&p.name, name_w), name_style),
                    Span::raw(" "),
                    Span::styled(fit(p.kind.label(), 7), Style::new().fg(ACCENT)),
                    size_span(p.size, p.measured),
                ];
                if date_w > 0 {
                    spans.push(Span::styled(format!("  {}", fit(&p.installed, date_w - 2)), Style::new().fg(DIM)));
                }
                if pub_w > 0 {
                    spans.push(Span::styled(format!(" {}", fit(&p.publisher, pub_w)), Style::new().fg(DIM)));
                }
                spans.push(flag);
                Line::from(spans)
            })
            .collect();
        let total: u64 = self.shown.iter().map(|i| self.programs[*i].size).sum();
        let sort = match self.sort {
            Sort::Size => "size",
            Sort::Name => "name",
            Sort::Date => "date",
            Sort::Kind => "type",
        };
        let title = if !self.loaded {
            format!("Programs {} loading...", spinner(ctx.tick))
        } else {
            format!(
                "Programs · {} shown · {} · sort: {sort} · {} marked{}",
                self.shown.len(),
                util::fmt_size(total),
                self.marks.len(),
                self.search.title_suffix()
            )
        };
        self.list.render(f, main, focused_block(&title), rows);

        let mut d: Vec<Line> = Vec::new();
        if let Some(p) = self.current() {
            d.push(Line::from(vec![
                Span::styled(p.name.clone(), Style::new().fg(ACCENT).bold()),
                Span::styled(format!("  {}  {}", p.version, p.publisher), Style::new().fg(TEXT)),
            ]));
            d.push(Line::from(vec![
                Span::styled("Size ", Style::new().fg(DIM)),
                Span::raw(if p.size == 0 {
                    "unknown".into()
                } else if p.measured {
                    format!("{} (measured)", util::fmt_size(p.size))
                } else {
                    format!("{} (as reported by the installer)", util::fmt_size(p.size))
                }),
                Span::styled("   Type ", Style::new().fg(DIM)),
                Span::raw(p.kind.label().to_string()),
            ]));
            if let Some(l) = &p.location {
                d.push(Line::from(vec![Span::styled("Folder ", Style::new().fg(DIM)), Span::raw(l.display().to_string())]));
            }
            let how = if p.protected {
                "Protected system component - cannot be removed".to_string()
            } else if let Some(q) = &p.quiet_cmd {
                format!("Silent: {}", util::ellipsize(q, 110))
            } else {
                format!("Wizard: {}", util::ellipsize(p.uninstall_cmd.as_deref().unwrap_or("-"), 110))
            };
            d.push(Line::from(vec![Span::styled("Uninstall ", Style::new().fg(DIM)), Span::raw(how)]));
            if p.running {
                d.push(Line::from("Running right now - close it first for a clean removal.").fg(WARN));
            }
            if self.wizards.iter().any(|(w, _)| w.id == p.id) {
                d.push(Line::from("Silent uninstall did not finish - press w to run the vendor wizard.").fg(WARN));
            }
        } else if let Some((p, _)) = self.wizards.first() {
            d.push(Line::from(format!("Vendor wizard available for {} - press w.", p.name)).fg(WARN));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn render_install(&mut self, f: &mut Frame, area: Rect, _ctx: &Ctx) {
        self.request_install_catalog();
        let [main, detail] = Layout::vertical([Constraint::Min(6), Constraint::Length(9)]).areas(area);
        let budget = content_width(main);
        let cat_w = if budget >= 96 { 18 } else { 0 };
        let state_w = 12;
        let name_w = budget.saturating_sub(2 + cat_w + 10 + state_w).max(12);
        let rows: Vec<Line<'static>> = self
            .shown_i
            .iter()
            .map(|i| {
                let o = &self.offers[*i];
                let (flag, color) = match &o.plan {
                    Some(p) if p.needs_admin => ("admin", WARN),
                    Some(_) => ("ok", OK),
                    None => ("unavailable", DIM),
                };
                let mut spans = vec![Span::styled(format!(" {}", fit(&o.app.name, name_w)), Style::new().fg(BRIGHT)), Span::raw(" ")];
                if cat_w > 0 {
                    spans.push(Span::styled(fit(&o.app.category, cat_w), Style::new().fg(ACCENT)));
                    spans.push(Span::raw(" "));
                }
                spans.push(Span::styled(fit(o.plan.as_ref().map(|p| p.manager).unwrap_or("-"), 8), Style::new().fg(TEXT)));
                spans.push(Span::styled(format!(" {}", fit(flag, state_w - 1)), Style::new().fg(color)));
                Line::from(spans)
            })
            .collect();
        let title = if self.offers_loaded {
            format!("Install · {} apps · winget/brew/flatpak/apt{}", self.shown_i.len(), self.isearch.title_suffix())
        } else {
            "Install · reading catalog...".to_string()
        };
        self.ilist.render(f, main, focused_block(&title), rows);
        let mut d: Vec<Line> = Vec::new();
        if let Some(o) = self.current_offer() {
            d.push(Line::from(vec![
                Span::styled(o.app.name.clone(), Style::new().fg(ACCENT).bold()),
                Span::styled(
                    format!("  {}  ·  {}", o.app.category, if o.app.foss { "open source" } else { "proprietary" }),
                    Style::new().fg(TEXT),
                ),
            ]));
            d.push(Line::from(o.app.description.clone()).fg(TEXT));
            if !o.app.homepage.is_empty() {
                d.push(Line::from(vec![Span::styled("Homepage ", Style::new().fg(DIM)), Span::raw(o.app.homepage.clone())]));
            }
            match &o.plan {
                Some(p) => {
                    d.push(Line::from(vec![
                        Span::styled("Command  ", Style::new().fg(DIM)),
                        Span::raw(util::ellipsize(&p.display(), 110)),
                    ]));
                    d.push(Line::from(p.note.clone()).fg(if p.needs_admin { WARN } else { OK }));
                }
                None => d.push(Line::from(format!("Not available here: {}", o.reason)).fg(WARN)),
            }
            d.push(Line::from("Nothing is downloaded before you confirm; the network is only used after confirmation.").fg(DIM));
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn render_startup(&mut self, f: &mut Frame, area: Rect) {
        let [main, detail] = Layout::vertical([Constraint::Min(6), Constraint::Length(5)]).areas(area);
        let budget = content_width(main);
        let loc_w = if budget >= 92 { 26 } else { 0 };
        let broken_w = 15;
        let cmd_w = if budget >= 112 { 50usize.min(budget.saturating_sub(7 + loc_w + broken_w + 28)) } else { 0 };
        let name_w = budget.saturating_sub(7 + 1 + loc_w + broken_w + cmd_w);
        let rows: Vec<Line<'static>> = self
            .startup
            .iter()
            .map(|s| {
                let mut spans = vec![
                    if s.enabled {
                        Span::styled(" ● on  ", Style::new().fg(OK))
                    } else {
                        Span::styled(" ○ off ", Style::new().fg(DIM))
                    },
                    Span::styled(fit(&s.name, name_w), Style::new().fg(if s.enabled { BRIGHT } else { TEXT })),
                    Span::raw(" "),
                ];
                if loc_w > 0 {
                    spans.push(Span::styled(format!(" {}", fit(&s.location, loc_w - 1)), Style::new().fg(DIM)));
                }
                if s.broken {
                    spans.push(Span::styled(format!(" {}", fit("target missing", broken_w - 1)), Style::new().fg(BAD)));
                } else {
                    spans.push(Span::raw(fit("", broken_w)));
                }
                if cmd_w > 0 {
                    spans.push(Span::styled(format!(" {}", fit(&s.command, cmd_w - 1)), Style::new().fg(DIM)));
                }
                Line::from(spans)
            })
            .collect();
        let on = self.startup.iter().filter(|s| s.enabled).count();
        self.slist.render(f, main, focused_block(&format!("Startup · {on} of {} enabled", self.startup.len())), rows);
        let mut d = Vec::new();
        if let Some(s) = self.startup.get(self.slist.sel) {
            d.push(Line::from(s.name.clone()).fg(ACCENT).bold());
            d.push(Line::from(s.command.clone()).fg(TEXT));
            d.push(
                Line::from(
                    "Disabling is reversible (same switch as Task Manager). Deleting moves files to quarantine and backs up the registry.",
                )
                .fg(DIM),
            );
        }
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);
    }

    fn render_review(&mut self, f: &mut Frame, area: Rect) {
        let Some(rv) = self.review.as_mut() else { return };
        let [main, detail] = Layout::vertical([Constraint::Min(6), Constraint::Length(4)]).areas(area);
        let budget = content_width(main);
        let path_w = budget.saturating_sub(4 + 8 + 10 + 10 + 2);
        let rows: Vec<Line<'static>> = rv
            .items
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let kind = format!("{:?}", l.kind).split([' ', '{']).next().unwrap_or("").to_string();
                Line::from(vec![
                    checkbox(rv.sel[i]),
                    match l.confidence {
                        Confidence::High => Span::styled(fit("HIGH", 8), Style::new().fg(OK)),
                        Confidence::Medium => Span::styled(fit("MEDIUM", 8), Style::new().fg(WARN)),
                    },
                    Span::styled(fit(&kind, 10), Style::new().fg(ACCENT)),
                    size_span(l.size, true),
                    Span::raw(format!("  {}", fit(&l.path, path_w))),
                ])
            })
            .collect();
        let sel_bytes: u64 = rv.items.iter().zip(&rv.sel).filter(|(_, s)| **s).map(|(l, _)| l.size).sum();
        let title = format!("Leftovers of {} · {} found · {} selected", rv.program, rv.items.len(), util::fmt_size(sel_bytes));
        rv.list.render(f, main, focused_block(&title).border_style(Style::new().fg(ACCENT2)), rows);
        let mut d = vec![];
        if let Some(l) = rv.items.get(rv.list.sel) {
            d.push(Line::from(format!("Why: {}", l.reason)).fg(TEXT));
        }
        d.push(
            Line::from(
                "Files and folders go to quarantine (restorable in Backups), registry is exported first. Medium = review before ticking.",
            )
            .fg(DIM),
        );
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Review")), detail);
    }
}

impl Tab for UninstallTab {
    fn title(&self) -> &'static str {
        "Applications"
    }

    fn description(&self) -> &'static str {
        "Programs, startup manager and install catalog. Left/Right switches view."
    }

    fn activate(&mut self, _ctx: &mut Ctx) {
        self.refresh_if_stale();
        if self.view == 2 && !self.offers_loaded {
            self.request_install_catalog();
        }
    }

    fn typing(&self) -> bool {
        self.search.active || (self.view == 2 && self.isearch.active)
    }

    fn busy(&self, tick: usize) -> Option<String> {
        self.job.as_ref().map(|j| j.status(tick)).or_else(|| self.offers_job.as_ref().map(|j| j.status(tick)))
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        if let Some(j) = self.offers_job.as_mut() {
            let mut got = None;
            for v in j.poll() {
                got = Some(v);
            }
            let finished = j.is_finished();
            if let Some(v) = got {
                self.offers = v;
                self.offers_loaded = true;
                self.refilter_install();
            }
            if finished {
                if !self.offers_loaded {
                    self.offers_loaded = true;
                }
                self.offers_job = None;
            }
        }
        if self.view == 2 && !self.offers_loaded && self.offers_job.is_none() {
            self.request_install_catalog();
        }
        let Some(j) = self.job.as_mut() else { return };
        let evs = j.poll();
        let finished = j.is_finished();
        for e in evs {
            match e {
                Ev::List(v) | Ev::Measured(v) => {
                    let keep = self.current().map(|p| p.id.clone());
                    self.programs = v;
                    self.loaded = true;
                    self.loaded_at = Some(Instant::now());
                    self.marks.retain(|m| self.programs.iter().any(|p| &p.id == m));
                    let ids: HashSet<String> = self.programs.iter().map(|p| p.id.clone()).collect();
                    self.wizards.retain(|(w, _)| ids.contains(&w.id));
                    self.refilter();
                    if let Some(id) = keep {
                        if let Some(pos) = self.shown.iter().position(|i| self.programs[*i].id == id) {
                            self.list.sel = pos;
                        }
                    }
                }
                Ev::Startup(s) => self.startup = s,
                Ev::Done(name, rep) => {
                    if rep.ok() {
                        ctx.toast(format!("{name}: {}", rep.message));
                    } else {
                        ctx.error(format!("{name}: {}", rep.message));
                    }
                }
                Ev::WizardOffer(p, why) => {
                    if !self.wizards.iter().any(|(w, _)| w.id == p.id) {
                        self.wizards.push((p.clone(), why));
                    }
                    ctx.error(format!("{}: still installed - press w for the vendor wizard", p.name));
                }
                Ev::Leftovers(name, items, preselect) => {
                    if items.is_empty() {
                        ctx.toast(format!("{name}: nothing outside the program itself"));
                    } else {
                        let sel = if preselect {
                            items.iter().map(|l| l.confidence == Confidence::High).collect()
                        } else {
                            items.iter().map(|_| false).collect()
                        };
                        let program = if preselect { name } else { format!("{name} (still installed - nothing pre-selected)") };
                        self.reviews_pending.push(Review { program, items, sel, list: ListView::default() });
                    }
                }
                Ev::Removed(n, bytes, q) => {
                    ctx.toast(format!("Removed {n} leftovers ({}) - quarantine: {}", util::fmt_size(bytes), q.display()))
                }
            }
        }
        if finished {
            self.job = None;
        }
        if self.review.is_none() && !self.reviews_pending.is_empty() {
            self.review = Some(self.reviews_pending.remove(0));
        }
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        let mut did = false;
        if let Some(mut j) = self.job.take() {
            j.cancel();
            did = true;
        }
        if let Some(mut j) = self.offers_job.take() {
            j.cancel();
            did = true;
        }
        if self.review.take().is_some() {
            did = true;
        }
        if !self.reviews_pending.is_empty() {
            self.reviews_pending.clear();
            did = true;
        }
        self.install_pending = None;
        if self.search.active {
            self.search.active = false;
            self.refilter();
            did = true;
        }
        if self.isearch.active {
            self.isearch.active = false;
            self.refilter_install();
            did = true;
        }
        did
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        let active = if self.review.is_some() { usize::MAX } else { self.view };
        f.render_widget(Paragraph::new(subviews(&["Programs", "Startup", "Install"], active)), tabs);
        if self.review.is_some() {
            self.render_review(f, body);
        } else if self.view == 0 {
            self.render_programs(f, body, ctx);
        } else if self.view == 1 {
            self.render_startup(f, body);
        } else {
            self.render_install(f, body, ctx);
        }
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        if self.review.is_none() {
            self.view = ((self.view as i32 + d).rem_euclid(3)) as usize;
            if self.view == 2 && !self.offers_loaded {
                self.request_install_catalog();
            }
        }
    }

    fn explain(&self) -> Option<crate::explain::Explain> {
        if self.view != 0 || self.review.is_some() {
            return None;
        }
        let p = self.current()?;
        let mut what = format!("{} {} · {}", p.kind.label(), p.version, p.publisher);
        if p.size > 0 {
            what.push_str(&format!(
                " · size {} ({})",
                util::fmt_size(p.size),
                if p.measured { "measured" } else { "as reported by the installer" }
            ));
        }
        if p.protected {
            what.push_str(" · protected system component");
        }
        Some(crate::explain::Explain {
            title: p.name.clone(),
            what,
            risk: "Uninstall removes the program (one-way)".into(),
            source: "Installed software registry / package database".into(),
            undo: "Leftover files go to quarantine (restorable in Backups). Reinstall from the app catalog or the vendor installer to get the program back.".into(),
            doc: "https://github.com/philppplik/broom#uninstall".into(),
        })
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        // leftovers review has priority
        if let Some(rv) = self.review.as_mut() {
            if rv.list.nav(&k) {
                return Cmd::None;
            }
            match k.code {
                KeyCode::Char(' ') => {
                    let i = rv.list.sel;
                    rv.sel[i] = !rv.sel[i];
                }
                KeyCode::Char('a') => rv.sel.iter_mut().for_each(|s| *s = true),
                KeyCode::Char('n') => rv.sel.iter_mut().for_each(|s| *s = false),
                KeyCode::Esc => {
                    self.review = None;
                    ctx.toast("Leftovers kept");
                }
                KeyCode::Char('r') | KeyCode::Enter => {
                    if self.job.is_some() {
                        ctx.error("Wait until the current task has finished");
                        return Cmd::None;
                    }
                    let n = rv.sel.iter().filter(|s| **s).count();
                    if n == 0 {
                        return Cmd::None;
                    }
                    return Cmd::Confirm(Confirm {
                        title: "Remove leftovers".into(),
                        body: vec![
                            Line::from(format!("Remove {n} leftovers of {}?", rv.program)),
                            Line::default(),
                            Line::from("Files/folders are moved to quarantine, registry keys are exported first.").fg(OK),
                        ],
                        yes: "Remove".into(),
                        danger: false,
                        tag: TAG_REMOVE_LEFTOVERS,
                    });
                }
                _ => {}
            }
            return Cmd::None;
        }
        if self.view == 2 {
            if self.isearch.active {
                if self.isearch.key(&k) {
                    self.refilter_install();
                    self.ilist.sel = 0;
                }
                return Cmd::None;
            }
            if self.ilist.nav(&k) {
                return Cmd::None;
            }
            match k.code {
                KeyCode::Char('/') => self.isearch.active = true,
                KeyCode::Esc => {
                    self.isearch.text.clear();
                    self.refilter_install();
                }
                KeyCode::Enter => {
                    if self.job.is_some() {
                        ctx.error("Wait until the current task has finished");
                        return Cmd::None;
                    }
                    let Some(o) = self.current_offer().cloned() else { return Cmd::None };
                    let Some(plan) = o.plan else {
                        ctx.error(format!("{}: {}", o.app.name, o.reason));
                        return Cmd::None;
                    };
                    let mut body = vec![
                        Line::from(format!("Install '{}' with {}?", o.app.name, plan.manager)),
                        Line::from(plan.display()).fg(ACCENT2),
                        Line::default(),
                        Line::from("Broom downloads the package from the internet and installs it.").fg(WARN),
                        Line::from(plan.note.clone()).fg(DIM),
                        Line::from("Broom never escalates rights silently.").fg(OK),
                    ];
                    if plan.needs_admin && !util::is_admin() && !cfg!(windows) {
                        body.push(Line::from("The command runs visibly in the terminal (sudo prompt).").fg(WARN));
                    }
                    self.install_pending = Some(plan);
                    return Cmd::Confirm(Confirm {
                        title: "Install app".into(),
                        body,
                        yes: "Install".into(),
                        danger: false,
                        tag: TAG_INSTALL,
                    });
                }
                _ => {}
            }
            return Cmd::None;
        }
        if self.search.active {
            if self.search.key(&k) {
                self.refilter();
                self.list.sel = 0;
            }
            return Cmd::None;
        }
        if self.view == 1 {
            if self.slist.nav(&k) {
                return Cmd::None;
            }
            let Some(item) = self.startup.get(self.slist.sel).cloned() else { return Cmd::None };
            match k.code {
                KeyCode::Char(' ') | KeyCode::Enter => match startup::set_enabled(&item, !item.enabled) {
                    Ok(()) => {
                        if !bfs::dry() {
                            self.startup[self.slist.sel].enabled = !item.enabled;
                        }
                        ctx.toast(format!("{} {}", item.name, if item.enabled { "disabled" } else { "enabled" }));
                    }
                    Err(e) => ctx.error(e),
                },
                KeyCode::Delete | KeyCode::Char('d') => {
                    return Cmd::Confirm(Confirm {
                        title: "Delete startup entry".into(),
                        body: vec![
                            Line::from(format!("Delete '{}' permanently?", item.name)),
                            Line::from("Tip: Space only disables it, which is easier to undo.").fg(DIM),
                        ],
                        yes: "Delete".into(),
                        danger: true,
                        tag: TAG_DELETE_STARTUP,
                    })
                }
                KeyCode::Char('r') => self.load(),
                _ => {}
            }
            return Cmd::None;
        }
        if self.list.nav(&k) {
            return Cmd::None;
        }
        match k.code {
            KeyCode::Char('/') => self.search.active = true,
            KeyCode::Esc => {
                self.search.text.clear();
                self.marks.clear();
                self.refilter();
            }
            KeyCode::Char(' ') => {
                if let Some(p) = self.current() {
                    let id = p.id.clone();
                    if !p.protected && !self.marks.remove(&id) {
                        self.marks.insert(id);
                    }
                }
                self.list.move_by(1);
            }
            KeyCode::Char('s') => {
                self.sort = match self.sort {
                    Sort::Size => Sort::Name,
                    Sort::Name => Sort::Date,
                    Sort::Date => Sort::Kind,
                    Sort::Kind => Sort::Size,
                };
                self.refilter();
            }
            KeyCode::Char('r') => self.load(),
            KeyCode::Char('m') => self.measure_sizes(),
            KeyCode::Char('l') => {
                if self.job.is_some() {
                    ctx.error("Wait until the current task has finished");
                    return Cmd::None;
                }
                if let Some(p) = self.current().cloned() {
                    let all = self.programs.clone();
                    let rest: Vec<Program> = all.into_iter().filter(|o| o.id != p.id).collect();
                    self.job = Some(Job::spawn("Looking for leftovers", move |r| {
                        let items = uninstall::scan_leftovers(&p, &rest);
                        r.send(Ev::Leftovers(p.name.clone(), items, false));
                    }));
                }
            }
            KeyCode::Char('u') | KeyCode::Char('U') => {
                if self.job.is_some() {
                    return Cmd::None;
                }
                let t: Vec<Program> = self.targets().into_iter().filter(|p| !p.protected).collect();
                if t.is_empty() {
                    ctx.error("Nothing to uninstall (system components are protected)");
                    return Cmd::None;
                }
                self.mode = if k.code == KeyCode::Char('U') { UninstallMode::Interactive } else { UninstallMode::Auto };
                // package managers on Linux/macOS need sudo: run in the real terminal
                if let Some(cmd) = foreground_cmd(&t) {
                    self.queue = t;
                    return Cmd::Foreground(cmd, TAG_AFTER_FOREGROUND);
                }
                let mut body = vec![Line::from(format!("Uninstall {} program(s):", t.len()))];
                for p in t.iter().take(10) {
                    let how = if self.mode == UninstallMode::Auto && p.can_quiet() { "silent" } else { "wizard" };
                    body.push(Line::from(vec![
                        Span::raw(format!("  • {} ", p.name)),
                        Span::styled(format!("({how}, {})", util::fmt_size(p.size)), Style::new().fg(DIM)),
                    ]));
                }
                if t.len() > 10 {
                    body.push(Line::from(format!("  ... and {} more", t.len() - 10)).fg(DIM));
                }
                if t.iter().any(|p| p.running) {
                    body.push(Line::from("Some of them are running - close them first.").fg(WARN));
                }
                body.push(Line::default());
                body.push(Line::from("Afterwards Broom looks for leftovers and lets you review them.").fg(OK));
                self.queue = t;
                return Cmd::Confirm(Confirm {
                    title: "Uninstall".into(),
                    body,
                    yes: "Uninstall".into(),
                    danger: false,
                    tag: TAG_UNINSTALL,
                });
            }
            KeyCode::Char('w') => {
                if self.job.is_some() {
                    return Cmd::None;
                }
                let Some((p, why)) = self.wizards.first().cloned() else {
                    ctx.toast("No vendor wizard pending");
                    return Cmd::None;
                };
                self.wizard_pending = Some(p.clone());
                let cmd = p.uninstall_cmd.clone().unwrap_or_default();
                return Cmd::Confirm(Confirm {
                    title: "Run vendor wizard".into(),
                    body: vec![
                        Line::from(why),
                        Line::default(),
                        Line::from(format!("Start the vendor's own uninstall wizard for {}?", p.name)),
                        Line::from(util::ellipsize(&cmd, 110)).fg(DIM),
                        Line::from("Broom waits, checks again afterwards and never force-closes the uninstaller.").fg(OK),
                    ],
                    yes: "Run wizard".into(),
                    danger: false,
                    tag: TAG_WIZARD,
                });
            }
            _ => {}
        }
        Cmd::None
    }

    fn confirmed(&mut self, tag: u32, ctx: &mut Ctx) -> Cmd {
        match tag {
            TAG_UNINSTALL => self.start_uninstall(),
            TAG_AFTER_FOREGROUND => {
                // package manager ran in the terminal; now hunt leftovers and refresh
                let queue = std::mem::take(&mut self.queue);
                let all = self.programs.clone();
                self.job = Some(Job::spawn("Looking for leftovers", move |r| {
                    let now = uninstall::list();
                    for p in &queue {
                        if now.iter().any(|q| q.id == p.id) {
                            r.send(Ev::Done(p.name.clone(), UninstallReport::still("still installed")));
                            continue;
                        }
                        r.send(Ev::Done(p.name.clone(), UninstallReport::removed("removed")));
                        let rest: Vec<Program> = all.iter().filter(|o| o.id != p.id).cloned().collect();
                        let l = uninstall::scan_leftovers(p, &rest);
                        if !l.is_empty() {
                            r.send(Ev::Leftovers(p.name.clone(), l, true));
                        }
                    }
                    r.send(Ev::List(now));
                }));
            }
            TAG_WIZARD => {
                if let Some(p) = self.wizard_pending.take() {
                    self.wizards.retain(|(w, _)| w.id != p.id);
                    self.spawn_uninstall(vec![p], UninstallMode::Interactive);
                }
            }
            TAG_INSTALL => {
                if let Some(plan) = self.install_pending.take() {
                    if plan.needs_admin && !util::is_admin() && !cfg!(windows) {
                        // sudo runs visibly in the real terminal; the result is visible there
                        return Cmd::Foreground(plan.command.clone(), TAG_INSTALL_FG);
                    }
                    self.job = Some(Job::spawn("Installing", move |r| {
                        r.progress(0, 0, format!("Installing via {}", plan.manager));
                        let res = install::run(&plan);
                        let rep = match res {
                            Ok(m) => UninstallReport::removed(m),
                            Err(e) => UninstallReport::failed(e),
                        };
                        r.send(Ev::Done("Install".into(), rep));
                    }));
                }
            }
            TAG_INSTALL_FG => {
                ctx.toast("Install command finished in the terminal - check its output there");
            }
            TAG_REMOVE_LEFTOVERS => {
                if let Some(rv) = self.review.take() {
                    let items: Vec<Leftover> = rv.items.into_iter().zip(rv.sel).filter(|(_, s)| *s).map(|(l, _)| l).collect();
                    let label = rv.program.clone();
                    self.job = Some(Job::spawn("Removing leftovers", move |r| {
                        let (n, b, q) = uninstall::remove_leftovers(&label, &items);
                        r.send(Ev::Removed(n, b, q));
                    }));
                }
            }
            TAG_DELETE_STARTUP => {
                if let Some(item) = self.startup.get(self.slist.sel).cloned() {
                    match startup::delete(&item) {
                        Ok(()) => {
                            if !bfs::dry() {
                                self.startup.remove(self.slist.sel);
                            }
                            ctx.toast(format!("Deleted {}", item.name));
                        }
                        Err(e) => ctx.error(e),
                    }
                }
            }
            _ => {}
        }
        Cmd::None
    }

    fn click(&mut self, _c: u16, row: u16) {
        if let Some(rv) = self.review.as_mut() {
            rv.list.click(row);
        } else if self.view == 0 {
            self.list.click(row);
        } else if self.view == 1 {
            self.slist.click(row);
        } else {
            self.ilist.click(row);
        }
    }

    fn scroll(&mut self, d: i32) {
        if let Some(rv) = self.review.as_mut() {
            rv.list.scroll(d);
        } else if self.view == 0 {
            self.list.scroll(d);
        } else if self.view == 1 {
            self.slist.scroll(d);
        } else {
            self.ilist.scroll(d);
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        if self.review.is_some() {
            return vec![("Space", "toggle"), ("a/n", "all/none"), ("r", "remove selected"), ("Esc", "keep all")];
        }
        if self.view == 1 {
            return vec![("Space", "on/off"), ("d", "delete"), ("r", "reload")];
        }
        if self.view == 2 {
            return vec![("/", "search"), ("Enter", "preview + install"), ("Esc", "clear")];
        }
        let mut h = vec![
            ("/", "search"),
            ("Space", "mark"),
            ("u", "uninstall"),
            ("U", "with wizard"),
            ("l", "leftovers"),
            ("m", "measure sizes"),
            ("s", "sort"),
            ("r", "reload"),
        ];
        if !self.wizards.is_empty() {
            h.push(("w", "vendor wizard"));
        }
        h
    }
}

/// Linux/macOS package managers that need root run in the real terminal (sudo prompt).
fn foreground_cmd(t: &[Program]) -> Option<Vec<String>> {
    if cfg!(windows) || util::is_admin() {
        return None;
    }
    let ids: Vec<String> = t.iter().map(|p| p.id.split(':').next_back().unwrap_or(&p.id).to_string()).collect();
    let kind = t.first()?.kind;
    if !t.iter().all(|p| p.kind == kind) {
        return None;
    }
    let mut cmd: Vec<String> = match kind {
        Kind::Deb => vec!["sudo", "apt-get", "remove", "-y"],
        Kind::Rpm => vec!["sudo", "dnf", "remove", "-y"],
        Kind::Pacman => vec!["sudo", "pacman", "-R", "--noconfirm"],
        Kind::Snap => vec!["sudo", "snap", "remove"],
        _ => return None,
    }
    .into_iter()
    .map(String::from)
    .collect();
    cmd.extend(ids);
    Some(cmd)
}
