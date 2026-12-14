//! Everyday handling: small up/down arrows beside number boxes, box selection that depends on which way you drag,
//! the right-click menu on the design, clicking a layer to select its shapes, layer settings remembered for next
//! time, and the design area's colours for the Light and Dark themes.

use super::*;

/// Up and down arrows beside a number box. Returns how many steps to add (+1 or -1; Shift ten times as many,
/// Ctrl a tenth) and whether this press just began (so one press, even held down, is one undo step). Holding an
/// arrow repeats after a short wait.
pub fn arrows(ui: &mut egui::Ui, tip: &str) -> Option<(f64, bool)> {
    let h = ui.spacing().interact_size.y.max(16.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(13.0, h), Sense::click_and_drag());
    let mid = r.center().y;
    let hover = resp.hover_pos();
    let vis = ui.visuals();
    for up in [true, false] {
        let half = if up { Rect::from_min_max(r.min, Pos2::new(r.right(), mid)) } else { Rect::from_min_max(Pos2::new(r.left(), mid), r.max) };
        let hot = hover.is_some_and(|p| half.contains(p));
        if hot { ui.painter().rect_filled(half.shrink(0.5), CornerRadius::same(2), vis.widgets.hovered.weak_bg_fill); }
        let col = if hot { vis.strong_text_color() } else { vis.text_color() };
        let c = half.center();
        let (w, t) = (4.0, 2.4);
        let pts = if up { vec![c + Vec2::new(-w, t), c + Vec2::new(w, t), c + Vec2::new(0.0, -t)] } else { vec![c + Vec2::new(-w, -t), c + Vec2::new(0.0, t), c + Vec2::new(w, -t)] };
        ui.painter().add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    }
    let id = resp.id;
    // Screen readers (and the tests) know the arrows by what they do.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let down = resp.is_pointer_button_down_on();
    let resp = resp.on_hover_text(format!("{tip}\nClick or hold. Shift: ten times as much. Ctrl: a tenth."));
    if !down { ui.data_mut(|d| d.remove::<f64>(id)); return None; }
    let p = resp.interact_pointer_pos()?;
    let (now, m) = ui.input(|i| (i.time, i.modifiers));
    let next: Option<f64> = ui.data(|d| d.get_temp(id));
    ui.ctx().request_repaint();
    let first = next.is_none();
    if !first && next.is_some_and(|t| now < t) { return None; }
    ui.data_mut(|d| d.insert_temp(id, now + if first { 0.45 } else { 0.07 }));
    let k = if m.shift { 10.0 } else if m.ctrl || m.command { 0.1 } else { 1.0 };
    Some((if p.y < mid { k } else { -k }, first))
}

/// A number box with arrows. `step` is one arrow click. Returns true when the value changed.
pub fn spin(ui: &mut egui::Ui, v: &mut f64, step: f64, lo: f64, hi: f64, tip: &str) -> bool {
    let r = ui.add(egui::DragValue::new(v).range(lo..=hi).speed(step * 0.2).max_decimals(2)).on_hover_text(tip);
    let mut ch = r.changed();
    if let Some((d, _)) = arrows(ui, tip) { *v = (*v + d * step).clamp(lo, hi); ch = true; }
    ch
}

/// One arrow click of speed: 1 mm/s, or 100 mm/min.
pub fn speed_step() -> f64 { if units::per_sec() { SPEED_STEP_SEC } else { SPEED_STEP_MIN } }

/// A layer speed (stored in mm/min) shown in the chosen unit, with arrows. Never below 1 or above 60000 mm/min.
pub fn speed_spin(ui: &mut egui::Ui, v: &mut f64) -> bool {
    let (lo, hi) = (1.0, 60000.0);
    let tip = if units::per_sec() { "Speed in mm/s. Drag, type, or use the arrows." } else { "Speed in mm/min. Drag, type, or use the arrows." };
    let mut ch = if units::per_sec() {
        let mut s = *v / 60.0;
        let r = ui.add(egui::DragValue::new(&mut s).range(lo / 60.0..=hi / 60.0).speed(0.2).max_decimals(1)).on_hover_text(tip);
        if r.changed() { *v = (s * 60.0).clamp(lo, hi); }
        r.changed()
    } else { ui.add(egui::DragValue::new(v).range(lo..=hi).speed(10.0).max_decimals(0)).on_hover_text(tip).changed() };
    if let Some((d, _)) = arrows(ui, "Faster or slower") { *v = (*v + d * speed_step()).clamp(lo, hi); ch = true; }
    ch
}

/// A layer's maximum power in %, with arrows (1% a click). Never above 100%; the minimum power follows it down.
pub fn power_spin(ui: &mut egui::Ui, l: &mut Layer) -> bool {
    let mut p = l.power.percent();
    let ch = spin(ui, &mut p, 1.0, 0.0, 100.0, "Power %. Never above 100%.");
    if ch { l.power = Power::saturating(p); if l.min_power.percent() > l.power.percent() { l.min_power = l.power; } }
    ch
}

