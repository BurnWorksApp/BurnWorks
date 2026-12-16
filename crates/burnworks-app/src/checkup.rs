//! Import Check-up: looks over shapes that came in from a file (or the whole drawing) for the problems that waste
//! material on a laser — lines burned twice, outlines broken into pieces, shapes that nearly close but do not,
//! specks, far too many points, a size that cannot be right, and fonts this PC does not have — and offers a fix for
//! each. Fixes only ever change the shapes being checked (those at index `from` and after), so earlier shapes keep
//! their places.

use super::*;
use crate::sketch;

/// How close two line ends must be to count as touching (mm).
pub const TOUCH: f64 = 0.05;
/// Open shapes whose ends are at most this far apart are offered for closing (mm).
pub const NEAR: f64 = 0.5;
/// Shapes smaller than this each way are specks (mm).
pub const SPECK: f64 = 0.3;
/// Two lines closer than this, running the same way, burn the same groove (mm).
pub const SAME: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub enum Issue {
    /// Lines that meet end to end but are separate pieces (`before` pieces would become `after`).
    Pieces { before: usize, after: usize },
    /// Open shapes whose two ends are close (largest gap in mm).
    Gaps { n: usize, worst: f64 },
    /// Lines burned twice: `whole` shapes repeat another completely; `parts` shapes share part of their line.
    Twice { whole: usize, parts: usize, len: f64 },
    /// Tiny shapes (specks).
    Specks { n: usize },
    /// Far more points than needed: `pts` now, `fewer` after tidying.
    Dense { pts: usize, fewer: usize },
    /// Open shapes on a Fill layer (they cannot be filled).
    OpenFill { n: usize },
    /// Bigger than the bed.
    TooBig { w: f64, h: f64, bw: f64, bh: f64 },
    /// Smaller than any real design.
    TooSmall { w: f64, h: f64 },
    /// Fonts named in the file that this PC does not have.
    Fonts { missing: Vec<String> },
    /// Something in the file that was not brought in (with how to fix it).
    Note(String),
}

impl Issue {
    /// What was found, and why it matters on a laser.
    pub fn text(&self) -> String {
        match self {
            Issue::Pieces { before, after } => format!("{before} line pieces meet end to end; they make {after} line(s). Separate pieces make the laser stop and start at every join, which can leave dots and burn marks.\n\nFix: join them."),
            Issue::Gaps { n, worst } => format!("{n} shape(s) almost close: their ends are up to {} mm apart. They will not cut out cleanly, and cannot be filled.\n\nFix: close them.", sketch::num(*worst)),
            Issue::Twice { whole, parts, len } => format!("{} mm of line would be burned twice: {whole} shape(s) are exact copies of another, and {parts} share part of their line with another (as boxes drawn side by side do). Burning a line twice widens the cut and chars the edge.\n\nFix: remove the second copy of each line.", sketch::num(len.round())),
            Issue::Specks { n } => format!("{n} speck(s) smaller than {SPECK} mm. They are usually stray dots left in the drawing; each one is still a laser stop.\n\nFix: delete them."),
            Issue::Dense { pts, fewer } => format!("The lines have {pts} points, but {fewer} draw the same shape to within 0.01 mm. Extra points make the job slower and the controller work harder.\n\nFix: remove the extra points."),
            Issue::OpenFill { n } => format!("{n} open shape(s) are on a Fill layer. Only closed shapes can be filled, so these will not burn.\n\nHow to fix it: close them (fixes above, or Edit > Close Path), or move them to a Line layer."),
            Issue::TooBig { w, h, bw, bh } => format!("The drawing is {} × {} mm, bigger than the bed ({} × {} mm). If that is not the size you expected, the file's units were probably read wrongly.\n\nFix: fit it on the bed, use a size button below, or keep the size and split it onto several plates.", sketch::num(w.round()), sketch::num(h.round()), sketch::num(*bw), sketch::num(*bh)),
            Issue::TooSmall { w, h } => format!("The drawing is only {} × {} mm. This usually means it was drawn in inches but read as millimetres.\n\nFix: make it 25.4 times bigger, or use a size button below.", sketch::num(*w), sketch::num(*h)),
            Issue::Note(n) => n.clone(),
            Issue::Fonts { missing } => format!("The file has text in font(s) this PC does not have: {}. A different font was used instead, so the text may look wrong.\n\nHow to fix it: in the drawing program, convert the text to paths (outlines) before saving, or install the font and import again.", missing.join(", ")),
        }
    }
    /// The fix button's label (None: nothing to click).
    pub fn fix(&self) -> Option<&'static str> {
        Some(match self {
            Issue::Pieces { .. } => "Join pieces",
            Issue::Gaps { .. } => "Close gaps",
            Issue::Twice { .. } => "Remove double lines",
            Issue::Specks { .. } => "Delete specks",
            Issue::Dense { .. } => "Remove extra points",
            Issue::TooBig { .. } => "Fit on the bed",
            Issue::TooSmall { .. } => "Make 25.4× bigger",
            Issue::OpenFill { .. } | Issue::Fonts { .. } | Issue::Note(_) => return None,
        })
    }
}

