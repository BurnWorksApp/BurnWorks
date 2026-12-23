//! Photo Lab (Picture > Photo Lab): gets a photo ready to burn, step by step.
//!
//! A photo goes through a list of steps, in order: light and tone, colour to grey, detail, filters, threshold,
//! masks and size. Each step has its own few settings. The list is a **workflow**: it can be saved to a file and
//! used again on the next photo, and each material preset is a ready-made workflow.
//!
//! Steps work on lightness, 0 black to 255 white. Colour steps (saturation, temperature, channel mixer...) work on
//! the colour picture while there still is one; the first step that works on grey ends the colour part.
//!
//! Sizes in steps (radius, border, grain) are in pixels of the full picture. A smaller preview passes `scale`
//! (preview pixels per picture pixel) so it looks the same as the full result.

use serde::{Deserialize, Serialize};

/// A picture being worked on: lightness, and the colours while there are still any (red, green, blue per pixel).
#[derive(Clone, Debug, PartialEq)]
pub struct Img { pub w: usize, pub h: usize, pub gray: Vec<u8>, pub rgb: Option<Vec<u8>> }

impl Img {
    pub fn new(w: usize, h: usize, gray: Vec<u8>, rgb: Option<Vec<u8>>) -> Img {
        let rgb = rgb.filter(|c| c.len() == w * h * 3);
        Img { w, h, gray, rgb }
    }
    /// A smaller copy, at most `max` pixels across, for a quick preview. Returns it and its scale.
    pub fn shrink(&self, max: usize) -> (Img, f64) {
        let big = self.w.max(self.h);
        if big <= max || big == 0 { return (self.clone(), 1.0); }
        let s = max as f64 / big as f64;
        let (w, h) = (((self.w as f64 * s).round() as usize).max(1), ((self.h as f64 * s).round() as usize).max(1));
        // Each preview pixel is the average of the picture pixels under it.
        let area = |src: &[u8], ch: usize, c: usize| -> Vec<u8> {
            let mut out = vec![0u8; w * h];
            for y in 0..h {
                let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1).min(self.h));
                for x in 0..w {
                    let (x0, x1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1).min(self.w));
                    let mut s = 0u32;
                    for yy in y0..y1 { for xx in x0..x1 { s += src[(yy * self.w + xx) * ch + c] as u32; } }
                    out[y * w + x] = (s / ((y1 - y0) * (x1 - x0)) as u32) as u8;
                }
            }
            out
        };
        let gray = area(&self.gray, 1, 0);
        let rgb = self.rgb.as_ref().map(|c| { let (r, g, b) = (area(c, 3, 0), area(c, 3, 1), area(c, 3, 2)); (0..w * h).flat_map(|i| [r[i], g[i], b[i]]).collect() });
        (Img { w, h, gray, rgb }, w as f64 / self.w as f64)
    }
    fn gray_from_rgb(&mut self) {
        if let Some(c) = &self.rgb { self.gray = c.chunks_exact(3).map(|p| luma(p[0], p[1], p[2])).collect(); }
    }
}

