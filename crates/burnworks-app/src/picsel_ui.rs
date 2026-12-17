//! Picture selection tools on the canvas: Magic Wand, Lasso and Polygon Lasso, the marching-ants outline, the
//! options in the Numbers bar, and the commands that use a selection (see picsel.rs for the work itself).

use super::*;
use crate::picsel::{self, Combine, Mask};

/// The selection made in one picture, and the tools' settings.
pub struct PicSel {
    /// The picture (shape number) the selection belongs to, and the selection itself.
    pub pic: Option<usize>,
    pub mask: Option<Mask>,
    /// Magic Wand: how different a shade may be (0 to 100), and only touching pixels.
    pub tol: f64,
    pub contiguous: bool,
    /// Lasso being drawn (bed mm), and the corners of a Polygon Lasso so far with how they combine.
    pub drawing: Vec<Pt>,
    pub poly: Vec<Pt>,
    poly_how: Combine,
    /// Magnet Lasso: how far (picture pixels) the line reaches for an edge, and the edge strengths of the picture
    /// it is working on (picture number, which pixels), worked out once.
    pub reach: f64,
    edge: Option<(usize, usize, std::sync::Arc<Vec<f32>>)>,
    /// The selection's edge in pixel units, worked out once per change, for the marching ants.
    rings: Vec<Vec<(f64, f64)>>,
}
impl Default for PicSel {
    fn default() -> Self { PicSel { pic: None, mask: None, tol: 32.0, contiguous: true, drawing: vec![], poly: vec![], poly_how: Combine::Replace, reach: 10.0, edge: None, rings: vec![] } }
}

const NO_PICTURE: &str = "Click on a picture. These tools pick parts of pictures only.\nHow to fix it: import a picture (File > Import), then click on it.";

impl App {
    pub(super) fn picsel_tool(&self) -> bool { matches!(self.tool, Tool::Wand | Tool::BoxSel | Tool::Lasso | Tool::PolyLasso | Tool::Magnet) }

    /// Magnet Lasso: bed point `p` moved onto the strongest edge near it in the picture under it (or the one being
    /// worked on). The picture's edge strengths are worked out the first time and kept while it is unchanged.
    pub(super) fn magnet_point(&mut self, p: Pt) -> Pt {
        let Some(i) = self.picture_under(p).or_else(|| self.picsel_target()) else { return p };
        let o = &self.ed.doc.objs[i];
        let Kind::Image { w, h, px, .. } = &o.kind else { return p };
        let (w, h, at, id) = (*w, *h, o.at, std::sync::Arc::as_ptr(px) as usize);
        if !self.picsel.edge.as_ref().is_some_and(|e| e.0 == i && e.1 == id) { self.picsel.edge = Some((i, id, std::sync::Arc::new(picsel::edges(px, w, h)))); }
        let Some(e) = self.picsel.edge.as_ref().map(|e| e.2.clone()) else { return p };
        let Some(q) = picsel::to_pixels(&at, w, h, p) else { return p };
        picsel::pixel_to_bed(&at, w, h, picsel::snap(&e, w, h, q, self.picsel.reach))
    }

    /// The selection, if it still fits its picture (an undo or a new picture in its place drops it).
    pub(super) fn picsel_live(&self) -> Option<(usize, &Mask)> {
        let (i, m) = (self.picsel.pic?, self.picsel.mask.as_ref()?);
        match self.ed.doc.objs.get(i).map(|o| &o.kind) { Some(Kind::Image { w, h, .. }) if (*w, *h) == (m.w, m.h) => Some((i, m)), _ => None }
    }
    /// The picture the tools work on: the one with a selection, or the one selected.
    pub(super) fn picsel_target(&self) -> Option<usize> { self.picsel_live().map(|x| x.0).or_else(|| self.one_picture()) }
    pub(super) fn picsel_clear(&mut self) { self.picsel.mask = None; self.picsel.rings.clear(); }

