//! Material Library, Macros and Variable Text panels, the Settings window, and the files they keep.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct MatEntry { pub material: String, pub thickness: f64, pub title: String, pub layer: serde_json::Value }
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Macro { pub name: String, pub lines: String }
/// Preferences remembered between sessions (Edit > Settings).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub jog: f64, pub jog_speed: f64, pub zjog: (f64, f64), pub tab_size: f64, pub filled: bool, pub inner_first: bool, pub reduce_travel: bool, pub text_height: f64, pub text_font: String,
    /// Rulers along the canvas, numbered every `ruler_step` mm (0: automatic). Fewer numbers are shown when zoomed out.
    pub rulers: bool, pub ruler_step: f64,
    /// The grid, `grid_step` mm apart (0: automatic). Fewer lines are drawn when zoomed out.
    pub grid: bool, pub grid_step: f64,
    /// Lines across the canvas through the mouse pointer.
    pub guide: bool,
    /// New points and moves land on the grid. Off unless chosen.
    pub snap: bool,
    /// Getting Started has been shown once (it opens by itself the first time).
    pub welcomed: bool,
    /// Speeds shown in mm/s instead of mm/min (display only).
    pub speed_per_sec: bool,
    /// Lengths shown in inches (stored and sent in mm).
    pub inches: bool,
    /// Arrow-key moves of the selection: Ctrl+Arrow, Arrow, Shift+Arrow (mm).
    pub move_small: f64, pub move_step: f64, pub move_big: f64,
    /// Mouse wheel zooms the other way.
    pub invert_wheel: bool,
    /// Starting state of Cut Selected Graphics and Use Selection Origin (Laser panel).
    pub cut_selected: bool, pub use_sel_origin: bool,
    /// 0 dark, 1 light.
    pub theme: u8,
    /// Go back to the Select tool after drawing one shape (off: keep drawing).
    pub select_after_draw: bool,
    /// A small cross at the middle of the bed.
    pub center_cross: bool,
    /// Faint lines where a design too big for the bed will be split.
    pub split_guides: bool,
    /// Send Home once after connecting (Device Settings).
    pub auto_home: bool,
    /// Your own Start-window checklist items (Device Settings).
    pub checklist: Vec<String>,
    /// The device to use when BurnWorks starts (Devices > Make Default).
    pub default_device: String,
    /// Import: select the imported shapes, group them, place them in the middle of the view (else the bed).
    pub select_imported: bool, pub group_imported: bool, pub center_imported: bool,
    /// Import: look the drawing over for problems (lines burned twice, gaps and so on) and show what was found.
    pub checkup_after_import: bool,
    /// Import: how a project layer that fills and then outlines comes in. 0: ask, 1: with an outline sub-layer,
    /// 2: on two layers (see `project_import::Both`).
    pub fill_line_import: u8,
    /// View: pictures on Image layers drawn as the dots they will burn (off: as smooth shades, which is easier to
    /// look at; the burn is the same either way).
    pub pic_dots: bool,
    /// Align lines shapes up with the shape (or group) clicked last, which stays put; off: with the whole selection.
    pub align_to_last: bool,
    /// Your own shortcuts: (command, key); an empty key means none.
    pub hotkeys: Vec<(String, String)>,
    /// Framing repeats until stopped.
    pub frame_loop: bool,
    /// How fast the head goes round the frame (mm/min).
    pub frame_speed: f64,
    /// The framing power, remembered only when it is 0.5% or less (higher is used this session only).
    pub frame_power: f64,
    /// The tune played when a job finishes (Start window tick box): 0 to 9 built in, 10 your own; and your own tune's notes.
    pub tune: usize, pub tune_own: String,
    /// Save Job Log; page tabs above the design; grid line strength (1 low, 2 medium, 3 high).
    pub job_log: bool, pub page_tabs: bool, pub grid_contrast: u8,
    /// Minutes between auto-saved copies (0: off).
    pub autosave_min: u32,
    /// Open the projects from last time when BurnWorks starts.
    pub reopen_projects: bool,
    /// Import: SVG size without units (0 auto-detect, 1 96 DPI, 2 72 DPI); DXF unit (mm) when the file does not say; trust the unit a DXF names.
    pub svg_dpi: u8, pub dxf_unit: f64, pub dxf_auto: bool,
    /// Snap to Objects: points snap to nearby corners, line ends and shape centres.
    pub snap_objects: bool,
    /// Line angle: the line tool shows the direction of the next line (0 up, 90 right); Shift 5 degree steps, Ctrl 10.
    pub line_angle: bool,
    /// Line length: the line tool shows the length of the line being drawn beside its middle.
    pub line_length: bool,
    /// The bed size typed in Settings (0: the size the laser reports).
    pub bed_w: f64,
    pub bed_h: f64,
    /// The version whose release notes were last shown (a newer one shows its notes once).
    pub notes_seen: String,
    /// A tip when BurnWorks starts.
    pub tips: bool,
    /// Next-step hints for a first job (Help > Show Next-Step Hints): off, and which steps were done (bits, see coach.rs).
    pub coach_off: bool, pub coach_seen: u32,
    /// Look for a new version on GitHub when BurnWorks starts (needs the internet; quietly does nothing without it),
    /// and a version the user chose to skip.
    pub update_check: bool, pub update_skip: String,
    /// The IP address of a network (Ruida) laser, kept for next time.
    pub ruida_ip: String,
    /// The K40's bed size in mm (width, depth): a K40 does not report it.
    pub k40_bed: [f64; 2],
    /// The galvo laser's lens, source and corrections (a galvo board does not report them).
    pub galvo: crate::ui::GalvoPrefs,
    /// AI agents (local MCP server): on (off unless chosen), its port on this PC, and its secret key.
    pub mcp_on: bool, pub mcp_port: u16, pub mcp_key: String,
    /// The AI chat bar: the service, model and the user's own key (kept on this PC: never in exported settings).
    pub ai: crate::ai_chat::AiPrefs,
    /// New designs and each start of BurnWorks use the Make Default layer settings. Off (usual): each layer colour
    /// starts as it was last set by hand.
    pub load_default_layers: bool,
    /// Kerfs measured with the Kerf finder and kept, per material and thickness.
    pub kerfs: Vec<super::products::KerfNote>,
    /// Beginner Mode (beginner.rs): only the everyday commands and panels show. Off (Full Mode) unless chosen.
    pub beginner: bool,
    /// Skip & Rework pieces (pieces_ui.rs): jobs are made piece by piece so pieces can be skipped or reworked while
    /// they burn; and Pause after each pass. Both off unless chosen.
    pub pieces: bool, pub pause_each_pass: bool,
    /// Automatic guidelines while shapes are dragged (guides.rs). On unless turned off.
    pub smart_guides: bool,
    /// Job steps the Start window asks about (jobsteps.rs): framed, focused, settings for the material, exhaust.
    pub job_steps: [bool; 4],
    /// Your own order of the tool column's buttons, one list of button names per group (Tools, Sketch, Shape tools).
    /// Empty: the usual order. Buttons added in later versions go at the end of their group.
    pub tool_order: Vec<Vec<String>>,
    /// Your own order of the Main and Arrange toolbars' buttons and dividing lines. Empty: the usual order.
    pub main_order: Vec<String>,
    /// The language BurnWorks is shown in (a code from lang::LANGS; empty: English).
    pub lang: String,
    /// Rotary Setup's calculator: the motor's full steps per turn, the microstepping, and motor turns per rotary turn.
    pub rot_motor: u32, pub rot_micro: u32, pub rot_gear: f64,
    /// The steps-per-mm setting the calculator changed (number, value before), to put back for flat burning.
    pub rot_kept: Option<(u32, f64)>,
    /// Machine Settings' laser PWM frequency: the laser's setting number, whether it is in kHz, and the value it had before a change.
    pub pwm_set: u32, pub pwm_khz: bool, pub pwm_kept: Option<(u32, f64)>,
    /// Measurements beside shapes while they are drawn (width, height, diameter, radius, side).
    pub shape_measure: bool,
    /// Steady release: a slip of the hand while letting go of a dragged shape is undone (moving.rs).
    pub steady_release: bool,
    /// While shapes are dragged, show the keys that steady the move along the bottom of the design.
    pub move_hints: bool,
    /// Printing: line width in mm, and whether the design is made to fill the page (instead of its real size).
    pub print_line: f64, pub print_fit: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Prefs { pieces: false, pause_each_pass: false, jog: 10.0, jog_speed: 6000.0, zjog: (10.0, 600.0), tab_size: 0.5, filled: false, inner_first: true, reduce_travel: true, text_height: 25.0, text_font: "Arial".into(),
            rulers: true, ruler_step: 10.0, grid: true, grid_step: 10.0, guide: true, snap: false, welcomed: false, tips: true,
            speed_per_sec: false, inches: false, move_small: 1.0, move_step: 5.0, move_big: 20.0, invert_wheel: false, cut_selected: false, use_sel_origin: false, theme: 0, select_after_draw: false, center_cross: false, split_guides: true, auto_home: false, checklist: vec![], default_device: String::new(), select_imported: true, group_imported: false, center_imported: false, checkup_after_import: true, fill_line_import: 0, pic_dots: false, align_to_last: false, hotkeys: vec![], frame_loop: false, frame_speed: 3000.0, frame_power: 0.0, tune: 0, tune_own: String::new(), job_log: false, page_tabs: true, grid_contrast: 1, autosave_min: 2, reopen_projects: true, svg_dpi: 0, dxf_unit: 1.0, dxf_auto: true, snap_objects: true, line_angle: true, line_length: true, coach_off: false, coach_seen: 0, update_check: true, update_skip: String::new(), ruida_ip: String::new(), k40_bed: burnworks_core::k40::DEFAULT_BED_MM, ai: Default::default(), galvo: Default::default(), tool_order: vec![], main_order: vec![], lang: String::new(), rot_motor: 200, rot_micro: 16, rot_gear: 1.0, rot_kept: None, pwm_set: 33, pwm_khz: false, pwm_kept: None, shape_measure: true, steady_release: true, move_hints: true, print_line: 0.1, print_fit: false, mcp_on: false, mcp_port: crate::mcp::PORT, mcp_key: String::new(), load_default_layers: false, kerfs: vec![], beginner: false, smart_guides: true, job_steps: [true; 4], bed_w: 0.0, bed_h: 0.0, notes_seen: String::new() }
    }
}
impl Prefs {
    /// The saved settings. One value that is out of range (or from another version) no longer throws them all
    /// away: each saved setting is kept if the settings are still sensible with it, and only a bad one goes back
    /// to the usual value.
    pub fn load() -> Prefs { Prefs::repaired(load_json::<Option<serde_json::Value>>("settings.json")) }
    pub fn repaired(saved: Option<serde_json::Value>) -> Prefs {
        let Some(serde_json::Value::Object(saved)) = saved else { return Prefs::default() };
        if let Ok(p) = serde_json::from_value::<Prefs>(serde_json::Value::Object(saved.clone())) { if p.valid() { return p; } }
        let mut good = serde_json::to_value(Prefs::default()).unwrap_or_default();
        for (k, v) in saved {
            let mut next = good.clone();
            if let Some(o) = next.as_object_mut() { if !o.contains_key(&k) { continue; } o.insert(k, v); }
            if serde_json::from_value::<Prefs>(next.clone()).is_ok_and(|p| p.valid()) { good = next; }
        }
        serde_json::from_value(good).unwrap_or_default()
    }
    pub fn valid(&self) -> bool {
        if !self.ai.valid() { return false; }
        if !self.galvo.finite() { return false; }
        if self.notes_seen.len() > 40 || self.lang.len() > 10 { return false; }
        if self.fill_line_import > 2 { return false; }
        if !(24..=1000).contains(&self.rot_motor) || !self.rot_micro.is_power_of_two() || self.rot_micro > 256 || !(self.rot_gear.is_finite() && (0.01..=200.0).contains(&self.rot_gear)) { return false; }
        if self.rot_kept.is_some_and(|k| ![101, 103].contains(&k.0) || !(k.1.is_finite() && k.1 > 0.0 && k.1 < 1e6)) { return false; }
        if !(self.print_line.is_finite() && (0.01..=5.0).contains(&self.print_line)) { return false; }
        if self.pwm_set > 999 || self.pwm_kept.is_some_and(|k| crate::ui::pwm_freq::refused(k.0) || k.0 > 999 || !(k.1.is_finite() && k.1 >= 0.0 && k.1 < 1e7)) { return false; }
        let bed = |v: f64| v == 0.0 || (v.is_finite() && (10.0..=5000.0).contains(&v));
        if !bed(self.bed_w) || !bed(self.bed_h) || (self.bed_w == 0.0) != (self.bed_h == 0.0) { return false; }
        if self.tool_order.len() > 3 || self.tool_order.iter().any(|g| g.len() > 100 || g.iter().any(|k| k.len() > 60)) { return false; }
        if self.main_order.len() > 100 || self.main_order.iter().any(|k| k.len() > 60) { return false; }
        let ok = |v: f64, lo: f64, hi: f64| v.is_finite() && v >= lo && v <= hi;
        let step = |v: f64| v == 0.0 || ok(v, 0.1, 1000.0);
        ok(self.jog, 0.05, 200.0) && ok(self.jog_speed, 10.0, 20000.0) && ok(self.frame_speed, 10.0, 20000.0) && ok(self.frame_power, 0.0, 0.5) && self.tune <= crate::tune::TUNES.len() && self.tune_own.len() <= 2000 && ok(self.zjog.0, 0.01, 50.0) && ok(self.zjog.1, 10.0, 5000.0) && ok(self.tab_size, 0.05, 20.0) && ok(self.text_height, 0.1, 2000.0) && self.text_font.len() < 200
            && step(self.ruler_step) && step(self.grid_step) && ok(self.move_small, 0.01, 500.0) && ok(self.move_step, 0.01, 500.0) && ok(self.move_big, 0.01, 500.0) && self.theme <= 1 && (1..=3).contains(&self.grid_contrast) && self.autosave_min <= 60 && self.svg_dpi <= 2 && [1.0, 10.0, 25.4, 304.8, 1000.0, 1_000_000.0, 0.001].contains(&self.dxf_unit) && self.hotkeys.len() <= 400 && self.hotkeys.iter().all(|(a, k)| a.len() < 60 && k.len() < 40) && self.checklist.len() <= 10 && self.checklist.iter().all(|c| c.len() <= 120) && self.mcp_port >= 1024 && self.mcp_key.len() <= 128
    }
}

