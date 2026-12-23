#![forbid(unsafe_code)]

/// BurnWorks' own settings folder: AppData\Roaming\BurnWorks (materials, devices, macros, presets, auto-save).
/// Where settings and layouts are kept: %APPDATA%\BurnWorks, or the folder named by BURNWORKS_DATA_DIR (for trying
/// things without touching your own settings). Tests use their own folder, set with `test_data::set`.
pub fn data_dir() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    { return test_data::get(); }
    #[cfg(not(test))]
    { if let Some(d) = std::env::var_os("BURNWORKS_DATA_DIR").filter(|d| !d.is_empty()) { return Some(d.into()); } std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("BurnWorks")) }
}

/// Tests: settings are read and written only in a folder the test chose (per thread), never in your own.
#[cfg(test)]
pub mod test_data {
    use std::cell::RefCell;
    use std::path::PathBuf;
    thread_local! { static DIR: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }
    pub fn set(d: Option<PathBuf>) { DIR.with(|x| *x.borrow_mut() = d); }
    pub fn get() -> Option<PathBuf> { DIR.with(|x| x.borrow().clone()) }
    /// A new empty folder for this test, used until the test ends (the guard puts things back).
    pub fn fresh(name: &str) -> Guard {
        let d = std::env::temp_dir().join(format!("bw-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        set(Some(d.clone()));
        Guard(d)
    }
    pub struct Guard(pub PathBuf);
    impl Drop for Guard { fn drop(&mut self) { set(None); let _ = std::fs::remove_dir_all(&self.0); } }
}

/// The program was called BurnCraft before 0.23.0 and kept its settings in AppData\Roaming\BurnCraftv2. The first
/// time BurnWorks starts, it copies that folder to its own, so nothing is lost. The old folder is left as it was.
pub fn bring_over_old_settings() -> Result<usize, String> {
    let Some(new) = data_dir() else { return Ok(0) };
    let Some(old) = new.parent().map(|p| p.join("BurnCraftv2")) else { return Ok(0) };
    // Done once: a marker file records it. Anything BurnWorks wrote before (its first start) is replaced by your settings.
    let marker = new.join("settings-from-burncraft.txt");
    if marker.exists() || !old.is_dir() { return Ok(0); }
    fn copy(from: &std::path::Path, to: &std::path::Path, n: &mut usize) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)? {
            let e = e?;
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if e.file_type()?.is_dir() { copy(&src, &dst, n)?; } else { std::fs::copy(&src, &dst)?; *n += 1; }
        }
        Ok(())
    }
    let mut n = 0;
    copy(&old, &new, &mut n).map_err(|e| format!("Your settings from BurnCraft (AppData\\Roaming\\BurnCraftv2) could not all be copied to BurnWorks: {e}.\nHow to fix it: close BurnWorks, copy the files from AppData\\Roaming\\BurnCraftv2 to AppData\\Roaming\\BurnWorks yourself, then start BurnWorks again."))?;
    let _ = std::fs::write(&marker, format!("{n} files were copied from AppData\\Roaming\\BurnCraftv2 the first time BurnWorks started. Delete this file to copy them again (it replaces the settings here).\n"));
    Ok(n)
}
pub mod barcode;
pub mod doc;
pub mod corners;
pub mod curves;
pub mod depthmap;
pub mod font_preview;
pub mod lenscal;
pub mod shared_edges;
pub mod photolab;
pub mod ai_vision;
pub mod export_pdf;
pub mod export_png;
pub mod files;
pub mod gcode_import;
pub mod hpgl;
pub mod ai_chat;
pub mod mcp;
pub mod mcp_shapes;
pub mod mcp_stdio;
pub mod chat_link;
pub mod icons;
pub mod jobsim;
pub mod jobtime;
pub mod laser;
pub mod livecam;
pub mod logo;
pub mod netcam;
pub mod sketch;
pub mod pdf;
pub mod picsel;
pub mod project_import;
pub mod single_line;
pub mod stl;
pub mod text;
pub mod toolphoto;
pub mod tune;
pub mod ui;
pub mod lang;
pub mod lang_data;
pub mod webmon;

/// The main window's size, position and maximised state, kept in window.json and used when BurnWorks starts.
pub mod window_place {
    use serde::{Deserialize, Serialize};
    pub const FILE: &str = "window.json";
    #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
    #[serde(default)]
    pub struct Place { pub size: [f32; 2], pub pos: Option<[f32; 2]>, pub maximized: bool }
    impl Place {
        /// Believable: at least the smallest window, not huge, and not far off any screen.
        pub fn valid(&self) -> bool {
            let s = self.size;
            s.iter().all(|v| v.is_finite()) && (900.0..=16000.0).contains(&s[0]) && (560.0..=16000.0).contains(&s[1])
                && self.pos.is_none_or(|p| p.iter().all(|v| v.is_finite() && (-8000.0..=16000.0).contains(v)))
        }
    }
    /// The saved place, if there is a believable one.
    pub fn load() -> Option<Place> {
        let f = crate::data_dir()?.join(FILE);
        serde_json::from_slice::<Place>(&std::fs::read(f).ok()?).ok().filter(|p| p.valid())
    }
}