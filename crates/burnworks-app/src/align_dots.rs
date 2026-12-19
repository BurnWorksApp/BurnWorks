//! Align with Dots (Arrange > Align > Align with Dots, key L), the way Tinkercad lines shapes up: three dots along
//! the top of the selection (left, middle, right) and three down each side (top, middle, bottom). Hovering a dot
//! shows where every shape would go; clicking it lines them up. Clicking one of the selected shapes makes it the one
//! the others line up with (it stays put, marked in orange). Esc, a click on empty space, or L again closes the dots.

use super::*;

/// How far the dots sit outside the box, and how close the pointer must be to one, in screen points.
const GAP: f32 = 22.0;
const NEAR: f32 = 11.0;

/// One dot: where it is on screen, and how it lines shapes up across (0 left, 0.5 middle, 1 right) or up and
/// down (0 bottom, 0.5 middle, 1 top).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot { pub at: Pos2, pub across: Option<f64>, pub up: Option<f64> }

/// The dots for box `b` (bed millimetres): a row of three above it, and a column of three beside each side.
pub fn dots_for(b: [f64; 4], to: &dyn Fn(Pt) -> Pos2) -> Vec<Dot> {
    let r = Rect::from_two_pos(to((b[0], b[1])), to((b[2], b[3])));
    let mut v = vec![];
    for (k, t) in [0.0, 0.5, 1.0].into_iter().enumerate() { v.push(Dot { at: Pos2::new(r.left() + r.width() * k as f32 / 2.0, r.top() - GAP), across: Some(t), up: None }); }
    for x in [r.left() - GAP, r.right() + GAP] {
        for (k, t) in [1.0, 0.5, 0.0].into_iter().enumerate() { v.push(Dot { at: Pos2::new(x, r.top() + r.height() * k as f32 / 2.0), across: None, up: Some(t) }); }
    }
    v
}

/// Where the hint goes (with its 3-point margin): under the box, moved left or right to stay inside the design
/// area `clip`, and above the dots when there is no room below.
pub fn hint_place(r: Rect, size: Vec2, clip: Rect) -> Rect {
    let mut at = Rect::from_min_size(Pos2::new(r.left(), r.bottom() + 10.0), size).expand(3.0);
    if at.bottom() > clip.bottom() - 4.0 { at = at.translate(Vec2::new(0.0, (r.top() - GAP - 12.0 - at.height()) - at.top())); }
    if at.right() > clip.right() - 4.0 { at = at.translate(Vec2::new(clip.right() - 4.0 - at.right(), 0.0)); }
    if at.left() < clip.left() + 4.0 { at = at.translate(Vec2::new(clip.left() + 4.0 - at.left(), 0.0)); }
    at
}

impl App {
    /// Whether the selection can be lined up: two or more pieces, or one group of two or more shapes.
    fn dots_ok(&self) -> bool {
        let u = self.ed.sel_units();
        u.len() >= 2 || u.first().is_some_and(|g| g.len() >= 2)
    }
    /// Shows the dots (or hides them, when they show already).
    pub(super) fn open_align_dots(&mut self) {
        if self.align_dots.is_some() { self.align_dots = None; return; }
        if !self.dots_ok() { self.message = Some("Select two or more shapes to line up first (Shift-click to add shapes to the selection).".into()); return; }
        self.pick(Tool::Select, None);
        self.align_dots = Some(false);
    }
    /// Esc closes the dots. True if they were showing.
    pub(super) fn align_dots_esc(&mut self) -> bool { self.align_dots.take().is_some() }
    /// The dots on screen now, or none when they are not showing.
    fn dots_now(&self, to: &dyn Fn(Pt) -> Pos2) -> Vec<Dot> {
        let Some(keyed) = self.align_dots else { return vec![] };
        if self.tool != Tool::Select || !self.dots_ok() { return vec![]; }
        self.ed.align_box(keyed).map(|b| dots_for(b, to)).unwrap_or_default()
    }
    fn align_dot_at(dots: &[Dot], q: Option<Pos2>) -> Option<Dot> {
        let q = q?;
        dots.iter().filter(|d| (d.at - q).length() < NEAR).min_by(|a, b| (a.at - q).length().total_cmp(&(b.at - q).length())).copied()
    }

