//! Small visual effects: a sweeping broom while jobs run and a confetti burst after a clean.
//!
//! Everything is deterministic (pure functions of the animation tick), so the effects need no
//! extra thread, no random crate and render the same in headless snapshots.

use super::theme::{ACCENT, ACCENT2, OK, SOURCE, WARN};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

/// Frames of the sweeping broom (left = broom, right = dust). Cycled with the TUI tick.
pub const BROOM_FRAMES: [(&str, &str); 8] = [
    ("  \\|  ", "         "),
    ("  \\|/ ", "   .     "),
    (" \\|// ", "  . .    "),
    ("\\|/// ", " .  . .  "),
    ("\\|////", ".  .  .  "),
    ("\\|/// ", " .  . .  "),
    (" \\|// ", "  . .    "),
    ("  \\|/ ", "   .     "),
];

pub fn broom_frame(tick: usize) -> (&'static str, &'static str) {
    BROOM_FRAMES[tick % BROOM_FRAMES.len()]
}

/// How long the confetti burst lasts, in TUI ticks (about 1.8 seconds at 100 ms per tick).
pub const CONFETTI_TICKS: usize = 18;
const CONFETTI_COUNT: usize = 70;
const CONFETTI_CHARS: [&str; 6] = ["*", "+", "·", "•", "✦", "*"];
const CONFETTI_COLORS: [Color; 5] = [ACCENT, ACCENT2, OK, WARN, SOURCE];

/// Small integer mixer (Knuth multiplicative + xorshift). Stable across platforms.
fn hash(mut x: u32) -> u32 {
    x = x.wrapping_mul(2_654_435_761);
    x ^= x >> 15;
    x = x.wrapping_mul(2_246_822_519);
    x ^ (x >> 13)
}

/// Deterministic position of particle `i` at animation `age` (ticks since the burst started).
/// Returns None when the particle has already fallen below the area.
fn particle(i: usize, age: usize, area: Rect) -> Option<(u16, u16)> {
    if area.width == 0 || area.height == 0 {
        return None;
    }
    let w = area.width as u32;
    let h = area.height as u32;
    let seed = hash(i as u32 + 1);
    let start_y = seed % h.div_ceil(2).max(1);
    let speed = 1 + (seed >> 8) % 2;
    let y = start_y + age as u32 * speed;
    if y >= h {
        return None;
    }
    let drift = (seed % 3) as i32 - 1;
    let x = ((seed / 11) % w) as i32 + drift * age as i32;
    Some((x.rem_euclid(w as i32) as u16, y as u16))
}

/// Draw one frame of the confetti burst over `area`. Does nothing once the burst is over.
pub fn draw_confetti(buf: &mut Buffer, area: Rect, age: usize) {
    if age >= CONFETTI_TICKS {
        return;
    }
    for i in 0..CONFETTI_COUNT {
        let Some((px, py)) = particle(i, age, area) else { continue };
        let (x, y) = (area.x + px, area.y + py);
        if x >= area.x + area.width || y >= area.y + area.height {
            continue;
        }
        let ch = CONFETTI_CHARS[(hash(i as u32 + 7) as usize) % CONFETTI_CHARS.len()];
        let color = CONFETTI_COLORS[i % CONFETTI_COLORS.len()];
        if let Some(cell) = buf.cell_mut((x, y)) {
            cell.set_symbol(ch);
            cell.set_style(Style::new().fg(color));
        }
    }
}

/// Widget wrapper so the effect can be drawn with `Frame::render_widget` over an existing frame.
pub struct Confetti {
    pub age: usize,
}

impl Widget for Confetti {
    fn render(self, area: Rect, buf: &mut Buffer) {
        draw_confetti(buf, area, self.age);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(b: &Buffer) -> usize {
        (0..b.area.height).flat_map(|y| (0..b.area.width).map(move |x| (x, y))).filter(|&(x, y)| b[(x, y)].symbol() != " ").count()
    }

    #[test]
    fn broom_frames_cycle() {
        assert_eq!(broom_frame(0), BROOM_FRAMES[0]);
        assert_eq!(broom_frame(BROOM_FRAMES.len()), BROOM_FRAMES[0]);
        assert!(broom_frame(3).0.contains('|'));
        assert_eq!(broom_frame(2).0.chars().count(), 6);
    }

    #[test]
    fn confetti_is_deterministic_and_stops() {
        let area = Rect::new(0, 0, 60, 24);
        let mut buf = Buffer::empty(area);
        draw_confetti(&mut buf, area, 4);
        let first = painted(&buf);
        assert!(first > 10, "expected confetti cells, got {first}");
        // same age, same picture
        let mut buf2 = Buffer::empty(area);
        draw_confetti(&mut buf2, area, 4);
        assert_eq!(buf, buf2);
        // the burst falls and ends
        let mut later = Buffer::empty(area);
        draw_confetti(&mut later, area, CONFETTI_TICKS - 1);
        assert!(painted(&later) <= first);
        let mut done = Buffer::empty(area);
        draw_confetti(&mut done, area, CONFETTI_TICKS);
        assert_eq!(painted(&done), 0);
        // zero-size area is harmless
        let mut empty = Buffer::empty(Rect::new(0, 0, 0, 0));
        draw_confetti(&mut empty, Rect::new(0, 0, 0, 0), 0);
    }
}
