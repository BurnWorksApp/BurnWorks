//! Build plate tabs: several projects open at once, each on its own plate with its own file, layers, undo and view,
//! so the next job can be set up while another one burns. Connection, laser position and machine settings are shared.
//!
//! A running job is a frozen copy inside the laser thread, so nothing on any plate can change it. `JobOn` remembers
//! which plate and page it came from, for the mark on its tab, the plate tick and the job log.

use super::*;

/// A plate that is not on screen.
pub struct Plate { id: u64, pub ed: Editor, pub file: Option<PathBuf>, center: Pt, zoom: f32, fitted: bool, layer: usize, only_sel: bool, material: f64, pc_mode: usize, pc_design: [Option<Pt>; 2], pc_laser: [Option<Pt>; 2] }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Want { Go(usize), New, Close(usize) }

/// Where the burning job came from, noted at START BURNING.
#[derive(Clone, Debug, PartialEq)]
pub struct JobOn {
    /// The plate and page, unless it came from the job queue, a test window or a G-code file.
    pub from: Option<(u64, usize, String)>,
    pub name: String,
    pub layers: String,
}

pub struct Plates {
    /// The other plates, in the order of their tabs; the one on screen sits between them at `at`.
    pub others: Vec<Plate>,
    pub at: usize,
    pub id: u64,
    next: u64,
    /// Asked for this frame; done at the start of the next, before anything is drawn.
    pub want: Option<Want>,
    pub job: Option<JobOn>,
}
impl Default for Plates { fn default() -> Self { Plates { others: vec![], at: 0, id: 1, next: 2, want: None, job: None } } }

fn has_shapes(ed: &Editor) -> bool { !ed.doc.objs.is_empty() || ed.doc.pages.iter().any(|p| !p.objs.is_empty()) }
fn plate_name(file: &Option<PathBuf>, id: u64) -> String {
    file.as_ref().and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| if id == 1 { "Untitled".into() } else { format!("Untitled {id}") })
}

