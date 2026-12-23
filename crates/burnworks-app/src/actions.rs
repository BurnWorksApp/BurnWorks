//! Every command in the menus, toolbars and panels, in one place.
//! A command either works now, or is shown greyed out with the stage it arrives in.

use super::*;
use eframe::egui::Key;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    // File
    New, NewPlate, NewWindow, RecentTemplates, Open, Import, ShowNotes, Save, SaveAs, SaveTemplate, SaveGcode, ExportSvg, ExportDxf, ExportPdf, ExportPng,
    ImportPrefs, ExportPrefs, OpenPrefsFolder, LoadPrefsBackup, EditHotkeys, ImportBundle, ExportBundle, PrintBlack, PrintColors,
    SaveProcessedBitmap, SaveBackgroundCapture, Exit,
    // Edit
    Undo, Redo, UndoHistory, SelectAll, InvertSelection, Cut, Copy, Duplicate, Paste, PasteInPlace, Delete,
    ConvertToPath, ConvertToBitmap, PathFromCut, ClosePath, CloseWithTolerance, AutoJoin, OptimizeShapes, DeleteDuplicates, ReverseDirection,
    SelectOpen, SelectOpenFill, SelectLayer, FlashLayer, SelectContained, SelectSmaller, SelectCircles, RefreshImage, ReplaceImage, ReplaceImageFit, Settings,
    // Tools
    ToolSelect, ToolPen, ToolRect, ToolEllipse, ToolTriangle, ToolPentagon, ToolPolygon, ToolOctagon, ToolStar, ToolDualStar,
    EditNodes, TrimShapes, AddTabs, EditText, PositionLaser, Measure, ToolKnife, ToolEraser, ToolFreehand, Barcode, Offset, RoundCorners, BlendCurves, SmoothCurve, SharedEdges, Weld, Union, Subtract, Intersect, BoolAssistant,
    CutShapes, AdjustImage, PhotoLab, TraceImage, MultiTrace, DepthMap, PathToText, BendText, MaskImage, CropImage, ResizeSlots, Warp, Deform, TangentCircle, OutlinePhoto, FingerNotch, JoiningPin, Tutorials, SplitPlates,
    // Picture selection (picsel_ui.rs)
    ToolWand, ToolBoxSel, ToolLasso, ToolPolyLasso, ToolMagnet, PicErase, PicKeep, PicInvert, PicOutline,
    // Sketch
    ToolSpline, ToolArc3, ToolSketchLine, EditSketch, ToSketch, SketchParams, SketchJoin, SketchUnsnap,
    ImportCheckup, SketchFillet, SketchChamfer, SketchTrim, SketchExtend, SketchMirror, SketchHelper,
    MakerBox, MakerHinge, MakerComb, MakerJigsaw, StencilBridges, MakerGear, MakerSign, MakerKeychain, MakerOrnament, MakerPack, MakerKerf, MakerProduct,
    // Arrange
    Group, Ungroup, AutoGroup, FlipH, FlipV, MirrorLine, Rot90Cw, Rot90Ccw, TwoPointRotate,
    AlignCenters, AlignLeft, AlignRight, AlignTop, AlignBottom, AlignHCenter, AlignVCenter, AlignDots, Merge, Unmerge, ToggleHole,
    DistHSpaced, DistHCentered, DistVSpaced, DistVCentered, MoveHTogether, MoveVTogether, Nesting, SvgNest,
    DockLeft, DockRight, DockUp, DockDown,
    MoveToLaser, MoveToCenter, MoveUL, MoveUR, MoveLL, MoveLR, MoveLeft, MoveRight, MoveTop, MoveBottom,
    LaserToCenter, LaserToUL, LaserToUR, LaserToLL, LaserToLR, LaserToTop, LaserToBottom, LaserToLeft, LaserToRight,
    JogLeft, JogRight, JogDown, JogUp, GridArray, CircularArray, CopyAlongPath, RubberBand, BreakApart, ToolCircle, FindCommand,
    PushForward, PushBackward, PushFront, PushBack, Lock, Unlock, LockToggle, SameWidth, SameHeight, MoveSelection,
    // Laser Tools
    PcWizard, PcFirst, PcSecond, PcAlign, PcAlignNoScale, PcReset, ManageCameras, RotarySetup, FocusTest, IntervalTest, MaterialTest, MaterialAnalyzer,
    CenterFinder, TaperWarp, ManageDevices, DeviceSettings, MachineSettings,
    // Web Tools
    Cuttle, MyLaserTools, UserTools,
    // Window
    ResetLayout, Preview, ZoomPage, ZoomIn, ZoomOut, ZoomSelection, ToggleFilled, ToggleSidePanels, PanView,
    // Help
    About, Licence, AskQuestion, RequestFeature, ReportProblem, GettingStarted, QuickHelp, ShowTips, OnlineDocs, PdfDocs, ImportHelp,
    SupportData, CameraHelp, NewestVersion, DebugLog, ShowPoints, Performance, NextStepHints, BeginnerMode,
    // Laser panel
    Start, Pause, Resume, Stop, Frame, FrameRubber, RunGcode, Home, SetHomeHere, GoOrigin, ShowLastPos, OptimizeSettings, Devices, JobQueue,
}

