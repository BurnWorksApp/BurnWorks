//! 3D Model to Depth Map (File > 3D Model to Depth Map...): an STL model becomes a grey picture for 3D (relief)
//! engraving. Each pixel's shade is how high the model is there, seen from the side you choose: the highest
//! point is white (not burned), the lowest black (burned deepest), and where there is no model it is white.
//! The picture keeps the model's real size. Burn it on a Picture layer in Grayscale mode, several passes for depth.

use crate::doc::Kind;
use eframe::egui;
use std::sync::Arc;

/// Which side the model is looked at from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View { Top, Bottom, Front, Back, Left, Right }
pub const VIEWS: [(View, &str); 6] = [(View::Top, "Top"), (View::Bottom, "Bottom"), (View::Front, "Front"), (View::Back, "Back"), (View::Left, "Left"), (View::Right, "Right")];

/// The longest side of the picture, in pixels.
pub const MAX_PX: usize = 3000;

type Tri = [[f64; 3]; 3];

/// A point of the model turned so the chosen side faces up: (across, up the picture, height toward the viewer).
fn turn(v: View, p: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = p;
    match v {
        View::Top => [x, y, z],
        View::Bottom => [-x, y, -z],
        View::Front => [x, z, -y],
        View::Back => [-x, z, y],
        View::Left => [-y, z, -x],
        View::Right => [y, z, x],
    }
}

