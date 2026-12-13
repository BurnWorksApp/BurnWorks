//! Sketches: points joined by lines, three-point arcs and fit-point splines, held in shape by rules.
//!
//! A rule is one of: level, upright, parallel, square (at right angles), equal, tangent (a smooth join), a point
//! on a line or arc, a fixed point, or a dimension (a length, across, up, radius or angle). Dimensions may be typed
//! as sums that use named parameters ("width / 2 + 3"). A point shared by two lines joins ("snaps") them;
//! un-snapping gives each line its own point again.
//!
//! Everything here is plain geometry; the canvas tools are in sketch_ui.rs. Sizes are millimetres and angles
//! degrees. Nothing here can turn the laser on: a sketch only ever becomes outlines, like any other shape.

use burnworks_job::geom;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

pub type Pt = (f64, f64);

/// Limits that keep a damaged or huge sketch from hanging the program.
pub const MAX_POINTS: usize = 50_000;
pub const MAX_RULES: usize = 20_000;
pub const MAX_PARAMS: usize = 200;
/// Largest size a dimension may have (mm).
pub const MAX_SIZE: f64 = 100_000.0;
/// Flattening tolerance (mm) when curves become straight pieces.
const TOL: f64 = 0.01;
/// Direction rules are measured as sideways error over this many mm.
const L: f64 = 10.0;
/// A rule counts as met when it is out by less than this (mm).
pub const MET: f64 = 1e-6;

/// A piece of a sketch, by the numbers of its points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Ent {
    Line { a: usize, b: usize },
    /// From `a` to `b`, passing through `m`.
    Arc { a: usize, m: usize, b: usize },
    /// A smooth curve through every point in turn. Closed: it runs on from the last point back to the first.
    Spline { pts: Vec<usize>, closed: bool },
}

/// Which way a length is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dir { Straight, Across, Up }

/// A rule the sketch keeps true. `e`: a piece; `p`, `a`, `b`: points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Con {
    /// Two points at the same height (level), or straight above each other (upright).
    Level { a: usize, b: usize, upright: bool },
    Parallel { e1: usize, e2: usize },
    Square { e1: usize, e2: usize },
    /// Two lines the same length, or two arcs the same radius.
    Equal { e1: usize, e2: usize },
    /// Two pieces meet smoothly where they join; or a line or arc just touches an arc.
    Tangent { e1: usize, e2: usize },
    /// A point lies on a line (or the line carried on) or on an arc's circle.
    On { p: usize, e: usize },
    Fixed { p: usize, at: Pt },
    Length { a: usize, b: usize, how: Dir, value: String },
    Radius { e: usize, value: String },
    /// The angle between two lines, in degrees.
    Angle { e1: usize, e2: usize, value: String },
    /// Points `a` and `b` are mirror images of each other across line `e`.
    Mirror { a: usize, b: usize, e: usize },
}

/// A named value that dimensions can use.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param { pub name: String, pub expr: String }

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Sketch {
    pub pts: Vec<Pt>,
    pub ents: Vec<Ent>,
    #[serde(default)]
    pub cons: Vec<Con>,
    #[serde(default)]
    pub params: Vec<Param>,
    /// Construction pieces: they hold rules and guide drawing, but never burn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<usize>,
}

/// A straight piece or a curve, for export.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg { Line(Pt), Cubic(Pt, Pt, Pt) }

// ---------- small vector maths ----------

fn sub(a: Pt, b: Pt) -> Pt { (a.0 - b.0, a.1 - b.1) }
fn add(a: Pt, b: Pt) -> Pt { (a.0 + b.0, a.1 + b.1) }
fn scale(a: Pt, k: f64) -> Pt { (a.0 * k, a.1 * k) }
fn dot(a: Pt, b: Pt) -> f64 { a.0 * b.0 + a.1 * b.1 }
fn cross(a: Pt, b: Pt) -> f64 { a.0 * b.1 - a.1 * b.0 }
fn len(a: Pt) -> f64 { a.0.hypot(a.1) }
fn unit(a: Pt) -> Pt { let l = len(a); if l > 1e-12 { (a.0 / l, a.1 / l) } else { (0.0, 0.0) } }
fn perp(a: Pt) -> Pt { (-a.1, a.0) }
pub fn dist(a: Pt, b: Pt) -> f64 { len(sub(a, b)) }

/// The circle through three points: centre and radius. None when they are in a straight line.
pub fn circle3(a: Pt, m: Pt, b: Pt) -> Option<(Pt, f64)> {
    let d = 2.0 * (a.0 * (m.1 - b.1) + m.0 * (b.1 - a.1) + b.0 * (a.1 - m.1));
    let s = dist(a, b).max(dist(a, m)).max(dist(m, b)).max(1e-9);
    if d.abs() < 1e-9 * s * s { return None; }
    let (a2, m2, b2) = (dot(a, a), dot(m, m), dot(b, b));
    let c = ((a2 * (m.1 - b.1) + m2 * (b.1 - a.1) + b2 * (a.1 - m.1)) / d, (a2 * (b.0 - m.0) + m2 * (a.0 - b.0) + b2 * (m.0 - a.0)) / d);
    Some((c, dist(a, c)))
}

/// Start angle and signed sweep (anticlockwise +) of the arc round `c` from `a` through `m` to `b`.
fn sweep(c: Pt, a: Pt, m: Pt, b: Pt) -> (f64, f64) {
    let ang = |p: Pt| (p.1 - c.1).atan2(p.0 - c.0);
    let (ta, tm, tb) = (ang(a), ang(m), ang(b));
    let ccw = |from: f64, to: f64| (to - from).rem_euclid(TAU);
    let s = ccw(ta, tb);
    if ccw(ta, tm) <= s { (ta, s) } else { (ta, s - TAU) }
}

/// An arc as straight pieces from `a` to `b` (both included).
fn arc_line(a: Pt, m: Pt, b: Pt) -> Vec<Pt> {
    let Some((c, r)) = circle3(a, m, b) else { return vec![a, b] };
    let (t0, sw) = sweep(c, a, m, b);
    let step = if r > TOL { 2.0 * (1.0 - TOL / r).acos() } else { PI / 2.0 };
    let n = ((sw.abs() / step.max(1e-4)).ceil() as usize).clamp(2, 4000);
    let mut v: Vec<Pt> = (0..=n).map(|i| { let t = t0 + sw * i as f64 / n as f64; (c.0 + r * t.cos(), c.1 + r * t.sin()) }).collect();
    v[0] = a; v[n] = b;
    v
}

/// An arc as cubic curves (each at most a quarter turn), starting at `a`.
fn arc_cubics(a: Pt, m: Pt, b: Pt) -> Vec<Seg> {
    let Some((c, r)) = circle3(a, m, b) else { return vec![Seg::Line(b)] };
    let (t0, sw) = sweep(c, a, m, b);
    let n = ((sw.abs() / (PI / 2.0)).ceil() as usize).max(1);
    let d = sw / n as f64;
    let k = 4.0 / 3.0 * (d / 4.0).tan();
    let at = |t: f64| (c.0 + r * t.cos(), c.1 + r * t.sin());
    (0..n).map(|i| {
        let (s, e) = (t0 + d * i as f64, t0 + d * (i + 1) as f64);
        let (p0, p3) = (at(s), if i + 1 == n { b } else { at(e) });
        let c1 = add(p0, scale((-s.sin(), s.cos()), k * r));
        let c2 = add(p3, scale((e.sin(), -e.cos()), k * r));
        Seg::Cubic(c1, c2, p3)
    }).collect()
}

// ---------- splines ----------

/// Solves a tridiagonal system: sub-diagonal `a` (a[0] unused), diagonal `b`, super-diagonal `c` (last unused).
fn tri(a: &[f64], b: &[f64], c: &[f64], d: &[Pt]) -> Vec<Pt> {
    let n = d.len();
    let mut cp = vec![0.0; n];
    let mut dp = vec![(0.0, 0.0); n];
    for i in 0..n {
        let m = b[i] - if i > 0 { a[i] * cp[i - 1] } else { 0.0 };
        let m = if m.abs() < 1e-300 { 1e-300 } else { m };
        cp[i] = if i + 1 < n { c[i] / m } else { 0.0 };
        dp[i] = scale(sub(d[i], if i > 0 { scale(dp[i - 1], a[i]) } else { (0.0, 0.0) }), 1.0 / m);
    }
    for i in (0..n.saturating_sub(1)).rev() { dp[i] = sub(dp[i], scale(dp[i + 1], cp[i])); }
    dp
}

/// A tridiagonal system with corners: `alpha` bottom-left, `beta` top-right (Sherman-Morrison).
fn cyclic(a: &[f64], b: &[f64], c: &[f64], alpha: f64, beta: f64, d: &[Pt]) -> Vec<Pt> {
    let n = d.len();
    let gamma = -b[0];
    let mut bb = b.to_vec();
    bb[0] = b[0] - gamma;
    bb[n - 1] = b[n - 1] - alpha * beta / gamma;
    let x = tri(a, &bb, c, d);
    let mut u = vec![(0.0, 0.0); n];
    u[0] = (gamma, 0.0);
    u[n - 1] = (alpha, 0.0);
    let z: Vec<f64> = tri(a, &bb, c, &u).into_iter().map(|p| p.0).collect();
    let k = 1.0 + z[0] + beta * z[n - 1] / gamma;
    let f = scale(add(x[0], scale(x[n - 1], beta / gamma)), 1.0 / k);
    x.iter().zip(&z).map(|(xi, zi)| sub(*xi, scale(f, *zi))).collect()
}

/// A smooth curve (continuous in bend) through `p`, spaced by distance along it: the slope at each point.
/// `d0` and `d1`: the direction it must leave the first point and arrive at the last (open curves only).
/// Points one on top of the other count once.
pub fn spline_slopes(p: &[Pt], closed: bool, d0: Option<Pt>, d1: Option<Pt>) -> (Vec<Pt>, Vec<f64>, Vec<Pt>) {
    let mut q: Vec<Pt> = p.to_vec();
    q.dedup_by(|x, y| dist(*x, *y) < 1e-9);
    if closed && q.len() > 1 && dist(q[0], q[q.len() - 1]) < 1e-9 { q.pop(); }
    let n = q.len();
    if n < 2 { return (q, vec![], vec![(0.0, 0.0); n]); }
    let closed = closed && n >= 3;
    let segs = if closed { n } else { n - 1 };
    let h: Vec<f64> = (0..segs).map(|i| dist(q[i], q[(i + 1) % n]).max(1e-9)).collect();
    let (mut a, mut b, mut c, mut r) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![(0.0, 0.0); n]);
    for i in 0..n {
        let first = i == 0 && !closed;
        let last = i == n - 1 && !closed;
        if first {
            match d0 { Some(d) => { b[0] = 1.0; r[0] = unit(d); } None => { b[0] = 2.0; c[0] = 1.0; r[0] = scale(sub(q[1], q[0]), 3.0 / h[0]); } }
        } else if last {
            match d1 { Some(d) => { b[i] = 1.0; r[i] = unit(d); } None => { a[i] = 1.0; b[i] = 2.0; r[i] = scale(sub(q[i], q[i - 1]), 3.0 / h[i - 1]); } }
        } else {
            let (hp, hn) = (h[(i + segs - 1) % segs], h[i]);
            let (pp, pn) = (q[(i + n - 1) % n], q[(i + 1) % n]);
            a[i] = 1.0 / hp; b[i] = 2.0 * (1.0 / hp + 1.0 / hn); c[i] = 1.0 / hn;
            r[i] = scale(add(scale(sub(q[i], pp), 1.0 / (hp * hp)), scale(sub(pn, q[i]), 1.0 / (hn * hn))), 3.0);
        }
    }
    let d = if closed { let (al, be) = (a[0], c[n - 1]); cyclic(&a, &b, &c, be, al, &r) } else { tri(&a, &b, &c, &r) };
    (q, h, d)
}

