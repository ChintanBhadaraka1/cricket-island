//! Puts the parts together: the core decides, the view shows, threads ask the network, and Slint's timers wake us up.

use crate::core::{Core, Host, Job, News};
use crate::platform::{Desktop, Horizontal, Stage, Vertical};
use crate::score::api::{Api, Mode, Source};
use crate::view::{Later, SETTLE, View};
use crate::{Island, Theme, net::Internet};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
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
    place: (Vertical, Horizontal),
    stage: Stage,
    wake: Timer,
    moment: Timer,
    clock: Timer,
    hover: Timer,
    settle: Timer,
    stuck: Timer,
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

    fn changed(&mut self) {}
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
            v: self.place.0,
            h: self.place.1,
        }
    }
    fn set_stage(&mut self, stage: Stage) {
        self.stage = stage;
        self.desktop.set_stage(stage);
    }

    fn open(&self, page: &str) {
        eprintln!("open {page}");
    }
}

pub struct Options {
    pub place: (Vertical, Horizontal),
    pub demo: bool,
    pub dark: bool,
}

pub fn run(options: Options) -> Result<(), Box<dyn std::error::Error>> {
    let desktop = Desktop::install()?;
    let ui = Island::new()?;
    let theme = ui.global::<Theme>();
    theme.set_dark(options.dark);
    ui.set_at_bottom(options.place.0 == Vertical::Bottom);

    ui.on_hovered(|on| with(move |_, p| p.hovered(on)));
    ui.on_resized(|| with(|_, p| p.resized()));
    ui.on_refresh(|| {
        with(|core, p| {
            p.view.checking();
            p.stuck.start(TimerMode::SingleShot, Duration::from_secs(20), || with(|_, p| p.view.still_checking()));
            core.refresh(p);
        });
    });
    ui.on_pause(|| with(|core, p| core.toggle_paused(p)));
    ui.on_matches(|| with(|core, p| core.leave(p)));
    ui.on_put_away(|| with(|core, p| core.toggle_hidden(p)));
    ui.on_demo(|| with(|core, p| core.play_demo(p)));
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    ui.on_pick(|i| {
        with(move |core, p| match p.api.known().get(i.max(0) as usize) {
            Some(entry) => core.choose(p, entry),
            None => core.pick(p),
        });
    });
    ui.on_credit(|| {
        with(|core, p| {
            let source = p.view.source().unwrap_or(Source::SportScore);
            p.open(&core.credit_page(source));
        });
    });

    let mode = Mode::Auto;
    let api = Arc::new(Api::new(Arc::new(Internet::new()), Default::default(), mode));
    let core = Core::new(api.clone(), mode, None);
    ui.show()?;
    let parts = Parts {
        api,
        view: View::new(ui),
        desktop,
        place: options.place,
        stage: Stage::default(),
        wake: Timer::default(),
        moment: Timer::default(),
        clock: Timer::default(),
        hover: Timer::default(),
        settle: Timer::default(),
        stuck: Timer::default(),
    };
    APP.set(Some(App { core, parts }));
    with(move |core, p| {
        if options.demo {
            core.play_demo(p)
        } else {
            core.begin(p)
        }
        let want = p.wanted();
        p.set_stage(want);
        p.desktop.set_visible(true);
    });
    slint::run_event_loop_until_quit()?;
    APP.set(None);
    Ok(())
}
