//! LaserPecker (EXPERIMENTAL) in the Laser panel: choosing the model, connecting it, and its practice laser.
//! The laser logic and every check are in burnworks_core::pecker.

use super::*;
use burnworks_core::pecker::{self, Ident, Model, PROFILES};

/// Shown when an LX1 connects: its support has not been tried on a real laser yet.
#[cfg_attr(test, allow(dead_code))]
const PECKER_FIRST: &str = "EXPERIMENTAL: BurnWorks's support for the LaserPecker LX1 has not been tested on a real LX1 yet, so BurnWorks keeps its laser OFF: you can move it and frame jobs (the outline is traced with the laser off), but nothing burns.\n\nBefore anything else:\n• Keep the laser's own power switch within reach. BurnWorks's STOP is sent over the USB cable and is not a safety system.\n• Check the bed size in the Laser panel matches your LX1.\n• Frame a job to check where 0,0 is on your machine.\n\nPlease tell us how it goes: Help > Report a Problem (send a Support File).";

impl App {
    /// The LaserPecker part of the connection block (only while nothing is connected).
    pub(super) fn pecker_section(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new("LaserPecker (experimental)").id_salt("pecker").show(ui, |ui| {
            let id = egui::Id::unique("pecker-model");
            let mut i: usize = ui.data(|d| d.get_temp(id)).unwrap_or(PROFILES.len() - 1).min(PROFILES.len() - 1);
            egui::ComboBox::from_id_salt("pecker-model").selected_text(PROFILES[i].name).show_ui(ui, |ui| for (k, p) in PROFILES.iter().enumerate() { ui.selectable_value(&mut i, k, p.name); });
            ui.data_mut(|d| d.insert_temp(id, i));
            let p = PROFILES[i];
            match pecker::not_possible(p.model) {
                Some(why) => { ui.colored_label(RED, why); }
                None => {
                    ui.weak(format!("USB cable, G-code. Not yet tested on a real {}: the laser stays OFF (moving and framing only).", p.name));
                    if !p.safety.is_empty() { ui.weak(p.safety); }
                    ui.horizontal(|ui| {
                        if REAL_LASER_UNLOCKED && ui.button(format!("Connect {}", p.name)).on_hover_text("Connect to it on the port chosen above (with no port chosen, the only USB device there is).").clicked() { self.connect_pecker(p.model); }
                        if ui.button("Practice").on_hover_text(format!("A pretend {} inside BurnWorks, with its bed size and speed, at real speed. Nothing is sent to any hardware.", p.name)).clicked() { self.laser = Laser::pretend_pecker(p.model); }
                    });
                }
            }
        });
    }

    /// Connects a LaserPecker that speaks G-code over USB. Every failure says how to fix it.
    pub(super) fn connect_pecker(&mut self, model: Model) {
        if self.laser.is_some() { return; }
        if !REAL_LASER_UNLOCKED { self.message = Some("Connecting to a real laser is locked in this build.\n\nHow to fix it: use Connect to PRACTICE laser to try BurnWorks.".into()); return; }
        if let Some(why) = pecker::not_possible(model) { self.message = Some(why); return; }
        if self.port.is_empty() {
            let found = ports();
            self.port_list = found.clone();
            match found.len() {
                1 => self.port = found[0].clone(),
                0 => { self.message = Some("No laser was found on USB.\n\nHow to fix it: plug in the USB cable at both ends and switch the laser on, then press Connect again.".into()); return; }
                _ => { self.message = Some(format!("There is more than one USB device ({}).\n\nHow to fix it: choose your laser's port in the port list above, then press Connect again. Laser Tools > Manage Devices > Find my laser names each one.", found.join(", "))); return; }
            }
        }
        // A USB name that says it is another LaserPecker: never connected as this one.
        if let Some(what) = port_name_of(&self.port).and_then(|n| pecker::identify(&n)) {
            if what != Ident::Model(model) { self.message = Some(format!("The device on {} says it is not a {}.\n\nHow to fix it: choose the right model, or the right port.", self.port, pecker::profile(model).name)); return; }
        }
        #[cfg(not(test))]
        match Laser::open_pecker(&self.port, model) { Ok(l) => { self.laser = Some(l); self.message = Some(PECKER_FIRST.into()); } Err(e) => self.message = Some(e) }
    }

    /// Before an ordinary USB connection: a port whose USB name says LaserPecker is connected through its own
    /// checks, or not at all. None: go ahead.
    pub(super) fn pecker_port_refusal(&self) -> Option<String> {
        let n = port_name_of(&self.port)?;
        Some(match pecker::identify(&n)? {
            Ident::Model(m) => match pecker::not_possible(m) {
                Some(why) => why,
                None => format!("This is a {}.\n\nHow to fix it: connect it with LaserPecker (experimental) in the Laser panel, so its own safety checks are used.", pecker::profile(m).name),
            },
            Ident::Unknown(t) => format!("This laser ({t}) is a LaserPecker BurnWorks does not know, so it is not connected."),
        })
    }
}

/// What the USB device on `port` says it is.
fn port_name_of(port: &str) -> Option<String> { super::device::port_details().into_iter().find(|(p, _)| p == port).map(|(_, w)| w) }
