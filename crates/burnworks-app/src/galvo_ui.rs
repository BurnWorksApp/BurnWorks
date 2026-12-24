//! Galvo lasers (fiber, UV and CO2 galvo heads on LMC "EZCAD" boards, EXPERIMENTAL) in the Laser panel: the lens and
//! source settings, the practice galvo, and a real board over USB through Windows' WinUSB driver
//! (burnworks_stop::usb). The board's language and every check are in burnworks_core::galvo. On a real board the
//! laser stays OFF until its commands are checked on real hardware (`galvo::FIRING_CONFIRMED_ON_HARDWARE`): Frame
//! traces with the red aiming light only, and jobs that would fire are refused.

use super::*;
use burnworks_core::galvo;
use serde::{Deserialize, Serialize};

/// The galvo set-up kept in Settings (a galvo board does not report its lens or source).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct GalvoPrefs {
    /// Lens field size in mm (square); 0: not set yet.
    pub field_mm: f64,
    /// 0 fiber, 1 fiber MOPA, 2 UV, 3 CO2.
    pub source: u8,
    pub frequency_khz: f64, pub pulse_ns: f64,
    pub travel_mm_s: f64, pub max_mark_mm_s: f64,
    pub on_delay_us: f64, pub off_delay_us: f64, pub jump_delay_us: f64, pub polygon_delay_us: f64,
    pub scale: [f64; 2], pub offset_mm: [f64; 2], pub rotate_deg: f64, pub keystone: [f64; 2], pub mirror: [bool; 2], pub swap_xy: bool,
    /// Repeat marking: how many times each job is marked (1: once).
    pub repeat: u32,
    /// Cylinder correction (marking round objects without a rotary): on, diameter, lying along Y (else X), and its
    /// top line across the field in mm (0: the middle).
    pub cyl_on: bool, pub cyl_diameter_mm: f64, pub cyl_along_y: bool, pub cyl_top_mm: f64,
}
impl Default for GalvoPrefs {
    fn default() -> Self {
        let s = galvo::Setup::default();
        GalvoPrefs { field_mm: 0.0, source: 0, frequency_khz: s.frequency_khz, pulse_ns: s.pulse_ns, travel_mm_s: s.travel_mm_s, max_mark_mm_s: s.max_mark_mm_s,
            on_delay_us: s.laser_on_delay_us, off_delay_us: s.laser_off_delay_us, jump_delay_us: s.jump_delay_us, polygon_delay_us: s.polygon_delay_us,
            scale: [1.0, 1.0], offset_mm: [0.0, 0.0], rotate_deg: 0.0, keystone: [0.0, 0.0], mirror: [false, false], swap_xy: false, repeat: 1,
            cyl_on: false, cyl_diameter_mm: 80.0, cyl_along_y: true, cyl_top_mm: 0.0 }
    }
}
impl GalvoPrefs {
    /// Every number is a real number (the ranges are checked by `galvo::Setup::check` when connecting).
    pub fn finite(&self) -> bool {
        [self.field_mm, self.frequency_khz, self.pulse_ns, self.travel_mm_s, self.max_mark_mm_s, self.on_delay_us, self.off_delay_us, self.jump_delay_us, self.polygon_delay_us,
            self.scale[0], self.scale[1], self.offset_mm[0], self.offset_mm[1], self.rotate_deg, self.keystone[0], self.keystone[1], self.cyl_diameter_mm, self.cyl_top_mm].iter().all(|v| v.is_finite()) && self.source <= 3 && (1..=galvo::MAX_REPEAT).contains(&self.repeat)
    }
    pub fn setup(&self) -> galvo::Setup {
        galvo::Setup {
            field_mm: (self.field_mm > 0.0).then_some(self.field_mm),
            correction: galvo::Correction { scale: self.scale, offset_mm: self.offset_mm, rotate_deg: self.rotate_deg, keystone: self.keystone, mirror: self.mirror, swap_xy: self.swap_xy, cylinder: self.cylinder() },
            source: [galvo::Source::Fiber, galvo::Source::FiberMopa, galvo::Source::Uv, galvo::Source::Co2][self.source.min(3) as usize],
            frequency_khz: self.frequency_khz, pulse_ns: self.pulse_ns, travel_mm_s: self.travel_mm_s, max_mark_mm_s: self.max_mark_mm_s,
            laser_on_delay_us: self.on_delay_us, laser_off_delay_us: self.off_delay_us, jump_delay_us: self.jump_delay_us, polygon_delay_us: self.polygon_delay_us,
            repeat: self.repeat,
        }
    }
    /// The cylinder correction when it is on (top line 0: the middle of the field).
    pub fn cylinder(&self) -> Option<galvo::Cylinder> {
        self.cyl_on.then(|| galvo::Cylinder { diameter_mm: self.cyl_diameter_mm, along_y: self.cyl_along_y, top_mm: if self.cyl_top_mm > 0.0 { self.cyl_top_mm } else { self.field_mm / 2.0 } })
    }
}