/// The curve through `p` as cubic pieces (Bezier control points), starting at the first point.
fn spline_cubics(p: &[Pt], closed: bool, d0: Option<Pt>, d1: Option<Pt>) -> (Pt, Vec<Seg>) {
    let (q, h, d) = spline_slopes(p, closed, d0, d1);
    if q.is_empty() { return ((0.0, 0.0), vec![]); }
    let n = q.len();
    let segs = (0..h.len()).map(|i| {
        let j = (i + 1) % n;
        Seg::Cubic(add(q[i], scale(d[i], h[i] / 3.0)), sub(q[j], scale(d[j], h[i] / 3.0)), q[j])
    }).collect();
    (q[0], segs)
}

fn flatten(start: Pt, segs: &[Seg]) -> Vec<Pt> {
    let mut v = vec![start];
    for s in segs {
        let p0 = *v.last().unwrap();
        match *s { Seg::Line(b) => v.push(b), Seg::Cubic(c1, c2, b) => geom::cubic(p0, c1, c2, b, TOL, &mut v) }
    }
    v
}

// ---------- sums ----------

const FUNCS: [&str; 6] = ["sqrt", "abs", "sin", "cos", "tan", "round"];

/// Whether a parameter name can be used: a letter first, then letters, digits or _, not a function or unit.
pub fn valid_name(n: &str) -> bool {
    let mut c = n.chars();
    matches!(c.next(), Some(x) if x.is_ascii_alphabetic() || x == '_') && c.all(|x| x.is_ascii_alphanumeric() || x == '_') && n.len() <= 30
        && !FUNCS.contains(&n) && !["pi", "mm", "cm", "in", "deg"].contains(&n)
}

struct Sum<'a> { s: &'a [u8], i: usize, params: &'a [Param], stack: &'a mut Vec<String> }

impl Sum<'_> {
    fn ws(&mut self) { while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() { self.i += 1; } }
    fn eat(&mut self, ch: u8) -> bool { self.ws(); if self.s.get(self.i) == Some(&ch) { self.i += 1; true } else { false } }
    fn word(&mut self) -> Option<String> {
        self.ws();
        let st = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'_') && (self.i > st || !self.s[self.i].is_ascii_digit()) { self.i += 1; }
        (self.i > st).then(|| String::from_utf8_lossy(&self.s[st..self.i]).into_owned())
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop { if self.eat(b'+') { v += self.term()?; } else if self.eat(b'-') { v -= self.term()?; } else { return Ok(v); } }
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop { if self.eat(b'*') { v *= self.unary()?; } else if self.eat(b'/') { v /= self.unary()?; } else { return Ok(v); } }
    }
    fn unary(&mut self) -> Result<f64, String> {
        if self.eat(b'-') { return Ok(-self.unary()?); }
        if self.eat(b'+') { return self.unary(); }
        let v = self.atom()?;
        if self.eat(b'^') { return Ok(v.powf(self.unary()?)); }
        Ok(v)
    }
    fn atom(&mut self) -> Result<f64, String> {
        self.ws();
        if self.eat(b'(') { let v = self.expr()?; if !self.eat(b')') { return Err("A bracket is opened but never closed.".into()); } return Ok(v); }
        let st = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') { self.i += 1; }
        if self.i > st {
            let t = String::from_utf8_lossy(&self.s[st..self.i]).into_owned();
            let v: f64 = t.parse().map_err(|_| format!("\"{t}\" is not a number."))?;
            // A unit straight after a number.
            let save = self.i;
            let k = match self.word().as_deref() { Some("mm") => 1.0, Some("cm") => 10.0, Some("in") => 25.4, Some("deg") => 1.0, Some(_) => { self.i = save; return Err(format!("After {t} there is a word BurnWorks does not know. Put * between a number and a name (2 * width).")); } None => 1.0 };
            return Ok(v * k);
        }
        let Some(w) = self.word() else {
            return Err(if self.i >= self.s.len() { "Something is missing at the end.".into() } else { format!("BurnWorks cannot read \"{}\".", String::from_utf8_lossy(&self.s[self.i..])) });
        };
        if FUNCS.contains(&w.as_str()) {
            if !self.eat(b'(') { return Err(format!("{w} needs brackets, like {w}(2).")); }
            let x = self.expr()?;
            if !self.eat(b')') { return Err("A bracket is opened but never closed.".into()); }
            return Ok(match w.as_str() { "sqrt" => x.sqrt(), "abs" => x.abs(), "sin" => x.to_radians().sin(), "cos" => x.to_radians().cos(), "tan" => x.to_radians().tan(), _ => x.round() });
        }
        if w == "pi" { return Ok(PI); }
        if self.stack.contains(&w) { return Err(format!("The parameter \"{w}\" uses itself (through {}).", self.stack.join(" > "))); }
        if self.stack.len() > 50 { return Err("Parameters use each other too deeply (more than 50 steps).".into()); }
        let Some(p) = self.params.iter().find(|p| p.name == w) else { return Err(format!("There is no parameter called \"{w}\".")) };
        self.stack.push(w);
        let v = eval_in(&p.expr, self.params, self.stack);
        self.stack.pop();
        v
    }
}

fn eval_in(expr: &str, params: &[Param], stack: &mut Vec<String>) -> Result<f64, String> {
    if expr.len() > 500 { return Err("That is too long (at most 500 letters).".into()); }
    let mut s = Sum { s: expr.as_bytes(), i: 0, params, stack };
    let v = s.expr()?;
    s.ws();
    if s.i < s.s.len() { return Err(format!("BurnWorks cannot read \"{}\" in \"{expr}\".", String::from_utf8_lossy(&s.s[s.i..]))); }
    if !v.is_finite() { return Err(format!("\"{expr}\" works out to no number (dividing by 0?).")); }
    Ok(v)
}

/// Works out a sum such as "width / 2 + 3" using the parameters. Numbers may have a unit: mm, cm, in.
pub fn eval(expr: &str, params: &[Param]) -> Result<f64, String> { eval_in(expr, params, &mut vec![]) }

/// A value as short text, for a dimension's starting value.
pub fn num(v: f64) -> String { let s = format!("{v:.3}"); s.trim_end_matches('0').trim_end_matches('.').to_string() }

// ---------- the sketch ----------

impl Ent {
    /// The two end points (None for a closed curve).
    pub fn ends(&self) -> Option<(usize, usize)> {
        match self {
            Ent::Line { a, b } | Ent::Arc { a, b, .. } => Some((*a, *b)),
            Ent::Spline { pts, closed } => if *closed || pts.len() < 2 { None } else { Some((pts[0], pts[pts.len() - 1])) },
        }
    }
    pub fn points(&self) -> Vec<usize> {
        match self { Ent::Line { a, b } => vec![*a, *b], Ent::Arc { a, m, b } => vec![*a, *m, *b], Ent::Spline { pts, .. } => pts.clone() }
    }
    fn points_mut(&mut self) -> Vec<&mut usize> {
        match self { Ent::Line { a, b } => vec![a, b], Ent::Arc { a, m, b } => vec![a, m, b], Ent::Spline { pts, .. } => pts.iter_mut().collect() }
    }
    pub fn name(&self) -> &'static str { match self { Ent::Line { .. } => "line", Ent::Arc { .. } => "arc", Ent::Spline { .. } => "curve" } }
    pub fn is_line(&self) -> bool { matches!(self, Ent::Line { .. }) }
    pub fn is_arc(&self) -> bool { matches!(self, Ent::Arc { .. }) }
    pub fn is_spline(&self) -> bool { matches!(self, Ent::Spline { .. }) }
}

impl Con {
    fn ents(&self) -> Vec<usize> {
        match self {
            Con::Parallel { e1, e2 } | Con::Square { e1, e2 } | Con::Equal { e1, e2 } | Con::Tangent { e1, e2 } | Con::Angle { e1, e2, .. } => vec![*e1, *e2],
            Con::On { e, .. } | Con::Radius { e, .. } | Con::Mirror { e, .. } => vec![*e],
            _ => vec![],
        }
    }
    fn ents_mut(&mut self) -> Vec<&mut usize> {
        match self {
            Con::Parallel { e1, e2 } | Con::Square { e1, e2 } | Con::Equal { e1, e2 } | Con::Tangent { e1, e2 } | Con::Angle { e1, e2, .. } => vec![e1, e2],
            Con::On { e, .. } | Con::Radius { e, .. } | Con::Mirror { e, .. } => vec![e],
            _ => vec![],
        }
    }
    fn own_points(&self) -> Vec<usize> {
        match self { Con::Level { a, b, .. } | Con::Length { a, b, .. } | Con::Mirror { a, b, .. } => vec![*a, *b], Con::On { p, .. } | Con::Fixed { p, .. } => vec![*p], _ => vec![] }
    }
    fn own_points_mut(&mut self) -> Vec<&mut usize> {
        match self { Con::Level { a, b, .. } | Con::Length { a, b, .. } | Con::Mirror { a, b, .. } => vec![a, b], Con::On { p, .. } | Con::Fixed { p, .. } => vec![p], _ => vec![] }
    }
    /// The typed value of a dimension.
    pub fn value(&self) -> Option<&String> { match self { Con::Length { value, .. } | Con::Radius { value, .. } | Con::Angle { value, .. } => Some(value), _ => None } }
    pub fn value_mut(&mut self) -> Option<&mut String> { match self { Con::Length { value, .. } | Con::Radius { value, .. } | Con::Angle { value, .. } => Some(value), _ => None } }
}

impl Sketch {
    pub fn add_point(&mut self, p: Pt) -> usize { self.pts.push(p); self.pts.len() - 1 }
    pub fn add_ent(&mut self, e: Ent) -> usize { self.ents.push(e); self.ents.len() - 1 }

    /// The pieces that use point `p` (anywhere, not only at their ends).
    pub fn ents_at(&self, p: usize) -> Vec<usize> { (0..self.ents.len()).filter(|&e| self.ents[e].points().contains(&p)).collect() }
    /// The pieces that end at point `p`.
    pub fn ends_at(&self, p: usize) -> Vec<usize> { (0..self.ents.len()).filter(|&e| self.ents[e].ends().is_some_and(|(a, b)| a == p || b == p)).collect() }

    /// The end both pieces share, if any.
    fn shared(&self, e1: usize, e2: usize) -> Option<usize> {
        let (a1, b1) = self.ents[e1].ends()?;
        let (a2, b2) = self.ents[e2].ends()?;
        [a1, b1].into_iter().find(|p| *p == a2 || *p == b2)
    }

    // ---- shapes of pieces ----

    fn arc_circle(&self, e: usize, p: &[Pt]) -> Option<(Pt, f64)> { if let Ent::Arc { a, m, b } = self.ents[e] { circle3(p[a], p[m], p[b]) } else { None } }

