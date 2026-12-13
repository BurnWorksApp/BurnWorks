//! Makers: shapes worked out from a few sizes — a box with finger joints, a living hinge (cuts that let a sheet
//! bend), a kerf test comb (slots of different widths to find a snug press fit), a jigsaw puzzle, and stencil
//! bridges (strips that keep the middles of letters like O, A and B attached). Everything here is plain geometry
//! made by BurnWorks; nothing is downloaded.

use super::*;
use crate::sketch;
use burnworks_job::geom;

// ---------------------------------------------------------------- box with finger joints

#[derive(Clone, Debug, PartialEq)]
pub struct BoxSpec {
    /// Width (left to right), depth (front to back) and height, in mm.
    pub w: f64, pub d: f64, pub h: f64,
    /// The sizes are inside sizes (what fits in the box) rather than outside.
    pub inside: bool,
    /// Material thickness (mm).
    pub t: f64,
    /// About how wide each finger is (mm).
    pub finger: f64,
    /// How wide the laser's cut is (mm): each piece is made half this bigger all round, for a snug fit.
    pub kerf: f64,
    pub open_top: bool,
}
impl Default for BoxSpec { fn default() -> Self { BoxSpec { w: 100.0, d: 80.0, h: 50.0, inside: true, t: 3.0, finger: 10.0, kerf: 0.1, open_top: false } } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Edge { Straight, Fingers { n: usize, out_even: bool } }

/// An odd number of equal fingers (at least 3) about `want` wide along `len`.
fn finger_count(len: f64, want: f64) -> usize {
    let n = (len / want.max(0.1)).round().max(3.0) as usize;
    if n % 2 == 0 { n - 1 } else { n }
}

/// One panel `a` × `b` with its four edges (bottom, right, top, left) going anticlockwise; points anticlockwise.
fn panel(a: f64, b: f64, t: f64, edges: [Edge; 4]) -> Vec<Pt> {
    let c = [(0.0, 0.0), (a, 0.0), (a, b), (0.0, b)];
    let u = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    let inw = [(0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, 0.0)];
    let len = [a, b, a, b];
    let segs = |e: usize| match edges[e] { Edge::Straight => 1, Edge::Fingers { n, .. } => n };
    let depth = |e: usize, i: usize| match edges[e] { Edge::Straight => 0.0, Edge::Fingers { out_even, .. } => if (i % 2 == 0) == out_even { 0.0 } else { t } };
    let at = |e: usize, s: f64, d: f64| (c[e].0 + u[e].0 * s + inw[e].0 * d, c[e].1 + u[e].1 * s + inw[e].1 * d);
    let mut v: Vec<Pt> = vec![];
    for e in 0..4 {
        let prev = (e + 3) % 4;
        let (d0, dp) = (depth(e, 0), depth(prev, segs(prev) - 1));
        v.push((c[e].0 + inw[e].0 * d0 + inw[prev].0 * dp, c[e].1 + inw[e].1 * d0 + inw[prev].1 * dp));
        for i in 1..segs(e) {
            let s = len[e] * i as f64 / segs(e) as f64;
            let (a0, a1) = (depth(e, i - 1), depth(e, i));
            if a0 != a1 { v.push(at(e, s, a0)); v.push(at(e, s, a1)); }
        }
    }
    tidy(v)
}

/// Drops repeated points and points in the middle of a straight run.
fn tidy(v: Vec<Pt>) -> Vec<Pt> {
    let mut v: Vec<Pt> = v.into_iter().fold(vec![], |mut o: Vec<Pt>, p| { if o.last().is_none_or(|q| geom::d(*q, p) > 1e-9) { o.push(p); } o });
    while v.len() > 2 && geom::d(v[0], v[v.len() - 1]) < 1e-9 { v.pop(); }
    let mut changed = true;
    while changed && v.len() > 3 {
        changed = false;
        for i in 0..v.len() {
            let (a, b, c) = (v[(i + v.len() - 1) % v.len()], v[i], v[(i + 1) % v.len()]);
            if ((b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)).abs() < 1e-9 { v.remove(i); changed = true; break; }
        }
    }
    v
}

/// The outline moved out by `h` (an outline whose corners are all square, going anticlockwise).
fn grow(v: &[Pt], h: f64) -> Vec<Pt> {
    if h == 0.0 { return v.to_vec(); }
    let n = v.len();
    let out = |a: Pt, b: Pt| { let l = geom::d(a, b).max(1e-12); ((b.1 - a.1) / l, -(b.0 - a.0) / l) };
    (0..n).map(|i| {
        let (p, a, b) = (v[(i + n - 1) % n], v[i], v[(i + 1) % n]);
        let (n1, n2) = (out(p, a), out(a, b));
        (a.0 + h * (n1.0 + n2.0), a.1 + h * (n1.1 + n2.1))
    }).collect()
}

/// The box's panels, named, laid out flat side by side from (0, 0) with a gap between them.
pub fn box_panels(s: &BoxSpec) -> Result<Vec<(&'static str, Vec<Pt>)>, String> {
    let t = s.t;
    if !(0.2..=50.0).contains(&t) { return Err("The material thickness must be between 0.2 and 50 mm.\n\nHow to fix it: measure the sheet (calipers are best) and type its thickness.".into()); }
    if !(0.0..=1.0).contains(&s.kerf) { return Err("The kerf must be between 0 and 1 mm.\n\nHow to fix it: use the Kerf Test Comb (Laser Tools) to measure it; 0.1 mm is usual for a diode laser.".into()); }
    let grow2 = if s.open_top { 1.0 } else { 2.0 };
    let (wo, dout, ho) = if s.inside { (s.w + 2.0 * t, s.d + 2.0 * t, s.h + grow2 * t) } else { (s.w, s.d, s.h) };
    let least = 3.0 * t * 2.0;
    if wo.min(dout).min(ho) < least || wo.max(dout).max(ho) > 2000.0 { return Err(format!("Each side of the box must be between {} and 2000 mm (outside), with that material.\n\nHow to fix it: make the box bigger, or use thinner material.", sketch::num(least))); }
    let (nw, nd, nh) = (finger_count(wo, s.finger), finger_count(dout, s.finger), finger_count(ho, s.finger));
    for (len, n) in [(wo, nw), (dout, nd), (ho, nh)] {
        if len / n as f64 <= 1.5 * t { return Err("The fingers would be too narrow for that thickness (each must be wider than 1.5 times the thickness).\n\nHow to fix it: make Finger width bigger.".into()); }
    }
    let f = |n, out_even| Edge::Fingers { n, out_even };
    let top_fw = if s.open_top { Edge::Straight } else { f(nw, true) };
    let top_ld = if s.open_top { Edge::Straight } else { f(nd, true) };
    let mut v: Vec<(&'static str, Vec<Pt>)> = vec![("Bottom", panel(wo, dout, t, [f(nw, false), f(nd, false), f(nw, false), f(nd, false)]))];
    if !s.open_top { v.push(("Top", panel(wo, dout, t, [f(nw, false), f(nd, false), f(nw, false), f(nd, false)]))); }
    for name in ["Front", "Back"] { v.push((name, panel(wo, ho, t, [f(nw, true), f(nh, true), top_fw, f(nh, true)]))); }
    for name in ["Left", "Right"] { v.push((name, panel(dout, ho, t, [f(nd, true), f(nh, false), top_ld, f(nh, false)]))); }
    // Laid out in rows of three, 5 mm apart.
    let gap = 5.0 + s.kerf;
    let (mut x, mut y, mut row_h) = (0.0, 0.0, 0.0f64);
    for (k, (_, p)) in v.iter_mut().enumerate() {
        if k > 0 && k % 3 == 0 { x = 0.0; y += row_h + gap; row_h = 0.0; }
        let g = grow(p, s.kerf / 2.0);
        let b = bounds_of(&g);
        *p = g.into_iter().map(|q| (q.0 - b[0] + x, q.1 - b[1] + y)).collect();
        x += b[2] - b[0] + gap;
        row_h = row_h.max(b[3] - b[1]);
    }
    Ok(v)
}

pub fn bounds_of(v: &[Pt]) -> [f64; 4] { v.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, p| [a[0].min(p.0), a[1].min(p.1), a[2].max(p.0), a[3].max(p.1)]) }

// ---------------------------------------------------------------- living hinge

#[derive(Clone, Debug, PartialEq)]
pub struct HingeSpec {
    /// Size of the hinge when no shape is selected (mm).
    pub w: f64, pub h: f64,
    /// Length of each cut, the uncut bridge between cuts, and the distance between lines of cuts (mm).
    pub cut: f64, pub bridge: f64, pub gap: f64,
    /// Cuts run across (left to right) instead of up and down.
    pub across: bool,
}
impl Default for HingeSpec { fn default() -> Self { HingeSpec { w: 60.0, h: 40.0, cut: 15.0, bridge: 3.0, gap: 1.5, across: false } } }

/// Where an upright line at `x` is inside the outlines (even-odd), as (from, to) pairs going up.
fn inside_spans(rings: &[Vec<Pt>], x: f64) -> Vec<(f64, f64)> {
    let mut ys = vec![];
    for r in rings {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if (a.0 <= x && x < b.0) || (b.0 <= x && x < a.0) { ys.push(a.1 + (x - a.0) * (b.1 - a.1) / (b.0 - a.0)); }
        }
    }
    ys.sort_by(f64::total_cmp);
    ys.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0], c[1])).collect()
}

