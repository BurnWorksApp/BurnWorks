//! The font list in the Text Options toolbar: each font's name is drawn in that font, so you can see what it looks
//! like before choosing it. The names are drawn from the fonts' own letter outlines into small pictures, a few per
//! frame as they scroll into view, and kept.

use crate::text::{outline, TextStyle};
use burnworks_core::checker::Pt;

/// Preview pictures are this many pixels tall.
pub const ROW_PX: usize = 22;
/// And at most this wide.
pub const MAX_W: usize = 170;

/// The name of `font` drawn in that font: (width, height, coverage 0..=255 per pixel, top row first). None when the
/// font draws nothing for its name (a symbol font, or one that cannot be read).
pub fn render(font: &str) -> Option<(usize, usize, Vec<u8>)> {
    let lines = outline(&TextStyle { text: font.chars().take(40).collect(), font: font.into(), height: 10.0, welded: false, ..Default::default() });
    let closed: Vec<&Vec<Pt>> = lines.iter().filter(|l| l.1 && l.0.len() > 2).map(|l| &l.0).collect();
    if closed.is_empty() { return None; }
    let b = closed.iter().flat_map(|l| l.iter()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
    let (tw, th) = (b[2] - b[0], b[3] - b[1]);
    if !(tw > 0.0 && th > 0.0) { return None; }
    // Every font at the same size (10 mm text drawn 1.6 pixels per mm), smaller only if it would not fit.
    let s = 1.6f64.min((ROW_PX as f64 - 2.0) / th).min((MAX_W as f64 - 2.0) / tw);
    let (w, h) = (((tw * s).ceil() as usize + 2).min(MAX_W), ROW_PX);
    let oy = (h as f64 - th * s) / 2.0;
    let edges: Vec<(Pt, Pt)> = closed.iter().flat_map(|l| (0..l.len()).map(move |i| (l[i], l[(i + 1) % l.len()])))
        .map(|(a, c)| (((a.0 - b[0]) * s + 1.0, (b[3] - a.1) * s + oy), ((c.0 - b[0]) * s + 1.0, (b[3] - c.1) * s + oy))).collect();
    // Even-odd fill, 4 lines per pixel row and coverage across each row, for smooth edges.
    let mut cov = vec![0f32; w * h];
    let sub = 4;
    for y in 0..h * sub {
        let fy = (y as f64 + 0.5) / sub as f64;
        let mut xs: Vec<f64> = edges.iter().filter(|(a, c)| (a.1 <= fy) != (c.1 <= fy)).map(|(a, c)| a.0 + (fy - a.1) / (c.1 - a.1) * (c.0 - a.0)).collect();
        xs.sort_by(f64::total_cmp);
        let row = (fy as usize).min(h - 1) * w;
        for pair in xs.chunks_exact(2) {
            let (x0, x1) = (pair[0].clamp(0.0, w as f64), pair[1].clamp(0.0, w as f64));
            let mut x = x0;
            while x < x1 {
                let px = x as usize; if px >= w { break; }
                let next = ((px + 1) as f64).min(x1);
                cov[row + px] += ((next - x) / sub as f64) as f32;
                x = next;
            }
        }
    }
    Some((w, h, cov.iter().map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8).collect()))
}
