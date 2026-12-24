use crate::geom::*;
use crate::model::*;
use burnworks_core::checker::{self, CheckedJob, Item, Limits, Problem, Pt, Seg};

pub const TOL: f64 = 0.05;

#[derive(Clone, Debug, PartialEq)]
pub enum MakeError {
    NothingToDo,
    BadSetting(String),
    OffTheBed { left: f64, bottom: f64, right: f64, top: f64 },
    /// The independent checker refused the job.
    Refused(Vec<Problem>),
}

#[derive(Clone, Copy)]
enum Move { Travel(Pt), Burn(Pt, f64), Off(Pt) }
impl Move { fn end(self) -> Pt { match self { Move::Travel(p) | Move::Burn(p, _) | Move::Off(p) => p } } }
/// Angled pictures: the stretch of the turned-grid row at height `y` that lies on the bed (shrunk 1 micron).
fn bed_span(lim: &Limits, angle: f64, y: f64) -> Option<(f64, f64)> {
    let c = [(lim.min_x, lim.min_y), (lim.max_x, lim.min_y), (lim.max_x, lim.max_y), (lim.min_x, lim.max_y)].map(|p| rot(p, -angle));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for k in 0..4 {
        let (a, b) = (c[k], c[(k + 1) % 4]);
        if (a.1 - y) * (b.1 - y) <= 0.0 && (a.1 - b.1).abs() > 1e-12 { let x = a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1); lo = lo.min(x); hi = hi.max(x); }
    }
    (hi - lo > 0.002).then_some((lo + 0.001, hi - 0.001))
}
fn with_end(m: Move, p: Pt) -> Move { match m { Move::Travel(_) => Move::Travel(p), Move::Burn(_, f) => Move::Burn(p, f), Move::Off(_) => Move::Off(p) } }

fn bounds(shapes: &[&Shape]) -> Option<[f64; 4]> {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    let mut add = |p: Pt| { b[0] = b[0].min(p.0); b[1] = b[1].min(p.1); b[2] = b[2].max(p.0); b[3] = b[3].max(p.1); };
    for s in shapes {
        match &s.body {
            Body::Paths(v) => v.iter().flat_map(|p| &p.pts).for_each(|&p| add(p)),
            Body::Image(r) => { add((r.x, r.y)); add((r.x + r.w_mm, r.y + r.h_mm)); }
        }
    }
    (b[0] <= b[2]).then_some(b)
}

fn validate(i: usize, l: &Layer, m: &Machine) -> Result<(), MakeError> {
    let bad = |w: &str| Err(MakeError::BadSetting(format!("layer {}: {w}", i + 1)));
    if !(l.speed.is_finite() && l.speed > 0.0 && l.speed <= m.max_speed) { return bad("speed is zero or faster than the machine allows"); }
    if l.power.percent() <= 0.0 { return bad("power is zero"); }
    if l.passes == 0 || l.passes > 1000 { return bad("passes must be 1 to 1000"); }
    if l.mode != Mode::Line && !(l.interval.is_finite() && l.interval >= 0.01) { return bad("line interval must be 0.01 mm or more"); }
    if l.min_power.percent() > l.power.percent() { return bad("minimum power is above maximum power"); }
    if ![l.z_offset, l.z_step, l.angle, l.angle_step, l.kerf, l.overscan, l.overcut, l.lead_in, l.lead_out].iter().all(|v| v.is_finite()) || l.overscan < 0.0 { return bad("a setting is not a valid number"); }
    if ![l.overcut, l.lead_in, l.lead_out].iter().all(|v| (0.0..=100.0).contains(v)) { return bad("overcut, lead-in and lead-out must be 0 to 100 mm"); }
    if !(l.lead_angle.is_finite() && (-90.0..=90.0).contains(&l.lead_angle)) { return bad("lead angle must be -90 to 90 degrees"); }
    if !(l.tab_power.is_finite() && (0.0..=100.0).contains(&l.tab_power)) { return bad("tab cut power must be 0 to 100%"); }
    if !(l.scan_offset.is_finite() && l.scan_offset.abs() <= 2.0) { return bad("scanning offset must be -2 to 2 mm"); }
    if !(l.dot_width.is_finite() && (0.0..=0.5).contains(&l.dot_width)) { return bad("dot width must be 0 to 0.5 mm"); }
    if !(l.scan_angle.is_finite() && l.scan_angle.abs() <= 90.0) { return bad("picture scan angle must be -90 to 90 degrees"); }
    if !(l.ramp.is_finite() && (0.0..=20.0).contains(&l.ramp) && l.ramp_min.is_finite() && (0.0..=100.0).contains(&l.ramp_min)) { return bad("ramp length must be 0 to 20 mm and ramp start power 0 to 100%"); }
    if !m.has_z && (l.z_offset != 0.0 || l.z_step != 0.0) { return bad("Z is used but this machine has no Z axis"); }
    if l.mode == Mode::Image && !l.pic.valid() { return bad("a picture setting is out of range"); }
    match l.gaps {
        Gaps::Perforate { cut, skip } if !(cut > 0.0 && skip > 0.0) => bad("perforation lengths must be above zero"),
        Gaps::Tabs { size, .. } if !(size > 0.0) => bad("tab size must be above zero"),
        Gaps::TabsEvery { spacing, size } if !(size > 0.0 && spacing >= 2.0 * size && spacing <= 10_000.0) => bad("tab spacing must be at least twice the tab size"),
        _ => Ok(()),
    }
}

pub fn make(shapes: &[Shape], layers: &[Layer], m: &Machine, o: &Options) -> Result<CheckedJob, MakeError> {
    let (g, items, lim) = build(shapes, layers, m, o)?;
    checker::approve(g, &items, &lim).map_err(MakeError::Refused)
}

/// Skip & Rework pieces: the same job, made piece by piece in each pass (every pass of a layer still burns all the
/// pieces before the next pass starts), with where each piece's chunks are. Checked like any job.
pub fn make_pieces(shapes: &[Shape], layers: &[Layer], m: &Machine, o: &Options) -> Result<(CheckedJob, crate::pieces::PieceMap), MakeError> {
    let (g, items, lim, map) = build_with(shapes, layers, m, o, true)?;
    Ok((checker::approve(g, &items, &lim).map_err(MakeError::Refused)?, map.unwrap_or_default()))
}