    /// The direction piece `e` leaves its end point `at` (for lines and arcs).
    fn leaves(&self, e: usize, at: usize, p: &[Pt]) -> Pt {
        match self.ents[e] {
            Ent::Line { a, b } => unit(if at == a { sub(p[b], p[a]) } else { sub(p[a], p[b]) }),
            Ent::Arc { a, m, b } => match circle3(p[a], p[m], p[b]) {
                None => unit(if at == a { sub(p[b], p[a]) } else { sub(p[a], p[b]) }),
                Some((c, _)) => {
                    let s = sweep(c, p[a], p[m], p[b]).1.signum();
                    if at == a { scale(unit(perp(sub(p[a], c))), s) } else { scale(unit(perp(sub(p[b], c))), -s) }
                }
            },
            Ent::Spline { ref pts, .. } => {
                // The direction to the next point along the curve (an estimate; curves bend to fit their joins).
                let k = pts.iter().position(|q| *q == at).unwrap_or(0);
                let next = if k == 0 { pts.get(1) } else { pts.get(k.wrapping_sub(1)) };
                next.map(|n| unit(sub(p[*n], p[at]))).unwrap_or((0.0, 0.0))
            }
        }
    }

    /// The forced travel directions at the start and end of open curve `e`, from its smooth joins.
    fn spline_ends(&self, e: usize, p: &[Pt]) -> (Option<Pt>, Option<Pt>) {
        let Ent::Spline { pts, closed: false } = &self.ents[e] else { return (None, None) };
        if pts.len() < 2 { return (None, None); }
        let mut out = (None, None);
        for c in &self.cons {
            let Con::Tangent { e1, e2 } = *c else { continue };
            let o = if e1 == e { e2 } else if e2 == e { e1 } else { continue };
            if o >= self.ents.len() || o == e { continue; }
            let Some(s) = self.shared(e, o) else { continue };
            let mine = self.leaves(e, s, p);
            // Which way this curve leaves the joint.
            let leave = if self.ents[o].is_spline() {
                let theirs = self.leaves(o, s, p);
                unit(sub(mine, theirs))
            } else { scale(self.leaves(o, s, p), -1.0) };
            if len(leave) < 0.5 { continue; }
            if s == pts[0] { out.0 = Some(leave); }
            if s == pts[pts.len() - 1] { out.1 = Some(scale(leave, -1.0)); }
        }
        out
    }

    /// Piece `e` as cubic curves and straight pieces from its first point.
    fn ent_segs(&self, e: usize, p: &[Pt]) -> (Pt, Vec<Seg>) {
        match &self.ents[e] {
            Ent::Line { a, b } => (p[*a], vec![Seg::Line(p[*b])]),
            Ent::Arc { a, m, b } => (p[*a], arc_cubics(p[*a], p[*m], p[*b])),
            Ent::Spline { pts, closed } => {
                let (d0, d1) = self.spline_ends(e, p);
                let q: Vec<Pt> = pts.iter().map(|i| p[*i]).collect();
                let (s, mut v) = spline_cubics(&q, *closed, d0, d1);
                if v.is_empty() && q.len() >= 2 { v.push(Seg::Line(q[q.len() - 1])); }
                (s, v)
            }
        }
    }

    /// Piece `e` as straight pieces, from its first point to its last.
    pub fn ent_line(&self, e: usize) -> Vec<Pt> {
        match &self.ents[e] {
            Ent::Arc { a, m, b } => arc_line(self.pts[*a], self.pts[*m], self.pts[*b]),
            _ => { let (s, v) = self.ent_segs(e, &self.pts); flatten(s, &v) }
        }
    }

    /// The pieces in joined runs: (piece, run backwards), and whether the run closes.
    pub fn chains(&self) -> Vec<(Vec<(usize, bool)>, bool)> {
        let n = self.ents.len();
        // Construction pieces never burn, so they are in no outline.
        let ends: Vec<Option<(usize, usize)>> = self.ents.iter().enumerate().map(|(k, e)| if self.helpers.contains(&k) { None } else { e.ends().filter(|(a, b)| a != b) }).collect();
        let mut at: Vec<Vec<usize>> = vec![vec![]; self.pts.len()];
        for (e, x) in ends.iter().enumerate() { if let Some((a, b)) = x { at[*a].push(e); at[*b].push(e); } }
        let mut used = vec![false; n];
        let mut out = vec![];
        for e in 0..n { if !self.helpers.contains(&e) && matches!(self.ents[e], Ent::Spline { closed: true, ref pts } if pts.len() >= 3) { used[e] = true; out.push((vec![(e, false)], true)); } else if ends[e].is_none() { used[e] = true; } }
        let walk = |start: usize, e0: usize, used: &mut Vec<bool>| {
            let mut chain = vec![];
            let (mut p, mut e) = (start, e0);
            loop {
                used[e] = true;
                let (a, b) = ends[e].unwrap();
                let back = a != p;
                chain.push((e, back));
                p = if back { a } else { b };
                if p == start || at[p].len() != 2 { break; }
                match at[p].iter().find(|x| !used[**x]) { Some(x) => e = *x, None => break }
            }
            (chain, p == start)
        };
        for p in 0..self.pts.len() {
            if at[p].len() == 2 { continue; }
            for k in 0..at[p].len() { let e = at[p][k]; if !used[e] { let (c, cl) = walk(p, e, &mut used); out.push((c, cl)); } }
        }
        for e in 0..n { if !used[e] { let (a, _) = ends[e].unwrap(); let (c, cl) = walk(a, e, &mut used); out.push((c, cl)); } }
        out
    }

    /// The outlines, in the sketch's own millimetres.
    pub fn paths(&self) -> Vec<(Vec<Pt>, bool)> {
        self.chains().into_iter().filter_map(|(c, closed)| {
            let mut v: Vec<Pt> = vec![];
            for (e, back) in c {
                let mut l = self.ent_line(e);
                if back { l.reverse(); }
                if v.is_empty() { v = l; } else { v.extend(l.into_iter().skip(1)); }
            }
            if closed && v.len() > 2 && dist(v[0], v[v.len() - 1]) < 1e-9 { v.pop(); }
            (v.len() > 1).then_some((v, closed))
        }).collect()
    }

    /// The outlines as exact curves (for SVG files): start point, pieces, closed.
    pub fn curves(&self) -> Vec<(Pt, Vec<Seg>, bool)> {
        self.chains().into_iter().filter_map(|(c, closed)| {
            let mut start = None;
            let mut v: Vec<Seg> = vec![];
            for (e, back) in c {
                let (s, segs) = self.ent_segs(e, &self.pts);
                let (s, segs) = if back { reverse_segs(s, &segs) } else { (s, segs) };
                if start.is_none() { start = Some(s); }
                v.extend(segs);
            }
            start.map(|s| (s, v, closed))
        }).collect()
    }

    /// The outlines as corner points, each with the bulge of the piece to the next point (0 straight; for an arc,
    /// tan of a quarter of its sweep, plus for anticlockwise), as DXF files keep true arcs. Curves are straight pieces.
    pub fn bulges(&self) -> Vec<(Vec<(Pt, f64)>, bool)> {
        self.chains().into_iter().filter_map(|(c, closed)| {
            let mut v: Vec<(Pt, f64)> = vec![];
            let mut end = None;
            for (e, back) in c {
                let arc = match self.ents[e] { Ent::Arc { a, m, b } => circle3(self.pts[a], self.pts[m], self.pts[b]).map(|(cc, _)| (self.pts[a], self.pts[b], sweep(cc, self.pts[a], self.pts[m], self.pts[b]).1)), _ => None };
                match arc {
                    Some((a, b, sw)) => { let (s, t, k) = if back { (b, a, -1.0) } else { (a, b, 1.0) }; v.push((s, k * (sw / 4.0).tan())); end = Some(t); }
                    None => {
                        let mut l = self.ent_line(e);
                        if back { l.reverse(); }
                        if l.len() < 2 { continue; }
                        v.extend(l[..l.len() - 1].iter().map(|p| (*p, 0.0)));
                        end = l.last().copied();
                    }
                }
            }
            if let Some(e) = end { v.push((e, 0.0)); }
            if closed && v.len() > 2 && dist(v[0].0, v[v.len() - 1].0) < 1e-9 { v.pop(); }
            (v.len() > 1).then_some((v, closed))
        }).collect()
    }

    // ---- finding things under the mouse ----

