//! How long moves really take. A laser head cannot change speed at once: it speeds up from a stand, slows down for
//! corners and stops at the end. GRBL plans this a few moves ahead from its own settings: top speed ($110-$112),
//! acceleration ($120-$122) and how far a corner may be cut ($11). The same rules are followed here, for the time
//! estimate and for the practice laser, so the two agree. Nothing here changes what is sent to a laser.

/// How many moves GRBL holds ahead (16 blocks, one of them running).
pub const PLANNER: usize = 15;
/// Used when a laser does not report its acceleration (mm/s2) or corner setting (mm).
pub const USUAL_ACCEL: f64 = 500.0;
pub const USUAL_CORNER: f64 = 0.01;

/// What limits the head: top speed (mm/min) and acceleration (mm/s2) of X, Y and Z, and the corner setting (mm).
/// `rounds`: how many times the controller runs the whole job (galvo repeat marking; 1 for every other laser).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits { pub speed: [f64; 3], pub accel: [f64; 3], pub corner: f64, pub rounds: f64 }

impl Limits {
    /// From the laser's numbered settings. `speed` is used for an axis whose top speed it does not report.
    pub fn from_settings(get: impl Fn(u32) -> Option<f64>, speed: f64) -> Limits {
        let g = |k: u32| get(k).filter(|v| v.is_finite() && *v > 0.0);
        let (x, ax) = (g(110).unwrap_or(speed), g(120).or(g(121)).unwrap_or(USUAL_ACCEL));
        Limits {
            speed: [x, g(111).unwrap_or(x), g(112).unwrap_or(x)],
            accel: [ax, g(121).unwrap_or(ax), g(122).unwrap_or(ax)],
            corner: g(11).unwrap_or(USUAL_CORNER),
            rounds: 1.0,
        }
    }
    /// A laser that keeps one speed all the way (a galvo's mirrors, or a controller whose ramps are not known).
    pub fn steady(speed: f64) -> Limits { Limits { speed: [speed; 3], accel: [f64::INFINITY; 3], corner: USUAL_CORNER, rounds: 1.0 } }
    /// The most an axis limit `l` allows along the direction `u`.
    fn along(l: &[f64; 3], u: &[f64; 3]) -> f64 { (0..3).filter(|&i| u[i].abs() > 1e-12).map(|i| l[i] / u[i].abs()).fold(f64::INFINITY, f64::min) }
}

/// One straight move being planned. Speeds are in mm/s; `v2` means speed squared.
#[derive(Clone, Copy, Debug)]
pub struct Block { len: f64, unit: [f64; 3], top: f64, accel: f64, corner_v2: f64, in_v2: f64, out_v2: f64 }