/// Rework: one more pass of these pieces (numbers from make_pieces on the same design and options), in the same
/// place. Their cuts (Line layers) if they have any, otherwise everything in them except 3D slices; each layer once,
/// at its last pass's settings. A new job, checked like any other.
pub fn make_rework(shapes: &[Shape], layers: &[Layer], m: &Machine, o: &Options, pick: &[usize]) -> Result<CheckedJob, MakeError> {
    let on: Vec<&Shape> = shapes.iter().filter(|s| layers.get(s.layer).is_some_and(|l| l.output)).collect();
    let b = bounds(&on).ok_or(MakeError::NothingToDo)?;
    let (_, parts) = crate::pieces::find(&on);
    let chosen: Vec<Shape> = parts.into_iter().flatten().filter(|(n, _)| pick.contains(n)).map(|(_, s)| s).collect();
    let cuts = chosen.iter().any(|s| layers[s.layer].mode == Mode::Line);
    let keep = |l: &Layer| if cuts { l.mode == Mode::Line } else { !(l.mode == Mode::Image && l.pic.dither == Dither::Sliced) };
    let chosen: Vec<Shape> = chosen.into_iter().filter(|s| keep(&layers[s.layer])).collect();
    if chosen.is_empty() { return Err(MakeError::NothingToDo); }
    let once: Vec<Layer> = layers.iter().map(|l| {
        let last = l.passes.saturating_sub(1) as f64;
        Layer { passes: 1, z_offset: l.z_offset + l.z_step * last, angle: l.angle + l.angle_step * last, ..l.clone() }
    }).collect();
    // The same place as the whole job: its origin is worked out from the whole design, not from these pieces.
    make(&chosen, &once, m, &Options { origin_box: o.origin_box.or(Some(b)), ..*o })
}

pub(crate) fn build(shapes: &[Shape], layers: &[Layer], m: &Machine, o: &Options) -> Result<(String, Vec<Item>, Limits), MakeError> {
    build_with(shapes, layers, m, o, false).map(|(g, i, l, _)| (g, i, l))
}

