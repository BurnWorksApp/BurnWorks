#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

/// Writes the window library's warnings to the file named by BURNWORKS_TRACE (only when that is set).
struct TraceLog(std::path::PathBuf);
impl log::Log for TraceLog {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= log::Level::Info }
    fn log(&self, r: &log::Record) { if self.enabled(r.metadata()) { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&self.0) { let _ = writeln!(f, "{} {}: {}", r.level(), r.target(), r.args()); } } }
    fn flush(&self) {}
}

fn main() -> eframe::Result {
    // "--mcp-stdio": no window; pass an AI agent's messages between its stdin/stdout and the running BurnWorks.
    if std::env::args().any(|a| a == "--mcp-stdio") { std::process::exit(burnworks_app::mcp_stdio::main()); }
    // On this PC (AMD Radeon) the default Vulkan route leaves the window white; DirectX 12 draws correctly and
    // is on every Windows 10 and 11 PC. Set before any thread starts. A WGPU_BACKEND you set yourself still wins.
    if cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() { std::env::set_var("WGPU_BACKEND", "dx12"); }
    if let Some(p) = std::env::var_os("BURNWORKS_TRACE") { if log::set_boxed_logger(Box::new(TraceLog(p.into()))).is_ok() { log::set_max_level(log::LevelFilter::Info); } }
    // The window comes back where and how big it was last time (window.json), or 1280 x 800.
    let place = burnworks_app::window_place::load();
    let mut vb = eframe::egui::ViewportBuilder::default().with_inner_size(place.map_or([1280.0, 800.0], |p| p.size));
    // The first start opens maximised; after that, the window comes back as it was left.
    match place { Some(p) => { if let Some(xy) = p.pos { vb = vb.with_position(xy); } if p.maximized { vb = vb.with_maximized(true); } } None => vb = vb.with_maximized(true) }
    let o = eframe::NativeOptions { viewport: vb.with_min_inner_size([900.0, 560.0]).with_title(concat!("BurnWorks ", env!("CARGO_PKG_VERSION"))).with_icon(std::sync::Arc::new(eframe::egui::IconData { rgba: burnworks_app::logo::rgba(64, false), width: 64, height: 64 })), ..Default::default() };
    // Settings from when the program was called BurnCraft are copied over first, before anything reads or saves them.
    let moved = burnworks_app::bring_over_old_settings().err();
    eframe::run_native("BurnWorks", o, Box::new(|cc| {
        cc.egui_ctx.set_visuals(eframe::egui::Visuals::dark());
        // Ctrl+- and Ctrl+= are BurnWorks's Zoom Out / Zoom In for the design, not a change of the whole window's size.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let mut app = burnworks_app::ui::App::default();
        // "--practice" starts with the pretend laser connected. It can never open a real port.
        if std::env::args().any(|a| a == "--practice") { app.laser = Some(burnworks_app::laser::Laser::pretend()); }
        // The projects from last time, then files given on the command line (or double-clicked).
        app.reopen_plates();
        let given: Vec<std::path::PathBuf> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).map(Into::into).collect();
        app.open_given(&given);
        if let Some(e) = moved.clone() { app.message = Some(e); }
        app.at_start();
        Ok(Box::new(app))
    }))
}