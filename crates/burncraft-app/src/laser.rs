//! The laser link on its own thread. STOP is a flag this thread checks before anything else,
//! so it does not wait for the screen, for a calculation, or for queued commands.

use burncraft_core::checker::CheckedJob;
use burncraft_core::grbl::{Event, Link, Port, State};
use burncraft_core::resume::Fit;
use burncraft_core::sim::SimLaser;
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
/// Dot: the Align dot at X, Y and power S (it turns itself off after DOT_SECONDS); DotOff turns it off now.
pub enum Cmd { Send(String), Start(CheckedJob), StartWith(CheckedJob, String, String), Stream(Vec<String>), Pause, Resume, CancelJog, ClearStop, Continue(Option<Fit>), Dot(f64, f64, f64), DotOff, ForgetStopped }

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
    /// True while BurnCraft is keeping Windows from going to sleep (a job running, or the laser may be on).
    pub awake: bool,
    /// How many burns (a job from the Start window, or Run G-code) have finished normally since connecting. Jogging,
    /// framing and console lines never count, so only a real finished burn moves the laser to the finish position.
    pub burns_done: u64,
    /// A burn STOP interrupted, while it can still be continued.
    pub resume: Option<Arc<Resume>>,
    /// The Align dot is on.
    pub dot_on: bool,
    /// The laser's position can be trusted (no alarm since the last STOP, or homed since).
    pub position_ok: bool,
    /// The controller software (GRBL 1.1h, grblHAL, FluidNC...), and its name when BurnCraft cannot control it.
    pub firmware: String,
    pub unsupported: Option<String>,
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

    pub fn start<P: Port + Send + 'static>(port: P, pretend: bool) -> Laser {
        let shared = Arc::new(Shared { stop: AtomicBool::new(false), stops_done: AtomicU64::new(0), snap: Mutex::new(Snap { connected: true, ..Default::default() }) });
        let (tx, rx) = channel();
        let s = shared.clone();
        let thread = std::thread::Builder::new().name("laser".into()).spawn(move || run(Link::new(port), rx, s)).expect("thread");
        Laser { shared, tx: Some(tx), thread: Some(thread), pretend }
    }

    /// EMERGENCY STOP. Never blocks.
    pub fn stop(&self) { self.shared.stop.store(true, Ordering::SeqCst); }
    /// A STOP that can be pressed from another thread (the STOP windows and F9 outside BurnCraft's window).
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

/// If the link thread ever panics, this still resets the laser on the way out.
struct Guard<P: Port>(Link<P>);
impl<P: Port> Drop for Guard<P> { fn drop(&mut self) { self.0.stop(); } }

