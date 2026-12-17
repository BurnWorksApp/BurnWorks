//! Power limit, place 2 of 3, and the "nothing hidden" check.
//! Re-reads a finished job from its text alone and compares every burning move with
//! the design. It shares no code with the job maker, apart from the word splitter.
//! A `CheckedJob` can only be made here, and the laser link accepts nothing else.

use crate::gate::words;
use crate::power::MaxS;
use std::collections::HashMap;

pub type Pt = (f64, f64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seg { pub x0: f64, pub y0: f64, pub x1: f64, pub y1: f64 }

/// What the design allows, in millimetres. `s_max` is that layer's power limit as an S number.
#[derive(Clone, Debug)]
pub enum Item {
    /// Lines to follow. `slack` is the kerf offset. `full` means no part may be missing.
    Lines { segs: Vec<Seg>, s_max: f64, slack: f64, full: bool, passes: u32 },
    /// Filled area, even-odd. `interval` is the line spacing. `angles` has one entry per time the
    /// area is scanned; empty means the fill follows the outline inwards instead.
    Area { rings: Vec<Vec<Pt>>, s_max: f64, interval: f64, angles: Vec<f64>, passes: u32 },
    /// Picture: lower-left corner, pixel size, row 0 at the bottom. 0 means never burned;
    /// v means at most s_min + (s_max - s_min) * v / 255. `back_shift` (scanning offset adjustment, at most
    /// 2 mm either way) is how far lines burned right-to-left are sent to the right of where they belong, to
    /// make up for the laser's delay; it is taken off again before they are compared with the pixels.
    /// `angle` (scan angle, degrees, -90 to 90): the picture's grid is the bed turned back by this angle, so the
    /// corner, pixels and rows are measured on that turned grid; each burned line is turned back before it is compared.
    Image { x0: f64, y0: f64, px_w: f64, px_h: f64, w: usize, h: usize, val: Vec<u8>, s_min: f64, s_max: f64, passes: u32, back_shift: f64, angle: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub min_x: f64, pub min_y: f64, pub max_x: f64, pub max_y: f64, pub min_z: f64, pub max_z: f64,
    pub max_s: MaxS, pub tolerance: f64,
    /// Rotary: job units per design millimetre on the turning axis. 1.0 when off.
    pub y_scale: f64,
    /// Letter of the turning axis, 'Y' when off.
    pub y_axis: char,
    /// The slowest speed any burning move may have, in mm/min along the material (the slowest layer's speed). A
    /// slower move puts more heat into the material than any layer asks for. On a rotary the laser's F applies to the
    /// turning axis's own units, so the speed along the material is worked out from each move. 0: not checked.
    pub min_speed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    Unreadable(usize), OverPower(usize), OutOfBounds(usize), NotInDesign(usize), MissingFromDesign(usize),
    LaserOnRapid(usize), LaserOnDuringZ(usize), LaserOnWhileStill(usize), RelativeMode(usize), NoFeed(usize), Unsupported(usize, String),
    EndsWithLaserOn, EndsWithAirOn,
    /// More was burned than the design asks for.
    BurnedTooMuch(usize),
    /// A burning move slower along the material than the slowest layer allows.
    TooSlow(usize),
}

/// A job that passed every check. The fields are private so nothing else can make or change one.
#[derive(Clone, Debug)]
pub struct CheckedJob { gcode: String, max_s: MaxS }
impl CheckedJob {
    pub fn gcode(&self) -> &str { &self.gcode }
    pub fn max_s(&self) -> MaxS { self.max_s }
    #[cfg(test)]
    pub(crate) fn for_tests(gcode: String) -> Self { CheckedJob { gcode, max_s: MaxS::new(1000.0).unwrap() } }
}

pub fn approve(gcode: String, design: &[Item], lim: &Limits) -> Result<CheckedJob, Vec<Problem>> {
    let p = check(&gcode, design, lim);
    if p.is_empty() { Ok(CheckedJob { gcode, max_s: lim.max_s }) } else { Err(p) }
}

fn dist(px: f64, py: f64, s: &Seg) -> f64 {
    let (dx, dy) = (s.x1 - s.x0, s.y1 - s.y0);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((px - s.x0) * dx + (py - s.y0) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (px - s.x0 - t * dx).hypot(py - s.y0 - t * dy)
}
/// Turns a point about the bed's 0,0 by `deg` degrees (anticlockwise).
fn turn(p: Pt, deg: f64) -> Pt { let (s, c) = deg.to_radians().sin_cos(); (p.0 * c - p.1 * s, p.0 * s + p.1 * c) }
fn len(s: &Seg) -> f64 { (s.x1 - s.x0).hypot(s.y1 - s.y0) }
fn at(s: &Seg, t: f64) -> Pt { (s.x0 + (s.x1 - s.x0) * t, s.y0 + (s.y1 - s.y0) * t) }
fn samples(s: &Seg, step: f64) -> impl Iterator<Item = Pt> + '_ {
    let n = (len(s) / step.max(0.01)).ceil().clamp(1.0, 200_000.0) as usize;
    (0..=n).map(move |i| at(s, i as f64 / n as f64))
}

/// Grid index so large jobs stay fast.
struct Index { cell: f64, map: HashMap<(i64, i64), Vec<u32>>, segs: Vec<Seg> }
impl Index {
    fn new(segs: &[Seg], tol: f64) -> Self {
        // Cells are 2 mm, or smaller for a design made of very short lines (a trace), so a cell never holds hundreds
        // of them. Never under twice the tolerance: a line close enough is then always in the point's cell or beside it.
        let mean = segs.iter().map(len).filter(|v| v.is_finite()).sum::<f64>() / segs.len().max(1) as f64;
        let cell = (mean * 8.0).clamp(0.25, 2.0).max(tol * 2.0);
        let mut map: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
        for (i, s) in segs.iter().enumerate() {
            for (x, y) in samples(s, cell / 4.0) {
                let v = map.entry(((x / cell).floor() as i64, (y / cell).floor() as i64)).or_default();
                if v.last() != Some(&(i as u32)) { v.push(i as u32); }
            }
        }
        Index { cell, map, segs: segs.to_vec() }
    }
    fn near(&self, (x, y): Pt, tol: f64) -> bool {
        let (cx, cy) = ((x / self.cell).floor() as i64, (y / self.cell).floor() as i64);
        (-1..=1).any(|a| (-1..=1).any(|b| self.map.get(&(cx + a, cy + b)).is_some_and(|v| v.iter().any(|&i| dist(x, y, &self.segs[i as usize]) <= tol))))
    }
}

/// The edges of a filled area in a fixed grid, so a burned stretch is only compared with the edges near it instead of
/// every edge of every shape on the layer. Each answer is exactly the one the plain loop over all edges gives (the
/// test `edge_grid_gives_the_same_answers` compares them): every edge is filed under every cell its box (widened a
/// little for rounding) touches, and each question looks in every cell a qualifying edge must touch.
struct EdgeGrid { x0: f64, y0: f64, cell: f64, nx: usize, ny: usize, cells: Vec<Vec<u32>>, edges: Vec<Seg> }
impl EdgeGrid {
    const M: f64 = 1e-5;
    fn new(edges: Vec<Seg>) -> EdgeGrid {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for s in &edges { b = [b[0].min(s.x0.min(s.x1)), b[1].min(s.y0.min(s.y1)), b[2].max(s.x0.max(s.x1)), b[3].max(s.y0.max(s.y1))]; }
        if edges.is_empty() || !b.iter().all(|v| v.is_finite()) { return EdgeGrid { x0: 0.0, y0: 0.0, cell: 1.0, nx: 0, ny: 0, cells: vec![], edges }; }
        let (x0, y0) = (b[0] - 2.0 * Self::M, b[1] - 2.0 * Self::M);
        let cell = ((b[2] - b[0]).max(b[3] - b[1]) / 128.0).max(0.5);
        let (nx, ny) = (((b[2] + 2.0 * Self::M - x0) / cell).floor() as usize + 1, ((b[3] + 2.0 * Self::M - y0) / cell).floor() as usize + 1);
        let mut g = EdgeGrid { x0, y0, cell, nx, ny, cells: vec![vec![]; nx * ny], edges: vec![] };
        for (i, s) in edges.iter().enumerate() {
            let (c0, r0, c1, r1) = g.span(s.x0.min(s.x1) - Self::M, s.y0.min(s.y1) - Self::M, s.x0.max(s.x1) + Self::M, s.y0.max(s.y1) + Self::M);
            for r in r0..=r1 { for c in c0..=c1 { g.cells[r * nx + c].push(i as u32); } }
        }
        g.edges = edges;
        g
    }
    /// The cells (first column, first row, last column, last row) a box covers, kept inside the grid.
    fn span(&self, xa: f64, ya: f64, xb: f64, yb: f64) -> (usize, usize, usize, usize) {
        let c = |v: f64, from: f64, n: usize| (((v - from) / self.cell).floor().max(0.0) as usize).min(n - 1);
        (c(xa, self.x0, self.nx), c(ya, self.y0, self.ny), c(xb, self.x0, self.nx), c(yb, self.y0, self.ny))
    }
    /// Every edge whose box touches the box, once each.
    fn near_box(&self, xa: f64, ya: f64, xb: f64, yb: f64) -> Vec<u32> {
        if self.nx == 0 || !(xa.is_finite() && ya.is_finite() && xb.is_finite() && yb.is_finite()) { return if self.nx == 0 { vec![] } else { (0..self.edges.len() as u32).collect() }; }
        let (c0, r0, c1, r1) = self.span(xa - Self::M, ya - Self::M, xb + Self::M, yb + Self::M);
        let mut v: Vec<u32> = (r0..=r1).flat_map(|r| (c0..=c1).flat_map(move |c| self.cells[r * self.nx + c].iter().copied())).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    /// Where the stretch crosses edges (fractions along it), as `crossing` gives for every edge.
    fn crossings(&self, s: &Seg) -> Vec<f64> {
        self.near_box(s.x0.min(s.x1), s.y0.min(s.y1), s.x0.max(s.x1), s.y0.max(s.y1)).iter().filter_map(|&i| crossing(s, &self.edges[i as usize])).collect()
    }
    /// Even-odd inside test, the same as `inside` over all edges: only edges in the point's row, at or right of it.
    fn inside(&self, (x, y): Pt) -> bool {
        if self.nx == 0 { return false; }
        if !(x.is_finite() && y.is_finite()) { return inside(&self.edges, (x, y)); }
        let r = ((y - self.y0) / self.cell).floor();
        if r < 0.0 || r >= self.ny as f64 { return false; }
        let c = ((x - self.x0) / self.cell).floor().max(0.0);
        if c >= self.nx as f64 { return false; }
        let (r, c) = (r as usize, c as usize);
        let mut v: Vec<u32> = (c..self.nx).flat_map(|k| self.cells[r * self.nx + k].iter().copied()).collect();
        v.sort_unstable();
        v.dedup();
        v.iter().map(|&i| &self.edges[i as usize]).filter(|s| (s.y0 > y) != (s.y1 > y) && x < s.x0 + (y - s.y0) / (s.y1 - s.y0) * (s.x1 - s.x0)).count() % 2 == 1
    }
    /// Is any edge within `tol` of the point?
    fn near(&self, (x, y): Pt, tol: f64) -> bool {
        self.near_box(x - tol, y - tol, x + tol, y + tol).iter().any(|&i| dist(x, y, &self.edges[i as usize]) <= tol)
    }
}

fn edges(rings: &[Vec<Pt>]) -> Vec<Seg> {
    rings.iter().flat_map(|r| (0..r.len()).map(move |i| { let (a, b) = (r[i], r[(i + 1) % r.len()]); Seg { x0: a.0, y0: a.1, x1: b.0, y1: b.1 } })).collect()
}
fn inside(e: &[Seg], (x, y): Pt) -> bool {
    e.iter().filter(|s| (s.y0 > y) != (s.y1 > y) && x < s.x0 + (y - s.y0) / (s.y1 - s.y0) * (s.x1 - s.x0)).count() % 2 == 1
}
fn crossing(s: &Seg, e: &Seg) -> Option<f64> {
    let (rx, ry, qx, qy) = (s.x1 - s.x0, s.y1 - s.y0, e.x1 - e.x0, e.y1 - e.y0);
    let d = rx * qy - ry * qx;
    if d.abs() < 1e-12 { return None; }
    let t = ((e.x0 - s.x0) * qy - (e.y0 - s.y0) * qx) / d;
    let u = ((e.x0 - s.x0) * ry - (e.y0 - s.y0) * rx) / d;
    ((0.0..=1.0).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some(t)
}

/// Expected burn length of every scan row at one angle.
struct Rows { sin: f64, cos: f64, lo: f64, interval: f64, times: f64, want: Vec<f64>, tol: Vec<f64>, got: Vec<f64>, parts: Vec<Vec<(f64, f64)>> }
impl Rows {
    fn new(e: &[Seg], interval: f64, angle: f64, times: f64) -> Rows {
        let (sin, cos) = angle.to_radians().sin_cos();
        let turn = |x: f64, y: f64| (x * cos + y * sin, y * cos - x * sin);
        let t: Vec<(Pt, Pt)> = e.iter().map(|s| (turn(s.x0, s.y0), turn(s.x1, s.y1))).collect();
        let lo = t.iter().map(|p| p.0 .1).fold(f64::MAX, f64::min);
        let hi = t.iter().map(|p| p.0 .1).fold(f64::MIN, f64::max);
        let n = (((hi - lo) / interval).ceil().max(1.0) as usize).min(1_000_000);
        let mut xs: Vec<Vec<f64>> = vec![vec![]; n];
        for (a, b) in t {
            let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
            let mut k = (((y0 - lo) / interval - 0.5).floor().max(0.0)) as usize;
            while k < n {
                let y = lo + (k as f64 + 0.5) * interval;
                if y >= y1 { break; }
                if y >= y0 { xs[k].push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1)); }
                k += 1;
            }
        }
        let mut want = vec![];
        let mut tol = vec![];
        for mut r in xs {
            r.sort_by(f64::total_cmp);
            want.push(times * r.chunks(2).filter(|c| c.len() == 2).map(|c| c[1] - c[0]).sum::<f64>());
            tol.push(0.002 + times * 0.0025 * (r.len() / 2) as f64);
        }
        Rows { sin, cos, lo, interval, times, want, tol, got: vec![0.0; n], parts: vec![vec![]; n] }
    }
    fn add(&mut self, k: usize, s: &Seg) {
        let (a, b) = (s.x0 * self.cos + s.y0 * self.sin, s.x1 * self.cos + s.y1 * self.sin);
        self.got[k] += (b - a).abs();
        self.parts[k].push((a.min(b), a.max(b)));
    }
    /// Is any part of a row burned more times than asked?
    fn overlaps(&self) -> bool {
        self.parts.iter().any(|p| {
            let mut ev: Vec<(f64, f64)> = p.iter().filter(|q| q.1 - q.0 > 0.006).flat_map(|q| [(q.0 + 0.003, 1.0), (q.1 - 0.003, -1.0)]).collect();
            ev.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut n = 0.0;
            ev.iter().any(|e| { n += e.1; n > self.times })
        })
    }
    /// The row this stretch lies exactly on, if any.
    fn row(&self, s: &Seg, slop: f64) -> Option<usize> {
        let k = |x: f64, y: f64| (y * self.cos - x * self.sin - self.lo) / self.interval - 0.5;
        let (a, b) = (k(s.x0, s.y0), k(s.x1, s.y1));
        let n = a.round();
        let t = slop / self.interval;
        (n >= 0.0 && (n as usize) < self.want.len() && (a - n).abs() <= t && (b - n).abs() <= t).then_some(n as usize)
    }
}

enum Ready<'a> {
    Lines { idx: Index, s_max: f64, slack: f64 },
    Area { grid: EdgeGrid, s_max: f64, rows: Vec<Rows>, interval: f64 },
    /// How many times each pixel has been burned.
    Image(&'a Item, Vec<u16>),
}

fn allowed(r: &Ready, seg: &Seg, s: f64, tol: f64) -> bool {
    const EPS: f64 = 1e-6; // powers are only ever rounded down, so almost no margin is needed
    match r {
        Ready::Lines { idx, s_max, slack } => s <= s_max + EPS && samples(seg, tol.max(0.05)).all(|p| idx.near(p, tol + slack)),
        Ready::Area { grid, s_max, rows, interval } => {
            let edges = &grid.edges;
            if s > s_max + EPS { return false; }
            if rows.is_empty() {
                // Outline fill: every point must be a whole number of steps (plus a half) from the edge.
                let off = |p: Pt| { let k = edges.iter().map(|e| dist(p.0, p.1, e)).fold(f64::MAX, f64::min) / interval - 0.5; (k - k.round()).abs() * interval };
                if samples(seg, 0.5).any(|p| off(p) > (0.2 * interval).min(tol)) { return false; }
            }
            let mut ts: Vec<f64> = grid.crossings(seg);
            ts.extend([0.0, 1.0]);
            ts.sort_by(f64::total_cmp);
            let l = len(seg);
            ts.windows(2).all(|w| {
                if (w[1] - w[0]) * l <= 2.0 * tol { return true; }
                let m = at(seg, (w[0] + w[1]) / 2.0);
                grid.inside(m) || grid.near(m, tol)
            })
        }
        Ready::Image(Item::Image { x0, y0, px_w, px_h, w, h, val, s_min, s_max, .. }, _) => {
            let pix = |(x, y): Pt| -> Option<u8> {
                let (c, r) = (((x - x0) / px_w).floor(), ((y - y0) / px_h).floor());
                (c >= 0.0 && r >= 0.0 && (c as usize) < *w && (r as usize) < *h).then(|| val[r as usize * w + c as usize])
            };
            // Pictures are burned along pixel rows, through their middles.
            let mid = |y: f64| ((y - y0) / px_h - 0.5 - ((y - y0) / px_h - 0.5).round()).abs() * px_h;
            if mid(seg.y0) > 0.003 + tol * 0.02 || (seg.y1 - seg.y0).abs() > 0.003 + tol * 0.02 { return false; }
            // Look just inside the ends, so rounding at a pixel edge does not matter.
            let l = len(seg).max(1e-9);
            let edge = tol.min(px_w * 0.25);
            let trim = (edge / l).min(0.49);
            let n = (l / (px_w.min(*px_h) * 0.25)).ceil().clamp(1.0, 400_000.0) as usize;
            (0..=n).all(|i| {
                let p = at(seg, trim + (1.0 - 2.0 * trim) * i as f64 / n as f64);
                // A sample landing exactly on a pixel edge may belong to either neighbour.
                [-edge * 0.1, edge * 0.1].iter().any(|d| pix((p.0 + d, p.1)).is_some_and(|v| v > 0 && s <= s_min + (s_max - s_min) * v as f64 / 255.0 + EPS))
            })
        }
        Ready::Image(..) => false,
    }
}

/// Outline fills are made of closed loops, one step apart, so none may be open, doubled back or repeated.
fn loop_problem(loops: &[Vec<Pt>], interval: f64, passes: u32, item: usize) -> Option<Problem> {
    for l in loops {
        let (a, b) = (l[0], *l.last().unwrap());
        if (a.0 - b.0).hypot(a.1 - b.1) > 0.005 { return Some(Problem::MissingFromDesign(item)); }
        let turn_back = l.windows(3).any(|w| {
            let (u, v) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (w[2].0 - w[1].0, w[2].1 - w[1].1));
            let n = u.0.hypot(u.1) * v.0.hypot(v.1);
            n > 1e-6 && (u.0 * v.0 + u.1 * v.1) / n < -0.999
        });
        if turn_back { return Some(Problem::BurnedTooMuch(item)); }
    }
    let t = 0.2 * interval;
    let idx: Vec<Index> = loops.iter().map(|l| Index::new(&l.windows(2).map(|w| Seg { x0: w[0].0, y0: w[0].1, x1: w[1].0, y1: w[1].1 }).collect::<Vec<_>>(), t)).collect();
    for (i, l) in loops.iter().enumerate() {
        let pts: Vec<Pt> = l.windows(2).map(|w| ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0)).collect();
        let same = idx.iter().enumerate().filter(|(j, o)| *j != i && pts.iter().filter(|p| o.near(**p, t)).count() * 2 > pts.len()).count();
        if same as u32 > passes.saturating_sub(1) { return Some(Problem::BurnedTooMuch(item)); }
    }
    None
}

