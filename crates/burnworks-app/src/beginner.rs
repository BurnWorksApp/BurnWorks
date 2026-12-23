//! Beginner Mode: the same BurnWorks with only the everyday commands showing.
//!
//! What it is: a simpler screen for people new to laser software. A new install asks once, at the very first start,
//! whether to begin in Beginner Mode or Full Mode. People who have used BurnWorks before are never asked and stay
//! in Full Mode.
//!
//! What it does:
//! - Menus, toolbars, the tool column and the right-click menus show only the commands in `KEEP`: new, open, save,
//!   import and export; undo and the clipboard; drawing shapes, lines and text; pictures (adjust, Photo Lab, trace,
//!   bend text); the makers and product templates; lining up, grouping, merging, flipping and turning; the
//!   material, focus and kerf tests; and running a job. A menu left empty is not shown (Web Tools, Sketch, Print and
//!   Cut, Distribute, Dock and the others).
//! - The advanced side panels (Console, Macros, Pages, Variable Text, the camera panels, File List, Shape
//!   Properties) and toolbars (Arrange (long), Docking, Modes, Sketch Tools) are hidden. What you had chosen for
//!   them is kept, and they come back as they were in Full Mode.
//! - Nothing is taken away. The search box (Ctrl+F) and the keyboard shortcuts still reach every command, and
//!   designs and settings are the same in both modes. Safety is never hidden: STOP, Start, Pause, Resume, Frame and
//!   Home always show.
//! - Getting out: the "Switch to Full Mode" button at the top right (beside the search box) gives every tool, menu
//!   and panel with one click. Window > Beginner Mode, or searching "beginner" or "full mode", switches either way.
//!   The choice is remembered, and Help > Reset to Default keeps it.

use super::*;
use Act::*;

/// The commands Beginner Mode shows. Everything else is hidden from menus and toolbars (but still found by search).
pub const KEEP: &[Act] = &[
    // File
    New, Open, Import, Save, SaveAs, ExportSvg, ExportDxf, ExportPdf, ExportPng, PrintBlack, PrintColors, Exit,
    // Edit
    Undo, Redo, SelectAll, Cut, Copy, Duplicate, Paste, Delete, Settings,
    // Drawing
    ToolSelect, ToolPen, ToolRect, ToolEllipse, ToolCircle, ToolTriangle, ToolPentagon, ToolPolygon, ToolOctagon, ToolStar,
    EditNodes, EditText, Measure, ToolFreehand, ToolEraser, Offset, Weld, Union, Subtract, Intersect,
    // Pictures and text
    AdjustImage, PhotoLab, TraceImage, CropImage, PathToText, BendText,
    // Makers
    MakerBox, MakerHinge, MakerJigsaw, MakerGear, MakerSign, MakerKeychain, MakerOrnament, MakerPack, MakerKerf, MakerProduct,
    // Arrange
    Group, Ungroup, Merge, Unmerge, ToggleHole, FlipH, FlipV, Rot90Cw, Rot90Ccw,
    AlignDots, AlignCenters, AlignLeft, AlignRight, AlignTop, AlignBottom, AlignHCenter, AlignVCenter,
    GridArray, CircularArray, PushFront, PushBack, Lock, Unlock, LockToggle,
    // Laser tools
    MaterialTest, FocusTest, MaterialAnalyzer, ManageDevices, SetHomeHere,
    // Window
    BeginnerMode, ResetLayout, Preview, ZoomPage, ZoomIn, ZoomOut, ZoomSelection, ToggleFilled, ToggleSidePanels, PanView,
    // Help
    GettingStarted, QuickHelp, ShowTips, OnlineDocs, PdfDocs, Tutorials, ImportHelp, AskQuestion, RequestFeature, ReportProblem,
    NewestVersion, DebugLog, ShowPoints, Performance, SupportData, NextStepHints, About, Licence, FindCommand,
    // Running a job: never hidden
    Start, Pause, Resume, Stop, Frame, FrameRubber, Home, GoOrigin, Devices,
];

