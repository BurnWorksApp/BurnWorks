#![forbid(unsafe_code)]

/// BurnWorks' own settings folder: AppData\Roaming\BurnWorks (materials, devices, macros, presets, auto-save).
pub fn data_dir() -> Option<std::path::PathBuf> { std::env::var_os("APPDATA").map(|a| std::path::PathBuf::from(a).join("BurnWorks")) }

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
pub mod export_pdf;
pub mod export_png;
pub mod files;
pub mod gcode_import;
pub mod hpgl;
pub mod ai_chat;
pub mod mcp;
pub mod mcp_stdio;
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
pub mod webmon;
