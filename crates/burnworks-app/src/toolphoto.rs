//! Outline Objects from Photo: finds tools lying on a plain background in a phone photo and turns each one into a
//! closed outline in true millimetres, ready for a foam or liner cut-out.
//!
//! Getting true size (each has its own tutorial in the program):
//! - B (recommended): four printed BurnWorks marks. They are found by themselves; the photo is straightened and
//!   measured from them, so a tilted phone does not matter.
//! - A: a coin of known size. Sets the size only; it cannot undo tilt.
//! - C: by hand. Click the four corners of something rectangular and type its size (straightens), or click two
//!   points and type the distance between them (size only).
//! - D: after tracing, measure one tool and type its true length; every outline from that photo is resized.

use crate::ui::{apply_h, homography};
use burnworks_core::checker::Pt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Background { White, Black, Auto }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub background: Background,
    /// How different from the background a pixel must be to count as part of a tool, 1 to 254. 0 picks it by itself.
    pub sensitivity: u8,
    /// Gap added all round each outline, mm.
    pub clearance: f64,
    /// Smoothing of the edge, in mm.
    pub smooth: f64,
    /// Leave out things smaller than this, mm² (specks, dust, shadows of screws).
    pub min_area: f64,
    /// Fill holes in tools (the hole in a wrench ring): a foam pocket is the tool's whole silhouette.
    pub fill_holes: bool,
}
impl Default for Settings { fn default() -> Self { Settings { background: Background::White, sensitivity: 0, clearance: 1.5, smooth: 0.5, min_area: 50.0, fill_holes: true } } }

/// Common coins, diameter in mm (from each mint's published specifications).
pub const COINS: [(&str, f64); 10] = [
    ("US quarter (25¢)", 24.26), ("US nickel (5¢)", 21.21), ("US penny (1¢)", 19.05), ("US dime (10¢)", 17.91), ("US half dollar", 30.61),
    ("Canada $1 (loonie)", 26.5), ("Canada $2 (toonie)", 28.0), ("Euro €1", 23.25), ("Euro €2", 25.75), ("UK £1", 23.43),
];

/// The printable mark sheet: mark size and where the mark centres are, for Letter and A4 paper (mm).
pub const MARK_SIZE: f64 = 14.0;
pub const MARK_INSET: f64 = 15.0;
pub fn sheet_marks(a4: bool) -> (f64, f64) { let (w, h) = if a4 { (210.0, 297.0) } else { (215.9, 279.4) }; (w - 2.0 * MARK_INSET, h - 2.0 * MARK_INSET) }

/// One found tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// Closed outline in mm, y up, with the clearance added.
    pub pts: Vec<Pt>,
    /// With "Fill holes" off: the tool's holes (the eye of a ring spanner), shrunk by the clearance. They stay as
    /// islands in the pocket. Empty when holes are filled.
    pub holes: Vec<Vec<Pt>>,
    /// The tool itself (no clearance), mm.
    pub size: (f64, f64),
    /// A small grey picture of the tool for the Art Library (top row first).
    pub thumb: (usize, usize, Vec<u8>),
}

/// A photo prepared for finding tools: grey, top row first, and how many mm one pixel is. When the photo was opened
/// in colour, `rgb` has the same pixels in colour; `empty` is the same place photographed without the tools, lined up
/// pixel for pixel (Compare with an empty photo).
#[derive(Clone, Debug)]
pub struct Sheet { pub w: usize, pub h: usize, pub px: Vec<u8>, pub mm: f64, pub rgb: Option<Vec<[u8; 3]>>, pub empty: Option<Vec<[u8; 3]>> }
impl Sheet {
    pub fn gray(w: usize, h: usize, px: Vec<u8>, mm: f64) -> Sheet { Sheet { w, h, px, mm, rgb: None, empty: None } }
}

/// Grey from colour (the usual weights for how bright each colour looks).
pub fn luma(p: [u8; 3]) -> u8 { ((299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32 + 500) / 1000) as u8 }

/// `straighten` for a colour photo: each colour is straightened the same way.
pub fn straighten_rgb(rgb: &[[u8; 3]], w: usize, h: usize, corners: [Pt; 4], w_mm: f64, h_mm: f64, mm: f64) -> Result<Vec<[u8; 3]>, String> {
    let s: Vec<Sheet> = (0..3).map(|c| { let ch: Vec<u8> = rgb.iter().map(|p| p[c]).collect(); straighten(&ch, w, h, corners, w_mm, h_mm, mm) }).collect::<Result<_, _>>()?;
    Ok((0..s[0].px.len()).map(|i| [s[0].px[i], s[1].px[i], s[2].px[i]]).collect())
}

