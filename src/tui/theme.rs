//! Colors, styles, logo and small rendering helpers shared by all tabs.

use crate::util::{self, Risk};
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Gauge, Padding, Widget};
use std::sync::atomic::{AtomicUsize, Ordering};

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

// ---------------------------------------------------------------- themes

/// One complete palette. The base constants above are the colors used by every widget; the
/// active theme maps them to its own palette at the end of each frame (`ThemePaint`).
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub key: &'static str,
    pub label: &'static str,
    pub accent: Color,
    pub accent2: Color,
    pub dim: Color,
    pub border: Color,
    pub ok: Color,
    pub warn: Color,
    pub bad: Color,
    pub text: Color,
    pub bright: Color,
    pub ink: Color,
    pub surface: Color,
    pub select: Color,
    pub source: Color,
    pub logo_low: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb(r, g, b)
}

pub const DEFAULT_THEME: &str = "slate";

/// The ten built-in looks. `slate` is the original calm palette.
pub const THEMES: [Theme; 10] = [
    Theme {
        key: "slate",
        label: "Slate",
        accent: ACCENT,
        accent2: ACCENT2,
        dim: DIM,
        border: BORDER,
        ok: OK,
        warn: WARN,
        bad: BAD,
        text: TEXT,
        bright: BRIGHT,
        ink: INK,
        surface: SURFACE,
        select: SELECT,
        source: SOURCE,
        logo_low: LOGO_LOW,
    },
    Theme {
        key: "midnight",
        label: "Midnight",
        accent: rgb(92, 140, 220),
        accent2: rgb(190, 200, 230),
        dim: rgb(96, 104, 128),
        border: rgb(40, 48, 72),
        ok: rgb(120, 190, 170),
        warn: rgb(220, 170, 110),
        bad: rgb(230, 110, 130),
        text: rgb(160, 172, 200),
        bright: rgb(215, 225, 245),
        ink: rgb(12, 14, 24),
        surface: rgb(20, 24, 40),
        select: rgb(36, 46, 76),
        source: rgb(150, 130, 205),
        logo_low: rgb(72, 96, 150),
    },
    Theme {
        key: "nord",
        label: "Nord",
        accent: rgb(136, 192, 208),
        accent2: rgb(235, 203, 139),
        dim: rgb(110, 122, 147),
        border: rgb(59, 66, 82),
        ok: rgb(163, 190, 140),
        warn: rgb(235, 203, 139),
        bad: rgb(191, 97, 106),
        text: rgb(216, 222, 233),
        bright: rgb(236, 239, 244),
        ink: rgb(46, 52, 64),
        surface: rgb(46, 52, 64),
        select: rgb(67, 76, 94),
        source: rgb(180, 142, 173),
        logo_low: rgb(94, 129, 172),
    },
    Theme {
        key: "gruvbox",
        label: "Gruvbox",
        accent: rgb(131, 165, 152),
        accent2: rgb(250, 189, 47),
        dim: rgb(146, 131, 116),
        border: rgb(80, 73, 69),
        ok: rgb(184, 187, 38),
        warn: rgb(250, 189, 47),
        bad: rgb(251, 73, 52),
        text: rgb(213, 196, 161),
        bright: rgb(251, 241, 199),
        ink: rgb(40, 40, 40),
        surface: rgb(60, 56, 54),
        select: rgb(80, 73, 69),
        source: rgb(211, 134, 155),
        logo_low: rgb(69, 133, 136),
    },
    Theme {
        key: "solarized",
        label: "Solarized",
        accent: rgb(38, 139, 210),
        accent2: rgb(181, 137, 0),
        dim: rgb(101, 123, 131),
        border: rgb(20, 70, 85),
        ok: rgb(133, 153, 0),
        warn: rgb(203, 75, 22),
        bad: rgb(220, 50, 47),
        text: rgb(147, 161, 161),
        bright: rgb(238, 232, 213),
        ink: rgb(0, 43, 54),
        surface: rgb(7, 54, 66),
        select: rgb(88, 110, 117),
        source: rgb(108, 113, 196),
        logo_low: rgb(42, 161, 152),
    },
    Theme {
        key: "dracula",
        label: "Dracula",
        accent: rgb(189, 147, 249),
        accent2: rgb(255, 184, 108),
        dim: rgb(98, 114, 164),
        border: rgb(68, 71, 90),
        ok: rgb(80, 250, 123),
        warn: rgb(241, 250, 140),
        bad: rgb(255, 85, 85),
        text: rgb(248, 248, 242),
        bright: rgb(255, 255, 255),
        ink: rgb(40, 42, 54),
        surface: rgb(40, 42, 54),
        select: rgb(68, 71, 90),
        source: rgb(255, 121, 198),
        logo_low: rgb(139, 233, 253),
    },
    Theme {
        key: "matrix",
        label: "Matrix",
        accent: rgb(57, 211, 83),
        accent2: rgb(165, 243, 160),
        dim: rgb(78, 122, 85),
        border: rgb(31, 74, 42),
        ok: rgb(57, 211, 83),
        warn: rgb(215, 227, 107),
        bad: rgb(255, 107, 107),
        text: rgb(181, 224, 189),
        bright: rgb(230, 255, 233),
        ink: rgb(5, 19, 10),
        surface: rgb(11, 36, 19),
        select: rgb(20, 61, 34),
        source: rgb(127, 227, 160),
        logo_low: rgb(46, 139, 87),
    },
    Theme {
        key: "amber",
        label: "Amber CRT",
        accent: rgb(255, 176, 0),
        accent2: rgb(255, 210, 127),
        dim: rgb(154, 107, 31),
        border: rgb(90, 62, 16),
        ok: rgb(200, 211, 107),
        warn: rgb(255, 210, 127),
        bad: rgb(255, 107, 90),
        text: rgb(232, 197, 138),
        bright: rgb(255, 241, 208),
        ink: rgb(26, 17, 0),
        surface: rgb(42, 28, 4),
        select: rgb(74, 52, 8),
        source: rgb(224, 160, 80),
        logo_low: rgb(192, 132, 0),
    },
    Theme {
        key: "sunset",
        label: "Sunset",
        accent: rgb(242, 140, 177),
        accent2: rgb(255, 211, 165),
        dim: rgb(158, 124, 142),
        border: rgb(90, 59, 76),
        ok: rgb(159, 216, 165),
        warn: rgb(255, 207, 138),
        bad: rgb(255, 107, 138),
        text: rgb(230, 201, 214),
        bright: rgb(255, 240, 246),
        ink: rgb(36, 18, 28),
        surface: rgb(51, 24, 38),
        select: rgb(82, 36, 59),
        source: rgb(201, 160, 255),
        logo_low: rgb(184, 92, 138),
    },
    Theme {
        key: "mono",
        label: "Mono",
        accent: rgb(230, 230, 230),
        accent2: rgb(189, 189, 189),
        dim: rgb(138, 138, 138),
        border: rgb(74, 74, 74),
        ok: rgb(208, 208, 208),
        warn: rgb(224, 224, 224),
        bad: rgb(255, 255, 255),
        text: rgb(207, 207, 207),
        bright: rgb(255, 255, 255),
        ink: rgb(10, 10, 10),
        surface: rgb(31, 31, 31),
        select: rgb(58, 58, 58),
        source: rgb(176, 176, 176),
        logo_low: rgb(154, 154, 154),
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// Index of a theme by key or label (case-insensitive).
pub fn theme_index(name: &str) -> Option<usize> {
    let n = name.trim();
    THEMES.iter().position(|t| t.key.eq_ignore_ascii_case(n) || t.label.eq_ignore_ascii_case(n))
}

pub fn is_theme(name: &str) -> bool {
    theme_index(name).is_some()
}

/// Activate a theme by key or label. Unknown names are ignored and return false.
pub fn set_theme(name: &str) -> bool {
    match theme_index(name) {
        Some(i) => {
            CURRENT.store(i, Ordering::Relaxed);
            true
        }
        None => false,
    }
}

pub fn active_index() -> usize {
    CURRENT.load(Ordering::Relaxed) % THEMES.len()
}

pub fn active() -> &'static Theme {
    &THEMES[active_index()]
}

/// Activate the next (delta > 0) or previous theme and return its key.
pub fn cycle_theme(delta: i32) -> &'static str {
    let n = THEMES.len() as i32;
    let i = (active_index() as i32 + delta).rem_euclid(n) as usize;
    CURRENT.store(i, Ordering::Relaxed);
    THEMES[i].key
}

