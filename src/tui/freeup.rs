//! Free up tab: Quick Free Up (disk junk + RAM in one key) and a Memory view.

use super::list::ListView;
use super::theme::*;
use super::{Cmd, Confirm, Ctx, Job, Tab};
use crate::clean::{self, Item, Outcome};
use crate::quick::{self, QuickReport};
use crate::util::{self, fs as bfs, mem};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;
use std::time::{Duration, Instant};

/// Cached analysis results are reused on tab switches for this long.
const REFRESH_AFTER: Duration = Duration::from_secs(60);

enum Ev {
    Item(usize, Outcome),
    MemInfo(mem::MemInfo),
    PlanDone,
    QuickDone(QuickReport),
    MemFreed(mem::FreeResult),
}

pub struct FreeUpTab {
    view: usize,
    items: Vec<Item>,
    res: Vec<Option<Outcome>>,
    mem_info: Option<mem::MemInfo>,
    last_quick: Option<QuickReport>,
    last_mem: Option<mem::FreeResult>,
    list: ListView,
    plist: ListView,
    job: Option<Job<Ev>>,
    loaded_at: Option<Instant>,
    restore_point: Option<bool>,
}

const TAG_QUICK: u32 = 1;
const TAG_MEM: u32 = 2;

impl FreeUpTab {
    pub fn new() -> Self {
        let items = clean::quick_items();
        let n = items.len();
        FreeUpTab {
            view: 0,
            items,
            res: vec![None; n],
            mem_info: None,
            last_quick: None,
            last_mem: None,
            list: ListView::default(),
            plist: ListView::default(),
            job: None,
            loaded_at: None,
            restore_point: None,
        }
    }

    /// Read-only analysis of the quick items and current memory use. Cached values stay
    /// visible while the background job refreshes them.
    fn plan(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.restore_point = None;
        self.job = Some(Job::spawn("Analyzing Quick Free Up (read-only)", |r| {
            bfs::set_thread_dry(true);
            let items = clean::quick_items();
            for (i, it) in items.iter().enumerate() {
                r.progress(i, items.len() + 1, it.name);
                r.send(Ev::Item(i, clean::execute(it)));
            }
            r.progress(items.len(), items.len() + 1, "Checking memory");
            r.send(Ev::MemInfo(mem::info(15)));
            r.send(Ev::PlanDone);
        }));
    }

    fn refresh_memory(&mut self) {
        if self.job.is_some() {
            return;
        }
        self.job = Some(Job::spawn("Reading memory use", |r| r.send(Ev::MemInfo(mem::info(15)))));
    }

    fn total(&self) -> (u64, u64) {
        let mut b = 0;
        let mut f = 0;
        for r in self.res.iter().flatten() {
            b += r.bytes;
            f += r.files;
        }
        (b, f)
    }

    fn confirm_quick(&mut self) -> Cmd {
        if self.job.is_some() {
            return Cmd::None;
        }
        let (b, f) = self.total();
        let mut body = vec![Line::from(format!("{} safe everyday items plus memory cleaning:", self.items.len())), Line::default()];
        for (i, it) in self.items.iter().enumerate() {
            let size = self.res[i].as_ref().map(|o| o.bytes).unwrap_or(0);
            body.push(Line::from(vec![
                Span::raw(format!("  • {} ", util::ellipsize(it.name, 42))),
                risk_span(it.risk),
                Span::styled(format!(" {:>10}", util::fmt_size(size)), Style::new().fg(DIM)),
            ]));
        }
        let m = util::sys::memory();
        body.push(Line::default());
        if cfg!(windows) {
            body.push(Line::from("  - restore point + registry export first").fg(OK));
        }
        body.push(Line::from("  - RAM: trims background working sets and standby cache - no app is closed").fg(OK));
        body.push(
            Line::from(format!(
                "  Analysis: ~{} disk in {f} files. RAM use now: {} of {}.",
                util::fmt_size(b),
                util::fmt_size(m.total.saturating_sub(m.available)),
                util::fmt_size(m.total)
            ))
            .fg(TEXT),
        );
        if bfs::dry() {
            body.push(Line::from("Dry run is ON: Broom only reports what it would do.").fg(WARN));
        }
        Cmd::Confirm(Confirm {
            title: "Quick Free Up".into(),
            body,
            yes: if bfs::dry() { "Dry run".into() } else { "Free up".into() },
            danger: false,
            tag: TAG_QUICK,
        })
    }