fn run<P: Port>(link: Link<P>, rx: Receiver<Cmd>, s: Arc<Shared>) {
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
    let mut resume: Option<Arc<Resume>> = None;
    // STOP keeps the job it interrupted; saves tells a STOP that kept one from a later one that kept nothing
    // (an ALARM straight after STOP stops again, and must not lose the burn).
    let mut saves = 0u64;
    loop {
        if s.stop.swap(false, Ordering::SeqCst) { g.0.stop(); s.stops_done.fetch_add(1, Ordering::SeqCst); }
        match rx.recv_timeout(Duration::from_millis(3)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(c) => {
                if s.stop.swap(false, Ordering::SeqCst) { g.0.stop(); s.stops_done.fetch_add(1, Ordering::SeqCst); }
                match c {
                    Cmd::Send(l) => match g.0.send(&l) { Ok(()) => log.push(format!("> {l}")), Err(e) => log.push(format!("BLOCKED {l}: {e}")) },
                    Cmd::StartWith(j, a, b) => match g.0.start_job_with(&j, &a, &b) { Ok(()) => { burning = true; log.push("Job started (with the device's start and end scripts).".into()) } Err(e) => log.push(format!("BLOCKED job: {e}")) },
                    Cmd::Start(j) => match g.0.start_job(&j) { Ok(()) => { burning = false; log.push("Job started.".into()) } Err(e) => log.push(format!("BLOCKED job: {e}")) },
                    Cmd::Stream(f) => match g.0.start_stream(&f) { Ok(()) => { burning = true; log.push(format!("G-code file started ({} lines).", f.len())) } Err(e) => log.push(format!("BLOCKED file: {e}")) },
                    Cmd::Pause => g.0.pause(),
                    Cmd::Resume => g.0.resume(),
                    Cmd::CancelJog => g.0.cancel_jog(),
                    Cmd::ClearStop => g.0.clear_stop(),
                    Cmd::Continue(f) => match g.0.start_continue(f.as_ref()) { Ok(()) => { burning = true; log.push(if f.is_some() { "Job continued, moved to where the material is now." } else { "Job continued." }.into()) } Err(e) => log.push(format!("BLOCKED continue: {e}")) },
                    Cmd::Dot(x, y, p) => match g.0.dot(x, y, p) { Ok(()) => log.push(format!("Align dot on at X{x:.2} Y{y:.2} (it turns off by itself after {} seconds).", burncraft_core::grbl::DOT_SECONDS)), Err(e) => log.push(format!("BLOCKED dot: {e}")) },
                    Cmd::DotOff => g.0.dot_off(),
                    Cmd::ForgetStopped => g.0.forget_stopped_job(),
                }
            }
        }
        if !asked_settings && born.elapsed() > Duration::from_millis(1800) && !g.0.is_stopped() { asked_settings = true; let _ = g.0.send("$I"); let _ = g.0.send("$$"); }
        if last_ask.elapsed() > Duration::from_millis(150) && !lost { last_ask = Instant::now(); g.0.ask_status(); }
        if !lost { g.0.poll(); }
        for e in std::mem::take(&mut g.0.events) {
            log.push(match e {
                // Routine replies go to their own short list (Console > Show all), never into the log.
                Event::Routine(l) => { chatter.push(l); if chatter.len() > 200 { chatter.drain(..100); } continue; }
                Event::Line(l) => l,
                Event::Refused(l, r) => format!("BLOCKED {l}: {r}"),
                Event::Alarm(n) => format!("ALARM {n}: the laser stopped itself. Position may be lost; home it again."),
                Event::Error(n, l) => format!("ERROR {n} from the laser on: {l}"),
                Event::Finished => { if std::mem::take(&mut burning) { burns_done += 1; } "Job finished.".into() }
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
        let want = !lost && (g.0.busy() || g.0.laser_may_be_on());
        if want && awake.is_none() && !awake_failed {
            match keepawake::Builder::default().idle(true).reason("BurnCraft laser job running").app_name("BurnCraft").create() {
                Ok(k) => awake = Some(k),
                Err(e) => { awake_failed = true; log.push(format!("Windows could not be kept awake ({e}). How to fix it: set Windows Settings > System > Power > \"Make my device sleep after\" (plugged in) to Never.")); }
            }
        }
        if !want { awake = None; awake_failed = false; }
        // Worked out once per stopped job (it reads the whole job).
        match g.0.stopped_job() {
            None => resume = None,
            Some(st) if resume.is_none() => resume = Some(Arc::new(Resume { restart: burncraft_core::resume::restart_at(st), total: st.lines.len(), points: burncraft_core::resume::burned_points(st), rest: Arc::new(burncraft_core::resume::continue_lines(st).map(|v| v.join("\n")).unwrap_or_default()) })),
            Some(_) => {}
        }
        let n = log.len();
        total += n.saturating_sub(prev_len) as u64;
        if n > 500 { log.drain(..n - 500); }
        prev_len = log.len();
        let mut q = s.snap.lock().unwrap_or_else(|e| e.into_inner());
        *q = Snap { connected: !lost, state: Some(g.0.state.clone()), work: g.0.work_pos(), wco: g.0.wco, max_s: g.0.gate.max_s().map(|m| m.get()), settings: g.0.settings.clone(), busy: g.0.busy(), may_be_on: g.0.laser_may_be_on(), stopped: g.0.is_stopped(), log: log.clone(), log_total: total, chatter: chatter[chatter.len().saturating_sub(100)..].to_vec(), job: g.0.job_progress(), quiet: g.0.quiet_for().as_secs_f64(), awake: awake.is_some(), burns_done, resume: resume.clone(), dot_on: g.0.dot_on(), position_ok: g.0.position_ok(), firmware: g.0.firmware.name(), unsupported: match &g.0.firmware { burncraft_core::grbl::Firmware::NotSupported(n) => Some(n.clone()), _ => None } };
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
}

pub fn ports() -> Vec<String> { serialport::available_ports().map(|v| v.into_iter().map(|p| p.port_name).collect()).unwrap_or_default() }