/// The hinge cuts inside closed outlines (mm): lines of cuts with bridges between them, every other line moved half
/// a cut along, and a bridge's width kept clear of the edges so the piece holds together.
pub fn hinge_lines(rings: &[Vec<Pt>], s: &HingeSpec) -> Result<Vec<Vec<Pt>>, String> {
    if s.cut < 1.0 || s.bridge < 0.3 || s.gap < 0.3 { return Err("The cut must be at least 1 mm, and the bridge and the line spacing at least 0.3 mm.\n\nHow to fix it: make them bigger. Typical: cut 15, bridge 3, spacing 1.5 mm.".into()); }
    let rot = |p: Pt| if s.across { (p.1, -p.0) } else { p };
    let back = |p: Pt| if s.across { (-p.1, p.0) } else { p };
    let rings: Vec<Vec<Pt>> = rings.iter().map(|r| r.iter().map(|p| rot(*p)).collect()).collect();
    let b = rings.iter().map(|r| bounds_of(r)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    if b[0] >= b[2] { return Err("There is no closed shape to fill.".into()); }
    let lines = ((b[2] - b[0] - 2.0 * s.bridge) / s.gap).floor();
    if lines < 1.0 { return Err("The shape is too narrow for a hinge with these settings.\n\nHow to fix it: use a wider shape, or a smaller line spacing.".into()); }
    let period = s.cut + s.bridge;
    if lines * ((b[3] - b[1]) / period + 2.0) > 200_000.0 { return Err("That would be far too many cuts.\n\nHow to fix it: make the cuts longer or the line spacing bigger.".into()); }
    let mut out = vec![];
    for k in 0..=lines as usize {
        let x = b[0] + s.bridge + k as f64 * s.gap;
        if x > b[2] - s.bridge { break; }
        for (y0, y1) in inside_spans(&rings, x) {
            let (y0, y1) = (y0 + s.bridge, y1 - s.bridge);
            if y1 - y0 < 1.0 { continue; }
            let mut start = y0 - if k % 2 == 1 { period / 2.0 } else { 0.0 };
            while start < y1 {
                let (a, z) = (start.max(y0), (start + s.cut).min(y1));
                if z - a >= 1.0 { out.push(vec![back((x, a)), back((x, z))]); }
                start += period;
            }
        }
    }
    if out.is_empty() { return Err("No cuts fit in that shape with these settings.\n\nHow to fix it: use a bigger shape, or shorter cuts and bridges.".into()); }
    Ok(out)
}

// ---------------------------------------------------------------- kerf test comb

#[derive(Clone, Debug, PartialEq)]
pub struct CombSpec {
    /// Material thickness (mm); the slots are this plus each change.
    pub t: f64,
    /// Smallest and largest change, and the step (mm).
    pub from: f64, pub to: f64, pub step: f64,
    /// How deep the slots are and how wide the teeth between them (mm).
    pub depth: f64, pub tooth: f64,
}
impl Default for CombSpec { fn default() -> Self { CombSpec { t: 3.0, from: -0.3, to: 0.1, step: 0.05, depth: 12.0, tooth: 6.0 } } }

/// The comb's outline (mm, from (0, 0)) and its labels (the change for each slot, as single strokes).
pub fn comb(s: &CombSpec) -> Result<(Vec<Pt>, Vec<(Vec<Pt>, bool)>), String> {
    if !(0.2..=50.0).contains(&s.t) { return Err("The material thickness must be between 0.2 and 50 mm.\n\nHow to fix it: measure the sheet and type its thickness.".into()); }
    if s.step < 0.01 || s.to < s.from { return Err("The step must be at least 0.01 mm, and the largest change at least the smallest.\n\nHow to fix it: for example from -0.30 to +0.10 in steps of 0.05.".into()); }
    let n = ((s.to - s.from) / s.step + 1e-6).floor() as usize + 1;
    if n > 40 { return Err("That makes more than 40 slots.\n\nHow to fix it: use a bigger step or a smaller range.".into()); }
    if s.t + s.from < 0.1 { return Err("The narrowest slot would be thinner than 0.1 mm.\n\nHow to fix it: make the smallest change closer to 0.".into()); }
    if s.depth < 2.0 || s.tooth < 2.0 { return Err("The slot depth and tooth width must be at least 2 mm.".into()); }
    let base = 14.0;
    let top = base + s.depth;
    let mut prof = vec![(0.0, top)];
    let mut x = s.tooth;
    let mut labels = vec![];
    for i in 0..n {
        let dw = s.from + s.step * i as f64;
        let w = s.t + dw;
        prof.extend([(x, top), (x, base), (x + w, base), (x + w, top)]);
        // The label reads upwards under the slot.
        let txt = format!("{}{:.2}", if dw >= -1e-9 { "+" } else { "-" }, dw.abs());
        let cx = x + w / 2.0;
        for (l, open) in crate::single_line::layout(&txt, 3.0, 0.2, 0.0, false, 1) {
            labels.push((l.into_iter().map(|p| (cx + 1.05 - p.1, base / 2.0 + p.0)).collect(), open));
        }
        x += w + s.tooth;
    }
    prof.push((x, top));
    let mut v = vec![(0.0, 0.0), (x, 0.0)];
    v.extend(prof.into_iter().rev());
    Ok((tidy(v), labels))
}

// ---------------------------------------------------------------- jigsaw puzzle

#[derive(Clone, Debug, PartialEq)]
pub struct JigSpec {
    pub w: f64, pub h: f64,
    pub cols: usize, pub rows: usize,
    /// Knob size, as a share of a piece's side (0.1 to 0.3).
    pub tab: f64,
    /// How much the knobs vary (0 all alike, 1 a lot).
    pub jitter: f64,
    /// Change for a different puzzle with the same pieces.
    pub seed: u32,
}
impl Default for JigSpec { fn default() -> Self { JigSpec { w: 200.0, h: 150.0, cols: 6, rows: 4, tab: 0.22, jitter: 0.5, seed: 1 } } }

/// A smooth line through the points (each piece a curve whose ends point towards the neighbouring points).
fn smooth(p: &[Pt]) -> Vec<Pt> {
    let mut out = vec![p[0]];
    for i in 0..p.len() - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let (pa, pb) = (p[i.saturating_sub(1)], p[(i + 2).min(p.len() - 1)]);
        let (ta, tb) = (((b.0 - pa.0) / 6.0, (b.1 - pa.1) / 6.0), ((pb.0 - a.0) / 6.0, (pb.1 - a.1) / 6.0));
        geom::cubic(a, (a.0 + ta.0, a.1 + ta.1), (b.0 - tb.0, b.1 - tb.1), b, 0.002, &mut out);
    }
    out
}

