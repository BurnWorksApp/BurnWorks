//! The job queue: jobs lined up to burn one after another (the design on screen, saved projects, G-code files), each
//! with its number of copies and a note for the person at the laser ("change to 3 mm plywood").
//!
//! Each entry is a frozen copy, taken when it was added: later changes to the design do not change it. Refresh takes
//! a new copy on purpose. A G-code file is kept as it was read.
//!
//! Safety:
//! - The queue never starts a job by itself. When a job finishes it shows the next one, with its note, and waits.
//!   Only a press of Start next hands a job on, and only to the normal Start (or Run G-code): the same making and
//!   checking, power limit, bed-size check and Start window with its safety ticks. Nothing reaches the laser until
//!   START BURNING (or RUN THIS FILE) is pressed there.
//! - STOP stops the job as always and pauses the queue. A stopped entry is held: it is never offered again by itself
//!   (burning it again from the start would burn over what is done). Continue the stopped burn works as always.
//! - The queue is kept in queue.json in BurnWorks's settings folder, so it survives a restart.

use super::*;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const FILE: &str = "queue.json";
pub const MAX_ENTRIES: usize = 100;
pub const MAX_COPIES: u32 = 999;
const MAX_NOTE: usize = 500;
const MAX_RUNS: usize = 50;
const MAX_GCODE: usize = 16 * 1024 * 1024;
/// A job sent with START BURNING that the laser has not taken after this long was refused (the Console says why).
const TAKE_WITHIN: Duration = Duration::from_secs(8);

/// The settings of the Laser panel and the Modes toolbar that shape a job, frozen with the design.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JobSettings {
    pub only_sel: bool, pub sel: Vec<usize>,
    pub start: usize, pub anchor: Pt, pub origin: Pt, pub sel_origin: bool,
    pub material: f64, pub inner_first: bool, pub reduce_travel: bool,
    pub rotary: usize, pub rot_turn: f64, pub rot_dia: f64, pub rot_axis: char, pub rot_mirror: bool,
    pub pc_mode: usize, pub pc_design: [Option<Pt>; 2], pub pc_laser: [Option<Pt>; 2],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    /// A design, as the project text File > Save writes, with the job settings of that moment.
    Design { project: String, set: JobSettings },
    /// A G-code file made elsewhere, as it was read.
    Gcode { text: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome { Done, Stopped, Failed }

/// One go at an entry: how it ended, how long it ran, when, and why (for a failed one).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run { pub outcome: Outcome, pub took: f64, pub at: String, #[serde(default)] pub why: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub name: String,
    pub what: What,
    /// The project or G-code file it was read from (None: the design on screen).
    pub source: Option<PathBuf>,
    pub frozen_at: String,
    pub copies: u32,
    pub done: u32,
    pub note: String,
    /// Estimated seconds for one copy (None while it is worked out, or when it could not be).
    pub est: Option<f64>,
    /// What it burns, a line per layer, for the panel and the Start window.
    pub summary: Vec<String>,
    pub air: bool,
    /// Stopped or failed: never offered again until the operator says so (Try again, or Mark as done).
    pub hold: bool,
    pub runs: Vec<Run>,
}
impl Entry {
    pub fn finished(&self) -> bool { self.done >= self.copies }
    pub fn left(&self) -> u32 { self.copies.saturating_sub(self.done) }
}

/// Where the queue is with the job it handed on.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Phase {
    #[default]
    Idle,
    /// Start next was pressed: the normal Start is making and checking the job.
    Making(u64),
    /// The Start window (or the Run G-code window) is open for it.
    Asking(u64),
    /// START BURNING was pressed: the laser is burning it. `burns`: the laser's finished burns before it.
    Burning { id: u64, burns: u64, since: Instant, seen: bool },
}
impl Phase {
    pub fn id(&self) -> Option<u64> { match *self { Phase::Idle => None, Phase::Making(i) | Phase::Asking(i) | Phase::Burning { id: i, .. } => Some(i) } }
}

/// What the queue sees each frame.
#[derive(Clone, Debug)]
pub struct Seen {
    /// The normal Start is making and checking a job; the Start window (or Run G-code window) is open.
    pub making: bool, pub asking: bool,
    pub stopped: bool, pub connected: bool, pub busy: bool, pub job: bool,
    pub burns_done: u64,
    pub now: Instant,
    /// The message on screen, if any (why a job could not be made).
    pub why: Option<String>,
}

/// Proof of a press of the Start next button. Starting the next job needs one, so nothing else can start it.
pub struct Pressed(());
impl Pressed {
    pub fn from_click(r: &egui::Response) -> Option<Pressed> { r.clicked().then_some(Pressed(())) }
}

/// The normal way a job starts. The queue uses only this, so a queued job gets exactly the checks a job started by
/// hand gets.
pub trait Launch {
    /// Why the normal Start (or Run G-code) cannot be used now. None when it can.
    fn blocked(&self, e: &Entry) -> Option<String>;
    /// Hands the entry to the normal Start (or Run G-code). Sends nothing to the laser: that waits for the safety
    /// ticks and START BURNING in the Start window.
    fn hand_over(&mut self, e: &Entry) -> Result<(), String>;
}

