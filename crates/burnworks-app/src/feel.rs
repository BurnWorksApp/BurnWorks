//! Everyday handling: small up/down arrows beside number boxes, box selection that depends on which way you drag,
//! the right-click menu on the design, clicking a layer to select its shapes, layer settings remembered for next
//! time, and the design area's colours for the Light and Dark themes.

use super::*;

/// Up and down arrows beside a number box, as in other laser programs. Returns how many steps to add (+1 or -1;
/// Ctrl ten times as many) and whether this press just began (so one press, even held down, is one undo step).
/// Holding an arrow repeats after a short wait.
pub fn arrows(ui: &mut egui::Ui, tip: &str) -> Option<(f64, bool)> {
    let h = ui.spacing().interact_size.y.max(16.0);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(17.0, h.max(20.0)), Sense::click_and_drag());
    let mid = r.center().y;
    let hover = resp.hover_pos();
    let vis = ui.visuals();
    // A light box behind the pair, so the arrows are easy to see next to the number.
    ui.painter().rect_filled(r, CornerRadius::same(3), vis.widgets.inactive.weak_bg_fill);
    for up in [true, false] {
        let half = if up { Rect::from_min_max(r.min, Pos2::new(r.right(), mid)) } else { Rect::from_min_max(Pos2::new(r.left(), mid), r.max) };
        let hot = hover.is_some_and(|p| half.contains(p));
        if hot { ui.painter().rect_filled(half.shrink(0.5), CornerRadius::same(2), vis.widgets.hovered.weak_bg_fill); }
        let col = if hot { vis.strong_text_color() } else { vis.text_color() };
        let c = half.center();
        let (w, t) = (5.0, 3.0);
        let pts = if up { vec![c + Vec2::new(-w, t), c + Vec2::new(w, t), c + Vec2::new(0.0, -t)] } else { vec![c + Vec2::new(-w, -t), c + Vec2::new(0.0, t), c + Vec2::new(w, -t)] };
        ui.painter().add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    }
    let id = resp.id;
    // Screen readers (and the tests) know the arrows by what they do.
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let down = resp.is_pointer_button_down_on();
    let resp = resp.on_hover_text(format!("{tip}\nClick or hold. Ctrl: ten times as much. The mouse wheel over the number works too."));
    if !down { ui.data_mut(|d| d.remove::<f64>(id)); return None; }
    let p = resp.interact_pointer_pos()?;
    let (now, m) = ui.input(|i| (i.time, i.modifiers));
    let next: Option<f64> = ui.data(|d| d.get_temp(id));
    ui.ctx().request_repaint();
    let first = next.is_none();
    if !first && next.is_some_and(|t| now < t) { return None; }
    ui.data_mut(|d| d.insert_temp(id, now + if first { 0.45 } else { 0.07 }));
    let k = if m.ctrl || m.command { 10.0 } else { 1.0 };
    Some((if p.y < mid { k } else { -k }, first))
}

/// The mouse wheel over a number box: one step a notch up or down. The turn is used up here, so the panel the
/// box sits in does not scroll at the same time.
pub fn wheel(ui: &egui::Ui, r: &egui::Response) -> Option<f64> {
    if !r.hovered() || !r.enabled() { return None; }
    let y: f32 = ui.input(|i| i.events.iter().map(|e| match e { egui::Event::MouseWheel { delta, modifiers, .. } if !modifiers.ctrl && !modifiers.command => delta.y, _ => 0.0 }).sum());
    ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
    if y == 0.0 { return None; }
    Some(y.signum() as f64)
}

/// A number box with arrows. `step` is one arrow click or wheel notch. Returns true when the value changed.
pub fn spin(ui: &mut egui::Ui, v: &mut f64, step: f64, lo: f64, hi: f64, tip: &str) -> bool {
    let r = crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(step * 0.2).max_decimals(2)).on_hover_text(tip);
    let mut ch = r.changed();
    if let Some(d) = wheel(ui, &r) { *v = (*v + d * step).clamp(lo, hi); ch = true; }
    if let Some((d, _)) = arrows(ui, tip) { *v = (*v + d * step).clamp(lo, hi); ch = true; }
    ch
}

/// One arrow click of speed: 5 mm/s, or 300 mm/min.
pub fn speed_step() -> f64 { if units::per_sec() { SPEED_STEP_SEC } else { SPEED_STEP_MIN } }

/// A layer speed (stored in mm/min) shown in the chosen unit, with arrows. Never below 1 or above 60000 mm/min.
pub fn speed_spin(ui: &mut egui::Ui, v: &mut f64) -> bool {
    let (lo, hi) = (1.0, 60000.0);
    let tip = if units::per_sec() { "Speed in mm/s. Drag, type, or use the arrows." } else { "Speed in mm/min. Drag, type, or use the arrows." };
    let (mut ch, r) = if units::per_sec() {
        let mut s = *v / 60.0;
        let r = crate::ui::feel::num(ui, egui::DragValue::new(&mut s).range(lo / 60.0..=hi / 60.0).speed(0.2).max_decimals(1)).on_hover_text(tip);
        if r.changed() { *v = (s * 60.0).clamp(lo, hi); }
        (r.changed(), r)
    } else { let r = crate::ui::feel::num(ui, egui::DragValue::new(v).range(lo..=hi).speed(10.0).max_decimals(0)).on_hover_text(tip); (r.changed(), r) };
    if let Some(d) = wheel(ui, &r) { *v = (*v + d * speed_step()).clamp(lo, hi); ch = true; }
    if let Some((d, _)) = arrows(ui, "Faster or slower") { *v = (*v + d * speed_step()).clamp(lo, hi); ch = true; }
    ch
}

/// One arrow click of power, in %.
pub const POWER_STEP: f64 = 2.5;

/// A layer's maximum power in %, with arrows (2.5% a click). Never above 100%; the minimum power follows it down.
pub fn power_spin(ui: &mut egui::Ui, l: &mut Layer) -> bool {
    let mut p = l.power.percent();
    let ch = spin(ui, &mut p, POWER_STEP, 0.0, 100.0, "Power %. Never above 100%.");
    if ch { l.power = Power::saturating(p); if l.min_power.percent() > l.power.percent() { l.min_power = l.power; } }
    ch
}