    /// The topmost picture on a shown layer under bed point `p` (the current one first).
    fn picture_under(&self, p: Pt) -> Option<usize> {
        let hit = |i: usize| -> bool {
            let o = &self.ed.doc.objs[i];
            let Kind::Image { w, h, .. } = &o.kind else { return false };
            if o.opts.hide || self.ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { return false; }
            picsel::to_pixels(&o.at, *w, *h, p).is_some_and(|q| q.0 >= 0.0 && q.1 >= 0.0 && q.0 < *w as f64 && q.1 < *h as f64)
        };
        if let Some(i) = self.picsel_target().filter(|&i| hit(i)) { return Some(i); }
        (0..self.ed.doc.objs.len()).rev().find(|&i| hit(i))
    }

    /// Puts a new pick into the selection of picture `i`.
    fn picsel_put(&mut self, i: usize, new: Mask, how: Combine) {
        let same = self.picsel_live().is_some_and(|x| x.0 == i);
        let mut m = if same { self.picsel.mask.take().unwrap_or_else(|| Mask::new(new.w, new.h)) } else { Mask::new(new.w, new.h) };
        m.combine(&new, how);
        self.picsel.pic = Some(i);
        self.ed.sel = vec![i];
        if m.is_empty() { self.picsel_clear(); return; }
        self.picsel.rings = picsel::outline(&m, 0.5, 0.0);
        self.picsel.mask = Some(m);
    }

    /// Magic Wand click at bed point `p`. It compares the shades as they look on the design, with Adjust Image's
    /// brightness, contrast, gamma and sharpening applied.
    pub(super) fn wand_at(&mut self, p: Pt, how: Combine) {
        let Some(i) = self.picture_under(p) else { self.message = Some(NO_PICTURE.into()); return };
        let Kind::Image { w, h, px, adj, .. } = &self.ed.doc.objs[i].kind else { return };
        let Some(q) = picsel::to_pixels(&self.ed.doc.objs[i].at, *w, *h, p) else { return };
        let seen = if *adj == Adjust::default() { None } else { crate::export_pdf::adjusted(*w, *h, px, adj) };
        let m = picsel::wand(seen.as_deref().unwrap_or(px), *w, *h, (q.0 as usize, q.1 as usize), self.picsel.tol, self.picsel.contiguous);
        self.picsel_put(i, m, how);
    }

    /// A closed lasso outline (bed mm) on the picture under its first point (or the current one).
    /// Box Select: the box from `a` to `b` (bed millimetres, square to the bed) selects that part of the picture.
    pub(super) fn box_apply(&mut self, a: Pt, b: Pt, how: Combine) {
        if (a.0 - b.0).abs() < 1e-6 || (a.1 - b.1).abs() < 1e-6 { return; }
        self.lasso_apply(&[a, (b.0, a.1), b, (a.0, b.1)], how);
    }
    pub(super) fn lasso_apply(&mut self, pts: &[Pt], how: Combine) {
        if pts.len() < 3 { return; }
        let Some(i) = pts.iter().find_map(|p| self.picture_under(*p)).or_else(|| self.picsel_target()) else { self.message = Some(NO_PICTURE.into()); return };
        let o = &self.ed.doc.objs[i];
        let Kind::Image { w, h, .. } = &o.kind else { return };
        let (w, h) = (*w, *h);
        let Some(poly) = pts.iter().map(|p| picsel::to_pixels(&o.at, w, h, *p)).collect::<Option<Vec<_>>>() else { return };
        let m = picsel::lasso(&poly, w, h);
        if m.is_empty() && how != Combine::Subtract { self.message = Some("The outline does not go round any of the picture.\nHow to fix it: draw round the part of the picture you want.".into()); return; }
        self.picsel_put(i, m, how);
    }

    fn picsel_close_poly(&mut self) {
        let pts = std::mem::take(&mut self.picsel.poly);
        if pts.len() >= 3 { let how = self.picsel.poly_how; self.lasso_apply(&pts, how); }
    }

