//! Galvo lasers (fiber, UV and CO2 galvo heads) on the common USB "LMC" marking boards (the BJJCZ board family
//! most fiber lasers ship with, often sold with EZCAD): EXPERIMENTAL.
//!
//! Written from the publicly described command-list format only, and tested against the pretend board below
//! (`GalvoSim`), never against a real one.
//!
//! How the board is spoken to (what this file assumes):
//! - USB vendor 0x9588, product 0x9899. Bulk OUT endpoint 0x02 takes both single commands and list packets; bulk IN
//!   endpoint 0x88 answers each single command with 8 bytes.
//! - A single command is 12 bytes: six little-endian 16-bit words, the operation first, then five parameters. The
//!   answer is four 16-bit words; the last one holds status bits.
//! - A job is a list of commands of the same 12-byte shape, sent in packets of 256 (3072 bytes). The last packet is
//!   filled up with list-end commands. The board runs the list after Execute List, and takes more packets while
//!   its status says it has room.
//! - Positions are 16-bit galvo units: 0x8000 is the middle of the lens field, 0 and 0xFFFF its edges. The field
//!   size of the lens (for example 110 x 110 mm) turns millimetres into galvo units; the correction settings
//!   (scale, offset, rotation, keystone, swap and mirror) are applied on top.
//!
//! What is NOT confirmed on a real board, and how this file deals with it (see `UNVERIFIED`):
//! - The operation numbers of everything that fires the laser (mark moves, power, frequency, pulse width, enabling
//!   the laser) and the scale of their values. Until the owner has checked them on real hardware and set
//!   `FIRING_CONFIRMED_ON_HARDWARE`, BurnWorks refuses every job that would turn the laser on: a real board only
//!   ever gets red-light (aiming) traces, the laser is disabled when connecting and never enabled. Only the pretend
//!   board (the practice laser and the tests) runs burning jobs.
//! - The order of X and Y in move commands, and which way each axis runs: the correction page has Swap X/Y and
//!   Mirror X / Mirror Y, and the red-light trace shows at once which is right.
//! - The status bits (`STATUS_READY`, `STATUS_BUSY`). A job only counts as finished when its status was seen busy (or
//!   its own estimated time has passed) and then two fresh answers, `idle_gap` apart, say it is not busy.
//! - The red-light port bit (`PORT_RED_LIGHT`).
//!
//! STOP from a computer is a convenience, never the safety system: the laser's own emergency stop button, key switch
//! and enclosure are what make it safe.

use crate::checker::CheckedJob;
use crate::controller::{Controller, Status};
use crate::gate::{words, Gate, Refusal};
use crate::grbl::{Event, Firmware, State};
use crate::resume::{Fit, Stopped};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------------------------------
// The board and its format

/// The USB ids of the boards BurnWorks talks to. Any other board is refused.
pub const VENDOR_ID: u16 = 0x9588;
pub const PRODUCT_ID: u16 = 0x9899;
/// Bulk endpoints: commands and list packets go out on `EP_OUT`, answers come back on `EP_IN`.
pub const EP_OUT: u8 = 0x02;
pub const EP_IN: u8 = 0x88;
pub const COMMAND_BYTES: usize = 12;
pub const REPLY_BYTES: usize = 8;
pub const PACKET_COMMANDS: usize = 256;
pub const PACKET_BYTES: usize = PACKET_COMMANDS * COMMAND_BYTES;
/// Galvo units: 0x8000 is the middle of the field, the field spans 65536 units.
pub const GALVO_CENTRE: f64 = 32768.0;
pub const GALVO_SPAN: f64 = 65536.0;

/// Set to true ONLY after the owner has checked, on the real galvo laser, every value marked "UNVERIFIED" below
/// (see `UNVERIFIED`). While false, a real board is only ever sent red-light traces: jobs that would turn the laser
/// on are refused before anything is sent.
pub const FIRING_CONFIRMED_ON_HARDWARE: bool = false;

// Single commands (12 bytes, answered with 8).
/// UNVERIFIED. Turns the laser source's enable off (sent when connecting, after every job and on STOP).
pub const OP_DISABLE_LASER: u16 = 0x0002;
/// UNVERIFIED, FIRES. Never sent unless firing is allowed.
pub const OP_ENABLE_LASER: u16 = 0x0004;
pub const OP_EXECUTE_LIST: u16 = 0x0005;
pub const OP_GET_VERSION: u16 = 0x0007;
pub const OP_GET_SERIAL: u16 = 0x0009;
pub const OP_GET_LIST_STATUS: u16 = 0x000A;
/// UNVERIFIED. Laser signal off (sent on STOP and after every job).
pub const OP_LASER_SIGNAL_OFF: u16 = 0x000E;
/// UNVERIFIED, FIRES. BurnWorks never sends it; it is named so the tests can check that.
pub const OP_LASER_SIGNAL_ON: u16 = 0x000F;
pub const OP_RESET_LIST: u16 = 0x0011;
pub const OP_SET_END_OF_LIST: u16 = 0x0017;
pub const OP_STOP_EXECUTE: u16 = 0x001D;
pub const OP_STOP_LIST: u16 = 0x001E;
/// UNVERIFIED. Writes the board's output port (the red light is one bit of it).
pub const OP_WRITE_PORT: u16 = 0x001F;

// List commands (12 bytes each, in packets of 256).
pub const LIST_JUMP_TO: u16 = 0x8001;
/// Ends the list; also fills up the last packet.
pub const LIST_END: u16 = 0x8002;
/// UNVERIFIED, FIRES. A move with the laser on.
pub const LIST_MARK_TO: u16 = 0x8005;
pub const LIST_JUMP_SPEED: u16 = 0x8006;
/// UNVERIFIED (value scale): laser on and off delays.
pub const LIST_LASER_ON_DELAY: u16 = 0x8007;
pub const LIST_LASER_OFF_DELAY: u16 = 0x8008;
/// UNVERIFIED: pulse frequency for UV and CO2 sources (PWM).
pub const LIST_MARK_FREQUENCY: u16 = 0x800A;
/// UNVERIFIED, FIRES: power for UV and CO2 sources (PWM ratio).
pub const LIST_MARK_POWER: u16 = 0x800B;
/// UNVERIFIED (value scale): marking speed.
pub const LIST_MARK_SPEED: u16 = 0x800C;
pub const LIST_JUMP_DELAY: u16 = 0x800D;
pub const LIST_POLYGON_DELAY: u16 = 0x800F;
/// UNVERIFIED, FIRES: power for fiber sources (current).
pub const LIST_MARK_CURRENT: u16 = 0x8012;
/// UNVERIFIED: Q-switch period for fiber sources (sets the frequency).
pub const LIST_QSWITCH_PERIOD: u16 = 0x801B;
/// UNVERIFIED: pulse width for MOPA fiber sources.
pub const LIST_FIBER_PULSE_WIDTH: u16 = 0x8026;

/// UNVERIFIED: the answer word holding the status bits, and the bits themselves.
pub const STATUS_WORD: usize = 3;
pub const STATUS_READY: u16 = 0x0020;
pub const STATUS_BUSY: u16 = 0x0004;
/// UNVERIFIED: the output port bit that switches the red aiming light.
pub const PORT_RED_LIGHT: u16 = 0x0100;
/// UNVERIFIED: the power value meaning 100%.
pub const POWER_FULL: u16 = 0x0FFF;
/// UNVERIFIED: frequency and Q-switch period values are this divided by the frequency in kHz.
pub const FREQ_CLOCK_KHZ: f64 = 20_000.0;
/// UNVERIFIED: one unit of the laser on/off delays, and of the jump/polygon delays, in microseconds.
pub const LASER_DELAY_UNIT_US: f64 = 1.0;
pub const JUMP_DELAY_UNIT_US: f64 = 10.0;
/// UNVERIFIED: one unit of the MOPA pulse width, in nanoseconds.
pub const PULSE_UNIT_NS: f64 = 1.0;
/// UNVERIFIED: speeds are galvo units per `SPEED_UNIT_MS` milliseconds (mm/s x units per mm / 1000).
pub const SPEED_UNIT_MS: f64 = 1.0;

