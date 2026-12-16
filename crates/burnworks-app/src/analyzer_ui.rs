//! Laser Tools > Material Analyzer. My tests: the squares of each burned material test, to say what each one did and
//! save the best as your recommended settings. Find settings: your own results and the built-in table of makers'
//! settings, for any material and thickness. The sums are in analyzer.rs.

use super::analyzer::*;
use super::mattest::{Cut, MatTest};
use super::*;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "material-tests.json";

/// Kept between starts (material-tests.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub tests: Vec<Tested>,
    /// 0 My tests, 1 Find settings.
    pub tab: u8,
    /// What the next material test is burned on (the Material Test window).
    pub material: String, pub thickness: f64,
    /// Find settings: the words looked for, the thickness, and which use is shown (None: all).
    pub find: String, pub find_thick: f64, pub find_use: Option<Use>,
}
impl Default for Saved { fn default() -> Self { Saved { tests: vec![], tab: 0, material: String::new(), thickness: 3.0, find: String::new(), find_thick: 3.0, find_use: None } } }

#[derive(Default)]
pub struct State {
    pub open: bool,
    pub saved: Saved,
    /// As last written, to write only when something changed.
    written: Saved,
    /// The test shown (its id) and the squares picked.
    pub shown: Option<u64>,
    pub sel: Vec<usize>,
    /// First square of a drag over several.
    from: Option<usize>,
    /// A test job waiting in the Start window (what that window says about it, and the test), then the one burning.
    pub made: Option<(Vec<String>, MatTest)>,
    pub burning: Option<MatTest>,
    del_ask: bool,
    /// A window to bring in front of the others.
    raise: Option<egui::Id>,
    /// What was just done, shown at the bottom.
    said: String,
}

/// The tests in saved data, leaving out any that cannot be read (one bad test never loses the others).
pub fn read_tests(v: &serde_json::Value) -> Vec<Tested> {
    v.as_array().map(|a| a.iter().filter_map(|t| serde_json::from_value::<Tested>(t.clone()).ok()).filter_map(|mut t| t.repair().then_some(t)).collect()).unwrap_or_default()
}

impl State {
    pub fn load() -> State {
        let mut v: serde_json::Value = panels::load_json(FILE);
        let tests = read_tests(&v["tests"]);
        if let Some(o) = v.as_object_mut() { o.remove("tests"); }
        let mut saved: Saved = serde_json::from_value(v).unwrap_or_default();
        for t in [&mut saved.thickness, &mut saved.find_thick] { if !(t.is_finite() && (0.0..=500.0).contains(t)) { *t = 3.0; } }
        saved.tests = tests;
        State { shown: saved.tests.last().map(|t| t.id), written: saved.clone(), saved, ..Default::default() }
    }
    /// Writes the tests when something changed.
    pub fn keep(&mut self) { if self.saved != self.written { panels::save_json(FILE, &self.saved); self.written = self.saved.clone(); } }
    fn next_id(&self) -> u64 { self.saved.tests.iter().map(|t| t.id).max().unwrap_or(0) + 1 }
    /// Adds tests from a file, leaving out those already here.
    pub fn merge(&mut self, v: Vec<Tested>) -> usize {
        let mut n = 0;
        for mut t in v {
            let id = t.id;
            if self.saved.tests.iter().any(|x| { t.id = x.id; *x == t }) { continue; }
            t.id = if self.saved.tests.iter().any(|x| x.id == id) || id == 0 { self.next_id() } else { id };
            self.saved.tests.push(t); n += 1;
        }
        self.keep();
        n
    }
    pub fn replace(&mut self, v: Vec<Tested>) { self.saved.tests.clear(); self.sel.clear(); self.merge(v); self.shown = self.saved.tests.last().map(|t| t.id); self.keep(); }
}

/// How a square is drawn: fill, text colour and a mark (so it does not depend on colour alone).
fn face(c: &Cell, what: Use) -> (Color32, Color32, &'static str) {
    let (w, k) = (Color32::WHITE, Color32::from_rgb(30, 30, 30));
    if what == Use::Cut {
        return match c.out { Out::Unknown => (Color32::from_gray(150), k, "?"), Out::No => (Color32::from_rgb(190, 70, 55), w, "x"), Out::Partly => (Color32::from_rgb(235, 175, 60), k, "~"), Out::Full => match c.look { Look::Burnt => (Color32::from_rgb(60, 110, 60), w, "OK"), Look::Dark => (Color32::from_rgb(70, 150, 75), w, "OK"), _ => (Color32::from_rgb(90, 190, 100), k, "OK") } };
    }
    match c.look { Look::Unknown => (Color32::from_gray(150), k, "?"), Look::Nothing => (Color32::from_rgb(240, 228, 205), k, "0"), Look::Light => (Color32::from_rgb(222, 190, 145), k, "-"), Look::Good => (Color32::from_rgb(90, 190, 100), k, "OK"), Look::Dark => (Color32::from_rgb(110, 70, 40), w, "+"), Look::Burnt => (Color32::from_rgb(35, 28, 25), w, "++") }
}

