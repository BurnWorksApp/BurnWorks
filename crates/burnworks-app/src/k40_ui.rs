//! K40 CO2 lasers with the M2 Nano board (EXPERIMENTAL) in the Laser panel: the bed size, the practice K40, and a real
//! K40 over USB through the CH341 chip maker's driver library (burnworks_stop::ch341). The board's language and every
//! check are in burnworks_core::k40. Burning on a real K40 stays locked until it is checked on a real machine
//! (`k40::FIRE_CONFIRMED`): until then a real K40 only homes, jogs and frames with the laser off.

use super::*;
use burnworks_core::k40;

impl App {
    /// The K40 part of the connection block (only while nothing is connected).
    pub(super) fn k40_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("K40 with M2 Nano board (experimental)").id_salt("k40").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Bed");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.prefs.k40_bed[0]).range(10.0..=2000.0).speed(1.0).suffix(" mm")).on_hover_text("Width (left to right). A stock K40 is 300 mm.");
                ui.label("×");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.prefs.k40_bed[1]).range(10.0..=2000.0).speed(1.0).suffix(" mm")).on_hover_text("Depth (back to front). A stock K40 is 200 mm.");
            });
            ui.weak("A K40 does not report its bed size or where its head is: type the bed size here, and press Home after connecting.");
            ui.weak("Power is set with the knob or panel on the machine; BurnWorks only switches the beam on and off and sets the speed.");
            if ui.button("Practice K40").on_hover_text("A pretend K40 inside BurnWorks, with this bed size, at real speed. It follows the K40's rules (Home first, power on the machine). Nothing is sent to any hardware.").clicked() { self.connect_k40_practice(); }
            if REAL_LASER_UNLOCKED {
                if ui.button("Connect K40 (USB)").on_hover_text("Connect the K40 plugged in by USB. Needs the CH341PAR driver from the chip maker, WCH (K40 lasers usually come with it). Experimental: the laser stays OFF; Home, jogging and framing only.").clicked() { self.connect_k40_usb(); }
                ui.weak("Not yet tested on a real K40: its laser stays OFF (Home, moving and framing only).");
            }
        });
    }

    pub(super) fn connect_k40_practice(&mut self) {
        if self.laser.is_some() { return; }
        match k40::valid_bed(self.prefs.k40_bed) {
            Some(b) => { self.laser = Some(Laser::pretend_k40(b)); self.message = Some(K40_PRACTICE.into()); }
            None => self.message = Some("That bed size is not believable.\n\nHow to fix it: type the K40's bed size (each side 10 to 2000 mm; a stock K40 is 300 × 200 mm).".into()),
        }
    }

    /// Connects the real K40 on USB (the first CH341 chip). Every failure says how to fix it.
    pub(super) fn connect_k40_usb(&mut self) {
        if self.laser.is_some() { return; }
        if !REAL_LASER_UNLOCKED { self.message = Some("Connecting to a real laser is locked in this build.".into()); return; }
        let Some(bed) = k40::valid_bed(self.prefs.k40_bed) else { self.message = Some("That bed size is not believable.\n\nHow to fix it: type the K40's bed size (a stock K40 is 300 × 200 mm).".into()); return };
        #[cfg(not(test))]
        match burnworks_stop::ch341::Ch341::open(0, k40::LIBRARY_MODE) {
            Ok(c) => { self.laser = Some(Laser::start_with(Box::new(k40::K40Link::new(Ch341Port(c), "M2", bed)), false)); self.message = Some(K40_FIRST.into()); }
            Err(e) => self.message = Some(format!("The K40 could not be connected: {e}.")),
        }
        #[cfg(test)]
        let _ = bed;
    }

    /// Shown in the Laser panel while a K40 is connected.
    pub(super) fn k40_connected(&mut self, ui: &mut egui::Ui) {
        ui.colored_label(Color32::from_rgb(230, 170, 60), "K40: set the laser power with the machine's knob or panel. Here, any power above 0% means \"beam on\".").on_hover_text(k40::POWER_NOTE);
    }
}

/// The K40's USB chip through its maker's driver library: the library adds the chip's own framing, so the board's 32
/// bytes of each packet go, and the status byte is picked out of the library's answer.
#[cfg_attr(test, allow(dead_code))]
struct Ch341Port(burnworks_stop::ch341::Ch341);
impl k40::Transport for Ch341Port {
    fn write_packet(&mut self, p: &[u8; k40::PACKET_LEN]) -> Result<(), String> { self.0.write(&k40::board_bytes(p)) }
    fn read_status(&mut self) -> Result<u8, String> { self.0.status().map(|s| s[k40::LIBRARY_STATUS_INDEX]) }
}

#[cfg_attr(test, allow(dead_code))]
const K40_FIRST: &str = "EXPERIMENTAL: BurnWorks's K40 support has not been tested on a real K40 yet, so BurnWorks keeps its laser OFF: you can Home, move the head and frame jobs (the outline is traced with the laser off), but nothing burns.\n\nBefore anything else:\n• Keep the K40's emergency stop and laser switch within reach. BurnWorks's STOP is sent over the USB cable and is not a safety system.\n• Press Home first: a K40 does not report where its head is.\n• Jog a little and check the head moves the way the arrows say. If it goes the wrong way, or the board never answers, press STOP and tell us: Help > Report a Problem (send a Support File).";

const K40_PRACTICE: &str = "Practice K40: a pretend K40 with the M2 Nano board, at real speed.\n\n• Press Home first: a K40 does not report where its head is, so nothing moves before Home.\n• Power is set with the knob or panel on a real K40. BurnWorks only switches the beam on and off: any layer power above 0% burns at the machine's setting.\n• Speed is set by BurnWorks (at most 300 mm/s here).\n• Pictures need dithering, because the beam cannot be dimmed.\n\nNothing is sent to any hardware.";
