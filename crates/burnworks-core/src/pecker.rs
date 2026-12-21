//! LaserPecker engravers: EXPERIMENTAL, and not yet tried on a real LaserPecker.
//!
//! What BurnWorks can do with each model:
//! - LX1 (a gantry diode laser, USB cable): speaks GRBL-style G-code, so the GRBL link (grbl.rs) does the talking
//!   and STOP, and `PeckerLink` sits on top of it. Its profile values below are UNVERIFIED (from the maker's
//!   published descriptions, not measured), so until the owner has checked them on a real LX1 and set
//!   `Profile::verified`, BurnWorks never turns its laser on: moves with the laser off and framing (outline
//!   preview at 0% power) only.
//! - LP1: Bluetooth only, driven by the maker's phone app. Not possible.
//! - LP2, LP3, LP4: galvo (mirror-steered) engravers that use the maker's own command language over USB and
//!   Bluetooth, not G-code. BurnWorks does not know that language, and a guessed command could fire the laser,
//!   so they are refused. (Bluetooth would also need an outside library, and this crate has none.)
//!
//! Safety, on top of everything the GRBL link already does (gate, power cap, ready checks, STOP):
//! - STOP goes straight to the GRBL link's STOP, never checked, never queued.
//! - Nothing turns the laser on unless the profile is verified, the laser has reported its bed size, top speed and
//!   100% value, and they match the profile.
//! - A laser that says it is another LaserPecker, or one BurnWorks does not know, is refused completely.

use crate::checker::CheckedJob;
use crate::controller::{Controller, Status};
use crate::gate::{words, Refusal};
use crate::grbl::{Event, Firmware, State};
use crate::resume::{Fit, Stopped};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model { Lp1, Lp2, Lp3, Lp4, Lx1 }

/// How a model is connected and what language it speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// USB serial with GRBL-style G-code: the GRBL link with a LaserPecker profile.
    GrblUsb,
    /// USB (and Bluetooth) with the maker's own command language: not supported.
    OwnLanguage,
    /// Bluetooth only: not supported.
    BluetoothOnly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub model: Model,
    pub name: &'static str,
    pub connection: Connection,
    /// Expected bed size in mm (X, Y). The laser's own $130/$131 decide; these only cross-check them.
    pub bed: Option<(f64, f64)>,
    /// Expected top speed in mm/min ($110). Cross-check and the practice laser only.
    pub max_speed: Option<f64>,
    /// Expected S value for 100% power ($30). Cross-check only: jobs always use what the laser reports.
    pub max_s: Option<f64>,
    pub baud: u32,
    /// Checked on a real laser by the owner. While false the laser is never turned on.
    pub verified: bool,
    /// Built-in safety the laser reports (shown to the owner).
    pub safety: &'static str,
    /// Why BurnWorks cannot control it (models that are not supported).
    pub why: &'static str,
}

/// UNVERIFIED: the LX1's work area in mm, from the maker's description; not measured on a real LX1.
pub const LX1_BED_MM: (f64, f64) = (400.0, 400.0);
/// UNVERIFIED: the LX1's top speed in mm/min ($110).
pub const LX1_MAX_SPEED_MM_MIN: f64 = 20_000.0;
/// UNVERIFIED: the S value the LX1 uses for 100% power ($30). GRBL's usual 1000.
pub const LX1_MAX_S: f64 = 1000.0;
/// UNVERIFIED: the LX1's USB serial speed.
pub const LX1_BAUD: u32 = 115_200;
/// Set to true only after the owner has checked the LX1 profile on a real LX1 (bed size, 100% value, STOP).
pub const LX1_VERIFIED: bool = false;
/// How far the laser's reported bed size and top speed may differ from the profile (a few % for margins).
pub const MATCH_TOLERANCE: f64 = 0.03;

const OWN_LANGUAGE: &str = "it is a galvo (mirror-steered) engraver that uses the maker's own command language over USB and Bluetooth, not G-code. BurnWorks does not know that language, and a guessed command could fire the laser, so it is not supported. Use the maker's own app for it.";

