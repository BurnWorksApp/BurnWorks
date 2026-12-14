//! G-code to shapes (.gcode, .nc, .gc, .ngc, .tap): the lines a G-code file burns, brought in as shapes you can
//! edit. This does not send anything to the laser (Run G-code in the Laser panel does that, and is separate).
//! Written from the published G-code descriptions (RS-274 and the laser firmwares' notes on it).
//!
//! What burns: G1, G2 and G3 moves while the laser is on (M3 or M4, with power S above 0). G0 moves and moves with
//! the laser off break the lines. Millimetres and inches (G21, G20), absolute and relative moves (G90, G91), arcs
//! by centre (I, J) or by radius (R), and coordinates and motion that carry on from line to line are understood.
//! Each power level gets its own layer when there are only a few; a picture engraving with many levels comes in
//! on one layer.
//!
//! Nothing in the file is ever run: it is read as letters and numbers, and the number of points is capped so a
//! damaged or hostile file cannot hang BurnWorks or use up its memory.

use crate::files::Found;
use crate::hpgl::{arc, Strokes, MAX_PTS, TOL};
use burnworks_core::checker::Pt;

/// More power levels than this and the file is treated as a picture engraving: all its lines go on one layer.
const MAX_LEVELS: usize = 8;

/// How the file switches the laser on.
#[derive(Clone, Copy, PartialEq)]
enum On {
    /// M3 or M4 with S above 0 (the usual).
    Usual,
    /// The file never uses M3 or M4: S above 0 alone means on.
    PowerOnly,
    /// The file never gives a power: M3 or M4 alone means on.
    SwitchOnly,
}

/// What the file had that was not brought in, or was read in a way worth saying.
#[derive(Default)]
struct Left { other_plane: usize, far: usize }

/// The words on one line: letter and number, comments and checksums taken out.
fn words(line: &[u8], out: &mut Vec<(u8, f64)>) {
    out.clear();
    let mut i = 0;
    while i < line.len() {
        let c = line[i];
        match c {
            b';' | b'*' => break,
            b'(' => { while i < line.len() && line[i] != b')' { i += 1; } i += 1; continue; }
            _ if c.is_ascii_alphabetic() => {
                i += 1;
                while i < line.len() && line[i] == b' ' { i += 1; }
                let s = i;
                if i < line.len() && matches!(line[i], b'+' | b'-') { i += 1; }
                let d = i;
                while i < line.len() && (line[i].is_ascii_digit() || line[i] == b'.') { i += 1; }
                if i > d {
                    let v = std::str::from_utf8(&line[s..i]).ok().and_then(|t| t.parse::<f64>().ok()).unwrap_or(f64::NAN);
                    if out.len() < 64 { out.push((c.to_ascii_uppercase(), v)); }
                    // Messages for the screen (M117, M118) can hold anything: the rest of the line is not read.
                    if c.eq_ignore_ascii_case(&b'M') && (v == 117.0 || v == 118.0) { break; }
                }
            }
            _ => i += 1,
        }
    }
}

/// How the file switches the laser on, from a quick look at its words.
fn on_rule(data: &[u8]) -> On {
    // Switched on (M3, M4); any power given (S, even 0); a power above 0.
    let (mut m, mut s, mut lit) = (false, false, false);
    let mut w = vec![];
    for line in data.split(|b| *b == b'\n' || *b == b'\r') {
        words(line, &mut w);
        for &(l, v) in &w { if l == b'M' && (v == 3.0 || v == 4.0) { m = true; } else if l == b'S' { s = true; lit |= v > 0.0; } }
        if m && s { return On::Usual; }
    }
    if !m && lit { On::PowerOnly } else if m && !s { On::SwitchOnly } else { On::Usual }
}

