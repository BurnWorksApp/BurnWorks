//! Skip & Rework pieces (an idea from a BurnWorks user): with it on, a job is made piece by piece (an outline and
//! everything inside it), every pass still burning all the pieces before the next pass. While it burns, click a piece
//! on the design (or use the list in the Laser panel):
//! - Skip: the piece finishes what it is doing, then gets no more passes (for a piece that already cut through).
//! - Rework: one more pass of that piece after the job (for a piece that did not cut through, say where the wood is
//!   higher). After the job ends, Rework works the same way, in the same place, as long as the material has not moved.
//! Pause after each pass: the laser stops between passes, laser off, so pieces can be checked before going on.
//! The skipping itself is done by the laser link (burnworks_core::grbl::Link::skip_chunks): only pieces' chunks not
//! started yet are dropped, and each chunk starts with a laser-off travel, so nothing burns that is not in the design.

use super::*;
use burnworks_job::make::make_rework;
use burnworks_job::pieces::PieceMap;

/// A job made in pieces, with what it was made from (for Rework, which must burn in the same place).
pub struct PieceMade { pub map: PieceMap, pub shapes: Vec<Shape>, pub layers: Vec<Layer>, pub machine: Machine, pub opts: Options, pub gcode_len: usize }

/// The job burning in pieces now, or the last one (so pieces can still be reworked after it ends).
pub struct PieceRun {
    pub made: PieceMade,
    pub skipped: Vec<usize>,
    pub rework: Vec<usize>,
    /// Pause after each pass: on for this job, the pass start let through last, and the hold last sent.
    pub pause: bool,
    pub released: usize,
    pub hold_sent: Option<Option<usize>>,
    /// Seconds each job line takes (for the time saved), seconds saved so far, and how far the laser got.
    pub times: Vec<f64>,
    pub saved_s: f64,
    pub line: usize,
    pub running: bool,
    pub seen: bool,
    /// The rework job waiting in the Start window (its length): starting it keeps this run, so pieces can be reworked again.
    pub rework_job: Option<usize>,
    /// How many shapes the design had when the job started: adding or removing shapes after the job ends the pieces.
    pub objs: usize,
}

/// Lines the laser has accepted but not yet burned (its planner): the piece burning now is this far back.
const AHEAD: usize = crate::jobtime::PLANNER;
/// Lines sent but not yet answered (a GRBL laser holds 127 bytes, a few lines): chunks from here on can still be skipped.
const IN_FLIGHT: usize = 8;

impl PieceRun {
    pub fn new(made: PieceMade, pause: bool, lim: &burnworks_core::motion::Limits, gcode: &str) -> PieceRun {
        let released = made.map.passes.first().map_or(0, |p| p.line);
        let times = crate::jobsim::line_times(gcode, lim);
        PieceRun { made, skipped: vec![], rework: vec![], pause, released, hold_sent: None, times, saved_s: 0.0, line: 0, running: true, seen: false, rework_job: None, objs: 0 }
    }
    /// The pass start the laser waits before now (Pause after each pass), if any.
    pub fn hold(&self) -> Option<usize> { if !self.pause { return None; } self.made.map.passes.iter().map(|p| p.line).filter(|&l| l > self.released).min() }
    /// The piece burning now.
    pub fn burning(&self) -> Option<usize> { if !self.running { return None; } self.made.map.chunk_at(self.line.saturating_sub(AHEAD)).map(|c| c.piece) }
    /// Waiting between passes now.
    pub fn waiting(&self, s: &Snap) -> bool { self.running && self.hold().is_some_and(|h| self.line >= h) && matches!(s.state, Some(State::Idle)) }
    /// The job log line: pieces, skipped, reworked, time saved.
    pub fn summary(&self) -> String {
        let n = self.made.map.pieces.len();
        let mut t = format!("Skip & Rework: {n} pieces");
        if !self.skipped.is_empty() { t += &format!(", skipped {}", names(&self.skipped)); }
        if !self.rework.is_empty() { t += &format!(", rework {}", names(&self.rework)); }
        if self.saved_s >= 1.0 { t += &format!(", saved about {}", crate::jobsim::clock(self.saved_s)); }
        t
    }
}

/// Piece numbers as people count them: 1, 2, 3.
fn names(v: &[usize]) -> String { v.iter().map(|p| format!("#{}", p + 1)).collect::<Vec<_>>().join(" ") }