    /// Erase, keep, invert or outline the selection (the commands in actions.rs).
    pub(super) fn picsel_do(&mut self, a: Act) {
        let Some((i, m)) = self.picsel_live().map(|(i, m)| (i, m.clone())) else { return };
        let r = match a {
            Act::PicErase => picsel::erase_in(&mut self.ed, i, &m).map(|_| self.negative_note(i)),
            Act::PicKeep => picsel::keep_in(&mut self.ed, i, &m).map(|_| { self.picsel_clear(); self.negative_note(i) }),
            Act::PicInvert => { let mut m = m; m.invert(); self.picsel_put(i, m, Combine::Replace); Ok(None) }
            Act::PicOutline => picsel::outline_in(&mut self.ed, i, &m, self.layer).map(|n| Some(format!("Made {n} cut line(s) round the selection, on the current layer, exactly over the picture."))),
            _ => Ok(None),
        };
        match r { Ok(Some(t)) => self.message = Some(t), Ok(None) => {} Err(e) => self.message = Some(e) }
    }
    /// White is never burned, unless the picture's layer burns it as a negative.
    fn negative_note(&self, i: usize) -> Option<String> {
        let l = self.ed.doc.objs.get(i)?.layer;
        self.ed.doc.layers.get(l).filter(|l| l.pic.negative).map(|_| "Done. Note: this picture's layer has Negative on, so white parts burn.\nHow to fix it: turn Negative off in the layer's settings (Cuts / Layers) if the white parts should stay unburned.".into())
    }

    /// Mouse handling while a picture selection tool is on. Returns true when one is.
    pub(super) fn picsel_tools(&mut self, ui: &egui::Ui, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt) -> bool {
        if self.tool != Tool::PolyLasso { self.picsel.poly.clear(); }
        if !matches!(self.tool, Tool::Lasso | Tool::Magnet | Tool::BoxSel) { self.picsel.drawing.clear(); }
        if !self.picsel_tool() { return false; }
        let (shift, alt) = ui.input(|i| (i.modifiers.shift, i.modifiers.alt));
        let how = if shift { Combine::Add } else if alt { Combine::Subtract } else { Combine::Replace };
        let m = self.mouse;
        let left = egui::PointerButton::Primary;
        match self.tool {
            Tool::Wand => if resp.clicked() { self.wand_at(m, how); },
            Tool::Lasso => {
                if resp.drag_started_by(left) { let start = ui.input(|i| i.pointer.press_origin()).map(from).unwrap_or(m); self.picsel.drawing = vec![start]; }
                if resp.dragged_by(left) && !self.picsel.drawing.is_empty() {
                    let far = self.picsel.drawing.last().is_none_or(|q| (to(*q) - to(m)).length() >= 2.0);
                    if far { self.picsel.drawing.push(m); }
                }
                if resp.drag_stopped() { let pts = std::mem::take(&mut self.picsel.drawing); self.lasso_apply(&pts, how); }
                // A plain click with the Lasso drops the selection.
                if resp.clicked() && how == Combine::Replace { self.picsel_clear(); }
            }
            Tool::Magnet => {
                if resp.drag_started_by(left) { let start = ui.input(|i| i.pointer.press_origin()).map(from).unwrap_or(m); let s = self.magnet_point(start); self.picsel.drawing = vec![s]; }
                if resp.dragged_by(left) && !self.picsel.drawing.is_empty() {
                    let s = self.magnet_point(m);
                    let far = self.picsel.drawing.last().is_none_or(|q| (to(*q) - to(s)).length() >= 2.0);
                    if far { self.picsel.drawing.push(s); }
                }
                if resp.drag_stopped() { let pts = std::mem::take(&mut self.picsel.drawing); self.lasso_apply(&pts, how); }
                if resp.clicked() && how == Combine::Replace { self.picsel_clear(); }
            }
            // Box Select: the box from where the drag started to the pointer (drawing = [start, pointer]).
            Tool::BoxSel => {
                if resp.drag_started_by(left) { let start = ui.input(|i| i.pointer.press_origin()).map(from).unwrap_or(m); self.picsel.drawing = vec![start, m]; }
                if resp.dragged_by(left) && self.picsel.drawing.len() == 2 { self.picsel.drawing[1] = m; }
                if resp.drag_stopped() { let d = std::mem::take(&mut self.picsel.drawing); if d.len() == 2 { self.box_apply(d[0], d[1], how); } }
                if resp.clicked() && how == Combine::Replace { self.picsel_clear(); }
            }
            Tool::PolyLasso => {
                if resp.double_clicked() { self.picsel.poly.pop(); self.picsel_close_poly(); }
                else if resp.clicked() {
                    let close = self.picsel.poly.len() >= 3 && (to(self.picsel.poly[0]) - to(m)).length() < 10.0;
                    if close { self.picsel_close_poly(); } else { if self.picsel.poly.is_empty() { self.picsel.poly_how = how; } self.picsel.poly.push(m); }
                }
            }
            _ => {}
        }
        true
    }

