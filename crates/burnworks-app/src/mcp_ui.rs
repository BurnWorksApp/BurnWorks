//! AI agents (local MCP server) on the screen: starts and stops the server with the setting, carries out tool calls on
//! the design (see mcp.rs; none of them reaches the laser), keeps a list of what agents did, and the AI agents window
//! with the address, the key and how to connect.

use super::*;
use crate::mcp;

/// The server and what agents have done this session.
#[derive(Default)]
pub struct Agents {
    pub server: Option<mcp::Server>,
    /// The port and key the server was started (or tried) with, and why it could not start.
    tried: Option<(u16, String)>,
    pub error: Option<String>,
    /// What agents did, newest last (at most 300 lines).
    pub log: Vec<String>,
    show_key: bool,
}

impl App {
    /// With AI agents on: makes the key the first time (saved, so an agent's bridge can read it) and starts the
    /// server if it is not running with the current port and key. Also called just before BurnWorks opens Claude
    /// Code, so the server is there when the session starts.
    pub(super) fn agents_start(&mut self, ctx: &egui::Context) {
        let link = self.ai.link.clone();
        if self.prefs.mcp_key.len() < 16 { self.prefs.mcp_key = mcp::new_key(); panels::save_json("settings.json", &self.prefs); }
        let want = (self.prefs.mcp_port, self.prefs.mcp_key.clone());
        if self.agents.tried.as_ref() != Some(&want) {
            self.agents.server = None;
            let c = ctx.clone();
            match mcp::start(want.0, want.1.clone(), link, move || c.request_repaint()) {
                Ok(s) => { self.agents.error = None; self.agent_note(&format!("Listening for AI agents on this PC at http://127.0.0.1:{}/mcp", s.port)); self.agents.server = Some(s); }
                Err(e) => self.agents.error = Some(e),
            }
            self.agents.tried = Some(want);
        }
    }

    /// Each frame: the server follows the setting, and waiting tool calls are carried out on the design.
    pub(super) fn agents_step(&mut self, ctx: &egui::Context) {
        let link = self.ai.link.clone();
        link.set_on(self.prefs.mcp_on && self.prefs.ai.provider == crate::ai_chat::CLAUDE_CODE);
        if !self.prefs.mcp_on {
            if self.agents.server.take().is_some() { self.agent_note("Stopped: AI agents can no longer reach the design."); }
            self.agents.tried = None;
            self.agents.error = None;
            return;
        }
        self.agents_start(ctx);
        let calls: Vec<mcp::Call> = match &self.agents.server { Some(s) => s.calls.try_iter().take(50).collect(), None => vec![] };
        for c in calls {
            // Stop in the AI chat: the session learns of it at its next change.
            if link.stopped() { let _ = c.reply.send(Err("The user pressed Stop in BurnWorks. Change nothing more; call chat again and wait.".into())); continue; }
            let tool = c.tool.clone();
            let r = self.run_design_call(c, "Agent");
            if link.link() == crate::chat_link::Link::Working { self.ai.step(&tool, r); }
        }
    }

    /// Carries out one design tool use (from an AI agent or the AI chat) and answers it. Logged in the AI agents list.
    pub(super) fn run_design_call(&mut self, c: mcp::Call, who: &str) -> Result<(), String> {
        let bed = self.bed_size();
        self.ed.typing(false, false); // the tool is an Undo step of its own
        let r = mcp::run(&mut self.ed, &c.tool, &c.args, self.layer, bed);
        match &r {
            Ok((_, line)) if !line.is_empty() => self.agent_note(&format!("{who} {line}.")),
            Err(e) => self.agent_note(&format!("{who} tried {} and was refused: {}", c.tool, e.lines().next().unwrap_or(""))),
            _ => {}
        }
        let done = r.as_ref().map(|_| ()).map_err(|e| e.clone());
        let _ = c.reply.send(r.map(|x| x.0));
        done
    }

