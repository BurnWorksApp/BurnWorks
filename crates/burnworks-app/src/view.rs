//! The canvas rulers, grid, cursor guide lines and snapping to the grid (Edit > Settings, or the Window menu).
//! These only change what is drawn on screen and where new points land; nothing here is sent to the laser.

use super::*;

/// Width of the left ruler and height of the top ruler, in screen pixels.
pub const RULER: f32 = 20.0;
pub const RULER_LEFT: f32 = 36.0;

/// The spacing to draw: `want` mm, made coarser (2×, 5×, 10×, 20×...) until marks are at least `min_px` apart
/// at `zoom` screen pixels per mm, so zooming out never turns the grid into a solid block.
pub fn spacing(want: f64, zoom: f32, min_px: f32) -> f64 {
    let want = if want.is_finite() && want > 0.0 { want } else { 1.0 };
    let z = (zoom.max(1e-4)) as f64;
    let mut k = 1.0;
    for _ in 0..40 {
        for m in [1.0, 2.0, 5.0] { if want * k * m * z >= min_px as f64 { return want * k * m; } }
        k *= 10.0;
    }
    want * k
}

/// `p` moved to the nearest grid point.
pub fn snap(p: Pt, g: f64) -> Pt {
    if !(g.is_finite() && g > 0.0) { return p; }
    ((p.0 / g).round() * g, (p.1 / g).round() * g)
}

/// A ruler number: "40", "12.5".
pub fn mm(v: f64) -> String { if (v - v.round()).abs() < 1e-6 { format!("{:.0}", v.round()) } else { format!("{v:.1}") } }

/// Values `0, s, 2s, ...` up to `n` (and never more than a few thousand of them).
fn steps(n: f64, s: f64) -> impl Iterator<Item = f64> {
    let k = if s > 0.0 { ((n / s) + 1e-6).floor().clamp(0.0, 5000.0) as usize } else { 0 };
    (0..=k).map(move |i| i as f64 * s)
}
fn on(v: f64, s: f64) -> bool { s > 0.0 && ((v / s) - (v / s).round()).abs() < 1e-6 }

