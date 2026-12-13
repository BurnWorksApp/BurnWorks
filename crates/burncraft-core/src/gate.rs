//! Power limit, place 3 of 3: the last gate. Every text line passes through here
//! before USB, including jobs, macros and anything typed in the console.

use crate::power::MaxS;

#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    MaxPowerUnknown,
    OverPower { s: f64, max: f64 },
    NegativePower,
    BadNumber(String),
    LaserOnRapid,
    LaserModeOff,
    ProtectedSetting(String),
    ControlCharacter,
    TooLong,
    Unsupported(String),
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::MaxPowerUnknown => write!(f, "The laser's 100% value ($30) is not known yet, so laser-on is blocked."),
            Refusal::OverPower { s, max } => write!(f, "Power S{s} is above the laser's 100% value ({max})."),
            Refusal::NegativePower => write!(f, "Power cannot be negative."),
            Refusal::BadNumber(w) => write!(f, "Cannot read the number in '{w}'."),
            Refusal::LaserOnRapid => write!(f, "A fast travel move with the laser in constant-on (M3) was blocked."),
            Refusal::LaserModeOff => write!(f, "The controller's laser mode ($32) is off or unknown, so laser-on is blocked."),
            Refusal::ProtectedSetting(s) => write!(f, "Changing {s} here is blocked because it affects laser safety."),
            Refusal::ControlCharacter => write!(f, "The line contains a control character."),
            Refusal::TooLong => write!(f, "The line is too long for the controller."),
            Refusal::Unsupported(w) => write!(f, "Command '{w}' is not supported."),
        }
    }
}

/// What the gate knows about the controller. Starts knowing nothing, so it starts closed.
#[derive(Clone, Debug, Default)]
pub struct Gate {
    max_s: Option<MaxS>,
    laser_mode: Option<bool>,
    motion: Motion,
    beam: Beam,
    s: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Motion { #[default] Rapid, Feed }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Beam { #[default] Off, Constant, Dynamic }

/// Splits a line into (letter, number) words, dropping comments and spaces.
pub fn words(line: &str) -> Result<Vec<(char, f64)>, Refusal> {
    let mut clean = String::new();
    let mut paren = false;
    for c in line.chars() {
        match c {
            '(' => paren = true,
            ')' => paren = false,
            ';' if !paren => break,
            _ if paren || c.is_whitespace() => {}
            _ => clean.push(c.to_ascii_uppercase()),
        }
    }
    let b: Vec<char> = clean.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let l = b[i];
        if !l.is_ascii_uppercase() { return Err(Refusal::BadNumber(l.to_string())); }
        let st = i + 1;
        let mut e = st;
        while e < b.len() && (b[e].is_ascii_digit() || matches!(b[e], '.' | '-' | '+')) { e += 1; }
        let t: String = b[st..e].iter().collect();
        let v: f64 = t.parse().map_err(|_| Refusal::BadNumber(format!("{l}{t}")))?;
        if !v.is_finite() { return Err(Refusal::BadNumber(format!("{l}{t}"))); }
        out.push((l, v));
        i = e;
    }
    Ok(out)
}

/// Start and end scripts (sent before and after a checked job) are never seen by the job checker, so they may
/// never burn or move the job: this stricter rule comes on top of the gate. Allowed: travel and feed moves with
/// the laser off, dwells, homing ($H, G28, G30), machine coordinates (G53), mm, absolute, air on or off. Refused:
/// any laser-on (M3, M4, S above 0), anything that shifts or rescales coordinates (G10, G20, G91, G92, G93,
/// work offsets other than G54), program end, arcs, and settings.
pub fn script_line(line: &str) -> Result<(), Refusal> {
    let t = line.trim();
    if t.is_empty() || t.starts_with(';') { return Ok(()); }
    if let Some(rest) = t.strip_prefix('$') { return if rest.trim().eq_ignore_ascii_case("H") { Ok(()) } else { Err(Refusal::ProtectedSetting(format!("{t} in a start or end script (only $H is allowed)"))) }; }
    for (l, v) in words(t)? {
        let ok = match l {
            'S' => v == 0.0,
            'G' => [0.0, 1.0, 4.0, 17.0, 21.0, 28.0, 30.0, 53.0, 54.0, 80.0, 90.0, 94.0].contains(&v),
            'M' => [5.0, 7.0, 8.0, 9.0].contains(&v),
            'X' | 'Y' | 'Z' | 'A' | 'F' | 'P' | 'N' => true,
            _ => false,
        };
        if !ok { return Err(Refusal::Unsupported(format!("{l}{v} in a start or end script (they may never turn the laser on or move the job)"))); }
    }
    Ok(())
}

impl Gate {
    pub fn new() -> Gate { Gate::default() }

    /// Learn from a settings line reported by the controller, such as `$30=1000`.
    pub fn learn(&mut self, report: &str) {
        let Some((k, v)) = report.trim().strip_prefix('$').and_then(|r| r.split_once('=')) else { return };
        let Ok(v) = v.trim().split_whitespace().next().unwrap_or("").parse::<f64>() else { return };
        match k { "30" => self.max_s = MaxS::new(v), "32" => self.laser_mode = Some(v == 1.0), _ => {} }
    }

