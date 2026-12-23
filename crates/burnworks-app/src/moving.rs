//! Moving shapes by dragging them with the Select tool, made steadier:
//!
//! - **Steady release**: a hand slips a pixel or two while letting go of the mouse button. If the pointer had stood
//!   still and only moved a few pixels in the last moment before the button came up, the shapes go back to where
//!   they were before that slip.
//! - **Shift** keeps the move straight: across, up and down, or at 45 degrees from where the drag began.
//! - **Ctrl+Shift** moves the shapes a tenth as far as the pointer, for fine placing.
//! - **Enter** locks the shapes where they are; the mouse can then be let go anywhere.
//! - **Esc** puts the shapes back where the drag began.
//!
//! Only the Move drag uses these. Drawing lines (Shift 5 degree steps), turning (Shift 15 degrees) and sizing keep
//! their own keys.

use super::Pt;

/// How long before the button comes up counts as "letting go" (seconds).
pub const SETTLE_SECS: f64 = 0.1;
/// The most the pointer may move in that time, in screen pixels, for it to count as a slip and be undone.
pub const SLIP_PX: f64 = 5.0;
/// Ctrl+Shift: the shapes move this part of the pointer's movement.
pub const FINE: f64 = 0.1;

/// One Move drag. `total` is how far the shapes have been moved so far (mm).
#[derive(Clone, Debug, Default)]
pub struct Move {
    /// Where the drag began (mm).
    pub start: Pt,
    pub total: Pt,
    /// Enter: the shapes stay where they are until the button comes up.
    pub locked: bool,
    /// Where the move is aimed is the pointer plus this (it changes when fine moving ends, so nothing jumps).
    off: Pt,
    /// While fine moving: the pointer and the aim when it began.
    fine: Option<(Pt, Pt)>,
    /// The last moments of the drag: time (seconds), pointer (mm) and `total` then.
    hist: Vec<(f64, Pt, Pt)>,
}

impl Move {
    pub fn new(start: Pt) -> Move { Move { start, ..Default::default() } }

    /// Where the move is aimed for the pointer at `m`: the pointer itself, or with `fine` a tenth of the way.
    /// Turning fine on or off never makes the shapes jump.
    pub fn aim(&mut self, m: Pt, fine: bool) -> Pt {
        match (fine, self.fine) {
            (true, None) => { let e = (m.0 + self.off.0, m.1 + self.off.1); self.fine = Some((m, e)); e }
            (true, Some((m0, e0))) => (e0.0 + (m.0 - m0.0) * FINE, e0.1 + (m.1 - m0.1) * FINE),
            (false, Some((m0, e0))) => {
                let e = (e0.0 + (m.0 - m0.0) * FINE, e0.1 + (m.1 - m0.1) * FINE);
                self.off = (e.0 - m.0, e.1 - m.1);
                self.fine = None;
                e
            }
            (false, None) => (m.0 + self.off.0, m.1 + self.off.1),
        }
    }

    /// How far the shapes should have moved in all for the aim `e`: with `straight` (Shift), along the nearest of
    /// across, up and down, or 45 degrees from where the drag began.
    pub fn want(&self, e: Pt, straight: bool) -> Pt {
        let d = (e.0 - self.start.0, e.1 - self.start.1);
        if straight { straighten(d) } else { d }
    }

    /// Notes the pointer at time `t` (seconds) after the shapes moved; keeps the last half second.
    pub fn note(&mut self, t: f64, m: Pt) {
        self.hist.push((t, m, self.total));
        let keep = t - 0.5;
        if self.hist.len() > 4 && self.hist[0].0 < keep { self.hist.retain(|h| h.0 >= keep); }
    }

    /// The button came up at time `t` with the pointer at `m`; `px_per_mm` is the zoom. When the pointer had
    /// moved only a slip in the last moment, the `total` to go back to.
    pub fn steady(&self, t: f64, m: Pt, px_per_mm: f64) -> Option<Pt> {
        if self.locked || self.fine.is_some() { return None; }
        // Where the pointer was just before letting go: the last note at least SETTLE_SECS old.
        let before = self.hist.iter().rev().find(|h| h.0 <= t - SETTLE_SECS)?;
        // Every point since then must be within a slip of it, and so must the pointer now.
        let near = |q: Pt| (q.0 - before.1 .0).hypot(q.1 - before.1 .1) * px_per_mm <= SLIP_PX;
        let since = self.hist.iter().filter(|h| h.0 > before.0);
        if !near(m) || !since.clone().all(|h| near(h.1)) { return None; }
        let back = before.2;
        if (back.0 - self.total.0).abs() < 1e-9 && (back.1 - self.total.1).abs() < 1e-9 { return None; }
        Some(back)
    }
}

/// `d` turned to the nearest of the eight directions (across, up and down, and the four 45 degree ones), keeping
/// only the part of the move along it.
pub fn straighten(d: Pt) -> Pt {
    let a = (d.1.atan2(d.0) / std::f64::consts::FRAC_PI_4).round() * std::f64::consts::FRAC_PI_4;
    let (c, s) = (a.cos(), a.sin());
    let along = d.0 * c + d.1 * s;
    let r = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
    (r(along * c), r(along * s))
}

/// The line shown along the bottom of the design while shapes are moved.
pub fn hint(m: &Move, fine: bool) -> &'static str {
    if m.locked { "Locked here: let go of the mouse.  ·  Esc: put back" }
    else if fine { "Fine: the shapes move a tenth as far as the mouse.  ·  Enter: lock here  ·  Esc: put back" }
    else { "Shift: straight  ·  Ctrl+Shift: fine  ·  Alt: no guidelines  ·  Enter: lock here  ·  Esc: put back" }
}