#[allow(clippy::type_complexity)]
pub(crate) fn build_with(shapes: &[Shape], layers: &[Layer], m: &Machine, o: &Options, in_pieces: bool) -> Result<(String, Vec<Item>, Limits, Option<crate::pieces::PieceMap>), MakeError> {
    let on: Vec<&Shape> = shapes.iter().filter(|s| layers.get(s.layer).is_some_and(|l| l.output)).collect();
    let b = bounds(&on).ok_or(MakeError::NothingToDo)?;
    let all_ok = on.iter().all(|s| match &s.body {
        Body::Paths(v) => v.iter().flat_map(|p| &p.pts).all(|p| p.0.is_finite() && p.1.is_finite()),
        Body::Image(r) => [r.x, r.y, r.w_mm, r.h_mm].iter().all(|v| v.is_finite()) && r.w_mm > 0.0 && r.h_mm > 0.0 && r.w > 0 && r.h > 0 && r.val.len() == r.w * r.h,
    });
    if !all_ok { return Err(MakeError::BadSetting("a shape has an invalid position or size".into())); }
    for (i, l) in layers.iter().enumerate() { if on.iter().any(|s| s.layer == i) { validate(i, l, m)?; } }
    for s in &on {
        let pic = matches!(s.body, Body::Image(_));
        if pic != (layers[s.layer].mode == Mode::Image) { return Err(MakeError::BadSetting(format!("layer {} has {}", s.layer + 1, if pic { "a picture on it, so set it to Picture" } else { "shapes on it, but is set to Picture" }))); }
        if matches!(&s.body, Body::Paths(v) if v.is_empty()) { return Err(MakeError::BadSetting(format!("a shape on layer {} is empty or too large to burn at this line spacing", s.layer + 1))); }
    }
    let scale = o.rotary.scale();
    if !(scale.is_finite() && scale > 0.0) || !['Y', 'A'].contains(&o.rotary.axis()) { return Err(MakeError::BadSetting("rotary settings".into())); }
    if ![0, 7, 8].contains(&m.air_code) || !o.material.is_finite() { return Err(MakeError::BadSetting("machine settings".into())); }
    let ob = o.origin_box.filter(|q| q.iter().all(|v| v.is_finite()) && q[0] <= q[2] && q[1] <= q[3]).unwrap_or(b);
    let (dx, dy) = match o.start {
        StartFrom::Absolute => (0.0, 0.0),
        StartFrom::CurrentPosition(p) | StartFrom::UserOrigin(p) => (p.0 - (ob[0] + (ob[2] - ob[0]) * o.anchor.0), p.1 - (ob[1] + (ob[3] - ob[1]) * o.anchor.1)),
    };
    let (y_lo, y_hi) = if o.rotary != Rotary::Off { (-1e5, 1e5) } else { (0.0, m.height) };
    // Lead-ins and lead-outs may reach past the shapes; the job must still fit, so allow for them here.
    let lead = layers.iter().enumerate().filter(|(i, l)| l.mode == Mode::Line && has_extras(l) && on.iter().any(|s| s.layer == *i)).map(|(_, l)| l.lead_in.max(l.lead_out)).fold(0.0, f64::max);
    let (l, bt, r, t) = (b[0] + dx - lead, b[1] + dy - lead, b[2] + dx + lead, b[3] + dy + lead);
    if !(l >= -1e-6 && r <= m.width + 1e-6 && bt >= y_lo - 1e-6 && t <= y_hi + 1e-6) { return Err(MakeError::OffTheBed { left: l, bottom: bt, right: r, top: t }); }
    // Rotary: the laser's F is spent along the turning axis in its own units, so a layer's speed along the material
    // needs F up to speed x scale. That must not be above the laser's top speed (the laser would go slower than asked,
    // and burn hotter).
    for (i, l) in layers.iter().enumerate().filter(|(i, _)| on.iter().any(|s| s.layer == *i)) {
        if l.speed * scale.max(1.0) > m.max_speed + 1e-9 { return Err(MakeError::BadSetting(format!("layer {}: {:.0} mm/min is too fast with this rotary: the turning axis would have to move at {:.0} mm/min, above this laser's top speed of {:.0} mm/min. Set the layer to {:.0} mm/min or less", i + 1, l.speed, l.speed * scale, m.max_speed, (m.max_speed / scale).floor()))); }
    }
    let min_speed = layers.iter().enumerate().filter(|(i, _)| on.iter().any(|s| s.layer == *i)).map(|(_, l)| l.speed).fold(f64::MAX, f64::min);
    let lim = Limits { min_x: 0.0, min_y: y_lo, max_x: m.width, max_y: y_hi, min_z: m.min_z, max_z: m.max_z, max_s: m.max_s, tolerance: TOL, y_scale: scale, y_axis: o.rotary.axis(), min_speed };

    let mut order: Vec<usize> = (0..layers.len()).filter(|&i| on.iter().any(|s| s.layer == i)).collect();
    order.sort_by_key(|&i| (layers[i].priority, i));
    let mut items: Vec<Item> = Vec::new();
    // mm, absolute, ordinary feed rates (G94: a G93 typed in the console earlier would change what F means), the
    // standard zero point, laser and air off.
    let mut g = String::from("G21\nG90\nG94\nG54\nM5 S0\nM9\n");
    let mut at: Pt = (0.0, 0.0);
    let mut air = false;
    let mut z_now: Option<f64> = None;
    // Skip & Rework pieces: each layer's shapes split by piece (in design millimetres, moved like the rest below).
    let mut map = crate::pieces::PieceMap::default();
    let parts: Vec<(usize, Shape)> = if in_pieces { let (p, parts) = crate::pieces::find(&on); map.pieces = p; parts.into_iter().flatten().collect() } else { vec![] };
    let lines_in = |g: &str| g.bytes().filter(|&b| b == b'\n').count();
    for i in order {
        let lay = &layers[i];
        let mine: Vec<Shape> = on.iter().filter(|s| s.layer == i).map(|s| turned(moved(s, dx, dy), lay).map(|s| dots(s, lay))).collect::<Result<_, _>>()?;
        let s_max = m.max_s.s_for(lay.power);
        let s_min = m.max_s.s_for(lay.min_power);
        describe(&mine, lay, s_min, s_max, &mut items);
        // This layer's shapes, piece by piece.
        let mut by_piece: Vec<(usize, Vec<Shape>)> = vec![];
        for (n, s) in parts.iter().filter(|(_, s)| s.layer == i) {
            let s = turned(moved(s, dx, dy), lay).map(|s| dots(s, lay))?;
            match by_piece.iter_mut().find(|b| b.0 == *n) { Some(b) => b.1.push(s), None => by_piece.push((*n, vec![s])) }
        }
        for pass in 0..passes_of(lay) {
            if in_pieces {
                // Each piece's moves as one chunk, nearest piece next. A chunk starts with a travel move (laser off) and
                // its own speed, so it does not depend on the chunk before it: a skipped chunk leaves nothing wrong.
                let mut todo: Vec<&(usize, Vec<Shape>)> = by_piece.iter().collect();
                let mut chunks: Vec<(usize, Vec<Move>)> = vec![];
                while !todo.is_empty() {
                    let near = |b: &(usize, Vec<Shape>)| { let bb = bounds(&b.1.iter().collect::<Vec<_>>()).unwrap_or([0.0; 4]); box_dist(&bb, at) };
                    let k = (0..todo.len()).min_by(|&a, &b| near(todo[a]).total_cmp(&near(todo[b]))).unwrap_or(0);
                    let (n, sh) = todo.swap_remove(k);
                    let from = at;
                    let mut mv = moves(sh, lay, pass, o, &lim, &mut at);
                    if mv.is_empty() { continue; }
                    if !matches!(mv[0], Move::Travel(_)) { mv.insert(0, Move::Travel(from)); }
                    chunks.push((*n, mv));
                }
                if chunks.is_empty() { continue; }
                map.passes.push(crate::pieces::PassStart { line: lines_in(&g), layer: i, pass });
                if m.has_z {
                    let z = o.material + lay.z_offset + lay.z_step * pass as f64;
                    if z_now != Some(z) { g += &format!("G0 Z{}\n", num(z)); z_now = Some(z); }
                }
                if m.air_code != 0 && lay.air != air { if lay.air { g += &format!("M{}\n", m.air_code); } else { g += "M9\n"; } air = lay.air; }
                g += if lay.constant_power { "M3 S0\n" } else { "M4 S0\n" };
                let mut nl = lines_in(&g);
                for (n, mv) in chunks {
                    let (first, len) = (nl, g.len());
                    g += &format!("F{}\n", num(lay.speed));
                    emit(&mut g, &mv, lay, s_min, s_max, scale, &lim);
                    nl += lines_in(&g[len..]);
                    map.chunks.push(crate::pieces::Chunk { piece: n, layer: i, pass, first, end: nl });
                }
                g += "M5 S0\n";
                continue;
            }
            let mv = moves(&mine, lay, pass, o, &lim, &mut at);
            if mv.is_empty() { continue; }
            if m.has_z {
                let z = o.material + lay.z_offset + lay.z_step * pass as f64;
                if z_now != Some(z) { g += &format!("G0 Z{}\n", num(z)); z_now = Some(z); }
            }
            // Air code 0: the air pump is switched by hand (like the Phecda's), so no air command is ever sent.
            if m.air_code != 0 && lay.air != air { if lay.air { g += &format!("M{}\n", m.air_code); } else { g += "M9\n"; } air = lay.air; }
            g += if lay.constant_power { "M3 S0\n" } else { "M4 S0\n" };
            g += &format!("F{}\n", num(lay.speed));
            emit(&mut g, &mv, lay, s_min, s_max, scale, &lim);
            g += "M5 S0\n";
        }
    }
    g += "M5 S0\nM9\n";
    Ok((g, items, lim, in_pieces.then_some(map)))
}

