//! Marlin lasers: EXPERIMENTAL. Written from Marlin's public documentation and tested only against the pretend
//! Marlin board below (`MarlinSim`); nobody has tried it on a real Marlin laser yet.
//!
//! How it works:
//! - BurnWorks asks `M115` which firmware runs, and only works with Marlin that reports
//!   `Cap:EMERGENCY_PARSER:1`. Only then does `M112` (STOP) act at once, even with a full queue. Without it,
//!   nothing at all is sent (STOP still sends M112, which then waits behind the queue).
//! - Every line goes out numbered and with a checksum (`N<n> <cmd>*<xor>`), at most 2 at a time, and a line the
//!   board asks for again (`Resend: n`) is sent again.
//! - Burning uses Marlin's inline laser mode (`M3 I S0`): each `G1 ... S<n>` move carries its own power and `G0`
//!   moves are unpowered. A plain `M3` is never sent (Marlin would fire at its default power).
//! - Marlin does not report its 100% power value, bed size or (always) top speed, so the owner types them in as
//!   GRBL-style settings (`$30`, `$130`, `$131`, `$110`, `$111`). BurnWorks keeps them; they are not sent to
//!   the board. Nothing burns until they are set.
//!
//! Not known (so not relied on):
//! - The real unit of S on a given board (0-255 is stock; makers use 0-1000 or percent): the owner's `$30`.
//! - Whether inline mode behaves the same in every Marlin version and maker's copy (it changed in 2.1).
//! - Whether a G1 without S keeps the last power: so every G1 carries its S.
//! - Whether a laser build reports a `Cap:LASER` line: a missing one is taken as "probably yes"; `Cap:LASER:0`
//!   blocks burning.
//! - Where the head really is during a job (`M114` gives the planned position).
//! - After STOP (M112) the board halts until it is restarted, and its position is lost.
//!
//! Not available on Marlin lasers yet: the Align dot (Marlin turns a standing laser off by itself), continuing a
//! stopped job, start and end scripts, and a real-time pause (pause stops sending; the few moves the board already
//! has still run).

use crate::checker::CheckedJob;
use crate::controller::{Controller, Status};
use crate::gate::{words, Gate, Refusal};
use crate::grbl::{Event, Firmware, Port, State};
use crate::power::MaxS;
use crate::resume::{Fit, Stopped};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// Lines sent and not yet answered. Marlin's command queue holds about 4 and its serial buffer is small.
const IN_FLIGHT: usize = 2;
/// Position questions: while idle, and during a job (when the board does not report by itself).
const STATUS_IDLE: Duration = Duration::from_millis(250);
const STATUS_JOB: Duration = Duration::from_millis(1000);
/// How long to wait for the answer to M115 before asking again, and how many times.
const IDENTIFY_WAIT: Duration = Duration::from_secs(2);
const IDENTIFY_TRIES: u32 = 5;
/// The longest line (without number and checksum) sent; Marlin's limit is 96 with them.
const MAX_CMD: usize = 80;
/// Bytes kept while waiting for the end of a line.
const MAX_RX: usize = 4096;
/// The least time allowed during a job between answers (more for long moves and waits, see job_wait).
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// Moves Marlin's planner holds ahead: M400 at the end may wait for all of them.
const PLANNER: f64 = 16.0;

const SETTINGS_HELP: &str = "How to fix it: in Laser Tools > Machine Settings set $30 to your laser's 100% S value (often 255 or 1000) and $130/$131 to the bed size (mm), and $110 to its top speed (mm/min) if it is not filled in. Marlin does not report these, so BurnWorks cannot read them.";
const NO_EMERGENCY_PARSER: &str = "This laser runs Marlin without the emergency parser. Without it, Marlin only reads STOP (M112) after every command already sent to it, so BurnWorks's STOP would come too late. Nothing is sent to it.\nHow to fix it: the laser's firmware must be built with EMERGENCY_PARSER turned on (in Configuration_adv.h). Ask the laser's maker for such a firmware, install it, then Disconnect and Connect again.";
const AFTER_KILL: &str = "STOP halted the laser's controller (Marlin's M112), and it ignores everything until it restarts. Its position is lost.\nHow to fix it: turn the laser off and on again (or press its reset button), then Disconnect and Connect, and Home it.";
const CONSOLE_LASER: &str = "turning the laser on from the Console is blocked on Marlin lasers (it could stay on). How to fix it: burn with a job, or use a lower-power test job from Laser Tools";

/// True for a line only Marlin sends: the laser runs Marlin, and its link should take over.
pub fn is_marlin_hint(line: &str) -> bool {
    let l = line.trim();
    l.starts_with("FIRMWARE_NAME:Marlin") || l.starts_with("echo:Marlin") || l.starts_with("echo:Unknown command:") || l == "start"
}

/// Marlin's checksum: all bytes before the `*`, XORed together.
pub fn checksum(s: &str) -> u8 { s.bytes().fold(0, |a, b| a ^ b) }

/// A command as it goes on the wire: `N<n> <cmd>*<checksum>` and a newline.
pub fn frame(n: u64, cmd: &str) -> String {
    let body = format!("N{n} {cmd}");
    let cs = checksum(&body);
    format!("{body}*{cs}\n")
}

/// The `KEY:value` fields of an M115 answer. Values may contain spaces ("Marlin 2.1.2 (Feb  5 2023 12:00:00)"),
/// so a value runs until the next word in capitals followed by a colon.
pub fn m115_fields(line: &str) -> Vec<(String, String)> {
    let b = line.as_bytes();
    let mut keys: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_uppercase() || b[j] == b'_' || (j > i && b[j].is_ascii_digit())) { j += 1; }
            if j > i && j < b.len() && b[j] == b':' { keys.push((i, j)); i = j + 1; continue; }
        }
        i += 1;
    }
    keys.iter().enumerate().map(|(k, &(s, c))| {
        let end = keys.get(k + 1).map_or(b.len(), |n| n.0);
        (line[s..c].to_string(), line[c + 1..end].trim().to_string())
    }).collect()
}

/// The Marlin version from a FIRMWARE_NAME value ("Marlin 2.1.2.1 (Feb ...)" gives "2.1.2.1"). None: not Marlin.
pub fn marlin_version(name: &str) -> Option<String> {
    let n = name.trim();
    if !n.get(..6).is_some_and(|m| m.eq_ignore_ascii_case("marlin")) { return None; }
    Some(n[6..].split_whitespace().next().unwrap_or("").to_string())
}

/// The last check before a line goes on the wire, whatever made it: never a plain M3/M4 (it would fire at Marlin's
/// default power), never power above 100%, never power on a G0, nothing but G and M commands.
pub fn final_check(cmd: &str, max_s: Option<f64>) -> Result<(), String> {
    if cmd.len() > MAX_CMD || cmd.chars().any(|c| c.is_control() || !c.is_ascii()) { return Err(format!("'{cmd}' is too long or has odd characters")); }
    let up = cmd.to_ascii_uppercase();
    let t: Vec<&str> = up.split_whitespace().collect();
    let Some(&first) = t.first() else { return Ok(()) };
    if !(first.starts_with('G') || first.starts_with('M')) { return Err(format!("'{cmd}' is not a G or M command")); }
    let s_values = || t[1..].iter().filter_map(|x| x.strip_prefix('S')).map(|v| v.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)).collect::<Vec<_>>();
    let code = first.trim_start_matches(['G', 'M']).parse::<f64>().unwrap_or(-1.0);
    if first.starts_with('M') && (code == 3.0 || code == 4.0) {
        if !t.contains(&"I") { return Err(format!("'{cmd}' is a plain M3/M4, which turns the laser on at Marlin's default power")); }
        if s_values() != vec![Some(0.0)] { return Err(format!("'{cmd}' must start inline mode at S0")); }
    }
    if first.starts_with('G') && [0.0, 1.0, 2.0, 3.0].contains(&code) {
        for s in s_values() {
            let Some(s) = s else { return Err(format!("'{cmd}' has an unreadable power")) };
            if s > 0.0 {
                if code == 0.0 { return Err(format!("'{cmd}' is a fast move with power")); }
                let Some(m) = max_s else { return Err(format!("'{cmd}' has power but the 100% value ($30) is not set")) };
                if s > m + 1e-9 { return Err(format!("'{cmd}' is above 100% power (S{m})")); }
            }
        }
    }
    Ok(())
}

