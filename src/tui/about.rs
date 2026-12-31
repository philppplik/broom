//! About tab: About Broom, the developer, third-party notices, crate licenses and the MIT text.

use super::theme::*;
use super::{Cmd, Ctx, Tab};
use crate::util;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

pub struct AboutTab {
    scroll: u16,
}

impl AboutTab {
    pub fn new() -> Self {
        AboutTab { scroll: 0 }
    }
}

impl Tab for AboutTab {
    fn title(&self) -> &'static str {
        "About"
    }

    fn description(&self) -> &'static str {
        "About Broom, the developer, third-party notices and licenses. ↑↓ scrolls; o opens the data folder."
    }

    fn render(&mut self, f: &mut Frame, area: Rect, _ctx: &Ctx) {
        let mut l = logo_lines();
        l.push(
            Line::from(format!("{} {} · {} · {}", crate::about::NAME, util::VERSION, crate::about::LICENSE, crate::about::REPO))
                .fg(ACCENT2),
        );
        l.push(Line::default());
        l.push(Line::from("About Broom").bold());
        l.push(Line::from(format!("  {}", crate::about::DESCRIPTION)).fg(TEXT));
        l.push(Line::from(format!("  Version {} · {} · Source: {}", util::VERSION, crate::about::LICENSE, crate::about::REPO)).fg(TEXT));
        l.push(Line::from(format!("  Platform: {} · {}", util::sys::os_pretty(), util::native_arch())).fg(TEXT));
        l.push(Line::from("  No telemetry, no background network, every change backed up.").fg(DIM));
        l.push(Line::from(format!("  Data folder: {}   (o opens it)", util::data_dir().display())).fg(DIM));
        l.push(Line::from(format!("  This session's log: {}", util::log_path().display())).fg(DIM));
        l.push(Line::default());
        l.push(Line::from("About the developer").bold());
        l.push(Line::from(format!("  {} · {} · {}", crate::about::AUTHOR, crate::about::HANDLE, crate::about::GITHUB)).fg(ACCENT2));
        l.push(Line::from("  Education & work").fg(ACCENT));
        for s in crate::about::EDUCATION {
            l.push(Line::from(format!("    · {s}")).fg(TEXT));
        }
        l.push(Line::from("  How I work").fg(ACCENT));
        for s in crate::about::APPROACH {
            l.push(Line::from(format!("    · {s}")).fg(TEXT));
        }
        l.push(Line::default());
        l.push(Line::from("Third-party notices").bold());
        for role in crate::about::ROLES {
            l.push(Line::from(format!("  {}", crate::about::role_title(role))).fg(ACCENT));
            for c in crate::about::CREDITS.iter().filter(|c| c.role == role) {
                l.push(Line::from(vec![
                    Span::styled(format!("    {}  ", c.name), Style::new().fg(ACCENT2).bold()),
                    Span::styled(format!("by {} · {}", c.author, c.license), Style::new().fg(DIM)),
                ]));
                l.push(Line::from(format!("      {}", c.url)).fg(TEXT));
                l.push(Line::from(format!("      {}", c.what)).fg(DIM));
            }
        }
        l.push(Line::default());
        l.push(Line::from("Direct Rust crates").bold());
        let crates: Vec<String> = crate::about::CRATES.iter().map(|(n, lic)| format!("{n} ({lic})")).collect();
        l.push(Line::from(format!("  {}", crates.join(", "))).fg(TEXT));
        l.push(Line::default());
        l.push(Line::from(format!("License ({})", crate::about::LICENSE)).bold());
        for line in crate::about::MIT_TEXT.lines() {
            l.push(Line::from(format!("  {line}")).fg(DIM));
        }
        let inner_w = area.width.saturating_sub(4).max(1) as usize;
        let total: usize = l.iter().map(|line| line.width().div_ceil(inner_w).max(1)).sum();
        let para = Paragraph::new(l).style(Style::new().fg(TEXT)).wrap(Wrap { trim: false });
        let max_scroll = total.saturating_sub(area.height as usize) as u16;
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
        let title = if max_scroll > 0 {
            format!("About & credits · ↑↓ scroll {}/{max_scroll}", self.scroll)
        } else {
            "About & credits".to_string()
        };
        f.render_widget(para.scroll((self.scroll, 0)).block(focused_block(&title)), area);
    }

    fn cancel(&mut self, _ctx: &mut Ctx) -> bool {
        if self.scroll != 0 {
            self.scroll = 0;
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
        vec![("↑↓", "scroll"), ("o", "open data folder")]
    }
}
