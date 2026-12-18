//! The Claude Code part of the AI chat set-up. One question first: Claude Code is installed already, or walk me
//! through. The walk-through is a checklist that ticks itself off: this PC is checked, Claude Code is installed by
//! Anthropic's official installer in a PowerShell window BurnWorks opens (or by a line to paste, if that is
//! blocked), the user signs in in Claude Code's own window and their browser (BurnWorks never sees the login), and
//! the chat connects by itself. BurnWorks looks for Claude Code every two seconds while this is open.

use super::*;
use crate::ai_chat::AiPrefs;
use crate::chat_link::{self, Link};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const GREEN: Color32 = Color32::from_rgb(90, 190, 110);
const ORANGE: Color32 = Color32::from_rgb(230, 150, 60);
/// After this long with the installer open and no Claude Code yet, the paste-it-yourself way is shown open.
const SLOW: Duration = Duration::from_secs(240);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Way { #[default] Ask, Have, Guide }

#[derive(Default)]
pub struct CcSetup {
    pub way: Way,
    pub found: Option<PathBuf>,
    pub looked: Option<Instant>,
    pc: Option<Result<String, String>>,
    pub installing: Option<Instant>,
    /// Claude Code was opened to sign in.
    pub opened: bool,
    /// When it was last opened.
    pub opened_at: Option<Instant>,
    pick: Option<Receiver<Option<PathBuf>>>,
    pub problem: Option<String>,
}

impl CcSetup {
    /// Looks for Claude Code, at most every two seconds (`now`: straight away).
    pub fn look(&mut self, own: &str, now: bool) {
        if now || self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) { self.found = chat_link::find_claude_at(own); self.looked = Some(Instant::now()); }
    }
}

/// A green tick, drawn (the tick in the font comes out in its own colour).
fn tick(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let s = Stroke::new(2.5, GREEN);
    let (a, b, c) = (r.left_center() + Vec2::new(2.0, 0.0), r.center_bottom() + Vec2::new(-2.0, -3.0), r.right_top() + Vec2::new(-1.0, 3.0));
    ui.painter().line_segment([a, b], s);
    ui.painter().line_segment([b, c], s);
}

/// One line of the checklist: a tick when done, else its number.
fn step(ui: &mut egui::Ui, n: u8, done: bool, title: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if done { tick(ui); } else { ui.label(RichText::new(format!("{n}.")).strong()); }
        ui.label(RichText::new(title).strong());
    });
}

impl App {
    /// Remembers Claude Code as the chat's service and lets it reach the design (AI agents on), keeping the set-up open.
    pub(super) fn cc_save(&mut self, d: &AiPrefs) {
        self.prefs.mcp_on = true;
        self.prefs.ai = d.clone();
        self.ai.place.open = true;
        self.ai.save();
        panels::save_json("settings.json", &self.prefs);
    }

    /// Saves, starts BurnWorks' side of the connection (so it is there when the session starts), then opens Claude Code.
    pub(super) fn cc_open(&mut self, ctx: &egui::Context, d: &AiPrefs) {
        self.cc_save(d);
        self.agents_start(ctx);
        if let Some(e) = self.agents.error.clone() { self.ai.cc.problem = Some(e); return; }
        match chat_link::open_claude(&d.claude_path) { Ok(()) => { self.ai.cc.opened = true; self.ai.cc.opened_at = Some(Instant::now()); self.ai.cc.problem = None; } Err(e) => self.ai.cc.problem = Some(e) }
    }

    /// Windows' file window, to point at claude.exe.
    fn cc_pick(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new().name("find claude".into()).spawn(move || {
            #[cfg(windows)]
            let r = rfd::FileDialog::new().set_title("Where is Claude Code (claude.exe)?").add_filter("Claude Code", &["exe", "cmd"]).pick_file();
            #[cfg(not(windows))]
            let r: Option<PathBuf> = None;
            let _ = tx.send(r);
        });
        match started { Ok(_) => self.ai.cc.pick = Some(rx), Err(e) => self.ai.cc.problem = Some(format!("Windows' file window could not be opened ({e}).")) }
    }

