//! Tool trays and foam inserts:
//! - Art Library panel: your saved shapes in categories, dragged onto the design, shared as a file.
//! - Outline Objects from Photo: phone photo of tools -> true-size outlines with clearance (see toolphoto.rs).
//! - Finger notches: one click adds a round lift-out notch to a pocket.
//! - Split onto plates: a design bigger than the bed is cut into pieces, one per page ("plate"), with joints.
//! - Tutorials for each way of getting true size, skippable and viewable again from Help > Tutorials.

use super::*;
use crate::toolphoto as tp;
use burnworks_job::shapeops;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

// ---------- Art Library ----------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ArtItem {
    pub name: String,
    pub category: String,
    /// Outlines in mm, centred on 0,0; true when closed.
    pub paths: Vec<(Vec<Pt>, bool)>,
    /// A small grey photo (width, height, pixels top row first), if it came from a photo.
    #[serde(default)]
    pub thumb: Option<(usize, usize, Vec<u8>)>,
    /// Where it came from (and the author's credit, for shapes made from someone else's files).
    #[serde(default)]
    pub credit: String,
}
impl ArtItem {
    pub fn size(&self) -> (f64, f64) { let b = bounds_of(self.paths.iter().flat_map(|p| p.0.iter().copied())); (b[2] - b[0], b[3] - b[1]) }
    fn valid(&self) -> bool {
        self.name.chars().count() <= 200 && self.category.chars().count() <= 100 && !self.paths.is_empty() && self.paths.len() <= 10_000
            && self.paths.iter().all(|p| p.0.len() >= 2 && p.0.len() <= 200_000 && p.0.iter().all(|q| q.0.is_finite() && q.1.is_finite() && q.0.abs() < 10_000.0 && q.1.abs() < 10_000.0))
            && self.thumb.as_ref().is_none_or(|t| t.0 * t.1 == t.2.len() && t.0 <= 512 && t.1 <= 512)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ArtLib { pub format: String, pub categories: Vec<String>, pub items: Vec<ArtItem> }
pub const DEFAULT_CATEGORIES: [&str; 6] = ["Wrenches", "Sockets", "Pliers", "Drivers", "Trays", "Other"];
impl Default for ArtLib { fn default() -> Self { ArtLib { format: "BurnWorks art library".into(), categories: DEFAULT_CATEGORIES.iter().map(|s| s.to_string()).collect(), items: starter_trays() } } }

/// Built-in tray outlines: only shapes taken from verified templates (3D-printed inserts that people have printed and
/// confirmed fit; made by make_tray_assets). Plain rectangles from published box sizes are NOT included: real
/// trays have notches, ribs and rounded corners, so a rectangle would not fit. Import a verified STL, SVG or DXF
/// template with Art Library > Import file… to add more.
pub fn starter_trays() -> Vec<ArtItem> {
    let printed: Vec<(String, String, Vec<(Vec<Pt>, bool)>)> = serde_json::from_str(include_str!("../assets/trays.json")).unwrap_or_default();
    printed.into_iter().map(|(name, credit, paths)| ArtItem { name, category: "Trays".into(), paths, thumb: None, credit }).collect()
}

/// Shapes earlier versions of BurnWorks put in the library from published box sizes only (unverified rectangles).
/// They are taken out of saved libraries, unless you renamed them.
pub const RETIRED: [&str; 12] = [
    "Milwaukee PACKOUT foam insert 23.46 × 13.25 in", "DeWalt TOUGHSYSTEM 2.0 foam insert 500 × 350 mm",
    "DeWalt TSTAK III single deep drawer DWST17803 (inside 345 × 254 mm)", "Bosch L-BOXX 102 (inside 378 × 313 mm)",
    "Bosch L-BOXX 136 (inside 378 × 310 mm)", "Bosch L-BOXX 238 (inside 378 × 303 mm)", "Bosch L-BOXX 374 (inside 378 × 294 mm)",
    "Festool Systainer³ SYS3 M 112 / 137 / 187 (inside 389 × 275 mm)", "Ryobi LINK Medium Tool Box STM102 (inside 20.75 × 14.5 in)",
    "Ryobi LINK Standard Tool Box STM101 (inside 21 × 14.5 in)", "Milwaukee PACKOUT 3-Drawer Tool Box 48-22-8443 drawer (inside 16.3 × 12.5 in)",
    "Klein MODbox Rolling Toolbox 54802MB (inside 19.6 × 13.6 in)",
];
/// A saved library gets any starter trays added to BurnWorks since it was saved (matched by name).
pub fn with_new_starters(mut l: ArtLib) -> ArtLib {
    l.items.retain(|i| !(RETIRED.contains(&i.name.as_str()) && i.paths.len() == 1 && i.paths[0].0.len() == 4));
    for s in starter_trays() { if !l.items.iter().any(|i| i.name == s.name) { l.items.push(s); } }
    if !l.categories.iter().any(|c| c == "Trays") { l.categories.push("Trays".into()); }
    l
}

/// Checks a library read from a file; nothing in it is trusted.
pub fn load_lib(data: &[u8]) -> Result<ArtLib, String> {
    let l: ArtLib = serde_json::from_slice(data).map_err(|e| format!("That is not a BurnWorks art library ({e})."))?;
    if l.format != "BurnWorks art library" { return Err("That is not a BurnWorks art library.\n\nHow to fix it: choose a .bcart file saved by BurnWorks.".into()); }
    if l.items.len() > 20_000 || l.categories.len() > 500 { return Err("That library is too large.\n\nHow to fix it: split it into smaller libraries.".into()); }
    if let Some(bad) = l.items.iter().find(|i| !i.valid()) { return Err(format!("The library's shape \"{}\" is damaged, so the library was not loaded.\n\nHow to fix it: load an earlier copy of the library, or remove that shape from the file.", bad.name.chars().take(60).collect::<String>())); }
    Ok(l)
}

/// Adds another library's shapes and categories to this one (shapes already there are not added twice). Returns how many were new.
pub fn merge(into: &mut ArtLib, from: ArtLib) -> usize {
    for c in from.categories { if !into.categories.contains(&c) { into.categories.push(c); } }
    let mut n = 0;
    for i in from.items { if !into.categories.contains(&i.category) { into.categories.push(i.category.clone()); } if !into.items.contains(&i) { into.items.push(i); n += 1; } }
    n
}

fn bounds_of(p: impl Iterator<Item = Pt>) -> [f64; 4] { p.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]) }
/// E. A shape from the library: what to do when the insert is not found in the photo.
const PIECE_NOT_FOUND: &str = "The insert was not found in the photo.\n\nHow to fix it:\n• Put the insert on a floor or table of a very different shade (light wood on a dark floor, or the other way round).\n• Have the whole insert in the photo, with a little floor showing all round it.\n• Keep tools off its edges: nothing hanging over the side.\n• Or use \"C. Four corners\" and click its corners yourself.";

/// Library shapes that could be a cut insert: (index, width, height) in mm of each shape with a closed outline at
/// least 50 mm each way.
pub fn piece_shapes(lib: &ArtLib) -> Vec<(usize, f64, f64)> {
    lib.items.iter().enumerate().filter(|(_, i)| i.paths.iter().any(|p| p.1)).filter_map(|(k, i)| {
        let b = bounds_of(i.paths.iter().filter(|p| p.1).flat_map(|p| p.0.iter().copied()));
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        (w >= 50.0 && h >= 50.0).then_some((k, w, h))
    }).collect()
}

/// The library shape whose proportions are closest to the piece in the photo, if one is within 6%.
pub fn best_piece(shapes: &[(usize, f64, f64)], ratio: f64) -> Option<(usize, f64, f64)> {
    let r = |s: &(usize, f64, f64)| s.1.max(s.2) / s.1.min(s.2);
    shapes.iter().copied().filter(|s| (r(s) / ratio - 1.0).abs() < 0.06).min_by(|a, b| (r(a) / ratio - 1.0).abs().total_cmp(&(r(b) / ratio - 1.0).abs()))
}

/// Paths moved so their middle is at 0,0.
pub fn centred(paths: Vec<(Vec<Pt>, bool)>) -> Vec<(Vec<Pt>, bool)> {
    let b = bounds_of(paths.iter().flat_map(|p| p.0.iter().copied()));
    let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    paths.into_iter().map(|(p, k)| (p.into_iter().map(|q| (q.0 - c.0, q.1 - c.1)).collect(), k)).collect()
}

/// How the Art Library shows its shapes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ArtView { pub icon: f32, pub sort: Sort }
impl Default for ArtView { fn default() -> Self { ArtView { icon: 56.0, sort: Sort::Mine } } }
pub const ICON_MIN: f32 = 32.0;
pub const ICON_MAX: f32 = 160.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Sort { #[default] Mine, NameAz, NameZa, Category, Largest, Smallest }
impl Sort {
    pub const ALL: [Sort; 6] = [Sort::Mine, Sort::NameAz, Sort::NameZa, Sort::Category, Sort::Largest, Sort::Smallest];
    pub fn name(self) -> &'static str { match self { Sort::Mine => "My order", Sort::NameAz => "Name A to Z", Sort::NameZa => "Name Z to A", Sort::Category => "Category", Sort::Largest => "Largest first", Sort::Smallest => "Smallest first" } }
}

/// Which shapes show, in what order: filtered by category and search (name, category or where it came from).
pub fn arrange(items: &[ArtItem], cat: &str, find: &str, sort: Sort) -> Vec<usize> {
    let f = find.trim().to_lowercase();
    let mut v: Vec<usize> = (0..items.len()).filter(|&k| { let it = &items[k]; (cat.is_empty() || it.category == cat) && (f.is_empty() || f.split_whitespace().all(|w| it.name.to_lowercase().contains(w) || it.category.to_lowercase().contains(w) || it.credit.to_lowercase().contains(w))) }).collect();
    let area = |k: usize| { let s = items[k].size(); s.0 * s.1 };
    match sort {
        Sort::Mine => {}
        Sort::NameAz => v.sort_by_key(|&k| items[k].name.to_lowercase()),
        Sort::NameZa => { v.sort_by_key(|&k| items[k].name.to_lowercase()); v.reverse(); }
        Sort::Category => v.sort_by_key(|&k| (items[k].category.to_lowercase(), items[k].name.to_lowercase())),
        Sort::Largest => v.sort_by(|&a, &b| area(b).total_cmp(&area(a))),
        Sort::Smallest => v.sort_by(|&a, &b| area(a).total_cmp(&area(b))),
    }
    v
}

/// Moves shape `from` to sit just before shape `before` (or to the end), in your own order. Returns its new place.
pub fn move_to(items: &mut Vec<ArtItem>, from: usize, before: Option<usize>) -> usize {
    let it = items.remove(from);
    let at = match before { Some(b) => if b > from { b - 1 } else { b }, None => items.len() }.min(items.len());
    items.insert(at, it);
    at
}

/// What is dragged from the Art Library onto the design.
#[derive(Clone, Copy, Debug)]
pub struct ArtDrag(pub usize);

// ---------- plates ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint { Straight, Dovetail }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateSettings {
    pub joint: Joint,
    /// Dovetail width at its widest, mm.
    pub tail: f64,
    /// Space kept clear at the bed edges, mm.
    pub margin: f64,
    /// Burn the plate number on each piece (on its own layer, at low power).
    pub numbers: bool,
    /// Burn short alignment ticks across each cut, half on each piece, so the pieces line up when joined.
    pub ticks: bool,
}
impl Default for PlateSettings { fn default() -> Self { PlateSettings { joint: Joint::Dovetail, tail: 14.0, margin: 5.0, numbers: false, ticks: false } } }

/// One plate: its pieces, and where they were in the whole design (to put them back together on screen).
pub struct Plate { pub name: String, pub objs: Vec<Obj>, pub shift: Pt }

/// How many pieces across and up are needed, and where the cuts go.
pub fn cut_lines(b: [f64; 4], bed: (f64, f64), s: &PlateSettings) -> Result<(Vec<f64>, Vec<f64>), String> {
    let room = |n: f64| n - 2.0 * s.margin - if s.joint == Joint::Dovetail { s.tail * 0.7 } else { 0.0 };
    let (rx, ry) = (room(bed.0), room(bed.1));
    if rx < 20.0 || ry < 20.0 { return Err("The bed is too small for that margin and joint size.\n\nHow to fix it: use a smaller margin or joint size.".into()); }
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let (nx, ny) = ((w / rx).ceil().max(1.0) as usize, (h / ry).ceil().max(1.0) as usize);
    if nx * ny > 64 { return Err(format!("That would need {} plates. Make the design smaller, or check its size.", nx * ny)); }
    let xs = (0..=nx).map(|i| b[0] + w * i as f64 / nx as f64).collect();
    let ys = (0..=ny).map(|j| b[1] + h * j as f64 / ny as f64).collect();
    Ok((xs, ys))
}

