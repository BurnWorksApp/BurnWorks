//! HPGL plot file import (.plt, .hpgl, .hgl): the lines a pen plotter or cutter would draw, in millimetres, with
//! each pen number on its own layer (as colours are for SVG). Written from the HP-GL and HP-GL/2 published command
//! descriptions; it reads only what draws lines (pen up and down, absolute and relative moves, circles, arcs,
//! rectangles, scaling) and says what it left out (text labels, other drawing commands).
//!
//! Nothing in the file is ever run: it is read as numbers and two-letter commands, and the number of points is
//! capped so a damaged or hostile file cannot hang BurnWorks or use up its memory.

use crate::doc::*;
use crate::files::Found;
use burnworks_core::checker::Pt;

/// Plotter units in one millimetre.
const PU_MM: f64 = 40.0;
/// Most points brought in from one file (the design as a whole may hold 5 million).
pub(crate) const MAX_PTS: usize = 2_000_000;
/// More separate lines than this are put together, one shape per layer, so the design stays quick to work with.
pub(crate) const MANY_PATHS: usize = 5_000;
/// Furthest from the origin a point may be, in mm (a damaged file can say anything).
pub(crate) const FAR: f64 = 1_000_000.0;
/// How far the straight pieces of a curve may stray from the true curve, in mm.
pub(crate) const TOL: f64 = 0.01;

// ---------- lines, shared with the G-code import ----------

/// Collects drawn lines into paths. A line that starts where the last one ended continues the same path; a line
/// with a different `key` (pen or power) starts a new path but remembers that it joins on, so keys can be merged.
pub(crate) struct Strokes { done: Vec<(u32, Vec<Pt>, bool)>, cur: Vec<Pt>, key: u32, joins: bool, pub total: usize, pub full: bool, pub far: usize }

impl Strokes {
    pub fn new() -> Self { Strokes { done: vec![], cur: vec![], key: 0, joins: false, total: 0, full: false, far: 0 } }
    /// True when the point is a real number not absurdly far away (counted otherwise).
    fn ok(&mut self, p: Pt) -> bool { let ok = p.0.is_finite() && p.1.is_finite() && p.0.abs() < FAR && p.1.abs() < FAR; if !ok { self.far += 1; } ok }
    /// A straight line from `a` to `b` drawn with `key`.
    pub fn line(&mut self, a: Pt, b: Pt, key: u32) {
        if self.full || !self.ok(a) || !self.ok(b) { self.end(); return; }
        let near = |p: Pt, q: Pt| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9;
        let follows = self.cur.last().is_some_and(|&l| near(l, a));
        if !(follows && key == self.key) {
            self.end();
            self.joins = follows;
            self.key = key;
            self.cur.push(a);
            self.total += 1;
        }
        if near(*self.cur.last().unwrap(), b) { return; }
        if self.total >= MAX_PTS { self.full = true; self.end(); return; }
        push(&mut self.cur, b);
        self.total += 1;
    }
    /// The pen lifts (or the laser goes off): the next line starts a new path.
    pub fn end(&mut self) {
        let p = std::mem::take(&mut self.cur);
        if p.len() > 1 { self.done.push((self.key, p, self.joins)); }
        self.joins = false;
    }
    /// A whole closed path drawn with `key` (a circle, a rectangle), apart from the lines around it.
    pub fn closed(&mut self, pts: Vec<Pt>, key: u32) {
        self.end();
        if self.full { return; }
        let mut first = None;
        for w in pts.windows(2) { self.line(w[0], w[1], key); first.get_or_insert(w[0]); }
        if let (Some(f), Some(&l)) = (first, pts.last()) { self.line(l, f, key); }
        self.end();
    }
    /// The keys used so far, in order of first use.
    pub fn keys(&self) -> Vec<u32> { let mut v: Vec<u32> = vec![]; for d in &self.done { if !v.contains(&d.0) { v.push(d.0); } } v }
    /// Puts every key into one: paths split only by a key change become one again.
    pub fn merge_keys(&mut self) {
        self.end();
        let mut out: Vec<(u32, Vec<Pt>, bool)> = vec![];
        for (_, p, joins) in std::mem::take(&mut self.done) {
            match out.last_mut() { Some(l) if joins => for &q in &p[1..] { push(&mut l.1, q) }, _ => out.push((0, p, false)) }
        }
        self.done = out;
    }
    /// The shapes: one per path, or with very many paths one per key. `color` gives each key its colour (layer).
    pub fn finish(mut self, color: impl Fn(u32) -> u32) -> Vec<Found> {
        self.end();
        let shape = |mut p: Vec<Pt>| { let n = p.len(); let closed = n > 3 && (p[0].0 - p[n - 1].0).abs() < 1e-6 && (p[0].1 - p[n - 1].1).abs() < 1e-6; if closed { p.pop(); } (p, closed) };
        if self.done.len() <= MANY_PATHS {
            return self.done.into_iter().map(|(k, p, _)| { let (pts, closed) = shape(p); Found { kind: Kind::Path { pts, closed }, color: color(k), filled: false, at: ID } }).collect();
        }
        let keys = self.keys();
        let mut by: Vec<Vec<(Vec<Pt>, bool)>> = vec![vec![]; keys.len()];
        for (k, p, _) in self.done { let i = keys.iter().position(|x| *x == k).unwrap_or(0); by[i].push(shape(p)); }
        keys.into_iter().zip(by).map(|(k, paths)| Found { kind: Kind::Multi { paths }, color: color(k), filled: false, at: ID }).collect()
    }
    pub fn paths(&self) -> usize { self.done.len() + usize::from(self.cur.len() > 1) }
}

