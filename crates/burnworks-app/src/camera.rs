//! Camera overlay from a photo of the bed (lens correction, 4-point alignment, overlay under the design),
//! and Print and Cut (line the job up with two printed target marks).

use super::*;

/// A photo of the bed and how it lines up with the bed.
#[derive(Default)]
pub struct Cam {
    /// The photo, grey, top row first.
    pub img: Option<(usize, usize, std::sync::Arc<Vec<u8>>)>,
    /// Lens correction: positive straightens barrel (bulging) pictures.
    pub k1: f64,
    /// Where the four alignment marks are in the corrected photo (pixels), and where they are on the bed (mm).
    pub px: Vec<Pt>,
    pub bed: [Pt; 4],
    /// The photo straightened onto the bed: grey, top row first, and its size in pixels and mm per pixel.
    pub overlay: Option<(usize, usize, f64, std::sync::Arc<Vec<u8>>)>,
    pub show: bool,
    pub opacity: f32,
    pub win: bool,
}

/// Raw photo position for a point in the corrected photo (simple radial lens model).
pub fn distort(p: Pt, w: usize, h: usize, k1: f64) -> Pt {
    let c = (w as f64 / 2.0, h as f64 / 2.0);
    let n = c.0.hypot(c.1).max(1.0);
    let (dx, dy) = ((p.0 - c.0) / n, (p.1 - c.1) / n);
    let f = 1.0 - k1 * (dx * dx + dy * dy);
    (c.0 + dx * n * f, c.1 + dy * n * f)
}

/// Bilinear sample of a grey picture; white outside.
fn sample(px: &[u8], w: usize, h: usize, p: Pt) -> u8 {
    let (x, y) = (p.0 - 0.5, p.1 - 0.5);
    if !(x >= 0.0 && y >= 0.0 && x <= (w - 1) as f64 && y <= (h - 1) as f64) { return 255; }
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f64, y - y0 as f64);
    let g = |x: usize, y: usize| px[y * w + x] as f64;
    ((g(x0, y0) * (1.0 - fx) + g(x1, y0) * fx) * (1.0 - fy) + (g(x0, y1) * (1.0 - fx) + g(x1, y1) * fx) * fy).round() as u8
}

/// The photo with lens correction applied (for showing and clicking the marks).
pub fn corrected(w: usize, h: usize, px: &[u8], k1: f64) -> Vec<u8> {
    (0..w * h).map(|i| sample(px, w, h, distort(((i % w) as f64 + 0.5, (i / w) as f64 + 0.5), w, h, k1))).collect()
}

/// The perspective map taking `from` points to `to` points (four pairs). None if three points are in a line.
pub fn homography(from: &[Pt; 4], to: &[Pt; 4]) -> Option<[f64; 9]> {
    let mut a = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let ((x, y), (u, v)) = (from[i], to[i]);
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for c in 0..8 {
        let p = (c..8).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[p][c].abs() < 1e-12 { return None; }
        a.swap(c, p);
        for r in 0..8 { if r != c { let f = a[r][c] / a[c][c]; for k in c..9 { a[r][k] -= f * a[c][k]; } } }
    }
    let s: Vec<f64> = (0..8).map(|i| a[i][8] / a[i][i]).collect();
    Some([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], 1.0])
}
pub fn apply_h(h: &[f64; 9], p: Pt) -> Pt { let w = h[6] * p.0 + h[7] * p.1 + h[8]; ((h[0] * p.0 + h[1] * p.1 + h[2]) / w, (h[3] * p.0 + h[4] * p.1 + h[5]) / w) }

/// The photo straightened onto the bed at `mm` per pixel.
pub fn straighten(c: &Cam, bed: (f64, f64), mm: f64) -> Option<(usize, usize, f64, std::sync::Arc<Vec<u8>>)> {
    let (w, h, px) = c.img.clone()?;
    if c.px.len() != 4 { return None; }
    let hm = homography(&c.bed, &[c.px[0], c.px[1], c.px[2], c.px[3]])?;
    let (ow, oh) = ((bed.0 / mm).ceil() as usize, (bed.1 / mm).ceil() as usize);
    if ow * oh > 16_000_000 || ow == 0 || oh == 0 { return None; }
    let out: Vec<u8> = (0..ow * oh).map(|i| { let (x, y) = ((i % ow) as f64 + 0.5, (i / ow) as f64 + 0.5); let b = (x * mm, bed.1 - y * mm); sample(&px, w, h, distort(apply_h(&hm, b), w, h, c.k1)) }).collect();
    Some((ow, oh, mm, std::sync::Arc::new(out)))
}

