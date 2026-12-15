//! Continue after STOP, with Align.
//!
//! Continue: a burn that STOP interrupted starts again a little before where it stopped (see burnworks-core
//! resume.rs), only after the owner ticks that it is safe.
//!
//! Align: the laser's own low-power dot shows where BurnWorks thinks spots it already burned are. If the dot is on
//! the mark, the material and the laser are where they were. If not, the owner nudges the dot onto the mark; from 2
//! or more spots BurnWorks works out how far the material moved or turned (best fit, with each spot's error) and can
//! move the rest of the job to match. The dot turns itself off after 30 seconds (the laser controller does that, not
//! BurnWorks), and also on STOP, when this window closes, or when the laser is disconnected.

use super::*;
use crate::laser::Resume;
use burnworks_core::resume::{fit, fit_ok, spread, Fit, BACK};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The dot's power when the window opens, and above which BurnWorks asks first.
pub const POWER_DEFAULT: f64 = 0.5;
pub const POWER_WARN: f64 = 5.0;

/// One spot the laser already burned: where it should be, and where the owner found it with the dot.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot { pub at: (f64, f64), pub found: Option<(f64, f64)> }

pub struct Align {
    pub open: bool,
    /// How many spots to use (at least 2; 3 or more show how well they agree).
    pub count: usize,
    pub spots: Vec<Spot>,
    /// The stopped burn the spots were picked for.
    for_job: Option<Arc<Resume>>,
    /// Dot power in % (never above 100%), and whether the owner agreed to more than POWER_WARN.
    pub power: f64,
    pub high_ok: bool,
    /// The owner read the warning that Align is new on a real laser.
    pub real_ok: bool,
    /// The owner ticked that it is safe to continue.
    pub safe: bool,
    /// Correct the rest of the job by the Align result.
    pub use_fit: bool,
    /// The dot that is on: which spot, where, and since when.
    pub dot: Option<(usize, (f64, f64), Instant)>,
    /// A dot waiting to be turned on once the last one is off.
    pending: Option<(usize, (f64, f64), Instant)>,
    /// How far one press of an arrow moves the dot (mm).
    pub step: f64,
}

impl Default for Align {
    fn default() -> Self { Align { open: false, count: 3, spots: vec![], for_job: None, power: POWER_DEFAULT, high_ok: false, real_ok: false, safe: false, use_fit: false, dot: None, pending: None, step: 0.1 } }
}

impl Align {
    /// The Align result once every spot is found: the fit and whether it is small enough to use.
    pub fn result(&self) -> Option<Result<Fit, String>> {
        if self.spots.len() < 2 || self.spots.iter().any(|s| s.found.is_none()) { return None; }
        let at: Vec<_> = self.spots.iter().map(|s| s.at).collect();
        let found: Vec<_> = self.spots.iter().map(|s| s.found.unwrap()).collect();
        Some(fit(&at, &found).and_then(|f| fit_ok(&f, &at).map(|()| f)))
    }
    fn pick(&mut self, r: &Resume) {
        self.spots = spread(&r.points, self.count).into_iter().map(|i| Spot { at: r.points[i], found: None }).collect();
        self.use_fit = false;
    }
}

/// How far the middle of the spots moved (mm), which is what the owner sees on the material. (The fit's own shift is
/// measured about the bed's corner, so with any turn it is much bigger than what happened at the work.)
pub fn moved_at_spots(f: &Fit, spots: &[Spot]) -> (f64, f64) {
    if spots.is_empty() { return (f.dx, f.dy); }
    let n = spots.len() as f64;
    let c = spots.iter().fold((0.0, 0.0), |a, s| (a.0 + s.at.0 / n, a.1 + s.at.1 / n));
    let p = f.apply(c);
    (p.0 - c.0, p.1 - c.1)
}

impl App {
    /// Why the dot cannot be turned on now, if it cannot.
    pub(super) fn dot_blocked(&self, s: &Snap) -> Option<String> {
        let l = self.laser.as_ref()?;
        if s.stopped { return Some("The laser is stopped: clear the stop first.".into()); }
        if s.max_s.is_none() { return Some("The laser has not reported its 100% power value yet.".into()); }
        if !l.pretend && !self.al.real_ok { return Some("Read the warning above first.".into()); }
        if !(self.al.power > 0.0 && self.al.power <= 100.0) { return Some("Dot power must be above 0% and at most 100%.".into()); }
        if self.al.power > POWER_WARN && !self.al.high_ok { return Some(format!("The power is above {POWER_WARN}%: tick the box to agree first.")); }
        if s.busy && !s.dot_on { return Some("The laser is busy.".into()); }
        None
    }

    /// Turns the dot on at spot `i`, position `p` (turning the one before off first).
    pub(super) fn dot_at(&mut self, i: usize, p: (f64, f64), s: &Snap) {
        if self.dot_blocked(s).is_some() { return; }
        if self.laser.is_none() { return; }
        // The laser link turns the last dot off once the head stands still; the new one goes on after that.
        if self.al.dot.take().is_some() || s.dot_on { if let Some(l) = &self.laser { l.cmd(Cmd::DotOff); } }
        self.al.pending = Some((i, p, Instant::now()));
    }

    pub(super) fn dot_off(&mut self) {
        if self.al.dot.take().is_some() | self.al.pending.take().is_some() { if let Some(l) = &self.laser { l.cmd(Cmd::DotOff); } }
    }

    /// Every frame, window open or not: the dot follows the laser, and is off whenever the window is closed.
    pub(super) fn align_tick(&mut self, s: &Snap) {
        if self.laser.is_none() || s.stopped || !s.connected { self.al.dot = None; self.al.pending = None; }
        if self.laser.is_none() { self.al.open = false; }
        if !self.al.open { self.dot_off(); return; }
        // Turned off by itself (30 seconds), or by STOP.
        if self.al.dot.is_some_and(|d| d.2.elapsed() > Duration::from_millis(800)) && !s.dot_on { self.al.dot = None; }
        // A waiting dot goes on once the laser is idle again (after a dot is turned off, the laser restarts briefly).
        if let Some((i, p, t)) = self.al.pending {
            if t.elapsed() > Duration::from_millis(400) && !s.busy && !s.dot_on && s.wco.is_some() && matches!(s.state, Some(State::Idle)) {
                if let (Some(l), Some(m)) = (&self.laser, s.max_s) {
                    l.cmd(Cmd::Dot(p.0, p.1, m * self.al.power / 100.0));
                    self.al.dot = Some((i, p, Instant::now()));
                }
                self.al.pending = None;
            }
        }
        // A new stopped burn: pick its spots.
        if s.resume != self.al.for_job {
            self.al.for_job = s.resume.clone();
            match &s.resume { Some(r) => self.al.pick(&r.clone()), None => self.al.spots.clear() }
            self.al.safe = false;
        }
    }

    /// The dot is on the burned mark: the spot was found where the dot is now.
    pub(super) fn dot_on_mark(&mut self) {
        if let Some((i, p, _)) = self.al.dot { if let Some(sp) = self.al.spots.get_mut(i) { sp.found = Some(p); } }
    }

    /// Why the burn cannot be continued now, if it cannot.
    pub(super) fn continue_blocked(&self, s: &Snap) -> Option<String> {
        if s.resume.is_none() { return Some("There is no stopped burn to continue.".into()); }
        if s.stopped { return Some("The laser is stopped: clear the stop first.".into()); }
        if self.start == 1 { return Some("Start From is Current Position: set it to Absolute Coords or User Origin (Laser panel), so the job is where it was.".into()); }
        if !self.al.safe { return Some("Tick that it is safe first.".into()); }
        if s.busy || s.dot_on { return Some("The laser is busy (or the dot is on).".into()); }
        if s.wco.is_none() { return Some("The laser is restarting: wait a moment.".into()); }
        let fit = if self.al.use_fit { self.al.result() } else { None };
        if let Some(Err(e)) = &fit { return Some(format!("The Align result cannot be used: {e}.")); }
        if !s.position_ok && !matches!(fit, Some(Ok(_))) { return Some("The laser lost its position: Home it, or find the spots with Align and use the result.".into()); }
        None
    }

    pub(super) fn continue_burn(&mut self, s: &Snap) {
        if self.continue_blocked(s).is_some() { return; }
        let fit = if self.al.use_fit { self.al.result().and_then(Result::ok) } else { None };
        self.dot_off();
        // Progress and time left, as for any burn.
        if let Some(r) = &s.resume {
            let rapid = self.machine(s).unwrap_or_else(Machine::phecda_10w).max_speed;
            let mut c = crate::jobtime::JobClock::new(&r.rest, rapid, &self.job_learned);
            c.start(Instant::now());
            self.job_clock = Some(c);
            self.job_seen = false;
        }
        if let Some(l) = &self.laser { l.cmd(Cmd::Continue(fit)); }
        self.al.safe = false;
        self.al.open = false;
    }

    pub(super) fn align_window(&mut self, ctx: &egui::Context, s: &Snap) {
        self.align_tick(s);
        if !self.al.open { return; }
        let pretend = self.laser.as_ref().is_some_and(|l| l.pretend);
        let mut open = true;
        let (mut show, mut mark, mut more, mut off, mut go, mut forget, mut repick) = (None, false, false, false, false, false, false);
        let mut nudge = (0.0, 0.0);
        let red = Color32::from_rgb(200, 60, 40);
        egui::Window::new("Continue after STOP").fits(ctx, egui::Id::unique("continue-after-stop")).id(egui::Id::unique("continue-after-stop")).open(&mut open).collapsible(false).default_width(470.0).default_pos([170.0, 130.0]).max_height(ctx.content_rect().height() * 0.8).vscroll(true).show(ctx, |ui| {
            let Some(r) = s.resume.clone() else {
                ui.label("There is no stopped burn to continue. Only a burn that STOP interrupted can be continued, until another job starts.");
                return;
            };
            ui.label(format!("The burn starts again at line {} of {}: {BACK} lines before the last one the laser confirmed, because the laser drops the moves it had waiting when STOP is pressed. A little of what was already burned is burned again.", r.restart + 1, r.total));
            if !s.position_ok { ui.colored_label(red, "The laser was moving when STOP was pressed, so its position may be a little off. How to fix it: Home it (Laser panel), or find the burned spots with Align below and use the result."); }
            ui.separator();
            ui.strong("Align: check the material has not moved");
            if !pretend {
                ui.colored_label(red, "Align is new and not yet proven on a real laser. The dot is the laser beam itself at low power: wear your laser safety glasses, never look at the dot without them, and keep the lid closed if your laser has one.");
                ui.checkbox(&mut self.al.real_ok, "I have read this");
            }
            if r.points.len() < 2 { ui.label("Too little was burned before the stop to find spots: Home the laser instead."); }
            ui.horizontal(|ui| {
                ui.label("Spots");
                if crate::ui::feel::num(ui, egui::DragValue::new(&mut self.al.count).range(2..=8)).on_hover_text("How many burned spots to check: 2 at least, 3 or more show how well they agree").changed() { repick = true; }
                if ui.button("Pick spots again").on_hover_text("BurnWorks picks spots the laser already burned, as far apart as it can").clicked() { repick = true; }
            });
            ui.horizontal(|ui| {
                ui.label("Dot power");
                if crate::ui::feel::num(ui, egui::DragValue::new(&mut self.al.power).range(0.1..=100.0).speed(0.1).max_decimals(1).suffix("%")).on_hover_text(format!("{POWER_DEFAULT}% is usually just visible. Never above 100%.")).changed() && self.al.power <= POWER_WARN { self.al.high_ok = false; }
            });
            if self.al.power > POWER_WARN { ui.colored_label(red, format!("Above {POWER_WARN}% the dot may mark the material.")); ui.checkbox(&mut self.al.high_ok, "Use this power anyway"); }
            let blocked = self.dot_blocked(s);
            let lit = self.al.dot.map(|d| d.0);
            egui::Grid::new("align-spots").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
                for (i, sp) in self.al.spots.iter_mut().enumerate() {
                    ui.label(format!("Spot {}", i + 1));
                    ui.horizontal(|ui| {
                        // The owner may pick their own spot (one they know was burned).
                        let a = crate::ui::feel::num(ui, egui::DragValue::new(&mut sp.at.0).speed(0.1).max_decimals(2).prefix("X ")).on_hover_text("Where the spot should be. Change it to use a spot of your own (one that was burned).");
                        let b = crate::ui::feel::num(ui, egui::DragValue::new(&mut sp.at.1).speed(0.1).max_decimals(2).prefix("Y "));
                        if a.changed() || b.changed() { sp.found = None; }
                    });
                    if ui.add_enabled(blocked.is_none(), egui::Button::new(if lit == Some(i) { "Dot on" } else { "Show dot" })).on_hover_text("Turns the dot on where this spot should be (off by itself after 30 seconds)").on_disabled_hover_text(blocked.clone().unwrap_or_default()).clicked() { show = Some((i, sp.at)); }
                    match sp.found { Some(f) => { ui.label(format!("found {:+.2}, {:+.2} mm", f.0 - sp.at.0, f.1 - sp.at.1)); } None => { ui.weak("not checked"); } }
                    ui.end_row();
                }
            });
            if let Some((i, p, t)) = self.al.dot {
                let left = burnworks_core::grbl::DOT_SECONDS as f64 - t.elapsed().as_secs_f64();
                ui.label(format!("Dot on spot {} at X {:.2} Y {:.2}: off in {:.0} s.", i + 1, p.0, p.1, left.max(0.0)));
                ui.horizontal(|ui| {
                    ui.label("Move the dot onto the mark:");
                    if ui.button("←").clicked() { nudge = (-1.0, 0.0); }
                    if ui.button("→").clicked() { nudge = (1.0, 0.0); }
                    if ui.button("↑").clicked() { nudge = (0.0, 1.0); }
                    if ui.button("↓").clicked() { nudge = (0.0, -1.0); }
                    egui::ComboBox::from_id_salt("dot-step").width(70.0).selected_text(format!("{} mm", self.al.step)).show_ui(ui, |ui| for v in [0.05, 0.1, 0.5, 1.0] { ui.selectable_value(&mut self.al.step, v, format!("{v} mm")); });
                });
                ui.horizontal(|ui| {
                    mark = ui.button("The dot is on the mark").on_hover_text("This spot was found where the dot is now").clicked();
                    more = ui.button("30 more seconds").clicked();
                    off = ui.button("Turn the dot off").clicked();
                });
            } else if self.al.pending.is_some() { ui.weak("Turning the dot on..."); }
            if let Some(res) = self.al.result() {
                match res {
                    Ok(f) => {
                        let (mx, my) = moved_at_spots(&f, &self.al.spots);
                        ui.label(format!("At the spots the material moved {:.2} mm across and {:.2} mm up, and turned {:.2} degrees. Largest spot error: {:.2} mm.", mx, my, f.angle.to_degrees(), f.worst()));
                        for (i, e) in f.errors.iter().enumerate() { ui.weak(format!("Spot {}: {:.2} mm from the fit", i + 1, e)); }
                        if f.worst() > 0.5 { ui.colored_label(red, "The spots do not agree well (more than 0.5 mm): check each spot again, or Home the laser."); }
                        ui.checkbox(&mut self.al.use_fit, "Move the rest of the job by this");
                    }
                    Err(e) => { ui.colored_label(red, format!("The Align result cannot be used: {e}. How to fix it: check the spots again, or Home the laser and put the material back.")); }
                }
            }
            ui.separator();
            ui.checkbox(&mut self.al.safe, "It is safe: the laser is clear, the material is in place, and I am watching it");
            let why = self.continue_blocked(s);
            ui.horizontal(|ui| {
                go = ui.add_enabled(why.is_none(), egui::Button::new(RichText::new("Continue the burn").strong())).on_disabled_hover_text(why.clone().unwrap_or_default()).clicked();
                forget = ui.button("Forget the stopped burn").on_hover_text("It cannot be continued afterwards").clicked();
            });
            if let Some(w) = why { ui.weak(w); }
        });
        if repick { if let Some(r) = s.resume.clone() { self.al.pick(&r); } }
        if let Some((i, p)) = show { self.dot_at(i, p, s); }
        if nudge != (0.0, 0.0) { if let Some((i, p, _)) = self.al.dot { let k = self.al.step; self.dot_at(i, (p.0 + nudge.0 * k, p.1 + nudge.1 * k), s); } }
        if more { if let Some((i, p, _)) = self.al.dot { self.dot_at(i, p, s); } }
        if mark { self.dot_on_mark(); }
        if off { self.dot_off(); }
        if go { self.continue_burn(s); }
        if forget { if let Some(l) = &self.laser { l.cmd(Cmd::ForgetStopped); } self.al.open = false; }
        if !open { self.al.open = false; }
        if !self.al.open { self.dot_off(); }
    }
}
