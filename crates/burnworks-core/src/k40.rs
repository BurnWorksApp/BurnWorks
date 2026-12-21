//! K40 CO2 lasers with the M2 Nano board (and boards that speak the same language), over USB: EXPERIMENTAL.
//!
//! Written from public descriptions of the protocol only, and tested against the pretend board below (`K40Sim`),
//! never against a real one. Treat every part of it as untested on hardware until it has passed real-speed tests on
//! a practice laser.
//!
//! How the board is spoken to:
//! - USB goes to a CH341 chip (vendor 1A86, product 5512) working as a parallel port. The USB side lives in the app
//!   (it needs a USB library); this file only sees whole packets and status bytes (`Transport`).
//! - Every packet carries 30 bytes of the board's commands, padded with 'F', framed and ended with an 8-bit CRC.
//!   After each packet the board's status is read: OK, busy (buffer full: wait), CRC error (send it again) or
//!   finished (nothing left to do).
//! - The commands are letters: a speed code ("CV..."), directions (B T R L), diagonal (M), beam down/up (D U),
//!   distances in steps of 1/1000 inch written as letters or three digits, "S1E" to start moving at the cutting
//!   speed with the beam allowed, "S1P" to make a laser-off move at once, "FNSE-" to finish, "IPP" home, "I*" reset.
//!
//! POWER: a stock K40 sets its laser power with the knob or the digital panel on the machine, never from software.
//! BurnWorks only switches the beam on and off: any layer power above 0 burns at whatever the machine is set to.
//! Speed is set by BurnWorks.
//!
//! What is NOT confirmed yet. Every such value is a named constant below marked UNVERIFIED:
//! - the packet frame (`PACKET_HEAD`, `PACKET_MID`, `PAD`), the CRC (`CRC_POLY`), and the status request and reply
//!   (`STATUS_ASK`, `STATUS_INDEX`, the `STATUS_*` codes), the CH341 set-up (`CH341_*`, `EP_*`);
//! - the M2 speed formula constants (`M2`), the acceleration bands (`ACCEL_BANDS`), the speed-code layout;
//! - the direction letters (`X_PLUS`... which way each one moves), the distance letters, the other command words;
//! - whether a status of busy right after a packet means it was taken (it is taken as yes), whether "finished" is
//!   reported when a job ends, and whether the reset stops the beam at once;
//! - the travel speed (`RAPID_MM_S`, only used for time estimates and the pretend board), and `TOP_SPEED_MM_MIN`.
//!
//! Until the owner has checked these on a real K40, `FIRE_CONFIRMED` is false and BurnWorks refuses every job that
//! would turn the beam on with a real board. Laser-off moves (Home, jogging, framing with the laser off) are allowed,
//! so the values can be checked with the beam off. The practice K40 (`K40Link::practice`, only for `K40Sim`) burns.
//!
//! Safety: nothing moves before the board has answered with a status BurnWorks knows and the bed size is set; nothing
//! moves before Home (the board does not report where the head is). STOP sends the board's reset at once, drops
//! everything waiting, and keeps sending the reset until the board answers again. The head's position is unknown
//! afterwards, so Home is needed again. STOP from a computer is a convenience, never the safety system: the K40's
//! own emergency stop, laser switch and lid switch are what make it safe.

use crate::checker::CheckedJob;
use crate::controller::{Controller, Status};
use crate::gate::{words, Gate, Refusal};
use crate::grbl::{Event, Firmware, State};
use crate::resume::{Fit, Stopped};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// False until the owner has confirmed the UNVERIFIED values on a real K40. While false, a real board is never asked
/// to turn the beam on.
pub const FIRE_CONFIRMED: bool = false;

/// The CH341 USB chip on the board.
pub const USB_VID: u16 = 0x1A86;
pub const USB_PID: u16 = 0x5512;
/// UNVERIFIED: the CH341's bulk endpoints, and the vendor request that puts it in EPP parallel mode.
pub const EP_OUT: u8 = 0x02;
pub const EP_IN: u8 = 0x82;
pub const CH341_REQ_INIT_PARALLEL: u8 = 0xB1;
pub const CH341_EPP_MODE: u16 = 0x0001;

/// Command bytes in one packet.
pub const PAYLOAD: usize = 30;
/// A whole packet: head (2), payload (30), middle byte, CRC.
pub const PACKET_LEN: usize = 34;
/// UNVERIFIED: the frame around the payload.
pub const PACKET_HEAD: [u8; 2] = [0xA6, 0x00];
pub const PACKET_MID: u8 = 0xA6;
/// The filler after the last command of a packet.
pub const PAD: u8 = b'F';
/// UNVERIFIED: CRC-8 with this (reflected) polynomial, starting from 0: the Dallas/Maxim 1-Wire CRC.
pub const CRC_POLY: u8 = 0x8C;
/// UNVERIFIED: the status request, the length of the reply, and where the status byte is in it.
pub const STATUS_ASK: [u8; 1] = [0xA0];
pub const STATUS_REPLY_LEN: usize = 6;
pub const STATUS_INDEX: usize = 1;
/// UNVERIFIED: status codes.
pub const STATUS_OK: u8 = 206;
pub const STATUS_CRC: u8 = 207;
pub const STATUS_FINISHED: u8 = 236;
pub const STATUS_BUSY: u8 = 238;

/// UNVERIFIED: steps per millimetre (the board counts in 1/1000 inch).
pub const STEPS_PER_MM: f64 = 1000.0 / 25.4;
/// UNVERIFIED: direction letters. Y_PLUS moves away from the home corner (towards the front of the machine).
pub const X_PLUS: u8 = b'B';
pub const X_MINUS: u8 = b'T';
pub const Y_PLUS: u8 = b'R';
pub const Y_MINUS: u8 = b'L';
/// UNVERIFIED: diagonal move (both axes, in the directions last set), beam down (on) and up (off).
pub const DIAGONAL: u8 = b'M';
pub const BEAM_ON: u8 = b'D';
pub const BEAM_OFF: u8 = b'U';
/// UNVERIFIED: command words.
pub const CMD_START: &[u8] = b"I";
pub const CMD_SPEED_END: &[u8] = b"N";
pub const CMD_COMPACT: &[u8] = b"S1E";
pub const CMD_EXECUTE: &[u8] = b"S1P\n";
pub const CMD_FINISH: &[u8] = b"FNSE-\n";
pub const CMD_HOME: &[u8] = b"IPP\n";
pub const CMD_RESET: &[u8] = b"I*\n";
pub const CMD_PAUSE: &[u8] = b"PN!\n";
pub const CMD_RESUME: &[u8] = b"PN&\n";

/// UNVERIFIED: travel speed of laser-off moves, used only for time estimates and by the pretend board.
pub const RAPID_MM_S: f64 = 100.0;
/// UNVERIFIED: the top cutting speed reported as $110/$111 (mm/min). A careful value for a stock K40.
pub const TOP_SPEED_MM_MIN: f64 = 18_000.0;
/// BurnWorks's power scale on a K40: S1000 is "beam on". The real power is the machine's knob.
pub const S_FULL: f64 = 1000.0;
/// The bed of a stock K40 (mm), the default until the owner types theirs.
pub const DEFAULT_BED_MM: [f64; 2] = [300.0, 200.0];
/// A packet is sent at most this many times when the board reports a CRC error.
pub const TRIES: u32 = 5;
/// How many times the reset is sent after STOP while waiting for the board to answer.
pub const STOP_SENDS: u32 = 10;
/// After this many status answers BurnWorks does not know (before the board was identified), it is refused.
pub const STRANGE_LIMIT: u32 = 20;
/// A rough time for Home, for when the board never reports finished.
pub const HOME_SECONDS: f64 = 20.0;