/// The most that may be burned for one item, in mm.
fn budget(d: &Item) -> f64 {
    match d {
        Item::Lines { segs, slack, passes, .. } => *passes as f64 * (segs.iter().map(len).sum::<f64>() + slack * 7.0 * segs.len().min(50) as f64) * 1.0001 + 0.05,
        Item::Area { rings, interval, passes, .. } => {
            let e = edges(rings);
            let p: f64 = e.iter().map(len).sum();
            let net = net_area(rings);
            *passes as f64 * (net / interval * 1.02 + p)
        }
        Item::Image { px_w, val, passes, .. } => *passes as f64 * val.iter().filter(|v| **v > 0).count() as f64 * px_w * 1.0001 + 0.05,
    }
}
fn bbox(d: &Item, tol: f64) -> [f64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |x: f64, y: f64| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    let m = 0.01 + match d {
        Item::Lines { segs, slack, .. } => { for s in segs { add(s.x0, s.y0); add(s.x1, s.y1); } tol + slack }
        Item::Area { rings, .. } => { for p in rings.iter().flatten() { add(p.0, p.1); } tol }
        Item::Image { x0, y0, px_w, px_h, w, h, back_shift, angle, .. } => {
            let (x1, y1) = (x0 + px_w * *w as f64, y0 + px_h * *h as f64);
            for c in [(*x0, *y0), (x1, *y0), (*x0, y1), (x1, y1)] { let p = turn(c, *angle); add(p.0, p.1); }
            tol + back_shift.abs()
        }
    };
    [b[0] - m, b[1] - m, b[2] + m, b[3] + m]
}
fn net_area(rings: &[Vec<Pt>]) -> f64 {
    rings.iter().enumerate().map(|(i, r)| {
        let a = (0..r.len()).map(|k| { let (p, q) = (r[k], r[(k + 1) % r.len()]); p.0 * q.1 - q.0 * p.1 }).sum::<f64>().abs() / 2.0;
        let depth = rings.iter().enumerate().filter(|(j, o)| *j != i && inside(&edges(std::slice::from_ref(*o)), r[0])).count();
        if depth % 2 == 0 { a } else { -a }
    }).sum::<f64>().max(0.0)
}