fn even_odd(rings: &[Vec<Pt>], p: Pt) -> bool { rings.iter().filter(|r| burnworks_job::geom::inside(r, p)).count() % 2 == 1 }

/// The cut along one line, from `a` to `b` (running along y for an up-down cut at x = c, or along x for an
/// across cut at y = c), with dovetails where there is solid material for them. Tails stick out on the + side.
fn cut_path(c: f64, up_down: bool, a: f64, b: f64, rings: &[Vec<Pt>], s: &PlateSettings) -> Vec<Pt> {
    let at = |along: f64, off: f64| if up_down { (c + off, along) } else { (along, c + off) };
    let mut out = vec![at(a, 0.0)];
    if s.joint == Joint::Dovetail && (b - a).abs() > 1e-9 {
        let (head, neck, depth) = (s.tail, s.tail * 0.6, s.tail * 0.6);
        // Solid stretches along the line, keeping clear of the ends.
        let solid = |t: f64| (0..=4).all(|k| even_odd(rings, at(t, depth * k as f64 / 4.0)) && even_odd(rings, at(t, -depth * k as f64 / 4.0 * 0.5)));
        let (lo, hi) = (a.min(b) + head, a.max(b) - head);
        let mut runs: Vec<(f64, f64)> = vec![];
        let mut t = lo;
        let mut start: Option<f64> = None;
        while t <= hi {
            let ok = solid(t);
            match (ok, start) { (true, None) => start = Some(t), (false, Some(s0)) => { runs.push((s0, t)); start = None; } _ => {} }
            t += 0.5;
        }
        if let Some(s0) = start { runs.push((s0, hi)); }
        let mut centres: Vec<f64> = vec![];
        for (r0, r1) in runs {
            let len = r1 - r0;
            if len < head * 1.6 { continue; }
            if len > 150.0 { centres.extend([r0 + len / 3.0, r0 + 2.0 * len / 3.0]); } else { centres.push((r0 + r1) / 2.0); }
        }
        centres.sort_by(f64::total_cmp);
        let dir = if b >= a { 1.0 } else { -1.0 };
        if dir < 0.0 { centres.reverse(); }
        for m in centres {
            out.extend([at(m - dir * neck / 2.0, 0.0), at(m - dir * head / 2.0, depth), at(m + dir * head / 2.0, depth), at(m + dir * neck / 2.0, 0.0)]);
        }
    }
    out.push(at(b, 0.0));
    out
}

/// Splits shapes (whole design coordinates) into plates that each fit the bed.
pub fn split(objs: &[Obj], bed: (f64, f64), s: &PlateSettings) -> Result<Vec<Plate>, String> { split_at(objs, bed, s, None) }

/// The same, with cut positions you chose (each list runs from one edge of the design to the other).
pub fn split_at(objs: &[Obj], bed: (f64, f64), s: &PlateSettings, cuts: Option<(Vec<f64>, Vec<f64>)>) -> Result<Vec<Plate>, String> {
    if objs.iter().any(|o| matches!(o.kind, Kind::Image { .. })) { return Err("Pictures cannot be split onto plates. Move pictures to their own page (or convert them with Trace Image), then split the shapes.".into()); }
    let b = bounds_of(objs.iter().flat_map(|o| o.outlines().into_iter().flat_map(|p| p.pts)));
    if b[0] > b[2] { return Err("There is nothing to split.\n\nHow to fix it: put the design on the page first.".into()); }
    let (xs, ys) = match cuts {
        Some((mut xs, mut ys)) => {
            xs.sort_by(f64::total_cmp); ys.sort_by(f64::total_cmp);
            if xs.len() < 2 || ys.len() < 2 || xs.windows(2).any(|w| w[1] - w[0] < 5.0) || ys.windows(2).any(|w| w[1] - w[0] < 5.0) { return Err("Two cut lines are closer than 5 mm. Move them apart, or press \"Even out the cuts\".".into()); }
            (xs, ys)
        }
        None => cut_lines(b, bed, s)?,
    };
    let (nx, ny) = (xs.len() - 1, ys.len() - 1);
    if nx * ny == 1 { return Err("The design already fits on the bed; there is nothing to split.\n\nHow to fix it: burn it as it is with Start.".into()); }
    let all_rings: Vec<Vec<Pt>> = objs.iter().flat_map(|o| o.outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts)).collect();
    // Alignment ticks: short lines across each cut, on solid material, so each piece gets a matching half.
    let mut with_ticks: Vec<Obj> = objs.to_vec();
    if s.ticks {
        let tick = |a: Pt, b: Pt| Obj { kind: Kind::Path { pts: vec![a, b], closed: false }, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], layer: PLATE_LABELS, group: None, locked: false, opts: Default::default() };
        for &x in &xs[1..xs.len() - 1] { for f in [0.25, 0.75] { let y = b[1] + (b[3] - b[1]) * f; if even_odd(&all_rings, (x, y)) { with_ticks.push(tick((x - 3.0, y), (x + 3.0, y))); } } }
        for &y in &ys[1..ys.len() - 1] { for f in [0.25, 0.75] { let x = b[0] + (b[2] - b[0]) * f; if even_odd(&all_rings, (x, y)) { with_ticks.push(tick((x, y - 3.0), (x, y + 3.0))); } } }
    }
    let objs = &with_ticks[..];
    let pad = 1.0;
    let (gx, gy): (Vec<f64>, Vec<f64>) = (xs.iter().enumerate().map(|(i, &x)| if i == 0 { x - pad } else if i == nx { x + pad } else { x }).collect(), ys.iter().enumerate().map(|(j, &y)| if j == 0 { y - pad } else if j == ny { y + pad } else { y }).collect());
    let outer = |i: usize, n: usize| i == 0 || i == n;
    let mut plates = vec![];
    for j in 0..ny {
        for i in 0..nx {
            // The piece's boundary: bottom (left to right), right (up), top (right to left), left (down).
            let mut cell: Vec<Pt> = vec![];
            let mut add = |v: Vec<Pt>| { for p in v { if cell.last().is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) > 1e-9) { cell.push(p); } } };
            let st = |k: usize, n: usize| if outer(k, n) { PlateSettings { joint: Joint::Straight, ..*s } } else { *s };
            add(cut_path(gy[j], false, gx[i], gx[i + 1], &all_rings, &st(j, ny)));
            add(cut_path(gx[i + 1], true, gy[j], gy[j + 1], &all_rings, &st(i + 1, nx)));
            add(cut_path(gy[j + 1], false, gx[i + 1], gx[i], &all_rings, &st(j + 1, ny)));
            add(cut_path(gx[i], true, gy[j + 1], gy[j], &all_rings, &st(i, nx)));
            if cell.len() > 1 && (cell[0].0 - cell.last().unwrap().0).hypot(cell[0].1 - cell.last().unwrap().1) < 1e-9 { cell.pop(); }
            let mut pieces: Vec<Obj> = vec![];
            for o in objs {
                let lines = o.outlines();
                let rings: Vec<Vec<Pt>> = lines.iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts.clone()).collect();
                let mut paths: Vec<(Vec<Pt>, bool)> = if rings.is_empty() { vec![] } else { shapeops::intersect(&rings, &vec![cell.clone()]).into_iter().map(|r| (r, true)).collect() };
                for p in lines.iter().filter(|p| !p.closed) { paths.extend(clip_open(&p.pts, &cell).into_iter().map(|r| (r, false))); }
                // Each piece keeps its shape's own settings (Power Scale, Cut Order Priority), so it burns the same.
                if !paths.is_empty() { pieces.push(Obj { kind: Kind::Multi { paths }, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], layer: o.layer, group: o.group, locked: false, opts: o.opts.clone() }); }
            }
            if pieces.is_empty() { continue; }
            // Put the piece on the bed, its lower-left corner at the margin.
            let pb = bounds_of(pieces.iter().flat_map(|o| o.outlines().into_iter().flat_map(|p| p.pts)));
            let shift = (s.margin - pb[0], s.margin - pb[1]);
            if pb[2] + shift.0 > bed.0 + 1e-6 || pb[3] + shift.1 > bed.1 + 1e-6 { return Err(format!("The piece in column {}, row {} would be {:.0} × {:.0} mm, bigger than the {:.0} × {:.0} mm bed (with the margin).\n\nHow to fix it: move the cut lines so no piece is too big, press \"Even out the cuts\", or make the margin or dovetails smaller.", i + 1, j + 1, pb[2] - pb[0], pb[3] - pb[1], bed.0, bed.1)); }
            for o in pieces.iter_mut() { o.at[4] += shift.0; o.at[5] += shift.1; }
            plates.push(Plate { name: String::new(), objs: pieces, shift: (-shift.0, -shift.1) });
            let k = plates.len() - 1;
            plates[k].name = format!("Plate {} (column {}, row {})", k + 1, i + 1, j + 1);
        }
    }
    let n = plates.len();
    for (k, p) in plates.iter_mut().enumerate() {
        p.name = p.name.replacen(&format!("Plate {}", k + 1), &format!("Plate {} of {n}", k + 1), 1);
        if s.numbers {
            let pb = bounds_of(p.objs.iter().flat_map(|o| o.outlines().into_iter().flat_map(|q| q.pts)));
            p.objs.push(Obj { kind: Kind::Text { style: crate::text::TextStyle { text: format!("{}/{n}", k + 1), height: 4.0, ..Default::default() } }, at: [1.0, 0.0, 0.0, 1.0, (pb[0] + pb[2]) / 2.0, pb[1] + 6.0], layer: PLATE_LABELS, group: None, locked: false, opts: Default::default() });
        }
    }
    Ok(plates)
}
/// The layer plate numbers go on.
pub const PLATE_LABELS: usize = 28;

/// The parts of an open line inside a closed boundary.
fn clip_open(pts: &[Pt], cell: &[Pt]) -> Vec<Vec<Pt>> {
    let dense = shapeops::densify(pts, false, 0.25);
    let mut out: Vec<Vec<Pt>> = vec![];
    let mut cur: Vec<Pt> = vec![];
    for p in dense { if burnworks_job::geom::inside(cell, p) { cur.push(p); } else if cur.len() > 1 { out.push(std::mem::take(&mut cur)); } else { cur.clear(); } }
    if cur.len() > 1 { out.push(cur); }
    out.into_iter().map(|v| shapeops::tidy(&v, false, 0.02)).filter(|v| v.len() > 1).collect()
}

// ---------- tutorials ----------