    pub fn nearest_point(&self, q: Pt, tol: f64) -> Option<usize> {
        let used: Vec<bool> = { let mut u = vec![false; self.pts.len()]; for e in &self.ents { for p in e.points() { u[p] = true; } } u };
        (0..self.pts.len()).filter(|&i| used[i]).map(|i| (i, dist(self.pts[i], q))).filter(|x| x.1 <= tol).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    /// The piece nearest `q`, and the nearest place on it.
    pub fn nearest_ent(&self, q: Pt, tol: f64) -> Option<(usize, Pt)> {
        let mut best = None;
        let mut bd = tol;
        for e in 0..self.ents.len() {
            let l = self.ent_line(e);
            for w in l.windows(2) {
                let (a, b) = (w[0], w[1]);
                let ab = sub(b, a);
                let t = if dot(ab, ab) > 0.0 { (dot(sub(q, a), ab) / dot(ab, ab)).clamp(0.0, 1.0) } else { 0.0 };
                let x = add(a, scale(ab, t));
                let d = dist(x, q);
                if d <= bd { bd = d; best = Some((e, x)); }
            }
        }
        best
    }

    // ---- rules ----

    /// Works out every dimension's value. Errors name the rule and say how to fix it.
    pub fn values(&self) -> Result<Vec<Option<f64>>, String> {
        self.cons.iter().enumerate().map(|(k, c)| {
            let Some(v) = c.value() else { return Ok(None) };
            let x = eval(v, &self.params).map_err(|e| format!("The {} could not be worked out: {e}\n\nHow to fix it: type a number or a sum, such as 25 or width / 2 (Sketch window > Rules), or remove that dimension.", self.describe(k)))?;
            match c {
                Con::Angle { .. } => if x.abs() > 360.0 { return Err(format!("The {} works out to {}°, which is not an angle.\n\nHow to fix it: use a value from -360 to 360.", self.describe(k), num(x))); },
                Con::Length { how: Dir::Straight, .. } | Con::Radius { .. } => if !(x > 0.0 && x <= MAX_SIZE) { return Err(format!("The {} works out to {} mm.\n\nHow to fix it: a length or radius must be more than 0 and at most {} mm.", self.describe(k), num(x), MAX_SIZE)); },
                _ => if !(x >= 0.0 && x <= MAX_SIZE) { return Err(format!("The {} works out to {} mm.\n\nHow to fix it: use a value from 0 to {} mm (the direction comes from the drawing).", self.describe(k), num(x), MAX_SIZE)); },
            }
            Ok(Some(x))
        }).collect()
    }

    /// All points a rule depends on (including the points of its pieces).
    fn con_pts(&self, c: &Con) -> Vec<usize> {
        let mut v = c.own_points();
        for e in c.ents() { if let Some(x) = self.ents.get(e) { v.extend(x.points()); } }
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Whether rule `c` moves points itself (rules about curves are kept by the curve's shape instead).
    fn solved(&self, c: &Con) -> bool {
        match c {
            Con::Fixed { .. } => false,
            Con::Tangent { e1, e2 } => !self.ents[*e1].is_spline() && !self.ents[*e2].is_spline(),
            _ => true,
        }
    }

    /// How far rule `c` is out, as one or more numbers (all 0 when it holds). `base`: the drawing before solving,
    /// which decides which way across, up or round a dimension goes.
    fn residual(&self, c: &Con, v: Option<f64>, p: &[Pt], base: &[Pt], out: &mut Vec<f64>) {
        let dirn = |e: usize, p: &[Pt]| -> Pt { match self.ents[e] { Ent::Line { a, b } => unit(sub(p[b], p[a])), _ => (0.0, 0.0) } };
        let size = |e: usize, p: &[Pt]| -> f64 {
            match self.ents[e] { Ent::Line { a, b } => dist(p[a], p[b]), Ent::Arc { .. } => self.arc_circle(e, p).map_or(1e6, |x| x.1), _ => 0.0 }
        };
        match *c {
            Con::Level { a, b, upright } => out.push(if upright { p[b].0 - p[a].0 } else { p[b].1 - p[a].1 }),
            Con::Parallel { e1, e2 } => out.push(cross(dirn(e1, p), dirn(e2, p)) * L),
            Con::Square { e1, e2 } => out.push(dot(dirn(e1, p), dirn(e2, p)) * L),
            Con::Equal { e1, e2 } => out.push(size(e1, p) - size(e2, p)),
            Con::Tangent { e1, e2 } => {
                if let Some(s) = self.shared(e1, e2) {
                    out.push(cross(self.leaves(e1, s, p), self.leaves(e2, s, p)) * L);
                } else {
                    let (l, k) = if self.ents[e1].is_arc() { (e2, e1) } else { (e1, e2) };
                    let Some((c, r)) = self.arc_circle(k, p) else { out.push(0.0); return };
                    match self.ents[l] {
                        Ent::Line { a, .. } => out.push(cross(dirn(l, p), sub(c, p[a])).abs() - r),
                        Ent::Arc { .. } => {
                            let Some((c2, r2)) = self.arc_circle(l, p) else { out.push(0.0); return };
                            let d = dist(c, c2);
                            // Touching outside or inside, whichever the drawing started nearer.
                            let (bc, bc2) = (self.arc_circle(k, base), self.arc_circle(l, base));
                            let inside = match (bc, bc2) { (Some((x, rx)), Some((y, ry))) => { let bd = dist(x, y); (bd - (rx - ry).abs()).abs() < (bd - (rx + ry)).abs() } _ => false };
                            out.push(if inside { d - (r - r2).abs() } else { d - (r + r2) });
                        }
                        _ => out.push(0.0),
                    }
                }
            }
            Con::On { p: q, e } => match self.ents[e] {
                Ent::Line { a, .. } => out.push(cross(dirn(e, p), sub(p[q], p[a]))),
                Ent::Arc { .. } => out.push(self.arc_circle(e, p).map_or(0.0, |(c, r)| dist(p[q], c) - r)),
                _ => out.push(0.0),
            },
            Con::Fixed { .. } => {}
            Con::Length { a, b, how, .. } => {
                let v = v.unwrap_or(0.0);
                match how {
                    Dir::Straight => out.push(dist(p[a], p[b]) - v),
                    Dir::Across => { let s = if base[b].0 - base[a].0 < 0.0 { -1.0 } else { 1.0 }; out.push(p[b].0 - p[a].0 - s * v) }
                    Dir::Up => { let s = if base[b].1 - base[a].1 < 0.0 { -1.0 } else { 1.0 }; out.push(p[b].1 - p[a].1 - s * v) }
                }
            }
            Con::Radius { e, .. } => out.push(size(e, p) - v.unwrap_or(0.0)),
            Con::Mirror { a, b, e } => {
                let Ent::Line { a: s, .. } = self.ents[e] else { out.push(0.0); return };
                let u = dirn(e, p);
                let mid = scale(add(p[a], p[b]), 0.5);
                out.push(cross(u, sub(mid, p[s])));
                out.push(dot(u, sub(p[b], p[a])));
            }
            Con::Angle { e1, e2, .. } => {
                let ang = |p: &[Pt]| { let (u, w) = (dirn(e1, p), dirn(e2, p)); cross(u, w).atan2(dot(u, w)) };
                let want = v.unwrap_or(0.0).to_radians() * if ang(base) < 0.0 { -1.0 } else { 1.0 };
                out.push(((ang(p) - want + PI).rem_euclid(TAU) - PI) * L);
            }
        }
    }

    /// Moves the points so every rule holds, keeping the drawing as close as it can to how it was, with dragged
    /// points (point, where the mouse is) as near the mouse as the rules allow. Nothing changes if the rules cannot
    /// all hold; the error says which rule is furthest out and how to fix it.
    pub fn solve(&mut self, drag: &[(usize, Pt)]) -> Result<(), String> {
        let vals = self.values()?;
        let n = self.pts.len();
        let base = self.pts.clone();
        let mut p = self.pts.clone();
        let mut fixed = vec![false; n];
        for c in &self.cons { if let Con::Fixed { p: i, at } = *c { p[i] = at; fixed[i] = true; } }
        let active: Vec<usize> = (0..self.cons.len()).filter(|&k| self.solved(&self.cons[k])).collect();
        let mut used = vec![false; n];
        let pts_of: Vec<Vec<usize>> = self.cons.iter().map(|c| self.con_pts(c)).collect();
        for &k in &active { for &q in &pts_of[k] { used[q] = true; } }
        for &(i, t) in drag { if i < n && !fixed[i] && !used[i] { p[i] = t; } }
        let vars: Vec<usize> = (0..n).filter(|&i| used[i] && !fixed[i]).collect();
        if !active.is_empty() && !vars.is_empty() {
            let soft: Vec<(usize, Pt)> = drag.iter().copied().filter(|(i, _)| *i < n && used[*i] && !fixed[*i]).collect();
            if !soft.is_empty() {
                // First pull the dragged points toward the mouse, then make every rule hold exactly.
                let keep: Vec<(usize, Pt, f64)> = vars.iter().map(|&i| (i, p[i], 1e-3)).chain(soft.iter().map(|&(i, t)| (i, t, 1.0))).collect();
                self.least_squares(&mut p, &base, &vars, &active, &vals, &pts_of, &keep, 60);
            }
            self.least_squares(&mut p, &base, &vars, &active, &vals, &pts_of, &[], 200);
        }
        // Which rule is out most?
        let mut worst = (None, 0.0f64);
        let mut r = vec![];
        for &k in &active {
            r.clear();
            self.residual(&self.cons[k], vals[k], &p, &base, &mut r);
            let e = r.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            if !e.is_finite() || e > worst.1 { worst = (Some(k), if e.is_finite() { e } else { f64::INFINITY }); }
        }
        if let (Some(k), e) = worst { if e > MET {
            return Err(format!("These rules cannot all be true at once. The one furthest out is the {} (out by {}).\n\nHow to fix it: remove that rule or one that fights it (Sketch window > Rules), or change a dimension.", self.describe(k), if e.is_finite() { format!("{} mm", num(e.max(0.001))) } else { "too much to measure".into() }));
        } }
        if p.iter().any(|q| !q.0.is_finite() || !q.1.is_finite()) { return Err("The rules moved a point out of reach.\n\nHow to fix it: undo (Ctrl+Z), then remove the last rule you added.".into()); }
        self.pts = p;
        Ok(())
    }

    /// Damped least squares (Levenberg-Marquardt) over the points in `vars`, using conjugate gradients so large
    /// sketches stay quick. `keep`: soft pulls (point, target, weight).
    #[allow(clippy::too_many_arguments)]
    fn least_squares(&self, p: &mut [Pt], base: &[Pt], vars: &[usize], active: &[usize], vals: &[Option<f64>], pts_of: &[Vec<usize>], keep: &[(usize, Pt, f64)], iters: usize) {
        let mut col = vec![usize::MAX; p.len()];
        for (k, &i) in vars.iter().enumerate() { col[i] = k; }
        let nv = vars.len() * 2;
        let rows = |p: &mut [Pt]| -> (Vec<Vec<(usize, f64)>>, Vec<f64>) {
            let (mut jr, mut rr) = (vec![], vec![]);
            let mut r0 = vec![];
            let (mut rp, mut rm) = (vec![], vec![]);
            for &k in active {
                let c = &self.cons[k];
                r0.clear();
                self.residual(c, vals[k], p, base, &mut r0);
                let mut js: Vec<Vec<(usize, f64)>> = vec![vec![]; r0.len()];
                for &q in &pts_of[k] {
                    if col[q] == usize::MAX { continue; }
                    for axis in 0..2 {
                        let x0 = if axis == 0 { p[q].0 } else { p[q].1 };
                        let h = 1e-7 * (1.0 + x0.abs());
                        let set = |p: &mut [Pt], v: f64| if axis == 0 { p[q].0 = v } else { p[q].1 = v };
                        set(p, x0 + h); rp.clear(); self.residual(c, vals[k], p, base, &mut rp);
                        set(p, x0 - h); rm.clear(); self.residual(c, vals[k], p, base, &mut rm);
                        set(p, x0);
                        for j in 0..r0.len() { let g = (rp[j] - rm[j]) / (2.0 * h); if g != 0.0 && g.is_finite() { js[j].push((col[q] * 2 + axis, g)); } }
                    }
                }
                for (j, row) in js.into_iter().enumerate() { jr.push(row); rr.push(r0[j]); }
            }
            for &(q, t, w) in keep {
                if col[q] == usize::MAX { continue; }
                jr.push(vec![(col[q] * 2, w)]); rr.push(w * (p[q].0 - t.0));
                jr.push(vec![(col[q] * 2 + 1, w)]); rr.push(w * (p[q].1 - t.1));
            }
            (jr, rr)
        };
        let cost = |r: &[f64]| r.iter().map(|x| x * x).sum::<f64>();
        let mut lambda = 1e-3;
        let (mut jr, mut rr) = rows(p);
        let mut c0 = cost(&rr);
        for _ in 0..iters {
            if !c0.is_finite() || c0 < 1e-26 { break; }
            // g = J^T r, diag = diag(J^T J)
            let mut g = vec![0.0; nv];
            let mut diag = vec![0.0; nv];
            for (row, r) in jr.iter().zip(&rr) { for &(j, v) in row { g[j] += v * r; diag[j] += v * v; } }
            let apply = |x: &[f64], lam: f64| -> Vec<f64> {
                let mut y = vec![0.0; nv];
                for row in &jr { let s: f64 = row.iter().map(|&(j, v)| v * x[j]).sum(); if s != 0.0 { for &(j, v) in row { y[j] += v * s; } } }
                for j in 0..nv { y[j] += (lam * diag[j] + 1e-12) * x[j]; }
                y
            };
            let mut improved = false;
            for _ in 0..12 {
                // Conjugate gradients on (J^T J + lambda D) dx = -g.
                let mut x = vec![0.0; nv];
                let mut r: Vec<f64> = g.iter().map(|v| -v).collect();
                let mut d = r.clone();
                let mut rs: f64 = r.iter().map(|v| v * v).sum();
                let stop = rs * 1e-20;
                for _ in 0..(nv * 2).clamp(20, 400) {
                    if rs <= stop || rs == 0.0 { break; }
                    let ad = apply(&d, lambda);
                    let dad: f64 = d.iter().zip(&ad).map(|(a, b)| a * b).sum();
                    if dad <= 0.0 { break; }
                    let al = rs / dad;
                    for j in 0..nv { x[j] += al * d[j]; r[j] -= al * ad[j]; }
                    let rn: f64 = r.iter().map(|v| v * v).sum();
                    let be = rn / rs;
                    rs = rn;
                    for j in 0..nv { d[j] = r[j] + be * d[j]; }
                }
                let mut q = p.to_vec();
                for (k, &i) in vars.iter().enumerate() { q[i] = (q[i].0 + x[k * 2], q[i].1 + x[k * 2 + 1]); }
                let (jn, rn) = rows(&mut q);
                let c1 = cost(&rn);
                if c1.is_finite() && c1 < c0 {
                    p.copy_from_slice(&q);
                    let small = c0 - c1 < 1e-15 * c0.max(1e-30);
                    jr = jn; rr = rn; c0 = c1;
                    lambda = (lambda / 3.0).max(1e-12);
                    improved = !small;
                    break;
                }
                lambda *= 4.0;
                if lambda > 1e14 { break; }
            }
            if !improved { break; }
        }
    }

    /// Adds a rule and makes the drawing keep it. If it cannot hold with the other rules, it is not added.
    pub fn add_rule(&mut self, c: Con) -> Result<(), String> {
        self.check_rule(&c)?;
        if self.cons.contains(&c) { return Err("That rule is already there.".into()); }
        if self.cons.len() >= MAX_RULES { return Err(format!("A sketch can have at most {MAX_RULES} rules.\n\nHow to fix it: remove rules you do not need.")); }
        let before = self.clone();
        self.cons.push(c);
        if let Err(e) = self.solve(&[]) {
            let what = self.describe(self.cons.len() - 1);
            *self = before;
            return Err(if e.contains("could not be worked out") || e.contains("works out to") { e } else { format!("The {what} cannot be added: it fights the rules already there.\n\nHow to fix it: remove a rule that fights it (Sketch window > Rules), or change a dimension, then try again.") });
        }
        Ok(())
    }

    /// Whether a rule fits the pieces it names.
    pub fn check_rule(&self, c: &Con) -> Result<(), String> {
        let np = self.pts.len();
        let ne = self.ents.len();
        if c.own_points().iter().any(|&p| p >= np) || c.ents().iter().any(|&e| e >= ne) { return Err("That rule names a point or piece that is not in the sketch.".into()); }
        let ent = |e: usize| &self.ents[e];
        match c {
            Con::Level { a, b, .. } | Con::Length { a, b, .. } if a == b => Err("Pick two different points.".into()),
            Con::Parallel { e1, e2 } | Con::Square { e1, e2 } | Con::Angle { e1, e2, .. } if e1 == e2 || !ent(*e1).is_line() || !ent(*e2).is_line() => Err("Pick two straight lines.".into()),
            Con::Equal { e1, e2 } if e1 == e2 || ent(*e1).is_spline() || ent(*e2).is_spline() || ent(*e1).is_line() != ent(*e2).is_line() => Err("Pick two lines (same length) or two arcs (same radius).".into()),
            Con::Tangent { e1, e2 } if e1 == e2 => Err("Pick two different pieces.".into()),
            Con::Tangent { e1, e2 } if self.shared(*e1, *e2).is_none() && !((ent(*e1).is_arc() && !ent(*e2).is_spline()) || (ent(*e2).is_arc() && !ent(*e1).is_spline())) =>
                Err("Those two pieces do not meet. A smooth join needs two pieces that share an end; a line or arc can also just touch an arc.\n\nHow to fix it: join their ends first (pick both end points, then Join).".into()),
            Con::On { p, e } if ent(*e).is_spline() || ent(*e).points().contains(p) => Err("Pick a point and a line or arc it is not already part of.".into()),
            Con::Radius { e, .. } if !ent(*e).is_arc() => Err("Pick an arc.".into()),
            Con::Mirror { a, b, e } if a == b || !ent(*e).is_line() || ent(*e).points().contains(a) || ent(*e).points().contains(b) => Err("A mirror rule needs two different points and a straight mirror line they are not part of.".into()),
            Con::Fixed { at, .. } if !at.0.is_finite() || !at.1.is_finite() => Err("That point is out of reach.".into()),
            _ => Ok(()),
        }
    }

    /// The rule in words, for the rule list and messages.
    pub fn describe(&self, k: usize) -> String {
        let Some(c) = self.cons.get(k) else { return "rule".into() };
        let en = |e: usize| self.ents.get(e).map_or("piece".to_string(), |x| format!("{} {}", x.name(), e + 1));
        match c {
            Con::Level { a, b, upright: false } => format!("level rule (points {} and {})", a + 1, b + 1),
            Con::Level { a, b, upright: true } => format!("upright rule (points {} and {})", a + 1, b + 1),
            Con::Parallel { e1, e2 } => format!("parallel rule ({} and {})", en(*e1), en(*e2)),
            Con::Square { e1, e2 } => format!("right-angle rule ({} and {})", en(*e1), en(*e2)),
            Con::Equal { e1, e2 } => format!("equal rule ({} and {})", en(*e1), en(*e2)),
            Con::Tangent { e1, e2 } => format!("smooth join ({} and {})", en(*e1), en(*e2)),
            Con::On { p, e } => format!("point-on rule (point {} on {})", p + 1, en(*e)),
            Con::Fixed { p, .. } => format!("fixed point {}", p + 1),
            Con::Length { a, b, how, value } => format!("{} dimension {} (points {} and {})", match how { Dir::Straight => "length", Dir::Across => "across", Dir::Up => "up" }, value, a + 1, b + 1),
            Con::Radius { e, value } => format!("radius dimension {value} ({})", en(*e)),
            Con::Angle { e1, e2, value } => format!("angle dimension {value}° ({} and {})", en(*e1), en(*e2)),
            Con::Mirror { a, b, e } => format!("mirror rule (points {} and {} across {})", a + 1, b + 1, en(*e)),
        }
    }

    /// The size a dimension would have now (to start it at what is drawn).
    pub fn measure(&self, c: &Con) -> f64 {
        let p = &self.pts;
        match *c {
            Con::Length { a, b, how: Dir::Straight, .. } => dist(p[a], p[b]),
            Con::Length { a, b, how: Dir::Across, .. } => (p[b].0 - p[a].0).abs(),
            Con::Length { a, b, how: Dir::Up, .. } => (p[b].1 - p[a].1).abs(),
            Con::Radius { e, .. } => self.arc_circle(e, p).map_or(0.0, |x| x.1),
            Con::Angle { e1, e2, .. } => {
                let d = |e: usize| match self.ents[e] { Ent::Line { a, b } => unit(sub(p[b], p[a])), _ => (1.0, 0.0) };
                let (u, w) = (d(e1), d(e2));
                cross(u, w).atan2(dot(u, w)).to_degrees().abs()
            }
            _ => 0.0,
        }
    }

    // ---- changing the drawing ----

    /// Joins point `other` into point `keep` (snapping their pieces together at `keep`).
    pub fn join(&mut self, keep: usize, other: usize) { self.join_all(&[keep, other]); }

    /// Joins all of `pts` into the first of them, in its place.
    pub fn join_all(&mut self, pts: &[usize]) {
        let Some(&keep) = pts.first() else { return };
        if keep >= self.pts.len() { return; }
        let gone: Vec<usize> = pts[1..].iter().copied().filter(|&q| q != keep && q < self.pts.len()).collect();
        if gone.is_empty() { return; }
        for e in &mut self.ents { for q in e.points_mut() { if gone.contains(q) { *q = keep; } } }
        for c in &mut self.cons { for q in c.own_points_mut() { if gone.contains(q) { *q = keep; } } }
        self.tidy();
    }

    /// Joins every pair of piece ends closer than `tol` (mm). Returns how many joins were made.
    pub fn join_close(&mut self, tol: f64) -> usize {
        let mut n = 0;
        loop {
            let ends: Vec<usize> = { let mut v: Vec<usize> = self.ents.iter().filter_map(|e| e.ends()).flat_map(|(a, b)| [a, b]).collect(); v.sort_unstable(); v.dedup(); v };
            let mut hit = None;
            'f: for (i, &a) in ends.iter().enumerate() { for &b in &ends[i + 1..] { if dist(self.pts[a], self.pts[b]) <= tol { hit = Some((a.min(b), a.max(b))); break 'f; } } }
            match hit { Some((a, b)) => { self.join(a, b); n += 1; } None => return n }
        }
    }