#[derive(Default, Serialize, Deserialize)]
pub struct Queue {
    pub entries: Vec<Entry>,
    #[serde(default)] next_id: u64,
    /// The entry the laser was burning, saved so a restart in the middle of a job is noticed.
    #[serde(default)] active: Option<u64>,
    /// Paused by STOP: Start next stays off until the operator presses Resume the queue.
    #[serde(default)] pub paused: bool,
    #[serde(skip)] phase: Phase,
    #[serde(skip)] was_stopped: bool,
    #[serde(skip)] dirty: bool,
    #[serde(skip)] urgent: bool,
    #[serde(skip)] saved_at: Option<Instant>,
    #[serde(skip)] est_rx: Vec<(u64, Receiver<Option<f64>>)>,
}

/// The local date and time, as the queue shows it ("2026-12-13 3:42 pm").
pub fn now_text() -> String {
    let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    let h = t.hour();
    format!("{:04}-{:02}-{:02} {}:{:02} {}", t.year(), t.month() as u8, t.day(), if h % 12 == 0 { 12 } else { h % 12 }, t.minute(), if h < 12 { "am" } else { "pm" })
}

impl Queue {
    pub fn phase(&self) -> Phase { self.phase }
    pub fn under_way(&self) -> bool { self.phase != Phase::Idle }
    pub fn burning(&self) -> bool { matches!(self.phase, Phase::Burning { .. }) }
    pub fn busy_with(&self, id: u64) -> bool { self.phase.id() == Some(id) }
    pub fn find(&self, id: u64) -> Option<&Entry> { self.entries.iter().find(|e| e.id == id) }
    fn find_mut(&mut self, id: u64) -> Option<&mut Entry> { self.entries.iter_mut().find(|e| e.id == id) }
    /// The entry Start next would start: the first one with copies left that is not held.
    pub fn next(&self) -> Option<&Entry> { self.entries.iter().find(|e| !e.finished() && !e.hold) }
    pub fn touch(&mut self) { self.dirty = true; }
    fn touch_now(&mut self) { self.dirty = true; self.urgent = true; }

    pub fn new_id(&mut self) -> u64 { self.next_id = self.next_id.max(self.entries.iter().map(|e| e.id).max().unwrap_or(0)) + 1; self.next_id }
    pub fn push(&mut self, e: Entry) -> Result<(), String> {
        if self.entries.len() >= MAX_ENTRIES { return Err(format!("The queue is full ({MAX_ENTRIES} jobs).\n\nHow to fix it: remove finished jobs (Clear finished) or jobs you no longer need, then add it again.")); }
        self.next_id = self.next_id.max(e.id);
        self.entries.push(e);
        self.touch_now();
        Ok(())
    }
    /// Removes an entry. Not the one the queue is starting or burning.
    pub fn remove(&mut self, id: u64) -> bool {
        if self.busy_with(id) { return false; }
        let n = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.est_rx.retain(|r| r.0 != id);
        if self.entries.len() != n { self.touch_now(); }
        self.entries.len() != n
    }
    /// Moves an entry up (negative) or down the list.
    pub fn move_by(&mut self, id: u64, by: i32) {
        let Some(k) = self.entries.iter().position(|e| e.id == id) else { return };
        let to = (k as i64 + by as i64).clamp(0, self.entries.len() as i64 - 1) as usize;
        if to != k { let e = self.entries.remove(k); self.entries.insert(to, e); self.touch_now(); }
    }
    pub fn set_copies(&mut self, id: u64, n: u32) { if let Some(e) = self.find_mut(id) { e.copies = n.clamp(1, MAX_COPIES); } self.touch(); }
    /// Held after a STOP or a failure: offer it again (from the start).
    pub fn try_again(&mut self, id: u64) { if let Some(e) = self.find_mut(id) { e.hold = false; } self.touch_now(); }
    /// Counts the copy that was being burned as done (for example after Continue the stopped burn finished it).
    pub fn mark_done(&mut self, id: u64) { if let Some(e) = self.find_mut(id) { e.hold = false; e.done = (e.done + 1).min(e.copies); } self.touch_now(); }
    pub fn clear_finished(&mut self) { let busy = self.phase.id(); self.entries.retain(|e| !e.finished() || Some(e.id) == busy); self.touch_now(); }
    /// The operator's answer after STOP: the queue may go on (Start next still has to be pressed).
    pub fn resume(&mut self) { self.paused = false; self.touch_now(); }

    /// Estimated seconds still to burn (copies left), and how many entries have no estimate yet.
    pub fn time_left(&self) -> (f64, usize) {
        let mut t = 0.0;
        let mut unknown = 0;
        for e in self.entries.iter().filter(|e| !e.finished()) { match e.est { Some(s) => t += s * e.left() as f64, None => unknown += 1 } }
        (t, unknown)
    }
    /// Estimated seconds for every copy of every entry.
    pub fn time_all(&self) -> f64 { self.entries.iter().filter_map(|e| e.est.map(|s| s * e.copies as f64)).sum() }
    pub fn copies_left(&self) -> u32 { self.entries.iter().map(Entry::left).sum() }

