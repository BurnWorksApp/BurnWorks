//! Auto-save: while a design has unsaved changes, a copy is written every few minutes (Settings) to
//! AppData\Roaming\BurnCraftv2\autosave.bcraft. Your own file is never touched. The copy is removed when BurnCraft
//! closes normally; if it is still there when BurnCraft starts, BurnCraft offers to open it.

use super::*;

pub fn path() -> Option<PathBuf> { std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("BurnCraftv2").join("autosave.bcraft")) }

impl App {
    /// Called every frame: writes the copy when it is due.
    pub(super) fn autosave_tick(&mut self) {
        let every = self.prefs.autosave_min;
        // Other pages count too: the page on screen may be empty while the others hold the work.
        let empty = self.ed.doc.objs.is_empty() && self.ed.doc.pages.iter().all(|p| p.objs.is_empty());
        if every == 0 || !self.ed.changed || empty || cfg!(test) { return; }
        if self.autosaved.elapsed() < std::time::Duration::from_secs(every as u64 * 60) { return; }
        self.autosaved = std::time::Instant::now();
        let (Some(p), Ok(data)) = (path(), files::save_project(&self.ed.doc)) else { return };
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let _ = files::write(&p, &data);
    }
    /// Normal close: the copy is not needed any more.
    pub(super) fn autosave_clear(&self) { if cfg!(test) { return; } if let Some(p) = path() { let _ = std::fs::remove_file(p); } }
    /// At start: a copy left behind means BurnCraft did not close normally last time.
    pub(super) fn autosave_check(&mut self) { if cfg!(test) { return; } self.recover = path().filter(|p| p.exists()); }

    pub(super) fn recover_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.recover.clone() else { return };
        let when = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| { let m = d.as_secs() / 60; if m < 1 { "just now".into() } else if m < 60 { format!("{m} minute(s) ago") } else if m < 48 * 60 { format!("{} hour(s) ago", m / 60) } else { format!("{} day(s) ago", m / 1440) } }).unwrap_or_default();
        let (mut open, mut delete, mut later) = (false, false, false);
        egui::Modal::new(egui::Id::unique("recover")).show(ctx, |ui| {
            ui.heading("Auto-saved design found");
            ui.label(format!("BurnCraft did not close normally last time. A copy of your design was auto-saved{}.", if when.is_empty() { String::new() } else { format!(" {when}") }));
            ui.label("Open it to carry on where you left off, then save it with File > Save As.");
            ui.horizontal(|ui| {
                open = ui.button("Open the copy").clicked();
                delete = ui.button("Delete the copy").clicked();
                later = ui.button("Not now").on_hover_text("Keep the copy; you will be asked again next time").clicked();
            });
        });
        if open {
            match files::read(&p).and_then(|d| files::load_project(&d)) {
                Ok(d) => { self.ed = Editor::default(); self.ed.doc = d; self.ed.forget_history(); self.ed.changed = true; self.file = None; }
                Err(e) => self.message = Some(format!("The auto-saved copy could not be opened: {e}\n\nHow to fix it: open your own saved file (File > Open) or its backup (.bak) instead. The copy is kept, so you can try again next time.")),
            }
            self.recover = None;
        }
        if delete { let _ = std::fs::remove_file(&p); self.recover = None; }
        if later { self.recover = None; }
    }
}