/// Print and Cut: the move (turn, size, shift) taking design targets onto where the laser found them.
pub fn pc_matrix(d: [Pt; 2], l: [Pt; 2], scale: bool) -> Option<Mat> {
    let (dv, lv) = ((d[1].0 - d[0].0, d[1].1 - d[0].1), (l[1].0 - l[0].0, l[1].1 - l[0].1));
    let (dl, ll) = (dv.0.hypot(dv.1), lv.0.hypot(lv.1));
    if dl < 1e-6 || ll < 1e-6 { return None; }
    let a = lv.1.atan2(lv.0) - dv.1.atan2(dv.0);
    let k = if scale { ll / dl } else { 1.0 };
    let (c, s) = (k * a.cos(), k * a.sin());
    Some([c, s, -s, c, l[0].0 - (c * d[0].0 - s * d[0].1), l[0].1 - (s * d[0].0 + c * d[0].1)])
}

/// Everything a job is made from, on its own, so the job can be made away from the window's thread.
pub(super) struct JobPlan { objs: Vec<Obj>, layers: Vec<Layer>, subs: Vec<(usize, Layer)>, mirror: bool, targets: Option<Mat> }

impl JobPlan {
    /// The job's shapes and layers, ready for the job maker.
    pub(super) fn make(&self) -> (Vec<Shape>, Vec<Layer>) { self.with_subs(self.shapes(false)) }
    /// Whether anything is on a layer (or sub-layer) that burns.
    pub(super) fn burns(&self) -> bool { let (shapes, layers) = self.with_subs(self.shapes(true)); shapes.iter().any(|q| layers.get(q.layer).is_some_and(|l| l.output)) }

