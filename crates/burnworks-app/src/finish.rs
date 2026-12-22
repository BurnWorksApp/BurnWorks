//! Finishing touches: preferences files, hotkeys list, printing, support file, built-in guide, debug tools,
//! and Refresh Image.

use super::*;

pub const GUIDE: &[(&str, &str)] = &[
    ("Safety first", "BurnWorks never asks for more than 100% power, checks every job against your design before sending it, and shows a big STOP button whenever the laser runs. F9 always stops. A software STOP cannot help if the USB link or controller fails: keep the laser's own power switch or emergency stop in reach, wear the right glasses and never leave a job running alone."),
    ("Getting started", "Help > Getting Started walks through a first job step by step, and Show me points at each button on the screen. In short: connect the laser (Laser panel), draw or import, pick a colour (layer) at the bottom and set its speed and power in Cuts / Layers, then Preview, Frame and Start."),
    ("Layers", "Each colour is a layer with its own mode (Line, Fill, Outline fill, Picture), speed, power, passes and more. Layers burn in the order shown. T1 and T2 are tool layers for guides; they never burn. Untick Output to skip a layer, untick Show to hide it on screen."),
    ("Drawing and editing", "Left toolbar: Select, Draw Lines, shapes, Edit Nodes, Trim, Add Tabs, Text, Position Laser, Measure, Offset, Weld/Boolean, Arrays. Arrange menu and toolbar: group, flip, rotate, align, distribute, dock, move to the bed or the laser. Every change can be undone (Edit > Undo History)."),
    ("Text", "Edit Text (Ctrl+T): click to place text and type. The Text Options toolbar sets font, height, spacing, alignment, bold, italic, upper case, distort and welded. Variable Text fills in {serial}, {date}, {time} and {csv1}... from the Variable Text panel."),
    ("Pictures", "Import a photo, put it on a Picture layer and choose a picture mode (Jarvis is a good start). Adjust Image and Trace Image are in the Tools menu. Crop, mask and replace are there too. Tools > Picture Selection: the Magic Wand picks parts in a similar shade, the Lasso and Polygon Lasso part you draw round (Shift adds, Alt takes away, Esc clears); then erase it (white never burns), keep only it, invert it, or turn its edge into a cut line."),
    ("Job tools", "Preview shows the job move by move with a time estimate. The Start window shows the estimated time and when it will be done; while a job runs, the status bar, the window title and the box under STOP show how far it is, the time left and the finish time (pauses are not counted). After each finished job on the real laser, BurnWorks learns how long jobs really take and corrects future estimates. Material Test burns a grid of squares straight from its own window (presets for cutting and engraving, with Preview, Frame, Start and Save G-code there); Interval Test does the same for line spacing (fill interval); Focus Test makes a test design. The Material Library keeps settings that worked. Macros send your own commands through the safety gate."),
    ("Camera and Print and Cut", "Cameras / Overlays: import a photo of the bed, click four known points, and it appears under your design. Print and Cut lines a job up with two printed target marks."),
    ("Rotary and Z", "Rotary Setup (Laser Tools) for chuck or roller rotaries, with Test Roll. Device Settings switches on a motorised Z; each layer can then have its own Z height. Taper Warp is for cups that narrow."),
    ("Files", "Projects are .bcraft files (design, layers, pages, notes). Import SVG, DXF, PDF, HPGL, G-code (as shapes), project files (.lbrn, .lbrn2) and pictures; export SVG, DXF, PDF (true size, with pictures), PNG pictures (96 to 1000 DPI) and G-code. Bundles carry a design with its materials and macros."),
];

#[cfg(test)]
pub fn guide_text() -> String { GUIDE.iter().map(|(h, t)| format!("{h}\n{}\n{t}\n\n", "-".repeat(h.len()))).collect() }

