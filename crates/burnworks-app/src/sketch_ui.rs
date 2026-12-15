//! Sketch tools on the canvas (Fit-Point Spline, 3-Point Arc, Sketch Lines, Edit Sketch) and the Sketch and
//! Parameters windows. The geometry and rules are in sketch.rs. A sketch is an ordinary shape on a layer: it burns
//! as its outlines, through the same job maker and checks as every other shape.

use super::*;
use crate::sketch::{self, Con, Dir, Ent, Param, Sketch};

/// A point clicked while drawing, in the sketch's own millimetres: where, the sketch point it landed on, and the
/// line or arc it was put on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click { pub at: Pt, pub pt: Option<usize>, pub on: Option<usize> }

pub struct SketchUi {
    pub clicks: Vec<Click>,
    /// The sketch being drawn into (None: a new one).
    pub into: Option<usize>,
    /// Picked points and pieces, and the picked rule.
    pub pts: Vec<usize>,
    pub ents: Vec<usize>,
    pub rule: Option<usize>,
    /// Points being dragged, each with its offset from the mouse.
    pub drag: Option<Vec<(usize, Pt)>>,
    /// The value for the next dimension (empty: what is drawn now).
    pub value: String,
    pub params_win: bool,
    /// Whether the Sketch Parameters window was showing last frame (to bring it to the front as it opens).
    pub params_shown: bool,
    pub new_param: (String, String),
    pub join_tol: f64,
    /// Rule labels on the canvas this frame, for clicking.
    pub glyphs: Vec<(Rect, usize)>,
    /// A dimension or parameter being typed: (which, text).
    pub edit: Option<(usize, String)>,
    pub pedit: Option<(usize, String)>,
    /// Why the last drag could not go where the mouse is.
    pub note: Option<String>,
    /// Round Corner radius / Cut Corner distance (mm).
    pub corner: f64,
    /// Grid pattern: across, up, spacing across, spacing up (mm).
    pub grid: (usize, usize, f64, f64),
    /// Ring pattern: how many in all, over how many degrees.
    pub ring: (usize, f64),
}
impl Default for SketchUi {
    fn default() -> Self { SketchUi { clicks: vec![], into: None, pts: vec![], ents: vec![], rule: None, drag: None, value: String::new(), params_win: false, params_shown: false, new_param: (String::new(), String::new()), join_tol: 0.1, glyphs: vec![], edit: None, pedit: None, note: None, corner: 3.0, grid: (3, 1, 20.0, 20.0), ring: (6, 360.0) } }
}

/// The inverse of a placing matrix (identity if it squashes everything flat).
pub fn inv(m: &Mat) -> Mat {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 { return ID; }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])]
}

const LOCKED: &str = "This sketch is locked, so it cannot be changed.\n\nHow to fix it: Arrange > Unlock Selected Shapes, then try again.";

impl App {
    /// The one selected shape, if it is a sketch.
    pub(super) fn sketch_pick(&self) -> Option<usize> {
        match self.ed.sel.as_slice() { [i] if matches!(self.ed.doc.objs.get(*i).map(|o| &o.kind), Some(Kind::Sketch { .. })) => Some(*i), _ => None }
    }
    pub(super) fn sketch_of(&self, i: usize) -> Option<&Sketch> { match self.ed.doc.objs.get(i).map(|o| &o.kind) { Some(Kind::Sketch { sk }) => Some(sk), _ => None } }
    fn sk_local(&self, i: usize, p: Pt) -> Pt { ap(&inv(&self.ed.doc.objs[i].at), p) }
    fn sk_bed(&self, i: usize, p: Pt) -> Pt { ap(&self.ed.doc.objs[i].at, p) }
    /// The pick distance in the sketch's own millimetres.
    fn sk_tol(&self, i: usize) -> f64 { let m = self.ed.doc.objs[i].at; (8.0 / self.zoom) as f64 / (m[0] * m[3] - m[1] * m[2]).abs().sqrt().max(1e-9) }

    /// Changes sketch `i` with `f`, as one undo step. Nothing changes if `f` fails; its message is shown.
    pub(super) fn sk_change(&mut self, i: usize, f: impl FnOnce(&mut Sketch) -> Result<(), String>) -> bool {
        let Some(o) = self.ed.doc.objs.get(i) else { return false };
        if o.locked { self.message = Some(LOCKED.into()); return false; }
        let Kind::Sketch { sk } = &o.kind else { return false };
        let mut s = (**sk).clone();
        match f(&mut s) {
            Ok(()) => {
                self.ed.keep();
                if let Kind::Sketch { sk } = &mut self.ed.doc.objs[i].kind { **sk = s; }
                self.sk_clear_picks();
                true
            }
            Err(e) => { self.message = Some(e); false }
        }
    }
    fn sk_clear_picks(&mut self) { self.sk.pts.clear(); self.sk.ents.clear(); self.sk.rule = None; self.sk.edit = None; }

    pub(super) fn start_sketch_edit(&mut self) {
        if self.sketch_pick().is_none() { return; }
        self.pick(Tool::SketchEdit, None);
        self.sk_clear_picks();
    }

    /// Convert to Sketch: the selected shapes become sketches made from their outlines.
    pub(super) fn convert_to_sketch(&mut self) {
        let pick: Vec<usize> = self.ed.sel.iter().copied().filter(|&i| !matches!(self.ed.doc.objs[i].kind, Kind::Image { .. } | Kind::Sketch { .. })).collect();
        let locked = pick.iter().filter(|&&i| self.ed.doc.objs[i].locked).count();
        let pick: Vec<usize> = pick.into_iter().filter(|&i| !self.ed.doc.objs[i].locked).collect();
        if pick.is_empty() { self.message = Some(if locked > 0 { LOCKED.replace("This sketch is", "The selected shapes are") } else { "Select one or more shapes that are not pictures or sketches already.".into() }); return; }
        let made: Vec<(usize, Sketch)> = pick.iter().map(|&i| (i, Sketch::from_paths(&self.ed.doc.objs[i].outlines().into_iter().map(|p| (p.pts, p.closed)).collect::<Vec<_>>(), 0.02))).filter(|(_, s)| !s.ents.is_empty()).collect();
        if made.is_empty() { self.message = Some("Those shapes have no lines to make a sketch from.".into()); return; }
        self.ed.keep();
        let (mut l, mut a, mut c) = (0, 0, 0);
        for (i, s) in &made {
            l += s.ents.iter().filter(|e| e.is_line()).count(); a += s.ents.iter().filter(|e| e.is_arc()).count(); c += s.ents.iter().filter(|e| e.is_spline()).count();
            let o = &mut self.ed.doc.objs[*i];
            o.kind = Kind::Sketch { sk: Box::new(s.clone()) };
            o.at = ID;
        }
        self.ed.sel = made.iter().map(|x| x.0).collect();
        let skipped = if locked > 0 { format!("\n\n{locked} locked shape(s) were left as they were (Arrange > Unlock Selected Shapes to include them).") } else { String::new() };
        self.message = Some(format!("Made {} sketch(es): {l} line(s), {a} arc(s) and {c} smooth curve(s), within 0.02 mm of the shapes.\n\nSelect one sketch and use Edit Sketch to drag points, join or un-snap ends, and add rules and dimensions.{skipped}", made.len()));
        if made.len() == 1 { self.start_sketch_edit(); }
    }