fn dist(a: Pt, b: Pt) -> f64 { (a.0 - b.0).hypot(a.1 - b.1) }

/// The open lines of the checked shapes that are plain lines (not rectangles, text and so on, which are always
/// closed).
fn open_lines(ed: &Editor, from: usize) -> Vec<(usize, Vec<Pt>)> {
    (from..ed.doc.objs.len()).filter(|&i| matches!(ed.doc.objs[i].kind, Kind::Path { .. } | Kind::Multi { .. }) && !ed.doc.objs[i].locked)
        .flat_map(|i| ed.doc.objs[i].outlines().into_iter().filter(|p| !p.closed && p.pts.len() > 1).map(move |p| (i, p.pts))).collect()
}

/// Every segment of every shape, by shape, on the bed.
fn segments(o: &Obj) -> Vec<(Pt, Pt)> {
    o.outlines().into_iter().flat_map(|p| {
        let n = p.pts.len();
        let m = if p.closed && n > 2 { n } else { n.saturating_sub(1) };
        (0..m).map(move |k| (p.pts[k], p.pts[(k + 1) % n])).collect::<Vec<_>>()
    }).filter(|(a, b)| dist(*a, *b) > 1e-9).collect()
}

/// What Remove double lines would do: for each checked shape that repeats earlier lines, None to remove it whole,
/// or Some(the lines it keeps). Also the total length burned twice. Only shapes on Line layers lose part of their
/// line (a filled shape needs its whole outline); a shape repeated completely goes whatever its layer.
pub fn double_lines(ed: &Editor, from: usize) -> (Vec<(usize, Option<Vec<(Vec<Pt>, bool)>>)>, f64) {
    const CELL: f64 = 5.0;
    let objs = &ed.doc.objs;
    let mut grid: std::collections::HashMap<(i64, i64), Vec<(Pt, Pt)>> = std::collections::HashMap::new();
    let cells = |a: Pt, b: Pt| {
        let (x0, x1) = (((a.0.min(b.0) - SAME) / CELL).floor() as i64, ((a.0.max(b.0) + SAME) / CELL).floor() as i64);
        let (y0, y1) = (((a.1.min(b.1) - SAME) / CELL).floor() as i64, ((a.1.max(b.1) + SAME) / CELL).floor() as i64);
        let mut v = vec![];
        if (x1 - x0 + 1) * (y1 - y0 + 1) > 40_000 { return v; }
        for x in x0..=x1 { for y in y0..=y1 { v.push((x, y)); } }
        v
    };
    let mut plan = vec![];
    let mut twice = 0.0;
    for (i, o) in objs.iter().enumerate() {
        if matches!(o.kind, Kind::Image { .. }) { continue; }
        let segs = segments(o);
        if i >= from && !o.locked && !segs.is_empty() {
            // How much of each segment earlier shapes already burn, as covered stretches along it (0..1).
            let mut kept: Vec<Vec<(f64, f64)>> = vec![];
            let mut covered_len = 0.0;
            let mut total = 0.0;
            for &(a, b) in &segs {
                let l = dist(a, b);
                total += l;
                let (ux, uy) = ((b.0 - a.0) / l, (b.1 - a.1) / l);
                let mut cover: Vec<(f64, f64)> = vec![];
                let mut seen = std::collections::HashSet::new();
                for c in cells(a, b) {
                    let Some(v) = grid.get(&c) else { continue };
                    for &(p, q) in v {
                        if !seen.insert(((p.0 * 1e6) as i64, (p.1 * 1e6) as i64, (q.0 * 1e6) as i64, (q.1 * 1e6) as i64)) { continue; }
                        // On the same line: both ends within SAME of this segment's line.
                        let off = |r: Pt| ((r.0 - a.0) * uy - (r.1 - a.1) * ux).abs();
                        if off(p) > SAME || off(q) > SAME { continue; }
                        let t = |r: Pt| ((r.0 - a.0) * ux + (r.1 - a.1) * uy) / l;
                        let (t0, t1) = (t(p).min(t(q)).max(0.0), t(p).max(t(q)).min(1.0));
                        if t1 > t0 { cover.push((t0, t1)); }
                    }
                }
                cover.sort_by(|x, y| x.0.total_cmp(&y.0));
                let mut merged: Vec<(f64, f64)> = vec![];
                for c in cover { match merged.last_mut() { Some(m) if c.0 <= m.1 + SAME / l => m.1 = m.1.max(c.1), _ => merged.push(c) } }
                // The stretches not yet burned.
                let mut free = vec![];
                let mut at = 0.0;
                for (s, e) in &merged { if *s > at { free.push((at, *s)); } at = at.max(*e); covered_len += (e - s) * l; }
                if at < 1.0 { free.push((at, 1.0)); }
                free.retain(|(s, e)| (e - s) * l > SAME);
                kept.push(free);
            }
            if covered_len > SAME * 2.0 {
                let whole = covered_len >= total - SAME * 4.0;
                let line_layer = ed.doc.layers.get(o.layer).is_none_or(|l| l.mode == Mode::Line);
                if whole { plan.push((i, None)); twice += covered_len; }
                else if line_layer {
                    let mut lines: Vec<(Vec<Pt>, bool)> = vec![];
                    for (k, &(a, b)) in segs.iter().enumerate() {
                        for &(s, e) in &kept[k] {
                            let p = (a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s);
                            let q = (a.0 + (b.0 - a.0) * e, a.1 + (b.1 - a.1) * e);
                            match lines.last_mut() { Some(l) if dist(*l.0.last().unwrap(), p) < 1e-9 => l.0.push(q), _ => lines.push((vec![p, q], false)) }
                        }
                    }
                    // A line that runs all the way round joins back up at its start.
                    if lines.len() > 1 && dist(lines[0].0[0], *lines.last().unwrap().0.last().unwrap()) < 1e-9 { let last = lines.pop().unwrap(); let mut f = last.0; f.extend(lines[0].0.iter().skip(1)); lines[0].0 = f; }
                    plan.push((i, Some(lines)));
                    twice += covered_len;
                }
            }
        }
        for &(a, b) in &segs { for c in cells(a, b) { grid.entry(c).or_default().push((a, b)); } }
    }
    (plan, twice)
}

