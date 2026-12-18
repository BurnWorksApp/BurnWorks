//! The question after importing a project file with a layer that fills and then outlines: one layer with an
//! outline sub-layer (A), or two layers with each shape grouped with its copy (B). The import itself is already
//! done the A way; choosing B changes it. "Always use this" saves the answer (Edit > Settings > Import), and then
//! the question is not asked again.

use super::*;
use crate::project_import::{self, Both};

pub struct Ask {
    /// The layers (BurnWorks number, name for the text).
    pub layers: Vec<(usize, String)>,
    pub two: bool,
    pub always: bool,
}

impl App {
    /// After a project file is read: the saved way, or the question (the design already has the A way).
    pub(super) fn project_both(&mut self) -> Option<Both> {
        match self.prefs.fill_line_import { 1 => Some(Both::SubLayer), 2 => Some(Both::TwoLayers), _ => None }
    }

    /// Asks when layers came in that fill and then outline and nothing is saved; else adds the note on how they came in.
    pub(super) fn after_project_import(&mut self, layers: Vec<(usize, String)>, both: Option<Both>, notes: &mut Vec<String>) {
        if layers.is_empty() { return; }
        match both {
            Some(b) => notes.push(project_import::both_note(b, &layers.iter().map(|l| l.1.clone()).collect::<Vec<_>>())),
            None => self.import_ask = Some(Ask { layers, two: false, always: false }),
        }
    }

    /// Carries out the answer: B moves each outline from the sub-layer to a copy on a new layer.
    pub(super) fn import_answer(&mut self, a: &Ask) {
        if a.two {
            let mut full = vec![];
            let before = self.ed.doc.objs.len();
            for (l, name) in &a.layers { if project_import::outline_copies(&mut self.ed, *l).is_none() { full.push(name.clone()); } }
            // What was just imported is selected: its copies join it, so moving it right away moves them too.
            if !self.ed.sel.is_empty() { self.ed.sel.extend(before..self.ed.doc.objs.len()); }
            if !full.is_empty() { self.message = Some(format!("No layer was free for the outlines of layer {}, so they burn from a Line sub-layer instead.\n\nHow to fix it: nothing to do; or free a layer and import again.", full.join(", "))); }
        }
        if a.always { self.prefs.fill_line_import = if a.two { 2 } else { 1 }; panels::save_json("settings.json", &self.prefs); }
    }

    pub(super) fn import_ask_window(&mut self, ctx: &egui::Context) {
        let Some(mut a) = self.import_ask.take() else { return };
        let mut ok = false;
        egui::Modal::new(egui::Id::unique("import-ask")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("Fill, then outline");
            let names: Vec<String> = a.layers.iter().map(|l| l.1.clone()).collect();
            ui.label(format!("Layer {} in this file fills its shapes and then burns their outlines. How should BurnWorks bring it in?", names.join(", ")));
            ui.add_space(4.0);
            ui.radio_value(&mut a.two, false, RichText::new("One layer with an outline sub-layer (recommended)").strong());
            ui.weak("    Each shape stays single. The outline burns right after the fill, at the same settings; change it in the layer's settings.");
            ui.radio_value(&mut a.two, true, RichText::new("Two layers").strong());
            ui.weak("    A copy of each shape goes on a new Line layer that burns after the fill. Each shape is grouped with its copy, so one click moves both.");
            ui.add_space(4.0);
            ui.checkbox(&mut a.always, "Always use this and don't ask again").on_hover_text("Change it any time in Edit > Settings > Import.");
            ui.add_space(4.0);
            if ui.add(egui::Button::new(RichText::new("OK").strong()).min_size(Vec2::new(90.0, 26.0))).clicked() { ok = true; }
        });
        if ok { self.import_answer(&a); } else { self.import_ask = Some(a); }
    }
}