impl Block {
    /// A move by `d` mm at `speed` mm/min. None if it goes nowhere.
    pub fn new(d: [f64; 3], speed: f64, lim: &Limits) -> Option<Block> {
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if !(len > 1e-9 && len.is_finite()) { return None; }
        let unit = d.map(|v| v / len);
        let top = speed.min(Limits::along(&lim.speed, &unit)).max(1.0) / 60.0;
        Some(Block { len, unit, top, accel: Limits::along(&lim.accel, &unit), corner_v2: 0.0, in_v2: 0.0, out_v2: 0.0 })
    }
    /// Sets how fast the corner from `prev` into this move may be taken. Without this the move starts from a stand.
    pub fn after(mut self, prev: &Block, lim: &Limits) -> Block {
        let most = self.top.min(prev.top).powi(2);
        let cos = (0..3).map(|i| prev.unit[i] * self.unit[i]).sum::<f64>();
        self.corner_v2 = if cos > 0.999999 { most } else if !self.accel.is_finite() { most } else if cos < -0.999999 { 0.0 } else {
            // Half the angle between the way in (looked at backwards) and the way out.
            let half = (0.5 * (1.0 + cos)).sqrt();
            let turn: [f64; 3] = std::array::from_fn(|i| self.unit[i] - prev.unit[i]);
            let n = turn.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
            (Limits::along(&lim.accel, &turn.map(|v| v / n)) * lim.corner * half / (1.0 - half)).min(most)
        };
        self
    }
    /// The fastest it gets, squared.
    fn peak_v2(&self) -> f64 { (self.top * self.top).min((self.in_v2 + self.out_v2) / 2.0 + self.accel * self.len).max(self.in_v2).max(self.out_v2) }
    /// Seconds speeding up, keeping speed, and slowing down.
    fn parts(&self) -> [f64; 3] {
        if !self.accel.is_finite() { return [0.0, self.len / self.top, 0.0]; }
        let (p2, a) = (self.peak_v2(), self.accel);
        let p = p2.sqrt();
        let even = (self.len - (p2 - self.in_v2) / (2.0 * a) - (p2 - self.out_v2) / (2.0 * a)).max(0.0);
        [(p - self.in_v2.sqrt()) / a, even / p.max(1e-9), (p - self.out_v2.sqrt()) / a]
    }
    pub fn secs(&self) -> f64 { self.parts().iter().sum() }
    /// `t` seconds into the move: how far it has got (mm) and its speed (mm/s).
    pub fn at(&self, t: f64) -> (f64, f64) {
        if !self.accel.is_finite() { return ((self.top * t).clamp(0.0, self.len), self.top); }
        let [up, even, down] = self.parts();
        let (a, v0, p) = (self.accel, self.in_v2.sqrt(), self.peak_v2().sqrt());
        let t = t.clamp(0.0, up + even + down);
        let (d, v) = if t < up { (v0 * t + a * t * t / 2.0, v0 + a * t) } else {
            let (d1, e) = (v0 * up + a * up * up / 2.0, t - up);
            if e < even { (d1 + p * e, p) } else { let s = e - even; (d1 + p * even + p * s - a * s * s / 2.0, p - a * s) }
        };
        (d.clamp(0.0, self.len), v.max(0.0))
    }
    /// The rest of the move, `t` seconds in: it goes on from the speed it has.
    pub fn rest(mut self, t: f64) -> Block {
        let (d, v) = self.at(t);
        self.len = (self.len - d).max(1e-9);
        self.in_v2 = v * v;
        self
    }
    pub fn len(&self) -> f64 { self.len }
}

/// Plans a row of moves. The first keeps the speed it starts with; the last ends at a stand; no move goes faster
/// than lets the head stop within the moves GRBL can see ahead.
pub fn plan(b: &mut [Block]) {
    let n = b.len();
    if n == 0 { return; }
    let mut ahead: f64 = b.iter().take(PLANNER).map(|x| x.len).sum();
    for i in 1..n {
        ahead += b.get(i + PLANNER - 1).map_or(0.0, |x| x.len) - b[i - 1].len;
        b[i].in_v2 = b[i].corner_v2.min(2.0 * b[i].accel * ahead.max(b[i].len));
    }
    let mut next = 0.0;
    for i in (1..n).rev() { b[i].in_v2 = b[i].in_v2.min(next + 2.0 * b[i].accel * b[i].len); next = b[i].in_v2; }
    for i in 0..n {
        let reach = b[i].in_v2 + 2.0 * b[i].accel * b[i].len;
        if i + 1 < n { b[i + 1].in_v2 = b[i + 1].in_v2.min(reach); b[i].out_v2 = b[i + 1].in_v2; } else { b[i].out_v2 = 0.0; }
    }
}

/// Times a whole job, a part at a time so that a picture with millions of moves needs little memory.
pub struct Timer { lim: Limits, row: Vec<Block>, last: Option<Block>, out: Vec<f64> }