/// Keys of all themes, in order, for CLI output.
pub fn theme_keys() -> Vec<&'static str> {
    THEMES.iter().map(|t| t.key).collect()
}

/// Map one base palette color to the active theme. Non-palette colors pass through.
pub fn remap(c: Color) -> Color {
    let t = active();
    if c == ACCENT {
        t.accent
    } else if c == ACCENT2 {
        t.accent2
    } else if c == DIM {
        t.dim
    } else if c == BORDER {
        t.border
    } else if c == OK {
        t.ok
    } else if c == WARN {
        t.warn
    } else if c == BAD {
        t.bad
    } else if c == TEXT {
        t.text
    } else if c == BRIGHT {
        t.bright
    } else if c == INK {
        t.ink
    } else if c == SURFACE {
        t.surface
    } else if c == SELECT {
        t.select
    } else if c == SOURCE {
        t.source
    } else if c == LOGO_LOW {
        t.logo_low
    } else {
        c
    }
}

/// Rendered last in every frame: walks the buffer and swaps base palette colors for the
/// active theme. Widgets keep using the constants, so every tab follows the theme.
pub struct ThemePaint;

impl Widget for ThemePaint {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if active_index() == 0 {
            return;
        }
        for y in area.y..area.y + area.height {
            for x in area.x..area.x + area.width {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    let st = cell.style();
                    if st.fg.is_none() && st.bg.is_none() {
                        continue;
                    }
                    let mut next = st;
                    if let Some(fg) = st.fg {
                        next.fg = Some(remap(fg));
                    }
                    if let Some(bg) = st.bg {
                        next.bg = Some(remap(bg));
                    }
                    cell.set_style(next);
                }
            }
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_themes_with_unique_keys_and_readable_palette() {
        assert_eq!(THEMES.len(), 10);
        let mut keys: Vec<&str> = THEMES.iter().map(|t| t.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 10, "theme keys must be unique");
        for t in THEMES {
            assert!(!t.key.is_empty() && !t.label.is_empty());
            assert_ne!(t.text, t.surface, "text and surface must differ in {}", t.key);
            assert_ne!(t.accent, t.ink, "accent and ink must differ in {}", t.key);
        }
        assert!(theme_index("Nord").is_some());
        assert!(theme_index("nope").is_none());
    }