/// Variable Text settings.
#[derive(Clone, Debug, PartialEq)]
pub struct VarText { pub start: i64, pub end: i64, pub current: i64, pub step: i64, pub auto: bool, pub csv: Vec<Vec<String>>, pub csv_name: String, pub headings: bool }
impl Default for VarText { fn default() -> Self { VarText { start: 1, end: 999, current: 1, step: 1, auto: false, csv: vec![], csv_name: String::new(), headings: true } } }
impl VarText {
    /// The values text uses right now: the serial number and the CSV row it points at (rows count from 1).
    pub fn vars(&self) -> crate::text::Vars {
        let skip = if self.headings { 1 } else { 0 };
        let row = usize::try_from(self.current - 1).ok().and_then(|r| self.csv.get(r + skip)).cloned().unwrap_or_default();
        crate::text::Vars { serial: self.current, row }
    }
    pub fn advance(&mut self, by: i64) { self.current = (self.current + by * self.step).clamp(self.start.min(self.end), self.end.max(self.start)); }
}

/// Every row of Settings, with the words it can be found by (Ctrl+F, and Find a setting).
pub const SETTING_ROWS: &[(&str, &str)] = &[
    ("Jog distance", "jog distance move laser head step"),
    ("Speed units", "speed units mm/min millimetres per minute: what grbl lasers use (6000 mm/min = 100 mm/s) mm/s millimetres per second (100 mm/s = 6000 mm/min). only how speeds are shown changes; jobs are the same. mm/s mm/min per second minute"),
    ("Length units", "length units mm millimetres inches lengths, positions and sizes are shown and typed in inches (you can still type 10 mm). everything is stored and sent to the laser in mm. mm inch inches metric imperial"),
    ("Jog speed", "jog speed mm/min"),
    ("Shape move increments", "shape move increments ctrl+arrow small move of the selection arrow move of the selection shift+arrow large move of the selection"),
    ("Z jog distance / speed", "z jog distance / speed mm/min"),
    ("Tab size", "tab size"),
    ("New text", "new text"),
    ("View", "view start with filled view"),
    ("Theme", "theme dark light dark light colour color mode night"),
    ("Drawing", "drawing switch to select after drawing a shape off: the drawing tool stays on, so you can draw several shapes in a row (esc goes back to select) tool draw"),
    ("Layers", "layers load default layer settings on new or restart on: every new design, and every start of burnworks, uses your make default layer settings (or burnworks's own). off: each layer colour starts as you last set it, so 3300 mm/min and 50% stays until you change it."),
    ("Bed size", "bed size set it here off: the size your laser reports is used (400 x 400 mm until a laser is connected). on: your width and height are used for the bed on screen, placing imports and the job checks. width height work area width height size machine"),
    ("Job start", "job start where a job starts on the bed, and an offset from there, is set in the laser panel: start from and job origin. show me open the laser panel offset origin start position user origin where"),
    ("Big designs", "split lines plates too big large design show where a big design will be split cut pins"),
    ("Bed", "bed show work area center cross a small cross at the middle of the bed (screen only) work area centre center cross"),
    ("Import", "import check imported drawings for problems after each import, look for lines burned twice, broken outlines, near-closed shapes, specks and a wrong size, and offer fixes (only shown when something is found) select imported shapes select everything from a file right after importing it group imported shapes join everything from one file into a group center imported shapes in the view place imports i fill and then outline layers of project files ask each time one layer with an outline sub-layer two layers each shape grouped with its copy"),
    ("Grid contrast", "grid contrast low medium high"),
    ("Pages", "pages show page selection tabs the page 1, page 2... tabs above the design. off: use the pages panel."),
    ("Auto-save", "auto-save min keep a copy of unsaved work every so many minutes (0: off). if burnworks closes unexpectedly, it offers the copy next time. your own file is never changed. backup recover crash"),
    ("AI agents", "ai agents let ai agents on this pc work on the design an ai agent you set up (such as claude code) can look at the design, add and change shapes, and save. it can never start, frame or fire the laser: you always press start. off unless you turn it on. details... mcp claude agent"),
    ("Updates", "updates check for a new version when burnworks starts asks github whether a newer burnworks is out (only when this computer is on the internet). if there is one, burnworks asks before anything is downloaded. help > update burnworks checks any time. version new"),
    ("Job log", "job log save job log write a line for each finished job to documentsburnworks job log.csv (date, project, layer settings). kept on this pc only."),
    ("SVG without units", "svg without units auto-detect 72 dpi for illustrator files that give no units, otherwise 96 dpi 96 dpi (inkscape) 72 dpi (illustrator)"),
    ("DXF units", "dxf units inches centimeters feet meters kilometers microns millimeters millimeters centimeters inches feet meters kilometers microns the unit a dxf file is in when it does not say auto-detect units if possible use the unit the dxf file names, when it names one"),
    ("Mouse wheel", "mouse wheel invert zoom direction roll the wheel the other way to zoom in zoom scroll"),
    ("Laser panel at start", "laser panel at start cut selected graphics on default state of cut selected graphics use selection origin on default state of use selection origin"),
    ("Rulers", "rulers show rulers along the top and left of the design area, in mm from the laser's 0. they always number 0 and the far edge of the bed. number spacing"),
    ("When zoomed out, numbers are spaced further apart so they stay readable.", "when zoomed out, numbers are spaced further apart so they stay readable."),
    ("Grid", "grid show lines across the bed to help place shapes. they are never burned. grid size snap"),
    ("Snap to grid", "snap to grid when on, new points, shapes, moves and sizing land on the grid (at the grid size above, even if fewer lines are drawn). off: shapes go exactly where you put them."),
    ("Snap to objects", "snap to objects while drawing, points jump to nearby corners, line ends and shape centres (within 10 pixels on screen)"),
    ("Line angle", "line angle show the angle while drawing lines the line tool shows the direction of the next line in degrees: 0 straight up, 90 right, 180 down, 270 left. shift: 5 degree steps, ctrl: 10 degree steps degrees bearing direction snap"),
    ("Line length", "line length show the length while drawing lines the line tool shows the length of the line being drawn beside its middle, clear of the line measure size distance"),
    ("Cursor", "cursor guide lines through the mouse pointer thin lines across the design area through the pointer, marked on the rulers, so you can line things up by eye."),
    ("Cut order", "cut order inner shapes first reduce travel"),
];