/// The moves as G-code lines, after an F line with the layer's speed.
fn emit(g: &mut String, mv: &[Move], lay: &Layer, s_min: f64, s_max: f64, scale: f64, lim: &Limits) {
    // Rotary: each feed move gets its own F, so the material moves at the layer's speed whatever the mix of
    // X and turning (worked out from the numbers as written, rounded up: never slower).
    let mut f_now = lay.speed;
    let mut last: Option<(f64, f64)> = None;
    for &k in mv {
        let (word, s) = match k { Move::Travel(_) => ("G0", 0.0), Move::Off(_) => ("G1", 0.0), Move::Burn(_, f) => ("G1", (s_min + (s_max - s_min) * f).clamp(0.0, s_max)) };
        let p = k.end();
        let (xs, ys) = (num(p.0), num(p.1 * scale));
        let here = (xs.parse::<f64>().unwrap_or(p.0), ys.parse::<f64>().unwrap_or(p.1 * scale));
        let mut feed = String::new();
        if scale != 1.0 && word == "G1" {
            if let Some(a) = last {
                let axis = (here.0 - a.0).hypot(here.1 - a.1);
                let surf = (here.0 - a.0).hypot((here.1 - a.1) / scale);
                if surf > 1e-9 {
                    let f = ((lay.speed * axis / surf) * 10_000.0).ceil() / 10_000.0;
                    if f != f_now { feed = format!(" F{}", num(f)); f_now = f; }
                }
            }
        }
        last = Some(here);
        *g += &format!("{word} X{xs} {}{ys} S{}{feed}\n", lim.y_axis, num_down(s));
    }
}

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
/// Power numbers are only ever rounded down.
fn num_down(v: f64) -> String { num((v * 1000.0).floor() / 1000.0) }

fn moved(s: &Shape, dx: f64, dy: f64) -> Shape {
    let mut s = s.clone();
    match &mut s.body {
        Body::Paths(v) => v.iter_mut().flat_map(|p| &mut p.pts).for_each(|p| { p.0 += dx; p.1 += dy; }),
        Body::Image(r) => { r.x += dx; r.y += dy; }
    }
    s
}
/// Turns a point about the bed's 0,0 by `deg` degrees (anticlockwise).
fn rot(p: Pt, deg: f64) -> Pt { let (s, c) = deg.to_radians().sin_cos(); (p.0 * c - p.1 * s, p.0 * s + p.1 * c) }
/// Picture scan angle: the picture is resampled onto a grid turned by the angle (the bed turned back by it), with
/// the same pixel size, so its rows run at that angle once turned back onto the bed. Done before dithering, so the
/// dots line up with the rows. Pixels outside the picture are 0 (never burned).
fn turned(mut s: Shape, l: &Layer) -> Result<Shape, MakeError> {
    if l.mode != Mode::Image || l.scan_angle == 0.0 { return Ok(s); }
    if let Body::Image(r) = &mut s.body {
        let (pw, ph) = (r.w_mm / r.w as f64, r.h_mm / r.h as f64);
        let c = [(r.x, r.y), (r.x + r.w_mm, r.y), (r.x, r.y + r.h_mm), (r.x + r.w_mm, r.y + r.h_mm)].map(|p| rot(p, -l.scan_angle));
        let (x0, y0) = (c.iter().map(|p| p.0).fold(f64::MAX, f64::min), c.iter().map(|p| p.1).fold(f64::MAX, f64::min));
        let (x1, y1) = (c.iter().map(|p| p.0).fold(f64::MIN, f64::max), c.iter().map(|p| p.1).fold(f64::MIN, f64::max));
        let (w, h) = (((x1 - x0) / pw).ceil().max(1.0), ((y1 - y0) / ph).ceil().max(1.0));
        if w * h > 60_000_000.0 { return Err(MakeError::BadSetting("the picture is too large to burn at this scan angle; use a larger interval or a smaller picture".into())); }
        let (w, h) = (w as usize, h as usize);
        let mut val = vec![0u8; w * h];
        for j in 0..h { for i in 0..w {
            let p = rot((x0 + (i as f64 + 0.5) * pw, y0 + (j as f64 + 0.5) * ph), l.scan_angle);
            let (ci, cj) = (((p.0 - r.x) / pw).floor(), ((p.1 - r.y) / ph).floor());
            if ci >= 0.0 && cj >= 0.0 && (ci as usize) < r.w && (cj as usize) < r.h { val[j * w + i] = r.val[cj as usize * r.w + ci as usize]; }
        } }
        *r = Raster { x: x0, y: y0, w_mm: w as f64 * pw, h_mm: h as f64 * ph, w, h, val };
    }
    Ok(s)
}
/// Pictures: darkness becomes the layer's dots or power levels (3D slice is cut per pass instead).
fn dots(mut s: Shape, l: &Layer) -> Shape {
    if let Body::Image(r) = &mut s.body { if l.pic.dither != Dither::Sliced { r.val = crate::picture::render(&r.val, r.w, r.h, r.w_mm / r.w as f64, r.h_mm / r.h as f64, &l.pic); } }
    s
}
/// How many passes a layer burns: its Passes, and for a 3D slice its cleaning passes after them.
pub fn passes_of(l: &Layer) -> u32 { l.passes + if l.mode == Mode::Image && l.pic.dither == Dither::Sliced { l.pic.clean_passes } else { 0 } }
/// What one pass burns of a picture. A 3D slice: the slices first, then the cleaning passes.
fn pass_val<'a>(r: &'a Raster, l: &Layer, pass: u32) -> std::borrow::Cow<'a, [u8]> {
    if l.pic.dither != Dither::Sliced { return (&r.val[..]).into(); }
    if pass < l.passes { crate::picture::slice(&r.val, pass, l.passes).into() } else { crate::picture::clean(&r.val, l.pic.clean_power).into() }
}
/// The box round some points, and whether a point lies in it (a point outside the box is never inside the shape).
fn box_of(r: &[Pt]) -> [f64; 4] { r.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]) }
fn in_box(b: &[f64; 4], p: Pt) -> bool { p.0 >= b[0] && p.0 <= b[2] && p.1 >= b[1] && p.1 <= b[3] }
/// No point in the box is nearer to `p` than this.
fn box_dist(b: &[f64; 4], p: Pt) -> f64 { (b[0] - p.0).max(p.0 - b[2]).max(0.0).hypot((b[1] - p.1).max(p.1 - b[3]).max(0.0)) }
fn rings(s: &Shape) -> Vec<Vec<Pt>> { match &s.body { Body::Paths(v) => v.iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts.clone()).collect(), _ => vec![] } }

