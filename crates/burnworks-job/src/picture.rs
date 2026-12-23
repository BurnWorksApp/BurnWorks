//! Pictures: adjusting, the picture modes, and tracing pictures into shapes.
//!
//! Darkness grids use 0 = leave alone and 255 = darkest. A pixel with darkness 0 is never
//! burned by any mode, so white paper and the area around a turned picture always stay clean.
//! Grids here are stored bottom row first, like `Raster`.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither { Threshold, Ordered, Atkinson, Floyd, Stucki, Jarvis, Newsprint, Halftone, Sketch, Grayscale, Sliced, Bayer4, BlueNoise, Sierra, SierraLite, Burkes }

impl Dither {
    pub const ALL: [Dither; 16] = [Dither::Threshold, Dither::Ordered, Dither::Atkinson, Dither::Floyd, Dither::Stucki, Dither::Jarvis, Dither::Newsprint, Dither::Halftone, Dither::Sketch, Dither::Grayscale, Dither::Sliced, Dither::Bayer4, Dither::BlueNoise, Dither::Sierra, Dither::SierraLite, Dither::Burkes];
    pub fn name(self) -> &'static str {
        match self {
            Dither::Threshold => "Threshold", Dither::Ordered => "Ordered", Dither::Atkinson => "Atkinson", Dither::Floyd => "Dither",
            Dither::Stucki => "Stucki", Dither::Jarvis => "Jarvis", Dither::Newsprint => "Newsprint", Dither::Halftone => "Halftone",
            Dither::Sketch => "Sketch", Dither::Grayscale => "Grayscale", Dither::Sliced => "3D slice",
            Dither::Bayer4 => "Ordered 4x4", Dither::BlueNoise => "Blue noise", Dither::Sierra => "Sierra", Dither::SierraLite => "Sierra Lite", Dither::Burkes => "Burkes",
        }
    }
    /// Short name used in project files. Never change these.
    pub fn key(self) -> &'static str {
        match self {
            Dither::Threshold => "threshold", Dither::Ordered => "ordered", Dither::Atkinson => "atkinson", Dither::Floyd => "floyd-steinberg",
            Dither::Stucki => "stucki", Dither::Jarvis => "jarvis", Dither::Newsprint => "newsprint", Dither::Halftone => "halftone",
            Dither::Sketch => "sketch", Dither::Grayscale => "grayscale", Dither::Sliced => "3d-slice",
            Dither::Bayer4 => "bayer-4", Dither::BlueNoise => "blue-noise", Dither::Sierra => "sierra", Dither::SierraLite => "sierra-lite", Dither::Burkes => "burkes",
        }
    }
    pub fn from_key(k: &str) -> Option<Dither> { Dither::ALL.into_iter().find(|d| d.key() == k) }
    pub fn about(self) -> &'static str {
        match self {
            Dither::Threshold => "Black or white only. Pixels darker than the cut-off are burned. Best for logos and line art.",
            Dither::Ordered => "A regular grid pattern of dots. Fast and even; the pattern can show.",
            Dither::Atkinson => "Spreads out shading error, but only part of it. Crisp, with bright highlights. Good on wood.",
            Dither::Floyd => "The classic error-spreading dither. Smooth shading for photos.",
            Dither::Stucki => "Spreads error over a wider area than Dither. Smooth, a little sharper than Jarvis.",
            Dither::Jarvis => "Spreads error over the widest area. Very smooth shading for photos.",
            Dither::Newsprint => "Clustered dots on a 45 degree screen, like a printed newspaper.",
            Dither::Halftone => "Round dots in a grid, sized by darkness. Set dots per inch and the grid angle.",
            Dither::Sketch => "Turns a photo into a pencil-style drawing: edges and outlines are kept, flat areas fade out.",
            Dither::Grayscale => "Changes the power for every pixel, between the layer's lowest and highest power.",
            Dither::Sliced => "For carving depth. Each pass burns only the parts darker than the last, so darker = deeper. Use several passes.",
            Dither::Bayer4 => "A small regular grid of dots (4 by 4). Coarser steps of shade than Ordered, but each dot stands clear: good for slate and tile.",
            Dither::BlueNoise => "Dots spread evenly with no pattern and no worms: a fine, grain-like look that hides the scan lines.",
            Dither::Sierra => "Spreads error over a wide area, like Jarvis but a little quicker and crisper. Smooth photos.",
            Dither::SierraLite => "Spreads error over just three neighbours: fast and crisp, a little grainier.",
            Dither::Burkes => "Spreads error over two rows: between Dither and Stucki in smoothness, with clean highlights.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PicSettings {
    pub dither: Dither,
    /// Swap light and dark (for slate, anodised metal, mirrors and dark surfaces).
    pub negative: bool,
    /// Threshold mode: darkness needed to burn, 1 to 255.
    pub threshold: u8,
    /// Halftone dots per inch.
    pub cells_per_inch: f64,
    /// Halftone grid angle, degrees.
    pub halftone_angle: f64,
    /// Burn one line per picture pixel instead of resampling to the line spacing.
    pub pass_through: bool,
    /// 3D slice: cleaning passes after the slices, over everything the slices burned, to clear soot and char from
    /// the bottom of the carving; and their power, as a share (0 to 100) of the way from the layer's lowest to its
    /// highest power.
    pub clean_passes: u32,
    pub clean_power: f64,
}
impl Default for PicSettings {
    fn default() -> Self { PicSettings { dither: Dither::Stucki, negative: false, threshold: 128, cells_per_inch: 50.0, halftone_angle: 22.5, pass_through: false, clean_passes: 0, clean_power: 30.0 } }
}
impl PicSettings {
    pub fn valid(&self) -> bool { self.clean_passes <= 50 && self.clean_power.is_finite() && (0.0..=100.0).contains(&self.clean_power) && self.threshold > 0 && self.cells_per_inch.is_finite() && (1.0..=1000.0).contains(&self.cells_per_inch) && self.halftone_angle.is_finite() }
}

