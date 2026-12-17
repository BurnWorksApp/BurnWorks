//! The Pictures list under Cuts / Layers, shown when two or more pictures are on the bed: like a picture editor's
//! layers list. Each row selects its picture, moves it up or down the stack (which picture is drawn on top), fades
//! it (See-through, only on screen) and locks it, so shapes can be drawn and traced over a stack of pictures.

use super::*;

/// Longest name that can be typed; the list shows the first `SHOWN` letters, the tip shows all of it.
const LONGEST: usize = 60;
const SHOWN: usize = 28;

/// A picture's name while it is being typed in the list.
pub(super) struct Naming { i: usize, px: std::sync::Arc<Vec<u8>>, was: String, text: String, started: bool }

impl App {
    /// Gives a picture the typed name, as one Undo step. An empty name goes back to "Picture 1", "Picture 2"...
    fn name_picture(&mut self, n: Naming) {
        let name: String = n.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if n.text == n.was || name == n.was { return; }
        self.ed.keep();
        self.ed.doc.objs[n.i].opts.name = name.chars().take(LONGEST).collect();
    }

    /// The box a picture's name is typed in: Enter or a click elsewhere keeps the name, Escape leaves it as it was.
    fn name_box(&mut self, ui: &mut egui::Ui, mut n: Naming, hint: &str) {
        let id = egui::Id::unique("picture_name_box");
        let r = ui.add(egui::TextEdit::singleline(&mut n.text).id(id).hint_text(hint).char_limit(LONGEST).desired_width(ui.available_width().min(200.0)));
        if !n.started {
            n.started = true;
            r.request_focus();
            r.scroll_to_me(None);
            // All of the old name is picked, so typing replaces it.
            let mut s = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            s.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(n.text.chars().count()))));
            s.store(ui.ctx(), id);
        // Not `r.has_focus()`: that is also false while another program is in front, and the box should wait then.
        } else if !ui.memory(|m| m.has_focus(id)) {
            if !ui.input(|i| i.key_pressed(egui::Key::Escape)) { self.name_picture(n); }
            return;
        }
        self.pic_name = Some(n);
    }

    pub(super) fn pictures_list(&mut self, ui: &mut egui::Ui) {
        let pics: Vec<usize> = (0..self.ed.doc.objs.len()).filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Image { .. })).collect();
        // A name being typed belongs to one picture: let go of it when that picture is gone or is another one now.
        if self.pic_name.as_ref().is_some_and(|n| pics.len() < 2 || !matches!(self.ed.doc.objs.get(n.i), Some(Obj { kind: Kind::Image { px, .. }, opts, .. }) if std::sync::Arc::ptr_eq(px, &n.px) && opts.name == n.was)) { self.pic_name = None; }
        if pics.len() < 2 { return; }
        ui.separator();
        egui::CollapsingHeader::new(format!("Pictures ({})", pics.len())).id_salt("pictures-list").default_open(true).show(ui, |ui| {
            ui.weak("Top of the list is drawn on top. See-through only changes the screen; a picture with Show off is hidden and not burned.");
            ui.weak("Double-click a name to change it.");
            // Moved after the list is drawn, so every row of this frame is still about the same picture.
            let mut step = None;
            // Top of the stack first, as in a picture editor.
            for (row, &i) in pics.iter().rev().enumerate() {
                let o = &self.ed.doc.objs[i];
                let b = o.bounds();
                let (layer, locked, see, hide) = (o.layer, o.locked, o.opts.see_through, o.opts.hide);
                let full = o.opts.name.clone();
                let plain = format!("Picture {}", pics.len() - row);
                let label = if full.is_empty() { plain.clone() } else if full.chars().count() > SHOWN { full.chars().take(SHOWN - 1).chain(['\u{2026}']).collect() } else { full.clone() };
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
                    if self.pic_name.as_ref().is_some_and(|n| n.i == i) {
                        if let Some(n) = self.pic_name.take() { self.name_box(ui, n, &plain); }
                        return;
                    }
                    let name = format!("{label}  {} × {}", units::len_text(b[2] - b[0]), units::len_text(b[3] - b[1]));
                    let tip = format!("{}Click: select this picture (Shift or Ctrl: add it to the selection). Double-click: give it your own name; the file itself keeps its name.", if full.is_empty() { String::new() } else { format!("{full}\n") });
                    let r = ui.selectable_label(picked, name).on_hover_text(tip);
                    if let (true, Kind::Image { px, .. }) = (r.double_clicked(), &self.ed.doc.objs[i].kind) { self.pic_name = Some(Naming { i, px: px.clone(), text: full.clone(), was: full, started: false }); }
                    if r.clicked() {
                        let more = ui.input(|i| i.modifiers.shift || i.modifiers.ctrl);
                        self.ed.select(i, more);
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(14.0);
                    if ui.add_enabled(row > 0, egui::Button::new("Up").small()).on_hover_text("Up: draw this picture above the next one").clicked() { step = Some((i, true)); }
                    if ui.add_enabled(row + 1 < pics.len(), egui::Button::new("Down").small()).on_hover_text("Down: draw this picture below the next one").clicked() { step = Some((i, false)); }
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
                    let r = crate::ui::feel::slide(ui, egui::Slider::new(&mut v, 0.0..=90.0).step_by(5.0).suffix("%").show_value(true).text("See-through")).on_hover_text("See-through: fades the picture on the design so lines over it are easy to see. Does not change the burn.");
                    if v != see {
                        if !r.dragged() || r.drag_started() { self.ed.keep(); }
                        self.ed.doc.objs[i].opts.see_through = v; self.ed.changed = true;
                    }
                }); });
            }
            if let Some((i, up)) = step { self.ed.swap_picture(i, up); }
        });
    }
}
