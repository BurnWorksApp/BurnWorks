//! Material Test: a grid of small squares, one setting changing down the rows and another across the columns,
//! with value labels and an optional border that cuts the test piece out. It is burned straight from this window
//! (Preview, Frame, Start, Pause, Stop, Save G-code); it does not replace your design. Every square gets its own
//! settings, so a 10 x 10 grid is 100 settings, all checked by the job checker like any other job.

use super::*;
use serde::{Deserialize, Serialize};

/// What a row or column changes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Param { Speed, Power, Interval, Passes }
impl Param {
    pub const ALL: [Param; 4] = [Param::Speed, Param::Power, Param::Interval, Param::Passes];
    pub fn name(self) -> &'static str { match self { Param::Speed => "Speed", Param::Power => "Power", Param::Interval => "Interval", Param::Passes => "Passes" } }
    pub fn unit(self) -> &'static str { match self { Param::Speed => if super::units::per_sec() { " mm/s" } else { " mm/min" }, Param::Power => "%", Param::Interval => " mm", Param::Passes => "" } }
    /// Allowed range of a value for this setting.
    pub fn range(self) -> (f64, f64) { match self { Param::Speed => (1.0, 60000.0), Param::Power => (0.0, 100.0), Param::Interval => (0.02, 2.0), Param::Passes => (1.0, 50.0) } }
    pub fn text(self, v: f64) -> String { match self { Param::Speed => super::units::speed_num(v), Param::Passes => format!("{v:.0}"), Param::Power => format!("{v:.0}"), Param::Interval => format!("{v:.2}") } }
}

/// The settings one part of the test burns with (the squares, the labels or the border).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cut { pub fill: bool, pub speed: f64, pub power: f64, pub min_power: f64, pub passes: u32, pub interval: f64, pub air: bool }
impl Default for Cut { fn default() -> Self { Cut { fill: false, speed: 6000.0, power: 20.0, min_power: 20.0, passes: 1, interval: 0.1, air: true } } }
impl Cut {
    fn line(speed: f64, power: f64) -> Cut { Cut { speed, power, ..Default::default() } }
    pub fn layer(&self, name: String) -> Layer {
        Layer { name, mode: if self.fill { Mode::Fill } else { Mode::Line }, speed: self.speed.clamp(1.0, 60000.0), power: Power::saturating(self.power), min_power: Power::saturating(self.min_power.min(self.power)), air: self.air, passes: self.passes.clamp(1, 50), interval: self.interval.clamp(0.02, 2.0), ..Default::default() }
    }
}