// ---------- size and straightening ----------

/// Straightens the part of the photo inside four points (clicked or found marks, in the order top-left,
/// top-right, bottom-right, bottom-left as seen in the photo) that are `w_mm` × `h_mm` apart in real life.
pub fn straighten(px: &[u8], w: usize, h: usize, corners: [Pt; 4], w_mm: f64, h_mm: f64, mm: f64) -> Result<Sheet, String> {
    if !(w_mm > 1.0 && h_mm > 1.0 && mm > 0.0) { return Err("Type the real width and height first.".into()); }
    let (ow, oh) = ((w_mm / mm).round() as usize, (h_mm / mm).round() as usize);
    if ow * oh > 40_000_000 { return Err("That is too large to straighten at this detail.\n\nHow to fix it: choose a coarser detail, or a smaller part of the photo.".into()); }
    // Output pixel (x, y), top row first, in mm from the top-left corner.
    let real = [(0.0, 0.0), (w_mm, 0.0), (w_mm, h_mm), (0.0, h_mm)];
    let hm = homography(&real, &corners).ok_or("Three of the four points are in a straight line. Click the four corners again.")?;
    let out = (0..ow * oh).map(|i| { let p = (((i % ow) as f64 + 0.5) * mm, ((i / ow) as f64 + 0.5) * mm); sample(px, w, h, apply_h(&hm, p)) }).collect();
    Ok(Sheet::gray(ow, oh, out, mm))
}

/// Size only, from two points `mm_apart` apart.
pub fn two_point(px: &[u8], w: usize, h: usize, a: Pt, b: Pt, mm_apart: f64) -> Result<Sheet, String> {
    let d = (a.0 - b.0).hypot(a.1 - b.1);
    if d < 5.0 { return Err("The two points are too close together. Click two points far apart, like the ends of a ruler.".into()); }
    if !(mm_apart > 0.0) { return Err("Type the real distance between the two points.".into()); }
    Ok(Sheet::gray(w, h, px.to_vec(), mm_apart / d))
}

fn sample(px: &[u8], w: usize, h: usize, p: Pt) -> u8 {
    let (x, y) = (p.0 - 0.5, p.1 - 0.5);
    if !(x >= 0.0 && y >= 0.0 && x <= (w - 1) as f64 && y <= (h - 1) as f64) { return 128; }
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let g = |x: usize, y: usize| px[y * w + x] as f64;
    ((g(x0, y0) * (1.0 - fx) + g(x1, y0) * fx) * (1.0 - fy) + (g(x0, y1) * (1.0 - fx) + g(x1, y1) * fx) * fy).round() as u8
}

/// The level that best splits a picture into two groups (Otsu's method).
pub fn otsu(v: impl Iterator<Item = u8>) -> u8 {
    let mut hist = [0u64; 256];
    let mut n = 0u64;
    for x in v { hist[x as usize] += 1; n += 1; }
    if n == 0 { return 128; }
    let total: f64 = (0..256).map(|i| i as f64 * hist[i] as f64).sum();
    let (mut wb, mut sb, mut best, mut at) = (0.0, 0.0, -1.0, 128u8);
    for t in 0..256 {
        wb += hist[t] as f64;
        if wb == 0.0 { continue; }
        let wf = n as f64 - wb;
        if wf == 0.0 { break; }
        sb += t as f64 * hist[t] as f64;
        let (mb, mf) = (sb / wb, (total - sb) / wf);
        let between = wb * wf * (mb - mf).powi(2);
        if between > best { best = between; at = t as u8; }
    }
    at
}

/// Connected groups of `true` pixels (4-neighbour). Each: pixel indices.
fn blobs(m: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; m.len()];
    let mut out = vec![];
    let mut stack = vec![];
    for s in 0..m.len() {
        if !m[s] || seen[s] { continue; }
        let mut b = vec![];
        seen[s] = true;
        stack.push(s);
        while let Some(i) = stack.pop() {
            b.push(i);
            let (x, y) = (i % w, i / w);
            let mut go = |j: usize| if m[j] && !seen[j] { seen[j] = true; stack.push(j); };
            if x > 0 { go(i - 1); }
            if x + 1 < w { go(i + 1); }
            if y > 0 { go(i - w); }
            if y + 1 < h { go(i + w); }
        }
        out.push(b);
    }
    out
}

struct Blob { n: usize, cx: f64, cy: f64, b: [usize; 4] }
fn info(p: &[usize], w: usize) -> Blob {
    let mut b = [usize::MAX, usize::MAX, 0, 0];
    let (mut sx, mut sy) = (0.0, 0.0);
    for &i in p { let (x, y) = (i % w, i / w); b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]; sx += x as f64; sy += y as f64; }
    Blob { n: p.len(), cx: sx / p.len() as f64 + 0.5, cy: sy / p.len() as f64 + 0.5, b }
}

