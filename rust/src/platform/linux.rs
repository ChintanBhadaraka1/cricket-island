//! Linux: a plain X11 window, which under Wayland runs through XWayland. Wayland itself doesn't let an app place its own
//! window or keep it on top.

use super::{Area, Item, Signal, bus, desktop::Bgra, desktop::Desktop};
use slint::LogicalPosition;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType, SoftwareRenderer};
use slint::platform::{PointerEventButton, WindowEvent};
use std::cell::{Cell, RefCell};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::{Event, randr::ConnectionExt as _, shape, xproto::*};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_WORKAREA, _NET_WM_NAME, _NET_WM_PID, _NET_WM_DESKTOP, UTF8_STRING,
        _NET_WM_WINDOW_TYPE, _NET_WM_WINDOW_TYPE_UTILITY,
        _NET_WM_STATE, _NET_WM_STATE_ABOVE, _NET_WM_STATE_SKIP_TASKBAR, _NET_WM_STATE_SKIP_PAGER, _NET_WM_STATE_STICKY,
        _MOTIF_WM_HINTS,
    }
}

thread_local! {
    /// Signals from other threads find the island here.
    static ISLAND: RefCell<Option<Desktop>> = const { RefCell::new(None) };
}

/// Passes a signal on to the island, from any thread.
pub fn send(what: Signal) {
    let _ = slint::invoke_from_event_loop(move || {
        // In a turn of its own, so the app isn't busy
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(d) = ISLAND.with_borrow(Clone::clone) {
                d.signal(what);
            }
        });
    });
}

pub struct Native {
    x: RustConnection,
    root: Window,
    win: Window,
    gc: Gcontext,
    depth: u8,
    atoms: Atoms,
    window: Rc<MinimalSoftwareWindow>,
    scale: f32,
    pixels: RefCell<Vec<Bgra>>,
    placed: Cell<Area>,
    wake_read: OwnedFd,
    wake_write: Arc<OwnedFd>,
    tray: RefCell<Option<bus::Tray>>,
    menu: RefCell<(Vec<Item>, String)>,
    /// The keys P and I on this keyboard
    keys: [u8; 2],
    compositor: Atom,
    raised: Cell<Option<Instant>>,
    shown: Cell<bool>,
    /// An event that `wait` found
    early: RefCell<Option<Event>>,
}

/// Logging out or shutting down asks the app to end. It leaves the event loop, which saves the settings.
static ENDED: AtomicBool = AtomicBool::new(false);
static END: AtomicI32 = AtomicI32::new(-1);

extern "C" fn end(_: libc::c_int) {
    ENDED.store(true, Ordering::SeqCst);
    // SAFETY: `write` is allowed in a signal handler.
    unsafe { libc::write(END.load(Ordering::SeqCst), [1u8].as_ptr().cast(), 1) };
}

type Fail<T> = Result<T, Box<dyn std::error::Error>>;

impl Native {
    pub fn open(window: Rc<MinimalSoftwareWindow>) -> Result<Self, String> {
        Self::create(window).map_err(|e| format!("Can't open a window. The island needs X11 or XWayland: {e}"))
    }

    fn create(window: Rc<MinimalSoftwareWindow>) -> Fail<Self> {
        let (x, number) = x11rb::connect(None)?;
        let screen = &x.setup().roots[number];
        let (root, root_visual, root_depth) = (screen.root, screen.root_visual, screen.root_depth);
        // A 32-bit visual gives see-through corners. Without one the island still works, on a plain background.
        let see_through = screen
            .allowed_depths
            .iter()
            .filter(|d| d.depth == 32)
            .flat_map(|d| &d.visuals)
            .find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xff_0000)
            .map(|v| v.visual_id);
        let (depth, visual) = see_through.map_or((root_depth, root_visual), |v| (32, v));
        let atoms = Atoms::new(&x)?.reply()?;
        let (win, colormap, gc) = (x.generate_id()?, x.generate_id()?, x.generate_id()?);
        x.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?;
        let events = EventMask::EXPOSURE
            | EventMask::POINTER_MOTION
            | EventMask::BUTTON_PRESS
            | EventMask::BUTTON_RELEASE
            | EventMask::ENTER_WINDOW
            | EventMask::LEAVE_WINDOW
            | EventMask::VISIBILITY_CHANGE;
        let look = CreateWindowAux::new()
            .border_pixel(0)
            .colormap(colormap)
            .bit_gravity(Gravity::STATIC) // keep what is on screen while the window grows
            .event_mask(events);
        x.create_window(depth, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &look)?;
        x.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;