impl App {
    /// Makes the job in pieces (Skip & Rework on): the checked job, and what Rework needs.
    pub(super) fn make_piece_job(shapes: Vec<Shape>, layers: Vec<Layer>, m: Machine, o: Options) -> Result<(CheckedJob, PieceMade), MakeError> {
        let (j, map) = burnworks_job::make::make_pieces(&shapes, &layers, &m, &o)?;
        let gcode_len = j.gcode().len();
        Ok((j, PieceMade { map, shapes, layers, machine: m, opts: o, gcode_len }))
    }

    /// The Start window's line about pieces.
    pub(super) fn pieces_start_info(&self, ui: &mut egui::Ui, j: &CheckedJob) {
        let Some(p) = self.pieces_ready.as_ref().filter(|p| p.gcode_len == j.gcode().len()) else { return };
        ui.label(RichText::new(format!("Skip & Rework: {} pieces. While it burns, click a piece on the design to skip it or rework it.{}", p.map.pieces.len(), if self.prefs.pause_each_pass { " The laser waits after each pass." } else { "" })).color(icons::ACCENT));
    }

    /// START BURNING was pressed: a job made in pieces starts its run.
    pub(super) fn pieces_begin(&mut self, j: &CheckedJob, s: &Snap) {
        self.piece_menu = None;
        let made = self.pieces_ready.take().filter(|p| p.gcode_len == j.gcode().len());
        if made.is_none() {
            // A rework of the last job keeps its pieces (for another rework); any other job ends them.
            if let Some(r) = self.pieces.as_mut().filter(|r| r.rework_job == Some(j.gcode().len())) { r.rework.clear(); r.rework_job = None; return; }
            self.pieces = None;
            return;
        }
        self.pieces = made.map(|m| PieceRun::new(m, self.prefs.pause_each_pass, &self.limits(s), j.gcode()));
        let n = self.ed.doc.objs.len();
        if let Some(r) = self.pieces.as_mut() { r.objs = n; }
        // Pause after each pass: the first wait goes to the laser before the job, so it is in place from its first line.
        if let Some(r) = self.pieces.as_mut().filter(|r| r.pause) {
            let want = r.hold();
            r.hold_sent = Some(want);
            if let Some(l) = &self.laser { l.cmd(Cmd::HoldAt(want)); }
        }
    }

    /// Each frame: follows the laser, holds between passes, and notices the end of the job.
    pub(super) fn pieces_step(&mut self, s: &Snap) {
        let objs = self.ed.doc.objs.len();
        let Some(run) = self.pieces.as_mut() else { return };
        // After the job: shapes added or removed means the design moved on; its pieces go.
        if !run.running { if objs != run.objs && run.rework_job.is_none() { self.pieces = None; self.piece_menu = None; } return; }
        match s.job_line {
            Some(l) => { run.seen = true; run.line = l; }
            None if run.seen || s.stopped || !s.connected => { run.running = false; run.line = usize::MAX; return; }
            None => return,
        }
        let want = run.hold();
        if run.pause && run.hold_sent != Some(want) {
            run.hold_sent = Some(want);
            if let Some(l) = &self.laser { l.cmd(Cmd::HoldAt(want)); }
        }
    }

    /// Skip: the piece finishes what it is doing, then gets no more passes.
    pub(super) fn piece_skip(&mut self, p: usize) {
        let Some(run) = self.pieces.as_mut() else { return };
        if !run.running || run.skipped.contains(&p) { return; }
        // The first chunk that can still be dropped starts after the lines on their way to the laser (and nothing
        // past the pass the laser waits before has been sent).
        let from = run.line.saturating_add(IN_FLIGHT).min(run.hold().unwrap_or(usize::MAX));
        let ranges = run.made.map.ranges(&[p], 0);
        run.saved_s += run.made.map.ranges(&[p], from).iter().map(|&(a, b)| run.times.get(a..b.min(run.times.len())).map_or(0.0, |t| t.iter().sum::<f64>())).sum::<f64>();
        run.skipped.push(p);
        run.rework.retain(|&q| q != p);
        if let Some(l) = &self.laser { l.cmd(Cmd::SkipChunks(ranges)); }
    }

