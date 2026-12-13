//! Shape tools: weld and boolean, cut apart, offset, rubber band, joining and tidying lines,
//! points along a path, and filling for the screen. Areas follow the even-odd rule, like the laser's fills.

use crate::geom::{areas, d};
use burnworks_core::checker::Pt;
use geo::{BooleanOps, Buffer, ConvexHull, Coord, LineString, MultiPoint, MultiPolygon, Point, TriangulateEarcut};
use geo::algorithm::buffer::{BufferStyle, LineJoin};

pub type Rings = Vec<Vec<Pt>>;

/// Corner style for offsets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Corner { Round, Sharp, Cut }

fn rings_of(mp: &MultiPolygon<f64>) -> Rings {
    mp.0.iter().flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
        .map(|l| { let mut v: Vec<Pt> = l.0.iter().map(|c| (c.x, c.y)).collect(); v.pop(); v })
        .filter(|v| v.len() > 2).collect()
}

/// Everything joined into one outline (weld / union).
pub fn union_all(shapes: &[Rings]) -> Rings {
    let mut acc = MultiPolygon::<f64>(vec![]);
    for s in shapes { acc = acc.union(&areas(s)); }
    rings_of(&acc)
}
fn signed(r: &[Pt]) -> f64 { (0..r.len()).map(|i| { let (a, b) = (r[i], r[(i + 1) % r.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0 }

/// Letter outlines joined where letters overlap (non-zero rule), keeping the holes in letters like o and e
/// unless another letter covers them. Outer and inner outlines are told apart by their direction.
pub fn weld_letters(rings: &Rings) -> Rings {
    let rings: Vec<&Vec<Pt>> = rings.iter().filter(|r| r.len() > 2).collect();
    let Some(big) = rings.iter().max_by(|a, b| signed(a).abs().total_cmp(&signed(b).abs())) else { return vec![] };
    let outer_sign = signed(big).signum();
    let (outers, holes): (Vec<&Vec<Pt>>, Vec<&Vec<Pt>>) = rings.iter().partition(|r| signed(r).signum() == outer_sign);
    let one = |r: &Vec<Pt>| vec![r.clone()];
    let body = outers.iter().fold(MultiPolygon::<f64>(vec![]), |acc, r| acc.union(&areas(&one(r))));
    let mut gaps = MultiPolygon::<f64>(vec![]);
    for h in &holes {
        // The letter this hole belongs to: the smallest outer outline around it.
        let parent = outers.iter().enumerate().filter(|(_, o)| crate::geom::inside(o, h[0])).min_by(|a, b| signed(a.1).abs().total_cmp(&signed(b.1).abs())).map(|(i, _)| i);
        let others = outers.iter().enumerate().filter(|(i, _)| Some(*i) != parent).fold(MultiPolygon::<f64>(vec![]), |acc, (_, r)| acc.union(&areas(&one(r))));
        gaps = gaps.union(&areas(&one(h)).difference(&others));
    }
    rings_of(&body.difference(&gaps))
}

/// `a` with `b` taken away.
pub fn subtract(a: &Rings, b: &Rings) -> Rings { rings_of(&areas(a).difference(&areas(b))) }
/// Only where `a` and `b` overlap.
pub fn intersect(a: &Rings, b: &Rings) -> Rings { rings_of(&areas(a).intersection(&areas(b))) }

/// Overlapping shapes cut into separate pieces along each other's edges.
pub fn cut_apart(shapes: &[Rings]) -> Vec<Rings> {
    let mut pieces: Vec<MultiPolygon<f64>> = vec![];
    for s in shapes {
        let a = areas(s);
        let mut next = vec![];
        let mut rest = a.clone();
        for p in &pieces {
            let both = p.intersection(&a);
            let only = p.difference(&a);
            rest = rest.difference(p);
            if !both.0.is_empty() { next.push(both); }
            if !only.0.is_empty() { next.push(only); }
        }
        if !rest.0.is_empty() { next.push(rest); }
        pieces = next;
    }
    pieces.iter().flat_map(|m| m.0.iter().map(|p| rings_of(&MultiPolygon(vec![p.clone()])))).filter(|r| !r.is_empty()).collect()
}

fn style(dist: f64, c: Corner) -> BufferStyle<f64> {
    let s = BufferStyle::new(dist);
    match c { Corner::Round => s, Corner::Sharp => s.line_join(LineJoin::Miter(0.2)), /* corners sharper than about 11° are trimmed, so no long spikes */ Corner::Cut => s.line_join(LineJoin::Bevel) }
}
/// Closed shapes grown (+) or shrunk (-).
pub fn offset(rings: &Rings, dist: f64, c: Corner) -> Rings { rings_of(&areas(rings).buffer_with_style(style(dist, c))) }
/// An outline all the way round an open line, `dist` away from it.
pub fn outline_line(pts: &[Pt], dist: f64, c: Corner) -> Rings {
    if pts.len() < 2 || dist <= 0.0 { return vec![]; }
    let ls = LineString::from(pts.iter().map(|p| Coord { x: p.0, y: p.1 }).collect::<Vec<_>>());
    rings_of(&ls.buffer_with_style(style(dist, c)))
}

/// The tight outline round all the points, like a rubber band stretched round them.
pub fn rubber_band(pts: &[Pt]) -> Vec<Pt> {
    let mp = MultiPoint(pts.iter().map(|p| Point::new(p.0, p.1)).collect());
    let mut v: Vec<Pt> = mp.convex_hull().exterior().0.iter().map(|c| (c.x, c.y)).collect();
    v.pop();
    v
}

/// Joins open lines whose ends meet (within `tol`), and closes lines whose own ends meet.
pub fn join_lines(paths: Vec<(Vec<Pt>, bool)>, tol: f64) -> Vec<(Vec<Pt>, bool)> {
    let (mut done, mut open): (Vec<_>, Vec<_>) = paths.into_iter().filter(|p| p.0.len() > 1).partition(|p| p.1);
    let mut out: Vec<(Vec<Pt>, bool)> = vec![];
    while let Some((mut a, _)) = open.pop() {
        // Decided when the ends meet (before the repeated end point is dropped), so a loop really comes out closed.
        let mut shut = false;
        loop {
            let (s, e) = (a[0], *a.last().unwrap());
            if a.len() > 2 && d(s, e) <= tol { a.pop_if(|p| d(*p, s) <= 1e-9); shut = true; break; }
            let hit = open.iter().enumerate().find_map(|(i, b)| {
                let (bs, be) = (b.0[0], *b.0.last().unwrap());
                if d(e, bs) <= tol { Some((i, 0)) } else if d(e, be) <= tol { Some((i, 1)) } else if d(s, be) <= tol { Some((i, 2)) } else if d(s, bs) <= tol { Some((i, 3)) } else { None }
            });
            let Some((i, how)) = hit else { break };
            let mut b = open.swap_remove(i).0;
            match how {
                0 => { a.extend(b.into_iter().skip(1)); }
                1 => { b.reverse(); a.extend(b.into_iter().skip(1)); }
                2 => { b.extend(a.into_iter().skip(1)); a = b; }
                _ => { b.reverse(); b.extend(a.into_iter().skip(1)); a = b; }
            }
        }
        let closed = a.len() > 2 && (shut || d(a[0], *a.last().unwrap()) <= tol);
        out.push((a, closed));
    }
    for p in out.iter_mut() { if p.1 && p.0.len() > 3 && d(p.0[0], *p.0.last().unwrap()) <= tol { p.0.pop(); } }
    done.extend(out);
    done
}

/// Closes open lines whose two ends are within `tol` of each other.
pub fn close_near(paths: &mut [(Vec<Pt>, bool)], tol: f64) -> usize {
    let mut n = 0;
    for p in paths.iter_mut() {
        if !p.1 && p.0.len() > 2 && d(p.0[0], *p.0.last().unwrap()) <= tol { if d(p.0[0], *p.0.last().unwrap()) < 1e-9 { p.0.pop(); } p.1 = true; n += 1; }
    }
    n
}

/// Removes points that add nothing (repeats, and points within `tol` of a straight line).
pub fn tidy(pts: &[Pt], closed: bool, tol: f64) -> Vec<Pt> {
    let mut v: Vec<Pt> = vec![];
    for p in pts { if v.last().is_none_or(|q| d(*q, *p) > 1e-9) { v.push(*p); } }
    if closed && v.len() > 1 && d(v[0], *v.last().unwrap()) < 1e-9 { v.pop(); }
    if v.len() < 3 { return v; }
    fn dp(v: &[Pt], tol: f64, keep: &mut [bool], a: usize, b: usize) {
        let (p, q) = (v[a], v[b]);
        let (mut far, mut at) = (0.0, 0);
        for i in a + 1..b {
            let r = v[i];
            let l = d(p, q);
            let dist = if l < 1e-12 { d(p, r) } else { ((q.0 - p.0) * (p.1 - r.1) - (p.0 - r.0) * (q.1 - p.1)).abs() / l };
            if dist > far { far = dist; at = i; }
        }
        if far > tol { keep[at] = true; dp(v, tol, keep, a, at); dp(v, tol, keep, at, b); }
    }
    let mut w = v.clone();
    if closed { w.push(v[0]); }
    let mut keep = vec![false; w.len()];
    let last = w.len() - 1;
    keep[0] = true; keep[last] = true;
    dp(&w, tol, &mut keep, 0, last);
    let mut out: Vec<Pt> = w.iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    if closed { out.pop(); }
    if closed && out.len() < 3 { return v; }
    out
}

/// Length of a line.
pub fn length(pts: &[Pt], closed: bool) -> f64 {
    let n = pts.len();
    (0..if closed { n } else { n.saturating_sub(1) }).map(|i| d(pts[i], pts[(i + 1) % n])).sum()
}
/// The point `at` mm along a line, and the direction there (radians).
pub fn along(pts: &[Pt], closed: bool, at: f64) -> Option<(Pt, f64)> {
    let n = pts.len();
    if n < 2 { return None; }
    let mut left = at.max(0.0);
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let l = d(a, b);
        if left <= l || i + 1 == segs {
            let t = if l > 1e-12 { (left / l).min(1.0) } else { 0.0 };
            return Some(((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t), (b.1 - a.1).atan2(b.0 - a.0)));
        }
        left -= l;
    }
    None
}

/// Distance between two points.
pub fn geom_d(a: Pt, b: Pt) -> f64 { d(a, b) }

/// Tangent circles (the Apollonius problem): every circle that touches all three given circles (centre, radius).
/// Up to eight. Each answer is checked: its distance to each given circle's centre is the sum or difference of the radii.
pub fn tangent_circles(c: [(Pt, f64); 3]) -> Vec<(Pt, f64)> {
    let mut out: Vec<(Pt, f64)> = vec![];
    let orders = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [1, 0, 2], [2, 1, 0]];
    for signs in 0..8u32 {
        let s = [if signs & 1 == 0 { -1.0 } else { 1.0 }, if signs & 2 == 0 { -1.0 } else { 1.0 }, if signs & 4 == 0 { -1.0 } else { 1.0 }];
        for o in orders {
            let ((p1, r1), (p2, r2), (p3, r3)) = (c[o[0]], c[o[1]], c[o[2]]);
            let (s1, s2, s3) = (s[o[0]], s[o[1]], s[o[2]]);
            let (x1, y1, x2, y2, x3, y3) = (p1.0, p1.1, p2.0, p2.1, p3.0, p3.1);
            let (v11, v12, v13, v14) = (2.0 * x2 - 2.0 * x1, 2.0 * y2 - 2.0 * y1, x1 * x1 - x2 * x2 + y1 * y1 - y2 * y2 - r1 * r1 + r2 * r2, 2.0 * s2 * r2 - 2.0 * s1 * r1);
            let (v21, v22, v23, v24) = (2.0 * x3 - 2.0 * x2, 2.0 * y3 - 2.0 * y2, x2 * x2 - x3 * x3 + y2 * y2 - y3 * y3 - r2 * r2 + r3 * r3, 2.0 * s3 * r3 - 2.0 * s2 * r2);
            if v11.abs() < 1e-9 || v21.abs() < 1e-9 { continue; }
            let (w12, w13, w14) = (v12 / v11, v13 / v11, v14 / v11);
            let (w22, w23, w24) = (v22 / v21 - w12, v23 / v21 - w13, v24 / v21 - w14);
            if w22.abs() < 1e-12 { continue; }
            let (pp, q) = (-w23 / w22, w24 / w22);
            let (m, nn) = (-w12 * pp - w13, w14 - w12 * q);
            let a = nn * nn + q * q - 1.0;
            let b = 2.0 * m * nn - 2.0 * nn * x1 + 2.0 * pp * q - 2.0 * q * y1 + 2.0 * s1 * r1;
            let cc = x1 * x1 + m * m - 2.0 * m * x1 + pp * pp + y1 * y1 - 2.0 * pp * y1 - r1 * r1;
            let roots: Vec<f64> = if a.abs() < 1e-12 { if b.abs() < 1e-12 { vec![] } else { vec![-cc / b] } } else {
                let d = b * b - 4.0 * a * cc;
                if d < -1e-9 { vec![] } else { let sd = d.max(0.0).sqrt(); vec![(-b - sd) / (2.0 * a), (-b + sd) / (2.0 * a)] }
            };
            for rs in roots {
                if !(rs > 1e-6 && rs.is_finite()) { continue; }
                let p = (m + nn * rs, pp + q * rs);
                let ok = (0..3).all(|k| { let dd = d(p, c[k].0); ((dd - (rs + c[k].1)).abs() < 1e-6 * (1.0 + dd)) || ((dd - (rs - c[k].1).abs()).abs() < 1e-6 * (1.0 + dd)) });
                if ok && !out.iter().any(|q2| d(q2.0, p) < 1e-6 && (q2.1 - rs).abs() < 1e-6) { out.push((p, rs)); }
            }
            break;
        }
    }
    out
}

/// Adds points so no piece of the line is longer than `step` (so it bends smoothly).
pub fn densify(pts: &[Pt], closed: bool, step: f64) -> Vec<Pt> {
    let n = pts.len();
    if n < 2 || !(step > 0.0) { return pts.to_vec(); }
    let mut out = vec![];
    for k in 0..if closed { n } else { n - 1 } {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let m = (d(a, b) / step).ceil().clamp(1.0, 10_000.0) as usize;
        for i in 0..m { let t = i as f64 / m as f64; out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)); }
    }
    if !closed { out.push(pts[n - 1]); }
    out
}

