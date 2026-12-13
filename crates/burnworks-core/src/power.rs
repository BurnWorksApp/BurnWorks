//! Power limit, place 1 of 3: a power value above 100% cannot exist.

/// Laser power from 0 to 100 percent. The inner value is private, so the only
/// way to make one is through `new` or `saturating`, which both enforce the range.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Power(f64);

impl Power {
    pub const OFF: Power = Power(0.0);
    pub const MAX: Power = Power(100.0);

    /// Returns None for anything outside 0..=100, including NaN and infinity.
    pub fn new(percent: f64) -> Option<Power> {
        (percent.is_finite() && (0.0..=100.0).contains(&percent)).then_some(Power(percent))
    }

    /// For sliders: clamps into range. Anything that is not a real number becomes 0.
    pub fn saturating(percent: f64) -> Power {
        if percent.is_finite() { Power(percent.clamp(0.0, 100.0)) } else { Power::OFF }
    }

    pub fn percent(self) -> f64 { self.0 }
}

/// The controller's `$30` value: the S number that means 100%.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaxS(f64);

impl MaxS {
    pub fn new(v: f64) -> Option<MaxS> {
        (v.is_finite() && v > 0.0 && v <= 1_000_000.0).then_some(MaxS(v))
    }
    pub fn get(self) -> f64 { self.0 }

    /// S number for a power. Rounded DOWN so rounding can never exceed the limit.
    pub fn s_for(self, p: Power) -> f64 {
        ((self.0 * p.percent() / 100.0 * 1000.0).floor() / 1000.0).clamp(0.0, self.0)
    }
}