/// A length that may not have been measured (0).
fn measured(ui: &mut egui::Ui, v: &mut f64, hi: f64) -> egui::Response {
    feel::num(ui, egui::DragValue::new(v).range(0.0..=hi).speed(0.01).custom_formatter(|v, _| if v <= 0.0 { "not measured".into() } else { units::len_text(v) }).custom_parser(read_measured))
}
/// Reads what was typed. Words left over from "not measured" do not matter (a double-click picks only one of them).
fn read_measured(s: &str) -> Option<f64> { let t = s.to_lowercase().replace("not", " ").replace("measured", " "); if t.trim().is_empty() { Some(0.0) } else { units::parse_len(&t) } }

impl App {
    /// Everything known: your tests, your library, then the makers' table.
    pub(super) fn known_rows(&self) -> Vec<Row> {
        let mut v: Vec<Row> = vec![];
        for t in self.an.saved.tests.iter().rev().filter(|t| !t.practice && !t.material.trim().is_empty()) {
            if let Some(b) = t.best() { let c = t.cut(b); v.push(Row { material: t.material.trim().into(), thickness: t.thickness, what: t.what, power: c.power, speed: c.speed, passes: c.passes, interval: if c.fill { c.interval } else { 0.0 }, src: Src::Test(t.id), note: t.date.clone() }); }
        }
        for e in &self.library {
            let Ok(l) = files::layer_from_json(e.layer.clone()) else { continue };
            let what = match l.mode { Mode::Image => Use::Photo, Mode::Line if e.title.to_lowercase().contains("cut") => Use::Cut, Mode::Line => Use::Line, _ => Use::Engrave };
            v.push(Row { material: e.material.clone(), thickness: e.thickness, what, power: l.power.percent(), speed: l.speed, passes: l.passes, interval: if what == Use::Engrave || what == Use::Photo { l.interval } else { 0.0 }, src: Src::Library, note: e.title.clone() });
        }
        v.extend_from_slice(makers_table());
        v
    }
    /// Every material name known, once each, in order.
    fn material_names(&self) -> Vec<String> {
        let mut n: Vec<String> = self.an.saved.tests.iter().map(|t| t.material.trim().to_string()).chain(self.library.iter().map(|e| e.material.trim().to_string())).chain(makers_table().iter().map(|r| r.material.clone())).filter(|m| !m.is_empty()).collect();
        n.sort_by_key(|m| m.to_lowercase());
        n.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        n
    }
    /// A material name: typed, or picked from the names known that contain what is typed.
    pub(super) fn material_box(&self, ui: &mut egui::Ui, salt: &str, name: &mut String) {
        ui.add(egui::TextEdit::singleline(name).desired_width(170.0).hint_text("such as Basswood")).on_hover_text("The material. Type any name, or pick one from the list beside it.");
        let names = self.material_names();
        egui::ComboBox::from_id_salt(salt).width(24.0).selected_text("").height(320.0).show_ui(ui, |ui| {
            // What is typed narrows the list, unless it is a name already (then you are choosing another).
            let all = names.iter().any(|n| n.eq_ignore_ascii_case(name.trim())) || !names.iter().any(|n| matches_words(n, name));
            let typed = name.clone();
            for n in names.iter().filter(|n| all || matches_words(n, &typed)) { if ui.selectable_label(n.eq_ignore_ascii_case(name.trim()), n).clicked() { *name = n.clone(); } }
        }).response.on_hover_text("Pick a material name");
    }

