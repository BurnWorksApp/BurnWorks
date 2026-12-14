//! Canvas tools used with the mouse: Edit Nodes, Trim Shapes, Add Tabs, Measure and Two-Point Rotate / Scale.

use super::*;

impl App {
    fn near_px(&self) -> f64 { (8.0 / self.zoom) as f64 }

    /// The editable point nearest the mouse on the selected shapes: (shape, line, point).
    fn node_under(&self, p: Pt) -> Option<(usize, usize, usize)> {
        let mut best = None;
        let mut bd = self.near_px();
        for &i in &self.ed.sel {
            if matches!(self.ed.doc.objs[i].kind, Kind::Image { .. }) { continue; }
            for (j, l) in self.ed.doc.objs[i].outlines().iter().enumerate() {
                for (k, q) in l.pts.iter().enumerate() { let d = (q.0 - p.0).hypot(q.1 - p.1); if d < bd { bd = d; best = Some((i, j, k)); } }
            }
        }
        best
    }
    /// The line segment nearest the mouse on the selected shapes: (shape, line, segment start, point on it).
    fn segment_under(&self, p: Pt) -> Option<(usize, usize, usize, Pt)> {
        let mut best = None;
        let mut bd = self.near_px();
        for &i in &self.ed.sel {
            if matches!(self.ed.doc.objs[i].kind, Kind::Image { .. }) { continue; }
            for (j, l) in self.ed.doc.objs[i].outlines().iter().enumerate() {
                let n = l.pts.len();
                for k in 0..if l.closed { n } else { n.saturating_sub(1) } {
                    let (a, b) = (l.pts[k], l.pts[(k + 1) % n]);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let ll = dx * dx + dy * dy;
                    let t = if ll > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
                    let q = (a.0 + t * dx, a.1 + t * dy);
                    let d = (q.0 - p.0).hypot(q.1 - p.1);
                    if d < bd { bd = d; best = Some((i, j, k, q)); }
                }
            }
        }
        best
    }