/// Rec. 709 lightness of a colour.
pub fn luma(r: u8, g: u8, b: u8) -> u8 { (0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64).round().clamp(0.0, 255.0) as u8 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum BlurKind { #[default] Gaussian, Box, Motion, Radial, Surface }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum EdgeKind { #[default] Sobel, Canny, Outline }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum MaskShape { #[default] Circle, Oval, Heart, Star, Rounded }

/// One step of a workflow. Saved in workflow files by these names: never rename them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step")]
pub enum Step {
    // Light and tone
    Brightness { amount: f64 },
    Contrast { amount: f64 },
    Exposure { stops: f64 },
    Gamma { gamma: f64 },
    Levels { black: u8, white: u8, gamma: f64 },
    AutoLevels { clip: f64 },
    Curves { points: Vec<(u8, u8)> },
    HighlightsShadows { highlights: f64, shadows: f64 },
    Clahe { clip: f64, tiles: u32 },
    Dehaze { amount: f64 },
    // Colour to grey
    Grayscale,
    Monochrome { lift: f64, contrast: f64 },
    ChannelMixer { red: f64, green: f64, blue: f64 },
    Saturation { amount: f64 },
    Vibrance { amount: f64 },
    Temperature { warmth: f64, tint: f64 },
    // Detail
    Sharpen { amount: f64 },
    UnsharpMask { radius: f64, amount: f64, threshold: u8 },
    Clarity { amount: f64 },
    Texture { amount: f64 },
    // Filters
    Blur { kind: BlurKind, radius: f64, angle: f64 },
    Edges { kind: EdgeKind },
    Erode { radius: f64 },
    Dilate { radius: f64 },
    Invert,
    Grain { amount: f64 },
    Posterize { levels: u8 },
    // Threshold
    Threshold { level: u8 },
    AdaptiveThreshold { radius: f64, offset: f64 },
    // Stylize
    Vignette { amount: f64 },
    PencilSketch { radius: f64 },
    Bloom { amount: f64, radius: f64 },
    // Shape and size
    Mask { shape: MaskShape, feather: f64 },
    Border { width: f64, shade: u8 },
    Upscale { factor: u8 },
    // AI (the service chosen for the AI chat)
    /// Keeps only the subject the AI traced (ai_vision.rs); outside becomes white. `refine` snaps the traced edge
    /// to the photo's colours; `feather` softens it (pixels).
    AiCutout { refine: bool, feather: f64 },
}

impl Step {
    /// The name shown in the step list.
    pub fn name(&self) -> &'static str {
        use Step::*;
        match self {
            Brightness { .. } => "Brightness", Contrast { .. } => "Contrast", Exposure { .. } => "Exposure", Gamma { .. } => "Gamma",
            Levels { .. } => "Levels", AutoLevels { .. } => "Auto levels", Curves { .. } => "Curves", HighlightsShadows { .. } => "Highlights and shadows",
            Clahe { .. } => "Local contrast (CLAHE)", Dehaze { .. } => "Dehaze", Grayscale => "Grayscale", Monochrome { .. } => "Film black and white",
            ChannelMixer { .. } => "Channel mixer", Saturation { .. } => "Saturation", Vibrance { .. } => "Vibrance", Temperature { .. } => "Temperature and tint",
            Sharpen { .. } => "Sharpen", UnsharpMask { .. } => "Unsharp mask", Clarity { .. } => "Clarity", Texture { .. } => "Texture",
            Blur { .. } => "Blur", Edges { .. } => "Edges", Erode { .. } => "Erode (thicker dark)", Dilate { .. } => "Dilate (thicker light)", Invert => "Invert",
            Grain { .. } => "Film grain", Posterize { .. } => "Posterize", Threshold { .. } => "Threshold", AdaptiveThreshold { .. } => "Adaptive threshold",
            Vignette { .. } => "Vignette", PencilSketch { .. } => "Pencil sketch", Bloom { .. } => "Bloom", Mask { .. } => "Shape mask",
            Border { .. } => "Border", Upscale { .. } => "Upscale", AiCutout { .. } => "Remove background (AI)",
        }
    }
    /// The groups of the Add Step menu, with a new step of each kind at its usual settings.
    pub fn menu() -> Vec<(&'static str, Vec<Step>)> {
        use Step::*;
        vec![
            ("Light and tone", vec![Brightness { amount: 0.0 }, Contrast { amount: 0.0 }, Exposure { stops: 0.0 }, Gamma { gamma: 1.0 }, Levels { black: 0, white: 255, gamma: 1.0 }, AutoLevels { clip: 0.5 }, Curves { points: vec![(0, 0), (64, 56), (192, 200), (255, 255)] }, HighlightsShadows { highlights: 0.0, shadows: 0.0 }, Clahe { clip: 2.0, tiles: 8 }, Dehaze { amount: 40.0 }]),
            ("Colour to grey", vec![Grayscale, Monochrome { lift: 15.0, contrast: 20.0 }, ChannelMixer { red: 30.0, green: 59.0, blue: 11.0 }, Saturation { amount: 0.0 }, Vibrance { amount: 0.0 }, Temperature { warmth: 0.0, tint: 0.0 }]),
            ("Detail", vec![Sharpen { amount: 50.0 }, UnsharpMask { radius: 2.0, amount: 100.0, threshold: 2 }, Clarity { amount: 30.0 }, Texture { amount: 30.0 }]),
            ("Filters", vec![Blur { kind: BlurKind::Gaussian, radius: 2.0, angle: 0.0 }, Edges { kind: EdgeKind::Sobel }, Erode { radius: 1.0 }, Dilate { radius: 1.0 }, Invert, Grain { amount: 10.0 }, Posterize { levels: 6 }]),
            ("Threshold", vec![Threshold { level: 128 }, AdaptiveThreshold { radius: 15.0, offset: 5.0 }]),
            ("Stylize", vec![Vignette { amount: 40.0 }, PencilSketch { radius: 8.0 }, Bloom { amount: 40.0, radius: 10.0 }]),
            ("Shape and size", vec![Mask { shape: MaskShape::Circle, feather: 0.0 }, Border { width: 20.0, shade: 0 }, Upscale { factor: 2 }]),
            ("AI", vec![AiCutout { refine: true, feather: 2.0 }]),
        ]
    }
}

/// A workflow: steps that are each on or off, applied in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workflow {
    /// Always "burnworks-photo-workflow", to know the file.
    pub kind: String,
    pub name: String,
    pub steps: Vec<(bool, Step)>,
}
impl Default for Workflow { fn default() -> Self { Workflow { kind: WORKFLOW_KIND.into(), name: "My workflow".into(), steps: vec![] } } }
pub const WORKFLOW_KIND: &str = "burnworks-photo-workflow";

impl Workflow {
    pub fn to_json(&self) -> String { serde_json::to_string_pretty(self).unwrap_or_default() }
    pub fn from_json(s: &str) -> Result<Workflow, String> {
        let w: Workflow = serde_json::from_str(s).map_err(|e| format!("This is not a BurnWorks photo workflow ({e})."))?;
        if w.kind != WORKFLOW_KIND { return Err("This is not a BurnWorks photo workflow.".into()); }
        Ok(w)
    }
    /// The picture after every step that is on.
    pub fn run(&self, img: &Img, scale: f64) -> Img { self.run_with(img, scale, None) }
    /// The same, with the subject outlines the AI traced for this picture (for Remove background (AI)).
    pub fn run_with(&self, img: &Img, scale: f64, cut: Option<&[Vec<(f64, f64)>]>) -> Img {
        let mut m = img.clone();
        for (on, s) in &self.steps { if *on { apply_with(&mut m, s, scale, cut); } }
        m
    }
    /// Whether a step that is on needs the AI's outline of the subject.
    pub fn needs_cutout(&self) -> bool { self.steps.iter().any(|(on, s)| *on && matches!(s, Step::AiCutout { .. })) }
}