    /// Un-snaps point `p`: each piece that ends there (after the first) gets its own point in the same place, and
    /// smooth joins at that point are removed. Returns how many points were added.
    pub fn unsnap(&mut self, p: usize) -> usize {
        let at = self.ents_at(p);
        if at.len() < 2 { return 0; }
        let mut added = 0;
        for &e in &at[1..] {
            let q = self.add_point(self.pts[p]);
            for x in self.ents[e].points_mut() { if *x == p { *x = q; } }
            added += 1;
        }
        let ents = self.ents.clone();
        self.cons.retain(|c| match *c { Con::Tangent { e1, e2 } => { let sh = |a: &Ent, b: &Ent| a.points().iter().any(|x| b.points().contains(x)); sh(&ents[e1], &ents[e2]) || ents[e1].is_arc() || ents[e2].is_arc() } _ => true });
        self.tidy();
        added
    }

    /// Deletes pieces and points (and the rules that use them). A curve loses only the deleted points, and goes
    /// when fewer than two are left.
    pub fn delete(&mut self, pts: &[usize], ents: &[usize]) {
        let mut gone = vec![false; self.ents.len()];
        for &e in ents { if e < gone.len() { gone[e] = true; } }
        for (e, x) in self.ents.iter_mut().enumerate() {
            match x {
                Ent::Spline { pts: v, closed } => { v.retain(|q| !pts.contains(q)); if v.len() < 2 || (*closed && v.len() < 3) { if v.len() == 2 { *closed = false; } else { gone[e] = true; } } }
                _ => if x.points().iter().any(|q| pts.contains(q)) { gone[e] = true; },
            }
        }
        self.cons.retain(|c| !c.own_points().iter().any(|q| pts.contains(q)));
        self.remove_ents(&gone);
        self.tidy();
    }

    fn remove_ents(&mut self, gone: &[bool]) {
        let mut map = vec![usize::MAX; self.ents.len()];
        let mut k = 0;
        for e in 0..self.ents.len() { if !gone[e] { map[e] = k; k += 1; } }
        self.cons.retain(|c| c.ents().iter().all(|&e| e < map.len() && map[e] != usize::MAX));
        for c in &mut self.cons { for e in c.ents_mut() { *e = map[*e]; } }
        self.helpers = self.helpers.iter().filter(|&&e| e < map.len() && map[e] != usize::MAX).map(|&e| map[e]).collect();
        let mut e = 0;
        self.ents.retain(|_| { let keep = !gone[e]; e += 1; keep });
    }

    pub fn remove_rule(&mut self, k: usize) { if k < self.cons.len() { self.cons.remove(k); } }

    /// Removes pieces with no length, rules that no longer fit, and points nothing uses; renumbers the rest.
    pub fn tidy(&mut self) {
        let gone: Vec<bool> = self.ents.iter().map(|e| match e {
            Ent::Line { a, b } => a == b,
            Ent::Arc { a, m, b } => a == b || a == m || m == b,
            Ent::Spline { pts, closed } => { let mut v = pts.clone(); v.dedup(); v.len() < 2 || (*closed && v.len() < 3) }
        }).collect();
        for e in &mut self.ents { if let Ent::Spline { pts, closed } = e { pts.dedup(); if *closed && pts.len() > 1 && pts[0] == pts[pts.len() - 1] { pts.pop(); } } }
        self.remove_ents(&gone);
        let cons = std::mem::take(&mut self.cons);
        for c in cons { if self.check_rule(&c).is_ok() && !self.cons.contains(&c) { self.cons.push(c); } }
        let mut used = vec![false; self.pts.len()];
        for e in &self.ents { for q in e.points() { used[q] = true; } }
        for c in &self.cons { for q in c.own_points() { used[q] = true; } }
        let mut map = vec![usize::MAX; self.pts.len()];
        let mut k = 0;
        for i in 0..self.pts.len() { if used[i] { map[i] = k; k += 1; } }
        let mut i = 0;
        self.pts.retain(|_| { let u = used[i]; i += 1; u });
        for e in &mut self.ents { for q in e.points_mut() { *q = map[*q]; } }
        for c in &mut self.cons { for q in c.own_points_mut() { *q = map[*q]; } }
    }

