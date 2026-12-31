//! Settings tab (9): preferences, themes and the About views in one place.
//!
//! Views (← →): Settings, Overview, Developer, Credits, License.
//! Settings holds the four switches and the theme picker (Space cycles the look).
//! The About views share a header card with logo, version and facts.

use super::list::ListView;
use super::theme::{self, *};
use super::{Cmd, Ctx, Tab};
use crate::about;
use crate::util::{self, fs as bfs};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

const VIEWS: [&str; 5] = ["Settings", "Overview", "Developer", "Credits", "License"];
const VIEW_SETTINGS: usize = 0;
const VIEW_OVERVIEW: usize = 1;
const VIEW_DEVELOPER: usize = 2;
const VIEW_CREDITS: usize = 3;
const VIEW_LICENSE: usize = 4;
/// Row index of the theme picker in the Settings view (after the four switches).
const THEME_ROW: usize = 4;

pub struct SettingsTab {
    view: usize,
    scroll: u16,
    list: ListView,
}

impl SettingsTab {
    pub fn new() -> Self {
        SettingsTab { view: VIEW_SETTINGS, scroll: 0, list: ListView::default() }
    }

    fn reload(&mut self, ctx: &mut Ctx) {
        ctx.settings = crate::settings::load();
        theme::set_theme(&ctx.settings.theme);
    }

    /// Apply and store the theme from `ctx.settings` (dry run blocks the write).
    fn save_theme(&self, ctx: &mut Ctx, toast: bool) {
        if bfs::dry() {
            ctx.toast(format!("Dry run: would set theme = {}", ctx.settings.theme));
            return;
        }
        if let Err(e) = crate::settings::save(&ctx.settings) {
            ctx.error(format!("Could not save settings: {e}"));
        } else if toast {
            let t = theme::active();
            ctx.toast(format!("Theme: {} ({}/{})", t.label, theme::active_index() + 1, theme::THEMES.len()));
        }
    }

    fn settings_rows(&self, ctx: &Ctx) -> Vec<Line<'static>> {
        let mut rows: Vec<Line<'static>> = crate::settings::KEYS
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
        let t = theme::active();
        rows.push(Line::from(vec![
            Span::styled(" ◉  ", Style::new().fg(ACCENT).bold()),
            Span::styled(format!("{:<12}", "theme"), Style::new().fg(BRIGHT)),
            Span::styled(format!("‹ {} ›", t.label), Style::new().fg(ACCENT).bold()),
            Span::styled(
                format!("  ({}/{})  {}  ·  Space cycles the look", theme::active_index() + 1, theme::THEMES.len(), t.key),
                Style::new().fg(DIM),
            ),
        ]));
        rows
    }
}

fn heading(text: &str) -> Line<'static> {
    Line::from(text.to_string()).fg(ACCENT).bold()
}

fn kv(key: &str, value: &str, color: Color) -> Line<'static> {
    Line::from(vec![Span::styled(format!("  {key:<12}"), Style::new().fg(DIM)), Span::styled(value.to_string(), Style::new().fg(color))])
}

/// Header card of the About views: logo on the left, at-a-glance facts on the right.
fn draw_header(f: &mut Frame, area: Rect) {
    let title = format!("Broom {} · {} · {} {}", util::VERSION, about::LICENSE, util::sys::os_pretty(), util::native_arch());
    let block = focused_block(&title);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [left, right] = Layout::horizontal([Constraint::Length(54), Constraint::Min(0)]).areas(inner);
    let mut l: Vec<Line<'static>> = logo_lines();
    l.push(Line::from("Clean · Free up · Uninstall · Tweak · Diagnose · Tools".to_string()).fg(ACCENT2).bold());
    f.render_widget(Paragraph::new(l), left);
    let w = right.width.saturating_sub(1) as usize;
    if w < 30 {
        return;
    }
    let val_w = w.saturating_sub(13);
    let row = |k: &str, v: &str, c: Color| kv(k, &clip(v, val_w), c);
    let crates = format!("{} third-party projects · {} Rust crates", about::CREDITS.len(), about::CRATES.len());
    let rows = vec![
        row("Version", &format!("{} · {}", util::VERSION, about::LICENSE), ACCENT2),
        row("Platform", &format!("{} · {}", util::sys::os_pretty(), util::native_arch()), TEXT),
        row("Repository", about::REPO, ACCENT2),
        row("Data folder", &util::data_dir().display().to_string(), TEXT),
        row("Credits", &crates, TEXT),
        row("Privacy", "No telemetry, no background network", OK),
    ];
    f.render_widget(Paragraph::new(rows), right);
}

