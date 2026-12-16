//! Job time, like a 3D printer's print time: an estimate before Start, then progress, time left and the
//! finish time while the job runs.
//!
//! The laser only tells us which lines it has accepted. GRBL accepts about `PLANNER` moves ahead of the one it
//! is burning, so the line being burned is taken to be that many behind. The estimate follows the laser's own
//! settings for speeding up and slowing down (`burnworks_core::motion`), and is corrected two ways: by how fast this
//! job is really going, and by what earlier jobs on this laser really took (kept in `job-time.json`). Nothing here changes what is
//! sent to the laser.

use burnworks_core::motion::Limits;
pub use burnworks_core::motion::PLANNER;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const FILE: &str = "job-time.json";

/// What finished jobs on this laser really took, compared with the plain estimate.
/// `rule`: which way of estimating it was compared with; what was learned about an older one no longer fits.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Learned { pub factor: f64, pub jobs: u32, #[serde(default)] rule: u32 }
const RULE: u32 = 1;
impl Default for Learned { fn default() -> Self { Learned { factor: 1.0, jobs: 0, rule: RULE } } }

impl Learned {
    /// What was saved, if it still fits today's way of estimating.
    pub fn current(self) -> Self { if self.rule == RULE { self } else { Self::default() } }
    /// After a finished job: `took` real seconds for a job whose plain estimate was `est`.
    /// Very short jobs and odd results (paused for ages, a jammed head) teach nothing.
    pub fn learn(&mut self, est: f64, took: f64) -> bool {
        if est < 20.0 || !took.is_finite() { return false; }
        let f = took / est;
        if !(0.2..=4.0).contains(&f) { return false; }
        self.factor = if self.jobs == 0 { f } else { 0.7 * self.factor + 0.3 * f };
        self.jobs = self.jobs.saturating_add(1);
        true
    }
    pub fn safe(&self) -> f64 { if self.factor.is_finite() { self.factor.clamp(0.2, 4.0) } else { 1.0 } }
}

/// Where a running job is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress { pub fraction: f64, pub elapsed: f64, pub left: f64, pub paused: bool }

pub struct JobClock {
    /// `cum[i]`: estimated seconds for the first `i` lines.
    cum: Vec<f64>,
    /// The lines that take time (moves), by number. GRBL holds so many moves ahead, whatever lines stand between.
    moves: Vec<usize>,
    prior: f64,
    started: Option<Instant>,
    paused: Duration,
    pause_from: Option<Instant>,
}

impl JobClock {
    pub fn new(gcode: &str, lim: &Limits, learned: &Learned) -> Self {
        let mut cum = vec![0.0];
        let mut moves = vec![];
        for (i, t) in crate::jobsim::line_times(gcode, lim).into_iter().enumerate() { if t > 0.0 { moves.push(i); } cum.push(cum.last().unwrap() + t); }
        JobClock { cum, moves, prior: learned.safe(), started: None, paused: Duration::ZERO, pause_from: None }
    }
    pub fn lines(&self) -> usize { self.cum.len() - 1 }
    /// The plain estimate from the moves, in seconds.
    pub fn plain(&self) -> f64 { *self.cum.last().unwrap() }
    /// The estimate shown before Start (corrected by earlier jobs).
    pub fn estimate(&self) -> f64 { self.plain() * self.prior }
    pub fn start(&mut self, now: Instant) { self.started = Some(now); }
    pub fn started(&self) -> bool { self.started.is_some() }

    /// Call every frame. Time spent paused is not counted as burning time.
    pub fn tick(&mut self, held: bool, now: Instant) {
        match (held, self.pause_from) {
            (true, None) => self.pause_from = Some(now),
            (false, Some(p)) => { self.paused += now.saturating_duration_since(p); self.pause_from = None; }
            _ => {}
        }
    }

    /// Seconds the job has been running, not counting pauses.
    pub fn running(&self, now: Instant) -> f64 {
        let Some(s) = self.started else { return 0.0 };
        let held = self.pause_from.map_or(Duration::ZERO, |p| now.saturating_duration_since(p));
        now.saturating_duration_since(s).saturating_sub(self.paused + held).as_secs_f64()
    }

    /// Estimated seconds that have certainly burned once `done` lines are accepted: all but the moves GRBL may hold.
    fn burned(&self, done: usize) -> f64 { let k = self.moves.partition_point(|&i| i < done); if k <= PLANNER { 0.0 } else { self.cum[self.moves[k - PLANNER]] } }

    /// `done`: lines the laser has accepted so far.
    pub fn progress(&self, done: usize, now: Instant) -> Progress {
        let total = self.plain().max(1e-6);
        let done = done.min(self.lines());
        let elapsed = self.running(now);
        // At least everything GRBL no longer holds has burned; within what it holds, go by the clock, but never
        // past the lines it has accepted. (Short jobs fit wholly in GRBL's memory, so lines alone would sit at 0%.)
        let past = self.burned(done).max((elapsed / self.prior).min(self.cum[done]));
        // Until enough of the job has run, trust earlier jobs; after that, trust this one more and more.
        let w = (past / (0.15 * total).max(30.0)).min(1.0);
        let here = if past > 0.0 { (elapsed / past).clamp(0.3, 5.0) } else { self.prior };
        let r = self.prior * (1.0 - w) + here * w;
        Progress { fraction: (past / total).clamp(0.0, 1.0), elapsed, left: ((total - past) * r).max(0.0), paused: self.pause_from.is_some() }
    }
}

/// "2:05 pm", the local time `secs` from now.
pub fn finish_at(secs: f64) -> String {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let t = now + time::Duration::seconds(secs.clamp(0.0, 1e7) as i64);
    let (h, m) = (t.hour(), t.minute());
    let day = if t.date() != now.date() { " tomorrow" } else { "" };
    format!("{}:{:02} {}{}", if h % 12 == 0 { 12 } else { h % 12 }, m, if h < 12 { "am" } else { "pm" }, day)
}

/// Short form for tight places: "6m left", "1h 05m left", "under a minute left".
pub fn short_left(secs: f64) -> String {
    let m = (secs / 60.0).ceil() as u64;
    if secs < 60.0 { "under a minute left".into() } else if m >= 60 { format!("{}h {:02}m left", m / 60, m % 60) } else { format!("{m}m left") }
}
