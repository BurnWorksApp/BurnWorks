//! The design on screen, with undo.

use burnworks_core::checker::Pt;
use burnworks_job::geom;
use burnworks_job::model::{Adjust, Body, Layer, Path, Raster, Shape};
use burnworks_job::picture;
pub use burnworks_job::shapeops::{self, Corner, Rings};
use std::sync::Arc;

/// What tracing picture shape `o` works on: the shades (the picture with its adjustments, or for Trace by Color the
/// closeness of each pixel's colour to the one picked), its size, and the settings to trace them with. None if it is
/// not a picture, or Trace by Color is asked for and it has no colour copy.
pub fn trace_input(o: &Obj, s: &picture::TraceSettings) -> Option<(Vec<u8>, usize, usize, picture::TraceSettings)> {
    let Kind::Image { w, h, px, adj, rgb } = &o.kind else { return None };
    let (w, h) = (*w, *h);
    match s.by_color {
        Some((c, tol)) => {
            let rgb = rgb.as_ref().filter(|r| r.len() == w * h * 3)?;
            // Colour closeness is traced at the middle shade; the high pass does not apply.
            Some((picture::color_light(rgb, c, tol), w, h, picture::TraceSettings { threshold: 128, high_pass: 0.0, ..*s }))
        }
        None => { let mut light = (**px).clone(); adj.apply(&mut light, w, h, 1.0); Some((light, w, h, *s)) }
    }
}

/// True when segment a-b and segment c-d cross (touching counts).
fn segments_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let side = |p: Pt, q: Pt, r: Pt| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    (d1 * d2 <= 0.0) && (d3 * d4 <= 0.0) && !(d1 == 0.0 && d2 == 0.0 && d3 == 0.0 && d4 == 0.0)
}

/// Which way two shapes are combined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bool { Union, Subtract, SubtractOther, Intersect }

/// Shapes live in their own coordinates and are placed by a matrix [a, b, c, d, e, f]:
/// x' = a x + c y + e, y' = b x + d y + f.
pub type Mat = [f64; 6];
pub const ID: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
pub fn ap(m: &Mat, p: Pt) -> Pt { (m[0] * p.0 + m[2] * p.1 + m[4], m[1] * p.0 + m[3] * p.1 + m[5]) }
/// First `b`, then `a`.
pub fn mul(a: &Mat, b: &Mat) -> Mat {
    [a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3], a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]]
}
/// Finds square notches in a closed outline (four corners: in, across, out, with the edges before and after in one
/// straight line) and resizes those of size `old` (within `tol`). `what`: 0 slot depth, 1 slot width, 2 tab height.
fn notches(p: &[Pt], what: u8, old: f64, new: f64, tol: f64) -> (Vec<Pt>, usize) {
    let n = p.len();
    if n < 8 { return (p.to_vec(), 0); }
    let area: f64 = (0..n).map(|k| p[k].0 * p[(k + 1) % n].1 - p[(k + 1) % n].0 * p[k].1).sum::<f64>() / 2.0;
    let ccw = area > 0.0;
    let at = |k: isize| p[k.rem_euclid(n as isize) as usize];
    let sub = |a: Pt, b: Pt| (b.0 - a.0, b.1 - a.1);
    let len = |v: Pt| v.0.hypot(v.1);
    let unit = |v: Pt| { let l = len(v).max(1e-12); (v.0 / l, v.1 / l) };
    let dot = |a: Pt, b: Pt| a.0 * b.0 + a.1 * b.1;
    let mut q = p.to_vec();
    let mut used = vec![false; n];
    let mut done = 0;
    for i in 0..n as isize {
        let (a, b, c, d) = (at(i), at(i + 1), at(i + 2), at(i + 3));
        let (before, after) = (sub(at(i - 1), a), sub(d, at(i + 4)));
        let (s1, s2, s3) = (sub(a, b), sub(b, c), sub(c, d));
        let (u, w) = (unit(before), unit(s2));
        // The edges before and after run the same way as the notch's floor, in one line; the walls are square to it.
        if dot(u, w) < 0.9999 || dot(unit(after), u) < 0.9999 || dot(unit(s1), u).abs() > 1e-4 || dot(unit(s3), u).abs() > 1e-4 { continue; }
        if dot(unit(s1), unit(s3)) > -0.9999 || (len(s1) - len(s3)).abs() > 1e-6 { continue; }
        if dot(sub(a, d), (-u.1, u.0)).abs() > 1e-6 { continue; }
        // Into the shape (a slot) or out of it (a tab)? The inside is on the left going round anticlockwise.
        let inward = (dot(unit(s1), (-u.1, u.0)) > 0.0) == ccw;
        let k: Vec<usize> = (0..4).map(|j| (i + j).rem_euclid(n as isize) as usize).collect();
        if k.iter().any(|&j| used[j]) { continue; }
        let (depth, width) = (len(s1), len(s2));
        match (what, inward) {
            (0, true) | (2, false) if (depth - old).abs() <= tol => {
                let dir = unit(s1);
                q[k[1]] = (a.0 + dir.0 * new, a.1 + dir.1 * new);
                q[k[2]] = (d.0 + dir.0 * new, d.1 + dir.1 * new);
            }
            (1, true) if (width - old).abs() <= tol => {
                let grow = (new - width) / 2.0;
                for (j, s) in [(0usize, -1.0), (1, -1.0), (2, 1.0), (3, 1.0)] { let v = q[k[j]]; q[k[j]] = (v.0 + w.0 * s * grow, v.1 + w.1 * s * grow); }
            }
            _ => continue,
        }
        for j in k { used[j] = true; }
        done += 1;
    }
    (q, done)
}

/// Grid / Array options (all off: a plain grid to the right and down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GridOpts { pub shift_rows: bool, pub shift_cols: bool, pub mirror_cols: bool, pub mirror_rows: bool, pub reverse_x: bool, pub reverse_y: bool }
pub fn about(c: Pt, m: Mat) -> Mat { mul(&mul(&[1.0, 0.0, 0.0, 1.0, c.0, c.1], &m), &[1.0, 0.0, 0.0, 1.0, -c.0, -c.1]) }

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Rect { w: f64, h: f64, r: f64 },
    Ellipse { rx: f64, ry: f64 },
    Polygon { n: u32, r: f64 },
    Star { n: u32, r: f64, inner: f64 },
    Path { pts: Vec<Pt>, closed: bool },
    /// Several outlines that belong together, such as a ring.
    Multi { paths: Vec<(Vec<Pt>, bool)> },
    /// Shades of gray, top row first, one unit per pixel, centred. The original pixels are never changed;
    /// adjustments are applied whenever the picture is used.
    /// A picture: shades of grey (0 black to 255 white, top row first), and when it has colour, the same pixels
    /// in colour (red, green, blue each), used by Trace by Color.
    Image { w: usize, h: usize, px: Arc<Vec<u8>>, adj: Adjust, rgb: Option<Arc<Vec<u8>>> },
    /// Text in a font on this PC; its outlines are worked out (and kept) when needed.
    Text { style: crate::text::TextStyle },
    /// Lines, three-point arcs and smooth curves kept in shape by rules and dimensions (sketch.rs).
    Sketch { sk: Box<crate::sketch::Sketch> },
}

/// A picture sampled on the bed: box `b`, `w` x `h` cells of `sx` x `sy` mm, bottom row first.
pub struct Grid { pub b: [f64; 4], pub w: usize, pub h: usize, pub sx: f64, pub sy: f64, pub dark: Vec<u8>, pub inside: Vec<bool> }

#[derive(Clone, Debug, PartialEq)]
pub struct Obj { pub kind: Kind, pub at: Mat, pub layer: usize, pub group: Option<u32>, pub locked: bool, pub opts: ShapeOpts }
/// Per-shape settings (Shape Properties): Cut Order Priority (lower burns first, within its layer's turn) and Power
/// Scale (this shape at this percent of its layer's power; never more than 100%).
#[derive(Clone, Debug, PartialEq)]
/// `see_through`: how see-through a picture is drawn on the design (0 to 90%), for drawing or tracing over it; it
/// never changes how the picture burns. `name`: a picture's name in the Pictures list (its file name when imported).
/// `hide`: a hidden picture is neither shown nor burned (Pictures list > Show). `measures`: Measure lines kept on a
/// picture, [x0, y0, x1, y1] in its pixels, so they move and resize with it (never burned).
/// `hole`: a hole shape (Arrange > Make Hole) is cut out of the solid shapes when they are merged; on its own it
/// burns like any other shape. `parts`: a merged shape keeps the shapes it was made from (as they were, on the bed
/// when it was made), so Unmerge gives them back where the merged shape is now.
pub struct ShapeOpts { pub priority: i32, pub power_scale: f64, pub see_through: f64, pub name: String, pub hide: bool, pub measures: Vec<[f64; 4]>, pub hole: bool, pub parts: Vec<Obj> }
impl Default for ShapeOpts { fn default() -> Self { ShapeOpts { priority: 0, power_scale: 100.0, see_through: 0.0, name: String::new(), hide: false, measures: vec![], hole: false, parts: vec![] } } }
/// The most Measure lines one picture keeps.
pub const MAX_MEASURES: usize = 50;
/// The most shapes one merged shape keeps inside it.
pub const MAX_PARTS: usize = 10_000;
impl ShapeOpts {
    pub fn is_default(&self) -> bool { *self == ShapeOpts::default() }
    pub fn valid(&self) -> bool { (-1000..=1000).contains(&self.priority) && self.power_scale.is_finite() && (0.0..=100.0).contains(&self.power_scale) && (0.0..=90.0).contains(&self.see_through) && self.name.chars().count() <= 200 && self.measures.len() <= MAX_MEASURES && self.measures.iter().flatten().all(|v| v.is_finite()) && self.parts.len() <= MAX_PARTS && self.parts.iter().all(|p| p.at.iter().all(|v| v.is_finite()) && p.opts.valid()) }
}

impl Obj {
    /// Outlines in bed millimetres.
    pub fn outlines(&self) -> Vec<Path> {
        if let Kind::Multi { paths } = &self.kind { return paths.iter().map(|(p, c)| Path { pts: p.iter().map(|q| ap(&self.at, *q)).collect(), closed: *c }).collect(); }
        if let Kind::Text { style } = &self.kind { return crate::text::outline(style).iter().map(|(p, c)| Path { pts: p.iter().map(|q| ap(&self.at, *q)).collect(), closed: *c }).collect(); }
        if let Kind::Sketch { sk } = &self.kind { return sk.paths().into_iter().map(|(p, c)| Path { pts: p.iter().map(|q| ap(&self.at, *q)).collect(), closed: c }).collect(); }
        vec![self.outline()]
    }
    /// Every outline without copying its points: the points, how to place them on the bed, and whether it is closed.
    pub fn each_line(&self, mut f: impl FnMut(&[Pt], &Mat, bool)) {
        match &self.kind {
            Kind::Path { pts, closed } => f(pts, &self.at, *closed),
            Kind::Multi { paths } => for (p, c) in paths { f(p, &self.at, *c); },
            Kind::Text { style } => for (p, c) in crate::text::outline(style).iter() { f(p, &self.at, *c); },
            _ => for p in self.outlines() { f(&p.pts, &ID, p.closed); },
        }
    }
    /// The box round every outline (as drawn, in straight pieces).
    pub fn lines_box(&self) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        self.each_line(|pts, at, _| for p in pts { let p = ap(at, *p); b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; });
        b
    }
    fn outline(&self) -> Path {
        let (pts, closed) = match &self.kind {
            Kind::Rect { w, h, r } => {
                let r = r.max(0.0).min(w.abs() / 2.0).min(h.abs() / 2.0);
                if r < 1e-6 { (geom::rect(-w / 2.0, -h / 2.0, *w, *h).pts, true) } else {
                    let n = ((r / 0.02).sqrt().ceil() as usize).clamp(4, 64);
                    let mut v = vec![];
                    for (q, (sx, sy)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
                        for i in 0..=n { let a = (q as f64 + i as f64 / n as f64) * std::f64::consts::FRAC_PI_2; v.push((sx * (w / 2.0 - r) + r * a.cos(), sy * (h / 2.0 - r) + r * a.sin())); }
                    }
                    (v, true)
                }
            }
            Kind::Ellipse { rx, ry } => { let s = self.at[0].hypot(self.at[1]).max(self.at[2].hypot(self.at[3])).max(1e-6); (geom::ellipse(0.0, 0.0, *rx, *ry, 0.02 / s).pts, true) }
            Kind::Polygon { n, r } => ((0..(*n).max(3)).map(|i| { let a = std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::TAU / (*n).max(3) as f64; (r * a.cos(), r * a.sin()) }).collect(), true),
            Kind::Star { n, r, inner } => ((0..2 * (*n).max(2)).map(|i| { let a = std::f64::consts::FRAC_PI_2 + i as f64 * std::f64::consts::PI / (*n).max(2) as f64; let q = if i % 2 == 0 { *r } else { r * inner }; (q * a.cos(), q * a.sin()) }).collect(), true),
            Kind::Path { pts, closed } => (pts.clone(), *closed),
            Kind::Multi { paths } => (paths.iter().flat_map(|p| p.0.clone()).collect(), false),
            Kind::Sketch { sk } => { let v: Vec<Pt> = sk.paths().into_iter().flat_map(|p| p.0).collect(); (if v.is_empty() { vec![(0.0, 0.0)] } else { v }, false) }
            Kind::Text { style } => { let v: Vec<Pt> = crate::text::outline(style).iter().flat_map(|p| p.0.clone()).collect(); (if v.is_empty() { vec![(0.0, 0.0)] } else { v }, false) }
            Kind::Image { w, h, .. } => (geom::rect(-(*w as f64) / 2.0, -(*h as f64) / 2.0, *w as f64, *h as f64).pts, true),
        };
        Path { pts: pts.into_iter().map(|p| ap(&self.at, p)).collect(), closed }
    }
    /// The picture as it lies on the bed, sampled about every `sx` by `sy` mm, adjusted, as darkness
    /// (bottom row first). Outside the picture the darkness is 0, so it is never burned.
    pub fn grid(&self, sx: f64, sy: f64, negative: bool, limit: usize) -> Option<Grid> {
        let Kind::Image { w, h, px, adj, .. } = &self.kind else { return None };
        let b = self.bounds();
        if !(sx > 0.0 && sy > 0.0) { return None; }
        let (nw, nh) = (((b[2] - b[0]) / sx).round().max(1.0), ((b[3] - b[1]) / sy).round().max(1.0));
        if !(nw * nh <= limit as f64) { return None; }
        let (nw, nh) = (nw as usize, nh as usize);
        let m = &self.at;
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-12 { return None; }
        let (sx, sy) = ((b[2] - b[0]) / nw as f64, (b[3] - b[1]) / nh as f64);
        // Picture pixels per grid pixel: average several samples when shrinking a picture.
        let src = det.abs().sqrt();
        let k = ((sx.max(sy) / src).ceil() as usize).clamp(1, 4);
        let get = |u: f64, v: f64| -> f64 {
            // Smooth (bilinear) reading between pixel centres.
            let (u, v) = ((u - 0.5).clamp(0.0, *w as f64 - 1.0), (v - 0.5).clamp(0.0, *h as f64 - 1.0));
            let (x0, y0) = (u.floor() as usize, v.floor() as usize);
            let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
            let (fx, fy) = (u - x0 as f64, v - y0 as f64);
            let p = |x: usize, y: usize| px[y * w + x] as f64;
            (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
        };
        let mut light = vec![255u8; nw * nh];
        let mut inside = vec![false; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let (mut sum, mut n) = (0.0, 0);
                for j in 0..k {
                    for i in 0..k {
                        let (px_, py_) = (b[0] + (x as f64 + (i as f64 + 0.5) / k as f64) * sx - m[4], b[1] + (y as f64 + (j as f64 + 0.5) / k as f64) * sy - m[5]);
                        let u = (m[3] * px_ - m[2] * py_) / det + *w as f64 / 2.0;
                        let v = *h as f64 / 2.0 - (m[0] * py_ - m[1] * px_) / det;
                        if u >= 0.0 && v >= 0.0 && u < *w as f64 && v < *h as f64 { sum += get(u, v); n += 1; }
                    }
                }
                if n * 2 >= k * k { light[y * nw + x] = (sum / n as f64).round() as u8; inside[y * nw + x] = true; }
            }
        }
        adj.apply(&mut light, nw, nh, src / sx.min(sy));
        let dark = light.iter().zip(&inside).map(|(l, i)| if !i { 0 } else if negative { *l } else { 255 - l }).collect();
        Some(Grid { b, w: nw, h: nh, sx, sy, dark, inside })
    }
    /// What the laser gets: the picture at the layer's line spacing, or one line per pixel with pass-through.
    pub fn raster(&self, l: &Layer) -> Option<Raster> {
        let (mut sx, mut sy) = (l.interval.max(0.02), l.interval.max(0.02));
        if l.pic.pass_through && self.at[1].abs() < 1e-9 && self.at[2].abs() < 1e-9 { sx = self.at[0].abs(); sy = self.at[3].abs(); }
        let g = self.grid(sx, sy, l.pic.negative, 60_000_000)?;
        Some(Raster { x: g.b[0], y: g.b[1], w_mm: g.b[2] - g.b[0], h_mm: g.b[3] - g.b[1], w: g.w, h: g.h, val: g.dark })
    }
    /// This shape as a job gets it. `boxes`: only where a picture lies, not its dots (for framing, which takes no time).
    pub fn job_shape(&self, layers: &[Layer], boxes: bool) -> Shape {
        let body = match &self.kind {
            Kind::Image { .. } if boxes => { let b = self.bounds(); Body::Image(Raster { x: b[0], y: b[1], w_mm: b[2] - b[0], h_mm: b[3] - b[1], w: 1, h: 1, val: vec![0] }) }
            Kind::Image { .. } => match self.raster(&layers[self.layer]) { Some(r) => Body::Image(r), None => Body::Paths(vec![]) },
            _ => Body::Paths(self.outlines()),
        };
        Shape { body, layer: self.layer, group: self.group }
    }
    /// A quick look at the result for the screen: rgba, top row first, at most about `max_px` across.
    /// The picture as it will burn, at most `max_px` across. With `dots` off, a dithered picture is shown as the
    /// smooth shades it is dithered from (dots shrunk to screen size look like speckle); a picture that burns in
    /// shades, lines or a threshold is always shown as it burns.
    pub fn preview(&self, l: &Layer, max_px: usize, dots: bool) -> Option<(Grid, Vec<u8>)> {
        let b = self.bounds();
        let step = l.interval.max(0.02).max((b[2] - b[0]).max(b[3] - b[1]) / max_px as f64);
        let g = self.grid(step, step, l.pic.negative, 4_000_000)?;
        use picture::Dither as D;
        let shades = !dots && matches!(l.pic.dither, D::Ordered | D::Atkinson | D::Floyd | D::Stucki | D::Jarvis | D::Newsprint | D::Halftone);
        let v = if shades { g.dark.clone() } else { picture::render(&g.dark, g.w, g.h, g.sx, g.sy, &l.pic) };
        let mut rgba = vec![0u8; g.w * g.h * 4];
        for y in 0..g.h {
            for x in 0..g.w {
                let (i, o) = (y * g.w + x, ((g.h - 1 - y) * g.w + x) * 4);
                let shade = 255 - v[i];
                rgba[o..o + 4].copy_from_slice(&[shade, shade, shade, if g.inside[i] { 255 } else { 0 }]);
            }
        }
        Some((g, rgba))
    }
    pub fn bounds(&self) -> [f64; 4] {
        // Exact at any angle, not from the outline's straight pieces.
        if let Kind::Ellipse { rx, ry } = self.kind { let m = &self.at; let (x, y) = ((m[0] * rx).hypot(m[2] * ry), (m[1] * rx).hypot(m[3] * ry)); return [m[4] - x, m[5] - y, m[4] + x, m[5] + y]; }
        if matches!(self.kind, Kind::Path { .. } | Kind::Multi { .. }) { return self.lines_box(); }
        self.outline().pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])
    }
}

