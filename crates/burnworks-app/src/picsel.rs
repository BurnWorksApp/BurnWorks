//! Picture selections: pick part of a picture with the Magic Wand (similar shades that touch) or a Lasso (a
//! freehand or straight-sided outline), then erase it, keep only it, flip it, or turn its edge into a cut line.
//!
//! A selection is a mask over the picture's own pixels (top row first, like the picture). Erasing makes pixels
//! white, and white is never burned. Every change to a picture goes through the editor's undo.

use crate::doc::{ap, Editor, Kind, Mat, Obj};
use burnworks_core::checker::Pt;
use burnworks_job::picture::simplify_closed;
use std::sync::Arc;

/// How a new pick combines with the selection already there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Combine { Replace, Add, Subtract }

/// Which pixels of a `w` x `h` picture are selected (top row first).
#[derive(Clone, PartialEq, Debug)]
pub struct Mask { pub w: usize, pub h: usize, pub on: Vec<bool> }

impl Mask {
    pub fn new(w: usize, h: usize) -> Mask { Mask { w, h, on: vec![false; w * h] } }
    pub fn count(&self) -> usize { self.on.iter().filter(|v| **v).count() }
    pub fn is_empty(&self) -> bool { !self.on.iter().any(|v| *v) }
    pub fn get(&self, x: i64, y: i64) -> bool { x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.on[y as usize * self.w + x as usize] }
    /// The smallest box round the selected pixels: (left, top, right, bottom), inclusive.
    pub fn bbox(&self) -> Option<(usize, usize, usize, usize)> {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..self.h {
            let row = &self.on[y * self.w..(y + 1) * self.w];
            let Some(a) = row.iter().position(|v| *v) else { continue };
            let b = row.iter().rposition(|v| *v).unwrap_or(a);
            x0 = x0.min(a); x1 = x1.max(b); y0 = y0.min(y); y1 = y;
        }
        (x0 != usize::MAX).then_some((x0, y0, x1, y1))
    }
    pub fn invert(&mut self) { for v in &mut self.on { *v = !*v; } }
    /// Puts `new` into this selection: instead of it, added to it, or taken away from it.
    pub fn combine(&mut self, new: &Mask, how: Combine) {
        if new.w != self.w || new.h != self.h { if how != Combine::Subtract { *self = new.clone(); } return; }
        match how {
            Combine::Replace => self.on.copy_from_slice(&new.on),
            Combine::Add => for (a, b) in self.on.iter_mut().zip(&new.on) { *a |= *b; },
            Combine::Subtract => for (a, b) in self.on.iter_mut().zip(&new.on) { *a &= !*b; },
        }
    }
}

/// Magic Wand: the pixels whose shade is within `tol` (0 to 100: 0 only the very same shade, 100 every shade) of the
/// clicked pixel. `contiguous`: only those joined to it side by side; otherwise every such pixel in the picture.
/// Works row by row with its own list of places still to look at (no recursion), so huge pictures are fine.
pub fn wand(px: &[u8], w: usize, h: usize, seed: (usize, usize), tol: f64, contiguous: bool) -> Mask {
    let mut m = Mask::new(w, h);
    if px.len() != w * h || seed.0 >= w || seed.1 >= h { return m; }
    let reach = (tol.clamp(0.0, 100.0) * 2.55).round() as i32;
    let s = px[seed.1 * w + seed.0] as i32;
    let ok: [bool; 256] = std::array::from_fn(|v| (v as i32 - s).abs() <= reach);
    if !contiguous {
        for (o, p) in m.on.iter_mut().zip(px) { *o = ok[*p as usize]; }
        return m;
    }
    let on = &mut m.on;
    let mut todo: Vec<(usize, usize)> = vec![seed];
    while let Some((x, y)) = todo.pop() {
        let row = y * w;
        if on[row + x] || !ok[px[row + x] as usize] { continue; }
        // Widen to the whole run of matching pixels on this row.
        let (mut l, mut r) = (x, x);
        while l > 0 && !on[row + l - 1] && ok[px[row + l - 1] as usize] { l -= 1; }
        while r + 1 < w && !on[row + r + 1] && ok[px[row + r + 1] as usize] { r += 1; }
        for v in &mut on[row + l..=row + r] { *v = true; }
        // One place to look per run of matching pixels just above and just below.
        for ny in [y.wrapping_sub(1), y + 1] {
            if ny >= h { continue; }
            let nrow = ny * w;
            let mut inrun = false;
            for i in l..=r {
                let good = !on[nrow + i] && ok[px[nrow + i] as usize];
                if good && !inrun { todo.push((i, ny)); }
                inrun = good;
            }
        }
    }
    m
}