    /// The Claude Code choices inside the set-up window. Some(true): close the window.
    pub(super) fn cc_setup_ui(&mut self, ui: &mut egui::Ui, d: &mut AiPrefs) -> Option<bool> {
        let mut close = None;
        if let Some(rx) = &self.ai.cc.pick {
            if let Ok(r) = rx.try_recv() {
                self.ai.cc.pick = None;
                if let Some(p) = r {
                    if chat_link::claude_named(&p) { d.claude_path = p.display().to_string(); self.ai.cc.look(&d.claude_path, true); self.ai.cc.problem = None; }
                    else { self.ai.cc.problem = Some("That is not Claude Code. Choose the file called claude.exe (or claude.cmd).".into()); }
                }
            }
        }
        ui.add_space(4.0);
        match self.ai.cc.way {
            Way::Ask => {
                ui.label("Your own Claude Code answers what you type in the chat, with your Claude account. No key is needed.");
                ui.label(RichText::new("Is Claude Code on this PC?").strong());
                if ui.add(egui::Button::new("I have Claude Code installed").min_size(Vec2::new(300.0, 28.0))).clicked() { self.ai.cc.way = Way::Have; self.ai.cc.look(&d.claude_path, true); }
                if ui.add(egui::Button::new("Walk me through setting up Claude Code").min_size(Vec2::new(300.0, 28.0))).on_hover_text("BurnWorks checks this PC, installs Claude Code with Anthropic's official installer and connects it. You only sign in.").clicked() { self.ai.cc.way = Way::Guide; self.ai.cc.look(&d.claude_path, true); }
                ui.weak("You need a Claude Pro or Max plan, or an Anthropic Console account. Its use counts towards that plan or account.");
            }
            Way::Have => {
                self.ai.cc.look(&d.claude_path, false);
                match self.ai.cc.found.clone() {
                    Some(p) => {
                        ui.horizontal_wrapped(|ui| { tick(ui); ui.colored_label(GREEN, format!("Found Claude Code: {}", p.display())); });
                        if ui.add(egui::Button::new(RichText::new("Save and open Claude Code").strong()).min_size(Vec2::new(240.0, 28.0))).on_hover_text("Opens Claude Code in its own window, connected to this chat. Sign in there if it asks, and leave the window open.").clicked() {
                            self.cc_open(&ui.ctx().clone(), d);
                            if self.ai.cc.problem.is_none() { close = Some(true); }
                        }
                        ui.weak("If it asks you to sign in, do that in its window. The chat says when it is connected.");
                    }
                    None => {
                        ui.colored_label(ORANGE, "Claude Code was not found in the usual places.");
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(self.ai.cc.pick.is_none(), egui::Button::new("Find it myself…")).clicked() { self.cc_pick(); }
                            if ui.button("Walk me through instead").clicked() { self.ai.cc.way = Way::Guide; }
                        });
                    }
                }
                if ui.small_button("Back").clicked() { self.ai.cc.way = Way::Ask; }
            }
            Way::Guide => close = self.cc_guide(ui, d),
        }
        if let Some(p) = &self.ai.cc.problem { ui.colored_label(RED, p); }
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        close
    }

    fn cc_guide(&mut self, ui: &mut egui::Ui, d: &mut AiPrefs) -> Option<bool> {
        let mut close = None;
        self.ai.cc.look(&d.claude_path, false);
        let pc = self.ai.cc.pc.get_or_insert_with(chat_link::pc_check).clone();
        step(ui, 1, pc.is_ok(), "Check this PC");
        match &pc { Ok(t) => { ui.weak(t); } Err(e) => { ui.colored_label(ORANGE, e); } }

        let have = self.ai.cc.found.is_some();
        step(ui, 2, have, "Install Claude Code");
        if have {
            self.ai.cc.installing = None;
            ui.weak("Claude Code is installed.");
        } else {
            let slow = self.ai.cc.installing.is_some_and(|t| t.elapsed() > SLOW);
            if self.ai.cc.installing.is_some() {
                ui.horizontal_wrapped(|ui| { ui.spinner(); ui.label("Installing in the PowerShell window. This usually takes a minute or two; BurnWorks ticks this off by itself."); });
                if slow { ui.colored_label(ORANGE, "This is taking longer than usual. Look at the PowerShell window: if it shows red text, use the steps below."); }
            } else {
                ui.label("BurnWorks opens a PowerShell window and runs Anthropic's official installer in it. No administrator rights are needed.");
            }
            if ui.add_enabled(pc.is_ok(), egui::Button::new(RichText::new(if self.ai.cc.installing.is_some() { "Install again" } else { "Install Claude Code" }).strong()).min_size(Vec2::new(200.0, 28.0))).clicked() {
                match chat_link::run_installer() { Ok(()) => { self.ai.cc.installing = Some(Instant::now()); self.ai.cc.problem = None; } Err(e) => self.ai.cc.problem = Some(format!("{e}\nHow to fix it: use the steps below to paste the install line yourself.")) }
            }
            egui::CollapsingHeader::new("If that does not work: paste one line yourself").id_salt("cc-paste").open(if slow || self.ai.cc.problem.is_some() { Some(true) } else { None }).show(ui, |ui| {
                ui.label("1. Press Open PowerShell.");
                ui.label("2. Press Copy, then right-click in the PowerShell window to paste the line, and press Enter.");
                let mut line = chat_link::INSTALL_COMMAND.to_string();
                ui.add(egui::TextEdit::singleline(&mut line).font(egui::TextStyle::Monospace).desired_width(330.0).interactive(false));
                ui.horizontal(|ui| {
                    if ui.button("Copy").clicked() { ui.ctx().copy_text(chat_link::INSTALL_COMMAND.into()); }
                    if ui.button("Open PowerShell").clicked() { if let Err(e) = chat_link::open_powershell() { self.ai.cc.problem = Some(e); } }
                });
                ui.weak("3. When it says it has finished, come back here. If Claude Code is somewhere unusual:");
                if ui.add_enabled(self.ai.cc.pick.is_none(), egui::Button::new("Find it myself…").small()).clicked() { self.cc_pick(); }
            });
        }

        let connected = self.ai.cc.opened && self.ai.link.link() != Link::Away;
        step(ui, 3, connected, "Sign in to Claude Code");
        if !connected {
            ui.label("BurnWorks opens Claude Code in its own window. Answer its questions there (Enter takes the usual choice). When your browser opens, sign in to your Claude account and allow access. Then leave the Claude Code window open.");
            ui.weak("This is the one step BurnWorks cannot do for you: your login stays between you and Claude.");
            let label = if self.ai.cc.opened { "Open Claude Code again" } else { "Open Claude Code to sign in" };
            if ui.add_enabled(have, egui::Button::new(RichText::new(label).strong()).min_size(Vec2::new(240.0, 28.0))).clicked() { self.cc_open(&ui.ctx().clone(), d); }
        }

        step(ui, 4, connected, "Connect to the chat");
        if connected {
            ui.colored_label(GREEN, "Connected. Type what you want in the AI chat box, for example \"add a 50 mm circle in the middle\".");
            if ui.add(egui::Button::new(RichText::new("Done").strong()).min_size(Vec2::new(120.0, 28.0))).clicked() { close = Some(true); }
        } else if self.ai.cc.opened {
            ui.horizontal_wrapped(|ui| { ui.spinner(); ui.label("Waiting for Claude Code. It connects by itself once you have signed in."); });
            if self.ai.cc.opened_at.is_some_and(|t| t.elapsed() > Duration::from_secs(45)) {
                ui.colored_label(ORANGE, "Still not connected? If Claude Code says it has no BurnWorks tools or has stopped, close its window and press Open Claude Code again (BurnWorks stays open).");
            }
        } else {
            ui.weak("Happens by itself after you sign in.");
        }
        ui.add_space(4.0);
        if ui.small_button("Back").clicked() { self.ai.cc.way = Way::Ask; }
        close
    }
}
