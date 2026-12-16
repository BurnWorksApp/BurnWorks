use crate::model::Path;
use burnworks_core::checker::Pt;
use geo::{Buffer, Coord, LineString, MultiPolygon, Polygon};

pub fn d(a: Pt, b: Pt) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }

pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Path { Path { pts: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], closed: true } }

pub fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64, tol: f64) -> Path {
    let r = rx.abs().max(ry.abs()).max(1e-6);
    // A multiple of 4, so there is a point at each end of both axes and the size is exact.
    let n = ((std::f64::consts::PI / (1.0 - (tol / r).min(0.5)).acos()).ceil().clamp(8.0, 2000.0) as usize).next_multiple_of(4);
    Path { pts: (0..n).map(|i| { let a = i as f64 * std::f64::consts::TAU / n as f64; (cx + rx * a.cos(), cy + ry * a.sin()) }).collect(), closed: true }
}

/// Cubic curve as straight pieces, end point included, start point not.
pub fn cubic(p0: Pt, p1: Pt, p2: Pt, p3: Pt, tol: f64, out: &mut Vec<Pt>) {
    let dd = |a: Pt, b: Pt, c: Pt| (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1);
    let n = (0.75 * dd(p0, p1, p2).max(dd(p1, p2, p3)) / tol.max(1e-4)).sqrt().ceil().clamp(1.0, 1000.0) as usize;
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        let (a, b, c, e) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push((a * p0.0 + b * p1.0 + c * p2.0 + e * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + e * p3.1));
    }
}

pub fn inside(r: &[Pt], (x, y): Pt) -> bool {
    let mut c = false;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) { c = !c; }
    }
    c
}

/// How many other closed rings contain this one.
pub fn depth(rings: &[&Vec<Pt>], i: usize) -> usize { (0..rings.len()).filter(|&j| j != i && inside(rings[j], rings[i][0])).count() }

/// Even-odd rings as solid areas with holes.
pub fn areas(rings: &[Vec<Pt>]) -> MultiPolygon<f64> {
    let refs: Vec<&Vec<Pt>> = rings.iter().filter(|r| r.len() > 2).collect();
    let dep: Vec<usize> = (0..refs.len()).map(|i| depth(&refs, i)).collect();
    let ls = |r: &Vec<Pt>| LineString::from(r.iter().chain(r.first()).map(|p| Coord { x: p.0, y: p.1 }).collect::<Vec<_>>());
    MultiPolygon((0..refs.len()).filter(|&i| dep[i] % 2 == 0).map(|i| {
        let holes = (0..refs.len()).filter(|&j| dep[j] == dep[i] + 1 && inside(refs[i], refs[j][0])).map(|j| ls(refs[j])).collect();
        Polygon::new(ls(refs[i]), holes)
    }).collect())
}

/// Grow (+) or shrink (-) areas.
pub fn offset(rings: &[Vec<Pt>], dist: f64) -> Vec<Vec<Pt>> {
    let mp = areas(rings).buffer(dist);
    mp.0.iter().flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors())).map(|l| { let mut v: Vec<Pt> = l.0.iter().map(|c| (c.x, c.y)).collect(); v.pop(); v }).filter(|v| v.len() > 2).collect()
}

/// Scan lines across even-odd rings: one list of (start, end) spans per line.
pub fn hatch(rings: &[Vec<Pt>], interval: f64, angle_deg: f64) -> Vec<Vec<(Pt, Pt)>> {
    let (s, c) = angle_deg.to_radians().sin_cos();
    let rot: Vec<Vec<Pt>> = rings.iter().map(|r| r.iter().map(|p| (p.0 * c + p.1 * s, -p.0 * s + p.1 * c)).collect()).collect();
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for p in rot.iter().flatten() { lo = lo.min(p.1); hi = hi.max(p.1); }
    if lo > hi || interval <= 0.0 { return vec![]; }
    let n = ((hi - lo) / interval).ceil().max(1.0) as usize;
    let mut rows: Vec<Vec<f64>> = vec![vec![]; n];
    for r in &rot {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            if a.1 == b.1 { continue; }
            let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
            // One row early on purpose: the exact test below decides, so rounding cannot lose a row.
            let first = ((y0 - lo) / interval - 1.5).floor().max(0.0) as usize;
            for (k, row) in rows.iter_mut().enumerate().skip(first) {
                let y = lo + (k as f64 + 0.5) * interval;
                if y >= y1 { break; }
                if y >= y0 { row.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0)); }
            }
        }
    }
    let back = |x: f64, y: f64| (x * c - y * s, x * s + y * c);
    rows.into_iter().enumerate().map(|(k, mut xs)| {
        xs.sort_by(f64::total_cmp);
        let y = lo + (k as f64 + 0.5) * interval;
        xs.chunks_exact(2).filter(|w| w[1] - w[0] > 0.002).map(|w| (back(w[0], y), back(w[1], y))).collect()
    }).filter(|v: &Vec<_>| !v.is_empty()).collect()
}

/// Splits a path into burned pieces. Gap positions are measured along the path.
pub fn with_gaps(pts: &[Pt], gaps: &[(f64, f64)]) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = vec![vec![]];
    let mut at = 0.0;
    for w in pts.windows(2) {
        let l = d(w[0], w[1]);
        let mut cuts = vec![0.0, l];
        for g in gaps { for e in [g.0 - at, g.1 - at] { if e > 0.0 && e < l { cuts.push(e); } } }
        cuts.sort_by(f64::total_cmp);
        for c in cuts.windows(2) {
            if c[1] - c[0] < 1e-9 { continue; }
            let m = at + (c[0] + c[1]) / 2.0;
            let p = |t: f64| (w[0].0 + (w[1].0 - w[0].0) * t / l, w[0].1 + (w[1].1 - w[0].1) * t / l);
            if gaps.iter().any(|g| m > g.0 && m < g.1) {
                if !out.last().unwrap().is_empty() { out.push(vec![]); }
            } else {
                let v = out.last_mut().unwrap();
                if v.is_empty() { v.push(p(c[0])); }
                v.push(p(c[1]));
            }
        }
        at += l;
    }
    out.retain(|v| v.len() > 1);
    out
}
