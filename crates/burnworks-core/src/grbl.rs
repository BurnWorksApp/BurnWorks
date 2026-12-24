//! GRBL 1.1 link, from its published interface: character-counting streaming,
//! status reports, and STOP. Bytes go out through a `Port`, so tests use a pretend laser.

use crate::checker::CheckedJob;
use crate::gate::{words, Gate, Refusal};
use crate::resume::Stopped;
use std::collections::VecDeque;

pub trait Port {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String>;
    /// Returns whatever has arrived, without waiting.
    fn read(&mut self) -> Result<Vec<u8>, String>;
    /// A second handle on the same connection, so another controller can take it over (see Controller::hand_over).
    fn try_clone_port(&self) -> Option<Box<dyn Port + Send>> { None }
}

impl Port for Box<dyn Port + Send> {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String> { (**self).write(bytes) }
    fn read(&mut self) -> Result<Vec<u8>, String> { (**self).read() }
    fn try_clone_port(&self) -> Option<Box<dyn Port + Send>> { (**self).try_clone_port() }
}

pub const RESET: u8 = 0x18;

/// A change to the running job's speed or power, by GRBL's real-time override commands. 0 puts it back to 100%;
/// 1, -1, 10 and -10 change it by that many percent. GRBL keeps each between 10% and 200%, and never burns above
/// its own 100% power ($30) or top speed, whatever the override; the job's lines (and the checker's approval of
/// them) do not change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adjust { Speed(i8), Power(i8) }

impl Adjust {
    /// GRBL's real-time byte for it (None for a step it has no command for).
    pub fn byte(self) -> Option<u8> {
        let (base, step) = match self { Adjust::Speed(s) => (0x90, s), Adjust::Power(s) => (0x99, s) };
        Some(base + match step { 0 => 0, 10 => 1, -10 => 2, 1 => 3, -1 => 4, _ => return None })
    }
}
const RX_BUFFER: usize = 127;

#[derive(Clone, Debug, PartialEq)]
pub enum State { Unknown, Idle, Run, Hold, Jog, Alarm, Door, Check, Home, Sleep }

#[derive(Clone, Debug, PartialEq)]
/// `Routine` is an everyday reply ("ok", or a `<...>` status report): kept apart from the log so it never pushes
/// warnings out of it; the Console shows them with "Show all".
pub enum Event { Line(String), Routine(String), Refused(String, Refusal), Alarm(u32), Error(u32, String), Finished, Stopped, Lost(String) }

/// Which controller software the laser runs, from what it says when it starts (or answers to `$I`).
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Firmware {
    #[default]
    Unknown,
    /// GRBL 1.1, the one BurnWorks is made for.
    Grbl(String),
    /// grblHAL and FluidNC speak GRBL 1.1's language; BurnWorks works with them the same way (less tested).
    GrblHal(String),
    FluidNc(String),
    /// Marlin with its emergency parser (see marlin.rs), and Ruida CO2 controllers (see ruida.rs): EXPERIMENTAL.
    Marlin(String),
    Ruida(String),
    /// Galvo lasers on LMC-style USB boards (see galvo.rs): EXPERIMENTAL.
    Galvo(String),
    /// K40 CO2 lasers with the M2 Nano board over USB (see k40.rs): EXPERIMENTAL.
    K40(String),
    /// Anything BurnWorks cannot run safely: nothing is sent to it (STOP may not work on it).
    NotSupported(String),
}

impl Firmware {
    pub fn name(&self) -> String {
        match self { Firmware::Unknown => "not known yet".into(), Firmware::Grbl(v) => format!("GRBL {v}"), Firmware::GrblHal(v) => format!("grblHAL {v}").trim().into(), Firmware::FluidNc(v) => format!("FluidNC {v}").trim().into(), Firmware::Marlin(v) => format!("Marlin {v} (experimental)"), Firmware::Ruida(v) => format!("Ruida {v} (experimental)"), Firmware::Galvo(v) => format!("Galvo {v} (experimental)"), Firmware::K40(v) => format!("K40 {v} (experimental)"), Firmware::NotSupported(n) => n.clone() }
    }
}

/// The version number right after `word` in `l` ("Grbl 1.1h ['$' for help]" → "1.1h").
fn version_after(l: &str, word: &str) -> String {
    l.find(word).map(|i| l[i + word.len()..].trim_start().split([' ', ':', ']', '[', '(']).next().unwrap_or("").to_string()).unwrap_or_default()
}

