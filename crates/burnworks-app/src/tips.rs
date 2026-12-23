//! Hover help for the toolbar and Laser panel buttons: what each one does, and, when it is greyed out, why and
//! what to do about it. Nothing here changes what a button does.

use super::actions::{info, later, Act};
use super::*;

/// One line on what a button does. Every toolbar, toolbar drop-down and Laser panel command has one.
pub fn about(a: Act) -> &'static str {
    use Act::*;
    match a {
        New => "Start a new, empty design (asks first if this one has unsaved changes).",
        NewPlate => "Open another, empty build plate in its own tab: set up the next project while this one stays open or burns.",
        Open => "Open a saved BurnWorks design, or a project file (.lbrn, .lbrn2) as a new design with its layers.",
        Save => "Save this design.",
        Import => "Bring in a drawing or picture: SVG, DXF, PDF, project files (.lbrn, .lbrn2), PNG, JPG, BMP and more.",
        Undo => "Take back the last change.",
        Redo => "Put back the change you just undid.",
        Cut => "Remove the selected shapes and keep a copy to paste.",
        Copy => "Keep a copy of the selected shapes to paste.",
        Paste => "Paste the copied shapes, a little offset from where they were.",
        Delete => "Delete the selected shapes.",
        PanView => "When on, dragging moves the view instead of shapes. Dragging with the middle or right mouse button always does.",
        ZoomPage => "Show the whole bed.",
        ZoomIn => "Zoom in. The mouse wheel zooms too.",
        ZoomOut => "Zoom out. The mouse wheel zooms too.",
        ZoomSelection => "Zoom to fit the selected shapes.",
        Preview => "See the job as the laser will burn it, with the estimated time, before anything is sent.",
        Settings => "BurnWorks's own settings: jog distance and speed, tab size, new text, view, cut order, rulers, grid, snapping and cursor guide lines.",
        DeviceSettings => "Settings for this laser: Z axis, air assist and framing power. Shows the bed size and power scale the laser reports.",
        Group => "Join the selected shapes so they select and move as one.",
        Ungroup => "Split a group back into its shapes, and a traced or imported shape into its separate pieces (so stray specks can be deleted). On a merged shape it does Unmerge.",
        AlignDots => "Line shapes up by clicking dots, like Tinkercad: three along the top (left, middle, right) and three down each side (top, middle, bottom). Point at a dot to see where the shapes would go. Click one of the selected shapes first to line the others up with it.",
        Merge => "Make the selected shapes one shape, with any shapes marked as holes cut out (like Tinkercad's Group). The shapes are kept inside it, so Unmerge gives them back.",
        Unmerge => "Take a merged shape apart again: the shapes it was made from come back, moved, turned and sized as it has been since.",
        ToggleHole => "Mark the selected shapes as holes (drawn grey) or back as solid. Merge cuts holes out of the solid shapes. A hole on its own still burns like any shape.",
        FlipH => "Mirror the selection left to right.",
        FlipV => "Mirror the selection top to bottom.",
        MirrorLine => "Mirror the selection across a line at an angle you choose, through its centre.",
        AlignCenters => "Centre the selected shapes on each other (the middle of the box round them all).",
        AlignLeft => "Line up the left edges with the leftmost shape.",
        AlignHCenter => "Line up the shapes on one upright line through the middle of the selection.",
        AlignRight => "Line up the right edges with the rightmost shape.",
        AlignTop => "Line up the top edges with the highest shape.",
        AlignVCenter => "Line up the shapes on one level line through the middle of the selection.",
        AlignBottom => "Line up the bottom edges with the lowest shape.",
        DistHSpaced => "Space the shapes evenly left to right, with equal gaps between them.",
        DistHCentered => "Space the shapes left to right so their centres are evenly apart.",
        DistVSpaced => "Space the shapes evenly top to bottom, with equal gaps between them.",
        DistVCentered => "Space the shapes top to bottom so their centres are evenly apart.",
        MoveHTogether => "Slide the shapes left and right until they touch.",
        MoveVTogether => "Slide the shapes up and down until they touch.",
        SameWidth => "Make the shapes as wide as the first one you selected.",
        SameHeight => "Make the shapes as tall as the first one you selected.",
        MoveSelection => "Move the selection by an exact distance you type.",
        Rot90Cw => "Turn the selection a quarter turn clockwise.",
        Rot90Ccw => "Turn the selection a quarter turn counter-clockwise.",
        PushFront => "Draw the selection on top of everything else.",
        PushBack => "Draw the selection behind everything else.",
        Lock => "Stop the selected shapes being moved or sized by accident.",
        Unlock => "Let locked shapes be moved and sized again.",
        DockLeft => "Slide the selection left until it meets a shape or the bed edge.",
        DockRight => "Slide the selection right until it meets a shape or the bed edge.",
        DockUp => "Slide the selection up until it meets a shape or the bed edge.",
        DockDown => "Slide the selection down until it meets a shape or the bed edge.",
        RotarySetup => "Set up a rotary for round things like cups and tumblers.",
        ToolSelect => "Click shapes to select them; drag a box to select several.",
        ToolPen => "Draw straight lines: click each point. Click the first point again to close the shape, or press Enter to finish. The angle of the next line shows by the mouse (0 up, 90 right); hold Shift for 5 degree steps, Ctrl for 10.",
        ToolRect => "Drag to draw a rectangle.",
        ToolEllipse => "Drag to draw an ellipse. Hold Shift for a perfect circle.",
        ToolCircle => "Drag out from the middle to draw a circle. Start on another shape's centre (it snaps there) to put the circle around it.",
        FindCommand => "Goes to the Search box at the right of the menus: type a word to find any command, panel or setting (Ctrl+F).",
        ToolTriangle => "Drag to draw a triangle.",
        ToolPentagon => "Drag to draw a pentagon.",
        ToolPolygon => "Drag to draw a shape with equal sides (set how many in the toolbar).",
        ToolOctagon => "Drag to draw an octagon.",
        ToolStar => "Drag to draw a star (set the points in the toolbar).",
        ToolDualStar => "Drag to draw a star with two rings of points.",
        EditNodes => "Change a shape point by point: drag points, add and delete them.",
        ToolSpline => "Draw a smooth curve that passes through every point you click. Click the first point again to close it; double-click or press Enter to finish. Drag its points later with Edit Sketch and the curve flows through them.",
        ToolArc3 => "Draw an arc with three clicks: where it starts, where it ends, then a point it passes through.",
        ToolSketchLine => "Draw joined lines: click each point. Click an existing sketch point to join to it, or a sketch line or arc to put the point on it. Click the first point to close; double-click or press Enter to finish.",
        EditSketch => "Change a sketch: drag points (the rules keep it in shape), join and un-snap ends, add rules (level, upright, parallel, right angle, equal, smooth join, point on, fixed) and dimensions that can use parameters.",
        ToSketch => "Turn the selected shapes (such as an imported SVG) into a sketch: straight stretches become lines, round ones arcs, other curves smooth curves through a few points, so you can edit them with Edit Sketch.",
        SketchFillet => "Round the picked corner point(s) of a sketch with an arc of the corner size set in the Sketch window. The arc gets a Radius dimension you can change later.",
        SketchChamfer => "Cut the picked corner point(s) of a sketch off at an angle: each line is shortened by the corner size set in the Sketch window.",
        SketchTrim => "Click the part of a sketch line or arc to cut away. It is trimmed back to the nearest pieces crossing it; with nothing crossing it, the whole piece goes.",
        SketchExtend => "Click near the end of a sketch line to stretch it until it meets the next piece in its way.",
        SketchMirror => "Mirror the picked sketch pieces across a line: pick the pieces, then the mirror line last. The copy stays a mirror image, so changing one side changes the other.",
        SketchHelper => "Turn the picked sketch pieces into construction lines (dashed): they guide drawing and hold rules, but never burn. Click again to make them ordinary pieces.",
        MakerBox => "Make a box that slots together with finger joints: give its size, the material thickness and the kerf.",
        MakerHinge => "Living hinge: rows of short cuts that let a flat sheet bend. Fills the selected shape, or makes a rectangle.",
        MakerComb => "Kerf Test Comb: slots of slightly different widths. Push a scrap into each to find the snug press fit for your material.",
        MakerJigsaw => "Make a jigsaw puzzle: a border and cuts with a knob on every inside edge.",
        StencilBridges => "Stencil bridges: leave thin strips uncut so the middles of letters like O, A and B stay attached.",
        MakerGear => "Make a spur gear with proper involute teeth: choose the teeth, module and pressure angle, a shaft hole, and holes or spokes to make it lighter.",
        PhotoLab => "Get a photo ready to burn: pick a material for a one-click start, or build your own steps (local contrast, curves, sharpen, masks...) and see it before, after, or as the laser will burn it. Save the steps as a workflow to use again.",
        MakerKeychain => "Make a name keychain: one cut outline round the whole name, with a ring for the key ring; the name is engraved.",
        MakerOrnament => "Make a Christmas ornament: bauble, star, tree or heart, with a hanging hole, a border line and a name or year.",
        MakerKerf => "Find your laser's kerf: cut one test square, measure it, and put the kerf on a layer or in the Box maker. Kept per material.",
        BeginnerMode => "Only the everyday tools show: drawing, text, pictures, makers, lining up and burning. Click again for Full Mode, with every tool, menu and panel. The search box still finds everything.",
        BlendCurves => "Join two open lines at their nearest ends with a smooth curve that carries on in each line's direction, so there is no kink. Bulge sets how far it swings out.",
        SmoothCurve => "Take the wobble out of shaky lines (freehand drawing, traced pictures) and keep the real corners sharp. The ends stay put.",
        DepthMap => "Turn a 3D model (STL) into a grey picture for 3D engraving: high parts white, low parts dark, at the model's real size.",
        MakerProduct => "Coasters, ornaments, tags, bookmarks, name plates, slate, tiles, cutting boards and tumbler wraps at their usual sizes, with the engraving area and your text.",
        MakerSign => "Make a sign or plaque: rectangle, rounded, oval, arched top or banner, with a border line, mounting holes and a line of text.",
        MakerPack => "Make folding card boxes: a tuck-end box, or a tray with or without a lid. Cut lines and fold lines go on different layers.",
        ImportCheckup => "Look over the whole drawing for lines burned twice, outlines broken into pieces, shapes that nearly close, specks, too many points and a size that cannot be right, with a fix for each. It also runs by itself after each import (Settings > Import).",
        SketchJoin => "Snap the picked sketch points together into one point, so their pieces stay joined when dragged. In Edit Sketch, click a point and Shift-click the others. Key: J.",
        SketchUnsnap => "Pull a joint apart: each piece that meets at the picked point gets its own point again, so they can be dragged apart. In Edit Sketch, click the joint first. Key: U.",
        SketchParams => "Named values (such as width = 80) that a sketch's dimensions can use. Change one and every dimension that uses it follows.",
        TrimShapes => "Click a piece of line between two crossings to cut it away.",
        AddTabs => "Click a cut line to leave a small unburned bridge, so parts do not fall out.",
        EditText => "Click to type text, or click text to change it.",
        PositionLaser => "Click on the design to move the laser head there (laser off).",
        Measure => "Drag to measure a distance and angle.",
        ToolKnife => "Drag a straight line across closed shapes to cut them in two. With shapes selected, only those are cut.",
        BendText => "Curves text around a circle. Select a piece of text: a blue dot shows in its middle. Drag the dot up to bend the text like a rainbow, down to bend it like a smile; double-click the dot to make it straight again. Or type the angle in Bend on the Text Options toolbar. With Distort ticked the letters curve too; without, each letter keeps its shape. The text stays text: you can still change the words and font.",
        ToolEraser => "Drag over shapes or lines to rub part of them away: lines are split where you erase. The eraser's Width slider shows in the Numbers bar (the row of boxes just above the design, where XPos and YPos are) while the Eraser is picked. With shapes selected, only those are erased.",
        ToolFreehand => "Drag to draw a line freehand; it is smoothed when you let go. End near where you started to make a closed shape.",
        ToolWand => "Click a picture to select the part of it in a similar shade. Set Tolerance (0 to 100) and Contiguous in the Numbers bar (the row above the design). Shift-click adds, Alt-click takes away, Esc clears.",
        ToolLasso => "Drag round part of a picture to select it. Shift adds to the selection, Alt takes away, Esc clears.",
        ToolBoxSel => "Drag a box over part of a picture to select it. Then Keep Only Selected Area trims the picture to the box (Erase whitens it). Shift adds, Alt takes away, Esc clears.",
        ToolMagnet => "Drag along the edge of something in a picture: the line snaps to the nearest strong edge (set how far it reaches in the Numbers bar (the row above the design)), then let go to select what it went round. Shift adds, Alt takes away, Esc clears.",
        ToolPolyLasso => "Click corners round part of a picture; click the first corner, double-click or press Enter to close. Shift adds, Alt takes away, Esc clears.",
        PicErase => "Make the selected part of the picture white, so it is never burned. Del does it too. Undo puts it back.",
        PicKeep => "Keep only the selected part of the picture: the rest turns white and the picture is trimmed round the selection, in place.",
        PicInvert => "Select everything in the picture that is not selected, and nothing that is.",
        PicOutline => "Make a cut line round the selection, on the current layer, exactly over the picture at its true size.",
        Offset => "Draw a new outline a set distance inside or outside the selection.",
        Weld => "Join overlapping shapes into one outline, removing the lines inside.",
        Union => "Join two shapes into one outline.",
        Subtract => "Cut the second shape out of the first.",
        Intersect => "Keep only where the two shapes overlap.",
        BoolAssistant => "Choose how two shapes combine: A + B, A minus B, B minus A, or only where they overlap.",
        GridArray => "Make rows and columns of copies.",
        CircularArray => "Make copies in a ring round a centre.",
        CopyAlongPath => "Make copies spaced along a line.",
        Pause => "Hold the job. The head stops and the laser goes off; Resume carries on.",
        Resume => "Carry on a held job from where it stopped.",
        Stop => "Stop the laser now. The laser goes off and the job is cancelled.",
        Start => "Check the job and burn it. A window shows the checks and the estimated time before anything burns.",
        Frame => "Move the head round the edge of the job so you can see where it will go. The laser is off, unless you set a low framing power in Device Settings.",
        FrameRubber => "Like Frame, but follows a tight outline round the design instead of its box.",
        SaveGcode => "Save the job as a G-code file instead of sending it.",
        ExportPdf => "Save the design as a PDF at true size: sharp lines in the layer colours, filled where the layer fills, with your pictures. Page: the design with a margin, or the whole bed.",
        ExportPng => "Save the design as a PNG picture in the layer colours, at the resolution you choose (96 to 1000 DPI), on white or a see-through background.",
        RunGcode => "Send a G-code file. It gets the same checks as a job, including the 100% power limit.",
        JobQueue => "Line up jobs to burn one after another, each with its copies and a note. The queue never starts a job by itself: you press Start next, then START BURNING.",
        Home => "Move the head to its home corner to find its true position.",
        SetHomeHere => "For when the head is already in the home corner but BurnWorks shows it somewhere else: makes where it stands now X 0, Y 0. Nothing moves.",
        GoOrigin => "Move the head to the User Origin (laser off).",
        ShowLastPos => "Show where the last Frame went on the design.",
        OptimizeSettings => "Choose the burn order: holes before outsides, and nearby shapes one after another to save travel.",
        Devices => "Add or choose your laser, and find which port it is on.",
        MaterialAnalyzer => "Say what each square of a burned material test did, and keep the best settings. Also finds starting settings for over 100 materials on a 10 W diode laser.",
        JoiningPin => "For a design too big for one plate: click on the cut lines to place pins that hold the pieces together. Both pieces get matching halves, and the pins get their own page.",
        _ => "",
    }
}

