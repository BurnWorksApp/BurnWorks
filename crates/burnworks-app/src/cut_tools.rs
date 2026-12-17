//! Knife, Eraser and Freehand on the canvas (the shape work itself is Editor::knife and Editor::erase_stroke in
//! doc.rs; freehand smoothing is here).

use super::*;
use burnworks_job::picture::{simplify, simplify_closed};

/// The tools' settings and the stroke being drawn.
pub struct CutTools {
    /// The points dragged so far (bed mm): the knife's start, or the eraser's or pencil's path.
    pub drawing: Vec<Pt>,
    /// The eraser's width, mm.
    pub eraser_w: f64,
}
impl Default for CutTools { fn default() -> Self { CutTools { drawing: vec![], eraser_w: 3.0 } } }

/// A freehand line smoothed: shaky points averaged with their neighbours, then thinned to the fewest points that
/// stay within `tol` mm. Closed when it ends within `close` mm of where it began.
pub fn smooth_freehand(pts: &[Pt], tol: f64, close: f64) -> Option<(Vec<Pt>, bool)> {
    let mut v: Vec<Pt> = vec![];
    for &p in pts { if p.0.is_finite() && p.1.is_finite() && v.last().is_none_or(|q: &Pt| (q.0 - p.0).hypot(q.1 - p.1) > 1e-6) { v.push(p); } }
    if v.len() < 2 { return None; }
    let n = v.len();
    let closed = n > 3 && (v[0].0 - v[n - 1].0).hypot(v[0].1 - v[n - 1].1) <= close && path_len(&v) > close * 4.0;
    if closed { v.pop(); }
    let n = v.len();
    // Average each point with up to 3 on each side (round the loop when closed; the ends stay put when open).
    let k = 3usize;
    let avg: Vec<Pt> = (0..n).map(|i| {
        if !closed && (i == 0 || i == n - 1) { return v[i]; }
        let (mut sx, mut sy, mut c) = (0.0, 0.0, 0.0);
        for j in -(k as i64)..=(k as i64) {
            let idx = if closed { (i as i64 + j).rem_euclid(n as i64) as usize } else { (i as i64 + j).clamp(0, n as i64 - 1) as usize };
            sx += v[idx].0; sy += v[idx].1; c += 1.0;
        }
        (sx / c, sy / c)
    }).collect();
    let out = if closed { simplify_closed(&avg, tol) } else { simplify(&avg, tol) };
    if out.len() < 2 || (closed && out.len() < 3) { return None; }
    Some((out, closed))
}
fn path_len(v: &[Pt]) -> f64 { v.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum() }

/// Grid / Array "Fill the bed": how many columns and rows of copies of a selection with box `b` ([left, bottom,
/// right, top], mm) fit on a `bed` (width, height; its corner at 0,0), going right (left with `rev_x`) and down (up
/// with `rev_y`), with `gap` between edges, or with `c2c` the distance from one copy's centre to the next.
pub fn fill_counts(b: [f64; 4], bed: (f64, f64), gap: (f64, f64), c2c: bool, rev_x: bool, rev_y: bool) -> (usize, usize) {
    let (w, h) = (b[2] - b[0], b[3] - b[1]);
    let step = (if c2c { gap.0 } else { w + gap.0 }, if c2c { gap.1 } else { h + gap.1 });
    let room_x = if rev_x { b[0] } else { bed.0 - b[2] };
    let room_y = if rev_y { bed.1 - b[3] } else { b[1] };
    let count = |room: f64, step: f64| if step > 1e-6 && room.is_finite() && room > -1e-9 { (1 + ((room + 1e-9) / step).floor() as usize).min(100) } else { 1 };
    (count(room_x, step.0), count(room_y, step.1))
}
impl App {
    fn cut_tool(&self) -> bool { matches!(self.tool, Tool::Knife | Tool::Eraser | Tool::Freehand) }

