//! Device tools: device profiles, finding the laser's USB port, machine settings, saved positions, finish position,
//! Position Laser and Center Finder.

use super::*;
use serde::{Deserialize, Serialize};

/// A saved laser set-up. Bed size, top speed and the 100% value always come from the laser itself.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Device { pub name: String, pub port: String, pub baud: u32, pub use_z: bool, pub air_code: u8, pub rotary: usize, pub rot_turn: f64, pub rot_dia: f64, pub rot_axis: char, pub start_gcode: String, pub end_gcode: String }
impl Default for Device { fn default() -> Self { phecda() } }
/// The Elegoo Phecda 10W: GRBL at 115200 baud, no motorised Z, air pump switched by hand (no air command is sent).
pub fn phecda() -> Device { Device { name: "Elegoo Phecda 10W".into(), port: String::new(), baud: 115200, use_z: false, air_code: 0, rotary: 0, rot_turn: 360.0, rot_dia: 50.0, rot_axis: 'Y', start_gcode: String::new(), end_gcode: String::new() } }

/// The circle through three points: centre and diameter. None if they are in a line.
pub fn circle3(a: Pt, b: Pt, c: Pt) -> Option<(Pt, f64)> {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-9 { return None; }
    let s = |p: Pt| p.0 * p.0 + p.1 * p.1;
    let ux = (s(a) * (b.1 - c.1) + s(b) * (c.1 - a.1) + s(c) * (a.1 - b.1)) / d;
    let uy = (s(a) * (c.0 - b.0) + s(b) * (a.0 - c.0) + s(c) * (b.0 - a.0)) / d;
    Some(((ux, uy), 2.0 * (a.0 - ux).hypot(a.1 - uy)))
}

/// USB serial ports with what they say they are (no port is opened).
pub fn port_details() -> Vec<(String, String)> {
    serialport::available_ports().map(|v| v.into_iter().map(|p| {
        let what = match p.port_type {
            serialport::SerialPortType::UsbPort(u) => format!("USB {:04X}:{:04X} {} {}", u.vid, u.pid, u.manufacturer.unwrap_or_default(), u.product.unwrap_or_default()),
            serialport::SerialPortType::BluetoothPort => "Bluetooth".into(),
            serialport::SerialPortType::PciPort => "Built-in".into(),
            serialport::SerialPortType::Unknown => "Unknown".into(),
        };
        (p.port_name, what.trim().to_string())
    }).collect()).unwrap_or_default()
}

/// Shown when a Ruida laser connects: its support has not been tried on a real laser yet.
#[cfg_attr(test, allow(dead_code))]
const RUIDA_FIRST: &str = "EXPERIMENTAL: BurnWorks's support for Ruida CO2 lasers has not been tested on a real laser yet.\n\nBefore the first burn:\n• Keep the lid closed, the water cooling running, and the laser's own emergency stop button within reach. BurnWorks's STOP is sent over the network and is not a safety system.\n• Check the bed size in the Laser panel matches your laser.\n• Frame the job first (the laser stays off) to check where 0,0 is on your machine.\n• Start with a small job at low power on scrap.\n\nPlease tell us how it goes: Help > Report a Problem (send a Support File).";

impl App {
    pub(super) fn use_device(&mut self, d: &Device) {
        // A device file edited by hand or damaged cannot bring in values the windows would never allow.
        let p = phecda();
        let fine = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
        let d = &Device {
            baud: if (9600..=2_000_000).contains(&d.baud) { d.baud } else { p.baud },
            air_code: if [0, 7, 8].contains(&d.air_code) { d.air_code } else { 0 },
            rotary: d.rotary.min(2),
            rot_turn: if fine(d.rot_turn, 0.1, 10_000.0) { d.rot_turn } else { p.rot_turn },
            rot_dia: if fine(d.rot_dia, 0.5, 1000.0) { d.rot_dia } else { p.rot_dia },
            rot_axis: if ['Y', 'A'].contains(&d.rot_axis) { d.rot_axis } else { 'Y' },
            ..d.clone()
        };
        // A device saved for "any port" keeps the port already chosen.
        if !d.port.is_empty() { self.port = d.port.clone(); }
        self.baud = d.baud; self.use_z = d.use_z; self.air_code = d.air_code;
        self.rotary = d.rotary; self.rot_turn = d.rot_turn; self.rot_dia = d.rot_dia; self.rot_axis = d.rot_axis; self.gc_start = d.start_gcode.clone(); self.gc_end = d.end_gcode.clone();
        self.device_name = d.name.clone();
    }
    fn this_device(&self, name: &str) -> Device { Device { name: name.into(), port: self.port.clone(), baud: self.baud, use_z: self.use_z, air_code: self.air_code, rotary: self.rotary, rot_turn: self.rot_turn, rot_dia: self.rot_dia, rot_axis: self.rot_axis, start_gcode: self.gc_start.clone(), end_gcode: self.gc_end.clone() } }

