//! The window.

use crate::doc::*;
use crate::laser::{ports, Cmd, Laser, Snap};
use burnworks_core::checker::{CheckedJob, Pt};
use burnworks_core::grbl::State;
use burnworks_core::power::{MaxS, Power};
use burnworks_job::make::{make, MakeError};
use burnworks_job::model::*;
use burnworks_job::picture::TraceSettings;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::path::{Path as FsPath, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use crate::files;
use crate::icons::{self, Icon};
use units::Len;
#[path = "actions.rs"]
mod actions;
#[path = "edit_tools.rs"]
mod edit_tools;
#[path = "picsel_ui.rs"]
pub mod picsel_ui;
#[path = "sketch_ui.rs"]
pub mod sketch_ui;
#[path = "checkup.rs"]
pub mod checkup;
#[path = "makers.rs"]
pub mod makers;
#[path = "products.rs"]
pub mod products;
#[path = "export_win.rs"]
mod export_win;
#[path = "job_tools.rs"]
mod job_tools;
#[path = "panels.rs"]
mod panels;
#[path = "coach.rs"]
mod coach;
#[path = "update.rs"]
mod update;
#[path = "device.rs"]
mod device;
#[path = "camera.rs"]
pub mod camera;
#[path = "finish.rs"]
mod finish;
#[path = "notices.rs"]
mod notices;
#[path = "mcp_ui.rs"]
mod mcp_ui;
#[path = "cut_tools.rs"]
mod cut_tools;
#[path = "trace_ui.rs"]
mod trace_ui;
#[path = "run_gcode.rs"]
mod run_gcode;
#[path = "tray.rs"]
pub mod tray;
#[path = "split_plates.rs"]
pub mod split_plates;
#[cfg(windows)]
#[path = "filewin.rs"]
mod filewin;
#[path = "tips.rs"]
mod tips;
#[path = "readybar.rs"]
mod readybar;
#[path = "help.rs"]
pub mod help;
#[path = "mattest.rs"]
pub mod mattest;
#[path = "analyzer.rs"]
pub mod analyzer;
#[path = "preview_pic.rs"]
mod preview_pic;
#[path = "screen_lines.rs"]
mod screen_lines;
#[path = "analyzer_ui.rs"]
pub mod analyzer_ui;
#[path = "power.rs"]
pub mod power;
#[path = "units.rs"]
pub mod units;


















#[path = "interval.rs"]
pub mod interval;
#[path = "resume_ui.rs"]
pub mod resume_ui;
#[path = "queue.rs"]
pub mod queue;
#[path = "webmon_ui.rs"]
pub mod webmon_ui;
#[path = "build_plates.rs"]
pub mod build_plates;
#[path = "reopen.rs"]
pub mod reopen;
#[path = "autosave.rs"]
pub mod autosave;
#[path = "view.rs"]
mod view;
#[path = "moving.rs"]
pub mod moving;
#[path = "photolab_ui.rs"]
mod photolab_ui;
#[path = "dock.rs"]
mod dock;
#[path = "bars.rs"]
mod bars;
#[path = "pecker_ui.rs"]
mod pecker_ui;
#[path = "k40_ui.rs"]
mod k40_ui;
#[path = "ai_ui.rs"]
mod ai_ui;
#[path = "cc_setup.rs"]
mod cc_setup;
#[path = "import_ask.rs"]
mod import_ask;
#[path = "galvo_ui.rs"]
mod galvo_ui;
#[path = "galvo_wizard.rs"]
pub mod galvo_wizard;
pub use galvo_ui::GalvoPrefs;
#[path = "pictures_ui.rs"]
mod pictures_ui;
#[path = "trace_canvas.rs"]
mod trace_canvas;
#[path = "measure_ui.rs"]
mod measure_ui;
#[path = "tool_order.rs"]
mod tool_order;
#[path = "bar_order.rs"]
mod bar_order;
#[path = "beginner.rs"]
pub mod beginner;
#[path = "guides.rs"]
pub mod guides;
#[path = "jobsteps.rs"]
pub mod jobsteps;
#[path = "feel.rs"]
pub mod feel;
#[path = "live_adjust.rs"]
pub mod live_adjust;
#[path = "pwm_freq.rs"]
pub mod pwm_freq;
#[path = "shape_measure.rs"]
pub mod shape_measure;
#[path = "rotary_calc.rs"]
pub mod rotary_calc;
#[path = "release_notes.rs"]
mod release_notes; use feel::Fits;
#[path = "menu_places.rs"]
mod menu_places;
#[path = "align_dots.rs"]
mod align_dots;
#[path = "pieces_ui.rs"]
pub mod pieces_ui;
pub use camera::{apply_h, homography};



use actions::{Act, BARS, BARS_ON, LOWER, PANELS, PANELS_ON, P_CONSOLE, P_CUTS, P_LASER, P_MOVE};

pub const STOP_SIZE: Vec2 = Vec2::new(190.0, 54.0);
/// Real lasers can be locked until the real-laser safety checks are done.
pub const REAL_LASER_UNLOCKED: bool = true;
const RED: Color32 = Color32::from_rgb(214, 30, 30);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Select, Pen, Rect, Ellipse, Circle, Polygon, Star, DualStar, Text, Nodes, Trim, Tabs, Measure, Knife, Eraser, Freehand, TwoPoint, Warp, Deform, PositionLaser, Tangent, Notch, Spline, Arc3, SketchLine, SketchEdit, SketchTrim, SketchExtend, Wand, Lasso, PolyLasso, Magnet, BoxSel }

#[derive(Clone, Copy)]
/// Turn: the middle, the angle where the drag began, and how far the shapes have been turned so far.
/// Bend(text, its bend when the drag started, the mouse height then in mm).
enum Drag { Move(Pt), Box(Pt), Draw(Pt), Size(usize, [f64; 4]), Turn(Pt, f64, f64), Shear(bool, Pt, Pt), Bend(usize, f64, f64) }

pub struct App {
    pub ed: Editor,
    pub laser: Option<Laser>,
    pub tool: Tool,
    layer: usize,
    edit_layer: Option<usize>,
    port: String,
    baud: u32,
    port_list: Vec<String>,
    center: Pt,
    zoom: f32,
    fitted: bool,
    drag: Option<Drag>,
    /// The Move drag under way: Shift, Ctrl+Shift, Enter, Esc and the steady release (moving.rs).
    mv: moving::Move,
    kept: bool,
    pen: Vec<Pt>,
    mouse: Pt,
    sides: u32,
    start: usize,
    anchor: Pt,
    origin: Pt,
    only_sel: bool,
    use_z: bool,
    material: f64,
    air_code: u8,
    rotary: usize,
    rot_turn: f64,
    rot_dia: f64,
    rot_axis: char,
    /// Device start and end scripts, sent before and after every job (laser off only; see gate::script_line).
    gc_start: String,
    gc_end: String,
    jog: f64,
    jog_speed: f64,
    console: String,
    /// Which panel is showing in the upper and lower dock groups on the right.
    pub tab_up: usize,
    pub tab_down: usize,
    working: Option<Receiver<Result<CheckedJob, MakeError>>>,
    /// Skip & Rework pieces (pieces_ui.rs): the piece map on its way with the job being made, the one made with the
    /// job in the Start window, the job burning (or last burned) in pieces, and the click menu on a piece.
    pieces_rx: Option<Receiver<pieces_ui::PieceMade>>,
    pieces_ready: Option<pieces_ui::PieceMade>,
    pieces: Option<pieces_ui::PieceRun>,
    piece_menu: Option<(usize, Pos2)>,
    /// The galvo lens set-up wizard, while open (galvo_wizard.rs).
    galvo_wizard: Option<galvo_wizard::Wizard>,
    pub ready: Option<CheckedJob>,
    checked: [bool; 3],
    /// Start window: the project notes were ticked as read (when they are set to show before Start).
    notes_read: bool,
    pub message: Option<String>,
    num: [f64; 5],
    file: Option<PathBuf>,
    browser: Option<Browser>,
    /// Windows' own file window, while it is open; and the 100% question asked before saving a laser file.
    #[cfg(windows)]
    native: Option<filewin::Native>,
    #[cfg(windows)]
    power_ask: Option<filewin::PowerAsk>,
    dir: PathBuf,
    ask: Option<After>,
    pub quit: bool,
    s100: f64,
    textures: Vec<(std::sync::Arc<Vec<u8>>, egui::TextureHandle)>,
    previews: Vec<(Prev, egui::TextureHandle)>,
    adj_win: Option<usize>,
    /// The Photo Lab window, while it is open (photolab_ui.rs).
    photolab: Option<photolab_ui::Lab>,
    /// The Photo Lab's steps when it last closed, to start from next time.
    photolab_last: Option<crate::photolab::Workflow>,
    adj_kept: bool,
    trace_win: Option<usize>,
    trace_set: TraceSettings,
    trace_prev: Option<(usize, TraceSettings, Adjust, Vec<Path>)>,
    trace_ui: trace_ui::TraceUi,
    /// Where files dropped now land, in the window (tests only; otherwise Windows is asked).
    drop_at: Option<Pos2>,
    /// Align with Dots (align_dots.rs): Some while its dots show; true once a shape was clicked to line up with.
    align_dots: Option<bool>,
    /// Where its dots were on screen in the last frame.
    align_spots: Vec<align_dots::Dot>,
    /// Knife, Eraser and Freehand (cut_tools.rs).
    cut: cut_tools::CutTools,
    /// Window menu: which toolbars and panels are shown.
    pub bars: [bool; 11],
    pub panels: [bool; 13],
    pub side_hidden: bool,
    title: String,
    pan: bool,
    flash: Option<(usize, std::time::Instant)>,
    view: Vec2,
    win_move: bool,
    win_rotary: bool,
    win_device: bool,
    win_machine: bool,
    move_by: (f64, f64),
    lock_aspect: bool,
    num_anchor: Pt,
    /// Status bar: allow moving, sizing and turning with the mouse.
    allow: [bool; 3],
    show_all: bool,
    recent: Vec<PathBuf>,
    layer_clip: Option<Layer>,
    goto: Pt,
    rotary_kind: usize,
    /// Z jog distance and speed.
    zjog: (f64, f64),
    filled: bool,
    fill_cache: Vec<Option<(Obj, Vec<[Pt; 3]>)>>,
    /// The lines of each shape as last drawn.
    line_cache: Vec<Option<screen_lines::Kept>>,
    tool_win: Option<Act>,
    tp: ToolParams,
    pub(crate) depth: Option<crate::depthmap::DepthWin>,
    web_tools: Vec<(String, String)>,
    new_tool: (String, String),
    /// Text Options: the style for new text, and the text being edited.
    tstyle: crate::text::TextStyle,
    text_win: Option<usize>,
    text_kept: bool,
    font_find: String,
    /// The font list was just used: Up and Down change the font (and do not move the selection).
    pub(crate) font_keys: bool,
    /// The Ruida laser-off connection test running in the background: its report arrives here.
    pub(crate) ruida_test: Option<std::sync::mpsc::Receiver<String>>,
    /// Font name previews drawn so far (None: the font draws nothing for its name).
    font_prev: std::collections::HashMap<String, Option<egui::TextureHandle>>,
    node_sel: Option<(usize, usize, usize)>,
    node_drag: bool,
    measure: Option<(Pt, Pt)>,
    /// Measure by clicks: the first point, until the second click.
    measure_pick: Option<Pt>,
    /// The real length typed for "Scale picture to match", in mm.
    measure_real: f64,
    /// Rearrange buttons (tool column): on, and the button being dragged (group, place).
    arrange: bool,
    arrange_drag: Option<(usize, usize)>,
    /// The Main or Arrange button being dragged to a new place (see bar_order.rs).
    main_drag: Option<String>,
    pic_name: Option<pictures_ui::Naming>,
    /// The AI chat bar (ai_ui.rs).
    ai: ai_ui::AiChat,
    /// The question after importing a project layer that fills and then outlines (import_ask.rs).
    import_ask: Option<import_ask::Ask>,
    two: Vec<Pt>,
    tab_size: f64,
    shear: bool,
    /// Warp or Deform in progress: grid size, box, handles, shapes before bending, handle being dragged.
    bend: Option<(usize, [f64; 4], Vec<Pt>, Vec<(usize, Obj)>, Option<usize>)>,
    preview: Option<job_tools::Preview>,
    preview_rx: Option<Receiver<Result<(Vec<crate::jobsim::Move>, Vec<f64>), MakeError>>>,
    inner_first: bool,
    reduce_travel: bool,
    last_frame: Option<[f64; 4]>,
    show_last: bool,
    tpl_name: String,
    library: Vec<panels::MatEntry>,
    lib_sel: Option<usize>,
    lib_form: (String, f64, String),
    macros: Vec<panels::Macro>,
    vt: panels::VarText,
    browser_csv: bool,
    prefs: panels::Prefs,
    win_settings: bool,
    /// AI agents (local MCP server, mcp_ui.rs) and its window.
    agents: mcp_ui::Agents,
    win_agents: bool,
    sel_origin: bool,
    page_name: String,
    file_list: Vec<PathBuf>,
    list_sel: Option<usize>,
    devices: Vec<device::Device>,
    device_name: String,
    device_form: String,
    found_ports: Vec<(String, String)>,
    win_devices: bool,
    mset_edit: std::collections::BTreeMap<u32, String>,
    win_center: bool,
    center_pts: Vec<Pt>,
    positions: Vec<(String, f64, f64)>,
    pos_sel: Option<usize>,
    pos_name: String,
    /// Where the laser goes after a job: 0 stay, 1 bed zero, 2 User Origin, 3 the saved finish position.
    finish: usize,
    finish_at: Pt,
    /// Finished burns already dealt with (finish position, job log, plate ticked); see `Snap::burns_done`.
    burns_seen: u64,
    /// The last job ran at another speed or power than its layers say (changed during the job): offered to save.
    pub(crate) ran_at: Option<live_adjust::RanAt>,
    /// Machine Settings' new laser PWM frequency (Hz), before it is written.
    pub(crate) pwm_want: f64,
    /// The job time: estimate before Start, progress and time left while it runs.
    job_clock: Option<crate::jobtime::JobClock>,
    start_clock: Option<crate::jobtime::JobClock>,
    job_learned: crate::jobtime::Learned,
    job_seen: bool,
    last_job: Option<String>,
    /// The window was minimised while the laser ran and brought itself back.
    came_back: bool,
    /// Start window: the hand-switched air pump is on (asked only when a layer uses Air).
    pump_on: bool,
    cam: camera::Cam,
    cam_tex: Option<(f64, egui::TextureHandle)>,
    cam_overlay_tex: Option<egui::TextureHandle>,
    pc_design: [Option<Pt>; 2],
    pc_laser: [Option<Pt>; 2],
    /// Print and Cut: 0 off, 1 align to targets, 2 align without scaling.
    pc_mode: usize,
    pc_win: bool,
    debug_draw: bool,
    debug_log: bool,
    debug_path: Option<PathBuf>,
    logged: usize,
    win_stats: bool,
    win_guide: bool,
    win_keys: bool,
    /// Explanations waiting for you to read (newest first), and how many laser log lines have been looked at.
    notices: Vec<notices::Notice>,
    notice_seen: u64,
    /// Run G-code: the file waiting for your go-ahead, and the safety ticks.
    run_g: Option<(String, Vec<String>)>,
    run_checks: [bool; 4],
    /// Frame with the laser on at this power (%); 0 frames with the laser off.
    frame_power: f64,
    /// Tangent Circle: the circles that touch all three selected circles, shown in light red until one is picked.
    tangents: Vec<(Pt, f64)>,
    /// Live camera: the running camera, the cameras found, and which one is picked.
    live: Option<crate::livecam::Live>,
    cam_list: Vec<(u32, String)>,
    cam_pick: usize,
    /// Network cameras (listed after the USB ones in the camera list).
    net: crate::netcam::NetUi,
    /// Tool trays: Art Library, Outline Objects from Photo, tutorials, plates.
    tray: tray::Tray,
    /// Where each side panel sits (see dock.rs). None: the usual layout, made when next drawn.
    dock: Option<dock::Layout>,
    /// The panels last asked for through tab_up and tab_down, so a new request is noticed.
    dock_asked: (usize, usize),
    /// The arrangement as last saved, so it is saved again only when it changes.
    dock_saved: String,
    /// The window place last saved in window.json.
    window_saved: Option<crate::window_place::Place>,
    /// Where the right mouse button went down on the design (for the right-click menu).
    rpress: Option<Pos2>,
    /// Help > Release Notes (and once after a new version is installed).
    notes: release_notes::Notes,
    /// Shift is held while drawing: rectangles and ellipses come out square and round.
    square: bool,
    /// Ctrl+F: find a command, panel or setting.
    find: feel::FindBox,
    /// Settings: only the settings with this word are shown.
    settings_find: String,
    /// The Rotate box turns about one fixed point while you keep turning the same shapes.
    turn_pivot: Option<(Vec<usize>, Pt, [f64; 4])>,
    /// The panels and toolbars last saved in open.json.
    open_saved: Option<feel::OpenState>,
    /// Help > Reset to Default: the confirm screen is open.
    reset_all_ask: bool,
    /// The automatic guidelines showing while shapes are dragged (guides.rs).
    guides: Vec<guides::Guide>,
    /// The box of the job last framed (design coordinates), and the job steps ticked in the Start window (jobsteps.rs).
    framed: Option<[f64; 4]>,
    step_ticks: [bool; 4],
    ready_framed: bool,
    /// Set Home Here: the question is open.
    home_ask: bool,
    /// Layer colours changed by hand, to be remembered for new designs when the mouse is let go (feel.rs).
    layers_to_keep: Vec<usize>,
    /// How many layer colours have been remembered this session.
    layers_kept: usize,
    /// The side panels' width, kept between sessions (0: never changed).
    side_width: f32,
    /// Which edge each toolbar group sits at (see bars.rs).
    bar_at: [bars::Edge; 4],
    /// The toolbar being drawn runs down a side (set while drawing it).
    bar_down: bool,
    /// The toolbar whose grip is being dragged.
    bar_drag: Option<usize>,
    /// Where each toolbar's grip was last drawn (for tests).
    grips: [Rect; 4],
    /// The side panels are on the left instead of the right.
    side_left: bool,
    /// STOP outside BurnWorks's window (burnworks-stop) while the laser may be on; None the rest of the time.
    outside: Option<burnworks_stop::Guard>,
    /// "Keep STOP on top of other programs": back on at every laser start.
    keep_on_top: bool,
    /// Presses of the outside STOP (counted on its own thread), and how many the main window has dealt with.
    outside_pressed: std::sync::Arc<std::sync::atomic::AtomicU64>,
    outside_seen: u64,
    /// How many times the outside STOP was started (for tests).
    outside_starts: u32,
    /// Help > Getting Started, Reference and Tips.
    help: help::Help,
    /// The Material Test window, your saved test presets, and what the Start window shows for a test job.
    pub mt: mattest::State,
    pub mt_user: Vec<(String, mattest::MatTest)>,
    pub it: interval::State,
    /// Laser Tools > Material Analyzer.
    pub an: analyzer_ui::State,
    /// Continue after STOP, with Align.
    pub al: resume_ui::Align,
    pub ready_info: Option<Vec<String>>,
    pub ready_air: bool,
    /// The layer settings window shows its Advanced page.
    layer_adv: bool,
    /// Device Settings page; your own Start-window checklist ticks; Auto-Home already sent on this connection.
    dev_page: usize,
    /// Rotary Setup: flip the job up-down for a rotary that turns the other way.
    pub rot_mirror: bool,
    /// Trace Image: delete the picture once traced.
    trace_del: bool,
    /// Boolean Assistant previews, kept until the selection or design changes.
    bool_cache: Option<((Vec<usize>, usize, usize), Option<([f64; 4], Vec<Vec<Vec<Pt>>>)>)>,
    /// Frame continuously: the outline to go round again, and when the last round was sent.
    pub frame_again: Option<(Vec<Pt>, std::time::Instant)>,
    /// Auto-save: when the last copy was written; a copy left from last time, to offer.
    autosaved: std::time::Instant, recover: Vec<PathBuf>,
    /// Held while BurnWorks runs, so another window of it leaves this one's auto-saved copies alone.
    auto_lock: Option<std::fs::File>,
    /// Build plate tabs (build_plates.rs).
    pub plates: build_plates::Plates,
    /// The list of open projects for the next start (reopen.rs).
    reopen: Option<reopen::Reopen>,
    /// Edit Hotkeys window: search text, only-with-keys filter, chosen command, waiting for a key press, last note.
    hk_search: String, hk_only: bool, hk_sel: Option<Act>, hk_listen: bool, hk_note: Option<String>,
    extra_checked: Vec<bool>,
    /// Start window: play the tune (Device Settings) when this job finishes; and whether the running job will.
    play_tune: bool,
    tune_armed: bool,
    /// The finishing tune, waiting for the laser to be idle after the job.
    tune_wait: Option<device::TuneWait>,
    /// Device Settings > Play it now was pressed.
    tune_test: bool,
    /// Next-step hints hidden until BurnWorks starts again (Hide for now).
    coach_hidden: bool,
    update: update::Update,
    homed: bool,
    /// Where things are on screen this frame (for Show me), and the button under the mouse (for F1).
    spots: Vec<(help::Spot, Rect)>,
    hovered: Option<Act>,
    /// Sketch tools: points clicked so far, what is picked, the Sketch and Parameters windows.
    pub sk: sketch_ui::SketchUi,
    /// The Import Check-up window (None: closed).
    pub checkup: Option<checkup::Checkup>,
    pub makers: makers::Makers,
    /// File > Export > PDF / PNG window.
    export: export_win::ExportWin,
    /// Picture selections: Magic Wand and Lasso (picsel_ui.rs).
    pub picsel: picsel_ui::PicSel,
    /// Laser Tools > Watch from Phone (webmon.rs).
    pub web: webmon_ui::WebUi,
    /// The job queue (queue.rs) and whether its window is open.
    pub queue: queue::Queue,
    pub win_queue: bool,
}

/// Settings remembered by the shape tool windows.
#[derive(Clone)]
struct ToolParams { blend_bulge: f64, blend_join: bool, sm_strength: u32, sm_corner: f64, shared_tol: f64, nest_shared: bool, corner_r: f64, corner_style: crate::corners::Style, focus_n: usize, focus_z: (f64, f64), focus_speed: f64, focus_power: f64, taper: (f64, f64), bc: crate::barcode::Barcode, slot_w: f64, slot_max: f64, bmp: f64, path_off: f64, path_in: bool, path_gap: f64, nest_gap: f64, nest_turn: bool, nest_true: bool, nest_edge: f64, nest_inner: bool, nest_pages: bool, nest_step: f64, nest_time: f64, off: f64, off_way: usize, corner: Corner, off_delete: bool, pub off_outer: bool, pub off_simplify: bool, pub slot_mode: u8, pub slot_old: f64, pub slot_tol: f64, pub smooth: u32, pub res_select: bool, pub res_group: bool, pub grid_c2c: bool, pub grid_o: GridOpts, pub circ_at: bool, pub circ_c: (f64, f64), pub along_space: Option<f64>, pub along_scale: f64, pub bmp_how: u8, cols: u32, rows: u32, gap: (f64, f64), count: u32, radius: f64, start: f64, end: f64, turn: bool, along: u32, along_turn: bool, tol: f64, mirror: f64 }
impl Default for ToolParams {
    fn default() -> Self { ToolParams { blend_bulge: 1.0, blend_join: true, sm_strength: 5, sm_corner: 60.0, shared_tol: 0.05, nest_shared: false, corner_r: 3.0, corner_style: crate::corners::Style::Round, focus_n: 11, focus_z: (-5.0, 5.0), focus_speed: 1000.0, focus_power: 20.0, taper: (70.0, 60.0), bc: Default::default(), slot_w: 3.0, slot_max: 10.0, bmp: 0.1, path_off: 0.0, path_in: false, path_gap: 0.0, nest_gap: 2.0, nest_turn: true, nest_true: true, nest_edge: 2.0, nest_inner: true, nest_pages: false, nest_step: 90.0, nest_time: 5.0, off: 5.0, off_way: 0, corner: Corner::Round, off_delete: false, off_outer: false, off_simplify: false, slot_mode: 1, slot_old: 2.0, slot_tol: 0.1, smooth: 0, res_select: true, res_group: false, grid_c2c: false, grid_o: GridOpts::default(), circ_at: false, circ_c: (200.0, 200.0), along_space: None, along_scale: 100.0, bmp_how: 1, cols: 3, rows: 2, gap: (5.0, 5.0), count: 8, radius: 30.0, start: 0.0, end: 360.0, turn: true, along: 4, along_turn: false, tol: 0.1, mirror: 90.0 } }
}

/// What a picture preview was made from; any change makes a new one.
#[derive(Clone, PartialEq)]
struct Prev { px: std::sync::Arc<Vec<u8>>, m: [f64; 4], adj: Adjust, pic: PicSettings, interval: f64, dots: bool }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do { Open, Save, Import, Svg, Dxf, Gcode, MtGcode, ItGcode, KeysExport, KeysImport, MachSave, MachOpen, DevExport, DevImport, MtExport, MtImport, Png, LibSave, LibOpen, Csv, Replace, ReplaceFit, ListAdd, BundleSave, BundleOpen, CamPhoto, CamSave, PrefsSave, PrefsOpen, Support, RunGcode, TraceFolder, ToolPhoto, ToolEmpty, ArtSave, ArtOpen, ArtAdd, DebugLog, Pdf, PngDesign, QueueAdd, LangOpen, LangSave, Model3d }
/// What to do once unsaved work has been dealt with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum After { New, Open, Quit, Recent(usize), ClosePlate }
pub struct Browser { what: Do, name: String, list: Vec<(String, bool)>, then: Option<After>, over: bool, err: Option<String> }

impl App { pub(crate) fn view_center(&self) -> Pt { self.center } }
impl Default for App {
    fn default() -> Self {
        let mut a = App {
            ed: Editor::default(), laser: None, tool: Tool::Select, layer: 0, edit_layer: None, port: String::new(), baud: 115200, port_list: ports(), center: (200.0, 200.0), zoom: 1.5, fitted: false, drag: None, mv: Default::default(), kept: false, pen: vec![], mouse: (0.0, 0.0), sides: 6,
            start: 0, anchor: (0.0, 0.0), origin: (0.0, 0.0), only_sel: false, use_z: false, material: 0.0, air_code: 0, rotary: 0, rot_turn: 360.0, rot_dia: 50.0, rot_axis: 'Y', gc_start: String::new(), gc_end: String::new(), jog: 10.0, jog_speed: 1500.0, console: String::new(), tab_up: P_CUTS, tab_down: P_LASER, working: None, pieces_rx: None, pieces_ready: None, pieces: None, piece_menu: None, galvo_wizard: None, ready: None, checked: [false; 3], notes_read: false, message: None, num: [0.0; 5], file: None, browser: None, #[cfg(windows)] native: None, #[cfg(windows)] power_ask: None, dir: home(), ask: None, quit: false, s100: 0.0, textures: vec![], previews: vec![], adj_win: None, photolab: None, photolab_last: None, adj_kept: false, trace_win: None, trace_set: TraceSettings::default(), trace_prev: None, trace_ui: Default::default(), drop_at: None, align_dots: None, align_spots: vec![], cut: Default::default(), bars: BARS_ON, panels: PANELS_ON, side_hidden: false, title: String::new(),
            pan: false, flash: None, view: Vec2::new(800.0, 600.0), win_move: false, win_rotary: false, win_device: false, win_machine: false, move_by: (10.0, 0.0),
            lock_aspect: true, num_anchor: (0.5, 0.5), allow: [true; 3], show_all: false, recent: load_recent(), layer_clip: None, goto: (0.0, 0.0), rotary_kind: 1, zjog: (1.0, 300.0), filled: false, fill_cache: vec![], line_cache: vec![], tool_win: None, tp: ToolParams::default(), web_tools: load_web_tools(), new_tool: (String::new(), "https://".into()), tstyle: Default::default(), text_win: None, text_kept: false, font_find: String::new(), node_sel: None, node_drag: false, measure: None, measure_pick: None, measure_real: 50.0, arrange: false, arrange_drag: None, main_drag: None, pic_name: None, ai: Default::default(), import_ask: None, two: vec![], tab_size: 0.5, shear: false, bend: None, preview: None, preview_rx: None, inner_first: true, reduce_travel: true, last_frame: None, show_last: false, tpl_name: String::new(),
            library: panels::load_json("materials.json"), lib_sel: None, lib_form: ("Plywood".into(), 3.0, "Cut".into()), macros: panels::load_json("macros.json"), vt: Default::default(), browser_csv: false, prefs: panels::Prefs::load(), win_settings: false, agents: Default::default(), win_agents: false, sel_origin: false, page_name: String::new(), file_list: panels::load_json("filelist.json"), list_sel: None,
            devices: panels::load_json("devices.json"), device_name: String::new(), device_form: String::new(), found_ports: vec![], win_devices: false, mset_edit: Default::default(), win_center: false, center_pts: vec![], positions: panels::load_json("positions.json"), pos_sel: None, pos_name: String::new(), finish: 1, finish_at: (0.0, 0.0), burns_seen: 0, ran_at: None, pwm_want: 1000.0, job_clock: None, start_clock: None, job_learned: panels::load_json::<crate::jobtime::Learned>(crate::jobtime::FILE).current(), job_seen: false, last_job: None, came_back: false, pump_on: false,
            cam: camera::Cam { opacity: 0.6, bed: [(0.0, 0.0), (400.0, 0.0), (400.0, 400.0), (0.0, 400.0)], ..Default::default() }, cam_tex: None, cam_overlay_tex: None, pc_design: [None; 2], pc_laser: [None; 2], pc_mode: 0, pc_win: false, debug_draw: false, debug_log: false, debug_path: None, logged: 0, win_stats: false, win_guide: false, win_keys: false, notices: vec![], notice_seen: 0, run_g: None, run_checks: [false; 4], frame_power: 0.0, tangents: vec![], live: None, cam_list: vec![], cam_pick: 0, net: Default::default(), tray: Default::default(), dock_asked: (usize::MAX, usize::MAX), dock_saved: String::new(), window_saved: crate::window_place::load(), open_saved: None, rpress: None, notes: Default::default(), square: false, find: Default::default(), settings_find: String::new(), turn_pivot: None, reset_all_ask: false, depth: None, font_keys: false, ruida_test: None, font_prev: Default::default(), guides: vec![], framed: None, step_ticks: [false; 4], ready_framed: false, home_ask: false, layers_to_keep: vec![], layers_kept: 0, side_width: feel::load_side_width(), bar_at: bars::load(), bar_down: false, bar_drag: None, grips: [Rect::NOTHING; 4], side_left: bars::load_side_left(), outside: None, keep_on_top: true, outside_pressed: Default::default(), outside_seen: 0, outside_starts: 0, dock: dock::load(),
            coach_hidden: false, update: Default::default(), help: Default::default(), spots: vec![], hovered: None, mt: Default::default(), mt_user: vec![], it: Default::default(), an: analyzer_ui::State::load(), al: Default::default(), ready_info: None, ready_air: false, layer_adv: false, dev_page: 1, rot_mirror: false, trace_del: false, bool_cache: None, frame_again: None, autosaved: std::time::Instant::now(), recover: vec![], auto_lock: None, plates: Default::default(), reopen: None, hk_search: String::new(), hk_only: false, hk_sel: None, hk_listen: false, hk_note: None, extra_checked: vec![], play_tune: false, tune_armed: false, tune_wait: None, tune_test: false, homed: false, sk: Default::default(), checkup: None, makers: Default::default(), picsel: Default::default(), export: Default::default(), web: Default::default(), queue: queue::Queue::load(), win_queue: false,
        };
        a.apply_prefs();
        a.restore_open_state();
        a.tstyle.welded = true;
        a.apply_layer_defaults();
        a.autosave_check();
        a.apply_start_prefs();
        if let Some(d) = a.devices.iter().find(|d| d.name == a.prefs.default_device).cloned() { a.use_device(&d); }
        crate::text::set_vars(a.vt.vars());
        a
    }
}

/// Shapes marked as holes (Arrange > Make Hole) are drawn grey, like Tinkercad's holes, whatever their layer.
pub fn hole_color(light: bool) -> Color32 { if light { Color32::from_gray(110) } else { Color32::from_gray(175) } }

pub fn layer_color(i: usize) -> Color32 {
    if i == T1 { return Color32::from_rgb(255, 140, 60); }
    if i == T1 + 1 { return Color32::from_rgb(70, 170, 230); }
    let h = (i as f32 * 0.618_034) % 1.0;
    let v = [0.95, 0.75, 0.9][i % 3];
    egui::ecolor::Hsva::new(h, 0.72, v, 1.0).into()
}

impl eframe::App for App {
    // Runs even when nothing is drawn, so the STOP key is always watched.
    fn logic(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.keys_stop(ctx);
        crate::lang::fonts_tick(ctx);
        self.web_tick(ctx);
        self.keep_stop_on_screen(ctx);
        self.update_tick();
        let closing = ctx.input(|i| i.viewport().close_requested());
        // Never closes while the laser may be on (also when Setup asks BurnWorks to close for an update).
        if (closing || self.quit) && self.snap().may_be_on {
            if closing { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
            self.quit = false;
            self.message = Some("BurnWorks will not close while the laser may be on.\nHow to fix it: let the job finish (or press STOP), then close BurnWorks again.".into());
        } else if closing && !self.quit && self.ask.is_some() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); }
        else if closing && !self.quit && self.show_unsaved() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.ask = Some(After::Quit); }
        else if self.quit || closing { self.keep_plates_now(); self.autosave_clear(); }
        if self.quit { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        ctx.request_repaint_after(std::time::Duration::from_millis(50)); }
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) { self.draw(ui); }
    fn on_exit(&mut self) { self.laser = None; }
}

impl App {
    fn snap(&self) -> Snap { self.laser.as_ref().map(|l| l.snap()).unwrap_or_default() }
    pub fn stop(&mut self) { if let Some(l) = &self.laser { l.stop(); } self.ready = None; self.working = None; self.frame_again = None; }

    /// F9 always stops. Esc stops whenever the laser may be on or moving.
    fn keys_stop(&mut self, ctx: &egui::Context) {
        let s = self.snap();
        let (f9, esc) = ctx.input(|i| (i.key_pressed(Key::F9), i.key_pressed(Key::Escape)));
        if f9 || (esc && (s.may_be_on || s.busy)) { self.stop(); }
        else if esc && matches!(self.drag, Some(Drag::Move(_))) { self.cancel_move(); }
        else if esc && !ctx.memory(|m| m.focused().is_some()) && (self.picsel_esc() || self.cut_esc() || self.align_dots_esc()) {}
        else if esc && self.tool != Tool::Select && !ctx.memory(|m| m.focused().is_some()) { self.tool = Tool::Select; self.drag = None; }
    }

    /// Esc while shapes are being dragged: they go back to where the drag began.
    fn cancel_move(&mut self) {
        let t = self.mv.total;
        if t.0 != 0.0 || t.1 != 0.0 { self.ed.transform(&[1.0, 0.0, 0.0, 1.0, -t.0, -t.1]); }
        self.mv = moving::Move::default();
        self.drag = None;
    }

