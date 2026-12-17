//! The Preview window's picture of a very long job. A photo has millions of moves, most of them shorter than a screen
//! pixel: drawn one by one they took seconds a screen. Here they are painted into a picture once; while the preview
//! plays only the new moves are added. The more and the stronger a spot is burned, the darker it gets, so a photo
//! shows its shades. Only for looking: the job is not made from this.

use crate::jobsim::Move;
use super::*;

/// Jobs with more moves than this are painted; shorter ones are drawn as lines.
pub const MANY: usize = 50_000;

/// Where the job lies in the picture: pixels per mm, the job's middle (mm).
#[derive(Clone, Copy, PartialEq)]
pub struct Place { pub size: [usize; 2], pub k: f64, pub mid: Pt }

pub struct Pic { place: Place, burn: Vec<f32>, travel: Vec<f32>, next: usize, t: f64, full: f32, top_s: f64, tex: Option<(egui::TextureHandle, usize, bool)> }

impl Pic {
    pub fn new(place: Place, moves: &[Move]) -> Pic {
        let n = place.size[0] * place.size[1];
        let top_s = moves.iter().filter(|m| m.burn).map(|m| m.s).fold(0.0, f64::max).max(1e-9);
        let mut p = Pic { place, burn: vec![0.0; n], travel: vec![0.0; n], next: 0, t: 0.0, full: 1.0, top_s, tex: None };
        // How much burning counts as black: what the darkest few percent of the finished job get. Lines that stand
        // alone pass a pixel about once, and are black too.
        for m in moves { p.add(m); }
        let mut v: Vec<f32> = p.burn.iter().copied().filter(|x| *x > 0.0).collect();
        if !v.is_empty() { let i = (v.len() - 1) * 95 / 100; p.full = *v.select_nth_unstable_by(i, f32::total_cmp).1; }
        if p.full < 2.0 { p.full = p.full.min(1.0); }
        p.clear();
        p
    }
    pub fn fits(&self, place: &Place) -> bool { self.place == *place }
    fn clear(&mut self) { self.burn.fill(0.0); self.travel.fill(0.0); (self.next, self.t) = (0, 0.0); }
    fn add(&mut self, m: &Move) {
        let Place { size: [w, h], k, mid } = self.place;
        let at = |q: Pt| ((q.0 - mid.0) * k + w as f64 / 2.0, h as f64 / 2.0 - (q.1 - mid.1) * k);
        let (a, b) = (at(m.a), at(m.b));
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        // Hops between the dots of a photo are no travel worth showing: they would only tint it red.
        if !len.is_finite() || (!m.burn && len < 3.0) { return; }
        let n = (len / 0.5).ceil().clamp(1.0, 20_000.0) as usize;
        let part = (len / n as f64 * if m.burn { m.s / self.top_s } else { 1.0 }) as f32;
        let to = if m.burn { &mut self.burn } else { &mut self.travel };
        for i in 0..n {
            let f = (i as f64 + 0.5) / n as f64;
            let (x, y) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
            // Shared between the pixels round the spot, so the laser's rows do not beat with the rows of pixels.
            let (x, y) = (x - 0.5, y - 0.5);
            let (x0, y0) = (x.floor(), y.floor());
            let (fx, fy) = ((x - x0) as f32, (y - y0) as f32);
            for (cx, cy, share) in [(x0, y0, (1.0 - fx) * (1.0 - fy)), (x0 + 1.0, y0, fx * (1.0 - fy)), (x0, y0 + 1.0, (1.0 - fx) * fy), (x0 + 1.0, y0 + 1.0, fx * fy)] {
                if cx >= 0.0 && cy >= 0.0 && (cx as usize) < w && (cy as usize) < h { to[cy as usize * w + cx as usize] += part * share; }
            }
        }
    }
    /// Paints the moves done by time `at`. Returns the move being made then, and how far it is (0 to 1).
    pub fn go(&mut self, moves: &[Move], secs: &[f64], at: f64) -> Option<(usize, f64)> {
        if at < self.t { self.clear(); }
        while self.next < moves.len().min(secs.len()) {
            let d = secs[self.next];
            if self.t + d > at { return (at > self.t).then(|| (self.next, (at - self.t) / d.max(1e-9))); }
            self.add(&moves[self.next]);
            self.t += d;
            self.next += 1;
        }
        None
    }
    fn colours(&self, travel: bool) -> Vec<Color32> {
        self.burn.iter().zip(&self.travel).map(|(&b, &t)| {
            let red = if travel { t.min(1.0) * 0.45 } else { 0.0 };
            let ink = 1.0 - (b / self.full).min(1.0);
            let mix = |paper: f32, line: f32| ((paper + (line - paper) * red) * ink).round() as u8;
            Color32::from_rgb(mix(245.0, 220.0), mix(245.0, 60.0), mix(245.0, 60.0))
        }).collect()
    }
    /// The picture as a texture, made again only when something was added.
    pub fn texture(&mut self, ctx: &egui::Context, travel: bool) -> egui::TextureId {
        if let Some((t, n, v)) = &self.tex { if *n == self.next && *v == travel { return t.id(); } }
        let img = egui::ColorImage::new(self.place.size, self.colours(travel));
        match &mut self.tex {
            Some((t, n, v)) => { t.set(img, egui::TextureOptions::LINEAR); (*n, *v) = (self.next, travel); t.id() }
            None => { let t = ctx.load_texture("job preview", img, egui::TextureOptions::LINEAR); let id = t.id(); self.tex = Some((t, self.next, travel)); id }
        }
    }
}
