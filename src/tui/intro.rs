//! Boot intro: a 3-second terminal bootscreen shown when the TUI starts.
//!
//! Timeline (40 frames of 75 ms = 3.0 s), all deterministic pure functions of the frame number:
//! 1. An ASCII broom sweeps in from the left and kicks up dust.
//! 2. The Broom ASCII logo types in, with the tagline and a boot progress line.
//! 3. ASCII grain covers the screen.
//! 4. Everything fades away, then the real TUI appears.
//!
//! Any key or click skips the intro; `--no-intro` and `settings.intro = false` skip it too.

use super::theme::*;
use crate::util;
use crossterm::event::{self, Event, KeyEventKind, MouseEventKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;
use std::time::{Duration, Instant};

/// Length of one intro frame in milliseconds.
pub const FRAME_MS: u64 = 75;
/// Total number of frames: 40 * 75 ms = 3.0 s.
pub const FRAMES: usize = 40;

/// Last frame of the broom sweep (it flies off after this).
const SWEEP_END: usize = 10;
/// First frame of the logo type-in and the boot progress line.
const LOGO_IN: usize = 9;
/// First frame where the logo is fully revealed.
const LOGO_FULL: usize = 18;
/// First frame of the grain.
const GRAIN_IN: usize = 18;
/// Frame where the grain reaches its maximum density.
const GRAIN_FULL: usize = 26;
/// First frame of the fade-out; everything is gone on `FRAMES - 1`.
const FADE: usize = 30;

const BROOM_ART: [&str; 11] = [
    r"          ||       ",
    r"          ||       ",
    r"          ||       ",
    r"          ||       ",
    r"          ||       ",
    r"          ||       ",
    r"         /||\      ",
    r"        //||\\     ",
    r"       // || \\    ",
    r"      /// || \\\   ",
    r"     //// || \\\\  ",
];
const BROOM_W: i32 = 19;
const BROOM_H: i32 = 11;
const TAGLINE: &str = "Clean · Free up · Applications · Tweak · Diagnose · Tools";
const DUST_CHARS: [&str; 8] = [".", "'", "`", ",", "*", ":", ";", "~"];
const GRAIN_CHARS: [&str; 16] = [".", ",", "'", "`", ":", ";", "~", "*", "+", "^", "\"", "/", "\\", "-", "_", "="];
const GRAIN_COLORS: [Color; 6] = [DIM, DIM, BORDER, LOGO_LOW, TEXT, ACCENT2];
/// Maximum share of screen cells that show grain, in percent.
const GRAIN_MAX: usize = 42;

/// Small integer mixer (same as the confetti hash). Stable across platforms.
fn hash(mut x: u32) -> u32 {
    x = x.wrapping_mul(2_654_435_761);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^ (x >> 13)
}

fn cell_hash(x: u16, y: u16, layer: u32) -> u32 {
    hash((x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663) ^ layer.wrapping_mul(83_492_791))
}

/// Put one symbol into `buf` when the position is inside `area`.
fn put(buf: &mut Buffer, area: Rect, x: i32, y: i32, sym: &str, style: Style) {
    if x < area.x as i32 || y < area.y as i32 || x >= (area.x as i32 + area.width as i32) || y >= (area.y as i32 + area.height as i32) {
        return;
    }
    if let Some(c) = buf.cell_mut((x as u16, y as u16)) {
        c.set_symbol(sym);
        c.set_style(style);
    }
}

fn broom_centered(area: Rect) -> (i32, i32) {
    (area.x as i32 + (area.width as i32 - BROOM_W) / 2, area.y as i32 + (area.height as i32 - BROOM_H) / 2)
}

/// Broom position and shade for `frame`: `None` when the broom is off screen or already gone.
/// Shade 0 is bright, 3 is faint.
fn broom_at(frame: usize, area: Rect) -> Option<(i32, i32, usize)> {
    let (cx, cy) = broom_centered(area);
    if frame <= 7 {
        let t = frame as f64 / 7.0;
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        let start = area.x as i32 - BROOM_W * 2 / 3;
        let x = start + ((cx - start) as f64 * ease) as i32;
        let y = cy + if frame % 2 == 0 { 0 } else { -1 };
        Some((x, y, 0))
    } else if frame <= SWEEP_END {
        let dx = [4, -3, 2][frame - 8];
        Some((cx + dx, cy, 0))
    } else {
        // fly up and to the right, fading out over four frames
        let k = (frame - SWEEP_END) as i32;
        if k >= 4 {
            None
        } else {
            Some((cx + k * 6, cy - k * 2, k as usize))
        }
    }
}

fn draw_broom(buf: &mut Buffer, area: Rect, frame: usize) {
    let Some((bx, by, shade)) = broom_at(frame, area) else { return };
    let handle = [BRIGHT, ACCENT, LOGO_LOW][shade.min(2)];
    let bristle = [ACCENT2, ACCENT2, DIM][shade.min(2)];
    for (row, line) in BROOM_ART.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' {
                continue;
            }
            let color = if ch == '|' { handle } else { bristle };
            let style = Style::new().fg(color).add_modifier(if shade == 0 { Modifier::BOLD } else { Modifier::empty() });
            put(buf, area, bx + col as i32, by + row as i32, ch.encode_utf8(&mut [0u8; 4]), style);
        }
    }
}