    /// Everything on screen. STOP comes last, on top of all of it.
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Ctrl+- and Ctrl+= zoom the design (Zoom Out / Zoom In), never the size of the whole window's text.
        if ctx.options(|o| o.zoom_with_keyboard) { ctx.options_mut(|o| o.zoom_with_keyboard = false); }
        let snap = self.snap();
        self.keys_stop(&ctx);
        let (typing, fresh) = feel::typing_number(&ctx); self.ed.typing(typing, fresh);
        self.after_job(&snap);
        self.pieces_step(&snap);
        self.job_time(&ctx, &snap);
        self.debug_log(&snap);
        self.gather_notices(&snap);
        self.poll_camera(&snap);
        self.shortcuts(&ctx);
        self.spots.clear();
        let th = if self.prefs.theme == 1 { egui::Theme::Light } else { egui::Theme::Dark }; if ctx.theme() != th { ctx.set_theme(th); }
        self.hovered = None;
        self.fit_on_screen(&ctx); self.keep_window_place(&ctx);
        self.keep_open_state(); self.keep_plates();
        self.plates_step();
        let hidden = self.hide_advanced();
        self.dropped_files(&ctx, &snap);
        // A selection can never point at a shape that is gone.
        let n = self.ed.doc.objs.len();
        self.ed.sel.retain(|&i| i < n);
        if let Some(r) = &self.working {
            if let Ok(x) = r.try_recv() {
                self.working = None;
                self.pieces_ready = self.pieces_rx.take().and_then(|r| r.try_recv().ok());
                match x { Ok(j) => { self.ready = Some(j); self.checked = [false; 3]; self.notes_read = false; self.extra_checked = vec![false; self.prefs.checklist.len()]; self.pump_on = false; self.step_ticks = [false; 4]; self.ready_framed = self.ready_info.is_none() && self.framed_now(); } Err(e) => self.message = Some(explain(&e)) }
            }
        }
        // Frame continuously (Device Settings): once a laser-off frame is done, go round again. Anything else stops it.
        if self.laser.is_none() || snap.stopped || self.ready.is_some() || self.working.is_some() || !self.prefs.frame_loop { self.frame_again = None; }
        if let Some((pts, at)) = self.frame_again.clone() {
            if at.elapsed() > std::time::Duration::from_millis(700) && snap.connected && !snap.busy && matches!(snap.state, Some(State::Idle)) { self.trace_frame(pts, &snap); }
        }
        // Auto-Home on connect (Device Settings): once per connection, after the laser has reported its settings.
        if self.laser.is_none() { self.homed = false; }
        else if self.prefs.auto_home && Self::homing_on(&snap) && !self.homed && snap.connected && snap.max_s.is_some() && !snap.busy && matches!(snap.state, Some(State::Idle | State::Alarm)) {
            self.homed = true;
            if let Some(l) = &self.laser { l.send("$H"); }
        }
        // While a job runs the title (and so the taskbar) shows how far it is, like a 3D printer.
        let run = self.job_progress(&snap).map(|p| if p.paused { format!("PAUSED {:.0}% - ", p.fraction * 100.0) } else { format!("{:.0}%, {} - ", p.fraction * 100.0, crate::jobtime::short_left(p.left)) }).unwrap_or_default();
        let t = format!("{run}{}{}{} - BurnWorks {VERSION}", if self.debug_log { "[DEBUG LOG ON] " } else { "" }, self.here_name(), if self.ed.changed { " *" } else { "" });
        if t != self.title { ctx.send_viewport_cmd(egui::ViewportCommand::Title(t.clone())); self.title = t; }
        // Menus; Main and Arrange toolbars; Numeric Edits, Text Options, Modes and Docking;
        // Creation Tools and Modifiers on the left; docked panels on the right; palette and status at the bottom.
        use help::Spot;
        let r = egui::Panel::top("menu").show(ui, |ui| self.menu(ui, &snap)).response.rect; self.spot(Spot::Menu, r);
        // The toolbars go at whichever edge each was put (bars.rs); the status line is always at the very bottom.
        self.bars_at(ui, bars::Edge::Top, &snap);
        let r = egui::Panel::bottom("status").show(ui, |ui| self.status(ui, &snap)).response.rect; self.spot(Spot::Status, r);
        self.bars_at(ui, bars::Edge::Bottom, &snap);
        self.bars_at(ui, bars::Edge::Left, &snap);
        self.bars_at(ui, bars::Edge::Right, &snap);
        for e in [bars::Edge::Top, bars::Edge::Bottom, bars::Edge::Left, bars::Edge::Right] { self.ai_bar_at(ui, e); }
        self.bar_drop_hint(&ctx);
        if !self.side_hidden && self.panels.iter().any(|p| *p) {
            let side = if self.side_left { egui::Panel::left("side") } else { egui::Panel::right("side") };
            let w = side.default_size(feel::side_width_or_default(self.side_width)).show(ui, |ui| self.side(ui, &snap)).response.rect.width();
            self.keep_side_width(w, &ctx);
        }
        self.small_windows(&ctx, &snap);
        self.sketch_windows(&ctx);
        self.checkup_window(&ctx);
        self.makers_window(&ctx);
        self.export_window(&ctx);
        self.web_window(&ctx);
        self.preview_window(&ctx);
        self.settings_window(&ctx);
        self.find_window(&ctx, &snap);
        self.agents_step(&ctx);
        self.agents_window(&ctx);
        self.ai_step(&ctx);
        self.ai_setup_window(&ctx);
        self.import_ask_window(&ctx);
        self.finish_windows(&ctx);
        self.reset_all_window(&ctx);
        self.home_here_window(&ctx, &snap);
        self.notes_window(&ctx);
        self.depth_window(&ctx);
        self.ruida_test_poll(&ctx);
        let r = egui::CentralPanel::default().show(ui, |ui| self.canvas(ui, &snap)).response.rect; self.spot(Spot::Canvas, r);
        let before = self.ed.doc.layers.clone();
        self.layer_window(&ctx);
        self.remember_layers(&before, &ctx);
        self.adjust_window(&ctx);
        self.photo_lab_window(&ctx);
        self.trace_window(&ctx);
        self.browser_window(&ctx, &snap);
        #[cfg(windows)]
        self.native_window(&ctx, &snap);
        self.ask_window(&ctx);
        self.start_window(&ctx, &snap);
        if let Some(m) = self.message.clone() {
            egui::Modal::new(egui::Id::unique("msg")).show(&ctx, |ui| { ui.set_max_width(460.0); ui.label(&m); ui.add_space(8.0); ui.horizontal(|ui| { if ui.button("OK").clicked() { self.message = None; } if ui.button("Copy text").on_hover_text("Copy this message, to paste it into a report or a question.").clicked() { ui.ctx().copy_text(m.clone()); } }); });
        }
        self.photo_window(&ctx);
        self.plate_window(&ctx, &snap);
        self.tutorial_window(&ctx);
        self.autosave_tick();
        self.recover_window(&ctx);
        self.mat_test_window(&ctx, &snap);
        self.interval_window(&ctx, &snap);
        self.analyzer_window(&ctx);
        self.ran_at_window(&ctx);
        self.align_window(&ctx, &snap);
        self.help_window(&ctx, &snap);
        self.run_gcode_window(&ctx, &snap);
        self.queue_tick(&snap);
        self.queue_window(&ctx, &snap);
        self.notice_window(&ctx, &snap);
        self.draw_spots(&ctx);
        self.draw_hint(&ctx, &snap);
        self.update_window(&ctx, snap.may_be_on);
        self.stop_button(&ctx);
        self.show_advanced(hidden);
    }

    /// The AI chat bar, where dropped files are attached, when Claude Code answers it.
    fn chat_drop_rect(&self) -> Option<Rect> { if self.prefs.ai.provider == crate::ai_chat::CLAUDE_CODE { self.ai.bar_rect } else { None } }
    /// Where the pointer is in the window while files are dragged in. Windows sends the window no pointer moves
    /// then, so it is asked directly (tests set `drop_at`).
    fn drop_point(&self, ctx: &egui::Context) -> Option<Pos2> {
        if let Some(p) = self.drop_at { return Some(p); }
        let inner = ctx.input(|i| i.viewport().inner_rect);
        match (burnworks_stop::pointer_on_screen(), inner) {
            (Some((x, y)), Some(w)) => { let k = ctx.pixels_per_point(); Some(Pos2::new(x as f32 / k, y as f32 / k) - w.min.to_vec2()) }
            _ => ctx.pointer_latest_pos(),
        }
    }

    /// Files dragged onto the window from Explorer: projects open (if nothing unsaved would be lost), everything
    /// else is imported, exactly as with File > Open and File > Import.
    fn dropped_files(&mut self, ctx: &egui::Context, s: &Snap) {
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let r = ctx.content_rect();
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("drop")));
            // Over the Claude Code chat bar they are attached to the next message; anywhere else they go on the design.
            let chat = self.chat_drop_rect().filter(|c| self.drop_point(ctx).is_some_and(|q| c.contains(q)));
            match chat {
                Some(c) => {
                    p.rect_filled(c, CornerRadius::same(4), icons::ACCENT.gamma_multiply(0.5));
                    p.text(c.center(), Align2::CENTER_CENTER, "Drop to attach to the AI chat", FontId::proportional(22.0), Color32::WHITE);
                }
                None => {
                    p.rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(140));
                    p.text(r.center(), Align2::CENTER_CENTER, "Drop to open or import", FontId::proportional(28.0), Color32::WHITE);
                    if let Some(c) = self.chat_drop_rect() { p.rect_stroke(c, CornerRadius::same(4), Stroke::new(2.0, icons::ACCENT), StrokeKind::Inside); }
                }
            }
            // Windows sends no pointer moves while files are dragged in: keep drawing to follow the pointer.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let mut files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if !files.is_empty() && self.chat_drop_rect().is_some_and(|c| self.drop_point(ctx).is_some_and(|q| c.contains(q))) {
            if !self.ai.attach(std::mem::take(&mut files)) { self.ai.lines.push(ai_ui::Line::Problem(format!("Only {} files can go with one message.", crate::chat_link::MAX_FILES))); }
            if !self.ai.place.open { self.ai.place.open = true; self.ai.save(); }
        }
        let mut problems = vec![];
        for p in files {
            let project = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("bcraft"));
            // A project goes on a build plate of its own, unless this one is empty.
            let r = if !project { self.do_file(Do::Import, &p, None, s) }
                else if self.plate_blank() { self.do_file(Do::Open, &p, None, s) }
                else if let Some(why) = self.plate_stays() { Err(why.to_string()) }
                else { self.new_plate(); let r = self.do_file(Do::Open, &p, None, s); if r.is_err() { self.drop_plate(); } r };
            if let Err(e) = r { problems.push(format!("{}: {e}", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())); }
        }
        if !problems.is_empty() { self.message = Some(format!("Not opened:\n{}\n\nHow to fix it: BurnWorks opens .bcraft projects and imports project files (.lbrn, .lbrn2), SVG, DXF, PDF, HPGL, G-code (as shapes), STL, PNG, JPG, BMP, GIF, TIF, WebP and HEIC files.", problems.join("\n"))); }
    }

