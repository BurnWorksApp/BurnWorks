//! The Pictures list under Cuts / Layers, shown when two or more pictures are on the bed: like a picture editor's
//! layers list. Each row selects its picture, moves it up or down the stack (which picture is drawn on top), fades
//! it (See-through, only on screen) and locks it, so shapes can be drawn and traced over a stack of pictures.

use super::*;

impl App {
    pub(super) fn pictures_list(&mut self, ui: &mut egui::Ui) {
        let pics: Vec<usize> = (0..self.ed.doc.objs.len()).filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Image { .. })).collect();
        if pics.len() < 2 { return; }
        ui.separator();
        egui::CollapsingHeader::new(format!("Pictures ({})", pics.len())).id_salt("pictures-list").default_open(true).show(ui, |ui| {
            ui.weak("Top of the list is drawn on top. See-through only changes the screen; a picture with Show off is hidden and not burned.");
            // Top of the stack first, as in a picture editor.
            for (row, &i) in pics.iter().rev().enumerate() {
                let o = &self.ed.doc.objs[i];
                let b = o.bounds();
                let (layer, locked, see, hide) = (o.layer, o.locked, o.opts.see_through, o.opts.hide);
                let label = if o.opts.name.is_empty() { format!("Picture {}", pics.len() - row) } else { o.opts.name.chars().take(28).collect() };
                // A small picture of the picture, so each row is easy to tell apart (same texture as the design uses).
                let thumb = if let Kind::Image { w, h, px, .. } = &o.kind { let (w, h, px) = (*w, *h, px.clone()); Some((self.texture(ui.ctx(), w, h, &px), w as f32 / h.max(1) as f32)) } else { None };
                let picked = self.ed.sel.contains(&i);
                ui.push_id(("pic", i), |ui| { ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 14.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 2.0, layer_color(layer));
                    if let Some((id, ratio)) = thumb {
                        let size = if ratio >= 1.0 { egui::vec2(32.0, 32.0 / ratio) } else { egui::vec2(32.0 * ratio, 32.0) };
                        ui.add(egui::Image::new((id, size)).bg_fill(Color32::WHITE));
                    }
                    let name = format!("{label}  {} × {}", units::len_text(b[2] - b[0]), units::len_text(b[3] - b[1]));
                    if ui.selectable_label(picked, name).on_hover_text("Select this picture (Shift or Ctrl: add it to the selection)").clicked() {
                        let more = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
                        self.ed.select(i, more);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if ui.add_enabled(row > 0, egui::Button::new("Up").small()).on_hover_text("Up: draw this picture above the next one").clicked() { self.ed.swap_picture(i, true); }
                    if ui.add_enabled(row + 1 < pics.len(), egui::Button::new("Down").small()).on_hover_text("Down: draw this picture below the next one").clicked() { self.ed.swap_picture(i, false); }
                    let mut show = !hide;
                    if ui.checkbox(&mut show, "Show").on_hover_text("Off: the picture is hidden on the design and is NOT burned, so you can see and trace the pictures under it. Turn it back on to burn it.").changed() {
                        self.ed.keep(); self.ed.doc.objs[i].opts.hide = !show; self.ed.changed = true;
                        if !show { self.ed.sel.retain(|&s| s != i); }
                    }
                    let mut lk = locked;
                    if ui.checkbox(&mut lk, "Lock").on_hover_text("A locked picture cannot be moved or changed by accident while you draw or trace over it.").changed() {
                        self.ed.keep(); self.ed.doc.objs[i].locked = lk; self.ed.changed = true;
                    }
                    let mut v = see;
                    let r = ui.add(egui::Slider::new(&mut v, 0.0..=90.0).step_by(5.0).suffix("%").show_value(true).text("See-through")).on_hover_text("See-through: fades the picture on the design so lines over it are easy to see. Does not change the burn.");
                    if v != see {
                        if !r.dragged() || r.drag_started() { self.ed.keep(); }
                        self.ed.doc.objs[i].opts.see_through = v; self.ed.changed = true;
                    }
                }); });
            }
        });
    }
}