/// A number written short: at most 3 decimals, no trailing zeros.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}
/// A power written short and rounded down, so rounding can never go above 100%.
fn num_down(v: f64) -> String { num((v * 1000.0).floor() / 1000.0) }
fn is(v: f64, x: f64) -> bool { (v - x).abs() < 1e-9 }

/// Turns GRBL-style lines into Marlin ones, keeping track of the modes in force.
#[derive(Clone, Debug)]
struct Translator {
    abs: bool,
    motion: u8,
    /// The power set by S, and whether the GRBL laser is on (M3/M4) or off (M5).
    s: f64,
    beam: bool,
    feed: Option<f64>,
    pos: [f64; 3],
    max_s: f64,
    /// Bed size; moves past it are refused (jobs only).
    bed: Option<(f64, f64)>,
    /// In a job (inline mode): every G1 carries its F and S. In the Console: nothing is added.
    job: bool,
    /// Speed of G0 moves (mm/min), and the longest move or wait so far (seconds), for the answer timeout.
    rapid: f64,
    longest: f64,
}

impl Translator {
    fn console() -> Self { Translator { abs: true, motion: 0, s: 0.0, beam: false, feed: None, pos: [0.0; 3], max_s: 0.0, bed: None, job: false, rapid: 1000.0, longest: 0.0 } }

