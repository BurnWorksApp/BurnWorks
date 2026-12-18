//! The AI chat bar: docks to the top, bottom, left or right edge like the toolbars (drag its grip), and its arrow
//! opens or closes the conversation. The first click into it, before an AI service is chosen, opens the set-up.
//! The service, model and the user's own key are in Settings (prefs.ai); the conversation itself is ai_chat.rs.
//! The AI changes the design only through the design tools (run like AI agents' calls, with undo); it can never
//! start, frame or fire the laser.

use super::*;
use crate::ai_chat::{self, AiPrefs, Out};
use crate::chat_link::{self, Link};
use crate::mcp;
use bars::Edge;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

const FILE: &str = "aichat.json";
/// How many earlier questions (with their answers) go along with a new one.
const KEEP_TURNS: usize = 8;

/// Where the bar is, whether its conversation is open, and whether it is shown at all (Window menu).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Place { pub edge: Edge, pub open: bool, pub show: bool }
impl Default for Place { fn default() -> Self { Place { edge: Edge::Bottom, open: false, show: true } } }

#[derive(Clone, Debug, PartialEq)]
pub enum Line { You(String), Ai(String), Step(String), Problem(String) }

pub struct AiChat {
    pub place: Place,
    pub input: String,
    pub lines: Vec<Line>,
    turns: Vec<Vec<Value>>,
    run: Option<(Receiver<Out>, Arc<AtomicBool>)>,
    calls_tx: Sender<mcp::Call>,
    calls_rx: Receiver<mcp::Call>,
    /// The set-up window, with the choices being edited.
    pub setup: Option<AiPrefs>,
    show_key: bool,
    /// The user's own Claude Code session, when that is the chosen service.
    pub link: Arc<chat_link::Hub>,
    /// Sends requests (tests put a pretend service here).
    pub http: ai_chat::Http,
    /// The Claude Code set-up steps.
    pub cc: super::cc_setup::CcSetup,
    /// Files attached to the next message (Claude Code only), the + button's file window while it is open, and
    /// files dropped on BurnWorks while the chat is open, waiting to be told where they go.
    pub files: Vec<PathBuf>,
    pick: Option<Receiver<Vec<PathBuf>>>,
    pub drop_ask: Option<Vec<PathBuf>>,
    /// Dropped files the user chose to put on the design (handled with the other dropped files).
    pub to_design: Vec<PathBuf>,
}
impl Default for AiChat {
    fn default() -> Self {
        let (calls_tx, calls_rx) = std::sync::mpsc::channel();
        AiChat { place: panels::load_json::<Option<Place>>(FILE).unwrap_or_default(), input: String::new(), lines: vec![], turns: vec![], run: None, calls_tx, calls_rx, setup: None, show_key: false, link: Default::default(), http: ai_chat::real_http(), cc: Default::default(), files: vec![], pick: None, drop_ask: None, to_design: vec![] }
    }
}
impl AiChat {
    pub fn save(&self) { panels::save_json(FILE, &self.place); }
    pub fn busy(&self) -> bool { self.run.is_some() || self.link.busy() }
    /// Adds files to the next message: no file twice, at most `chat_link::MAX_FILES`. False if some did not fit.
    pub fn attach(&mut self, files: Vec<PathBuf>) -> bool {
        let mut all = true;
        for f in files { if self.files.contains(&f) { continue; } if self.files.len() >= chat_link::MAX_FILES { all = false; break; } self.files.push(f); }
        all
    }
    /// A design change by the connected session, for the conversation.
    pub fn step(&mut self, tool: &str, r: Result<(), String>) { self.lines.push(Line::Step(match r { Ok(()) => format!("used {tool}"), Err(e) => format!("{tool} was refused: {}", e.lines().next().unwrap_or("")) })); }
}

/// Which way the arrow points: towards where the conversation opens (or, when open, back towards the edge).
fn arrow_dir(edge: Edge, open: bool) -> Vec2 {
    let d = match edge { Edge::Bottom => Vec2::new(0.0, -1.0), Edge::Top => Vec2::new(0.0, 1.0), Edge::Left => Vec2::new(1.0, 0.0), Edge::Right => Vec2::new(-1.0, 0.0) };
    if open { -d } else { d }
}

