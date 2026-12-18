//! Split onto Plates: a design or photo bigger than the bed (or than your sheets) is cut into pieces, one per page
//! ("plate"), with joints, and with alignment pins, joining strips, ticks and numbers to put it back together.

use super::*;
use burnworks_job::shapeops;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint { Straight, Dovetail, Puzzle }
/// What lines the pieces up, besides the joint: pins cut from scrap that lie flat in slots across the cut (bow-tie
/// shaped ones also stop the pieces from pulling apart), or holes right through with a strip behind.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align { None, BowTie, Pin, Holes }

pub const FILE: &str = "split-plates.json";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(default)]
pub struct PlateSettings {
    pub joint: Joint,
    /// Dovetail or puzzle tab width at its widest, mm.
    pub tail: f64,
    /// Space kept clear at the bed edges, mm.
    pub margin: f64,
    /// Burn the plate number on each piece (on its own layer, at low power).
    pub numbers: bool,
    /// Burn short alignment ticks across each cut, half on each piece, so the pieces line up when joined.
    pub ticks: bool,
    pub align: Align,
    /// The flat pins: their length across the cut and their width, mm.
    pub key: (f64, f64),
    /// Holes: a pair across each cut, one on each piece, of this diameter (mm).
    pub pin: f64,
    /// From the cut to the middle of each pin hole, mm.
    pub pin_in: f64,
    /// Add plates of joining strips: small strips with the same two holes, to pin or glue behind each cut.
    pub strips: bool,
    /// The material is smaller than the bed: its size (width, height), mm.
    pub own_sheet: bool,
    pub sheet: (f64, f64),
    /// Cut round each piece: for a photo or an engraving with no outline of its own. Chosen for each design.
    #[serde(skip)]
    pub edge: bool,
    /// The layer that cuts round the pieces, the pin holes and the strips. Chosen for each design.
    #[serde(skip)]
    pub cut: usize,
}
impl Default for PlateSettings { fn default() -> Self { PlateSettings { joint: Joint::Dovetail, tail: 14.0, margin: 5.0, numbers: false, ticks: false, align: Align::None, key: (30.0, 12.0), pin: 3.0, pin_in: 12.0, strips: true, own_sheet: false, sheet: (300.0, 300.0), edge: false, cut: 0 } } }
impl PlateSettings {
    fn valid(&self) -> bool {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        ok(self.tail, 4.0, 60.0) && ok(self.margin, 0.0, 50.0) && ok(self.key.0, 8.0, 120.0) && ok(self.key.1, 3.0, 60.0) && ok(self.pin, 0.5, 20.0) && ok(self.pin_in, 2.0, 60.0) && ok(self.sheet.0, 30.0, 5000.0) && ok(self.sheet.1, 30.0, 5000.0)
    }
    /// As you last left them.
    pub fn load() -> PlateSettings { Some(panels::load_json::<PlateSettings>(FILE)).filter(|s| s.valid()).unwrap_or_default() }
    /// What each piece has to fit: the bed, or your sheets when they are smaller.
    pub fn room(&self, bed: (f64, f64)) -> (f64, f64) { if self.own_sheet { (bed.0.min(self.sheet.0), bed.1.min(self.sheet.1)) } else { bed } }
    /// How far tabs reach over the cut line: on its - side, and on its + side.
    fn depth(&self) -> (f64, f64) { match self.joint { Joint::Straight => (0.0, 0.0), Joint::Dovetail => (0.0, self.tail * 0.6), Joint::Puzzle => (self.tail, self.tail) } }
    fn keys(&self) -> bool { matches!(self.align, Align::BowTie | Align::Pin) }
    fn strip(&self) -> (f64, f64) { (2.0 * self.pin_in + self.pin + 16.0, (self.pin + 16.0).max(20.0)) }
    /// A flat pin's outline about its middle. `up_down`: for an up-down cut, so it lies left to right.
    fn key_shape(&self, c: Pt, up_down: bool) -> Vec<Pt> {
        let (l, w) = (self.key.0 / 2.0, self.key.1 / 2.0);
        let v = if self.align == Align::BowTie { vec![(-l, -w), (0.0, -w * 0.5), (l, -w), (l, w), (0.0, w * 0.5), (-l, w)] } else { vec![(-l, -w), (l, -w), (l, w), (-l, w)] };
        v.into_iter().map(|p| if up_down { (c.0 + p.0, c.1 + p.1) } else { (c.0 - p.1, c.1 + p.0) }).collect()
    }
}

/// Where one pin goes: on which inside cut (`up`: an up-down one, at `xs[k]`; otherwise at `ys[k]`), and how far along
/// it (mm, design coordinates). The split cuts it in two, so both pieces always get matching halves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot { pub up: bool, pub k: usize, pub t: f64 }

/// The last split or closed window: the design it was for, its cuts, slots and settings. Undo brings the same design
/// back, and then these come back too.
pub struct LastSplit { b: [f64; 4], objs: Vec<Obj>, cuts: (Vec<f64>, Vec<f64>), slots: Option<Vec<Slot>>, edge: bool, cut: usize }

/// One plate: its pieces, and where they were in the whole design (to put them back together on screen).
pub struct Plate { pub name: String, pub objs: Vec<Obj>, pub shift: Pt }

const NO_MOVE: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
/// Material left round a pin hole, mm.
const WALL: f64 = 1.5;
/// A picture piece may reach this far past its cut (it ends on a whole pixel), so no unburned sliver shows there.
const BLEED: f64 = 0.3;

