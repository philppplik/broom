//! Backups tab: undo tweaks, import registry backups, restore quarantine, activity timeline.

use super::list::ListView;
use super::theme::*;
use super::{Cmd, Confirm, Ctx, Job, Tab};
use crate::backups::{self, Set};
use crate::timeline::{self, Event};
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;
#[cfg(windows)]
use std::path::PathBuf;
use std::time::Instant;

const VIEWS: [&str; 4] = ["Tweak journal", "Registry backups", "Quarantine", "Timeline"];
const VIEW_TIMELINE: usize = 3;
const TIMELINE_FRESH_SECS: u64 = 30;

enum TlEv {
    Timeline(Vec<Event>),
    Rollback(Result<crate::session::RollbackReport, String>),
}

struct Overlay {
    title: String,
    lines: Vec<Line<'static>>,
    scroll: u16,
}

pub struct BackupsTab {
    view: usize,
    journal: Vec<crate::tweaks::JournalEntry>,
    regs: Vec<Set>,
    quarantine: Vec<Set>,
    lists: [ListView; 4],
    action: u32,
    timeline: Vec<Event>,
    tl_loaded: Option<Instant>,
    tl_job: Option<Job<TlEv>>,
    rb_job: Option<Job<TlEv>>,
    pending_rb: Option<String>,
    overlay: Option<Overlay>,
}

const TAG_UNDO: u32 = 1;
const TAG_IMPORT: u32 = 2;
const TAG_RESTORE: u32 = 3;
const TAG_PURGE: u32 = 4;
const TAG_TIMELINE_RB: u32 = 5;

impl BackupsTab {
    pub fn new() -> Self {
        BackupsTab {
            view: 0,
            journal: vec![],
            regs: vec![],
            quarantine: vec![],
            lists: Default::default(),
            action: 0,
            timeline: vec![],
            tl_loaded: None,
            tl_job: None,
            rb_job: None,
            pending_rb: None,
            overlay: None,
        }
    }

    fn reload(&mut self) {
        self.journal = crate::tweaks::journal();
        self.journal.reverse();
        self.regs = backups::list("Backups");
        self.quarantine = backups::list_quarantine();
    }

    /// Start the background timeline build when it is missing, stale or forced.
    fn ensure_timeline(&mut self, force: bool) {
        if self.tl_job.is_some() {
            return;
        }
        if !force && self.tl_loaded.is_some_and(|t| t.elapsed().as_secs() < TIMELINE_FRESH_SECS) {
            return;
        }
        self.tl_job = Some(Job::spawn("Loading activity timeline", |r| {
            r.send(TlEv::Timeline(timeline::build()));
        }));
    }

