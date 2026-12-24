//! The laser link on its own thread. STOP is a flag this thread checks before anything else,
//! so it does not wait for the screen, for a calculation, or for queued commands.

use burnworks_core::checker::CheckedJob;
use burnworks_core::controller::Controller;
use burnworks_core::grbl::{Event, Link, Port, State};
use burnworks_core::resume::Fit;
use burnworks_core::sim::SimLaser;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// `StartWith`: a job with the device's start and end scripts around it (jobs only, never framing).
/// `Stream`: a G-code file made elsewhere (Run G-code), gated whole and run like a job.
/// `StartWith` and `Stream` are burns: when one finishes normally, `Snap::burns_done` goes up (framing never counts).
/// Continue: the burn STOP interrupted, from a little before where it stopped (with an Align correction, if any).
/// HomeHere: where the head stands now is X 0, Y 0 (nothing moves).
/// Dot: the Align dot at X, Y and power S (it turns itself off after DOT_SECONDS); DotOff turns it off now.
pub enum Cmd { Send(String), Start(CheckedJob), StartWith(CheckedJob, String, String), Stream(Vec<String>), Pause, Resume, CancelJog, ClearStop, Continue(Option<Fit>), Dot(f64, f64, f64), DotOff, ForgetStopped, HomeHere, Adjust(burnworks_core::grbl::Adjust), SkipChunks(Vec<(usize, usize)>), HoldAt(Option<usize>) }

/// A burn that STOP interrupted and that can be continued.
#[derive(Clone, Debug, PartialEq)]
pub struct Resume {
    /// The line it starts again from, and how many lines the burn has.
    pub restart: usize,
    pub total: usize,
    /// Spots it had already burned (for Align), in job millimetres.
    pub points: Vec<(f64, f64)>,
    /// What a continue sends (before any Align correction), for the time left while it runs.
    pub rest: Arc<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Snap {
    pub connected: bool,
    pub state: Option<State>,
    pub work: [f64; 3],
    pub wco: Option<[f64; 3]>,
    pub max_s: Option<f64>,
    pub settings: BTreeMap<u32, f64>,
    pub busy: bool,
    pub may_be_on: bool,
    pub stopped: bool,
    pub log: Vec<String>,
    /// How many log lines there have ever been (the log keeps only the last 500), so new ones can be told apart.
    pub log_total: u64,
    /// The laser's latest routine replies ("ok" and status reports), oldest first; Console > Show all.
    pub chatter: Vec<String>,
    /// While a job runs: (lines the laser has accepted, lines in the job).
    pub job: Option<(usize, usize)>,
    /// Seconds since the laser last sent anything (it normally answers several times a second).
    pub quiet: f64,
    /// True while BurnWorks is keeping Windows from going to sleep (a job running, or the laser may be on).
    pub awake: bool,
    /// How many burns (a job from the Start window, or Run G-code) have finished normally since connecting. Jogging,
    /// framing and console lines never count, so only a real finished burn moves the laser to the finish position.
    pub burns_done: u64,
    /// A burn STOP interrupted, while it can still be continued.
    pub resume: Option<Arc<Resume>>,
    /// The Align dot is on.
    pub dot_on: bool,
    /// While a job runs: its speed, travel and power overrides in percent (100 = as the layers say).
    pub ov: Option<[u32; 3]>,
    /// The overrides when the last burn finished normally (see burns_done).
    pub finished_ov: Option<[u32; 3]>,
    /// The laser's position can be trusted (no alarm since the last STOP, or homed since).
    pub position_ok: bool,
    /// Home was set by hand (Set Home Here).
    pub home_set: bool,
    /// The controller software (GRBL 1.1h, grblHAL, FluidNC...), and its name when BurnWorks cannot control it.
    pub firmware: String,
    pub unsupported: Option<String>,
    /// While a job made in pieces runs: the job line the laser has reached (see Controller::job_line).
    pub job_line: Option<usize>,
}

struct Shared { stop: AtomicBool, stops_done: AtomicU64, snap: Mutex<Snap> }

/// Presses this laser's EMERGENCY STOP from any thread. Never blocks.
#[derive(Clone)]
pub struct Stopper(Arc<Shared>);
impl Stopper { pub fn stop(&self) { self.0.stop.store(true, Ordering::SeqCst); } }

/// Closing or dropping this stops the laser first.
pub struct Laser { shared: Arc<Shared>, tx: Option<Sender<Cmd>>, thread: Option<std::thread::JoinHandle<()>>, pub pretend: bool }

impl Laser {
    pub fn pretend() -> Laser { Laser::start(SimLaser::realtime(), true) }