    fn line(&mut self, raw: &str) -> Result<Vec<String>, Refusal> {
        let w = words(raw)?;
        let mut out = Vec::new();
        let (mut motion, mut dwell, mut m5) = (None, false, false);
        let mut ax: [Option<f64>; 3] = [None; 3];
        let (mut arc, mut p, mut f) = (String::new(), None, None);
        let mut radius = 0.0f64;
        for &(c, v) in &w {
            match c {
                'G' => {
                    if [0.0, 1.0, 2.0, 3.0].iter().any(|&x| is(v, x)) { motion = Some(v as u8); }
                    else if is(v, 4.0) { dwell = true; }
                    else if is(v, 21.0) { out.push("G21".to_string()); }
                    else if is(v, 90.0) { self.abs = true; out.push("G90".into()); }
                    else if is(v, 91.0) { self.abs = false; out.push("G91".into()); }
                    else if [17.0, 40.0, 49.0, 54.0, 80.0, 94.0, 91.1].iter().any(|&x| is(v, x)) {}
                    else if is(v, 28.0) { return Err(Refusal::Unsupported("G28 on a Marlin laser (there it means homing). How to fix it: use Home ($H) instead".into())); }
                    else { return Err(Refusal::Unsupported(format!("G{} on a Marlin laser (it means something else there, or BurnWorks cannot check it). How to fix it: leave it out", num(v)))); }
                }
                'M' => {
                    if is(v, 3.0) || is(v, 4.0) { self.beam = true; }
                    else if is(v, 5.0) || is(v, 2.0) || is(v, 30.0) { self.beam = false; m5 = true; }
                    else if is(v, 7.0) || is(v, 8.0) || is(v, 9.0) { out.push(format!("M{}", v as u8)); }
                    else { return Err(Refusal::Unsupported(format!("M{} on a Marlin laser. How to fix it: leave it out", num(v)))); }
                }
                'S' => {
                    if v < 0.0 { return Err(Refusal::NegativePower); }
                    if self.job && v > self.max_s + 1e-9 { return Err(Refusal::OverPower { s: v, max: self.max_s }); }
                    self.s = v;
                }
                'X' => ax[0] = Some(v),
                'Y' => ax[1] = Some(v),
                'Z' => ax[2] = Some(v),
                'F' => { if !(v > 0.0) { return Err(Refusal::BadNumber(format!("F{v}"))); } f = Some(v); }
                'P' => p = Some(v),
                'I' | 'J' | 'R' => { arc.push_str(&format!(" {c}{}", num(v))); radius = radius.hypot(v); }
                'N' => {}
                _ => return Err(Refusal::Unsupported(format!("{c} words on a Marlin laser. How to fix it: leave them out"))),
            }
        }
        if let Some(f) = f { self.feed = Some(f); }
        if let Some(m) = motion { self.motion = m; }
        if m5 && !self.job { out.push("M5".into()); }
        if dwell {
            // GRBL's G4 P is seconds; Marlin's is milliseconds.
            let secs = p.unwrap_or(0.0);
            if !(0.0..=3600.0).contains(&secs) { return Err(Refusal::BadNumber(format!("G4 P{secs}"))); }
            self.longest = self.longest.max(secs);
            out.push(format!("G4 P{}", (secs * 1000.0).round() as u64));
            return Ok(out);
        }
        if !arc.is_empty() && !(self.motion == 2 || self.motion == 3) { return Err(Refusal::Unsupported("I, J or R without an arc".into())); }
        if ax.iter().any(Option::is_some) {
            let mut to = self.pos;
            for i in 0..3 { if let Some(v) = ax[i] { to[i] = if self.abs { v } else { self.pos[i] + v }; } }
            if let Some((bw, bh)) = self.bed {
                if to[0] < -0.001 || to[1] < -0.001 || to[0] > bw + 0.001 || to[1] > bh + 0.001 {
                    return Err(Refusal::Unsupported(format!("a move to X{:.1} Y{:.1} is off the bed ({bw} x {bh} mm, $130 x $131). How to fix it: move the design onto the bed, or set the right bed size", to[0], to[1])));
                }
            }
            // An arc is counted as a whole circle (the most it can be).
            let chord = (0..3).map(|i| (to[i] - self.pos[i]).powi(2)).sum::<f64>().sqrt();
            let dist = if arc.is_empty() { chord } else { chord.max(std::f64::consts::TAU * radius) };
            // Without a G0 speed built in, Marlin runs G0 at the last F: count the slower of the two.
            let speed = if self.motion == 0 { self.feed.map_or(self.rapid, |f| f.min(self.rapid)) } else { self.feed.unwrap_or(self.rapid) };
            self.longest = self.longest.max(dist / speed.max(1.0) * 60.0);
            self.pos = to;
            let mut l = format!("G{}", self.motion);
            for (i, c) in ['X', 'Y', 'Z'].iter().enumerate() { if let Some(v) = ax[i] { l += &format!(" {c}{}", num(v)); } }
            l += &arc;
            if self.motion != 0 && self.job {
                let Some(fd) = self.feed else { return Err(Refusal::Unsupported("a burn move without a speed (F). How to fix it: give the first G1 an F".into())) };
                let s = if self.beam { self.s } else { 0.0 };
                l += &format!(" F{} S{}", num(fd), num_down(s));
            } else if let Some(fd) = f {
                l += &format!(" F{}", num(fd));
            }
            out.push(l);
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Setup, Job, Status, Console, Home }

#[derive(Clone, Debug)]
struct Sent { n: u64, cmd: String, kind: Kind }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ident { Asking, Usable, Refused }

pub struct MarlinLink<P: Port> {
    pub port: P,
    pub firmware: Firmware,
    pub gate: Gate,
    /// GRBL-numbered settings: typed in by the owner ($30, $130, $131...) or read from M503 ($110, $111).
    pub settings: BTreeMap<u32, f64>,
    /// Settings the owner typed in (M503 never overwrites them).
    owner_set: Vec<u32>,
    /// The `Cap:` lines of M115 (missing = not known).
    pub caps: BTreeMap<String, bool>,
    ident: Ident,
    fw_name: Option<String>,
    tries: u32,
    asked_at: Instant,
    queue: VecDeque<(String, Kind)>,
    /// Lines the board asked for again, with their numbers; sent before anything new.
    resend: VecDeque<Sent>,
    in_flight: VecDeque<Sent>,
    pending_resend: Option<u64>,
    next_n: u64,
    status_wanted: bool,
    status_at: Option<Instant>,
    /// The board reports its position by itself (M154), so it is not asked during jobs.
    autopos: bool,
    rx: String,
    heard: Instant,
    pub events: Vec<Event>,
    job: bool,
    job_total: usize,
    job_done: usize,
    paused: bool,
    stopped: bool,
    /// M112 went out, or the board halted itself: it ignores everything until restarted.
    killed: bool,
    /// "Printer stopped due to errors": M999 restarts it.
    stopped_by_error: bool,
    pos: [f64; 3],
    pos_ok: bool,
    /// Inline laser mode was started and not yet ended.
    inline_on: bool,
    console: Translator,
    /// When the board last answered a line (or said it is busy), and how long a job may wait for that.
    answered: Instant,
    job_wait: Duration,
}

impl<P: Port> MarlinLink<P> {
    pub fn new(port: P) -> Self {
        let now = Instant::now();
        let mut l = MarlinLink { port, firmware: Firmware::Unknown, gate: Gate::new(), settings: BTreeMap::new(), owner_set: vec![], caps: BTreeMap::new(), ident: Ident::Asking, fw_name: None, tries: 0, asked_at: now, queue: VecDeque::new(), resend: VecDeque::new(), in_flight: VecDeque::new(), pending_resend: None, next_n: 0, status_wanted: false, status_at: None, autopos: false, rx: String::new(), heard: now, events: vec![], job: false, job_total: 0, job_done: 0, paused: false, stopped: false, killed: false, stopped_by_error: false, pos: [0.0; 3], pos_ok: true, inline_on: false, console: Translator::console(), answered: now, job_wait: ANSWER_WAIT };
        l.sync();
        l
    }

    /// Starts the line numbers again (M110 N0) and, while not identified yet, asks which firmware runs (M115).
    fn sync(&mut self) {
        if self.ident == Ident::Refused { return; }
        self.queue.clear();
        self.resend.clear();
        self.in_flight.clear();
        self.pending_resend = None;
        self.status_wanted = false;
        self.queue.push_back(("M110 N0".into(), Kind::Setup));
        if self.ident == Ident::Asking { self.queue.push_back(("M115".into(), Kind::Setup)); self.fw_name = None; self.caps.clear(); }
        self.asked_at = Instant::now();
        // Ends any half line left on the wire (a native USB board keeps whatever came before).
        if !self.stopped { let _ = self.port.write(b"\n"); }
        self.pump();
    }

    /// EMERGENCY STOP: M112 at once, outside the numbered stream (Marlin's emergency parser reads it as it
    /// arrives). The board turns the laser and motors off and halts until it is restarted.
    pub fn stop(&mut self) {
        let a = self.port.write(b"M112\n");
        let b = self.port.write(b"M112\n"); // repeated in case a byte is lost
        self.abandon();
        self.in_flight.clear();
        self.pending_resend = None;
        self.status_wanted = false;
        self.stopped = true;
        self.killed = true;
        self.inline_on = false;
        self.pos_ok = false;
        self.gate.after_reset();
        self.events.push(match a.and(b) { Ok(()) => Event::Stopped, Err(e) => Event::Lost(format!("STOP could not be sent: {e}. Use the laser's power switch.")) });
    }

    /// After M112 the board must be restarted by hand; after "stopped due to errors", M999 restarts it.
    pub fn clear_stop(&mut self) {
        if self.killed { self.events.push(Event::Line(AFTER_KILL.into())); return; }
        if self.stopped_by_error {
            // The lines sent before it stopped must be answered first, or their refusals would look like new errors.
            if !self.in_flight.is_empty() { self.events.push(Event::Line("The laser is still answering the lines sent before it stopped. How to fix it: wait a second, then press Clear the stop again.".into())); return; }
            self.stopped_by_error = false;
            self.stopped = false;
            self.queue.clear();
            self.resend.clear();
            // New line numbers first (a stopped Marlin still reads M110), then the restart. S1: no resend request.
            self.queue.push_back(("M110 N0".into(), Kind::Setup));
            self.queue.push_back(("M999 S1".into(), Kind::Setup));
            // The laser off and out of inline mode before anything else.
            self.queue.push_back(("M5 I".into(), Kind::Setup));
            self.queue.push_back(("M5".into(), Kind::Setup));
            self.console = Translator::console();
            self.queue.push_back(("G90".into(), Kind::Setup));
            self.events.push(Event::Line("Restarting the laser's controller (M999). Home it before burning.".into()));
            self.pump();
            return;
        }
        self.stopped = false;
        self.pump();
    }

    /// Drops everything not yet sent and ends the job (lines already sent are still answered).
    fn abandon(&mut self) {
        self.queue.clear();
        self.resend.clear();
        self.job = false;
        self.paused = false;
    }

    fn usable(&self) -> Result<(), Refusal> {
        match self.ident {
            Ident::Usable => Ok(()),
            Ident::Asking => Err(Refusal::Unsupported("the laser has not said which controller it runs yet; wait a moment and try again".into())),
            Ident::Refused => Err(Refusal::Unsupported(format!("this laser runs {}, which BurnWorks cannot control. How to fix it: see the message in the Console, then Disconnect", self.firmware.name()))),
        }
    }

    fn busy(&self) -> bool { self.job || !self.queue.is_empty() || !self.resend.is_empty() || self.in_flight.iter().any(|s| s.kind != Kind::Status) }

    fn state(&self) -> State {
        if self.killed || self.stopped_by_error { return State::Alarm; }
        if self.ident != Ident::Usable { return State::Unknown; }
        if self.paused { return State::Hold; }
        let home = self.queue.iter().any(|q| q.1 == Kind::Home) || self.in_flight.iter().chain(self.resend.iter()).any(|s| s.kind == Kind::Home);
        if home { State::Home } else if self.busy() { State::Run } else { State::Idle }
    }

    /// Before burning: a Marlin that may have a laser, nothing running, and the owner's settings.
    fn ready_to_burn(&self) -> Result<(), Refusal> {
        self.usable()?;
        if self.stopped { return Err(Refusal::Unsupported("the laser is stopped. How to fix it: see the STOP message".into())); }
        if self.busy() { return Err(Refusal::Unsupported("the laser is busy; wait for it to finish".into())); }
        if self.caps.get("LASER") == Some(&false) {
            return Err(Refusal::Unsupported("this Marlin reports that it was built without the laser feature (Cap:LASER:0), so it cannot burn safely. How to fix it: install a Marlin built with LASER_FEATURE".into()));
        }
        let missing: Vec<String> = [30, 130, 131, 110].iter().filter(|k| !self.settings.contains_key(k)).map(|k| format!("${k}")).collect();
        if !missing.is_empty() { return Err(Refusal::Unsupported(format!("{} not set for this Marlin laser. {SETTINGS_HELP}", missing.join(", ")))); }
        if self.gate.max_s().is_none() { return Err(Refusal::MaxPowerUnknown); }
        Ok(())
    }

    /// One GRBL-style line from the Console, Machine Settings, jogging or homing.
    pub fn send(&mut self, line: &str) -> Result<(), Refusal> {
        self.usable()?;
        if self.stopped { return Err(Refusal::Unsupported("stopped: press Clear first".into())); }
        if self.job { return Err(Refusal::Unsupported("a job is running: wait for it to finish (or press STOP), then send it".into())); }
        let t = line.trim();
        let up = t.to_ascii_uppercase();
        if up.is_empty() { return Ok(()); }
        if up == "$$" { self.report_settings(); return Ok(()); }
        if up == "$I" {
            let v = match &self.firmware { Firmware::Marlin(v) => v.clone(), _ => String::new() };
            self.events.push(Event::Line(format!("[VER:Marlin {v}]")));
            let caps: Vec<String> = self.caps.iter().map(|(k, v)| format!("{k}:{}", u8::from(*v))).collect();
            self.events.push(Event::Line(format!("[CAPS:{}]", caps.join(","))));
            self.events.push(Event::Routine("ok".into()));
            return Ok(());
        }
        if up == "$X" { self.events.push(Event::Routine("ok".into())); return Ok(()); }
        if up == "$H" {
            self.laser_off_first();
            self.queue.push_back(("G28 X Y".into(), Kind::Home));
            self.queue.push_back(("M400".into(), Kind::Home));
            self.pump();
            return Ok(());
        }
        if let Some(j) = up.strip_prefix("$J=") { self.gate.clone().check(t)?; return self.jog(j); }
        if let Some((k, v)) = up.strip_prefix('$').and_then(|r| r.split_once('=')) { return self.set_local(k.trim(), v.trim(), t); }
        if up.starts_with('$') { return Err(Refusal::Unsupported(format!("{t} on a Marlin laser. How to fix it: Marlin lasers take $$, $I, $H, $X, $J= and the settings $30, $110, $111, $130, $131"))); }
        // A few questions Marlin answers, which change nothing.
        if ["M114", "M115", "M119", "M503"].contains(&up.as_str()) { self.queue.push_back((up, Kind::Console)); self.pump(); return Ok(()); }
        let mut g = self.gate.clone();
        g.check(t)?;
        let w = words(t)?;
        if w.iter().any(|&(c, v)| (c == 'M' && (is(v, 3.0) || is(v, 4.0))) || (c == 'S' && v > 0.0)) { return Err(Refusal::Unsupported(CONSOLE_LASER.into())); }
        let mut tr = self.console.clone();
        let out = tr.line(t)?;
        for c in &out { final_check(c, None).map_err(Refusal::Unsupported)?; }
        let moves = out.iter().any(|c| c.starts_with("G0") || c.starts_with("G1") || c.starts_with("G2") || c.starts_with("G3"));
        self.gate = g;
        self.console = tr;
        self.laser_off_first();
        self.queue.extend(out.into_iter().map(|c| (c, Kind::Console)));
        // Marlin answers a move when it is planned, not when it is done: M400 answers when the head stands still.
        if moves { self.queue.push_back(("M400".into(), Kind::Console)); }
        self.pump();
        Ok(())
    }

    /// `$J=G91 X.. Y.. F..` becomes a G0 move with the laser off, in its own distance mode.
    fn jog(&mut self, j: &str) -> Result<(), Refusal> {
        let w = words(j)?;
        if w.iter().any(|&(c, v)| (c == 'G' && is(v, 20.0)) || c == 'A') { return Err(Refusal::Unsupported("inch or A-axis jogs on a Marlin laser".into())); }
        let rel = w.iter().any(|&(c, v)| c == 'G' && is(v, 91.0));
        let mut mv = String::from("G0");
        for &(c, v) in &w { if matches!(c, 'X' | 'Y' | 'Z') { mv += &format!(" {c}{}", num(v)); } }
        if mv == "G0" { return Ok(()); }
        if let Some(&(_, f)) = w.iter().find(|x| x.0 == 'F') { mv += &format!(" F{}", num(f)); }
        let back = if self.console.abs { "G90" } else { "G91" };
        self.laser_off_first();
        for c in [if rel { "G91" } else { "G90" }, mv.as_str(), back, "M400"] { self.queue.push_back((c.to_string(), Kind::Console)); }
        self.pump();
        Ok(())
    }

    /// Settings Marlin cannot report are kept here (never sent to the board).
    fn set_local(&mut self, k: &str, v: &str, full: &str) -> Result<(), Refusal> {
        let Ok(num) = k.parse::<u32>() else { return Err(Refusal::Unsupported(full.into())) };
        let val: f64 = v.parse().map_err(|_| Refusal::BadNumber(full.into()))?;
        match num {
            30 => {
                if MaxS::new(val).is_none() { return Err(Refusal::BadNumber(full.into())); }
                // Set once per connection, so a stray line in a macro cannot raise it later.
                if self.settings.contains_key(&30) && self.settings.get(&30) != Some(&val) {
                    return Err(Refusal::ProtectedSetting("$30 (already set for this connection). How to fix it: Disconnect and Connect, then set $30 again".into()));
                }
                self.gate.learn(&format!("$30={val}"));
            }
            32 => {
                if is(val, 1.0) { self.events.push(Event::Routine("ok".into())); return Ok(()); }
                return Err(Refusal::ProtectedSetting("$32".into()));
            }
            110 | 111 | 130 | 131 => if !(val.is_finite() && val > 0.0 && val <= 1_000_000.0) { return Err(Refusal::BadNumber(full.into())); },
            _ => return Err(Refusal::Unsupported(format!("{full}: Marlin keeps its other settings itself. How to fix it: change them with Marlin commands (such as M92, M203, then M500 to save) or the laser maker's tool; BurnWorks only keeps $30, $110, $111, $130 and $131 for a Marlin laser"))),
        }
        self.settings.insert(num, val);
        if !self.owner_set.contains(&num) { self.owner_set.push(num); }
        self.events.push(Event::Line(format!("${num}={val:.3}")));
        self.events.push(Event::Routine("ok".into()));
        Ok(())
    }

    fn report_settings(&mut self) {
        for (k, v) in &self.settings { self.events.push(Event::Line(format!("${k}={v:.3}"))); }
        if [30, 130, 131, 110].iter().any(|k| !self.settings.contains_key(k)) { self.events.push(Event::Line(format!("Marlin lasers do not report their 100% value or bed size. {SETTINGS_HELP}"))); }
        self.events.push(Event::Routine("ok".into()));
    }

    /// A checked job. Start and end scripts are not available on Marlin lasers yet.
    pub fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.ready_to_burn()?;
        let has = |s: &str| s.lines().map(str::trim).any(|l| !l.is_empty() && !l.starts_with(';'));
        if has(start) || has(end) { return Err(Refusal::Unsupported("start and end scripts are not available on Marlin lasers yet. How to fix it: empty the device's start and end scripts".into())); }
        if self.gate.max_s() != Some(job.max_s()) { return Err(Refusal::Unsupported("the job was made for a different 100% value ($30). How to fix it: make the job again".into())); }
        let lines: Vec<String> = job.gcode().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        self.run_lines(&lines, false)
    }

    /// A G-code file made elsewhere: gated and translated whole before anything is sent.
    pub fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.ready_to_burn()?;
        let lines: Vec<String> = file.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        if lines.is_empty() { return Err(Refusal::Unsupported("the file has no commands".into())); }
        self.run_lines(&lines, true)
    }

