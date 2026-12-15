//! Plain explanations for everything the laser or the safety layers refuse, report or stop:
//! what happened, why, and how to fix it.

use super::*;

/// A one-click way to fix the problem, where there is one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fix { ClearStop, ReadSettings, LaserModeOn, Unlock, Home, Reconnect }

#[derive(Clone, Debug, PartialEq)]
pub struct Notice { pub title: String, pub what: String, pub fix: String, pub action: Option<Fix>, /** More commands refused the same way straight after this one. */ pub more: usize }

fn n(title: &str, what: &str, fix: &str, action: Option<Fix>) -> Option<Notice> { Some(Notice { title: title.into(), what: what.into(), fix: fix.into(), action, more: 0 }) }

/// GRBL 1.1 error codes in plain words (from GRBL's own documentation).
pub fn grbl_error(code: u32) -> &'static str {
    match code {
        1 => "a command letter was missing", 2 => "a number was missing or unreadable", 3 => "the '$' command is not known to this controller",
        4 => "a negative number was given where a positive one is needed", 5 => "homing is switched off in the laser's settings ($22)",
        6 => "the step pulse time is too short", 7 => "the controller's settings memory could not be read and was reset to defaults",
        8 => "that '$' command can only be used while the laser is idle", 9 => "commands are locked while the laser is in an alarm or jogging",
        10 => "soft limits need homing switched on", 11 => "the line was too long", 12 => "a setting exceeds the maximum step rate",
        13 => "the safety door is open", 14 => "a startup line is too long", 15 => "the move would go beyond the bed (machine travel)",
        16 => "the jog command was not valid", 17 => "laser mode needs PWM output", 20 => "the controller does not support that G-code command",
        21 => "two commands that cannot be combined were on one line", 22 => "no speed (feed rate) was set before a burning move",
        23 => "a command needed a whole number", 24 => "two commands on one line both need X/Y/Z", 25 => "a word was repeated on one line",
        26 => "a move command had no X, Y or Z", 27 => "a line number was out of range", 28 => "a command was missing its P or L value",
        29 => "that work coordinate system is not supported", 30 => "G53 needs G0 or G1", 31 => "unused axis words after a motion cancel",
        32 => "an arc had no end point", 33 => "a move had an invalid target", 34 => "an arc's radius did not fit its end points",
        35 => "an arc was missing its centre offset", 36 => "unused words were left on the line", 37 => "a tool length offset on the wrong axis",
        38 => "the tool number is too high", _ => "the controller reported a problem with a command",
    }
}

/// GRBL 1.1 alarm codes: what happened and how to recover.
pub fn grbl_alarm(code: u32) -> (&'static str, &'static str) {
    match code {
        1 => ("A limit switch was hit (hard limit).", "Make sure nothing is jammed, then Unlock and Home. The position is probably lost."),
        2 => ("A move would have gone past the edge of the bed (soft limit).", "Check where the job is placed and the Start From setting, then Unlock. The position is kept."),
        3 => ("The controller was reset while moving (this is what STOP does).", "Make it safe, then Home: the position may be lost."),
        4 | 5 => ("The probe did not behave as expected.", "Check the probe, then Unlock."),
        6 => ("Homing was interrupted by a reset.", "Home again."),
        7 => ("Homing stopped because the safety door opened.", "Close the door, then Home."),
        8 => ("Homing could not move off a limit switch.", "Check the limit switch and its wiring, or increase the homing pull-off ($27), then Home."),
        9 => ("Homing could not find a limit switch.", "Check the limit switches and wiring, and that the head can move freely, then Home."),
        _ => ("The laser stopped itself with an alarm.", "Make it safe, then Unlock and Home."),
    }
}

