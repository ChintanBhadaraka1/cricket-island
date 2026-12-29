//! Fills the interface with what the core reports, and decides which view is on: the pill, the card, a moment or the
//! list of matches.

use crate::core::News;
use crate::platform::Item;
use crate::scenes::{self, Scene, Skyline, Tones};
use crate::score::api::{Entry, Source};
use crate::score::engine::{Ball as Delivery, Innings, Kind, Moment, On, Rgb, Side, Snapshot, Status, What};
use crate::score::time;
use crate::{
    Ball, CardData, EventData, Island, MatchRow, MenuRow, PillData, PlayerRow, TeamRow, Theme, View as Shown, glass,
};
use chrono::{DateTime, Local, TimeZone};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

/// How long each moment stays, in milliseconds.
fn hold(what: &What) -> u64 {
    match what {
        What::Six { .. } => 4600,
        What::Four { .. } => 4200,
        What::Wicket { .. } => 5400,
        What::Over { .. } => 4000,
        What::Milestone { .. } => 4800,
        What::Innings { .. } => 6000,
        What::Result { .. } => 9000,
    }
}

pub struct View {
    pub ui: Island,
    snap: Option<Snapshot>,
    at: i64,
    source: Option<Source>,
    picking: bool,
    hover: bool,
    paused: bool,
    offline: bool,
    limit: Option<i64>,
    message: String,
    /// The score and the ball that were on screen before, to notice a change.
    last_score: String,
    last_ball: String,
    queue: VecDeque<Moment>,
    playing: bool,
    menu: bool,
    chart: Rc<RefCell<(Skyline, Color)>>,
    chart_number: i32,
}

/// What the view wants to happen later. The app owns the timers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Later {
    /// Call `next_moment` after this many milliseconds.
    NextMoment(u64),
    Nothing,
}

pub fn color(c: Rgb) -> Color {
    Color::from_rgb_u8(c.0, c.1, c.2)
}
fn model<T: Clone + 'static>(list: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(list))
}

/// Connects the parts that Rust paints. Slint calls them again when a colour, the size or the scale changes.
fn connect(ui: &Island, chart: &Rc<RefCell<(Skyline, Color)>>) {
    fn tones(ui: &Island) -> Tones {
        let t = ui.global::<Theme>();
        Tones {
            ink: t.get_ink(),
            green: t.get_green(),
            gold: t.get_gold(),
            red: t.get_red(),
            live: t.get_live(),
            accent: t.get_accent(),
        }
    }
    let scale = |ui: &Island| ui.window().scale_factor();
    let weak = ui.as_weak();
    ui.on_paint_glass(move |width, height, x, y, w, h, radius, dark, live| {
        let px = weak.upgrade().map_or(1.0, |ui| scale(&ui));
        glass::paint(width.round() as u32, height.round() as u32, glass::Shape { x, y, w, h, radius }, dark, live, px)
    });
    let weak = ui.as_weak();
    ui.on_paint_ring(move |balls, state| {
        weak.upgrade().map_or_else(Default::default, |ui| scenes::ring(&balls, state, tones(&ui), scale(&ui)))
    });
    let (weak, chart) = (ui.as_weak(), chart.clone());
    ui.on_paint_skyline(move |_| {
        let c = chart.borrow();
        weak.upgrade().map_or_else(Default::default, |ui| scenes::skyline(&c.0, c.1, tones(&ui), scale(&ui)))
    });
    let weak = ui.as_weak();
    ui.on_paint_scene(move |scene, _, time, tone| {
        let seconds = time as f32 / 1000.0;
        weak.upgrade().map_or_else(Default::default, |ui| {
            scenes::scene(Scene::number(scene), tone, tones(&ui).ink, seconds, scale(&ui))
        })
    });
    ui.on_pop_at(|time, start, long| scenes::pop(time as f32, start as f32, long as f32));
}

impl View {
    pub fn new(ui: Island) -> Self {
        let chart = Rc::new(RefCell::new((Skyline::default(), Color::default())));
        connect(&ui, &chart);
        Self {
            ui,
            snap: None,
            at: 0,
            source: None,
            picking: true,
            hover: false,
            paused: false,
            offline: false,
            limit: None,
            message: String::new(),
            last_score: String::new(),
            last_ball: String::new(),
            queue: VecDeque::new(),
            playing: false,
            menu: false,
            chart,
            chart_number: 0,
        }
    }