/// Each tutorial: its name, then steps of (heading, text, picture number).
pub struct Tutorial { pub id: &'static str, pub title: &'static str, pub steps: &'static [(&'static str, &'static str, u8)] }
pub const TUTORIALS: [Tutorial; 8] = [
    Tutorial { id: "marks", title: "B. Printed marks (recommended)", steps: &[
        ("Why this way", "Four printed marks tell BurnWorks exactly where real millimetres are, even if the phone is tilted. It straightens the photo for you. This is the most accurate way (within about 1 mm across a tray).", 0),
        ("1. Print the marks", "In Outline Objects from Photo, press \"Print mark sheet\" (US Letter or A4). In the print window choose 100% / Actual size, NOT \"Fit to page\".\n\nMeasure the grey 100 mm check line with a ruler. If it is not 100 mm, print again with scaling off.", 1),
        ("2. Bigger tools: a poster board", "For tools bigger than a sheet of paper, press \"Print loose marks\", cut out the four marks and tape one near each corner of a white poster board (black board for light-coloured tools).\n\nMeasure from mark centre to mark centre: across the top, and down the left side. Type those two numbers into \"Mark distance\".", 2),
        ("3. Lay out the tools", "Lay the tools flat inside the four marks, at least 1 cm apart, not touching the marks.\n\nUse even light: daylight, or two lamps from both sides. Avoid the phone's flash and hard shadows; a shadow looks like part of the tool.", 7),
        ("4. Take the photo", "Hold the phone above the middle so all four marks are in the picture. A little tilt is fine.\n\nStand higher and zoom in about 2× rather than holding the phone close: tall tools (sockets, pliers) look bigger at the top when the phone is close.", 0),
        ("5. Find the tools", "Open the photo, choose \"B. Printed marks\", check the paper size or mark distance, and press \"Find objects\".\n\nEach tool's size is listed. Check one against a ruler. If it is off, use \"D. Correct the size\".", 8),
    ] },
    Tutorial { id: "coin", title: "A. Coin", steps: &[
        ("When to use it", "Quick and needs no printing, but it only sets the size: it cannot undo tilt. Keep the phone level, straight above the middle, or tools far from the coin come out a few mm off.", 3),
        ("1. Place the coin", "Put the coin flat on the background, away from the tools, not touching anything. A US quarter is 24.26 mm across.", 3),
        ("2. Take the photo straight down", "Turn on your camera's grid or level, hold the phone flat above the middle, and zoom in about 2× from higher up.", 0),
        ("3. Find the tools", "Choose \"A. Coin\", pick your coin (or type its size), and press \"Find objects\". The coin is found and left out of the outlines.", 8),
    ] },
    Tutorial { id: "corners", title: "C. Four corners (by hand)", steps: &[
        ("When to use it", "When the marks were not found, or you used something else rectangular of known size: a cutting mat, a sheet of paper, the poster board itself.", 4),
        ("1. Click the corners", "Choose \"C. Four corners\". Click the four corners on the photo in this order: top-left, top-right, bottom-right, bottom-left (as you see them in the photo).", 4),
        ("2. Type the size", "Type the real width (top edge) and height (left edge) in mm. Press \"Find objects\". The photo is straightened like with the marks.", 8),
    ] },
    Tutorial { id: "two", title: "C. Two points (by hand)", steps: &[
        ("When to use it", "When there is a ruler or a known length in the photo. Like the coin, this sets the size only, so keep the phone level and straight above.", 5),
        ("1. Click two points", "Choose \"C. Two points\" and click the two ends of a known length, as far apart as possible (for example 0 and 300 on a ruler).", 5),
        ("2. Type the distance", "Type the real distance between them in mm and press \"Find objects\".", 8),
    ] },
    Tutorial { id: "fix", title: "D. Correct the size after tracing", steps: &[
        ("When to use it", "Any time the outlines come out a little too big or too small, whatever way you used.", 6),
        ("1. Measure one tool", "Measure one tool at its longest with a ruler or calipers (without the clearance).", 6),
        ("2. Type it in", "In the list of found objects, pick that tool and type its true length into \"True length\". Press \"Correct\": every outline from this photo is resized to match.", 8),
    ] },
    Tutorial { id: "notch", title: "Finger notches", steps: &[
        ("What they are", "A round cut-out at the edge of a pocket, so you can get a finger under the tool to lift it out.", 9),
        ("Adding one", "Choose Tools > Add Finger Notch (or the button in Outline Objects from Photo). Set the notch size on the bar above the design, then click on a pocket's outline where the notch should go. Each click adds one notch. Press Escape or pick another tool when done.", 9),
    ] },
    Tutorial { id: "plates", title: "Split onto plates", steps: &[
        ("What it does", "When a design is bigger than your laser's bed, BurnWorks cuts it into pieces that each fit, and puts each piece on its own page, called a plate (like a 3D printer slicer).", 10),
        ("1. Split", "Select nothing (the whole page is split), then Arrange > Split onto Plates. Choose the joint: Dovetail (pieces lock together, best for foam) or Straight. With Straight joints, tick \"Alignment ticks across each cut\" so the pieces line up. Press Split.", 10),
        ("2. Cut each plate", "Each plate is a page: \"Plate 1 of 2\", \"Plate 2 of 2\". Cut plate 1, then switch to plate 2 in the page tabs and cut it. You can save the project and finish another day; plates that were cut show a tick.", 10),
    ] },
    Tutorial { id: "piece", title: "E. Your cut insert (a shape from the library)", steps: &[
        ("Why this way", "A drawer insert you cut from a library shape is a big, exact ruler. BurnWorks finds its edges, straightens the photo from them like the printed marks, and puts each tool's outline where it lies on the insert.", 7),
        ("1. Lay out the tools", "Put the insert on a floor or table of a very different shade (light wood on a dark floor). Lay the tools on it where you want their pockets, at least a finger's width from its edges and not hanging over them.", 7),
        ("2. Take the photo", "Get the whole insert in the picture with a little floor all round it, from as straight above as you can, in even light. A little tilt is fine.", 0),
        ("3. Find the tools", "Choose \"E. A shape from the library\". BurnWorks picks the shape whose proportions match (check it is the one you cut, or choose it), then press \"Find objects\". \"Add to design\" puts the pockets on the insert's outline, ready to line up with the piece.", 8),
    ] },];

/// Draws a tutorial picture.
fn draw_pic(pa: &egui::Painter, r: Rect, pic: u8) {
    let ink = Stroke::new(2.0, Color32::from_gray(30));
    let thin = Stroke::new(1.0, Color32::from_gray(90));
    let paper = Color32::from_gray(240);
    let tool = Color32::from_rgb(70, 80, 95);
    let accent = icons::ACCENT;
    let p = |x: f32, y: f32| Pos2::new(r.left() + x * r.width(), r.top() + y * r.height());
    let mark = |c: Pos2, s: f32| { pa.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * 6.0 / 7.0)), 0.0, Stroke::new(s / 7.0, Color32::BLACK), StrokeKind::Middle); pa.rect_filled(Rect::from_center_size(c, Vec2::splat(s * 3.0 / 7.0)), 0.0, Color32::BLACK); };
    let wrench = |a: Pos2, b: Pos2, w: f32| { pa.line_segment([a, b], Stroke::new(w, tool)); pa.circle_filled(a, w * 1.2, tool); pa.circle_filled(b, w * 1.0, tool); };
    pa.rect_filled(r, 6.0, Color32::from_rgb(214, 222, 230));
    match pic {
        0 | 7 | 8 => {
            let board = Rect::from_min_max(p(0.12, 0.12), p(0.88, 0.88));
            pa.rect_filled(board, 2.0, paper);
            for c in [board.left_top(), board.right_top(), board.right_bottom(), board.left_bottom()] { mark(c + (board.center() - c) * 0.08, 18.0); }
            wrench(p(0.3, 0.35), p(0.7, 0.4), 7.0);
            wrench(p(0.28, 0.6), p(0.6, 0.68), 5.0);
            pa.circle_filled(p(0.75, 0.66), 10.0, tool);
            if pic == 0 { let ph = Rect::from_center_size(p(0.5, 0.5), Vec2::new(r.width() * 0.22, r.height() * 0.42)); pa.rect_stroke(ph, 8.0, Stroke::new(3.0, accent), StrokeKind::Middle); pa.text(ph.center_bottom() + Vec2::new(0.0, 10.0), Align2::CENTER_TOP, "phone above the middle", FontId::proportional(12.0), Color32::from_gray(20)); }
            if pic == 7 { for (x, s) in [(0.04, "lamp"), (0.96, "lamp")] { pa.circle_filled(p(x, 0.5), 9.0, Color32::from_rgb(250, 200, 60)); pa.text(p(x, 0.6), Align2::CENTER_TOP, s, FontId::proportional(11.0), Color32::from_gray(20)); } pa.text(p(0.5, 0.94), Align2::CENTER_CENTER, "even light from both sides, tools 1 cm apart", FontId::proportional(12.0), Color32::from_gray(20)); }
            if pic == 8 { for (a, b) in [(p(0.27, 0.3), p(0.74, 0.46)), (p(0.25, 0.55), p(0.64, 0.73))] { pa.rect_stroke(Rect::from_two_pos(a, b), 6.0, Stroke::new(2.0, Color32::from_rgb(90, 200, 255)), StrokeKind::Middle); } pa.circle_stroke(p(0.75, 0.66), 14.0, Stroke::new(2.0, Color32::from_rgb(90, 200, 255))); pa.text(p(0.5, 0.94), Align2::CENTER_CENTER, "blue: found outlines, with clearance", FontId::proportional(12.0), Color32::from_gray(20)); }
        }
        1 => {
            let sh = Rect::from_center_size(r.center(), Vec2::new(r.height() * 0.62, r.height() * 0.85));
            pa.rect_filled(sh, 0.0, paper);
            for c in [sh.left_top(), sh.right_top(), sh.right_bottom(), sh.left_bottom()] { mark(c + (sh.center() - c) * 0.12, 16.0); }
            pa.line_segment([sh.center() - Vec2::new(sh.width() * 0.3, 0.0), sh.center() + Vec2::new(sh.width() * 0.3, 0.0)], thin);
            pa.text(sh.center() + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, "100 mm check line", FontId::proportional(11.0), Color32::from_gray(60));
            pa.text(r.center_bottom() - Vec2::new(0.0, 6.0), Align2::CENTER_BOTTOM, "Print at 100% / Actual size", FontId::proportional(13.0), accent);
        }
        2 => {
            let board = Rect::from_min_max(p(0.08, 0.15), p(0.92, 0.85));
            pa.rect_filled(board, 2.0, paper);
            let cs = [board.left_top() + Vec2::new(18.0, 18.0), board.right_top() + Vec2::new(-18.0, 18.0), board.right_bottom() + Vec2::new(-18.0, -18.0), board.left_bottom() + Vec2::new(18.0, -18.0)];
            for c in cs { pa.rect_filled(Rect::from_center_size(c, Vec2::new(34.0, 10.0)), 0.0, Color32::from_rgba_unmultiplied(230, 210, 150, 200)); mark(c, 18.0); }
            pa.arrow(cs[0] + Vec2::new(12.0, -10.0), cs[1] - cs[0] - Vec2::new(24.0, 0.0), Stroke::new(1.5, accent));
            pa.arrow(cs[0] + Vec2::new(-10.0, 12.0), cs[3] - cs[0] - Vec2::new(0.0, 24.0), Stroke::new(1.5, accent));
            pa.text(p(0.5, 0.08), Align2::CENTER_CENTER, "measure centre to centre: across and down", FontId::proportional(12.0), Color32::from_gray(20));
        }
        3 => {
            let board = Rect::from_min_max(p(0.1, 0.1), p(0.9, 0.9));
            pa.rect_filled(board, 2.0, paper);
            wrench(p(0.25, 0.4), p(0.72, 0.45), 7.0);
            pa.circle_filled(p(0.78, 0.75), 12.0, Color32::from_rgb(170, 170, 175));
            pa.circle_stroke(p(0.78, 0.75), 12.0, ink);
            pa.text(p(0.78, 0.75) + Vec2::new(0.0, 18.0), Align2::CENTER_TOP, "coin, alone", FontId::proportional(11.0), Color32::from_gray(20));
        }
        4 => {
            let q = [p(0.18, 0.15), p(0.84, 0.2), p(0.9, 0.85), p(0.1, 0.8)];
            pa.add(egui::Shape::convex_polygon(q.to_vec(), paper, ink));
            for (k, c) in q.iter().enumerate() { pa.circle_filled(*c, 10.0, accent); pa.text(*c, Align2::CENTER_CENTER, format!("{}", k + 1), FontId::proportional(12.0), Color32::WHITE); }
            wrench(p(0.35, 0.45), p(0.7, 0.55), 6.0);
        }
        5 => {
            let ru = Rect::from_min_max(p(0.08, 0.4), p(0.92, 0.58));
            pa.rect_filled(ru, 2.0, Color32::from_rgb(235, 215, 150));
            for k in 0..=30 { let x = ru.left() + ru.width() * k as f32 / 30.0; pa.line_segment([Pos2::new(x, ru.top()), Pos2::new(x, ru.top() + if k % 5 == 0 { 14.0 } else { 7.0 })], thin); }
            for (k, x) in [(1, ru.left() + 4.0), (2, ru.right() - 4.0)] { let c = Pos2::new(x, ru.center().y); pa.circle_filled(c, 9.0, accent); pa.text(c, Align2::CENTER_CENTER, format!("{k}"), FontId::proportional(12.0), Color32::WHITE); }
            pa.text(p(0.5, 0.75), Align2::CENTER_CENTER, "click both ends, type the distance", FontId::proportional(12.0), Color32::from_gray(20));
        }
        6 => {
            wrench(p(0.15, 0.5), p(0.85, 0.5), 9.0);
            pa.line_segment([p(0.1, 0.25), p(0.1, 0.75)], ink); pa.line_segment([p(0.9, 0.25), p(0.9, 0.75)], ink);
            pa.arrow(p(0.5, 0.3), p(0.38, 0.0) - p(0.0, 0.0), Stroke::new(1.5, accent)); pa.arrow(p(0.5, 0.3), p(0.0, 0.0) - p(0.38, 0.0), Stroke::new(1.5, accent));
            pa.text(p(0.5, 0.2), Align2::CENTER_CENTER, "true length", FontId::proportional(12.0), Color32::from_gray(20));
        }
        9 => {
            let pocket = Rect::from_min_max(p(0.15, 0.35), p(0.85, 0.65));
            pa.rect_filled(r.shrink(10.0), 4.0, Color32::from_rgb(60, 170, 90));
            pa.rect_filled(pocket, 8.0, Color32::from_rgb(25, 60, 35));
            pa.circle_filled(Pos2::new(pocket.center().x, pocket.top()), 18.0, Color32::from_rgb(25, 60, 35));
            pa.text(Pos2::new(pocket.center().x, pocket.top() - 28.0), Align2::CENTER_BOTTOM, "finger notch", FontId::proportional(12.0), Color32::WHITE);
        }
        _ => {
            let bed = Rect::from_min_max(p(0.05, 0.15), p(0.45, 0.85));
            pa.rect_stroke(bed, 0.0, Stroke::new(1.5, Color32::from_gray(60)), StrokeKind::Middle);
            pa.text(bed.center_top() - Vec2::new(0.0, 4.0), Align2::CENTER_BOTTOM, "bed", FontId::proportional(11.0), Color32::from_gray(30));
            let a = Rect::from_min_max(p(0.08, 0.3), p(0.38, 0.7));
            let b = Rect::from_min_max(p(0.6, 0.3), p(0.9, 0.7));
            pa.rect_filled(a, 2.0, Color32::from_rgb(60, 170, 90));
            pa.rect_filled(b, 2.0, Color32::from_rgb(60, 140, 200));
            pa.rect_filled(Rect::from_center_size(Pos2::new(a.right() + 6.0, a.center().y), Vec2::new(12.0, 16.0)), 0.0, Color32::from_rgb(60, 170, 90));
            pa.rect_filled(Rect::from_center_size(Pos2::new(b.left() + 6.0, b.center().y), Vec2::new(12.0, 16.0)), 0.0, Color32::from_rgb(214, 222, 230));
            pa.text(a.center(), Align2::CENTER_CENTER, "Plate 1", FontId::proportional(13.0), Color32::WHITE);
            pa.text(b.center(), Align2::CENTER_CENTER, "Plate 2", FontId::proportional(13.0), Color32::WHITE);
        }
    }
}