impl App {
    /// Draws the bar if it sits at `edge`.
    pub(super) fn ai_bar_at(&mut self, ui: &mut egui::Ui, edge: Edge) {
        if !self.ai.place.show || self.ai.place.edge != edge { return; }
        let side = matches!(edge, Edge::Left | Edge::Right);
        let open = self.ai.place.open;
        let id = egui::Id::unique(("ai-bar", edge));
        let panel = match edge {
            Edge::Top => egui::Panel::top(id), Edge::Bottom => egui::Panel::bottom(id),
            Edge::Left => egui::Panel::left(id).exact_size(if open { 320.0 } else { 40.0 }), Edge::Right => egui::Panel::right(id).exact_size(if open { 320.0 } else { 40.0 }),
        };
        let panel = if !side && open { panel.exact_size(260.0) } else { panel };
        panel.show(ui, |ui| {
            if side && !open {
                ui.vertical_centered(|ui| { self.ai_grip(ui, true); self.ai_arrow(ui); if ui.button("AI").on_hover_text("AI chat: ask an AI to change the design").clicked() { self.ai_toggle(); } });
                return;
            }
            if !open {
                ui.horizontal(|ui| { self.ai_grip(ui, false); self.ai_arrow(ui); self.ai_input_row(ui, false); });
                return;
            }
            let head = |me: &mut Self, ui: &mut egui::Ui| { ui.horizontal(|ui| {
                me.ai_grip(ui, false); me.ai_arrow(ui); ui.label(RichText::new("AI chat").strong());
                if ui.small_button("Set up").on_hover_text("Choose the AI service, model and key.").clicked() { me.ai.setup = Some(me.prefs.ai.clone()); }
                if ui.add_enabled(!me.ai.busy() && !me.ai.lines.is_empty(), egui::Button::new("New chat").small()).on_hover_text("Start a new conversation (the design is not changed).").clicked() { me.ai.lines.clear(); me.ai.turns.clear(); }
            }); };
            if edge == Edge::Top {
                head(self, ui); self.ai_input_row(ui, side); self.ai_transcript(ui);
            } else {
                head(self, ui);
                let input_h = if side { 70.0 } else { 30.0 } + if self.ai.files.is_empty() { 0.0 } else { 24.0 };
                let h = (ui.available_height() - input_h).max(40.0);
                ui.allocate_ui(Vec2::new(ui.available_width(), h), |ui| self.ai_transcript(ui));
                self.ai_input_row(ui, side);
            }
        });
    }

    fn ai_grip(&mut self, ui: &mut egui::Ui, across: bool) {
        let size = if across { Vec2::new(26.0, 10.0) } else { Vec2::new(10.0, 26.0) };
        let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Move the AI chat bar"));
        let col = if resp.hovered() || resp.dragged() { icons::ACCENT } else { ui.visuals().weak_text_color() };
        for k in -1..=1 {
            let o = if across { Vec2::new(k as f32 * 6.0, 0.0) } else { Vec2::new(0.0, k as f32 * 6.0) };
            ui.painter().circle_filled(r.center() + o, 1.6, col);
        }
        if resp.drag_stopped() {
            if let Some(p) = resp.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos()) { self.ai.place.edge = bars::nearest_edge(ui.ctx().content_rect(), p); self.ai.save(); }
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text("AI chat: drag to another edge of the window to move it there.");
        resp.context_menu(|ui| for (e, n) in bars::EDGES { if ui.radio(self.ai.place.edge == e, n).clicked() { self.ai.place.edge = e; self.ai.save(); ui.close(); } });
    }

    fn ai_arrow(&mut self, ui: &mut egui::Ui) {
        let open = self.ai.place.open;
        let tip = if open { "Close the AI chat" } else { "Open the AI chat" };
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
        let v = ui.visuals().clone();
        if resp.hovered() { ui.painter().rect_filled(r, CornerRadius::same(4), v.widgets.hovered.weak_bg_fill); }
        let d = arrow_dir(self.ai.place.edge, open);
        let side = Vec2::new(-d.y, d.x);
        let c = r.center();
        let pts = vec![c + d * 6.0, c - d * 4.0 + side * 6.0, c - d * 4.0 - side * 6.0];
        ui.painter().add(egui::Shape::convex_polygon(pts, if resp.hovered() { icons::ACCENT } else { v.text_color() }, Stroke::NONE));
        if resp.on_hover_text(tip).clicked() { self.ai_toggle(); }
    }