    pub fn open(name: &str, baud: u32) -> Result<Laser, String> {
        let p = serialport::new(name, baud).timeout(Duration::from_millis(50)).open().map_err(|e| format!("Could not open {name}: {e}"))?;
        Ok(Laser::start(Serial(p), false))
    }

    /// A LaserPecker that speaks G-code over USB (EXPERIMENTAL, see burnworks_core::pecker).
    pub fn open_pecker(name: &str, model: burnworks_core::pecker::Model) -> Result<Laser, String> {
        burnworks_core::pecker::not_possible(model).map_or(Ok(()), Err)?;
        let p = serialport::new(name, burnworks_core::pecker::profile(model).baud).timeout(Duration::from_millis(50)).open().map_err(|e| format!("Could not open {name}: {e}"))?;
        Ok(Laser::start_with(Box::new(burnworks_core::pecker::PeckerLink::new(Link::new(Serial(p)), model)?), false))
    }
    /// The practice LaserPecker: its bed size, top speed and 100% value, at real speed. None: no practice for it.
    pub fn pretend_pecker(model: burnworks_core::pecker::Model) -> Option<Laser> {
        let sim = burnworks_core::pecker::practice(model)?;
        Some(Laser::start_with(Box::new(burnworks_core::pecker::PeckerLink::new(Link::new(sim), model).ok()?), true))
    }

    /// The practice K40 (M2 Nano board): the pretend board, at real speed, with this bed size (mm).
    /// The practice galvo laser: the pretend LMC board, at real speed, with this lens set-up.
    pub fn pretend_galvo(setup: burnworks_core::galvo::Setup) -> Laser {
        use burnworks_core::galvo::{GalvoLink, GalvoSim};
        Laser::start_with(Box::new(GalvoLink::new(GalvoSim::realtime(), setup)), true)
    }
    pub fn pretend_k40(bed: [f64; 2]) -> Laser {
        use burnworks_core::k40::{K40Link, K40Sim};
        Laser::start_with(Box::new(K40Link::practice(K40Sim::realtime(), bed)), true)
    }

    pub fn start<P: Port + Send + 'static>(port: P, pretend: bool) -> Laser { Laser::start_with(Box::new(Link::new(port)), pretend) }

    /// Any kind of controller (GRBL over USB, or another one such as a network laser).
    pub fn start_with(controller: Box<dyn Controller>, pretend: bool) -> Laser {
        let shared = Arc::new(Shared { stop: AtomicBool::new(false), stops_done: AtomicU64::new(0), snap: Mutex::new(Snap { connected: true, ..Default::default() }) });
        let (tx, rx) = channel();
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("laser".into()).spawn(move || run(controller, rx, s)).expect("thread");
        Laser { shared, tx: Some(tx), thread: Some(thread), pretend }
    }