/// Recognises a controller's start-up line or `$I` answer. None: the line says nothing about it.
pub fn identify(l: &str) -> Option<Firmware> {
    let low = l.to_ascii_lowercase();
    if low.contains("fluidnc") { return Some(Firmware::FluidNc(version_after(&low, "fluidnc v"))); }
    if low.starts_with("grblhal") || low.starts_with("[firmware:grblhal") { return Some(Firmware::GrblHal(version_after(&low, "grblhal"))); }
    if low.starts_with("grbl ") {
        let v = version_after(l, "Grbl");
        // GRBL before 1.1 reports in another format, which BurnWorks cannot read.
        let n: Vec<u32> = v.split('.').map(|p| p.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse().unwrap_or(0)).collect();
        return Some(if n.first().copied().unwrap_or(0) == 0 || (n[0] == 1 && n.get(1).copied().unwrap_or(0) < 1) { Firmware::NotSupported(format!("GRBL {v} (older than 1.1)")) } else { Firmware::Grbl(v) });
    }
    // Marlin: the Marlin controller takes over the connection (see Controller::hand_over).
    // Only from the start of a line Marlin itself sends, never from the word appearing inside another message.
    if crate::marlin::is_marlin_hint(l) { return Some(Firmware::Marlin(String::new())); }
    if low.starts_with("smoothie") || low.starts_with("build version:") { return Some(Firmware::NotSupported("Smoothieware".into())); }
    None
}

/// What to tell the owner when a laser runs something BurnWorks cannot control.
pub fn not_supported_message(name: &str) -> String {
    format!("This laser runs {name}, which BurnWorks cannot control yet, so nothing is sent to it. BurnWorks's STOP might not work on it.\nHow to fix it: if the laser can run GRBL 1.1 (or grblHAL or FluidNC), install that; otherwise please tell us your laser model on GitHub (Help > Request a Feature), so support can be added. Disconnect for now.")
}

pub struct Link<P: Port> {
    pub port: P,
    /// The controller software, once it has said (see identify).
    pub firmware: Firmware,
    pub gate: Gate,
    pub state: State,
    /// Machine position, as last reported.
    pub mpos: [f64; 3],
    /// Work offset, once reported. Work position = machine position - offset.
    pub wco: Option<[f64; 3]>,
    /// The work offset jobs are allowed to run with. Normally zero.
    pub expected_wco: [f64; 3],
    /// Settings the controller reported, by number.
    pub settings: std::collections::BTreeMap<u32, f64>,
    queue: VecDeque<String>,
    in_flight: VecDeque<String>,
    rx: String,
    job: bool,
    /// Job lines in total, and how many the laser has answered "ok" to (only for progress and time left).
    job_total: usize,
    job_done: usize,
    pub events: Vec<Event>,
    stopped: bool,
    /// When anything last arrived from the laser (it answers status questions several times a second).
    heard: std::time::Instant,
    /// The lines of the job now running, exactly as sent (kept so a stopped job can be continued).
    sent: Vec<String>,
    /// The last job that was stopped part way, until another job starts.
    stopped_job: Option<Stopped>,
    /// Skip & Rework pieces: for each line in `sent`, its line number in the checked job (usize::MAX for script
    /// lines), whether this job may have chunks skipped, and the job line it waits before (Pause after each pass).
    orig: Vec<usize>,
    skippable: bool,
    hold: Option<usize>,
    /// How many times STOP has kept a job (a STOP with no job running keeps nothing new).
    saves: u64,
    /// The Align dot is on, or about to be (see dot).
    dot: bool,
    /// The dot is to be turned off as soon as the head stands still.
    dot_off_wanted: bool,
    /// When a reset was sent and the controller's start-up line has not come back yet. Nothing starts meanwhile:
    /// a job sent then would be cut off by the restart. (At most 2 seconds, in case a controller stays quiet.)
    reset_at: Option<std::time::Instant>,
    /// Since the last STOP: the laser raised an alarm (its position can no longer be trusted), and whether it has
    /// been homed since (which makes the position right again).
    alarm_since_stop: bool,
    homed_since_stop: bool,
    /// Set Home Here: the machine position (X, Y) the owner said is 0, 0. A reset makes GRBL forget it (it is a G92
    /// offset), so it is sent again afterwards.
    home: Option<[f64; 2]>,
    /// When BurnWorks last sent a reset: a restart it did not ask for means the laser lost power, and its position with it.
    reset_sent: Option<std::time::Instant>,
    /// Speed, travel and power overrides in percent (GRBL's "Ov:"), as last reported. None until reported.
    pub ov: Option<[u32; 3]>,
}