    /// Connects to the real laser on the chosen port. With no port chosen it uses the only USB serial device there is;
    /// otherwise it says what to choose. Every failure says how to fix it.
    pub(super) fn connect_real(&mut self) {
        if self.laser.is_some() { return; }
        if !REAL_LASER_UNLOCKED { self.message = Some("Connecting to a real laser is locked in this build.\n\nHow to fix it: use Connect to PRACTICE laser to try BurnWorks.".into()); return; }
        if self.port.is_empty() {
            let found = ports();
            self.port_list = found.clone();
            match found.len() {
                1 => self.port = found[0].clone(),
                0 => { self.message = Some("No laser was found on USB.\n\nHow to fix it:\n• Plug in the USB cable at both ends and switch the laser on, then press Connect again.\n• Still nothing? Windows needs the laser's USB driver. Most lasers use a CH340 chip: install WCH's CH340 driver (Windows Update often does it by itself), then unplug and replug the cable.\n• No laser? Press Connect to PRACTICE laser.".into()); return; }
                _ => { self.message = Some(format!("There is more than one USB device ({}).\n\nHow to fix it: choose your laser's port in the list next to Devices, then press Connect again. Not sure which? Laser Tools > Manage Devices > Find my laser names each one; a laser usually shows as CH340 or CP210x.", found.join(", "))); return; }
            }
        }
        if let Some(m) = self.pecker_port_refusal() { self.message = Some(m); return; }
        #[cfg(not(test))]
        match Laser::open(&self.port, self.baud) { Ok(l) => self.laser = Some(l), Err(e) => self.message = Some(e) }
    }

    /// Connects to a Ruida CO2 controller on the network (EXPERIMENTAL, see burnworks_core::ruida).
    pub(super) fn connect_ruida(&mut self) {
        if self.laser.is_some() { return; }
        if !REAL_LASER_UNLOCKED { self.message = Some("Connecting to a real laser is locked in this build.\n\nHow to fix it: use Connect to PRACTICE laser to try BurnWorks.".into()); return; }
        let ip = self.prefs.ruida_ip.trim().to_string();
        if ip.parse::<std::net::Ipv4Addr>().is_err() {
            self.message = Some(format!("\"{ip}\" is not an IP address.\n\nHow to fix it: type the laser's IP address: four numbers with dots, like 192.168.1.100. The laser's control panel shows it, usually under its network settings. The computer and the laser must be on the same network."));
            return;
        }
        #[cfg(not(test))]
        match burnworks_core::ruida::UdpTransport::connect(&ip) {
            Ok(t) => {
                self.laser = Some(Laser::start_with(Box::new(burnworks_core::ruida::RuidaLink::new(t)), false));
                self.message = Some(RUIDA_FIRST.into());
            }
            Err(e) => self.message = Some(e),
        }
    }

