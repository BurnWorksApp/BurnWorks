//! The BurnCraft logo: a laser-warning triangle (yellow, black border, the laser starburst with its beam), with the
//! word BurnCraft underneath at the larger sizes. Drawn here in code, so there are no image files to lose.

use burncraft_core::checker::Pt;
use burncraft_job::shapeops::{self, Corner};

const YELLOW: [u8; 4] = [255, 200, 0, 255];
const BLACK: [u8; 4] = [20, 20, 20, 255];

/// Fills the even-odd area of `rings` (pixel coordinates, y down) into a coverage grid.
fn fill(cov: &mut [bool], n: usize, rings: &[Vec<Pt>]) {
    for y in 0..n {
        let yy = y as f64 + 0.5;
        let mut xs: Vec<f64> = vec![];
        for r in rings { for k in 0..r.len() { let (a, b) = (r[k], r[(k + 1) % r.len()]); if (a.1 > yy) != (b.1 > yy) { xs.push(a.0 + (yy - a.1) / (b.1 - a.1) * (b.0 - a.0)); } } }
        xs.sort_by(f64::total_cmp);
        for p in xs.chunks_exact(2) { let (x0, x1) = ((p[0] - 0.5).ceil().max(0.0) as usize, ((p[1] - 0.5).floor().min(n as f64 - 1.0)).max(-1.0) as isize); for x in x0 as isize..=x1 { cov[y * n + x as usize] = true; } }
    }
}

/// The logo as RGBA (top row first), `size` pixels square. With `word`, BurnCraft is written under the triangle.
pub fn rgba(size: usize, word: bool) -> Vec<u8> {
    let ss = 4;
    let n = size * ss;
    let s = n as f64;
    let (top, bottom) = if word { (0.03, 0.70) } else { (0.04, 0.94) };
    let tri = vec![(0.5 * s, top * s), (0.97 * s, bottom * s), (0.03 * s, bottom * s)];
    let round = s * 0.05;
    let outer = shapeops::offset(&shapeops::offset(&vec![tri], -round, Corner::Sharp), round, Corner::Round);
    let inner = shapeops::offset(&outer, -s * 0.075, Corner::Round);
    // The laser symbol: a starburst at the centre of the triangle, with the beam coming in from the left.
    let c = (0.5 * s, (top + (bottom - top) * 0.64) * s);
    let h = (bottom - top) * s;
    let mut sym: Vec<Vec<Pt>> = vec![];
    let ring = |r: f64| (0..24).map(|k| { let a = k as f64 / 24.0 * std::f64::consts::TAU; (c.0 + r * a.cos(), c.1 + r * a.sin()) }).collect::<Vec<Pt>>();
    sym.push(ring(h * 0.075));
    for k in 0..16 {
        let a = k as f64 / 16.0 * std::f64::consts::TAU;
        let len = if k % 2 == 0 { h * 0.2 } else { h * 0.13 };
        let (w, r0) = (h * 0.018, h * 0.095);
        let (dx, dy, px, py) = (a.cos(), a.sin(), -a.sin(), a.cos());
        sym.push(vec![(c.0 + dx * r0 + px * w, c.1 + dy * r0 + py * w), (c.0 + dx * (r0 + len) + px * w * 0.4, c.1 + dy * (r0 + len) + py * w * 0.4), (c.0 + dx * (r0 + len) - px * w * 0.4, c.1 + dy * (r0 + len) - py * w * 0.4), (c.0 + dx * r0 - px * w, c.1 + dy * r0 - py * w)]);
    }
    let beam = h * 0.022;
    sym.push(vec![(0.17 * s, c.1 - beam), (c.0 - h * 0.08, c.1 - beam), (c.0 - h * 0.08, c.1 + beam), (0.17 * s, c.1 + beam)]);
    let mut black = vec![false; n * n];
    let mut yellow = vec![false; n * n];
    fill(&mut black, n, &outer);
    fill(&mut yellow, n, &inner);
    let mut mark = vec![false; n * n];
    for p in &sym { fill(&mut mark, n, std::slice::from_ref(p)); }
    // The word, in a heavy font, yellow with a black outline so it shows on light and dark backgrounds.
    let mut text = vec![false; n * n];
    let mut text_edge = vec![false; n * n];
    if word {
        let style = crate::text::TextStyle { text: "BurnCraft".into(), font: "Arial Black".into(), height: 10.0, bold: true, align_x: 1, align_y: 1, ..Default::default() };
        let lines = crate::text::outline(&style);
        let b = lines.iter().flat_map(|l| l.0.iter()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
        if b[0] < b[2] {
            let k = (s * 0.94 / (b[2] - b[0])).min(s * 0.22 / (b[3] - b[1]));
            let (cx, cy) = (s * 0.5, s * 0.86);
            let rings: Vec<Vec<Pt>> = lines.iter().map(|l| l.0.iter().map(|p| (cx + (p.0 - (b[0] + b[2]) / 2.0) * k, cy - (p.1 - (b[1] + b[3]) / 2.0) * k)).collect()).collect();
            fill(&mut text, n, &rings);
            let grown = shapeops::offset(&rings, s * 0.012, Corner::Round);
            fill(&mut text_edge, n, &grown);
        }
    }
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size { for x in 0..size {
        let mut acc = [0u32; 4];
        for j in 0..ss { for i in 0..ss {
            let q = (y * ss + j) * n + x * ss + i;
            let col = if text[q] { YELLOW } else if text_edge[q] { BLACK } else if yellow[q] { if mark[q] { BLACK } else { YELLOW } } else if black[q] { BLACK } else { [0, 0, 0, 0] };
            for k in 0..3 { acc[k] += col[k] as u32 * col[3] as u32; }
            acc[3] += col[3] as u32;
        } }
        let o = (y * size + x) * 4;
        let a = acc[3];
        if a > 0 { for k in 0..3 { out[o + k] = (acc[k] / a) as u8; } }
        out[o + 3] = (a / (ss * ss) as u32) as u8;
    } }
    out
}

/// A Windows .ico file with the usual sizes: the triangle alone up to 48 pixels, with the word from 64.
pub fn ico() -> Vec<u8> {
    let frames: Vec<image::codecs::ico::IcoFrame> = [16usize, 24, 32, 48, 64, 128, 256].iter().filter_map(|&n| image::codecs::ico::IcoFrame::as_png(&rgba(n, n >= 64), n as u32, n as u32, image::ExtendedColorType::Rgba8).ok()).collect();
    let mut v = vec![];
    let _ = image::codecs::ico::IcoEncoder::new(&mut v).encode_images(&frames);
    v
}