fn data_file(name: &str) -> Option<PathBuf> { crate::data_dir().map(|d| d.join(name)) }
pub fn load_json<T: for<'de> Deserialize<'de> + Default>(name: &str) -> T {
    if cfg!(test) && crate::data_dir().is_none() { return T::default(); }
    // A file saved by Notepad can start with a byte-order mark; it is skipped rather than losing the settings.
    data_file(name).and_then(|f| std::fs::read(f).ok()).and_then(|d| serde_json::from_slice(d.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&d)).ok()).unwrap_or_default()
}
pub fn save_json<T: Serialize>(name: &str, v: &T) {
    if cfg!(test) && crate::data_dir().is_none() { return; }
    if let (Some(f), Ok(d)) = (data_file(name), serde_json::to_vec_pretty(v)) { let _ = std::fs::create_dir_all(f.parent().unwrap()); let _ = files::write(&f, &d); }
}

/// How a library entry is named in a layer link.
pub fn lib_key(e: &MatEntry) -> String { format!("{}|{:.2} mm|{}", e.material, e.thickness, e.title) }

/// Your own starting settings for each layer colour (Layer settings > Make Default). None: the built-in default.
pub fn layer_defaults() -> Vec<Option<serde_json::Value>> { let mut v: Vec<Option<serde_json::Value>> = load_json("layer-defaults.json"); v.resize(BURN_LAYERS, None); v }
pub const LAYER_LAST_FILE: &str = "layer-last.json";
/// Each layer colour as it was last set by hand (any design). None: never changed.
pub fn layer_last() -> Vec<Option<serde_json::Value>> { let mut v: Vec<Option<serde_json::Value>> = load_json(LAYER_LAST_FILE); v.resize(BURN_LAYERS, None); v }
/// What each layer colour starts with: the last settings unless defaults are asked for, then Make Default.
pub fn starting_layers(load_defaults: bool, defaults: Vec<Option<serde_json::Value>>, last: Vec<Option<serde_json::Value>>) -> Vec<Option<serde_json::Value>> {
    defaults.into_iter().zip(last.into_iter().chain(std::iter::repeat(None))).map(|(d, l)| if load_defaults { d } else { l.or(d) }).collect()
}