    fn run_lines(&mut self, lines: &[String], file: bool) -> Result<(), Refusal> {
        let max = self.gate.max_s().ok_or(Refusal::MaxPowerUnknown)?.get();
        let bed = (self.settings[&130], self.settings[&131]);
        let mut g = self.gate.clone();
        let rapid = [110, 111].iter().filter_map(|k| self.settings.get(k).copied()).fold(f64::INFINITY, f64::min);
        let mut tr = Translator { abs: true, motion: 0, s: 0.0, beam: false, feed: None, pos: self.pos, max_s: max, bed: Some(bed), job: true, rapid, longest: 0.0 };
        // Inline mode: power travels with each G1, starting at zero. Never a plain M3.
        let mut out: Vec<String> = ["M5", "M3 I S0", "G21", "G90"].map(String::from).to_vec();
        for l in lines {
            if file && l.starts_with('$') { return Err(Refusal::Unsupported(format!("{l} in a file (settings and $ commands are not sent from files)"))); }
            g.check(l)?;
            out.extend(tr.line(l)?);
        }
        out.extend(["M5 I", "M5", "G90", "M400"].map(String::from));
        for c in &out { final_check(c, Some(max)).map_err(Refusal::Unsupported)?; }
        g.after_reset();
        self.gate = g;
        self.console = Translator::console();
        // The board may hold a whole planner of the longest move before it answers (M400 at the end waits for all).
        self.job_wait = ANSWER_WAIT + Duration::from_secs_f64((PLANNER * tr.longest).min(86_400.0));
        self.answered = Instant::now();
        self.job_total = out.len();
        self.job_done = 0;
        self.queue.extend(out.into_iter().map(|c| (c, Kind::Job)));
        self.job = true;
        self.paused = false;
        self.inline_on = true;
        self.pump();
        Ok(())
    }