/// Shown when "Keep STOP on top of other programs" is turned off.
    const UNATTENDED: &str = "Keep STOP on top is now off.\n\nDo not leave a laser running unattended. A fire can start in seconds: stay where you can see the laser and can reach STOP.\n\nSTOP is still on BurnWorks's own window, and F9 still stops the laser from any program. The STOP on every monitor comes back by itself the next time the laser starts.";

    /// Where the STOP button is drawn.
    pub fn stop_rect(ctx: &egui::Context) -> Rect { let r = ctx.viewport_rect(); Rect::from_min_size(Pos2::new(r.right() - STOP_SIZE.x - 6.0, r.top() + 3.0), STOP_SIZE) }

    /// The big STOP shows whenever the laser is running, moving or may be on (your rule 2).
    /// The rest of the time it is out of the way; F9 and the Laser panel's Stop still work.
    pub fn stop_shown(&self, s: &Snap) -> bool {
        self.laser.is_some() && (s.busy || s.may_be_on || matches!(s.state, Some(State::Run | State::Hold | State::Jog | State::Home)))
    }

    /// Where a running job is, once the laser has taken it.
    pub fn job_progress(&self, s: &Snap) -> Option<crate::jobtime::Progress> {
        let c = self.job_clock.as_ref()?;
        let (done, _) = s.job?;
        Some(c.progress(done, std::time::Instant::now()))
    }

    /// Keeps the job clock going. When a job finishes, learns how long it really took on this laser.
    fn job_time(&mut self, ctx: &egui::Context, s: &Snap) {
        let pretend = self.laser.as_ref().is_none_or(|l| l.pretend);
        let Some(c) = &mut self.job_clock else { return };
        let now = std::time::Instant::now();
        c.tick(matches!(s.state, Some(State::Hold)), now);
        if s.job.is_some() { self.job_seen = true; ctx.request_repaint_after(std::time::Duration::from_millis(500)); return; }
        if !self.job_seen {
            // The laser has not taken the job yet (or refused it: the log and notices say why).
            if c.running(now) > 5.0 { self.job_clock = None; }
            return;
        }
        let (took, est, plain) = (c.running(now), c.estimate(), c.plain());
        if !s.stopped && s.connected && !s.busy {
            let learned = !pretend && self.job_learned.learn(plain, took);
            if learned { panels::save_json(crate::jobtime::FILE, &self.job_learned); }
            self.last_job = Some(format!("Last job took {} (estimated {}){}", crate::jobsim::clock(took), crate::jobsim::clock(est), if learned { "; future estimates now allow for this" } else { "" }));
        } else if s.stopped {
            self.last_job = Some(format!("Last job stopped after {}", crate::jobsim::clock(took)));
        }
        self.job_clock = None;
        self.job_seen = false;
        self.came_back = false;
    }

    /// STOP must stay on screen: while the laser runs or may be on, a minimised window comes straight back.
    fn keep_stop_on_screen(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().minimized == Some(true)) && self.stop_shown(&self.snap()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.came_back = true;
        }
    }

    /// STOP outside BurnWorks's window: a STOP window on every monitor, on top of other programs, and F9 from any
    /// program. Started whenever the big STOP shows and taken away when it goes. These run on their own thread and
    /// press the laser's STOP directly, so they work even if this window is busy or frozen.
    fn stop_outside(&mut self, ctx: &egui::Context, shown: bool) {
        // A press out there: tidy up here as BurnWorks's own STOP does (the laser itself has already been stopped).
        let n = self.outside_pressed.load(std::sync::atomic::Ordering::SeqCst);
        if n != self.outside_seen { self.outside_seen = n; self.ready = None; self.working = None; self.frame_again = None; }
        if !shown { self.outside = None; return; }
        if self.outside.is_none() {
            let Some(l) = &self.laser else { return };
            self.keep_on_top = true;
            let (st, c, count) = (l.stopper(), ctx.clone(), self.outside_pressed.clone());
            let on: burnworks_stop::OnStop = std::sync::Arc::new(move || { st.stop(); count.fetch_add(1, std::sync::atomic::Ordering::SeqCst); c.request_repaint(); });
            // The automated tests never put windows on the screen.
            self.outside = Some(if cfg!(test) { burnworks_stop::Guard::inactive() } else { burnworks_stop::start(on) });
            self.outside_starts += 1;
        }
        if let Some(g) = &self.outside { g.set_shown(self.keep_on_top); }
    }

    /// The "Keep STOP on top of other programs" box, under the big STOP.
    fn keep_on_top_box(&mut self, ctx: &egui::Context, at: Pos2, width: f32) {
        let f9 = self.outside.as_ref().is_none_or(|g| g.f9_works() || cfg!(test));
        egui::Area::new(egui::Id::unique("keep-stop-on-top")).order(egui::Order::Debug).fixed_pos(at).show(ctx, |ui| {
            egui::Frame::new().fill(Color32::from_gray(18)).corner_radius(CornerRadius::same(6)).inner_margin(4.0).show(ui, |ui| {
                ui.set_width(width - 8.0);
                let mut on = self.keep_on_top;
                if ui.checkbox(&mut on, "Keep STOP on top of other programs").on_hover_text("A small STOP on every monitor, above other programs, while the laser may be on. Turns itself back on each time the laser starts.").changed() {
                    self.keep_on_top = on;
                    if !on { self.message = Some(Self::UNATTENDED.into()); }
                }
                if !f9 { ui.label(RichText::new("F9 is used by another program, so it only stops the laser while BurnWorks is in front.").small()); }
            });
        });
    }

    fn stop_button(&mut self, ctx: &egui::Context) {
        let s = self.snap();
        let shown = self.stop_shown(&s);
        self.stop_outside(ctx, shown);
        if !shown { self.came_back = false; return; }
        let r = Self::stop_rect(ctx);
        // Progress just under STOP, so it shows on every screen while the job runs; and, if the window was
        // minimised, why it came back.
        let prog = self.job_progress(&s);
        let note = self.came_back.then_some("Kept open while the laser runs,\nso STOP stays on screen");
        let h = if prog.is_some() { 34.0 } else { 0.0 } + if note.is_some() { 34.0 } else { 0.0 };
        self.keep_on_top_box(ctx, Pos2::new(r.left(), r.bottom() + 3.0 + if h > 0.0 { h + 3.0 } else { 0.0 }), r.width());
        if prog.is_some() || self.came_back {
            egui::Area::new(egui::Id::unique("stop-progress")).order(egui::Order::Debug).fixed_pos(Pos2::new(r.left(), r.bottom() + 3.0)).interactable(false).show(ctx, |ui| {
                let (q, _) = ui.allocate_exact_size(Vec2::new(r.width(), h), Sense::hover());
                let p2 = ui.painter();
                p2.rect_filled(q, CornerRadius::same(6), Color32::from_gray(18));
                if let Some(p) = prog {
                    let t = if p.paused { format!("PAUSED · {:.0}%", p.fraction * 100.0) } else { format!("{:.0}% · {}", p.fraction * 100.0, crate::jobtime::short_left(p.left)) };
                    let bar = Rect::from_min_size(q.left_top() + Vec2::new(0.0, 29.0), Vec2::new(q.width() * p.fraction as f32, 5.0));
                    p2.rect_filled(bar, CornerRadius::same(2), icons::ACCENT);
                    p2.text(q.center_top() + Vec2::new(0.0, 15.0), Align2::CENTER_CENTER, t, FontId::proportional(13.0), Color32::WHITE);
                }
                if let Some(n) = note { p2.text(q.center_bottom() - Vec2::new(0.0, 17.0), Align2::CENTER_CENTER, n, FontId::proportional(11.0), Color32::from_rgb(255, 170, 60)); }
            });
        }
        // Raw press, so no window, menu or message can block it.
        if ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| r.contains(p))) { self.stop(); }
        egui::Area::new(egui::Id::unique("stop")).order(egui::Order::Debug).fixed_pos(r.min).show(ctx, |ui| {
            let (q, _) = ui.allocate_exact_size(STOP_SIZE, Sense::click());
            let p = ui.painter();
            p.rect_filled(q, CornerRadius::same(10), RED);
            p.rect_stroke(q, CornerRadius::same(10), Stroke::new(3.0, Color32::WHITE), StrokeKind::Inside);
            p.text(q.center() - Vec2::new(0.0, 7.0), Align2::CENTER_CENTER, "STOP", FontId::proportional(26.0), Color32::WHITE);
            p.text(q.center() + Vec2::new(0.0, 15.0), Align2::CENTER_CENTER, "F9, or Esc while running", FontId::proportional(11.0), Color32::WHITE);
        });
    }

    /// Keyboard shortcuts: the table in actions.rs plus the usual Windows ones.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() || self.ready.is_some() || self.browser.is_some() || self.file_window_open() || self.ask.is_some() || self.hk_listen { return; }
        if self.node_keys(ctx) || self.sketch_keys(ctx) || self.picsel_keys(ctx) { return; }
        let s = self.snap();
        let pressed = |ctrl: bool, alt: bool, shift: bool, key: Key| ctx.input(|i| i.key_pressed(key) && i.modifiers.command == ctrl && i.modifiers.alt == alt && i.modifiers.shift == shift);
        // Windows turns Ctrl+C, Ctrl+X and Ctrl+V into copy, cut and paste.
        // Copying shapes also puts a line of text on the Windows clipboard, so a picture copied earlier in
        // another program is not pasted instead of the shapes; a picture copied after it (a screenshot) is.
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) { self.run(Act::Copy, &s); if !self.ed.sel.is_empty() { ctx.copy_text("BurnWorks shapes".into()); } }
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Cut))) { if !self.ed.sel.is_empty() { ctx.copy_text("BurnWorks shapes".into()); } self.run(Act::Cut, &s); }
        // Ctrl+V with a picture on the clipboard (a screenshot, Snagit, Paint): it goes on the design.
        if let Some(im) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::PasteImage(im) = e { Some(im.clone()) } else { None })) { self.paste_picture(&im); }
        // Text on the clipboard that BurnWorks did not put there, with a picture too (some screen grabbers copy
        // both): the picture is pasted. Otherwise the shapes copied in BurnWorks.
        if let Some(t) = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None })) {
            if t == "BurnWorks shapes" || !self.windows_picture() { self.run(Act::Paste, &s); }
        }
        for &a in actions::ALL_ACTS {
            if matches!(a, Act::Copy | Act::Cut | Act::Paste | Act::Stop) { continue; }
            if let Some((c, al, sh, k)) = actions::parse_key(&actions::key(a)) { if pressed(c, al, sh, k) || (k == Key::Plus && pressed(c, al, true, Key::Equals)) { self.run(a, &s); } }
        }
        // Also the usual Windows keys.
        if pressed(true, false, false, Key::Y) { self.run(Act::Redo, &s); }
        if pressed(false, false, false, Key::Backspace) { self.run(Act::Delete, &s); }
        if pressed(false, false, false, Key::Enter) { self.finish_pen(false); self.finish_sketch(false); }
        for (key, dx, dy) in [(Key::ArrowLeft, -1.0, 0.0), (Key::ArrowRight, 1.0, 0.0), (Key::ArrowUp, 0.0, 1.0), (Key::ArrowDown, 0.0, -1.0)] {
            let small = ctx.input(|i| i.key_pressed(key) && !i.modifiers.alt && i.modifiers.command && !i.modifiers.shift);
            if small && !self.ed.sel.is_empty() { let k = self.prefs.move_small; self.ed.keep(); self.ed.transform(&[1.0, 0.0, 0.0, 1.0, dx * k, dy * k]); }
            let nudge = ctx.input(|i| i.key_pressed(key) && !i.modifiers.alt && !i.modifiers.command);
            if nudge && !self.ed.sel.is_empty() && !(self.font_keys && matches!(key, Key::ArrowUp | Key::ArrowDown)) { let k = if ctx.input(|i| i.modifiers.shift) { self.prefs.move_big } else { self.prefs.move_step }; self.ed.keep(); self.ed.transform(&[1.0, 0.0, 0.0, 1.0, dx * k, dy * k]); }
        }
    }

    fn idle(&self, s: &Snap) -> bool { self.laser.is_some() && s.connected && !s.busy && !s.stopped && matches!(s.state, Some(State::Idle)) }
    fn can_start(&self, s: &Snap) -> bool { self.idle(s) && self.working.is_none() && self.ready.is_none() && self.machine(s).is_some() }
    fn zoom_by(&mut self, k: f32) { self.zoom = (self.zoom * k).clamp(0.05, 200.0); }
    fn cut(&mut self) { self.ed.copy(); self.ed.delete(); }
    fn picture_tool(&mut self, trace: bool) { if let Some(i) = self.one_picture() { if trace { self.trace_win = Some(i); self.trace_prev = None; } else { self.adj_win = Some(i); } } }

    /// The languages BurnWorks can be shown in (Language menu, and Help > Language). A choice shows at once and
    /// is kept for next time.
    fn language_menu(&mut self, ui: &mut egui::Ui) {
        let now = crate::lang::current();
        let packs = crate::lang::packs();
        let mut pick = None;
        for l in crate::lang::LANGS {
            let mut b = ui.add(egui::Button::new(l.name).selected(now == l.code));
            if packs.iter().any(|p| p.code == l.code) { b = b.on_hover_text("With the words of your language pack where they differ"); }
            if b.clicked() && now != l.code { pick = Some(l.code.to_string()); }
        }
        for p in packs.iter().filter(|p| !crate::lang::LANGS.iter().any(|l| l.code == p.code)) {
            if ui.add(egui::Button::new(&p.name).selected(now == p.code)).on_hover_text("A language pack loaded from a file").clicked() && now != p.code { pick = Some(p.code.clone()); }
        }
        if let Some(code) = pick { self.choose_language(&code); ui.close(); }
        ui.separator();
        ui.menu_button("Language Packs", |ui| {
            if ui.button("Load a Language Pack...").on_hover_text("Add a language from a translated .po file (made with Export for Translating and a program such as Poedit)").clicked() { self.browse(Do::LangOpen, None); ui.close(); }
            if ui.button("Export for Translating...").on_hover_text("Save every word of BurnWorks in a standard .po file, with the words of the language shown now, to translate or correct in a program such as Poedit").clicked() { self.browse(Do::LangSave, None); ui.close(); }
            if ui.button("Get More Languages...").on_hover_text("Language packs other people have shared, on GitHub").clicked() { self.open_web(crate::lang::PACKS_URL); ui.close(); }
            if !packs.is_empty() {
                ui.menu_button("Remove a Language Pack", |ui| {
                    for p in &packs {
                        if ui.button(&p.name).on_hover_text("Take this language pack out of BurnWorks (the file you loaded it from stays where it is)").clicked() {
                            match crate::lang::remove(&p.code) {
                                Ok(()) => {
                                    // Shown now: a built-in language goes back to its own words, a pack's language to English.
                                    if now == p.code { if crate::lang::LANGS.iter().any(|l| l.code == now) { crate::lang::set(&now); } else { self.choose_language("en"); } }
                                    self.message = Some(format!("Removed the {} language pack.", p.name)); }
                                Err(e) => self.message = Some(format!("Could not remove that language pack: {e}")),
                            }
                            ui.close();
                        }
                    }
                });
            }
            if ui.button("Open the Languages Folder").on_hover_text("Where loaded language packs are kept").clicked() {
                if let Some(d) = crate::lang::folder() { let _ = std::fs::create_dir_all(&d); let _ = std::process::Command::new("explorer").arg(&d).spawn(); }
                ui.close();
            }
        });
        if ui.button("Request a Language...").on_hover_text("Ask for BurnWorks in your language: opens a request on GitHub, where you can also offer to help check the words").clicked() { self.open_web(crate::lang::REQUEST_URL); ui.close(); }
        ui.weak("Translations were made with AI help and may have mistakes.\nPlease report a wrong word on GitHub.");
    }

    /// Shows BurnWorks in a language (a code from lang::LANGS or a language pack) and keeps it for next time.
    pub(crate) fn choose_language(&mut self, code: &str) {
        self.prefs.lang = if code == "en" { String::new() } else { code.into() };
        crate::lang::set(code);
        panels::save_json("settings.json", &self.prefs);
    }

    /// Several menu entries in a row.
    fn items(&mut self, ui: &mut egui::Ui, l: &[Act], s: &Snap) { for &a in l { self.mi(ui, a, s); } }

    /// The menu bar: File, Edit, Tools, Arrange, Laser Tools, Web Tools, Window, Language, Help.
    fn menu(&mut self, ui: &mut egui::Ui, s: &Snap) {
        use Act::*;
        egui::MenuBar::new().ui(ui, |ui| {
            feel::menu(ui, "File", |ui| {
                self.items(ui, &[New, NewPlate], s); ui.separator(); self.items(ui, &[NewWindow], s);
                ui.menu_button("Recent Projects", |ui| {
                    if self.recent.is_empty() { ui.weak("None yet"); }
                    for i in 0..self.recent.len() { let p = self.recent[i].clone(); if ui.button(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).on_hover_text(p.display().to_string()).clicked() { self.leave(After::Recent(i)); } }
                });
                if !self.prefs.beginner { ui.menu_button(actions::info(RecentTemplates).0, |ui| {
                    let t = job_tools::template_list();
                    if t.is_empty() { ui.weak("None yet. Use Save As Template."); }
                    for p in t { if ui.button(p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).clicked() { if self.ed.changed { self.message = Some("Save or discard your changes first (File > New), then open the template.".into()); } else if let Err(e) = self.do_file(Do::Open, &p, None, s) { self.message = Some(e); } else { self.file = None; } } }
                }); }
                self.items(ui, &[Open, Import, ShowNotes], s); ui.separator();
                self.items(ui, &[Save, SaveAs, SaveTemplate, SaveGcode], s);
                ui.menu_button("Export", |ui| self.items(ui, &[ExportSvg, ExportDxf, ExportPdf, ExportPng], s));
                ui.separator();
                if !self.prefs.beginner { ui.menu_button("Preferences", |ui| { self.items(ui, &[ImportPrefs, ExportPrefs], s); ui.separator(); self.items(ui, &[OpenPrefsFolder, LoadPrefsBackup], s); ui.separator(); self.items(ui, &[EditHotkeys], s); });
                ui.menu_button("Bundles", |ui| self.items(ui, &[ImportBundle, ExportBundle], s)); }
                ui.separator(); self.items(ui, &[PrintBlack, PrintColors], s);
                ui.separator(); self.items(ui, &[SaveProcessedBitmap, SaveBackgroundCapture], s);
                ui.separator(); self.items(ui, &[Exit], s);
            });
            feel::menu(ui, "Edit", |ui| {
                self.items(ui, &[Undo, Redo, UndoHistory], s); ui.separator();
                self.items(ui, &[SelectAll, InvertSelection, Cut, Copy, Duplicate, Paste, PasteInPlace, Delete], s); ui.separator();
                self.items(ui, &[ConvertToPath, ConvertToBitmap, PathFromCut, ClosePath, CloseWithTolerance, AutoJoin, OptimizeShapes, DeleteDuplicates, ReverseDirection], s); ui.separator();
                self.items(ui, &[SelectOpen, SelectOpenFill, SelectLayer, FlashLayer, SelectContained, SelectSmaller, SelectCircles], s); ui.separator();
                if !self.prefs.beginner { ui.menu_button("Image options", |ui| self.items(ui, &[RefreshImage, ReplaceImage, ReplaceImageFit], s)); }
                ui.separator(); self.items(ui, &[Settings], s);
            });
            feel::menu(ui, "Tools", |ui| {
                self.items(ui, &[ToolSelect, ToolPen], s);
                ui.menu_button("Draw Shape", |ui| self.items(ui, &SHAPES, s));
                if !self.prefs.beginner { ui.menu_button("Sketch", |ui| { self.items(ui, &[ToolSpline, ToolArc3, ToolSketchLine], s); ui.separator(); self.items(ui, &[EditSketch, SketchJoin, SketchUnsnap], s); ui.separator(); self.items(ui, &[SketchFillet, SketchChamfer, SketchTrim, SketchExtend, SketchMirror, SketchHelper], s); ui.separator(); self.items(ui, &[SketchParams, ToSketch], s); }); }
                self.items(ui, &[ImportCheckup], s);
                ui.menu_button("Makers", |ui| self.items(ui, &[MakerBox, MakerHinge, MakerJigsaw, MakerComb, StencilBridges, MakerGear, MakerSign, MakerKeychain, MakerOrnament, MakerPack, MakerKerf, MakerProduct], s));
                self.items(ui, &[EditNodes, TrimShapes, AddTabs, EditText, PositionLaser, Measure, ToolKnife, ToolEraser, ToolFreehand, Barcode, Offset, RoundCorners, BlendCurves, SmoothCurve, SharedEdges, Weld, Union, Subtract, Intersect, BoolAssistant], s); ui.separator();
                self.items(ui, &[CutShapes, AdjustImage, PhotoLab, TraceImage, MultiTrace, DepthMap, PathToText, BendText, MaskImage, CropImage, ResizeSlots, Warp, Deform, TangentCircle], s);
                if !self.prefs.beginner { ui.menu_button("Picture Selection", |ui| { self.items(ui, &actions::PICSEL_TOOLS, s); ui.separator(); self.items(ui, &actions::PICSEL_ACTS, s); }); }
                ui.separator(); self.items(ui, &[OutlinePhoto, FingerNotch, JoiningPin], s);
            });
            feel::menu(ui, "Arrange", |ui| {
                self.items(ui, &[Group, Ungroup, AutoGroup], s); ui.separator();
                self.items(ui, &[Merge, Unmerge, ToggleHole], s); ui.separator();
                self.items(ui, &[FlipH, FlipV, MirrorLine, Rot90Cw, Rot90Ccw, TwoPointRotate], s); ui.separator();
                ui.menu_button("Align", |ui| { self.items(ui, &[AlignDots], s); ui.separator(); self.items(ui, &[AlignCenters, AlignLeft, AlignRight, AlignTop, AlignBottom, AlignHCenter, AlignVCenter], s); self.align_to_ui(ui); });
                if !self.prefs.beginner { ui.menu_button("Distribute", |ui| { self.items(ui, &[DistHSpaced, DistHCentered, DistVSpaced, DistVCentered], s); ui.separator(); self.items(ui, &[MoveHTogether, MoveVTogether], s); }); }
                ui.separator(); self.items(ui, &[Nesting, SvgNest, SplitPlates], s);
                if !self.prefs.beginner {
                ui.menu_button("Dock", |ui| self.items(ui, &DOCKS, s));
                ui.menu_button("Move Selected Objects", |ui| self.items(ui, &[MoveToLaser, MoveToCenter, MoveUL, MoveUR, MoveLL, MoveLR, MoveLeft, MoveRight, MoveTop, MoveBottom], s));
                ui.menu_button("Move Laser to Selection", |ui| { self.items(ui, &[LaserToCenter, LaserToUL, LaserToUR, LaserToLL, LaserToLR, LaserToTop, LaserToBottom, LaserToLeft, LaserToRight], s); ui.separator(); self.items(ui, &[JogLeft, JogRight, JogDown, JogUp], s); });
                }
                ui.separator(); self.items(ui, &[GridArray, CircularArray, CopyAlongPath], s);
                ui.separator(); self.items(ui, &[RubberBand, BreakApart], s);
                ui.separator(); self.items(ui, &[PushForward, PushBackward, PushFront, PushBack, Lock, Unlock, LockToggle], s);
                ui.separator(); self.items(ui, &[SameWidth, SameHeight, MoveSelection], s);
            });
            feel::menu(ui, "Laser Tools", |ui| {
                if !self.prefs.beginner { ui.menu_button("Print and Cut", |ui| { self.items(ui, &[PcWizard, PcFirst, PcSecond, PcAlign, PcAlignNoScale], s); ui.separator(); self.items(ui, &[PcReset], s); }); }
                ui.separator(); self.items(ui, &[ManageCameras], s);
                ui.separator(); self.items(ui, &[RotarySetup], s);
                ui.separator(); self.items(ui, &[FocusTest, IntervalTest, MaterialTest, MaterialAnalyzer, MakerComb, CenterFinder, TaperWarp], s);
                ui.separator(); self.items(ui, &[ManageDevices, DeviceSettings, MachineSettings], s); self.items(ui, &[JobQueue, SetHomeHere], s);
                if !self.prefs.beginner && ui.button("Watch from Phone...").on_hover_text("Follow a job from a phone on your home network, with a STOP button. The phone cannot start or move the laser.").clicked() { self.web.win = true; }
                ui.separator();
                if self.laser.is_none() { if ui.button("Connect Practice Laser").clicked() { self.laser = Some(Laser::pretend()); } }
                else if ui.button("Disconnect").clicked() { self.laser = None; self.ready = None; }
            });
            if !self.prefs.beginner { feel::menu(ui, "Web Tools", |ui| {
                self.items(ui, &[Cuttle], s);                ui.menu_button(actions::info(MyLaserTools).0, |ui| {
                    if self.web_tools.is_empty() { ui.weak("None yet. Add them with Manage User Tools."); }
                    for (n, u) in self.web_tools.clone() { if ui.button(&n).on_hover_text(&u).clicked() { self.open_web(&u); } }
                });
                ui.separator(); self.items(ui, &[UserTools], s);
            }); }
            feel::menu(ui, "Window", |ui| {
                self.items(ui, &[BeginnerMode], s); ui.separator();
                // The side panels come first, so a closed Cuts / Layers or Laser panel is found at once.
                ui.add_enabled(false, egui::Button::new("Side Panels:"));
                self.panel_checkboxes(ui);
                ui.separator();
                self.items(ui, &[ResetLayout], s); if !self.prefs.beginner { self.tool_column_menu(ui); }
                if ui.checkbox(&mut self.ai.place.show, "AI Chat bar").on_hover_text("Ask an AI (your own Claude, OpenAI-style or Ollama model) to change the design. It can never start, frame or fire the laser.").changed() { self.ai.save(); }
                ui.separator();
                self.items(ui, &[Preview, ZoomPage, ZoomIn, ZoomOut, ZoomSelection], s); ui.separator();
                ui.add_enabled(false, egui::Button::new("View Style:"));
                for (n, f) in [("-  Wireframe / Coarse", false), ("-  Wireframe / Smooth", false), ("-  Filled / Coarse", true), ("-  Filled / Smooth", true)] { if ui.add(egui::Button::new(n).selected(self.filled == f)).on_hover_text("BurnWorks always draws smoothly; Filled shades the inside of closed shapes").clicked() { self.filled = f; } }
                self.items(ui, &[ToggleFilled, ToggleSidePanels], s); ui.separator();
                let mut p = self.prefs.clone();
                ui.checkbox(&mut p.rulers, "Rulers").on_hover_text("Rulers along the top and left, in mm. Spacing is in Edit > Settings.");
                ui.checkbox(&mut p.grid, "Grid").on_hover_text("Lines across the bed (never burned). Grid size is in Edit > Settings.");
                ui.checkbox(&mut p.snap, "Snap to Grid").on_hover_text("New points, shapes, moves and sizing land on the grid. Off: shapes go exactly where you put them.");
                ui.checkbox(&mut p.guide, "Cursor Guide Lines").on_hover_text("Lines through the mouse pointer, marked on the rulers.");
                ui.checkbox(&mut p.pic_dots, "Pictures as Burn Dots").on_hover_text("Show pictures on Image layers as the dots the laser will burn. Off: smooth shades, which are easier to look at. The burn is the same either way.");
                if p != self.prefs { if p.rulers != self.prefs.rulers { self.fitted = false; } self.prefs = p; panels::save_json("settings.json", &self.prefs); }
                if !self.prefs.beginner {
                ui.separator();
                for i in 0..BARS.len() { ui.checkbox(&mut self.bars[i], BARS[i]); }
                self.layout_menu(ui);
                ui.menu_button("Toolbar Positions", |ui| for g in 0..bars::GROUPS.len() { ui.menu_button(bars::GROUPS[g], |ui| self.bar_edge_choices(ui, g)); });
                }
            });
            feel::menu(ui, "Language", |ui| self.language_menu(ui));
            feel::menu(ui, "Help", |ui| {
                ui.menu_button("Language", |ui| self.language_menu(ui));
                ui.separator();
                self.items(ui, &[GettingStarted, QuickHelp, ShowTips, OnlineDocs, PdfDocs, Tutorials, ImportHelp, CameraHelp], s);
                if ui.button("Release Notes").on_hover_text("What is new in each version, the newest at the top").clicked() { self.notes.open = true; self.notes.since = None; ui.close(); }
                if ui.button("Reset to Default...").on_hover_text("Put every setting, toolbar, panel and the window back to the usual ones (asks first; designs and libraries are kept)").clicked() { self.reset_all_ask = true; ui.close(); }
                if ui.button("Connect an AI agent...").on_hover_text("Let an AI agent on this PC (such as Claude Code) work on your design. It can never start, frame or fire the laser.").clicked() { self.win_agents = true; ui.close(); }
                ui.separator();
                self.items(ui, &[AskQuestion, RequestFeature, ReportProblem, NewestVersion], s); ui.separator();
                ui.menu_button("Troubleshooting", |ui| {
                    if self.debug_log {
                        if ui.button(egui::RichText::new("Turn Off Debug Log").color(egui::Color32::from_rgb(230, 150, 30))).clicked() { self.run(DebugLog, s); ui.close(); }
                    } else { self.items(ui, &[DebugLog], s); }
                    self.items(ui, &[ShowPoints, Performance, SupportData], s);
                });
                ui.separator();
                self.items(ui, &[NextStepHints], s);
                self.items(ui, &[About, Licence], s);
            });
            // Search, right after Help: type a word to find any command, panel or setting (Ctrl+F comes here).
            ui.add_space(12.0);
            let r = ui.add(egui::TextEdit::singleline(&mut self.find.text).hint_text("\u{1F50D} Search commands and settings").desired_width(230.0)).on_hover_text("Type a word (bed, circle, speed, rotate...) to find any command, panel or setting. Ctrl+F");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search commands and settings"));
            if self.find.focus { r.request_focus(); self.find.focus = false; }
            if r.changed() || r.has_focus() { self.find.open = !self.find.text.trim().is_empty(); }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.find.text.trim().is_empty() { self.find.enter = true; self.find.open = true; }
            self.find.at = Some(r.rect.left_bottom()); self.find.boxr = Some(r.rect);
            self.mode_badge(ui);
        });
    }

    /// Main and Arrange toolbars, their buttons in your own order (bar_order.rs).
    fn toolbar(&mut self, ui: &mut egui::Ui, s: &Snap) {
        bars::flow(ui, self.bar_down, "main bar", |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            self.grip(ui, 0);
            if self.arrange { tool_order::arrange_note(ui, &mut self.arrange, self.bar_down); }
            self.main_buttons(ui, s);
        });
    }

    /// Numeric Edits, Text Options, Modes and Docking toolbars.
    fn number_bar(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let on = !self.ed.sel.is_empty();
        bars::flow(ui, self.bar_down, "number bar", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.grip(ui, 1);
            if self.bars[1] {
                match self.ed.bounds().filter(|_| on) {
                    Some(b) => self.numbers(ui, b),
                    None => { ui.add_enabled_ui(false, |ui| for l in ["XPos", "YPos", "Width", "Height", "Rotate"] { ui.label(l); let mut z = 0.0; ui.add(if l == "Rotate" { egui::DragValue::new(&mut z).suffix("°") } else { egui::DragValue::new(&mut z).len_unit() }); }); }
                }
                if self.tool == Tool::Notch { icons::divider(ui); ui.label("Notch size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.tray.notch).range(5.0..=60.0).speed(0.5).len_unit()); ui.weak("Click a pocket's outline to add a round finger notch there"); }
                if self.tool == Tool::Tabs { icons::divider(ui); ui.label("Tab size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.tab_size).range(0.05..=20.0).speed(0.05).len_unit()); ui.weak("Click a line to leave an unburned gap"); }
                if self.tool == Tool::Nodes { icons::divider(ui); ui.weak("Drag points. Double-click a line to add a point. Del deletes, B breaks, C closes."); }
                if let Some(h) = self.sketch_hint() { icons::divider(ui); ui.weak(h); }
                self.picsel_bar(ui, s);
                self.cut_bar(ui);
                if self.tool == Tool::TwoPoint { icons::divider(ui); ui.weak("Click the turning point, then a point on the shapes, then where it goes (Shift: turn only)."); }
                if self.tool == Tool::Trim { icons::divider(ui); ui.weak("Click a piece of line between two crossings to remove it."); }
                if self.tool == Tool::Measure { icons::divider(ui); self.measure_bar(ui); }
                if self.tool == Tool::Tangent { icons::divider(ui); ui.weak("Click a light-red circle to keep it (hold Shift to keep several)."); }
                if matches!(self.tool, Tool::Polygon | Tool::Star | Tool::DualStar) { icons::divider(ui); ui.label(if self.tool == Tool::Polygon { "Sides" } else { "Points" }); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sides).range(3..=60)); }
                icons::divider(ui);
            }
            if self.bars[3] { self.text_bar(ui); icons::divider(ui); }
            if self.bars[9] {
                let rot = self.rotary > 0;
                if icons::button(ui, Icon::Rotary, if rot { "Rotary is on (click to turn off)" } else { "Rotary is off (click to turn on)" }, rot, true) { if rot { self.rotary_kind = self.rotary; self.rotary = 0; } else { self.rotary = self.rotary_kind.max(1); } }
                self.tb(ui, Act::RotarySetup, Icon::Settings, s);
                icons::divider(ui);
            }
            if self.bars[8] { self.tb_menu(ui, Icon::Dock, "Dock the selection against the next shape or the bed edge", false, &DOCKS, s); }
        });
    }

    fn numbers(&mut self, ui: &mut egui::Ui, b: [f64; 4]) {
        let (ax, ay) = self.num_anchor;
        let now = [b[0] + (b[2] - b[0]) * ax, b[1] + (b[3] - b[1]) * ay, b[2] - b[0], b[3] - b[1], 0.0];
        let mut v = now;
        let c = (now[0], now[1]);
        for (i, l) in ["XPos", "YPos", "Width", "Height", "Rotate"].iter().enumerate() {
            if i == 2 {
                if icons::button(ui, if self.lock_aspect { Icon::Lock } else { Icon::Unlock }, if self.lock_aspect { "Lock Aspect: on (width and height change together)" } else { "Lock Aspect: off" }, self.lock_aspect, true) { self.lock_aspect = !self.lock_aspect; }
            }
            if i == 4 { self.anchor_grid(ui); }
            ui.label(*l);
            let dv = egui::DragValue::new(&mut v[i]).speed(0.2).max_decimals(3);
            let r = feel::num(ui, if i == 4 { dv.suffix("°") } else { dv.len_unit() });
            // Arrows and the mouse wheel: 1 mm (0.1 inch) or 1 degree a click or notch; Ctrl ten.
            let step = if i == 4 { 1.0 } else if units::inch() { 2.54 } else { 1.0 };
            let turned = feel::wheel(ui, &r).map(|d| (d, true));
            let ar = feel::arrows(ui, ["Move right or left", "Move up or down", "Wider or narrower", "Taller or shorter", "Turn"][i]).or(turned);
            if let Some((d, _)) = ar { v[i] += d * step; }
            if (r.changed() || ar.is_some()) && (v[i] - now[i]).abs() > 1e-9 {
                match ar { Some((_, first)) => if first { self.ed.keep(); }, None => if !r.dragged() || !self.kept { self.ed.keep(); self.kept = r.dragged(); } }
                let k = |a: f64, b: f64| if b > 1e-9 && a > 0.01 { Some(a / b) } else { None };
                let mut turned = None;
                let m = match i {
                    0 => [1.0, 0.0, 0.0, 1.0, v[0] - now[0], 0.0],
                    1 => [1.0, 0.0, 0.0, 1.0, 0.0, v[1] - now[1]],
                    2 => match k(v[2], now[2]) { Some(f) => about(c, [f, 0.0, 0.0, if self.lock_aspect { f } else { 1.0 }, 0.0, 0.0]), None => ID },
                    3 => match k(v[3], now[3]) { Some(f) => about(c, [if self.lock_aspect { f } else { 1.0 }, 0.0, 0.0, f, 0.0, 0.0]), None => ID },
                    // Rotate turns the shapes where they sit: about their middle, and about the same point while
                    // you keep turning them (the box around turned shapes moves, its middle with it).
                    _ => {
                        let sel = self.ed.sel.clone();
                        let pc = match &self.turn_pivot { Some((s0, pc, b0)) if *s0 == sel && b0.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-6) => *pc, _ => ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) };
                        turned = Some((sel, pc));
                        let a = v[4].to_radians(); about(pc, [a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0])
                    }
                };
                self.ed.transform(&m);
                if let (Some((sel, pc)), Some(nb)) = (turned, self.ed.bounds()) { self.turn_pivot = Some((sel, pc, nb)); }
            }
            if r.drag_stopped() { self.kept = false; }
        }
        self.num = now;
    }

    /// Which point of the selection the numbers refer to (nine dots).
    fn anchor_grid(&mut self, ui: &mut egui::Ui) {
        let (r, resp) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::click());
        for j in 0..3 { for i in 0..3 {
            let p = Pos2::new(r.left() + 5.0 + i as f32 * 10.0, r.top() + 5.0 + j as f32 * 10.0);
            let me = (i as f64 / 2.0, 1.0 - j as f64 / 2.0);
            let on = (self.num_anchor.0 - me.0).abs() < 1e-9 && (self.num_anchor.1 - me.1).abs() < 1e-9;
            if on { ui.painter().circle_filled(p, 3.5, icons::ACCENT); } else { ui.painter().circle_stroke(p, 3.0, Stroke::new(1.0, ui.visuals().text_color())); }
            if resp.clicked() && resp.interact_pointer_pos().is_some_and(|q| (q - p).length() < 5.5) { self.num_anchor = me; }
        } }
        resp.on_hover_text("Which point of the selection XPos and YPos refer to; sizing and turning keep it still");
    }

    /// Creation Tools, Sketch Tools and Modifiers, down the left side. On a short screen the column scrolls (mouse
    /// wheel over it, or drag its thin scroll bar), so no button is ever cut off.
    fn tools(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.add_space(4.0);
        bars::flow(ui, self.bar_down, "tool column", |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            self.grip(ui, 2);
            // The three groups' buttons, in your own order (Rearrange buttons on the column's right-click menu).
            if self.arrange { tool_order::arrange_note(ui, &mut self.arrange, self.bar_down); }
            for (g, bar) in [(0usize, 2usize), (1, 10), (2, 4)] {
                if !self.bars[bar] { continue; }
                self.tool_group(ui, g, s);
                if g < 2 { ui.separator(); }
            }
            ui.add_space(4.0);
        });
    }
    /// The selected picture, when exactly one picture is selected.
    fn one_picture(&self) -> Option<usize> { match self.ed.sel[..] { [i] if matches!(self.ed.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Image { .. })) => Some(i), _ => None } }
    fn picture_at(&self, i: Option<usize>) -> Option<(usize, Adjust, usize, usize)> {
        let i = i?;
        match &self.ed.doc.objs.get(i)?.kind { Kind::Image { adj, w, h, .. } => Some((i, *adj, *w, *h)), _ => None }
    }

    fn adjust_window(&mut self, ctx: &egui::Context) {
        let Some((i, before, _, _)) = self.picture_at(self.adj_win) else { self.adj_win = None; return };
        let mut a = before;
        let mut open = true;
        let o = self.ed.doc.objs[i].clone();
        let lay = self.ed.doc.layers[o.layer].clone();
        let mut l2 = lay.clone();
        let tex = if lay.mode == Mode::Image { self.preview_texture(ctx, &o, &lay) } else { None };
        egui::Window::new("Adjust picture").fits(ctx, feel::title_id("Adjust picture")).open(&mut open).collapsible(false).default_width(360.0).show(ctx, |ui| {
            ui.label("Changes how the picture burns. The original picture is kept, so you can always reset.");
            egui::Grid::new("adj").num_columns(2).show(ui, |ui| {
                ui.label("Brightness"); crate::ui::feel::slide(ui, egui::Slider::new(&mut a.brightness, -100.0..=100.0)); ui.end_row();
                ui.label("Contrast"); crate::ui::feel::slide(ui, egui::Slider::new(&mut a.contrast, -100.0..=100.0)); ui.end_row();
                ui.label("Gamma (mid-tones)"); crate::ui::feel::slide(ui, egui::Slider::new(&mut a.gamma, 0.1..=10.0).logarithmic(true)); ui.end_row();
                ui.label("Sharpen radius"); crate::ui::feel::slide(ui, egui::Slider::new(&mut a.sharpen_radius, 0.0..=50.0).suffix(" px")); ui.end_row();
                ui.label("Sharpen amount"); crate::ui::feel::slide(ui, egui::Slider::new(&mut a.sharpen_amount, 0.0..=1500.0).suffix("%")); ui.end_row();
            });
            if ui.button("Reset").clicked() { a = Adjust::default(); }
            ui.separator();
            ui.strong(format!("Layer {:02} settings (they apply to every picture on this layer)", o.layer));
            egui::Grid::new("adj-lay").num_columns(2).show(ui, |ui| {
                ui.label("Image Mode"); egui::ComboBox::from_id_salt("adj-mode").selected_text(l2.pic.dither.name()).show_ui(ui, |ui| for d in Dither::ALL { ui.selectable_value(&mut l2.pic.dither, d, d.name()).on_hover_text(d.about()); }); ui.end_row();
                ui.label("Line Interval"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l2.interval).range(0.02..=2.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Distance between burned lines"); ui.end_row();
                let mut dpi = 25.4 / l2.interval.max(0.001);
                ui.label("DPI"); if crate::ui::feel::num(ui, egui::DragValue::new(&mut dpi).range(12.7..=1270.0).speed(1.0).max_decimals(0)).on_hover_text("The same as Line Interval, as dots per inch").changed() { l2.interval = (25.4 / dpi).clamp(0.02, 2.0); } ui.end_row();
                if l2.pic.dither == Dither::Halftone {
                    ui.label("Cells per Inch"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l2.pic.cells_per_inch).range(5.0..=300.0).speed(0.5)); ui.end_row();
                    ui.label("Halftone Angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l2.pic.halftone_angle).range(-90.0..=90.0).suffix("°")); ui.end_row();
                }
                ui.label("Negative Image"); ui.checkbox(&mut l2.pic.negative, "").on_hover_text("Swap light and dark: for slate, dark tiles, mirrors, and acrylic engraved from the back"); ui.end_row();
            });
            match tex {
                Some((id, b)) => { let (w, h) = ((b[2] - b[0]) as f32, (b[3] - b[1]) as f32); let k = 320.0 / w.max(h).max(1e-3); ui.image((id, Vec2::new(w * k, h * k))); }
                None => { ui.label(format!("Put the picture on a Picture layer to see the dots here (it is on layer {:02}).", o.layer)); }
            }
        });
        if l2 != lay {
            if !self.adj_kept { self.ed.keep(); self.adj_kept = true; }
            self.ed.doc.layers[o.layer] = l2;
        }
        if a != before && a.valid() {
            if !self.adj_kept { self.ed.keep(); self.adj_kept = true; }
            self.ed.set_adjust(i, a);
        }
        if !ctx.input(|i| i.pointer.any_down()) { self.adj_kept = false; }
        if !open { self.adj_win = None; }
    }

    fn trace_window(&mut self, ctx: &egui::Context) {
        let Some((i, _, w, h)) = self.picture_at(self.trace_win) else { self.trace_win = None; self.trace_prev = None; self.trace_ui.tex = None; return };
        let mut s = self.trace_set;
        if s.area.is_some_and(|a| a[2] > w || a[3] > h || a[0] >= a[2] || a[1] >= a[3]) { s.area = None; }
        // Trace by Color needs the picture's colour copy (pictures imported before 0.25.0, or grey ones, have none).
        let color = self.ed.has_color(i);
        if !color { s.by_color = None; }
        let rgb = match &self.ed.doc.objs[i].kind { Kind::Image { rgb: Some(c), .. } if color => Some(c.clone()), _ => None };
        // The preview is worked out in the background; this collects it and starts the next when the sliders moved.
        if let Some(k) = trace_ui::key(i, &self.ed.doc.objs[i], s) { self.trace_ui.step(ctx, k, &self.ed.doc.objs[i], &mut self.trace_prev); }
        let (mut open, mut go) = (true, 0u8);
        let fresh = self.trace_ui.tex.as_ref().is_some_and(|t| trace_ui::key(i, &self.ed.doc.objs[i], s) == Some(t.0)) && !self.trace_ui.working();
        let tu = &mut self.trace_ui;
        egui::Window::new("Trace picture").open(&mut open).collapsible(false).resizable(true).default_height(460.0).fits(ctx, feel::title_id("Trace picture")).show(ctx, |ui| {
            ui.label("Turns parts of the picture into shapes you can cut, fill or edit. What will be traced shows in yellow.");
            ui.horizontal(|ui| {
                let mut by = s.by_color.is_some();
                let a = ui.radio_value(&mut by, false, "Trace by shade").on_hover_text("Traces the dark parts (set by Threshold, or High pass for photos)");
                let b = ui.add_enabled(color, egui::RadioButton::new(by, "Trace by colour")).on_hover_text("Traces one colour: click it on the picture below, and set how close a colour must be with Tolerance").on_disabled_hover_text("This picture has no colour (it is grey, or was imported before BurnWorks 0.25.0: import it again to trace by colour).");
                if b.clicked() { by = true; }
                if a.changed() || b.clicked() { s.by_color = by.then_some((tu.color, tu.color_tol)); }
            });
            // The picture on the left and the settings beside it, so the window is wide rather than tall and fits a short screen.
            // The height left in the window (inside the row below, egui gives only one line's height).
            let tall = ui.available_height();
            ui.horizontal_top(|ui| { ui.vertical(|ui| {
            // The picture with the yellow preview; drag a box on it to trace only that part.
            if let Some((_, tex)) = &tu.tex {
                // As tall as the window: drag its edge or corner to make the picture bigger. The wheel zooms in
                // where the pointer is; the scroll bars move about a zoomed picture.
                let room = (tall - 30.0).min(ctx.content_rect().height() - 190.0).max(160.0);
                // Its height follows the window; its width may not push the settings off the screen.
                let wide = (ctx.content_rect().width() - 480.0).max(160.0);
                let fit = (room / h as f32).min(wide / w as f32).min(8.0);
                let view = Vec2::new(w as f32 * fit, h as f32 * fit);
                tu.view = view;
                let old = tu.zoom;
                ui.horizontal(|ui| {
                    if ui.small_button("−").on_hover_text("Zoom out").clicked() { tu.zoom /= 1.5; }
                    if ui.small_button("+").on_hover_text("Zoom in (or turn the mouse wheel over the picture)").clicked() { tu.zoom *= 1.5; }
                    if ui.add_enabled(tu.zoom != 1.0, egui::Button::new("Fit").small()).on_hover_text("The whole picture").clicked() { tu.zoom = 1.0; }
                    ui.weak(format!("{:.0}%", fit * tu.zoom * 100.0));
                });
                let over = ui.rect_contains_pointer(Rect::from_min_size(ui.cursor().min, view));
                let wheel = if over { ui.input(|i| i.events.iter().map(|e| match e { egui::Event::MouseWheel { delta, modifiers, .. } if !modifiers.ctrl && !modifiers.command => delta.y, _ => 0.0 }).sum::<f32>() + i.zoom_delta().ln() * 200.0) } else { 0.0 };
                if wheel != 0.0 { tu.zoom *= (wheel / 200.0).exp(); }
                tu.zoom = tu.zoom.clamp(1.0, 64.0 / fit.max(0.01)).max(1.0);
                // Keep the point under the pointer (or the middle, for the buttons) where it is.
                if tu.zoom != old {
                    let at = ui.input(|i| i.pointer.hover_pos()).filter(|_| over).map(|q| q - ui.cursor().min).unwrap_or(view / 2.0);
                    let off = tu.scroll_to.unwrap_or(Vec2::ZERO);
                    tu.scroll_to = Some(((off + at) * (tu.zoom / old) - at).max(Vec2::ZERO));
                }
                let fit = fit * tu.zoom;
                let mut sa = egui::ScrollArea::both().id_salt("trace view").max_width(view.x).max_height(view.y).auto_shrink([true, true]).scroll_source(egui::scroll_area::ScrollSource::SCROLL_BAR);
                if let Some(o) = tu.scroll_to.take().filter(|_| tu.zoom != old) { sa = sa.scroll_offset(o); }
                let shown = sa.show(ui, |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w as f32 * fit, h as f32 * fit), Sense::click_and_drag());
                let pa = ui.painter_at(r);
                pa.image(tex.id(), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                let to_px = |p: Pos2| (((p.x - r.min.x) / fit).clamp(0.0, w as f32), ((p.y - r.min.y) / fit).clamp(0.0, h as f32));
                let to_scr = |q: (f32, f32)| Pos2::new(r.min.x + q.0 * fit, r.min.y + q.1 * fit);
                // A click: Trace by Color picks the colour there; otherwise it goes back to the whole picture.
                if resp.clicked() {
                    match (&rgb, s.by_color, resp.interact_pointer_pos()) {
                        (Some(c), Some((_, tol)), Some(p)) => { let q = to_px(p); let k = ((q.1 as usize).min(h - 1) * w + (q.0 as usize).min(w - 1)) * 3; tu.color = [c[k], c[k + 1], c[k + 2]]; s.by_color = Some((tu.color, tol)); }
                        _ => s.area = None,
                    }
                }
                if resp.drag_started() { if let Some(p) = resp.interact_pointer_pos() { let q = to_px(p); tu.drag = Some((q, q)); } }
                if resp.dragged() { if let (Some(p), Some(d)) = (resp.interact_pointer_pos(), tu.drag.as_mut()) { d.1 = to_px(p); } }
                if resp.drag_stopped() {
                    if let Some((a, b)) = tu.drag.take() {
                        let (x0, y0, x1, y1) = (a.0.min(b.0).floor() as usize, a.1.min(b.1).floor() as usize, (a.0.max(b.0).ceil() as usize).min(w), (a.1.max(b.1).ceil() as usize).min(h));
                        // A click (no real box) goes back to the whole picture.
                        s.area = (x1 > x0 + 2 && y1 > y0 + 2).then_some([x0, y0, x1, y1]);
                    }
                }
                let boxed = match tu.drag { Some((a, b)) => Some(Rect::from_two_pos(to_scr(a), to_scr(b))), None => s.area.map(|a| Rect::from_min_max(to_scr((a[0] as f32, a[1] as f32)), to_scr((a[2] as f32, a[3] as f32)))) };
                if let Some(b) = boxed { pa.rect_stroke(b, CornerRadius::ZERO, Stroke::new(1.5, Color32::from_rgb(90, 200, 255)), StrokeKind::Middle); }
                resp.on_hover_cursor(egui::CursorIcon::Crosshair).on_hover_text(if s.by_color.is_some() { "Click a colour to trace it. Drag a box to trace only the part inside it. The wheel zooms." } else { "Drag a box to trace only the part inside it. Click once to trace the whole picture again. The wheel zooms." });
                });
                tu.scroll_to = Some(shown.state.clamped_offset());
            } else {
                ui.horizontal(|ui| { ui.spinner(); ui.label("Getting the preview ready..."); });
            }
            }); ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label("Trace area:");
                match s.area { Some(a) => { ui.label(format!("{} × {} px box", a[2] - a[0], a[3] - a[1])); if ui.button("Whole picture").clicked() { s.area = None; } } None => { ui.weak("the whole picture (drag a box on it, or on the picture on the design, to choose a part)"); } }
            });
            egui::Grid::new("tr").num_columns(2).show(ui, |ui| {
                if let Some((c, mut tol)) = s.by_color {
                    ui.label("Colour");
                    ui.horizontal(|ui| { let (sw, _) = ui.allocate_exact_size(Vec2::new(28.0, 16.0), Sense::hover()); ui.painter().rect_filled(sw, CornerRadius::same(2), Color32::from_rgb(c[0], c[1], c[2])); ui.painter().rect_stroke(sw, CornerRadius::same(2), Stroke::new(1.0, Color32::GRAY), StrokeKind::Middle); ui.weak("click the picture above to pick another"); }); ui.end_row();
                    ui.label("Tolerance").on_hover_text("How different a colour may be from the one picked and still be traced: 0 only that very colour, higher takes in more shades of it.");
                    if crate::ui::feel::slide(ui, egui::Slider::new(&mut tol, 0.0..=100.0).integer()).changed() { tu.color_tol = tol; s.by_color = Some((c, tol)); }
                    ui.end_row();
                } else {
                ui.label("Threshold").on_hover_text("How dark a part must be to be traced. Raise it to take in lighter parts too."); let mut t = s.threshold as f64; if crate::ui::feel::slide(ui, egui::Slider::new(&mut t, 1.0..=255.0)).changed() { s.threshold = t as u8; } ui.end_row();
                let mut hp = s.high_pass > 0.0;
                if ui.checkbox(&mut hp, "High pass").on_hover_text("Traces what is darker than the area round it, so a shaded background or uneven light matters less. Good for photos; it finds edges and fine detail.").changed() { s.high_pass = if hp { tu.hp_last.max(1.0) } else { 0.0 }; }
                ui.add_enabled_ui(hp, |ui| { let mut v = if hp { s.high_pass } else { tu.hp_last }; if crate::ui::feel::slide(ui, egui::Slider::new(&mut v, 1.0..=100.0).logarithmic(true).suffix(" px")).changed() { tu.hp_last = v; if hp { s.high_pass = v; } } }); ui.end_row();
                }
                ui.label("Low pass (smoothing)").on_hover_text("Blurs the picture a little first, so specks and rough edges are smoothed away."); crate::ui::feel::slide(ui, egui::Slider::new(&mut s.smooth, 0.0..=10.0).step_by(1.0).suffix(" px")); ui.end_row();
                ui.label("Scale").on_hover_text("Lower: quicker and rounder, with less detail. Higher: smoother edges on small or pixelated pictures."); crate::ui::feel::slide(ui, egui::Slider::new(&mut s.scale, 25.0..=400.0).logarithmic(true).suffix(" %")); ui.end_row();
                ui.label(if s.centre_line { "Leave out lines shorter than" } else { "Leave out specks smaller than" }); crate::ui::feel::slide(ui, egui::Slider::new(&mut s.ignore, 0.0..=500.0).logarithmic(true).suffix(if s.centre_line { " px" } else { " px²" })); ui.end_row();
                ui.label("Allowed wander"); crate::ui::feel::slide(ui, egui::Slider::new(&mut s.tolerance, 0.0..=5.0).suffix(" px")); ui.end_row();
                ui.label("Centre line"); ui.checkbox(&mut s.centre_line, "follow the middle of strokes"); ui.end_row();
                ui.label(""); ui.checkbox(&mut self.trace_del, "Delete the picture after tracing").on_hover_text("Remove the picture from the design once the shapes are made (Ctrl+Z brings it back). Not used by Trace and detach, which keeps the traced part of the picture."); ui.end_row();
            });
            match &self.trace_prev {
                Some(p) if fresh => { ui.label(format!("{} shapes found (shown in light blue on the design).", p.3.len())); }
                _ => { ui.horizontal(|ui| { ui.spinner(); ui.label("Working..."); }); }
            }
            ui.label(format!("The shapes go on the current layer ({:02}).", self.layer));
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Trace").strong()).on_hover_text("Every edge: outlines and the holes inside them").clicked() { go = 1; }
                if ui.add_enabled(!s.centre_line, egui::Button::new("Trace outer edge")).on_hover_text("Only the outside edge of each part: no holes, nothing inside another shape").clicked() { go = 2; }
                if ui.add_enabled(!s.centre_line, egui::Button::new("Trace and detach")).on_hover_text("Traces the outer edges and cuts the picture to them: the rest of the picture is removed, so only the traced part is left (and burns)").clicked() { go = 3; }
            });
            }); });
        });
        self.trace_set = s;
        if go > 0 {
            // Outlines on a Picture layer would be burned as a picture, not cut: they go on a free line layer instead.
            if go != 3 && self.ed.doc.layers[self.layer].mode == Mode::Image { self.layer = self.ed.line_layer(self.layer); }
            let len0 = self.ed.doc.objs.len();
            let n = match go { 2 => self.ed.trace(i, &TraceSettings { outer_only: true, ..s }, self.layer), 3 => self.ed.trace_detach(i, &s, self.layer), _ => self.ed.trace(i, &s, self.layer) };
            let made = self.ed.doc.objs.len() > len0;
            // The new shapes are one object, added last; with the picture deleted it moves down one place.
            if go != 3 && self.trace_del && made { self.ed.sel = vec![i]; self.ed.delete(); self.ed.sel = vec![self.ed.doc.objs.len() - 1]; }
            else if made { self.ed.sel = vec![self.ed.doc.objs.len() - 1]; }
            self.message = Some(if n == 0 { "Nothing was found to trace.\n\nHow to fix it: raise the Threshold, or turn on High pass for a photo; check the yellow shows on the part you want.".into() }
                else if go == 3 { format!("Traced {n} shapes onto layer {:02} and cut the picture to them: the rest of the picture is removed. Ctrl+Z puts it back.", self.layer) }
                else { format!("Traced {n} shapes onto layer {:02}. They are selected, so you can move or change them.", self.layer) });
            open = false;
        }
        if !open { self.trace_win = None; self.trace_prev = None; self.trace_ui.tex = None; self.trace_ui.drag = None; }
    }

    /// The picture as it will burn, for the screen. Kept until anything that affects it changes.
    fn preview_texture(&mut self, ctx: &egui::Context, o: &Obj, l: &Layer) -> Option<(egui::TextureId, [f64; 4])> {
        let Kind::Image { px, adj, .. } = &o.kind else { return None };
        let dots = self.prefs.pic_dots;
        let key = Prev { px: px.clone(), m: [o.at[0], o.at[1], o.at[2], o.at[3]], adj: *adj, pic: l.pic, interval: l.interval, dots };
        let b = o.bounds();
        if let Some(p) = self.previews.iter().find(|p| std::sync::Arc::ptr_eq(&p.0.px, px) && p.0 == key) { return Some((p.1.id(), b)); }
        let (g, rgba) = o.preview(l, 700, dots)?;
        // Dots are smoothed when shrunk on screen (mipmaps), so a zoomed-out picture shows its tones, not a speckle.
        let how = if dots { egui::TextureOptions { minification: egui::TextureFilter::Linear, mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::NEAREST } } else { egui::TextureOptions::LINEAR };
        let t = ctx.load_texture("preview", egui::ColorImage::from_rgba_unmultiplied([g.w, g.h], &rgba), how);
        let id = t.id();
        self.previews.push((key, t));
        if self.previews.len() > 24 { drop(self.previews.remove(0)); }
        Some((id, b))
    }

    fn mirror(&mut self, across: bool) { if let Some(b) = self.ed.bounds() { self.ed.keep(); self.ed.transform(&about(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0), if across { [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, -1.0, 0.0, 0.0] })); } }

    /// Color Palette: one swatch per layer (00 to 29), then the two tool layers.
    fn palette(&mut self, ui: &mut egui::Ui) {
        bars::flow(ui, self.bar_down, "palette", |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(3.0, 3.0);
            self.grip(ui, 3);
            for i in 0..BURN_LAYERS {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(3), layer_color(i));
                if self.layer == i { ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside); }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("{i:02}"), FontId::proportional(12.0), Color32::BLACK);
                if resp.on_hover_text(format!("Layer {i:02}: new shapes go here, and selected shapes move here")).clicked() { self.layer = i; self.ed.set_layer(i); }
            }
            ui.add_space(10.0);
            for (k, t) in ["T1", "T2"].iter().enumerate() {
                let i = T1 + k;
                let (r, resp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(3), layer_color(i));
                if self.layer == i { ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside); }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, *t, FontId::proportional(12.0), Color32::BLACK);
                if resp.on_hover_text(format!("Tool layer {t}: guides, jigs and notes you can see but that never burn")).clicked() { self.layer = i; self.ed.set_layer(i); }
            }
        });
    }

    /// Status bar: what the mouse may do, the pointer position, the laser state.
    fn status(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.horizontal(|ui| {
            for (i, (n, tip)) in [("Move", "Allow moving shapes with the mouse"), ("Size", "Allow sizing shapes with the handles"), ("Rotate", "Allow turning shapes with the round handle")].iter().enumerate() { ui.toggle_value(&mut self.allow[i], *n).on_hover_text(*tip); }
            ui.toggle_value(&mut self.shear, "Shear").on_hover_text("When on, the middle handles on each side slant the shapes instead of stretching them");
            ui.separator();
            ui.label(if units::inch() { format!("x: {:.3}, y: {:.3} in", self.mouse.0 / 25.4, self.mouse.1 / 25.4) } else { format!("x: {:.2}, y: {:.2} mm", self.mouse.0, self.mouse.1) });
            ui.separator();
            ui.label(format!("{} shapes, {} selected", self.ed.doc.objs.len(), self.ed.sel.len()));
            ui.separator();
            match &self.laser {
                None => { ui.label("No laser connected"); }
                Some(l) => {
                    if l.pretend { ui.label(RichText::new("PRACTICE LASER").color(Color32::LIGHT_BLUE).strong()); }
                    ui.label(state_word(s));
                    if s.may_be_on { ui.label(RichText::new("LASER MAY BE ON").color(RED).strong()); }
                }
            }
            if let Some(p) = self.job_progress(s) {
                ui.separator();
                ui.add(egui::ProgressBar::new(p.fraction as f32).desired_width(140.0).text(format!("{:.0}%", p.fraction * 100.0)));
                if p.paused { ui.label(RichText::new(format!("Paused after {}; the clock is stopped", crate::jobsim::clock(p.elapsed))).strong()); }
                else { ui.label(format!("{} left · done {}", crate::jobsim::clock(p.left), crate::jobtime::finish_at(p.left))).on_hover_text(format!("Running for {} (pauses not counted). The time left is an estimate, corrected by how fast this job is really going.", crate::jobsim::clock(p.elapsed))); }
            } else if let Some(t) = &self.last_job { ui.separator(); ui.label(t); }
        });
    }

    fn panel(&mut self, ui: &mut egui::Ui, p: usize, s: &Snap) {
        match p {
            P_CUTS => { let before = self.ed.doc.layers.clone(); self.layers(ui); self.remember_layers(&before, ui.ctx()); self.pictures_list(ui); }
            P_LASER => self.laser_panel(ui, s),
            P_MOVE => self.move_panel(ui, s),
            P_CONSOLE => self.console_panel(ui, s),
            7 => self.macro_panel(ui, s),
            8 => { let before = self.ed.doc.layers.clone(); self.material_panel(ui); self.remember_layers(&before, ui.ctx()); }
            0 => self.art_panel(ui, s),
            12 => self.vartext_panel(ui),
            10 => self.pages_panel(ui),
            11 => self.shape_panel(ui),
            6 => self.file_list_panel(ui, s),
            2 => self.camera_panel(ui),
            1 => {
                ui.label("Print and Cut lines the laser up with a printed sheet using two printed target marks.");
                if ui.button("Open the Print and Cut steps").clicked() { self.pc_win = true; }
                ui.label(match self.pc_mode { 1 => "Alignment: ON (with scaling)", 2 => "Alignment: ON (no scaling)", _ => "Alignment: off" });
            }
            _ => {
                let what = ["Keeps your own shapes and designs ready to drop into any project.", "Lines up a printed sheet with the laser using the camera.", "Shows the camera picture under your design so you can place it on the material.",
                    "", "", "", "A list of design files to burn one after another.", "Buttons that send your own saved commands. They pass the same safety gate as jobs.",
                    "Saved speed and power settings for each material, ready to apply to a layer.", "", "Several designs in one project, one per page.", "The exact settings of the selected shape.",
                    "Serial numbers, dates and lists from a CSV file, placed into text."][p];
                ui.add_space(8.0);
                ui.label(RichText::new(PANELS[p].0).strong());
                ui.label(what);
                ui.label(RichText::new(actions::later(PANELS[p].1)).italics());
            }
        }
    }

    /// Cuts / Layers: one row per layer in use, buttons to reorder, and the chosen layer's main settings.
    fn layers(&mut self, ui: &mut egui::Ui) {
        let mut used: Vec<usize> = self.ed.doc.objs.iter().map(|o| o.layer).collect();
        used.sort_by_key(|&i| (self.ed.doc.layers[i].priority, i));
        used.dedup();
        if used.is_empty() { ui.label("Draw or import something and its layer appears here. Pick the layer for new shapes from the colours at the bottom."); }
        else {
            let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            egui::Grid::new("layer-grid").striped(true).num_columns(9).spacing([7.0, 4.0]).show(ui, |ui| {
                for h in [" #", "Layer", "Mode", "Speed", "Power %", "Output", "Show", "Air", ""] { ui.weak(h); }
                ui.end_row();
                for &i in &used {
                    let (r, sw) = ui.allocate_exact_size(Vec2::new(26.0, 18.0), Sense::click());
                    ui.painter().rect_filled(r, CornerRadius::same(3), layer_color(i));
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, if i >= T1 { format!("T{}", i - T1 + 1) } else { format!("{i:02}") }, FontId::proportional(11.0), Color32::BLACK);
                    if self.layer == i { ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside); }
                    let l = &mut self.ed.doc.layers[i];
                    let a = ui.add(egui::Label::new(l.name.trim().to_string()).sense(Sense::click()));
                    let b = ui.add(egui::Label::new(mode_name(l.mode)).sense(Sense::click()));
                    let tip = "Click to select this layer's shapes (Shift or Ctrl: add or take away). Right-click for more. Double-click for every setting.";
                    let (a, b) = (a.on_hover_text(tip), b.on_hover_text(tip));
                    let was = l.clone();
                    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 1.0; feel::speed_spin(ui, &mut l.speed); });
                    ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 1.0; feel::power_spin(ui, l); });
                    if *l != was { self.ed.changed = true; }
                    ui.checkbox(&mut l.output, "").on_hover_text("Untick to skip this layer when burning");
                    let mut show = !self.ed.doc.hidden[i];
                    if ui.checkbox(&mut show, "").on_hover_text("Untick to hide this layer on screen (it still burns if Output is ticked)").changed() { self.ed.doc.hidden[i] = !show; self.ed.changed = true; }
                    ui.checkbox(&mut l.air, "").on_hover_text("Air assist");
                    let e = ui.small_button("Edit");
                    ui.end_row();
                    if sw.clicked() || a.clicked() || b.clicked() { self.layer = i; self.select_layer_shapes(i, add); }
                    if e.clicked() || [&sw, &a, &b].iter().any(|r| r.double_clicked()) { self.edit_layer = Some(i); self.coach_done(coach::SEEN_LAYER); }
                    for r in [&sw, &a, &b] { r.context_menu(|ui| self.layer_row_menu(ui, i, &used)); }
                }
            });
        }
        let cur = self.layer;
        let at = used.iter().position(|&i| i == cur);
        ui.horizontal(|ui| {
            if ui.add_enabled(at.is_some_and(|k| k > 0), egui::Button::new("Move Up")).on_hover_text("Burn this layer earlier").clicked() { self.reorder(&used, at.unwrap(), true); }
            if ui.add_enabled(at.is_some_and(|k| k + 1 < used.len()), egui::Button::new("Move Down")).on_hover_text("Burn this layer later").clicked() { self.reorder(&used, at.unwrap(), false); }
            if ui.add_enabled(at.is_some(), egui::Button::new("Delete")).on_hover_text("Delete every shape on this layer").clicked() { let k = cur; self.ed.select_where(|o| o.layer == k); self.ed.delete(); }
            if ui.button("Copy").on_hover_text("Copy this layer's settings").clicked() { self.layer_clip = Some(self.ed.doc.layers[cur].clone()); }
            if ui.add_enabled(self.layer_clip.is_some(), egui::Button::new("Paste")).on_hover_text("Paste copied settings onto this layer (its name is kept)").clicked() {
                if let Some(mut l) = self.layer_clip.clone() { let me = &mut self.ed.doc.layers[cur]; l.name = me.name.clone(); l.priority = me.priority; *me = l; self.ed.changed = true; }
            }
        });
        ui.separator();
        let l = &mut self.ed.doc.layers[cur];
        egui::Grid::new("layer-quick").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Layer Color"); let (r, _) = ui.allocate_exact_size(Vec2::new(60.0, 18.0), Sense::hover()); ui.painter().rect_filled(r, CornerRadius::same(3), layer_color(cur));
            ui.label("Speed"); ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 1.0; units::speed_edit(ui, &mut l.speed, 1.0, 60000.0); if let Some((d, _)) = feel::arrows(ui, "Faster or slower") { l.speed = (l.speed + d * feel::speed_step()).clamp(1.0, 60000.0); } }); ui.end_row();
            ui.label("Interval (mm)"); crate::ui::feel::num_on(ui, l.mode != Mode::Line, egui::DragValue::new(&mut l.interval).range(0.02..=10.0).speed(0.01));
            ui.label("Pass Count"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.passes).range(1..=100)); ui.end_row();
            ui.label("Power Max (%)"); ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 1.0; feel::power_spin(ui, l); });
            let p = l.power.percent();
            let mut q = l.min_power.percent();
            ui.label("Power Min (%)"); ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 1.0; if feel::spin(ui, &mut q, feel::POWER_STEP, 0.0, p, "More or less power at corners and slow parts") { l.min_power = Power::saturating(q.min(p)); } });
            ui.end_row();
        });
        ui.weak("Power can never be set above 100%. Double-click a row (or Edit) for every setting.");
    }

    /// Moves a layer up or down the burn order.
    fn reorder(&mut self, used: &[usize], k: usize, up: bool) {
        for (n, &i) in used.iter().enumerate() { self.ed.doc.layers[i].priority = n as i32; }
        let j = if up { k - 1 } else { k + 1 };
        self.ed.doc.layers[used[k]].priority = j as i32;
        self.ed.doc.layers[used[j]].priority = k as i32;
        self.ed.changed = true;
    }

    /// Boolean Assistant previews: the four results for the two selected shapes (Union, A minus B, B minus A,
    /// Intersection) and the box round both, worked out on a copy and kept until the selection or design changes.
    fn bool_preview(&mut self) -> Option<([f64; 4], Vec<Vec<Vec<Pt>>>)> {
        let key = (self.ed.sel.clone(), self.ed.undo_steps(), self.ed.doc.objs.len());
        if let Some((k, v)) = &self.bool_cache { if *k == key { return v.clone(); } }
        let two: Vec<Obj> = self.ed.sel.iter().map(|&i| self.ed.doc.objs[i].clone()).collect();
        let b = two.iter().map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        let res: Vec<Vec<Vec<Pt>>> = [Bool::Union, Bool::Subtract, Bool::SubtractOther, Bool::Intersect].iter().map(|op| {
            let mut e = Editor::default();
            for o in &two { e.doc.objs.push(o.clone()); }
            e.sel = vec![0, 1];
            if e.boolean(*op).is_err() { return vec![]; }
            e.doc.objs.iter().flat_map(|o| o.outlines()).map(|p| p.pts).collect()
        }).collect();
        let v = if b[0] < b[2] { Some((b, res)) } else { None };
        self.bool_cache = Some((key, v.clone()));
        v
    }

    fn layer_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.edit_layer else { return };
        let mut open = true;
        let use_z = self.use_z;
        let accel = self.accel(&self.snap());
        let l = &mut self.ed.doc.layers[i];
        let subs = &mut self.ed.doc.subs;
        let adv = &mut self.layer_adv;
        let mut def_act = 0u8;
        egui::Window::new(format!("Layer {i:02} settings")).fits(ctx, feel::title_id((format!("Layer {i:02} settings")).clone())).open(&mut open).collapsible(false).default_width(360.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Reset to Default").on_hover_text("Put back the starting settings for this layer colour (yours if you made any, otherwise BurnWorks's)").clicked() { def_act = 1; }
                if ui.button("Make Default").on_hover_text("New designs start this layer colour with these settings").clicked() { def_act = 2; }
                if ui.button("Make Default for All").on_hover_text("New designs start every layer colour with these settings (each keeps its own name)").clicked() { def_act = 3; }
            });
            egui::Grid::new("lg-top").num_columns(2).show(ui, |ui| {
                ui.label("Name"); ui.text_edit_singleline(&mut l.name); ui.end_row();
                ui.label("Mode");
                egui::ComboBox::from_id_salt("mode").selected_text(mode_name(l.mode)).show_ui(ui, |ui| for m in [Mode::Line, Mode::Fill, Mode::OffsetFill, Mode::Image] { ui.selectable_value(&mut l.mode, m, mode_name(m)).on_hover_text(match m { Mode::Line => "Burns along the outlines: cutting and scoring", Mode::Fill => "Fills shapes line by line, like a printer: engraving", Mode::OffsetFill => "Fills shapes with outlines that follow their shape, from the outside in", Mode::Image => "For pictures: shades become dots" }); })
                    .response.on_hover_text("Line cuts or scores the outlines; Fill and Offset Fill engrave the inside of shapes; Image is for pictures");
                ui.end_row();
                ui.label("Speed"); units::speed_edit(ui, &mut l.speed, 1.0, 60000.0).on_hover_text("How fast the head moves while burning this layer (Edit > Settings chooses mm/min or mm/s)"); ui.end_row();
                let mut p = l.power.percent();
                ui.label("Max Power");
                if crate::ui::feel::slide(ui, egui::Slider::new(&mut p, 0.0..=100.0).suffix("%")).on_hover_text("Power at full speed. Never above 100%.").changed() { l.power = Power::saturating(p); if l.min_power.percent() > p { l.min_power = l.power; } }
                ui.end_row();
                ui.label("Constant Power Mode"); ui.checkbox(&mut l.constant_power, "").on_hover_text("On: the same power everywhere (M3). Off: the laser lowers the power by itself while slowing down for corners (laser mode, M4), which stops corners burning darker."); ui.end_row();
                ui.label("Air Assist"); ui.checkbox(&mut l.air, "").on_hover_text("Use air assist for this layer. Your pump is switched by hand, so the Start window asks you to switch it on."); ui.end_row();
                ui.label("Number of Passes"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.passes).range(1..=100)).on_hover_text("How many times to burn this layer"); ui.end_row();
            });
            ui.horizontal(|ui| { ui.selectable_value(adv, false, "Common"); ui.selectable_value(adv, true, "Advanced"); });
            ui.separator();
            if *adv {
                egui::Grid::new("lg-adv").num_columns(2).show(ui, |ui| {
                    ui.label("Order"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.priority)).on_hover_text("Layers with a lower number burn first"); ui.end_row();
                    if l.mode == Mode::Line {
                        let whole = l.gaps == Gaps::None;
                        ui.label("Overcut"); crate::ui::feel::num_on(ui, whole, egui::DragValue::new(&mut l.overcut).range(0.0..=20.0).speed(0.1).len_unit()).on_hover_text("Burn this far past the start of each closed shape again, so thick material is cut right through where the cut began and ended").on_disabled_hover_text("Not used with Perforation or Tabs"); ui.end_row();
                        ui.label("Lead-In"); crate::ui::feel::num_on(ui, whole, egui::DragValue::new(&mut l.lead_in).range(0.0..=20.0).speed(0.1).len_unit()).on_hover_text("Start this far before each line, in line with its first stretch (a short straight lead). 0 is off.").on_disabled_hover_text("Not used with Perforation or Tabs"); ui.end_row();
                        ui.label("Lead-Out"); crate::ui::feel::num_on(ui, whole, egui::DragValue::new(&mut l.lead_out).range(0.0..=20.0).speed(0.1).len_unit()).on_hover_text("Carry on this far past the end of each line, in line with its last stretch. 0 is off.").on_disabled_hover_text("Not used with Perforation or Tabs"); ui.end_row();
                        let leads = whole && (l.lead_in > 0.0 || l.lead_out > 0.0);
                        ui.label("Lead In/Out style"); ui.horizontal(|ui| { ui.add_enabled(leads, egui::RadioButton::new(!l.lead_arc, "Line")).on_hover_text("A straight lead").clicked().then(|| l.lead_arc = false); ui.add_enabled(leads, egui::RadioButton::new(l.lead_arc, "Arc")).on_hover_text("A quarter circle on the outside that meets the cut smoothly (less of a mark where the cut starts)").clicked().then(|| l.lead_arc = true); }); ui.end_row();
                        ui.label("Lead angle"); crate::ui::feel::num_on(ui, leads && !l.lead_arc, egui::DragValue::new(&mut l.lead_angle).range(-90.0..=90.0).speed(0.5).suffix("°")).on_hover_text("Turn the straight leads away from the cut. For closed shapes, + is outside the shape, - inside.").on_disabled_hover_text("Used by straight leads, with a Lead-In or Lead-Out set"); ui.end_row();
                        let mut zero = 0.0;
                        ui.label("Start / End Pause"); crate::ui::feel::num_on(ui, false, egui::DragValue::new(&mut zero).suffix(" ms")).on_disabled_hover_text("Not built yet: a pause needs a timed wait (G4) with the laser held at a set power, which the safety gate and job checker do not allow yet. Use an Overcut or an extra pass meanwhile."); ui.end_row();
                    }
                    if l.mode == Mode::Fill {
                        ui.label("Angle change per pass"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.angle_step).suffix("°")).on_hover_text("Turn the fill lines by this much on each pass (with more than one pass), for a more even result"); ui.end_row();
                    }
                    if l.mode == Mode::Image {
                        ui.label("Scanning offset"); crate::ui::feel::num_on(ui, l.bidirectional, egui::DragValue::new(&mut l.scan_offset).range(-2.0..=2.0).speed(0.005).fixed_decimals(3).len_unit()).on_hover_text("Burned both ways, the right-to-left lines often land a little off from the left-to-right ones (edges look doubled or fuzzy). Shift them by this much to line them up. Measure it on a test burn: start with 0, and change it in small steps.").on_disabled_hover_text("Only used when burning both directions"); ui.end_row();
                        ui.label("Dot width correction"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.dot_width).range(0.0..=0.5).speed(0.005).fixed_decimals(3).len_unit()).on_hover_text("The width of the burned dot. Each burned stretch is made half a dot shorter at each end, so dark areas do not spread and fine detail stays sharp. 0 is off."); ui.end_row();
                        ui.label("Scan angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.scan_angle).range(-90.0..=90.0).speed(0.5).suffix("°")).on_hover_text("Burn the picture's rows at this angle (0: left to right; 90: up and down). The same picture is burned; an angle can hide banding on woodgrain or suit a machine that is smoother in one direction. Takes longer at angles other than 0 or 90."); ui.end_row();
                    }
                });
                return;
            }
            egui::Grid::new("lg").num_columns(2).show(ui, |ui| {
                if l.mode == Mode::Image {
                    ui.label("Picture mode");
                    egui::ComboBox::from_id_salt("dither").selected_text(l.pic.dither.name()).show_ui(ui, |ui| for d in Dither::ALL { ui.selectable_value(&mut l.pic.dither, d, d.name()).on_hover_text(d.about()); });
                    ui.end_row();
                    ui.label(""); ui.add(egui::Label::new(RichText::new(l.pic.dither.about()).small()).wrap()); ui.end_row();
                    match l.pic.dither {
                        Dither::Threshold => { let mut t = l.pic.threshold as f64; ui.label("Cut-off (darker burns)"); if crate::ui::feel::slide(ui, egui::Slider::new(&mut t, 1.0..=255.0)).changed() { l.pic.threshold = t as u8; } ui.end_row(); }
                        Dither::Halftone => {
                            ui.label("Dots per inch"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.pic.cells_per_inch).range(5.0..=300.0).speed(0.5)); ui.end_row();
                            ui.label("Dot grid angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.pic.halftone_angle).range(-90.0..=90.0).suffix("°")); ui.end_row();
                        }
                        Dither::Sliced => {
                            ui.label(""); ui.add(egui::Label::new(RichText::new("Each pass is one slice, so set Passes to how many depth steps you want (for example 10; up to 255 different depths). On a Z laser, 'Z change each pass' can follow the depth. A depth map (white high, black deep) carves a relief.").small()).wrap()); ui.end_row();
                            ui.label("Cleaning passes"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.pic.clean_passes).range(0..=50)).on_hover_text("After the slices: passes over everything the slices burned, to clear soot and char from the bottom of the carving. 0 for none."); ui.end_row();
                            if l.pic.clean_passes > 0 { ui.label("Cleaning power"); crate::ui::feel::slide(ui, egui::Slider::new(&mut l.pic.clean_power, 0.0..=100.0).suffix("%")).on_hover_text("Of the layer's power: low, so it cleans without carving deeper. 20 to 40% is a good start."); ui.end_row(); }
                        }
                        _ => {}
                    }
                    if l.pic.dither == Dither::Grayscale { let mut q = l.min_power.percent(); ui.label("Lowest power"); if crate::ui::feel::slide(ui, egui::Slider::new(&mut q, 0.0..=l.power.percent()).suffix("%")).changed() { l.min_power = Power::saturating(q.min(l.power.percent())); } ui.end_row(); }
                    ui.label("Negative"); ui.checkbox(&mut l.pic.negative, "swap light and dark").on_hover_text("For slate, dark tiles, anodised metal and mirrors"); ui.end_row();
                    ui.label("Pass-through"); ui.checkbox(&mut l.pic.pass_through, "one line per picture pixel").on_hover_text("Skips resampling. Only for pictures that are not turned; the line spacing comes from the picture size."); ui.end_row();
                    ui.label("Lines per inch"); ui.label(format!("{:.0} (from line spacing)", 25.4 / l.interval.max(0.01))); ui.end_row();
                }
                if l.mode != Mode::Line {
                    ui.label("Interval"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.interval).range(0.02..=10.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Distance between the burned lines"); ui.end_row();
                    let mut lpi = 25.4 / l.interval.max(0.0001);
                    ui.label("Lines per inch"); if crate::ui::feel::num(ui, egui::DragValue::new(&mut lpi).range(2.54..=1270.0).speed(1.0).max_decimals(1)).on_hover_text("The same as Interval, counted as lines per inch").changed() { l.interval = (25.4 / lpi).clamp(0.02, 10.0); } ui.end_row();
                }
                if l.mode == Mode::Fill {
                    ui.label("Scan Angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.angle).range(-360.0..=360.0).suffix("°")).on_hover_text("Direction of the fill lines (0 = across, 90 = up and down)"); ui.end_row();
                    ui.label("Cross-Hatch"); ui.checkbox(&mut l.cross_hatch, "").on_hover_text("Fill once across, then again at right angles. Works best with a larger Interval."); ui.end_row();
                        ui.label("Flood Fill"); ui.checkbox(&mut l.flood_fill, "").on_hover_text("Fill each separate area on its own, nearest next, instead of sweeping across the gaps between them. Faster for shapes spread far apart."); ui.end_row();
                        ui.label("Ramp Length"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.ramp).range(0.0..=20.0).speed(0.05).len_unit()).on_hover_text("Ramped edges, for rubber stamps: power rises from Ramp start power at the outline to full power this far inside, so the edges are sloped and strong. 0 is off."); ui.end_row();
                        ui.add_enabled(l.ramp > 0.0, egui::Label::new("Ramp start power")); crate::ui::feel::num_on(ui, l.ramp > 0.0, egui::DragValue::new(&mut l.ramp_min).range(0.0..=100.0).speed(0.5).suffix("% of layer power")).on_hover_text("Power at the very edge, as a share of this layer's power"); ui.end_row();
                    ui.label("Fill grouping");
                    ui.vertical(|ui| for (g, n, t) in [(Grouping::AllAtOnce, "Fill All Shapes at Once", "Best at higher speeds, unless the shapes are far apart"), (Grouping::Groups, "Fill Groups Together", "Each group is filled on its own, all its shapes at once"), (Grouping::Individually, "Fill Shapes Individually", "Each shape on its own: good for shapes spread far apart, or slow speeds")] { ui.radio_value(&mut l.grouping, g, n).on_hover_text(t); });
                    ui.end_row();
                }
                if matches!(l.mode, Mode::Fill | Mode::Image) {
                    ui.label("Bi-directional"); ui.checkbox(&mut l.bidirectional, "").on_hover_text("Burn in both directions (faster). Off: every line left to right."); ui.end_row();
                    let mut on = l.overscan > 0.0 || l.auto_overscan;
                    ui.label("Overscanning");
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut on, "").on_hover_text("Extra moves past the end of each line, laser off, so the head is at full speed when it burns. Stops dark edges.").changed() { l.overscan = if on { 2.5 } else { 0.0 }; l.auto_overscan = on; }
                        if on && ui.checkbox(&mut l.auto_overscan, "Auto").on_hover_text("Works out the distance from this layer's speed and how fast your laser speeds up (it reports that when connected). Untick to type your own.").changed() && l.overscan <= 0.0 { l.overscan = 2.5; }
                        if l.auto_overscan {
                            let ang = if l.mode == Mode::Image { l.scan_angle } else { l.angle }.to_radians();
                            let d = l.run_up(accel, (ang.cos(), ang.sin()));
                            let text = units::len_text(d);
                            match accel {
                                None => { ui.weak(format!("{text} until a laser is connected")).on_hover_text("BurnWorks does not know yet how fast your laser speeds up. Connect it and the distance is worked out."); }
                                Some(_) if d >= burnworks_job::model::MAX_AUTO_OVERSCAN => { ui.colored_label(Color32::from_rgb(255, 170, 60), format!("{text} (the most)")).on_hover_text("At this speed your laser needs more room than that to get up to speed, so the ends of the lines may burn darker. A lower speed helps."); }
                                _ => { ui.label(text).on_hover_text("How far past each end, less where the bed ends."); }
                            }
                        } else { crate::ui::feel::num_on(ui, on, egui::DragValue::new(&mut l.overscan).range(0.0..=30.0).speed(0.1).len_unit()).on_hover_text("How far past each end"); }
                    });
                    ui.end_row();
                }
                if l.mode == Mode::Line {
                    ui.label("Kerf Offset"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.kerf).range(-2.0..=2.0).speed(0.01).len_unit()).on_hover_text("Move closed cuts out (+) or in (-) by this much, to allow for the width of the beam, so parts come out the right size"); ui.end_row();
                    let mut perf = matches!(l.gaps, Gaps::Perforate { .. });
                    ui.label("Perforation Mode");
                    if ui.checkbox(&mut perf, "").on_hover_text("A dashed cut: burn, skip, burn, skip").changed() { l.gaps = if perf { Gaps::Perforate { cut: 3.0, skip: 1.0 } } else { Gaps::None }; }
                    ui.end_row();
                    if let Gaps::Perforate { cut, skip } = &mut l.gaps { ui.label("Cut / Skip"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(cut).range(0.1..=100.0).speed(0.1).len_unit()).on_hover_text("Length burned"); crate::ui::feel::num(ui, egui::DragValue::new(skip).range(0.1..=100.0).speed(0.1).len_unit()).on_hover_text("Length skipped"); }); ui.end_row(); }
                    let mut tabs = matches!(l.gaps, Gaps::Tabs { .. } | Gaps::TabsEvery { .. });
                    ui.label("Tabs / Bridges");
                    if ui.checkbox(&mut tabs, "").on_hover_text("Leave small uncut bridges so parts stay in the sheet until you snap them out").changed() { l.gaps = if tabs { Gaps::Tabs { count: 4, size: 0.5 } } else { Gaps::None }; }
                    ui.end_row();
                    if tabs {
                        let mut even = matches!(l.gaps, Gaps::TabsEvery { .. });
                        ui.label("Tab Generation");
                        ui.horizontal(|ui| {
                            if ui.radio_value(&mut even, false, "Tabs Per Shape").on_hover_text("The same number of tabs on every shape").changed() { l.gaps = Gaps::Tabs { count: 4, size: 0.5 }; }
                            if ui.radio_value(&mut even, true, "Even Spacing").on_hover_text("A tab about every so many mm round each shape: big shapes get more").changed() { l.gaps = Gaps::TabsEvery { spacing: 50.0, size: 0.5 }; }
                        });
                        ui.end_row();
                        ui.label(""); ui.checkbox(&mut l.tabs_skip_inner, "Skip Inner Shapes").on_hover_text("No tabs on shapes inside another shape (holes, letter centres): only the outside of each part is held"); ui.end_row();
                        ui.label("Tab Cut Power"); crate::ui::feel::num(ui, egui::DragValue::new(&mut l.tab_power).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Burn the tabs part-way, at this share of the layer's power, so parts hold but snap out easily. 0: tabs are left uncut."); ui.end_row();
                    }
                    if let Gaps::Tabs { count, size } = &mut l.gaps { ui.label("Tabs per shape / Tab size"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(count).range(1..=100)).on_hover_text("Tabs per shape, evenly spaced"); crate::ui::feel::num(ui, egui::DragValue::new(size).range(0.1..=20.0).speed(0.1).len_unit()).on_hover_text("Length of each tab"); }); ui.end_row(); }
                    if let Gaps::TabsEvery { spacing, size } = &mut l.gaps { ui.label("Spacing / Tab size"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(spacing).range(1.0..=10000.0).speed(0.5).len_unit()).on_hover_text("About this far between tabs (at least one per shape)"); crate::ui::feel::num(ui, egui::DragValue::new(size).range(0.1..=20.0).speed(0.1).len_unit()).on_hover_text("Length of each tab"); }); ui.end_row(); if *spacing < 2.0 * *size { *spacing = 2.0 * *size; } }
                }
                ui.add_enabled(use_z, egui::Label::new("Z Offset")); crate::ui::feel::num_on(ui, use_z, egui::DragValue::new(&mut l.z_offset).speed(0.1).len_unit()).on_hover_text("Raise (+) or lower (-) the focus for this layer").on_disabled_hover_text("Needs a laser with a motorised Z (Device Settings)"); ui.end_row();
                ui.add_enabled(use_z, egui::Label::new("Z step per pass")); crate::ui::feel::num_on(ui, use_z, egui::DragValue::new(&mut l.z_step).speed(0.1).len_unit()).on_hover_text("Move Z by this much after each pass, to follow a deepening cut").on_disabled_hover_text("Needs a laser with a motorised Z (Device Settings)"); ui.end_row();
            });
            // Sub-layers: more settings for this colour, burned after it on the same shapes (for example a fill,
            // then the outline cut).
            ui.separator();
            ui.strong("Sub-layers");
            let mut gone = None;
            let mine: Vec<usize> = subs.iter().enumerate().filter(|(_, x)| x.0 == i).map(|(k, _)| k).collect();
            if mine.is_empty() { ui.weak("None. Add one to burn these shapes again with other settings, after the settings above."); }
            for (n, &k) in mine.iter().enumerate() {
                let sl = &mut subs[k].1;
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{}.", n + 2));
                    ui.checkbox(&mut sl.output, "").on_hover_text("Burn this sub-layer");
                    egui::ComboBox::from_id_salt(("sub-mode", k)).width(80.0).selected_text(mode_name(sl.mode)).show_ui(ui, |ui| for m in [Mode::Line, Mode::Fill, Mode::OffsetFill, Mode::Image] { ui.selectable_value(&mut sl.mode, m, mode_name(m)); });
                    units::speed_edit(ui, &mut sl.speed, 1.0, 60000.0);
                    let mut p = sl.power.percent();
                    if crate::ui::feel::num(ui, egui::DragValue::new(&mut p).range(0.0..=100.0).speed(0.5).suffix("%")).on_hover_text("Max power (never above 100%)").changed() { sl.power = Power::saturating(p); if sl.min_power.percent() > p { sl.min_power = sl.power; } }
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut sl.passes).range(1..=100).prefix("x")).on_hover_text("Number of passes");
                    if sl.mode != Mode::Line { crate::ui::feel::num(ui, egui::DragValue::new(&mut sl.interval).range(0.02..=10.0).speed(0.005).max_decimals(3).len_unit()).on_hover_text("Interval (line spacing)"); }
                    ui.checkbox(&mut sl.air, "Air");
                    if ui.small_button("Remove").clicked() { gone = Some(k); }
                });
            }
            if let Some(k) = gone { subs.remove(k); }
            if mine.len() < 5 && ui.button("Add Sub-Layer").on_hover_text("Burn the same shapes again with other settings (a copy of the settings above to start with)").clicked() {
                let mut s2 = l.clone(); s2.name = format!("{} (sub-layer)", l.name); subs.push((i, s2));
            }
        });
        if def_act > 0 { self.layer_default_action(i, def_act); }
        if !open { self.edit_layer = None; }
    }

    /// The machine as the laser itself reports it. None until it has.
    pub fn machine(&self, s: &Snap) -> Option<Machine> {
        let g = |k: u32| s.settings.get(&k).copied().filter(|v| v.is_finite() && *v > 0.0);
        Some(Machine { max_s: MaxS::new(s.max_s?)?, width: if self.prefs.bed_w > 0.0 { self.prefs.bed_w } else { g(130)? }, height: if self.prefs.bed_h > 0.0 { self.prefs.bed_h } else { g(131)? }, max_speed: g(110)?.max(g(111).unwrap_or(0.0)), has_z: self.use_z, min_z: 0.0, max_z: if self.use_z { g(132).unwrap_or(0.0) } else { 0.0 }, air_code: self.air_code, ..Machine::phecda_10w() })
    }
    /// How fast this laser moves and speeds up, for the time estimate: its own settings, or usual values before it has
    /// told them. Galvo and K40 controllers do not report how they speed up, so they count as keeping one speed.
    pub(super) fn limits(&self, s: &Snap) -> burnworks_core::motion::Limits {
        let top = self.machine(s).unwrap_or_else(Machine::phecda_10w).max_speed;
        // Galvo repeat marking runs the whole job again, so the estimate counts every round.
        if s.firmware.starts_with("Galvo ") { return burnworks_core::motion::Limits { rounds: self.prefs.galvo.repeat.max(1) as f64, ..burnworks_core::motion::Limits::steady(top) }; }
        if burnworks_core::k40::is_k40(&s.firmware) { return burnworks_core::motion::Limits::steady(top); }
        burnworks_core::motion::Limits::from_settings(|k| s.settings.get(&k).copied(), top)
    }
    /// How fast X and Y speed up, when the laser has said so (GRBL). Other controllers: not known.
    pub(super) fn accel(&self, s: &Snap) -> Option<[f64; 2]> {
        if !s.connected || s.firmware.starts_with("Galvo ") || burnworks_core::k40::is_k40(&s.firmware) { return None; }
        let g = |k: u32| s.settings.get(&k).copied().filter(|v| v.is_finite() && *v > 0.0);
        Some([g(120)?, g(121)?])
    }
    fn options(&self, s: &Snap) -> Options {
        Options {
            start: match self.start { 0 => StartFrom::Absolute, 1 => StartFrom::CurrentPosition((s.work[0], s.work[1])), _ => StartFrom::UserOrigin(self.origin) },
            anchor: self.anchor, material: self.material, inner_first: self.inner_first, reduce_travel: self.reduce_travel, origin_box: if self.sel_origin && !self.ed.sel.is_empty() { self.ed.bounds() } else { None },
            rotary: match self.rotary { 0 => Rotary::Off, 1 => Rotary::Chuck { axis: self.rot_axis, mm_per_turn: self.rot_turn, diameter: self.rot_dia }, _ => Rotary::Roller { axis: self.rot_axis, mm_per_turn: self.rot_turn, diameter: self.rot_dia } },
            accel: self.accel(s),
        }
    }

    /// The Laser panel: state, Pause, Stop, Start, Frame, G-code, Home, Go to Origin, Start From, Job Origin, port and device.
    fn laser_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        use Act::*;
        let state = match &self.laser {
            None => "Disconnected".to_string(),
            Some(_) if s.stopped => "Stopped".into(),
            Some(_) if !s.connected => "Connection lost".into(),
            Some(_) => state_word(&s),
        };
        ui.label(RichText::new(state).strong().size(16.0));
        // Power and speed live in Cuts / Layers: when that panel is closed, say so here with a way back.
        if !self.panels[P_CUTS] {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("The layers list (each colour's speed and power) is closed.").color(Color32::from_rgb(230, 170, 60)));
                if ui.button("Show Layers (speed and power)").on_hover_text("Open the Cuts / Layers panel again, top right (also in Window > Side Panels > Cuts / Layers)").clicked() { self.show_panel(P_CUTS); }
            });
        }
        if self.laser.is_none() {
            ui.label("Connect your laser (or the practice laser) to start:");
            self.connection_block(ui, s);
            ui.separator();
        }
        // A connected laser answers several times a second; silence means it froze or the cable came out.
        if self.laser.is_some() && s.connected && s.quiet > 3.0 {
            ui.label(RichText::new(format!("The laser has not answered for {:.0} seconds.", s.quiet)).color(RED).strong());
            ui.label("While it is homing this is normal: wait for homing to finish. Otherwise, how to fix it: if it might be burning, use the laser's power switch; then check the USB cable and the laser's power, and Disconnect and Connect again.");
        }
        // Stopped, locked, homing, lost or still reporting in: a big coloured box with the fix button in it.
        self.ready_bar(ui, s);
        if s.resume.is_some() && !s.stopped && !self.al.open {
            if ui.button("Continue the stopped burn...").on_hover_text("Starts the burn STOP interrupted again, a little before where it stopped. Align first checks the material has not moved.").clicked() { self.al.open = true; }
        }
        if self.laser.is_some() {
            if let Some(m) = self.machine(s) { ui.weak(format!("Reports: bed {:.0} × {:.0} mm, top speed {:.0} mm/min, 100% = S{}{}", m.width, m.height, m.max_speed, m.max_s.get(), if s.firmware.is_empty() || s.firmware == "not known yet" { String::new() } else { format!(", {}", s.firmware) })); }
            if burnworks_core::k40::is_k40(&s.firmware) { self.k40_connected(ui); }
            if s.firmware.starts_with("Galvo ") { self.galvo_connected(ui); }
            if s.home_set { ui.horizontal_wrapped(|ui| { ui.label("Home was set by hand."); if ui.add_enabled(self.idle(s), egui::Button::new("Undo Set Home")).on_hover_text("Forgets the home set with Set Home Here, so the laser's own position shows again. Nothing moves.").clicked() { if let Some(l) = &self.laser { l.send("G92.1"); } } }); }
            else if s.wco.is_some_and(|w| w[0].abs() > 0.01 || w[1].abs() > 0.01) { ui.label("Zero point is shifted."); if ui.button("Clear the shift").on_hover_text("Removes a shifted zero point left by another program (G92 or G10), so positions match the bed again.").clicked() { for c in ["G92.1", "G10 L2 P1 X0 Y0"] { if let Some(l) = &self.laser { l.send(c); } } } }
        }
        egui::Grid::new("laser-buttons").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
            for pair in [[Pause, Stop], [Start, Frame], [FrameRubber, SaveGcode], [RunGcode, Home], [GoOrigin, ShowLastPos]] {
                for a in pair { self.pb(ui, a, s); }
                ui.end_row();
            }
            self.pb(ui, SetHomeHere, s);
            // Bed size, one click from Frame: the size in use, and a click opens Settings at Bed size.
            let (bw, bh) = self.bed(s);
            if ui.button(format!("Bed size {bw:.0} x {bh:.0} mm")).on_hover_text("The bed size BurnWorks uses for the bed on screen and for the job checks. Click to set your own (Edit > Settings > Bed size), for a laser that moves further than it reports.").clicked() { self.win_settings = true; self.settings_find = "Bed size".into(); }
            ui.end_row();
        });
        if matches!(s.state, Some(State::Hold)) { self.pb(ui, Resume, s); }
        // Speed and power, changed while the job runs.
        self.live_adjust(ui, s);
        self.pieces_panel(ui, s);
        if self.working.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label("Making and checking the job..."); }); }
        if self.frame_again.is_some() && ui.button("Stop framing").on_hover_text("Stop going round the frame (the current round finishes)").clicked() { self.frame_again = None; }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Start From:");
            egui::ComboBox::from_id_salt("start-from").selected_text(["Absolute Coords", "Current Position", "User Origin"][self.start.min(2)]).show_ui(ui, |ui| for (i, n) in ["Absolute Coords", "Current Position", "User Origin"].iter().enumerate() { ui.selectable_value(&mut self.start, i, *n); });
        });
        ui.horizontal(|ui| {
            ui.label("Job Origin");
            ui.add_enabled_ui(self.start > 0, |ui| { egui::Grid::new("job-origin").spacing([2.0, 0.0]).show(ui, |ui| for y in [1.0, 0.5, 0.0] { for x in [0.0, 0.5, 1.0] { if ui.radio(self.anchor == (x, y), "").clicked() { self.anchor = (x, y); } } ui.end_row(); }); })
                .response.on_disabled_hover_text("Used with Current Position or User Origin");
        });
        ui.checkbox(&mut self.only_sel, "Cut Selected Graphics");
        ui.add_enabled(self.start > 0, egui::Checkbox::new(&mut self.sel_origin, "Use Selection Origin")).on_hover_text("Place the job by the box round the selected shapes, even when burning everything").on_disabled_hover_text("Used with Current Position or User Origin");
        self.pb(ui, OptimizeSettings, s);
        ui.separator();
        if self.laser.is_some() { self.connection_block(ui, s); }
    }

    /// Choosing and connecting the laser: at the top of the Laser panel while nothing is connected (the first thing to
    /// do), at the bottom once connected (with Disconnect).
    fn connection_block(&mut self, ui: &mut egui::Ui, s: &Snap) {
        use Act::*;
        // Wraps onto two lines in a narrow panel, so the panel never grows wider than it is (text below wraps to it).
        ui.horizontal_wrapped(|ui| {
            self.pb(ui, Devices, s);
            let r = egui::ComboBox::from_id_salt("port").selected_text(if self.port.is_empty() { "Choose port" } else { &self.port }).show_ui(ui, |ui| for p in &self.port_list { ui.selectable_value(&mut self.port, p.clone(), p); }).response; self.spot(help::Spot::Port, r.rect.intersect(ui.clip_rect()));
            if ui.button("Refresh").on_hover_text("Look again for lasers plugged in by USB. Plug the laser in and switch it on first.").clicked() { self.port_list = ports(); }
            egui::ComboBox::from_id_salt("device").selected_text(if self.device_name.is_empty() { "GRBL".to_string() } else { self.device_name.clone() }).show_ui(ui, |ui| { for d in self.devices.clone() { if ui.selectable_label(self.device_name == d.name, &d.name).clicked() { self.use_device(&d); } } if self.devices.is_empty() { ui.weak("No saved devices. Use Devices to add one."); } });
        });
        if self.laser.is_none() {
            crate::ui::feel::num(ui, egui::DragValue::new(&mut self.baud).prefix("Speed ").range(9600..=2000000));
            if !REAL_LASER_UNLOCKED { ui.weak("Connecting to a real laser is locked until the real-laser safety checks are done."); }
            if REAL_LASER_UNLOCKED { let r = ui.add(egui::Button::new(RichText::new("Connect to real laser").strong()).min_size(Vec2::new(150.0, 26.0))).on_hover_text("Connect to the laser on the chosen port. With no port chosen, BurnWorks uses the only USB laser it finds."); self.spot(help::Spot::Connect, r.rect.intersect(ui.clip_rect())); if r.clicked() { self.connect_real(); } }
            let r = ui.button("Connect to PRACTICE laser").on_hover_text("A pretend laser inside BurnWorks, for trying everything safely. Nothing is sent to any hardware."); self.spot(help::Spot::Practice, r.rect.intersect(ui.clip_rect())); if r.clicked() { self.laser = Some(Laser::pretend()); }
            if REAL_LASER_UNLOCKED {
                egui::CollapsingHeader::new("CO2 laser on the network (Ruida, experimental)").id_salt("ruida").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("IP address");
                        ui.add(egui::TextEdit::singleline(&mut self.prefs.ruida_ip).desired_width(120.0).hint_text("192.168.1.100")).on_hover_text("The laser's IP address. Its control panel shows it (often under Network or IP settings).");
                    });
                    if ui.button("Connect over the network").on_hover_text("For CO2 lasers with a Ruida controller (RDC6442, RDC6445, RDC6332), connected by network cable. Experimental: not yet tested on a real laser.").clicked() { self.connect_ruida(); }
                    if self.ruida_test.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label("Testing the connection..."); }); }
                    else if ui.button("Test the connection (laser stays off)").on_hover_text("Asks the laser who it is, its status, where the head is and how big the bed is, then says what it found. It only reads: the beam stays off and nothing moves. Use it to check the cable and address, or to send a report to help test Ruida support.").clicked() { self.test_ruida(); }
                });
                self.pecker_section(ui);
            }
            egui::CollapsingHeader::new("More laser types (experimental): K40, galvo").id_salt("more-lasers").show(ui, |ui| { self.k40_section(ui); self.galvo_section(ui); });
        } else if ui.button("Disconnect").on_hover_text("Close the connection to the laser.").clicked() { self.laser = None; self.ready = None; }
    }

    /// The jog line for a Move panel arrow: (x, y, 0) moves X/Y by the jog distance, (0, 0, ±1) Z by the Z step,
    /// (0, 0, ±2) the rotary A axis. `k` is 0.1 (Ctrl), 1 or 10 (Shift). None (with a message) for Z when the
    /// laser has no Z axis turned on.
    pub(super) fn jog_line(&mut self, v: (f64, f64, f64), k: f64) -> Option<String> {
        if v.2.abs() == 2.0 { return Some(format!("$J=G91 G21 A{:.2} F{:.0}", v.2.signum() * self.jog * k, self.jog_speed)); }
        if v.2 != 0.0 {
            if !self.use_z { self.message = Some("Turn on the Z axis in Laser Tools > Device Settings first.".into()); return None; }
            return Some(format!("$J=G91 G21 Z{:.2} F{:.0}", v.2 * self.zjog.0 * k, self.zjog.1));
        }
        Some(format!("$J=G91 G21 X{:.2} Y{:.2} F{:.0}", v.0 * self.jog * k, v.1 * self.jog * k, self.jog_speed))
    }
    /// Rotary Setup's Test roll: one full turn of the object, laser off, on the rotary's axis.
    pub(super) fn test_roll_line(&self, s: &Snap) -> String {
        let amt = std::f64::consts::PI * self.rot_dia * self.options(s).rotary.scale();
        format!("$J=G91 G21 {}{amt:.3} F{:.0}", self.rot_axis, self.jog_speed)
    }
    fn prepare(&mut self, s: &Snap) {
        let Some(m) = self.machine(s) else { return };
        let Some(plan) = self.job_plan() else { return };
        let o = self.options(s);
        let (tx, rx) = channel();
        self.ready_info = None;
        self.pieces_ready = None;
        if self.prefs.pieces {
            // Skip & Rework pieces: the job made piece by piece, its piece map sent first.
            let (ptx, prx) = channel();
            self.pieces_rx = Some(prx);
            std::thread::spawn(move || { let (shapes, layers) = plan.make(); let _ = tx.send(match Self::make_piece_job(shapes, layers, m, o) { Ok((j, made)) => { let _ = ptx.send(made); Ok(j) } Err(e) => Err(e) }); });
        } else {
            self.pieces_rx = None;
            std::thread::spawn(move || { let (shapes, layers) = plan.make(); let _ = tx.send(make(&shapes, &layers, &m, &o)); });
        }
        self.working = Some(rx);
    }

    /// Traces the outside box with jog moves, which cannot carry power.
    fn frame(&mut self, s: &Snap) {
        if self.laser.is_some() { self.coach_done(coach::SEEN_FRAME); }
        let Some(shapes) = self.job_boxes() else { return };
        // Only what burns: shapes on layers with Output off are not part of the job.
        let shapes: Vec<Shape> = shapes.into_iter().filter(|q| self.burns_layer(q.layer)).collect();
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for q in &shapes { if let Body::Paths(v) = &q.body { for p in v.iter().flat_map(|p| &p.pts) { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; } } else if let Body::Image(r) = &q.body { b = [b[0].min(r.x), b[1].min(r.y), b[2].max(r.x + r.w_mm), b[3].max(r.y + r.h_mm)]; } }
        if b[0] > b[2] { self.message = Some("There is nothing to frame.\n\nHow to fix it: put shapes on a layer with Output on (or select some, with Cut Selected Graphics).".into()); return; }
        if self.machine(s).is_some() { self.framed = Some(b); }
        self.frame_box(b, s, false);
    }

    /// Traces the box  (design coordinates) where the job will really burn, with the laser off.
    /// own: the box is the whole job (a material test), so it also sets where the job is placed.
    pub(super) fn frame_box(&mut self, b: [f64; 4], s: &Snap, own: bool) {
        let Some(m) = self.machine(s) else { return };
        let mut o = self.options(s);
        if own { o.origin_box = Some(b); }
        let ob = o.origin_box.unwrap_or(b);
        let (dx, dy) = match o.start { StartFrom::Absolute => (0.0, 0.0), StartFrom::CurrentPosition(p) | StartFrom::UserOrigin(p) => (p.0 - (ob[0] + (ob[2] - ob[0]) * o.anchor.0), p.1 - (ob[1] + (ob[3] - ob[1]) * o.anchor.1)) };
        let (l, bo, r, t) = (b[0] + dx, b[1] + dy, b[2] + dx, b[3] + dy);
        if l < 0.0 || bo < 0.0 || r > m.width || t > m.height { self.message = Some(format!("The frame would leave the bed (it would run from X {l:.1} to {r:.1} and Y {bo:.1} to {t:.1} mm; the bed is {:.1} x {:.1} mm).\n\nHow to fix it: move or shrink the design (type its Width or Height in the Numbers bar above the design), or change Start From / Job Origin in the Laser panel. If your laser really moves further than that, set the real size with Bed size in the Laser panel (or Edit > Settings > Bed size).", m.width, m.height)); return; }
        self.trace_frame(vec![(l, bo), (r, bo), (r, t), (l, t)], s);
    }

    fn start_window(&mut self, ctx: &egui::Context, s: &Snap) {
        let Some(j) = self.ready.clone() else { self.start_clock = None; return };
        let mut go = false;
        let mut cancel = false;
        if self.start_clock.is_none() {
            self.start_clock = Some(crate::jobtime::JobClock::new(&j.gcode(), &self.limits(s), &self.job_learned));
        }
        let est = self.start_clock.as_ref().map_or(0.0, |c| c.estimate());
        let learned = self.job_learned;
        let pump = self.air_code == 0 && if self.ready_info.is_some() { self.ready_air } else { self.ed.doc.layers.iter().enumerate().any(|(i, l)| l.output && (l.air || self.ed.doc.subs.iter().any(|(p, sl)| *p == i && sl.output && sl.air)) && self.ed.doc.objs.iter().any(|o| o.layer == i)) };
        egui::Modal::new(egui::Id::unique("start")).show(ctx, |ui| {
            ui.set_max_width(480.0);
            ui.heading("Ready to burn");
            if self.plate_count() > 1 && self.ready_info.is_none() { ui.label(RichText::new(format!("Build plate: {}", self.here_name())).strong()); }
            ui.label(format!("{} commands. Every one was checked against your design.", j.gcode().lines().count()));
            ui.label(RichText::new(format!("Estimated time: {}   (done about {})", crate::jobsim::clock(est), crate::jobtime::finish_at(est))).strong())
                .on_hover_text(if learned.jobs == 0 { "From the moves and speeds, and how fast your laser speeds up and slows down. After each finished job BurnWorks learns how long jobs really take on your laser.".to_string() } else { format!("From the moves and speeds, and how fast your laser speeds up and slows down, corrected by your last {} finished job(s): they took {:.0}% of the plain estimate.", learned.jobs, learned.factor * 100.0) });
            let names = self.ed.page_names();
            if names.len() > 1 {
                let left: Vec<&String> = names.iter().filter(|n| n.starts_with("Plate ") && !n.ends_with(" ✓ cut")).collect();
                ui.label(RichText::new(format!("Cutting: {}", names[self.ed.doc.page.min(names.len() - 1)])).strong());
                if names.iter().any(|n| n.starts_with("Plate ")) { ui.label(format!("Plates not cut yet: {}", if left.is_empty() { "none".to_string() } else { left.iter().map(|n| n.split(" (").next().unwrap_or(n).to_string()).collect::<Vec<_>>().join(", ") })); }
            }
            self.pieces_start_info(ui, &j);
            if let Some(info) = &self.ready_info { ui.label(RichText::new(self.queue.heading().unwrap_or_else(|| "Test job (your design is not burned)".into())).strong()); for x in info { ui.label(x); } }
            else { for (i, l) in self.ed.doc.layers.iter().enumerate() { if l.output && self.ed.doc.objs.iter().any(|o| o.layer == i) {
                ui.label(format!("Layer {:02}: {}, {:.1}% power, {}, {} pass(es){}", i, mode_name(l.mode), l.power.percent(), units::speed_text(l.speed), l.passes, if l.air { ", air" } else { "" }));
                for (_, sl) in self.ed.doc.subs.iter().filter(|(p, sl)| *p == i && sl.output) { ui.label(format!("   then sub-layer: {}, {:.1}% power, {}, {} pass(es){}", mode_name(sl.mode), sl.power.percent(), units::speed_text(sl.speed), sl.passes, if sl.air { ", air" } else { "" })); }
            } } }
            let script_n = |t: &str| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).count();
            let script_bad = self.gc_start.lines().chain(self.gc_end.lines()).find_map(|l| burnworks_core::gate::script_line(l).err());
            if script_n(&self.gc_start) + script_n(&self.gc_end) > 0 { ui.label(format!("Device scripts: {} line(s) before the job, {} after (laser off only).", script_n(&self.gc_start), script_n(&self.gc_end))); }
            if let Some(e) = &script_bad { ui.colored_label(Color32::from_rgb(200, 60, 40), format!("A device script cannot be used: {e}\nHow to fix it: Device Settings > Start and end G-code, remove that command.")); }
            // Windows sleep would stop the USB link mid-job. BurnWorks keeps Windows awake while the job runs; this
            // note covers what it cannot stop (closing a laptop lid, pressing Sleep).
            let sleep_warn = if self.laser.as_ref().is_some_and(|l| !l.pretend) { power::warning(power::sleep_minutes()) } else { None };
            if let Some(w) = &sleep_warn { ui.colored_label(Color32::from_rgb(200, 120, 20), w); }
            // Project notes set to show before Start: a reminder that must be ticked as read.
            let notes_due = self.ready_info.is_none() && self.ed.doc.notes_before_start && !self.ed.doc.notes.trim().is_empty();
            if notes_due {
                ui.separator();
                ui.label(RichText::new("Project notes").strong());
                egui::Frame::new().fill(Color32::from_rgb(255, 244, 200)).inner_margin(6.0).corner_radius(4.0).show(ui, |ui| {
                    egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| ui.label(RichText::new(self.ed.doc.notes.trim()).color(Color32::from_gray(30))));
                });
            }
            ui.separator();
            if notes_due { ui.checkbox(&mut self.notes_read, "I have read the project notes"); }
            ui.checkbox(&mut self.checked[0], "Everyone here is wearing the right laser glasses");
            ui.checkbox(&mut self.checked[1], "The bed is clear and the material is safe to burn");
            ui.checkbox(&mut self.checked[2], "I will stay here, with the power switch in reach");

            if pump { ui.checkbox(&mut self.pump_on, "The air assist pump is switched on").on_hover_text("A layer in this job has Air on. Your air pump is switched by hand (Device Settings), so BurnWorks cannot switch it on for you. Air keeps flames down and the lens clean."); }
            if self.extra_checked.len() != self.prefs.checklist.len() { self.extra_checked = vec![false; self.prefs.checklist.len()]; }
            for (k, item) in self.prefs.checklist.iter().enumerate() { ui.checkbox(&mut self.extra_checked[k], item).on_hover_text("Your own checklist item (Device Settings > Basic Settings)"); }
            let steps_ok = { let design = self.ready_info.is_none(); self.job_steps_ui(ui, design) };
            let tune_label = format!("Optional: play a tune when this job finishes ({})", self.tune_name()); ui.checkbox(&mut self.play_tune, tune_label).on_hover_text("Not needed to start. When the job finishes (not when stopped), the motors play a short tune of 15 seconds or less, laser off. Choose the tune in Device Settings. STOP ends it at once.");
            ui.horizontal(|ui| {
                if ui.add_enabled(self.checked.iter().all(|c| *c) && (self.notes_read || !notes_due) && self.extra_checked.iter().all(|c| *c) && steps_ok && (self.pump_on || !pump) && script_bad.is_none() && self.idle(s), egui::Button::new(RichText::new("START BURNING").strong())).clicked() { go = true; }
                if ui.button("Cancel").clicked() { cancel = true; }
            });
            // A job sent while the head is still moving (for example back to the finish position after the last job)
            // would be refused by the laser, so START BURNING waits for it to stand still.
            if s.connected && !s.busy && !s.stopped && !matches!(s.state, Some(State::Idle)) { ui.weak("Waiting for the laser to stand still..."); }
        });
        if go {
            let burn: Vec<Pt> = crate::jobsim::moves(&j.gcode(), 1000.0).into_iter().filter(|m| m.burn).flat_map(|m| [m.a, m.b]).collect();
            if !burn.is_empty() { self.last_frame = Some(burn.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)])); }
            self.note_job();
            self.analyzer_started();
            self.queue_went(s);
            self.web_job_starting(&j, s);
            self.pieces_begin(&j, s);
            if let Some(l) = &self.laser { l.cmd(Cmd::StartWith(j, self.gc_start.clone(), self.gc_end.clone())); }
            self.tune_armed = self.play_tune;            self.coach_done(coach::SEEN_START);
            self.job_clock = self.start_clock.take().map(|mut c| { c.start(std::time::Instant::now()); c });
            self.ready = None; self.ready_info = None;
            if self.vt.auto { self.vt.advance(1); crate::text::set_vars(self.vt.vars()); }
        }
        if cancel { self.ready = None; self.ready_info = None; self.pieces_ready = None; }
    }

    /// The Move panel: position, saved positions, move to a position, the jog pad, distances and speeds, origins.
    fn move_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.label(RichText::new(format!("X: {:.2}   Y: {:.2}   Z: {:.2}   U: 0.00", s.work[0], s.work[1], s.work[2])).size(16.0));
        let ok = self.laser.is_some() && s.connected && !s.stopped && matches!(s.state, Some(State::Idle | State::Jog));
        self.saved_positions(ui, s, ok);
        ui.horizontal(|ui| {
            ui.label("Move to Position  X");
            crate::ui::feel::num(ui, egui::DragValue::new(&mut self.goto.0).speed(0.5).max_decimals(2));
            ui.label("Y");
            crate::ui::feel::num(ui, egui::DragValue::new(&mut self.goto.1).speed(0.5).max_decimals(2));
            if ui.add_enabled(ok, egui::Button::new("Go")).clicked() { let p = self.goto; self.head_to(p, s); }
            if ui.add_enabled(self.laser.is_some(), egui::Button::new("Get Position")).clicked() { self.goto = (s.work[0], s.work[1]); }
        });
        ui.add_space(4.0);
        let mut j: Option<(f64, f64, f64)> = None;
        let mut home = false;
        ui.horizontal(|ui| {
            egui::Grid::new("jog").spacing([4.0, 4.0]).show(ui, |ui| {
                for dy in [1.0, 0.0, -1.0] {
                    for dx in [-1.0, 0.0, 1.0] {
                        if dx == 0.0 && dy == 0.0 { if ui.add_enabled(ok && Self::homing_on(s), egui::Button::new("Home").min_size(Vec2::new(44.0, 36.0))).on_hover_text("Home the laser").on_disabled_hover_text(if Self::homing_on(s) { "Home works when the laser is connected and standing still." } else { "Homing is turned off on this laser ($22=0). Push the head into the home corner by hand, then press Set Home Here." }).clicked() { home = true; } }
                        else if arrow_button(ui, dx as f32, dy as f32, ok) { j = Some((dx, dy, 0.0)); }
                    }
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                if arrow_button(ui, 0.0, 1.0, ok) { j = Some((0.0, 0.0, 1.0)); }
                ui.label("  Z");
                if arrow_button(ui, 0.0, -1.0, ok) { j = Some((0.0, 0.0, -1.0)); }
            });
            if self.rotary > 0 && self.rot_axis == 'A' {
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    if arrow_button(ui, 0.0, 1.0, ok) { j = Some((0.0, 0.0, 2.0)); }
                    ui.label("  A");
                    if arrow_button(ui, 0.0, -1.0, ok) { j = Some((0.0, 0.0, -2.0)); }
                });
            }
        });
        ui.weak("Hold Ctrl for small steps (a tenth), Shift for big steps (ten times).");
        if home { if let Some(l) = &self.laser { l.send("$H"); } }
        let k = ui.input(|i| if i.modifiers.command { 0.1 } else if i.modifiers.shift { 10.0 } else { 1.0 });
        if let Some(v) = j { if let Some(line) = self.jog_line(v, k) { if let Some(l) = &self.laser { l.send(line); } } }
        egui::Grid::new("jog-set").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Distance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.jog).range(0.05..=200.0).len_unit());
            ui.label("Speed"); units::speed_edit(ui, &mut self.jog_speed, 10.0, 20000.0); ui.end_row();
            ui.label("Z-Distance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.zjog.0).range(0.01..=50.0).len_unit());
            ui.label("Z-Speed"); units::speed_edit(ui, &mut self.zjog.1, 10.0, 5000.0); ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(self.laser.is_some(), egui::Button::new("Set Origin")).on_hover_text("Save the laser's current spot as the User Origin").clicked() { self.origin = (s.work[0], s.work[1]); }
            if ui.button("Clear Origin").clicked() { self.origin = (0.0, 0.0); }
            ui.menu_button("Set Finish Position", |ui| {
                ui.label("After each job finishes (not when stopped), the laser goes, laser off, to:");
                for (i, n) in ["Stay where it ends", "Bed zero (0, 0)", "User Origin", "The position saved here"].iter().enumerate() { ui.radio_value(&mut self.finish, i, *n); }
                if ui.add_enabled(self.laser.is_some(), egui::Button::new("Save the laser's current position as the finish position")).clicked() { self.finish_at = (s.work[0], s.work[1]); self.finish = 3; }
                ui.weak(format!("Saved finish position: X {:.2}  Y {:.2}", self.finish_at.0, self.finish_at.1));
            });
        });
        ui.weak(format!("User Origin: X {:.2}  Y {:.2}", self.origin.0, self.origin.1));
        if ui.add_enabled(matches!(s.state, Some(State::Jog)), egui::Button::new("Cancel move")).clicked() { if let Some(l) = &self.laser { l.cmd(Cmd::CancelJog); } }
    }

    /// The Console: what the laser said, and a line to type commands (they pass the same safety gate as jobs).
    fn console_panel(&mut self, ui: &mut egui::Ui, s: &Snap) {
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.console).hint_text("Type a command and press Enter").desired_width(220.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !self.console.trim().is_empty() {
                if let Some(l) = &self.laser { l.send(self.console.trim().to_string()); }
                self.console.clear();
                r.request_focus();
            }
            ui.checkbox(&mut self.show_all, "Show all").on_hover_text("Also show the routine 'ok' and status replies");
        });
        ui.weak("Everything typed here passes the same safety gate as jobs.");
        if self.show_all {
            // Kept in a list of their own (they arrive several times a second), newest first.
            ui.label(RichText::new("Routine replies from the laser (ok and status), newest first:").small());
            for l in s.chatter.iter().rev().take(20) { ui.label(RichText::new(l).monospace().size(11.0).weak()); }
            ui.separator();
        }
        for l in s.log.iter().rev().filter(|l| self.show_all || !(l.trim() == "ok" || l.starts_with('<'))).take(300) {
            let t = RichText::new(l).monospace().size(12.0);
            ui.label(if l.starts_with("BLOCKED") || l.starts_with("NOT SUPPORTED") || l.starts_with("ALARM") || l.starts_with("STOPPED") || l.starts_with("CONNECTION") { t.color(RED) } else { t });
        }
    }

    /// Move Selection, Rotary Setup, Device Settings and Machine Settings windows.
    fn open_web(&mut self, url: &str) {
        let ok = web_ok(url);
        if !ok { self.message = Some("That web address does not look right.\nHow to fix it: it must start with https:// and have no spaces or quotes (Web Tools > Manage User Tools to correct it).".into()); return; }
        // Opens the page in your own web browser.
        #[cfg(not(test))]
        // (rundll32 url.dll is how Windows opens a link in the default browser; explorer.exe with a web address
        // opens a folder window instead on some PCs.)
        if let Err(e) = std::process::Command::new("rundll32.exe").arg("url.dll,FileProtocolHandler").arg(url).spawn() { self.message = Some(format!("Could not open your web browser: {e}\n\nThe page is: {url}")); }
    }

    /// The windows for Offset, Boolean Assistant, the arrays, joining and tidying lines, mirroring, and web tools.
    fn tool_window(&mut self, ctx: &egui::Context) {
        use Act::*;
        let Some(a) = self.tool_win else { return };
        let bool_view = if a == BoolAssistant && self.ed.sel.len() == 2 { self.bool_preview() } else { None };
        let (mut open, mut go) = (true, false);
        let mut p = self.tp.clone();
        let mut bool_op: Option<Bool> = None;
        let mut web: Option<String> = None;
        let mut save_tools = false;
        let (self_undo, self_redo) = (self.ed.undo_steps(), self.ed.redo_steps());
        let (use_z, rot_dia) = (self.use_z, self.rot_dia);
        let n = self.ed.sel.len();
        // For Grid / Array's Fill the bed: the selection's box and the bed.
        let (fill_box, bed) = (self.ed.bounds(), self.bed_size());
        let (inner_first, reduce_travel, notes, notes_open, tpl_name) = (&mut self.inner_first, &mut self.reduce_travel, &mut self.ed.doc.notes, &mut self.ed.doc.notes_on_open, &mut self.tpl_name);
        let notes_start = &mut self.ed.doc.notes_before_start;
        let mut notes_changed = false;
        let tools = &mut self.web_tools;
        let new_tool = &mut self.new_tool;
        let title = actions::info(a).0.trim_end_matches("...").to_string();
        let mut history: Option<i64> = None;
        egui::Window::new(title).fits(ctx, egui::Id::unique("tool-window")).id(egui::Id::unique("tool-window")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            match a {
                Offset => {
                    egui::Grid::new("off").num_columns(2).show(ui, |ui| {
                        ui.label("Distance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.off).range(0.01..=200.0).speed(0.05).len_unit()); ui.end_row();
                        ui.label("Direction"); ui.horizontal(|ui| for (i, t) in ["Outward", "Inward", "Both"].iter().enumerate() { ui.radio_value(&mut p.off_way, i, *t); }); ui.end_row();
                        ui.label("Corners"); ui.horizontal(|ui| for (c, t) in [(Corner::Round, "Round"), (Corner::Sharp, "Sharp"), (Corner::Cut, "Cut off")] { ui.radio_value(&mut p.corner, c, t); }); ui.end_row();
                        ui.label(""); ui.checkbox(&mut p.off_delete, "Delete the original shapes"); ui.end_row();
                        ui.label(""); ui.checkbox(&mut p.off_outer, "Outer shapes only").on_hover_text("Offset only shapes that are not inside another selected shape: useful for an outline round a design"); ui.end_row();
                        ui.label(""); ui.checkbox(&mut p.off_simplify, "Optimize / simplify results").on_hover_text("Remove points that add nothing from the new shapes, so they are lighter to work with"); ui.end_row();
                    });
                    ui.weak("Open lines get an outline all the way round them.");
                    go = ui.button("OK").clicked();
                }
                SharedEdges => {
                    ui.label("Where the selected shapes' outlines lie on top of each other (parts nested with no gap, a grid of squares), the line is kept once, so the laser cuts it once.");
                    egui::Grid::new("shared edges").num_columns(2).show(ui, |ui| {
                        ui.label("Tolerance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.shared_tol).range(0.001..=1.0).speed(0.005).len_unit()).on_hover_text("Edges this close count as the same line. Keep it small: edges further apart are two cuts, and cutting only one would leave a sliver."); ui.end_row();
                    });
                    ui.weak("Only shapes on Line (cut) layers change; they become open lines. Fill and Picture layers are left alone.");
                    go = ui.button("OK").clicked();
                }
                BlendCurves => {
                    egui::Grid::new("blend curves").num_columns(2).show(ui, |ui| {
                        ui.label("Bulge"); crate::ui::feel::slide(ui, egui::Slider::new(&mut p.blend_bulge, 0.2..=3.0)).on_hover_text("How far the curve swings out: 1 is a natural curve, more swings wider, less makes it tighter."); ui.end_row();
                        ui.label(""); ui.checkbox(&mut p.blend_join, "Join into one line").on_hover_text("The two lines and the curve become one line. Off: the curve is added as its own line."); ui.end_row();
                    });
                    ui.weak("Select two open lines. The curve joins their nearest ends and carries on in each line's direction.");
                    go = ui.button("Blend").clicked();
                }
                SmoothCurve => {
                    egui::Grid::new("smooth curve").num_columns(2).show(ui, |ui| {
                        ui.label("Strength"); crate::ui::feel::slide(ui, egui::Slider::new(&mut p.sm_strength, 1..=10)).on_hover_text("How much wobble is taken out. 10 makes long, calm curves."); ui.end_row();
                        ui.label("Keep corners sharper than"); crate::ui::feel::slide(ui, egui::Slider::new(&mut p.sm_corner, 20.0..=150.0).suffix("°")).on_hover_text("A turn of more than this stays a sharp corner. Lower keeps more corners."); ui.end_row();
                    });
                    ui.weak("Works on lines and curves (freehand, traced pictures). The ends of open lines stay where they are.");
                    go = ui.button("Smooth").clicked();
                }
                RoundCorners => {
                    use crate::corners::Style;
                    egui::Grid::new("corner radius").num_columns(2).show(ui, |ui| {
                        ui.label("Radius"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.corner_r).range(0.01..=500.0).speed(0.05).len_unit()).on_hover_text("How big each corner is. A corner with short sides gets a smaller one, so corners never overlap."); ui.end_row();
                        ui.label("Style"); ui.horizontal(|ui| for (c, t, tip) in [(Style::Round, "Round", "A smooth arc"), (Style::Inverted, "Inverted round", "A hollow arc round the corner point, like a notch"), (Style::Chamfer, "Chamfer", "A straight cut across the corner")] { ui.radio_value(&mut p.corner_style, c, t).on_hover_text(tip); }); ui.end_row();
                    });
                    ui.weak("Works on lines, rectangles, polygons and stars. Curves are left smooth; ellipses, pictures, text and sketches are not changed.");
                    go = ui.button("OK").clicked();
                }
                BoolAssistant => {
                    ui.label("A is the shape you selected first, B the one you selected second.");
                    ui.horizontal(|ui| {
                        for (k, (op, t)) in [(Bool::Union, "Union (A + B)"), (Bool::Subtract, "A minus B"), (Bool::SubtractOther, "B minus A"), (Bool::Intersect, "Intersection")].into_iter().enumerate() {
                            ui.vertical(|ui| {
                                // A small picture of the result, so you can see it before choosing.
                                let (r, _) = ui.allocate_exact_size(Vec2::new(110.0, 90.0), Sense::hover());
                                let pa = ui.painter_at(r);
                                pa.rect_filled(r, CornerRadius::same(3), Color32::from_gray(30));
                                if let Some((b, res)) = &bool_view {
                                    let s = ((r.width() - 12.0) / (b[2] - b[0]).max(1e-6) as f32).min((r.height() - 12.0) / (b[3] - b[1]).max(1e-6) as f32);
                                    let to = |q: Pt| Pos2::new(r.center().x + ((q.0 - (b[0] + b[2]) / 2.0) as f32) * s, r.center().y - ((q.1 - (b[1] + b[3]) / 2.0) as f32) * s);
                                    for ring in &res[k] { if ring.len() > 2 { pa.add(egui::Shape::closed_line(ring.iter().map(|q| to(*q)).collect(), Stroke::new(1.5, icons::ACCENT))); } }
                                    if res[k].is_empty() { pa.text(r.center(), egui::Align2::CENTER_CENTER, "nothing left", egui::FontId::proportional(12.0), Color32::GRAY); }
                                }
                                if ui.add_enabled(n == 2, egui::Button::new(t).min_size(Vec2::new(110.0, 0.0))).clicked() { bool_op = Some(op); }
                            });
                        }
                    });
                    if n != 2 { ui.colored_label(RED, "Select exactly two closed shapes."); }
                }
                CloseWithTolerance | AutoJoin | OptimizeShapes => {
                    ui.label(match a { CloseWithTolerance => "Closes selected lines whose two ends are this close.", AutoJoin => "Joins selected lines whose ends are this close into longer lines (and closes them where they meet).", _ => "Removes points that lie this close to a straight line." });
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.tol).range(0.001..=20.0).speed(0.01).prefix("Tolerance ").len_unit());
                    if a == OptimizeShapes { crate::ui::feel::slide(ui, egui::Slider::new(&mut p.smooth, 0..=5).text("Smooth source shapes")).on_hover_text("Round off corners and jagged edges first (0: off; each step smoother). Good for traced pictures."); }
                    go = ui.button("OK").clicked();
                }
                GridArray => {
                    egui::Grid::new("grid").num_columns(2).show(ui, |ui| {
                        ui.label("Columns"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.cols).range(1..=100)); ui.end_row();
                        ui.label("Rows"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.rows).range(1..=100)); ui.end_row();
                        ui.label("Gap across"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.gap.0).range(-1000.0..=1000.0).speed(0.1).len_unit()); ui.end_row();
                        ui.label("Gap down"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.gap.1).range(-1000.0..=1000.0).speed(0.1).len_unit()); ui.end_row();
                        ui.label("Spacing is"); ui.horizontal(|ui| { ui.radio_value(&mut p.grid_c2c, false, "Padding between edges"); ui.radio_value(&mut p.grid_c2c, true, "Distance from center to center"); }); ui.end_row();
                        ui.label("Columns"); ui.horizontal(|ui| { ui.checkbox(&mut p.grid_o.reverse_x, "Reverse direction").on_hover_text("Copies go to the left instead of the right"); ui.checkbox(&mut p.grid_o.shift_cols, "Shift by half").on_hover_text("Every other column moves down by half a step"); ui.checkbox(&mut p.grid_o.mirror_cols, "Mirror alternate columns").on_hover_text("Every other column is flipped left to right"); }); ui.end_row();
                        ui.label("Rows"); ui.horizontal(|ui| { ui.checkbox(&mut p.grid_o.reverse_y, "Reverse direction").on_hover_text("Copies go up instead of down"); ui.checkbox(&mut p.grid_o.shift_rows, "Shift by half").on_hover_text("Every other row moves right by half a step (like bricks)"); ui.checkbox(&mut p.grid_o.mirror_rows, "Mirror alternate rows").on_hover_text("Every other row is flipped top to bottom"); }); ui.end_row();
                    });
                    ui.horizontal(|ui| {
                        if ui.add_enabled(fill_box.is_some(), egui::Button::new("Fill the bed")).on_hover_text("Sets Columns and Rows to as many copies as fit between the selection and the bed's edges, with the spacing above.").clicked() {
                            if let Some(b) = fill_box { let (c, r) = cut_tools::fill_counts(b, bed, p.gap, p.grid_c2c, p.grid_o.reverse_x, p.grid_o.reverse_y); p.cols = c as u32; p.rows = r as u32; }
                        }
                        ui.weak(format!("Makes {} copies to the right and below.", (p.cols * p.rows).saturating_sub(1)));
                    });
                    go = ui.button("OK").clicked();
                }
                CircularArray => {
                    egui::Grid::new("circ").num_columns(2).show(ui, |ui| {
                        ui.label("Number of copies"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.count).range(2..=360)); ui.end_row();
                        ui.label("Centre"); ui.horizontal(|ui| { ui.radio_value(&mut p.circ_at, false, "A radius below the selection"); ui.radio_value(&mut p.circ_at, true, "This point"); }); ui.end_row();
                        if p.circ_at { ui.label("Centre X / Y"); ui.horizontal(|ui| { crate::ui::feel::num(ui, egui::DragValue::new(&mut p.circ_c.0).speed(0.5).len_unit()); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.circ_c.1).speed(0.5).len_unit()); }); ui.end_row(); }
                        else { ui.label("Radius"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.radius).range(0.0..=2000.0).speed(0.2).len_unit()); ui.end_row(); }
                        ui.label("Start angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.start).range(-360.0..=360.0).suffix("°")); ui.end_row();
                        ui.label("End angle"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.end).range(-360.0..=360.0).suffix("°")); ui.end_row();
                        ui.label(""); ui.checkbox(&mut p.turn, "Turn each copy to face the centre"); ui.end_row();
                    });
                    ui.weak(if p.circ_at { "The copies go round the point above." } else { "The centre is that far below the selection." });
                    go = ui.button("OK").clicked();
                }
                CopyAlongPath => {
                    ui.label("Select the shapes to copy, then (last) the line to copy them along.");
                    let mut by_space = p.along_space.is_some();
                    ui.horizontal(|ui| { if ui.radio_value(&mut by_space, false, "Number of copies").changed() { p.along_space = None; } if ui.radio_value(&mut by_space, true, "Space between copies").changed() { p.along_space = Some(10.0); } });
                    match &mut p.along_space { None => { crate::ui::feel::num(ui, egui::DragValue::new(&mut p.along).range(1..=1000).prefix("Copies ")); } Some(s) => { crate::ui::feel::num(ui, egui::DragValue::new(s).range(0.1..=10000.0).speed(0.2).prefix("Space ").len_unit()).on_hover_text("Distance along the line from one copy to the next"); } }
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.along_scale).range(1.0..=1000.0).speed(0.5).prefix("Scale copies ").suffix("%")).on_hover_text("Size of the copies compared with the original");
                    ui.checkbox(&mut p.along_turn, "Turn copies to follow the line");
                    go = ui.add_enabled(n >= 2, egui::Button::new("OK")).clicked();
                }
                FocusTest => {
                    if use_z {
                        ui.label("Makes a new design: short lines, each burned at a different Z height. The sharpest, thinnest line shows the best focus.");
                        crate::ui::feel::num(ui, egui::DragValue::new(&mut p.focus_n).range(2..=29).prefix("Lines "));
                        ui.horizontal(|ui| { ui.label("Z from"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.focus_z.0).range(-50.0..=50.0).speed(0.1).len_unit()); ui.label("to"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.focus_z.1).range(-50.0..=50.0).speed(0.1).len_unit()); });
                    } else {
                        ui.label("This laser has no motorised Z, so this makes a ramp test: one 100 mm line with marks every 10 mm.");
                        ui.label("Prop one end of a scrap strip up (for example 10 mm), focus at the middle, and burn the line along it. Where the line is thinnest and darkest is the best focus height; measure the strip's height there.");
                    }
                    ui.horizontal(|ui| { ui.label("Speed"); units::speed_edit(ui, &mut p.focus_speed, 1.0, 60000.0); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.focus_power).range(0.0..=100.0).prefix("Power ").suffix("%")); });
                    go = ui.button("Make the test").clicked();
                }
                TaperWarp => {
                    ui.label("For tapered objects on the rotary (cups, tumblers). Stretches the design round the object so it does not lean.");
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.taper.0).range(1.0..=1000.0).speed(0.1).prefix("Diameter at the left edge of the design ").len_unit());
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.taper.1).range(1.0..=1000.0).speed(0.1).prefix("Diameter at the right edge ").len_unit());
                    ui.weak(format!("The rotary is set for an object of {rot_dia:.1} mm (Rotary Setup); parts narrower than that are stretched, wider ones squeezed."));
                    go = ui.add_enabled(n > 0, egui::Button::new("Apply to the selection")).clicked();
                }
                Barcode => {
                    let b = &mut p.bc;
                    egui::Grid::new("bc").num_columns(2).show(ui, |ui| {
                        ui.label("Type"); egui::ComboBox::from_id_salt("bct").selected_text(crate::barcode::CODES.iter().find(|c| c.0 == b.code).unwrap().1).show_ui(ui, |ui| for (c, n) in crate::barcode::CODES { ui.selectable_value(&mut b.code, c, n); }); ui.end_row();
                        ui.label("Text"); ui.text_edit_singleline(&mut b.text); ui.end_row();
                        ui.label(if b.code.is_2d() { "Square size" } else { "Thinnest bar" }); crate::ui::feel::num(ui, egui::DragValue::new(&mut b.module).range(0.05..=50.0).speed(0.01).len_unit()); ui.end_row();
                        if b.code == crate::barcode::Code::Qr { ui.label("Error correction"); ui.horizontal(|ui| for (i, n) in ["Low", "Medium", "High-ish", "High"].iter().enumerate() { ui.radio_value(&mut b.ecc, i as u8, *n); }); }
                        else if b.code == crate::barcode::Code::DataMatrix { let names = crate::barcode::dm_size_names(); ui.label("Size"); egui::ComboBox::from_id_salt("bcdm").selected_text(names.get(b.dm_size).cloned().unwrap_or_default()).show_ui(ui, |ui| for (i, n) in names.iter().enumerate() { ui.selectable_value(&mut b.dm_size, i, n); }); }
                        else { ui.label("Bar height"); crate::ui::feel::num(ui, egui::DragValue::new(&mut b.height).range(0.5..=1000.0).speed(0.1).len_unit()); }
                        ui.end_row();
                        ui.label(""); ui.checkbox(&mut b.invert, "Invert (for dark materials: the code is left unburned)"); ui.end_row();
                    });
                    ui.weak(b.code.hint());
                    ui.weak("Put it on a Fill layer. Test-scan it before making many.");
                    go = ui.button("Create").clicked();
                }
                UndoHistory => {
                    ui.label("Click a step to go back to it (or forward again).");
                    let (u, r) = (self_undo, self_redo);
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for k in (1..=r).rev() { if ui.button(format!("{k} step(s) forward")).clicked() { history = Some(-(k as i64)); } }
                        let _ = ui.selectable_label(true, "Now");
                        for k in 1..=u { if ui.button(format!("{k} step(s) back")).clicked() { history = Some(k as i64); } }
                    });
                }
                ResizeSlots => {
                    ui.label("Resizes the slots and tabs of tab-and-slot joints to match the thickness of your material.");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut p.slot_mode, 0, "Slot Depth").on_hover_text("Square notches cut into the edges: how deep they go");
                        ui.radio_value(&mut p.slot_mode, 1, "Slot Width").on_hover_text("Square notches cut into the edges: how wide they are");
                        ui.radio_value(&mut p.slot_mode, 2, "Tab Height").on_hover_text("Square tabs sticking out of the edges: how far they stick out");
                        ui.radio_value(&mut p.slot_mode, 3, "Slot shapes").on_hover_text("Separate slot-shaped rectangles (holes for tabs): their width");
                    });
                    if p.slot_mode < 3 {
                        egui::Grid::new("slots").num_columns(2).show(ui, |ui| {
                            ui.label("Old size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.slot_old).range(0.05..=200.0).speed(0.01).len_unit()).on_hover_text("The size they are now (the thickness the design was made for)"); ui.end_row();
                            ui.label("New size"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.slot_w).range(0.05..=200.0).speed(0.01).len_unit()).on_hover_text("The size you want (measure your material)"); ui.end_row();
                            ui.label("Tolerance"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.slot_tol).range(0.0..=5.0).speed(0.01).len_unit()).on_hover_text("How far from the old size a slot or tab can be and still be found"); ui.end_row();
                        });
                    } else {
                        crate::ui::feel::num(ui, egui::DragValue::new(&mut p.slot_w).range(0.05..=100.0).speed(0.01).prefix("New slot width ").len_unit());
                        crate::ui::feel::num(ui, egui::DragValue::new(&mut p.slot_max).range(0.05..=200.0).speed(0.05).prefix("Only slots up to ").suffix(" mm wide"));
                    }
                    go = ui.button("OK").clicked();
                }
                ConvertToBitmap => {
                    ui.label("Turns the selected shapes into a picture (filled areas and lines in black).");
                    ui.horizontal(|ui| { ui.radio_value(&mut p.bmp_how, 0, "Outlines").on_hover_text("Only the outlines of the shapes"); ui.radio_value(&mut p.bmp_how, 1, "Fill All").on_hover_text("Every closed shape filled in"); ui.radio_value(&mut p.bmp_how, 2, "Use Cut Settings").on_hover_text("Filled where the layer is Fill or Offset Fill, outlined where it is Line"); });
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.bmp).range(0.02..=2.0).speed(0.005).prefix("Pixel size ").len_unit());
                    ui.weak(format!("{:.0} pixels per inch", 25.4 / p.bmp));
                    go = ui.button("OK").clicked();
                }
                PathToText => {
                    ui.label("Select one piece of text and one line or shape. The letters are placed along the line, or round the shape.");
                    ui.horizontal(|ui| { ui.label("Round a shape:"); ui.radio_value(&mut p.path_in, false, "Outside, over the top"); ui.radio_value(&mut p.path_in, true, "Inside, along the bottom"); });
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.path_off).range(-10000.0..=10000.0).speed(0.2).prefix("Move ").suffix(" mm along")).on_hover_text("On a line: where the text starts. Round a shape: how far it moves from the middle.");
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.path_gap).range(-1000.0..=1000.0).speed(0.1).prefix("Gap ").suffix(" mm above the line")).on_hover_text("0: the letters stand on the line. A small gap keeps them clear of a line that is cut.");
                    go = ui.button("OK").clicked();
                }
                Nesting => {
                    ui.label("Draw a rectangle to nest into, then select it together with the shapes to nest.");
                    ui.weak("Keep-out zones (True Nest): draw over a knot, clamp or used part of the sheet on tool layer T1 or T2 and select it too. It stays put, and nothing is placed on it.");
                    ui.horizontal(|ui| { ui.radio_value(&mut p.nest_true, true, "True Nest").on_hover_text("Fits shapes into each other's gaps"); ui.radio_value(&mut p.nest_true, false, "Quick Nest").on_hover_text("Packs shapes by their outside boxes (fast)"); });
                    egui::Grid::new("nestg").num_columns(2).show(ui, |ui| {
                        ui.label("Padding"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.nest_gap).range(0.0..=100.0).speed(0.1).len_unit()).on_hover_text("Smallest gap between shapes"); ui.end_row();
                        ui.label("Edge Buffer"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.nest_edge).range(0.0..=100.0).speed(0.1).len_unit()).on_hover_text("Smallest gap between shapes and the rectangle's edge"); ui.end_row();
                        ui.label(""); ui.add_enabled(p.nest_true, egui::Checkbox::new(&mut p.nest_inner, "Lock Inner Objects")).on_hover_text("Shapes inside another shape (like the holes of letters) move with it").on_disabled_hover_text("True Nest only: Quick Nest packs each shape's outside box on its own"); ui.end_row();
                        let mut lock_rot = !p.nest_turn;
                        ui.label(""); if ui.checkbox(&mut lock_rot, "Lock Objects for Rotation").on_hover_text("Keep every shape the way it is turned now (for wood grain)").changed() { p.nest_turn = !lock_rot; } ui.end_row();
                        ui.label(""); ui.add_enabled(!p.nest_true, egui::Checkbox::new(&mut p.nest_shared, "Cut shared edges once")).on_hover_text("After nesting, edges that lie on top of each other are cut once (Remove Shared Edges). Use Padding 0 so the parts' edges meet. Line (cut) layers only.").on_disabled_hover_text("Quick Nest only: True Nest leaves small gaps between parts, so their edges never lie exactly on top of each other"); ui.end_row();
                        ui.label(""); ui.add_enabled(p.nest_true, egui::Checkbox::new(&mut p.nest_pages, "Multipage")).on_hover_text("Make more pages (copies of the rectangle) for shapes that do not fit").on_disabled_hover_text("True Nest only: choose True Nest to fill more pages"); ui.end_row();
                        if p.nest_true {
                            ui.label("Allowed Orientations"); crate::ui::feel::num_on(ui, p.nest_turn, egui::DragValue::new(&mut p.nest_step).range(1.0..=90.0).speed(0.5).prefix("every ").suffix("°")).on_hover_text("1° tries every angle, 90° only quarter turns"); ui.end_row();
                            ui.label("Optimize"); crate::ui::feel::num(ui, egui::DragValue::new(&mut p.nest_time).range(0.5..=120.0).speed(0.1).suffix(" s")).on_hover_text("How long to look for a tighter packing"); ui.end_row();
                        }
                    });
                    go = ui.button("Start Nesting").clicked();
                }
                OptimizeSettings => {
                    ui.checkbox(inner_first, "Cut inner shapes first (holes before the outside, so parts do not move)");
                    ui.checkbox(reduce_travel, "Reduce travel (burn nearby shapes one after another)");
                    ui.weak("Layers always burn in the order shown in Cuts / Layers.");
                }
                ShowNotes => {
                    ui.label("Notes kept with this project (material, settings that worked, anything).");
                    if ui.add(egui::TextEdit::multiline(notes).desired_rows(8).desired_width(380.0)).changed() { notes_changed = true; }
                    if ui.checkbox(notes_open, "Show on File Open").on_hover_text("Open these notes by themselves whenever this project is opened").changed() { notes_changed = true; }
                    if ui.checkbox(notes_start, "Show before Start").on_hover_text("Show these notes in the Start window. They must be ticked as read before the job can start: handy for \"use the 2 mm honeycomb\" or \"focus on the jig\".").changed() { notes_changed = true; }
                }
                SaveTemplate => {
                    ui.label("Saves this design as a template, to start new designs from (File > Recent Templates).");
                    ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(tpl_name); });
                    go = ui.add_enabled(template_name_ok(tpl_name), egui::Button::new("Save")).on_disabled_hover_text("Give it a name without \\ / : * ? \" < > | (and not a name Windows keeps for itself, such as CON or NUL)").clicked();
                }
                MirrorLine => {
                    ui.label("Mirrors the selection across a line through its centre.");
                    crate::ui::feel::num(ui, egui::DragValue::new(&mut p.mirror).range(-180.0..=180.0).prefix("Line angle ").suffix("°"));
                    ui.weak("90° mirrors left-right, 0° mirrors up-down, 45° swaps along a diagonal.");
                    go = ui.button("OK").clicked();
                }
                _ => {
                    ui.label("Your own web pages for the My Laser Tools menu. They open in your web browser.");
                    let mut gone = None;
                    for (i, (nm, u)) in tools.iter().enumerate() { ui.horizontal(|ui| { if ui.button("Open").clicked() { web = Some(u.clone()); } if ui.button("Remove").clicked() { gone = Some(i); } ui.label(nm).on_hover_text(u); }); }
                    if let Some(i) = gone { tools.remove(i); save_tools = true; }
                    ui.separator();
                    ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(&mut new_tool.0); });
                    ui.horizontal(|ui| { ui.label("Address"); ui.text_edit_singleline(&mut new_tool.1); });
                    let ok = !new_tool.0.trim().is_empty() && new_tool.1.starts_with("https://") && new_tool.1.len() > 10 && !new_tool.1.contains(char::is_whitespace);
                    if ui.add_enabled(ok, egui::Button::new("Add")).on_disabled_hover_text("Give it a name and an address starting with https://").clicked() { tools.push((new_tool.0.trim().to_string(), new_tool.1.trim().to_string())); *new_tool = (String::new(), "https://".into()); save_tools = true; }
                }
            }
            if matches!(a, Offset | GridArray | CircularArray | CopyAlongPath) {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut p.res_select, "Select Results").on_hover_text("Select the new shapes when done");
                    ui.checkbox(&mut p.res_group, "Group Results").on_hover_text("Join the new shapes into one group");
                });
            }
        });
        self.tp = p.clone();
        if notes_changed { self.ed.changed = true; }
        if save_tools { save_web_tools(&self.web_tools); }
        if let Some(u) = web { self.open_web(&u); }
        if let Some(k) = history { if k > 0 { self.ed.undo_many(k as usize); } else { self.ed.redo_many((-k) as usize); } }
        if let Some(op) = bool_op { if let Err(e) = self.ed.boolean(op) { self.message = Some(e); } else { open = false; } }
        if go {
            let before_sel = self.ed.sel.clone();
            let mut made = 0usize;
            if a == Offset && p.off_outer {
                // Keep only selected shapes whose box is not inside another selected shape's box.
                let bs: Vec<(usize, [f64; 4])> = self.ed.sel.iter().map(|&i| (i, self.ed.doc.objs[i].bounds())).collect();
                self.ed.sel = bs.iter().filter(|(i, b)| !bs.iter().any(|(j, o)| j != i && o[0] <= b[0] && o[1] <= b[1] && o[2] >= b[2] && o[3] >= b[3] && (o[2] - o[0]) * (o[3] - o[1]) > (b[2] - b[0]) * (b[3] - b[1]))).map(|x| x.0).collect();
            }
            if a == GridArray && p.grid_c2c { if let Some(b) = self.ed.bounds() { p.gap = (p.gap.0 - (b[2] - b[0]), p.gap.1 - (b[3] - b[1])); } }
            let r: Result<String, String> = match a {
                Offset => {
                    // Overlapping shapes are offset one by one, which can give surprising results: say so.
                    let bs: Vec<[f64; 4]> = self.ed.sel.iter().map(|&i| self.ed.doc.objs[i].bounds()).collect();
                    let overlap = (0..bs.len()).any(|i| (i + 1..bs.len()).any(|j| { let (a, b) = (bs[i], bs[j]); a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3] && !(a[0] <= b[0] && a[1] <= b[1] && a[2] >= b[2] && a[3] >= b[3]) && !(b[0] <= a[0] && b[1] <= a[1] && b[2] >= a[2] && b[3] >= a[3]) }));
                    self.ed.offset(if p.off_way == 1 { -p.off } else { p.off }, p.off_way == 2, p.corner, p.off_delete).map(|n| {
                        made = n;
                        if p.off_simplify && n > 0 { let keep = self.ed.sel.clone(); self.ed.sel = (self.ed.doc.objs.len() - n..self.ed.doc.objs.len()).collect(); self.ed.optimize(0.01); self.ed.sel = keep; }
                        format!("Made {n} offset shape(s).{}", if overlap { "\n\nSome of the selected shapes overlap, so each was offset on its own. To get one outline round them all, join them first (Weld or Boolean Union), then offset." } else { "" })
                    })
                }
                SharedEdges => self.ed.remove_shared_edges(p.shared_tol).map(|(n, mm)| format!("Took {} of shared edges out of {n} shape(s): each is now cut once.", units::len_text(mm))),
                BlendCurves => self.ed.blend_curves(p.blend_bulge, p.blend_join),
                SmoothCurve => match self.ed.smooth_curves(p.sm_strength, p.sm_corner) { 0 => Err("Select lines or curves to smooth (shapes such as rectangles and text are not changed; Convert to Path first).".into()), n => Ok(format!("Smoothed {n} line(s).")) },
                RoundCorners => self.ed.corner_radius(p.corner_r, p.corner_style).map(|(n, k)| format!("Changed {k} corner(s) on {n} shape(s).")),
                CloseWithTolerance => Ok(format!("Closed {} line(s).", self.ed.close_within(p.tol))),
                AutoJoin => { let (b, a2) = self.ed.auto_join(p.tol); Ok(format!("{b} line(s) became {a2}.")) }
                OptimizeShapes => { let sm = if p.smooth > 0 { self.ed.smooth(p.smooth) } else { 0 }; let n = self.ed.optimize(p.tol); Ok(if sm > 0 { format!("Smoothed {sm} line(s); removed {n} point(s) that added nothing.") } else { format!("Removed {n} point(s) that added nothing.") }) }
                GridArray => { made = self.ed.grid_array_with(p.cols, p.rows, p.gap, p.grid_o); Ok(format!("Made {made} copies.")) }
                CircularArray => { let c = if p.circ_at { p.circ_c } else { self.ed.bounds().map(|b| ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0 - p.radius)).unwrap_or((0.0, 0.0)) }; made = self.ed.circular_array(p.count, c, p.start, p.end, p.turn); Ok(format!("Made {made} copies.")) }
                CopyAlongPath => self.ed.copy_along_with(p.along, p.along_turn, p.along_space, p.along_scale).map(|n| { made = n; format!("Made {n} copies.") }),
                MirrorLine => { self.ed.mirror_line(p.mirror); Ok(String::new()) }
                FocusTest => if self.ed.changed { Err("Save or discard your design first (File > New), then make the test.".into()) } else {
                    job_tools::focus_test(self.use_z, p.focus_n, p.focus_z, p.focus_speed, p.focus_power).map(|e| { self.ed = e; self.file = None; self.fitted = false; String::new() })
                },
                TaperWarp => match self.ed.bounds() {
                    Some(b) => {
                        let orig: Vec<(usize, Obj)> = self.ed.sel.iter().map(|&i| (i, self.ed.doc.objs[i].clone())).collect();
                        let (d0, d1, dref, cy) = (p.taper.0, p.taper.1, self.rot_dia.max(0.1), (b[1] + b[3]) / 2.0);
                        self.ed.keep();
                        self.ed.bend(&orig, &|q| { let t = ((q.0 - b[0]) / (b[2] - b[0]).max(1e-9)).clamp(0.0, 1.0); let d = d0 + (d1 - d0) * t; (q.0, cy + (q.1 - cy) * dref / d.max(0.1)) });
                        Ok(String::new())
                    }
                    None => Err("Select the design first.".into()),
                },
                SaveTemplate => match (job_tools::templates_dir(), files::save_project(&self.ed.doc)) {
                    (Some(d), Ok(data)) => save_template(&d, &self.tpl_name, &data),
                    (_, Err(e)) => Err(e), _ => Err("Could not find your settings folder.".into()),
                },
                Barcode => match crate::barcode::shapes(&p.bc) {
                    Ok(paths) => { let c = self.center; self.ed.add(Obj { kind: Kind::Multi { paths }, at: [1.0, 0.0, 0.0, 1.0, c.0, c.1], layer: self.layer, group: None, locked: false, opts: Default::default() }); Ok(String::new()) }
                    Err(e) => Err(e),
                },
                ResizeSlots => { let n = if p.slot_mode < 3 { self.ed.resize_notches(p.slot_mode, p.slot_old, p.slot_w, p.slot_tol) } else { self.ed.resize_slots(p.slot_w, p.slot_max) }; if n == 0 { Err(format!("No {} of that size were found in the selection.\n\nHow to fix it: check the old size (measure it with the Measure tool), or raise the tolerance a little.", if p.slot_mode == 2 { "tabs" } else { "slots" })) } else { Ok(format!("Changed {n} {}.", if p.slot_mode == 2 { "tab(s)" } else { "slot(s)" })) } }
                ConvertToBitmap => if self.ed.to_bitmap_as(p.bmp, self.layer, p.bmp_how) { Ok(String::new()) } else { Err("Could not make a picture of that (too large at that pixel size?).".into()) },
                PathToText => self.ed.text_on_path(p.path_off, p.path_in, p.path_gap).map(|_| String::new()),
                Nesting => match self.ed.nest_container() {
                    None => Err("Nesting needs a rectangle to fill: none is selected.\n\nHow to fix it: draw a rectangle the size of your material (or the part of it you want to use), then select it together with the shapes to nest.".into()),
                    Some(c) => {
                        let cb = self.ed.doc.objs[c].bounds();
                        let (placed, total, pages) = if p.nest_true {
                            let step = p.nest_step.clamp(1.0, 90.0);
                            let angles: Vec<f64> = if p.nest_turn { (0..((360.0 / step).round() as usize).clamp(1, 36)).map(|k| k as f64 * 360.0 / ((360.0 / step).round()).clamp(1.0, 36.0)).collect() } else { vec![0.0] };
                            let set = burnworks_job::nest::Settings { padding: p.nest_gap, edge: p.nest_edge, angles, time: std::time::Duration::from_secs_f64(p.nest_time), pages: p.nest_pages, blocked: vec![] };
                            self.ed.true_nest(c, &set, p.nest_inner)
                        } else {
                            self.ed.sel.retain(|&i| i != c);
                            let total = self.ed.sel.len();
                            let placed = self.ed.nest([cb[0] + p.nest_edge, cb[1] + p.nest_edge, cb[2] - p.nest_edge, cb[3] - p.nest_edge], p.nest_gap, p.nest_turn);
                            if p.nest_shared && placed > 1 { let _ = self.ed.remove_shared_edges(0.05); }
                            (placed, total, 0)
                        };
                        if placed < total { Ok(format!("Not everything fitted: {placed} of {total} shapes were placed. The rest are too big for the rectangle or there is no room left; they were left where they were.\n\nHow to fix it: use a bigger rectangle, less padding, allow turning, or tick Multipage.")) }
                        else if pages > 0 { Ok(format!("All {total} nested, using {} page(s) in all (see the page tabs above the canvas).", pages + 1)) }
                        else { Ok(format!("All {total} nested.")) }
                    }
                },
                _ => Ok(String::new()),
            };
            if r.is_ok() && matches!(a, Offset | GridArray | CircularArray | CopyAlongPath) {
                // The new shapes are the last `made` ones (Delete the original shapes can remove shapes before them).
                let len = self.ed.doc.objs.len();
                let first = len - made.min(len);
                let new: Vec<usize> = (first..len).collect();
                if p.res_group && new.len() > 1 { self.ed.sel = new.clone(); self.ed.group(); }
                // Select Results off: what you had selected stays selected (nothing, if those shapes were deleted).
                self.ed.sel = if p.res_select { new } else if a == Offset && p.off_delete { vec![] } else { before_sel.into_iter().filter(|&i| i < first).collect() };
            }
            match r { Ok(m) if !m.is_empty() => self.message = Some(m), Ok(_) => {} Err(e) => self.message = Some(e) }
            open = false;
        }
        if !open { self.tool_win = None; }
    }

    /// The Text Options toolbar. With text selected it shows and changes that text; otherwise it sets up new text.
    fn text_bar(&mut self, ui: &mut egui::Ui) {
        let texts: Vec<usize> = self.ed.sel.iter().copied().filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. })).collect();
        let mut st = match texts.first().map(|&i| &self.ed.doc.objs[i].kind) { Some(Kind::Text { style }) => style.clone(), _ => self.tstyle.clone() };
        let before = st.clone();
        ui.label("Font");
        let fonts = crate::text::fonts();
        // Each name is shown in its own font. Clicking in Find a font keeps the list open (only a click outside it
        // or choosing a font closes it). After choosing, Up and Down step through the fonts.
        let (mut made, mut picked) = (0, false);
        let combo = egui::ComboBox::from_id_salt("font").selected_text(st.font.clone()).width(130.0).height(360.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.font_find).hint_text("Find a font"));
            let find = self.font_find.to_lowercase();
            for f in fonts.iter().filter(|f| find.is_empty() || f.to_lowercase().contains(&find)).take(400) {
                let (rect, r) = ui.allocate_exact_size(Vec2::new(300.0, crate::font_preview::ROW_PX as f32 + 4.0), Sense::click());
                if ui.is_rect_visible(rect) {
                    let on = st.font == *f;
                    if on || r.hovered() { ui.painter().rect_filled(rect, 2.0, if on { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.hovered.weak_bg_fill }); }
                    if !self.font_prev.contains_key(f) && made < 6 {
                        made += 1;
                        let t = crate::font_preview::render(f).map(|(w, h, px)| { let rgba: Vec<u8> = px.iter().flat_map(|&a| [255, 255, 255, a]).collect(); ui.ctx().load_texture(format!("font-{f}"), egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR) });
                        self.font_prev.insert(f.clone(), t);
                    }
                    let ink = ui.visuals().text_color();
                    match self.font_prev.get(f) {
                        Some(Some(t)) => { let sz = t.resolution_vec2(); ui.painter().image(t.id(), Rect::from_min_size(rect.left_top() + Vec2::new(4.0, 2.0), sz), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), ink); ui.painter().text(Pos2::new(rect.left() + sz.x + 12.0, rect.center().y), Align2::LEFT_CENTER, f, FontId::proportional(10.0), ui.visuals().weak_text_color()); }
                        _ => { ui.painter().text(rect.left_center() + Vec2::new(4.0, 0.0), Align2::LEFT_CENTER, f, FontId::proportional(14.0), ink); }
                    }
                }
                { let on = st.font == *f; r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, f.as_str())); }
                if r.on_hover_text(f.as_str()).clicked() { st.font = f.clone(); picked = true; ui.close(); }
            }
        });
        if made >= 6 { ui.ctx().request_repaint(); }
        let open = combo.inner.is_some();
        if picked { self.font_keys = true; }
        if combo.response.clicked() { self.font_keys = true; }
        if self.font_keys && !picked && !open && ui.input(|i| i.pointer.any_pressed()) && !combo.response.hovered() { self.font_keys = false; }
        if self.font_keys && !open && !ui.ctx().egui_wants_keyboard_input() {
            let step = ui.input_mut(|i| if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) { 1 } else if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) { -1 } else { 0 });
            if step != 0 && !fonts.is_empty() {
                let k = fonts.iter().position(|f| *f == st.font).map(|k| k as i64 + step).unwrap_or(0).clamp(0, fonts.len() as i64 - 1) as usize;
                st.font = fonts[k].clone();
            }
        }
        if st.font == crate::single_line::NAME { ui.weak("Single strokes: put this text on a Line layer").on_hover_text("BurnWorks Single Line draws each letter as one stroke along its middle, so it engraves fast and clean. Strokes have no inside, so a Fill layer has nothing to fill: use a Line layer."); }
        ui.label("Height"); crate::ui::feel::num(ui, egui::DragValue::new(&mut st.height).range(0.1..=2000.0).speed(0.1).len_unit());
        ui.label("HSpace"); crate::ui::feel::num(ui, egui::DragValue::new(&mut st.hspace).range(-100.0..=100.0).speed(0.05));
        ui.label("VSpace"); crate::ui::feel::num(ui, egui::DragValue::new(&mut st.vspace).range(-100.0..=100.0).speed(0.05));
        ui.label("Bend").on_hover_text(tips::about(Act::BendText)); crate::ui::feel::num(ui, egui::DragValue::new(&mut st.bend).range(-360.0..=360.0).speed(1.0).suffix("°")).on_hover_text("Degrees of a circle the text curves around: 0 straight, more than 0 up like a rainbow, less than 0 down like a smile. Or drag the blue dot in the middle of the selected text.");
        ui.label("Align X"); egui::ComboBox::from_id_salt("ax").selected_text(["Left", "Middle", "Right"][st.align_x as usize]).width(64.0).show_ui(ui, |ui| for (i, n) in ["Left", "Middle", "Right"].iter().enumerate() { ui.selectable_value(&mut st.align_x, i as u8, *n); });
        ui.label("Align Y"); egui::ComboBox::from_id_salt("ay").selected_text(["Top", "Middle", "Bottom"][st.align_y as usize]).width(64.0).show_ui(ui, |ui| for (i, n) in ["Top", "Middle", "Bottom"].iter().enumerate() { ui.selectable_value(&mut st.align_y, i as u8, *n); });
        egui::ComboBox::from_id_salt("tmode").selected_text("Normal").width(64.0).show_ui(ui, |ui| { let _ = ui.selectable_label(true, "Normal"); ui.weak("To follow a line, use Tools > Apply Path to Text"); });
        ui.checkbox(&mut st.bold, "Bold"); ui.checkbox(&mut st.italic, "Italic"); ui.checkbox(&mut st.upper, "Upper Case");
        ui.checkbox(&mut st.distort, "Distort").on_hover_text("Allow stretching the text out of shape with the side handles");
        ui.checkbox(&mut st.welded, "Welded").on_hover_text("Join overlapping letters into one outline (for script fonts)");
        if st != before && st.valid() {
            if texts.is_empty() { self.tstyle = st; }
            else {
                if !self.text_kept { self.ed.keep(); self.text_kept = true; }
                // Each text keeps its own bend unless Bend itself was changed; new text stays as it was set up.
                let same_bend = st.bend == before.bend;
                for &i in &texts { if let Kind::Text { style } = &mut self.ed.doc.objs[i].kind { let (t, b) = (style.text.clone(), style.bend); *style = st.clone(); style.text = t; if same_bend { style.bend = b; } } }
                let (t, b) = (self.tstyle.text.clone(), self.tstyle.bend); self.tstyle = st; self.tstyle.text = t; self.tstyle.bend = b;
            }
        }
        if !ui.ctx().input(|i| i.pointer.any_down()) && !ui.ctx().egui_wants_keyboard_input() { self.text_kept = false; }
    }

    /// Typing the words of a piece of text.
    fn text_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.text_win else { ctx.data_mut(|d| d.remove::<usize>(egui::Id::unique("edit_text_box").with("for"))); return };
        let Some(Kind::Text { style }) = self.ed.doc.objs.get(i).map(|o| &o.kind) else { self.text_win = None; return };
        let mut t = style.text.clone();
        let mut open = true;
        let mut done = false;
        // When the window opens, all the words start picked, so typing replaces them (the "Text" a new piece starts
        // with, or the old words); clicking in the box keeps them.
        let id = egui::Id::unique("edit_text_box");
        let fresh = ctx.data(|d| d.get_temp::<usize>(id.with("for"))) != Some(i);
        ctx.data_mut(|d| d.insert_temp(id.with("for"), i));
        egui::Window::new("Edit Text").fits(ctx, feel::title_id("Edit Text")).open(&mut open).collapsible(false).resizable(false).default_pos(ctx.content_rect().center() - Vec2::new(160.0, 120.0)).show(ctx, |ui| {
            ui.label("Type the text. Enter starts a new line. Font and size are in the Text Options toolbar.");
            if fresh {
                let mut s = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&t)));
                s.store(ui.ctx(), id);
                ui.memory_mut(|m| m.request_focus(id));
            }
            let r = ui.add(egui::TextEdit::multiline(&mut t).id(id).desired_rows(4).desired_width(320.0));
            if !r.has_focus() && !r.lost_focus() && ui.memory(|m| m.focused().is_none()) { r.request_focus(); }
            done = ui.button("Done").clicked();
        });
        if let Some(Obj { kind: Kind::Text { style }, .. }) = self.ed.doc.objs.get(i) {
            if t != style.text && t.chars().count() <= 5000 {
                if !self.text_kept { self.ed.keep(); self.text_kept = true; }
                if let Some(Obj { kind: Kind::Text { style }, .. }) = self.ed.doc.objs.get_mut(i) { style.text = t; }
            }
        }
        if done || !open {
            self.text_win = None;
            self.text_kept = false;
            ctx.data_mut(|d| d.remove::<usize>(id.with("for")));
            // Empty text is removed.
            if matches!(self.ed.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Text { style }) if style.text.trim().is_empty()) { self.ed.sel = vec![i]; self.ed.delete(); }
        }
    }

    fn small_windows(&mut self, ctx: &egui::Context, s: &Snap) {
        self.tool_window(ctx);
        self.galvo_wizard_window(ctx);
        self.text_window(ctx);
        self.machine_window(ctx, s);
        self.devices_window(ctx);
        self.center_window(ctx, s);
        self.camera_window(ctx, s);
        self.pc_window(ctx, s);
        if self.win_move {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Move Selection").fits(ctx, feel::title_id("Move Selection")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                ui.horizontal(|ui| { ui.label("Across"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.move_by.0).speed(0.2).len_unit()); ui.label("Up"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.move_by.1).speed(0.2).len_unit()); });
                go = ui.add_enabled(!self.ed.sel.is_empty(), egui::Button::new("Move")).clicked();
            });
            if go { self.ed.keep(); self.ed.transform(&[1.0, 0.0, 0.0, 1.0, self.move_by.0, self.move_by.1]); }
            if !open { self.win_move = false; }
        }
        if self.win_rotary {
            let mut open = true;
            egui::Window::new("Rotary Setup").fits(ctx, feel::title_id("Rotary Setup")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                let mut on = self.rotary > 0;
                if ui.checkbox(&mut on, "Enable Rotary").on_hover_text("Burn on round things turned by a rotary attachment").changed() { self.rotary = if on { self.rotary_kind.max(1) } else { 0 }; }
                ui.add_enabled_ui(on, |ui| {
                    ui.horizontal(|ui| { ui.label("Rotary type"); ui.radio_value(&mut self.rotary, 1, "Chuck").on_hover_text("The object is held in jaws and turned"); ui.radio_value(&mut self.rotary, 2, "Roller").on_hover_text("The object sits on rollers that turn it"); });
                    egui::Grid::new("rot").num_columns(2).show(ui, |ui| {
                        ui.label("Rotary axis"); ui.horizontal(|ui| for a in ['Y', 'A'] { ui.radio_value(&mut self.rot_axis, a, a.to_string()); }).response.on_hover_text("The axis the rotary is plugged into (on the Phecda, usually in place of the Y motor). Z is not offered: BurnWorks keeps Z for focus height."); ui.end_row();
                        ui.label("Travel per rotation"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.rot_turn).range(0.1..=10000.0).len_unit()).on_hover_text("How far the controller thinks it moved for one full turn of the rotary (its steps per rotation, in mm)"); ui.end_row();
                        ui.label(if self.rotary == 2 { "Roller diameter" } else { "Object diameter" }); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.rot_dia).range(0.5..=1000.0).max_decimals(3).len_unit()); ui.end_row();
                        let mut circ = std::f64::consts::PI * self.rot_dia;
                        ui.label(if self.rotary == 2 { "Roller circumference" } else { "Circumference" });
                        if crate::ui::feel::num(ui, egui::DragValue::new(&mut circ).range(1.0..=3200.0).max_decimals(3).len_unit()).on_hover_text("The distance round it: the same as the diameter, measured with a tape").changed() { self.rot_dia = (circ / std::f64::consts::PI).clamp(0.5, 1000.0); }
                        ui.end_row();
                        ui.label(""); ui.checkbox(&mut self.rot_mirror, "Mirror Output to Rotary").on_hover_text("Flip the job up-down, for a rotary that turns the other way (no rewiring needed)"); ui.end_row();
                    });
                });
                if on { self.rotary_calculator(ui, s); }
                ui.weak("Framing is off while the rotary is on.");
                let circ = std::f64::consts::PI * self.rot_dia;
                if ui.add_enabled(self.rotary > 0 && self.idle(s), egui::Button::new(format!("Test roll: one turn ({circ:.1} mm round), laser off"))).on_hover_text("The object should turn exactly once. If not, check mm per turn and the diameter.").clicked() {
                    let line = self.test_roll_line(s);
                    if let Some(l) = &self.laser { l.send(line); }
                }
            });
            if self.rotary > 0 { self.rotary_kind = self.rotary; }
            if !open { self.win_rotary = false; }
        }
        if self.win_device {
            let mut open = true;
            let mut prefs = self.prefs.clone();
            egui::Window::new("Device Settings").fits(ctx, feel::title_id("Device Settings")).open(&mut open).collapsible(false).resizable(false).default_width(520.0).show(ctx, |ui| {
                ui.horizontal(|ui| { for (k, n) in ["Dimensions / Units", "Basic Settings", "G-code"].iter().enumerate() { ui.selectable_value(&mut self.dev_page, k, *n); } });
                ui.separator();
                if self.dev_page == 0 {
                    match self.machine(s) {
                        Some(m) => { ui.label(format!("Working size: {:.0} × {:.0} mm (read from the laser, $130 and $131)", m.width, m.height)); }
                        None => { ui.label("Working size: read from the laser once it is connected ($130 and $131)."); }
                    }
                    ui.label("Origin: front left (0, 0), as GRBL lasers like the Phecda use.").on_hover_text("BurnWorks places jobs the way GRBL counts: X to the right, Y away from you.");
                    ui.checkbox(&mut self.use_z, "Enable Z Axis").on_hover_text("For lasers with a motorised Z: enables Material Height, Z Offset and Z per pass");
                    if self.use_z { crate::ui::feel::num(ui, egui::DragValue::new(&mut self.material).prefix("Material height ").len_unit().speed(0.1).range(0.0..=200.0)); }
                    ui.horizontal(|ui| { ui.label("Speed units"); ui.radio_value(&mut prefs.speed_per_sec, false, "mm/min"); ui.radio_value(&mut prefs.speed_per_sec, true, "mm/s"); }).response.on_hover_text("How speeds are shown everywhere (the same choice as Edit > Settings). Jobs are the same either way.");
                    return;
                }
                if self.dev_page == 2 {
                    ui.label("BurnWorks reads the laser's settings ($$) every time it connects, and checks for a shifted zero point (G92 / G10) before each job.");
                    ui.label("Start and end G-code scripts are on the first page, under the job checklist.");
                    return;
                }
                ui.horizontal(|ui| {
                    ui.label("Connection speed (baud)");
                    egui::ComboBox::from_id_salt("dev-baud").selected_text(self.baud.to_string()).show_ui(ui, |ui| for b in [9600u32, 19200, 38400, 57600, 115200, 230400, 250000, 460800, 500000, 921600, 1000000, 2000000] { ui.selectable_value(&mut self.baud, b, b.to_string()); }).response.on_hover_text("The Phecda uses 115200. Only change it if your laser's maker says so; used the next time you connect.");
                });
                ui.checkbox(&mut prefs.auto_home, "Auto-Home on connect").on_hover_text("Send Home ($H) once after connecting, when the laser has reported its settings. Only for lasers with homing switches; the head moves straight away.");
                ui.horizontal(|ui| {
                    ui.label("Return to finish position");
                    egui::ComboBox::from_id_salt("dev-finish").selected_text(["Stay where it ends", "Bed zero (0, 0)", "User Origin", "The saved finish position"][self.finish.min(3)]).show_ui(ui, |ui| for (i, n) in ["Stay where it ends", "Bed zero (0, 0)", "User Origin", "The saved finish position"].iter().enumerate() { ui.selectable_value(&mut self.finish, i, *n); });
                }).response.on_hover_text("After a job finishes (not when stopped), the head goes there with the laser off. Save a finish position in the Move panel.");
                ui.horizontal(|ui| {
                    ui.label("Air assist");
                    ui.selectable_value(&mut self.air_code, 0, "Pump switched by hand").on_hover_text("For a separate air pump with its own switch or speed dial, like the Phecda's. BurnWorks sends no air command; when a layer has Air on, the Start window reminds you to switch the pump on.");
                    ui.selectable_value(&mut self.air_code, 7, "M7").on_hover_text("For lasers whose controller switches the air on with M7 (\"mist\"). Air is switched on for layers with Air on, and off (M9) after them.");
                    ui.selectable_value(&mut self.air_code, 8, "M8").on_hover_text("For lasers whose controller switches the air on with M8 (\"flood\"), the most common. Air is switched on for layers with Air on, and off (M9) after them.");
                });
                if self.air_code != 0 { ui.label(RichText::new("Check once with the laser off: tick Air on a layer, Start a job at 0% power and listen for the air. If it stays off, try the other command.").weak()); }
                ui.horizontal(|ui| { ui.label("Frame with the laser on at"); crate::ui::feel::num(ui, egui::DragValue::new(&mut self.frame_power).range(0.0..=5.0).speed(0.05).suffix("%")); }).response.on_hover_text("0 frames with the laser off (safest). A little power shows a faint visible line where the job will go; it is sent as a checked job. Never more than 5%. Remembered for next time only when it is 0.5% or less.");
                match self.machine(s) {
                    Some(m) => { ui.label(format!("From the laser: bed {:.0} × {:.0} mm, top speed {:.0} mm/min, 100% = S{}", m.width, m.height, m.max_speed, m.max_s.get())); }
                    None => { ui.label("Bed size, top speed and the 100% power number are read from the laser once it is connected."); }
                }
                ui.horizontal(|ui| { ui.label("Frame speed"); units::speed_edit(ui, &mut prefs.frame_speed, 10.0, 20000.0); }).response.on_hover_text("How fast the head goes round the frame. Slower is easier to follow by eye. Never faster than the laser's own top speed.");
                if self.frame_power > 0.0 && self.frame_power < 1.0 { ui.label(RichText::new("Below about 1%, many lasers give no visible light, so the frame may move with nothing showing. Try 1% if you see nothing.").weak()); }
                ui.checkbox(&mut prefs.frame_loop, "Frame continuously").on_hover_text("Framing goes round and round (with or without the low framing power) until you press Stop framing or STOP.");
                // The finishing tune: chosen here, switched on per job in the Start window.
                ui.horizontal(|ui| {
                    ui.label("Tune when a job finishes");
                    let name = |i: usize| crate::tune::TUNES.get(i).map(|t| t.0).unwrap_or("My own tune");
                    egui::ComboBox::from_id_salt("dev-tune").selected_text(name(prefs.tune)).show_ui(ui, |ui| for i in 0..=crate::tune::TUNES.len() { ui.selectable_value(&mut prefs.tune, i, name(i)); });
                    if ui.add_enabled(self.idle(s) && self.machine(s).is_some(), egui::Button::new("Play it now")).on_hover_text("Plays it on the motors where the head is now, laser off. The head moves a few mm back and forth. STOP ends it.").on_disabled_hover_text("Connect the laser and wait until it is idle.").clicked() { self.tune_test = true; }
                }).response.on_hover_text("Tick \"play a tune\" in the Start window to hear it when that job finishes. Every tune is 15 seconds or less.");
                if prefs.tune >= crate::tune::TUNES.len() {
                    ui.add(egui::TextEdit::multiline(&mut prefs.tune_own).desired_rows(2).hint_text("T120 C4/8 E4/8 G4/4 R/8 C5/2"));
                    ui.label(RichText::new("Notes A to G, # or b, octave 2 to 6 (C4 is middle C), /length (/4 quarter, /8 eighth, a dot for half as long again). R is a rest, T120 sets the speed.").weak());
                }
                match crate::tune::parse(crate::tune::TUNES.get(prefs.tune).map(|t| t.1).unwrap_or(&prefs.tune_own)) {
                    Ok((n, cut)) => { ui.weak(format!("{:.1} seconds{}", crate::tune::seconds(&n), if cut { " (cut at 15 seconds)" } else { "" })); }
                    Err(e) => { if prefs.tune >= crate::tune::TUNES.len() && !prefs.tune_own.trim().is_empty() { ui.colored_label(Color32::from_rgb(200, 60, 40), e); } }
                }
                ui.label("Out-of-bounds check: always on. A job that would leave the bed is refused, with the reason.");
                ui.label("Laser fire (test) button: left out for safety. Use Frame with a little power to see where the beam is.");
                ui.separator();
                ui.strong("Job checklist");
                ui.weak("Your own items, added to the Start window. Every one must be ticked before a job can start.");
                let mut remove = None;
                for (k, item) in prefs.checklist.iter_mut().enumerate() { ui.horizontal(|ui| { ui.add(egui::TextEdit::singleline(item).desired_width(360.0)); if ui.small_button("Remove").clicked() { remove = Some(k); } }); }
                if let Some(k) = remove { prefs.checklist.remove(k); }
                if prefs.checklist.len() < 10 && ui.button("Add an item").on_hover_text("For example: Exhaust fan is on").clicked() { prefs.checklist.push("Exhaust fan is on".into()); }
                ui.add_space(4.0); Self::job_steps_settings(ui, &mut prefs.job_steps);
                ui.separator();
                ui.strong("Start and end G-code");
                ui.weak("Sent before and after every job (not framing). They may never turn the laser on or move the job: laser-off moves, dwells (G4), homing ($H, G28, G30), G53 and air (M7, M8, M9) only. Saved with the device.");
                let before = (self.gc_start.clone(), self.gc_end.clone());
                for (label, txt) in [("Start of job", &mut self.gc_start), ("End of job", &mut self.gc_end)] {
                    ui.label(label);
                    ui.add(egui::TextEdit::multiline(txt).desired_rows(3).desired_width(420.0).code_editor().hint_text("; one command per line, for example M8"));
                    while txt.len() > 8000 { txt.pop(); }
                    let bad: Vec<String> = txt.lines().enumerate().filter_map(|(n, l)| burnworks_core::gate::script_line(l).err().map(|e| format!("Line {}: {e}", n + 1))).collect();
                    if txt.lines().count() > 100 { ui.colored_label(Color32::from_rgb(200, 60, 40), "Too many lines (at most 100).\nHow to fix it: shorten the script."); }
                    for b in bad.iter().take(3) { ui.colored_label(Color32::from_rgb(200, 60, 40), format!("{b}\nHow to fix it: remove that command; jobs are refused while it is there.")); }
                }
                // Kept with the device in use, so they are there next time.
                if before != (self.gc_start.clone(), self.gc_end.clone()) {
                    if let Some(d) = self.devices.iter_mut().find(|d| d.name == self.device_name) { d.start_gcode = self.gc_start.clone(); d.end_gcode = self.gc_end.clone(); panels::save_json("devices.json", &self.devices); }
                }
            });
            for c in &mut prefs.checklist { while c.len() > 120 { c.pop(); } }
            // The framing power is remembered only up to 0.5%; above that, next time starts with the laser off.
            prefs.frame_power = if self.frame_power <= 0.5 { self.frame_power.max(0.0) } else { 0.0 };
            if prefs != self.prefs && prefs.valid() { self.prefs = prefs; self.apply_prefs(); panels::save_json("settings.json", &self.prefs); }
            // Play it now (Device Settings), with the tune just chosen.
            if std::mem::take(&mut self.tune_test) { self.play_tune_at((s.work[0], s.work[1]), s); }
            if !open { self.win_device = false; }
        }
    }

    fn texture(&mut self, ctx: &egui::Context, w: usize, h: usize, px: &std::sync::Arc<Vec<u8>>) -> egui::TextureId {
        if let Some(t) = self.textures.iter().find(|t| std::sync::Arc::ptr_eq(&t.0, px)) { return t.1.id(); }
        // Shrunk for the screen only; the full picture is kept.
        let k = (w.max(h) / 2000 + 1).max(1);
        let (a, b) = (w.div_ceil(k), h.div_ceil(k));
        let small: Vec<u8> = (0..a * b).map(|i| px[(i / a) * k * w + (i % a) * k]).collect();
        let t = ctx.load_texture("picture", egui::ColorImage::from_gray([a, b], &small), Default::default());
        let id = t.id();
        self.textures.push((px.clone(), t));
        if self.textures.len() > 60 { drop(self.textures.remove(0)); }
        id
    }

    /// Asks about unsaved work first, when there is any.
    pub fn leave(&mut self, a: After) { if self.ed.changed || (a == After::Quit && self.show_unsaved()) { self.ask = Some(a); } else { self.go(a); } }
    fn go(&mut self, a: After) {
        match a {
            After::New => { self.ed = Editor::default(); self.apply_layer_defaults(); self.file = None; }
            After::Open => self.browse(Do::Open, None),
            // Every build plate with unsaved work is asked about, one after another.
            After::Quit => if self.show_unsaved() { self.ask = Some(After::Quit); } else { self.quit = true; },
            After::ClosePlate => self.drop_plate(),
            After::Recent(i) => if let Some(p) = self.recent.get(i).cloned() { if let Err(e) = self.do_file(Do::Open, &p, None, &Snap::default()) { self.message = Some(e); } },
        }
    }
    fn remember(&mut self, p: &FsPath) {
        self.recent.retain(|q| q != p);
        self.recent.insert(0, p.into());
        self.recent.truncate(10);
        #[cfg(not(test))]
        if let Some(f) = recent_file() { let _ = std::fs::create_dir_all(f.parent().unwrap()); let _ = std::fs::write(f, self.recent.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")); }
    }
    fn ask_window(&mut self, ctx: &egui::Context) {
        let Some(a) = self.ask else { return };
        egui::Modal::new(egui::Id::unique("ask")).show(ctx, |ui| {
            let name = self.here_name();
            ui.label(if self.plate_count() > 1 { format!("The design on this build plate ({name}) has changes that are not saved.") } else { "Your design has changes that are not saved.".into() });
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() { self.ask = None; self.save(Some(a)); }
                if ui.button("Don't save").clicked() { self.ask = None; self.ed.changed = false; self.go(a); }
                if ui.button("Cancel").clicked() { self.ask = None; }
            });
        });
    }
    fn save(&mut self, then: Option<After>) { match self.file.clone() { Some(p) => self.save_to(&p, then), None => self.browse(Do::Save, then) } }
    fn save_to(&mut self, p: &FsPath, then: Option<After>) {
        match files::save_project(&self.ed.doc).and_then(|d| files::write(p, &d)) {
            Ok(()) => { self.file = Some(p.into()); self.ed.changed = false; self.remember(p); if let Some(a) = then { self.go(a); } }
            Err(e) => self.message = Some(e),
        }
    }
    fn browse(&mut self, what: Do, then: Option<After>) {
        let stem = self.file.as_ref().and_then(|f| f.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "My design".into());
        let name = match what { Do::Save => format!("{stem}.bcraft"), Do::Svg => format!("{stem}.svg"), Do::Dxf => format!("{stem}.dxf"), Do::Pdf => format!("{stem}.pdf"), Do::PngDesign => format!("{stem}.png"), Do::Gcode => format!("{stem}.gcode"), Do::MtGcode => "Material test.gcode".into(), Do::KeysExport => "My BurnWorks keys.bchotkeys".into(), Do::LangSave => { let c = crate::lang::current(); if c == "en" { "BurnWorks words.po".into() } else { format!("BurnWorks words {c}.po") } } Do::MachSave => "Laser settings.bcmachine".into(), Do::DevExport => "My lasers.bcdevices".into(), Do::ItGcode => "Interval test.gcode".into(), Do::MtExport => "My material tests.bcmt".into(), Do::Png => format!("{stem} processed.png"), Do::LibSave => "My materials.bclib".into(), Do::BundleSave => format!("{stem}.bcbundle"), Do::CamSave => "Bed capture.png".into(), Do::PrefsSave => "My BurnWorks preferences.bcprefs".into(), Do::Support => "BurnWorks support data.txt".into(), Do::DebugLog => "BurnWorks debug log.txt".into(), _ => String::new() };
        // Windows' own Open and Save window, the one File Explorer uses. The tests use BurnWorks's own list instead,
        // which works the same way but needs no one to click.
        #[cfg(all(windows, not(test)))]
        { self.native_browse(what, then, name); return; }
        #[allow(unreachable_code)]
        { self.browser = Some(Browser { what, name, list: list(&self.dir, what), then, over: false, err: None }); }
    }
    /// A file window (BurnWorks's or Windows') is open, so key presses go to it and not the design.
    fn file_window_open(&self) -> bool {
        #[cfg(windows)]
        if self.native.is_some() || self.power_ask.is_some() { return true; }
        false
    }
    fn browser_window(&mut self, ctx: &egui::Context, s: &Snap) {
        let Some(mut b) = self.browser.take() else { return };
        let saving = is_saving(b.what);
        let (mut keep, mut done) = (true, false);
        egui::Modal::new(egui::Id::unique("files")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.heading(title(b.what));
            ui.horizontal(|ui| {
                for (n, p) in places() { if ui.button(n).clicked() { self.dir = p; b.list = list(&self.dir, b.what); } }
                if ui.button("Up").clicked() { if let Some(p) = self.dir.parent() { self.dir = p.into(); b.list = list(&self.dir, b.what); } }
            });
            ui.label(self.dir.display().to_string());
            egui::ScrollArea::vertical().max_height(280.0).min_scrolled_height(280.0).auto_shrink([false, false]).show(ui, |ui| {
                let mut into = None;
                for (n, folder) in &b.list {
                    let r = ui.selectable_label(!folder && *n == b.name, if *folder { format!("[ {n} ]") } else { n.clone() });
                    if r.clicked() { if *folder { into = Some(self.dir.join(n)); } else { b.name = n.clone(); b.over = false; } }
                    if r.double_clicked() && !folder && !saving { b.name = n.clone(); done = true; }
                }
                if let Some(p) = into { self.dir = p; b.list = list(&self.dir, b.what); if !saving { b.name.clear(); } }
            });
            if saving { ui.horizontal(|ui| { ui.label("Name"); if ui.text_edit_singleline(&mut b.name).changed() { b.over = false; b.err = None; } }); }
            // Shown inside this window: a separate message box would open behind it, and Save would look dead.
            if let Some(e) = &b.err { ui.label(RichText::new(e).color(RED)); }
            if matches!(b.what, Do::Gcode | Do::MtGcode | Do::ItGcode) {
                ui.label("Your laser's number for 100% power (its $30 setting). A wrong number makes the job burn too hot or too weak.");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.s100).range(0.0..=100000.0).prefix("100% = S"));
            }
            if b.over { ui.label(RichText::new("That file already exists. Press again to replace it (a backup is kept).").color(RED)); }
            ui.horizontal(|ui| {
                if ui.add_enabled(!b.name.trim().is_empty(), egui::Button::new(if saving { "Save" } else { "Open" })).clicked() { done = true; }
                if ui.button("Cancel").clicked() { keep = false; }
            });
        });
        if done {
            let mut n = b.name.trim().to_string();
            if n.chars().any(|c| "\\/:*?\"<>|".contains(c)) { b.err = Some("A file name cannot contain \\ / : * ? \" < > |\nHow to fix it: type only the name (like My design), and pick the folder with the buttons and folder list above.".into()); self.browser = Some(b); return; }
            let ext = save_ext(b.what);
            if !n.to_ascii_lowercase().ends_with(ext) { n += ext; }
            let p = self.dir.join(&n);
            if saving && p.exists() && !b.over { b.over = true; self.browser = Some(b); return; }
            let r = self.do_file(b.what, &p, b.then, s);
            match r { Ok(()) => keep = false, Err(e) => self.message = Some(e) }
        }
        if keep { self.browser = Some(b); }
    }
    pub fn do_file(&mut self, what: Do, p: &FsPath, then: Option<After>, s: &Snap) -> Result<(), String> {
        match what {
            // A project file from another laser program opens as a new, unnamed design (Save asks for a name, so the
            // original file is never written over).
            Do::Open if crate::project_import::is_project(p) => {
                let mut ed = Editor::default();
                let both = self.project_both();
                let (mut notes, twice) = crate::project_import::add_with(&mut ed, crate::project_import::load(&files::read(p)?)?, None, both.unwrap_or_default())?;
                ed.forget_history(); ed.sel.clear();
                self.ed = ed; self.file = None; self.ready = None; self.remember(p);
                self.after_project_import(twice, both, &mut notes);
                let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                if !notes.is_empty() { self.checkup = Some(checkup::Checkup { from: 0, name, fonts: vec![], issues: notes.iter().cloned().map(checkup::Issue::Note).collect(), notes, done: vec![] }); }
                Ok(())
            }
            Do::Open => { let d = files::load_project(&files::read(p)?)?; let show = d.notes_on_open && !d.notes.trim().is_empty(); self.ed = Editor::default(); self.ed.doc = d; self.ed.forget_history(); self.file = Some(p.into()); self.ready = None; self.remember(p); if show { self.tool_win = Some(Act::ShowNotes); } Ok(()) }
            Do::Save => { self.save_to(p, then); Ok(()) }
            Do::Import => {
                let c = if self.prefs.center_imported { self.center } else { self.machine(s).map(|m| (m.width / 2.0, m.height / 2.0)).unwrap_or((200.0, 200.0)) };
                let n = self.ed.doc.objs.len();
                let both = self.project_both();
                let (mut notes, twice) = files::import_notes_with(&mut self.ed, p, c, both)?;
                self.after_project_import(twice, both, &mut notes);
                if self.prefs.checkup_after_import || !notes.is_empty() {
                    let svg = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
                    let fonts = if svg { files::read(p).map(|d| checkup::missing_fonts(&d)).unwrap_or_default() } else { vec![] };
                    let name = p.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    if self.prefs.checkup_after_import { self.start_checkup(n, name, fonts, notes, false); }
                    // Automatic checks are off: only say what the file had that was not brought in.
                    else { self.checkup = Some(checkup::Checkup { from: n, name, fonts: vec![], issues: notes.iter().cloned().map(checkup::Issue::Note).collect(), notes, done: vec![] }); }
                }
                // Settings > Import: group and/or select what came in.
                let new: Vec<usize> = (n..self.ed.doc.objs.len()).collect();
                if self.prefs.group_imported && new.len() > 1 { self.ed.sel = new.clone(); self.ed.group(); }
                self.ed.sel = if self.prefs.select_imported { new } else { vec![] };
                let found: Vec<u64> = self.ed.doc.objs[n.min(self.ed.doc.objs.len())..].iter().filter_map(|o| if let Kind::Image { w, h, px, .. } = &o.kind { Some(pic_key(*w, *h, px)) } else { None }).collect();
                for k in found { self.ed.doc.pic_files.retain(|x| x.0 != k); self.ed.doc.pic_files.push((k, p.display().to_string())); }
                Ok(())
            }
            Do::Svg => files::write(p, &files::save_svg(&self.ed.doc, |i| { let c = layer_color(i); (c.r(), c.g(), c.b()) })),
            Do::Dxf => files::write(p, &files::save_dxf(&self.ed.doc)),
            Do::Pdf | Do::PngDesign => self.export_file(what, p),
            Do::Png => self.save_processed(p),
            Do::LibSave => files::write(p, &serde_json::to_vec_pretty(&self.library).map_err(|e| e.to_string())?),
            Do::LibOpen => {
                let v: Vec<panels::MatEntry> = serde_json::from_slice(&files::read(p)?).map_err(|e| format!("That is not a material library ({e})."))?;
                for e in &v { files::layer_from_json(e.layer.clone()).map_err(|x| format!("{} {}: {x}", e.material, e.title))?; }
                self.library = v; self.lib_sel = None; panels::save_json("materials.json", &self.library); Ok(())
            }
            Do::Replace | Do::ReplaceFit => {
                let i = self.one_picture().ok_or("Select the picture to replace first.")?;
                let k = files::picture(&files::read(p)?)?;
                if let Kind::Image { w, h, px, .. } = &k { let nk = pic_key(*w, *h, px); self.ed.doc.pic_files.retain(|x| x.0 != nk); self.ed.doc.pic_files.push((nk, p.display().to_string())); }
                if self.ed.replace_picture(i, k, what == Do::ReplaceFit) { Ok(()) } else { Err("Could not replace that picture.".into()) }
            }
            Do::ListAdd => { if !self.file_list.contains(&p.to_path_buf()) { self.file_list.push(p.into()); panels::save_json("filelist.json", &self.file_list); } Ok(()) }
            Do::BundleSave => {
                let project: serde_json::Value = serde_json::from_slice(&files::save_project(&self.ed.doc)?).map_err(|e| e.to_string())?;
                let b = serde_json::json!({ "format": "BurnWorks bundle", "version": 1, "project": project, "materials": self.library, "material_tests": self.an.saved.tests, "macros": self.macros });
                files::write(p, &serde_json::to_vec_pretty(&b).map_err(|e| e.to_string())?)
            }
            Do::BundleOpen => {
                let v: serde_json::Value = serde_json::from_slice(&files::read(p)?).map_err(|e| format!("That is not a bundle ({e})."))?;
                if v["format"] != "BurnWorks bundle" { return Err("That is not a BurnWorks bundle.".into()); }
                let lib: Vec<panels::MatEntry> = serde_json::from_value(v["materials"].clone()).unwrap_or_default();
                for e in &lib { files::layer_from_json(e.layer.clone()).map_err(|x| format!("The bundle's material {} {} is unsafe: {x}", e.material, e.title))?; }
                let mac: Vec<panels::Macro> = serde_json::from_value(v["macros"].clone()).unwrap_or_default();
                let doc = files::load_project(&serde_json::to_vec(&v["project"]).map_err(|e| e.to_string())?)?;
                if self.ed.changed { return Err("Save or discard your design first (File > New), then import the bundle.".into()); }
                self.ed = Editor::default(); self.ed.doc = doc; self.ed.forget_history(); self.file = None;
                let (nl, nm) = (lib.len(), mac.len());
                let nt = self.an.merge(analyzer_ui::read_tests(&v["material_tests"]));
                for e in lib { if !self.library.contains(&e) { self.library.push(e); } }
                for m in mac { if !self.macros.contains(&m) { self.macros.push(m); } }
                panels::save_json("materials.json", &self.library); panels::save_json("macros.json", &self.macros);
                self.message = Some(format!("Opened the bundle's design and added {nl} material(s), {nt} material test(s) and {nm} macro(s) you did not have."));
                Ok(())
            }
            Do::PrefsSave => files::write(p, &self.prefs_bundle()),
            Do::PrefsOpen => { let d = files::read(p)?; self.load_prefs_bundle(&d) }
            Do::Support => files::write(p, self.support_text(s).as_bytes()),
            Do::DebugLog => { std::fs::OpenOptions::new().create(true).append(true).open(p).map_err(|e| format!("The debug log could not be made there: {e}\n\nHow to fix it: choose another folder, such as Documents."))?; self.debug_path = Some(p.to_path_buf()); self.debug_log = true; self.logged = 0; self.message = Some(self.debug_log_note()); Ok(()) }
            Do::Model3d => {
                let tris = crate::stl::triangles(&files::read(p)?)?;
                let name = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.depth = Some(crate::depthmap::DepthWin::new(name, tris));
                Ok(())
            }
            Do::TraceFolder => {
                let dir = p.parent().ok_or("That file has no folder.")?;
                let (done, skipped) = multi_trace(dir, &self.trace_set);
                self.message = Some(format!("Traced {done} picture(s) in {}. Each result was saved next to its picture as \"<name> traced.svg\".{}", dir.display(), if skipped > 0 { format!(" {skipped} picture(s) gave no shapes or could not be read.") } else { String::new() }));
                Ok(())
            }
            Do::RunGcode => {
                let text = String::from_utf8_lossy(&files::read(p)?).into_owned();
                self.offer_gcode(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &text, s)
            }
            Do::QueueAdd => self.queue_add_file(p, s),
            Do::CamPhoto => match files::picture(&files::read(p)?)? {
                Kind::Image { w, h, px, .. } => { self.cam.img = Some((w, h, px)); self.cam.px.clear(); self.cam_tex = None; self.cam.win = true; Ok(()) }
                _ => Err("Could not read that photo.".into()),
            },
            Do::CamSave => {
                let (w, h, _, px) = self.cam.overlay.clone().ok_or("Align a camera picture first.")?;
                let mut v = std::io::Cursor::new(vec![]);
                image::write_buffer_with_format(&mut v, &px, w as u32, h as u32, image::ExtendedColorType::L8, image::ImageFormat::Png).map_err(|e| e.to_string())?;
                files::write(p, &v.into_inner())
            }
            Do::ToolPhoto | Do::ToolEmpty | Do::ArtSave | Do::ArtOpen | Do::ArtAdd => self.art_file(what, p),
            Do::Csv => {
                let t = String::from_utf8_lossy(&files::read(p)?).into_owned();
                self.vt.csv = crate::text::read_csv(&t);
                self.vt.csv_name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                crate::text::set_vars(self.vt.vars());
                Ok(())
            }
            Do::MtGcode => self.mt_gcode(p, s),
            Do::ItGcode => self.it_gcode(p, s),
            Do::KeysExport => files::write(p, &serde_json::to_vec_pretty(&self.prefs.hotkeys).map_err(|e| e.to_string())?),
            Do::LangSave => { let n = crate::lang::export(p, &crate::lang::current())?; self.message = Some(format!("Saved {n} BurnWorks words for translating. Open the file in a translation program such as Poedit, then load it with Language > Language Packs > Load a Language Pack...")); Ok(()) }
            Do::LangOpen => { let (code, msg) = crate::lang::install(p)?; self.choose_language(&code); self.message = Some(msg); Ok(()) }
            Do::KeysImport => {
                let v: Vec<(String, String)> = serde_json::from_slice(&files::read(p)?).map_err(|_| "That is not a BurnWorks hotkey file.".to_string())?;
                let known: Vec<String> = actions::ALL_ACTS.iter().filter(|a| !actions::fixed_key(**a)).map(|a| actions::act_id(*a)).collect();
                let v: Vec<(String, String)> = v.into_iter().filter(|(id, k)| known.contains(id) && k != "F9" && (k.is_empty() || actions::parse_key(k).is_some())).collect();
                self.prefs.hotkeys = v; self.apply_prefs(); panels::save_json("settings.json", &self.prefs);
                Ok(())
            }
            Do::MachSave => {
                let mut v: Vec<(u32, f64)> = s.settings.iter().map(|(k, v)| (*k, *v)).collect();
                v.sort_by_key(|x| x.0);
                files::write(p, v.iter().map(|(k, v)| format!("${k}={v}\n")).collect::<String>().as_bytes())
            }
            Do::MachOpen => {
                let text = String::from_utf8_lossy(&files::read(p)?).into_owned();
                let mut n = 0;
                for line in text.lines() {
                    let Some((k, v)) = line.trim().strip_prefix('$').and_then(|r| r.split_once('=')) else { continue };
                    let (Ok(k), Ok(v)) = (k.trim().parse::<u32>(), v.trim().parse::<f64>()) else { continue };
                    if [30, 31, 32].contains(&k) || !s.settings.contains_key(&k) || !v.is_finite() { continue; }
                    self.mset_edit.insert(k, format!("{v}")); n += 1;
                }
                if n == 0 { return Err("No settings this laser has were found in that file.".into()); }
                self.message = Some(format!("{n} value(s) filled in from the file. Check them, then press Write changes to send them. $30, $31 and $32 are never changed."));
                Ok(())
            }
            Do::DevExport => files::write(p, &serde_json::to_vec_pretty(&self.devices).map_err(|e| e.to_string())?),
            Do::DevImport => {
                let v: Vec<device::Device> = serde_json::from_slice(&files::read(p)?).map_err(|_| "That is not a BurnWorks device file.".to_string())?;
                let n = v.len();
                for d in v { self.devices.retain(|x| x.name != d.name); self.devices.push(d); }
                panels::save_json("devices.json", &self.devices);
                self.message = Some(format!("Added {n} device(s)."));
                Ok(())
            }
            Do::MtExport => files::write(p, &serde_json::to_vec_pretty(&self.mt_user).map_err(|e| e.to_string())?),
            Do::MtImport => {
                let v: Vec<(String, mattest::MatTest)> = serde_json::from_slice(&files::read(p)?).map_err(|_| "That file is not a BurnWorks material test preset file.".to_string())?;
                for (n, x) in v { if x.problem().is_some() { continue; } self.mt_user.retain(|(m, _)| *m != n); self.mt_user.push((n, x)); }
                mattest::save_user(&self.mt_user)
            }
            Do::Gcode => {
                let max_s = MaxS::new(self.s100).ok_or("Please enter your laser's number for 100% power first.")?;
                let mut m = self.machine(s).unwrap_or_else(Machine::phecda_10w);
                if let Some(real) = s.max_s { if real != self.s100 { return Err(format!("The connected laser says its 100% number is {real}, not {}.\n\nHow to fix it: set the 100% number in this window to {real}, then save again.", self.s100)); } }
                m.max_s = max_s;
                m.has_z = self.use_z;
                m.air_code = self.air_code;
                let (sh, ls) = self.job_plan().ok_or_else(|| self.message.take().unwrap_or_default())?.make();
                let j = make(&sh, &ls, &m, &self.options(s)).map_err(|e| explain(&e))?;
                files::write(p, format!("(BurnWorks. Made for 100% = S{}, bed {:.0} x {:.0} mm, laser mode $32=1. Do not use on a laser with other settings.)\n{}", self.s100, m.width, m.height, j.gcode()).as_bytes())
            }
        }
    }

    fn finish_pen(&mut self, closed: bool) {
        let pts = std::mem::take(&mut self.pen);
        if pts.len() >= if closed { 3 } else { 2 } { self.ed.add(Obj { kind: Kind::Path { pts, closed }, at: ID, layer: self.layer, group: None, locked: false, opts: Default::default() }); }
    }

    fn canvas(&mut self, ui: &mut egui::Ui, s: &Snap) {
        // Build plates, then the pages of the one on screen, on one row while they fit.
        // At most about three rows of tabs (the rest scrolls), so they never push the design off the screen.
        egui::ScrollArea::vertical().id_salt("plate and page tabs").max_height(84.0).min_scrolled_height(0.0).auto_shrink([false, true]).show(ui, |ui| ui.horizontal_wrapped(|ui| { self.plate_tabs(ui, s); if self.prefs.page_tabs { ui.separator(); self.page_tabs(ui); } }));
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.view = r.size();
        let bed = self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed());
        if !self.fitted && r.width() > 50.0 {
            // Fit the bed in the part of the canvas the rulers leave free.
            let (rl, rt) = if self.prefs.rulers { (view::RULER_LEFT, view::RULER) } else { (0.0, 0.0) };
            self.zoom = ((r.width() - rl) / (bed.0 as f32 + 40.0)).min((r.height() - rt) / (bed.1 as f32 + 40.0)).max(0.05);
            self.center = (bed.0 / 2.0 - (rl / 2.0 / self.zoom) as f64, bed.1 / 2.0 + (rt / 2.0 / self.zoom) as f64);
            self.fitted = true;
        }
        let (c, z) = (self.center, self.zoom);
        let to = move |p: Pt| Pos2::new(r.center().x + ((p.0 - c.0) as f32) * z, r.center().y - ((p.1 - c.1) as f32) * z);
        let from = move |p: Pos2| -> Pt { (c.0 + ((p.x - r.center().x) / z) as f64, c.1 - ((p.y - r.center().y) / z) as f64) };
        let pa = ui.painter_at(r);
        let ink = self.ink(); let light = self.light();
        pa.rect_filled(r, CornerRadius::ZERO, ink.back);
        let br = Rect::from_two_pos(to((0.0, 0.0)), to(bed));
        pa.rect_filled(br, CornerRadius::ZERO, ink.bed);
        self.camera_overlay(ui.ctx(), &pa, &to, bed);
        self.draw_grid(&pa, &to, bed);
        pa.rect_stroke(br, CornerRadius::ZERO, Stroke::new(1.5, ink.edge), StrokeKind::Outside);
        if self.prefs.center_cross { let c = br.center(); let st = Stroke::new(1.0, Color32::from_rgba_unmultiplied(230, 120, 40, 140)); pa.line_segment([Pos2::new(c.x - 12.0, c.y), Pos2::new(c.x + 12.0, c.y)], st); pa.line_segment([Pos2::new(c.x, c.y - 12.0), Pos2::new(c.x, c.y + 12.0)], st); }
        // zoom and pan
        if let Some(p) = resp.hover_pos() {
            self.mouse = from(p);
            let k = ui.input(|i| i.smooth_scroll_delta().y) * if self.prefs.invert_wheel { -1.0 } else { 1.0 };
            if k != 0.0 { let before = from(p); self.zoom = (self.zoom * (k * 0.003).exp()).clamp(0.05, 200.0); let d = ((p.x - r.center().x) / self.zoom, (p.y - r.center().y) / self.zoom); self.center = (before.0 - d.0 as f64, before.1 + d.1 as f64); }
        }
        if resp.dragged_by(egui::PointerButton::Middle) || resp.dragged_by(egui::PointerButton::Secondary) || (self.pan && resp.dragged_by(egui::PointerButton::Primary)) { let d = resp.drag_delta(); self.center.0 -= (d.x / self.zoom) as f64; self.center.1 += (d.y / self.zoom) as f64; }
        let near = (8.0 / self.zoom) as f64;
        let cutting = self.plate_cuts_drag(&resp, &from, near);
        if !self.pan && !cutting { self.tool_input(ui, &resp, &to, &from); }
        // Right click: the quick menu for what is selected (the selection does not change).
        // The right-click menu opens with any tool, also when the mouse moved a little (or the button was held a
        // while) during the click; a longer right-button drag still moves the view.
        let menu = feel::right_click_up(&resp, &mut self.rpress);
        egui::Popup::menu(&resp).open_memory(if menu { Some(egui::SetOpenCommand::Bool(true)) } else if resp.clicked() { Some(egui::SetOpenCommand::Bool(false)) } else { None }).at_pointer_fixed().show(|ui| feel::tall(ui, |ui| self.canvas_menu(ui, s)));
        // A shape dragged in from the Art Library lands where it is dropped.
        if let Some(d) = resp.dnd_release_payload::<tray::ArtDrag>() { if let Some(p) = ui.input(|i| i.pointer.interact_pos()) { self.place_art(d.0, from(p)); } }
        let flash = self.flash.filter(|f| f.1.elapsed().as_secs_f32() < 1.6).map(|f| (f.0, (f.1.elapsed().as_millis() / 200) % 2 == 0));
        if flash.is_none() { self.flash = None; } else { ui.ctx().request_repaint(); }
        // shapes
        self.line_cache.resize_with(self.ed.doc.objs.len(), || None);
        let mut picked = vec![false; self.ed.doc.objs.len()];
        for &i in &self.ed.sel { if let Some(p) = picked.get_mut(i) { *p = true; } }
        for i in 0..self.ed.doc.objs.len() {
            let o = &self.ed.doc.objs[i];
            if self.ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { continue; }
            if o.opts.hide { continue; }
            if matches!(o.kind, Kind::Image { .. }) {
                // Only pictures are copied here (their pixels are shared), never the points of a shape.
                let o = o.clone();
                let Kind::Image { w, h, px, .. } = &o.kind else { continue };
                // As it will burn, except while being dragged (then the plain picture, which is quicker).
                let lay = self.ed.doc.layers[o.layer].clone();
                let burn = if self.drag.is_none() && lay.mode == Mode::Image { self.preview_texture(ui.ctx(), &o, &lay) } else { None };
                let mut me;
                // A see-through picture (Shape Properties) is drawn faded, to draw and trace over it.
                let tint = Color32::WHITE.gamma_multiply((1.0 - o.opts.see_through / 100.0).clamp(0.1, 1.0) as f32);
                match burn {
                    Some((id, b)) => {
                        me = egui::Mesh::with_texture(id);
                        for (q, uv) in [((b[0], b[3]), (0.0, 0.0)), ((b[2], b[3]), (1.0, 0.0)), ((b[2], b[1]), (1.0, 1.0)), ((b[0], b[1]), (0.0, 1.0))] { me.vertices.push(egui::epaint::Vertex { pos: to(q), uv: Pos2::new(uv.0, uv.1), color: tint }); }
                    }
                    None => {
                        me = egui::Mesh::with_texture(self.texture(ui.ctx(), *w, *h, px));
                        let (hw, hh) = (*w as f64 / 2.0, *h as f64 / 2.0);
                        for (q, uv) in [((-hw, hh), (0.0, 0.0)), ((hw, hh), (1.0, 0.0)), ((hw, -hh), (1.0, 1.0)), ((-hw, -hh), (0.0, 1.0))] { me.vertices.push(egui::epaint::Vertex { pos: to(ap(&o.at, q)), uv: Pos2::new(uv.0, uv.1), color: tint }); }
                    }
                }
                me.indices.extend([0, 1, 2, 0, 2, 3]);
                pa.add(egui::Shape::mesh(me));
            }
            let o = &self.ed.doc.objs[i];
            if self.filled && !matches!(o.kind, Kind::Image { .. }) {
                if self.fill_cache.len() < self.ed.doc.objs.len() { self.fill_cache.resize(self.ed.doc.objs.len(), None); }
                if !matches!(&self.fill_cache[i], Some((was, _)) if was == o) {
                    let rings: Rings = o.outlines().into_iter().filter(|p| p.closed && p.pts.len() > 2).map(|p| p.pts).collect();
                    let tris = if rings.iter().map(|r| r.len()).sum::<usize>() < 60_000 { shapeops::triangles(&rings) } else { vec![] };
                    self.fill_cache[i] = Some((o.clone(), tris));
                }
                if let Some((_, tris)) = &self.fill_cache[i] {
                    let fc = if o.opts.hole { hole_color(light).gamma_multiply(0.3) } else { layer_color(o.layer).gamma_multiply(0.3) };
                    let mut m = egui::Mesh::default();
                    for t in tris { let b = m.vertices.len() as u32; for p in t { m.colored_vertex(to(*p), fc); } m.add_triangle(b, b + 1, b + 2); }
                    pa.add(egui::Shape::mesh(m));
                }
            }
            let lit = flash.is_some_and(|f| f.0 == o.layer && f.1);
            let w = if lit { 4.0 } else if picked[i] { 2.6 } else { 1.4 };
            let mut col = if lit { ink.sel } else if o.opts.hole { hole_color(light) } else { feel::line_color(o.layer, light) };
            if !self.ed.doc.layers[o.layer].output { col = col.gamma_multiply(0.35); }
            let st = Stroke::new(w, col);
            screen_lines::draw(&pa, &mut self.line_cache[i], o, &to, (c, z, r.expand(10.0)), st);
        }
        if self.tool == Tool::Select && self.align_dots.is_none() {
            if let Some(b) = self.ed.bounds() {
                pa.rect_stroke(Rect::from_two_pos(to((b[0], b[1])), to((b[2], b[3]))), CornerRadius::ZERO, Stroke::new(1.0, ink.sel), StrokeKind::Outside);
                for h in handles(b) { pa.rect_filled(Rect::from_center_size(to(h), Vec2::splat(8.0)), CornerRadius::ZERO, ink.sel); }
                // Align to the last shape clicked: that shape is marked, as the others will line up with it.
                if self.prefs.align_to_last { if let Some(k) = self.ed.align_key() { let q = k.iter().map(|&i| self.ed.doc.objs[i].bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]); pa.rect_stroke(Rect::from_two_pos(to((q[0], q[1])), to((q[2], q[3]))).expand(3.0), CornerRadius::ZERO, Stroke::new(2.0, Color32::from_rgb(255, 150, 60)), StrokeKind::Middle); } }
                let t = to(((b[0] + b[2]) / 2.0, b[3])) - Vec2::new(0.0, 24.0);
                pa.circle_filled(t, 6.0, Color32::from_rgb(255, 150, 60));
            }
            if let Some((_, c)) = self.bend_dot() { pa.circle_filled(to(c), 6.0, Color32::from_rgb(60, 140, 255)); pa.circle_stroke(to(c), 6.0, Stroke::new(1.5, Color32::WHITE)); }
        }
        if let (Some(_), Some((_, _, _, paths))) = (self.trace_win, &self.trace_prev) {
            let st = Stroke::new(1.5, Color32::from_rgb(90, 200, 255));
            for p in paths { if let Some(v) = screen_lines::seen(p.pts.iter().map(|q| to(*q)), r.expand(10.0)) { pa.add(if p.closed { egui::Shape::closed_line(v, st) } else { egui::Shape::line(v, st) }); } }
        }
        self.canvas_tools_draw(&pa, &to);
        self.align_dots_draw(&pa, &to);
        self.picsel_draw(ui.ctx(), &pa, &to);
        self.trace_canvas_draw(&pa, &to);
        self.picture_measures_draw(&pa, &to);
        self.cut_draw(&pa, &to);
        self.split_guides(&pa, &to, bed);
        self.draw_guides(&pa, &to);
        self.plate_cuts_on_canvas(&pa, &to);
        self.sketch_draw(&pa, &to);
        self.debug_draw(&pa, &to);
        if let Some((n, _, h, _, _)) = &self.bend {
            let st = Stroke::new(1.0, icons::ACCENT);
            for j in 0..*n { for i in 0..*n { let p = to(h[j * n + i]); if i + 1 < *n { pa.line_segment([p, to(h[j * n + i + 1])], st); } if j + 1 < *n { pa.line_segment([p, to(h[(j + 1) * n + i])], st); } pa.circle_filled(p, 5.0, icons::ACCENT); } }
        }
        // Dragged right: a solid box picks whole shapes. Dragged left: a dashed box picks every shape it touches.
        if let Some(Drag::Box(a)) = self.drag {
            let (p, q) = (to(a), to(self.mouse));
            // Dragged right: red (wholly inside). Dragged left: green (touching). Both see-through.
            let c = if self.mouse.0 >= a.0 { ink.boxed } else { ink.crossing };
            let fill = Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 40);
            pa.rect(Rect::from_two_pos(p, q), CornerRadius::ZERO, fill, Stroke::new(1.0, c), StrokeKind::Middle);
        }
        if let Some(Drag::Draw(a)) = self.drag { if let Some(o) = self.new_shape(a, self.snap_pt(self.mouse)) { pa.add(egui::Shape::closed_line(o.outlines()[0].pts.iter().map(|q| to(*q)).collect(), Stroke::new(1.5, feel::line_color(self.layer, light)))); self.shape_measures_draw(&pa, &to, &o); } }
        if let Some(&last) = self.pen.last() {
            let nx = self.pen_next(pa.ctx());
            let mut v: Vec<Pos2> = self.pen.iter().map(|q| to(*q)).collect(); v.push(to(nx)); pa.add(egui::Shape::line(v, Stroke::new(1.5, layer_color(self.layer))));
            // Line angle: the direction of the next line, by the mouse and above the last point.
            // Line length: beside the middle of the line, on its upper side and clear of it.
            let (sa, sb) = (to(last), to(nx));
            if self.prefs.line_length && (sb - sa).length() > 3.0 {
                let g = pa.layout_no_wrap(units::len_text((nx.0 - last.0).hypot(nx.1 - last.1)), egui::FontId::proportional(13.0), Color32::WHITE);
                let rr = Rect::from_center_size(Pos2::ZERO + feel::beside_line(sa, sb, g.size() + Vec2::splat(6.0), 6.0), g.size()).expand(3.0);
                pa.rect_filled(rr, 3.0, Color32::from_black_alpha(190));
                pa.galley(rr.min + Vec2::splat(3.0), g, Color32::WHITE);
            }
            if self.prefs.line_angle && (sb - sa).length() > 3.0 {
                let t = format!("{:.1}°", feel::bearing(last, nx));
                // Above the last point; below it when the line heads up from it, so the line never runs through.
                let dot = if sb.y < sa.y - 1.0 { (sa + Vec2::new(0.0, 10.0), egui::Align2::CENTER_TOP) } else { (sa - Vec2::new(0.0, 10.0), egui::Align2::CENTER_BOTTOM) };
                for (at, al) in [(sb + Vec2::new(14.0, -14.0), egui::Align2::LEFT_BOTTOM), dot] {
                    let g = pa.layout_no_wrap(t.clone(), egui::FontId::proportional(13.0), Color32::WHITE);
                    let rr = al.anchor_size(at, g.size()).expand(3.0);
                    pa.rect_filled(rr, 3.0, Color32::from_black_alpha(190));
                    pa.galley(rr.min + Vec2::splat(3.0), g, Color32::WHITE);
                }
            }
        }
        if self.laser.is_some() && s.connected { let p = to((s.work[0], s.work[1])); let st = Stroke::new(1.5, RED); pa.line_segment([p - Vec2::new(8.0, 0.0), p + Vec2::new(8.0, 0.0)], st); pa.line_segment([p - Vec2::new(0.0, 8.0), p + Vec2::new(0.0, 8.0)], st); }
        if self.start == 2 { pa.circle_stroke(to(self.origin), 6.0, Stroke::new(2.0, Color32::from_rgb(90, 220, 120))); }
        if let (true, Some(b)) = (self.show_last, self.last_frame) { pa.add(egui::Shape::dashed_line(&[to((b[0], b[1])), to((b[2], b[1])), to((b[2], b[3])), to((b[0], b[3])), to((b[0], b[1]))], Stroke::new(1.5, Color32::from_rgb(90, 220, 120)), 6.0, 4.0)); }
        // While shapes are dragged: the keys that steady the move, along the bottom of the design.
        if matches!(self.drag, Some(Drag::Move(_))) && self.prefs.move_hints {
            let fine = ui.input(|i| i.modifiers.shift && (i.modifiers.ctrl || i.modifiers.command));
            let g = pa.layout_no_wrap(crate::lang::tr(moving::hint(&self.mv, fine)), egui::FontId::proportional(13.0), Color32::WHITE);
            let rr = Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 18.0), g.size()).expand(4.0);
            pa.rect_filled(rr, 4.0, Color32::from_black_alpha(190));
            pa.galley(rr.min + Vec2::splat(4.0), g, Color32::WHITE);
        }
        self.pieces_canvas(ui, &pa, &to, &from, &resp);
        self.draw_rulers(&pa, r, &to, &from, bed, resp.hover_pos());
    }

    /// Where the next line point goes: snapped as usual; with Line angle on, Shift turns the line to 5 degree steps
    /// and Ctrl to 10 (the same length).
    pub(super) fn pen_next(&self, ctx: &egui::Context) -> Pt {
        let p = self.snap_pt(self.mouse);
        let Some(&a) = self.pen.last() else { return p };
        if !self.prefs.line_angle { return p; }
        let (sh, ct) = ctx.input(|i| (i.modifiers.shift, i.modifiers.ctrl || i.modifiers.command));
        if ct { feel::snap_bearing(a, p, 10.0) } else if sh { feel::snap_bearing(a, p, 5.0) } else { p }
    }

    fn new_shape(&self, a: Pt, b: Pt) -> Option<Obj> {
        // Circle: dragged out from its middle.
        if self.tool == Tool::Circle {
            let r = (b.0 - a.0).hypot(b.1 - a.1);
            if r < 0.15 { return None; }
            return Some(Obj { kind: Kind::Ellipse { rx: r, ry: r }, at: [1.0, 0.0, 0.0, 1.0, a.0, a.1], layer: self.layer, group: None, locked: false, opts: Default::default() });
        }
        // Shift: a perfect circle or square, from the corner where the drag began.
        let b = if self.square && matches!(self.tool, Tool::Rect | Tool::Ellipse) { let s = (b.0 - a.0).abs().max((b.1 - a.1).abs()); (a.0 + s.copysign(b.0 - a.0), a.1 + s.copysign(b.1 - a.1)) } else { b };
        let (w, h) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
        if w.max(h) < 0.3 { return None; }
        let r = w.max(h) / 2.0;
        let kind = match self.tool { Tool::Rect if w > 0.1 && h > 0.1 => Kind::Rect { w, h, r: 0.0 }, Tool::Ellipse if w > 0.1 && h > 0.1 => Kind::Ellipse { rx: w / 2.0, ry: h / 2.0 }, Tool::Polygon => Kind::Polygon { n: self.sides, r }, Tool::Star => Kind::Star { n: self.sides, r, inner: 0.45 },
            Tool::DualStar => { let n = self.sides.max(3); let poly = |turn: f64| (0..n).map(|i| { let a = std::f64::consts::FRAC_PI_2 + turn + i as f64 * std::f64::consts::TAU / n as f64; (r * a.cos(), r * a.sin()) }).collect::<Vec<Pt>>(); Kind::Multi { paths: vec![(poly(0.0), true), (poly(std::f64::consts::PI / n as f64), true)] } }
            _ => return None };
        Some(Obj { kind, at: [1.0, 0.0, 0.0, 1.0, (a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0], layer: self.layer, group: None, locked: false, opts: Default::default() })
    }

    /// What the pointer at screen point `q` would grab with the Select tool, as a pointer shape (as `tool_input`).
    fn grab_cursor(&self, q: Pos2, to: &dyn Fn(Pt) -> Pos2) -> Option<egui::CursorIcon> {
        if self.bend_dot().is_some_and(|d| (to(d.1) - q).length() < 10.0) { return Some(egui::CursorIcon::Grab); }
        let b = self.ed.bounds()?;
        let t = to(((b[0] + b[2]) / 2.0, b[3])) - Vec2::new(0.0, 24.0);
        if self.allow[2] && (t - q).length() < 10.0 { return Some(egui::CursorIcon::Grab); }
        if self.allow[1] { if let Some(i) = handles(b).iter().position(|h| (to(*h) - q).length() < 9.0) { return Some(handle_cursor(i, self.shear && i % 2 == 1)); } }
        None
    }

    fn tool_input(&mut self, ui: &egui::Ui, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt) {
        if self.align_dots_input(ui, resp, to, from) || self.trace_canvas(ui, resp, from) || self.canvas_tools(ui, resp, from) || self.sketch_tools(ui, resp, to, from) || self.picsel_tools(ui, resp, to, from) || self.cut_tools(ui, resp, to, from) { return; }
        let left = egui::PointerButton::Primary;
        let shift = ui.input(|i| i.modifiers.shift);
        self.square = shift;
        // Shift adds to the selection; Ctrl adds or takes away (toggles).
        let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
        let press = ui.input(|i| i.pointer.press_origin());
        if self.tool == Tool::Select {
            // The pointer shows what a press there would do: resize arrows on a handle, a hand on the turn or bend dot.
            let at = if let Some(Drag::Size(i, _)) = &self.drag { Some(handle_cursor(*i, false)) } else if self.drag.is_none() { resp.hover_pos().and_then(|q| self.grab_cursor(q, to)) } else { None };
            if let Some(c) = at { ui.ctx().set_cursor_icon(c); }
        }
        if self.tool == Tool::Text {
            if resp.clicked() {
                let p = self.mouse;
                match self.ed.hit(p, (6.0 / self.zoom) as f64).filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. })) {
                    Some(i) => { self.ed.select(i, false); self.text_win = Some(i); }
                    None => {
                        let p = self.snap_pt(p);
                        let mut st = self.tstyle.clone();
                        if st.text.trim().is_empty() { st.text = "Text".into(); }
                        self.ed.add(Obj { kind: Kind::Text { style: st }, at: [1.0, 0.0, 0.0, 1.0, p.0, p.1], layer: self.layer, group: None, locked: false, opts: Default::default() });
                        self.text_win = Some(self.ed.doc.objs.len() - 1);
                        self.text_kept = true;
                    }
                }
                self.tool = Tool::Select;
            }
            return;
        }
        if self.tool == Tool::Select && resp.double_clicked() {
            // A double-click on the blue Bend dot makes the text straight again.
            if let Some((i, _)) = self.bend_dot().filter(|d| (to(d.1) - to(self.mouse)).length() < 10.0) {
                self.ed.keep();
                if let Some(Kind::Text { style }) = self.ed.doc.objs.get_mut(i).map(|o| &mut o.kind) { style.bend = 0.0; }
                return;
            }
            if let Some(i) = self.ed.hit(self.mouse, (6.0 / self.zoom) as f64).filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. })) { self.text_win = Some(i); }
        }
        if self.tool == Tool::Pen {
            if resp.clicked() {
                let p = self.snap_pt(self.mouse);
                if self.pen.len() > 2 && (to(self.pen[0]) - to(p)).length() < 10.0 { self.finish_pen(true); } else { self.pen.push(p); }
            }
            if resp.double_clicked() { self.pen.pop(); self.finish_pen(false); }
            return;
        }
        if resp.drag_started_by(left) {
            if let Some(p0) = press {
                let p = from(p0);
                self.kept = false;
                self.drag = Some(if self.tool != Tool::Select { Drag::Draw(self.snap_pt(p)) } else {
                    let dot = self.bend_dot().filter(|d| (to(d.1) - p0).length() < 10.0);
                    let grab = if let Some((i, _)) = dot { let b0 = match &self.ed.doc.objs[i].kind { Kind::Text { style } => style.bend, _ => 0.0 }; Some(Drag::Bend(i, b0, p.1)) } else { self.ed.bounds().and_then(|b| {
                        let t = to(((b[0] + b[2]) / 2.0, b[3])) - Vec2::new(0.0, 24.0);
                        if self.allow[2] && (t - p0).length() < 10.0 { let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); return Some(Drag::Turn(c, (p.1 - c.1).atan2(p.0 - c.0), 0.0)); }
                        if !self.allow[1] { return None; }
                        handles(b).iter().position(|h| (to(*h) - p0).length() < 9.0).map(|i| if self.shear && i % 2 == 1 { let h = handles(b)[i]; Drag::Shear(i == 1 || i == 5, (b[0] + b[2] - h.0, b[1] + b[3] - h.1), p) } else { Drag::Size(i, b) })
                    }) };
                    match grab {
                        Some(g) => g,
                        None => match feel::press_grabs(&self.ed, p, (6.0 / self.zoom) as f64) { Some(i) => { if !self.ed.sel.contains(&i) { self.ed.select(i, shift || ctrl); } if self.allow[0] { Drag::Move(p) } else { Drag::Box(p) } } None => Drag::Box(p) },
                    }
                });
                if let Some(Drag::Move(p)) = self.drag { self.mv = moving::Move::new(p); }
            }
        }
        if resp.dragged_by(left) {
            let m = self.mouse;
            let keep = |k: &mut bool, e: &mut Editor| if !*k { e.keep(); *k = true; };
            match self.drag {
                Some(Drag::Move(a)) => {
                    // Shift: straight; Ctrl+Shift: a tenth as far as the pointer; Enter: stay here (moving.rs).
                    let (sh, fine, enter, now) = ui.input(|i| (i.modifiers.shift, i.modifiers.shift && (i.modifiers.ctrl || i.modifiers.command), i.key_pressed(Key::Enter), i.time));
                    if enter { self.mv.locked = true; }
                    if !self.mv.locked {
                        let aim = self.mv.aim(m, fine);
                        let want = self.mv.want(aim, sh && !fine);
                        // With Snap to Grid, the shapes move in whole grid steps.
                        let d = self.centre_snap_move(self.snap_move((want.0 - self.mv.total.0, want.1 - self.mv.total.1)));
                        // Automatic guidelines: edges and middles jump into line with other shapes and the bed.
                        let alt = ui.input(|i| i.modifiers.alt);
                        let d = if fine { self.guides.clear(); d } else { let sn = self.snap(); let bed = self.machine(&sn).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed()); self.guide_move(d, bed, alt) };
                        if d.0 != 0.0 || d.1 != 0.0 { keep(&mut self.kept, &mut self.ed); self.ed.transform(&[1.0, 0.0, 0.0, 1.0, d.0, d.1]); self.mv.total = (self.mv.total.0 + d.0, self.mv.total.1 + d.1); self.drag = Some(Drag::Move((a.0 + d.0, a.1 + d.1))); }
                    }
                    self.mv.note(now, m);
                }
                Some(Drag::Shear(across, fix, last)) => {
                    keep(&mut self.kept, &mut self.ed);
                    if let Some(b) = self.ed.bounds() {
                        let m2 = if across { let hgt = (b[3] - b[1]).max(1e-6) * if last.1 >= fix.1 { 1.0 } else { -1.0 }; [1.0, 0.0, (m.0 - last.0) / hgt, 1.0, 0.0, 0.0] } else { let wid = (b[2] - b[0]).max(1e-6) * if last.0 >= fix.0 { 1.0 } else { -1.0 }; [1.0, (m.1 - last.1) / wid, 0.0, 1.0, 0.0, 0.0] };
                        self.ed.transform(&about(fix, m2));
                    }
                    self.drag = Some(Drag::Shear(across, fix, m));
                }
                Some(Drag::Turn(c, a0, done)) => {
                    // Snaps to 45 and 90 degrees when close; Shift: every 15 degrees; Alt: freehand.
                    keep(&mut self.kept, &mut self.ed);
                    let (alt, sh) = ui.input(|i| (i.modifiers.alt, i.modifiers.shift));
                    let want = feel::turn_snap((m.1 - c.1).atan2(m.0 - c.0) - a0, sh, alt);
                    let d = want - done;
                    if d.abs() > 1e-9 { self.ed.transform(&about(c, [d.cos(), d.sin(), -d.sin(), d.cos(), 0.0, 0.0])); }
                    self.drag = Some(Drag::Turn(c, a0, want));
                }
                Some(Drag::Bend(i, b0, y0)) => {
                    // Up bends like a rainbow, down like a smile: about one degree for each 1.3 pixels moved.
                    keep(&mut self.kept, &mut self.ed);
                    let want = feel::bend_for(b0, (m.1 - y0) * self.zoom as f64);
                    if let Some(Kind::Text { style }) = self.ed.doc.objs.get_mut(i).map(|o| &mut o.kind) { style.bend = want; }
                }
                Some(Drag::Size(i, b)) => {
                    keep(&mut self.kept, &mut self.ed);
                    let h = handles(b)[i];
                    let fix = (b[0] + b[2] - h.0, b[1] + b[3] - h.1);
                    let m = self.snap_pt(m);
                    let f = |now: f64, was: f64, fix: f64| if (was - fix).abs() > 1e-9 { ((now - fix) / (was - fix)).max(0.01) } else { 1.0 };
                    let (mut sx, mut sy) = (f(m.0, h.0, fix.0), f(m.1, h.1, fix.1));
                    if i % 2 == 0 && !shift { let k = sx.max(sy); sx = k; sy = k; } // corners keep proportions unless Shift
                    if i % 2 == 1 { if (h.0 - fix.0).abs() < 1e-9 || i == 1 || i == 5 { sx = 1.0; } else { sy = 1.0; } }
                    let keep_shape = self.ed.sel.iter().any(|&k| matches!(&self.ed.doc.objs[k].kind, Kind::Text { style } if !style.distort));
                    if keep_shape { let k = if (sx - 1.0).abs() > (sy - 1.0).abs() { sx } else { sy }; sx = k; sy = k; }
                    self.ed.transform(&about(fix, [sx, 0.0, 0.0, sy, 0.0, 0.0]));
                    if let Some(n) = self.ed.bounds() { self.drag = Some(Drag::Size(i, n)); }
                }
                _ => {}
            }
        }
        if resp.drag_stopped() {
            match self.drag.take() {
                Some(Drag::Move(_)) => {
                    // Steady release: a slip of the hand while letting go of the button is undone.
                    if self.prefs.steady_release {
                        if let Some(back) = self.mv.steady(ui.input(|i| i.time), self.mouse, self.zoom as f64) {
                            let d = (back.0 - self.mv.total.0, back.1 - self.mv.total.1);
                            self.ed.transform(&[1.0, 0.0, 0.0, 1.0, d.0, d.1]);
                            self.mv.total = back;
                        }
                    }
                }
                Some(Drag::Draw(a)) => if let Some(o) = self.new_shape(a, self.snap_pt(self.mouse)) { self.ed.add(o); if self.prefs.select_after_draw { self.tool = Tool::Select; } },
                Some(Drag::Box(a)) => {
                    let q = [a.0.min(self.mouse.0), a.1.min(self.mouse.1), a.0.max(self.mouse.0), a.1.max(self.mouse.1)];
                    let hit = feel::box_pick(&self.ed, q, self.mouse.0 < a.0);
                    if !shift && !ctrl { self.ed.sel.clear(); }
                    // Ctrl: each shape in the box changes (selected ones drop out). Shift: they are added.
                    let mut done: Vec<usize> = Vec::new();
                    for i in hit { if done.contains(&i) { continue; } if ctrl { self.ed.select(i, true); } else if !self.ed.sel.contains(&i) { self.ed.select(i, true); } done.extend(self.ed.group_of(i)); }
                }
                _ => {}
            }
            self.kept = false;
        } else if self.tool == Tool::Select && resp.clicked() && !self.bend_dot().is_some_and(|d| (to(d.1) - to(self.mouse)).length() < 10.0) {
            // (A click on the blue Bend dot keeps the selection: it is half of the double-click that straightens.)
            match self.ed.hit(self.mouse, (6.0 / self.zoom) as f64) {
                Some(i) => if ctrl { self.ed.select(i, true) } else if shift { if !self.ed.sel.contains(&i) { self.ed.select(i, true) } } else { self.ed.select(i, false) },
                None => if !shift && !ctrl { self.ed.sel.clear() },
            }
        }
    }
}

