//! Interval Test: a row of filled squares, each with a different line spacing (interval), at one speed and power,
//! so you can see which spacing gives an even fill on your material. Burned straight from its own window (Preview,
//! Frame, Start, Save G-code); your design is not changed. Values are labelled under each square.

use super::*;
use super::mattest::Built;

#[derive(Clone, Debug, PartialEq)]
pub struct IntervalTest { pub steps: usize, pub min: f64, pub max: f64, pub speed: f64, pub power: f64, pub size: f64, pub labels: bool, pub center: (f64, f64), pub dithered: bool }
impl Default for IntervalTest {
    /// The usual starting point: 10 squares of 15 mm, 0.07 to 0.15 mm, 4200 mm/min, 20%.
    fn default() -> Self { IntervalTest { steps: 10, min: 0.07, max: 0.15, speed: 4200.0, power: 20.0, size: 15.0, labels: true, center: (200.0, 200.0), dithered: false } }
}

impl IntervalTest {
    pub fn problem(&self) -> Option<String> {
        if self.steps == 0 || self.steps > 20 { return Some("Steps: use 1 to 20.".into()); }
        if !(self.min >= 0.02 && self.max <= 2.0 && self.min <= self.max) { return Some("Intervals must be from 0.02 to 2 mm, the lowest first.".into()); }
        if !(self.size >= 2.0 && self.size <= 50.0) { return Some("Square size must be 2 to 50 mm.".into()); }
        if !(self.speed >= 1.0 && self.speed <= 60000.0) { return Some("Check the speed.".into()); }
        if !(0.0..=100.0).contains(&self.power) { return Some("Power must be 0 to 100%.".into()); }
        None
    }
    pub fn at(&self, i: usize) -> f64 { if self.steps <= 1 { self.min } else { self.min + (self.max - self.min) * i as f64 / (self.steps - 1) as f64 } }
    pub fn build(&self) -> Result<Built, String> {
        if let Some(p) = self.problem() { return Err(p); }
        let gap = (self.size * 0.15).max(1.0);
        let h = (self.size * 0.2).clamp(2.0, 4.0);
        let mut shapes = vec![];
        let mut layers = vec![];
        for i in 0..self.steps {
            let x = i as f64 * (self.size + gap);
            let y = if self.labels { h + 2.0 } else { 0.0 };
            if self.dithered {
                // Dithered Image: a mid-grey picture square, burned as dots (Stucki) with this square's line spacing.
                let l = Layer { name: format!("Interval {:.3} mm", self.at(i)), mode: Mode::Image, speed: self.speed, power: Power::saturating(self.power), interval: self.at(i), ..Default::default() };
                let n = 64;
                let o = Obj { kind: Kind::Image { w: n, h: n, px: std::sync::Arc::new(vec![128u8; n * n]), adj: Default::default(), rgb: None }, at: [self.size / n as f64, 0.0, 0.0, self.size / n as f64, x + self.size / 2.0, y + self.size / 2.0], layer: 0, group: None, locked: false, opts: Default::default() };
                let r = o.raster(&l).ok_or("The dithered square could not be made.")?;
                layers.push(l);
                shapes.push(Shape { body: Body::Image(r), layer: layers.len() - 1, group: None });
            } else {
                layers.push(Layer { name: format!("Interval {:.3} mm", self.at(i)), mode: Mode::Fill, speed: self.speed, power: Power::saturating(self.power), interval: self.at(i), ..Default::default() });
                let sq = vec![(x, y), (x + self.size, y), (x + self.size, y + self.size), (x, y + self.size), (x, y)];
                shapes.push(Shape { body: Body::Paths(vec![burnworks_job::model::Path { pts: sq, closed: true }]), layer: layers.len() - 1, group: None });
            }
        }
        let w = self.steps as f64 * (self.size + gap) - gap;
        let mut b = [0.0, 0.0, w, if self.labels { h + 2.0 } else { 0.0 } + self.size];
        let mut summary = vec![format!("{} {} squares, interval {:.3} to {:.3} mm, {:.0}% power, {}", self.steps, if self.dithered { "dithered" } else { "filled" }, self.min, self.max, self.power, super::units::speed_text(self.speed))];
        if self.labels {
            layers.push(Layer { name: "Labels".into(), mode: Mode::Line, speed: 1800.0, power: Power::saturating(30.0), ..Default::default() });
            let li = layers.len() - 1;
            for i in 0..self.steps {
                let o = Obj { kind: Kind::Text { style: crate::text::TextStyle { text: format!("{:.3}", self.at(i)), height: h, align_x: 1, align_y: 0, ..Default::default() } }, at: [1.0, 0.0, 0.0, 1.0, i as f64 * (self.size + gap) + self.size / 2.0, h], layer: li, group: None, locked: false, opts: Default::default() };
                let p = o.outlines();
                if !p.is_empty() { shapes.push(Shape { body: Body::Paths(p), layer: li, group: None }); }
            }
            b[1] = 0.0;
            summary.push("Labels: Line, 30% power, under each square".into());
        }
        let (dx, dy) = (self.center.0 - (b[0] + b[2]) / 2.0, self.center.1 - (b[1] + b[3]) / 2.0);
        for s in &mut shapes { match &mut s.body { Body::Paths(v) => for p in v { for q in &mut p.pts { q.0 += dx; q.1 += dy; } }, Body::Image(r) => { r.x += dx; r.y += dy; } } }
        Ok(Built { shapes, layers, bounds: [b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy], summary })
    }
}

