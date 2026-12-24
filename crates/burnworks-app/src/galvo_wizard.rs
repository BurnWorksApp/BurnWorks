//! Galvo lens set-up wizard: a few steps from a new galvo laser to a lens that marks the right size, the right way
//! round. A galvo board does not report its lens, so everything comes from one test square marked on scrap:
//! 1. Lens: the field size (from the lens label, or a typical size for its focal length) and the source.
//! 2. Test square: added to the design in the middle of the field. One tick marks its top edge and two ticks its
//!    right edge (as on screen), so it can be told apart however the lens turns or mirrors it. A person marks it
//!    (the normal Start window).
//! 3. Which way round: where the ticks came out. Mirror and Swap X/Y are worked out from that.
//! 4. Measure: the four edges (and, if wanted, how far it is turned and how far its middle is off). Scale, keystone,
//!    rotation and offset are worked out from them. Mark again to check; each round refines the last.

use super::*;
use burnworks_core::galvo;

/// Typical lens fields for common f-theta focal lengths (1064 nm fiber lenses; the lens's own label wins).
pub const LENSES: [(&str, f64); 7] = [("F100", 70.0), ("F160", 110.0), ("F210", 150.0), ("F254", 175.0), ("F290", 200.0), ("F330", 220.0), ("F420", 300.0)];

/// Directions as seen from the front of the laser: 0 top (away from you), 1 right, 2 bottom, 3 left.
pub const SIDES: [&str; 4] = ["Top (far side)", "Right", "Bottom (near side)", "Left"];
fn side_vec(s: usize) -> [i32; 2] { [[0, 1], [1, 0], [0, -1], [-1, 0]][s % 4] }

/// The test square's side for a field: about 80% of it, in whole 5 mm.
pub fn test_side(field: f64) -> f64 { ((field * 0.8 / 5.0).floor() * 5.0).max(5.0) }

/// The test square in the middle of the field: the square, a cross in the middle, one tick inside the top edge and
/// two inside the right edge.
pub fn test_paths(field: f64) -> Vec<(Vec<Pt>, bool)> {
    let (h, a) = (field / 2.0, test_side(field) / 2.0);
    let t = (a * 0.12).clamp(1.0, 6.0);
    vec![
        (vec![(h - a, h - a), (h + a, h - a), (h + a, h + a), (h - a, h + a)], true),
        (vec![(h - t, h), (h + t, h)], false),
        (vec![(h, h - t), (h, h + t)], false),
        (vec![(h, h + a), (h, h + a - t)], false),
        (vec![(h + a, h - t), (h + a - t, h - t)], false),
        (vec![(h + a, h + t), (h + a - t, h + t)], false),
    ]
}

/// The test square as one unbroken path for the red aiming light (it traces laser-off moves as one line): round the
/// square from the middle of the top edge, the ticks as short spurs in and out, and in to the middle and back.
pub fn trace_path(field: f64) -> Vec<Pt> {
    let (h, a) = (field / 2.0, test_side(field) / 2.0);
    let t = (a * 0.12).clamp(1.0, 6.0);
    vec![(h, h + a), (h, h + a - t), (h, h + a), (h + a, h + a), (h + a, h + t), (h + a - t, h + t), (h + a, h + t), (h + a, h - t), (h + a - t, h - t), (h + a, h - t),
        (h + a, h - a), (h - a, h - a), (h - a, h + a), (h, h + a)]
}

/// How many times the red light goes round the test square (it is only a moving dot: going round shows the shape).
pub const TRACE_ROUNDS: usize = 12;

/// The mirror and swap that put the design the right way round, from where the ticks came out (`one`: the edge
/// with one tick, `two`: the edge with two). None: the two answers cannot both be right (they must be at right angles).
pub fn orientation(c: &galvo::Correction, one: usize, two: usize) -> Option<([bool; 2], bool)> {
    let (oy, ox) = (side_vec(one), side_vec(two));
    if ox[0] * oy[0] + ox[1] * oy[1] != 0 { return None; }
    // O: design direction to where it came out (columns: design x, design y). C: the correction's mirror, then swap.
    let o = [[ox[0], oy[0]], [ox[1], oy[1]]];
    let (mx, my) = (if c.mirror[0] { -1 } else { 1 }, if c.mirror[1] { -1 } else { 1 });
    let cm = if c.swap_xy { [[0, my], [mx, 0]] } else { [[mx, 0], [0, my]] };
    // The new correction undoes the lens: C_new = C * O^-1, and O^-1 is O turned over (it only turns and mirrors).
    let ot = [[o[0][0], o[1][0]], [o[0][1], o[1][1]]];
    let m = |r: usize, k: usize| cm[r][0] * ot[0][k] + cm[r][1] * ot[1][k];
    Some(if m(0, 0) != 0 { ([m(0, 0) < 0, m(1, 1) < 0], false) } else { ([m(1, 0) < 0, m(0, 1) < 0], true) })
}