/// One direction of the grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Axis { pub count: usize, pub param: Param, pub min: f64, pub max: f64, pub size: f64 }
impl Default for Axis { fn default() -> Self { Axis { count: 10, param: Param::Speed, min: 120.0, max: 1200.0, size: 5.0 } } }
impl Axis { pub fn at(&self, i: usize) -> f64 { if self.count <= 1 { self.min } else { self.min + (self.max - self.min) * i as f64 / (self.count - 1) as f64 } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatTest {
    pub title: String,
    pub rows: Axis,
    pub cols: Axis,
    /// Where the middle of the test goes on the bed, with Start From: Absolute Coords.
    pub center: (f64, f64),
    pub mat: Cut,
    pub text: Cut,
    pub border: Cut,
    pub text_on: bool,
    pub border_on: bool,
}
impl Default for MatTest { fn default() -> Self { preset("Diode - Cut test").unwrap() } }

/// The built-in starting points. Speeds in mm/min: cutting tests go slow, engraving tests fast.
pub const PRESETS: [&str; 4] = ["Diode - Cut test", "Diode - Engrave test", "CO2 - Cut test", "CO2 - Engrave test"];
pub fn preset(name: &str) -> Option<MatTest> {
    let (lo, hi, fill) = match name { "Diode - Cut test" => (120.0, 1200.0, false), "Diode - Engrave test" => (1200.0, 12000.0, true), "CO2 - Cut test" => (300.0, 3000.0, false), "CO2 - Engrave test" => (3000.0, 30000.0, true), _ => return None };
    Some(MatTest {
        title: String::new(),
        rows: Axis { count: 10, param: Param::Speed, min: lo, max: hi, size: 5.0 },
        cols: Axis { count: 10, param: Param::Power, min: 10.0, max: 100.0, size: 5.0 },
        center: (200.0, 200.0),
        mat: Cut { fill, ..Default::default() },
        text: Cut::line(1800.0, 30.0),
        border: Cut::line(600.0, 80.0),
        text_on: true, border_on: true,
    })
}

/// Everything the test burns: shapes, one layer per square plus the label and border layers, the outside box,
/// and a short description of each part for the Start window.
pub struct Built { pub shapes: Vec<Shape>, pub layers: Vec<Layer>, pub bounds: [f64; 4], pub summary: Vec<String> }

fn text_obj(text: String, at: Pt, h: f64, align_x: u8, align_y: u8) -> Obj {
    Obj { kind: Kind::Text { style: crate::text::TextStyle { text, height: h, align_x, align_y, ..Default::default() } }, at: [1.0, 0.0, 0.0, 1.0, at.0, at.1], layer: 0, group: None, locked: false, opts: Default::default() }
}

impl MatTest {
    /// Checks the numbers and says what to fix.
    pub fn problem(&self) -> Option<String> {
        for (n, a) in [("Rows", &self.rows), ("Columns", &self.cols)] {
            if a.count == 0 || a.count > 20 { return Some(format!("{n}: use 1 to 20.")); }
            if !(a.size >= 1.0 && a.size <= 50.0) { return Some(format!("{n}: square size must be 1 to 50 mm.")); }
            let (lo, hi) = a.param.range();
            if !(a.min >= lo && a.max <= hi && a.min.is_finite() && a.max.is_finite()) { return Some(format!("{n}: {} must be from {lo} to {hi}{}.", a.param.name(), a.param.unit())); }
        }
        if self.rows.param == self.cols.param { return Some("Rows and columns change the same setting. Choose a different one for one of them.".into()); }
        None
    }

    /// The settings of the square in row `i` (from the top) and column `j`.
    pub fn cell(&self, i: usize, j: usize) -> Cut {
        let mut cut = self.mat.clone();
        for (p, v) in [(self.rows.param, self.rows.at(i)), (self.cols.param, self.cols.at(j))] { match p { Param::Speed => cut.speed = v, Param::Power => cut.power = v, Param::Interval => { cut.interval = v; cut.fill = true; } Param::Passes => cut.passes = v.round() as u32 } }
        cut
    }

    /// Output size (width, height) in mm, including labels and border.
    pub fn size(&self) -> Option<(f64, f64)> { self.build().ok().map(|b| (b.bounds[2] - b.bounds[0], b.bounds[3] - b.bounds[1])) }