pub const PROFILES: [Profile; 5] = [
    Profile { model: Model::Lp1, name: "LaserPecker LP1", connection: Connection::BluetoothOnly, bed: None, max_speed: None, max_s: None, baud: 0, verified: false, safety: "", why: "it is controlled by Bluetooth from the maker's phone app only. BurnWorks talks to lasers by USB cable or network and does not speak its Bluetooth language, so it cannot control it. Use the maker's app for it." },
    Profile { model: Model::Lp2, name: "LaserPecker LP2", connection: Connection::OwnLanguage, bed: None, max_speed: None, max_s: None, baud: 0, verified: false, safety: "", why: OWN_LANGUAGE },
    Profile { model: Model::Lp3, name: "LaserPecker LP3", connection: Connection::OwnLanguage, bed: None, max_speed: None, max_s: None, baud: 0, verified: false, safety: "", why: OWN_LANGUAGE },
    Profile { model: Model::Lp4, name: "LaserPecker LP4", connection: Connection::OwnLanguage, bed: None, max_speed: None, max_s: None, baud: 0, verified: false, safety: "", why: OWN_LANGUAGE },
    Profile { model: Model::Lx1, name: "LaserPecker LX1", connection: Connection::GrblUsb, bed: Some(LX1_BED_MM), max_speed: Some(LX1_MAX_SPEED_MM_MIN), max_s: Some(LX1_MAX_S), baud: LX1_BAUD, verified: LX1_VERIFIED, safety: "If its controller reports an open safety switch (GRBL's Door state), BurnWorks shows it and the laser pauses itself.", why: "" },
];

pub fn profile(m: Model) -> Profile { *PROFILES.iter().find(|p| p.model == m).expect("every model has a profile") }

/// What a piece of text (a USB device name, a start-up line, the `$I` answer) says about a LaserPecker.
#[derive(Clone, Debug, PartialEq)]
pub enum Ident {
    Model(Model),
    /// A LaserPecker BurnWorks does not know (its words, for the message).
    Unknown(String),
}

/// Recognises a LaserPecker from text it sends or its USB name. None: the text does not name a LaserPecker.
/// The exact wording real LaserPeckers use is UNVERIFIED, so this looks for the maker's name and a model.
pub fn identify(text: &str) -> Option<Ident> {
    let flat: String = text.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    let at = flat.find("laserpecker")?;
    let after = &flat[at + "laserpecker".len()..];
    // "LaserPecker 2" is the LP2; "LaserPecker LX1", "LaserPecker LP4 Pro"...
    let token = |word: &str| -> Option<char> {
        let mut rest = flat.as_str();
        while let Some(i) = rest.find(word) {
            let tail = &rest[i + word.len()..];
            let mut d = tail.chars();
            if let Some(c) = d.next().filter(|c| c.is_ascii_digit()) { if !d.next().is_some_and(|n| n.is_ascii_digit()) { return Some(c); } }
            rest = tail;
        }
        None
    };
    let model = |series: &str, c: char| match (series, c) { ("lx", '1') => Some(Model::Lx1), ("lp", '1') => Some(Model::Lp1), ("lp", '2') => Some(Model::Lp2), ("lp", '3') => Some(Model::Lp3), ("lp", '4') => Some(Model::Lp4), _ => None };
    let named = token("lx").map(|c| ("lx", c)).or_else(|| token("lp").map(|c| ("lp", c)))
        .or_else(|| { let mut d = after.chars(); d.next().filter(|c| c.is_ascii_digit()).filter(|_| !d.next().is_some_and(|n| n.is_ascii_digit())).map(|c| ("lp", c)) });
    Some(match named.and_then(|(s, c)| model(s, c)) { Some(m) => Ident::Model(m), None => Ident::Unknown(text.trim().to_string()) })
}

/// For Find my laser: what to do with a USB device whose name says LaserPecker. None: not a LaserPecker.
pub fn port_note(usb_name: &str) -> Option<String> {
    Some(match identify(usb_name)? {
        Ident::Model(m) => { let p = profile(m); if p.connection == Connection::GrblUsb { format!("{}: connect it with LaserPecker (experimental) in the Laser panel.", p.name) } else { format!("{}: not supported: {}", p.name, p.why) } }
        Ident::Unknown(_) => "A LaserPecker BurnWorks does not know: not supported.".into(),
    })
}

/// Why a model cannot be connected at all. None: it can (experimentally).
pub fn not_possible(m: Model) -> Option<String> {
    let p = profile(m);
    (p.connection != Connection::GrblUsb).then(|| format!("The {} cannot be used with BurnWorks: {}", p.name, p.why))
}

/// Percent power (0 to 100) to the S value for a laser whose 100% is `max_s`. Never above 100%.
pub fn s_for_percent(percent: f64, max_s: f64) -> f64 { if !(percent.is_finite() && max_s.is_finite()) || percent <= 0.0 || max_s <= 0.0 { 0.0 } else { percent.min(100.0) / 100.0 * max_s } }

