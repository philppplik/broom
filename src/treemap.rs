//! Terminal disk treemap: squarified layout and plain-text block renderer.
//!
//! Read-only: the treemap only shows where space goes. Selecting a tile in the TUI uses the
//! same quarantine path as the disk tree.

use crate::tree::Entry;
use crate::util;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub idx: usize,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

struct FRect {
    idx: usize,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// Worst aspect ratio of a candidate row (classic squarified heuristic).
fn worst(row: &[(usize, f64)], row_sum: f64, side: f64, scale: f64) -> f64 {
    if row_sum <= 0.0 {
        return f64::INFINITY;
    }
    let thickness = row_sum * scale / side;
    if thickness <= 0.0 || !thickness.is_finite() {
        return f64::INFINITY;
    }
    row.iter()
        .map(|(_, weight)| {
            let len = weight / row_sum * side;
            if len <= 0.0 {
                f64::INFINITY
            } else {
                (thickness / len).max(len / thickness)
            }
        })
        .fold(0.0, f64::max)
}

/// Squarified layout in floating-point cell coordinates. `items` must be sorted by weight
/// descending. The produced rectangles tile the whole `width x height` area.
fn squarify(items: &[(usize, f64)], width: f64, height: f64, out: &mut Vec<FRect>) {
    let mut x = 0.0;
    let mut y = 0.0;
    let mut w = width;
    let mut h = height;
    let mut rem = items;
    let mut total: f64 = items.iter().map(|i| i.1).sum();
    while !rem.is_empty() && w > 0.0 && h > 0.0 && total > 0.0 {
        let area = w * h;
        let scale = area / total;
        let side = w.min(h);
        let mut row_len = 0usize;
        let mut row_sum = 0.0;
        let mut best = f64::INFINITY;
        while row_len < rem.len() {
            let cand_sum = row_sum + rem[row_len].1;
            let mut trial: Vec<(usize, f64)> = rem[..row_len].to_vec();
            trial.push(rem[row_len]);
            let ratio = worst(&trial, cand_sum, side, scale);
            if row_len == 0 || ratio <= best {
                best = ratio;
                row_sum = cand_sum;
                row_len += 1;
            } else {
                break;
            }
        }
        if row_len == 0 {
            break;
        }
        let row = &rem[..row_len];
        let row_area = row_sum * scale;
        if w <= h {
            // Tall rectangle: fill a horizontal strip across the short side (the width).
            let t = row_area / w;
            let mut cx = x;
            for (idx, weight) in row {
                let iw = w * (weight / row_sum);
                out.push(FRect { idx: *idx, x: cx, y, w: iw, h: t });
                cx += iw;
            }
            y += t;
            h -= t;
        } else {
            // Wide rectangle: fill a vertical strip along the short side (the height).
            let t = row_area / h;
            let mut cy = y;
            for (idx, weight) in row {
                let ih = h * (weight / row_sum);
                out.push(FRect { idx: *idx, x, y: cy, w: t, h: ih });
                cy += ih;
            }
            x += t;
            w -= t;
        }
        total -= row_sum;
        rem = &rem[row_len..];
    }
}

/// Indices sorted by size descending (stable for equal sizes).
pub fn pick_order(entries: &[Entry]) -> Vec<usize> {
    let mut order: Vec<usize> = entries.iter().enumerate().filter(|(_, e)| e.bytes > 0).map(|(i, _)| i).collect();
    order.sort_by(|&a, &b| entries[b].bytes.cmp(&entries[a].bytes).then(a.cmp(&b)));
    order
}

/// Squarified treemap layout: tiles are proportional to `entry.bytes`, biggest first, and
/// always inside `width x height`. Entries with no size or no cell are skipped.
pub fn layout(entries: &[Entry], width: u16, height: u16) -> Vec<Tile> {
    if width == 0 || height == 0 || entries.is_empty() {
        return Vec::new();
    }
    let w = width as usize;
    let h = height as usize;
    let order = pick_order(entries);
    if order.is_empty() {
        return Vec::new();
    }
    let items: Vec<(usize, f64)> = order.iter().map(|&i| (i, entries[i].bytes as f64)).collect();
    let mut rects = Vec::new();
    squarify(&items, width as f64, height as f64, &mut rects);
    if rects.is_empty() {
        return Vec::new();
    }
    // Assign every terminal cell to the rectangle that contains its centre. The float rectangles
    // tile the area, so the owned cells of one rectangle form a rectangle too.
    let mut owner = vec![usize::MAX; w * h];
    for cy in 0..h {
        let py = cy as f64 + 0.5;
        for cx in 0..w {
            let px = cx as f64 + 0.5;
            if let Some(pos) = rects.iter().position(|r| px >= r.x && px < r.x + r.w && py >= r.y && py < r.y + r.h) {
                owner[cy * w + cx] = pos;
            }
        }
    }
    let mut bounds: Vec<Option<(usize, usize, usize, usize)>> = vec![None; rects.len()];
    for cy in 0..h {
        for cx in 0..w {
            let pos = owner[cy * w + cx];
            if pos == usize::MAX {
                continue;
            }
            bounds[pos] = Some(match bounds[pos] {
                None => (cx, cy, cx, cy),
                Some((x0, y0, x1, y1)) => (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy)),
            });
        }
    }
    let mut tiles: Vec<Tile> = bounds
        .into_iter()
        .enumerate()
        .filter_map(|(pos, b)| {
            let (x0, y0, x1, y1) = b?;
            Some(Tile { idx: rects[pos].idx, x: x0 as u16, y: y0 as u16, w: (x1 - x0 + 1) as u16, h: (y1 - y0 + 1) as u16 })
        })
        .collect();
    tiles.sort_by_key(|t| t.idx);
    tiles
}