/// Everything above that has not been confirmed on a real board, for the settings page and the report.
pub const UNVERIFIED: &[&str] = &[
    "Enable laser (single command 0x0004) and disable laser (0x0002)",
    "Laser signal off (0x000E)",
    "Mark move (list 0x8005)",
    "Power: fiber current (list 0x8012), UV/CO2 PWM ratio (list 0x800B), 100% = 0x0FFF",
    "Frequency: fiber Q-switch period (list 0x801B), UV/CO2 frequency (list 0x800A), value = 20000 / kHz",
    "MOPA pulse width (list 0x8026), in ns",
    "Mark speed (list 0x800C) and jump speed (list 0x8006): galvo units per ms",
    "Laser on/off delays (list 0x8007/0x8008) in 1 us units; jump/polygon delays (0x800D/0x800F) in 10 us units",
    "Status bits: ready 0x0020, busy 0x0004, in answer word 3",
    "Red light: output port (0x001F) bit 0x0100",
    "Order of X and Y in move commands (use Swap X/Y if the red light is turned)",
];

/// BurnWorks's power scale on galvo lasers: S1000 is 100%.
pub const S_FULL: f64 = 1000.0;
/// Repeat marking: the most rounds one job can be marked.
pub const MAX_REPEAT: u32 = 1000;
/// The most commands one job's list may hold (repeat marking multiplies it).
pub const MAX_LIST_COMMANDS: usize = 4_000_000;

/// Six words to the 12 bytes that go over USB (little-endian).
pub fn encode(w: &[u16; 6]) -> [u8; COMMAND_BYTES] {
    let mut b = [0u8; COMMAND_BYTES];
    for (i, v) in w.iter().enumerate() { b[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes()); }
    b
}
pub fn decode(b: &[u8]) -> [u16; 6] { std::array::from_fn(|i| b.get(i * 2..i * 2 + 2).map_or(0, |p| u16::from_le_bytes([p[0], p[1]]))) }
pub fn decode_reply(b: &[u8; REPLY_BYTES]) -> [u16; 4] { std::array::from_fn(|i| u16::from_le_bytes([b[i * 2], b[i * 2 + 1]])) }
pub fn single(op: u16, p: &[u16]) -> [u16; 6] { let mut w = [0u16; 6]; w[0] = op; for (i, v) in p.iter().take(5).enumerate() { w[i + 1] = *v; } w }
/// List commands into 3072-byte packets; the last one is filled up with list-end commands.
pub fn packets(cmds: &[[u16; 6]]) -> Vec<Vec<u8>> {
    let mut out = vec![];
    for chunk in cmds.chunks(PACKET_COMMANDS) {
        let mut p = Vec::with_capacity(PACKET_BYTES);
        for c in chunk { p.extend(encode(c)); }
        while p.len() < PACKET_BYTES { p.extend(encode(&single(LIST_END, &[]))); }
        out.push(p);
    }
    out
}

/// Power value for a fraction of 100%: never above `POWER_FULL`; anything not above 0 (or not a number) is 0.
pub fn power_value(fraction: f64) -> u16 {
    if !(fraction > 0.0) { return 0; }
    ((fraction.min(1.0) * POWER_FULL as f64).floor() as u16).min(POWER_FULL)
}
/// Speed value for mm/s with this many galvo units per mm.
pub fn speed_value(mm_s: f64, units_per_mm: f64) -> u16 { (mm_s * units_per_mm / 1000.0 * SPEED_UNIT_MS).round().clamp(1.0, 65535.0) as u16 }
/// Back from a speed value to mm/s.
pub fn speed_mm_s(v: u16, units_per_mm: f64) -> f64 { v as f64 * 1000.0 / SPEED_UNIT_MS / units_per_mm }
pub fn freq_value(khz: f64) -> u16 { (FREQ_CLOCK_KHZ / khz.max(0.001)).round().clamp(1.0, 65535.0) as u16 }
pub fn laser_delay_value(us: f64) -> u16 { (us.max(0.0) / LASER_DELAY_UNIT_US).round().min(65535.0) as u16 }
pub fn jump_delay_value(us: f64) -> u16 { (us.max(0.0) / JUMP_DELAY_UNIT_US).round().min(65535.0) as u16 }
pub fn pulse_value(ns: f64) -> u16 { (ns / PULSE_UNIT_NS).round().clamp(1.0, 65535.0) as u16 }

// ---------------------------------------------------------------------------------------------------------------
// Lens field and correction

/// Small corrections for how the lens and mirrors really sit. Applied around the middle of the field, in this
/// order: scale, rotation, keystone, offset, mirror, swap.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    pub scale: [f64; 2],
    pub offset_mm: [f64; 2],
    pub rotate_deg: f64,
    /// Keystone: how much X grows towards the top (and Y towards the right), as a fraction at the field edge.
    pub keystone: [f64; 2],
    pub mirror: [bool; 2],
    pub swap_xy: bool,
    /// Marking on a round object lying in the field (a tumbler, a pen) without a rotary. None: flat work.
    pub cylinder: Option<Cylinder>,
}
impl Default for Correction {
    fn default() -> Self { Correction { scale: [1.0, 1.0], offset_mm: [0.0, 0.0], rotate_deg: 0.0, keystone: [0.0, 0.0], mirror: [false, false], swap_xy: false, cylinder: None } }
}

/// The furthest round a cylinder a mark may go from its top line, in degrees each way. Past this the surface is so
/// steep that the spot smears and falls far out of focus.
pub const CYLINDER_MAX_DEG: f64 = 60.0;

/// Cylinder correction: the design is laid around a cylinder lying in the field, as if wrapped onto it. Distances
/// across the cylinder in the design are measured along its surface, so text keeps its size instead of being
/// squeezed towards the sides. Applied before the lens correction, in design millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub diameter_mm: f64,
    /// true: the cylinder lies along Y (its top line runs up and down the field), so X is wrapped. false: along X.
    pub along_y: bool,
    /// Where its top line is, across the field, in mm from the field's edge (usually the middle).
    pub top_mm: f64,
}
impl Cylinder {
    pub fn radius(&self) -> f64 { self.diameter_mm / 2.0 }
    /// The furthest a design may reach from the top line, measured along the surface.
    pub fn reach_mm(&self) -> f64 { self.radius() * CYLINDER_MAX_DEG.to_radians() }
    /// How far below the top line the surface is at `d` mm (along the surface) from it: the focus drop.
    pub fn drop_mm(&self, d: f64) -> f64 { self.radius() * (1.0 - (d / self.radius()).cos()) }
    /// Along-the-surface position to flat field position. None: past the reach.
    pub fn flatten(&self, w: f64) -> Option<f64> {
        let d = w - self.top_mm;
        (d.abs() <= self.reach_mm() + 1e-9).then(|| self.top_mm + self.radius() * (d / self.radius()).sin())
    }
    /// Flat field position back to along-the-surface position.
    pub fn unflatten(&self, x: f64) -> f64 { self.top_mm + self.radius() * ((x - self.top_mm) / self.radius()).clamp(-1.0, 1.0).asin() }
    pub fn check(&self, field: f64) -> Result<(), String> {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        if !ok(self.diameter_mm, 5.0, 1000.0) { return Err(format!("a cylinder diameter of {} mm. How to fix it: measure the object and type a diameter from 5 to 1000 mm", self.diameter_mm)); }
        if !ok(self.top_mm, 0.0, field) { return Err("a cylinder top line outside the lens field. How to fix it: put the top line inside the field (usually the middle)".into()); }
        Ok(())
    }
}

/// Which kind of laser source: it decides the power and frequency commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source { #[default] Fiber, FiberMopa, Uv, Co2 }

