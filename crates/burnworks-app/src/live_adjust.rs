//! Speed and power changed while a job runs (GRBL's real-time overrides, Laser panel), and keeping what the job
//! really ran at: when it finishes, BurnWorks offers to save that speed and power into the layers, so running it
//! again burns the same, and the job log records it.
//!
//! The job's lines never change: the laser itself scales them, keeps each override between 10% and 200%, and never
//! burns above its own 100% power or top speed. STOP resets the laser, overrides with it, and every new job starts
//! at 100%.
use super::feel::Fits;
use super::App;
use crate::laser::{Cmd, Snap};
use burnworks_core::grbl::Adjust;
use burnworks_core::power::Power;
use burnworks_job::model::Layer;
use eframe::egui::{self, RichText};

/// What the last job ran at, in percent of its layers' speed and power, and the layers it burned.
#[derive(Clone, Debug, PartialEq)]
pub struct RanAt { pub speed: u32, pub power: u32, pub layers: Vec<usize> }

impl RanAt {
    /// "120% power and 90% speed", leaving out what stayed at 100%.
    pub fn words(&self) -> String {
        let mut v = vec![];
        if self.power != 100 { v.push(format!("{}% power", self.power)); }
        if self.speed != 100 { v.push(format!("{}% speed", self.speed)); }
        v.join(" and ")
    }
}

/// Puts what the job ran at into its layers (and their sub-layers): speed and power scaled by the overrides.
/// Power never goes above 100%.
pub fn apply(layers: &mut [Layer], subs: &mut [(usize, Layer)], r: &RanAt) {
    let scale = |l: &mut Layer| {
        if r.speed != 100 { l.speed = ((l.speed * r.speed as f64 / 100.0) * 10.0).round() / 10.0; }
        if r.power != 100 {
            let p = |x: Power| Power::saturating(((x.percent() * r.power as f64 / 100.0) * 10.0).round() / 10.0);
            l.power = p(l.power);
            l.min_power = p(l.min_power);
        }
    };
    for &i in &r.layers { if let Some(l) = layers.get_mut(i) { scale(l); } }
    for (parent, l) in subs.iter_mut() { if r.layers.contains(parent) { scale(l); } }
}

impl App {
    /// While a job runs: its speed and power, and buttons to change them (Laser panel).
    pub(crate) fn live_adjust(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let (Some(l), Some(ov)) = (&self.laser, s.ov) else { return };
        if s.job.is_none() || s.stopped || !s.connected { return; }
        ui.separator();
        ui.label(RichText::new("Change while it burns").strong());
        let rows: [(&str, usize, fn(i8) -> Adjust); 2] = [("Speed", 0, Adjust::Speed), ("Power", 2, Adjust::Power)];
        for (name, i, make) in rows {
            ui.horizontal(|ui| {
                let changed = ov[i] != 100;
                let text = RichText::new(format!("{name} {}%", ov[i]));
                ui.label(if changed { text.strong() } else { text }).on_hover_text(format!("{name} now, in percent of what the layers say (100% = as set)"));
                for (t, step) in [("-10", -10i8), ("-1", -1), ("100%", 0), ("+1", 1), ("+10", 10)] {
                    let tip = if step == 0 { format!("{name} back to what the layers say") } else { format!("{name} {t}% for the rest of this job") };
                    if ui.small_button(t).on_hover_text(tip).clicked() { l.cmd(Cmd::Adjust(make(step))); }
                }
            });
        }
        if ov[2] > 100 { ui.weak("The laser never burns above its own 100% power, whatever this says."); }
        ui.weak("For this job only. When it finishes you can save what it ran at into the layers.");
    }

    /// After a finished burn that ran at another speed or power: what it ran at, kept for the question and the log.
    /// Gives the words for the job log ("" when it ran as set).
    pub(crate) fn ran_at_after(&mut self, s: &Snap, same_design: bool) -> String {
        let Some(o) = s.finished_ov.filter(|o| o[0] != 100 || o[2] != 100) else { return String::new() };
        let d = &self.ed.doc;
        let layers: Vec<usize> = d.layers.iter().enumerate().filter(|(i, l)| l.output && d.objs.iter().any(|ob| ob.layer == *i)).map(|(i, _)| i).collect();
        let r = RanAt { speed: o[0], power: o[2], layers };
        let words = r.words();
        if same_design { self.ran_at = Some(r); } else { self.message = Some(format!("The job ran at {words} of its layers' settings (changed while it burned).")); }
        words
    }

    /// The question after such a job: save what it ran at into the layers?
    pub(crate) fn ran_at_window(&mut self, ctx: &egui::Context) {
        let Some(r) = self.ran_at.clone() else { return };
        let mut answer = None;
        let id = egui::Id::unique("ran-at");
        egui::Window::new("The job ran at other settings").fits(ctx, id).id(id).collapsible(false).resizable(false).default_pos([200.0, 160.0]).show(ctx, |ui| {
            ui.label(RichText::new(format!("This job ran at {} of its layers' settings.", r.words())).strong());
            ui.label("You changed it while it burned. Save that into the layers, so running it again burns the same?");
            for &i in &r.layers {
                if let Some(l) = self.ed.doc.layers.get(i) {
                    let speed = l.speed * r.speed as f64 / 100.0;
                    let power = (l.power.percent() * r.power as f64 / 100.0).min(100.0);
                    ui.weak(format!("{} ({i:02}): {:.0} mm/min, {:.1}%  ->  {speed:.0} mm/min, {power:.1}%", l.name, l.speed, l.power.percent()));
                }
            }
            if r.power != 100 && r.layers.iter().any(|&i| self.ed.doc.layers.get(i).is_some_and(|l| l.power.percent() * r.power as f64 / 100.0 > 100.0)) {
                ui.weak("Power is kept at 100% at most.");
            }
            ui.horizontal(|ui| {
                if ui.button("Save to the layers").on_hover_text("Change the layers' speed and power to what the job ran at (Undo takes it back)").clicked() { answer = Some(true); }
                if ui.button("Keep the layers as they are").on_hover_text("Nothing changes. The job log (if it is on) still notes what the job ran at").clicked() { answer = Some(false); }
            });
        });
        match answer {
            Some(true) => {
                self.ed.keep();
                let d = &mut self.ed.doc;
                apply(&mut d.layers, &mut d.subs, &r);
                self.ran_at = None;
                self.message = Some(format!("Saved: the layers now burn at what the job ran at ({}). Undo takes it back.", r.words()));
            }
            Some(false) => self.ran_at = None,
            None => {}
        }
    }
}
