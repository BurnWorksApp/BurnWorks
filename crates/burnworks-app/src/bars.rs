//! Where each toolbar sits: along the top, the bottom, the left or the right edge of the window. Along the top or
//! bottom its buttons run across (and wrap onto a second row when there is no room); down a side they run down
//! (and the bar scrolls when there is no room). So a toolbar can only ever be at an edge, never off screen.
//!
//! Move one by dragging its grip (the dots at its start) towards an edge: the edge it will go to lights up, and it
//! snaps there when the mouse is let go. Or right-click the grip, or use Window > Toolbar Positions.
//! Saved in toolbars.json; Window > Reset to Default Layout puts them back.

use super::*;
use serde::{Deserialize, Serialize};

/// The toolbar groups, each moved as one.
pub const GROUPS: [&str; 4] = ["Main and Arrange", "Numbers, Text and Modes", "Drawing Tools", "Color Palette"];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Edge { Top, Bottom, Left, Right }
pub const EDGES: [(Edge, &str); 4] = [(Edge::Top, "Top"), (Edge::Bottom, "Bottom"), (Edge::Left, "Left"), (Edge::Right, "Right")];
/// The usual places.
pub const DEFAULT: [Edge; 4] = [Edge::Top, Edge::Top, Edge::Left, Edge::Bottom];
/// How wide each group is when it runs down a side.
const DOWN_WIDTH: [f32; 4] = [44.0, 190.0, 44.0, 40.0];
const FILE: &str = "toolbars.json";
const SIDE_FILE: &str = "side-left.json";

/// BurnWorks's own arrangements (Window > Layout Presets).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset { Standard, Mirrored, Compact }
pub const PRESETS: [(Preset, &str, &str); 3] = [
    (Preset::Standard, "Standard", "Toolbars at the top, drawing tools down the left, panels on the right."),
    (Preset::Mirrored, "Mirrored", "Panels on the left and drawing tools down the right: handy for left-handed use."),
    (Preset::Compact, "Compact", "Every toolbar along the top, so the design area is as wide as it can be."),
];

/// Whether the side panels were put on the left.
pub fn load_side_left() -> bool { panels::load_json::<bool>(SIDE_FILE) }

/// The saved places. A file that is damaged or names an unknown edge gives the usual places.
pub fn load() -> [Edge; 4] { panels::load_json::<Option<[Edge; 4]>>(FILE).unwrap_or(DEFAULT) }

/// The edge of `area` nearest to the mouse.
pub fn nearest_edge(area: Rect, p: Pos2) -> Edge {
    let d = [(p.y - area.top(), Edge::Top), (area.bottom() - p.y, Edge::Bottom), (p.x - area.left(), Edge::Left), (area.right() - p.x, Edge::Right)];
    d.iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1).unwrap_or(Edge::Top)
}

/// Lays out a toolbar's buttons across (top or bottom) or down (left or right).
pub fn flow(ui: &mut egui::Ui, down: bool, id: &str, body: impl FnOnce(&mut egui::Ui)) {
    if down { egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(ui, |ui| { ui.vertical_centered(body); }); }
    else { ui.horizontal_wrapped(body); }
}

/// Scrolls a bar that runs down a side while something is held near its top or bottom end.
pub fn scroll_at_ends(ui: &mut egui::Ui, p: Pos2) {
    let c = ui.clip_rect();
    let by = if p.y < c.top() + 24.0 { 8.0 } else if p.y > c.bottom() - 24.0 { -8.0 } else { 0.0 };
    if by != 0.0 { ui.scroll_with_delta_animation(Vec2::new(0.0, by), egui::style::ScrollAnimation::none()); ui.ctx().request_repaint(); }
}

impl App {
    /// Is toolbar group `g` switched on (Window menu)?
    fn bar_shown(&self, g: usize) -> bool {
        match g { 0 => self.bars[0] || self.bars[5] || self.bars[6], 1 => self.bars[1] || self.bars[3] || self.bars[8] || self.bars[9], 2 => self.bars[2] || self.bars[4] || self.bars[10], _ => self.bars[7] }
    }

    /// Draws the toolbar groups that sit at `edge`.
    pub(super) fn bars_at(&mut self, ui: &mut egui::Ui, edge: Edge, s: &Snap) {
        use help::Spot;
        for g in 0..GROUPS.len() {
            if self.bar_at[g] != edge || !self.bar_shown(g) { continue; }
            let down = matches!(edge, Edge::Left | Edge::Right);
            let id = egui::Id::unique(("toolbar", g, edge));
            let panel = match edge {
                Edge::Top => egui::Panel::top(id), Edge::Bottom => egui::Panel::bottom(id),
                Edge::Left => egui::Panel::left(id).exact_size(DOWN_WIDTH[g]), Edge::Right => egui::Panel::right(id).exact_size(DOWN_WIDTH[g]),
            };
            self.bar_down = down;
            let r = panel.show(ui, |ui| match g { 0 => self.toolbar(ui, s), 1 => self.number_bar(ui, s), 2 => self.tools(ui, s), _ => self.palette(ui) }).response.rect;
            self.spot([Spot::Toolbar, Spot::Numbers, Spot::Tools, Spot::Palette][g], r);
        }
    }