    fn agent_note(&mut self, t: &str) {
        let now = time::OffsetDateTime::now_local().map(|d| format!("{:02}:{:02}", d.hour(), d.minute())).unwrap_or_default();
        self.agents.log.push(format!("{now}  {t}"));
        if self.agents.log.len() > 300 { self.agents.log.remove(0); }
    }

    /// Edit > Settings > AI agents > Details: how to connect an agent, and what agents have done.
    pub(super) fn agents_window(&mut self, ctx: &egui::Context) {
        if !self.win_agents { return; }
        let mut open = true;
        let mut p = self.prefs.clone();
        let mut copy: Option<String> = None;
        egui::Window::new("AI agents").fits(ctx, super::feel::title_id("AI agents")).open(&mut open).collapsible(false).default_width(480.0).show(ctx, |ui| {
            ui.label("An AI agent on this PC (such as Claude Code) can work on your design: look at it, add, change, copy and combine shapes and text, trace pictures, set layer speed and power, import and export files, and save the project. Every change can be undone with Ctrl+Z.");
            ui.label(RichText::new("It can never start, frame or fire the laser, or move the head. You check the design and press Start yourself.").strong());
            ui.add_space(4.0);
            ui.checkbox(&mut p.mcp_on, "Let AI agents on this PC work on the design");
            ui.add_enabled_ui(p.mcp_on, |ui| {
                egui::Grid::new("mcp").num_columns(2).show(ui, |ui| {
                    ui.label("Address");
                    match (&self.agents.server, &self.agents.error) {
                        (Some(s), _) => { ui.monospace(format!("http://127.0.0.1:{}/mcp", s.port)); }
                        (None, Some(e)) => { ui.colored_label(RED, e); }
                        _ => { ui.weak("starting..."); }
                    }
                    ui.end_row();
                    ui.label("Port"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.mcp_port).range(1024..=65535)).on_hover_text("Change it only if another program uses this one."); ui.end_row();
                    ui.label("Secret key");
                    ui.horizontal(|ui| {
                        if self.agents.show_key { ui.monospace(&p.mcp_key); } else { ui.monospace("•".repeat(16)); }
                        ui.checkbox(&mut self.agents.show_key, "Show");
                        if ui.button("Copy").clicked() { copy = Some(p.mcp_key.clone()); }
                        if ui.button("New key").on_hover_text("Agents set up with the old key stop working until you give them the new one.").clicked() { p.mcp_key = mcp::new_key(); }
                    });
                    ui.end_row();
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Connect Claude Code").strong());
                let cmd = format!("claude mcp add --scope user --transport http burnworks http://127.0.0.1:{}/mcp --header \"Authorization: Bearer {}\"", p.mcp_port, p.mcp_key);
                ui.horizontal(|ui| { ui.weak("Run this once in a terminal:"); if ui.button("Copy the command").clicked() { copy = Some(cmd.clone()); } });
                let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "BurnWorks.exe".into());
                let cmd2 = crate::chat_link::add_command(&exe);
                ui.horizontal(|ui| { ui.weak("Or, keeping the key out of the agent's settings:"); if ui.button("Copy the stdio command").clicked() { copy = Some(cmd2.clone()); } });
                ui.weak("Other agents: an MCP server over HTTP at the address above, with the header Authorization: Bearer and the secret key; or a stdio server: run BurnWorks.exe with --mcp-stdio (BurnWorks must be open with AI agents on). Keep the key private: anyone with it, on this PC, can change your design.");
            });
            ui.separator();
            ui.horizontal(|ui| { ui.label(RichText::new("What agents did").strong()); if ui.small_button("Clear").clicked() { self.agents.log.clear(); } });
            egui::ScrollArea::vertical().max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
                if self.agents.log.is_empty() { ui.weak("Nothing yet."); }
                for l in &self.agents.log { ui.label(l); }
            });
        });
        if let Some(t) = copy { ctx.copy_text(t); }
        if p != self.prefs && p.valid() { self.prefs = p; panels::save_json("settings.json", &self.prefs); }
        if !open { self.win_agents = false; }
    }
}