/// Per-picture adjustments, applied to lightness (0 black, 255 white).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjust {
    /// -100 to 100
    pub brightness: f64,
    /// -100 to 100
    pub contrast: f64,
    /// 0.1 to 10; 1 is no change, higher is lighter mid-tones.
    pub gamma: f64,
    /// Sharpen radius in picture pixels, 0 to 50. 0 turns sharpening off.
    pub sharpen_radius: f64,
    /// Sharpen strength in percent, 0 to 1500.
    pub sharpen_amount: f64,
}
impl Default for Adjust { fn default() -> Self { Adjust { brightness: 0.0, contrast: 0.0, gamma: 1.0, sharpen_radius: 0.0, sharpen_amount: 0.0 } } }
impl Adjust {
    pub fn valid(&self) -> bool {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        ok(self.brightness, -100.0, 100.0) && ok(self.contrast, -100.0, 100.0) && ok(self.gamma, 0.1, 10.0) && ok(self.sharpen_radius, 0.0, 50.0) && ok(self.sharpen_amount, 0.0, 1500.0)
    }
    /// The brightness, contrast and gamma part as a lookup table.
    pub fn table(&self) -> [u8; 256] {
        let c = self.contrast * 2.55;
        let f = (259.0 * (c + 255.0)) / (255.0 * (259.0 - c));
        let mut t = [0u8; 256];
        for (i, o) in t.iter_mut().enumerate() {
            let mut v = i as f64 + self.brightness * 2.55;
            v = f * (v - 128.0) + 128.0;
            v = 255.0 * (v.clamp(0.0, 255.0) / 255.0).powf(1.0 / self.gamma.clamp(0.1, 10.0));
            *o = v.round().clamp(0.0, 255.0) as u8;
        }
        t
    }
    /// Adjusts a lightness grid. `scale` is grid pixels per picture pixel, for the sharpen radius.
    pub fn apply(&self, light: &mut [u8], w: usize, h: usize, scale: f64) {
        if *self == Adjust::default() || light.len() != w * h { return; }
        let r = (self.sharpen_radius * scale).round() as usize;
        if r >= 1 && self.sharpen_amount > 0.0 {
            let v: Vec<f32> = light.iter().map(|&x| x as f32).collect();
            let b = blur(&v, w, h, r.min(200));
            let k = (self.sharpen_amount / 100.0) as f32;
            for i in 0..light.len() { light[i] = (v[i] + k * (v[i] - b[i])).round().clamp(0.0, 255.0) as u8; }
        }
        let t = self.table();
        for x in light.iter_mut() { *x = t[*x as usize]; }
    }
}

/// Three box blurs in a row, which is close to a Gaussian blur.
pub fn blur(v: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 || w == 0 || h == 0 { return v.to_vec(); }
    let mut a = v.to_vec();
    let mut tmp = vec![0f32; v.len()];
    let line = |src: &[f32], dst: &mut [f32], n: usize, at: &dyn Fn(usize) -> usize| {
        // Running sum with the edge pixel repeated.
        let get = |i: isize| src[at(i.clamp(0, n as isize - 1) as usize)];
        let mut s: f32 = (-(r as isize)..=r as isize).map(get).sum();
        let d = (2 * r + 1) as f32;
        for i in 0..n {
            dst[at(i)] = s / d;
            s += get(i as isize + r as isize + 1) - get(i as isize - r as isize);
        }
    };
    for _ in 0..3 {
        for y in 0..h { line(&a, &mut tmp, w, &|i| y * w + i); }
        for x in 0..w { line(&tmp, &mut a, h, &|i| i * w + x); }
    }
    a
}

