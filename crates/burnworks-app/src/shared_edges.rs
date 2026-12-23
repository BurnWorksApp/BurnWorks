//! Remove Shared Edges (Tools > Remove Shared Edges, and Nesting's "Shared edges" option): where two shapes'
//! outlines run along each other (parts nested with no gap, a grid of squares), the second copy of the line is
//! taken out, so the laser cuts it once. That saves time and stops the edge being burned twice.
//!
//! Lines are lists of points. Two pieces of line count as the same edge when they point the same way (within
//! `ANGLE_DEG`, either direction), lie within `tol` of each other, and overlap along their length. The first shape
//! keeps its whole outline; later shapes lose the parts already cut. A shape that loses part of its outline becomes
//! open lines.

pub type Pt = (f64, f64);

/// Pieces of line closer than this in direction (degrees) can be the same edge.
pub const ANGLE_DEG: f64 = 1.0;
/// Pieces shorter than this (mm) that are left over are dropped.
const SCRAP: f64 = 0.05;

/// One piece of line kept so far, from `a` to `b`.
#[derive(Clone, Copy)]
struct Seg { a: Pt, b: Pt }

/// The lines of each shape (each line its points and whether it is closed), with edges already cut by an earlier
/// shape taken out of later ones. Returns the new lines of each shape, whether each changed, and the length removed.
pub fn remove_shared(shapes: &[Vec<(Vec<Pt>, bool)>], tol: f64) -> (Vec<Vec<(Vec<Pt>, bool)>>, Vec<bool>, f64) {
    let mut kept: Vec<Seg> = vec![];
    let mut out = Vec::with_capacity(shapes.len());
    let mut changed = Vec::with_capacity(shapes.len());
    let mut removed = 0.0;
    for lines in shapes {
        let mut mine: Vec<Seg> = vec![];
        let mut new_lines: Vec<(Vec<Pt>, bool)> = vec![];
        let mut any = false;
        for (pts, closed) in lines {
            let n = pts.len();
            if n < 2 { new_lines.push((pts.clone(), *closed)); continue; }
            let segs = if *closed { n } else { n - 1 };
            // Each segment's pieces that stay, in order along the line.
            let mut pieces: Vec<Vec<(f64, f64)>> = Vec::with_capacity(segs);
            for k in 0..segs {
                let (a, b) = (pts[k], pts[(k + 1) % n]);
                let len = dist(a, b);
                let mut keep = vec![(0.0, len)];
                if len > 1e-9 {
                    for s in &kept { if let Some((t0, t1)) = overlap(a, b, len, *s, tol) { keep = cut(&keep, t0, t1); } }
                }
                let left: f64 = keep.iter().map(|k| k.1 - k.0).sum();
                if len - left > SCRAP { any = true; removed += len - left; }
                pieces.push(keep);
            }
            // The line again, as one or more runs of what stays.
            let at = |k: usize, t: f64| { let (a, b) = (pts[k], pts[(k + 1) % n]); let len = dist(a, b).max(1e-12); (a.0 + (b.0 - a.0) * t / len, a.1 + (b.1 - a.1) * t / len) };
            let whole = pieces.iter().enumerate().all(|(k, p)| p.len() == 1 && p[0].0 <= 1e-9 && (p[0].1 - dist(pts[k], pts[(k + 1) % n])).abs() <= 1e-9);
            if whole { new_lines.push((pts.clone(), *closed)); }
            else {
                let mut runs: Vec<Vec<Pt>> = vec![];
                let mut cur: Vec<Pt> = vec![];
                for (k, p) in pieces.iter().enumerate() {
                    let len = dist(pts[k], pts[(k + 1) % n]);
                    for &(t0, t1) in p {
                        if t1 - t0 < SCRAP { continue; }
                        let (s0, s1) = (at(k, t0), at(k, t1));
                        if cur.last().is_some_and(|l| dist(*l, s0) <= 1e-9) { cur.push(s1); } else { if cur.len() > 1 { runs.push(std::mem::take(&mut cur)); } cur = vec![s0, s1]; }
                        if t1 < len - 1e-9 { if cur.len() > 1 { runs.push(std::mem::take(&mut cur)); } cur.clear(); }
                    }
                    if p.is_empty() || p.last().is_some_and(|l| l.1 < len - 1e-9) { if cur.len() > 1 { runs.push(std::mem::take(&mut cur)); } cur.clear(); }
                }
                if cur.len() > 1 { runs.push(cur); }
                // A closed line whose start was kept: join the last run onto the first.
                if *closed && runs.len() > 1 && dist(runs[runs.len() - 1][runs[runs.len() - 1].len() - 1], runs[0][0]) <= 1e-9 {
                    let last = runs.pop().unwrap_or_default();
                    let first = std::mem::take(&mut runs[0]);
                    runs[0] = last.into_iter().chain(first.into_iter().skip(1)).collect();
                }
                new_lines.extend(runs.into_iter().map(|r| (r, false)));
            }
            for k in 0..segs { mine.push(Seg { a: pts[k], b: pts[(k + 1) % n] }); }
        }
        kept.extend(mine);
        out.push(new_lines);
        changed.push(any);
    }
    (out, changed, removed)
}

/// Where along segment a-b (from `a`, in mm) the kept piece `s` lies on top of it, when they are the same edge.
fn overlap(a: Pt, b: Pt, len: f64, s: Seg, tol: f64) -> Option<(f64, f64)> {
    let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let sl = dist(s.a, s.b);
    if sl < 1e-9 { return None; }
    let e = ((s.b.0 - s.a.0) / sl, (s.b.1 - s.a.1) / sl);
    // Same direction either way.
    if (d.0 * e.1 - d.1 * e.0).abs() > ANGLE_DEG.to_radians().sin() { return None; }
    // Both ends of the kept piece close to the line through a-b.
    let off = |q: Pt| ((q.0 - a.0) * d.1 - (q.1 - a.1) * d.0).abs();
    if off(s.a) > tol || off(s.b) > tol { return None; }
    let along = |q: Pt| (q.0 - a.0) * d.0 + (q.1 - a.1) * d.1;
    let (t0, t1) = { let (x, y) = (along(s.a), along(s.b)); (x.min(y).max(0.0), x.max(y).min(len)) };
    (t1 - t0 > 1e-9).then_some((t0, t1))
}

/// The pieces `keep` with t0..t1 taken out.
fn cut(keep: &[(f64, f64)], t0: f64, t1: f64) -> Vec<(f64, f64)> {
    let mut v = vec![];
    for &(a, b) in keep {
        if t1 <= a || t0 >= b { v.push((a, b)); continue; }
        if t0 > a { v.push((a, t0)); }
        if t1 < b { v.push((t1, b)); }
    }
    v
}

fn dist(a: Pt, b: Pt) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }
