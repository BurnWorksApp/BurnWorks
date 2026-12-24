//! What every kind of laser controller offers BurnWorks. The rest of BurnWorks speaks only this: GRBL 1.1 style
//! lines (the Console, jogging, homing) and jobs the checker approved. Each controller turns those into its own
//! language, and reports its machine in GRBL's terms (state, position, and the numbered settings $30, $110, $111,
//! $130, $131), so every safety check above it stays the same whatever laser is connected.
//!
//! Rules every controller must keep:
//! - `stop` works at any moment, never waits, and needs no answer from the laser. Afterwards nothing is sent
//!   until `clear_stop`.
//! - Every line is checked by the gate before it is sent (power never above 100%, never past the bed).
//! - Nothing burns until the laser has reported its bed size, top speed and 100% power value.
//! - A controller that cannot stop its laser reliably refuses everything (see grbl::Firmware::NotSupported).

use crate::checker::CheckedJob;
use crate::gate::Refusal;
use crate::grbl::{Adjust, Event, Firmware, State};
use crate::resume::{Fit, Stopped};
use std::collections::BTreeMap;

/// What a controller reports, read many times a second.
#[derive(Clone, Debug, Default)]
pub struct Status {
    pub state: Option<State>,
    pub work: [f64; 3],
    pub wco: Option<[f64; 3]>,
    pub max_s: Option<f64>,
    /// In GRBL's numbering ($30 100% power, $110/$111 top speeds, $130/$131 bed size...).
    pub settings: BTreeMap<u32, f64>,
    pub busy: bool,
    pub may_be_on: bool,
    pub stopped: bool,
    pub job: Option<(usize, usize)>,
    /// Seconds since the controller last said anything.
    pub quiet: f64,
    pub dot_on: bool,
    pub position_ok: bool,
    /// Home was set by hand (Set Home Here).
    pub home_set: bool,
    pub firmware: Firmware,
    /// Speed, travel and power overrides in percent while a job runs (100 = as the job says). None: not reported.
    pub ov: Option<[u32; 3]>,
}

pub trait Controller: Send {
    /// EMERGENCY STOP: drops everything waiting and stops the laser at once. Safe any time, any number of times.
    fn stop(&mut self);
    fn clear_stop(&mut self);
    /// Set Home Here: where the head stands now is X 0, Y 0. Nothing moves.
    fn home_here(&mut self) -> Result<(), Refusal> { Err(Refusal::Unsupported("this laser keeps its own zero point: use Home".into())) }
    /// One GRBL 1.1 style line (G-code, `$J=` jog, `$H`, `$X`, `$$`...), translated as needed.
    fn send(&mut self, line: &str) -> Result<(), Refusal>;
    /// A checked job, with the device's start and end scripts around it.
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal>;
    fn start_job(&mut self, job: &CheckedJob) -> Result<(), Refusal> { self.start_job_with(job, "", "") }
    /// A G-code file made elsewhere (Run G-code), checked whole and run like a job.
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal>;
    /// Continue the burn STOP interrupted (see resume.rs).
    fn start_continue(&mut self, fit: Option<&Fit>) -> Result<(), Refusal>;
    /// The Align dot: a low-power spot at X, Y that turns itself off after DOT_SECONDS.
    fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal>;
    fn dot_off(&mut self);
    fn pause(&mut self);
    fn resume(&mut self);
    fn cancel_jog(&mut self);
    /// Changes the running job's speed or power (GRBL's real-time overrides). Lasers without them refuse.
    fn adjust(&mut self, _a: Adjust) -> Result<(), Refusal> { Err(Refusal::Unsupported("this laser cannot change speed or power during a job".into())) }
    /// Ask for a status report (called several times a second).
    fn ask_status(&mut self);
    /// Read replies and send more. Call often.
    fn poll(&mut self);
    fn take_events(&mut self) -> Vec<Event>;
    fn status(&self) -> Status;
    fn stopped_job(&self) -> Option<&Stopped>;
    fn forget_stopped_job(&mut self);
    /// Goes up each time STOP keeps a job.
    fn saves(&self) -> u64;
    /// After it recognised that the laser runs other controller software that BurnWorks also speaks, the
    /// controller for it (taking over the same connection). None: keep this one.
    fn hand_over(&mut self) -> Option<Box<dyn Controller>> { None }
    /// Skip & Rework pieces: drop these not-yet-started chunks of the running job (job line ranges). How many went.
    fn skip_chunks(&mut self, _r: &[(usize, usize)]) -> Result<usize, Refusal> { Err(Refusal::Unsupported("this laser is sent the whole job at once, so pieces cannot be skipped once it starts".into())) }
    /// Pause after each pass: send nothing from job line `at` on (None: go on).
    fn hold_at(&mut self, _at: Option<usize>) -> Result<(), Refusal> { Err(Refusal::Unsupported("this laser is sent the whole job at once, so it cannot wait between passes".into())) }
    /// The checked job's line number of the next line not yet answered, while a job made in pieces runs.
    fn job_line(&self) -> Option<usize> { None }
}

impl Controller for Box<dyn Controller> {
    fn stop(&mut self) { (**self).stop() }
    fn clear_stop(&mut self) { (**self).clear_stop() }
    fn home_here(&mut self) -> Result<(), Refusal> { (**self).home_here() }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { (**self).send(line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { (**self).start_job_with(job, start, end) }
    fn start_job(&mut self, job: &CheckedJob) -> Result<(), Refusal> { (**self).start_job(job) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { (**self).start_stream(file) }
    fn start_continue(&mut self, fit: Option<&Fit>) -> Result<(), Refusal> { (**self).start_continue(fit) }
    fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal> { (**self).dot(x, y, s) }
    fn dot_off(&mut self) { (**self).dot_off() }
    fn pause(&mut self) { (**self).pause() }
    fn resume(&mut self) { (**self).resume() }
    fn cancel_jog(&mut self) { (**self).cancel_jog() }
    fn adjust(&mut self, a: Adjust) -> Result<(), Refusal> { (**self).adjust(a) }
    fn ask_status(&mut self) { (**self).ask_status() }
    fn poll(&mut self) { (**self).poll() }
    fn take_events(&mut self) -> Vec<Event> { (**self).take_events() }
    fn status(&self) -> Status { (**self).status() }
    fn stopped_job(&self) -> Option<&Stopped> { (**self).stopped_job() }
    fn forget_stopped_job(&mut self) { (**self).forget_stopped_job() }
    fn saves(&self) -> u64 { (**self).saves() }
    fn hand_over(&mut self) -> Option<Box<dyn Controller>> { (**self).hand_over() }
    fn skip_chunks(&mut self, r: &[(usize, usize)]) -> Result<usize, Refusal> { (**self).skip_chunks(r) }
    fn hold_at(&mut self, at: Option<usize>) -> Result<(), Refusal> { (**self).hold_at(at) }
    fn job_line(&self) -> Option<usize> { (**self).job_line() }
}

impl<P: crate::grbl::Port + Send> Controller for crate::grbl::Link<P> {
    fn stop(&mut self) { crate::grbl::Link::stop(self) }
    fn clear_stop(&mut self) { crate::grbl::Link::clear_stop(self) }
    fn home_here(&mut self) -> Result<(), Refusal> { crate::grbl::Link::home_here(self) }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { crate::grbl::Link::send(self, line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { crate::grbl::Link::start_job_with(self, job, start, end) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { crate::grbl::Link::start_stream(self, file) }
    fn start_continue(&mut self, fit: Option<&Fit>) -> Result<(), Refusal> { crate::grbl::Link::start_continue(self, fit) }
    fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal> { crate::grbl::Link::dot(self, x, y, s) }
    fn dot_off(&mut self) { crate::grbl::Link::dot_off(self) }
    fn pause(&mut self) { crate::grbl::Link::pause(self) }
    fn resume(&mut self) { crate::grbl::Link::resume(self) }
    fn cancel_jog(&mut self) { crate::grbl::Link::cancel_jog(self) }
    fn adjust(&mut self, a: Adjust) -> Result<(), Refusal> { crate::grbl::Link::adjust(self, a) }
    fn ask_status(&mut self) { crate::grbl::Link::ask_status(self) }
    fn poll(&mut self) { crate::grbl::Link::poll(self) }
    fn take_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    fn status(&self) -> Status {
        Status { state: Some(self.state.clone()), work: self.work_pos(), wco: self.wco, max_s: self.gate.max_s().map(|m| m.get()), settings: self.settings.clone(), busy: self.busy(), may_be_on: self.laser_may_be_on(), stopped: self.is_stopped(), job: self.job_progress(), quiet: self.quiet_for().as_secs_f64(), dot_on: self.dot_on(), position_ok: self.position_ok(), home_set: self.home_set(), firmware: self.firmware.clone(), ov: self.ov }
    }
    fn stopped_job(&self) -> Option<&Stopped> { crate::grbl::Link::stopped_job(self) }
    fn forget_stopped_job(&mut self) { crate::grbl::Link::forget_stopped_job(self) }
    fn saves(&self) -> u64 { crate::grbl::Link::saves(self) }
    fn skip_chunks(&mut self, r: &[(usize, usize)]) -> Result<usize, Refusal> { crate::grbl::Link::skip_chunks(self, r) }
    fn hold_at(&mut self, at: Option<usize>) -> Result<(), Refusal> { crate::grbl::Link::hold_at(self, at) }
    fn job_line(&self) -> Option<usize> { crate::grbl::Link::job_line(self) }
    /// A Marlin laser: its own controller takes over the same connection. If the connection cannot be shared, the
    /// laser is refused completely instead.
    fn hand_over(&mut self) -> Option<Box<dyn Controller>> {
        if !matches!(self.firmware, Firmware::Marlin(_)) { return None; }
        // Never mid-job or while the laser may be on: the GRBL link (and its STOP) stays until all is quiet.
        if self.busy() || self.laser_may_be_on() { return None; }
        match self.port.try_clone_port() {
            Some(p) => Some(Box::new(crate::marlin::MarlinLink::new(p))),
            None => {
                self.firmware = Firmware::NotSupported("Marlin".into());
                self.events.push(Event::Line(format!("NOT SUPPORTED: {}", crate::grbl::not_supported_message("Marlin"))));
                None
            }
        }
    }
}