/// Does the line from `a` to `b` pass through the box q = [left, bottom, right, top]?
pub fn seg_in_box(a: Pt, b: Pt, q: [f64; 4]) -> bool {
    let inside = |p: Pt| p.0 >= q[0] && p.0 <= q[2] && p.1 >= q[1] && p.1 <= q[3];
    if inside(a) || inside(b) { return true; }
    // Clip the line against each side of the box (Liang-Barsky).
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, qq) in [(-dx, a.0 - q[0]), (dx, q[2] - a.0), (-dy, a.1 - q[1]), (dy, q[3] - a.1)] {
        if p.abs() < 1e-12 { if qq < 0.0 { return false; } continue; }
        let t = qq / p;
        if p < 0.0 { t0 = t0.max(t); } else { t1 = t1.min(t); }
        if t0 > t1 { return false; }
    }
    true
}

/// What a press with the Select tool picks up to move. On a shape's line: that shape. Inside a shape: only when
/// the inside is part of it (a picture, text, a shape on a Fill layer) or it is already selected. Otherwise
/// nothing, so a drag that starts in the empty middle of an outline (such as a sign's panel round some letters)
/// draws a selection box instead of moving the outline. A plain click inside an outline still selects it.
pub fn press_grabs(ed: &Editor, p: Pt, tol: f64) -> Option<usize> {
    if let Some(i) = ed.hit_line(p, tol) { return Some(i); }
    let i = ed.hit(p, tol)?;
    let o = &ed.doc.objs[i];
    let solid = matches!(o.kind, Kind::Image { .. } | Kind::Text { .. }) || ed.doc.layers.get(o.layer).is_some_and(|l| matches!(l.mode, Mode::Fill | Mode::OffsetFill | Mode::Image));
    (solid || ed.sel.contains(&i)).then_some(i)
}
/// The shapes a dragged box picks. Dragged to the right: only shapes wholly inside the box. Dragged to the left:
/// every shape any part of which is inside it. Shapes on hidden layers are never picked.
pub fn box_pick(ed: &Editor, q: [f64; 4], crossing: bool) -> Vec<usize> {
    (0..ed.doc.objs.len()).filter(|&i| {
        let o = &ed.doc.objs[i];
        if ed.doc.hidden.get(o.layer).copied().unwrap_or(false) { return false; }
        let b = o.bounds();
        if !crossing { return b[0] >= q[0] && b[1] >= q[1] && b[2] <= q[2] && b[3] <= q[3]; }
        if b[2] < q[0] || b[0] > q[2] || b[3] < q[1] || b[1] > q[3] { return false; }
        if matches!(o.kind, Kind::Image { .. }) { return true; }
        o.outlines().iter().any(|p| {
            let n = p.pts.len();
            if n == 1 { return seg_in_box(p.pts[0], p.pts[0], q); }
            (0..if p.closed { n } else { n.saturating_sub(1) }).any(|k| seg_in_box(p.pts[k], p.pts[(k + 1) % n], q))
        })
    }).collect()
}

/// The design area's colours.
pub struct Ink { pub back: Color32, pub bed: Color32, pub edge: Color32, pub major: Color32, pub minor: Color32, pub ruler: Color32, pub ruler_edge: Color32, pub ruler_ink: Color32, pub sel: Color32, pub boxed: Color32, pub crossing: Color32 }

/// Colours for the Dark (false) or Light (true) theme. `contrast` is Grid Contrast (1 low, 2 medium, 3 high).
pub fn ink(light: bool, contrast: u8) -> Ink {
    let k = [0u8, 0, 14, 32][contrast.min(3) as usize];
    if light {
        Ink { back: Color32::from_rgb(200, 204, 211), bed: Color32::from_rgb(252, 252, 250), edge: Color32::from_rgb(110, 115, 125),
            major: Color32::from_rgb(208 - k, 211 - k, 217 - k), minor: Color32::from_rgb(230 - k, 232 - k, 236 - k),
            ruler: Color32::from_rgb(236, 237, 240), ruler_edge: Color32::from_rgb(175, 179, 187), ruler_ink: Color32::from_rgb(60, 64, 72),
            sel: Color32::from_rgb(25, 25, 30), boxed: Color32::from_rgb(220, 40, 40), crossing: Color32::from_rgb(30, 160, 60) }
    } else {
        Ink { back: Color32::from_rgb(28, 30, 34), bed: Color32::from_rgb(46, 49, 55), edge: Color32::from_rgb(130, 136, 148),
            major: Color32::from_rgb(74 + k, 78 + k, 86 + k), minor: Color32::from_rgb(56 + k, 59 + k, 66 + k),
            ruler: Color32::from_rgb(36, 38, 43), ruler_edge: Color32::from_rgb(80, 84, 92), ruler_ink: Color32::from_rgb(170, 174, 182),
            sel: Color32::WHITE, boxed: Color32::from_rgb(240, 80, 80), crossing: Color32::from_rgb(90, 210, 110) }
    }
}

/// A layer's line colour on the design: on the Light theme a little darker, so pale colours show on white.
pub fn line_color(i: usize, light: bool) -> Color32 {
    let c = layer_color(i);
    if !light { return c; }
    let mut h = egui::ecolor::Hsva::from(c);
    h.v *= 0.78;
    h.into()
}

/// How far an arrow click moves the selection, and how far it changes a speed or a power.
pub const SPEED_STEP_MIN: f64 = 300.0;
pub const SPEED_STEP_SEC: f64 = 300.0;

const SIDE_WIDTH_FILE: &str = "side-width.json";
/// The side panels start this wide until you change it.
pub const SIDE_WIDTH: f32 = 380.0;
/// Files that Help > Reset to Default removes (settings.json is written afresh instead).
pub const RESET_FILES: [&str; 9] = [split_plates::FILE, "layout.json", "toolbars.json", "side-left.json", SIDE_WIDTH_FILE, "aichat.json", crate::window_place::FILE, OPEN_FILE, panels::LAYER_LAST_FILE];

/// Which side panels are open, which toolbars are on, and whether the side is hidden (open.json).
pub const OPEN_FILE: &str = "open.json";
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct OpenState { pub panels: Vec<bool>, pub bars: Vec<bool>, pub side_hidden: bool }

/// Ctrl+F: the Find box.
#[derive(Default)]
pub struct FindBox { pub open: bool, pub focus: bool, pub text: String, /// Enter pressed in the box: use the best result.
    pub enter: bool, /// The search box itself (a click there keeps the results open).
    pub boxr: Option<Rect>, /// Where the search box is (the results open under it).
    pub at: Option<Pos2> }

