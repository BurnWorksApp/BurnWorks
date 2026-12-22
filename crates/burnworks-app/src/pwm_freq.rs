//! Machine Settings' laser PWM frequency: how many times a second the controller switches the laser on and off to
//! make part power. Lasers keep it in different settings ($33 in grblHAL and many diode lasers) and some keep it
//! in kHz, so the setting number and its unit can be changed. The value the laser had is kept, to put back.
use super::feel::num;
use super::App;
use crate::laser::Snap;
use eframe::egui::{self, RichText};

/// Settings the frequency box never writes: the power limit depends on them, and steps per mm, speeds and bed size
/// are motion settings with their own places.
pub fn refused(n: u32) -> bool { [30, 31, 32].contains(&n) || (100..=132).contains(&n) }

/// The setting's value as a frequency in Hz.
pub fn hz_of(value: f64, khz: bool) -> f64 { if khz { value * 1000.0 } else { value } }

/// What to write into the setting for a frequency in Hz (None when it is not a sensible laser PWM frequency).
pub fn value_for(hz: f64, khz: bool) -> Option<f64> {
    if !(hz.is_finite() && (1.0..=100_000.0).contains(&hz)) { return None; }
    Some(if khz { (hz / 1000.0 * 1000.0).round() / 1000.0 } else { hz.round() })
}

/// A frequency for people: 1000 Hz shows as "1000 Hz (1 kHz)".
pub fn shown(hz: f64) -> String {
    if hz >= 1000.0 { format!("{hz:.0} Hz ({} kHz)", (hz / 10.0).round() / 100.0) } else { format!("{hz:.0} Hz") }
}

impl App {
    /// The frequency section, at the top of Machine Settings.
    pub(super) fn pwm_frequency(&mut self, ui: &mut egui::Ui, s: &Snap) -> Vec<String> {
        let mut out = vec![];
        egui::CollapsingHeader::new("Laser PWM frequency").id_salt("pwm-freq").show(ui, |ui| {
            ui.label("How many times a second the controller switches the laser on and off to make part power. Some lasers engrave smoother or cleaner at a different frequency; most diode lasers work well at 1000 to 5000 Hz.");
            let mut p = self.prefs.clone();
            ui.horizontal(|ui| {
                ui.label("It is the laser's setting $");
                num(ui, egui::DragValue::new(&mut p.pwm_set).range(0..=999)).on_hover_text("$33 on grblHAL and many diode lasers. Look in your laser's manual if it uses another number");
                ui.label("in");
                egui::ComboBox::from_id_salt("pwm-unit").selected_text(if p.pwm_khz { "kHz" } else { "Hz" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.pwm_khz, false, "Hz");
                    ui.selectable_value(&mut p.pwm_khz, true, "kHz");
                }).response.on_hover_text("The unit the laser keeps the value in (Hz on most)");
            });
            if p != self.prefs && p.valid() { self.prefs = p; super::panels::save_json("settings.json", &self.prefs); }
            let n = self.prefs.pwm_set;
            let khz = self.prefs.pwm_khz;
            if refused(n) { ui.colored_label(egui::Color32::from_rgb(200, 60, 40), format!("${n} is not a frequency setting, so it is never written from here.")); return; }
            let Some(now) = s.settings.get(&n).copied() else {
                if s.settings.is_empty() { ui.weak("Connect the laser to read its frequency."); }
                else { ui.weak(format!("This laser has no ${n}. Its frequency may be fixed, or kept in another setting.")); }
                return;
            };
            ui.label(format!("Now: {}", shown(hz_of(now, khz))));
            ui.horizontal(|ui| {
                ui.label("New frequency (Hz)");
                num(ui, egui::DragValue::new(&mut self.pwm_want).range(1.0..=100_000.0).speed(10.0).max_decimals(0));
                let want = value_for(self.pwm_want, khz);
                let b = ui.add_enabled(self.idle(s) && want.is_some_and(|w| (w - now).abs() > 1e-9), egui::Button::new("Write to the laser"))
                    .on_hover_text("Changes the laser's own setting. The value it has now is kept, so it can be put back")
                    .on_disabled_hover_text("The laser must be connected and standing still, and the new frequency different");
                if b.clicked() {
                    if let Some(w) = want {
                        if self.prefs.pwm_kept.is_none_or(|k| k.0 != n) { self.prefs.pwm_kept = Some((n, now)); }
                        super::panels::save_json("settings.json", &self.prefs);
                        out.push(format!("${n}={w}"));
                        out.push("$$".into());
                        self.message = Some(format!("Wrote ${n}={w} (it was {now}). Burn a small test to see the difference."));
                    }
                }
            });
            if let Some((k, old)) = self.prefs.pwm_kept.filter(|k| k.0 == n) {
                if (now - old).abs() > 1e-9 {
                    ui.label(RichText::new(format!("Before: {}", shown(hz_of(old, khz)))).weak());
                    if ui.add_enabled(self.idle(s), egui::Button::new(format!("Put ${k} back to {old}"))).on_hover_text("The value the laser had before it was changed here").clicked() {
                        out.push(format!("${k}={old}"));
                        out.push("$$".into());
                        self.prefs.pwm_kept = None;
                        super::panels::save_json("settings.json", &self.prefs);
                        self.message = Some(format!("${k} is back to {old}."));
                    }
                }
            }
        });
        out
    }
}