    /// Mouse handling while Knife, Eraser or Freehand is on. Returns true when one is.
    pub(super) fn cut_tools(&mut self, ui: &egui::Ui, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt) -> bool {
        if !self.cut_tool() { self.cut.drawing.clear(); return false; }
        let m = self.mouse;
        let left = egui::PointerButton::Primary;
        if resp.drag_started_by(left) { let start = ui.input(|i| i.pointer.press_origin()).map(from).unwrap_or(m); self.cut.drawing = vec![start]; }
        if resp.dragged_by(left) && !self.cut.drawing.is_empty() && self.tool != Tool::Knife {
            let far = self.cut.drawing.last().is_none_or(|q| (to(*q) - to(m)).length() >= 1.5);
            if far { self.cut.drawing.push(m); }
        }
        let click = resp.clicked_by(left);
        if resp.drag_stopped() || (click && self.tool == Tool::Eraser) {
            let mut pts = std::mem::take(&mut self.cut.drawing);
            if pts.is_empty() { pts.push(m); }
            let r = match self.tool {
                Tool::Knife => self.ed.knife(pts[0], m).map(|n| format!("Cut {n} shape(s) in two. The pieces are selected.")),
                Tool::Eraser => self.ed.erase_stroke(&pts, self.cut.eraser_w).map(|n| if n == 0 { String::new() } else { format!("Erased part of {n} shape(s).") }),
                _ => {
                    pts.push(m);
                    // 8 screen pixels: how close the end must come to the start to close the shape.
                    let px = (to((1.0, 0.0)) - to((0.0, 0.0))).length().max(1e-6) as f64;
                    match smooth_freehand(&pts, 0.6 / px, 8.0 / px) {
                        Some((p, closed)) => { self.ed.add(Obj { kind: Kind::Path { pts: p, closed }, at: ID, layer: self.layer, group: None, locked: false, opts: Default::default() }); Ok(String::new()) }
                        None => Ok(String::new()),
                    }
                }
            };
            // Only problems get a message; a cut or an erase shows on the design itself.
            if let Err(e) = r { self.message = Some(e); }
        }
        true
    }

    /// Esc drops a stroke being drawn. Returns true when it did.
    pub(super) fn cut_esc(&mut self) -> bool { let had = !self.cut.drawing.is_empty(); self.cut.drawing.clear(); had }

    /// The stroke being drawn, and the eraser's size round the pointer.
    pub(super) fn cut_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        if !self.cut_tool() { return; }
        let st = Stroke::new(1.5, icons::ACCENT);
        let scale = (to((1.0, 0.0)) - to((0.0, 0.0))).length();
        match self.tool {
            Tool::Knife => if let Some(&a) = self.cut.drawing.first() { pa.add(egui::Shape::dashed_line(&[to(a), to(self.mouse)], Stroke::new(1.5, RED), 6.0, 4.0)); },
            Tool::Eraser => {
                let r = (self.cut.eraser_w as f32 / 2.0 * scale).max(2.0);
                if self.cut.drawing.len() > 1 { pa.add(egui::Shape::line(self.cut.drawing.iter().map(|q| to(*q)).collect(), Stroke::new(r * 2.0, icons::ACCENT.gamma_multiply(0.35)))); }
                pa.circle_stroke(to(self.mouse), r, Stroke::new(1.0, icons::ACCENT));
            }
            _ => if self.cut.drawing.len() > 1 { let mut v: Vec<Pos2> = self.cut.drawing.iter().map(|q| to(*q)).collect(); v.push(to(self.mouse)); pa.add(egui::Shape::line(v, st)); },
        }
    }

    /// The tools' options in the Numbers bar.
    pub(super) fn cut_bar(&mut self, ui: &mut egui::Ui) {
        if !self.cut_tool() { return; }
        icons::divider(ui);
        match self.tool {
            Tool::Knife => { ui.weak("Drag a straight line across closed shapes to cut them in two. Select shapes first to cut only those."); }
            Tool::Eraser => {
                ui.label("Width").on_hover_text("How wide the eraser is.");
                crate::ui::feel::slide(ui, egui::Slider::new(&mut self.cut.eraser_w, 0.2..=30.0).logarithmic(true).len_unit());
                ui.weak("Drag over shapes or lines to rub part away.");
            }
            _ => { ui.weak("Drag to draw. End near the start to close the shape."); }
        }
    }
}
