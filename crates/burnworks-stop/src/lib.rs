//! STOP outside BurnWorks's window, while the laser may be on:
//!
//! - a small red STOP window on every monitor, always on top of other programs, and
//! - F9 as a stop key that works even while another program is in front.
//!
//! Both run on their own thread, with nothing shared with BurnWorks's main window except the stop action itself.
//! So if the main window ever froze, these still stop the laser. Pressing either one calls `on_stop` straight away.
//!
//! This is the only part of BurnWorks allowed to call Windows directly ("unsafe" code: Windows is written in C, so
//! the Rust compiler cannot check these calls for us). Everything else in BurnWorks forbids it. To keep the risk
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
    /// False if another program already uses F9 system-wide (then only the STOP windows and BurnWorks's own STOP work).
    pub fn f9_works(&self) -> bool { self.state.f9.load(Ordering::SeqCst) }
    /// How many STOP windows are open (one per monitor).
    pub fn windows(&self) -> usize { self.state.windows.load(Ordering::SeqCst) }
    /// A guard that opens nothing: for BurnWorks's automated tests, which must never put windows on your screen.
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

/// Where the mouse pointer is, in screen pixels. While files are dragged in from Explorer, Windows tells the window
/// nothing about the pointer, so BurnWorks asks here, to put a dropped file where it was let go. Only reads.
pub fn pointer_on_screen() -> Option<(i32, i32)> {
    #[cfg(windows)]
    { win::pointer() }
    #[cfg(not(windows))]
    { None }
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

    pub fn pointer() -> Option<(i32, i32)> {
        let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        // SAFETY: GetCursorPos only writes the POINT it is given, which lives until it returns.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    /// Wakes the STOP thread so it notices it should end.
    pub fn wake(thread_id: u32) { unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0); } }

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match msg {
            // Any mouse button stops, on the press itself (not on letting go).
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => { press(); 0 }
            // Clicking never takes the keyboard away from the program you are in.
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            // Not closable while it is needed (BurnWorks takes it away when the laser is off).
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
        let mut t = wide(if F9.with(|f| f.get()) { "BurnWorks laser  ·  or press F9" } else { "BurnWorks laser" });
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
        let title = wide("BurnWorks STOP");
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
            // Make this thread's message queue before telling BurnWorks it may post to it.
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);
            ON_STOP.with(|f| *f.borrow_mut() = Some(on_stop));
            let f9 = RegisterHotKey(null_mut(), HOTKEY, MOD_NOREPEAT, VK_F9 as u32) != 0;
            F9.with(|f| f.set(f9));
            st.f9.store(f9, Ordering::SeqCst);
            let class = wide("BurnWorksStopWindow");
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

/// The CH341 USB chip on K40 lasers' M2 Nano board, spoken to through its maker's (WCH) own driver library,
/// CH341DLLA64.DLL, which comes with their CH341PAR driver. The owner chose this (2026-12-14) over replacing the
/// driver: other K40 programs keep working. BurnWorks never ships or downloads the library; it uses the one the
/// driver installed, and says how to fix it when there is none.
///
/// The library is C, so calling it is "unsafe" (the compiler cannot check it): that is why it lives here, the one
/// place BurnWorks allows it. The calls are the library's documented ones (CH341OpenDevice, CH341InitParallel,
/// CH341EppWriteData, CH341GetStatus, CH341CloseDevice). Everything outside this module only sees `Ch341`'s safe
/// methods. Which bytes go where on the K40 is decided in burnworks_core::k40, not here.
pub mod ch341 {
    /// An open CH341 chip. Closing (dropping) it closes the device and lets the library go.
    pub struct Ch341 {
        #[cfg(windows)]
        inner: super::win_ch341::Open,
    }

    impl Ch341 {
        /// Opens chip number `index` (0: the first one plugged in) and puts it in parallel-port mode `mode`.
        pub fn open(index: u32, mode: u32) -> Result<Ch341, String> {
            #[cfg(windows)]
            { super::win_ch341::Open::new(index, mode).map(|inner| Ch341 { inner }) }
            #[cfg(not(windows))]
            { let _ = (index, mode); Err("K40 lasers over USB need Windows in this version of BurnWorks".into()) }
        }
        /// Sends bytes to the board (an EPP data write). All of them, or an error.
        pub fn write(&mut self, data: &[u8]) -> Result<(), String> {
            #[cfg(windows)]
            { self.inner.write(data) }
            #[cfg(not(windows))]
            { let _ = data; Err("not available".into()) }
        }
        /// The chip's status as raw bytes (the first 6 the library gives back).
        pub fn status(&mut self) -> Result<[u8; 6], String> {
            #[cfg(windows)]
            { self.inner.status() }
            #[cfg(not(windows))]
            { Err("not available".into()) }
        }
    }
}