    /// Mouse handling for the special tools. Returns true when one of them is active.
    pub(super) fn canvas_tools(&mut self, ui: &egui::Ui, resp: &egui::Response, from: &dyn Fn(Pos2) -> Pt) -> bool {
        let m = self.mouse;
        // Where the button went down (a drag is only noticed after the mouse has moved a little).
        let start = ui.input(|i| i.pointer.press_origin()).map(from).unwrap_or(m);
        let shift = ui.input(|i| i.modifiers.shift);
        match self.tool {
            Tool::Nodes => {
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some((i, j, k)) = self.node_under(start) { self.ed.keep(); self.ed.bake(i); self.node_sel = Some((i, j, k)); self.node_drag = true; }
                }
                if self.node_drag && resp.dragged_by(egui::PointerButton::Primary) { if let Some((i, j, k)) = self.node_sel { self.ed.move_node(i, j, k, m); } }
                if resp.drag_stopped() { self.node_drag = false; }
                if resp.double_clicked() {
                    if let Some((i, j, k, q)) = self.segment_under(m) { if self.node_under(m).is_none() { self.ed.insert_node(i, j, k, q); self.node_sel = Some((i, j, k + 1)); } }
                } else if resp.clicked() {
                    match self.node_under(m) {
                        Some(n) => self.node_sel = Some(n),
                        None => { self.node_sel = None; match self.ed.hit(m, self.near_px()) { Some(i) => self.ed.select(i, shift), None => if !shift { self.ed.sel.clear() } } }
                    }
                }
                true
            }
            Tool::Warp | Tool::Deform => {
                let n = if self.tool == Tool::Warp { 2 } else { 4 };
                if self.bend.as_ref().is_none_or(|b| b.0 != n) {
                    let Some(b) = self.ed.bounds().filter(|_| !self.ed.sel.is_empty()) else { if resp.clicked() { self.message = Some("Select the shapes to bend first.".into()); } return true };
                    let orig: Vec<(usize, Obj)> = self.ed.sel.iter().map(|&i| (i, self.ed.doc.objs[i].clone())).filter(|(_, o)| !matches!(o.kind, Kind::Image { .. })).collect();
                    if orig.is_empty() { return true; }
                    self.ed.keep();
                    self.bend = Some((n, b, shapeops::grid_handles(b, n), orig, None));
                }
                let near = self.near_px();
                if resp.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(bs) = &mut self.bend { bs.4 = bs.2.iter().position(|h| (h.0 - start.0).hypot(h.1 - start.1) < near); }
                }
                if resp.dragged_by(egui::PointerButton::Primary) {
                    if let Some((n, b, h, orig, Some(k))) = self.bend.clone() {
                        let mut h = h; h[k] = m;
                        if n == 2 { let c = [h[0], h[1], h[3], h[2]]; self.ed.bend(&orig, &|p| shapeops::warp4(p, b, &c)); }
                        else { let c: [Pt; 16] = std::array::from_fn(|i| h[i]); self.ed.bend(&orig, &|p| shapeops::deform16(p, b, &c)); }
                        if let Some(bs) = &mut self.bend { bs.2 = h; }
                    }
                }
                if resp.drag_stopped() { if let Some(bs) = &mut self.bend { bs.4 = None; } }
                true
            }
            Tool::PositionLaser => {
                if resp.clicked() {
                    if self.laser.is_none() { self.message = Some("Connect the laser first.".into()); }
                    else { let s = self.snap(); if self.idle(&s) { self.head_to(m, &s); } else { self.message = Some("The laser is busy; wait for it to finish.".into()); } }
                }
                true
            }
            Tool::Tangent => {
                if resp.clicked() {
                    let near = self.near_px();
                    if let Some(&(c, r)) = self.tangents.iter().min_by(|a, b| ((shapeops::geom_d(a.0, m) - a.1).abs()).total_cmp(&(shapeops::geom_d(b.0, m) - b.1).abs())).filter(|(c, r)| (shapeops::geom_d(*c, m) - r).abs() < near * 2.0) {
                        self.ed.add(Obj { kind: Kind::Ellipse { rx: r, ry: r }, at: [1.0, 0.0, 0.0, 1.0, c.0, c.1], layer: self.layer, group: None, locked: false, opts: Default::default() });
                        if !shift { self.tangents.clear(); self.tool = Tool::Select; } else { self.tangents.retain(|t| t.0 != c || t.1 != r); }
                    }
                }
                true
            }
            Tool::Trim => {
                if resp.clicked() && !self.ed.trim_at(m, self.near_px()) { self.message = Some("Click a line between two places where other lines cross it.".into()); }
                true
            }
            Tool::Tabs => {
                if resp.clicked() && !self.ed.tab_at(m, self.near_px(), self.tab_size) { self.message = Some("Click right on a line to put a tab there.".into()); }
                true
            }
            Tool::Notch => {
                if resp.clicked() && !self.ed.notch_at(m, self.near_px(), self.tray.notch) { self.message = Some("Click right on a pocket's closed outline to add a finger notch there.".into()); }
                true
            }
            // Measure: drag, or click two points. A line that starts on a picture is kept on that picture.
            Tool::Measure => {
                let left = egui::PointerButton::Primary;
                if resp.drag_started_by(left) { self.measure_pick = None; self.measure = Some((start, m)); }
                if resp.dragged_by(left) { if let Some(x) = &mut self.measure { x.1 = m; } }
                if resp.drag_stopped_by(left) { self.finish_measure(); }
                if resp.clicked_by(left) {
                    match self.measure_pick.take() { Some(a) => { self.measure = Some((a, m)); self.finish_measure(); } None => { self.measure_pick = Some(m); self.measure = Some((m, m)); } }
                } else if let Some(a) = self.measure_pick { self.measure = Some((a, m)); }
                true
            }
            Tool::TwoPoint => {
                if resp.clicked() {
                    if self.ed.sel.is_empty() { self.message = Some("Select the shapes first, then click: the turning point, a point on the shapes, and where that point should go.".into()); return true; }
                    self.two.push(m);
                    if self.two.len() == 3 { let (a, b, c) = (self.two[0], self.two[1], self.two[2]); self.ed.two_point(a, b, c, !shift); self.two.clear(); }
                }
                true
            }
            _ => false,
        }
    }

    /// Node squares, measure line and two-point marks.
    pub(super) fn canvas_tools_draw(&self, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2) {
        let orange = icons::ACCENT;
        match self.tool {
            Tool::Nodes => for &i in &self.ed.sel {
                if matches!(self.ed.doc.objs[i].kind, Kind::Image { .. }) { continue; }
                for (j, l) in self.ed.doc.objs[i].outlines().iter().enumerate() {
                    for (k, q) in l.pts.iter().enumerate() {
                        let r = Rect::from_center_size(to(*q), Vec2::splat(7.0));
                        if self.node_sel == Some((i, j, k)) { pa.rect_filled(r, CornerRadius::ZERO, orange); } else { pa.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle); }
                    }
                }
            },
            Tool::Tangent => for (c, r) in &self.tangents {
                let pts: Vec<Pos2> = (0..96).map(|k| { let t = k as f64 / 96.0 * std::f64::consts::TAU; to((c.0 + r * t.cos(), c.1 + r * t.sin())) }).collect();
                pa.add(egui::Shape::closed_line(pts, Stroke::new(1.5, Color32::from_rgb(255, 120, 120))));
            },
            Tool::Measure => if let Some((a, b)) = self.measure {
                pa.line_segment([to(a), to(b)], Stroke::new(1.5, orange));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                pa.text(to(b) + Vec2::new(10.0, -10.0), Align2::LEFT_BOTTOM, format!("{}  {:.1}°\nacross {}  up {}", units::len_text(dx.hypot(dy)), dy.atan2(dx).to_degrees(), units::len_text(dx), units::len_text(dy)), FontId::proportional(13.0), Color32::WHITE);
            },
            Tool::TwoPoint => {
                for (n, p) in self.two.iter().enumerate() { pa.circle_stroke(to(*p), 5.0, Stroke::new(2.0, orange)); pa.text(to(*p) + Vec2::new(8.0, -8.0), Align2::LEFT_BOTTOM, ["turn point", "from"][n.min(1)], FontId::proportional(12.0), Color32::WHITE); }
                if let Some(a) = self.two.first() { pa.line_segment([to(*a), to(self.mouse)], Stroke::new(1.0, orange)); }
            }
            _ => {}
        }
    }

    /// Generate Path from Cut: the lines the laser really burns for the selection (or everything), made from the
    /// checked job itself, as new shapes on the current layer.
    pub(super) fn path_from_cut(&mut self, s: &Snap) {
        let m = self.machine(s).unwrap_or_else(Machine::phecda_10w);
        let shapes = self.ed.shapes(!self.ed.sel.is_empty());
        match make(&shapes, &self.ed.doc.layers, &m, &Options::default()) {
            Err(e) => self.message = Some(explain(&e)),
            Ok(j) => {
                let paths = burn_lines(&j.gcode());
                if paths.is_empty() { self.message = Some("That job burns nothing.\n\nHow to fix it: put shapes on a layer that has Output on, then try again.".into()); return; }
                let n = paths.len();
                self.ed.add(Obj { kind: Kind::Multi { paths }, at: crate::doc::ID, layer: self.layer, group: None, locked: false, opts: Default::default() });
                self.message = Some(format!("Made {n} line(s) from the job's laser path."));
            }
        }
    }

    /// Delete, B (break) and C (close) while editing nodes. Returns true when a key was used.
    pub(super) fn node_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.tool != Tool::Nodes { return false; }
        let Some((i, j, k)) = self.node_sel else { return false };
        if i >= self.ed.doc.objs.len() { self.node_sel = None; return false; }
        let key = |k: Key| ctx.input(|x| x.key_pressed(k) && !x.modifiers.command);
        if key(Key::Delete) || key(Key::Backspace) || key(Key::D) { if self.ed.delete_node(i, j, k) { self.node_sel = None; } return true; }
        if key(Key::B) { self.ed.break_node(i, j, k); self.node_sel = None; return true; }
        if key(Key::C) { self.ed.close_line(i, j); return true; }
        false
    }
}