/// The depth map: (width, height, shades top row first, mm per pixel). `mm_px` is grown if the picture would be
/// bigger than MAX_PX. `invert`: high is black instead. `levels`: the model's height range is mapped onto
/// 0..=255 (the lowest point of the model black).
pub fn render(tris: &[Tri], v: View, mm_px: f64, invert: bool) -> Result<(usize, usize, Vec<u8>, f64), String> {
    if tris.is_empty() { return Err("The model has no triangles.".into()); }
    let t: Vec<Tri> = tris.iter().map(|tr| [turn(v, tr[0]), turn(v, tr[1]), turn(v, tr[2])]).collect();
    let mut b = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for tr in &t { for p in tr { for k in 0..3 { b[k] = b[k].min(p[k]); b[k + 3] = b[k + 3].max(p[k]); } } }
    let (wmm, hmm, dz) = (b[3] - b[0], b[4] - b[1], b[5] - b[2]);
    if !(wmm > 0.0 && hmm > 0.0) || !wmm.is_finite() || !hmm.is_finite() { return Err("The model is flat from this side. Choose another side to look from.".into()); }
    let mm = mm_px.max(0.01).max(wmm.max(hmm) / MAX_PX as f64);
    let (w, h) = (((wmm / mm).ceil() as usize).max(1), ((hmm / mm).ceil() as usize).max(1));
    let mut zb = vec![f64::NEG_INFINITY; w * h];
    for tr in &t {
        // Pixel centres inside the triangle (seen from above) get its height there; the highest wins.
        let px = |p: [f64; 3]| ((p[0] - b[0]) / mm, (b[4] - p[1]) / mm, p[2]);
        let (a, bb, c) = (px(tr[0]), px(tr[1]), px(tr[2]));
        let area = (bb.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (bb.1 - a.1);
        if area.abs() < 1e-12 { continue; }
        let x0 = (a.0.min(bb.0).min(c.0).floor().max(0.0)) as usize;
        let x1 = (a.0.max(bb.0).max(c.0).ceil().min(w as f64)) as usize;
        let y0 = (a.1.min(bb.1).min(c.1).floor().max(0.0)) as usize;
        let y1 = (a.1.max(bb.1).max(c.1).ceil().min(h as f64)) as usize;
        for y in y0..y1 {
            let py = y as f64 + 0.5;
            for x in x0..x1 {
                let pxx = x as f64 + 0.5;
                let w0 = ((bb.0 - pxx) * (c.1 - py) - (c.0 - pxx) * (bb.1 - py)) / area;
                let w1 = ((c.0 - pxx) * (a.1 - py) - (a.0 - pxx) * (c.1 - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 { continue; }
                let z = w0 * a.2 + w1 * bb.2 + w2 * c.2;
                let k = y * w + x;
                if z > zb[k] { zb[k] = z; }
            }
        }
    }
    let px: Vec<u8> = zb.iter().map(|&z| {
        if z == f64::NEG_INFINITY { return 255; }
        let f = if dz > 1e-12 { ((z - b[2]) / dz).clamp(0.0, 1.0) } else { 1.0 };
        let s = (f * 255.0).round() as u8;
        if invert { 255 - s } else { s }
    }).collect();
    Ok((w, h, px, mm))
}

/// The depth map as a picture for the design.
pub fn picture(w: usize, h: usize, px: Vec<u8>) -> Kind { Kind::Image { w, h, px: Arc::new(px), adj: Default::default(), rgb: None } }

/// The open 3D Model to Depth Map window.
pub struct DepthWin { pub name: String, pub tris: Vec<Tri>, pub view: View, pub mm_px: f64, pub invert: bool, pub made: Option<(usize, usize, Vec<u8>, f64)>, pub tex: Option<egui::TextureHandle>, pub err: Option<String> }

impl DepthWin {
    pub fn new(name: String, tris: Vec<Tri>) -> Self { let mut d = DepthWin { name, tris, view: View::Top, mm_px: 0.1, invert: false, made: None, tex: None, err: None }; d.remake(); d }
    pub fn remake(&mut self) {
        self.tex = None;
        match render(&self.tris, self.view, self.mm_px, self.invert) { Ok(m) => { self.made = Some(m); self.err = None; } Err(e) => { self.made = None; self.err = Some(e); } }
    }
}

impl crate::ui::App {
    /// The 3D Model to Depth Map window: side to look from, detail, preview, and Add to design.
    pub(crate) fn depth_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.depth.take() else { return };
        let (mut open, mut add, mut redo) = (true, false, false);
        egui::Window::new("3D Model to Depth Map").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(format!("Model: {}", d.name));
            ui.horizontal_wrapped(|ui| {
                ui.label("Look from");
                for (v, t) in VIEWS { if ui.radio_value(&mut d.view, v, t).changed() { redo = true; } }
            });
            ui.horizontal(|ui| {
                ui.label("Detail");
                if crate::ui::feel::num(ui, egui::DragValue::new(&mut d.mm_px).range(0.02..=2.0).speed(0.005).suffix(" mm per pixel")).on_hover_text("Smaller is finer. 0.1 mm suits most diode lasers (about 254 dots per inch).").changed() { redo = true; }
            });
            if ui.checkbox(&mut d.invert, "Invert (high parts burned deepest)").on_hover_text("Off: the highest part of the model stays untouched and low parts are burned deeper, so the burn looks like the model. On: the opposite, for a mould.").changed() { redo = true; }
            if let Some(e) = &d.err { ui.colored_label(egui::Color32::from_rgb(220, 120, 0), e); }
            if let Some((w, h, px, mm)) = &d.made {
                ui.label(format!("{} x {} pixels, {} x {} (the model's real size).", w, h, crate::ui::units::len_text(*w as f64 * mm), crate::ui::units::len_text(*h as f64 * mm)));
                let tex = d.tex.get_or_insert_with(|| ctx.load_texture("depth-map", egui::ColorImage::from_gray([*w, *h], px), Default::default()));
                let s = (260.0 / (*w).max(*h) as f32).min(4.0);
                ui.image((tex.id(), egui::vec2(*w as f32 * s, *h as f32 * s)));
                ui.weak("Burn it on a Picture layer in Grayscale mode. Several passes at low power give more depth than one strong pass.");
                add = ui.button("Add to design").clicked();
            }
        });
        if redo { d.remake(); }
        if add {
            if let Some((w, h, px, mm)) = d.made.clone() {
                let c = self.view_center();
                match crate::files::add_picture(&mut self.ed, picture(w, h, px), &format!("{} depth map", d.name), c) {
                    Ok(()) => {
                        // Real size: one pixel is `mm` mm.
                        if let Some(o) = self.ed.doc.objs.last_mut() { o.at[0] = mm; o.at[3] = mm; o.at[1] = 0.0; o.at[2] = 0.0; }
                        self.message = Some("Added the depth map. Put it on a Picture layer set to Grayscale to burn it in 3D.".into());
                        return;
                    }
                    Err(e) => d.err = Some(e),
                }
            }
        }
        if open { self.depth = Some(d); }
    }
}