/// Adds a point, dropping the one before when the three lie on one straight line going the same way (a raster
/// line made of many short pieces becomes one line).
fn push(v: &mut Vec<Pt>, b: Pt) {
    if let [.., p, q] = v.as_slice() {
        let (ux, uy, wx, wy) = (q.0 - p.0, q.1 - p.1, b.0 - q.0, b.1 - q.1);
        let (lu, lw) = (ux.hypot(uy), wx.hypot(wy));
        if (ux * wy - uy * wx).abs() <= 1e-9 * lu * lw && ux * wx + uy * wy > 0.0 { *v.last_mut().unwrap() = b; return; }
    }
    v.push(b);
}

/// Points along an arc around `c` from angle `a0`, turning `sweep` radians (anticlockwise when positive), with the
/// radius going from `r0` to `r1` (they differ slightly when a file's numbers are rounded). Start not included.
pub(crate) fn arc(c: Pt, r0: f64, r1: f64, a0: f64, sweep: f64, tol: f64) -> Vec<Pt> {
    let r = r0.max(r1).max(1e-9);
    let step = (8.0 * tol / r).sqrt().max(1e-6);
    let n = (sweep.abs() / step).ceil().clamp(1.0, 4096.0) as usize;
    (1..=n).map(|i| { let t = i as f64 / n as f64; let (a, rr) = (a0 + sweep * t, r0 + (r1 - r0) * t); (c.0 + rr * a.cos(), c.1 + rr * a.sin()) }).collect()
}

// ---------- HPGL ----------

/// What the file had that was not brought in.
#[derive(Default)]
struct Left { labels: usize, other: Vec<(String, usize)>, turned: bool, sc_no_ip: bool, ip: bool }

/// Plotter state: user units to plotter units (scale x, scale y, offset x, offset y), and the scaling points.
struct Plot { pos: Pt, down: bool, rel: bool, pen: u32, p1: Pt, p2: Pt, sc: Option<[f64; 5]>, k: [f64; 4] }

impl Plot {
    fn new() -> Self { Plot { pos: (0.0, 0.0), down: false, rel: false, pen: 1, p1: (0.0, 0.0), p2: (10_000.0, 10_000.0), sc: None, k: [1.0, 1.0, 0.0, 0.0] } }
    /// Works out user units to plotter units from the scaling (SC) and scaling points (IP).
    fn rescale(&mut self) {
        let Some([x0, x1, y0, y1, kind]) = self.sc else { self.k = [1.0, 1.0, 0.0, 0.0]; return };
        let (w, h) = (self.p2.0 - self.p1.0, self.p2.1 - self.p1.1);
        let k = if kind == 2.0 {
            // Point-factor scaling: x1 and y1 are plotter units per user unit.
            [x1, y1, self.p1.0 - x0 * x1, self.p1.1 - y0 * y1]
        } else {
            let (mut sx, mut sy) = (w / (x1 - x0), h / (y1 - y0));
            let (mut ox, mut oy) = (0.0, 0.0);
            if kind == 1.0 {
                // Same scale both ways, centred in the space left over.
                let s = sx.abs().min(sy.abs());
                ox = (w - s * sx.signum() * (x1 - x0)) / 2.0;
                oy = (h - s * sy.signum() * (y1 - y0)) / 2.0;
                sx = s * sx.signum();
                sy = s * sy.signum();
            }
            [sx, sy, self.p1.0 - x0 * sx + ox, self.p1.1 - y0 * sy + oy]
        };
        self.k = if k.iter().all(|v| v.is_finite()) && k[0] != 0.0 && k[1] != 0.0 { k } else { [1.0, 1.0, 0.0, 0.0] };
    }
    /// A point in user units to mm.
    fn mm(&self, p: Pt) -> Pt { ((p.0 * self.k[0] + self.k[2]) / PU_MM, (p.1 * self.k[1] + self.k[3]) / PU_MM) }
    /// The curve tolerance in user units.
    fn tol(&self) -> f64 { TOL * PU_MM / self.k[0].abs().min(self.k[1].abs()).max(1e-12) }
}

