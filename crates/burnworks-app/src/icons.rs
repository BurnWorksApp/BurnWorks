//! Toolbar pictures, drawn in code (no image files). Our own designs.

use eframe::egui::{self, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

pub const ACCENT: Color32 = Color32::from_rgb(255, 150, 60);
const GREEN: Color32 = Color32::from_rgb(80, 200, 110);
const RED: Color32 = Color32::from_rgb(230, 70, 70);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    New, Open, Save, Import, Export, Undo, Redo, Cut, Copy, Paste, Duplicate, Delete,
    ZoomIn, ZoomOut, ZoomFit, Select, Pen, Rect, Ellipse, Polygon, Star,
    Group, Ungroup, Lock, MirrorH, MirrorV, AlignL, AlignCx, AlignR, AlignT, AlignCy, AlignB,
    Front, Back, Adjust, Trace, Frame, Start, Pause, Home,
    Pan, ZoomSel, Preview, Settings, Device, MirrorLine, AlignCenters, DistH, DistV, SameW, SameH, MoveSel, Shapes,
    Nodes, Trim, Tabs, Text, Pin, Measure, Knife, Eraser, Freehand, Offset, Boolean, Array, Rotary, Dock, RotCw, RotCcw, Unlock,
    Spline, Arc3, SketchLine, Sketch, Join, Unsnap, Fillet, Chamfer, Trim2, Extend, SketchMirror, Helper, Makers, Bridges, Wand,
    BoxSel, Lasso, PolyLasso, Magnet, PicMenu, AlignDots, Merge, Hole,
}

pub const ALL: [Icon; 93] = [
    Icon::New, Icon::Open, Icon::Save, Icon::Import, Icon::Export, Icon::Undo, Icon::Redo, Icon::Cut, Icon::Copy, Icon::Paste, Icon::Duplicate, Icon::Delete,
    Icon::ZoomIn, Icon::ZoomOut, Icon::ZoomFit, Icon::Select, Icon::Pen, Icon::Rect, Icon::Ellipse, Icon::Polygon, Icon::Star,
    Icon::Group, Icon::Ungroup, Icon::Lock, Icon::MirrorH, Icon::MirrorV, Icon::AlignL, Icon::AlignCx, Icon::AlignR, Icon::AlignT, Icon::AlignCy, Icon::AlignB,
    Icon::Front, Icon::Back, Icon::Adjust, Icon::Trace, Icon::Frame, Icon::Start, Icon::Pause, Icon::Home,
    Icon::Pan, Icon::ZoomSel, Icon::Preview, Icon::Settings, Icon::Device, Icon::MirrorLine, Icon::AlignCenters, Icon::DistH, Icon::DistV, Icon::SameW, Icon::SameH, Icon::MoveSel, Icon::Shapes,
    Icon::Nodes, Icon::Trim, Icon::Tabs, Icon::Text, Icon::Pin, Icon::Measure, Icon::Knife, Icon::Eraser, Icon::Freehand, Icon::Offset, Icon::Boolean, Icon::Array, Icon::Rotary, Icon::Dock, Icon::RotCw, Icon::RotCcw, Icon::Unlock,
    Icon::Spline, Icon::Arc3, Icon::SketchLine, Icon::Sketch, Icon::Join, Icon::Unsnap, Icon::Fillet, Icon::Chamfer, Icon::Trim2, Icon::Extend, Icon::SketchMirror, Icon::Helper, Icon::Makers, Icon::Bridges, Icon::Wand,
    Icon::BoxSel, Icon::Lasso, Icon::PolyLasso, Icon::Magnet, Icon::PicMenu, Icon::AlignDots, Icon::Merge, Icon::Hole,
];

/// A square toolbar button. Returns true when clicked (never when disabled).
pub fn button(ui: &mut Ui, ic: Icon, tip: &str, on: bool, enabled: bool) -> bool { let r = response(ui, ic, tip, on, enabled); r.clicked() && enabled }

/// The same button, giving back its response (for buttons that open a menu).
pub fn response(ui: &mut Ui, ic: Icon, tip: &str, on: bool, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), if enabled { Sense::click() } else { Sense::hover() });
    let v = ui.visuals().clone();
    if on { ui.painter().rect_filled(r, CornerRadius::same(4), v.selection.bg_fill); }
    else if enabled && resp.hovered() { ui.painter().rect_filled(r, CornerRadius::same(4), v.widgets.hovered.weak_bg_fill); }
    if enabled && resp.hovered() { ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, v.widgets.hovered.bg_stroke.color), StrokeKind::Inside); }
    let col = if enabled { v.text_color() } else { v.weak_text_color().gamma_multiply(0.45) };
    let acc = if enabled { ACCENT } else { col };
    paint(ui.painter(), r.shrink(5.0), ic, col, acc, v.panel_fill);
    // Screen readers (and the screen tests) see every button, greyed out or not, by its name and help.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    resp.on_hover_text(tip)
}