    pub fn build(&self) -> Result<Built, String> {
        if let Some(p) = self.problem() { return Err(p); }
        let (r, c) = (&self.rows, &self.cols);
        let (gx, gy) = (c.size * 0.3, r.size * 0.3);
        let h = (r.size.min(c.size) * 0.5).clamp(1.5, 5.0);
        let (lab_w, lab_h) = if self.text_on { (h * 0.62 * 6.0 + 2.0, h + 2.0) } else { (0.0, 0.0) };
        let grid_w = c.count as f64 * (c.size + gx) - gx;
        let grid_h = r.count as f64 * (r.size + gy) - gy;
        let mut shapes = vec![];
        let mut layers = vec![];
        let mut summary = vec![];
        // Squares: row 0 at the top.
        for i in 0..r.count { for j in 0..c.count {
            let cut = self.cell(i, j);
            let x = lab_w + j as f64 * (c.size + gx);
            let y = grid_h - (i as f64 + 1.0) * r.size - i as f64 * gy;
            layers.push(cut.layer(format!("{} {}{} / {} {}{}", r.param.name(), r.param.text(r.at(i)), r.param.unit(), c.param.name(), c.param.text(c.at(j)), c.param.unit())));
            let sq = vec![(x, y), (x + c.size, y), (x + c.size, y + r.size), (x, y + r.size), (x, y)];
            shapes.push(Shape { body: Body::Paths(vec![burnworks_job::model::Path { pts: sq, closed: true }]), layer: layers.len() - 1, group: None });
        } }
        summary.push(format!("{} squares: {} from {}{} to {}{} down, {} from {}{} to {}{} across ({})", r.count * c.count, r.param.name(), r.param.text(r.min), r.param.unit(), r.param.text(r.max), r.param.unit(), c.param.name(), c.param.text(c.min), c.param.unit(), c.param.text(c.max), c.param.unit(), if self.mat.fill || r.param == Param::Interval || c.param == Param::Interval { "filled" } else { "outlines" }));
        let mut top = grid_h;
        if self.text_on {
            let li = layers.len();
            layers.push(self.text.layer("Labels".into()));
            let mut objs = vec![];
            for j in 0..c.count { objs.push(text_obj(c.param.text(c.at(j)), (lab_w + j as f64 * (c.size + gx) + c.size / 2.0, grid_h + 1.0), h * 0.8, 1, 2)); }
            for i in 0..r.count { objs.push(text_obj(r.param.text(r.at(i)), (lab_w - 1.5, grid_h - i as f64 * (r.size + gy) - r.size / 2.0), h * 0.8, 2, 1)); }
            top = grid_h + 1.0 + h * 0.8 + 1.5;
            let caption = format!("{}{} across, {}{} down", c.param.name(), if c.param.unit().is_empty() { String::new() } else { format!(" ({})", c.param.unit().trim()) }, r.param.name(), if r.param.unit().is_empty() { String::new() } else { format!(" ({})", r.param.unit().trim()) });
            objs.push(text_obj(caption, (lab_w, top), h * 0.8, 0, 2));
            top += h * 0.8 + 1.5;
            if !self.title.trim().is_empty() { objs.push(text_obj(self.title.trim().to_string(), (lab_w, top), h, 0, 2)); top += h + 1.5; }
            for o in &objs { let p = o.outlines(); if !p.is_empty() { shapes.push(Shape { body: Body::Paths(p), layer: li, group: None }); } }
            summary.push(format!("Labels: {}, {:.0}% power, {}", if self.text.fill { "Fill" } else { "Line" }, self.text.power.min(100.0), super::units::speed_text(self.text.speed)));
            let _ = lab_h;
        }
        let mut b = [0.0f64, 0.0, lab_w + grid_w, top];
        if self.border_on {
            let m = 2.0;
            b = [b[0] - m, b[1] - m, b[2] + m, b[3] + m];
            layers.push(Cut { fill: false, ..self.border.clone() }.layer("Border".into()));
            shapes.push(Shape { body: Body::Paths(vec![burnworks_job::model::Path { pts: vec![(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3]), (b[0], b[1])], closed: true }]), layer: layers.len() - 1, group: None });
            summary.push(format!("Border (cut last): {:.0}% power, {}, {} pass(es)", self.border.power.min(100.0), super::units::speed_text(self.border.speed), self.border.passes.max(1)));
        }
        // Move so the middle sits on `center` (used with Start From: Absolute Coords; other start points move it anyway).
        let (dx, dy) = (self.center.0 - (b[0] + b[2]) / 2.0, self.center.1 - (b[1] + b[3]) / 2.0);
        for s in &mut shapes { if let Body::Paths(v) = &mut s.body { for p in v { for q in &mut p.pts { q.0 += dx; q.1 += dy; } } } }
        let bounds = [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy];
        // The border is burned last, after everything inside it.
        let n = layers.len();
        for (k, l) in layers.iter_mut().enumerate() { l.priority = if self.border_on && k == n - 1 { 1 } else { 0 }; }
        Ok(Built { shapes, layers, bounds, summary })
    }
}

/// The window's own state.
#[derive(Default)]
pub struct State {
    pub open: bool,
    pub t: Option<MatTest>,
    pub preset: String,
    /// 0 squares, 1 labels, 2 border: which settings editor is open.
    pub edit: Option<usize>,
    pub save_name: Option<String>,
}

pub fn user_presets_path() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("material-test-presets.json")) }
pub fn load_user() -> Vec<(String, MatTest)> {
    if cfg!(test) { return vec![]; }
    user_presets_path().and_then(|p| std::fs::read(p).ok()).and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_default()
}
pub fn save_user(v: &[(String, MatTest)]) -> Result<(), String> {
    if cfg!(test) { return Ok(()); }
    let p = user_presets_path().ok_or("Could not find your settings folder.")?;
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    files::write(&p, &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?)
}

