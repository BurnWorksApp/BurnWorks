//! The side panels, arranged as each person likes. Drag a panel's tab onto another group, onto an edge of a group
//! (that splits it), or out of the side: it then floats as a small window, which cannot leave BurnWorks's window.
//! A tab's right-click menu can also float it ("Eject") or close it. The arrangement is saved in layout.json, and
//! Window > Reset to Default Layout puts back the usual one.
//!
//! Which panels are open is still `App::panels` (the Window menu); this file only says where they sit.
//! The big STOP button is not one of these panels: it is drawn over everything and can never be covered or moved.

use super::*;
use egui_dock::{tab_viewer::OnCloseResponse, DockArea, DockState, Node, NodeIndex, TabViewer, Tree};

pub type Layout = DockState<usize>;
const FILE: &str = "layout.json";

/// No panels at all (made without the library's empty-group shortcut, which leaves a group with no tabs).
fn nothing() -> Layout {
    let mut d = DockState::new(vec![0usize]);
    if let Some(p) = d.find_tab(&0) { d.remove_tab(p); }
    d
}

/// The usual arrangement: the open panels in a group above, Laser and Material Library in a group below.
pub fn default_layout(panels: &[bool; 13]) -> Layout {
    let up: Vec<usize> = actions::UPPER.iter().copied().filter(|i| panels[*i]).collect();
    let down: Vec<usize> = LOWER.iter().copied().filter(|i| panels[*i]).collect();
    match (up.is_empty(), down.is_empty()) {
        (false, false) => { let mut d = DockState::new(up); d.main_surface_mut().split_below(NodeIndex::root(), 0.52, down); d }
        (true, false) => DockState::new(down),
        (false, true) => DockState::new(up),
        (true, true) => nothing(),
    }
}

/// A saved arrangement is used only when it is whole: every panel number known and in it at most once, every
/// group holds a panel, every split has both halves, and each floating window holds a panel. Anything else (a
/// damaged or hand-edited file) gives the usual layout instead, because a broken one could stop BurnWorks drawing.
pub fn valid(d: &Layout) -> bool {
    let mut seen = [false; 13];
    for (i, s) in d.iter_surfaces().enumerate() {
        let Some(t) = s.node_tree() else { if i == 0 { return false } else { continue } };
        if i > 0 && t.is_empty() { return false; }
        let n: Vec<&Node<usize>> = t.iter().collect();
        for (k, node) in n.iter().enumerate() {
            match node {
                Node::Empty => {}
                Node::Leaf(l) => {
                    if l.tabs.is_empty() || l.active.0 >= l.tabs.len() { return false; }
                    for &p in &l.tabs { if p >= PANELS.len() || seen[p] { return false; } seen[p] = true; }
                }
                Node::Vertical(sp) | Node::Horizontal(sp) => {
                    if !(0.0..=1.0).contains(&sp.fraction) { return false; }
                    for c in [2 * k + 1, 2 * k + 2] { if n.get(c).is_none_or(|c| matches!(c, Node::Empty)) { return false; } }
                }
            }
            // Everything but the top of the tree hangs from a split.
            if k > 0 && !matches!(node, Node::Empty) && !matches!(n[(k - 1) / 2], Node::Vertical(_) | Node::Horizontal(_)) { return false; }
        }
    }
    true
}

/// The arrangement as saved: where each group was last drawn is left out (it is worked out again on every draw,
/// and one never drawn is "nowhere", which the file cannot hold).
pub fn for_saving(d: &Layout) -> Layout {
    let mut d = d.clone();
    for s in d.iter_surfaces_mut() {
        let Some(t) = s.node_tree_mut() else { continue };
        for n in t.iter_mut() {
            match n {
                Node::Leaf(l) => { l.rect = Rect::ZERO; l.viewport = Rect::ZERO; }
                Node::Vertical(sp) | Node::Horizontal(sp) => sp.rect = Rect::ZERO,
                Node::Empty => {}
            }
        }
    }
    d
}

/// The saved arrangement, if there is a whole one.
pub fn load() -> Option<Layout> { panels::load_json::<Option<Layout>>(FILE).filter(valid) }