    pub fn tell(&mut self, news: News, now: i64) -> Later {
        match news {
            News::Picker { matches, loading, credit, limit, error } => {
                self.start_over();
                self.picking = true;
                self.ui.set_busy(false);
                self.show_list(&matches, loading, credit, limit, &error);
                self.arrange();
            }
            News::Connecting => {
                self.start_over();
                self.picking = false;
                self.redraw(now);
            }
            News::Offline => {
                (self.offline, self.limit) = (true, None);
                self.answered("");
                self.redraw(now);
            }
            News::Limit(until) => {
                self.limit = Some(until);
                self.answered("");
                self.redraw(now);
            }
            News::Refreshed { fresh, source, next } => {
                let text = match (fresh, source) {
                    (true, _) => "Updated just now".to_string(),
                    (_, Some(Source::SportScore)) => format!("No change. Next update in {next}s"),
                    _ => format!("No new ball at {}", local(now).format("%-I:%M:%S %p")),
                };
                self.answered(&text);
            }
            News::Paused(on) => {
                self.paused = on;
                self.answered("");
                if on {
                    self.forget_moments();
                }
                self.redraw(now);
            }
            News::Score { snap, moments, at, source } => {
                if self.paused {
                    return Later::Nothing;
                }
                (self.picking, self.offline, self.limit) = (false, false, None);
                (self.at, self.source) = (at, source);
                self.ui.set_busy(false);
                let score = snap.innings.last().map_or(String::new(), |c| format!("{}/{}", c.runs, c.wickets));
                let ball = snap.recent.last().map_or(String::new(), |b| b.id.clone());
                let new_score = !self.last_score.is_empty() && self.last_score != score;
                let new_ball = !self.last_ball.is_empty() && !ball.is_empty() && self.last_ball != ball;
                (self.last_score, self.last_ball) = (score, ball);
                self.snap = Some(*snap);
                self.queue.extend(moments);
                while self.queue.len() > 5 {
                    self.queue.pop_front();
                }
                self.redraw(now);
                if new_score {
                    self.run(|ui| ui.set_roll(0.0), |ui| ui.set_roll(1.0));
                }
                if new_ball {
                    self.run(|ui| ui.set_pop(0.0), |ui| ui.set_pop(1.0));
                }
                if !self.playing && !self.queue.is_empty() {
                    return self.next_moment();
                }
            }
        }
        Later::Nothing
    }

    fn start_over(&mut self) {
        self.forget_moments();
        (self.snap, self.offline, self.limit) = (None, false, None);
        self.last_score.clear();
        self.last_ball.clear();
        self.ui.set_message("".into());
    }
    fn forget_moments(&mut self) {
        self.queue.clear();
        self.playing = false;
    }
    fn answered(&mut self, text: &str) {
        self.ui.set_busy(false);
        self.message = text.into();
        self.ui.set_message(text.into());
    }

    /// The Refresh button was pressed.
    pub fn checking(&mut self) {
        self.answered("Checking…");
        self.ui.set_busy(true);
    }
    /// Never leave the button stuck.
    pub fn still_checking(&mut self) {
        if self.ui.get_busy() {
            self.answered("No answer yet. Still trying");
        }
    }

    /// Starts a movement from its first value to its last.
    fn run(&self, first: impl Fn(&Island), last: impl Fn(&Island)) {
        self.ui.set_moving(false);
        first(&self.ui);
        self.ui.set_moving(!self.ui.global::<Theme>().get_calm());
        last(&self.ui);
    }

    /// The app was opened again: show where the island is.
    pub fn hello(&self) {
        self.run(|ui| ui.set_hello(0.0), |ui| ui.set_hello(1.0));
    }

    // ---- Which view is on

    pub fn hovering(&self) -> bool {
        self.hover
    }
    /// Where the score on screen comes from. The list always credits SportScore.
    pub fn source(&self) -> Option<Source> {
        if self.picking { None } else { self.source }
    }
    pub fn needs_clock(&self) -> bool {
        self.hover && !self.picking && self.snap.is_some()
    }

    pub fn set_hover(&mut self, on: bool, now: i64) -> Later {
        if self.hover == on {
            return Later::Nothing;
        }
        self.hover = on;
        self.menu &= on;
        if !on && !self.ui.get_busy() {
            self.answered("");
        }
        self.redraw(now);
        if !on && !self.playing && !self.queue.is_empty() { Later::NextMoment(500) } else { Later::Nothing }
    }