#[derive(Default)]
pub struct State { pub open: bool, pub t: Option<IntervalTest> }

impl App {
    fn it_built(&mut self) -> Option<Built> {
        match self.it.t.clone().unwrap_or_default().build() { Ok(b) => Some(b), Err(e) => { self.message = Some(format!("The interval test cannot be made: {e}\n\nHow to fix it: change the numbers in the Interval Test window.")); None } }
    }
    pub(super) fn it_gcode(&mut self, p: &FsPath, s: &Snap) -> Result<(), String> { let b = self.it.t.clone().unwrap_or_default().build()?; self.test_gcode(b, p, s) }

    pub(super) fn interval_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.it.open { return; }
        let mut t = self.it.t.clone().unwrap_or_default();
        let (mut open, mut preview, mut frame, mut start, mut save) = (true, false, false, false, false);
        let use_center = self.start == 0;
        egui::Window::new("Interval Test").fits(ctx, egui::Id::unique("interval-test")).id(egui::Id::unique("interval-test")).open(&mut open).collapsible(false).resizable(false).default_pos([160.0, 140.0]).show(ctx, |ui| {
            self.ready_bar(ui, s);
            ui.label("A row of filled squares, each with a different interval (line spacing). Pick the most even fill.");
            ui.horizontal(|ui| {
                egui::Grid::new("it-g").num_columns(2).show(ui, |ui| {
                    ui.label("Steps"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.steps).range(1..=20)).on_hover_text("How many squares"); ui.end_row();
                    ui.label("Min Interval"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.min).range(0.02..=2.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Line spacing of the first square"); ui.end_row();
                    ui.label("Max Interval"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.max).range(0.02..=2.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Line spacing of the last square"); ui.end_row();
                    ui.label("Speed"); super::units::speed_edit(ui, &mut t.speed, 1.0, 60000.0).on_hover_text("Speed for every square"); ui.end_row();
                    ui.label("Power"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.power).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Power for every square (never above 100%)"); ui.end_row();
                    ui.label("Size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut t.size).range(2.0..=50.0).speed(0.2).len_unit()).on_hover_text("Width and height of each square"); ui.end_row();
                    ui.label("Fill type");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut t.dithered, false, "Simple Fill").on_hover_text("Each square is filled with straight lines");
                        ui.radio_value(&mut t.dithered, true, "Dithered Image").on_hover_text("Each square is a mid-grey picture burned as dots (Stucki): shows which spacing gives the best pictures");
                    });
                    ui.end_row();
                    ui.label(""); ui.checkbox(&mut t.labels, "Label each square").on_hover_text("Burn the interval under each square, at low power"); ui.end_row();
                    ui.add_enabled(use_center, egui::Label::new("Center X / Y"));
                    ui.horizontal(|ui| { crate::ui::feel::num_on(ui, use_center, egui::DragValue::new(&mut t.center.0).speed(0.5).len_unit()); crate::ui::feel::num_on(ui, use_center, egui::DragValue::new(&mut t.center.1).speed(0.5).len_unit()); })
                        .response.on_disabled_hover_text("Set Start From to Absolute Coords (Laser panel) to place the test by its middle");
                    ui.end_row();
                });
                ui.vertical(|ui| {
                    preview = ui.add(egui::Button::new("Preview").min_size(Vec2::new(150.0, 26.0))).on_hover_text("See the test as it will burn, with the time it takes").clicked();
                    frame = ui.add_enabled(self.can(Act::Frame, s), egui::Button::new("Frame").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Trace the outside of the test with the laser off").on_disabled_hover_text(self.why_off(Act::Frame, s)).clicked();
                    start = ui.add_enabled(self.can(Act::Start, s), egui::Button::new("Start").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Make and check the test job, then show the Start window").on_disabled_hover_text(self.why_off(Act::Start, s)).clicked();
                    self.pb(ui, Act::Stop, s);
                    save = ui.add(egui::Button::new("Save G-code").min_size(Vec2::new(150.0, 26.0))).on_hover_text("Save the test as a laser file").clicked();
                });
            });
            match t.problem() { Some(p) => { ui.colored_label(Color32::from_rgb(200, 60, 40), p); } None => { if let Ok(b) = t.build() { ui.weak(format!("Output size: {:.1} x {:.1} mm. Power is never above 100%.", b.bounds[2] - b.bounds[0], b.bounds[3] - b.bounds[1])); } } }
            self.why_not_line(ui, s);
        });
        self.it.t = Some(t);
        if preview { if let Some(b) = self.it_built() { self.test_make(b, s, false); } }
        if frame { if let Some(b) = self.it_built() { self.frame_box(b.bounds, s, true); } }
        if start { if let Some(b) = self.it_built() { self.an.made = self.it.t.as_ref().map(|t| (b.summary.clone(), super::analyzer_ui::from_interval(t))); self.test_make(b, s, true); } }
        if save { self.browse(Do::ItGcode, None); }
        if !open { self.it.open = false; }
    }
}