/// The shapes a G-code file burns, in mm with y up, and notes on what was left out (each says how to fix it).
pub fn load(data: &[u8]) -> Result<(Vec<Found>, Vec<String>), String> {
    let rule = on_rule(data);
    let mut out = Strokes::new();
    let mut left = Left::default();
    // Machine state.
    let (mut pos, mut off): (Pt, Pt) = ((0.0, 0.0), (0.0, 0.0));
    let (mut unit, mut rel, mut ij_abs, mut xy) = (1.0, false, false, true);
    let (mut motion, mut laser, mut power) = (0u8, false, 0.0f64);
    let mut levels: Vec<f64> = vec![];
    let mut w: Vec<(u8, f64)> = vec![];
    let mut moves = 0usize;
    for line in data.split(|b| *b == b'\n' || *b == b'\r') {
        if out.full { break; }
        let line = line.trim_ascii();
        if line.is_empty() || line[0] == b'%' { continue; }
        words(line, &mut w);
        if w.is_empty() { continue; }
        let get = |l: u8| w.iter().rev().find(|x| x.0 == l).map(|x| x.1).filter(|v| v.is_finite());
        let (mut set92, mut no_move, mut end) = (false, false, false);
        for &(l, v) in &w {
            if !v.is_finite() { continue; }
            match l {
                b'G' => match (v * 10.0).round() as i64 {
                    0 => motion = 0, 10 => motion = 1, 20 => motion = 2, 30 => motion = 3,
                    170 => xy = true, 180 | 190 => xy = false,
                    200 => unit = 25.4, 210 => unit = 1.0,
                    900 => rel = false, 910 => rel = true,
                    901 => ij_abs = true, 911 => ij_abs = false,
                    920 => set92 = true,
                    // Home, return and dwell: their numbers are not a move to draw.
                    40 | 100 | 280 | 281 | 300 | 301 | 383 | 384 | 385 | 386 => no_move = true,
                    _ => {}
                },
                b'M' => match v as i64 { 3 | 4 => laser = true, 5 => laser = false, 2 | 30 => end = true, _ => {} },
                b'S' => power = v,
                _ => {}
            }
        }
        if end { break; }
        let (x, y) = (get(b'X'), get(b'Y'));
        if set92 {
            // G92: the laser is where it is, and that place is now called X, Y.
            if let Some(x) = x { off.0 = pos.0 - x * unit; }
            if let Some(y) = y { off.1 = pos.1 - y * unit; }
            if x.is_none() && y.is_none() { off = (0.0, 0.0); }
            continue;
        }
        if no_move { out.end(); continue; }
        let arcs = motion >= 2 && (get(b'I').is_some() || get(b'J').is_some() || get(b'R').is_some());
        if x.is_none() && y.is_none() && !arcs { continue; }
        let to = if rel { (pos.0 + x.unwrap_or(0.0) * unit, pos.1 + y.unwrap_or(0.0) * unit) } else { (x.map_or(pos.0, |x| x * unit + off.0), y.map_or(pos.1, |y| y * unit + off.1)) };
        moves += 1;
        let on = match rule { On::Usual => laser && power > 0.0, On::PowerOnly => power > 0.0, On::SwitchOnly => laser };
        if motion == 0 || !on { out.end(); pos = to; continue; }
        // Each power level is a key, kept in order of first use (the list stops growing past the limit).
        let key = match levels.iter().position(|l| *l == power) { Some(i) => i, None => { if levels.len() <= MAX_LEVELS { levels.push(power); } levels.len() - 1 } } as u32;
        if motion == 1 || !xy {
            if motion != 1 { left.other_plane += 1; }
            out.line(pos, to, key);
        } else if let Some(pts) = arc_to(pos, to, motion == 3, get(b'I'), get(b'J'), get(b'R'), unit, if ij_abs { Some(off) } else { None }) {
            let mut from = pos;
            for p in pts { out.line(from, p, key); from = p; }
        } else {
            out.line(pos, to, key);
        }
        pos = to;
        if !(pos.0.is_finite() && pos.1.is_finite()) { pos = (0.0, 0.0); left.far += 1; }
    }
    out.end();
    let (full, far) = (out.full, out.far + left.far);
    let many = levels.len() > MAX_LEVELS;
    if many { out.merge_keys(); }
    if out.paths() == 0 {
        return Err(if moves == 0 { "That file has no moves in it, so it is not G-code BurnWorks can read.\n\nHow to fix it: check that it is the right file. To bring in a drawing, export it from the program that made it as SVG or DXF.".into() }
            else { "Nothing in that G-code file burns: it has moves, but none with the laser on (M3 or M4 and a power S above 0).\n\nHow to fix it: check that it is a laser file and not just moves; or export the drawing from the program that made it as SVG or DXF.".into() });
    }
    let keys = out.keys();
    let mut found = out.finish(|k| k + 1);
    // Highest power first, so it lands on the first free layer.
    if !many { found.sort_by(|a, b| levels[(b.color - 1) as usize].total_cmp(&levels[(a.color - 1) as usize])); }
    let mut notes = vec![];
    let s = |v: f64| format!("S{}", (v * 1000.0).round() / 1000.0);
    if many { notes.push(format!("This file burns at {} or more power levels (like a picture engraving), so all its lines were put on one layer.\n\nHow to fix it: nothing to fix. Set the layer's speed and power before burning; the file's own were not copied.", MAX_LEVELS + 1)); }
    else if keys.len() > 1 { let mut l: Vec<f64> = keys.iter().map(|k| levels[*k as usize]).collect(); l.sort_by(|a, b| b.total_cmp(a)); notes.push(format!("This file burns at {} power levels ({}), so each is on its own layer, highest power first.\n\nHow to fix it: nothing to fix. Set each layer's speed and power before burning; the file's own were not copied.", l.len(), l.into_iter().map(s).collect::<Vec<_>>().join(", "))); }
    if rule == On::PowerOnly { notes.push("This file never switches the laser on with M3 or M4, so every move with a power (S) above 0 was taken as burning.\n\nHow to fix it: if lines are missing or extra, check the file is meant for a laser.".into()); }
    if rule == On::SwitchOnly { notes.push("This file never gives a power (S), so every move with the laser switched on (M3 or M4) was taken as burning.\n\nHow to fix it: if lines are missing or extra, check the file is meant for a laser.".into()); }
    if left.other_plane > 0 { notes.push(format!("{} arc(s) are drawn on a side plane (G18 or G19) and were brought in as straight lines.\n\nHow to fix it: a laser burns flat, so export the drawing again on the XY plane (G17).", left.other_plane)); }
    if full { notes.push(format!("That G-code file is very big, so only its first {MAX_PTS} points were brought in.\n\nHow to fix it: to burn the whole file as it is, use Run G-code in the Laser panel; to edit it, export the drawing from the program that made it as SVG or DXF.")); }
    if far > 0 { notes.push(format!("{far} move(s) were left out because they go impossibly far (the file may be damaged).\n\nHow to fix it: export the file again from the program that made it.")); }
    Ok((found, notes))
}