    /// The Start window's heading for a queued job.
    pub fn heading(&self) -> Option<String> {
        let id = match self.phase { Phase::Making(i) | Phase::Asking(i) => i, _ => return None };
        let e = self.find(id)?;
        Some(format!("From the job queue: {} (copy {} of {})", e.name, e.done + 1, e.copies))
    }

    /// Start next. Needs the button press; hands the next entry to the normal Start, or says why it cannot.
    pub fn start_next(&mut self, l: &mut dyn Launch, _press: Pressed) -> Result<u64, String> {
        if self.under_way() { return Err("A job from the queue is already under way. Finish it (or STOP it) first.".into()); }
        if self.paused { return Err("The queue is paused after STOP.\n\nHow to fix it: check the laser and the material, then press Resume the queue in the Job Queue panel. Then press Start next.".into()); }
        let e = self.next().cloned().ok_or("Nothing is left to burn in the queue.")?;
        if let Some(why) = l.blocked(&e) { return Err(why); }
        l.hand_over(&e)?;
        self.phase = Phase::Making(e.id);
        Ok(e.id)
    }

    /// START BURNING (or RUN THIS FILE) was pressed. Only counts for the job the queue handed on.
    pub fn went(&mut self, burns: u64, now: Instant) {
        if let Phase::Asking(id) | Phase::Making(id) = self.phase {
            self.phase = Phase::Burning { id, burns, since: now, seen: false };
            self.active = Some(id);
            self.touch_now();
        }
    }

    fn record(&mut self, id: u64, outcome: Outcome, took: f64, why: String) {
        if let Some(e) = self.find_mut(id) {
            e.runs.push(Run { outcome, took, at: now_text(), why });
            if e.runs.len() > MAX_RUNS { e.runs.remove(0); }
            match outcome { Outcome::Done => e.done = (e.done + 1).min(e.copies), _ => e.hold = true }
        }
        self.touch_now();
    }

    /// Every frame: follows the job it handed on. Never starts anything.
    pub fn tick(&mut self, o: &Seen) {
        self.poll_estimates();
        let stop_now = o.stopped && !self.was_stopped;
        self.was_stopped = o.stopped;
        match self.phase {
            Phase::Idle => if stop_now && self.copies_left() > 0 && !self.paused { self.paused = true; self.touch_now(); },
            Phase::Making(id) | Phase::Asking(id) => {
                if o.stopped { self.phase = Phase::Idle; self.paused = true; self.touch_now(); }
                else if o.asking { self.phase = Phase::Asking(id); }
                else if matches!(self.phase, Phase::Asking(_)) { self.phase = Phase::Idle; } // cancelled: nothing burned
                else if !o.making {
                    self.phase = Phase::Idle;
                    self.record(id, Outcome::Failed, 0.0, o.why.clone().unwrap_or_else(|| "The job could not be made.".into()));
                }
            }
            Phase::Burning { id, burns, since, seen } => {
                let seen = seen || o.job || o.busy;
                let took = o.now.saturating_duration_since(since).as_secs_f64();
                let end = |q: &mut Queue, outcome, why: &str| { q.phase = Phase::Idle; q.active = None; q.record(id, outcome, took, why.into()); };
                if o.stopped { end(self, Outcome::Stopped, "STOP was pressed."); self.paused = true; }
                else if !o.connected || o.burns_done < burns { end(self, Outcome::Failed, "The connection to the laser was lost."); self.paused = true; }
                else if o.burns_done > burns { end(self, Outcome::Done, ""); }
                else if !seen && took > TAKE_WITHIN.as_secs_f64() { end(self, Outcome::Failed, "The laser did not take the job. The Console says why."); }
                else { self.phase = Phase::Burning { id, burns, since, seen }; }
            }
        }
    }

    fn poll_estimates(&mut self) {
        let mut got = vec![];
        self.est_rx.retain(|(id, rx)| match rx.try_recv() { Ok(t) => { got.push((*id, t)); false } Err(std::sync::mpsc::TryRecvError::Empty) => true, Err(_) => false });
        for (id, t) in got { if let Some(e) = self.find_mut(id) { e.est = t.filter(|t| t.is_finite() && *t >= 0.0); } self.touch(); }
    }
    pub fn estimating(&self, id: u64) -> bool { self.est_rx.iter().any(|r| r.0 == id) }
    fn estimate_later(&mut self, id: u64, rx: Receiver<Option<f64>>) { self.est_rx.retain(|r| r.0 != id); self.est_rx.push((id, rx)); }