/// Corners are even, sides are odd, going round from the lower left.
/// The pointer over size handle `i` (see `handles`; y is up): diagonal arrows on the corners, straight ones on the
/// sides; with Shear on, the side handles slant the shape along that side.
fn handle_cursor(i: usize, shear: bool) -> egui::CursorIcon {
    use egui::CursorIcon as C;
    match (i, shear) {
        (0 | 4, _) => C::ResizeNeSw,
        (2 | 6, _) => C::ResizeNwSe,
        (1 | 5, false) | (3 | 7, true) => C::ResizeVertical,
        _ => C::ResizeHorizontal,
    }
}
fn handles(b: [f64; 4]) -> [Pt; 8] {
    let (mx, my) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    [(b[0], b[1]), (mx, b[1]), (b[2], b[1]), (b[2], my), (b[2], b[3]), (mx, b[3]), (b[0], b[3]), (b[0], my)]
}
/// Multi-File Trace: traces every picture in `dir` with the trace settings and saves "<name> traced.svg" beside
/// each one, at 96 pixels per inch. Returns (traced, skipped).
pub fn multi_trace(dir: &FsPath, s: &TraceSettings) -> (usize, usize) {
    let exts = ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"];
    let (mut done, mut skipped) = (0, 0);
    let Ok(rd) = std::fs::read_dir(dir) else { return (0, 0) };
    for e in rd.flatten().take(5000) {
        let p = e.path();
        if !p.extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x.to_ascii_lowercase().as_str())) { continue; }
        if p.file_stem().is_some_and(|n| n.to_string_lossy().ends_with(" traced")) { continue; }
        let Ok(k) = files::read(&p).and_then(|d| files::picture(&d)) else { skipped += 1; continue };
        let Kind::Image { w, h, .. } = &k else { skipped += 1; continue };
        let mm = 25.4 / 96.0;
        let (cx, cy) = (*w as f64 * mm / 2.0, *h as f64 * mm / 2.0);
        let mut ed = Editor::default();
        ed.doc.objs.push(Obj { kind: k, at: [mm, 0.0, 0.0, mm, cx, cy], layer: 0, group: None, locked: false, opts: Default::default() });
        if ed.trace(0, s, 0) == 0 { skipped += 1; continue; }
        ed.doc.objs.remove(0);
        let out = p.with_file_name(format!("{} traced.svg", p.file_stem().unwrap_or_default().to_string_lossy()));
        if files::write(&out, &files::save_svg(&ed.doc, |_| (0, 0, 0))).is_ok() { done += 1; } else { skipped += 1; }
    }
    (done, skipped)
}