/// A thin upright divider between toolbar groups.
pub fn divider(ui: &mut Ui) {
    // Across a toolbar that runs across; along one that runs down a side.
    let col = ui.visuals().widgets.noninteractive.bg_stroke.color;
    if ui.layout().main_dir().is_horizontal() {
        let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 26.0), Sense::hover());
        ui.painter().line_segment([r.center_top(), r.center_bottom()], Stroke::new(1.0, col));
    } else {
        let (r, _) = ui.allocate_exact_size(Vec2::new(26.0, 7.0), Sense::hover());
        ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0, col));
    }
}

fn arc(c: (f32, f32), r: f32, a0: f32, a1: f32) -> Vec<(f32, f32)> {
    (0..=24).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / 24.0).to_radians(); (c.0 + r * a.cos(), c.1 - r * a.sin()) }).collect()
}
fn ring(c: (f32, f32), rx: f32, ry: f32, n: usize, rot: f32, inner: Option<f32>) -> Vec<(f32, f32)> {
    let m = if inner.is_some() { n * 2 } else { n };
    (0..m).map(|i| { let a = (rot + 360.0 * i as f32 / m as f32).to_radians(); let k = if i % 2 == 1 { inner.unwrap_or(1.0) } else { 1.0 }; (c.0 + rx * k * a.sin(), c.1 - ry * k * a.cos()) }).collect()
}

