//! Ruida CO2 laser controllers over the network (RDC6442, RDC6445, RDC6332 and close relatives): EXPERIMENTAL.
//!
//! Written from public protocol notes only, and tested against the pretend controller below (`RuidaSim`), never
//! against a real one. Treat every part of it as untested on hardware until it has passed real-speed tests on a
//! practice laser.
//!
//! What is known well enough to rely on:
//! - Commands go by UDP to port 50200 and answers come back to port 40200. Every byte is scrambled with a key (0x88
//!   on most boards, 0x11 on older ones), and each datagram starts with a 2-byte sum. The laser answers each
//!   datagram with one byte: ACK (go on), NAK (sum wrong, send it again) or ERR.
//! - Numbers are packed 7 bits per byte: positions in micrometres (5 bytes), speeds in micrometres per second
//!   (5 bytes), power from 0 to 16383 (2 bytes).
//! - Moves with the laser off (0x88), cuts (0xA8), speed (C9 02) and power (C6 01/02), start, stop, pause and
//!   resume (D8 00/01/02/03), memory reads (DA 00) of the card id, status, position and bed size.
//! - The keypad channel (UDP 50207, not scrambled) has its own Stop key, so STOP goes both ways at once.
//!
//! What is NOT known yet, and how this file deals with it:
//! - Whether the 2-byte sum is taken over the scrambled or the plain bytes. Two sources (one of them working
//!   code) say scrambled, so that is used.
//! - The meaning of the status bits. Bit 0x01 is taken as "job running" and 0x01000000 as "moving". A job only
//!   counts as finished if a status answer showed it running or moving, and then two fresh answers at least
//!   `idle_gap` apart (not while paused) say neither. If the status never shows it busy, BurnWorks says it cannot
//!   tell when the job ends and keeps the laser counted as possibly on until STOP. STOP is confirmed the same way.
//! - Answers carry no number, so a late answer could be taken for the next datagram's. After anything sent twice
//!   (and after STOP) no move or job part goes until those answers came, or `stray_wait` passed.
//! - How quickly STOP turns the beam off on a real laser. BurnWorks sends STOP at once on both channels and keeps
//!   sending it until the status shows the laser standing still (at most `STOP_SENDS` times).
//! - Whether a datagram sent again after a lost answer runs twice. Every datagram of a job therefore starts by
//!   repeating the speed, the power and a laser-off move to where the head should be, so one that runs twice
//!   only burns its own part of the design again, never a line from somewhere else.
//! - Negative positions: the sources disagree on how they are written, so nothing below 0 is ever sent.
//! - The top speed: its address comes from a single source, so it is not read; `TOP_SPEED_MM_MIN` is used.
//! - Which corner of the bed is 0,0 depends on the machine. Frame a job before the first burn.
//! - Air assist, waits, Z moves, the Align dot and continuing after STOP are not available on Ruida lasers yet.
//!
//! STOP from a computer is a convenience, never the safety system: the laser's own emergency stop button and lid
//! switch are what make it safe.

use crate::checker::CheckedJob;
use crate::controller::{Controller, Status};
use crate::gate::{words, Gate, Refusal};
use crate::grbl::{Event, Firmware, State};
use crate::resume::{Fit, Stopped};
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

/// The scramble key of most Ruida boards (RDC6442, RDC6445). Older RDC6332-era boards use 0x11.
pub const DEFAULT_KEY: u8 = 0x88;
/// The laser listens for commands here, and BurnWorks listens for its answers on `REPLY_PORT`.
pub const DATA_PORT: u16 = 50200;
pub const REPLY_PORT: u16 = 40200;
/// The keypad channel (plain bytes, no answer).
pub const PANEL_PORT: u16 = 50207;
pub const PANEL_REPLY_PORT: u16 = 40207;
/// At most this many command bytes in one datagram, always split between whole commands.
pub const MAX_PAYLOAD: usize = 1000;
/// Answers, before scrambling.
pub const ACK: u8 = 0xCC;
pub const ERR: u8 = 0xCD;
pub const ENQ: u8 = 0xCE;
pub const NAK: u8 = 0xCF;
/// The top speed reported as $110/$111 (mm/min). Its memory address comes from one source only, so it is not read;
/// 300 mm/s is a careful value that most Ruida CO2 machines reach.
pub const TOP_SPEED_MM_MIN: f64 = 18_000.0;
/// BurnWorks's power scale on Ruida lasers: S1000 is 100%.
pub const S_FULL: f64 = 1000.0;
/// How many times a datagram is sent before giving up (the first time and 4 more).
pub const TRIES: u32 = 5;
/// How many times STOP is sent while waiting for the laser to report it is standing still.
pub const STOP_SENDS: u32 = 10;
/// Status bits at address 04 00 (from public notes; not yet checked on a real board).
pub const BIT_RUNNING: u64 = 0x01;
pub const BIT_MOVING: u64 = 0x0100_0000;
/// Memory addresses.
pub const ADDR_CARD_ID: [u8; 2] = [0x05, 0x7E];
pub const ADDR_STATUS: [u8; 2] = [0x04, 0x00];
pub const ADDR_POS_X: [u8; 2] = [0x04, 0x21];
pub const ADDR_POS_Y: [u8; 2] = [0x04, 0x31];
pub const ADDR_BED_X: [u8; 2] = [0x00, 0x26];
pub const ADDR_BED_Y: [u8; 2] = [0x00, 0x36];
/// The keypad Stop key, pressed and let go.
pub const PANEL_STOP_DOWN: [u8; 3] = [0xA5, 0x50, 0x09];
pub const PANEL_STOP_UP: [u8; 3] = [0xA5, 0x51, 0x09];

// ---------------------------------------------------------------------------------------------------------------
// Encoding

/// Swaps bit 7 and bit 0.
fn swap_ends(b: u8) -> u8 { (b & 0x7E) | (b >> 7) | (b << 7) }
/// One plain byte as it goes on the wire.
pub fn scramble(p: u8, key: u8) -> u8 { (swap_ends(p) ^ key).wrapping_add(1) }
/// One byte from the wire back to plain.
pub fn unscramble(s: u8, key: u8) -> u8 { swap_ends(s.wrapping_sub(1) ^ key) }
pub fn scramble_all(p: &[u8], key: u8) -> Vec<u8> { p.iter().map(|&b| scramble(b, key)).collect() }
pub fn unscramble_all(s: &[u8], key: u8) -> Vec<u8> { s.iter().map(|&b| unscramble(b, key)).collect() }
/// The 2-byte sum at the start of each datagram: all bytes added, keeping the low 16 bits.
pub fn checksum(b: &[u8]) -> u16 { b.iter().fold(0u16, |s, &x| s.wrapping_add(x as u16)) }
/// A whole datagram for port 50200: the sum (high byte first) over the scrambled bytes, then the scrambled bytes.
pub fn datagram(plain: &[u8], key: u8) -> Vec<u8> {
    let s = scramble_all(plain, key);
    let mut d = checksum(&s).to_be_bytes().to_vec();
    d.extend(s);
    d
}
/// A 35-bit number as 5 bytes of 7 bits, highest first.
pub fn enc35(v: u64) -> [u8; 5] { [28, 21, 14, 7, 0].map(|sh| ((v >> sh) & 0x7F) as u8) }
pub fn dec35(b: &[u8]) -> u64 { b.iter().take(5).fold(0u64, |a, &x| (a << 7) | (x & 0x7F) as u64) }
/// An absolute position in micrometres (35-bit two's complement for values below 0; BurnWorks never sends those).
pub fn abs_coord(um: i64) -> [u8; 5] { enc35((um as u64) & 0x7_FFFF_FFFF) }
pub fn abs_coord_value(b: &[u8]) -> i64 { let v = dec35(b) as i64; if v & (1 << 34) != 0 { v - (1 << 35) } else { v } }
/// A relative move in micrometres, -8192 to 8191 (14-bit two's complement).
pub fn rel_coord(um: i32) -> Option<[u8; 2]> {
    if !(-8192..=8191).contains(&um) { return None; }
    let v = (um & 0x3FFF) as u16;
    Some([(v >> 7) as u8 & 0x7F, v as u8 & 0x7F])
}
/// Power 0 to 16383 (100%) as 2 bytes.
pub fn power_bytes(units: u16) -> [u8; 2] { let u = units.min(16383); [(u >> 7) as u8, (u & 0x7F) as u8] }
/// Power units for a fraction of 100%, rounded down, never above 16383. Anything not above 0 (or not a number) is 0.
pub fn power_units(fraction: f64) -> u16 {
    if !(fraction > 0.0) { return 0; }
    ((fraction * 16384.0).floor().min(16383.0)) as u16
}
/// Speed in micrometres per second as 5 bytes.
pub fn speed_bytes(um_per_s: u64) -> [u8; 5] { enc35(um_per_s) }

