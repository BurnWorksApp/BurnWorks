//! Measure lines kept on pictures. A Measure line that starts on a picture is kept on it, in the picture's own
//! pixels, so it moves, turns and resizes with the picture and always shows its length on the bed: resize the
//! picture until a measure reads the size it should be, or type that size and press Scale picture to match.

use super::*;

impl App {
    /// The topmost shown picture under `p`, and `p` in its pixels.
    fn picture_for_measure(&self, p: Pt) -> Option<(usize, (f64, f64))> {
        (0..self.ed.doc.objs.len()).rev().find_map(|i| {
            let o = &self.ed.doc.objs[i];
            let Kind::Image { w, h, .. } = &o.kind else { return None };
            if o.opts.hide || self.ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { return None; }
            crate::picsel::to_pixels(&o.at, *w, *h, p).filter(|q| q.0 >= 0.0 && q.1 >= 0.0 && q.0 <= *w as f64 && q.1 <= *h as f64).map(|q| (i, q))
        })
    }

    /// A finished Measure line: if it starts on a picture it is kept on that picture (Ctrl+Z takes it off again).
    pub(super) fn finish_measure(&mut self) {
        let Some((a, b)) = self.measure else { return };
        if (a.0 - b.0).hypot(a.1 - b.1) < 1e-6 { return; }
        let Some((i, qa)) = self.picture_for_measure(a) else { return };
        let o = &self.ed.doc.objs[i];
        let Kind::Image { w, h, .. } = &o.kind else { return };
        let Some(qb) = crate::picsel::to_pixels(&o.at, *w, *h, b) else { return };
        if o.opts.measures.len() >= crate::doc::MAX_MEASURES { self.message = Some(format!("A picture keeps at most {} measures.\nHow to fix it: Clear measures for this picture in Cuts / Layers > Pictures, then measure again.", crate::doc::MAX_MEASURES)); return; }
        self.ed.keep();
        self.ed.doc.objs[i].opts.measures.push([qa.0, qa.1, qb.0, qb.1]);
        self.ed.changed = true;
        self.measure = None;
    }

    /// Measure line `k` of picture `i`, as its two ends on the bed.
    pub(super) fn measure_ends(&self, i: usize, k: usize) -> Option<(Pt, Pt)> {
        let o = self.ed.doc.objs.get(i)?;
        let Kind::Image { w, h, .. } = &o.kind else { return None };
        let q = o.opts.measures.get(k)?;
        Some((crate::picsel::pixel_to_bed(&o.at, *w, *h, (q[0], q[1])), crate::picsel::pixel_to_bed(&o.at, *w, *h, (q[2], q[3]))))
    }

    /// Scales the selection about its middle so the last measure on picture `i` is `real` mm long.
    pub(super) fn scale_to_measure(&mut self, i: usize, real: f64) -> Result<(), String> {
        let n = self.ed.doc.objs.get(i).map_or(0, |o| o.opts.measures.len());
        let Some((a, b)) = n.checked_sub(1).and_then(|k| self.measure_ends(i, k)) else { return Err("This picture has no measure.\nHow to fix it: with the Measure tool, drag (or click two points) across something on the picture whose real size you know.".into()) };
        let now = (a.0 - b.0).hypot(a.1 - b.1);
        if !(real.is_finite() && real > 0.0) || now < 1e-9 { return Err("Type the real length (more than 0).".into()); }
        if self.ed.doc.objs[i].locked { return Err("The picture is locked.\nHow to fix it: Arrange > Unlock Selected Shapes, then try again.".into()); }
        if !self.ed.sel.contains(&i) { self.ed.sel = vec![i]; }
        let k = real / now;
        let Some(bb) = self.ed.bounds() else { return Ok(()) };
        let (cx, cy) = ((bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0);
        self.ed.keep();
        self.ed.transform(&[k, 0.0, 0.0, k, cx - k * cx, cy - k * cy]);
        self.ed.changed = true;
        Ok(())
    }

    /// The selected picture with measures, if one is selected.
    fn measured_pick(&self) -> Option<usize> {
        self.ed.sel.iter().copied().find(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Image { .. }) && !self.ed.doc.objs[i].opts.measures.is_empty())
    }

    /// The Measure tool's options in the Numbers bar.
    pub(super) fn measure_bar(&mut self, ui: &mut egui::Ui) {
        ui.weak("Drag, or click two points. A measure started on a picture stays on it and resizes with it.");
        let Some(i) = self.measured_pick() else { return };
        let k = self.ed.doc.objs[i].opts.measures.len() - 1;
        if let Some((a, b)) = self.measure_ends(i, k) { ui.label(format!("Last measure: {}", units::len_text((a.0 - b.0).hypot(a.1 - b.1)))); }
        ui.label("Real length");
        crate::ui::feel::num(ui, egui::DragValue::new(&mut self.measure_real).range(0.01..=10000.0).speed(0.1).len_unit()).on_hover_text("What the last measure on the selected picture should read");
        if ui.button("Scale picture to match").on_hover_text("Resizes the selected picture (and anything else selected) so its last measure is the real length. Ctrl+Z undoes it.").clicked() {
            if let Err(e) = self.scale_to_measure(i, self.measure_real) { self.message = Some(e); }
        }
        if ui.button("Clear measures").on_hover_text("Takes the measure lines off the selected picture").clicked() { self.ed.keep(); self.ed.doc.objs[i].opts.measures.clear(); self.ed.changed = true; }
    }

    /// Measure lines kept on shown pictures, with their length on the bed.
    pub(super) fn picture_measures_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        for (i, o) in self.ed.doc.objs.iter().enumerate() {
            if o.opts.measures.is_empty() || o.opts.hide || self.ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { continue; }
            for k in 0..o.opts.measures.len() {
                let Some((a, b)) = self.measure_ends(i, k) else { continue };
                let (sa, sb) = (to(a), to(b));
                pa.line_segment([sa, sb], Stroke::new(3.0, Color32::BLACK));
                pa.line_segment([sa, sb], Stroke::new(1.5, icons::ACCENT));
                for e in [sa, sb] { pa.circle_filled(e, 3.0, icons::ACCENT); }
                let mid = sa + (sb - sa) * 0.5 + Vec2::new(6.0, -6.0);
                let txt = units::len_text((a.0 - b.0).hypot(a.1 - b.1));
                let g = pa.layout_no_wrap(txt, FontId::proportional(13.0), Color32::WHITE);
                pa.rect_filled(Rect::from_min_size(mid - Vec2::new(2.0, g.size().y + 1.0), g.size() + Vec2::new(4.0, 2.0)), 3.0, Color32::from_black_alpha(170));
                pa.galley(mid - Vec2::new(0.0, g.size().y), g, Color32::WHITE);
            }
        }
    }
}