fn bounds_of(p: impl Iterator<Item = Pt>) -> [f64; 4] { p.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]) }
fn box_of(objs: &[Obj]) -> [f64; 4] { objs.iter().map(|o| o.lines_box()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }
fn is_picture(o: &Obj) -> bool { matches!(o.kind, Kind::Image { .. }) }

/// How many pieces across and up are needed, and where the cuts go.
pub fn cut_lines(b: [f64; 4], bed: (f64, f64), s: &PlateSettings) -> Result<(Vec<f64>, Vec<f64>), String> {
    let bed = s.room(bed);
    let room = |n: f64| n - 2.0 * s.margin - match s.joint { Joint::Straight => 0.0, Joint::Dovetail => s.tail * 0.7, Joint::Puzzle => s.tail * 2.05 };
    let (rx, ry) = (room(bed.0), room(bed.1));
    if rx < 20.0 || ry < 20.0 { return Err("The bed (or sheet) is too small for that margin and joint size.\n\nHow to fix it: use a smaller margin or joint size.".into()); }
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    // One piece needs no joint and no bleed.
    let count = |w: f64, bed: f64, r: f64| if w <= bed - 2.0 * s.margin + 1e-9 { 1 } else { (w / (r - 2.0 * BLEED)).ceil().max(2.0) as usize };
    let (nx, ny) = (count(w, bed.0, rx), count(h, bed.1, ry));
    if nx * ny > 64 { return Err(format!("That would need {} plates. Make the design smaller, or check its size.", nx * ny)); }
    let xs = (0..=nx).map(|i| b[0] + w * i as f64 / nx as f64).collect();
    let ys = (0..=ny).map(|j| b[1] + h * j as f64 / ny as f64).collect();
    Ok((xs, ys))
}

/// Closed outlines, sorted into thin rows so that "is there material here" is quick for designs with many points.
#[derive(Clone, Debug, PartialEq)]
struct Solid { y0: f64, row: f64, rows: Vec<Vec<(Pt, Pt)>> }
impl Solid {
    fn new(rings: &[Vec<Pt>]) -> Solid {
        let b = bounds_of(rings.iter().flatten().copied());
        if rings.is_empty() { return Solid { y0: 0.0, row: 1.0, rows: vec![] }; }
        let n = 1000usize;
        let row = ((b[3] - b[1]) / n as f64).max(1e-6);
        let mut s = Solid { y0: b[1], row, rows: vec![vec![]; n + 1] };
        for r in rings { for k in 0..r.len() {
            let (a, c) = (r[k], r[(k + 1) % r.len()]);
            let (lo, hi) = (s.at(a.1.min(c.1)), s.at(a.1.max(c.1)));
            for v in &mut s.rows[lo..=hi] { v.push((a, c)); }
        } }
        s
    }
    fn at(&self, y: f64) -> usize { (((y - self.y0) / self.row).floor().max(0.0) as usize).min(self.rows.len().saturating_sub(1)) }
    /// Inside an odd number of outlines, as fills are.
    fn has(&self, p: Pt) -> bool {
        if self.rows.is_empty() || p.1 < self.y0 || p.1 > self.y0 + self.row * self.rows.len() as f64 { return false; }
        self.rows[self.at(p.1)].iter().filter(|(a, b)| (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)).count() % 2 == 1
    }
    /// No outline passes through this box.
    fn free_box(&self, b: &[f64; 4]) -> bool { self.rows.is_empty() || !self.rows[self.at(b[1])..=self.at(b[3])].iter().flatten().any(|&(p, q)| crosses(p, q, b)) }
}
/// Does the line from `p` to `q` pass through the inside of the box?
fn crosses(p: Pt, q: Pt, b: &[f64; 4]) -> bool {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for (a, d, l, h) in [(p.0, q.0 - p.0, b[0], b[2]), (p.1, q.1 - p.1, b[1], b[3])] {
        if d.abs() < 1e-12 { if a <= l || a >= h { return false; } continue; }
        let (u, v) = ((l - a) / d, (h - a) / d);
        lo = lo.max(u.min(v)); hi = hi.min(u.max(v));
    }
    hi - lo > 1e-12
}

/// The cut along one line, from `a` to `b` (running along y for an up-down cut at x = c, or along x for an
/// across cut at y = c), with dovetails or puzzle tabs where there is solid material for them. Dovetails stick out
/// on the + side; puzzle tabs take turns, all along the cut, so there is as much edge to glue as possible.
fn cut_path(c: f64, up_down: bool, a: f64, b: f64, solid: &Solid, s: &PlateSettings) -> Vec<Pt> {
    let at = |along: f64, off: f64| if up_down { (c + off, along) } else { (along, c + off) };
    let mut out = vec![at(a, 0.0)];
    if s.joint != Joint::Straight {
        let puzzle = s.joint == Joint::Puzzle;
        let (head, neck, depth) = (s.tail, s.tail * 0.6, s.depth().1);
        // Solid stretches along the line, keeping clear of the ends (and so of the tabs of the cuts that cross it).
        let back = if puzzle { 1.0 } else { 0.5 };
        let ok = |t: f64| (0..=4).all(|k| solid.has(at(t, depth * k as f64 / 4.0)) && solid.has(at(t, -depth * k as f64 / 4.0 * back)));
        let (lo, hi) = (a + head, b - head);
        let mut runs: Vec<(f64, f64)> = vec![];
        let mut t = lo;
        let mut start: Option<f64> = None;
        while t <= hi {
            match (ok(t), start) { (true, None) => start = Some(t), (false, Some(s0)) => { runs.push((s0, t)); start = None; } _ => {} }
            t += 0.5;
        }
        if let Some(s0) = start { runs.push((s0, hi)); }
        let mut centres: Vec<f64> = vec![];
        for (r0, r1) in runs {
            let len = r1 - r0;
            if len < head * 1.6 { continue; }
            if puzzle { let n = ((len / (head * 1.9)) as usize).max(1); centres.extend((0..n).map(|k| r0 + len * (k as f64 + 0.5) / n as f64)); }
            else if len > 150.0 { centres.extend([r0 + len / 3.0, r0 + 2.0 * len / 3.0]); } else { centres.push((r0 + r1) / 2.0); }
        }
        centres.sort_by(f64::total_cmp);
        if puzzle {
            // A round knob on a short neck: the neck's corners, and the circle between them.
            let (r, n) = (s.tail / 2.0, neck / 2.0);
            let (stem, mid) = (s.tail * 0.1, s.tail * 0.1 + (r * r - n * n).sqrt());
            let from = (-(mid - stem)).atan2(-n);
            let turn = std::f64::consts::TAU - 2.0 * (from.abs() - std::f64::consts::FRAC_PI_2).abs();
            for (k, m) in centres.into_iter().enumerate() {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                out.push(at(m - n, 0.0));
                let steps = 36;
                out.extend((0..=steps).map(|q| { let a = from - turn * q as f64 / steps as f64; at(m + r * a.cos(), side * (mid + r * a.sin())) }));
                out.push(at(m + n, 0.0));
            }
        } else { for m in centres { out.extend([at(m - neck / 2.0, 0.0), at(m - head / 2.0, depth), at(m + head / 2.0, depth), at(m + neck / 2.0, 0.0)]); } }
    }
    out.push(at(b, 0.0));
    out
}

/// Where everything goes before anything is cut: the cut positions, the joint along each stretch of cut, and the
/// pin holes (each pair has one hole on each side of its cut).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    /// Up-down cuts: `v[i][j]` is the one at `xs[i]` beside row `j`, going up. `h[j][i]` runs left to right.
    pub v: Vec<Vec<Vec<Pt>>>,
    pub h: Vec<Vec<Vec<Pt>>>,
    pub pins: Vec<(Pt, Pt)>,
    /// The flat pins: where each lies (its middle is on the cut) and its outline.
    pub keys: Vec<(Pt, Vec<Pt>)>,
    /// Where the pins or pairs of holes are, and the ones asked for that do not fit (with the reason).
    pub slots: Vec<Slot>,
    pub bad: Vec<(Slot, &'static str)>,
    solid: Solid,
}
impl Plan {
    /// The cuts inside the design (not its outer edges).
    pub fn seams(&self) -> impl Iterator<Item = &Vec<Pt>> { self.v[1..self.v.len() - 1].iter().chain(&self.h[1..self.h.len() - 1]).flatten() }
    fn center(&self, q: &Slot) -> Pt { if q.up { (self.xs[q.k], q.t) } else { (q.t, self.ys[q.k]) } }
    fn pair(&self, q: &Slot, s: &PlateSettings) -> (Pt, Pt) { let c = self.center(q); if q.up { ((c.0 - s.pin_in, c.1), (c.0 + s.pin_in, c.1)) } else { ((c.0, c.1 - s.pin_in), (c.0, c.1 + s.pin_in)) } }
    /// What is cut for it: the pin's outline, or the two holes.
    pub fn outlines(&self, q: &Slot, s: &PlateSettings) -> Vec<Vec<Pt>> {
        if s.align != Align::Holes { return vec![s.key_shape(self.center(q), q.up)]; }
        let (a, b) = self.pair(q, s);
        [a, b].iter().map(|c| (0..24).map(|i| { let w = i as f64 / 24.0 * std::f64::consts::TAU; (c.0 + s.pin / 2.0 * w.cos(), c.1 + s.pin / 2.0 * w.sin()) }).collect()).collect()
    }
    /// Why a slot cannot go there (None: it can). `others` are the slots already placed.
    pub fn why_not(&self, q: &Slot, others: &[Slot], s: &PlateSettings) -> Option<&'static str> {
        if q.k == 0 || q.k + 1 >= if q.up { self.xs.len() } else { self.ys.len() } { return Some("there is no cut there"); }
        let boxes = |q: &Slot| -> Vec<[f64; 4]> { self.outlines(q, s).into_iter().map(|o| { let b = bounds_of(o.into_iter()); [b[0] - WALL, b[1] - WALL, b[2] + WALL, b[3] + WALL] }).collect() };
        let mine = boxes(q);
        let c = self.center(q);
        let on_cut = |p: Pt| ((if q.up { p.0 - c.0 } else { p.1 - c.1 }) as f64).abs() < 1e-9;
        for b in &mine {
            if !self.solid.has(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)) { return Some("there is no material there"); }
            if !self.solid.free_box(b) { return Some("it would break through an edge or an opening of the design"); }
            let keys = s.align != Align::Holes;
            if self.seams().flat_map(|l| l.windows(2)).any(|w| !(keys && on_cut(w[0]) && on_cut(w[1])) && crosses(w[0], w[1], b)) { return Some("it would run into a tab or into another cut"); }
        }
        if others.iter().flat_map(boxes).any(|o| mine.iter().any(|b| b[0] < o[2] && b[2] > o[0] && b[1] < o[3] && b[3] > o[1])) { return Some("it would overlap another one"); }
        None
    }
    /// The boundary of the piece in column `i`, row `j`.
    fn cell(&self, i: usize, j: usize) -> Vec<Pt> {
        let mut cell: Vec<Pt> = vec![];
        let sides = self.h[j][i].iter().chain(&self.v[i + 1][j]).chain(self.h[j + 1][i].iter().rev()).chain(self.v[i][j].iter().rev());
        for &p in sides { if cell.last().is_none_or(|q| (q.0 - p.0).hypot(q.1 - p.1) > 1e-9) { cell.push(p); } }
        if cell.len() > 1 && (cell[0].0 - cell.last().unwrap().0).hypot(cell[0].1 - cell.last().unwrap().1) < 1e-9 { cell.pop(); }
        cell
    }
}

