//! Backups tab: undo tweaks, import registry backups, restore quarantine and settings.

use super::list::ListView;
use super::theme::*;
use super::{Cmd, Confirm, Ctx, Tab};
use crate::backups::{self, Set};
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
#[cfg(windows)]
use std::path::PathBuf;

const VIEWS: [&str; 4] = ["Tweak journal", "Registry backups", "Quarantine", "Settings"];
const VIEW_SETTINGS: usize = 3;

pub struct BackupsTab {
    view: usize,
    journal: Vec<crate::tweaks::JournalEntry>,
    regs: Vec<Set>,
    quarantine: Vec<Set>,
    lists: [ListView; 4],
    action: u32,
}

const TAG_UNDO: u32 = 1;
const TAG_IMPORT: u32 = 2;
const TAG_RESTORE: u32 = 3;
const TAG_PURGE: u32 = 4;

impl BackupsTab {
    pub fn new() -> Self {
        BackupsTab { view: 0, journal: vec![], regs: vec![], quarantine: vec![], lists: Default::default(), action: 0 }
    }

    fn reload(&mut self) {
        self.journal = crate::tweaks::journal();
        self.journal.reverse();
        self.regs = backups::list("Backups");
        self.quarantine = backups::list_quarantine();
    }
}

impl Tab for BackupsTab {
    fn title(&self) -> &'static str {
        "Backups"
    }

    fn description(&self) -> &'static str {
        "Tweak journal, registry backups, quarantine and settings. Left/Right switches view."
    }

    fn activate(&mut self, _ctx: &mut Ctx) {
        self.reload();
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&VIEWS, self.view)), tabs);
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
            VIEW_SETTINGS => {
                let rows: Vec<Line<'static>> = crate::settings::KEYS
                    .iter()
                    .map(|(k, desc)| {
                        let on = crate::settings::get(&ctx.settings, k).unwrap_or(false);
                        Line::from(vec![
                            checkbox(on),
                            Span::styled(format!("{:<12}", k), Style::new().fg(BRIGHT)),
                            Span::styled(*desc, Style::new().fg(TEXT)),
                        ])
                    })
                    .collect();
                let path = util::ellipsize(&crate::settings::path().display().to_string(), 52);
                let t = format!("Settings · saved to {path} · Space toggles");
                self.lists[VIEW_SETTINGS].render(f, body, focused_block(&t), rows);
            }
            _ => {}
        }
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        self.view = (self.view as i32 + d).rem_euclid(VIEWS.len() as i32) as usize;
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        if self.lists[self.view].nav(&k) {
            return Cmd::None;
        }
        match (self.view, k.code) {
            (_, KeyCode::Char('r')) => self.reload(),
            (VIEW_SETTINGS, KeyCode::Char(' ')) | (VIEW_SETTINGS, KeyCode::Enter) => {
                let sel = self.lists[VIEW_SETTINGS].sel.min(crate::settings::KEYS.len() - 1);
                let (key, _) = crate::settings::KEYS[sel];
                let cur = crate::settings::get(&ctx.settings, key).unwrap_or(false);
                let on = !cur;
                if bfs::dry() {
                    ctx.toast(format!("Dry run: would set {key} = {}", if on { "on" } else { "off" }));
                } else if let Err(e) = crate::settings::set(&mut ctx.settings, key, on).and_then(|_| crate::settings::save(&ctx.settings)) {
                    ctx.error(format!("Could not save settings: {e}"));
                } else {
                    ctx.toast(format!("{key} = {}", if on { "on" } else { "off" }));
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
            _ => {}
        }
        self.reload();
        Cmd::None
    }

    fn click(&mut self, _c: u16, row: u16) {
        self.lists[self.view].click(row);
    }

    fn scroll(&mut self, d: i32) {
        self.lists[self.view].scroll(d);
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self.view {
            0 => vec![("Enter", "undo"), ("r", "reload")],
            1 => vec![("Enter", "import"), ("o", "open folder")],
            2 => vec![("Enter", "restore"), ("d", "delete"), ("o", "open folder")],
            _ => vec![("Space", "toggle"), ("r", "reload")],
        }
    }
}