/// The practice LaserPecker: BurnWorks's pretend GRBL laser with the model's bed size, top speed and 100% value,
/// running at real speed.
pub fn practice(m: Model) -> Option<crate::sim::SimLaser> {
    let p = profile(m);
    let (bed, speed, s) = (p.bed?, p.max_speed?, p.max_s?);
    Some(crate::sim::SimLaser::realtime().with_setting(30, s).with_setting(110, speed).with_setting(111, speed).with_setting(130, bed.0).with_setting(131, bed.1))
}

/// Whether the beam is commanded on, followed line by line (M3/M4 with S above 0).
#[derive(Clone, Copy, Debug, Default)]
struct Beam { on: bool, s: f64 }
impl Beam {
    /// The state after `line`. Lines that cannot be read are left to the gate (which refuses them).
    fn after(mut self, line: &str) -> Beam {
        let t = line.trim();
        if t.starts_with('$') { return self; }
        for (l, v) in words(t).unwrap_or_default() {
            match l { 'M' if v == 3.0 || v == 4.0 => self.on = true, 'M' if v == 5.0 || v == 2.0 || v == 30.0 => self.on = false, 'S' => self.s = v, _ => {} }
        }
        self
    }
    fn fires(&self) -> bool { self.on && self.s > 0.0 }
}

/// An LX1 (or later G-code LaserPecker) on the GRBL link, with the profile's checks on top.
pub struct PeckerLink<C: Controller> {
    inner: C,
    profile: Profile,
    beam: Beam,
    /// Set when the laser said it is another or an unknown LaserPecker: nothing more is sent.
    refused: Option<String>,
    /// The model the laser itself named, if it did.
    said: Option<Model>,
    events: Vec<Event>,
    door: bool,
}

impl<C: Controller> PeckerLink<C> {
    /// Err: the model cannot be controlled at all (with why).
    pub fn new(inner: C, m: Model) -> Result<Self, String> {
        if let Some(why) = not_possible(m) { return Err(why); }
        let profile = profile(m);
        let mut events = vec![Event::Line(format!("{} (EXPERIMENTAL). Expected bed {} mm, 100% = S{}.", profile.name, profile.bed.map(|b| format!("{} x {}", b.0, b.1)).unwrap_or_else(|| "not known".into()), profile.max_s.unwrap_or(0.0)))];
        if !profile.verified { events.push(Event::Line(format!("{}: not yet checked on a real laser, so BurnWorks keeps its laser OFF: moving and framing only.", profile.name))); }
        if !profile.safety.is_empty() { events.push(Event::Line(format!("Safety: {}", profile.safety))); }
        Ok(PeckerLink { inner, profile, beam: Beam::default(), refused: None, said: None, events, door: false })
    }
    pub fn profile(&self) -> &Profile { &self.profile }
    /// The model the laser named itself, if it did.
    pub fn said(&self) -> Option<Model> { self.said }
    #[cfg(test)]
    fn assume_verified(&mut self) { self.profile.verified = true; }

    /// Something to say why nothing at all may be sent. None: sending is fine.
    fn blocked(&self) -> Result<(), Refusal> {
        if let Some(r) = &self.refused { return Err(Refusal::Unsupported(r.clone())); }
        match self.inner.status().firmware {
            Firmware::Marlin(_) | Firmware::Ruida(_) => Err(Refusal::Unsupported(format!("this laser does not answer like a {} (it runs {})", self.profile.name, self.inner.status().firmware.name()))),
            _ => Ok(()),
        }
    }

    /// The laser may be turned on: the profile is verified, and the laser reported bed size, top speed and 100% value
    /// matching the profile.
    pub fn may_fire(&self) -> Result<(), String> {
        let p = &self.profile;
        if !p.verified { return Err(format!("the {} profile has not been checked on a real laser yet, so the laser stays off (moving and framing only)", p.name)); }
        let st = self.inner.status();
        let get = |k: u32| st.settings.get(&k).copied();
        let (Some(w), Some(h), Some(v), Some(s)) = (get(130), get(131), get(110), get(30)) else { return Err("the laser has not reported its bed size, top speed and 100% value yet".into()) };
        let near = |a: f64, b: f64| (a - b).abs() <= b.abs() * MATCH_TOLERANCE;
        if let Some((bw, bh)) = p.bed { if !(near(w, bw) && near(h, bh)) { return Err(format!("the laser reports a {w} x {h} mm bed, but a {} has {bw} x {bh} mm: is this the right model?", p.name)); } }
        if let Some(ms) = p.max_s { if (s - ms).abs() > 1e-9 { return Err(format!("the laser's 100% value is S{s}, but a {} uses S{ms}", p.name)); } }
        if let Some(mv) = p.max_speed { if v > mv * (1.0 + MATCH_TOLERANCE) { return Err(format!("the laser's top speed is {v} mm/min, above the {} profile's {mv}", p.name)); } }
        Ok(())
    }