/// Plans the split. `cuts`: cut positions you chose (each list runs from one edge of the design to the other).
/// `slots`: where you put the pins (None: BurnWorks places them).
pub fn plan_with(objs: &[Obj], bed: (f64, f64), s: &PlateSettings, cuts: Option<(Vec<f64>, Vec<f64>)>, slots: Option<&[Slot]>) -> Result<Plan, String> {
    let b = box_of(objs);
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
    let solid = material(objs, b, s);
    // Cutting round each piece ends on the design's own edge; otherwise the outer sides stay clear of it.
    let pad = if s.edge { 0.0 } else { 1.0 };
    let grow = |v: &[f64]| -> Vec<f64> { let n = v.len() - 1; v.iter().enumerate().map(|(i, &x)| if i == 0 { x - pad } else if i == n { x + pad } else { x }).collect() };
    let (gx, gy) = (grow(&xs), grow(&ys));
    let plain = PlateSettings { joint: Joint::Straight, ..*s };
    let side = |k: usize, n: usize| if k == 0 || k == n { &plain } else { s };
    let v: Vec<Vec<Vec<Pt>>> = (0..=nx).map(|i| (0..ny).map(|j| cut_path(gx[i], true, gy[j], gy[j + 1], &solid, side(i, nx))).collect()).collect();
    let h: Vec<Vec<Vec<Pt>>> = (0..=ny).map(|j| (0..nx).map(|i| cut_path(gy[j], false, gx[i], gx[i + 1], &solid, side(j, ny))).collect()).collect();
    let mut p = Plan { xs, ys, v, h, pins: vec![], keys: vec![], slots: vec![], bad: vec![], solid };
    if s.align == Align::None { return Ok(p); }
    match slots {
        None => p.slots = auto(&p, &gx, &gy, s),
        Some(v) => for q in v { match p.why_not(q, &p.slots, s) { None => p.slots.push(*q), Some(e) => p.bad.push((*q, e)) } },
    }
    if s.align == Align::Holes { p.pins = p.slots.iter().map(|q| p.pair(q, s)).collect(); }
    else { p.keys = p.slots.iter().map(|q| { let c = p.center(q); (c, s.key_shape(c, q.up)) }).collect(); }
    Ok(p)
}

/// What counts as material: the design's closed shapes, or the whole box when each piece is cut round (less what
/// the cutting layer cuts out of it).
fn material(objs: &[Obj], b: [f64; 4], s: &PlateSettings) -> Solid {
    let mut rings: Vec<Vec<Pt>> = objs.iter().filter(|o| !is_picture(o) && (!s.edge || o.layer == s.cut)).flat_map(|o| o.outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts)).collect();
    if s.edge { rings.push(vec![(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3])]); }
    Solid::new(&rings)
}

fn without(all: &[Slot], i: usize) -> Vec<Slot> { all.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, q)| *q).collect() }
/// Is the mouse on this slot? (For holes: anywhere from one hole to the other.)
fn on_slot(p: &Plan, q: &Slot, s: &PlateSettings, m: Pt, near: f64) -> bool {
    if q.k == 0 || q.k + 1 >= if q.up { p.xs.len() } else { p.ys.len() } { return false; }
    let b = bounds_of(p.outlines(q, s).into_iter().flatten());
    m.0 > b[0] - near && m.0 < b[2] + near && m.1 > b[1] - near && m.1 < b[3] + near
}
/// The spot on the nearest inside cut, when the mouse is close to one.
fn cut_near(p: &Plan, m: Pt, near: f64) -> Option<Slot> {
    if m.0 < p.xs[0] || m.0 > *p.xs.last()? || m.1 < p.ys[0] || m.1 > *p.ys.last()? { return None; }
    let up = (1..p.xs.len() - 1).map(|k| ((m.0 - p.xs[k]).abs(), Slot { up: true, k, t: m.1 }));
    let across = (1..p.ys.len() - 1).map(|k| ((m.1 - p.ys[k]).abs(), Slot { up: false, k, t: m.0 }));
    up.chain(across).filter(|q| q.0 < near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|q| q.1)
}

/// Where BurnWorks puts the pins along each stretch of cut, each where it fits: flat pins about every 120 mm; one
/// pair of holes on a short stretch, two on a longer one.
fn auto(p: &Plan, gx: &[f64], gy: &[f64], s: &PlateSettings) -> Vec<Slot> {
    let mut out: Vec<Slot> = vec![];
    let mut along = |up: bool, k: usize, a: f64, b: f64| {
        let len = b - a;
        let (spots, reach): (Vec<f64>, f64) = if s.align != Align::Holes { let n = ((len / 120.0).round() as usize).max(1); ((0..n).map(|i| (i as f64 + 0.5) / n as f64).collect(), 0.4 / n as f64) }
            else if len < 80.0 { (vec![0.5], 0.4) } else { (vec![0.2, 0.8], 0.25) };
        for f in spots {
            let steps = (len * reach) as i64;
            let found = (0..=steps).flat_map(|d| [d, -d]).map(|d| Slot { up, k, t: a + len * f + d as f64 }).find(|q| p.why_not(q, &out, s).is_none());
            out.extend(found);
        }
    };
    for k in 1..gx.len() - 1 { for w in gy.windows(2) { along(true, k, w[0], w[1]); } }
    for k in 1..gy.len() - 1 { for w in gx.windows(2) { along(false, k, w[0], w[1]); } }
    out
}
/// Splits shapes and pictures (whole design coordinates) into plates that each fit the bed.
#[cfg(test)]
pub fn split(objs: &[Obj], bed: (f64, f64), s: &PlateSettings) -> Result<Vec<Plate>, String> { split_at(objs, &crate::doc::default_layers(), bed, s, None) }

#[cfg(test)]
pub fn plan(objs: &[Obj], bed: (f64, f64), s: &PlateSettings, cuts: Option<(Vec<f64>, Vec<f64>)>) -> Result<Plan, String> { plan_with(objs, bed, s, cuts, None) }
#[cfg(test)]
pub fn split_at(objs: &[Obj], layers: &[Layer], bed: (f64, f64), s: &PlateSettings, cuts: Option<(Vec<f64>, Vec<f64>)>) -> Result<Vec<Plate>, String> { split_with(objs, layers, bed, s, cuts, None) }