pub(super) const SOURCES: [&str; 4] = ["Fiber", "Fiber MOPA", "UV", "CO2 galvo"];

impl App {
    /// The galvo part of the connection block (only while nothing is connected).
    pub(super) fn galvo_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("Galvo laser: fiber, UV, CO2 galvo (experimental)").id_salt("galvo").show(ui, |ui| {
            let g = &mut self.prefs.galvo;
            let num = |ui: &mut egui::Ui, v: &mut f64, r: std::ops::RangeInclusive<f64>, sp: f64, suf: &str, tip: &str| { crate::ui::feel::num(ui, egui::DragValue::new(v).range(r).speed(sp).suffix(suf)).on_hover_text(tip); };
            egui::Grid::new("galvo-basic").num_columns(2).show(ui, |ui| {
                ui.label("Lens field");
                num(ui, &mut g.field_mm, 0.0..=600.0, 1.0, " mm", "The square your lens covers, from its label or the seller (for example 110 for a 110 x 110 mm lens). 0: not set; nothing can run until it is.");
                ui.end_row();
                ui.label("Source");
                egui::ComboBox::from_id_salt("galvo-src").selected_text(SOURCES[g.source.min(3) as usize]).show_ui(ui, |ui| for (i, n) in SOURCES.iter().enumerate() { ui.selectable_value(&mut g.source, i as u8, *n); });
                ui.end_row();
                ui.label("Frequency");
                num(ui, &mut g.frequency_khz, 1.0..=4000.0, 0.5, " kHz", "The pulse frequency for marking (fiber lasers are often 20 to 60 kHz).");
                ui.end_row();
                if g.source == 1 { ui.label("Pulse width"); num(ui, &mut g.pulse_ns, 1.0..=2000.0, 1.0, " ns", "MOPA sources only."); ui.end_row(); }
                ui.label("Repeat marking");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut g.repeat).range(1..=galvo::MAX_REPEAT).speed(0.2).suffix(" times")).on_hover_text("Marks the whole job this many times in one go, for deeper marks (engraving metal, for example) without making the job again. Each round takes as long as the first. 1: once.");
                ui.end_row();
            });
            if ui.button("Lens set-up wizard...").on_hover_text("Step by step: the lens size, a test square marked on scrap, then the mirror, swap, scale, keystone, turn and offset worked out from where the ticks came out and what you measure.").clicked() { self.galvo_wizard = Some(Default::default()); }
            let g = &mut self.prefs.galvo;
            egui::CollapsingHeader::new("Lens correction").id_salt("galvo-corr").show(ui, |ui| {
                ui.weak("Mark (or trace with the red light) a square of known size, measure it, and correct here.");
                egui::Grid::new("galvo-corr-g").num_columns(3).show(ui, |ui| {
                    ui.label("Scale"); num(ui, &mut g.scale[0], 0.8..=1.25, 0.001, " X", "Wanted size / measured size, across."); num(ui, &mut g.scale[1], 0.8..=1.25, 0.001, " Y", "Wanted size / measured size, up and down."); ui.end_row();
                    ui.label("Offset"); num(ui, &mut g.offset_mm[0], -150.0..=150.0, 0.05, " mm X", "Moves everything across."); num(ui, &mut g.offset_mm[1], -150.0..=150.0, 0.05, " mm Y", "Moves everything up or down."); ui.end_row();
                    ui.label("Rotate"); num(ui, &mut g.rotate_deg, -45.0..=45.0, 0.05, " deg", "Turns the field. For quarter turns use Swap X/Y and Mirror."); ui.end_row();
                    ui.label("Keystone"); num(ui, &mut g.keystone[0], -0.2..=0.2, 0.001, " X", "How much wider the top is than the bottom."); num(ui, &mut g.keystone[1], -0.2..=0.2, 0.001, " Y", "How much taller the right is than the left."); ui.end_row();
                });
                ui.horizontal(|ui| { ui.checkbox(&mut g.mirror[0], "Mirror X"); ui.checkbox(&mut g.mirror[1], "Mirror Y"); ui.checkbox(&mut g.swap_xy, "Swap X/Y"); });
            });
            egui::CollapsingHeader::new("Cylinder (round objects, no rotary)").id_salt("galvo-cyl").show(ui, |ui| {
                ui.checkbox(&mut g.cyl_on, "Mark on a cylinder").on_hover_text("For a tumbler, pen or bottle lying in the field. The design is wrapped round it, so text keeps its size instead of being squeezed towards the sides. Distances across the cylinder are measured along its surface.");
                ui.add_enabled_ui(g.cyl_on, |ui| {
                    egui::Grid::new("galvo-cyl-g").num_columns(2).show(ui, |ui| {
                        ui.label("Diameter"); num(ui, &mut g.cyl_diameter_mm, 5.0..=1000.0, 0.5, " mm", "Measure the object where you will mark it."); ui.end_row();
                        ui.label("Lies along");
                        ui.horizontal(|ui| { ui.radio_value(&mut g.cyl_along_y, true, "Y (up and down)"); ui.radio_value(&mut g.cyl_along_y, false, "X (across)"); });
                        ui.end_row();
                        ui.label("Top line at"); num(ui, &mut g.cyl_top_mm, 0.0..=600.0, 0.5, " mm", "Where the highest line of the object is, across the field, in mm from the field's edge. 0: the middle of the field (centre the object under the lens)."); ui.end_row();
                    });
                    if let Some(cy) = g.cylinder() {
                        let r = cy.reach_mm();
                        let at = |d: f64| if d <= r { format!("{:.2} mm", cy.drop_mm(d)) } else { "out of reach".into() };
                        ui.weak(format!("Marks may reach {r:.1} mm round the surface each side of the top line ({:.0} degrees). The surface drops below the top line: {} at 10 mm from it, {} at 20 mm. Focus on the top line and keep the design within your lens's depth of focus (often 1 to 3 mm).", galvo::CYLINDER_MAX_DEG, at(10.0), at(20.0)));
                    }
                });
            });
            egui::CollapsingHeader::new("Speeds and delays").id_salt("galvo-time").show(ui, |ui| {
                egui::Grid::new("galvo-time-g").num_columns(2).show(ui, |ui| {
                    ui.label("Travel speed"); num(ui, &mut g.travel_mm_s, 10.0..=20000.0, 10.0, " mm/s", "How fast the mirrors move between marks."); ui.end_row();
                    ui.label("Fastest marking"); num(ui, &mut g.max_mark_mm_s, 10.0..=20000.0, 10.0, " mm/s", "Layer speeds above this are refused."); ui.end_row();
                    ui.label("Laser on delay"); num(ui, &mut g.on_delay_us, 0.0..=10000.0, 1.0, " us", ""); ui.end_row();
                    ui.label("Laser off delay"); num(ui, &mut g.off_delay_us, 0.0..=10000.0, 1.0, " us", ""); ui.end_row();
                    ui.label("Jump delay"); num(ui, &mut g.jump_delay_us, 0.0..=10000.0, 1.0, " us", "Waits after each travel move for the mirrors to settle."); ui.end_row();
                    ui.label("Corner delay"); num(ui, &mut g.polygon_delay_us, 0.0..=10000.0, 1.0, " us", "Waits at each corner of a mark."); ui.end_row();
                });
            });
            let problem = self.prefs.galvo.setup().check().err();
            if let Some(p) = &problem { ui.colored_label(Color32::from_rgb(230, 170, 60), format!("Not ready: {p}.")); }
            ui.add_enabled_ui(problem.is_none(), |ui| {
                if ui.button("Practice galvo").on_hover_text("A pretend galvo laser inside BurnWorks with this lens, at real speed. Nothing is sent to any hardware.").clicked() { self.connect_galvo_practice(); }
                if REAL_LASER_UNLOCKED && ui.button("Connect galvo (USB)").on_hover_text("Connect the galvo laser plugged in by USB (LMC board, the kind EZCAD uses). Needs the WinUSB driver for the board (install it with Zadig). Experimental: the laser stays OFF; Frame traces with the red aiming light only.").clicked() { self.connect_galvo_usb(); }
            });
            if REAL_LASER_UNLOCKED { ui.weak("Not yet tested on a real galvo: its laser stays OFF (red-light framing only)."); }
        });
    }

    pub(super) fn connect_galvo_practice(&mut self) {
        if self.laser.is_some() { return; }
        let setup = self.prefs.galvo.setup();
        match setup.check() {
            Ok(()) => { self.laser = Some(Laser::pretend_galvo(setup)); self.message = Some(GALVO_PRACTICE.into()); }
            Err(e) => self.message = Some(format!("The galvo is not set up: {e}.")),
        }
    }

    /// Connects the real galvo board on USB (the first LMC board). Every failure says how to fix it.
    pub(super) fn connect_galvo_usb(&mut self) {
        if self.laser.is_some() { return; }
        if !REAL_LASER_UNLOCKED { self.message = Some("Connecting to a real laser is locked in this build.".into()); return; }
        let setup = self.prefs.galvo.setup();
        if let Err(e) = setup.check() { self.message = Some(format!("The galvo is not set up: {e}.")); return; }
        #[cfg(not(test))]
        match burnworks_stop::usb::UsbDevice::open(galvo::VENDOR_ID, galvo::PRODUCT_ID, 2000) {
            Ok(d) => { self.laser = Some(Laser::start_with(Box::new(galvo::GalvoLink::new(UsbPort(d), setup)), false)); self.message = Some(GALVO_FIRST.into()); }
            Err(e) => self.message = Some(format!("The galvo laser could not be connected: {e}.")),
        }
        #[cfg(test)]
        let _ = setup;
    }

    /// Shown in the Laser panel while a galvo is connected.
    pub(super) fn galvo_connected(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(Color32::from_rgb(230, 170, 60), "Galvo: Frame traces the outline with the red aiming light. Pause is not available: STOP ends a job. The lens field is the bed.");
    }
}

