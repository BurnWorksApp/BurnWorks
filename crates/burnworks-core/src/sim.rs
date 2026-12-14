//! Pretend laser: behaves like a GRBL 1.1 controller closely enough to test against.
//! Keeps a 128-byte buffer and records what was done to it. In the fast mode used by tests it runs one line per
//! `read`. In real-time mode (the practice laser) it works like GRBL's planner: up to 15 moves are accepted ahead and
//! run back to back, each taking as long as on a real laser, whenever BurnWorks happens to look.

use crate::gate::words;
use crate::grbl::{Port, RESET};
use std::collections::VecDeque;

pub struct SimLaser {
    buf: VecDeque<u8>,
    out: String,
    pub log: Vec<u8>,
    pub lines_run: usize,
    pub peak_buffer: usize,
    pub peak_s: f64,
    pub beam_on: bool,
    s: f64,
    mode: u8,
    held: bool,
    dead: bool,
    pos: [f64; 3],
    pub wco: [f64; 3],
    /// Settings that can be changed with $N=value (the safety ones are refused before they get here).
    settings: Vec<(u32, f64)>,
    /// Real-time mode (the practice laser in BurnWorks): each move takes as long as on a real laser, and the
    /// position moves along the way. Off for the fast tests.
    pub realtime: bool,
    feed: f64,
    rapid_move: bool,
    /// Real-time mode: moves accepted and not yet finished, run one after another.
    plan: VecDeque<Seg>,
    /// Real-time mode: when a feed hold (!) froze the motion.
    hold_at: Option<std::time::Instant>,
    /// Reset while moving: like GRBL, the position is no longer trusted and only $H (home) or $X (unlock) clear it.
    pub alarm: bool,
    /// Real-time mode: a G4 wait runs until then. Like GRBL, it starts once the moves before it are done, nothing
    /// after it is read until it ends, the laser reports Idle meanwhile, and its "ok" comes at the end.
    dwell_until: Option<std::time::Instant>,
    /// Real-time mode: a jog ($J=) moves until then. Like GRBL, the laser reports Jog meanwhile and refuses ordinary
    /// G-code lines with error 9 until the jog has finished.
    jog_until: Option<std::time::Instant>,
}

/// One move in real-time mode: from, to, when it starts and when it ends.
#[derive(Clone, Copy)]
struct Seg { from: [f64; 3], to: [f64; 3], t0: std::time::Instant, t1: std::time::Instant }

/// How many moves GRBL's planner holds ahead (16 blocks, one of them running).
const PLANNER: usize = 15;

impl Default for SimLaser { fn default() -> Self { Self::new() } }

impl SimLaser {
    pub fn new() -> Self {
        SimLaser { buf: VecDeque::new(), out: "\r\nGrbl 1.1h ['$' for help]\r\n".into(), log: vec![], lines_run: 0, peak_buffer: 0, peak_s: 0.0, beam_on: false, s: 0.0, mode: 0, held: false, dead: false, pos: [0.0; 3], wco: [0.0; 3], settings: vec![(30, 1000.0), (31, 0.0), (32, 1.0), (100, 80.0), (101, 80.0), (110, 6000.0), (130, 400.0), (131, 400.0)], realtime: false, feed: 1000.0, rapid_move: true, plan: VecDeque::new(), hold_at: None, alarm: false, dwell_until: None, jog_until: None }
    }
    /// A jog is still moving (real-time mode only; in the fast mode moves finish at once).
    fn jogging(&self) -> bool { self.jog_until.is_some_and(|t| t > self.clock()) }
    /// The practice laser: moves take real time.
    pub fn realtime() -> Self { SimLaser { realtime: true, ..Self::new() } }
    /// The same pretend laser with one setting changed (another laser's bed size, top speed or 100% value).
    pub fn with_setting(mut self, k: u32, v: f64) -> Self { match self.settings.iter_mut().find(|s| s.0 == k) { Some(s) => s.1 = v, None => self.settings.push((k, v)) } self }
    pub fn inject(&mut self, s: &str) { self.out.push_str(s); }
    /// The motion clock: stands still during a feed hold.
    fn clock(&self) -> std::time::Instant { self.hold_at.unwrap_or_else(std::time::Instant::now) }
    fn moving(&self) -> bool { self.realtime && self.plan.back().is_some_and(|s| s.t1 > self.clock()) }
    /// Where the head is now (part way along the current move in real-time mode).
    fn here(&self) -> [f64; 3] {
        if !self.moving() { return self.pos; }
        let c = self.clock();
        let Some(s) = self.plan.iter().find(|s| s.t1 > c) else { return self.pos };
        if c <= s.t0 { return s.from; }
        let f = ((c - s.t0).as_secs_f64() / (s.t1 - s.t0).as_secs_f64().max(1e-9)).clamp(0.0, 1.0);
        std::array::from_fn(|i| s.from[i] + (s.to[i] - s.from[i]) * f)
    }
    /// Queues a real-time move from `old` to the new position at `speed` mm/min, starting when the one before ends.
    fn timed(&mut self, old: [f64; 3], speed: f64) {
        if !self.realtime { return; }
        let d = ((self.pos[0] - old[0]).powi(2) + (self.pos[1] - old[1]).powi(2) + (self.pos[2] - old[2]).powi(2)).sqrt();
        let c = self.clock();
        let t0 = self.plan.back().map_or(c, |s| s.t1.max(c));
        self.plan.push_back(Seg { from: old, to: self.pos, t0, t1: t0 + std::time::Duration::from_secs_f64(d / speed.max(1.0) * 60.0) });
    }
    fn top_speed(&self) -> f64 { self.settings.iter().find(|s| s.0 == 110).map(|s| s.1).unwrap_or(6000.0) }
    pub fn unplug(&mut self) { self.dead = true; }