/// Lasso: the pixels whose centres lie inside the closed outline `poly`, given in pixel units (x right, y down; the
/// picture's top-left corner is 0,0). Where the outline crosses itself, any part it goes round counts as inside.
pub fn lasso(poly: &[(f64, f64)], w: usize, h: usize) -> Mask {
    let mut m = Mask::new(w, h);
    let n = poly.len();
    if n < 3 || poly.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) { return m; }
    let top = poly.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let bot = poly.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let y0 = (top - 0.5).ceil().max(0.0) as usize;
    let y1 = ((bot - 0.5).floor().min(h as f64 - 1.0)).max(-1.0);
    if y1 < 0.0 { return m; }
    let mut xs: Vec<(f64, i32)> = vec![];
    for y in y0..=y1 as usize {
        let yc = y as f64 + 0.5;
        xs.clear();
        for k in 0..n {
            let (a, b) = (poly[k], poly[(k + 1) % n]);
            if (a.1 <= yc) != (b.1 <= yc) { xs.push((a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0), if b.1 > a.1 { 1 } else { -1 })); }
        }
        xs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut wind = 0;
        for k in 0..xs.len() {
            wind += xs[k].1;
            if wind == 0 || k + 1 >= xs.len() { continue; }
            // Pixels whose centre x + 0.5 lies from this crossing up to the next.
            let a = (xs[k].0 - 0.5).ceil().max(0.0);
            let b = ((xs[k + 1].0 - 0.5).ceil()).min(w as f64);
            if b > a { for v in &mut m.on[y * w + a as usize..y * w + b as usize] { *v = true; } }
        }
    }
    m
}

/// Edge strength of every pixel, 0 (flat) to about 1 (a sharp black-to-white edge): the Sobel slope of a lightly
/// smoothed copy, so film grain and JPEG specks do not count as edges.
pub fn edges(px: &[u8], w: usize, h: usize) -> Vec<f32> {
    if w == 0 || h == 0 || px.len() != w * h { return vec![]; }
    let f: Vec<f32> = px.iter().map(|&v| v as f32 / 255.0).collect();
    let f = burnworks_job::picture::blur(&f, w, h, 1);
    let at = |x: usize, y: usize| f[y * w + x];
    let mut e = vec![0f32; w * h];
    for y in 0..h {
        let (u, d) = (y.saturating_sub(1), (y + 1).min(h - 1));
        for x in 0..w {
            let (l, r) = (x.saturating_sub(1), (x + 1).min(w - 1));
            let gx = (at(r, u) + 2.0 * at(r, y) + at(r, d)) - (at(l, u) + 2.0 * at(l, y) + at(l, d));
            let gy = (at(l, d) + 2.0 * at(x, d) + at(r, d)) - (at(l, u) + 2.0 * at(x, u) + at(r, u));
            e[y * w + x] = gx.hypot(gy) / 4.0;
        }
    }
    e
}

/// Weaker edges than this are not snapped to (a faint texture is not an outline).
pub const MAGNET_MIN: f32 = 0.06;