/// Applies one step to `m`. `scale`: preview pixels per picture pixel (1 for the full picture).
pub fn apply(m: &mut Img, s: &Step, scale: f64) { apply_with(m, s, scale, None) }
/// The same, with the AI's subject outlines (0 to 1 across and down), when there are any.
pub fn apply_with(m: &mut Img, s: &Step, scale: f64, cut: Option<&[Vec<(f64, f64)>]>) {
    use Step::*;
    let (w, h) = (m.w, m.h);
    if w == 0 || h == 0 || m.gray.len() != w * h { return; }
    let px = |r: f64| (r * scale).max(0.0);
    // Colour steps change the colours (when there are any) and then the lightness from them.
    let colour = |m: &mut Img, f: &dyn Fn(f64, f64, f64) -> (f64, f64, f64)| {
        if let Some(c) = &mut m.rgb {
            for p in c.chunks_exact_mut(3) {
                let (r, g, b) = f(p[0] as f64, p[1] as f64, p[2] as f64);
                p[0] = r.round().clamp(0.0, 255.0) as u8; p[1] = g.round().clamp(0.0, 255.0) as u8; p[2] = b.round().clamp(0.0, 255.0) as u8;
            }
            m.gray_from_rgb();
        }
    };
    match s {
        Brightness { amount } => { let a = amount * 2.55; map(m, |v| v + a) }
        Contrast { amount } => { let c = amount.clamp(-100.0, 100.0) * 2.55; let f = 259.0 * (c + 255.0) / (255.0 * (259.0 - c)); map(m, |v| f * (v - 128.0) + 128.0) }
        Exposure { stops } => { let k = 2f64.powf(*stops); map(m, |v| v * k) }
        Gamma { gamma } => { let g = gamma.clamp(0.05, 10.0); map(m, |v| 255.0 * (v / 255.0).powf(1.0 / g)) }
        Levels { black, white, gamma } => levels(m, *black as f64, *white as f64, *gamma),
        AutoLevels { clip } => { let (lo, hi) = percentiles(&m.gray, *clip); levels(m, lo, hi, 1.0) }
        Curves { points } => { let t = curve_table(points); m.gray.iter_mut().for_each(|v| *v = t[*v as usize]); m.rgb = None }
        HighlightsShadows { highlights, shadows } => {
            // A soft lightness map decides how much of each pixel is shadow or highlight.
            let soft = blurf(&to_f(&m.gray), w, h, px(15.0).round().max(1.0) as usize);
            let (hs, ss) = (highlights / 100.0, shadows / 100.0);
            for (v, l) in m.gray.iter_mut().zip(soft) {
                let t = l / 255.0;
                let x = *v as f64;
                let lifted = x + ss * (1.0 - t).powi(2) * (255.0 - x) * 0.8 + hs * t.powi(2) * x * 0.8;
                *v = lifted.round().clamp(0.0, 255.0) as u8;
            }
            m.rgb = None;
        }
        Clahe { clip, tiles } => { clahe(&mut m.gray, w, h, (*tiles).clamp(2, 32) as usize, clip.clamp(1.0, 40.0)); m.rgb = None }
        Dehaze { amount } => {
            // Haze lifts the darkest shades in each area: take away part of the local darkest.
            let r = px(12.0).round().max(1.0) as usize;
            let dark = blurf(&min_filter(&to_f(&m.gray), w, h, r), w, h, r);
            let k = (amount / 100.0).clamp(0.0, 0.95);
            for (v, d) in m.gray.iter_mut().zip(dark) { let t = k * d; *v = ((*v as f64 - t) / (1.0 - t / 255.0).max(0.05)).round().clamp(0.0, 255.0) as u8; }
            m.rgb = None;
        }
        Grayscale => { m.gray_from_rgb(); m.rgb = None }
        Monochrome { lift, contrast } => {
            m.gray_from_rgb(); m.rgb = None;
            // Film look: a gentle S curve, midtones lifted, highlights rolled off so they keep detail.
            let (l, c) = (lift / 100.0, contrast / 100.0);
            map(m, |v| { let t = v / 255.0; let s = t + c * (t - 0.5) * (1.0 - (2.0 * t - 1.0).abs()) * 1.5; let up = s + l * 4.0 * s * (1.0 - s) * 0.25; 255.0 * (1.0 - (1.0 - up.clamp(0.0, 1.0)).powf(1.1)) })
        }
        ChannelMixer { red, green, blue } => {
            if let Some(c) = &m.rgb { let sum = (red + green + blue).abs().max(1.0); m.gray = c.chunks_exact(3).map(|p| ((p[0] as f64 * red + p[1] as f64 * green + p[2] as f64 * blue) / sum).round().clamp(0.0, 255.0) as u8).collect(); }
            m.rgb = None;
        }
        Saturation { amount } => { let k = 1.0 + amount / 100.0; colour(m, &|r, g, b| { let l = 0.2126 * r + 0.7152 * g + 0.0722 * b; (l + (r - l) * k, l + (g - l) * k, l + (b - l) * k) }) }
        Vibrance { amount } => {
            // Like saturation, but more for dull colours than for strong ones.
            let a = amount / 100.0;
            colour(m, &|r, g, b| { let mx = r.max(g).max(b); let mn = r.min(g).min(b); let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 }; let k = 1.0 + a * (1.0 - sat); let l = 0.2126 * r + 0.7152 * g + 0.0722 * b; (l + (r - l) * k, l + (g - l) * k, l + (b - l) * k) })
        }
        Temperature { warmth, tint } => { let (t, n) = (warmth * 0.6, tint * 0.6); colour(m, &|r, g, b| (r + t, g - n, b - t)) }
        Sharpen { amount } => unsharp(m, px(1.0).max(0.5), *amount, 0),
        UnsharpMask { radius, amount, threshold } => unsharp(m, px(*radius).max(0.5), *amount, *threshold),
        Clarity { amount } => {
            // Big-radius contrast, strongest in the midtones.
            let r = px((w.max(h) as f64 / scale * 0.02).clamp(8.0, 80.0)).max(2.0) as usize;
            let v = to_f(&m.gray); let b = blurf(&v, w, h, r); let k = amount / 100.0;
            for i in 0..v.len() { let t = v[i] / 255.0; let wgt = 1.0 - (2.0 * t - 1.0).powi(2); m.gray[i] = (v[i] + k * wgt * (v[i] - b[i])).round().clamp(0.0, 255.0) as u8; }
            m.rgb = None;
        }
        Texture { amount } => unsharp(m, px(3.0).max(1.0), *amount, 0),
        Blur { kind, radius, angle } => {
            let r = px(*radius);
            let v = to_f(&m.gray);
            let out = match kind {
                BlurKind::Gaussian => blurf(&v, w, h, gauss_box(r)),
                BlurKind::Box => box1(&v, w, h, r.round() as usize),
                BlurKind::Motion => motion(&v, w, h, r, *angle),
                BlurKind::Radial => radial(&v, w, h, r),
                BlurKind::Surface => surface(&v, w, h, r),
            };
            m.gray = from_f(&out); m.rgb = None;
        }
        Edges { kind } => { m.gray = edges(&m.gray, w, h, *kind); m.rgb = None }
        Erode { radius } => { m.gray = from_f(&min_filter(&to_f(&m.gray), w, h, px(*radius).round().max(1.0) as usize)); m.rgb = None }
        Dilate { radius } => { m.gray = from_f(&max_filter(&to_f(&m.gray), w, h, px(*radius).round().max(1.0) as usize)); m.rgb = None }
        Invert => { m.gray.iter_mut().for_each(|v| *v = 255 - *v); if let Some(c) = &mut m.rgb { c.iter_mut().for_each(|v| *v = 255 - *v) } }
        Grain { amount } => {
            // The same grain every time (a fixed seed), so the preview and the result match.
            let a = amount * 1.28;
            let mut seed: u64 = 0x2545F4914F6CDD1D;
            for v in m.gray.iter_mut() { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; let n = ((seed >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0; *v = (*v as f64 + n * a).round().clamp(0.0, 255.0) as u8; }
            m.rgb = None;
        }
        Posterize { levels } => { let n = (*levels).clamp(2, 64) as f64 - 1.0; map(m, |v| (v / 255.0 * n).round() / n * 255.0) }
        Threshold { level } => { let l = *level; m.gray.iter_mut().for_each(|v| *v = if *v >= l { 255 } else { 0 }); m.rgb = None }
        AdaptiveThreshold { radius, offset } => {
            // Each pixel against the average of its own area, for photos lit unevenly.
            let mean = box1(&to_f(&m.gray), w, h, px(*radius).round().max(1.0) as usize);
            for (v, a) in m.gray.iter_mut().zip(mean) { *v = if *v as f64 >= a - offset { 255 } else { 0 }; }
            m.rgb = None;
        }
        Vignette { amount } => {
            let k = amount / 100.0;
            let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
            let rr = (cx * cx + cy * cy).sqrt();
            for y in 0..h { for x in 0..w { let d = ((x as f64 + 0.5 - cx).hypot(y as f64 + 0.5 - cy) / rr).powi(2); let i = y * w + x; let v = m.gray[i] as f64; m.gray[i] = (v * (1.0 - k * d)).round().clamp(0.0, 255.0) as u8; } }
            m.rgb = None;
        }
        PencilSketch { radius } => {
            // Colour dodge of the picture with its own blurred negative: dark only where edges are.
            m.gray_from_rgb(); m.rgb = None;
            let v = to_f(&m.gray);
            let neg: Vec<f64> = v.iter().map(|x| 255.0 - x).collect();
            let b = blurf(&neg, w, h, gauss_box(px(*radius).max(1.0)));
            for i in 0..v.len() { let d = 255.0 - b[i]; m.gray[i] = if d <= 0.0 { 255 } else { (v[i] * 255.0 / d).round().clamp(0.0, 255.0) as u8 }; }
        }
        Bloom { amount, radius } => {
            // Light areas glow: a blurred copy of the brightest parts, added back.
            let v = to_f(&m.gray);
            let bright: Vec<f64> = v.iter().map(|x| (x - 170.0).max(0.0) * 3.0).collect();
            let g = blurf(&bright, w, h, gauss_box(px(*radius).max(1.0)));
            let k = amount / 100.0;
            for i in 0..v.len() { m.gray[i] = (v[i] + k * g[i]).round().clamp(0.0, 255.0) as u8; }
            m.rgb = None;
        }
        Mask { shape, feather } => {
            // Outside the shape becomes white, which is not burned.
            let f = px(*feather);
            let (cx, cy, rx, ry) = (w as f64 / 2.0, h as f64 / 2.0, w as f64 / 2.0, h as f64 / 2.0);
            for y in 0..h { for x in 0..w {
                let (u, v) = ((x as f64 + 0.5 - cx) / rx, (cy - y as f64 - 0.5) / ry);
                // How far outside the shape, in pixels (0 or less is inside).
                let out = mask_outside(*shape, u, v) * rx.min(ry);
                let keep = if f > 0.0 { (1.0 - out / f).clamp(0.0, 1.0) } else if out <= 0.0 { 1.0 } else { 0.0 };
                if keep < 1.0 {
                    let i = y * w + x;
                    m.gray[i] = (m.gray[i] as f64 * keep + 255.0 * (1.0 - keep)).round() as u8;
                    if let Some(c) = &mut m.rgb { for k in 0..3 { c[i * 3 + k] = (c[i * 3 + k] as f64 * keep + 255.0 * (1.0 - keep)).round() as u8; } }
                }
            } }
        }
        Border { width, shade } => {
            let b = px(*width).round() as usize;
            for y in 0..h { for x in 0..w { if x < b || y < b || x + b >= w || y + b >= h { m.gray[y * w + x] = *shade; if let Some(c) = &mut m.rgb { for k in 0..3 { c[(y * w + x) * 3 + k] = *shade; } } } } }
        }
        AiCutout { refine, feather } => {
            // Without the AI's outline yet, nothing changes (Photo Lab asks for it first).
            let Some(polys) = cut.filter(|p| !p.is_empty()) else { return };
            let keep = crate::ai_vision::cutout_mask(m, polys, *refine, px(*feather));
            for (i, &k) in keep.iter().enumerate() {
                let k = k.clamp(0.0, 1.0);
                m.gray[i] = (m.gray[i] as f32 * k + 255.0 * (1.0 - k)).round() as u8;
                if let Some(c) = &mut m.rgb { for j in 0..3 { c[i * 3 + j] = (c[i * 3 + j] as f32 * k + 255.0 * (1.0 - k)).round() as u8; } }
            }
        }
        Upscale { factor } => {
            let f = (*factor).clamp(2, 4) as usize;
            // The preview stays its own size: only the full picture is made bigger.
            if scale < 1.0 { return; }
            let (nw, nh) = (w * f, h * f);
            if nw * nh > 200_000_000 { return; }
            m.gray = upscale(&m.gray, 1, w, h, f);
            m.rgb = m.rgb.as_ref().map(|c| upscale(c, 3, w, h, f));
            m.w = nw; m.h = nh;
        }
    }
}

/// Changes every pixel's lightness by `f`, and drops the colours.
fn map(m: &mut Img, f: impl Fn(f64) -> f64) {
    let mut t = [0u8; 256];
    for (i, o) in t.iter_mut().enumerate() { *o = f(i as f64).round().clamp(0.0, 255.0) as u8; }
    m.gray.iter_mut().for_each(|v| *v = t[*v as usize]);
    m.rgb = None;
}

fn levels(m: &mut Img, black: f64, white: f64, gamma: f64) {
    let (lo, hi) = (black.min(white - 1.0), white.max(black + 1.0));
    let g = gamma.clamp(0.1, 10.0);
    map(m, |v| 255.0 * ((v - lo) / (hi - lo)).clamp(0.0, 1.0).powf(1.0 / g));
}

/// The shades below which `clip` percent of pixels lie, and above which `clip` percent lie.
fn percentiles(g: &[u8], clip: f64) -> (f64, f64) {
    let mut hist = [0usize; 256];
    for &v in g { hist[v as usize] += 1; }
    let n = (g.len() as f64 * clip.clamp(0.0, 25.0) / 100.0) as usize;
    let (mut lo, mut acc) = (0, 0);
    for (i, &c) in hist.iter().enumerate() { acc += c; if acc > n { lo = i; break; } }
    let (mut hi, mut acc) = (255, 0);
    for (i, &c) in hist.iter().enumerate().rev() { acc += c; if acc > n { hi = i; break; } }
    if hi <= lo { (0.0, 255.0) } else { (lo as f64, hi as f64) }
}

/// A smooth curve through the points (in, out), as a lookup table.
pub fn curve_table(points: &[(u8, u8)]) -> [u8; 256] {
    let mut p: Vec<(f64, f64)> = points.iter().map(|&(a, b)| (a as f64, b as f64)).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| a.0 == b.0);
    if p.is_empty() { p = vec![(0.0, 0.0), (255.0, 255.0)]; }
    if p[0].0 > 0.0 { p.insert(0, (0.0, p[0].1)); }
    if p[p.len() - 1].0 < 255.0 { let l = p[p.len() - 1].1; p.push((255.0, l)); }
    // Monotone cubic (Fritsch-Carlson): smooth, and never overshoots between points.
    let n = p.len();
    let d: Vec<f64> = (0..n - 1).map(|i| (p[i + 1].1 - p[i].1) / (p[i + 1].0 - p[i].0)).collect();
    let mut m: Vec<f64> = (0..n).map(|i| if i == 0 { d[0] } else if i == n - 1 { d[n - 2] } else if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 }).collect();
    for i in 0..n - 1 { if d[i] == 0.0 { m[i] = 0.0; m[i + 1] = 0.0; } else { let (a, b) = (m[i] / d[i], m[i + 1] / d[i]); let s = a * a + b * b; if s > 9.0 { let t = 3.0 / s.sqrt(); m[i] = t * a * d[i]; m[i + 1] = t * b * d[i]; } } }
    let mut t = [0u8; 256];
    for (x, o) in t.iter_mut().enumerate() {
        let xf = x as f64;
        let k = (0..n - 1).find(|&i| xf <= p[i + 1].0).unwrap_or(n - 2);
        let hh = p[k + 1].0 - p[k].0;
        let s = (xf - p[k].0) / hh;
        let (h00, h10, h01, h11) = (2.0 * s.powi(3) - 3.0 * s * s + 1.0, s.powi(3) - 2.0 * s * s + s, -2.0 * s.powi(3) + 3.0 * s * s, s.powi(3) - s * s);
        *o = (h00 * p[k].1 + h10 * hh * m[k] + h01 * p[k + 1].1 + h11 * hh * m[k + 1]).round().clamp(0.0, 255.0) as u8;
    }
    t
}