/// Words that mean the same thing for searching: the names other laser and drawing programs use, and plain
/// English. A word typed finds anything with any word of its group.
pub const SYNONYMS: &[&[&str]] = &[
    &["trace", "vectorize", "vectorise", "vector", "outline", "autotrace", "bitmap to vector"],
    &["image", "picture", "photo", "bitmap", "raster", "png", "jpg", "screenshot"],
    &["engrave", "engraving", "fill", "scan", "raster"],
    &["cut", "line", "score", "vector cut"],
    &["weld", "union", "combine", "merge", "join", "boolean", "unite"],
    &["subtract", "difference", "minus", "cut out", "boolean"],
    &["rotate", "turn", "spin", "angle", "rotation"],
    &["mirror", "flip", "reflect"],
    &["size", "scale", "resize", "width", "height", "bigger", "smaller", "dimension"],
    &["move", "nudge", "position", "shift", "jog", "xpos", "ypos"],
    &["align", "line up", "centre", "center", "middle", "distribute"],
    &["delete", "remove", "erase", "clear"],
    &["copy", "duplicate", "clone", "paste"],
    &["undo", "go back", "revert", "redo"],
    &["joining pin", "dowel", "slot", "bow tie", "butterfly", "key", "alignment pin", "puzzle", "dovetail", "split", "too big"],
    &["material analyzer", "material test", "test results", "recommended settings", "find settings", "speed and power", "kerf", "burn depth", "reference", "chart", "plywood", "basswood", "mdf", "acrylic", "leather", "bamboo"],
    &["array", "repeat", "grid array", "pattern", "step and repeat"],
    &["text", "font", "letters", "words", "lettering"],
    &["bed", "work area", "workspace", "table", "machine size", "bed size"],
    &["start", "origin", "offset", "job origin", "start from", "home"],
    &["speed", "feed", "feedrate", "mm/s", "mm/min"],
    &["power", "percent", "strength", "intensity"],
    &["layer", "colour", "color", "cut settings", "layers"],
    &["theme", "dark", "light", "dark mode", "night", "appearance"],
    &["settings", "preferences", "options", "setup", "config"],
    &["preview", "simulate", "simulation", "estimate", "how long"],
    &["frame", "boundary", "border"],
    &["camera", "webcam", "overlay"],
    &["circle", "ellipse", "round", "oval", "ring"],
    &["rectangle", "square", "box"],
    &["polygon", "triangle", "hexagon", "octagon", "pentagon", "star"],
    &["group", "ungroup", "break apart", "split", "separate"],
    &["node", "nodes", "points", "edit shape", "bezier"],
    &["snap", "grid", "magnet"],
    &["save", "export", "store"],
    &["open", "import", "load", "insert"],
    &["air", "air assist", "compressor"],
    &["focus", "lens"],
    &["stop", "emergency", "abort", "halt", "pause"],
    &["grey", "gray", "greyscale", "grayscale", "dither"],
    &["kerf", "offset", "inset", "outset", "tolerance"],
    &["rotary", "cylinder", "tumbler", "roller", "chuck"],
    &["help", "manual", "guide", "how to", "tutorial"],
    &["release notes", "changelog", "whats new", "what is new", "version", "updates"],
    &["tab", "tabs", "bridges"],
    &["units", "inch", "inches", "metric", "imperial", "millimetre", "millimeter"],
];

/// A word and every word that means the same thing for searching.
pub fn alike(w: &str) -> Vec<&'static str> {
    let mut out = vec![];
    for g in SYNONYMS { if g.iter().any(|s| *s == w || (w.len() >= 4 && s.starts_with(w))) { for s in *g { if !out.contains(s) { out.push(*s); } } } }
    out
}