fn overview_lines() -> Vec<Line<'static>> {
    let mut l = vec![
        heading("About Broom"),
        Line::from(about::DESCRIPTION.to_string()).fg(TEXT),
        Line::from("No telemetry, no account, every change backed up.".to_string()).fg(DIM),
        Line::default(),
        heading("What Broom does"),
    ];
    for (name, desc, _) in super::home::ACTIONS {
        l.push(Line::from(vec![
            Span::styled(format!("  {name:<11}"), Style::new().fg(BRIGHT).bold()),
            Span::styled(desc, Style::new().fg(TEXT)),
        ]));
    }
    l.push(Line::default());
    l.push(heading("This session"));
    l.push(kv("Session log", &util::log_path().display().to_string(), TEXT));
    l.push(kv("Data folder", &format!("{}   (o opens it)", util::data_dir().display()), TEXT));
    l
}

fn developer_lines() -> Vec<Line<'static>> {
    let mut l = vec![
        Line::from(vec![
            Span::styled(about::AUTHOR.to_string(), Style::new().fg(ACCENT2).bold()),
            Span::styled(format!("  ·  {}", about::HANDLE), Style::new().fg(TEXT)),
        ]),
        Line::from(about::GITHUB.to_string()).fg(DIM),
        Line::default(),
        heading("Education & work"),
    ];
    for s in about::EDUCATION {
        l.push(Line::from(format!("  · {s}")).fg(TEXT));
    }
    l.push(Line::default());
    l.push(heading("How I work"));
    for s in about::APPROACH {
        l.push(Line::from(format!("  · {s}")).fg(TEXT));
    }
    l
}

fn credits_lines() -> Vec<Line<'static>> {
    let mut l = vec![heading("Third-party notices")];
    for role in about::ROLES {
        l.push(Line::default());
        l.push(Line::from(about::role_title(role).to_string()).fg(ACCENT2).bold());
        for c in about::CREDITS.iter().filter(|c| c.role == role) {
            l.push(Line::from(vec![
                Span::styled(format!("  {}  ", c.name), Style::new().fg(ACCENT2).bold()),
                Span::styled(format!("by {} · {}", c.author, c.license), Style::new().fg(DIM)),
            ]));
            l.push(Line::from(format!("      {}", c.url)).fg(TEXT));
            l.push(Line::from(format!("      {}", c.what)).fg(DIM));
        }
    }
    l.push(Line::default());
    l.push(heading("Direct Rust crates"));
    for (name, license) in about::CRATES {
        l.push(Line::from(vec![
            Span::styled(format!("  {name:<14}"), Style::new().fg(ACCENT2).bold()),
            Span::styled(license.to_string(), Style::new().fg(DIM)),
        ]));
    }
    l
}

fn license_lines() -> Vec<Line<'static>> {
    let mut l = vec![heading(&format!("License ({})", about::LICENSE))];
    for line in about::MIT_TEXT.lines() {
        l.push(Line::from(line.to_string()).fg(if line.starts_with("Copyright") { ACCENT2 } else { TEXT }));
    }
    l
}