    /// Splits piece `e` at the place nearest `at`: a line becomes two lines, a curve gets another point there.
    /// Returns the new point.
    pub fn split(&mut self, e: usize, at: Pt) -> Option<usize> {
        let x = self.ents.get(e)?.clone();
        match x {
            Ent::Line { a, b } => {
                let q = self.add_point(at);
                self.ents[e] = Ent::Line { a, b: q };
                self.ents.push(Ent::Line { a: q, b });
                if self.helpers.contains(&e) { self.helpers.push(self.ents.len() - 1); }
                // Rules about the whole line no longer mean the same thing.
                self.cons.retain(|c| !c.ents().contains(&e));
                Some(q)
            }
            Ent::Spline { pts, closed } => {
                // Insert after the fit point whose stretch of curve passes nearest.
                let pp: Vec<Pt> = pts.iter().map(|i| self.pts[*i]).collect();
                let segs = if closed { pts.len() } else { pts.len() - 1 };
                let k = (0..segs).min_by(|&i, &j| {
                    let d = |i: usize| { let (a, b) = (pp[i], pp[(i + 1) % pp.len()]); let m = scale(add(a, b), 0.5); dist(m, at) + dist(a, at).min(dist(b, at)) * 0.5 };
                    d(i).total_cmp(&d(j))
                })?;
                let q = self.add_point(at);
                if let Ent::Spline { pts, .. } = &mut self.ents[e] { pts.insert(k + 1, q); }
                Some(q)
            }
            Ent::Arc { .. } => None,
        }
    }

    /// Turns joined lines and arcs into one smooth curve through their points.
    pub fn to_curve(&mut self, ents: &[usize]) -> Result<usize, String> {
        let mut pick: Vec<usize> = ents.iter().copied().filter(|&e| e < self.ents.len() && !self.ents[e].is_spline()).collect();
        pick.sort_unstable(); pick.dedup();
        if pick.is_empty() { return Err("Pick one or more lines or arcs to turn into a curve.".into()); }
        // Put them in order along their joins.
        let mut order: Vec<(usize, bool)> = vec![(pick[0], false)];
        let mut left: Vec<usize> = pick[1..].to_vec();
        let (mut head, mut tail) = { let (a, b) = self.ents[pick[0]].ends().unwrap(); (a, b) };
        while !left.is_empty() {
            let mut found = false;
            for k in 0..left.len() {
                let (a, b) = self.ents[left[k]].ends().unwrap();
                if a == tail { order.push((left[k], false)); tail = b; } else if b == tail { order.push((left[k], true)); tail = a; }
                else if b == head { order.insert(0, (left[k], false)); head = a; } else if a == head { order.insert(0, (left[k], true)); head = b; }
                else { continue; }
                left.remove(k); found = true; break;
            }
            if !found { return Err("Those pieces are not joined end to end in one run.\n\nHow to fix it: pick pieces that follow on from each other, or join their ends first.".into()); }
        }
        let mut pts: Vec<usize> = vec![];
        for &(e, back) in &order {
            let mut v = match self.ents[e] { Ent::Line { a, b } => vec![a, b], Ent::Arc { a, m, b } => vec![a, m, b], _ => unreachable!() };
            if back { v.reverse(); }
            if pts.last() == v.first() { v.remove(0); }
            pts.extend(v);
        }
        let closed = pts.len() > 3 && pts[0] == pts[pts.len() - 1];
        if closed { pts.pop(); }
        let mut gone = vec![false; self.ents.len()];
        for &(e, _) in &order { gone[e] = true; }
        self.remove_ents(&gone);
        self.ents.push(Ent::Spline { pts, closed });
        self.tidy();
        Ok(self.ents.len() - 1)
    }

    /// Turns a curve into straight lines between its points.
    pub fn to_lines(&mut self, e: usize) -> Result<usize, String> {
        let Some(Ent::Spline { pts, closed }) = self.ents.get(e).cloned() else { return Err("Pick a curve to straighten.".into()) };
        let mut gone = vec![false; self.ents.len()];
        gone[e] = true;
        self.remove_ents(&gone);
        let n = pts.len();
        let segs = if closed { n } else { n - 1 };
        for i in 0..segs { self.ents.push(Ent::Line { a: pts[i], b: pts[(i + 1) % n] }); }
        self.tidy();
        Ok(segs)
    }

    /// Whether everything in it is sound (for files): indexes in range, finite numbers, sane sizes.
    pub fn check(&self) -> Result<(), String> {
        let bad = |w: &str| Err(format!("A sketch in this project is damaged ({w}).\n\nHow to fix it: open the backup copy (.bak) saved next to the file, or an auto-saved copy."));
        if self.pts.len() > MAX_POINTS || self.cons.len() > MAX_RULES || self.params.len() > MAX_PARAMS { return bad("too big"); }
        if self.pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite() || p.0.abs() > 1e7 || p.1.abs() > 1e7) { return bad("a point is out of reach"); }
        for e in &self.ents { if e.points().iter().any(|&q| q >= self.pts.len()) { return bad("a piece names a missing point"); } if let Ent::Spline { pts, .. } = e { if pts.len() > MAX_POINTS { return bad("too big"); } } }
        if self.helpers.iter().any(|&e| e >= self.ents.len()) { return bad("a construction piece is missing"); }
        for c in &self.cons {
            if self.check_rule(c).is_err() { return bad("a rule does not fit"); }
            if c.value().is_some_and(|v| v.len() > 500) { return bad("a dimension is too long"); }
        }
        for (i, p) in self.params.iter().enumerate() {
            if !valid_name(&p.name) || p.expr.len() > 500 || self.params[..i].iter().any(|q| q.name == p.name) { return bad("a parameter"); }
        }
        Ok(())
    }

    // ---- turning plain lines into a sketch ----

    /// A sketch made from outlines: straight stretches become lines, round ones arcs, and other curves smooth
    /// curves through as few points as keep within `tol` mm of the original. Corners stay corners; where pieces
    /// meet without a corner they get a smooth join.
    pub fn from_paths(paths: &[(Vec<Pt>, bool)], tol: f64) -> Sketch {
        let mut s = Sketch::default();
        for (pts, closed) in paths {
            let mut v = pts.clone();
            v.dedup_by(|a, b| dist(*a, *b) < 1e-9);
            if *closed && v.len() > 2 && dist(v[0], v[v.len() - 1]) < 1e-9 { v.pop(); }
            if v.len() < 2 || s.pts.len() + v.len() > MAX_POINTS { continue; }
            s.add_run(&v, *closed && v.len() > 2, tol);
        }
        s
    }

    fn add_run(&mut self, v: &[Pt], closed: bool, tol: f64) {
        let n = v.len();
        let turn = |k: usize| -> f64 {
            let (a, b, c) = (v[(k + n - 1) % n], v[k], v[(k + 1) % n]);
            let (u, w) = (unit(sub(b, a)), unit(sub(c, b)));
            cross(u, w).atan2(dot(u, w)).abs()
        };
        const CORNER: f64 = 0.52; // 30 degrees
        const LONG: f64 = 2.0; // mm: a stretch this long with no points along it is a straight line
        let seg_len = |k: usize| dist(v[k], v[(k + 1) % n]);
        let segs = if closed { n } else { n - 1 };
        let mut brk = vec![false; n];
        if !closed { brk[0] = true; brk[n - 1] = true; }
        for k in 0..n { if (closed || (k > 0 && k + 1 < n)) && turn(k) > CORNER { brk[k] = true; } }
        for k in 0..segs { if seg_len(k) > LONG { brk[k] = true; brk[(k + 1) % n] = true; } }
        let starts: Vec<usize> = (0..n).filter(|&k| brk[k]).collect();
        if starts.is_empty() {
            // One smooth loop: a circle (two arcs), or a closed curve.
            let (a, m, b) = (v[0], v[n / 3], v[2 * n / 3]);
            if let Some((c, r)) = circle3(a, m, b).filter(|(c, r)| v.iter().all(|q| (dist(*q, *c) - r).abs() <= tol)) {
                let _ = (c, r);
                let (p0, p1) = (self.add_point(v[0]), self.add_point(v[n / 2]));
                let (q0, q1) = (self.add_point(v[n / 4]), self.add_point(v[(3 * n) / 4]));
                let e1 = self.add_ent(Ent::Arc { a: p0, m: q0, b: p1 });
                let e2 = self.add_ent(Ent::Arc { a: p1, m: q1, b: p0 });
                self.cons.push(Con::Tangent { e1, e2 });
                return;
            }
            let fit = fit_points(v, true, tol);
            let ids: Vec<usize> = fit.iter().map(|&k| self.add_point(v[k])).collect();
            self.add_ent(Ent::Spline { pts: ids, closed: true });
            return;
        }
        // Pieces between break points.
        let first_id = self.add_point(v[starts[0]]);
        let mut prev_id = first_id;
        let mut prev_ent: Option<usize> = None;
        let mut first_ent: Option<usize> = None;
        let pieces = if closed { starts.len() } else { starts.len() - 1 };
        for j in 0..pieces {
            let (s0, s1) = (starts[j], if j + 1 < starts.len() { starts[j + 1] } else { starts[0] + n });
            let run: Vec<Pt> = (s0..=s1).map(|k| v[k % n]).collect();
            let end_id = if closed && j + 1 == pieces { first_id } else { self.add_point(v[s1 % n]) };
            let e = if run.len() == 2 || run.iter().all(|q| line_dist(*q, run[0], run[run.len() - 1]) <= tol) {
                self.add_ent(Ent::Line { a: prev_id, b: end_id })
            } else if let Some(mid) = arc_fit(&run, tol) {
                let m = self.add_point(run[mid]);
                self.add_ent(Ent::Arc { a: prev_id, m, b: end_id })
            } else {
                let fit = fit_points(&run, false, tol);
                let mut ids = vec![prev_id];
                for &k in &fit[1..fit.len() - 1] { ids.push(self.add_point(run[k])); }
                ids.push(end_id);
                self.add_ent(Ent::Spline { pts: ids, closed: false })
            };
            if let Some(pe) = prev_ent { if turn(s0 % n) <= 0.14 { self.cons.push(Con::Tangent { e1: pe, e2: e }); } }
            if first_ent.is_none() { first_ent = Some(e); }
            prev_ent = Some(e);
            prev_id = end_id;
        }
        if closed { if let (Some(f), Some(l)) = (first_ent, prev_ent) { if f != l && turn(starts[0]) <= 0.14 { self.cons.push(Con::Tangent { e1: l, e2: f }); } } }
    }
}

// ---------- corners, trim, extend, mirror, patterns, construction pieces ----------

/// Where segment p0-p1 crosses segment q0-q1, as fractions along each.
fn seg_cross(p0: Pt, p1: Pt, q0: Pt, q1: Pt) -> Option<(f64, f64)> {
    let (r, s) = (sub(p1, p0), sub(q1, q0));
    let d = cross(r, s);
    if d.abs() < 1e-12 * (len(r) * len(s)).max(1e-30) { return None; }
    let w = sub(q0, p0);
    let (t, u) = (cross(w, s) / d, cross(w, r) / d);
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some((t, u))
}
/// Where the line through `o` going `u` (unit) meets the circle (c, r), as distances along it.
fn line_circle(o: Pt, u: Pt, c: Pt, r: f64) -> Vec<f64> {
    let w = sub(o, c);
    let b = dot(w, u);
    let disc = b * b - (dot(w, w) - r * r);
    if disc < -1e-12 { return vec![]; }
    let s = disc.max(0.0).sqrt();
    if s < 1e-12 { vec![-b] } else { vec![-b - s, -b + s] }
}