#[cfg(windows)]
mod win_ch341 {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{FreeLibrary, GetLastError, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type OpenFn = unsafe extern "system" fn(u32) -> *mut c_void;
    type CloseFn = unsafe extern "system" fn(u32);
    type InitFn = unsafe extern "system" fn(u32, u32) -> i32;
    type WriteFn = unsafe extern "system" fn(u32, *mut c_void, *mut u32) -> i32;
    type StatusFn = unsafe extern "system" fn(u32, *mut u32) -> i32;

    /// The library's names: the 64-bit one first (BurnWorks is 64-bit), then the plain name in case a 64-bit copy
    /// was installed under it.
    const NAMES: [&str; 2] = ["CH341DLLA64.DLL", "CH341DLL.DLL"];
    const NO_LIBRARY: &str = "BurnWorks could not find the K40's USB driver library (CH341DLLA64.DLL). How to fix it: install the CH341PAR driver (64-bit) from the chip maker, WCH, which K40 lasers use, then plug the laser in again";
    const WRONG_BITS: &str = "the K40's USB driver library on this PC is the 32-bit one, which a 64-bit program like BurnWorks cannot use. How to fix it: install the newer CH341PAR driver from the chip maker, WCH, which includes CH341DLLA64.DLL";

    pub struct Open { lib: HMODULE, index: u32, close: CloseFn, write: WriteFn, status: StatusFn }
    // SAFETY: the library handle and the device are only used through `&mut self` (one thread at a time); the library
    // itself is not tied to the thread that loaded it.
    unsafe impl Send for Open {}

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

    impl Open {
        pub fn new(index: u32, mode: u32) -> Result<Open, String> {
            let mut lib: HMODULE = std::ptr::null_mut();
            let mut wrong_bits = false;
            for n in NAMES {
                let w = wide(n);
                // SAFETY: `w` is a NUL-terminated UTF-16 string that lives across the call.
                lib = unsafe { LoadLibraryW(w.as_ptr()) };
                if !lib.is_null() { break; }
                // ERROR_BAD_EXE_FORMAT: the file is there but built for 32-bit Windows programs.
                // SAFETY: no arguments.
                if unsafe { GetLastError() } == 193 { wrong_bits = true; }
            }
            if lib.is_null() { return Err(if wrong_bits { WRONG_BITS } else { NO_LIBRARY }.into()); }
            let find = |name: &[u8]| -> Option<unsafe extern "system" fn() -> isize> {
                // SAFETY: `lib` is a loaded library and `name` is NUL-terminated.
                unsafe { GetProcAddress(lib, name.as_ptr()) }
            };
            let (Some(o), Some(c), Some(i), Some(wr), Some(st)) = (find(b"CH341OpenDevice\0"), find(b"CH341CloseDevice\0"), find(b"CH341InitParallel\0"), find(b"CH341EppWriteData\0"), find(b"CH341GetStatus\0")) else {
                // SAFETY: loaded above, not used after this.
                unsafe { FreeLibrary(lib) };
                return Err("the K40's USB driver library is missing parts BurnWorks needs (it may be very old). How to fix it: install the newest CH341PAR driver from the chip maker, WCH".into());
            };
            // SAFETY: these are the library's documented functions, with the C signatures from its header.
            let (open, close, init, write, status) = unsafe {
                (std::mem::transmute::<_, OpenFn>(o), std::mem::transmute::<_, CloseFn>(c), std::mem::transmute::<_, InitFn>(i), std::mem::transmute::<_, WriteFn>(wr), std::mem::transmute::<_, StatusFn>(st))
            };
            // SAFETY: plain integer arguments.
            let h = unsafe { open(index) };
            if h.is_null() || h as isize == -1 {
                // SAFETY: loaded above, not used after this.
                unsafe { FreeLibrary(lib) };
                return Err("no K40 was found on USB. How to fix it: plug in the USB cable at both ends and switch the laser on, then connect again".into());
            }
            // SAFETY: plain integer arguments; the device was opened just above.
            if unsafe { init(index, mode) } == 0 {
                // SAFETY: opened and loaded above, not used after this.
                unsafe { close(index); FreeLibrary(lib) };
                return Err("the K40's USB chip did not accept parallel-port mode. How to fix it: unplug the USB cable, plug it in again, then connect again".into());
            }
            Ok(Open { lib, index, close, write, status })
        }