    /// The shapes for a job, moved onto the printed targets when Print and Cut alignment is on. `boxes`: pictures only
    /// as the box they lie in.
    pub(super) fn shapes(&self, boxes: bool) -> Vec<Shape> {
        let mut v: Vec<Shape> = self.objs.iter().map(|o| o.job_shape(&self.layers, boxes)).collect();
        // Rotary Setup > Mirror Output: flip the job up-down round its middle, for a rotary that turns the other way.
        if self.mirror {
            let mut b = [f64::MAX, f64::MIN];
            for s in &v { match &s.body { Body::Paths(p) => for q in p.iter().flat_map(|p| &p.pts) { b = [b[0].min(q.1), b[1].max(q.1)]; }, Body::Image(r) => b = [b[0].min(r.y), b[1].max(r.y + r.h_mm)] } }
            let m = b[0] + b[1];
            for s in v.iter_mut() { match &mut s.body {
                Body::Paths(p) => for path in p.iter_mut() { for q in path.pts.iter_mut() { q.1 = m - q.1; } },
                Body::Image(r) => { r.y = m - r.y - r.h_mm; let w = r.w; let rows: Vec<Vec<u8>> = r.val.chunks(w).map(|c| c.to_vec()).rev().collect(); r.val = rows.concat(); }
            } }
        }
        let Some(m) = &self.targets else { return v };
        for s in v.iter_mut() {
            match &mut s.body {
                Body::Paths(p) => for path in p.iter_mut() { for q in path.pts.iter_mut() { *q = ap(m, *q); } },
                Body::Image(r) => { r.x += m[4]; r.y += m[5]; }
            }
        }
        v
    }
    /// The layers for a job, with each sub-layer added as a layer of its own that burns the same shapes as its
    /// parent, after it. Pictures only go to picture sub-layers, and outlines only to the other kinds.
    ///
    /// Shapes with their own Cut Order Priority or Power Scale (Shape Properties) go on a copy of their layer at
    /// that share of its power (never more), burned in priority order within their layer's turn (lower first;
    /// ordinary shapes count as 0). Every copy is an ordinary layer to the job checker.
    pub(super) fn with_subs(&self, mut shapes: Vec<Shape>) -> (Vec<Shape>, Vec<Layer>) {
        let mut layers = self.layers.clone();
        // For each layer: (its parent layer, shape priority, 0 = main / 1 = sub-layer), for the burn order.
        let mut origin: Vec<(usize, i32, u8)> = (0..layers.len()).map(|i| (i, 0, 0)).collect();
        let opts: Vec<&ShapeOpts> = self.objs.iter().map(|o| &o.opts).collect();
        if opts.len() == shapes.len() {
            let mut made: Vec<((usize, i32, u64), usize)> = vec![];
            for (s, o) in shapes.iter_mut().zip(opts) {
                if o.is_default() || !o.valid() || s.layer >= self.layers.len() { continue; }
                let key = (s.layer, o.priority, o.power_scale.to_bits());
                let k = match made.iter().find(|m| m.0 == key) {
                    Some(m) => m.1,
                    None => {
                        let p = &self.layers[s.layer];
                        let f = o.power_scale / 100.0;
                        let mut l = p.clone();
                        l.power = Power::saturating(p.power.percent() * f);
                        l.min_power = Power::saturating(p.min_power.percent() * f);
                        l.name = format!("{} (shape settings)", p.name);
                        layers.push(l);
                        origin.push((s.layer, o.priority, 0));
                        made.push((key, layers.len() - 1));
                        layers.len() - 1
                    }
                };
                s.layer = k;
            }
        }
        for (parent, l) in &self.subs {
            if !l.output || !layers.get(*parent).is_some_and(|p| p.output) { continue; }
            let k = layers.len();
            let extra: Vec<Shape> = shapes.iter().filter(|s| origin.get(s.layer).is_some_and(|o| o.0 == *parent) && (matches!(s.body, Body::Image(_)) == (l.mode == Mode::Image))).map(|s| Shape { layer: k, ..s.clone() }).collect();
            if extra.is_empty() { continue; }
            layers.push(l.clone());
            origin.push((*parent, i32::MAX, 1));
            shapes.extend(extra);
        }
        // Burn order: the layers' own order, then shape priority inside each layer's turn, then its sub-layers.
        let mut order: Vec<usize> = (0..layers.len()).collect();
        let base: Vec<(i32, usize)> = self.layers.iter().enumerate().map(|(i, l)| (l.priority, i)).collect();
        order.sort_by_key(|&k| { let (p, sp, sub) = origin[k]; (base[p], sub, sp, k) });
        for (rank, &k) in order.iter().enumerate() { layers[k].priority = rank as i32; }
        (shapes, layers)
    }
}