impl Timer {
    const PART: usize = 4096;
    /// Moves planned past the end of a part, so that where it is cut makes no difference.
    const PAST: usize = 64;
    pub fn new(lim: Limits) -> Timer { Timer { lim, row: Vec::with_capacity(Self::PART + Self::PAST), last: None, out: vec![] } }
    /// The head stops before the next move.
    pub fn stop(&mut self) { self.last = None; }
    /// Adds a move. False if it goes nowhere (then it gets no time of its own).
    pub fn add(&mut self, d: [f64; 3], speed: f64) -> bool {
        let Some(mut b) = Block::new(d, speed, &self.lim) else { return false };
        if let Some(p) = &self.last { b = b.after(p, &self.lim); }
        self.last = Some(b);
        self.row.push(b);
        if self.row.len() >= Self::PART + Self::PAST { self.take(Self::PART); }
        true
    }
    fn take(&mut self, n: usize) {
        plan(&mut self.row);
        self.out.extend(self.row[..n].iter().map(Block::secs));
        // The next part goes on at the speed this one reached: its first move keeps its planned starting speed.
        self.row.drain(..n);
    }
    /// Seconds for each move added, in order.
    pub fn finish(mut self) -> Vec<f64> { let n = self.row.len(); self.take(n); self.out }
}

/// Which lines make GRBL stop and wait until the moves before them are done: turning the laser on or off or changing
/// its mode (M3, M4, M5), switching air (M7, M8, M9), a new power on a line of its own, and a wait (G4).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stops { mode: u8, s: f64, air: u8 }

impl Stops {
    /// Reads one line (as letters and numbers) and says whether it makes the head stop.
    pub fn line(&mut self, words: &[(char, f64)]) -> bool {
        let was = *self;
        let (mut wait, mut moves) = (false, false);
        for &(l, v) in words {
            match l {
                'M' if v == 3.0 || v == 4.0 => self.mode = v as u8,
                'M' if v == 5.0 || v == 2.0 || v == 30.0 => self.mode = 0,
                'M' if v == 7.0 => self.air |= 1,
                'M' if v == 8.0 => self.air |= 2,
                'M' if v == 9.0 => self.air = 0,
                'S' if v.is_finite() => self.s = v,
                'G' if v == 4.0 => wait = true,
                'X' | 'Y' | 'Z' => moves = true,
                _ => {}
            }
        }
        wait || self.mode != was.mode || self.air != was.air || (self.s != was.s && self.mode != 0 && !moves)
    }
}

/// An arc from `a` to `b` as points 0.5 mm (at most 1 degree) apart, the way GRBL draws it: the centre is `a` plus
/// (i, j), or found from the radius `r` (negative: the longer way round). A whole circle when `a` and `b` are the
/// same. A straight line if the arc cannot be made.
pub fn arc(a: (f64, f64), b: (f64, f64), i: f64, j: f64, r: Option<f64>, clockwise: bool) -> Vec<(f64, f64)> {
    let (i, j) = match r {
        Some(r) => {
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let d = x.hypot(y);
            let q = 4.0 * r * r - x * x - y * y;
            if d < 1e-12 || q < 0.0 { return vec![a, b]; }
            let mut h = -q.sqrt() / d;
            if !clockwise { h = -h; }
            if r < 0.0 { h = -h; }
            (0.5 * (x - y * h), 0.5 * (y + x * h))
        }
        None => (i, j),
    };
    let c = (a.0 + i, a.1 + j);
    let rad = i.hypot(j);
    if rad < 1e-9 || !rad.is_finite() { return vec![a, b]; }
    let a0 = (a.1 - c.1).atan2(a.0 - c.0);
    let mut sweep = (b.1 - c.1).atan2(b.0 - c.0) - a0;
    const EPS: f64 = 5e-7;
    if clockwise { if sweep >= -EPS { sweep -= std::f64::consts::TAU; } } else if sweep <= EPS { sweep += std::f64::consts::TAU; }
    let n = ((sweep.abs() * rad / 0.5).max(sweep.abs().to_degrees())).ceil().clamp(1.0, 20_000.0) as usize;
    let mut v: Vec<(f64, f64)> = (0..n).map(|k| { let t = a0 + sweep * k as f64 / n as f64; (c.0 + rad * t.cos(), c.1 + rad * t.sin()) }).collect();
    v.push(b);
    v
}
