//! The Main and Arrange toolbars' buttons in your own order. Window > Rearrange buttons (or right-click a grip) is one
//! mode for this bar and the tool column (tool_order.rs): the buttons stop working as commands, and each one, and each
//! dividing line, can be dragged to any place along the bar; Done ends it. The order is kept in Settings
//! (prefs.main_order) and Reset button order puts the usual order back.

use super::*;
use Act::*;

/// One thing on the bar: a command, a button that drops down a list, or a dividing line.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item { Tool(Act, Icon), Menu(&'static str), Line(u8) }

impl Item {
    /// The name the order is saved by.
    pub fn key(&self) -> String { match self { Item::Tool(a, _) => format!("{a:?}"), Item::Menu(m) => format!("menu:{m}"), Item::Line(n) => format!("line:{n}") } }
    fn icon(&self) -> Option<Icon> {
        Some(match self { Item::Tool(_, i) => *i, Item::Menu(m) => match *m { "align v" => Icon::AlignCx, "align h" => Icon::AlignCy, "spread v" => Icon::DistV, _ => Icon::DistH }, Item::Line(_) => return None })
    }
    fn name(&self) -> &'static str {
        match self { Item::Tool(a, _) => actions::info(*a).0, Item::Menu(m) => match *m { "align v" => "Align Vertically", "align h" => "Align Horizontally", "spread v" => "Distribute Vertically", _ => "Distribute Horizontally" }, Item::Line(_) => "Dividing line" }
    }
}

/// The usual order, with the toolbar (in the Window menu) that each thing belongs to: 0 Main, 5 Arrange, 6 Arrange (long).
pub fn defaults() -> Vec<(usize, Item)> {
    use Item::*;
    let main = [Tool(New, Icon::New), Tool(Open, Icon::Open), Tool(Save, Icon::Save), Tool(Import, Icon::Import), Line(1),
        Tool(Undo, Icon::Undo), Tool(Redo, Icon::Redo), Line(2),
        Tool(Cut, Icon::Cut), Tool(Copy, Icon::Copy), Tool(Paste, Icon::Paste), Tool(Delete, Icon::Delete), Line(3),
        Tool(PanView, Icon::Pan), Tool(ZoomPage, Icon::ZoomFit), Tool(ZoomIn, Icon::ZoomIn), Tool(ZoomOut, Icon::ZoomOut), Tool(ZoomSelection, Icon::ZoomSel), Line(4),
        Tool(Preview, Icon::Preview), Line(5), Tool(Settings, Icon::Settings), Tool(DeviceSettings, Icon::Device), Line(6)];
    let arrange = [Tool(Group, Icon::Group), Tool(Ungroup, Icon::Ungroup), Line(7),
        Tool(FlipV, Icon::MirrorV), Tool(FlipH, Icon::MirrorH), Tool(MirrorLine, Icon::MirrorLine), Line(8),
        Tool(AlignCenters, Icon::AlignCenters), Menu("align v"), Menu("align h"), Line(9), Menu("spread v"), Menu("spread h"), Line(10),
        Tool(SameWidth, Icon::SameW), Tool(SameHeight, Icon::SameH), Tool(MoveSelection, Icon::MoveSel)];
    let long = [Line(11), Tool(AlignLeft, Icon::AlignL), Tool(AlignHCenter, Icon::AlignCx), Tool(AlignRight, Icon::AlignR), Tool(AlignTop, Icon::AlignT), Tool(AlignVCenter, Icon::AlignCy), Tool(AlignBottom, Icon::AlignB),
        Tool(Rot90Ccw, Icon::RotCcw), Tool(Rot90Cw, Icon::RotCw), Tool(PushFront, Icon::Front), Tool(PushBack, Icon::Back), Tool(Lock, Icon::Lock), Tool(Unlock, Icon::Unlock)];
    main.into_iter().map(|i| (0, i)).chain(arrange.into_iter().map(|i| (5, i))).chain(long.into_iter().map(|i| (6, i))).collect()
}

/// Everything in the saved order. What the saved order does not name (buttons of a later version) goes at the end.
fn ordered(saved: &[String]) -> Vec<(usize, Item)> {
    let mut d = defaults();
    let mut out = Vec::with_capacity(d.len());
    for k in saved { if let Some(p) = d.iter().position(|i| i.1.key() == *k) { out.push(d.remove(p)); } }
    out.extend(d);
    out
}

/// What the bar shows with the toolbars in `on` switched on. Dividing lines with nothing between them, or at an end,
/// are left out, except while rearranging (`all`): then every line can be taken hold of.
pub fn shown(saved: &[String], on: &[bool], all: bool) -> Vec<Item> {
    let v: Vec<Item> = ordered(saved).into_iter().filter(|(b, _)| on.get(*b).copied().unwrap_or(false)).map(|x| x.1).collect();
    if all { return v; }
    without_lone_lines(v)
}

/// Dividing lines with nothing between them, or at an end, left out.
fn without_lone_lines(v: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(v.len());
    for i in v { if !matches!(i, Item::Line(_)) || out.last().is_some_and(|l| !matches!(l, Item::Line(_))) { out.push(i); } }
    if matches!(out.last(), Some(Item::Line(_))) { out.pop(); }
    out
}