/// The burn value of each pixel for the chosen mode: 0 = off, 255 = full layer power.
/// `px_w` and `px_h` are the pixel size in mm.
pub fn render(dark: &[u8], w: usize, h: usize, px_w: f64, px_h: f64, s: &PicSettings) -> Vec<u8> {
    if dark.len() != w * h || w == 0 || h == 0 { return vec![0; dark.len()]; }
    let out = match s.dither {
        Dither::Grayscale | Dither::Sliced => dark.to_vec(),
        Dither::Threshold => dark.iter().map(|&v| if v > 0 && v >= s.threshold { 255 } else { 0 }).collect(),
        Dither::Ordered | Dither::Newsprint => {
            let b = if s.dither == Dither::Ordered { bayer8() } else { cluster8() };
            let mut o = vec![0; dark.len()];
            for y in 0..h { for x in 0..w { let v = dark[y * w + x]; if v > 0 && v as f32 > (b[(h - 1 - y) % 8][x % 8] as f32 + 0.5) * 4.0 { o[y * w + x] = 255; } } }
            o
        }
        Dither::Floyd => diffuse(dark, w, h, &[(1, 0, 7.0), (-1, 1, 3.0), (0, 1, 5.0), (1, 1, 1.0)], 16.0),
        Dither::Atkinson => diffuse(dark, w, h, &[(1, 0, 1.0), (2, 0, 1.0), (-1, 1, 1.0), (0, 1, 1.0), (1, 1, 1.0), (0, 2, 1.0)], 8.0),
        Dither::Jarvis => diffuse(dark, w, h, &[(1, 0, 7.0), (2, 0, 5.0), (-2, 1, 3.0), (-1, 1, 5.0), (0, 1, 7.0), (1, 1, 5.0), (2, 1, 3.0), (-2, 2, 1.0), (-1, 2, 3.0), (0, 2, 5.0), (1, 2, 3.0), (2, 2, 1.0)], 48.0),
        Dither::Stucki => diffuse(dark, w, h, &[(1, 0, 8.0), (2, 0, 4.0), (-2, 1, 2.0), (-1, 1, 4.0), (0, 1, 8.0), (1, 1, 4.0), (2, 1, 2.0), (-2, 2, 1.0), (-1, 2, 2.0), (0, 2, 4.0), (1, 2, 2.0), (2, 2, 1.0)], 42.0),
        Dither::Halftone => halftone(dark, w, h, px_w, px_h, s),
        Dither::Bayer4 => {
            let b = bayer4();
            let mut o = vec![0; dark.len()];
            for y in 0..h { for x in 0..w { let v = dark[y * w + x]; if v > 0 && v as f32 > (b[(h - 1 - y) % 4][x % 4] as f32 + 0.5) * 16.0 { o[y * w + x] = 255; } } }
            o
        }
        Dither::BlueNoise => {
            // R2 low-discrepancy thresholds: each pixel's cut-off differs from its neighbours' as much as possible.
            let (a1, a2) = (0.754_877_666_2_f64, 0.569_840_291_f64);
            let mut o = vec![0; dark.len()];
            for y in 0..h { for x in 0..w { let v = dark[y * w + x]; let t = ((x as f64 * a1 + (h - 1 - y) as f64 * a2).fract() * 255.0) as f32; if v > 0 && v as f32 > t + 0.5 { o[y * w + x] = 255; } } }
            o
        }
        Dither::Sierra => diffuse(dark, w, h, &[(1, 0, 5.0), (2, 0, 3.0), (-2, 1, 2.0), (-1, 1, 4.0), (0, 1, 5.0), (1, 1, 4.0), (2, 1, 2.0), (-1, 2, 2.0), (0, 2, 3.0), (1, 2, 2.0)], 32.0),
        Dither::SierraLite => diffuse(dark, w, h, &[(1, 0, 2.0), (-1, 1, 1.0), (0, 1, 1.0)], 4.0),
        Dither::Burkes => diffuse(dark, w, h, &[(1, 0, 8.0), (2, 0, 4.0), (-2, 1, 2.0), (-1, 1, 4.0), (0, 1, 8.0), (1, 1, 4.0), (2, 1, 2.0)], 32.0),
        Dither::Sketch => {
            let light: Vec<f32> = dark.iter().map(|&v| 255.0 - v as f32).collect();
            let inv: Vec<f32> = light.iter().map(|v| 255.0 - v).collect();
            let b = blur(&inv, w, h, 2);
            let sk: Vec<u8> = (0..dark.len()).map(|i| if dark[i] == 0 { 0 } else { 255 - (light[i] * 255.0 / (255.0 - b[i]).max(1.0)).round().clamp(0.0, 255.0) as u8 }).collect();
            diffuse(&sk, w, h, &[(1, 0, 7.0), (-1, 1, 3.0), (0, 1, 5.0), (1, 1, 1.0)], 16.0)
        }
    };
    // The promise of this module, kept no matter what the mode does.
    out.into_iter().zip(dark).map(|(o, &d)| if d == 0 { 0 } else { o }).collect()
}