/// How long the Align dot stays on. The laser controller itself turns it off after this, whatever BurnWorks does.
pub const DOT_SECONDS: u32 = 30;

impl<P: Port> Link<P> {
    pub fn new(port: P) -> Self {
        Link { port, firmware: Firmware::Unknown, gate: Gate::new(), state: State::Unknown, mpos: [0.0; 3], wco: None, expected_wco: [0.0; 3], settings: Default::default(), queue: VecDeque::new(), in_flight: VecDeque::new(), rx: String::new(), job: false, job_total: 0, job_done: 0, events: vec![], stopped: false, heard: std::time::Instant::now(), sent: vec![], stopped_job: None, orig: vec![], skippable: false, hold: None, saves: 0, dot: false, dot_off_wanted: false, reset_at: None, alarm_since_stop: false, homed_since_stop: false, home: None, reset_sent: None, ov: None }
    }

    /// STOP. Drops everything waiting, then sends GRBL's reset byte. Never queued, never gated.
    /// Safe to call at any time and any number of times.
    pub fn stop(&mut self) {
        if self.job { self.stopped_job = Some(Stopped { lines: std::mem::take(&mut self.sent), done: self.job_done }); self.saves += 1; }
        self.orig.clear();
        self.skippable = false;
        self.hold = None;
        self.dot = false;
        self.dot_off_wanted = false;
        self.alarm_since_stop = false;
        self.homed_since_stop = false;
        self.queue.clear();
        self.in_flight.clear();
        self.job = false;
        self.stopped = true;
        self.reset_at = Some(std::time::Instant::now());
        self.reset_sent = self.reset_at;
        // A reset puts the speed and power overrides back to 100%.
        self.ov = None;
        let first = self.port.write(&[RESET]);
        let second = self.port.write(&[RESET]); // repeated in case a byte is lost
        self.gate.after_reset();
        self.events.push(match first.and(second) { Ok(()) => Event::Stopped, Err(e) => Event::Lost(format!("STOP could not be sent: {e}. Use the laser's power switch.")) });
    }

