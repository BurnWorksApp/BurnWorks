//! True Nest: parts packed tightly into a rectangle, fitting into each other's gaps (not just their boxes).
//! Each part is drawn onto a fine grid, turned through the allowed angles, and placed at the lowest, then
//! leftmost, spot where it touches nothing. Several orders are tried within the time allowed; the best is kept.

use burnworks_core::checker::Pt;
use std::time::{Duration, Instant};

/// One part: its closed outlines (filled, even-odd) and any open lines, in bed millimetres.
#[derive(Clone, Debug, Default)]
pub struct Part { pub rings: Vec<Vec<Pt>>, pub lines: Vec<Vec<Pt>> }

#[derive(Clone, Debug)]
pub struct Settings {
    /// Gap between parts, and between parts and the container edge (mm).
    pub padding: f64,
    pub edge: f64,
    /// Angles each part may be turned to (degrees). Just [0.0] keeps parts as they are.
    pub angles: Vec<f64>,
    /// How long to keep looking for a better packing.
    pub time: Duration,
    /// Extra copies of the container (pages) for parts that do not fit.
    pub pages: bool,
    /// Keep-out zones on the first sheet (a knot, a clamp, an old cut-out), where they are now: nothing is placed
    /// over them, or within the padding of them.
    pub blocked: Vec<Part>,
}

/// Where a part went: page number (0 = the container itself) and the move to apply [a, b, c, d, e, f].
pub type Placed = Option<(usize, [f64; 6])>;

struct Mask { w: usize, h: usize, rows: Vec<Vec<u64>>, off: Pt }

fn words(w: usize) -> usize { w.div_ceil(64) }

/// The part turned by `ang` about `c`, drawn on a grid of `res` mm cells, grown by `grow` cells all round.
fn mask(p: &Part, c: Pt, ang: f64, res: f64, grow: usize) -> Option<Mask> {
    let (s, co) = ang.to_radians().sin_cos();
    let rot = |q: &Pt| (c.0 + (q.0 - c.0) * co - (q.1 - c.1) * s, c.1 + (q.0 - c.0) * s + (q.1 - c.1) * co);
    let rings: Vec<Vec<Pt>> = p.rings.iter().map(|r| r.iter().map(rot).collect()).collect();
    let lines: Vec<Vec<Pt>> = p.lines.iter().map(|r| r.iter().map(rot).collect()).collect();
    let b = rings.iter().chain(&lines).flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]);
    if b[0] > b[2] { return None; }
    let g = grow as f64 * res;
    let (x0, y0) = (b[0] - g, b[1] - g);
    let (w, h) = (((b[2] - b[0] + 2.0 * g) / res).ceil() as usize + 1, ((b[3] - b[1] + 2.0 * g) / res).ceil() as usize + 1);
    if w * h > 4_000_000 { return None; }
    let mut cells = vec![false; w * h];
    for y in 0..h {
        let yy = y0 + (y as f64 + 0.5) * res;
        let mut xs: Vec<f64> = vec![];
        for r in &rings { for k in 0..r.len() { let (a, e) = (r[k], r[(k + 1) % r.len()]); if (a.1 > yy) != (e.1 > yy) { xs.push(a.0 + (yy - a.1) / (e.1 - a.1) * (e.0 - a.0)); } } }
        xs.sort_by(f64::total_cmp);
        for pr in xs.chunks_exact(2) { let (a, e) = (((pr[0] - x0) / res).floor().max(0.0) as usize, (((pr[1] - x0) / res).ceil() as usize).min(w - 1)); for x in a..=e { cells[y * w + x] = true; } }
    }
    // Outlines and open lines themselves, so thin parts and edges are always covered.
    for r in rings.iter().map(|r| (r, true)).chain(lines.iter().map(|l| (l, false))) {
        let (pts, closed) = r;
        let n = pts.len();
        for k in 0..if closed { n } else { n.saturating_sub(1) } {
            let (a, e) = (pts[k], pts[(k + 1) % n]);
            let steps = ((a.0 - e.0).hypot(a.1 - e.1) / (res * 0.5)).ceil().max(1.0) as usize;
            for t in 0..=steps { let f = t as f64 / steps as f64; let (x, y) = (((a.0 + (e.0 - a.0) * f - x0) / res) as usize, ((a.1 + (e.1 - a.1) * f - y0) / res) as usize); if x < w && y < h { cells[y * w + x] = true; } }
        }
    }
    if grow > 0 {
        let src = cells.clone();
        let gi = grow as isize;
        for y in 0..h as isize { for x in 0..w as isize {
            if !src[(y * w as isize + x) as usize] { continue; }
            for dy in -gi..=gi { for dx in -gi..=gi { if dx * dx + dy * dy > gi * gi { continue; } let (nx, ny) = (x + dx, y + dy); if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h { cells[ny as usize * w + nx as usize] = true; } } }
        } }
    }
    let rows = (0..h).map(|y| { let mut r = vec![0u64; words(w)]; for x in 0..w { if cells[y * w + x] { r[x / 64] |= 1 << (x % 64); } } r }).collect();
    Some(Mask { w, h, rows, off: (x0, y0) })
}

