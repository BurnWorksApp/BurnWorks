//! Curve tools (Tools > Curve Tools):
//! - Blend Curves: two open lines are joined at their nearest ends by a smooth curve that leaves each line in the
//!   direction it was going, so there is no kink where they meet. Bulge sets how far the curve swings out.
//! - Smooth Curve: takes the wobble out of shaky lines (freehand, traced pictures) and leaves real corners sharp.
//!   Strength sets how much; corners sharper than the angle you choose stay corners. The line keeps its ends.

use crate::doc::Editor;
use burnworks_core::checker::Pt;

fn sub(a: Pt, b: Pt) -> Pt { (a.0 - b.0, a.1 - b.1) }
fn len(a: Pt) -> f64 { a.0.hypot(a.1) }
fn unit(a: Pt) -> Pt { let l = len(a); if l < 1e-12 { (0.0, 0.0) } else { (a.0 / l, a.1 / l) } }

/// The direction a line leaves its last point, from the last stretch of at least `reach` mm (so a tiny wobble at
/// the very end does not swing it).
fn end_dir(p: &[Pt], reach: f64) -> Pt {
    let e = p[p.len() - 1];
    for q in p.iter().rev().skip(1) { if len(sub(e, *q)) >= reach { return unit(sub(e, *q)); } }
    unit(sub(e, p[0]))
}

/// A cubic curve from `a` to `b` sampled into `n` + 1 points: it leaves `a` along `da` and arrives at `b` along `db`.
pub fn cubic(a: Pt, da: Pt, b: Pt, db: Pt, bulge: f64, n: usize) -> Vec<Pt> {
    let h = len(sub(b, a)) / 3.0 * bulge.clamp(0.1, 3.0);
    let (c1, c2) = ((a.0 + da.0 * h, a.1 + da.1 * h), (b.0 - db.0 * h, b.1 - db.1 * h));
    (0..=n).map(|k| {
        let t = k as f64 / n as f64; let u = 1.0 - t;
        let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (w0 * a.0 + w1 * c1.0 + w2 * c2.0 + w3 * b.0, w0 * a.1 + w1 * c1.1 + w2 * c2.1 + w3 * b.1)
    }).collect()
}

/// Two open lines joined at their nearest ends by a smooth blend. `join`: one line (first, blend, second);
/// otherwise only the blend. None when either line has fewer than two points.
pub fn blend(a: &[Pt], b: &[Pt], bulge: f64, join: bool) -> Option<Vec<Pt>> {
    if a.len() < 2 || b.len() < 2 { return None; }
    // Turn both so `a` ends and `b` starts at the nearest pair of ends.
    let mut best = (f64::MAX, false, false);
    for ra in [false, true] { for rb in [false, true] {
        let ea = if ra { a[0] } else { a[a.len() - 1] };
        let sb = if rb { b[b.len() - 1] } else { b[0] };
        let d = len(sub(ea, sb)); if d < best.0 { best = (d, ra, rb); }
    } }
    let mut a: Vec<Pt> = a.to_vec(); let mut b: Vec<Pt> = b.to_vec();
    if best.1 { a.reverse(); } if best.2 { b.reverse(); }
    let reach = (best.0 / 20.0).max(0.05);
    let da = end_dir(&a, reach);
    let rb: Vec<Pt> = b.iter().rev().copied().collect();
    let db = { let d = end_dir(&rb, reach); (-d.0, -d.1) };
    let c = cubic(a[a.len() - 1], da, b[0], db, bulge, 48);
    if !join { return Some(c); }
    let mut out = a; out.extend_from_slice(&c[1..c.len() - 1]); out.extend(b);
    Some(out)
}