/// Dust kicked up around the broom bristles while it sweeps.
fn draw_dust(buf: &mut Buffer, area: Rect, frame: usize) {
    if frame > SWEEP_END + 2 {
        return;
    }
    let Some((bx, by, _)) = broom_at(frame, area) else { return };
    let ox = bx + BROOM_W / 2;
    let oy = by + BROOM_H - 2;
    for i in 0..34u32 {
        let spare = hash(i + 17);
        let age = ((frame + (spare % 6) as usize) % 7) as i32;
        let dx = -1 - (spare % 8) as i32 - age;
        let dy = (spare / 8 % 5) as i32 - 2 - age / 2;
        let ch = DUST_CHARS[(hash(i + 3) as usize) % DUST_CHARS.len()];
        let color = if age < 3 { ACCENT2 } else { DIM };
        put(buf, area, ox + dx, oy + dy, ch, Style::new().fg(color));
    }
}

/// Grain density in percent of screen cells for `frame`.
fn grain_density(frame: usize) -> usize {
    if frame < GRAIN_IN {
        return 0;
    }
    if frame < GRAIN_FULL {
        return (frame - GRAIN_IN + 1) * GRAIN_MAX / (GRAIN_FULL - GRAIN_IN);
    }
    if frame <= FADE {
        return GRAIN_MAX;
    }
    let p = (frame - FADE) as f64 / (FRAMES - 1 - FADE) as f64;
    (GRAIN_MAX as f64 * (1.0 - p)).round() as usize
}

/// ASCII grain over the whole screen. Each cell changes every frame, so it looks like noise.
fn draw_grain(buf: &mut Buffer, area: Rect, frame: usize) {
    let density = grain_density(frame);
    if density == 0 {
        return;
    }
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            let h = cell_hash(x, y, frame as u32);
            if (h % 100) as usize >= density {
                continue;
            }
            let ch = GRAIN_CHARS[(hash(x as u32 ^ (y as u32) << 8 ^ h) as usize) % GRAIN_CHARS.len()];
            let color = GRAIN_COLORS[(hash(h) as usize) % GRAIN_COLORS.len()];
            put(buf, area, x as i32, y as i32, ch, Style::new().fg(color));
        }
    }
}

/// True when a fading cell is already erased by the dither pattern.
fn faded_out(x: i32, y: i32, fade: f64) -> bool {
    if fade <= 0.0 {
        return false;
    }
    let layer = fade.to_bits() as u32;
    let h = cell_hash(x.rem_euclid(u16::MAX as i32) as u16, y.rem_euclid(u16::MAX as i32) as u16, layer);
    (h % 100) as f64 / 100.0 < fade
}

fn logo_x(area: Rect, width: usize) -> i32 {
    area.x as i32 + (area.width as i32 - width as i32).max(0) / 2
}

fn draw_logo(buf: &mut Buffer, area: Rect, frame: usize, fade: f64) {
    if frame < LOGO_IN {
        return;
    }
    let cols = super::theme::LOGO.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let reveal = if frame >= LOGO_FULL { cols } else { (frame - LOGO_IN + 1) * cols / (LOGO_FULL - LOGO_IN + 1) };
    let top_off = (area.height as i32 - 9).max(0) / 2;
    let top = area.y as i32 + top_off;
    let lx = logo_x(area, cols);
    let dim = (fade * 4.0).floor() as usize;
    let high = [ACCENT, LOGO_LOW, DIM, BORDER][dim.min(3)];
    let lower = [LOGO_LOW, DIM, DIM, BORDER][dim.min(3)];
    for (row, line) in super::theme::LOGO.iter().enumerate() {
        let color = if row < 3 { high } else { lower };
        for (col, ch) in line.chars().enumerate() {
            if ch == ' ' || col >= reveal {
                continue;
            }
            let (x, y) = (lx + col as i32, top + row as i32);
            if faded_out(x, y, fade) {
                continue;
            }
            put(buf, area, x, y, ch.encode_utf8(&mut [0u8; 4]), Style::new().fg(color).add_modifier(Modifier::BOLD));
        }
    }
    // tagline under the logo, types in a bit later than the logo
    let tag: Vec<char> = TAGLINE.chars().collect();
    let tag_in = LOGO_FULL - 4;
    if frame >= tag_in && area.width as usize >= tag.len() {
        let tag_reveal = if frame >= LOGO_FULL { tag.len() } else { (frame - tag_in + 1) * tag.len() / (LOGO_FULL - tag_in + 1) };
        let tx = logo_x(area, tag.len());
        let color = [ACCENT2, ACCENT2, DIM, DIM][dim.min(3)];
        for (i, ch) in tag.iter().enumerate() {
            if i >= tag_reveal {
                break;
            }
            let (x, y) = (tx + i as i32, top + 6);
            if faded_out(x, y, fade) {
                continue;
            }
            put(buf, area, x, y, ch.encode_utf8(&mut [0u8; 4]), Style::new().fg(color).add_modifier(Modifier::BOLD));
        }
    }
    // boot line: version, progress bar and percent
    if frame >= LOGO_IN && area.height >= 11 {
        let pct = (frame * 100 / (FRAMES - 1)).min(100);
        let bar = bar(pct as f64 / 100.0, 20);
        let segs: [(String, Color); 5] = [
            ("Broom v".to_string(), ACCENT2),
            (util::VERSION.to_string(), BRIGHT),
            ("   ".to_string(), DIM),
            (bar, [ACCENT, DIM, BORDER, BORDER][dim.min(3)]),
            (format!("  {pct:>3}%"), DIM),
        ];
        let total: usize = segs.iter().map(|(s, _)| s.chars().count()).sum();
        if area.width as usize >= total {
            let mut x = logo_x(area, total);
            let y = top + 8;
            for (text, color) in &segs {
                for ch in text.chars() {
                    if !faded_out(x, y, fade) {
                        put(buf, area, x, y, ch.encode_utf8(&mut [0u8; 4]), Style::new().fg(*color));
                    }
                    x += 1;
                }
            }
        }
    }
}

/// Draw one intro frame into `buf` (the full terminal area).
pub fn draw(buf: &mut Buffer, area: Rect, frame: usize) {
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            if let Some(c) = buf.cell_mut((x, y)) {
                c.reset();
            }
        }
    }
    if area.width < 8 || area.height < 4 {
        return;
    }
    let frame = frame % FRAMES;
    let fade = if frame >= FADE { (frame - FADE) as f64 / (FRAMES - 1 - FADE).max(1) as f64 } else { 0.0 };
    draw_grain(buf, area, frame);
    draw_dust(buf, area, frame);
    draw_broom(buf, area, frame);
    draw_logo(buf, area, frame, fade);
}

/// Widget wrapper so a frame can be drawn with `Frame::render_widget`.
pub struct IntroFrame {
    pub frame: usize,
}

impl Widget for IntroFrame {
    fn render(self, area: Rect, buf: &mut Buffer) {
        draw(buf, area, self.frame);
    }
}