/// Finds the four printed BurnWorks marks (a black square ring with a black centre, like a QR corner).
/// Returns their centres, top-left, top-right, bottom-right, bottom-left as seen in the photo.
pub fn find_marks(px: &[u8], w: usize, h: usize) -> Option<[Pt; 4]> {
    let t = otsu(px.iter().copied());
    let dark: Vec<bool> = px.iter().map(|&v| v <= t).collect();
    let bl: Vec<Blob> = blobs(&dark, w, h).iter().filter(|b| b.len() >= 9).map(|b| info(b, w)).collect();
    let mut c: Vec<Pt> = vec![];
    for o in &bl {
        let (bw, bh) = ((o.b[2] - o.b[0] + 1) as f64, (o.b[3] - o.b[1] + 1) as f64);
        if !(bw / bh > 0.5 && bw / bh < 2.0 && bw >= 7.0) { continue; }
        let fill = o.n as f64 / (bw * bh);
        if !(0.3..0.75).contains(&fill) { continue; } // a ring, not a solid blob
        let ok = bl.iter().any(|i| {
            i.b[0] > o.b[0] && i.b[2] < o.b[2] && i.b[1] > o.b[1] && i.b[3] < o.b[3]
                && (i.cx - o.cx).hypot(i.cy - o.cy) < 0.12 * bw.max(bh)
                && (0.15..0.6).contains(&(i.n as f64 / o.n as f64))
        });
        if ok { c.push((o.cx, o.cy)); }
    }
    if c.len() < 4 { return None; }
    let pick = |f: &dyn Fn(&Pt) -> f64, max: bool| -> Pt { *c.iter().max_by(|a, b| { let (x, y) = (f(a), f(b)); if max { x.total_cmp(&y) } else { y.total_cmp(&x) } }).unwrap() };
    let tl = pick(&|p| p.0 + p.1, false);
    let br = pick(&|p| p.0 + p.1, true);
    let tr = pick(&|p| p.0 - p.1, true);
    let bl_ = pick(&|p| p.0 - p.1, false);
    let all = [tl, tr, br, bl_];
    for i in 0..4 { for j in i + 1..4 { if (all[i].0 - all[j].0).hypot(all[i].1 - all[j].1) < 10.0 { return None; } } }
    Some(all)
}

/// Which pixels are tools, not background.
pub fn tool_mask(px: &[u8], w: usize, h: usize, s: &Settings) -> Vec<bool> {
    match s.background {
        Background::White => { let t = if s.sensitivity > 0 { s.sensitivity - 1 } else { otsu(px.iter().copied()) }; px.iter().map(|&v| v <= t).collect() }
        Background::Black => { let t = if s.sensitivity > 0 { 255 - s.sensitivity } else { otsu(px.iter().copied()) }; px.iter().map(|&v| v > t).collect() }
        Background::Auto => {
            // The background is what the edge of the photo mostly is; tools are whatever differs from it.
            let mut edge: Vec<u8> = (0..w).flat_map(|x| [px[x], px[(h - 1) * w + x]]).chain((0..h).flat_map(|y| [px[y * w], px[y * w + w - 1]])).collect();
            edge.sort_unstable();
            let bg = edge[edge.len() / 2] as i32;
            let diff: Vec<u8> = px.iter().map(|&v| (v as i32 - bg).unsigned_abs().min(255) as u8).collect();
            let t = if s.sensitivity > 0 { s.sensitivity } else { otsu(diff.iter().copied()).max(20) };
            diff.iter().map(|&d| d > t).collect()
        }
    }
}