/// The explanation for one line of the laser's log, if it needs your attention.
pub fn explain(line: &str) -> Option<Notice> {
    if line.starts_with("STOPPED") {
        return n("STOP", "BurnWorks sent the laser's emergency reset. The laser is off and any job was cancelled.", "When it is safe: press Clear the stop (here or in the Laser panel), then Home, because the head may have lost its position. Nothing is sent to the laser until the stop is cleared. To pick up a burn where it stopped: Continue the stopped burn (Laser panel).", Some(Fix::ClearStop));
    }
    if let Some(rest) = line.strip_prefix("CONNECTION LOST") {
        return n("Connection lost", &format!("BurnWorks can no longer talk to the laser{}. If a job was running, the laser may finish the few moves it already had.", rest.trim_start_matches(':')), "Use the laser's own power switch if anything is still happening. Check the USB cable and that the laser is on, then Disconnect and connect again.", Some(Fix::Reconnect));
    }
    if let Some(rest) = line.strip_prefix("ALARM") {
        let code = rest.trim().split(|c: char| !c.is_ascii_digit()).next().and_then(|d| d.parse().ok()).unwrap_or(0);
        let (what, fix) = grbl_alarm(code);
        return n(&format!("Laser alarm {code}"), what, fix, Some(if code == 2 { Fix::Unlock } else { Fix::Home }));
    }
    if let Some(rest) = line.strip_prefix("ERROR") {
        let code = rest.trim().split(|c: char| !c.is_ascii_digit()).next().and_then(|d| d.parse().ok()).unwrap_or(0);
        let on = rest.split_once("on:").map(|x| x.1.trim()).unwrap_or("");
        return n(&format!("The laser refused a command (error {code})"), &format!("The laser's controller said: {}. Command: {on}", grbl_error(code)), match code {
            9 => "If the Laser panel shows an alarm: Unlock, then Home. If the laser was jogging or moving to a position, wait until it says Idle. Then try again.",
            8 => "Wait until the laser is idle, then try again.",
            15 => "Move the job or the head so everything is inside the bed.",
            22 => "Set a speed on the layer (or add F to the typed command).",
            _ => "If you typed this command, check it. If it came from a job or a G-code file, tell me which one.",
        }, if code == 9 { Some(Fix::Unlock) } else { None });
    }
    let rest = line.strip_prefix("BLOCKED")?;
    let why = rest.split_once(": ").map(|x| x.1).unwrap_or(rest).trim();
    let cmd = rest.split_once(": ").map(|x| x.0.trim()).unwrap_or("");
    let lead = format!("BurnWorks's safety gate did not send {}.", if cmd == "job" || cmd.is_empty() { "the job".to_string() } else { format!("the command \"{cmd}\"") });
    if why.contains("($30) is not known") {
        return n("Power limit not known yet", &format!("{lead} GRBL does not take a percentage: it takes a number, S, where your laser's own setting $30 is 100% (the Phecda uses 1000, so S500 is 50%). The laser module's wattage does not change this. Until the laser has told BurnWorks its $30, BurnWorks cannot work out a safe S number, so it sends nothing that turns the laser on."), "Wait a few seconds after connecting: the laser reports its settings by itself. If this stays, press Read settings again (or Laser Tools > Machine Settings > Read again) and check the USB cable.", Some(Fix::ReadSettings));
    }
    if why.contains("above the laser's 100% value") {
        return n("Above 100% power", &format!("{lead} It asked for more power than the laser's 100% ({why})."), "This can only come from a typed command, a macro or a G-code file. Lower its S number to at most the laser's $30 value.", None);
    }
    if why.contains("laser mode ($32)") {
        return n("Laser mode is off", &format!("{lead} The controller's laser mode ($32) is off. In that mode GRBL keeps the beam on while the head stops at corners and between moves, which over-burns and is unsafe, so BurnWorks refuses to turn the laser on."), "Press Turn laser mode on (it sends $32=1), or set it in Laser Tools > Machine Settings.", Some(Fix::LaserModeOn));
    }
    if why.contains("fast travel move") {
        return n("Laser on during a travel move", &format!("{lead} It was a fast travel move (G0) while the laser was set to stay on (M3). That would draw a burn line across the work at full travel speed."), "Normal jobs and framing never do this. If it came from a typed command, macro or G-code file: turn the laser off (M5) before G0 moves, or use M4 (laser follows the speed).", None);
    }
    if why.contains("affects laser safety") {
        return n("Protected setting", &format!("{lead} $30 (100% value), $31 (lowest power) and turning laser mode off ($32=0) cannot be changed from BurnWorks, because the power limit depends on them."), "Change them only with the laser maker's own tool, if you really must, then reconnect so BurnWorks reads the new values.", None);
    }
    if why.contains("stopped or busy") {
        return n("The laser is stopped or busy", &format!("{lead} The laser is still stopped after STOP, or is running something."), "Clear the stop (Laser panel) or wait for the current job to finish, then start again.", Some(Fix::ClearStop));
    }
    if cmd == "continue" {
        let fix = if why.contains("home it first") { "Home the laser (Laser panel), or find the burned spots with Align in the Continue after STOP window and use the result." }
            else if why.contains("restarting") || why.contains("zero-point offset") { "Wait a second for the laser to restart, then press Continue the burn again." }
            else if why.contains("off the bed") || why.contains("moved by") || why.contains("turned by") { "Check the spots again with Align. If the material really moved that much, put it back, Home the laser, and check again." }
            else if why.contains("cannot be continued") || why.contains("relative moves") { "This burn cannot be continued: start it again from the beginning, or burn only what is left by selecting it." }
            else { "Clear the stop and wait until the laser is idle, then try again from the Continue after STOP window." };
        return n("The burn was not continued", &format!("BurnWorks did not continue the stopped burn. Reason: {why}"), fix, None);
    }
    if cmd == "dot" {
        return n("The Align dot was not turned on", &format!("BurnWorks did not turn the dot on. Reason: {why}"), "Clear the stop and wait until the laser is idle (the dot never runs beside a job), then press Show dot again. The power must be above 0% and at most 100%.", None);
    }
    if why.contains("different 100% value") {
        return n("Job made for another laser setting", &format!("{lead} The job was made for a different 100% value than the laser now reports."), "Start the job again so it is made fresh for this laser.", None);
    }
    n("Command not sent", &format!("{lead} Reason: {why}"), "Check the command. Typed commands, macros and G-code files pass the same safety gate as jobs.", None)
}

