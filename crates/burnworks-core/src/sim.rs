//! Pretend laser: behaves like a GRBL 1.1 controller closely enough to test against.
//! Keeps a 128-byte buffer and records what was done to it. In the fast mode used by tests it runs one line per
//! `read`. In real-time mode (the practice laser) it works like GRBL's planner: up to 15 moves are accepted ahead and
//! run back to back, each taking as long as on a real laser (speeding up, slowing for corners and stopping by the
//! laser's own settings, see `motion`), whenever BurnWorks happens to look.

use crate::gate::words;
use crate::grbl::{Port, RESET};
use crate::motion::{self, Block, Limits, Stops, PLANNER};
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
    /// The part of `wco` set by G92: a reset clears it.
    g92: [f64; 3],
    /// Settings that can be changed with $N=value (the safety ones are refused before they get here).
    settings: Vec<(u32, f64)>,
    /// Real-time mode (the practice laser in BurnWorks): each move takes as long as on a real laser, and the
    /// position moves along the way. Off for the fast tests.
    pub realtime: bool,
    feed: f64,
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
    /// Real-time mode: which lines made the head stop, and whether the next move starts from a stand.
    stops: Stops,
    from_stand: bool,
    /// Real-time mode: the rest of an arc (G2, G3), point by point, with its speed. Its "ok" comes when all of it is planned.
    pieces: VecDeque<([f64; 3], f64)>,
    arc_at: [f64; 3],
    /// 0 travel, 1 line, 2 and 3 arcs; and 25.4 after G20 (inches).
    motion: u8,
    unit: f64,
    /// Speed, travel and power overrides in percent, changed by GRBL's real-time bytes 0x90-0x9D (reported as Ov:).
    pub ov: [u32; 3],
    /// The override bytes received, in order (kept apart from the log, which holds the lines).
    pub overrides: Vec<u8>,
}

/// One move in real-time mode: from, to, how its speed changes on the way, when it starts and when it ends.
#[derive(Clone, Copy)]
struct Seg { from: [f64; 3], to: [f64; 3], b: Block, t0: std::time::Instant, t1: std::time::Instant }

impl Seg {
    fn at(&self, c: std::time::Instant) -> [f64; 3] {
        let f = (self.b.at(c.saturating_duration_since(self.t0).as_secs_f64()).0 / self.b.len()).clamp(0.0, 1.0);
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * f)
    }
}

impl Default for SimLaser { fn default() -> Self { Self::new() } }

