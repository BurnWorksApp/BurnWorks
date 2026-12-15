//! Laser Tools > Watch from Phone: turns the phone page (webmon.rs) on and off, shows its address and QR code and
//! the PIN, and keeps the page up to date while BurnWorks runs.
//!
//! The page's STOP is the same action as the STOP windows and F9 outside BurnWorks's window: it presses the
//! laser's STOP directly (from the page's own thread, so it works even if this window is busy), and this window
//! then tidies up exactly as it does after an F9 press. Pause is handed to this window, which pauses only when its
//! own Pause button could.

use super::*;
use crate::webmon::{self, Hub, LayerInfo, Server, Status};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const FILE: &str = "phone-page.json";
/// The Getting Started chapter about it (F1 in its window opens it).
pub const CHAPTER: &str = "Watch from your phone";

/// Kept between sessions: on or off (off unless you turn it on), the port, and the PIN.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct WebPrefs { pub on: bool, pub port: u16, pub pin: String }
impl Default for WebPrefs { fn default() -> Self { WebPrefs { on: false, port: webmon::DEFAULT_PORT, pin: String::new() } } }

pub struct WebUi {
    pub win: bool,
    pub prefs: WebPrefs,
    pub hub: Arc<Hub>,
    server: Option<Server>,
    /// Why the page could not open (shown in the window until you try again).
    error: Option<String>,
    pin_edit: String,
    qr: Option<(String, egui::TextureHandle)>,
    sent: Option<Instant>,
    /// A job was running at the last update, and how the last one ended.
    running: bool,
    outcome: Option<&'static str>,
    /// A job from the Start window is about to begin (its preview is being made), and when.
    armed: Option<Instant>,
    job_name: Option<String>,
    /// Lines of the device's start script sent before the job itself.
    offset: usize,
    preview_id: u64,
}

impl Default for WebUi {
    fn default() -> Self {
        let mut prefs: WebPrefs = panels::load_json(FILE);
        if prefs.port < 1024 { prefs.port = webmon::DEFAULT_PORT; }
        if !webmon::pin_ok(&prefs.pin) { prefs.pin = String::new(); }
        let hub = Hub::new(&prefs.pin);
        WebUi { win: false, pin_edit: prefs.pin.clone(), prefs, hub, server: None, error: None, qr: None, sent: None, running: false, outcome: None, armed: None, job_name: None, offset: 0, preview_id: 0 }
    }
}

impl WebUi {
    pub fn is_on(&self) -> bool { self.server.is_some() }
    /// The address to open on the phone.
    pub fn url(&self) -> Option<String> { self.server.as_ref().and_then(|s| s.urls().into_iter().next()) }

    fn start(&mut self) {
        if !webmon::pin_ok(&self.prefs.pin) { self.prefs.pin = webmon::new_pin(); self.pin_edit = self.prefs.pin.clone(); self.hub.set_pin(&self.prefs.pin); }
        match Server::start(self.hub.clone(), self.prefs.port) {
            Ok(s) => { self.server = Some(s); self.error = None; }
            Err(e) => { self.server = None; self.error = Some(e); }
        }
        self.qr = None;
    }
    fn stop(&mut self) { self.server = None; self.qr = None; self.hub.set_stop(None); }
    fn save(&self) { panels::save_json(FILE, &self.prefs); }
}

/// A QR code of `text` as a picture: black squares on white with a quiet border, `px` pixels per square.
pub fn qr_image(text: &str, px: usize) -> Option<egui::ColorImage> {
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let n = q.size() as usize;
    let side = (n + 8) * px;
    let mut g = vec![255u8; side * side];
    for y in 0..n { for x in 0..n { if q.get_module(x as i32, y as i32) {
        for dy in 0..px { for dx in 0..px { g[((y + 4) * px + dy) * side + (x + 4) * px + dx] = 0; } }
    } } }
    Some(egui::ColorImage::from_gray([side, side], &g))
}

