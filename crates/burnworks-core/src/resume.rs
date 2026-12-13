//! Continuing a job after STOP, and the spots used to line the material up again (Align).
//!
//! STOP resets the controller, so the moves it had accepted but not yet done are lost. GRBL holds up to 15 moves
//! ahead of the one running, so the job starts again 16 lines before the last one the laser confirmed: a little of
//! what was already burned is burned again (the window says so), but nothing is missed.
//!
//! The continued job is made only from the stopped job's own lines: first a move to where line N starts with the
//! laser off, then the feed, power, laser mode and air that were in force there, then line N onward. Every line
//! still goes through the safety gate before anything is sent.

use crate::gate::words;

/// How many lines before the last confirmed one the job starts again.
pub const BACK: usize = 16;

/// A job that was stopped: the exact lines it sent, and how many the laser confirmed.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopped { pub lines: Vec<String>, pub done: usize }

/// The state in force before a line: position, motion mode, feed, power, laser mode, air.
#[derive(Clone, Debug, Default)]
struct Modal { pos: [Option<f64>; 3], motion: u8, f: Option<f64>, s: f64, beam: u8, air: bool, relative: bool, inches: bool }

impl Modal {
    fn step(&mut self, line: &str) -> Result<(), String> {
        let up = line.trim().to_ascii_uppercase();
        if up.is_empty() || up.starts_with(';') || up.starts_with('(') { return Ok(()); }
        if up.starts_with('$') { if up == "$H" { self.pos = [Some(0.0), Some(0.0), Some(0.0)]; } return Ok(()); }
        let w = words(&up).map_err(|_| format!("a line BurnWorks cannot read: {line}"))?;
        // Moves made in other ways (arcs by centre are fine; machine coordinates or a new zero are not).
        for &(c, v) in &w {
            match (c, v) {
                ('G', v) if v == 0.0 || v == 1.0 || v == 2.0 || v == 3.0 => self.motion = v as u8,
                ('G', v) if v == 90.0 => self.relative = false,
                ('G', v) if v == 91.0 => self.relative = true,
                ('G', v) if v == 20.0 => self.inches = true,
                ('G', v) if v == 21.0 => self.inches = false,
                ('G', v) if v == 53.0 || v == 92.0 || v == 10.0 || v == 28.0 || v == 30.0 => return Err(format!("the job moves in a way that cannot be continued (G{v})")),
                ('M', v) if v == 3.0 || v == 4.0 => self.beam = v as u8,
                ('M', v) if v == 5.0 => self.beam = 0,
                ('M', v) if v == 7.0 || v == 8.0 => self.air = true,
                ('M', v) if v == 9.0 => self.air = false,
                ('S', v) => self.s = v,
                ('F', v) => self.f = Some(v),
                _ => {}
            }
        }
        for &(c, v) in &w {
            let i = match c { 'X' => 0, 'Y' => 1, 'Z' => 2, _ => continue };
            self.pos[i] = Some(if self.relative { self.pos[i].unwrap_or(0.0) + v } else { v });
        }
        Ok(())
    }
}

/// A number as G-code: up to 3 decimals, no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// The line the job starts again from.
/// (Confirmed lines past the end count as the end: the last moves may still not have been done.)
pub fn restart_at(st: &Stopped) -> usize { st.done.min(st.lines.len()).saturating_sub(BACK) }