/// True when every word typed (or a word meaning the same) is somewhere in `text` (any case).
/// How well a search matches something called `name` and described by `more` (higher is better), or None. Each
/// word must be found: in the name (best), as a close other word in the name (the closer, the better), or itself in
/// the description. Other words are never looked for in descriptions: there they find too much.
pub fn find_score(q: &str, name: &str, more: &str) -> Option<u32> {
    let (n, m) = (name.to_lowercase(), more.to_lowercase());
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() { return None; }
    let whole = |text: &str, s: &str| text.split(|c: char| !c.is_alphanumeric()).collect::<Vec<_>>().windows(s.split(' ').count()).any(|w| w.join(" ") == s);
    words.iter().map(|w| {
        if n == *w { return 400; }
        if n.starts_with(w.as_str()) { return 350; }
        if n.contains(w.as_str()) { return 300; }
        let near = SYNONYMS.iter().filter(|g| g.iter().any(|s| s == w || (w.len() >= 4 && s.starts_with(w.as_str()))))
            .filter_map(|g| g.iter().position(|s| whole(&n, s))).min();
        if let Some(i) = near { return 200 - i as u32; }
        if m.contains(w.as_str()) { 100 } else { 0 }
    }).min().filter(|&s| s > 0)
}
/// The best `n`, best first (equal ones keep their usual order).
/// The direction from `a` to `b` as a compass bearing in degrees: 0 straight up, 90 right, 180 down, 270 left
/// (the bed's y runs up).
pub fn bearing(a: Pt, b: Pt) -> f64 { ((b.0 - a.0).atan2(b.1 - a.1).to_degrees() + 360.0) % 360.0 }
/// `b` turned about `a` to the nearest `step` degrees, the same distance away.
pub fn snap_bearing(a: Pt, b: Pt, step: f64) -> Pt {
    let r = (b.0 - a.0).hypot(b.1 - a.1);
    let t = ((bearing(a, b) / step).round() * step).to_radians();
    (a.0 + r * t.sin(), a.1 + r * t.cos())
}
/// Where to centre a label of `size` beside the middle of the screen line `a`-`b`: on its upper side (left of a
/// straight-up line), `gap` pixels clear of it, so the line never runs through the numbers.
pub fn beside_line(a: Pos2, b: Pos2, size: Vec2, gap: f32) -> Vec2 {
    let d = (b - a).normalized();
    let mut n = Vec2::new(d.y, -d.x);
    if n.y > 0.0 || (n.y == 0.0 && n.x > 0.0) { n = -n; }
    let reach = n.x.abs() * size.x / 2.0 + n.y.abs() * size.y / 2.0;
    (a + (b - a) / 2.0 + n * (gap + reach)).to_vec2()
}
/// A number box that keeps its width while you type in it. A box that starts typing shows just the number and gets
/// narrower, so boxes to its right slid left under the mouse and the second click of a double-click landed on the
/// next box (the hand check: a double-click on the bed width typed into the height). Use instead of ui.add(DragValue).
pub(crate) fn num(ui: &mut egui::Ui, dv: egui::DragValue<'_>) -> egui::Response {
    // The typing box is made as wide as the box was, so both clicks of a double-click land inside it and nothing to
    // its right moves. Only while typing: a box in another place can get the same id when the bar changes.
    let id = ui.next_auto_id();
    let key = id.with("number box width");
    let was: Option<f32> = if ui.memory(|m| m.has_focus(id)) { ui.data(|d| d.get_temp(key)) } else { None };
    let dv = match was { Some(w) => dv.min_size(Vec2::new(w, ui.spacing().interact_size.y)), None => dv };
    let r = ui.add(dv);
    if was.is_none() { ui.data_mut(|d| d.insert_temp(key, r.rect.width())); }
    pick_whole(ui, &r);
    r
}
const TYPING: &str = "number box typed in";
/// Is a number being typed in a number box (not with the mouse at work)? And is it another box than last time?
pub(super) fn typing_number(ctx: &egui::Context) -> (bool, bool) {
    let on = ctx.memory(|m| m.focused()).filter(|f| ctx.data(|d| d.get_temp::<egui::Id>(egui::Id::unique(TYPING))) == Some(*f))
        .filter(|_| !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()));
    let seen = egui::Id::unique("number box seen");
    let was: Option<egui::Id> = ctx.data(|d| d.get_temp::<Option<egui::Id>>(seen)).flatten();
    ctx.data_mut(|d| d.insert_temp(seen, on));
    (on.is_some(), on != was)
}
/// A double-click on a number picks all of it, so what is typed next replaces it. (Left alone it picks one "word", and
/// the dot ends a word: 3 typed over 0.0 gave 0.3.)
fn pick_whole(ui: &egui::Ui, r: &egui::Response) {
    if !ui.memory(|m| m.has_focus(r.id)) { return; }
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(TYPING), r.id));
    if !r.double_clicked() { return; }
    let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), r.id) else { return };
    let (from, to) = (egui::text::CCursor::new(0usize), egui::text::CCursor::new(1000usize)); // cut off at the end of the number
    s.cursor.set_char_range(Some(egui::text::CCursorRange::two(from, to)));
    s.store(ui.ctx(), r.id);
}
/// A slider whose number box also picks the whole number on a double-click. Use instead of ui.add(Slider).
pub(crate) fn slide(ui: &mut egui::Ui, s: egui::Slider<'_>) -> egui::Response { let r = ui.add(s); pick_whole(ui, &r); r }
/// `num`, greyed out when `on` is false.
pub(crate) fn num_on(ui: &mut egui::Ui, on: bool, dv: egui::DragValue<'_>) -> egui::Response { if on { num(ui, dv) } else { ui.add_enabled(false, dv) } }
/// The best n, best first, with their scores.
/// Bend Text: the bend after the mouse moved `up_px` pixels up (down is less than 0) from where the drag started at
/// `from` degrees. About 1.3 pixels a degree, in whole degrees, never past a full circle.
pub fn bend_for(from: f64, up_px: f64) -> f64 { (from + up_px * 0.75).round().clamp(-360.0, 360.0) }
pub fn top<T>(it: impl Iterator<Item = (u32, T)>, n: usize) -> Vec<(u32, T)> {
    let mut v: Vec<(u32, T)> = it.collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.truncate(n);
    v
}
pub fn ranked<T>(it: impl Iterator<Item = (u32, T)>, n: usize) -> Vec<T> {
    let mut v: Vec<(u32, T)> = it.collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(n).map(|x| x.1).collect()
}pub fn find_matches(q: &str, text: &str) -> bool {
    let t = text.to_lowercase();
    let mut w = q.split_whitespace().peekable();
    w.peek().is_some() && w.all(|w| { let w = w.to_lowercase(); t.contains(&w) || alike(&w).iter().any(|s| t.contains(s)) })
}

/// Every word that can be searched for (names, descriptions and the words in SYNONYMS), for suggestions.
pub fn search_words() -> &'static [String] {
    static WORDS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    WORDS.get_or_init(|| {
        let mut text = String::new();
        for &a in actions::ALL_ACTS { text.push_str(actions::info(a).0); text.push('\n'); text.push_str(super::tips::about(a)); text.push('\n'); }
        for (l, w) in panels::SETTING_ROWS { text.push_str(l); text.push(' '); text.push_str(w); text.push('\n'); }
        for p in PANELS { text.push_str(p.0); text.push('\n'); }
        for g in SYNONYMS { for s in *g { text.push_str(s); text.push('\n'); } }
        let mut v: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| w.len() >= 3).map(String::from).collect();
        v.sort(); v.dedup(); v
    })
}

/// A menu on the menu bar. When it is taller than the window it scrolls, so its last items can always be reached.
pub(super) fn menu(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) { ui.menu_button(title, |ui| tall(ui, add)); }
pub(super) fn tall(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let room = (ui.ctx().content_rect().height() - 48.0).max(120.0);
    egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, add);
}

/// Words that finish the one being typed (the last word), shortest first: "rot" gives rotate, rotary...
/// Words offered first when they fit what is typed (the owner asked for "be" to start with Bend).
const FIRST_WORDS: &[&str] = &["bend"];
pub fn completions(q: &str) -> Vec<String> {
    if q.ends_with(' ') { return vec![]; }
    let Some(last) = q.split_whitespace().last().map(|w| w.to_lowercase()) else { return vec![] };
    if last.len() < 2 { return vec![]; }
    let mut v: Vec<&String> = search_words().iter().filter(|w| w.starts_with(&last) && **w != last).collect();
    v.sort_by_key(|w| (!FIRST_WORDS.contains(&w.as_str()), w.len(), w.to_string()));
    v.into_iter().take(6).cloned().collect()
}

/// Letters to change to turn one word into the other (insert, delete or replace one; two side by side
/// swapped count as one).
pub fn edits(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() { row[0] = i; }
    for j in 0..=b.len() { d[0][j] = j; }
    for i in 1..=a.len() { for j in 1..=b.len() {
        let c = usize::from(a[i - 1] != b[j - 1]);
        d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + c);
        if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] { d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1); }
    } }
    d[a.len()][b.len()]
}

/// "Did you mean": each word that is not a known word becomes the closest known one (one letter off for
/// short words, two for longer ones). None when every word is known or nothing is close.
pub fn did_you_mean(q: &str) -> Option<String> {
    let words = search_words();
    let mut changed = false;
    let out: Vec<String> = q.split_whitespace().map(|w| {
        let w = w.to_lowercase();
        if w.len() < 3 || words.iter().any(|k| k.starts_with(&w)) || !alike(&w).is_empty() { return w; }
        let most = if w.len() <= 4 { 1 } else { 2 };
        match words.iter().map(|k| (edits(&w, k), k)).filter(|(d, _)| *d <= most).min_by_key(|(d, k)| (*d, k.len())) { Some((_, k)) => { changed = true; k.clone() } None => w }
    }).collect();
    changed.then(|| out.join(" "))
}