    /// The mouse while the dots show. True when it was used here (a dot was clicked or pressed, or a selected shape
    /// was clicked to line up with); false lets the design handle it as usual.
    pub(super) fn align_dots_input(&mut self, ui: &egui::Ui, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, _from: &dyn Fn(Pos2) -> Pt) -> bool {
        let Some(keyed) = self.align_dots else { self.align_spots.clear(); return false };
        if self.tool != Tool::Select || !self.dots_ok() { self.align_dots = None; return false; }
        let dots = self.dots_now(to);
        self.align_spots = dots.clone();
        let hover = Self::align_dot_at(&dots, resp.hover_pos());
        if hover.is_some() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        let left = egui::PointerButton::Primary;
        if resp.clicked_by(left) {
            if let Some(d) = hover { self.ed.align_with(d.across, d.up, keyed); return true; }
            // A click on one of the selected shapes: the others line up with it from now on.
            if let Some(i) = self.ed.hit(self.mouse, (6.0 / self.zoom) as f64).filter(|i| self.ed.sel.contains(i)) {
                if self.ed.sel_units().len() >= 2 && self.ed.make_align_key(i) { self.align_dots = Some(true); }
                return true;
            }
            // Anywhere else: the dots close and the click does what it always does.
            self.align_dots = None;
            return false;
        }
        // A drag that starts on a dot does nothing; other drags (moving the shapes) work as usual.
        self.drag.is_none() && Self::align_dot_at(&dots, ui.input(|i| i.pointer.press_origin())).is_some()
    }

    /// The dots, the box they belong to, and, while the pointer is on a dot, where each shape would go.
    pub(super) fn align_dots_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        let Some(keyed) = self.align_dots else { return };
        let dots = self.dots_now(to);
        let Some(b) = self.ed.align_box(keyed).filter(|_| !dots.is_empty()) else { return };
        let r = Rect::from_two_pos(to((b[0], b[1])), to((b[2], b[3])));
        let light = self.light();
        let line = if light { Color32::from_gray(60) } else { Color32::from_gray(210) };
        if keyed { pa.rect_stroke(r.expand(3.0), CornerRadius::ZERO, Stroke::new(2.0, icons::ACCENT), StrokeKind::Middle); }
        else { pa.add(egui::Shape::dashed_line(&[r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()], Stroke::new(1.0, line), 5.0, 4.0)); }
        let hover = Self::align_dot_at(&dots, pa.ctx().pointer_hover_pos());
        if let Some(d) = hover {
            // The line they will line up on, then each shape where it would land.
            let st = Stroke::new(1.0, icons::ACCENT);
            if let Some(t) = d.across { let x = r.left() + r.width() * t as f32; pa.line_segment([Pos2::new(x, r.top() - GAP), Pos2::new(x, r.bottom() + GAP)], st); }
            if let Some(t) = d.up { let y = r.bottom() - r.height() * t as f32; pa.line_segment([Pos2::new(r.left() - GAP, y), Pos2::new(r.right() + GAP, y)], st); }
            let ghost = Stroke::new(1.5, icons::ACCENT.gamma_multiply(0.7));
            let mut budget = 200_000usize;
            for (u, dx, dy) in self.ed.align_moves(d.across, d.up, keyed) {
                for i in u {
                    let o = &self.ed.doc.objs[i];
                    if o.locked { continue; }
                    for p in o.outlines() {
                        if p.pts.len() > budget { return; }
                        budget -= p.pts.len();
                        let v: Vec<Pos2> = p.pts.iter().map(|q| to((q.0 + dx, q.1 + dy))).collect();
                        pa.add(if p.closed { egui::Shape::closed_line(v, ghost) } else { egui::Shape::line(v, ghost) });
                    }
                }
            }
        }
        for d in &dots {
            let on = hover == Some(*d);
            pa.circle_filled(d.at, if on { 8.0 } else { 6.0 }, if on { icons::ACCENT } else { Color32::from_gray(35) });
            pa.circle_stroke(d.at, if on { 8.0 } else { 6.0 }, Stroke::new(1.5, Color32::WHITE));
        }
        let hint = if keyed { "Click a dot to line up with the orange shape. Esc when done." } else { "Click a dot to line them up. Click a selected shape to line up with it. Esc when done." };
        let g = pa.layout_no_wrap(hint.into(), egui::FontId::proportional(12.0), Color32::WHITE);
        let at = hint_place(r, g.size(), pa.clip_rect());
        pa.rect_filled(at, 3.0, Color32::from_black_alpha(190));
        pa.galley(at.min + Vec2::splat(3.0), g, Color32::WHITE);
    }
}
