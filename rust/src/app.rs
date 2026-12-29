//! Puts the parts together: the core decides, the view shows, threads ask the network, and Slint's timers wake us up.

use crate::core::{Core, Host, Job, News};
use crate::platform::{self, Desktop, Item, Signal, Stage, Vertical};
#[cfg(not(phone))]
use crate::score::api::SOURCES;
use crate::score::api::{Api, Source};
use crate::settings::{self, LOOKS, Look, MODES, POSITIONS, Settings};
use crate::view::{Later, SETTLE, View};
use crate::{Island, Theme, net::Internet};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    core: Core,
    parts: Parts,
}

/// Everything around the core.
struct Parts {
    api: Arc<Api>,
    view: View,
    desktop: Desktop,
    folder: PathBuf,
    settings: Settings,
    stage: Stage,
    wake: Timer,
    moment: Timer,
    clock: Timer,
    hover: Timer,
    settle: Timer,
    stuck: Timer,
    save: Timer,
}

/// Does something with the app. If the app is busy right now, it happens in the next turn of the event loop.
fn with(job: impl FnOnce(&mut Core, &mut Parts) + 'static) {
    let left = APP.with(|slot| match slot.try_borrow_mut() {
        Ok(mut app) => {
            if let Some(a) = app.as_mut() {
                job(&mut a.core, &mut a.parts);
            }
            None
        }
        Err(_) => Some(job),
    });
    if let Some(job) = left {
        Timer::single_shot(Duration::ZERO, move || with(job));
    }
}

/// The same from another thread.
fn with_later(job: impl FnOnce(&mut Core, &mut Parts) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with(job));
}

impl Host for Parts {
    fn tell(&mut self, news: News) {
        let later = self.view.tell(news, self.api.now());
        self.later(later);
        if !self.view.ui.get_busy() {
            self.stuck.stop();
        }
        #[cfg(phone)]
        self.desktop.set_tip(&self.view.summary());
        self.keep_time();
    }

    fn start(&mut self, job: Job) {
        let api = self.api.clone();
        std::thread::spawn(move || match job {
            Job::List { session } => {
                let answer = api.list(|part| with_later(move |core, p| core.partly_listed(p, session, part)));
                with_later(move |core, p| core.listed(p, session, answer));
            }
            Job::Score { session, chosen } => {
                let answer = api.score(&mut chosen.lock().unwrap_or_else(PoisonError::into_inner));
                with_later(move |core, p| core.scored(p, session, answer));
            }
        });
    }

    fn wake_in(&mut self, ms: Option<i64>) {
        match ms {
            Some(ms) => {
                let after = Duration::from_millis(ms.max(1) as u64);
                self.wake.start(TimerMode::SingleShot, after, || with(|core, p| core.due(p)));
            }
            None => self.wake.stop(),
        }
    }

    fn show_window(&mut self, on: bool) {
        if !on {
            self.hover.stop();
            self.view.set_hover(false, self.api.now());
            self.keep_time();
        }
        self.desktop.set_visible(on);
    }

    /// Saves in a while, so that following a match doesn't write to the disk after every ball.
    fn changed(&mut self, soon: bool) {
        if soon || !self.save.running() {
            let wait = Duration::from_secs(if soon { 1 } else { 60 });
            self.save.start(TimerMode::SingleShot, wait, || with(|core, p| p.save_now(core)));
        }
    }
}

impl Parts {
    fn later(&mut self, later: Later) {
        if let Later::NextMoment(ms) = later {
            self.moment.start(TimerMode::SingleShot, Duration::from_millis(ms), || {
                with(|_, p| {
                    let later = p.view.next_moment();
                    p.later(later);
                });
            });
        }
    }

    /// "4s ago" only counts while someone is looking at it.
    fn keep_time(&mut self) {
        if self.view.needs_clock() != self.clock.running() {
            if self.clock.running() {
                self.clock.stop();
            } else {
                self.clock.start(TimerMode::Repeated, Duration::from_secs(1), || {
                    with(|_, p| p.view.tick(p.api.now()));
                });
            }
        }
    }