impl App {
    fn mt_built(&mut self) -> Option<Built> {
        let t = self.mt.t.clone().unwrap_or_default();
        match t.build() { Ok(b) => Some(b), Err(e) => { self.message = Some(format!("The material test cannot be made: {e}\n\nHow to fix it: change the numbers in the Material Test window.")); None } }
    }
    /// Starts making the test job: for the Start window (`start`) or for the Preview window.
    pub(super) fn mt_make(&mut self, s: &Snap, start: bool) { if let Some(b) = self.mt_built() { if start { self.an.made = Some((b.summary.clone(), self.mt.t.clone().unwrap_or_default())); } self.test_make(b, s, start); } }
    /// Makes a test job (Material or Interval Test) for the Start window or the Preview window.
    pub(super) fn test_make(&mut self, b: Built, s: &Snap, start: bool) {
        let m = if start { match self.machine(s) { Some(m) => m, None => return } } else { self.machine(s).unwrap_or_else(Machine::phecda_10w) };
        let mut o = self.options(s);
        o.origin_box = Some(b.bounds);
        if start {
            let (tx, rx) = channel();
            self.ready_info = Some(b.summary.clone());
            self.ready_air = b.layers.iter().any(|l| l.air);
            std::thread::spawn(move || { let _ = tx.send(make(&b.shapes, &b.layers, &m, &o)); });
            self.working = Some(rx);
        } else {
            let lim = self.limits(s);
            let (tx, rx) = channel();
            std::thread::spawn(move || { let _ = tx.send(make(&b.shapes, &b.layers, &m, &o).map(|j| crate::jobsim::timed_moves(&j.gcode(), &lim))); });
            self.preview_rx = Some(rx);
            self.preview = None;
        }
    }
    pub(super) fn mt_frame(&mut self, s: &Snap) { if let Some(b) = self.mt_built() { self.frame_box(b.bounds, s, true); } }
    pub(super) fn mt_gcode(&mut self, p: &FsPath, s: &Snap) -> Result<(), String> { let b = self.mt.t.clone().unwrap_or_default().build()?; self.test_gcode(b, p, s) }
    pub(super) fn test_gcode(&mut self, b: Built, p: &FsPath, s: &Snap) -> Result<(), String> {
        let max_s = MaxS::new(self.s100).ok_or("Please enter your laser's number for 100% power first.")?;
        if let Some(real) = s.max_s { if real != self.s100 { return Err(format!("The connected laser says its 100% number is {real}, not {}.\n\nHow to fix it: set the 100% number in this window to {real}, then save again.", self.s100)); } }
        let mut m = self.machine(s).unwrap_or_else(Machine::phecda_10w);
        m.max_s = max_s; m.has_z = self.use_z; m.air_code = self.air_code;
        let mut o = self.options(s);
        o.origin_box = Some(b.bounds);
        let j = make(&b.shapes, &b.layers, &m, &o).map_err(|e| explain(&e))?;
        files::write(p, format!("(BurnWorks test. Made for 100% = S{}, bed {:.0} x {:.0} mm, laser mode $32=1.)\n{}", self.s100, m.width, m.height, j.gcode()).as_bytes())
    }