impl App {
    /// Why a command cannot be used right now, and what to do. Empty when it can be used.
    pub(super) fn why_off(&self, a: Act, s: &Snap) -> String {
        use Act::*;
        if info(a).2 != 0 || self.can(a, s) { return String::new(); }
        let n = self.ed.sel.len();
        let laser = || -> &'static str {
            if self.laser.is_none() { "No laser is connected. Choose your laser's port in the Laser panel and press Connect." }
            else if s.stopped { "The laser was stopped. Make sure it is safe, then press Clear the stop in the Laser panel." }
            else if !s.connected { "The connection to the laser was lost. Check the USB cable and power, then connect again." }
            else if matches!(s.state, Some(State::Alarm)) { "The laser is locked (alarm). Press Unlock in the Laser panel, then Home it." }
            else if s.busy || !matches!(s.state, Some(State::Idle | State::Jog)) { "The laser is busy. Wait for it to finish, or press STOP." }
            else { "The laser is not ready yet. Wait a moment for it to report in." }
        };
        match a {
            Undo => "Nothing to undo yet.".into(),
            Redo => "Nothing to redo. Redo works after Undo.".into(),
            Start | Frame | FrameRubber => {
                if !self.idle(s) { laser().into() }
                else if self.working.is_some() { "The job is still being made and checked. Wait a moment.".into() }
                else if self.ready.is_some() { "A job is already waiting in the Start window. Start it or cancel it there.".into() }
                else if self.machine(s).is_none() { "Waiting for the laser to report its settings (bed size and power scale). Jobs are blocked until then.".into() }
                else if self.rotary != 0 { "Frame is off while Rotary is on. To frame, turn Rotary off with the Rotary button in the Modes toolbar, and turn it back on before you Start.".into() }
                else { laser().into() }
            }
            Pause => if self.laser.is_none() || !s.busy { "Nothing is running to pause.".into() } else if matches!(s.state, Some(State::Hold)) { "Already paused. Press Resume to carry on.".into() } else { laser().into() },
            Resume => "Nothing is paused.".into(),
            Stop => "No laser is connected, so there is nothing to stop.".into(),
            Home if self.idle(s) => "Homing is turned off on this laser ($22=0), so it cannot find its corner by itself. Push the head into the home corner by hand, then press Set Home Here.".into(),
            SetHomeHere if self.idle(s) => "This kind of laser keeps its own zero point. Use Home.".into(),
            Home | SetHomeHere | RunGcode | JogLeft | JogRight | JogUp | JogDown | GoOrigin => laser().into(),
            MoveToLaser | LaserToCenter | LaserToUL | LaserToUR | LaserToLL | LaserToLR | LaserToTop | LaserToBottom | LaserToLeft | LaserToRight
                if n > 0 => laser().into(),
            ShowLastPos => "Nothing has been framed yet. Press Frame first.".into(),
            ToolWand | ToolBoxSel | ToolLasso | ToolPolyLasso | ToolMagnet => "Select a picture first: click it with the Select tool, then pick this tool.".into(),
            PicErase | PicKeep | PicInvert | PicOutline => "Nothing is selected in a picture yet. Select part of a picture first with the Magic Wand, Lasso, Polygon Lasso or Magnet Lasso.".into(),
            AdjustImage | TraceImage | SaveProcessedBitmap | ReplaceImage | ReplaceImageFit | RefreshImage => "Select one picture first.".into(),
            ClosePath => "Select a shape whose ends do not meet (an open shape).".into(),
            BreakApart => "Select a shape made of several pieces (like imported text).".into(),
            Unmerge => "Select a merged shape first (one made with Arrange > Merge).".into(),
            TangentCircle => "Select exactly three circles.".into(),
            EditSketch | SketchParams => "Select one sketch first. Draw one with Fit-Point Spline, 3-Point Arc or Sketch Lines, or turn shapes into one with Convert to Sketch.".into(),
            SketchFillet | SketchChamfer => "In Edit Sketch, pick one or more corner points where exactly two straight lines meet.".into(),
            SketchTrim | SketchExtend => "Select one sketch first.".into(),
            SketchMirror => "In Edit Sketch, pick the pieces to mirror, then a straight mirror line last (Shift-click to pick more than one).".into(),
            SketchHelper => "In Edit Sketch, pick the pieces to turn into construction lines.".into(),
            ImportCheckup => "There is nothing in the drawing to check yet. Import or draw something first.".into(),
            SketchJoin => if self.tool != Tool::SketchEdit || self.sketch_pick().is_none() { "Select a sketch and click Edit Sketch, then click a point and Shift-click one or more others.".into() } else { "Pick two or more points: click one, then Shift-click the others.".into() },
            SketchUnsnap => if self.tool != Tool::SketchEdit || self.sketch_pick().is_none() { "Select a sketch and click Edit Sketch, then click a point where two or more pieces meet.".into() } else { "Pick one point where two or more pieces meet (a joint).".into() },
            ToSketch => "Select one or more shapes that are not pictures or sketches already.".into(),
            Union | Subtract | Intersect | BoolAssistant => format!("Select exactly two shapes (you have {n})."),
            DistHSpaced | DistHCentered | DistVSpaced | DistVCentered => format!("Select at least three shapes (you have {n})."),
            Weld | CutShapes | CopyAlongPath | PathToText | MaskImage | CropImage | AlignCenters | AlignLeft | AlignRight | AlignTop | AlignBottom | AlignHCenter
            | AlignVCenter | MoveHTogether | MoveVTogether | SameWidth | SameHeight | AlignDots | Merge => format!("Select at least two shapes (you have {n}). Shift-click to add shapes to the selection."),
            SaveBackgroundCapture => "No camera picture yet. Start a camera or import a camera picture first.".into(),
            PcFirst | PcSecond => "Connect the laser first, so its position can be recorded.".into(),
            BendText => "Select a piece of text first (click it with the Select tool). Text turned into a path can no longer be bent this way.".into(),
            _ if n == 0 => "Select one or more shapes first.".into(),
            _ => "Not available right now.".into(),
        }
    }

    /// The full hover text for a button: name and key, what it does, and why it is greyed out.
    pub(super) fn tip(&self, a: Act, s: &Snap, with_name: bool) -> String {
        let (name, _, st) = info(a);
        let key = super::actions::key(a);
        let mut t = String::new();
        if with_name { t += name.trim_end_matches("..."); if !key.is_empty() { t += &format!("  ({key})"); } }
        let what = about(a);
        if !what.is_empty() { if !t.is_empty() { t += "\n"; } t += what; }
        let why = if st != 0 { later(st) } else { self.why_off(a, s) };
        if !why.is_empty() { if !t.is_empty() { t += "\n\n"; } t += "Greyed out: "; t += &why; }
        t
    }
}
