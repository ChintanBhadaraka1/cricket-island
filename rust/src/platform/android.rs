//! Android: the Java class `Core` calls in with touches and changes of the screen, and gets finished frames back.

use super::{Area, Item, Signal, desktop::Desktop};
use crate::app;
use jni::objects::{GlobalRef, JByteArray, JByteBuffer, JClass, JString, JValue};
use jni::sys::{jboolean, jfloat, jint};
use jni::{JNIEnv, JavaVM};
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType, SoftwareRenderer,
};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, PhysicalPosition};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// The size that the widest and the tallest view need, in logical pixels. A smaller screen gets a smaller island.
const WIDEST: f32 = 408.0;
const TALLEST: f32 = 440.0;
/// Shorter breaks of the screen don't need a new question about the score.
const NAP: Duration = Duration::from_secs(10);

struct Java {
    vm: JavaVM,
    core: GlobalRef,
    folder: PathBuf,
}
static JAVA: OnceLock<Java> = OnceLock::new();

#[derive(Clone, Copy, PartialEq)]
struct Screen {
    /// The part of the screen between the system's bars, in real pixels
    width: i32,
    height: i32,
    density: f32,
    dark: bool,
    calm: bool,
}

enum Event {
    Touch(i32, f32, f32),
    Screen,
    Signal(Signal),
}

struct Inbox {
    events: Vec<Event>,
    screen: Screen,
    /// When the screen was turned off. Nothing at all happens until it is on again.
    asleep: Option<Instant>,
    woken: bool,
    quit: bool,
}
static INBOX: Mutex<Inbox> = Mutex::new(Inbox {
    events: Vec::new(),
    screen: Screen { width: 1080, height: 2200, density: 2.75, dark: true, calm: false },
    asleep: None,
    woken: false,
    quit: false,
});
static NEWS: Condvar = Condvar::new();

fn inbox() -> MutexGuard<'static, Inbox> {
    INBOX.lock().unwrap_or_else(PoisonError::into_inner)
}
fn tell(change: impl FnOnce(&mut Inbox)) {
    change(&mut inbox());
    NEWS.notify_all();
}

/// Calls a static method of `Core`. An exception there is printed and otherwise ignored.
fn call<T>(what: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<T>) -> Option<T> {
    let java = JAVA.get()?;
    let mut env = java.vm.attach_current_thread().ok()?;
    let class: &JClass = java.core.as_obj().into();
    let done = env.with_local_frame(8, |env| what(env, class));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    done.ok()
}

pub struct Native {
    window: Rc<MinimalSoftwareWindow>,
    pixels: RefCell<Vec<PremultipliedRgbaColor>>,
    size: Cell<(i32, i32)>,
    last_frame: Cell<Option<Instant>>,
    notice: RefCell<[String; 3]>,
}

impl Native {
    pub fn open(window: Rc<MinimalSoftwareWindow>) -> Result<Self, String> {
        JAVA.get().ok_or("Core.run comes first")?;
        Ok(Self {
            window,
            pixels: RefCell::default(),
            size: Cell::default(),
            last_frame: Cell::default(),
            notice: RefCell::default(),
        })
    }
    pub fn attach(&self, _: &Desktop) {}
    pub fn raise(&self) {}
    pub fn set_tray(&self) {}
    /// Android gives the whole window to the island, so its room for the shadow is small (`room` in app.rs).
    pub fn set_touchable(&self, _: Area) {}

    pub fn scale(&self) -> f32 {
        let s = inbox().screen;
        let density = s.density.clamp(0.5, 6.0);
        let fits = |size: i32, need: f32| size as f32 / density / need;
        density * fits(s.width, WIDEST).min(fits(s.height, TALLEST)).clamp(0.4, 1.0)
    }
    pub fn free_area(&self) -> Area {
        let s = inbox().screen;
        Area { x: 0, y: 0, width: s.width, height: s.height }
    }

    pub fn set_visible(&self, on: bool) {
        call(|env, core| env.call_static_method(core, "visible", "(Z)V", &[JValue::Bool(on as jboolean)]).map(drop));
    }