/// A 3D slice's cleaning pass: everything any slice burned, at `power` percent (0 to 100) of the layer's power range.
pub fn clean(dark: &[u8], power: f64) -> Vec<u8> {
    let v = (power.clamp(0.0, 100.0) * 2.55).round() as u8;
    dark.iter().map(|&d| if d > 0 && v > 0 { v } else { 0 }).collect()
}

/// One pass of a 3D slice: pass `k` of `n` burns what is darker than k/n.
pub fn slice(dark: &[u8], k: u32, n: u32) -> Vec<u8> {
    let cut = 255.0 * k as f64 / n.max(1) as f64;
    dark.iter().map(|&v| if v > 0 && v as f64 > cut { 255 } else { 0 }).collect()
}

/// The 4 by 4 ordered-dither thresholds, 0 to 15.
fn bayer4() -> [[u8; 4]; 4] { [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]] }

fn bayer8() -> [[u8; 8]; 8] {
    let mut m = [[0u8; 8]; 8];
    for (y, row) in m.iter_mut().enumerate() {
        for (x, v) in row.iter_mut().enumerate() {
            let (mut r, mut a, mut b) = (0u8, x, y);
            for _ in 0..3 { r = (r << 2) | ((((a & 1) ^ (b & 1)) | ((b & 1) << 1)) as u8); a >>= 1; b >>= 1; }
            *v = r;
        }
    }
    m
}

/// Dots that grow from centres on a 45 degree grid: each 8 x 8 tile holds two dot centres.
/// Positions are ranked by closeness to a centre, so coverage follows darkness evenly.
fn cluster8() -> [[u8; 8]; 8] {
    let spot = |i: usize| { let (x, y) = ((i % 8) as f64 + 0.5, (i / 8) as f64 + 0.5); (2.0 * PI * (x + y) / 8.0).cos() + (2.0 * PI * (x - y) / 8.0).cos() };
    let mut order: Vec<usize> = (0..64).collect();
    order.sort_by(|a, b| spot(*b).total_cmp(&spot(*a)).then(a.cmp(b)));
    let mut m = [[0u8; 8]; 8];
    for (rank, i) in order.into_iter().enumerate() { m[i / 8][i % 8] = rank as u8; }
    m
}

/// Error spreading, top row first, alternating direction each row.
fn diffuse(dark: &[u8], w: usize, h: usize, k: &[(i32, i32, f32)], div: f32) -> Vec<u8> {
    let mut e: Vec<f32> = dark.iter().map(|&v| v as f32).collect();
    let mut out = vec![0u8; dark.len()];
    for (n, y) in (0..h).rev().enumerate() {
        let back = n % 2 == 1;
        for i in 0..w {
            let x = if back { w - 1 - i } else { i };
            let idx = y * w + x;
            let d = dark[idx];
            if d == 0 { continue; }
            let old = e[idx];
            let on = d == 255 || old >= 127.5;
            if on { out[idx] = 255; }
            let err = old - if on { 255.0 } else { 0.0 };
            for &(dx, dy, wt) in k {
                let xx = x as i32 + if back { -dx } else { dx };
                let yy = y as i32 - dy;
                if xx >= 0 && yy >= 0 && (xx as usize) < w { e[yy as usize * w + xx as usize] += err * wt / div; }
            }
        }
    }
    out
}

fn halftone(dark: &[u8], w: usize, h: usize, px_w: f64, px_h: f64, s: &PicSettings) -> Vec<u8> {
    let c = 25.4 / s.cells_per_inch.clamp(1.0, 1000.0);
    let (sn, cs) = s.halftone_angle.to_radians().sin_cos();
    let uv = |x: usize, y: usize| { let (px, py) = ((x as f64 + 0.5) * px_w, (y as f64 + 0.5) * px_h); (px * cs + py * sn, -px * sn + py * cs) };
    let (mut lo, mut hi) = ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN));
    for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
        let (u, v) = uv(x, y);
        let (i, j) = ((u / c).floor() as i64, (v / c).floor() as i64);
        lo = (lo.0.min(i - 1), lo.1.min(j - 1));
        hi = (hi.0.max(i + 1), hi.1.max(j + 1));
    }
    let (cw, ch) = ((hi.0 - lo.0 + 1) as usize, (hi.1 - lo.1 + 1) as usize);
    if cw.saturating_mul(ch) > 50_000_000 { return vec![0; dark.len()]; }
    let mut sum = vec![(0f64, 0u32); cw * ch];
    for y in 0..h { for x in 0..w { let (u, v) = uv(x, y); let k = ((v / c).floor() as i64 - lo.1) as usize * cw + ((u / c).floor() as i64 - lo.0) as usize; sum[k].0 += dark[y * w + x] as f64; sum[k].1 += 1; } }
    let rad: Vec<f64> = sum.iter().map(|(t, n)| if *n == 0 { 0.0 } else { c * (t / *n as f64 / 255.0 / PI).sqrt() }).collect();
    let mut o = vec![0u8; dark.len()];
    for y in 0..h {
        for x in 0..w {
            if dark[y * w + x] == 0 { continue; }
            let (u, v) = uv(x, y);
            let (i, j) = ((u / c).floor() as i64, (v / c).floor() as i64);
            let hit = (-1..=1).any(|a| (-1..=1).any(|b| {
                let (ci, cj) = (i + a, j + b);
                if ci < lo.0 || cj < lo.1 || ci > hi.0 || cj > hi.1 { return false; }
                let r = rad[(cj - lo.1) as usize * cw + (ci - lo.0) as usize];
                r > 0.0 && (u - (ci as f64 + 0.5) * c).hypot(v - (cj as f64 + 0.5) * c) <= r
            }));
            if hit { o[y * w + x] = 255; }
        }
    }
    o
}