/// Which pixels of a sheet are tools. With an empty photo: whatever changed between the two. With "Detect
/// contrasting colours" and a colour photo: whatever differs in colour from the background (orange handles on a
/// black box). Otherwise by brightness, as `tool_mask`.
pub fn sheet_mask(sh: &Sheet, s: &Settings) -> Vec<bool> {
    let (w, h) = (sh.w, sh.h);
    let rgb = || sh.rgb.clone().unwrap_or_else(|| sh.px.iter().map(|&v| [v, v, v]).collect());
    if let Some(e) = &sh.empty {
        // The two photos may be a little out of line (clicked corners are never exact): try shifting the empty one by
        // up to about 2 mm and keep the shift that matches best, then compare pixel by pixel so edges stay sharp.
        let a = rgb();
        let f = |p: [u8; 3]| [p[0] as f32, p[1] as f32, p[2] as f32];
        let r = (2.0 / sh.mm).round().clamp(1.0, 8.0) as isize;
        let at = |x: usize, y: usize, dx: isize, dy: isize| -> [u8; 3] { let (xx, yy) = ((x as isize + dx).clamp(0, w as isize - 1) as usize, (y as isize + dy).clamp(0, h as isize - 1) as usize); e[yy * w + xx] };
        let mut best = (u64::MAX, 0isize, 0isize);
        for dy in -r..=r { for dx in -r..=r {
            let mut sum = 0u64;
            for y in (0..h).step_by(3) { for x in (0..w).step_by(3) { sum += color_dist(f(a[y * w + x]), f(at(x, y, dx, dy))) as u64; } }
            if sum < best.0 || (sum == best.0 && dx.abs() + dy.abs() < best.1.abs() + best.2.abs()) { best = (sum, dx, dy); }
        } }
        let diff: Vec<u8> = (0..w * h).map(|i| color_dist(f(a[i]), f(at(i % w, i / w, best.1, best.2)))).collect();
        // Most of the photo is unchanged background: its middle difference is just camera noise, and anything
        // clearly above that has changed (even a tool only a little lighter than the box floor under it).
        let t = if s.sensitivity > 0 { s.sensitivity } else { let mut v = diff.clone(); v.sort_unstable(); (v[v.len() / 2] as u16 + 15).min(254) as u8 };
        return diff.iter().map(|&d| d > t).collect();
    }
    if s.background == Background::Auto {
        if let Some(c) = &sh.rgb {
            // The background colour: what the edge of the photo mostly is, each colour on its own.
            let edge: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).collect();
            let bg: [f32; 3] = std::array::from_fn(|k| { let mut v: Vec<u8> = edge.iter().map(|&i| c[i][k]).collect(); v.sort_unstable(); v[v.len() / 2] as f32 });
            let diff: Vec<u8> = c.iter().map(|p| color_dist([p[0] as f32, p[1] as f32, p[2] as f32], bg)).collect();
            let t = if s.sensitivity > 0 { s.sensitivity } else { otsu(diff.iter().copied()).max(20) };
            return diff.iter().map(|&d| d > t).collect();
        }
    }
    tool_mask(&sh.px, w, h, s)
}

/// How different two colours are, 0 (same) to 255.
fn color_dist(a: [f32; 3], b: [f32; 3]) -> u8 { (((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)) / 3.0).sqrt().round().min(255.0) as u8 }

/// After finding: says plainly when the result is probably wrong (the background could not be told from the tools),
/// with how to fix it. None when it looks fine.
pub fn check(sh: &Sheet, s: &Settings, found: &[Found]) -> Option<String> {
    let (w, h) = (sh.w, sh.h);
    let mask = sheet_mask(sh, s);
    let total = (w * h).max(1) as f64;
    let on = mask.iter().filter(|&&m| m).count() as f64 / total;
    let edge_big = blobs(&mask, w, h).iter().filter(|b| { let o = info(b, w); o.b[0] == 0 || o.b[1] == 0 || o.b[2] + 1 == w || o.b[3] + 1 == h }).map(|b| b.len()).max().unwrap_or(0) as f64 / total;
    let found_area: f64 = found.iter().map(|f| ring_area(&f.pts).abs()).sum::<f64>() / (total * sh.mm * sh.mm);
    let fix = if sh.empty.is_some() {
        "How to fix it:\n• Take both photos from the same spot, with the same light, and nothing else moved.\n• Click the same four corners on both photos (or have the four marks in both).\n• Tools the same shade as what is under them (black jaws on a black box) barely change the photo: lay a sheet of white paper under them for both photos, or raise Sensitivity."
    } else {
        "How to fix it:\n• Lay the tools on a plain board of a very different shade: white board for dark tools, black for light ones.\n• Or tick \"Compare with an empty photo\" and take a second photo of the same place without the tools.\n• Tools with coloured handles: set Background to \"Detect contrasting colours\".\n• Use even light from both sides and no flash."
    };
    if edge_big > 0.15 || on > 0.5 {
        Some(format!("The background could not be told apart from the tools: most of the photo looks like one big object running off its edge, so it was left out. This happens when the background is not plain, or is about the same shade as the tools (like dark tools in a black box).\n\n{fix}"))
    } else if !found.is_empty() && found_area < 0.01 {
        Some(format!("Only small pieces were found, not whole tools. The tools are probably about the same shade as the background.\n\n{fix}"))
    } else { None }
}