impl Tab for SettingsTab {
    fn title(&self) -> &'static str {
        "Settings"
    }

    fn description(&self) -> &'static str {
        "Settings, themes and About Broom. ← → switches view; ↑↓ moves; Space toggles or cycles the theme."
    }

    fn render(&mut self, f: &mut Frame, area: Rect, ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&VIEWS, self.view)), tabs);
        if self.view == VIEW_SETTINGS {
            let rows = self.settings_rows(ctx);
            let path = util::ellipsize(&crate::settings::path().display().to_string(), 52);
            let t = format!("Settings · saved to {path} · Space toggles, theme cycles");
            self.list.render(f, body, focused_block(&t), rows);
            return;
        }
        let lines = match self.view {
            VIEW_OVERVIEW => overview_lines(),
            VIEW_DEVELOPER => developer_lines(),
            VIEW_CREDITS => credits_lines(),
            _ => license_lines(),
        };
        let content = if body.height >= 15 && body.width >= 96 {
            let [header, content] = Layout::vertical([Constraint::Length(8), Constraint::Min(4)]).areas(body);
            draw_header(f, header);
            content
        } else {
            body
        };
        let inner_w = content.width.saturating_sub(4).max(1) as usize;
        let total: usize = lines.iter().map(|line| line.width().div_ceil(inner_w).max(1)).sum();
        let max_scroll = total.saturating_sub(content.height as usize) as u16;
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
        let title = if max_scroll > 0 {
            format!("{} · {} · ↑↓ scroll {}/{max_scroll}", VIEWS[self.view], about::NAME, self.scroll)
        } else {
            format!("{} · {}", VIEWS[self.view], about::NAME)
        };
        let para = Paragraph::new(lines).style(Style::new().fg(TEXT)).wrap(Wrap { trim: false }).scroll((self.scroll, 0));
        f.render_widget(para.block(focused_block(&title)), content);
    }

    fn sub(&mut self, d: i32, _ctx: &mut Ctx) {
        self.view = (self.view as i32 + d).rem_euclid(VIEWS.len() as i32) as usize;
        self.scroll = 0;
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        if self.scroll != 0 {
            self.scroll = 0;
            true
        } else if self.view != VIEW_SETTINGS {
            self.view = VIEW_SETTINGS;
            true
        } else {
            false
        }
    }

    fn key(&mut self, k: KeyEvent, ctx: &mut Ctx) -> Cmd {
        if self.view == VIEW_SETTINGS {
            if self.list.nav(&k) {
                return Cmd::None;
            }
            let sel = self.list.sel.min(THEME_ROW);
            match k.code {
                KeyCode::Char(' ') | KeyCode::Enter if sel == THEME_ROW => {
                    let key = theme::cycle_theme(1);
                    ctx.settings.theme = key.to_string();
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set theme = {key}"));
                    } else {
                        self.save_theme(ctx, true);
                    }
                }
                KeyCode::Char(' ') | KeyCode::Enter => {
                    let (key, _) = crate::settings::KEYS[sel];
                    let on = !crate::settings::get(&ctx.settings, key).unwrap_or(false);
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set {key} = {}", if on { "on" } else { "off" }));
                    } else if let Err(e) =
                        crate::settings::set(&mut ctx.settings, key, on).and_then(|_| crate::settings::save(&ctx.settings))
                    {
                        ctx.error(format!("Could not save settings: {e}"));
                    } else {
                        ctx.toast(format!("{key} = {}", if on { "on" } else { "off" }));
                    }
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    let delta = if k.code == KeyCode::Char('t') { 1 } else { -1 };
                    let key = theme::cycle_theme(delta);
                    ctx.settings.theme = key.to_string();
                    if bfs::dry() {
                        ctx.toast(format!("Dry run: would set theme = {key}"));
                    } else {
                        self.save_theme(ctx, true);
                    }
                }
                KeyCode::Char('r') => self.reload(ctx),
                _ => {}
            }
            return Cmd::None;
        }
        match k.code {
            KeyCode::Char('o') => util::open_in_file_manager(&util::data_dir()),
            KeyCode::Up | KeyCode::Char('k') => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => self.scroll = self.scroll.saturating_add(1),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(10),
            KeyCode::Home | KeyCode::Char('g') => self.scroll = 0,
            KeyCode::End | KeyCode::Char('G') => self.scroll = u16::MAX,
            _ => {}
        }
        Cmd::None
    }

    fn scroll(&mut self, d: i32) {
        if self.view == VIEW_SETTINGS {
            self.list.scroll(d.signum());
            return;
        }
        if d < 0 {
            self.scroll = self.scroll.saturating_sub((-d) as u16);
        } else {
            self.scroll = self.scroll.saturating_add(d as u16);
        }
    }

    fn click(&mut self, _c: u16, row: u16) {
        if self.view == VIEW_SETTINGS {
            self.list.click(row);
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        match self.view {
            VIEW_SETTINGS => vec![("Space", "toggle / cycle theme"), ("t", "next theme"), ("r", "reload")],
            VIEW_OVERVIEW | VIEW_DEVELOPER | VIEW_CREDITS | VIEW_LICENSE => vec![("↑↓", "scroll"), ("o", "open data folder")],
            _ => vec![],
        }
    }
}