/// The continued job: from `restart_at`, with the state that was in force there set up first.
pub fn continue_lines(st: &Stopped) -> Result<Vec<String>, String> {
    let n = restart_at(st);
    if n >= st.lines.len() { return Err("the job had already sent all its lines".into()); }
    let mut m = Modal::default();
    for l in &st.lines[..n] { m.step(l)?; }
    // Lines after the restart must not need anything this cannot set up.
    let mut later = m.clone();
    for l in &st.lines[n..] { later.step(l)?; }
    if m.relative || m.inches { return Err("the job used relative moves or inches where it stopped".into()); }
    let mut out: Vec<String> = vec!["G21".into(), "G90".into(), "M5".into()];
    out.push(if m.air { "M8".into() } else { "M9".into() });
    // To where line N starts, with the laser off. (Nothing known yet: the job starts from its beginning.)
    match (m.pos[0], m.pos[1]) {
        (Some(x), Some(y)) => out.push(format!("G0 X{} Y{}", num(x), num(y))),
        _ => { let mut all = vec![]; all.extend(st.lines.iter().cloned()); return Ok(all); }
    }
    if let Some(z) = m.pos[2] { out.push(format!("G0 Z{}", num(z))); }
    if m.beam != 0 { out.push(format!("M{} S0", m.beam)); }
    // Line N itself, with its motion, feed and power written out (it may have relied on earlier lines for them).
    let first = st.lines[n].trim().to_string();
    let w = words(&first.to_ascii_uppercase()).unwrap_or_default();
    let has = |c: char| w.iter().any(|x| x.0 == c);
    let moves = has('X') || has('Y') || has('Z');
    let mut line = first.clone();
    if moves && !w.iter().any(|&(c, v)| c == 'G' && (0.0..=3.0).contains(&v)) { line = format!("G{} {line}", m.motion); }
    let motion = w.iter().find(|&&(c, v)| c == 'G' && (0.0..=3.0).contains(&v)).map(|x| x.1 as u8).unwrap_or(m.motion);
    if moves && motion != 0 {
        if !has('F') { if let Some(f) = m.f { line += &format!(" F{}", num(f)); } }
        if !has('S') && m.beam != 0 { line += &format!(" S{}", num(m.s)); }
    }
    out.push(line);
    out.extend(st.lines[n + 1..].iter().cloned());
    Ok(out)
}

/// Every position the lines move to (absolute millimetres), for checking them against the bed.
pub fn positions(lines: &[String]) -> Vec<(f64, f64)> {
    let mut m = Modal::default();
    let mut out = vec![];
    for l in lines { if m.step(l).is_err() { break; } if let (Some(x), Some(y)) = (m.pos[0], m.pos[1]) { if out.last() != Some(&(x, y)) { out.push((x, y)); } } }
    out
}

/// Spots the laser had already burned before the restart line (ends of burning moves), for lining up the material.
pub fn burned_points(st: &Stopped) -> Vec<(f64, f64)> {
    let n = restart_at(st);
    let mut m = Modal::default();
    let mut out: Vec<(f64, f64)> = vec![];
    for l in &st.lines[..n] {
        let before = m.clone();
        if m.step(l).is_err() { break; }
        let burning = (1..=3).contains(&m.motion) && m.beam != 0 && m.s > 0.0;
        if !burning { continue; }
        for p in [before.pos, m.pos] {
            if let (Some(x), Some(y)) = (p[0], p[1]) {
                if !out.iter().any(|q| (q.0 - x).abs() < 0.5 && (q.1 - y).abs() < 0.5) { out.push((x, y)); }
            }
        }
    }
    out
}

/// `k` of the points, as far apart from each other as possible (the first is the one furthest from the middle).
pub fn spread(points: &[(f64, f64)], k: usize) -> Vec<usize> {
    if points.is_empty() || k == 0 { return vec![]; }
    let d = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).hypot(a.1 - b.1);
    let mid = points.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let mid = (mid.0 / points.len() as f64, mid.1 / points.len() as f64);
    let first = (0..points.len()).max_by(|&a, &b| d(points[a], mid).total_cmp(&d(points[b], mid))).unwrap_or(0);
    let mut pick = vec![first];
    while pick.len() < k.min(points.len()) {
        let next = (0..points.len()).filter(|i| !pick.contains(i))
            .max_by(|&a, &b| { let da = pick.iter().map(|&p| d(points[a], points[p])).fold(f64::MAX, f64::min); let db = pick.iter().map(|&p| d(points[b], points[p])).fold(f64::MAX, f64::min); da.total_cmp(&db) });
        match next { Some(i) => pick.push(i), None => break }
    }
    pick
}

/// How the material moved, found from spots the laser burned (where they should be) and where the owner found
/// them with the Align dot: a turn about the origin, then a shift. `errors` is how far each found spot is from the
/// fitted one (mm): with 2 spots it is always about 0, with 3 or more it shows how well they agree.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit { pub angle: f64, pub dx: f64, pub dy: f64, pub errors: Vec<f64> }

/// The largest correction allowed: anything bigger means the laser lost its place or the material was moved a lot,
/// and the owner should home the laser or put the material back instead.
pub const MAX_SHIFT_MM: f64 = 10.0;
pub const MAX_TURN_DEGREES: f64 = 3.0;

impl Fit {
    pub fn apply(&self, p: (f64, f64)) -> (f64, f64) {
        let (s, c) = self.angle.sin_cos();
        (c * p.0 - s * p.1 + self.dx, s * p.0 + c * p.1 + self.dy)
    }
    /// The largest error, in mm.
    pub fn worst(&self) -> f64 { self.errors.iter().cloned().fold(0.0, f64::max) }
}