/// Contrast-limited adaptive histogram equalisation: each of `tiles` x `tiles` areas gets its own levels, limited
/// by `clip` so flat areas do not turn into noise, blended smoothly between areas.
fn clahe(g: &mut [u8], w: usize, h: usize, tiles: usize, clip: f64) {
    let (tx, ty) = (tiles.min(w.max(1)), tiles.min(h.max(1)));
    let mut maps = vec![[0u8; 256]; tx * ty];
    for j in 0..ty { for i in 0..tx {
        let (x0, x1, y0, y1) = (i * w / tx, (i + 1) * w / tx, j * h / ty, (j + 1) * h / ty);
        let mut hist = [0f64; 256];
        for y in y0..y1 { for x in x0..x1 { hist[g[y * w + x] as usize] += 1.0; } }
        let n = ((x1 - x0) * (y1 - y0)).max(1) as f64;
        let limit = (clip * n / 256.0).max(1.0);
        let mut extra = 0.0;
        for c in hist.iter_mut() { if *c > limit { extra += *c - limit; *c = limit; } }
        let add = extra / 256.0;
        let mut acc = 0.0;
        for (k, c) in hist.iter().enumerate() { acc += c + add; maps[j * tx + i][k] = (acc / n * 255.0).round().clamp(0.0, 255.0) as u8; }
    } }
    // Each pixel blends the four nearest areas' levels.
    let cw = w as f64 / tx as f64; let ch = h as f64 / ty as f64;
    for y in 0..h { for x in 0..w {
        let fx = ((x as f64 + 0.5) / cw - 0.5).clamp(0.0, (tx - 1) as f64);
        let fy = ((y as f64 + 0.5) / ch - 0.5).clamp(0.0, (ty - 1) as f64);
        let (i0, j0) = (fx.floor() as usize, fy.floor() as usize);
        let (i1, j1) = ((i0 + 1).min(tx - 1), (j0 + 1).min(ty - 1));
        let (ax, ay) = (fx - i0 as f64, fy - j0 as f64);
        let v = g[y * w + x] as usize;
        let at = |i: usize, j: usize| maps[j * tx + i][v] as f64;
        let top = at(i0, j0) * (1.0 - ax) + at(i1, j0) * ax;
        let bot = at(i0, j1) * (1.0 - ax) + at(i1, j1) * ax;
        g[y * w + x] = (top * (1.0 - ay) + bot * ay).round().clamp(0.0, 255.0) as u8;
    } }
}

