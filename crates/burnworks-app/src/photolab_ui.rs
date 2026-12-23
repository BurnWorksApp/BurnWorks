//! The Photo Lab window (Tools > Photo Lab, or right-click a picture): a material preset or your own list of
//! steps, with the photo before and after, or as it will burn at the layer's line interval. Apply changes the
//! selected pictures (Undo puts them back); workflows save to a file to use again.

use super::*;
use crate::photolab::{self, BlurKind, EdgeKind, Img, MaskShape, Step, Workflow};
use std::sync::Arc;

/// Windows' Save window for a workflow file.
#[cfg(windows)]
fn save_path(name: &str) -> Option<std::path::PathBuf> { rfd::FileDialog::new().set_title("Save photo workflow").add_filter("BurnWorks photo workflow", &["bwflow"]).set_file_name(format!("{name}.bwflow")).save_file() }
#[cfg(not(windows))]
fn save_path(_name: &str) -> Option<std::path::PathBuf> { None }
/// Windows' Open window for a workflow file.
#[cfg(windows)]
fn open_path() -> Option<std::path::PathBuf> { rfd::FileDialog::new().set_title("Load photo workflow").add_filter("BurnWorks photo workflow", &["bwflow", "json"]).pick_file() }
#[cfg(not(windows))]
fn open_path() -> Option<std::path::PathBuf> { None }