    /// The laser-off connection test for a Ruida laser (burnworks_core::ruida::probe): runs in the background and
    /// only reads from the laser. Refused while a laser is connected (the network ports are in use then).
    pub(super) fn test_ruida(&mut self) {
        if self.laser.is_some() || self.ruida_test.is_some() { return; }
        let ip = self.prefs.ruida_ip.trim().to_string();
        if ip.parse::<std::net::Ipv4Addr>().is_err() {
            self.message = Some(format!("\"{ip}\" is not an IP address.\n\nHow to fix it: type the laser's IP address: four numbers with dots, like 192.168.1.100. The laser's control panel shows it, usually under Network or IP settings."));
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.ruida_test = Some(rx);
        std::thread::spawn(move || {
            // Tests talk to the pretend Ruida, never the network.
            #[cfg(test)]
            let r = burnworks_core::ruida::probe(&mut burnworks_core::ruida::RuidaSim::new(), std::time::Duration::from_millis(50)).report();
            #[cfg(not(test))]
            let r = match burnworks_core::ruida::UdpTransport::connect(&ip) {
                Ok(mut t) => burnworks_core::ruida::probe(&mut t, std::time::Duration::from_millis(1500)).report(),
                Err(e) => e,
            };
            let _ = tx.send(format!("Ruida connection test ({ip})\n\n{r}"));
        });
    }

    /// Shows the connection test's report when it arrives.
    pub(super) fn ruida_test_poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.ruida_test else { return };
        match rx.try_recv() {
            Ok(r) => { self.ruida_test = None; self.message = Some(r); }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(100)),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.ruida_test = None; self.message = Some("The connection test stopped without a result. How to fix it: try again.".into()); }
        }
    }

    /// Manage Devices (also the Laser panel's Devices button), with Find my laser.
    pub(super) fn devices_window(&mut self, ctx: &egui::Context) {
        if !self.win_devices { return; }
        let mut open = true;
        let mut use_it: Option<Device> = None;
        let mut connect = false;
        let mut changed = false;
        let mut use_rect = None;
        let off = self.laser.is_none();
        egui::Window::new("Devices").fits(ctx, super::feel::title_id("Devices")).open(&mut open).collapsible(false).default_width(460.0).show(ctx, |ui| {
            ui.label(format!("In use: {}{}", if self.device_name.is_empty() { "(none chosen)" } else { &self.device_name }, if off { "  (not connected)" } else { "  (connected)" }));
            if off { ui.weak("Press Use and connect next to your laser. No laser? Close this and press Connect to PRACTICE laser in the Laser panel."); }
            let mut gone = None;
            for (i, d) in self.devices.iter().enumerate() {
                ui.horizontal(|ui| {
                    let label = if off { "Use and connect" } else { "Use" };
                    let tip = if off { "Load this laser's settings and connect to it" } else { "Load this laser's settings (Disconnect first to connect with them)" };
                    let r = ui.button(RichText::new(label).strong()).on_hover_text(tip);
                    if use_rect.is_none() { use_rect = Some(r.rect); }
                    if r.clicked() { use_it = Some(d.clone()); connect = off; }
                    if ui.small_button("Remove").clicked() { gone = Some(i); }
                    ui.label(format!("{}  ({} at {} baud{}{})", d.name, if d.port.is_empty() { "any port" } else { &d.port }, d.baud, if d.use_z { ", Z axis" } else { "" }, if d.rotary > 0 { ", rotary" } else { "" }));
                });
            }
            if let Some(i) = gone { self.devices.remove(i); changed = true; }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.device_form);
                if ui.add_enabled(!self.device_form.trim().is_empty(), egui::Button::new("Save current set-up as a device")).clicked() { let d = self.this_device(self.device_form.trim()); self.devices.push(d); changed = true; }
            });
            if ui.button("Add the Elegoo Phecda 10W profile").clicked() { self.devices.push(phecda()); changed = true; }
            ui.separator();
            ui.heading("Find my laser");
            ui.label("USB devices on this PC (nothing is connected or sent):");
            if ui.button("Look again").clicked() { self.found_ports = port_details(); }
            if self.found_ports.is_empty() { ui.weak("No serial ports found.\nHow to fix it: check the USB cable is in both ends and the laser is switched on, then press Find my laser again. If it still shows nothing, Windows needs the laser's USB driver: most Phecda boards use a CH340 chip (WCH's CH340 driver; Windows Update often installs it by itself). Unplug and replug the cable after installing it."); }
            for (p, what) in self.found_ports.clone() {
                ui.horizontal(|ui| {
                    if off { if ui.button(RichText::new("Connect").strong()).on_hover_text("Connect to the laser on this port").clicked() { self.port = p.clone(); connect = true; } }
                    else if ui.button("Use this port").clicked() { self.port = p.clone(); }
                    ui.label(format!("{p}: {what}"));
                });
                if let Some(n) = burnworks_core::pecker::port_note(&what) { ui.weak(n); }
            }
            ui.weak("Most GRBL lasers show up as a CH340 or CP210x USB serial device.");
            ui.separator();
            ui.horizontal(|ui| {
                let named = !self.device_name.is_empty();
                if ui.add_enabled(named, egui::Button::new("Make Default")).on_hover_text("Use the device in use now every time BurnWorks starts").on_disabled_hover_text("Choose a device with Use first").clicked() { self.prefs.default_device = self.device_name.clone(); panels::save_json("settings.json", &self.prefs); }
                if ui.add_enabled(!self.devices.is_empty(), egui::Button::new("Export")).on_hover_text("Save your device list to a file, to use on another computer").clicked() { self.browse(Do::DevExport, None); }
                if ui.button("Import").on_hover_text("Add devices from a file saved with Export").clicked() { self.browse(Do::DevImport, None); }
            });
            if !self.prefs.default_device.is_empty() { ui.weak(format!("Default at start: {}", self.prefs.default_device)); }
        });
        if let Some(r) = use_rect { self.spot(help::Spot::DevicesUse, r); }
        if let Some(d) = use_it { self.use_device(&d); }
        if connect { self.connect_real(); if self.laser.is_some() { self.win_devices = false; } }
        if changed { panels::save_json("devices.json", &self.devices); }
        if !open { self.win_devices = false; }
    }

    /// Machine Settings: the controller's own settings. Safety settings ($30, $31, $32) can only be read.
    pub(super) fn machine_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.win_machine { return; }
        let mut open = true;
        let mut write: Vec<String> = vec![];
        egui::Window::new("Machine Settings").fits(ctx, super::feel::title_id("Machine Settings")).open(&mut open).collapsible(false).default_height(460.0).show(ctx, |ui| {
            ui.label("The laser controller's own settings. Change a value, then Write. $30, $31 and $32 are protected: the safety gate refuses changes to them.");
            for w in self.pwm_frequency(ui, s) { write.push(w); }
            let mut v: Vec<(u32, f64)> = s.settings.iter().map(|(k, v)| (*k, *v)).collect();
            v.sort_by_key(|x| x.0);
            if v.is_empty() { ui.weak("Connect the laser to see its settings."); }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| egui::Grid::new("mset").striped(true).num_columns(3).show(ui, |ui| {
                for (k, val) in v {
                    ui.label(format!("${k}"));
                    if [30, 31, 32].contains(&k) { ui.label(format!("{val}")).on_hover_text("Protected: change it with the laser maker's own tool if you really must"); }
                    else {
                        let e = self.mset_edit.entry(k).or_insert_with(|| format!("{val}"));
                        ui.add(egui::TextEdit::singleline(e).desired_width(90.0));
                    }
                    ui.weak(grbl_name(k)); ui.end_row();
                }
            }));
            ui.horizontal(|ui| {
                let ok = self.idle(s);
                if ui.add_enabled(ok, egui::Button::new("Write changes")).clicked() {
                    for (k, t) in &self.mset_edit {
                        // The protected settings are never written (a loaded file may hold other values for them).
                        if [30, 31, 32].contains(k) { continue; }
                        let Ok(n) = t.trim().parse::<f64>() else { continue };
                        if s.settings.get(k).is_some_and(|old| (old - n).abs() > 1e-9) && n.is_finite() { write.push(format!("${k}={n}")); }
                    }
                }
                if ui.add_enabled(ok, egui::Button::new("Read again")).clicked() { self.mset_edit.clear(); write.push("$$".into()); }
                if ui.add_enabled(!s.settings.is_empty(), egui::Button::new("Save to File")).on_hover_text("Keep a copy of the laser's settings, to put them back later").clicked() { self.browse(Do::MachSave, None); }
                if ui.add_enabled(!s.settings.is_empty(), egui::Button::new("Load from File")).on_hover_text("Fill in the values from a saved copy. Nothing is sent until you press Write changes; $30, $31 and $32 are never changed.").clicked() { self.browse(Do::MachOpen, None); }
            });
        });
        if !write.is_empty() {
            // The laser link asks for the settings again after a change by itself.
            if let Some(l) = &self.laser { for w in &write { l.send(w.clone()); } }
            self.mset_edit.clear();
        }
        if !open { self.win_machine = false; self.mset_edit.clear(); }
    }

    /// Center Finder: touch three points on the edge of a round object with the laser's red dot.
    pub(super) fn center_window(&mut self, ctx: &egui::Context, s: &Snap) {
        if !self.win_center { return; }
        let mut open = true;
        egui::Window::new("Center Finder").fits(ctx, super::feel::title_id("Center Finder")).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("Jog the laser (Move panel) to a point on the edge of the round object, then press Record. Do this for three points spread round the edge.");
            for (i, p) in self.center_pts.iter().enumerate() { ui.label(format!("Point {}: X {:.2}  Y {:.2}", i + 1, p.0, p.1)); }
            ui.horizontal(|ui| {
                if ui.add_enabled(self.laser.is_some() && self.center_pts.len() < 3, egui::Button::new("Record point")).clicked() { self.center_pts.push((s.work[0], s.work[1])); }
                if ui.button("Start again").clicked() { self.center_pts.clear(); }
            });
            if let [a, b, c] = self.center_pts[..] {
                match circle3(a, b, c) {
                    Some((ctr, dia)) => {
                        ui.label(RichText::new(format!("Centre X {:.2}  Y {:.2}, diameter {:.2} mm", ctr.0, ctr.1, dia)).strong());
                        ui.horizontal(|ui| {
                            if ui.add_enabled(self.idle(s), egui::Button::new("Move laser to centre")).clicked() { self.head_to(ctr, s); }
                            if ui.button("Set as User Origin").clicked() { self.origin = ctr; self.start = 2; }
                        });
                    }
                    None => { ui.colored_label(RED, "Those three points are in a straight line. Start again."); }
                }
            }
        });
        if !open { self.win_center = false; }
    }

    /// Saved positions (Move panel).
    pub(super) fn saved_positions(&mut self, ui: &mut egui::Ui, s: &Snap, ok: bool) {
        ui.horizontal(|ui| {
            ui.label("Saved Positions:");
            let cur = self.pos_sel.and_then(|i| self.positions.get(i)).map(|p| p.0.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("saved-pos").selected_text(cur).width(110.0).show_ui(ui, |ui| for (i, p) in self.positions.iter().enumerate() { ui.selectable_value(&mut self.pos_sel, Some(i), format!("{} ({:.1}, {:.1})", p.0, p.1, p.2)); });
            if ui.add_enabled(ok && self.pos_sel.is_some(), egui::Button::new("Go")).clicked() { if let Some(p) = self.pos_sel.and_then(|i| self.positions.get(i)).cloned() { self.head_to((p.1, p.2), s); } }
            ui.menu_button("Manage", |ui| {
                ui.horizontal(|ui| { ui.label("Name"); ui.text_edit_singleline(&mut self.pos_name); });
                if ui.add_enabled(self.laser.is_some() && !self.pos_name.trim().is_empty(), egui::Button::new("Save the laser's position")).clicked() { self.positions.push((self.pos_name.trim().into(), s.work[0], s.work[1])); panels::save_json("positions.json", &self.positions); }
                if ui.add_enabled(self.pos_sel.is_some(), egui::Button::new("Delete the chosen one")).clicked() { if let Some(i) = self.pos_sel.take() { if i < self.positions.len() { self.positions.remove(i); panels::save_json("positions.json", &self.positions); } } }
            });
        });
    }

    /// Laser panel at start (Settings): Cut Selected Graphics and Use Selection Origin begin as you chose.
    pub(super) fn apply_start_prefs(&mut self) { self.only_sel = self.prefs.cut_selected; self.sel_origin = self.prefs.use_sel_origin; }
    /// Settings > Save Job Log: one line per finished job in Documents\BurnWorks job log.csv (date and time, project,
    /// the layers that burned with their mode, power and speed). Written on this PC only.
    pub(super) fn log_job(&mut self, job: &build_plates::JobOn) {
        // Tests write to a file of their own in the temp folder, never to your Documents.
        let path = if cfg!(test) { job_log_test_path() } else {
            let Some(docs) = std::env::var_os("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Documents")) else { return };
            docs.join("BurnWorks job log.csv")
        };
        let new = !path.exists();
        let when = { let t = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc()); format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year(), t.month() as u8, t.day(), t.hour(), t.minute()) };
        let line = format!("{}{when},\"{}\",\"{}\"\n", if new { "When,Project,Layers\n" } else { "" }, job.name.replace('"', "'"), job.layers.replace('"', "'"));
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) { let _ = f.write_all(line.as_bytes()); }
    }
    /// After a burn finishes normally (not stopped), the laser goes to the finish position, laser off. Only a finished
    /// burn counts: a jog, a frame or a console line also keeps the laser busy for a moment, and must never send the
    /// head to the finish position or add to the job log.
    pub(super) fn after_job(&mut self, s: &Snap) {
        // A new connection starts counting again.
        if s.burns_done < self.burns_seen { self.burns_seen = s.burns_done; }
        let done = s.burns_done > self.burns_seen && !s.stopped && s.connected;
        self.burns_seen = s.burns_done;
        // A stopped job never plays its tune, now or after a later job.
        if s.stopped || !s.connected { self.tune_armed = false; self.tune_wait = None; self.an.burning = None; }
        if done {
            let mut job = self.plates.job.take().unwrap_or_else(|| self.job_here());
            // Speed or power changed while it burned: noted in the job log, and offered to save into the layers
            // (only when the design on screen is the one that burned).
            let same = job.from == self.job_here().from;
            let ran = self.ran_at_after(s, same);
            if !ran.is_empty() { job.layers = format!("{} (ran at {ran})", job.layers); }
            if let Some(p) = self.pieces_finished() { job.layers = format!("{}; {p}", job.layers); }
            self.tick_plate(&job);
            if self.prefs.job_log { self.log_job(&job); }
            self.analyzer_finished();
            let to = match self.finish { 1 => Some((0.0, 0.0)), 2 => Some(self.origin), 3 => Some(self.finish_at), _ => None };
            let moved = to.filter(|&p| self.head_to(p, s));
            // The tune waits for the move to the finish position: GRBL refuses G-code while it jogs (error 9).
            if std::mem::take(&mut self.tune_armed) { self.tune_wait = Some(TuneWait { at: to.unwrap_or((s.work[0], s.work[1])), arrive: moved, since: std::time::Instant::now() }); }
        }
        self.tune_when_idle(s);
    }

    /// Plays the waiting finishing tune once the laser is Idle (and, after a move to the finish position, has got
    /// there). An alarm, a stop or a lost connection cancels it; if the laser never settles it is skipped with one note.
    fn tune_when_idle(&mut self, s: &Snap) {
        let Some(w) = self.tune_wait else { return };
        if s.stopped || !s.connected || matches!(s.state, Some(State::Alarm)) { self.tune_wait = None; return; }
        let waited = w.since.elapsed();
        if waited > std::time::Duration::from_secs(TUNE_WAIT_SECS) {
            self.tune_wait = None;
            self.message = Some("The finishing tune was skipped: the laser did not become idle within a minute after the job.\n\nHow to fix it: nothing is needed. If the laser shows an alarm or is still moving, check the Laser panel.".into());
            return;
        }
        let there = w.arrive.is_none_or(|p| (s.work[0] - p.0).abs() < 0.05 && (s.work[1] - p.1).abs() < 0.05);
        // A short pause first, so the status in hand comes from after the last command was sent.
        if waited >= std::time::Duration::from_millis(400) && there && !s.busy && matches!(s.state, Some(State::Idle)) {
            self.tune_wait = None;
            self.play_tune_at(w.at, s);
        }
    }

    /// The tune chosen in Device Settings: its name and notes.
    pub(super) fn tune_name(&self) -> String { crate::tune::TUNES.get(self.prefs.tune).map(|t| t.0.to_string()).unwrap_or_else(|| "my own tune".into()) }
    fn tune_notes(&self) -> String { crate::tune::TUNES.get(self.prefs.tune).map(|t| t.1.to_string()).unwrap_or_else(|| self.prefs.tune_own.clone()) }

    /// Plays the chosen tune on the motors from `at`, laser off. Any problem is shown with how to fix it.
    pub(super) fn play_tune_at(&mut self, at: Pt, s: &Snap) {
        let Some(m) = self.machine(s) else { return };
        // GRBL refuses G-code during an alarm or a jog (error 9), and a tune must never mix into other moves.
        if s.stopped || s.busy || !matches!(s.state, Some(State::Idle)) {
            self.message = Some("The tune can only play while the laser is idle.\n\nHow to fix it: wait until the Laser panel says Idle (if it shows an alarm: Unlock, then Home), then try again.".into());
            return;
        }
        let r = crate::tune::parse(&self.tune_notes()).and_then(|(n, _)| crate::tune::gcode(&n, s.settings.get(&100).copied().unwrap_or(0.0), at, (m.width, m.height)));
        match (r, &self.laser) {
            (Ok(lines), Some(l)) => for g in lines { l.send(g); },
            (Err(e), _) => self.message = Some(format!("The finishing tune could not play: {e}{}", if e.contains("How to fix it") { String::new() } else { "\n\nHow to fix it: Device Settings > Tune, pick another tune or correct your own.".into() })),
            _ => {}
        }
    }
}

/// The finishing tune, waiting for the laser to be idle after a job: where it plays, the finish position it waits
/// for the head to reach (None: no move was sent), and since when it waits.
#[derive(Clone, Copy, Debug)]
pub(super) struct TuneWait { pub at: Pt, pub arrive: Option<Pt>, pub since: std::time::Instant }
/// How long the finishing tune waits for the laser to be idle before it is skipped.
const TUNE_WAIT_SECS: u64 = 60;

/// Where tests write the job log: a file for this test run only, in the temp folder.
pub(super) fn job_log_test_path() -> std::path::PathBuf { std::env::temp_dir().join(format!("burnworks-test-job-log-{}.csv", std::process::id())) }