impl App {
    /// Puts a library entry's settings on layer `i` (keeping the layer's order). Call `keep` first.
    pub(super) fn apply_entry(&mut self, e: &MatEntry, i: usize) {
        match files::layer_from_json(e.layer.clone()) {
            Ok(mut l) => { l.name = format!("{} {:.1} mm {}", e.material, e.thickness, e.title).chars().take(60).collect(); l.priority = self.ed.doc.layers[i].priority; self.ed.doc.layers[i] = l; }
            Err(err) => self.message = Some(err),
        }
    }
    /// New designs (and each start) begin each layer colour as it was last set by hand, or, with Settings > Load
    /// default layer settings on New or restart, with your Make Default settings; BurnWorks's own where there are none.
    pub(super) fn apply_layer_defaults(&mut self) {
        let start = starting_layers(self.prefs.load_default_layers, layer_defaults(), layer_last());
        for (i, d) in start.into_iter().enumerate().take(BURN_LAYERS) {
            if let Some(Ok(l)) = d.map(files::layer_from_json) { self.ed.doc.layers[i] = l; }
        }
    }
    /// Layer settings buttons: 1 Reset to Default, 2 Make Default (this layer), 3 Make Default for All.
    pub(super) fn layer_default_action(&mut self, i: usize, act: u8) {
        match act {
            1 => {
                let l = layer_defaults().get(i).cloned().flatten().and_then(|v| files::layer_from_json(v).ok()).unwrap_or_else(|| crate::doc::default_layers()[i].clone());
                self.ed.keep(); self.ed.doc.layers[i] = l;
            }
            2 => { let mut v = layer_defaults(); v[i] = Some(files::layer_to_json(&self.ed.doc.layers[i])); save_json("layer-defaults.json", &v); }
            3 => {
                let mut v = layer_defaults();
                for (k, slot) in v.iter_mut().enumerate() { let mut l = self.ed.doc.layers[i].clone(); l.name = crate::doc::default_layers()[k].name.clone(); *slot = Some(files::layer_to_json(&l)); }
                save_json("layer-defaults.json", &v);
            }
            _ => {}
        }
    }
    /// Shape Properties: the settings of the one selected shape.
    pub(super) fn shape_panel(&mut self, ui: &mut egui::Ui) {
        if self.ed.sel.len() != 1 { ui.weak("Select one shape to see its properties."); return; }
        let i = self.ed.sel[0];
        let o = self.ed.doc.objs[i].clone();
        let b = o.bounds();
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        egui::Grid::new("shape-props").num_columns(2).show(ui, |ui| {
            let mut locked = o.locked;
            ui.label("Locked"); if ui.checkbox(&mut locked, "").on_hover_text("Stops the shape being moved, sized or changed").changed() { self.ed.set_lock(locked); } ui.end_row();
            let (mut nw, mut nh) = (w, h);
            ui.label("Width"); let cw = crate::ui::feel::num_on(ui, !o.locked && w > 1e-6, egui::DragValue::new(&mut nw).range(0.01..=10000.0).speed(0.1).max_decimals(3).len_unit()).changed(); ui.end_row();
            ui.label("Height"); let ch = crate::ui::feel::num_on(ui, !o.locked && h > 1e-6, egui::DragValue::new(&mut nh).range(0.01..=10000.0).speed(0.1).max_decimals(3).len_unit()).changed(); ui.end_row();
            if (cw || ch) && w > 1e-6 && h > 1e-6 {
                let (sx, sy) = (nw / w, nh / h);
                let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                self.ed.keep(); self.ed.transform(&[sx, 0.0, 0.0, sy, cx - sx * cx, cy - sy * cy]);
            }
            if let Kind::Rect { r, .. } = o.kind {
                let mut nr = r;
                ui.label("Corner Radius");
                if crate::ui::feel::num_on(ui, !o.locked, egui::DragValue::new(&mut nr).range(0.0..=1000.0).speed(0.1).max_decimals(3).len_unit()).on_hover_text("Rounds the corners of a rectangle").changed() {
                    self.ed.keep(); if let Kind::Rect { r, .. } = &mut self.ed.doc.objs[i].kind { *r = nr; }
                }
                ui.end_row();
            }
            let mut op = o.opts.clone();
            ui.label("Cut Order Priority");
            let r1 = crate::ui::feel::num_on(ui, !o.locked, egui::DragValue::new(&mut op.priority).range(-1000..=1000)).on_hover_text("Within its layer's turn, shapes burn in this order: lower first (ordinary shapes are 0). For example -1 to cut inner parts before the outline.");
            ui.end_row();
            ui.label("Power Scale");
            let r2 = crate::ui::feel::num_on(ui, !o.locked, egui::DragValue::new(&mut op.power_scale).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Burn this shape at this share of its layer's power (never more than 100%).");
            ui.end_row();
            let r3 = if matches!(o.kind, Kind::Image { .. }) {
                ui.label("See-through");
                // Works on locked pictures too: it only changes how the picture looks on screen.
                let r = crate::ui::feel::slide(ui, egui::Slider::new(&mut op.see_through, 0.0..=90.0).step_by(5.0).suffix("%")).on_hover_text("Shows the picture faded on the design, so lines drawn or traced over it are easy to see. It does not change how the picture burns, and is saved with the project.");
                ui.end_row();
                Some(r)
            } else { None };
            let (r3d, r3s) = r3.as_ref().map_or((false, false), |r| (r.dragged(), r.drag_started()));
            if op != o.opts && op.valid() {
                // One undo step per drag or typed change.
                if !(r1.dragged() || r2.dragged() || r3d) || r1.drag_started() || r2.drag_started() || r3s { self.ed.keep(); }
                self.ed.doc.objs[i].opts = op;
                self.ed.changed = true;
            }
        });
    }
    /// Material Library: saved layer settings for each material and thickness.
    pub(super) fn material_panel(&mut self, ui: &mut egui::Ui) {
        ui.label("Saved settings for each material. Pick one, then Assign it to the current layer.");
        let mut mats: Vec<String> = self.library.iter().map(|e| e.material.clone()).collect();
        mats.sort_by_key(|m| m.to_lowercase()); mats.dedup();
        egui::ScrollArea::vertical().id_salt("lib").max_height(200.0).show(ui, |ui| {
            if self.library.is_empty() { ui.weak("The library is empty. Set up a layer, then use Create new from layer."); }
            for m in &mats {
                egui::CollapsingHeader::new(m.as_str()).default_open(true).show(ui, |ui| {
                    for (i, e) in self.library.iter().enumerate().filter(|(_, e)| &e.material == m) {
                        if ui.selectable_label(self.lib_sel == Some(i), format!("{:.1} mm  {}", e.thickness, e.title)).clicked() { self.lib_sel = Some(i); self.lib_form = (e.material.clone(), e.thickness, e.title.clone()); }
                    }
                });
            }
        });
        ui.separator();
        egui::Grid::new("libform").num_columns(2).show(ui, |ui| {
            ui.label("Material"); ui.text_edit_singleline(&mut self.lib_form.0); ui.end_row();
            ui.label("Thickness"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.lib_form.1).range(0.0..=500.0).speed(0.1).len_unit()); ui.end_row();
            ui.label("Description"); ui.text_edit_singleline(&mut self.lib_form.2); ui.end_row();
        });
        let cur = self.layer.min(BURN_LAYERS - 1);
        let named = !self.lib_form.0.trim().is_empty() && !self.lib_form.2.trim().is_empty();
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.lib_sel.is_some(), egui::Button::new("Assign")).on_hover_text(format!("Copy the settings to layer {cur:02}")).clicked() {
                if let Some(e) = self.lib_sel.and_then(|i| self.library.get(i)).cloned() { self.ed.keep(); self.apply_entry(&e, cur); self.ed.doc.lib_links.retain(|(l, _)| *l != cur); }
            }
            if ui.add_enabled(self.lib_sel.is_some(), egui::Button::new("Link")).on_hover_text(format!("Copy the settings to layer {cur:02} and keep it linked: when this entry is updated, the layer changes too")).clicked() {
                if let Some(e) = self.lib_sel.and_then(|i| self.library.get(i)).cloned() { self.ed.keep(); self.apply_entry(&e, cur); self.ed.doc.lib_links.retain(|(l, _)| *l != cur); self.ed.doc.lib_links.push((cur, lib_key(&e))); }
            }
            if ui.add_enabled(named, egui::Button::new("Create new from layer")).clicked() {
                self.library.push(MatEntry { material: self.lib_form.0.trim().into(), thickness: self.lib_form.1, title: self.lib_form.2.trim().into(), layer: files::layer_to_json(&self.ed.doc.layers[cur]) });
                self.lib_sel = Some(self.library.len() - 1); changed = true;
            }
            if ui.add_enabled(self.lib_sel.is_some(), egui::Button::new("Update")).on_hover_text("Replace the chosen entry with the current layer's settings and the names above").clicked() {
                if let Some(i) = self.lib_sel.filter(|i| *i < self.library.len()) {
                    let old = lib_key(&self.library[i]);
                    let e = MatEntry { material: self.lib_form.0.trim().into(), thickness: self.lib_form.1, title: self.lib_form.2.trim().into(), layer: files::layer_to_json(&self.ed.doc.layers[cur]) };
                    self.library[i] = e.clone(); changed = true;
                    // Linked layers follow the entry.
                    let linked: Vec<usize> = self.ed.doc.lib_links.iter().filter(|(_, k)| *k == old).map(|x| x.0).collect();
                    if !linked.is_empty() { self.ed.keep(); }
                    for l in linked { self.apply_entry(&e, l); }
                    for x in self.ed.doc.lib_links.iter_mut().filter(|(_, k)| *k == old) { x.1 = lib_key(&e); }
                }
            }
            if ui.add_enabled(self.lib_sel.is_some() && named, egui::Button::new("Edit Desc")).on_hover_text("Change only the material, thickness and description of the chosen entry (its settings stay as they are)").clicked() {
                if let Some(e) = self.lib_sel.and_then(|i| self.library.get_mut(i)) { e.material = self.lib_form.0.trim().into(); e.thickness = self.lib_form.1; e.title = self.lib_form.2.trim().into(); changed = true; }
            }
            if ui.add_enabled(self.lib_sel.is_some(), egui::Button::new("Duplicate")).clicked() { if let Some(e) = self.lib_sel.and_then(|i| self.library.get(i)).cloned() { self.library.push(e); changed = true; } }
            if ui.add_enabled(self.lib_sel.is_some(), egui::Button::new("Delete")).clicked() { if let Some(i) = self.lib_sel.take() { if i < self.library.len() { self.library.remove(i); changed = true; } } }
        });
        if let Some(k) = self.ed.doc.lib_links.iter().find(|(l, _)| *l == cur).map(|x| x.1.clone()) {
            ui.horizontal(|ui| { ui.weak(format!("Layer {cur:02} is linked to {}", k.replace('|', " / "))); if ui.small_button("Unlink").on_hover_text("Keep the settings, but stop following the library entry").clicked() { self.ed.doc.lib_links.retain(|(l, _)| *l != cur); } });
        }
        ui.horizontal(|ui| {
            if ui.button("Find settings...").on_hover_text("Starting settings for over 100 materials, and your own test results").clicked() { if !self.lib_form.0.trim().is_empty() { self.an.saved.find = self.lib_form.0.trim().into(); self.an.saved.find_thick = self.lib_form.1; } self.show_analyzer(Some(1)); }
            if ui.button("Save library as...").clicked() { self.browse(Do::LibSave, None); }
            if ui.button("Load library...").clicked() { self.browse(Do::LibOpen, None); }
        });
        if changed { save_json("materials.json", &self.library); }
    }

    /// Macros: buttons that send your own saved commands. Every line passes the same safety gate as jobs.
    pub(super) fn macro_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let ok = self.idle(s);
        ui.horizontal_wrapped(|ui| {
            for m in self.macros.clone() {
                if ui.add_enabled(ok, egui::Button::new(&m.name)).on_hover_text(&m.lines).on_disabled_hover_text("Connect the laser (and let it finish) first").clicked() {
                    if let Some(l) = &self.laser { for line in m.lines.lines().map(str::trim).filter(|l| !l.is_empty()).take(500) { l.send(line.to_string()); } }
                }
            }
        });
        if self.macros.is_empty() { ui.weak("No macros yet."); }
        ui.separator();
        ui.collapsing("Manage", |ui| {
            let mut changed = false;
            let mut gone = None;
            for (i, m) in self.macros.iter_mut().enumerate() {
                ui.horizontal(|ui| { changed |= ui.text_edit_singleline(&mut m.name).changed(); if ui.small_button("Delete").clicked() { gone = Some(i); } });
                changed |= ui.add(egui::TextEdit::multiline(&mut m.lines).desired_rows(2).hint_text("One command per line, e.g. $H")).changed();
            }
            if let Some(i) = gone { self.macros.remove(i); changed = true; }
            if ui.button("Add macro").clicked() { self.macros.push(Macro { name: format!("Macro {}", self.macros.len() + 1), lines: String::new() }); changed = true; }
            ui.weak("Each line goes through the safety gate: never above 100% power, laser off when travelling, refused while stopped.");
            if changed { save_json("macros.json", &self.macros); }
        });
    }

    /// Variable Text: serial numbers, dates and CSV rows inside text.
    pub(super) fn vartext_panel(&mut self, ui: &mut egui::Ui) {
        let v = &mut self.vt;
        let before = v.clone();
        ui.label("In any text, {serial} (or {serial:0000}), {date}, {time} and {csv1}, {csv2}... are filled in.");
        egui::Grid::new("vt").num_columns(4).show(ui, |ui| {
            ui.label("Start:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut v.start)); ui.label("End:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut v.end)); ui.end_row();
            ui.label("Current:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut v.current)); ui.label("Advance by:"); crate::ui::feel::num(ui, egui::DragValue::new(&mut v.step).range(1..=1000)); ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.button("Previous").clicked() { v.advance(-1); }
            if ui.button("Next").clicked() { v.advance(1); }
            if ui.button("Reset").clicked() { v.current = v.start; }
            ui.checkbox(&mut v.auto, "Auto-Advance").on_hover_text("Move on after each job is started");
        });
        ui.group(|ui| {
            ui.label(if v.csv.is_empty() { "CSV File: none".to_string() } else { format!("CSV File: {} ({} rows)", v.csv_name, v.csv.len()) });
            ui.checkbox(&mut v.headings, "First row is headings");
            ui.horizontal(|ui| { if ui.button("Browse").clicked() { self.browser_csv = true; } if ui.button("Clear").clicked() { v.csv.clear(); v.csv_name.clear(); } });
        });
        let selected_text: Vec<usize> = self.ed.sel.iter().copied().filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. })).collect();
        if let Some(Kind::Text { style }) = selected_text.first().map(|&i| &self.ed.doc.objs[i].kind) { ui.label(format!("Test: \"{}\"", crate::text::expand(&style.text))); }
        if ui.add_enabled(!selected_text.is_empty(), egui::Button::new("Bake")).on_hover_text("Replace the codes in the selected text with their current values, for good").clicked() {
            self.ed.keep();
            for &i in &selected_text { if self.ed.doc.objs[i].locked { continue; } if let Kind::Text { style } = &mut self.ed.doc.objs[i].kind { style.text = crate::text::expand(&style.text); } }
        }
        if self.browser_csv { self.browser_csv = false; self.browse(Do::Csv, None); }
        if self.vt != before { crate::text::set_vars(self.vt.vars()); }
    }

    /// The page tabs above the canvas: click to switch, + to add, ... for options, - to remove.
    /// Drawn into a row that wraps, so every page can be reached however many there are.
    pub(super) fn page_tabs(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.page_tabs { return; }
        {
            let names = self.ed.page_names();
            for (k, n) in names.iter().enumerate() {
                let r = ui.add(egui::Button::selectable(k == self.ed.doc.page, split_plates::tab_name(n)).wrap_mode(egui::TextWrapMode::Extend));
                if r.on_hover_text(n).clicked() { self.ed.go_page(k); }
            }
            if ui.small_button("+").on_hover_text("Add a page").clicked() { self.ed.add_page(false); }
            let r = ui.small_button("...").on_hover_text("Page options");
            egui::Popup::menu(&r).show(|ui| {
                ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(&mut self.page_name); });
                if ui.button("Rename this page").clicked() { let n = self.page_name.clone(); self.ed.rename_page(&n); }
                if ui.button("Duplicate this page").clicked() { self.ed.add_page(true); }
            });
            if ui.add_enabled(names.len() > 1, egui::Button::new("-").small()).on_hover_text("Remove this page (Undo brings it back)").clicked() { self.ed.remove_page(); }
        }
    }

    /// Pages panel: the same pages as a list.
    pub(super) fn pages_panel(&mut self, ui: &mut egui::Ui) {
        ui.label("Each page is its own design in this project. Only the page you are on burns.");
        for (k, n) in self.ed.page_names().iter().enumerate() { if ui.selectable_label(k == self.ed.doc.page, n).clicked() { self.ed.go_page(k); } }
        ui.horizontal(|ui| {
            if ui.button("Add").clicked() { self.ed.add_page(false); }
            if ui.button("Duplicate").clicked() { self.ed.add_page(true); }
            if ui.add_enabled(self.ed.doc.pages.len() > 1, egui::Button::new("Remove")).clicked() { self.ed.remove_page(); }
        });
        ui.horizontal(|ui| { ui.text_edit_singleline(&mut self.page_name); if ui.button("Rename").clicked() { let n = self.page_name.clone(); self.ed.rename_page(&n); } });
    }

    /// File List: projects to burn one after another. Open one, burn it, then open the next.
    pub(super) fn file_list_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.label("Projects to burn one after another. Open each in turn, then Start.");
        let mut open = None;
        for (k, p) in self.file_list.iter().enumerate() {
            let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let r = ui.selectable_label(self.list_sel == Some(k), format!("{}. {n}", k + 1)).on_hover_text(p.display().to_string());
            if r.clicked() { self.list_sel = Some(k); }
            if r.double_clicked() { open = Some(k); }
        }
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui.button("Add...").clicked() { self.browse(Do::ListAdd, None); }
            if ui.add_enabled(self.list_sel.is_some(), egui::Button::new("Open")).clicked() { open = self.list_sel; }
            if ui.add_enabled(self.list_sel.is_some_and(|k| k > 0), egui::Button::new("Up")).clicked() { let k = self.list_sel.unwrap(); self.file_list.swap(k, k - 1); self.list_sel = Some(k - 1); changed = true; }
            if ui.add_enabled(self.list_sel.is_some_and(|k| k + 1 < self.file_list.len()), egui::Button::new("Down")).clicked() { let k = self.list_sel.unwrap(); self.file_list.swap(k, k + 1); self.list_sel = Some(k + 1); changed = true; }
            if ui.add_enabled(self.list_sel.is_some(), egui::Button::new("Remove")).clicked() { if let Some(k) = self.list_sel.take() { self.file_list.remove(k); changed = true; } }
        });
        if let Some(k) = open {
            if self.ed.changed { self.message = Some("Save or discard your changes first (File > New), then open the next project.".into()); }
            else if let Some(p) = self.file_list.get(k).cloned() { if let Err(e) = self.do_file(Do::Open, &p, None, s) { self.message = Some(e); } else { self.list_sel = Some(k); } }
        }
        if changed { save_json("filelist.json", &self.file_list); }
    }

    /// Edit > Settings: preferences kept between sessions.
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.win_settings { return; }
        let mut open = true;
        let mut p = self.prefs.clone();
        let (mut find, mut show_start) = (self.settings_find.clone(), false);
        egui::Window::new("Settings").fits(ctx, super::feel::title_id("Settings")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| { ui.label("Find a setting"); ui.add(egui::TextEdit::singleline(&mut find).hint_text("a word: bed, units, snap, theme...").desired_width(220.0)); if !find.is_empty() && ui.small_button("Show all").clicked() { find.clear(); } });
            let fq = find.trim().to_lowercase();
            let shows = |w: &str| fq.is_empty() || super::feel::find_matches(&fq, w);
            // On a small screen the list scrolls, so the window always fits.
            let tall = (ctx.content_rect().height() - 170.0).max(220.0);
            egui::ScrollArea::vertical().max_height(tall).show(ui, |ui| egui::Grid::new("prefs").num_columns(2).show(ui, |ui| {
                if shows("jog distance move laser head step") { ui.label("Jog distance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.jog).range(0.05..=200.0).len_unit()); ui.end_row(); }
                if shows("speed units mm/min millimetres per minute: what grbl lasers use (6000 mm/min = 100 mm/s) mm/s millimetres per second (100 mm/s = 6000 mm/min). only how speeds are shown changes; jobs are the same. mm/s mm/min per second minute") { ui.label("Speed units"); ui.horizontal(|ui| { ui.radio_value(&mut p.speed_per_sec, false, "mm/min").on_hover_text("Millimetres per minute: what GRBL lasers use (6000 mm/min = 100 mm/s)"); ui.radio_value(&mut p.speed_per_sec, true, "mm/s").on_hover_text("Millimetres per second (100 mm/s = 6000 mm/min). Only how speeds are shown changes; jobs are the same."); }); ui.end_row(); }
            if shows("length units mm millimetres inches lengths, positions and sizes are shown and typed in inches (you can still type 10 mm). everything is stored and sent to the laser in mm. mm inch inches metric imperial") { ui.label("Length units"); ui.horizontal(|ui| { ui.radio_value(&mut p.inches, false, "mm").on_hover_text("Millimetres"); ui.radio_value(&mut p.inches, true, "inches").on_hover_text("Lengths, positions and sizes are shown and typed in inches (you can still type 10 mm). Everything is stored and sent to the laser in mm."); }); ui.end_row(); }
                if shows("jog speed mm/min") { ui.label("Jog speed"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.jog_speed).range(10.0..=20000.0).suffix(" mm/min")); ui.end_row(); }
                if shows("shape move increments ctrl+arrow small move of the selection arrow move of the selection shift+arrow large move of the selection") { ui.label("Shape move increments"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(&mut p.move_small).range(0.01..=500.0).speed(0.1).prefix("Ctrl+Arrow ").len_unit()).on_hover_text("Small move of the selection"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.move_step).range(0.01..=500.0).speed(0.1).prefix("Arrow ").len_unit()).on_hover_text("Move of the selection"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.move_big).range(0.01..=500.0).speed(0.1).prefix("Shift+Arrow ").len_unit()).on_hover_text("Large move of the selection"); }); ui.end_row(); }
                if shows("z jog distance / speed mm/min") { ui.label("Z jog distance / speed"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(&mut p.zjog.0).range(0.01..=50.0).len_unit()); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.zjog.1).range(10.0..=5000.0).suffix(" mm/min")); }); ui.end_row(); }
                if shows("tab size") { ui.label("Tab size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.tab_size).range(0.05..=20.0).speed(0.05).len_unit()); ui.end_row(); }
                if shows("new text") { ui.label("New text"); ui.horizontal(|ui| { ui.text_edit_singleline(&mut p.text_font); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.text_height).range(0.1..=2000.0).len_unit()); }); ui.end_row(); }
                if shows("view start with filled view") { ui.label("View"); ui.checkbox(&mut p.filled, "Start with Filled view"); ui.end_row(); }
                if shows("theme dark light dark light colour color mode night") { ui.label("Theme"); ui.horizontal(|ui| { ui.radio_value(&mut p.theme, 0, "Dark"); ui.radio_value(&mut p.theme, 1, "Light"); }); ui.end_row(); }
                if shows("drawing switch to select after drawing a shape off: the drawing tool stays on, so you can draw several shapes in a row (esc goes back to select) tool draw") { ui.label("Drawing"); ui.checkbox(&mut p.select_after_draw, "Switch to Select after drawing a shape").on_hover_text("Off: the drawing tool stays on, so you can draw several shapes in a row (Esc goes back to Select)"); ui.end_row(); }
                if shows("layers load default layer settings on new or restart on: every new design, and every start of burnworks, uses your make default layer settings (or burnworks's own). off: each layer colour starts as you last set it, so 3300 mm/min and 50% stays until you change it.") { ui.label("Layers"); ui.checkbox(&mut p.load_default_layers, "Load default layer settings on New or restart").on_hover_text("On: every new design, and every start of BurnWorks, uses your Make Default layer settings (or BurnWorks's own). Off: each layer colour starts as you last set it, so 3300 mm/min and 50% stays until you change it."); ui.end_row(); }
                if shows("bed size set it here off: the size your laser reports is used (400 x 400 mm until a laser is connected). on: your width and height are used for the bed on screen, placing imports and the job checks. width height work area width height size machine") { ui.label("Bed size"); ui.horizontal(|ui| { let mut own = p.bed_w > 0.0; if ui.checkbox(&mut own, "Set it here").on_hover_text("Off: the size your laser reports is used (400 x 400 mm until a laser is connected). On: your width and height are used for the bed on screen, placing imports and the job checks.").changed() { if own { p.bed_w = 400.0; p.bed_h = 400.0; } else { p.bed_w = 0.0; p.bed_h = 0.0; } } if own { crate::ui::feel::num(ui, egui::DragValue::new(&mut p.bed_w).range(10.0..=5000.0).prefix("width ").len_unit()); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.bed_h).range(10.0..=5000.0).prefix("height ").len_unit()); } }); ui.end_row(); }
                if shows("job start where a job starts on the bed, and an offset from there, is set in the laser panel: start from and job origin. show me open the laser panel offset origin start position user origin where") { ui.label("Job start"); ui.horizontal(|ui| { ui.label("Where a job starts on the bed, and an offset from there, is set in the Laser panel: Start From and Job Origin."); if ui.button("Show me").on_hover_text("Open the Laser panel").clicked() { show_start = true; } }); ui.end_row(); }
                if shows("bed show work area center cross a small cross at the middle of the bed (screen only) work area centre center cross") { ui.label("Bed"); ui.checkbox(&mut p.center_cross, "Show work area center cross").on_hover_text("A small cross at the middle of the bed (screen only)"); ui.end_row(); }
            if shows("split lines plates too big large design show where a big design will be split cut pins") { ui.label("Big designs"); ui.checkbox(&mut p.split_guides, "Show where a big design will be split").on_hover_text("When a design is bigger than the bed, faint dashed lines show where Arrange > Split onto Plates will cut it (screen only)"); ui.end_row(); }
                if shows("import check imported drawings for problems after each import, look for lines burned twice, broken outlines, near-closed shapes, specks and a wrong size, and offer fixes (only shown when something is found) select imported shapes select everything from a file right after importing it group imported shapes join everything from one file into a group center imported shapes in the view place imports i fill and then outline layers of project files ask each time one layer with an outline sub-layer two layers each shape grouped with its copy") { ui.label("Import"); ui.vertical(|ui| { ui.checkbox(&mut p.checkup_after_import, "Check imported drawings for problems").on_hover_text("After each import, look for lines burned twice, broken outlines, near-closed shapes, specks and a wrong size, and offer fixes (only shown when something is found)"); ui.checkbox(&mut p.select_imported, "Select imported shapes").on_hover_text("Select everything from a file right after importing it"); ui.checkbox(&mut p.group_imported, "Group imported shapes").on_hover_text("Join everything from one file into a group"); ui.checkbox(&mut p.center_imported, "Center imported shapes in the view").on_hover_text("Place imports in the middle of what you are looking at, instead of the middle of the bed"); ui.horizontal(|ui| { ui.label("Fill-then-outline layers:").on_hover_text("Some project files fill a layer and then burn its outlines. This is how BurnWorks brings such a layer in: one layer with an outline sub-layer (the outline burns right after the fill, at the same settings), or two layers (a copy of each shape on a new Line layer, grouped with it)."); const WAYS: [&str; 3] = ["Ask each time", "One layer + outline sub-layer", "Two layers, grouped"]; egui::ComboBox::from_id_salt("fill-line-import").selected_text(WAYS[p.fill_line_import.min(2) as usize]).show_ui(ui, |ui| { for (k, w) in WAYS.iter().enumerate() { ui.selectable_value(&mut p.fill_line_import, k as u8, *w); } }); }); }); ui.end_row(); }
                if shows("grid contrast low medium high") { ui.label("Grid contrast"); ui.horizontal(|ui| { for (k, n) in [(1u8, "Low"), (2, "Medium"), (3, "High")] { ui.radio_value(&mut p.grid_contrast, k, n); } }); ui.end_row(); }
                if shows("pages show page selection tabs the page 1, page 2... tabs above the design. off: use the pages panel.") { ui.label("Pages"); ui.checkbox(&mut p.page_tabs, "Show page selection tabs").on_hover_text("The Page 1, Page 2... tabs above the design. Off: use the Pages panel."); ui.end_row(); }
                if shows("projects open the projects from last time when burnworks starts the saved projects that were open when you closed burnworks come back, each in its own build plate tab. off: burnworks starts with an empty design. reopen restore session tabs build plates start") { ui.label("Projects"); ui.checkbox(&mut p.reopen_projects, "Open the projects from last time when BurnWorks starts").on_hover_text("The saved projects that were open when you closed BurnWorks come back, each in its own build plate tab. Off: BurnWorks starts with an empty design."); ui.end_row(); }
                if shows("auto-save min keep a copy of unsaved work every so many minutes (0: off). if burnworks closes unexpectedly, it offers the copy next time. your own file is never changed. backup recover crash") { ui.label("Auto-save"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.autosave_min).range(0..=60).suffix(" min")).on_hover_text("Keep a copy of unsaved work every so many minutes (0: off). If BurnWorks closes unexpectedly, it offers the copy next time. Your own file is never changed."); ui.end_row(); }
                if shows("ai agents let ai agents on this pc work on the design an ai agent you set up (such as claude code) can look at the design, add and change shapes, and save. it can never start, frame or fire the laser: you always press start. off unless you turn it on. details... mcp claude agent") { ui.label("AI agents"); ui.horizontal(|ui| { ui.checkbox(&mut p.mcp_on, "Let AI agents on this PC work on the design").on_hover_text("An AI agent you set up (such as Claude Code) can look at the design, add and change shapes, and save. It can never start, frame or fire the laser: you always press Start. Off unless you turn it on."); if ui.button("Details...").clicked() { self.win_agents = true; } }); ui.end_row(); }
                if shows("updates check for a new version when burnworks starts asks github whether a newer burnworks is out (only when this computer is on the internet). if there is one, burnworks asks before anything is downloaded. help > update burnworks checks any time. version new") { ui.label("Updates"); ui.checkbox(&mut p.update_check, "Check for a new version when BurnWorks starts").on_hover_text("Asks GitHub whether a newer BurnWorks is out (only when this computer is on the internet). If there is one, BurnWorks asks before anything is downloaded. Help > Update BurnWorks checks any time."); ui.end_row(); }
                if shows("job log save job log write a line for each finished job to documentsburnworks job log.csv (date, project, layer settings). kept on this pc only.") { ui.label("Job log"); ui.checkbox(&mut p.job_log, "Save Job Log").on_hover_text("Write a line for each finished job to Documents\\BurnWorks job log.csv (date, project, layer settings). Kept on this PC only."); ui.end_row(); }
                if shows("svg without units auto-detect 72 dpi for illustrator files that give no units, otherwise 96 dpi 96 dpi (inkscape) 72 dpi (illustrator)") { ui.label("SVG without units"); ui.horizontal(|ui| { ui.radio_value(&mut p.svg_dpi, 0, "Auto-detect").on_hover_text("72 DPI for Illustrator files that give no units, otherwise 96 DPI"); ui.radio_value(&mut p.svg_dpi, 1, "96 DPI (Inkscape)"); ui.radio_value(&mut p.svg_dpi, 2, "72 DPI (Illustrator)"); }); ui.end_row(); }
                if shows("print line width printing the width of the lines when printing ctrl+p thicker lines are easier to see on paper mm") { ui.label("Print line width"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.print_line).range(0.01..=5.0).speed(0.01).max_decimals(2).suffix(" mm")).on_hover_text("How thick lines are on paper when printing (File > Print). Thicker lines are easier to see; the design's size does not change."); ui.end_row(); }
                if shows("print size actual size fit to page printing scale the design printed at its real size, or made to fill the page") { ui.label("Print size"); ui.horizontal(|ui| { ui.radio_value(&mut p.print_fit, false, "Actual size").on_hover_text("Printed at its real size, for templates and Print and Cut (set the print dialog to 100% / Actual size)"); ui.radio_value(&mut p.print_fit, true, "Fit to page").on_hover_text("Made as big as the page allows, for a preview or proof"); }); ui.end_row(); }
                if shows("dxf units inches centimeters feet meters kilometers microns millimeters millimeters centimeters inches feet meters kilometers microns the unit a dxf file is in when it does not say auto-detect units if possible use the unit the dxf file names, when it names one") { ui.label("DXF units"); ui.horizontal(|ui| { egui::ComboBox::from_id_salt("dxf-unit").selected_text(match p.dxf_unit { u if u == 25.4 => "Inches", u if u == 10.0 => "Centimeters", u if u == 304.8 => "Feet", u if u == 1000.0 => "Meters", u if u == 1_000_000.0 => "Kilometers", u if u == 0.001 => "Microns", _ => "Millimeters" }).show_ui(ui, |ui| for (v, n) in [(1.0, "Millimeters"), (10.0, "Centimeters"), (25.4, "Inches"), (304.8, "Feet"), (1000.0, "Meters"), (1_000_000.0, "Kilometers"), (0.001, "Microns")] { ui.selectable_value(&mut p.dxf_unit, v, n); }).response.on_hover_text("The unit a DXF file is in when it does not say"); ui.checkbox(&mut p.dxf_auto, "Auto-detect units if possible").on_hover_text("Use the unit the DXF file names, when it names one"); }); ui.end_row(); }
                if shows("mouse wheel invert zoom direction roll the wheel the other way to zoom in zoom scroll") { ui.label("Mouse wheel"); ui.checkbox(&mut p.invert_wheel, "Invert zoom direction").on_hover_text("Roll the wheel the other way to zoom in"); ui.end_row(); }
                if shows("laser panel at start cut selected graphics on default state of cut selected graphics use selection origin on default state of use selection origin") { ui.label("Laser panel at start"); ui.vertical(|ui| { ui.checkbox(&mut p.cut_selected, "Cut Selected Graphics on").on_hover_text("Default state of Cut Selected Graphics"); ui.checkbox(&mut p.use_sel_origin, "Use Selection Origin on").on_hover_text("Default state of Use Selection Origin"); }); ui.end_row(); }
                let every = |ui: &mut egui::Ui, v: &mut f64, enabled: bool, what: &str| {
                    ui.add_enabled_ui(enabled, |ui| {
                        let mut auto = *v == 0.0;
                        if ui.checkbox(&mut auto, "Automatic").on_hover_text(format!("BurnWorks picks the {what} to suit the zoom")).changed() { *v = if auto { 0.0 } else { 10.0 }; }
                        if !auto { crate::ui::feel::num(ui, egui::DragValue::new(v).range(0.1..=1000.0).speed(0.5).prefix("every ").len_unit()); }
                    });
                };
                if shows("rulers show rulers along the top and left of the design area, in mm from the laser's 0. they always number 0 and the far edge of the bed. number spacing") { ui.label("Rulers"); ui.horizontal(|ui| { ui.checkbox(&mut p.rulers, "Show").on_hover_text("Rulers along the top and left of the design area, in mm from the laser's 0. They always number 0 and the far edge of the bed."); let on = p.rulers; every(ui, &mut p.ruler_step, on, "number spacing"); }); ui.end_row(); }
                if shows("when zoomed out, numbers are spaced further apart so they stay readable.") { ui.label(""); ui.weak("When zoomed out, numbers are spaced further apart so they stay readable."); ui.end_row(); }
                if shows("grid show lines across the bed to help place shapes. they are never burned. grid size snap") { ui.label("Grid"); ui.horizontal(|ui| { ui.checkbox(&mut p.grid, "Show").on_hover_text("Lines across the bed to help place shapes. They are never burned."); let on = p.grid; every(ui, &mut p.grid_step, on, "grid size"); }); ui.end_row(); }
                if shows("snap to grid when on, new points, shapes, moves and sizing land on the grid (at the grid size above, even if fewer lines are drawn). off: shapes go exactly where you put them.") { ui.label(""); ui.checkbox(&mut p.snap, "Snap to grid").on_hover_text("When on, new points, shapes, moves and sizing land on the grid (at the grid size above, even if fewer lines are drawn). Off: shapes go exactly where you put them."); ui.end_row(); }
                if shows("automatic guidelines smart guides alignment line up edges middles while dragging moving shapes pink lines") { ui.label(""); ui.checkbox(&mut p.smart_guides, "Automatic guidelines").on_hover_text("While shapes are dragged, their edges and middle jump into line with other shapes and the bed (within 8 pixels), and a pink line shows what they line up with. Hold Alt to move freely."); ui.end_row(); }
                if shows("snap to objects while drawing, points jump to nearby corners, line ends and shape centres (within 10 pixels on screen)") { ui.label(""); ui.checkbox(&mut p.snap_objects, "Snap to objects").on_hover_text("While drawing, points jump to nearby corners, line ends and shape centres; when moving, the middle of what you move jumps to another shape's middle (within 10 pixels on screen)"); ui.end_row(); }
                if shows("line angle show the angle while drawing lines the line tool shows the direction of the next line in degrees: 0 straight up, 90 right, 180 down, 270 left. shift: 5 degree steps, ctrl: 10 degree steps degrees bearing direction snap") { ui.label("Line angle"); ui.checkbox(&mut p.line_angle, "Show the angle while drawing lines").on_hover_text("The line tool shows the direction of the next line in degrees, by the mouse and above the last point: 0 straight up, 90 right, 180 down, 270 left. Hold Shift for 5 degree steps, Ctrl for 10 degree steps."); ui.end_row(); }
                if shows("line length show the length while drawing lines the line tool shows the length of the line being drawn beside its middle, clear of the line measure size distance") { ui.label("Line length"); ui.checkbox(&mut p.line_length, "Show the length while drawing lines").on_hover_text("The line tool shows the length of the line being drawn beside its middle, clear of the line."); ui.end_row(); }
                if shows("shape measurements show measurements while drawing shapes width height diameter radius side length rectangle square circle ellipse polygon star measure size") { ui.label("Shape measurements"); ui.checkbox(&mut p.shape_measure, "Show measurements while drawing shapes").on_hover_text("While a shape is drawn: a rectangle or ellipse shows its width and height beside its sides, a circle its diameter (Ø) and radius (r), a polygon its side and radius, a star its outer and inner radius."); ui.end_row(); }
                if shows("steady release moving shapes drag slip let go mouse button jumps moves a little nudge precise placement") { ui.label("Steady release"); ui.checkbox(&mut p.steady_release, "Undo a slip when letting go of a dragged shape").on_hover_text("If the pointer stood still and then moved only a few pixels just as the mouse button came up, the shapes go back to where they were before that slip."); ui.end_row(); }
                if shows("move keys hint shift straight ctrl+shift fine slow enter lock esc put back dragging shapes") { ui.label("Move keys"); ui.checkbox(&mut p.move_hints, "Show the keys while dragging shapes").on_hover_text("Along the bottom of the design while shapes are dragged: Shift moves them straight, Ctrl+Shift moves them a tenth as far as the mouse, Enter locks them where they are, Esc puts them back."); ui.end_row(); }
                if shows("cursor guide lines through the mouse pointer thin lines across the design area through the pointer, marked on the rulers, so you can line things up by eye.") { ui.label("Cursor"); ui.checkbox(&mut p.guide, "Guide lines through the mouse pointer").on_hover_text("Thin lines across the design area through the pointer, marked on the rulers, so you can line things up by eye."); ui.end_row(); }
                if shows("cut order inner shapes first reduce travel") { ui.label("Cut order"); ui.vertical(|ui| { ui.checkbox(&mut p.inner_first, "Inner shapes first"); ui.checkbox(&mut p.reduce_travel, "Reduce travel"); }); ui.end_row(); }
            }));
            ui.weak("Saved on this PC for next time. Safety settings (100% limit, STOP, the job checker) cannot be changed.");
        });
        if p != self.prefs && p.valid() { self.prefs = p; self.apply_prefs(); save_json("settings.json", &self.prefs); }
        self.settings_find = find;
        if show_start { self.show_panel(P_LASER); }
        if !open { self.win_settings = false; self.settings_find.clear(); }
    }

    pub(super) fn apply_prefs(&mut self) {
        let p = self.prefs.clone();
        // A framing power above 0.5% set this session is kept until BurnWorks closes; otherwise the saved one is used.
        if self.frame_power <= 0.5 { self.frame_power = p.frame_power.clamp(0.0, 0.5); }
        self.jog = p.jog; self.jog_speed = p.jog_speed; self.zjog = p.zjog; self.tab_size = p.tab_size; self.filled = p.filled; self.inner_first = p.inner_first; self.reduce_travel = p.reduce_travel;
        self.tstyle.height = p.text_height; self.tstyle.font = p.text_font;
        super::units::set_per_sec(p.speed_per_sec);
        super::units::set_inch(p.inches);
        super::actions::set_keys(&p.hotkeys);
        files::set_import(p.svg_dpi, p.dxf_unit, p.dxf_auto);
    }
}