/// Does the line from `a` to `b` pass through the box q = [left, bottom, right, top]?
pub fn seg_in_box(a: Pt, b: Pt, q: [f64; 4]) -> bool {
    let inside = |p: Pt| p.0 >= q[0] && p.0 <= q[2] && p.1 >= q[1] && p.1 <= q[3];
    if inside(a) || inside(b) { return true; }
    // Clip the line against each side of the box (Liang-Barsky).
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, qq) in [(-dx, a.0 - q[0]), (dx, q[2] - a.0), (-dy, a.1 - q[1]), (dy, q[3] - a.1)] {
        if p.abs() < 1e-12 { if qq < 0.0 { return false; } continue; }
        let t = qq / p;
        if p < 0.0 { t0 = t0.max(t); } else { t1 = t1.min(t); }
        if t0 > t1 { return false; }
    }
    true
}

/// The shapes a dragged box picks. Dragged to the right: only shapes wholly inside the box. Dragged to the left:
/// every shape any part of which is inside it. Shapes on hidden layers are never picked.
pub fn box_pick(ed: &Editor, q: [f64; 4], crossing: bool) -> Vec<usize> {
    (0..ed.doc.objs.len()).filter(|&i| {
        let o = &ed.doc.objs[i];
        if ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { return false; }
        let b = o.bounds();
        if !crossing { return b[0] >= q[0] && b[1] >= q[1] && b[2] <= q[2] && b[3] <= q[3]; }
        if b[2] < q[0] || b[0] > q[2] || b[3] < q[1] || b[1] > q[3] { return false; }
        if matches!(o.kind, Kind::Image { .. }) { return true; }
        o.outlines().iter().any(|p| {
            let n = p.pts.len();
            if n == 1 { return seg_in_box(p.pts[0], p.pts[0], q); }
            (0..if p.closed { n } else { n.saturating_sub(1) }).any(|k| seg_in_box(p.pts[k], p.pts[(k + 1) % n], q))
        })
    }).collect()
}

/// The design area's colours.
pub struct Ink { pub back: Color32, pub bed: Color32, pub edge: Color32, pub major: Color32, pub minor: Color32, pub ruler: Color32, pub ruler_edge: Color32, pub ruler_ink: Color32, pub sel: Color32, pub boxed: Color32, pub crossing: Color32 }

/// Colours for the Dark (false) or Light (true) theme. `contrast` is Grid Contrast (1 low, 2 medium, 3 high).
pub fn ink(light: bool, contrast: u8) -> Ink {
    let k = [0u8, 0, 14, 32][contrast.min(3) as usize];
    if light {
        Ink { back: Color32::from_rgb(200, 204, 211), bed: Color32::from_rgb(252, 252, 250), edge: Color32::from_rgb(110, 115, 125),
            major: Color32::from_rgb(208 - k, 211 - k, 217 - k), minor: Color32::from_rgb(230 - k, 232 - k, 236 - k),
            ruler: Color32::from_rgb(236, 237, 240), ruler_edge: Color32::from_rgb(175, 179, 187), ruler_ink: Color32::from_rgb(60, 64, 72),
            sel: Color32::from_rgb(25, 25, 30), boxed: Color32::from_rgb(30, 110, 220), crossing: Color32::from_rgb(20, 150, 60) }
    } else {
        Ink { back: Color32::from_rgb(28, 30, 34), bed: Color32::from_rgb(46, 49, 55), edge: Color32::from_rgb(130, 136, 148),
            major: Color32::from_rgb(74 + k, 78 + k, 86 + k), minor: Color32::from_rgb(56 + k, 59 + k, 66 + k),
            ruler: Color32::from_rgb(36, 38, 43), ruler_edge: Color32::from_rgb(80, 84, 92), ruler_ink: Color32::from_rgb(170, 174, 182),
            sel: Color32::WHITE, boxed: Color32::LIGHT_BLUE, crossing: Color32::from_rgb(110, 230, 140) }
    }
}

/// A layer's line colour on the design: on the Light theme a little darker, so pale colours show on white.
pub fn line_color(i: usize, light: bool) -> Color32 {
    let c = layer_color(i);
    if !light { return c; }
    let mut h = egui::ecolor::Hsva::from(c);
    h.v *= 0.78;
    h.into()
}

/// How far an arrow click moves the selection, and how far it changes a speed or a power.
pub const SPEED_STEP_MIN: f64 = 100.0;
pub const SPEED_STEP_SEC: f64 = 60.0;

const SIDE_WIDTH_FILE: &str = "side-width.json";
/// The side panels start this wide until you change it.
pub const SIDE_WIDTH: f32 = 380.0;
pub fn load_side_width() -> f32 { panels::load_json::<f32>(SIDE_WIDTH_FILE) }
/// A saved width is used if it is sensible (a damaged file gives the usual width).
pub fn side_width_or_default(w: f32) -> f32 { if w.is_finite() && (200.0..=1600.0).contains(&w) { w } else { SIDE_WIDTH } }