    fn rollback_lines(rep: &crate::session::RollbackReport) -> Vec<Line<'static>> {
        let mut lines = vec![
            Line::from(vec![
                Span::styled(
                    if rep.dry_run { " Preview (nothing changed yet) " } else { " Result " },
                    Style::new().fg(INK).bg(if rep.ok { OK } else { BAD }).add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(" session {}", rep.id)),
            ]),
            Line::default(),
        ];
        for s in &rep.steps {
            lines.push(Line::from(vec![
                Span::styled(if s.ok { " ok " } else { " !! " }, Style::new().fg(if s.ok { OK } else { BAD }).add_modifier(Modifier::BOLD)),
                Span::styled(format!("[{}] ", s.kind), Style::new().fg(DIM)),
                Span::styled(s.label.clone(), Style::new().fg(TEXT)),
            ]));
            if !s.detail.is_empty() {
                lines.push(Line::from(format!("      {}", s.detail)).fg(DIM));
            }
        }
        lines
    }

    fn selected_event(&self) -> Option<&Event> {
        self.timeline.get(self.lists[VIEW_TIMELINE].sel)
    }

    fn timeline_rows(&self, width: usize) -> Vec<Line<'static>> {
        if self.timeline.is_empty() {
            let msg = if self.tl_job.is_some() {
                " Loading timeline..."
            } else {
                " No activity recorded yet. Clean runs, tweaks, quarantine sets and doctor snapshots appear here."
            };
            return vec![Line::from(msg.to_string()).fg(DIM)];
        }
        self.timeline
            .iter()
            .map(|e| {
                let kind_color = match e.kind.as_str() {
                    "tweak" | "plan" => ACCENT2,
                    "quarantine" | "registry" => WARN,
                    "doctor" => OK,
                    _ => DIM,
                };
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled(fit(&e.kind, 10), Style::new().fg(kind_color).add_modifier(Modifier::BOLD)),
                    Span::styled(format!(" {}", fit(&e.at, 16)), Style::new().fg(DIM)),
                    Span::styled(format!(" {}", clip(&e.title, width.saturating_sub(30).max(8))), Style::new().fg(BRIGHT)),
                    Span::styled(
                        if e.bytes > 0 {
                            format!("  {}", util::fmt_size(e.bytes))
                        } else if let Some(score) = e.score {
                            format!("  score {score}/100")
                        } else {
                            String::new()
                        },
                        Style::new().fg(DIM),
                    ),
                ])
            })
            .collect()
    }

    fn detail_lines(&self, width: usize) -> Vec<Line<'static>> {
        let Some(e) = self.selected_event() else {
            return vec![Line::from(" Select an event to see details and its rollback point.").fg(DIM)];
        };
        let mut l = vec![Line::from(vec![
            Span::styled(format!(" {} ", e.kind), Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(clip(&e.title, width.saturating_sub(14).max(8)), Style::new().fg(TEXT)),
        ])];
        if !e.detail.is_empty() {
            l.push(Line::from(format!(" {}", clip(&e.detail, width.saturating_sub(2).max(8)))).fg(DIM));
        }
        let extra = match (e.bytes > 0, e.score, &e.rollback) {
            (true, Some(s), Some(id)) => {
                format!(" {} · score {s}/100 · Enter rolls back session {id} (preview first)", util::fmt_size(e.bytes))
            }
            (true, Some(s), None) => format!(" {} · score {s}/100 · no automatic rollback point", util::fmt_size(e.bytes)),
            (true, None, Some(id)) => format!(" {} · Enter rolls back session {id} (preview first)", util::fmt_size(e.bytes)),
            (true, None, None) => format!(" {} · no automatic rollback point", util::fmt_size(e.bytes)),
            (false, Some(s), Some(id)) => format!(" score {s}/100 · Enter rolls back session {id} (preview first)"),
            (false, Some(s), None) => format!(" score {s}/100 · no automatic rollback point"),
            (false, None, Some(id)) => format!(" Enter rolls back session {id} (preview first)"),
            (false, None, None) => " No automatic rollback point - open the Quarantine view to restore files.".to_string(),
        };
        l.push(Line::from(format!(" {}", clip(&extra, width.saturating_sub(2).max(8)))).fg(if e.rollback.is_some() {
            ACCENT2
        } else {
            DIM
        }));
        l
    }

    fn draw_overlay(&self, f: &mut Frame, area: Rect) {
        let Some(o) = &self.overlay else { return };
        let w = 84.min(area.width.saturating_sub(4)).max(34);
        let h = (o.lines.len() as u16 + 4).min(area.height.saturating_sub(2)).max(8);
        let r = centered(area, w, h);
        f.render_widget(Clear, r);
        f.render_widget(
            Paragraph::new(o.lines.clone())
                .style(Style::new().fg(TEXT))
                .wrap(Wrap { trim: false })
                .scroll((o.scroll, 0))
                .block(focused_block(&o.title).title_bottom(Line::from(" ↑↓ scroll · Esc close ").fg(DIM))),
            r,
        );
    }
}