/// The plotter commands this reads or knows to leave out.
const KNOWN: [&[u8; 2]; 31] = [b"PU", b"PD", b"PA", b"PR", b"LB", b"DT", b"IN", b"DF", b"SP", b"IP", b"SC", b"RO", b"CI", b"AA", b"AR", b"EA", b"ER", b"RA", b"RR", b"PE", b"EW", b"WG", b"AT", b"RT", b"BZ", b"BR", b"EP", b"FP", b"PM", b"SM", b"CP"];

/// Reads one number, if there is one at `i` (after spaces and commas). HPGL numbers have no exponent.
fn number(b: &[u8], i: &mut usize) -> Option<f64> {
    while *i < b.len() && matches!(b[*i], b' ' | b',' | b'\t' | b'\r' | b'\n') { *i += 1; }
    let s = *i;
    let mut j = s;
    if j < b.len() && matches!(b[j], b'+' | b'-') { j += 1; }
    let d = j;
    while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') { j += 1; }
    if j == d { return None; }
    *i = j;
    std::str::from_utf8(&b[s..j]).ok()?.parse::<f64>().ok().map(|v| if v.is_finite() { v } else { 0.0 })
}

/// The shapes in an HPGL file, in mm with y up, and notes on what was left out (each says how to fix it).
pub fn load(data: &[u8]) -> Result<(Vec<Found>, Vec<String>), String> {
    let b = data;
    let mut st = Plot::new();
    let mut out = Strokes::new();
    let mut left = Left::default();
    let mut term = 3u8; // the end of a text label
    let mut i = 0;
    let mut commands = 0usize;
    while i < b.len() && !out.full {
        let c = b[i];
        // Printer-language codes around HPGL/2 (ESC % ... A/B, ESC E): skipped up to and including their letter.
        if c == 0x1b { i += 1; while i < b.len() && !b[i].is_ascii_alphabetic() { i += 1; } i += 1; continue; }
        if c == b'"' { i += 1; while i < b.len() && b[i] != b'"' { i += 1; } i += 1; continue; }
        if !(c.is_ascii_alphabetic() && i + 1 < b.len() && b[i + 1].is_ascii_alphabetic()) { i += 1; continue; }
        let name = [c.to_ascii_uppercase(), b[i + 1].to_ascii_uppercase()];
        i += 2;
        // Only real plotter commands count (ordinary words in a text file are pairs of letters too).
        if KNOWN.iter().any(|k| **k == name) && b.get(i).is_none_or(|n| !n.is_ascii_alphabetic()) { commands += 1; }
        match &name {
            b"PU" | b"PD" | b"PA" | b"PR" => {
                match &name { b"PU" => { st.down = false; out.end(); } b"PD" => st.down = true, b"PA" => st.rel = false, _ => st.rel = true }
                // Any number of x,y pairs, each a move with the pen as it is now.
                while let Some(x) = number(b, &mut i) {
                    let Some(y) = number(b, &mut i) else { break };
                    let to = if st.rel { (st.pos.0 + x, st.pos.1 + y) } else { (x, y) };
                    if st.down && st.pen != 0 { out.line(st.mm(st.pos), st.mm(to), st.pen); } else { out.end(); }
                    st.pos = to;
                    if out.full { break; }
                }
            }
            b"LB" => {
                left.labels += 1;
                while i < b.len() && b[i] != term { i += 1; }
                i += 1;
            }
            b"DT" => {
                // The character that ends text labels from now on (DT; on its own: back to the usual one).
                term = if i < b.len() && b[i] != b';' { b[i] } else { 3 };
                if i < b.len() && b[i] != b';' { i += 1; }
            }
            _ => {
                let mut v: Vec<f64> = vec![];
                while let Some(x) = number(b, &mut i) { if v.len() < 16 { v.push(x); } }
                match &name {
                    b"IN" | b"DF" => { if &name == b"IN" { st = Plot { pen: st.pen, ..Plot::new() }; } else { st.rel = false; st.sc = None; st.rescale(); } out.end(); }
                    b"SP" => { out.end(); st.pen = v.first().map_or(0, |p| p.clamp(0.0, 1_000_000.0) as u32); }
                    b"IP" => { left.ip = true; if v.len() >= 4 { st.p1 = (v[0], v[1]); st.p2 = (v[2], v[3]); } else { st.p1 = (0.0, 0.0); st.p2 = (10_000.0, 10_000.0); } st.rescale(); }
                    b"SC" => {
                        st.sc = if v.len() >= 4 { Some([v[0], v[1], v[2], v[3], v.get(4).copied().unwrap_or(0.0)]) } else { None };
                        if st.sc.is_some() && !left.ip { left.sc_no_ip = true; }
                        st.rescale();
                    }
                    b"RO" => if v.first().is_some_and(|a| a.rem_euclid(360.0) != 0.0) { left.turned = true; },
                    b"CI" => if let Some(&r) = v.first() {
                        // Drawn whether the pen is up or down; the pen goes back to the centre afterwards.
                        if st.pen != 0 && r != 0.0 {
                            let a0 = if r < 0.0 { std::f64::consts::PI } else { 0.0 };
                            let r = r.abs();
                            let mut pts = vec![(st.pos.0 + r * a0.cos(), st.pos.1 + r * a0.sin())];
                            pts.extend(arc(st.pos, r, r, a0, std::f64::consts::TAU, st.tol()));
                            pts.pop();
                            out.closed(pts.into_iter().map(|p| st.mm(p)).collect(), st.pen);
                        }
                    },
                    b"AA" | b"AR" => if v.len() >= 3 {
                        let c = if &name == b"AA" { (v[0], v[1]) } else { (st.pos.0 + v[0], st.pos.1 + v[1]) };
                        let r = (st.pos.0 - c.0).hypot(st.pos.1 - c.1);
                        let sweep = v[2].clamp(-360.0, 360.0).to_radians();
                        let a0 = (st.pos.1 - c.1).atan2(st.pos.0 - c.0);
                        let mut from = st.pos;
                        let pts = if r > 0.0 { arc(c, r, r, a0, sweep, st.tol()) } else { vec![] };
                        for p in pts {
                            if st.down && st.pen != 0 { out.line(st.mm(from), st.mm(p), st.pen); }
                            from = p;
                        }
                        if !(st.down && st.pen != 0) { out.end(); }
                        st.pos = from;
                    },
                    b"EA" | b"ER" | b"RA" | b"RR" => if v.len() >= 2 && st.pen != 0 {
                        let o = if name[1] == b'A' { (v[0], v[1]) } else { (st.pos.0 + v[0], st.pos.1 + v[1]) };
                        let p = st.pos;
                        out.closed([p, (o.0, p.1), o, (p.0, o.1)].into_iter().map(|q| st.mm(q)).collect(), st.pen);
                    },
                    // Drawing commands not read: counted, so the note can say what was left out.
                    b"PE" | b"EW" | b"WG" | b"AT" | b"RT" | b"BZ" | b"BR" | b"EP" | b"FP" | b"PM" | b"SM" | b"CP" => {
                        let n = String::from_utf8_lossy(&name).into_owned();
                        match left.other.iter_mut().find(|o| o.0 == n) { Some(o) => o.1 += 1, None => left.other.push((n, 1)) }
                    }
                    _ => {}
                }
            }
        }
    }
    let full = out.full;
    let far = out.far;
    if out.paths() == 0 {
        return Err(if commands == 0 { "That is not an HPGL plot file (no plotter commands were found in it).\n\nHow to fix it: in the program that made it, export the drawing as HPGL (.plt), SVG or DXF, then import that.".into() }
            else if left.labels > 0 { "That plot file has only text in it, no lines.\n\nHow to fix it: turn the text into outlines in the program that made it, then export the plot file again.".into() }
            else { "There are no lines in that plot file (nothing is drawn with the pen down).\n\nHow to fix it: export it again from the program that made it, or export it as SVG or DXF instead.".into() });
    }
    // Pen numbers become colours, so each pen gets its own layer.
    let found = out.finish(|pen| pen);
    let mut notes = vec![];
    if left.labels > 0 { notes.push(format!("{} text label(s) were left out, because they are letters for the plotter to write rather than lines.\n\nHow to fix it: in the program that made the file, turn the text into outlines (curves) before exporting; or type the text again in BurnWorks.", left.labels)); }
    if !left.other.is_empty() { notes.push(format!("Some drawing commands BurnWorks does not read were left out ({}).\n\nHow to fix it: export the drawing from the program that made it as SVG or DXF instead.", left.other.iter().map(|(n, k)| format!("{n} x{k}")).collect::<Vec<_>>().join(", "))); }
    if left.turned { notes.push("The file asks for the drawing to be turned, and it was brought in unturned.\n\nHow to fix it: rotate the shapes in BurnWorks.".into()); }
    if left.sc_no_ip { notes.push("The file scales its drawing to the plotter's paper, but does not say how big the paper is, so the size may be wrong.\n\nHow to fix it: check the size after importing and change it if needed; or export the drawing as SVG or DXF.".into()); }
    if full { notes.push(format!("That plot file is very big, so only its first {} points were brought in.\n\nHow to fix it: simplify the drawing in the program that made it (fewer points), or split it into smaller files.", MAX_PTS)); }
    if far > 0 { notes.push(format!("{far} point(s) were left out because they are impossibly far away (the file may be damaged).\n\nHow to fix it: export the file again from the program that made it.")); }
    Ok((found, notes))
}