fn tools_file() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("webtools.txt")) }
/// A web address BurnWorks will hand to your browser: https only, no spaces, quotes or control characters.
pub(crate) fn web_ok(url: &str) -> bool { url.starts_with("https://") && url.len() > 10 && url.len() < 2000 && !url.chars().any(|c| c.is_whitespace() || c.is_control() || "\"<>|^`{}".contains(c)) }
/// A template name Windows can save as a file: not empty, none of \ / : * ? " < > |, not a reserved device name,
/// not only dots, at most 100 characters.
fn template_name_ok(n: &str) -> bool {
    let n = n.trim();
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"];
    !n.is_empty() && n.chars().count() <= 100 && !n.chars().any(|c| "\\/:*?\"<>|".contains(c) || c.is_control()) && !n.chars().all(|c| c == '.') && !reserved.contains(&n.split('.').next().unwrap_or("").trim().to_ascii_uppercase().as_str())
}
/// Saves a project as a template in `dir` (made if needed).
fn save_template(dir: &FsPath, name: &str, data: &[u8]) -> Result<String, String> {
    if !template_name_ok(name) { return Err("That template name cannot be used as a file name.\nHow to fix it: leave out \\ / : * ? \" < > | and names such as CON or NUL.".into()); }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not make the templates folder: {e}"))?;
    files::write(&dir.join(format!("{}.bcraft", name.trim())), data).map(|_| "Saved as a template.".to_string())
}
fn load_web_tools() -> Vec<(String, String)> {
    if cfg!(test) { return vec![]; }
    tools_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().filter_map(|l| l.split_once('\t')).filter(|(_, u)| u.starts_with("https://")).map(|(n, u)| (n.to_string(), u.to_string())).take(50).collect()).unwrap_or_default()
}
fn save_web_tools(v: &[(String, String)]) {
    if cfg!(test) { return; }
    if let Some(f) = tools_file() { let _ = std::fs::create_dir_all(f.parent().unwrap()); let _ = std::fs::write(f, v.iter().map(|(n, u)| format!("{}\t{}", n.replace('\t', " "), u)).collect::<Vec<_>>().join("\n")); }
}
const IMPORT_HELP: &str = "Bringing designs in from CorelDraw, Inkscape or Illustrator:\n\n1. In your drawing program, choose File > Export (CorelDraw) or File > Save As (Inkscape).\n2. Pick SVG (best) or DXF.\n3. In CorelDraw, set the export to keep the real size (1:1) and to convert text to curves.\n4. In BurnWorks, choose File > Import and pick the file.\n\nShapes keep their size. Each line colour becomes its own layer. No add-on or macro is needed.";
fn recent_file() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("recent.txt")) }
fn load_recent() -> Vec<PathBuf> {
    if cfg!(test) { return vec![]; }
    recent_file().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).take(10).collect()).unwrap_or_default()
}
/// The Documents folder (or the user's own folder when there is none).
pub fn home() -> PathBuf { std::env::var_os("USERPROFILE").map(PathBuf::from).map(|p| { let d = p.join("Documents"); if d.is_dir() { d } else { p } }).unwrap_or_else(|| PathBuf::from(".")) }
/// The title of the window for choosing a file.
pub(crate) fn title(what: Do) -> &'static str {
    match what { Do::Model3d => "Choose a 3D model (STL) for its depth map", Do::QueueAdd => "Add a project or G-code file to the job queue", Do::Open => "Open a project", Do::Save => "Save project", Do::Import => "Import a drawing or picture", Do::Svg => "Export SVG", Do::Dxf => "Export DXF", Do::Pdf => "Export PDF", Do::PngDesign => "Export PNG picture", Do::Gcode => "Export laser file", Do::MtGcode => "Save the material test as a laser file", Do::KeysExport => "Export hotkeys", Do::KeysImport => "Import hotkeys", Do::LangOpen => "Load a language pack", Do::LangSave => "Export BurnWorks words for translating", Do::MachSave => "Save the laser's settings", Do::MachOpen => "Load saved laser settings", Do::DevExport => "Export devices", Do::DevImport => "Import devices", Do::ItGcode => "Save the interval test as a laser file", Do::MtExport => "Export material test presets", Do::MtImport => "Import material test presets", Do::Png => "Save processed picture", Do::LibSave => "Save material library", Do::LibOpen => "Load material library", Do::Csv => "Choose a CSV file", Do::Replace | Do::ReplaceFit => "Replace the picture with", Do::ListAdd => "Add a project to the File List", Do::BundleSave => "Export bundle", Do::BundleOpen => "Import bundle", Do::CamPhoto => "Choose a photo of the bed", Do::CamSave => "Save the straightened bed photo", Do::PrefsSave => "Export preferences", Do::PrefsOpen => "Import preferences", Do::Support => "Save support data (nothing is sent anywhere)", Do::RunGcode => "Choose a G-code file to run", Do::TraceFolder => "Pick any picture in the folder to trace", Do::ToolPhoto => "Choose a photo of the tools", Do::ToolEmpty => "Choose a photo of the same place without the tools", Do::ArtSave => "Save the Art Library as a file", Do::ArtOpen => "Add shapes from an Art Library file", Do::ArtAdd => "Add an SVG, DXF or STL file to the Art Library", Do::DebugLog => "Choose where to save the debug log" }
}
/// The ending added to a saved file's name.
pub(crate) fn save_ext(what: Do) -> &'static str {
    match what { Do::Save => ".bcraft", Do::Svg => ".svg", Do::Dxf => ".dxf", Do::Pdf => ".pdf", Do::PngDesign => ".png", Do::Gcode | Do::MtGcode | Do::ItGcode => ".gcode", Do::MtExport => ".bcmt", Do::KeysExport => ".bchotkeys", Do::LangSave => ".po", Do::MachSave => ".bcmachine", Do::DevExport => ".bcdevices", Do::Png => ".png", Do::LibSave => ".bclib", Do::BundleSave => ".bcbundle", Do::CamSave => ".png", Do::PrefsSave => ".bcprefs", Do::Support | Do::DebugLog => ".txt", Do::ArtSave => ".bcart", _ => "" }
}
/// Whether the window saves a file (true) or opens one.
pub(crate) fn is_saving(what: Do) -> bool { !matches!(what, Do::QueueAdd | Do::Open | Do::Import | Do::LibOpen | Do::Csv | Do::Replace | Do::ReplaceFit | Do::ListAdd | Do::BundleOpen | Do::CamPhoto | Do::PrefsOpen | Do::RunGcode | Do::TraceFolder | Do::ToolPhoto | Do::ToolEmpty | Do::ArtOpen | Do::ArtAdd | Do::MtImport | Do::MachOpen | Do::DevImport | Do::KeysImport | Do::LangOpen | Do::Model3d) }
/// The file endings each window lists.
pub(crate) fn exts(what: Do) -> &'static [&'static str] {
    match what { Do::Model3d => &["stl"], Do::QueueAdd => &["bcraft", "gcode", "nc", "gc", "ngc", "tap", "txt"], Do::Open => &["bcraft", "lbrn", "lbrn2"], Do::Save => &["bcraft"], Do::Import => &["svg", "dxf", "pdf", "ai", "lbrn", "lbrn2", "plt", "hpgl", "hgl", "gcode", "nc", "gc", "ngc", "tap", "stl", "png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif"], Do::ToolPhoto | Do::ToolEmpty => &["jpg", "jpeg", "png", "heic", "heif", "bmp", "tif", "tiff", "webp"], Do::ArtSave | Do::ArtOpen => &["bcart"], Do::ArtAdd => &["svg", "dxf", "stl"], Do::Svg => &["svg"], Do::Dxf => &["dxf"], Do::Gcode | Do::MtGcode | Do::ItGcode => &["gcode", "nc", "gc"], Do::MtExport | Do::MtImport => &["bcmt"], Do::KeysExport | Do::KeysImport => &["bchotkeys"], Do::LangOpen | Do::LangSave => &["po", "pot"], Do::MachSave | Do::MachOpen => &["bcmachine", "txt"], Do::DevExport | Do::DevImport => &["bcdevices"], Do::Png => &["png"], Do::LibSave | Do::LibOpen => &["bclib"], Do::Csv => &["csv", "txt"], Do::Replace | Do::ReplaceFit => &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif"], Do::ListAdd => &["bcraft"], Do::BundleSave | Do::BundleOpen => &["bcbundle"], Do::CamPhoto => &["png", "jpg", "jpeg", "bmp", "tif", "tiff", "webp", "heic", "heif"], Do::CamSave => &["png"], Do::PrefsSave | Do::PrefsOpen => &["bcprefs"], Do::Support => &["txt"], Do::DebugLog => &["txt", "log"], Do::RunGcode => &["gcode", "nc", "gc", "ngc", "txt"], Do::TraceFolder => &["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"], Do::Pdf => &["pdf"], Do::PngDesign => &["png"] }
}

fn places() -> Vec<(String, PathBuf)> {
    let mut v = vec![];
    if let Some(u) = std::env::var_os("USERPROFILE").map(PathBuf::from) { for n in ["Desktop", "Documents", "Downloads", "Pictures"] { let p = u.join(n); if p.is_dir() { v.push((n.to_string(), p)); } } }
    for d in 'C'..='Z' { let p = PathBuf::from(format!("{d}:\\")); if p.is_dir() { v.push((format!("{d}:"), p)); } }
    v
}
fn list(dir: &FsPath, what: Do) -> Vec<(String, bool)> {
    let want = exts(what);
    let mut v: Vec<(String, bool)> = std::fs::read_dir(dir).map(|r| r.flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with('.') || n.starts_with('$') { return None; }
        let folder = e.path().is_dir();
        (folder || e.path().extension().and_then(|x| x.to_str()).is_some_and(|x| want.contains(&x.to_ascii_lowercase().as_str()))).then_some((n, folder))
    }).take(5000).collect()).unwrap_or_default();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    v
}
/// A jog button with an arrow drawn on it. Returns true when clicked.
fn arrow_button(ui: &mut egui::Ui, dx: f32, dy: f32, enabled: bool) -> bool {
    let r = ui.add_enabled(enabled, egui::Button::new("").min_size(Vec2::new(44.0, 36.0)));
    let c = r.rect.center();
    let d = Vec2::new(dx, -dy).normalized() * 11.0;
    let col = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    ui.painter().arrow(c - d, d * 2.0, Stroke::new(2.0, col));
    r.clicked()
}
/// Plain names for the common GRBL settings.
fn grbl_name(k: u32) -> &'static str {
    match k {
        0 => "Step pulse time", 1 => "Step idle delay", 2 => "Step pulse invert", 3 => "Direction invert", 4 => "Step enable invert", 5 => "Limit pins invert", 6 => "Probe pin invert",
        10 => "Status report options", 11 => "Junction deviation", 12 => "Arc tolerance", 13 => "Report in inches", 20 => "Soft limits", 21 => "Hard limits", 22 => "Homing cycle",
        23 => "Homing direction invert", 24 => "Homing locate speed", 25 => "Homing search speed", 26 => "Homing debounce", 27 => "Homing pull-off", 30 => "Maximum power number (100%)",
        31 => "Minimum power number", 32 => "Laser mode", 100 => "X steps per mm", 101 => "Y steps per mm", 102 => "Z steps per mm", 110 => "X top speed (mm/min)", 111 => "Y top speed (mm/min)",
        112 => "Z top speed (mm/min)", 120 => "X acceleration", 121 => "Y acceleration", 122 => "Z acceleration", 130 => "X travel (bed width, mm)", 131 => "Y travel (bed height, mm)", 132 => "Z travel (mm)",
        _ => "",
    }
}

