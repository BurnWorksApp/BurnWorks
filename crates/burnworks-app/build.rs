//! Puts the BurnWorks logo and name into BurnWorks.exe (what Explorer, shortcuts and Task Manager show), using the
//! resource compiler that comes with Microsoft's build tools. If it cannot be found, the build carries on without it.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico = manifest.join("..").join("..").join("assets").join("burnworks.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || !ico.exists() { return; }
    let Some(rc) = find_rc() else { println!("cargo:warning=rc.exe not found: BurnWorks.exe will not carry its logo"); return };
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".into());
    let nums: Vec<u32> = version.split('.').map(|x| x.parse().unwrap_or(0)).chain([0, 0, 0]).take(4).collect();
    let script = format!(
        "1 ICON \"{}\"\n1 VERSIONINFO\nFILEVERSION {n0},{n1},{n2},{n3}\nPRODUCTVERSION {n0},{n1},{n2},{n3}\nBEGIN\n BLOCK \"StringFileInfo\"\n BEGIN\n  BLOCK \"040904B0\"\n  BEGIN\n   VALUE \"FileDescription\", \"BurnWorks\"\n   VALUE \"ProductName\", \"BurnWorks\"\n   VALUE \"FileVersion\", \"{version}\"\n   VALUE \"ProductVersion\", \"{version}\"\n   VALUE \"OriginalFilename\", \"BurnWorks.exe\"\n  END\n END\n BLOCK \"VarFileInfo\"\n BEGIN\n  VALUE \"Translation\", 0x409, 1200\n END\nEND\n",
        ico.display().to_string().replace('\\', "\\\\"), n0 = nums[0], n1 = nums[1], n2 = nums[2], n3 = nums[3]);
    let rc_file = out.join("burnworks.rc");
    let res = out.join("burnworks.res");
    std::fs::write(&rc_file, script).unwrap();
    let ok = std::process::Command::new(rc).arg("/nologo").arg("/fo").arg(&res).arg(&rc_file).status().map(|s| s.success()).unwrap_or(false);
    if ok { println!("cargo:rustc-link-arg-bins={}", res.display()); } else { println!("cargo:warning=rc.exe failed: BurnWorks.exe will not carry its logo"); }
}

/// The newest rc.exe in the Windows 10/11 SDK.
fn find_rc() -> Option<PathBuf> {
    let base = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&base).ok()?.flatten().map(|e| e.path().join("x64").join("rc.exe")).filter(|p| p.exists()).collect();
    v.sort();
    v.pop()
}