/// Finds the problems in shapes `from` onwards. `bed` is the bed size; `fonts` the missing fonts found when the
/// file was read.
pub fn check(ed: &Editor, from: usize, bed: (f64, f64), fonts: &[String]) -> Vec<Issue> {
    let mut v = vec![];
    let objs = &ed.doc.objs;
    if from >= objs.len() { return v; }
    let open = open_lines(ed, from);
    let lines: Vec<(Vec<Pt>, bool)> = open.iter().map(|(_, p)| (p.clone(), false)).collect();
    if lines.len() > 1 && lines.len() <= 20_000 {
        let joined = shapeops::join_lines(lines.clone(), TOUCH);
        if joined.len() < lines.len() { v.push(Issue::Pieces { before: lines.len(), after: joined.len() }); }
    }
    let gaps: Vec<f64> = open.iter().map(|(_, p)| dist(p[0], *p.last().unwrap())).filter(|g| *g <= NEAR && p_ok(*g)).collect();
    if !gaps.is_empty() { v.push(Issue::Gaps { n: gaps.len(), worst: gaps.iter().cloned().fold(0.0, f64::max) }); }
    let (plan, len) = double_lines(ed, from);
    if !plan.is_empty() {
        let whole = plan.iter().filter(|p| p.1.is_none()).count();
        v.push(Issue::Twice { whole, parts: plan.len() - whole, len });
    }
    let specks = (from..objs.len()).filter(|&i| speck(&objs[i])).count();
    if specks > 0 { v.push(Issue::Specks { n: specks }); }
    let (pts, fewer) = (from..objs.len()).filter(|&i| matches!(objs[i].kind, Kind::Path { .. } | Kind::Multi { .. }) && !objs[i].locked)
        .flat_map(|i| objs[i].outlines()).fold((0, 0), |(a, b), p| (a + p.pts.len(), b + shapeops::tidy(&p.pts, p.closed, 0.01).len()));
    if pts > 2000 && fewer * 4 < pts * 3 { v.push(Issue::Dense { pts, fewer }); }
    let open_fill = open.iter().filter(|(i, _)| ed.doc.layers.get(objs[*i].layer).is_some_and(|l| matches!(l.mode, Mode::Fill | Mode::OffsetFill))).count();
    if open_fill > 0 { v.push(Issue::OpenFill { n: open_fill }); }
    if let Some(b) = bounds(ed, from) {
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        if w > bed.0 + 0.01 || h > bed.1 + 0.01 { v.push(Issue::TooBig { w, h, bw: bed.0, bh: bed.1 }); }
        else if w.max(h) < 3.0 && w.max(h) * 25.4 <= bed.0.min(bed.1) && !(from..objs.len()).all(|i| speck(&objs[i])) { v.push(Issue::TooSmall { w, h }); }
    }
    if !fonts.is_empty() { v.push(Issue::Fonts { missing: fonts.to_vec() }); }
    v
}
fn p_ok(g: f64) -> bool { g.is_finite() }
fn speck(o: &Obj) -> bool { !matches!(o.kind, Kind::Image { .. }) && !o.locked && { let b = o.bounds(); (b[2] - b[0]).max(b[3] - b[1]) < SPECK } }