impl Sketch {
    pub fn is_helper(&self, e: usize) -> bool { self.helpers.contains(&e) }
    /// Makes pieces construction pieces (they hold rules but never burn), or ordinary ones again.
    pub fn set_helper(&mut self, ents: &[usize], on: bool) {
        for &e in ents { if e < self.ents.len() { if on && !self.helpers.contains(&e) { self.helpers.push(e); } if !on { self.helpers.retain(|x| *x != e); } } }
        self.helpers.sort_unstable();
    }

    /// The place a fraction `f` along line or arc `e` (arcs by angle).
    fn ent_at(&self, e: usize, f: f64) -> Pt {
        match self.ents[e] {
            Ent::Line { a, b } => add(self.pts[a], scale(sub(self.pts[b], self.pts[a]), f)),
            Ent::Arc { a, m, b } => match circle3(self.pts[a], self.pts[m], self.pts[b]) {
                Some((c, r)) => { let (t0, sw) = sweep(c, self.pts[a], self.pts[m], self.pts[b]); let t = t0 + sw * f; (c.0 + r * t.cos(), c.1 + r * t.sin()) }
                None => add(self.pts[a], scale(sub(self.pts[b], self.pts[a]), f)),
            },
            Ent::Spline { .. } => (0.0, 0.0),
        }
    }
    /// How far along line or arc `e` the place nearest `q` is (0 at its start, 1 at its end; outside 0..1 beyond).
    fn ent_frac(&self, e: usize, q: Pt) -> f64 {
        match self.ents[e] {
            Ent::Line { a, b } => { let d = sub(self.pts[b], self.pts[a]); dot(sub(q, self.pts[a]), d) / dot(d, d).max(1e-30) }
            Ent::Arc { a, m, b } => match circle3(self.pts[a], self.pts[m], self.pts[b]) {
                Some((c, _)) => {
                    let (t0, sw) = sweep(c, self.pts[a], self.pts[m], self.pts[b]);
                    let ang = (q.1 - c.1).atan2(q.0 - c.0);
                    let d = ((ang - t0) * sw.signum()).rem_euclid(TAU);
                    let f = d / sw.abs().max(1e-12);
                    // Past the end: nearer the start (going back) or the end?
                    if f > 1.0 && d - sw.abs() > (TAU - sw.abs()) / 2.0 { (d - TAU) / sw.abs().max(1e-12) } else { f }
                }
                None => 0.0,
            },
            Ent::Spline { .. } => 0.0,
        }
    }
    fn on_piece(&self, e: usize, q: Pt) -> bool { match self.ents[e] { Ent::Spline { .. } => true, _ => (-1e-7..=1.0 + 1e-7).contains(&self.ent_frac(e, q)) } }
    /// The places where pieces `e` and `f` cross (exact for lines and arcs; curves to within 0.01 mm).
    fn cross_points(&self, e: usize, f: usize) -> Vec<Pt> {
        let p = &self.pts;
        let mut v: Vec<Pt> = vec![];
        match (&self.ents[e], &self.ents[f]) {
            (Ent::Line { a, b }, Ent::Line { a: c, b: d }) => { if let Some((t, _)) = seg_cross(p[*a], p[*b], p[*c], p[*d]) { v.push(self.ent_at(e, t)); } }
            (Ent::Line { .. }, Ent::Arc { .. }) | (Ent::Arc { .. }, Ent::Line { .. }) => {
                let (l, k) = if self.ents[e].is_line() { (e, f) } else { (f, e) };
                let Ent::Line { a, b } = self.ents[l] else { unreachable!() };
                if let Some((c, r)) = self.arc_circle(k, p) {
                    let u = unit(sub(p[b], p[a]));
                    for s in line_circle(p[a], u, c, r) { v.push(add(p[a], scale(u, s))); }
                }
            }
            (Ent::Arc { .. }, Ent::Arc { .. }) => {
                if let (Some((c1, r1)), Some((c2, r2))) = (self.arc_circle(e, p), self.arc_circle(f, p)) {
                    let d = dist(c1, c2);
                    if d > 1e-12 && d <= r1 + r2 + 1e-9 && d >= (r1 - r2).abs() - 1e-9 {
                        let x = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
                        let h = (r1 * r1 - x * x).max(0.0).sqrt();
                        let u = unit(sub(c2, c1));
                        let m = add(c1, scale(u, x));
                        v.push(add(m, scale(perp(u), h)));
                        if h > 1e-9 { v.push(sub(m, scale(perp(u), h))); }
                    }
                }
            }
            _ => {
                let (le, lf) = (self.ent_line(e), self.ent_line(f));
                for w in le.windows(2) { for z in lf.windows(2) { if let Some((t, _)) = seg_cross(w[0], w[1], z[0], z[1]) { v.push(add(w[0], scale(sub(w[1], w[0]), t))); } } }
            }
        }
        v.retain(|q| self.on_piece(e, *q) && self.on_piece(f, *q));
        let mut out: Vec<Pt> = vec![];
        for q in v { if !out.iter().any(|o| dist(*o, q) < 1e-7) { out.push(q); } }
        out
    }

    /// Rounds (`round`, radius `r`) or cuts off (each line shortened by `r`) the corner at point `p`, where exactly
    /// two straight lines meet. A rounded corner gets an arc with smooth joins and a Radius dimension. Rules that
    /// were about the sharp corner point are changed to suit or removed; returns how many were removed.
    pub fn corner(&mut self, p: usize, r: f64, round: bool) -> Result<usize, String> {
        if p >= self.pts.len() { return Err("Pick a corner point.".into()); }
        let at = self.ents_at(p);
        let lines: Vec<usize> = at.iter().copied().filter(|&e| self.ents[e].is_line()).collect();
        if at.len() != 2 || lines.len() != 2 { return Err("A corner can only be rounded or cut where exactly two straight lines meet.\n\nHow to fix it: pick the point where two lines join (not a curve or arc, and not where three or more pieces meet).".into()); }
        if !(r > 0.0 && r.is_finite() && r < MAX_SIZE) { return Err("The corner size must be more than 0 mm.".into()); }
        let far = |e: usize| match self.ents[e] { Ent::Line { a, b } => if a == p { b } else { a }, _ => unreachable!() };
        let (e1, e2) = (lines[0], lines[1]);
        let (a, b) = (far(e1), far(e2));
        let c = self.pts[p];
        let (u1, u2) = (unit(sub(self.pts[a], c)), unit(sub(self.pts[b], c)));
        let ang = dot(u1, u2).clamp(-1.0, 1.0).acos();
        if !(1e-3..PI - 1e-3).contains(&ang) { return Err("Those two lines run in a straight line (or fold back on each other), so there is no corner to round or cut.".into()); }
        let t = if round { r / (ang / 2.0).tan() } else { r };
        let short = dist(self.pts[a], c).min(dist(self.pts[b], c));
        if t >= short - 1e-6 { return Err(format!("That is too big for these lines: it needs {} mm of each line, but the shorter one is only {} mm long.\n\nHow to fix it: use a smaller size.", num(t), num(short))); }
        let (q1, q2) = (self.add_point(add(c, scale(u1, t))), self.add_point(add(c, scale(u2, t))));
        // Rules about the sharp corner: a level or upright rule along one of the lines moves to the new end of that
        // line; lengths, fixes and equal lengths no longer mean the same thing and are removed.
        let before = self.cons.len();
        let cons = std::mem::take(&mut self.cons);
        for mut k in cons {
            let at_p = k.own_points().contains(&p);
            match &mut k {
                Con::Level { a: x, b: y, .. } if *x == p || *y == p => {
                    let other = if *x == p { *y } else { *x };
                    let to = if other == a { q1 } else if other == b { q2 } else { continue };
                    if *x == p { *x = to } else { *y = to }
                }
                Con::Equal { e1: x, e2: y } if [*x, *y].iter().any(|z| *z == e1 || *z == e2) => continue,
                _ if at_p => continue,
                _ => {}
            }
            self.cons.push(k);
        }
        let removed = before - self.cons.len();
        for (e, q) in [(e1, q1), (e2, q2)] { for x in self.ents[e].points_mut() { if *x == p { *x = q; } } }
        if round {
            let bis = unit(add(u1, u2));
            let m = add(c, scale(bis, r / (ang / 2.0).sin() - r));
            let qm = self.add_point(m);
            let e3 = self.add_ent(Ent::Arc { a: q1, m: qm, b: q2 });
            self.cons.push(Con::Tangent { e1, e2: e3 });
            self.cons.push(Con::Tangent { e1: e2, e2: e3 });
            self.cons.push(Con::Radius { e: e3, value: num(r) });
        } else {
            self.add_ent(Ent::Line { a: q1, b: q2 });
        }
        self.tidy();
        self.solve(&[])?;
        Ok(removed)
    }

    /// Trims piece `e` (a line or arc) back to the nearest places where other pieces cross it, either side of `at`:
    /// the part under `at` is removed. With nothing crossing it, the whole piece goes. Ends cut on another line or
    /// arc stay on it.
    pub fn trim(&mut self, e: usize, at: Pt) -> Result<String, String> {
        let Some(x) = self.ents.get(e).cloned() else { return Err("Click a line or arc of this sketch.".into()) };
        if x.is_spline() { return Err("Trim works on straight lines and arcs.\n\nHow to fix it: turn the curve into lines first (Sketch window > Straighten), or delete it (Del).".into()); }
        let fc = self.ent_frac(e, at).clamp(0.0, 1.0);
        let mut ts: Vec<(f64, usize)> = (0..self.ents.len()).filter(|&f| f != e).flat_map(|f| self.cross_points(e, f).into_iter().map(move |q| (q, f))).map(|(q, f)| (self.ent_frac(e, q), f)).filter(|(t, _)| *t > 1e-6 && *t < 1.0 - 1e-6).collect();
        ts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let lo = ts.iter().rev().find(|t| t.0 < fc).copied();
        let hi = ts.iter().find(|t| t.0 > fc).copied();
        let (s, en) = x.ends().unwrap();
        if lo.is_none() && hi.is_none() { self.delete(&[], &[e]); return Ok("Nothing crosses that piece, so all of it was removed.".into()); }
        let helper = self.is_helper(e);
        self.cons.retain(|c| !c.ents().contains(&e));
        let mut pieces: Vec<Ent> = vec![];
        let mut ons = vec![];
        let piece = |me: &mut Sketch, f0: f64, f1: f64, a: Option<usize>, b: Option<usize>| -> Ent {
            let a = a.unwrap_or_else(|| me.add_point(me.ent_at(e, f0)));
            let b = b.unwrap_or_else(|| me.add_point(me.ent_at(e, f1)));
            if x.is_arc() { let m = me.add_point(me.ent_at(e, (f0 + f1) / 2.0)); Ent::Arc { a, m, b } } else { Ent::Line { a, b } }
        };
        if let Some((t, f)) = lo { let p = piece(self, 0.0, t, Some(s), None); if let Some(q) = p.ends().map(|z| z.1) { ons.push((q, f)); } pieces.push(p); }
        if let Some((t, f)) = hi { let p = piece(self, t, 1.0, None, Some(en)); if let Some(q) = p.ends().map(|z| z.0) { ons.push((q, f)); } pieces.push(p); }
        self.ents[e] = pieces[0].clone();
        if pieces.len() > 1 { self.ents.push(pieces[1].clone()); if helper { self.helpers.push(self.ents.len() - 1); } }
        // Rules on an end that is now gone go with it.
        for q in [s, en] { if !self.ents.iter().any(|z| z.points().contains(&q)) { self.cons.retain(|c| !c.own_points().contains(&q)); } }
        for (q, f) in ons { if !self.ents[f].is_spline() { self.cons.push(Con::On { p: q, e: f }); } }
        self.tidy();
        self.solve(&[])?;
        Ok("Trimmed.".into())
    }