/// How many bytes the plain command starting at `b[0]` takes, for the commands BurnWorks sends or the pretend
/// laser understands. None: not known.
pub fn command_len(b: &[u8]) -> Option<usize> {
    let sub = b.get(1).copied();
    Some(match *b.first()? {
        0x88 | 0xA8 => 11,
        0x89 | 0xA9 => 5,
        0x8A | 0x8B | 0xAA | 0xAB => 3,
        0x80 | 0xA0 => 7,
        0xD7 | 0xF0 | 0xEB => 1,
        0xD8 | 0xE6 => 2,
        0xF1 => match sub? { 0x02 => 3, _ => return None },
        0xC9 => match sub? { 0x02 | 0x03 | 0x05 | 0x06 => 7, 0x04 => 8, _ => return None },
        0xC6 => match sub? {
            0x01 | 0x02 | 0x21 | 0x22 | 0x05 | 0x06 | 0x07 | 0x08 => 4,
            0x31 | 0x32 | 0x41 | 0x42 | 0x35 | 0x36 | 0x37 | 0x38 => 5,
            0x12 | 0x13 | 0x15 | 0x16 => 7,
            _ => return None,
        },
        0xCA => match sub? { 0x01 | 0x02 | 0x03 | 0x10 | 0x22 => 3, 0x06 => 8, 0x41 => 4, _ => return None },
        0xE7 => match sub? { 0x00 => 2, 0x03 | 0x06 | 0x07 | 0x50 | 0x51 => 12, 0x52 | 0x53 => 13, _ => return None },
        0xDA => match sub? { 0x00 => 4, 0x01 => 14, _ => return None },
        0xD9 => match sub? { 0x00..=0x03 => 8, 0x10 => 13, _ => return None },
        _ => return None,
    })
}

/// Splits plain bytes into whole commands. Every byte after a command's first must be below 0x80.
pub fn split_commands(p: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let mut out = vec![];
    let mut i = 0;
    while i < p.len() {
        let n = command_len(&p[i..]).ok_or_else(|| format!("unknown command {:02X} at byte {i}", p[i]))?;
        if i + n > p.len() { return Err(format!("command {:02X} cut short at byte {i}", p[i])); }
        if p[i + 1..i + n].iter().any(|&b| b >= 0x80) { return Err(format!("command {:02X} at byte {i} has a byte of 0x80 or more", p[i])); }
        out.push(p[i..i + n].to_vec());
        i += n;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------
// Turning checked G-code into a Ruida job

/// What is in force before a command: where the head is (µm), the cutting speed (µm/s) and the power (0..16383).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ctx { pos: Option<[i64; 2]>, speed: Option<u64>, power: Option<u16> }

/// The commands that repeat a state at the start of a datagram, so it is right even if the one before it went missing
/// or this one runs twice.
fn restate(c: &Ctx) -> Vec<u8> {
    let mut v = vec![];
    if let Some(s) = c.speed { v.extend([0xC9, 0x02]); v.extend(speed_bytes(s)); }
    if let Some(p) = c.power { v.extend(power_pair(p)); }
    if let Some(p) = c.pos { v.push(0x88); v.extend(abs_coord(p[0])); v.extend(abs_coord(p[1])); }
    v
}
/// Minimum and maximum power, both the same (the laser never fires above the asked power, even in corners).
fn power_pair(p: u16) -> Vec<u8> { let b = power_bytes(p); vec![0xC6, 0x01, b[0], b[1], 0xC6, 0x02, b[0], b[1]] }
fn xy(cmd: u8, p: [i64; 2]) -> Vec<u8> { let mut v = vec![cmd]; v.extend(abs_coord(p[0])); v.extend(abs_coord(p[1])); v }
fn um(mm: f64) -> i64 { (mm * 1000.0).round().max(0.0) as i64 }
fn no(why: impl Into<String>) -> Refusal { Refusal::Unsupported(why.into()) }

/// Checks a point is on the bed (0 to its size, in mm) and gives it in micrometres.
fn on_bed(x: f64, y: f64, bed_um: [i64; 2]) -> Result<[i64; 2], Refusal> {
    let (w, h) = (bed_um[0] as f64 / 1000.0, bed_um[1] as f64 / 1000.0);
    if !(x.is_finite() && y.is_finite()) || x < -0.0005 || y < -0.0005 || x > w + 0.0005 || y > h + 0.0005 {
        return Err(no(format!("X{x:.3} Y{y:.3} is outside the laser's bed ({w:.0} x {h:.0} mm) on Ruida lasers. How to fix it: move the design onto the bed")));
    }
    Ok([um(x).min(bed_um[0]), um(y).min(bed_um[1])])
}

/// Turns gated G-code lines (G21 G90 G54, G0/G1 with X Y F S, M3/M4/M5) into Ruida job datagrams (plain bytes,
/// each at most `MAX_PAYLOAD`). `max_s` is BurnWorks's 100% value; no power above it can come out.
pub fn build_job(lines: &[String], bed_um: [i64; 2], max_s: f64) -> Result<Vec<Vec<u8>>, Refusal> {
    let mut ctx = Ctx::default();
    let (mut rapid, mut beam, mut s, mut f) = (true, false, 0.0f64, 0.0f64);
    let mut body: Vec<(Vec<u8>, Ctx)> = vec![];
    let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
    let (mut top_power, mut first_speed) = (0u16, None);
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
                // Air assist: the laser's own air setting is used (no reliable command for it is known yet).
                'M' if v == 7.0 || v == 8.0 || v == 9.0 => {}
                'S' => s = v,
                'F' => f = v,
                'X' => nx = Some(v),
                'Y' => ny = Some(v),
                'P' | 'N' => {}
                _ => return Err(no(format!("{l}{v} in a job on Ruida lasers (only straight moves in millimetres). How to fix it: make the job in BurnWorks without it"))),
            }
        }
        if !(0.0..=max_s).contains(&s) { return Err(Refusal::OverPower { s, max: max_s }); }
        let hot = beam && s > 0.0;
        if dwell {
            if hot { return Err(no("a wait with the laser on, on Ruida lasers. How to fix it: remove the G4 wait")); }
            continue; // a wait with the laser off changes nothing on the material
        }
        if nx.is_none() && ny.is_none() { continue; }
        let here = ctx.pos.map(|p| [p[0] as f64 / 1000.0, p[1] as f64 / 1000.0]);
        let (Some(x), Some(y)) = (nx.or(here.map(|p| p[0])), ny.or(here.map(|p| p[1]))) else {
            return Err(no("a first move without both X and Y on Ruida lasers. How to fix it: start the job with a move that gives X and Y"));
        };
        let t = on_bed(x, y, bed_um)?;
        if hot && !rapid {
            if !(f > 0.0 && f.is_finite()) { return Err(no("a cut without a speed (F) on Ruida lasers. How to fix it: give the layer a speed")); }
            let sp = (f * 1000.0 / 60.0).round().max(1.0) as u64;
            if ctx.speed != Some(sp) { let mut c = vec![0xC9, 0x02]; c.extend(speed_bytes(sp)); body.push((c, ctx)); ctx.speed = Some(sp); }
            let p = power_units(s / max_s);
            if ctx.power != Some(p) { body.push((power_pair(p), ctx)); ctx.power = Some(p); }
            first_speed = first_speed.or(Some(sp));
            top_power = top_power.max(p);
            body.push((xy(0xA8, t), ctx));
        } else {
            body.push((xy(0x88, t), ctx));
        }
        ctx.pos = Some(t);
        for i in 0..2 { lo[i] = lo[i].min(t[i]); hi[i] = hi[i].max(t[i]); }
    }
    if body.is_empty() { return Err(no("a job with no moves. How to fix it: add something to burn")); }
    // Header, in the order of the public notes: machine zero as reference, absolute mode, start, then the job's box
    // and one layer.
    let mut head: Vec<Vec<u8>> = vec![vec![0xD8, 0x10], vec![0xF0], vec![0xE6, 0x01], vec![0xF1, 0x02, 0x00], vec![0xD8, 0x00]];
    let pair = |c: [u8; 2], a: [i64; 2]| { let mut v = c.to_vec(); v.extend(abs_coord(a[0])); v.extend(abs_coord(a[1])); v };
    head.push(pair([0xE7, 0x06], [0, 0]));
    for c in [[0xE7, 0x03], [0xE7, 0x50]] { head.push(pair(c, lo)); }
    for c in [[0xE7, 0x07], [0xE7, 0x51]] { head.push(pair(c, hi)); }
    let mut sp = vec![0xC9, 0x04, 0x00]; sp.extend(speed_bytes(first_speed.unwrap_or(0))); head.push(sp);
    let tp = power_bytes(top_power);
    head.push(vec![0xC6, 0x31, 0x00, tp[0], tp[1]]);
    head.push(vec![0xC6, 0x32, 0x00, tp[0], tp[1]]);
    let mut col = vec![0xCA, 0x06, 0x00]; col.extend(enc35(0)); head.push(col);
    head.push(vec![0xCA, 0x41, 0x00, 0x00]);
    let mut b = vec![0xE7, 0x52, 0x00]; b.extend(abs_coord(lo[0])); b.extend(abs_coord(lo[1])); head.push(b);
    let mut b = vec![0xE7, 0x53, 0x00]; b.extend(abs_coord(hi[0])); b.extend(abs_coord(hi[1])); head.push(b);
    head.push(vec![0xCA, 0x22, 0x00]);
    head.push(vec![0xCA, 0x01, 0x00]);
    head.push(vec![0xCA, 0x02, 0x00]);
    let all = head.into_iter().map(|c| (c, None)).chain(body.into_iter().map(|(c, x)| (c, Some(x)))).chain([(vec![0xE7, 0x00], Some(ctx)), (vec![0xD7], Some(ctx))]);
    let mut chunks = vec![];
    let mut cur: Vec<u8> = vec![];
    for (c, before) in all {
        if !cur.is_empty() && cur.len() + c.len() > MAX_PAYLOAD {
            chunks.push(std::mem::take(&mut cur));
            if let Some(b) = before { cur.extend(restate(&b)); }
        }
        cur.extend(c);
    }
    chunks.push(cur);
    Ok(chunks)
}

