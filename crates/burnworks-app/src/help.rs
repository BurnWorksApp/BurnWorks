//! Help > Getting Started: a short set of chapters for a first job. Each chapter can point at the real buttons on
//! screen ("Show me"), so the help never goes out of date the way screenshots do. Also: a tip when BurnWorks starts,
//! and F1 over a button opens the help for that button. Help never sends anything to the laser.

use super::*;
use actions::{info, P_MATERIALS};

/// Something on screen a chapter can point at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Act(Act), Menu, Toolbar, Numbers, Tools, Palette, Status, Canvas, Panel(usize), Tour, Connect, Port, Practice, DevicesUse }

pub struct Chapter {
    pub title: &'static str,
    pub text: &'static str,
    /// What "Show me" points at.
    pub show: &'static [Spot],
    /// A window "Open it" opens.
    pub open: Option<Act>,
    /// F1 over these buttons opens this chapter.
    pub acts: &'static [Act],
}

use Act as A;
pub const CHAPTERS: &[Chapter] = &[
    Chapter { title: "Safety first", show: &[], open: None, acts: &[],
        text: "Before every job:\n• Wear laser glasses made for your laser's light.\n• Keep the laser's own power switch or emergency stop within reach.\n• Never leave a job running alone, and keep a fire extinguisher near.\n\nBurnWorks helps too:\n• It never sends more than 100% power.\n• It checks every job against your design before sending it.\n• A big red STOP button shows on every screen while the laser runs. F9 always stops; Esc stops while the laser runs.\n\nA software STOP cannot help if the USB cable or the laser's controller fails. That is what the power switch is for." },
    Chapter { title: "Try it with the practice laser", show: &[Spot::Panel(P_LASER)], open: None, acts: &[],
        text: "BurnWorks has a pretend laser built in. Everything works with it, but nothing is sent to any hardware, so it is the safe way to learn.\n\n1. In the Laser panel (lower right), press Connect to PRACTICE laser.\n2. The status bar at the bottom says PRACTICE LASER.\n3. Try every chapter here with it. Disconnect when you are done." },
    Chapter { title: "Connect your laser", show: &[Spot::Panel(P_LASER), Spot::Act(A::Devices)], open: Some(A::ManageDevices), acts: &[A::Devices, A::ManageDevices, A::DeviceSettings, A::MachineSettings, A::Home],
        text: "1. Plug in the USB cable and switch the laser on.\n2. In the Laser panel (lower right), press Connect to real laser. With only one USB device, BurnWorks finds it by itself; with more, choose the laser's port in the list next to Devices first (a laser usually shows as CH340 or CP210x).\n3. Or open Laser Tools > Manage Devices and press Use and connect next to your laser, or Connect next to its port under Find my laser.\n4. The Laser panel says Ready. BurnWorks reads the bed size, top speed and the 100% power value from the laser itself; nothing burns until it has them.\n5. Press Home: the head goes to its home corner.\n\nNew to BurnWorks? The orange next-step hints point at what to press. Help > Show Next-Step Hints turns them on or off." },
    Chapter { title: "A tour of the window", show: &[Spot::Tour], open: None, acts: &[A::ResetLayout, A::ToggleSidePanels, A::BeginnerMode],
        text: "Press Show me to label each part on the screen.\n\nA  Menus: every command.\nB  Main toolbar: files, undo, zoom, Preview, settings, and arranging shapes.\nC  Numbers bar: position and size of what is selected.\nD  Tools: draw, edit and shape tools.\nE  Design area: the laser's bed, with rulers in mm.\nF  Panels: Cuts / Layers, Move, Console and more above; Laser below.\nG  Colours: one per layer.\nH  Status bar: mouse position, laser state, job progress.\n\nHover over any button to see what it does. Window > Reset to Default Layout puts everything back.\n\nWant fewer buttons while you learn? Window > Beginner Mode shows only the everyday tools. Switch to Full Mode, at the top right, brings everything back." },
    Chapter { title: "Draw or import a design", show: &[Spot::Tools, Spot::Act(A::Import)], open: None, acts: &[A::ToolPen, A::ToolRect, A::ToolEllipse, A::EditText, A::Import, A::Open],
        text: "Draw with the tools on the left:\n• Draw Shape: rectangle, ellipse, polygon, star. Drag on the design. The tool stays on so you can draw more; press Esc (or the arrow tool) to go back to Select.\n• Draw Lines: click each point; click the first point again, or press Enter, to finish.\n• Text (Ctrl+T): click where it goes and type.\n\nOr bring something in: File > Import (Ctrl+I) reads SVG, DXF, PDF, STL, project files (.lbrn, .lbrn2, with their layer settings) and pictures (PNG, JPG, BMP, GIF, TIF, WebP, HEIC). You can also drag files onto the window.\n\nCtrl+Z undoes anything." },
    Chapter { title: "Moving around", show: &[Spot::Act(A::ZoomPage), Spot::Canvas], open: None, acts: &[A::ZoomPage, A::ZoomIn, A::ZoomOut, A::ZoomSelection, A::PanView],
        text: "• Mouse wheel: zoom in and out where the pointer is.\n• Drag with the middle or right mouse button: move the view.\n• Zoom to Page (toolbar) shows the whole bed again.\n• The rulers along the top and left are in mm, from the bed's 0 to its far edge.\n\nEdit > Settings has the grid size, ruler spacing, snapping to the grid and the cursor guide lines." },
    Chapter { title: "Select, move and size", show: &[Spot::Numbers, Spot::Canvas], open: None, acts: &[A::ToolSelect, A::SelectAll, A::Group, A::Ungroup, A::AlignCenters],
        text: "• Click a shape to select it; Shift-click adds more, Ctrl-click adds or takes one away. Drag a box to select several: drag to the right to pick only shapes wholly inside it (red box), or to the left to pick every shape it touches (green box). Shift + box adds; Ctrl + box flips each shape in it.\n• Right-click the design for a quick menu for what is selected: Windows, Cut, Copy, Paste, Duplicate, Delete, Group, Lock, Convert to Path, Preview, Trace Image (for pictures), Show Properties and more.\n• Drag a selected shape to move it. The arrow keys nudge it.\n• Drag the square handles to size it, and the round handle to turn it.\n• For exact numbers, type in the Numbers bar: XPos, YPos, Width, Height and Rotate, or click the small arrows beside them (1 mm a click, Ctrl 10 mm; hold to repeat), or turn the mouse wheel over the number. The padlock keeps the width and height in step.\n\nThe Arrange toolbar lines shapes up, flips and groups them." },
    Chapter { title: "Colours and layers", show: &[Spot::Palette, Spot::Panel(P_CUTS)], open: None, acts: &[],
        text: "Each colour is a layer, and each layer has its own settings, so one design can cut, score and engrave.\n\n1. Select shapes, then click a colour at the bottom: they move to that layer. New shapes go on the colour you picked last.\n2. Cuts / Layers (upper right) lists the layers in use, in the order they burn. Change a layer's speed and power right in its row (type, drag, the arrows, or the mouse wheel; 300 mm/min and 2.5% a click). Click a layer to select all its shapes; Shift-click adds another layer, or takes one away. Right-click a layer to hide or switch off layers, or to select or flash its shapes.\n3. Untick Output to skip a layer; untick Show to hide it on screen.\n\nT1 and T2 are tool layers for guides and notes. They never burn." },
    Chapter { title: "Cut settings", show: &[Spot::Panel(P_CUTS)], open: None, acts: &[],
        text: "Double-click a layer in Cuts / Layers (or press Edit) to set how it burns.\n\nA layer colour keeps the settings you give it, even after closing BurnWorks: the next design starts it the same way. To start every new design from your Make Default settings instead, turn on Edit > Settings > Load default layer settings on New or restart.\n\nMode:\n• Line: follows the lines. For cutting and scoring.\n• Fill: burns the inside of closed shapes, line by line. For engraving.\n• Outline fill: fills with rings that follow the shape.\n• Picture: for photos and pictures.\n\nSpeed is in mm per minute, power in % (never above 100%), and Passes repeats it.\n\nNot sure what to use? Make a material test (next chapters) and keep what works in the Material Library." },
    Chapter { title: "Preview", show: &[Spot::Act(A::Preview)], open: None, acts: &[A::Preview, A::OptimizeSettings],
        text: "Preview (toolbar) shows the job exactly as it will be sent: every move in order, with a slider and Play.\n\nRed lines are travel with the laser off. The window also shows how long the job will take and how far the laser burns.\n\nOptimization Settings (Laser panel) can cut inner shapes first and shorten the travel." },
    Chapter { title: "Where the job burns", show: &[Spot::Panel(P_LASER)], open: None, acts: &[A::GoOrigin],
        text: "Start From, in the Laser panel, says where on the bed the job goes:\n• Absolute Coords: where it is in the design area. What you see is where it burns.\n• Current Position: from where the head is now. The nine Job Origin dots say which point of the design sits under the head.\n• User Origin: from a spot you saved.\n\nUse Selection Origin places the job by the selected shapes only." },
    Chapter { title: "Frame", show: &[Spot::Act(A::Frame), Spot::Act(A::FrameRubber)], open: None, acts: &[A::Frame, A::FrameRubber],
        text: "Frame moves the head round the outside of the job with the laser off, so you can check the material is in the right place and big enough.\n\nFrame (rubber band) follows a tight outline round the shapes instead of a box.\n\nIf the frame would leave the bed, BurnWorks says so and sends nothing." },
    Chapter { title: "Start, pause and STOP", show: &[Spot::Act(A::Start), Spot::Act(A::Pause), Spot::Act(A::Stop)], open: None, acts: &[A::Start, A::Pause, A::Resume, A::Stop],
        text: "1. Press Start (Laser panel). BurnWorks makes the job and checks it against your design.\n2. The Start window shows the time it will take. Tick the safety checks, then START BURNING.\n3. While it runs, the status bar, the window title and the box under STOP show how far it is and the time left.\n\nPause holds the job; Resume carries on.\nSTOP (the big red button, or F9) stops at once. Afterwards press Clear the stop in the Laser panel, once the laser is safe." },
    Chapter { title: "Watch from your phone", show: &[], open: None, acts: &[],
        text: "Laser Tools > Watch from Phone shows how a job is going on a phone or tablet on the same home Wi-Fi: progress, time left, the layer, the design with the burned part in orange, the head position and the live camera.\n\n1. Tick Turn on the phone page. The first time, Windows asks about the network: tick Private networks and press Allow.\n2. On the phone, scan the code or type the address, then type the PIN.\n\nThe phone page has STOP and Pause only. It cannot start, resume, move, frame or fire the laser: do that in BurnWorks on the PC. It is not an emergency stop, because Wi-Fi can drop: stay where you can reach the laser and its power switch. It is off unless you turn it on, opens only on home network addresses, and slows down anyone guessing the PIN." },
    Chapter { title: "Job queue", show: &[], open: Some(A::JobQueue), acts: &[A::JobQueue],
        text: "Laser Tools > Job Queue lines up jobs to burn one after another: the design on screen, saved projects or G-code files, each with how many copies and a note for whoever is at the laser (\"change to 3 mm plywood\").\n\nEach job is a frozen copy taken when you add it; Refresh takes a new one.\n\nThe queue never starts a job by itself. When a job finishes it shows the next one, with its note, and waits. Start next makes and checks the job exactly as Start does and opens the Start window: nothing burns until you tick the checks and press START BURNING.\n\nSTOP pauses the queue and holds the stopped job, so it is never burned again from the start by mistake. Finish it with Continue the stopped burn, then Mark as done; or Try again." },
    Chapter { title: "Your first material test", show: &[Spot::Panel(P_MATERIALS)], open: Some(A::MaterialTest), acts: &[A::MaterialTest, A::MaterialAnalyzer, A::IntervalTest, A::FocusTest],
        text: "Every material burns differently. A material test burns a grid of small squares, each with its own power and speed, so you can see what works.\n\n1. Laser Tools > Material Test (or press Open it).\n2. Pick a preset: Diode - Cut test (slow, outlines) or Diode - Engrave test (fast, filled). Change the ranges if you like.\n3. Put a scrap of the same material on the bed, press Frame to check where it lands, then Start.\n4. When it finishes, the Material Analyzer opens. Say what each square did: cut out or not, how it looks, how deep it burned.\n5. Press Save as my recommended settings. They go in the Material Library (lower right), so next time you just pick the material.\n\nNo idea where to start? Laser Tools > Material Analyzer > Find settings has starting points for over 100 materials." },
    Chapter { title: "First project: a name tag", show: &[], open: None, acts: &[],
        text: "Try this with the practice laser first.\n\n1. Click colour 00 at the bottom. Choose Draw Shape > Rectangle and drag a box.\n2. In the Numbers bar, set Width 80 and Height 30.\n3. Click colour 01. Choose Text, click inside the box and type your name.\n4. Select both (Ctrl+A), then Align Centers on the Arrange toolbar.\n5. In Cuts / Layers, set layer 00 to Line (it cuts the tag out) and layer 01 to Fill (it engraves the name). Use the settings from your material test.\n6. Preview to check, put the material on the bed, Frame, then Start.\n\nSave it with File > Save (Ctrl+S)." },
];