struct Sheet { w: usize, h: usize, rows: Vec<Vec<u64>> }
impl Sheet {
    fn new(w: usize, h: usize) -> Sheet { Sheet { w, h, rows: vec![vec![0u64; words(w) + 1]; h] } }
    /// The mask's row shifted right by `x` bits, word `k`.
    fn shifted(row: &[u64], x: usize, k: usize) -> u64 {
        let (ws, bs) = (x / 64, x % 64);
        let at = |i: isize| if i >= 0 && (i as usize) < row.len() { row[i as usize] } else { 0 };
        let i = k as isize - ws as isize;
        if bs == 0 { at(i) } else { (at(i) << bs) | (at(i - 1) >> (64 - bs)) }
    }
    fn fits(&self, m: &Mask, x: usize, y: usize) -> bool {
        if x + m.w > self.w || y + m.h > self.h { return false; }
        for r in 0..m.h { let (g, mr) = (&self.rows[y + r], &m.rows[r]); let k0 = x / 64; let k1 = (x + m.w) / 64; for k in k0..=k1.min(g.len() - 1) { if g[k] & Self::shifted(mr, x, k) != 0 { return false; } } }
        true
    }
    /// Marks the mask's cells at grid cell (`x`, `y`), which may lie partly or wholly off the sheet.
    fn put_clipped(&mut self, m: &Mask, x: isize, y: isize) {
        for r in 0..m.h as isize {
            let gy = y + r;
            if gy < 0 || gy >= self.h as isize { continue; }
            for c in 0..m.w as isize {
                let gx = x + c;
                if gx < 0 || gx >= self.w as isize { continue; }
                if m.rows[r as usize][c as usize / 64] & (1 << (c as usize % 64)) != 0 { self.rows[gy as usize][gx as usize / 64] |= 1 << (gx as usize % 64); }
            }
        }
    }
    fn put(&mut self, m: &Mask, x: usize, y: usize) { for r in 0..m.h { let k1 = ((x + m.w) / 64).min(self.rows[y + r].len() - 1); for k in x / 64..=k1 { let v = Self::shifted(&m.rows[r], x, k); self.rows[y + r][k] |= v; } } }
    /// Lowest, then leftmost, free spot.
    fn find(&self, m: &Mask) -> Option<(usize, usize)> {
        if m.w > self.w || m.h > self.h { return None; }
        for y in 0..=self.h - m.h { for x in 0..=self.w - m.w { if self.fits(m, x, y) { return Some((x, y)); } } }
        None
    }
}

fn centre(p: &Part) -> Pt {
    let b = p.rings.iter().chain(&p.lines).flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]);
    ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)
}

