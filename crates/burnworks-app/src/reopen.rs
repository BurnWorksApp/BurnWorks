//! The projects that were open when BurnWorks closed come back in their tabs when it starts (Settings > Projects).
//!
//! Only saved projects are listed, by file. Unsaved work is asked about at closing, or auto-saved and offered after a
//! crash (autosave.rs). Only the first BurnWorks window reads and writes the list: a second one starts empty.

use super::*;
use serde::{Deserialize, Serialize};

const FILE: &str = "open-plates.json";
const LOCK: &str = "open-plates.lock";
/// The list is written again only after this long, so a project that makes BurnWorks crash is not opened every time.
const SETTLE: std::time::Duration = std::time::Duration::from_secs(5);

/// The files in tab order, and which of them was on screen.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
struct Open { files: Vec<PathBuf>, at: usize }

/// Set only in the BurnWorks window that keeps the list.
pub struct Reopen { _lock: std::fs::File, saved: Option<Open>, since: std::time::Instant }

fn same_file(a: &FsPath, b: &FsPath) -> bool { a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y) }

impl App {
    /// At start, before any file BurnWorks was asked to open.
    pub fn reopen_plates(&mut self) {
        let Some(d) = crate::data_dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        let Some(lock) = std::fs::File::create(d.join(LOCK)).ok().filter(|f| f.try_lock().is_ok()) else { return };
        self.reopen = Some(Reopen { _lock: lock, saved: None, since: std::time::Instant::now() });
        if !self.prefs.reopen_projects { return; }
        let last: Open = panels::load_json(FILE);
        // Off the list while they open: see SETTLE.
        let _ = std::fs::remove_file(d.join(FILE));
        let (mut show, mut failed, mut opened) = (0, vec![], 0);
        for (k, p) in last.files.iter().enumerate() {
            match files::read(p).and_then(|d| files::load_project(&d)) {
                Ok(doc) => {
                    if !self.plate_blank() { self.new_plate(); }
                    self.ed = Editor::default(); self.ed.doc = doc; self.ed.forget_history(); self.file = Some(p.clone());
                    if k <= last.at { show = self.plates.at; }
                    opened += 1;
                }
                Err(e) => failed.push(format!("{}: {e}", p.display())),
            }
        }
        if opened > 0 { self.go_plate(show); }
        if !failed.is_empty() {
            self.message = Some(format!("These projects were open last time but could not be opened again:\n{}\n\nHow to fix it: if a file was moved, or is on a drive that is not connected, find it and use File > Open.", failed.join("\n")));
        }
    }

    /// Files BurnWorks was started with (double-clicked, or on the command line): shown on top of the projects that
    /// came back, never in place of them. Pictures and drawings given together share one build plate.
    pub fn open_given(&mut self, given: &[PathBuf]) {
        for (k, p) in given.iter().enumerate() {
            let project = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bcraft"));
            if project {
                if let Some(at) = self.all_plates().iter().position(|x| x.2.as_ref().is_some_and(|f| same_file(f, p))) { self.go_plate(at); continue; }
            }
            let added = (project || k == 0) && !self.plate_blank();
            if added { self.new_plate(); }
            if let Err(e) = self.do_file(if project { Do::Open } else { Do::Import }, p, None, &Snap::default()) {
                if added && self.plate_blank() { self.drop_plate(); }
                self.message = Some(match self.message.take() { Some(m) => format!("{m}\n\n{e}"), None => e });
            }
        }
    }

    /// Every frame: writes the list when it has changed.
    pub(super) fn keep_plates(&mut self) {
        if self.reopen.as_ref().is_some_and(|r| r.since.elapsed() >= SETTLE) { self.keep_plates_now(); }
    }
    /// Also when BurnWorks closes, as the last save may have named a new file.
    pub(super) fn keep_plates_now(&mut self) {
        if self.reopen.is_none() { return; }
        let here = self.plates.at;
        let mut now = Open::default();
        for (k, (_, _, file)) in self.all_plates().into_iter().enumerate() {
            let Some(f) = file else { continue };
            if k <= here { now.at = now.files.len(); }
            now.files.push(std::path::absolute(f).unwrap_or_else(|_| f.clone()));
        }
        let Some(r) = &mut self.reopen else { return };
        if r.saved.as_ref() != Some(&now) { panels::save_json(FILE, &now); r.saved = Some(now); }
    }
}
