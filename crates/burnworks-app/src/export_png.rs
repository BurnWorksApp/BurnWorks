//! Export the design as a PNG picture at a chosen resolution (DPI): each shape in its layer's colour (filled where the
//! layer fills, as thin lines elsewhere), pictures as they look in the design, on white or on a see-through
//! background. Shapes get smooth (antialiased) edges from a scanline fill that measures how much of each pixel a
//! shape covers. The picture is made a strip at a time, so even a large one needs little memory while it is made.
//!
//! The page area is the same as the PDF export's (export_pdf::area).

use crate::doc::*;
use crate::export_pdf::{adjusted, fills};
use std::io::Write;

/// The largest picture made, in pixels (100 megapixels).
pub const MAX_PIXELS: u64 = 100_000_000;
/// The resolutions offered (dots per inch).
pub const DPIS: [u32; 5] = [96, 150, 300, 600, 1000];
/// Lines are this wide (mm), and never thinner than one pixel.
const LINE: f64 = 0.1;
/// Rows made at a time.
const BAND: usize = 128;
/// Steps measured inside each pixel row for smooth edges.
const SUB: usize = 5;

/// The picture's size in pixels for an area (bed mm) at `dpi`.
pub fn pixels(area: [f64; 4], dpi: f64) -> (u64, u64) {
    let k = dpi / 25.4;
    let f = |mm: f64| ((mm * k).ceil().max(1.0)).min(u32::MAX as f64) as u64;
    (f(area[2] - area[0]), f(area[3] - area[1]))
}

/// The highest resolution (whole DPI) that keeps the picture within the limit; 0 if none does.
pub fn fitting_dpi(area: [f64; 4]) -> u32 {
    let (w, h) = ((area[2] - area[0]).max(1e-6), (area[3] - area[1]).max(1e-6));
    let mut d = (25.4 * (MAX_PIXELS as f64 / (w * h)).sqrt()).floor().min(100_000.0) as u32;
    while d > 0 { let (a, b) = pixels(area, d as f64); if a * b <= MAX_PIXELS { break; } d -= 1; }
    d
}

/// Checks the size before anything is made: Ok((width, height)) in pixels, or why not and which DPI would fit.
pub fn check(area: [f64; 4], dpi: f64) -> Result<(usize, usize), String> {
    if !(dpi.is_finite() && (10.0..=10_000.0).contains(&dpi)) { return Err("Choose a resolution between 10 and 10000 DPI.\n\nHow to fix it: pick one of the listed resolutions, such as 300 DPI.".into()); }
    let (w, h) = pixels(area, dpi);
    if w * h <= MAX_PIXELS { return Ok((w as usize, h as usize)); }
    let fit = fitting_dpi(area);
    let mp = (w * h) as f64 / 1e6;
    let how = if fit >= 10 {
        let pick = DPIS.iter().rev().find(|&&x| x <= fit).map(|x| format!(" (of the listed ones, {x} DPI)")).unwrap_or_default();
        format!("choose {fit} DPI or less{pick}, or export a smaller area (\"Fit the design\" instead of the whole bed).")
    } else { "export a smaller area, or make the design smaller.".to_string() };
    Err(format!("At {dpi:.0} DPI the picture would be {w} x {h} pixels ({mp:.0} megapixels). The most BurnWorks makes is {} megapixels, so large pictures do not run your computer out of memory.\n\nHow to fix it: {how}", MAX_PIXELS / 1_000_000))
}

/// One straight piece of an outline in pixels (y down), from top `y0` to bottom `y1`; `dir` is +1 going down.
struct Edge { y0: f64, y1: f64, x0: f64, dxdy: f64, dir: i32 }

/// Something to paint: a filled area (shapes, or lines turned into thin areas), or a picture.
enum Item {
    Area { edges: Vec<Edge>, even_odd: bool, rgb: [u8; 3], top: f64, bottom: f64, next: usize, active: Vec<usize> },
    Pic { shade: Vec<u8>, w: usize, h: usize, m: Mat, det: f64, top: f64, bottom: f64, left: f64, right: f64, k: usize },
}

