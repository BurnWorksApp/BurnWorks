//! Auto-save: while a design has unsaved changes, a copy is written every few minutes (Settings) to
//! AppData\Roaming\BurnWorks, one for each build plate. Your own file is never touched. The copies are removed when
//! BurnWorks closes normally; any still there when BurnWorks starts are offered, one at a time, and kept until you
//! open or delete them.

use super::*;

/// The copy of build plate `plate` made by the BurnWorks with process id `pid`.
fn copy_name(pid: u32, plate: u64) -> String { format!("autosave-{pid}-{plate}.bcraft") }
fn lock_name(pid: u32) -> String { format!("autosave-{pid}.lock") }
/// Who made a copy: None for one from an older version, or one put aside.
fn made_by(name: &str) -> Option<u32> { name.strip_prefix("autosave-")?.strip_suffix(".bcraft")?.split_once('-')?.0.parse().ok() }

/// The BurnWorks that made these copies is still open (another window of it): they are not left over.
fn still_open(dir: &FsPath, pid: u32) -> bool {
    std::fs::File::open(dir.join(lock_name(pid))).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Copies left by a BurnWorks that did not close normally, newest first. `me` is this one, which has made none yet:
/// a copy that happens to carry its number is put aside under another name.
fn left_over(dir: &FsPath, me: u32) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = vec![];
    for p in all.flatten().map(|e| e.path()) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if !name.starts_with("autosave") { continue; }
        if let Some(pid) = name.strip_prefix("autosave-").and_then(|n| n.strip_suffix(".lock")).and_then(|n| n.parse().ok()) { if pid != me && !still_open(dir, pid) { let _ = std::fs::remove_file(&p); } continue; }
        if !name.ends_with(".bcraft") { continue; }
        match made_by(&name) {
            Some(pid) if pid == me => { let to = (0..).map(|k| dir.join(format!("autosave-kept{k}.bcraft"))).find(|t| !t.exists()).expect("a free name"); if std::fs::rename(&p, &to).is_ok() { out.push(to); } }
            Some(pid) if still_open(dir, pid) => {}
            _ => out.push(p),
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    out
}

/// Writes a copy of every plate with unsaved shapes, and removes the copy of every other plate.
fn write_copies(dir: &FsPath, pid: u32, plates: &[(u64, &Editor, &Option<PathBuf>)]) {
    let _ = std::fs::create_dir_all(dir);
    let mut keep = vec![];
    for (id, ed, _) in plates {
        // Other pages count too: the page on screen may be empty while the others hold the work.
        let empty = ed.doc.objs.is_empty() && ed.doc.pages.iter().all(|p| p.objs.is_empty());
        if !ed.changed || empty { continue; }
        keep.push(copy_name(pid, *id));
        if let Ok(data) = files::save_project(&ed.doc) { let _ = files::write(&dir.join(copy_name(pid, *id)), &data); }
    }
    remove_copies(dir, pid, &keep);
}
/// Removes this BurnWorks' own copies (and their .bak files) except `keep`.
fn remove_copies(dir: &FsPath, pid: u32, keep: &[String]) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    for p in all.flatten().map(|e| e.path()) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let base = name.strip_suffix(".bak").unwrap_or(&name);
        let base = if base.ends_with(".bcraft") { base.to_string() } else { format!("{base}.bcraft") };
        if name.starts_with(&format!("autosave-{pid}-")) && !keep.contains(&base) { let _ = std::fs::remove_file(p); }
    }
}

impl App {
    /// Called every frame: writes the copies when they are due.
    pub(super) fn autosave_tick(&mut self) {
        let every = self.prefs.autosave_min;
        if every == 0 || cfg!(test) || self.autosaved.elapsed() < std::time::Duration::from_secs(every as u64 * 60) || !self.all_plates().iter().any(|p| p.1.changed) { return; }
        self.autosave_now();
    }
    fn autosave_now(&mut self) {
        self.autosaved = std::time::Instant::now();
        if let Some(d) = crate::data_dir() { write_copies(&d, std::process::id(), &self.all_plates()); }
    }
    /// Normal close: the copies are not needed any more. Ones from before that are still waiting are kept.
    pub(super) fn autosave_clear(&mut self) {
        if cfg!(test) { return; }
        let Some(d) = crate::data_dir() else { return };
        remove_copies(&d, std::process::id(), &[]);
        if self.auto_lock.take().is_some() { let _ = std::fs::remove_file(d.join(lock_name(std::process::id()))); }
    }
    /// At start: copies left behind mean BurnWorks did not close normally last time.
    pub(super) fn autosave_check(&mut self) {
        if cfg!(test) { return; }
        let Some(d) = crate::data_dir() else { return };
        self.recover = left_over(&d, std::process::id());
        let _ = std::fs::create_dir_all(&d);
        self.auto_lock = std::fs::File::create(d.join(lock_name(std::process::id()))).ok().filter(|f| f.try_lock().is_ok());
    }

    pub(super) fn recover_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.recover.first().cloned() else { return };
        let when = std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| { let m = d.as_secs() / 60; if m < 1 { "just now".into() } else if m < 60 { format!("{m} minute(s) ago") } else if m < 48 * 60 { format!("{} hour(s) ago", m / 60) } else { format!("{} day(s) ago", m / (24 * 60)) } }).unwrap_or_default();
        let (mut open, mut delete, mut later) = (false, false, false);
        egui::Modal::new(egui::Id::unique("recover")).show(ctx, |ui| {
            ui.heading("Auto-saved design found");
            ui.label(format!("BurnWorks did not close normally last time. A copy of your design was auto-saved{}.", if when.is_empty() { String::new() } else { format!(" {when}") }));
            if self.recover.len() > 1 { ui.label(format!("There are {} copies. Each opens on a build plate of its own.", self.recover.len())); }
            ui.label("Open it to carry on where you left off, then save it with File > Save As.");
            ui.horizontal(|ui| {
                open = ui.button("Open the copy").clicked();
                delete = ui.button("Delete the copy").clicked();
                later = ui.button("Not now").on_hover_text("Keep the copy; you will be asked again next time").clicked();
            });
        });
        if open {
            match files::read(&p).and_then(|d| files::load_project(&d)) {
                Ok(d) => {
                    if !self.plate_blank() { self.new_plate(); }
                    self.ed = Editor::default(); self.ed.doc = d; self.ed.forget_history(); self.ed.changed = true; self.file = None; self.fitted = false;
                    // It is unsaved work of this BurnWorks now: the old copy goes only once a new one is written.
                    self.autosave_now();
                    let mine = crate::data_dir().map(|d| d.join(copy_name(std::process::id(), self.plates.id)));
                    if mine.is_some_and(|m| m.exists()) { let _ = std::fs::remove_file(&p); }
                }
                Err(e) => self.message = Some(format!("The auto-saved copy could not be opened: {e}\n\nHow to fix it: open your own saved file (File > Open) or its backup (.bak) instead. The copy is kept, so you can try again next time.")),
            }
        }
        if delete { let _ = std::fs::remove_file(&p); }
        if later { self.recover.clear(); }
        if open || delete { self.recover.remove(0); }
    }
}