    /// EMERGENCY STOP. Never blocks.
    pub fn stop(&self) { self.shared.stop.store(true, Ordering::SeqCst); }
    /// A STOP that can be pressed from another thread (the STOP windows and F9 outside BurnWorks's window).
    pub fn stopper(&self) -> Stopper { Stopper(self.shared.clone()) }
    pub fn stops_done(&self) -> u64 { self.shared.stops_done.load(Ordering::SeqCst) }
    pub fn snap(&self) -> Snap { self.shared.snap.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn cmd(&self, c: Cmd) { if let Some(t) = &self.tx { let _ = t.send(c); } }
    pub fn send(&self, s: impl Into<String>) { self.cmd(Cmd::Send(s.into())); }
}
impl Drop for Laser {
    fn drop(&mut self) {
        self.stop();
        self.tx = None;
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

/// How long after sending a jog the head counts as moving even if the laser's last report said Idle (it reports
/// every 150 ms), and the longest a job waits for the head to stop.
const JOG_SETTLE: Duration = Duration::from_millis(400);
const HOLD_MAX: Duration = Duration::from_secs(30);

/// Commands that start the head moving on a job (and that the laser refuses while it is jogging).
fn starts_motion(c: &Cmd) -> bool { matches!(c, Cmd::StartWith(..) | Cmd::Start(_) | Cmd::Stream(_) | Cmd::Continue(_) | Cmd::Dot(..)) }
/// The head is still moving from a jog (or one was sent a moment ago).
fn moving(state: Option<State>, jog_at: Option<Instant>) -> bool { matches!(state, Some(State::Jog)) || jog_at.is_some_and(|t| t.elapsed() < JOG_SETTLE) }

/// Waits a moment for a command. Windows rounds `recv_timeout` up to about 15 ms, and a GRBL laser holds only 127 bytes
/// (about five short lines): detailed work would run out of lines and stutter. While the laser is busy the wait is a
/// sleep, which Windows keeps to the millisecond.
fn next_cmd(rx: &Receiver<Cmd>, streaming: bool) -> Result<Cmd, RecvTimeoutError> {
    use std::sync::mpsc::TryRecvError;
    if !streaming { return rx.recv_timeout(Duration::from_millis(3)); }
    if let Ok(c) = rx.try_recv() { return Ok(c); }
    std::thread::sleep(Duration::from_millis(2));
    rx.try_recv().map_err(|e| match e { TryRecvError::Empty => RecvTimeoutError::Timeout, TryRecvError::Disconnected => RecvTimeoutError::Disconnected })
}

/// If the link thread ever panics, this still resets the laser on the way out.
struct Guard(Box<dyn Controller>);
impl Drop for Guard { fn drop(&mut self) { self.0.stop(); } }

fn run(link: Box<dyn Controller>, rx: Receiver<Cmd>, s: Arc<Shared>) {
    let mut g = Guard(link);
    let mut log: Vec<String> = vec!["Connected. Reading the laser's settings...".into()];
    let mut chatter: Vec<String> = vec![];
    let mut last_ask = Instant::now() - Duration::from_secs(1);
    let born = Instant::now();
    let mut asked_settings = false;
    let mut lost = false;
    let (mut total, mut prev_len) = (log.len() as u64, log.len());
    // Windows must not sleep while a job runs or the laser may be on: sleep would stop the USB link mid-job.
    // Held on this thread (Windows ties the request to it) and released as soon as it is not needed.
    let mut awake: Option<keepawake::KeepAwake> = None;
    let mut awake_failed = false;
    // Whether the job running now is a burn (not framing), and how many burns have finished.
    let (mut burning, mut burns_done) = (false, 0u64);
    // The speed and power overrides when the last burn finished (see Snap::finished_ov).
    let mut finished_ov: Option<[u32; 3]> = None;
    let mut resume: Option<Arc<Resume>> = None;
    // STOP keeps the job it interrupted; saves tells a STOP that kept one from a later one that kept nothing
    // (an ALARM straight after STOP stops again, and must not lose the burn).
    let mut saves = 0u64;
    // A job (or framing, a G-code file, Continue, the Align dot) that arrives while the head is still moving, such as
    // the move back to the finish position after the last job, would be refused by the laser (error 9) and stopped at
    // once. It is held here until the laser stands still. STOP drops it. `jog_at`: when the last jog was sent (the
    // laser's next report may still say Idle).
    let mut held: Option<(Cmd, Instant)> = None;
    let mut jog_at: Option<Instant> = None;
    let mut streaming = false;
    // Pause after each pass, sent just before its job starts: applied the moment the job starts, before more than a
    // few of its lines have gone out (a small job would otherwise be sent whole before the hold arrived).
    let mut hold_next: Option<Option<usize>> = None;
    loop {
        if s.stop.swap(false, Ordering::SeqCst) { g.0.stop(); s.stops_done.fetch_add(1, Ordering::SeqCst); if held.take().is_some() { log.push("The job waiting for the head to stop moving was not started (STOP).".into()); } }
        let mut next: Option<Cmd> = None;
        match next_cmd(&rx, streaming) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(c) => {
                if s.stop.swap(false, Ordering::SeqCst) { g.0.stop(); s.stops_done.fetch_add(1, Ordering::SeqCst); if held.take().is_some() { log.push("The job waiting for the head to stop moving was not started (STOP).".into()); } }
                if starts_motion(&c) && (held.is_some() || moving(g.0.status().state, jog_at)) {
                    if held.is_some() { log.push("BLOCKED job: another job is already waiting for the head to stop moving.".into()); }
                    else { log.push("Waiting for the head to stop moving before the job starts...".into()); held = Some((c, Instant::now())); }
                } else { next = Some(c); }
            }
        }
        if next.is_none() {
            if let Some((_, since)) = &held {
                if !moving(g.0.status().state, jog_at) { next = held.take().map(|h| h.0); }
                else if since.elapsed() > HOLD_MAX { held = None; log.push("BLOCKED job: the head did not stop moving within 30 seconds, so the job was not started. How to fix it: wait until the head stands still, then start it again.".into()); }
            }
        }
        if let Some(c) = next {
            {
                if let Cmd::Send(l) = &c { if l.trim_start().to_ascii_uppercase().starts_with("$J=") { jog_at = Some(Instant::now()); } }
                match c {
                    Cmd::Send(l) => match g.0.send(&l) { Ok(()) => log.push(format!("> {l}")), Err(e) => log.push(format!("BLOCKED {l}: {e}")) },
                    Cmd::StartWith(j, a, b) => match g.0.start_job_with(&j, &a, &b) {
                        Ok(()) => {
                            burning = true;
                            log.push("Job started (with the device's start and end scripts).".into());
                            if let Some(h) = hold_next.take() { if let Err(e) = g.0.hold_at(h) { log.push(format!("BLOCKED pause after each pass: {e}")) } }
                        }
                        Err(e) => { hold_next = None; log.push(format!("BLOCKED job: {e}")) }
                    },
                    Cmd::Start(j) => match g.0.start_job(&j) { Ok(()) => { burning = false; log.push("Job started.".into()) } Err(e) => log.push(format!("BLOCKED job: {e}")) },
                    Cmd::Stream(f) => match g.0.start_stream(&f) { Ok(()) => { burning = true; log.push(format!("G-code file started ({} lines).", f.len())) } Err(e) => log.push(format!("BLOCKED file: {e}")) },
                    Cmd::Pause => g.0.pause(),
                    Cmd::Resume => g.0.resume(),
                    Cmd::CancelJog => g.0.cancel_jog(),
                    Cmd::ClearStop => g.0.clear_stop(),
                    Cmd::Continue(f) => match g.0.start_continue(f.as_ref()) { Ok(()) => { burning = true; log.push(if f.is_some() { "Job continued, moved to where the material is now." } else { "Job continued." }.into()) } Err(e) => log.push(format!("BLOCKED continue: {e}")) },
                    Cmd::Dot(x, y, p) => match g.0.dot(x, y, p) { Ok(()) => log.push(format!("Align dot on at X{x:.2} Y{y:.2} (it turns off by itself after {} seconds).", burnworks_core::grbl::DOT_SECONDS)), Err(e) => log.push(format!("BLOCKED dot: {e}")) },
                    Cmd::DotOff => g.0.dot_off(),
                    Cmd::HomeHere => match g.0.home_here() { Ok(()) => log.push("Home set here: the head's place is now X 0, Y 0. Nothing moved.".into()), Err(e) => log.push(format!("BLOCKED Set Home Here: {e}")) },
                    Cmd::ForgetStopped => g.0.forget_stopped_job(),
                    Cmd::Adjust(a) => if let Err(e) = g.0.adjust(a) { log.push(format!("BLOCKED speed or power change: {e}")) },
                    Cmd::SkipChunks(r) => match g.0.skip_chunks(&r) { Ok(n) => log.push(format!("Skip: {n} of the {} parts asked for will not be burned (one already started finishes).", r.len())), Err(e) => log.push(format!("BLOCKED skip: {e}")) },
                    Cmd::HoldAt(at) => if g.0.status().job.is_none() { hold_next = Some(at); } else if let Err(e) = g.0.hold_at(at) { log.push(format!("BLOCKED pause after each pass: {e}")) },
                }
            }
        }
        if !asked_settings && born.elapsed() > Duration::from_millis(1800) && !g.0.status().stopped { asked_settings = true; let _ = g.0.send("$I"); let _ = g.0.send("$$"); }
        if last_ask.elapsed() > Duration::from_millis(150) && !lost { last_ask = Instant::now(); g.0.ask_status(); }
        if !lost { g.0.poll(); }
        // The laser turned out to run other controller software BurnWorks also speaks: its own controller takes over.
        if let Some(next) = g.0.hand_over() { g.0 = next; log.push(format!("This laser runs {}: BurnWorks now talks to it in its own language.", g.0.status().firmware.name())); }
        for e in g.0.take_events() {
            log.push(match e {
                // Routine replies go to their own short list (Console > Show all), never into the log.
                Event::Routine(l) => { chatter.push(l); if chatter.len() > 200 { chatter.drain(..100); } continue; }
                Event::Line(l) => l,
                Event::Refused(l, r) => format!("BLOCKED {l}: {r}"),
                Event::Alarm(n) => format!("ALARM {n}: the laser stopped itself. Position may be lost; home it again."),
                Event::Error(n, l) => format!("ERROR {n} from the laser on: {l}"),
                Event::Finished => { if std::mem::take(&mut burning) { burns_done += 1; finished_ov = g.0.status().ov; } "Job finished.".into() }
                // Only a burn can be continued (not framing, jogging or the dot).
                Event::Stopped => {
                    let kept_now = std::mem::replace(&mut saves, g.0.saves()) != g.0.saves();
                    if kept_now && !std::mem::take(&mut burning) { g.0.forget_stopped_job(); }
                    burning = false;
                    "STOPPED. Laser reset sent.".into()
                }
                Event::Lost(m) => { lost = true; burning = false; format!("CONNECTION LOST: {m}") }
            });
        }
        let st = g.0.status();
        streaming = st.busy;
        let want = !lost && (st.busy || st.may_be_on);
        if want && awake.is_none() && !awake_failed {
            match keepawake::Builder::default().idle(true).reason("BurnWorks laser job running").app_name("BurnWorks").create() {
                Ok(k) => awake = Some(k),
                Err(e) => { awake_failed = true; log.push(format!("Windows could not be kept awake ({e}). How to fix it: set Windows Settings > System > Power > \"Make my device sleep after\" (plugged in) to Never.")); }
            }
        }
        if !want { awake = None; awake_failed = false; }
        // Worked out once per stopped job (it reads the whole job).
        match g.0.stopped_job() {
            None => resume = None,
            Some(st) if resume.is_none() => resume = Some(Arc::new(Resume { restart: burnworks_core::resume::restart_at(st), total: st.lines.len(), points: burnworks_core::resume::burned_points(st), rest: Arc::new(burnworks_core::resume::continue_lines(st).map(|v| v.join("\n")).unwrap_or_default()) })),
            Some(_) => {}
        }
        let n = log.len();
        total += n.saturating_sub(prev_len) as u64;
        if n > 500 { log.drain(..n - 500); }
        prev_len = log.len();
        let mut q = s.snap.lock().unwrap_or_else(|e| e.into_inner());
        let st = g.0.status();
        *q = Snap { connected: !lost, state: st.state.clone(), work: st.work, wco: st.wco, max_s: st.max_s, settings: st.settings.clone(), busy: st.busy, may_be_on: st.may_be_on, stopped: st.stopped, log: log.clone(), log_total: total, chatter: chatter[chatter.len().saturating_sub(100)..].to_vec(), job: st.job, quiet: st.quiet, awake: awake.is_some(), burns_done, resume: resume.clone(), dot_on: st.dot_on, position_ok: st.position_ok, home_set: st.home_set, ov: st.ov, finished_ov, firmware: st.firmware.name(), unsupported: match &st.firmware { burnworks_core::grbl::Firmware::NotSupported(n) => Some(n.clone()), _ => None }, job_line: g.0.job_line() };
    }
}

struct Serial(Box<dyn serialport::SerialPort>);
impl Port for Serial {
    fn write(&mut self, b: &[u8]) -> Result<(), String> { self.0.write_all(b).map_err(|e| e.to_string()) }
    fn read(&mut self) -> Result<Vec<u8>, String> {
        let n = self.0.bytes_to_read().map_err(|e| e.to_string())? as usize;
        let mut v = vec![0; n.min(4096)];
        if v.is_empty() { return Ok(v); }
        let k = self.0.read(&mut v).map_err(|e| e.to_string())?;
        v.truncate(k);
        Ok(v)
    }
    fn try_clone_port(&self) -> Option<Box<dyn Port + Send>> { self.0.try_clone().ok().map(|p| Box::new(Serial(p)) as Box<dyn Port + Send>) }
}

pub fn ports() -> Vec<String> { serialport::available_ports().map(|v| v.into_iter().map(|p| p.port_name).collect()).unwrap_or_default() }