    /// Refuses lines that would turn the laser on while it may not fire. Returns the beam state after them.
    fn check_lines<'a>(&self, lines: impl IntoIterator<Item = &'a str>) -> Result<Beam, Refusal> {
        let mut b = self.beam;
        let firing_ok = self.may_fire();
        for l in lines {
            b = b.after(l);
            if b.fires() { if let Err(why) = &firing_ok { return Err(Refusal::Unsupported(format!("laser on ({}) is blocked: {why}", l.trim()))); } }
        }
        Ok(b)
    }
}

impl<C: Controller> Controller for PeckerLink<C> {
    /// Straight to the GRBL link's STOP: never checked, never waits.
    fn stop(&mut self) { self.inner.stop(); self.beam = Beam::default(); }
    fn clear_stop(&mut self) { self.inner.clear_stop() }
    fn home_here(&mut self) -> Result<(), Refusal> { self.blocked()?; self.inner.home_here() }
    fn send(&mut self, line: &str) -> Result<(), Refusal> {
        self.blocked()?;
        let b = self.check_lines([line])?;
        self.inner.send(line)?;
        self.beam = b;
        Ok(())
    }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.blocked()?;
        let b = self.check_lines(start.lines().chain(job.gcode().lines()).chain(end.lines()))?;
        self.inner.start_job_with(job, start, end)?;
        self.beam = b;
        Ok(())
    }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.blocked()?;
        let b = self.check_lines(file.iter().map(String::as_str))?;
        self.inner.start_stream(file)?;
        self.beam = b;
        Ok(())
    }
    fn start_continue(&mut self, fit: Option<&Fit>) -> Result<(), Refusal> {
        self.blocked()?;
        self.may_fire().map_err(|why| Refusal::Unsupported(format!("continuing a burn is blocked: {why}")))?;
        self.inner.start_continue(fit)
    }
    fn dot(&mut self, x: f64, y: f64, s: f64) -> Result<(), Refusal> {
        self.blocked()?;
        self.may_fire().map_err(|why| Refusal::Unsupported(format!("the Align dot is blocked: {why}")))?;
        self.inner.dot(x, y, s)
    }
    fn dot_off(&mut self) { self.inner.dot_off() }
    fn pause(&mut self) { self.inner.pause() }
    fn resume(&mut self) { self.inner.resume() }
    fn cancel_jog(&mut self) { self.inner.cancel_jog() }
    fn adjust(&mut self, a: crate::grbl::Adjust) -> Result<(), crate::gate::Refusal> { self.inner.adjust(a) }
    fn ask_status(&mut self) { self.inner.ask_status() }
    fn poll(&mut self) {
        self.inner.poll();
        let door = self.inner.status().state == Some(State::Door);
        if door && !self.door { self.events.push(Event::Line(format!("{}: its safety switch is open (Door). The laser holds until it is closed.", self.profile.name))); }
        self.door = door;
    }
    fn take_events(&mut self) -> Vec<Event> {
        let mut out = std::mem::take(&mut self.events);
        for e in self.inner.take_events() {
            if let Event::Line(l) = &e {
                match identify(l) {
                    Some(Ident::Model(m)) if m == self.profile.model => { if self.said.is_none() { out.push(Event::Line(format!("The laser says it is a {}.", self.profile.name))); } self.said = Some(m); }
                    Some(other) if self.refused.is_none() => {
                        let what = match other { Ident::Model(m) => profile(m).name.to_string(), Ident::Unknown(t) => format!("a LaserPecker BurnWorks does not know (\"{t}\")") };
                        let r = format!("this laser says it is {what}, not a {}; nothing more is sent to it", self.profile.name);
                        // Whatever it was doing stops now: it is not the laser the profile was made for.
                        self.inner.stop();
                        out.push(Event::Line(format!("NOT SUPPORTED: {r}. Disconnect, and choose the right model.")));
                        self.refused = Some(r);
                    }
                    _ => {}
                }
            }
            out.push(e);
        }
        out
    }
    fn status(&self) -> Status { self.inner.status() }
    fn stopped_job(&self) -> Option<&Stopped> { self.inner.stopped_job() }
    fn forget_stopped_job(&mut self) { self.inner.forget_stopped_job() }
    fn saves(&self) -> u64 { self.inner.saves() }
    /// A LaserPecker stays on this link: it never switches to another language.
    fn hand_over(&mut self) -> Option<Box<dyn Controller>> { None }
}