// ---------------------------------------------------------------------------------------------------------------
// Transport

/// Datagrams to and from the laser. Nothing here may wait.
pub trait Transport: Send {
    /// One whole datagram (sum and scrambled bytes) to port 50200.
    fn send(&mut self, datagram: &[u8]) -> Result<(), String>;
    /// Every datagram that has arrived from the laser, without waiting.
    fn recv(&mut self) -> Result<Vec<Vec<u8>>, String>;
    /// Plain bytes to the keypad channel (port 50207).
    fn send_panel(&mut self, bytes: &[u8]) -> Result<(), String>;
}

/// The real network link.
pub struct UdpTransport { data: std::net::UdpSocket, panel: std::net::UdpSocket, ip: std::net::Ipv4Addr }

impl UdpTransport {
    /// Opens the two channels to the laser at `ip`. Nothing is sent yet.
    pub fn connect(ip: &str) -> Result<UdpTransport, String> {
        let ip: std::net::Ipv4Addr = ip.trim().parse().map_err(|_| format!("'{}' is not a network address. How to fix it: type the address shown in the laser panel's network settings, like 192.168.1.100.", ip.trim()))?;
        let open = |port: u16| -> Result<std::net::UdpSocket, String> {
            let s = std::net::UdpSocket::bind(("0.0.0.0", port)).map_err(|e| format!("BurnWorks could not open network port {port} ({e}). How to fix it: close any other laser program (it may be using the port), then connect again."))?;
            s.set_nonblocking(true).map_err(|e| format!("The network port {port} could not be set up ({e}). How to fix it: restart BurnWorks and connect again."))?;
            Ok(s)
        };
        Ok(UdpTransport { data: open(REPLY_PORT)?, panel: open(PANEL_REPLY_PORT)?, ip })
    }
    fn fix(e: std::io::Error) -> String { format!("the network refused to send ({e}). How to fix it: check the network cable and that the laser's address is right") }
}