    /// Call on disconnect, reset or alarm. Beam state goes back to off.
    pub fn after_reset(&mut self) { self.motion = Motion::Rapid; self.beam = Beam::Off; self.s = 0.0; }
    pub fn forget(&mut self) { *self = Gate::new(); }
    pub fn max_s(&self) -> Option<MaxS> { self.max_s }
    pub fn laser_commanded_on(&self) -> bool { self.beam != Beam::Off && self.s > 0.0 }

    /// Returns the exact line to send, or the reason it was refused. State only changes on success.
    pub fn check(&mut self, line: &str) -> Result<String, Refusal> {
        if line.chars().any(|c| c.is_control() || !c.is_ascii()) { return Err(Refusal::ControlCharacter); }
        let t = line.trim();
        if t.len() > 78 { return Err(Refusal::TooLong); }
        // Real-time characters must never travel inside a line.
        if t.contains(['!', '~', '?']) { return Err(Refusal::ControlCharacter); }
        if let Some(rest) = t.strip_prefix('$') { return self.check_dollar(t, rest); }
        let w = words(t)?;
        let mut n = self.clone();
        let mut moves = false;
        // Every S written on this line, and the S the beam would burn at, are both checked against the 100% value.
        // The S remembered from earlier lines is only checked when the beam is on, so M5 (laser off) is never
        // refused, even if the laser's 100% value was lowered since.
        let mut worst_s = 0.0f64;
        for &(l, v) in &w {
            match l {
                'S' => { if v < 0.0 { return Err(Refusal::NegativePower); } n.s = v; worst_s = worst_s.max(v); }
                'G' => match v {
                    v if v == 0.0 => n.motion = Motion::Rapid,
                    v if v == 1.0 || v == 2.0 || v == 3.0 => n.motion = Motion::Feed,
                    v if [4.0, 10.0, 17.0, 20.0, 21.0, 28.0, 30.0, 40.0, 49.0, 53.0, 54.0, 55.0, 56.0, 57.0, 58.0, 59.0, 80.0, 90.0, 91.0, 91.1, 92.0, 92.1, 93.0, 94.0].contains(&v) => {
                        if v == 28.0 || v == 30.0 { n.motion = Motion::Rapid; moves = true; }
                    }
                    _ => return Err(Refusal::Unsupported(format!("G{v}"))),
                },
                'M' => match v {
                    v if v == 3.0 => n.beam = Beam::Constant,
                    v if v == 4.0 => n.beam = Beam::Dynamic,
                    v if v == 5.0 => n.beam = Beam::Off,
                    v if [0.0, 2.0, 7.0, 8.0, 9.0, 30.0].contains(&v) => { if v == 2.0 || v == 30.0 { n.beam = Beam::Off; } }
                    _ => return Err(Refusal::Unsupported(format!("M{v}"))),
                },
                'X' | 'Y' | 'Z' | 'A' => moves = true,
                'F' | 'P' | 'I' | 'J' | 'K' | 'R' | 'N' | 'L' => {}
                _ => return Err(Refusal::Unsupported(l.to_string())),
            }
        }
        // S is checked even while the beam is off, so a high value can never lie in wait.
        if n.beam != Beam::Off { worst_s = worst_s.max(n.s); }
        if worst_s > 0.0 {
            let max = n.max_s.ok_or(Refusal::MaxPowerUnknown)?.get();
            if worst_s > max { return Err(Refusal::OverPower { s: worst_s, max }); }
        }
        if n.beam != Beam::Off && n.s > 0.0 && n.laser_mode != Some(true) { return Err(Refusal::LaserModeOff); }
        if moves && n.motion == Motion::Rapid && n.beam == Beam::Constant && n.s > 0.0 { return Err(Refusal::LaserOnRapid); }
        *self = n;
        Ok(t.to_string())
    }

    fn check_dollar(&mut self, full: &str, rest: &str) -> Result<String, Refusal> {
        let up = rest.to_ascii_uppercase();
        if let Some(j) = up.strip_prefix("J=") {
            // Jogging moves only: no power, no modes other than units and distance.
            for (l, v) in words(j)? {
                let ok = match l { 'X' | 'Y' | 'Z' | 'A' | 'F' => true, 'G' => [20.0, 21.0, 90.0, 91.0, 53.0].contains(&v), _ => false };
                if !ok { return Err(Refusal::Unsupported(format!("jog {l}{v}"))); }
            }
            return Ok(full.to_string());
        }
        if let Some((k, v)) = up.split_once('=') {
            let key = k.trim();
            // Turning laser mode ON ($32=1) is the safe direction and is allowed; everything else that the power limit
            // depends on stays protected.
            let laser_mode_on = key == "32" && v.trim().parse::<f64>() == Ok(1.0);
            if (["30", "31", "32"].contains(&key) && !laser_mode_on) || key.starts_with('N') { return Err(Refusal::ProtectedSetting(format!("${key}"))); }
            let Ok(num) = key.parse::<u32>() else { return Err(Refusal::Unsupported(full.into())) };
            let val: f64 = v.trim().parse().map_err(|_| Refusal::BadNumber(full.into()))?;
            if num > 400 || !val.is_finite() { return Err(Refusal::Unsupported(full.into())); }
            return Ok(full.to_string());
        }
        match up.as_str() { "" | "$" | "#" | "I" | "G" | "H" | "X" | "C" => Ok(full.to_string()), _ => Err(Refusal::Unsupported(full.into())) }
    }
}