impl SimLaser {
    pub fn new() -> Self {
        SimLaser { buf: VecDeque::new(), out: "\r\nGrbl 1.1h ['$' for help]\r\n".into(), log: vec![], lines_run: 0, peak_buffer: 0, peak_s: 0.0, beam_on: false, s: 0.0, mode: 0, held: false, dead: false, pos: [0.0; 3], wco: [0.0; 3], g92: [0.0; 3], settings: vec![(11, motion::USUAL_CORNER), (30, 1000.0), (31, 0.0), (32, 1.0), (100, 80.0), (101, 80.0), (110, 6000.0), (111, 6000.0), (120, motion::USUAL_ACCEL), (121, motion::USUAL_ACCEL), (130, 400.0), (131, 400.0)], realtime: false, feed: 1000.0, plan: VecDeque::new(), hold_at: None, alarm: false, dwell_until: None, jog_until: None, stops: Stops::default(), from_stand: false, pieces: VecDeque::new(), arc_at: [0.0; 3], motion: 0, unit: 1.0, ov: [100; 3], overrides: vec![] }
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
        s.at(c)
    }
    /// Queues a real-time move at `speed` mm/min (or the laser's top speed, if that is less) and plans the waiting moves again, as GRBL does:
    /// the running move goes on from the speed it has, and no longer stops at its end if the next one follows on.
    fn timed(&mut self, from: [f64; 3], to: [f64; 3], speed: f64) {
        if !self.realtime { return; }
        let lim = self.limits();
        let Some(mut b) = Block::new(std::array::from_fn(|i| to[i] - from[i]), speed, &lim) else { return };
        let c = self.clock();
        while self.plan.front().is_some_and(|s| s.t1 <= c) { self.plan.pop_front(); }
        if let Some(p) = self.plan.back().filter(|_| !self.from_stand) { b = b.after(&p.b, &lim); }
        self.from_stand = false;
        if let Some(s) = self.plan.front_mut().filter(|s| s.t0 < c) { *s = Seg { from: s.at(c), b: s.b.rest((c - s.t0).as_secs_f64()), t0: c, ..*s }; }
        let start = self.plan.front().map_or(c, |s| s.t0);
        self.plan.push_back(Seg { from, to, b, t0: c, t1: c });
        let mut row: Vec<Block> = self.plan.iter().map(|s| s.b).collect();
        motion::plan(&mut row);
        let mut t = start;
        for (s, b) in self.plan.iter_mut().zip(row) { s.b = b; s.t0 = t; t += std::time::Duration::from_secs_f64(b.secs()); s.t1 = t; }
    }
    fn top_speed(&self) -> f64 { self.settings.iter().find(|s| s.0 == 110).map(|s| s.1).unwrap_or(6000.0) }
    fn limits(&self) -> Limits { Limits::from_settings(|k| self.settings.iter().find(|s| s.0 == k).map(|s| s.1), 6000.0) }
    pub fn unplug(&mut self) { self.dead = true; }
    /// The power the laser burns at now: the S value with the power override, never above 100% ($30), as GRBL.
    pub fn power_now(&self) -> f64 { let max = self.settings.iter().find(|s| s.0 == 30).map_or(1000.0, |s| s.1); (self.s * self.ov[2] as f64 / 100.0).min(max) }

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
            for (l, v) in w { let i = match l { 'X' => 0, 'Y' => 1, 'Z' => 2, _ => continue }; self.pos[i] = if rel { self.pos[i] + v } else { v + self.wco[i] }; }
            self.from_stand = false;
            self.timed(old, self.pos, f);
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
                if self.stops.line(&w) { self.from_stand = true; }
                if w.contains(&('G', 20.0)) { self.unit = 25.4; } else if w.contains(&('G', 21.0)) { self.unit = 1.0; }
                let u = self.unit;
                // A new zero point: nothing moves. G92 says where the head counts as being, G92.1 forgets that; G10 L2 sets
                // the offset itself and G10 L20 works like G92 but stays after a reset.
                let g = |n: f64| w.contains(&('G', n));
                if g(92.0) || g(92.1) || g(10.0) {
                    if g(92.1) { for i in 0..3 { self.wco[i] -= std::mem::take(&mut self.g92[i]); } }
                    else { for &(l, v) in &w { let i = match l { 'X' => 0, 'Y' => 1, 'Z' => 2, _ => continue };
                        let new = if g(10.0) && w.contains(&('L', 2.0)) { v * u + self.g92[i] } else { self.pos[i] - v * u };
                        if g(92.0) { self.g92[i] += new - self.wco[i]; }
                        self.wco[i] = new;
                    } }
                    self.out.push_str("ok\r\n");
                    return;
                }
                let (mut i, mut j, mut r) = (0.0, 0.0, None);
                for (l, v) in w {
                    match (l, v) {
                        ('M', v) if v == 3.0 || v == 4.0 => self.mode = v as u8,
                        ('M', v) if v == 5.0 || v == 2.0 || v == 30.0 => self.mode = 0,
                        ('S', v) => { self.s = v; self.peak_s = self.peak_s.max(v); }
                        ('G', v) if v == 0.0 || v == 1.0 || v == 2.0 || v == 3.0 => self.motion = v as u8,
                        ('F', v) if v > 0.0 => self.feed = v * u,
                        ('X', v) => self.pos[0] = v * u + self.wco[0],
                        ('Y', v) => self.pos[1] = v * u + self.wco[1],
                        ('Z', v) => self.pos[2] = v * u + self.wco[2],
                        ('I', v) => i = v * u,
                        ('J', v) => j = v * u,
                        ('R', v) => r = Some(v * u),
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
                // Travel goes as fast as each axis allows.
                let speed = if self.motion == 0 { f64::MAX } else { self.feed * self.ov[0] as f64 / 100.0 };
                if self.realtime && self.motion >= 2 && (i != 0.0 || j != 0.0 || r.is_some()) {
                    let p = motion::arc((old[0], old[1]), (self.pos[0], self.pos[1]), i, j, r, self.motion == 2);
                    let n = (p.len() - 1) as f64;
                    self.arc_at = old;
                    self.pieces = p.iter().enumerate().skip(1).map(|(k, q)| ([q.0, q.1, old[2] + (self.pos[2] - old[2]) * k as f64 / n], speed)).collect();
                    return;
                }
                self.timed(old, self.pos, speed);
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
            // Speed (0x90-0x94) and power (0x99-0x9D) overrides, as GRBL: back to 100%, +10, -10, +1, -1, kept 10-200%.
            if (0x90..=0x94).contains(&b) || (0x99..=0x9D).contains(&b) {
                self.overrides.push(b);
                let (i, k) = if b < 0x99 { (0, b - 0x90) } else { (2, b - 0x99) };
                self.ov[i] = match k { 0 => 100, 1 => self.ov[i] + 10, 2 => self.ov[i].saturating_sub(10), 3 => self.ov[i] + 1, _ => self.ov[i].saturating_sub(1) }.clamp(10, 200);
                continue;
            }
            self.log.push(b);
            match b {
                // Reset while the motors are moving loses steps (ALARM 3); during a wait (G4) nothing moves.
                RESET => { let c = self.clock(); let lost = self.realtime && self.plan.iter().any(|s| s.t1 > c && s.from != s.to); if lost { self.alarm = true; } self.pos = self.here(); self.plan.clear(); for i in 0..3 { self.wco[i] -= std::mem::take(&mut self.g92[i]); } self.pieces.clear(); self.stops = Stops::default(); self.from_stand = false; self.motion = 0; self.unit = 1.0; self.hold_at = None; self.dwell_until = None; self.jog_until = None; self.buf.clear(); self.ov = [100; 3]; self.beam_on = false; self.mode = 0; self.s = 0.0; self.held = false;
                    // A second reset straight after the first does not take back the ALARM the first one already sent.
                    let sent = if self.out.contains("ALARM:3") { "ALARM:3\r\n" } else { "" };
                    self.out = sent.to_string() + &if lost { "ALARM:3\r\n\r\nGrbl 1.1h ['$' for help]\r\n[MSG:'$H'|'$X' to unlock]\r\n".into() } else if self.alarm { "\r\nGrbl 1.1h ['$' for help]\r\n[MSG:'$H'|'$X' to unlock]\r\n".to_string() } else { "\r\nGrbl 1.1h ['$' for help]\r\n".to_string() }; }
                b'?' => { let st = if self.alarm { "Alarm" } else if self.held { "Hold:0" } else if self.jogging() { "Jog" } else if (self.buf.is_empty() || self.dwell_until.is_some()) && !self.moving() { "Idle" } else { "Run" }; let p = self.here(); self.out.push_str(&format!("<{st}|MPos:{:.3},{:.3},{:.3}|FS:0,{}|WCO:{:.3},{:.3},{:.3}|Ov:{},{},{}>\r\n", p[0], p[1], p[2], self.power_now(), self.wco[0], self.wco[1], self.wco[2], self.ov[0], self.ov[1], self.ov[2])); }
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
                if let Some((to, speed)) = self.pieces.pop_front() {
                    let from = std::mem::replace(&mut self.arc_at, to);
                    self.timed(from, to, speed);
                    if self.pieces.is_empty() { self.out.push_str("ok\r\n"); }
                    continue;
                }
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
