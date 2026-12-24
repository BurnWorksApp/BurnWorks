//! Reads a job back as moves, for the Preview window, the time estimate and Run G-code's bed check. Jobs BurnWorks
//! makes are straight lines in mm; files from other programs may also have arcs (G2, G3) and inches (G20), which are
//! followed here exactly as GRBL does, so their moves are where the laser really goes.

use burnworks_core::checker::Pt;
use burnworks_core::motion::{arc, Limits, Stops, Timer};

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
pub fn line_times(g: &str, lim: &Limits) -> Vec<f64> { timed(g, lim, |_| {}).0 }

/// All XY moves of the job with the seconds each takes. Waits and Z moves count with the move before them (or after,
/// at the start), so the times add up to the whole job.
pub fn timed_moves(g: &str, lim: &Limits) -> (Vec<Move>, Vec<f64>) {
    let mut moves = vec![];
    let (lines, of) = timed(g, lim, |m| moves.push(m));
    let mut secs: Vec<f64> = of.iter().map(|x| x.1).collect();
    // What a line takes beyond its moves: waits and Z moves.
    let (mut k, mut owed) = (0, 0.0);
    for (i, t) in lines.iter().enumerate() {
        let mut own = 0.0;
        while k < of.len() && of[k].0 == i { own += of[k].1; secs[k] += std::mem::take(&mut owed); k += 1; }
        let more = (t - own).max(0.0);
        if k > 0 { secs[k - 1] += more; } else { owed += more; }
    }
    (moves, secs)
}

/// Seconds for each line, and for each XY move with the number of its line.
fn timed(g: &str, lim: &Limits, mut each: impl FnMut(Move)) -> (Vec<f64>, Vec<(usize, f64)>) {
    let mut r = Reader::default();
    let mut t = Timer::new(*lim);
    let (mut one, mut lines, mut owner) = (vec![], vec![], vec![]);
    for (k, l) in g.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).enumerate() {
        one.clear();
        // Travel goes as fast as each axis allows (the timer knows how fast that is).
        r.step(l, f64::MAX, &mut one);
        if r.halt { t.stop(); }
        lines.push(r.wait);
        let n = one.len() as f64;
        for m in one.drain(..) { if t.add([m.b.0 - m.a.0, m.b.1 - m.a.1, r.dz / n], m.feed) { owner.push((k, true)); each(m); } }
        if n == 0.0 && r.dz != 0.0 && t.add([0.0, 0.0, r.dz], if r.motion == 0 { f64::MAX } else { r.f }) { owner.push((k, false)); }
    }
    let mut of = vec![];
    for (s, (k, xy)) in t.finish().into_iter().zip(owner) { lines[k] += s; if xy { of.push((k, s)); } }
    // Galvo repeat marking: the controller runs the whole job `rounds` times, so every line takes that much longer.
    let n = if lim.rounds.is_finite() && lim.rounds >= 1.0 { lim.rounds } else { 1.0 };
    if n != 1.0 { for v in &mut lines { *v *= n; } for v in &mut of { v.1 *= n; } }
    (lines, of)
}
/// Follows the position, speed, units and laser state from line to line. `motion`: 0 travel, 1 line, 2 and 3 arcs.
/// About the line just read: `halt` the head stops before it, `wait` seconds it waits (G4), `dz` how far Z moves.
struct Reader { x: f64, y: f64, z: f64, s: f64, on: bool, motion: u8, f: f64, unit: f64, stops: Stops, halt: bool, wait: f64, dz: f64 }
impl Default for Reader { fn default() -> Self { Reader { x: 0.0, y: 0.0, z: 0.0, s: 0.0, on: false, motion: 0, f: 1000.0, unit: 1.0, stops: Stops::default(), halt: false, wait: 0.0, dz: 0.0 } } }

impl Reader {
    fn step(&mut self, line: &str, rapid: f64, out: &mut Vec<Move>) {
        (self.halt, self.wait, self.dz) = (false, 0.0, 0.0);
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
        self.halt = self.stops.line(&words);
        if words.contains(&('G', 4.0)) { self.wait = words.iter().find(|w| w.0 == 'P' && w.1.is_finite()).map_or(0.0, |w| w.1.clamp(0.0, 3600.0)); return; }
        let (mut nx, mut ny, mut moved) = (self.x, self.y, false);
        let (mut i, mut j, mut r) = (0.0, 0.0, None::<f64>);
        for &(k, n) in &words {
            match k {
                'G' if n == 0.0 => self.motion = 0, 'G' if n == 1.0 => self.motion = 1,
                'G' if n == 2.0 => self.motion = 2, 'G' if n == 3.0 => self.motion = 3,
                'M' if n == 3.0 || n == 4.0 => self.on = true, 'M' if n == 5.0 || n == 2.0 || n == 30.0 => self.on = false,
                'S' if n.is_finite() => self.s = n, 'F' if n > 0.0 => self.f = n * u,
                'X' if n.is_finite() => { nx = n * u; moved = true; } 'Y' if n.is_finite() => { ny = n * u; moved = true; }
                'I' if n.is_finite() => i = n * u, 'Z' if n.is_finite() => { self.dz = n * u - self.z; self.z = n * u; } 'J' if n.is_finite() => j = n * u, 'R' if n.is_finite() => r = Some(n * u),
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

/// Burn length and travel length (mm).
pub fn lengths(m: &[Move]) -> (f64, f64) {
    let (mut burn, mut travel) = (0.0, 0.0);
    for v in m { let l = (v.b.0 - v.a.0).hypot(v.b.1 - v.a.1); if v.burn { burn += l } else { travel += l } }
    (burn, travel)
}

pub fn clock(s: f64) -> String { let s = s.max(0.0).round() as u64; if s >= 3600 { format!("{}h {:02}m {:02}s", s / 3600, s / 60 % 60, s % 60) } else { format!("{}m {:02}s", s / 60, s % 60) } }