/// The turn at point `i` (0 straight, 180 doubling back), in degrees.
fn turn(p: Pt, q: Pt, r: Pt) -> f64 {
    let (u, v) = (unit(sub(q, p)), unit(sub(r, q)));
    (u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos().to_degrees()
}

/// Points along `p` every `step` mm (its first and last kept).
fn resample(p: &[Pt], step: f64) -> Vec<Pt> {
    let mut out = vec![p[0]];
    let mut carry = 0.0;
    for w in p.windows(2) {
        let l = len(sub(w[1], w[0]));
        if l < 1e-12 { continue; }
        let mut t = step - carry;
        while t < l { out.push((w[0].0 + (w[1].0 - w[0].0) * t / l, w[0].1 + (w[1].1 - w[0].1) * t / l)); t += step; }
        carry = l - (t - step);
    }
    let last = p[p.len() - 1];
    if len(sub(*out.last().unwrap(), last)) > step * 0.3 { out.push(last); } else { *out.last_mut().unwrap() = last; }
    out
}

/// Shaky line `p` made smooth: corners turning more than `corner` degrees stay sharp, ends stay put. `strength`
/// 1 to 10. The wobble is smoothed out without the line shrinking (two-step smoothing, in then out).
pub fn smooth_keep_corners(p: &[Pt], closed: bool, strength: u32, corner: f64) -> Vec<Pt> {
    if p.len() < 3 { return p.to_vec(); }
    let total: f64 = p.windows(2).map(|w| len(sub(w[1], w[0]))).sum::<f64>() + if closed { len(sub(p[0], p[p.len() - 1])) } else { 0.0 };
    if total < 1e-9 { return p.to_vec(); }
    // A closed line is opened at its sharpest point (or anywhere when it has none) and closed again at the end.
    let mut pts: Vec<Pt> = p.to_vec();
    if closed {
        let n = pts.len();
        let k = (0..n).max_by(|&i, &j| turn(pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]).total_cmp(&turn(pts[(j + n - 1) % n], pts[j], pts[(j + 1) % n]))).unwrap_or(0);
        pts.rotate_left(k); pts.push(pts[0]);
    }
    // Corners: a turn of more than `corner` degrees measured over a short reach (so jitter is not a corner).
    let reach = (total / 100.0).max(1.5).min(total / 6.0);
    let back = |i: usize| { let mut j = i; while j > 0 && len(sub(pts[i], pts[j])) < reach { j -= 1; } j };
    let fwd = |i: usize| { let mut j = i; while j + 1 < pts.len() && len(sub(pts[i], pts[j])) < reach { j += 1; } j };
    let mut cut = vec![0usize];
    for i in 1..pts.len() - 1 {
        let (a, b) = (back(i), fwd(i));
        if a < i && b > i && turn(pts[a], pts[i], pts[b]) > corner && turn(pts[i - 1], pts[i], pts[i + 1]) > corner * 0.5 && cut.last().is_none_or(|&c| len(sub(pts[i], pts[c])) > reach) { cut.push(i); }
    }
    cut.push(pts.len() - 1);
    // Each piece between corners is averaged along its length (a Gaussian of `sigma` mm), mirrored at its ends so
    // the ends stay exactly where they are and straight pieces stay straight.
    let sigma = (strength.clamp(1, 10) as f64 * 0.3).min(total / 8.0);
    let step = (total / 400.0).clamp(0.02, 1.0).min(sigma / 2.0);
    // A closed line with no corners has no fixed point: it is smoothed all the way round.
    if closed && cut.len() == 2 {
        let r = resample(&pts, step);
        let r = &r[..r.len() - 1];
        let n = r.len() as isize;
        let sd = sigma / step;
        let half = ((3.0 * sd).ceil() as isize).min(n / 2);
        let kern: Vec<f64> = (-half..=half).map(|k| (-(k as f64 * k as f64) / (2.0 * sd * sd)).exp()).collect();
        let sw: f64 = kern.iter().sum();
        let out: Vec<Pt> = (0..n).map(|i| {
            let (mut sx, mut sy) = (0.0, 0.0);
            for (j, wk) in kern.iter().enumerate() { let p = r[(i + j as isize - half).rem_euclid(n) as usize]; sx += p.0 * wk; sy += p.1 * wk; }
            (sx / sw, sy / sw)
        }).collect();
        return crate::doc::shapeops::tidy(&out, true, 0.01);
    }    let mut out: Vec<Pt> = vec![];
    for w in cut.windows(2) {
        let piece = &pts[w[0]..=w[1]];
        let r = resample(piece, step);
        let n = r.len();
        let sd = sigma / step;
        let half = (3.0 * sd).ceil() as isize;
        let kern: Vec<f64> = (-half..=half).map(|k| (-(k as f64 * k as f64) / (2.0 * sd * sd)).exp()).collect();
        let at = |k: isize| -> Pt {
            let last = n as isize - 1;
            if k < 0 { let m = r[(-k).min(last) as usize]; (2.0 * r[0].0 - m.0, 2.0 * r[0].1 - m.1) }
            else if k > last { let m = r[(2 * last - k).max(0) as usize]; (2.0 * r[n - 1].0 - m.0, 2.0 * r[n - 1].1 - m.1) }
            else { r[k as usize] }
        };
        let mut q = r.clone();
        if n > 2 {
            for (i, qi) in q.iter_mut().enumerate().take(n - 1).skip(1) {
                let (mut sx, mut sy, mut sw) = (0.0, 0.0, 0.0);
                for (j, wk) in kern.iter().enumerate() { let p = at(i as isize + j as isize - half); sx += p.0 * wk; sy += p.1 * wk; sw += wk; }
                *qi = (sx / sw, sy / sw);
            }
        }
        if out.is_empty() { out = q; } else { out.extend_from_slice(&q[1..]); }
    }
    if closed { out.pop(); }
    crate::doc::shapeops::tidy(&out, closed, 0.01)
}

impl Editor {
    /// Blend Curves on the two selected open lines. Undo puts them back.
    pub fn blend_curves(&mut self, bulge: f64, join: bool) -> Result<String, String> {
        let (s, lines, layer) = self.lines_sel();
        let open: Vec<&(Vec<Pt>, bool)> = lines.iter().filter(|l| !l.1).collect();
        if lines.len() != 2 || open.len() != 2 { return Err("Select two open lines (lines whose ends do not meet), then Blend.".into()); }
        let c = blend(&open[0].0, &open[1].0, bulge, join).ok_or("Those lines are too short to blend.")?;
        if join { self.put_lines(&s, vec![(c, false)], layer); Ok("The two lines are now one, joined by a smooth curve.".into()) }
        else { let mut keep = lines.clone(); keep.push((c, false)); self.put_lines(&s, keep, layer); Ok("Added a smooth curve between the two lines.".into()) }
    }
    /// Smooth Curve on the selected lines. Returns how many lines were smoothed.
    pub fn smooth_curves(&mut self, strength: u32, corner: f64) -> usize {
        let (s, lines, layer) = self.lines_sel();
        if lines.is_empty() { return 0; }
        let n = lines.len();
        let t = lines.into_iter().map(|(p, c)| (smooth_keep_corners(&p, c, strength, corner), c)).collect();
        self.put_lines(&s, t, layer);
        n
    }
}