    fn ai_toggle(&mut self) { self.ai.place.open = !self.ai.place.open; self.ai.save(); }

    /// The + button's file window, on its own thread so BurnWorks keeps drawing.
    fn ai_pick_files(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new().name("attach files".into()).spawn(move || {
            #[cfg(windows)]
            let r = rfd::FileDialog::new().set_title("Attach files to your message").add_filter("Pictures and drawings", &["png", "jpg", "jpeg", "bmp", "gif", "webp", "tif", "tiff", "svg", "dxf", "pdf", "ai", "eps", "hpgl", "plt", "stl", "lbrn", "lbrn2", "bcraft", "gcode", "nc", "txt", "csv"]).add_filter("All files", &["*"]).pick_files().unwrap_or_default();
            #[cfg(not(windows))]
            let r: Vec<PathBuf> = vec![];
            let _ = tx.send(r);
        });
        match started { Ok(_) => self.ai.pick = Some(rx), Err(e) => self.message = Some(format!("Windows' file window could not be opened ({e}).")) }
    }

    /// The files attached to the next message, each with an x to take it off.
    fn ai_attached(&mut self, ui: &mut egui::Ui) {
        if let Some(rx) = &self.ai.pick { if let Ok(f) = rx.try_recv() { self.ai.pick = None; if !self.ai.attach(f) { self.ai.lines.push(Line::Problem(format!("Only {} files can go with one message.", chat_link::MAX_FILES))); } } }
        if self.ai.files.is_empty() { return; }
        let mut gone = None;
        ui.horizontal_wrapped(|ui| {
            ui.weak("Attached:");
            for (i, f) in self.ai.files.iter().enumerate() {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                ui.label(RichText::new(&name).small()).on_hover_text(f.display().to_string());
                if ui.small_button("x").on_hover_text(format!("Take {name} off")).clicked() { gone = Some(i); }
            }
        });
        if let Some(i) = gone { self.ai.files.remove(i); }
    }

    /// Files dropped on BurnWorks while the Claude Code chat is open: into the chat, or onto the design?
    pub(super) fn ai_drop_window(&mut self, ctx: &egui::Context) {
        let Some(files) = self.ai.drop_ask.clone() else { return };
        let mut pick = None;
        egui::Modal::new(egui::Id::unique("ai-drop")).show(ctx, |ui| {
            ui.label(RichText::new("Where should these go?").strong());
            for f in files.iter().take(8) { ui.label(f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()); }
            if files.len() > 8 { ui.weak(format!("and {} more", files.len() - 8)); }
            ui.horizontal(|ui| {
                if ui.button("Attach to the AI chat").on_hover_text("They go with your next message to Claude Code").clicked() { pick = Some(true); }
                if ui.button("Put on the design").on_hover_text("Open or import them, as usual").clicked() { pick = Some(false); }
                if ui.button("Cancel").clicked() { pick = Some(false); self.ai.drop_ask = None; }
            });
        });
        match pick {
            Some(true) => { self.ai.drop_ask = None; if !self.ai.attach(files) { self.ai.lines.push(Line::Problem(format!("Only {} files can go with one message.", chat_link::MAX_FILES))); } }
            Some(false) => { if let Some(f) = self.ai.drop_ask.take() { self.ai.to_design = f; } }
            None => {}
        }
    }