    fn confirm_mem(&self) -> Cmd {
        if self.job.is_some() {
            return Cmd::None;
        }
        let m = util::sys::memory();
        let mut body = vec![
            Line::from(format!(
                "RAM right now: {} of {} used ({} available).",
                util::fmt_size(m.total.saturating_sub(m.available)),
                util::fmt_size(m.total),
                util::fmt_size(m.available)
            )),
            Line::default(),
            Line::from("  - trims cached working sets of background apps (foreground app and system processes stay)").fg(OK),
            Line::from("  - flushes the standby/file cache when administrator rights are available").fg(OK),
            Line::from("  - no process is closed, no data is touched").fg(OK),
            Line::from("Apps keep running; they may load a little slower once while the cache refills.").fg(DIM),
        ];
        if cfg!(target_os = "linux") && !util::is_admin() {
            body.push(Line::from("Linux needs root to drop caches: run Broom with sudo.").fg(WARN));
        }
        if bfs::dry() {
            body.push(Line::from("Dry run is ON: Broom only reports what it would do.").fg(WARN));
        }
        Cmd::Confirm(Confirm {
            title: "Free memory".into(),
            body,
            yes: if bfs::dry() { "Dry run".into() } else { "Free memory".into() },
            danger: false,
            tag: TAG_MEM,
        })
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        match self.job.take() {
            Some(mut j) => {
                j.cancel();
                true
            }
            None => false,
        }
    }