/// Finds a coin: the roundest solid object. Returns its centre and diameter in pixels.
pub fn find_coin(mask: &[bool], w: usize, h: usize) -> Option<(Pt, f64)> {
    let mut best: Option<(f64, Pt, f64)> = None;
    for b in blobs(mask, w, h) {
        if b.len() < 50 { continue; }
        let o = info(&b, w);
        let (bw, bh) = ((o.b[2] - o.b[0] + 1) as f64, (o.b[3] - o.b[1] + 1) as f64);
        if (bw / bh - 1.0).abs() > 0.12 { continue; }
        let fill = o.n as f64 / (bw * bh);
        let err = (fill - std::f64::consts::FRAC_PI_4).abs();
        if err > 0.06 { continue; }
        let d = 2.0 * (o.n as f64 / std::f64::consts::PI).sqrt();
        if best.as_ref().is_none_or(|x| err < x.0) { best = Some((err, (o.cx, o.cy), d)); }
    }
    best.map(|b| (b.1, b.2))
}

/// Scales a photo so one pixel is `mm`, from a coin `coin_mm` across. Also says where the coin is, so it is left out.
pub fn coin_scale(px: &[u8], w: usize, h: usize, s: &Settings, coin_mm: f64) -> Result<(Sheet, Pt), String> {
    let m = tool_mask(px, w, h, s);
    let (c, d) = find_coin(&m, w, h).ok_or("No coin was found. Put the coin flat on the background, away from the tools, with nothing touching it, and take the photo from straight above.")?;
    Ok((Sheet::gray(w, h, px.to_vec(), coin_mm / d), c))
}

/// Finds a large flat piece (such as a cut-out drawer insert) lying on a surface of a different shade, with tools on
/// it. Returns the corners of its straight sides, top-left, top-right, bottom-right, bottom-left as seen in the photo.
/// Rounded corners are fine: each side is a straight line fitted to the middle of that side, and the corners are
/// where those lines cross (the corners of the shape's box).
pub fn find_piece(px: &[u8], w: usize, h: usize) -> Option<[Pt; 4]> {
    if w < 20 || h < 20 { return None; }
    let t = otsu(px.iter().copied());
    // The piece: the biggest light or dark area that does not run off the photo.
    let mut best: Option<Vec<usize>> = None;
    for light in [true, false] {
        let m: Vec<bool> = px.iter().map(|&v| if light { v > t } else { v <= t }).collect();
        for b in blobs(&m, w, h) {
            if b.len() < w * h / 12 || best.as_ref().is_some_and(|x| x.len() >= b.len()) { continue; }
            let o = info(&b, w);
            if o.b[0] == 0 || o.b[1] == 0 || o.b[2] + 1 == w || o.b[3] + 1 == h { continue; }
            best = Some(b);
        }
    }
    let mut m = vec![false; w * h];
    for i in best? { m[i] = true; }
    // The tools on it are holes in it: everything the outside cannot reach is the piece.
    let mut out = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).filter(|&i| !m[i]).collect();
    for &i in &stack { out[i] = true; }
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        for j in [if x > 0 { Some(i - 1) } else { None }, if x + 1 < w { Some(i + 1) } else { None }, if y > 0 { Some(i - w) } else { None }, if y + 1 < h { Some(i + w) } else { None }].into_iter().flatten() {
            if !m[j] && !out[j] { out[j] = true; stack.push(j); }
        }
    }
    let edge: Vec<Pt> = (0..w * h).filter(|&i| !out[i] && { let (x, y) = (i % w, i / w); (x > 0 && out[i - 1]) || (x + 1 < w && out[i + 1]) || (y > 0 && out[i - w]) || (y + 1 < h && out[i + w]) }).map(|i| ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5)).collect();
    if edge.len() < 40 { return None; }
    let pick = |f: &dyn Fn(&Pt) -> f64, max: bool| -> Pt { *edge.iter().max_by(|a, b| { let (x, y) = (f(a), f(b)); if max { x.total_cmp(&y) } else { y.total_cmp(&x) } }).unwrap() };
    let rough = [pick(&|p| p.0 + p.1, false), pick(&|p| p.0 - p.1, true), pick(&|p| p.0 + p.1, true), pick(&|p| p.0 - p.1, false)];
    // Each side: a straight line through the middle 60% of the edge between two rough corners.
    let mut lines: Vec<(Pt, Pt)> = vec![];
    for k in 0..4 {
        let (a, b) = (rough[k], rough[(k + 1) % 4]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        if len < 10.0 { return None; }
        let d = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let near: Vec<Pt> = edge.iter().copied().filter(|p| { let (vx, vy) = (p.0 - a.0, p.1 - a.1); let along = vx * d.0 + vy * d.1; let off = (vx * d.1 - vy * d.0).abs(); along > 0.2 * len && along < 0.8 * len && off < 0.06 * len + 3.0 }).collect();
        if near.len() < 10 { return None; }
        let n = near.len() as f64;
        let c = (near.iter().map(|p| p.0).sum::<f64>() / n, near.iter().map(|p| p.1).sum::<f64>() / n);
        let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
        for p in &near { let (x, y) = (p.0 - c.0, p.1 - c.1); sxx += x * x; sxy += x * y; syy += y * y; }
        let ang = 0.5 * (2.0 * sxy).atan2(sxx - syy);
        lines.push((c, (ang.cos(), ang.sin())));
    }
    let cross = |(p, d): (Pt, Pt), (q, e): (Pt, Pt)| -> Option<Pt> {
        let den = d.0 * e.1 - d.1 * e.0;
        if den.abs() < 0.2 { return None; } // nearly parallel: not two sides of a box
        let s = ((q.0 - p.0) * e.1 - (q.1 - p.1) * e.0) / den;
        Some((p.0 + s * d.0, p.1 + s * d.1))
    };
    let mut c = [(0.0, 0.0); 4];
    for k in 0..4 { c[k] = cross(lines[(k + 3) % 4], lines[k])?; }
    let (wf, hf) = (w as f64, h as f64);
    if c.iter().any(|p| p.0 < -0.1 * wf || p.1 < -0.1 * hf || p.0 > 1.1 * wf || p.1 > 1.1 * hf) { return None; }
    Some(c)
}

