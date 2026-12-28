//! Windows: a layered window. `UpdateLayeredWindow` moves, resizes and paints in one step, blends every pixel with what
//! is behind it, and lets clicks through where the window is fully clear.

use super::{Area, desktop::Bgra, desktop::Desktop};
use slint::LogicalPosition;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, SoftwareRenderer};
use slint::platform::{PointerEventButton, WindowEvent};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::{Dwm::DwmFlush, Gdi::*};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WAKE: u32 = WM_APP + 1;

thread_local! {
    /// The window procedure is a plain function, so it finds the island here.
    static ISLAND: RefCell<Option<Desktop>> = const { RefCell::new(None) };
}

pub struct Native {
    hwnd: HWND,
    window: Rc<MinimalSoftwareWindow>,
    canvas: RefCell<Option<Canvas>>,
    tracking: Cell<bool>,
}

/// The picture of the window, in memory that both we and Windows can use.
struct Canvas {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut Bgra,
    width: i32,
    height: i32,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Option<Self> {
        // SAFETY: a top-down 32-bit bitmap of the given size; everything made here is freed in `drop`.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut pixels = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                DeleteDC(dc);
                return None;
            }
            let before = SelectObject(dc, bitmap);
            Some(Self { dc, bitmap, before, pixels: pixels.cast(), width, height })
        }
    }

    fn pixels(&mut self) -> &mut [Bgra] {
        // SAFETY: the bitmap has exactly this many 32-bit pixels and lives as long as `self`.
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize) }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made in `new` and not used after this.
        unsafe {
            SelectObject(self.dc, self.before);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Native {
    pub fn open(window: Rc<MinimalSoftwareWindow>) -> Result<Self, String> {
        let (class, title) = (wide("CricketIslandWindow"), wide("Cricket Island"));
        // SAFETY: plain window creation; the strings outlive the calls.
        let hwnd = unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let app = GetModuleHandleW(null());
            let look = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: app,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassExW(&look);
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                class.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                app,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(format!("Windows didn't open the window: {}", std::io::Error::last_os_error()));
        }
        Ok(Self { hwnd, window, canvas: RefCell::default(), tracking: Cell::new(false) })
    }

    pub fn attach(&self, desktop: &Desktop) {
        ISLAND.set(Some(desktop.clone()));
    }

    pub fn scale(&self) -> f32 {
        // SAFETY: asks about the main screen.
        let dpi = unsafe {
            let screen = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            let (mut x, mut y) = (0, 0);
            if GetDpiForMonitor(screen, MDT_EFFECTIVE_DPI, &mut x, &mut y) >= 0 { x } else { 96 }
        };
        (dpi as f32 / 96.0).clamp(0.75, 6.0)
    }

    /// The main screen without the taskbar.
    pub fn free_area(&self) -> Area {
        // SAFETY: fills in one RECT.
        let r = unsafe {
            let mut r = RECT { left: 0, top: 0, right: 1280, bottom: 720 };
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0);
            r
        };
        Area { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top }
    }

    /// Nothing to do: Windows lets clicks through wherever the picture is fully clear.
    pub fn set_touchable(&self, _: Area) {}

    pub fn set_visible(&self, on: bool) {
        // SAFETY: our own window.
        unsafe { ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
    }

    /// Paints a frame and puts it on the screen, at its new place and size if that changed.
    pub fn present(&self, renderer: &SoftwareRenderer, area: Area) {
        let mut slot = self.canvas.borrow_mut();
        if !slot.as_ref().is_some_and(|c| (c.width, c.height) == (area.width, area.height)) {
            *slot = Canvas::new(area.width, area.height);
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
        }
        let Some(canvas) = slot.as_mut() else { return };
        renderer.render(canvas.pixels(), area.width as usize);
        renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
        let (at, size, from) =
            (POINT { x: area.x, y: area.y }, SIZE { cx: area.width, cy: area.height }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: our own window and bitmap; the structures live through the call.
        unsafe {
            GdiFlush();
            UpdateLayeredWindow(self.hwnd, null_mut(), &at, &size, canvas.dc, &from, 0, &blend, ULW_ALPHA);
        }
    }

    /// Handles everything that has arrived. False: time to quit.
    pub fn handle_events(&self, _: &Desktop) -> bool {
        // SAFETY: the usual message loop.
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_QUIT {
                    return false;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        true
    }

    /// Sleeps until something happens.
    pub fn wait(&self, limit: Option<Duration>) {
        let ms = limit.map_or(INFINITE_WAIT, |d| d.as_micros().div_ceil(1000).min(INFINITE_WAIT as u128 - 1) as u32);
        // SAFETY: waits for messages only, no handles.
        unsafe { MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }

    /// Waits until Windows has shown the last frame, so animations run at the screen's own pace.
    pub fn next_frame(&self) {
        // SAFETY: no arguments.
        if unsafe { DwmFlush() } < 0 {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let hwnd = self.hwnd as usize;
        // SAFETY: PostMessage may be called from any thread, also for a window that is gone.
        Arc::new(move || unsafe {
            PostMessageW(hwnd as HWND, WAKE, 0, 0);
        })
    }

    fn at(&self, l: LPARAM) -> LogicalPosition {
        let scale = self.window.scale_factor();
        LogicalPosition::new((l as i16) as f32 / scale, ((l >> 16) as i16) as f32 / scale)
    }

    /// Returns what the message asks for, or None for the default.
    fn message(&self, desktop: &Desktop, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let window = &self.window;
        let press = |button| WindowEvent::PointerPressed { position: self.at(l), button };
        let release = |button| WindowEvent::PointerReleased { position: self.at(l), button };
        match message {
            WAKE | WM_TIMER => desktop.turn(),
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            WM_MOUSEMOVE => {
                if !self.tracking.replace(true) {
                    let mut ask = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.hwnd,
                        dwHoverTime: 0,
                    };
                    // SAFETY: asks for one WM_MOUSELEAVE.
                    unsafe { TrackMouseEvent(&mut ask) };
                }
                window.dispatch_event(WindowEvent::PointerMoved { position: self.at(l) });
            }
            WM_MOUSELEAVE => {
                self.tracking.set(false);
                window.dispatch_event(WindowEvent::PointerExited);
            }
            WM_LBUTTONDOWN => window.dispatch_event(press(PointerEventButton::Left)),
            WM_LBUTTONUP => window.dispatch_event(release(PointerEventButton::Left)),
            WM_RBUTTONDOWN => window.dispatch_event(press(PointerEventButton::Right)),
            WM_RBUTTONUP => window.dispatch_event(release(PointerEventButton::Right)),
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: (l as i16) as i32, y: ((l >> 16) as i16) as i32 };
                // SAFETY: turns a place on the screen into one in our window.
                unsafe { ScreenToClient(self.hwnd, &mut p) };
                let scale = window.scale_factor();
                let delta_y = ((w >> 16) as i16) as f32 / WHEEL_DELTA as f32 * 60.0;
                let position = LogicalPosition::new(p.x as f32 / scale, p.y as f32 / scale);
                window.dispatch_event(WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y });
            }
            WM_DPICHANGED | WM_DISPLAYCHANGE => desktop.place(),
            WM_SETTINGCHANGE => {
                desktop.place();
                return None;
            }
            WM_CLOSE => return Some(0),
            _ => return None,
        }
        Some(0)
    }
}

const INFINITE_WAIT: u32 = u32::MAX;

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Cloned, so that nothing stays borrowed while the message is handled: handling it can send another one.
    let island = ISLAND.try_with(|i| i.try_borrow().ok().and_then(|i| i.clone())).ok().flatten();
    let answer = island.and_then(|d| {
        let native = d.native();
        (native.hwnd == hwnd).then(|| native.message(&d, message, w, l)).flatten()
    });
    // SAFETY: passes on exactly what Windows gave us.
    answer.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, message, w, l) })
}