fn unsharp(m: &mut Img, r: f64, amount: f64, threshold: u8) {
    let (w, h) = (m.w, m.h);
    let v = to_f(&m.gray);
    let b = blurf(&v, w, h, gauss_box(r));
    let k = amount / 100.0;
    for i in 0..v.len() { let d = v[i] - b[i]; if d.abs() >= threshold as f64 { m.gray[i] = (v[i] + k * d).round().clamp(0.0, 255.0) as u8; } }
    m.rgb = None;
}

fn to_f(g: &[u8]) -> Vec<f64> { g.iter().map(|&v| v as f64).collect() }
fn from_f(v: &[f64]) -> Vec<u8> { v.iter().map(|x| x.round().clamp(0.0, 255.0) as u8).collect() }

/// The box radius that, done three times, comes close to a Gaussian blur of radius `r`.
fn gauss_box(r: f64) -> usize { (r * 0.6).round().max(if r > 0.0 { 1.0 } else { 0.0 }) as usize }

/// Three box blurs in a row: close to a Gaussian blur.
fn blurf(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> {
    let f: Vec<f32> = v.iter().map(|&x| x as f32).collect();
    burnworks_job::picture::blur(&f, w, h, r.min(400)).into_iter().map(|x| x as f64).collect()
}

/// One box blur of radius `r`.
fn box1(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> {
    if r == 0 { return v.to_vec(); }
    let pass = |src: &[f64], n: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| -> Vec<f64> {
        let mut out = vec![0.0; src.len()];
        for l in 0..lines {
            let get = |i: isize| src[at(l, i.clamp(0, n as isize - 1) as usize)];
            let mut s: f64 = (-(r as isize)..=r as isize).map(get).sum();
            for i in 0..n { out[at(l, i)] = s / (2 * r + 1) as f64; s += get(i as isize + r as isize + 1) - get(i as isize - r as isize); }
        }
        out
    };
    let a = pass(v, w, h, &|y, x| y * w + x);
    pass(&a, h, w, &|x, y| y * w + x)
}

/// The darkest (or with `max` the lightest) value within `r` of each pixel, across then down.
fn extreme_filter(v: &[f64], w: usize, h: usize, r: usize, max: bool) -> Vec<f64> {
    let pick = |a: f64, b: f64| if max { a.max(b) } else { a.min(b) };
    let mut a = v.to_vec();
    let mut b = vec![0.0; v.len()];
    for y in 0..h { for x in 0..w { let mut e = a[y * w + x]; for k in x.saturating_sub(r)..=(x + r).min(w - 1) { e = pick(e, a[y * w + k]); } b[y * w + x] = e; } }
    for y in 0..h { for x in 0..w { let mut e = b[y * w + x]; for k in y.saturating_sub(r)..=(y + r).min(h - 1) { e = pick(e, b[k * w + x]); } a[y * w + x] = e; } }
    a
}
fn min_filter(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> { extreme_filter(v, w, h, r.min(100), false) }
fn max_filter(v: &[f64], w: usize, h: usize, r: usize) -> Vec<f64> { extreme_filter(v, w, h, r.min(100), true) }

fn sample(v: &[f64], w: usize, h: usize, x: f64, y: f64) -> f64 {
    let (x, y) = (x.clamp(0.0, (w - 1) as f64), y.clamp(0.0, (h - 1) as f64));
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (ax, ay) = (x - x0 as f64, y - y0 as f64);
    let top = v[y0 * w + x0] * (1.0 - ax) + v[y0 * w + x1] * ax;
    let bot = v[y1 * w + x0] * (1.0 - ax) + v[y1 * w + x1] * ax;
    top * (1.0 - ay) + bot * ay
}

/// Blur along one direction (`angle` degrees), `len` pixels long, as if the camera moved.
fn motion(v: &[f64], w: usize, h: usize, len: f64, angle: f64) -> Vec<f64> {
    let n = (len.round() as isize).clamp(0, 200);
    if n == 0 { return v.to_vec(); }
    let (dx, dy) = (angle.to_radians().cos(), -angle.to_radians().sin());
    let mut out = vec![0.0; v.len()];
    for y in 0..h { for x in 0..w {
        let mut s = 0.0;
        for k in -n..=n { s += sample(v, w, h, x as f64 + dx * k as f64 * 0.5, y as f64 + dy * k as f64 * 0.5); }
        out[y * w + x] = s / (2 * n + 1) as f64;
    } }
    out
}

/// Blur round the middle, as if the picture spun; `amount` is the blur at the corners, in pixels.
fn radial(v: &[f64], w: usize, h: usize, amount: f64) -> Vec<f64> {
    if amount <= 0.0 { return v.to_vec(); }
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let far = cx.hypot(cy).max(1.0);
    let mut out = vec![0.0; v.len()];
    for y in 0..h { for x in 0..w {
        let (rx, ry) = (x as f64 - cx, y as f64 - cy);
        let r = rx.hypot(ry);
        let sweep = (amount * r / far) / r.max(1.0);
        let steps = ((amount * r / far).ceil() as usize).clamp(1, 40);
        let a0 = ry.atan2(rx);
        let mut s = 0.0;
        for k in 0..=steps { let a = a0 + sweep * (k as f64 / steps as f64 - 0.5); s += sample(v, w, h, cx + r * a.cos(), cy + r * a.sin()); }
        out[y * w + x] = s / (steps + 1) as f64;
    } }
    out
}

/// Blur that keeps edges: neighbours count less the more their shade differs (a bilateral filter).
fn surface(v: &[f64], w: usize, h: usize, r: f64) -> Vec<f64> {
    let rr = (r.round() as isize).clamp(1, 12);
    let sig_s = (rr as f64 / 2.0).max(0.5);
    let sig_r = 25.0;
    // Wide blurs look at every second neighbour: four times quicker, and it looks the same.
    let step = if rr > 4 { 2 } else { 1 };
    let mut out = vec![0.0; v.len()];
    for y in 0..h as isize { for x in 0..w as isize {
        let c = v[y as usize * w + x as usize];
        let (mut s, mut ws) = (0.0, 0.0);
        for j in (-rr..=rr).step_by(step) { for i in (-rr..=rr).step_by(step) {
            let (xx, yy) = ((x + i).clamp(0, w as isize - 1) as usize, (y + j).clamp(0, h as isize - 1) as usize);
            let q = v[yy * w + xx];
            let wt = (-((i * i + j * j) as f64) / (2.0 * sig_s * sig_s) - (q - c).powi(2) / (2.0 * sig_r * sig_r)).exp();
            s += wt * q; ws += wt;
        } }
        out[y as usize * w + x as usize] = s / ws;
    } }
    out
}

/// Edges as dark lines on white.
fn edges(g: &[u8], w: usize, h: usize, kind: EdgeKind) -> Vec<u8> {
    let v = to_f(g);
    let at = |x: isize, y: isize| v[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize];
    let sobel = |v: &dyn Fn(isize, isize) -> f64, x: isize, y: isize| {
        let gx = -v(x - 1, y - 1) - 2.0 * v(x - 1, y) - v(x - 1, y + 1) + v(x + 1, y - 1) + 2.0 * v(x + 1, y) + v(x + 1, y + 1);
        let gy = -v(x - 1, y - 1) - 2.0 * v(x, y - 1) - v(x + 1, y - 1) + v(x - 1, y + 1) + 2.0 * v(x, y + 1) + v(x + 1, y + 1);
        (gx, gy)
    };
    match kind {
        EdgeKind::Sobel => (0..h as isize).flat_map(|y| (0..w as isize).map(move |x| (x, y))).map(|(x, y)| { let (gx, gy) = sobel(&at, x, y); (255.0 - gx.hypot(gy) / 4.0).round().clamp(0.0, 255.0) as u8 }).collect(),
        EdgeKind::Outline => {
            // Where a pixel differs from its neighbours' average: thin outlines.
            (0..h as isize).flat_map(|y| (0..w as isize).map(move |x| (x, y))).map(|(x, y)| { let l = 4.0 * at(x, y) - at(x - 1, y) - at(x + 1, y) - at(x, y - 1) - at(x, y + 1); (255.0 - l.abs() * 2.0).round().clamp(0.0, 255.0) as u8 }).collect()
        }
        EdgeKind::Canny => {
            // Smooth, find the gradient, keep only its peaks, then join strong and weak edges.
            let s = blurf(&v, w, h, 1);
            let sat = |x: isize, y: isize| s[(y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize];
            let mut mag = vec![0.0; w * h];
            let mut dir = vec![0u8; w * h];
            for y in 0..h as isize { for x in 0..w as isize {
                let (gx, gy) = sobel(&sat, x, y);
                let i = y as usize * w + x as usize;
                mag[i] = gx.hypot(gy);
                let a = (gy.atan2(gx).to_degrees() + 180.0) % 180.0;
                dir[i] = if !(22.5..157.5).contains(&a) { 0 } else if a < 67.5 { 1 } else if a < 112.5 { 2 } else { 3 };
            } }
            let m = |x: isize, y: isize| if x < 0 || y < 0 || x >= w as isize || y >= h as isize { 0.0 } else { mag[y as usize * w + x as usize] };
            let mut thin = vec![0.0; w * h];
            for y in 0..h as isize { for x in 0..w as isize {
                let i = y as usize * w + x as usize;
                let (a, b) = match dir[i] { 0 => (m(x - 1, y), m(x + 1, y)), 1 => (m(x - 1, y - 1), m(x + 1, y + 1)), 2 => (m(x, y - 1), m(x, y + 1)), _ => (m(x + 1, y - 1), m(x - 1, y + 1)) };
                if mag[i] >= a && mag[i] >= b { thin[i] = mag[i]; }
            } }
            let peak = thin.iter().cloned().fold(0.0, f64::max).max(1.0);
            let (hi, lo) = (peak * 0.25, peak * 0.1);
            let mut edge = vec![false; w * h];
            let mut stack: Vec<usize> = (0..w * h).filter(|&i| thin[i] >= hi).collect();
            for &i in &stack { edge[i] = true; }
            while let Some(i) = stack.pop() {
                let (x, y) = ((i % w) as isize, (i / w) as isize);
                for j in -1..=1 { for k in -1..=1 {
                    let (xx, yy) = (x + k, y + j);
                    if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; }
                    let n = yy as usize * w + xx as usize;
                    if !edge[n] && thin[n] >= lo { edge[n] = true; stack.push(n); }
                } }
            }
            edge.iter().map(|&e| if e { 0 } else { 255 }).collect()
        }
    }
}

/// How far (u, v) is outside the shape, in parts of the half-size (0 or less: inside). (u, v) run -1 to 1 across
/// the picture, v upwards.
fn mask_outside(shape: MaskShape, u: f64, v: f64) -> f64 {
    match shape {
        MaskShape::Oval => u.hypot(v) - 1.0,
        MaskShape::Circle => u.hypot(v) - 1.0,
        MaskShape::Rounded => { let r = 0.25; let (qx, qy) = ((u.abs() - (1.0 - r)).max(0.0), (v.abs() - (1.0 - r)).max(0.0)); qx.hypot(qy) - r }
        MaskShape::Heart => {
            // The classic heart curve (x^2 + y^2 - 1)^3 - x^2 y^3 <= 0, fitted to the picture.
            let (x, y) = (u * 1.15, v * 1.15 + 0.15);
            let f = (x * x + y * y - 1.0).powi(3) - x * x * y.powi(3);
            if f <= 0.0 { -0.01 } else { f.cbrt() * 0.5 }
        }
        MaskShape::Star => {
            // A five-pointed star, point up: inside when within the star's radius at this angle.
            let a = u.atan2(v).rem_euclid(std::f64::consts::TAU / 5.0) - std::f64::consts::PI / 5.0;
            let (ro, ri) = (1.0, 0.45);
            // The edge from a point (ro at angle -36) to the next dent (ri at 0), in polar form.
            let t = a.abs() / (std::f64::consts::PI / 5.0);
            let edge = ri + (ro - ri) * t;
            u.hypot(v) - edge
        }
    }
}

/// `src` (`ch` values a pixel) made `f` times bigger with Catmull-Rom (bicubic) sampling: smooth and sharp.
fn upscale(src: &[u8], ch: usize, w: usize, h: usize, f: usize) -> Vec<u8> {
    let (nw, nh) = (w * f, h * f);
    let cr = |p0: f64, p1: f64, p2: f64, p3: f64, t: f64| 0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t);
    let px = |x: isize, y: isize, c: usize| src[((y.clamp(0, h as isize - 1) as usize) * w + x.clamp(0, w as isize - 1) as usize) * ch + c] as f64;
    let mut out = vec![0u8; nw * nh * ch];
    for y in 0..nh { for x in 0..nw {
        let (sx, sy) = ((x as f64 + 0.5) / f as f64 - 0.5, (y as f64 + 0.5) / f as f64 - 0.5);
        let (ix, iy) = (sx.floor() as isize, sy.floor() as isize);
        let (tx, ty) = (sx - ix as f64, sy - iy as f64);
        for c in 0..ch {
            let row = |yy: isize| cr(px(ix - 1, yy, c), px(ix, yy, c), px(ix + 1, yy, c), px(ix + 2, yy, c), tx);
            out[(y * nw + x) * ch + c] = cr(row(iy - 1), row(iy), row(iy + 1), row(iy + 2), ty).round().clamp(0.0, 255.0) as u8;
        }
    } }
    out
}

// ---------------------------------------------------------------- material presets (one click)

/// A one-click start for a material: the steps, and the picture mode and line interval that suit it.
pub struct Preset { pub name: &'static str, pub note: &'static str, pub steps: Vec<Step>, pub mode: burnworks_job::picture::Dither, pub interval_mm: f64 }

/// The material presets. They are starting points: a test on scrap is still the best guide.
pub fn presets() -> Vec<Preset> {
    use burnworks_job::picture::Dither;
    use Step::*;
    let base = |extra: Vec<Step>| -> Vec<Step> { let mut v = vec![Grayscale, Clahe { clip: 2.0, tiles: 8 }]; v.extend(extra); v };
    vec![
        Preset { name: "Light wood (birch, maple, basswood)", note: "Wood burns darker than it looks on screen, so the midtones are lifted.", steps: base(vec![Levels { black: 8, white: 250, gamma: 1.35 }, UnsharpMask { radius: 1.5, amount: 80.0, threshold: 2 }]), mode: Dither::Jarvis, interval_mm: 0.1 },
        Preset { name: "Dark wood (walnut, cherry)", note: "Less contrast to work with: stronger local contrast and lighter midtones.", steps: vec![Grayscale, Clahe { clip: 2.6, tiles: 6 }, Levels { black: 0, white: 245, gamma: 1.6 }, UnsharpMask { radius: 1.5, amount: 100.0, threshold: 2 }], mode: Dither::Stucki, interval_mm: 0.1 },
        Preset { name: "Slate and black stone", note: "The laser makes light marks on dark stone, so the picture is inverted.", steps: base(vec![Invert, Levels { black: 20, white: 255, gamma: 0.9 }, UnsharpMask { radius: 1.5, amount: 120.0, threshold: 3 }]), mode: Dither::Jarvis, interval_mm: 0.08 },
        Preset { name: "Painted white tile (NWT)", note: "Sharp, high-contrast dots on the painted coat; clean off the burned paint after.", steps: base(vec![Levels { black: 10, white: 245, gamma: 1.2 }, UnsharpMask { radius: 1.0, amount: 120.0, threshold: 2 }]), mode: Dither::Jarvis, interval_mm: 0.06 },
        Preset { name: "Black anodised aluminium", note: "Burned areas turn white, so the picture is inverted. Fine detail holds well.", steps: base(vec![Invert, UnsharpMask { radius: 1.0, amount: 100.0, threshold: 2 }]), mode: Dither::Floyd, interval_mm: 0.05 },
        Preset { name: "Black coated metal (powder coat, painted)", note: "The coat is removed to bare metal: inverted, with extra contrast.", steps: base(vec![Invert, Contrast { amount: 15.0 }, UnsharpMask { radius: 1.0, amount: 90.0, threshold: 2 }]), mode: Dither::Floyd, interval_mm: 0.06 },
        Preset { name: "Clear or black acrylic", note: "Acrylic marks frosty white: inverted, for viewing on a dark background.", steps: base(vec![Invert, Levels { black: 25, white: 255, gamma: 1.0 }, UnsharpMask { radius: 1.5, amount: 80.0, threshold: 3 }]), mode: Dither::Stucki, interval_mm: 0.1 },
        Preset { name: "Glass", note: "Glass frosts white and chips if burned too finely: inverted, with a coarser interval.", steps: base(vec![Invert, Levels { black: 30, white: 255, gamma: 1.0 }, Blur { kind: BlurKind::Gaussian, radius: 0.8, angle: 0.0 }]), mode: Dither::Stucki, interval_mm: 0.12 },
        Preset { name: "Leather", note: "Leather darkens quickly: midtones lifted, softer sharpening.", steps: base(vec![Levels { black: 10, white: 250, gamma: 1.4 }, UnsharpMask { radius: 2.0, amount: 60.0, threshold: 3 }]), mode: Dither::Jarvis, interval_mm: 0.1 },
        Preset { name: "Dark marble and granite", note: "Marks are light grey on dark stone: inverted.", steps: base(vec![Invert, Levels { black: 15, white: 255, gamma: 0.95 }, UnsharpMask { radius: 1.5, amount: 90.0, threshold: 3 }]), mode: Dither::Jarvis, interval_mm: 0.08 },
        Preset { name: "Paper and cardboard", note: "Burns very easily: much lighter midtones, so only the darkest parts burn hard.", steps: base(vec![Levels { black: 0, white: 240, gamma: 1.8 }, UnsharpMask { radius: 1.5, amount: 60.0, threshold: 3 }]), mode: Dither::Atkinson, interval_mm: 0.1 },
        Preset { name: "Cork", note: "Cork is coarse: simpler shapes and a coarser interval.", steps: base(vec![Levels { black: 0, white: 245, gamma: 1.3 }, Blur { kind: BlurKind::Surface, radius: 2.0, angle: 0.0 }]), mode: Dither::Atkinson, interval_mm: 0.15 },
    ]
}

impl Preset {
    pub fn workflow(&self) -> Workflow { Workflow { kind: WORKFLOW_KIND.into(), name: self.name.into(), steps: self.steps.iter().cloned().map(|s| (true, s)).collect() } }
}