impl App {
    /// What a job is made from, taken from the design now. Making the shapes from it (`JobPlan::make`) can be done on
    /// another thread: a large photo takes about a second, and the window must not wait for it.
    pub(super) fn job_plan(&mut self) -> Option<JobPlan> {
        let objs: Vec<Obj> = self.ed.doc.objs.iter().enumerate().filter(|(i, o)| (!self.only_sel || self.ed.sel.contains(i)) && o.layer < BURN_LAYERS && !o.opts.hide).map(|(_, o)| o.clone()).collect();
        let mut targets = None;
        if self.pc_mode != 0 {
            let (Some(d0), Some(d1), Some(l0), Some(l1)) = (self.pc_design[0], self.pc_design[1], self.pc_laser[0], self.pc_laser[1]) else { self.message = Some("Print and Cut: both targets need a design mark and a laser position first.\n\nHow to fix it: for each target, select its mark in the design, move the laser's red dot onto the printed mark, and use Set First Target Position (Alt+1), then Set Second Target Position (Alt+2). Or use the Start Wizard (Alt+0).".into()); return None };
            let Some(m) = pc_matrix([d0, d1], [l0, l1], self.pc_mode == 1) else { self.message = Some("Print and Cut: the two targets are in the same place.\n\nHow to fix it: choose two targets far apart (opposite corners of the design work best).".into()); return None };
            let turned = m[1].abs() > 1e-6 || (m[0] - 1.0).abs() > 1e-6;
            if turned && objs.iter().any(|o| matches!(o.kind, Kind::Image { .. })) { self.message = Some("Print and Cut cannot turn or resize pictures. Use Align without scaling and line the print up squarely, or leave pictures out.".into()); return None; }
            targets = Some(m);
        }
        Some(JobPlan { objs, layers: self.ed.doc.layers.clone(), subs: self.ed.doc.subs.clone(), mirror: self.rotary > 0 && self.rot_mirror, targets })
    }
    /// Where the job's shapes lie. Pictures are only their box here (their dots take long to work out).
    pub(super) fn job_boxes(&mut self) -> Option<Vec<Shape>> { Some(self.job_plan()?.shapes(true)) }
    /// Cameras / Overlays panel and Manage Cameras.
    pub(super) fn camera_panel(&mut self, ui: &mut egui::Ui) {
        ui.label("Use a photo of the bed, taken from above, to place designs on your material.");
        ui.horizontal(|ui| {
            if ui.button("Import camera picture...").clicked() { self.browse(Do::CamPhoto, None); }
            if ui.add_enabled(self.cam.img.is_some(), egui::Button::new("Align...")).clicked() { self.cam.win = true; }
        });
        // The list: USB cameras first, then network cameras.
        let names: Vec<String> = self.cam_list.iter().map(|c| c.1.clone()).chain(self.net.cams.iter().map(|c| format!("{} (network)", c.label()))).collect();
        ui.horizontal(|ui| {
            let name = names.get(self.cam_pick).cloned().unwrap_or_else(|| "(press Find cameras)".into());
            egui::ComboBox::from_id_salt("cams").selected_text(name).width(170.0).show_ui(ui, |ui| for (k, n) in names.iter().enumerate() { ui.selectable_value(&mut self.cam_pick, k, n); });
            if ui.button("Find cameras").clicked() { self.cam_list = crate::livecam::cameras(); self.cam_pick = 0; if self.cam_list.is_empty() && self.net.cams.is_empty() { self.message = Some("No camera found.\n\nHow to fix it: plug the camera in (USB), wait a few seconds, and press Find cameras again. Any camera that works in the Windows Camera app works here. For a camera on your network, use Network cameras below.".into()); } }
        });
        ui.horizontal(|ui| {
            if self.live.is_none() {
                if ui.add_enabled(self.cam_pick < names.len(), egui::Button::new("Start live")).clicked() {
                    if let Some((i, n)) = self.cam_list.get(self.cam_pick).cloned() { self.live = Some(crate::livecam::start(i, n)); }
                    else if let Some(c) = self.net.cams.get(self.cam_pick - self.cam_list.len()).cloned() { self.live = Some(crate::netcam::start(c)); }
                }
            }
            else { ui.label(RichText::new(format!("LIVE: {}", self.live.as_ref().map(|l| l.name.clone()).unwrap_or_default())).color(Color32::LIGHT_GREEN)); if ui.button("Stop live").clicked() { self.live = None; } }
        });
        self.net.panel(ui);
        if self.cam.overlay.is_some() {
            ui.checkbox(&mut self.cam.show, "Show the photo under the design");
            crate::ui::feel::slide(ui, egui::Slider::new(&mut self.cam.opacity, 0.1..=1.0).text("Strength"));
            if ui.button("Save Background Capture...").clicked() { self.browse(Do::CamSave, None); }
        } else if self.cam.img.is_some() { ui.weak("Align the photo to see it under your design."); }
    }