/// The longest side of the preview, in pixels.
const PREVIEW: usize = 720;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum View { #[default] After, Before, Burned }

/// An answer from the AI, for one picture's outline or for suggested steps.
pub enum AiAnswer { Cut(usize, Result<Vec<crate::ai_vision::Poly>, String>), Steps(Result<(Vec<Step>, String), String>) }

/// The window's state while it is open.
#[derive(Default)]
pub struct Lab {
    /// The pictures the steps will be applied to (the first one is shown).
    pub targets: Vec<usize>,
    pub wf: Workflow,
    pub sel: Option<usize>,
    /// The preset last chosen, to offer its picture mode and line interval.
    pub preset: Option<usize>,
    pub set_layer: bool,
    pub view: View,
    /// The first picture, small, and its scale (preview pixels per picture pixel).
    src: Option<(Img, f64)>,
    /// What the preview shows now, to work it out again only when something changed.
    shown: Option<(Workflow, View, u32)>,
    tex: Option<egui::TextureHandle>,
    /// Apply under way on a background thread: the finished pictures, and any problems, arrive here.
    job: Option<std::sync::mpsc::Receiver<(Vec<(usize, Img)>, Vec<String>)>>,
    /// The subject outlines the AI traced, for each picture (Remove background (AI)).
    cuts: std::collections::HashMap<usize, Vec<crate::ai_vision::Poly>>,
    /// Changes whenever an outline arrives, so the preview is worked out again.
    cut_ver: u32,
    /// A question to the AI under way.
    ai_job: Option<std::sync::mpsc::Receiver<AiAnswer>>,
    /// The AI's last words for the person (why it chose its steps, or what went wrong).
    ai_note: Option<String>,
    /// The material named for Ask the AI for steps, when no preset is chosen.
    material: String,
    /// The pixels each picture had when Apply began: a picture changed since then is left alone.
    job_src: Vec<(usize, Arc<Vec<u8>>)>,
}

impl App {
    /// Opens the Photo Lab for the selected pictures.
    pub(crate) fn open_photo_lab(&mut self) {
        let targets: Vec<usize> = self.ed.sel.iter().copied().filter(|&i| matches!(self.ed.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Image { .. }))).collect();
        if targets.is_empty() { self.message = Some("Select a picture first (File > Import a photo).".into()); return; }
        let keep = self.photolab.take().map(|l| l.wf).or_else(|| self.photolab_last.clone()).unwrap_or_default();
        self.photolab = Some(Lab { targets, wf: keep, set_layer: true, material: "wood".into(), ..Default::default() });
    }

    pub(crate) fn photo_lab_window(&mut self, ctx: &egui::Context) {
        let Some(mut lab) = self.photolab.take() else { return };
        lab.targets.retain(|&i| matches!(self.ed.doc.objs.get(i).map(|o| &o.kind), Some(Kind::Image { .. })));
        let Some(&first) = lab.targets.first() else { return };
        if lab.src.is_none() {
            if let Kind::Image { w, h, px, rgb, .. } = &self.ed.doc.objs[first].kind {
                lab.src = Some(Img::new(*w, *h, px.to_vec(), rgb.as_ref().map(|c| c.to_vec())).shrink(PREVIEW));
            }
        }
        let mut open = true;
        let mut apply = false;
        let mut load = false;
        let mut save = false;
        let mut ask_steps = false;
        let mut ask_cut = false;
        let n = lab.targets.len();
        egui::Window::new("Photo Lab").fits(ctx, feel::title_id("Photo Lab")).open(&mut open).collapsible(false).default_size([980.0, 640.0]).resizable(true).show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Material");
                let presets = photolab::presets();
                let shown = lab.preset.and_then(|p| presets.get(p)).map(|p| p.name).unwrap_or("Choose a material...");
                egui::ComboBox::from_id_salt("photolab preset").selected_text(shown).width(280.0).show_ui(ui, |ui| {
                    for (k, p) in presets.iter().enumerate() {
                        if ui.selectable_label(lab.preset == Some(k), p.name).on_hover_text(p.note).clicked() { lab.wf = p.workflow(); lab.preset = Some(k); lab.sel = None; }
                    }
                });
                if let Some(p) = lab.preset.and_then(|p| presets.get(p)) {
                    ui.checkbox(&mut lab.set_layer, format!("Also set the layer: {}, {}", p.mode.name(), units::len_text(p.interval_mm))).on_hover_text("On Apply, set the picture mode and line interval of the pictures' layer to suit this material");
                }
            });
            ui.horizontal_wrapped(|ui| {
                let service = ai_service(&self.prefs.ai);
                if lab.preset.is_none() { ui.label("Engraving on"); ui.add(egui::TextEdit::singleline(&mut lab.material).desired_width(140.0)).on_hover_text("The material, for the AI: for example walnut, slate, white tile"); }
                if lab.ai_job.is_some() { ui.spinner(); ui.label("Asking the AI..."); }
                else if ui.button("✨ Ask the AI for steps").on_hover_text(format!("The AI looks at the photo and the material and chooses the steps. It uses the AI chat's service: {service}")).clicked() { ask_steps = true; }
                ui.weak(format!("AI: {service}"));
            });
            if let Some(n) = &lab.ai_note { ui.label(RichText::new(n).italics()); }
            ui.separator();
            ui.columns(2, |cols| {
                // Left: the steps, and the settings of the one selected.
                let ui = &mut cols[0];
                ui.horizontal(|ui| {
                    ui.strong("Steps");
                    ui.menu_button("+ Add step", |ui| {
                        for (group, steps) in Step::menu() {
                            ui.menu_button(group, |ui| for s in steps { if ui.button(s.name()).clicked() { lab.wf.steps.push((true, s)); lab.sel = Some(lab.wf.steps.len() - 1); ui.close(); } });
                        }
                    });
                    if ui.add_enabled(!lab.wf.steps.is_empty(), egui::Button::new("Clear")).clicked() { lab.wf.steps.clear(); lab.sel = None; lab.preset = None; }
                });
                if lab.wf.steps.is_empty() { ui.weak("No steps yet: choose a material above, or add steps. Steps run from the top down. Tip: Local contrast (CLAHE), then a little sharpening, suits most portraits."); }
                let mut act: Option<(usize, i32)> = None;
                egui::ScrollArea::vertical().id_salt("photolab steps").max_height(220.0).show(ui, |ui| {
                    for (k, (on, s)) in lab.wf.steps.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(on, "").on_hover_text("Turn this step on or off");
                            if ui.selectable_label(lab.sel == Some(k), format!("{}. {}", k + 1, s.name())).clicked() { lab.sel = Some(k); }
                            if ui.small_button("⏶").on_hover_text("Move up").clicked() { act = Some((k, -1)); }
                            if ui.small_button("⏷").on_hover_text("Move down").clicked() { act = Some((k, 1)); }
                            if ui.small_button("✖").on_hover_text("Remove this step").clicked() { act = Some((k, 0)); }
                        });
                    }
                });
                if let Some((k, d)) = act {
                    if d == 0 { lab.wf.steps.remove(k); lab.sel = None; }
                    else { let j = k as i32 + d; if j >= 0 && (j as usize) < lab.wf.steps.len() { lab.wf.steps.swap(k, j as usize); lab.sel = Some(j as usize); } }
                }
                ui.separator();
                match lab.sel.and_then(|k| lab.wf.steps.get_mut(k)) {
                    Some((_, s)) => {
                        ui.strong(s.name());
                        let ai = matches!(s, Step::AiCutout { .. });
                        step_settings(ui, s);
                        if ai {
                            ui.horizontal_wrapped(|ui| {
                                let have = lab.cuts.contains_key(&first);
                                if lab.ai_job.is_some() { ui.spinner(); ui.label("The AI is tracing the subject..."); }
                                else if ui.button(if have { "Trace again" } else { "✨ Trace the subject with the AI" }).on_hover_text(format!("Sends a small copy of the photo to the AI chat's service ({}) to trace the subject's outline", ai_service(&self.prefs.ai))).clicked() { ask_cut = true; }
                                if have { ui.label("✔ Traced"); } else { ui.weak("Not traced yet: the preview shows no change until it is."); }
                            });
                            if n > 1 { ui.weak("On Apply, each of the other pictures is traced by the AI too."); }
                        }
                    }
                    None => { ui.weak("Click a step to change its settings."); }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Save workflow...").on_hover_text("Save these steps to a file, to use on other photos or share").clicked() { save = true; }
                    if ui.button("Load workflow...").on_hover_text("Use steps saved before").clicked() { load = true; }
                });
                // Right: the preview.
                let ui = &mut cols[1];
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut lab.view, View::After, "After");
                    ui.selectable_value(&mut lab.view, View::Before, "Before");
                    ui.selectable_value(&mut lab.view, View::Burned, "As burned").on_hover_text("The dots the laser will burn, with the layer's picture mode at its line interval (a DPI test)");
                });
                if let Some(t) = &lab.tex {
                    let [w, h] = t.resolution();
                    let k = (ui.available_width() / w as f32).min(460.0 / h as f32).min(4.0);
                    ui.image((t.id(), Vec2::new(w as f32 * k, h as f32 * k)));
                }
                if lab.view == View::Burned { ui.weak(format!("Layer {:02}: {}, {} line interval", self.ed.doc.objs[first].layer, self.ed.doc.layers[self.ed.doc.objs[first].layer].pic.dither.name(), units::len_text(self.ed.doc.layers[self.ed.doc.objs[first].layer].interval))); }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let what = if n == 1 { "Apply to the picture".to_string() } else { format!("Apply to {n} pictures") };
                if lab.job.is_some() { ui.spinner(); ui.label("Working on the full picture..."); }
                else if ui.add_enabled(lab.wf.steps.iter().any(|s| s.0), egui::Button::new(RichText::new(what).strong())).on_hover_text("Change the picture: Undo puts it back. Steps such as Upscale change the full picture, not only the preview.").clicked() { apply = true; }
                ui.weak("Pictures keep their size on the design.");
            });
        });
        // The preview, worked out again when the steps or the view changed.
        if lab.shown.as_ref() != Some(&(lab.wf.clone(), lab.view, lab.cut_ver)) {
            if let Some((img, scale)) = &lab.src {
                let out = if lab.view == View::Before { img.clone() } else { lab.wf.run_with(img, *scale, lab.cuts.get(&first).map(|c| &c[..])) };
                let o = &self.ed.doc.objs[first];
                let l = &self.ed.doc.layers[o.layer];
                let color = if lab.view == View::Burned { burned(&out, o, l) } else { show(&out) };
                lab.tex = Some(ctx.load_texture("photolab", color, Default::default()));
            }
            lab.shown = Some((lab.wf.clone(), lab.view, lab.cut_ver));
        }
        // Questions to the AI, on a background thread (they can take a while).
        if (ask_steps || ask_cut) && lab.ai_job.is_none() {
            if let Some(o) = self.ed.doc.objs.get(first) {
                if let Kind::Image { w, h, px, rgb, .. } = &o.kind {
                    let img = Img::new(*w, *h, px.to_vec(), rgb.as_ref().map(|c| c.to_vec()));
                    let (p, http) = (self.prefs.ai.clone(), crate::ai_chat::real_http());
                    let presets = photolab::presets();
                    let material = lab.preset.and_then(|k| presets.get(k)).map(|p| p.name.to_string()).unwrap_or_else(|| lab.material.trim().to_string());
                    let (tx, rx) = std::sync::mpsc::channel();
                    let wake = ctx.clone();
                    let started = std::thread::Builder::new().name("photo lab ai".into()).spawn(move || {
                        let a = if ask_cut { AiAnswer::Cut(first, crate::ai_vision::cutout(&p, &http, &img)) } else { AiAnswer::Steps(crate::ai_vision::suggest(&p, &http, &img, if material.is_empty() { "wood" } else { &material })) };
                        let _ = tx.send(a);
                        wake.request_repaint();
                    });
                    match started { Ok(_) => { lab.ai_job = Some(rx); lab.ai_note = None; } Err(e) => lab.ai_note = Some(format!("The AI could not be asked ({e}).")) }
                }
            }
        }
        if let Some(rx) = &lab.ai_job {
            match rx.try_recv() {
                Ok(AiAnswer::Cut(i, Ok(polys))) => { lab.cuts.insert(i, polys); lab.cut_ver += 1; lab.ai_job = None; }
                Ok(AiAnswer::Steps(Ok((steps, why)))) => {
                    lab.wf.steps = steps.into_iter().map(|s| (true, s)).collect();
                    lab.wf.name = "AI steps".into();
                    lab.sel = None;
                    lab.ai_note = Some(if why.is_empty() { "The AI chose these steps. Change any of them, then Apply.".into() } else { format!("The AI: {why}") });
                    lab.ai_job = None;
                }
                Ok(AiAnswer::Cut(_, Err(e)) | AiAnswer::Steps(Err(e))) => { lab.ai_note = Some(e); lab.ai_job = None; }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(200)),
                Err(_) => { lab.ai_job = None; lab.ai_note = Some("The AI question stopped before it finished.".into()); }
            }
        }
        if save {
            if let Some(p) = save_path(&lab.wf.name) {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) { lab.wf.name = stem.to_string(); }
                self.message = Some(match std::fs::write(&p, lab.wf.to_json()) { Ok(()) => format!("Saved the workflow to {}.", p.display()), Err(e) => format!("Could not save the workflow: {e}") });
            }
        }
        if load {
            if let Some(p) = open_path() {
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Workflow::from_json(&t)) {
                    Ok(w) => { lab.wf = w; lab.sel = None; lab.preset = None; }
                    Err(e) => self.message = Some(format!("Could not load the workflow: {e}")),
                }
            }
        }
        if apply {
            // The full pictures are worked on a background thread, so the window stays responsive.
            let pics: Vec<(usize, Img)> = lab.targets.iter().filter_map(|&i| match &self.ed.doc.objs.get(i)?.kind { Kind::Image { w, h, px, rgb, .. } => Some((i, Img::new(*w, *h, px.to_vec(), rgb.as_ref().map(|c| c.to_vec())))), _ => None }).collect();
            lab.job_src = lab.targets.iter().filter_map(|&i| match &self.ed.doc.objs.get(i)?.kind { Kind::Image { px, .. } => Some((i, px.clone())), _ => None }).collect();
            let wf = lab.wf.clone();
            let cuts = lab.cuts.clone();
            let (p, http) = (self.prefs.ai.clone(), crate::ai_chat::real_http());
            let (tx, rx) = std::sync::mpsc::channel();
            match std::thread::Builder::new().name("photo lab".into()).spawn(move || {
                let mut done = vec![];
                let mut problems = vec![];
                for (i, m) in pics {
                    // Remove background (AI): a picture not traced yet is traced now; one the AI cannot trace is left alone.
                    let cut = if wf.needs_cutout() { match cuts.get(&i).cloned().map(Ok).unwrap_or_else(|| crate::ai_vision::cutout(&p, &http, &m)) { Ok(c) => Some(c), Err(e) => { problems.push(e); continue; } } } else { None };
                    done.push((i, wf.run_with(&m, 1.0, cut.as_deref())));
                }
                let _ = tx.send((done, problems));
            }) {
                Ok(_) => lab.job = Some(rx),
                Err(e) => self.message = Some(format!("Photo Lab could not start ({e}).")),
            }
        }
        if let Some(rx) = &lab.job {
            match rx.try_recv() {
                Ok((done, problems)) => {
                    let presets = photolab::presets();
                    let layer_set = lab.preset.filter(|_| lab.set_layer).and_then(|p| presets.get(p)).map(|p| (p.mode, p.interval_mm));
                    let same: Vec<(usize, Img)> = done.into_iter().filter(|(i, _)| { let was = lab.job_src.iter().find(|(j, _)| j == i).map(|(_, p)| p); matches!((&self.ed.doc.objs.get(*i).map(|o| &o.kind), was), (Some(Kind::Image { px, .. }), Some(w)) if Arc::ptr_eq(px, w)) }).collect();
                    let changed = same.len();
                    let mut said = if changed > 0 { self.apply_photo_lab(same, layer_set) } else { String::new() };
                    if let Some(e) = problems.first() { said.push_str(&format!("\n\n{} picture(s) were left alone: {e}", problems.len())); }
                    self.message = Some(said.trim().to_string());
                    lab.job = None; lab.src = None; lab.shown = None;
                    // Done: the window closes, so its preview never shows the steps a second time on the changed
                    // picture. The steps are kept for the next time it opens.
                    if changed > 0 { open = false; }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
                Err(_) => { lab.job = None; self.message = Some("Photo Lab stopped before it finished.".into()); }
            }
        }
        if open { self.photolab = Some(lab); } else { self.photolab_last = Some(lab.wf); }
    }

    /// Puts the finished pictures in, keeping each one's size on the design. Returns what was done.
    fn apply_photo_lab(&mut self, done: Vec<(usize, Img)>, layer: Option<(Dither, f64)>) -> String {
        self.ed.keep();
        let mut changed = 0;
        for (i, out) in done {
            let Some(o) = self.ed.doc.objs.get(i) else { continue };
            let Kind::Image { w, h, adj, .. } = &o.kind else { continue };
            let (fw, fh) = (out.w as f64 / *w as f64, out.h as f64 / *h as f64);
            let adj = *adj;
            let o = &mut self.ed.doc.objs[i];
            // A bigger picture (Upscale) is drawn smaller, so it stays the same size on the design.
            if fw != 1.0 || fh != 1.0 { o.at[0] /= fw; o.at[1] /= fw; o.at[2] /= fh; o.at[3] /= fh; }
            o.kind = Kind::Image { w: out.w, h: out.h, px: Arc::new(out.gray), adj, rgb: out.rgb.map(Arc::new) };
            changed += 1;
            if let Some((mode, interval)) = layer {
                let l = &mut self.ed.doc.layers[o.layer];
                if l.mode == Mode::Image { l.pic.dither = mode; l.interval = interval; }
            }
        }
        format!("Photo Lab changed {changed} picture(s). Undo puts them back.")
    }
}