/// Name, shortcut, and when it arrives: 0 works now, 6 to 12 is that stage, 99 is left out until you say.
pub fn info(a: Act) -> (&'static str, &'static str, u8) {
    use Act::*;
    match a {
        New => ("New", "Ctrl+N", 0), NewPlate => ("New Build Plate", "", 0), NewWindow => ("New Window", "", 0), RecentTemplates => ("Recent Templates", "", 0), Open => ("Open...", "Ctrl+O", 0),
        Import => ("Import...", "Ctrl+I", 0), ShowNotes => ("Show Notes", "Ctrl+Alt+N", 0), Save => ("Save", "Ctrl+S", 0), SaveAs => ("Save As...", "Ctrl+Shift+S", 0),
        SaveTemplate => ("Save As Template...", "", 0), SaveGcode => ("Save G-code...", "Alt+Shift+L", 0), ExportSvg => ("SVG drawing...", "Alt+X", 0), ExportDxf => ("DXF drawing...", "", 0),
        ExportPdf => ("PDF document...", "", 0), ExportPng => ("PNG picture...", "", 0),
        ImportPrefs => ("Import Prefs...", "", 0), ExportPrefs => ("Export Prefs...", "", 0), OpenPrefsFolder => ("Open Prefs Folder", "", 0), LoadPrefsBackup => ("Load Prefs Backup", "", 0),
        EditHotkeys => ("Edit Hotkeys", "", 0), ImportBundle => ("Import Bundle...", "", 0), ExportBundle => ("Export Bundle...", "", 0),
        PrintBlack => ("Print (Black Only)", "Ctrl+P", 0), PrintColors => ("Print (Keep Colors)", "Ctrl+Shift+P", 0), SaveProcessedBitmap => ("Save Processed Bitmap...", "", 0),
        SaveBackgroundCapture => ("Save Background Capture...", "", 0), Exit => ("Exit", "Ctrl+Q", 0),
        Undo => ("Undo", "Ctrl+Z", 0), Redo => ("Redo", "Ctrl+Shift+Z", 0), UndoHistory => ("Undo History", "", 0), SelectAll => ("Select All", "Ctrl+A", 0),
        InvertSelection => ("Invert Selection", "Ctrl+Shift+I", 0), Cut => ("Cut", "Ctrl+X", 0), Copy => ("Copy", "Ctrl+C", 0), Duplicate => ("Duplicate", "Ctrl+D", 0),
        Paste => ("Paste", "Ctrl+V", 0), PasteInPlace => ("Paste in Place", "Alt+V", 0), Delete => ("Delete", "Del", 0),
        ConvertToPath => ("Convert to Path", "Ctrl+Shift+C", 0), ConvertToBitmap => ("Convert to Bitmap", "Ctrl+Shift+B", 0), PathFromCut => ("Generate Path from Cut", "", 0),
        ClosePath => ("Close Path", "", 0), CloseWithTolerance => ("Close Selected Paths With Tolerance", "", 0), AutoJoin => ("Auto-Join Selected Shapes", "Alt+J", 0),
        OptimizeShapes => ("Optimize Selected Shapes", "Alt+Shift+O", 0), DeleteDuplicates => ("Delete Duplicates", "Alt+D", 0), ReverseDirection => ("Reverse Shape Direction", "", 0),
        SelectOpen => ("Select Open Shapes", "", 0), SelectOpenFill => ("Select Open Shapes Set to Fill", "", 0), SelectLayer => ("Select All Shapes in Current Layer", "", 0),
        FlashLayer => ("Flash Shapes in Current Layer", "", 0), SelectContained => ("Select Contained Shapes", "", 0), SelectSmaller => ("Select Shapes Smaller Than Selected", "", 0),
        SelectCircles => ("Select Circles", "", 0), RefreshImage => ("Refresh Image", "", 0), ReplaceImage => ("Replace Image...", "", 0), ReplaceImageFit => ("Replace Image to Fit...", "", 0),
        Settings => ("Settings", "", 0),
        ToolSelect => ("Select", "", 0), ToolPen => ("Draw Lines", "Ctrl+L", 0), ToolRect => ("Rectangle", "Ctrl+R", 0), ToolEllipse => ("Ellipse", "Ctrl+E", 0),
        ToolTriangle => ("Triangle", "", 0), ToolPentagon => ("Pentagon", "", 0), ToolPolygon => ("Polygon", "", 0), ToolOctagon => ("Octagon", "", 0), ToolStar => ("Star", "", 0),
        ToolDualStar => ("Dual Star", "", 0), EditNodes => ("Edit Nodes", "Ctrl+`", 0), TrimShapes => ("Trim Shapes", "Ctrl+K", 0), AddTabs => ("Add Tabs", "Ctrl+Tab", 0), EditText => ("Edit Text", "Ctrl+T", 0),
        PositionLaser => ("Position Laser", "Alt+L", 0), Measure => ("Measure", "Alt+M", 0), ToolKnife => ("Knife", "", 0), ToolEraser => ("Eraser", "", 0), ToolFreehand => ("Freehand", "", 0), Barcode => ("Create Bar Code", "", 0), Offset => ("Offset Shapes", "Alt+O", 0), RoundCorners => ("Corner Radius...", "", 0), BlendCurves => ("Blend Curves...", "", 0), SmoothCurve => ("Smooth Curve...", "", 0), SharedEdges => ("Remove Shared Edges...", "", 0),
        Weld => ("Weld Shapes", "Ctrl+W", 0), Union => ("Boolean Union", "Alt++", 0), Subtract => ("Boolean Subtract", "Alt+-", 0), Intersect => ("Boolean Intersection", "Alt+*", 0),
        BoolAssistant => ("Boolean Assistant", "Ctrl+B", 0), CutShapes => ("Cut Shapes", "Alt+Shift+C", 0), AdjustImage => ("Adjust Image", "Alt+I", 0), PhotoLab => ("Photo Lab...", "", 0), TraceImage => ("Trace Image", "Alt+T", 0),
        MultiTrace => ("Multi-File Trace Image...", "", 0), DepthMap => ("3D Model to Depth Map...", "", 0), PathToText => ("Apply Path to Text", "", 0), BendText => ("Bend Text", "", 0), MaskImage => ("Apply Mask to Image", "", 0), CropImage => ("Crop Image", "", 0),
        ResizeSlots => ("Resize Slots in Selection", "", 0), Warp => ("Warp Selection (4 points)", "", 0), Deform => ("Deform Selection (16 points)", "", 0), TangentCircle => ("Generate Tangent Circle", "", 0),
        ToolSpline => ("Fit-Point Spline", "", 0), ToolArc3 => ("3-Point Arc", "", 0), ToolSketchLine => ("Sketch Lines", "", 0), EditSketch => ("Edit Sketch", "", 0),
        ToSketch => ("Convert to Sketch", "", 0), SketchParams => ("Sketch Parameters...", "", 0), SketchJoin => ("Join Points", "", 0), SketchUnsnap => ("Un-snap Point", "", 0), ImportCheckup => ("Import Check-up...", "", 0), SketchFillet => ("Round Corner", "", 0), SketchChamfer => ("Cut Corner", "", 0), SketchTrim => ("Trim (Sketch)", "", 0), SketchExtend => ("Extend (Sketch)", "", 0), SketchMirror => ("Mirror (Sketch)", "", 0), SketchHelper => ("Construction Line", "", 0),
        MakerBox => ("Box Maker...", "", 0), MakerHinge => ("Living Hinge...", "", 0), MakerComb => ("Kerf Test Comb...", "", 0), MakerJigsaw => ("Jigsaw Puzzle...", "", 0), StencilBridges => ("Stencil Bridges...", "", 0), MakerGear => ("Gear Maker...", "", 0), MakerSign => ("Sign Maker...", "", 0), MakerKeychain => ("Keychain Maker...", "", 0), MakerOrnament => ("Ornament Maker...", "", 0), MakerPack => ("Packaging Maker...", "", 0), MakerKerf => ("Kerf Finder...", "", 0), MakerProduct => ("Product Templates...", "", 0),
        ToolWand => ("Magic Wand", "", 0), ToolBoxSel => ("Box Select (picture)", "", 0), ToolLasso => ("Lasso", "", 0), ToolPolyLasso => ("Polygon Lasso", "", 0), ToolMagnet => ("Magnet Lasso", "", 0), PicErase => ("Erase Selected Area", "", 0),
        PicKeep => ("Keep Only Selected Area", "", 0), PicInvert => ("Invert Picture Selection", "", 0), PicOutline => ("Selection to Cut Line", "", 0),
        OutlinePhoto => ("Outline Objects from Photo...", "", 0), FingerNotch => ("Add Finger Notch", "", 0), JoiningPin => ("Add Joining Pin", "", 0), Tutorials => ("Tutorials", "", 0), SplitPlates => ("Split onto Plates...", "", 0),
        Group => ("Group", "Ctrl+G", 0), Ungroup => ("Ungroup", "Ctrl+U", 0), AutoGroup => ("Auto-Group", "", 0), FlipH => ("Flip Horizontal", "Ctrl+Shift+H", 0), FlipV => ("Flip Vertical", "Ctrl+Shift+V", 0),
        MirrorLine => ("Mirror Across Line...", "Ctrl+Shift+M", 0), Rot90Cw => ("Rotate 90° Clockwise", ".", 0), Rot90Ccw => ("Rotate 90° Counter-Clockwise", ",", 0), TwoPointRotate => ("Two-Point Rotate / Scale", "Ctrl+2", 0),
        AlignCenters => ("Align Centers", "Alt+Home", 0), AlignLeft => ("Align Left", "Alt+Left", 0), AlignRight => ("Align Right", "Alt+Right", 0), AlignTop => ("Align Top", "Alt+Up", 0), AlignBottom => ("Align Bottom", "Alt+Down", 0),
        AlignHCenter => ("Align H-Center", "Alt+PgDown", 0), AlignVCenter => ("Align V-Center", "Alt+PgUp", 0),
        AlignDots => ("Align with Dots", "L", 0), Merge => ("Merge", "Ctrl+M", 0), Unmerge => ("Unmerge", "Ctrl+Shift+U", 0), ToggleHole => ("Make Hole / Make Solid", "H", 0),
        DistHSpaced => ("Distribute H-Spaced", "", 0), DistHCentered => ("Distribute H-Centered", "", 0), DistVSpaced => ("Distribute V-Spaced", "", 0), DistVCentered => ("Distribute V-Centered", "", 0),
        MoveHTogether => ("Move H-Together", "Alt+Shift+H", 0), MoveVTogether => ("Move V-Together", "Alt+Shift+V", 0), Nesting => ("Nesting", "Ctrl+Shift+N", 0), SvgNest => ("Nest Shapes (opens the built-in Nesting)", "", 0),
        DockLeft => ("Dock Left", "", 0), DockRight => ("Dock Right", "", 0), DockUp => ("Dock Up", "", 0), DockDown => ("Dock Down", "", 0),
        MoveToLaser => ("Move to Laser Position", "", 0), MoveToCenter => ("Move to Page Center", "", 0), MoveUL => ("Move to Upper Left", "", 0), MoveUR => ("Move to Upper Right", "", 0),
        MoveLL => ("Move to Lower Left", "", 0), MoveLR => ("Move to Lower Right", "", 0), MoveLeft => ("Move to Left", "", 0), MoveRight => ("Move to Right", "", 0), MoveTop => ("Move to Top", "", 0), MoveBottom => ("Move to Bottom", "", 0),
        LaserToCenter => ("Move Laser to Selection Center", "", 0), LaserToUL => ("Move Laser to Upper Left of Selection", "", 0), LaserToUR => ("Move Laser to Upper Right of Selection", "", 0),
        LaserToLL => ("Move Laser to Lower Left of Selection", "", 0), LaserToLR => ("Move Laser to Lower Right of Selection", "", 0), LaserToTop => ("Move Laser to Top of Selection", "", 0),
        LaserToBottom => ("Move Laser to Bottom of Selection", "", 0), LaserToLeft => ("Move Laser to Left of Selection", "", 0), LaserToRight => ("Move Laser to Right of Selection", "", 0),
        JogLeft => ("Jog Laser Left", "Ctrl+Alt+[", 0), JogRight => ("Jog Laser Right", "Ctrl+Alt+]", 0), JogDown => ("Jog Laser Down", "Ctrl+Shift+[", 0), JogUp => ("Jog Laser Up", "Ctrl+Shift+]", 0),
        GridArray => ("Grid / Array...", "", 0), CircularArray => ("Circular Array...", "", 0), CopyAlongPath => ("Copy Along Path...", "", 0), RubberBand => ("Create rubber band outline from selection", "", 0),
        BreakApart => ("Break Apart", "Alt+B", 0), ToolCircle => ("Circle", "", 0), FindCommand => ("Find a Command or Setting...", "Ctrl+F", 0), PushForward => ("Push Forward in Draw Order", "PgUp", 0), PushBackward => ("Push Backward in Draw Order", "PgDown", 0),
        PushFront => ("Push to Front", "Ctrl+PgUp", 0), PushBack => ("Push to Back", "Ctrl+PgDown", 0), Lock => ("Lock Selected Shapes", "", 0), Unlock => ("Unlock Selected Shapes", "", 0), LockToggle => ("Lock / Unlock", "Ctrl+Alt+L", 0),
        SameWidth => ("Make Same Width", "", 0), SameHeight => ("Make Same Height", "", 0), MoveSelection => ("Move Selection...", "", 0),
        PcWizard => ("Start Wizard", "Alt+0", 0), PcFirst => ("Set First Target Position", "Alt+1", 0), PcSecond => ("Set Second Target Position", "Alt+2", 0), PcAlign => ("Align Output to Targets", "Alt+3", 0),
        PcAlignNoScale => ("Align Output to Targets (no scaling)", "Alt+4", 0), PcReset => ("Reset Print and Cut", "", 0), ManageCameras => ("Manage Cameras", "", 0),
        RotarySetup => ("Rotary Setup", "Ctrl+Shift+R", 0), FocusTest => ("Focus Test...", "", 0), IntervalTest => ("Interval Test...", "", 0), MaterialTest => ("Material Test...", "", 0), MaterialAnalyzer => ("Material Analyzer...", "", 0),
        CenterFinder => ("Center Finder", "", 0), TaperWarp => ("Taper Warp...", "", 0), ManageDevices => ("Manage Devices", "Alt+Shift+D", 0), DeviceSettings => ("Device Settings", "", 0), MachineSettings => ("Machine Settings", "", 0),
        Cuttle => ("Cuttle", "", 0), MyLaserTools => ("My Laser Tools", "", 0), UserTools => ("Manage User Tools...", "", 0),
        ResetLayout => ("Reset to Default Layout", "", 0), Preview => ("Preview", "Alt+P", 0), ZoomPage => ("Zoom to Page", "Ctrl+0", 0), ZoomIn => ("Zoom In", "Ctrl+=", 0),
        ZoomOut => ("Zoom Out", "Ctrl+-", 0), ZoomSelection => ("Zoom to Selection", "Ctrl+Shift+A", 0), ToggleFilled => ("Toggle Wireframe / Filled", "Alt+Shift+W", 0), ToggleSidePanels => ("Toggle Side Panels", "F12", 0),
        PanView => ("Pan / Drag View", "", 0),
        About => ("About BurnWorks", "", 0), Licence => ("Licence and Third-Party Notices", "", 0), AskQuestion => ("Support AskQuestion", "", 99), RequestFeature => ("Submit Feature Request", "", 0),
        ReportProblem => ("Report a Problem (GitHub)", "", 0), GettingStarted => ("Getting Started", "", 0), QuickHelp => ("Help for the Button Under the Mouse", "F1", 0), ShowTips => ("Tips", "", 0), OnlineDocs => ("Documentation", "", 0), PdfDocs => ("Printable Documentation", "", 0),
        ImportHelp => ("Bringing In Designs from Other Programs", "", 0), SupportData => ("Make a Support File...", "", 0),
        CameraHelp => ("Camera Selection Help", "", 0), NewestVersion => ("Update BurnWorks...", "", 0), DebugLog => ("Enable Debug Log...", "", 0),
        ShowPoints => ("Show Shape Points", "", 0), Performance => ("Performance", "", 0), NextStepHints => ("Show Next-Step Hints", "", 0), BeginnerMode => ("Beginner Mode", "", 0),
        Start => ("Start", "Alt+S", 0), Pause => ("Pause", "Pause", 0), Resume => ("Resume", "", 0), Stop => ("Stop", "F9", 0), Frame => ("Frame", "Alt+R", 0), FrameRubber => ("Frame (rubber band)", "Alt+Shift+R", 0),
        RunGcode => ("Run G-code...", "", 0), JobQueue => ("Job Queue...", "", 0), Home => ("Home", "Ctrl+H", 0), SetHomeHere => ("Set Home Here", "", 0), GoOrigin => ("Go to Origin", "", 0), ShowLastPos => ("Show Last Position", "", 0), OptimizeSettings => ("Optimization Settings", "", 0), Devices => ("Devices", "", 0),
    }
}