/// The box round shapes `from` onwards.
pub fn bounds(ed: &Editor, from: usize) -> Option<[f64; 4]> {
    let objs = &ed.doc.objs;
    (from < objs.len()).then(|| objs[from..].iter().map(|o| o.bounds()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]))
}

/// Resizes shapes `from` onwards by `k` about the middle of their box (or, with `bed`, then centres them on it).
pub fn scale(ed: &mut Editor, from: usize, k: f64, bed: Option<(f64, f64)>) {
    let Some(b) = bounds(ed, from) else { return };
    let c = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let to = bed.map_or(c, |(w, h)| (w / 2.0, h / 2.0));
    let m: Mat = [k, 0.0, 0.0, k, to.0 - k * c.0, to.1 - k * c.1];
    ed.keep();
    for o in &mut ed.doc.objs[from..] { if !o.locked { o.at = mul(&m, &o.at); } }
}

/// Applies the fix for `issue` to shapes `from` onwards. Returns what was done.
pub fn apply(ed: &mut Editor, from: usize, issue: &Issue) -> String {
    let n = ed.doc.objs.len();
    if from >= n { return "Nothing to fix.".into(); }
    let lines_from = |ed: &Editor| (from..ed.doc.objs.len()).filter(|&i| matches!(ed.doc.objs[i].kind, Kind::Path { .. } | Kind::Multi { .. })).collect::<Vec<_>>();
    match issue {
        Issue::Pieces { .. } => { ed.sel = lines_from(ed); let (b, a) = ed.auto_join(TOUCH); format!("Joined {b} line pieces into {a}.") }
        Issue::Gaps { .. } => { ed.sel = lines_from(ed); format!("Closed {} shape(s).", ed.close_within(NEAR)) }
        Issue::Twice { .. } => {
            let (plan, len) = double_lines(ed, from);
            if plan.is_empty() { return "No double lines left.".into(); }
            ed.keep();
            let mut gone = vec![];
            let mut add = vec![];
            for (i, p) in plan {
                gone.push(i);
                if let Some(lines) = p { let o = &ed.doc.objs[i]; add.push(Obj { kind: Kind::Multi { paths: lines }, at: ID, layer: o.layer, group: o.group, locked: false, opts: o.opts.clone() }); }
            }
            let mut k = 0;
            ed.doc.objs.retain(|_| { let keep = !gone.contains(&k); k += 1; keep });
            let m = ed.doc.objs.len();
            ed.doc.objs.extend(add);
            ed.sel = (m..ed.doc.objs.len()).collect();
            format!("Removed {} mm of double line.", sketch::num(len.round()))
        }
        Issue::Specks { .. } => {
            let gone: Vec<usize> = (from..n).filter(|&i| speck(&ed.doc.objs[i])).collect();
            ed.keep();
            let mut k = 0;
            ed.doc.objs.retain(|_| { let keep = !gone.contains(&k); k += 1; keep });
            ed.sel.clear();
            format!("Deleted {} speck(s).", gone.len())
        }
        Issue::Dense { .. } => { ed.sel = (from..n).filter(|&i| matches!(ed.doc.objs[i].kind, Kind::Path { .. } | Kind::Multi { .. })).collect(); format!("Removed {} extra points.", ed.optimize(0.01)) }
        Issue::TooBig { bw, bh, .. } => {
            let Some(b) = bounds(ed, from) else { return String::new() };
            let k = (bw * 0.95 / (b[2] - b[0]).max(1e-9)).min(bh * 0.95 / (b[3] - b[1]).max(1e-9));
            scale(ed, from, k, Some((*bw, *bh)));
            format!("Resized to {}% and centred on the bed.", sketch::num((k * 1000.0).round() / 10.0))
        }
        Issue::TooSmall { .. } => { scale(ed, from, 25.4, None); "Made 25.4 times bigger (inches to millimetres).".into() }
        Issue::OpenFill { .. } | Issue::Fonts { .. } | Issue::Note(_) => String::new(),
    }
}