/// Draws one icon in `r`, in unit coordinates (0..1, y down).
pub fn paint(p: &Painter, r: Rect, ic: Icon, col: Color32, acc: Color32, bg: Color32) {
    let s = r.width().min(r.height());
    let o = r.center() - Vec2::splat(s / 2.0);
    let swap = matches!(ic, Icon::MirrorV | Icon::AlignT | Icon::AlignCy | Icon::AlignB | Icon::DistV | Icon::SameH);
    let flip = matches!(ic, Icon::Redo | Icon::AlignR | Icon::RotCw);
    let q = move |x: f32, y: f32| { let (x, y) = if swap { (y, x) } else { (x, y) }; let x = if flip { 1.0 - x } else { x }; Pos2::new(o.x + x * s, o.y + y * s) };
    let st = Stroke::new(1.6, col);
    let sa = Stroke::new(1.8, acc);
    let line = |v: &[(f32, f32)], st: Stroke| { p.add(Shape::line(v.iter().map(|a| q(a.0, a.1)).collect(), st)); };
    let shut = |v: &[(f32, f32)], st: Stroke| { p.add(Shape::closed_line(v.iter().map(|a| q(a.0, a.1)).collect(), st)); };
    let fill = |v: &[(f32, f32)], c: Color32| { p.add(Shape::convex_polygon(v.iter().map(|a| q(a.0, a.1)).collect(), c, Stroke::NONE)); };
    let rect = |a: (f32, f32), b: (f32, f32), st: Stroke| shut(&[a, (b.0, a.1), b, (a.0, b.1)], st);
    let boxf = |a: (f32, f32), b: (f32, f32), c: Color32| fill(&[a, (b.0, a.1), b, (a.0, b.1)], c);
    let circ = |c: (f32, f32), rr: f32, st: Stroke| { p.circle_stroke(q(c.0, c.1), rr * s, st); };
    let head = |tip: (f32, f32), dx: f32, dy: f32, st: Stroke| { line(&[(tip.0 - dx - dy, tip.1 - dy + dx), tip, (tip.0 - dx + dy, tip.1 - dy - dx)], st); };
    match ic {
        Icon::New => { shut(&[(0.2, 0.06), (0.58, 0.06), (0.78, 0.26), (0.78, 0.94), (0.2, 0.94)], st); line(&[(0.58, 0.06), (0.58, 0.26), (0.78, 0.26)], st); line(&[(0.49, 0.48), (0.49, 0.76)], sa); line(&[(0.35, 0.62), (0.63, 0.62)], sa); }
        Icon::Open => { shut(&[(0.06, 0.22), (0.36, 0.22), (0.44, 0.32), (0.86, 0.32), (0.86, 0.86), (0.06, 0.86)], st); fill(&[(0.06, 0.86), (0.22, 0.5), (0.98, 0.5), (0.86, 0.86)], acc.gamma_multiply(0.55)); }
        Icon::Save => { line(&[(0.12, 0.58), (0.12, 0.9), (0.88, 0.9), (0.88, 0.58)], st); line(&[(0.5, 0.06), (0.5, 0.7)], sa); head((0.5, 0.7), 0.0, 0.2, sa); }
        Icon::Import => { rect((0.42, 0.1), (0.9, 0.9), st); line(&[(0.04, 0.5), (0.66, 0.5)], sa); head((0.66, 0.5), 0.2, 0.0, sa); }
        Icon::Export => { rect((0.1, 0.1), (0.58, 0.9), st); line(&[(0.34, 0.5), (0.96, 0.5)], sa); head((0.96, 0.5), 0.2, 0.0, sa); }
        Icon::Undo | Icon::Redo => { let v = arc((0.52, 0.58), 0.32, -30.0, 180.0); line(&v, st); head(*v.last().unwrap(), 0.0, 0.18, sa); }
        Icon::Cut => { circ((0.28, 0.76), 0.13, st); circ((0.72, 0.76), 0.13, st); line(&[(0.36, 0.65), (0.74, 0.08)], st); line(&[(0.64, 0.65), (0.26, 0.08)], st); p.circle_filled(q(0.5, 0.42), 0.05 * s, acc); }
        Icon::Copy => { rect((0.36, 0.08), (0.88, 0.66), st); boxf((0.12, 0.34), (0.64, 0.92), bg); rect((0.12, 0.34), (0.64, 0.92), sa); }
        Icon::Paste => { rect((0.16, 0.16), (0.84, 0.94), st); boxf((0.34, 0.06), (0.66, 0.26), acc); line(&[(0.3, 0.5), (0.7, 0.5)], st); line(&[(0.3, 0.7), (0.6, 0.7)], st); }
        Icon::Duplicate => { p.rect_stroke(Rect::from_two_pos(q(0.08, 0.08), q(0.62, 0.62)), CornerRadius::same(2), st, StrokeKind::Middle); p.rect_stroke(Rect::from_two_pos(q(0.38, 0.38), q(0.92, 0.92)), CornerRadius::same(2), st, StrokeKind::Middle); line(&[(0.65, 0.52), (0.65, 0.78)], sa); line(&[(0.52, 0.65), (0.78, 0.65)], sa); }
        Icon::Delete => { let red = if acc == col { col } else { RED }; let w = Stroke::new(2.4, red); line(&[(0.2, 0.2), (0.8, 0.8)], w); line(&[(0.8, 0.2), (0.2, 0.8)], w); }
        Icon::ZoomIn | Icon::ZoomOut => { circ((0.42, 0.42), 0.3, st); line(&[(0.64, 0.64), (0.92, 0.92)], Stroke::new(3.0, col)); line(&[(0.28, 0.42), (0.56, 0.42)], sa); if ic == Icon::ZoomIn { line(&[(0.42, 0.28), (0.42, 0.56)], sa); } }
        Icon::ZoomFit => { for (x, y, dx, dy) in [(0.06, 0.06, 1.0, 1.0), (0.94, 0.06, -1.0, 1.0), (0.94, 0.94, -1.0, -1.0), (0.06, 0.94, 1.0, -1.0)] { line(&[(x + 0.26 * dx, y), (x, y), (x, y + 0.26 * dy)], st); } rect((0.3, 0.34), (0.7, 0.66), sa); }
        Icon::Select => { let v = [(0.26, 0.06), (0.26, 0.8), (0.43, 0.65), (0.56, 0.93), (0.67, 0.88), (0.54, 0.6), (0.76, 0.6)]; p.add(Shape::convex_polygon(vec![q(0.26, 0.06), q(0.26, 0.8), q(0.43, 0.65), q(0.76, 0.6)], acc.gamma_multiply(0.35), Stroke::NONE)); shut(&v, st); }
        Icon::Pen => { let v = [(0.1, 0.84), (0.36, 0.3), (0.64, 0.68), (0.9, 0.16)]; line(&v, st); for a in v { boxf((a.0 - 0.07, a.1 - 0.07), (a.0 + 0.07, a.1 + 0.07), acc); } }
        Icon::Spline => { let v: Vec<(f32, f32)> = (0..=24).map(|i| { let x = 0.08 + 0.84 * i as f32 / 24.0; (x, 0.5 - 0.3 * (x * 6.6).sin()) }).collect(); line(&v, st); for k in [0, 8, 16, 24] { let a = v[k]; p.circle_filled(q(a.0, a.1), 0.08 * s, acc); } }
        Icon::Arc3 => { line(&arc((0.5, 0.78), 0.4, 0.0, 180.0), st); for a in [(0.9, 0.78), (0.5, 0.38), (0.1, 0.78)] { p.circle_filled(q(a.0, a.1), 0.08 * s, acc); } }
        Icon::SketchLine => { let v = [(0.1, 0.86), (0.3, 0.2), (0.62, 0.62), (0.9, 0.14)]; line(&v, st); for a in v { p.circle_filled(q(a.0, a.1), 0.08 * s, acc); } }
        Icon::Join => { line(&[(0.1, 0.88), (0.5, 0.55)], st); line(&[(0.9, 0.88), (0.5, 0.55)], st); p.circle_filled(q(0.5, 0.55), 0.1 * s, acc); line(&[(0.5, 0.08), (0.5, 0.36)], sa); line(&[(0.38, 0.25), (0.5, 0.37), (0.62, 0.25)], sa); }
        Icon::Unsnap => { line(&[(0.1, 0.88), (0.36, 0.55)], st); line(&[(0.9, 0.88), (0.64, 0.55)], st); p.circle_filled(q(0.36, 0.55), 0.08 * s, acc); p.circle_filled(q(0.64, 0.55), 0.08 * s, acc); line(&[(0.42, 0.22), (0.12, 0.22)], sa); line(&[(0.22, 0.12), (0.12, 0.22), (0.22, 0.32)], sa); line(&[(0.58, 0.22), (0.88, 0.22)], sa); line(&[(0.78, 0.12), (0.88, 0.22), (0.78, 0.32)], sa); }
        Icon::Fillet => { line(&[(0.15, 0.12), (0.15, 0.5)], st); line(&arc((0.5, 0.5), 0.35, 180.0, 270.0), sa); line(&[(0.5, 0.85), (0.9, 0.85)], st); }
        Icon::Chamfer => { line(&[(0.15, 0.12), (0.15, 0.55)], st); line(&[(0.15, 0.55), (0.45, 0.85)], sa); line(&[(0.45, 0.85), (0.9, 0.85)], st); }
        Icon::Trim2 => { line(&[(0.35, 0.12), (0.35, 0.88)], st); line(&[(0.65, 0.12), (0.65, 0.88)], st); line(&[(0.06, 0.5), (0.35, 0.5)], st); line(&[(0.65, 0.5), (0.94, 0.5)], st); line(&[(0.43, 0.42), (0.57, 0.58)], sa); line(&[(0.43, 0.58), (0.57, 0.42)], sa); }
        Icon::Extend => { line(&[(0.88, 0.1), (0.88, 0.9)], st); line(&[(0.08, 0.5), (0.42, 0.5)], st); line(&[(0.42, 0.5), (0.84, 0.5)], sa); head((0.84, 0.5), 0.16, 0.0, sa); }
        Icon::SketchMirror => { for k in 0..5 { let y = 0.06 + k as f32 * 0.19; line(&[(0.5, y), (0.5, y + 0.1)], sa); } shut(&[(0.42, 0.22), (0.1, 0.8), (0.42, 0.8)], st); shut(&[(0.58, 0.22), (0.9, 0.8), (0.58, 0.8)], sa); }
        Icon::Helper => { for k in 0..4 { let a = 0.08 + k as f32 * 0.23; line(&[(a, 0.92 - k as f32 * 0.23), (a + 0.13, 0.79 - k as f32 * 0.23)], sa); } circ((0.12, 0.88), 0.06, st); circ((0.88, 0.12), 0.06, st); }
        // An opened-out box: a middle panel with fingers along its sides.
        Icon::Makers => { rect((0.3, 0.3), (0.7, 0.7), st); for k in 0..2 { let y = 0.36 + k as f32 * 0.18; line(&[(0.3, y), (0.14, y), (0.14, y + 0.1), (0.3, y + 0.1)], sa); line(&[(0.7, y), (0.86, y), (0.86, y + 0.1), (0.7, y + 0.1)], sa); } line(&[(0.36, 0.3), (0.36, 0.12), (0.64, 0.12), (0.64, 0.3)], st); line(&[(0.36, 0.7), (0.36, 0.88), (0.64, 0.88), (0.64, 0.7)], st); }
        // An O held by two bridges.
        Icon::AlignDots => { rect((0.3, 0.34), (0.86, 0.9), st); for x in [0.3, 0.58, 0.86] { p.circle_filled(q(x, 0.12), 0.075 * s, acc); } for y in [0.34, 0.62, 0.9] { p.circle_filled(q(0.08, y), 0.075 * s, acc); } }
        Icon::Merge => { line(&arc((0.36, 0.5), 0.28, 48.0, 312.0), st); line(&arc((0.64, 0.5), 0.28, -132.0, 132.0), st); circ((0.64, 0.5), 0.1, sa); }
        Icon::Hole => { circ((0.5, 0.5), 0.38, st); for (a, b) in [((0.24, 0.62), (0.62, 0.24)), ((0.32, 0.78), (0.78, 0.32)), ((0.2, 0.44), (0.44, 0.2)), ((0.56, 0.8), (0.8, 0.56))] { line(&[a, b], sa); } }
        Icon::Bridges => { line(&arc((0.5, 0.5), 0.36, 100.0, 260.0), st); line(&arc((0.5, 0.5), 0.36, -80.0, 80.0), st); line(&arc((0.5, 0.5), 0.18, 115.0, 245.0), st); line(&arc((0.5, 0.5), 0.18, -65.0, 65.0), st); for y in [(0.14, 0.32), (0.68, 0.86)] { line(&[(0.44, y.0), (0.44, y.1)], sa); line(&[(0.56, y.0), (0.56, y.1)], sa); } }
        Icon::Sketch => { rect((0.14, 0.3), (0.62, 0.86), st); line(&arc((0.62, 0.58), 0.28, -90.0, 90.0), st); for a in [(0.14, 0.3), (0.62, 0.3), (0.62, 0.86), (0.14, 0.86)] { p.circle_filled(q(a.0, a.1), 0.07 * s, acc); } line(&[(0.14, 0.14), (0.62, 0.14)], sa); line(&[(0.14, 0.08), (0.14, 0.2)], sa); line(&[(0.62, 0.08), (0.62, 0.2)], sa); }
        // A wand with a sparkle at its tip.
        Icon::Wand => { line(&[(0.1, 0.9), (0.6, 0.4)], Stroke::new(2.6, col)); for (dx, dy) in [(0.0, -0.2), (0.0, 0.2), (-0.2, 0.0), (0.2, 0.0)] { line(&[(0.72, 0.28), (0.72 + dx, 0.28 + dy)], sa); } for (dx, dy) in [(0.12, 0.12), (-0.12, 0.12), (0.12, -0.12), (-0.12, -0.12)] { line(&[(0.72, 0.28), (0.72 + dx * 0.8, 0.28 + dy * 0.8)], Stroke::new(1.2, acc)); } }
        Icon::Rect => rect((0.1, 0.22), (0.9, 0.78), st),
        Icon::Ellipse => shut(&ring((0.5, 0.5), 0.42, 0.32, 40, 0.0, None), st),
        Icon::Polygon => shut(&ring((0.5, 0.52), 0.44, 0.44, 6, 0.0, None), st),
        Icon::Star => shut(&ring((0.5, 0.55), 0.46, 0.46, 5, 0.0, Some(0.42)), st),
        Icon::Group | Icon::Ungroup => {
            let (a, b) = if ic == Icon::Group { (((0.2, 0.22), (0.5, 0.52)), (0.64, 0.64)) } else { (((0.1, 0.1), (0.4, 0.4)), (0.72, 0.72)) };
            rect(a.0, a.1, st); circ(b, 0.18, st);
            if ic == Icon::Group { for (x, y, dx, dy) in [(0.04, 0.04, 1.0, 1.0), (0.96, 0.04, -1.0, 1.0), (0.96, 0.96, -1.0, -1.0), (0.04, 0.96, 1.0, -1.0)] { line(&[(x + 0.2 * dx, y), (x, y), (x, y + 0.2 * dy)], sa); } }
            else { line(&[(0.56, 0.12), (0.88, 0.44)], Stroke::new(1.4, acc)); line(&[(0.12, 0.56), (0.44, 0.88)], Stroke::new(1.4, acc)); }
        }
        Icon::Lock => { line(&arc((0.5, 0.44), 0.2, 0.0, 180.0), st); boxf((0.2, 0.44), (0.8, 0.92), col); p.circle_filled(q(0.5, 0.64), 0.07 * s, bg); line(&[(0.5, 0.66), (0.5, 0.8)], Stroke::new(2.0, bg)); }
        Icon::MirrorH | Icon::MirrorV => { for i in 0..5 { let y = 0.04 + i as f32 * 0.2; line(&[(0.5, y), (0.5, y + 0.1)], sa); } fill(&[(0.08, 0.2), (0.4, 0.5), (0.08, 0.8)], col); shut(&[(0.92, 0.2), (0.6, 0.5), (0.92, 0.8)], st); }
        Icon::AlignL | Icon::AlignR | Icon::AlignT | Icon::AlignB => { line(&[(0.08, 0.04), (0.08, 0.96)], sa); boxf((0.16, 0.18), (0.88, 0.42), col); boxf((0.16, 0.58), (0.62, 0.82), col); }
        Icon::AlignCx | Icon::AlignCy => { boxf((0.12, 0.18), (0.88, 0.42), col); boxf((0.28, 0.58), (0.72, 0.82), col); line(&[(0.5, 0.04), (0.5, 0.96)], sa); }
        Icon::Front => { rect((0.08, 0.08), (0.6, 0.6), st); boxf((0.38, 0.38), (0.92, 0.92), acc); }
        Icon::Back => { boxf((0.08, 0.08), (0.6, 0.6), acc); boxf((0.38, 0.38), (0.92, 0.92), bg); rect((0.38, 0.38), (0.92, 0.92), st); }
        Icon::Adjust => { circ((0.5, 0.5), 0.4, st); let mut v = arc((0.5, 0.5), 0.4, 90.0, 270.0); v.push((0.5, 0.5)); fill(&v, acc); }
        // A moth: broad wings held flat, a thick body and feathery antennae.
        Icon::Trace => {
            // A wing: from the body out along `a`..`b`, round the bulging outer edge (control point `c`) to `d`.
            let wing = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), e: (f32, f32)| -> Vec<(f32, f32)> {
                let mut v = vec![a, b];
                for k in 1..=10 { let t = k as f32 / 10.0; let u = 1.0 - t; v.push((u * u * b.0 + 2.0 * u * t * c.0 + t * t * d.0, u * u * b.1 + 2.0 * u * t * c.1 + t * t * d.1)); }
                v.push(e);
                v
            };
            for m in [1.0f32, -1.0] {
                let x = |v: f32| 0.5 + (v - 0.5) * m;
                let hind = wing((x(0.47), 0.5), (x(0.2), 0.56), (x(0.12), 0.82), (x(0.36), 0.8), (x(0.47), 0.68));
                let fore = wing((x(0.47), 0.3), (x(0.05), 0.3), (x(-0.02), 0.6), (x(0.2), 0.62), (x(0.47), 0.56));
                fill(&hind, bg.lerp_to_gamma(acc, 0.35)); shut(&hind, st);
                fill(&fore, bg.lerp_to_gamma(acc, 0.6)); shut(&fore, st);
                // A spot and a band across the forewing.
                p.circle_filled(q(x(0.25), 0.42), 0.04 * s, col);
                line(&[(x(0.13), 0.36), (x(0.2), 0.55)], Stroke::new(1.0, col));
                // Feathery antenna: teeth on both sides.
                let (a, b) = ((x(0.47), 0.3), (x(0.32), 0.05));
                line(&[a, b], st);
                for k in 1..6 {
                    let t = k as f32 / 6.0;
                    let c = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    let l = 0.05 * (1.0 - t * 0.5);
                    line(&[(c.0 - l * m, c.1 + l * 0.2), c, (c.0 + l * 0.6 * m, c.1 + l * 0.8)], Stroke::new(1.0, col));
                }
            }
            // A thick, fuzzy body with stripes.
            fill(&ring((0.5, 0.5), 0.07, 0.24, 18, 0.0, None), col);
            for y in [0.56, 0.63, 0.7] { line(&[(0.45, y), (0.55, y)], Stroke::new(1.0, bg)); }
        }
        Icon::Frame => { for i in 0..4 { let t = 0.1 + i as f32 * 0.2; line(&[(t, 0.14), (t + 0.11, 0.14)], sa); line(&[(t, 0.86), (t + 0.11, 0.86)], sa); line(&[(0.1, t + 0.04), (0.1, t + 0.15)], sa); line(&[(0.9, t + 0.04), (0.9, t + 0.15)], sa); } circ((0.5, 0.5), 0.12, st); }
        Icon::Start => { let g = if acc == col { col } else { GREEN }; fill(&[(0.22, 0.1), (0.86, 0.5), (0.22, 0.9)], g); }
        Icon::Pause => { boxf((0.22, 0.14), (0.42, 0.86), col); boxf((0.58, 0.14), (0.78, 0.86), col); }
        Icon::Home => { shut(&[(0.5, 0.08), (0.92, 0.48), (0.8, 0.48), (0.8, 0.92), (0.2, 0.92), (0.2, 0.48), (0.08, 0.48)], st); boxf((0.42, 0.62), (0.58, 0.92), acc); }
        Icon::Pan => { for (dx, dy) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { let tip = (0.5 + 0.44 * dx, 0.5 + 0.44 * dy); line(&[(0.5, 0.5), tip], st); head(tip, 0.14 * dx, 0.14 * dy, sa); } }
        Icon::ZoomSel => { circ((0.42, 0.42), 0.3, st); line(&[(0.64, 0.64), (0.92, 0.92)], Stroke::new(3.0, col)); rect((0.3, 0.32), (0.54, 0.52), sa); }
        Icon::Preview => { rect((0.06, 0.12), (0.94, 0.7), st); line(&[(0.5, 0.7), (0.5, 0.86)], st); line(&[(0.3, 0.88), (0.7, 0.88)], st); line(&[(0.16, 0.56), (0.4, 0.3), (0.58, 0.48), (0.84, 0.24)], sa); }
        Icon::Settings => { let v = ring((0.5, 0.5), 0.42, 0.42, 8, 22.5, Some(0.72)); shut(&v, st); circ((0.5, 0.5), 0.13, sa); }
        Icon::Device => { rect((0.08, 0.3), (0.92, 0.82), st); line(&[(0.5, 0.3), (0.5, 0.1)], st); boxf((0.4, 0.04), (0.6, 0.14), col); line(&[(0.5, 0.82), (0.5, 0.97)], Stroke::new(2.0, if acc == col { col } else { RED })); line(&[(0.18, 0.56), (0.42, 0.56)], sa); }
        Icon::MirrorLine => { line(&[(0.1, 0.9), (0.9, 0.1)], sa); fill(&[(0.1, 0.62), (0.1, 0.22), (0.4, 0.22)], col); shut(&[(0.38, 0.9), (0.78, 0.9), (0.78, 0.6)], st); }
        Icon::AlignCenters => { circ((0.5, 0.5), 0.36, st); line(&[(0.5, 0.02), (0.5, 0.98)], sa); line(&[(0.02, 0.5), (0.98, 0.5)], sa); p.circle_filled(q(0.5, 0.5), 0.08 * s, col); }
        Icon::DistH | Icon::DistV => { for x in [0.08, 0.92] { line(&[(x, 0.06), (x, 0.94)], sa); } boxf((0.22, 0.3), (0.38, 0.7), col); boxf((0.62, 0.3), (0.78, 0.7), col); }
        Icon::SameW | Icon::SameH => { rect((0.1, 0.12), (0.9, 0.38), st); rect((0.1, 0.62), (0.9, 0.88), st); line(&[(0.1, 0.5), (0.9, 0.5)], sa); head((0.1, 0.5), -0.12, 0.0, sa); head((0.9, 0.5), 0.12, 0.0, sa); }
        Icon::MoveSel => { rect((0.06, 0.4), (0.46, 0.8), Stroke::new(1.2, col.gamma_multiply(0.6))); rect((0.44, 0.16), (0.84, 0.56), st); line(&[(0.26, 0.6), (0.6, 0.38)], sa); head((0.6, 0.38), 0.12, -0.08, sa); }
        Icon::Shapes => { rect((0.06, 0.06), (0.56, 0.56), st); circ((0.64, 0.64), 0.28, sa); }
        Icon::Nodes => { let v = [(0.1, 0.8), (0.3, 0.2), (0.7, 0.3), (0.9, 0.85)]; line(&v, st); for a in v { boxf((a.0 - 0.07, a.1 - 0.07), (a.0 + 0.07, a.1 + 0.07), bg); rect((a.0 - 0.07, a.1 - 0.07), (a.0 + 0.07, a.1 + 0.07), sa); } }
        Icon::Trim => { line(&[(0.06, 0.5), (0.36, 0.5)], st); line(&[(0.64, 0.5), (0.94, 0.5)], st); line(&[(0.5, 0.08), (0.5, 0.92)], st); let w = Stroke::new(2.0, if acc == col { col } else { RED }); line(&[(0.38, 0.36), (0.62, 0.64)], w); line(&[(0.62, 0.36), (0.38, 0.64)], w); }
        Icon::Tabs => { line(&[(0.1, 0.3), (0.1, 0.1), (0.4, 0.1)], st); line(&[(0.6, 0.1), (0.9, 0.1), (0.9, 0.9), (0.6, 0.9)], st); line(&[(0.4, 0.9), (0.1, 0.9), (0.1, 0.7)], st); line(&[(0.1, 0.42), (0.1, 0.58)], sa); line(&[(0.44, 0.1), (0.56, 0.1)], sa); }
        Icon::Text => { line(&[(0.14, 0.92), (0.5, 0.08), (0.86, 0.92)], Stroke::new(2.4, col)); line(&[(0.28, 0.62), (0.72, 0.62)], sa); }
        Icon::Pin => { let mut v = arc((0.5, 0.38), 0.3, -30.0, 210.0); v.push((0.5, 0.94)); shut(&v, st); p.circle_filled(q(0.5, 0.38), 0.1 * s, acc); }
        // A craft knife: a slanted blade with its cutting edge in the accent colour, on a handle.
        Icon::Knife => { fill(&[(0.08, 0.92), (0.5, 0.5), (0.62, 0.62), (0.2, 1.0)], col); fill(&[(0.5, 0.5), (0.92, 0.08), (0.62, 0.62)], acc); shut(&[(0.5, 0.5), (0.92, 0.08), (0.62, 0.62)], st); }
        // An eraser block, tilted, with its rubbed end, and the gap it leaves in a line.
        Icon::Eraser => { line(&[(0.04, 0.86), (0.3, 0.86)], st); line(&[(0.62, 0.86), (0.96, 0.86)], st); shut(&[(0.3, 0.62), (0.62, 0.3), (0.9, 0.58), (0.58, 0.9)], st); fill(&[(0.3, 0.62), (0.46, 0.46), (0.74, 0.74), (0.58, 0.9)], acc); }
        // A pencil and the wavy line it drew.
        Icon::Freehand => { let v: Vec<(f32, f32)> = (0..=20).map(|i| { let t = i as f32 / 20.0; (0.06 + 0.5 * t, 0.78 + 0.12 * (t * 9.0).sin()) }).collect(); line(&v, sa); fill(&[(0.56, 0.7), (0.88, 0.18), (0.98, 0.28), (0.66, 0.8)], col); fill(&[(0.56, 0.7), (0.66, 0.8), (0.52, 0.86)], acc); }
        // Picture selection tools: a dashed box, a lasso loop with its rope, a lasso of straight sides with its corners,
        // a horseshoe magnet, and a picture with a dashed selection (what to do with the selection).
        Icon::BoxSel => {
            let d = |a: (f32, f32), b: (f32, f32)| { for k in 0..4 { let (t0, t1) = (k as f32 / 4.0, (k as f32 + 0.55) / 4.0); line(&[(a.0 + (b.0 - a.0) * t0, a.1 + (b.1 - a.1) * t0), (a.0 + (b.0 - a.0) * t1, a.1 + (b.1 - a.1) * t1)], st); } };
            d((0.1, 0.12), (0.9, 0.12)); d((0.9, 0.12), (0.9, 0.82)); d((0.9, 0.82), (0.1, 0.82)); d((0.1, 0.82), (0.1, 0.12));
            boxf((0.06, 0.08), (0.18, 0.2), acc); boxf((0.82, 0.74), (0.94, 0.86), acc);
        }
        Icon::Lasso => {
            let mut v = arc((0.52, 0.36), 0.34, 0.0, 360.0); v.iter_mut().for_each(|p| p.1 = 0.36 + (p.1 - 0.36) * 0.7); line(&v, st);
            line(&[(0.3, 0.56), (0.24, 0.72), (0.3, 0.84), (0.18, 0.96)], sa); circ((0.25, 0.73), 0.05, sa);
        }
        Icon::PolyLasso => {
            let v = [(0.12, 0.3), (0.5, 0.1), (0.9, 0.36), (0.72, 0.84), (0.24, 0.76)];
            shut(&v, st);
            for c in v { boxf((c.0 - 0.06, c.1 - 0.06), (c.0 + 0.06, c.1 + 0.06), acc); }
        }
        Icon::Magnet => {
            let v = arc((0.5, 0.48), 0.3, 0.0, 180.0); let mut u = vec![(0.2, 0.08)]; u.extend(v.iter().rev().copied()); u.push((0.8, 0.08));
            line(&u, Stroke::new(4.0, col));
            boxf((0.12, 0.04), (0.28, 0.2), acc); boxf((0.72, 0.04), (0.88, 0.2), acc);
        }
        Icon::PicMenu => {
            rect((0.06, 0.12), (0.94, 0.88), st);
            line(&[(0.1, 0.82), (0.38, 0.46), (0.56, 0.68), (0.7, 0.54), (0.9, 0.8)], st); circ((0.72, 0.3), 0.07, st);
            for (a, b) in [((0.22, 0.3), (0.46, 0.3)), ((0.22, 0.3), (0.22, 0.5))] { line(&[a, b], sa); }
        }
        Icon::Measure => { shut(&[(0.04, 0.7), (0.7, 0.04), (0.96, 0.3), (0.3, 0.96)], st); for i in 1..6 { let t = i as f32 / 6.0; let (x, y) = (0.04 + 0.66 * t, 0.7 - 0.66 * t); let k = if i % 2 == 0 { 0.16 } else { 0.1 }; line(&[(x, y), (x + k, y + k)], sa); } }
        Icon::Offset => { circ((0.5, 0.5), 0.42, sa); circ((0.5, 0.5), 0.26, st); circ((0.5, 0.5), 0.1, st); }
        Icon::Boolean => { rect((0.08, 0.08), (0.62, 0.62), st); boxf((0.38, 0.38), (0.62, 0.62), acc); rect((0.38, 0.38), (0.92, 0.92), st); }
        Icon::Array => { for j in 0..3 { for i in 0..3 { let (x, y) = (0.06 + i as f32 * 0.32, 0.06 + j as f32 * 0.32); if i == 0 && j == 0 { boxf((x, y), (x + 0.24, y + 0.24), acc); } else { rect((x, y), (x + 0.24, y + 0.24), st); } } } }
        Icon::Rotary => { shut(&ring((0.3, 0.5), 0.14, 0.36, 24, 0.0, None), st); line(&[(0.3, 0.14), (0.86, 0.14)], st); line(&[(0.3, 0.86), (0.86, 0.86)], st); line(&arc((0.86, 0.5), 0.36, -90.0, 90.0), st); line(&[(0.5, 0.36), (0.66, 0.5), (0.5, 0.64)], sa); }
        Icon::Dock => { line(&[(0.08, 0.06), (0.08, 0.94)], Stroke::new(2.6, col)); boxf((0.16, 0.3), (0.48, 0.7), acc); line(&[(0.92, 0.5), (0.58, 0.5)], st); head((0.58, 0.5), -0.14, 0.0, st); }
        Icon::RotCw | Icon::RotCcw => { let v = arc((0.5, 0.52), 0.34, 300.0, 90.0); line(&v, st); head((0.5, 0.18), -0.16, 0.0, sa); boxf((0.42, 0.44), (0.58, 0.6), acc); }
        Icon::Unlock => { line(&arc((0.66, 0.36), 0.18, 0.0, 180.0), st); boxf((0.14, 0.46), (0.7, 0.92), col); p.circle_filled(q(0.42, 0.66), 0.07 * s, bg); }
    }
}