    /// Whether it should be written to disk now: at once after a change of state, else at most once a second.
    pub fn save_due(&mut self, now: Instant) -> bool {
        if !self.dirty || (!self.urgent && self.saved_at.is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(1))) { return false; }
        self.dirty = false; self.urgent = false; self.saved_at = Some(now);
        true
    }
    pub fn to_json(&self) -> Vec<u8> { serde_json::to_vec_pretty(self).unwrap_or_default() }

    /// A saved queue, checked: odd numbers are put right, and a job that was burning when BurnWorks closed is held,
    /// with the queue paused, because it may be part done.
    pub fn from_json(d: &[u8]) -> Queue {
        let mut q: Queue = serde_json::from_slice(d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(d)).unwrap_or_default();
        q.entries.truncate(MAX_ENTRIES);
        let mut seen = std::collections::HashSet::new();
        let mut top = q.entries.iter().map(|e| e.id).max().unwrap_or(0);
        for e in q.entries.iter_mut() {
            if e.id == 0 || !seen.insert(e.id) { top += 1; e.id = top; seen.insert(e.id); }
            e.copies = e.copies.clamp(1, MAX_COPIES);
            e.done = e.done.min(e.copies);
            if e.note.chars().count() > MAX_NOTE { e.note = e.note.chars().take(MAX_NOTE).collect(); }
            e.est = e.est.filter(|t| t.is_finite() && *t >= 0.0);
            if e.runs.len() > MAX_RUNS { let k = e.runs.len() - MAX_RUNS; e.runs.drain(..k); }
            if let What::Gcode { text } = &e.what { if text.len() > MAX_GCODE { e.hold = true; } }
        }
        q.next_id = top;
        if let Some(a) = q.active.take() {
            if let Some(e) = q.find_mut(a) { e.runs.push(Run { outcome: Outcome::Failed, took: 0.0, at: now_text(), why: "BurnWorks closed while this job was burning, so it may be part done. Check the material before you try again.".into() }); e.hold = true; }
            q.paused = true;
        }
        q
    }
    pub fn load() -> Queue {
        if cfg!(test) { return Queue::default(); }
        crate::data_dir().and_then(|d| std::fs::read(d.join(FILE)).ok()).map(|d| Queue::from_json(&d)).unwrap_or_default()
    }
}

/// The normal Start, for the queue: the App and this frame's laser report.
struct Launcher<'a> { a: &'a mut App, s: &'a Snap }
impl Launch for Launcher<'_> {
    fn blocked(&self, e: &Entry) -> Option<String> { self.a.queue_why_not(e, self.s) }
    fn hand_over(&mut self, e: &Entry) -> Result<(), String> {
        let s = self.s;
        match &e.what {
            What::Design { project, set } => {
                // Exactly what the Start button does (Act::Start: its checks, then make and check the job), with the
                // frozen design and settings in place of the ones on screen.
                self.a.with_frozen(project, set, |a| a.run(Act::Start, s))?;
                if self.a.working.is_none() { return Err(self.a.message.take().unwrap_or_else(|| "The job could not be made.\n\nHow to fix it: Refresh the entry from the design, or check the design has something to burn.".into())); }
                let mut info = vec![format!("A frozen copy, taken {}: changes made since are not in it.", e.frozen_at)];
                if !e.note.trim().is_empty() { info.push(format!("Your note: {}", e.note.trim())); }
                info.extend(e.summary.iter().cloned());
                self.a.ready_info = Some(info);
                self.a.ready_air = e.air;
                Ok(())
            }
            // Exactly what Run G-code does: the whole file checked against this laser, then its own warning window.
            What::Gcode { text } => self.a.offer_gcode(&e.name, text, s),
        }
    }
}

/// What a press in the Job Queue panel asks for.
enum Ask { AddCurrent, AddFile, Up(u64), Down(u64), Remove(u64), Refresh(u64), Again(u64), MarkDone(u64), ClearFinished, Resume }

impl App {
    /// The job settings now (Laser panel, Modes toolbar, Print and Cut), to freeze with a design.
    pub(super) fn job_settings(&self) -> JobSettings {
        JobSettings { only_sel: self.only_sel, sel: self.ed.sel.clone(), start: self.start, anchor: self.anchor, origin: self.origin, sel_origin: self.sel_origin, material: self.material, inner_first: self.inner_first, reduce_travel: self.reduce_travel,
            rotary: self.rotary, rot_turn: self.rot_turn, rot_dia: self.rot_dia, rot_axis: self.rot_axis, rot_mirror: self.rot_mirror, pc_mode: self.pc_mode, pc_design: self.pc_design, pc_laser: self.pc_laser }
    }
    fn put_job_settings(&mut self, j: &JobSettings) {
        (self.only_sel, self.start, self.anchor, self.origin, self.sel_origin, self.material, self.inner_first, self.reduce_travel) = (j.only_sel, j.start, j.anchor, j.origin, j.sel_origin, j.material, j.inner_first, j.reduce_travel);
        (self.rotary, self.rot_turn, self.rot_dia, self.rot_axis, self.rot_mirror, self.pc_mode, self.pc_design, self.pc_laser) = (j.rotary, j.rot_turn, j.rot_dia, j.rot_axis, j.rot_mirror, j.pc_mode, j.pc_design, j.pc_laser);
    }

    /// Runs `f` with a frozen design and its settings in place of the ones on screen, then puts those back. The
    /// project text is read and checked again, as File > Open does.
    pub(super) fn with_frozen<R>(&mut self, project: &str, set: &JobSettings, f: impl FnOnce(&mut App) -> R) -> Result<R, String> {
        let doc = files::load_project(project.as_bytes()).map_err(|e| format!("The queued design could not be read: {e}"))?;
        let keep = self.job_settings();
        let mut ed = Editor::default();
        ed.doc = doc;
        let n = ed.doc.objs.len();
        ed.sel = set.sel.iter().copied().filter(|&i| i < n).collect();
        let mine = std::mem::replace(&mut self.ed, ed);
        self.put_job_settings(set);
        let r = f(self);
        self.put_job_settings(&keep);
        self.ed = mine;
        Ok(r)
    }