/// Play the intro on `terminal`. A key press or mouse click skips it; returns after 3 s at most.
///
/// Windows PowerShell and Windows Terminal leave key-release and focus events in the console
/// input queue when Broom starts. Those must not skip the intro, so queued events are drained
/// before the first frame and only a real key press or click counts as a skip.
pub fn play(terminal: &mut ratatui::DefaultTerminal) -> std::io::Result<()> {
    while event::poll(Duration::ZERO)? {
        let _ = event::read()?;
    }
    let start = Instant::now();
    let mut frame = 0usize;
    while frame < FRAMES {
        terminal.draw(|f| {
            f.render_widget(IntroFrame { frame }, f.area());
            f.render_widget(super::theme::ThemePaint, f.area());
        })?;
        let next_ms = ((frame + 1) as u64) * FRAME_MS;
        let elapsed = start.elapsed().as_millis() as u64;
        let wait = Duration::from_millis(next_ms.saturating_sub(elapsed).min(FRAME_MS));
        if event::poll(wait)? {
            match event::read()? {
                Event::Key(k) if k.kind == KeyEventKind::Press => break,
                Event::Mouse(m) if matches!(m.kind, MouseEventKind::Down(_)) => break,
                _ => {}
            }
        }
        frame = (start.elapsed().as_millis() as usize) / FRAME_MS as usize;
    }
    Ok(())
}

/// Render one intro frame off-screen (for tests, docs and `broom snapshot --intro-frame`).
pub fn snapshot(width: u16, height: u16, frame: usize) -> Buffer {
    use ratatui::backend::TestBackend;
    let mut term = ratatui::Terminal::new(TestBackend::new(width, height)).expect("test backend");
    let _ = term.draw(|f| {
        f.render_widget(IntroFrame { frame }, f.area());
        f.render_widget(super::theme::ThemePaint, f.area());
    });
    term.backend().buffer().clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(b: &Buffer) -> usize {
        (0..b.area.height).flat_map(|y| (0..b.area.width).map(move |x| (x, y))).filter(|&(x, y)| b[(x, y)].symbol() != " ").count()
    }

    fn text(b: &Buffer) -> String {
        (0..b.area.height)
            .map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn intro_lasts_three_seconds() {
        assert_eq!(FRAME_MS * FRAMES as u64, 3000);
    }

    #[test]
    fn phases_render_in_order() {
        // sweep: broom and dust only, no logo yet
        let sweep = text(&snapshot(100, 30, 6));
        assert!(sweep.contains("||"), "broom handle missing at frame 6");
        assert!(sweep.contains("/||\\"), "broom bristles missing at frame 6");
        assert!(!sweep.contains("Broom v"), "boot line too early at frame 6");
        // logo and boot line typed in
        let mid = text(&snapshot(100, 30, 24));
        assert!(mid.contains("/ __ )"), "logo missing at frame 24");
        assert!(mid.contains("Broom v"), "boot line missing at frame 24");
        assert!(mid.contains('%'), "progress percent missing at frame 24");
        // fade-out: grain is gone, then the screen is empty on the last frame
        let late = painted(&snapshot(100, 30, FRAMES - 1));
        assert_eq!(late, 0, "last intro frame must be blank so the TUI can appear");
    }

    #[test]
    fn grain_is_dense_at_the_peak_and_deterministic() {
        let a = snapshot(100, 30, 28);
        let b = snapshot(100, 30, 28);
        assert_eq!(a, b, "same frame must render the same");
        let cells = 100 * 30;
        assert!(painted(&a) > cells * 3 / 10, "expected lots of grain at the peak, got {}", painted(&a));
        assert!(painted(&snapshot(100, 30, 12)) < cells / 5, "grain must not be dense before the grain phase");
        assert!(painted(&snapshot(100, 30, 36)) < painted(&a), "fade must reduce what is on screen");
    }

    #[test]
    fn tiny_areas_and_late_frames_are_harmless() {
        let mut buf = Buffer::empty(Rect::new(0, 0, 4, 2));
        draw(&mut buf, Rect::new(0, 0, 4, 2), 22);
        assert_eq!(painted(&buf), 0);
        // frames past the end wrap around without panic
        let _ = snapshot(80, 24, FRAMES + 3);
        let _ = snapshot(60, 16, 0);
    }
}
