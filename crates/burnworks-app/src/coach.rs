//! Next-step hints: for a brand-new user, a small box with an arrow points at the one thing to do next (connect,
//! draw, set the layer, frame, start). Each step goes away by itself once it is done. "Hide for now" hides the hints
//! until BurnWorks starts again, "Don't show these again" turns them off, and Help > Show Next-Step Hints turns them
//! back on from the start. The hints never send anything to the laser.

use super::*;
use actions::{P_CUTS, P_LASER};
use help::Spot;

/// Steps that stay done once done (bits in Prefs::coach_seen).
pub const SEEN_LAYER: u32 = 1;
pub const SEEN_FRAME: u32 = 2;
pub const SEEN_START: u32 = 4;
pub const SEEN_ALL: u32 = SEEN_LAYER | SEEN_FRAME | SEEN_START;

/// One hint: its step number, heading, what to do, where it points (first one on screen wins), and whether it needs
/// a "Done" button (steps BurnWorks cannot see being done).
pub struct Hint { pub step: usize, pub title: &'static str, pub text: String, pub at: Vec<Spot>, pub done_button: Option<u32> }

pub const STEPS: usize = 5;

impl App {
    /// The hint for what to do next, or None when there is nothing to show.
    pub fn next_hint(&self, s: &Snap) -> Option<Hint> {
        if self.prefs.coach_off || self.coach_hidden || self.prefs.coach_seen & SEEN_ALL == SEEN_ALL || self.notes.open { return None; }
        if s.may_be_on || self.ready.is_some() || self.help.show.is_some() { return None; }
        if self.laser.is_none() {
            let text = if self.port.is_empty() && self.port_list.len() > 1 {
                "Plug in your laser's USB cable and switch the laser on.\n\nChoose its port in this list (a laser usually shows as CH340 or CP210x). Press Refresh if it is not there.\n\nNo laser? Press Connect to PRACTICE laser to try everything safely.".to_string()
            } else {
                "Plug in your laser's USB cable, switch the laser on, then press Connect to real laser.\n\nNo laser? Press Connect to PRACTICE laser to try everything safely.".to_string()
            };
            let at = if self.port.is_empty() && self.port_list.len() > 1 { vec![Spot::Port, Spot::Panel(P_LASER)] } else { vec![Spot::Connect, Spot::Practice, Spot::Panel(P_LASER)] };
            let at = if self.win_devices { std::iter::once(Spot::DevicesUse).chain(at).collect() } else { at };
            return Some(Hint { step: 1, title: "Connect your laser", text, at, done_button: None });
        }
        if self.machine(s).is_none() {
            return Some(Hint { step: 1, title: "Wait for Ready", text: "BurnWorks is reading your laser's settings (bed size, top speed and 100% power). The Laser panel says Ready in a few seconds.\n\nIf it does not, the bar at the top of the Laser panel says what to do.".into(), at: vec![Spot::Panel(P_LASER)], done_button: None });
        }
        if self.ed.doc.objs.is_empty() {
            return Some(Hint { step: 2, title: "Draw or import a design", text: "Draw a shape with the tools on the left (try the rectangle), or bring in a file with File > Import (Ctrl+I). You can also drag a file onto the window.".into(), at: vec![Spot::Tools, Spot::Canvas], done_button: None });
        }
        let seen = self.prefs.coach_seen;
        if seen & SEEN_LAYER == 0 {
            return Some(Hint { step: 3, title: "Set the speed and power", text: "Each colour is a layer. Double-click the layer in Cuts / Layers to choose Line (cut or score) or Fill (engrave), and its speed and power.\n\nNot sure what to use? Laser Tools > Material Test burns a grid to find out.".into(), at: vec![Spot::Panel(P_CUTS)], done_button: Some(SEEN_LAYER) });
        }
        if seen & SEEN_FRAME == 0 {
            return Some(Hint { step: 4, title: "Frame it", text: "Put your material on the bed, then press Frame. The head goes round the outside of the job with the laser off, so you can check the material is in the right place.".into(), at: vec![Spot::Act(Act::Frame)], done_button: Some(SEEN_FRAME) });
        }
        Some(Hint { step: 5, title: "Start the job", text: "Wear your laser glasses, then press Start. The Start window shows the time it will take: tick the safety checks, then START BURNING.\n\nThe red STOP button (or F9) stops the laser at once.".into(), at: vec![Spot::Act(Act::Start)], done_button: Some(SEEN_START) })
    }

    /// Notes a step as done and saves it.
    pub fn coach_done(&mut self, bit: u32) {
        if self.prefs.coach_seen & bit == bit { return; }
        self.prefs.coach_seen |= bit;
        // Only starting a job earns this: someone who started one before ever framing would get it for pressing Frame.
        if bit == SEEN_START && self.prefs.coach_seen & SEEN_ALL == SEEN_ALL && !self.prefs.coach_off {
            self.message = Some("That is a whole first job: well done.\n\nThe next-step hints are finished. Help > Show Next-Step Hints brings them back any time.".into());
        }
        panels::save_json("settings.json", &self.prefs);
    }