/// Side panels hidden in Beginner Mode (places in PANELS): Camera Print & Cut, Cameras / Overlays, Console,
/// File List, Macros, Pages, Shape Properties, Variable Text.
pub const HIDE_PANELS: [usize; 8] = [1, 2, 3, 6, 7, 10, 11, 12];
/// Toolbars hidden in Beginner Mode (places in BARS): Arrange (long), Docking, Modes, Sketch Tools.
pub const HIDE_BARS: [usize; 4] = [6, 8, 9, 10];

/// Whether Beginner Mode shows command `a`.
pub fn kept(a: Act) -> bool { KEEP.contains(&a) }

/// The panels and toolbars switched off for this frame, with what they were, to put back after drawing.
pub struct Hidden { panels: Vec<(usize, bool)>, bars: Vec<(usize, bool)> }

impl App {
    /// Whether command `a` is hidden from menus and toolbars right now.
    pub(super) fn hides(&self, a: Act) -> bool { self.prefs.beginner && !kept(a) }
    /// Whether every command of a list is hidden (so a button or menu holding only them is left out).
    pub(super) fn hides_all(&self, l: &[Act]) -> bool { self.prefs.beginner && l.iter().all(|&a| !kept(a)) }

    /// Beginner Mode on or off, remembered for next time.
    pub(super) fn set_beginner(&mut self, on: bool) {
        self.prefs.beginner = on;
        self.arrange = false; self.arrange_drag = None; self.main_drag = None;
        panels::save_json("settings.json", &self.prefs);
    }

    /// Before drawing: in Beginner Mode the advanced panels and toolbars are switched off for this frame.
    pub(super) fn hide_advanced(&mut self) -> Option<Hidden> {
        if !self.prefs.beginner { return None; }
        self.arrange = false;
        let h = Hidden { panels: HIDE_PANELS.iter().map(|&i| (i, self.panels[i])).collect(), bars: HIDE_BARS.iter().map(|&i| (i, self.bars[i])).collect() };
        for &(i, _) in &h.panels { self.panels[i] = false; }
        for &(i, _) in &h.bars { self.bars[i] = false; }
        Some(h)
    }
    /// After drawing: they are put back as they were, so Full Mode shows them as you left them.
    pub(super) fn show_advanced(&mut self, h: Option<Hidden>) {
        let Some(h) = h else { return };
        for (i, v) in h.panels { self.panels[i] = v; }
        for (i, v) in h.bars { self.bars[i] = v; }
    }

    /// In Beginner Mode, at the right of the menu bar: the way out to Full Mode.
    pub(super) fn mode_badge(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.beginner { return; }
        ui.add_space(10.0);
        ui.label(RichText::new("Beginner Mode").color(icons::ACCENT));
        if ui.button("Switch to Full Mode").on_hover_text("Show every tool, menu and panel. Window > Beginner Mode brings the simpler screen back.").clicked() { self.set_beginner(false); }
    }

    /// The first start of a new install: Beginner Mode or Full Mode.
    pub(super) fn mode_window(&mut self, ctx: &egui::Context) {
        if !self.mode_ask { return; }
        let mut pick = None;
        egui::Modal::new(egui::Id::unique("mode-ask")).show(ctx, |ui| {
            ui.set_max_width(440.0);
            ui.heading("Welcome to BurnWorks");
            ui.label("How would you like to start?");
            ui.add_space(8.0);
            let big = |t: &str| egui::Button::new(RichText::new(t).size(17.0)).min_size(Vec2::new(420.0, 34.0));
            if ui.add(big("Start in Beginner Mode")).clicked() { pick = Some(true); }
            ui.weak("Only the everyday tools: draw, write text, add pictures, makers and templates, line things up and burn. Fewer buttons to learn.");
            ui.add_space(8.0);
            if ui.add(big("Start in Full Mode")).clicked() { pick = Some(false); }
            ui.weak("Every tool, menu and panel, for people who know laser software.");
            ui.add_space(10.0);
            ui.label("You can switch any time: the Switch to Full Mode button at the top, or Window > Beginner Mode. Your designs and settings stay the same either way.");
        });
        if let Some(on) = pick { self.mode_ask = false; self.set_beginner(on); }
    }
}
