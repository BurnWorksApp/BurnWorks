//! Release notes: what is new in each version, newest at the top. They come from CHANGELOG.md, built into the
//! program, so every release brings its own notes and the older ones move down the list. They open by
//! themselves the first time a new version starts, and any time from Help > Release Notes.

use super::*;

/// The notes of every version, built in from CHANGELOG.md.
const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// One version's notes: its heading ("0.47.0 (2026-12-15) - beta"), its number, and its lines.
pub struct Version { pub head: String, pub number: String, pub lines: Vec<String> }

/// Every version in the notes, newest first (as CHANGELOG.md lists them).
pub fn versions(text: &str) -> Vec<Version> {
    let mut out: Vec<Version> = vec![];
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            let number = h.split_whitespace().next().unwrap_or("").to_string();
            out.push(Version { head: h.trim().to_string(), number, lines: vec![] });
        } else if let Some(v) = out.last_mut() { v.lines.push(l.trim_end().to_string()); }
    }
    for v in &mut out { while v.lines.last().is_some_and(|l| l.trim().is_empty()) { v.lines.pop(); } while v.lines.first().is_some_and(|l| l.trim().is_empty()) { v.lines.remove(0); } }
    out
}

/// "0.46.0" as numbers, for comparing versions (anything unreadable counts as 0.0.0).
pub fn number(v: &str) -> [u32; 3] {
    let mut n = [0u32; 3];
    for (i, p) in v.trim().split('.').take(3).enumerate() { n[i] = p.trim_start_matches(|c: char| !c.is_ascii_digit()).chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0); }
    n
}

/// The Release Notes window's state.
#[derive(Default)]
pub struct Notes { pub open: bool, /// Versions newer than this are marked New (the version seen before this one).
    pub since: Option<String> }

impl App {
    /// At start: a new version opens its notes once (a first install of BurnWorks does not; it shows Getting
    /// Started instead). Returns true when the notes were opened.
    pub(super) fn notes_at_start(&mut self) -> bool {
        let now = VERSION.to_string();
        if self.prefs.notes_seen == now { return false; }
        let before = std::mem::replace(&mut self.prefs.notes_seen, now);
        panels::save_json("settings.json", &self.prefs);
        if before.is_empty() && !self.prefs.welcomed { return false; }
        self.notes = Notes { open: true, since: Some(before).filter(|b| !b.is_empty()) };
        true
    }

    /// Help > Release Notes, and the notes a new version shows once: every version, newest at the top, in a
    /// window that scrolls.
    pub(super) fn notes_window(&mut self, ctx: &egui::Context) {
        if !self.notes.open { return; }
        let mut open = true;
        let all = versions(CHANGELOG);
        let since = self.notes.since.as_deref().map(number);
        let title = match &self.notes.since { Some(_) => format!("What's new in BurnWorks {VERSION}"), None => "Release notes".to_string() };
        let size = ctx.content_rect().size();
        egui::Window::new(title).fits(ctx, egui::Id::unique("release notes")).id(egui::Id::unique("release notes")).open(&mut open).collapsible(false).resizable(true)
            .default_size([(size.x - 80.0).clamp(300.0, 720.0), (size.y - 140.0).clamp(240.0, 640.0)]).show(ctx, |ui| {
            ui.label("Every version's changes, the newest at the top. Help > Release Notes shows them again any time.");
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                for v in &all {
                    let new = since.is_some_and(|s| number(&v.number) > s);
                    ui.horizontal(|ui| {
                        ui.heading(&v.head);
                        if v.number == VERSION { ui.label(RichText::new("installed").color(ui.visuals().selection.bg_fill).strong()); }
                        else if new { ui.label(RichText::new("new").color(ui.visuals().warn_fg_color).strong()); }
                    });
                    for l in &v.lines { note_line(ui, l); }
                    ui.add_space(10.0);
                }
            });
            ui.separator();
            if ui.button("Close").clicked() { self.notes.open = false; }
        });
        if !open { self.notes.open = false; }
    }
}

/// One line of the notes: bullets indented as written, **bold** shown bold, `code` as plain text.
fn note_line(ui: &mut egui::Ui, l: &str) {
    if l.trim().is_empty() { ui.add_space(4.0); return; }
    let indent = l.len() - l.trim_start().len();
    let t = l.trim_start();
    let (bullet, t) = match t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) { Some(r) => (true, r), None => (false, t) };
    let t = t.replace('`', "");
    ui.horizontal_wrapped(|ui| {
        ui.add_space(indent as f32 * 6.0);
        if bullet { ui.label("\u{2022}"); }
        let mut job = egui::text::LayoutJob::default();
        let (normal, strong) = (ui.visuals().text_color(), ui.visuals().strong_text_color());
        let font = egui::TextStyle::Body.resolve(ui.style());
        for (i, part) in t.split("**").enumerate() {
            job.append(part, 0.0, egui::TextFormat { font_id: font.clone(), color: if i % 2 == 1 { strong } else { normal }, ..Default::default() });
        }
        job.wrap.max_width = ui.available_width();
        ui.label(job);
    });
}