/// Fill batches: which shapes are scanned together.
fn batches(shapes: &[Shape], g: Grouping) -> Vec<Vec<Vec<Pt>>> {
    let mut out: Vec<(Option<u32>, Vec<Vec<Pt>>)> = Vec::new();
    for s in shapes {
        let r = rings(s);
        if r.is_empty() { continue; }
        match g {
            Grouping::AllAtOnce => { if out.is_empty() { out.push((None, vec![])); } out[0].1.extend(r); }
            Grouping::Groups if s.group.is_some() => match out.iter_mut().find(|o| o.0 == s.group) { Some(o) => o.1.extend(r), None => out.push((s.group, r)) },
            _ => out.push((None, r)),
        }
    }
    out.into_iter().map(|o| o.1).collect()
}

/// Fill batches for a layer. Flood Fill splits every batch into its separate areas (an outline with the holes
/// directly inside it), so empty space between them is never scanned across.
fn fill_batches(shapes: &[Shape], l: &Layer) -> Vec<Vec<Vec<Pt>>> {
    let b = batches(shapes, l.grouping);
    if !(l.flood_fill && l.mode == Mode::Fill) { return b; }
    let mut out = vec![];
    for rings in b {
        // Depth: how many other rings each ring lies inside. Even depth: an area's outline; odd: a hole in the
        // smallest even-depth ring around it.
        let boxes: Vec<[f64; 4]> = rings.iter().map(|r| box_of(r)).collect();
        let depth: Vec<usize> = rings.iter().enumerate().map(|(i, r)| rings.iter().enumerate().filter(|(j, o)| *j != i && in_box(&boxes[*j], r[0]) && inside(o, r[0])).count()).collect();
        let area = |r: &Vec<Pt>| (0..r.len()).map(|k| { let (p, q) = (r[k], r[(k + 1) % r.len()]); p.0 * q.1 - q.0 * p.1 }).sum::<f64>().abs() / 2.0;
        let mut regions: Vec<(usize, Vec<Vec<Pt>>)> = rings.iter().enumerate().filter(|(i, _)| depth[*i] % 2 == 0).map(|(i, r)| (i, vec![r.clone()])).collect();
        for (i, r) in rings.iter().enumerate().filter(|(i, _)| depth[*i] % 2 == 1) {
            let home = regions.iter_mut().filter(|(o, _)| depth[*o] + 1 == depth[i] && in_box(&boxes[*o], r[0]) && inside(&rings[*o], r[0])).min_by(|a, b| area(&rings[a.0]).total_cmp(&area(&rings[b.0])));
            if let Some(h) = home { h.1.push(r.clone()); }
        }
        out.extend(regions.into_iter().map(|r| r.1));
    }
    out
}
/// Orders areas so each is the nearest to where the last one ended (by its nearest corner).
fn nearest_first(mut v: Vec<Vec<Vec<Pt>>>, mut at: Pt) -> Vec<Vec<Vec<Pt>>> {
    let mut out = Vec::with_capacity(v.len());
    while !v.is_empty() {
        let dist = |r: &Vec<Vec<Pt>>| r.iter().flatten().map(|p| d(*p, at)).fold(f64::MAX, f64::min);
        let k = (0..v.len()).min_by(|a, b| dist(&v[*a]).total_cmp(&dist(&v[*b]))).unwrap();
        let r = v.swap_remove(k);
        at = r[0][0];
        out.push(r);
    }
    out
}

/// Ramped edges (stamps): each fill line is cut into short pieces whose power rises from `ramp_min` percent at the
/// outline to full power `ramp` mm inside it, so the edges come out sloped. Only ever less power than the layer's.
fn ramped(rows: Vec<Vec<(Pt, Pt, f64)>>, rings: &[Vec<Pt>], l: &Layer) -> Vec<Vec<(Pt, Pt, f64)>> {
    let edges: Vec<(Pt, Pt)> = rings.iter().flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()]))).collect();
    let near = |p: Pt| edges.iter().map(|&(a, b)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        d(p, (a.0 + t * dx, a.1 + t * dy))
    }).fold(f64::MAX, f64::min);
    let lo = (l.ramp_min / 100.0).clamp(0.0, 1.0);
    let step = (l.ramp / 8.0).clamp(0.05, 0.5);
    rows.into_iter().map(|row| row.into_iter().flat_map(|(p, q, _)| {
        let n = ((d(p, q) / step).ceil() as usize).max(1);
        (0..n).map(|i| {
            let (a, b) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
            let (s, e) = ((p.0 + (q.0 - p.0) * a, p.1 + (q.1 - p.1) * a), (p.0 + (q.0 - p.0) * b, p.1 + (q.1 - p.1) * b));
            let m = ((s.0 + e.0) / 2.0, (s.1 + e.1) / 2.0);
            (s, e, lo + (1.0 - lo) * (near(m) / l.ramp).min(1.0))
        }).collect::<Vec<_>>()
    }).collect()).collect()
}

fn scan_angles(l: &Layer) -> Vec<f64> {
    if l.mode != Mode::Fill { return vec![]; }
    (0..l.passes).flat_map(|p| { let a = l.angle + l.angle_step * p as f64; if l.cross_hatch { vec![a, a + 90.0] } else { vec![a] } }).collect()
}