/// The picture as shown: in colour while it has colours.
fn show(m: &Img) -> egui::ColorImage {
    match &m.rgb { Some(c) => egui::ColorImage::from_rgb([m.w, m.h], c), None => egui::ColorImage::from_gray([m.w, m.h], &m.gray) }
}

/// The picture as the laser will burn it: resampled to the layer's line interval, then put through its picture
/// mode. Burned dots are black.
fn burned(m: &Img, o: &Obj, l: &Layer) -> egui::ColorImage {
    let b = o.bounds();
    let (wmm, hmm) = ((b[2] - b[0]).max(0.1), (b[3] - b[1]).max(0.1));
    let step = l.interval.max(0.01);
    let mut gw = (wmm / step).round().max(1.0) as usize;
    let mut gh = (hmm / step).round().max(1.0) as usize;
    let big = gw.max(gh);
    if big > 1400 { gw = (gw * 1400 / big).max(1); gh = (gh * 1400 / big).max(1); }
    // Lightness on the burn grid (bilinear), then the picture's own adjustments, then darkness to burn.
    let adj = if let Kind::Image { adj, .. } = &o.kind { *adj } else { Default::default() };
    let mut light = vec![0u8; gw * gh];
    for y in 0..gh { for x in 0..gw {
        let sx = ((x as f64 + 0.5) / gw as f64 * m.w as f64 - 0.5).clamp(0.0, (m.w - 1) as f64);
        let sy = ((y as f64 + 0.5) / gh as f64 * m.h as f64 - 0.5).clamp(0.0, (m.h - 1) as f64);
        let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(m.w - 1), (y0 + 1).min(m.h - 1));
        let (ax, ay) = (sx - x0 as f64, sy - y0 as f64);
        let g = |xx: usize, yy: usize| m.gray[yy * m.w + xx] as f64;
        light[y * gw + x] = ((g(x0, y0) * (1.0 - ax) + g(x1, y0) * ax) * (1.0 - ay) + (g(x0, y1) * (1.0 - ax) + g(x1, y1) * ax) * ay).round() as u8;
    } }
    adj.apply(&mut light, gw, gh, gw as f64 / m.w as f64);
    let dark: Vec<u8> = light.iter().map(|&v| if l.pic.negative { v } else { 255 - v }).collect();
    let val = burnworks_job::picture::render(&dark, gw, gh, wmm / gw as f64, hmm / gh as f64, &l.pic);
    let px: Vec<u8> = val.iter().map(|&v| 255 - v).collect();
    egui::ColorImage::from_gray([gw, gh], &px)
}