        let atom = AtomEnum::ATOM;
        x.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"Cricket Island")?;
        x.change_property8(PropMode::REPLACE, win, atoms._NET_WM_NAME, atoms.UTF8_STRING, b"Cricket Island")?;
        x.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"cricket-island\0cricket-island\0",
        )?;
        x.change_property32(PropMode::REPLACE, win, atoms._NET_WM_PID, AtomEnum::CARDINAL, &[std::process::id()])?;
        x.change_property32(PropMode::REPLACE, win, atoms._NET_WM_DESKTOP, AtomEnum::CARDINAL, &[u32::MAX])?;
        x.change_property32(
            PropMode::REPLACE,
            win,
            atoms._NET_WM_WINDOW_TYPE,
            atom,
            &[atoms._NET_WM_WINDOW_TYPE_UTILITY],
        )?;
        let state = [
            atoms._NET_WM_STATE_ABOVE,
            atoms._NET_WM_STATE_SKIP_TASKBAR,
            atoms._NET_WM_STATE_SKIP_PAGER,
            atoms._NET_WM_STATE_STICKY,
        ];
        x.change_property32(PropMode::REPLACE, win, atoms._NET_WM_STATE, atom, &state)?;
        x.change_property32(PropMode::REPLACE, win, atoms._MOTIF_WM_HINTS, atoms._MOTIF_WM_HINTS, &[2, 0, 0, 0, 0])?;
        // WM_HINTS: never take the keyboard
        x.change_property32(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_HINTS,
            AtomEnum::WM_HINTS,
            &[1, 0, 0, 0, 0, 0, 0, 0, 0],
        )?;
        let scale = x11rb::resource_manager::new_from_default(&x)
            .ok()
            .and_then(|db| db.get_value::<f32>("Xft.dpi", "").ok().flatten())
            .map_or(1.0, |dpi| (dpi / 96.0).clamp(0.75, 4.0));
        // Told when panels move, or when the screen changes
        x.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE))?;
        x.randr_select_input(root, x11rb::protocol::randr::NotifyMask::SCREEN_CHANGE)?;
        let keys = grab_keys(&x, root).unwrap_or_default();
        let compositor = x.intern_atom(false, format!("_NET_WM_CM_S{number}").as_bytes())?.reply()?.atom;
        x.flush()?;

        let mut ends = [0; 2];
        // SAFETY: pipe2 fills in the two descriptors, which are owned from here on.
        let (wake_read, wake_write) = unsafe {
            if libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) != 0 {
                return Err(std::io::Error::last_os_error().into());
            }
            (OwnedFd::from_raw_fd(ends[0]), Arc::new(OwnedFd::from_raw_fd(ends[1])))
        };
        END.store(wake_write.as_raw_fd(), Ordering::SeqCst);
        // SAFETY: `end` only does what is allowed in a signal handler.
        unsafe {
            libc::signal(libc::SIGTERM, end as *const () as libc::sighandler_t);
            libc::signal(libc::SIGINT, end as *const () as libc::sighandler_t);
        }
        Ok(Self {
            x,
            root,
            win,
            gc,
            depth,
            atoms,
            window,
            scale,
            pixels: RefCell::default(),
            placed: Cell::default(),
            wake_read,
            wake_write,
            tray: RefCell::default(),
            menu: RefCell::default(),
            keys,
            compositor,
            raised: Cell::default(),
            shown: Cell::default(),
            early: RefCell::default(),
        })
    }

    pub fn attach(&self, desktop: &Desktop) {
        ISLAND.set(Some(desktop.clone()));
    }

    pub fn raise(&self) {
        self.raised.set(Some(Instant::now()));
        let _ = self.x.configure_window(self.win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = self.x.flush();
    }

    pub fn set_tray(&self) {
        self.tray.replace(Some(bus::Tray::open()));
        bus::watch();
    }
    fn show_tray(&self) {
        if let Some(t) = self.tray.borrow().as_ref() {
            let (items, tip) = self.menu.borrow().clone();
            t.show(items, tip);
        }
    }
    pub fn set_tip(&self, text: &str) {
        self.menu.borrow_mut().1 = text.into();
        self.show_tray();
    }
    pub fn set_menu(&self, items: Vec<Item>) {
        self.menu.borrow_mut().0 = items;
        self.show_tray();
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The main screen without panels and docks.
    pub fn free_area(&self) -> Area {
        self.find_area().unwrap_or(Area { x: 0, y: 0, width: 1280, height: 720 })
    }

    fn find_area(&self) -> Fail<Area> {
        let whole = self.x.get_geometry(self.root)?.reply()?;
        let mut area = Area { x: 0, y: 0, width: whole.width.into(), height: whole.height.into() };
        if let Ok(found) = self.x.randr_get_monitors(self.root, true)?.reply()
            && let Some(m) = found.monitors.iter().find(|m| m.primary).or(found.monitors.first())
        {
            area = Area { x: m.x.into(), y: m.y.into(), width: m.width.into(), height: m.height.into() };
        }
        let work =
            self.x.get_property(false, self.root, self.atoms._NET_WORKAREA, AtomEnum::CARDINAL, 0, 4)?.reply()?;
        if let Some(v) = work.value32().map(|v| v.map(|n| n as i32).collect::<Vec<_>>())
            && let [x, y, w, h] = v[..]
        {
            let (left, top) = (area.x.max(x), area.y.max(y));
            let (right, bottom) = ((area.x + area.width).min(x + w), (area.y + area.height).min(y + h));
            if right - left > 200 && bottom - top > 200 {
                area = Area { x: left, y: top, width: right - left, height: bottom - top };
            }
        }
        Ok(area)
    }

    pub fn set_visible(&self, on: bool) {
        self.shown.set(on);
        let _ = if on { self.x.map_window(self.win) } else { self.x.unmap_window(self.win) };
        self.placed.set(Area::default());
        let _ = self.x.flush();
        if on {
            // At login the window manager starts at the same time, and can forget about a new window until something
            // else happens. So look a few times whether the window is really there.
            for ms in [300, 1000, 2500] {
                slint::Timer::single_shot(Duration::from_millis(ms), || {
                    if let Some(d) = ISLAND.with_borrow(Clone::clone) {
                        d.native().ask_again();
                    }
                });
            }
        }
    }

    fn ask_again(&self) {
        let state = self.x.get_window_attributes(self.win).ok().and_then(|c| c.reply().ok()).map(|a| a.map_state);
        if self.shown.get() && state != Some(MapState::VIEWABLE) {
            let _ = self.x.map_window(self.win);
            self.placed.set(Area::default());
            self.window.request_redraw();
            let _ = self.x.flush();
        }
    }

    /// Paints a frame, and moves the window along with it if needed.
    pub fn present(&self, renderer: &SoftwareRenderer, area: Area) {
        let count = (area.width * area.height) as usize;
        let mut pixels = self.pixels.borrow_mut();
        let moved = self.placed.replace(area) != area;
        if moved || pixels.len() != count {
            pixels.clear();
            pixels.resize(count, Bgra(0));
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
        }
        renderer.render(&mut pixels, area.width as usize);
        renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
        if !self.has_compositor() {
            self.cut_out(&pixels, area);
        }
        if let Err(e) = self.send(&pixels, area, moved) {
            eprintln!("Can't paint: {e}");
        }
    }

    fn has_compositor(&self) -> bool {
        let owner = self.x.get_selection_owner(self.compositor).ok().and_then(|c| c.reply().ok());
        owner.is_some_and(|o| o.owner != x11rb::NONE)
    }

    /// Without a compositor nothing is see-through, so cut the window to the island, row by row.
    fn cut_out(&self, pixels: &[Bgra], area: Area) {
        let solid = |p: &Bgra| p.0 >> 24 > 150;
        let rows: Vec<Rectangle> = pixels
            .chunks_exact(area.width as usize)
            .enumerate()
            .filter_map(|(y, row)| {
                let (from, to) = (row.iter().position(solid)?, row.iter().rposition(solid)?);
                Some(Rectangle { x: from as i16, y: y as i16, width: (to - from + 1) as u16, height: 1 })
            })
            .collect();
        let (set, kind) = (shape::SO::SET, shape::SK::BOUNDING);
        let _ =
            shape::ConnectionExt::shape_rectangles(&self.x, set, kind, ClipOrdering::YX_BANDED, self.win, 0, 0, &rows);
    }

    fn send(&self, pixels: &[Bgra], area: Area, moved: bool) -> Fail<()> {
        if moved {
            let to = ConfigureWindowAux::new().x(area.x).y(area.y).width(area.width as u32).height(area.height as u32);
            self.x.configure_window(self.win, &to)?;
        }
        // SAFETY: Bgra is a u32 without padding, and every u32 is four valid bytes.
        let bytes = unsafe { std::slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), pixels.len() * 4) };
        let line = area.width as usize * 4;
        let lines = ((self.x.maximum_request_bytes() - 64) / line).max(1);
        for (n, part) in bytes.chunks(line * lines).enumerate() {
            let (y, h) = ((n * lines) as i16, (part.len() / line) as u16);
            self.x.put_image(
                ImageFormat::Z_PIXMAP,
                self.win,
                self.gc,
                area.width as u16,
                h,
                0,
                y,
                0,
                self.depth,
                part,
            )?;
        }
        self.x.flush()?;
        Ok(())
    }

    /// Only this part of the window takes the pointer; around it, clicks reach the app behind.
    pub fn set_touchable(&self, part: Area) {
        let r = Rectangle { x: part.x as i16, y: part.y as i16, width: part.width as u16, height: part.height as u16 };
        let _ = shape::ConnectionExt::shape_rectangles(
            &self.x,
            shape::SO::SET,
            shape::SK::INPUT,
            ClipOrdering::UNSORTED,
            self.win,
            0,
            0,
            &[r],
        );
        let _ = self.x.flush();
    }

    /// Handles everything that has arrived. False: the display is gone.
    pub fn handle_events(&self, desktop: &Desktop) -> bool {
        let mut bin = [0u8; 64];
        // SAFETY: reads into a buffer of the given size from a descriptor we own.
        while unsafe { libc::read(self.wake_read.as_raw_fd(), bin.as_mut_ptr().cast(), bin.len()) } > 0 {}
        if ENDED.load(Ordering::SeqCst) {
            return false;
        }
        let early = self.early.take();
        if let Some(e) = early {
            self.handle(e, desktop);
        }
        loop {
            match self.x.poll_for_event() {
                Ok(Some(e)) => self.handle(e, desktop),
                Ok(None) => return true,
                Err(_) => return false,
            }
        }
    }

    fn at(&self, x: i16, y: i16) -> LogicalPosition {
        LogicalPosition::new(x as f32 / self.scale, y as f32 / self.scale)
    }

    fn handle(&self, event: Event, desktop: &Desktop) {
        let window = &self.window;
        match event {
            Event::Expose(e) if e.count == 0 => {
                self.placed.set(Area::default());
                window.request_redraw();
            }
            Event::MotionNotify(e) => {
                window.dispatch_event(WindowEvent::PointerMoved { position: self.at(e.event_x, e.event_y) });
            }
            // Also comes, right after a leave, when the window changes under a pointer that stands still
            Event::EnterNotify(e) => {
                window.dispatch_event(WindowEvent::PointerMoved { position: self.at(e.event_x, e.event_y) });
            }
            Event::LeaveNotify(e) if e.mode == NotifyMode::NORMAL || e.mode == NotifyMode::UNGRAB => {
                window.dispatch_event(WindowEvent::PointerExited);
            }
            Event::KeyPress(e) if e.detail == self.keys[0] => desktop.signal(Signal::PauseOrResume),
            Event::KeyPress(e) if e.detail == self.keys[1] => desktop.signal(Signal::HideOrShow),
            Event::PropertyNotify(e) if e.atom == self.atoms._NET_WORKAREA => desktop.place(),
            Event::RandrScreenChangeNotify(_) => desktop.place(),
            // Another window covers the island: claim the top again, but don't fight over it
            Event::VisibilityNotify(e) if e.state != Visibility::UNOBSCURED => {
                if self.raised.get().is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    self.raise();
                }
            }
            Event::ButtonPress(e) => {
                let position = self.at(e.event_x, e.event_y);
                let step = |delta_y| WindowEvent::PointerScrolled { position, delta_x: 0.0, delta_y };
                match e.detail {
                    4 => window.dispatch_event(step(60.0)),
                    5 => window.dispatch_event(step(-60.0)),
                    n => {
                        if let Some(button) = button(n) {
                            window.dispatch_event(WindowEvent::PointerPressed { position, button });
                        }
                    }
                }
            }
            Event::ButtonRelease(e) => {
                if let Some(button) = button(e.detail) {
                    let position = self.at(e.event_x, e.event_y);
                    window.dispatch_event(WindowEvent::PointerReleased { position, button });
                }
            }
            _ => {}
        }
    }

    /// Sleeps until something happens.
    pub fn wait(&self, limit: Option<Duration>) {
        if self.x.flush().is_err() {
            return;
        }
        // While we waited for an answer, events may have been read already. The connection is quiet then, so look here
        // first, or they would lie there until something else happens.
        if let Ok(Some(e)) = self.x.poll_for_event() {
            self.early.replace(Some(e));
            return;
        }
        let watch = |fd: RawFd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let mut fds = [watch(self.x.stream().as_raw_fd()), watch(self.wake_read.as_raw_fd())];
        let ms = limit.map_or(-1, |d| d.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32);
        // SAFETY: the array lives through the call.
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) };
    }

    pub fn next_frame(&self) {
        std::thread::sleep(Duration::from_millis(14));
    }

    pub fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        let end = self.wake_write.clone();
        // SAFETY: writes one byte to a descriptor that the closure keeps open. A full pipe wakes the loop as well.
        Arc::new(move || unsafe {
            libc::write(end.as_raw_fd(), [1u8].as_ptr().cast(), 1);
        })
    }
}