/// Says what the design allows, straight from the shapes, for the checker.
fn describe(shapes: &[Shape], l: &Layer, s_min: f64, s_max: f64, items: &mut Vec<Item>) {
    match l.mode {
        Mode::Line => for s in shapes {
            if let Body::Paths(v) = &s.body {
                let mut segs = Vec::new();
                for p in v {
                    let n = p.pts.len();
                    for i in 0..if p.closed { n } else { n.saturating_sub(1) } { let (a, b) = (p.pts[i], p.pts[(i + 1) % n]); segs.push(Seg { x0: a.0, y0: a.1, x1: b.0, y1: b.1 }); }
                }
                // Lead-ins, overcuts and lead-outs are part of the design you asked for: they are told to the checker
                // as more of this shape's lines (so its length budget includes them), worked out from the shapes the
                // same way the cut is.
                if has_extras(l) {
                    for p in line_paths(s, l) {
                        for e in extras(&p, l).into_iter().filter(|e| e.len() > 1) { segs.extend(e.windows(2).map(|w| Seg { x0: w[0].0, y0: w[0].1, x1: w[1].0, y1: w[1].1 })); }
                    }
                }
                items.push(Item::Lines { segs, s_max, slack: l.kerf.abs(), full: l.gaps == Gaps::None && l.kerf == 0.0, passes: l.passes });
            }
        },
        Mode::Fill | Mode::OffsetFill => for r in fill_batches(shapes, l) { items.push(Item::Area { rings: r, s_max, interval: l.interval, angles: scan_angles(l), passes: l.passes }); },
        Mode::Image => for s in shapes {
            let Body::Image(r) = &s.body else { continue };
            let item = |val: Vec<u8>, passes: u32| Item::Image { x0: r.x, y0: r.y, px_w: r.w_mm / r.w as f64, px_h: r.h_mm / r.h as f64, w: r.w, h: r.h, val, s_min, s_max, passes, back_shift: if l.bidirectional { l.scan_offset } else { 0.0 }, angle: l.scan_angle };
            // A 3D slice is one design item per pass, each allowed once.
            if l.pic.dither == Dither::Sliced { for k in 0..passes_of(l) { items.push(item(pass_val(r, l, k).into_owned(), 1)); } } else { items.push(item(r.val.clone(), l.passes)); }
        },
    }
}

fn moves(shapes: &[Shape], l: &Layer, pass: u32, o: &Options, lim: &Limits, at: &mut Pt) -> Vec<Move> {
    let mut out = Vec::new();
    match l.mode {
        Mode::Line => lines(shapes, l, o, at, &mut out),
        Mode::Fill => {
            let a = l.angle + l.angle_step * pass as f64;
            let mut todo = fill_batches(shapes, l);
            // Flood Fill: the separate areas one at a time, always the nearest next.
            if l.flood_fill { todo = nearest_first(todo, *at); }
            for r in todo {
                for ang in if l.cross_hatch { vec![a, a + 90.0] } else { vec![a] } {
                    let rows: Vec<Vec<(Pt, Pt, f64)>> = hatch(&r, l.interval, ang).into_iter().map(|v| v.into_iter().map(|(p, q)| (p, q, 1.0)).collect()).collect();
                    let rows = if l.ramp > 0.0 { ramped(rows, &r, l) } else { rows };
                    scan(rows, l, &|u| l.run_up(o.accel, u), lim, at, &mut out, 0.0);
                }
            }
        }
        Mode::OffsetFill => for r in batches(shapes, l.grouping) {
            let mut inset = l.interval / 2.0;
            for _ in 0..100_000 {
                let ring = offset(&r, -inset);
                if ring.is_empty() { break; }
                for mut p in ring { p.push(p[0]); follow(&p, at, &mut out); }
                inset += l.interval;
            }
        },
        Mode::Image => for s in shapes {
            let Body::Image(r) = &s.body else { continue };
            let (pw, ph) = (r.w_mm / r.w as f64, r.h_mm / r.h as f64);
            let val = pass_val(r, l, pass);
            let mut rows = Vec::new();
            for y in 0..r.h {
                let row = &val[y * r.w..(y + 1) * r.w];
                let yy = r.y + (y as f64 + 0.5) * ph;
                let mut spans = Vec::new();
                let mut x = 0;
                while x < r.w {
                    let (v, st) = (row[x], x);
                    while x < r.w && row[x] == v { x += 1; }
                    // Dot width correction: half a dot shorter at each end (never more than 90% of a pixel in all).
                    let trim = l.dot_width.min(0.9 * pw) / 2.0;
                    if v > 0 { spans.push(((r.x + st as f64 * pw + trim, yy), (r.x + x as f64 * pw - trim, yy), v as f64 / 255.0)); }
                }
                if l.scan_angle != 0.0 {
                    // Angled: edge pixels of the turned grid may reach up to half a pixel past the picture; trim each
                    // stretch to the bed (shorter burns only).
                    match bed_span(lim, l.scan_angle, yy) {
                        Some((lo, hi)) => { spans.retain_mut(|s| { s.0 .0 = s.0 .0.max(lo); s.1 .0 = s.1 .0.min(hi); s.1 .0 - s.0 .0 > 1e-4 }); }
                        None => spans.clear(),
                    }
                }
                if !spans.is_empty() { rows.push(spans); }
            }
            if l.scan_angle == 0.0 { scan(rows, l, &|u| l.run_up(o.accel, u), lim, at, &mut out, l.scan_offset); }
            else {
                // Angled: scan on the turned grid, turn the moves back onto the bed, then shorten any run-up that
                // would leave the bed (towards the row it belongs to; run-ups are always at zero power).
                let free = Limits { min_x: -1e9, min_y: -1e9, max_x: 1e9, max_y: 1e9, ..*lim };
                let mut a = rot(*at, -l.scan_angle);
                let mut tmp = Vec::new();
                scan(rows, l, &|u| l.run_up(o.accel, rot(u, l.scan_angle)), &free, &mut a, &mut tmp, l.scan_offset);
                let mut w: Vec<Move> = tmp.into_iter().map(|m| with_end(m, rot(m.end(), l.scan_angle))).collect();
                let inside = |p: Pt| p.0 >= lim.min_x && p.0 <= lim.max_x && p.1 >= lim.min_y && p.1 <= lim.max_y;
                for k in 0..w.len() {
                    let p = w[k].end();
                    if inside(p) { continue; }
                    let q = if matches!(w[k], Move::Travel(_)) { w.get(k + 1).map(|m| m.end()) } else { k.checked_sub(1).map(|j| w[j].end()) };
                    let Some(q) = q else { continue };
                    let mut t: f64 = 1.0;
                    for (a, b, lo, hi) in [(q.0, p.0, lim.min_x, lim.max_x), (q.1, p.1, lim.min_y, lim.max_y)] {
                        if b > hi && b > a { t = t.min((hi - a) / (b - a)); } else if b < lo && b < a { t = t.min((lo - a) / (b - a)); }
                    }
                    let t = (t.max(0.0) * 1000.0).floor() / 1000.0;
                    w[k] = with_end(w[k], (q.0 + (p.0 - q.0) * t, q.1 + (p.1 - q.1) * t));
                }
                if let Some(m) = w.last() { *at = m.end(); }
                out.extend(w);
            }
        },
    }
    out
}