/// The galvo laser's set-up, from the owner (the board does not report it).
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// The lens field size in mm (square). None: not set yet, and nothing can run.
    pub field_mm: Option<f64>,
    pub correction: Correction,
    pub source: Source,
    pub frequency_khz: f64,
    /// MOPA sources only.
    pub pulse_ns: f64,
    /// Travel (jump) speed, and the fastest marking speed allowed, in mm/s.
    pub travel_mm_s: f64,
    pub max_mark_mm_s: f64,
    pub laser_on_delay_us: f64,
    pub laser_off_delay_us: f64,
    pub jump_delay_us: f64,
    pub polygon_delay_us: f64,
    /// Repeat marking: the whole job is marked this many times in one go (1: once), for deeper marks without making
    /// the job again. Each round starts with a jump back to where the job began.
    pub repeat: u32,
}
impl Default for Setup {
    fn default() -> Self {
        Setup { field_mm: None, correction: Correction::default(), source: Source::Fiber, frequency_khz: 30.0, pulse_ns: 200.0, travel_mm_s: 3000.0, max_mark_mm_s: 5000.0, laser_on_delay_us: 100.0, laser_off_delay_us: 100.0, jump_delay_us: 200.0, polygon_delay_us: 100.0, repeat: 1 }
    }
}
impl Setup {
    /// Everything in a sensible range. Each problem says how to fix it.
    pub fn check(&self) -> Result<(), String> {
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        let Some(f) = self.field_mm else { return Err("the lens field size is not set. How to fix it: type your lens's field size (for example 110 for a 110 x 110 mm lens) in the galvo settings".into()) };
        if !ok(f, 10.0, 600.0) { return Err(format!("a field size of {f} mm is not believable. How to fix it: type a size from 10 to 600 mm")); }
        let c = &self.correction;
        if !(ok(c.scale[0], 0.8, 1.25) && ok(c.scale[1], 0.8, 1.25)) { return Err("a scale correction outside 0.8 to 1.25. How to fix it: measure a test square again".into()); }
        if !(ok(c.offset_mm[0], -f / 4.0, f / 4.0) && ok(c.offset_mm[1], -f / 4.0, f / 4.0)) { return Err("an offset larger than a quarter of the field. How to fix it: use a smaller offset".into()); }
        if !ok(c.rotate_deg, -45.0, 45.0) { return Err("a rotation outside -45 to 45 degrees. How to fix it: use Swap X/Y and Mirror for quarter turns".into()); }
        if !(ok(c.keystone[0], -0.2, 0.2) && ok(c.keystone[1], -0.2, 0.2)) { return Err("a keystone outside -0.2 to 0.2. How to fix it: use a smaller keystone".into()); }
        if !ok(self.frequency_khz, 1.0, 4000.0) { return Err("a frequency outside 1 to 4000 kHz. How to fix it: use your laser source's frequency".into()); }
        if !ok(self.pulse_ns, 1.0, 2000.0) { return Err("a pulse width outside 1 to 2000 ns".into()); }
        if !ok(self.travel_mm_s, 10.0, 20_000.0) || !ok(self.max_mark_mm_s, 10.0, 20_000.0) { return Err("a speed outside 10 to 20000 mm/s".into()); }
        for d in [self.laser_on_delay_us, self.laser_off_delay_us, self.jump_delay_us, self.polygon_delay_us] { if !ok(d, 0.0, 10_000.0) { return Err("a delay outside 0 to 10000 microseconds".into()); } }
        if let Some(cy) = &c.cylinder { cy.check(f)?; }
        if !(1..=MAX_REPEAT).contains(&self.repeat) { return Err(format!("a repeat count of {}. How to fix it: mark from 1 to {MAX_REPEAT} times", self.repeat)); }
        Ok(())
    }
    pub fn field(&self) -> Option<Field> { self.check().ok().map(|_| Field { size: self.field_mm.unwrap_or(0.0), c: self.correction.clone() }) }
}