/// Makes the arrangement hold exactly the open panels: a closed one is taken out (one at a time, with the
/// library's own safe removal), and a newly opened one goes beside a panel of its usual group.
pub fn sync(d: &mut Layout, panels: &[bool; 13]) {
    while let Some(path) = d.find_tab_from(|t| *t >= PANELS.len() || !panels[*t]) { d.remove_tab(path); }
    for p in 0..PANELS.len() {
        if !panels[p] || d.find_tab(&p).is_some() { continue; }
        let lower = LOWER.contains(&p);
        let group: &[usize] = if lower { &LOWER } else { &actions::UPPER };
        if let Some(path) = d.find_tab_from(|t| group.contains(t)) {
            if let Ok(l) = d.leaf_mut(path.node_path()) { l.append_tab(p); continue; }
        }
        let main = d.main_surface_mut();
        if main.is_empty() { *main = Tree::new(vec![p]); }
        else if lower { main.split_below(NodeIndex::root(), 0.52, vec![p]); }
        else { main.split_above(NodeIndex::root(), 0.48, vec![p]); }
    }
}

/// Brings a panel to the front of its group.
pub fn show_tab(d: &mut Layout, p: usize) { if let Some(path) = d.find_tab(&p) { let _ = d.set_active_tab(path); } }

struct Tabs<'a> { a: &'a mut App, s: &'a Snap }

impl TabViewer for Tabs<'_> {
    type Tab = usize;
    fn id(&mut self, t: &mut usize) -> egui::Id { egui::Id::unique(("side panel", *t)) }
    fn title(&mut self, t: &mut usize) -> egui::WidgetText { PANELS[*t].0.into() }
    fn ui(&mut self, ui: &mut egui::Ui, t: &mut usize) {
        self.a.spot(help::Spot::Panel(*t), ui.max_rect());
        self.a.panel(ui, *t, self.s);
    }
    /// Closing a tab closes the panel; the Window menu brings it back.
    fn on_close(&mut self, t: &mut usize) -> OnCloseResponse { self.a.panels[*t] = false; OnCloseResponse::Close }
    fn on_tab_button(&mut self, t: &mut usize, r: &egui::Response) { if r.clicked() { self.a.chose_tab(*t); } }
    /// A panel narrower than its contents scrolls sideways too, so nothing is ever cut off.
    fn scroll_bars(&self, _: &usize) -> [bool; 2] { [true, true] }
}

impl App {
    /// The person clicked a panel's tab: remember it, so that a later request to show another panel is noticed.
    pub(super) fn chose_tab(&mut self, p: usize) {
        if LOWER.contains(&p) { self.tab_down = p; } else { self.tab_up = p; }
        self.dock_asked = (self.tab_up, self.tab_down);
    }

    /// Draws the side panels (and the floating ones) inside the side.
    pub(super) fn side(&mut self, ui: &mut egui::Ui, s: &Snap) {
        let mut d = self.dock.take().unwrap_or_else(|| default_layout(&self.panels));
        sync(&mut d, &self.panels);
        // Help, menus and other windows ask for a panel by setting tab_up or tab_down.
        if self.tab_up != self.dock_asked.0 { show_tab(&mut d, self.tab_up); }
        if self.tab_down != self.dock_asked.1 { show_tab(&mut d, self.tab_down); }
        self.dock_asked = (self.tab_up, self.tab_down);
        if d.main_surface().is_empty() {
            ui.painter().text(ui.max_rect().center(), Align2::CENTER_CENTER, "Drag a panel's tab here\nto put it back in the side.", FontId::proportional(13.0), ui.visuals().weak_text_color());
        }
        let mut tabs = Tabs { a: self, s };
        DockArea::new(&mut d).id(egui::Id::unique("side panels")).show_add_buttons(false).show_leaf_collapse_buttons(false).show_leaf_close_all_buttons(false).show_inside(ui, &mut tabs);
        // Saved when the mouse is let go, if the arrangement changed.
        if ui.input(|i| i.pointer.any_released()) {
            let keep = for_saving(&d);
            if let Ok(j) = serde_json::to_string(&keep) { if j != self.dock_saved { panels::save_json(FILE, &keep); self.dock_saved = j; } }
        }
        self.dock = Some(d);
    }
}