    fn run(&mut self, line: &str) {
        self.lines_run += 1;
        if line == "$$" { for (k, v) in &self.settings { self.out.push_str(&format!("${k}={v:.3}\r\n")); } self.out.push_str("ok\r\n"); return; }
        if let Some((k, v)) = line.strip_prefix('$').and_then(|r| r.split_once('=')).and_then(|(k, v)| Some((k.parse::<u32>().ok()?, v.parse::<f64>().ok()?))) {
            match self.settings.iter_mut().find(|s| s.0 == k) { Some(s) => s.1 = v, None => self.settings.push((k, v)) }
            self.out.push_str("ok\r\n");
            return;
        }
        if let Some(j) = line.strip_prefix("$J=") {
            let w = words(j).unwrap_or_default();
            let rel = w.contains(&('G', 91.0));
            let old = self.pos;
            let f = w.iter().find(|x| x.0 == 'F').map(|x| x.1).unwrap_or(self.top_speed());
            for (l, v) in w { let i = match l { 'X' => 0, 'Y' => 1, 'Z' => 2, _ => continue }; self.pos[i] = if rel { self.pos[i] + v } else { v }; }
            self.timed(old, f);
            if self.realtime { self.jog_until = self.plan.back().map(|s| s.t1); }
            self.out.push_str("ok\r\n");
            return;
        }
        if line == "$H" { self.pos = [0.0; 3]; self.alarm = false; }
        if line == "$X" { self.alarm = false; }
        if (self.alarm || self.jogging()) && !line.starts_with('$') { self.out.push_str("error:9\r\n"); return; }
        if line == "$I" { self.out.push_str("[VER:1.1h.20190825:]\r\n[OPT:V,15,128]\r\nok\r\n"); return; }
        if line.starts_with('$') { self.out.push_str("ok\r\n"); return; }
        match words(line) {
            Ok(w) => {
                let old = self.pos;
                for (l, v) in w {
                    match (l, v) {
                        ('M', v) if v == 3.0 || v == 4.0 => self.mode = v as u8,
                        ('M', v) if v == 5.0 || v == 2.0 || v == 30.0 => self.mode = 0,
                        ('S', v) => { self.s = v; self.peak_s = self.peak_s.max(v); }
                        ('G', v) if v == 0.0 => self.rapid_move = true,
                        ('G', v) if v == 1.0 => self.rapid_move = false,
                        ('F', v) if v > 0.0 => self.feed = v,
                        ('X', v) => self.pos[0] = v,
                        ('Y', v) => self.pos[1] = v,
                        ('Z', v) => self.pos[2] = v,
                        _ => {}
                    }
                }
                self.beam_on = self.mode != 0 && self.s > 0.0;
                // G4 P: wait that many seconds (the laser stays as it is).
                if let Some(p) = words(line).ok().filter(|w| w.contains(&('G', 4.0))).and_then(|w| w.iter().find(|x| x.0 == 'P').map(|x| x.1)) {
                    if self.realtime { let c = self.clock(); let t0 = self.plan.back().map_or(c, |s| s.t1.max(c)); self.dwell_until = Some(t0 + std::time::Duration::from_secs_f64(p.clamp(0.0, 3600.0))); return; }
                    self.out.push_str("ok\r\n");
                    return;
                }
                let speed = if self.rapid_move { self.top_speed() } else { self.feed };
                self.timed(old, speed);
                self.out.push_str("ok\r\n");
            }
            Err(_) => self.out.push_str("error:2\r\n"),
        }
    }
}