/// The settings of one step.
fn step_settings(ui: &mut egui::Ui, s: &mut Step) {
    use Step::*;
    let sl = |ui: &mut egui::Ui, label: &str, v: &mut f64, lo: f64, hi: f64, tip: &str| { ui.label(label); crate::ui::feel::slide(ui, egui::Slider::new(v, lo..=hi)).on_hover_text(tip); ui.end_row(); };
    let su8 = |ui: &mut egui::Ui, label: &str, v: &mut u8, lo: u8, hi: u8, tip: &str| { ui.label(label); crate::ui::feel::slide(ui, egui::Slider::new(v, lo..=hi)).on_hover_text(tip); ui.end_row(); };
    // Notes go under the settings, where they wrap to the column (in the grid they would widen the window).
    let mut note: Option<&'static str> = None;
    egui::Grid::new("photolab step").num_columns(2).show(ui, |ui| match s {
        Brightness { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Lighter or darker overall"),
        Contrast { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "More or less difference between light and dark"),
        Exposure { stops } => sl(ui, "Stops", stops, -3.0, 3.0, "Like a camera's exposure: +1 is twice as light"),
        Gamma { gamma } => sl(ui, "Gamma", gamma, 0.2, 5.0, "Above 1 lightens the midtones, below 1 darkens them; black and white stay"),
        Levels { black, white, gamma } => { su8(ui, "Black point", black, 0, 254, "Shades this dark or darker become black"); su8(ui, "White point", white, 1, 255, "Shades this light or lighter become white"); sl(ui, "Midtones", gamma, 0.2, 5.0, "Above 1 lightens the midtones"); }
        AutoLevels { clip } => sl(ui, "Clip %", clip, 0.0, 5.0, "Stretches the shades to full black and white, ignoring this share of the darkest and lightest pixels"),
        Curves { points } => {
            ui.label("Points"); ui.end_row();
            for (k, (a, b)) in points.iter_mut().enumerate() {
                ui.label(format!("{}", k + 1));
                ui.horizontal(|ui| { ui.add(egui::DragValue::new(a).range(0..=255).prefix("in ")); ui.add(egui::DragValue::new(b).range(0..=255).prefix("out ")); });
                ui.end_row();
            }
            ui.label("");
            ui.horizontal(|ui| {
                if ui.button("+ Point").clicked() { points.push((128, 128)); }
                if points.len() > 2 && ui.button("− Point").clicked() { points.pop(); }
                if ui.button("Gentle S").on_hover_text("A little more contrast in the midtones").clicked() { *points = vec![(0, 0), (64, 52), (192, 204), (255, 255)]; }
                if ui.button("Lift shadows").clicked() { *points = vec![(0, 0), (48, 72), (160, 176), (255, 255)]; }
            });
            ui.end_row();
        }
        HighlightsShadows { highlights, shadows } => { sl(ui, "Highlights", highlights, -100.0, 100.0, "Below 0 brings back detail in light areas"); sl(ui, "Shadows", shadows, -100.0, 100.0, "Above 0 opens up dark areas"); }
        Clahe { clip, tiles } => { sl(ui, "Strength", clip, 1.0, 10.0, "How much local contrast: 2 is gentle, 4 is strong"); ui.label("Areas across"); ui.add(egui::Slider::new(tiles, 2..=24)).on_hover_text("More areas: more local; fewer: smoother"); ui.end_row(); }
        Dehaze { amount } => sl(ui, "Amount", amount, 0.0, 95.0, "Clears a hazy, washed-out look"),
        Grayscale => note = Some("Turns the colours into lightness (Rec. 709). No settings."),
        Monochrome { lift, contrast } => { sl(ui, "Midtone lift", lift, 0.0, 100.0, "Lighter midtones, like black and white film"); sl(ui, "Film contrast", contrast, 0.0, 100.0, "A gentle S curve"); }
        ChannelMixer { red, green, blue } => { sl(ui, "Red", red, -50.0, 150.0, "How much red counts. More red lightens skin and darkens blue sky"); sl(ui, "Green", green, -50.0, 150.0, "How much green counts"); sl(ui, "Blue", blue, -50.0, 150.0, "How much blue counts"); }
        Saturation { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Stronger or weaker colours (before they become grey)"),
        Vibrance { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Like Saturation, but mostly for dull colours"),
        Temperature { warmth, tint } => { sl(ui, "Warmth", warmth, -100.0, 100.0, "Warmer (more yellow) or cooler (more blue)"); sl(ui, "Tint", tint, -100.0, 100.0, "More magenta or more green"); }
        Sharpen { amount } => sl(ui, "Amount", amount, 0.0, 300.0, "Crisper fine detail"),
        UnsharpMask { radius, amount, threshold } => { sl(ui, "Radius (px)", radius, 0.3, 20.0, "How wide the edges sharpened are"); sl(ui, "Amount", amount, 0.0, 500.0, "How strongly"); su8(ui, "Threshold", threshold, 0, 50, "Leave smooth areas alone: only differences bigger than this are sharpened"); }
        Clarity { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Midtone contrast over wider areas: more punch without harsh edges"),
        Texture { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Fine texture such as skin, fur or wood grain: more or less"),
        Blur { kind, radius, angle } => {
            ui.label("Kind"); ui.horizontal_wrapped(|ui| for (k, n) in [(BlurKind::Gaussian, "Gaussian"), (BlurKind::Box, "Box"), (BlurKind::Motion, "Motion"), (BlurKind::Radial, "Radial"), (BlurKind::Surface, "Surface (keeps edges)")] { ui.radio_value(kind, k, n); }); ui.end_row();
            sl(ui, "Radius (px)", radius, 0.0, 40.0, "How much");
            if *kind == BlurKind::Motion { sl(ui, "Angle", angle, -180.0, 180.0, "Direction of the movement"); }
        }
        Edges { kind } => { ui.label("Kind"); ui.horizontal(|ui| for (k, n) in [(EdgeKind::Sobel, "Sobel"), (EdgeKind::Canny, "Canny (thin lines)"), (EdgeKind::Outline, "Outline")] { ui.radio_value(kind, k, n); }); ui.end_row(); }
        Erode { radius } => sl(ui, "Radius (px)", radius, 1.0, 10.0, "Dark areas and lines grow thicker"),
        Dilate { radius } => sl(ui, "Radius (px)", radius, 1.0, 10.0, "Light areas grow; dark lines get thinner"),
        Invert => note = Some("Light becomes dark and dark becomes light: for slate, anodised aluminium, glass and dark stone, where burning makes light marks."),
        Grain { amount } => sl(ui, "Amount", amount, 0.0, 60.0, "Breaks up banding in smooth areas such as skies"),
        Posterize { levels } => su8(ui, "Shades", levels, 2, 32, "How many shades of grey are left"),
        Threshold { level } => su8(ui, "Cut-off", level, 1, 254, "Darker than this becomes black, the rest white"),
        AdaptiveThreshold { radius, offset } => { sl(ui, "Area (px)", radius, 2.0, 100.0, "Each pixel is compared with the average of an area this big"); sl(ui, "Offset", offset, -50.0, 50.0, "Above 0: less becomes black"); }
        Vignette { amount } => sl(ui, "Amount", amount, -100.0, 100.0, "Darker corners (below 0: lighter corners, which fade the edges out)"),
        PencilSketch { radius } => sl(ui, "Line width (px)", radius, 1.0, 40.0, "Turns the photo into a pencil drawing"),
        Bloom { amount, radius } => { sl(ui, "Amount", amount, 0.0, 100.0, "Light areas glow"); sl(ui, "Radius (px)", radius, 1.0, 60.0, "How far the glow spreads"); }
        Mask { shape, feather } => {
            ui.label("Shape"); ui.horizontal_wrapped(|ui| for (k, n) in [(MaskShape::Circle, "Circle"), (MaskShape::Oval, "Oval"), (MaskShape::Heart, "Heart"), (MaskShape::Star, "Star"), (MaskShape::Rounded, "Rounded box")] { ui.radio_value(shape, k, n); }); ui.end_row();
            sl(ui, "Soft edge (px)", feather, 0.0, 200.0, "Fades out toward the edge of the shape");
            note = Some("Outside the shape becomes white, which is not burned. Circle fits the picture's shorter side when the picture is square; otherwise use Crop Image first.");
        }
        Border { width, shade } => { sl(ui, "Width (px)", width, 1.0, 300.0, "Width of the frame round the edge"); su8(ui, "Shade", shade, 0, 255, "0 is black (burned), 255 white"); }
        AiCutout { refine, feather } => {
            ui.label("Snap to edges"); ui.checkbox(refine, "Follow the photo's own edges").on_hover_text("The AI's outline is close but never exact: near it, each pixel goes to whichever side its colour matches"); ui.end_row();
            sl(ui, "Soft edge (px)", feather, 0.0, 30.0, "Softens the cut-out's edge so it fades into the white");
            note = Some("The AI chat's service traces the subject; everything else becomes white, which is not burned. Put this step before the light and tone steps.");
        }
        Upscale { factor } => { ui.label("Size"); ui.horizontal(|ui| { ui.radio_value(factor, 2, "2×"); ui.radio_value(factor, 4, "4×"); }); ui.end_row(); note = Some("Smooth, sharp bicubic upscale for small photos, so fine line intervals still get detail. Use it first in the list. The preview shows it at its own size."); }
    });
    if let Some(n) = note { ui.add(egui::Label::new(RichText::new(n).weak()).wrap()); }
}

/// The AI chat's service and model, as shown in Photo Lab.
fn ai_service(p: &crate::ai_chat::AiPrefs) -> String {
    match p.provider {
        1..=3 => format!("{} ({})", crate::ai_chat::PROVIDERS[p.provider as usize - 1], if p.model.trim().is_empty() { "no model chosen" } else { p.model.trim() }),
        crate::ai_chat::CLAUDE_CODE => crate::ai_chat::PROVIDERS[3].to_string(),
        _ => "not set up yet (Set up in the AI chat bar)".to_string(),
    }
}