    fn arrange(&self) {
        self.ui.set_view(if self.menu {
            Shown::Menu
        } else if self.picking {
            Shown::Picker
        } else if self.playing {
            Shown::Event
        } else if self.hover {
            Shown::Card
        } else {
            Shown::Pill
        });
    }

    /// Shows the menu inside the island.
    pub fn show_menu(&mut self, on: bool) {
        self.menu = on;
        self.arrange();
    }
    pub fn set_menu(&self, items: &[Item]) {
        let row =
            |id: u32, label: &str, value: &str| MenuRow { id: id as i32, label: label.into(), value: value.into() };
        let rows = items.iter().map(|i| match i {
            Item::Line => row(0, "", ""),
            Item::Entry { id, label, .. } => row(*id, label, ""),
            Item::Tick { id, label, on } => row(*id, label, if *on { "On" } else { "Off" }),
            Item::Choice { label, options } => {
                let now = options.iter().position(|o| o.2).unwrap_or(0);
                let next = options[(now + 1) % options.len()].0;
                row(next, label, &options[now].1)
            }
        });
        self.ui.set_menu_rows(model(rows.collect()));
    }

    /// Plays the next moment, if there is one. Moments wait while someone is reading the card.
    pub fn next_moment(&mut self) -> Later {
        let ready = !self.paused && !self.picking && !self.hover && !self.menu;
        let next = if ready { self.queue.pop_front() } else { None };
        self.playing = next.is_some();
        let Some(m) = next else {
            self.arrange();
            return Later::Nothing;
        };
        let (scene, data) = describe(&m);
        self.ui.set_event(data);
        self.ui.set_scene_long(scene.long() as f32);
        let long = scene.long() as f32;
        self.run(|ui| ui.set_scene_time(0.0), |ui| ui.set_scene_time(long));
        self.arrange();
        Later::NextMoment(hold(&m.what))
    }

    // ---- The pill and the card

    pub fn redraw(&mut self, now: i64) {
        self.ui.set_paused(self.paused);
        self.draw_pill();
        self.draw_card();
        self.tick(now);
        self.arrange();
    }

    /// The pill in words, for the phone's notification. A second line holds only the score, for the capsule around the
    /// camera; it is missing while there is nothing to follow.
    #[cfg(phone)]
    pub fn summary(&self) -> String {
        if self.picking {
            return "Pick a match".into();
        }
        let p = self.ui.get_pill();
        let parts = [p.text, p.score, p.overs, p.chase];
        let all = parts.iter().map(SharedString::as_str).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  ");
        if self.paused || parts[1].is_empty() { all } else { format!("{all}\n{}", parts[1]) }
    }

    /// Keeps "4s ago" going.
    pub fn tick(&self, now: i64) {
        let text = if self.paused {
            "Paused".to_string()
        } else if self.limit.is_some() {
            "Limit reached".into()
        } else if self.offline {
            "Reconnecting".into()
        } else {
            let age = ((now - self.at).max(0) + 500) / 1000;
            if age < 60 { format!("{age}s ago") } else { format!("{} min ago", (age + 30) / 60) }
        };
        self.ui.set_status(text.into());
    }

    fn draw_pill(&self) {
        let trouble = self.offline || self.limit.is_some();
        let mut last = Vec::new();
        let data = match &self.snap {
            None => {
                let text = match (self.limit, self.offline) {
                    (Some(_), _) => "Limit reached",
                    (_, true) => "Offline",
                    _ => "Connecting…",
                };
                PillData { state: 1, text: text.into(), ..Default::default() }
            }
            Some(s) => {
                let live = s.status == Status::Live && s.pause.is_empty();
                let state = if trouble { 2 } else { !live as i32 };
                match s.innings.last() {
                    None => {
                        let when =
                            if s.status == Status::Upcoming { day_clock(&s.time) } else { s.status_text.clone() };
                        PillData {
                            mark: if self.paused { 2 } else { 0 },
                            state,
                            text: format!("{} v {}", s.home.code, s.away.code).into(),
                            overs: when.into(),
                            ..Default::default()
                        }
                    }
                    Some(cur) => {
                        if live && let Some(b) = s.recent.last() {
                            last.push(chip(b));
                        }
                        let chase = s.chase.filter(|c| c.need > 0).and_then(|c| Some((c.need, c.balls_left?)));
                        PillData {
                            mark: match (self.paused, s.status) {
                                (true, _) => 2,
                                (_, Status::Finished) => 0,
                                _ => 1,
                            },
                            state,
                            ring: ring(s, cur).into(),
                            text: s.team(cur.side).code.as_str().into(),
                            score: format!("{}/{}", cur.runs, cur.wickets).into(),
                            overs: match s.status {
                                Status::Finished => "Final".into(),
                                _ if !s.pause.is_empty() => s.pause.as_str().into(),
                                _ => overs(cur.balls).into(),
                            },
                            chase: chase.map_or(SharedString::new(), |(n, b)| format!("{n} off {b}").into()),
                        }
                    }
                }
            }
        };
        self.ui.set_pill(data);
        self.ui.set_last(model(last));
    }