fn follow(p: &[Pt], at: &mut Pt, out: &mut Vec<Move>) { follow_at(p, at, out, 1.0); }
/// Follows a line burning at `f` of the layer's power (1.0 = full; less for tabs burned at Tab Cut Power).
fn follow_at(p: &[Pt], at: &mut Pt, out: &mut Vec<Move>, f: f64) {
    if d(*at, p[0]) > 1e-4 || out.is_empty() { out.push(Move::Travel(p[0])); }
    for &q in &p[1..] { if d(out.last().unwrap().end(), q) > 1e-6 { out.push(Move::Burn(q, f.clamp(0.0, 1.0))); } }
    *at = *p.last().unwrap();
}

/// Rows of spans, with overscan run-up kept inside the bed and always at zero power.
/// `run_up`: how far, for a row going this way. `shift`: scanning offset for pictures; right-to-left rows are sent this far to the right.
fn scan(rows: Vec<Vec<(Pt, Pt, f64)>>, l: &Layer, run_up: &dyn Fn(Pt) -> f64, lim: &Limits, at: &mut Pt, out: &mut Vec<Move>, shift: f64) {
    for (k, mut row) in rows.into_iter().enumerate() {
        if l.bidirectional && k % 2 == 1 { row.reverse(); for s in &mut row { std::mem::swap(&mut s.0, &mut s.1); } }
        if shift != 0.0 && l.bidirectional && row[0].0 .0 > row[0].1 .0 { for s in &mut row { s.0 .0 += shift; s.1 .0 += shift; } }
        let (a, b) = (row[0].0, row.last().unwrap().1);
        let n = d(a, b).max(1e-9);
        let u = ((b.0 - a.0) / n, (b.1 - a.1) / n);
        let room = |p: Pt, dir: Pt| {
            let mut t = run_up(u);
            for (p, v, lo, hi) in [(p.0, dir.0, lim.min_x, lim.max_x), (p.1, dir.1, lim.min_y, lim.max_y)] {
                if v > 1e-9 { t = t.min((hi - p) / v); } else if v < -1e-9 { t = t.min((lo - p) / v); }
            }
            (t.max(0.0) * 1000.0).floor() / 1000.0
        };
        let (ra, rb) = (room(a, (-u.0, -u.1)), room(b, u));
        out.push(Move::Travel((a.0 - u.0 * ra, a.1 - u.1 * ra)));
        for (p, q, f) in row {
            if d(out.last().unwrap().end(), p) > 1e-6 { out.push(Move::Off(p)); }
            out.push(Move::Burn(q, f));
        }
        *at = (b.0 + u.0 * rb, b.1 + u.1 * rb);
        if rb > 0.0 { out.push(Move::Off(*at)); }
    }
}

/// The lines a Line layer cuts for one shape, after the kerf offset.
fn line_paths(s: &Shape, l: &Layer) -> Vec<Path> {
    let Body::Paths(v) = &s.body else { return vec![] };
    let mut paths: Vec<Path> = Vec::new();
    if l.kerf != 0.0 {
        paths.extend(offset(&rings(s), l.kerf).into_iter().map(|pts| Path { pts, closed: true }));
        paths.extend(v.iter().filter(|p| !p.closed).cloned());
    } else { paths.extend(v.iter().cloned()); }
    paths.retain(|p| p.pts.len() > 1);
    paths
}

/// Lead-ins, overcuts and lead-outs only apply to whole lines (not with tabs or perforation).
fn has_extras(l: &Layer) -> bool { l.gaps == Gaps::None && (l.overcut > 0.0 || l.lead_in > 0.0 || l.lead_out > 0.0) }

/// For one line cut from its first point: (lead-in, overcut, lead-out), each a polyline (empty when off).
fn extras(p: &Path, l: &Layer) -> [Vec<Pt>; 3] {
    let mut pts = p.pts.clone();
    if p.closed { pts.push(pts[0]); }
    let total: f64 = pts.windows(2).map(|w| d(w[0], w[1])).sum();
    let dir = |a: Pt, b: Pt| { let n = d(a, b).max(1e-12); ((b.0 - a.0) / n, (b.1 - a.1) / n) };
    let first = pts.windows(2).find(|w| d(w[0], w[1]) > 1e-6).map(|w| dir(w[0], w[1]));
    // The outside of a closed shape is on the right going round anticlockwise; for open lines, the left.
    let area: f64 = pts.windows(2).map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1).sum();
    let side = if p.closed && area > 0.0 { -1.0 } else { 1.0 };
    // A lead of length `len` ending (or starting) at `at`, where the cut runs along `u` there.
    let lead = |at: Pt, u: Pt, len: f64, into: bool| -> Vec<Pt> {
        let nrm = (-u.1 * side, u.0 * side); // outward
        if l.lead_arc {
            // A quarter circle of radius `len` on the outside, meeting the cut smoothly at `at`.
            let c = (at.0 + nrm.0 * len, at.1 + nrm.1 * len);
            let k = 12;
            let mut v: Vec<Pt> = (0..=k).map(|j| {
                let t = std::f64::consts::FRAC_PI_2 * j as f64 / k as f64;
                let (s, co) = (t.sin(), t.cos());
                // From `at` (on the circle opposite the normal) round to the point a quarter turn back along the cut.
                let back = if into { -1.0 } else { 1.0 };
                (c.0 - nrm.0 * len * co + u.0 * back * len * s, c.1 - nrm.1 * len * co + u.1 * back * len * s)
            }).collect();
            if into { v.reverse(); }
            v
        } else {
            let a = l.lead_angle.clamp(-90.0, 90.0).to_radians();
            let back = if into { -1.0 } else { 1.0 };
            let q = (at.0 + (u.0 * back * a.cos() + nrm.0 * a.sin()) * len, at.1 + (u.1 * back * a.cos() + nrm.1 * a.sin()) * len);
            if into { vec![q, at] } else { vec![at, q] }
        }
    };
    let lead_in = match first { Some(u) if l.lead_in > 0.0 => lead(pts[0], u, l.lead_in, true), _ => vec![] };
    let over = if p.closed && l.overcut > 0.0 && total > 1e-6 { with_gaps(&pts, &[(l.overcut.min(total), total + 1.0)]).into_iter().next().unwrap_or_default() } else { vec![] };
    // The lead-out carries on from wherever the cut ends, in line with its last stretch.
    let tail: &[Pt] = if over.len() > 1 { &over } else { &pts };
    let last = tail.windows(2).rev().find(|w| d(w[0], w[1]) > 1e-6).map(|w| dir(w[0], w[1]));
    let end = *tail.last().unwrap();
    let lead_out = match last { Some(u) if l.lead_out > 0.0 => lead(end, u, l.lead_out, false), _ => vec![] };
    [lead_in, over, lead_out]
}