/// Magnet: the strongest edge pixel within `reach` pixels of `p` (pixel units), nearer ones preferred; `p` itself
/// when there is no edge that close. Returns the middle of the chosen pixel.
pub fn snap(e: &[f32], w: usize, h: usize, p: (f64, f64), reach: f64) -> (f64, f64) {
    if e.len() != w * h || w == 0 || h == 0 || !p.0.is_finite() || !p.1.is_finite() { return p; }
    let r = reach.clamp(1.0, 100.0);
    let (x0, x1) = ((p.0 - r).floor().max(0.0) as usize, ((p.0 + r).ceil() as usize).min(w - 1));
    let (y0, y1) = ((p.1 - r).floor().max(0.0) as usize, ((p.1 + r).ceil() as usize).min(h - 1));
    if p.0 - r > w as f64 || p.1 - r > h as f64 || p.0 + r < 0.0 || p.1 + r < 0.0 { return p; }
    let mut best: Option<(f32, (f64, f64))> = None;
    for y in y0..=y1 { for x in x0..=x1 {
        let c = (x as f64 + 0.5, y as f64 + 0.5);
        let d = (c.0 - p.0).hypot(c.1 - p.1);
        let v = e[y * w + x];
        if d > r || v < MAGNET_MIN { continue; }
        // Up to half the strength is given up for being at the edge of the reach.
        let score = v * (1.0 - 0.5 * (d / r) as f32);
        if best.is_none_or(|b| score > b.0) { best = Some((score, c)); }
    } }
    best.map_or(p, |b| b.1)
}