/// The puzzle's lines (mm, from (0, 0)): the border, then each cut across and up, with a knob on every inner side.
pub fn jigsaw(s: &JigSpec) -> Result<Vec<(Vec<Pt>, bool)>, String> {
    if !(1..=60).contains(&s.cols) || !(1..=60).contains(&s.rows) || s.cols * s.rows < 2 { return Err("Choose 1 to 60 pieces across and up (at least 2 pieces in all).".into()); }
    if s.w < 10.0 || s.h < 10.0 || s.w > 2000.0 || s.h > 2000.0 { return Err("The puzzle must be between 10 and 2000 mm each way.".into()); }
    let (cw, ch) = (s.w / s.cols as f64, s.h / s.rows as f64);
    if cw.min(ch) < 6.0 { return Err("The pieces would be smaller than 6 mm.\n\nHow to fix it: use fewer pieces or a bigger puzzle.".into()); }
    if cw.max(ch) > 3.0 * cw.min(ch) { return Err("The pieces would be more than 3 times as long as they are wide, so the knobs would not fit.\n\nHow to fix it: change the number of pieces across or up.".into()); }
    let tab = s.tab.clamp(0.1, 0.3);
    let jit = s.jitter.clamp(0.0, 1.0);
    let mut seed = (s.seed as u64).wrapping_mul(0x9E3779B97F4A7C15) | 1;
    let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; (seed >> 11) as f64 / (1u64 << 53) as f64 };
    // One side from a to b with a knob to the left (flip: right), sized by the shorter side of the piece.
    let mut side = |a: Pt, b: Pt, size: f64, out: &mut Vec<Pt>| {
        let len = geom::d(a, b);
        let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let sign = if rnd() < 0.5 { 1.0 } else { -1.0 };
        let k = size / len;
        let c = 0.5 + (rnd() - 0.5) * 0.12 * jit;
        let r = tab * 0.62 * k * (1.0 + (rnd() - 0.5) * 0.25 * jit);
        let neck = r * 0.55;
        let hc = 0.04 * k + 0.77 * r + 0.02 * k;
        let mut u: Vec<Pt> = vec![(0.0, 0.0), (c - r * 2.2, 0.0), (c - neck, 0.015 * k)];
        for i in 0..=14 { let ang = (230.0 - i as f64 * 20.0f64).to_radians(); u.push((c + r * ang.cos(), hc + r * ang.sin())); }
        u.extend([(c + neck, 0.015 * k), (c + r * 2.2, 0.0), (1.0, 0.0)]);
        let pts = smooth(&u);
        for (i, p) in pts.into_iter().enumerate() {
            if i == 0 && !out.is_empty() { continue; }
            out.push((a.0 + (ux * p.0 - uy * p.1 * sign) * len, a.1 + (uy * p.0 + ux * p.1 * sign) * len));
        }
    };
    let size = cw.min(ch);
    let mut lines = vec![(vec![(0.0, 0.0), (s.w, 0.0), (s.w, s.h), (0.0, s.h)], true)];
    for i in 1..s.cols {
        let x = cw * i as f64;
        let mut v = vec![];
        for j in 0..s.rows { side((x, ch * j as f64), (x, ch * (j + 1) as f64), size, &mut v); }
        lines.push((v, false));
    }
    for j in 1..s.rows {
        let y = ch * j as f64;
        let mut v = vec![];
        for i in 0..s.cols { side((cw * i as f64, y), (cw * (i + 1) as f64, y), size, &mut v); }
        lines.push((v, false));
    }
    Ok(lines)
}

