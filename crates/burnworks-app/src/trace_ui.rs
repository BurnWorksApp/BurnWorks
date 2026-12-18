//! The Trace picture window's live preview. Every change of a slider is worked out on a background thread, so
//! dragging stays smooth even on a big picture: the picture with what will be traced shown in yellow, and the
//! outlines (drawn in light blue on the design). Only one piece of work runs at a time; when it finishes and the
//! sliders have moved on, the next starts from where they are now.

use crate::doc::*;
use burnworks_job::model::Path;
use burnworks_job::picture::{self, Adjust, TraceSettings};
use eframe::egui;
use std::sync::{Arc, Mutex};

/// The longest side of the preview picture, in pixels.
const PREVIEW: f64 = 640.0;
/// What a preview was made from: picture index, settings, adjustments, and which pixels (so a replaced picture
/// at the same place is noticed).
pub type Key = (usize, TraceSettings, Adjust, usize);

/// One finished preview.
pub struct Done { pub key: Key, pub paths: Vec<Path>, pub overlay: egui::ColorImage }

pub struct TraceUi {
    /// The work running now and where its result will be left.
    busy: Option<(Key, Arc<Mutex<Option<Done>>>)>,
    /// The preview picture shown in the window.
    pub tex: Option<(Key, egui::TextureHandle)>,
    /// Where a trace-area box was started, in picture pixels, and where the pointer is now.
    pub drag: Option<((f32, f32), (f32, f32))>,
    /// The high pass size to go back to when it is turned on again.
    pub hp_last: f64,
    /// How far the picture in the window is zoomed in (1: it fits the space), and a scroll position to go to.
    pub zoom: f32,
    pub scroll_to: Option<egui::Vec2>,
    /// The space the picture had last time it was drawn.
    pub view: egui::Vec2,
    /// Trace by Color: the colour picked and its tolerance, kept while tracing by shade.
    pub color: [u8; 3],
    pub color_tol: f64,
}

impl Default for TraceUi { fn default() -> Self { TraceUi { busy: None, tex: None, drag: None, hp_last: 10.0, zoom: 1.0, scroll_to: None, view: egui::Vec2::ZERO, color: [0, 0, 0], color_tol: 15.0 } } }

/// The key for picture `i` traced with `s`, or None if it is not a picture.
pub fn key(i: usize, o: &Obj, s: TraceSettings) -> Option<Key> {
    match &o.kind { Kind::Image { px, adj, .. } => Some((i, s, *adj, Arc::as_ptr(px) as usize)), _ => None }
}

impl TraceUi {
    /// True while a preview is being worked out.
    pub fn working(&self) -> bool { self.busy.is_some() }
    /// Collects finished work (its outlines go to `prev`), and starts work for `want` if nothing runs and the
    /// last result is for something else.
    pub fn step(&mut self, ctx: &egui::Context, want: Key, o: &Obj, prev: &mut Option<(usize, TraceSettings, Adjust, Vec<Path>)>) {
        if let Some((_, slot)) = &self.busy {
            let done = slot.lock().ok().and_then(|mut d| d.take());
            if let Some(d) = done {
                self.busy = None;
                let tex = ctx.load_texture("trace-preview", d.overlay, egui::TextureOptions::LINEAR);
                *prev = Some((d.key.0, d.key.1, d.key.2, d.paths));
                self.tex = Some((d.key, tex));
            }
        }
        let have = self.tex.as_ref().map(|t| t.0);
        if self.busy.is_none() && have != Some(want) {
            let slot = Arc::new(Mutex::new(None));
            let (out, o, c) = (slot.clone(), o.clone(), ctx.clone());
            std::thread::spawn(move || {
                let d = work(want, &o);
                if let Ok(mut s) = out.lock() { *s = Some(d); }
                c.request_repaint();
            });
            self.busy = Some((want, slot));
        }
        if self.busy.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(50)); }
    }
}

/// Works out one preview: the picture with its ink in yellow, and the outlines placed on the design.
pub fn work(key: Key, o: &Obj) -> Done {
    let blank = || egui::ColorImage::from_rgba_unmultiplied([1, 1], &[255; 4]);
    let Kind::Image { px, adj, .. } = &o.kind else { return Done { key, paths: vec![], overlay: blank() } };
    // What is traced (shades, or for Trace by Color closeness to the colour picked), and what is shown.
    let Some((light, w, h, s)) = crate::doc::trace_input(o, &key.1) else { return Done { key, paths: vec![], overlay: blank() } };
    let mut show = (**px).clone();
    adj.apply(&mut show, w, h, 1.0);
    let overlay = overlay(&show, &light, w, h, &s);
    let found = picture::trace(&light, w, h, &s);
    let paths = if found.is_empty() { vec![] } else { Obj { kind: Kind::Multi { paths: found }, at: o.at, layer: 0, group: None, locked: false, opts: Default::default() }.outlines() };
    Done { key, paths, overlay }
}

/// The picture (`show`, in grey) with what will be traced from `light` in yellow (at most `PREVIEW` pixels across).
pub fn overlay(show: &[u8], light: &[u8], w: usize, h: usize, s: &TraceSettings) -> egui::ColorImage {
    if w == 0 || h == 0 || light.len() != w * h || show.len() != w * h { return egui::ColorImage::from_rgba_unmultiplied([1, 1], &[255; 4]); }
    let field = picture::trace_field(light, w, h, s);
    let level = picture::trace_level(s);
    let k = (PREVIEW / w.max(h) as f64).min(1.0);
    let (pw, ph) = (((w as f64 * k).round() as usize).max(1), ((h as f64 * k).round() as usize).max(1));
    let mut rgba = Vec::with_capacity(pw * ph * 4);
    for y in 0..ph {
        let sy = (((y as f64 + 0.5) / k) as usize).min(h - 1);
        for x in 0..pw {
            let sx = (((x as f64 + 0.5) / k) as usize).min(w - 1);
            let i = sy * w + sx;
            let g = show[i] as f32;
            let c = if field[i] > level { [255.0 * 0.75 + g * 0.25, 215.0 * 0.75 + g * 0.25, g * 0.25] } else { [g, g, g] };
            rgba.extend([c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    egui::ColorImage::from_rgba_unmultiplied([pw, ph], &rgba)
}