// ---------- tracing ----------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceSettings {
    /// Darkness that counts as "ink", 1 to 255.
    pub threshold: u8,
    /// Smoothing before tracing, in picture pixels (0 to 10).
    pub smooth: f64,
    /// Leave out specks smaller than this many square pixels (outlines) or shorter than this many pixels (centre lines).
    pub ignore: f64,
    /// How far the result may stray from the traced edge, in pixels (0 to 5).
    pub tolerance: f64,
    /// Follow the middle of strokes instead of their outline (for handwriting and single-line engraving).
    pub centre_line: bool,
    /// High pass: 0 off, else the size in pixels of the area each pixel is compared with. Traces what is darker
    /// than its surroundings, so uneven light or a shaded background matters less.
    pub high_pass: f64,
    /// Scale, in percent (25 to 400): the picture is resampled to this size before tracing. Lower is quicker and
    /// rounder; higher follows small or pixelated pictures more smoothly.
    pub scale: f64,
    /// Trace only inside this box, in picture pixels from the top left: [left, top, right, bottom].
    pub area: Option<[usize; 4]>,
    /// Keep only the outer edges (no holes or shapes inside other shapes).
    pub outer_only: bool,
    /// Trace by Color: the colour picked (red, green, blue) and how different a colour may be and still count
    /// (0 to 100). The picture's colour copy is turned into shades by color_light before tracing.
    pub by_color: Option<([u8; 3], f64)>,
}
impl Default for TraceSettings { fn default() -> Self { TraceSettings { threshold: 128, smooth: 1.0, ignore: 2.0, tolerance: 0.2, centre_line: false, high_pass: 0.0, scale: 100.0, area: None, outer_only: false, by_color: None } } }

/// Trace by Color: a shade per pixel from a colour picture (red, green, blue each): black where the colour is the
/// picked one, white where it is far from it, and grey 128 just past `tol` (0 to 100: how far, as a share of the
/// biggest possible difference). Traced at threshold 128, the outline follows the tolerance with a soft edge, so it
/// is smooth rather than stepped.
pub fn color_light(rgb: &[u8], target: [u8; 3], tol: f64) -> Vec<u8> {
    let most = (3.0f64 * 255.0 * 255.0).sqrt();
    let t = tol.clamp(0.0, 100.0);
    rgb.chunks_exact(3).map(|c| {
        let d = ((c[0] as f64 - target[0] as f64).powi(2) + (c[1] as f64 - target[1] as f64).powi(2) + (c[2] as f64 - target[2] as f64).powi(2)).sqrt() / most * 100.0;
        // The edge (grey 128) is 1 % past the tolerance, so a colour exactly at it (or an exact match with
        // tolerance 0) still counts; 4 % either side of the edge goes from black to white.
        (128.0 + (d - t - 1.0) * 32.0).clamp(0.0, 255.0) as u8
    }).collect()
}

/// The darkness field tracing works on (0 paper to 255 ink, one value per pixel), after the high pass, low pass
/// (smoothing) and trace area. Ink is where it is above `trace_level`.
pub fn trace_field(light: &[u8], w: usize, h: usize, s: &TraceSettings) -> Vec<f32> {
    let mut dark: Vec<f32> = light.iter().map(|&v| 255.0 - v as f32).collect();
    if s.high_pass > 0.0 {
        let r = s.high_pass.clamp(1.0, 200.0).round() as usize;
        let around = blur(&dark, w, h, r);
        // Darker than the surroundings reads as ink; the same as them reads as half way.
        for (d, a) in dark.iter_mut().zip(around) { *d = (128.0 + (*d - a) * 2.0).clamp(0.0, 255.0); }
    }
    let r = s.smooth.clamp(0.0, 10.0).round() as usize;
    if r > 0 { dark = blur(&dark, w, h, r); }
    if let Some([x0, y0, x1, y1]) = s.area {
        // Outside the box is paper, so outlines close along its edges.
        for y in 0..h { for x in 0..w { if x < x0 || x >= x1 || y < y0 || y >= y1 { dark[y * w + x] = 0.0; } } }
    }
    dark
}
/// The darkness above which a pixel of `trace_field` is ink.
pub fn trace_level(s: &TraceSettings) -> f32 { s.threshold.max(1) as f32 - 0.5 }