// ---------- state ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method { Marks, Coin, Corners, TwoPoint, Piece }

pub struct Tray {
    pub lib: ArtLib,
    pub cat: String,
    pub find: String,
    pub sel: Option<usize>,
    pub new_cat: String,
    pub add_name: String,
    pub add_cat: String,
    pub cats_open: bool,
    /// Art Library view: picture size in pixels and how the shapes are sorted (both remembered).
    pub view: ArtView,
    pub thumbs: Vec<Option<egui::TextureHandle>>,
    // Outline Objects from Photo
    pub win: bool,
    pub photo: Option<(usize, usize, Arc<Vec<u8>>)>,
    pub photo_name: String,
    /// The same photo in colour, when it was opened from a file.
    pub photo_rgb: Option<Arc<Vec<[u8; 3]>>>,
    /// Compare with an empty photo: the same place without the tools (size, grey, colour), its name, the four
    /// corners clicked on it, and whether clicks go on it (true) or on the tools photo.
    pub empty: Option<(usize, usize, Arc<Vec<u8>>, Arc<Vec<[u8; 3]>>)>,
    pub empty_name: String,
    pub empty_clicks: Vec<Pt>,
    pub on_empty: bool,
    pub method: Method,
    pub a4: bool,
    pub poster: bool,
    pub marks: (f64, f64),
    pub coin: usize,
    pub coin_mm: f64,
    pub clicks: Vec<Pt>,
    pub real: (f64, f64),
    pub two_mm: f64,
    pub set: tp::Settings,
    pub sheet: Option<tp::Sheet>,
    pub coin_at: Option<Pt>,
    /// E. A shape from the library: the shape chosen (None: the one whose proportions match), the one used for the
    /// last Find objects, and whether Add to design brings its outline along.
    pub piece: Option<usize>,
    pub piece_used: Option<usize>,
    pub piece_outline: bool,
    pub found: Vec<tp::Found>,
    pub names: Vec<String>,
    pub edge_left: usize,
    pub note: String,
    pub tex: Option<(u64, egui::TextureHandle)>,
    pub layer: usize,
    pub fix_pick: usize,
    pub fix_len: f64,
    pub notch: f64,
    // tutorials
    pub tut: Option<(usize, usize)>,
    pub tut_list: bool,
    pub seen: Vec<String>,
    // plates
    pub plate_win: bool,
    pub plates: PlateSettings,
    /// The cut lines shown on the design while Split onto Plates is open (x positions, y positions), the design
    /// box they were made for, and which line is being dragged (true = up-down line).
    pub cuts: Option<(Vec<f64>, Vec<f64>)>,
    pub cuts_for: [f64; 4],
    pub cut_drag: Option<(bool, usize)>,
    /// Live outlines: the settings the shown outlines were found with, the finding running now (its settings and
    /// where it leaves its result), and the straightened photo shared with it (which photo and size it is).
    pub traced: Option<tp::Settings>,
    live: Option<(tp::Settings, (usize, u64), Arc<std::sync::Mutex<Option<(Vec<tp::Found>, usize)>>>)>,
    live_sheet: Option<((usize, u64), Arc<tp::Sheet>)>,
}
impl Default for Tray {
    fn default() -> Self {
        let lib = if cfg!(test) { ArtLib::default() } else { library_path().and_then(|p| std::fs::read(p).ok()).and_then(|d| load_lib(&d).ok()).map(with_new_starters).unwrap_or_default() };
        Tray { lib, cat: String::new(), find: String::new(), sel: None, new_cat: String::new(), add_name: String::new(), add_cat: "Wrenches".into(), cats_open: false, thumbs: vec![], view: if cfg!(test) { ArtView::default() } else { Some(panels::load_json::<ArtView>("art-view.json")).filter(|v| (ICON_MIN..=ICON_MAX).contains(&v.icon)).unwrap_or_default() },
            win: false, photo: None, photo_name: String::new(), photo_rgb: None, empty: None, empty_name: String::new(), empty_clicks: vec![], on_empty: false, method: Method::Marks, a4: false, poster: false, marks: tp::sheet_marks(false), coin: 0, coin_mm: 24.26, clicks: vec![], real: (300.0, 200.0), two_mm: 300.0,
            set: tp::Settings::default(), sheet: None, coin_at: None, piece: None, piece_used: None, piece_outline: true, found: vec![], names: vec![], edge_left: 0, note: String::new(), tex: None, layer: 0, fix_pick: 0, fix_len: 0.0, notch: 20.0,
            tut: None, tut_list: false, seen: if cfg!(test) { vec![] } else { panels::load_json("tutorials.json") }, plate_win: false, plates: PlateSettings::default(), cuts: None, cuts_for: [0.0; 4], cut_drag: None, traced: None, live: None, live_sheet: None }
    }
}
/// A photo made at most 2400 pixels across (ample for 1 mm), any kind of pixel.
fn shrink<T: Copy>(w: usize, h: usize, px: &[T]) -> (usize, usize, Vec<T>) {
    let k = (w.max(h) as f64 / 2400.0).max(1.0);
    let (nw, nh) = (((w as f64 / k).round() as usize).max(1), ((h as f64 / k).round() as usize).max(1));
    (nw, nh, (0..nw * nh).map(|i| { let (x, y) = (((i % nw) as f64 * k) as usize, ((i / nw) as f64 * k) as usize); px[y.min(h - 1) * w + x.min(w - 1)] }).collect())
}

/// The library file: in BurnWorks's settings folder. Back it up or share it with Save library file.
pub fn library_path() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("art-library.bcart")) }
fn save_lib(l: &ArtLib) -> Result<(), String> {
    if cfg!(test) { return Ok(()); }
    let p = library_path().ok_or("No settings folder.")?;
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    files::write(&p, &serde_json::to_vec(l).map_err(|e| e.to_string())?)
}

fn gray_tex(ctx: &egui::Context, name: &str, w: usize, h: usize, px: &[u8]) -> egui::TextureHandle {
    ctx.load_texture(name, egui::ColorImage::from_gray([w, h], px), egui::TextureOptions::LINEAR)
}

impl App {
    fn lib_changed(&mut self) { self.tray.thumbs.clear(); if let Err(e) = save_lib(&self.tray.lib) { self.message = Some(format!("The Art Library could not be saved: {e}")); } }

    /// Places a library shape with its middle at `at`.
    pub(super) fn place_art(&mut self, k: usize, at: Pt) {
        let Some(it) = self.tray.lib.items.get(k) else { return };
        let paths = it.paths.clone();
        self.ed.add(Obj { kind: Kind::Multi { paths }, at: [1.0, 0.0, 0.0, 1.0, at.0, at.1], layer: self.layer, group: None, locked: false, opts: Default::default() });
    }