/// Long side over short side of the four corners (how far from square the piece looks).
pub fn piece_ratio(c: &[Pt; 4]) -> f64 {
    let d = |a: Pt, b: Pt| (a.0 - b.0).hypot(a.1 - b.1);
    let (across, down) = ((d(c[0], c[1]) + d(c[3], c[2])) / 2.0, (d(c[0], c[3]) + d(c[1], c[2])) / 2.0);
    across.max(down) / across.min(down).max(1e-9)
}

/// The corners in the order that matches a shape `w_mm` × `h_mm`: when the piece lies turned a quarter turn in the
/// photo (its long side up and down while the shape's long side goes across), its left side becomes the top.
pub fn piece_corners_for(c: [Pt; 4], w_mm: f64, h_mm: f64) -> [Pt; 4] {
    let d = |a: Pt, b: Pt| (a.0 - b.0).hypot(a.1 - b.1);
    let across_longer = d(c[0], c[1]) + d(c[3], c[2]) >= d(c[0], c[3]) + d(c[1], c[2]);
    if across_longer == (w_mm >= h_mm) { c } else { [c[3], c[0], c[1], c[2]] }
}

/// Every tool on the sheet as an outline in mm (y up, the sheet's bottom-left corner at 0,0).
/// Things touching the edge of the sheet (the marks, or a tool sticking out of the photo) and the coin are left out;
/// the second number says how many tools were left out for touching the edge.
pub fn find_tools(sh: &Sheet, s: &Settings, skip: Option<Pt>) -> (Vec<Found>, usize) {
    let (w, h) = (sh.w, sh.h);
    let mut mask = sheet_mask(sh, s);
    // Smooth the edge a little: close small gaps in the mask (shadows between a tool and the board are not filled).
    let r = (s.smooth / sh.mm).round().clamp(0.0, 8.0) as usize;
    if r > 0 { mask = open_close(&mask, w, h, r); }
    let mut out = vec![];
    let mut edge = 0;
    for b in blobs(&mask, w, h) {
        let o = info(&b, w);
        if (b.len() as f64) * sh.mm * sh.mm < s.min_area.max(1.0) { continue; }
        if let Some(c) = skip { if c.0 >= o.b[0] as f64 && c.0 <= o.b[2] as f64 + 1.0 && c.1 >= o.b[1] as f64 && c.1 <= o.b[3] as f64 + 1.0 { continue; } }
        if o.b[0] == 0 || o.b[1] == 0 || o.b[2] + 1 == w || o.b[3] + 1 == h { edge += 1; continue; }
        // A small picture of just this tool, padded, white outside it.
        let pad = 3;
        let (x0, y0) = (o.b[0].saturating_sub(pad), o.b[1].saturating_sub(pad));
        let (x1, y1) = ((o.b[2] + pad + 1).min(w), (o.b[3] + pad + 1).min(h));
        let (cw, ch) = (x1 - x0, y1 - y0);
        let mut light = vec![255u8; cw * ch];
        for &i in &b { let (x, y) = (i % w, i / w); light[(y - y0) * cw + (x - x0)] = 0; }
        if s.fill_holes { fill_holes(&mut light, cw, ch); }
        let rings = burnworks_job::picture::trace(&light, cw, ch, &burnworks_job::picture::TraceSettings { threshold: 128, smooth: 0.0, ignore: 4.0, tolerance: 0.4, centre_line: false, ..Default::default() });
        // The biggest ring is the tool's outside edge; the others are its holes. Picture units are centred on the
        // crop, y up.
        let mut rings: Vec<Vec<Pt>> = rings.into_iter().map(|r| r.0).collect();
        rings.sort_by(|a, b| ring_area(b).abs().total_cmp(&ring_area(a).abs()));
        if rings.is_empty() { continue; }
        let ring = rings.remove(0);
        let to_mm = |p: Pt| -> Pt { ((p.0 + cw as f64 / 2.0 + x0 as f64) * sh.mm, (h as f64 - (ch as f64 / 2.0 - p.1 + y0 as f64)) * sh.mm) };
        let tool: Vec<Pt> = ring.iter().map(|&p| to_mm(p)).collect();
        let grown = if s.clearance.abs() > 1e-9 { burnworks_job::shapeops::offset(&vec![tool.clone()], s.clearance, burnworks_job::shapeops::Corner::Round) } else { vec![tool.clone()] };
        let Some(pts) = grown.into_iter().max_by(|a, b| ring_area(a).abs().total_cmp(&ring_area(b).abs())) else { continue };
        // Fill holes off: each hole stays as an island, made smaller by the clearance so the tool still drops in.
        // A hole too small to keep after that is filled.
        let holes: Vec<Vec<Pt>> = if s.fill_holes { vec![] } else {
            rings.iter().filter_map(|r| {
                let hole: Vec<Pt> = r.iter().map(|&p| to_mm(p)).collect();
                let shrunk = if s.clearance.abs() > 1e-9 { burnworks_job::shapeops::offset(&vec![hole], -s.clearance, burnworks_job::shapeops::Corner::Round) } else { vec![hole] };
                shrunk.into_iter().filter(|q| q.len() > 2 && ring_area(q).abs() >= s.min_area.max(1.0) / 10.0).max_by(|a, b| ring_area(a).abs().total_cmp(&ring_area(b).abs()))
            }).collect()
        };
        let size = ((o.b[2] - o.b[0] + 1) as f64 * sh.mm, (o.b[3] - o.b[1] + 1) as f64 * sh.mm);
        out.push(Found { pts, holes, size, thumb: thumb(&sh.px, w, (x0, y0, cw, ch), 96) });
    }
    out.sort_by(|a, b| b.size.0.max(b.size.1).total_cmp(&a.size.0.max(a.size.1)));
    (out, edge)
}

