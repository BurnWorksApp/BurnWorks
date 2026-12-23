//! The tool column's buttons in your own order. Right-click the column > Rearrange buttons: the buttons stop working
//! as tools, and each can be dragged to another place in its group; Done ends it. The order is kept in Settings
//! (prefs.tool_order) and Reset button order puts the usual order back.

use super::*;
use Act::*;

/// One button of the tool column: a tool or command, or a button that drops down a list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Tool(Act, Icon), Menu(&'static str) }

impl Item {
    /// The name the order is saved by.
    pub fn key(&self) -> String { match self { Item::Tool(a, _) => format!("{a:?}"), Item::Menu(m) => format!("menu:{m}") } }
    fn icon(&self) -> Icon {
        match self { Item::Tool(_, i) => *i, Item::Menu(m) => match *m { "shapes" => Icon::Shapes, "picsel" => Icon::PicMenu, "makers" => Icon::Makers, "boolean" => Icon::Boolean, _ => Icon::Array } }
    }
}

/// The usual buttons of group `g`: 0 Tools, 1 Sketch, 2 Shape tools.
pub fn defaults(g: usize) -> Vec<Item> {
    use Item::*;
    match g {
        0 => vec![Tool(ToolSelect, Icon::Select), Tool(ToolPen, Icon::Pen), Menu("shapes"), Tool(AlignDots, Icon::AlignDots), Tool(Merge, Icon::Merge), Tool(ToggleHole, Icon::Hole), Tool(EditNodes, Icon::Nodes), Tool(TrimShapes, Icon::Trim), Tool(AddTabs, Icon::Tabs), Tool(EditText, Icon::Text), Tool(PositionLaser, Icon::Pin), Tool(Measure, Icon::Measure), Tool(ToolFreehand, Icon::Freehand), Tool(ToolKnife, Icon::Knife), Tool(ToolEraser, Icon::Eraser),
            Tool(ToolWand, Icon::Wand), Tool(ToolBoxSel, Icon::BoxSel), Tool(ToolLasso, Icon::Lasso), Tool(ToolPolyLasso, Icon::PolyLasso), Tool(ToolMagnet, Icon::Magnet), Tool(TraceImage, Icon::Trace), Menu("picsel"), Menu("makers")],
        1 => vec![Tool(ToolSpline, Icon::Spline), Tool(ToolArc3, Icon::Arc3), Tool(ToolSketchLine, Icon::SketchLine), Tool(EditSketch, Icon::Sketch), Tool(SketchJoin, Icon::Join), Tool(SketchUnsnap, Icon::Unsnap), Tool(SketchFillet, Icon::Fillet), Tool(SketchChamfer, Icon::Chamfer), Tool(SketchTrim, Icon::Trim2), Tool(SketchExtend, Icon::Extend), Tool(SketchMirror, Icon::SketchMirror), Tool(SketchHelper, Icon::Helper)],
        _ => vec![Tool(Offset, Icon::Offset), Menu("boolean"), Menu("array"), Tool(StencilBridges, Icon::Bridges)],
    }
}

/// Group `g`'s buttons in the saved order. Buttons the saved order does not name (added in a later version) go
/// where they usually are: right after the button they usually follow (first, if they usually come first), so a
/// new button is not hidden at the bottom of a long column.
pub fn ordered(g: usize, saved: &[Vec<String>]) -> Vec<Item> {
    let d = defaults(g);
    let Some(s) = saved.get(g) else { return d };
    let mut out: Vec<Item> = Vec::with_capacity(d.len());
    for k in s { if let Some(i) = d.iter().find(|i| i.key() == *k) { if !out.contains(i) { out.push(*i); } } }
    for (n, i) in d.iter().enumerate() {
        if out.contains(i) { continue; }
        let at = if n == 0 { 0 } else { out.iter().position(|o| *o == d[n - 1]).map_or(out.len(), |p| p + 1) };
        out.insert(at, *i);
    }
    out
}

/// The saved order after moving the button at `from` to place `to` (in the list as it is shown).
pub fn moved(g: usize, saved: &[Vec<String>], from: usize, to: usize) -> Vec<Vec<String>> {
    let mut keys: Vec<String> = ordered(g, saved).iter().map(|i| i.key()).collect();
    if from < keys.len() && to < keys.len() && from != to { let k = keys.remove(from); keys.insert(to, k); }
    let mut all = saved.to_vec();
    while all.len() < 3 { all.push(vec![]); }
    for (h, v) in all.iter_mut().enumerate() { if v.is_empty() { *v = defaults(h).iter().map(|i| i.key()).collect(); } }
    all[g] = keys;
    all
}

