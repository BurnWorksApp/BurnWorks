//! Corner Radius (Arrange > Corner Radius): rounds, cuts or hollows the sharp corners of any shape.
//!
//! - **Round**: an arc that meets both sides smoothly.
//! - **Inverted round**: a hollow arc round the corner point, like a notch taken out of the corner.
//! - **Chamfer**: a straight cut across the corner.
//!
//! Lines are lists of points, and curves are many short lines, so only points where the line turns by at least
//! `MIN_TURN` count as corners: the points along a curve are left alone. A radius too big for a corner's sides is
//! made smaller there, so neighbouring corners never overlap.

pub type Pt = (f64, f64);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Style { #[default] Round, Inverted, Chamfer }

/// A point counts as a corner when the line turns by at least this much there (degrees).
pub const MIN_TURN: f64 = 15.0;

/// The points of a line with its corners shaped by `style`, `r` mm in size. A closed line has no repeated end
/// point in `pts` (one is accepted and dropped). Returns the new points and how many corners were changed.
pub fn shape_corners(pts: &[Pt], closed: bool, r: f64, style: Style) -> (Vec<Pt>, usize) {
    let mut p: Vec<Pt> = Vec::with_capacity(pts.len());
    for &q in pts { if p.last().is_none_or(|l: &Pt| dist(*l, q) > 1e-9) { p.push(q); } }
    if closed && p.len() > 1 && dist(p[0], p[p.len() - 1]) <= 1e-9 { p.pop(); }
    let n = p.len();
    if r <= 0.0 || !r.is_finite() || n < 3 { return (p, 0); }
    let mut out = Vec::with_capacity(n * 4);
    let mut done = 0;
    for i in 0..n {
        let ends = !closed && (i == 0 || i == n - 1);
        if ends { out.push(p[i]); continue; }
        let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        match corner(a, b, c, r, style) {
            Some(v) => { out.extend(v); done += 1; }
            None => out.push(b),
        }
    }
    (out, done)
}

/// The points that take the place of corner `b` (between `a` and `c`), or None when `b` is not a corner.
fn corner(a: Pt, b: Pt, c: Pt, r: f64, style: Style) -> Option<Vec<Pt>> {
    let (la, lc) = (dist(a, b), dist(c, b));
    if la < 1e-9 || lc < 1e-9 { return None; }
    let u = ((a.0 - b.0) / la, (a.1 - b.1) / la);
    let v = ((c.0 - b.0) / lc, (c.1 - b.1) / lc);
    // The angle inside the corner, between the two sides.
    let inside = (u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos();
    let turn = std::f64::consts::PI - inside;
    if turn.to_degrees() < MIN_TURN || inside < 1e-3 { return None; }
    // How far along each side the new corner starts: at most half of either side, so corners never overlap.
    let half = (inside / 2.0).tan();
    let want = match style { Style::Round => r / half, Style::Inverted | Style::Chamfer => r };
    let t = want.min(la / 2.0).min(lc / 2.0);
    if t < 1e-6 { return None; }
    let p1 = (b.0 + u.0 * t, b.1 + u.1 * t);
    let p2 = (b.0 + v.0 * t, b.1 + v.1 * t);
    Some(match style {
        Style::Chamfer => vec![p1, p2],
        Style::Round => {
            // The arc's middle is along the line halfway between the sides, r / sin(half the corner) from it.
            let rr = t * half;
            let bis = norm((u.0 + v.0, u.1 + v.1))?;
            let k = rr / (inside / 2.0).sin();
            arc((b.0 + bis.0 * k, b.1 + bis.1 * k), rr, p1, p2)
        }
        Style::Inverted => arc(b, t, p1, p2),
    })
}

/// Points along the arc round `m` of radius `r` from `p1` to `p2`, the short way, ends included.
fn arc(m: Pt, r: f64, p1: Pt, p2: Pt) -> Vec<Pt> {
    let a1 = (p1.1 - m.1).atan2(p1.0 - m.0);
    let mut sweep = (p2.1 - m.1).atan2(p2.0 - m.0) - a1;
    while sweep > std::f64::consts::PI { sweep -= std::f64::consts::TAU; }
    while sweep < -std::f64::consts::PI { sweep += std::f64::consts::TAU; }
    // One point every 5 degrees, and closer together on big arcs (at most 0.2 mm apart).
    let steps = ((sweep.abs().to_degrees() / 5.0).ceil() as usize).max((sweep.abs() * r / 0.2).ceil() as usize).clamp(2, 720);
    let mut v = Vec::with_capacity(steps + 1);
    v.push(p1);
    for k in 1..steps { let a = a1 + sweep * k as f64 / steps as f64; v.push((m.0 + r * a.cos(), m.1 + r * a.sin())); }
    v.push(p2);
    v
}

fn dist(a: Pt, b: Pt) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }
fn norm(d: Pt) -> Option<Pt> { let l = d.0.hypot(d.1); if l < 1e-12 { None } else { Some((d.0 / l, d.1 / l)) } }