/// Shown when a K40 job would turn the beam on while `FIRE_CONFIRMED` is false.
pub const FIRE_LOCKED: &str = "burning on a K40 is locked in this version of BurnWorks: its K40 support has not been checked on a real K40 yet, so the beam is never turned on. Home, jogging and framing with the laser off work, to check the machine moves the right way. How to fix it: use the Practice K40 to try jobs; burning will be unlocked once K40 support is confirmed on a real machine";

/// One board model's speed formula: the speed code is 65536 - (`base` + `per_ms` x the time of one step in ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardModel { pub name: &'static str, pub base: f64, pub per_ms: f64 }

/// UNVERIFIED: the M2 Nano board.
pub const M2: BoardModel = BoardModel { name: "M2", base: 5120.0, per_ms: 11148.0 };
/// The boards BurnWorks knows. Any other name is refused.
pub const MODELS: &[BoardModel] = &[M2];
/// UNVERIFIED: acceleration digit of the speed code: 1 up to the first speed (mm/s), 2 up to the second, and so on.
pub const ACCEL_BANDS: [f64; 3] = [25.4, 60.0, 127.0];

pub fn model(name: &str) -> Option<&'static BoardModel> { MODELS.iter().find(|m| m.name.eq_ignore_ascii_case(name.trim())) }

/// True for a firmware name a K40 link reports (see `Firmware::name`).
pub fn is_k40(firmware_name: &str) -> bool { firmware_name.starts_with("K40 ") }

/// What the app shows in the power fields while a K40 is connected.
pub const POWER_NOTE: &str = "On a K40 the laser power is set with the knob or the digital panel on the machine, not by BurnWorks. BurnWorks only switches the beam on and off: any power above 0% burns at the machine's setting, and 0% leaves the beam off. Speed is set by BurnWorks. Shades in pictures need dithering (the beam cannot be dimmed from here).";

// ---------------------------------------------------------------------------------------------------------------
// Encoding

/// CRC-8 over the payload.
pub fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |c, &b| (0..8).fold(c ^ b, |x, _| if x & 1 != 0 { (x >> 1) ^ CRC_POLY } else { x >> 1 }))
}

/// A whole packet for up to 30 command bytes (the rest is padding). None: too long.
pub fn packet(payload: &[u8]) -> Option<[u8; PACKET_LEN]> {
    if payload.len() > PAYLOAD { return None; }
    let mut p = [PAD; PACKET_LEN];
    p[..2].copy_from_slice(&PACKET_HEAD);
    p[2..2 + payload.len()].copy_from_slice(payload);
    p[32] = PACKET_MID;
    p[33] = crc8(&p[2..32]);
    Some(p)
}

/// What the board itself receives from one packet, when the CH341's maker's driver library does the USB part (it
/// adds the chip's own framing): the 0x00, the 30 command bytes and the CRC. UNVERIFIED: in `packet`, the two 0xA6
/// bytes (`PACKET_HEAD[0]`, `PACKET_MID`) are taken to be the CH341's "EPP write" command that starts each 32-byte USB
/// chunk (31 data bytes after it), so 32 board bytes travel as A6 + 31 bytes, then A6 + the last byte.
pub fn board_bytes(p: &[u8; PACKET_LEN]) -> [u8; 32] {
    let mut b = [0u8; 32];
    b[0] = p[1];
    b[1..31].copy_from_slice(&p[2..32]);
    b[31] = p[33];
    b
}
/// UNVERIFIED: where the board's status byte is in what the driver library's status call gives back.
pub const LIBRARY_STATUS_INDEX: usize = STATUS_INDEX;
/// The CH341's parallel-port mode for the driver library (EPP).
pub const LIBRARY_MODE: u32 = CH341_EPP_MODE as u32;

/// Splits a command stream into packet payloads. A newline ends a packet (the board stops reading it there); a
/// group longer than 30 bytes fills whole packets first.
pub fn packets(stream: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![];
    for group in stream.split_inclusive(|&b| b == b'\n') {
        for c in group.chunks(PAYLOAD) { out.push(c.to_vec()); }
    }
    out
}

/// A distance in steps, the board's way: 255 is 'z' (repeated), 52..254 three digits, 26..51 '|' and a letter,
/// 1..25 'a' to 'y', 0 nothing.
pub fn distance(n: u64) -> Vec<u8> {
    let mut v = vec![b'z'; (n / 255) as usize];
    let r = (n % 255) as u8;
    match r {
        0 => {}
        1..=25 => v.push(b'a' + r - 1),
        26..=51 => { v.push(b'|'); v.push(b'a' + r - 26); }
        _ => v.extend(format!("{r:03}").bytes()),
    }
    v
}

/// The speed value for a cutting speed (mm/s). None: not a speed this board can do.
pub fn speed_value(m: &BoardModel, mm_s: f64) -> Option<u16> {
    if !(mm_s.is_finite() && mm_s > 0.0) { return None; }
    let step_ms = 25.4 / mm_s; // one step of 1/1000 inch at this speed, in milliseconds
    let v = (m.base + m.per_ms * step_ms).round();
    if !(1.0..65536.0).contains(&v) { return None; }
    Some((65536.0 - v) as u16)
}
/// The slowest cutting speed the board can do (mm/s).
pub fn min_speed(m: &BoardModel) -> f64 { 25.4 * m.per_ms / (65535.0 - m.base) }
pub fn accel(mm_s: f64) -> u8 { 1 + ACCEL_BANDS.iter().filter(|&&b| mm_s > b).count() as u8 }

/// The speed code: "CV", the value as two 3-digit bytes, the acceleration digit, nine zeros, then "C" for cutting or
/// "G" and the 3-digit raster step (in steps) for engraving line by line.
pub fn speed_code(m: &BoardModel, mm_s: f64, raster_step: Option<u32>) -> Option<String> {
    let v = speed_value(m, mm_s)?;
    let tail = match raster_step { None => "C".to_string(), Some(s) if (1..=999).contains(&s) => format!("G{s:03}"), Some(_) => return None };
    Some(format!("CV{:03}{:03}{}000000000{tail}", v >> 8, v & 0xFF, accel(mm_s)))
}
/// Reads a speed code back: (mm/s, raster step). Used by the pretend board.
pub fn read_speed_code(m: &BoardModel, code: &[u8]) -> Option<(f64, Option<u32>)> {
    let s = std::str::from_utf8(code).ok()?;
    let s = s.strip_prefix("CV")?;
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<u32>().ok();
    let v = num(0, 3)? * 256 + num(3, 6)?;
    if s.get(7..16)? != "000000000" { return None; }
    let raster = match s.get(16..17)? { "C" => None, "G" => Some(num(17, 20)?), _ => return None };
    let ticks = 65536.0 - v as f64;
    let step_ms = (ticks - m.base) / m.per_ms;
    if !(step_ms > 0.0) { return None; }
    Some((25.4 / step_ms, raster))
}

fn axis_move(n: i64, plus: u8, minus: u8) -> Vec<u8> {
    if n == 0 { return vec![]; }
    let mut v = vec![if n > 0 { plus } else { minus }];
    v.extend(distance(n.unsigned_abs()));
    v
}
/// A laser-off move straight away, outside cutting mode: "I", the X and Y moves, "S1P".
pub fn rapid(dx: i64, dy: i64) -> Vec<u8> {
    let mut v = CMD_START.to_vec();
    v.extend(axis_move(dx, X_PLUS, X_MINUS));
    v.extend(axis_move(dy, Y_PLUS, Y_MINUS));
    v.extend(CMD_EXECUTE);
    v
}