    /// The question box with Send (or Stop while the AI works); with Claude Code, a + to attach files.
    fn ai_input_row(&mut self, ui: &mut egui::Ui, side: bool) {
        let busy = self.ai.busy();
        let mut go = false;
        let cc = self.prefs.ai.provider == ai_chat::CLAUDE_CODE;
        if cc { self.ai_attached(ui); }
        let layout = |ui: &mut egui::Ui, me: &mut Self, go: &mut bool| {
            if cc && ui.add_enabled(me.ai.pick.is_none() && me.ai.files.len() < chat_link::MAX_FILES, egui::Button::new(RichText::new("+").strong())).on_hover_text("Attach files to your message: pictures Claude can look at, or drawings to put on the design. You can also drop files on BurnWorks.").clicked() { me.ai_pick_files(); }
            let w = if side { ui.available_width() } else { (ui.available_width() - 70.0).max(80.0) };
            let te = if side { egui::TextEdit::multiline(&mut me.ai.input).desired_rows(2) } else { egui::TextEdit::singleline(&mut me.ai.input) };
            let r = ui.add(te.hint_text(if me.prefs.ai.ready().is_ok() { "Ask AI to change the design..." } else { "Ask AI... (click to set up)" }).desired_width(w));
            if (r.gained_focus() || r.clicked()) && me.ai_needs_setup() { r.surrender_focus(); }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift) { *go = true; }
            if busy { if ui.button("Stop").on_hover_text("Stop the AI after its current step.").clicked() { if let Some((_, c)) = &me.ai.run { c.store(true, std::sync::atomic::Ordering::Relaxed); } if me.ai.link.busy() { me.ai.link.stop(); me.ai.lines.push(Line::Problem("Stopped.".into())); } } }
            else if ui.add_enabled(!me.ai.input.trim().is_empty() || (cc && !me.ai.files.is_empty()), egui::Button::new("Send")).clicked() { *go = true; }
        };
        if side { ui.vertical(|ui| layout(ui, self, &mut go)); } else { ui.horizontal(|ui| layout(ui, self, &mut go)); }
        if go { let ctx = ui.ctx().clone(); self.ai_send(&ctx); }
    }

    /// Before an AI service is chosen, clicking into the bar opens the set-up instead. True when it did.
    pub(super) fn ai_needs_setup(&mut self) -> bool {
        if self.prefs.ai.ready().is_ok() { return false; }
        if self.ai.setup.is_none() { let mut d = self.prefs.ai.clone(); if d.provider == 0 { d.provider = 1; d.model = ai_chat::default_model(1).into(); } self.ai.setup = Some(d); }
        true
    }

    /// Sends the question in the box.
    pub(super) fn ai_send(&mut self, ctx: &egui::Context) {
        let q = self.ai.input.trim().to_string();
        let cc = self.prefs.ai.provider == ai_chat::CLAUDE_CODE;
        let files = if cc { std::mem::take(&mut self.ai.files) } else { vec![] };
        if (q.is_empty() && files.is_empty()) || self.ai.busy() || self.ai_needs_setup() { self.ai.files = files; return; }
        self.ai.input.clear();
        let names: Vec<String> = files.iter().map(|f| f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).collect();
        self.ai.lines.push(Line::You(if names.is_empty() { q.clone() } else { format!("{q}{}[attached: {}]", if q.is_empty() { "" } else { "  " }, names.join(", ")) }));
        if !self.ai.place.open { self.ai.place.open = true; self.ai.save(); }
        if cc { self.ai.link.ask(chat_link::with_files(if q.is_empty() { "Here are some files." } else { &q }, &files)); return; }
        let skip = self.ai.turns.len().saturating_sub(KEEP_TURNS);
        let history: Vec<Value> = self.ai.turns[skip..].iter().flatten().cloned().collect();
        let cancel = Arc::new(AtomicBool::new(false));
        let c2 = ctx.clone();
        let rx = ai_chat::start(self.prefs.ai.clone(), self.ai.http.clone(), history, q, self.ai.calls_tx.clone(), cancel.clone(), Arc::new(move || c2.request_repaint()));
        self.ai.run = Some((rx, cancel));
    }

    /// Each frame: carries out the AI's design changes and shows what it said.
    pub(super) fn ai_step(&mut self, _ctx: &egui::Context) {
        let calls: Vec<mcp::Call> = self.ai.calls_rx.try_iter().take(20).collect();
        for c in calls { let _ = self.run_design_call(c, "AI chat"); }
        for t in self.ai.link.take_replies() { self.ai.lines.push(Line::Ai(t)); }
        let got: Vec<Out> = match &self.ai.run { Some((rx, _)) => rx.try_iter().collect(), None => return };
        for o in got {
            match o {
                Out::Text(t) => self.ai.lines.push(Line::Ai(t)),
                Out::Step(t) => self.ai.lines.push(Line::Step(t)),
                Out::Problem(t) => self.ai.lines.push(Line::Problem(t)),
                Out::Done(turn) => { if !turn.is_empty() { self.ai.turns.push(turn); } self.ai.run = None; }
            }
        }
        if self.ai.lines.len() > 400 { self.ai.lines.drain(..100); }
    }

    /// With Claude Code chosen: whether the session is connected, and how to connect it.
    fn ai_link_row(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.mcp_on {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::from_rgb(230, 150, 60), "AI agents is off, so Claude Code cannot connect.");
                if ui.button("Turn it on").clicked() { self.prefs.mcp_on = true; panels::save_json("settings.json", &self.prefs); }
            });
            return;
        }
        if let Some(e) = &self.agents.error { ui.colored_label(RED, e); return; }
        match self.ai.link.link() {
            Link::Ready => { ui.colored_label(Color32::from_rgb(90, 190, 110), "Claude Code is connected."); }
            Link::Working => { ui.weak("Claude Code is working. If it asks something, look at its window."); }
            Link::Away => {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(Color32::from_rgb(230, 150, 60), "Claude Code is not connected.");
                    if ui.button("Open Claude Code").on_hover_text("Opens Claude Code in its own window, connected to this chat. Sign in there if it asks, and leave the window open. It can use BurnWorks's design tools and nothing else on this PC.").clicked() {
                        if chat_link::find_claude_at(&self.prefs.ai.claude_path).is_none() {
                            // Not installed (or moved): the walk-through instead of an error.
                            self.ai.cc = Default::default();
                            self.ai.cc.way = super::cc_setup::Way::Guide;
                            self.ai.setup = Some(self.prefs.ai.clone());
                        } else {
                            let ctx = ui.ctx().clone();
                            self.agents_start(&ctx);
                            if let Some(e) = self.agents.error.clone() { self.message = Some(e); }
                            else if let Err(e) = chat_link::open_claude(&self.prefs.ai.claude_path) { self.message = Some(e); }
                        }
                    }
                });
                ui.collapsing("Use a session you already have", |ui| {
                    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "BurnWorks.exe".into());
                    ui.horizontal_wrapped(|ui| { ui.label("1. Once, in a terminal:"); if ui.button("Copy the command").clicked() { ui.ctx().copy_text(chat_link::add_command(&exe)); } });
                    ui.horizontal_wrapped(|ui| { ui.label("2. In a Claude Code session opened after that, type:"); if ui.button("Copy the words").clicked() { ui.ctx().copy_text(chat_link::PHRASE.into()); } });
                    ui.weak("No session id is needed. The session keeps its own tools and permissions.");
                });
                // "Connected" lasts a little after a session leaves: look again soon.
            }
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(5));
    }

    fn ai_transcript(&mut self, ui: &mut egui::Ui) {
        if self.prefs.ai.provider == ai_chat::CLAUDE_CODE { self.ai_link_row(ui); }        egui::ScrollArea::vertical().id_salt("ai-lines").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if self.ai.lines.is_empty() { ui.weak("Ask for a change, for example: \"add a 50 mm circle in the middle\", \"bend this text like a rainbow\", \"cut the circles out of the plate\", \"trace the picture onto layer 3\" or \"export it as sign.svg\". The AI can change the design (Ctrl+Z undoes it); it never starts the laser."); }
            for l in &self.ai.lines {
                match l {
                    Line::You(t) => { ui.label(RichText::new(format!("You: {t}")).strong()); }
                    Line::Ai(t) => { ui.label(t); }
                    Line::Step(t) => { ui.label(RichText::new(format!("  - {t}")).small().weak()); }
                    Line::Problem(t) => { ui.colored_label(Color32::from_rgb(230, 150, 60), t); }
                }
            }
            if self.ai.busy() { ui.horizontal(|ui| { ui.spinner(); ui.weak(if self.ai.link.busy() && self.ai.link.link() != Link::Working { "Waiting for Claude Code to pick this up..." } else { "Thinking..." }); }); }
        });
    }

    /// The AI chat set-up window.
    pub(super) fn ai_setup_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.ai.setup.take() else { if self.ai.cc.way != super::cc_setup::Way::Ask { self.ai.cc = Default::default(); } return };
        let mut open = true;
        let mut done: Option<bool> = None;
        egui::Window::new("AI chat set-up").fits(ctx, super::feel::title_id("AI chat set-up")).open(&mut open).collapsible(false).default_width(460.0).show(ctx, |ui| {
            ui.label("The AI chat sends your question and your design (its shapes, layers and sizes) to the AI service you choose. Its answer can change the design with BurnWorks's design tools; Ctrl+Z undoes each change.");
            ui.label(RichText::new("It can never start, frame or fire the laser, or move its head. You check the design and press Start yourself.").strong());
            ui.add_space(4.0);
            for (i, n) in ai_chat::PROVIDERS.iter().enumerate() {
                let p = i as u8 + 1;
                let tip = match p { 1 => "Claude, with your own key from the Anthropic Console (console.anthropic.com). Paid by use.", 2 => "Any service that speaks the OpenAI chat API: type its address, model name and key.", ai_chat::CLAUDE_CODE => "Your own Claude Code on this PC answers the chat, with the account you are signed in to there. No key.", _ => "A model running on this PC with Ollama (ollama.com): no key or account. Fetch a model that can use tools, such as llama3.1." };
                if ui.radio(d.provider == p, *n).on_hover_text(tip).clicked() && d.provider != p {
                    if d.model.is_empty() || d.model == ai_chat::default_model(d.provider) { d.model = ai_chat::default_model(p).into(); }
                    d.provider = p;
                    d.url.clear();
                }
            }
            if d.provider == ai_chat::CLAUDE_CODE {
                if let Some(c) = self.cc_setup_ui(ui, &mut d) { done = Some(c); }
                ui.weak("Claude Code reaches the design through Edit > Settings > AI agents, which this turns on. It can use BurnWorks's design tools and nothing else on this PC.");
            } else {
            egui::Grid::new("ai-setup").num_columns(2).show(ui, |ui| {
                ui.label("Model"); ui.add(egui::TextEdit::singleline(&mut d.model).hint_text("the model's name").desired_width(280.0)); ui.end_row();
                ui.label("Address"); ui.add(egui::TextEdit::singleline(&mut d.url).hint_text(ai_chat::default_url(d.provider)).desired_width(280.0)).on_hover_text("Leave empty for the usual address."); ui.end_row();
                if d.provider != 3 {
                    ui.label("Key");
                    ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(&mut d.key).password(!self.ai.show_key).hint_text("paste your key").desired_width(220.0)); ui.checkbox(&mut self.ai.show_key, "Show"); });
                    ui.end_row();
                }
            });
            ui.weak("The key is kept in BurnWorks's settings on this PC. Exported settings leave it out.");
            }
            let problem = d.ready().err();
            if let Some(p) = &problem { ui.colored_label(Color32::from_rgb(230, 150, 60), format!("Not ready: {p}.")); }
            ui.horizontal(|ui| {
                // Claude Code saves with its own buttons above.
                let cc = d.provider == ai_chat::CLAUDE_CODE;
                if !cc && ui.add_enabled(problem.is_none(), egui::Button::new("Save")).clicked() { done = Some(true); }
                if ui.button(if cc { "Close" } else { "Cancel" }).clicked() { done = Some(false); }
                if self.prefs.ai.provider != 0 && ui.button("Turn the AI chat off").on_hover_text("Forget the service, model and key.").clicked() { d = AiPrefs::default(); done = Some(true); }
            });
        });
        if done.is_some() || !open { self.ai.cc = Default::default(); }
        match done {
            Some(true) => { if d.provider == ai_chat::CLAUDE_CODE { self.prefs.mcp_on = true; self.ai.place.open = true; self.ai.save(); } self.prefs.ai = d; panels::save_json("settings.json", &self.prefs); }
            Some(false) => {}
            None => if open { self.ai.setup = Some(d); },
        }
    }
}