/// Millimetres on the field (0,0 at one corner, field size at the other) to galvo units and back.
#[derive(Clone, Debug, PartialEq)]
pub struct Field { pub size: f64, pub c: Correction }
impl Field {
    pub fn new(size: f64, c: Correction) -> Field { Field { size, c } }
    pub fn units_per_mm(&self) -> f64 { GALVO_SPAN / self.size }
    /// Inside the field (with a hair of rounding room).
    pub fn contains(&self, x: f64, y: f64) -> bool { x.is_finite() && y.is_finite() && x >= -0.0005 && y >= -0.0005 && x <= self.size + 0.0005 && y <= self.size + 0.0005 }
    /// Corrected position in mm from the middle, before it becomes galvo units.
    fn corrected(&self, x: f64, y: f64) -> (f64, f64) {
        let h = self.size / 2.0;
        let (x, y) = self.flat(x, y).unwrap_or((x, y));
        let (u, v) = ((x - h) * self.c.scale[0], (y - h) * self.c.scale[1]);
        let (s, co) = self.c.rotate_deg.to_radians().sin_cos();
        let (u, v) = (u * co - v * s, u * s + v * co);
        let (u, v) = (u * (1.0 + self.c.keystone[0] * v / h), v * (1.0 + self.c.keystone[1] * u / h));
        let (mut u, mut v) = (u + self.c.offset_mm[0], v + self.c.offset_mm[1]);
        if self.c.mirror[0] { u = -u; }
        if self.c.mirror[1] { v = -v; }
        if self.c.swap_xy { (v, u) } else { (u, v) }
    }
    /// Cylinder correction: the design point (across distances measured along the surface) to where it lies on the
    /// flat field. None: past the cylinder's reach. Without a cylinder the point is unchanged.
    pub fn flat(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let Some(cy) = &self.c.cylinder else { return Some((x, y)) };
        if cy.along_y { Some((cy.flatten(x)?, y)) } else { Some((x, cy.flatten(y)?)) }
    }
    /// Galvo units for a point in mm. None: outside the field, past a cylinder's reach, or the correction pushes it
    /// past the galvo's reach.
    pub fn to_galvo(&self, x: f64, y: f64) -> Option<[u16; 2]> {
        if !self.contains(x, y) || self.flat(x, y).is_none() { return None; }
        let (u, v) = self.corrected(x, y);
        let k = self.units_per_mm();
        // The far edge of the field is 65536 units from the near one: it is put on the last unit (0.002 mm or less off).
        let g = |m: f64| { let r = (GALVO_CENTRE + m * k).round(); (0.0..=GALVO_SPAN).contains(&r).then_some(r.min(65535.0) as u16) };
        Some([g(u)?, g(v)?])
    }
    /// The point in mm for galvo units (undoes the correction; the keystone by a few rounds of refinement).
    pub fn to_mm(&self, g: [u16; 2]) -> (f64, f64) {
        let k = self.units_per_mm();
        let h = self.size / 2.0;
        let (a, b) = ((g[0] as f64 - GALVO_CENTRE) / k, (g[1] as f64 - GALVO_CENTRE) / k);
        let (mut u, mut v) = if self.c.swap_xy { (b, a) } else { (a, b) };
        if self.c.mirror[0] { u = -u; }
        if self.c.mirror[1] { v = -v; }
        let (ku, kv) = (u - self.c.offset_mm[0], v - self.c.offset_mm[1]);
        let (mut u, mut v) = (ku, kv);
        for _ in 0..50 { u = ku / (1.0 + self.c.keystone[0] * v / h); v = kv / (1.0 + self.c.keystone[1] * u / h); }
        let (s, co) = self.c.rotate_deg.to_radians().sin_cos();
        let (u, v) = (u * co + v * s, -u * s + v * co);
        let (x, y) = (u / self.c.scale[0] + h, v / self.c.scale[1] + h);
        match &self.c.cylinder { Some(cy) if cy.along_y => (cy.unflatten(x), y), Some(cy) => (x, cy.unflatten(y)), None => (x, y) }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Turning jobs into lists

/// How long list commands take on the board (the same rules for the pretend board and for BurnWorks's estimate).
#[derive(Clone, Debug, Default)]
pub struct Timing { pub pos: [u16; 2], jump_speed: u16, mark_speed: u16, on_delay: u16, off_delay: u16, jump_delay: u16, marking: bool }
impl Timing {
    /// Runs one list command: milliseconds it takes.
    pub fn step(&mut self, w: &[u16; 6]) -> f64 {
        let dist = |a: [u16; 2], b: [u16; 2]| ((a[0] as f64 - b[0] as f64).powi(2) + (a[1] as f64 - b[1] as f64).powi(2)).sqrt();
        match w[0] {
            LIST_JUMP_SPEED => { self.jump_speed = w[1]; 0.0 }
            LIST_MARK_SPEED => { self.mark_speed = w[1]; 0.0 }
            LIST_LASER_ON_DELAY => { self.on_delay = w[1]; 0.0 }
            LIST_LASER_OFF_DELAY => { self.off_delay = w[1]; 0.0 }
            LIST_JUMP_DELAY => { self.jump_delay = w[1]; 0.0 }
            LIST_JUMP_TO | LIST_MARK_TO => {
                let to = [w[1], w[2]];
                let d = dist(self.pos, to);
                self.pos = to;
                let mark = w[0] == LIST_MARK_TO;
                let us = |v: u16, unit: f64| v as f64 * unit / 1000.0;
                let mut t = d / (if mark { self.mark_speed } else { self.jump_speed }).max(1) as f64 * SPEED_UNIT_MS;
                if mark && !self.marking { t += us(self.on_delay, LASER_DELAY_UNIT_US); }
                if !mark { if self.marking { t += us(self.off_delay, LASER_DELAY_UNIT_US); } if d > 0.0 { t += us(self.jump_delay, JUMP_DELAY_UNIT_US); } }
                self.marking = mark;
                t
            }
            _ => 0.0,
        }
    }
}
/// Milliseconds a whole list takes, from galvo position `from`.
pub fn list_time(cmds: &[[u16; 6]], from: [u16; 2]) -> f64 { let mut t = Timing { pos: from, ..Default::default() }; cmds.iter().map(|w| t.step(w)).sum() }

fn no(why: impl Into<String>) -> Refusal { Refusal::Unsupported(why.into()) }
fn galvo_at(f: &Field, x: f64, y: f64) -> Result<[u16; 2], Refusal> {
    if let (Some(cy), true, None) = (&f.c.cylinder, f.contains(x, y), f.flat(x, y)) {
        return Err(no(format!("X{x:.3} Y{y:.3} is more than {:.1} mm round the cylinder from its top line ({CYLINDER_MAX_DEG:.0} degrees each way on a {:.1} mm cylinder), where the surface is too steep to mark well. How to fix it: keep the design nearer the top line, or turn the object and mark the rest as a second job", cy.reach_mm(), cy.diameter_mm)));
    }
    f.to_galvo(x, y).ok_or_else(|| no(format!("X{x:.3} Y{y:.3} is outside the galvo's field ({0:.0} x {0:.0} mm, or past it after the correction). How to fix it: move the design into the field", f.size)))
}
fn move_cmd(op: u16, from: [u16; 2], to: [u16; 2]) -> [u16; 6] {
    let d = ((from[0] as f64 - to[0] as f64).powi(2) + (from[1] as f64 - to[1] as f64).powi(2)).sqrt();
    single(op, &[to[0], to[1], 0, d.round().min(65535.0) as u16])
}

/// A list ready to send: its commands, whether any of them fires the laser, where it ends (mm) and how long it takes.
#[derive(Clone, Debug)]
pub struct JobList { pub cmds: Vec<[u16; 6]>, pub fires: bool, pub end: Option<[f64; 2]>, pub ms: f64 }

/// The settings every list starts with: travel speed and delays (and for a burning job frequency and pulse width).
fn header(setup: &Setup, f: &Field, fires: bool) -> Vec<[u16; 6]> {
    let k = f.units_per_mm();
    let mut v = vec![
        single(LIST_JUMP_SPEED, &[speed_value(setup.travel_mm_s, k)]),
        single(LIST_JUMP_DELAY, &[jump_delay_value(setup.jump_delay_us)]),
    ];
    if fires {
        v.push(single(LIST_LASER_ON_DELAY, &[laser_delay_value(setup.laser_on_delay_us)]));
        v.push(single(LIST_LASER_OFF_DELAY, &[laser_delay_value(setup.laser_off_delay_us)]));
        v.push(single(LIST_POLYGON_DELAY, &[jump_delay_value(setup.polygon_delay_us)]));
        let fq = freq_value(setup.frequency_khz);
        v.push(match setup.source { Source::Fiber | Source::FiberMopa => single(LIST_QSWITCH_PERIOD, &[fq]), Source::Uv | Source::Co2 => single(LIST_MARK_FREQUENCY, &[fq]) });
        if setup.source == Source::FiberMopa { v.push(single(LIST_FIBER_PULSE_WIDTH, &[pulse_value(setup.pulse_ns)])); }
    }
    v
}
fn power_op(s: Source) -> u16 { match s { Source::Fiber | Source::FiberMopa => LIST_MARK_CURRENT, Source::Uv | Source::Co2 => LIST_MARK_POWER } }

/// Turns gated G-code lines (G21 G90 G54, G0/G1 with X Y F S, M3/M4/M5) into a galvo list. `max_s` is BurnWorks's
/// 100% value; no power above it can come out. Pictures (line after line of short moves at changing power) become
/// marks at changing power.
pub fn build_job(lines: &[String], setup: &Setup, max_s: f64, from: [u16; 2]) -> Result<JobList, Refusal> {
    let f = setup.field().ok_or_else(|| no(setup.check().err().unwrap_or_default()))?;
    let k = f.units_per_mm();
    let (mut rapid, mut beam, mut s, mut feed) = (true, false, 0.0f64, 0.0f64);
    let mut here: Option<[f64; 2]> = None;
    let mut g_here = from;
    let (mut speed, mut power): (Option<u16>, Option<u16>) = (None, None);
    let mut body = vec![];
    let mut fires = false;
    // The keystone and a cylinder bend straight lines: long marks are cut into 1 mm pieces so they come out right.
    let piece = if f.c.keystone != [0.0, 0.0] || f.c.cylinder.is_some() { 1.0 } else { f64::INFINITY };
    for line in lines {
        let (mut nx, mut ny, mut dwell) = (None, None, false);
        for (l, v) in words(line)? {
            match l {
                'G' if v == 0.0 => rapid = true,
                'G' if v == 1.0 => rapid = false,
                'G' if v == 4.0 => dwell = true,
                'G' if [17.0, 21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                'M' if v == 3.0 || v == 4.0 => beam = true,
                'M' if v == 5.0 || v == 2.0 || v == 30.0 => beam = false,
                // Air assist: galvo lasers have none to switch.
                'M' if v == 7.0 || v == 8.0 || v == 9.0 => {}
                'S' => s = v,
                'F' => feed = v,
                'X' => nx = Some(v),
                'Y' => ny = Some(v),
                'P' | 'N' => {}
                _ => return Err(no(format!("{l}{v} in a job on galvo lasers (only straight moves in millimetres). How to fix it: make the job in BurnWorks without it"))),
            }
        }
        if !(0.0..=max_s).contains(&s) { return Err(Refusal::OverPower { s, max: max_s }); }
        let hot = beam && s > 0.0;
        if dwell {
            if hot { return Err(no("a wait with the laser on, on galvo lasers. How to fix it: remove the G4 wait")); }
            continue;
        }
        if nx.is_none() && ny.is_none() { continue; }
        let (Some(x), Some(y)) = (nx.or(here.map(|p| p[0])), ny.or(here.map(|p| p[1]))) else {
            return Err(no("a first move without both X and Y on galvo lasers. How to fix it: start the job with a move that gives X and Y"));
        };
        let t = galvo_at(&f, x, y)?;
        if hot && !rapid {
            if !(feed > 0.0 && feed.is_finite()) { return Err(no("a mark without a speed (F) on galvo lasers. How to fix it: give the layer a speed")); }
            let mm_s = (feed / 60.0).min(setup.max_mark_mm_s);
            let sp = speed_value(mm_s, k);
            if speed != Some(sp) { body.push(single(LIST_MARK_SPEED, &[sp])); speed = Some(sp); }
            let p = power_value(s / max_s);
            if power != Some(p) { body.push(single(power_op(setup.source), &[p])); power = Some(p); }
            fires |= p > 0;
            let a = here.unwrap_or([x, y]);
            let len = (x - a[0]).hypot(y - a[1]);
            let n = if piece.is_finite() { (len / piece).ceil().max(1.0) as usize } else { 1 };
            for i in 1..=n {
                let q = i as f64 / n as f64;
                let g = if i == n { t } else { galvo_at(&f, a[0] + (x - a[0]) * q, a[1] + (y - a[1]) * q)? };
                body.push(move_cmd(LIST_MARK_TO, g_here, g));
                g_here = g;
            }
        } else {
            body.push(move_cmd(LIST_JUMP_TO, g_here, t));
            g_here = t;
        }
        here = Some([x, y]);
    }
    if body.is_empty() { return Err(no("a job with no moves. How to fix it: add something to burn")); }
    let mut cmds = header(setup, &f, fires);
    // Repeat marking: the same marks again, each round starting with a jump back to where the job began.
    let rounds = setup.repeat.clamp(1, MAX_REPEAT) as usize;
    if body.len().saturating_mul(rounds) > MAX_LIST_COMMANDS { return Err(no(format!("a job marked {rounds} times is too long for the galvo board. How to fix it: mark fewer times"))); }
    for r in 0..rounds {
        if r > 0 { cmds.push(move_cmd(LIST_JUMP_TO, g_here, from)); }
        cmds.extend_from_slice(&body);
    }
    cmds.push(single(LIST_END, &[]));
    let ms = list_time(&cmds, from);
    Ok(JobList { cmds, fires, end: here, ms })
}

/// The red-light trace: jumps only (nothing in it can fire the laser), round `pts` (mm) at `mm_s`.
pub fn build_trace(pts: &[[f64; 2]], setup: &Setup, mm_s: f64, from: [u16; 2]) -> Result<JobList, Refusal> {
    let f = setup.field().ok_or_else(|| no(setup.check().err().unwrap_or_default()))?;
    let mut cmds = vec![single(LIST_JUMP_SPEED, &[speed_value(mm_s.clamp(10.0, setup.travel_mm_s), f.units_per_mm())]), single(LIST_JUMP_DELAY, &[0])];
    let mut g = from;
    for p in pts { let t = galvo_at(&f, p[0], p[1])?; cmds.push(move_cmd(LIST_JUMP_TO, g, t)); g = t; }
    cmds.push(single(LIST_END, &[]));
    let ms = list_time(&cmds, from);
    Ok(JobList { cmds, fires: false, end: pts.last().copied(), ms })
}

// ---------------------------------------------------------------------------------------------------------------
// Transport

/// The USB link to the board. Each call may wait a short, fixed time (the USB transport uses well under a second).
pub trait Transport: Send {
    /// One 12-byte single command; the board's 8-byte answer.
    fn command(&mut self, cmd: &[u8; COMMAND_BYTES]) -> Result<[u8; REPLY_BYTES], String>;
    /// One 3072-byte list packet.
    fn send_packet(&mut self, packet: &[u8]) -> Result<(), String>;
    /// True only for the pretend board (the practice laser and the tests): it alone may run burning jobs until
    /// `FIRING_CONFIRMED_ON_HARDWARE`.
    fn pretend(&self) -> bool { false }
}

// ---------------------------------------------------------------------------------------------------------------
// Pretend board

/// One mark the pretend board made: from, to (galvo units), power value, speed value, and whether the laser was
/// enabled (only then does a mark really burn).
#[derive(Clone, Debug, PartialEq)]
pub struct SimMark { pub from: [u16; 2], pub to: [u16; 2], pub power: u16, pub speed: u16, pub fired: bool }

/// A pretend LMC board, faithful enough to test against. It decodes commands and packets, keeps a list buffer of
/// `capacity` commands, runs the list (in real-time mode each move takes as long as on a real galvo), answers with
/// the status bits, and records everything.
pub struct GalvoSim {
    pub realtime: bool,
    pub laser_enabled: bool,
    pub red_on: bool,
    pub port: u16,
    pub executing: bool,
    pub end_of_list: bool,
    pub capacity: usize,
    pub marks: Vec<SimMark>,
    pub jumps: Vec<[u16; 2]>,
    /// Jumps made while the red light was on.
    pub red_jumps: usize,
    pub peak_power: u16,
    /// Every single command received (operation), and every list command run.
    pub singles: Vec<u16>,
    pub list_ops: Vec<u16>,
    pub packets: usize,
    pub stops: usize,
    pub overflow: bool,
    pub unplugged: bool,
    /// Answers GET_VERSION with nothing usable (an unknown board).
    pub silent_version: bool,
    /// Fast mode: list commands run per question.
    pub per_tick: usize,
    pub version: [u16; 4],
    list: VecDeque<[u16; 6]>,
    timing: Timing,
    power: u16,
    owed_ms: f64,
    last_tick: Instant,
}
impl Default for GalvoSim { fn default() -> Self { Self::new() } }
impl GalvoSim {
    pub fn new() -> GalvoSim {
        GalvoSim { realtime: false, laser_enabled: false, red_on: false, port: 0, executing: false, end_of_list: false, capacity: 8 * PACKET_COMMANDS, marks: vec![], jumps: vec![], red_jumps: 0, peak_power: 0, singles: vec![], list_ops: vec![], packets: 0, stops: 0, overflow: false, unplugged: false, silent_version: false, per_tick: 64, version: [0x0004, 0x0001, 0x0000, 0], list: VecDeque::new(), timing: Timing { pos: [0x8000, 0x8000], ..Default::default() }, power: 0, owed_ms: 0.0, last_tick: Instant::now() }
    }
    /// The practice laser: moves take real time.
    pub fn realtime() -> GalvoSim { GalvoSim { realtime: true, ..Self::new() } }
    pub fn waiting(&self) -> usize { self.list.len() }
    pub fn pos(&self) -> [u16; 2] { self.timing.pos }
    fn status(&self) -> u16 {
        let mut s = 0;
        if self.list.len() + PACKET_COMMANDS <= self.capacity { s |= STATUS_READY; }
        if self.executing { s |= STATUS_BUSY; }
        s
    }
    /// Runs list commands: in real-time mode as many as the time since last asked allows, else `per_tick`.
    fn tick(&mut self) {
        let now = Instant::now();
        if self.realtime && self.executing { self.owed_ms += (now - self.last_tick).as_secs_f64() * 1000.0; }
        self.last_tick = now;
        if !self.executing { self.owed_ms = 0.0; return; }
        let mut n = 0;
        while let Some(w) = self.list.front().copied() {
            if !self.realtime && n >= self.per_tick { break; }
            let mut t = self.timing.clone();
            let d = t.step(&w);
            if self.realtime { if d > self.owed_ms { break; } self.owed_ms -= d; }
            let from = self.timing.pos;
            self.timing = t;
            self.list.pop_front();
            self.list_ops.push(w[0]);
            n += 1;
            match w[0] {
                LIST_MARK_TO => { let m = SimMark { from, to: [w[1], w[2]], power: self.power, speed: self.timing.mark_speed, fired: self.laser_enabled && self.power > 0 }; self.peak_power = self.peak_power.max(m.power); self.marks.push(m); }
                LIST_JUMP_TO => { self.jumps.push([w[1], w[2]]); if self.red_on { self.red_jumps += 1; } }
                LIST_MARK_CURRENT | LIST_MARK_POWER => self.power = w[1],
                LIST_END => self.end_of_list = true,
                _ => {}
            }
        }
        if self.list.is_empty() && self.end_of_list { self.executing = false; self.owed_ms = 0.0; }
    }
    fn abort(&mut self) { self.list.clear(); self.executing = false; self.end_of_list = false; self.owed_ms = 0.0; }
}
impl Transport for GalvoSim {
    fn command(&mut self, cmd: &[u8; COMMAND_BYTES]) -> Result<[u8; REPLY_BYTES], String> {
        if self.unplugged { return Err("the USB cable is unplugged".into()); }
        self.tick();
        let w = decode(cmd);
        self.singles.push(w[0]);
        let mut r = [0u16; 4];
        match w[0] {
            OP_GET_VERSION => { if self.silent_version { return Err("no answer".into()); } r = self.version; }
            OP_GET_SERIAL => { r[0] = 0x1234; r[1] = 0x5678; }
            OP_ENABLE_LASER => self.laser_enabled = true,
            OP_DISABLE_LASER | OP_LASER_SIGNAL_OFF => self.laser_enabled = false,
            OP_EXECUTE_LIST => { self.executing = true; self.last_tick = Instant::now(); }
            OP_RESET_LIST => self.abort(),
            OP_SET_END_OF_LIST => self.end_of_list = true,
            OP_STOP_EXECUTE | OP_STOP_LIST => { self.abort(); self.stops += 1; }
            OP_WRITE_PORT => { self.port = w[1]; self.red_on = w[1] & PORT_RED_LIGHT != 0; }
            _ => {}
        }
        r[STATUS_WORD] = self.status();
        let mut b = [0u8; REPLY_BYTES];
        for (i, v) in r.iter().enumerate() { b[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes()); }
        Ok(b)
    }
    fn send_packet(&mut self, packet: &[u8]) -> Result<(), String> {
        if self.unplugged { return Err("the USB cable is unplugged".into()); }
        if packet.len() != PACKET_BYTES { return Err(format!("a packet of {} bytes", packet.len())); }
        self.tick();
        if self.list.len() + PACKET_COMMANDS > self.capacity { self.overflow = true; }
        self.packets += 1;
        self.list.extend(packet.chunks(COMMAND_BYTES).map(decode));
        Ok(())
    }
    fn pretend(&self) -> bool { true }
}

// ---------------------------------------------------------------------------------------------------------------
// The controller

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Job, Trace }

/// A list being sent and run.
struct Run { kind: Kind, packets: VecDeque<Vec<u8>>, total: usize, sent: usize, executing: bool, ended: bool, fires: bool, saw_busy: bool, idle_reads: u32, last_idle: Option<Instant>, started: Instant, ms: f64, end: Option<[f64; 2]> }

/// A galvo board, spoken to through a `Transport`. Reports itself in GRBL's terms (see controller.rs): the field
/// size as the bed ($130, $131), S1000 as 100% ($30), the fastest marking speed as $110/$111.
pub struct GalvoLink<T: Transport> {
    pub transport: T,
    setup: Setup,
    pub gate: Gate,
    pub settings: BTreeMap<u32, f64>,
    pub firmware: Firmware,
    /// Answers from the board are needed this long apart to count a job as finished.
    pub idle_gap: Duration,
    /// Jog moves arriving within this time are traced together with the red light (a frame comes as 5 moves).
    pub batch_wait: Duration,
    identified: bool,
    tries: u32,
    status_bits: Option<u16>,
    pos: [f64; 2],
    g_pos: [u16; 2],
    trace: Vec<[f64; 2]>,
    trace_speed: f64,
    trace_at: Option<Instant>,
    job: Option<Run>,
    stopped: bool,
    red_on: bool,
    lost: bool,
    heard: Instant,
    pub events: Vec<Event>,
}

impl<T: Transport> GalvoLink<T> {
    pub fn new(transport: T, setup: Setup) -> Self {
        let mut l = GalvoLink { transport, setup, gate: Gate::new(), settings: BTreeMap::new(), firmware: Firmware::Unknown, idle_gap: Duration::from_millis(100), batch_wait: Duration::from_millis(60), identified: false, tries: 0, status_bits: None, pos: [0.0; 2], g_pos: [0x8000, 0x8000], trace: vec![], trace_speed: 0.0, trace_at: None, job: None, stopped: false, red_on: false, lost: false, heard: Instant::now(), events: vec![] };
        if let Some(f) = l.setup.field() { l.pos = [f.size / 2.0; 2]; }
        l
    }
    /// Burning jobs are allowed: only on the pretend board, until the opcodes are confirmed on real hardware.
    pub fn may_fire(&self) -> bool { FIRING_CONFIRMED_ON_HARDWARE || self.transport.pretend() }
    pub fn setup(&self) -> &Setup { &self.setup }
    pub fn red_light_on(&self) -> bool { self.red_on }

    /// One single command; its status bits are kept. A failed one means the board is gone.
    fn cmd(&mut self, op: u16, p: &[u16]) -> Option<[u16; 4]> {
        match self.transport.command(&encode(&single(op, p))) {
            Ok(b) => { let r = decode_reply(&b); self.heard = Instant::now(); self.status_bits = Some(r[STATUS_WORD]); Some(r) }
            Err(e) => { self.link_lost(e); None }
        }
    }
    fn link_lost(&mut self, e: String) {
        if self.lost { return; }
        let on = self.job.as_ref().is_some_and(|j| j.fires);
        self.lost = true;
        self.job = None;
        self.trace.clear();
        self.events.push(Event::Lost(format!("The galvo board cannot be reached: {e}.{}", if on { " How to fix it: press the laser's emergency stop button or switch it off now, then check the USB cable." } else { " How to fix it: check the USB cable, then connect again." })));
    }

    /// Asks the board who it is, then puts it in a safe state: laser disabled, laser signal off, red light off.
    fn identify(&mut self) {
        self.tries += 1;
        match self.transport.command(&encode(&single(OP_GET_VERSION, &[]))) {
            Ok(b) => {
                let v = decode_reply(&b);
                self.heard = Instant::now();
                self.identified = true;
                let serial = self.cmd(OP_GET_SERIAL, &[]).map(|s| format!(", serial {:04X}{:04X}", s[1], s[0])).unwrap_or_default();
                let mode = if self.may_fire() { "" } else { ", red light only" };
                self.firmware = Firmware::Galvo(format!("LMC board v{:X}.{:X}{serial}{mode}", v[0], v[1]));
                for (op, p) in [(OP_DISABLE_LASER, 0), (OP_LASER_SIGNAL_OFF, 0), (OP_WRITE_PORT, 0)] { if self.cmd(op, &[p]).is_none() { return; } }
                self.red_on = false;
                self.learn_setup();
                if !self.may_fire() {
                    self.events.push(Event::Line("Galvo board found. RED LIGHT ONLY: burning is switched off until its commands are confirmed on a real galvo laser. Framing and jogging show the red light.".into()));
                }
            }
            Err(e) => {
                if self.tries >= 3 {
                    self.firmware = Firmware::NotSupported(format!("a USB board that does not answer like an LMC galvo board ({e})"));
                    self.lost = true;
                    self.events.push(Event::Lost(format!("This USB board did not answer like a galvo board ({e}), so BurnWorks will not use it. How to fix it: check it is the galvo laser's board, unplug and replug it, then connect again.")));
                }
            }
        }
    }
    /// The field size and speeds in GRBL's numbering. Without a field size nothing is reported, so no job can be made.
    fn learn_setup(&mut self) {
        let Some(f) = self.setup.field() else {
            self.events.push(Event::Line(format!("Galvo set-up not usable: {}.", self.setup.check().err().unwrap_or_default())));
            return;
        };
        let top = self.setup.max_mark_mm_s * 60.0;
        for (k, v) in [(130, f.size), (131, f.size), (30, S_FULL), (31, 0.0), (32, 1.0), (110, top), (111, top)] { self.settings.insert(k, v); }
        self.gate.learn(&format!("$30={S_FULL}"));
        self.gate.learn("$32=1");
    }

    /// EMERGENCY STOP: stops the list, turns the laser signal and enable off, the red light off, and empties the
    /// board's list. Every command is tried even if one fails. Afterwards nothing runs until `clear_stop`.
    pub fn stop(&mut self) {
        self.job = None;
        self.trace.clear();
        self.trace_at = None;
        self.stopped = true;
        self.gate.after_reset();
        let mut errors = vec![];
        let mut ok = false;
        for (op, p) in [(OP_STOP_EXECUTE, 0), (OP_STOP_LIST, 0), (OP_LASER_SIGNAL_OFF, 0), (OP_DISABLE_LASER, 0), (OP_WRITE_PORT, 0), (OP_RESET_LIST, 0)] {
            match self.transport.command(&encode(&single(op, &[p]))) { Ok(_) => ok = true, Err(e) => errors.push(e) }
        }
        if ok { self.red_on = false; }
        self.events.push(if ok { Event::Stopped } else { Event::Lost(format!("STOP could not be sent: {}. How to fix it: press the laser's emergency stop button or switch it off now.", errors.first().cloned().unwrap_or_default())) });
    }
    pub fn clear_stop(&mut self) { self.stopped = false; }
    pub fn busy(&self) -> bool { self.job.is_some() || !self.trace.is_empty() }
    pub fn job_progress(&self) -> Option<(usize, usize)> { self.job.as_ref().filter(|j| j.kind == Kind::Job).map(|j| (j.sent, j.total)) }

    /// Identified, field set, not stopped, nothing running.
    pub fn ready_to_start(&self) -> Result<(), Refusal> {
        if self.lost { return Err(no("the galvo board is not connected")); }
        if self.stopped || self.busy() { return Err(no("the laser is stopped or busy")); }
        if !self.identified { return Err(no("the galvo board has not answered yet; wait a moment and try again. How to fix it: if this stays, unplug and replug the USB cable")); }
        if self.setup.field().is_none() { return Err(no(format!("{}", self.setup.check().err().unwrap_or_default()))); }
        if self.gate.max_s().is_none() { return Err(Refusal::MaxPowerUnknown); }
        Ok(())
    }

    pub fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let used = |s: &str| s.lines().map(str::trim).any(|l| !l.is_empty() && !l.starts_with(';'));
        if used(start) || used(end) { return Err(no("start and end scripts on galvo lasers. How to fix it: empty them in the device settings")); }
        if self.gate.max_s().ok_or(Refusal::MaxPowerUnknown)? != job.max_s() { return Err(no("the job was made for a different 100% value")); }
        let lines: Vec<String> = job.gcode().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        self.begin(&lines)
    }
    /// A G-code file made elsewhere: gated and turned into a list whole before anything is sent.
    pub fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let lines: Vec<String> = file.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        if let Some(l) = lines.iter().find(|l| l.starts_with('$')) { return Err(no(format!("{l} in a file on galvo lasers (only G-code moves). How to fix it: remove it from the file"))); }
        if lines.is_empty() { return Err(no("the file has no commands")); }
        self.begin(&lines)
    }
    fn begin(&mut self, lines: &[String]) -> Result<(), Refusal> {
        let mut g = self.gate.clone();
        let lines = lines.iter().map(|l| g.check(l)).collect::<Result<Vec<_>, _>>()?;
        let max = g.max_s().ok_or(Refusal::MaxPowerUnknown)?.get();
        let list = build_job(&lines, &self.setup, max, self.g_pos)?;
        if g.laser_commanded_on() { return Err(no("a job that does not end with the laser off. How to fix it: end it with M5")); }
        if list.fires && !self.may_fire() {
            return Err(no("burning on a real galvo laser: it is switched off in this build (RED LIGHT ONLY) until the galvo commands have been confirmed on a real laser. How to fix it: use Frame to see the job with the red light; burn with the laser's own software for now"));
        }
        self.gate = g;
        self.run(Kind::Job, list)
    }
    /// Empties the board's list and queues the packets (sent from `poll`).
    fn run(&mut self, kind: Kind, list: JobList) -> Result<(), Refusal> {
        if self.cmd(OP_RESET_LIST, &[]).is_none() { return Err(no("the galvo board is not connected")); }
        if kind == Kind::Trace && !self.red_on {
            if self.cmd(OP_WRITE_PORT, &[PORT_RED_LIGHT]).is_none() { return Err(no("the galvo board is not connected")); }
            self.red_on = true;
        }
        let p: VecDeque<Vec<u8>> = packets(&list.cmds).into();
        self.job = Some(Run { kind, total: p.len(), packets: p, sent: 0, executing: false, ended: false, fires: list.fires, saw_busy: false, idle_reads: 0, last_idle: None, started: Instant::now(), ms: list.ms, end: list.end });
        self.pump();
        Ok(())
    }