fn ring_area(p: &[Pt]) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0 }

/// Opening then closing with a square of radius r: removes specks and fills hairline gaps.
fn open_close(m: &[bool], w: usize, h: usize, r: usize) -> Vec<bool> {
    let grow = |m: &[bool], on: bool| -> Vec<bool> {
        // Separable: rows then columns. `on` true grows the tool, false shrinks it.
        let mut a = vec![!on; m.len()];
        for y in 0..h { for x in 0..w { let lo = x.saturating_sub(r); let hi = (x + r).min(w - 1); a[y * w + x] = if on { (lo..=hi).any(|k| m[y * w + k]) } else { (lo..=hi).all(|k| m[y * w + k]) }; } }
        let mut b = vec![!on; m.len()];
        for y in 0..h { let lo = y.saturating_sub(r); let hi = (y + r).min(h - 1); for x in 0..w { b[y * w + x] = if on { (lo..=hi).any(|k| a[k * w + x]) } else { (lo..=hi).all(|k| a[k * w + x]) }; } }
        b
    };
    let opened = grow(&grow(m, false), true);
    grow(&grow(&opened, true), false)
}

/// Makes enclosed white areas black (the hole in a ring spanner becomes part of the pocket).
fn fill_holes(light: &mut [u8], w: usize, h: usize) {
    let mut outside = vec![false; w * h];
    let mut stack: Vec<usize> = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])).filter(|&i| light[i] > 128).collect();
    for &i in &stack { outside[i] = true; }
    while let Some(i) = stack.pop() {
        let (x, y) = (i % w, i / w);
        let mut go = |j: usize| if !outside[j] && light[j] > 128 { outside[j] = true; stack.push(j); };
        if x > 0 { go(i - 1); }
        if x + 1 < w { go(i + 1); }
        if y > 0 { go(i - w); }
        if y + 1 < h { go(i + w); }
    }
    for i in 0..w * h { if !outside[i] { light[i] = 0; } }
}