impl App {
    /// The grid spacing drawn now (mm).
    pub(super) fn grid_drawn(&self) -> f64 {
        let g = self.prefs.grid_step;
        if g > 0.0 { spacing(g, self.zoom, 5.0) } else { spacing(1.0, self.zoom, 12.0) }
    }
    /// Where a point lands with Snap to Grid: on the grid size you chose, or on the grid drawn when it is automatic.
    pub(super) fn snap_pt(&self, p: Pt) -> Pt {
        if self.prefs.snap_objects { if let Some(q) = self.object_snap(p) { return q; } }
        if !self.prefs.snap { return p; }
        snap(p, if self.prefs.grid_step > 0.0 { self.prefs.grid_step } else { self.grid_drawn() })
    }
    /// A move by `d`, in whole grid steps when snapping.
    pub(super) fn snap_move(&self, d: Pt) -> Pt { if self.prefs.snap { snap(d, if self.prefs.grid_step > 0.0 { self.prefs.grid_step } else { self.grid_drawn() }) } else { d } }
    /// Snap to Objects: the nearest corner, line end or shape centre within 10 screen pixels of `p`.
    pub(super) fn object_snap(&self, p: Pt) -> Option<Pt> {
        let r = 10.0 / self.zoom.max(1e-6) as f64;
        let mut best: Option<(f64, Pt)> = None;
        let mut try_pt = |q: Pt| { let d = ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt(); if d <= r && best.is_none_or(|b| d < b.0) { best = Some((d, q)); } };
        for (i, o) in self.ed.doc.objs.iter().enumerate().take(5000) {
            if self.ed.sel.contains(&i) { continue; } // never snap a shape to itself while moving or sizing it
            let b = o.bounds();
            if p.0 < b[0] - r || p.0 > b[2] + r || p.1 < b[1] - r || p.1 > b[3] + r { continue; }
            try_pt(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0));
            if matches!(o.kind, Kind::Image { .. } | Kind::Text { .. }) { for q in [(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3])] { try_pt(q); } continue; }
            for path in o.outlines().iter().take(200) { for q in path.pts.iter().take(5000) { try_pt(*q); } }
        }
        best.map(|b| b.1)
    }

    pub(super) fn draw_grid(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2, bed: Pt) {
        if !self.prefs.grid { return; }
        let g = self.grid_drawn();
        let major = g * 5.0;
        for (n, across) in [(bed.0, true), (bed.1, false)] {
            for v in steps(n, g) {
                // Grid Contrast (Settings): 1 low, 2 medium, 3 high.
                let k = [0, 0, 14, 32][self.prefs.grid_contrast.min(3) as usize];
                let col = if on(v, major) { Color32::from_rgb(74 + k, 78 + k, 86 + k) } else { Color32::from_rgb(56 + k, 59 + k, 66 + k) };
                let (a, b) = if across { ((v, 0.0), (v, bed.1)) } else { ((0.0, v), (bed.0, v)) };
                pa.line_segment([to(a), to(b)], Stroke::new(1.0, col));
            }
        }
    }

    /// Rulers along the top and left of the canvas, and the cursor guide lines.
    pub(super) fn draw_rulers(&self, pa: &egui::Painter, r: Rect, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt, bed: Pt, hover: Option<Pos2>) {
        let guide = hover.filter(|p| r.contains(*p) && self.prefs.guide).map(|p| {
            let q = self.snap_pt(from(p));
            (to(q), q)
        });
        if let Some((g, _)) = guide {
            let st = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 160, 70, 120));
            pa.line_segment([Pos2::new(g.x, r.top()), Pos2::new(g.x, r.bottom())], st);
            pa.line_segment([Pos2::new(r.left(), g.y), Pos2::new(r.right(), g.y)], st);
        }
        if !self.prefs.rulers { return; }
        let bg = Color32::from_rgb(36, 38, 43);
        let edge = Stroke::new(1.0, Color32::from_rgb(80, 84, 92));
        let ink = Color32::from_rgb(170, 174, 182);
        let top = Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + RULER));
        let left = Rect::from_min_max(r.min, Pos2::new(r.left() + RULER_LEFT, r.bottom()));
        pa.rect_filled(top, CornerRadius::ZERO, bg);
        pa.rect_filled(left, CornerRadius::ZERO, bg);
        pa.line_segment([top.left_bottom(), top.right_bottom()], edge);
        pa.line_segment([left.right_top(), left.right_bottom()], edge);
        // Inches (Settings > Length units): the same rulers, counted in inches.
        let k = if super::units::inch() { 25.4 } else { 1.0 };
        let want = if self.prefs.ruler_step > 0.0 { self.prefs.ruler_step } else { 1.0 };
        let zu = self.zoom * k as f32;
        // Inches: numbers on whole inches (1, 2, 5, 10...), ticks at quarters (or fifths of 5 and 10).
        let (tick, label) = if k > 1.0 {
            let label = spacing(1.0, zu, 38.0);
            let m = label / 10f64.powf(label.log10().floor());
            (label / if (m - 5.0).abs() < 1e-9 { 5.0 } else if (m - 1.0).abs() < 1e-9 && label >= 10.0 { 10.0 } else { 4.0 }, label)
        } else { (spacing(want, zu, 4.0), spacing(want, zu, 38.0)) };
        let font = FontId::proportional(10.5);
        for (n, across) in [(bed.0, true), (bed.1, false)] {
            let n = n / k;
            let at = |v: f64| if across { to((v * k, 0.0)).x } else { to((0.0, v * k)).y };
            let put = |v: f64, long: bool, text: bool| {
                let s = at(v);
                if across {
                    if s < top.left() + RULER_LEFT || s > top.right() { return; }
                    let h = if long { 9.0 } else { 4.0 };
                    pa.line_segment([Pos2::new(s, top.bottom() - h), Pos2::new(s, top.bottom())], Stroke::new(1.0, ink));
                    if text { pa.text(Pos2::new(s + 2.0, top.top() + 1.0), Align2::LEFT_TOP, mm(v), font.clone(), ink); }
                } else {
                    if s < left.top() + RULER || s > left.bottom() { return; }
                    let w = if long { 9.0 } else { 4.0 };
                    pa.line_segment([Pos2::new(left.right() - w, s), Pos2::new(left.right(), s)], Stroke::new(1.0, ink));
                    if text { pa.text(Pos2::new(left.right() - 11.0, s), Align2::RIGHT_CENTER, mm(v), font.clone(), ink); }
                }
            };
            for v in steps(n, tick) { if !on(v, label) { put(v, false, false); } }
            // Numbers every `label` mm, and always 0 and the far edge of the bed (a number too close to it gives way).
            let room = 30.0 / zu as f64;
            for v in steps(n, label) { if v < 1e-9 || n - v >= room { put(v, true, true); } }
            put(0.0, true, true);
            put(n, true, true);
        }
        if let Some((g, _)) = guide {
            let mark = Stroke::new(2.0, Color32::from_rgb(255, 160, 70));
            if g.x >= top.left() + RULER_LEFT { pa.line_segment([Pos2::new(g.x, top.top()), Pos2::new(g.x, top.bottom())], mark); }
            if g.y >= left.top() + RULER { pa.line_segment([Pos2::new(left.left(), g.y), Pos2::new(left.right(), g.y)], mark); }
        }
        let corner = Rect::from_min_size(r.min, Vec2::new(RULER_LEFT, RULER));
        pa.rect_filled(corner, CornerRadius::ZERO, bg);
        pa.text(corner.center(), Align2::CENTER_CENTER, if k > 1.0 { "in" } else { "mm" }, font, Color32::GRAY);
    }
}