/// Which design items a burning move can belong to, without asking every one of thousands: the items whose box touches
/// the grid cell the move's lowest corner is in, in their own order. The full box test still follows.
struct BoxGrid { x0: f64, y0: f64, w: f64, h: f64, cells: Vec<Vec<u32>>, all: Vec<u32> }
impl BoxGrid {
    const N: usize = 48;
    fn new(boxes: &[[f64; 4]]) -> BoxGrid {
        let b = boxes.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let mut g = BoxGrid { x0: b[0], y0: b[1], w: (b[2] - b[0]) / Self::N as f64, h: (b[3] - b[1]) / Self::N as f64, cells: vec![], all: (0..boxes.len() as u32).collect() };
        if boxes.len() < 32 || !(g.w.is_finite() && g.h.is_finite() && g.w > 0.0 && g.h > 0.0) { return g; }
        g.cells = vec![vec![]; Self::N * Self::N];
        for (i, b) in boxes.iter().enumerate() {
            // An item with nothing in it has an empty box, which no move is ever inside.
            if !(b[0] <= b[2] && b[1] <= b[3]) { continue; }
            let ((c0, r0), (c1, r1)) = (g.cell(b[0], b[1]), g.cell(b[2], b[3]));
            for r in r0..=r1 { for c in c0..=c1 { g.cells[r * Self::N + c].push(i as u32); } }
        }
        g
    }
    fn cell(&self, x: f64, y: f64) -> (usize, usize) {
        let k = |v: f64, from: f64, size: f64| (((v - from) / size).floor().max(0.0) as usize).min(Self::N - 1);
        (k(x, self.x0, self.w), k(y, self.y0, self.h))
    }
    fn at(&self, x: f64, y: f64) -> &[u32] { if self.cells.is_empty() { return &self.all; } let (c, r) = self.cell(x, y); &self.cells[r * Self::N + c] }
}