    pub fn start_continue(&mut self, _fit: Option<&Fit>) -> Result<(), Refusal> {
        Err(Refusal::Unsupported("continuing a stopped job is not available on Marlin lasers yet. How to fix it: restart the laser, Home it, and run the job again".into()))
    }

    pub fn dot(&mut self, _x: f64, _y: f64, _s: f64) -> Result<(), Refusal> {
        Err(Refusal::Unsupported("the Align dot is not available on Marlin lasers (Marlin turns a laser that stands still off by itself). How to fix it: use Frame to see where the job goes".into()))
    }

    /// Not a real-time hold: BurnWorks stops sending, and the few moves the board already has still run.
    pub fn pause(&mut self) {
        if !self.job || self.paused { return; }
        self.paused = true;
        self.events.push(Event::Line("Paused: the laser finishes the few moves it already has, then waits with the laser off. (Marlin has no instant pause: use STOP in an emergency.)".into()));
    }
    pub fn resume(&mut self) { if self.paused && !self.stopped { self.paused = false; self.answered = Instant::now(); self.pump(); } }
    /// Jog moves not yet sent are dropped (Marlin cannot cancel the one already moving).
    /// The distance mode is set again afterwards, as a dropped jog may have been the line that set it back.
    pub fn cancel_jog(&mut self) {
        if self.job { return; }
        let before = self.queue.len();
        self.queue.retain(|q| q.1 != Kind::Console);
        if self.queue.len() != before {
            let mode = if self.console.abs { "G90" } else { "G91" };
            self.queue.push_back((mode.into(), Kind::Console));
            self.pump();
        }
    }

    /// Asks for the position (M114): at most every 250 ms while idle, every second during a job (none if the
    /// board reports by itself).
    pub fn ask_status(&mut self) {
        if self.ident != Ident::Usable || self.stopped { return; }
        if self.job && self.autopos { return; }
        let gap = if self.job { STATUS_JOB } else { STATUS_IDLE };
        if self.status_at.is_some_and(|t| t.elapsed() < gap) { return; }
        if self.status_wanted || self.in_flight.iter().chain(self.resend.iter()).any(|s| s.kind == Kind::Status) { return; }
        if !self.job && !self.queue.is_empty() { return; }
        self.status_wanted = true;
        self.status_at = Some(Instant::now());
        self.pump();
    }

    fn number(&mut self, cmd: String, kind: Kind) -> Sent { let n = self.next_n; self.next_n += 1; Sent { n, cmd, kind } }

    /// Sends while fewer than IN_FLIGHT lines wait for their "ok".
    fn pump(&mut self) {
        if self.stopped || self.ident == Ident::Refused { return; }
        while self.in_flight.len() < IN_FLIGHT {
            let s = if let Some(s) = self.resend.pop_front() { s }
            else if self.status_wanted && self.ident == Ident::Usable { self.status_wanted = false; self.number("M114".into(), Kind::Status) }
            else {
                let Some(front) = self.queue.front() else { break };
                if self.ident != Ident::Usable && front.1 != Kind::Setup { break; }
                if self.paused && front.1 == Kind::Job { break; }
                let Some((c, k)) = self.queue.pop_front() else { break };
                if c == "M110 N0" { self.next_n = 0; }
                self.number(c, k)
            };
            if let Err(e) = final_check(&s.cmd, self.gate.max_s().map(|m| m.get())) {
                // Never happens with lines made here; if it does, STOP (the laser may be in inline mode).
                self.stop();
                self.events.push(Event::Lost(format!("BurnWorks held back an unsafe line ({e}) and pressed STOP.\nHow to fix it: turn the laser off and on again, Disconnect and Connect, and please send a Support File (Help > Troubleshooting) with Help > Report a Problem.")));
                return;
            }
            if let Err(e) = self.port.write(frame(s.n, &s.cmd).as_bytes()) {
                self.abandon();
                self.events.push(Event::Lost(format!("{e}. How to fix it: if it might be burning, use the laser's power switch; then check the cable, Disconnect and Connect.")));
                return;
            }
            // The wait for an answer starts when something is waiting for one.
            if self.in_flight.is_empty() { self.answered = Instant::now(); }
            self.in_flight.push_back(s);
        }
    }

    /// If the board may still be in inline laser mode (a job ended early), the laser goes off and out of inline
    /// mode before any console line: in inline mode a G1 without S keeps the last power.
    fn laser_off_first(&mut self) {
        if self.inline_on && !self.queue.iter().any(|q| q.0 == "M5") {
            // Setup, not Console: cancelling a jog never drops them.
            self.queue.push_back(("M5 I".into(), Kind::Setup));
            self.queue.push_back(("M5".into(), Kind::Setup));
        }
    }

    /// Call often. Reads replies and sends more.
    pub fn poll(&mut self) {
        match self.port.read() {
            Ok(b) => { if !b.is_empty() { self.heard = Instant::now(); } self.rx.push_str(&String::from_utf8_lossy(&b)); }
            Err(e) => { self.abandon(); self.events.push(Event::Lost(e)); return; }
        }
        while let Some(i) = self.rx.find('\n') {
            let line: String = self.rx.drain(..=i).collect();
            self.reply(line.trim());
        }
        if self.rx.len() > MAX_RX {
            self.rx.clear();
            self.events.push(Event::Line("The laser sent a very long line with no end; it was dropped.".into()));
        }
        // During a job the board answers each line within the longest move; silence far beyond that means it froze.
        if self.job && !self.stopped && !self.in_flight.is_empty() && self.answered.elapsed() > self.job_wait {
            self.stop();
            self.events.push(Event::Lost(format!("The laser did not answer for {} seconds during the job, so BurnWorks pressed STOP.\nHow to fix it: check nothing is burning, check the USB cable, turn the laser off and on again, then Disconnect and Connect.", self.job_wait.as_secs())));
        }
        if self.ident == Ident::Asking && !self.stopped && self.asked_at.elapsed() > IDENTIFY_WAIT {
            self.tries += 1;
            if self.tries >= IDENTIFY_TRIES { self.refuse("a controller that does not answer like Marlin", "The laser did not answer Marlin's M115 question, so nothing more is sent to it.\nHow to fix it: check the cable and the laser's power, then Disconnect and Connect again."); }
            else { self.sync(); }
        }
        self.pump();
        let job_left = self.queue.iter().any(|q| q.1 == Kind::Job) || self.resend.iter().chain(self.in_flight.iter()).any(|s| s.kind == Kind::Job);
        if self.job && !job_left {
            self.job = false;
            self.paused = false;
            self.inline_on = false;
            self.events.push(Event::Finished);
        }
    }