    /// Help > Show Next-Step Hints: on (from the first step) or off.
    pub fn toggle_hints(&mut self) {
        if self.prefs.coach_off || self.prefs.coach_seen & SEEN_ALL == SEEN_ALL || self.coach_hidden {
            self.prefs.coach_off = false; self.prefs.coach_seen = 0; self.coach_hidden = false;
        } else { self.prefs.coach_off = true; }
        panels::save_json("settings.json", &self.prefs);
    }

    /// Draws the hint box and its arrow, above the window but never over STOP.
    pub(super) fn draw_hint(&mut self, ctx: &egui::Context, s: &Snap) {
        let Some(h) = self.next_hint(s) else { return };
        let screen = ctx.content_rect();
        let target = h.at.iter().find_map(|w| self.spots.iter().find(|(x, r)| x == w && r.is_positive()).map(|x| x.1));
        let size = Vec2::new(310.0, 190.0);
        // Beside the target, on the side with room; centred low on the screen when the target is hidden.
        let pos = match target {
            Some(r) if r.right() + 30.0 + size.x < screen.right() => Pos2::new(r.right() + 30.0, r.center().y - 50.0),
            Some(r) if r.left() - 30.0 - size.x > screen.left() => Pos2::new(r.left() - 30.0 - size.x, r.center().y - 50.0),
            Some(r) => Pos2::new(r.center().x - size.x / 2.0, r.bottom() + 20.0),
            None => Pos2::new(screen.center().x - size.x / 2.0, screen.bottom() - size.y - 90.0),
        };
        let pos = Pos2::new(pos.x.clamp(screen.left() + 8.0, screen.right() - size.x - 8.0), pos.y.clamp(screen.top() + 40.0, screen.bottom() - size.y - 40.0));
        let (mut hide, mut never, mut done) = (false, false, None);
        let area = egui::Area::new(egui::Id::unique("next-step-hint")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).fill(Color32::from_rgb(255, 244, 214)).stroke(Stroke::new(2.0, Color32::from_rgb(240, 150, 40))).inner_margin(10.0).show(ui, |ui| {
                ui.set_max_width(size.x);
                let ink = Color32::from_rgb(40, 30, 10);
                ui.label(RichText::new(format!("Step {} of {STEPS}: {}", h.step, h.title)).strong().size(15.0).color(ink));
                ui.label(RichText::new(&h.text).color(ink));
                if target.is_none() { ui.label(RichText::new("(What it points at is hidden now. Window > Reset to Default Layout brings it back.)").small().color(ink)); }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if let Some(bit) = h.done_button { if ui.button("Done, next step").clicked() { done = Some(bit); } }
                    if ui.button("Hide for now").on_hover_text("Hides the hints until BurnWorks starts again").clicked() { hide = true; }
                });
                let mut off = false;
                if ui.checkbox(&mut off, RichText::new("Don't show these again").color(ink)).on_hover_text("Help > Show Next-Step Hints turns them back on").clicked() { never = true; }
            });
        });
        if let Some(r) = target {
            // An arrow from the box to what to press, and a pulsing ring round it.
            let pa = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("next-step-arrow")));
            let pulse = (0.5 + 0.5 * (ctx.input(|i| i.time) * 4.0).sin()) as f32;
            let col = Color32::from_rgb(240, 150, 40);
            let b = area.response.rect;
            let from = Pos2::new(b.center().x.clamp(b.left(), b.right()), b.center().y);
            let from = if r.center().x > b.right() { Pos2::new(b.right(), from.y) } else if r.center().x < b.left() { Pos2::new(b.left(), from.y) } else if r.center().y < b.top() { Pos2::new(from.x, b.top()) } else { Pos2::new(from.x, b.bottom()) };
            let to = Pos2::new(r.center().x.clamp(r.left() + 4.0, r.right() - 4.0), r.center().y.clamp(r.top() + 4.0, r.bottom() - 4.0));
            let to = Pos2::new(if from.x < r.left() { r.left() - 4.0 } else if from.x > r.right() { r.right() + 4.0 } else { to.x }, if from.y < r.top() { r.top() - 4.0 } else if from.y > r.bottom() { r.bottom() + 4.0 } else { to.y });
            pa.arrow(from, to - from, Stroke::new(3.0, col));
            pa.rect_stroke(r.expand(3.0), CornerRadius::same(6), Stroke::new(2.0 + 2.0 * pulse, col), StrokeKind::Outside);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if let Some(bit) = done { self.coach_done(bit); }
        if hide { self.coach_hidden = true; }
        if never { self.prefs.coach_off = true; panels::save_json("settings.json", &self.prefs); self.message = Some("Next-step hints are off. Help > Show Next-Step Hints turns them back on.".into()); }
    }
}