pub const TIPS: &[&str] = &[
    "Hover over any button to see what it does. If it is greyed out, the hover says why and what to do.",
    "Click a layer in Cuts / Layers to select all its shapes. Shift or Ctrl-click another layer to add it, or click it again to take it away.",
    "Drag a box to the right to select shapes that are wholly inside it; drag to the left to select every shape it touches.",
    "Right-click the design for Cut, Copy, Group, Trace Image and more. The small arrows next to every number nudge it up or down.",
    "F1 over a button opens the help for it.",
    "Press F9 at any time to stop the laser.",
    "Connect to the PRACTICE laser to try anything safely. Nothing is sent to any hardware.",
    "Preview shows the job move by move, with the time it will take, before anything is burned.",
    "Frame first: the head goes round the job with the laser off, so you can check the material is in place.",
    "Each colour at the bottom is a layer with its own speed and power. One design can cut and engrave.",
    "Double-click a layer in Cuts / Layers to change how it burns.",
    "Drag with the middle or right mouse button to move the view; the mouse wheel zooms.",
    "Ctrl+Z undoes anything. Edit > Undo History goes back several steps at once.",
    "Make a material test on a scrap before a new material, and save what works in the Material Library.",
    "Drag files from Explorer onto the window to open or import them.",
    "T1 and T2 are tool layers: guides and notes you can see but that never burn.",
    "Edit > Settings sets the grid, ruler spacing, snapping and the cursor guide lines.",
    "Untick Output on a layer to leave it out of the job without deleting it.",
    "Window > Reset to Default Layout puts every toolbar and panel back where it started.",
];