// ---------------------------------------------------------------- the Makers window

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab { #[default] Box, Hinge, Comb, Jigsaw, Stencil }

#[derive(Clone, Debug, Default)]
pub struct Makers {
    pub open: bool,
    pub tab: Tab,
    pub bx: BoxSpec,
    pub hinge: HingeSpec,
    pub comb: CombSpec,
    pub jig: JigSpec,
    /// Stencil bridge width (mm) and direction (true: left to right).
    pub bridge: f64,
    pub bridge_across: bool,
    /// The layer the comb's labels go on (they must not be cut).
    pub label_layer: Option<usize>,
}

impl App {
    pub(super) fn open_maker(&mut self, t: Tab) {
        self.makers.open = true;
        self.makers.tab = t;
        if self.makers.bridge <= 0.0 { self.makers.bridge = 1.0; }
    }

    /// Adds finished shapes as one step (one Undo takes them all away), grouped, centred on the middle of the view.
    fn add_made(&mut self, mut shapes: Vec<(Kind, usize)>, centre: bool) {
        if shapes.is_empty() { return; }
        let b = shapes.iter().map(|(k, _)| Obj { kind: k.clone(), at: ID, layer: 0, group: None, locked: false, opts: Default::default() }.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let at = if centre { let (x, y) = self.free_spot(b); [1.0, 0.0, 0.0, 1.0, x - (b[0] + b[2]) / 2.0, y - (b[1] + b[3]) / 2.0] } else { ID };
        self.ed.keep();
        let g = (shapes.len() > 1).then(|| self.ed.next_group());
        let first = self.ed.doc.objs.len();
        for (kind, layer) in shapes.drain(..) { self.ed.doc.objs.push(Obj { kind, at, layer, group: g, locked: false, opts: Default::default() }); }
        self.ed.sel = (first..self.ed.doc.objs.len()).collect();
    }

    /// Where to put the middle of new pieces of size `b`: the view centre if that is clear, otherwise the clear spot
    /// on the bed nearest to it (3 mm from everything), so new pieces never land on top of the design.
    fn free_spot(&self, b: [f64; 4]) -> (f64, f64) {
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let taken: Vec<[f64; 4]> = self.ed.doc.objs.iter().map(|o| o.bounds()).filter(|r| r[0].is_finite() && r[2] >= r[0]).collect();
        let gap = 3.0;
        let clear = |x: f64, y: f64| taken.iter().all(|r| x + w / 2.0 + gap <= r[0] || x - w / 2.0 - gap >= r[2] || y + h / 2.0 + gap <= r[1] || y - h / 2.0 - gap >= r[3]);
        let c = self.center;
        if clear(c.0, c.1) { return c; }
        let bed = self.bed_size();
        let mut best: Option<((f64, f64), f64)> = None;
        let step = 5.0;
        let mut y = h / 2.0;
        while y <= bed.1 - h / 2.0 {
            let mut x = w / 2.0;
            while x <= bed.0 - w / 2.0 {
                let d = (x - c.0).powi(2) + (y - c.1).powi(2);
                if best.is_none_or(|b| d < b.1) && clear(x, y) { best = Some(((x, y), d)); }
                x += step;
            }
            y += step;
        }
        best.map(|b| b.0).unwrap_or(c)
    }
    /// The one selected closed shape's outlines, in bed millimetres.
    fn one_closed(&self) -> Option<Vec<Vec<Pt>>> {
        let [i] = self.ed.sel[..] else { return None };
        let r: Vec<Vec<Pt>> = self.ed.doc.objs.get(i)?.outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts).collect();
        (!r.is_empty()).then_some(r)
    }

    pub(super) fn makers_window(&mut self, ctx: &egui::Context) {
        if !self.makers.open { return; }
        let mut open = true;
        let mut m = std::mem::take(&mut self.makers);
        let mut made: Option<Result<(Vec<(Kind, usize)>, bool), String>> = None;
        let mut bridges = false;
        egui::Window::new("Makers").open(&mut open).default_width(400.0).resizable(true).default_pos(ctx.content_rect().center_top() + Vec2::new(-200.0, 110.0)).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (t, n) in [(Tab::Box, "Box"), (Tab::Hinge, "Living hinge"), (Tab::Comb, "Kerf test comb"), (Tab::Jigsaw, "Jigsaw puzzle"), (Tab::Stencil, "Stencil bridges")] { ui.selectable_value(&mut m.tab, t, n); }
            });
            ui.separator();
            let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| { ui.label(label); ui.add(egui::DragValue::new(v).range(lo..=hi).speed(0.1).max_decimals(3).suffix(" mm")).on_hover_text(tip); };
            match m.tab {
                Tab::Box => {
                    ui.label("A box that slots together with finger joints. Cut the pieces, then push them together (a little glue makes it permanent).");
                    egui::Grid::new("box").num_columns(2).show(ui, |ui| {
                        mm(ui, "Width", &mut m.bx.w, 5.0, 2000.0, "Left to right."); ui.end_row();
                        mm(ui, "Depth", &mut m.bx.d, 5.0, 2000.0, "Front to back."); ui.end_row();
                        mm(ui, "Height", &mut m.bx.h, 5.0, 2000.0, "Bottom to top."); ui.end_row();
                        ui.label("Sizes are"); ui.horizontal(|ui| { ui.radio_value(&mut m.bx.inside, true, "inside").on_hover_text("What fits in the box."); ui.radio_value(&mut m.bx.inside, false, "outside"); }); ui.end_row();
                        mm(ui, "Thickness", &mut m.bx.t, 0.2, 50.0, "Measure the sheet: plywood is often a little thinner than it says."); ui.end_row();
                        mm(ui, "Finger width", &mut m.bx.finger, 1.0, 500.0, "About how wide each finger is. Each side gets an odd number of equal fingers."); ui.end_row();
                        mm(ui, "Kerf", &mut m.bx.kerf, 0.0, 1.0, "How wide the laser cuts. Pieces are made this much bigger in all, so joints are snug. Find it with the Kerf test comb."); ui.end_row();
                        ui.label(""); ui.checkbox(&mut m.bx.open_top, "No lid (open top)"); ui.end_row();
                    });
                    match box_panels(&m.bx) {
                        Ok(p) => { let b = p.iter().map(|x| bounds_of(&x.1)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]); ui.weak(format!("{} pieces, {} × {} mm of material laid out.", p.len(), sketch::num((b[2] - b[0]).round()), sketch::num((b[3] - b[1]).round()))); }
                        Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 60), e); }
                    }
                    if ui.button("Make box").clicked() { made = Some(box_panels(&m.bx).map(|p| (p.into_iter().map(|(_, v)| (Kind::Path { pts: v, closed: true }, self.layer)).collect(), true))); }
                }
                Tab::Hinge => {
                    ui.label("Rows of short cuts that let a flat sheet bend (plywood and MDF bend best along the grain). Select a closed shape to fill it, or make a rectangle.");
                    let sel = self.one_closed();
                    egui::Grid::new("hinge").num_columns(2).show(ui, |ui| {
                        if sel.is_none() { mm(ui, "Width", &mut m.hinge.w, 5.0, 2000.0, "Of the hinge rectangle."); ui.end_row(); mm(ui, "Height", &mut m.hinge.h, 5.0, 2000.0, ""); ui.end_row(); }
                        mm(ui, "Cut length", &mut m.hinge.cut, 1.0, 500.0, "Longer cuts bend more easily but are weaker."); ui.end_row();
                        mm(ui, "Bridge", &mut m.hinge.bridge, 0.3, 50.0, "The uncut part between cuts, and the clear edge all round."); ui.end_row();
                        mm(ui, "Line spacing", &mut m.hinge.gap, 0.3, 50.0, "Closer lines bend more tightly. Do not go below about half the thickness."); ui.end_row();
                        ui.label("Cuts run"); ui.horizontal(|ui| { ui.radio_value(&mut m.hinge.across, false, "up and down"); ui.radio_value(&mut m.hinge.across, true, "across"); }); ui.end_row();
                    });
                    ui.weak(if sel.is_some() { "Fills the selected shape." } else { "Makes a rectangle with the hinge inside it." });
                    if ui.button("Make hinge").clicked() {
                        made = Some(match &sel {
                            Some(r) => hinge_lines(r, &m.hinge).map(|l| (vec![(Kind::Multi { paths: l.into_iter().map(|v| (v, false)).collect() }, self.layer)], false)),
                            None => { let rect = vec![(0.0, 0.0), (m.hinge.w, 0.0), (m.hinge.w, m.hinge.h), (0.0, m.hinge.h)]; hinge_lines(std::slice::from_ref(&rect), &m.hinge).map(|l| (vec![(Kind::Path { pts: rect.clone(), closed: true }, self.layer), (Kind::Multi { paths: l.into_iter().map(|v| (v, false)).collect() }, self.layer)], true)) }
                        });
                    }
                }
                Tab::Comb => {
                    ui.label("Cut this comb from the material, then push a scrap of the same material into each slot. The label under the snuggest slot is what to add to the thickness for press-fit joints; the kerf is about how much narrower that slot is.");
                    let layers = self.ed.doc.layers.len();
                    let lab = m.label_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers.max(1));
                    egui::Grid::new("comb").num_columns(2).show(ui, |ui| {
                        mm(ui, "Thickness", &mut m.comb.t, 0.2, 50.0, "The material's measured thickness."); ui.end_row();
                        mm(ui, "From", &mut m.comb.from, -5.0, 5.0, "The change for the narrowest slot."); ui.end_row();
                        mm(ui, "To", &mut m.comb.to, -5.0, 5.0, "The change for the widest slot."); ui.end_row();
                        mm(ui, "Step", &mut m.comb.step, 0.01, 1.0, ""); ui.end_row();
                        mm(ui, "Slot depth", &mut m.comb.depth, 2.0, 100.0, ""); ui.end_row();
                        mm(ui, "Tooth width", &mut m.comb.tooth, 2.0, 100.0, "The material between slots."); ui.end_row();
                        ui.label("Labels on layer");
                        let mut l = lab;
                        egui::ComboBox::from_id_salt("comb labels").selected_text(format!("{}", l + 1)).show_ui(ui, |ui| for k in 0..layers { ui.selectable_value(&mut l, k, format!("{}", k + 1)); });
                        m.label_layer = Some(l);
                        ui.end_row();
                    });
                    let lab = m.label_layer.filter(|&l| l < layers).unwrap_or(0);
                    if lab == self.layer { ui.colored_label(Color32::from_rgb(230, 120, 60), "The labels are on the same layer as the comb, so they would be cut right through.\n\nHow to fix it: choose another layer for the labels, set up to engrave lightly."); }
                    if ui.button("Make comb").clicked() {
                        made = Some(comb(&m.comb).map(|(o, l)| (vec![(Kind::Path { pts: o, closed: true }, self.layer), (Kind::Multi { paths: l }, lab)], true)));
                    }
                }
                Tab::Jigsaw => {
                    ui.label("A jigsaw puzzle: put a picture or engraving on the same spot, and cut these lines last.");
                    egui::Grid::new("jig").num_columns(2).show(ui, |ui| {
                        mm(ui, "Width", &mut m.jig.w, 10.0, 2000.0, ""); ui.end_row();
                        mm(ui, "Height", &mut m.jig.h, 10.0, 2000.0, ""); ui.end_row();
                        ui.label("Pieces across"); ui.add(egui::DragValue::new(&mut m.jig.cols).range(1..=60)); ui.end_row();
                        ui.label("Pieces up"); ui.add(egui::DragValue::new(&mut m.jig.rows).range(1..=60)); ui.end_row();
                        ui.label("Knob size"); ui.add(egui::Slider::new(&mut m.jig.tab, 0.1..=0.3)); ui.end_row();
                        ui.label("Variety"); ui.add(egui::Slider::new(&mut m.jig.jitter, 0.0..=1.0)).on_hover_text("How much the knobs differ from piece to piece."); ui.end_row();
                        ui.label("Pattern number"); ui.add(egui::DragValue::new(&mut m.jig.seed).range(1..=99999)).on_hover_text("Change this for a different puzzle with the same pieces."); ui.end_row();
                    });
                    if ui.button("Make puzzle").clicked() { made = Some(jigsaw(&m.jig).map(|l| (vec![(Kind::Multi { paths: l }, self.layer)], true))); }
                }
                Tab::Stencil => {
                    ui.label("Stencil bridges: strips left uncut so the middles of letters like O, A and B stay attached when the stencil is cut. Select the shapes or text, then press the button.");
                    egui::Grid::new("stencil").num_columns(2).show(ui, |ui| {
                        mm(ui, "Bridge width", &mut m.bridge, 0.3, 20.0, "Wider bridges are stronger but show more."); ui.end_row();
                        ui.label("Bridges run"); ui.horizontal(|ui| { ui.radio_value(&mut m.bridge_across, false, "up and down"); ui.radio_value(&mut m.bridge_across, true, "across"); }); ui.end_row();
                    });
                    if ui.add_enabled(!self.ed.sel.is_empty(), egui::Button::new("Add bridges to the selection")).on_disabled_hover_text("Select the shapes or text first.").clicked() { bridges = true; }
                }
            }
        });
        if !open { m.open = false; }
        let (w, across) = (m.bridge, m.bridge_across);
        self.makers = m;
        match made {
            Some(Ok((shapes, centre))) => self.add_made(shapes, centre),
            Some(Err(e)) => self.message = Some(e),
            None => {}
        }
        if bridges {
            match self.ed.stencil_bridges(w, across) {
                Ok(n) => self.message = Some(format!("Added {n} bridge(s).")),
                Err(e) => self.message = Some(e),
            }
        }
    }
}
