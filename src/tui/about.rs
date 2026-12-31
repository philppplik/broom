//! About tab: overview, developer, credits and the MIT license in four views.
//!
//! On wide terminals a header card shows the logo, version, platform, repository, data folder and
//! privacy facts at a glance. Each view scrolls with the same wrap-aware scroll limit as Home.

use super::theme::*;
use super::{Cmd, Ctx, Tab};
use crate::about;
use crate::util;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

const VIEWS: [&str; 4] = ["Overview", "Developer", "Credits", "License"];
const VIEW_OVERVIEW: usize = 0;
const VIEW_DEVELOPER: usize = 1;
const VIEW_CREDITS: usize = 2;
const VIEW_LICENSE: usize = 3;

pub struct AboutTab {
    view: usize,
    scroll: u16,
}

impl AboutTab {
    pub fn new() -> Self {
        AboutTab { view: VIEW_OVERVIEW, scroll: 0 }
    }
}

fn heading(text: &str) -> Line<'static> {
    Line::from(text.to_string()).fg(ACCENT).bold()
}

fn kv(key: &str, value: &str, color: Color) -> Line<'static> {
    Line::from(vec![Span::styled(format!("  {key:<12}"), Style::new().fg(DIM)), Span::styled(value.to_string(), Style::new().fg(color))])
}

/// Header card: logo on the left, at-a-glance facts on the right.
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

impl Tab for AboutTab {
    fn title(&self) -> &'static str {
        "About"
    }

    fn description(&self) -> &'static str {
        "About Broom, the developer, third-party notices and licenses. ← → switches view; ↑↓ scrolls; o opens the data folder."
    }

    fn render(&mut self, f: &mut Frame, area: Rect, _ctx: &Ctx) {
        let [tabs, body] = Layout::vertical([Constraint::Length(2), Constraint::Min(4)]).areas(area);
        f.render_widget(Paragraph::new(subviews(&VIEWS, self.view)), tabs);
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
        } else if self.view != VIEW_OVERVIEW {
            self.view = VIEW_OVERVIEW;
            true
        } else {
            false
        }
    }

    fn key(&mut self, k: KeyEvent, _ctx: &mut Ctx) -> Cmd {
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
        if d < 0 {
            self.scroll = self.scroll.saturating_sub((-d) as u16);
        } else {
            self.scroll = self.scroll.saturating_add(d as u16);
        }
    }

    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![("←→", "view"), ("↑↓", "scroll"), ("o", "open data folder")]
    }
}
