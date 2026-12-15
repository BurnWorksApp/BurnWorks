//! The "laser not ready" bar: when a laser is connected but cannot take a job (stopped, locked, homing, still
//! reporting in, connection lost), a big coloured box says why and puts the fix button right there. It sits at the
//! top of the Laser panel and in the test windows, next to the Frame and Start buttons it unlocks.

use super::*;

/// What is keeping a connected laser from taking a job, if anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block { NotSupported, Stopped, Lost, Homing, Locked, Settings }

/// The button the owner pressed in the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press { ClearStop, Home, Unlock, ReadSettings, Reconnect }

const AMBER: Color32 = Color32::from_rgb(196, 120, 0);

impl App {
    /// Why a connected laser can't take a job right now. None when it is ready, or when no laser is connected
    /// (the grey buttons say "No laser is connected" for that).
    pub(super) fn block(&self, s: &Snap) -> Option<Block> {
        self.laser.as_ref()?;
        if s.unsupported.is_some() { return Some(Block::NotSupported); }
        if s.stopped { return Some(Block::Stopped); }
        if !s.connected { return Some(Block::Lost); }
        match s.state {
            Some(State::Home) => return Some(Block::Homing),
            Some(State::Alarm) => return Some(Block::Locked),
            _ => {}
        }
        if s.state.is_some() && self.machine(s).is_none() && !s.busy { return Some(Block::Settings); }
        None
    }

    /// GRBL only homes when homing is turned on ($22=1). Unknown counts as on, as on the Phecda.
    pub(super) fn homing_on(s: &Snap) -> bool { s.settings.get(&22).is_none_or(|v| *v != 0.0) }
    /// GRBL style lasers let BurnWorks say where zero is (Set Home Here); the others keep their own.
    pub(super) fn zero_can_be_set(s: &Snap) -> bool { !["Galvo ", "K40 ", "Ruida ", "Marlin "].iter().any(|k| s.firmware.starts_with(k)) }

    /// The bar itself. Draws nothing when the laser is ready or not connected.
    pub(super) fn ready_bar(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let Some(b) = self.block(s) else { return };
        let unsupported = s.unsupported.as_deref().map(burnworks_core::grbl::not_supported_message).unwrap_or_default();
        let settings_help = if s.firmware.starts_with("Marlin") { "Marlin lasers do not report their power scale or bed size, so you type them once each time you connect (BurnWorks does not guess: a wrong power scale could burn far too hot).\nHow to fix it: in the Console, type $30= and your laser's 100% power value (often 255, sometimes 1000; see its manual), then $130= and $131= with the bed width and depth in mm. For example: $30=255  $130=300  $131=200. EXPERIMENTAL: Marlin support has not been tested on a real laser yet." } else if s.firmware.starts_with("FluidNC") { "Frame and Start stay off until the laser says its bed size and power scale. FluidNC only reports these from version 3.7.13 on.\nHow to fix it: update the laser's FluidNC to 3.7.13 or newer, then connect again. If it still doesn't clear, please send a Support File (Help > Troubleshooting) with Help > Report a Problem." } else { "Frame and Start stay off until the laser says its bed size and power scale. This usually takes a second. If it doesn't clear, press Read settings again." };
        let (colour, title, what) = match b {
            Block::NotSupported => (RED, "This laser's controller is not supported yet", unsupported.as_str()),
            Block::Stopped => (RED, "STOPPED: the laser will not move until you clear the stop",
                "Make sure the laser is off, nothing is burning, and the head can move freely. Then press Clear the stop. Afterwards press Home, because the head may have lost its position."),
            Block::Lost => (RED, "The connection to the laser was lost",
                "How to fix it: if it might be burning, use the laser's power switch. Then check the USB cable and the laser's power, press Disconnect, and Connect again."),
            Block::Homing => (AMBER, "Homing: the head is finding its corner",
                "Wait for it to stop moving. Frame and Start turn on by themselves when it is done."),
            Block::Locked => (AMBER, "The laser is locked (alarm), so Frame and Start are off",
                if Self::homing_on(s) { "Lasers usually start up locked so they can find their home corner first. Make sure nothing is in the way of the head, then press Home. Home unlocks it." }
                else { "Press Unlock. Homing is turned off on this laser ($22=0), so check where the head is before you burn." }),
            Block::Settings => (AMBER, "Waiting for the laser to report its settings", settings_help),
        };
        let mut press = None;
        egui::Frame::new().fill(colour.gamma_multiply(0.18)).stroke(Stroke::new(2.0, colour)).corner_radius(CornerRadius::same(6)).inner_margin(10.0).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(16.0).color(colour));
            ui.label(what);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let big = |ui: &mut egui::Ui, t: &str, tip: &str| ui.add(egui::Button::new(RichText::new(t).strong().size(16.0).color(Color32::WHITE)).fill(colour).min_size(Vec2::new(170.0, 34.0))).on_hover_text(tip).clicked();
                match b {
                    Block::Stopped => if big(ui, "Clear the stop", "Lets the laser take commands again after STOP. First check the laser is off, nothing is burning, and the head can move freely.") { press = Some(Press::ClearStop); },
                    Block::NotSupported => if big(ui, "Disconnect", "Closes the connection to this laser") { press = Some(Press::Reconnect); },
                    Block::Lost => if big(ui, "Disconnect", "Closes the connection so you can Connect again") { press = Some(Press::Reconnect); },
                    Block::Locked => {
                        if Self::homing_on(s) && big(ui, "Home", "Moves the head to its home corner and unlocks the laser ($H). The laser stays off.") { press = Some(Press::Home); }
                        // A K40 cannot be unlocked without homing (it does not report where its head is).
            let unlock = if Self::homing_on(s) && !burnworks_core::k40::is_k40(&s.firmware) { ui.button("Unlock only").on_hover_text("Unlocks without homing ($X). The head's position may be wrong until you Home it.").clicked() }
                            else { big(ui, "Unlock", "Clears the alarm so the laser takes commands again ($X)") };
                        if unlock { press = Some(Press::Unlock); }
                    }
                    Block::Settings => if ui.button("Read settings again").on_hover_text("Asks the laser for its settings ($$)").clicked() { press = Some(Press::ReadSettings); },
                    Block::Homing => { ui.spinner(); }
                }
            });
        });
        ui.add_space(4.0);
        if let Some(p) = press { self.ready_press(p); }
    }

    /// Under Frame and Start in the test windows: when they are off for a reason the bar doesn't cover (no laser,
    /// Rotary on, a job already waiting), say it on screen instead of only in the hover text.
    pub(super) fn why_not_line(&mut self, ui: &mut egui::Ui, s: &Snap) {
        // Frame continuously is going round: the way to end it, where the Frame button is.
        if self.frame_again.is_some() && ui.button(RichText::new("Stop framing").strong()).on_hover_text("Stop going round the frame (the current round finishes). STOP stops it at once.").clicked() { self.frame_again = None; }
        if self.block(s).is_some() || self.can(Act::Frame, s) { return; }
        let why = self.why_off(Act::Frame, s);
        if !why.is_empty() { ui.label(RichText::new(format!("{} {why}", if self.can(Act::Start, s) { "Frame is off:" } else { "Frame and Start are off:" })).color(AMBER)); }
    }

    fn ready_press(&mut self, p: Press) {
        let Some(l) = &self.laser else { return };
        match p {
            Press::ClearStop => l.cmd(Cmd::ClearStop),
            Press::Home => l.send("$H"),
            Press::Unlock => l.send("$X"),
            Press::ReadSettings => l.send("$$"),
            Press::Reconnect => { self.laser = None; self.ready = None; }
        }
    }
}
