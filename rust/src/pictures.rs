//! Pictures of the interface with made-up matches, to check how it looks without a screen.

use crate::core::News;
use crate::platform::headless::Headless;
use crate::score::api::Source;
use crate::score::engine::{Match, Moment, Status, Tracker, What, normalize};
use crate::score::{demo, time};
use crate::view::View;
use crate::{Island, Outcome, Theme};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

pub struct Shot {
    pub file: PathBuf,
    pub view: String,
    pub at: Option<u64>,
    pub scale: f32,
    pub dark: bool,
    pub backdrop: bool,
    pub blur: bool,
}

pub fn take(shot: &Shot) -> Outcome {
    let screen = Headless::install(shot.scale)?;
    let ui = Island::new()?;
    ui.global::<Theme>().set_dark(shot.dark);
    ui.global::<Theme>().set_see_through(shot.blur);
    ui.show()?;
    let mut view = View::new(ui);
    let now = time::parse("2026-12-28T14:00Z").unwrap_or(0);
    screen.resize(500.0, 560.0);

    let score = |view: &mut View, m: &Match, moments: Vec<Moment>| {
        let mut snap = normalize(m);
        Tracker::default().update(&mut snap);
        view.tell(News::Score { snap: Box::new(snap), moments, at: now - 1000, source: Some(Source::Espn) }, now);
    };
    let moment = |what, player: &str, detail: &str, score: &str| Moment {
        what,
        player: player.into(),
        detail: detail.into(),
        score: score.into(),
    };
    let arjun = |what, detail, score| vec![moment(what, "Arjun Mehta", detail, score)];
    let moments = match shot.view.as_str() {
        "six" => arjun(What::Six { count: 1 }, "66 (35)", "LIO 150/3"),
        "four" => arjun(What::Four { count: 2 }, "60 (34)", "LIO 144/3"),
        "wicket" => arjun(What::Wicket { how: "c Kasun Fernando b Dinesh Perera".into() }, "66 (36)", "LIO 150/4"),
        "milestone" => arjun(What::Milestone { mark: 100 }, "102 (51)", "LIO 180/3"),
        "over" => {
            vec![moment(What::Over { number: 16, bowler: "Dinesh Perera".into(), runs: Some(11) }, "", "", "LIO 150/4")]
        }
        "innings" => vec![moment(What::Innings { target: Some(173), team: "LIO".into() }, "", "", "WAV 172/6")],
        "result" => vec![moment(What::Result { text: "Lions won by 6 wickets".into() }, "", "", "")],
        _ => vec![],
    };
    let chase = demo::chase();
    match shot.view.as_str() {
        "picker" => {
            let matches = demo::list(now);
            view.tell(News::Picker { matches, loading: false, credit: true, limit: None, error: String::new() }, now);
        }
        "loading" => {
            view.tell(
                News::Picker { matches: vec![], loading: true, credit: false, limit: None, error: String::new() },
                now,
            );
        }
        "limit" => {
            view.tell(
                News::Picker { matches: vec![], loading: false, credit: false, limit: Some(now), error: String::new() },
                now,
            );
        }
        "error" => {
            let error = "Can’t load matches yet. Trying again every 15 seconds.".into();
            view.tell(News::Picker { matches: vec![], loading: false, credit: false, limit: None, error }, now);
        }
        "connecting" => {
            view.tell(News::Connecting, now);
        }
        "break" | "break-card" => {
            let m = Match {
                status_text: "Strategic timeout".into(),
                note: "Waves won the toss".into(),
                target: 0,
                ..demo::steps().remove(5)
            };
            score(&mut view, &m, vec![]);
            view.set_hover(shot.view == "break-card", now);
        }
        "upcoming" | "upcoming-card" => {
            let m = Match {
                id: "u".into(),
                home: "India".into(),
                away: "Sri Lanka".into(),
                time: "2026-12-30T13:30Z".into(),
                competition: "4th T20I".into(),
                ..Default::default()
            };
            score(&mut view, &m, vec![]);
            view.set_hover(shot.view == "upcoming-card", now);
        }
        "finished" | "finished-card" => {
            let m = Match {
                status: Status::Finished,
                result: "Lions won by 7 wickets (with 8 balls remaining)".into(),
                ..chase
            };
            score(&mut view, &m, vec![]);
            view.set_hover(shot.view == "finished-card", now);
        }
        "offline" | "offline-card" | "limit-card" | "paused" | "paused-card" => {
            score(&mut view, &chase, vec![]);
            view.tell(
                match shot.view.as_str() {
                    "limit-card" => News::Limit(now),
                    "paused" | "paused-card" => News::Paused(true),
                    _ => News::Offline,
                },
                now,
            );
            view.set_hover(shot.view.ends_with("card"), now);
        }
        "first-card" => {
            score(&mut view, &demo::steps()[6], vec![]);
            view.set_hover(true, now);
        }
        _ => {
            score(&mut view, &chase, moments);
            view.set_hover(shot.view == "card", now);
        }
    }

    // Slint makes rows only when they are first drawn, and the size of the island depends on them.
    for _ in 0..3 {
        screen.picture();
        screen.advance(Duration::from_millis(1));
    }
    if shot.view != "growing" {
        screen.advance(Duration::from_millis(shot.at.unwrap_or(4000)));
    }
    if shot.view == "growing" {
        // From a settled pill to the card
        screen.advance(Duration::from_secs(2));
        screen.picture();
        view.set_hover(true, now);
        let (mut slowest, mut total, mut pixels) = (Duration::ZERO, Duration::ZERO, Vec::new());
        let frames = (shot.at.unwrap_or(0) / 16).max(1) as u32;
        for _ in 0..frames {
            let begin = std::time::Instant::now();
            screen.advance(Duration::from_millis(16));
            screen.frame(&mut pixels);
            total += begin.elapsed();
            slowest = slowest.max(begin.elapsed());
        }
        println!("frames: {:.1?} on average, {slowest:.1?} at most", total / frames);
    }
    let room = view.ui.get_room();
    if shot.at.is_none() {
        screen.resize(view.ui.get_want_w() + room * 2.0, view.ui.get_want_h() + room * 2.0);
        screen.advance(Duration::from_millis(50));
    }
    let mut picture = screen.picture();
    if shot.blur {
        picture.blur_stadium(shot.scale);
    }
    if shot.backdrop {
        picture.on_stadium();
    }
    picture.save(&shot.file)?;
    Ok(())
}