/// Asks for Ctrl+Alt+P and Ctrl+Alt+I in every app, also with Caps Lock or Num Lock on. Returns the codes of both keys.
fn grab_keys(x: &RustConnection, root: Window) -> Fail<[u8; 2]> {
    let (low, high) = (x.setup().min_keycode, x.setup().max_keycode);
    let map = x.get_keyboard_mapping(low, high - low + 1)?.reply()?;
    let per_key = (map.keysyms_per_keycode as usize).max(1);
    let code = |sym: u32| {
        let at = map.keysyms.chunks(per_key).position(|k| k.contains(&sym));
        at.map_or(0, |i| low + i as u8)
    };
    let keys = [code('p' as u32), code('i' as u32)];
    for key in keys.into_iter().filter(|k| *k != 0) {
        for locks in [ModMask::default(), ModMask::LOCK, ModMask::M2, ModMask::LOCK | ModMask::M2] {
            let with = ModMask::CONTROL | ModMask::M1 | locks;
            // If another app has the shortcut already, it just doesn't work here.
            x.grab_key(false, root, with, key, GrabMode::ASYNC, GrabMode::ASYNC)?.ignore_error();
        }
    }
    Ok(keys)
}

fn button(n: u8) -> Option<PointerEventButton> {
    match n {
        1 => Some(PointerEventButton::Left),
        2 => Some(PointerEventButton::Middle),
        3 => Some(PointerEventButton::Right),
        _ => None,
    }
}