    /// The notification shows the score and has the two most important entries of the menu.
    pub fn set_menu(&self, items: Vec<Item>) {
        let label = |wanted: u32| {
            items.iter().find_map(|i| match i {
                Item::Entry { id, label, .. } if *id == wanted => Some(label.clone()),
                _ => None,
            })
        };
        let labels = [app::menu::PAUSE, app::menu::HIDE].map(|id| label(id).unwrap_or_default());
        self.notify(|n| [n[1], n[2]] != [&labels[0], &labels[1]], |n| [n[1], n[2]] = labels.clone());
    }
    pub fn set_tip(&self, text: &str) {
        self.notify(|n| n[0] != text, |n| n[0] = text.into());
    }
    fn notify(&self, new: impl FnOnce([&String; 3]) -> bool, change: impl FnOnce(&mut [String; 3])) {
        let mut notice = self.notice.borrow_mut();
        if !new(notice.each_ref()) {
            return;
        }
        change(&mut notice);
        call(|env, core| {
            let [text, pause, hide] = [&notice[0], &notice[1], &notice[2]].map(|t| env.new_string(t));
            let (text, pause, hide) = (text?, pause?, hide?);
            let values = [JValue::Object(&text), JValue::Object(&pause), JValue::Object(&hide)];
            let kind = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
            env.call_static_method(core, "notice", kind, &values).map(drop)
        });
    }

    pub fn present(&self, renderer: &SoftwareRenderer, area: Area) {
        let mut pixels = self.pixels.borrow_mut();
        if self.size.replace((area.width, area.height)) != (area.width, area.height) {
            pixels.clear();
            pixels.resize((area.width * area.height) as usize, PremultipliedRgbaColor::default());
            pixels.shrink_to_fit();
            renderer.set_repaint_buffer_type(RepaintBufferType::NewBuffer);
        }
        renderer.render(&mut pixels, area.width as usize);
        renderer.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
        call(|env, core| {
            // SAFETY: Java only reads the buffer during this call, while `pixels` is borrowed.
            let bytes: JByteBuffer =
                unsafe { env.new_direct_byte_buffer(pixels.as_mut_ptr().cast(), pixels.len() * 4) }?;
            let [x, y, w, h] = [area.x, area.y, area.width, area.height].map(JValue::Int);
            env.call_static_method(core, "frame", "(Ljava/nio/ByteBuffer;IIII)V", &[(&bytes).into(), x, y, w, h])
                .map(drop)
        });
    }

    /// Handles everything that has arrived. False: the app should end.
    pub fn handle_events(&self, desktop: &Desktop) -> bool {
        let (events, quit) = {
            let mut i = inbox();
            i.woken = false;
            (std::mem::take(&mut i.events), i.quit)
        };
        for e in events {
            match e {
                Event::Touch(kind, x, y) => self.touch(kind, x, y),
                Event::Screen => {
                    desktop.place();
                    desktop.signal(Signal::Theme);
                }
                Event::Signal(s) => desktop.signal(s),
            }
        }
        !quit
    }

    fn touch(&self, kind: i32, x: f32, y: f32) {
        let position: LogicalPosition =
            PhysicalPosition::new(x as i32, y as i32).to_logical(self.window.scale_factor());
        let (left, right) = (PointerEventButton::Left, PointerEventButton::Right);
        let send = |e| self.window.dispatch_event(e);
        let moved = |position| WindowEvent::PointerMoved { position };
        match kind {
            // The first touch also counts as pointing at the island, which opens the card.
            0 => {
                send(moved(position));
                send(WindowEvent::PointerPressed { position, button: left });
            }
            1 => send(moved(position)),
            2 => send(WindowEvent::PointerReleased { position, button: left }),
            // A touch somewhere else closes the card.
            3 => send(WindowEvent::PointerExited),
            // A long press opens the menu. The finger lets go outside first, so nothing under it is clicked.
            4 => {
                let away = LogicalPosition::new(-99.0, -99.0);
                send(moved(away));
                send(WindowEvent::PointerReleased { position: away, button: left });
                send(moved(position));
                send(WindowEvent::PointerPressed { position, button: right });
                send(WindowEvent::PointerReleased { position, button: right });
            }
            _ => {}
        }
    }

    pub fn next_frame(&self) {
        let step = Duration::from_micros(16_600);
        let due = self.last_frame.get().map_or(Duration::ZERO, |t| step.saturating_sub(t.elapsed()));
        std::thread::sleep(due);
        // The screen can go off in the middle of an animation.
        let mut i = inbox();
        while i.asleep.is_some() && !i.quit {
            i = NEWS.wait(i).unwrap_or_else(PoisonError::into_inner);
        }
        drop(i);
        self.last_frame.set(Some(Instant::now()));
    }

