//! Colors, styles, logo and small rendering helpers shared by all tabs.

use crate::util::{self, Risk};
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Gauge, Padding};

// Calm, low-glare palette: soft blues, muted slates and gentle status colors.
pub const ACCENT: Color = Color::Rgb(126, 168, 232);
pub const ACCENT2: Color = Color::Rgb(224, 178, 120);
pub const DIM: Color = Color::Rgb(112, 120, 146);
pub const BORDER: Color = Color::Rgb(58, 64, 88);
pub const OK: Color = Color::Rgb(150, 200, 140);
pub const WARN: Color = Color::Rgb(226, 184, 120);
pub const BAD: Color = Color::Rgb(232, 130, 140);
pub const TEXT: Color = Color::Rgb(170, 178, 205);
pub const BRIGHT: Color = Color::Rgb(226, 232, 250);
/// Text drawn on filled accent colors.
pub const INK: Color = Color::Rgb(20, 22, 32);
/// Quiet bar and key-cap background.
pub const SURFACE: Color = Color::Rgb(28, 32, 48);
/// Selected list row.
pub const SELECT: Color = Color::Rgb(44, 52, 82);
/// Secondary label color (e.g. tweak sources).
pub const SOURCE: Color = Color::Rgb(178, 146, 214);
pub const LOGO_LOW: Color = Color::Rgb(92, 116, 170);

pub const LOGO: [&str; 5] = [
    r"    ____                            ",
    r"   / __ )_________  ____  ____ ___  ",
    r"  / __  / ___/ __ \/ __ \/ __ `__ \ ",
    r" / /_/ / /  / /_/ / /_/ / / / / / / ",
    r"/_____/_/   \____/\____/_/ /_/ /_/  ",
];
pub const BROOM: [&str; 5] =
    [r"        ||        ", r"        ||        ", r"       /||\       ", r"      //||\\   .  ", r"     ///||\\\ .:: "];

pub fn logo_lines() -> Vec<Line<'static>> {
    (0..5)
        .map(|i| {
            Line::from(vec![
                Span::styled(LOGO[i], Style::new().fg(if i < 3 { ACCENT } else { LOGO_LOW }).add_modifier(Modifier::BOLD)),
                Span::styled(BROOM[i], Style::new().fg(if i < 2 { DIM } else { ACCENT2 })),
            ])
        })
        .collect()
}

/// Display width of `s` in terminal cells.
pub fn text_width(s: &str) -> usize {
    Line::from(s).width()
}

/// Cut `s` to `width` terminal cells, adding "…" when it is too long.
pub fn clip(s: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text_width(s) <= width {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().collect();
    loop {
        chars.pop();
        let mut cand: String = chars.iter().collect();
        cand.push('…');
        if text_width(&cand) <= width || chars.is_empty() {
            return cand;
        }
    }
}

/// Clip `s` to `width` terminal cells (adding "…" when cut) and pad it with spaces to exactly `width`.
pub fn fit(s: &str, width: usize) -> String {
    let mut out = clip(s, width);
    let pad = width.saturating_sub(text_width(&out));
    out.extend(std::iter::repeat_n(' ', pad));
    out
}

/// Usable text width inside a bordered block with horizontal padding,
/// keeping one column free for the scrollbar.
pub fn content_width(area: Rect) -> usize {
    area.width.saturating_sub(5) as usize
}

pub fn block(title: &str) -> Block<'static> {
    Block::new()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER))
        .title(Line::from(format!(" {title} ")).fg(ACCENT).bold())
        .padding(Padding::horizontal(1))
}

pub fn focused_block(title: &str) -> Block<'static> {
    block(title).border_style(Style::new().fg(ACCENT))
}

/// Bar of sub-views inside a tab: active view filled, others quiet, plus a switch hint.
pub fn subviews(views: &[&str], active: usize) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (i, v) in views.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        let style = if i == active { Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::new().fg(TEXT) };
        spans.push(Span::styled(format!(" {v} "), style));
    }
    spans.push(Span::styled("  ← → switch view", Style::new().fg(DIM)));
    Line::from(spans)
}

pub fn risk_span(r: Risk) -> Span<'static> {
    let c = match r {
        Risk::Safe => OK,
        Risk::Moderate => WARN,
        Risk::Aggressive => BAD,
    };
    Span::styled(format!("{:<10}", r.label()), Style::new().fg(c))
}

pub fn size_span(bytes: u64, measured: bool) -> Span<'static> {
    let c = if bytes >= 1 << 30 {
        BAD
    } else if bytes >= 100 << 20 {
        WARN
    } else if bytes > 0 {
        TEXT
    } else {
        DIM
    };
    let txt = if bytes == 0 {
        "-".to_string()
    } else if measured {
        util::fmt_size(bytes)
    } else {
        format!("~{}", util::fmt_size(bytes))
    };
    Span::styled(format!("{txt:>10}"), Style::new().fg(c))
}

pub fn checkbox(on: bool) -> Span<'static> {
    if on {
        Span::styled("[x] ", Style::new().fg(OK).bold())
    } else {
        Span::styled("[ ] ", Style::new().fg(DIM))
    }
}

pub fn key(k: &str) -> Span<'static> {
    Span::styled(format!(" {k} "), Style::new().fg(BRIGHT).bg(SURFACE).add_modifier(Modifier::BOLD))
}

/// "␣ toggle  a all ..." footer from (key, label) pairs
pub fn hints(pairs: &[(&str, &str)]) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (i, (k, l)) in pairs.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(key(k));
        spans.push(Span::styled(format!(" {l}"), Style::new().fg(TEXT)));
    }
    Line::from(spans)
}

pub fn highlight() -> Style {
    Style::new().bg(SELECT)
}

/// Progress bar in the shared palette.
pub fn gauge(ratio: f64, label: impl Into<String>) -> Gauge<'static> {
    gauge_with(ratio, label, ACCENT)
}

pub fn gauge_with(ratio: f64, label: impl Into<String>, color: Color) -> Gauge<'static> {
    Gauge::default()
        .ratio(ratio.clamp(0.0, 1.0))
        .label(Span::styled(format!(" {} ", label.into()), Style::new().fg(BRIGHT)))
        .style(Style::new().fg(BRIGHT).bg(SURFACE))
        .gauge_style(Style::new().fg(color).bg(SURFACE))
}

/// Centered rectangle of the given size (clamped to `area`).
pub fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let [r] = Layout::horizontal([Constraint::Length(w.min(area.width))]).flex(Flex::Center).areas(area);
    let [r] = Layout::vertical([Constraint::Length(h.min(area.height))]).flex(Flex::Center).areas(r);
    r
}

/// A horizontal bar like "██████░░░░" for `ratio` (0..1).
pub fn bar(ratio: f64, width: usize) -> String {
    let filled = ((ratio.clamp(0.0, 1.0)) * width as f64).round() as usize;
    format!("{}{}", "█".repeat(filled), "░".repeat(width - filled))
}

pub fn bar_color(ratio_used: f64) -> Color {
    if ratio_used > 0.9 {
        BAD
    } else if ratio_used > 0.75 {
        WARN
    } else {
        OK
    }
}

pub const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

pub fn spinner(tick: usize) -> &'static str {
    SPINNER[tick % SPINNER.len()]
}