impl App {
    /// Remembers the side panels' width once the mouse is let go after changing it.
    pub(super) fn keep_side_width(&mut self, w: f32, ctx: &egui::Context) {
        // Only just after a mouse button is let go, so a window made too small to hold the panels changes nothing.
        if !w.is_finite() || w < 200.0 || !ctx.input(|i| i.pointer.any_released()) { return; }
        if (w - side_width_or_default(self.side_width)).abs() > 1.5 { self.side_width = w.round(); panels::save_json(SIDE_WIDTH_FILE, &self.side_width); }
    }
    pub(super) fn light(&self) -> bool { self.prefs.theme == 1 }
    pub(super) fn ink(&self) -> Ink { ink(self.light(), self.prefs.grid_contrast) }

    /// Clicking a layer in Cuts / Layers selects every shape on it (Shift or Ctrl: adds them to, or takes them
    /// from, what is already selected). Shapes on a hidden layer are not selected.
    pub(super) fn select_layer_shapes(&mut self, i: usize, add: bool) {
        if self.ed.doc.hidden.get(i).copied().unwrap_or(false) { if !add { self.ed.sel.clear(); } return; }
        let on: Vec<usize> = (0..self.ed.doc.objs.len()).filter(|&k| self.ed.doc.objs[k].layer == i).collect();
        if !add { self.ed.sel = on; return; }
        if !on.is_empty() && on.iter().all(|k| self.ed.sel.contains(k)) { self.ed.sel.retain(|k| !on.contains(k)); }
        else { for k in on { if !self.ed.sel.contains(&k) { self.ed.sel.push(k); } } }
    }

    /// Settings > Remember layer settings: a layer colour changed by hand starts every later design the same way.
    /// Saved when the mouse is let go, so dragging a number does not write the file at every step.
    pub(super) fn remember_layers(&mut self, before: &[Layer], ctx: &egui::Context) {
        if !self.prefs.remember_layers { return; }
        for (i, b) in before.iter().enumerate().take(BURN_LAYERS) { if self.ed.doc.layers.get(i) != Some(b) && !self.layers_to_keep.contains(&i) { self.layers_to_keep.push(i); } }
        if self.layers_to_keep.is_empty() || ctx.input(|i| i.pointer.any_down()) { return; }
        let mut v = panels::layer_defaults();
        for i in std::mem::take(&mut self.layers_to_keep) { if i < v.len() { v[i] = Some(files::layer_to_json(&self.ed.doc.layers[i])); self.layers_kept += 1; } }
        panels::save_json("layer-defaults.json", &v);
    }

    /// The right-click menu on the design. A right click on a shape that is not selected selects it first.
    pub(super) fn canvas_menu(&mut self, ui: &mut egui::Ui, s: &Snap) {
        use Act::*;
        if self.one_picture().is_some() { self.items(ui, &[TraceImage, AdjustImage], s); ui.separator(); }
        self.items(ui, &[Undo, Redo], s); ui.separator();
        self.items(ui, &[Cut, Copy, Paste, Duplicate, Delete], s); ui.separator();
        self.items(ui, &[Group, Ungroup], s); ui.separator();
        if self.one_picture().is_none() { self.items(ui, &[TraceImage], s); }
        self.items(ui, &[ConvertToPath, BreakApart, Offset, Weld], s); ui.separator();
        self.items(ui, &[FlipH, FlipV, Rot90Cw, Rot90Ccw], s);
        ui.menu_button("Align", |ui| self.items(ui, &[AlignCenters, AlignLeft, AlignRight, AlignTop, AlignBottom, AlignHCenter, AlignVCenter], s));
        ui.menu_button("Arrange", |ui| self.items(ui, &[PushFront, PushForward, PushBackward, PushBack], s));
        ui.menu_button("Move to Layer", |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
            let none = self.ed.sel.is_empty();
            egui::Grid::new("menu-layers").spacing([3.0, 3.0]).show(ui, |ui| {
                for i in 0..BURN_LAYERS {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(26.0, 20.0), if none { Sense::hover() } else { Sense::click() });
                    ui.painter().rect_filled(r, CornerRadius::same(3), if none { layer_color(i).gamma_multiply(0.4) } else { layer_color(i) });
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{i:02}"), FontId::proportional(11.0), Color32::BLACK);
                    if resp.on_hover_text(format!("Move the selected shapes to layer {i:02}")).clicked() { self.layer = i; self.ed.set_layer(i); ui.close(); }
                    if i % 6 == 5 { ui.end_row(); }
                }
            });
        });
        ui.separator();
        self.items(ui, &[Lock, Unlock], s); ui.separator();
        self.items(ui, &[SelectAll, ZoomSelection], s);
    }
}
