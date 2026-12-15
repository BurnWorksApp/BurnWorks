//! File > Export > PDF and PNG: a small window for the page area (and, for PNG, the resolution and background),
//! then Windows' Save window. The files themselves are made in export_pdf.rs and export_png.rs.

use super::*;
use crate::{export_pdf, export_png};

/// The export window's settings (kept while BurnWorks runs).
pub struct ExportWin {
    /// Which export the window is open for (Do::Pdf or Do::PngDesign); None when closed.
    pub open: Option<Do>,
    /// The whole bed instead of the design's box.
    pub on_bed: bool,
    pub margin: f64,
    pub dpi: f64,
    pub transparent: bool,
    /// The bed size when the window was opened (mm).
    pub bed: (f64, f64),
}
impl Default for ExportWin {
    fn default() -> Self { ExportWin { open: None, on_bed: false, margin: 2.0, dpi: 300.0, transparent: false, bed: (400.0, 400.0) } }
}

impl App {
    pub(super) fn open_export(&mut self, what: Do, bed: (f64, f64)) {
        self.export.open = Some(what);
        self.export.bed = bed;
    }

    /// The page area chosen in the window, in bed mm.
    fn export_area(&self) -> Result<[f64; 4], String> {
        export_pdf::area(&self.ed.doc, self.export.on_bed.then_some(self.export.bed), self.export.margin)
    }

    /// Makes and saves the PDF or PNG with the window's settings.
    pub(super) fn export_file(&self, what: Do, p: &FsPath) -> Result<(), String> {
        let a = self.export_area()?;
        let c = |i: usize| { let c = layer_color(i); (c.r(), c.g(), c.b()) };
        let data = if what == Do::Pdf { export_pdf::pdf(&self.ed.doc, a, c) } else { export_png::png(&self.ed.doc, a, self.export.dpi, self.export.transparent, c)? };
        files::write(p, &data)
    }

    pub(super) fn export_window(&mut self, ctx: &egui::Context) {
        let Some(what) = self.export.open else { return };
        let png = what == Do::PngDesign;
        let (mut keep, mut go) = (true, false);
        egui::Modal::new(egui::Id::unique("export-win")).show(ctx, |ui| {
            ui.set_max_width(440.0);
            ui.heading(if png { "Export PNG picture" } else { "Export PDF" });
            ui.label(if png { "A picture of the design in its layer colours, at the resolution you choose. Good for sharing, printing or a product photo mock-up." }
                else { "A PDF at true size: shapes stay sharp lines in their layer colours, filled where the layer fills, with your pictures. Opens in any PDF viewer, and prints at 100% scale." });
            ui.add_space(4.0);
            let e = &mut self.export;
            ui.label(RichText::new(if png { "Area" } else { "Page size" }).strong());
            ui.horizontal(|ui| {
                ui.radio_value(&mut e.on_bed, false, "Fit the design, with a margin of").on_hover_text("Just the design, with a little space round it.");
                crate::ui::feel::num_on(ui, !e.on_bed, egui::DragValue::new(&mut e.margin).range(0.0..=100.0).speed(0.1).max_decimals(2).suffix(" mm"));
            });
            ui.radio_value(&mut e.on_bed, true, format!("The whole bed ({} x {} mm)", e.bed.0.round(), e.bed.1.round())).on_hover_text("Shapes stay where they are on the bed, so the file lines up with your laser's bed.");
            if png {
                ui.add_space(4.0);
                ui.label(RichText::new("Resolution").strong());
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("export-dpi").selected_text(format!("{} DPI", e.dpi.round())).show_ui(ui, |ui| {
                        for d in export_png::DPIS { ui.selectable_value(&mut e.dpi, d as f64, format!("{d} DPI{}", match d { 96 => " (screen)", 300 => " (print)", _ => "" })); }
                    }).response.on_hover_text("Dots per inch: more makes a sharper but bigger picture. 300 is good for printing.");
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut e.dpi).range(10.0..=10000.0).speed(1.0).max_decimals(0).suffix(" DPI")).on_hover_text("Or type your own.");
                });
                ui.horizontal(|ui| {
                    ui.label("Background");
                    ui.radio_value(&mut e.transparent, false, "White");
                    ui.radio_value(&mut e.transparent, true, "See-through").on_hover_text("Transparent: only the design has colour.");
                });
            }
            ui.add_space(4.0);
            let a = self.export_area();
            let ok = match (&a, png) {
                (Err(m), _) => { ui.colored_label(Color32::from_rgb(230, 120, 60), m); false }
                (Ok(a), false) => { ui.weak(format!("Page: {:.1} x {:.1} mm.", a[2] - a[0], a[3] - a[1])); true }
                (Ok(a), true) => match export_png::check(*a, self.export.dpi) {
                    Ok((w, h)) => { ui.weak(format!("Picture: {w} x {h} pixels ({:.1} megapixels).", (w * h) as f64 / 1e6)); true }
                    Err(m) => { ui.colored_label(Color32::from_rgb(230, 120, 60), m); false }
                },
            };
            ui.weak("Every layer is included, as in the SVG and DXF exports.");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(ok, egui::Button::new("Choose where to save…")).clicked() { go = true; }
                if ui.button("Cancel").clicked() { keep = false; }
            });
        });
        if go { self.export.open = None; self.browse(what, None); } else if !keep { self.export.open = None; }
    }
}
