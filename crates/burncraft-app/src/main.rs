#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

/// Writes the window library's warnings to the file named by BURNCRAFT_TRACE (only when that is set).
struct TraceLog(std::path::PathBuf);
impl log::Log for TraceLog {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= log::Level::Info }
    fn log(&self, r: &log::Record) { if self.enabled(r.metadata()) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.0) { let _ = writeln!(f, "{} {}: {}", r.level(), r.target(), r.args()); } } }
    fn flush(&self) {}
}

fn main() -> eframe::Result {
    // On this PC (AMD Radeon) the default Vulkan route leaves the window white; DirectX 12 draws correctly and
    // is on every Windows 10 and 11 PC. Set before any thread starts. A WGPU_BACKEND you set yourself still wins.
    if cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() { std::env::set_var("WGPU_BACKEND", "dx12"); }
    if let Some(p) = std::env::var_os("BURNCRAFT_TRACE") { if log::set_boxed_logger(Box::new(TraceLog(p.into()))).is_ok() { log::set_max_level(log::LevelFilter::Info); } }
    let o = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([900.0, 560.0]).with_title(concat!("BurnCraft ", env!("CARGO_PKG_VERSION"))).with_icon(std::sync::Arc::new(eframe::egui::IconData { rgba: burncraft_app::logo::rgba(64, false), width: 64, height: 64 })), ..Default::default() };
    eframe::run_native("BurnCraft", o, Box::new(|cc| {
        cc.egui_ctx.set_visuals(eframe::egui::Visuals::dark());
        let mut app = burncraft_app::ui::App::default();
        // "--practice" starts with the pretend laser connected. It can never open a real port.
        if std::env::args().any(|a| a == "--practice") { app.laser = Some(burncraft_app::laser::Laser::pretend()); }
        // Files given on the command line (or double-clicked) are opened or imported.
        for a in std::env::args().skip(1).filter(|a| !a.starts_with("--")) {
            let p = std::path::PathBuf::from(&a);
            let what = if a.to_ascii_lowercase().ends_with(".bcraft") { burncraft_app::ui::Do::Open } else { burncraft_app::ui::Do::Import };
            if let Err(e) = app.do_file(what, &p, None, &Default::default()) { app.message = Some(e); }
        }
        app.at_start();
        Ok(Box::new(app))
    }))
}