/// The same, with the design's layers, and the cut positions and pin slots you chose.
pub fn split_with(objs: &[Obj], layers: &[Layer], bed: (f64, f64), s: &PlateSettings, cuts: Option<(Vec<f64>, Vec<f64>)>, slots: Option<&[Slot]>) -> Result<Vec<Plate>, String> {
    let p = plan_with(objs, bed, s, cuts, slots)?;
    let bed = s.room(bed);
    let (nx, ny) = (p.xs.len() - 1, p.ys.len() - 1);
    let b = [p.xs[0], p.ys[0], p.xs[nx], p.ys[ny]];
    let mut all: Vec<Obj> = vec![];
    for o in objs {
        if is_picture(o) { all.push(layers.get(o.layer).and_then(|l| ready_picture(o, l)).ok_or("A picture in the design is too big or too stretched to split.\n\nHow to fix it: make it smaller, or save it with fewer pixels and import it again.")?); } else { all.push(o.clone()); }
    }
    // Alignment ticks: short lines across each cut, on solid material, so each piece gets a matching half.
    if s.ticks {
        let solid = material(objs, b, s);
        let tick = |a: Pt, b: Pt| Obj { kind: Kind::Path { pts: vec![a, b], closed: false }, at: NO_MOVE, layer: PLATE_LABELS, group: None, locked: false, opts: Default::default() };
        for &x in &p.xs[1..nx] { for f in [0.25, 0.75] { let y = b[1] + (b[3] - b[1]) * f; if solid.has((x, y)) { all.push(tick((x - 3.0, y), (x + 3.0, y))); } } }
        for &y in &p.ys[1..ny] { for f in [0.25, 0.75] { let x = b[0] + (b[2] - b[0]) * f; if solid.has((x, y)) { all.push(tick((x, y - 3.0), (x, y + 3.0))); } } }
    }
    let boxes: Vec<[f64; 4]> = all.iter().map(|o| bounds_of(o.outlines().into_iter().flat_map(|p| p.pts))).collect();
    let mut plates = vec![];
    for j in 0..ny {
        for i in 0..nx {
            let cell = p.cell(i, j);
            let cb = bounds_of(cell.iter().copied());
            // Nothing that stays inside this box is touched by a cut (the neighbours' tabs and the slots reach in).
            let slot = if s.keys() { s.key.0 / 2.0 } else { 0.0 };
            let (back, front) = (s.depth().0.max(slot), s.depth().1.max(slot));
            let inner = [if i > 0 { p.xs[i] + front } else { cb[0] }, if j > 0 { p.ys[j] + front } else { cb[1] }, if i + 1 < nx { p.xs[i + 1] - back } else { cb[2] }, if j + 1 < ny { p.ys[j + 1] - back } else { cb[3] }];
            // The slots for flat pins are part of the piece's edge.
            let slots: Vec<Vec<Pt>> = p.keys.iter().filter(|k| { let b = bounds_of(k.1.iter().copied()); b[0] < cb[2] && b[2] > cb[0] && b[1] < cb[3] && b[3] > cb[1] }).map(|k| k.1.clone()).collect();
            let cell = if slots.is_empty() { cell } else { shapeops::subtract(&vec![cell], &slots).into_iter().max_by(|a, b| shapeops::area(&vec![a.clone()]).total_cmp(&shapeops::area(&vec![b.clone()]))).unwrap_or_default() };
            let mut pieces: Vec<Obj> = vec![];
            for (o, ob) in all.iter().zip(&boxes) {
                if ob[0] > cb[2] || ob[1] > cb[3] || ob[2] < cb[0] || ob[3] < cb[1] { continue; }
                if is_picture(o) { pieces.extend(crop_picture(o, cb)); continue; }
                if ob[0] > inner[0] && ob[1] > inner[1] && ob[2] < inner[2] && ob[3] < inner[3] { pieces.push(Obj { locked: false, ..o.clone() }); continue; }
                let lines = o.outlines();
                // The cut round the piece is made once: a line shape crossing it is not closed along it as well.
                let open = s.edge && layers.get(o.layer).is_none_or(|l| l.mode == Mode::Line);
                let rings: Vec<Vec<Pt>> = lines.iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts.clone()).collect();
                let mut paths: Vec<(Vec<Pt>, bool)> = vec![];
                if open {
                    for mut r in rings {
                        if r.iter().all(|q| q.0 > inner[0] && q.1 > inner[1] && q.0 < inner[2] && q.1 < inner[3]) { paths.push((r, true)); continue; }
                        r.push(r[0]);
                        paths.extend(clip_open(&r, &cell).into_iter().map(|r| (r, false)));
                    }
                } else if !rings.is_empty() { paths.extend(shapeops::intersect(&rings, &vec![cell.clone()]).into_iter().map(|r| (r, true))); }
                for p in lines.iter().filter(|p| !p.closed) { paths.extend(clip_open(&p.pts, &cell).into_iter().map(|r| (r, false))); }
                // Each piece keeps its shape's own settings (Power Scale, Cut Order Priority), so it burns the same.
                if !paths.is_empty() { pieces.push(Obj { kind: Kind::Multi { paths }, at: NO_MOVE, layer: o.layer, group: o.group, locked: false, opts: o.opts.clone() }); }
            }
            // Holes before the piece is cut loose.
            for q in p.pins.iter().flat_map(|q| [q.0, q.1]) { if burnworks_job::geom::inside(&cell, q) { pieces.push(hole(q, s, -1)); } }
            if s.edge { pieces.push(Obj { kind: Kind::Path { pts: cell.clone(), closed: true }, at: NO_MOVE, layer: s.cut, group: None, locked: false, opts: crate::doc::ShapeOpts { priority: 1, ..Default::default() } }); }
            if pieces.is_empty() { continue; }
            // Put the piece on the bed, its lower-left corner at the margin.
            let pb = box_of(&pieces);
            let shift = (s.margin - pb[0], s.margin - pb[1]);
            if pb[2] + shift.0 > bed.0 + 1e-6 || pb[3] + shift.1 > bed.1 + 1e-6 { return Err(format!("The piece in column {}, row {} would be {:.0} × {:.0} mm, bigger than the {:.0} × {:.0} mm {} (with the margin).\n\nHow to fix it: move the cut lines so no piece is too big, press \"Even out the cuts\", or make the margin or dovetails smaller.", i + 1, j + 1, pb[2] - pb[0], pb[3] - pb[1], bed.0, bed.1, if s.own_sheet { "sheet" } else { "bed" })); }
            for o in pieces.iter_mut() { o.at[4] += shift.0; o.at[5] += shift.1; }
            plates.push(Plate { name: format!("(column {}, row {})", i + 1, j + 1), objs: pieces, shift: (-shift.0, -shift.1) });
        }
    }
    let n = plates.len();
    for (k, p) in plates.iter_mut().enumerate() {
        p.name = format!("Plate {} of {n} {}", k + 1, p.name);
        if s.numbers {
            let pb = box_of(&p.objs);
            p.objs.push(Obj { kind: Kind::Text { style: crate::text::TextStyle { text: format!("{}/{n}", k + 1), height: 4.0, ..Default::default() } }, at: [1.0, 0.0, 0.0, 1.0, (pb[0] + pb[2]) / 2.0, pb[1] + 6.0], layer: PLATE_LABELS, group: None, locked: false, opts: Default::default() });
        }
    }
    if s.align == Align::Holes && s.strips { plates.extend(loose(STRIPS, p.pins.len(), bed, s)?); }
    if s.keys() { plates.extend(loose(KEYS, p.keys.len(), bed, s)?); }
    Ok(plates)
}
/// The layer plate numbers go on.
pub const PLATE_LABELS: usize = 28;
/// A plate's name as its page tab shows it, without where it goes in the design (the tab says that when pointed at).
pub fn tab_name(n: &str) -> String { match (n.find(" (column "), n.find(')')) { (Some(a), Some(b)) if a < b && n.starts_with("Plate ") => format!("{}{}", &n[..a], &n[b + 1..]), _ => n.into() } }
/// How the pages of joining strips are named.
pub const STRIPS: &str = "Joining strips";
/// And the pages of flat pins.
pub const KEYS: &str = "Joining pins";

fn hole(at: Pt, s: &PlateSettings, priority: i32) -> Obj { Obj { kind: Kind::Ellipse { rx: s.pin / 2.0, ry: s.pin / 2.0 }, at: [1.0, 0.0, 0.0, 1.0, at.0, at.1], layer: s.cut, group: None, locked: false, opts: crate::doc::ShapeOpts { priority, ..Default::default() } } }

/// `n` flat pins, or `n` joining strips (each with two holes as far apart as a pair of pin holes), laid out in rows.
fn loose(what: &str, n: usize, bed: (f64, f64), s: &PlateSettings) -> Result<Vec<Plate>, String> {
    let (w, h) = if what == KEYS { s.key } else { s.strip() };
    const GAP: f64 = 3.0;
    let fit = |room: f64, size: f64| ((room - 2.0 * s.margin + GAP + 1e-9) / (size + GAP)).floor().max(0.0) as usize;
    let (cols, rows) = (fit(bed.0, w), fit(bed.1, h));
    if cols * rows == 0 { return Err("The joining pieces are longer than the bed.\n\nHow to fix it: make the pins shorter, or the holes closer to the cut.".into()); }
    let pages = n.div_ceil(cols * rows);
    Ok((0..pages).map(|k| {
        let here = (n - k * cols * rows).min(cols * rows);
        let mut objs = vec![];
        for m in 0..here {
            let c = (s.margin + w / 2.0 + (m % cols) as f64 * (w + GAP), s.margin + h / 2.0 + (m / cols) as f64 * (h + GAP));
            if what == KEYS { objs.push(Obj { kind: Kind::Path { pts: s.key_shape(c, true), closed: true }, at: NO_MOVE, layer: s.cut, group: None, locked: false, opts: Default::default() }); continue; }
            let group = Some(m as u32 + 1);
            for x in [-s.pin_in, s.pin_in] { objs.push(Obj { group, ..hole((c.0 + x, c.1), s, -1) }); }
            objs.push(Obj { kind: Kind::Rect { w, h, r: 2.0 }, at: [1.0, 0.0, 0.0, 1.0, c.0, c.1], layer: s.cut, group, locked: false, opts: Default::default() });
        }
        Plate { name: if pages > 1 { format!("{what} {} of {pages}", k + 1) } else { what.into() }, objs, shift: (0.0, 0.0) }
    }).collect())
}