impl App {
    /// Looks at the laser's new log lines and keeps the ones that need explaining.
    pub(super) fn gather_notices(&mut self, s: &Snap) {
        if s.log_total < self.notice_seen { self.notice_seen = 0; }
        let new = (s.log_total - self.notice_seen) as usize;
        self.notice_seen = s.log_total;
        let n = s.log.len();
        for l in &s.log[n - new.min(n)..] {
            let Some(x) = explain(l) else { continue };
            match self.notices.first_mut() {
                // The same refusal again (each line names its own command): count it instead of adding a copy.
                Some(f) if f.title == x.title && x.title.starts_with("The laser refused") => f.more += 1,
                Some(f) if *f == x => {}
                _ => self.notices.insert(0, x),
            }
        }
        // A STOP message goes away once the stop has been cleared (from here or from the Laser panel).
        if !s.stopped { self.notices.retain(|x| x.action != Some(Fix::ClearStop)); }
        self.notices.truncate(6);
    }

    /// The "needs your attention" window: newest first, with a fix button where there is one.
    pub(super) fn notice_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if self.notices.is_empty() { return; }
        let mut open = true;
        let mut fix: Option<Fix> = None;
        let mut dismiss: Option<usize> = None;
        egui::Window::new(RichText::new("BurnWorks needs your attention").strong()).fits(ctx, egui::Id::unique("notices")).id(egui::Id::unique("notices")).open(&mut open).collapsible(false).resizable(false).default_pos(ctx.content_rect().center_top() + Vec2::new(-260.0, 90.0)).default_width(520.0).show(ctx, |ui| {
            for (i, x) in self.notices.iter().enumerate() {
                if i > 0 { ui.separator(); }
                ui.label(RichText::new(&x.title).strong().color(if i == 0 { RED } else { ui.visuals().text_color() }));
                ui.label(&x.what);
                if x.more > 0 { ui.label(format!("{} more command{} after it {} refused the same way.", x.more, if x.more == 1 { "" } else { "s" }, if x.more == 1 { "was" } else { "were" })); }
                ui.label(RichText::new(format!("How to fix it: {}", x.fix)).italics());
                ui.horizontal(|ui| {
                    if let Some(f) = x.action {
                        let label = match f { Fix::ClearStop => "Clear the stop", Fix::ReadSettings => "Read settings again", Fix::LaserModeOn => "Turn laser mode on", Fix::Unlock => "Unlock", Fix::Home => "Home", Fix::Reconnect => "Disconnect" };
                        if ui.add_enabled(self.laser.is_some() && !(s.busy && f != Fix::ClearStop), egui::Button::new(label)).clicked() { fix = Some(f); dismiss = Some(i); }
                    }
                    if ui.button("Got it").clicked() { dismiss = Some(i); }
                });
            }
        });
        if let (Some(f), Some(l)) = (fix, &self.laser) {
            match f {
                Fix::ClearStop => l.cmd(Cmd::ClearStop),
                Fix::ReadSettings => l.send("$$"),
                Fix::LaserModeOn => { l.send("$32=1"); l.send("$$"); }
                Fix::Unlock => l.send("$X"),
                Fix::Home => l.send("$H"),
                Fix::Reconnect => { self.laser = None; self.ready = None; }
            }
        }
        if let Some(i) = dismiss { if i < self.notices.len() { self.notices.remove(i); } }
        if !open { self.notices.clear(); }
    }
}