    /// Opens the Material Analyzer (0 My tests, 1 Find settings) in front of the other windows.
    pub(super) fn show_analyzer(&mut self, tab: Option<u8>) {
        if let Some(t) = tab { self.an.saved.tab = t; }
        self.an.open = true; self.an.raise = Some(egui::Id::unique("mat-analyzer"));
    }
    fn show_mat_test(&mut self) { self.mt.open = true; self.an.raise = Some(egui::Id::unique("mat-test")); }
    /// The Start window's START BURNING was pressed: remember it if the job is a test.
    pub(super) fn analyzer_started(&mut self) {
        self.an.burning = match (&self.ready_info, self.an.made.take()) { (Some(i), Some((said, t))) if *i == said => Some(t), _ => None };
    }
    /// A job finished. A material test opens here, ready to be judged.
    pub(super) fn analyzer_finished(&mut self) {
        let Some(t) = self.an.burning.take() else { return };
        let practice = self.laser.as_ref().is_some_and(|l| l.pretend);
        self.analyzer_add(t, practice);
        self.show_analyzer(Some(0));
    }
    /// Adds a burned test to the list and shows it.
    pub(super) fn analyzer_add(&mut self, t: MatTest, practice: bool) {
        let mut n = Tested::new(self.an.next_id(), t);
        let d = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
        n.date = format!("{:04}-{:02}-{:02} {:02}:{:02}", d.year(), d.month() as u8, d.day(), d.hour(), d.minute());
        n.laser = if practice { "Practice laser".into() } else { self.device_name.clone() };
        n.practice = practice;
        n.material = self.an.saved.material.trim().into();
        n.thickness = self.an.saved.thickness;
        self.an.shown = Some(n.id); self.an.sel.clear(); self.an.saved.tab = 0; self.an.said.clear();
        self.an.saved.tests.push(n);
        self.an.keep();
    }
    /// Saves settings in the Material Library under the material, thickness and use. One already there is replaced,
    /// and layers linked to it follow.
    pub(super) fn recommend(&mut self, r: &Row) {
        let e = panels::MatEntry { material: r.material.trim().into(), thickness: r.thickness, title: r.what.title().into(), layer: files::layer_to_json(&r.layer()) };
        let key = panels::lib_key(&e);
        match self.library.iter().position(|x| panels::lib_key(x).eq_ignore_ascii_case(&key)) {
            Some(i) => {
                let old = panels::lib_key(&self.library[i]);
                self.library[i] = e.clone();
                let linked: Vec<usize> = self.ed.doc.lib_links.iter().filter(|(_, k)| *k == old).map(|x| x.0).collect();
                if !linked.is_empty() { self.ed.keep(); }
                for l in linked { self.apply_entry(&e, l); }
                for x in self.ed.doc.lib_links.iter_mut().filter(|(_, k)| *k == old) { x.1 = key.clone(); }
                self.lib_sel = Some(i);
            }
            None => { self.library.push(e); self.lib_sel = Some(self.library.len() - 1); }
        }
        panels::save_json("materials.json", &self.library);
        self.an.said = format!("Saved in your Material Library: {} {}, {}.", r.material.trim(), units::len_text(r.thickness), r.what.title());
    }
    /// Puts settings on the current layer (one undo step).
    pub(super) fn use_row(&mut self, r: &Row) {
        let cur = self.layer.min(BURN_LAYERS - 1);
        let e = panels::MatEntry { material: r.material.clone(), thickness: r.thickness, title: r.what.title().into(), layer: files::layer_to_json(&r.layer()) };
        self.ed.keep(); self.apply_entry(&e, cur); self.ed.doc.lib_links.retain(|(l, _)| *l != cur);
        self.an.said = format!("Layer {cur:02} now has: {}. Undo puts the old settings back.", describe(&r.cut(false)));
    }
    /// The buttons for a setting: use it, save it, or burn a test around it.
    fn row_buttons(&mut self, ui: &mut egui::Ui, r: &Row) {
        let cur = self.layer.min(BURN_LAYERS - 1);
        if ui.button(format!("Use on layer {cur:02}")).on_hover_text("Copies these settings to the layer you are drawing on").clicked() { self.use_row(r); }
        if ui.button("Save to my library").on_hover_text("Keeps these as your recommended settings for this material and thickness, in the Material Library").clicked() { self.recommend(r); }
        if ui.button("Test around it").on_hover_text("Fills in the Material Test window with slower, faster, weaker and stronger squares around these settings. Nothing burns until you press Start there.").clicked() {
            self.an.saved.material = r.material.clone(); if r.thickness > 0.0 { self.an.saved.thickness = r.thickness; } else if self.an.saved.find_thick > 0.0 { self.an.saved.thickness = self.an.saved.find_thick; }
            let center = self.mt.t.as_ref().map(|t| t.center);
            let mut t = test_around(r);
            if let Some(c) = center { t.center = c; }
            if self.mt.t.is_none() { self.mt_user = mattest::load_user(); }
            self.mt.t = Some(t); self.mt.preset = "(around a setting)".into(); self.show_mat_test();
        }
    }