/// How far to turn, in radians, for a turn of `total` with the round handle: 45 and 90 degrees (any multiple
/// of 45) catch it within 4 degrees; with Shift it goes in 15 degree steps; with Alt it is freehand.
pub fn turn_snap(total: f64, shift: bool, alt: bool) -> f64 {
    if alt { return total; }
    let deg = total.to_degrees();
    let snapped = if shift { (deg / 15.0).round() * 15.0 } else { let n = (deg / 45.0).round() * 45.0; if (deg - n).abs() <= 4.0 { n } else { deg } };
    snapped.to_radians()
}

/// True when the right mouse button is let go near where it went down on `resp` (within 10 points), however
/// long it was held: that opens the right-click menu.
pub fn right_click_up(resp: &egui::Response, at: &mut Option<Pos2>) -> bool {
    let (pressed, released, pos) = resp.ctx.input(|i| (i.pointer.button_pressed(egui::PointerButton::Secondary), i.pointer.button_released(egui::PointerButton::Secondary), i.pointer.interact_pos()));
    if pressed { *at = if resp.hovered() { pos } else { None }; }
    if released { if let (Some(a), Some(p)) = (at.take(), pos) { return a.distance(p) <= 10.0; } }
    false
}

pub fn load_side_width() -> f32 { panels::load_json::<f32>(SIDE_WIDTH_FILE) }
/// A saved width is used if it is sensible (a damaged file gives the usual width).
pub fn side_width_or_default(w: f32) -> f32 { if w.is_finite() && (200.0..=1600.0).contains(&w) { w } else { SIDE_WIDTH } }

impl App {
    /// Remembers the side panels' width once the mouse is let go after changing it.
    pub(super) fn keep_side_width(&mut self, w: f32, ctx: &egui::Context) {
        // Only just after a mouse button is let go, so a window made too small to hold the panels changes nothing.
        if !w.is_finite() || w < 200.0 || !ctx.input(|i| i.pointer.any_released()) { return; }
        if (w - side_width_or_default(self.side_width)).abs() > 1.5 { self.side_width = w.round(); panels::save_json(SIDE_WIDTH_FILE, &self.side_width); }
    }
    pub(super) fn light(&self) -> bool { self.prefs.theme == 1 }
    pub(super) fn ink(&self) -> Ink { ink(self.light(), self.prefs.grid_contrast) }

    /// Clicking a layer in Cuts / Layers selects every shape on it (Shift or Ctrl: adds them to, or takes them
    /// from, what is already selected). Shapes on a hidden layer are not selected.
    pub(super) fn select_layer_shapes(&mut self, i: usize, add: bool) {
        if self.ed.doc.hidden.get(i).copied().unwrap_or(false) { if !add { self.ed.sel.clear(); } return; }
        let on: Vec<usize> = (0..self.ed.doc.objs.len()).filter(|&k| self.ed.doc.objs[k].layer == i).collect();
        if !add { self.ed.sel = on; return; }
        if !on.is_empty() && on.iter().all(|k| self.ed.sel.contains(k)) { self.ed.sel.retain(|k| !on.contains(k)); }
        else { for k in on { if !self.ed.sel.contains(&k) { self.ed.sel.push(k); } } }
    }

    /// Each layer colour changed by hand is kept as its "last settings": the next design and the next start of
    /// BurnWorks begin it the same way (unless Settings > Load default layer settings on New or restart is on).
    /// Saved when the mouse is let go, so dragging a number does not write the file at every step.
    pub(super) fn remember_layers(&mut self, before: &[Layer], ctx: &egui::Context) {
        for (i, b) in before.iter().enumerate().take(BURN_LAYERS) { if self.ed.doc.layers.get(i) != Some(b) && !self.layers_to_keep.contains(&i) { self.layers_to_keep.push(i); } }
        if self.layers_to_keep.is_empty() || ctx.input(|i| i.pointer.any_down()) { return; }
        let mut v = panels::layer_last();
        for i in std::mem::take(&mut self.layers_to_keep) { if i < v.len() { v[i] = Some(files::layer_to_json(&self.ed.doc.layers[i])); self.layers_kept += 1; } }
        panels::save_json(panels::LAYER_LAST_FILE, &v);
    }

    /// Opens a side panel and brings it to the front.
    pub(super) fn show_panel(&mut self, p: usize) {
        self.panels[p] = true; self.side_hidden = false;
        if LOWER.contains(&p) { self.tab_down = p; } else { self.tab_up = p; }
    }

    /// The right-click menu on the design, in the order laser users know. It works on what is selected; a right
    /// click does not change the selection.
    pub(super) fn canvas_menu(&mut self, ui: &mut egui::Ui, s: &Snap) {
        use Act::*;
        if !self.prefs.beginner { ui.menu_button("Windows", |ui| for i in 0..PANELS.len() { if ui.checkbox(&mut self.panels[i], PANELS[i].0).changed() && self.panels[i] { self.show_panel(i); } }); }
        self.items(ui, &[Cut, Copy, Paste, PasteInPlace, Duplicate], s); ui.separator();
        self.items(ui, &[Delete], s); ui.separator();
        self.items(ui, &[SelectAll, Group, Ungroup], s);
        let any_unlocked = self.ed.sel.iter().any(|&i| self.ed.doc.objs.get(i).is_some_and(|o| !o.locked));
        self.items(ui, &[if any_unlocked || self.ed.sel.is_empty() { Lock } else { Unlock }], s); ui.separator();
        self.items(ui, &[ConvertToPath, ConvertToBitmap], s); ui.separator();
        if ui.add_enabled(!self.ed.sel.is_empty(), egui::Button::new("Add To Art Library")).on_hover_text("Open the Art Library to save the selected shapes there").clicked() { self.show_panel(0); ui.close(); }
        ui.separator();
        self.items(ui, &[Preview], s);
        // Trace Image is always here (greyed, saying why, until one picture is selected).
        self.items(ui, &[TraceImage, PhotoLab], s);
        if self.one_picture().is_some() { self.items(ui, &[AdjustImage, SaveProcessedBitmap], s); }
        ui.separator();
        if ui.button("Show Properties").on_hover_text("Open Shape Properties for the selection").clicked() { self.show_panel(11); ui.close(); }
    }