/// Fonts named in an SVG's text that this PC does not have (generic names such as sans-serif are always there).
pub fn missing_fonts(svg: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(svg);
    if !s.contains("<text") { return vec![]; }
    let mut names: Vec<String> = vec![];
    let mut grab = |list: &str| for f in list.split(',') {
        let f = f.trim().trim_matches(|c| c == '\'' || c == '"' || c == ';').trim();
        if !f.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(f)) { names.push(f.to_string()); }
    };
    for (k, _) in s.match_indices("font-family") {
        let rest = &s[k + "font-family".len()..];
        let rest = rest.trim_start();
        if let Some(r) = rest.strip_prefix('=') {
            let r = r.trim_start();
            let q = r.chars().next().unwrap_or('"');
            if q == '"' || q == '\'' { if let Some(e) = r[1..].find(q) { grab(&r[1..1 + e].replace("&quot;", "").replace("&apos;", "")); } }
        } else if let Some(r) = rest.strip_prefix(':') {
            let e = r.find([';', '"', '}', '\n']).unwrap_or(r.len());
            grab(&r[..e].replace("&quot;", "").replace("&apos;", ""));
        }
    }
    let generic = ["serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "inherit", "initial"];
    let db = files::fonts_db();
    names.into_iter().filter(|n| !generic.iter().any(|g| g.eq_ignore_ascii_case(n)))
        .filter(|n| !db.faces().any(|f| f.families.iter().any(|(fam, _)| fam.eq_ignore_ascii_case(n)))).take(12).collect()
}

/// The check-up window's state.
pub struct Checkup {
    pub from: usize,
    pub name: String,
    pub fonts: Vec<String>,
    /// Notes from reading the file (pages, text or pictures left out).
    pub notes: Vec<String>,
    pub issues: Vec<Issue>,
    pub done: Vec<String>,
}