// Your own shortcuts (File > Preferences > Edit Hotkeys): (command id, key). Empty key: no shortcut.
// Kept per thread: the window (and each test) has its own.
thread_local! { static KEYS: std::cell::RefCell<Vec<(String, String)>> = const { std::cell::RefCell::new(Vec::new()) }; }
pub fn set_keys(v: &[(String, String)]) { KEYS.with(|k| *k.borrow_mut() = v.to_vec()); }
/// Commands whose keys cannot be changed: STOP (F9) for safety, and Windows' own copy, cut and paste.
pub fn fixed_key(a: Act) -> bool { matches!(a, Act::Stop | Act::Copy | Act::Cut | Act::Paste) }
pub fn act_id(a: Act) -> String { format!("{a:?}") }
/// The key for a command, as shown in the menus (empty when it has none): yours if you changed it.
pub fn key(a: Act) -> String {
    if !fixed_key(a) { if let Some(v) = KEYS.with(|k| k.borrow().iter().find(|(id, _)| *id == act_id(a)).map(|x| x.1.clone())) { return v; } }
    info(a).1.to_string()
}
fn key_of(a: Act) -> String { key(a) }
/// A key press as text in the same form as the table ("Ctrl+Shift+H", "F5", "PgUp"), or None for keys BurnWorks
/// does not use as shortcuts. `parse_key` reads it back.
pub fn key_text(ctrl: bool, alt: bool, shift: bool, k: Key) -> Option<String> {
    let name = match k {
        Key::Delete => "Del".to_string(), Key::ArrowLeft => "Left".into(), Key::ArrowRight => "Right".into(), Key::ArrowUp => "Up".into(), Key::ArrowDown => "Down".into(),
        Key::PageUp => "PgUp".into(), Key::PageDown => "PgDown".into(), Key::Home => "Home".into(), Key::Tab => "Tab".into(), Key::Pause => "Pause".into(),
        Key::Backtick => "`".into(), Key::OpenBracket => "[".into(), Key::CloseBracket => "]".into(), Key::Period => ".".into(), Key::Comma => ",".into(),
        Key::Equals => "=".into(), Key::Minus => "-".into(), Key::Plus => "+".into(),
        Key::Escape | Key::Enter | Key::Space | Key::Backspace => return None,
        other => other.name().to_string(),
    };
    if !ctrl && !alt && name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() { return None; } // plain letters are for typing
    let mut s = String::new();
    if ctrl { s += "Ctrl+"; } if alt { s += "Alt+"; } if shift { s += "Shift+"; }
    s += &name;
    parse_key(&s).map(|_| s)
}

/// Reads a key like "Ctrl+Shift+H", "Alt++" or "PgUp": (ctrl, alt, shift, key). None if egui has no such key.
pub fn parse_key(k: &str) -> Option<(bool, bool, bool, Key)> {
    if k.is_empty() { return None; }
    let (mods, last) = if let Some(m) = k.strip_suffix("++") { (m, "+") } else { match k.rsplit_once('+') { Some((m, l)) if !l.is_empty() => (m, l), _ => ("", k) } };
    let has = |m: &str| mods.split('+').any(|x| x == m);
    let (mut shift, key) = (has("Shift"), match last {
        "Del" => Key::Delete, "Left" => Key::ArrowLeft, "Right" => Key::ArrowRight, "Up" => Key::ArrowUp, "Down" => Key::ArrowDown,
        "PgUp" => Key::PageUp, "PgDown" => Key::PageDown, "Home" => Key::Home, "Tab" => Key::Tab, "Pause" => Key::Pause,
        "`" => Key::Backtick, "[" => Key::OpenBracket, "]" => Key::CloseBracket, "." => Key::Period, "," => Key::Comma,
        "=" => Key::Equals, "-" => Key::Minus, "+" => Key::Plus, "*" => Key::Num8,
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9][(d.as_bytes()[0] - b'0') as usize],
        other => Key::from_name(other)?,
    });
    if last == "*" { shift = true; }
    Some((has("Ctrl"), has("Alt"), shift, key))
}
pub fn later(stage: u8) -> String {
    match stage {
        99 => "Left out by your choice (it links to an outside online service).".into(),
        s => format!("Coming in Stage {s}: {}.", match s { 6 => "design tools", 7 => "job tools", 8 => "device", 9 => "rotary and Z", 10 => "camera", 11 => "real tests", _ => "finish" }),
    }
}