impl Tab for BackupsTab {
    fn title(&self) -> &'static str {
        "Backups"
    }

    fn description(&self) -> &'static str {
        "Tweak journal, registry backups, quarantine and the activity timeline with rollback points. Left/Right switches view."
    }

    fn activate(&mut self, _ctx: &mut Ctx) {
        self.reload();
        if self.view == VIEW_TIMELINE {
            self.ensure_timeline(false);
        }
    }

    fn tick(&mut self, ctx: &mut Ctx) {
        if let Some(j) = self.tl_job.as_mut() {
            let mut got: Option<Vec<Event>> = None;
            for ev in j.poll() {
                if let TlEv::Timeline(mut v) = ev {
                    got = Some(std::mem::take(&mut v));
                }
            }
            if let Some(v) = got {
                self.timeline = v;
                self.tl_loaded = Some(Instant::now());
            }
            if j.is_finished() {
                self.tl_job = None;
            }
        }
        if let Some(j) = self.rb_job.as_mut() {
            let mut result: Option<Result<crate::session::RollbackReport, String>> = None;
            for ev in j.poll() {
                if let TlEv::Rollback(r) = ev {
                    result = Some(r);
                }
            }
            if j.is_finished() {
                self.rb_job = None;
            }
            if let Some(res) = result {
                match res {
                    Ok(rep) => {
                        let title = format!("Rollback · {}", rep.id);
                        self.overlay = Some(Overlay { title, lines: Self::rollback_lines(&rep), scroll: 0 });
                        ctx.toast(if rep.ok { "Session rolled back" } else { "Rollback finished with problems - see details" });
                        self.reload();
                        self.tl_loaded = None;
                        self.ensure_timeline(true);
                    }
                    Err(e) => ctx.error(e),
                }
            }
        }
    }

    fn busy(&self, tick: usize) -> Option<String> {
        if let Some(j) = self.rb_job.as_ref() {
            return Some(j.status(tick));
        }
        if self.view == VIEW_TIMELINE && self.tl_job.is_some() {
            return self.tl_job.as_ref().map(|j| j.status(tick));
        }
        None
    }

    fn command(&mut self, cmd: &str, _ctx: &mut Ctx) -> Cmd {
        let c = cmd.trim().to_ascii_lowercase();
        if c == "timeline" || c == "view timeline" {
            self.view = VIEW_TIMELINE;
            self.ensure_timeline(false);
        } else if let Some(rest) = c.strip_prefix("view ") {
            if let Ok(n) = rest.trim().parse::<usize>() {
                if n < VIEWS.len() {
                    self.view = n;
                    if n == VIEW_TIMELINE {
                        self.ensure_timeline(false);
                    }
                }
            }
        }
        Cmd::None
    }

    fn render(&mut self, f: &mut Frame, area: Rect, _ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&VIEWS, self.view)), tabs);
        if self.view == VIEW_TIMELINE {
            let [list_area, detail_area] = Layout::vertical([Constraint::Min(4), Constraint::Length(4)]).areas(body);
            let budget = content_width(list_area);
            let rows = self.timeline_rows(budget);
            let t = if self.tl_job.is_some() {
                format!("Activity timeline · {} event(s) · refreshing...", self.timeline.len())
            } else {
                format!("Activity timeline · {} event(s) · Enter rolls back to a point (preview first) · r reloads", self.timeline.len())
            };
            self.lists[VIEW_TIMELINE].render(f, list_area, focused_block(&t), rows);
            let dw = content_width(detail_area);
            let detail = self.detail_lines(dw);
            f.render_widget(Paragraph::new(detail).wrap(Wrap { trim: false }).block(block("Details")), detail_area);
            self.draw_overlay(f, body);
            return;
        }
        match self.view {
            0 => {
                let budget = content_width(body);
                let count_w = 22;
                let name_w = budget.saturating_sub(1 + 18 + count_w).max(10);
                let rows = self
                    .journal
                    .iter()
                    .map(|e| {
                        Line::from(vec![
                            Span::styled(format!(" {}", fit(&e.time, 18)), Style::new().fg(DIM)),
                            Span::styled(fit(&e.name, name_w), Style::new().fg(BRIGHT)),
                            Span::styled(
                                format!(" {}", fit(&format!("{} value(s) recorded", e.restore.len()), count_w - 1)),
                                Style::new().fg(DIM),
                            ),
                        ])
                    })
                    .collect();
                let t = if self.journal.is_empty() {
                    "Tweak journal · nothing applied yet".to_string()
                } else {
                    format!("Tweak journal · {} active tweak(s) · Enter undoes the selected one", self.journal.len())
                };
                self.lists[0].render(f, body, focused_block(&t), rows);
            }
            1 | 2 => {
                let (list, what) = if self.view == 1 { (&self.regs, "registry backup") } else { (&self.quarantine, "quarantine") };
                let budget = content_width(body);
                let count_w = 16;
                let name_w = 60usize.min(budget.saturating_sub(1 + count_w + 10)).max(12);
                let rows = list
                    .iter()
                    .map(|b| {
                        Line::from(vec![
                            Span::styled(format!(" {}", fit(&backups::pretty(&b.name), name_w)), Style::new().fg(BRIGHT)),
                            Span::styled(format!(" {:>5} item(s)  ", b.count), Style::new().fg(DIM)),
                            size_span(b.bytes, true),
                        ])
                    })
                    .collect();
                let hint =
                    if self.view == 1 { "Enter re-imports every key of the set" } else { "Enter puts files back · d deletes for good" };
                let t = format!("{} · {} {what} set(s) · {hint}", VIEWS[self.view], list.len());
                self.lists[self.view].render(f, body, focused_block(&t), rows);
            }
            _ => {}
        }
        self.draw_overlay(f, body);
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        self.view = (self.view as i32 + d).rem_euclid(VIEWS.len() as i32) as usize;
        if self.view == VIEW_TIMELINE {
            self.ensure_timeline(false);
        }
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        if self.overlay.take().is_some() {
            return true;
        }
        if self.tl_job.as_mut().is_some_and(|j| {
            j.cancel();
            true
        }) {
            self.tl_job = None;
            return true;
        }
        false
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        if let Some(o) = self.overlay.as_mut() {
            match k.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::Char('i') => self.overlay = None,
                KeyCode::Down | KeyCode::Char('j') => o.scroll = o.scroll.saturating_add(1),
                KeyCode::Up | KeyCode::Char('k') => o.scroll = o.scroll.saturating_sub(1),
                KeyCode::PageDown => o.scroll = o.scroll.saturating_add(10),
                KeyCode::PageUp => o.scroll = o.scroll.saturating_sub(10),
                _ => {}
            }
            return Cmd::None;
        }
        if self.lists[self.view].nav(&k) {
            return Cmd::None;
        }
        match (self.view, k.code) {
            (VIEW_TIMELINE, KeyCode::Char('r')) => self.ensure_timeline(true),
            (_, KeyCode::Char('r')) => {
                self.reload();
                if self.view == VIEW_TIMELINE {
                    self.ensure_timeline(true);
                }
            }
            (1, KeyCode::Char('o')) | (2, KeyCode::Char('o')) => {
                if let Some(b) = (if self.view == 1 { &self.regs } else { &self.quarantine }).get(self.lists[self.view].sel) {
                    util::open_in_file_manager(&b.path);
                }
            }
            (0, KeyCode::Enter) => {
                if let Some(e) = self.journal.get(self.lists[0].sel) {
                    self.action = TAG_UNDO;
                    return Cmd::Confirm(Confirm {
                        title: "Undo tweak".into(),
                        body: vec![Line::from(format!("Restore the values from before '{}' was applied?", e.name))],
                        yes: "Undo".into(),
                        danger: false,
                        tag: TAG_UNDO,
                    });
                }
            }
            (1, KeyCode::Enter) => {
                if !cfg!(windows) {
                    ctx.error("Registry backups exist on Windows only");
                } else if let Some(b) = self.regs.get(self.lists[1].sel) {
                    return Cmd::Confirm(Confirm {
                        title: "Import registry backup".into(),
                        body: vec![
                            Line::from(format!("Re-import all {} keys from {}?", b.count, backups::pretty(&b.name))),
                            Line::from("Restores values Broom removed or changed in that run.").fg(DIM),
                        ],
                        yes: "Import".into(),
                        danger: false,
                        tag: TAG_IMPORT,
                    });
                }
            }
            (2, KeyCode::Enter) => {
                if let Some(b) = self.quarantine.get(self.lists[2].sel) {
                    return Cmd::Confirm(Confirm {
                        title: "Restore from quarantine".into(),
                        body: vec![Line::from(format!("Move everything in '{}' back to its original place?", backups::pretty(&b.name)))],
                        yes: "Restore".into(),
                        danger: false,
                        tag: TAG_RESTORE,
                    });
                }
            }
            (2, KeyCode::Char('d')) | (2, KeyCode::Delete) => {
                if let Some(b) = self.quarantine.get(self.lists[2].sel) {
                    return Cmd::Confirm(Confirm {
                        title: "Delete for good".into(),
                        body: vec![Line::from(format!("Permanently delete '{}' ({})?", backups::pretty(&b.name), util::fmt_size(b.bytes)))],
                        yes: "Delete".into(),
                        danger: true,
                        tag: TAG_PURGE,
                    });
                }
            }
            (VIEW_TIMELINE, KeyCode::Enter) => {
                let Some(e) = self.selected_event().cloned() else { return Cmd::None };
                let Some(id) = e.rollback.clone() else {
                    ctx.toast("No rollback point for this event - open the Quarantine view to restore files");
                    return Cmd::None;
                };
                match crate::session::rollback(&id, true) {
                    Ok(rep) => {
                        let mut body = Self::rollback_lines(&rep);
                        if body.len() > 12 {
                            body.truncate(11);
                            body.push(Line::from("… more steps (the rollback shows all of them afterwards)").fg(DIM));
                        }
                        body.push(Line::default());
                        body.push(Line::from(format!("Roll back the whole session '{id}' now?")).fg(TEXT));
                        self.pending_rb = Some(id);
                        return Cmd::Confirm(Confirm {
                            title: "Roll back session".into(),
                            body,
                            yes: "Roll back".into(),
                            danger: false,
                            tag: TAG_TIMELINE_RB,
                        });
                    }
                    Err(err) => ctx.error(err),
                }
            }
            _ => {}
        }
        Cmd::None
    }

    fn confirmed(&mut self, tag: u32, ctx: &mut Ctx) -> Cmd {
        match tag {
            TAG_UNDO => {
                if let Some(e) = self.journal.get(self.lists[0].sel).cloned() {
                    match crate::tweaks::undo_journal_entry(&e.id) {
                        Ok(()) if bfs::dry() => ctx.toast(format!("Dry run: would undo {}", e.name)),
                        Ok(()) => ctx.toast(format!("Undone: {}", e.name)),
                        Err(x) => ctx.error(x),
                    }
                }
            }
            #[cfg(windows)]
            TAG_IMPORT => {
                if let Some(b) = self.regs.get(self.lists[1].sel) {
                    let mut files: Vec<PathBuf> =
                        std::fs::read_dir(&b.path).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
                    files.sort();
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would import {} registry file(s)", files.len()));
                    } else {
                        let ok = files.iter().filter(|f| crate::util::reg::import(f)).count();
                        ctx.toast(format!("Imported {ok} of {} registry files", files.len()));
                    }
                }
            }
            TAG_RESTORE => {
                if let Some(b) = self.quarantine.get(self.lists[2].sel) {
                    let n = bfs::restore_quarantine(&b.path);
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would restore {n} item(s)"));
                    } else {
                        ctx.toast(format!("Restored {n} item(s)"));
                    }
                }
            }
            TAG_PURGE => {
                if bfs::dry() {
                    ctx.toast("Dry run: quarantine folder would be deleted");
                } else if let Some(b) = self.quarantine.get(self.lists[2].sel) {
                    match backups::purge(b) {
                        Ok(()) => ctx.toast("Deleted"),
                        Err(e) => ctx.error(e),
                    }
                }
            }
            TAG_TIMELINE_RB => {
                if let Some(id) = self.pending_rb.take() {
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would roll back session {id}"));
                    } else if self.rb_job.is_some() {
                        ctx.toast("A rollback is already running");
                    } else {
                        let sid = id.clone();
                        self.rb_job = Some(Job::spawn(&format!("Rolling back session {id}"), move |r| {
                            let res = crate::session::rollback(&sid, false);
                            r.send(TlEv::Rollback(res));
                        }));
                        ctx.toast(format!("Rolling back session {id}..."));
                    }
                }
            }
            _ => {}
        }
        self.reload();
        Cmd::None
    }

    fn click(&mut self, _c: u16, row: u16) {
        self.lists[self.view].click(row);
    }

    fn scroll(&mut self, d: i32) {
        if let Some(o) = self.overlay.as_mut() {
            if d < 0 {
                o.scroll = o.scroll.saturating_sub((-d) as u16);
            } else {
                o.scroll = o.scroll.saturating_add(d as u16);
            }
            return;
        }
        self.lists[self.view].scroll(d);
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self.view {
            0 => vec![("Enter", "undo"), ("r", "reload")],
            1 => vec![("Enter", "import"), ("o", "open folder"), ("r", "reload")],
            2 => vec![("Enter", "restore"), ("d", "delete"), ("o", "open folder"), ("r", "reload")],
            VIEW_TIMELINE => vec![("Enter", "rollback (preview)"), ("r", "reload")],
            _ => vec![("r", "reload")],
        }
    }
}