    /// Keeps the main window's size, position and maximised state in window.json (read when BurnWorks starts).
    /// The size kept is the ordinary one, so a maximised window comes back maximised and un-maximises to it.
    /// Once, as BurnWorks starts: a window bigger than the screen (a first start on a small or zoomed-in screen, or
    /// a place saved on a bigger screen) is maximised instead, and one hanging off the edge is moved back on, so no
    /// button is ever out of reach under the taskbar or past the screen's edge.
    pub(super) fn fit_on_screen(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("fitted on screen");
        if ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false) { return; }
        let (outer, monitor, maxed) = ctx.input(|i| { let v = i.viewport(); (v.outer_rect, v.monitor_size, v.maximized.unwrap_or(false)) });
        let (Some(o), Some(m)) = (outer, monitor) else { return };
        ctx.data_mut(|d| d.insert_temp(id, true));
        if let Some(c) = fit_command(o, m, maxed) { ctx.send_viewport_cmd(c); }
    }
    pub(super) fn keep_window_place(&mut self, ctx: &egui::Context) {
        let (inner, outer, maxed, mini) = ctx.input(|i| { let v = i.viewport(); (v.inner_rect, v.outer_rect, v.maximized.unwrap_or(false), v.minimized.unwrap_or(false)) });
        if mini || ctx.input(|i| i.pointer.any_down()) { return; }
        let mut p = self.window_saved.unwrap_or_default();
        p.maximized = maxed;
        if maxed && p.size[0] < 900.0 { p.size = [1280.0, 800.0]; }
        if !maxed { if let Some(r) = inner { p.size = [r.width().round(), r.height().round()]; } if let Some(o) = outer { p.pos = Some([o.min.x.round(), o.min.y.round()]); } }
        if self.window_saved != Some(p) && p.valid() { panels::save_json(crate::window_place::FILE, &p); self.window_saved = Some(p); }
    }

    /// Keeps which panels and toolbars are open in open.json, whenever that changes.
    pub(super) fn keep_open_state(&mut self) {
        let now = OpenState { panels: self.panels.to_vec(), bars: self.bars.to_vec(), side_hidden: self.side_hidden };
        if self.open_saved.as_ref() != Some(&now) { panels::save_json(OPEN_FILE, &now); self.open_saved = Some(now); }
    }
    /// At start: the panels and toolbars that were open last time (a file from another version with a different
    /// number of them is not used).
    pub(super) fn restore_open_state(&mut self) {
        let Some(o) = panels::load_json::<Option<OpenState>>(OPEN_FILE) else { return };
        if o.panels.len() == self.panels.len() && o.bars.len() == self.bars.len() {
            self.panels.copy_from_slice(&o.panels); self.bars.copy_from_slice(&o.bars); self.side_hidden = o.side_hidden;
            self.open_saved = Some(o);
        }
    }

    /// Help > Reset to Default: every setting and the whole window arrangement go back to the usual ones. Your
    /// designs, libraries, macros, devices, saved positions and AI set-up are kept.
    pub(super) fn reset_all(&mut self, ctx: &egui::Context) {
        let old = std::mem::take(&mut self.prefs);
        self.prefs = panels::Prefs { ai: old.ai, default_device: old.default_device, mcp_key: old.mcp_key, notes_seen: old.notes_seen, lang: old.lang, rot_kept: old.rot_kept, pwm_kept: old.pwm_kept, beginner: old.beginner, welcomed: true, ..Default::default() };
        self.apply_prefs();
        panels::save_json("settings.json", &self.prefs);
        if let Some(d) = crate::data_dir() { for f in RESET_FILES { let _ = std::fs::remove_file(d.join(f)); } }
        self.dock = None; self.dock_saved.clear(); self.reset_bars(); self.bars = BARS_ON; self.panels = PANELS_ON; self.side_hidden = false; self.tab_up = P_CUTS; self.tab_down = P_LASER;
        self.bar_at = super::bars::load(); self.side_left = false; self.side_width = SIDE_WIDTH;
        self.ai.place = Default::default();
        self.window_saved = None; self.open_saved = None;
        // The usual window is the first-start one: maximised, so it always fits the screen (1280 x 800 was taller
        // than a 1080-line screen at 150%).
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        self.message = Some("BurnWorks is back to its usual settings. Your designs, libraries, macros and devices are as they were.".into());
    }

    /// Set Home Here: asks first, because jobs then count on the head really being in the corner.
    pub(super) fn home_here_window(&mut self, ctx: &egui::Context, s: &crate::laser::Snap) {
        if !self.home_ask { return; }
        let (mut yes, mut no) = (false, false);
        egui::Modal::new(egui::Id::unique("set home here")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.heading("Is the head in the home corner?");
            ui.label(format!("BurnWorks shows it at X {:.1}, Y {:.1}. This makes where it stands now X 0, Y 0. Nothing moves and the laser stays off.", s.work[0], s.work[1]));
            ui.label("Home is the corner at the bottom left of the bed on screen (usually front left on the laser). If the head is somewhere else, a job could push it against the frame.");
            ui.weak("To undo it: Undo Set Home in the Laser panel.");
            ui.horizontal(|ui| { yes = ui.add_enabled(self.can(super::Act::SetHomeHere, s), egui::Button::new("Yes, set home here")).clicked(); no = ui.button("Cancel").clicked(); });
        });
        if no || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.home_ask = false; }
        if yes { self.home_ask = false; if let Some(l) = &self.laser { l.cmd(crate::laser::Cmd::HomeHere); } }
    }

    /// The confirm screen for Help > Reset to Default.
    pub(super) fn reset_all_window(&mut self, ctx: &egui::Context) {
        if !self.reset_all_ask { return; }
        let (mut yes, mut no) = (false, false);
        egui::Modal::new(egui::Id::unique("reset all")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("Reset BurnWorks to its usual settings?");
            ui.label("This puts back:");
            for l in ["every setting in Settings", "the window's size and place", "toolbars, button order and side panels (where they sit, which are open, the width)", "the AI chat bar's place", "layer settings as you last set them (new designs start with the usual ones, or your Make Default ones)"] { ui.label(format!("  \u{2022} {l}")); }
            ui.label("It keeps your designs, the Art and Material Libraries, macros, devices, saved positions, Make Default layer settings and the AI set-up.");
            ui.colored_label(ui.visuals().warn_fg_color, "This cannot be undone.");
            ui.horizontal(|ui| { yes = ui.button("Reset to Default").clicked(); no = ui.button("Cancel").clicked(); });
        });
        if no || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.reset_all_ask = false; }
        if yes { self.reset_all_ask = false; self.reset_all(ctx); }
    }

    /// Moving shapes with Snap to objects on: when the middle of what is moved comes within 10 pixels of another
    /// shape's middle, it jumps there (a circle drops straight onto the middle of a traced drawing).
    pub(super) fn centre_snap_move(&self, d: Pt) -> Pt {
        if !self.prefs.snap_objects || self.ed.sel.is_empty() { return d; }
        let Some(b) = self.ed.bounds() else { return d };
        let c = ((b[0] + b[2]) / 2.0 + d.0, (b[1] + b[3]) / 2.0 + d.1);
        let r = 10.0 / self.zoom.max(1e-6) as f64;
        let mut best: Option<(f64, Pt)> = None;
        for (i, o) in self.ed.doc.objs.iter().enumerate().take(5000) {
            if self.ed.sel.contains(&i) { continue; }
            let ob = o.bounds();
            let q = ((ob[0] + ob[2]) / 2.0, (ob[1] + ob[3]) / 2.0);
            let dist = (q.0 - c.0).hypot(q.1 - c.1);
            if dist <= r && best.is_none_or(|x| dist < x.0) { best = Some((dist, q)); }
        }
        match best { Some((_, q)) => (d.0 + q.0 - c.0, d.1 + q.1 - c.1), None => d }
    }

    /// A picture pasted with Ctrl+V (a screenshot, Snagit, Paint): it goes in the middle of the view, selected.
    pub(super) fn paste_picture(&mut self, im: &egui::ColorImage) {
        let rgba: Vec<u8> = im.pixels().iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
        let [w, h] = im.resolution(); self.put_pasted(w, h, rgba);
    }
    fn put_pasted(&mut self, w: usize, h: usize, rgba: Vec<u8>) {
        let c = self.center;
        match files::picture_rgba(w, h, rgba).and_then(|k| files::add_picture(&mut self.ed, k, "Pasted picture", c)) {
            Ok(()) => self.message = None,
            Err(e) => self.message = Some(format!("Could not paste the picture: {e}")),
        }
    }
    /// A picture on the Windows clipboard, if there is one: pasted, and true.
    pub(super) fn windows_picture(&mut self) -> bool {
        #[cfg(not(test))]
        if let Ok(img) = arboard::Clipboard::new().and_then(|mut c| c.get_image()) { self.put_pasted(img.width, img.height, img.bytes.into_owned()); return true; }
        false
    }
    /// Edit > Paste with nothing copied in BurnWorks: a picture on the Windows clipboard, or a note on what to do.
    pub(super) fn paste_from_windows(&mut self, _s: &Snap) {
        if !self.windows_picture() { self.message = Some("There is nothing to paste.\n\nHow to fix it: copy shapes in BurnWorks, or copy a picture (a screenshot, Snagit, Paint) and press Ctrl+V.".into()); }
    }

    /// Bend Text: the blue dot in the middle of the one selected piece of text (not locked): the text and where.
    pub(super) fn bend_dot(&self) -> Option<(usize, Pt)> {
        let [i] = self.ed.sel[..] else { return None };
        let o = self.ed.doc.objs.get(i)?;
        if !matches!(o.kind, Kind::Text { .. }) || o.locked || self.tool != Tool::Select { return None; }
        let b = o.bounds();
        Some((i, ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0)))
    }
    /// Tools > Bend Text: straight text gets a first bend (90 degrees, like a rainbow) and the note says how to change it.
    pub(super) fn bend_text_start(&mut self) {
        let texts: Vec<usize> = self.ed.sel.iter().copied().filter(|&i| matches!(self.ed.doc.objs[i].kind, Kind::Text { .. }) && !self.ed.doc.objs[i].locked).collect();
        if texts.is_empty() { self.message = Some("Select a piece of text first (click it with the Select tool).".into()); return; }
        self.tool = Tool::Select;
        self.ed.keep();
        for i in texts { if let Kind::Text { style } = &mut self.ed.doc.objs[i].kind { if style.bend == 0.0 { style.bend = 90.0; } } }
        self.message = Some("Text bent. Drag the blue dot in the middle of the text up or down to bend it more or less, or type the angle in Bend on the Text Options toolbar. Double-click the dot to make it straight again.".into());
    }
    /// Ctrl+F: find any command, panel or setting by a word in its name or description.
    pub(super) fn find_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.find.open { return; }
        let (mut open, mut go_setting, mut go_panel, mut run) = (true, None::<&str>, None::<usize>, None::<Act>);
        let q = self.find.text.trim().to_lowercase();
        if q.is_empty() { self.find.open = false; return; }
        let at = self.find.at.unwrap_or(Pos2::new(300.0, 24.0)) + Vec2::new(0.0, 4.0);
        let sets: Vec<(u32, &(&str, &str))> = top(panels::SETTING_ROWS.iter().filter_map(|r| find_score(&q, r.0, r.1).map(|s| (s, r))), 20);
        let pans: Vec<(u32, usize)> = top((0..PANELS.len()).filter_map(|i| find_score(&q, PANELS[i].0, "").map(|s| (s, i))), 20);
        let acts: Vec<(u32, Act)> = top(actions::ALL_ACTS.iter().copied().filter(|&a| a != Act::FindCommand).filter_map(|a| find_score(&q, actions::info(a).0, &super::tips::about(a)).map(|s| (s, a))), 40);
        // Enter in the box uses the best match (a command that can be used now wins a tie).
        if std::mem::take(&mut self.find.enter) {
            let act = acts.iter().find(|(_, a)| self.can(*a, s)).copied();
            let best = [act.map(|x| x.0), pans.first().map(|x| x.0), sets.first().map(|x| x.0)].into_iter().flatten().max();
            match best {
                Some(b) if act.is_some_and(|x| x.0 == b) => run = act.map(|x| x.1),
                Some(b) if pans.first().is_some_and(|x| x.0 == b) => go_panel = pans.first().map(|x| x.1),
                Some(_) => go_setting = sets.first().map(|x| x.1.0),
                None => {}
            }
        }
        let shown = egui::Window::new("Search results").fits(ctx, egui::Id::unique("search results")).id(egui::Id::unique("search results")).open(&mut open).collapsible(false).resizable(false).fixed_pos(at).default_width(380.0).show(ctx, |ui| {
            // Words that finish the one being typed; a click puts it in.
            let more = completions(&self.find.text);
            if !more.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.weak("Suggestions:");
                    for w in more { if ui.small_button(&w).clicked() { let t = self.find.text.trim_end().to_string(); let keep = t.rsplit_once(' ').map(|(a, _)| format!("{a} ")).unwrap_or_default(); self.find.text = format!("{keep}{w} "); self.find.focus = true; } }
                });
            }
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                if sets.is_empty() && pans.is_empty() && acts.is_empty() {
                    match did_you_mean(&q) {
                        Some(m) => { ui.horizontal(|ui| { ui.label("Nothing found. Did you mean"); if ui.link(&m).clicked() { self.find.text = m.clone(); self.find.focus = true; } ui.label("?"); }); }
                        None => { ui.label("Nothing found. Try another word."); }
                    }
                }
                // The hover says where each one is found; a click uses it straight away.
                if !sets.is_empty() { ui.strong("Settings"); for &(_, &(l, _)) in &sets { if ui.button(format!("{l}  (Edit > Settings)")).on_hover_text(format!("Where: Edit > Settings > {l}\nClick to open Settings showing it.")).clicked() { go_setting = Some(l); } } }
                if !pans.is_empty() { ui.strong("Panels"); for &(_, i) in &pans { if ui.button(format!("{}  (panel)", PANELS[i].0)).on_hover_text(format!("Where: Window > {} (a side panel)\nClick to open it.", PANELS[i].0)).clicked() { go_panel = Some(i); } } }
                if !acts.is_empty() {
                    ui.strong("Commands");
                    for &(_, a) in &acts {
                        let (n, _, _) = actions::info(a);
                        let k = actions::key(a);
                        let on = self.can(a, s);
                        let place = match super::menu_places::place(a) { Some(p) => format!("Where: {p} > {n}"), None => format!("Where: a toolbar button ({n})") };
                        let keys = if k.is_empty() { String::new() } else { format!("   Shortcut: {k}") };
                        let r = ui.add_enabled(on, egui::Button::new(if k.is_empty() { n.to_string() } else { format!("{n}   {k}") })).on_hover_text(format!("{place}{keys}\n{}\nClick to use it now.", super::tips::about(a)));
                        let r = if on { r } else { r.on_disabled_hover_text(format!("{place}{keys}\n{}", self.why_off(a, s))) };
                        if r.clicked() { run = Some(a); }
                    }
                }
            });
        });
        // A click anywhere else (the design, a panel) is done with the search: the results close.
        let away = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }).is_some_and(|p| !shown.as_ref().is_some_and(|w| w.response.rect.contains(p)) && !self.find.boxr.is_some_and(|b| b.contains(p)));
        if away { self.find.open = false; }
        // A result chosen: it opens, and the search is done.
        if go_setting.is_some() || go_panel.is_some() || run.is_some() { self.find.open = false; self.find.text.clear(); }
        if let Some(l) = go_setting { self.win_settings = true; self.settings_find = l.into(); }
        if let Some(i) = go_panel { self.show_panel(i); }
        if let Some(a) = run { self.run(a, s); }
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.find.open = false; self.find.text.clear(); }
    }

    /// The right-click menu on a row of Cuts / Layers.
    pub(super) fn layer_row_menu(&mut self, ui: &mut egui::Ui, i: usize, used: &[usize]) {
        let done = |a: &mut App, ui: &mut egui::Ui| { a.ed.changed = true; ui.close(); };
        if ui.button("Disable This Layer").on_hover_text("Leave this layer out of the job (Output off)").clicked() { self.ed.keep(); self.ed.doc.layers[i].output = false; done(self, ui); }
        if ui.button("Disable All Layers But This One").clicked() { self.ed.keep(); for &k in used { self.ed.doc.layers[k].output = k == i; } done(self, ui); }
        ui.separator();
        if ui.button("Hide This Layer").on_hover_text("Hide it on screen; it still burns if Output is on").clicked() { self.ed.doc.hidden[i] = true; done(self, ui); }
        if ui.button("Hide All Layers But This One").clicked() { for &k in used { self.ed.doc.hidden[k] = k != i; } done(self, ui); }
        ui.separator();
        if ui.button("Select All Shapes in This Layer").clicked() { self.layer = i; self.select_layer_shapes(i, false); ui.close(); }
        if ui.button("Flash Shapes in This Layer").clicked() { self.layer = i; self.flash = Some((i, std::time::Instant::now())); ui.close(); }
    }
}