    pub(super) fn sketch_hint(&self) -> Option<&'static str> {
        Some(match self.tool {
            Tool::Spline => "Click points for the curve to pass through. Click the first point to close; double-click or Enter to finish; Backspace takes back a point.",
            Tool::Arc3 => match self.sk.clicks.len() { 0 => "Click where the arc starts.", 1 => "Click where the arc ends.", _ => "Click a point the arc passes through." },
            Tool::SketchLine => "Click points. Click a sketch point to join to it, or a line or arc to put the point on it. Click the first point to close; double-click or Enter to finish.",
            Tool::SketchTrim => if self.sketch_pick().is_some() { "Click the part of a line or arc to cut away; it is trimmed back to the nearest pieces crossing it." } else { "Click a sketch to trim its pieces." },
            Tool::SketchExtend => if self.sketch_pick().is_some() { "Click near the end of a line to stretch it to the next piece in its way." } else { "Click a sketch to extend its lines." },
            Tool::SketchEdit => if self.sketch_pick().is_some() { "Drag points (drop an end on another to join them). Click to pick points and pieces (Shift adds), then use the Sketch window. Double-click a line or curve to add a point. Del deletes, J joins, U un-snaps." } else { "Click a sketch to edit it." },
            _ => return None,
        })
    }

    /// Where a drawing click lands: on a point of the sketch being drawn into, on one of its lines or arcs, or
    /// at the mouse (with grid and object snapping).
    fn sk_click_at(&self, into: Option<usize>, m: Pt, to: &dyn Fn(Pt) -> Pos2) -> Click {
        if let Some(i) = into {
            if let Some(s) = self.sketch_of(i) {
                let (ml, tol) = (self.sk_local(i, m), self.sk_tol(i));
                if let Some(p) = s.nearest_point(ml, tol) { return Click { at: s.pts[p], pt: Some(p), on: None }; }
                if let Some((e, x)) = s.nearest_ent(ml, tol) { return Click { at: x, pt: None, on: (!s.ents[e].is_spline()).then_some(e) }; }
            }
        }
        // Earlier clicks of this drawing.
        let near = self.sk.clicks.iter().find(|c| { let b = into.map_or(c.at, |i| self.sk_bed(i, c.at)); (to(b) - to(m)).length() < 8.0 });
        if let Some(c) = near { return *c; }
        let p = self.snap_pt(m);
        Click { at: into.map_or(p, |i| self.sk_local(i, p)), pt: None, on: None }
    }

    /// Finishes the drawing in progress (Fit-Point Spline, 3-Point Arc or Sketch Lines).
    pub(super) fn finish_sketch(&mut self, closed: bool) {
        if !matches!(self.tool, Tool::Spline | Tool::Arc3 | Tool::SketchLine) { self.sk.clicks.clear(); return; }
        let clicks = std::mem::take(&mut self.sk.clicks);
        let into = self.sk.into.take().filter(|&i| self.sketch_of(i).is_some());
        let need = match self.tool { Tool::Arc3 => 3, _ => if closed { 3 } else { 2 } };
        if clicks.len() < need { return; }
        if let Some(i) = into { if self.ed.doc.objs[i].locked { self.message = Some(LOCKED.into()); return; } }
        let mut s = into.and_then(|i| self.sketch_of(i).cloned()).unwrap_or_default();
        let mut ids: Vec<usize> = vec![];
        let mut ons = vec![];
        for c in &clicks {
            // A click on an earlier click of this drawing reuses its point.
            let earlier = clicks.iter().position(|d| d.at == c.at && d.pt.is_none()).filter(|&k| k < ids.len()).map(|k| ids[k]);
            let id = match (c.pt, earlier) { (Some(p), _) if p < s.pts.len() => p, (_, Some(p)) => p, _ => s.add_point(c.at) };
            ids.push(id);
            if let Some(e) = c.on { ons.push((id, e)); }
        }
        ids.dedup();
        match self.tool {
            Tool::Arc3 => {
                if ids.len() < 3 || sketch::circle3(s.pts[ids[0]], s.pts[ids[2]], s.pts[ids[1]]).is_none() {
                    self.message = Some("Those three points are in a straight line (or two are the same), so they make no arc.\n\nHow to fix it: click the third point off the line between the first two.".into());
                    return;
                }
                s.add_ent(Ent::Arc { a: ids[0], m: ids[2], b: ids[1] });
            }
            Tool::Spline => {
                if ids.len() < 2 || (closed && ids.len() < 3) { return; }
                s.add_ent(Ent::Spline { pts: ids, closed });
            }
            _ => {
                if ids.len() < 2 { return; }
                for w in ids.windows(2) { s.add_ent(Ent::Line { a: w[0], b: w[1] }); }
                if closed && ids.len() >= 3 && ids[0] != ids[ids.len() - 1] { s.add_ent(Ent::Line { a: ids[ids.len() - 1], b: ids[0] }); }
            }
        }
        let mut refused = 0;
        for (p, e) in ons { if s.add_rule(Con::On { p, e }).is_err() { refused += 1; } }
        if let Err(e) = s.solve(&[]) { self.message = Some(e); return; }
        match into {
            Some(i) => { self.ed.keep(); if let Kind::Sketch { sk } = &mut self.ed.doc.objs[i].kind { **sk = s; } self.ed.sel = vec![i]; }
            None => self.ed.add(Obj { kind: Kind::Sketch { sk: Box::new(s) }, at: ID, layer: self.layer, group: None, locked: false, opts: Default::default() }),
        }
        if refused > 0 { self.message = Some(format!("{refused} point(s) could not be kept on the line or arc you clicked, because that fights the sketch's other rules. They were drawn where you clicked.\n\nHow to fix it: if they must sit on it, remove a rule that fights it (Edit Sketch > Rules), then add Point on.")); }
    }

    /// Mouse handling for the sketch tools. Returns true when one of them is active.
    pub(super) fn sketch_tools(&mut self, ui: &egui::Ui, resp: &egui::Response, to: &dyn Fn(Pt) -> Pos2, from: &dyn Fn(Pos2) -> Pt) -> bool {
        match self.tool {
            Tool::Spline | Tool::Arc3 | Tool::SketchLine => {
                if resp.double_clicked() && self.tool != Tool::Arc3 { self.sk.clicks.pop(); self.finish_sketch(false); return true; }
                if resp.clicked() {
                    if self.sk.clicks.is_empty() { self.sk.into = self.sketch_pick(); }
                    let into = self.sk.into.filter(|&i| self.sketch_of(i).is_some());
                    let c = self.sk_click_at(into, self.mouse, to);
                    let first = self.sk.clicks.first().copied();
                    let closes = self.tool != Tool::Arc3 && self.sk.clicks.len() >= 3 && first.is_some_and(|f| f == c);
                    if closes { self.finish_sketch(true); }
                    else if self.sk.clicks.last() != Some(&c) {
                        self.sk.clicks.push(c);
                        if self.tool == Tool::Arc3 && self.sk.clicks.len() == 3 { self.finish_sketch(false); }
                    }
                }
                true
            }
            Tool::SketchEdit => { self.sketch_edit_input(ui, resp, from); true }
            Tool::SketchTrim | Tool::SketchExtend => { self.sketch_cut_input(resp); true }
            _ => { self.sk.clicks.clear(); false }
        }
    }

    fn sketch_edit_input(&mut self, ui: &egui::Ui, resp: &egui::Response, from: &dyn Fn(Pos2) -> Pt) {
        let shift = ui.input(|i| i.modifiers.shift);
        let Some(i) = self.sketch_pick() else {
            if resp.clicked() {
                match self.ed.hit(self.mouse, self.near_px_sk()) {
                    Some(j) if self.sketch_of(j).is_some() => { self.ed.select(j, false); self.sk_clear_picks(); }
                    Some(_) => self.message = Some("That shape is not a sketch.\n\nHow to fix it: select it, then Tools > Sketch > Convert to Sketch.".into()),
                    None => {}
                }
            }
            return;
        };
        let s = self.sketch_of(i).cloned().unwrap_or_default();
        let ml = self.sk_local(i, self.mouse);
        let tol = self.sk_tol(i);
        let start = ui.input(|x| x.pointer.press_origin());
        let start_l = start.map(|p| self.sk_local(i, from(p))).unwrap_or(ml);
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if self.ed.doc.objs[i].locked { self.message = Some(LOCKED.into()); return; }
            let grab = if let Some(p) = s.nearest_point(start_l, tol) { Some(vec![(p, (0.0, 0.0))]) }
                else if let Some((e, _)) = s.nearest_ent(start_l, tol) { Some(s.ents[e].points().into_iter().map(|p| (p, (s.pts[p].0 - start_l.0, s.pts[p].1 - start_l.1))).collect()) }
                else { None };
            if let Some(g) = grab { self.ed.keep(); self.sk.drag = Some(g); self.sk.note = None; }
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            if let Some(g) = self.sk.drag.clone() {
                let m = if g.len() == 1 { self.sk_local(i, self.snap_pt(self.mouse)) } else { ml };
                let targets: Vec<(usize, Pt)> = g.iter().map(|&(p, o)| (p, (m.0 + o.0, m.1 + o.1))).collect();
                let mut s2 = s.clone();
                let r = s2.solve(&targets);
                match r {
                    Ok(()) => { if let Kind::Sketch { sk } = &mut self.ed.doc.objs[i].kind { **sk = s2; } self.sk.note = None; }
                    Err(e) => self.sk.note = Some(e.lines().next().unwrap_or("").to_string()),
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(g) = self.sk.drag.take() {
                // An end dropped on another point joins them (snaps), unless they belong to the same piece.
                if let [(p, _)] = g.as_slice() {
                    let s = self.sketch_of(i).cloned().unwrap_or_default();
                    let q = (0..s.pts.len()).filter(|&q| q != *p && s.ents.iter().any(|e| e.points().contains(&q)) && sketch::dist(s.pts[q], s.pts[*p]) <= tol)
                        .find(|&q| !s.ents.iter().any(|e| e.points().contains(&q) && e.points().contains(p)));
                    if let Some(q) = q {
                        let mut s2 = s.clone();
                        s2.pts[*p] = s2.pts[q];
                        s2.join_all(&[q.min(*p), q.max(*p)]);
                        match s2.solve(&[]) {
                            Ok(()) => { if let Kind::Sketch { sk } = &mut self.ed.doc.objs[i].kind { **sk = s2; } self.sk_clear_picks(); self.sk.note = Some("Joined.".into()); }
                            Err(e) => self.message = Some(format!("Those two points could not be joined.\n\n{e}")),
                        }
                    }
                }
            }
        }
        if resp.double_clicked() {
            if s.nearest_point(ml, tol).is_none() {
                if let Some((e, x)) = s.nearest_ent(ml, tol) {
                    if s.ents[e].is_arc() { self.message = Some("An arc keeps exactly three points.\n\nHow to fix it: turn it into a smooth curve first (Sketch window > Make curve), then add points.".into()); }
                    else { self.sk_change(i, |s| { s.split(e, x); s.solve(&[]) }); }
                }
            }
            return;
        }
        if resp.clicked() {
            if let Some(&(_, k)) = start.and_then(|p| self.sk.glyphs.iter().find(|g| g.0.contains(p))) { self.sk.rule = Some(k); return; }
            let toggle = |v: &mut Vec<usize>, x: usize| if let Some(k) = v.iter().position(|y| *y == x) { v.remove(k); } else { v.push(x); };
            if let Some(p) = s.nearest_point(ml, tol) {
                if !shift { self.sk.pts.clear(); self.sk.ents.clear(); }
                toggle(&mut self.sk.pts, p);
            } else if let Some((e, _)) = s.nearest_ent(ml, tol) {
                if !shift { self.sk.pts.clear(); self.sk.ents.clear(); }
                toggle(&mut self.sk.ents, e);
            } else {
                match self.ed.hit(self.mouse, self.near_px_sk()) {
                    Some(j) if j != i && self.sketch_of(j).is_some() => { self.ed.select(j, false); self.sk_clear_picks(); }
                    _ => if !shift { self.sk_clear_picks(); },
                }
            }
        }
    }
    fn near_px_sk(&self) -> f64 { (8.0 / self.zoom) as f64 }

    /// Trim and Extend: one click on a piece of the selected sketch.
    fn sketch_cut_input(&mut self, resp: &egui::Response) {
        if !resp.clicked() { return; }
        let hit_other = |me: &mut Self, not: Option<usize>| match me.ed.hit(me.mouse, me.near_px_sk()) {
            Some(j) if Some(j) != not && me.sketch_of(j).is_some() => { me.ed.select(j, false); me.sk_clear_picks(); true }
            _ => false,
        };
        let Some(i) = self.sketch_pick() else {
            if !hit_other(self, None) { self.message = Some("Click a sketch first. Trim and Extend work on the pieces of a sketch.\n\nHow to fix it: click a sketch, or turn a shape into one with Tools > Sketch > Convert to Sketch.".into()); }
            return;
        };
        let Some(s) = self.sketch_of(i).cloned() else { return };
        let (ml, tol) = (self.sk_local(i, self.mouse), self.sk_tol(i));
        match s.nearest_ent(ml, tol) {
            Some((e, _)) => { let trim = self.tool == Tool::SketchTrim; self.sk_change(i, |s| if trim { s.trim(e, ml).map(|_| ()) } else { s.extend(e, ml) }); }
            None => { hit_other(self, Some(i)); }
        }
    }

    /// The picked corner points of the sketch being edited (by where they are), if every one is a corner of two lines.
    pub(super) fn sk_corners(&self) -> Option<Vec<Pt>> {
        if self.tool != Tool::SketchEdit || self.sk.pts.is_empty() || !self.sk.ents.is_empty() { return None; }
        let s = self.sketch_of(self.sketch_pick()?)?;
        self.sk.pts.iter().all(|&p| p < s.pts.len() && { let at = s.ents_at(p); at.len() == 2 && at.iter().all(|&e| s.ents[e].is_line()) }).then(|| self.sk.pts.iter().map(|&p| s.pts[p]).collect())
    }
    pub(super) fn sk_corner(&mut self, round: bool) {
        let (Some(i), Some(at)) = (self.sketch_pick(), self.sk_corners()) else { self.message = Some("Pick one or more corner points where exactly two straight lines meet (Edit Sketch).".into()); return };
        let r = self.sk.corner;
        let mut removed = 0;
        if self.sk_change(i, |s| { for q in &at { let p = s.nearest_point(*q, 1e-6).ok_or("A picked corner moved.")?; removed += s.corner(p, r, round)?; } Ok(()) }) && removed > 0 {
            self.sk.note = Some(format!("{removed} rule(s) on the old corner point were removed, because the corner is no longer there."));
        }
    }
    pub(super) fn sk_mirror_ok(&self) -> bool {
        self.tool == Tool::SketchEdit && self.sk.ents.len() >= 2 && self.sketch_pick().and_then(|i| self.sketch_of(i)).is_some_and(|s| self.sk.ents.last().is_some_and(|&e| e < s.ents.len() && s.ents[e].is_line()))
    }
    pub(super) fn sk_mirror(&mut self) {
        let Some(i) = self.sketch_pick() else { return };
        let ents = self.sk.ents.clone();
        let Some(&axis) = ents.last() else { return };
        self.sk_change(i, |s| s.mirror(&ents[..ents.len() - 1], axis).map(|_| ()));
    }
    pub(super) fn sk_helper(&mut self) {
        let Some(i) = self.sketch_pick() else { return };
        let ents = self.sk.ents.clone();
        let Some(s) = self.sketch_of(i) else { return };
        let on = !ents.iter().all(|&e| s.is_helper(e));
        self.sk_change(i, |s| { s.set_helper(&ents, on); Ok(()) });
    }

    /// Del, J (join) and U (un-snap) while editing a sketch; Backspace takes back a click while drawing.
    pub(super) fn sketch_keys(&mut self, ctx: &egui::Context) -> bool {
        let key = |k: Key| ctx.input(|x| x.key_pressed(k) && !x.modifiers.command && !x.modifiers.alt);
        if matches!(self.tool, Tool::Spline | Tool::Arc3 | Tool::SketchLine) && !self.sk.clicks.is_empty() && key(Key::Backspace) { self.sk.clicks.pop(); return true; }
        if self.tool != Tool::SketchEdit { return false; }
        let Some(i) = self.sketch_pick() else { return false };
        if (key(Key::Delete) || key(Key::Backspace)) && (!self.sk.pts.is_empty() || !self.sk.ents.is_empty() || self.sk.rule.is_some()) { self.sk_delete(i); return true; }
        if key(Key::J) { self.sk_join(i); return true; }
        if key(Key::U) { self.sk_unsnap(i); return true; }
        false
    }

    fn sk_delete(&mut self, i: usize) {
        let (pts, ents, rule) = (self.sk.pts.clone(), self.sk.ents.clone(), self.sk.rule);
        if pts.is_empty() && ents.is_empty() { if let Some(k) = rule { self.sk_change(i, |s| { s.remove_rule(k); Ok(()) }); } return; }
        self.sk_change(i, |s| { s.delete(&pts, &ents); s.solve(&[]) });
    }
    pub(super) fn sk_can_join(&self) -> bool { self.tool == Tool::SketchEdit && self.sketch_pick().is_some() && self.sk.pts.len() >= 2 }
    pub(super) fn sk_can_unsnap(&self) -> bool {
        self.tool == Tool::SketchEdit && self.sketch_pick().and_then(|i| self.sketch_of(i)).is_some_and(|s| matches!(self.sk.pts.as_slice(), [p] if *p < s.pts.len() && s.ents_at(*p).len() >= 2))
    }
    pub(super) fn sk_join(&mut self, i: usize) {
        let pts = self.sk.pts.clone();
        if pts.len() < 2 { self.message = Some("Pick two or more points to join (click one, Shift-click the others).".into()); return; }
        self.sk_change(i, |s| {
            if pts.iter().any(|&p| s.ents.iter().filter(|e| e.points().contains(&p)).any(|e| pts.iter().filter(|q| e.points().contains(q)).count() > 1)) {
                return Err("Two of those points belong to the same piece; joining them would leave it with no length.\n\nHow to fix it: pick points on different pieces.".into());
            }
            s.join_all(&pts);
            s.solve(&[])
        });
    }
    pub(super) fn sk_unsnap(&mut self, i: usize) {
        let pts = self.sk.pts.clone();
        let Some(s) = self.sketch_of(i) else { return };
        if pts.len() != 1 || s.ents_at(pts[0]).len() < 2 { self.message = Some("Pick one point where two or more pieces join, then Un-snap.".into()); return; }
        let p = pts[0];
        self.sk_change(i, |s| { s.unsnap(p); Ok(()) });
    }

    /// The rule a button would add from what is picked, or why it cannot.
    fn sk_rule_for(&self, s: &Sketch, what: &str) -> Result<Con, String> {
        let (pts, ents) = (&self.sk.pts, &self.sk.ents);
        let pair = || -> Option<(usize, usize)> {
            if pts.len() == 2 && ents.is_empty() { return Some((pts[0], pts[1])); }
            if pts.is_empty() && ents.len() == 1 { if let Some(Ent::Line { a, b }) = s.ents.get(ents[0]) { return Some((*a, *b)); } }
            None
        };
        let two = || (ents.len() == 2 && pts.is_empty()).then(|| (ents[0], ents[1]));
        let val = |c: &Con| if self.sk.value.trim().is_empty() { sketch::num(s.measure(c)) } else { self.sk.value.trim().to_string() };
        let c = match what {
            "Level" | "Upright" => pair().map(|(a, b)| Con::Level { a, b, upright: what == "Upright" }).ok_or("Pick one line, or two points.")?,
            "Parallel" => two().map(|(e1, e2)| Con::Parallel { e1, e2 }).ok_or("Pick two lines.")?,
            "Right angle" => two().map(|(e1, e2)| Con::Square { e1, e2 }).ok_or("Pick two lines.")?,
            "Equal" => two().map(|(e1, e2)| Con::Equal { e1, e2 }).ok_or("Pick two lines, or two arcs.")?,
            "Smooth join" => two().map(|(e1, e2)| Con::Tangent { e1, e2 }).ok_or("Pick two pieces that meet (or a line or arc and an arc it should touch).")?,
            "Point on" => if pts.len() == 1 && ents.len() == 1 { Con::On { p: pts[0], e: ents[0] } } else { return Err("Pick one point and one line or arc.".into()) },
            "Length" | "Across" | "Up" => {
                let (a, b) = pair().ok_or("Pick one line, or two points.")?;
                let how = match what { "Length" => Dir::Straight, "Across" => Dir::Across, _ => Dir::Up };
                let c = Con::Length { a, b, how, value: String::new() };
                Con::Length { a, b, how, value: val(&c) }
            }
            "Radius" => {
                let e = (ents.len() == 1 && pts.is_empty()).then(|| ents[0]).filter(|&e| s.ents.get(e).is_some_and(|x| x.is_arc())).ok_or("Pick one arc.")?;
                Con::Radius { e, value: val(&Con::Radius { e, value: String::new() }) }
            }
            "Angle" => {
                let (e1, e2) = two().ok_or("Pick two lines.")?;
                Con::Angle { e1, e2, value: val(&Con::Angle { e1, e2, value: String::new() }) }
            }
            _ => return Err("Unknown rule.".into()),
        };
        s.check_rule(&c)?;
        Ok(c)
    }

    /// The Sketch window (while editing a sketch) and the Parameters window.
    pub(super) fn sketch_windows(&mut self, ctx: &egui::Context) {
        let Some(i) = self.sketch_pick() else { self.sk.params_win = false; if self.tool == Tool::SketchEdit { self.sk_clear_picks(); } return };
        let Some(s) = self.sketch_of(i).cloned() else { return };
        // Picks can never point at things that are gone.
        self.sk.pts.retain(|&p| p < s.pts.len());
        self.sk.ents.retain(|&e| e < s.ents.len());
        if self.sk.rule.is_some_and(|k| k >= s.cons.len()) { self.sk.rule = None; }
        if self.tool == Tool::SketchEdit { self.sketch_window(ctx, i, &s); }
        if self.sk.params_win {
            // When it opens, it comes to the front, so no other window hides it.
            let opening = !self.sk.params_shown;
            self.params_window(ctx, i, &s);
            if opening { ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("Sketch Parameters"))); }
        }
        self.sk.params_shown = self.sk.params_win;
    }

    fn sketch_window(&mut self, ctx: &egui::Context, i: usize, s: &Sketch) {
        let mut open = true;
        // At most about half the screen tall (it scrolls inside), so it never covers the Sketch Parameters window,
        // which opens in the bottom-right corner.
        let tall = ((ctx.content_rect().height() - 110.0) * 0.55).max(200.0);
        egui::Window::new("Sketch").fits(ctx, super::feel::title_id("Sketch")).open(&mut open).default_width(340.0).resizable(true).max_height(tall).vscroll(true).pivot(Align2::RIGHT_TOP).default_pos(ctx.content_rect().right_top() + Vec2::new(-10.0, 110.0)).show(ctx, |ui| {
            let n = |f: fn(&Ent) -> bool| s.ents.iter().filter(|e| f(e)).count();
            ui.label(format!("{} line(s), {} arc(s), {} curve(s); {} point(s); {} rule(s).", n(Ent::is_line), n(Ent::is_arc), n(Ent::is_spline), s.pts.len(), s.cons.len()));
            let m = self.ed.doc.objs[i].at;
            if ((m[0] * m[3] - m[1] * m[2]).abs() - 1.0).abs() > 1e-6 { ui.weak("This sketch has been resized on the bed: its dimensions are in its own millimetres, before the resize."); }
            if self.ed.doc.objs[i].locked { ui.colored_label(Color32::from_rgb(230, 160, 60), "Locked: Arrange > Unlock Selected Shapes to change it."); }
            if let Some(nt) = &self.sk.note { ui.colored_label(Color32::from_rgb(230, 160, 60), nt); }
            ui.separator();
            let picked = |v: &[usize], f: &dyn Fn(usize) -> bool| v.iter().filter(|&&x| f(x)).count();
            let (np, nl, na, nc) = (self.sk.pts.len(), picked(&self.sk.ents, &|e| s.ents[e].is_line()), picked(&self.sk.ents, &|e| s.ents[e].is_arc()), picked(&self.sk.ents, &|e| s.ents[e].is_spline()));
            ui.label(if np + nl + na + nc == 0 { "Picked: nothing. Click points and pieces on the sketch (Shift adds more).".to_string() } else { format!("Picked: {np} point(s), {nl} line(s), {na} arc(s), {nc} curve(s).") });
            ui.separator();
            ui.strong("Join");
            ui.horizontal_wrapped(|ui| {
                let can_join = self.sk.pts.len() >= 2;
                if ui.add_enabled(can_join, egui::Button::new("Join (J)")).on_hover_text("Snap the picked points together into one, so their pieces stay joined.").on_disabled_hover_text("Pick two or more points (click one, Shift-click the others).").clicked() { self.sk_join(i); }
                let can_un = self.sk.pts.len() == 1 && s.ents_at(self.sk.pts[0]).len() >= 2;
                if ui.add_enabled(can_un, egui::Button::new("Un-snap (U)")).on_hover_text("Give each piece that joins here its own point again, so they can be pulled apart.").on_disabled_hover_text("Pick one point where two or more pieces join.").clicked() { self.sk_unsnap(i); }
                ui.label("ends closer than");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.join_tol).range(0.001..=10.0).speed(0.01).suffix(" mm"));
                let tol = self.sk.join_tol;
                if ui.button("Join them").on_hover_text("Join every pair of piece ends that are closer than this (for imported drawings whose lines nearly meet).").clicked() {
                    let mut made = 0;
                    if self.sk_change(i, |s| { made = s.join_close(tol); if made == 0 { return Err(format!("No piece ends are closer than {tol} mm.\n\nHow to fix it: make the distance larger, or drag an end onto the other.")); } s.solve(&[]) }) { self.sk.note = Some(format!("Joined {made} pair(s) of ends.")); }
                }
            });
            ui.strong("Rules");
            ui.horizontal_wrapped(|ui| {
                for (name, tip) in [("Level", "The picked line (or two points) stays level."), ("Upright", "The picked line (or two points) stays straight up and down."), ("Parallel", "Two lines stay parallel."), ("Right angle", "Two lines stay at a right angle."), ("Equal", "Two lines stay the same length, or two arcs the same radius."), ("Smooth join", "Two pieces meet smoothly, with no corner (curves bend to fit). A line or arc can also just touch an arc."), ("Point on", "A point stays on a line (or the line carried on) or on an arc's circle.")] {
                    let r = self.sk_rule_for(s, name);
                    let resp = ui.add_enabled(r.is_ok(), egui::Button::new(name)).on_hover_text(tip);
                    let resp = if let Err(e) = &r { resp.on_disabled_hover_text(format!("{tip}\n\n{e}")) } else { resp };
                    if resp.clicked() { if let Ok(c) = r { self.sk_change(i, |s| s.add_rule(c)); } }
                }
                let pts = self.sk.pts.clone();
                if ui.add_enabled(!pts.is_empty(), egui::Button::new("Fix")).on_hover_text("The picked points stay exactly where they are.").on_disabled_hover_text("Pick one or more points.").clicked() {
                    self.sk_change(i, |s| { for &p in &pts { if !s.cons.iter().any(|c| matches!(c, Con::Fixed { p: q, .. } if *q == p)) { s.cons.push(Con::Fixed { p, at: s.pts[p] }); } } Ok(()) });
                }
                let fixed = pts.iter().any(|&p| s.cons.iter().any(|c| matches!(c, Con::Fixed { p: q, .. } if *q == p)));
                if ui.add_enabled(fixed, egui::Button::new("Unfix")).on_hover_text("Let the picked points move again.").on_disabled_hover_text("Pick a fixed point.").clicked() {
                    self.sk_change(i, |s| { s.cons.retain(|c| !matches!(c, Con::Fixed { p, .. } if pts.contains(p))); Ok(()) });
                }
            });
            ui.strong("Dimensions");
            ui.horizontal(|ui| {
                ui.label("Value");
                ui.add(egui::TextEdit::singleline(&mut self.sk.value).desired_width(110.0).hint_text("as drawn")).on_hover_text("A number (mm, or degrees for angles) or a sum using parameters, such as width / 2 + 3. Leave empty to keep the size as drawn. Units: mm, cm, in.");
                if ui.button("Parameters...").on_hover_text("Named values that dimensions can use.").clicked() { self.sk.params_win = true; }
            });
            ui.horizontal_wrapped(|ui| {
                for (name, tip) in [("Length", "The distance between two points (or a line's length)."), ("Across", "How far across (left to right) two points are."), ("Up", "How far up two points are."), ("Radius", "The radius of an arc."), ("Angle", "The angle between two lines, in degrees.")] {
                    let r = self.sk_rule_for(s, name);
                    let resp = ui.add_enabled(r.is_ok(), egui::Button::new(name)).on_hover_text(tip);
                    let resp = if let Err(e) = &r { resp.on_disabled_hover_text(format!("{tip}\n\n{e}")) } else { resp };
                    if resp.clicked() { if let Ok(c) = r { if self.sk_change(i, |s| s.add_rule(c)) { self.sk.value.clear(); } } }
                }
            });
            ui.strong("Corners");
            ui.horizontal_wrapped(|ui| {
                ui.label("Size");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.corner).range(0.01..=1000.0).speed(0.1).suffix(" mm")).on_hover_text("Round Corner: the radius of the arc. Cut Corner: how much each line is shortened.");
                let ok = self.sk_corners().is_some();
                if ui.add_enabled(ok, egui::Button::new("Round corner")).on_hover_text("Round the picked corner point(s) with an arc (it gets a Radius dimension you can change).").on_disabled_hover_text("Pick one or more corner points where exactly two straight lines meet.").clicked() { self.sk_corner(true); }
                if ui.add_enabled(ok, egui::Button::new("Cut corner")).on_hover_text("Cut the picked corner point(s) off at an angle.").on_disabled_hover_text("Pick one or more corner points where exactly two straight lines meet.").clicked() { self.sk_corner(false); }
                if ui.button("Trim...").on_hover_text("Then click the part of a line or arc to cut away.").clicked() { self.pick(Tool::SketchTrim, None); }
                if ui.button("Extend...").on_hover_text("Then click near the end of a line to stretch it to the next piece.").clicked() { self.pick(Tool::SketchExtend, None); }
            });
            ui.strong("Copies");
            ui.horizontal_wrapped(|ui| {
                let ok = self.sk_mirror_ok();
                if ui.add_enabled(ok, egui::Button::new("Mirror")).on_hover_text("Mirror the picked pieces across the line picked last. The copy stays a mirror image.").on_disabled_hover_text("Pick the pieces to mirror, then a straight mirror line last (Shift-click).").clicked() { self.sk_mirror(); }
                let ents = self.sk.ents.clone();
                let helper = !ents.is_empty() && ents.iter().all(|&e| s.is_helper(e));
                if ui.add_enabled(!ents.is_empty(), egui::Button::new(if helper { "Make ordinary" } else { "Construction" })).on_hover_text("Construction pieces are dashed: they guide drawing and hold rules, but never burn.").on_disabled_hover_text("Pick pieces first.").clicked() { self.sk_helper(); }
            });
            ui.horizontal_wrapped(|ui| {
                let ents = self.sk.ents.clone();
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.grid.0).range(1..=200)); ui.label("across ×");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.grid.1).range(1..=200)); ui.label("up, every");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.grid.2).speed(0.5).suffix(" mm")); ui.label("and");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.grid.3).speed(0.5).suffix(" mm"));
                let (nx, ny, dx, dy) = self.sk.grid;
                if ui.add_enabled(!ents.is_empty() && nx * ny > 1, egui::Button::new("Make grid")).on_hover_text("Copy the picked pieces in a grid (the original counts as one). Copies are separate; they do not follow the original.").on_disabled_hover_text("Pick pieces, and ask for more than one.").clicked() { self.sk_change(i, |s| s.pattern_grid(&ents, nx, ny, dx, dy).map(|_| ())); }
            });
            ui.horizontal_wrapped(|ui| {
                let ents: Vec<usize> = self.sk.ents.clone();
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.ring.0).range(2..=360)); ui.label("in all, over");
                crate::ui::feel::num(ui, egui::DragValue::new(&mut self.sk.ring.1).range(-360.0..=360.0).suffix("°"));
                let centre = (self.sk.pts.len() == 1).then(|| s.pts.get(self.sk.pts[0]).copied()).flatten();
                let (n, deg) = self.sk.ring;
                if ui.add_enabled(!ents.is_empty() && centre.is_some(), egui::Button::new("Make ring")).on_hover_text("Copy the picked pieces round the picked point (the original counts as one).").on_disabled_hover_text("Pick the pieces, and one point (Shift-click) to turn them round.").clicked() {
                    let c = centre.unwrap();
                    self.sk_change(i, |s| s.pattern_ring(&ents, c, n, deg).map(|_| ()));
                }
            });
            ui.strong("Pieces");
            ui.horizontal_wrapped(|ui| {
                let ents = self.sk.ents.clone();
                let curve_ok = !ents.is_empty() && ents.iter().all(|&e| !s.ents[e].is_spline());
                if ui.add_enabled(curve_ok, egui::Button::new("Make curve")).on_hover_text("Turn the picked lines and arcs (joined end to end) into one smooth curve through their points.").on_disabled_hover_text("Pick lines or arcs that are joined end to end.").clicked() {
                    self.sk_change(i, |s| { s.to_curve(&ents)?; s.solve(&[]) });
                }
                let straight_ok = ents.len() == 1 && s.ents[ents[0]].is_spline();
                if ui.add_enabled(straight_ok, egui::Button::new("Straighten")).on_hover_text("Turn the picked curve into straight lines between its points.").on_disabled_hover_text("Pick one curve.").clicked() {
                    self.sk_change(i, |s| { s.to_lines(ents[0])?; s.solve(&[]) });
                }
                let del_ok = !self.sk.pts.is_empty() || !ents.is_empty();
                if ui.add_enabled(del_ok, egui::Button::new("Delete picked (Del)")).on_hover_text("Delete the picked points and pieces, and the rules that use them.").on_disabled_hover_text("Pick points or pieces first.").clicked() { self.sk_delete(i); }
            });
            ui.separator();
            egui::CollapsingHeader::new(format!("Rules and dimensions ({})", s.cons.len())).default_open(true).show(ui, |ui| {
                if s.cons.is_empty() { ui.weak("None yet. Pick points or pieces, then a rule or dimension above."); }
                egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                    for k in 0..s.cons.len() {
                        ui.horizontal(|ui| {
                            let on = self.sk.rule == Some(k);
                            let name = match &s.cons[k] { Con::Length { how: Dir::Straight, .. } => "Length".to_string(), Con::Length { how: Dir::Across, .. } => "Across".into(), Con::Length { how: Dir::Up, .. } => "Up".into(), Con::Radius { .. } => "Radius".into(), Con::Angle { .. } => "Angle".into(), _ => s.describe(k) };
                            if ui.selectable_label(on, name).on_hover_text(s.describe(k)).clicked() { self.sk.rule = if on { None } else { Some(k) }; }
                            if let Some(v) = s.cons[k].value() {
                                let mut text = match &self.sk.edit { Some((kk, t)) if *kk == k => t.clone(), _ => v.clone() };
                                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(100.0)).on_hover_text("Type a number or a sum (such as width / 2), then press Enter.");
                                if r.changed() { self.sk.edit = Some((k, text.clone())); }
                                if r.lost_focus() {
                                    if let Some((kk, t)) = self.sk.edit.take() { if kk == k && t.trim() != v.trim() { let t = t.trim().to_string(); self.sk_change(i, |s| { if let Some(x) = s.cons[k].value_mut() { *x = t; } s.solve(&[]) }); } }
                                }
                                if let Ok(vals) = s.values() { if let Some(Some(x)) = vals.get(k) { if v.trim().parse::<f64>().is_err() { ui.weak(format!("= {}", sketch::num(*x))); } } }
                            }
                            if ui.small_button("Remove").on_hover_text("Remove this rule (nothing moves until you drag).").clicked() { self.sk_change(i, |s| { s.remove_rule(k); Ok(()) }); }
                        });
                    }
                });
            });
            ui.separator();
            if ui.button("Done").on_hover_text("Stop editing this sketch.").clicked() { self.tool = Tool::Select; }
        });
        if !open { self.tool = Tool::Select; }
    }

    fn params_window(&mut self, ctx: &egui::Context, i: usize, s: &Sketch) {
        let mut open = true;
        egui::Window::new("Sketch Parameters").fits(ctx, super::feel::title_id("Sketch Parameters")).open(&mut open).default_width(360.0).pivot(Align2::RIGHT_BOTTOM).default_pos(ctx.content_rect().right_bottom() + Vec2::new(-10.0, -60.0)).show(ctx, |ui| {
            ui.label("Named values this sketch's dimensions can use, such as width = 80 or height = width / 2. Change one and every dimension that uses it follows.");
            ui.separator();
            egui::Grid::new("params").num_columns(4).striped(true).show(ui, |ui| {
                ui.strong("Name"); ui.strong("Value or sum"); ui.strong("Works out to"); ui.label(""); ui.end_row();
                for k in 0..s.params.len() {
                    ui.label(&s.params[k].name);
                    let v = s.params[k].expr.clone();
                    let mut text = match &self.sk.pedit { Some((kk, t)) if *kk == k => t.clone(), _ => v.clone() };
                    let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(120.0));
                    if r.changed() { self.sk.pedit = Some((k, text.clone())); }
                    if r.lost_focus() {
                        if let Some((kk, t)) = self.sk.pedit.take() { if kk == k && t.trim() != v.trim() { let t = t.trim().to_string(); self.sk_change(i, |s| { s.params[k].expr = t; s.solve(&[]) }); } }
                    }
                    match sketch::eval(&v, &s.params) { Ok(x) => { ui.label(sketch::num(x)); } Err(e) => { ui.colored_label(Color32::from_rgb(230, 120, 90), "problem").on_hover_text(e); } }
                    if ui.small_button("Remove").clicked() {
                        let name = s.params[k].name.clone();
                        self.sk_change(i, |s| {
                            if s.cons.iter().filter_map(|c| c.value()).chain(s.params.iter().filter(|p| p.name != name).map(|p| &p.expr)).any(|v| sketch::eval(v, &s.params.iter().filter(|p| p.name != name).cloned().collect::<Vec<_>>()).is_err() && sketch::eval(v, &s.params).is_ok()) {
                                return Err(format!("\"{name}\" is still used by a dimension or another parameter.\n\nHow to fix it: change those to a number first, then remove it."));
                            }
                            s.params.remove(k);
                            Ok(())
                        });
                    }
                    ui.end_row();
                }
                ui.add(egui::TextEdit::singleline(&mut self.sk.new_param.0).desired_width(90.0).hint_text("name"));
                ui.add(egui::TextEdit::singleline(&mut self.sk.new_param.1).desired_width(120.0).hint_text("value or sum"));
                if ui.button("Add").clicked() {
                    let (name, expr) = (self.sk.new_param.0.trim().to_string(), self.sk.new_param.1.trim().to_string());
                    let ok = self.sk_change(i, |s| {
                        if !sketch::valid_name(&name) { return Err(format!("\"{name}\" cannot be used as a name.\n\nHow to fix it: start with a letter, then use only letters, digits and _ (at most 30), and not a word BurnWorks uses (sqrt, abs, sin, cos, tan, round, pi, mm, cm, in, deg).")); }
                        if s.params.iter().any(|p| p.name == name) { return Err(format!("There is already a parameter called \"{name}\".\n\nHow to fix it: change its value in the list instead, or pick another name.")); }
                        if s.params.len() >= sketch::MAX_PARAMS { return Err(format!("A sketch can have at most {} parameters.", sketch::MAX_PARAMS)); }
                        s.params.push(Param { name: name.clone(), expr: expr.clone() });
                        sketch::eval(&expr, &s.params).map_err(|e| format!("{e}\n\nHow to fix it: type a number, or a sum of numbers and other parameters, such as 80 or width / 2."))?;
                        Ok(())
                    });
                    if ok { self.sk.new_param = (String::new(), String::new()); }
                }
                ui.end_row();
            });
        });
        if !open { self.sk.params_win = false; }
    }

    /// The sketch being drawn or edited: its points, picked pieces, rule labels and the drawing in progress.
    pub(super) fn sketch_draw(&mut self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        self.sk.glyphs.clear();
        let orange = icons::ACCENT;
        let drawing = matches!(self.tool, Tool::Spline | Tool::Arc3 | Tool::SketchLine);
        let into = if drawing { if self.sk.clicks.is_empty() { self.sketch_pick() } else { self.sk.into } } else { self.sketch_pick() };
        let cutting = matches!(self.tool, Tool::SketchTrim | Tool::SketchExtend);
        if (drawing || cutting || self.tool == Tool::SketchEdit) && into.is_some() {
            let i = into.unwrap();
            if let Some(s) = self.sketch_of(i).cloned() {
                let bed = |p: Pt| to(self.sk_bed(i, p));
                let hover = if (self.tool == Tool::SketchEdit || cutting) && self.sk.drag.is_none() { let ml = self.sk_local(i, self.mouse); let tol = self.sk_tol(i); (s.nearest_point(ml, tol), s.nearest_ent(ml, tol).map(|x| x.0)) } else { (None, None) };
                let rule_ents: Vec<usize> = self.sk.rule.and_then(|k| s.cons.get(k)).map(|c| match *c { Con::Parallel { e1, e2 } | Con::Square { e1, e2 } | Con::Equal { e1, e2 } | Con::Tangent { e1, e2 } | Con::Angle { e1, e2, .. } => vec![e1, e2], Con::On { e, .. } | Con::Radius { e, .. } => vec![e], _ => vec![] }).unwrap_or_default();
                for &e in &s.helpers {
                    if e < s.ents.len() { let v: Vec<Pos2> = s.ent_line(e).into_iter().map(bed).collect(); pa.add(egui::Shape::dashed_line(&v, Stroke::new(1.2, Color32::from_rgb(140, 170, 210)), 6.0, 4.0)); }
                }
                for e in 0..s.ents.len() {
                    let picked = self.sk.ents.contains(&e) || rule_ents.contains(&e);
                    if !picked && hover.1 != Some(e) { continue; }
                    let v: Vec<Pos2> = s.ent_line(e).into_iter().map(bed).collect();
                    pa.add(egui::Shape::line(v, Stroke::new(if picked { 3.5 } else { 2.5 }, if picked { orange } else { Color32::from_rgb(150, 200, 255) })));
                }
                let mut joined = vec![0usize; s.pts.len()];
                for e in &s.ents { if let Some((a, b)) = e.ends() { joined[a] += 1; if b != a { joined[b] += 1; } } }
                let mut inner = vec![false; s.pts.len()];
                for e in &s.ents { let ends = e.ends(); for p in e.points() { if ends.is_none_or(|(a, b)| p != a && p != b) { inner[p] = true; } } }
                let fixed: Vec<usize> = s.cons.iter().filter_map(|c| if let Con::Fixed { p, .. } = c { Some(*p) } else { None }).collect();
                let rule_pts: Vec<usize> = self.sk.rule.and_then(|k| s.cons.get(k)).map(|c| match *c { Con::Level { a, b, .. } | Con::Length { a, b, .. } => vec![a, b], Con::On { p, .. } | Con::Fixed { p, .. } => vec![p], _ => vec![] }).unwrap_or_default();
                for p in 0..s.pts.len() {
                    if joined[p] == 0 && !inner[p] { continue; }
                    let c = bed(s.pts[p]);
                    let picked = self.sk.pts.contains(&p) || rule_pts.contains(&p);
                    if picked { pa.circle_filled(c, 5.5, orange); }
                    else if fixed.contains(&p) { pa.rect_filled(Rect::from_center_size(c, Vec2::splat(8.0)), CornerRadius::ZERO, Color32::from_rgb(200, 60, 60)); }
                    else if inner[p] && joined[p] == 0 { pa.rect_stroke(Rect::from_center_size(c, Vec2::splat(7.0)), CornerRadius::ZERO, Stroke::new(1.2, Color32::WHITE), StrokeKind::Middle); }
                    else if joined[p] >= 2 { pa.circle_filled(c, 3.8, Color32::WHITE); }
                    else { pa.circle_stroke(c, 3.8, Stroke::new(1.4, Color32::WHITE)); }
                    if hover.0 == Some(p) { pa.circle_stroke(c, 8.0, Stroke::new(1.5, Color32::from_rgb(150, 200, 255))); }
                }
                if self.tool == Tool::SketchEdit { self.sketch_glyphs(pa, i, &s, to); }
            }
        }
        // The drawing in progress, ending at the mouse.
        if drawing && !self.sk.clicks.is_empty() {
            let into = self.sk.into.filter(|&i| self.sketch_of(i).is_some());
            let bed = |p: Pt| into.map_or(p, |i| self.sk_bed(i, p));
            let mut v: Vec<Pt> = self.sk.clicks.iter().map(|c| bed(c.at)).collect();
            let m = self.snap_pt(self.mouse);
            let st = Stroke::new(1.5, layer_color(self.layer));
            let line: Vec<Pt> = match self.tool {
                Tool::Arc3 if v.len() == 2 => crate::sketch::Sketch { pts: vec![v[0], m, v[1]], ents: vec![Ent::Arc { a: 0, m: 1, b: 2 }], ..Default::default() }.ent_line(0),
                Tool::Spline => { v.push(m); crate::sketch::Sketch { pts: v.clone(), ents: vec![Ent::Spline { pts: (0..v.len()).collect(), closed: false }], ..Default::default() }.ent_line(0) }
                _ => { v.push(m); v.clone() }
            };
            pa.add(egui::Shape::line(line.into_iter().map(to).collect(), st));
            for c in &self.sk.clicks { pa.circle_filled(to(bed(c.at)), 3.5, orange); }
        }
    }

    /// Small labels for each rule, next to what it holds; click one to pick that rule.
    fn sketch_glyphs(&mut self, pa: &egui::Painter, i: usize, s: &Sketch, to: &dyn Fn(Pt) -> Pos2) {
        let at_m = self.ed.doc.objs[i].at;
        let bed = |p: Pt| to(ap(&at_m, p));
        let mut glyphs = vec![];
        let mid = |e: usize| -> Pos2 { let l = s.ent_line(e); bed(l[l.len() / 2]) };
        let mid2 = |a: usize, b: usize| -> Pos2 { let (p, q) = (bed(s.pts[a]), bed(s.pts[b])); p + (q - p) * 0.5 };
        let vals = s.values().unwrap_or_else(|_| vec![None; s.cons.len()]);
        let mut used: Vec<Pos2> = vec![];
        for (k, c) in s.cons.iter().enumerate() {
            let (spots, text): (Vec<Pos2>, String) = match c {
                Con::Level { a, b, upright } => (vec![mid2(*a, *b)], if *upright { "V" } else { "H" }.into()),
                Con::Parallel { e1, e2 } => (vec![mid(*e1), mid(*e2)], "//".into()),
                Con::Square { e2, .. } => (vec![mid(*e2)], "90°".into()),
                Con::Equal { e1, e2 } => (vec![mid(*e1), mid(*e2)], "=".into()),
                Con::Tangent { e1, e2 } => (vec![s.ents[*e1].ends().and_then(|(a, b)| s.ents[*e2].ends().and_then(|(c, d)| [a, b].into_iter().find(|p| *p == c || *p == d))).map_or_else(|| mid(*e2), |p| bed(s.pts[p]))], "T".into()),
                Con::On { p, .. } => (vec![bed(s.pts[*p])], "on".into()),
                Con::Fixed { p, .. } => (vec![bed(s.pts[*p])], "fix".into()),
                Con::Length { a, b, how, .. } => (vec![mid2(*a, *b)], format!("{}{}", match how { Dir::Straight => "", Dir::Across => "↔", Dir::Up => "↕" }, vals[k].map_or("?".into(), sketch::num))),
                Con::Radius { e, .. } => (vec![mid(*e)], format!("R{}", vals[k].map_or("?".into(), sketch::num))),
                Con::Angle { e2, .. } => (vec![mid(*e2)], format!("{}°", vals[k].map_or("?".into(), sketch::num))),
                Con::Mirror { a, b, .. } => (vec![bed(s.pts[*a]), bed(s.pts[*b])], "|".into()),
            };
            let on = self.sk.rule == Some(k);
            for sp in spots {
                // Labels that would land on top of each other are nudged down.
                let mut at = sp + Vec2::new(10.0, -12.0);
                while used.iter().any(|u| (*u - at).length() < 12.0) { at.y += 14.0; }
                used.push(at);
                let galley = pa.layout_no_wrap(text.clone(), FontId::proportional(11.0), Color32::WHITE);
                let r = Rect::from_min_size(at, galley.size()).expand(2.0);
                pa.rect_filled(r, CornerRadius::same(3), if on { icons::ACCENT } else { Color32::from_rgba_unmultiplied(40, 70, 110, 220) });
                pa.galley(at, galley, Color32::WHITE);
                glyphs.push((r, k));
            }
        }
        self.sk.glyphs = glyphs;
    }
}