    pub(super) fn mat_test_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.mt.open { return; }
        if self.mt.t.is_none() { self.mt.t = Some(MatTest::default()); self.mt.preset = PRESETS[0].into(); self.mt_user = load_user(); }
        let mut t = self.mt.t.clone().unwrap_or_default();
        let mut open = true;
        let (mut pick, mut save, mut del, mut frame, mut start, mut preview, mut gcode) = (None::<String>, false, false, false, false, false, false);
        let user = self.mt_user.clone();
        let use_center = self.start == 0;
        egui::Window::new("Material Test").fits(ctx, egui::Id::unique("mat-test")).id(egui::Id::unique("mat-test")).open(&mut open).collapsible(false).resizable(false).default_pos([140.0, 120.0]).show(ctx, |ui| {
            self.ready_bar(ui, s);
            ui.horizontal(|ui| {
                ui.label("Presets");
                egui::ComboBox::from_id_salt("mt-preset").width(220.0).selected_text(self.mt.preset.clone()).show_ui(ui, |ui| {
                    ui.weak("Built in");
                    for n in PRESETS { if ui.selectable_label(self.mt.preset == n, n).clicked() { pick = Some(n.into()); } }
                    ui.separator(); ui.weak("Yours");
                    if user.is_empty() { ui.weak("(none saved yet)"); }
                    for (n, _) in &user { if ui.selectable_label(&self.mt.preset == n, n).clicked() { pick = Some(n.clone()); } }
                }).response.on_hover_text("Built-in starting points for diode and CO2 lasers, and the presets you saved. Cut tests go slow and burn outlines; engrave tests go fast and fill the squares.");
                if ui.button("Save").on_hover_text("Save the current values as a preset of your own").clicked() { save = true; }
                if ui.add_enabled(user.iter().any(|(n, _)| n == &self.mt.preset), egui::Button::new("Delete")).on_hover_text("Delete the selected preset").on_disabled_hover_text("Only your own presets can be deleted (choose one of yours first)").clicked() { del = true; }
                if ui.button("Export").on_hover_text("Save your presets to a file, to keep or to share").clicked() { self.mt.save_name = Some("export".into()); }
                if ui.button("Import").on_hover_text("Add presets from a file").clicked() { self.mt.save_name = Some("import".into()); }
                ui.label("Title");
                ui.add(egui::TextEdit::singleline(&mut t.title).desired_width(180.0)).on_hover_text("Burned above the test (with labels on), so you can tell your tests apart");
            });
            ui.horizontal(|ui| {
                let mut m = std::mem::take(&mut self.an.saved.material);
                ui.label("Material"); self.material_box(ui, "mt-mat", &mut m);
                self.an.saved.material = m;
                ui.label("Thickness"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.an.saved.thickness).range(0.0..=500.0).speed(0.1).max_decimals(2).len_unit()).on_hover_text("How thick the material is. Kept with the results.");
                if ui.button("Starting points").on_hover_text("See what to start with for this material and thickness").clicked() { self.an.saved.find = self.an.saved.material.trim().to_string(); self.an.saved.find_thick = self.an.saved.thickness; self.show_analyzer(Some(1)); }
                if ui.button("My results").on_hover_text("Say what each square of a burned test did, and keep the best settings. A finished test opens there by itself.").clicked() { self.show_analyzer(Some(0)); }
            });
            ui.separator();
            ui.columns(3, |cols| {
                for (k, (head, ax)) in [("Rows (down)", &mut t.rows), ("Columns (across)", &mut t.cols)].into_iter().enumerate() {
                    let ui = &mut cols[k];
                    ui.strong(head);
                    egui::Grid::new(("mt-ax", k)).num_columns(2).show(ui, |ui| {
                        ui.label("Count"); crate::ui::feel::num(ui, egui::DragValue::new(&mut ax.count).range(1..=20)).on_hover_text("How many squares this way (1 to 20)"); ui.end_row();
                        ui.label("Setting");
                        egui::ComboBox::from_id_salt(("mt-p", k)).selected_text(ax.param.name()).show_ui(ui, |ui| for p in Param::ALL { if ui.selectable_label(ax.param == p, p.name()).clicked() && ax.param != p { ax.param = p; let (lo, hi) = p.range(); ax.min = f64::max(match p { Param::Speed => 600.0, Param::Power => 10.0, Param::Interval => 0.05, Param::Passes => 1.0 }, lo); ax.max = f64::min(match p { Param::Speed => 6000.0, Param::Power => 100.0, Param::Interval => 0.3, Param::Passes => 5.0 }, hi); } })
                            .response.on_hover_text("Which setting changes from square to square this way");
                        ui.end_row();
                        let (lo, hi) = ax.param.range();
                        let sp = match ax.param { Param::Speed => 10.0, Param::Interval => 0.005, _ => 0.5 };
                        let dec = if ax.param == Param::Interval { 3 } else { 0 };
                        ui.label("Min"); if ax.param == Param::Speed { super::units::speed_edit(ui, &mut ax.min, lo, hi) } else { crate::ui::feel::num(ui, egui::DragValue::new(&mut ax.min).range(lo..=hi).speed(sp).max_decimals(dec).suffix(ax.param.unit())) }.on_hover_text("Value of the first square"); ui.end_row();
                        ui.label("Max"); if ax.param == Param::Speed { super::units::speed_edit(ui, &mut ax.max, lo, hi) } else { crate::ui::feel::num(ui, egui::DragValue::new(&mut ax.max).range(lo..=hi).speed(sp).max_decimals(dec).suffix(ax.param.unit())) }.on_hover_text("Value of the last square"); ui.end_row();
                        ui.label(if k == 0 { "Height" } else { "Width" }); crate::ui::feel::num(ui, egui::DragValue::new(&mut ax.size).range(1.0..=50.0).speed(0.1).len_unit()).on_hover_text("Size of each square this way"); ui.end_row();
                        let c = if k == 0 { &mut t.center.1 } else { &mut t.center.0 };
                        ui.add_enabled(use_center, egui::Label::new(if k == 0 { "Y Center" } else { "X Center" }));
                        crate::ui::feel::num_on(ui, use_center, egui::DragValue::new(c).range(-2000.0..=2000.0).speed(0.5).len_unit()).on_hover_text("Where the middle of the test goes on the bed").on_disabled_hover_text("Set Start From to Absolute Coords (Laser panel) to place the test by its middle. With the other start points it goes where the laser is or at your origin.");
                        ui.end_row();
                    });
                }
                let ui = &mut cols[2];
                ui.strong("Laser");
                egui::Grid::new("mt-laser").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                    if ui.add(egui::Button::new("Preview").min_size(Vec2::new(150.0, 26.0))).on_hover_text("See the test as it will burn, with the time it takes").clicked() { preview = true; }
                    if ui.add_enabled(self.can(Act::Frame, s), egui::Button::new("Frame").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Trace the outside of the test with the laser off, to check where it lands").on_disabled_hover_text(self.why_off(Act::Frame, s)).clicked() { frame = true; }
                    ui.end_row();
                    if ui.add_enabled(self.can(Act::Start, s), egui::Button::new("Start").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Make and check the test job, then show the Start window").on_disabled_hover_text(self.why_off(Act::Start, s)).clicked() { start = true; }
                    self.pb(ui, Act::Pause, s);
                    ui.end_row();
                    self.pb(ui, Act::Stop, s);
                    if ui.add(egui::Button::new("Save G-code").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Save the test as a laser file instead of burning it now").clicked() { gcode = true; }
                    ui.end_row();
                });
                match t.size() { Some((w, h)) => { ui.label(format!("Output size: {w:.1} x {h:.1} mm")); } None => { ui.colored_label(Color32::from_rgb(200, 60, 40), t.problem().unwrap_or_default()); } }
                self.why_not_line(ui, s);
            });
            ui.separator();
            ui.horizontal(|ui| {
                for (k, n) in ["Edit Material Setting", "Edit Text Setting", "Edit Border Setting"].iter().enumerate() {
                    ui.vertical(|ui| {
                        if ui.button(*n).on_hover_text(["Settings for the squares: Line (cut, outlines) or Fill (engrave), and the settings that do not change across the grid", "Settings for the value labels and title", "Settings for the border that cuts the test piece out (burned last)"][k]).clicked() { self.mt.edit = Some(k); }
                        if k == 1 { ui.checkbox(&mut t.text_on, "Enable Text").on_hover_text("Burn the values beside the squares, and the title"); }
                        if k == 2 { ui.checkbox(&mut t.border_on, "Enable Border").on_hover_text("Cut a border round the test, so it comes out as one piece"); }
                    });
                }
            });
            ui.weak("Power is never above 100%. The test is burned on its own; your design is not changed.");
        });
        // The settings editor for squares, labels or border.
        if let Some(k) = self.mt.edit {
            let mut keep = true;
            let c = match k { 0 => &mut t.mat, 1 => &mut t.text, _ => &mut t.border };
            egui::Window::new(["Material setting", "Text setting", "Border setting"][k.min(2)]).fits(ctx, egui::Id::unique("mt-edit")).id(egui::Id::unique("mt-edit")).open(&mut keep).collapsible(false).resizable(false).show(ctx, |ui| {
                egui::Grid::new("mt-cut").num_columns(2).show(ui, |ui| {
                    ui.label("Mode");
                    if k == 2 { ui.label("Line (the border is always cut)"); } else { ui.horizontal(|ui| { ui.radio_value(&mut c.fill, false, "Line").on_hover_text("Burns the outlines: use for cutting and scoring"); ui.radio_value(&mut c.fill, true, "Fill").on_hover_text("Fills the area line by line: use for engraving"); }); }
                    ui.end_row();
                    ui.label("Speed"); super::units::speed_edit(ui, &mut c.speed, 1.0, 60000.0).on_hover_text("How fast the head moves while burning"); ui.end_row();
                    ui.label("Max Power"); crate::ui::feel::num(ui, egui::DragValue::new(&mut c.power).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Power at full speed (never above 100%)"); ui.end_row();
                    ui.label("Min Power"); crate::ui::feel::num(ui, egui::DragValue::new(&mut c.min_power).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Lowest power when the head slows down for corners"); ui.end_row();
                    ui.label("Passes"); crate::ui::feel::num(ui, egui::DragValue::new(&mut c.passes).range(1..=50)).on_hover_text("How many times to burn it"); ui.end_row();
                    ui.add_enabled(c.fill, egui::Label::new("Interval")); crate::ui::feel::num_on(ui, c.fill, egui::DragValue::new(&mut c.interval).range(0.02..=2.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Distance between fill lines").on_disabled_hover_text("Used by Fill only"); ui.end_row();
                    ui.label(""); ui.checkbox(&mut c.air, "Air Assist").on_hover_text("Use air assist (your air pump is switched by hand: the Start window will ask you to switch it on)"); ui.end_row();
                });
                if k == 0 { ui.weak("The setting chosen for the rows and the columns replaces the one here, square by square."); }
            });
            if !keep { self.mt.edit = None; }
        }
        if let Some(n) = pick {
            let found = preset(&n).or_else(|| user.iter().find(|(m, _)| *m == n).map(|(_, v)| v.clone()));
            if let Some(v) = found { t = v; self.mt.preset = n; }
        }
        if save { self.mt.save_name = Some(String::new()); }
        if del { let n = self.mt.preset.clone(); self.mt_user.retain(|(m, _)| *m != n); if let Err(e) = save_user(&self.mt_user) { self.message = Some(e); } self.mt.preset = PRESETS[0].into(); }
        self.mt.t = Some(t);
        // Naming a new preset; export and import go through the file window.
        match self.mt.save_name.clone().as_deref() {
            Some("export") => { self.mt.save_name = None; self.browse(Do::MtExport, None); }
            Some("import") => { self.mt.save_name = None; self.browse(Do::MtImport, None); }
            Some(_) => {
                let mut name = self.mt.save_name.clone().unwrap_or_default();
                let (mut ok, mut cancel) = (false, false);
                egui::Modal::new(egui::Id::unique("mt-name")).show(ctx, |ui| {
                    ui.label("Name for this preset");
                    ui.text_edit_singleline(&mut name);
                    let taken = PRESETS.contains(&name.trim());
                    if taken { ui.weak("That is the name of a built-in preset. Choose another."); }
                    ui.horizontal(|ui| { ok = ui.add_enabled(!name.trim().is_empty() && !taken, egui::Button::new("Save")).clicked(); cancel = ui.button("Cancel").clicked(); });
                });
                if ok {
                    let n = name.trim().to_string();
                    let v = self.mt.t.clone().unwrap_or_default();
                    self.mt_user.retain(|(m, _)| *m != n);
                    self.mt_user.push((n.clone(), v));
                    if let Err(e) = save_user(&self.mt_user) { self.message = Some(e); }
                    self.mt.preset = n; self.mt.save_name = None;
                } else if cancel { self.mt.save_name = None; } else { self.mt.save_name = Some(name); }
            }
            None => {}
        }
        if preview { self.mt_make(s, false); }
        if frame { self.mt_frame(s); }
        if start { self.mt_make(s, true); }
        if gcode { self.browse(Do::MtGcode, None); }
        if !open { self.mt.open = false; self.mt.edit = None; }
    }
}
