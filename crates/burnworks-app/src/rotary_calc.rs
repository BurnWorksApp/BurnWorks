//! Rotary Setup's calculator: from the rotary's motor, microstepping and gearing, how far the laser thinks it moved
//! in one turn (Travel per rotation: BurnWorks scales the job, nothing is written), or the steps per mm that make
//! one millimetre on the axis one millimetre round the object or roller (written into the laser's $101 or $103,
//! with the old value kept so it can be put back for flat burning).
use super::feel::num;
use super::App;
use crate::laser::Snap;
use eframe::egui::{self, RichText};

/// The laser setting holding an axis's steps per mm (GRBL: $100 X, $101 Y, $102 Z; A is $103 on grblHAL and others).
pub fn steps_setting(axis: char) -> u32 { if axis == 'A' { 103 } else { 101 } }

/// Motor steps for one full turn of the rotary: motor steps x microstepping x motor turns per rotary turn.
pub fn steps_per_turn(motor: u32, micro: u32, gear: f64) -> f64 { motor as f64 * micro as f64 * gear }

/// How far the laser thinks the axis moved in one rotary turn, with its steps per mm as they are (mm).
pub fn travel_per_turn(per_turn: f64, steps_per_mm: f64) -> Option<f64> { (steps_per_mm > 0.0 && per_turn > 0.0).then(|| per_turn / steps_per_mm).filter(|t| t.is_finite()) }

/// Steps per mm that make one millimetre on the axis one millimetre round something this thick.
pub fn steps_for_diameter(per_turn: f64, diameter: f64) -> Option<f64> { (diameter > 0.0 && per_turn > 0.0).then(|| per_turn / (std::f64::consts::PI * diameter)).filter(|s| s.is_finite()) }

impl App {
    /// The calculator, inside Rotary Setup.
    pub(super) fn rotary_calculator(&mut self, ui: &mut egui::Ui, s: &Snap) {
        egui::CollapsingHeader::new("Work it out for me").id_salt("rot-calc").show(ui, |ui| {
            let mut p = self.prefs.clone();
            egui::Grid::new("rot-calc-grid").num_columns(2).show(ui, |ui| {
                ui.label("Motor steps per turn"); num(ui, egui::DragValue::new(&mut p.rot_motor).range(24..=1000)).on_hover_text("Full steps for one turn of the motor: 200 for most stepper motors (1.8 degrees a step), 400 for 0.9 degree motors"); ui.end_row();
                ui.label("Microstepping");
                egui::ComboBox::from_id_salt("rot-micro").selected_text(format!("1/{}", p.rot_micro)).show_ui(ui, |ui| for m in [1u32, 2, 4, 8, 16, 32, 64, 128, 256] { ui.selectable_value(&mut p.rot_micro, m, format!("1/{m}")); })
                    .response.on_hover_text("The driver's microstepping (often set with small switches on the controller board; 1/16 on many diode lasers)");
                ui.end_row();
                ui.label("Motor turns per rotary turn"); num(ui, egui::DragValue::new(&mut p.rot_gear).range(0.01..=200.0).max_decimals(4).speed(0.01)).on_hover_text("1 when the motor turns the chuck or roller directly; with gears or a belt, the motor's turns for one turn of the chuck or roller (for example 3 for a 60:20 gear)"); ui.end_row();
            });
            if p != self.prefs && p.valid() { self.prefs = p; super::panels::save_json("settings.json", &self.prefs); }
            let per_turn = steps_per_turn(self.prefs.rot_motor, self.prefs.rot_micro, self.prefs.rot_gear);
            ui.label(format!("One rotary turn = {per_turn:.0} motor steps."));
            let n = steps_setting(self.rot_axis);
            let now = s.settings.get(&n).copied();
            ui.separator();
            // The usual way: BurnWorks scales the job; nothing is written into the laser.
            match now.and_then(|v| travel_per_turn(per_turn, v)) {
                Some(t) => {
                    ui.label(format!("The laser's ${n} is {:.3} steps/mm, so one turn moves the {} axis {t:.2} mm.", now.unwrap_or(0.0), self.rot_axis));
                    if ui.button(format!("Use {t:.2} mm as Travel per rotation")).on_hover_text("BurnWorks fits the job to the rotary itself. Nothing is written into the laser (recommended)").clicked() { self.rot_turn = (t * 1000.0).round() / 1000.0; self.message = Some(format!("Travel per rotation is now {:.3} mm. Try the Test roll: the object should turn exactly once.", self.rot_turn)); }
                }
                None => { ui.weak(format!("Connect the laser to read its ${n} (steps per mm of the {} axis).", self.rot_axis)); }
            }
            // Or: write steps per mm into the laser, so the axis counts millimetres round the object or roller.
            let thing = if self.rotary == 2 { "roller" } else { "object" };
            if let Some(want) = steps_for_diameter(per_turn, self.rot_dia) {
                let want = (want * 1000.0).round() / 1000.0;
                ui.label(format!("Or write it into the laser: ${n} = {want:.3} steps/mm makes 1 mm on the axis 1 mm round the {thing} ({:.1} mm across).", self.rot_dia));
                let ok = self.idle(s) && now.is_some();
                let b = ui.add_enabled(ok, egui::Button::new(format!("Write ${n}={want:.3} to the laser")))
                    .on_hover_text("Changes the laser's own setting. The value it has now is kept, so it can be put back for burning flat. Travel per rotation is set to match, so the job is not scaled twice")
                    .on_disabled_hover_text("The laser must be connected and standing still");
                if b.clicked() {
                    if let (Some(l), Some(old)) = (&self.laser, now) {
                        if self.prefs.rot_kept.is_none_or(|k| k.0 != n) { self.prefs.rot_kept = Some((n, old)); }
                        l.send(format!("${n}={want:.3}"));
                        l.send("$$".to_string());
                        self.rot_turn = ((std::f64::consts::PI * self.rot_dia) * 1000.0).round() / 1000.0;
                        super::panels::save_json("settings.json", &self.prefs);
                        self.message = Some(format!("Wrote ${n}={want:.3} (it was {old}). Travel per rotation is now {:.3} mm to match. Try the Test roll: the {thing} should turn exactly once.", self.rot_turn));
                    }
                }
            }
            if let Some((k, old)) = self.prefs.rot_kept.filter(|k| k.0 == n) {
                if now.is_some_and(|v| (v - old).abs() > 1e-6) {
                    if self.rot_axis == 'Y' { ui.label(RichText::new(format!("The rotary is using the Y motor's setting: put ${k} back to {old} before burning flat again.")).strong()); }
                    if ui.add_enabled(self.idle(s), egui::Button::new(format!("Put ${k} back to {old}"))).on_hover_text("The value the laser had before the calculator changed it").clicked() {
                        if let Some(l) = &self.laser { l.send(format!("${k}={old}")); l.send("$$".to_string()); }
                        self.prefs.rot_kept = None;
                        super::panels::save_json("settings.json", &self.prefs);
                        self.message = Some(format!("${k} is back to {old}."));
                    }
                }
            }
        });
    }
}