/// Tile index under a terminal cell, for mouse clicks.
pub fn cell_at(entries: &[Entry], width: u16, height: u16, col: u16, row: u16) -> Option<usize> {
    if col >= width || row >= height {
        return None;
    }
    layout(entries, width, height).into_iter().find(|t| col >= t.x && col < t.x + t.w && row >= t.y && row < t.y + t.h).map(|t| t.idx)
}

const SHADES: [char; 5] = ['█', '▓', '▒', '░', '·'];

fn label_for(name: &str, bytes: u64, max: usize) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    let full = format!(" {} {} ", clean, util::fmt_size(bytes));
    if full.chars().count() <= max {
        full
    } else if max >= 2 {
        let mut s: String = full.chars().take(max.saturating_sub(1)).collect();
        s.push('…');
        s
    } else {
        full.chars().take(max).collect()
    }
}

/// Plain-text treemap: exactly `height` lines, each `width` characters wide, with shading per
/// tile and labels on the largest tiles that have room for them.
pub fn render(entries: &[Entry], width: u16, height: u16) -> Vec<String> {
    let w = width as usize;
    let h = height as usize;
    if h == 0 {
        return Vec::new();
    }
    if w == 0 {
        return vec![String::new(); h];
    }
    let mut grid: Vec<Vec<char>> = vec![vec![' '; w]; h];
    let tiles = layout(entries, width, height);
    let mut by_area: Vec<&Tile> = tiles.iter().collect();
    by_area.sort_by(|a, b| (b.w as u32 * b.h as u32).cmp(&(a.w as u32 * a.h as u32)).then(a.idx.cmp(&b.idx)));
    for (rank, t) in by_area.iter().enumerate() {
        let shade = SHADES[rank % SHADES.len()];
        for yy in t.y..t.y.saturating_add(t.h).min(height) {
            for xx in t.x..t.x.saturating_add(t.w).min(width) {
                grid[yy as usize][xx as usize] = shade;
            }
        }
    }
    for t in &by_area {
        let Some(entry) = entries.get(t.idx) else { continue };
        let tw = t.w as usize;
        let th = t.h as usize;
        if tw < 5 || th < 1 || t.y as usize >= h {
            continue;
        }
        let label = label_for(&entry.name, entry.bytes, tw);
        let y = t.y as usize;
        let x0 = t.x as usize;
        for (i, ch) in label.chars().enumerate() {
            if x0 + i >= w {
                break;
            }
            grid[y][x0 + i] = ch;
        }
    }
    grid.into_iter().map(|row| row.into_iter().collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn entries(sizes: &[u64]) -> Vec<Entry> {
        sizes
            .iter()
            .enumerate()
            .map(|(i, &bytes)| Entry {
                path: PathBuf::from(format!("/tmp/item{i}")),
                name: format!("item{i}"),
                is_dir: bytes >= 100,
                bytes,
                files: 1,
            })
            .collect()
    }

    #[test]
    fn layout_keeps_tiles_inside_and_never_overlaps() {
        let e = entries(&[5000, 3000, 1500, 600, 200, 100, 50]);
        for (w, h) in [(60u16, 20u16), (20, 10), (7, 3), (1, 1), (80, 4), (4, 40)] {
            let tiles = layout(&e, w, h);
            assert!(!tiles.is_empty(), "expected tiles for {w}x{h}");
            let mut cells = vec![0u32; w as usize * h as usize];
            let mut total_area = 0u32;
            for t in &tiles {
                assert!(t.w >= 1 && t.h >= 1, "zero-sized tile: {t:?}");
                assert!(t.x as u32 + t.w as u32 <= w as u32, "x out of bounds: {t:?} in {w}x{h}");
                assert!(t.y as u32 + t.h as u32 <= h as u32, "y out of bounds: {t:?} in {w}x{h}");
                total_area += t.w as u32 * t.h as u32;
                for y in t.y..t.y + t.h {
                    for x in t.x..t.x + t.w {
                        cells[y as usize * w as usize + x as usize] += 1;
                    }
                }
            }
            assert!(cells.iter().all(|&c| c <= 1), "tiles overlap in {w}x{h}");
            assert!(total_area <= w as u32 * h as u32);
            assert_eq!(layout(&e, w, h), tiles, "layout must be deterministic");
        }
    }

    #[test]
    fn biggest_entry_gets_the_largest_tile() {
        let e = entries(&[10_000, 4_000, 1_000, 200]);
        let tiles = layout(&e, 80, 24);
        let area = |idx: usize| tiles.iter().find(|t| t.idx == idx).map(|t| t.w as u32 * t.h as u32).unwrap_or(0);
        assert!(area(0) >= area(1));
        assert!(area(1) >= area(2));
        assert!(area(2) >= area(3));
        assert!(area(0) > area(3));
        assert_eq!(pick_order(&e), vec![0, 1, 2, 3]);
    }

    #[test]
    fn empty_and_degenerate_inputs_are_safe() {
        assert!(layout(&[], 10, 10).is_empty());
        assert!(layout(&entries(&[0, 0]), 10, 10).is_empty());
        assert!(layout(&entries(&[100]), 0, 10).is_empty());
        assert!(layout(&entries(&[100]), 10, 0).is_empty());
        let one = layout(&entries(&[100]), 1, 1);
        assert_eq!(one, vec![Tile { idx: 0, x: 0, y: 0, w: 1, h: 1 }]);
        // Many tiny entries in a tiny grid: some are skipped, none panic.
        let many = entries(&[1; 50]);
        let tiles = layout(&many, 5, 5);
        assert!(!tiles.is_empty());
        assert!(tiles.iter().all(|t| t.w >= 1 && t.h >= 1 && t.x + t.w <= 5 && t.y + t.h <= 5));
    }

    #[test]
    fn render_has_exact_dimensions_and_labels() {
        let e = entries(&[50_000, 20_000, 8_000, 2_000]);
        let lines = render(&e, 60, 20);
        assert_eq!(lines.len(), 20);
        for l in &lines {
            assert_eq!(l.chars().count(), 60, "line width wrong: {l:?}");
        }
        let joined = lines.join("\n");
        assert!(joined.contains("item0"), "largest name should be labelled:\n{joined}");
        assert!(joined.contains("item1"));
        assert!(joined.chars().any(|c| SHADES.contains(&c)), "tiles must be shaded");

        let blank = render(&[], 30, 5);
        assert_eq!(blank.len(), 5);
        assert!(blank.iter().all(|l| l.chars().count() == 30 && l.trim().is_empty()));

        assert!(render(&e, 0, 4).iter().all(|l| l.is_empty()));
        assert_eq!(render(&e, 0, 4).len(), 4);
        assert!(render(&e, 10, 0).is_empty());
        assert_eq!(render(&e, 60, 20), lines, "render must be deterministic");
    }

    #[test]
    fn cell_at_maps_cells_to_entries() {
        let e = entries(&[10_000, 3_000, 1_000]);
        let tiles = layout(&e, 20, 10);
        let big = tiles.iter().find(|t| t.idx == 0).unwrap();
        let cx = big.x + big.w / 2;
        let cy = big.y + big.h / 2;
        assert_eq!(cell_at(&e, 20, 10, cx, cy), Some(0));
        for t in &tiles {
            assert_eq!(cell_at(&e, 20, 10, t.x, t.y), Some(t.idx));
        }
        assert_eq!(cell_at(&e, 20, 10, 20, 0), None);
        assert_eq!(cell_at(&e, 20, 10, 0, 10), None);
    }
}