impl App {
    pub fn plate_count(&self) -> usize { self.plates.others.len() + 1 }
    /// The file name of the design on screen, or the name on its tab while it has none.
    pub(super) fn here_name(&self) -> String { self.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| plate_name(&None, self.plates.id)) }
    /// Nothing on this plate would be lost by putting a project on it.
    pub(super) fn plate_blank(&self) -> bool { !self.ed.changed && self.file.is_none() && !has_shapes(&self.ed) }

    /// Every plate in tab order: id, design and file.
    pub(super) fn all_plates(&self) -> Vec<(u64, &Editor, &Option<PathBuf>)> {
        let mut v: Vec<_> = self.plates.others.iter().map(|p| (p.id, &p.ed, &p.file)).collect();
        v.insert(self.plates.at.min(v.len()), (self.plates.id, &self.ed, &self.file));
        v
    }

    /// Why the plate on screen must stay for now.
    pub(super) fn plate_stays(&self) -> Option<&'static str> {
        if self.ready.is_some() || self.working.is_some() || self.run_g.is_some() { return Some("A job is waiting to be started. Start it or cancel it first."); }
        if self.browser.is_some() || self.file_window_open() || self.ask.is_some() { return Some("Finish with the open file window first."); }
        if self.ai.busy() { return Some("The AI chat is working on this design. Wait for it, or press Stop in the chat."); }
        None
    }

    /// Puts `p` on screen and gives back the plate that was there.
    fn swap_plate(&mut self, p: Plate) -> Plate {
        let mut was = p;
        was.ed.take_clip(&mut self.ed); // what was copied can be pasted on another plate
        use std::mem::swap;
        swap(&mut was.id, &mut self.plates.id);
        swap(&mut was.ed, &mut self.ed);
        swap(&mut was.file, &mut self.file);
        swap(&mut was.center, &mut self.center);
        swap(&mut was.zoom, &mut self.zoom);
        swap(&mut was.fitted, &mut self.fitted);
        swap(&mut was.layer, &mut self.layer);
        swap(&mut was.only_sel, &mut self.only_sel);
        swap(&mut was.material, &mut self.material);
        swap(&mut was.pc_mode, &mut self.pc_mode);
        swap(&mut was.pc_design, &mut self.pc_design);
        swap(&mut was.pc_laser, &mut self.pc_laser);
        self.leave_tools();
        was
    }

    /// Half-finished drawing, and windows about a shape of the plate that has gone.
    fn leave_tools(&mut self) {
        self.tool = Tool::Select;
        (self.drag, self.kept) = (None, false);
        self.pen.clear(); self.two.clear(); self.tangents.clear(); self.fill_cache.clear(); self.center_pts.clear();
        (self.edit_layer, self.adj_win, self.trace_win, self.trace_prev, self.text_win) = (None, None, None, None, None);
        (self.adj_kept, self.text_kept, self.node_drag, self.win_center, self.pc_win) = (false, false, false, false, false);
        (self.node_sel, self.measure, self.measure_pick, self.bend, self.turn_pivot, self.bool_cache) = (None, None, None, None, None, None);
        (self.preview, self.preview_rx, self.tool_win, self.checkup, self.rpress, self.frame_again) = (None, None, None, None, None, None);
        self.trace_ui = Default::default(); self.cut = Default::default(); self.picsel = Default::default(); self.sk = Default::default(); self.export = Default::default();
        self.tray.cut_drag = None; self.tray.cuts = None; self.tray.plate_plan = None; (self.tray.slots, self.tray.slot_tool, self.tray.slot_drag) = (None, false, None);
    }

    pub(super) fn go_plate(&mut self, k: usize) {
        if k == self.plates.at || k >= self.plate_count() { return; }
        let p = self.plates.others.remove(if k > self.plates.at { k - 1 } else { k });
        let was = self.swap_plate(p);
        let at = self.plates.at;
        self.plates.others.insert(if k < at { at - 1 } else { at }, was);
        self.plates.at = k;
    }

    /// An empty plate after the last one, with your layer defaults; the material thickness comes along.
    pub(super) fn new_plate(&mut self) {
        let id = self.plates.next;
        self.plates.next += 1;
        let p = Plate { id, ed: Editor::default(), file: None, center: self.center, zoom: self.zoom, fitted: false, layer: 0, only_sel: self.prefs.cut_selected, material: self.material, pc_mode: 0, pc_design: [None; 2], pc_laser: [None; 2] };
        self.plates.others.push(p);
        self.go_plate(self.plate_count() - 1);
        self.apply_layer_defaults();
    }

    /// Takes the plate on screen away; unsaved work has been asked about by now. The last one is emptied instead.
    pub(super) fn drop_plate(&mut self) {
        if self.plates.others.is_empty() { self.go(After::New); return; }
        let at = self.plates.at;
        self.go_plate(if at == 0 { 1 } else { at - 1 });
        self.plates.others.remove(if at == 0 { 0 } else { at - 1 });
        if at == 0 { self.plates.at = 0; }
    }

    /// Before closing BurnWorks: shows the next plate with unsaved work, so it can be asked about.
    pub(super) fn show_unsaved(&mut self) -> bool {
        if self.ed.changed { return true; }
        let Some(k) = self.all_plates().iter().position(|p| p.1.changed) else { return false };
        self.go_plate(k);
        true
    }

    /// What was asked for last frame.
    pub(super) fn plates_step(&mut self) {
        let Some(w) = self.plates.want.take() else { return };
        if let Some(why) = self.plate_stays() { self.message = Some(why.into()); return; }
        match w {
            Want::Go(k) => self.go_plate(k),
            Want::New => self.new_plate(),
            Want::Close(k) => { self.go_plate(k); self.leave(After::ClosePlate); }
        }
    }

    /// The tabs above the design (drawn into a row that wraps).
    pub(super) fn plate_tabs(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let stays = self.plate_stays();
        let run = self.job_progress(s).map(|p| if p.paused { "paused".to_string() } else { format!("{:.0}%", p.fraction * 100.0) }).or(s.job.map(|_| "burning".into()));
        let on = self.plates.job.as_ref().and_then(|j| j.from.as_ref()).map(|f| f.0);
        let tabs: Vec<(String, String, bool)> = self.all_plates().into_iter().map(|(id, ed, file)| {
            let burning = run.as_ref().filter(|_| on == Some(id));
            let name: String = plate_name(file, id);
            let short: String = if name.chars().count() > 28 { name.chars().take(27).chain(['…']).collect() } else { name.clone() };
            let tip = match (burning, file) { (Some(_), _) => format!("{name}\nBurning now, from a copy: changes you make here do not reach this burn."), (_, Some(f)) => f.display().to_string(), _ => "Not saved yet".into() };
            (format!("{short}{}{}", if ed.changed { " *" } else { "" }, burning.map(|r| format!("  ● {r}")).unwrap_or_default()), tip, burning.is_some())
        }).collect();
        let many = tabs.len() > 1;
        ui.weak("Build plates").on_hover_text("Each tab is its own project. Set one up while another burns: a running burn never changes.");
        let can = stays.is_none();
        for (k, (text, tip, burning)) in tabs.iter().enumerate() {
            let mut t = RichText::new(text);
            if *burning { t = t.color(Color32::from_rgb(255, 150, 40)); }
            let r = ui.add_enabled(can, egui::Button::selectable(k == self.plates.at, t)).on_hover_text(tip).on_disabled_hover_text(stays.unwrap_or(""));
            if r.clicked() && k != self.plates.at { self.plates.want = Some(Want::Go(k)); }
            if many && ui.add_enabled(can, egui::Button::new("x").small()).on_hover_text("Close this build plate (asks first if it has unsaved changes)").clicked() { self.plates.want = Some(Want::Close(k)); }
        }
        if ui.add_enabled(can, egui::Button::new("+").small()).on_hover_text("New build plate: set up another project, also while one is burning. File > Open then opens a project on it.").on_disabled_hover_text(stays.unwrap_or("")).clicked() { self.plates.want = Some(Want::New); }
    }
    /// What is on screen, as a job.
    pub(super) fn job_here(&self) -> JobOn {
        let d = &self.ed.doc;
        let layers: Vec<String> = d.layers.iter().enumerate().filter(|(i, l)| l.output && d.objs.iter().any(|o| o.layer == *i)).map(|(i, l)| format!("{i:02} {} {:.0}% {:.0} mm/min x{}", mode_name(l.mode), l.power.percent(), l.speed, l.passes)).collect();
        JobOn { from: Some((self.plates.id, d.page, d.pages.get(d.page).map(|p| p.name.clone()).unwrap_or_default())), name: self.here_name(), layers: layers.join("; ") }
    }
    /// START BURNING was pressed: remembers what is burning. A test or queued job is not from the design on screen.
    pub(super) fn note_job(&mut self) {
        self.plates.job = Some(match &self.ready_info {
            Some(info) => JobOn { from: None, name: self.queue.heading().unwrap_or_else(|| "Test job".into()), layers: info.iter().map(|l| l.trim()).collect::<Vec<_>>().join("; ") },
            None => self.job_here(),
        });
    }

    /// After a job ends normally on a plate page (Split onto Plates), that page is ticked as cut, wherever it is now.
    pub(super) fn tick_plate(&mut self, job: &JobOn) {
        let Some((id, page, name)) = &job.from else { return };
        let ed = if *id == self.plates.id { Some(&mut self.ed) } else { self.plates.others.iter_mut().find(|p| p.id == *id).map(|p| &mut p.ed) };
        let Some(ed) = ed else { return };
        if !(name.starts_with("Plate ") || name.starts_with(split_plates::STRIPS) || name.starts_with(split_plates::KEYS)) || name.ends_with(" ✓ cut") { return; }
        let k = if ed.doc.pages.get(*page).is_some_and(|p| p.name == *name) { Some(*page) } else { ed.doc.pages.iter().position(|p| p.name == *name) };
        if let Some(k) = k { ed.doc.pages[k].name.push_str(" ✓ cut"); ed.changed = true; }
    }
}