    /// GRBL-style lines from the Console, jogging and framing. Only laser-off moves (shown with the red light), $J=
    /// jogs, $H (to the middle of the field), $X, $$ and $I.
    pub fn send(&mut self, line: &str) -> Result<(), Refusal> {
        let t = line.trim();
        if t == "?" { self.ask_status(); return Ok(()); }
        if self.stopped { return Err(no("stopped: press Clear first")); }
        if self.job.as_ref().is_some_and(|j| j.kind == Kind::Job) { return Err(no("a job is running: wait for it to finish (or press STOP), then send it")); }
        let mut g = self.gate.clone();
        let l = g.check(t)?;
        let up = l.to_ascii_uppercase();
        match up.as_str() {
            "$$" => { for (k, v) in &self.settings { self.events.push(Event::Line(format!("${k}={v:.3}"))); } return Ok(()); }
            "$I" => { self.events.push(Event::Line(format!("[VER:{}]", self.firmware.name()))); return Ok(()); }
            "$X" => return Ok(()),
            _ => {}
        }
        let field = self.setup.field().ok_or_else(|| no(self.setup.check().err().unwrap_or_default()))?;
        let from = self.trace.last().copied().unwrap_or(self.pos);
        let mut speed = self.setup.travel_mm_s;
        let target = if up == "$H" {
            [field.size / 2.0; 2]
        } else if let Some(j) = up.strip_prefix("$J=") {
            let mut rel = false;
            let (mut x, mut y) = (None, None);
            for (c, v) in words(j)? {
                match c {
                    'G' if v == 91.0 => rel = true,
                    'G' if v == 90.0 || v == 53.0 || v == 21.0 => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    'F' if v > 0.0 => speed = v / 60.0,
                    'F' => {}
                    _ => return Err(no(format!("jog {c}{v} on galvo lasers (only X and Y in millimetres). How to fix it: jog X and Y only"))),
                }
            }
            if rel { [from[0] + x.unwrap_or(0.0), from[1] + y.unwrap_or(0.0)] } else { [x.unwrap_or(from[0]), y.unwrap_or(from[1])] }
        } else if up.starts_with('$') {
            return Err(no(format!("{l} on galvo lasers (their settings are in BurnWorks's galvo settings). How to fix it: open the galvo settings")));
        } else {
            let w = words(&up)?;
            if w.iter().any(|&(c, v)| (c == 'M' && (v == 3.0 || v == 4.0)) || (c == 'S' && v > 0.0)) {
                return Err(no(format!("{l}: laser-on lines from the Console on galvo lasers (it only moves the red light). How to fix it: burn with a job instead")));
            }
            let (mut x, mut y) = (None, None);
            for &(c, v) in &w {
                match c {
                    'G' if v == 0.0 || v == 1.0 || [17.0, 21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                    'M' if v == 5.0 => {}
                    'S' => {}
                    'F' if v > 0.0 => speed = v / 60.0,
                    'F' => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    _ => return Err(no(format!("{c}{v} on galvo lasers (the Console takes only laser-off moves in millimetres). How to fix it: use a job instead"))),
                }
            }
            if x.is_none() && y.is_none() { self.gate = g; return Ok(()); }
            [x.unwrap_or(from[0]), y.unwrap_or(from[1])]
        };
        galvo_at(&field, target[0], target[1])?;
        self.gate = g;
        self.trace.push(target);
        self.trace_speed = speed;
        self.trace_at = Some(Instant::now());
        Ok(())
    }

    /// Pause is not available: a galvo list runs in moments, and the board's own pause is not known.
    pub fn pause(&mut self) { if self.job.is_some() { self.events.push(Event::Line("Pause is not available on galvo lasers. How to fix it: press STOP to end the job".into())); } }
    pub fn resume(&mut self) {}
    /// Drops red-light moves not traced yet, and stops a trace that is running.
    pub fn cancel_jog(&mut self) {
        self.trace.clear();
        self.trace_at = None;
        if self.job.as_ref().is_some_and(|j| j.kind == Kind::Trace) { self.job = None; let _ = self.cmd(OP_STOP_EXECUTE, &[]); }
    }

    pub fn ask_status(&mut self) {
        if self.lost { return; }
        if !self.identified { self.identify(); return; }
        let _ = self.cmd(OP_GET_LIST_STATUS, &[]);
    }
    pub fn quiet_for(&self) -> Duration { self.heard.elapsed() }

    /// Sends packets while the board has room, ends the list, and sees it finish.
    fn pump(&mut self) {
        let Some(j) = &self.job else { return };
        if !j.packets.is_empty() {
            let first = j.sent == 0;
            if !first {
                let Some(r) = self.cmd(OP_GET_LIST_STATUS, &[]) else { return };
                if r[STATUS_WORD] & STATUS_READY == 0 { self.see_status(r[STATUS_WORD]); return; }
                self.see_status(r[STATUS_WORD]);
            }
            let Some(j) = &mut self.job else { return };
            let Some(p) = j.packets.pop_front() else { return };
            if let Err(e) = self.transport.send_packet(&p) { self.link_lost(e); return; }
            let j = self.job.as_mut().expect("job");
            j.sent += 1;
            if !j.executing {
                j.executing = true;
                j.started = Instant::now();
                let fires = j.fires;
                // The laser is enabled only for a burning job, and only where firing is allowed.
                if fires && self.may_fire() && self.cmd(OP_ENABLE_LASER, &[]).is_none() { return; }
                if self.cmd(OP_EXECUTE_LIST, &[]).is_none() { return; }
            }
            return;
        }
        if !j.ended {
            if self.cmd(OP_SET_END_OF_LIST, &[]).is_none() { return; }
            if let Some(j) = &mut self.job { j.ended = true; }
            return;
        }
        if j.last_idle.is_some_and(|t| t.elapsed() < self.idle_gap) { return; }
        if let Some(r) = self.cmd(OP_GET_LIST_STATUS, &[]) { self.see_status(r[STATUS_WORD]); }
    }
    fn see_status(&mut self, bits: u16) {
        let gap = self.idle_gap;
        let Some(j) = &mut self.job else { return };
        if bits & STATUS_BUSY != 0 { j.saw_busy = true; j.idle_reads = 0; j.last_idle = None; return; }
        // Not busy only counts once the whole list is on the board, and once it was seen busy (or its own time
        // has passed: the status bits are not confirmed on a real board).
        let due = j.saw_busy || j.started.elapsed().as_secs_f64() * 1000.0 >= j.ms + 1000.0;
        if j.ended && due && j.last_idle.map_or(true, |t| t.elapsed() >= gap) { j.idle_reads += 1; j.last_idle = Some(Instant::now()); }
        if j.idle_reads >= 2 {
            let j = self.job.take().expect("job");
            if let Some(e) = j.end { self.pos = e; if let Some(f) = self.setup.field() { if let Some(g) = f.to_galvo(e[0], e[1]) { self.g_pos = g; } } }
            if j.kind == Kind::Job {
                // Back to the safe state after every burn.
                let _ = self.cmd(OP_LASER_SIGNAL_OFF, &[]);
                let _ = self.cmd(OP_DISABLE_LASER, &[]);
                self.events.push(Event::Finished);
            }
        }
    }
    /// Traces gathered red-light moves once no more have come for `batch_wait`.
    fn maybe_trace(&mut self) {
        if self.trace.is_empty() || self.job.is_some() || self.stopped { return; }
        if self.trace_at.is_some_and(|t| t.elapsed() < self.batch_wait) { return; }
        let pts = std::mem::take(&mut self.trace);
        self.trace_at = None;
        match build_trace(&pts, &self.setup, self.trace_speed, self.g_pos) {
            Ok(list) => { if let Err(e) = self.run(Kind::Trace, list) { self.events.push(Event::Line(format!("The red light could not move: {e}"))); } }
            Err(e) => self.events.push(Event::Line(format!("The red light could not move: {e}"))),
        }
    }

    /// Call often: identifies the board, sends more of the list, traces red-light moves.
    pub fn poll(&mut self) {
        if self.lost { return; }
        if !self.identified { self.identify(); return; }
        if self.stopped { return; }
        self.pump();
        self.maybe_trace();
    }

    pub fn state(&self) -> State {
        if !self.identified { return State::Unknown; }
        match self.job.as_ref().map(|j| j.kind) { Some(Kind::Job) => State::Run, Some(Kind::Trace) => State::Jog, None if !self.trace.is_empty() => State::Jog, None => State::Idle }
    }
}

impl<T: Transport> Controller for GalvoLink<T> {
    fn stop(&mut self) { GalvoLink::stop(self) }
    fn clear_stop(&mut self) { GalvoLink::clear_stop(self) }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { GalvoLink::send(self, line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { GalvoLink::start_job_with(self, job, start, end) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { GalvoLink::start_stream(self, file) }
    fn start_continue(&mut self, _fit: Option<&Fit>) -> Result<(), Refusal> {
        Err(no("continuing a stopped job is not available on galvo lasers. How to fix it: start the job again from the beginning"))
    }
    fn dot(&mut self, _x: f64, _y: f64, _s: f64) -> Result<(), Refusal> {
        Err(no("the Align dot is not available on galvo lasers. How to fix it: jog with the red light instead"))
    }
    fn dot_off(&mut self) {}
    fn pause(&mut self) { GalvoLink::pause(self) }
    fn resume(&mut self) { GalvoLink::resume(self) }
    fn cancel_jog(&mut self) { GalvoLink::cancel_jog(self) }
    fn ask_status(&mut self) { GalvoLink::ask_status(self) }
    fn poll(&mut self) { GalvoLink::poll(self) }
    fn take_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    fn status(&self) -> Status {
        Status {
            state: Some(self.state()),
            work: [self.pos[0], self.pos[1], 0.0],
            wco: Some([0.0; 3]),
            max_s: self.gate.max_s().map(|m| m.get()),
            settings: self.settings.clone(),
            busy: self.busy(),
            may_be_on: self.job.as_ref().is_some_and(|j| j.fires),
            stopped: self.stopped,
            job: self.job_progress(),
            quiet: self.quiet_for().as_secs_f64(),
            dot_on: false,
            position_ok: true,
            home_set: false,
            firmware: self.firmware.clone(),
            ov: None,
        }
    }
    fn stopped_job(&self) -> Option<&Stopped> { None }
    fn forget_stopped_job(&mut self) {}
    fn saves(&self) -> u64 { 0 }
}