    /// Why Start next cannot hand `e` on now: the same reasons that keep Start (or Run G-code) off.
    pub(super) fn queue_why_not(&self, e: &Entry, s: &Snap) -> Option<String> {
        if self.run_g.is_some() { return Some("A G-code file is already waiting in the Run G-code window. Run it or cancel it there.".into()); }
        match e.what {
            What::Design { .. } => (!self.can(Act::Start, s)).then(|| self.why_off(Act::Start, s)),
            What::Gcode { .. } => {
                if self.working.is_some() || self.ready.is_some() { return Some(self.why_off(Act::Start, s)).filter(|w| !w.is_empty()).or_else(|| Some("A job is already waiting in the Start window. Start it or cancel it there.".into())); }
                if !self.can(Act::RunGcode, s) { return Some(self.why_off(Act::RunGcode, s)); }
                if self.machine(s).is_none() { return Some("Waiting for the laser to report its settings (bed size and power scale). Jobs are blocked until then.".into()); }
                None
            }
        }
    }

    /// Makes a queue entry from a design (frozen project text and settings): what it burns, and its time worked out
    /// on another thread.
    fn design_entry(&mut self, name: String, project: String, set: JobSettings, source: Option<PathBuf>, s: &Snap) -> Result<Entry, String> {
        let got = self.with_frozen(&project, &set, |a| {
            let d = &a.ed.doc;
            let mut lines = vec![];
            for (i, l) in d.layers.iter().enumerate() {
                if !(l.output && d.objs.iter().any(|o| o.layer == i && (!a.only_sel || a.ed.sel.iter().any(|&k| d.objs[k].layer == i)))) { continue; }
                lines.push(format!("Layer {:02}: {}, {:.1}% power, {}, {} pass(es){}", i, mode_name(l.mode), l.power.percent(), units::speed_text(l.speed), l.passes, if l.air { ", air" } else { "" }));
                for (_, sl) in d.subs.iter().filter(|(p, sl)| *p == i && sl.output) { lines.push(format!("   then sub-layer: {}, {:.1}% power, {}, {} pass(es){}", mode_name(sl.mode), sl.power.percent(), units::speed_text(sl.speed), sl.passes, if sl.air { ", air" } else { "" })); }
            }
            if a.only_sel { lines.push(format!("Only the {} selected shape(s) (Cut Selected Graphics)", a.ed.sel.len())); }
            lines.push(format!("Start From: {}", ["Absolute Coords", "Current Position (where the head is when it starts)", "User Origin"][a.start.min(2)]));
            if a.rotary > 0 { lines.push("Rotary on".into()); }
            let air = d.layers.iter().enumerate().any(|(i, l)| l.output && (l.air || d.subs.iter().any(|(p, sl)| *p == i && sl.output && sl.air)) && d.objs.iter().any(|o| o.layer == i));
            let job = a.job_shapes().map(|sh| (a.with_subs(sh), a.options(s)));
            (lines, air, job)
        })?;
        let (summary, air, job) = got;
        let Some(((shapes, layers), o)) = job else { return Err(self.message.take().unwrap_or_else(|| "The design could not be made into a job.".into())) };
        if !shapes.iter().any(|q| layers.get(q.layer).is_some_and(|l| l.output)) { return Err("There is nothing to burn in that design.\n\nHow to fix it: put shapes on a layer with Output on (or select some, with Cut Selected Graphics), then add it again.".into()); }
        let id = self.queue.new_id();
        let (m, learned) = (self.machine(s).unwrap_or_else(Machine::phecda_10w), self.job_learned);
        let (tx, rx) = channel();
        std::thread::spawn(move || { let _ = tx.send(make(&shapes, &layers, &m, &o).ok().map(|j| crate::jobtime::JobClock::new(&j.gcode(), m.max_speed, &learned).estimate())); });
        self.queue.estimate_later(id, rx);
        Ok(Entry { id, name, what: What::Design { project, set }, source, frozen_at: now_text(), copies: 1, done: 0, note: String::new(), est: None, summary, air, hold: false, runs: vec![] })
    }

    fn gcode_entry(&mut self, name: String, text: String, source: Option<PathBuf>, s: &Snap) -> Result<Entry, String> {
        if text.len() > MAX_GCODE { return Err("That G-code file is too big for the queue (over 16 MB).\n\nHow to fix it: run it on its own with Run G-code in the Laser panel.".into()); }
        if !text.lines().any(|l| { let l = l.split(';').next().unwrap_or("").trim(); !l.is_empty() && !l.starts_with('(') }) { return Err("The file has no commands in it.\n\nHow to fix it: choose the G-code file that holds the job (it should have G0 and G1 lines).".into()); }
        let id = self.queue.new_id();
        let (rapid, learned) = (self.machine(s).map_or(6000.0, |m| m.max_speed), self.job_learned);
        let (tx, rx) = channel();
        let t = text.clone();
        std::thread::spawn(move || { let _ = tx.send(Some(crate::jobtime::JobClock::new(&t, rapid, &learned).estimate())); });
        self.queue.estimate_later(id, rx);
        let summary = vec!["A G-code file made elsewhere. It is not compared with a design; the whole file is checked against this laser (power, bed size, safety gate) when you start it.".into()];
        Ok(Entry { id, name, what: What::Gcode { text }, source, frozen_at: now_text(), copies: 1, done: 0, note: String::new(), est: None, summary, air: false, hold: false, runs: vec![] })
    }