    /// A short wait keeps the card from flashing up when the pointer only passes by.
    fn hovered(&mut self, on: bool) {
        if on == self.view.hovering() {
            return self.hover.stop();
        }
        let wait = Duration::from_millis(if on { 90 } else { 200 });
        self.hover.start(TimerMode::SingleShot, wait, move || {
            with(move |_, p| {
                let later = p.view.set_hover(on, p.api.now());
                p.later(later);
                p.keep_time();
            });
        });
    }

    /// The island is going to another size: the window grows at once, and shrinks when the movement is over.
    fn resized(&mut self) {
        let want = self.wanted();
        let most =
            Stage { width: self.stage.width.max(want.width), height: self.stage.height.max(want.height), ..want };
        self.set_stage(most);
        self.settle.start(TimerMode::SingleShot, SETTLE, || {
            with(|_, p| {
                let want = p.wanted();
                p.set_stage(want);
            });
        });
    }
    fn wanted(&self) -> Stage {
        let ui = &self.view.ui;
        let room = ui.get_room();
        Stage {
            width: ui.get_want_w() + room * 2.0,
            height: ui.get_want_h() + room * 2.0,
            room,
            v: self.settings.v,
            h: self.settings.h,
        }
    }
    fn set_stage(&mut self, stage: Stage) {
        self.stage = stage;
        self.desktop.set_stage(stage);
    }

    fn save_now(&mut self, core: &Core) {
        self.save.stop();
        self.settings.last.clone_from(&core.last);
        self.settings.usage = self.api.usage();
        if let Err(e) = self.settings.save(&self.folder) {
            eprintln!("Can't save the settings: {e}");
        }
        #[cfg(not(phone))]
        self.show_calls();
    }

    #[cfg(not(phone))]
    fn show_calls(&self) {
        let calls = |s: Source| format!("{}: {} calls today", s.label(), self.settings.usage[s as usize].count);
        self.desktop.set_tip(&format!("Cricket Island\n{}", SOURCES.map(calls).join("\n")));
    }

    /// Takes over the theme, the accent colour and the wish for less movement.
    fn apply_look(&self) {
        let theme = self.view.ui.global::<Theme>();
        theme.set_dark(match self.settings.look {
            Look::System => platform::dark(),
            Look::Dark => true,
            Look::Light => false,
        });
        if let Some((r, g, b)) = platform::accent() {
            theme.set_accent(slint::Color::from_rgb_u8(r, g, b));
        }
        theme.set_calm(platform::reduced_motion());
        theme.set_see_through(self.settings.glass && self.desktop.sees_behind());
    }
    fn apply_place(&mut self) {
        self.view.ui.set_at_bottom(self.settings.v == Vertical::Bottom);
        let want = self.wanted();
        self.set_stage(want);
    }

    /// The menu as it should be now.
    fn show_menu(&self, core: &Core) {
        let entry = |id, label: &str, keys| Item::Entry { id, label: label.into(), keys };
        let choice = |label: &str, options| Item::Choice { label: label.into(), options };
        #[cfg(not(phone))]
        let login = if cfg!(windows) { "Start with Windows" } else { "Start when I log in" };
        let place = self.settings.position();
        let items = vec![
            entry(menu::MATCH, "Choose match", ""),
            entry(menu::PAUSE, if core.paused { "Resume" } else { "Pause" }, "Ctrl+Alt+P"),
            entry(menu::HIDE, if core.hidden { "Show island" } else { "Hide island" }, "Ctrl+Alt+I"),
            choice(
                "Score source",
                (menu::SOURCE..).zip(MODES).map(|(id, m)| (id, m.2.into(), m.0 == self.settings.mode)).collect(),
            ),
            choice("Position", (menu::PLACE..).zip(POSITIONS).map(|(id, p)| (id, p.1.into(), p.0 == place)).collect()),
            choice(
                "Theme",
                (menu::LOOK..).zip(LOOKS).map(|(id, l)| (id, l.2.into(), l.0 == self.settings.look)).collect(),
            ),
            #[cfg(windows)]
            Item::Tick {
                id: menu::GLASS,
                label: "Live glass blur (island stays out of screenshots)".into(),
                on: self.settings.glass,
            },
            entry(menu::REFRESH, "Refresh now", ""),
            entry(menu::DEMO, "Play demo", ""),
            Item::Line,
            #[cfg(not(phone))]
            Item::Tick { id: menu::LOGIN, label: login.into(), on: platform::starts_at_login() },
            entry(menu::ESPN, "Scores from ESPN", ""),
            entry(menu::SPORTSCORE, "Powered by SportScore", ""),
            entry(menu::SLINT, "Made with Slint", ""),
            entry(menu::QUIT, "Quit", ""),
        ];
        self.view.set_menu(&items);
        self.desktop.set_menu(items);
    }