/// Toolbar and panel names, as the Window menu lists them.
pub const BARS: [&str; 11] = ["Main", "Numeric Edits", "Creation Tools", "Text Options", "Modifiers", "Arrange", "Arrange (long)", "Color Palette", "Docking", "Modes", "Sketch Tools"];
pub const BARS_ON: [bool; 11] = [true, true, true, true, true, true, false, true, true, true, true];
pub const PANELS: [(&str, u8); 13] = [("Art Library", 0), ("Camera Print & Cut", 0), ("Cameras / Overlays", 0), ("Console", 0), ("Cuts / Layers", 0), ("Laser", 0), ("File List", 0), ("Macros", 0), ("Material Library", 0), ("Move", 0), ("Pages", 0), ("Shape Properties", 0), ("Variable Text", 0)];
pub const PANELS_ON: [bool; 13] = [false, false, true, true, true, true, false, true, true, true, true, false, true];
pub const P_CONSOLE: usize = 3;
pub const P_CUTS: usize = 4;
pub const P_LASER: usize = 5;
pub const P_MATERIALS: usize = 8;
pub const P_MOVE: usize = 9;
/// Lower dock group, and the upper group in tab order: the panels used while burning go below, design ones above.
pub const LOWER: [usize; 4] = [P_LASER, P_MOVE, P_MATERIALS, P_CONSOLE];
pub const UPPER: [usize; 9] = [P_CUTS, 11, 7, 2, 12, 10, 0, 6, 1];

/// Writes docs/FEATURES.md: every command and where it stands. Run with `cargo test -- --ignored features_list`.
#[cfg(test)]
/// Each command is listed once (the hotkey editor and the menus check list them all).
#[test]
fn every_command_listed_once() {
    for (i, a) in ALL_ACTS.iter().enumerate() { assert!(!ALL_ACTS[..i].contains(a), "{} is listed twice", info(*a).0); }
}

#[test]
#[ignore]
fn features_list() {
    let mut t = String::from("# Every function, and where it stands\n\nMade from the program itself (actions.rs), so it always matches the menus. \"Works\" means usable now (tested on the practice laser); a stage number means it arrives in that stage; \"Left out\" was your choice.\n\n| Function | Status |\n|---|---|\n");
    let (mut now, mut later_n, mut out) = (0, 0, 0);
    for &a in ALL_ACTS {
        let (n, _, st) = info(a);
        let s = match st { 0 => { now += 1; "Works".to_string() } 99 => { out += 1; "Left out (your choice)".into() } x => { later_n += 1; format!("Stage {x}") } };
        t += &format!("| {n} | {s} |\n");
    }
    t += &format!("\n**Totals:** {now} work now, {later_n} coming in later stages, {out} left out by your choice (links to outside online services).\n\n");
    t += &format!("## Layer and shape settings (BurnWorks {})\n\nAll work now; each is checked on the practice laser (ID in docs/OUTPUT-CHECKLIST.md).\n\n| Setting | Check |\n|---|---|\n", env!("CARGO_PKG_VERSION"));
    for (n, id) in [("Speed, power, passes, air assist, Constant Power", "B1-B3, B12, A5"), ("Kerf offset, perforation, tabs, Tab Cut Power", "B4-B6, K3"), ("Overcut, lead-in and lead-out", "B15, B16"), ("Layer output switch and priority, tool layers T1/T2", "B10, B11, B13"), ("Z offset and Z step per pass", "B14"),
        ("Fill: interval, angle, cross-hatch, angle step, bi-directional, overscan, all at once / one by one", "C1-C9"), ("Flood Fill", "K5"), ("Ramped edges (stamps)", "K6"), ("Offset fill", "D1"),
        ("Pictures: 11 dither modes, grayscale min/max power, threshold, negative, pass-through, adjustments, interval, overscan", "E1-E22"), ("Pictures: scanning offset, dot width, scan angle", "E23, E24, K4"),
        ("Sub-layers (up to 5 per layer)", "K1"), ("Per-shape Cut Order Priority and Power Scale", "K2"), ("Device start and end G-code (laser-off commands only)", "K7"), ("Millimetres or inches (display only)", "K8"), ("Shape smoothing (Optimize Selected Shapes)", "K9")] {
        t += &format!("| {n} | {id} |\n");
    }
    t += "\nPanels: Cuts / Layers, Move, Console, Laser, Macros, Material Library, Cameras / Overlays, Variable Text, Pages, Shape Properties, Art Library, File List. Not built yet: timed pauses (cut-through power, Dot mode), which wait for the real-laser checks (Stage 11).\n";
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/FEATURES.md"), t).unwrap();
}