    /// Rework: while the job runs, the piece is kept for one more pass after it; after the job, the rework job is made
    /// at once and waits in the Start window (it is a new burn: START BURNING starts it).
    pub(super) fn piece_rework(&mut self, p: usize) {
        let Some(run) = self.pieces.as_mut() else { return };
        if run.running {
            if run.rework.contains(&p) { run.rework.retain(|&q| q != p); } else { run.rework.push(p); run.skipped.retain(|&q| q != p); }
            return;
        }
        run.rework = vec![p];
        self.rework_now();
    }

    /// Makes the rework job for the pieces kept for it and puts it in the Start window.
    pub(super) fn rework_now(&mut self) {
        let Some(run) = self.pieces.as_ref() else { return };
        if run.rework.is_empty() { return; }
        let m = &run.made;
        let made = make_rework(&m.shapes, &m.layers, &m.machine, &m.opts, &run.rework);
        let which = names(&run.rework);
        match made {
            Ok(j) => {
                if let Some(r) = self.pieces.as_mut() { r.rework_job = Some(j.gcode().len()); }
                self.ready_info = Some(vec![format!("Rework: one more pass of piece(s) {which}, in the same place as the job."), "Only if the material has not moved since the job. Frame first to check.".into()]);
                self.ready = Some(j);
                self.checked = [false; 3]; self.notes_read = false; self.extra_checked = vec![false; self.prefs.checklist.len()]; self.pump_on = false; self.step_ticks = [false; 4]; self.ready_framed = false;
            }
            Err(e) => self.message = Some(explain(&e)),
        }
    }

    /// The job ended normally: its pieces line for the job log, and any rework kept for after it goes to the Start window.
    pub(super) fn pieces_finished(&mut self) -> Option<String> {
        let run = self.pieces.as_mut().filter(|r| r.running)?;
        run.running = false;
        run.line = usize::MAX;
        let t = run.summary();
        if !run.rework.is_empty() { self.rework_now(); }
        Some(t)
    }