    /// Window > Art Library.
    pub(super) fn art_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("art-cat").selected_text(if self.tray.cat.is_empty() { "All categories" } else { &self.tray.cat }).width(120.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.tray.cat, String::new(), "All categories");
                for c in self.tray.lib.categories.clone() { ui.selectable_value(&mut self.tray.cat, c.clone(), c); }
            });
            ui.add(egui::TextEdit::singleline(&mut self.tray.find).hint_text("Search").desired_width(90.0));
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Import file…").on_hover_text("Add shapes from an SVG, DXF or STL (3D model footprint) file").clicked() { self.browse(Do::ArtAdd, None); }
            if ui.button("Open library…").on_hover_text("Add the shapes from a library file someone shared with you").clicked() { self.browse(Do::ArtOpen, None); }
            if ui.button("Save library…").on_hover_text("Save your whole library as one file, to back it up or share it").clicked() { self.browse(Do::ArtSave, None); }
            if ui.selectable_label(self.tray.cats_open, "Categories").clicked() { self.tray.cats_open = !self.tray.cats_open; }
        });
        if self.tray.cats_open { self.categories_editor(ui); }
        // Add the selected shapes.
        ui.add_enabled_ui(!self.ed.sel.is_empty(), |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.tray.add_name).hint_text("Name").desired_width(100.0));
                egui::ComboBox::from_id_salt("art-add-cat").selected_text(&self.tray.add_cat).width(90.0).show_ui(ui, |ui| for c in self.tray.lib.categories.clone() { ui.selectable_value(&mut self.tray.add_cat, c.clone(), c); });
                if ui.button("Add selected").on_hover_text("Save the selected shapes to the library").clicked() {
                    let paths: Vec<(Vec<Pt>, bool)> = self.ed.sel.iter().flat_map(|&i| self.ed.doc.objs[i].outlines()).filter(|p| p.pts.len() > 1).map(|p| (p.pts, p.closed)).collect();
                    let name = if self.tray.add_name.trim().is_empty() { format!("Shape {}", self.tray.lib.items.len() + 1) } else { self.tray.add_name.trim().to_string() };
                    if paths.is_empty() { self.message = Some("Pictures cannot go in the Art Library; select shapes or outlines.".into()); }
                    else { self.tray.lib.items.push(ArtItem { name, category: self.tray.add_cat.clone(), paths: centred(paths), thumb: None, credit: String::new() }); self.tray.add_name.clear(); self.lib_changed(); }
                }
            });
        }).response.on_disabled_hover_text("Select shapes on the design first");
        ui.separator();
        // View: picture size and order.
        let before = self.tray.view;
        ui.horizontal(|ui| {
            ui.label("Sort");
            egui::ComboBox::from_id_salt("art-sort").selected_text(self.tray.view.sort.name()).width(110.0).show_ui(ui, |ui| for s in Sort::ALL { ui.selectable_value(&mut self.tray.view.sort, s, s.name()); });
            ui.label("Size");
            if ui.small_button("−").on_hover_text("Smaller pictures (more fit)").clicked() { self.tray.view.icon = (self.tray.view.icon - 12.0).max(ICON_MIN); }
            ui.add(egui::Slider::new(&mut self.tray.view.icon, ICON_MIN..=ICON_MAX).show_value(false)).on_hover_text("Picture size");
            if ui.small_button("+").on_hover_text("Bigger pictures").clicked() { self.tray.view.icon = (self.tray.view.icon + 12.0).min(ICON_MAX); }
        });
        if self.tray.view != before && !cfg!(test) { panels::save_json("art-view.json", &self.tray.view); }
        let shown = arrange(&self.tray.lib.items, &self.tray.cat, &self.tray.find, self.tray.view.sort);
        if self.tray.lib.items.is_empty() { ui.weak("No shapes here yet. Add some with \"Add selected\", Import file, or Tools > Outline Objects from Photo."); }
        else if shown.is_empty() { ui.weak("No shapes match. Clear the search box or pick All categories."); }
        let mine = self.tray.view.sort == Sort::Mine;
        ui.weak(if mine { "Drag a shape onto the design to place it, or onto another shape here to move it there. Double-click places it in the middle of the bed." } else { "Drag a shape onto the design, or double-click it. To arrange them yourself, choose Sort: My order." });
        if self.tray.thumbs.len() != self.tray.lib.items.len() { self.tray.thumbs = vec![None; self.tray.lib.items.len()]; }
        let bed = self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed());
        let mut place = None;
        // Rows that fit the panel (a single wrapping row would stretch the panel across the window).
        let icon = self.tray.view.icon;
        let (tw, th) = (icon + 8.0, icon + if icon >= 48.0 { 36.0 } else { 8.0 });
        let per_row = ((ui.available_width() / (tw + ui.spacing().item_spacing.x)).floor() as usize).max(1);
        let mut moved: Option<(usize, usize)> = None;
        for row in shown.chunks(per_row) { ui.horizontal(|ui| {
            for &k in row {
                let id = ui.scope_id().with(("art", k));
                let it = self.tray.lib.items[k].clone();
                let selected = self.tray.sel == Some(k);
                if self.tray.thumbs[k].is_none() { if let Some((w, h, px)) = &it.thumb { self.tray.thumbs[k] = Some(gray_tex(ui.ctx(), &format!("art{k}"), *w, *h, px)); } }
                let tex = self.tray.thumbs[k].clone();
                let r = ui.dnd_drag_source(id, ArtDrag(k), |ui| {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(tw, th), Sense::click());
                    let pa = ui.painter_at(rect);
                    pa.rect_filled(rect, 4.0, if selected { Color32::from_rgb(60, 80, 110) } else { Color32::from_gray(40) });
                    let pic = Rect::from_min_size(rect.min + Vec2::new(4.0, 4.0), Vec2::new(icon, icon - if icon >= 48.0 { 2.0 } else { 0.0 }));
                    match tex { Some(t) => { let (w, h) = (t.resolution()[0] as f32, t.resolution()[1] as f32); let k = (pic.width() / w).min(pic.height() / h); pa.image(t.id(), Rect::from_center_size(pic.center(), Vec2::new(w * k, h * k)), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE); }
                        None => { let (sw, sh) = it.size(); let k = ((pic.width() - 6.0) as f64 / sw.max(1e-6)).min((pic.height() - 6.0) as f64 / sh.max(1e-6)) as f32; for (p, closed) in &it.paths { let v: Vec<Pos2> = p.iter().map(|q| pic.center() + Vec2::new(q.0 as f32 * k, -q.1 as f32 * k)).collect(); pa.add(if *closed { egui::Shape::closed_line(v, Stroke::new(1.2, icons::ACCENT)) } else { egui::Shape::line(v, Stroke::new(1.2, icons::ACCENT)) }); } } }
                    if icon >= 48.0 {
                        // The name on up to two lines, so similar names (Bosch L-BOXX 102 / 136) can be told apart.
                        let mut job = egui::text::LayoutJob::simple(it.name.clone(), FontId::proportional(10.0), Color32::WHITE, tw - 6.0);
                        job.wrap.max_rows = 2; job.halign = egui::Align::Center;
                        let g = ui.fonts_mut(|f| f.layout_job(job));
                        pa.galley(Pos2::new(rect.center().x, rect.bottom() - 2.0 - g.size().y), g, Color32::WHITE);
                    }
                    resp
                });
                let resp = r.inner;
                // Dropped on another shape: in My order, it moves there.
                if mine {
                    if resp.dnd_hover_payload::<ArtDrag>().is_some_and(|d| d.0 != k) { ui.painter().rect_stroke(resp.rect.expand(2.0), 4.0, Stroke::new(2.0, icons::ACCENT), StrokeKind::Outside); }
                    if let Some(d) = resp.dnd_release_payload::<ArtDrag>() { if d.0 != k { moved = Some((d.0, k)); } }
                }
                if resp.clicked() { self.tray.sel = Some(k); }
                if resp.double_clicked() { place = Some(k); }
                resp.on_hover_text(format!("{}\n{} · {:.1} × {:.1} mm{}", it.name, it.category, it.size().0, it.size().1, if it.credit.is_empty() { String::new() } else { format!("\n{}", it.credit) }));
            }
        }); }
        if let Some(k) = place { self.place_art(k, (bed.0 / 2.0, bed.1 / 2.0)); }
        if let Some((from, to)) = moved { let at = move_to(&mut self.tray.lib.items, from, Some(to)); self.tray.sel = Some(at); self.lib_changed(); }
        // The chosen shape's details.
        if let Some(k) = self.tray.sel.filter(|k| *k < self.tray.lib.items.len()) {
            ui.separator();
            let mut changed = false;
            let mut delete = false;
            let cats = self.tray.lib.categories.clone();
            let it = &mut self.tray.lib.items[k];
            ui.horizontal(|ui| { ui.label("Name"); changed |= ui.text_edit_singleline(&mut it.name).lost_focus(); });
            ui.horizontal(|ui| {
                ui.label("Category");
                egui::ComboBox::from_id_salt("art-item-cat").selected_text(it.category.clone()).show_ui(ui, |ui| for c in cats { changed |= ui.selectable_value(&mut it.category, c.clone(), c).changed(); });
            });
            let (w, h) = it.size();
            ui.label(format!("{w:.1} × {h:.1} mm"));
            if !it.credit.is_empty() { ui.weak(&it.credit); }
            ui.horizontal(|ui| {
                if ui.button("Place on design").clicked() { place = Some(k); }
                if ui.button("Delete from library").clicked() { delete = true; }
            });
            let n = self.tray.lib.items.len();
            ui.horizontal(|ui| {
                ui.label("Your order:");
                if ui.add_enabled(k > 0, egui::Button::new("Move earlier")).clicked() { self.tray.sel = Some(move_to(&mut self.tray.lib.items, k, Some(k - 1))); changed = true; }
                if ui.add_enabled(k + 1 < n, egui::Button::new("Move later")).clicked() { self.tray.sel = Some(move_to(&mut self.tray.lib.items, k, if k + 2 < n { Some(k + 2) } else { None })); changed = true; }
                if !mine { ui.weak("(shown with Sort: My order)"); }
            });
            if let Some(k) = place { self.place_art(k, (bed.0 / 2.0, bed.1 / 2.0)); }
            if delete { self.tray.lib.items.remove(k); self.tray.sel = None; changed = true; }
            if changed { self.lib_changed(); }
        }
    }

    fn categories_editor(&mut self, ui: &mut egui::Ui) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            let mut remove = None;
            for (k, c) in self.tray.lib.categories.clone().iter().enumerate() {
                ui.horizontal(|ui| {
                    let n = self.tray.lib.items.iter().filter(|i| &i.category == c).count();
                    ui.label(format!("{c} ({n})"));
                    if ui.small_button("Remove").on_hover_text("Its shapes move to \"Other\"").clicked() { remove = Some(k); }
                });
            }
            if let Some(k) = remove {
                let c = self.tray.lib.categories.remove(k);
                if !self.tray.lib.categories.iter().any(|x| x == "Other") { self.tray.lib.categories.push("Other".into()); }
                for i in self.tray.lib.items.iter_mut() { if i.category == c { i.category = "Other".into(); } }
                if self.tray.cat == c { self.tray.cat.clear(); }
                self.lib_changed();
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.tray.new_cat).hint_text("New category").desired_width(120.0));
                let n = self.tray.new_cat.trim().to_string();
                if ui.add_enabled(!n.is_empty() && !self.tray.lib.categories.contains(&n), egui::Button::new("Add")).clicked() { self.tray.lib.categories.push(n); self.tray.new_cat.clear(); self.lib_changed(); }
            });
        });
    }

    /// File > library actions from the file browser.
    pub(super) fn art_file(&mut self, what: Do, p: &FsPath) -> Result<(), String> {
        match what {
            Do::ArtSave => files::write(p, &serde_json::to_vec_pretty(&self.tray.lib).map_err(|e| e.to_string())?),
            Do::ArtOpen => { let l = load_lib(&files::read(p)?)?; let n = merge(&mut self.tray.lib, l); self.lib_changed(); self.message = Some(format!("Added {n} shape(s) from {} to your Art Library.", p.display())); Ok(()) }
            Do::ArtAdd => {
                let mut e = Editor::default();
                files::import(&mut e, p, (0.0, 0.0))?;
                let paths: Vec<(Vec<Pt>, bool)> = e.doc.objs.iter().flat_map(|o| o.outlines()).filter(|q| q.pts.len() > 1).map(|q| (q.pts, q.closed)).collect();
                if paths.is_empty() { return Err("That file has no shapes BurnWorks can put in the library (pictures cannot go in).".into()); }
                let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let cat = if self.tray.cat.is_empty() { if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("stl")) { "Trays".to_string() } else { "Other".to_string() } } else { self.tray.cat.clone() };
                if !self.tray.lib.categories.contains(&cat) { self.tray.lib.categories.push(cat.clone()); }
                self.tray.lib.items.push(ArtItem { name, category: cat, paths: centred(paths), thumb: None, credit: format!("From {}", p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()) });
                self.tray.sel = Some(self.tray.lib.items.len() - 1);
                self.lib_changed();
                Ok(())
            }
            Do::ToolPhoto | Do::ToolEmpty => {
                let (w, h, rgb) = files::color_picture(&files::read(p)?).map_err(|e| format!("{e}\n\nHow to fix it: choose a JPG, PNG or HEIC photo."))?;
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let (w, h, rgb) = shrink(w, h, &rgb);
                let gray: Vec<u8> = rgb.iter().map(|&c| tp::luma(c)).collect();
                if what == Do::ToolPhoto { self.set_photo(w, h, Arc::new(gray), name); self.tray.photo_rgb = Some(Arc::new(rgb)); }
                else { let t = &mut self.tray; t.empty = Some((w, h, Arc::new(gray), Arc::new(rgb))); t.empty_name = name; t.empty_clicks.clear(); t.on_empty = t.method == Method::Corners; t.sheet = None; t.found.clear(); t.note.clear(); t.tex = None; }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// A new photo for Outline Objects from Photo (shrunk to at most 2400 pixels across; ample for 1 mm).
    pub(super) fn set_photo(&mut self, w: usize, h: usize, px: Arc<Vec<u8>>, name: String) {
        let (nw, nh, small) = if w.max(h) > 2400 { let (a, b, v) = shrink(w, h, &px); (a, b, Arc::new(v)) } else { (w, h, px) };
        let t = &mut self.tray;
        t.photo = Some((nw, nh, small)); t.photo_rgb = None; t.photo_name = name; t.clicks.clear(); t.sheet = None; t.found.clear(); t.note.clear(); t.tex = None; t.win = true; t.on_empty = false;
    }

    /// Runs the chosen way of getting true size, then finds the tools.
    pub(super) fn find_objects(&mut self) {
        let t = &mut self.tray;
        let Some((w, h, px)) = t.photo.clone() else { t.note = "Open a photo first.".into(); return };
        t.coin_at = None;
        let sheet = match t.method {
            Method::Marks => match tp::find_marks(&px, w, h) {
                Some(m) => tp::straighten(&px, w, h, m, t.marks.0, t.marks.1, 0.25),
                None => Err("The four marks were not all found.\n\nHow to fix it: make sure all four marks are in the photo, flat and not covered, with even light (no glare on them). Or use \"C. Four corners\" and click the mark centres yourself.".into()),
            },
            Method::Coin => tp::coin_scale(&px, w, h, &t.set, t.coin_mm).map(|(s, c)| { t.coin_at = Some(c); s }),
            Method::Corners => if t.clicks.len() == 4 { tp::straighten(&px, w, h, [t.clicks[0], t.clicks[1], t.clicks[2], t.clicks[3]], t.real.0, t.real.1, 0.25) } else { Err(format!("Click the four corners on the photo first ({} of 4 clicked): top-left, top-right, bottom-right, bottom-left.", t.clicks.len())) },
            Method::TwoPoint => if t.clicks.len() >= 2 { tp::two_point(&px, w, h, t.clicks[0], t.clicks[1], t.two_mm) } else { Err(format!("Click two points a known distance apart on the photo first ({} of 2 clicked).", t.clicks.len())) },
            Method::Piece => match tp::find_piece(&px, w, h) {
                None => Err(PIECE_NOT_FOUND.into()),
                Some(c) => {
                    let shapes = piece_shapes(&t.lib);
                    let pick = match t.piece { Some(k) => shapes.iter().find(|s| s.0 == k).copied(), None => best_piece(&shapes, tp::piece_ratio(&c)) };
                    match pick {
                        None => Err(format!("The insert was found, but no shape in the Art Library has its proportions ({:.2} long by 1 wide).\n\nHow to fix it: choose the shape you cut from the list. If it is not in the library, add it first (Art Library > Add from file).", tp::piece_ratio(&c))),
                        Some((k, sw, sh)) => { t.piece_used = Some(k); tp::straighten(&px, w, h, tp::piece_corners_for(c, sw, sh), sw, sh, 0.25) }
                    }
                }
            },
        };
        if t.method != Method::Piece { t.piece_used = None; }
        // The colour photo, and the empty photo, made into the same sheet: straightened the same way, or (coin, two
        // points) used as they are.
        let piece_size = t.piece_used.and_then(|k| piece_shapes(&t.lib).into_iter().find(|s| s.0 == k)).map(|s| (s.1, s.2));
        let (method, marks, real) = (t.method, t.marks, t.real);
        let lay = |rgb: &[[u8; 3]], gray: &[u8], w2: usize, h2: usize, clicks: &[Pt], who: &str| -> Result<Vec<[u8; 3]>, String> {
            match method {
                Method::Marks => match tp::find_marks(gray, w2, h2) { Some(m) => tp::straighten_rgb(rgb, w2, h2, m, marks.0, marks.1, 0.25), None => Err(format!("The four marks were not all found in the {who}.\n\nHow to fix it: make sure all four marks are in both photos, flat and not covered.")) },
                Method::Corners => if clicks.len() == 4 { tp::straighten_rgb(rgb, w2, h2, [clicks[0], clicks[1], clicks[2], clicks[3]], real.0, real.1, 0.25) } else { Err(format!("Click the four corners on the {who} too ({} of 4 clicked): choose \"Clicks go on: Empty photo\", then click top-left, top-right, bottom-right, bottom-left.", clicks.len())) },
                Method::Piece => match (tp::find_piece(gray, w2, h2), piece_size) {
                    (Some(c), Some((sw, sh))) => tp::straighten_rgb(rgb, w2, h2, tp::piece_corners_for(c, sw, sh), sw, sh, 0.25),
                    _ => Err(format!("The insert was not found in the {who}.\n\nHow to fix it: have the whole insert in both photos, on the same floor, with a little floor showing all round it.")),
                },
                Method::Coin | Method::TwoPoint => if (w2, h2) == (w, h) { Ok(rgb.to_vec()) } else { Err(format!("The {who} is a different size from the tools photo.\n\nHow to fix it: with a coin or two points, take both photos with the same phone from the same spot (a stand helps). Or use the printed marks or four corners, which line the photos up for you.")) },
            }
        };
        let sheet = sheet.and_then(|mut s| {
            if let Some(c) = &t.photo_rgb { s.rgb = Some(lay(c, &px, w, h, &t.clicks, "tools photo")?); }
            if let Some((ew, eh, eg, ec)) = &t.empty { s.empty = Some(lay(ec, eg, *ew, *eh, &t.empty_clicks, "empty photo")?); }
            Ok(s)
        });
        match sheet {
            Ok(s) => { t.sheet = Some(s); self.retrace(); }
            Err(e) => { t.sheet = None; t.found.clear(); t.note = e; }
        }
    }
    fn retrace(&mut self) {
        let t = &mut self.tray;
        let Some(sh) = &t.sheet else { return };
        let (f, edge) = tp::find_tools(sh, &t.set, t.coin_at);
        t.traced = Some(t.set);
        self.show_found(f, edge);
    }
    /// Shows tools found with the current photo: their names, the note under the settings, and the outlines.
    fn show_found(&mut self, f: Vec<tp::Found>, edge: usize) {
        let t = &mut self.tray;
        let Some(sh) = &t.sheet else { return };
        t.names = (1..=f.len()).map(|k| format!("Tool {k}")).collect();
        t.edge_left = edge;
        let warn = tp::check(sh, &t.set, &f);
        t.note = if let Some(w) = warn { if f.is_empty() { w } else { format!("Found {} object(s), but they are probably not right.\n\n{w}", f.len()) } }
            else if f.is_empty() { "No tools were found.\n\nHow to fix it: check Background matches your board, try moving Sensitivity, and make sure the tools are inside the marked area and not touching its edge.".into() }
            else { format!("Found {} object(s). 1 pixel = {:.3} mm.{}", f.len(), sh.mm, if edge > 0 { format!("\n{edge} thing(s) touching the edge of the photo or marked area were left out; move tools fully inside and take the photo again if one is missing.") } else { String::new() }) };
        t.found = f;
        t.tex = None;
    }

    /// Live outlines: when a setting has moved since the outlines were found, finds them again on a background
    /// thread (one at a time; when it finishes and the settings have moved on, the next starts), so the sliders
    /// stay smooth and the outlines follow them.
    fn live_retrace(&mut self, ctx: &egui::Context) {
        let done = self.tray.live.as_ref().and_then(|(s, id, slot)| slot.lock().ok().and_then(|mut d| d.take()).map(|r| (*s, *id, r)));
        if let Some((s, id, (f, edge))) = done {
            self.tray.live = None;
            // Only if the photo is still the one it was found in.
            if self.tray.sheet.as_ref().is_some_and(|sh| (sh.px.as_ptr() as usize, sh.mm.to_bits()) == id) { self.tray.traced = Some(s); self.show_found(f, edge); }
        }
        let t = &mut self.tray;
        let Some(sh) = &t.sheet else { t.traced = None; return };
        if t.live.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(50)); return; }
        if t.traced == Some(t.set) { return; }
        let id = (sh.px.as_ptr() as usize, sh.mm.to_bits());
        if t.live_sheet.as_ref().is_none_or(|l| l.0 != id) { t.live_sheet = Some((id, Arc::new(sh.clone()))); }
        let Some(shared) = t.live_sheet.as_ref().map(|l| l.1.clone()) else { return };
        let (set, coin, slot) = (t.set, t.coin_at, Arc::new(std::sync::Mutex::new(None)));
        let (out, c) = (slot.clone(), ctx.clone());
        std::thread::spawn(move || { let r = tp::find_tools(&shared, &set, coin); if let Ok(mut s) = out.lock() { *s = Some(r); } c.request_repaint(); });
        t.live = Some((set, id, slot));
        ctx.request_repaint_after(std::time::Duration::from_millis(50));
    }

    /// Tools > Outline Objects from Photo.
    pub(super) fn photo_window(&mut self, ctx: &egui::Context) {
        if !self.tray.win { return; }
        let mut open = true;
        let mut tut = None;
        let mut act: Option<&str> = None;
        egui::Window::new("Outline Objects from Photo").fits(ctx, super::feel::title_id("Outline Objects from Photo")).open(&mut open).default_width(620.0).vscroll(true).show(ctx, |ui| {
            let t = &mut self.tray;
            ui.horizontal(|ui| {
                if ui.button("Open photo…").clicked() { act = Some("open"); }
                if ui.button("Use selected picture").clicked() { act = Some("selected"); }
                if let Some((w, h, _)) = &t.photo { ui.label(format!("{} ({w} × {h} px)", t.photo_name)); } else { ui.weak("JPG, PNG, HEIC (iPhone) and more"); }
            });
            ui.separator();
            ui.label(RichText::new("How BurnWorks gets the true size").strong());
            let before = t.method;
            for (m, name, id) in [(Method::Marks, "B. Printed marks (recommended)", 0usize), (Method::Coin, "A. Coin", 1), (Method::Corners, "C. Four corners, by hand", 2), (Method::TwoPoint, "C. Two points, by hand", 3), (Method::Piece, "E. A shape from the library (your cut insert)", 7)] {
                ui.horizontal(|ui| { ui.radio_value(&mut t.method, m, name); if ui.small_button("Tutorial").clicked() { tut = Some(id); } });
            }
            if t.method != before { t.clicks.clear(); t.empty_clicks.clear(); t.on_empty = false; t.tex = None;let id = match t.method { Method::Marks => 0, Method::Coin => 1, Method::Corners => 2, Method::TwoPoint => 3, Method::Piece => 7 }; if !t.seen.iter().any(|s| s == TUTORIALS[id].id) { tut = Some(id); } }
            match t.method {
                Method::Marks => {
                    ui.horizontal(|ui| {
                        if ui.radio(!t.poster && !t.a4, "Letter sheet").clicked() { t.poster = false; t.a4 = false; t.marks = tp::sheet_marks(false); }
                        if ui.radio(!t.poster && t.a4, "A4 sheet").clicked() { t.poster = false; t.a4 = true; t.marks = tp::sheet_marks(true); }
                        if ui.radio(t.poster, "Poster board (loose marks)").clicked() { t.poster = true; }
                    });
                    ui.add_enabled_ui(t.poster, |ui| ui.horizontal(|ui| { ui.label("Mark distance, centre to centre:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.marks.0).range(20.0..=2000.0).suffix(" mm across")); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.marks.1).range(20.0..=2000.0).suffix(" mm down")); }));
                    ui.horizontal(|ui| { if ui.button("Print mark sheet").clicked() { act = Some("sheet"); } if ui.button("Print loose marks").clicked() { act = Some("loose"); } });
                }
                Method::Coin => {
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("coin").selected_text(if t.coin < tp::COINS.len() { tp::COINS[t.coin].0 } else { "Other size" }).show_ui(ui, |ui| {
                            for (k, (n, d)) in tp::COINS.iter().enumerate() { if ui.selectable_value(&mut t.coin, k, format!("{n}: {d} mm")).clicked() { t.coin_mm = *d; } }
                            ui.selectable_value(&mut t.coin, tp::COINS.len(), "Other size");
                        });
                        crate::ui::feel::num_on(ui, t.coin >= tp::COINS.len(), egui::DragValue::new(&mut t.coin_mm).range(5.0..=60.0).speed(0.01).len_unit());
                    });
                    ui.weak("Size only: keep the phone level and straight above the middle.");
                }
                Method::Corners => {
                    ui.label(format!("Click the four corners on the photo: top-left, top-right, bottom-right, bottom-left. ({} of 4)", t.clicks.len()));
                    ui.horizontal(|ui| { ui.label("Real size:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.real.0).range(10.0..=3000.0).suffix(" mm wide")); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.real.1).range(10.0..=3000.0).suffix(" mm high")); if ui.button("Clear clicks").clicked() { t.clicks.clear(); } });
                }
                Method::Piece => {
                    let shapes = piece_shapes(&t.lib);
                    let name = |k: Option<usize>| -> String { match k.and_then(|k| shapes.iter().find(|s| s.0 == k)) { Some(&(k, w, h)) => format!("{} ({w:.1} × {h:.1} mm)", t.lib.items[k].name), None => "Pick by its proportions (automatic)".into() } };
                    ui.horizontal(|ui| {
                        ui.label("The shape you cut:");
                        egui::ComboBox::from_id_salt("tp-piece").selected_text(name(t.piece)).width(300.0).show_ui(ui, |ui| {
                            ui.selectable_value(&mut t.piece, None, name(None));
                            for s in &shapes { ui.selectable_value(&mut t.piece, Some(s.0), name(Some(s.0))); }
                        });
                    });
                    if t.piece.is_none() { if let Some(k) = t.piece_used { ui.weak(format!("Last photo matched: {}. Check it is the one you cut.", name(Some(k)))); } }
                    if shapes.is_empty() { ui.colored_label(RED, "The Art Library has no shapes big enough (50 mm or more each way) with a closed outline. Add the shape you cut first."); }
                    ui.checkbox(&mut t.piece_outline, "Add to design brings the insert's outline too (to line up with your piece)");
                    ui.weak("Lay the insert on a floor of a very different shade, tools on it, whole insert in the photo.");
                }                Method::TwoPoint => {
                    ui.label(format!("Click two points a known distance apart on the photo. ({} of 2)", t.clicks.len().min(2)));
                    ui.horizontal(|ui| { ui.label("Distance:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.two_mm).range(5.0..=3000.0).len_unit()); if ui.button("Clear clicks").clicked() { t.clicks.clear(); } });
                }
            }
            ui.separator();
            ui.label(RichText::new("Compare with an empty photo (optional)").strong());
            ui.weak("For tools in their box, or on a busy or dark background: take a second photo of the same place without the tools. Whatever changed between the two is a tool.");
            ui.horizontal(|ui| {
                if ui.button("Open empty photo…").clicked() { act = Some("empty"); }
                if t.empty.is_some() {
                    ui.label(&t.empty_name);
                    if ui.small_button("Remove").clicked() { t.empty = None; t.empty_clicks.clear(); t.on_empty = false; t.sheet = None; t.found.clear(); t.tex = None; }
                }
            });
            if t.empty.is_some() && t.method == Method::Corners {
                ui.horizontal(|ui| {
                    ui.label("Clicks go on:");
                    if ui.radio(!t.on_empty, format!("Tools photo ({} of 4)", t.clicks.len())).clicked() { t.on_empty = false; t.tex = None; }
                    if ui.radio(t.on_empty, format!("Empty photo ({} of 4)", t.empty_clicks.len())).clicked() { t.on_empty = true; t.tex = None; }
                    if ui.button("Clear").clicked() { if t.on_empty { t.empty_clicks.clear(); } else { t.clicks.clear(); } }
                });
            }
            if t.empty.is_some() { ui.weak("Background is not used while comparing. Sensitivity still is."); }
            ui.separator();
            ui.label(RichText::new("Finding the tools").strong());
            egui::Grid::new("tp-set").num_columns(2).show(ui, |ui| {
                ui.label("Background");
                egui::ComboBox::from_id_salt("tp-bg").selected_text(match t.set.background { tp::Background::White => "White board (dark tools)", tp::Background::Black => "Black board (light tools)", tp::Background::Auto => "Detect contrasting colours" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut t.set.background, tp::Background::White, "White board (dark tools)");
                    ui.selectable_value(&mut t.set.background, tp::Background::Black, "Black board (light tools)");
                    ui.selectable_value(&mut t.set.background, tp::Background::Auto, "Detect contrasting colours");
                }); ui.end_row();
                ui.label("Sensitivity"); ui.add(egui::Slider::new(&mut t.set.sensitivity, 0..=254).custom_formatter(|v, _| if v == 0.0 { "automatic".into() } else { format!("{v:.0}") })).on_hover_text("0 picks it by itself. Raise it if parts of shiny tools are missing; lower it if shadows are included."); ui.end_row();
                ui.label("Clearance"); ui.add(egui::Slider::new(&mut t.set.clearance, 0.0..=20.0).step_by(0.1).len_unit()).on_hover_text("Gap added all round each tool, so it drops in and lifts out easily"); ui.end_row();
                ui.label("Smoothing"); ui.add(egui::Slider::new(&mut t.set.smooth, 0.0..=3.0).step_by(0.05).len_unit()).on_hover_text("Rounds off small bumps in the outlines."); ui.end_row();
                ui.label("Ignore smaller than"); ui.add(egui::Slider::new(&mut t.set.min_area, 1.0..=5000.0).logarithmic(true).suffix(" mm²")).on_hover_text("Specks, dust and crumbs smaller than this are left out."); ui.end_row();
                ui.label(""); ui.checkbox(&mut t.set.fill_holes, "Fill holes (the pocket is the tool's whole shape)").on_hover_text("Off: holes in a tool (such as the eye of a ring spanner) are left standing as islands in the pocket, made smaller by the clearance."); ui.end_row();
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(t.photo.is_some(), egui::Button::new(RichText::new("Find objects").strong())).clicked() { act = Some("find"); }
                // The outlines follow the settings by themselves once the tools have been found.
                if t.live.is_some() { ui.spinner(); ui.weak("Updating the outlines..."); } else if t.sheet.is_some() { ui.weak("The outlines update as you move the settings."); }
            });
            if !t.note.is_empty() { ui.label(RichText::new(&t.note).color(if t.found.is_empty() || t.note.contains("How to fix it") { RED } else { Color32::from_rgb(120, 220, 140) })); }
        });
        // The photo (or the straightened sheet with the outlines), clickable for the by-hand methods.
        if self.tray.win {
            egui::Window::new("Photo").fits(ctx, super::feel::title_id("Photo")).default_width(560.0).default_pos(Pos2::new(700.0, 80.0)).show(ctx, |ui| self.photo_view(ui));
        }
        if !self.tray.found.is_empty() { self.found_window(ctx); }
        match act {
            Some("open") => self.browse(Do::ToolPhoto, None),
            Some("empty") => self.browse(Do::ToolEmpty, None),
            Some("selected") => match self.one_picture().map(|i| self.ed.doc.objs[i].kind.clone()) { Some(Kind::Image { w, h, px, .. }) => self.set_photo(w, h, px, "selected picture".into()), _ => self.message = Some("Select one picture on the design first (File > Import it).".into()) },
            Some("sheet") => { let svg = tp::mark_sheet_svg(self.tray.a4); self.open_temp(if self.tray.a4 { "BurnWorks marks A4.svg" } else { "BurnWorks marks Letter.svg" }, svg.as_bytes()); }
            Some("loose") => { let svg = tp::loose_marks_svg(); self.open_temp("BurnWorks loose marks.svg", svg.as_bytes()); }
            Some("find") => self.find_objects(),
            _ => {}
        }
        if let Some(k) = tut { self.tray.tut = Some((k, 0)); }
        self.live_retrace(ctx);
        if !open { self.tray.win = false; }
    }

    fn photo_view(&mut self, ui: &mut egui::Ui) {
        let t = &mut self.tray;
        let showing_sheet = t.sheet.is_some() && !t.found.is_empty();
        let on_empty = !showing_sheet && t.on_empty && t.empty.is_some();
        let (w, h, px): (usize, usize, Arc<Vec<u8>>) = match (&t.sheet, &t.photo, &t.empty) {
            (Some(s), _, _) if showing_sheet => (s.w, s.h, Arc::new(s.px.clone())),
            (_, _, Some(e)) if on_empty => (e.0, e.1, e.2.clone()),
            (_, Some(p), _) => p.clone(),
            _ => { ui.weak("Open a photo to begin. Help > Tutorials shows how to take a good one."); return; }
        };
        let key = (w as u64) << 32 | h as u64 ^ (showing_sheet as u64) << 63 ^ (on_empty as u64) << 62;
        if t.tex.as_ref().is_none_or(|x| x.0 != key) { t.tex = Some((key, gray_tex(ui.ctx(), "tp-photo", w, h, &px))); }
        let tex = t.tex.as_ref().unwrap().1.id();
        let k = ((ui.available_width() - 4.0) / w as f32).min(640.0 / h as f32).max(0.01);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w as f32 * k, h as f32 * k), Sense::click());
        let pa = ui.painter_at(rect);
        pa.image(tex, rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let to = |p: Pt| rect.min + Vec2::new(p.0 as f32 * k, p.1 as f32 * k);
        if showing_sheet {
            let sh = t.sheet.as_ref().unwrap();
            for (n, f) in t.found.iter().enumerate() {
                for ring in std::iter::once(&f.pts).chain(&f.holes) {
                    let v: Vec<Pos2> = ring.iter().map(|q| to((q.0 / sh.mm, h as f64 - q.1 / sh.mm))).collect();
                    pa.add(egui::Shape::closed_line(v, Stroke::new(2.0, Color32::from_rgb(90, 200, 255))));
                }
                let b = bounds_of(f.pts.iter().copied());
                pa.text(to(((b[0] + b[2]) / 2.0 / sh.mm, h as f64 - (b[1] + b[3]) / 2.0 / sh.mm)), Align2::CENTER_CENTER, format!("{}", n + 1), FontId::proportional(14.0), Color32::from_rgb(255, 200, 60));
            }
            ui.weak("Straightened and measured. Blue: each outline with its clearance.");
        } else {
            let clicks = if on_empty { &mut t.empty_clicks } else { &mut t.clicks };
            for (n, c) in clicks.iter().enumerate() { pa.circle_filled(to(*c), 6.0, icons::ACCENT); pa.text(to(*c) + Vec2::new(8.0, -8.0), Align2::LEFT_BOTTOM, format!("{}", n + 1), FontId::proportional(13.0), Color32::YELLOW); }
            if matches!(t.method, Method::Corners | Method::TwoPoint) {
                let need = if t.method == Method::Corners { 4 } else { 2 };
                if resp.clicked() && clicks.len() < need { if let Some(p) = resp.interact_pointer_pos() { clicks.push((((p.x - rect.min.x) / k) as f64, ((p.y - rect.min.y) / k) as f64)); } }
                ui.weak(format!("Click on the {} to place point {} of {need}.", if on_empty { "EMPTY photo" } else { "photo" }, (clicks.len() + 1).min(need)));
            }
        }
    }

    /// Add to design: the found outlines as closed shapes, laid out as in the photo (with E., on the insert's outline).
    pub(super) fn add_found_to_design(&mut self) {
        let t = &self.tray;
        // E. A shape from the library: the sheet is the shape's box, so its outline goes in at the same place
        // and the pockets sit where the tools lay on the insert.
        let outline: Vec<Vec<Pt>> = match t.piece_used.filter(|_| t.piece_outline && t.method == Method::Piece).and_then(|k| t.lib.items.get(k)) {
            Some(item) => {
                let ob = bounds_of(item.paths.iter().filter(|p| p.1).flat_map(|p| p.0.iter().copied()));
                item.paths.iter().filter(|p| p.1).map(|p| p.0.iter().map(|q| (q.0 - ob[0], q.1 - ob[1])).collect()).collect()
            }
            None => vec![],
        };
        let b = bounds_of(t.found.iter().flat_map(|f| f.pts.iter().copied()).chain(outline.iter().flatten().copied()));
        let shift = (10.0 - b[0], 10.0 - b[1]);
        let g = self.ed.doc.objs.iter().filter_map(|o| o.group).max().map_or(1, |g| g + 1);
        let moved = |r: &Vec<Pt>| -> Vec<Pt> { r.iter().map(|q| (q.0 + shift.0, q.1 + shift.1)).collect() };
        let (layer, mut objs): (usize, Vec<Obj>) = (t.layer, t.found.iter().map(|f| {
            // With Fill holes off, the holes go in the same shape, so a Fill layer leaves them as islands.
            let kind = if f.holes.is_empty() { Kind::Path { pts: moved(&f.pts), closed: true } } else { Kind::Multi { paths: std::iter::once(&f.pts).chain(&f.holes).map(|r| (moved(r), true)).collect() } };
            Obj { kind, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], layer: t.layer, group: Some(g), locked: false, opts: Default::default() }
        }).collect());
        let with_outline = !outline.is_empty();
        for r in &outline { objs.push(Obj { kind: Kind::Path { pts: moved(r), closed: true }, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], layer: t.layer, group: Some(g), locked: false, opts: Default::default() }); }
        let n = objs.len() - outline.len();
        self.ed.keep();
        let first = self.ed.doc.objs.len();
        let total = objs.len();
        self.ed.doc.objs.extend(objs);
        self.ed.sel = (first..first + total).collect();
        self.message = Some(if with_outline {
            format!("Added {n} pocket outline(s) and the insert's outline on layer {layer:02}, grouped, each pocket where its tool lay on the insert.\n\nThe insert is already cut, so before burning: ungroup (Ctrl+U), select the insert's outline and move it to a layer with Output off (or delete it), and use it to line the pockets up with your piece.")
        } else { format!("Added {n} outline(s) on layer {layer:02}, grouped and laid out as in the photo. Ungroup (Ctrl+U) to move them one by one.") });
    }

    /// The found objects: names, sizes, correcting the size (D), and adding them to the design or the library.
    fn found_window(&mut self, ctx: &egui::Context) {
        let mut act: Option<&str> = None;
        let mut tut = false;
        egui::Window::new("Found objects").fits(ctx, super::feel::title_id("Found objects")).default_pos(Pos2::new(80.0, 420.0)).default_width(420.0).show(ctx, |ui| {
            let t = &mut self.tray;
            egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                for (k, f) in t.found.iter().enumerate() {
                    ui.horizontal(|ui| { ui.label(format!("{}.", k + 1)); ui.add(egui::TextEdit::singleline(&mut t.names[k]).desired_width(150.0)); ui.label(format!("{:.1} × {:.1} mm", f.size.0, f.size.1)); });
                }
            });
            ui.separator();
            ui.horizontal(|ui| { ui.label(RichText::new("D. Correct the size").strong()); if ui.small_button("Tutorial").clicked() { tut = true; } });
            ui.horizontal(|ui| {
                ui.label("Tool");
                egui::ComboBox::from_id_salt("fix-pick").selected_text(format!("{}", t.fix_pick + 1)).width(50.0).show_ui(ui, |ui| for k in 0..t.found.len() { ui.selectable_value(&mut t.fix_pick, k, format!("{} ({:.1} mm)", k + 1, t.found[k].size.0.max(t.found[k].size.1))); });
                ui.label("true length");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut t.fix_len).range(0.0..=3000.0).speed(0.1).len_unit());
                if ui.add_enabled(t.fix_len > 0.0, egui::Button::new("Correct")).clicked() { act = Some("fix"); }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Layer");
                egui::ComboBox::from_id_salt("tp-layer").selected_text(format!("{:02}", t.layer)).width(50.0).show_ui(ui, |ui| for l in 0..T1 { ui.selectable_value(&mut t.layer, l, format!("{l:02}")); });
                if ui.button(RichText::new("Add to design").strong()).on_hover_text("As closed outlines, laid out as in the photo").clicked() { act = Some("add"); }
            });
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("tp-cat").selected_text(&t.add_cat).width(100.0).show_ui(ui, |ui| for c in t.lib.categories.clone() { ui.selectable_value(&mut t.add_cat, c.clone(), c); });
                if ui.button("Add all to Art Library").on_hover_text("Each tool is saved with its outline, its photo and its name").clicked() { act = Some("lib"); }
            });
            ui.horizontal(|ui| {
                ui.label("Finger notch");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut t.notch).range(5.0..=60.0).len_unit());
                if ui.button("Add notches by clicking…").clicked() { act = Some("notch"); }
            });
            ui.weak("Next: draw or place the tray outline, select it and the tools, then Arrange > Nesting to auto-arrange them in it; move them by hand after.");
        });
        if tut { self.tray.tut = Some((4, 0)); }
        match act {
            Some("fix") => {
                let t = &mut self.tray;
                if let (Some(sh), Some(f)) = (t.sheet.as_mut(), t.found.get(t.fix_pick)) {
                    let measured = f.size.0.max(f.size.1);
                    if measured > 0.0 { sh.mm *= t.fix_len / measured; t.fix_len = 0.0; self.retrace(); self.tray.note += "\nSize corrected from your measurement."; }
                }
            }
            Some("add") => self.add_found_to_design(),
            Some("lib") => {
                let t = &mut self.tray;
                for (f, n) in t.found.iter().zip(&t.names) { t.lib.items.push(ArtItem { name: n.clone(), category: t.add_cat.clone(), paths: centred(std::iter::once(&f.pts).chain(&f.holes).map(|r| (r.clone(), true)).collect()), thumb: Some(f.thumb.clone()), credit: format!("Traced from {}", t.photo_name) }); }
                let n = t.found.len();
                self.lib_changed();
                self.message = Some(format!("Saved {n} tool(s) to the Art Library under {}. Window > Art Library shows them.", self.tray.add_cat));
                self.panels[0] = true; self.tab_up = 0; self.side_hidden = false;
            }
            Some("notch") => { self.tool = Tool::Notch; }
            _ => {}
        }
    }

    /// The tutorial player, and Help > Tutorials.
    pub(super) fn tutorial_window(&mut self, ctx: &egui::Context) {
        if self.tray.tut_list {
            let mut open = true;
            egui::Window::new("Tutorials").fits(ctx, super::feel::title_id("Tutorials")).open(&mut open).show(ctx, |ui| {
                ui.label("Step-by-step guides with pictures. Open any of them again at any time.");
                for (k, t) in TUTORIALS.iter().enumerate() { if ui.button(t.title).clicked() { self.tray.tut = Some((k, 0)); } }
                if ui.button("Show all tutorials automatically again").on_hover_text("Each shows once more the first time you use its feature").clicked() { self.tray.seen.clear(); panels::save_json("tutorials.json", &self.tray.seen); }
            });
            if !open { self.tray.tut_list = false; }
        }
        let Some((k, step)) = self.tray.tut else { return };
        let t = &TUTORIALS[k.min(TUTORIALS.len() - 1)];
        let step = step.min(t.steps.len() - 1);
        let (head, text, pic) = t.steps[step];
        let mut close = false;
        let mut go = step;
        egui::Window::new(format!("Tutorial: {}", t.title)).fits(ctx, egui::Id::unique("tutorial")).id(egui::Id::unique("tutorial")).collapsible(false).resizable(false).default_width(460.0).show(ctx, |ui| {
            ui.label(RichText::new(format!("Step {} of {}: {head}", step + 1, t.steps.len())).strong().size(15.0));
            let (r, _) = ui.allocate_exact_size(Vec2::new(440.0, 220.0), Sense::hover());
            draw_pic(&ui.painter_at(r), r, pic);
            ui.label(text);
            ui.separator();
            ui.horizontal(|ui| {
                if ui.add_enabled(step > 0, egui::Button::new("Back")).clicked() { go = step - 1; }
                if step + 1 < t.steps.len() { if ui.button("Next").clicked() { go = step + 1; } } else if ui.button("Done").clicked() { close = true; }
                if ui.button("Skip").on_hover_text("Close it. Help > Tutorials opens it again any time.").clicked() { close = true; }
            });
        });
        if close {
            if !self.tray.seen.iter().any(|s| s == t.id) { self.tray.seen.push(t.id.to_string()); panels::save_json("tutorials.json", &self.tray.seen); }
            self.tray.tut = None;
        } else { self.tray.tut = Some((k, go)); }
    }

    /// Arrange > Split onto Plates.
    pub(super) fn plate_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.tray.plate_win { return; }
        let bed = self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed());
        let b = self.ed.doc.objs.iter().flat_map(|o| o.outlines().into_iter().flat_map(|p| p.pts)).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]);
        let mut open = true;
        let mut go = false;
        let mut tut = false;
        // New cut lines when opened, or when the design changed size.
        let mut even = self.tray.cuts.is_none() || self.tray.cuts_for != b;
        let mut msg = None;
        if even { match cut_lines(b, bed, &self.tray.plates) { Ok(c) if b[0] <= b[2] => self.tray.cuts = Some(c), Ok(_) => self.tray.cuts = None, Err(e) => { self.tray.cuts = None; msg = Some(e); } } self.tray.cuts_for = b; even = false; }
        egui::Window::new("Split onto Plates").fits(ctx, super::feel::title_id("Split onto Plates")).open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.label(format!("Bed: {:.0} × {:.0} mm.", bed.0, bed.1));
            if b[0] <= b[2] { ui.label(format!("This page's design: {:.0} × {:.0} mm.", b[2] - b[0], b[3] - b[1])); }
            if b[0] > b[2] { ui.label("There is nothing on this page to split."); }
            if let Some((xs, ys)) = &mut self.tray.cuts {
                ui.label(format!("It will be split into {} × {} = {} plate(s), each on its own page.", xs.len() - 1, ys.len() - 1, (xs.len() - 1) * (ys.len() - 1)));
                ui.weak("The orange dashed lines on the design are the cuts. Drag them, or type where they go:");
                let (nx, ny) = (xs.len(), ys.len());
                for (k, x) in xs.iter_mut().enumerate().take(nx - 1).skip(1) { crate::ui::feel::num(ui, egui::DragValue::new(x).range(b[0] + 5.0..=b[2] - 5.0).speed(0.5).prefix(format!("Up-down cut {k} at X ")).len_unit()); }
                for (k, y) in ys.iter_mut().enumerate().take(ny - 1).skip(1) { crate::ui::feel::num(ui, egui::DragValue::new(y).range(b[1] + 5.0..=b[3] - 5.0).speed(0.5).prefix(format!("Across cut {k} at Y ")).len_unit()); }
            }
            let p = &mut self.tray.plates;
            let before = *p;
            ui.horizontal(|ui| { ui.label("Joint"); ui.radio_value(&mut p.joint, Joint::Dovetail, "Dovetail (locks together)"); ui.radio_value(&mut p.joint, Joint::Straight, "Straight"); });
            crate::ui::feel::num_on(ui, p.joint == Joint::Dovetail, egui::DragValue::new(&mut p.tail).range(4.0..=60.0).prefix("Dovetail size ").len_unit());
            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.margin).range(0.0..=50.0).prefix("Margin from bed edge ").len_unit());
            ui.separator();
            ui.label(RichText::new("Marks burned on the pieces (layer 28, low power)").strong());
            ui.checkbox(&mut p.numbers, "Plate numbers (\"1/2\", \"2/2\") on each piece");
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.checkbox(&mut p.ticks, RichText::new("Alignment ticks across each cut").strong());
                ui.label("Short lines across every cut, half on each piece. Line up the two halves of each tick when you join the pieces.");
                if p.joint == Joint::Straight && !p.ticks { ui.label(RichText::new("Recommended with Straight joints: straight edges can slide, and the ticks show where the pieces meet.").color(Color32::from_rgb(255, 190, 60))); }
                if p.joint == Joint::Dovetail { ui.weak("Usually not needed with dovetails: they only fit together one way."); }
            });
            if (p.joint, p.tail, p.margin) != (before.joint, before.tail, before.margin) { even = true; }
            ui.horizontal(|ui| { if ui.button(RichText::new("Split").strong()).clicked() { go = true; } if ui.button("Even out the cuts").clicked() { even = true; } if ui.button("Tutorial").clicked() { tut = true; } });
            ui.weak("Undo (Ctrl+Z) puts the design back in one piece.");
            if let Some(e) = &msg { ui.label(RichText::new(e).color(RED)); }
        });
        if even { if let Ok(c) = cut_lines(b, bed, &self.tray.plates) { self.tray.cuts = Some(c); } }
        if tut { self.tray.tut = Some((6, 0)); }
        if go {
            match split_at(&self.ed.doc.objs.clone(), bed, &self.tray.plates, self.tray.cuts.clone()) {
                Ok(pl) => {
                    let n = pl.len();
                    if self.tray.plates.numbers || self.tray.plates.ticks { let l = &mut self.ed.doc.layers[PLATE_LABELS]; l.name = "Plate marks".into(); l.mode = Mode::Line; l.speed = 3000.0; l.power = Power::saturating(10.0); }
                    self.ed.replace_page_with(pl.into_iter().map(|p| (p.name, p.objs)).collect());
                    self.tray.plate_win = false;
                    self.tray.cuts = None;
                    self.message = Some(format!("Split into {n} plates. Each is a page: cut Plate 1, then pick the next plate in the page tabs above the design. A plate gets a tick in its name after it has been cut."));
                }
                Err(e) => self.message = Some(e),
            }
        }
        if !open { self.tray.plate_win = false; self.tray.cuts = None; }
    }

    /// Draws the planned cut lines on the design, and lets you drag them. Returns true while one is being dragged.
    pub(super) fn plate_cuts_on_canvas(&mut self, pa: &egui::Painter, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt, near: f64) -> bool {
        if !self.tray.plate_win { return false; }
        let Some((xs, ys)) = self.tray.cuts.clone() else { return false };
        let b = self.tray.cuts_for;
        let st = Stroke::new(2.0, Color32::from_rgb(255, 150, 40));
        for (k, &x) in xs.iter().enumerate() { if k > 0 && k + 1 < xs.len() { pa.add(egui::Shape::dashed_line(&[to((x, b[1] - 5.0)), to((x, b[3] + 5.0))], st, 8.0, 5.0)); } }
        for (k, &y) in ys.iter().enumerate() { if k > 0 && k + 1 < ys.len() { pa.add(egui::Shape::dashed_line(&[to((b[0] - 5.0, y)), to((b[2] + 5.0, y))], st, 8.0, 5.0)); } }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(m) = resp.interact_pointer_pos().map(from) {
                let hit_x = (1..xs.len().saturating_sub(1)).find(|&k| (m.0 - xs[k]).abs() < near * 1.5);
                let hit_y = (1..ys.len().saturating_sub(1)).find(|&k| (m.1 - ys[k]).abs() < near * 1.5);
                self.tray.cut_drag = hit_x.map(|k| (true, k)).or(hit_y.map(|k| (false, k)));
            }
        }
        let Some((up, k)) = self.tray.cut_drag else { return false };
        if let (Some(m), Some((xs, ys))) = (resp.interact_pointer_pos().map(from), self.tray.cuts.as_mut()) {
            if up { let lo = xs[k - 1] + 5.0; let hi = xs[k + 1] - 5.0; xs[k] = m.0.clamp(lo, hi.max(lo)); } else { let lo = ys[k - 1] + 5.0; let hi = ys[k + 1] - 5.0; ys[k] = m.1.clamp(lo, hi.max(lo)); }
        }
        if resp.drag_stopped() { self.tray.cut_drag = None; }
        true
    }

    /// After a job ends normally on a plate page, the plate is ticked as cut.
    pub(super) fn tick_plate(&mut self) {
        let k = self.ed.doc.page;
        if let Some(p) = self.ed.doc.pages.get_mut(k) { if p.name.starts_with("Plate ") && !p.name.ends_with(" ✓ cut") { p.name.push_str(" ✓ cut"); self.ed.changed = true; } }
    }
}