    #[test]
    fn cycling_wraps_and_remap_maps_the_base_palette() {
        assert!(set_theme(DEFAULT_THEME));
        assert_eq!(active_index(), 0);
        assert_eq!(cycle_theme(1), "midnight");
        assert_eq!(remap(ACCENT), THEMES[1].accent);
        assert_eq!(remap(DIM), THEMES[1].dim);
        assert_eq!(remap(Color::Rgb(1, 2, 3)), Color::Rgb(1, 2, 3));
        assert_eq!(cycle_theme(-1), "slate");
        assert_eq!(cycle_theme(-1), "mono");
        assert_eq!(cycle_theme(1), "slate");
        assert!(!set_theme("does-not-exist"));
        assert!(set_theme(DEFAULT_THEME));
        // slate maps every base color to itself
        for c in [ACCENT, ACCENT2, DIM, BORDER, OK, WARN, BAD, TEXT, BRIGHT, INK, SURFACE, SELECT, SOURCE, LOGO_LOW] {
            assert_eq!(remap(c), c);
        }
    }

    #[test]
    fn theme_paint_rewrites_cells_and_leaves_other_colors() {
        assert!(set_theme("nord"));
        let area = Rect::new(0, 0, 3, 1);
        let mut buf = Buffer::empty(area);
        buf[(0, 0)].set_symbol("a");
        buf[(0, 0)].set_style(Style::new().fg(ACCENT));
        buf[(1, 0)].set_symbol("b");
        buf[(1, 0)].set_style(Style::new().fg(Color::Rgb(1, 2, 3)));
        ThemePaint.render(area, &mut buf);
        assert_eq!(buf[(0, 0)].style().fg, Some(THEMES[2].accent));
        assert_eq!(buf[(1, 0)].style().fg, Some(Color::Rgb(1, 2, 3)));
        assert!(matches!(buf[(2, 0)].style().fg, None | Some(Color::Reset)));
        assert!(set_theme(DEFAULT_THEME));
    }
}