/// Resamples a field to `k` times its size (bilinear). Returns it and its new width and height.
fn resample(f: &[f32], w: usize, h: usize, k: f64) -> (Vec<f32>, usize, usize) {
    let (nw, nh) = (((w as f64 * k).round() as usize).max(2), ((h as f64 * k).round() as usize).max(2));
    let at = |x: usize, y: usize| f[y.min(h - 1) * w + x.min(w - 1)];
    let mut out = Vec::with_capacity(nw * nh);
    for j in 0..nh {
        let sy = ((j as f64 + 0.5) / k - 0.5).max(0.0);
        let (y, ty) = (sy.floor() as usize, (sy - sy.floor()) as f32);
        for i in 0..nw {
            let sx = ((i as f64 + 0.5) / k - 0.5).max(0.0);
            let (x, tx) = (sx.floor() as usize, (sx - sx.floor()) as f32);
            let top = at(x, y) * (1.0 - tx) + at(x + 1, y) * tx;
            let bot = at(x, y + 1) * (1.0 - tx) + at(x + 1, y + 1) * tx;
            out.push(top * (1.0 - ty) + bot * ty);
        }
    }
    (out, nw, nh)
}

/// Traces a lightness picture (0 black, 255 white, top row first).
/// Returns paths in picture units centred on the picture, y up, with whether each is closed:
/// the same coordinates as a picture shape, so the result lies exactly over it.
pub fn trace(light: &[u8], w: usize, h: usize, s: &TraceSettings) -> Vec<(Vec<(f64, f64)>, bool)> {
    if light.len() != w * h || w == 0 || h == 0 || w.saturating_mul(h) > 150_000_000 { return vec![]; }
    let dark = trace_field(light, w, h, s);
    // Scale: kept so the resampled picture stays under 40 million pixels.
    let most = (40_000_000.0 / (w * h) as f64).sqrt();
    let k = (s.scale.clamp(25.0, 400.0) / 100.0).min(most.max(0.01));
    let (dark, gw, gh) = if (k - 1.0).abs() > 1e-9 { resample(&dark, w, h, k) } else { (dark, w, h) };
    let iso = trace_level(s);
    // Grid cell (c, r) back to picture units, centred, y up.
    let place = |c: f64, r: f64| ((c + 0.5) / k - w as f64 / 2.0, h as f64 / 2.0 - (r + 0.5) / k);
    let tol = s.tolerance.clamp(0.0, 5.0);
    if s.centre_line {
        let ink: Vec<bool> = dark.iter().map(|&v| v > iso).collect();
        let sk = thin(ink, gw, gh);
        chains(&sk, gw, gh).into_iter()
            .map(|(p, closed)| (p.iter().map(|&(c, r)| place(c as f64, r as f64)).collect::<Vec<_>>(), closed))
            .filter(|(p, _)| p.windows(2).map(|q| (q[1].0 - q[0].0).hypot(q[1].1 - q[0].1)).sum::<f64>() >= s.ignore)
            .map(|(pts, closed)| (if closed { simplify_closed(&pts, tol) } else { simplify(&pts, tol) }, closed))
            .filter(|(p, _)| p.len() >= 2)
            .collect()
    } else {
        let rings: Vec<Vec<(f64, f64)>> = contours(&dark, gw, gh, iso).into_iter()
            .map(|p| p.iter().map(|&(c, r)| place(c, r)).collect::<Vec<_>>())
            .filter(|p| area(p).abs() >= s.ignore.max(0.0))
            .map(|p| simplify_closed(&p, tol))
            .filter(|p| p.len() >= 3)
            .collect();
        let rings = if s.outer_only { outermost(rings) } else { rings };
        rings.into_iter().map(|p| (p, true)).collect()
    }
}

/// The rings not inside any other ring.
fn outermost(rings: Vec<Vec<(f64, f64)>>) -> Vec<Vec<(f64, f64)>> {
    let bb: Vec<[f64; 4]> = rings.iter().map(|r| r.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])).collect();
    let inside = |r: &[(f64, f64)], q: (f64, f64)| {
        let mut c = false;
        for k in 0..r.len() { let (a, b) = (r[k], r[(k + 1) % r.len()]); if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) { c = !c; } }
        c
    };
    let keep: Vec<bool> = (0..rings.len()).map(|i| {
        let q = rings[i][0];
        !(0..rings.len()).any(|j| j != i && bb[j][0] <= bb[i][0] && bb[j][1] <= bb[i][1] && bb[j][2] >= bb[i][2] && bb[j][3] >= bb[i][3] && inside(&rings[j], q))
    }).collect();
    rings.into_iter().zip(keep).filter(|(_, k)| *k).map(|(r, _)| r).collect()
}

fn area(p: &[(f64, f64)]) -> f64 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0 }