impl App {
    /// Called all the time (also while the window is minimised): starts the page if it was left on, keeps STOP
    /// pointing at the laser, carries out a Pause from the phone, and sends the page what is happening.
    pub(super) fn web_tick(&mut self, ctx: &egui::Context) {
        if self.web.prefs.on && self.web.server.is_none() && self.web.error.is_none() && !cfg!(test) { self.web.start(); }
        if self.web.server.is_none() { return; }
        // The page's STOP: what F9 and the STOP windows do (see stop_outside), made afresh so it is always this laser's.
        let on = self.laser.as_ref().map(|l| {
            let (st, c, count) = (l.stopper(), ctx.clone(), self.outside_pressed.clone());
            let f: webmon::OnStop = Arc::new(move || { st.stop(); count.fetch_add(1, std::sync::atomic::Ordering::SeqCst); c.request_repaint(); });
            f
        });
        self.web.hub.set_stop(on);
        if self.web.hub.take_pause() {
            let s = self.snap();
            if self.can(Act::Pause, &s) { self.run(Act::Pause, &s); }
        }
        if self.web.sent.is_some_and(|t| t.elapsed() < Duration::from_millis(250)) { return; }
        self.web.sent = Some(Instant::now());
        let s = self.snap();
        let st = self.web_status(&s);
        self.web.hub.set_status(st);
        // The live camera only (not an old imported photo).
        self.web.hub.set_camera(if self.live.is_some() { self.cam.img.clone() } else { None });
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    /// What the page shows now.
    fn web_status(&mut self, s: &Snap) -> Status {
        let w = &mut self.web;
        let running = self.laser.is_some() && s.connected && (s.busy || s.job.is_some()) && !s.stopped;
        if running && !w.running {
            // A job that did not come through the Start window (Run G-code, Continue) has no preview.
            if w.armed.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) { w.hub.set_preview(None); w.preview_id = 0; w.offset = 0; w.job_name = None; }
            w.armed = None;
            w.outcome = None;
        }
        if !running && w.running { w.outcome = Some(if s.stopped { "stopped" } else if !s.connected { "error" } else { "done" }); }
        w.running = running;
        let state = if self.laser.is_none() { "idle" }
            else if !s.connected { "error" }
            // A STOP leaves the laser in alarm (it was reset mid-move): that is the stop, not a fault.
            else if s.stopped { "stopped" }
            else if matches!(s.state, Some(State::Alarm)) { "error" }
            else if matches!(s.state, Some(State::Hold)) { "paused" }
            else if running { "running" }
            else { w.outcome.unwrap_or("idle") };
        let note = match state {
            "error" if !s.connected => Some("The connection to the laser was lost. Check the laser and its USB cable."),
            "error" => Some("The laser stopped itself (alarm). Look at the laser, then deal with it in BurnWorks on the PC."),
            "stopped" => Some("Stopped. Once the laser is safe, clear the stop in BurnWorks on the PC."),
            "paused" => Some("Paused. Resume it in BurnWorks on the PC."),
            _ => None,
        }.map(str::to_string);
        let name = self.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into());
        let prog = self.job_progress(s);
        let w = &self.web;
        let job = (running || w.outcome.is_some()).then(|| w.job_name.clone().unwrap_or(name));
        let line = if w.preview_id == 0 { None } else if state == "done" { Some(usize::MAX / 2) } else { s.job.map(|(done, _)| done.saturating_sub(w.offset).saturating_sub(crate::jobtime::PLANNER)) };
        Status {
            connected: self.laser.is_some() && s.connected, practice: self.laser.as_ref().is_some_and(|l| l.pretend), job, state,
            progress: prog.map(|p| p.fraction * 100.0), elapsed: prog.map(|p| p.elapsed), left: prog.map(|p| p.left), finish: prog.filter(|p| !p.paused).map(|p| crate::jobtime::finish_at(p.left)),
            x: s.work[0], y: s.work[1], z: s.work[2], layer: None, line, can_pause: self.can(Act::Pause, s), camera: self.live.is_some() && self.cam.img.is_some(), preview: w.preview_id, note,
        }
    }

    /// The Start window's START BURNING: the page gets a picture of this job (made in the background).
    pub(super) fn web_job_starting(&mut self, j: &CheckedJob, s: &Snap) {
        if self.web.server.is_none() { return; }
        let max_s = s.max_s.unwrap_or(1000.0);
        let mut layers: Vec<LayerInfo> = self.ed.doc.layers.iter().enumerate().filter(|(_, l)| l.output).map(|(i, l)| LayerInfo { name: if l.name.trim().is_empty() { format!("Layer {i:02}") } else { l.name.clone() }, speed: l.speed, s: max_s * l.power.percent() / 100.0 }).collect();
        layers.extend(self.ed.doc.subs.iter().filter(|(_, l)| l.output).map(|(p, l)| LayerInfo { name: format!("Layer {p:02} sub-layer"), speed: l.speed, s: max_s * l.power.percent() / 100.0 }));
        let w = &mut self.web;
        w.offset = self.gc_start.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')).count();
        w.job_name = Some(self.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Untitled".into()));
        w.armed = Some(Instant::now());
        w.preview_id += 1;
        let (id, hub, g) = (w.preview_id, w.hub.clone(), j.gcode().to_string());
        let _ = std::thread::Builder::new().name("phone page preview".into()).spawn(move || hub.set_preview(webmon::build_preview(id, &g, &layers)));
    }

    /// Laser Tools > Watch from Phone.
    pub(super) fn web_window(&mut self, ctx: &egui::Context) {
        if !self.web.win { return; }
        let mut open = true;
        let mut help = false;
        let r = egui::Window::new("Watch from Phone").fits(ctx, super::feel::title_id("Watch from Phone")).open(&mut open).collapsible(false).resizable(false).default_width(420.0).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label("Follow a job from a phone or tablet on the same home network (Wi-Fi): progress, time left, the design, the head position and the live camera. The page has a STOP button.");
            ui.label(RichText::new("The phone page can only STOP or pause. It cannot start, resume, move, frame or fire the laser. It is not an emergency stop: Wi-Fi can drop, so stay where you can reach the laser and its power switch.").color(Color32::from_rgb(255, 190, 60)));
            ui.add_space(4.0);
            let w = &mut self.web;
            let mut on = w.is_on();
            if ui.checkbox(&mut on, RichText::new("Turn on the phone page").strong()).on_hover_text("Off unless you turn it on. Remembered for next time.").changed() {
                w.prefs.on = on;
                if on { w.error = None; w.start(); } else { w.stop(); w.error = None; }
                w.save();
            }
            ui.horizontal(|ui| {
                ui.label("Port");
                let mut port = w.prefs.port;
                let r = crate::ui::feel::num(ui, egui::DragValue::new(&mut port).range(1024..=65535)).on_hover_text("The number after the address. 8080 suits most homes; change it if another program already uses it.");
                if port != w.prefs.port { w.prefs.port = port; }
                if r.lost_focus() || r.drag_stopped() { w.save(); if w.is_on() { w.stop(); w.start(); } }
            });
            ui.horizontal(|ui| {
                ui.label("PIN");
                ui.add(egui::TextEdit::singleline(&mut w.pin_edit).desired_width(90.0).char_limit(8)).on_hover_text("4 to 8 digits. The phone asks for it once.");
                let good = webmon::pin_ok(&w.pin_edit);
                if ui.add_enabled(good && w.pin_edit != w.prefs.pin, egui::Button::new("Use this PIN")).on_hover_text("Phones already watching have to type the new PIN.").clicked() { w.prefs.pin = w.pin_edit.clone(); w.hub.set_pin(&w.prefs.pin); w.save(); }
                if ui.button("New PIN").on_hover_text("Makes a new 6-digit PIN. Phones already watching have to type it.").clicked() { w.prefs.pin = webmon::new_pin(); w.pin_edit = w.prefs.pin.clone(); w.hub.set_pin(&w.prefs.pin); w.save(); }
                if !good && !w.pin_edit.is_empty() { ui.colored_label(Color32::from_rgb(255, 120, 80), "4 to 8 digits"); }
            });
            if let Some(e) = &w.error { ui.colored_label(Color32::from_rgb(255, 120, 80), e); }
            if let Some(url) = w.url() {
                ui.separator();
                ui.label(RichText::new("On the phone, open this address (or scan the code with its camera):").strong());
                ui.horizontal(|ui| { ui.label(RichText::new(&url).size(18.0).monospace()); if ui.button("Copy").clicked() { ui.ctx().copy_text(url.clone()); } });
                if w.qr.as_ref().is_none_or(|q| q.0 != url) { w.qr = qr_image(&url, 5).map(|img| (url.clone(), ui.ctx().load_texture("phone-page-qr", img, Default::default()))); }
                if let Some((_, t)) = &w.qr { ui.add(egui::Image::new((t.id(), Vec2::splat(180.0)))); }
                ui.label(format!("Then type the PIN: {}", w.prefs.pin));
                let more = w.server.as_ref().map(|s| s.urls()).unwrap_or_default();
                if more.len() > 1 { ui.weak(format!("Also reachable at: {}", more[1..].join("  "))); }
                let n = w.hub.stops.load(std::sync::atomic::Ordering::SeqCst);
                if n > 0 { ui.label(format!("STOP pressed on the phone page: {n} time(s).")); }
            } else if w.is_on() {
                ui.label("On, at http://127.0.0.1 only (no home network address was found).");
            }
            ui.separator();
            ui.weak("Windows Firewall: the first time the page is turned on, Windows asks whether BurnWorks may use the network. Tick Private networks and press Allow. If you pressed Cancel, the phone cannot reach the page: allow BurnWorks in Windows Security > Firewall & network protection > Allow an app through firewall.");
            ui.weak("The page only opens on home network addresses (like 192.168.x.x), never on a public one. Both the phone and this PC must be on the same network.");
            if ui.button("Help (F1)").clicked() { help = true; }
        });
        // F1 while the pointer is over this window opens its chapter.
        if r.is_some_and(|r| r.response.contains_pointer()) && ctx.input(|i| i.key_pressed(Key::F1)) { help = true; }
        if help {
            self.help.open = true; self.help.tab = 0; self.help.about = None;
            if let Some(k) = help::CHAPTERS.iter().position(|c| c.title == CHAPTER) { self.help.chapter = k; }
        }
        if !open { self.web.win = false; }
    }
}