/// The LMC board through WinUSB: single commands go to the OUT endpoint and are answered on the IN endpoint; list
/// packets go to the OUT endpoint.
#[cfg_attr(test, allow(dead_code))]
struct UsbPort(burnworks_stop::usb::UsbDevice);
impl galvo::Transport for UsbPort {
    fn command(&mut self, cmd: &[u8; galvo::COMMAND_BYTES]) -> Result<[u8; galvo::REPLY_BYTES], String> {
        self.0.write(galvo::EP_OUT, cmd)?;
        let mut r = [0u8; galvo::REPLY_BYTES];
        self.0.read(galvo::EP_IN, &mut r)?;
        Ok(r)
    }
    fn send_packet(&mut self, packet: &[u8]) -> Result<(), String> { self.0.write(galvo::EP_OUT, packet) }
}

#[cfg_attr(test, allow(dead_code))]
const GALVO_FIRST: &str = "EXPERIMENTAL: BurnWorks's galvo support has not been tested on a real galvo board yet, so BurnWorks keeps its laser OFF.\n\n• Frame traces the job's outline with the red aiming light: use it to check the lens size, corrections and which way X and Y run (Swap X/Y and Mirror are in the galvo settings).\n• Jobs that would fire the laser are refused.\n• Keep the laser's own emergency stop and key switch within reach: STOP in BurnWorks is a convenience, not the safety system.";
const GALVO_PRACTICE: &str = "Practice galvo: a pretend galvo laser with your lens, at real speed.\n\n• The lens field is the bed: designs must fit inside it.\n• Frame traces the outline (with the red aiming light on a real galvo).\n• Pause is not available on galvo lasers: STOP ends a job.\nNothing is sent to any hardware.";