/// Marching squares on pixel centres, padded so every outline closes. Points are (column, row).
fn contours(f: &[f32], w: usize, h: usize, iso: f32) -> Vec<Vec<(f64, f64)>> {
    let (gw, gh) = (w + 2, h + 2);
    let val = |i: usize, j: usize| -> f32 { if i == 0 || j == 0 || i > w || j > h { 0.0 } else { f[(j - 1) * w + (i - 1)] } };
    let inside = |i: usize, j: usize| val(i, j) > iso;
    // Edge ids: horizontal edge (i,j)-(i+1,j) is 2*(j*gw+i), vertical (i,j)-(i,j+1) is 2*(j*gw+i)+1.
    let pt = |e: usize| -> (f64, f64) {
        let (k, vert) = (e / 2, e % 2 == 1);
        let (i, j) = (k % gw, k / gw);
        let (a, b) = (val(i, j), if vert { val(i, j + 1) } else { val(i + 1, j) });
        let t = if (b - a).abs() < 1e-9 { 0.5 } else { ((iso - a) / (b - a)).clamp(0.0, 1.0) as f64 };
        let (x, y) = if vert { (i as f64, j as f64 + t) } else { (i as f64 + t, j as f64) };
        (x - 1.0, y - 1.0)
    };
    let mut next: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for j in 0..gh - 1 {
        for i in 0..gw - 1 {
            // Corners clockwise (rows go down): top-left, top-right, bottom-right, bottom-left.
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let on = c.map(|(a, b)| inside(a, b));
            if on.iter().all(|x| *x) || !on.iter().any(|x| *x) { continue; }
            let edges = [2 * (j * gw + i), 2 * (j * gw + i + 1) + 1, 2 * ((j + 1) * gw + i), 2 * (j * gw + i) + 1];
            // Going clockwise round the cell, each side either leaves the ink (out) or enters it (in).
            let outs: Vec<usize> = (0..4).filter(|&k| on[k] && !on[(k + 1) % 4]).collect();
            let ins: Vec<usize> = (0..4).filter(|&k| !on[k] && on[(k + 1) % 4]).collect();
            if outs.len() == 1 { next.insert(edges[outs[0]], edges[ins[0]]); continue; }
            // Saddle: join the ink corners if the middle is ink.
            let mid = c.iter().map(|&(a, b)| val(a, b)).sum::<f32>() / 4.0 > iso;
            for &o in &outs {
                let k = if mid { (1..4).map(|d| (o + d) % 4).find(|k| ins.contains(k)).unwrap() } else { (1..4).map(|d| (o + 4 - d) % 4).find(|k| ins.contains(k)).unwrap() };
                next.insert(edges[o], edges[k]);
            }
        }
    }
    let mut out = vec![];
    let mut keys: Vec<usize> = next.keys().copied().collect();
    keys.sort_unstable();
    for k in keys {
        if !next.contains_key(&k) { continue; }
        let mut ring = vec![];
        let mut e = k;
        while let Some(n) = next.remove(&e) { ring.push(pt(e)); e = n; if e == k { break; } }
        if ring.len() >= 3 { out.push(ring); }
    }
    out
}

/// Zhang-Suen thinning: shrinks strokes to one pixel wide lines.
fn thin(mut m: Vec<bool>, w: usize, h: usize) -> Vec<bool> {
    let at = |m: &Vec<bool>, x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && m[y as usize * w + x as usize];
    loop {
        let mut changed = false;
        for step in 0..2 {
            let mut del = vec![];
            for y in 0..h as i64 {
                for x in 0..w as i64 {
                    if !at(&m, x, y) { continue; }
                    let p = [at(&m, x, y - 1), at(&m, x + 1, y - 1), at(&m, x + 1, y), at(&m, x + 1, y + 1), at(&m, x, y + 1), at(&m, x - 1, y + 1), at(&m, x - 1, y), at(&m, x - 1, y - 1)];
                    let b = p.iter().filter(|v| **v).count();
                    let a = (0..8).filter(|&i| !p[i] && p[(i + 1) % 8]).count();
                    let ok = if step == 0 { !(p[0] && p[2] && p[4]) && !(p[2] && p[4] && p[6]) } else { !(p[0] && p[2] && p[6]) && !(p[0] && p[4] && p[6]) };
                    if (2..=6).contains(&b) && a == 1 && ok { del.push(y as usize * w + x as usize); }
                }
            }
            changed |= !del.is_empty();
            for i in del { m[i] = false; }
        }
        if !changed { break; }
    }
    // Remove staircase corners: pixels whose neighbours stay joined without them.
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !at(&m, x, y) { continue; }
            let p = [at(&m, x, y - 1), at(&m, x + 1, y - 1), at(&m, x + 1, y), at(&m, x + 1, y + 1), at(&m, x, y + 1), at(&m, x - 1, y + 1), at(&m, x - 1, y), at(&m, x - 1, y - 1)];
            if p.iter().filter(|v| **v).count() < 2 { continue; }
            let mut g: [usize; 8] = std::array::from_fn(|i| i);
            fn root(g: &mut [usize; 8], i: usize) -> usize { let mut i = i; while g[i] != i { i = g[i]; } i }
            for i in 0..8 {
                for j in [(i + 1) % 8, (i + 2) % 8] {
                    let touch = j == (i + 1) % 8 || i % 2 == 0; // ring neighbours, or two side neighbours at a corner
                    if touch && p[i] && p[j] { let (a, b) = (root(&mut g, i), root(&mut g, j)); g[a] = b; }
                }
            }
            let groups: std::collections::HashSet<usize> = (0..8).filter(|&i| p[i]).map(|i| root(&mut g, i)).collect();
            if groups.len() == 1 { m[y as usize * w + x as usize] = false; }
        }
    }
    m
}