/// What was measured on the marked test square (mm; 0: not measured).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Measured {
    /// The edge with one tick, the edge opposite it, the edge with two ticks, the edge opposite that.
    pub one: f64, pub one_opp: f64, pub two: f64, pub two_opp: f64,
    /// How much higher (towards the far side) the right end of the one-tick edge is than its left end.
    pub tilt_mm: f64,
    /// How far the middle cross is from where it should be: to the right, and towards the far side.
    pub off: [f64; 2],
}

/// The new scale, keystone, rotation and offset from a test square of side `side` marked with correction `c` (the
/// right way round). Err: a measurement that cannot be right, saying which.
pub fn correct(c: &galvo::Correction, field: f64, side: f64, m: &Measured) -> Result<galvo::Correction, String> {
    let ok = |v: f64| v.is_finite() && v > side * 0.5 && v < side * 1.5;
    if ![m.one, m.one_opp, m.two, m.two_opp].iter().all(|&v| ok(v)) {
        return Err(format!("each edge should measure near {side:.0} mm. How to fix it: measure all four edges of the marked square, in mm"));
    }
    let (h, a) = (field / 2.0, side / 2.0);
    let (w, t) = ((m.one + m.one_opp) / 2.0, (m.two + m.two_opp) / 2.0);
    let mut n = c.clone();
    n.scale = [c.scale[0] * side / w, c.scale[1] * side / t];
    // Keystone: the top and bottom edges differ by 2 k a / h of their average (and likewise right and left).
    n.keystone = [c.keystone[0] - (m.one - m.one_opp) / (m.one + m.one_opp) * h / a, c.keystone[1] - (m.two - m.two_opp) / (m.two + m.two_opp) * h / a];
    // A turn lifts the right end of the top edge; so does a right edge taller than the left (half the difference).
    n.rotate_deg = c.rotate_deg - ((m.tilt_mm - (m.two - m.two_opp) / 2.0) / w).atan().to_degrees();
    n.offset_mm = [c.offset_mm[0] - m.off[0], c.offset_mm[1] - m.off[1]];
    let fits = |v: f64, lo: f64, hi: f64| (lo..=hi).contains(&v);
    if !(fits(n.scale[0], 0.8, 1.25) && fits(n.scale[1], 0.8, 1.25)) { return Err("the sizes differ from the test square by more than 20%. How to fix it: check the lens field size in step 1 first".into()); }
    if !(fits(n.keystone[0], -0.2, 0.2) && fits(n.keystone[1], -0.2, 0.2)) { return Err("the opposite edges differ too much to correct. How to fix it: measure again, along the lines' middles".into()); }
    if !fits(n.rotate_deg, -45.0, 45.0) { return Err("the square is turned too far. How to fix it: check the answers in step 3".into()); }
    if !(fits(n.offset_mm[0].abs(), 0.0, 150.0) && fits(n.offset_mm[1].abs(), 0.0, 150.0)) { return Err("the middle is off by too much. How to fix it: measure from where the middle should be, in mm".into()); }
    Ok(n)
}

/// The wizard window's state.
#[derive(Default)]
pub struct Wizard { pub step: usize, pub one: usize, pub two: usize, pub m: Measured, pub done: Option<String> }