/// Warp: the box `b` mapped onto four corners (lower left, lower right, upper right, upper left).
pub fn warp4(p: Pt, b: [f64; 4], c: &[Pt; 4]) -> Pt {
    let (u, v) = ((p.0 - b[0]) / (b[2] - b[0]).max(1e-12), (p.1 - b[1]) / (b[3] - b[1]).max(1e-12));
    let lerp = |a: Pt, e: Pt, t: f64| (a.0 + (e.0 - a.0) * t, a.1 + (e.1 - a.1) * t);
    lerp(lerp(c[0], c[1], u), lerp(c[3], c[2], u), v)
}
/// Deform: the box `b` as a curved patch with a 4 by 4 grid of handles (bottom row first, left to right).
pub fn deform16(p: Pt, b: [f64; 4], c: &[Pt; 16]) -> Pt {
    let (u, v) = ((p.0 - b[0]) / (b[2] - b[0]).max(1e-12), (p.1 - b[1]) / (b[3] - b[1]).max(1e-12));
    let bern = |t: f64| { let s = 1.0 - t; [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t] };
    let (bu, bv) = (bern(u), bern(v));
    let mut q = (0.0, 0.0);
    for j in 0..4 { for i in 0..4 { let w = bu[i] * bv[j]; q.0 += w * c[j * 4 + i].0; q.1 += w * c[j * 4 + i].1; } }
    q
}
/// The handles that leave the box unchanged.
pub fn grid_handles(b: [f64; 4], n: usize) -> Vec<Pt> {
    (0..n).flat_map(|j| (0..n).map(move |i| (b[0] + (b[2] - b[0]) * i as f64 / (n - 1) as f64, b[1] + (b[3] - b[1]) * j as f64 / (n - 1) as f64))).collect()
}

/// Triangles that fill the even-odd area of the rings (for the Filled view on screen).
pub fn triangles(rings: &Rings) -> Vec<[Pt; 3]> {
    areas(rings).0.iter().flat_map(|p| p.earcut_triangles()).map(|t| [(t.v1().x, t.v1().y), (t.v2().x, t.v2().y), (t.v3().x, t.v3().y)]).collect()
}

/// Area inside the rings (even-odd).
pub fn area(rings: &Rings) -> f64 {
    use geo::Area;
    areas(rings).unsigned_area()
}