    /// The Refresh button, also from the menu.
    fn refresh(&mut self, core: &mut Core) {
        self.view.checking();
        self.stuck.start(TimerMode::SingleShot, Duration::from_secs(20), || with(|_, p| p.view.still_checking()));
        core.refresh(self);
    }

    fn signal(&mut self, core: &mut Core, what: Signal) {
        match what {
            Signal::Menu(id) => self.chosen(core, id),
            Signal::HideOrShow => core.toggle_hidden(self),
            Signal::PauseOrResume => core.toggle_paused(self),
            Signal::Woke => core.woke(self),
            Signal::Theme => self.apply_look(),
            Signal::OpenedAgain => {
                if core.hidden {
                    core.toggle_hidden(self);
                }
                self.desktop.raise();
                self.view.hello();
            }
        }
        self.show_menu(core);
    }

    fn chosen(&mut self, core: &mut Core, id: u32) {
        let at = |from: u32| (id - from) as usize;
        match id {
            menu::MATCH => core.leave(self),
            menu::PAUSE => core.toggle_paused(self),
            menu::HIDE => core.toggle_hidden(self),
            menu::REFRESH => self.refresh(core),
            menu::DEMO => core.play_demo(self),
            menu::LOGIN => platform::set_starts_at_login(!platform::starts_at_login()),
            #[cfg(windows)]
            menu::GLASS => {
                self.settings.glass = !self.settings.glass;
                self.apply_look();
                self.desktop.set_glass(self.settings.glass);
            }
            menu::ESPN => platform::open_page(Source::Espn.home()),
            menu::SPORTSCORE => platform::open_page(Source::SportScore.home()),
            menu::SLINT => platform::open_page("https://slint.dev/"),
            menu::QUIT => quit(),
            menu::SOURCE..menu::PLACE => {
                if let Some(m) = MODES.get(at(menu::SOURCE)) {
                    self.settings.mode = m.0;
                    core.set_mode(self, m.0);
                }
            }
            menu::PLACE..menu::LOOK => {
                if let Some((v, h)) = POSITIONS.get(at(menu::PLACE)).and_then(|p| platform::position(p.0)) {
                    (self.settings.v, self.settings.h) = (v, h);
                    self.apply_place();
                }
            }
            menu::LOOK.. => {
                if let Some(l) = LOOKS.get(at(menu::LOOK)) {
                    self.settings.look = l.0;
                    self.apply_look();
                }
            }
            _ => {}
        }
        self.save_now(core);
    }
}

/// Numbers of the menu's entries.
pub mod menu {
    pub const MATCH: u32 = 1;
    pub const PAUSE: u32 = 2;
    pub const HIDE: u32 = 3;
    pub const REFRESH: u32 = 4;
    pub const DEMO: u32 = 5;
    pub const LOGIN: u32 = 6;
    pub const ESPN: u32 = 7;
    pub const SPORTSCORE: u32 = 8;
    pub const SLINT: u32 = 9;
    pub const QUIT: u32 = 10;
    #[cfg(windows)]
    pub const GLASS: u32 = 11;
    pub const SOURCE: u32 = 100;
    pub const PLACE: u32 = 200;
    pub const LOOK: u32 = 300;
}

