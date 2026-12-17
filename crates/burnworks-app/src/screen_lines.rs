//! Lines for the screen: from all the points of a shape, only those that can be seen. A big trace has a million
//! points, most of them closer together than a screen pixel; drawing them all made the window slow. What is left out
//! never moves a line by more than 0.2 of a point on screen. Nothing here changes the design or the job.

use super::*;

/// The most sideways, and the most short of the farthest point; together a drawn line is
/// never more than 0.2 of a screen point off the true one.
const PART: f32 = 0.14;

/// Which sides of the view a point is beyond (0: in view).
fn beyond(p: Pos2, v: Rect) -> u8 { (p.x < v.left()) as u8 | ((p.x > v.right()) as u8) << 1 | ((p.y < v.top()) as u8) << 2 | ((p.y > v.bottom()) as u8) << 3 }
fn cross(a: Vec2, b: Vec2) -> f32 { a.x * b.y - a.y * b.x }

/// Leaves out points that lie on the way: from the last kept point, all directions that pass close enough to every
/// point since form a narrowing cone; the first point outside it starts a new line.
struct Thin { out: Vec<Pos2>, last: Pos2, cone: Option<(Vec2, Vec2)>, far: f32 }
impl Thin {
    fn push(&mut self, p: Pos2) {
        let Some(&a) = self.out.last() else { self.out.push(p); self.last = p; return };
        if !self.fits(a, p) {
            self.out.push(self.last);
            (self.cone, self.far) = (None, 0.0);
            self.fits(self.last, p);
        }
        self.last = p;
    }
    fn fits(&mut self, a: Pos2, p: Pos2) -> bool {
        let d = p - a;
        let n = d.length();
        // Turning back: the line must still reach the farthest point.
        if n < self.far - PART { return false; }
        if n <= PART { if self.far > PART { return false; } self.far = self.far.max(n); return true; }
        let u = d / n;
        let s = PART / n;
        let c = (1.0 - s * s).sqrt();
        let (lo, hi) = (Vec2::new(u.x * c + u.y * s, u.y * c - u.x * s), Vec2::new(u.x * c - u.y * s, u.y * c + u.x * s));
        self.cone = Some(match self.cone {
            None => (lo, hi),
            Some((l, h)) => {
                if !(cross(l, u) >= 0.0 && cross(u, h) >= 0.0 && l.dot(u) > 0.0) { return false; }
                (if cross(l, lo) > 0.0 { lo } else { l }, if cross(h, hi) < 0.0 { hi } else { h })
            }
        });
        self.far = self.far.max(n);
        true
    }
}

/// The line through `pts` as it must be drawn in `view`, or None when none of it can be seen.
pub fn seen(pts: impl Iterator<Item = Pos2>, view: Rect) -> Option<Vec<Pos2>> {
    let mut t = Thin { out: vec![], last: Pos2::ZERO, cone: None, far: 0.0 };
    let mut b = Rect::NOTHING;
    let (mut all, mut n) = (15u8, 0usize);
    // Points beyond the same side of the view one after another: only the first and the last of them matter.
    let mut wait: Option<(Pos2, u8)> = None;
    let mut run = 0u8;
    for p in pts {
        n += 1;
        b.extend_with(p);
        let c = beyond(p, view);
        all &= c;
        if n > 1 && run & c != 0 { run &= c; wait = Some((p, c)); continue; }
        if let Some((q, qc)) = wait.take() { t.push(q); if qc & c != 0 { run = qc & c; wait = Some((p, c)); continue; } }
        t.push(p);
        run = c;
    }
    if let Some((q, _)) = wait { t.push(q); }
    if n < 2 || all != 0 { return None; }
    // Smaller than a pixel: still a dot, so a shape never disappears when zoomed out.
    if b.width().max(b.height()) < 1.0 { let c = b.center(); return Some(vec![c - Vec2::new(0.5, 0.0), c + Vec2::new(0.5, 0.0)]); }
    if t.out.last() != Some(&t.last) { t.out.push(t.last); }
    Some(t.out)
}

/// The lines of one shape as last drawn, kept until the shape or the view changes.
pub struct Kept { of: Obj, at: (Pt, f32, Rect), lines: Vec<(Vec<Pos2>, bool)> }

/// Draws the outlines of `o`. `at`: the view (middle, zoom, place on screen) that `to` goes by.
pub fn draw(pa: &egui::Painter, kept: &mut Option<Kept>, o: &Obj, to: &dyn Fn(Pt) -> Pos2, at: (Pt, f32, Rect), st: Stroke) {
    let same = kept.as_ref().is_some_and(|k| k.of == *o);
    if !same || kept.as_ref().is_some_and(|k| k.at != at) {
        let mut lines = vec![];
        o.each_line(|pts, m, closed| if let Some(v) = seen(pts.iter().map(|p| to(ap(m, *p))), at.2) { lines.push((v, closed)); });
        match kept { Some(k) if same => { k.at = at; k.lines = lines; } _ => *kept = Some(Kept { of: o.clone(), at, lines }) }
    }
    for (v, closed) in kept.iter().flat_map(|k| &k.lines) { pa.add(if *closed { egui::Shape::closed_line(v.clone(), st) } else { egui::Shape::line(v.clone(), st) }); }
}
