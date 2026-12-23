//! Job steps: the Start window asks about the steps people forget, not only safety. Did you frame the job since it
//! last changed (BurnWorks notices a Frame by itself and ticks it), is the laser focused for this material, are the
//! layer settings right for this material, and is the exhaust on. Each one has to be ticked before START BURNING,
//! and each can be switched off in Device Settings > Job checklist.

use super::*;

/// The steps, in the order the Start window shows them.
pub const STEPS: [&str; 4] = [
    "I framed the job, and it sits where I want it on the material",
    "The laser is focused for this material",
    "The layer settings are right for this material",
    "The exhaust or fan is on",
];
/// What each step is for (the hover).
pub const WHY: [&str; 4] = [
    "Frame traces where the job will burn, with the laser off. BurnWorks ticks this by itself after a Frame of this same job.",
    "A laser out of focus burns wide, weak lines and may not cut through. Set the focus for this material's thickness.",
    "Speed, power and passes for another material can burn through, set fire, or not mark at all. The Material Library and Material Test help.",
    "Burning makes smoke and fumes that should not stay in the room.",
];

/// Whether two boxes are the same job (to a hundredth of a millimetre).
pub fn same_box(a: [f64; 4], b: [f64; 4]) -> bool { a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 0.01) }

impl App {
    /// The box (design coordinates) round what the job burns now: the shapes on layers with Output on.
    pub(super) fn job_box(&mut self) -> Option<[f64; 4]> {
        let shapes = self.job_boxes()?;
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in shapes.iter().filter(|q| self.burns_layer(q.layer)) {
            if let Body::Paths(v) = &q.body { for p in v.iter().flat_map(|p| &p.pts) { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; } }
            else if let Body::Image(r) = &q.body { b = [b[0].min(r.x), b[1].min(r.y), b[2].max(r.x + r.w_mm), b[3].max(r.y + r.h_mm)]; }
        }
        if b[0] > b[2] { None } else { Some(b) }
    }

    /// Whether this job was framed since it last changed (a Frame of the same box).
    pub(super) fn framed_now(&mut self) -> bool { let b = self.job_box(); matches!((self.framed, b), (Some(f), Some(b)) if same_box(f, b)) }

    /// The job steps in the Start window. True when every step that is switched on is ticked.
    pub(super) fn job_steps_ui(&mut self, ui: &mut egui::Ui, design_job: bool) -> bool {
        if !self.prefs.job_steps.iter().any(|x| *x) { return true; }
        // A Frame of this very job ticks the first step by itself (worked out once, when the job was made).
        let framed = design_job && self.ready_framed;
        if framed { self.step_ticks[0] = true; }
        ui.add_space(4.0);
        ui.label(RichText::new("Before you burn").strong());
        for k in 0..STEPS.len() {
            if !self.prefs.job_steps[k] { continue; }
            let label = if k == 0 && framed { "Framed: you framed this job since it last changed" } else { STEPS[k] };
            ui.checkbox(&mut self.step_ticks[k], label).on_hover_text(WHY[k]);
            if k == 0 && !framed && !self.step_ticks[0] {
                ui.colored_label(Color32::from_rgb(200, 120, 20), "Not framed since the design last changed. Cancel, press Frame to see where it burns, then Start again.");
            }
        }
        (0..STEPS.len()).all(|k| !self.prefs.job_steps[k] || self.step_ticks[k])
    }

    /// Device Settings > Job checklist: which job steps the Start window asks about.
    pub(super) fn job_steps_settings(ui: &mut egui::Ui, on: &mut [bool; 4]) {
        ui.weak("Steps the Start window asks about before every burn:");
        let short = ["Framed the job", "Laser focused", "Settings right for the material", "Exhaust or fan on"];
        for k in 0..4 { ui.checkbox(&mut on[k], short[k]).on_hover_text(WHY[k]); }
    }
}