/// The best fit (least squares, turn and shift only: the material does not stretch) of `found` onto `expected`.
/// At least 2 spots, at least 1 mm apart.
pub fn fit(expected: &[(f64, f64)], found: &[(f64, f64)]) -> Result<Fit, String> {
    let n = expected.len();
    if n != found.len() { return Err("each spot needs a found position".into()); }
    if n < 2 { return Err("at least 2 spots are needed".into()); }
    if expected.iter().chain(found).any(|p| !p.0.is_finite() || !p.1.is_finite()) { return Err("a position is not a number".into()); }
    let mean = |v: &[(f64, f64)]| { let s = v.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1)); (s.0 / n as f64, s.1 / n as f64) };
    let (ce, cf) = (mean(expected), mean(found));
    if expected.iter().all(|p| (p.0 - ce.0).hypot(p.1 - ce.1) < 0.5) { return Err("the spots are too close together (pick spots at least 1 mm apart, the further the better)".into()); }
    let (mut dot, mut cross) = (0.0, 0.0);
    for (e, f) in expected.iter().zip(found) {
        let (a, b) = ((e.0 - ce.0, e.1 - ce.1), (f.0 - cf.0, f.1 - cf.1));
        dot += a.0 * b.0 + a.1 * b.1;
        cross += a.0 * b.1 - a.1 * b.0;
    }
    let angle = cross.atan2(dot);
    let (s, c) = angle.sin_cos();
    let mut f = Fit { angle, dx: cf.0 - (c * ce.0 - s * ce.1), dy: cf.1 - (s * ce.0 + c * ce.1), errors: vec![] };
    f.errors = expected.iter().zip(found).map(|(e, g)| { let p = f.apply(*e); (p.0 - g.0).hypot(p.1 - g.1) }).collect();
    Ok(f)
}

/// Whether a correction is small enough to use, and if not, why (with what to do instead).
pub fn fit_ok(f: &Fit, points: &[(f64, f64)]) -> Result<(), String> {
    if f.angle.abs().to_degrees() > MAX_TURN_DEGREES { return Err(format!("the material looks turned by {:.1} degrees (at most {MAX_TURN_DEGREES} can be corrected)", f.angle.to_degrees())); }
    let moved = points.iter().map(|&p| { let q = f.apply(p); (q.0 - p.0).hypot(q.1 - p.1) }).fold(0.0, f64::max);
    if moved > MAX_SHIFT_MM { return Err(format!("the material looks moved by {moved:.1} mm (at most {MAX_SHIFT_MM} can be corrected)")); }
    Ok(())
}

/// The lines moved and turned by `f`. Every move is written out with both X and Y (a turn changes both); arc
/// centres (I, J) are turned too. Only for absolute millimetre moves, which is all BurnWorks's jobs use.
pub fn moved_lines(lines: &[String], f: &Fit) -> Result<Vec<String>, String> {
    let mut m = Modal::default();
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        m.step(l)?;
        if m.relative || m.inches { return Err("the job uses relative moves or inches".into()); }
        let up = l.trim().to_ascii_uppercase();
        if up.is_empty() || up.starts_with('$') || up.starts_with(';') || up.starts_with('(') { out.push(l.clone()); continue; }
        let w = words(&up).map_err(|_| format!("a line BurnWorks cannot read: {l}"))?;
        let moves = w.iter().any(|x| x.0 == 'X' || x.0 == 'Y');
        let has_ij = w.iter().any(|x| x.0 == 'I' || x.0 == 'J');
        if !moves && !has_ij { out.push(l.clone()); continue; }
        let mut s: Vec<String> = w.iter().filter(|x| !"XYIJ".contains(x.0)).map(|&(c, v)| format!("{c}{}", num(v))).collect();
        if moves {
            let (Some(x), Some(y)) = (m.pos[0], m.pos[1]) else { return Err(format!("a move before the position is known: {l}")) };
            let p = f.apply((x, y));
            s.push(format!("X{}", num(p.0)));
            s.push(format!("Y{}", num(p.1)));
        }
        if has_ij {
            let g = |c: char| w.iter().find(|x| x.0 == c).map(|x| x.1).unwrap_or(0.0);
            let (sn, cs) = f.angle.sin_cos();
            let (i, j) = (g('I'), g('J'));
            s.push(format!("I{}", num(cs * i - sn * j)));
            s.push(format!("J{}", num(sn * i + cs * j)));
        }
        out.push(s.join(" "));
    }
    Ok(out)
}