fn thumb(px: &[u8], w: usize, (x0, y0, cw, ch): (usize, usize, usize, usize), max: usize) -> (usize, usize, Vec<u8>) {
    let k = (cw.max(ch) as f64 / max as f64).max(1.0);
    let (tw, th) = (((cw as f64 / k).round() as usize).max(1), ((ch as f64 / k).round() as usize).max(1));
    let v = (0..tw * th).map(|i| { let (x, y) = (((i % tw) as f64 * k) as usize, ((i / tw) as f64 * k) as usize); px[(y0 + y.min(ch - 1)) * w + x0 + x.min(cw - 1)] }).collect();
    (tw, th, v)
}

/// The printable mark sheet as an SVG at true size. `a4` picks A4 paper instead of US Letter.
/// Also has a 100 mm check line, to confirm the printer did not shrink the page.
pub fn mark_sheet_svg(a4: bool) -> String {
    let (pw, ph) = if a4 { (210.0, 297.0) } else { (215.9, 279.4) };
    let (mw, mh) = sheet_marks(a4);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw}mm\" height=\"{ph}mm\" viewBox=\"0 0 {pw} {ph}\">\n<rect width=\"{pw}\" height=\"{ph}\" fill=\"white\"/>\n");
    for (x, y) in [(MARK_INSET, MARK_INSET), (MARK_INSET + mw, MARK_INSET), (MARK_INSET + mw, MARK_INSET + mh), (MARK_INSET, MARK_INSET + mh)] { s += &mark_svg(x, y); }
    let mid = ph / 2.0;
    s += &format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Arial\" font-size=\"5\" text-anchor=\"middle\">BurnWorks size marks ({}). Print at 100% / Actual size.</text>\n", pw / 2.0, MARK_INSET + 4.0, if a4 { "A4" } else { "US Letter" });
    s += &format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Arial\" font-size=\"4\" text-anchor=\"middle\">Mark centres: {mw:.1} mm across, {mh:.1} mm down. Lay the tools inside the four marks.</text>\n", pw / 2.0, MARK_INSET + 10.0);
    let x0 = (pw - 100.0) / 2.0;
    s += &format!("<line x1=\"{x0}\" y1=\"{mid}\" x2=\"{}\" y2=\"{mid}\" stroke=\"#999\" stroke-width=\"0.3\"/><line x1=\"{x0}\" y1=\"{}\" x2=\"{x0}\" y2=\"{}\" stroke=\"#999\" stroke-width=\"0.3\"/><line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#999\" stroke-width=\"0.3\"/>\n", x0 + 100.0, mid - 3.0, mid + 3.0, x0 + 100.0, mid - 3.0, x0 + 100.0, mid + 3.0);
    s += &format!("<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Arial\" font-size=\"3\" fill=\"#999\" text-anchor=\"middle\">Check: this line must measure exactly 100 mm. If not, print again at 100%.</text>\n", pw / 2.0, mid + 7.0);
    s + "</svg>\n"
}
/// One mark centred at (x, y): 7 × 7 cells, a ring of 1 cell with a 3 × 3 centre.
pub fn mark_svg(x: f64, y: f64) -> String {
    let c = MARK_SIZE / 7.0;
    let o = MARK_SIZE / 2.0;
    format!("<rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"none\" stroke=\"black\" stroke-width=\"{:.3}\"/><rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" fill=\"black\"/>\n", x - o + c / 2.0, y - o + c / 2.0, MARK_SIZE - c, MARK_SIZE - c, c, x - 1.5 * c, y - 1.5 * c, 3.0 * c, 3.0 * c)
}
/// Four single marks on one page, to cut apart and tape to the corners of a poster board.
pub fn loose_marks_svg() -> String {
    let mut s = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"215.9mm\" height=\"279.4mm\" viewBox=\"0 0 215.9 279.4\">\n<rect width=\"215.9\" height=\"279.4\" fill=\"white\"/>\n".to_string();
    for (i, (x, y)) in [(60.0, 70.0), (156.0, 70.0), (60.0, 190.0), (156.0, 190.0)].iter().enumerate() {
        s += &mark_svg(*x, *y);
        s += &format!("<rect x=\"{}\" y=\"{}\" width=\"40\" height=\"40\" fill=\"none\" stroke=\"#bbb\" stroke-width=\"0.2\" stroke-dasharray=\"2 2\"/><text x=\"{x}\" y=\"{}\" font-family=\"Arial\" font-size=\"4\" text-anchor=\"middle\">Mark {}</text>\n", x - 20.0, y - 20.0, y + 16.0, i + 1);
    }
    s + "<text x=\"108\" y=\"20\" font-family=\"Arial\" font-size=\"5\" text-anchor=\"middle\">Cut along the dashed squares. Tape one mark near each corner of the board.</text>\n<text x=\"108\" y=\"27\" font-family=\"Arial\" font-size=\"4\" text-anchor=\"middle\">Then measure from centre to centre: across (top two) and down (left two).</text>\n</svg>\n"
}