/// The picture, ready to be cut along its rows and columns of pixels: turned pictures, and those with pixels big
/// enough to see, are redrawn upright with fine pixels, looking exactly as they would burn.
fn ready_picture(o: &Obj, l: &Layer) -> Option<Obj> {
    let m = &o.at;
    let (pw, ph) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
    let upright = m[1].abs() + m[2].abs() < 1e-9 || m[0].abs() + m[3].abs() < 1e-9;
    if upright && (l.pic.pass_through || pw.max(ph) <= BLEED) { return Some(o.clone()); }
    let b = o.bounds();
    let step = pw.min(ph).clamp(0.05, 0.2).max(((b[2] - b[0]) * (b[3] - b[1]) / 4.0e7).sqrt());
    let g = o.grid(step, step, l.pic.negative, 60_000_000)?;
    // Darkness (bottom row first) back to lightness (top row first). Outside the picture nothing burns, negative or not.
    let px: Vec<u8> = g.dark.chunks(g.w).rev().flatten().map(|&d| if l.pic.negative { d } else { 255 - d }).collect();
    Some(Obj { kind: Kind::Image { w: g.w, h: g.h, px: Arc::new(px), adj: Default::default(), rgb: None }, at: [g.sx, 0.0, 0.0, g.sy, (b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0], layer: o.layer, group: o.group, locked: false, opts: o.opts.clone() })
}

/// The part of an upright picture inside `b`, to the next whole pixel. None when the picture is not there.
fn crop_picture(o: &Obj, b: [f64; 4]) -> Option<Obj> {
    let Kind::Image { w, h, px, adj, rgb } = &o.kind else { return None };
    let (w, h) = (*w, *h);
    let m = &o.at;
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-18 { return None; }
    let pixel = |p: Pt| { let (x, y) = (p.0 - m[4], p.1 - m[5]); ((m[3] * x - m[2] * y) / det + w as f64 / 2.0, h as f64 / 2.0 - (m[0] * y - m[1] * x) / det) };
    let (p, q) = (pixel((b[0], b[1])), pixel((b[2], b[3])));
    let span = |a: f64, b: f64, n: usize| ((a.min(b) + 1e-6).floor().max(0.0) as usize, (a.max(b) - 1e-6).ceil().clamp(0.0, n as f64) as usize);
    let ((x0, x1), (y0, y1)) = (span(p.0, q.0, w), span(p.1, q.1, h));
    if x0 >= x1 || y0 >= y1 { return None; }
    let part = |v: &[u8], n: usize| -> Arc<Vec<u8>> { Arc::new((y0..y1).flat_map(|y| &v[(y * w + x0) * n..(y * w + x1) * n]).copied().collect()) };
    let by = ((x0 + x1) as f64 / 2.0 - w as f64 / 2.0, h as f64 / 2.0 - (y0 + y1) as f64 / 2.0);
    let opts = crate::doc::ShapeOpts { measures: vec![], parts: vec![], ..o.opts.clone() };
    Some(Obj { kind: Kind::Image { w: x1 - x0, h: y1 - y0, px: part(px, 1), adj: *adj, rgb: rgb.as_ref().filter(|c| c.len() == w * h * 3).map(|c| part(c, 3)) }, at: crate::doc::mul(m, &[1.0, 0.0, 0.0, 1.0, by.0, by.1]), layer: o.layer, group: o.group, locked: false, opts })
}

/// The parts of an open line inside a closed boundary, ending exactly on it.
fn clip_open(pts: &[Pt], cell: &[Pt]) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = vec![];
    let mut cur: Vec<Pt> = vec![];
    let cb = bounds_of(cell.iter().copied());
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a.0.min(b.0) > cb[2] || a.0.max(b.0) < cb[0] || a.1.min(b.1) > cb[3] || a.1.max(b.1) < cb[1] { if cur.len() > 1 { out.push(std::mem::take(&mut cur)); } cur.clear(); continue; }
        let mut ts = vec![0.0, 1.0];
        for k in 0..cell.len() { ts.extend(meet(a, b, cell[k], cell[(k + 1) % cell.len()])); }
        ts.sort_by(f64::total_cmp);
        let at = |t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        for t in ts.windows(2).filter(|t| t[1] - t[0] > 1e-12) {
            if burnworks_job::geom::inside(cell, at((t[0] + t[1]) / 2.0)) { if cur.is_empty() { cur.push(at(t[0])); } cur.push(at(t[1])); }
            else { if cur.len() > 1 { out.push(std::mem::take(&mut cur)); } cur.clear(); }
        }
    }
    if cur.len() > 1 { out.push(cur); }
    out.retain(|v| shapeops::length(v, false) > 0.01);
    out
}
/// How far along `a` to `b` (0 to 1) it meets the line `c` to `d`.
fn meet(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let k = r.0 * s.1 - r.1 * s.0;
    if k.abs() < 1e-15 { return None; }
    let (t, u) = (((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / k, ((c.0 - a.0) * r.1 - (c.1 - a.1) * r.0) / k);
    (t > 0.0 && t < 1.0 && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some(t)
}

/// A design with no outline round it (a photo, an engraving) needs its pieces cut out.
pub fn needs_edge(objs: &[Obj]) -> bool {
    let b = box_of(objs);
    !objs.iter().any(|o| !is_picture(o) && o.outlines().iter().any(|p| p.closed && { let r = bounds_of(p.pts.iter().copied()); r[2] - r[0] >= 0.8 * (b[2] - b[0]) && r[3] - r[1] >= 0.8 * (b[3] - b[1]) }))
}
/// The layer to cut with: the one that cuts the design out, or else the first free one that burns after the pictures.
pub fn pick_cut(objs: &[Obj], layers: &[Layer], edge: bool) -> usize {
    let pic = objs.iter().filter(|o| is_picture(o)).map(|o| o.layer + 1).max().unwrap_or(0);
    let line = |o: &&Obj| !is_picture(o) && o.layer >= pic && o.layer < PLATE_LABELS && layers.get(o.layer).is_some_and(|l| l.mode == Mode::Line && l.output);
    let size = |o: &Obj| { let b = o.bounds(); (b[2] - b[0]) * (b[3] - b[1]) };
    let own = objs.iter().filter(line).max_by(|a, b| size(a).total_cmp(&size(b))).map(|o| o.layer);
    match own { Some(l) if !edge => l, _ => (pic.max(1)..PLATE_LABELS).find(|k| !objs.iter().any(|o| o.layer == *k)).unwrap_or(PLATE_LABELS - 1) }
}

impl App {
    /// Arrange > Split onto Plates, and the button in Import Check-up.
    pub(super) fn open_split(&mut self) {
        self.tray.plate_win = true;
        let d = &self.ed.doc;
        self.tray.plates.edge = needs_edge(&d.objs);
        self.tray.plates.cut = pick_cut(&d.objs, &d.layers, self.tray.plates.edge);
        self.tray.cuts = None;
        (self.tray.slots, self.tray.slot_tool, self.tray.slot_drag) = (None, false, None);
        // The whole design on screen, so every cut can be seen and dragged.
        let b = box_of(&self.ed.doc.objs);
        // The same design as last time (Undo after a split, or the window was closed): carry on from there.
        if let Some(l) = self.tray.last_split.as_ref().filter(|l| l.objs == self.ed.doc.objs) {
            (self.tray.cuts, self.tray.cuts_for, self.tray.slots) = (Some(l.cuts.clone()), b, l.slots.clone());
            (self.tray.plates.edge, self.tray.plates.cut) = (l.edge, l.cut);
        }
        if b[0] < b[2] && b[1] < b[3] { self.center = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); self.zoom = (self.view.x / ((b[2] - b[0]) * 1.15 + 20.0) as f32).min(self.view.y / ((b[3] - b[1]) * 1.15 + 20.0) as f32).clamp(0.05, 200.0); }
        if !self.tray.seen.iter().any(|s| s == "plates") { self.tray.tut = Some((6, 0)); }
    }

    /// Tools > Add Joining Pin: the split window, with clicks on the cut lines adding and removing pins.
    pub(super) fn open_join_pins(&mut self) {
        if !self.tray.plate_win { self.open_split(); }
        if self.tray.plates.align == Align::None { self.tray.plates.align = Align::BowTie; panels::save_json(FILE, &self.tray.plates); }
        self.tray.slot_tool = true;
    }
    /// What to bring back when this same design is split again.
    fn keep_split(&mut self) { if let Some(c) = self.tray.cuts.clone() { self.tray.last_split = Some(LastSplit { b: self.tray.cuts_for, objs: self.ed.doc.objs.clone(), cuts: c, slots: self.tray.slots.clone(), edge: self.tray.plates.edge, cut: self.tray.plates.cut }); } }
    /// The slots as they are now, yours or BurnWorks' own.
    fn slots_now(&self) -> Vec<Slot> { self.tray.slots.clone().or_else(|| self.tray.plate_plan.as_ref().map(|p| p.1.slots.clone())).unwrap_or_default() }

    pub(super) fn plate_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.tray.plate_win { return; }
        let bed = self.bed(s);
        let b = box_of(&self.ed.doc.objs);
        let mut open = true;
        let mut go = false;
        let mut tut = false;
        // New cut lines when opened, or when the design changed size.
        let mut even = self.tray.cuts.is_none() || self.tray.cuts_for != b;
        let mut msg = None;
        if even { match cut_lines(b, bed, &self.tray.plates) { Ok(c) if b[0] <= b[2] => self.tray.cuts = Some(c), Ok(_) => self.tray.cuts = None, Err(e) => { self.tray.cuts = None; msg = Some(e); } } self.tray.cuts_for = b; even = false; }
        let name = |k: usize| self.ed.doc.layers.get(k).map(|l| format!("{k:02}  {} {:.0}%, {:.0} mm/min, x{}", mode_name(l.mode), l.power.percent(), l.speed, l.passes)).unwrap_or_default();
        let last_pic = self.ed.doc.objs.iter().filter(|o| is_picture(o)).map(|o| o.layer).max();
        let warn = Color32::from_rgb(255, 190, 60);
        let before = self.tray.plates;
        let pairs = self.tray.plate_plan.as_ref().map(|p| p.1.slots.len());
        let lost: Vec<&str> = self.tray.plate_plan.as_ref().map(|p| p.1.bad.iter().map(|b| b.1).collect()).unwrap_or_default();
        let sizes = self.tray.cuts.as_ref().map(|c| (c.0.len(), c.1.len()));
        if self.tray.slot_tool && ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.tray.slot_tool = false; }
        egui::Window::new("Split onto Plates").fits(ctx, super::feel::title_id("Split onto Plates")).open(&mut open).default_width(420.0).default_pos(ctx.content_rect().right_top() + Vec2::new(-450.0, 60.0)).show(ctx, |ui| {
            let p = &mut self.tray.plates;
            ui.label(format!("Bed: {:.0} × {:.0} mm.", bed.0, bed.1));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut p.own_sheet, "My sheets are smaller:").on_hover_text("Tick this if your material is smaller than the bed, so each piece fits on a sheet.");
                crate::ui::feel::num_on(ui, p.own_sheet, egui::DragValue::new(&mut p.sheet.0).range(30.0..=5000.0).prefix("Width ").len_unit());
                crate::ui::feel::num_on(ui, p.own_sheet, egui::DragValue::new(&mut p.sheet.1).range(30.0..=5000.0).prefix("Height ").len_unit());
            });
            if b[0] <= b[2] { ui.label(format!("This page's design: {:.0} × {:.0} mm.", b[2] - b[0], b[3] - b[1])); } else { ui.label("There is nothing on this page to split."); }
            if let Some((xs, ys)) = &mut self.tray.cuts {
                let n = (xs.len() - 1) * (ys.len() - 1);
                if n == 1 { ui.label("It already fits in one piece."); } else {
                    ui.label(format!("It will be split into {} × {} = {n} plates, each on its own page.", xs.len() - 1, ys.len() - 1));
                    ui.weak("The orange lines on the design are the cuts. Drag them, or type where they go:");
                }
                let (nx, ny) = (xs.len(), ys.len());
                for (k, x) in xs.iter_mut().enumerate().take(nx - 1).skip(1) { crate::ui::feel::num(ui, egui::DragValue::new(x).range(b[0] + 5.0..=b[2] - 5.0).speed(0.5).prefix(format!("Up-down cut {k} at X ")).len_unit()); }
                for (k, y) in ys.iter_mut().enumerate().take(ny - 1).skip(1) { crate::ui::feel::num(ui, egui::DragValue::new(y).range(b[1] + 5.0..=b[3] - 5.0).speed(0.5).prefix(format!("Across cut {k} at Y ")).len_unit()); }
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Joint");
                ui.radio_value(&mut p.joint, Joint::Puzzle, "Puzzle").on_hover_text("Rounded tabs all along the cut, like a jigsaw puzzle. They lock together and give the most edge to glue.");
                ui.radio_value(&mut p.joint, Joint::Dovetail, "Dovetail").on_hover_text("One or two wedge-shaped tabs that lock together. Best for foam.");
                ui.radio_value(&mut p.joint, Joint::Straight, "Straight").on_hover_text("A plain cut. Add pins below to line the pieces up.");
            });
            crate::ui::feel::num_on(ui, p.joint != Joint::Straight, egui::DragValue::new(&mut p.tail).range(4.0..=60.0).prefix("Tab size ").len_unit());
            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.margin).range(0.0..=50.0).prefix("Margin from the edge ").len_unit());
            ui.checkbox(&mut p.edge, "Cut round each piece").on_hover_text("For a photo or an engraving with no outline of its own: each piece is cut out, joints included. Leave it off when the design already has its own outline, or that outline is cut twice.");
            if !p.edge && last_pic.is_some() && needs_edge(&self.ed.doc.objs) { ui.label(RichText::new("The picture has no outline round it, so its pieces will be burned but not cut out.").color(warn)); }
            ui.separator();
            ui.label(RichText::new("Line the pieces up").strong());
            ui.horizontal_wrapped(|ui| {
                ui.label("Pins");
                ui.radio_value(&mut p.align, Align::None, "None");
                ui.radio_value(&mut p.align, Align::BowTie, "Bow-tie").on_hover_text("Slots across the cut, half in each piece. Lay the pieces side by side and drop a bow-tie shaped pin, cut from scrap, into each slot. It lines them up and stops them pulling apart.");
                ui.radio_value(&mut p.align, Align::Pin, "Straight pin").on_hover_text("The same with a plain bar: it lines the pieces up, and the glue holds them.");
                ui.radio_value(&mut p.align, Align::Holes, "Holes").on_hover_text("Holes right through both sides of the cut, for dowels, with strips that go behind the pieces.");
            });
            if p.align != Align::None {
                ui.indent("pins", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if p.align == Align::Holes {
                            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.pin).range(0.5..=20.0).speed(0.05).prefix("Hole size ").len_unit()).on_hover_text("Your dowel's diameter. The laser burns away a little more, so cut one test hole first and make this smaller if the dowel is loose.");
                            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.pin_in).range(2.0..=60.0).speed(0.1).prefix("From the cut ").len_unit()).on_hover_text("From the cut to the middle of each hole.");
                        } else {
                            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.key.0).range(8.0..=120.0).speed(0.2).prefix("Pin length ").len_unit()).on_hover_text("Across the cut: half of it lies in each piece.");
                            crate::ui::feel::num(ui, egui::DragValue::new(&mut p.key.1).range(3.0..=60.0).speed(0.1).prefix("Width ").len_unit());
                        }
                    });
                    if p.align == Align::Holes { ui.checkbox(&mut p.strips, "Joining strips").on_hover_text("Adds a page of small strips with the same two holes. Put one behind each pair of holes, across the cut, with dowels through both."); }
                    else { ui.weak("The pins get a page of their own: cut it from scrap of the same thickness."); }
                    match pairs { Some(0) if self.tray.slots.is_some() => { ui.label(RichText::new("No pins yet. Click on the orange cut lines to add them.").color(warn)); } Some(0) => { ui.label(RichText::new(if p.align != Align::Holes && p.joint != Joint::Straight { "No room for pins between the tabs. The tabs line the pieces up already; for pins, choose a Straight joint or make them smaller." } else { "No room for them along the cuts. Make them smaller, or move the cut lines." }).color(warn)); } Some(n) => { ui.label(format!("{n} {}, shown on the design.", if p.align == Align::Holes { if n == 1 { "pair of holes" } else { "pairs of holes" } } else if n == 1 { "pin" } else { "pins" })); } None => {} }
                    if !lost.is_empty() { ui.label(RichText::new(format!("{} shown in red will be left out: {}. Drag it somewhere else, or click it to remove it.", lost.len(), lost[0])).color(warn)); }
                    ui.horizontal_wrapped(|ui| {
                        ui.toggle_value(&mut self.tray.slot_tool, "Add or remove by hand").on_hover_text("Then click on an orange cut line to add a pin there, or click a pin to remove it. Drag a pin along its cut to move it (this works any time). Both pieces always get matching halves.");
                        if self.tray.slots.is_some() && ui.button("Place them for me").on_hover_text("Forget the changes and let BurnWorks place them again").clicked() { self.tray.slots = None; }
                    });
                    if self.tray.slot_tool { ui.weak("Click a cut line to add one, click one to remove it, drag one to move it. Escape stops."); }
                });
            }            if p.edge || p.align != Align::None {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Cut them with layer");
                    egui::ComboBox::from_id_salt("plate cut layer").selected_text(name(p.cut)).width(230.0).show_ui(ui, |ui| for k in 0..PLATE_LABELS { ui.selectable_value(&mut p.cut, k, name(k)); });
                });
                ui.weak("For a tight fit, set that layer's Kerf Offset to half the width your laser burns away (often about 0.05 to 0.1 mm).");
                if last_pic.is_some_and(|l| p.cut <= l) { ui.label(RichText::new("This layer burns before the picture, so the pieces could move before they are finished. Choose a later layer.").color(warn)); }
            }
            ui.checkbox(&mut p.ticks, "Alignment ticks across each cut").on_hover_text("Short lines burned across every cut at low power (layer 28), half on each piece. Line up the two halves when you join the pieces.");
            if p.joint == Joint::Straight && !p.ticks && p.align == Align::None { ui.label(RichText::new("Straight edges can slide: pins or ticks keep the pieces in line.").color(warn)); }
            ui.checkbox(&mut p.numbers, "Plate numbers (\"1/2\", \"2/2\") on each piece").on_hover_text("Burned on the front of each piece at low power (layer 28).");
            ui.separator();
            let n = self.tray.cuts.as_ref().map_or(1, |c| (c.0.len() - 1) * (c.1.len() - 1));
            ui.horizontal(|ui| { if ui.add_enabled(n > 1, egui::Button::new(RichText::new("Split").strong())).clicked() { go = true; } if ui.button("Even out the cuts").clicked() { even = true; } if ui.button("Tutorial").clicked() { tut = true; } });
            ui.weak("Undo (Ctrl+Z) puts the design back in one piece.");
            if let Some(e) = &msg { ui.label(RichText::new(e).color(RED)); }
        });
        let p = self.tray.plates;
        if (p.joint, p.tail, p.margin, p.own_sheet, p.sheet) != (before.joint, before.tail, before.margin, before.own_sheet, before.sheet) { even = true; }
        if p != before { panels::save_json(FILE, &p); }
        if even { if let Ok(c) = cut_lines(b, bed, &p) { self.tray.cuts = Some(c); } }
        if tut { self.tray.tut = Some((6, 0)); }
        // With more or fewer cuts than before, the slots you placed no longer belong to a cut.
        if sizes.is_some() && self.tray.cuts.as_ref().map(|c| (c.0.len(), c.1.len())) != sizes { self.tray.slots = None; }
        if p.align == Align::None { self.tray.slot_tool = false; }
        if self.tray.slot_tool && self.tray.cuts.as_ref().is_some_and(|c| c.0.len() * c.1.len() <= 4) {
            self.tray.slot_tool = false;
            self.message = Some("This design fits on one plate, so there is no cut to put a pin on.\n\nHow to fix it: if your material is smaller than the design, tick \"My sheets are smaller\" in the Split onto Plates window and type its size.".into());
        }
        // What is shown on the design: worked out again only when something changed, and not while a cut is dragged.
        if self.tray.cut_drag.is_none() && self.tray.slot_drag.is_none() {
            let key = (b, self.ed.doc.objs.len(), self.tray.cuts.clone(), p, self.tray.slots.clone());
            if self.tray.plate_plan.as_ref().is_none_or(|(k, _)| *k != key) { self.tray.plate_plan = self.tray.cuts.clone().filter(|c| c.0.len() * c.1.len() > 4).and_then(|c| plan_with(&self.ed.doc.objs, bed, &p, Some(c), self.tray.slots.as_deref()).ok()).map(|v| (key, v)); }
        }
        if go { self.split_now(bed); }
        if !open { self.keep_split(); self.tray.plate_win = false; self.tray.cuts = None; self.tray.plate_plan = None; (self.tray.slots, self.tray.slot_tool, self.tray.slot_drag) = (None, false, None); }
    }

    /// Split was pressed.
    pub(super) fn split_now(&mut self, bed: (f64, f64)) {
        let p = self.tray.plates;
        let pl = match split_with(&self.ed.doc.objs, &self.ed.doc.layers, bed, &p, self.tray.cuts.clone(), self.tray.slots.as_deref()) { Ok(pl) => pl, Err(e) => { self.message = Some(e); return; } };
        let new_cut = (p.edge || p.align != Align::None) && !self.ed.doc.objs.iter().chain(self.ed.doc.pages.iter().flat_map(|g| &g.objs)).any(|o| o.layer == p.cut);
        let n = pl.iter().filter(|p| p.name.starts_with("Plate ")).count();
        let extra = pl.len() > n;
        self.keep_split();
        let by_hand = self.tray.slots.take().is_some();
        let lost = self.tray.plate_plan.as_ref().map_or(0, |p| p.1.bad.len());
        (self.tray.slot_tool, self.tray.slot_drag) = (false, None);
        self.ed.replace_page_with(pl.into_iter().map(|p| (p.name, p.objs)).collect());
        if p.numbers || p.ticks { let l = &mut self.ed.doc.layers[PLATE_LABELS]; l.name = "Plate marks".into(); l.mode = Mode::Line; l.output = true; l.speed = 3000.0; l.power = Power::saturating(10.0); }
        if new_cut { let l = &mut self.ed.doc.layers[p.cut]; l.mode = Mode::Line; l.output = true; }
        (self.tray.plate_win, self.tray.cuts, self.tray.plate_plan) = (false, None, None);
        self.fitted = false; // the pieces are on the bed
        let mut m = format!("Split into {n} plates. Each is a page: cut Plate 1, then pick the next plate in the page tabs above the design. A plate gets a tick in its name after it has been cut.");
        if extra { m.push_str(if p.align == Align::Holes { "\n\nThe last page has the joining strips. Pin one behind each pair of holes, across the cut." } else { "\n\nThe last page has the joining pins: cut it from scrap of the same thickness. Lay the pieces side by side, drop a pin into each slot, and glue." }); }
        else if p.keys() && !by_hand { m.push_str("\n\nThere was no room for pins along the cuts, so none were added. To get them, undo, then make them smaller or choose a Straight joint."); }
        if lost > 0 { m.push_str(&format!("\n\n{lost} of your pins did not fit and were left out. To move them, undo and open Split onto Plates again.")); }
        if new_cut { m.push_str(&format!("\n\nThe pieces are cut with layer {:02}, which was not in use. Set its speed, power and passes for your material before you start.", p.cut)); }
        self.message = Some(m);
    }

    /// Where a design too big for the bed (or for your sheets) will be split: the same lines the Split onto Plates window
    /// starts with, shown faintly while you draw. None when it fits.
    pub(super) fn guide_lines(&mut self, bed: (f64, f64)) -> Option<(Vec<f64>, Vec<f64>)> {
        if !self.prefs.split_guides || self.tray.plate_win { return None; }
        let n = self.ed.doc.objs.len();
        if self.tray.guide.is_none_or(|g| g.1 != n || g.0.elapsed().as_millis() > 400) { self.tray.guide = Some((std::time::Instant::now(), n, box_of(&self.ed.doc.objs))); }
        let b = self.tray.guide?.2;
        let room = self.tray.plates.room(bed);
        if b[0] > b[2] || (b[2] - b[0] <= room.0 + 0.01 && b[3] - b[1] <= room.1 + 0.01) { return None; }
        if let Some(l) = self.tray.last_split.as_ref().filter(|l| l.b == b) { return Some(l.cuts.clone()); }
        cut_lines(b, bed, &self.tray.plates).ok()
    }
    pub(super) fn split_guides(&mut self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2, bed: (f64, f64)) {
        let Some((xs, ys)) = self.guide_lines(bed) else { return };
        let (x1, y1) = (xs[xs.len() - 1], ys[ys.len() - 1]);
        // A dark edge, so they show on a busy photo too.
        let (st, edge) = (Stroke::new(1.5, Color32::from_rgba_unmultiplied(255, 150, 40, 190)), Stroke::new(4.0, Color32::from_black_alpha(120)));
        for &x in &xs[1..xs.len() - 1] { pa.line_segment([to((x, ys[0])), to((x, y1))], edge); pa.add(egui::Shape::dashed_line(&[to((x, ys[0])), to((x, y1))], st, 8.0, 5.0)); }
        for &y in &ys[1..ys.len() - 1] { pa.line_segment([to((xs[0], y)), to((x1, y))], edge); pa.add(egui::Shape::dashed_line(&[to((xs[0], y)), to((x1, y))], st, 8.0, 5.0)); }
        let at = to((xs[0], y1)) - Vec2::new(0.0, 6.0);
        let at = Pos2::new(at.x.max(pa.clip_rect().left() + 40.0), at.y.max(pa.clip_rect().top() + 48.0));
        let g = pa.layout_no_wrap(format!("Too big for one plate: the dashed lines show the {} pieces (Arrange > Split onto Plates)", (xs.len() - 1) * (ys.len() - 1)), FontId::proportional(13.0), Color32::from_rgb(255, 170, 70));
        let r = Rect::from_min_size(at - Vec2::new(0.0, g.size().y + 4.0), g.size() + Vec2::new(8.0, 4.0));
        pa.rect_filled(r, CornerRadius::same(3), Color32::from_black_alpha(190));
        pa.galley(r.min + Vec2::new(4.0, 2.0), g, Color32::WHITE);
    }

    /// Draws the planned cuts over the design (a picture would hide them otherwise).
    pub(super) fn plate_cuts_on_canvas(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        if !self.tray.plate_win { return; }
        let Some((xs, ys)) = &self.tray.cuts else { return };
        let b = self.tray.cuts_for;
        let orange = Color32::from_rgb(255, 150, 40);
        let st = Stroke::new(2.0, orange);
        for &x in &xs[1..xs.len() - 1] { pa.add(egui::Shape::dashed_line(&[to((x, b[1] - 5.0)), to((x, b[3] + 5.0))], st, 8.0, 5.0)); }
        for &y in &ys[1..ys.len() - 1] { pa.add(egui::Shape::dashed_line(&[to((b[0] - 5.0, y)), to((b[2] + 5.0, y))], st, 8.0, 5.0)); }
        if let Some((_, p)) = self.tray.plate_plan.as_ref().filter(|_| self.tray.cut_drag.is_none()) {
            for l in p.seams() { pa.add(egui::Shape::line(l.iter().map(|q| to(*q)).collect(), st)); }
            let s = &self.tray.plates;
            if s.align == Align::None { return; }
            let draw = |q: &Slot, col: Color32| {
                if s.align == Align::Holes { let (a, c) = p.pair(q, s); pa.line_segment([to(a), to(c)], Stroke::new(1.0, col)); }
                for o in p.outlines(q, s) { pa.add(egui::Shape::closed_line(o.iter().map(|q| to(*q)).collect(), Stroke::new(2.0, col))); }
            };
            let all = self.slots_now();
            let moving = self.tray.slot_drag.map(|d| d.0);
            for (i, q) in all.iter().enumerate() {
                let no = if moving == Some(i) { p.why_not(q, &without(&all, i), s).is_some() } else { p.bad.iter().any(|b| b.0 == *q) };
                if q.k > 0 && q.k + 1 < if q.up { p.xs.len() } else { p.ys.len() } { draw(q, if no { RED } else { orange }); }
            }
            // Where a click would put one.
            if self.tray.slot_tool && moving.is_none() {
                let near = 12.0 / self.zoom as f64;
                if !all.iter().any(|q| on_slot(p, q, s, self.mouse, near / 3.0)) { if let Some(q) = cut_near(p, self.mouse, near) { draw(&q, if p.why_not(&q, &all, s).is_some() { RED } else { Color32::WHITE }); } }
            }
        }
    }

    /// Drag a pin along its cut; with "Add or remove by hand" on, click to add or remove one. True when it was used.
    fn slots_input(&mut self, resp: &egui::Response, from: &dyn Fn(Pos2) -> Pt, near: f64) -> bool {
        let s = self.tray.plates;
        if s.align == Align::None || self.tray.cut_drag.is_some() { return false; }
        let all = self.slots_now();
        let Some((_, p)) = self.tray.plate_plan.as_ref() else { return false };
        let refused = |why: &str| Some(format!("A pin does not fit there: {why}.\n\nHow to fix it: choose another place on the cut, or make the pins smaller."));
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(m) = resp.ctx.input(|i| i.pointer.press_origin()).map(from) {
                if let Some(i) = all.iter().rposition(|q| on_slot(p, q, &s, m, near / 2.0)) { self.tray.slot_drag = Some((i, all[i])); self.tray.slots = Some(all); return true; }
            }
        }
        if let Some((i, was)) = self.tray.slot_drag {
            let Some(q) = all.get(i).copied() else { self.tray.slot_drag = None; return false };
            let mut q = q;
            if let Some(m) = resp.interact_pointer_pos().map(from) { q.t = if q.up { m.1.clamp(p.ys[0], *p.ys.last().unwrap()) } else { m.0.clamp(p.xs[0], *p.xs.last().unwrap()) }; }
            if resp.drag_stopped() || !resp.ctx.input(|i| i.pointer.primary_down()) {
                if let Some(e) = p.why_not(&q, &without(&all, i), &s) { self.message = refused(e); q = was; }
                self.tray.slot_drag = None;
            }
            if let Some(v) = self.tray.slots.as_mut() { v[i] = q; }
            return true;
        }
        if self.tray.slot_tool && resp.clicked() {
            let Some(m) = resp.interact_pointer_pos().map(from) else { return true };
            let mut all = all;
            if let Some(i) = all.iter().rposition(|q| on_slot(p, q, &s, m, near / 2.0)) { all.remove(i); self.tray.slots = Some(all); }
            else if let Some(q) = cut_near(p, m, near * 1.5) { match p.why_not(&q, &all, &s) { None => { all.push(q); self.tray.slots = Some(all); } Some(e) => self.message = refused(e) } }
            else { self.message = Some("Click on one of the orange cut lines to add a pin there, or on a pin to remove it.".into()); }
            return true;
        }
        false
    }

    /// Lets you drag the planned cuts. Returns true while one is being dragged.
    pub(super) fn plate_cuts_drag(&mut self, resp: &egui::Response, from: &dyn Fn(Pos2) -> Pt, near: f64) -> bool {
        if !self.tray.plate_win { return false; }
        if self.slots_input(resp, from, near) { return true; }
        let Some((xs, ys)) = self.tray.cuts.clone() else { return false };
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(m) = resp.interact_pointer_pos().map(from) {
                let hit_x = (1..xs.len().saturating_sub(1)).find(|&k| (m.0 - xs[k]).abs() < near * 1.5);
                let hit_y = (1..ys.len().saturating_sub(1)).find(|&k| (m.1 - ys[k]).abs() < near * 1.5);
                self.tray.cut_drag = hit_x.map(|k| (true, k)).or(hit_y.map(|k| (false, k)));
            }
        }
        let Some((up, k)) = self.tray.cut_drag else { return self.tray.slot_tool };
        if let (Some(m), Some((xs, ys))) = (resp.interact_pointer_pos().map(from), self.tray.cuts.as_mut()) {
            if up { let lo = xs[k - 1] + 5.0; let hi = xs[k + 1] - 5.0; xs[k] = m.0.clamp(lo, hi.max(lo)); } else { let lo = ys[k - 1] + 5.0; let hi = ys[k + 1] - 5.0; ys[k] = m.1.clamp(lo, hi.max(lo)); }
        }
        if resp.drag_stopped() { self.tray.cut_drag = None; }
        true
    }
}