impl App {
    /// Puts the test square in the middle of the field, on the current layer, selected.
    pub(super) fn galvo_test_square(&mut self) {
        let f = self.prefs.galvo.field_mm;
        if f <= 0.0 { return; }
        self.ed.add(Obj { kind: Kind::Multi { paths: test_paths(f) }, at: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], layer: self.layer, group: None, locked: false, opts: Default::default() });
        self.ed.changed = true;
    }

    /// The wizard window (Laser panel > Galvo laser > Lens set-up wizard).
    pub(super) fn galvo_wizard_window(&mut self, ctx: &egui::Context) {
        let Some(mut wz) = self.galvo_wizard.take() else { return };
        let mut open = true;
        let id = egui::Id::unique("galvo-wizard");
        egui::Window::new("Galvo lens set-up").id(id).open(&mut open).collapsible(false).resizable(true).default_width(460.0).fits(ctx, id).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.galvo_wizard_ui(ui, &mut wz));
        });
        if open { self.galvo_wizard = Some(wz); }
    }

    fn galvo_wizard_ui(&mut self, ui: &mut egui::Ui, wz: &mut Wizard) {
        let names = ["1. Lens", "2. Test square", "3. Which way round", "4. Measure"];
        ui.horizontal_wrapped(|ui| for (i, n) in names.iter().enumerate() { if ui.selectable_label(wz.step == i, *n).clicked() { wz.step = i; wz.done = None; } });
        ui.separator();
        let field = self.prefs.galvo.field_mm;
        let side = test_side(field);
        match wz.step {
            0 => {
                ui.label("The square your lens covers is printed on it or given by the seller (for example 110 x 110 mm). If you only know the focal length, start from a typical size: step 4 corrects small differences.");
                let mut g = self.prefs.galvo.clone();
                ui.horizontal(|ui| { ui.label("Lens field"); crate::ui::feel::num(ui, egui::DragValue::new(&mut g.field_mm).range(0.0..=600.0).speed(1.0).suffix(" mm")); });
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Typical:");
                    for (n, f) in LENSES { if ui.small_button(format!("{n}: {f:.0} mm")).clicked() { g.field_mm = f; } }
                });
                ui.horizontal(|ui| { ui.label("Source"); egui::ComboBox::from_id_salt("gw-src").selected_text(SOURCES[g.source.min(3) as usize]).show_ui(ui, |ui| for (i, n) in SOURCES.iter().enumerate() { ui.selectable_value(&mut g.source, i as u8, *n); }); });
                if g != self.prefs.galvo { self.prefs.galvo = g; panels::save_json("settings.json", &self.prefs); }
                if ui.add_enabled(field > 0.0, egui::Button::new("Next")).clicked() { wz.step = 1; }
            }
            1 => {
                ui.label(format!("Mark a {side:.0} mm test square on scrap material, in the middle of the field. One tick marks its top edge and two ticks its right edge, so the next steps can tell which way round it came out."));
                ui.weak("Use a low power that leaves a thin, clear line. You start it yourself, as with any job (the laser never starts on its own).");
                if self.snap().firmware.starts_with("Galvo ") {
                    ui.label("Or, without burning: trace it with the red aiming light and watch where the ticks are (and, roughly, its size).");
                    if ui.button("Trace it with the red light").on_hover_text("The red light goes round the test square a few times; the laser stays off").clicked() {
                        if let Some(l) = &self.laser { for _ in 0..TRACE_ROUNDS { for p in trace_path(field) { l.send(&format!("G0 X{:.3} Y{:.3}", p.0, p.1)); } } }
                        wz.done = Some("Tracing with the red light. Note where the one tick and the two ticks are, then go to step 3.".into());
                    }
                }
                if ui.add_enabled(field > 0.0, egui::Button::new("Add the test square to the design")).on_hover_text("Adds it on the current layer, in the middle of the lens field").clicked() { self.galvo_test_square(); wz.done = Some("The test square is in the design. Mark it, then go to step 3.".into()); }
                if ui.button("Next").clicked() { wz.step = 2; wz.done = None; }
            }
            2 => {
                ui.label("Look at the marked square from the front of the laser. Where did the ticks come out?");
                egui::Grid::new("gw-dir").num_columns(2).show(ui, |ui| {
                    ui.label("The edge with ONE tick"); egui::ComboBox::from_id_salt("gw-one").selected_text(SIDES[wz.one]).show_ui(ui, |ui| for (i, s) in SIDES.iter().enumerate() { ui.selectable_value(&mut wz.one, i, *s); }); ui.end_row();
                    ui.label("The edge with TWO ticks"); egui::ComboBox::from_id_salt("gw-two").selected_text(SIDES[wz.two]).show_ui(ui, |ui| for (i, s) in SIDES.iter().enumerate() { ui.selectable_value(&mut wz.two, i, *s); }); ui.end_row();
                });
                let c = self.prefs.galvo.setup().correction;
                match orientation(&c, wz.one, wz.two) {
                    None => { ui.colored_label(Color32::from_rgb(230, 170, 60), "These two edges are opposite each other: one of the answers is wrong. On screen the one-tick edge is the top and the two-tick edge is the right."); }
                    Some((mirror, swap)) if mirror == c.mirror && swap == c.swap_xy => {
                        ui.colored_label(icons::ACCENT, "It came out the right way round.");
                        if ui.button("Next: measure").clicked() { wz.step = 3; wz.done = None; }
                    }
                    Some((mirror, swap)) => {
                        ui.label(format!("To put it right: Mirror X {}, Mirror Y {}, Swap X/Y {}.", on_off(mirror[0]), on_off(mirror[1]), on_off(swap)));
                        if ui.button("Apply").on_hover_text("Changes Mirror and Swap X/Y. The other lens corrections go back to none: measure again after marking the square again.").clicked() {
                            let g = &mut self.prefs.galvo;
                            g.mirror = mirror; g.swap_xy = swap; g.scale = [1.0, 1.0]; g.keystone = [0.0, 0.0]; g.rotate_deg = 0.0; g.offset_mm = [0.0, 0.0];
                            panels::save_json("settings.json", &self.prefs);
                            wz.one = 0; wz.two = 1;
                            wz.done = Some("Applied. Mark the test square again (step 2) and check it comes out as on screen.".into());
                        }
                    }
                }
            }
            _ => {
                ui.label(format!("Measure the marked square (it should be {side:.0} mm), along the middle of each line:"));
                let num = |ui: &mut egui::Ui, v: &mut f64, tip: &str| { crate::ui::feel::num(ui, egui::DragValue::new(v).range(-200.0..=600.0).speed(0.05).suffix(" mm")).on_hover_text(tip); };
                egui::Grid::new("gw-m").num_columns(2).show(ui, |ui| {
                    ui.label("Edge with one tick"); num(ui, &mut wz.m.one, "Its length, corner to corner"); ui.end_row();
                    ui.label("Edge opposite it"); num(ui, &mut wz.m.one_opp, ""); ui.end_row();
                    ui.label("Edge with two ticks"); num(ui, &mut wz.m.two, ""); ui.end_row();
                    ui.label("Edge opposite it"); num(ui, &mut wz.m.two_opp, ""); ui.end_row();
                    ui.label("Turned (optional)"); num(ui, &mut wz.m.tilt_mm, "How much further from you the right end of the one-tick edge is than its left end, measured from a line square to the laser. Negative: nearer."); ui.end_row();
                    ui.label("Middle off (optional)"); ui.horizontal(|ui| { num(ui, &mut wz.m.off[0], "How far right of where you want it the middle cross is (negative: left)"); num(ui, &mut wz.m.off[1], "How far towards the far side of where you want it (negative: nearer)"); }); ui.end_row();
                });
                let c = self.prefs.galvo.setup().correction;
                match correct(&c, field, side, &wz.m) {
                    Err(e) => { ui.weak(format!("Waiting for the measurements: {e}.")); }
                    Ok(n) => {
                        ui.label(format!("New corrections: scale {:.4} x {:.4}, keystone {:.4} / {:.4}, turned {:.2} degrees, offset {:.2} / {:.2} mm.", n.scale[0], n.scale[1], n.keystone[0], n.keystone[1], n.rotate_deg, n.offset_mm[0], n.offset_mm[1]));
                        if ui.button("Apply").clicked() {
                            let g = &mut self.prefs.galvo;
                            g.scale = n.scale; g.keystone = n.keystone; g.rotate_deg = n.rotate_deg; g.offset_mm = n.offset_mm;
                            panels::save_json("settings.json", &self.prefs);
                            wz.m = Measured::default();
                            wz.done = Some("Applied. Mark the test square again to check: each round makes it closer. Reconnect the galvo for the new settings to be used.".into());
                        }
                    }
                }
            }
        }
        if let Some(d) = &wz.done { ui.separator(); ui.colored_label(icons::ACCENT, d.as_str()); }
    }
}

fn on_off(b: bool) -> &'static str { if b { "on" } else { "off" } }
use super::galvo_ui::SOURCES;