    /// Waits until there is something to do. While the screen is off, that is only the end of the app.
    pub fn wait(&self, pause: Option<Duration>) {
        let until = pause.map(|p| Instant::now() + p);
        let mut i = inbox();
        while !i.quit {
            if i.asleep.is_some() {
                i = NEWS.wait(i).unwrap_or_else(PoisonError::into_inner);
            } else if i.woken || !i.events.is_empty() {
                return;
            } else if let Some(until) = until {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return;
                }
                i = NEWS.wait_timeout(i, left).unwrap_or_else(PoisonError::into_inner).0;
            } else {
                i = NEWS.wait(i).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    pub fn waker(&self) -> Arc<dyn Fn() + Send + Sync> {
        Arc::new(|| tell(|i| i.woken = true))
    }
}

// ---- What the other parts ask the system

pub fn dark() -> bool {
    inbox().screen.dark
}
pub fn reduced_motion() -> bool {
    inbox().screen.calm
}
pub fn accent() -> Option<(u8, u8, u8)> {
    None
}
pub fn config_folder() -> PathBuf {
    JAVA.get().map(|j| j.folder.clone()).unwrap_or_default()
}
pub fn starts_at_login() -> bool {
    false
}
pub fn set_starts_at_login(_: bool) {}
pub fn open_page(url: &str) {
    call(|env, core| {
        let url = env.new_string(url)?;
        env.call_static_method(core, "open", "(Ljava/lang/String;)V", &[JValue::Object(&url)]).map(drop)
    });
}

/// Loads a page with Android's own HTTPS: status, Retry-After and the page in one piece, as `Core.fetch` packs them.
pub fn fetch(url: &str, timeout: Duration) -> Result<Vec<u8>, String> {
    call(|env, core| {
        let url = env.new_string(url)?;
        let values = [JValue::Object(&url), JValue::Int(timeout.as_millis().min(120_000) as jint)];
        let bytes: JByteArray = env.call_static_method(core, "fetch", "(Ljava/lang/String;I)[B", &values)?.l()?.into();
        if bytes.is_null() { Ok(None) } else { env.convert_byte_array(bytes).map(Some) }
    })
    .flatten()
    .ok_or_else(|| "No connection".into())
}

// ---- What Java calls

/// Runs the island until it is quit. False: it could not start.
#[unsafe(no_mangle)]
pub extern "system" fn Java_local_cricket_island_Core_run(
    mut env: JNIEnv,
    class: JClass,
    folder: JString,
    demo: jboolean,
) -> jboolean {
    let prepared = (|| -> jni::errors::Result<Java> {
        let folder: String = env.get_string(&folder)?.into();
        Ok(Java { vm: env.get_java_vm()?, core: env.new_global_ref(class)?, folder: folder.into() })
    })();
    let Ok(java) = prepared else { return 0 };
    let _ = JAVA.set(java);
    std::panic::set_hook(Box::new(|why| {
        let why = why.to_string();
        call(|env, core| {
            let why = env.new_string(why)?;
            env.call_static_method(core, "failed", "(Ljava/lang/String;)V", &[JValue::Object(&why)]).map(drop)
        });
    }));
    match app::run(app::Options { demo: demo != 0 }) {
        Ok(()) => 1,
        Err(e) => {
            eprintln!("{e}");
            0
        }
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_local_cricket_island_Core_touch(_: JNIEnv, _: JClass, kind: jint, x: jfloat, y: jfloat) {
    tell(|i| i.events.push(Event::Touch(kind, x, y)));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_local_cricket_island_Core_screen(
    _: JNIEnv,
    _: JClass,
    width: jint,
    height: jint,
    density: jfloat,
    dark: jboolean,
    calm: jboolean,
) {
    let new = Screen { width: width.max(1), height: height.max(1), density, dark: dark != 0, calm: calm != 0 };
    tell(|i| {
        if i.screen != new {
            i.screen = new;
            i.events.push(Event::Screen);
        }
    });
}

/// 0 pause or resume, 1 hide or show, 2 the app was opened again, 3 the screen went off, 4 it is on, 5 the end
#[unsafe(no_mangle)]
pub extern "system" fn Java_local_cricket_island_Core_signal(_: JNIEnv, _: JClass, what: jint) {
    tell(|i| match what {
        0 => i.events.push(Event::Signal(Signal::PauseOrResume)),
        1 => i.events.push(Event::Signal(Signal::HideOrShow)),
        2 => i.events.push(Event::Signal(Signal::OpenedAgain)),
        3 => i.asleep = i.asleep.or(Some(Instant::now())),
        4 => {
            if i.asleep.take().is_some_and(|t| t.elapsed() > NAP) {
                i.events.push(Event::Signal(Signal::Woke));
            }
        }
        5 => i.quit = true,
        _ => {}
    });
}
