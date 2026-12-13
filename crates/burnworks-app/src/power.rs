//! Windows sleep: if the PC goes to sleep during a job, the USB link stops and the job freezes part-way.
//! BurnWorks reads (never changes) the "sleep after" time with Windows' own powercfg tool, once, and the Start
//! window reminds you when the PC is set to sleep. (While a job runs, the laser thread keeps Windows awake.)

use std::sync::OnceLock;

static SLEEP: OnceLock<Option<u32>> = OnceLock::new();

/// Minutes until Windows sleeps when plugged in (0 = never), or None if it could not be read.
/// Read in the background the first time it is asked for; None until then.
pub fn sleep_minutes() -> Option<u32> {
    if cfg!(test) { return None; }
    if let Some(v) = SLEEP.get() { return *v; }
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_ok() { std::thread::spawn(|| { let _ = SLEEP.set(read()); }); }
    None
}

fn read() -> Option<u32> {
    let mut c = std::process::Command::new("powercfg");
    c.args(["/query", "SCHEME_CURRENT", "SUB_SLEEP", "STANDBYIDLE"]);
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no console window
    let out = c.output().ok()?;
    if !out.status.success() { return None; }
    parse(&String::from_utf8_lossy(&out.stdout))
}

/// powercfg ends with two values: "Current AC Power Setting Index: 0x...", then the DC (battery) one. The labels
/// are translated on non-English Windows, so the values are found by their 0x form. Seconds become minutes.
pub fn parse(text: &str) -> Option<u32> {
    let vals: Vec<u32> = text.lines().filter_map(|l| l.split_once(": 0x").and_then(|(_, h)| u32::from_str_radix(h.trim(), 16).ok())).collect();
    if vals.len() < 2 { return None; }
    Some(vals[vals.len() - 2].div_ceil(60))
}

/// The Start window's warning, or None when Windows will not sleep (or the setting is unknown).
pub fn warning(minutes: Option<u32>) -> Option<String> {
    match minutes {
        Some(m) if m > 0 => Some(format!("Windows is set to sleep after {m} minute(s). BurnWorks keeps it awake while this job runs, but closing a laptop lid or pressing Sleep would still stop the USB link and freeze the job part-way.\nTo be safe: Windows Settings > System > Power > Screen, sleep and hibernate timeouts > \"Make my device sleep after\" (plugged in): Never, and keep the lid open.")),
        _ => None,
    }
}