/// What to do with a window at `o` on a screen of size `m` (both in points): maximise it when it is bigger than the
/// screen, move it back when it hangs off one that starts at 0,0 (a second screen's windows are left alone).
pub(super) fn fit_command(o: Rect, m: Vec2, maxed: bool) -> Option<egui::ViewportCommand> {
    if maxed || m.x < 100.0 || m.y < 100.0 { return None; }
    if o.width() > m.x + 2.0 || o.height() > m.y + 2.0 { return Some(egui::ViewportCommand::Maximized(true)); }
    let on_this = o.min.x > -o.width() / 2.0 && o.min.x < m.x && o.min.y > -o.height() / 2.0 && o.min.y < m.y;
    if !on_this { return None; }
    let to = Pos2::new(o.min.x.clamp(0.0, m.x - o.width()), o.min.y.clamp(0.0, m.y - o.height()));
    (to.distance(o.min) > 1.0).then_some(egui::ViewportCommand::OuterPosition(to))
}

/// Every window BurnWorks opens fits the screen: never wider or taller than it, kept inside its edges, and
/// scrolling when what it holds is taller (a hand check found windows running off a 1280 x 720 screen).
pub(crate) trait Fits { fn fits(self, ctx: &egui::Context, id: egui::Id) -> Self; }
impl Fits for egui::Window<'_> {
    /// `id` is the window's own (title_id of its title, or the id it is given): once the window has grown to the
    /// screen's height it scrolls; before that it keeps its own size.
    fn fits(self, ctx: &egui::Context, id: egui::Id) -> Self {
        let s = ctx.content_rect();
        let tall = (s.height() - 48.0).max(150.0);
        // The window takes `id` itself, so the size looked up below is surely its own (a hand check found the
        // Claude Code walk-through, whose own id came out different, growing past the screen).
        let w = self.id(id).constrain(true).max_width((s.width() - 16.0).max(200.0)).max_height(tall);
        if ctx.memory(|m| m.area_rect(id)).is_some_and(|r| r.height() >= tall - 4.0) { w.vscroll(true) } else { w }
    }
}
/// The id egui gives a window with this title.
pub(crate) fn title_id(t: impl Into<egui::WidgetText>) -> egui::Id { egui::Id::unique(t.into().text()) }