impl Transport for UdpTransport {
    fn send(&mut self, d: &[u8]) -> Result<(), String> { self.data.send_to(d, (self.ip, DATA_PORT)).map(|_| ()).map_err(Self::fix) }
    fn send_panel(&mut self, b: &[u8]) -> Result<(), String> { self.panel.send_to(b, (self.ip, PANEL_PORT)).map(|_| ()).map_err(Self::fix) }
    fn recv(&mut self) -> Result<Vec<Vec<u8>>, String> {
        use std::io::ErrorKind::*;
        let mut out = vec![];
        let mut buf = [0u8; 2048];
        let mut errors = 0;
        for _ in 0..256 {
            match self.data.recv_from(&mut buf) {
                Ok((n, from)) => { if from.ip() == self.ip { out.push(buf[..n].to_vec()); } }
                Err(e) if matches!(e.kind(), WouldBlock | TimedOut) => break,
                // One odd datagram (too big, or Windows reporting an earlier "nobody there") is skipped, not a lost
                // link. Only a run of errors is reported.
                Err(e) => {
                    errors += 1;
                    if errors >= 8 { return Err(format!("the network keeps failing ({e}). How to fix it: check the network cable, then connect again")); }
                }
            }
        }
        // The keypad channel's answers are not used; read them so they do not pile up.
        for _ in 0..64 { if self.panel.recv_from(&mut buf).is_err() { break; } }
        Ok(out)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pretend controller

/// One cut the pretend controller made: from, to (µm), power (0..16383) and speed (µm/s).
#[derive(Clone, Debug, PartialEq)]
pub struct SimCut { pub from: [i64; 2], pub to: [i64; 2], pub power: u16, pub min_power: u16, pub speed: u64 }

/// A pretend Ruida controller, faithful enough to test against. It unscrambles, checks the sum, answers ACK, NAK or
/// ERR, answers memory reads, runs a few commands each time it is read from (like a laser working through its
/// buffer), and records everything. It can lose, spoil or refuse datagrams, or stay silent, to test the bad cases.
pub struct RuidaSim {
    pub key: u8,
    replies: Vec<Vec<u8>>,
    buffer: VecDeque<Vec<u8>>,
    pub pos: [i64; 2],
    pub bed: [i64; 2],
    pub card_id: u64,
    pub running: bool,
    pub paused: bool,
    pub beam_on: bool,
    pub power: u16,
    pub min_power: u16,
    pub speed: u64,
    pub peak_power: u16,
    pub cuts: Vec<SimCut>,
    pub travels: Vec<[i64; 2]>,
    /// Every datagram it accepted, plain.
    pub received: Vec<Vec<u8>>,
    pub panel: Vec<Vec<u8>>,
    pub stops: usize,
    pub errors: Vec<String>,
    /// Commands run each time it is read from.
    pub steps: usize,
    /// Loses the next n datagrams (no answer, nothing done).
    pub drop_next: u32,
    /// Spoils one byte of the next n datagrams (the sum no longer fits, so it answers NAK).
    pub garble_next: u32,
    /// Answers NAK to everything (the keypad still works).
    pub nak_always: bool,
    /// Does everything but never answers.
    pub mute: bool,
    /// Answers ERR to the next n datagrams that arrive whole (and does nothing with them).
    pub err_next: u32,
    /// Datagrams it was sent (counted from 1, lost ones too).
    pub sends: usize,
    /// Loses the datagram with this number.
    pub drop_send: Option<usize>,
    /// Holds back the ACK of the datagram with this number for `ack_delay` reads.
    pub delay_ack_send: Option<usize>,
    pub ack_delay: u32,
    delayed: Vec<(u32, Vec<u8>)>,
    /// Reports these status bits instead of the real ones.
    pub status_override: Option<u64>,
    /// The next n reads from it fail (the datagrams wait until a read works).
    pub fail_recv: u32,
    pub dropped: usize,
    pub naks: usize,
}

impl Default for RuidaSim { fn default() -> Self { Self::new() } }

impl RuidaSim {
    pub fn new() -> RuidaSim { Self::with_key(DEFAULT_KEY) }
    pub fn with_key(key: u8) -> RuidaSim {
        RuidaSim { key, replies: vec![], buffer: VecDeque::new(), pos: [0, 0], bed: [600_000, 400_000], card_id: 0x6510_6510, running: false, paused: false, beam_on: false, power: 0, min_power: 0, speed: 0, peak_power: 0, cuts: vec![], travels: vec![], received: vec![], panel: vec![], stops: 0, errors: vec![], steps: 4, drop_next: 0, garble_next: 0, nak_always: false, mute: false, err_next: 0, sends: 0, drop_send: None, delay_ack_send: None, ack_delay: 0, delayed: vec![], status_override: None, fail_recv: 0, dropped: 0, naks: 0 }
    }
    /// Commands accepted and not yet run.
    pub fn waiting(&self) -> usize { self.buffer.len() }
    fn answer(&mut self, plain: &[u8]) { if !self.mute { self.replies.push(scramble_all(plain, self.key)); } }
    fn halt(&mut self) { self.buffer.clear(); self.running = false; self.paused = false; self.beam_on = false; self.stops += 1; }
    fn status_bits(&self) -> u64 {
        let moving = !self.paused && self.buffer.iter().any(|c| matches!(c[0], 0x88..=0x8B | 0xA8..=0xAB | 0xD9) || c[..] == [0xD8, 0x2A]);
        self.status_override.unwrap_or((if self.running { BIT_RUNNING } else { 0 }) | (if moving { BIT_MOVING } else { 0 }))
    }
    fn read(&mut self, addr: [u8; 2]) {
        let v: i64 = match addr {
            ADDR_CARD_ID => self.card_id as i64,
            ADDR_STATUS => self.status_bits() as i64,
            ADDR_POS_X => self.pos[0],
            ADDR_POS_Y => self.pos[1],
            ADDR_BED_X => self.bed[0],
            ADDR_BED_Y => self.bed[1],
            _ => 0,
        };
        let mut r = vec![0xDA, 0x01, addr[0], addr[1]];
        r.extend(abs_coord(v));
        r.extend(enc35(0));
        self.answer(&r);
    }
    fn run(&mut self, c: &[u8]) {
        let rel = |b: &[u8]| { let v = ((b[0] as i32) << 7 | b[1] as i32) & 0x3FFF; (if v >= 8192 { v - 16384 } else { v }) as i64 };
        let cut = |s: &mut RuidaSim, to: [i64; 2]| {
            if !s.running { s.errors.push("a cut outside a job".into()); }
            s.cuts.push(SimCut { from: s.pos, to, power: s.power, min_power: s.min_power, speed: s.speed });
            s.peak_power = s.peak_power.max(s.power).max(s.min_power);
            s.beam_on = s.power > 0;
            s.pos = to;
        };
        let travel = |s: &mut RuidaSim, to: [i64; 2]| { s.beam_on = false; s.pos = to; s.travels.push(to); };
        match c[0] {
            0x88 => travel(self, [abs_coord_value(&c[1..6]), abs_coord_value(&c[6..11])]),
            0x89 => { let to = [self.pos[0] + rel(&c[1..3]), self.pos[1] + rel(&c[3..5])]; travel(self, to) }
            0x8A => { let to = [self.pos[0] + rel(&c[1..3]), self.pos[1]]; travel(self, to) }
            0x8B => { let to = [self.pos[0], self.pos[1] + rel(&c[1..3])]; travel(self, to) }
            0xA8 => cut(self, [abs_coord_value(&c[1..6]), abs_coord_value(&c[6..11])]),
            0xA9 => { let to = [self.pos[0] + rel(&c[1..3]), self.pos[1] + rel(&c[3..5])]; cut(self, to) }
            0xAA => { let to = [self.pos[0] + rel(&c[1..3]), self.pos[1]]; cut(self, to) }
            0xAB => { let to = [self.pos[0], self.pos[1] + rel(&c[1..3])]; cut(self, to) }
            0xC9 if c[1] == 0x02 => self.speed = dec35(&c[2..7]),
            0xC6 if c[1] == 0x01 => self.min_power = (dec35(&c[2..4]) as u16).min(16383),
            0xC6 if c[1] == 0x02 => self.power = (dec35(&c[2..4]) as u16).min(16383),
            0xD8 if c[1] == 0x00 => self.running = true,
            0xD8 if c[1] == 0x2A => travel(self, [0, 0]),
            0xD7 => { self.running = false; self.beam_on = false; }
            0xD9 if c[1] == 0x10 => travel(self, [abs_coord_value(&c[3..8]), abs_coord_value(&c[8..13])]),
            _ => {}
        }
    }
}

impl Transport for RuidaSim {
    fn send(&mut self, d: &[u8]) -> Result<(), String> {
        self.sends += 1;
        if self.drop_send == Some(self.sends) { self.dropped += 1; return Ok(()); }
        if self.drop_next > 0 { self.drop_next -= 1; self.dropped += 1; return Ok(()); }
        let mut d = d.to_vec();
        if self.garble_next > 0 && d.len() > 2 { self.garble_next -= 1; d[2] ^= 0x55; }
        if d.len() < 3 || self.nak_always || checksum(&d[2..]) != u16::from_be_bytes([d[0], d[1]]) {
            self.naks += 1;
            self.answer(&[NAK]);
            return Ok(());
        }
        if self.err_next > 0 { self.err_next -= 1; self.answer(&[ERR]); return Ok(()); }
        let plain = unscramble_all(&d[2..], self.key);
        let cmds = match split_commands(&plain) {
            Ok(c) => c,
            Err(e) => { self.errors.push(e); self.answer(&[ERR]); return Ok(()); }
        };
        self.received.push(plain);
        if self.delay_ack_send == Some(self.sends) && !self.mute { self.delayed.push((self.ack_delay, vec![scramble(ACK, self.key)])); } else { self.answer(&[ACK]); }
        for c in cmds {
            match (c[0], c[1..].first().copied()) {
                (0xD8, Some(0x01)) => self.halt(),
                (0xD8, Some(0x02)) => { self.paused = true; self.beam_on = false; }
                (0xD8, Some(0x03)) => self.paused = false,
                (0xDA, Some(0x00)) => self.read([c[2], c[3]]),
                _ => self.buffer.push_back(c),
            }
        }
        Ok(())
    }
    fn recv(&mut self) -> Result<Vec<Vec<u8>>, String> {
        if self.fail_recv > 0 { self.fail_recv -= 1; return Err("a datagram was too big to read. How to fix it: none needed if this passes".into()); }
        if !self.paused {
            for _ in 0..self.steps { let Some(c) = self.buffer.pop_front() else { break }; self.run(&c); }
        }
        let mut out = std::mem::take(&mut self.replies);
        for d in &mut self.delayed { d.0 = d.0.saturating_sub(1); }
        out.extend(self.delayed.iter().filter(|d| d.0 == 0).map(|d| d.1.clone()));
        self.delayed.retain(|d| d.0 > 0);
        Ok(out)
    }
    fn send_panel(&mut self, b: &[u8]) -> Result<(), String> {
        self.panel.push(b.to_vec());
        if b == PANEL_STOP_DOWN { self.halt(); }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The link

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind { Read([u8; 2]), Cmd, Chunk }

/// The one datagram sent and not yet answered (the laser takes one at a time).
struct Pending { kind: Kind, payload: Vec<u8>, seq: u64, at: Instant, tries: u32, acks: u32 }

/// A job being sent and run: datagrams in all, how many the laser accepted, the send count when it started and when
/// the last datagram was accepted, whether a status answer ever showed it running or moving, and fresh "standing
/// still" answers since the end (counted only after it was seen busy, never while paused, at least `idle_gap` apart).
struct Run { chunks: usize, acked: usize, start_seq: u64, done_seq: u64, saw_busy: bool, idle_reads: u32, last_idle: Option<Instant>, idle_unseen: u32, warned: bool }

/// After STOP: how often it was sent, when last, the send count of the first STOP, and "standing still" answers since.
struct StopFollow { sends: u32, last: Instant, seq: u64, idle_reads: u32, last_idle: Option<Instant> }

/// Counts a "standing still" answer if the one counted before is at least `gap` old.
fn count_idle(n: &mut u32, last: &mut Option<Instant>, gap: Duration) {
    if last.map_or(true, |t| t.elapsed() >= gap) { *n += 1; *last = Some(Instant::now()); }
}

/// A Ruida controller, spoken to through a `Transport`. Reports itself in GRBL's terms (see controller.rs).
pub struct RuidaLink<T: Transport> {
    pub transport: T,
    key: u8,
    /// How long to wait for an answer to a status question or a move before sending it again.
    pub ack_timeout: Duration,
    /// How long to wait for the answer to a part of a job before sending it again. Longer: a busy laser may answer
    /// slowly, and a part sent twice may run twice.
    pub chunk_timeout: Duration,
    /// How long to hold back the next move or job part while answers to datagrams sent more than once (or to STOP)
    /// may still come, so a late answer is never taken for the next one's.
    pub stray_wait: Duration,
    /// "Standing still" answers only count when at least this far apart.
    pub idle_gap: Duration,
    pub gate: Gate,
    pub settings: BTreeMap<u32, f64>,
    pub firmware: Firmware,
    card_id: Option<u64>,
    bed_um: [Option<i64>; 2],
    bits: Option<u64>,
    pos: [f64; 3],
    /// Where queued moves will leave the head (relative jogs add to it).
    aim: Option<[f64; 2]>,
    out: VecDeque<(Kind, Vec<u8>)>,
    pending: Option<Pending>,
    /// ACKs that may still come for datagrams already dealt with (sent more than once, STOP repeats, reads answered
    /// without their ACK), and until when to wait for them. An ACK with nothing waiting uses one up.
    strays: u32,
    strays_until: Option<Instant>,
    /// When a receive problem was last reported (reported at most every 5 seconds).
    recv_warned: Option<Instant>,
    seq: u64,
    job: Option<Run>,
    paused: bool,
    stopped: bool,
    follow: Option<StopFollow>,
    heard: Instant,
    pub events: Vec<Event>,
}

impl<T: Transport> RuidaLink<T> {
    pub fn new(transport: T) -> Self { Self::with_key(transport, DEFAULT_KEY) }
    /// With another scramble key (0x11 for older boards).
    pub fn with_key(transport: T, key: u8) -> Self {
        let mut l = RuidaLink { transport, key, ack_timeout: Duration::from_millis(300), chunk_timeout: Duration::from_secs(2), stray_wait: Duration::from_secs(2), idle_gap: Duration::from_millis(750), gate: Gate::new(), settings: BTreeMap::new(), firmware: Firmware::Unknown, card_id: None, bed_um: [None, None], bits: None, pos: [0.0; 3], aim: None, out: VecDeque::new(), pending: None, strays: 0, strays_until: None, recv_warned: None, seq: 0, job: None, paused: false, stopped: false, follow: None, heard: Instant::now(), events: vec![] };
        for a in [ADDR_CARD_ID, ADDR_BED_X, ADDR_BED_Y, ADDR_STATUS, ADDR_POS_X, ADDR_POS_Y] { l.queue_read(a); }
        l
    }

    fn read_payload(a: [u8; 2]) -> Vec<u8> { vec![0xDA, 0x00, a[0], a[1]] }
    fn queue_read(&mut self, a: [u8; 2]) {
        let k = Kind::Read(a);
        if self.pending.as_ref().is_some_and(|p| p.kind == k) || self.out.iter().any(|o| o.0 == k) { return; }
        self.out.push_back((k, Self::read_payload(a)));
    }
    fn chunks_left(&self) -> bool { self.pending.as_ref().is_some_and(|p| p.kind == Kind::Chunk) || self.out.iter().any(|o| o.0 == Kind::Chunk) }
    fn commands_left(&self) -> bool { self.pending.as_ref().is_some_and(|p| !matches!(p.kind, Kind::Read(_))) || self.out.iter().any(|o| !matches!(o.0, Kind::Read(_))) }
    fn bed(&self) -> Option<[i64; 2]> { Some([self.bed_um[0]?, self.bed_um[1]?]) }
    /// How long an answer to this kind of datagram may take.
    fn wait_for(&self, k: Kind) -> Duration { if k == Kind::Chunk { self.chunk_timeout } else { self.ack_timeout } }
    fn add_strays(&mut self, n: u32, wait: Duration) {
        if n == 0 { return; }
        self.strays += n;
        let until = Instant::now() + wait;
        self.strays_until = Some(self.strays_until.map_or(until, |t| t.max(until)));
    }
    /// Late answers are still expected (after `stray_wait` they are no longer).
    fn strays_due(&mut self) -> bool {
        if self.strays > 0 && self.strays_until.is_some_and(|t| Instant::now() < t) { return true; }
        self.strays = 0;
        self.strays_until = None;
        false
    }
    fn laser_moving(&self) -> bool { self.bits.is_some_and(|b| b & (BIT_RUNNING | BIT_MOVING) != 0) }

    /// EMERGENCY STOP: never waits. Sends stop on the data channel and the Stop key on the keypad channel at once,
    /// drops everything waiting, and keeps sending stop from `poll` until the laser reports it is standing still.
    pub fn stop(&mut self) {
        self.job = None;
        self.out.clear();
        // Answers to the dropped datagram may still come.
        if let Some(p) = self.pending.take() { let w = self.wait_for(p.kind); self.add_strays((p.tries + 1).saturating_sub(p.acks), w); }
        self.paused = false;
        self.aim = None;
        self.stopped = true;
        self.gate.after_reset();
        let r = self.send_stop_now();
        self.follow = Some(StopFollow { sends: 1, last: Instant::now(), seq: self.seq, idle_reads: 0, last_idle: None });
        self.queue_read(ADDR_STATUS);
        self.events.push(match r {
            Ok(()) => Event::Stopped,
            Err(e) => Event::Lost(format!("STOP could not be sent: {e}. How to fix it: press the laser's emergency stop button or switch it off now.")),
        });
    }
    /// Both ways at once; one getting through is enough.
    fn send_stop_now(&mut self) -> Result<(), String> {
        self.seq += 1;
        let a = self.transport.send(&datagram(&[0xD8, 0x01], self.key));
        if a.is_ok() { let w = self.ack_timeout.max(self.stray_wait); self.add_strays(1, w); }
        let b = self.transport.send_panel(&PANEL_STOP_DOWN);
        let _ = self.transport.send_panel(&PANEL_STOP_UP);
        match (a, b) { (Err(x), Err(y)) => Err(format!("{x}; {y}")), _ => Ok(()) }
    }
    pub fn clear_stop(&mut self) { self.stopped = false; }
    pub fn is_stopped(&self) -> bool { self.stopped }
    /// Sending or running something other than status questions.
    pub fn busy(&self) -> bool { self.job.is_some() || self.commands_left() }
    pub fn job_progress(&self) -> Option<(usize, usize)> { self.job.as_ref().map(|j| (j.acked, j.chunks)) }

    /// Nothing runs, STOP was confirmed, and the laser has reported its bed size and status.
    pub fn ready_to_start(&self) -> Result<(), Refusal> {
        if self.stopped || self.busy() { return Err(no("the laser is stopped or busy")); }
        if self.follow.is_some() { return Err(no("the laser has not confirmed STOP yet; wait a moment and try again. How to fix it: if this stays, switch the laser off and on")); }
        if self.bed().is_none() || self.bits.is_none() || self.gate.max_s().is_none() {
            return Err(no("the laser has not reported its bed size yet; wait a moment and try again. How to fix it: if this stays, check the network cable and the laser's address"));
        }
        if self.laser_moving() { return Err(no("the laser is still running or moving; wait for it to finish")); }
        Ok(())
    }

    pub fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let used = |s: &str| s.lines().map(str::trim).any(|l| !l.is_empty() && !l.starts_with(';'));
        if used(start) || used(end) { return Err(no("start and end scripts on Ruida lasers (not available yet). How to fix it: empty them in the device settings")); }
        if self.gate.max_s().ok_or(Refusal::MaxPowerUnknown)? != job.max_s() { return Err(no("the job was made for a different 100% value")); }
        let lines: Vec<String> = job.gcode().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        self.begin(&lines)
    }

    /// A G-code file made elsewhere: gated and turned into a job whole before anything is sent.
    pub fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> {
        self.ready_to_start()?;
        let lines: Vec<String> = file.iter().map(|l| l.trim()).filter(|l| !l.is_empty() && !l.starts_with(';')).map(String::from).collect();
        if let Some(l) = lines.iter().find(|l| l.starts_with('$')) { return Err(no(format!("{l} in a file on Ruida lasers (only G-code moves). How to fix it: remove it from the file"))); }
        if lines.is_empty() { return Err(no("the file has no commands")); }
        self.begin(&lines)
    }

    fn begin(&mut self, lines: &[String]) -> Result<(), Refusal> {
        let mut g = self.gate.clone();
        let lines = lines.iter().map(|l| g.check(l)).collect::<Result<Vec<_>, _>>()?;
        let max = g.max_s().ok_or(Refusal::MaxPowerUnknown)?.get();
        let bed = self.bed().ok_or_else(|| no("the laser has not reported its bed size yet"))?;
        let chunks = build_job(&lines, bed, max)?;
        if g.laser_commanded_on() { return Err(no("a job that does not end with the laser off. How to fix it: end it with M5")); }
        self.gate = g;
        self.job = Some(Run { chunks: chunks.len(), acked: 0, start_seq: self.seq, done_seq: u64::MAX, saw_busy: false, idle_reads: 0, last_idle: None, idle_unseen: 0, warned: false });
        self.paused = false;
        self.out.extend(chunks.into_iter().map(|c| (Kind::Chunk, c)));
        self.pump();
        Ok(())
    }

    /// GRBL-style lines from the Console, jogging and homing. Only laser-off moves, $J= jogs, $H, $$ and $I.
    pub fn send(&mut self, line: &str) -> Result<(), Refusal> {
        let t = line.trim();
        if t == "?" { self.ask_status(); return Ok(()); }
        if self.stopped { return Err(no("stopped: press Clear first")); }
        if self.job.is_some() { return Err(no("a job is running: wait for it to finish (or press STOP), then send it")); }
        let mut g = self.gate.clone();
        let l = g.check(t)?;
        let up = l.to_ascii_uppercase();
        match up.as_str() {
            "$$" => { for (k, v) in &self.settings { self.events.push(Event::Line(format!("${k}={v:.3}"))); } return Ok(()); }
            "$I" => { self.events.push(Event::Line(format!("[VER:{}]", self.firmware.name()))); return Ok(()); }
            "$H" => { self.aim = None; self.out.push_back((Kind::Cmd, vec![0xD8, 0x2A])); self.pump(); return Ok(()); }
            _ => {}
        }
        let from = self.aim.unwrap_or([self.pos[0], self.pos[1]]);
        let target = if let Some(j) = up.strip_prefix("$J=") {
            let mut rel = false;
            let (mut x, mut y) = (None, None);
            for (c, v) in words(j)? {
                match c {
                    'G' if v == 91.0 => rel = true,
                    'G' if v == 90.0 || v == 53.0 || v == 21.0 => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    'F' => {} // the laser travels at its own travel speed
                    _ => return Err(no(format!("jog {c}{v} on Ruida lasers (only X and Y in millimetres). How to fix it: jog X and Y only"))),
                }
            }
            if rel { [from[0] + x.unwrap_or(0.0), from[1] + y.unwrap_or(0.0)] } else { [x.unwrap_or(from[0]), y.unwrap_or(from[1])] }
        } else if up.starts_with('$') {
            return Err(no(format!("{l} on Ruida lasers (their settings are changed on the laser's own panel). How to fix it: use the laser's panel")));
        } else {
            let w = words(&up)?;
            if w.iter().any(|&(c, v)| (c == 'M' && (v == 3.0 || v == 4.0)) || (c == 'S' && v > 0.0)) {
                return Err(no(format!("{l}: laser-on lines from the Console on Ruida lasers (it only moves with the laser off). How to fix it: burn with a job instead")));
            }
            let (mut x, mut y) = (None, None);
            for &(c, v) in &w {
                match c {
                    'G' if v == 0.0 || v == 1.0 || [17.0, 21.0, 54.0, 90.0, 94.0].contains(&v) => {}
                    'M' if v == 5.0 => {}
                    'S' | 'F' => {}
                    'X' => x = Some(v),
                    'Y' => y = Some(v),
                    _ => return Err(no(format!("{c}{v} on Ruida lasers (the Console takes only laser-off moves in millimetres). How to fix it: use a job instead"))),
                }
            }
            if x.is_none() && y.is_none() { self.gate = g; return Ok(()); }
            [x.unwrap_or(from[0]), y.unwrap_or(from[1])]
        };
        let bed = self.bed().ok_or_else(|| no("the laser has not reported its bed size yet; wait a moment and try again"))?;
        let p = on_bed(target[0], target[1], bed)?;
        let mut m = vec![0xD9, 0x10, 0x02];
        m.extend(abs_coord(p[0]));
        m.extend(abs_coord(p[1]));
        self.gate = g;
        self.aim = Some(target);
        self.out.push_back((Kind::Cmd, m));
        self.pump();
        Ok(())
    }

    /// Where an unsent pause (D8 02) or resume (D8 03) waits in the queue.
    fn unsent(&self, sub: u8) -> Option<usize> { self.out.iter().position(|o| o.0 == Kind::Cmd && o.1[..] == [0xD8, sub]) }
    /// Pause and resume go ahead of everything waiting. One that cancels an unsent other just takes it back.
    pub fn pause(&mut self) {
        if self.stopped || self.paused || !(self.job.is_some() || self.laser_moving()) { return; }
        self.paused = true;
        match self.unsent(0x03) { Some(i) => { self.out.remove(i); } None => self.out.push_front((Kind::Cmd, vec![0xD8, 0x02])) }
        self.pump();
    }
    pub fn resume(&mut self) {
        if self.stopped || !self.paused { return; }
        self.paused = false;
        match self.unsent(0x02) { Some(i) => { self.out.remove(i); } None => self.out.push_front((Kind::Cmd, vec![0xD8, 0x03])) }
        self.pump();
    }
    /// Drops jog moves not sent yet (a move already sent runs to its end: no cancel for one is known).
    pub fn cancel_jog(&mut self) { self.out.retain(|o| !(o.0 == Kind::Cmd && o.1.first() == Some(&0xD9))); self.aim = None; }

    /// Asks for status and position (and whatever the connection still needs). Not while a job is being sent:
    /// its datagrams go first.
    pub fn ask_status(&mut self) {
        if self.chunks_left() { return; }
        if self.card_id.is_none() { self.queue_read(ADDR_CARD_ID); }
        if self.bed_um[0].is_none() { self.queue_read(ADDR_BED_X); }
        if self.bed_um[1].is_none() { self.queue_read(ADDR_BED_Y); }
        for a in [ADDR_STATUS, ADDR_POS_X, ADDR_POS_Y] { self.queue_read(a); }
        self.pump();
    }

    /// `answers`: answers (ACK, NAK, ERR) already received for earlier tries of the same datagram.
    fn transmit(&mut self, kind: Kind, payload: Vec<u8>, tries: u32, answers: u32) {
        self.seq += 1;
        match self.transport.send(&datagram(&payload, self.key)) {
            Ok(()) => self.pending = Some(Pending { kind, payload, seq: self.seq, at: Instant::now(), tries, acks: answers }),
            Err(e) => self.link_lost(e),
        }
    }
    /// Sending failed. A job is stopped; otherwise only status questions stay queued (they are needed to see the
    /// laser again, and to confirm a STOP).
    fn link_lost(&mut self, e: String) {
        if self.job.is_some() { self.stop(); } else { self.out.retain(|o| matches!(o.0, Kind::Read(_))); self.pending = None; }
        self.events.push(Event::Lost(format!("The laser cannot be reached: {e}.")));
    }
    /// Sends the next datagram if nothing is waiting for an answer. While late answers may still come, only status
    /// questions go (a late ACK taken for a question changes nothing).
    fn pump(&mut self) {
        if self.pending.is_some() { return; }
        // After STOP only status questions go: they never move or fire the laser, and they are how STOP is confirmed.
        if self.stopped { self.out.retain(|o| matches!(o.0, Kind::Read(_))); }
        let i = if self.strays_due() { self.out.iter().position(|o| matches!(o.0, Kind::Read(_))) } else if self.out.is_empty() { None } else { Some(0) };
        if let Some((k, p)) = i.and_then(|i| self.out.remove(i)) { self.transmit(k, p, 0, 0); }
    }

    pub fn quiet_for(&self) -> Duration { self.heard.elapsed() }

    /// Call often: reads answers, sends again what was lost, keeps STOP going until confirmed, sends more.
    pub fn poll(&mut self) {
        match self.transport.recv() {
            Ok(ds) => { if !ds.is_empty() { self.heard = Instant::now(); } for d in ds { self.reply(&d); } }
            // Not a lost link by itself: a dead link shows as missing answers, which stop a job anyway.
            Err(e) => {
                if self.recv_warned.map_or(true, |t| t.elapsed() >= Duration::from_secs(5)) {
                    self.recv_warned = Some(Instant::now());
                    self.events.push(Event::Line(format!("Answers from the laser could not be read: {e}")));
                }
            }
        }
        if let Some(p) = self.pending.take() { if p.at.elapsed() >= self.wait_for(p.kind) { self.again(p); } else { self.pending = Some(p); } }
        self.follow_stop();
        self.pump();
        let (done, warn) = self.job.as_mut().map_or((false, false), |j| { let w = !j.warned && j.idle_reads == 0 && j.idle_unseen >= 3; if w { j.warned = true; } (j.idle_reads >= 2, w) });
        if done { self.job = None; self.paused = false; self.events.push(Event::Finished); }
        if warn {
            self.events.push(Event::Line("The laser has taken the whole job, but its status never showed it running, so BurnWorks cannot tell when the job ends. The laser counts as possibly on. How to fix it: wait for the laser to stop, then press STOP to clear.".into()));
        }
    }

    fn reply(&mut self, d: &[u8]) {
        if d.len() == 1 {
            match unscramble(d[0], self.key) {
                ACK => self.on_ack(),
                NAK => self.on_bad(false),
                ERR => self.on_bad(true),
                _ => {}
            }
            return;
        }
        let p = unscramble_all(d, self.key);
        if p.len() < 14 || p[0] != 0xDA || p[1] != 0x01 { return; }
        let addr = [p[2], p[3]];
        let seq = match self.pending.take() {
            // Answered: ACKs not yet seen for it (or for earlier tries) may still come.
            Some(q) if q.kind == Kind::Read(addr) => { let w = self.ack_timeout; self.add_strays((q.tries + 1).saturating_sub(q.acks), w); q.seq }
            other => { self.pending = other; 0 }
        };
        self.learn(addr, &p[4..9], seq);
    }

    fn on_ack(&mut self) {
        match self.pending.take() {
            // A late ACK for something already dealt with (a datagram sent more than once, STOP, an answered read).
            None => { self.strays = self.strays.saturating_sub(1); }
            Some(mut p) if matches!(p.kind, Kind::Read(_)) => { p.acks += 1; self.pending = Some(p); }
            Some(p) => {
                // Sent more than once: the other tries' answers may still come, and must not count for the next one.
                let w = self.stray_wait;
                self.add_strays((p.tries + 1).saturating_sub(p.acks + 1), w);
                if p.kind == Kind::Chunk { if let Some(j) = &mut self.job { j.acked += 1; if j.acked == j.chunks { j.done_seq = self.seq; } } }
            }
        }
    }
    fn on_bad(&mut self, refused: bool) {
        let Some(mut p) = self.pending.take() else { return };
        p.acks += 1;
        // A refused part of a job (other than the first) may have been half taken: the job is not what was checked.
        if refused && p.kind == Kind::Chunk && self.job.as_ref().is_some_and(|j| j.acked > 0) {
            self.fail_job("The laser refused part of the job, so BurnWorks stopped it. How to fix it: check the laser's scramble key and model in the device settings, then start the job again.");
            return;
        }
        self.again(p);
    }
    /// Sends a datagram again, or gives up after `TRIES`.
    fn again(&mut self, p: Pending) {
        if p.tries + 1 < TRIES { self.transmit(p.kind, p.payload, p.tries + 1, p.acks); return; }
        let w = self.stray_wait;
        self.add_strays((p.tries + 1).saturating_sub(p.acks), w);
        match p.kind {
            Kind::Chunk => self.fail_job("The laser stopped answering while the job was being sent, so BurnWorks stopped it. How to fix it: check the network cable and the laser's address, then start the job again."),
            Kind::Cmd => self.events.push(Event::Line("The laser did not confirm a move. How to fix it: check the network cable and the laser's address.".into())),
            Kind::Read(_) => {}
        }
    }
    fn fail_job(&mut self, why: &str) { self.stop(); self.events.push(Event::Lost(why.into())); }

    fn follow_stop(&mut self) {
        let Some(f) = &self.follow else { return };
        // Two "standing still" answers, asked after the first STOP and at least `idle_gap` apart.
        if f.idle_reads >= 2 {
            self.follow = None;
            self.events.push(Event::Line("The laser reports it has stopped.".into()));
            return;
        }
        if f.last.elapsed() < self.ack_timeout { return; }
        if f.sends >= STOP_SENDS {
            self.follow = None;
            self.events.push(Event::Lost("The laser has not confirmed STOP. How to fix it: press the laser's emergency stop button or switch it off, then check the network cable.".into()));
            return;
        }
        let r = self.send_stop_now();
        if let Some(f) = &mut self.follow { f.sends += 1; f.last = Instant::now(); }
        if let Err(e) = r { self.events.push(Event::Lost(format!("STOP could not be sent: {e}. How to fix it: press the laser's emergency stop button or switch it off now."))); }
        self.queue_read(ADDR_STATUS);
    }

    fn learn(&mut self, addr: [u8; 2], b: &[u8], seq: u64) {
        match addr {
            ADDR_CARD_ID => {
                let id = dec35(b);
                self.card_id = Some(id);
                let model = match id { 0x6510_6510 => "RDC6442S ", _ => "" };
                self.firmware = Firmware::Ruida(format!("{model}(card {id:X})").trim().to_string());
            }
            ADDR_BED_X | ADDR_BED_Y => {
                let v = abs_coord_value(b);
                // A bed of 0 or over 10 m is not believed: the laser stays unusable rather than unchecked.
                if !(1..=10_000_000).contains(&v) { return; }
                self.bed_um[(addr == ADDR_BED_Y) as usize] = Some(v);
                if let Some(bed) = self.bed() {
                    for (k, v) in [(130, bed[0] as f64 / 1000.0), (131, bed[1] as f64 / 1000.0), (30, S_FULL), (31, 0.0), (32, 1.0), (110, TOP_SPEED_MM_MIN), (111, TOP_SPEED_MM_MIN)] { self.settings.insert(k, v); }
                    self.gate.learn(&format!("$30={S_FULL}"));
                    self.gate.learn("$32=1");
                }
            }
            ADDR_STATUS => {
                let bits = dec35(b);
                self.bits = Some(bits);
                let still = bits & (BIT_RUNNING | BIT_MOVING) == 0;
                if still && !self.commands_left() { self.aim = None; if self.job.is_none() { self.paused = false; } }
                let gap = self.idle_gap;
                if let Some(f) = &mut self.follow {
                    if seq > f.seq { if still { count_idle(&mut f.idle_reads, &mut f.last_idle, gap); } else { f.idle_reads = 0; f.last_idle = None; } }
                }
                let paused = self.paused;
                if let Some(j) = &mut self.job {
                    if seq > j.start_seq && !still { j.saw_busy = true; j.idle_reads = 0; j.last_idle = None; }
                    if j.acked == j.chunks && seq > j.done_seq && still {
                        // The status bits are not confirmed on real boards: "standing still" only ends a job that was
                        // seen running or moving, and never while it is paused.
                        if paused { j.idle_reads = 0; j.last_idle = None; }
                        else if j.saw_busy { count_idle(&mut j.idle_reads, &mut j.last_idle, gap); }
                        else { j.idle_unseen += 1; }
                    }
                }
            }
            ADDR_POS_X => self.pos[0] = abs_coord_value(b) as f64 / 1000.0,
            ADDR_POS_Y => self.pos[1] = abs_coord_value(b) as f64 / 1000.0,
            _ => {}
        }
    }

    pub fn state(&self) -> State {
        match self.bits {
            None => State::Unknown,
            Some(b) if b & (BIT_RUNNING | BIT_MOVING) != 0 || self.job.is_some() => {
                if self.paused { State::Hold } else if self.job.is_none() && b & BIT_RUNNING == 0 { State::Jog } else { State::Run }
            }
            Some(_) => State::Idle,
        }
    }
}

impl<T: Transport> Controller for RuidaLink<T> {
    fn stop(&mut self) { RuidaLink::stop(self) }
    fn clear_stop(&mut self) { RuidaLink::clear_stop(self) }
    fn send(&mut self, line: &str) -> Result<(), Refusal> { RuidaLink::send(self, line) }
    fn start_job_with(&mut self, job: &CheckedJob, start: &str, end: &str) -> Result<(), Refusal> { RuidaLink::start_job_with(self, job, start, end) }
    fn start_stream(&mut self, file: &[String]) -> Result<(), Refusal> { RuidaLink::start_stream(self, file) }
    fn start_continue(&mut self, _fit: Option<&Fit>) -> Result<(), Refusal> {
        Err(no("continuing a stopped job is not available on Ruida lasers yet. How to fix it: start the job again from the beginning"))
    }
    fn dot(&mut self, _x: f64, _y: f64, _s: f64) -> Result<(), Refusal> {
        Err(no("the Align dot is not available on Ruida lasers yet. How to fix it: use the laser's own red dot pointer"))
    }
    fn dot_off(&mut self) {}
    fn pause(&mut self) { RuidaLink::pause(self) }
    fn resume(&mut self) { RuidaLink::resume(self) }
    fn cancel_jog(&mut self) { RuidaLink::cancel_jog(self) }
    fn ask_status(&mut self) { RuidaLink::ask_status(self) }
    fn poll(&mut self) { RuidaLink::poll(self) }
    fn take_events(&mut self) -> Vec<Event> { std::mem::take(&mut self.events) }
    fn status(&self) -> Status {
        Status {
            state: Some(self.state()),
            work: self.pos,
            wco: Some([0.0; 3]), // Ruida has no work offsets
            max_s: self.gate.max_s().map(|m| m.get()),
            settings: self.settings.clone(),
            busy: self.busy(),
            may_be_on: self.job.is_some() || self.follow.is_some(),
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

// ---------------------------------------------------------------------------------------------------------------
// Laser-off connection test

/// What the connection test found out. Every value is None when the laser did not answer that question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Probe {
    /// The scramble key the laser understood (0x88 on most boards, 0x11 on older ones).
    pub key: Option<u8>,
    pub card_id: Option<u64>,
    pub status: Option<u64>,
    /// Head position and bed size in millimetres.
    pub pos_mm: [Option<f64>; 2],
    pub bed_mm: [Option<f64>; 2],
    /// Datagrams sent, and the one-byte answers to them: ACK (taken), NAK (sum did not fit), ERR (refused).
    pub sent: u32,
    pub acks: u32,
    pub naks: u32,
    pub errs: u32,
}

/// The laser-off connection test: asks the laser who it is, its status, where the head is and how big the bed is.
/// It sends ONLY memory reads (DA 00), one at a time: nothing that moves the head, switches the beam, starts,
/// stops or changes a setting, and nothing on the keypad channel. Each question waits up to `wait` for its answer.
/// When the laser does not answer the first question with one key, the other key is tried.
pub fn probe<T: Transport>(t: &mut T, wait: Duration) -> Probe {
    let mut p = Probe::default();
    for key in [DEFAULT_KEY, 0x11] {
        if let Some(v) = probe_read(t, key, ADDR_CARD_ID, wait, &mut p) { p.key = Some(key); p.card_id = Some(v as u64); break; }
    }
    let Some(key) = p.key else { return p };
    p.status = probe_read(t, key, ADDR_STATUS, wait, &mut p).map(|v| v as u64);
    let mm = |v: Option<i64>| v.map(|u| u as f64 / 1000.0);
    p.pos_mm = [mm(probe_read(t, key, ADDR_POS_X, wait, &mut p)), mm(probe_read(t, key, ADDR_POS_Y, wait, &mut p))];
    p.bed_mm = [mm(probe_read(t, key, ADDR_BED_X, wait, &mut p)), mm(probe_read(t, key, ADDR_BED_Y, wait, &mut p))];
    p
}

/// One memory read for the connection test: the value at `addr`, or None when no answer for it came in time.
fn probe_read<T: Transport>(t: &mut T, key: u8, addr: [u8; 2], wait: Duration, p: &mut Probe) -> Option<i64> {
    let _ = t.recv();  // anything left over from an earlier question is not this answer
    if t.send(&datagram(&[0xDA, 0x00, addr[0], addr[1]], key)).is_err() { return None; }
    p.sent += 1;
    let end = Instant::now() + wait;
    loop {
        for d in t.recv().unwrap_or_default() {
            let plain = unscramble_all(&d, key);
            match plain.as_slice() {
                [ACK] => p.acks += 1,
                [NAK] => p.naks += 1,
                [ERR] => p.errs += 1,
                [0xDA, 0x01, a, b, rest @ ..] if [*a, *b] == addr && rest.len() >= 5 => return Some(abs_coord_value(&rest[..5])),
                _ => {}
            }
        }
        if Instant::now() >= end { return None; }
        std::thread::sleep(Duration::from_millis(15));
    }
}

impl Probe {
    /// The result in plain words, ready to copy into a report.
    pub fn report(&self) -> String {
        let mut s = String::new();
        let Some(key) = self.key else {
            s += "The laser did not answer.\n\n";
            if self.naks > 0 { s += &format!("It said the check sum did not fit {} times: it is there, but expects the sum worked out differently. Please report this with your controller's model.\n", self.naks); }
            else if self.errs > 0 || self.acks > 0 { s += "It took the questions but sent no answers BurnWorks understood. Please report this with your controller's model.\n"; }
            else { s += "How to fix it: check the network cable, that the IP address is the one on the laser's panel, that the laser is switched on, and that no other laser program is open.\n"; }
            return s;
        };
        let f = |v: Option<f64>| v.map(|x| format!("{x:.1} mm")).unwrap_or_else(|| "no answer".into());
        s += "The laser answered. The beam stayed off and nothing moved.\n\n";
        s += &format!("Scramble key: 0x{key:02X}\n");
        s += &format!("Card id: {}\n", self.card_id.map(|v| format!("0x{v:X}")).unwrap_or_else(|| "no answer".into()));
        s += &format!("Status: {}\n", self.status.map(|v| format!("0x{v:X} (job running: {}, moving: {})", if v & BIT_RUNNING != 0 { "yes" } else { "no" }, if v & BIT_MOVING != 0 { "yes" } else { "no" })).unwrap_or_else(|| "no answer".into()));
        s += &format!("Head position: X {}, Y {}\n", f(self.pos_mm[0]), f(self.pos_mm[1]));
        s += &format!("Bed size: {} x {}\n", f(self.bed_mm[0]), f(self.bed_mm[1]));
        s += &format!("Questions sent: {}; taken: {}; sum did not fit: {}; refused: {}\n", self.sent, self.acks, self.naks, self.errs);
        s
    }
}