/// The design as an SVG for printing: black lines only, or each layer in its colour.
pub fn print_svg(d: &Doc, keep_colours: bool, line_mm: f64, fit: bool) -> Vec<u8> { files::save_svg_with(d, |i| if keep_colours { let c = layer_color(i); (c.r(), c.g(), c.b()) } else { (0, 0, 0) }, line_mm, fit) }

impl App {
    fn data_dir(&self) -> Option<PathBuf> { crate::data_dir() }

    /// Writes a file to the temporary folder and opens it with its usual program (for printing and the guide).
    pub(super) fn open_temp(&mut self, name: &str, data: &[u8]) {
        let p = std::env::temp_dir().join(name);
        if let Err(e) = files::write(&p, data) { self.message = Some(e); return; }
        #[cfg(not(test))]
        if let Err(e) = std::process::Command::new("explorer.exe").arg(&p).spawn() { self.message = Some(format!("Could not open it: {e}")); }
    }

    pub(super) fn open_prefs_folder(&mut self) {
        let Some(d) = self.data_dir() else { return };
        let _ = std::fs::create_dir_all(&d);
        #[cfg(not(test))]
        let _ = std::process::Command::new("explorer.exe").arg(&d).spawn();
    }
    /// Settings, devices, positions, macros and materials, as one file.
    pub(super) fn prefs_bundle(&self) -> Vec<u8> {
        // The AI agents switch and secret key stay on this PC: a shared file must not carry the key.
        let settings = panels::Prefs { mcp_on: false, mcp_key: String::new(), ai: crate::ai_chat::AiPrefs { key: String::new(), ..self.prefs.ai.clone() }, ..self.prefs.clone() };
        serde_json::to_vec_pretty(&serde_json::json!({ "format": "BurnWorks preferences", "settings": settings, "devices": self.devices, "positions": self.positions, "macros": self.macros, "materials": self.library, "material_tests": self.an.saved.tests })).unwrap_or_default()
    }
    pub(super) fn load_prefs_bundle(&mut self, data: &[u8]) -> Result<(), String> {
        let v: serde_json::Value = serde_json::from_slice(data).map_err(|e| format!("That is not a preferences file ({e})."))?;
        if v["format"] != "BurnWorks preferences" { return Err("That is not a BurnWorks preferences file.".into()); }
        let p: panels::Prefs = serde_json::from_value(v["settings"].clone()).map_err(|e| e.to_string())?;
        if !p.valid() { return Err("The settings in that file are out of range.".into()); }
        let lib: Vec<panels::MatEntry> = serde_json::from_value(v["materials"].clone()).unwrap_or_default();
        for e in &lib { files::layer_from_json(e.layer.clone()).map_err(|x| format!("Material {} {} is unsafe: {x}", e.material, e.title))?; }
        // Someone else's file never turns AI agents on or sets their key: this PC's own choice is kept.
        // The AI chat set-up too: a file must never send this PC's key to another address.
        let p = panels::Prefs { mcp_on: self.prefs.mcp_on, mcp_port: self.prefs.mcp_port, mcp_key: self.prefs.mcp_key.clone(), ai: self.prefs.ai.clone(), ..p };
        self.prefs = p; self.apply_prefs();
        self.devices = serde_json::from_value(v["devices"].clone()).unwrap_or_default();
        self.positions = serde_json::from_value(v["positions"].clone()).unwrap_or_default();
        self.macros = serde_json::from_value(v["macros"].clone()).unwrap_or_default();
        self.library = lib;
        // A file from before the Material Analyzer has no tests: yours stay.
        if v["material_tests"].is_array() { self.an.replace(analyzer_ui::read_tests(&v["material_tests"])); }
        for (n, val) in [("settings.json", serde_json::to_value(&self.prefs)), ("devices.json", serde_json::to_value(&self.devices)), ("positions.json", serde_json::to_value(&self.positions)), ("macros.json", serde_json::to_value(&self.macros)), ("materials.json", serde_json::to_value(&self.library))] { if let Ok(v) = val { panels::save_json(n, &v); } }
        Ok(())
    }
    /// Load Prefs Backup: the settings as they were before the last change (kept automatically).
    pub(super) fn load_prefs_backup(&mut self) {
        let Some(f) = self.data_dir().map(|d| d.join("settings.json.bak")) else { return };
        match std::fs::read(&f).ok().and_then(|d| serde_json::from_slice::<panels::Prefs>(&d).ok()).filter(|p| p.valid()) {
            Some(p) => { self.prefs = p; self.apply_prefs(); panels::save_json("settings.json", &self.prefs); self.message = Some("The previous settings are back.".into()); }
            None => self.message = Some("There is no settings backup yet (one is made each time settings are saved).".into()),
        }
    }