const SHAPES: [Act; 9] = [Act::ToolRect, Act::ToolCircle, Act::ToolEllipse, Act::ToolTriangle, Act::ToolPentagon, Act::ToolPolygon, Act::ToolOctagon, Act::ToolStar, Act::ToolDualStar];
const DOCKS: [Act; 4] = [Act::DockLeft, Act::DockRight, Act::DockUp, Act::DockDown];
const LICENCE: &str = "BurnWorks is free to use under the PolyForm Shield 1.0.0 license, with the additional terms in the LICENSE file in BurnWorks's program folder.\n\nIt is built with open-source parts that keep their own licenses (MIT, Apache-2.0, BSD and similar): egui and eframe for the window, serialport for USB, usvg for SVG files, image for pictures, serde for project files, and geo for shape offsetting. Their notices are in THIRD-PARTY-NOTICES.txt in the same folder.";
#[allow(dead_code)] // kept as the readable list of the original keys
const SHORTCUTS: &str = "STOP: F9 at any time, or Esc while the laser is running.\n\nFiles: Ctrl+N new, Ctrl+O open, Ctrl+S save, Ctrl+Shift+S save as, Ctrl+I import, Alt+X export, Ctrl+P print, Ctrl+Q exit\nEditing: Ctrl+Z undo, Ctrl+Shift+Z or Ctrl+Y redo, Ctrl+X/C/V cut, copy, paste, Alt+V paste in place, Ctrl+D duplicate, Del delete, Ctrl+A select all, Ctrl+Shift+I invert\nTools: Ctrl+L lines, Ctrl+R rectangle, Ctrl+E ellipse, Ctrl+T text, Ctrl+` edit nodes, Ctrl+K trim, Ctrl+Tab tabs, Alt+M measure, Alt+L position laser, Alt+O offset, Ctrl+W weld, Ctrl+B boolean assistant\nArrange: Ctrl+G group, Ctrl+U ungroup, Ctrl+Shift+H / V flip, . and , rotate 90, Alt+arrows align, Alt+Home centres, PgUp/PgDn draw order, Ctrl+Shift+N nesting\nView: Ctrl+= zoom in, Ctrl+- zoom out, Ctrl+0 fit the page, Ctrl+Shift+A zoom to selection, F12 side panels, Alt+P preview\nLaser: Alt+S start, Alt+R frame, Alt+Shift+R rubber-band frame, Ctrl+H home, Pause pauses\nArrow keys nudge 1 mm (Shift: 10 mm). Mouse wheel zooms; right or middle drag pans.\n\nEdit Hotkeys (File > Preferences) lists every command and its key.";
/// BurnWorks's version (from Cargo.toml): shown in the title bar, About, support data, the program's file
/// properties, Windows' Installed apps and the installer's name. MAJOR.MINOR.PATCH; see CHANGELOG.md.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// BurnWorks's home on GitHub: questions, feature requests, problem reports and new versions (opened in your own browser).
pub const GITHUB: &str = "https://github.com/BurnWorksApp/BurnWorks";
fn about_text() -> String { format!("BurnWorks {VERSION}\nA laser design and control program for GRBL lasers.\n\nNot tested with every laser: try each new job at low power first.\n\nFree to use under the PolyForm Shield 1.0.0 license.\n\nHome page, questions and new versions: {GITHUB}") }

