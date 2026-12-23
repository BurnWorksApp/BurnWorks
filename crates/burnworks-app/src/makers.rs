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

/// Points along an arc round `c` from angle `a0` to `a1` (radians, either way), both ends included, close enough
/// that no chord strays more than 0.02 mm from the true arc.
fn arc(c: Pt, r: f64, a0: f64, a1: f64, out: &mut Vec<Pt>) {
    let step = 2.0 * (1.0 - (0.02 / r.max(1e-9)).min(0.5)).acos();
    let n = ((a1 - a0).abs() / step).ceil().clamp(1.0, 400.0) as usize;
    for i in 0..=n { let a = a0 + (a1 - a0) * i as f64 / n as f64; out.push((c.0 + r * a.cos(), c.1 + r * a.sin())); }
}

/// The nearest point to `c` on an open line: (distance, point, index of the piece it is on).
fn nearest_on(line: &[Pt], c: Pt) -> (f64, Pt, usize) {
    let mut best = (f64::MAX, line[0], 0);
    for i in 0..line.len().saturating_sub(1) {
        let (a, b) = (line[i], line[i + 1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((c.0 - a.0) * dx + (c.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let p = (a.0 + dx * t, a.1 + dy * t);
        let d = geom::d(p, c);
        if d < best.0 { best = (d, p, i); }
    }
    best
}

/// The shortest distance from `c` to a closed outline.
fn dist_to_ring(ring: &[Pt], c: Pt) -> f64 {
    let mut closed = ring.to_vec();
    closed.push(ring[0]);
    nearest_on(&closed, c).0
}

fn circle(c: Pt, d: f64) -> Vec<Pt> { geom::ellipse(c.0, c.1, d / 2.0, d / 2.0, 0.01).pts }

// ---------------------------------------------------------------- keychain

/// Where a keychain's ring goes: at the left end of the name, or above it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RingAt { #[default] Left, Top }

#[derive(Clone, Debug, PartialEq)]
pub struct KeySpec {
    pub text: String, pub text_h: f64,
    /// Empty: the font Text uses now.
    pub font: String,
    /// How far the cut outline is from the letters (mm).
    pub border: f64,
    /// The key ring's hole (diameter) and the wood left round it (mm).
    pub hole_d: f64, pub wall: f64,
    pub ring: RingAt,
}
impl Default for KeySpec {
    fn default() -> Self { KeySpec { text: "Ben".into(), text_h: 18.0, font: String::new(), border: 3.0, hole_d: 5.0, wall: 3.0, ring: RingAt::Left } }
}

/// The rings among `rings` that are not inside another one (the outside edges).
fn outer_rings(rings: &[Vec<Pt>]) -> Vec<Vec<Pt>> {
    let refs: Vec<&Vec<Pt>> = rings.iter().collect();
    (0..rings.len()).filter(|&i| rings[i].len() > 2 && geom::depth(&refs, i) == 0).map(|i| rings[i].clone()).collect()
}

/// A keychain from the letter outlines `letters` (centred on 0, 0): one cut outline round the whole name with a ring
/// for the key ring, and the ring's hole. The letters themselves are engraved.
pub fn keychain(s: &KeySpec, letters: &[(Vec<Pt>, bool)]) -> Result<SignParts, String> {
    use burnworks_job::shapeops::{self, Corner};
    let text: Vec<Vec<Pt>> = letters.iter().filter(|(p, c)| *c && p.len() > 2).map(|(p, _)| p.clone()).collect();
    if text.is_empty() { return Err("Type a name for the keychain.".into()); }
    if !(0.5..=50.0).contains(&s.border) { return Err("The border must be 0.5 to 50 mm.\n\nHow to fix it: change Border (3 mm suits most names).".into()); }
    if !(1.0..=30.0).contains(&s.hole_d) || !(1.0..=30.0).contains(&s.wall) { return Err("The ring's hole and wall must each be 1 to 30 mm.".into()); }
    let welded = shapeops::weld_letters(&text);
    let body = outer_rings(&shapeops::offset(&welded, s.border, Corner::Round));
    if body.len() != 1 { return Err("The letters are too far apart to make one piece.\n\nHow to fix it: make Border bigger, or the letters closer together.".into()); }
    let b = bounds_of(&body[0]);
    let big = s.hole_d / 2.0 + s.wall;
    // The ring's middle: half outside the body, then further out until the hole is clear of every letter.
    let clear = |c: Pt| text.iter().all(|r| !geom::inside(r, c) && dist_to_ring(r, c) >= s.hole_d / 2.0 + 1.0);
    let (mut c, step) = match s.ring { RingAt::Left => ((b[0], (b[1] + b[3]) / 2.0), (-0.5, 0.0)), RingAt::Top => (((b[0] + b[2]) / 2.0, b[3]), (0.0, 0.5)) };
    let mut tries = 0;
    while !clear(c) { c = (c.0 + step.0, c.1 + step.1); tries += 1; if tries > 400 { return Err("The ring could not be placed clear of the letters.".into()); } }
    let ring = circle(c, big * 2.0);
    let outline = outer_rings(&shapeops::union_all(&[body.clone(), vec![ring]]));
    let [outline] = &outline[..] else { return Err("The ring did not join the keychain.\n\nHow to fix it: make Ring wall bigger.".into()) };
    Ok(SignParts { outline: tidy(outline.clone()), holes: vec![circle(c, s.hole_d)], border: vec![], text_at: (0.0, 0.0) })
}

// ---------------------------------------------------------------- ornament

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OrnShape { #[default] Bauble, Star, Tree, Heart }

#[derive(Clone, Debug, PartialEq)]
pub struct OrnSpec {
    pub shape: OrnShape,
    /// Height from the bottom to the top of the shape (mm).
    pub size: f64,
    /// The hanging hole's diameter (mm).
    pub hole_d: f64,
    /// An engraved line this far in from the edge (mm); 0 for none.
    pub border: f64,
    pub text: String, pub text_h: f64,
    /// Empty: the font Text uses now.
    pub font: String,
}
impl Default for OrnSpec {
    fn default() -> Self { OrnSpec { shape: OrnShape::Bauble, size: 80.0, hole_d: 4.0, border: 3.0, text: "2026".into(), text_h: 12.0, font: String::new() } }
}

/// A Christmas ornament: the cut outline and hanging hole, an engraved border line, and where the text's middle goes.
pub fn ornament(s: &OrnSpec) -> Result<SignParts, String> {
    use burnworks_job::shapeops;
    use std::f64::consts::{PI, TAU};
    if !(20.0..=1000.0).contains(&s.size) { return Err("The ornament must be 20 to 1000 mm tall.\n\nHow to fix it: change Size.".into()); }
    if !(1.0..=30.0).contains(&s.hole_d) { return Err("The hanging hole must be 1 to 30 mm across.".into()); }
    if s.border < 0.0 { return Err("The border cannot be less than 0.\n\nHow to fix it: type 0 for no border line.".into()); }
    let h = s.size;
    let poly = |v: Vec<Pt>| vec![v];
    // Each shape: its outline (bottom at -h/2, top at h/2), where the hole goes, and the middle for the text.
    let (outline, hole, text_at): (Vec<Pt>, Pt, Pt) = match s.shape {
        OrnShape::Bauble => {
            // A ball with a cap on top; the hole goes through the cap.
            let r = h * 0.42;
            let cy = -h / 2.0 + r;
            let (cw, ch) = (h * 0.26, h - 2.0 * r);
            let cap = vec![(-cw / 2.0, cy + r - ch * 0.5), (cw / 2.0, cy + r - ch * 0.5), (cw / 2.0, h / 2.0), (-cw / 2.0, h / 2.0)];
            let joined = outer_rings(&shapeops::union_all(&[poly(circle((0.0, cy), 2.0 * r)), poly(cap)]));
            let [o] = &joined[..] else { return Err("The bauble could not be made.".into()) };
            (o.clone(), (0.0, h / 2.0 - ch * 0.45), (0.0, cy))
        }
        OrnShape::Star => {
            // Five points, the top one straight up; the corners slightly rounded so they do not burn away.
            let (ro, ri) = (h / (1.0 + (PI / 5.0).cos()), h / (1.0 + (PI / 5.0).cos()) * 0.45);
            let cy = h / 2.0 - ro;
            let v: Vec<Pt> = (0..10).map(|k| { let a = PI / 2.0 + k as f64 * TAU / 10.0; let r = if k % 2 == 0 { ro } else { ri }; (r * a.cos(), cy + r * a.sin()) }).collect();
            let (v, _) = crate::corners::shape_corners(&v, true, h * 0.02, crate::corners::Style::Round);
            (v, (0.0, h / 2.0 - s.hole_d * 2.4), (0.0, cy))
        }
        OrnShape::Tree => {
            // Three tiers and a trunk.
            let w = h * 0.8;
            let trunk = vec![(-h * 0.07, -h / 2.0), (h * 0.07, -h / 2.0), (h * 0.07, -h * 0.38), (-h * 0.07, -h * 0.38)];
            let tier = |base: f64, top: f64, half: f64| vec![(-half, base), (half, base), (0.0, top)];
            let parts = [poly(trunk), poly(tier(-h * 0.4, h * 0.05, w / 2.0)), poly(tier(-h * 0.12, h * 0.3, w * 0.4)), poly(tier(h * 0.12, h / 2.0, w * 0.3))];
            let joined = outer_rings(&shapeops::union_all(&parts));
            let [o] = &joined[..] else { return Err("The tree could not be made.".into()) };
            let (o, _) = crate::corners::shape_corners(o, true, h * 0.015, crate::corners::Style::Round);
            (o, (0.0, h / 2.0 - s.hole_d * 2.6), (0.0, -h * 0.2))
        }
        OrnShape::Heart => {
            // The classic heart curve, scaled to the size; the hole goes below the dip between the two halves.
            let raw: Vec<Pt> = (0..240).map(|k| { let t = k as f64 * TAU / 240.0; (16.0 * t.sin().powi(3), 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) }).collect();
            let b = bounds_of(&raw);
            let k = h / (b[3] - b[1]);
            let mid = (b[1] + b[3]) / 2.0;
            let v: Vec<Pt> = raw.iter().map(|q| (q.0 * k, (q.1 - mid) * k)).collect();
            let dip = (5.0 - mid) * k;
            (v, (0.0, dip - s.hole_d * 1.6), (0.0, -h * 0.05))
        }
    };
    // Rounded points make a shape a little shorter: scale it to exactly the size asked for, middle at 0.
    let b = bounds_of(&outline);
    let (k, mid) = (h / (b[3] - b[1]).max(1e-9), (b[1] + b[3]) / 2.0);
    let fit = |q: Pt| (q.0 * k, (q.1 - mid) * k);
    let (outline, hole, text_at) = (tidy(outline.into_iter().map(fit).collect()), fit(hole), fit(text_at));
    let mut border = vec![];
    if s.border > 0.0 {
        border = geom::offset(std::slice::from_ref(&outline), -s.border);
        if border.is_empty() { return Err("The border line is so far in that nothing is left.\n\nHow to fix it: make Border smaller.".into()); }
    }
    // The hanging hole: the highest spot on the middle line, from the shape's suggestion down, where it is clear
    // of the edge (1 mm) and of the border line (0.5 mm).
    let r = s.hole_d / 2.0;
    let fits = |c: Pt| geom::inside(&outline, c) && dist_to_ring(&outline, c) >= r + 1.0 && border.iter().all(|b| dist_to_ring(b, c) >= r + 0.5);
    // From a little above the suggestion (rounded points leave room) down to well below it.
    let (top, low) = ((hole.1 + h * 0.15).min(h / 2.0), hole.1 - h * 0.35);
    let steps = ((top - low) / 0.25).ceil() as usize;
    let Some(hole) = (0..=steps).map(|k| (0.0, top - k as f64 * 0.25)).find(|&c| fits(c)) else {
        return Err("The hanging hole does not fit inside the ornament.\n\nHow to fix it: make Hole size or Border smaller, or the ornament bigger.".into());
    };
    Ok(SignParts { outline, holes: vec![circle(hole, s.hole_d)], border, text_at })
}

// ---------------------------------------------------------------- spur gear

/// How a gear is made lighter: not at all, a ring of round holes, or spokes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lighten { #[default] None, Holes, Spokes }

#[derive(Clone, Debug, PartialEq)]
pub struct GearSpec {
    pub teeth: usize,
    /// Module (mm): the pitch diameter divided by the number of teeth. The circular pitch is π times this.
    pub module: f64,
    /// Pressure angle in degrees: 14.5, 20 (the usual one) or 25.
    pub angle: f64,
    /// Diameter of the shaft hole (mm); 0 for none.
    pub bore: f64,
    pub lighten: Lighten,
    /// How many holes or spokes, the diameter of the solid middle round the shaft (mm), and each spoke's width (mm).
    pub count: usize, pub hub: f64, pub spoke: f64,
}
impl Default for GearSpec { fn default() -> Self { GearSpec { teeth: 24, module: 2.0, angle: 20.0, bore: 5.0, lighten: Lighten::None, count: 5, hub: 16.0, spoke: 5.0 } } }

/// A gear's main circles (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearSizes { pub pitch_d: f64, pub outer_d: f64, pub root_d: f64, pub base_d: f64 }

/// Standard full-depth teeth: one module above the pitch circle, 1.25 modules below it.
pub fn gear_sizes(s: &GearSpec) -> GearSizes {
    let (z, m) = (s.teeth as f64, s.module);
    GearSizes { pitch_d: m * z, outer_d: m * (z + 2.0), root_d: m * (z - 2.5), base_d: m * z * s.angle.to_radians().cos() }
}

/// The involute function: how far round an involute has turned when its pressure angle is `a`.
fn inv(a: f64) -> f64 { a.tan() - a }

/// The gear's outline (mm, centred on (0, 0), anticlockwise) and its holes (shaft hole, then lightening holes).
/// Each tooth side is an involute of the base circle (straight down to the root below the base circle), joined to the
/// root circle by a round fillet.
pub fn gear(s: &GearSpec) -> Result<(Vec<Pt>, Vec<Vec<Pt>>), String> {
    use std::f64::consts::PI;
    let z = s.teeth;
    if !(6..=200).contains(&z) { return Err("A gear needs 6 to 200 teeth.\n\nHow to fix it: change Teeth. Fewer than 6 teeth cannot turn smoothly.".into()); }
    let m = s.module;
    if !(0.3..=20.0).contains(&m) { return Err("The module must be between 0.3 and 20 mm.\n\nHow to fix it: 1 to 3 mm suits most laser-cut gears. (The module is the pitch diameter divided by the number of teeth.)".into()); }
    if !(10.0..=30.0).contains(&s.angle) { return Err("The pressure angle must be 14.5, 20 or 25 degrees.\n\nHow to fix it: choose 20, unless the gear must mesh with one that uses another angle.".into()); }
    let g = gear_sizes(s);
    if g.outer_d > 2000.0 { return Err(format!("The gear would be {} mm across, more than 2000 mm.\n\nHow to fix it: use fewer teeth or a smaller module.", sketch::num(g.outer_d.round()))); }
    let zf = z as f64;
    let a = s.angle.to_radians();
    let (ra, rf, rb) = (g.outer_d / 2.0, g.root_d / 2.0, g.base_d / 2.0);
    // Half a tooth's angle at radius rho: π/2z at the pitch circle, narrowing along the involute.
    let psi = |rho: f64| { let p = PI / (2.0 * zf) + inv(a); if rho > rb { p - inv((rb / rho).acos()) } else { p } };
    if psi(ra) * ra < 0.05 * m { return Err("The teeth would come to a sharp point.\n\nHow to fix it: use more teeth or a smaller pressure angle.".into()); }
    let half_gap = PI / zf;
    // The lower tooth side (below the x axis), from the tip down to the root.
    let r0 = rb.max(rf);
    let (t0, ta) = (((r0 / rb).powi(2) - 1.0).max(0.0).sqrt(), ((ra / rb).powi(2) - 1.0).sqrt());
    let mut flank: Vec<Pt> = vec![];
    for i in (0..=16).rev() {
        let t = t0 + (ta - t0) * i as f64 / 16.0;
        let rho = if i == 16 { ra } else { rb * (1.0 + t * t).sqrt() };
        let p = psi(rho);
        flank.push((rho * p.cos(), -rho * p.sin()));
    }
    if rb > rf { let p = psi(rb); flank.push((rf * p.cos(), -rf * p.sin())); }
    // The root fillet: a circle touching the root circle and the tooth side, as big as fits (up to 0.38 module).
    let (lo0, hi0) = (-half_gap, -psi(rf));
    let mut rho_f = 0.38 * m;
    let mut fillet: Option<(f64, Pt, Pt, usize)> = None;
    while rho_f > 0.02 * m {
        let rc = rf + rho_f;
        let at = |phi: f64| (rc * phi.cos(), rc * phi.sin());
        if nearest_on(&flank, at(lo0)).0 >= rho_f && nearest_on(&flank, at(hi0)).0 < rho_f {
            let (mut lo, mut hi) = (lo0, hi0);
            for _ in 0..60 { let mid = (lo + hi) / 2.0; if nearest_on(&flank, at(mid)).0 >= rho_f { lo = mid } else { hi = mid } }
            let (_, p, j) = nearest_on(&flank, at(lo));
            fillet = Some((lo, at(lo), p, j));
            break;
        }
        rho_f *= 0.8;
    }
    // Half a tooth going anticlockwise: from the middle of the gap below, along the root, round the fillet, up the side.
    let mut side: Vec<Pt> = vec![];
    match fillet {
        Some((phi, c, p, j)) => {
            arc((0.0, 0.0), rf, -half_gap, phi, &mut side);
            let (a0, mut a1) = ((-c.1).atan2(-c.0), (p.1 - c.1).atan2(p.0 - c.0));
            while a1 - a0 > PI { a1 -= 2.0 * PI; }
            while a1 - a0 < -PI { a1 += 2.0 * PI; }
            arc(c, rho_f, a0, a1, &mut side);
            side.pop();
            side.push(p);
            side.extend(flank[..=j].iter().rev());
        }
        None => { arc((0.0, 0.0), rf, -half_gap, hi0, &mut side); side.extend(flank.iter().rev().skip(1)); }
    }
    let mut tooth = side.clone();
    let mut tip = vec![];
    arc((0.0, 0.0), ra, -psi(ra), psi(ra), &mut tip);
    tooth.extend(&tip[1..tip.len() - 1]);
    tooth.extend(side.iter().rev().map(|p| (p.0, -p.1)));
    tooth.dedup_by(|p, q| geom::d(*p, *q) < 1e-9);
    tooth.pop();
    let mut out = Vec::with_capacity(tooth.len() * z);
    for k in 0..z {
        let (sn, cs) = (2.0 * half_gap * k as f64).sin_cos();
        out.extend(tooth.iter().map(|p| (p.0 * cs - p.1 * sn, p.0 * sn + p.1 * cs)));
    }
    // Holes.
    let mut holes = vec![];
    let rim = (2.0 * m).max(2.0);
    let r_out = rf - rim;
    if s.bore < 0.0 { return Err("The shaft hole cannot be smaller than 0.\n\nHow to fix it: type 0 for no hole.".into()); }
    if s.bore > 0.0 {
        if s.bore / 2.0 > r_out { return Err(format!("The shaft hole is too big for this gear.\n\nHow to fix it: make it at most {} mm, or use more teeth or a bigger module.", sketch::num((2.0 * r_out).max(0.0).floor()))); }
        holes.push(circle((0.0, 0.0), s.bore));
    }
    if s.lighten != Lighten::None {
        let n = s.count;
        if !(3..=12).contains(&n) { return Err("Choose 3 to 12 holes or spokes.".into()); }
        let r_in = s.hub / 2.0;
        if r_in < s.bore / 2.0 + 1.5 { return Err("The solid middle must be at least 3 mm wider than the shaft hole.\n\nHow to fix it: make Middle bigger.".into()); }
        if r_out - r_in < 3.0 { return Err(format!("There is no room for lightening holes: the solid middle reaches the teeth.\n\nHow to fix it: make Middle smaller than {} mm, or make the gear bigger.", sketch::num((2.0 * r_out - 6.0).max(0.0).floor()))); }
        let step = 2.0 * PI / n as f64;
        match s.lighten {
            Lighten::Holes => {
                let rm = (r_in + r_out) / 2.0;
                let d = (r_out - r_in).min(2.0 * rm * (step / 2.0).sin() - s.spoke.max(1.0));
                if d < 2.0 { return Err("The holes would be too small (under 2 mm).\n\nHow to fix it: use fewer holes, a smaller middle, or a bigger gear.".into()); }
                for k in 0..n { let t = step * (k as f64 + 0.5); holes.push(circle((rm * t.cos(), rm * t.sin()), d)); }
            }
            _ => {
                let w = s.spoke;
                if w < 1.0 { return Err("Spokes must be at least 1 mm wide.\n\nHow to fix it: make Spoke width bigger.".into()); }
                if w / 2.0 >= r_in { return Err("The spokes are wider than the solid middle.\n\nHow to fix it: make the spokes narrower or the middle bigger.".into()); }
                let (bi, bo) = ((w / 2.0 / r_in).asin(), (w / 2.0 / r_out).asin());
                if (step - 2.0 * bi) * r_in < 1.0 { return Err("The spokes are too wide for that many: there is no room between them.\n\nHow to fix it: use fewer or narrower spokes, or a bigger middle.".into()); }
                for k in 0..n {
                    let t = step * k as f64;
                    let mut v = vec![];
                    arc((0.0, 0.0), r_out, t + bo, t + step - bo, &mut v);
                    arc((0.0, 0.0), r_in, t + step - bi, t + bi, &mut v);
                    holes.push(v);
                }
            }
        }
    }
    Ok((out, holes))
}

// ---------------------------------------------------------------- sign / plaque

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SignShape { Rect, #[default] Rounded, Oval, Arch, Banner }

#[derive(Clone, Debug, PartialEq)]
pub struct SignSpec {
    pub shape: SignShape,
    pub w: f64, pub h: f64,
    /// Corner radius (rounded), arch height (arched top) or notch depth (banner ends), in mm.
    pub detail: f64,
    /// A border line this far in from the edge (mm); 0 for none.
    pub border: f64,
    /// 0, 2 or 4 mounting holes; their diameter, and how far their middles are from the edge (mm).
    pub holes: usize, pub hole_d: f64, pub hole_in: f64,
    pub text: String, pub text_h: f64,
    /// Empty: the font Text uses now.
    pub font: String,
}
impl Default for SignSpec {
    fn default() -> Self { SignSpec { shape: SignShape::Rounded, w: 160.0, h: 60.0, detail: 8.0, border: 4.0, holes: 2, hole_d: 4.0, hole_in: 8.0, text: "Welcome".into(), text_h: 20.0, font: String::new() } }
}

/// A sign's parts (mm): the outline and holes are cut; the border line and the text are engraved. The text's
/// middle goes at `text_at`.
#[derive(Clone, Debug, PartialEq)]
pub struct SignParts { pub outline: Vec<Pt>, pub holes: Vec<Vec<Pt>>, pub border: Vec<Vec<Pt>>, pub text_at: Pt }

pub fn sign(s: &SignSpec) -> Result<SignParts, String> {
    use std::f64::consts::PI;
    if !(10.0..=2000.0).contains(&s.w) || !(10.0..=2000.0).contains(&s.h) { return Err("The sign must be between 10 and 2000 mm each way.\n\nHow to fix it: change Width or Height.".into()); }
    let (hw, hh) = (s.w / 2.0, s.h / 2.0);
    let mut text_at = (0.0, 0.0);
    // Where the top edge is at x (for corner holes on an arched top).
    let mut top_at: Box<dyn Fn(f64) -> f64> = Box::new(move |_| hh);
    let mut hole_x = hw - s.hole_in;
    let outline: Vec<Pt> = match s.shape {
        SignShape::Rect => vec![(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)],
        SignShape::Rounded => {
            let r = s.detail.clamp(0.0, hw.min(hh));
            if r <= 0.0 { vec![(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)] } else {
                let mut v = vec![];
                for (c, a) in [((hw - r, -hh + r), -PI / 2.0), ((hw - r, hh - r), 0.0), ((-hw + r, hh - r), PI / 2.0), ((-hw + r, -hh + r), PI)] { arc(c, r, a, a + PI / 2.0, &mut v); }
                v
            }
        }
        SignShape::Oval => {
            // A multiple of 4 points, so the far left, right, top and bottom are hit exactly and the sign is its full size.
            let n = geom::ellipse(0.0, 0.0, hw, hh, 0.01).pts.len().div_ceil(4) * 4;
            (0..n).map(|i| { let a = i as f64 * std::f64::consts::TAU / n as f64; (hw * a.cos(), hh * a.sin()) }).collect()
        }
        SignShape::Arch => {
            let a = s.detail;
            if a <= 0.0 { return Err("The arch height must be more than 0.\n\nHow to fix it: type how far the top rises in the middle, or choose Rectangle.".into()); }
            if a > hw || a >= s.h - 5.0 { return Err(format!("The arch is too tall for this sign.\n\nHow to fix it: make Arch height at most {} mm (half the width, and 5 mm less than the height).", sketch::num(hw.min(s.h - 5.0).max(0.0).floor()))); }
            let rr = (a * a + hw * hw) / (2.0 * a);
            let cy = hh - rr;
            let a0 = (hh - a - cy).atan2(hw);
            let mut v = vec![(-hw, -hh), (hw, -hh)];
            // In two halves, so the top of the arch is a point and the sign is its full height.
            arc((0.0, cy), rr, a0, PI / 2.0, &mut v);
            arc((0.0, cy), rr, PI / 2.0, PI - a0, &mut v);
            text_at = (0.0, -a / 4.0);
            top_at = Box::new(move |x: f64| cy + (rr * rr - x * x).max(0.0).sqrt());
            v
        }
        SignShape::Banner => {
            let n = s.detail;
            if n <= 0.0 || n > hw - 5.0 { return Err(format!("The notch depth must be between 0 and {} mm for this width.\n\nHow to fix it: change Notch depth.", sketch::num((hw - 5.0).max(0.0).floor()))); }
            hole_x = hw - n - s.hole_in;
            vec![(-hw, -hh), (hw, -hh), (hw - n, 0.0), (hw, hh), (-hw, hh), (-hw + n, 0.0)]
        }
    };
    let outline = tidy(outline);
    let mut border = vec![];
    if s.border < 0.0 { return Err("The border cannot be less than 0.\n\nHow to fix it: type 0 for no border line.".into()); }
    if s.border > 0.0 {
        border = geom::offset(std::slice::from_ref(&outline), -s.border);
        if border.is_empty() { return Err("The border line is so far in that nothing is left.\n\nHow to fix it: make Border smaller.".into()); }
    }
    let mut holes = vec![];
    if ![0, 2, 4].contains(&s.holes) { return Err("Choose 0, 2 or 4 mounting holes.".into()); }
    if s.holes > 0 {
        if !(1.0..=50.0).contains(&s.hole_d) { return Err("The holes must be 1 to 50 mm across.\n\nHow to fix it: change Hole size (4 mm suits most small screws).".into()); }
        let centres: Vec<Pt> = if s.holes == 2 { vec![(-hole_x, 0.0), (hole_x, 0.0)] } else {
            let (yb, yt) = (-hh + s.hole_in, top_at(hole_x) - s.hole_in);
            vec![(-hole_x, yb), (hole_x, yb), (hole_x, yt), (-hole_x, yt)]
        };
        let r = s.hole_d / 2.0;
        for (i, &c) in centres.iter().enumerate() {
            let fits = geom::inside(&outline, c) && dist_to_ring(&outline, c) >= r + 1.0 && centres[..i].iter().all(|q| geom::d(*q, c) >= s.hole_d + 1.0);
            if !fits { return Err(format!("The mounting holes do not fit inside the sign{}.\n\nHow to fix it: make them smaller, change Hole inset, or use {} holes.", if s.shape == SignShape::Oval && s.holes == 4 { " (an oval has no corners)" } else { "" }, if s.holes == 4 { "2" } else { "no" })); }
            holes.push(circle(c, s.hole_d));
        }
    }
    Ok(SignParts { outline, holes, border, text_at })
}

/// A friendly warning when the sign's text will not fit inside it (or inside its border). None when it fits.
pub fn sign_text_warning(s: &SignSpec, text: &[(Vec<Pt>, bool)]) -> Option<String> {
    if text.is_empty() { return None; }
    let b = text.iter().map(|l| bounds_of(&l.0)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let notch = if s.shape == SignShape::Banner { 2.0 * s.detail } else { 0.0 };
    let holes = if s.holes > 0 { 2.0 * (s.hole_in + s.hole_d / 2.0) } else { 0.0 };
    let room_w = s.w - 2.0 * s.border.max(0.0) - notch.max(holes) - 4.0;
    let room_h = s.h - 2.0 * s.border.max(0.0) - 4.0;
    let (tw, th) = (b[2] - b[0], b[3] - b[1]);
    if tw > room_w || th > room_h {
        Some(format!("The text ({} × {} mm) is bigger than the room on the sign (about {} × {} mm).\n\nHow to fix it: make Text height smaller, shorten the text, or make the sign bigger.", sketch::num(tw.round()), sketch::num(th.round()), sketch::num(room_w.max(0.0).floor()), sketch::num(room_h.max(0.0).floor())))
    } else { None }
}

// ---------------------------------------------------------------- packaging (folding carton dielines)

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PackStyle { #[default] Tuck, Tray, TrayLid }

#[derive(Clone, Debug, PartialEq)]
pub struct PackSpec {
    pub style: PackStyle,
    /// Inside sizes (mm): length (front, left to right), width (side, front to back) and depth (height).
    pub l: f64, pub w: f64, pub d: f64,
    /// Card thickness (mm).
    pub t: f64,
    /// How deep the lid is (tray with lid), mm.
    pub lid_d: f64,
}
impl Default for PackSpec { fn default() -> Self { PackSpec { style: PackStyle::Tuck, l: 80.0, w: 40.0, d: 120.0, t: 0.4, lid_d: 20.0 } } }

/// One flat piece: its cut outline (closed, anticlockwise), its fold lines, and its named panels (x0, y0, x1, y1).
#[derive(Clone, Debug, PartialEq)]
pub struct Dieline { pub cut: Vec<Pt>, pub folds: Vec<Vec<Pt>>, pub panels: Vec<(&'static str, [f64; 4])> }

/// The flat pieces for a folding carton. Each panel is the inside size plus one card thickness (fold to fold), so
/// the card's own thickness does not make the box too tight.
pub fn packaging(s: &PackSpec) -> Result<Vec<Dieline>, String> {
    if !(0.1..=3.0).contains(&s.t) { return Err("The card thickness must be between 0.1 and 3 mm.\n\nHow to fix it: measure the card (calipers are best). Card is usually 0.3 to 0.6 mm.".into()); }
    for v in [s.l, s.w, s.d] { if !(10.0..=1000.0).contains(&v) { return Err("Length, width and depth must each be between 10 and 1000 mm.\n\nHow to fix it: change the size.".into()); } }
    let out = match s.style {
        PackStyle::Tuck => vec![tuck_end(s.l + s.t, s.w + s.t, s.d + s.t, s.t)?],
        PackStyle::Tray => vec![tray(s.l + s.t, s.w + s.t, s.d + s.t, s.t)?],
        PackStyle::TrayLid => {
            if !(5.0..=s.d + 2.0 * s.t).contains(&s.lid_d) { return Err(format!("The lid must be between 5 and {} mm deep.\n\nHow to fix it: change Lid depth (a lid about a quarter of the depth is usual).", sketch::num((s.d + 2.0 * s.t).floor()))); }
            let base = tray(s.l + s.t, s.w + s.t, s.d + s.t, s.t)?;
            // The lid fits over the tray: its inside is the tray's outside plus 0.5 mm.
            let mut lid = tray(s.l + 3.0 * s.t + 0.5, s.w + 3.0 * s.t + 0.5, s.lid_d + s.t, s.t)?;
            let (b0, b1) = (bounds_of(&base.cut), bounds_of(&lid.cut));
            let (dx, dy) = (b0[2] - b1[0] + 10.0, b0[1] - b1[1]);
            let mv = |p: &mut Pt| { p.0 += dx; p.1 += dy; };
            lid.cut.iter_mut().for_each(mv);
            lid.folds.iter_mut().flatten().for_each(mv);
            for (_, r) in lid.panels.iter_mut() { *r = [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy]; }
            vec![base, lid]
        }
    };
    let b = out.iter().map(|p| bounds_of(&p.cut)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    if b[2] - b[0] > 2000.0 || b[3] - b[1] > 2000.0 { return Err(format!("The flat card would be {} × {} mm, more than 2000 mm.\n\nHow to fix it: make the box smaller.", sketch::num((b[2] - b[0]).round()), sketch::num((b[3] - b[1]).round()))); }
    Ok(out)
}

/// A reverse tuck end carton from panel sizes: back, side, front, side in a row with a glue flap on the back's left;
/// the top lid hangs off the back, the bottom lid off the front, and each side has a dust flap at top and bottom.
fn tuck_end(lp: f64, wp: f64, dp: f64, t: f64) -> Result<Dieline, String> {
    let gap = t.max(0.5);
    let tuck = (0.6 * wp).min(25.0).min(dp / 2.0).max(5.0);
    let round = (0.6 * tuck).min(lp / 4.0);
    let dust = (0.7 * wp).min(0.45 * lp);
    let chamfer = (0.5 * dust).min(0.35 * (wp - 2.0 * gap));
    let glue = (0.4 * wp).clamp(6.0, 15.0).min(0.5 * lp);
    let glue_c = (0.8 * glue).min(0.2 * dp);
    if lp < 4.0 * gap + 2.0 * round + 2.0 || wp < 4.0 * gap + 4.0 || dust < 3.0 { return Err("The box is too small to fold from this card.\n\nHow to fix it: make it bigger, or use thinner card.".into()); }
    #[derive(Clone, Copy, PartialEq)]
    enum Flap { Plain, Dust, Lid }
    // The flap under the edge from (xa, 0) to (xb, 0), going left to right; and its fold lines.
    let below = |f: Flap, xa: f64, xb: f64| -> (Vec<Pt>, Vec<Vec<Pt>>) {
        match f {
            Flap::Plain => (vec![(xa, 0.0), (xb, 0.0)], vec![]),
            Flap::Dust => (vec![(xa, 0.0), (xa + gap, 0.0), (xa + gap, -dust + chamfer), (xa + gap + chamfer, -dust), (xb - gap - chamfer, -dust), (xb - gap, -dust + chamfer), (xb - gap, 0.0), (xb, 0.0)], vec![vec![(xa + gap, 0.0), (xb - gap, 0.0)]]),
            Flap::Lid => {
                let mut v = vec![(xa, 0.0), (xa, -wp), (xa + gap, -wp)];
                arc((xa + gap + round, -wp - tuck + round), round, std::f64::consts::PI, 1.5 * std::f64::consts::PI, &mut v);
                arc((xb - gap - round, -wp - tuck + round), round, 1.5 * std::f64::consts::PI, 2.0 * std::f64::consts::PI, &mut v);
                v.extend([(xb - gap, -wp), (xb, -wp), (xb, 0.0)]);
                (v, vec![vec![(xa, 0.0), (xb, 0.0)], vec![(xa + gap, -wp), (xb - gap, -wp)]])
            }
        }
    };
    let xs = [0.0, lp, lp + wp, 2.0 * lp + wp, 2.0 * lp + 2.0 * wp];
    let bottom = [Flap::Plain, Flap::Dust, Flap::Lid, Flap::Dust];
    let top = [Flap::Lid, Flap::Dust, Flap::Plain, Flap::Dust];
    let mut cut: Vec<Pt> = vec![];
    let mut folds: Vec<Vec<Pt>> = xs[..4].iter().map(|&x| vec![(x, 0.0), (x, dp)]).collect();
    for i in 0..4 {
        let (v, f) = below(bottom[i], xs[i], xs[i + 1]);
        cut.extend(v);
        folds.extend(f);
    }
    let flip = |p: &Pt| (p.0, dp - p.1);
    for i in (0..4).rev() {
        let (v, f) = below(top[i], xs[i], xs[i + 1]);
        cut.extend(v.iter().rev().map(flip));
        folds.extend(f.iter().map(|l| l.iter().map(flip).collect()));
    }
    cut.extend([(-glue, dp - glue_c), (-glue, glue_c)]);
    let panels = vec![
        ("Back", [0.0, 0.0, lp, dp]), ("Side", [lp, 0.0, lp + wp, dp]), ("Front", [lp + wp, 0.0, 2.0 * lp + wp, dp]), ("Side", [2.0 * lp + wp, 0.0, 2.0 * lp + 2.0 * wp, dp]),
        ("Top lid", [0.0, dp, lp, dp + wp]), ("Bottom lid", [lp + wp, -wp, 2.0 * lp + wp, 0.0]), ("Glue flap", [-glue, 0.0, 0.0, dp]),
    ];
    Ok(Dieline { cut: tidy(cut), folds, panels })
}

/// A tray from panel sizes: the base with a wall on each side; the front and back walls have corner flaps that fold
/// round and glue to the inside of the side walls.
fn tray(lp: f64, wp: f64, dp: f64, t: f64) -> Result<Dieline, String> {
    let gap = t.max(0.5);
    let fw = (wp / 2.0 - t).min(dp);
    let c = (0.3 * fw).min(0.3 * dp);
    if fw < 3.0 || dp < 2.0 * gap + c + 3.0 { return Err("The tray is too small to fold from this card.\n\nHow to fix it: make it wider or deeper, or use thinner card.".into()); }
    let cut = vec![
        (0.0, -dp), (lp, -dp), (lp + fw, -dp + c), (lp + fw, -gap), (lp, -gap), (lp, 0.0), (lp + dp, 0.0), (lp + dp, wp), (lp, wp),
        (lp, wp + gap), (lp + fw, wp + gap), (lp + fw, wp + dp - c), (lp, wp + dp), (0.0, wp + dp), (-fw, wp + dp - c), (-fw, wp + gap), (0.0, wp + gap), (0.0, wp),
        (-dp, wp), (-dp, 0.0), (0.0, 0.0), (0.0, -gap), (-fw, -gap), (-fw, -dp + c),
    ];
    let folds = vec![
        vec![(0.0, 0.0), (lp, 0.0)], vec![(lp, 0.0), (lp, wp)], vec![(lp, wp), (0.0, wp)], vec![(0.0, wp), (0.0, 0.0)],
        vec![(lp, -dp), (lp, -gap)], vec![(lp, wp + gap), (lp, wp + dp)], vec![(0.0, wp + gap), (0.0, wp + dp)], vec![(0.0, -dp), (0.0, -gap)],
    ];
    let panels = vec![
        ("Base", [0.0, 0.0, lp, wp]), ("Front wall", [0.0, -dp, lp, 0.0]), ("Back wall", [0.0, wp, lp, wp + dp]), ("Left wall", [-dp, 0.0, 0.0, wp]), ("Right wall", [lp, 0.0, lp + dp, wp]),
    ];
    Ok(Dieline { cut: tidy(cut), folds, panels })
}

// ---------------------------------------------------------------- the Makers window

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab { #[default] Box, Hinge, Comb, Jigsaw, Stencil, Gear, Sign, Pack, Keychain, Ornament, Kerf, Product }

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
    pub gear: GearSpec,
    /// The gear's tooth size is typed as circular pitch instead of module.
    pub gear_pitch: bool,
    pub sign: SignSpec,
    /// The layer the sign's border and text go on (engraved, not cut).
    pub sign_layer: Option<usize>,
    pub pack: PackSpec,
    /// The layer the carton's fold lines go on (scored, not cut).
    pub fold_layer: Option<usize>,
    pub key: KeySpec,
    pub orn: OrnSpec,
    pub kerf: super::products::KerfSpec,
    pub prod: super::products::ProductSpec,
    /// The layer for outlines that are only guides (blanks, engraving areas): it is set not to burn.
    pub guide_layer: Option<usize>,
}

/// The name a fold-line layer gets when it still has its plain "Layer N" name.
pub const FOLD_LAYER_NAME: &str = "Fold lines (score)";

/// A drop-down to choose a layer by number. Returns the chosen one.
pub(super) fn layer_pick(ui: &mut egui::Ui, id: &str, layers: usize, l: usize) -> usize {
    let mut l = l;
    egui::ComboBox::from_id_salt(id).selected_text(format!("{}", l + 1)).show_ui(ui, |ui| for k in 0..layers { ui.selectable_value(&mut l, k, format!("{}", k + 1)); });
    l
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
        let mut name_fold: Option<usize> = None;
        let mut guide: Option<usize> = None;
        if m.sign.font.is_empty() { m.sign.font = self.tstyle.font.clone(); }
        if m.key.font.is_empty() { m.key.font = self.tstyle.font.clone(); }
        if m.orn.font.is_empty() { m.orn.font = self.tstyle.font.clone(); }
        egui::Window::new("Makers").fits(ctx, super::feel::title_id("Makers")).open(&mut open).default_width(400.0).resizable(true).default_pos(ctx.content_rect().center_top() + Vec2::new(-200.0, 110.0)).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (t, n) in [(Tab::Box, "Box"), (Tab::Hinge, "Living hinge"), (Tab::Comb, "Kerf test comb"), (Tab::Kerf, "Kerf finder"), (Tab::Jigsaw, "Jigsaw puzzle"), (Tab::Stencil, "Stencil bridges"), (Tab::Gear, "Gear"), (Tab::Sign, "Sign"), (Tab::Keychain, "Keychain"), (Tab::Ornament, "Ornament"), (Tab::Pack, "Packaging"), (Tab::Product, "Product templates")] { ui.selectable_value(&mut m.tab, t, n); }
            });
            ui.separator();
            let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| { ui.label(label); crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(0.1).max_decimals(3).suffix(" mm")).on_hover_text(tip); };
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
                        ui.label("Pieces across"); crate::ui::feel::num(ui, egui::DragValue::new(&mut m.jig.cols).range(1..=60)); ui.end_row();
                        ui.label("Pieces up"); crate::ui::feel::num(ui, egui::DragValue::new(&mut m.jig.rows).range(1..=60)); ui.end_row();
                        ui.label("Knob size"); crate::ui::feel::slide(ui, egui::Slider::new(&mut m.jig.tab, 0.1..=0.3)); ui.end_row();
                        ui.label("Variety"); crate::ui::feel::slide(ui, egui::Slider::new(&mut m.jig.jitter, 0.0..=1.0)).on_hover_text("How much the knobs differ from piece to piece."); ui.end_row();
                        ui.label("Pattern number"); crate::ui::feel::num(ui, egui::DragValue::new(&mut m.jig.seed).range(1..=99999)).on_hover_text("Change this for a different puzzle with the same pieces."); ui.end_row();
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
                Tab::Gear => {
                    ui.label("A spur gear with proper involute teeth. Two gears mesh when they have the same module and pressure angle.");
                    egui::Grid::new("gear").num_columns(2).show(ui, |ui| {
                        ui.label("Teeth"); crate::ui::feel::num(ui, egui::DragValue::new(&mut m.gear.teeth).range(6..=200)).on_hover_text("How many teeth: 6 to 200."); ui.end_row();
                        ui.label("Tooth size by"); ui.horizontal(|ui| {
                            ui.radio_value(&mut m.gear_pitch, false, "module").on_hover_text("The pitch diameter divided by the number of teeth.");
                            ui.radio_value(&mut m.gear_pitch, true, "circular pitch").on_hover_text("From one tooth to the next, measured round the pitch circle (π × module).");
                        }); ui.end_row();
                        if m.gear_pitch {
                            let mut p = m.gear.module * std::f64::consts::PI;
                            mm(ui, "Circular pitch", &mut p, 0.3 * std::f64::consts::PI, 20.0 * std::f64::consts::PI, "From one tooth to the next, round the pitch circle. Gears that mesh have the same pitch.");
                            m.gear.module = p / std::f64::consts::PI;
                        } else { mm(ui, "Module", &mut m.gear.module, 0.3, 20.0, "Tooth size. 1 to 3 mm suits most laser-cut gears. Gears that mesh have the same module."); }
                        ui.end_row();
                        ui.label("Pressure angle"); ui.horizontal(|ui| for a in [14.5, 20.0, 25.0] { ui.radio_value(&mut m.gear.angle, a, format!("{a}°")).on_hover_text("The slope of the teeth. 20° is the usual one; gears that mesh need the same angle."); }); ui.end_row();
                        mm(ui, "Shaft hole", &mut m.gear.bore, 0.0, 500.0, "Diameter of the hole in the middle. 0 for none. Make it a little smaller than the shaft for a press fit."); ui.end_row();
                        ui.label("Lighten"); ui.horizontal(|ui| {
                            ui.radio_value(&mut m.gear.lighten, Lighten::None, "no").on_hover_text("A solid gear.");
                            ui.radio_value(&mut m.gear.lighten, Lighten::Holes, "round holes").on_hover_text("A ring of round holes, to save material and weight.");
                            ui.radio_value(&mut m.gear.lighten, Lighten::Spokes, "spokes").on_hover_text("Cut away between spokes, like a wheel.");
                        }); ui.end_row();
                        if m.gear.lighten != Lighten::None {
                            ui.label(if m.gear.lighten == Lighten::Holes { "Holes" } else { "Spokes" }); crate::ui::feel::num(ui, egui::DragValue::new(&mut m.gear.count).range(3..=12)).on_hover_text("3 to 12."); ui.end_row();
                            mm(ui, "Middle", &mut m.gear.hub, 2.0, 1000.0, "Diameter of the solid middle round the shaft hole."); ui.end_row();
                            mm(ui, if m.gear.lighten == Lighten::Holes { "Space between" } else { "Spoke width" }, &mut m.gear.spoke, 1.0, 200.0, "The solid material left between the holes."); ui.end_row();
                        }
                    });
                    match gear(&m.gear) {
                        Ok(_) => { let g = gear_sizes(&m.gear); ui.weak(format!("Outside {} mm, pitch circle {} mm. Two gears go (teeth + teeth) × module ÷ 2 apart, centre to centre.", sketch::num((g.outer_d * 100.0).round() / 100.0), sketch::num((g.pitch_d * 100.0).round() / 100.0))); }
                        Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 60), e); }
                    }
                    if ui.button("Make gear").clicked() {
                        made = Some(gear(&m.gear).map(|(o, h)| {
                            let mut v = vec![(Kind::Path { pts: o, closed: true }, self.layer)];
                            if !h.is_empty() { v.push((Kind::Multi { paths: h.into_iter().map(|x| (x, true)).collect() }, self.layer)); }
                            (v, true)
                        }));
                    }
                }
                Tab::Sign => {
                    ui.label("A sign or plaque. The outline and mounting holes are cut; the border line and the text go on another layer to engrave.");
                    let layers = self.ed.doc.layers.len();
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers.max(1));
                    egui::Grid::new("sign").num_columns(2).show(ui, |ui| {
                        ui.label("Shape"); ui.horizontal_wrapped(|ui| for (k, n) in [(SignShape::Rect, "rectangle"), (SignShape::Rounded, "rounded"), (SignShape::Oval, "oval"), (SignShape::Arch, "arched top"), (SignShape::Banner, "banner")] { ui.radio_value(&mut m.sign.shape, k, n); }); ui.end_row();
                        mm(ui, "Width", &mut m.sign.w, 10.0, 2000.0, ""); ui.end_row();
                        mm(ui, "Height", &mut m.sign.h, 10.0, 2000.0, "For an arched top, up to the top of the arch."); ui.end_row();
                        match m.sign.shape {
                            SignShape::Rounded => { mm(ui, "Corner radius", &mut m.sign.detail, 0.0, 1000.0, "How round the corners are."); ui.end_row(); }
                            SignShape::Arch => { mm(ui, "Arch height", &mut m.sign.detail, 0.0, 1000.0, "How far the top rises in the middle above its ends."); ui.end_row(); }
                            SignShape::Banner => { mm(ui, "Notch depth", &mut m.sign.detail, 0.0, 1000.0, "How deep the V cut into each end is, like a ribbon."); ui.end_row(); }
                            _ => {}
                        }
                        mm(ui, "Border", &mut m.sign.border, 0.0, 200.0, "An engraved line this far in from the edge. 0 for none."); ui.end_row();
                        ui.label("Mounting holes"); ui.horizontal(|ui| for n in [0usize, 2, 4] { ui.radio_value(&mut m.sign.holes, n, format!("{n}")).on_hover_text("2 holes go left and right; 4 go near the corners."); }); ui.end_row();
                        if m.sign.holes > 0 {
                            mm(ui, "Hole size", &mut m.sign.hole_d, 1.0, 50.0, "Diameter. 4 mm suits most small screws."); ui.end_row();
                            mm(ui, "Hole inset", &mut m.sign.hole_in, 1.0, 500.0, "From the edge to the middle of each hole."); ui.end_row();
                        }
                        ui.label("Text"); ui.text_edit_singleline(&mut m.sign.text).on_hover_text("One line, centred on the sign. Leave empty for none. Change it later with Edit Text."); ui.end_row();
                        mm(ui, "Text height", &mut m.sign.text_h, 1.0, 1000.0, "The font size."); ui.end_row();
                        ui.label("Font");
                        let fonts = crate::text::fonts();
                        egui::ComboBox::from_id_salt("sign font").selected_text(m.sign.font.clone()).width(200.0).show_ui(ui, |ui| for f in fonts.iter() { ui.selectable_value(&mut m.sign.font, f.clone(), f.as_str()); });
                        ui.end_row();
                        ui.label("Border and text on layer"); m.sign_layer = Some(layer_pick(ui, "sign layer", layers, lab)); ui.end_row();
                    });
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or(0);
                    let style = crate::text::TextStyle { text: m.sign.text.clone(), font: m.sign.font.clone(), height: m.sign.text_h, align_x: 1, align_y: 1, ..self.tstyle.clone() };
                    match sign(&m.sign) {
                        Ok(_) => if let Some(w) = sign_text_warning(&m.sign, &crate::text::outline(&style)) { ui.colored_label(Color32::from_rgb(230, 120, 60), w); },
                        Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 60), e); }
                    }
                    if lab == self.layer { ui.colored_label(Color32::from_rgb(230, 120, 60), "The border and text are on the same layer as the outline, so they would be cut right through.\n\nHow to fix it: choose another layer for them, set up to engrave."); }
                    if ui.button("Make sign").clicked() {
                        made = Some(sign(&m.sign).map(|p| {
                            let mv = |v: Vec<Pt>| -> Vec<Pt> { v.into_iter().map(|q| (q.0 - p.text_at.0, q.1 - p.text_at.1)).collect() };
                            let mut v = vec![(Kind::Path { pts: mv(p.outline), closed: true }, self.layer)];
                            if !p.holes.is_empty() { v.push((Kind::Multi { paths: p.holes.into_iter().map(|x| (mv(x), true)).collect() }, self.layer)); }
                            if !p.border.is_empty() { v.push((Kind::Multi { paths: p.border.into_iter().map(|x| (mv(x), true)).collect() }, lab)); }
                            // The text's middle sits at (0, 0); everything else was moved to match.
                            if !style.text.trim().is_empty() { v.push((Kind::Text { style }, lab)); }
                            (v, true)
                        }));
                    }
                }
                Tab::Keychain => {
                    ui.label("A name keychain: one outline round the whole name with a ring for the key ring, cut out; the name goes on another layer to engrave. Bold fonts work best.");
                    let layers = self.ed.doc.layers.len();
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers.max(1));
                    egui::Grid::new("keychain").num_columns(2).show(ui, |ui| {
                        ui.label("Name"); ui.text_edit_singleline(&mut m.key.text).on_hover_text("One line. Change it later with Edit Text (then make the keychain again for a new outline)."); ui.end_row();
                        mm(ui, "Text height", &mut m.key.text_h, 3.0, 300.0, "The font size."); ui.end_row();
                        ui.label("Font");
                        let fonts = crate::text::fonts();
                        egui::ComboBox::from_id_salt("key font").selected_text(m.key.font.clone()).width(200.0).show_ui(ui, |ui| for f in fonts.iter() { ui.selectable_value(&mut m.key.font, f.clone(), f.as_str()); });
                        ui.end_row();
                        mm(ui, "Border", &mut m.key.border, 0.5, 50.0, "How far the cut outline is from the letters. Bigger joins letters that are far apart."); ui.end_row();
                        ui.label("Ring"); ui.horizontal(|ui| { ui.radio_value(&mut m.key.ring, RingAt::Left, "at the left"); ui.radio_value(&mut m.key.ring, RingAt::Top, "on top"); }); ui.end_row();
                        mm(ui, "Hole size", &mut m.key.hole_d, 1.0, 30.0, "Diameter of the hole for the key ring."); ui.end_row();
                        mm(ui, "Ring wall", &mut m.key.wall, 1.0, 30.0, "How much material is left round the hole. 3 mm or more is strong in 3 mm plywood."); ui.end_row();
                        ui.label("Name on layer"); m.sign_layer = Some(layer_pick(ui, "key layer", layers, lab)); ui.end_row();
                    });
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or(0);
                    let style = crate::text::TextStyle { text: m.key.text.clone(), font: m.key.font.clone(), height: m.key.text_h, align_x: 1, align_y: 1, ..self.tstyle.clone() };
                    let letters = crate::text::outline(&style);
                    let parts = keychain(&m.key, &letters);
                    match &parts { Ok(p) => { let b = bounds_of(&p.outline); ui.weak(format!("{:.0} × {:.0} mm", b[2] - b[0], b[3] - b[1])); } Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 60), e); } }
                    if lab == self.layer { ui.colored_label(Color32::from_rgb(230, 120, 60), "The name is on the same layer as the outline, so it would be cut right through.\n\nHow to fix it: choose another layer for it, set up to engrave."); }
                    if ui.button("Make keychain").clicked() {
                        made = Some(parts.map(|p| {
                            let mut v = vec![(Kind::Path { pts: p.outline, closed: true }, self.layer)];
                            v.push((Kind::Multi { paths: p.holes.into_iter().map(|x| (x, true)).collect() }, self.layer));
                            v.push((Kind::Text { style }, lab));
                            (v, true)
                        }));
                    }
                }
                Tab::Ornament => {
                    ui.label("A Christmas ornament with a hanging hole. The outline and hole are cut; the border line and text go on another layer to engrave.");
                    let layers = self.ed.doc.layers.len();
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers.max(1));
                    egui::Grid::new("ornament").num_columns(2).show(ui, |ui| {
                        ui.label("Shape"); ui.horizontal_wrapped(|ui| for (k, n) in [(OrnShape::Bauble, "bauble"), (OrnShape::Star, "star"), (OrnShape::Tree, "tree"), (OrnShape::Heart, "heart")] { ui.radio_value(&mut m.orn.shape, k, n); }); ui.end_row();
                        mm(ui, "Size", &mut m.orn.size, 20.0, 1000.0, "Height, bottom to top."); ui.end_row();
                        mm(ui, "Hole size", &mut m.orn.hole_d, 1.0, 30.0, "Diameter of the hanging hole. 4 mm suits ribbon and hooks."); ui.end_row();
                        mm(ui, "Border", &mut m.orn.border, 0.0, 200.0, "An engraved line this far in from the edge. 0 for none."); ui.end_row();
                        ui.label("Text"); ui.text_edit_singleline(&mut m.orn.text).on_hover_text("A name or the year, centred. Leave empty for none. Change it later with Edit Text."); ui.end_row();
                        mm(ui, "Text height", &mut m.orn.text_h, 1.0, 500.0, "The font size."); ui.end_row();
                        ui.label("Font");
                        let fonts = crate::text::fonts();
                        egui::ComboBox::from_id_salt("orn font").selected_text(m.orn.font.clone()).width(200.0).show_ui(ui, |ui| for f in fonts.iter() { ui.selectable_value(&mut m.orn.font, f.clone(), f.as_str()); });
                        ui.end_row();
                        ui.label("Border and text on layer"); m.sign_layer = Some(layer_pick(ui, "orn layer", layers, lab)); ui.end_row();
                    });
                    let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or(0);
                    let style = crate::text::TextStyle { text: m.orn.text.clone(), font: m.orn.font.clone(), height: m.orn.text_h, align_x: 1, align_y: 1, ..self.tstyle.clone() };
                    if let Err(e) = ornament(&m.orn) { ui.colored_label(Color32::from_rgb(230, 120, 60), e); }
                    if lab == self.layer { ui.colored_label(Color32::from_rgb(230, 120, 60), "The border and text are on the same layer as the outline, so they would be cut right through.\n\nHow to fix it: choose another layer for them, set up to engrave."); }
                    if ui.button("Make ornament").clicked() {
                        made = Some(ornament(&m.orn).map(|p| {
                            let mv = |v: Vec<Pt>| -> Vec<Pt> { v.into_iter().map(|q| (q.0 - p.text_at.0, q.1 - p.text_at.1)).collect() };
                            let mut v = vec![(Kind::Path { pts: mv(p.outline), closed: true }, self.layer)];
                            v.push((Kind::Multi { paths: p.holes.into_iter().map(|x| (mv(x), true)).collect() }, self.layer));
                            if !p.border.is_empty() { v.push((Kind::Multi { paths: p.border.into_iter().map(|x| (mv(x), true)).collect() }, lab)); }
                            // The text's middle sits at (0, 0); everything else was moved to match.
                            if !style.text.trim().is_empty() { v.push((Kind::Text { style }, lab)); }
                            (v, true)
                        }));
                    }
                }
                Tab::Kerf => { if let Some(x) = self.kerf_tab(ui, &mut m) { made = Some(x); } }
                Tab::Product => { let (x, g) = self.product_tab(ui, &mut m); if x.is_some() { made = x; guide = g; } }
                Tab::Pack => {
                    ui.label("Folding card boxes. Cut on the outline, fold on the fold lines (scored lightly on their own layer), then glue the flap.");
                    let layers = self.ed.doc.layers.len();
                    let fl = m.fold_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers.max(1));
                    egui::Grid::new("pack").num_columns(2).show(ui, |ui| {
                        ui.label("Style"); ui.horizontal_wrapped(|ui| {
                            ui.radio_value(&mut m.pack.style, PackStyle::Tuck, "tuck-end box").on_hover_text("A carton that closes with a tuck flap at the top and another at the bottom (reverse tuck end), like many retail boxes.");
                            ui.radio_value(&mut m.pack.style, PackStyle::Tray, "tray").on_hover_text("An open tray: walls fold up and corner flaps glue inside.");
                            ui.radio_value(&mut m.pack.style, PackStyle::TrayLid, "tray with lid").on_hover_text("A tray, and a lid that fits over it.");
                        }); ui.end_row();
                        mm(ui, "Length", &mut m.pack.l, 10.0, 1000.0, "Inside, left to right across the front."); ui.end_row();
                        mm(ui, "Width", &mut m.pack.w, 10.0, 1000.0, "Inside, front to back."); ui.end_row();
                        mm(ui, "Depth", &mut m.pack.d, 10.0, 1000.0, "Inside, bottom to top."); ui.end_row();
                        mm(ui, "Card thickness", &mut m.pack.t, 0.1, 3.0, "Measure the card. Each panel is made one thickness bigger so the box is not too tight."); ui.end_row();
                        if m.pack.style == PackStyle::TrayLid { mm(ui, "Lid depth", &mut m.pack.lid_d, 5.0, 1000.0, "How far the lid comes down over the tray."); ui.end_row(); }
                        ui.label("Fold lines on layer"); m.fold_layer = Some(layer_pick(ui, "fold layer", layers, fl)); ui.end_row();
                    });
                    let fl = m.fold_layer.filter(|&l| l < layers).unwrap_or(0);
                    match packaging(&m.pack) {
                        Ok(p) => { let b = p.iter().map(|x| bounds_of(&x.cut)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]); ui.weak(format!("{} piece(s), {} × {} mm of card.", p.len(), sketch::num((b[2] - b[0]).round()), sketch::num((b[3] - b[1]).round()))); }
                        Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 60), e); }
                    }
                    if fl == self.layer { ui.colored_label(Color32::from_rgb(230, 120, 60), "The fold lines are on the same layer as the cut, so they would be cut right through.\n\nHow to fix it: choose another layer for the fold lines, and set it to score lightly (low power or fast) so the card folds but is not cut."); }
                    else { ui.weak("Set the fold-line layer to score lightly: low power or fast, so the card folds but is not cut through."); }
                    if ui.button("Make carton").clicked() {
                        made = Some(packaging(&m.pack).map(|p| {
                            let mut v = vec![];
                            for d in p { v.push((Kind::Path { pts: d.cut, closed: true }, self.layer)); v.push((Kind::Multi { paths: d.folds.into_iter().map(|x| (x, false)).collect() }, fl)); }
                            (v, true)
                        }));
                        if fl != self.layer { name_fold = Some(fl); }
                    }
                }
            }
        });
        if !open { m.open = false; }
        let (w, across) = (m.bridge, m.bridge_across);
        self.makers = m;
        match made {
            Some(Ok((shapes, centre))) => {
                self.add_made(shapes, centre);
                // A fold-line layer still called "Layer N" gets a clear name (part of the same Undo step).
                // A guide layer is set not to burn, and gets a clear name while it still has its plain one.
                if let Some(l) = guide.filter(|&l| l < self.ed.doc.layers.len()) {
                    let x = &mut self.ed.doc.layers[l];
                    x.output = false;
                    if x.name == format!("Layer {}", l + 1) { x.name = super::products::GUIDE_LAYER_NAME.into(); }
                }
                if let Some(l) = name_fold.filter(|&l| self.ed.doc.layers.get(l).is_some_and(|x| x.name == format!("Layer {}", l + 1))) { self.ed.doc.layers[l].name = FOLD_LAYER_NAME.into(); }
            }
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