    fn refuse(&mut self, name: &str, msg: &str) {
        self.ident = Ident::Refused;
        self.firmware = Firmware::NotSupported(name.into());
        self.abandon();
        self.in_flight.clear();
        self.events.push(Event::Line(format!("NOT SUPPORTED: {msg}")));
    }

    fn reply(&mut self, l: &str) {
        if l.is_empty() { return; }
        if l == "ok" || l.starts_with("ok ") { self.ack(); self.events.push(Event::Routine("ok".into())); return; }
        if let Some(m) = l.strip_prefix("Resend:").or_else(|| l.strip_prefix("rs ")).and_then(|r| r.trim().trim_start_matches('N').parse::<u64>().ok()) {
            self.resend_asked(m);
            self.events.push(Event::Routine(l.into()));
            return;
        }
        if l.starts_with("FIRMWARE_NAME:") {
            self.fw_name = m115_fields(l).into_iter().find(|(k, _)| k == "FIRMWARE_NAME").map(|(_, v)| v);
            self.events.push(Event::Line(l.into()));
            return;
        }
        if let Some(c) = l.strip_prefix("Cap:") {
            if let Some((k, v)) = c.rsplit_once(':') { self.caps.insert(k.trim().to_string(), v.trim() == "1"); }
            self.events.push(Event::Routine(l.into()));
            return;
        }
        if l == "start" { self.restarted(); self.events.push(Event::Line(l.into())); return; }
        if l.get(..6).is_some_and(|e| e.eq_ignore_ascii_case("error:")) { self.error(l); return; }
        if l.starts_with("echo:busy") || l.starts_with("busy:") { self.answered = Instant::now(); self.events.push(Event::Routine(l.into())); return; }
        if let Some(u) = l.strip_prefix("echo:Unknown command:") { self.unknown(u.trim(), l); return; }
        if l.contains("M203") { self.top_speeds(l); }
        if let Some(p) = position(l) { self.pos = p; self.events.push(Event::Routine(l.into())); return; }
        self.events.push(Event::Line(l.to_string()));
    }

    fn ack(&mut self) {
        self.answered = Instant::now();
        let Some(s) = self.in_flight.pop_front() else { self.pending_resend = None; return };
        if let Some(m) = self.pending_resend.take() {
            // The board rejected this line: it goes again, with the same number.
            if s.n >= m { self.resend.push_back(s); return; }
        }
        // Laser off and out of inline mode, unless inline mode is about to start again (a job's first lines).
        let inline_next = self.queue.iter().map(|q| &q.0).chain(self.in_flight.iter().chain(self.resend.iter()).map(|s| &s.cmd)).any(|c| c.starts_with("M3 I"));
        if s.cmd == "M5" && !inline_next { self.inline_on = false; }
        match s.kind {
            Kind::Job => self.job_done = (self.job_done + 1).min(self.job_total),
            Kind::Home if s.cmd.starts_with("G28") => self.pos_ok = true,
            Kind::Setup if s.cmd == "M115" => self.identified(),
            _ => {}
        }
    }

    /// "Resend: m". One garbled line n gets "Resend: n" for itself and again for each line sent after it (they
    /// are out of order now); by then n may already wait in the resend queue, so both places count. Each Resend
    /// marks the line its "ok" answers as not run, so it goes again.
    fn resend_asked(&mut self, m: u64) {
        match self.in_flight.iter().chain(self.resend.iter()).map(|s| s.n).min() {
            Some(lo) if m >= lo => self.pending_resend = Some(m),
            _ => {
                // The board wants a line that was already answered: the two sides lost count.
                if self.job {
                    self.stop();
                    self.events.push(Event::Lost(format!("The laser asked for line {m} again, which BurnWorks no longer has, so BurnWorks pressed STOP.\nHow to fix it: check the USB cable (a loose or long cable garbles lines), restart the laser, Disconnect and Connect.")));
                } else if self.ident != Ident::Refused && !self.stopped {
                    // Outside a job: start the numbers again, and send every line not yet done again (none is lost,
                    // such as a jog's return to absolute mode).
                    let again: Vec<(String, Kind)> = self.in_flight.drain(..).chain(self.resend.drain(..)).filter(|s| s.kind != Kind::Status).map(|s| (s.cmd, s.kind)).collect();
                    for q in again.into_iter().rev() { self.queue.push_front(q); }
                    self.queue.push_front(("M110 N0".into(), Kind::Setup));
                    self.pending_resend = None;
                    self.events.push(Event::Line("The laser lost count of BurnWorks's lines; numbering starts again.".into()));
                    self.pump();
                }
            }
        }
    }

    /// The answer to M115 is complete.
    fn identified(&mut self) {
        let Some(name) = self.fw_name.clone() else {
            self.tries += 1;
            if self.tries >= IDENTIFY_TRIES { self.refuse("a controller that does not answer like Marlin", "The laser did not say which firmware it runs (no FIRMWARE_NAME), so nothing more is sent to it.\nHow to fix it: check the cable, Disconnect and Connect again."); }
            else { self.queue.push_back(("M115".into(), Kind::Setup)); self.asked_at = Instant::now(); }
            return;
        };
        let Some(ver) = marlin_version(&name) else {
            let first = name.split_whitespace().next().unwrap_or("an unknown firmware").to_string();
            let msg = crate::grbl::not_supported_message(&first);
            self.refuse(&first, &msg);
            return;
        };
        if self.caps.get("EMERGENCY_PARSER") != Some(&true) { self.refuse("Marlin without the emergency parser", NO_EMERGENCY_PARSER); return; }
        self.ident = Ident::Usable;
        self.firmware = Firmware::Marlin(ver.clone());
        // Inline mode is Marlin's laser mode; a board that says it has no laser never gets laser-on (ready_to_burn).
        if self.caps.get("LASER") != Some(&false) { self.gate.learn("$32=1"); }
        self.queue.push_back(("M503".into(), Kind::Setup));
        if self.caps.get("AUTOREPORT_POS") == Some(&true) { self.autopos = true; self.queue.push_back(("M154 S1".into(), Kind::Setup)); }
        else if self.caps.get("AUTOREPORT_TEMP") == Some(&true) { self.queue.push_back(("M155 S1".into(), Kind::Setup)); } // a heartbeat during long moves
        self.events.push(Event::Line(format!("Marlin {ver} found. Marlin support is EXPERIMENTAL: keep a hand near the laser's power switch.")));
        if [30, 130, 131].iter().any(|k| !self.settings.contains_key(k)) { self.events.push(Event::Line(format!("This Marlin laser cannot burn until its settings are set. {SETTINGS_HELP}"))); }
    }

    /// M503's M203 line: top speeds in mm/s, here in mm/min. The owner's own values win.
    fn top_speeds(&mut self, l: &str) {
        let Some(i) = l.find("M203") else { return };
        for t in l[i + 4..].split_whitespace() {
            let (key, v) = match t.split_at(1) { ("X", v) => (110, v), ("Y", v) => (111, v), _ => continue };
            if self.owner_set.contains(&key) { continue; }
            if let Ok(v) = v.parse::<f64>() { if v.is_finite() && v > 0.0 { self.settings.insert(key, v * 60.0); } }
        }
    }