    /// The grip at the start of toolbar group `g`: drag it to another edge, or right-click it for a list.
    pub(super) fn grip(&mut self, ui: &mut egui::Ui, g: usize) {
        let size = if self.bar_down { Vec2::new(26.0, 10.0) } else { Vec2::new(10.0, 26.0) };
        let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let name = format!("Move toolbar: {}", GROUPS[g]);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        self.grips[g] = r;
        let col = if resp.hovered() || resp.dragged() { icons::ACCENT } else { ui.visuals().weak_text_color() };
        for k in -1..=1 {
            let o = if self.bar_down { Vec2::new(k as f32 * 6.0, 0.0) } else { Vec2::new(0.0, k as f32 * 6.0) };
            ui.painter().circle_filled(r.center() + o, 1.6, col);
        }
        if resp.dragged() { self.bar_drag = Some(g); }
        if resp.drag_stopped() {
            if let Some(p) = resp.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos()) { self.put_bar(g, nearest_edge(ui.ctx().content_rect(), p)); }
            self.bar_drag = None;
        }
        let resp = resp.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(format!("{}: drag to another edge of the window to move this toolbar there. Right-click for a list{}.", GROUPS[g], if g == 0 || g == 2 { ", and to rearrange its buttons" } else { "" }));
        resp.context_menu(|ui| self.bar_menu(ui, g));
    }

    /// The grip's right-click menu: where the bar goes, and rearranging the buttons.
    pub(super) fn bar_menu(&mut self, ui: &mut egui::Ui, g: usize) {
        self.bar_edge_choices(ui, g);
        if g == 0 || g == 2 { ui.separator(); self.tool_column_menu(ui); }
    }

    /// The four edges as choices for group `g`.
    pub(super) fn bar_edge_choices(&mut self, ui: &mut egui::Ui, g: usize) {
        for (e, n) in EDGES { if ui.radio(self.bar_at[g] == e, n).clicked() { self.put_bar(g, e); ui.close(); } }
    }

    /// Window > Reset to Default Layout: every toolbar back in its usual place.
    pub(crate) fn reset_bars(&mut self) { self.preset(Preset::Standard); }

    /// Puts the whole layout in one of BurnWorks's arrangements: toolbars, which side the panels are on, and the
    /// panels themselves back in their usual groups.
    pub(crate) fn preset(&mut self, p: Preset) {
        let (bars, left) = match p {
            Preset::Standard => (DEFAULT, false),
            Preset::Mirrored => ([Edge::Top, Edge::Top, Edge::Right, Edge::Bottom], true),
            Preset::Compact => ([Edge::Top, Edge::Top, Edge::Top, Edge::Bottom], false),
        };
        for g in 0..GROUPS.len() { self.put_bar(g, bars[g]); }
        self.set_side_left(left);
        self.dock = None;
    }

    pub(super) fn set_side_left(&mut self, left: bool) { if self.side_left != left { self.side_left = left; panels::save_json(SIDE_FILE, &left); } }

    /// Window > Layout: the presets, which side the panels go, and the theme.
    pub(super) fn layout_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Layout Presets", |ui| for (p, n, tip) in PRESETS { if ui.button(n).on_hover_text(tip).clicked() { self.preset(p); ui.close(); } });
        let mut left = self.side_left;
        if ui.checkbox(&mut left, "Side Panels on the Left").changed() { self.set_side_left(left); }
        ui.horizontal(|ui| {
            ui.label("Theme");
            for (v, n) in [(0u8, "Dark"), (1, "Light")] { if ui.radio(self.prefs.theme == v, n).clicked() && self.prefs.theme != v { self.prefs.theme = v; panels::save_json("settings.json", &self.prefs); } }
        });
    }

    pub(super) fn put_bar(&mut self, g: usize, e: Edge) {
        if self.bar_at[g] != e { self.bar_at[g] = e; panels::save_json(FILE, &self.bar_at); }
    }

    /// While a grip is dragged, the edge the toolbar will go to lights up.
    pub(super) fn bar_drop_hint(&mut self, ctx: &egui::Context) {
        let Some(g) = self.bar_drag else { return };
        if !ctx.input(|i| i.pointer.primary_down()) { self.bar_drag = None; return; }
        let Some(p) = ctx.pointer_latest_pos() else { return };
        let a = ctx.content_rect();
        let w = 60.0;
        let r = match nearest_edge(a, p) {
            Edge::Top => Rect::from_min_max(a.min, Pos2::new(a.max.x, a.min.y + w)), Edge::Bottom => Rect::from_min_max(Pos2::new(a.min.x, a.max.y - w), a.max),
            Edge::Left => Rect::from_min_max(a.min, Pos2::new(a.min.x + w, a.max.y)), Edge::Right => Rect::from_min_max(Pos2::new(a.max.x - w, a.min.y), a.max),
        };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("toolbar drop")));
        painter.rect_filled(r, CornerRadius::same(4), icons::ACCENT.gamma_multiply(0.35));
        painter.text(r.center(), Align2::CENTER_CENTER, GROUPS[g], FontId::proportional(14.0), Color32::WHITE);
    }
}