    /// The design on screen, as it is now, with the job settings now.
    fn current_entry(&mut self, s: &Snap) -> Result<Entry, String> {
        let project = String::from_utf8(files::save_project(&self.ed.doc)?).map_err(|e| e.to_string())?;
        let mut name = self.file.as_ref().and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled design".into());
        let pages = self.ed.page_names();
        if pages.len() > 1 { name = format!("{name} - {}", pages[self.ed.doc.page.min(pages.len() - 1)]); }
        let set = self.job_settings();
        self.design_entry(name, project, set, None, s)
    }

    /// A saved project (.bcraft) or a G-code file.
    fn file_entry(&mut self, p: &FsPath, s: &Snap) -> Result<Entry, String> {
        let data = files::read(p)?;
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bcraft")) {
            let doc = files::load_project(&data)?;
            let project = String::from_utf8(files::save_project(&doc)?).map_err(|e| e.to_string())?;
            // The file's own design, burned whole, with the Laser panel's settings now (no selection, no Print and Cut).
            let set = JobSettings { only_sel: false, sel: vec![], sel_origin: false, pc_mode: 0, ..self.job_settings() };
            let stem = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name);
            return self.design_entry(stem, project, set, Some(p.to_path_buf()), s);
        }
        self.gcode_entry(name, String::from_utf8_lossy(&data).into_owned(), Some(p.to_path_buf()), s)
    }

    pub(super) fn queue_add_current(&mut self, s: &Snap) {
        match self.current_entry(s).and_then(|e| self.queue.push(e)) { Ok(()) => {} Err(e) => self.message = Some(e) }
    }
    /// File > the queue's Add file: a project or G-code file.
    pub(super) fn queue_add_file(&mut self, p: &FsPath, s: &Snap) -> Result<(), String> { let e = self.file_entry(p, s)?; self.queue.push(e) }

    /// Takes a new frozen copy: of the design on screen, or of the file it came from. Copies, note and history stay.
    fn queue_refresh(&mut self, id: u64, s: &Snap) -> Result<(), String> {
        let old = self.queue.find(id).cloned().ok_or("That job is no longer in the queue.")?;
        if self.queue.busy_with(id) { return Err("That job is being started or burned now, so it cannot be changed.".into()); }
        let fresh = match &old.source { Some(p) => self.file_entry(p, s)?, None => self.current_entry(s)? };
        let new_id = fresh.id;
        self.queue.est_rx.iter_mut().filter(|r| r.0 == new_id).for_each(|r| r.0 = id);
        if let Some(e) = self.queue.find_mut(id) { *e = Entry { id, copies: old.copies, done: old.done, note: old.note, runs: old.runs, hold: old.hold, ..fresh }; }
        self.queue.touch_now();
        Ok(())
    }

    /// Start next was pressed.
    pub(super) fn queue_start_next(&mut self, p: Pressed, s: &Snap) {
        let mut q = std::mem::take(&mut self.queue);
        let r = q.start_next(&mut Launcher { a: self, s }, p);
        // Anything added meanwhile (nothing should be) is kept.
        let extra = std::mem::take(&mut self.queue);
        self.queue = q;
        self.queue.est_rx.extend(extra.est_rx);
        if let Err(e) = r { self.message = Some(e); }
    }

    /// START BURNING (or RUN THIS FILE) was pressed.
    pub(super) fn queue_went(&mut self, s: &Snap) { self.queue.went(s.burns_done, Instant::now()); }

    /// Every frame: the queue follows its job, and is saved when it changed.
    pub(super) fn queue_tick(&mut self, s: &Snap) {
        let on = self.laser.is_some();
        let o = Seen { making: self.working.is_some(), asking: self.ready.is_some() || self.run_g.is_some(), stopped: on && s.stopped, connected: on && s.connected, busy: on && s.busy, job: on && s.job.is_some(), burns_done: s.burns_done, now: Instant::now(), why: self.message.clone() };
        self.queue.tick(&o);
        if self.queue.save_due(o.now) { panels::save_json(FILE, &self.queue); }
    }

    /// Laser Tools > Job Queue.
    pub(super) fn queue_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.win_queue { return; }
        let mut open = true;
        egui::Window::new("Job Queue").fits(ctx, super::feel::title_id("Job Queue")).open(&mut open).default_width(440.0).default_height(520.0).vscroll(true).show(ctx, |ui| self.queue_panel(ui, s));
        if !open { self.win_queue = false; }
    }

    /// What the Job Queue window shows.
    pub(super) fn queue_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let mut ask: Option<Ask> = None;
        let mut press: Option<Pressed> = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Add current design").on_hover_text("Adds a frozen copy of the design on screen, with the Laser panel's settings now. Later changes to the design do not change it.").clicked() { ask = Some(Ask::AddCurrent); }
            if ui.button("Add file...").on_hover_text("Adds a saved project (.bcraft) or a G-code file. It is read now and kept as it is.").clicked() { ask = Some(Ask::AddFile); }
            if self.queue.entries.iter().any(Entry::finished) && ui.button("Clear finished").on_hover_text("Removes the jobs whose copies are all done").clicked() { ask = Some(Ask::ClearFinished); }
        });
        let (left, unknown) = self.queue.time_left();
        if !self.queue.entries.is_empty() {
            ui.label(format!("{} job(s), {} copy(ies) left, about {} to burn{} (all copies: {})", self.queue.entries.len(), self.queue.copies_left(), crate::jobsim::clock(left), if unknown > 0 { format!(" + {unknown} not worked out yet") } else { String::new() }, crate::jobsim::clock(self.queue.time_all())))
                .on_hover_text("Burning time only, from the moves and speeds (corrected by your finished jobs). Changing material between jobs is not counted.");
        }
        ui.add_space(4.0);
        self.queue_status(ui, s, &mut ask, &mut press);
        ui.add_space(4.0);
        let phase = self.queue.phase();
        let next = self.queue.next().map(|e| e.id);
        let n = self.queue.entries.len();
        let mut changed = false;
        for k in 0..n {
            let busy = phase.id() == Some(self.queue.entries[k].id);
            let estimating = self.queue.estimating(self.queue.entries[k].id);
            let e = &mut self.queue.entries[k];
            let id = e.id;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}. {}", k + 1, e.name)).strong());
                    let (t, c) = if busy { (match phase { Phase::Making(_) => "Getting ready", Phase::Asking(_) => "Start window open", _ => "Burning now" }, icons::ACCENT) }
                        else if e.finished() { ("Done", Color32::from_rgb(60, 170, 80)) }
                        else if e.hold { (if e.runs.last().is_some_and(|r| r.outcome == Outcome::Stopped) { "Stopped: held" } else { "Failed: held" }, RED) }
                        else if next == Some(id) { ("Next", icons::ACCENT) }
                        else { ("Waiting", ui.visuals().weak_text_color()) };
                    ui.label(RichText::new(t).color(c).strong());
                });
                ui.horizontal(|ui| {
                    ui.label("Copies");
                    let mut c = e.copies;
                    if crate::ui::feel::num(ui, egui::DragValue::new(&mut c).range(1..=MAX_COPIES)).on_hover_text("How many times to burn it. Each copy is started on its own with Start next.").changed() { e.copies = c; changed = true; }
                    ui.label(format!("done {}", e.done));
                    let each = if estimating { "working out the time...".to_string() } else { e.est.map_or("time not known".into(), |t| format!("about {} each, {} left", crate::jobsim::clock(t), crate::jobsim::clock(t * e.left() as f64))) };
                    ui.weak(each);
                });
                if ui.add(egui::TextEdit::singleline(&mut e.note).hint_text("Note before it starts, e.g. change to 3 mm plywood").desired_width(f32::INFINITY).char_limit(MAX_NOTE))
                    .on_hover_text("Shown with Start next and in the Start window, so whoever is at the laser sees it before this job starts.").changed() { changed = true; }
                let kind = match (&e.what, &e.source) { (What::Gcode { .. }, _) => "G-code file", (_, Some(_)) => "project file", _ => "design on screen" };
                ui.weak(format!("Frozen copy of the {kind}, taken {}", e.frozen_at)).on_hover_text(format!("{}This entry burns exactly what it held when it was added: later changes are not in it. Refresh takes a new copy.", e.source.as_ref().map(|p| format!("From {}\n", p.display())).unwrap_or_default()));
                egui::CollapsingHeader::new("What it burns, and its history").id_salt(("queue-entry", id)).show(ui, |ui| {
                    for l in &e.summary { ui.label(l); }
                    for r in &e.runs { ui.weak(format!("{}  {} after {}{}", r.at, match r.outcome { Outcome::Done => "Done", Outcome::Stopped => "STOPPED", Outcome::Failed => "Failed" }, crate::jobsim::clock(r.took), if r.why.is_empty() { String::new() } else { format!(": {}", r.why) })); }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(k > 0, egui::Button::new("Up").small()).on_hover_text("Burn it earlier").clicked() { ask = Some(Ask::Up(id)); }
                    if ui.add_enabled(k + 1 < n, egui::Button::new("Down").small()).on_hover_text("Burn it later").clicked() { ask = Some(Ask::Down(id)); }
                    let refresh = if e.source.is_some() { "Read the file again" } else { "Refresh from current design" };
                    if ui.add_enabled(!busy, egui::Button::new(refresh).small()).on_hover_text("Replaces the frozen copy with a new one taken now. Copies, note and history stay.").on_disabled_hover_text("Not while it is being started or burned").clicked() { ask = Some(Ask::Refresh(id)); }
                    if ui.add_enabled(!busy, egui::Button::new("Remove").small()).on_disabled_hover_text("Not while it is being started or burned").clicked() { ask = Some(Ask::Remove(id)); }
                    if e.hold && !busy {
                        if ui.small_button("Try again").on_hover_text("Offer it again with Start next. It burns from the start: check the material first, so nothing is burned twice.").clicked() { ask = Some(Ask::Again(id)); }
                        if ui.small_button("Mark as done").on_hover_text("Count this copy as done, for example after Continue the stopped burn (Laser panel) finished it").clicked() { ask = Some(Ask::MarkDone(id)); }
                    }
                });
            });
        }
        if changed { self.queue.touch(); }
        if self.queue.entries.is_empty() { ui.weak("The queue is empty. Add the design on screen, or a saved project or G-code file. Each job waits for you to press Start next."); }
        // F1 anywhere over the panel opens the queue's help.
        if ui.ui_contains_pointer() { self.hovered = Some(Act::JobQueue); }
        match ask {
            Some(Ask::AddCurrent) => self.queue_add_current(s),
            Some(Ask::AddFile) => self.browse(Do::QueueAdd, None),
            Some(Ask::Up(id)) => self.queue.move_by(id, -1),
            Some(Ask::Down(id)) => self.queue.move_by(id, 1),
            Some(Ask::Remove(id)) => { self.queue.remove(id); }
            Some(Ask::Refresh(id)) => if let Err(e) = self.queue_refresh(id, s) { self.message = Some(e); },
            Some(Ask::Again(id)) => self.queue.try_again(id),
            Some(Ask::MarkDone(id)) => self.queue.mark_done(id),
            Some(Ask::ClearFinished) => self.queue.clear_finished(),
            Some(Ask::Resume) => self.queue.resume(),
            None => {}
        }
        if let Some(p) = press { self.queue_start_next(p, s); }
    }

    /// The box at the top of the panel: paused by STOP, what is happening now, or the next job with Start next.
    fn queue_status(&mut self, ui: &mut egui::Ui, s: &Snap, ask: &mut Option<Ask>, press: &mut Option<Pressed>) {
        let boxed = |ui: &mut egui::Ui, c: Color32, f: &mut dyn FnMut(&mut egui::Ui)| { egui::Frame::new().fill(c.gamma_multiply(0.15)).stroke(Stroke::new(2.0, c)).corner_radius(CornerRadius::same(6)).inner_margin(8.0).show(ui, |ui| { ui.set_min_width(ui.available_width()); f(ui); }); };
        if self.queue.paused {
            boxed(ui, RED, &mut |ui| {
                ui.label(RichText::new("QUEUE PAUSED: STOP was pressed").strong().size(15.0).color(RED));
                ui.label("Nothing more starts until you say so. A job stopped part way is held in the list: finish it with Continue the stopped burn (Laser panel), then Mark as done; or Try again to burn it from the start.");
                if ui.button(RichText::new("Resume the queue").strong()).on_hover_text("Lets Start next be used again. It does not start anything.").clicked() { *ask = Some(Ask::Resume); }
            });
            ui.add_space(4.0);
        }
        let name = |q: &Queue, id: u64| q.find(id).map(|e| format!("{} (copy {} of {})", e.name, e.done + 1, e.copies)).unwrap_or_default();
        match self.queue.phase() {
            Phase::Making(id) => { ui.horizontal(|ui| { ui.spinner(); ui.label(format!("Making and checking {}, as Start does...", name(&self.queue, id))); }); }
            Phase::Asking(id) => { ui.label(RichText::new(format!("{}: the Start window is open. Tick the checks there, then press START BURNING.", name(&self.queue, id))).strong()); }
            Phase::Burning { id, .. } => { ui.label(RichText::new(format!("Burning {}.", name(&self.queue, id))).strong()); ui.label("When it finishes, the queue shows the next job and waits for you."); }
            Phase::Idle => {
                let Some(e) = self.queue.next().cloned() else {
                    if !self.queue.entries.is_empty() { ui.label(RichText::new(if self.queue.entries.iter().all(Entry::finished) { "Every job in the queue is done." } else { "Nothing to start: the jobs left are held (see Try again)." }).strong()); }
                    return;
                };
                let why = if self.queue.paused { Some("The queue is paused after STOP. Press Resume the queue first.".to_string()) } else { self.queue_why_not(&e, s) };
                boxed(ui, icons::ACCENT, &mut |ui| {
                    ui.label(RichText::new(format!("Next: {} (copy {} of {})", e.name, e.done + 1, e.copies)).strong().size(15.0));
                    if !e.note.trim().is_empty() { ui.label(RichText::new(format!("Before you start: {}", e.note.trim())).strong().size(15.0).color(Color32::from_rgb(230, 150, 20))); }
                    if let Some(t) = e.est { ui.weak(format!("About {}", crate::jobsim::clock(t))); }
                    let r = ui.add_enabled(why.is_none(), egui::Button::new(RichText::new("Start next").strong().size(16.0).color(Color32::WHITE)).fill(Color32::from_rgb(40, 140, 60)).min_size(Vec2::new(170.0, 32.0)))
                        .on_hover_text("Makes and checks this job exactly as Start does, then shows the Start window. Nothing burns until you tick the checks and press START BURNING there. The queue never starts a job by itself.")
                        .on_disabled_hover_text(why.clone().unwrap_or_default());
                    if let Some(p) = Pressed::from_click(&r) { *press = Some(p); }
                    if let Some(w) = &why { ui.label(RichText::new(w).color(Color32::from_rgb(196, 120, 0))); }
                });
            }
        }
    }
}
