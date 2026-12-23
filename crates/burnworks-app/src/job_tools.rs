//! Job tools: Preview with time estimate, Optimization Settings, last position, rubber-band frame,
//! Material and Interval tests, notes, templates, and saving a processed picture.

use super::*;
use crate::jobsim::{self, Move};

/// What the Preview window shows.
pub struct Preview { pub moves: Vec<Move>, pub secs: Vec<f64>, pub stats: (f64, f64, f64), pub at: f64, pub play: bool, pub travel: bool, pub bounds: [f64; 4], pub(super) pic: Option<preview_pic::Pic> }

/// Test-only grid of squares on layers (the windows now burn their tests directly: see mattest.rs and interval.rs).
#[cfg(test)]
#[derive(Clone)]
pub struct TestGrid { pub rows: usize, pub cols: usize, pub speed: (f64, f64), pub power: (f64, f64), pub size: f64, pub gap: f64, pub fill: bool, pub interval: (f64, f64), pub labels: bool }
#[cfg(test)]
impl Default for TestGrid { fn default() -> Self { TestGrid { rows: 5, cols: 5, speed: (1000.0, 5000.0), power: (10.0, 50.0), size: 10.0, gap: 3.0, fill: true, interval: (0.05, 0.3), labels: true } } }

pub fn templates_dir() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("templates")) }
pub fn template_list() -> Vec<PathBuf> {
    if cfg!(test) { return vec![]; }
    let Some(d) = templates_dir() else { return vec![] };
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "bcraft")).collect()).unwrap_or_default();
    v.sort();
    v
}

fn label(text: String, at: Pt, h: f64, layer: usize) -> Obj {
    Obj { kind: Kind::Text { style: crate::text::TextStyle { text, height: h, align_x: 0, align_y: 1, ..Default::default() } }, at: [1.0, 0.0, 0.0, 1.0, at.0, at.1], layer, group: None, locked: false, opts: Default::default() }
}

/// A new design: a grid of squares, each on its own layer with its own speed and power (or line spacing),
/// plus labels on the last layer (lines at low power). At most 29 squares, one per layer.
#[cfg(test)]
pub fn test_grid(t: &TestGrid, interval_test: bool) -> Result<Editor, String> {
    let (rows, cols) = if interval_test { (1, t.cols) } else { (t.rows, t.cols) };
    if rows * cols == 0 || rows * cols > 29 { return Err("Use at most 29 squares (one layer each, plus one for the labels).".into()); }
    if !(t.size >= 1.0 && t.gap >= 0.0 && t.speed.0 > 0.0 && t.speed.1 > 0.0) { return Err("Check the sizes and speeds.".into()); }
    let mut e = Editor::default();
    let step = |a: f64, b: f64, i: usize, n: usize| if n <= 1 { a } else { a + (b - a) * i as f64 / (n - 1) as f64 };
    let (x0, y0) = (25.0, 15.0);
    let pitch = t.size + t.gap;
    for r in 0..rows {
        for c in 0..cols {
            let k = r * cols + c;
            let l = &mut e.doc.layers[k];
            l.mode = if t.fill || interval_test { Mode::Fill } else { Mode::Line };
            if interval_test {
                l.speed = t.speed.0; l.power = Power::saturating(t.power.0);
                l.interval = step(t.interval.0, t.interval.1, c, cols).max(0.02);
                l.name = format!("Interval {:.3} mm", l.interval);
            } else {
                l.speed = step(t.speed.0, t.speed.1, r, rows);
                l.power = Power::saturating(step(t.power.0, t.power.1, c, cols));
                l.interval = t.interval.0.max(0.02);
                l.name = format!("{:.0} mm/min {:.0}%", l.speed, l.power.percent());
            }
            l.min_power = Power::saturating(0.0).min_of(l.power);
            e.doc.objs.push(Obj { kind: Kind::Rect { w: t.size, h: t.size, r: 0.0 }, at: [1.0, 0.0, 0.0, 1.0, x0 + c as f64 * pitch + t.size / 2.0, y0 + r as f64 * pitch + t.size / 2.0], layer: k, group: None, locked: false, opts: Default::default() });
        }
    }
    if t.labels {
        let lab = 29;
        let l = &mut e.doc.layers[lab];
        l.mode = Mode::Line; l.speed = 3000.0; l.power = Power::saturating(10.0); l.name = "Labels".into();
        let h = (t.size * 0.35).clamp(2.0, 6.0);
        for c in 0..cols {
            let txt = if interval_test { format!("{:.2}", step(t.interval.0, t.interval.1, c, cols)) } else { format!("{:.0}%", step(t.power.0, t.power.1, c, cols)) };
            e.doc.objs.push(label(txt, (x0 + c as f64 * pitch, y0 + rows as f64 * pitch + h), h, lab));
        }
        if !interval_test { for r in 0..rows { e.doc.objs.push(label(format!("{:.0}", step(t.speed.0, t.speed.1, r, rows)), (2.0, y0 + r as f64 * pitch + t.size / 2.0), h * 0.8, lab)); } }
        let title = if interval_test { format!("Line spacing (mm). {:.0} mm/min, {:.0}%", t.speed.0, t.power.0) } else { "Power across, speed (mm/min) up".to_string() };
        e.doc.objs.push(label(title, (x0, y0 + rows as f64 * pitch + 3.0 * h), h, lab));
    }
    e.changed = true;
    Ok(e)
}

