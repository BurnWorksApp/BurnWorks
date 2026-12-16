//! Run G-code: sending a G-code file made elsewhere. It cannot be compared with a design (rule 3), so it gets a
//! clear warning and the safety checklist, and the WHOLE file must pass the safety gate and stay on the bed
//! before a single line is sent.

use super::*;
use burnworks_core::gate::Gate;

/// Every line of the file, as it will be sent, or the reason the file is refused (with its line number).
pub fn precheck(text: &str, s: &Snap, bed: (f64, f64)) -> Result<Vec<String>, String> {
    let mut g = Gate::new();
    for (k, v) in &s.settings { g.learn(&format!("${k}={v}")); }
    let mut out = vec![];
    for (n, raw) in text.lines().enumerate() {
        let l = raw.split(';').next().unwrap_or("").trim();
        if l.is_empty() || (l.starts_with('(') && l.ends_with(')')) { continue; }
        if out.len() >= 2_000_000 { return Err("The file is too long (over 2 million lines).\n\nHow to fix it: split the job into smaller files, or remake it in BurnWorks.".into()); }
        let up = l.to_ascii_uppercase();
        if up.starts_with('$') && up != "$H" { return Err(format!("Line {}: \"{l}\" is a laser setting or command. Settings and jogs are never sent from a G-code file (a jog cannot be checked against the bed), so the file is refused and nothing was sent.\n\nHow to fix it: remove that line from the file (change settings in Laser Tools > Machine Settings instead).", n + 1)); }
        // A file that moves its own zero point cannot be checked against the bed.
        if let Ok(w) = burnworks_core::gate::words(&up) {
            if let Some((_, v)) = w.iter().find(|&&(c, v)| c == 'G' && [10.0, 55.0, 56.0, 57.0, 58.0, 59.0, 92.0, 92.1, 93.0].contains(&v)) {
                return Err(format!("Line {}: \"{l}\" {}. BurnWorks cannot check where such a file goes on the bed (or how fast), so it is refused and nothing was sent.\n\nHow to fix it: export the file from the program that made it with absolute millimetre coordinates on the standard zero point (G54), without G92 or G10.", n + 1, if *v == 93.0 { "uses inverse-time speeds (G93)" } else { "moves the zero point" }));
            }
        }
        if up.contains("G91") && !up.starts_with("$J") { return Err(format!("Line {}: \"{l}\" switches to relative moves (G91). BurnWorks cannot check where such a file goes on the bed, so it is refused. Export the file with absolute coordinates (G90).", n + 1)); }
        match g.check(l) { Ok(x) => out.push(x), Err(e) => return Err(format!("Line {}: \"{l}\" would be refused by the safety gate: {e}\n\nNothing was sent. Fix that line in the program that made the file, or remake the job in BurnWorks.", n + 1)) }
    }
    if out.is_empty() { return Err("The file has no commands in it.\n\nHow to fix it: choose the G-code file that holds the job (it should have G0 and G1 lines).".into()); }
    for m in crate::jobsim::moves(&out.join("\n"), 1000.0) {
        for p in [m.a, m.b] { if p.0 < -0.01 || p.1 < -0.01 || p.0 > bed.0 + 0.01 || p.1 > bed.1 + 0.01 { return Err(format!("The file moves to X {:.1}, Y {:.1}, which is off the {:.0} x {:.0} mm bed. Nothing was sent.", p.0, p.1, bed.0, bed.1)); } }
    }
    Ok(out)
}

impl App {
    /// Checks a whole G-code file against this laser (safety gate, bed size) and opens the Run G-code window for it.
    /// Used by Run G-code and by the job queue, so both get exactly the same checks.
    pub(super) fn offer_gcode(&mut self, name: &str, text: &str, s: &Snap) -> Result<(), String> {
        let bed = self.machine(s).map(|m| (m.width, m.height)).ok_or("Connect the laser first, so BurnWorks knows its bed size and 100% value.")?;
        let lines = precheck(text, s, bed)?;
        self.run_g = Some((name.to_string(), lines));
        self.run_checks = [false; 4];
        Ok(())
    }

