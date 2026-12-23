//! Windows' own Open and Save windows (the same ones File Explorer and other programs use), for every file
//! BurnWorks opens or saves.
//!
//! The Windows window runs on its own thread, so BurnWorks keeps drawing while it is open: the laser's progress
//! stays up to date and STOP keeps working. Until it closes, BurnWorks shows a note saying where to finish.

use super::*;
use std::sync::mpsc::TryRecvError;

/// A Windows file window that is open now.
pub struct Native { what: Do, then: Option<After>, rx: Receiver<Option<PathBuf>> }

/// Before a laser file is saved: the 100% power number, asked in BurnWorks first (Windows' window has no room for it).
pub struct PowerAsk { what: Do, then: Option<After>, name: String }

/// The kinds of file each window lists, as named in the Windows window's file type box.
fn kind_name(what: Do) -> &'static str {
    match what {
        Do::Open => "Projects (.bcraft, .lbrn, .lbrn2)",
        Do::Save | Do::ListAdd => "BurnWorks project",
        Do::Import => "Drawings and pictures",
        Do::ToolPhoto | Do::ToolEmpty | Do::CamPhoto | Do::Replace | Do::ReplaceFit | Do::TraceFolder => "Pictures",
        Do::Svg => "SVG drawing",
        Do::Model3d => "3D model (STL)",
        Do::Dxf => "DXF drawing",
        Do::Pdf => "PDF document",
        Do::Gcode | Do::MtGcode | Do::ItGcode | Do::RunGcode => "Laser file (G-code)",
        Do::QueueAdd => "Project or laser file (.bcraft, G-code)",
        Do::Png | Do::CamSave | Do::PngDesign => "PNG picture",
        Do::Csv => "Spreadsheet (CSV)",
        Do::Support | Do::DebugLog => "Text file",
        _ => "BurnWorks file",
    }
}

impl App {
    /// Opens Windows' file window for `what`. Laser files ask for the 100% power number first.
    pub(super) fn native_browse(&mut self, what: Do, then: Option<After>, name: String) {
        if matches!(what, Do::Gcode | Do::MtGcode | Do::ItGcode) { self.power_ask = Some(PowerAsk { what, then, name }); return; }
        self.native_start(what, then, name);
    }

    fn native_start(&mut self, what: Do, then: Option<After>, name: String) {
        let (tx, rx) = channel();
        let dir = if what == Do::DebugLog { self.debug_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_else(home) } else { self.dir.clone() };
        let (dir, saving, title, kind) = (dir,is_saving(what), title(what).to_string(), kind_name(what));
        let want: Vec<String> = exts(what).iter().map(|s| s.to_string()).collect();
        // The window is made on its own thread: nothing about it is shared with this one but the answer.
        let started = std::thread::Builder::new().name("file window".into()).spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(&title).add_filter(kind, &want).add_filter("All files", &["*"]);
            if dir.is_dir() { d = d.set_directory(&dir); }
            let r = if saving { d.set_file_name(&name).save_file() } else { d.pick_file() };
            let _ = tx.send(r);
        });
        match started {
            Ok(_) => self.native = Some(Native { what, then, rx }),
            Err(e) => self.message = Some(format!("Windows' file window could not be opened ({e}).\n\nHow to fix it: try again. If it keeps happening, restart BurnWorks.")),
        }
    }

    /// Each frame: the 100% question for laser files, the note while Windows' window is open, and what was chosen.
    pub(super) fn native_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if let Some(a) = self.power_ask.take() {
            let (mut keep, mut go) = (true, false);
            egui::Modal::new(egui::Id::unique("power-ask")).show(ctx, |ui| {
                ui.heading(title(a.what));
                ui.label("Your laser's number for 100% power (its $30 setting). A wrong number makes the job burn too hot or too weak.");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.s100).range(0.0..=100000.0).prefix("100% = S"));
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.s100 > 0.0, egui::Button::new("Choose where to save…")).clicked() { go = true; }
                    if ui.button("Cancel").clicked() { keep = false; }
                });
            });
            if go { self.native_start(a.what, a.then, a.name); } else if keep { self.power_ask = Some(a); }
        }
        let Some(n) = self.native.take() else { return };
        match n.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                egui::Modal::new(egui::Id::unique("native-wait")).show(ctx, |ui| {
                    ui.label(RichText::new(title(n.what)).strong());
                    ui.label("Choose the file in the Windows window. If you cannot see it, look for it on the taskbar or press Alt+Tab.");
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                self.native = Some(n);
            }
            Ok(Some(p)) => self.native_chosen(n.what, n.then, p, s),
            Ok(None) | Err(TryRecvError::Disconnected) => {} // cancelled
        }
    }

    /// A file was chosen in Windows' window: remember the folder, add the right ending when saving, and do it.
    pub(super) fn native_chosen(&mut self, what: Do, then: Option<After>, mut p: PathBuf, s: &Snap) {
        if let Some(d) = p.parent() { self.dir = d.to_path_buf(); }
        let ext = save_ext(what);
        if is_saving(what) && !ext.is_empty() && !p.to_string_lossy().to_ascii_lowercase().ends_with(ext) {
            let mut n = p.file_name().map(|f| f.to_os_string()).unwrap_or_default();
            n.push(ext);
            p.set_file_name(n);
        }
        if let Err(e) = self.do_file(what, &p, then, s) { self.message = Some(e); }
    }
}