    fn render_quick(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [top, main, detail, progress] =
            Layout::vertical([Constraint::Length(6), Constraint::Min(6), Constraint::Length(6), Constraint::Length(1)]).areas(area);
        let (b, _) = self.total();
        let m = util::sys::memory();
        let mut info = vec![
            Line::from("Frees the Quick-tier junk and reclaimable RAM in one step. Analysis is read-only.").fg(TEXT),
            Line::from(vec![
                Span::styled("Ready to free: ", Style::new().fg(DIM)),
                Span::styled(format!("~{} disk", util::fmt_size(b)), Style::new().fg(OK).bold()),
                Span::styled("  ·  RAM in use: ", Style::new().fg(DIM)),
                Span::styled(
                    format!("{} of {}", util::fmt_size(m.total.saturating_sub(m.available)), util::fmt_size(m.total)),
                    Style::new().fg(TEXT),
                ),
            ]),
        ];
        if let Some(rep) = &self.last_quick {
            let line = if rep.dry_run {
                format!("Last run (dry run): {} disk + RAM ({})", util::fmt_size(rep.disk_bytes), rep.memory.note)
            } else {
                format!(
                    "Last run: freed {} disk in {} files + {} RAM",
                    util::fmt_size(rep.disk_bytes),
                    rep.disk_files,
                    util::fmt_size(rep.memory.freed)
                )
            };
            info.push(Line::from(line).fg(OK));
        } else {
            info.push(Line::from("Press Enter to run Quick Free Up.").fg(DIM));
        }
        f.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }).block(focused_block("Quick Free Up")), top);

        let budget = content_width(main);
        let cat_w = if budget >= 96 { 20 } else { 0 };
        let note_w = if budget >= 114 { 28usize.min(budget.saturating_sub(3 + cat_w + 10 + 10 + 2 + 38)) } else { 0 };
        let name_w = budget.saturating_sub(3 + cat_w + 10 + 10 + if note_w > 0 { note_w + 2 } else { 0 });
        let busy_idx = self.job.as_ref().and_then(|j| self.items.iter().position(|it| it.name == j.label));
        let rows: Vec<Line<'static>> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let res = match (&self.res[i], busy_idx == Some(i)) {
                    (_, true) => Span::styled(format!("{:>10}", spinner(ctx.tick)), Style::new().fg(ACCENT)),
                    (Some(o), _) => size_span(o.bytes, true),
                    (None, _) => Span::styled(format!("{:>10}", "·"), Style::new().fg(DIM)),
                };
                let note = self.res[i].as_ref().and_then(|o| o.note.clone()).unwrap_or_default();
                let mut spans = vec![Span::styled(" - ", Style::new().fg(OK)), Span::styled(fit(it.name, name_w), Style::new().fg(BRIGHT))];
                if cat_w > 0 {
                    spans.push(Span::styled(format!(" {} ", fit(it.category, cat_w - 2)), Style::new().fg(DIM)));
                }
                spans.push(risk_span(it.risk));
                spans.push(res);
                if note_w > 0 {
                    spans.push(Span::styled(format!("  {}", fit(&note, note_w)), Style::new().fg(DIM)));
                }
                Line::from(spans)
            })
            .collect();
        let title = format!(
            "Quick items · {} · ~{} can be freed{}",
            self.items.len(),
            util::fmt_size(b),
            self.restore_point.map(|ok| if ok { " · restore point ok" } else { " · no restore point" }).unwrap_or("")
        );
        self.list.render(f, main, focused_block(&title), rows);

        let it = &self.items[self.list.sel.min(self.items.len() - 1)];
        let d = vec![
            Line::from(vec![
                Span::styled(it.name, Style::new().fg(ACCENT).bold()),
                Span::styled(format!("   tier {} · ", clean::TIERS[it.tier as usize - 1]), Style::new().fg(DIM)),
                risk_span(it.risk),
            ]),
            Line::from(it.desc).fg(TEXT),
            Line::from("Also releases RAM: trims cached working sets of background apps and the standby cache. No process is closed.")
                .fg(DIM),
        ];
        f.render_widget(Paragraph::new(d).wrap(Wrap { trim: true }).block(block("Details")), detail);

        if let Some(j) = &self.job {
            let ratio = if j.total > 0 { j.done as f64 / j.total as f64 } else { 0.0 };
            f.render_widget(gauge(ratio, format!("{} {}/{}", j.label, j.done, j.total)), progress);
        } else {
            f.render_widget(
                Paragraph::new(Line::from("Enter: Quick Free Up   ·   r: re-analyze   ·   → Memory view   ·   F2: dry run").fg(DIM)),
                progress,
            );
        }
    }

    fn render_memory(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [top, main, progress] = Layout::vertical([Constraint::Length(7), Constraint::Min(6), Constraint::Length(1)]).areas(area);
        let m = util::sys::memory();
        let used = 1.0 - m.available as f64 / m.total.max(1) as f64;
        let proc_count = self.mem_info.as_ref().map(|i| i.processes.len()).unwrap_or(0);
        let mut info = vec![
            Line::from(vec![
                Span::styled(format!(" {} ", bar(used, 30)), Style::new().fg(bar_color(used))),
                Span::styled(format!(" {:>5.1}% used", used * 100.0), Style::new().fg(TEXT).bold()),
                Span::styled(
                    format!("  ·  {} used of {}  ·  {} available", util::fmt_size(m.total.saturating_sub(m.available)), util::fmt_size(m.total), util::fmt_size(m.available)),
                    Style::new().fg(TEXT),
                ),
            ]),
            Line::from("Free memory trims cached pages of background apps and the standby/file cache. Open apps keep running; the foreground app and system processes are left alone.")
                .fg(DIM),
        ];
        if let Some(r) = &self.last_mem {
            let line = if r.dry_run {
                format!("Dry run: {}", r.note)
            } else if r.freed > 0 {
                format!(
                    "Last run: freed {} RAM (available {} -> {}) · {} background process(es) trimmed{}",
                    util::fmt_size(r.freed),
                    util::fmt_size(r.before_available),
                    util::fmt_size(r.after_available),
                    r.processes,
                    if r.note.is_empty() { String::new() } else { format!(" · {}", r.note) }
                )
            } else if r.processes > 0 {
                format!(
                    "Last run: trimmed {} background process(es) ({} of cached pages) · {}",
                    r.processes,
                    util::fmt_size(r.trimmed_bytes),
                    r.note
                )
            } else {
                format!("Last run: nothing released ({})", r.note)
            };
            info.push(Line::from(line).fg(if r.freed > 0 || r.processes > 0 { OK } else { DIM }));
        } else {
            info.push(Line::from("Press Enter to free memory.").fg(DIM));
        }
        if proc_count == 0 {
            info.push(Line::from(format!("{} reading processes...", spinner(ctx.tick))).fg(DIM));
        } else {
            info.push(Line::from(format!("Top {proc_count} memory users are listed below. Select with ↑↓.")).fg(DIM));
        }
        f.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }).block(focused_block("Memory")), top);

        let budget = content_width(main);
        let name_w = 36usize.min(budget.saturating_sub(10 + 2 + 11 + 9)).max(8);
        let rows: Vec<Line<'static>> = self
            .mem_info
            .as_ref()
            .map(|i| {
                i.processes
                    .iter()
                    .map(|p| {
                        Line::from(vec![
                            size_span(p.bytes, true),
                            Span::raw("  "),
                            Span::styled(fit(&p.name, name_w), Style::new().fg(BRIGHT)),
                            Span::styled(format!("pid {:<7}", p.pid), Style::new().fg(DIM)),
                            if p.protected { Span::styled(fit("protected", 9), Style::new().fg(DIM)) } else { Span::raw(fit("", 9)) },
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.plist.render(f, main, focused_block("Top memory users"), rows);

        if let Some(j) = &self.job {
            let ratio = if j.total > 0 { j.done as f64 / j.total as f64 } else { 0.0 };
            f.render_widget(gauge(ratio, format!("{} {}/{}", j.label, j.done, j.total)), progress);
        } else {
            f.render_widget(
                Paragraph::new(Line::from("Enter / f: free memory   ·   r: refresh   ·   ← Quick Free Up   ·   F2: dry run").fg(DIM)),
                progress,
            );
        }
    }
}

impl Tab for FreeUpTab {
    fn title(&self) -> &'static str {
        "Free up"
    }

    fn description(&self) -> &'static str {
        "Quick Free Up: disk junk + RAM in one key; the Memory view trims cached RAM only."
    }

    fn activate(&mut self, _ctx: &mut Ctx) {
        if self.job.is_some() {
            return;
        }
        let stale = self.loaded_at.map(|t| t.elapsed() >= REFRESH_AFTER).unwrap_or(true);
        if stale {
            self.plan();
        }
    }

    fn explain(&self) -> Option<crate::explain::Explain> {
        if self.view != 0 {
            return None;
        }
        let it = self.items.get(self.list.sel)?;
        let mut what = format!("{} ({})", it.desc, it.category);
        if let Some(Some(o)) = self.res.get(self.list.sel) {
            what.push_str(&format!(" Currently about {} in {} file(s).", util::fmt_size(o.bytes), o.files));
        }
        Some(crate::explain::Explain {
            title: it.name.to_string(),
            what,
            risk: format!("{} · {} tier", it.risk.label(), clean::TIERS[(it.tier as usize).saturating_sub(1).min(2)]),
            source: "Quick Free Up analysis".into(),
            undo: "Disk junk is deleted after confirmation; RAM trimming only releases cached pages (the OS reclaims them on demand)."
                .into(),
            doc: "https://github.com/philppplik/broom#free-up".into(),
        })
    }

    fn busy(&self, tick: usize) -> Option<String> {
        self.job.as_ref().map(|j| j.status(tick))
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        let Some(j) = self.job.as_mut() else { return };
        let evs = j.poll();
        let finished = j.is_finished();
        for e in evs {
            match e {
                Ev::Item(i, o) => {
                    if let Some(slot) = self.res.get_mut(i) {
                        *slot = Some(o);
                    }
                }
                Ev::MemInfo(m) => {
                    self.mem_info = Some(m);
                    if self.loaded_at.is_none() {
                        self.loaded_at = Some(Instant::now());
                    }
                }
                Ev::PlanDone => {
                    self.loaded_at = Some(Instant::now());
                }
                Ev::QuickDone(rep) => {
                    for (i, it) in rep.items.iter().enumerate() {
                        if let Some(slot) = self.res.get_mut(i) {
                            *slot = Some(Outcome { bytes: it.bytes, files: it.files, note: it.note.clone() });
                        }
                    }
                    self.restore_point = rep.restore_point;
                    if rep.dry_run {
                        ctx.toast(format!("Dry run: would free {} disk + RAM ({})", util::fmt_size(rep.disk_bytes), rep.memory.note));
                    } else {
                        ctx.toast(format!(
                            "Quick Free Up: {} disk + {} RAM freed",
                            util::fmt_size(rep.disk_bytes),
                            util::fmt_size(rep.memory.freed)
                        ));
                    }
                    if !rep.dry_run && rep.disk_bytes > 0 && ctx.settings.confetti {
                        ctx.confetti = Some(ctx.tick);
                    }
                    self.last_mem = Some(rep.memory.clone());
                    self.last_quick = Some(rep);
                }
                Ev::MemFreed(r) => {
                    if r.dry_run {
                        ctx.toast(format!("Dry run: {}", r.note));
                    } else if r.note.starts_with("needs root") || r.note.contains("failed") || r.note.contains("could not") {
                        ctx.error(format!("Free memory: {}", r.note));
                    } else if r.freed > 0 {
                        ctx.toast(format!("Freed {} RAM - {} available now", util::fmt_size(r.freed), util::fmt_size(r.after_available)));
                    } else if r.processes > 0 {
                        ctx.toast(format!(
                            "Trimmed {} background process(es) ({} of cached pages released)",
                            r.processes,
                            util::fmt_size(r.trimmed_bytes)
                        ));
                    } else {
                        ctx.toast("No reclaimable memory found right now");
                    }
                    self.last_mem = Some(r);
                }
            }
        }
        if finished {
            self.job = None;
        }
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&["Quick Free Up", "Memory"], self.view)), tabs);
        match self.view {
            0 => self.render_quick(f, body, ctx),
            _ => self.render_memory(f, body, ctx),
        }
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        self.view = (self.view as i32 + d).rem_euclid(2) as usize;
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        match self.view {
            0 => {
                if self.list.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Enter | KeyCode::Char('f') => return self.confirm_quick(),
                    KeyCode::Char('r') => self.plan(),
                    _ => {}
                }
            }
            _ => {
                if self.plist.nav(&k) {
                    return Cmd::None;
                }
                match k.code {
                    KeyCode::Enter | KeyCode::Char('f') => return self.confirm_mem(),
                    KeyCode::Char('r') => self.refresh_memory(),
                    _ => {}
                }
            }
        }
        let _ = ctx;
        Cmd::None
    }

    fn confirmed(&mut self, tag: u32, _ctx: &mut Ctx) -> Cmd {
        if self.job.is_some() {
            return Cmd::None;
        }
        match tag {
            TAG_QUICK => {
                self.job = Some(Job::spawn("Quick Free Up", |r| {
                    let rep = quick::run(|done, total, label| r.progress(done, total, label));
                    r.send(Ev::QuickDone(rep));
                    r.send(Ev::MemInfo(mem::info(15)));
                }));
            }
            TAG_MEM => {
                self.job = Some(Job::spawn("Freeing memory", |r| {
                    r.send(Ev::MemFreed(mem::free()));
                    r.send(Ev::MemInfo(mem::info(15)));
                }));
            }
            _ => {}
        }
        Cmd::None
    }

    fn click(&mut self, _c: u16, row: u16) {
        if self.view == 0 {
            self.list.click(row);
        } else {
            self.plist.click(row);
        }
    }

    fn scroll(&mut self, d: i32) {
        if self.view == 0 {
            self.list.scroll(d);
        } else {
            self.plist.scroll(d);
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self.view {
            0 => vec![("Enter", "Quick Free Up"), ("r", "re-analyze"), ("←→", "Memory")],
            _ => vec![("Enter/f", "free memory"), ("r", "refresh"), ("←→", "Quick Free Up")],
        }
    }
}