/// Checks straight-line jobs in millimetres and absolute coordinates, the only kind we make.
pub fn check(job: &str, design: &[Item], lim: &Limits) -> Vec<Problem> {
    let mut bad = Vec::new();
    let (mut x, mut y, mut s, mut f) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut known = false; // position unknown until the first full move
    let (mut rapid, mut beam, mut air) = (true, 0u8, false);
    let mut burned: Vec<Seg> = Vec::new();
    let tol = lim.tolerance;
    for d in design { if let Item::Image { back_shift, angle, .. } = d {
        if !(back_shift.is_finite() && back_shift.abs() <= 2.0) { bad.push(Problem::Unsupported(0, "scanning offset over 2 mm".into())); return bad; }
        if !(angle.is_finite() && angle.abs() <= 90.0) { bad.push(Problem::Unsupported(0, "picture scan angle outside -90 to 90 degrees".into())); return bad; }
    } }
    let limit: Vec<f64> = design.iter().map(budget).collect();
    let boxes: Vec<[f64; 4]> = design.iter().map(|d| bbox(d, tol)).collect();
    let box_grid = BoxGrid::new(&boxes);
    let mut loops: Vec<Vec<Vec<Pt>>> = vec![vec![]; design.len()]; // outline fills: the loops burned
    let mut in_loop: Option<usize> = None;
    let mut spent = vec![0.0f64; design.len()]; // burned length per design item
    let slop = 0.0015 + 0.0002 / lim.y_scale.abs().max(1e-6);
    let mut ready: Vec<Ready> = design.iter().map(|d| match d {
        Item::Lines { segs, s_max, slack, .. } => Ready::Lines { idx: Index::new(segs, tol + slack), s_max: *s_max, slack: *slack },
        Item::Area { rings, s_max, interval, angles, .. } => {
            let e = edges(rings);
            let mut uniq: Vec<(f64, f64)> = vec![];
            for a in angles { match uniq.iter_mut().find(|u| (u.0 - a).abs() < 1e-9) { Some(u) => u.1 += 1.0, None => uniq.push((*a, 1.0)) } }
            let rows = uniq.iter().map(|u| Rows::new(&e, *interval, u.0, u.1)).collect();
            Ready::Area { grid: EdgeGrid::new(e), s_max: *s_max, rows, interval: *interval }
        }
        Item::Image { val, .. } => Ready::Image(d, vec![0; val.len()]),
    }).collect();
    for (i, line) in job.lines().enumerate() {
        let ln = i + 1;
        let Ok(w) = words(line) else { bad.push(Problem::Unreadable(ln)); continue };
        let (mut nx, mut ny) = (x, y);
        let (mut mx, mut my, mut nz, mut dwell) = (false, false, None, false);
        for (l, v) in w {
            match (l, v) {
                ('G', 0.0) => rapid = true,
                ('G', 1.0) => rapid = false,
                ('G', 4.0) => dwell = true,
                ('G', v) if [21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                ('G', 91.0) => bad.push(Problem::RelativeMode(ln)),
                ('M', 3.0) => beam = 3,
                ('M', 4.0) => beam = 4,
                ('M', 5.0) => beam = 0,
                ('M', 7.0 | 8.0) => air = true,
                ('M', 9.0) => air = false,
                ('S', v) => { s = v; if !(0.0..=lim.max_s.get()).contains(&v) { bad.push(Problem::OverPower(ln)); } }
                ('X', v) => { nx = v; mx = true; }
                ('Z', v) => nz = Some(v),
                ('F', v) => f = v,
                ('P', _) => {}
                (l, v) if l == lim.y_axis => { ny = v / lim.y_scale; my = true; }
                (l, v) => bad.push(Problem::Unsupported(ln, format!("{l}{v}"))),
            }
        }
        let hot = beam != 0 && s > 0.0;
        if let Some(z) = nz {
            if hot { bad.push(Problem::LaserOnDuringZ(ln)); }
            if z < lim.min_z || z > lim.max_z { bad.push(Problem::OutOfBounds(ln)); }
        }
        if mx || my {
            if nx < lim.min_x || nx > lim.max_x || ny < lim.min_y || ny > lim.max_y { bad.push(Problem::OutOfBounds(ln)); }
            if !rapid && f <= 0.0 { bad.push(Problem::NoFeed(ln)); }
            if hot {
                if rapid { in_loop = None; if beam == 3 { bad.push(Problem::LaserOnRapid(ln)); } }
                else {
                    let seg = Seg { x0: x, y0: y, x1: nx, y1: ny };
                    let l = len(&seg);
                    // Speed along the material: F is spent on the distance the axes travel (the turning axis in its own
                    // units on a rotary), so the material moves at F x (distance on the material / axis distance).
                    let axis = (nx - x).hypot((ny - y) * lim.y_scale);
                    if lim.min_speed > 0.0 && l > 1e-9 && axis > 0.0 && f * l / axis < lim.min_speed * (1.0 - 1e-6) { bad.push(Problem::TooSlow(ln)); }
                    let mut placed = false;
                    let mut now = None;
                    if known {
                        // Give it to a design item that still has room for it; otherwise to any that allows it.
                        for room in [true, false] {
                            for &n in box_grid.at(x.min(nx), y.min(ny)) {
                                let n = n as usize;
                                let r = &mut ready[n];
                                let q = boxes[n];
                                if placed || x.min(nx) < q[0] || y.min(ny) < q[1] || x.max(nx) > q[2] || y.max(ny) > q[3] { continue; }
                                // Pictures: a right-to-left line is compared where it belongs, without its scanning offset.
                                // An angled picture: the line is first turned back onto the picture's grid.
                                let seg = match r { Ready::Image(Item::Image { angle, .. }, _) if *angle != 0.0 => { let (a, b) = (turn((seg.x0, seg.y0), -angle), turn((seg.x1, seg.y1), -angle)); Seg { x0: a.0, y0: a.1, x1: b.0, y1: b.1 } } _ => seg };
                                let seg = match r { Ready::Image(Item::Image { back_shift, .. }, _) if seg.x1 < seg.x0 => Seg { x0: seg.x0 - back_shift, x1: seg.x1 - back_shift, ..seg }, _ => seg };
                                if !allowed(r, &seg, s, tol) { continue; }
                                match r {
                                    Ready::Area { rows, .. } if !rows.is_empty() => for q in rows.iter_mut() {
                                        if placed { break; }
                                        if let Some(k) = q.row(&seg, slop) { if !room || q.got[k] + l <= q.want[k] + q.tol[k] { q.add(k, &seg); placed = true; } }
                                    },
                                    Ready::Image(Item::Image { x0, y0, px_w, px_h, w, h, val, passes, .. }, seen) => {
                                        let q = (((seg.y0 - y0) / px_h).floor().max(0.0) as usize).min(h - 1);
                                        let (a, b) = (seg.x0.min(seg.x1), seg.x0.max(seg.x1));
                                        let c0 = (((a - x0) / px_w).round().max(0.0)) as usize;
                                        let c1 = ((((b - x0) / px_w).round().max(0.0)) as usize).min(*w);
                                        let span = (q * w + c0).min(q * w + c1)..q * w + c1;
                                        // First choice: an item whose pixels here still have burns left.
                                        if room && seen[span.clone()].iter().zip(&val[span.clone()]).any(|(n, v)| *n as u32 >= if *v > 0 { *passes } else { 0 }) { continue; }
                                        for p in &mut seen[span] { *p = p.saturating_add(1); }
                                        spent[n] += l;
                                        placed = true;
                                    }
                                    _ => if !room || spent[n] + l <= limit[n] {
                                        spent[n] += l;
                                        placed = true;
                                        if matches!(design[n], Item::Area { .. }) {
                                            if in_loop != Some(n) { loops[n].push(vec![(x, y)]); }
                                            loops[n].last_mut().unwrap().push((nx, ny));
                                            now = Some(n);
                                        }
                                    },
                                }
                            }
                        }
                    }
                    in_loop = now;
                    if !placed { bad.push(Problem::NotInDesign(ln)); }
                    burned.push(seg);
                }
            }
            if !hot { in_loop = None; }
            if mx && my { known = true; }
            x = nx; y = ny;
        } else if hot && (beam == 3 || dwell) { bad.push(Problem::LaserOnWhileStill(ln)); }
    }
    if beam != 0 { bad.push(Problem::EndsWithLaserOn); }
    if air { bad.push(Problem::EndsWithAirOn); }
    for (i, r) in ready.iter().enumerate() {
        if let Item::Area { interval, passes, .. } = &design[i] { if !loops[i].is_empty() { if let Some(p) = loop_problem(&loops[i], *interval, *passes, i) { bad.push(p); } } }
        match r {
            Ready::Area { rows, .. } if !rows.is_empty() => {
                if rows.iter().any(|q| (0..q.want.len()).any(|k| q.got[k] > q.want[k] + q.tol[k]) || q.overlaps()) { bad.push(Problem::BurnedTooMuch(i)); }
                if rows.iter().any(|q| (0..q.want.len()).any(|k| q.got[k] < q.want[k] - q.tol[k])) { bad.push(Problem::MissingFromDesign(i)); }
            }
            Ready::Image(Item::Image { val, passes, .. }, seen) => {
                if seen.iter().zip(val).any(|(n, v)| *n as u32 > if *v > 0 { *passes } else { 0 }) || spent[i] > limit[i] { bad.push(Problem::BurnedTooMuch(i)); }
                if seen.iter().zip(val).any(|(n, v)| *v > 0 && (*n as u32) < *passes) { bad.push(Problem::MissingFromDesign(i)); }
            }
            _ => if spent[i] > limit[i] { bad.push(Problem::BurnedTooMuch(i)); },
        }
    }
    let mut cache: HashMap<u64, Index> = HashMap::new();
    for (i, d) in design.iter().enumerate() {
        let missing = match d {
            Item::Area { angles, .. } if !angles.is_empty() => false, // rows already checked exactly
            Item::Lines { full: false, .. } => false,
            Item::Lines { segs, slack, .. } => { let t = 2.0 * tol + slack; let b = cache.entry(t.to_bits()).or_insert_with(|| Index::new(&burned, t)); segs.iter().any(|g| samples(g, 0.2).any(|p| !b.near(p, t))) }
            Item::Area { rings, interval, .. } => {
                let e = edges(rings);
                let r = interval * 1.05 + tol;
                let b = cache.entry(r.to_bits()).or_insert_with(|| Index::new(&burned, r));
                let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
                for p in rings.iter().flatten() { lo = (lo.0.min(p.0), lo.1.min(p.1)); hi = (hi.0.max(p.0), hi.1.max(p.1)); }
                let step = (((hi.0 - lo.0) * (hi.1 - lo.1)).max(0.0) / 20_000.0).sqrt().max(0.05);
                let (nx, ny) = (((hi.0 - lo.0) / step) as usize, ((hi.1 - lo.1) / step) as usize);
                (0..=nx).any(|a| (0..=ny).any(|c| {
                    let p = (lo.0 + (a as f64 + 0.37) * step, lo.1 + (c as f64 + 0.61) * step);
                    inside(&e, p) && !b.near(p, r) && !e.iter().any(|g| dist(p.0, p.1, g) <= r)
                }))
            }
            Item::Image { .. } => false, // pixels already counted exactly
        };
        if missing { bad.push(Problem::MissingFromDesign(i)); }
    }
    bad
}