/// The Help window's state.
#[derive(Default)]
pub struct Help {
    pub open: bool,
    /// 0 Getting Started, 1 Reference, 2 Tips.
    pub tab: usize,
    pub chapter: usize,
    /// Opened with F1 over this button.
    pub about: Option<Act>,
    /// "Show me": which chapter's spots, since when (seconds).
    pub show: Option<(usize, f64)>,
    /// The tip shown at start (index), while its box is open.
    pub tip: Option<usize>,
    pub tip_next: usize,
}

/// How long "Show me" keeps pointing (seconds).
const SHOW_FOR: f64 = 8.0;

/// The chapter that explains a command, if one does.
pub fn chapter_for(a: Act) -> Option<usize> { CHAPTERS.iter().position(|c| c.acts.contains(&a)) }

fn tour() -> [(Spot, &'static str); 8] {
    [(Spot::Menu, "A  Menus"), (Spot::Toolbar, "B  Main toolbar"), (Spot::Numbers, "C  Numbers bar"), (Spot::Tools, "D  Tools"),
     (Spot::Canvas, "E  Design area"), (Spot::Panel(usize::MAX), "F  Panels"), (Spot::Palette, "G  Colours (layers)"), (Spot::Status, "H  Status bar")]
}

/// The printable guide: Getting Started, the reference topics and the tips.
pub fn guide_html() -> String {
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let para = |t: &str| esc(t).split("\n\n").map(|p| format!("<p>{}</p>", p.replace('\n', "<br>"))).collect::<String>();
    let mut s = String::from("<!doctype html><meta charset=\"utf-8\"><title>BurnWorks guide</title><style>body{font-family:sans-serif;max-width:46em;margin:2em auto;line-height:1.5}h2{border-bottom:1px solid #ccc}h3{margin-bottom:.2em}</style><h1>BurnWorks guide</h1><h2>Getting Started</h2>");
    for (k, c) in CHAPTERS.iter().enumerate() { s += &format!("<h3>{}. {}</h3>{}", k + 1, esc(c.title), para(c.text)); }
    s += "<h2>Reference</h2>";
    for (h, t) in finish::GUIDE { s += &format!("<h3>{}</h3>{}", esc(h), para(t)); }
    s += "<h2>Tips</h2><ul>";
    for t in TIPS { s += &format!("<li>{}</li>", esc(t)); }
    s + "</ul>"
}

impl App {
    /// Opens the help: for the button under the mouse when there is one (F1), else where it was left.
    pub(super) fn open_help(&mut self, over: Option<Act>) {
        self.help.open = true;
        self.help.about = None;
        if let Some(a) = over {
            self.help.tab = 0;
            match chapter_for(a) { Some(c) => self.help.chapter = c, None => self.help.about = Some(a) }
        }
    }

    /// Called once when BurnWorks starts: Getting Started the very first time, a tip after that (if wanted).
    pub fn at_start(&mut self) {
        // The language chosen last time (Language menu).
        crate::lang::set(&self.prefs.lang);
        // A new version shows its release notes once (instead of the tip of the day).
        if self.notes_at_start() { return; }
        if !self.prefs.welcomed {
            self.prefs.welcomed = true;
            panels::save_json("settings.json", &self.prefs);
            // A new install starts in Full Mode, with every tool. Beginner Mode is only for those who pick it.
            self.help.open = true; self.help.tab = 0; self.help.chapter = 0;
        } else if self.prefs.tips {
            let n = panels::load_json::<usize>("tip.json") % TIPS.len();
            self.help.tip = Some(n);
            panels::save_json("tip.json", &(n + 1));
        }
    }

    /// Notes where a spot is on screen this frame (for "Show me").
    pub(super) fn spot(&mut self, s: Spot, r: Rect) { if self.spots.len() < 400 { self.spots.push((s, r)); } }

    /// Makes what a chapter points at visible (the panel's tab, the side panels).
    fn reveal(&mut self, ch: usize) {
        for s in CHAPTERS[ch].show {
            if let Spot::Panel(p) = *s {
                self.panels[p] = true; self.side_hidden = false;
                if LOWER.contains(&p) { self.tab_down = p; } else { self.tab_up = p; }
            }
            if matches!(s, Spot::Tour) { self.side_hidden = false; }
        }
    }

    pub(super) fn help_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if let Some(k) = self.help.tip { self.tip_box(ctx, k); }
        if !self.help.open { return; }
        let mut open = true;
        let mut show = false;
        let mut run = None;
        // While Show me points at things, this window stays above the pointers so they never hide its text.
        let order = if self.help.show.is_some() { egui::Order::Tooltip } else { egui::Order::Middle };
        egui::Window::new("BurnWorks Help").fits(ctx, egui::Id::unique("help")).id(egui::Id::unique("help")).order(order).open(&mut open).collapsible(false).default_pos([110.0, 175.0]).default_size([560.0, 440.0]).max_height(560.0).show(ctx, |ui| {
            ui.horizontal(|ui| for (i, t) in ["Getting Started", "Reference", "Tips"].iter().enumerate() { if ui.selectable_label(self.help.tab == i, *t).clicked() { self.help.tab = i; self.help.about = None; } });
            ui.separator();
            if let Some(a) = self.help.about {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(format!("About: {}", info(a).0)).strong());
                    let t = tips::about(a);
                    ui.label(if t.is_empty() { "This command does what its name says. Hover over it to see more." } else { t });
                    let why = self.why_off(a, s);
                    if !self.can(a, s) && !why.is_empty() { ui.label(RichText::new(format!("Greyed out now: {why}")).color(Color32::from_rgb(255, 190, 60))); }
                });
                ui.add_space(6.0);
            }
            match self.help.tab {
                0 => {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(190.0);
                            for (k, c) in CHAPTERS.iter().enumerate() { if ui.selectable_label(self.help.chapter == k, format!("{}. {}", k + 1, c.title)).clicked() { self.help.chapter = k; self.help.show = None; } }
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            let k = self.help.chapter.min(CHAPTERS.len() - 1);
                            let c = &CHAPTERS[k];
                            ui.heading(c.title);
                            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| { ui.label(c.text); });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if !c.show.is_empty() && ui.button(RichText::new("Show me").strong()).on_hover_text("Points at it on the screen for a few seconds").clicked() { show = true; }
                                if let Some(a) = c.open { if ui.button("Open it").on_hover_text(format!("Opens {}", info(a).0.trim_end_matches("..."))).clicked() { run = Some(a); } }
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.add_enabled(k > 0, egui::Button::new("Back")).clicked() { self.help.chapter = k - 1; self.help.show = None; }
                                ui.label(format!("{} of {}", k + 1, CHAPTERS.len()));
                                if ui.add_enabled(k + 1 < CHAPTERS.len(), egui::Button::new("Next")).clicked() { self.help.chapter = k + 1; self.help.show = None; }
                            });
                        });
                    });
                }
                1 => { egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| for (h, t) in finish::GUIDE { ui.label(RichText::new(*h).strong().size(15.0)); ui.label(*t); ui.add_space(6.0); }); }
                _ => {
                    egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| for t in TIPS { ui.label(format!("•  {t}")); ui.add_space(2.0); });
                    ui.separator();
                    if ui.checkbox(&mut self.prefs.tips, "Show a tip each time BurnWorks starts").changed() { panels::save_json("settings.json", &self.prefs); }
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Printable guide").on_hover_text("Opens all of it as a page in your web browser, to read or print").clicked() { run = Some(A::PdfDocs); }
                if ui.button("Feature tutorials").on_hover_text("Step-by-step pictures for the tool-tray features").clicked() { run = Some(A::Tutorials); }
            });
        });
        if show { let k = self.help.chapter; self.reveal(k); self.help.show = Some((k, ctx.input(|i| i.time))); }
        if let Some(a) = run { self.run(a, s); }
        if !open { self.help.open = false; self.help.show = None; }
    }

    /// The tip shown when BurnWorks starts, in a small box at the lower left.
    fn tip_box(&mut self, ctx: &egui::Context, k: usize) {
        let mut close = false;
        let mut next = false;
        egui::Window::new("Tip").fits(ctx, egui::Id::unique("tip")).id(egui::Id::unique("tip")).collapsible(false).resizable(false).title_bar(false).anchor(Align2::LEFT_BOTTOM, [60.0, -70.0]).show(ctx, |ui| {
            ui.set_max_width(320.0);
            ui.label(RichText::new("Tip").strong().color(icons::ACCENT));
            ui.label(TIPS[k % TIPS.len()]);
            ui.horizontal(|ui| {
                if ui.button("Next tip").clicked() { next = true; }
                if ui.button("Getting Started").clicked() { self.open_help(None); self.help.tab = 0; close = true; }
                if ui.button("Close").clicked() { close = true; }
            });
            if ui.checkbox(&mut self.prefs.tips, "Show a tip when BurnWorks starts").changed() { panels::save_json("settings.json", &self.prefs); }
        });
        if next { self.help.tip = Some((k + 1) % TIPS.len()); }
        if close { self.help.tip = None; }
    }

    /// "Show me": a pulsing outline round each thing the chapter points at, over everything but STOP.
    pub(super) fn draw_spots(&mut self, ctx: &egui::Context) {
        let Some((k, t0)) = self.help.show else { return };
        let now = ctx.input(|i| i.time);
        if now - t0 > SHOW_FOR || !self.help.open { self.help.show = None; return; }
        ctx.request_repaint();
        let pa = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("show-me")));
        let pulse = (0.5 + 0.5 * ((now - t0) * 5.0).sin()) as f32;
        let col = Color32::from_rgb(255, 150 + (60.0 * pulse) as u8, 40);
        let find = |s: Spot| -> Option<Rect> {
            if let Spot::Panel(usize::MAX) = s { return self.spots.iter().filter(|(x, _)| matches!(x, Spot::Panel(_))).map(|(_, r)| *r).reduce(|a, b| a.union(b)); }
            self.spots.iter().find(|(x, _)| *x == s).map(|(_, r)| *r)
        };
        let mark = |r: Rect, label: Option<&str>| {
            let r = r.shrink(2.0).intersect(ctx.content_rect().shrink(2.0));
            pa.rect_stroke(r, CornerRadius::same(6), Stroke::new(3.0 + 2.0 * pulse, col), StrokeKind::Middle);
            if let Some(t) = label {
                let g = pa.layout_no_wrap(t.to_string(), FontId::proportional(15.0), Color32::BLACK);
                // Narrow strips get their label beside them; the big design area at its upper right; the rest at the upper left.
                let w = g.size() + Vec2::new(12.0, 6.0);
                let min = if r.width() < 120.0 { Pos2::new(r.right() + 6.0, r.center().y - w.y / 2.0) }
                    else if r.width() > 500.0 && r.height() > 300.0 { Pos2::new(r.right() - w.x - 10.0, r.top() + 30.0) }
                    else { Pos2::new(r.left() + 8.0, (r.top() + 6.0).min(r.bottom() - w.y - 4.0)) };
                let at = Rect::from_min_size(min, w);
                pa.rect_filled(at, CornerRadius::same(4), col);
                pa.galley(at.min + Vec2::new(6.0, 3.0), g, Color32::BLACK);
            }
        };
        let mut missing = vec![];
        for s in CHAPTERS[k].show {
            if *s == Spot::Tour {
                for (t, name) in tour() { if let Some(r) = find(t) { mark(r, Some(name)); } }
                continue;
            }
            match find(*s) {
                Some(r) => mark(r, None),
                None => if let Spot::Act(a) = s { missing.push(info(*a).0); },
            }
        }
        if !missing.is_empty() {
            let r = ctx.content_rect();
            let t = format!("{} is not on screen now (its toolbar or panel is hidden). Window > Reset to Default Layout brings it back.", missing.join(", "));
            let g = pa.layout(t, FontId::proportional(14.0), Color32::BLACK, 520.0);
            let at = Rect::from_center_size(Pos2::new(r.center().x, r.bottom() - 80.0), g.size() + Vec2::new(16.0, 10.0));
            pa.rect_filled(at, CornerRadius::same(4), col);
            pa.galley(at.min + Vec2::new(8.0, 5.0), g, Color32::BLACK);
        }
    }
}