fn mode_name(m: Mode) -> &'static str { match m { Mode::Line => "Line", Mode::Fill => "Fill", Mode::OffsetFill => "Outline fill", Mode::Image => "Picture" } }
fn explain(e: &MakeError) -> String {
    match e {
        MakeError::NothingToDo => "There is nothing to burn. Draw something, and check its layer is switched on.".into(),
        MakeError::BadSetting(s) => format!("The job was not made, because of this setting: {s}.\n\nHow to fix it: open that layer (double-click it in Cuts / Layers) or Laser Tools > Device Settings and change it, then try again."),
        MakeError::OffTheBed { left, bottom, right, top } => format!("The job does not fit on the bed. It would run from X {left:.1} to {right:.1} and Y {bottom:.1} to {top:.1} mm.\n\nHow to fix it: move the design onto the bed, or check Start From / Job Origin in the Laser panel. If the design is simply bigger than the bed, use Arrange > Split onto Plates: BurnWorks cuts it into pieces that each fit, one per page, with joints so they go back together."),
        MakeError::Refused(p) => format!("The job was not sent. BurnWorks's independent checker re-reads every job before it goes to the laser, and this one did something your design does not ask for (first problem: {:?}; {} problem(s) in all).\n\nHow to fix it: nothing is wrong with the laser. Undo your last change and try again; if it keeps happening, save the project and tell me, because it means the job maker has a fault, and the checker caught it.", p.first(), p.len()),
    }
}

/// The laser's state in plain words. During a job the safety code forgets the last state after every "ok" until a
/// fresh report arrives (so an old "Idle" is never trusted); that in-between moment is shown as "Running", not "Unknown".
pub fn state_word(s: &Snap) -> String {
    if s.stopped { return "Stopped".into(); }
    if !s.connected { return "Connection lost".into(); }
    if s.dot_on { return "Align dot on".into(); }
    match &s.state {
        Some(State::Idle) => "Ready".into(),
        Some(State::Run) => "Running".into(),
        Some(State::Hold) => "Paused".into(),
        Some(State::Jog) => "Jogging".into(),
        Some(State::Home) => "Homing".into(),
        Some(State::Alarm) => "ALARM".into(),
        Some(State::Door) => "Door open".into(),
        Some(State::Check) => "Check mode".into(),
        Some(State::Sleep) => "Sleeping".into(),
        Some(State::Unknown) | None => if s.busy { "Running".into() } else { "Waiting for the laser".into() },
    }
}