/// The edge of the selection as closed outlines along pixel edges, in pixel units (x right, y down), each simplified
/// so it strays at most `tol` pixels from the true edge. Holes come out as their own outlines. Outlines enclosing
/// less than `min_area` square pixels are left out.
pub fn outline(m: &Mask, tol: f64, min_area: f64) -> Vec<Vec<(f64, f64)>> {
    let Some((bx0, by0, bx1, by1)) = m.bbox() else { return vec![] };
    let (gw, gh) = (bx1 - bx0 + 1, by1 - by0 + 1);
    let inside = |x: i64, y: i64| m.get(x + bx0 as i64, y + by0 as i64);
    // Each pixel edge used once: across edges (x, y)-(x+1, y) and upright edges (x, y)-(x, y+1), within the box.
    let mut across = vec![false; gw * (gh + 1)];
    let mut upright = vec![false; (gw + 1) * gh];
    // Directions (y down): east, south, west, north. Walking with the selection on the right-hand side.
    const D: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    // The pixels on the right and left of the edge leaving vertex (x, y) in direction d.
    let sides = |x: i64, y: i64, d: usize| -> ((i64, i64), (i64, i64)) {
        match d { 0 => ((x, y), (x, y - 1)), 1 => ((x - 1, y), (x, y)), 2 => ((x - 1, y - 1), (x - 1, y)), _ => ((x, y - 1), (x - 1, y - 1)) }
    };
    let edge = |x: i64, y: i64, d: usize| -> (bool, usize) {
        match d { 0 => (true, y as usize * gw + x as usize), 2 => (true, y as usize * gw + x as usize - 1), 1 => (false, y as usize * (gw + 1) + x as usize), _ => (false, (y as usize - 1) * (gw + 1) + x as usize) }
    };
    let valid = |x: i64, y: i64, d: usize| { let (r, l) = sides(x, y, d); inside(r.0, r.1) && !inside(l.0, l.1) };
    let mut out = vec![];
    for sy in 0..=gh as i64 {
        for sx in 0..gw as i64 {
            if across[sy as usize * gw + sx as usize] || !valid(sx, sy, 0) { continue; }
            let mut ring: Vec<(f64, f64)> = vec![];
            let (mut x, mut y, mut d) = (sx, sy, 0usize);
            // Every edge is walked at most once, so this many steps always closes the outline.
            for _ in 0..across.len() + upright.len() {
                let (a, k) = edge(x, y, d);
                if a { across[k] = true; } else { upright[k] = true; }
                x += D[d].0; y += D[d].1;
                // Turn right first, so pixels that only touch at a corner get outlines of their own.
                let nd = [(d + 1) % 4, d, (d + 3) % 4].into_iter().find(|&nd| valid(x, y, nd)).unwrap_or((d + 2) % 4);
                if nd != d { ring.push(((x + bx0 as i64) as f64, (y + by0 as i64) as f64)); }
                d = nd;
                if x == sx && y == sy && d == 0 { break; }
            }
            if ring.len() < 3 { continue; }
            let area = (0..ring.len()).map(|i| { let (a, b) = (ring[i], ring[(i + 1) % ring.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>().abs() / 2.0;
            if area < min_area { continue; }
            // Simplified outlines are cut lines: each corner is cut back by half a pixel first, so pixel stair-steps
            // become smooth slopes instead of a jagged edge (straight sides stay straight).
            let ring = if tol > 0.0 { cut_corners(&ring, 0.5) } else { ring };
            let s = simplify_closed(&ring, tol);
            if s.len() >= 3 { out.push(s); }
        }
    }
    out
}

/// Each corner of a closed outline replaced by two points `cut` back along its sides (at most half of each side).
fn cut_corners(r: &[(f64, f64)], cut: f64) -> Vec<(f64, f64)> {
    let n = r.len();
    let mut v = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
        let toward = |p: (f64, f64)| { let l = (p.0 - b.0).hypot(p.1 - b.1); let t = if l > 0.0 { cut.min(l / 2.0) / l } else { 0.0 }; (b.0 + (p.0 - b.0) * t, b.1 + (p.1 - b.1) * t) };
        v.push(toward(a));
        v.push(toward(c));
    }
    v.dedup_by(|p, q| (p.0 - q.0).abs() < 1e-12 && (p.1 - q.1).abs() < 1e-12);
    v
}

/// A bed point in the picture's pixel units (x right, y down, top-left corner 0,0). None if the picture is squashed flat.
pub fn to_pixels(at: &Mat, w: usize, h: usize, p: Pt) -> Option<(f64, f64)> {
    let det = at[0] * at[3] - at[1] * at[2];
    if det.abs() < 1e-12 { return None; }
    let (dx, dy) = (p.0 - at[4], p.1 - at[5]);
    let (lx, ly) = ((at[3] * dx - at[2] * dy) / det, (at[0] * dy - at[1] * dx) / det);
    Some((lx + w as f64 / 2.0, h as f64 / 2.0 - ly))
}
/// A point in pixel units in the picture's own units (centred, y up), as picture shapes use.
pub fn pixel_local(w: usize, h: usize, q: (f64, f64)) -> Pt { (q.0 - w as f64 / 2.0, h as f64 / 2.0 - q.1) }
/// A point in pixel units on the bed.
pub fn pixel_to_bed(at: &Mat, w: usize, h: usize, q: (f64, f64)) -> Pt { ap(at, pixel_local(w, h, q)) }

/// The picture with the selected pixels white.
pub fn erased(px: &[u8], m: &Mask) -> Vec<u8> { px.iter().zip(&m.on).map(|(p, s)| if *s { 255 } else { *p }).collect() }
/// The picture trimmed to the box round the selection, with everything outside the selection white:
/// (pixels, width, height, left, top).
pub fn kept(px: &[u8], m: &Mask) -> Option<(Vec<u8>, usize, usize, usize, usize)> {
    let (x0, y0, x1, y1) = m.bbox()?;
    let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut v = Vec::with_capacity(cw * ch);
    for y in y0..=y1 { for x in x0..=x1 { let i = y * m.w + x; v.push(if m.on[i] { px[i] } else { 255 }); } }
    Some((v, cw, ch, x0, y0))
}

/// The picture shape `i` and its size, if it is one and the mask fits it.
fn picture(ed: &Editor, i: usize, m: &Mask) -> Result<(Obj, Arc<Vec<u8>>, usize, usize), String> {
    let Some(o) = ed.doc.objs.get(i) else { return Err("The picture is gone.\nHow to fix it: click the picture again with the Magic Wand or Lasso.".into()) };
    let Kind::Image { w, h, px, .. } = &o.kind else { return Err("That is not a picture.\nHow to fix it: click a picture with the Magic Wand or Lasso.".into()) };
    if (*w, *h) != (m.w, m.h) || px.len() != w * h { return Err("The picture has changed since you made the selection.\nHow to fix it: make the selection again.".into()); }
    if m.is_empty() { return Err("Nothing is selected in the picture.\nHow to fix it: click the picture with the Magic Wand, or draw round part of it with the Lasso.".into()); }
    Ok((o.clone(), px.clone(), *w, *h))
}
const LOCKED: &str = "The picture is locked, so it cannot be changed.\nHow to fix it: Arrange > Unlock Selected Shapes, then try again.";

/// Erase Selected Area: the selected pixels turn white (never burned). Undo puts them back.
pub fn erase_in(ed: &mut Editor, i: usize, m: &Mask) -> Result<(), String> {
    let (o, px, _, _) = picture(ed, i, m)?;
    if o.locked { return Err(LOCKED.into()); }
    let new = erased(&px, m);
    ed.keep();
    if let Kind::Image { px, rgb, w, h, .. } = &mut ed.doc.objs[i].kind {
        *px = Arc::new(new);
        // The colour copy is erased the same way.
        if let Some(c) = rgb.as_mut().filter(|c| c.len() == *w * *h * 3) { let mut v = (**c).clone(); for (k, s) in m.on.iter().enumerate() { if *s { v[k * 3..k * 3 + 3].fill(255); } } *c = Arc::new(v); } else { *rgb = None; }
    }
    Ok(())
}
/// Keep Only Selected Area: everything else turns white and the picture is trimmed to the selection, in place.
pub fn keep_in(ed: &mut Editor, i: usize, m: &Mask) -> Result<(), String> {
    let (o, px, w, h) = picture(ed, i, m)?;
    if o.locked { return Err(LOCKED.into()); }
    let Some((v, cw, ch, x0, y0)) = kept(&px, m) else { return Err("Nothing is selected in the picture.".into()) };
    // The middle of the kept box, in the picture's own units, so the kept part stays exactly where it was.
    let shift = ((x0 as f64 + cw as f64 / 2.0) - w as f64 / 2.0, h as f64 / 2.0 - (y0 as f64 + ch as f64 / 2.0));
    ed.keep();
    let ob = &mut ed.doc.objs[i];
    if let Kind::Image { w, h, px, rgb, .. } = &mut ob.kind {
        // The colour copy is trimmed the same way (white outside the selection).
        *rgb = rgb.as_ref().filter(|c| c.len() == *w * *h * 3).map(|c| { let mut o = Vec::with_capacity(cw * ch * 3); for y in y0..y0 + ch { for x in x0..x0 + cw { let k = y * *w + x; if m.on[k] { o.extend_from_slice(&c[k * 3..k * 3 + 3]); } else { o.extend([255, 255, 255]); } } } Arc::new(o) });
        *w = cw; *h = ch; *px = Arc::new(v);
    }
    ob.at = crate::doc::mul(&o.at, &[1.0, 0.0, 0.0, 1.0, shift.0, shift.1]);
    // Measure lines kept on the picture stay on the same spot of it.
    for q in &mut ob.opts.measures { q[0] -= x0 as f64; q[2] -= x0 as f64; q[1] -= y0 as f64; q[3] -= y0 as f64; }
    Ok(())
}
/// Selection to Cut Line: the edge of the selection as a new shape on `layer`, exactly over the picture.
/// Returns how many outlines were made.
pub fn outline_in(ed: &mut Editor, i: usize, m: &Mask, layer: usize) -> Result<usize, String> {
    let (o, _, w, h) = picture(ed, i, m)?;
    let rings = outline(m, 0.5, 2.0);
    if rings.is_empty() { return Err("The selection is too small to outline (only specks).\nHow to fix it: select a bigger area, then try again.".into()); }
    let n = rings.len();
    let paths = rings.into_iter().map(|r| (r.into_iter().map(|q| pixel_local(w, h, q)).collect(), true)).collect();
    ed.add(Obj { kind: Kind::Multi { paths }, at: o.at, layer, group: None, locked: false, opts: Default::default() });
    Ok(n)
}