/// A straight line in cutting mode, by `dx`, `dy` steps: runs of straight and diagonal steps as close to the line
/// as whole steps allow. `dirs` remembers the X and Y directions last set (true: plus), so they are only set again
/// when they change.
pub fn compact_line(dx: i64, dy: i64, dirs: &mut [Option<bool>; 2]) -> Vec<u8> {
    let (ax, ay) = (dx.unsigned_abs(), dy.unsigned_abs());
    let letters = [if dx >= 0 { X_PLUS } else { X_MINUS }, if dy >= 0 { Y_PLUS } else { Y_MINUS }];
    let want = [dx >= 0, dy >= 0];
    let mut v = vec![];
    let straight = |v: &mut Vec<u8>, a: usize, n: u64, dirs: &mut [Option<bool>; 2]| { if n > 0 { v.push(letters[a]); v.extend(distance(n)); dirs[a] = Some(want[a]); } };
    if ay == 0 { straight(&mut v, 0, ax, dirs); return v; }
    if ax == 0 { straight(&mut v, 1, ay, dirs); return v; }
    let major = if ax >= ay { 0 } else { 1 };
    let (maj, min) = (ax.max(ay) as i128, ax.min(ay) as i128);
    // Runs of (diagonal?, steps).
    let mut runs: Vec<(bool, u64)> = vec![];
    let mut err: i128 = 0;
    for _ in 0..maj {
        err += min;
        let diag = 2 * err >= maj;
        if diag { err -= maj; }
        match runs.last_mut() { Some(r) if r.0 == diag => r.1 += 1, _ => runs.push((diag, 1)) }
    }
    for (diag, n) in runs {
        if diag {
            for a in 0..2 { if dirs[a] != Some(want[a]) { v.push(letters[a]); dirs[a] = Some(want[a]); } }
            v.push(DIAGONAL);
            v.extend(distance(n));
        } else {
            straight(&mut v, major, n, dirs);
        }
    }
    v
}

fn no(why: impl Into<String>) -> Refusal { Refusal::Unsupported(why.into()) }

/// A bed size BurnWorks accepts (mm, both sides 10 to 2000).
pub fn valid_bed(b: [f64; 2]) -> Option<[f64; 2]> { b.iter().all(|v| v.is_finite() && (10.0..=2000.0).contains(v)).then_some(b) }
fn bed_steps(bed: [f64; 2]) -> [i64; 2] { [(bed[0] * STEPS_PER_MM).floor() as i64, (bed[1] * STEPS_PER_MM).floor() as i64] }

/// BurnWorks's X, Y (mm, Y up from the front) to board steps from the home corner (back left, Y towards the front).
pub fn to_steps(x: f64, y: f64, bed: [f64; 2]) -> Result<[i64; 2], Refusal> {
    if !(x.is_finite() && y.is_finite()) || x < -0.0005 || y < -0.0005 || x > bed[0] + 0.0005 || y > bed[1] + 0.0005 {
        return Err(no(format!("X{x:.3} Y{y:.3} is outside the K40's bed ({:.0} x {:.0} mm). How to fix it: move the design onto the bed, or set the right bed size in the K40 settings", bed[0], bed[1])));
    }
    let lim = bed_steps(bed);
    Ok([((x * STEPS_PER_MM).round() as i64).clamp(0, lim[0]), (((bed[1] - y) * STEPS_PER_MM).round() as i64).clamp(0, lim[1])])
}
/// Board steps back to BurnWorks's millimetres.
pub fn to_mm(p: [i64; 2], bed: [f64; 2]) -> [f64; 2] { [p[0] as f64 / STEPS_PER_MM, bed[1] - p[1] as f64 / STEPS_PER_MM] }

// ---------------------------------------------------------------------------------------------------------------
// Turning checked G-code into a K40 job

/// A job in the board's language: the command stream, where it leaves the head, about how long it takes, and
/// whether it turns the beam on.
#[derive(Clone, Debug, PartialEq)]
pub struct K40Job { pub stream: Vec<u8>, pub end: [i64; 2], pub seconds: f64, pub hot: bool }