// ---- Settings of the system

pub fn dark() -> bool {
    bus::wishes().dark
}
pub fn accent() -> Option<(u8, u8, u8)> {
    bus::wishes().accent
}
pub fn reduced_motion() -> bool {
    bus::wishes().calm
}

pub fn config_folder() -> std::path::PathBuf {
    let own = std::env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()).map(std::path::PathBuf::from);
    own.or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
}

pub fn open_page(url: &str) {
    if url.starts_with("https://")
        && let Ok(mut child) = std::process::Command::new("xdg-open").arg(url).spawn()
    {
        std::thread::spawn(move || child.wait());
    }
}

/// The desktop starts what has a file in this folder.
fn startup_file() -> std::path::PathBuf {
    config_folder().join("autostart").join("cricket-island-rust.desktop")
}
pub fn starts_at_login() -> bool {
    startup_file().exists()
}
pub fn set_starts_at_login(on: bool) {
    let file = startup_file();
    let done = if on { write_startup(&file) } else { std::fs::remove_file(&file) };
    if let Err(e) = done {
        eprintln!("Can't change the start at login: {e}");
    }
}
fn write_startup(file: &std::path::Path) -> std::io::Result<()> {
    // An AppImage runs from a temporary place, so use the file that was opened.
    let own = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from);
    let exe = own.map_or_else(std::env::current_exe, Ok)?;
    std::fs::create_dir_all(file.parent().unwrap_or(std::path::Path::new(".")))?;
    std::fs::write(file, startup_entry(&exe.to_string_lossy()))
}
fn startup_entry(exe: &str) -> String {
    let mut quoted = String::new();
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' | '\\' => quoted.extend(['\\', '\\', c]),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    // TryExec: the desktop skips this file once the app has been removed
    format!(
        "[Desktop Entry]\nType=Application\nName=Cricket Island\nExec=\"{quoted}\"\nTryExec={exe}\nIcon=cricket-island-rust\nTerminal=false\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_startup_file_quotes_the_path() {
        let text = startup_entry("/home/a b/100%/$x");
        assert!(text.contains("Exec=\"/home/a b/100%%/\\\\$x\"\n"), "{text}");
    }
}