    fn restarted(&mut self) {
        if self.ident == Ident::Refused { return; }
        if self.job {
            self.stopped = true;
            self.events.push(Event::Lost("The laser's controller restarted during the job; the laser is off now.\nHow to fix it: check nothing is burning, press Clear the stop, Home it, and run the job again.".into()));
        }
        self.abandon();
        self.inline_on = false;
        self.pos_ok = false;
        self.gate.after_reset();
        // A restarted board is back in absolute mode with no motion mode set.
        self.console = Translator::console();
        self.sync();
    }

    fn error(&mut self, l: &str) {
        let low = l.to_ascii_lowercase();
        // Garbled lines: the "Resend" that follows fixes them.
        if low.contains("checksum") || low.contains("line number") || low.contains("last line") { self.events.push(Event::Routine(l.into())); return; }
        if low.contains("kill() called") || low.contains("printer halted") {
            let ours = self.killed;
            self.abandon();
            self.in_flight.clear();
            self.stopped = true;
            self.killed = true;
            self.inline_on = false;
            self.pos_ok = false;
            self.events.push(Event::Line(l.into()));
            if !ours { self.events.push(Event::Lost(format!("The laser's controller halted itself. {AFTER_KILL}"))); }
            return;
        }
        if low.contains("stopped due to errors") || low.contains("printer stopped") {
            // Marlin repeats this for each move it refuses while stopped: said once is enough.
            if self.stopped_by_error { self.events.push(Event::Routine(l.into())); return; }
            // Lines already sent are still answered (moves are refused while it is stopped), so they stay counted.
            self.abandon();
            self.stopped = true;
            self.stopped_by_error = true;
            // inline_on stays: the board may still be in inline mode, so Clear sends M5 I and M5 after M999.
            self.pos_ok = false;
            self.events.push(Event::Lost(format!("The laser's controller stopped because of an error ({l}).\nHow to fix it: check the laser, then press Clear the stop (BurnWorks sends M999 to restart it), and Home it before burning.")));
            return;
        }
        self.events.push(Event::Line(l.into()));
        if self.job {
            self.stop();
            self.events.push(Event::Lost(format!("The laser reported a problem during the job ({l}), so BurnWorks pressed STOP.\nHow to fix it: read the message, restart the laser, Disconnect and Connect.")));
        }
    }

    /// Marlin did not know a command. A laser command it does not know means the laser cannot be controlled.
    fn unknown(&mut self, u: &str, l: &str) {
        let cmd = u.trim_matches('"').to_ascii_uppercase();
        let laser = cmd.starts_with("M3") || cmd.starts_with("M4") || cmd.starts_with("M5") || cmd.split_whitespace().skip(1).any(|t| t.starts_with('S') || t == "I");
        self.events.push(Event::Line(l.into()));
        if laser && (self.job || self.inline_on) {
            self.stop();
            self.events.push(Event::Lost(format!("This Marlin does not know the laser command {cmd}, so BurnWorks pressed STOP.\nHow to fix it: the laser's firmware must be Marlin 2.1 or newer built with LASER_FEATURE (inline laser power). Ask the laser's maker for such a firmware.")));
        }
    }

    pub fn status(&self) -> Status {
        Status {
            state: Some(self.state()),
            work: self.pos,
            wco: Some([0.0; 3]),
            max_s: self.gate.max_s().map(|m| m.get()),
            settings: self.settings.clone(),
            busy: self.busy(),
            may_be_on: self.job || self.inline_on,
            stopped: self.stopped,
            job: self.job.then_some((self.job_done, self.job_total)),
            quiet: self.heard.elapsed().as_secs_f64(),
            dot_on: false,
            position_ok: self.pos_ok,
            home_set: false,
            firmware: self.firmware.clone(),
            ov: None,
        }
    }
}

/// An M114 (or auto-report) position: `X:1.00 Y:2.00 Z:0.00 E:0.00 Count X:...`.
fn position(l: &str) -> Option<[f64; 3]> {
    if !l.starts_with("X:") { return None; }
    let head = l.split(" Count").next().unwrap_or(l);
    let mut p = [None; 3];
    for t in head.split_whitespace() {
        let Some((k, v)) = t.split_once(':') else { continue };
        let i = match k { "X" => 0, "Y" => 1, "Z" => 2, _ => continue };
        p[i] = v.parse::<f64>().ok().filter(|v| v.is_finite());
    }
    Some([p[0]?, p[1]?, p[2].unwrap_or(0.0)])
}