/// Follows one-pixel lines into chains of (column, row), and whether each closes on itself.
fn chains(m: &[bool], w: usize, h: usize) -> Vec<(Vec<(i64, i64)>, bool)> {
    let on = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && m[y as usize * w + x as usize];
    let nb = |x: i64, y: i64| -> Vec<(i64, i64)> { let mut v = vec![]; for dy in -1..=1 { for dx in -1..=1 { if (dx, dy) != (0, 0) && on(x + dx, y + dy) { v.push((x + dx, y + dy)); } } } v };
    let id = |p: (i64, i64)| p.1 as usize * w + p.0 as usize;
    let node = |p: (i64, i64)| nb(p.0, p.1).len() != 2;
    let mut used = vec![false; m.len()];
    let mut steps: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    let mut out = vec![];
    let walk = |start: (i64, i64), first: (i64, i64), used: &mut Vec<bool>, steps: &mut std::collections::HashSet<(usize, usize)>| -> Option<Vec<(i64, i64)>> {
        let k = (id(start).min(id(first)), id(start).max(id(first)));
        if !steps.insert(k) || (!node(first) && used[id(first)]) { return None; }
        let mut path = vec![start, first];
        let (mut prev, mut cur) = (start, first);
        while !node(cur) {
            used[id(cur)] = true;
            let Some(n) = nb(cur.0, cur.1).into_iter().find(|&q| q != prev) else { break };
            steps.insert((id(cur).min(id(n)), id(cur).max(id(n))));
            if n == start { path.push(n); return Some(path); }
            if !node(n) && used[id(n)] { break; }
            path.push(n);
            prev = cur; cur = n;
        }
        Some(path)
    };
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !on(x, y) || !node((x, y)) { continue; }
            let n = nb(x, y);
            if n.is_empty() { out.push((vec![(x, y), (x, y)], false)); continue; }
            for q in n { if let Some(p) = walk((x, y), q, &mut used, &mut steps) { out.push((p, false)); } }
        }
    }
    // What is left are closed loops with no ends.
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !on(x, y) || used[id((x, y))] || node((x, y)) { continue; }
            used[id((x, y))] = true;
            let first = nb(x, y)[0];
            if let Some(mut p) = walk((x, y), first, &mut used, &mut steps) {
                let closed = p.last() == Some(&(x, y));
                if closed { p.pop(); }
                out.push((p, closed));
            }
        }
    }
    out
}

/// Douglas-Peucker: drops points while staying within `tol` of the original line.
pub fn simplify(p: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    if p.len() < 3 || tol <= 0.0 { return p.to_vec(); }
    let mut keep = vec![false; p.len()];
    keep[0] = true;
    *keep.last_mut().unwrap() = true;
    let mut stack = vec![(0usize, p.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 { continue; }
        let (pa, pb) = (p[a], p[b]);
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let l = dx.hypot(dy);
        let dist = |q: (f64, f64)| if l < 1e-12 { (q.0 - pa.0).hypot(q.1 - pa.1) } else { ((q.0 - pa.0) * dy - (q.1 - pa.1) * dx).abs() / l };
        let (mut best, mut at) = (0.0, a);
        for (i, q) in p.iter().enumerate().take(b).skip(a + 1) { let d = dist(*q); if d > best { best = d; at = i; } }
        if best > tol { keep[at] = true; stack.push((a, at)); stack.push((at, b)); }
    }
    p.iter().zip(keep).filter(|(_, k)| *k).map(|(q, _)| *q).collect()
}

/// Douglas-Peucker for a closed ring (no repeated end point).
pub fn simplify_closed(p: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    if p.len() < 4 || tol <= 0.0 { return p.to_vec(); }
    let far = (1..p.len()).max_by(|&a, &b| { let d = |i: usize| (p[i].0 - p[0].0).hypot(p[i].1 - p[0].1); d(a).total_cmp(&d(b)) }).unwrap();
    let mut a = simplify(&p[..=far], tol);
    let mut tail: Vec<(f64, f64)> = p[far..].to_vec();
    tail.push(p[0]);
    let b = simplify(&tail, tol);
    a.pop();
    a.extend(&b[..b.len() - 1]);
    a
}