/// The start of a bar while rearranging: Done, and where there is room (a bar that runs across), what to do.
pub fn arrange_note(ui: &mut egui::Ui, on: &mut bool, down: bool) {
    let done = egui::Button::new(if down { RichText::new("Done").small() } else { RichText::new("Done") }).wrap_mode(egui::TextWrapMode::Extend);
    if ui.add(done).on_hover_text("Stop rearranging: the buttons work again").clicked() { *on = false; }
    if !down { ui.label(RichText::new("Drag to reorder").small().color(icons::ACCENT)); }
}

impl App {
    /// One group of the tool column: its buttons, or while rearranging, buttons to drag.
    pub(super) fn tool_group(&mut self, ui: &mut egui::Ui, g: usize, s: &Snap) {
        let items = ordered(g, &self.prefs.tool_order);
        let mut rects = Vec::with_capacity(items.len());
        for (k, it) in items.iter().enumerate() {
            if self.arrange {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::drag());
                let v = ui.visuals().clone();
                let lifted = self.arrange_drag == Some((g, k));
                ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, if lifted { icons::ACCENT } else { v.weak_text_color() }), StrokeKind::Inside);
                icons::paint(ui.painter(), r.shrink(5.0), it.icon(), if lifted { v.weak_text_color() } else { v.text_color() }, icons::ACCENT, v.panel_fill);
                if resp.drag_started() { self.arrange_drag = Some((g, k)); }
                resp.on_hover_cursor(egui::CursorIcon::Grab);
                rects.push(r);
            } else {
                self.tool_button(ui, it, s);
            }
        }
        if !self.arrange || rects.is_empty() { return; }
        let Some((dg, from)) = self.arrange_drag else { return };
        if dg != g { return; }
        let p = ui.input(|i| i.pointer.interact_pos());
        if let Some(p) = p.filter(|_| self.bar_down) { bars::scroll_at_ends(ui, p); }
        let to = p.and_then(|p| rects.iter().position(|r| r.expand(2.0).contains(p)));
        if let Some(t) = to.filter(|&t| t != from) {
            // Where it will go: a line before (or after, when moving down) the button under the pointer.
            let r = rects[t];
            let y = if t > from { r.bottom() + 1.5 } else { r.top() - 1.5 };
            ui.painter().line_segment([Pos2::new(r.left() - 2.0, y), Pos2::new(r.right() + 2.0, y)], Stroke::new(3.0, icons::ACCENT));
        }
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(t) = to { self.prefs.tool_order = moved(g, &self.prefs.tool_order, from, t); panels::save_json("settings.json", &self.prefs); }
            self.arrange_drag = None;
        }
    }

    /// A tool column button as it normally works.
    fn tool_button(&mut self, ui: &mut egui::Ui, it: &Item, s: &Snap) {
        match *it {
            Item::Tool(a, ic) => self.tb(ui, a, ic, s),
            Item::Menu("shapes") => { let on = matches!(self.tool, Tool::Rect | Tool::Circle | Tool::Ellipse | Tool::Polygon | Tool::Star | Tool::DualStar); self.tb_menu(ui, Icon::Shapes, "Draw Shape: rectangle, circle, ellipse, triangle, pentagon, polygon, octagon, star", on, &SHAPES, s); }
            Item::Menu("picsel") => self.tb_menu(ui, Icon::PicMenu, "Picture selection: erase it, keep only it (trims the picture), invert it, or make a cut line round it", false, &actions::PICSEL_ACTS, s),
            Item::Menu("makers") => { let on = self.makers.open; self.tb_menu(ui, Icon::Makers, "Makers: box with finger joints, living hinge, jigsaw puzzle, gear, sign, keychain, ornament, packaging", on, &[MakerBox, MakerHinge, MakerJigsaw, MakerGear, MakerSign, MakerPack], s); }
            Item::Menu("boolean") => self.tb_menu(ui, Icon::Boolean, "Weld and Boolean tools", false, &[Weld, Union, Subtract, Intersect, BoolAssistant], s),
            Item::Menu(_) => self.tb_menu(ui, Icon::Array, "Grid / Array, Circular Array, Copy Along Path", false, &[GridArray, CircularArray, CopyAlongPath], s),
        }
    }

    /// Window menu, and right-click on a grip: rearrange the buttons of the top bar and the tool column, or put them
    /// back in the usual order.
    pub(super) fn tool_column_menu(&mut self, ui: &mut egui::Ui) {
        if ui.button(if self.arrange { "Done rearranging" } else { "Rearrange buttons" }).on_hover_text("Drag the buttons of the top toolbar and the tool column into the order you like. While rearranging, the buttons do nothing else.").clicked() { self.arrange = !self.arrange; self.arrange_drag = None; self.main_drag = None; ui.close(); }
        if ui.add_enabled(!self.prefs.tool_order.is_empty() || !self.prefs.main_order.is_empty(), egui::Button::new("Reset button order")).on_hover_text("Puts the buttons of the top toolbar and the tool column back in the usual order").clicked() { self.prefs.tool_order.clear(); self.prefs.main_order.clear(); panels::save_json("settings.json", &self.prefs); ui.close(); }
    }
}