fn area_item(polys: &[Vec<(f64, f64)>], even_odd: bool, rgb: [u8; 3]) -> Option<Item> {
    let mut edges = vec![];
    for p in polys {
        if p.len() < 3 { continue; }
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            if !(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()) || a.1 == b.1 { continue; }
            let (t, u, dir) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
            edges.push(Edge { y0: t.1, y1: u.1, x0: t.0, dxdy: (u.0 - t.0) / (u.1 - t.1), dir });
        }
    }
    if edges.is_empty() { return None; }
    edges.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let top = edges[0].y0;
    let bottom = edges.iter().map(|e| e.y1).fold(f64::MIN, f64::max);
    Some(Item::Area { edges, even_odd, rgb, top, bottom, next: 0, active: vec![] })
}

/// Lines as thin areas `width` pixels wide: one box per straight piece, all turned the same way round so where they
/// overlap they join rather than cancel out; squared ends fill the corners.
fn stroke_polys(paths: &[(Vec<(f64, f64)>, bool)], width: f64) -> Vec<Vec<(f64, f64)>> {
    let r = width / 2.0;
    let mut out = vec![];
    for (pts, closed) in paths {
        let n = pts.len();
        let segs = if *closed && n > 2 { n } else { n.saturating_sub(1) };
        for i in 0..segs.max(if n == 1 { 1 } else { 0 }) {
            let a = pts[i];
            let b = if n == 1 { a } else { pts[(i + 1) % n] };
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = dx.hypot(dy);
            let (ux, uy) = if len > 1e-12 { (dx / len, dy / len) } else { (1.0, 0.0) };
            let (a, b) = ((a.0 - ux * r, a.1 - uy * r), (b.0 + ux * r, b.1 + uy * r));
            let (nx, ny) = (-uy * r, ux * r);
            let mut q = vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)];
            let turn: f64 = (0..4).map(|k| { let (p, s) = (q[k], q[(k + 1) % 4]); p.0 * s.1 - s.0 * p.1 }).sum();
            if turn < 0.0 { q.reverse(); }
            out.push(q);
        }
    }
    out
}

/// Adds `wgt` of cover between x positions `xa` and `xb` of one pixel row: the partly covered end pixels by how much
/// they are covered, the ones in between through a running total (so a wide area costs no more than a narrow one).
fn span(frac: &mut [f32], diff: &mut [f32], xa: f64, xb: f64, wgt: f32) {
    let w = frac.len() as f64;
    let (xa, xb) = (xa.clamp(0.0, w), xb.clamp(0.0, w));
    if xb <= xa { return; }
    let (ia, ib) = (xa.floor() as usize, xb.floor() as usize);
    if ia == ib { frac[ia.min(frac.len() - 1)] += ((xb - xa) as f32) * wgt; return; }
    frac[ia] += ((ia as f64 + 1.0 - xa) as f32) * wgt;
    diff[ia + 1] += wgt;
    diff[ib] -= wgt;
    if ib < frac.len() { frac[ib] += ((xb - ib as f64) as f32) * wgt; }
}