impl App {
    /// The "Select ..." finders never pick shapes on hidden layers: you cannot see them, so a following Delete or
    /// move would change them unseen.
    fn drop_hidden(&mut self) {
        let hidden = self.ed.doc.hidden.clone();
        self.ed.sel.retain(|&i| !hidden.get(self.ed.doc.objs[i].layer).copied().unwrap_or(false));
    }
    /// The bed size typed in Settings, or 400 x 400 mm.
    pub(super) fn bed_typed(&self) -> (f64, f64) { if self.prefs.bed_w > 0.0 && self.prefs.bed_h > 0.0 { (self.prefs.bed_w, self.prefs.bed_h) } else { (400.0, 400.0) } }
    pub(super) fn bed(&self, s: &Snap) -> (f64, f64) { self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed()) }
    fn sel_point(&self, x: f64, y: f64) -> Option<Pt> { self.ed.bounds().map(|b| (b[0] + (b[2] - b[0]) * x, b[1] + (b[3] - b[1]) * y)) }
    /// Moves the laser head (laser off) to a bed position, if it is idle and the spot is on the bed.
    /// Jogs the head to a spot on the bed, laser off. True if the move was sent.
    pub(super) fn head_to(&mut self, p: Pt, s: &Snap) -> bool {
        let Some(l) = &self.laser else { return false };
        let bed = self.bed(s);
        if p.0 < 0.0 || p.1 < 0.0 || p.0 > bed.0 || p.1 > bed.1 { self.message = Some("That spot is off the bed.".into()); return false; }
        l.send(format!("$J=G90 G21 X{:.2} Y{:.2} F{:.0}", p.0, p.1, self.jog_speed));
        true
    }
    pub(super) fn jog_by(&self, dx: f64, dy: f64) { if let Some(l) = &self.laser { l.send(format!("$J=G91 G21 X{:.2} Y{:.2} F{:.0}", dx, dy, self.jog_speed)); } }
    fn moving_ok(&self, s: &Snap) -> bool { self.laser.is_some() && s.connected && !s.stopped && matches!(s.state, Some(State::Idle | State::Jog)) }

    /// Whether a command can be used right now.
    pub(super) fn can(&self, a: Act, s: &Snap) -> bool {
        use Act::*;
        let n = self.ed.sel.len();
        let pic = self.one_picture().is_some();
        match a {
            Undo => self.ed.can_undo(), Redo => self.ed.can_redo(),
            Cut | Copy | Duplicate | Delete | Group | Ungroup | FlipH | FlipV | Rot90Cw | Rot90Ccw | Lock | Unlock | LockToggle | PushForward | PushBackward | PushFront | PushBack
            | ReverseDirection | MoveToCenter | MoveUL | MoveUR | MoveLL | MoveLR | MoveLeft | MoveRight | MoveTop | MoveBottom | DockLeft | DockRight | DockUp | DockDown
            | SelectContained | SelectSmaller | ZoomSelection | MoveSelection => n > 0,
            ClosePath => self.ed.sel.iter().any(|&i| is_open(&self.ed.doc.objs[i])),
            Weld | CutShapes | CopyAlongPath | PathToText | MaskImage | CropImage => n > 1,
            TangentCircle => n == 3,
            BendText => self.ed.sel.iter().any(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. }) && !self.ed.doc.objs[i].locked),
            ToSketch => self.ed.sel.iter().any(|&i| !matches!(self.ed.doc.objs[i].kind, Kind::Image { .. } | Kind::Sketch { .. })),
            EditSketch | SketchParams => self.sketch_pick().is_some(),
            SketchJoin => self.sk_can_join(),
            ImportCheckup => !self.ed.doc.objs.is_empty(),
            SketchFillet | SketchChamfer => self.sk_corners().is_some(),
            SketchTrim | SketchExtend => self.sketch_pick().is_some(),
            SketchMirror => self.sk_mirror_ok(),
            SketchHelper => self.tool == Tool::SketchEdit && self.sketch_pick().is_some() && !self.sk.ents.is_empty(),
            SketchUnsnap => self.sk_can_unsnap(),
            ResizeSlots | Nesting | SvgNest | ConvertToBitmap | Warp | Deform | PathFromCut => n > 0,
            Union | Subtract | Intersect | BoolAssistant => n == 2,
            SharedEdges => n > 1,
            Offset | RoundCorners | BlendCurves | SmoothCurve | ConvertToPath | CloseWithTolerance | AutoJoin | OptimizeShapes | RubberBand | GridArray | CircularArray | MirrorLine => n > 0,
            BreakApart => self.ed.sel.iter().any(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Multi { .. })),
            AlignCenters | AlignLeft | AlignRight | AlignTop | AlignBottom | AlignHCenter | AlignVCenter | MoveHTogether | MoveVTogether | SameWidth | SameHeight | AlignDots | Merge => n > 1,
            Unmerge => self.ed.has_merged(),
            ToggleHole => n > 0,
            DistHSpaced | DistHCentered | DistVSpaced | DistVCentered => n > 2,
            AdjustImage | TraceImage => pic,
            PhotoLab => self.ed.sel.iter().any(|&i| matches!(self.ed.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Image { .. }))),
            ToolWand | ToolBoxSel | ToolLasso | ToolPolyLasso | ToolMagnet => self.picsel_target().is_some(),
            PicErase | PicKeep | PicInvert | PicOutline => self.picsel_live().is_some(),
            MoveToLaser => n > 0 && self.laser.is_some() && s.connected,
            LaserToCenter | LaserToUL | LaserToUR | LaserToLL | LaserToLR | LaserToTop | LaserToBottom | LaserToLeft | LaserToRight => n > 0 && self.moving_ok(s),
            JogLeft | JogRight | JogDown | JogUp | GoOrigin => self.moving_ok(s),
            Home => self.idle(s) && Self::homing_on(s),
            RunGcode => self.idle(s),
            SetHomeHere => self.idle(s) && Self::zero_can_be_set(s),
            Start => self.can_start(s),
            Frame | FrameRubber => self.can_start(s) && self.rotary == 0,
            SaveProcessedBitmap | ReplaceImage | ReplaceImageFit | RefreshImage => self.one_picture().is_some(),
            SaveBackgroundCapture => self.cam.overlay.is_some(),
            PcFirst | PcSecond => self.laser.is_some(),
            ShowLastPos => self.last_frame.is_some(),
            // During a job the state is cleared after every line (only a fresh status counts), so "busy and not
            // already held" is what decides Pause, not a Run report.
            Pause => s.busy && !s.stopped && !matches!(s.state, Some(State::Hold | State::Alarm)),
            Resume => matches!(s.state, Some(State::Hold)),
            Stop => self.laser.is_some(),
            MachineSettings => true,
            _ => true,
        }
    }

    /// Whether a tool or toggle is on (None for plain commands).
    pub(super) fn checked(&self, a: Act) -> Option<bool> {
        use Act::*;
        let poly = |n: u32| self.tool == Tool::Polygon && self.sides == n;
        Some(match a {
            ToolSelect => self.tool == Tool::Select, ToolPen => self.tool == Tool::Pen, ToolRect => self.tool == Tool::Rect, ToolEllipse => self.tool == Tool::Ellipse, ToolCircle => self.tool == Tool::Circle,
            ToolTriangle => poly(3), ToolPentagon => poly(5), ToolOctagon => poly(8), ToolPolygon => self.tool == Tool::Polygon && ![3, 5, 8].contains(&self.sides),
            ToolStar => self.tool == Tool::Star, EditText => self.tool == Tool::Text, EditNodes => self.tool == Tool::Nodes, PositionLaser => self.tool == Tool::PositionLaser, Warp => self.tool == Tool::Warp, Deform => self.tool == Tool::Deform, TrimShapes => self.tool == Tool::Trim, AddTabs => self.tool == Tool::Tabs, Measure => self.tool == Tool::Measure, ToolKnife => self.tool == Tool::Knife, ToolEraser => self.tool == Tool::Eraser, ToolFreehand => self.tool == Tool::Freehand, TwoPointRotate => self.tool == Tool::TwoPoint, ToolDualStar => self.tool == Tool::DualStar, ToolWand => self.tool == Tool::Wand, ToolBoxSel => self.tool == Tool::BoxSel, ToolLasso => self.tool == Tool::Lasso, ToolPolyLasso => self.tool == Tool::PolyLasso, ToolMagnet => self.tool == Tool::Magnet, ToolSpline => self.tool == Tool::Spline, ToolArc3 => self.tool == Tool::Arc3, ToolSketchLine => self.tool == Tool::SketchLine, EditSketch => self.tool == Tool::SketchEdit, SketchTrim => self.tool == Tool::SketchTrim, SketchExtend => self.tool == Tool::SketchExtend, ToggleFilled => self.filled, ShowLastPos => self.show_last, PcAlign => self.pc_mode == 1, PcAlignNoScale => self.pc_mode == 2, DebugLog => self.debug_log, ShowPoints => self.debug_draw, Performance => self.win_stats, PanView => self.pan, ToggleSidePanels => !self.side_hidden, AlignDots => self.align_dots.is_some(), BeginnerMode => self.prefs.beginner,
            _ => return None,
        })
    }

    pub(super) fn pick(&mut self, t: Tool, sides: Option<u32>) { self.finish_pen(false); self.sk.clicks.clear(); self.tool = t; if let Some(n) = sides { self.sides = n; } }

    /// Does a command.
    pub(super) fn run(&mut self, a: Act, s: &Snap) {
        use Act::*;
        if info(a).2 != 0 || !self.can(a, s) { return; }
        let bed = self.bed(s);
        match a {
            New => self.leave(After::New), NewPlate => self.plates.want = Some(build_plates::Want::New),
            NewWindow => { if let Ok(p) = std::env::current_exe() { if let Err(e) = std::process::Command::new(p).spawn() { self.message = Some(format!("Could not open a new window: {e}")); } } }
            Open => self.leave(After::Open), Import => self.browse(Do::Import, None), Save => self.save(None), SaveAs => self.browse(Do::Save, None),
            SaveGcode => self.browse(Do::Gcode, None), ExportSvg => self.browse(Do::Svg, None), ExportDxf => self.browse(Do::Dxf, None), ExportPdf => self.open_export(Do::Pdf, bed), ExportPng => self.open_export(Do::PngDesign, bed), Exit => self.leave(After::Quit),
            Undo => self.ed.undo(), Redo => self.ed.redo(), SelectAll => self.ed.select_all(), InvertSelection => self.ed.invert_selection(),
            Cut => self.cut(), Copy => self.ed.copy(), Duplicate => self.ed.duplicate(), Paste => if self.ed.clip_empty() { self.paste_from_windows(s); } else { self.ed.paste(5.0); }, PasteInPlace => self.ed.paste(0.0), Delete => self.ed.delete(),
            ClosePath => self.ed.close_paths(), ReverseDirection => self.ed.reverse(),
            DeleteDuplicates => { let n = self.ed.delete_duplicates(); self.message = Some(if n == 0 { "No duplicates found.".into() } else { format!("Removed {n} duplicate shape(s).") }); }
            SelectOpen => { self.ed.select_where(is_open); self.drop_hidden(); }
            SelectOpenFill => { let l = self.ed.doc.layers.clone(); self.ed.select_where(|o| is_open(o) && matches!(l[o.layer].mode, Mode::Fill | Mode::OffsetFill)); self.drop_hidden(); }
            SelectLayer => { let k = self.layer; self.ed.select_where(|o| o.layer == k); }
            FlashLayer => self.flash = Some((self.layer, std::time::Instant::now())),
            SelectContained => {
                let outer: Vec<Path> = self.ed.sel.iter().flat_map(|&i| self.ed.doc.objs[i].outlines()).filter(|p| p.closed).collect();
                let s0 = self.ed.sel.clone();
                self.ed.sel = (0..self.ed.doc.objs.len()).filter(|i| !s0.contains(i) && self.ed.doc.objs[*i].outlines().iter().all(|p| p.pts.iter().all(|q| outer.iter().any(|o| burnworks_job::geom::inside(&o.pts, *q))))).collect();
                self.drop_hidden();
            }
            SelectSmaller => {
                let area = |b: [f64; 4]| (b[2] - b[0]) * (b[3] - b[1]);
                let big = self.ed.sel.iter().map(|&i| area(self.ed.doc.objs[i].bounds())).fold(0.0, f64::max);
                // Never locked shapes or shapes on hidden layers: you cannot see or change those.
                let hidden = self.ed.doc.hidden.clone();
                self.ed.select_where(|o| area(o.bounds()) < big && !o.locked && !hidden.get(o.layer).copied().unwrap_or(false));
            }
            SelectCircles => { self.ed.select_where(is_circle); self.drop_hidden(); }
            ToolSelect => self.pick(Tool::Select, None), ToolPen => self.pick(Tool::Pen, None), ToolRect => self.pick(Tool::Rect, None), ToolEllipse => self.pick(Tool::Ellipse, None), ToolCircle => self.pick(Tool::Circle, None), FindCommand => { self.find.focus = true; self.find.open = !self.find.text.trim().is_empty(); },
            ToolTriangle => self.pick(Tool::Polygon, Some(3)), ToolPentagon => self.pick(Tool::Polygon, Some(5)), ToolOctagon => self.pick(Tool::Polygon, Some(8)),
            ToolPolygon => self.pick(Tool::Polygon, Some(if [3, 5, 8].contains(&self.sides) { 6 } else { self.sides })), ToolStar => self.pick(Tool::Star, None),
            AdjustImage => self.picture_tool(false),
            PhotoLab => self.open_photo_lab(), TraceImage => self.picture_tool(true),
            ToolWand => self.pick(Tool::Wand, None), ToolBoxSel => self.pick(Tool::BoxSel, None), ToolLasso => self.pick(Tool::Lasso, None), ToolPolyLasso => self.pick(Tool::PolyLasso, None), ToolMagnet => self.pick(Tool::Magnet, None),
            PicErase | PicKeep | PicInvert | PicOutline => self.picsel_do(a),
            EditText => self.pick(Tool::Text, None),
            // A sketch is edited with its own tool (Edit Nodes would turn it into plain lines).
            EditNodes => if self.sketch_pick().is_some() { self.start_sketch_edit(); } else { self.pick(Tool::Nodes, None); self.node_sel = None; },
            ToolSpline => self.pick(Tool::Spline, None), ToolArc3 => self.pick(Tool::Arc3, None), ToolSketchLine => self.pick(Tool::SketchLine, None),
            EditSketch => self.start_sketch_edit(),
            SketchFillet => self.sk_corner(true),
            SketchChamfer => self.sk_corner(false),
            SketchTrim => self.pick(Tool::SketchTrim, None),
            SketchExtend => self.pick(Tool::SketchExtend, None),
            SketchMirror => self.sk_mirror(),
            SketchHelper => self.sk_helper(),
            MakerBox => self.open_maker(makers::Tab::Box),
            MakerHinge => self.open_maker(makers::Tab::Hinge),
            MakerComb => self.open_maker(makers::Tab::Comb),
            MakerJigsaw => self.open_maker(makers::Tab::Jigsaw),
            StencilBridges => self.open_maker(makers::Tab::Stencil),
            MakerGear => self.open_maker(makers::Tab::Gear),
            MakerSign => self.open_maker(makers::Tab::Sign),
            MakerKeychain => self.open_maker(makers::Tab::Keychain),
            MakerOrnament => self.open_maker(makers::Tab::Ornament),
            MakerKerf => self.open_maker(makers::Tab::Kerf),
            MakerProduct => self.open_maker(makers::Tab::Product),
            MakerPack => self.open_maker(makers::Tab::Pack),
            ImportCheckup => self.start_checkup(0, "The whole drawing".into(), vec![], vec![], true),
            SketchJoin => if let Some(i) = self.sketch_pick() { self.sk_join(i); },
            SketchUnsnap => if let Some(i) = self.sketch_pick() { self.sk_unsnap(i); },
            ToSketch => self.convert_to_sketch(),
            SketchParams => { if let Some(i) = self.sketch_pick() { self.ed.sel = vec![i]; self.sk.params_win = true; } }
            TrimShapes => self.pick(Tool::Trim, None), AddTabs => self.pick(Tool::Tabs, None),
            Measure => { self.pick(Tool::Measure, None); self.measure = None; }
            ToolKnife => self.pick(Tool::Knife, None), ToolEraser => self.pick(Tool::Eraser, None), ToolFreehand => self.pick(Tool::Freehand, None),
            TwoPointRotate => { self.pick(Tool::TwoPoint, None); self.two.clear(); }
            ToolDualStar => self.pick(Tool::DualStar, Some(if self.sides > 12 { 3 } else { self.sides })),
            Weld => { if let Err(e) = self.ed.weld() { self.message = Some(e); } }
            Merge => { if let Err(e) = self.ed.merge() { self.message = Some(e); } }
            Unmerge => { if let Err(e) = self.ed.unmerge() { self.message = Some(e); } }
            ToggleHole => { self.ed.toggle_hole(); }
            AlignDots => self.open_align_dots(),
            Union | Subtract | Intersect => { let op = match a { Union => Bool::Union, Subtract => Bool::Subtract, _ => Bool::Intersect }; if let Err(e) = self.ed.boolean(op) { self.message = Some(e); } }
            CutShapes => match self.ed.cut_shapes() { Ok(n) => self.message = Some(format!("Cut into {n} pieces.")), Err(e) => self.message = Some(e) },
            ConvertToPath => { let n = self.ed.convert_to_path(); if n == 0 { self.message = Some("Only rectangles, ellipses, polygons and stars need converting; lines already are paths.".into()); } }
            RubberBand => { if !self.ed.rubber_band(self.layer) { self.message = Some("Could not make an outline round that.".into()); } }
            ToggleFilled => self.filled = !self.filled,
            Preview => self.open_preview(s),
            Settings => self.win_settings = true,
            PcWizard => self.pc_win = true,
            RunGcode => self.browse(Do::RunGcode, None),
            JobQueue => self.win_queue = true,
            ImportPrefs => self.browse(Do::PrefsOpen, None), ExportPrefs => self.browse(Do::PrefsSave, None),
            OpenPrefsFolder => self.open_prefs_folder(), LoadPrefsBackup => self.load_prefs_backup(),
            EditHotkeys => self.win_keys = true,
            PrintBlack | PrintColors => { let d = finish::print_svg(&self.ed.doc, a == PrintColors, self.prefs.print_line, self.prefs.print_fit); self.open_temp("BurnWorks print.svg", &d); }
            RefreshImage => self.refresh_image(),
            SupportData => self.browse(Do::Support, None),
            AskQuestion => self.open_web(&format!("{GITHUB}/discussions")), RequestFeature => { self.open_web(&format!("{GITHUB}/issues")); self.message = Some("Your web browser opens the BurnWorks Issues page on GitHub.\n\nPress New issue and pick Feature request (a free GitHub account is needed to post). Ideas already there can get a thumbs-up.".into()); }
            ReportProblem => { self.open_web(&format!("{GITHUB}/issues")); self.message = Some("Your web browser opens the BurnWorks Issues page on GitHub.\n\nPress New issue and pick Problem report (a free GitHub account is needed to post).\n\nTip: Help > Troubleshooting > Make a Support File saves your settings and the laser messages in one file you can attach to the report.".into()); }
            NewestVersion => self.check_updates(true),
            OnlineDocs => { self.open_help(None); self.help.tab = 1; }
            GettingStarted => { self.open_help(None); self.help.tab = 0; }
            ShowTips => { self.open_help(None); self.help.tab = 2; }
            PdfDocs => { let h = help::guide_html(); self.open_temp("BurnWorks guide.html", h.as_bytes()); }
            DebugLog => { if self.debug_log { self.debug_log = false; self.message = Some(self.debug_log_note()); } else { self.browse(Do::DebugLog, None); } }
            ShowPoints => self.debug_draw = !self.debug_draw,            NextStepHints => self.toggle_hints(), BeginnerMode => { let on = !self.prefs.beginner; self.set_beginner(on); }
            Performance => self.win_stats = !self.win_stats,
            PcFirst | PcSecond => {
                let k = if a == PcFirst { 0 } else { 1 };
                self.pc_laser[k] = Some((s.work[0], s.work[1]));
                if let Some(b) = self.ed.bounds() { self.pc_design[k] = Some(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)); }
                self.message = Some(format!("Target {} recorded. The selected design mark is its design position.", k + 1));
            }
            PcAlign => self.pc_mode = if self.pc_mode == 1 { 0 } else { 1 },
            PcAlignNoScale => self.pc_mode = if self.pc_mode == 2 { 0 } else { 2 },
            PcReset => { self.pc_design = [None; 2]; self.pc_laser = [None; 2]; self.pc_mode = 0; }
            ManageCameras => { self.panels[2] = true; self.tab_up = 2; self.side_hidden = false; }
            SaveBackgroundCapture => self.browse(Do::CamSave, None),
            CameraHelp => self.message = Some("Cameras: any camera that works in the Windows Camera app works in BurnWorks (USB webcams and laser cameras). Mount it above the bed so it sees the whole bed, plug it in, then Cameras / Overlays > Find cameras > Start live. Or use a photo taken from straight above: Import camera picture. Click four points you know on the bed (the corners, or marks you burned), and the photo is straightened under your design. Wide-angle lenses bend straight lines; use Lens correction until bed edges look straight.".into()),
            PositionLaser => self.pick(Tool::PositionLaser, None),
            CenterFinder => { self.win_center = true; self.center_pts.clear(); }
            ManageDevices | Devices => { self.win_devices = true; self.found_ports = device::port_details(); }
            ReplaceImage => self.browse(Do::Replace, None), ReplaceImageFit => self.browse(Do::ReplaceFit, None),
            ExportBundle => self.browse(Do::BundleSave, None), ImportBundle => self.browse(Do::BundleOpen, None),
            FrameRubber => self.frame_rubber(s),
            ShowLastPos => self.show_last = !self.show_last,
            SaveProcessedBitmap => self.browse(Do::Png, None),
            SaveTemplate => { self.tpl_name = self.file.as_ref().and_then(|f| f.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); self.tool_win = Some(a); }
            OptimizeSettings | ShowNotes | FocusTest | TaperWarp => self.tool_win = Some(a),
            IntervalTest => self.it.open = true,
            MaterialTest => self.mt.open = true,
            MaterialAnalyzer => self.show_analyzer(None),
            Barcode | UndoHistory | ResizeSlots | ConvertToBitmap | PathToText | Nesting => self.tool_win = Some(a),
            TangentCircle => match self.ed.three_circles() {
                Some(c) => { self.tangents = shapeops::tangent_circles(c); self.pick(Tool::Tangent, None); if self.tangents.is_empty() { self.message = Some("Those three circles have no circle that touches all three.".into()); self.tool = Tool::Select; } }
                None => self.message = Some("Select exactly three circles. They must be true circles (the same width and height).\n\nHow to fix it: draw circles with the Ellipse tool holding Ctrl, or set width and height equal in the toolbar.".into()),
            },
            Warp => { self.bend = None; self.pick(Tool::Warp, None); }
            BendText => self.bend_text_start(),
            Deform => { self.bend = None; self.pick(Tool::Deform, None); }
            OutlinePhoto => { self.tray.win = true; if !self.tray.seen.iter().any(|s| s == "marks") { self.tray.tut = Some((0, 0)); } }
            FingerNotch => { self.pick(Tool::Notch, None); if !self.tray.seen.iter().any(|s| s == "notch") { self.tray.tut = Some((5, 0)); } }
            Tutorials => self.tray.tut_list = true,
            SplitPlates => self.open_split(),
            JoiningPin => self.open_join_pins(),
            MaskImage | CropImage => match self.ed.picture_and_shapes() {
                Some((i, rings)) => { if self.ed.doc.objs[i].locked { self.message = Some("The picture is locked, so it cannot be changed.\nHow to fix it: Arrange > Unlock Selected Shapes, then try again.".into()); } else if !self.ed.mask_picture(i, &rings, a == CropImage) { self.message = Some("The shape does not cover any of the picture.\nHow to fix it: move the shape over the part of the picture to keep, then try again.".into()); } }
                None => self.message = Some("Select one picture and the closed shape(s) to keep.".into()),
            },
            MultiTrace => self.browse(Do::TraceFolder, None),
            DepthMap => self.browse(Do::Model3d, None),
            PathFromCut => self.path_from_cut(s),
            Offset | RoundCorners | BlendCurves | SmoothCurve | SharedEdges | BoolAssistant | CloseWithTolerance | AutoJoin | OptimizeShapes | GridArray | CircularArray | CopyAlongPath | MirrorLine | UserTools | MyLaserTools => self.tool_win = Some(a),            SvgNest => self.tool_win = Some(Nesting),            Cuttle => self.open_web("https://cuttle.xyz"),
            ImportHelp => self.message = Some(IMPORT_HELP.into()),
            Group => self.ed.group(), Ungroup => if self.ed.has_merged() { if let Err(e) = self.ed.unmerge() { self.message = Some(e); } } else { self.ed.ungroup(); self.ed.break_apart(); } AutoGroup => self.ed.auto_group(),
            FlipH => self.mirror(true), FlipV => self.mirror(false),
            Rot90Cw | Rot90Ccw => if let Some(c) = self.sel_point(0.5, 0.5) { let k = if a == Rot90Cw { -1.0 } else { 1.0 }; self.ed.keep(); self.ed.transform(&about(c, [0.0, k, -k, 0.0, 0.0, 0.0])); },
            AlignCenters => self.ed.align_with(Some(0.5), Some(0.5), self.prefs.align_to_last),
            AlignLeft => self.ed.align_with(Some(0.0), None, self.prefs.align_to_last), AlignRight => self.ed.align_with(Some(1.0), None, self.prefs.align_to_last), AlignHCenter => self.ed.align_with(Some(0.5), None, self.prefs.align_to_last),
            AlignTop => self.ed.align_with(None, Some(1.0), self.prefs.align_to_last), AlignBottom => self.ed.align_with(None, Some(0.0), self.prefs.align_to_last), AlignVCenter => self.ed.align_with(None, Some(0.5), self.prefs.align_to_last),
            DistHSpaced => self.ed.distribute(true, false), DistHCentered => self.ed.distribute(true, true), DistVSpaced => self.ed.distribute(false, false), DistVCentered => self.ed.distribute(false, true),
            MoveHTogether => self.ed.together(true), MoveVTogether => self.ed.together(false),
            DockLeft => self.ed.dock(-1.0, 0.0, bed), DockRight => self.ed.dock(1.0, 0.0, bed), DockUp => self.ed.dock(0.0, 1.0, bed), DockDown => self.ed.dock(0.0, -1.0, bed),
            MoveToLaser => self.ed.move_to((0.5, 0.5), (s.work[0], s.work[1])),
            MoveToCenter => self.ed.move_to((0.5, 0.5), (bed.0 / 2.0, bed.1 / 2.0)),
            MoveUL => self.ed.move_to((0.0, 1.0), (0.0, bed.1)), MoveUR => self.ed.move_to((1.0, 1.0), bed), MoveLL => self.ed.move_to((0.0, 0.0), (0.0, 0.0)), MoveLR => self.ed.move_to((1.0, 0.0), (bed.0, 0.0)),
            MoveLeft | MoveRight | MoveTop | MoveBottom => if let Some(b) = self.ed.bounds() {
                let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                match a { MoveLeft => self.ed.move_to((0.0, 0.5), (0.0, c.1)), MoveRight => self.ed.move_to((1.0, 0.5), (bed.0, c.1)), MoveTop => self.ed.move_to((0.5, 1.0), (c.0, bed.1)), _ => self.ed.move_to((0.5, 0.0), (c.0, 0.0)) }
            },
            LaserToCenter | LaserToUL | LaserToUR | LaserToLL | LaserToLR | LaserToTop | LaserToBottom | LaserToLeft | LaserToRight => {
                let (x, y) = match a { LaserToCenter => (0.5, 0.5), LaserToUL => (0.0, 1.0), LaserToUR => (1.0, 1.0), LaserToLL => (0.0, 0.0), LaserToLR => (1.0, 0.0), LaserToTop => (0.5, 1.0), LaserToBottom => (0.5, 0.0), LaserToLeft => (0.0, 0.5), _ => (1.0, 0.5) };
                if let Some(p) = self.sel_point(x, y) { self.head_to(p, s); }
            }
            JogLeft => self.jog_by(-self.jog, 0.0), JogRight => self.jog_by(self.jog, 0.0), JogDown => self.jog_by(0.0, -self.jog), JogUp => self.jog_by(0.0, self.jog),
            BreakApart => self.ed.break_apart(),
            PushForward => self.ed.push_step(true), PushBackward => self.ed.push_step(false), PushFront => self.ed.raise(true), PushBack => self.ed.raise(false),
            Lock => self.ed.set_lock(true), Unlock => self.ed.set_lock(false), LockToggle => self.ed.toggle_lock(), SameWidth => self.ed.same_size(true), SameHeight => self.ed.same_size(false),
            MoveSelection => self.win_move = true,
            RotarySetup => self.win_rotary = true, DeviceSettings => self.win_device = true, MachineSettings => self.win_machine = true,
            ResetLayout => { self.dock = None; self.reset_bars(); self.bars = BARS_ON; self.panels = PANELS_ON; self.side_hidden = false; self.tab_up = P_CUTS; self.tab_down = P_LASER; }
            ZoomPage => self.fitted = false, ZoomIn => self.zoom_by(1.25), ZoomOut => self.zoom_by(0.8),
            ZoomSelection => if let Some(b) = self.ed.bounds() { self.center = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0); self.zoom = (self.view.x / ((b[2] - b[0]) as f32 + 10.0)).min(self.view.y / ((b[3] - b[1]) as f32 + 10.0)).clamp(0.05, 200.0); },
            ToggleSidePanels => self.side_hidden = !self.side_hidden, PanView => self.pan = !self.pan,
            About => self.message = Some(about_text()), QuickHelp => { let h = self.hovered; self.open_help(h); }
            Licence => self.message = Some(LICENCE.into()),
            Start => self.prepare(s), Frame => self.frame(s), Stop => self.stop(),
            Pause => if let Some(l) = &self.laser { l.cmd(Cmd::Pause); }, Resume => if let Some(l) = &self.laser { l.cmd(Cmd::Resume); },
            Home => if let Some(l) = &self.laser { l.send("$H"); },
            SetHomeHere => self.home_ask = true,
            GoOrigin => { let o = self.origin; self.head_to(o, s); }
            _ => {}
        }
    }

    /// A menu entry for a command, greyed out with its stage when not built yet.
    pub(super) fn mi(&mut self, ui: &mut egui::Ui, a: Act, s: &Snap) {
        if self.hides(a) { return; }
        let (n, _, st) = info(a);
        let mut b = egui::Button::new(n).shortcut_text(key_of(a));
        if let Some(c) = self.checked(a) { b = b.selected(c); }
        let on = st == 0 && self.can(a, s);
        let tip = self.tip(a, s, false);
        let r = ui.add_enabled(on, b);
        let r = if tip.is_empty() { r } else if on { r.on_hover_text(tip) } else { r.on_disabled_hover_text(tip) };
        if r.clicked() { self.run(a, s); }
    }
    /// A wide panel button for a command.
    pub(super) fn pb(&mut self, ui: &mut egui::Ui, a: Act, s: &Snap) {
        let (n, _, st) = info(a);
        let on = st == 0 && self.can(a, s);
        let tip = self.tip(a, s, true);
        let r = ui.add_enabled(on, egui::Button::new(n).min_size(Vec2::new(150.0, 26.0)));
        self.spot(help::Spot::Act(a), r.rect);
        if r.contains_pointer() { self.hovered = Some(a); }
        let r = if on { r.on_hover_text(tip) } else { r.on_disabled_hover_text(tip) };
        if r.clicked() { self.run(a, s); }
    }
    /// A toolbar button for a command: hover shows its name and key, what it does, and why it is greyed out.
    pub(super) fn tb(&mut self, ui: &mut egui::Ui, a: Act, ic: Icon, s: &Snap) {
        if self.hides(a) { return; }
        let st = info(a).2;
        let tip = self.tip(a, s, true);
        let on = st == 0 && self.can(a, s);
        let r = icons::response(ui, ic, &tip, self.checked(a).unwrap_or(false), on);
        self.spot(help::Spot::Act(a), r.rect);
        if r.contains_pointer() { self.hovered = Some(a); }
        if r.clicked() && on { self.run(a, s); }
    }
    /// A toolbar button that drops down a list of commands.
    /// What Align lines shapes up with: the whole selection, or the shape (or group) clicked last, which stays put.
    pub(super) fn align_to_ui(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.weak("Line up with:");
        let mut v = self.prefs.align_to_last;
        ui.radio_value(&mut v, false, "The whole selection").on_hover_text("Each shape lines up with the box round everything selected");
        ui.radio_value(&mut v, true, "The last shape clicked").on_hover_text("Shift+click the shape to line up with last: it stays put (marked in orange) and the others move to it. A group counts as one shape.");
        if v != self.prefs.align_to_last { self.prefs.align_to_last = v; super::panels::save_json("settings.json", &self.prefs); }
    }
    pub(super) fn tb_menu(&mut self, ui: &mut egui::Ui, ic: Icon, tip: &str, on: bool, list: &[Act], s: &Snap) {
        if self.hides_all(list) { return; }
        let r = icons::response(ui, ic, tip, on, true);
        for &a in list { self.spot(help::Spot::Act(a), r.rect); }
        if r.contains_pointer() { self.hovered = list.first().copied(); }
        egui::Popup::menu(&r).show(|ui| { for &a in list { self.mi(ui, a, s); } if list.contains(&Act::AlignLeft) || list.contains(&Act::AlignTop) { self.align_to_ui(ui); } });
    }
}

