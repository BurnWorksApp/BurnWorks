//! How speeds are shown: mm/min (what GRBL uses) or mm/s. Only the display changes; everything is stored and sent
//! in mm/min. Chosen in Edit > Settings.

use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};

static PER_SEC: AtomicBool = AtomicBool::new(false);

pub fn set_per_sec(on: bool) { PER_SEC.store(on, Ordering::Relaxed); }
pub fn per_sec() -> bool { PER_SEC.load(Ordering::Relaxed) }
pub fn unit() -> &'static str { if per_sec() { "mm/s" } else { "mm/min" } }
/// A speed (stored in mm/min) as text in the chosen unit, e.g. "100 mm/s" or "6000 mm/min".
pub fn speed_text(mm_min: f64) -> String { if per_sec() { format!("{} mm/s", trim(mm_min / 60.0)) } else { format!("{mm_min:.0} mm/min") } }
/// Just the number in the chosen unit.
pub fn speed_num(mm_min: f64) -> String { if per_sec() { trim(mm_min / 60.0) } else { format!("{mm_min:.0}") } }
fn trim(v: f64) -> String { let s = format!("{v:.1}"); s.strip_suffix(".0").map(str::to_string).unwrap_or(s) }

/// An editable speed field. `v` and the limits are in mm/min; the field shows the chosen unit.
pub fn speed_edit(ui: &mut egui::Ui, v: &mut f64, lo: f64, hi: f64) -> egui::Response {
    if per_sec() {
        let mut s = *v / 60.0;
        let r = crate::ui::feel::num(ui, egui::DragValue::new(&mut s).range(lo / 60.0..=hi / 60.0).speed(0.2).max_decimals(1).suffix(" mm/s"));
        if r.changed() { *v = (s * 60.0).clamp(lo, hi); }
        r
    } else {
        crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(10.0).max_decimals(0).suffix(" mm/min"))
    }
}

// Lengths: millimetres (stored and sent) or inches (shown). Per thread, so tests cannot disturb each other; the
// screen is drawn on one thread.
thread_local! { static INCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
pub fn set_inch(on: bool) { INCH.with(|c| c.set(on)); }
pub fn inch() -> bool { INCH.with(|c| c.get()) }
/// A length (mm) as text in the chosen unit, e.g. "25.4 mm" or "1.000 in".
pub fn len_text(mm: f64) -> String { if inch() { format!("{:.3} in", mm / 25.4) } else { format!("{mm:.2} mm") } }
/// Reads what was typed into a length field, in the chosen unit, back to mm.
pub fn parse_len(s: &str) -> Option<f64> {
    // A comma is taken as the decimal mark too (as many countries write it).
    let t = s.trim().to_ascii_lowercase().replace(',', ".");
    let (num, unit_in) = if let Some(n) = t.strip_suffix("mm") { (n, false) } else if let Some(n) = t.strip_suffix("in").or_else(|| t.strip_suffix('"')) { (n, true) } else { (t.as_str(), inch()) };
    let v: f64 = num.trim().parse().ok()?;
    v.is_finite().then_some(if unit_in { v * 25.4 } else { v })
}
/// Length fields: `.suffix(" mm")` that follows the chosen unit.
pub trait Len { fn len_unit(self) -> Self; }
impl Len for egui::DragValue<'_> {
    fn len_unit(self) -> Self {
        if inch() { self.custom_formatter(|v, _| format!("{:.4} in", v / 25.4)).custom_parser(parse_len) } else { self.suffix(" mm") }
    }
}
impl Len for egui::Slider<'_> {
    fn len_unit(self) -> Self {
        if inch() { self.custom_formatter(|v, _| format!("{:.3} in", v / 25.4)).custom_parser(parse_len) } else { self.suffix(" mm") }
    }
}