        pub fn write(&mut self, data: &[u8]) -> Result<(), String> {
            let mut buf = data.to_vec();
            let mut n = buf.len() as u32;
            // SAFETY: `buf` holds `n` bytes and outlives the call; the library writes the count sent back into `n`.
            let ok = unsafe { (self.write)(self.index, buf.as_mut_ptr().cast(), &mut n) };
            if ok == 0 { return Err("the USB write to the K40 failed".into()); }
            if n as usize != data.len() { return Err(format!("the K40 took {n} of {} bytes", data.len())); }
            Ok(())
        }

        pub fn status(&mut self) -> Result<[u8; 6], String> {
            // Room for more than the library's documented 4 bytes, in case it writes the chip's whole reply.
            let mut s = [0u32; 2];
            // SAFETY: `s` has 8 writable bytes and outlives the call.
            if unsafe { (self.status)(self.index, s.as_mut_ptr()) } == 0 { return Err("the USB status read from the K40 failed".into()); }
            let b = [s[0].to_le_bytes(), s[1].to_le_bytes()].concat();
            Ok([b[0], b[1], b[2], b[3], b[4], b[5]])
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: opened and loaded in `new`; nothing uses them after this.
            unsafe { (self.close)(self.index); FreeLibrary(self.lib) };
        }
    }
}

/// A USB device through Windows' own WinUSB driver (galvo laser boards). The board must use the WinUSB driver
/// (installed for it with a tool such as Zadig); while it does, the laser's original software cannot use it.
pub mod usb {
    /// An open USB device. Dropping it lets the device go.
    pub struct UsbDevice {
        #[cfg(windows)]
        inner: super::win_usb::Open,
    }