fn lines(shapes: &[Shape], l: &Layer, o: &Options, at: &mut Pt, out: &mut Vec<Move>) {
    let paths: Vec<Path> = shapes.iter().flat_map(|s| line_paths(s, l)).collect();
    // With lead-ins, overcuts or lead-outs, each line starts where it was drawn, so the extras are exactly the ones
    // the checker was told about.
    let fixed = has_extras(l);
    let boxes: Vec<[f64; 4]> = paths.iter().map(|p| box_of(&p.pts)).collect();
    let closed: Vec<(&Vec<Pt>, &[f64; 4])> = paths.iter().zip(&boxes).filter(|(p, _)| p.closed).map(|(p, b)| (&p.pts, b)).collect();
    let dep: Vec<usize> = paths.iter().map(|p| if o.inner_first { closed.iter().filter(|(r, b)| in_box(b, p.pts[0]) && !std::ptr::eq(*r, &p.pts) && inside(r, p.pts[0])).count() } else { 0 }).collect();
    let mut left: Vec<usize> = (0..paths.len()).collect();
    while !left.is_empty() {
        let top = left.iter().map(|&i| dep[i]).max().unwrap();
        let mut best = (f64::MAX, 0usize, 0usize, false); // distance, slot, start point, reversed
        for (slot, &i) in left.iter().enumerate().filter(|(_, i)| dep[**i] == top) {
            let p = &paths[i];
            if !o.reduce_travel { best = (0.0, slot, 0, false); break; }
            // Every point of it is farther than the nearest found so far.
            if box_dist(&boxes[i], *at) > best.0 + 1e-9 { continue; }
            if fixed { let e = d(*at, p.pts[0]); if e < best.0 { best = (e, slot, 0, false); } }
            else if p.closed { for (j, q) in p.pts.iter().enumerate() { let e = d(*at, *q); if e < best.0 { best = (e, slot, j, false); } } }
            else { for (j, rev) in [(0, false), (p.pts.len() - 1, true)] { let e = d(*at, p.pts[j]); if e < best.0 { best = (e, slot, 0, rev); } } }
        }
        let p = &paths[left.remove(best.1)];
        let mut pts = p.pts.clone();
        if p.closed { pts.rotate_left(best.2); pts.push(pts[0]); } else if best.3 { pts.reverse(); }
        let total: f64 = pts.windows(2).map(|w| d(w[0], w[1])).sum();
        // Skip Inner Shapes: no tabs on a shape that lies inside another closed shape of this layer.
        let inner = l.tabs_skip_inner && p.closed && paths.iter().zip(&boxes).any(|(r, b)| r.closed && in_box(b, p.pts[0]) && !std::ptr::eq(r, p) && inside(&r.pts, p.pts[0]));
        let tabs_here = p.closed && !inner;
        let gaps: Vec<(f64, f64)> = match l.gaps {
            Gaps::Perforate { cut, skip } => (0..((total / (cut + skip)).ceil() as usize).min(100_000)).map(|k| { let s = k as f64 * (cut + skip) + cut; (s, s + skip) }).collect(),
            Gaps::Tabs { count, size } if tabs_here =>(0..count).map(|k| { let c = (k as f64 + 0.5) * total / count as f64; (c - size / 2.0, c + size / 2.0) }).collect(),
            Gaps::TabsEvery { spacing, size } if tabs_here => { let count = ((total / spacing).round() as usize).clamp(1, 10_000); (0..count).map(|k| { let c = (k as f64 + 0.5) * total / count as f64; (c - size / 2.0, c + size / 2.0) }).collect() }
            _ => vec![],
        };
        if fixed {
            // Lead-in, the line, the overcut and the lead-out, burned as one unbroken line.
            let [lead_in, over, lead_out] = extras(p, l);
            let mut all = if lead_in.len() > 1 { lead_in } else { vec![pts[0]] };
            all.extend(pts.iter().skip(1));
            all.extend(over.iter().skip(1));
            all.extend(lead_out.iter().skip(1));
            follow(&all, at, out);
        } else if gaps.is_empty() { follow(&pts, at, out); }
        else if matches!(l.gaps, Gaps::Tabs { .. } | Gaps::TabsEvery { .. }) && l.tab_power > 0.0 {
            // Tab Cut Power: go round in one go, burning the tabs at that share of the power instead of skipping them.
            let mut parts: Vec<(f64, f64, bool)> = vec![];
            let mut pos = 0.0;
            for &(a, b) in &gaps { let (a, b) = (a.max(0.0), b.min(total)); if a > pos { parts.push((pos, a, false)); } if b > a { parts.push((a, b, true)); } pos = pos.max(b); }
            if pos < total { parts.push((pos, total, false)); }
            for (a, b, tab) in parts {
                for piece in with_gaps(&pts, &[(-1.0, a), (b, total + 1.0)]) { follow_at(&piece, at, out, if tab { l.tab_power / 100.0 } else { 1.0 }); }
            }
        } else { for piece in with_gaps(&pts, &gaps) { follow(&piece, at, out); } }
    }
}
