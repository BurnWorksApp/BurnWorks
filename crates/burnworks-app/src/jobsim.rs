//! Reads a job back as moves, for the Preview window, the time estimate and Run G-code's bed check. Jobs BurnWorks
//! makes are straight lines in mm; files from other programs may also have arcs (G2, G3) and inches (G20), which are
//! followed here exactly as GRBL does, so their moves are where the laser really goes.

use burnworks_core::checker::Pt;

/// One straight move: from, to, laser on, speed (mm/min), and the power number S in force.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move { pub a: Pt, pub b: Pt, pub burn: bool, pub feed: f64, pub s: f64 }

/// All XY moves of the job, in order (arcs as short straight pieces). Travel moves use `rapid` mm/min.
pub fn moves(g: &str, rapid: f64) -> Vec<Move> {
    let mut r = Reader::default();
    let mut out = vec![];
    for l in g.lines() { r.step(l, rapid, &mut out); }
    out
}

/// Like `moves`, each with the number of the line it comes from, counted the way `line_times` counts the lines the
/// laser link sends (for the phone monitor's picture of what has burned).
pub fn moves_by_line(g: &str, rapid: f64) -> Vec<(usize, Move)> {
    let mut r = Reader::default();
    let (mut out, mut one) = (vec![], vec![]);
    for (k, l) in g.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).enumerate() {
        one.clear();
        r.step(l, rapid, &mut one);
        out.extend(one.drain(..).map(|m| (k, m)));
    }
    out
}

/// Estimated seconds for each line the laser link sends (the same lines, in the same order: blank lines and
/// `;` notes are never sent). Used for the progress bar and the time left while a job runs.
pub fn line_times(g: &str, rapid: f64) -> Vec<f64> {
    let mut r = Reader::default();
    let mut out = vec![];
    g.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(|l| {
        out.clear();
        r.step(l, rapid, &mut out);
        if out.is_empty() { 0.0 } else { out.iter().map(secs).sum::<f64>() + 0.01 }
    }).collect()
}

/// Follows the position, speed, units and laser state from line to line. `motion`: 0 travel, 1 line, 2 and 3 arcs.
struct Reader { x: f64, y: f64, s: f64, on: bool, motion: u8, f: f64, unit: f64 }
impl Default for Reader { fn default() -> Self { Reader { x: 0.0, y: 0.0, s: 0.0, on: false, motion: 0, f: 1000.0, unit: 1.0 } } }

impl Reader {
    fn step(&mut self, line: &str, rapid: f64, out: &mut Vec<Move>) {
        let line = line.split([';']).next().unwrap_or("");
        // Notes in brackets are left out wherever they are on the line.
        let mut clean = String::new();
        let mut note = false;
        for c in line.chars() { match c { '(' => note = true, ')' => note = false, _ if !note && !c.is_whitespace() => clean.push(c.to_ascii_uppercase()), _ => {} } }
        if clean.is_empty() || clean.starts_with('$') { return; }
        let mut words: Vec<(char, f64)> = vec![];
        let mut word = String::new();
        for ch in clean.chars() { if ch.is_ascii_alphabetic() && !word.is_empty() { words.push(take(&mut word)); } word.push(ch); }
        if !word.is_empty() { words.push(take(&mut word)); }
        fn take(w: &mut String) -> (char, f64) { let t = std::mem::take(w); let (k, v) = t.split_at(1); (k.chars().next().unwrap_or(' '), v.parse().unwrap_or(f64::NAN)) }
        // Units first: G20 or G21 on a line applies to the numbers on that same line.
        for &(k, n) in &words { if k == 'G' && n == 20.0 { self.unit = 25.4; } else if k == 'G' && n == 21.0 { self.unit = 1.0; } }
        let u = self.unit;
        let (mut nx, mut ny, mut moved) = (self.x, self.y, false);
        let (mut i, mut j, mut r) = (0.0, 0.0, None::<f64>);
        for &(k, n) in &words {
            match k {
                'G' if n == 0.0 => self.motion = 0, 'G' if n == 1.0 => self.motion = 1,
                'G' if n == 2.0 => self.motion = 2, 'G' if n == 3.0 => self.motion = 3,
                'M' if n == 3.0 || n == 4.0 => self.on = true, 'M' if n == 5.0 || n == 2.0 || n == 30.0 => self.on = false,
                'S' if n.is_finite() => self.s = n, 'F' if n > 0.0 => self.f = n * u,
                'X' if n.is_finite() => { nx = n * u; moved = true; } 'Y' if n.is_finite() => { ny = n * u; moved = true; }
                'I' if n.is_finite() => i = n * u, 'J' if n.is_finite() => j = n * u, 'R' if n.is_finite() => r = Some(n * u),
                _ => {}
            }
        }
        if !moved { return; }
        let burn = self.motion != 0 && self.on && self.s > 0.0;
        let feed = if self.motion == 0 { rapid } else { self.f };
        let mut push = |a: Pt, b: Pt| if a != b { out.push(Move { a, b, burn, feed, s: self.s }) };
        let (a, b) = ((self.x, self.y), (nx, ny));
        if self.motion >= 2 { for w in arc(a, b, i, j, r, self.motion == 2).windows(2) { push(w[0], w[1]); } }
        else { push(a, b); }
        self.x = nx; self.y = ny;
    }
}