/// Focus Test: with a motorised Z, `n` short lines, each on its own layer at a different Z height, labelled.
/// Without one, a ramp test: one long line with marks every 10 mm, burned across material propped up at one end.
pub fn focus_test(has_z: bool, n: usize, z: (f64, f64), speed: f64, power: f64) -> Result<Editor, String> {
    if !(speed > 0.0) { return Err("Check the speed.".into()); }
    let mut e = Editor::default();
    let lab = 29;
    { let l = &mut e.doc.layers[lab]; l.mode = Mode::Line; l.speed = 3000.0; l.power = Power::saturating(10.0); l.name = "Labels".into(); }
    let line = |x0: f64, y0: f64, x1: f64, y1: f64, layer: usize| Obj { kind: Kind::Path { pts: vec![(x0, y0), (x1, y1)], closed: false }, at: crate::doc::ID, layer, group: None, locked: false, opts: Default::default() };
    if has_z {
        if n == 0 || n > 29 { return Err("Use 1 to 29 lines.".into()); }
        for k in 0..n {
            let zk = if n == 1 { z.0 } else { z.0 + (z.1 - z.0) * k as f64 / (n - 1) as f64 };
            let l = &mut e.doc.layers[k];
            l.mode = Mode::Line; l.speed = speed; l.power = Power::saturating(power); l.z_offset = zk; l.name = format!("Z {zk:+.2} mm");
            let x = 20.0 + k as f64 * 6.0;
            e.doc.objs.push(line(x, 20.0, x, 40.0, k));
            e.doc.objs.push(label(format!("{zk:+.1}"), (x - 1.0, 44.0), 2.5, lab));
        }
    } else {
        let l = &mut e.doc.layers[0];
        l.mode = Mode::Line; l.speed = speed; l.power = Power::saturating(power); l.name = "Ramp line".into();
        e.doc.objs.push(line(20.0, 30.0, 120.0, 30.0, 0));
        for k in 0..=10 { let x = 20.0 + k as f64 * 10.0; e.doc.objs.push(line(x, 24.0, x, 27.0, lab)); e.doc.objs.push(label(format!("{}", k * 10), (x - 1.5, 21.0), 2.5, lab)); }
    }
    e.changed = true;
    Ok(e)
}

#[cfg(test)]
trait MinOf { fn min_of(self, o: Power) -> Power; }
#[cfg(test)]
impl MinOf for Power { fn min_of(self, o: Power) -> Power { if self.percent() <= o.percent() { self } else { o } } }

impl App {
    /// Starts making the job for the Preview window (in the background, like Start).
    pub(super) fn open_preview(&mut self, s: &Snap) {
        let m = self.machine(s).unwrap_or_else(Machine::phecda_10w);
        let Some(plan) = self.job_plan() else { return };
        let o = self.options(s);
        let lim = self.limits(s);
        let (tx, rx) = channel();
        std::thread::spawn(move || { let (shapes, layers) = plan.make(); let _ = tx.send(make(&shapes, &layers, &m, &o).map(|j| jobsim::timed_moves(&j.gcode(), &lim))); });
        self.preview_rx = Some(rx);
        self.preview = None;
    }

