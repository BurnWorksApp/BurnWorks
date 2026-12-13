//! STOP outside BurnCraft's window, while the laser may be on:
//!
//! - a small red STOP window on every monitor, always on top of other programs, and
//! - F9 as a stop key that works even while another program is in front.
//!
//! Both run on their own thread, with nothing shared with BurnCraft's main window except the stop action itself.
//! So if the main window ever froze, these still stop the laser. Pressing either one calls `on_stop` straight away.
//!
//! This is the only part of BurnCraft allowed to call Windows directly ("unsafe" code: Windows is written in C, so
//! the Rust compiler cannot check these calls for us). Everything else in BurnCraft forbids it. To keep the risk
//! small: the Windows function descriptions come from Microsoft's windows-sys, every call is in this one file, and
//! nothing here can panic inside a call from Windows.
//!
//! The windows never take the keyboard focus (clicking one does not pull you out of the program you are in), cannot
//! be closed with Alt+F4, and are put back on top twice a second in case another program pushed itself above them.
//! When a monitor is plugged in or out they are made again for the new set of monitors.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

/// What a STOP press does. Called on the STOP thread, so it must be quick and must never wait for the main window.
pub type OnStop = Arc<dyn Fn() + Send + Sync>;

/// Where the STOP window goes on a monitor whose usable area (without the taskbar) is `work` = [left, top, right,
/// bottom] in screen pixels: the bottom-right corner, sized to the monitor, always wholly inside the area.
/// Returns [x, y, width, height].
pub fn place(work: [i32; 4]) -> [i32; 4] {
    let (aw, ah) = ((work[2] - work[0]).max(1), (work[3] - work[1]).max(1));
    let h = (ah / 8).clamp(80, 180).min(ah);
    let w = (h * 2).min(aw);
    let margin = 16.min((aw - w) / 2).min((ah - h) / 2).max(0);
    [work[2] - w - margin, work[3] - h - margin, w, h]
}

struct State { quit: AtomicBool, show: AtomicBool, f9: AtomicBool, windows: AtomicUsize }

/// While this is kept, the STOP windows and F9 are active. Dropping it takes them away (within half a second at
/// most, normally at once).
pub struct Guard { state: Arc<State>, thread: Option<std::thread::JoinHandle<()>>, thread_id: u32 }

impl Guard {
    /// Shows or hides the STOP windows (the "Keep STOP on top of other programs" box). F9 keeps working either way.
    pub fn set_shown(&self, on: bool) { self.state.show.store(on, Ordering::SeqCst); }
    /// False if another program already uses F9 system-wide (then only the STOP windows and BurnCraft's own STOP work).
    pub fn f9_works(&self) -> bool { self.state.f9.load(Ordering::SeqCst) }
    /// How many STOP windows are open (one per monitor).
    pub fn windows(&self) -> usize { self.state.windows.load(Ordering::SeqCst) }
    /// A guard that opens nothing: for BurnCraft's automated tests, which must never put windows on your screen.
    pub fn inactive() -> Guard {
        Guard { state: Arc::new(State { quit: AtomicBool::new(true), show: AtomicBool::new(true), f9: AtomicBool::new(false), windows: AtomicUsize::new(0) }), thread: None, thread_id: 0 }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.state.quit.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        if self.thread_id != 0 { win::wake(self.thread_id); }
        if let Some(t) = self.thread.take() { let _ = t.join(); }
    }
}