    fn draw_card(&mut self) {
        let limit = self.limit.map_or(SharedString::new(), |t| resumes(t).into());
        let Some(s) = &self.snap else {
            let message = match (self.limit, self.offline) {
                (Some(_), _) => "",
                (_, true) => "Can’t reach the score service. Trying again…",
                _ => "Connecting…",
            };
            self.ui.set_card(CardData { limit, message: message.into(), track: -1.0, ..Default::default() });
            return;
        };
        let cur = s.innings.last();
        let side = cur.map(|c| c.side);
        let team = |of: Side| {
            let inn: Vec<&Innings> = s.innings.iter().filter(|i| i.side == of).collect();
            let scores: Vec<String> = inn.iter().map(|i| format!("{}/{}", i.runs, i.wickets)).collect();
            TeamRow {
                name: s.team(of).name.as_str().into(),
                overs: inn.last().map_or(SharedString::new(), |i| format!("{} ov", overs(i.balls)).into()),
                score: scores.join(" & ").into(),
                colour: color(s.team(of).color),
                on: Some(of) == side,
            }
        };
        let order = if side == Some(Side::Away) { [Side::Away, Side::Home] } else { [Side::Home, Side::Away] };
        let mut d = CardData {
            limit,
            competition: s.competition.as_str().into(),
            teams: model(order.map(team).to_vec()),
            track: -1.0,
            credit: match self.source {
                Some(Source::Espn) => "Scores from ESPN".into(),
                Some(Source::SportScore) => "Powered by SportScore".into(),
                None => "".into(),
            },
            ..Default::default()
        };
        match (s.status, s.chase) {
            (Status::Finished, _) if s.result.is_empty() => d.need = "Match finished".into(),
            (Status::Finished, _) => d.need = s.result.as_str().into(),
            (Status::Upcoming, _) => d.need = format!("Starts {}", day_clock(&s.time)).into(),
            (_, Some(c)) => {
                d.need = match (c.need, c.balls_left) {
                    (0, _) => "Target reached".into(),
                    (n, None) => format!("Need {n} more").into(),
                    (n, Some(b)) => format!("Need {n} off {b} balls").into(),
                };
                d.track = 1.0 - c.need as f32 / c.target.max(1) as f32;
            }
            _ => {
                let both = [s.pause.as_str(), s.note.as_str()].into_iter().filter(|t| !t.is_empty());
                d.need = both.collect::<Vec<_>>().join(" · ").into();
                d.need_soft = true;
            }
        }
        if let Some(cur) = cur.filter(|_| s.status != Status::Finished) {
            let over = s.this_over();
            if let Some(last) = over.last() {
                let made: i32 = over.iter().map(|b| b.runs).sum();
                d.over_label = if last.done { "Last over" } else { "This over" }.into();
                d.over_sum = format!("{made} run{}", if made == 1 { "" } else { "s" }).into();
                d.balls = model(over[over.len().saturating_sub(9)..].iter().map(chip).collect());
            }
            let text = |n: i32| SharedString::from(n.to_string());
            let batter = |b: &crate::score::engine::Batter| PlayerRow {
                name: b.name.as_str().into(),
                strike: b.on == On::Striker,
                a: text(b.runs),
                b: text(b.balls),
                c: text(b.fours),
                d: text(b.sixes),
            };
            d.batters = model(s.batters.iter().map(batter).collect());
            let bowler = |b: &crate::score::engine::Bowler| PlayerRow {
                name: b.name.as_str().into(),
                strike: false,
                a: text(b.wickets),
                b: text(b.runs),
                c: b.overs().into(),
                d: format!("{:.1}", b.economy()).into(),
            };
            d.bowlers = model(s.bowler.iter().map(bowler).collect());
            let mut facts = Vec::new();
            let rate = |runs: i32, balls: i32| runs as f64 / balls as f64 * 6.0;
            if cur.balls > 0 {
                facts.push(format!("Run rate {:.2}", rate(cur.runs, cur.balls)));
            }
            match s.chase {
                Some(c) if c.need > 0 && c.balls_left.is_some_and(|b| b > 0) => {
                    facts.push(format!("Required {:.2}", rate(c.need, c.balls_left.unwrap_or(1))));
                }
                None if s.limit > 0 && cur.balls >= 30 => {
                    let runs = cur.runs as f64 / cur.balls as f64 * s.limit as f64;
                    facts.push(format!("Projected {runs:.0}"));
                }
                _ => {}
            }
            if cur.extras > 0 {
                facts.push(format!("Extras {}", cur.extras));
            }
            let mut notes = Vec::new();
            if !facts.is_empty() {
                notes.push(facts.join("  ·  ").into());
            }
            if !s.last_out.is_empty() {
                notes.push(format!("Last out: {}", s.last_out).into());
            }
            if cur.batting.is_empty() {
                notes.push("Player details aren’t available for this match.".into());
            }
            d.notes = model(notes);
        }
        if let Some(cur) = cur.filter(|c| c.overs.len() > 1) {
            let before = if s.innings.len() == 2 { s.innings[0].overs.clone() } else { Vec::new() };
            let most = (s.limit.max(0) as usize).div_ceil(6);
            let next = (Skyline { now: cur.overs.clone(), before, most }, color(s.team(cur.side).color));
            if *self.chart.borrow() != next {
                *self.chart.borrow_mut() = next;
                self.chart_number = self.chart_number % 1_000_000 + 1;
            }
            d.skyline = self.chart_number.max(1);
        }
        self.ui.set_card(d);
    }