    /// After STOP nothing is sent until the user clears it.
    pub fn clear_stop(&mut self) { self.stopped = false; }
    pub fn work_pos(&self) -> [f64; 3] { let mut o = self.wco.unwrap_or_default(); if let Some(h) = self.home { o[0] = h[0]; o[1] = h[1]; } std::array::from_fn(|i| self.mpos[i] - o[i]) }
    /// Set Home Here: the head stands in the home corner, so where it is now is X 0, Y 0. Nothing moves.
    pub fn home_here(&mut self) -> Result<(), Refusal> {
        self.supported()?;
        if self.stopped || self.busy() || self.state != State::Idle || self.wco.is_none() { return Err(Refusal::Unsupported("the laser must be standing still and ready: wait a moment and try again".into())); }
        self.send("G92 X0 Y0")?;
        self.home = Some([self.mpos[0], self.mpos[1]]);
        self.expected_wco = [self.mpos[0], self.mpos[1], 0.0];
        Ok(())
    }
    /// Home was set by hand (and not cleared or homed over since).
    pub fn home_set(&self) -> bool { self.home.is_some() }
    fn forget_home(&mut self) { if self.home.take().is_some() { self.expected_wco = [0.0; 3]; } }
    /// After a reset GRBL has forgotten the home set by hand: it is told again once the laser stands still and ready.
    fn keep_home(&mut self) {
        let (Some(h), Some(w)) = (self.home, self.wco) else { return };
        if self.stopped || self.busy() || self.state != State::Idle || (0..2).all(|i| (w[i] - h[i]).abs() <= 0.01) { return; }
        self.queue.push_back(format!("G21 G92 X{:.3} Y{:.3}", self.mpos[0] - h[0], self.mpos[1] - h[1]));
        self.wco = None;
        self.pump();
    }
    pub fn is_stopped(&self) -> bool { self.stopped }
    /// Running something, or restarting after a reset (see reset_at).
    pub fn busy(&self) -> bool { self.job || self.dot || self.restarting() || !self.queue.is_empty() || !self.in_flight.is_empty() }
    fn restarting(&self) -> bool { self.reset_at.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(2)) }
    pub fn laser_may_be_on(&self) -> bool { self.gate.laser_commanded_on() || self.job || self.dot }
    /// The Align dot is on (or on its way).
    pub fn dot_on(&self) -> bool { self.dot }
    /// The last job stopped part way, if it can still be continued.
    pub fn stopped_job(&self) -> Option<&Stopped> { self.stopped_job.as_ref() }
    pub fn forget_stopped_job(&mut self) { self.stopped_job = None; }
    /// Goes up each time STOP keeps a job.
    pub fn saves(&self) -> u64 { self.saves }
    /// The laser's position can be trusted again after the last STOP: no alarm since, or homed since.
    pub fn position_ok(&self) -> bool { !self.alarm_since_stop || self.homed_since_stop }

    /// Continues the stopped job (see resume.rs). Only when its position can be trusted, and every line is gated.
    /// With `fit` (from Align), the rest of the job is moved and turned to where the material is now: only small
    /// corrections, and never past the bed's edges.
    pub fn start_continue(&mut self, fit: Option<&crate::resume::Fit>) -> Result<(), Refusal> {
        let Some(st) = self.stopped_job.clone() else { return Err(Refusal::Unsupported("there is no stopped job to continue".into())) };
        self.ready_to_start()?;
        // Without homing, the position after a STOP mid-move may be a little off: only an Align correction (where the
        // owner found the burned spots with the dot) makes it right again.
        if !self.position_ok() && fit.is_none() { return Err(Refusal::Unsupported("the laser lost its position when it was stopped: home it first, or use Align".into())); }
        let mut lines = crate::resume::continue_lines(&st).map_err(Refusal::Unsupported)?;
        if let Some(f) = fit {
            crate::resume::fit_ok(f, &crate::resume::burned_points(&st)).map_err(Refusal::Unsupported)?;
            lines = crate::resume::moved_lines(&lines, f).map_err(Refusal::Unsupported)?;
            if let (Some(&w), Some(&h)) = (self.settings.get(&130), self.settings.get(&131)) {
                let out = crate::resume::positions(&lines).into_iter().find(|p| p.0 < -0.001 || p.1 < -0.001 || p.0 > w + 0.001 || p.1 > h + 0.001);
                if let Some(p) = out { return Err(Refusal::Unsupported(format!("with the correction the job would go off the bed (X{:.1} Y{:.1})", p.0, p.1))); }
            }
        }
        let mut g = self.gate.clone();
        let lines = lines.iter().map(|l| g.check(l)).collect::<Result<Vec<_>, _>>()?;
        self.begin(g, lines);
        Ok(())
    }

    /// The Align dot: moves to (x, y) with the laser off, turns the laser on at power s without moving, waits
    /// DOT_SECONDS, and turns it off. All of it is sent at once, so the laser controller turns the dot off by itself
    /// even if BurnWorks stops answering or the cable comes out. Never while a job runs or after STOP.
    pub fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal> {
        self.ready_to_start()?;
        if !(s.is_finite() && s > 0.0) { return Err(Refusal::Unsupported("the dot needs some power".into())); }
        let mut g = self.gate.clone();
        let lines = ["G21".to_string(), "G90".into(), "M5".into(), format!("G0 X{x:.3} Y{y:.3}"), "G1 F600".into(), format!("M3 S{s:.3}"), format!("G4 P{DOT_SECONDS}"), "M5".into()];
        let lines = lines.iter().map(|l| g.check(l)).collect::<Result<Vec<_>, _>>()?;
        if g.laser_commanded_on() { return Err(Refusal::Unsupported("the dot would not end with the laser off".into())); }
        self.gate = g;
        self.queue.extend(lines);
        self.dot = true;
        self.state = State::Unknown;
        self.pump();
        Ok(())
    }

    /// Turns the Align dot off: nothing more of it is sent, and GRBL's reset (which also drops what it already has)
    /// goes as soon as the head is not travelling to the dot. A reset while it travels would lose its position, and
    /// the laser is always off while it travels. Not a STOP: nothing needs clearing afterwards.
    pub fn dot_off(&mut self) {
        if !self.dot { return; }
        self.queue.clear();
        self.dot_off_wanted = true;
        self.dot_off_now_if_still();
    }
    fn dot_off_now_if_still(&mut self) {
        if !(self.dot && self.dot_off_wanted) || matches!(self.state, State::Run | State::Jog | State::Home | State::Unknown) { return; }
        self.dot = false;
        self.dot_off_wanted = false;
        self.queue.clear();
        self.in_flight.clear();
        self.reset_at = Some(std::time::Instant::now());
        self.reset_sent = self.reset_at;
        let first = self.port.write(&[RESET]);
        let second = self.port.write(&[RESET]);
        self.gate.after_reset();
        self.events.push(match first.and(second) { Ok(()) => Event::Line("Align dot off.".into()), Err(e) => Event::Lost(format!("The dot could not be turned off: {e}. Use the laser's power switch.")) });
    }
    /// While a job runs: (lines the laser has accepted, lines in the job). Only for showing progress.
    pub fn job_progress(&self) -> Option<(usize, usize)> { self.job.then_some((self.job_done, self.job_total)) }

    pub fn send(&mut self, line: &str) -> Result<(), Refusal> {
        self.supported()?;
        if self.stopped { return Err(Refusal::Unsupported("stopped: press Clear first".into())); }
        // Lines typed while a job runs would be sent after it, mixed into its end; settings would even make the laser
        // refuse them and stop the job. Pause, resume and STOP are separate real-time keys and always work.
        if self.job { return Err(Refusal::Unsupported("a job is running: wait for it to finish (or press STOP), then send it".into())); }
        let l = self.gate.check(line)?;
        let up = l.to_ascii_uppercase();
        // A setting written here ($13 inches, $32 laser mode...) is read back, so what BurnWorks knows stays true.
        let setting = up.starts_with('$') && !up.starts_with("$J=") && up.contains('=');
        // A new zero point (G10, G92, G54 to G59) is not trusted until the laser reports it.
        if !up.starts_with('$') && words(&up).is_ok_and(|w| w.iter().any(|&(c, v)| c == 'G' && [10.0, 54.0, 55.0, 56.0, 57.0, 58.0, 59.0, 92.0, 92.1].contains(&v))) { self.wco = None; self.forget_home(); }
        // Several settings written at once are read back once, after the last (a waiting "$$" moves to the end).
        if setting { self.queue.retain(|q| q != "$$"); }
        self.queue.push_back(l);
        if setting { self.queue.push_back("$$".into()); }
        self.pump();
        Ok(())
    }

    /// Takes only jobs the checker approved, then gates every line before the first one is sent.
    pub fn start_job(&mut self, job: &CheckedJob) -> Result<(), Refusal> { self.start_job_with(job, "", "") }

    /// A checked job with the device's start and end scripts around it, all sent as one job. Every script line
    /// must pass the stricter script rule (never laser-on, never moving the job) and the gate, and the whole job is
    /// checked before the first line is sent. The job itself still starts with its own G21 G90 G54 M5.
    pub fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.ready_to_start()?;
        // The job must have been made for this laser's own 100% value.
        if self.gate.max_s().ok_or(Refusal::MaxPowerUnknown)? != job.max_s() { return Err(Refusal::Unsupported("the job was made for a different 100% value".into())); }
        let mut g = self.gate.clone();
        let mut lines = Vec::new();
        let script = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(str::to_string).collect::<Vec<_>>();
        let (start, end) = (script(start), script(end));
        if start.len() + end.len() > 200 { return Err(Refusal::Unsupported("start and end scripts are limited to 200 lines".into())); }
        for l in &start { crate::gate::script_line(l)?; lines.push(g.check(l)?); }
        for l in job.gcode().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) { lines.push(g.check(l)?); }
        for l in &end { crate::gate::script_line(l)?; lines.push(g.check(l)?); }
        let n = lines.len();
        self.begin(g, lines);
        // Job lines are numbered as in the checked job (the scripts round it are not part of any chunk).
        self.orig = (0..n).map(|i| if i >= start.len() && i < n - end.len() { i - start.len() } else { usize::MAX }).collect();
        self.skippable = true;
        Ok(())
    }

    /// Skip & Rework pieces: drops these chunks of the running job (job line ranges, as numbered in the checked job).
    /// Only chunks not one line of which has been sent yet: a chunk already started finishes. Each chunk starts with
    /// a travel move with the laser off, so what is left burns only what it would have burned anyway. Returns how
    /// many chunks were dropped. The dropped lines are gone from the kept job too, so Continue after STOP skips them.
    pub fn skip_chunks(&mut self, ranges: &[(usize, usize)]) -> Result<usize, Refusal> {
        if !self.job || !self.skippable || self.stopped { return Err(Refusal::Unsupported("pieces can only be skipped while a job made in pieces is running".into())); }
        let unsent = self.sent.len() - self.queue.len();
        let mut drop: Vec<usize> = vec![];
        let mut n = 0;
        for &(a, b) in ranges {
            let at: Vec<usize> = (0..self.sent.len()).filter(|&i| (a..b).contains(&self.orig[i])).collect();
            if at.is_empty() || at[0] < unsent { continue; }
            drop.extend(at);
            n += 1;
        }
        drop.sort_unstable();
        drop.dedup();
        for &i in drop.iter().rev() { self.sent.remove(i); self.orig.remove(i); self.queue.remove(i - unsent); }
        self.job_total = self.sent.len();
        self.pump();
        Ok(n)
    }
    /// Pause after each pass: nothing from job line `at` on is sent until this is called again (None: go on). The
    /// laser finishes what it has, which ends with the laser off, and stands still.
    pub fn hold_at(&mut self, at: Option<usize>) -> Result<(), Refusal> {
        if !self.job || !self.skippable || self.stopped { return Err(Refusal::Unsupported("only a running job made in pieces can wait between passes".into())); }
        self.hold = at;
        self.pump();
        Ok(())
    }
    /// The checked job's line number of the next line the laser has not yet answered (None: no job made in pieces).
    pub fn job_line(&self) -> Option<usize> {
        if !self.job || !self.skippable { return None; }
        self.orig.get(self.job_done.min(self.orig.len())..).and_then(|r| r.iter().find(|&&o| o != usize::MAX).copied()).or(Some(usize::MAX))
    }

    /// Nothing may be running, and the bed-limit checks are only true for the expected zero point.
    fn ready_to_start(&self) -> Result<(), Refusal> {
        self.supported()?;
        if self.stopped || self.busy() { return Err(Refusal::Unsupported("the laser is stopped or busy".into())); }
        if self.restarting() { return Err(Refusal::Unsupported("the laser is restarting after a reset; wait a moment and try again".into())); }
        let Some(w) = self.wco else { return Err(Refusal::Unsupported("the laser has not reported its zero-point offset yet; wait a moment and try again".into())) };
        if (0..2).any(|i| (w[i] - self.expected_wco[i]).abs() > 0.01) { return Err(Refusal::Unsupported(format!("the laser's zero point is shifted by X{} Y{}; clear the offset first", w[0], w[1]))); }
        Ok(())
    }
    /// Nothing at all goes to a controller BurnWorks cannot run (its STOP may not work there).
    fn supported(&self) -> Result<(), Refusal> {
        if let Firmware::NotSupported(n) = &self.firmware { return Err(Refusal::Unsupported(format!("this laser runs {n}, which BurnWorks cannot control yet"))); }
        // A Marlin laser speaks another language: nothing more goes out this way until its own controller takes over.
        if let Firmware::Marlin(_) = &self.firmware { return Err(Refusal::Unsupported("this laser runs Marlin; BurnWorks is switching to Marlin commands".into())); }
        Ok(())
    }
    fn begin(&mut self, g: Gate, lines: Vec<String>) {
        // Every job starts at its own speed and power: changes made during the last one go back to 100%.
        let _ = self.raw(0x90);
        let _ = self.raw(0x99);
        self.ov = Some([100, self.ov.map_or(100, |o| o[1]), 100]);
        self.gate = g;
        self.orig = vec![usize::MAX; lines.len()];
        self.skippable = false;
        self.hold = None;
        self.sent = lines.clone();
        self.stopped_job = None;
        self.job_total = lines.len();
        self.job_done = 0;
        self.queue.extend(lines);
        self.job = true;
        self.state = State::Unknown;
        self.pump();
    }

    /// A G-code file made elsewhere (Run G-code). It has no design, so it is not a checked job, but it is run like
    /// one: every line passes the gate before the first is sent (one refused line and nothing is sent), it needs the
    /// expected zero point (its bed check assumed it), shows progress, and a line the laser rejects stops it.
    pub fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let mut g = self.gate.clone();
        let lines = file.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).map(|l| {
            let up = l.to_ascii_uppercase();
            // Settings and other $ commands are not part of a job (the laser refuses most of them while running).
            if up.starts_with('$') && !up.starts_with("$J=") && up != "$H" { return Err(Refusal::Unsupported(format!("{l} in a file (settings are not sent from files)"))); }
            g.check(l)
        }).collect::<Result<Vec<_>, _>>()?;
        if lines.is_empty() { return Err(Refusal::Unsupported("the file has no commands".into())); }
        self.begin(g, lines);
        Ok(())
    }

    /// How long since the laser last sent anything. A laser that is on and connected answers status questions
    /// several times a second, so a few seconds of silence means it has frozen or the cable is out.
    pub fn quiet_for(&self) -> std::time::Duration { self.heard.elapsed() }

    pub fn ask_status(&mut self) { let _ = self.raw(b'?'); }
    pub fn pause(&mut self) { let _ = self.raw(b'!'); }
    pub fn resume(&mut self) { if !self.stopped { let _ = self.raw(b'~'); } }
    pub fn cancel_jog(&mut self) { let _ = self.raw(0x85); }
    /// Changes the running job's speed or power (see Adjust). Only while a job runs, and never after STOP.
    pub fn adjust(&mut self, a: Adjust) -> Result<(), Refusal> {
        self.supported()?;
        if self.stopped || !self.job { return Err(Refusal::Unsupported("speed and power can only be changed while a job is running".into())); }
        let b = a.byte().ok_or_else(|| Refusal::Unsupported("that step is not one the laser knows (use 1 or 10 percent)".into()))?;
        self.raw(b).map_err(Refusal::Unsupported)?;
        // Shown at once; the laser's own report corrects it a moment later.
        if let Some(o) = self.ov.as_mut() {
            let (i, s) = match a { Adjust::Speed(s) => (0, s as i32), Adjust::Power(s) => (2, s as i32) };
            o[i] = if s == 0 { 100 } else { (o[i] as i32 + s).clamp(10, 200) as u32 };
        }
        Ok(())
    }
    fn raw(&mut self, b: u8) -> Result<(), String> { self.port.write(&[b]).inspect_err(|e| self.events.push(Event::Lost(e.clone()))) }

    fn pump(&mut self) {
        if self.supported().is_err() { self.queue.clear(); return; }
        while let Some(next) = self.queue.front() {
            // Pause after each pass: the next pass waits.
            if let (true, Some(h)) = (self.job, self.hold) { if self.orig.get(self.sent.len() - self.queue.len()).is_some_and(|&o| o != usize::MAX && o >= h) { break; } }
            let used: usize = self.in_flight.iter().map(|l| l.len() + 1).sum();
            if used + next.len() + 1 > RX_BUFFER { break; }
            let l = self.queue.pop_front().unwrap();
            if let Err(e) = self.port.write(format!("{l}\n").as_bytes()) { self.queue.clear(); self.job = false; self.events.push(Event::Lost(e)); return; }
            self.in_flight.push_back(l);
        }
    }

    /// Call often. Reads replies and sends more.
    pub fn poll(&mut self) {
        match self.port.read() {
            Ok(b) => { if !b.is_empty() { self.heard = std::time::Instant::now(); } self.rx.push_str(&String::from_utf8_lossy(&b)) }
            Err(e) => { self.queue.clear(); self.job = false; self.events.push(Event::Lost(e)); return; }
        }
        while let Some(i) = self.rx.find('\n') {
            let line: String = self.rx.drain(..=i).collect();
            self.reply(line.trim());
        }
        if !self.stopped { self.pump(); }
        self.keep_home();
        self.dot_off_now_if_still();
        if self.job && self.queue.is_empty() && self.in_flight.is_empty() && self.state == State::Idle { self.job = false; self.sent.clear(); self.orig.clear(); self.skippable = false; self.hold = None; self.events.push(Event::Finished); }
        if self.dot && self.queue.is_empty() && self.in_flight.is_empty() && self.state == State::Idle { self.dot = false; self.events.push(Event::Line(format!("Align dot off ({DOT_SECONDS} seconds are up)."))); }
    }

    fn reply(&mut self, l: &str) {
        if l.is_empty() { return; }
        if let Some(f) = identify(l) {
            // A later answer naming the same controller without its version (grblHAL's $I) keeps the version.
            let same_kind = std::mem::discriminant(&f) == std::mem::discriminant(&self.firmware);
            // Once known, the controller only changes when it restarts and says its name again: a message that
            // merely mentions another controller can never switch BurnWorks to another language mid-job.
            let may_change = self.firmware == Firmware::Unknown || l.to_ascii_lowercase().starts_with("grbl");
            if !same_kind && may_change {
                if let Firmware::NotSupported(n) = &f {
                    self.queue.clear();
                    self.in_flight.clear();
                    self.events.push(Event::Line(format!("NOT SUPPORTED: {}", not_supported_message(n))));
                }
                self.firmware = f;
            }
        }
        if l == "ok" {
            // An "ok" with no line waiting (some firmware sends extra ones) is ignored rather than counted.
            let done = self.in_flight.pop_front();
            if done.as_deref() == Some("$H") {
                self.homed_since_stop = true;
                // The laser found its own home: the one set by hand is over.
                if self.home.is_some() { self.forget_home(); self.wco = None; self.queue.push_back("G92.1".into()); }
            }
            let was = done.is_some();
            // Only a status newer than this reply counts (an older "Idle" could end a job or the dot too early).
            if self.job || self.dot { self.state = State::Unknown; }
            if self.job && was { self.job_done = (self.job_done + 1).min(self.job_total); }
            self.events.push(Event::Routine("ok".into()));
            return;
        } // only a status newer than the last line counts
        if let Some(n) = l.strip_prefix("error:") {
            let which = self.in_flight.pop_front().unwrap_or_default();
            let code = n.trim().parse().unwrap_or(0);
            let was_job = self.job;
            // A laser that does not take a zero point: do not ask it again and again.
            if which.contains("G92 ") { self.forget_home(); }
            self.events.push(Event::Error(code, which));
            if was_job { self.stop(); } // a job with a rejected line is not the checked job any more
            return;
        }
        if let Some(n) = l.strip_prefix("ALARM:") {
            self.state = State::Alarm;
            let code = n.trim().parse().unwrap_or(0);
            self.stop();
            self.alarm_since_stop = true;
            self.events.push(Event::Alarm(code));
            return;
        }
        if l.starts_with("Grbl") {
            self.reset_at = None;
            if !self.reset_sent.is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(5)) { self.forget_home(); }
            if self.job { self.stop(); self.events.push(Event::Lost("The controller restarted during a job.".into())); }
            // Lines queued before the restart were meant for the old state: none of them is sent afterwards.
            self.queue.clear();
            self.in_flight.clear();
            self.gate.after_reset();
            // A restart clears G92 offsets, so the zero point must be reported again before a job may start.
            self.wco = None;
            // Settings not read yet (the restart came before the answer): ask again, so the laser can be used.
            if self.settings.is_empty() && !self.stopped { self.queue.push_back("$$".into()); }
        }
        if let Some(b) = l.strip_prefix('<').and_then(|b| b.strip_suffix('>')) { self.status(b); self.events.push(Event::Routine(l.to_string())); return; }
        if l.starts_with('$') {
            self.gate.learn(l);
            if let Some((k, v)) = l[1..].split_once('=') { if let (Ok(k), Ok(v)) = (k.parse(), v.split_whitespace().next().unwrap_or("").parse()) { self.settings.insert(k, v); } }
        }
        self.events.push(Event::Line(l.to_string()));
    }

    fn status(&mut self, b: &str) {
        let mut p = b.split('|');
        self.state = match p.next().unwrap_or("").split(':').next().unwrap_or("") {
            "Idle" => State::Idle, "Run" => State::Run, "Hold" => State::Hold, "Jog" => State::Jog, "Alarm" => State::Alarm,
            "Door" => State::Door, "Check" => State::Check, "Home" => State::Home, "Sleep" => State::Sleep, _ => State::Unknown,
        };
        // Locked in alarm: whatever the reason, the position is not trusted for continuing until the laser is homed.
        if self.state == State::Alarm { self.alarm_since_stop = true; }
        // $13=1: the laser reports positions in inches; everything here is millimetres.
        let k = if self.settings.get(&13) == Some(&1.0) { 25.4 } else { 1.0 };
        let three = |v: &str| { let n: Vec<f64> = v.split(',').filter_map(|n| n.parse().ok()).collect(); (n.len() >= 3 && n.iter().all(|x| x.is_finite())).then(|| [n[0] * k, n[1] * k, n[2] * k]) };
        // The offset first: a work position (WPos) in the same report is only right with it.
        if let Some(v) = p.clone().find_map(|f| f.strip_prefix("WCO:")).and_then(three) { self.wco = Some(v); }
        for f in p {
            if let Some(v) = f.strip_prefix("MPos:").and_then(three) { self.mpos = v; }
            if let Some(v) = f.strip_prefix("WPos:").and_then(three) { let o = self.wco.unwrap_or_default(); self.mpos = std::array::from_fn(|i| v[i] + o[i]); }
            // GRBL sends the overrides only now and then (and when they change): the last ones stay meanwhile.
            if let Some(v) = f.strip_prefix("Ov:") { let n: Vec<u32> = v.split(',').filter_map(|n| n.trim().parse().ok()).collect(); if n.len() >= 3 { self.ov = Some([n[0], n[1], n[2]]); } }
        }
    }
}