/// Paints `rgb` at `cover` (0 to 1) over the pixel at `px` (RGBA).
fn blend(px: &mut [u8], rgb: [u8; 3], cover: f32) {
    let a = cover.clamp(0.0, 1.0);
    if a <= 0.0 { return; }
    let da = px[3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    for c in 0..3 { px[c] = ((rgb[c] as f32 * a + px[c] as f32 * da * (1.0 - a)) / oa).round().clamp(0.0, 255.0) as u8; }
    px[3] = (oa * 255.0).round() as u8;
}

/// The design as a PNG picture. `area` is the part of the bed shown (bed mm, see export_pdf::area); `dpi` the
/// resolution; `transparent` leaves the background see-through instead of white.
pub fn png(d: &Doc, area: [f64; 4], dpi: f64, transparent: bool, color: impl Fn(usize) -> (u8, u8, u8)) -> Result<Vec<u8>, String> {
    let (w, h) = check(area, dpi)?;
    let k = dpi / 25.4;
    let to_px = |q: (f64, f64)| ((q.0 - area[0]) * k, (area[3] - q.1) * k);
    let line = (LINE * k).max(1.0);
    let mut items: Vec<Item> = vec![];
    for o in &d.objs {
        if let Kind::Image { w: pw, h: ph, px, adj, .. } = &o.kind {
            let Some(shade) = adjusted(*pw, *ph, px, adj) else { continue };
            let m = o.at;
            let det = m[0] * m[3] - m[1] * m[2];
            if det.abs() < 1e-12 || !m.iter().all(|x| x.is_finite()) { continue; }
            let b = o.bounds();
            let (p0, p1) = (to_px((b[0], b[3])), to_px((b[2], b[1])));
            // Several samples per pixel when a pixel of the export covers several of the picture's.
            let samples = ((1.0 / k) / det.abs().sqrt()).ceil().clamp(1.0, 4.0) as usize;
            items.push(Item::Pic { shade, w: *pw, h: *ph, m, det, top: p0.1, bottom: p1.1, left: p0.0, right: p1.0, k: samples });
            continue;
        }
        let c = color(o.layer);
        let rgb = [c.0, c.1, c.2];
        let paths: Vec<(Vec<(f64, f64)>, bool)> = o.outlines().into_iter().filter(|p| !p.pts.is_empty()).map(|p| (p.pts.into_iter().map(to_px).collect(), p.closed)).collect();
        if fills(d, o.layer) {
            let rings: Vec<Vec<(f64, f64)>> = paths.iter().filter(|p| p.1).map(|p| p.0.clone()).collect();
            if let Some(i) = area_item(&rings, true, rgb) { items.push(i); }
            let open: Vec<_> = paths.into_iter().filter(|p| !p.1).collect();
            if let Some(i) = area_item(&stroke_polys(&open, line), false, rgb) { items.push(i); }
        } else if let Some(i) = area_item(&stroke_polys(&paths, line), false, rgb) { items.push(i); }
    }

    let bg: [u8; 4] = if transparent { [255, 255, 255, 0] } else { [255, 255, 255, 255] };
    let bpp = if transparent { 4 } else { 3 };
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Never more rows than the picture has: a very wide, very thin export stays small in memory.
    let mut band = vec![0u8; w * BAND.min(h) * 4];
    let (mut frac, mut diff) = (vec![0f32; w], vec![0f32; w + 1]);
    let (mut row, mut prev) = (Vec::with_capacity(w * bpp + 1), vec![0u8; w * bpp]);
    let mut r0 = 0;
    while r0 < h {
        let rows = BAND.min(h - r0);
        for px in band[..w * rows * 4].chunks_mut(4) { px.copy_from_slice(&bg); }
        for it in items.iter_mut() {
            match it {
                Item::Area { edges, even_odd, rgb, top, bottom, next, active } => {
                    if *bottom <= r0 as f64 || *top >= (r0 + rows) as f64 { continue; }
                    let ya = (top.floor().max(r0 as f64)) as usize;
                    let yb = (bottom.ceil().min((r0 + rows) as f64)) as usize;
                    let mut xs: Vec<(f64, i32)> = vec![];
                    for y in ya..yb {
                        frac.iter_mut().for_each(|v| *v = 0.0);
                        diff.iter_mut().for_each(|v| *v = 0.0);
                        let (mut lo, mut hi) = (usize::MAX, 0usize);
                        for s in 0..SUB {
                            let sy = y as f64 + (s as f64 + 0.5) / SUB as f64;
                            while *next < edges.len() && edges[*next].y0 <= sy { active.push(*next); *next += 1; }
                            active.retain(|&e| edges[e].y1 > sy);
                            xs.clear();
                            for &e in active.iter() { let g = &edges[e]; xs.push((g.x0 + (sy - g.y0) * g.dxdy, g.dir)); }
                            if xs.len() < 2 { continue; }
                            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                            let wgt = 1.0 / SUB as f32;
                            let mut wind = 0;
                            for j in 0..xs.len() - 1 {
                                wind = if *even_odd { wind ^ 1 } else { wind + xs[j].1 };
                                if wind != 0 && xs[j + 1].0 > xs[j].0 {
                                    span(&mut frac, &mut diff, xs[j].0, xs[j + 1].0, wgt);
                                    lo = lo.min(xs[j].0.floor().max(0.0) as usize);
                                    hi = hi.max((xs[j + 1].0.ceil().max(0.0) as usize).min(w));
                                }
                            }
                        }
                        if lo >= hi { continue; }
                        let line = &mut band[(y - r0) * w * 4..(y - r0 + 1) * w * 4];
                        let mut run = 0f32;
                        for x in 0..hi { run += diff[x]; if x >= lo { let c = run + frac[x]; if c > 0.001 { blend(&mut line[x * 4..x * 4 + 4], *rgb, c); } } }
                    }
                }
                Item::Pic { shade, w: pw, h: ph, m, det, top, bottom, left, right, k: n } => {
                    if *bottom <= r0 as f64 || *top >= (r0 + rows) as f64 { continue; }
                    let ya = (top.floor().max(r0 as f64)) as usize;
                    let yb = (bottom.ceil().min((r0 + rows) as f64)) as usize;
                    let xa = left.floor().max(0.0) as usize;
                    let xb = (right.ceil().max(0.0) as usize).min(w);
                    let (fw, fh) = (*pw as f64, *ph as f64);
                    let get = |u: f64, v: f64| -> f64 {
                        // Smooth (bilinear) reading between pixel centres.
                        let (u, v) = ((u - 0.5).clamp(0.0, fw - 1.0), (v - 0.5).clamp(0.0, fh - 1.0));
                        let (x0, y0) = (u.floor() as usize, v.floor() as usize);
                        let (x1, y1) = ((x0 + 1).min(*pw - 1), (y0 + 1).min(*ph - 1));
                        let (fx, fy) = (u - x0 as f64, v - y0 as f64);
                        let p = |x: usize, y: usize| shade[y * *pw + x] as f64;
                        (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
                    };
                    for y in ya..yb {
                        let line = &mut band[(y - r0) * w * 4..(y - r0 + 1) * w * 4];
                        for x in xa..xb {
                            let (mut sum, mut cnt) = (0.0, 0usize);
                            for j in 0..*n {
                                for i in 0..*n {
                                    let bx = area[0] + (x as f64 + (i as f64 + 0.5) / *n as f64) / k - m[4];
                                    let by = area[3] - (y as f64 + (j as f64 + 0.5) / *n as f64) / k - m[5];
                                    let u = (m[3] * bx - m[2] * by) / *det + fw / 2.0;
                                    let v = fh / 2.0 - (m[0] * by - m[1] * bx) / *det;
                                    if u >= 0.0 && v >= 0.0 && u < fw && v < fh { sum += get(u, v); cnt += 1; }
                                }
                            }
                            if cnt > 0 { let g = (sum / cnt as f64).round() as u8; blend(&mut line[x * 4..x * 4 + 4], [g, g, g], cnt as f32 / (*n * *n) as f32); }
                        }
                    }
                }
            }
        }
        // Each row is stored as the change from the pixel to its left (PNG's "Sub" filter), which packs smaller.
        for y in 0..rows {
            let line = &band[y * w * 4..(y + 1) * w * 4];
            row.clear();
            row.push(1u8);
            for (x, px) in line.chunks(4).enumerate() {
                for c in 0..bpp { let left = if x > 0 { prev[(x - 1) * bpp + c] } else { 0 }; prev[x * bpp + c] = px[c]; row.push(px[c].wrapping_sub(left)); }
            }
            z.write_all(&row).map_err(|e| format!("Could not make the picture: {e}"))?;
        }
        r0 += rows;
    }
    let packed = z.finish().map_err(|e| format!("Could not make the picture: {e}"))?;

    let mut f = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = vec![];
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, if transparent { 6 } else { 2 }, 0, 0, 0]);
    chunk(&mut f, b"IHDR", &ihdr);
    // The resolution, so other programs print it at true size: pixels per metre, both ways.
    let ppm = (dpi / 0.0254).round() as u32;
    let mut phys = vec![];
    phys.extend(ppm.to_be_bytes());
    phys.extend(ppm.to_be_bytes());
    phys.push(1);
    chunk(&mut f, b"pHYs", &phys);
    for part in packed.chunks(1 << 20) { chunk(&mut f, b"IDAT", part); }
    if packed.is_empty() { chunk(&mut f, b"IDAT", &[]); }
    chunk(&mut f, b"IEND", &[]);
    Ok(f)
}

fn chunk(f: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    f.extend((data.len() as u32).to_be_bytes());
    f.extend(kind);
    f.extend(data);
    let mut c = flate2::Crc::new();
    c.update(kind);
    c.update(data);
    f.extend(c.sum().to_be_bytes());
}