/// Turns gated G-code lines (G21 G90 G54, G0/G1 with X Y F S, M3/M4/M5) into a K40 job, starting with the head at
/// `start` (steps). Lines with the beam on become cutting-mode moves at their speed; everything else moves with the
/// beam off. `may_fire` false: any line that would turn the beam on refuses the whole job.
pub fn build_job(lines: &[String], start: [i64; 2], bed: [f64; 2], max_s: f64, m: &BoardModel, may_fire: bool) -> Result<K40Job, Refusal> {
    let mut out: Vec<u8> = vec![];
    let mut pos = start;
    let (mut cutting, mut on): (Option<f64>, bool) = (None, false);
    let mut dirs = [None; 2];
    let (mut rapid_mode, mut beam, mut s, mut f) = (true, false, 0.0f64, 0.0f64);
    let (mut seconds, mut hot_any) = (0.0f64, false);
    let top = TOP_SPEED_MM_MIN / 60.0;
    let leave = |out: &mut Vec<u8>, cutting: &mut Option<f64>, on: &mut bool| {
        if cutting.is_some() { if *on { out.push(BEAM_OFF); } out.extend(CMD_FINISH); }
        *cutting = None;
        *on = false;
    };
    for line in lines {
        let (mut nx, mut ny, mut dwell) = (None, None, false);
        for (l, v) in words(line)? {
            match l {
                'G' if v == 0.0 => rapid_mode = true,
                'G' if v == 1.0 => rapid_mode = false,
                'G' if v == 4.0 => dwell = true,
                'G' if [17.0, 21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                'M' if v == 3.0 || v == 4.0 => beam = true,
                'M' if v == 5.0 || v == 2.0 || v == 30.0 => beam = false,
                // Air assist on a stock K40 is a pump switched by hand.
                'M' if v == 7.0 || v == 8.0 || v == 9.0 => {}
                'S' => s = v,
                'F' => f = v,
                'X' => nx = Some(v),
                'Y' => ny = Some(v),
                'P' | 'N' => {}
                _ => return Err(no(format!("{l}{v} in a job on K40 lasers (only straight moves in millimetres). How to fix it: make the job in BurnWorks without it"))),
            }
        }
        if !(0.0..=max_s).contains(&s) { return Err(Refusal::OverPower { s, max: max_s }); }
        let hot = beam && s > 0.0;
        if dwell {
            if hot { return Err(no("a wait with the laser on, on K40 lasers. How to fix it: remove the G4 wait")); }
            continue;
        }
        if nx.is_none() && ny.is_none() { continue; }
        let here = to_mm(pos, bed);
        let t = to_steps(nx.unwrap_or(here[0]), ny.unwrap_or(here[1]), bed)?;
        let (dx, dy) = (t[0] - pos[0], t[1] - pos[1]);
        let mm = ((dx * dx + dy * dy) as f64).sqrt() / STEPS_PER_MM;
        if hot && !rapid_mode {
            if !may_fire { return Err(no(FIRE_LOCKED)); }
            let sp = f / 60.0;
            if !(sp.is_finite() && sp > 0.0) { return Err(no("a cut without a speed (F) on K40 lasers. How to fix it: give the layer a speed")); }
            if sp < min_speed(m) { return Err(no(format!("{:.1} mm/s is slower than the K40 board can cut (at least {:.1} mm/s). How to fix it: raise the layer's speed", sp, min_speed(m)))); }
            if sp > top + 1e-9 { return Err(no(format!("{sp:.0} mm/s is faster than BurnWorks lets a K40 cut ({top:.0} mm/s). How to fix it: lower the layer's speed"))); }
            if cutting != Some(sp) {
                leave(&mut out, &mut cutting, &mut on);
                let code = speed_code(m, sp, None).ok_or_else(|| no(format!("{sp:.1} mm/s on this K40 board")))?;
                out.extend(CMD_START);
                out.extend(code.bytes());
                out.extend(CMD_SPEED_END);
                out.extend(CMD_COMPACT);
                cutting = Some(sp);
                dirs = [None; 2];
            }
            if !on { out.push(BEAM_ON); on = true; }
            out.extend(compact_line(dx, dy, &mut dirs));
            seconds += mm / sp;
            hot_any = true;
        } else if dx != 0 || dy != 0 {
            match cutting {
                // A laser-off feed move between cuts at the same speed stays in cutting mode.
                Some(sp) if !rapid_mode => {
                    if on { out.push(BEAM_OFF); on = false; }
                    out.extend(compact_line(dx, dy, &mut dirs));
                    seconds += mm / sp;
                }
                _ => {
                    leave(&mut out, &mut cutting, &mut on);
                    out.extend(rapid(dx, dy));
                    seconds += mm / RAPID_MM_S;
                }
            }
        }
        pos = t;
    }
    leave(&mut out, &mut cutting, &mut on);
    if out.is_empty() { return Err(no("a job with no moves. How to fix it: add something to burn")); }
    Ok(K40Job { stream: out, end: pos, seconds, hot: hot_any })
}

// ---------------------------------------------------------------------------------------------------------------
// Transport

/// Packets to the board and its status. Each call may take a few milliseconds (USB), never long.
pub trait Transport: Send {
    fn write_packet(&mut self, p: &[u8; PACKET_LEN]) -> Result<(), String>;
    /// Asks for the status and gives the status byte.
    fn read_status(&mut self) -> Result<u8, String>;
}

// ---------------------------------------------------------------------------------------------------------------
// Pretend board

/// One cut the pretend board made: from, to (steps) and speed (mm/s). Straight cuts in a row are joined.
#[derive(Clone, Debug, PartialEq)]
pub struct SimCut { pub from: [i64; 2], pub to: [i64; 2], pub speed: f64 }

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok { Start, Speed(f64), SpeedEnd, Compact, Execute, Finish, Home, Dir(u8), Diag, On, Off, Dist(u64) }

#[derive(Clone, Copy)]
struct Seg { from: [i64; 2], t1: Instant, hot: bool }

/// A pretend K40 board, faithful to the protocol as this file speaks it. It checks every packet's frame and CRC,
/// reads the commands, moves its head (at real speed in real-time mode, for the practice K40), records cuts and
/// travels, and answers status like the board: CRC error after a damaged packet, busy while its buffer is full,
/// finished when it has nothing left to do, otherwise OK. It can spoil packets or report a fixed status to test the
/// bad cases.
pub struct K40Sim {
    model: &'static BoardModel,
    pub realtime: bool,
    /// Fast mode: commands run per status read.
    pub steps: usize,
    /// Commands it holds before it reports busy.
    pub capacity: usize,
    pub bed: [i64; 2],
    partial: Vec<u8>,
    queue: VecDeque<Tok>,
    pub pos: [i64; 2],
    pub beam: bool,
    pub cutting: bool,
    speed: f64,
    dir: [bool; 2],
    axis: u8,
    pending_rapid: [i64; 2],
    pub paused: bool,
    seg: Option<Seg>,
    pub cuts: Vec<SimCut>,
    pub travels: Vec<[i64; 2]>,
    pub packets: usize,
    pub crc_errors: usize,
    pub resets: usize,
    pub homes: usize,
    pub pauses: usize,
    pub sent_while_busy: usize,
    pub errors: Vec<String>,
    /// Spoils the next n packets.
    pub garble_next: u32,
    /// Reports this status instead of the real one.
    pub status_override: Option<u8>,
    /// The next n status reads fail.
    pub fail_reads: u32,
    crc_pending: bool,
}

impl Default for K40Sim { fn default() -> Self { Self::new() } }

impl K40Sim {
    pub fn new() -> K40Sim {
        K40Sim { model: &M2, realtime: false, steps: 6, capacity: 200, bed: bed_steps(DEFAULT_BED_MM), partial: vec![], queue: VecDeque::new(), pos: [0, 0], beam: false, cutting: false, speed: 10.0, dir: [true, true], axis: 0, pending_rapid: [0, 0], paused: false, seg: None, cuts: vec![], travels: vec![], packets: 0, crc_errors: 0, resets: 0, homes: 0, pauses: 0, sent_while_busy: 0, errors: vec![], garble_next: 0, status_override: None, fail_reads: 0, crc_pending: false }
    }
    /// The practice K40: moves take as long as on a real machine.
    pub fn realtime() -> K40Sim { K40Sim { realtime: true, capacity: 120, ..Self::new() } }
    fn moving(&self) -> bool { self.seg.is_some_and(|s| s.t1 > Instant::now()) }
    /// The beam is burning right now.
    pub fn beam_on(&self) -> bool { if self.realtime { self.seg.is_some_and(|s| s.hot && s.t1 > Instant::now()) } else { self.beam && self.cutting } }
    /// Where the head is now (part way along a move in real-time mode).
    pub fn here(&self) -> [i64; 2] {
        match self.seg {
            Some(s) if s.t1 > Instant::now() => {
                // Distance done is not tracked exactly; the start of the move is close enough for STOP.
                s.from
            }
            _ => self.pos,
        }
    }
    pub fn waiting(&self) -> usize { self.queue.len() + self.partial.len() }

    fn halt(&mut self) {
        if self.moving() { self.pos = self.here(); }
        self.seg = None;
        self.queue.clear();
        self.partial.clear();
        self.beam = false;
        self.cutting = false;
        self.paused = false;
        self.pending_rapid = [0, 0];
        self.resets += 1;
    }

    fn go(&mut self, d: [i64; 2], speed: f64, hot: bool) {
        let from = self.pos;
        let to = [from[0] + d[0], from[1] + d[1]];
        if to[0] < 0 || to[1] < 0 || to[0] > self.bed[0] || to[1] > self.bed[1] { self.errors.push(format!("the head would leave the bed: {to:?}")); }
        if hot {
            let joined = self.cuts.last_mut().filter(|c| c.to == from && c.speed == speed && (c.to[0] - c.from[0]) * d[1] == (c.to[1] - c.from[1]) * d[0] && (c.to[0] - c.from[0]) * d[0] + (c.to[1] - c.from[1]) * d[1] > 0);
            match joined { Some(c) => c.to = to, None => self.cuts.push(SimCut { from, to, speed }) }
        } else {
            self.travels.push(to);
        }
        self.pos = to;
        if self.realtime {
            let mm = ((d[0] * d[0] + d[1] * d[1]) as f64).sqrt() / STEPS_PER_MM;
            let t0 = self.seg.map_or(Instant::now(), |s| s.t1.max(Instant::now()));
            self.seg = Some(Seg { from, t1: t0 + Duration::from_secs_f64(mm / speed.max(0.1)), hot });
        }
    }

    fn run(&mut self, t: Tok) {
        match t {
            Tok::Start => { if !self.cutting { self.pending_rapid = [0, 0]; } }
            Tok::Speed(v) => self.speed = v,
            Tok::SpeedEnd => {}
            Tok::Compact => { self.cutting = true; self.beam = false; }
            Tok::Execute => { let d = std::mem::take(&mut self.pending_rapid); if d != [0, 0] { self.go(d, RAPID_MM_S, false); } }
            Tok::Finish => { self.cutting = false; self.beam = false; }
            Tok::Home => { self.cutting = false; self.beam = false; let d = [-self.pos[0], -self.pos[1]]; self.homes += 1; if d != [0, 0] { self.go(d, RAPID_MM_S, false); } }
            Tok::Dir(l) => {
                let (a, plus) = match l { X_PLUS => (0, true), X_MINUS => (0, false), Y_PLUS => (1, true), _ => (1, false) };
                self.dir[a] = plus;
                self.axis = a as u8;
            }
            Tok::Diag => self.axis = 2,
            Tok::On => { if self.cutting { self.beam = true; } else { self.errors.push("beam on outside cutting mode".into()); } }
            Tok::Off => self.beam = false,
            Tok::Dist(n) => {
                let n = n as i64;
                let sx = if self.dir[0] { n } else { -n };
                let sy = if self.dir[1] { n } else { -n };
                let d = match self.axis { 0 => [sx, 0], 1 => [0, sy], _ => [sx, sy] };
                if self.cutting { let (sp, hot) = (self.speed, self.beam); self.go(d, sp, hot); } else { self.pending_rapid[0] += d[0]; self.pending_rapid[1] += d[1]; }
            }
        }
    }

    /// Runs commands: in real time, each as its move before it ends; in fast mode, `steps` of them at once.
    fn advance(&mut self) {
        if self.paused { return; }
        let mut n = 0;
        while let Some(&t) = self.queue.front() {
            if self.realtime { if self.moving() { break; } } else if n >= self.steps { break; }
            self.queue.pop_front();
            self.run(t);
            n += 1;
        }
    }

    /// Reads whole commands out of the bytes received so far.
    fn parse(&mut self) {
        let b = std::mem::take(&mut self.partial);
        let mut i = 0;
        while i < b.len() {
            let left = b.len() - i;
            let num3 = |j: usize| std::str::from_utf8(&b[j..j + 3]).ok().and_then(|s| s.parse::<u64>().ok());
            let (tok, n) = match b[i] {
                b'\n' => (None, 1),
                b'I' => match b.get(i + 1) {
                    None => break,
                    Some(b'P') => { if left < 3 { break; } if b[i + 2] == b'P' { (Some(Tok::Home), 3) } else { self.errors.push("IP?".into()); (None, 1) } }
                    _ => (Some(Tok::Start), 1),
                },
                b'C' => {
                    if left < 19 { break; }
                    let len = if b[i + 18] == b'G' { 21 } else { 19 };
                    if left < len { break; }
                    match read_speed_code(self.model, &b[i..i + len]) { Some((v, _)) => (Some(Tok::Speed(v)), len), None => { self.errors.push("bad speed code".into()); (None, 1) } }
                }
                b'N' => (Some(Tok::SpeedEnd), 1),
                b'S' => { if left < 3 { break; } match &b[i..i + 3] { b"S1E" => (Some(Tok::Compact), 3), b"S1P" => (Some(Tok::Execute), 3), _ => { self.errors.push("S??".into()); (None, 1) } } }
                b'F' => { if left < 5 { break; } if &b[i..i + 5] == b"FNSE-" { (Some(Tok::Finish), 5) } else { self.errors.push("F????".into()); (None, 1) } }
                X_PLUS | X_MINUS | Y_PLUS | Y_MINUS => (Some(Tok::Dir(b[i])), 1),
                DIAGONAL => (Some(Tok::Diag), 1),
                BEAM_ON => (Some(Tok::On), 1),
                BEAM_OFF => (Some(Tok::Off), 1),
                b'a'..=b'y' => (Some(Tok::Dist((b[i] - b'a' + 1) as u64)), 1),
                b'z' => (Some(Tok::Dist(255)), 1),
                b'|' => { if left < 2 { break; } (Some(Tok::Dist(26 + b[i + 1].wrapping_sub(b'a') as u64)), 2) }
                b'0'..=b'9' => { if left < 3 { break; } match num3(i) { Some(v) => (Some(Tok::Dist(v)), 3), None => { self.errors.push("bad number".into()); (None, 1) } } }
                c => { self.errors.push(format!("unknown command byte {c:02X}")); (None, 1) }
            };
            if let Some(t) = tok { self.queue.push_back(t); }
            i += n;
        }
        self.partial = b[i..].to_vec();
    }
    fn busy(&self) -> bool { self.queue.len() > self.capacity }
}

impl Transport for K40Sim {
    fn write_packet(&mut self, p: &[u8; PACKET_LEN]) -> Result<(), String> {
        self.packets += 1;
        let mut p = *p;
        if self.garble_next > 0 { self.garble_next -= 1; p[5] ^= 0x20; }
        if p[..2] != PACKET_HEAD || p[32] != PACKET_MID || crc8(&p[2..32]) != p[33] { self.crc_pending = true; self.crc_errors += 1; return Ok(()); }
        let payload = &p[2..32];
        let used = match payload.iter().position(|&b| b == b'\n') { Some(i) => &payload[..=i], None => payload };
        // The reset, pause and resume act as soon as they arrive, ahead of everything waiting.
        if used.starts_with(b"I*") { self.halt(); return Ok(()); }
        if used == CMD_PAUSE { self.paused = true; self.pauses += 1; return Ok(()); }
        if used == CMD_RESUME { self.paused = false; return Ok(()); }
        if self.busy() { self.sent_while_busy += 1; }
        self.partial.extend_from_slice(used);
        self.parse();
        Ok(())
    }
    fn read_status(&mut self) -> Result<u8, String> {
        if self.fail_reads > 0 { self.fail_reads -= 1; return Err("the USB read failed".into()); }
        self.advance();
        if std::mem::take(&mut self.crc_pending) { return Ok(STATUS_CRC); }
        if let Some(s) = self.status_override { return Ok(s); }
        Ok(if self.busy() { STATUS_BUSY } else if self.queue.is_empty() && self.partial.is_empty() && !self.moving() { STATUS_FINISHED } else { STATUS_OK })
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The link

#[derive(Clone, Copy, Debug, PartialEq)]
enum RunKind { Job, Move, Home }

/// Something sent and not yet done: what, packets in all and sent, whether it burns, about how long it takes, when
/// it started, and "finished" answers since its last packet went (counted at least `idle_gap` apart).
struct Run { kind: RunKind, total: usize, sent: usize, hot: bool, seconds: f64, started: Instant, done_reads: u32, last_done: Option<Instant>, warned: bool }

/// After STOP: resets sent, when last, and calm answers since.
struct StopFollow { sends: u32, last: Instant, calm: u32 }

/// A K40 board, spoken to through a `Transport`. Reports itself in GRBL's terms (see controller.rs).
pub struct K40Link<T: Transport> {
    pub transport: T,
    model: Option<&'static BoardModel>,
    bed: Option<[f64; 2]>,
    fire_allowed: bool,
    pub gate: Gate,
    pub settings: BTreeMap<u32, f64>,
    pub firmware: Firmware,
    identified: bool,
    strange: u32,
    /// Where the head is (steps from home), or None until Home.
    pos: Option<[i64; 2]>,
    shown: [f64; 3],
    out: VecDeque<Vec<u8>>,
    tries: u32,
    run: Option<Run>,
    paused: bool,
    stopped: bool,
    follow: Option<StopFollow>,
    lost: bool,
    heard: Instant,
    last_read: Option<Instant>,
    /// Status is read this often while nothing is happening (always while something is).
    pub status_every: Duration,
    /// How long to wait for the board to answer after a reset before sending it again.
    pub stop_gap: Duration,
    /// "Finished" answers only count when at least this far apart.
    pub idle_gap: Duration,
    /// At most this many packets go per poll, so STOP is never held up.
    pub per_poll: usize,
    pub events: Vec<Event>,
}

impl<T: Transport> K40Link<T> {
    /// A real board (or anything else that is not the practice K40): the beam is only ever turned on when
    /// `FIRE_CONFIRMED` is true. `model`: the board's name (M2). `bed`: its size in mm (width, depth).
    pub fn new(transport: T, model_name: &str, bed: [f64; 2]) -> Self { Self::with(transport, model_name, bed, FIRE_CONFIRMED) }

    fn with(transport: T, model_name: &str, bed: [f64; 2], fire_allowed: bool) -> Self {
        let m = model(model_name);
        let firmware = match m {
            Some(m) => Firmware::K40(format!("{} board (waiting for it to answer)", m.name)),
            None => Firmware::NotSupported(format!("a K40 board called \"{}\", which BurnWorks does not know (it knows: {})", model_name.trim(), MODELS.iter().map(|m| m.name).collect::<Vec<_>>().join(", "))),
        };
        K40Link { transport, model: m, bed: valid_bed(bed), fire_allowed, gate: Gate::new(), settings: BTreeMap::new(), firmware, identified: false, strange: 0, pos: None, shown: [0.0; 3], out: VecDeque::new(), tries: 0, run: None, paused: false, stopped: false, follow: None, lost: false, heard: Instant::now(), last_read: None, status_every: Duration::from_millis(50), stop_gap: Duration::from_millis(200), idle_gap: Duration::from_millis(100), per_poll: 8, events: vec![] }
    }

    fn refused(&self) -> Option<String> { if let Firmware::NotSupported(n) = &self.firmware { Some(n.clone()) } else { None } }
    pub fn is_stopped(&self) -> bool { self.stopped }
    pub fn clear_stop(&mut self) { self.stopped = false; }
    pub fn busy(&self) -> bool { self.run.is_some() || !self.out.is_empty() }
    pub fn job_progress(&self) -> Option<(usize, usize)> { self.run.as_ref().filter(|r| r.kind == RunKind::Job).map(|r| (r.sent, r.total)) }
    pub fn homed(&self) -> bool { self.pos.is_some() }
    pub fn quiet_for(&self) -> Duration { self.heard.elapsed() }

    /// EMERGENCY STOP: never waits. Sends the board's reset at once, drops everything waiting, and keeps sending the
    /// reset from `poll` until the board answers again. Position is unknown afterwards (Home again).
    pub fn stop(&mut self) {
        self.out.clear();
        self.run = None;
        self.paused = false;
        self.stopped = true;
        self.pos = None;
        self.tries = 0;
        self.gate.after_reset();
        let r = self.send_reset();
        self.follow = Some(StopFollow { sends: 1, last: Instant::now(), calm: 0 });
        self.events.push(match r {
            Ok(()) => Event::Stopped,
            Err(e) => Event::Lost(format!("STOP could not be sent: {e}. How to fix it: press the K40's emergency stop or switch the laser off now.")),
        });
    }
    fn send_reset(&mut self) -> Result<(), String> {
        let p = packet(CMD_RESET).ok_or("reset packet")?;
        self.transport.write_packet(&p)
    }

    /// Nothing runs, STOP was confirmed, the board answered, the bed size is set and the head was homed.
    pub fn ready_to_start(&self) -> Result<(), Refusal> {
        if let Some(n) = self.refused() { return Err(no(format!("this laser has {n}, which BurnWorks cannot control"))); }
        if self.stopped || self.busy() { return Err(no("the laser is stopped or busy")); }
        if self.follow.is_some() { return Err(no("the K40 has not answered since STOP yet; wait a moment and try again. How to fix it: if this stays, switch the laser off and on")); }
        if !self.identified { return Err(no("the K40 board has not answered yet; wait a moment and try again. How to fix it: if this stays, check the USB cable and that the laser is switched on")); }
        if self.bed.is_none() { return Err(no("the K40's bed size is not set. How to fix it: type the bed size in the K40 settings (a stock K40 is 300 x 200 mm), then connect again")); }
        if self.pos.is_none() { return Err(no("BurnWorks does not know where the head is (a K40 does not report it). How to fix it: press Home first")); }
        Ok(())
    }

    pub fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let used = |s: &str| s.lines().map(str::trim).any(|l| !l.is_empty() && !l.starts_with(';'));
        if used(start) || used(end) { return Err(no("start and end scripts on K40 lasers (not available). How to fix it: empty them in the device settings")); }
        if self.gate.max_s().ok_or(Refusal::MaxPowerUnknown)? != job.max_s() { return Err(no("the job was made for a different 100% value")); }
        let lines: Vec<String> = job.gcode().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        self.begin(&lines)
    }

    /// A G-code file made elsewhere: gated and turned into a job whole before anything is sent.
    pub fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let lines: Vec<String> = file.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        if let Some(l) = lines.iter().find(|l| l.starts_with('$')) { return Err(no(format!("{l} in a file on K40 lasers (only G-code moves). How to fix it: remove it from the file"))); }
        if lines.is_empty() { return Err(no("the file has no commands")); }
        self.begin(&lines)
    }

    fn begin(&mut self, lines: &[String]) -> Result<(), Refusal> {
        let mut g = self.gate.clone();
        let lines = lines.iter().map(|l| g.check(l)).collect::<Result<Vec<_>, _>>()?;
        let max = g.max_s().ok_or(Refusal::MaxPowerUnknown)?.get();
        let (Some(bed), Some(m), Some(start)) = (self.bed, self.model, self.pos) else { return Err(no("the K40 is not ready")); };
        let job = build_job(&lines, start, bed, max, m, self.fire_allowed)?;
        if g.laser_commanded_on() { return Err(no("a job that does not end with the laser off. How to fix it: end it with M5")); }
        self.gate = g;
        self.queue(RunKind::Job, &job.stream, job.hot, job.seconds);
        self.pos = Some(job.end);
        Ok(())
    }

    fn queue(&mut self, kind: RunKind, stream: &[u8], hot: bool, seconds: f64) {
        let ps = packets(stream);
        let n = ps.len();
        self.out.extend(ps);
        match &mut self.run {
            Some(r) if r.kind == kind => { r.total += n; r.seconds += seconds; r.done_reads = 0; r.last_done = None; }
            _ => self.run = Some(Run { kind, total: n, sent: 0, hot, seconds, started: Instant::now(), done_reads: 0, last_done: None, warned: false }),
        }
        self.paused = false;
    }

    /// GRBL-style lines from the Console, jogging and homing: laser-off moves, $J= jogs, $H, $$ and $I.
    pub fn send(&mut self, line: &str) -> Result<(), Refusal> {
        let t = line.trim();
        if t == "?" { return Ok(()); }
        let up = t.to_ascii_uppercase();
        match up.as_str() {
            "$$" => { for (k, v) in &self.settings { self.events.push(Event::Line(format!("${k}={v:.3}"))); } return Ok(()); }
            "$I" => { self.events.push(Event::Line(format!("[VER:{}]", self.firmware.name()))); return Ok(()); }
            _ => {}
        }
        if let Some(n) = self.refused() { return Err(no(format!("this laser has {n}, which BurnWorks cannot control"))); }
        if self.stopped { return Err(no("stopped: press Clear first")); }
        if !self.identified { return Err(no("the K40 board has not answered yet; wait a moment and try again")); }
        if self.run.as_ref().is_some_and(|r| r.kind != RunKind::Move) { return Err(no("the laser is busy: wait for it to finish (or press STOP), then send it")); }
        let mut g = self.gate.clone();
        let l = g.check(t)?;
        if up == "$H" {
            if self.run.is_some() { return Err(no("the head is still moving: wait for it to stop, then Home")); }
            self.pos = None;
            self.queue(RunKind::Home, CMD_HOME, false, HOME_SECONDS);
            return Ok(());
        }
        if up == "$X" { return Err(no("unlocking without homing on K40 lasers (a K40 does not report where its head is). How to fix it: press Home")); }
        let Some(bed) = self.bed else { return Err(no("the K40's bed size is not set. How to fix it: type it in the K40 settings, then connect again")) };
        let Some(from_steps) = self.pos else { return Err(no("BurnWorks does not know where the head is. How to fix it: press Home first")) };
        let from = to_mm(from_steps, bed);
        let target = if let Some(j) = up.strip_prefix("$J=") {
            let mut rel = false;
            let (mut x, mut y) = (None, None);
            for (c, v) in words(j)? {
                match c {
                    'G' if v == 91.0 => rel = true,
                    'G' if v == 90.0 || v == 53.0 || v == 21.0 => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    'F' => {} // the board travels at its own speed
                    _ => return Err(no(format!("jog {c}{v} on K40 lasers (only X and Y in millimetres). How to fix it: jog X and Y only"))),
                }
            }
            if rel { [from[0] + x.unwrap_or(0.0), from[1] + y.unwrap_or(0.0)] } else { [x.unwrap_or(from[0]), y.unwrap_or(from[1])] }
        } else if up.starts_with('$') {
            return Err(no(format!("{l} on K40 lasers (they have no settings to change from here; the bed size is in BurnWorks's K40 settings)")));
        } else {
            let w = words(&up)?;
            if w.iter().any(|&(c, v)| (c == 'M' && (v == 3.0 || v == 4.0)) || (c == 'S' && v > 0.0)) {
                return Err(no(format!("{l}: laser-on lines from the Console on K40 lasers (it only moves with the laser off). How to fix it: burn with a job instead")));
            }
            let (mut x, mut y) = (None, None);
            for &(c, v) in &w {
                match c {
                    'G' if v == 0.0 || v == 1.0 || [17.0, 21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                    'M' if v == 5.0 => {}
                    'S' | 'F' => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    _ => return Err(no(format!("{c}{v} on K40 lasers (the Console takes only laser-off moves in millimetres). How to fix it: use a job instead"))),
                }
            }
            if x.is_none() && y.is_none() { self.gate = g; return Ok(()); }
            [x.unwrap_or(from[0]), y.unwrap_or(from[1])]
        };
        let to = to_steps(target[0], target[1], bed)?;
        self.gate = g;
        let (dx, dy) = (to[0] - from_steps[0], to[1] - from_steps[1]);
        if dx == 0 && dy == 0 { return Ok(()); }
        let mm = ((dx * dx + dy * dy) as f64).sqrt() / STEPS_PER_MM;
        self.queue(RunKind::Move, &rapid(dx, dy), false, mm / RAPID_MM_S);
        self.pos = Some(to);
        Ok(())
    }

    /// Sends one short command now (ahead of anything waiting), again if the board reports a CRC error.
    fn send_now(&mut self, cmd: &[u8]) -> Result<(), String> {
        let p = packet(cmd).ok_or("command too long")?;
        for _ in 0..TRIES {
            self.transport.write_packet(&p)?;
            let s = self.transport.read_status()?;
            self.heard = Instant::now();
            if s != STATUS_CRC { return Ok(()); }
        }
        Err("the board kept reporting damaged packets".into())
    }
    pub fn pause(&mut self) {
        if self.stopped || self.paused || !self.run.as_ref().is_some_and(|r| r.kind == RunKind::Job) { return; }
        match self.send_now(CMD_PAUSE) { Ok(()) => self.paused = true, Err(e) => self.events.push(Event::Line(format!("Pause did not reach the K40 ({e}). Press STOP if it must stop."))) }
    }
    pub fn resume(&mut self) {
        if self.stopped || !self.paused { return; }
        match self.send_now(CMD_RESUME) { Ok(()) => self.paused = false, Err(e) => self.events.push(Event::Line(format!("Resume did not reach the K40 ({e})."))) }
    }
    /// Drops jog moves not sent yet (a move already sent runs to its end). The head's position is then not known.
    pub fn cancel_jog(&mut self) {
        let Some(r) = &self.run else { return };
        if r.kind != RunKind::Move || self.out.is_empty() { return; }
        self.out.clear();
        if let Some(r) = &mut self.run { r.total = r.sent; }
        // Where the unsent moves would have left the head no longer holds.
        self.pos = None;
        self.events.push(Event::Line("Jog cancelled. Press Home before the next move: BurnWorks no longer knows exactly where the head is.".into()));
    }

    fn link_lost(&mut self, e: String) {
        self.lost = true;
        self.out.clear();
        let burning = self.run.as_ref().is_some_and(|r| r.hot);
        self.run = None;
        self.pos = None;
        self.events.push(Event::Lost(format!("The K40 cannot be reached over USB: {e}.{}", if burning { " It may still be burning: press the K40's emergency stop or switch the laser off now." } else { "" })));
    }

    fn read(&mut self) -> Option<u8> {
        match self.transport.read_status() {
            Ok(s) => { self.heard = Instant::now(); self.last_read = Some(Instant::now()); Some(s) }
            Err(e) => { self.link_lost(e); None }
        }
    }

    fn known(s: u8) -> bool { [STATUS_OK, STATUS_CRC, STATUS_FINISHED, STATUS_BUSY].contains(&s) }

    fn learn_settings(&mut self) {
        let Some(bed) = self.bed else { return };
        for (k, v) in [(130, bed[0]), (131, bed[1]), (30, S_FULL), (31, 0.0), (32, 1.0), (110, TOP_SPEED_MM_MIN), (111, TOP_SPEED_MM_MIN), (22, 1.0)] { self.settings.insert(k, v); }
        self.gate.learn(&format!("$30={S_FULL}"));
        self.gate.learn("$32=1");
    }

    /// Call often: reads the status, follows up STOP, finishes what is done, sends more.
    pub fn poll(&mut self) {
        if self.lost || self.refused().is_some() { return; }
        let active = !self.out.is_empty() || self.run.is_some() || self.follow.is_some() || !self.identified;
        if !active && self.last_read.is_some_and(|t| t.elapsed() < self.status_every) { return; }
        let Some(s) = self.read() else { return };
        if !self.on_status(s) { return; }
        self.follow_stop(s);
        self.pump(s);
    }

    /// Takes in a status answer. False: not one BurnWorks knows.
    fn on_status(&mut self, s: u8) -> bool {
        if !Self::known(s) {
            if !self.identified {
                self.strange += 1;
                if self.strange >= STRANGE_LIMIT {
                    let n = format!("a board that answers in a way BurnWorks does not know (status {s})");
                    self.firmware = Firmware::NotSupported(n.clone());
                    self.out.clear();
                    self.events.push(Event::Line(format!("NOT SUPPORTED: {}", crate::grbl::not_supported_message(&n))));
                }
            } else if self.strange == 0 {
                self.strange = 1;
                self.events.push(Event::Line(format!("The K40 board gave a status BurnWorks does not know ({s}).")));
            }
            return false;
        }
        self.strange = 0;
        if !self.identified {
            self.identified = true;
            if let Some(m) = self.model { self.firmware = Firmware::K40(format!("{} board", m.name)); }
            self.learn_settings();
            self.events.push(Event::Line("The K40 board answered. Press Home before anything else: a K40 does not report where its head is.".into()));
        }
        let idle_gap = self.idle_gap;
        let paused = self.paused;
        let all_sent = self.out.is_empty();
        let Some(r) = &mut self.run else { return true };
        if all_sent && r.sent >= r.total {
            if s == STATUS_FINISHED && !paused {
                if r.last_done.is_none_or(|t| t.elapsed() >= idle_gap) { r.done_reads += 1; r.last_done = Some(Instant::now()); }
            } else { r.done_reads = 0; r.last_done = None; }
            let late = r.started.elapsed().as_secs_f64() >= r.seconds * 1.5 + 1.0;
            // A laser-off move also counts as done when the board is calm long after it should have ended (in case the
            // board does not report "finished" after them). A job never does: it may still be burning.
            let done = r.done_reads >= 2 || (r.kind != RunKind::Job && s == STATUS_OK && late);
            if done {
                let kind = r.kind;
                self.run = None;
                self.paused = false;
                match kind {
                    RunKind::Home => { self.pos = Some([0, 0]); self.events.push(Event::Line("Homed.".into())); }
                    RunKind::Job => self.events.push(Event::Finished),
                    RunKind::Move => {}
                }
            } else if r.kind == RunKind::Job && !r.warned && r.started.elapsed().as_secs_f64() > r.seconds * 2.0 + 30.0 {
                r.warned = true;
                self.events.push(Event::Line("The K40 has taken the whole job but has not reported that it finished, so BurnWorks cannot tell when the job ends. The laser counts as possibly on. How to fix it: wait for the head to stop, then press STOP to clear.".into()));
            }
        }
        true
    }

    fn follow_stop(&mut self, s: u8) {
        let Some(f) = &mut self.follow else { return };
        if s == STATUS_FINISHED || s == STATUS_OK { f.calm += 1; } else { f.calm = 0; }
        if f.calm >= 2 {
            self.follow = None;
            self.events.push(Event::Line("The K40 board answers again after STOP. Press Home before the next job.".into()));
            return;
        }
        if s != STATUS_CRC && f.last.elapsed() < self.stop_gap { return; }
        if f.sends >= STOP_SENDS {
            self.follow = None;
            self.events.push(Event::Lost("The K40 has not answered since STOP. How to fix it: press the K40's emergency stop or switch the laser off, then check the USB cable.".into()));
            self.lost = true;
            return;
        }
        f.sends += 1;
        f.last = Instant::now();
        if let Err(e) = self.send_reset() { self.events.push(Event::Lost(format!("STOP could not be sent: {e}. How to fix it: press the K40's emergency stop or switch the laser off now."))); self.lost = true; }
    }

    /// Sends waiting packets while the board can take them, each again after a CRC error.
    fn pump(&mut self, mut s: u8) {
        for _ in 0..self.per_poll {
            if self.stopped || self.paused || self.follow.is_some() || !self.identified || self.lost { return; }
            if s == STATUS_BUSY { return; }
            let Some(payload) = self.out.front() else { return };
            let Some(p) = packet(payload) else { self.out.pop_front(); continue };
            if let Err(e) = self.transport.write_packet(&p) { self.link_lost(e); return; }
            let Some(a) = self.read() else { return };
            if a == STATUS_CRC {
                self.tries += 1;
                if self.tries >= TRIES {
                    self.stop();
                    self.events.push(Event::Lost("The K40 board kept reporting damaged packets, so BurnWorks stopped. How to fix it: try another USB cable or port, then Home and start again.".into()));
                    return;
                }
                s = STATUS_OK;
                continue;
            }
            if !Self::known(a) { self.on_status(a); return; }
            // Taken (OK, busy or finished right after it).
            self.tries = 0;
            self.out.pop_front();
            if let Some(r) = &mut self.run { r.sent += 1; }
            if !self.on_status(a) { return; }
            s = a;
        }
    }

    pub fn state(&self) -> State {
        if !self.identified { return State::Unknown; }
        match &self.run {
            Some(r) => match r.kind { RunKind::Job => if self.paused { State::Hold } else { State::Run }, RunKind::Move => State::Jog, RunKind::Home => State::Home },
            None if self.pos.is_none() => State::Alarm,
            None => State::Idle,
        }
    }

    fn work(&self) -> [f64; 3] {
        match (self.pos, self.bed) { (Some(p), Some(b)) => { let m = to_mm(p, b); [m[0], m[1], 0.0] } _ => self.shown }
    }
}

impl K40Link<K40Sim> {
    /// The practice K40: the pretend board, which may burn (it is not a laser).
    pub fn practice(sim: K40Sim, bed: [f64; 2]) -> Self {
        let mut s = sim;
        if let Some(b) = valid_bed(bed) { s.bed = bed_steps(b); }
        Self::with(s, "M2", bed, true)
    }
}

impl<T: Transport> Controller for K40Link<T> {
    fn stop(&mut self) { K40Link::stop(self) }
    fn clear_stop(&mut self) { K40Link::clear_stop(self) }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { K40Link::send(self, line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { K40Link::start_job_with(self, job, start, end) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { K40Link::start_stream(self, file) }
    fn start_continue(&mut self, _fit: Option<&Fit>) -> Result<(), Refusal> {
        Err(no("continuing a stopped job is not available on K40 lasers. How to fix it: Home, then start the job again from the beginning"))
    }
    fn dot(&mut self, _x: f64, _y: f64, _s: f64) -> Result<(), Refusal> {
        Err(no("the Align dot is not available on K40 lasers (BurnWorks cannot set a low power on them). How to fix it: use the K40's own red dot pointer, if it has one"))
    }
    fn dot_off(&mut self) {}
    fn pause(&mut self) { K40Link::pause(self) }
    fn resume(&mut self) { K40Link::resume(self) }
    fn cancel_jog(&mut self) { K40Link::cancel_jog(self) }
    fn ask_status(&mut self) {}
    fn poll(&mut self) { K40Link::poll(self) }
    fn take_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    fn status(&self) -> Status {
        Status {
            state: Some(self.state()),
            work: self.work(),
            wco: Some([0.0; 3]),
            max_s: if self.identified { self.gate.max_s().map(|m| m.get()) } else { None },
            settings: self.settings.clone(),
            busy: self.busy(),
            may_be_on: self.run.as_ref().is_some_and(|r| r.hot) || self.follow.is_some(),
            stopped: self.stopped,
            job: self.job_progress(),
            quiet: self.quiet_for().as_secs_f64(),
            dot_on: false,
            position_ok: self.pos.is_some(),
            home_set: false,
            firmware: self.firmware.clone(),
            ov: None,
        }
    }
    fn stopped_job(&self) -> Option<&Stopped> { None }
    fn forget_stopped_job(&mut self) {}
    fn saves(&self) -> u64 { 0 }
}