/// An arc from `a` to `b` as points 0.5 mm (at most 1 degree) apart, the way GRBL draws it: the centre is `a` plus
/// (i, j), or found from the radius `r` (negative: the longer way round). A whole circle when `a` and `b` are the
/// same. A straight line if the arc cannot be made.
fn arc(a: Pt, b: Pt, i: f64, j: f64, r: Option<f64>, clockwise: bool) -> Vec<Pt> {
    let (i, j) = match r {
        Some(r) => {
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let d = x.hypot(y);
            let q = 4.0 * r * r - x * x - y * y;
            if d < 1e-12 || q < 0.0 { return vec![a, b]; }
            let mut h = -q.sqrt() / d;
            if !clockwise { h = -h; }
            if r < 0.0 { h = -h; }
            (0.5 * (x - y * h), 0.5 * (y + x * h))
        }
        None => (i, j),
    };
    let c = (a.0 + i, a.1 + j);
    let rad = i.hypot(j);
    if rad < 1e-9 || !rad.is_finite() { return vec![a, b]; }
    let a0 = (a.1 - c.1).atan2(a.0 - c.0);
    let mut sweep = (b.1 - c.1).atan2(b.0 - c.0) - a0;
    const EPS: f64 = 5e-7;
    if clockwise { if sweep >= -EPS { sweep -= std::f64::consts::TAU; } } else if sweep <= EPS { sweep += std::f64::consts::TAU; }
    let n = ((sweep.abs() * rad / 0.5).max(sweep.abs().to_degrees())).ceil().clamp(1.0, 20_000.0) as usize;
    let mut v: Vec<Pt> = (0..n).map(|k| { let t = a0 + sweep * k as f64 / n as f64; (c.0 + rad * t.cos(), c.1 + rad * t.sin()) }).collect();
    v.push(b);
    v
}

/// Seconds a move takes (no slowing for corners, so real jobs take a little longer).
pub fn secs(m: &Move) -> f64 { (m.b.0 - m.a.0).hypot(m.b.1 - m.a.1) / m.feed.max(1.0) * 60.0 }

/// Burn length, travel length (mm) and estimated time (seconds), with a small allowance for speeding up and
/// slowing down at each change of direction.
pub fn stats(m: &[Move]) -> (f64, f64, f64) {
    let (mut burn, mut travel, mut t) = (0.0, 0.0, 0.0);
    for v in m { let l = (v.b.0 - v.a.0).hypot(v.b.1 - v.a.1); if v.burn { burn += l } else { travel += l } t += secs(v) + 0.01; }
    (burn, travel, t)
}

pub fn clock(s: f64) -> String { let s = s.max(0.0).round() as u64; if s >= 3600 { format!("{}h {:02}m {:02}s", s / 3600, s / 60 % 60, s % 60) } else { format!("{}m {:02}s", s / 60, s % 60) } }