    // ---- The list

    fn show_list(&mut self, all: &[Entry], loading: bool, credit: bool, limit: Option<i64>, error: &str) {
        let note = if limit.is_some() || !all.is_empty() {
            ""
        } else if !error.is_empty() {
            error
        } else if loading {
            "Finding matches…"
        } else {
            "No live or upcoming matches right now."
        };
        let playing = |m: &Entry| m.live && m.status_text != "Stumps";
        let score = |m: &Entry, i: usize| match m.teams[i].score.as_str() {
            "0/0" | "-" => SharedString::new(),
            s if m.live => s.into(),
            _ => SharedString::new(),
        };
        let row = |(i, m): &(usize, &Entry)| MatchRow {
            title: "".into(),
            index: *i as i32,
            code_a: m.teams[0].code.as_str().into(),
            score_a: score(m, 0),
            colour_a: color(m.teams[0].color),
            code_b: m.teams[1].code.as_str().into(),
            score_b: score(m, 1),
            colour_b: color(m.teams[1].color),
            names: format!("{} v {} · {}", m.teams[0].name, m.teams[1].name, m.competition).into(),
            when: if m.live { "".into() } else { day_clock(&m.time).into() },
            live: playing(m),
        };
        let mut rows = Vec::new();
        for (title, group) in [("Live now", 0), ("Stumps", 1), ("Coming up", 2)] {
            let of = |m: &Entry| if playing(m) { 0 } else { 2 - m.live as i32 };
            let group: Vec<_> = all.iter().enumerate().filter(|(_, m)| of(m) == group).collect();
            if !group.is_empty() {
                rows.push(MatchRow { title: title.into(), ..Default::default() });
                rows.extend(group.iter().map(row));
            }
        }
        // As in picker.slint: a heading is 23 high and a match 52, with 5 in between.
        let tall: i32 = rows.iter().map(|r| if r.title.is_empty() { 57 } else { 28 }).sum();
        self.ui.set_rows_tall((tall - 5).max(0) as f32);
        self.ui.set_rows(model(rows));
        self.ui.set_picker_note(note.into());
        self.ui.set_picker_limit(limit.map_or(SharedString::new(), |t| resumes(t).into()));
        self.ui.set_picker_loading(loading);
        self.ui.set_picker_credit(if credit { "Powered by SportScore".into() } else { "".into() });
    }
}

// ---- Words

fn overs(balls: i32) -> String {
    format!("{}.{}", balls / 6, balls % 6)
}

fn chip(b: &Delivery) -> Ball {
    Ball { label: b.label.as_str().into(), kind: number(b.kind) }
}
fn number(k: Kind) -> i32 {
    match k {
        Kind::Dot => 0,
        Kind::Run => 1,
        Kind::Four => 2,
        Kind::Six => 3,
        Kind::Wicket => 4,
        Kind::Extra => 5,
    }
}