    pub(super) fn analyzer_window(&mut self, ctx: &egui::Context) {
        if self.an.open {
            let mut open = true;
            let id = egui::Id::unique("mat-analyzer");
            egui::Window::new("Material Analyzer").fits(ctx, id).id(id).open(&mut open).collapsible(false).resizable(false).default_pos([60.0, 60.0]).show(ctx, |ui| {
                ui.set_width(820.0f32.min(ui.ctx().content_rect().width() - 40.0));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.an.saved.tab, 0, "My tests").on_hover_text("Say what each square of a burned material test did, and keep the best settings");
                    ui.selectable_value(&mut self.an.saved.tab, 1, "Find settings").on_hover_text("Look up settings for a material and thickness: your own results first, then what laser makers publish");
                });
                ui.separator();
                if self.an.saved.tab == 0 { self.my_tests(ui); } else { self.find_settings(ui); }
                if !self.an.said.is_empty() { ui.separator(); ui.label(RichText::new(self.an.said.clone()).strong()); }
            });
            if !open { self.an.open = false; self.an.said.clear(); self.an.del_ask = false; }
        }
        if let Some(id) = self.an.raise.take() { ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, id)); }
        // While something is dragged or typed it keeps changing: write once it settles.
        if !ctx.input(|i| i.pointer.any_down()) { self.an.keep(); }
    }

    fn my_tests(&mut self, ui: &mut egui::Ui) {
        let mut add = false;
        ui.horizontal_wrapped(|ui| {
            let cur = self.an.saved.tests.iter().find(|t| Some(t.id) == self.an.shown).map(|t| t.name()).unwrap_or_else(|| "(no tests yet)".into());
            egui::ComboBox::from_id_salt("an-test").width(330.0).selected_text(cur).show_ui(ui, |ui| {
                for t in self.an.saved.tests.iter().rev() { if ui.selectable_label(self.an.shown == Some(t.id), t.name()).clicked() { self.an.shown = Some(t.id); self.an.sel.clear(); self.an.del_ask = false; self.an.said.clear(); } }
            }).response.on_hover_text("Your burned tests, newest first. A finished Material Test or Interval Test is added by itself.");
            add = ui.button("Add a test").on_hover_text("For a test burned earlier, or from a saved laser file: adds one with the numbers now in the Material Test window").clicked();
            let has = self.an.shown.is_some();
            if ui.add_enabled(has, egui::Button::new("Copy as table")).on_hover_text("Copies every square of this test, to paste into a spreadsheet").clicked() {
                if let Some(t) = self.an.saved.tests.iter().find(|t| Some(t.id) == self.an.shown) { ui.ctx().copy_text(t.table()); self.an.said = "Copied. Paste it into a spreadsheet with Ctrl+V.".into(); }
            }
            if !self.an.del_ask { if ui.add_enabled(has, egui::Button::new("Delete")).on_hover_text("Deletes this test (asks first). Settings you saved from it stay in the Material Library.").clicked() { self.an.del_ask = true; } }
            else {
                ui.label("Delete this test?");
                if ui.button("Yes, delete it").clicked() { let id = self.an.shown; self.an.saved.tests.retain(|t| Some(t.id) != id); self.an.shown = self.an.saved.tests.last().map(|t| t.id); self.an.sel.clear(); self.an.del_ask = false; }
                if ui.button("Keep it").clicked() { self.an.del_ask = false; }
            }
        });
        if add { let t = self.mt.t.clone().unwrap_or_default(); if let Some(p) = t.problem() { self.an.said = format!("The Material Test window's numbers cannot be used: {p}"); } else { self.analyzer_add(t, false); } }
        let Some(k) = self.an.saved.tests.iter().position(|t| Some(t.id) == self.an.shown) else {
            ui.add_space(8.0);
            ui.label("Burn a test with Laser Tools > Material Test. When it finishes, it opens here and you say what each square did. BurnWorks then finds the best settings, and you can save them as your own.");
            ui.label("No test yet? Find settings has starting points for many materials.");
            if ui.button("Open Material Test").clicked() { self.show_mat_test(); }
            return;
        };
        let mut t = self.an.saved.tests[k].clone();
        if t.practice { ui.colored_label(Color32::from_rgb(200, 120, 20), "Burned on the practice laser, so there is nothing real to judge. You can try the screen out; it never counts as a result."); }
        ui.horizontal_wrapped(|ui| {
            ui.label("Material"); self.material_box(ui, "an-mat", &mut t.material);
            ui.label("Thickness"); feel::num(ui, egui::DragValue::new(&mut t.thickness).range(0.0..=500.0).speed(0.1).max_decimals(2).len_unit());
            ui.label("Type");
            egui::ComboBox::from_id_salt("an-use").selected_text(t.what.name()).show_ui(ui, |ui| for u in Use::ALL { ui.selectable_value(&mut t.what, u, u.name()); }).response.on_hover_text("Cut: goes through. Engrave: filled areas. Line / writing: thin lines on the surface.");
        });
        let (kind, why) = kind_of(&t.t);
        ui.weak(format!("BurnWorks found: {}, because {why}.", kind.name()));
        ui.horizontal(|ui| { ui.label("Laser"); ui.add(egui::TextEdit::singleline(&mut t.laser).desired_width(150.0)); ui.label("Notes"); ui.add(egui::TextEdit::singleline(&mut t.note).desired_width(380.0).hint_text("batch, supplier, focus, air pump...")); });
        ui.add_space(4.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| self.squares(ui, &t));
            // No dividing line: it would stretch the window to the height of the screen.
            ui.add_space(14.0);
            ui.vertical(|ui| { self.judge(ui, &mut t); ui.add_space(10.0); self.verdict(ui, &t); });
        });
        if let Some(x) = self.an.saved.tests.get_mut(k).filter(|x| x.id == t.id) { *x = t; }
    }

    /// What the test says, and the buttons to keep its best square.
    fn verdict(&mut self, ui: &mut egui::Ui, t: &Tested) {
        ui.strong("What this test says");
        ui.label(t.advice());
        if let Some(kerf) = t.kerf().filter(|_| t.what == Use::Cut) { ui.label(format!("Kerf: {}. For parts that must fit, set the layer's Kerf Offset to half of it: {}.", units::len_text(kerf), units::len_text(kerf / 2.0))); }
        if let Some(b) = t.best() {
            let c = t.cut(b);
            let r = Row { material: t.material.trim().into(), thickness: t.thickness, what: t.what, power: c.power, speed: c.speed, passes: c.passes, interval: if c.fill { c.interval } else { 0.0 }, src: Src::Test(t.id), note: String::new() };
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!r.material.is_empty() && !t.practice, egui::Button::new(RichText::new("Save as my recommended settings").strong())).on_hover_text("Keeps the best square in your Material Library for this material and thickness. Other thicknesses are worked out from it.").on_disabled_hover_text(if t.practice { "The practice laser burns nothing real, so there is nothing to recommend." } else { "Fill in the material first." }).clicked() { self.recommend(&r); }
                let cur = self.layer.min(BURN_LAYERS - 1);
                if ui.button(format!("Use on layer {cur:02}")).on_hover_text("Copies the best square's settings to the layer you are drawing on").clicked() { self.use_row(&r); }
            });
        }
    }

    /// The test as it lies on the bed: click, Ctrl-click or drag over squares; a label picks its whole row or column.
    fn squares(&mut self, ui: &mut egui::Ui, t: &Tested) {
        let (rows, cols) = (t.t.rows.count, t.t.cols.count);
        let (lab_w, lab_h) = (52.0, 20.0);
        let cell = ((440.0 - lab_w) / cols as f32).min(360.0 / rows as f32).clamp(17.0, 46.0);
        let (resp, p) = ui.allocate_painter(Vec2::new(lab_w + cell * cols as f32 + 2.0, lab_h + cell * rows as f32 + 2.0), Sense::click_and_drag());
        let o = resp.rect.min;
        let text = ui.visuals().text_color();
        let at = |i: usize| Rect::from_min_size(Pos2::new(o.x + lab_w + (i % cols) as f32 * cell, o.y + lab_h + (i / cols) as f32 * cell), Vec2::splat(cell)).shrink(1.0);
        let num = |q: mattest::Param, v: f64| q.text(v);
        // Every label when there is room, otherwise every second one.
        let step = if cell < 26.0 { 2 } else { 1 };
        for j in (0..cols).step_by(step) { p.text(Pos2::new(at(j).center().x, o.y + lab_h - 3.0), Align2::CENTER_BOTTOM, num(t.t.cols.param, t.t.cols.at(j)), FontId::proportional(11.0), text); }
        for i in 0..rows { p.text(Pos2::new(o.x + lab_w - 5.0, at(i * cols).center().y), Align2::RIGHT_CENTER, num(t.t.rows.param, t.t.rows.at(i)), FontId::proportional(11.0), text); }
        let best = t.best();
        for (i, c) in t.cells.iter().enumerate() {
            let (fill, ink, mark) = face(c, t.what);
            let r = at(i);
            p.rect_filled(r, CornerRadius::same(2), fill);
            p.text(r.center(), Align2::CENTER_CENTER, mark, FontId::proportional((cell * 0.4).clamp(9.0, 14.0)), ink);
            if best == Some(i) { p.rect_stroke(r, CornerRadius::same(2), Stroke::new(3.0, Color32::from_rgb(255, 200, 0)), StrokeKind::Inside); }
            if self.an.sel.contains(&i) { p.rect_stroke(r.expand(1.0), CornerRadius::same(2), Stroke::new(2.0, ui.visuals().selection.bg_fill), StrokeKind::Outside); p.rect_stroke(r.shrink(3.0), CornerRadius::same(1), Stroke::new(1.5, Color32::WHITE), StrokeKind::Inside); }
        }
        let cell_at = |q: Pos2| { let (x, y) = ((q.x - o.x - lab_w) / cell, (q.y - o.y - lab_h) / cell); ((x >= 0.0 && x < cols as f32).then_some(x as usize), (y >= 0.0 && y < rows as f32).then_some(y as usize)) };
        let more = ui.input(|i| i.modifiers.command || i.modifiers.shift);
        if resp.drag_started() { if let Some((Some(x), Some(y))) = ui.input(|i| i.pointer.press_origin()).map(cell_at) { self.an.from = Some(y * cols + x); } }
        if let (Some(f), true, Some(q)) = (self.an.from, resp.dragged(), resp.interact_pointer_pos()) {
            let x = (((q.x - o.x - lab_w) / cell).max(0.0) as usize).min(cols - 1);
            let y = (((q.y - o.y - lab_h) / cell).max(0.0) as usize).min(rows - 1);
            let (fx, fy) = (f % cols, f / cols);
            self.an.sel = (0..rows * cols).filter(|i| (fx.min(x)..=fx.max(x)).contains(&(i % cols)) && (fy.min(y)..=fy.max(y)).contains(&(i / cols))).collect();
        }
        if resp.drag_stopped() { self.an.from = None; }
        if resp.clicked() { if let Some(q) = resp.interact_pointer_pos() {
            let pick: Vec<usize> = match cell_at(q) { (Some(x), Some(y)) => vec![y * cols + x], (Some(x), None) => (0..rows).map(|y| y * cols + x).collect(), (None, Some(y)) => (0..cols).map(|x| y * cols + x).collect(), _ => (0..rows * cols).collect() };
            if !more { self.an.sel = pick; }
            else if pick.iter().all(|i| self.an.sel.contains(i)) { self.an.sel.retain(|i| !pick.contains(i)); }
            else { for i in pick { if !self.an.sel.contains(&i) { self.an.sel.push(i); } } }
        } }
        if let Some((Some(x), Some(y))) = resp.hover_pos().map(cell_at) {
            let i = y * cols + x;
            let c = &t.cells[i];
            let mut s = describe(&t.cut(i));
            if c.out != Out::Unknown { s.push_str(&format!("\n{}", c.out.name())); }
            if c.look != Look::Unknown { s.push_str(&format!("\n{}", c.look.name(t.what))); }
            if c.depth > 0.0 { s.push_str(&format!("\nDepth {}", units::len_text(c.depth))); }
            if c.kerf > 0.0 { s.push_str(&format!("\nKerf {}", units::len_text(c.kerf))); }
            if !c.note.is_empty() { s.push_str(&format!("\n{}", c.note)); }
            resp.on_hover_text_at_pointer(s);
        }
        ui.weak(format!("{}{} across, {}{} down, as on the burned piece.\nThe yellow frame is the best square.", t.t.cols.param.name(), units_of(t.t.cols.param), t.t.rows.param.name(), units_of(t.t.rows.param)));
        ui.weak(if t.what == Use::Cut { "OK cut out, ~ partly, x not through, ? not checked" } else { "OK just right, 0 no mark, - too light, + too dark, ++ burnt, ? not checked" });
    }

    /// The picked squares: what they did.
    fn judge(&mut self, ui: &mut egui::Ui, t: &mut Tested) {
        let sel: Vec<usize> = self.an.sel.iter().copied().filter(|i| *i < t.cells.len()).collect();
        ui.strong(format!("{} of {} squares checked", t.judged(), t.cells.len()));
        let Some(&first) = sel.first() else {
            ui.label("Pick a square on the left:\n- click one\n- drag over several\n- Ctrl-click to add one\n- click a label for its whole row or column\n- click the corner for all of them");
            return;
        };
        if sel.len() == 1 { ui.label(describe(&t.cut(first))); } else { ui.label(format!("{} squares picked: what you choose goes on all of them.", sel.len())); }
        let c0 = t.cells[first].clone();
        ui.add_space(4.0);
        if t.what == Use::Cut {
            ui.label("Did the whole square cut out?");
            ui.horizontal_wrapped(|ui| for o in Out::PICK {
                let on = sel.iter().all(|&i| t.cells[i].out == o);
                if ui.selectable_label(on, o.name()).clicked() { for &i in &sel { t.cells[i].out = if on { Out::Unknown } else { o }; } }
            });
        }
        ui.label(if t.what == Use::Cut { "How does the edge of the cut look?" } else { "What does it look like?" });
        ui.horizontal_wrapped(|ui| for &l in Look::choices(t.what) {
            let on = sel.iter().all(|&i| t.cells[i].look == l);
            if ui.selectable_label(on, l.name(t.what)).clicked() { for &i in &sel { t.cells[i].look = if on { Look::Unknown } else { l }; } }
        });
        egui::Grid::new("an-cell").num_columns(2).show(ui, |ui| {
            let (mut d, mut k, mut n) = (c0.depth, c0.kerf, c0.note);
            ui.label("Burn depth");
            if measured(ui, &mut d, 100.0).on_hover_text("How deep it burned. For a square that did not cut out, BurnWorks works out how many passes it needs. 0 = not measured.").changed() { for &i in &sel { t.cells[i].depth = d; } }
            ui.end_row();
            if t.what != Use::Engrave && t.what != Use::Photo {
                ui.label("Kerf width");
                if measured(ui, &mut k, 5.0).on_hover_text("How wide the burned line is. For a square that cut out: the hole's width minus the piece's width, divided by 2. 0 = not measured.").changed() { for &i in &sel { t.cells[i].kerf = k; } }
                ui.end_row();
            }
            ui.label("Note");
            if ui.add(egui::TextEdit::singleline(&mut n).desired_width(170.0)).changed() { for &i in &sel { t.cells[i].note = n.clone(); } }
            ui.end_row();
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if sel.len() == 1 { let on = t.pick == Some(first); if ui.selectable_label(on, "This is the best one").on_hover_text("Your own choice comes before the one BurnWorks finds. Click again to let BurnWorks choose.").clicked() { t.pick = if on { None } else { Some(first) }; } }
            if ui.button("Clear").on_hover_text("Forget what was said about the picked squares").clicked() { for &i in &sel { t.cells[i] = Cell::default(); } if t.pick.is_some_and(|p| sel.contains(&p)) { t.pick = None; } }
        });
    }

    fn find_settings(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut name = std::mem::take(&mut self.an.saved.find);
            ui.label("Material"); self.material_box(ui, "an-find", &mut name);
            self.an.saved.find = name;
            ui.label("Thickness"); feel::num(ui, egui::DragValue::new(&mut self.an.saved.find_thick).range(0.0..=100.0).speed(0.1).max_decimals(2).len_unit());
            ui.label("For");
            let u = &mut self.an.saved.find_use;
            ui.selectable_value(u, None, "All");
            for x in Use::ALL { ui.selectable_value(u, Some(x), x.name()); }
        });
        let rows = self.known_rows();
        let (find, thick, only) = (self.an.saved.find.trim().to_string(), self.an.saved.find_thick, self.an.saved.find_use);
        // The material meant: its whole name, or the only one that fits what is typed.
        let exact = rows.iter().find(|r| r.material.eq_ignore_ascii_case(&find)).map(|r| r.material.clone());
        let mut fits: Vec<&Row> = rows.iter().filter(|r| only.is_none_or(|u| u == r.what) && match &exact { Some(m) => r.material.eq_ignore_ascii_case(m), None => matches_words(&r.material, &find) }).collect();
        let the = exact.or_else(|| { let m = fits.first()?.material.clone(); (!find.is_empty() && fits.iter().all(|r| r.material.eq_ignore_ascii_case(&m))).then_some(m) });
        // A name nobody lists still gets advice from its family (a wood you named yourself).
        let the = the.or_else(|| (fits.is_empty() && find.len() > 2).then(|| find.clone()));
        ui.add_space(4.0);
        if let Some(m) = &the {
            ui.strong(format!("{m}, {}: start with", units::len_text(thick)));
            let mut any = false;
            for u in Use::ALL.into_iter().filter(|u| only.is_none_or(|o| o == *u)) {
                let Some((r, how)) = suggest(&rows, m, thick, u) else { continue };
                any = true;
                ui.horizontal_wrapped(|ui| { ui.allocate_ui_with_layout(Vec2::new(90.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.set_min_width(90.0); ui.label(RichText::new(u.name()).strong()); }); ui.label(RichText::new(describe(&r.cut(false))).strong()); self.row_buttons(ui, &r); });
                ui.horizontal_wrapped(|ui| { ui.add_space(98.0); ui.weak(how); if !r.note.is_empty() { ui.weak(format!("({})", r.note)); } });
            }
            if !any { ui.label("Nothing is known close to this thickness. See the list below, or burn a test."); }
            ui.separator();
        } else if find.is_empty() { ui.label("Type or pick a material to see what to start with. The list below is everything known."); ui.separator(); }
        fits.sort_by(|a, b| b.src.mine().cmp(&a.src.mine()).then_with(|| a.material.to_lowercase().cmp(&b.material.to_lowercase())).then((a.what as u8).cmp(&(b.what as u8))).then(a.thickness.total_cmp(&b.thickness)));
        if fits.is_empty() { ui.label(format!("No settings for \"{find}\". Try a shorter word, or burn a material test.")); }
        let mut chosen: Option<String> = None;
        let mut used: Option<Row> = None;
        let h = (ui.ctx().content_rect().height() - if the.is_some() { 500.0 } else { 330.0 }).clamp(120.0, 340.0);
        egui::ScrollArea::vertical().id_salt("an-rows").max_height(h).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("an-list").num_columns(9).striped(true).spacing([12.0, 4.0]).show(ui, |ui| {
                for n in ["Material", "Thickness", "For", "Power", "Speed", "Passes", "Lines", "From", ""] { ui.strong(n); }
                ui.end_row();
                for r in &fits {
                    if ui.link(&r.material).on_hover_text("Show only this material").clicked() { chosen = Some(r.material.clone()); }
                    ui.label(if r.thickness > 0.0 { units::len_text(r.thickness) } else { "any".into() });
                    ui.label(r.what.name());
                    ui.label(format!("{:.0}%", r.power));
                    ui.label(units::speed_text(r.speed));
                    ui.label(r.passes.to_string());
                    ui.label(if r.interval > 0.0 { units::len_text(r.interval) } else { String::new() });
                    let s = RichText::new(r.src.name());
                    ui.label(if r.src.mine() { s.strong() } else { s }).on_hover_text(if r.note.is_empty() { r.src.about().to_string() } else { format!("{}\n{}", r.src.about(), r.note) });
                    if ui.small_button("Use").on_hover_text(format!("Copies these settings to layer {:02}", self.layer.min(BURN_LAYERS - 1))).clicked() { used = Some((*r).clone()); }
                    ui.end_row();
                }
            });
        });
        ui.weak(format!("{} settings shown. The makers' numbers are starting points for 10 W diode lasers: test on scrap first. Never cut PVC or vinyl (it gives off poisonous chlorine gas), and never leave a cut alone.", fits.len()));
        if let Some(m) = chosen { self.an.saved.find = m; }
        if let Some(r) = used { self.use_row(&r); }
    }
}
fn units_of(p: mattest::Param) -> String { let u = p.unit().trim(); if u.is_empty() { String::new() } else { format!(" ({u})") } }

/// An Interval Test as a grid of one row, so it can be judged in the same way.
pub fn from_interval(t: &interval::IntervalTest) -> MatTest {
    use super::mattest::{Axis, Param};
    MatTest {
        title: String::new(),
        rows: Axis { count: 1, param: Param::Passes, min: 1.0, max: 1.0, size: t.size },
        cols: Axis { count: t.steps, param: Param::Interval, min: t.min, max: t.max, size: t.size },
        center: t.center, mat: Cut { fill: true, speed: t.speed, power: t.power, min_power: t.power, passes: 1, interval: t.min, air: false },
        ..MatTest::default()
    }
}