    /// New pictures from the live camera: shown in Align, and straightened under the design when aligned.
    pub(super) fn poll_camera(&mut self, s: &Snap) {
        let Some(l) = &self.live else { return };
        let Ok(r) = l.rx.try_recv() else { return };
        match r {
            Ok((w, h, px)) => {
                let same = self.cam.img.as_ref().is_some_and(|i| i.0 == w && i.1 == h);
                if !same { self.cam.px.clear(); self.cam.overlay = None; }
                self.cam.img = Some((w, h, std::sync::Arc::new(px)));
                self.cam_tex = None;
                if self.cam.px.len() == 4 {
                    let bed = self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed());
                    if let Some(o) = straighten(&self.cam, bed, 0.5) { self.cam.overlay = Some(o); self.cam.show = true; self.cam_overlay_tex = None; }
                }
            }
            Err(e) if e.contains("How to fix it") => { self.live = None; self.message = Some(e); }
            Err(e) => { self.live = None; self.message = Some(format!("{e}\n\nHow to fix it: check the camera is plugged in and not in use by another program (close the Windows Camera app), then Start live again.")); }
        }
    }

    /// Lens correction and the four alignment marks.
    pub(super) fn camera_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.cam.win { return; }
        let Some((w, h, px)) = self.cam.img.clone() else { self.cam.win = false; return };
        let bed = self.machine(s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed());
        if self.cam_tex.as_ref().is_none_or(|t| t.0 != self.cam.k1) {
            let img = corrected(w, h, &px, self.cam.k1);
            let t = ctx.load_texture("camera", egui::ColorImage::from_gray([w, h], &img), Default::default());
            self.cam_tex = Some((self.cam.k1, t));
        }
        let mut open = true;
        let (mut make, mut auto, mut grid) = (false, false, false);
        egui::Window::new("Align camera picture").fits(ctx, super::feel::title_id("Align camera picture")).open(&mut open).collapsible(false).default_size([700.0, 600.0]).show(ctx, |ui| {
            crate::ui::feel::slide(ui, egui::Slider::new(&mut self.cam.k1, -0.5..=0.5).text("Lens correction (straighten lines)"));
            ui.horizontal(|ui| {
                auto = ui.button("Find lens correction from this photo").on_hover_text("Take the photo of a grid of dots (such as the lens grid below, burned on scrap) and BurnWorks sets the lens correction so the rows of dots are straight.").clicked();
                grid = ui.button("Add the lens grid to the design").on_hover_text("A grid of round dots across the bed. Burn it on light scrap (a Fill layer), leave it in place, take a photo, then press Find lens correction.").clicked();
            });
            ui.label(format!("Click the four marks in this order: bed point 1, 2, 3, 4 ({} of 4 done). Their bed positions (mm):", self.cam.px.len()));
            ui.horizontal(|ui| for (i, b) in self.cam.bed.iter_mut().enumerate() { ui.label(format!("{}", i + 1)); crate::ui::feel::num(ui, egui::DragValue::new(&mut b.0).speed(0.5)); crate::ui::feel::num(ui, egui::DragValue::new(&mut b.1).speed(0.5)); });
            ui.horizontal(|ui| { if ui.button("Use the bed corners").clicked() { self.cam.bed = [(0.0, 0.0), (bed.0, 0.0), (bed.0, bed.1), (0.0, bed.1)]; } if ui.button("Clear the clicks").clicked() { self.cam.px.clear(); } make = ui.add_enabled(self.cam.px.len() == 4, egui::Button::new("Make the overlay")).clicked(); });
            let avail = ui.available_size();
            let k = (avail.x / w as f32).min(avail.y.max(200.0) / h as f32).max(0.01);
            if let Some((_, t)) = &self.cam_tex {
                let r = ui.add(egui::Image::new((t.id(), Vec2::new(w as f32 * k, h as f32 * k))).sense(Sense::click()));
                if r.clicked() && self.cam.px.len() < 4 { if let Some(p) = r.interact_pointer_pos() { self.cam.px.push((((p.x - r.rect.left()) / k) as f64, ((p.y - r.rect.top()) / k) as f64)); } }
                for (i, p) in self.cam.px.iter().enumerate() { let q = r.rect.min + Vec2::new(p.0 as f32 * k, p.1 as f32 * k); ui.painter().circle_stroke(q, 6.0, Stroke::new(2.0, icons::ACCENT)); ui.painter().text(q + Vec2::new(8.0, -8.0), Align2::LEFT_BOTTOM, format!("{}", i + 1), FontId::proportional(14.0), icons::ACCENT); }
            }
        });
        if auto {
            self.message = Some(match crate::lenscal::calibrate(w, h, &px) {
                Ok((k, before, after, n)) => { self.cam.k1 = k; format!("Lens correction set to {k:.3}. Found {n} dots: rows were {before:.1} pixels off straight, now {after:.1}.") }
                Err(e) => e,
            });
        }
        if grid {
            let (cols, rows) = (9usize, 7usize);
            let step = (bed.0 / (cols as f64 + 1.0)).min(bed.1 / (rows as f64 + 1.0));
            let r = (step * 0.18).clamp(1.0, 6.0);
            let (x0, y0) = ((bed.0 - step * (cols - 1) as f64) / 2.0, (bed.1 - step * (rows - 1) as f64) / 2.0);
            let before = self.ed.doc.objs.len();
            self.ed.keep();
            for j in 0..rows { for i in 0..cols { self.ed.doc.objs.push(Obj { kind: Kind::Ellipse { rx: r, ry: r }, at: [1.0, 0.0, 0.0, 1.0, x0 + i as f64 * step, y0 + j as f64 * step], layer: self.layer, group: None, locked: false, opts: Default::default() }); } }
            self.ed.sel = (before..self.ed.doc.objs.len()).collect();
            self.ed.group();
            self.message = Some("Added the lens grid (9 x 7 dots) across the bed. Burn it filled on light scrap, take a photo without moving it, then press Find lens correction from this photo.".into());
        }
        if make {
            match straighten(&self.cam, bed, 0.5) { Some(o) => { self.cam.overlay = Some(o); self.cam.show = true; self.cam_overlay_tex = None; self.cam.win = false; } None => self.message = Some("Could not line the photo up (are three of the marks in a straight line?).\n\nHow to fix it: click four points that form a box, such as the four corners of the bed.".into()) }
        }
        if !open { self.cam.win = false; }
    }

    /// Draws the straightened photo under the design on the canvas.
    pub(super) fn camera_overlay(&mut self, ctx: &egui::Context, pa: &egui::Painter, to: &dyn Fn(Pt) -> Pos2, bed: (f64, f64)) {
        if !self.cam.show { return; }
        let Some((w, h, _, px)) = self.cam.overlay.clone() else { return };
        if self.cam_overlay_tex.is_none() { self.cam_overlay_tex = Some(ctx.load_texture("overlay", egui::ColorImage::from_gray([w, h], &px), Default::default())); }
        let Some(t) = &self.cam_overlay_tex else { return };
        let mut m = egui::Mesh::with_texture(t.id());
        let c = Color32::from_white_alpha((self.cam.opacity * 255.0) as u8);
        for (q, uv) in [((0.0, bed.1), (0.0, 0.0)), (bed, (1.0, 0.0)), ((bed.0, 0.0), (1.0, 1.0)), ((0.0, 0.0), (0.0, 1.0))] { m.vertices.push(egui::epaint::Vertex { pos: to(q), uv: Pos2::new(uv.0, uv.1), color: c }); }
        m.indices.extend([0, 1, 2, 0, 2, 3]);
        pa.add(egui::Shape::mesh(m));
    }

    /// Print and Cut wizard: the steps, with buttons.
    pub(super) fn pc_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.pc_win { return; }
        let mut open = true;
        let centre = self.ed.bounds().filter(|_| !self.ed.sel.is_empty()).map(|b| ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0));
        egui::Window::new("Print and Cut").fits(ctx, super::feel::title_id("Print and Cut")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("Lines the laser up with a printed sheet, using two target marks printed with your design.");
            for k in 0..2 {
                ui.separator();
                ui.label(RichText::new(format!("Target {}", k + 1)).strong());
                ui.horizontal(|ui| {
                    if ui.add_enabled(centre.is_some(), egui::Button::new("Use the selected design mark")).clicked() { self.pc_design[k] = centre; }
                    ui.label(self.pc_design[k].map(|p| format!("design X {:.2} Y {:.2}", p.0, p.1)).unwrap_or_else(|| "not set".into()));
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.laser.is_some(), egui::Button::new("Record laser position (red dot on the printed mark)")).clicked() { self.pc_laser[k] = Some((s.work[0], s.work[1])); }
                    ui.label(self.pc_laser[k].map(|p| format!("laser X {:.2} Y {:.2}", p.0, p.1)).unwrap_or_else(|| "not set".into()));
                });
            }
            ui.separator();
            ui.horizontal(|ui| for (m, n) in [(0, "Off"), (1, "Align to targets"), (2, "Align (no scaling)")] { ui.radio_value(&mut self.pc_mode, m, n); });
            if let (Some(d0), Some(d1), Some(l0), Some(l1)) = (self.pc_design[0], self.pc_design[1], self.pc_laser[0], self.pc_laser[1]) {
                if let Some(m) = pc_matrix([d0, d1], [l0, l1], true) { ui.weak(format!("Print is turned {:.2}° and sized {:.3}x compared with the design.", m[1].atan2(m[0]).to_degrees(), m[0].hypot(m[1]))); }
            }
            if ui.button("Reset Print and Cut").clicked() { self.pc_design = [None; 2]; self.pc_laser = [None; 2]; self.pc_mode = 0; }
        });
        if !open { self.pc_win = false; }
    }
}