/// Starts the STOP windows and F9. Returns once they are up (or after two seconds at most).
pub fn start(on_stop: OnStop) -> Guard {
    let state = Arc::new(State { quit: AtomicBool::new(false), show: AtomicBool::new(true), f9: AtomicBool::new(false), windows: AtomicUsize::new(0) });
    #[cfg(windows)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let st = state.clone();
        let thread = std::thread::Builder::new().name("stop everywhere".into()).spawn(move || win::run(on_stop, st, tx)).ok();
        let thread_id = rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap_or(0);
        Guard { state, thread, thread_id }
    }
    #[cfg(not(windows))]
    { let _ = on_stop; Guard { state, thread: None, thread_id: 0 } }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_F9};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const HOTKEY: i32 = 0xB5C0;

    thread_local! {
        static ON_STOP: RefCell<Option<OnStop>> = const { RefCell::new(None) };
        static REBUILD: Cell<bool> = const { Cell::new(false) };
        static F9: Cell<bool> = const { Cell::new(false) };
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

    fn press() { ON_STOP.with(|f| if let Some(f) = f.borrow().as_ref() { f(); }); }

    /// Wakes the STOP thread so it notices it should end.
    pub fn wake(thread_id: u32) { unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0); } }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            // Any mouse button stops, on the press itself (not on letting go).
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => { press(); 0 }
            // Clicking never takes the keyboard away from the program you are in.
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            // Not closable while it is needed (BurnCraft takes it away when the laser is off).
            WM_CLOSE => 0,
            WM_DISPLAYCHANGE => { REBUILD.with(|r| r.set(true)); 0 }
            WM_PAINT => { paint(hwnd); 0 }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }

    unsafe fn paint(hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        if dc.is_null() { return; }
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        let red = CreateSolidBrush(0x0000_00C8);
        FillRect(dc, &r, red);
        DeleteObject(red as HGDIOBJ);
        let h = r.bottom - r.top;
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, 0x00FF_FFFF);
        let face = wide("Segoe UI");
        let big = CreateFontW(-(h * 45 / 100), 0, 0, 0, 800, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
        let old = SelectObject(dc, big as HGDIOBJ);
        let mut top = RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + h * 70 / 100 };
        let mut t = wide("STOP");
        DrawTextW(dc, t.as_mut_ptr(), -1, &mut top, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let small = CreateFontW(-(h * 14 / 100).max(11), 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
        SelectObject(dc, small as HGDIOBJ);
        let mut low = RECT { left: r.left, top: r.top + h * 66 / 100, right: r.right, bottom: r.bottom };
        let mut t = wide(if F9.with(|f| f.get()) { "BurnCraft laser  ·  or press F9" } else { "BurnCraft laser" });
        DrawTextW(dc, t.as_mut_ptr(), -1, &mut low, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(dc, old);
        DeleteObject(big as HGDIOBJ);
        DeleteObject(small as HGDIOBJ);
        EndPaint(hwnd, &ps);
    }

    unsafe extern "system" fn each_monitor(m: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        let list = &mut *(data as *mut Vec<[i32; 4]>);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(m, &mut info) != 0 { let w = info.rcWork; list.push([w.left, w.top, w.right, w.bottom]); }
        1
    }

    unsafe fn make_windows(class: &[u16], shown: bool) -> Vec<HWND> {
        let mut areas: Vec<[i32; 4]> = vec![];
        EnumDisplayMonitors(null_mut(), null(), Some(each_monitor), &mut areas as *mut _ as LPARAM);
        let title = wide("BurnCraft STOP");
        let mut out = vec![];
        for a in areas {
            let [x, y, w, h] = place(a);
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), title.as_ptr(), WS_POPUP | if shown { WS_VISIBLE } else { 0 },
                x, y, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if !hwnd.is_null() { out.push(hwnd); }
        }
        out
    }

    pub fn run(on_stop: OnStop, st: Arc<State>, ready: std::sync::mpsc::Sender<u32>) {
        unsafe {
            // Make this thread's message queue before telling BurnCraft it may post to it.
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            ON_STOP.with(|f| *f.borrow_mut() = Some(on_stop));
            let f9 = RegisterHotKey(null_mut(), HOTKEY, MOD_NOREPEAT, VK_F9 as u32) != 0;
            F9.with(|f| f.set(f9));
            st.f9.store(f9, Ordering::SeqCst);
            let class = wide("BurnCraftStopWindow");
            let wc = WNDCLASSW { style: CS_HREDRAW | CS_VREDRAW, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: GetModuleHandleW(null()),
                hIcon: null_mut(), hCursor: LoadCursorW(null_mut(), IDC_HAND), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: class.as_ptr() };
            RegisterClassW(&wc); // Fails harmlessly if registered by an earlier start.
            let mut shown = st.show.load(Ordering::SeqCst);
            let mut wins = make_windows(&class, shown);
            st.windows.store(wins.len(), Ordering::SeqCst);
            let timer = SetTimer(null_mut(), 0, 500, None);
            let _ = ready.send(GetCurrentThreadId());
            while !st.quit.load(Ordering::SeqCst) {
                let r = GetMessageW(&mut msg, null_mut(), 0, 0);
                if r == 0 || r == -1 { break; }
                if msg.message == WM_HOTKEY && msg.wParam == HOTKEY as WPARAM { press(); continue; }
                if msg.message == WM_TIMER && msg.hwnd.is_null() {
                    if REBUILD.with(|r| r.replace(false)) {
                        for w in wins.drain(..) { DestroyWindow(w); }
                        wins = make_windows(&class, shown);
                        st.windows.store(wins.len(), Ordering::SeqCst);
                    }
                    let want = st.show.load(Ordering::SeqCst);
                    for &w in &wins {
                        if want { SetWindowPos(w, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW); }
                        else if shown { ShowWindow(w, SW_HIDE); }
                    }
                    shown = want;
                    continue;
                }
                DispatchMessageW(&msg);
            }
            KillTimer(null_mut(), timer);
            for w in wins { DestroyWindow(w); }
            if f9 { UnregisterHotKey(null_mut(), HOTKEY); }
            st.windows.store(0, Ordering::SeqCst);
            ON_STOP.with(|f| *f.borrow_mut() = None);
        }
    }
}