/// A line that does not join back to its start (it can only be traced, not filled).
pub fn is_open(o: &Obj) -> bool { match &o.kind { Kind::Path { closed, .. } => !closed, Kind::Multi { paths } => paths.iter().any(|p| !p.1), _ => false } }
/// A true circle: an ellipse with equal sides that has not been stretched.
pub fn is_circle(o: &Obj) -> bool {
    let Kind::Ellipse { rx, ry } = o.kind else { return false };
    let (a, b) = ((rx * o.at[0]).hypot(rx * o.at[1]), (ry * o.at[2]).hypot(ry * o.at[3]));
    (a - b).abs() < 1e-6 * a.max(1.0) && (o.at[0] * o.at[2] + o.at[1] * o.at[3]).abs() < 1e-9
}

/// Layers 30 and 31 are the tool layers T1 and T2: shown, never burned.
pub const T1: usize = 30;
pub const BURN_LAYERS: usize = 30;
pub fn default_layers() -> Vec<Layer> { (0..32).map(|i| if i >= T1 { Layer { name: format!("T{}", i - T1 + 1), output: false, ..Default::default() } } else { Layer { name: format!("Layer {}", i + 1), speed: 6000.0, auto_overscan: true, ..Default::default() } }).collect() }

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub objs: Vec<Obj>,
    pub layers: Vec<Layer>,
    pub notes: String,
    /// Show the notes when the project is opened.
    pub notes_on_open: bool,
    /// Show the notes in the Start window, to be ticked as read before the job can start.
    pub notes_before_start: bool,
    /// Layers hidden on screen (they still burn).
    pub hidden: Vec<bool>,
    /// Pages: each holds its own shapes; the shapes of page `page` are the ones in `objs`. Empty means one page.
    pub pages: Vec<Page>,
    pub page: usize,
    /// Where each imported picture came from, by a fingerprint of its pixels (for Refresh Image). Saved with the project.
    pub pic_files: Vec<(u64, String)>,
    /// Layers linked to a Material Library entry (layer, "material|thickness|description"): updating the entry updates them.
    pub lib_links: Vec<(usize, String)>,
    /// Sub-layers: more settings for a layer colour (parent layer, settings), burned after it on the same shapes.
    pub subs: Vec<(usize, Layer)>,
}

/// A fingerprint of a picture's pixels (FNV-1a), to remember which file it came from.
pub fn pic_key(w: usize, h: usize, px: &[u8]) -> u64 {
    let mut x: u64 = 0xcbf29ce484222325 ^ ((w as u64) << 32 | h as u64);
    for b in px { x ^= *b as u64; x = x.wrapping_mul(0x100000001b3); }
    x
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page { pub name: String, pub objs: Vec<Obj> }

/// `undo` holds each earlier design with roughly how much memory it takes (see `weight`).
pub struct Editor { pub doc: Doc, pub sel: Vec<usize>, undo: Vec<(Doc, usize)>, redo: Vec<Doc>, clip: Vec<Obj>, pub changed: bool, typing: Typing }
/// Whether a number is being typed in a number box. The design follows each key, but all of it is one Undo step.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Typing { #[default] No, /// Nothing changed yet.
    Started, /// The design before the typing is already kept.
    Kept }

impl Default for Editor { fn default() -> Self { Editor { doc: Doc { notes: String::new(), notes_on_open: false, notes_before_start: false, objs: vec![], layers: default_layers(), hidden: vec![false; 32], pages: vec![], page: 0, pic_files: vec![], lib_links: vec![], subs: vec![] }, sel: vec![], undo: vec![], redo: vec![], clip: vec![], changed: false, typing: Typing::No } } }

/// Undo keeps at most this many steps, and at most about this much memory of earlier designs (a design with millions
/// of points, such as a big trace, takes tens of MB a copy). The step before the last change is always kept.
const UNDO_STEPS: usize = 100;
const UNDO_BYTES: usize = 600 * 1024 * 1024;
/// About how much memory a design takes (pictures are shared between copies, so they count little).
fn weight(d: &Doc) -> usize {
    let one = |o: &Obj| 200 + match &o.kind { Kind::Path { pts, .. } => pts.len() * 16, Kind::Multi { paths } => paths.iter().map(|p| p.0.len() * 16 + 32).sum(), Kind::Text { style } => style.text.len(), _ => 0 };
    d.objs.iter().map(one).sum::<usize>() + d.pages.iter().flat_map(|p| &p.objs).map(one).sum::<usize>() + d.notes.len() + 50_000
}