    /// Enter closes a Polygon Lasso, Backspace takes back a corner, Delete erases the selection, Ctrl+Shift+I flips
    /// it. Returns true when a key was used.
    pub(super) fn picsel_keys(&mut self, ctx: &egui::Context) -> bool {
        if !self.picsel_tool() { return false; }
        let key = |k: Key| ctx.input(|x| x.key_pressed(k) && !x.modifiers.command && !x.modifiers.alt);
        if self.tool == Tool::PolyLasso && !self.picsel.poly.is_empty() {
            if key(Key::Enter) { self.picsel_close_poly(); return true; }
            if key(Key::Backspace) { self.picsel.poly.pop(); return true; }
        }
        if self.picsel_live().is_some() {
            if key(Key::Delete) || key(Key::Backspace) { self.picsel_do(Act::PicErase); return true; }
            if ctx.input(|x| x.key_pressed(Key::I) && x.modifiers.command && x.modifiers.shift) { self.picsel_do(Act::PicInvert); return true; }
        }
        false
    }

    /// Esc: drops the Polygon Lasso corners, else the selection. Returns true when it did either.
    pub(super) fn picsel_esc(&mut self) -> bool {
        if !self.picsel.poly.is_empty() || !self.picsel.drawing.is_empty() { self.picsel.poly.clear(); self.picsel.drawing.clear(); return true; }
        if self.picsel_live().is_some() { self.picsel_clear(); return true; }
        false
    }

    /// Marching ants round the selection, and the lasso being drawn.
    pub(super) fn picsel_draw(&self, ctx: &egui::Context, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        if let Some((i, m)) = self.picsel_live() {
            let o = &self.ed.doc.objs[i];
            let total: usize = self.picsel.rings.iter().map(|r| r.len()).sum();
            let t = ctx.input(|x| x.time) as f32;
            for r in &self.picsel.rings {
                let mut v: Vec<Pos2> = r.iter().map(|q| to(picsel::pixel_to_bed(&o.at, m.w, m.h, *q))).collect();
                if let Some(&f) = v.first() { v.push(f); }
                pa.add(egui::Shape::line(v.clone(), Stroke::new(1.0, Color32::BLACK)));
                // Very busy edges are drawn plain, so the screen stays quick.
                if total < 60_000 { pa.extend(egui::Shape::dashed_line_with_offset(&v, Stroke::new(1.0, Color32::WHITE), &[4.0], &[4.0], (t * 16.0) % 8.0)); }
            }
            if total < 60_000 { ctx.request_repaint_after(std::time::Duration::from_millis(80)); }
        }
        let st = Stroke::new(1.5, icons::ACCENT);
        if matches!(self.tool, Tool::Lasso | Tool::Magnet) && self.picsel.drawing.len() > 1 { pa.add(egui::Shape::line(self.picsel.drawing.iter().map(|q| to(*q)).collect(), st)); }
        // The Magnet's reach round the pointer, over the picture it works on.
        if self.tool == Tool::Magnet {
            if let Some(o) = self.picsel_target().map(|i| &self.ed.doc.objs[i]) {
                let scale = (o.at[0].hypot(o.at[1]) as f32) * (to((1.0, 0.0)) - to((0.0, 0.0))).length();
                pa.circle_stroke(to(self.mouse), (self.picsel.reach as f32 * scale).max(3.0), Stroke::new(1.0, icons::ACCENT.gamma_multiply(0.7)));
            }
        }
        if self.tool == Tool::BoxSel && self.picsel.drawing.len() == 2 {
            let (a, b) = (self.picsel.drawing[0], self.picsel.drawing[1]);
            let mut v: Vec<Pos2> = [a, (b.0, a.1), b, (a.0, b.1)].iter().map(|q| to(*q)).collect();
            v.push(v[0]);
            pa.add(egui::Shape::line(v, st));
        }
        if self.tool == Tool::PolyLasso && !self.picsel.poly.is_empty() {
            let mut v: Vec<Pos2> = self.picsel.poly.iter().map(|q| to(*q)).collect();
            for p in &v { pa.circle_filled(*p, 3.0, icons::ACCENT); }
            v.push(to(self.mouse));
            pa.add(egui::Shape::line(v, st));
        }
    }

