//! Live camera: any camera Windows knows about (USB webcams, laser cameras), through nokhwa. Nothing to set up:
//! plug the camera in, pick it from the list. Pictures are taken in the background, about twice a second.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;

/// The cameras Windows can see: (number, name).
pub fn cameras() -> Vec<(u32, String)> {
    nokhwa::query(nokhwa::utils::ApiBackend::Auto).map(|v| v.into_iter().filter_map(|c| match c.index() { nokhwa::utils::CameraIndex::Index(i) => Some((*i, c.human_name())), _ => None }).collect()).unwrap_or_default()
}

/// A camera that is running: the newest grey picture (width, height, pixels) arrives on `rx`.
pub struct Live { pub rx: Receiver<Result<(usize, usize, Vec<u8>), String>>, stop: Arc<AtomicBool>, pub name: String }
impl Drop for Live { fn drop(&mut self) { self.stop.store(true, Ordering::SeqCst); } }
impl Live {
    /// A camera fed by another source (network cameras): its thread sends pictures on `rx` and ends when `stop` is set.
    pub fn new(rx: Receiver<Result<(usize, usize, Vec<u8>), String>>, stop: Arc<AtomicBool>, name: String) -> Live { Live { rx, stop, name } }
}

pub fn start(index: u32, name: String) -> Live {
    let (tx, rx) = sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    std::thread::Builder::new().name("camera".into()).spawn(move || {
        use nokhwa::pixel_format::RgbFormat;
        use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
        let fmt = RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestResolution);
        let mut cam = match nokhwa::Camera::new(CameraIndex::Index(index), fmt) { Ok(c) => c, Err(e) => { let _ = tx.send(Err(format!("Could not open the camera: {e}"))); return; } };
        if let Err(e) = cam.open_stream() { let _ = tx.send(Err(format!("Could not start the camera: {e}\n\nHow to fix it: close other programs using the camera, then try again."))); return; }
        while !s2.load(Ordering::SeqCst) {
            match cam.frame().and_then(|f| f.decode_image::<RgbFormat>()) {
                Ok(img) => {
                    let (w, h) = (img.width() as usize, img.height() as usize);
                    let grey: Vec<u8> = img.into_raw().chunks_exact(3).map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8).collect();
                    if tx.try_send(Ok((w, h, grey))).is_err() && s2.load(Ordering::SeqCst) { break; }
                }
                Err(e) => { let _ = tx.send(Err(format!("The camera stopped sending pictures: {e}\n\nHow to fix it: check the camera cable, then press Start live again."))); break; }
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        let _ = cam.stop_stream();
    }).expect("camera thread");
    Live { rx, stop, name }
}