/// The order to save after putting `from` just before (or `after`) `to`. Empty when that is the usual order.
pub fn moved(saved: &[String], from: &str, to: &str, after: bool) -> Vec<String> {
    let usual: Vec<String> = defaults().iter().map(|i| i.1.key()).collect();
    let mut keys: Vec<String> = ordered(saved).iter().map(|i| i.1.key()).collect();
    if from != to && keys.iter().any(|k| k == to) {
        if let Some(f) = keys.iter().position(|k| k == from) {
            let k = keys.remove(f);
            let t = keys.iter().position(|k| k == to).unwrap_or(0) + after as usize;
            keys.insert(t, k);
        }
    }
    if keys == usual { vec![] } else { keys }
}

impl App {
    /// The Main and Arrange buttons, or while rearranging, buttons to drag.
    pub(super) fn main_buttons(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let mut items = shown(&self.prefs.main_order, &self.bars, self.arrange);
        if self.prefs.beginner { items = without_lone_lines(items.into_iter().filter(|i| match i { Item::Tool(a, _) => !self.hides(*a), Item::Menu(m) => !self.hides_all(match *m { "spread v" => &[DistVSpaced, DistVCentered, MoveVTogether], "spread h" => &[DistHSpaced, DistHCentered, MoveHTogether], _ => &[AlignLeft] }), Item::Line(_) => true }).collect()); }
        if !self.arrange {
            for it in items {
                match it {
                    Item::Tool(a, ic) => self.tb(ui, a, ic, s),
                    Item::Line(_) => icons::divider(ui),
                    Item::Menu("align v") => self.tb_menu(ui, Icon::AlignCx, "Align Vertically (choose an edge)", false, &[AlignLeft, AlignHCenter, AlignRight], s),
                    Item::Menu("align h") => self.tb_menu(ui, Icon::AlignCy, "Align Horizontally (choose an edge)", false, &[AlignTop, AlignVCenter, AlignBottom], s),
                    Item::Menu("spread v") => self.tb_menu(ui, Icon::DistV, "Distribute Vertically", false, &[DistVSpaced, DistVCentered, MoveVTogether], s),
                    Item::Menu(_) => self.tb_menu(ui, Icon::DistH, "Distribute Horizontally", false, &[DistHSpaced, DistHCentered, MoveHTogether], s),
                }
            }
            return;
        }
        let down = self.bar_down;
        let v = ui.visuals().clone();
        let mut rects: Vec<(String, Rect)> = Vec::with_capacity(items.len());
        for it in &items {
            let key = it.key();
            let lifted = self.main_drag.as_deref() == Some(key.as_str());
            let size = match it { Item::Line(_) if down => Vec2::new(26.0, 12.0), Item::Line(_) => Vec2::new(12.0, 30.0), _ => Vec2::splat(30.0) };
            let (r, resp) = ui.allocate_exact_size(size, Sense::drag());
            let name = format!("Move button: {}", it.name());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            let edge = if lifted { icons::ACCENT } else { v.weak_text_color() };
            match it.icon() {
                Some(ic) => {
                    ui.painter().rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, edge), StrokeKind::Inside);
                    icons::paint(ui.painter(), r.shrink(5.0), ic, if lifted { v.weak_text_color() } else { v.text_color() }, icons::ACCENT, v.panel_fill);
                }
                None => { let ends = if down { [r.left_center(), r.right_center()] } else { [r.center_top(), r.center_bottom()] }; ui.painter().line_segment(ends, Stroke::new(3.0, edge)); }
            }
            if resp.drag_started() { self.main_drag = Some(key.clone()); }
            resp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(it.name());
            rects.push((key, r));
        }
        let Some(from) = self.main_drag.clone() else { return };
        let Some(p) = ui.input(|i| i.pointer.interact_pos()) else { return };
        // Down a side the bar can be longer than the screen: it scrolls while a button is held near its end.
        if down { bars::scroll_at_ends(ui, p); }

        // The button nearest to the mouse, and which side of it: none when the mouse is well away from the bar.
        let near = rects.iter().map(|(k, r)| (k, *r, r.distance_to_pos(p))).filter(|x| x.2 <= 12.0).min_by(|a, b| a.2.total_cmp(&b.2));
        let to = near.map(|(k, r, _)| (k.clone(), r, if down { p.y > r.center().y } else { p.x > r.center().x })).filter(|(k, _, _)| *k != from);
        let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("main bar drag")));
        if let Some((_, r, after)) = &to {
            let ends = if down { let y = if *after { r.bottom() + 1.0 } else { r.top() - 1.0 }; [Pos2::new(r.left(), y), Pos2::new(r.right(), y)] }
                else { let x = if *after { r.right() + 1.0 } else { r.left() - 1.0 }; [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())] };
            over.line_segment(ends, Stroke::new(3.0, icons::ACCENT));
        }
        if let Some(ic) = items.iter().find(|i| i.key() == from).and_then(|i| i.icon()) { icons::paint(&over, Rect::from_center_size(p + Vec2::new(14.0, 16.0), Vec2::splat(20.0)), ic, v.text_color(), icons::ACCENT, v.panel_fill); }
        if ui.input(|i| i.pointer.any_released() || !i.pointer.any_down()) {
            if let Some((k, _, after)) = to { self.prefs.main_order = moved(&self.prefs.main_order, &from, &k, after); panels::save_json("settings.json", &self.prefs); }
            self.main_drag = None;
        }
    }
}