impl Editor {
    /// Call before any change.
    pub fn keep(&mut self) {
        match self.typing {
            Typing::Kept => { self.redo.clear(); self.changed = true; return; }
            Typing::Started => self.typing = Typing::Kept,
            Typing::No => {}
        }
        self.undo.push((self.doc.clone(), weight(&self.doc)));
        let mut total: usize = self.undo.iter().map(|u| u.1).sum();
        while self.undo.len() > 1 && (self.undo.len() > UNDO_STEPS || total > UNDO_BYTES) { total -= self.undo.remove(0).1; }
        self.redo.clear();
        self.changed = true;
    }
    /// Called every frame: `on` while a number is being typed, `fresh` when that is in another box than before.
    pub fn typing(&mut self, on: bool, fresh: bool) {
        if !on { self.typing = Typing::No; } else if fresh || self.typing == Typing::No { self.typing = Typing::Started; }
    }
    pub fn undo(&mut self) { self.typing = Typing::No; if let Some((d, _)) = self.undo.pop() { self.redo.push(std::mem::replace(&mut self.doc, d)); self.sel.clear(); } }
    pub fn redo(&mut self) { self.typing = Typing::No; if let Some(d) = self.redo.pop() { let w = weight(&self.doc); self.undo.push((std::mem::replace(&mut self.doc, d), w)); self.sel.clear(); } }
    /// Takes over what was copied in another design.
    pub fn take_clip(&mut self, from: &mut Editor) { if !from.clip.is_empty() { self.clip = from.clip.clone(); } }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }

    pub fn add(&mut self, o: Obj) { self.keep(); self.doc.objs.push(o); self.sel = vec![self.doc.objs.len() - 1]; }
    pub fn select_all(&mut self) { self.sel = (0..self.doc.objs.len()).collect(); }
    /// Selecting one member of a group selects the whole group.
    pub fn select(&mut self, i: usize, more: bool) {
        let g = self.doc.objs[i].group;
        let set: Vec<usize> = (0..self.doc.objs.len()).filter(|&j| j == i || (g.is_some() && self.doc.objs[j].group == g)).collect();
        if !more { self.sel = set; }
        else if self.sel.contains(&i) { self.sel.retain(|j| !set.contains(j)); }
        else { for j in set { if !self.sel.contains(&j) { self.sel.push(j); } } }
    }
    /// A shape and the rest of its group.
    pub fn group_of(&self, i: usize) -> Vec<usize> {
        let g = self.doc.objs[i].group;
        (0..self.doc.objs.len()).filter(|&j| j == i || (g.is_some() && self.doc.objs[j].group == g)).collect()
    }
    pub fn bounds(&self) -> Option<[f64; 4]> {
        (self.sel.iter().any(|&i| i < self.doc.objs.len())).then(|| self.sel.iter().filter_map(|&i| self.doc.objs.get(i)).map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]))
    }
    /// Moves, sizes or turns the selection. Locked shapes stay put.
    pub fn transform(&mut self, m: &Mat) {
        if !m.iter().all(|v| v.is_finite()) || (m[0] * m[3] - m[1] * m[2]).abs() < 1e-9 { return; }
        for &i in &self.sel { let o = &mut self.doc.objs[i]; if !o.locked { o.at = mul(m, &o.at); } }
    }
    pub fn delete(&mut self) {
        if self.sel.is_empty() { return; }
        self.keep();
        let s = std::mem::take(&mut self.sel);
        let mut i = 0;
        self.doc.objs.retain(|o| { let k = !s.contains(&i) || o.locked; i += 1; k });
    }
    pub fn copy(&mut self) { self.clip = self.sel.iter().map(|&i| self.doc.objs[i].clone()).collect(); }
    /// True when nothing has been copied in BurnWorks yet.
    pub fn clip_empty(&self) -> bool { self.clip.is_empty() }
    pub fn paste(&mut self, by: f64) {
        if self.clip.is_empty() { return; }
        self.keep();
        let n = self.doc.objs.len();
        let next = self.next_group();
        let mut map: Vec<(u32, u32)> = vec![];
        for mut o in self.clip.clone() {
            o.at[4] += by; o.at[5] -= by;
            if let Some(g) = o.group { let k = map.iter().find(|m| m.0 == g).map(|m| m.1).unwrap_or_else(|| { let k = next + map.len() as u32; map.push((g, k)); k }); o.group = Some(k); }
            self.doc.objs.push(o);
        }
        self.sel = (n..self.doc.objs.len()).collect();
    }
    pub fn duplicate(&mut self) { let keep = self.clip.clone(); self.copy(); self.paste(5.0); self.clip = keep; }
    pub fn next_group(&self) -> u32 { self.doc.objs.iter().filter_map(|o| o.group).max().unwrap_or(0) + 1 }
    pub fn group(&mut self) { if self.sel.len() < 2 { return; } self.keep(); let g = self.next_group(); for &i in &self.sel { self.doc.objs[i].group = Some(g); } }
    pub fn ungroup(&mut self) { if self.sel.is_empty() { return; } self.keep(); for &i in &self.sel { self.doc.objs[i].group = None; } }
    pub fn set_layer(&mut self, l: usize) { if self.sel.is_empty() { return; } self.keep(); for &i in &self.sel { self.doc.objs[i].layer = l; } }
    pub fn toggle_lock(&mut self) { if self.sel.is_empty() { return; } self.keep(); let v = !self.sel.iter().all(|&i| self.doc.objs[i].locked); for &i in &self.sel { self.doc.objs[i].locked = v; } }
    /// Lines up each shape with the selection: 0 left/bottom, 0.5 middle, 1 right/top.
    pub fn align(&mut self, across: Option<f64>, up: Option<f64>) { self.align_with(across, up, false); }

    /// The selection in the pieces that move together: a group is one piece, any other shape is a piece of its own.
    /// In the order they were selected.
    pub fn sel_units(&self) -> Vec<Vec<usize>> {
        let mut units: Vec<Vec<usize>> = vec![];
        for &i in &self.sel {
            let Some(o) = self.doc.objs.get(i) else { continue };
            match o.group.and_then(|g| units.iter().position(|u| self.doc.objs[u[0]].group == Some(g))) { Some(k) => units[k].push(i), None => units.push(vec![i]) }
        }
        units
    }
    /// The piece the others line up with when aligning to the last one selected (it stays put).
    pub fn align_key(&self) -> Option<Vec<usize>> {
        let last = *self.sel.last()?;
        let units = self.sel_units();
        if units.len() < 2 { return None; }
        units.into_iter().find(|u| u.contains(&last))
    }
    fn box_of(&self, u: &[usize]) -> [f64; 4] { u.iter().map(|&i| self.doc.objs[i].bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }

    /// Lines up each piece (a group moves as one) with the whole selection, or with `to_last`, the piece selected
    /// last, which stays where it is: 0 left/bottom, 0.5 middle, 1 right/top. Locked shapes stay put.
    pub fn align_with(&mut self, across: Option<f64>, up: Option<f64>, to_last: bool) {
        let moves = self.align_moves(across, up, to_last);
        if moves.is_empty() { return; }
        self.keep();
        for (u, dx, dy) in moves { for i in u { let o = &mut self.doc.objs[i]; if !o.locked { o.at[4] += dx; o.at[5] += dy; } } }
    }
    /// The box the pieces line up with: the piece selected last with `to_last`, else the whole selection.
    pub fn align_box(&self, to_last: bool) -> Option<[f64; 4]> {
        match if to_last { self.align_key() } else { None } { Some(k) => Some(self.box_of(&k)), None => self.bounds() }
    }
    /// How far each piece would move for `align_with` (pieces that would not move are left out), without moving them.
    pub fn align_moves(&self, across: Option<f64>, up: Option<f64>, to_last: bool) -> Vec<(Vec<usize>, f64, f64)> {
        let mut units = self.sel_units();
        // Only one group selected: its own shapes line up with each other.
        if units.len() == 1 { units = units[0].iter().map(|&i| vec![i]).collect(); }
        if units.len() < 2 { return vec![]; }
        let key = if to_last { self.align_key() } else { None };
        let Some(b) = (match &key { Some(k) => Some(self.box_of(k)), None => self.bounds() }) else { return vec![] };
        let mut out = vec![];
        for u in units {
            if key.as_ref() == Some(&u) { continue; }
            let q = self.box_of(&u);
            let dx = across.map_or(0.0, |t| (b[0] + (b[2] - b[0]) * t) - (q[0] + (q[2] - q[0]) * t));
            let dy = up.map_or(0.0, |t| (b[1] + (b[3] - b[1]) * t) - (q[1] + (q[3] - q[1]) * t));
            if dx.abs() > 1e-9 || dy.abs() > 1e-9 { out.push((u, dx, dy)); }
        }
        out
    }
    /// Makes the piece holding shape `i` the one the others line up with (it goes last in the selection).
    /// False if `i` is not selected.
    pub fn make_align_key(&mut self, i: usize) -> bool {
        let Some(u) = self.sel_units().into_iter().find(|u| u.contains(&i)) else { return false };
        self.sel.retain(|k| !u.contains(k));
        self.sel.extend(u.iter().filter(|&&k| k != i));
        self.sel.push(i);
        true
    }
    pub fn raise(&mut self, up: bool) {
        if self.sel.is_empty() { return; }
        self.keep();
        let (mut a, mut b) = (vec![], vec![]);
        for (i, o) in self.doc.objs.drain(..).enumerate() { if self.sel.contains(&i) { a.push(o) } else { b.push(o) } }
        let n = a.len();
        if up { let k = b.len(); b.extend(a); self.doc.objs = b; self.sel = (k..k + n).collect(); } else { a.extend(b); self.doc.objs = a; self.sel = (0..n).collect(); }
    }
    /// Swaps picture `i` with the next picture above it (`up`: drawn on top) or below it in the drawing order; other
    /// shapes keep their places. Returns the picture's new index, or None when it is already the top (bottom) one.
    pub fn swap_picture(&mut self, i: usize, up: bool) -> Option<usize> {
        let pic = |o: &Obj| matches!(o.kind, Kind::Image { .. });
        if !self.doc.objs.get(i).is_some_and(pic) { return None; }
        let j = if up { (i + 1..self.doc.objs.len()).find(|&k| pic(&self.doc.objs[k]))? } else { (0..i).rev().find(|&k| pic(&self.doc.objs[k]))? };
        self.keep();
        self.doc.objs.swap(i, j);
        for s in &mut self.sel { if *s == i { *s = j } else if *s == j { *s = i } }
        self.changed = true;
        Some(j)
    }
    /// The topmost shown shape whose line passes within `tol` of `p` (inside a shape does not count).
    pub fn hit_line(&self, p: Pt, tol: f64) -> Option<usize> {
        let near = |pa: &Path| { let n = pa.pts.len(); (0..if pa.closed { n } else { n.saturating_sub(1) }).map(|i| seg_dist(p, pa.pts[i], pa.pts[(i + 1) % n])).fold(f64::MAX, f64::min) };
        (0..self.doc.objs.len()).rev().find(|&i| !self.doc.objs[i].opts.hide && self.doc.objs[i].outlines().iter().any(|q| near(q) <= tol))
    }
    pub fn hit(&self, p: Pt, tol: f64) -> Option<usize> {
        let near = |pa: &Path| { let n = pa.pts.len(); (0..if pa.closed { n } else { n.saturating_sub(1) }).map(|i| seg_dist(p, pa.pts[i], pa.pts[(i + 1) % n])).fold(f64::MAX, f64::min) };
        // A hidden picture (Pictures list > Show off) cannot be clicked.
        // Nor can a shape whose box is not under the mouse, so its points need not be looked at.
        let far = |o: &Obj| { let b = o.lines_box(); p.0 < b[0] - tol || p.0 > b[2] + tol || p.1 < b[1] - tol || p.1 > b[3] + tol };
        let outs: Vec<Vec<Path>> = self.doc.objs.iter().map(|o| if o.opts.hide || far(o) { vec![] } else { o.outlines() }).collect();
        if let Some(i) = (0..outs.len()).rev().find(|&i| outs[i].iter().any(|q| near(q) <= tol)) { return Some(i); }
        (0..outs.len()).rev().find(|&i| outs[i].iter().filter(|q| q.closed && geom::inside(&q.pts, p)).count() % 2 == 1)
    }
    pub fn shapes(&self, only_selected: bool) -> Vec<Shape> {
        self.doc.objs.iter().enumerate().filter(|(i, o)| (!only_selected || self.sel.contains(i)) && o.layer < BURN_LAYERS && !o.opts.hide).map(|(_, o)| o.job_shape(&self.doc.layers, false)).collect()
    }
    /// Each job shape's own settings, in the same order as `shapes`.
    pub fn shape_opts(&self, only_selected: bool) -> Vec<ShapeOpts> {
        self.doc.objs.iter().enumerate().filter(|(i, o)| (!only_selected || self.sel.contains(i)) && o.layer < BURN_LAYERS && !o.opts.hide).map(|(_, o)| o.opts.clone()).collect()
    }
    /// Traces picture `i` (with its adjustments) into shapes on `layer` that lie exactly over it. Returns how many.
    pub fn trace(&mut self, i: usize, s: &picture::TraceSettings, layer: usize) -> usize {
        let Some(o) = self.doc.objs.get(i) else { return 0 };
        let Some((light, w, h, s)) = trace_input(o, s) else { return 0 };
        let at = o.at;
        let paths = picture::trace(&light, w, h, &s);
        let n = paths.len();
        if n > 0 { self.add(Obj { kind: Kind::Multi { paths }, at, layer, group: None, locked: false, opts: Default::default() }); }
        n
    }
    /// True when picture `i` has a colour copy, so Trace by Color can be used.
    pub fn has_color(&self, i: usize) -> bool { matches!(self.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Image { w, h, rgb: Some(c), .. }) if c.len() == w * h * 3) }
    /// Trace and detach: traces the outer edges of picture `i` onto `layer`, then cuts the picture to them (the
    /// rest turns white, so it never burns, and the picture is trimmed). Returns how many shapes were made.
    pub fn trace_detach(&mut self, i: usize, s: &picture::TraceSettings, layer: usize) -> usize {
        if self.doc.objs.get(i).is_none_or(|o| o.locked) { return 0; }
        let s = picture::TraceSettings { outer_only: true, centre_line: false, ..*s };
        let n = self.trace(i, &s, layer);
        if n > 0 {
            let rings = self.rings(self.doc.objs.len() - 1);
            self.mask_picture(i, &rings, true);
        }
        n
    }
    /// Changes picture `i`'s adjustments. Call `keep` first for undo.
    pub fn set_adjust(&mut self, i: usize, a: Adjust) { if let Some(Obj { kind: Kind::Image { adj, .. }, .. }) = self.doc.objs.get_mut(i) { if a.valid() { *adj = a; self.changed = true; } } }
    pub fn invert_selection(&mut self) { let s = std::mem::take(&mut self.sel); self.sel = (0..self.doc.objs.len()).filter(|i| !s.contains(i)).collect(); }
    /// Selects every shape that passes `f`.
    pub fn select_where(&mut self, f: impl Fn(&Obj) -> bool) { self.sel = (0..self.doc.objs.len()).filter(|&i| f(&self.doc.objs[i])).collect(); }
    pub fn set_lock(&mut self, v: bool) { if self.sel.is_empty() { return; } self.keep(); for &i in &self.sel { self.doc.objs[i].locked = v; } }
    /// Moves one shape (call `keep` first). Locked shapes stay put.
    fn shift(&mut self, i: usize, dx: f64, dy: f64) { let o = &mut self.doc.objs[i]; if !o.locked { o.at[4] += dx; o.at[5] += dy; } }
    /// Moves the selection so that its point `anchor` (0..1 across, 0..1 up) lands on `to`.
    pub fn move_to(&mut self, anchor: Pt, to: Pt) {
        let Some(b) = self.bounds() else { return };
        self.keep();
        self.transform(&[1.0, 0.0, 0.0, 1.0, to.0 - (b[0] + (b[2] - b[0]) * anchor.0), to.1 - (b[1] + (b[3] - b[1]) * anchor.1)]);
    }
    /// Spreads the selected shapes evenly: equal gaps (`centred` false) or equal centre steps.
    pub fn distribute(&mut self, across: bool, centred: bool) {
        if self.sel.len() < 3 { return; }
        let k = if across { 0 } else { 1 };
        let mut v: Vec<(usize, f64, f64)> = self.sel.iter().map(|&i| { let b = self.doc.objs[i].bounds(); (i, b[k], b[k + 2]) }).collect();
        v.sort_by(|a, b| if centred { (a.1 + a.2).total_cmp(&(b.1 + b.2)) } else { a.1.total_cmp(&b.1) });
        self.keep();
        let n = v.len();
        if centred {
            let (c0, c1) = ((v[0].1 + v[0].2) / 2.0, (v[n - 1].1 + v[n - 1].2) / 2.0);
            for (j, (i, lo, hi)) in v.into_iter().enumerate() { let d = c0 + (c1 - c0) * j as f64 / (n - 1) as f64 - (lo + hi) / 2.0; if across { self.shift(i, d, 0.0) } else { self.shift(i, 0.0, d) } }
        } else {
            let span = v.iter().map(|a| a.2).fold(f64::MIN, f64::max) - v[0].1;
            let gap = (span - v.iter().map(|a| a.2 - a.1).sum::<f64>()) / (n - 1) as f64;
            let mut at = v[0].1;
            for (i, lo, hi) in v { let d = at - lo; if across { self.shift(i, d, 0.0) } else { self.shift(i, 0.0, d) } at += hi - lo + gap; }
        }
    }
    /// Packs the selected shapes edge to edge, left to right (or bottom to top).
    pub fn together(&mut self, across: bool) {
        if self.sel.len() < 2 { return; }
        let k = if across { 0 } else { 1 };
        let mut v: Vec<(usize, f64, f64)> = self.sel.iter().map(|&i| { let b = self.doc.objs[i].bounds(); (i, b[k], b[k + 2]) }).collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        self.keep();
        let mut at = v[0].1;
        for (i, lo, hi) in v { let d = at - lo; if across { self.shift(i, d, 0.0) } else { self.shift(i, 0.0, d) } at += hi - lo; }
    }
    /// Makes every selected shape as wide (or tall) as the first one selected, about its own centre.
    pub fn same_size(&mut self, width: bool) {
        if self.sel.len() < 2 { return; }
        let k = if width { 0 } else { 1 };
        let b0 = self.doc.objs[self.sel[0]].bounds();
        let want = b0[k + 2] - b0[k];
        if want <= 1e-9 { return; }
        self.keep();
        for &i in &self.sel[1..] {
            let b = self.doc.objs[i].bounds();
            let now = b[k + 2] - b[k];
            let o = &mut self.doc.objs[i];
            if o.locked || now <= 1e-9 { continue; }
            let f = want / now;
            o.at = mul(&about(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0), if width { [f, 0.0, 0.0, 1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, f, 0.0, 0.0] }), &o.at);
        }
    }
    /// Slides the selection in direction (dx, dy) until it meets another shape or the bed edge.
    pub fn dock(&mut self, dx: f64, dy: f64, bed: (f64, f64)) {
        let Some(b) = self.bounds() else { return };
        let mut d = if dx < 0.0 { b[0] } else if dx > 0.0 { bed.0 - b[2] } else if dy < 0.0 { b[1] } else { bed.1 - b[3] };
        for (i, o) in self.doc.objs.iter().enumerate() {
            if self.sel.contains(&i) { continue; }
            let q = o.bounds();
            let overlap = if dx != 0.0 { q[1] < b[3] && q[3] > b[1] } else { q[0] < b[2] && q[2] > b[0] };
            if !overlap { continue; }
            let gap = if dx < 0.0 { b[0] - q[2] } else if dx > 0.0 { q[0] - b[2] } else if dy < 0.0 { b[1] - q[3] } else { q[1] - b[3] };
            if gap >= -1e-9 { d = d.min(gap); }
        }
        if d.abs() < 1e-9 { return; }
        self.keep();
        self.transform(&[1.0, 0.0, 0.0, 1.0, dx * d, dy * d]);
    }
    /// Moves the selected shapes one step up (or down) the drawing order.
    pub fn push_step(&mut self, up: bool) {
        if self.sel.is_empty() { return; }
        self.keep();
        let n = self.doc.objs.len();
        let mut s = self.sel.clone();
        s.sort();
        if up { s.reverse(); }
        for i in s {
            let j = if up { i + 1 } else { i.wrapping_sub(1) };
            if j >= n || self.sel.contains(&j) { continue; }
            self.doc.objs.swap(i, j);
            for k in self.sel.iter_mut() { if *k == i { *k = j; } }
        }
    }
    /// Turns each selected group of outlines into separate shapes.
    pub fn break_apart(&mut self) {
        if !self.sel.iter().any(|&i| matches!(self.doc.objs[i].kind, Kind::Multi { .. }) && !self.is_locked(i)) { return; }
        self.keep();
        let mut out = vec![];
        let mut sel = vec![];
        for (i, o) in std::mem::take(&mut self.doc.objs).into_iter().enumerate() {
            match (&o.kind, self.sel.contains(&i) && !o.locked) {
                (Kind::Multi { paths }, true) => for (p, c) in paths { sel.push(out.len()); out.push(Obj { kind: Kind::Path { pts: p.clone(), closed: *c }, ..o.clone() }); },
                _ => { if self.sel.contains(&i) { sel.push(out.len()); } out.push(o); }
            }
        }
        self.doc.objs = out;
        self.sel = sel;
    }
    /// Closes the selected open lines.
    pub fn close_paths(&mut self) {
        if !self.sel.iter().any(|&i| is_open(&self.doc.objs[i]) && !self.is_locked(i)) { return; }
        self.keep();
        for &i in &self.sel { if self.doc.objs[i].locked { continue; } match &mut self.doc.objs[i].kind { Kind::Path { pts, closed } if pts.len() > 2 => *closed = true, Kind::Multi { paths } => for p in paths.iter_mut() { if p.0.len() > 2 { p.1 = true; } }, _ => {} } }
    }
    /// Reverses the direction the laser follows the selected lines.
    pub fn reverse(&mut self) {
        if !self.sel.iter().any(|&i| !self.is_locked(i)) { return; }
        self.keep();
        for &i in &self.sel {
            let o = &mut self.doc.objs[i];
            if o.locked { continue; }
            match &mut o.kind {
                Kind::Path { pts, .. } => pts.reverse(),
                Kind::Multi { paths } => for p in paths.iter_mut() { p.0.reverse(); },
                Kind::Image { .. } => {}
                _ => { let p = o.outlines().remove(0); o.kind = Kind::Path { pts: p.pts.into_iter().rev().collect(), closed: true }; o.at = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]; }
            }
        }
    }
    /// Removes shapes that exactly repeat an earlier one. Returns how many.
    pub fn delete_duplicates(&mut self) -> usize {
        let objs = &self.doc.objs;
        let dup: Vec<bool> = (0..objs.len()).map(|i| !objs[i].locked && (0..i).any(|j| objs[j].kind == objs[i].kind && objs[j].at.iter().zip(&objs[i].at).all(|(a, b)| (a - b).abs() < 1e-6))).collect();
        let n = dup.iter().filter(|d| **d).count();
        if n == 0 { return 0; }
        self.keep();
        let mut k = 0;
        self.doc.objs.retain(|_| { let keep = !dup[k]; k += 1; keep });
        self.sel.clear();
        n
    }
    /// Groups shapes whose boxes touch or overlap (the selection, or everything when nothing is selected).
    pub fn auto_group(&mut self) {
        let pool: Vec<usize> = if self.sel.is_empty() { (0..self.doc.objs.len()).collect() } else { self.sel.clone() };
        if pool.len() < 2 { return; }
        let b: Vec<[f64; 4]> = pool.iter().map(|&i| self.doc.objs[i].bounds()).collect();
        let mut root: Vec<usize> = (0..pool.len()).collect();
        fn find(r: &mut Vec<usize>, i: usize) -> usize { let mut i = i; while r[i] != i { r[i] = r[r[i]]; i = r[i]; } i }
        for i in 0..pool.len() { for j in i + 1..pool.len() { if b[i][0] <= b[j][2] && b[j][0] <= b[i][2] && b[i][1] <= b[j][3] && b[j][1] <= b[i][3] { let (a, c) = (find(&mut root, i), find(&mut root, j)); root[a] = c; } } }
        self.keep();
        let mut next = self.next_group();
        let mut ids: Vec<(usize, u32)> = vec![];
        for k in 0..pool.len() {
            let r = find(&mut root, k);
            let alone = (0..pool.len()).filter(|&m| find(&mut root, m) == r).count() == 1;
            self.doc.objs[pool[k]].group = if alone { None } else { Some(match ids.iter().find(|x| x.0 == r) { Some(x) => x.1, None => { ids.push((r, next)); next += 1; next - 1 } }) };
        }
    }
    /// The closed outlines of a shape, on the bed.
    fn rings(&self, i: usize) -> Rings { self.doc.objs[i].outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts).collect() }
    fn closed_sel(&self) -> Vec<usize> { self.sel.iter().copied().filter(|&i| !matches!(self.doc.objs[i].kind, Kind::Image { .. }) && !self.rings(i).is_empty()).collect() }
    /// A closed shape (not a picture or an open line), so it can be combined with others.
    pub fn is_closed(&self, i: usize) -> bool { !matches!(self.doc.objs[i].kind, Kind::Image { .. }) && !self.rings(i).is_empty() }
    /// Locked shapes are never changed or removed by a shape tool ("stops the shape being moved, sized or changed").
    fn is_locked(&self, i: usize) -> bool { self.doc.objs.get(i).is_some_and(|o| o.locked) }
    fn refuse_locked(&self, s: &[usize]) -> Result<(), String> {
        if s.iter().any(|&i| self.is_locked(i)) { Err("A selected shape is locked, so it cannot be changed.\nHow to fix it: Arrange > Unlock Selected Shapes (or untick Locked in Shape Properties), then try again.".into()) } else { Ok(()) }
    }
    /// Removes shapes `gone` and adds `new` (selected). Call `keep` first.
    fn swap_in(&mut self, gone: &[usize], new: Vec<Obj>) {
        let mut k = 0;
        self.doc.objs.retain(|_| { let keep = !gone.contains(&k); k += 1; keep });
        let n = self.doc.objs.len();
        self.doc.objs.extend(new);
        self.sel = (n..self.doc.objs.len()).collect();
    }
    fn shape_of(rings: Rings, layer: usize, opts: ShapeOpts) -> Obj { Obj { kind: Kind::Multi { paths: rings.into_iter().map(|r| (r, true)).collect() }, at: ID, layer, group: None, locked: false, opts } }
    /// The shape settings a new shape made from shapes `s` keeps: theirs, and if they differ, the first one's cut
    /// order with the lowest Power Scale (a tool never makes anything burn hotter than it did).
    fn opts_of(&self, s: &[usize]) -> ShapeOpts {
        let v: Vec<ShapeOpts> = s.iter().filter_map(|&i| self.doc.objs.get(i)).map(|o| o.opts.clone()).collect();
        let Some(first) = v.first().cloned() else { return ShapeOpts::default() };
        ShapeOpts { priority: first.priority, power_scale: v.iter().map(|o| o.power_scale).fold(first.power_scale, f64::min), see_through: first.see_through, name: String::new(), hide: false, measures: vec![], hole: false, parts: vec![] }
    }

    /// Weld: all the selected closed shapes become one outline.
    pub fn weld(&mut self) -> Result<usize, String> {
        let s = self.closed_sel();
        if s.len() < 2 { return Err("Select two or more closed shapes to weld.".into()); }
        self.refuse_locked(&s)?;
        let r = shapeops::union_all(&s.iter().map(|&i| self.rings(i)).collect::<Vec<_>>());
        let layer = self.doc.objs[s[0]].layer;
        self.keep();
        let opts = self.opts_of(&s);
        self.swap_in(&s, vec![Self::shape_of(r, layer, opts)]);
        Ok(1)
    }
    /// Union, subtract (second-selected cut out of first-selected) or intersect two closed shapes.
    pub fn boolean(&mut self, op: Bool) -> Result<usize, String> {
        if self.closed_sel().len() != 2 { return Err("Select exactly two closed shapes (the first one you click, then the second).".into()); }
        self.combine(op)
    }
    /// The same for two or more closed shapes: all joined, the others cut out of the first (or the first cut out of
    /// the others), or only what all of them share.
    pub fn combine(&mut self, op: Bool) -> Result<usize, String> {
        let s = self.closed_sel();
        if s.len() < 2 { return Err("Select two or more closed shapes.".into()); }
        self.refuse_locked(&s)?;
        let all: Vec<Rings> = s.iter().map(|&i| self.rings(i)).collect();
        let r = match op { Bool::Union => shapeops::union_all(&all), Bool::Subtract => shapeops::subtract(&all[0], &shapeops::union_all(&all[1..])), Bool::SubtractOther => shapeops::subtract(&shapeops::union_all(&all[1..]), &all[0]), Bool::Intersect => all[1..].iter().fold(all[0].clone(), |r, x| shapeops::intersect(&r, x)) };
        if r.is_empty() { return Err("That leaves nothing (the shapes do not overlap that way).\n\nHow to fix it: move the shapes so they overlap, or choose the other order (click the shape to keep first).".into()); }
        let layer = self.doc.objs[s[0]].layer;
        self.keep();
        let opts = self.opts_of(&s);
        self.swap_in(&s, vec![Self::shape_of(r, layer, opts)]);
        Ok(1)
    }
    /// Merge: the selected closed shapes become one shape, with the shapes marked as holes cut out of the rest. The
    /// shapes it was made from are kept inside it, so Unmerge gives them back.
    pub fn merge(&mut self) -> Result<usize, String> {
        let s = self.closed_sel();
        if s.len() < 2 { return Err("Select two or more closed shapes to merge.".into()); }
        self.refuse_locked(&s)?;
        let (holes, solids): (Vec<usize>, Vec<usize>) = s.iter().copied().partition(|&i| self.doc.objs[i].opts.hole);
        if solids.is_empty() { return Err("All the selected shapes are holes, so nothing would be left.\n\nHow to fix it: select a solid shape too, or turn one back with Arrange > Make Solid.".into()); }
        let all = |v: &[usize]| shapeops::union_all(&v.iter().map(|&i| self.rings(i)).collect::<Vec<_>>());
        let solid = all(&solids);
        let r = if holes.is_empty() { solid } else { shapeops::subtract(&solid, &all(&holes)) };
        if r.is_empty() { return Err("The holes cover the solid shapes completely, so nothing would be left.\n\nHow to fix it: move the holes so they only cover part of the solid shapes.".into()); }
        let layer = self.doc.objs[solids[0]].layer;
        self.keep();
        let mut opts = self.opts_of(&solids);
        opts.parts = s.iter().map(|&i| { let mut o = self.doc.objs[i].clone(); o.group = None; o }).collect();
        self.swap_in(&s, vec![Self::shape_of(r, layer, opts)]);
        Ok(1)
    }
    /// Whether any selected shape is a merged one that Unmerge can take apart.
    pub fn has_merged(&self) -> bool { self.sel.iter().any(|&i| self.doc.objs.get(i).is_some_and(|o| !o.opts.parts.is_empty())) }
    /// Unmerge: each selected merged shape is replaced by the shapes it was made from, moved, turned and sized the
    /// way the merged shape has been since. Returns how many shapes came back.
    pub fn unmerge(&mut self) -> Result<usize, String> {
        let s: Vec<usize> = self.sel.iter().copied().filter(|&i| self.doc.objs.get(i).is_some_and(|o| !o.opts.parts.is_empty())).collect();
        if s.is_empty() { return Err("Select a merged shape first (one made with Arrange > Merge).".into()); }
        self.refuse_locked(&s)?;
        self.keep();
        let layers = self.doc.layers.len();
        let mut back = vec![];
        for &i in &s {
            let o = &self.doc.objs[i];
            for p in &o.opts.parts { let mut q = p.clone(); q.at = mul(&o.at, &p.at); if q.layer >= layers { q.layer = o.layer; } back.push(q); }
        }
        let n = back.len();
        self.swap_in(&s, back);
        Ok(n)
    }
    /// Make Hole / Make Solid: marks the selected shapes as holes, or, when they all are holes already, as solid.
    pub fn toggle_hole(&mut self) -> Option<bool> {
        if self.sel.is_empty() { return None; }
        let v = !self.sel.iter().all(|&i| self.doc.objs[i].opts.hole);
        self.keep();
        for &i in &self.sel { self.doc.objs[i].opts.hole = v; }
        Some(v)
    }
    /// Stencil bridges: for every middle that would fall out when the selection is cut (the inside of the O, the
    /// A and the B), a strip `width` mm wide is left uncut through it, up and down (or across), from edge to edge of
    /// the letter around it. Returns how many middles were bridged.
    pub fn stencil_bridges(&mut self, width: f64, across: bool) -> Result<usize, String> {
        if !(0.05..=100.0).contains(&width) { return Err("The bridge width must be between 0.05 and 100 mm.".into()); }
        let s = self.closed_sel();
        if s.is_empty() { return Err("Select the shapes or text to make into a stencil first (closed shapes only).".into()); }
        self.refuse_locked(&s)?;
        // The outlines with a bridge through every middle that would drop out, and how many middles there were.
        let bridge = |rings: &Rings| -> (Rings, usize) {
            let area = |v: &Vec<Pt>| (0..v.len()).map(|q| { let (a, b) = (v[q], v[(q + 1) % v.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>().abs();
            let bb = |v: &Vec<Pt>| v.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, q| [a[0].min(q.0), a[1].min(q.1), a[2].max(q.0), a[3].max(q.1)]);
            let h = width / 2.0;
            let mut bands: Rings = vec![];
            for (k, r) in rings.iter().enumerate() {
                // How many other outlines this one is inside: odd means its inside is not cut, so it would drop out.
                let around: Vec<usize> = (0..rings.len()).filter(|&j| j != k && geom::inside(&rings[j], r[0])).collect();
                if around.len() % 2 == 0 { continue; }
                // The letter around it: the smallest outline it is inside.
                let Some(&p) = around.iter().min_by(|a, b| area(&rings[**a]).total_cmp(&area(&rings[**b]))) else { continue };
                let (me, outer) = (bb(r), bb(&rings[p]));
                bands.push(if across {
                    let y = (me[1] + me[3]) / 2.0;
                    vec![(outer[0] - 1.0, y - h), (outer[2] + 1.0, y - h), (outer[2] + 1.0, y + h), (outer[0] - 1.0, y + h)]
                } else {
                    let x = (me[0] + me[2]) / 2.0;
                    vec![(x - h, outer[1] - 1.0), (x + h, outer[1] - 1.0), (x + h, outer[3] + 1.0), (x - h, outer[3] + 1.0)]
                });
            }
            let n = bands.len();
            if n == 0 { return (vec![], 0); }
            (shapeops::subtract(rings, &shapeops::union_all(&bands.into_iter().map(|b| vec![b]).collect::<Vec<_>>())), n)
        };
        let mut n = 0;
        let mut new = vec![];
        let mut rest = vec![];
        for &i in &s {
            let (cut, k) = bridge(&self.rings(i));
            if k > 0 { n += k; new.push((i, cut)); } else { rest.push(i); }
        }
        // A middle drawn as its own shape (an O made of two circles): shapes that sit inside one another are
        // cut together as one shape. Shapes that do not touch are never joined.
        let rings: Vec<Rings> = rest.iter().map(|&i| self.rings(i)).collect();
        let within = |a: &Rings, b: &Rings| a.iter().any(|r| b.iter().any(|q| geom::inside(q, r[0])));
        let mut team: Vec<usize> = (0..rest.len()).collect();
        fn top(t: &mut [usize], mut x: usize) -> usize { while t[x] != x { t[x] = t[t[x]]; x = t[x]; } x }
        for a in 0..rest.len() {
            for b in a + 1..rest.len() {
                if within(&rings[a], &rings[b]) || within(&rings[b], &rings[a]) { let (x, y) = (top(&mut team, a), top(&mut team, b)); team[x] = y; }
            }
        }
        let mut gone = vec![];
        let mut joined = vec![];
        for lead in 0..rest.len() {
            let members: Vec<usize> = (0..rest.len()).filter(|&k| top(&mut team, k) == lead).collect();
            if members.len() < 2 { continue; }
            let all: Rings = members.iter().flat_map(|&k| rings[k].clone()).collect();
            let (cut, k) = bridge(&all);
            if k == 0 { continue; }
            n += k;
            let ids: Vec<usize> = members.iter().map(|&m| rest[m]).collect();
            joined.push(Self::shape_of(cut, self.doc.objs[ids[0]].layer, self.opts_of(&ids)));
            gone.extend(ids);
        }
        if n == 0 { return Err("Nothing would fall out of these shapes, so they need no bridges.\n\nHow to fix it: select the letters or shapes that have middles (like O, A, B or a ring).".into()); }
        self.keep();
        for (i, cut) in new {
            let o = &mut self.doc.objs[i];
            let opts = o.opts.clone();
            *o = Obj { group: o.group, ..Self::shape_of(cut, o.layer, opts) };
        }
        if !gone.is_empty() {
            // Keep the rest of the selection selected, as well as the joined shapes.
            let kept: Vec<usize> = s.iter().filter(|i| !gone.contains(i)).map(|&i| i - gone.iter().filter(|&&g| g < i).count()).collect();
            self.swap_in(&gone, joined);
            self.sel.extend(kept);
            self.sel.sort_unstable();
        }
        Ok(n)
    }

    /// The closed shapes a knife or eraser works on: the selected ones, or with nothing selected every unlocked closed
    /// shape on a shown layer whose box `hit` touches.
    fn cut_targets(&self, hit: [f64; 4]) -> Vec<usize> {
        let meets = |b: [f64; 4]| b[0] <= hit[2] && b[2] >= hit[0] && b[1] <= hit[3] && b[3] >= hit[1];
        let pool: Vec<usize> = if self.sel.is_empty() { (0..self.doc.objs.len()).filter(|&i| !self.doc.objs[i].locked && !self.doc.hidden.get(self.doc.objs[i].layer).copied().unwrap_or(false)).collect() } else { self.sel.clone() };
        pool.into_iter().filter(|&i| !matches!(self.doc.objs[i].kind, Kind::Image { .. }) && !self.rings(i).is_empty() && meets(self.doc.objs[i].bounds())).collect()
    }

    /// Knife: cuts closed shapes in two along the straight line through `a` and `b` (each shape the line crosses is
    /// cut all the way across). The selected shapes, or with none selected every closed shape the line crosses.
    /// Returns how many shapes were cut.
    pub fn knife(&mut self, a: Pt, b: Pt) -> Result<usize, String> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if !(len > 1e-6 && len.is_finite()) { return Err("Drag a line across the shapes to cut.".into()); }
        let (ux, uy) = (dx / len, dy / len);
        let crosses = |r: &[Pt]| (0..r.len()).any(|k| segments_cross(a, b, r[k], r[(k + 1) % r.len()]));
        let hit = [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)];
        let targets: Vec<usize> = self.cut_targets(hit).into_iter().filter(|&i| self.rings(i).iter().any(|r| crosses(r))).collect();
        if targets.is_empty() { return Err("The line does not cross any closed shape.\nHow to fix it: drag the knife right across the shapes you want to cut (select them first to cut only those).".into()); }
        self.refuse_locked(&targets)?;
        // Everything on the left of the line (a very large area), and the shape's parts in and out of it.
        let big = 1.0e6;
        let left: Rings = vec![vec![(a.0 - ux * big, a.1 - uy * big), (b.0 + ux * big, b.1 + uy * big), (b.0 + ux * big - uy * big, b.1 + uy * big + ux * big), (a.0 - ux * big - uy * big, a.1 - uy * big + ux * big)]];
        let (mut gone, mut new) = (vec![], vec![]);
        for &i in &targets {
            let rings = self.rings(i);
            let (layer, opts) = (self.doc.objs[i].layer, self.doc.objs[i].opts.clone());
            let parts: Vec<Rings> = [shapeops::intersect(&rings, &left), shapeops::subtract(&rings, &left)].into_iter().filter(|r| !r.is_empty()).collect();
            if parts.len() < 2 { continue; }
            gone.push(i);
            new.extend(parts.into_iter().map(|r| Self::shape_of(r, layer, opts.clone())));
        }
        if gone.is_empty() { return Err("The line does not cut any closed shape in two.\nHow to fix it: drag the knife right across the shape.".into()); }
        self.keep();
        let n = gone.len();
        // The pieces are selected, ready to move apart.
        self.swap_in(&gone, new);
        Ok(n)
    }

    /// Eraser: takes a stroke `width` mm wide along `pts` out of shapes (the selected ones, or with none selected
    /// every shape it touches): out of closed shapes' area, and out of open lines, which are split where it crosses.
    /// A shape erased completely is removed. Returns how many changed.
    pub fn erase_stroke(&mut self, pts: &[Pt], width: f64) -> Result<usize, String> {
        if pts.is_empty() || !(width > 0.0 && width.is_finite()) { return Err("Drag the eraser over the shapes.".into()); }
        let mut line = pts.to_vec();
        // A click (one point) erases a round dot.
        if line.len() == 1 { line.push((line[0].0 + 1e-3, line[0].1)); }
        let brush = shapeops::outline_line(&line, width / 2.0, Corner::Round);
        let bb = brush.iter().flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        // Closed shapes lose the area under the stroke; open lines lose the parts under it (split where it crosses).
        let has_open = |o: &Obj| o.outlines().iter().any(|p| !p.closed && p.pts.len() > 1);
        let meets = |b: [f64; 4]| b[0] <= bb[2] && b[2] >= bb[0] && b[1] <= bb[3] && b[3] >= bb[1];
        let mut targets = self.cut_targets(bb);
        let pool: Vec<usize> = if self.sel.is_empty() { (0..self.doc.objs.len()).filter(|&i| !self.doc.objs[i].locked && !self.doc.hidden.get(self.doc.objs[i].layer).copied().unwrap_or(false)).collect() } else { self.sel.clone() };
        for i in pool { if !targets.contains(&i) && !matches!(self.doc.objs[i].kind, Kind::Image { .. }) && has_open(&self.doc.objs[i]) && meets(self.doc.objs[i].bounds()) { targets.push(i); } }
        targets.sort_unstable();
        let step = (width / 10.0).clamp(0.02, 1.0);
        let mut changed = vec![];
        for &i in &targets {
            let rings = self.rings(i);
            let left = if rings.is_empty() { vec![] } else { shapeops::subtract(&rings, &brush) };
            let mut hit = (shapeops::area(&left) - shapeops::area(&rings)).abs() > 1e-9;
            let mut opens = vec![];
            for p in self.doc.objs[i].outlines().into_iter().filter(|p| !p.closed && p.pts.len() > 1) {
                match open_left(&p.pts, &brush, step) { Some(v) => { hit = true; opens.extend(v); } None => opens.push(p.pts) }
            }
            if hit { changed.push((i, left, opens)); }
        }
        if changed.is_empty() { return Ok(0); }
        self.refuse_locked(&changed.iter().map(|c| c.0).collect::<Vec<_>>())?;
        self.keep();
        let n = changed.len();
        let gone: Vec<usize> = changed.iter().map(|c| c.0).collect();
        let new = changed.into_iter().filter(|c| !c.1.is_empty() || !c.2.is_empty()).map(|(i, left, opens)| {
            let mut o = Self::shape_of(left, self.doc.objs[i].layer, self.doc.objs[i].opts.clone());
            if let Kind::Multi { paths } = &mut o.kind { paths.extend(opens.into_iter().map(|p| (p, false))); }
            o
        }).collect();
        self.swap_in(&gone, new);
        Ok(n)
    }

    /// Cuts overlapping closed shapes into separate pieces along each other's edges.
    pub fn cut_shapes(&mut self) -> Result<usize, String> {
        let s = self.closed_sel();
        if s.len() < 2 { return Err("Select two or more overlapping closed shapes.".into()); }
        self.refuse_locked(&s)?;
        let pieces = shapeops::cut_apart(&s.iter().map(|&i| self.rings(i)).collect::<Vec<_>>());
        let layer = self.doc.objs[s[0]].layer;
        let n = pieces.len();
        self.keep();
        let opts = self.opts_of(&s);
        self.swap_in(&s, pieces.into_iter().map(|r| Self::shape_of(r, layer, opts.clone())).collect());
        Ok(n)
    }
    /// New outlines `dist` mm outside (+) or inside (-) the selection; open lines get an outline all round.
    pub fn offset(&mut self, dist: f64, both: bool, corner: Corner, delete: bool) -> Result<usize, String> {
        if self.sel.is_empty() || dist == 0.0 || !dist.is_finite() { return Err("Select shapes and choose a distance.".into()); }
        let mut new = vec![];
        let mut used = vec![];
        for &i in &self.sel {
            let o = &self.doc.objs[i];
            if matches!(o.kind, Kind::Image { .. }) { continue; }
            let rings = self.rings(i);
            let mut out: Rings = vec![];
            if !rings.is_empty() {
                out.extend(shapeops::offset(&rings, dist, corner));
                if both { out.extend(shapeops::offset(&rings, -dist, corner)); }
            }
            for p in o.outlines().into_iter().filter(|p| !p.closed) { out.extend(shapeops::outline_line(&p.pts, dist.abs(), corner)); }
            if !out.is_empty() { new.push(Self::shape_of(out, o.layer, o.opts.clone())); used.push(i); }
        }
        if new.is_empty() { return Err("Nothing was left (shrinking by that much removes the shapes).".into()); }
        let n = new.len();
        self.keep();
        // "Delete the original shapes" leaves locked ones where they are.
        if delete { let gone: Vec<usize> = used.into_iter().filter(|&i| !self.is_locked(i)).collect(); self.swap_in(&gone, new); } else { self.swap_in(&[], new); }
        Ok(n)
    }
    /// Corner Radius: rounds (or hollows, or cuts) the sharp corners of the selected shapes, `r` mm in size.
    /// Rectangles, polygons and stars become ordinary lines; ellipses, pictures, text and sketches are left alone.
    /// Returns how many shapes and corners changed.
    pub fn corner_radius(&mut self, r: f64, style: crate::corners::Style) -> Result<(usize, usize), String> {
        if !(r > 0.0 && r.is_finite()) { return Err("Choose a radius bigger than 0.".into()); }
        let mut new: Vec<(usize, Kind)> = vec![];
        let mut corners = 0;
        for &i in &self.sel {
            let o = &self.doc.objs[i];
            if o.locked || !matches!(o.kind, Kind::Rect { .. } | Kind::Polygon { .. } | Kind::Star { .. } | Kind::Path { .. } | Kind::Multi { .. }) { continue; }
            let mut n = 0;
            let paths: Vec<(Vec<Pt>, bool)> = o.outlines().into_iter().map(|p| { let (q, k) = crate::corners::shape_corners(&p.pts, p.closed, r, style); n += k; (q, p.closed) }).collect();
            if n == 0 { continue; }
            corners += n;
            new.push((i, if paths.len() == 1 { let (pts, closed) = paths.into_iter().next().unwrap_or_default(); Kind::Path { pts, closed } } else { Kind::Multi { paths } }));
        }
        if new.is_empty() { return Err("No sharp corners were found in the selected shapes (curves, ellipses, pictures, text and sketches are left alone; locked shapes are not changed).".into()); }
        self.keep();
        let shapes = new.len();
        for (i, k) in new { let o = &mut self.doc.objs[i]; o.kind = k; o.at = ID; }
        Ok((shapes, corners))
    }
    /// Remove Shared Edges: where selected shapes' outlines run along each other (within `tol` mm), the line is
    /// kept once. Only shapes on Line layers (cuts) are changed: on Fill layers an open outline would not fill.
    /// Returns how many shapes changed and the length of line taken out (mm).
    pub fn remove_shared_edges(&mut self, tol: f64) -> Result<(usize, f64), String> {
        let idx: Vec<usize> = self.sel.iter().copied().filter(|&i| { let o = &self.doc.objs[i]; !o.locked && !matches!(o.kind, Kind::Image { .. }) && self.doc.layers.get(o.layer).is_some_and(|l| l.mode == burnworks_job::model::Mode::Line) }).collect();
        if idx.len() < 2 { return Err("Select two or more shapes on Line (cut) layers whose edges touch.\n\nShapes on Fill or Picture layers are left alone, because an outline with a gap cannot be filled.".into()); }
        let shapes: Vec<Vec<(Vec<Pt>, bool)>> = idx.iter().map(|&i| self.doc.objs[i].outlines().into_iter().map(|p| (p.pts, p.closed)).collect()).collect();
        let (out, changed, removed) = crate::shared_edges::remove_shared(&shapes, tol.max(0.001));
        let n = changed.iter().filter(|c| **c).count();
        if n == 0 { return Err("No shared edges were found. Edges count as shared when they lie on top of each other (within the tolerance).\n\nHow to fix it: nest with Padding 0, or make the tolerance a little bigger.".into()); }
        self.keep();
        for ((&i, lines), ch) in idx.iter().zip(out).zip(changed) {
            if !ch { continue; }
            let o = &mut self.doc.objs[i];
            o.kind = Kind::Multi { paths: lines };
            o.at = ID;
        }
        Ok((n, removed))
    }
    /// Turns rectangles, ellipses, polygons and stars into ordinary editable lines.
    pub fn convert_to_path(&mut self) -> usize {
        let s: Vec<usize> = self.sel.iter().copied().filter(|&i| !self.is_locked(i) && matches!(self.doc.objs[i].kind, Kind::Rect { .. } | Kind::Ellipse { .. } | Kind::Polygon { .. } | Kind::Star { .. } | Kind::Text { .. })).collect();
        if s.is_empty() { return 0; }
        self.keep();
        for &i in &s {
            let o = &mut self.doc.objs[i];
            let mut v = o.outlines();
            o.kind = if matches!(o.kind, Kind::Text { .. }) { Kind::Multi { paths: v.into_iter().map(|p| (p.pts, p.closed)).collect() } } else { let p = v.remove(0); Kind::Path { pts: p.pts, closed: p.closed } };
            o.at = ID;
        }
        s.len()
    }
    /// The selected lines as plain (points, closed) lists, and which shapes they came from.
    pub(crate) fn lines_sel(&self) -> (Vec<usize>, Vec<(Vec<Pt>, bool)>, usize) {
        let s: Vec<usize> = self.sel.iter().copied().filter(|&i| !self.is_locked(i) && matches!(self.doc.objs[i].kind, Kind::Path { .. } | Kind::Multi { .. })).collect();
        let lines = s.iter().flat_map(|&i| self.doc.objs[i].outlines()).map(|p| (p.pts, p.closed)).collect();
        (s.clone(), lines, s.first().map(|&i| self.doc.objs[i].layer).unwrap_or(0))
    }
    pub(crate) fn put_lines(&mut self, gone: &[usize], lines: Vec<(Vec<Pt>, bool)>, layer: usize) {
        let opts = self.opts_of(gone);
        self.keep();
        let new = lines.into_iter().filter(|l| l.0.len() > 1).map(|(pts, closed)| Obj { kind: Kind::Path { pts, closed }, at: ID, layer, group: None, locked: false, opts: opts.clone() }).collect();
        self.swap_in(gone, new);
    }
    /// Closes selected open lines whose ends are within `tol` mm. Returns how many were closed.
    pub fn close_within(&mut self, tol: f64) -> usize {
        let (s, mut lines, layer) = self.lines_sel();
        let n = shapeops::close_near(&mut lines, tol);
        if n > 0 { self.put_lines(&s, lines, layer); }
        n
    }
    /// Joins selected lines whose ends meet within `tol` mm. Returns how many lines are left.
    pub fn auto_join(&mut self, tol: f64) -> (usize, usize) {
        let (s, lines, layer) = self.lines_sel();
        let before = lines.len();
        let j = shapeops::join_lines(lines, tol);
        let after = j.len();
        if after < before || j.iter().filter(|l| l.1).count() > 0 { self.put_lines(&s, j, layer); }
        (before, after)
    }
    /// Removes points that add nothing (within `tol` mm of a straight line). Returns points removed.
    pub fn optimize(&mut self, tol: f64) -> usize {
        let (s, lines, layer) = self.lines_sel();
        let before: usize = lines.iter().map(|l| l.0.len()).sum();
        let t: Vec<(Vec<Pt>, bool)> = lines.into_iter().map(|(p, c)| (shapeops::tidy(&p, c, tol), c)).collect();
        let after: usize = t.iter().map(|l| l.0.len()).sum();
        if after < before { self.put_lines(&s, t, layer); }
        before - after
    }
    /// Smooths the selected lines: each round cuts every corner (a quarter of the way along each side), so jagged
    /// traces become flowing curves. Open lines keep their two ends. Returns how many lines were smoothed.
    pub fn smooth(&mut self, rounds: u32) -> usize {
        if rounds == 0 { return 0; }
        let (s, lines, layer) = self.lines_sel();
        if lines.is_empty() { return 0; }
        let n = lines.len();
        let t: Vec<(Vec<Pt>, bool)> = lines.into_iter().map(|(mut p, closed)| {
            for _ in 0..rounds.min(6) {
                if p.len() < 3 || p.len() > 200_000 { break; }
                let m = p.len();
                let mut q = Vec::with_capacity(m * 2);
                if !closed { q.push(p[0]); }
                let last = if closed { m } else { m - 1 };
                for k in 0..last {
                    let (a, b) = (p[k], p[(k + 1) % m]);
                    q.push((0.75 * a.0 + 0.25 * b.0, 0.75 * a.1 + 0.25 * b.1));
                    q.push((0.25 * a.0 + 0.75 * b.0, 0.25 * a.1 + 0.75 * b.1));
                }
                if !closed { q.push(p[m - 1]); }
                p = q;
            }
            (p, closed)
        }).collect();
        self.put_lines(&s, t, layer);
        n
    }
    /// A new line stretched tight round the whole selection, on `layer`.
    pub fn rubber_band(&mut self, layer: usize) -> bool {
        let pts: Vec<Pt> = self.sel.iter().flat_map(|&i| self.doc.objs[i].outlines()).flat_map(|p| p.pts).collect();
        let h = shapeops::rubber_band(&pts);
        if h.len() < 3 { return false; }
        self.add(Obj { kind: Kind::Path { pts: h, closed: true }, at: ID, layer, group: None, locked: false, opts: Default::default() });
        true
    }
    /// Copies of the selection in `cols` by `rows`, with `gap` mm between copies.
    pub fn grid_array(&mut self, cols: u32, rows: u32, gap: (f64, f64)) -> usize { self.grid_array_with(cols, rows, gap, GridOpts::default()) }
    /// Grid / Array with its options: alternate rows or columns shifted by half a step or mirrored, and the copies
    /// going left instead of right, or up instead of down.
    pub fn grid_array_with(&mut self, cols: u32, rows: u32, gap: (f64, f64), g: GridOpts) -> usize {
        let Some(b) = self.bounds() else { return 0 };
        if cols * rows < 2 || cols * rows > 10_000 { return 0; }
        let (w, h) = (b[2] - b[0] + gap.0, b[3] - b[1] + gap.1);
        let mid = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let src: Vec<Obj> = self.sel.iter().map(|&i| self.doc.objs[i].clone()).collect();
        self.keep();
        let mut n = 0;
        let (sx, sy) = (if g.reverse_x { -1.0 } else { 1.0 }, if g.reverse_y { -1.0 } else { 1.0 });
        for r in 0..rows { for c in 0..cols {
            if r == 0 && c == 0 { continue; }
            let dx = sx * (c as f64 * w + if g.shift_rows && r % 2 == 1 { w / 2.0 } else { 0.0 });
            let dy = -sy * (r as f64 * h + if g.shift_cols && c % 2 == 1 { h / 2.0 } else { 0.0 });
            let flip = [if g.mirror_cols && c % 2 == 1 { -1.0 } else { 1.0 }, if g.mirror_rows && r % 2 == 1 { -1.0 } else { 1.0 }];
            let m = mul(&[1.0, 0.0, 0.0, 1.0, dx, dy], &about(mid, [flip[0], 0.0, 0.0, flip[1], 0.0, 0.0]));
            for o in &src { let mut o = o.clone(); o.at = mul(&m, &o.at); o.group = None; self.doc.objs.push(o); n += 1; }
        } }
        n
    }
    /// `count` copies round a centre (the selection's own centre plus `radius` up), from `start` to `end` degrees.
    pub fn circular_array(&mut self, count: u32, centre: Pt, start: f64, end: f64, turn: bool) -> usize {
        let Some(b) = self.bounds() else { return 0 };
        if !(2..=1000).contains(&count) { return 0; }
        let me = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let full = ((end - start).abs() - 360.0).abs() < 1e-9;
        let step = (end - start) / if full { count } else { count - 1 } as f64;
        let src: Vec<Obj> = self.sel.iter().map(|&i| self.doc.objs[i].clone()).collect();
        self.keep();
        let mut n = 0;
        for k in 1..count {
            let a = (step * k as f64).to_radians();
            let m = if turn { about(centre, [a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0]) } else {
                let (dx, dy) = (me.0 - centre.0, me.1 - centre.1);
                [1.0, 0.0, 0.0, 1.0, centre.0 + dx * a.cos() - dy * a.sin() - me.0, centre.1 + dx * a.sin() + dy * a.cos() - me.1]
            };
            for o in &src { let mut o = o.clone(); o.at = mul(&m, &o.at); o.group = None; self.doc.objs.push(o); n += 1; }
        }
        n
    }
    /// Copies of the selected shapes spaced evenly along the last selected line.
    pub fn copy_along(&mut self, count: u32, turn: bool) -> Result<usize, String> { self.copy_along_with(count, turn, None, 100.0) }
    /// Copy Along Path with its options: `spacing` (mm between copies along the line) instead of a number of
    /// copies, and `scale` (percent) for the copies.
    pub fn copy_along_with(&mut self, count: u32, turn: bool, spacing: Option<f64>, scale: f64) -> Result<usize, String> {
        if self.sel.len() < 2 { return Err("Select the shapes to copy, then the line to copy them along (last).".into()); }
        if !(1.0..=1000.0).contains(&scale) { return Err("Scale must be 1 to 1000%.\n\nHow to fix it: type a scale from 1 to 1000.".into()); }
        let count = match spacing {
            Some(s) => {
                if !(s >= 0.1) { return Err("Space between copies must be at least 0.1 mm.\n\nHow to fix it: type a larger space.".into()); }
                let path_i = *self.sel.last().unwrap();
                let p = self.doc.objs[path_i].outlines().remove(0);
                let len = shapeops::length(&p.pts, p.closed);
                let n = (len / s).floor() as u32 + if p.closed { 0 } else { 1 };
                if n > 1000 { return Err("That would make more than 1000 copies. Use a larger space.".into()); }
                n.max(1)
            }
            None => count,
        };
        if !(1..=1000).contains(&count) { return Err("Select the shapes to copy, then the line to copy them along (last).".into()); }
        let path_i = *self.sel.last().unwrap();
        let path = self.doc.objs[path_i].outlines().remove(0);
        let len = shapeops::length(&path.pts, path.closed);
        if len < 1e-6 { return Err("The last selected line has no length.".into()); }
        let src: Vec<usize> = self.sel[..self.sel.len() - 1].to_vec();
        let b = src.iter().map(|&i| self.doc.objs[i].bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let me = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let objs: Vec<Obj> = src.iter().map(|&i| self.doc.objs[i].clone()).collect();
        self.keep();
        let n = if path.closed { count } else { count.max(2) };
        let mut made = 0;
        for k in 0..n {
            let t = match spacing { Some(s) => s * k as f64, None => len * k as f64 / if path.closed { n } else { n - 1 } as f64 };
            let Some((p, a)) = shapeops::along(&path.pts, path.closed, t) else { continue };
            let m = if turn { mul(&[1.0, 0.0, 0.0, 1.0, p.0, p.1], &mul(&[a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0], &[1.0, 0.0, 0.0, 1.0, -me.0, -me.1])) } else { [1.0, 0.0, 0.0, 1.0, p.0 - me.0, p.1 - me.1] };
            let k = scale / 100.0;
            let m = mul(&m, &about(me, [k, 0.0, 0.0, k, 0.0, 0.0]));
            for o in &objs { let mut o = o.clone(); o.at = mul(&m, &o.at); o.group = None; self.doc.objs.push(o); made += 1; }
        }
        Ok(made)
    }
    /// Turns shape `i` into plain lines on the bed (so its points can be edited). Call `keep` first.
    pub fn bake(&mut self, i: usize) -> bool {
        let o = &mut self.doc.objs[i];
        if matches!(o.kind, Kind::Image { .. }) { return false; }
        if !matches!(o.kind, Kind::Multi { .. }) || o.at != ID {
            o.kind = Kind::Multi { paths: o.outlines().into_iter().map(|p| (p.pts, p.closed)).collect() };
            o.at = ID;
        }
        true
    }
    fn paths_mut(&mut self, i: usize) -> Option<&mut Vec<(Vec<Pt>, bool)>> { match &mut self.doc.objs.get_mut(i)?.kind { Kind::Multi { paths } => Some(paths), _ => None } }
    /// Moves point `k` of line `j` of shape `i` (already baked).
    pub fn move_node(&mut self, i: usize, j: usize, k: usize, to: Pt) { if self.is_locked(i) { return; } if let Some(p) = self.paths_mut(i).and_then(|v| v.get_mut(j)).and_then(|l| l.0.get_mut(k)) { *p = to; } }
    /// Adds a point on line `j` of shape `i` after point `k`.
    pub fn insert_node(&mut self, i: usize, j: usize, k: usize, at: Pt) { if self.is_locked(i) || i >= self.doc.objs.len() { return; } self.keep(); self.bake(i); if let Some(l) = self.paths_mut(i).and_then(|v| v.get_mut(j)) { if k < l.0.len() { l.0.insert(k + 1, at); } } }
    /// Deletes a point (a line keeps at least two points; a closed one at least three).
    pub fn delete_node(&mut self, i: usize, j: usize, k: usize) -> bool {
        let ok = self.doc.objs.get(i).and_then(|o| o.outlines().into_iter().nth(j)).is_some_and(|l| k < l.pts.len() && l.pts.len() > if l.closed { 3 } else { 2 });
        if !ok || self.is_locked(i) { return false; }
        self.keep();
        self.bake(i);
        if let Some(l) = self.paths_mut(i).and_then(|v| v.get_mut(j)) { l.0.remove(k); }
        true
    }
    /// Breaks a line at a point: a closed line opens there; an open line splits in two.
    pub fn break_node(&mut self, i: usize, j: usize, k: usize) -> bool {
        let Some(l) = self.doc.objs.get(i).and_then(|o| o.outlines().into_iter().nth(j)) else { return false };
        let (pts, closed) = (l.pts, l.closed);
        if k >= pts.len() || (!closed && (k == 0 || k + 1 >= pts.len())) || self.is_locked(i) { return false; }
        self.keep();
        self.bake(i);
        let v = self.paths_mut(i).unwrap();
        if closed { let mut p: Vec<Pt> = pts[k..].iter().chain(&pts[..=k]).copied().collect(); p.dedup(); v[j] = (p, false); }
        else if k > 0 && k + 1 < pts.len() { v[j] = (pts[..=k].to_vec(), false); v.insert(j + 1, (pts[k..].to_vec(), false)); }
        true
    }
    /// Joins the two ends of line `j` of shape `i`.
    pub fn close_line(&mut self, i: usize, j: usize) { if i >= self.doc.objs.len() || self.is_locked(i) { return; } self.keep(); self.bake(i); if let Some(l) = self.paths_mut(i).and_then(|v| v.get_mut(j)) { if l.0.len() > 2 { l.1 = true; } } }

    /// Removes the stretch of a line between the crossings either side of point `q` (Trim).
    pub fn trim_at(&mut self, q: Pt, tol: f64) -> bool {
        let Some((i, j, t, len, cuts)) = self.cut_points(q, tol) else { return false };
        let closed = self.line(i, j).1;
        let (a, b) = match (cuts.iter().rev().find(|&&c| c < t - 1e-9), cuts.iter().find(|&&c| c > t + 1e-9)) {
            (Some(&a), Some(&b)) => (a, b),
            (None, Some(&b)) if closed => (*cuts.last().unwrap() - len, b),
            (Some(&a), None) if closed => (a, cuts[0] + len),
            (None, Some(&b)) => (0.0, b),
            (Some(&a), None) => (a, len),
            (None, None) => return false,
        };
        self.remove_stretch(i, j, a, b)
    }
    /// Leaves a gap of `size` mm centred on point `q` (Add Tabs): the laser does not burn there.
    pub fn tab_at(&mut self, q: Pt, tol: f64, size: f64) -> bool {
        let Some((i, j, t, _, _)) = self.cut_points(q, tol) else { return false };
        self.remove_stretch(i, j, t - size / 2.0, t + size / 2.0)
    }
    fn line(&self, i: usize, j: usize) -> (Vec<Pt>, bool) { let p = &self.doc.objs[i].outlines()[j]; (p.pts.clone(), p.closed) }
    /// The line under `q`, how far along it `q` is, its length, and where other lines cross it.
    fn cut_points(&self, q: Pt, tol: f64) -> Option<(usize, usize, f64, f64, Vec<f64>)> {
        let all: Vec<(usize, usize, Path)> = self.doc.objs.iter().enumerate().filter(|(_, o)| !matches!(o.kind, Kind::Image { .. })).flat_map(|(i, o)| o.outlines().into_iter().enumerate().map(move |(j, p)| (i, j, p))).collect();
        let (mut best, mut bd) = (None, tol);
        // Crossings with locked shapes count, but a locked shape's own line is never the one changed, nor one on a
        // hidden layer (you cannot see it).
        for (n, (i, _, p)) in all.iter().enumerate() { if self.doc.objs[*i].locked || self.doc.hidden.get(self.doc.objs[*i].layer).copied().unwrap_or(false) { continue; } let segs = if p.closed { p.pts.len() } else { p.pts.len().saturating_sub(1) }; for k in 0..segs { let dd = seg_dist(q, p.pts[k], p.pts[(k + 1) % p.pts.len()]); if dd <= bd { bd = dd; best = Some(n); } } }
        let n = best?;
        let (i, j, p) = &all[n];
        let segs = |p: &Path| -> Vec<(Pt, Pt)> { let m = p.pts.len(); (0..if p.closed { m } else { m.saturating_sub(1) }).map(|k| (p.pts[k], p.pts[(k + 1) % m])).collect() };
        let mine = segs(p);
        let mut at = 0.0;
        let mut cuts = vec![];
        let mut t = 0.0;
        let mut tbest = f64::MAX;
        for (k, s) in mine.iter().enumerate() {
            let l = geom::d(s.0, s.1);
            let u = proj(q, s.0, s.1);
            let dd = seg_dist(q, s.0, s.1);
            if dd < tbest { tbest = dd; t = at + u * l; }
            for (m, (_, _, o)) in all.iter().enumerate() {
                for (kk, r) in segs(o).iter().enumerate() {
                    if m == n && (kk == k || kk + 1 == k || k + 1 == kk || (p.closed && ((k == 0 && kk + 1 == mine.len()) || (kk == 0 && k + 1 == mine.len())))) { continue; }
                    if let Some(f) = cross(s.0, s.1, r.0, r.1) { cuts.push(at + f * l); }
                }
            }
            at += l;
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        Some((*i, *j, t, at, cuts))
    }
    /// Cuts the stretch from `a` to `b` mm along line `j` of shape `i` out of it.
    fn remove_stretch(&mut self, i: usize, j: usize, a: f64, b: f64) -> bool {
        let (pts, closed) = self.line(i, j);
        let len = shapeops::length(&pts, closed);
        if b - a < 1e-6 || len < 1e-6 { return false; }
        let keep_parts: Vec<Vec<Pt>> = if closed {
            if b - a >= len - 1e-6 { vec![] } else { vec![sub_line(&pts, true, b, a + len)] }
        } else {
            [(0.0, a), (b, len)].into_iter().filter(|(s, e)| e - s > 1e-6).map(|(s, e)| sub_line(&pts, false, s.max(0.0), e.min(len))).collect()
        };
        self.keep();
        self.bake(i);
        let v = self.paths_mut(i).unwrap();
        v.remove(j);
        for (k, p) in keep_parts.into_iter().filter(|p| p.len() > 1).enumerate() { v.insert(j + k, (p, false)); }
        if v.is_empty() { self.doc.objs.remove(i); self.sel.retain(|&k| k != i); for k in self.sel.iter_mut() { if *k > i { *k -= 1; } } }
        true
    }
    /// Turns the selection about `pivot` and sizes it so that point `from` lands on `to` (Two-Point Rotate / Scale).
    pub fn two_point(&mut self, pivot: Pt, from: Pt, to: Pt, scale: bool) -> bool {
        let (a, b) = ((from.0 - pivot.0, from.1 - pivot.1), (to.0 - pivot.0, to.1 - pivot.1));
        let (la, lb) = (a.0.hypot(a.1), b.0.hypot(b.1));
        if la < 1e-9 || lb < 1e-9 || self.sel.is_empty() { return false; }
        let ang = b.1.atan2(b.0) - a.1.atan2(a.0);
        let k = if scale { lb / la } else { 1.0 };
        self.keep();
        self.transform(&about(pivot, [k * ang.cos(), k * ang.sin(), -k * ang.sin(), k * ang.cos(), 0.0, 0.0]));
        true
    }
    /// Mirrors the selection across a line through its centre at `angle` degrees (0 = left-right line).
    pub fn mirror_line(&mut self, angle: f64) {
        let Some(b) = self.bounds() else { return };
        let (c, s) = ((2.0 * angle.to_radians()).cos(), (2.0 * angle.to_radians()).sin());
        self.keep();
        self.transform(&about(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0), [c, s, s, -c, 0.0, 0.0]));
    }
    /// Adds a round finger notch `dia` mm across, centred on the closed outline nearest `q`, joined into that shape.
    pub fn notch_at(&mut self, q: Pt, tol: f64, dia: f64) -> bool {
        let Some((i, j, t, _, _)) = self.cut_points(q, tol) else { return false };
        let (pts, closed) = self.line(i, j);
        if !closed || !(dia > 0.0) { return false; }
        let Some((c, _)) = shapeops::along(&pts, true, t) else { return false };
        let rings: Vec<Vec<Pt>> = self.doc.objs[i].outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts).collect();
        let circle = geom::ellipse(c.0, c.1, dia / 2.0, dia / 2.0, 0.02).pts;
        let joined = shapeops::union_all(&[rings, vec![circle]]);
        if joined.is_empty() { return false; }
        self.keep();
        let o = &mut self.doc.objs[i];
        o.kind = Kind::Multi { paths: joined.into_iter().map(|r| (r, true)).collect() };
        o.at = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        true
    }
    /// Replaces this page with several pages (Split onto Plates). The first new page is shown.
    pub fn replace_page_with(&mut self, plates: Vec<(String, Vec<Obj>)>) {
        if plates.is_empty() { return; }
        self.keep();
        self.ensure_pages();
        let k = self.doc.page;
        self.doc.pages.remove(k);
        for (n, (name, objs)) in plates.into_iter().enumerate() { self.doc.pages.insert(k + n, Page { name, objs }); }
        self.doc.objs = std::mem::take(&mut self.doc.pages[k].objs);
        self.sel.clear();
    }
    /// Page names (there is always at least one page).
    pub fn page_names(&self) -> Vec<String> { if self.doc.pages.is_empty() { vec!["Page 1".into()] } else { self.doc.pages.iter().map(|p| p.name.clone()).collect() } }
    fn ensure_pages(&mut self) { if self.doc.pages.is_empty() { self.doc.pages.push(Page { name: "Page 1".into(), objs: vec![] }); self.doc.page = 0; } }
    /// Shows page `k`: its shapes become the ones on the canvas (and the ones that burn).
    pub fn go_page(&mut self, k: usize) {
        self.ensure_pages();
        if k >= self.doc.pages.len() || k == self.doc.page { return; }
        let cur = self.doc.page;
        self.doc.pages[cur].objs = std::mem::take(&mut self.doc.objs);
        self.doc.objs = std::mem::take(&mut self.doc.pages[k].objs);
        self.doc.page = k;
        self.sel.clear();
    }
    pub fn add_page(&mut self, copy: bool) {
        self.keep();
        self.ensure_pages();
        let n = self.doc.pages.len();
        let objs = if copy { self.doc.objs.clone() } else { vec![] };
        self.doc.pages.push(Page { name: format!("Page {}", n + 1), objs: vec![] });
        self.go_page(n);
        self.doc.objs = objs;
    }
    pub fn remove_page(&mut self) -> bool {
        if self.doc.pages.len() < 2 { return false; }
        self.keep();
        let k = self.doc.page;
        self.doc.pages.remove(k);
        let t = k.min(self.doc.pages.len() - 1);
        self.doc.objs = std::mem::take(&mut self.doc.pages[t].objs);
        self.doc.page = t;
        self.sel.clear();
        true
    }
    pub fn rename_page(&mut self, name: &str) { self.ensure_pages(); let k = self.doc.page; let n: String = name.chars().take(60).collect(); if !n.trim().is_empty() && self.doc.pages[k].name != n { self.keep(); self.doc.pages[k].name = n; } }

    /// Puts a new picture in place of picture `i`, keeping its position, turn and adjustments. Same pixel size,
    /// or with `fit`, sized to fit where the old picture was.
    pub fn replace_picture(&mut self, i: usize, new: Kind, fit: bool) -> bool {
        let (Some(Obj { kind: Kind::Image { w, h, adj, .. }, .. }), Kind::Image { w: nw, h: nh, px, rgb, .. }) = (self.doc.objs.get(i), new) else { return false };
        let (w, h, adj) = (*w, *h, *adj);
        self.keep();
        let o = &mut self.doc.objs[i];
        if fit { let k = (w as f64 / nw as f64).min(h as f64 / nh as f64); o.at = mul(&o.at, &[k, 0.0, 0.0, k, 0.0, 0.0]); }
        o.kind = Kind::Image { w: nw, h: nh, px, adj, rgb };
        true
    }

    /// How many steps can be undone and redone (Undo History).
    /// Makes everything done since there were `from` Undo steps one single step.
    pub fn one_step(&mut self, from: usize) { if self.undo.len() > from + 1 { self.undo.truncate(from + 1); } }
    /// A layer for traced outlines when layer `l` is a Picture layer: the first one nothing is on yet (made a Line
    /// layer), or else the first Line layer.
    pub fn line_layer(&mut self, l: usize) -> usize {
        use burnworks_job::model::Mode;
        let used = |l: usize, objs: &[Obj]| objs.iter().any(|o| o.layer == l);
        if let Some(l) = (0..BURN_LAYERS).find(|&l| !used(l, &self.doc.objs) && self.doc.layers[l].mode != Mode::Image) { self.doc.layers[l].mode = Mode::Line; return l; }
        (0..BURN_LAYERS).find(|&l| self.doc.layers[l].mode == Mode::Line).unwrap_or(l)
    }
    pub fn undo_steps(&self) -> usize { self.undo.len() }
    pub fn redo_steps(&self) -> usize { self.redo.len() }
    pub fn undo_many(&mut self, n: usize) { for _ in 0..n { self.undo(); } }
    pub fn redo_many(&mut self, n: usize) { for _ in 0..n { self.redo(); } }

    /// Selected slot-shaped rectangles get a narrow side of `width` mm, keeping their centre, length and angle.
    /// Only rectangles whose narrow side is at most `max_width` count as slots. Returns how many changed.
    pub fn resize_slots(&mut self, width: f64, max_width: f64) -> usize {
        if !(width > 0.0 && width.is_finite()) { return 0; }
        let mut new: Vec<(usize, Vec<Pt>)> = vec![];
        for &i in &self.sel {
            let o = &self.doc.objs[i];
            if o.locked { continue; }
            let ls = o.outlines();
            if ls.len() != 1 || !ls[0].closed { continue; }
            let p = shapeops::tidy(&ls[0].pts, true, 1e-6);
            if p.len() != 4 { continue; }
            let e = |k: usize| (p[(k + 1) % 4].0 - p[k % 4].0, p[(k + 1) % 4].1 - p[k % 4].1);
            if (0..4).any(|k| { let (a, b) = (e(k), e(k + 1)); (a.0 * b.0 + a.1 * b.1).abs() > 1e-6 * a.0.hypot(a.1) * b.0.hypot(b.1) }) { continue; }
            let (l0, l1) = (e(0).0.hypot(e(0).1), e(1).0.hypot(e(1).1));
            let (long, short, u) = if l0 >= l1 { (l0, l1, e(0)) } else { (l1, l0, e(1)) };
            if short > max_width || (short - width).abs() < 1e-9 { continue; }
            let u = (u.0 / long, u.1 / long);
            let v = (-u.1, u.0);
            let c = ((p[0].0 + p[2].0) / 2.0, (p[0].1 + p[2].1) / 2.0);
            let at = |a: f64, b: f64| (c.0 + u.0 * a + v.0 * b, c.1 + u.1 * a + v.1 * b);
            new.push((i, vec![at(-long / 2.0, -width / 2.0), at(long / 2.0, -width / 2.0), at(long / 2.0, width / 2.0), at(-long / 2.0, width / 2.0)]));
        }
        if new.is_empty() { return 0; }
        self.keep();
        let n = new.len();
        for (i, pts) in new { let o = &mut self.doc.objs[i]; o.kind = Kind::Path { pts, closed: true }; o.at = ID; }
        n
    }

    /// Resize Slots for tab-and-slot joints cut into the edges of the selected shapes: square notches going into a
    /// shape (slots) or sticking out of it (tabs). `what`: 0 slot depth, 1 slot width, 2 tab height. Every one whose
    /// size is `old` (within `tol` mm) becomes `new`. Returns how many were changed.
    pub fn resize_notches(&mut self, what: u8, old: f64, new: f64, tol: f64) -> usize {
        if !(old > 0.0 && new > 0.0 && tol >= 0.0 && new.is_finite()) { return 0; }
        let mut changed: Vec<(usize, Vec<(Vec<Pt>, bool)>)> = vec![];
        let mut count = 0;
        for &i in &self.sel {
            let o = &self.doc.objs[i];
            if o.locked || matches!(o.kind, Kind::Image { .. } | Kind::Text { .. }) { continue; }
            let mut rings = vec![];
            let mut any = false;
            for p in o.outlines() {
                if !p.closed { rings.push((p.pts, false)); continue; }
                let (q, n) = notches(&shapeops::tidy(&p.pts, true, 1e-6), what, old, new, tol);
                if n > 0 { any = true; count += n; rings.push((q, true)); } else { rings.push((p.pts, true)); }
            }
            if any { changed.push((i, rings)); }
        }
        if changed.is_empty() { return 0; }
        self.keep();
        for (i, paths) in changed { let o = &mut self.doc.objs[i]; o.kind = Kind::Multi { paths }; o.at = ID; }
        count
    }

    /// The selected picture and the selected closed shapes, if that is what is selected.
    pub fn picture_and_shapes(&self) -> Option<(usize, Rings)> {
        let pics: Vec<usize> = self.sel.iter().copied().filter(|&i| matches!(self.doc.objs[i].kind, Kind::Image { .. })).collect();
        if pics.len() != 1 { return None; }
        let rings: Rings = self.sel.iter().filter(|&&i| i != pics[0]).flat_map(|&i| self.rings(i)).collect();
        (!rings.is_empty()).then_some((pics[0], rings))
    }
    /// Picture pixels outside the shapes turn blank, so they are never burned: white, or black on a negative layer.
    /// When the picture's own adjustments would darken even that, they are worked into its pixels first. With `crop`, the picture is also
    /// trimmed to the part inside the shapes. Returns false when nothing of the picture is inside.
    pub fn mask_picture(&mut self, i: usize, rings: &Rings, crop: bool) -> bool {
        let Some(Obj { kind: Kind::Image { w, h, px, mut adj, rgb }, at, layer, group, locked, mut opts }) = self.doc.objs.get(i).cloned() else { return false };
        if locked { return false; }
        let rb = rings.iter().flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        let inside = |q: Pt| q.0 >= rb[0] && q.0 <= rb[2] && q.1 >= rb[1] && q.1 <= rb[3] && rings.iter().filter(|r| geom::inside(r, q)).count() % 2 == 1;
        let mut out = (*px).clone();
        let negative = self.doc.layers.get(layer).is_some_and(|l| l.pic.negative);
        let burns = |l: u8| if negative { l } else { 255 - l };
        let table = adj.table();
        let mut blank = if negative { 0 } else { 255 };
        if burns(table[blank as usize]) > 0 {
            match (0..=255u8).find(|&v| burns(table[v as usize]) == 0) { Some(v) => blank = v, None => { adj.apply(&mut out, w, h, 1.0); adj = Adjust::default(); } }
        }
        // The colour copy, if any, is masked and trimmed the same way.
        let mut col: Option<Vec<u8>> = rgb.as_ref().filter(|c| c.len() == w * h * 3).map(|c| (**c).clone());
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for y in 0..h { for x in 0..w {
            let q = ap(&at, (x as f64 + 0.5 - w as f64 / 2.0, h as f64 / 2.0 - y as f64 - 0.5));
            if inside(q) { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } else { out[y * w + x] = blank; if let Some(c) = col.as_mut() { c[(y * w + x) * 3..(y * w + x) * 3 + 3].fill(255); } }
        } }
        if x0 == usize::MAX { return false; }
        self.keep();
        let (kind, at2) = if crop {
            let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
            let sub: Vec<u8> = (y0..=y1).flat_map(|y| out[y * w + x0..=y * w + x1].to_vec()).collect();
            let shift = ((x0 + x1 + 1) as f64 / 2.0 - w as f64 / 2.0, h as f64 / 2.0 - (y0 + y1 + 1) as f64 / 2.0);
            let rgb = col.map(|c| Arc::new((y0..=y1).flat_map(|y| c[(y * w + x0) * 3..(y * w + x1 + 1) * 3].to_vec()).collect::<Vec<u8>>()));
            for q in &mut opts.measures { q[0] -= x0 as f64; q[2] -= x0 as f64; q[1] -= y0 as f64; q[3] -= y0 as f64; }
            (Kind::Image { w: cw, h: ch, px: Arc::new(sub), adj, rgb }, mul(&at, &[1.0, 0.0, 0.0, 1.0, shift.0, shift.1]))
        } else { (Kind::Image { w, h, px: Arc::new(out), adj, rgb: col.map(Arc::new) }, at) };
        self.doc.objs[i] = Obj { kind, at: at2, layer, group, locked, opts };
        true
    }
    /// Turns the selected shapes into one picture (black lines and filled areas on white), `mm_per_px` per pixel.
    pub fn to_bitmap(&mut self, mm_per_px: f64, layer: usize) -> bool { self.to_bitmap_as(mm_per_px, layer, 1) }
    /// Convert to Bitmap. `how`: 0 outlines only, 1 fill all closed shapes, 2 as each shape's layer would burn it
    /// (filled on Fill and Offset Fill layers, outlined on Line layers).
    pub fn to_bitmap_as(&mut self, mm_per_px: f64, layer: usize, how: u8) -> bool {
        let s: Vec<usize> = self.sel.iter().copied().filter(|&i| !self.is_locked(i) && !matches!(self.doc.objs[i].kind, Kind::Image { .. })).collect();
        if s.is_empty() || !(mm_per_px >= 0.01) { return false; }
        let fill_of = |i: usize| match how { 0 => false, 1 => true, _ => self.doc.layers.get(self.doc.objs[i].layer).is_some_and(|l| matches!(l.mode, burnworks_job::model::Mode::Fill | burnworks_job::model::Mode::OffsetFill)) };
        // Shapes that are drawn as outlines become open lines here (closed back on themselves), so they are stroked.
        let paths: Vec<Path> = s.iter().flat_map(|&i| { let f = fill_of(i); self.doc.objs[i].outlines().into_iter().map(move |mut p| { if !f && p.closed { if let Some(&a) = p.pts.first() { p.pts.push(a); } p.closed = false; } p }) }).collect();
        let b = paths.iter().flat_map(|p| p.pts.iter()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        let (w, h) = (((b[2] - b[0]) / mm_per_px).ceil() as usize + 2, ((b[3] - b[1]) / mm_per_px).ceil() as usize + 2);
        if w * h > 25_000_000 { return false; }
        let mut px = vec![255u8; w * h];
        let left = b[0] - mm_per_px;
        let top = b[3] + mm_per_px;
        let cell = |q: Pt| (((q.0 - left) / mm_per_px) as isize, ((top - q.1) / mm_per_px) as isize);
        // Filled areas (even-odd, like the laser's fills), one row at a time.
        let rings: Vec<&Vec<Pt>> = paths.iter().filter(|p| p.closed).map(|p| &p.pts).collect();
        for y in 0..h {
            let yy = top - (y as f64 + 0.5) * mm_per_px;
            let mut xs: Vec<f64> = vec![];
            for r in &rings { for k in 0..r.len() { let (a, c) = (r[k], r[(k + 1) % r.len()]); if (a.1 > yy) != (c.1 > yy) { xs.push(a.0 + (yy - a.1) / (c.1 - a.1) * (c.0 - a.0)); } } }
            xs.sort_by(f64::total_cmp);
            for pair in xs.chunks_exact(2) {
                let xa = ((pair[0] - left) / mm_per_px - 0.5).ceil().max(0.0) as isize;
                let xb = ((pair[1] - left) / mm_per_px - 0.5).floor().min(w as f64 - 1.0) as isize;
                for x in xa..=xb { px[y * w + x as usize] = 0; }
            }
        }
        // Open lines as one-pixel strokes.
        for p in paths.iter().filter(|p| !p.closed) {
            for seg in p.pts.windows(2) {
                let n = (geom::d(seg[0], seg[1]) / (mm_per_px * 0.5)).ceil().max(1.0) as usize;
                for k in 0..=n { let t = k as f64 / n as f64; let (x, y) = cell((seg[0].0 + (seg[1].0 - seg[0].0) * t, seg[0].1 + (seg[1].1 - seg[0].1) * t)); if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { px[y as usize * w + x as usize] = 0; } }
            }
        }
        let c = (left + w as f64 * mm_per_px / 2.0, top - h as f64 * mm_per_px / 2.0);
        let opts = self.opts_of(&s);
        self.keep();
        self.swap_in(&s, vec![Obj { kind: Kind::Image { w, h, px: Arc::new(px), adj: Adjust::default(), rgb: None }, at: [mm_per_px, 0.0, 0.0, mm_per_px, c.0, c.1], layer, group: None, locked: false, opts }]);
        true
    }

    /// Bends text along a line: select the text and the line. The letters sit `gap` mm above an open line, starting
    /// `offset` mm from its start. Round a closed shape they read the right way up whichever way it was drawn: over
    /// the top on the outside, or with `inside` along the bottom on the inside; `offset` moves them along from the
    /// middle. Letters that do not fit on an open line carry on straight past its end.
    pub fn text_on_path(&mut self, offset: f64, inside: bool, gap: f64) -> Result<(), String> {
        let t = self.sel.iter().copied().find(|&i| matches!(self.doc.objs[i].kind, Kind::Text { .. }));
        let l = self.sel.iter().copied().find(|&i| Some(i) != t && !matches!(self.doc.objs[i].kind, Kind::Image { .. }));
        let (Some(t), Some(l), 2) = (t, l, self.sel.len()) else { return Err("Select one piece of text and one line or shape.".into()) };
        self.refuse_locked(&[t])?;
        let mut line = self.doc.objs[l].outlines().remove(0);
        let len = shapeops::length(&line.pts, line.closed);
        let rings: Rings = self.doc.objs[t].outlines().into_iter().map(|p| p.pts).filter(|p| p.len() > 2).collect();
        if rings.is_empty() || len < 1e-6 { return Err("There is nothing to bend.\n\nHow to fix it: select a piece of text that has letters and a line that has some length.".into()); }
        let tb = rings.iter().flatten().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        let begin = if line.closed {
            let n = line.pts.len();
            let twice: f64 = (0..n).map(|k| { let (a, b) = (line.pts[k], line.pts[(k + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum();
            // Letters stand to the left of the way along the line: clockwise puts them outside.
            if (twice > 0.0) != inside { line.pts.reverse(); }
            // Where the shape is highest (inside: lowest) above its middle.
            let (lo, hi) = line.pts.iter().fold((f64::MAX, f64::MIN), |b, p| (b.0.min(p.0), b.1.max(p.0)));
            let x = (lo + hi) / 2.0;
            let (mut run, mut best) = (0.0, (f64::MIN, 0.0));
            for k in 0..n {
                let (a, b) = (line.pts[k], line.pts[(k + 1) % n]);
                if (a.0 <= x) != (b.0 <= x) {
                    let t = (x - a.0) / (b.0 - a.0);
                    let y = (a.1 + (b.1 - a.1) * t) * if inside { -1.0 } else { 1.0 };
                    if y > best.0 { best = (y, run + (b.0 - a.0).hypot(b.1 - a.1) * t); }
                }
                run += (b.0 - a.0).hypot(b.1 - a.1);
            }
            best.1 - (tb[2] - tb[0]) / 2.0 + offset
        } else { offset };
        // Letters: each outer outline with the holes inside it.
        let refs: Vec<&Vec<Pt>> = rings.iter().collect();
        let depth: Vec<usize> = (0..refs.len()).map(|i| geom::depth(&refs, i)).collect();
        let mut out: Vec<(Vec<Pt>, bool)> = vec![];
        for (i, r) in refs.iter().enumerate().filter(|(i, _)| depth[*i] % 2 == 0) {
            let mut group: Vec<&Vec<Pt>> = vec![r];
            group.extend(refs.iter().enumerate().filter(|(j, h)| depth[*j] == depth[i] + 1 && geom::inside(r, h[0])).map(|(_, h)| *h));
            let gb = r.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p.0), a.1.max(p.0)));
            let cx = (gb.0 + gb.1) / 2.0;
            let at = begin + cx - tb[0];
            let Some((p, a)) = shapeops::along(&line.pts, line.closed, if line.closed { at.rem_euclid(len) } else { at.clamp(0.0, len) }) else { continue };
            let (s, c) = a.sin_cos();
            let past = if line.closed { 0.0 } else { at - at.clamp(0.0, len) };
            let p = (p.0 + c * past - s * gap, p.1 + s * past + c * gap);
            for g in group { out.push((g.iter().map(|q| { let (x, y) = (q.0 - cx, q.1 - tb[1]); (p.0 + x * c - y * s, p.1 + x * s + y * c) }).collect(), true)); }
        }
        let layer = self.doc.objs[t].layer;
        self.keep();
        let opts = self.doc.objs[t].opts.clone();
        self.swap_in(&[t], vec![Obj { kind: Kind::Multi { paths: out }, at: ID, layer, group: None, locked: false, opts }]);
        Ok(())
    }

    /// The circles selected, as centre and radius, when exactly three true circles are selected (Tangent Circle).
    pub fn three_circles(&self) -> Option<[(Pt, f64); 3]> {
        if self.sel.len() != 3 || !self.sel.iter().all(|&i| is_circle(&self.doc.objs[i])) { return None; }
        let c = |i: usize| { let o = &self.doc.objs[i]; let Kind::Ellipse { rx, .. } = o.kind else { unreachable!() }; ((o.at[4], o.at[5]), rx * o.at[0].hypot(o.at[1])) };
        Some([c(self.sel[0]), c(self.sel[1]), c(self.sel[2])])
    }
    /// Packs the selected shapes (groups stay together) into `area` with `gap` mm between them, turning them
    /// a quarter turn where that helps. Returns how many fitted; the rest are left where they were.
    pub fn nest(&mut self, area: [f64; 4], gap: f64, turn: bool) -> usize {
        let mut items: Vec<Vec<usize>> = vec![];
        for &i in &self.sel {
            if self.doc.objs[i].locked { continue; }
            match self.doc.objs[i].group { Some(g) => match items.iter_mut().find(|v| self.doc.objs[v[0]].group == Some(g)) { Some(v) => v.push(i), None => items.push(vec![i]) }, None => items.push(vec![i]) }
        }
        let bx = |v: &Vec<usize>| v.iter().map(|&i| self.doc.objs[i].bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let mut list: Vec<(Vec<usize>, [f64; 4])> = items.into_iter().map(|v| { let b = bx(&v); (v, b) }).collect();
        list.sort_by(|a, b| (b.1[3] - b.1[1]).min(b.1[2] - b.1[0]).total_cmp(&(a.1[3] - a.1[1]).min(a.1[2] - a.1[0])));
        if list.is_empty() { return 0; }
        self.keep();
        let (mut x, mut y, mut shelf) = (area[0], area[1], 0.0f64);
        let mut placed = 0;
        for (v, b) in list {
            let (w0, h0) = (b[2] - b[0], b[3] - b[1]);
            // Lie flat (wide side down) when turning is allowed, so shelves stay low.
            let rot = turn && h0 > w0 + 1e-9;
            let (w, h) = if rot { (h0, w0) } else { (w0, h0) };
            if x + w > area[2] + 1e-9 { x = area[0]; y += shelf + gap; shelf = 0.0; }
            if y + h > area[3] + 1e-9 || x + w > area[2] + 1e-9 { continue; }
            let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
            let target = (x + w / 2.0, y + h / 2.0);
            let m = mul(&[1.0, 0.0, 0.0, 1.0, target.0 - c.0, target.1 - c.1], &if rot { about(c, [0.0, 1.0, -1.0, 0.0, 0.0, 0.0]) } else { ID });
            for &i in &v { let o = &mut self.doc.objs[i]; o.at = mul(&m, &o.at); }
            x += w + gap;
            shelf = shelf.max(h);
            placed += 1;
        }
        placed
    }

    /// The container for nesting: the largest upright rectangle in the selection.
    pub fn nest_container(&self) -> Option<usize> {
        let rect = |o: &Obj| { let l = o.outlines(); if l.len() != 1 || !l[0].closed { return None; } let p = shapeops::tidy(&l[0].pts, true, 1e-6); if p.len() != 4 { return None; } let b = o.bounds(); p.iter().all(|q| ((q.0 - b[0]).abs() < 1e-6 || (q.0 - b[2]).abs() < 1e-6) && ((q.1 - b[1]).abs() < 1e-6 || (q.1 - b[3]).abs() < 1e-6)).then_some((b[2] - b[0]) * (b[3] - b[1])) };
        self.sel.iter().copied().filter_map(|i| rect(&self.doc.objs[i]).map(|a| (i, a))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    /// True Nest the selected shapes into the container rectangle. Groups move together; with `lock_inner`, shapes
    /// inside another shape (letter holes, an eye) move with it. Parts that do not fit stay put, or go onto new
    /// pages (each a copy of the container) when `s.pages` is on. Returns (placed, parts, new pages).
    pub fn true_nest(&mut self, container: usize, s: &burnworks_job::nest::Settings, lock_inner: bool) -> (usize, usize, usize) {
        let cb = self.doc.objs[container].bounds();
        let mut items: Vec<Vec<usize>> = vec![];
        // Selected shapes on the tool layers (T1, T2) are keep-out zones: they stay put and nothing goes on them.
        let mut s = s.clone();
        for &i in &self.sel {
            if i == container || self.doc.objs[i].layer < T1 { continue; }
            let mut p = burnworks_job::nest::Part::default();
            for l in self.doc.objs[i].outlines() { if l.closed { p.rings.push(l.pts) } else { p.lines.push(l.pts) } }
            s.blocked.push(p);
        }
        let s = &s;
        for &i in &self.sel {
            if i == container || self.doc.objs[i].locked || self.doc.objs[i].layer >= T1 { continue; }
            match self.doc.objs[i].group { Some(g) => match items.iter_mut().find(|v| self.doc.objs[v[0]].group == Some(g)) { Some(v) => v.push(i), None => items.push(vec![i]) }, None => items.push(vec![i]) }
        }
        if lock_inner {
            // An item lying wholly inside another item's outline joins it.
            let mut k = 0;
            while k < items.len() {
                let b = items[k].iter().map(|&i| self.doc.objs[i].bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
                let host = (0..items.len()).find(|&j| j != k && items[j].iter().any(|&i| self.rings(i).iter().any(|r| [(b[0], b[1]), (b[2], b[3]), ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)].iter().all(|p| geom::inside(r, *p)))));
                if let Some(j) = host { let v = items.remove(k); let j = if j > k { j - 1 } else { j }; items[j].extend(v); k = 0; } else { k += 1; }
            }
        }
        let parts: Vec<burnworks_job::nest::Part> = items.iter().map(|v| {
            let mut p = burnworks_job::nest::Part::default();
            for &i in v { for l in self.doc.objs[i].outlines() { if l.closed { p.rings.push(l.pts) } else { p.lines.push(l.pts) } } }
            p
        }).collect();
        let res = burnworks_job::nest::nest(&parts, cb, s);
        self.keep();
        let mut moved: Vec<(usize, Vec<usize>)> = vec![];
        for (k, r) in res.iter().enumerate() {
            let Some((page, m)) = r else { continue };
            for &i in &items[k] { let o = &mut self.doc.objs[i]; o.at = mul(m, &o.at); }
            if *page > 0 { moved.push((*page, items[k].clone())); }
        }
        let new_pages = moved.iter().map(|m| m.0).max().unwrap_or(0);
        if new_pages > 0 {
            if self.doc.pages.is_empty() { self.doc.pages.push(Page { name: "Page 1".into(), objs: vec![] }); self.doc.page = 0; }
            let gone: Vec<usize> = moved.iter().flat_map(|m| m.1.clone()).collect();
            for pg in 1..=new_pages {
                let mut objs = vec![self.doc.objs[container].clone()];
                for (p, v) in &moved { if *p == pg { objs.extend(v.iter().map(|&i| self.doc.objs[i].clone())); } }
                let n = self.doc.pages.len();
                self.doc.pages.push(Page { name: format!("Page {} (nested)", n + 1), objs });
            }
            let mut k = 0;
            self.doc.objs.retain(|_| { let keep = !gone.contains(&k); k += 1; keep });
            self.sel.clear();
        }
        (res.iter().filter(|r| r.is_some()).count(), items.len(), new_pages)
    }

    /// Bends shapes with `f` (Warp and Deform). `orig` are the shapes before bending, so dragging the handles
    /// again always starts from the original. Lines are first split finely so they bend smoothly.
    pub fn bend(&mut self, orig: &[(usize, Obj)], f: &dyn Fn(Pt) -> Pt) {
        for (i, o) in orig {
            if matches!(o.kind, Kind::Image { .. }) || o.locked { continue; }
            let b = o.bounds();
            let step = ((b[2] - b[0]).max(b[3] - b[1]) / 200.0).max(0.05);
            let paths = o.outlines().into_iter().map(|p| (shapeops::densify(&p.pts, p.closed, step).into_iter().map(f).collect(), p.closed)).collect();
            if let Some(t) = self.doc.objs.get_mut(*i) { t.kind = Kind::Multi { paths }; t.at = ID; }
        }
    }

    pub fn forget_history(&mut self) { self.undo.clear(); self.redo.clear(); self.sel.clear(); self.changed = false; }
}

/// How far along segment a-b (0 to 1) the point nearest `p` is.
fn proj(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    if l > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 }
}
/// Where segment a-b crosses segment c-d, as a fraction along a-b.
fn cross(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<f64> {
    let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 { return None; }
    let (qx, qy) = (c.0 - a.0, c.1 - a.1);
    let (t, u) = ((qx * s.1 - qy * s.0) / den, (qx * r.1 - qy * r.0) / den);
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}
/// The stretch of a line from `s` to `e` mm along it (wrapping round a closed line).
fn sub_line(pts: &[Pt], closed: bool, s: f64, e: f64) -> Vec<Pt> {
    let len = shapeops::length(pts, closed);
    let at = |t: f64| shapeops::along(pts, closed, if closed { t.rem_euclid(len) } else { t.clamp(0.0, len) }).map(|x| x.0).unwrap_or(pts[0]);
    let mut out = vec![at(s)];
    let n = pts.len();
    let mut d = 0.0;
    let segs = if closed { n } else { n - 1 };
    // Corners passed on the way, going round twice for closed lines that wrap.
    for lap in 0..if closed { 2 } else { 1 } {
        for k in 0..segs {
            d += geom::d(pts[k], pts[(k + 1) % n]);
            let _ = lap;
            if d > s + 1e-9 && d < e - 1e-9 { out.push(pts[(k + 1) % n]); }
        }
    }
    out.push(at(e));
    out.dedup_by(|a, b| geom::d(*a, *b) < 1e-9);
    out
}
fn seg_dist(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// The parts of the open line `pts` outside `brush`, or None when the brush does not touch it. The line is walked in
/// steps of `step` mm, so the cut ends land within a step of the brush edge.
fn open_left(pts: &[Pt], brush: &shapeops::Rings, step: f64) -> Option<Vec<Vec<Pt>>> {
    let inside = |p: Pt| brush.iter().filter(|r| {
        let mut odd = false;
        for k in 0..r.len() { let (a, b) = (r[k], r[(k + 1) % r.len()]); if (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) { odd = !odd; } }
        odd
    }).count() % 2 == 1;
    let dense = shapeops::densify(pts, false, step);
    if !dense.iter().any(|&p| inside(p)) { return None; }
    // Where the brush edge crosses between an outside point and an inside one (found by halving).
    let edge = |out: Pt, inn: Pt| { let (mut a, mut b) = (out, inn); for _ in 0..30 { let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0); if inside(m) { b = m } else { a = m } } a };
    let (mut out, mut cur): (Vec<Vec<Pt>>, Vec<Pt>) = (vec![], vec![]);
    let mut prev: Option<(Pt, bool)> = None;
    for p in dense {
        let now = inside(p);
        match (prev, now) {
            (Some((q, false)), true) => { cur.push(edge(q, p)); if cur.len() > 1 { out.push(shapeops::tidy(&std::mem::take(&mut cur), false, 1e-4)); } else { cur.clear(); } }
            (Some((q, true)), false) => { cur.push(edge(p, q)); cur.push(p); }
            (_, false) => cur.push(p),
            _ => {}
        }
        prev = Some((p, now));
    }
    if cur.len() > 1 { out.push(shapeops::tidy(&cur, false, 1e-4)); }
    Some(out.into_iter().filter(|p| p.len() > 1).collect())
}