/// The burning moves of a job (laser on, power above zero) as lines. Travel moves are left out.
pub fn burn_lines(g: &str) -> Vec<(Vec<Pt>, bool)> {
    let (mut x, mut y, mut s, mut on, mut g1) = (0.0f64, 0.0f64, 0.0f64, false, false);
    let mut out: Vec<(Vec<Pt>, bool)> = vec![];
    let mut cur: Vec<Pt> = vec![];
    for line in g.lines() {
        let line = line.split(['(', ';']).next().unwrap_or("").trim().to_ascii_uppercase();
        if line.is_empty() || line.starts_with('$') { continue; }
        let (mut nx, mut ny) = (x, y);
        let mut moved = false;
        let mut words = line.split_whitespace().flat_map(|w| { let mut v = vec![]; let mut start = 0; for (i, ch) in w.char_indices().skip(1) { if ch.is_ascii_alphabetic() { v.push(&w[start..i]); start = i; } } v.push(&w[start..]); v });
        while let Some(w) = words.next() {
            let (k, v) = w.split_at(1);
            let num: f64 = v.parse().unwrap_or(f64::NAN);
            match k {
                "G" if num == 0.0 => g1 = false,
                "G" if num == 1.0 => g1 = true,
                "M" if num == 3.0 || num == 4.0 => on = true,
                "M" if num == 5.0 => on = false,
                "S" if num.is_finite() => s = num,
                "X" if num.is_finite() => { nx = num; moved = true; }
                "Y" if num.is_finite() => { ny = num; moved = true; }
                _ => {}
            }
        }
        if moved {
            if g1 && on && s > 0.0 { if cur.is_empty() { cur.push((x, y)); } cur.push((nx, ny)); }
            else if cur.len() > 1 { out.push((std::mem::take(&mut cur), false)); } else { cur.clear(); }
            x = nx; y = ny;
        }
    }
    if cur.len() > 1 { out.push((cur, false)); }
    out
}