    impl UsbDevice {
        /// Opens the first plugged-in device with this vendor and product number. Reads and writes give up after
        /// `timeout_ms`.
        pub fn open(vendor: u16, product: u16, timeout_ms: u32) -> Result<UsbDevice, String> {
            #[cfg(windows)]
            { super::win_usb::Open::new(vendor, product, timeout_ms).map(|inner| UsbDevice { inner }) }
            #[cfg(not(windows))]
            { let _ = (vendor, product, timeout_ms); Err("galvo lasers over USB need Windows in this version of BurnWorks".into()) }
        }
        /// Writes all of `data` to bulk OUT endpoint `ep`.
        pub fn write(&mut self, ep: u8, data: &[u8]) -> Result<(), String> {
            #[cfg(windows)]
            { self.inner.write(ep, data) }
            #[cfg(not(windows))]
            { let _ = (ep, data); Err("not available".into()) }
        }
        /// Reads exactly `buf.len()` bytes from bulk IN endpoint `ep`.
        pub fn read(&mut self, ep: u8, buf: &mut [u8]) -> Result<(), String> {
            #[cfg(windows)]
            { self.inner.read(ep, buf) }
            #[cfg(not(windows))]
            { let _ = (ep, buf); Err("not available".into()) }
        }
    }
}

#[cfg(windows)]
mod win_usb {
    use std::ffi::c_void;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W};
    use windows_sys::Win32::Devices::Usb::{WinUsb_Free, WinUsb_Initialize, WinUsb_ReadPipe, WinUsb_SetPipePolicy, WinUsb_WritePipe, GUID_DEVINTERFACE_USB_DEVICE, PIPE_TRANSFER_TIMEOUT};
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};

    pub struct Open { file: HANDLE, usb: *mut c_void, timeout_ms: u32 }
    // The handles are used from one thread at a time (the laser thread owns the device).
    unsafe impl Send for Open {}

    /// The device paths of every plugged-in USB device with this vendor and product number.
    fn paths(vendor: u16, product: u16) -> Vec<Vec<u16>> {
        let want = format!("vid_{vendor:04x}&pid_{product:04x}");
        let mut out = Vec::new();
        // SAFETY: the device list is destroyed below; every buffer passed is sized as the call asks.
        unsafe {
            let set = SetupDiGetClassDevsW(&GUID_DEVINTERFACE_USB_DEVICE, std::ptr::null(), std::ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if set as isize == -1 { return out; }
            for index in 0..256 {
                let mut data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
                data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
                if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &GUID_DEVINTERFACE_USB_DEVICE, index, &mut data) == 0 { break; }
                let mut need = 0u32;
                SetupDiGetDeviceInterfaceDetailW(set, &data, std::ptr::null_mut(), 0, &mut need, std::ptr::null_mut());
                if need < 8 || need > 4096 { continue; }
                let mut buf = vec![0u64; need as usize / 8 + 1];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(set, &data, detail, need, std::ptr::null_mut(), std::ptr::null_mut()) == 0 { continue; }
                let start = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
                let max = (need as usize).saturating_sub(4) / 2;
                let len = (0..max).take_while(|&i| *start.add(i) != 0).count();
                let path: Vec<u16> = std::slice::from_raw_parts(start, len).to_vec();
                if String::from_utf16_lossy(&path).to_ascii_lowercase().contains(&want) { out.push(path); }
            }
            SetupDiDestroyDeviceInfoList(set);
        }
        out
    }

    impl Open {
        pub fn new(vendor: u16, product: u16, timeout_ms: u32) -> Result<Open, String> {
            let list = paths(vendor, product);
            let Some(path) = list.first() else {
                return Err(format!("no galvo board was found (USB {vendor:04X}:{product:04X}). How to fix it: plug the laser in and switch it on; check the USB cable"));
            };
            let mut z = path.clone();
            z.push(0);
            // SAFETY: z is a 0-ended path; the handles are closed in Drop or on failure here.
            unsafe {
                let file = CreateFileW(z.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED, std::ptr::null_mut());
                if file == INVALID_HANDLE_VALUE {
                    let e = GetLastError();
                    return Err(if e == 5 { "the galvo board is in use by another program. How to fix it: close the laser's other software (such as EZCAD), then try again".into() } else { format!("the galvo board could not be opened (Windows error {e}). How to fix it: unplug it, plug it in again and try again") });
                }
                let mut usb: *mut c_void = std::ptr::null_mut();
                if WinUsb_Initialize(file, &mut usb) == 0 {
                    let e = GetLastError();
                    CloseHandle(file);
                    return Err(format!("the galvo board is not using the WinUSB driver (Windows error {e}). How to fix it: install the WinUSB driver for it with Zadig (USB {vendor:04X}:{product:04X}). Note: while it uses WinUSB, the laser's original software (such as EZCAD) cannot use it until its own driver is put back"));
                }
                Ok(Open { file, usb, timeout_ms })
            }
        }
        fn timeout(&self, ep: u8) {
            let t = self.timeout_ms;
            // SAFETY: usb is open; the value is a u32 as PIPE_TRANSFER_TIMEOUT expects.
            unsafe { WinUsb_SetPipePolicy(self.usb, ep, PIPE_TRANSFER_TIMEOUT, 4, &t as *const u32 as *const c_void); }
        }
        pub fn write(&mut self, ep: u8, data: &[u8]) -> Result<(), String> {
            self.timeout(ep);
            let mut done = 0u32;
            // SAFETY: data is valid for its length; synchronous call (no OVERLAPPED).
            let ok = unsafe { WinUsb_WritePipe(self.usb, ep, data.as_ptr(), data.len() as u32, &mut done, std::ptr::null()) };
            if ok == 0 { return Err(format!("sending to the galvo board failed (Windows error {})", unsafe { GetLastError() })); }
            if done as usize != data.len() { return Err(format!("the galvo board took {done} of {} bytes", data.len())); }
            Ok(())
        }
        pub fn read(&mut self, ep: u8, buf: &mut [u8]) -> Result<(), String> {
            self.timeout(ep);
            let mut done = 0u32;
            // SAFETY: buf is valid and writable for its length; synchronous call.
            let ok = unsafe { WinUsb_ReadPipe(self.usb, ep, buf.as_mut_ptr(), buf.len() as u32, &mut done, std::ptr::null()) };
            if ok == 0 { return Err(format!("no answer from the galvo board (Windows error {})", unsafe { GetLastError() })); }
            if done as usize != buf.len() { return Err(format!("the galvo board answered {done} of {} bytes", buf.len())); }
            Ok(())
        }
    }
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: both handles were opened in new() and are closed once.
            unsafe { WinUsb_Free(self.usb); CloseHandle(self.file); }
        }
    }

    #[cfg(test)]
    mod tests {
        /// A device that is not plugged in: a clear message saying how to fix it, and no crash.
        #[test]
        fn a_missing_galvo_board_says_how_to_fix_it() {
            let e = super::Open::new(0xFFFE, 0xFFFE, 100).err().unwrap();
            assert!(e.contains("How to fix it"), "{e}");
        }
    }
}