    pub(super) fn preview_window(&mut self, ctx: &egui::Context) {
        if let Some(r) = &self.preview_rx {
            if let Ok(x) = r.try_recv() {
                self.preview_rx = None;
                match x {
                    Ok((moves, secs)) => {
                        // Fits what is burned (the trip from the bed's corner would make a small job tiny).
                        let round = |all: bool| moves.iter().filter(|m| all || m.burn).flat_map(|m| [m.a, m.b]).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]);
                        let mut b = round(false);
                        if b[0] > b[2] { b = round(true); }
                        if b[0] <= b[2] { let m = ((b[2] - b[0]).max(b[3] - b[1]) * 0.04).max(1.0); b = [b[0] - m, b[1] - m, b[2] + m, b[3] + m]; }
                        let (burn, travel) = jobsim::lengths(&moves);
                        let stats = (burn, travel, secs.iter().sum());
                        self.preview = Some(Preview { at: stats.2, moves, secs, stats, play: false, travel: true, bounds: b, pic: None });
                    }
                    Err(e) => self.message = Some(explain(&e)),
                }
            }
        }
        if self.preview_rx.is_some() { egui::Window::new("Preview").fits(ctx, super::feel::title_id("Preview")).collapsible(false).show(ctx, |ui| { ui.horizontal(|ui| { ui.spinner(); ui.label("Making the job..."); }); }); return; }
        let Some(p) = &mut self.preview else { return };
        let factor = self.job_learned.safe();
        let mut open = true;
        egui::Window::new("Preview").fits(ctx, super::feel::title_id("Preview")).open(&mut open).collapsible(false).default_size([640.0, 560.0]).show(ctx, |ui| {
            ui.label(format!("Estimated time {}   ·   burning {:.0} mm   ·   travel {:.0} mm", jobsim::clock(p.stats.2 * factor), p.stats.0, p.stats.1))
                .on_hover_text(if factor == 1.0 { "From the moves and speeds, and how fast your laser speeds up and slows down. After each finished job BurnWorks learns how long jobs really take on your laser." } else { "From the moves and speeds, and how fast your laser speeds up and slows down, corrected by how long your finished jobs really took." });
            ui.horizontal(|ui| {
                if ui.button(if p.play { "Pause" } else { "Play" }).clicked() { if p.at >= p.stats.2 { p.at = 0.0; } p.play = !p.play; }
                crate::ui::feel::slide(ui, egui::Slider::new(&mut p.at, 0.0..=p.stats.2.max(0.001)).show_value(false));
                ui.label(jobsim::clock(p.at));
                ui.checkbox(&mut p.travel, "Show travel moves");
            });
            if p.play { p.at = (p.at + ui.input(|i| i.stable_dt) as f64 * (p.stats.2 / 20.0).max(1.0)).min(p.stats.2); if p.at >= p.stats.2 { p.play = false; } ui.ctx().request_repaint(); }
            let (r, _) = ui.allocate_exact_size(ui.available_size().max(Vec2::new(200.0, 200.0)), Sense::hover());
            let pa = ui.painter_at(r);
            pa.rect_filled(r, CornerRadius::ZERO, Color32::from_gray(245));
            let b = p.bounds;
            if b[0] > b[2] { return; }
            let k = ((r.width() - 20.0) / (b[2] - b[0]).max(1e-6) as f32).min((r.height() - 20.0) / (b[3] - b[1]).max(1e-6) as f32);
            let to = |q: Pt| Pos2::new(r.center().x + ((q.0 - (b[0] + b[2]) / 2.0) as f32) * k, r.center().y - ((q.1 - (b[1] + b[3]) / 2.0) as f32) * k);
            if p.moves.len() > preview_pic::MANY {
                let ppp = ui.ctx().pixels_per_point();
                let size = [(r.width() * ppp).round().max(1.0) as usize, (r.height() * ppp).round().max(1.0) as usize];
                let place = preview_pic::Place { size, k: (k * ppp) as f64, mid: ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0) };
                if p.pic.as_ref().is_none_or(|q| !q.fits(&place)) { p.pic = Some(preview_pic::Pic::new(place, &p.moves)); }
                let Some(pic) = &mut p.pic else { return };
                let now = pic.go(&p.moves, &p.secs, p.at);
                pa.image(pic.texture(ui.ctx(), p.travel), r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                if let Some((i, f)) = now { let m = &p.moves[i]; pa.circle_filled(to((m.a.0 + (m.b.0 - m.a.0) * f, m.a.1 + (m.b.1 - m.a.1) * f)), 4.0, icons::ACCENT); }
                return;
            }
            let mut t = 0.0;
            // Moves that follow on from each other are drawn as one line: a photo has hundreds of thousands of them.
            let mut run: Vec<Pos2> = vec![];
            let mut burn = false;
            let line = |run: &mut Vec<Pos2>, burn: bool| {
                let st = if burn { Stroke::new(1.2, Color32::BLACK) } else { Stroke::new(0.6, Color32::from_rgb(220, 60, 60)) };
                if burn || p.travel { if let Some(v) = screen_lines::seen(run.iter().copied(), r.expand(4.0)) { pa.add(egui::Shape::line(v, st)); } }
                run.clear();
            };
            let mut head = None;
            for (m, &d) in p.moves.iter().zip(&p.secs) {
                if t >= p.at { break; }
                let frac = ((p.at - t) / d.max(1e-9)).min(1.0);
                let end = (m.a.0 + (m.b.0 - m.a.0) * frac, m.a.1 + (m.b.1 - m.a.1) * frac);
                let a = to(m.a);
                if m.burn != burn || run.last().is_some_and(|q| (*q - a).length_sq() > 1e-6) { line(&mut run, burn); }
                burn = m.burn;
                if run.is_empty() { run.push(a); }
                run.push(to(end));
                if frac < 1.0 { head = Some(to(end)); }
                t += d;
            }
            line(&mut run, burn);
            if let Some(q) = head { pa.circle_filled(q, 4.0, icons::ACCENT); }
        });
        if !open { self.preview = None; }
    }

    /// Frame (rubber band): the laser, off, follows a tight outline round the job instead of its box.
    pub(super) fn frame_rubber(&mut self, s: &Snap) {
        if self.start == 0 && self.machine(s).is_some() { self.framed = self.job_box(); }
        if self.start != 0 { self.message = Some("The rubber-band frame works with Start From: Absolute Coords.\n\nHow to fix it: use Frame for the other start points, or set Start From to Absolute Coords.".into()); return; }
        let Some(m) = self.machine(s) else { return };
        // The same shapes the job burns, where it burns them (Print and Cut, rotary mirror, Cut Selected Graphics).
        let Some(shapes) = self.job_boxes() else { return };
        let shapes: Vec<Shape> = shapes.into_iter().filter(|q| self.burns_layer(q.layer)).collect();
        let pts: Vec<Pt> = shapes.iter().flat_map(|q| match &q.body { Body::Paths(v) => v.iter().flat_map(|p| p.pts.clone()).collect::<Vec<_>>(), Body::Image(r) => vec![(r.x, r.y), (r.x + r.w_mm, r.y), (r.x + r.w_mm, r.y + r.h_mm), (r.x, r.y + r.h_mm)] }).collect();
        let hull = shapeops::rubber_band(&pts);
        if hull.len() < 3 { self.message = Some("There is nothing to frame.\n\nHow to fix it: put shapes on a layer with Output on (or select some, with Cut Selected Graphics).".into()); return; }
        if hull.iter().any(|p| p.0 < 0.0 || p.1 < 0.0 || p.0 > m.width || p.1 > m.height) { self.message = Some(format!("The frame would leave the bed (the bed is {:.1} x {:.1} mm).\n\nHow to fix it: move or shrink the design onto the bed. If your laser really moves further than that, set the real size with Bed size in the Laser panel (or Edit > Settings > Bed size).", m.width, m.height)); return; }
        self.trace_frame(hull, s);
    }

    /// Whether layer `l` burns: Output on, or one of its sub-layers has Output on.
    pub(super) fn burns_layer(&self, l: usize) -> bool {
        self.ed.doc.layers.get(l).is_some_and(|x| x.output) || self.ed.doc.subs.iter().any(|(p, sl)| *p == l && sl.output)
    }

    /// Saves the selected picture exactly as it will burn (black dots on white) as a PNG.
    pub(super) fn save_processed(&mut self, p: &FsPath) -> Result<(), String> {
        let i = self.one_picture().ok_or("No picture is selected.\n\nHow to fix it: click one picture, then try again.")?;
        let o = &self.ed.doc.objs[i];
        let l = &self.ed.doc.layers[o.layer];
        let r = o.raster(l).ok_or("That picture is too large to process at this line spacing.\n\nHow to fix it: make the picture smaller, or use a larger line spacing (Interval) on its layer.")?;
        let dots = burnworks_job::picture::render(&r.val, r.w, r.h, r.w_mm / r.w as f64, r.h_mm / r.h as f64, &l.pic);
        let mut img = vec![255u8; r.w * r.h];
        for y in 0..r.h { for x in 0..r.w { img[(r.h - 1 - y) * r.w + x] = 255 - dots[y * r.w + x]; } }
        let mut v = std::io::Cursor::new(vec![]);
        image::write_buffer_with_format(&mut v, &img, r.w as u32, r.h as u32, image::ExtendedColorType::L8, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        files::write(p, &v.into_inner())
    }
}