    /// The Laser panel: the two choices, and while a job made in pieces runs, its pieces and Continue between passes.
    pub(super) fn pieces_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let running = self.pieces.as_ref().is_some_and(|r| r.running);
        ui.add_enabled_ui(!running && !s.busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut p = self.prefs.clone();
                ui.checkbox(&mut p.pieces, "Skip & Rework pieces").on_hover_text("Make the job piece by piece (an outline and everything inside it). While it burns, click a piece on the design to skip it (it finishes what it is doing, then gets no more passes) or to rework it (one more pass after the job). Every pass still burns all the pieces before the next pass. GRBL lasers only.");
                ui.add_enabled_ui(p.pieces, |ui| { ui.checkbox(&mut p.pause_each_pass, "Pause after each pass").on_hover_text("The laser stops after each pass, laser off, so you can check which pieces are done before the next pass. Press Continue to go on."); });
                if p != self.prefs { self.prefs = p; panels::save_json("settings.json", &self.prefs); }
            });
        });
        let Some(run) = self.pieces.as_ref() else { return };
        let n = run.made.map.pieces.len();
        let mut go_on = false;
        if run.running && run.waiting(s) {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Waiting between passes (laser off). Check the pieces, click any to skip or rework, then:").color(Color32::from_rgb(230, 170, 60)));
                if ui.button(RichText::new("Continue").strong()).on_hover_text("Burn the next pass").clicked() { go_on = true; }
            });
        }
        let mut act: Option<(usize, bool)> = None;
        egui::CollapsingHeader::new(format!("Pieces ({n}){}", if run.running { "" } else { ": last job" })).id_salt("pieces-list").default_open(run.running && n <= 12).show(ui, |ui| {
            if !run.running { ui.weak("Rework burns in the same place as the job: only if the material has not moved."); }
            egui::Grid::new("pieces-grid").num_columns(3).show(ui, |ui| {
                for p in 0..n {
                    let (done, all) = run.made.map.passes_done(p, run.line);
                    let state = if run.skipped.contains(&p) { "skipped".to_string() } else if run.burning() == Some(p) { format!("burning, {done}/{all} passes") } else { format!("{}/{all} passes", done.min(all)) };
                    ui.label(format!("#{}  {state}", p + 1));
                    if ui.add_enabled(run.running && !run.skipped.contains(&p), egui::Button::new("Skip")).on_hover_text("This piece finishes what it is doing, then gets no more passes").clicked() { act = Some((p, true)); }
                    let label = if run.running && run.rework.contains(&p) { "Rework ✓" } else { "Rework" };
                    if ui.button(label).on_hover_text(if run.running { "One more pass of this piece after the job (click again to cancel)" } else { "One more pass of this piece now, in the same place" }).clicked() { act = Some((p, false)); }
                    ui.end_row();
                }
            });
        });
        if go_on { if let Some(r) = self.pieces.as_mut() { if let Some(h) = r.hold() { r.released = h; } } }
        if let Some((p, skip)) = act { if skip { self.piece_skip(p); } else { self.piece_rework(p); } }
        if let Some(r) = self.pieces.as_ref() { if !r.running && (!r.skipped.is_empty() || r.saved_s >= 1.0) { ui.weak(r.summary()); } }
        if self.pieces.as_ref().is_some_and(|r| !r.running) && ui.button("Done with these pieces").on_hover_text("Hide the pieces of the last job from the design").clicked() { self.pieces = None; self.piece_menu = None; }
    }

    /// On the design: each piece's number and passes, the one burning, skipped and rework ones; a click on a piece
    /// opens its menu.
    pub(super) fn pieces_canvas(&mut self, ui: &egui::Ui, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt, resp: &egui::Response) {
        let Some(run) = self.pieces.as_ref() else { return };
        let burning = run.burning();
        for (p, piece) in run.made.map.pieces.iter().enumerate() {
            let col = if run.skipped.contains(&p) { Color32::from_gray(140) } else if burning == Some(p) { Color32::from_rgb(90, 220, 120) } else if run.rework.contains(&p) { Color32::from_rgb(240, 160, 40) } else { Color32::from_rgb(90, 160, 240) };
            let pts: Vec<Pos2> = if piece.outline.len() >= 3 { piece.outline.iter().map(|&q| to(q)).collect() } else { let b = piece.bbox; vec![to((b[0], b[1])), to((b[2], b[1])), to((b[2], b[3])), to((b[0], b[3]))] };
            let mut closed = pts.clone(); closed.push(pts[0]);
            pa.add(egui::Shape::dashed_line(&closed, Stroke::new(if burning == Some(p) { 2.5 } else { 1.5 }, col), 5.0, 3.0));
            let (done, all) = run.made.map.passes_done(p, run.line);
            let tag = if run.skipped.contains(&p) { format!("#{} skipped", p + 1) } else if run.rework.contains(&p) && run.running { format!("#{} {}/{all} +rework", p + 1, done.min(all)) } else { format!("#{} {}/{all}", p + 1, done.min(all)) };
            let g = pa.layout_no_wrap(tag, egui::FontId::proportional(12.0), Color32::WHITE);
            let at = to((piece.bbox[0], piece.bbox[3])) + Vec2::new(0.0, -2.0);
            let rr = egui::Align2::LEFT_BOTTOM.anchor_size(at, g.size()).expand(2.0);
            pa.rect_filled(rr, 3.0, col.gamma_multiply(0.85));
            pa.galley(rr.min + Vec2::splat(2.0), g, Color32::WHITE);
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() { if let Some(p) = run.made.map.piece_at(from(pos)) { self.piece_menu = Some((p, pos)); } }
        }
        let Some((p, pos)) = self.piece_menu else { return };
        let running = run.running;
        let (skipped, rework) = (run.skipped.contains(&p), run.rework.contains(&p));
        let mut close = false;
        let mut act: Option<bool> = None;
        let area = egui::Area::new(egui::Id::unique("piece menu")).order(egui::Order::Foreground).fixed_pos(pos + Vec2::new(8.0, 8.0)).constrain(true).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(RichText::new(format!("Piece #{}", p + 1)).strong());
                if running {
                    if ui.add_enabled(!skipped, egui::Button::new("Skip this piece")).on_hover_text("It finishes what it is doing, then gets no more passes").clicked() { act = Some(true); }
                    if ui.button(if rework { "Cancel rework" } else { "Rework after the job" }).on_hover_text("One more pass of this piece when the job ends").clicked() { act = Some(false); }
                } else if ui.button("Rework now (one more pass)").on_hover_text("Burns this piece once more, in the same place as the job. Only if the material has not moved.").clicked() { act = Some(false); }
                if ui.button("Close").clicked() { close = true; }
            });
        });
        if let Some(skip) = act { if skip { self.piece_skip(p); } else { self.piece_rework(p); } close = true; }
        if close || (area.response.clicked_elsewhere() && !resp.clicked()) { self.piece_menu = None; }
    }
}