/// The legal balls of this over as digits. Without ball-by-ball data, only how many there were.
fn ring(s: &Snapshot, cur: &Innings) -> String {
    let legal: String = s.this_over().iter().filter(|b| b.legal).map(|b| number(b.kind).to_string()).collect();
    if legal.is_empty() { "1".repeat((cur.balls % 6).max(0) as usize) } else { legal }
}

fn local(ms: i64) -> DateTime<Local> {
    Local.timestamp_millis_opt(ms).single().unwrap_or_default()
}
fn clock(t: DateTime<Local>) -> String {
    t.format("%-I:%M %p").to_string()
}
fn resumes(until: i64) -> String {
    format!("Scores resume by themselves at {}.", clock(local(until)))
}
/// "Today 7:30 PM" or "Mon 28 Dec 7:30 PM".
fn day_clock(when: &str) -> String {
    let Some(ms) = time::parse(when) else { return "soon".into() };
    let t = local(ms);
    let today = Local::now().date_naive() == t.date_naive();
    if today { format!("Today {}", clock(t)) } else { format!("{} {}", t.format("%a %-d %b"), clock(t)) }
}

fn describe(m: &Moment) -> (Scene, EventData) {
    let times = |n: i32| if n > 1 { format!(" ×{n}") } else { String::new() };
    let line = format!("{}  ·  {}", m.detail, m.score);
    let (scene, tone, big, who, how, number) = match &m.what {
        What::Six { count } => (Scene::Six, 2, format!("SIX!{}", times(*count)), m.player.clone(), line, "6".into()),
        What::Four { count } => (Scene::Four, 1, format!("FOUR!{}", times(*count)), m.player.clone(), line, "4".into()),
        What::Wicket { how } => {
            let who = if m.player.is_empty() { m.score.clone() } else { format!("{} {}", m.player, m.detail) };
            let how = match (how.is_empty(), m.player.is_empty()) {
                (true, true) => String::new(),
                (true, false) => m.score.clone(),
                _ => how.clone(),
            };
            (Scene::Wicket, 3, "WICKET!".into(), who, how, String::new())
        }
        What::Over { number, bowler, runs } => {
            let runs = runs.map(|n| format!("{n} run{}", if n == 1 { "" } else { "s" }));
            let parts = [Some(bowler.clone()).filter(|b| !b.is_empty()), runs];
            let how = parts.into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
            (Scene::Over, 0, format!("Over {number} done"), m.score.clone(), how, String::new())
        }
        What::Milestone { mark } => {
            (Scene::Milestone, 2, format!("{mark} up!"), m.player.clone(), line, mark.to_string())
        }
        What::Innings { target, team } => {
            let how = match target {
                Some(t) => format!("{team} need {t} to win"),
                None => format!("{team} to bat"),
            };
            (Scene::Innings, 0, "Innings over".into(), m.score.clone(), how, String::new())
        }
        What::Result { text } => (Scene::Result, 2, "Match over".into(), text.clone(), String::new(), String::new()),
    };
    let data = EventData {
        scene: scene as i32,
        tone,
        big: big.into(),
        who: who.into(),
        how: how.into(),
        number: number.into(),
    };
    (scene, data)
}

/// How long the island takes to reach a new size. Afterwards the window can shrink to it.
pub const SETTLE: Duration = Duration::from_millis(520);

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(what: What, player: &str) -> Moment {
        Moment { what, player: player.into(), detail: "52 (31)".into(), score: "IND 150/3".into() }
    }

    #[test]
    fn words_for_moments() {
        let (_, d) = describe(&moment(What::Six { count: 2 }, "Shreyas Iyer"));
        assert_eq!((d.big.as_str(), d.how.as_str()), ("SIX! ×2", "52 (31)  ·  IND 150/3"));
        let (_, d) = describe(&moment(What::Wicket { how: String::new() }, ""));
        assert_eq!((d.who.as_str(), d.how.as_str()), ("IND 150/3", ""));
        let (_, d) = describe(&moment(What::Over { number: 9, bowler: "A B".into(), runs: Some(1) }, ""));
        assert_eq!((d.big.as_str(), d.how.as_str()), ("Over 9 done", "A B  ·  1 run"));
        let (_, d) = describe(&moment(What::Innings { target: None, team: "SL".into() }, ""));
        assert_eq!(d.how.as_str(), "SL to bat");
    }

    #[test]
    fn overs_always_show_the_balls() {
        assert_eq!((overs(84), overs(87)), ("14.0".into(), "14.3".into()));
        assert_eq!(day_clock("nonsense"), "soon");
    }
}