    pub(super) fn run_gcode_window(&mut self, ctx: &egui::Context, s: &Snap) {
        let Some((name, lines)) = self.run_g.clone() else { return };
        let mut open = true;
        let mut go = false;
        egui::Modal::new(egui::Id::unique("run-gcode")).show(ctx, |ui| {
            ui.set_max_width(560.0);
            ui.label(RichText::new("WARNING: this G-code file has NOT been checked against a design").strong().size(18.0).color(RED));
            ui.label(format!("File: {name} ({} commands)", lines.len()));
            ui.label("Every job BurnWorks makes is re-read by an independent checker and compared with your design before it is sent. A file made by another program has no design to compare with, so BurnWorks cannot know whether it burns what you expect.");
            ui.label("What is still protected: every line was checked by the safety gate before anything is sent (never above 100% power, laser off on travel moves, laser mode on), every move stays on the bed, and STOP works as always.");
            ui.label("What is NOT protected: the shape, the power and the speed are whatever the file says. A wrong file can burn the wrong thing, too hot, or for too long.");
            ui.separator();
            ui.checkbox(&mut self.run_checks[0], "I know where this file came from and what it should burn");
            ui.checkbox(&mut self.run_checks[1], "Everyone here is wearing the right laser glasses");
            ui.checkbox(&mut self.run_checks[2], "The bed is clear and the material is safe to burn");
            ui.checkbox(&mut self.run_checks[3], "I will stay here, with the power switch in reach");
            ui.horizontal(|ui| {
                go = ui.add_enabled(self.run_checks.iter().all(|c| *c) && self.idle(s), egui::Button::new(RichText::new("RUN THIS FILE").strong())).clicked();
                if ui.button("Cancel").clicked() { open = false; }
            });
            if !self.idle(s) { ui.weak("The laser must be connected and idle."); }
        });
        // Sent as one file: gated whole again on the laser's own thread, run like a job (progress, a rejected line stops
        // it, the laser goes to the finish position at the end).
        if go { self.plates.job = Some(super::build_plates::JobOn { from: None, name: self.queue.heading().unwrap_or_else(|| "G-code file".into()), layers: String::new() }); self.queue_went(s); if let Some(l) = &self.laser { l.cmd(Cmd::Stream(lines)); } open = false; }
        if !open { self.run_g = None; self.run_checks = [false; 4]; }
    }

    /// Frames along `pts` (closed): laser off by jogging, or at the low framing power as a checked job.
    pub(super) fn trace_frame(&mut self, pts: Vec<Pt>, s: &Snap) {
        let Some(m) = self.machine(s) else { return };
        let Some(l) = &self.laser else { return };
        let speed = self.prefs.frame_speed.clamp(10.0, 20000.0);
        // Device Settings > Frame continuously: go round again when this round is done, until STOP or Stop framing.
        self.frame_again = if self.prefs.frame_loop { Some((pts.clone(), std::time::Instant::now())) } else { None };
        if self.frame_power <= 0.0 {
            l.send("M5 S0");
            for p in pts.iter().chain(pts.first()) { l.send(format!("$J=G90 G21 X{:.2} Y{:.2} F{:.0}", p.0, p.1, speed)); }
            return;
        }
        let layer = Layer { mode: Mode::Line, speed: speed.min(m.max_speed), power: Power::saturating(self.frame_power.min(5.0)), min_power: Power::saturating(0.0), ..Default::default() };
        let shape = Shape { body: Body::Paths(vec![Path { pts, closed: true }]), layer: 0, group: None };
        match make(&[shape], &[layer], &m, &Options::default()) {
            Ok(j) => l.cmd(Cmd::Start(j)),
            Err(e) => { self.frame_again = None; self.message = Some(explain(&e)); }
        }
    }
}
