//! The trace area on the design: while the Trace window is open, dragging over its picture on the design chooses the
//! part to trace (the same box as dragging on the Trace window's own preview), and the box is drawn on the design.

use super::*;

/// The trace area, in picture pixels, from two corners dragged in picture pixels: None for a click (no real box).
pub fn area_from(a: (f32, f32), b: (f32, f32), w: usize, h: usize) -> Option<[usize; 4]> {
    let cl = |v: f32, m: usize| v.clamp(0.0, m as f32);
    let (ax, ay, bx, by) = (cl(a.0, w), cl(a.1, h), cl(b.0, w), cl(b.1, h));
    let (x0, y0, x1, y1) = (ax.min(bx).floor() as usize, ay.min(by).floor() as usize, (ax.max(bx).ceil() as usize).min(w), (ay.max(by).ceil() as usize).min(h));
    (x1 > x0 + 2 && y1 > y0 + 2).then_some([x0, y0, x1, y1])
}

impl App {
    /// Mouse handling on the design while the Trace window is open: a drag that starts on its picture sets the trace
    /// area; a click on it goes back to the whole picture. Returns true when it used the mouse.
    pub(super) fn trace_canvas(&mut self, ui: &egui::Ui, resp: &egui::Response, from: &dyn Fn(Pos2) -> Pt) -> bool {
        let Some((i, _, w, h)) = self.picture_at(self.trace_win) else { return false };
        let at = self.ed.doc.objs[i].at;
        let px = |p: Pt| crate::picsel::to_pixels(&at, w, h, p).map(|q| (q.0 as f32, q.1 as f32));
        let on_pic = |q: (f32, f32)| q.0 >= 0.0 && q.1 >= 0.0 && q.0 < w as f32 && q.1 < h as f32;
        let start = ui.input(|x| x.pointer.press_origin()).map(from).and_then(px);
        // Only a press on the picture is used; elsewhere the design works as usual.
        if !start.is_some_and(on_pic) && self.trace_ui.drag.is_none() { return false; }
        let left = egui::PointerButton::Primary;
        let now = ui.input(|x| x.pointer.interact_pos()).map(from).and_then(px);
        if resp.drag_started_by(left) { if let Some(s) = start { self.trace_ui.drag = Some((s, s)); } }
        if resp.dragged_by(left) { if let (Some(n), Some(d)) = (now, self.trace_ui.drag.as_mut()) { d.1 = n; } }
        if resp.drag_stopped() { if let Some((a, b)) = self.trace_ui.drag.take() { self.trace_set.area = area_from(a, b, w, h); } }
        if resp.clicked_by(left) { self.trace_set.area = None; }
        true
    }

    /// The trace area box on the design, over the picture (also while it is being dragged).
    pub(super) fn trace_canvas_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        let Some((i, _, w, h)) = self.picture_at(self.trace_win) else { return };
        let b = match self.trace_ui.drag {
            Some((a, b)) => [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)],
            None => match self.trace_set.area { Some(a) => [a[0] as f32, a[1] as f32, a[2] as f32, a[3] as f32], None => return },
        };
        let at = self.ed.doc.objs[i].at;
        let c = |x: f32, y: f32| to(crate::picsel::pixel_to_bed(&at, w, h, (x as f64, y as f64)));
        let v = vec![c(b[0], b[1]), c(b[2], b[1]), c(b[2], b[3]), c(b[0], b[3])];
        pa.add(egui::Shape::closed_line(v, Stroke::new(2.0, Color32::from_rgb(90, 200, 255))));
    }
}