    /// Extends line `e` from its end nearest `at` until it meets another piece; the end stays on that piece.
    pub fn extend(&mut self, e: usize, at: Pt) -> Result<(), String> {
        let Some(Ent::Line { a, b }) = self.ents.get(e).cloned() else { return Err("Extend works on straight lines.\n\nHow to fix it: click near the end of a line.".into()) };
        let (p, q) = if dist(self.pts[a], at) <= dist(self.pts[b], at) { (a, b) } else { (b, a) };
        if self.ents_at(p).len() > 1 { return Err("That end is joined to another piece, so it cannot move on its own.\n\nHow to fix it: un-snap it first (pick it, then Un-snap Point), or click the other end.".into()); }
        let o = self.pts[p];
        let u = unit(sub(o, self.pts[q]));
        if len(u) == 0.0 { return Err("That line has no length.".into()); }
        let far = add(o, scale(u, MAX_SIZE));
        let mut best: Option<(f64, usize)> = None;
        for f in 0..self.ents.len() {
            if f == e { continue; }
            let mut hits: Vec<f64> = vec![];
            match self.ents[f] {
                Ent::Line { a: c, b: d } => { if let Some((t, _)) = seg_cross(o, far, self.pts[c], self.pts[d]) { hits.push(t * MAX_SIZE); } }
                Ent::Arc { .. } => { if let Some((c, r)) = self.arc_circle(f, &self.pts) { for s in line_circle(o, u, c, r) { if self.on_piece(f, add(o, scale(u, s))) { hits.push(s); } } } }
                Ent::Spline { .. } => { for w in self.ent_line(f).windows(2) { if let Some((t, _)) = seg_cross(o, far, w[0], w[1]) { hits.push(t * MAX_SIZE); } } }
            }
            for s in hits { if s > 1e-6 && best.is_none_or(|b| s < b.0) { best = Some((s, f)); } }
        }
        let Some((s, f)) = best else { return Err("Nothing is in the way of that end, so there is nothing to extend it to.\n\nHow to fix it: draw the piece it should reach first, or drag the end.".into()) };
        self.pts[p] = add(o, scale(u, s));
        if !self.ents[f].is_spline() && !self.ents[f].points().contains(&p) { self.cons.push(Con::On { p, e: f }); }
        self.solve(&[])
    }

    /// Mirrors pieces across line `axis`. Each copy stays a mirror image (Mirror rules), so changing one side
    /// changes the other; points on the mirror line are shared. Returns how many pieces were added.
    pub fn mirror(&mut self, ents: &[usize], axis: usize) -> Result<usize, String> {
        let Some(Ent::Line { a: s0, b: s1 }) = self.ents.get(axis).cloned() else { return Err("The last piece you pick is the mirror line, and it must be a straight line.\n\nHow to fix it: pick the pieces to mirror, then the mirror line last.".into()) };
        let mut pick: Vec<usize> = ents.iter().copied().filter(|&e| e != axis && e < self.ents.len()).collect();
        pick.sort_unstable(); pick.dedup();
        if pick.is_empty() { return Err("Pick the pieces to mirror, then the mirror line last.".into()); }
        let (o, u) = (self.pts[s0], unit(sub(self.pts[s1], self.pts[s0])));
        if len(u) == 0.0 { return Err("The mirror line has no length.".into()); }
        let refl = |q: Pt| { let d = sub(q, o); let along = scale(u, dot(d, u)); sub(add(o, along), sub(d, along)) };
        let mut map: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for &e in &pick {
            let mut x = self.ents[e].clone();
            for p in x.points() {
                if map.contains_key(&p) { continue; }
                let q = self.pts[p];
                if cross(u, sub(q, o)).abs() < 1e-6 {
                    map.insert(p, p);
                    if p != s0 && p != s1 && !self.cons.contains(&Con::On { p, e: axis }) { self.cons.push(Con::On { p, e: axis }); }
                } else {
                    let n = self.add_point(refl(q));
                    map.insert(p, n);
                    self.cons.push(Con::Mirror { a: p, b: n, e: axis });
                }
            }
            for p in x.points_mut() { *p = map[p]; }
            let k = self.add_ent(x);
            if self.is_helper(e) { self.helpers.push(k); }
        }
        if self.pts.len() > MAX_POINTS { return Err(format!("That would make more than {MAX_POINTS} points.")); }
        self.solve(&[])?;
        Ok(pick.len())
    }

    /// Plain copies of pieces, each point moved by `f`. Points shared between the pieces stay shared in each copy.
    fn copy_ents(&mut self, ents: &[usize], f: impl Fn(Pt) -> Pt) {
        let mut map: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for &e in ents {
            let mut x = self.ents[e].clone();
            for p in x.points_mut() { let q = *map.entry(*p).or_insert_with(|| { self.pts.push(f(self.pts[*p])); self.pts.len() - 1 }); *p = q; }
            self.ents.push(x);
            if self.is_helper(e) { self.helpers.push(self.ents.len() - 1); }
        }
    }
    fn pattern_ok(&self, ents: &[usize], copies: usize) -> Result<Vec<usize>, String> {
        let mut pick: Vec<usize> = ents.iter().copied().filter(|&e| e < self.ents.len()).collect();
        pick.sort_unstable(); pick.dedup();
        if pick.is_empty() { return Err("Pick the pieces to copy first.".into()); }
        if copies == 0 { return Err("Ask for at least two (the original and one copy).".into()); }
        let per: usize = pick.iter().map(|&e| self.ents[e].points().len()).sum();
        if per * copies + self.pts.len() > MAX_POINTS { return Err(format!("That would make more than {MAX_POINTS} points.\n\nHow to fix it: ask for fewer copies.")); }
        Ok(pick)
    }
    /// Copies pieces in a grid: `nx` across and `ny` up (the original counts as one), `dx` and `dy` mm apart.
    pub fn pattern_grid(&mut self, ents: &[usize], nx: usize, ny: usize, dx: f64, dy: f64) -> Result<usize, String> {
        if nx == 0 || ny == 0 || nx > 200 || ny > 200 || !dx.is_finite() || !dy.is_finite() { return Err("Use 1 to 200 across and up.".into()); }
        let pick = self.pattern_ok(ents, nx * ny - 1)?;
        for i in 0..nx { for j in 0..ny { if i + j > 0 { self.copy_ents(&pick, |p| (p.0 + dx * i as f64, p.1 + dy * j as f64)); } } }
        Ok(nx * ny - 1)
    }
    /// Copies pieces round `centre`: `n` in all (the original counts as one), spread over `degrees` (360: evenly
    /// all the way round).
    pub fn pattern_ring(&mut self, ents: &[usize], centre: Pt, n: usize, degrees: f64) -> Result<usize, String> {
        if !(2..=360).contains(&n) || !degrees.is_finite() || degrees.abs() > 360.0 || degrees == 0.0 { return Err("Use 2 to 360 copies, spread over an angle from -360 to 360 degrees (not 0).".into()); }
        let pick = self.pattern_ok(ents, n - 1)?;
        let step = if (degrees.abs() - 360.0).abs() < 1e-9 { degrees / n as f64 } else { degrees / (n - 1) as f64 };
        for k in 1..n {
            let (s, c) = (step * k as f64).to_radians().sin_cos();
            self.copy_ents(&pick, |p| { let d = sub(p, centre); (centre.0 + d.0 * c - d.1 * s, centre.1 + d.0 * s + d.1 * c) });
        }
        Ok(n - 1)
    }
}
fn reverse_segs(start: Pt, segs: &[Seg]) -> (Pt, Vec<Seg>) {
    // Points along the way: start, then each piece's end.
    let mut ends = vec![start];
    for s in segs { ends.push(match *s { Seg::Line(b) | Seg::Cubic(_, _, b) => b }); }
    let out = segs.iter().enumerate().rev().map(|(i, s)| match *s { Seg::Line(_) => Seg::Line(ends[i]), Seg::Cubic(c1, c2, _) => Seg::Cubic(c2, c1, ends[i]) }).collect();
    (*ends.last().unwrap(), out)
}

fn line_dist(q: Pt, a: Pt, b: Pt) -> f64 {
    let ab = sub(b, a);
    let l = dot(ab, ab);
    let t = if l > 0.0 { (dot(sub(q, a), ab) / l).clamp(0.0, 1.0) } else { 0.0 };
    dist(q, add(a, scale(ab, t)))
}

/// The point to pass through if `run` is an arc of a circle (within `tol`), less than nearly a full turn.
fn arc_fit(run: &[Pt], tol: f64) -> Option<usize> {
    let n = run.len();
    if n < 4 { return None; }
    let mid = n / 2;
    let (c, r) = circle3(run[0], run[mid], run[n - 1])?;
    if r > 1e5 || !run.iter().all(|q| (dist(*q, c) - r).abs() <= tol) { return None; }
    let (_, sw) = sweep(c, run[0], run[mid], run[n - 1]);
    // Every point must be on the arc itself, in order (not on the rest of the circle).
    if sw.abs() > 6.1 { return None; }
    Some(mid)
}

/// As few of the points of `v` as give a smooth curve within `tol` of them all (indexes into `v`, first and last
/// always kept for open runs).
fn fit_points(v: &[Pt], closed: bool, tol: f64) -> Vec<usize> {
    let n = v.len();
    let all: Vec<usize> = (0..n).collect();
    if n <= 3 { return all; }
    let mut eps = (tol * 4.0).max(0.05);
    for _ in 0..12 {
        let keep = if closed {
            let h = n / 2;
            let mut a = simplify(&v[..=h], eps);
            let b = simplify(&[&v[h..], &v[..1]].concat(), eps);
            a.extend(b[1..b.len() - 1].iter().map(|k| k + h));
            a
        } else { simplify(v, eps) };
        let pts: Vec<Pt> = keep.iter().map(|&k| v[k]).collect();
        let (s, segs) = spline_cubics(&pts, closed, None, None);
        let line = flatten(s, &segs);
        // Both run the same way, so each point is looked for near where the last one was found.
        let mut j = 0usize;
        let ok = line.len() < 2 || v.iter().all(|q| {
            let (lo, hi) = (j.saturating_sub(8), (j + 400).min(line.len() - 1));
            let mut best = (f64::MAX, j);
            for k in lo..hi { let d = line_dist(*q, line[k], line[k + 1]); if d < best.0 { best = (d, k); } }
            j = best.1;
            best.0 <= tol
        });
        if ok || keep.len() >= n { return keep; }
        eps /= 2.0;
    }
    all
}

/// Douglas-Peucker: the indexes of the points to keep so the line stays within `eps`.
fn simplify(v: &[Pt], eps: f64) -> Vec<usize> {
    let n = v.len();
    if n < 3 { return (0..n).collect(); }
    let mut keep = vec![false; n];
    keep[0] = true; keep[n - 1] = true;
    let mut stack = vec![(0, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 { continue; }
        let (mut k, mut dm) = (0, 0.0);
        for i in a + 1..b { let d = line_dist(v[i], v[a], v[b]); if d > dm { dm = d; k = i; } }
        if dm > eps { keep[k] = true; stack.push((a, k)); stack.push((k, b)); }
    }
    (0..n).filter(|&i| keep[i]).collect()
}