fn quit() {
    let _ = slint::quit_event_loop();
}

/// Things the person does on the island. They can all change the menu.
fn act(job: impl FnOnce(&mut Core, &mut Parts) + 'static) {
    with(|core, p| {
        job(core, p);
        p.show_menu(core);
    });
}

pub struct Options {
    pub demo: bool,
}

pub fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let folder = settings::folder();
    #[cfg(not(phone))]
    let Some(only) = platform::single::claim(&folder) else { return Ok(()) };
    #[cfg(not(phone))]
    let _only = only.listen(|| with_later(|core, p| p.signal(core, Signal::OpenedAgain)));
    let settings = Settings::load(&folder);
    // Version 1 or a moved program may have left another path there.
    if std::env::var_os("ISLAND_PROFILE").is_none() && platform::starts_at_login() {
        platform::set_starts_at_login(true);
    }
    let desktop = Desktop::install()?;
    desktop.listen(|what| with(move |core, p| p.signal(core, what)));
    let ui = Island::new()?;
    #[cfg(phone)]
    ui.set_room(8.0);
    if cfg!(windows) {
        ui.global::<Theme>().set_font("Segoe UI".into());
    }

    ui.on_hovered(|on| with(move |_, p| p.hovered(on)));
    ui.on_resized(|| with(|_, p| p.resized()));
    ui.on_refresh(|| act(|core, p| p.refresh(core)));
    ui.on_pause(|| act(|core, p| core.toggle_paused(p)));
    ui.on_matches(|| act(|core, p| core.leave(p)));
    ui.on_put_away(|| act(|core, p| core.toggle_hidden(p)));
    ui.on_demo(|| act(|core, p| core.play_demo(p)));
    ui.on_quit(quit);
    #[cfg(windows)]
    ui.on_menu(|| with(|_, p| p.desktop.open_menu()));
    #[cfg(not(windows))]
    ui.on_menu(|| with(|_, p| p.view.show_menu(true)));
    ui.on_chosen(|id| {
        act(move |core, p| {
            // Settings can be changed several times; everything else closes the menu.
            if id < menu::SOURCE as i32 && id != menu::LOGIN as i32 {
                p.view.show_menu(false);
            }
            p.chosen(core, id.max(0) as u32);
        });
    });
    ui.on_pick(|i| {
        act(move |core, p| match p.api.known().get(i.max(0) as usize) {
            Some(entry) => core.choose(p, entry),
            None => core.pick(p),
        });
    });
    ui.on_credit(|| {
        with(|core, p| platform::open_page(&core.credit_page(p.view.source().unwrap_or(Source::SportScore))));
    });

    let api = Arc::new(Api::new(Arc::new(Internet::new()), settings.usage, settings.mode));
    let core = Core::new(api.clone(), settings.mode, settings.last.clone());
    ui.show()?;
    let parts = Parts {
        api,
        view: View::new(ui),
        desktop,
        folder,
        settings,
        stage: Stage::default(),
        wake: Timer::default(),
        moment: Timer::default(),
        clock: Timer::default(),
        hover: Timer::default(),
        settle: Timer::default(),
        stuck: Timer::default(),
        save: Timer::default(),
    };
    APP.set(Some(App { core, parts }));
    with(move |core, p| {
        p.apply_look();
        if options.demo {
            core.play_demo(p)
        } else {
            core.begin(p)
        }
        p.apply_place();
        #[cfg(windows)]
        p.desktop.set_glass(p.settings.glass);
        p.desktop.set_visible(true);
        p.desktop.set_tray();
        p.show_menu(core);
    });
    slint::run_event_loop_until_quit()?;
    with(|core, p| p.save_now(core));
    APP.set(None);
    Ok(())
}