impl Port for SimLaser {
    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        if self.dead { return Err("the USB cable is unplugged".into()); }
        for &b in bytes {
            self.log.push(b);
            match b {
                // Reset while the motors are moving loses steps (ALARM 3); during a wait (G4) nothing moves.
                RESET => { let c = self.clock(); let lost = self.realtime && self.plan.iter().any(|s| s.t1 > c && s.from != s.to); if lost { self.alarm = true; } self.pos = self.here(); self.plan.clear(); self.hold_at = None; self.dwell_until = None; self.jog_until = None; self.buf.clear(); self.beam_on = false; self.mode = 0; self.s = 0.0; self.held = false;
                    // A second reset straight after the first does not take back the ALARM the first one already sent.
                    let sent = if self.out.contains("ALARM:3") { "ALARM:3\r\n" } else { "" };
                    self.out = sent.to_string() + &if lost { "ALARM:3\r\n\r\nGrbl 1.1h ['$' for help]\r\n[MSG:'$H'|'$X' to unlock]\r\n".into() } else if self.alarm { "\r\nGrbl 1.1h ['$' for help]\r\n[MSG:'$H'|'$X' to unlock]\r\n".to_string() } else { "\r\nGrbl 1.1h ['$' for help]\r\n".to_string() }; }
                b'?' => { let st = if self.alarm { "Alarm" } else if self.held { "Hold:0" } else if self.jogging() { "Jog" } else if (self.buf.is_empty() || self.dwell_until.is_some()) && !self.moving() { "Idle" } else { "Run" }; let p = self.here(); self.out.push_str(&format!("<{st}|MPos:{:.3},{:.3},{:.3}|FS:0,{}|WCO:{:.3},{:.3},{:.3}>\r\n", p[0], p[1], p[2], self.s, self.wco[0], self.wco[1], self.wco[2])); }
                b'!' => { if self.realtime && self.hold_at.is_none() { self.hold_at = Some(std::time::Instant::now()); } self.held = true; }
                b'~' => {
                    if let Some(h) = self.hold_at.take() { let d = h.elapsed(); for s in self.plan.iter_mut() { s.t0 += d; s.t1 += d; } }
                    self.held = false;
                }
                0x85 => {}
                _ => self.buf.push_back(b),
            }
        }
        self.peak_buffer = self.peak_buffer.max(self.buf.len());
        Ok(())
    }

    fn read(&mut self) -> Result<Vec<u8>, String> {
        if self.dead { return Err("the USB cable is unplugged".into()); }
        if self.realtime {
            // Finished moves leave the planner; new lines are accepted while it has room.
            let c = self.clock();
            while self.plan.front().is_some_and(|s| s.t1 <= c) { self.plan.pop_front(); }
            if self.dwell_until.is_some_and(|t| t <= std::time::Instant::now()) { self.dwell_until = None; self.out.push_str("ok\r\n"); }
            while !self.held && self.dwell_until.is_none() && self.plan.len() < PLANNER {
                let Some(i) = self.buf.iter().position(|&b| b == b'\n') else { break };
                let l: Vec<u8> = self.buf.drain(..=i).collect();
                let l = String::from_utf8_lossy(&l).trim().to_string();
                self.run(&l);
            }
        } else if !self.held {
            if let Some(i) = self.buf.iter().position(|&b| b == b'\n') {
                let l: Vec<u8> = self.buf.drain(..=i).collect();
                let l = String::from_utf8_lossy(&l).trim().to_string();
                self.run(&l);
            }
        }
        Ok(std::mem::take(&mut self.out).into_bytes())
    }
}
