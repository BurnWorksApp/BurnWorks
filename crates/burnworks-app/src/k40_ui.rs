//! K40 CO2 lasers with the M2 Nano board (EXPERIMENTAL) in the Laser panel: the bed size, and the practice K40.
//! The board's language and every check are in burnworks_core::k40. A real K40 is not connected yet: BurnWorks
//! cannot reach its USB chip without a driver change, and burning on one stays locked until it is checked on a real
//! machine (`k40::FIRE_CONFIRMED`).

use super::*;
use burnworks_core::k40;

impl App {
    /// The K40 part of the connection block (only while nothing is connected).
    pub(super) fn k40_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("K40 with M2 Nano board (experimental)").id_salt("k40").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Bed");
                ui.add(egui::DragValue::new(&mut self.prefs.k40_bed[0]).range(10.0..=2000.0).speed(1.0).suffix(" mm")).on_hover_text("Width (left to right). A stock K40 is 300 mm.");
                ui.label("×");
                ui.add(egui::DragValue::new(&mut self.prefs.k40_bed[1]).range(10.0..=2000.0).speed(1.0).suffix(" mm")).on_hover_text("Depth (back to front). A stock K40 is 200 mm.");
            });
            ui.weak("A K40 does not report its bed size or where its head is: type the bed size here, and press Home after connecting.");
            ui.weak("Power is set with the knob or panel on the machine; BurnWorks only switches the beam on and off and sets the speed.");
            if ui.button("Practice K40").on_hover_text("A pretend K40 inside BurnWorks, with this bed size, at real speed. It follows the K40's rules (Home first, power on the machine). Nothing is sent to any hardware.").clicked() { self.connect_k40_practice(); }
            ui.weak("A real K40 over USB is not connected yet: its support has not been checked on a real machine.");
        });
    }

    pub(super) fn connect_k40_practice(&mut self) {
        if self.laser.is_some() { return; }
        match k40::valid_bed(self.prefs.k40_bed) {
            Some(b) => { self.laser = Some(Laser::pretend_k40(b)); self.message = Some(K40_PRACTICE.into()); }
            None => self.message = Some("That bed size is not believable.\n\nHow to fix it: type the K40's bed size (each side 10 to 2000 mm; a stock K40 is 300 × 200 mm).".into()),
        }
    }

    /// Shown in the Laser panel while a K40 is connected.
    pub(super) fn k40_connected(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(Color32::from_rgb(230, 170, 60), "K40: set the laser power with the machine's knob or panel. Here, any power above 0% means \"beam on\".").on_hover_text(k40::POWER_NOTE);
    }
}

const K40_PRACTICE: &str = "Practice K40: a pretend K40 with the M2 Nano board, at real speed.\n\n• Press Home first: a K40 does not report where its head is, so nothing moves before Home.\n• Power is set with the knob or panel on a real K40. BurnWorks only switches the beam on and off: any layer power above 0% burns at the machine's setting.\n• Speed is set by BurnWorks (at most 300 mm/s here).\n• Pictures need dithering, because the beam cannot be dimmed.\n\nNothing is sent to any hardware.";