/// The points of a G2 (clockwise) or G3 (anticlockwise) arc from `a` to `b`, start not included. The centre is by
/// I and J (from the start, or where the file says with G90.1, given as `abs` offset), or by radius R. None: no arc
/// can be made from the numbers (it is drawn as a straight line instead).
#[allow(clippy::too_many_arguments)]
fn arc_to(a: Pt, b: Pt, ccw: bool, i: Option<f64>, j: Option<f64>, r: Option<f64>, unit: f64, abs: Option<Pt>) -> Option<Vec<Pt>> {
    let tau = std::f64::consts::TAU;
    let c = if i.is_some() || j.is_some() {
        let (i, j) = (i.unwrap_or(0.0) * unit, j.unwrap_or(0.0) * unit);
        match abs { Some(o) => (i + o.0, j + o.1), None => (a.0 + i, a.1 + j) }
    } else {
        let r = r? * unit;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let d = dx.hypot(dy);
        if d < 1e-9 || r.abs() < 1e-9 { return None; }
        let h = (r * r - d * d / 4.0).max(0.0).sqrt();
        // The centre is to the left of the way from start to end for a short anticlockwise arc; a negative R is
        // the long way round, so the other side.
        let side = if ccw == (r > 0.0) { 1.0 } else { -1.0 };
        ((a.0 + b.0) / 2.0 - dy / d * h * side, (a.1 + b.1) / 2.0 + dx / d * h * side)
    };
    let (r0, r1) = ((a.0 - c.0).hypot(a.1 - c.1), (b.0 - c.0).hypot(b.1 - c.1));
    if !(r0 > 1e-9 && r0.is_finite() && r1.is_finite()) { return None; }
    let (a0, a1) = ((a.1 - c.1).atan2(a.0 - c.0), (b.1 - c.1).atan2(b.0 - c.0));
    let mut sweep = if ccw { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    // The same start and end: a whole circle.
    if sweep.abs() < 1e-9 { sweep = if ccw { tau } else { -tau }; }
    let mut v = arc(c, r0, r1, a0, sweep, TOL);
    if let Some(l) = v.last_mut() { *l = b; }
    Some(v)
}