impl App {
    /// Starts a check of shapes `from` onwards (after an import, or the whole drawing). Opens the window only when
    /// something is found, unless `always`.
    pub(super) fn start_checkup(&mut self, from: usize, name: String, fonts: Vec<String>, notes: Vec<String>, always: bool) {
        let bed = self.bed_size();
        let mut issues = check(&self.ed, from, bed, &fonts);
        issues.extend(notes.iter().cloned().map(Issue::Note));
        if issues.is_empty() && !always { self.checkup = None; return; }
        self.checkup = Some(Checkup { from, name, fonts, notes, issues, done: vec![] });
    }
    pub(super) fn bed_size(&self) -> (f64, f64) { let s = self.snap(); self.machine(&s).map(|m| (m.width, m.height)).unwrap_or(self.bed_typed()) }

    pub(super) fn checkup_window(&mut self, ctx: &egui::Context) {
        let Some(c) = self.checkup.as_ref() else { return };
        let (from, name) = (c.from, c.name.clone());
        let issues = c.issues.clone();
        let done = c.done.clone();
        let mut open = true;
        let mut todo: Option<Issue> = None;
        let mut resize: Option<f64> = None;
        let mut again = false;
        let mut split = false;
        egui::Window::new("Import Check-up").fits(ctx, super::feel::title_id("Import Check-up")).open(&mut open).default_width(470.0).resizable(true).default_pos(ctx.content_rect().center_top() + Vec2::new(-235.0, 110.0)).show(ctx, |ui| {
            ui.label(RichText::new(&name).strong());
            if let Some(b) = bounds(&self.ed, from) { ui.label(format!("Size: {} × {} mm.", sketch::num(((b[2] - b[0]) * 100.0).round() / 100.0), sketch::num(((b[3] - b[1]) * 100.0).round() / 100.0))); }
            ui.separator();
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                if issues.is_empty() { ui.label(RichText::new("No problems found.").color(Color32::from_rgb(120, 200, 120))); }
                for is in &issues {
                    ui.group(|ui| {
                        ui.set_width(ui.available_width());
                        ui.label(is.text());
                        ui.horizontal_wrapped(|ui| {
                            if let Some(f) = is.fix() { if ui.button(f).clicked() { todo = Some(is.clone()); } }
                            if matches!(is, Issue::TooBig { .. }) && ui.button("Split onto Plates...").on_hover_text("Keep this size and cut it into pieces that each fit the bed, with joints and alignment pins.").clicked() { split = true; }
                        });
                    });
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Size looks wrong?");
                for (k, t, tip) in [(25.4, "×25.4", "It was drawn in inches but read as millimetres."), (1.0 / 25.4, "÷25.4", "It was drawn in millimetres but read as inches."), (96.0 / 72.0, "×1.333", "It was saved at 72 dots per inch (older Illustrator) but read at 96."), (0.75, "×0.75", "It was saved at 96 dots per inch but read at 72.")] {
                    if ui.button(t).on_hover_text(tip).clicked() { resize = Some(k); }
                }
            });
            for d in &done { ui.weak(format!("Done: {d}")); }
            ui.horizontal(|ui| {
                if ui.button("Check again").clicked() { again = true; }
                ui.checkbox(&mut self.prefs.checkup_after_import, "Check every import").on_hover_text("Open this check-up after each import when something looks wrong. Tools > Import Check-up checks the whole drawing at any time.");
            });
        });
        let mut note = None;
        if let Some(is) = todo { note = Some(apply(&mut self.ed, from, &is)); again = true; }
        if let Some(k) = resize { scale(&mut self.ed, from, k, None); note = Some(format!("Resized by {}.", sketch::num((k * 10000.0).round() / 10000.0))); again = true; }
        if split { self.checkup = None; self.open_split(); return; }
        if !open { self.checkup = None; return; }
        if again {
            let bed = self.bed_size();
            if let Some(c) = self.checkup.as_mut() {
                c.issues = check(&self.ed, from, bed, &c.fonts);
                c.issues.extend(c.notes.iter().cloned().map(Issue::Note));
                if let Some(n) = note { if !n.is_empty() { c.done.push(n); } }
            }
        }
    }
}