    /// The tools' options and the selection commands, in the Numbers bar.
    pub(super) fn picsel_bar(&mut self, ui: &mut egui::Ui, s: &Snap) {
        if !self.picsel_tool() && self.picsel_live().is_none() { return; }
        icons::divider(ui);
        if self.tool == Tool::Wand {
            ui.label("Tolerance").on_hover_text("How different a shade may be from the one you click and still be picked: 0 only the very same shade, 100 every shade.");
            crate::ui::feel::slide(ui, egui::Slider::new(&mut self.picsel.tol, 0.0..=100.0).integer());
            ui.checkbox(&mut self.picsel.contiguous, "Contiguous").on_hover_text("On: only matching pixels joined to the one you click. Off: every matching pixel in the picture.");
        }
        if self.tool == Tool::Magnet {
            ui.label("Reach").on_hover_text("How far, in picture pixels, the line looks for an edge to snap to (the circle round the pointer). Smaller follows your hand more closely; larger grabs edges from further away.");
            crate::ui::feel::slide(ui, egui::Slider::new(&mut self.picsel.reach, 2.0..=40.0).integer().suffix(" px"));
        }
        if let Some(h) = match self.tool {
            Tool::Wand => Some("Click the picture. Shift adds, Alt takes away. Esc clears."),
            Tool::BoxSel => Some("Drag a box over the picture, then Keep Only Selected Area to trim to it. Shift adds, Alt takes away. Esc clears."),
            Tool::Lasso => Some("Drag round part of the picture. Shift adds, Alt takes away. Esc clears."),
            Tool::Magnet => Some("Drag along an edge: the line snaps to it. Let go to select what it went round. Shift adds, Alt takes away."),
            Tool::PolyLasso => Some("Click corners; click the first one, double-click or press Enter to close. Backspace takes one back. Shift adds, Alt takes away."),
            _ => None,
        } { ui.weak(h); }
        if let Some((_, m)) = self.picsel_live() { let n = m.count(); ui.label(format!("{n} pixel(s) selected")); }
        for (a, short) in [(Act::PicErase, "Erase"), (Act::PicKeep, "Keep only"), (Act::PicInvert, "Invert"), (Act::PicOutline, "To cut line")] {
            let on = self.can(a, s);
            let tip = self.tip(a, s, true);
            let r = ui.add_enabled(on, egui::Button::new(short));
            self.spot(help::Spot::Act(a), r.rect);
            if r.contains_pointer() { self.hovered = Some(a); }
            let r = if on { r.on_hover_text(tip) } else { r.on_disabled_hover_text(tip) };
            if r.clicked() { self.run(a, s); }
        }
    }
}
