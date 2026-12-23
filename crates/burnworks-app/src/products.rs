//! Two tabs of the Makers window. Kerf finder: cut one test square, measure it, and the kerf goes where it is needed
//! (the layer's Kerf Offset, the Box maker, a list kept per material). Product templates: common blanks at their usual
//! sizes (coasters, ornaments, tags, slate, tiles, cutting boards, tumbler wraps), with the engraving area and a line
//! of text ready to change.

use super::*;
use super::makers::{bounds_of, Makers};
use burnworks_job::geom;
use crate::sketch;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- kerf finder

/// How much wider than the test square its frame is, on each side (mm).
pub const KERF_FRAME: f64 = 8.0;

#[derive(Clone, Debug)]
pub struct KerfSpec {
    /// The test square's size as drawn (mm).
    pub size: f64,
    /// Measured: the square piece that fell out, and the square hole left in the frame (0: not measured).
    pub piece: f64, pub hole: f64,
    /// For keeping the result.
    pub material: String, pub thickness: f64,
}
impl Default for KerfSpec { fn default() -> Self { KerfSpec { size: 20.0, piece: 0.0, hole: 0.0, material: String::new(), thickness: 3.0 } } }

/// A kerf that was measured and kept (remembered in the settings).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct KerfNote { pub material: String, pub thickness: f64, pub kerf: f64 }

fn square(s: f64) -> Vec<Pt> { let h = s / 2.0; vec![(-h, -h), (h, -h), (h, h), (-h, h)] }

/// The test: a frame, and the square `size` across that is cut out of it. Both are cut on one layer.
pub fn kerf_test(size: f64) -> Result<Vec<Vec<Pt>>, String> {
    if !(size.is_finite() && (5.0..=200.0).contains(&size)) { return Err("The test square must be 5 to 200 mm across.".into()); }
    Ok(vec![square(size + 2.0 * KERF_FRAME), square(size)])
}

/// The kerf (the whole width the laser burns away) from the test. The piece comes out one kerf smaller than drawn
/// and the hole one kerf bigger, so with both measured the kerf is half their difference (and a ruler or calipers
/// that read a little long or short does not matter); with only the piece, it is the drawn size minus the piece.
pub fn kerf_from(size: f64, piece: f64, hole: f64) -> Result<f64, String> {
    if !(piece.is_finite() && piece > 0.0) { return Err("Type the width of the square piece that was cut out.".into()); }
    let k = if hole.is_finite() && hole > 0.0 {
        if hole < piece { return Err("The hole measured smaller than the piece.\n\nHow to fix it: the hole is the empty square left in the frame, and it is always a little bigger than the piece. Measure both again.".into()); }
        (hole - piece) / 2.0
    } else { size - piece };
    if k < 0.0 { return Err(format!("The piece measured bigger than the {} mm it was drawn.\n\nHow to fix it: set the layer's Kerf Offset to 0 for the test, cut it again, and measure across the middle of the piece.", sketch::num(size))); }
    if k > 1.0 { return Err("That is more than 1 mm of kerf, far more than a laser burns away.\n\nHow to fix it: check the test size and the numbers you typed (all in mm).".into()); }
    Ok(k)
}

/// Keeps a measured kerf: replaces the one for the same material and thickness, otherwise adds it; sorted by material.
pub fn keep_kerf(notes: &mut Vec<KerfNote>, mut n: KerfNote) {
    n.material = n.material.trim().to_string();
    match notes.iter_mut().find(|o| o.material.trim().eq_ignore_ascii_case(n.material.trim()) && (o.thickness - n.thickness).abs() < 1e-6) {
        Some(o) => *o = n,
        None => notes.push(n),
    }
    notes.sort_by(|a, b| a.material.to_lowercase().cmp(&b.material.to_lowercase()).then(a.thickness.total_cmp(&b.thickness)));
}