/// Packs `parts` into `container` (an upright rectangle [left, bottom, right, top]). One result per part.
pub fn nest(parts: &[Part], container: [f64; 4], s: &Settings) -> Vec<Placed> {
    let (cw, ch) = (container[2] - container[0] - 2.0 * s.edge, container[3] - container[1] - 2.0 * s.edge);
    if parts.is_empty() || !(cw > 0.0 && ch > 0.0) { return vec![None; parts.len()]; }
    let res = (cw.max(ch) / 500.0).max(0.2);
    // Half the gap is added round each part; the container's own edge uses the Edge Buffer instead,
    // so the sheet is that much bigger all round.
    let grow = ((s.padding / 2.0) / res).ceil() as usize;
    let (gw, gh) = ((cw / res).floor() as usize, (ch / res).floor() as usize);
    let angles: Vec<f64> = if s.angles.is_empty() { vec![0.0] } else { s.angles.clone() };
    let centres: Vec<Pt> = parts.iter().map(centre).collect();
    let masks: Vec<Vec<Option<Mask>>> = parts.iter().zip(&centres).map(|(p, c)| angles.iter().map(|a| mask(p, *c, *a, res, grow)).collect()).collect();
    let area = |i: usize| masks[i].iter().flatten().map(|m| m.rows.iter().map(|r| r.iter().map(|w| w.count_ones() as usize).sum::<usize>()).sum::<usize>()).max().unwrap_or(0);
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(area(i)));
    let start = Instant::now();
    let mut best: Option<(usize, usize, f64, Vec<Placed>)> = None;
    // The first sheet with its keep-out zones already taken, where they are (not turned).
    let mut first = Sheet::new(gw + 2 * grow, gh + 2 * grow);
    for z in &s.blocked {
        if let Some(m) = mask(z, (0.0, 0.0), 0.0, res, grow) {
            let at = |v: f64, lo: f64| ((v - lo) / res).round() as isize + grow as isize;
            first.put_clipped(&m, at(m.off.0, container[0] + s.edge), at(m.off.1, container[1] + s.edge));
        }
    }
    let mut seed: u64 = 0x9e3779b97f4a7c15;
    for attempt in 0.. {
        if attempt > 0 && start.elapsed() >= s.time { break; }
        if attempt > 0 {
            // Another order to try: neighbours swapped at random.
            for _ in 0..(parts.len() / 3).max(1) { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; let i = (seed as usize) % parts.len(); let j = (i + 1 + (seed >> 32) as usize % 3).min(parts.len() - 1); order.swap(i, j); }
        }
        let mut sheets = vec![Sheet { w: first.w, h: first.h, rows: first.rows.clone() }];
        let mut out: Vec<Placed> = vec![None; parts.len()];
        for &i in &order {
            let mut done = false;
            for (pg, sh) in sheets.iter_mut().enumerate() {
                let mut choice: Option<(usize, usize, usize)> = None;
                for (k, m) in masks[i].iter().enumerate() {
                    let Some(m) = m else { continue };
                    if let Some((x, y)) = sh.find(m) { if choice.is_none_or(|c| (y, x) < (c.1, c.0)) { choice = Some((x, y, k)); } }
                }
                if let Some((x, y, k)) = choice {
                    let m = masks[i][k].as_ref().unwrap();
                    sh.put(m, x, y);
                    let a = angles[k].to_radians();
                    let (sn, co) = a.sin_cos();
                    let c = centres[i];
                    let target = (container[0] + s.edge + (x as f64 - grow as f64) * res, container[1] + s.edge + (y as f64 - grow as f64) * res);
                    let (tx, ty) = (target.0 - m.off.0, target.1 - m.off.1);
                    out[i] = Some((pg, [co, sn, -sn, co, c.0 - c.0 * co + c.1 * sn + tx, c.1 - c.0 * sn - c.1 * co + ty]));
                    done = true;
                    break;
                }
            }
            if !done && s.pages && sheets.len() < 50 {
                let mut sh = Sheet::new(gw + 2 * grow, gh + 2 * grow);
                let pick = masks[i].iter().enumerate().filter_map(|(k, m)| m.as_ref().and_then(|m| sh.find(m).map(|p| (p, k)))).min_by_key(|((x, y), _)| (*y, *x));
                if let Some(((x, y), k)) = pick {
                    let m = masks[i][k].as_ref().unwrap();
                    sh.put(m, x, y);
                    let (sn, co) = angles[k].to_radians().sin_cos();
                    let c = centres[i];
                    let target = (container[0] + s.edge + (x as f64 - grow as f64) * res, container[1] + s.edge + (y as f64 - grow as f64) * res);
                    out[i] = Some((sheets.len(), [co, sn, -sn, co, c.0 - c.0 * co + c.1 * sn + target.0 - m.off.0, c.1 - c.0 * sn - c.1 * co + target.1 - m.off.1]));
                    sheets.push(sh);
                }
            }
        }
        let placed = out.iter().filter(|o| o.is_some()).count();
        let used = sheets.len();
        let height = sheets.last().map(|sh| sh.rows.iter().rposition(|r| r.iter().any(|w| *w != 0)).map(|y| y + 1).unwrap_or(0) as f64).unwrap_or(0.0);
        if best.as_ref().is_none_or(|b| (placed, std::cmp::Reverse(used)) > (b.0, std::cmp::Reverse(b.1)) || (placed == b.0 && used == b.1 && height < b.2)) { best = Some((placed, used, height, out)); }
        if placed == parts.len() && used == 1 && start.elapsed() > s.time / 4 { break; }
    }
    best.map(|b| b.3).unwrap_or_else(|| vec![None; parts.len()])
}