/// The picture selection tools, and what can be done with a selection.
pub const PICSEL_TOOLS: [Act; 5] = [Act::ToolWand, Act::ToolBoxSel, Act::ToolLasso, Act::ToolPolyLasso, Act::ToolMagnet];
pub const PICSEL_ACTS: [Act; 4] = [Act::PicErase, Act::PicKeep, Act::PicInvert, Act::PicOutline];

/// Every command, so tests can check each one.
pub const ALL_ACTS: &[Act] = {
    use Act::*;
    &[New, NewPlate, NewWindow, RecentTemplates, Open, Import, ShowNotes, Save, SaveAs, SaveTemplate, SaveGcode, ExportSvg, ExportDxf, ExportPdf, ExportPng, ImportPrefs, ExportPrefs, OpenPrefsFolder, LoadPrefsBackup, EditHotkeys, ImportBundle, ExportBundle, PrintBlack, PrintColors, SaveProcessedBitmap, SaveBackgroundCapture, Exit,
      Undo, Redo, UndoHistory, SelectAll, InvertSelection, Cut, Copy, Duplicate, Paste, PasteInPlace, Delete, ConvertToPath, ConvertToBitmap, PathFromCut, ClosePath, CloseWithTolerance, AutoJoin, OptimizeShapes, DeleteDuplicates, ReverseDirection,
      SelectOpen, SelectOpenFill, SelectLayer, FlashLayer, SelectContained, SelectSmaller, SelectCircles, RefreshImage, ReplaceImage, ReplaceImageFit, Settings,
      ToolSelect, ToolPen, ToolRect, ToolEllipse, ToolTriangle, ToolPentagon, ToolPolygon, ToolOctagon, ToolStar, ToolDualStar, EditNodes, TrimShapes, AddTabs, EditText, PositionLaser, Measure, ToolKnife, ToolEraser, ToolFreehand, Barcode, Offset, RoundCorners, BlendCurves, SmoothCurve, SharedEdges, Weld, Union, Subtract, Intersect, BoolAssistant,
      CutShapes, AdjustImage, PhotoLab, TraceImage, MultiTrace, DepthMap, PathToText, BendText, MaskImage, CropImage, ResizeSlots, Warp, Deform, TangentCircle, OutlinePhoto, FingerNotch, JoiningPin, Tutorials, SplitPlates,
      ToolWand, ToolBoxSel, ToolLasso, ToolPolyLasso, ToolMagnet, PicErase, PicKeep, PicInvert, PicOutline,
      ToolSpline, ToolArc3, ToolSketchLine, EditSketch, ToSketch, SketchParams, SketchJoin, SketchUnsnap, ImportCheckup, SketchFillet, SketchChamfer, SketchTrim, SketchExtend, SketchMirror, SketchHelper,
      MakerBox, MakerHinge, MakerComb, MakerJigsaw, StencilBridges, MakerGear, MakerSign, MakerKeychain, MakerOrnament, MakerPack, MakerKerf, MakerProduct,
      Group, Ungroup, AutoGroup, FlipH, FlipV, MirrorLine, Rot90Cw, Rot90Ccw, TwoPointRotate, AlignCenters, AlignLeft, AlignRight, AlignTop, AlignBottom, AlignHCenter, AlignVCenter, AlignDots, Merge, Unmerge, ToggleHole,
      DistHSpaced, DistHCentered, DistVSpaced, DistVCentered, MoveHTogether, MoveVTogether, Nesting, SvgNest, DockLeft, DockRight, DockUp, DockDown,
      MoveToLaser, MoveToCenter, MoveUL, MoveUR, MoveLL, MoveLR, MoveLeft, MoveRight, MoveTop, MoveBottom, LaserToCenter, LaserToUL, LaserToUR, LaserToLL, LaserToLR, LaserToTop, LaserToBottom, LaserToLeft, LaserToRight,
      JogLeft, JogRight, JogDown, JogUp, GridArray, CircularArray, CopyAlongPath, RubberBand, BreakApart, ToolCircle, FindCommand, PushForward, PushBackward, PushFront, PushBack, Lock, Unlock, LockToggle, SameWidth, SameHeight, MoveSelection,
      PcWizard, PcFirst, PcSecond, PcAlign, PcAlignNoScale, PcReset, ManageCameras, RotarySetup, FocusTest, IntervalTest, MaterialTest, MaterialAnalyzer, CenterFinder, TaperWarp, ManageDevices, DeviceSettings, MachineSettings,
      Cuttle, MyLaserTools, UserTools, ResetLayout, Preview, ZoomPage, ZoomIn, ZoomOut, ZoomSelection, ToggleFilled, ToggleSidePanels, PanView,
      About, Licence, AskQuestion, RequestFeature, ReportProblem, GettingStarted, QuickHelp, ShowTips, OnlineDocs, PdfDocs, ImportHelp, SupportData, CameraHelp, NewestVersion, DebugLog, ShowPoints, Performance, NextStepHints, BeginnerMode,
      Start, Pause, Resume, Stop, Frame, FrameRubber, RunGcode, Home, SetHomeHere, GoOrigin, ShowLastPos, OptimizeSettings, Devices, JobQueue]
};