// ---------------------------------------------------------------- product templates

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Product { #[default] RoundCoaster, SquareCoaster, Ornament, PetTag, DogTag, Keychain, Bookmark, NamePlate, SlateCoaster, Tile, CuttingBoard, Tumbler }
pub const PRODUCTS: [Product; 12] = [Product::RoundCoaster, Product::SquareCoaster, Product::Ornament, Product::PetTag, Product::DogTag, Product::Keychain, Product::Bookmark, Product::NamePlate, Product::SlateCoaster, Product::Tile, Product::CuttingBoard, Product::Tumbler];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape { Round, Rounded(f64) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hole { No, Top, Left }

/// A common size of a blank. For round blanks `w` is the diameter; for a tumbler it is the tumbler's diameter.
#[derive(Clone, Copy, Debug)]
pub struct Blank { pub label: &'static str, pub w: f64, pub h: f64, pub shape: Shape }
const fn b(label: &'static str, w: f64, h: f64, shape: Shape) -> Blank { Blank { label, w, h, shape } }
const R: Shape = Shape::Round;

impl Product {
    pub fn name(self) -> &'static str {
        match self {
            Product::RoundCoaster => "Round coaster", Product::SquareCoaster => "Square coaster", Product::Ornament => "Round ornament",
            Product::PetTag => "Pet tag", Product::DogTag => "Dog tag", Product::Keychain => "Keychain tag", Product::Bookmark => "Bookmark",
            Product::NamePlate => "Desk name plate", Product::SlateCoaster => "Slate coaster (blank)", Product::Tile => "Ceramic tile (blank)",
            Product::CuttingBoard => "Cutting board (blank)", Product::Tumbler => "Tumbler wrap (blank)",
        }
    }
    /// Cut out of a sheet (true), or a ready-made blank that is only engraved (false: its outline is a guide that is not burned).
    pub fn cut(self) -> bool { !matches!(self, Product::SlateCoaster | Product::Tile | Product::CuttingBoard | Product::Tumbler) }
    /// Where its hole goes, and the usual hole size (mm).
    pub fn hole(self) -> (Hole, f64) {
        match self {
            Product::Ornament => (Hole::Top, 4.0), Product::PetTag => (Hole::Top, 3.0), Product::DogTag => (Hole::Left, 3.5),
            Product::Keychain => (Hole::Left, 4.0), Product::Bookmark => (Hole::Top, 5.0), _ => (Hole::No, 0.0),
        }
    }
    pub fn blanks(self) -> &'static [Blank] {
        match self {
            Product::RoundCoaster => const { &[b("4 in (102 mm)", 101.6, 101.6, R), b("3.5 in (89 mm)", 88.9, 88.9, R), b("95 mm", 95.0, 95.0, R)] },
            Product::SquareCoaster => const { &[b("4 in (102 mm)", 101.6, 101.6, Shape::Rounded(6.0)), b("3.5 in (89 mm)", 88.9, 88.9, Shape::Rounded(6.0)), b("95 mm", 95.0, 95.0, Shape::Rounded(6.0))] },
            Product::Ornament => const { &[b("3 in (76 mm)", 76.2, 76.2, R), b("3.5 in (89 mm)", 88.9, 88.9, R), b("4 in (102 mm)", 101.6, 101.6, R)] },
            Product::PetTag => const { &[b("1.25 in (32 mm)", 31.75, 31.75, R), b("1 in (25 mm)", 25.4, 25.4, R), b("1.5 in (38 mm)", 38.1, 38.1, R)] },
            Product::DogTag => const { &[b("51 × 29 mm", 50.8, 28.6, Shape::Rounded(5.0))] },
            Product::Keychain => const { &[b("50 × 30 mm", 50.0, 30.0, Shape::Rounded(5.0)), b("60 × 35 mm", 60.0, 35.0, Shape::Rounded(5.0)), b("40 × 25 mm", 40.0, 25.0, Shape::Rounded(4.0))] },
            Product::Bookmark => const { &[b("2 × 6 in (51 × 152 mm)", 50.8, 152.4, Shape::Rounded(4.0)), b("50 × 150 mm", 50.0, 150.0, Shape::Rounded(4.0)), b("40 × 140 mm", 40.0, 140.0, Shape::Rounded(4.0))] },
            Product::NamePlate => const { &[b("8 × 2 in (203 × 51 mm)", 203.2, 50.8, Shape::Rounded(4.0)), b("10 × 2 in (254 × 51 mm)", 254.0, 50.8, Shape::Rounded(4.0)), b("200 × 60 mm", 200.0, 60.0, Shape::Rounded(4.0))] },
            Product::SlateCoaster => const { &[b("4 in round (102 mm)", 101.6, 101.6, R), b("4 in square (102 mm)", 101.6, 101.6, Shape::Rounded(3.0))] },
            Product::Tile => const { &[b("4.25 in (108 mm)", 108.0, 108.0, Shape::Rounded(1.0)), b("6 in (152 mm)", 152.4, 152.4, Shape::Rounded(1.0)), b("4 in (102 mm)", 101.6, 101.6, Shape::Rounded(1.0))] },
            Product::CuttingBoard => const { &[b("8 × 11 in (203 × 279 mm)", 203.2, 279.4, Shape::Rounded(10.0)), b("9 × 12 in (229 × 305 mm)", 228.6, 304.8, Shape::Rounded(10.0)), b("11 × 17 in (279 × 432 mm)", 279.4, 431.8, Shape::Rounded(10.0))] },
            Product::Tumbler => const { &[b("Measure your tumbler", 75.0, 100.0, Shape::Rounded(0.0))] },
        }
    }
    pub fn about(self) -> &'static str {
        match self {
            Product::SlateCoaster | Product::Tile => "A ready-made blank: only the text and pictures are engraved. Its outline goes on a guide layer that is not burned, so you can line the blank up with Frame.",
            Product::CuttingBoard => "A ready-made board: only the text and pictures are engraved. Its outline goes on a guide layer that is not burned; boards vary, so measure yours.",
            Product::Tumbler => "The flat wrap for engraving round a tumbler with a rotary attachment: as long as the tumbler is round (π × diameter). Measure the diameter where you engrave. Its outline goes on a guide layer that is not burned.",
            _ => "Cut out of a sheet: the outline and any hole are cut, the text is engraved on another layer.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProductSpec {
    pub product: Product,
    /// Which of the product's common sizes was picked last (the sizes can still be changed).
    pub blank: usize,
    pub w: f64, pub h: f64, pub hole_d: f64,
    /// The engraving area keeps this far from the edge (mm).
    pub margin: f64,
    pub text: String, pub text_h: f64, pub font: String,
    /// Draw the engraving area on the guide layer.
    pub area: bool,
}
impl Default for ProductSpec {
    fn default() -> Self {
        let mut s = ProductSpec { product: Product::RoundCoaster, blank: 0, w: 0.0, h: 0.0, hole_d: 0.0, margin: 5.0, text: "Your text".into(), text_h: 0.0, font: String::new(), area: true };
        s.pick(Product::RoundCoaster, 0);
        s
    }
}
impl ProductSpec {
    /// Chooses a product and one of its common sizes, with its usual hole and a text size that fits.
    pub fn pick(&mut self, p: Product, blank: usize) {
        let bl = p.blanks().get(blank).copied().unwrap_or(p.blanks()[0]);
        self.product = p;
        self.blank = blank.min(p.blanks().len() - 1);
        self.w = bl.w;
        self.h = bl.h;
        self.hole_d = p.hole().1;
        self.margin = if bl.w.min(bl.h) < 40.0 { 2.5 } else { 5.0 };
        self.text_h = product(self).map(|x| fit_text(x.room, &self.text)).unwrap_or(5.0);
    }
    pub fn shape(&self) -> Shape { self.product.blanks().get(self.blank).map(|b| b.shape).unwrap_or(Shape::Rounded(0.0)) }
    /// The size of the outline as it is drawn: a round blank is `w` across; a tumbler wrap is π × diameter long.
    pub fn size(&self) -> (f64, f64) {
        match (self.product, self.shape()) {
            (Product::Tumbler, _) => (std::f64::consts::PI * self.w, self.h),
            (_, Shape::Round) => (self.w, self.w),
            _ => (self.w, self.h),
        }
    }
}

/// What a product template makes. Everything is centred on the middle of the engraving area, where the text goes.
pub struct ProductParts { pub outline: Vec<Pt>, pub holes: Vec<Vec<Pt>>, pub area: Vec<Pt>, pub room: (f64, f64), pub text_at: Pt }

fn rounded_rect(w: f64, h: f64, r: f64) -> Vec<Pt> {
    let r = r.clamp(0.0, w.min(h) / 2.0);
    if r < 1e-9 { return vec![(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)]; }
    let (x, y, n) = (w / 2.0 - r, h / 2.0 - r, 10);
    let mut v = Vec::with_capacity(4 * (n + 1));
    for (cx, cy, a0) in [(x, -y, -90.0f64), (x, y, 0.0), (-x, y, 90.0), (-x, -y, 180.0)] {
        for i in 0..=n { let a = (a0 + 90.0 * i as f64 / n as f64).to_radians(); v.push((cx + r * a.cos(), cy + r * a.sin())); }
    }
    v
}
fn circle(c: Pt, d: f64) -> Vec<Pt> { geom::ellipse(c.0, c.1, d / 2.0, d / 2.0, 0.01).pts }

/// A text height that fits one line of `text` in `room` (width, height), at most a third of the room's height.
pub fn fit_text(room: (f64, f64), text: &str) -> f64 {
    let n = text.trim().chars().count().max(1) as f64;
    let h = (room.1 * 0.35).min(room.0 * 0.9 / (0.6 * n));
    (h * 2.0).floor().max(2.0) / 2.0
}

pub fn product(s: &ProductSpec) -> Result<ProductParts, String> {
    let (w, h) = s.size();
    if !(w.is_finite() && h.is_finite() && (5.0..=2000.0).contains(&w) && (5.0..=2000.0).contains(&h)) { return Err("The size must be 5 to 2000 mm each way.".into()); }
    if !(s.margin.is_finite() && s.margin >= 0.0) { return Err("The margin cannot be less than 0.".into()); }
    let (hole, _) = s.product.hole();
    if hole != Hole::No && !(s.hole_d.is_finite() && (1.0..=30.0).contains(&s.hole_d)) { return Err("The hole must be 1 to 30 mm across.".into()); }
    let round = s.shape() == Shape::Round && s.product != Product::Tumbler;
    let outline = match s.shape() { Shape::Round if round => circle((0.0, 0.0), w), Shape::Rounded(r) => rounded_rect(w, h, r), Shape::Round => rounded_rect(w, h, 0.0) };
    // The hole keeps a wall of material round it; the engraving area keeps the margin from the hole as well.
    let wall = (s.hole_d * 0.75).max(3.0);
    let (mut holes, mut cut_top, mut cut_left) = (vec![], 0.0, 0.0);
    match hole {
        Hole::Top => { holes.push(circle((0.0, h / 2.0 - wall - s.hole_d / 2.0), s.hole_d)); cut_top = wall + s.hole_d; }
        Hole::Left => { holes.push(circle((-w / 2.0 + wall + s.hole_d / 2.0, 0.0), s.hole_d)); cut_left = wall + s.hole_d; }
        Hole::No => {}
    }
    let m = s.margin;
    let (area, room, at) = if round {
        let d = w - 2.0 * m - cut_top;
        if d < 3.0 { return Err("The blank is too small for its hole and margin.\n\nHow to fix it: make it bigger, or the hole or the margin smaller.".into()); }
        let c = (0.0, -cut_top / 2.0);
        // The widest box that fits in the circle with room for a line of text: 80% of the width, half the height.
        (circle(c, d), (d * 0.8, d * 0.5), c)
    } else {
        let (aw, ah) = (w - 2.0 * m - cut_left, h - 2.0 * m - cut_top);
        if aw < 3.0 || ah < 3.0 { return Err("The blank is too small for its hole and margin.\n\nHow to fix it: make it bigger, or the hole or the margin smaller.".into()); }
        let r = match s.shape() { Shape::Rounded(r) => (r - m).max(0.0), _ => 0.0 };
        let c = (cut_left / 2.0, -cut_top / 2.0);
        (rounded_rect(aw, ah, r).into_iter().map(|p| (p.0 + c.0, p.1 + c.1)).collect(), (aw, ah), c)
    };
    // Everything moved so the text's middle is at (0, 0).
    let mv = |v: Vec<Pt>| -> Vec<Pt> { v.into_iter().map(|p| (p.0 - at.0, p.1 - at.1)).collect() };
    Ok(ProductParts { outline: mv(outline), holes: holes.into_iter().map(mv).collect(), area: mv(area), room, text_at: at })
}

/// The name a guide layer gets when it still has its plain "Layer N" name.
pub const GUIDE_LAYER_NAME: &str = "Blank outline (not burned)";

const WARN: Color32 = Color32::from_rgb(230, 120, 60);
type Made = Option<Result<(Vec<(Kind, usize)>, bool), String>>;

impl App {
    /// The Kerf finder tab. Returns the test to add when "Make test" is pressed.
    pub(super) fn kerf_tab(&mut self, ui: &mut egui::Ui, m: &mut Makers) -> Made {
        let mut made = None;
        let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| { ui.label(label); crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(0.01).max_decimals(3).suffix(" mm")).on_hover_text(tip); };
        ui.label("Find your laser's kerf: how wide a line it burns away. Cut the test from your material, measure it with calipers, and BurnWorks works the kerf out.");
        ui.strong("1. Cut the test");
        egui::Grid::new("kerf test").num_columns(2).show(ui, |ui| { mm(ui, "Square size", &mut m.kerf.size, 5.0, 200.0, "The square that is cut out of a frame. 20 mm is easy to measure."); ui.end_row(); });
        if let Some(l) = self.ed.doc.layers.get(self.layer).filter(|l| l.kerf != 0.0) {
            ui.colored_label(WARN, format!("Layer {} has a Kerf Offset of {}, which would change the test.\n\nHow to fix it: set it to 0 while you cut the test.", self.layer + 1, units::len_text(l.kerf)));
        }
        if ui.button("Make test").on_hover_text(format!("A {} mm square inside a frame, both cut on layer {}.", sketch::num(m.kerf.size), self.layer + 1)).clicked() {
            made = Some(kerf_test(m.kerf.size).map(|v| (v.into_iter().map(|p| (Kind::Path { pts: p, closed: true }, self.layer)).collect(), true)));
        }
        ui.separator();
        ui.strong("2. Measure it");
        egui::Grid::new("kerf measure").num_columns(2).show(ui, |ui| {
            mm(ui, "Piece", &mut m.kerf.piece, 0.0, 500.0, "Across the middle of the square piece that fell out."); ui.end_row();
            mm(ui, "Hole (if you can)", &mut m.kerf.hole, 0.0, 500.0, "Across the middle of the square hole left in the frame. With both numbers the result does not depend on how exact your calipers are. Leave 0 to use the piece only."); ui.end_row();
        });
        let k = (m.kerf.piece > 0.0).then(|| kerf_from(m.kerf.size, m.kerf.piece, m.kerf.hole));
        match &k {
            Some(Ok(k)) => {
                ui.label(egui::RichText::new(format!("Kerf: {}  (Kerf Offset: {})", units::len_text(*k), units::len_text(k / 2.0))).strong());
                ui.horizontal_wrapped(|ui| {
                    if ui.button(format!("Use on layer {}", self.layer + 1)).on_hover_text("Sets the layer's Kerf Offset to half the kerf, so cut parts come out the size they are drawn.").clicked() {
                        self.ed.keep();
                        if let Some(l) = self.ed.doc.layers.get_mut(self.layer) { l.kerf = k / 2.0; }
                        self.message = Some(format!("Layer {} now has a Kerf Offset of {}.", self.layer + 1, units::len_text(k / 2.0)));
                    }
                    if ui.button("Use in the Box maker").clicked() { m.bx.kerf = *k; m.tab = super::makers::Tab::Box; }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Material");
                    ui.add(egui::TextEdit::singleline(&mut m.kerf.material).desired_width(140.0).hint_text("3 mm birch plywood"));
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut m.kerf.thickness).range(0.1..=50.0).speed(0.1).max_decimals(2).suffix(" mm")).on_hover_text("Thickness");
                    let ok = !m.kerf.material.trim().is_empty();
                    if ui.add_enabled(ok, egui::Button::new("Keep")).on_disabled_hover_text("Type the material's name first.").on_hover_text("Keeps this kerf in the list below for next time.").clicked() {
                        keep_kerf(&mut self.prefs.kerfs, KerfNote { material: m.kerf.material.trim().to_string(), thickness: m.kerf.thickness, kerf: *k });
                        super::panels::save_json("settings.json", &self.prefs);
                    }
                });
            }
            Some(Err(e)) => { ui.colored_label(WARN, e); }
            None => { ui.weak("Type what you measured."); }
        }
        if !self.prefs.kerfs.is_empty() {
            ui.separator();
            ui.strong("Kept kerfs");
            let mut gone = None;
            let mut use_k = None;
            egui::Grid::new("kept kerfs").num_columns(4).show(ui, |ui| {
                for (i, n) in self.prefs.kerfs.iter().enumerate() {
                    ui.label(format!("{} {} mm", n.material, sketch::num(n.thickness)));
                    ui.label(units::len_text(n.kerf));
                    if ui.small_button(format!("Use on layer {}", self.layer + 1)).clicked() { use_k = Some(n.kerf); }
                    if ui.small_button("✕").on_hover_text("Remove from the list").clicked() { gone = Some(i); }
                    ui.end_row();
                }
            });
            if let Some(k) = use_k {
                self.ed.keep();
                if let Some(l) = self.ed.doc.layers.get_mut(self.layer) { l.kerf = k / 2.0; }
                self.message = Some(format!("Layer {} now has a Kerf Offset of {}.", self.layer + 1, units::len_text(k / 2.0)));
            }
            if let Some(i) = gone { self.prefs.kerfs.remove(i); super::panels::save_json("settings.json", &self.prefs); }
        }
        made
    }

    /// The Product templates tab. Returns what to add, and the guide layer used (to be named and kept from burning).
    pub(super) fn product_tab(&mut self, ui: &mut egui::Ui, m: &mut Makers) -> (Made, Option<usize>) {
        let (mut made, mut guide_used) = (None, None);
        let mm = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| { ui.label(label); crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(0.1).max_decimals(2).suffix(" mm")).on_hover_text(tip); };
        if m.prod.font.is_empty() { m.prod.font = self.tstyle.font.clone(); }
        let layers = self.ed.doc.layers.len().max(1);
        let lab = m.sign_layer.filter(|&l| l < layers).unwrap_or((self.layer + 1) % layers);
        let gl = m.guide_layer.filter(|&l| l < layers).unwrap_or((self.layer + 2) % layers);
        let p = m.prod.product;
        let mut pick: Option<(Product, usize)> = None;
        egui::Grid::new("product").num_columns(2).show(ui, |ui| {
            ui.label("Product");
            egui::ComboBox::from_id_salt("product kind").selected_text(p.name()).width(220.0).show_ui(ui, |ui| for q in PRODUCTS { if ui.selectable_label(q == p, q.name()).clicked() && q != p { pick = Some((q, 0)); } });
            ui.end_row();
            ui.label("Common size");
            let cur = p.blanks().get(m.prod.blank).map(|b| b.label).unwrap_or("");
            egui::ComboBox::from_id_salt("product size").selected_text(cur).width(220.0).show_ui(ui, |ui| for (i, bl) in p.blanks().iter().enumerate() { if ui.selectable_label(i == m.prod.blank, bl.label).clicked() { pick = Some((p, i)); } });
            ui.end_row();
            match (p, m.prod.shape()) {
                (Product::Tumbler, _) => { mm(ui, "Diameter", &mut m.prod.w, 20.0, 600.0, "Across the tumbler where you engrave."); ui.end_row(); mm(ui, "Height", &mut m.prod.h, 5.0, 600.0, "The height of the engraving band."); ui.end_row(); }
                (_, Shape::Round) => { mm(ui, "Diameter", &mut m.prod.w, 5.0, 2000.0, ""); ui.end_row(); }
                _ => { mm(ui, "Width", &mut m.prod.w, 5.0, 2000.0, ""); ui.end_row(); mm(ui, "Height", &mut m.prod.h, 5.0, 2000.0, ""); ui.end_row(); }
            }
            if p.hole().0 != Hole::No { mm(ui, "Hole size", &mut m.prod.hole_d, 1.0, 30.0, "Diameter of the hole for a ring, ribbon or tassel."); ui.end_row(); }
            mm(ui, "Margin", &mut m.prod.margin, 0.0, 100.0, "How far the engraving area keeps from the edge."); ui.end_row();
            ui.label("Text"); ui.text_edit_singleline(&mut m.prod.text).on_hover_text("One line in the middle of the engraving area. Leave empty for none. Change it later with Edit Text."); ui.end_row();
            mm(ui, "Text height", &mut m.prod.text_h, 1.0, 500.0, "The font size."); ui.end_row();
            ui.label("Font");
            let fonts = crate::text::fonts();
            egui::ComboBox::from_id_salt("product font").selected_text(m.prod.font.clone()).width(200.0).show_ui(ui, |ui| for f in fonts.iter() { ui.selectable_value(&mut m.prod.font, f.clone(), f.as_str()); });
            ui.end_row();
            ui.label("Text on layer"); m.sign_layer = Some(super::makers::layer_pick(ui, "product text layer", layers, lab)); ui.end_row();
            ui.label("Guide layer"); m.guide_layer = Some(super::makers::layer_pick(ui, "product guide layer", layers, gl)); ui.end_row();
            ui.label(""); ui.checkbox(&mut m.prod.area, "Show the engraving area").on_hover_text("A line on the guide layer round the space for text and pictures."); ui.end_row();
        });
        if let Some((q, i)) = pick { m.prod.pick(q, i); }
        let (lab, gl) = (m.sign_layer.filter(|&l| l < layers).unwrap_or(0), m.guide_layer.filter(|&l| l < layers).unwrap_or(0));
        ui.weak(p.about());
        let parts = product(&m.prod);
        match &parts {
            Ok(x) => { let bb = bounds_of(&x.outline); ui.weak(format!("{} × {} mm. Engraving area about {} × {} mm.", sketch::num((bb[2] - bb[0]).round()), sketch::num((bb[3] - bb[1]).round()), sketch::num(x.room.0.round()), sketch::num(x.room.1.round()))); }
            Err(e) => { ui.colored_label(WARN, e); }
        }
        let needs_guide = !p.cut() || m.prod.area;
        if p.cut() && lab == self.layer { ui.colored_label(WARN, "The text is on the same layer as the outline, so it would be cut right through.\n\nHow to fix it: choose another layer for the text, set up to engrave."); }
        if needs_guide && (gl == lab || (p.cut() && gl == self.layer)) { ui.colored_label(WARN, "The guide layer is also used for burning, and guide lines are never burned.\n\nHow to fix it: choose a layer of its own for the guide."); }
        ui.weak(format!("The guide layer ({}) is set not to burn.", gl + 1));
        if ui.button("Make it").clicked() {
            let style = crate::text::TextStyle { text: m.prod.text.clone(), font: m.prod.font.clone(), height: m.prod.text_h, align_x: 1, align_y: 1, ..self.tstyle.clone() };
            let bad_guide = needs_guide && (gl == lab || (p.cut() && gl == self.layer));
            made = Some(if bad_guide { Err("The guide layer is also used for burning.\n\nHow to fix it: choose a layer of its own for the guide.".to_string()) } else {
                product(&m.prod).map(|x| {
                    let edge = if p.cut() { self.layer } else { gl };
                    let mut v = vec![(Kind::Path { pts: x.outline, closed: true }, edge)];
                    if !x.holes.is_empty() { v.push((Kind::Multi { paths: x.holes.into_iter().map(|h| (h, true)).collect() }, edge)); }
                    if m.prod.area { v.push((Kind::Path { pts: x.area, closed: true }, gl)); }
                    if !style.text.trim().is_empty() { v.push((Kind::Text { style }, lab)); }
                    (v, true)
                })
            });
            if needs_guide && !bad_guide { guide_used = Some(gl); }
        }
        (made, guide_used)
    }
}