impl<P: Port + Send> Controller for MarlinLink<P> {
    fn stop(&mut self) { MarlinLink::stop(self) }
    fn clear_stop(&mut self) { MarlinLink::clear_stop(self) }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { MarlinLink::send(self, line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { MarlinLink::start_job_with(self, job, start, end) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { MarlinLink::start_stream(self, file) }
    fn start_continue(&mut self, fit: Option<&Fit>) -> Result<(), Refusal> { MarlinLink::start_continue(self, fit) }
    fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal> { MarlinLink::dot(self, x, y, s) }
    fn dot_off(&mut self) {}
    fn pause(&mut self) { MarlinLink::pause(self) }
    fn resume(&mut self) { MarlinLink::resume(self) }
    fn cancel_jog(&mut self) { MarlinLink::cancel_jog(self) }
    fn ask_status(&mut self) { MarlinLink::ask_status(self) }
    fn poll(&mut self) { MarlinLink::poll(self) }
    fn take_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    fn status(&self) -> Status { MarlinLink::status(self) }
    fn stopped_job(&self) -> Option<&Stopped> { None }
    fn forget_stopped_job(&mut self) {}
    fn saves(&self) -> u64 { 0 }
}

/// Pretend Marlin laser board, from Marlin's documented behaviour, for tests. Lines must be numbered with a good
/// checksum (or have no number); a bad one gets `Resend`. One line is run per `read`. M112 halts it at once when
/// it has the emergency parser (else only when M112's turn comes). The beam is on only during a G1 with power
/// in inline mode, or after a plain M3 (which is counted, as BurnWorks must never send one).
pub struct MarlinSim {
    buf: Vec<u8>,
    lines: VecDeque<String>,
    out: String,
    pub log: Vec<u8>,
    /// The FIRMWARE_NAME value of M115, and its `Cap:` lines.
    pub name: String,
    pub caps: Vec<(String, u8)>,
    /// Commands this board does not know (such as "M3" on a build without the laser feature).
    pub unknown: Vec<String>,
    /// Line numbers to garble once (as if noise on the cable broke their checksum).
    pub garble: Vec<u64>,
    pub halted: bool,
    pub beam_on: bool,
    pub inline: bool,
    pub peak_s: f64,
    pub burns: usize,
    pub bare_m3: usize,
    pub lines_run: usize,
    /// Most complete lines ever waiting at once (Marlin's queue holds about 4).
    pub peak_waiting: usize,
    pub resends: usize,
    pub pos: [f64; 3],
    /// Commands run, in order, without number and checksum.
    pub run_log: Vec<String>,
    /// Runs every waiting line in one read (so answers to several lines arrive together).
    pub all_at_once: bool,
    abs: bool,
    last_n: u64,
    power: f64,
    dead: bool,
}

impl Default for MarlinSim { fn default() -> Self { Self::new() } }

impl MarlinSim {
    pub fn new() -> Self {
        MarlinSim { buf: vec![], lines: VecDeque::new(), out: String::new(), log: vec![], name: "Marlin 2.1.2.1 (Feb  5 2023 12:00:00)".into(), caps: vec![("EMERGENCY_PARSER".into(), 1), ("AUTOREPORT_POS".into(), 0), ("AUTOREPORT_TEMP".into(), 0)], unknown: vec![], garble: vec![], halted: false, beam_on: false, inline: false, peak_s: 0.0, burns: 0, bare_m3: 0, lines_run: 0, peak_waiting: 0, resends: 0, pos: [0.0; 3], run_log: vec![], all_at_once: false, abs: true, last_n: 0, power: 0.0, dead: false }
    }
    pub fn without_emergency_parser() -> Self { let mut s = Self::new(); s.caps.retain(|c| c.0 != "EMERGENCY_PARSER"); s.caps.push(("EMERGENCY_PARSER".into(), 0)); s }
    pub fn inject(&mut self, s: &str) { self.out.push_str(s); }
    pub fn unplug(&mut self) { self.dead = true; }
    fn has_cap(&self, k: &str) -> bool { self.caps.iter().any(|c| c.0 == k && c.1 == 1) }

    /// M112: laser and motors off, and nothing more is read until a restart.
    fn kill(&mut self) {
        self.halted = true;
        self.beam_on = false;
        self.inline = false;
        self.lines.clear();
        self.out.push_str("Error:Printer halted. kill() called!\n");
    }
    fn reject(&mut self, why: &str) {
        self.resends += 1;
        self.out.push_str(&format!("Error:{why}, Last Line: {}\nResend: {}\nok\n", self.last_n, self.last_n + 1));
    }

    fn handle(&mut self, raw: &str) {
        let l = raw.trim();
        if l.is_empty() { return; }
        let cmd = if let Some(rest) = l.strip_prefix('N') {
            let Some(star) = l.rfind('*') else { self.reject("No Checksum with line number"); return };
            let body = &l[..star];
            let cs_ok = l[star + 1..].trim().parse::<u8>().ok() == Some(checksum(body));
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let Ok(n) = digits.parse::<u64>() else { self.reject("No Line Number with checksum"); return };
            let c = body[1 + digits.len()..].trim().to_string();
            let garbled = match self.garble.iter().position(|&g| g == n) { Some(i) => { self.garble.remove(i); true } None => false };
            if !cs_ok || garbled { self.reject("checksum mismatch"); return; }
            if c.starts_with("M110") {
                self.last_n = c.split_whitespace().find_map(|t| t.strip_prefix('N')).and_then(|v| v.parse().ok()).unwrap_or(n);
                self.out.push_str("ok\n");
                return;
            }
            if n != self.last_n + 1 { self.reject("Line Number is not Last Line Number+1"); return; }
            self.last_n = n;
            c
        } else { l.split('*').next().unwrap_or("").trim().to_string() };
        self.run(&cmd);
    }

    fn run(&mut self, cmd: &str) {
        self.lines_run += 1;
        self.run_log.push(cmd.to_string());
        let up = cmd.to_ascii_uppercase();
        let toks: Vec<&str> = up.split_whitespace().collect();
        let Some(&first) = toks.first() else { self.out.push_str("ok\n"); return };
        let param = |c: char| toks.iter().skip(1).find(|t| t.starts_with(c)).and_then(|t| t[1..].parse::<f64>().ok());
        let has = |c: &str| toks.iter().skip(1).any(|t| *t == c);
        if self.unknown.iter().any(|u| u == first) { self.out.push_str(&format!("echo:Unknown command: \"{cmd}\"\nok\n")); return; }
        match first {
            "M115" => {
                self.out.push_str(&format!("FIRMWARE_NAME:{} SOURCE_CODE_URL:github.com/MarlinFirmware/Marlin PROTOCOL_VERSION:1.0 MACHINE_TYPE:Laser Engraver EXTRUDER_COUNT:0 UUID:cede2a2f-41a2-4748-9b12-c55c62f367ff\n", self.name));
                for (k, v) in &self.caps { self.out.push_str(&format!("Cap:{k}:{v}\n")); }
            }
            "M503" => self.out.push_str("echo:; Steps per unit:\necho:  M92 X80.00 Y80.00 Z400.00\necho:; Maximum feedrates (units/s):\necho:  M203 X100.00 Y80.00 Z5.00\n"),
            "M114" => self.out.push_str(&format!("X:{:.2} Y:{:.2} Z:{:.2} E:0.00 Count X:0 Y:0 Z:0\n", self.pos[0], self.pos[1], self.pos[2])),
            // Without the emergency parser, M112 is only read here, after everything sent before it.
            "M112" => { self.kill(); return; }
            "M3" | "M4" => {
                if has("I") { self.inline = true; self.power = param('S').unwrap_or(0.0); self.beam_on = false; }
                else {
                    // A plain M3: standard mode, at the given power or Marlin's default (80% of 255).
                    self.bare_m3 += 1;
                    self.inline = false;
                    let s = param('S').unwrap_or(204.0);
                    self.beam_on = s > 0.0;
                    self.peak_s = self.peak_s.max(s);
                }
            }
            "M5" => { self.beam_on = false; self.inline = false; }
            "G0" | "G1" | "G2" | "G3" => {
                for (i, c) in ['X', 'Y', 'Z'].iter().enumerate() { if let Some(v) = param(*c) { self.pos[i] = if self.abs { v } else { self.pos[i] + v }; } }
                if first == "G0" { if self.inline { self.beam_on = false; } }
                else if self.inline {
                    if let Some(s) = param('S') { self.power = s; }
                    self.beam_on = self.power > 0.0;
                    if self.beam_on { self.burns += 1; self.peak_s = self.peak_s.max(self.power); }
                }
            }
            // Standing still in inline mode: Marlin's safety timeout turns the laser off.
            "G4" | "M400" => if self.inline { self.beam_on = false; },
            "G28" => { self.pos[0] = 0.0; self.pos[1] = 0.0; self.out.push_str("echo:busy: processing\n"); }
            "G90" => self.abs = true,
            "G91" => self.abs = false,
            "G21" | "M7" | "M8" | "M9" | "M154" | "M155" | "M999" | "M119" => {}
            _ => { self.out.push_str(&format!("echo:Unknown command: \"{cmd}\"\nok\n")); return; }
        }
        self.out.push_str("ok\n");
    }
}

impl Port for MarlinSim {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.dead { return Err("the USB cable is unplugged".into()); }
        for &b in bytes {
            self.log.push(b);
            if self.halted { continue; }
            if b == b'\n' || b == b'\r' {
                let l = String::from_utf8_lossy(&std::mem::take(&mut self.buf)).to_string();
                if l.trim().is_empty() { continue; }
                // The emergency parser reads M112 as it arrives, even with a full queue.
                let bare = l.trim().trim_start_matches(|c: char| c == 'N' || c.is_ascii_digit()).trim().split('*').next().unwrap_or("").trim().to_string();
                if self.has_cap("EMERGENCY_PARSER") && bare.split_whitespace().next() == Some("M112") { self.kill(); continue; }
                self.lines.push_back(l);
                self.peak_waiting = self.peak_waiting.max(self.lines.len());
            } else { self.buf.push(b); }
        }
        Ok(())
    }

    fn read(&mut self) -> Result<Vec<u8>, String> {
        if self.dead { return Err("the USB cable is unplugged".into()); }
        // Normally one line per read; with all_at_once every waiting line, so several answers arrive together.
        while !self.halted {
            let Some(l) = self.lines.pop_front() else { break };
            self.handle(&l);
            if !self.all_at_once { break; }
        }
        Ok(std::mem::take(&mut self.out).into_bytes())
    }
}
