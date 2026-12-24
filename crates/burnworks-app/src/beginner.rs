//! Beginner Mode: the same BurnWorks with only the everyday commands showing.
//!
//! What it is: a simpler screen for people new to laser software, only for those who choose it. Every install starts
//! in Full Mode with every tool and feature; Beginner Mode is turned on only from Window > Beginner Mode (or by
//! searching "beginner").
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

    /// The side panels that can show now, as checkboxes (Window menu and the right-click Windows menu). Beginner Mode
    /// lists only the panels it does not hide, so a closed Cuts / Layers or Laser panel can always be opened again.
    /// Turning one on also shows the side panels if F12 had hidden them.
    pub(super) fn panel_checkboxes(&mut self, ui: &mut egui::Ui) {
        for i in self.panel_choices() {
            if ui.checkbox(&mut self.panels[i], PANELS[i].0).changed() && self.panels[i] { self.show_panel(i); }
        }
        if self.side_hidden && ui.button("Show Side Panels (F12)").on_hover_text("The side panels are hidden. Show them again.").clicked() { self.side_hidden = false; }
    }
    /// The panels the Windows lists offer: all of them, or in Beginner Mode those it does not hide.
    pub(super) fn panel_choices(&self) -> Vec<usize> {
        (0..PANELS.len()).filter(|i| !(self.prefs.beginner && HIDE_PANELS.contains(i))).collect()
    }

    /// In Beginner Mode, at the right of the menu bar: the way out to Full Mode.
    pub(super) fn mode_badge(&mut self, ui: &mut egui::Ui) {
        if !self.prefs.beginner { return; }
        ui.add_space(10.0);
        ui.label(RichText::new("Beginner Mode").color(icons::ACCENT));
        if ui.button("Switch to Full Mode").on_hover_text("Show every tool, menu and panel. Window > Beginner Mode brings the simpler screen back.").clicked() { self.set_beginner(false); }
    }
}