    /// A plain text file to help find a problem: versions, settings, the design's size and the laser's messages.
    /// It is only saved where you choose; nothing is sent anywhere.
    pub(super) fn support_text(&self, s: &Snap) -> String {
        let mut t = format!("BurnWorks support data\nVersion {}\nWindows build, {} shapes on {} page(s), {} layers in use\n", env!("CARGO_PKG_VERSION"), self.ed.doc.objs.len(), self.ed.page_names().len(), { let mut v: Vec<usize> = self.ed.doc.objs.iter().map(|o| o.layer).collect(); v.sort(); v.dedup(); v.len() });
        t += &format!("Laser: {}\nController: {}\nDevice: {}\nSettings reported: {:?}\nState: {:?}\nRotary: {}  Z axis: {}  Air: {}\n\nLast laser messages:\n", if self.laser.is_none() { "not connected" } else if s.connected { "connected" } else { "connection lost" }, s.firmware, self.device_name, s.settings, s.state, self.rotary, self.use_z, if self.air_code == 0 { "pump switched by hand".to_string() } else { format!("M{}", self.air_code) });
        for l in s.log.iter().rev().take(200).rev() { t += l; t += "\n"; }
        t
    }

    /// Show Shape Points: every point of every shape, and each shape's box.
    pub(super) fn debug_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        if !self.debug_draw { return; }
        for o in self.ed.doc.objs.iter().take(2000) {
            let b = o.bounds();
            pa.rect_stroke(Rect::from_two_pos(to((b[0], b[1])), to((b[2], b[3]))), CornerRadius::ZERO, Stroke::new(0.5, Color32::from_rgb(255, 0, 255)), StrokeKind::Middle);
            for p in o.outlines().iter().flat_map(|p| p.pts.iter()).take(20000) { pa.circle_filled(to(*p), 1.5, Color32::YELLOW); }
        }
    }

    /// What switching the debug log on or off did, and where the file is.
    pub(super) fn debug_log_note(&self) -> String {
        let f = self.debug_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "(no file chosen)".into());
        if self.debug_log {
            format!("Debug log is ON.\n\nEvery laser message (including the ones since BurnWorks started) is being saved to:\n{f}\n\nThe title bar says [DEBUG LOG ON] while it runs.\nTo stop it: Help > Turn Off Debug Log.")
        } else {
            format!("Debug log is OFF. Everything recorded is in:\n{f}")
        }
    }

    /// Debug log: the laser's messages written to the file chosen when it was switched on.
    pub(super) fn debug_log(&mut self, s: &Snap) {
        if !self.debug_log || cfg!(test) { return; }
        let n = s.log.len();
        if n == self.logged { return; }
        if n < self.logged { self.logged = 0; }
        if let Some(p) = self.debug_path.clone() {
            use std::io::Write;
            if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                if self.logged == 0 { let (d, t) = crate::text::now_strings(); let _ = writeln!(h, "{d} {t} ===== Debug log on, BurnWorks {}, device {} =====", env!("CARGO_PKG_VERSION"), self.device_name); }
                for l in &s.log[self.logged..] { let (d, t) = crate::text::now_strings(); let _ = writeln!(h, "{d} {t} {l}"); } }
        }
        self.logged = n;
    }

    pub(super) fn finish_windows(&mut self, ctx: &egui::Context) {
        if self.win_stats {
            let mut open = true;
            let dt = ctx.input(|i| i.stable_dt).max(1e-4);
            let pts: usize = self.ed.doc.objs.iter().map(|o| { let mut n = 0; o.each_line(|p, _, _| n += p.len()); n }).sum();
            egui::Window::new("Performance").fits(ctx, super::feel::title_id("Performance")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.label(format!("Screen updates: {:.0} per second ({:.1} ms each)", 1.0 / dt, dt * 1000.0));
                ui.label(format!("Shapes: {}   Points: {pts}   Pages: {}", self.ed.doc.objs.len(), self.ed.page_names().len()));
                ui.label(format!("Undo steps kept: {}   Picture previews kept: {}", self.ed.undo_steps(), self.previews.len()));
            });
            if !open { self.win_stats = false; }
        }
        if self.win_guide { self.win_guide = false; self.open_help(None); self.help.tab = 1; }
        if self.win_keys { self.hotkey_window(ctx); }
    }

    /// Edit Hotkeys: pick a command, then press its new key. F9 (STOP) and Copy, Cut and Paste cannot be changed.
    fn hotkey_window(&mut self, ctx: &egui::Context) {
        let mut open = true;
        let mut keys = self.prefs.hotkeys.clone();
        let mut note: Option<String> = None;
        // Listening for a new key: take the next key press with its modifiers.
        if let (true, Some(a)) = (self.hk_listen, self.hk_sel) {
            let got = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Key { key, pressed: true, modifiers, .. } = e { Some((*key, *modifiers)) } else { None }));
            if let Some((k, m)) = got {
                self.hk_listen = false;
                if k == egui::Key::Escape { note = Some("Cancelled: the key was not changed.".into()); }
                else if let Some(t) = actions::key_text(m.command, m.alt, m.shift, k) {
                    if t == "F9" { note = Some("F9 is kept for STOP and cannot be used for anything else.".into()); }
                    else {
                        let taken: Vec<Act> = actions::ALL_ACTS.iter().copied().filter(|b| *b != a && actions::key(*b) == t).collect();
                        if let Some(b) = taken.iter().find(|b| actions::fixed_key(**b)) { note = Some(format!("{t} is kept for {} and cannot be moved.", actions::info(*b).0.trim_end_matches("..."))); }
                        else {
                            for b in &taken { keys.retain(|(id, _)| *id != actions::act_id(*b)); keys.push((actions::act_id(*b), String::new())); }
                            keys.retain(|(id, _)| *id != actions::act_id(a)); keys.push((actions::act_id(a), t.clone()));
                            note = Some(if taken.is_empty() { format!("{} is now {t}.", actions::info(a).0.trim_end_matches("...")) } else { format!("{} is now {t}. It was used by {}, which now has no key.", actions::info(a).0.trim_end_matches("..."), taken.iter().map(|b| actions::info(*b).0.trim_end_matches("...")).collect::<Vec<_>>().join(", ")) });
                        }
                    }
                } else { note = Some("That key cannot be a shortcut. Use a function key, or a key together with Ctrl or Alt (plain letters are for typing).".into()); }
            }
        }
        let mut reset_all = false;
        egui::Window::new("Edit Hotkeys").fits(ctx, super::feel::title_id("Edit Hotkeys")).open(&mut open).collapsible(false).default_width(520.0).show(ctx, |ui| {
            ui.label("Select a command, press Set new key, then press the key (with Ctrl, Alt or Shift if you like). Esc cancels.");
            ui.horizontal(|ui| { ui.label("Search"); ui.text_edit_singleline(&mut self.hk_search); ui.checkbox(&mut self.hk_only, "Only commands with a key"); });
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                egui::Grid::new("hk").striped(true).num_columns(2).show(ui, |ui| {
                    let q = self.hk_search.to_lowercase();
                    for &a in actions::ALL_ACTS {
                        let (n, _, st) = actions::info(a);
                        let k = actions::key(a);
                        if st == 99 || (self.hk_only && k.is_empty()) || (!q.is_empty() && !n.to_lowercase().contains(&q) && !k.to_lowercase().contains(&q)) { continue; }
                        if ui.selectable_label(self.hk_sel == Some(a), n.trim_end_matches("...")).clicked() { self.hk_sel = Some(a); self.hk_listen = false; }
                        ui.label(if k.is_empty() { "-".to_string() } else { k }); ui.end_row();
                    }
                });
            });
            ui.separator();
            if let Some(a) = self.hk_sel {
                let name = actions::info(a).0.trim_end_matches("...");
                ui.horizontal(|ui| {
                    ui.strong(name); ui.label(format!("Shortcut: {}", { let k = actions::key(a); if k.is_empty() { "none".into() } else { k } }));
                    if actions::fixed_key(a) { ui.weak("This key cannot be changed (STOP must always be F9; Copy, Cut and Paste follow Windows)."); return; }
                    if ui.button(if self.hk_listen { "Press the key now..." } else { "Set new key" }).clicked() { self.hk_listen = true; }
                    if ui.button("Clear").on_hover_text("This command gets no key").clicked() { keys.retain(|(id, _)| *id != actions::act_id(a)); keys.push((actions::act_id(a), String::new())); }
                    if ui.button("Default").on_hover_text("Put back BurnWorks's key for this command").clicked() { keys.retain(|(id, _)| *id != actions::act_id(a)); }
                });
            }
            if let Some(n) = &self.hk_note { ui.label(n); }
            ui.horizontal(|ui| {
                if ui.button("Reset All").on_hover_text("Put back every key as BurnWorks has it").clicked() { reset_all = true; }
                if ui.button("Export").on_hover_text("Save your keys to a file").clicked() { self.browse(Do::KeysExport, None); }
                if ui.button("Import").on_hover_text("Load keys saved with Export").clicked() { self.browse(Do::KeysImport, None); }
            });
        });
        if reset_all { keys.clear(); note = Some("All keys are back to BurnWorks's.".into()); }
        if let Some(n) = note { self.hk_note = Some(n); }
        if keys != self.prefs.hotkeys { self.prefs.hotkeys = keys; self.apply_prefs(); panels::save_json("settings.json", &self.prefs); }
        if !open { self.win_keys = false; self.hk_listen = false; }
    }

    /// Refresh Image: reloads the selected picture from the file it was imported from (remembered in the project),
    /// keeping its place, size per pixel and adjustments.
    pub(super) fn refresh_image(&mut self) {
        let Some(i) = self.one_picture() else { return };
        let Kind::Image { w, h, px, .. } = &self.ed.doc.objs[i].kind else { return };
        let key = pic_key(*w, *h, px);
        let Some(p) = self.ed.doc.pic_files.iter().find(|x| x.0 == key).map(|x| PathBuf::from(&x.1)) else {
            self.message = Some("BurnWorks does not know which file this picture came from (it was made in BurnWorks, cropped or masked, or added before files were remembered).\n\nHow to fix it: use Edit > Image options > Replace Image to pick the file.".into());
            return;
        };
        match files::read(&p).and_then(|d| files::picture(&d)) {
            Ok(k) => {
                if let Kind::Image { w, h, px, .. } = &k { let nk = pic_key(*w, *h, px); self.ed.doc.pic_files.retain(|x| x.0 != nk); self.ed.doc.pic_files.push((nk, p.display().to_string())); }
                self.ed.replace_picture(i, k, false);
            }
            Err(e) => self.message = Some(format!("Could not read {}: {e}\n\nHow to fix it: check the file is still there, or use Replace Image to pick it again.", p.display())),
        }
    }}
