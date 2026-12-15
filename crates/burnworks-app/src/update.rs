//! New versions: Help > Update BurnWorks, and a quiet check when BurnWorks starts (Settings can turn it off).
//! The check asks GitHub for the newest release using curl.exe, which comes with Windows, in the background, so a
//! slow or missing internet connection never holds anything up. The download opens in your own web browser; the
//! installer then closes BurnWorks for you (asking to save your work first).
use super::*;
use std::sync::mpsc;

#[cfg(not(test))]
const API: &str = "https://api.github.com/repos/BurnWorksApp/BurnWorks/releases/latest";

#[derive(Clone, Debug, PartialEq)]
pub struct Found { pub version: String, pub download: String, pub page: String }

pub enum Win { New(Found), Newest, Failed }

#[derive(Default)]
pub struct Update { rx: Option<mpsc::Receiver<Result<Found, String>>>, loud: bool, started: bool, pub win: Option<Win> }

/// The version numbers of a tag like "v0.20.1-beta": [0, 20, 1].
fn numbers(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("").split('.').map(|n| n.parse().unwrap_or(0)).collect()
}

/// True when `a` is a later version than `b`.
pub fn newer(a: &str, b: &str) -> bool {
    let (mut x, mut y) = (numbers(a), numbers(b));
    let n = x.len().max(y.len()).max(3);
    x.resize(n, 0); y.resize(n, 0);
    x > y
}

/// Reads GitHub's answer. Only links to BurnWorks's own GitHub pages are kept.
pub fn parse(json: &str) -> Option<Found> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let version = v["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_string();
    if numbers(&version).iter().all(|n| *n == 0) { return None; }
    let ours = |u: &str| u.starts_with(&format!("{GITHUB}/")) && web_ok(u);
    let page = v["html_url"].as_str().filter(|u| ours(u)).map(String::from).unwrap_or_else(|| format!("{GITHUB}/releases/latest"));
    let download = v["assets"].as_array().into_iter().flatten()
        .filter_map(|a| a["browser_download_url"].as_str())
        .find(|u| ours(u) && u.to_ascii_lowercase().ends_with(".exe"))
        .map(String::from).unwrap_or_else(|| page.clone());
    Some(Found { version, download, page })
}

#[cfg(not(test))]
fn ask_github() -> Result<Found, String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("curl.exe")
        .args(["-s", "-f", "-L", "-m", "15", "-H", "Accept: application/vnd.github+json", "-H", "User-Agent: BurnWorks", API])
        .creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
    if !out.status.success() { return Err(format!("no answer ({})", out.status)); }
    parse(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "GitHub's answer could not be read".into())
}

impl App {
    /// Starts a check. `loud`: the user asked (Help > Update BurnWorks), so the answer is always shown.
    pub(crate) fn check_updates(&mut self, loud: bool) {
        self.update.loud = loud;
        if self.update.rx.is_some() { return; }
        let (tx, rx) = mpsc::channel();
        self.update.rx = Some(rx);
        #[cfg(not(test))]
        std::thread::spawn(move || { let _ = tx.send(ask_github()); });
        #[cfg(test)]
        drop(tx);
    }

    /// The answer, when it arrives: a quiet check only speaks up for a new version the user has not skipped.
    pub(crate) fn update_answer(&mut self, got: Result<Found, String>) {
        let loud = std::mem::take(&mut self.update.loud);
        self.update.win = match got {
            Ok(f) if newer(&f.version, VERSION) && (loud || f.version != self.prefs.update_skip) => Some(Win::New(f)),
            Ok(_) if loud => Some(Win::Newest),
            Err(_) if loud => Some(Win::Failed),
            _ => None,
        };
    }

    pub(crate) fn update_tick(&mut self) {
        if !self.update.started { self.update.started = true; if self.prefs.update_check { self.check_updates(false); } }
        let got = match &self.update.rx { Some(rx) => match rx.try_recv() { Ok(r) => Some(r), Err(mpsc::TryRecvError::Empty) => return, Err(_) => Some(Err("stopped".into())) }, None => None };
        if let Some(r) = got { self.update.rx = None; self.update_answer(r); }
    }

    /// The window. Never shown while the laser may be on, so it cannot cover STOP or distract during a job.
    pub(crate) fn update_window(&mut self, ctx: &egui::Context, may_be_on: bool) {
        if may_be_on || self.update.win.is_none() { return; }
        let mut open = true;
        let mut close = false;
        let mut go: Option<String> = None;
        egui::Window::new("Update BurnWorks").fits(ctx, super::feel::title_id("Update BurnWorks")).collapsible(false).resizable(false).open(&mut open).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            match self.update.win.as_ref() {
                Some(Win::New(f)) => {
                    let f = f.clone();
                    ui.heading(format!("BurnWorks {} is ready", f.version));
                    ui.label(format!("You have version {VERSION}."));
                    ui.add_space(6.0);
                    ui.label("1. Click Download the update. It downloads in your web browser.\n2. Open the downloaded file. Setup closes BurnWorks for you and asks whether to save your work first.");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("Download the update").strong()).clicked() { go = Some(f.download.clone()); close = true; }
                        if ui.button("What's new").clicked() { go = Some(f.page.clone()); }
                        if ui.button("Not now").clicked() { close = true; }
                        if ui.button("Skip this version").on_hover_text("Don't remind me about this version again. Help > Update BurnWorks still finds it.").clicked() { self.prefs.update_skip = f.version.clone(); close = true; }
                    });
                }
                Some(Win::Newest) => {
                    ui.label(format!("You have the newest version, BurnWorks {VERSION}."));
                    if ui.button("OK").clicked() { close = true; }
                }
                Some(Win::Failed) | None => {
                    ui.label("Could not check for a new version.");
                    ui.label("How to fix it: make sure this computer is connected to the internet, then try Help > Update BurnWorks again. Or open the download page and compare the version number with Help > About.");
                    ui.horizontal(|ui| {
                        if ui.button("Open the download page").clicked() { go = Some(format!("{GITHUB}/releases/latest")); close = true; }
                        if ui.button("Close").clicked() { close = true; }
                    });
                }
            }
        });
        if let Some(u) = go { self.open_web(&u); }
        if close || !open { self.update.win = None; }
    }
}
