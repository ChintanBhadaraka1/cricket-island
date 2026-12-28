//! What the app does, without a window or a network: which match is followed, when to ask for the score, pausing, hiding
//! and the demo. Answers to its requests come back through `listed`, `scored` and so on.

use crate::score::api::{Api, Chosen, Entry, Mode, Scored, Source};
use crate::score::engine::{Moment, Snapshot, Status, Tracker, normalize};
use crate::score::{Fail, Ref, demo, espn};
use std::sync::{Arc, Mutex};

/// News for the interface.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Picker {
        matches: Vec<Entry>,
        loading: bool,
        credit: bool,
        limit: Option<i64>,
        error: String,
    },
    Connecting,
    Score {
        snap: Box<Snapshot>,
        moments: Vec<Moment>,
        at: i64,
        source: Option<Source>,
    },
    Offline,
    Limit(i64),
    /// The answer to the Refresh button. `next` is in seconds.
    Refreshed {
        fresh: bool,
        source: Option<Source>,
        next: i64,
    },
    Paused(bool),
}

/// A question for the network. Whoever runs it hands the answer back with the same session number.
pub enum Job {
    List { session: u64 },
    Score { session: u64, chosen: Arc<Mutex<Chosen>> },
}

/// What the core needs from the app around it.
pub trait Host {
    fn tell(&mut self, news: News);
    fn start(&mut self, job: Job);
    /// Calls `Core::due` once after this many milliseconds. Replaces an earlier call; None cancels it.
    fn wake_in(&mut self, ms: Option<i64>);
    fn show_window(&mut self, on: bool);
    /// Something that belongs in the settings has changed. `soon`: the person did it, so don't lose it.
    fn changed(&mut self, soon: bool);
}

/// The followed match, as it is kept over a restart.
#[derive(Clone, Debug, PartialEq)]
pub struct Last {
    pub refs: [Option<Ref>; 2],
    pub teams: [String; 2],
    pub time: String,
    pub at: i64,
}

enum Following {
    Nothing,
    Demo(std::vec::IntoIter<crate::score::engine::Match>),
    Match(Arc<Mutex<Chosen>>),
}

#[derive(Clone, Copy, PartialEq)]
enum Due {
    Score,
    List,
    Demo,
}

pub struct Core {
    api: Arc<Api>,
    tracker: Tracker,
    following: Following,
    pub paused: bool,
    pub hidden: bool,
    /// Goes up when the person picks something else, so late answers can be recognised and dropped.
    session: u64,
    inflight: Option<u64>,
    /// The Refresh button is waiting for an answer.
    asked: bool,
    last_done: i64,
    last_mark: String,
    due: Option<Due>,
    mode: Mode,
    link: String,
    pub last: Option<Last>,
}

/// A match from before a restart is only picked up again for half a day.
const REMEMBER: i64 = 12 * 3_600_000;

impl Core {
    pub fn new(api: Arc<Api>, mode: Mode, last: Option<Last>) -> Self {
        Self {
            api,
            tracker: Tracker::default(),
            following: Following::Nothing,
            paused: false,
            hidden: false,
            session: 0,
            inflight: None,
            asked: false,
            last_done: 0,
            last_mark: String::new(),
            due: None,
            mode,
            link: String::new(),
            last,
        }
    }

    pub fn begin(&mut self, host: &mut impl Host) {
        let now = self.api.now();
        match self.last.clone().filter(|l| now - l.at < REMEMBER && l.at <= now + REMEMBER) {
            Some(l) => self.follow(host, Chosen::new(l.refs, l.teams, l.time)),
            None => self.pick(host),
        }
    }

    fn wake(&mut self, host: &mut impl Host, due: Due, ms: i64) {
        self.due = Some(due);
        host.wake_in(Some(ms.clamp(1, i32::MAX as i64)));
    }
    fn sleep(&mut self, host: &mut impl Host) {
        self.due = None;
        host.wake_in(None);
    }
    fn stop(&mut self, host: &mut impl Host) {
        self.session += 1;
        self.asked = false;
        self.sleep(host);
        self.tracker.reset();
        if self.paused {
            self.paused = false;
            host.tell(News::Paused(false));
        }
    }

    /// The timer went off.
    pub fn due(&mut self, host: &mut impl Host) {
        match self.due.take() {
            Some(Due::Score) => self.poll(host),
            Some(Due::List) => self.pick(host),
            Some(Due::Demo) => self.demo_step(host),
            None => {}
        }
    }

    // ---- The list of matches

    pub fn pick(&mut self, host: &mut impl Host) {
        self.stop(host);
        self.following = Following::Nothing;
        if self.hidden {
            self.hidden = false;
            host.show_window(true);
        }
        let matches = self.api.known();
        let credit = !matches.is_empty() && self.credit();
        host.tell(News::Picker { matches, loading: true, credit, limit: None, error: String::new() });
        host.start(Job::List { session: self.session });
    }
    /// The person asked for the list, so the match isn't picked up again after a restart.
    pub fn leave(&mut self, host: &mut impl Host) {
        self.last = None;
        host.changed(true);
        self.pick(host);
    }
    /// SportScore's free use asks for a link wherever its data is shown.
    fn credit(&self) -> bool {
        self.mode != Mode::Only(Source::Espn)
    }
    fn choosing(&self, session: u64) -> bool {
        session == self.session && matches!(self.following, Following::Nothing)
    }
    /// The first source has answered, another one is still busy.
    pub fn partly_listed(&mut self, host: &mut impl Host, session: u64, matches: Vec<Entry>) {
        if self.choosing(session) {
            let credit = self.credit();
            host.tell(News::Picker { matches, loading: true, credit, limit: None, error: String::new() });
        }
    }
    pub fn listed(&mut self, host: &mut impl Host, session: u64, answer: Result<Vec<Entry>, Fail>) {
        host.changed(false); // the number of calls today
        if !self.choosing(session) {
            return;
        }
        let (mut matches, mut limit, mut error) = (Vec::new(), None, String::new());
        match answer {
            Ok(found) => matches = found,
            Err(Fail::Limit(until)) => limit = Some(until),
            Err(Fail::Other(_)) => {
                error = "Can’t load matches yet. Trying again every 15 seconds.".into();
                if !self.hidden {
                    self.wake(host, Due::List, 15_000);
                }
            }
        }
        let credit = limit.is_none() && error.is_empty() && self.credit();
        host.tell(News::Picker { matches, loading: false, credit, limit, error });
    }

    // ---- Following a match

    pub fn choose(&mut self, host: &mut impl Host, entry: &Entry) {
        self.follow(host, Chosen::from(entry));
    }
    fn follow(&mut self, host: &mut impl Host, chosen: Chosen) {
        self.stop(host);
        (self.last_mark, self.last_done, self.link) = (String::new(), 0, String::new());
        let (refs, teams, time) = (chosen.refs.clone(), chosen.teams.clone(), chosen.time.clone());
        self.last = Some(Last { refs, teams, time, at: self.api.now() });
        self.following = Following::Match(Arc::new(Mutex::new(chosen)));
        host.changed(true);
        host.tell(News::Connecting);
        self.poll(host);
    }

    /// Asks for the score. Only one request runs at a time; a running one also answers the button.
    fn poll(&mut self, host: &mut impl Host) {
        let Following::Match(chosen) = &self.following else { return };
        if self.paused || self.hidden || self.inflight == Some(self.session) {
            return;
        }
        let job = Job::Score { session: self.session, chosen: chosen.clone() };
        self.inflight = Some(self.session);
        self.sleep(host);
        host.start(job);
    }

    pub fn scored(&mut self, host: &mut impl Host, session: u64, answer: Result<Scored, Fail>) {
        host.changed(false); // the number of calls today
        if self.inflight == Some(session) {
            self.inflight = None;
        }
        if session != self.session || !matches!(self.following, Following::Match(_)) || self.paused || self.hidden {
            return;
        }
        let asked = std::mem::take(&mut self.asked);
        match answer {
            Ok(r) => {
                let snap = self.show(host, normalize(&r.data), r.updated, Some(r.source));
                let cur = snap.innings.last().map(|c| (c.runs, c.wickets, c.balls));
                let mark = format!("{:?}{:?}{}{cur:?}", r.source, snap.status, snap.innings.len());
                let fresh = mark != self.last_mark;
                (self.last_mark, self.last_done) = (mark, self.api.now());
                self.link = if r.source == Source::Espn { snap.url } else { String::new() };
                if snap.status == Status::Finished {
                    self.last = None;
                }
                self.wake(host, Due::Score, r.wait);
                if asked {
                    let next = r.wait.div_euclid(1000) + (r.wait % 1000 > 0) as i64;
                    host.tell(News::Refreshed { fresh, source: Some(r.source), next });
                }
            }
            Err(Fail::Limit(until)) => {
                self.wake(host, Due::Score, (until - self.api.now() + 1000).max(5000));
                host.tell(News::Limit(until));
            }
            Err(Fail::Other(_)) => {
                self.wake(host, Due::Score, 8000);
                host.tell(News::Offline);
            }
        }
    }

    fn show(&mut self, host: &mut impl Host, mut snap: Snapshot, at: i64, source: Option<Source>) -> Snapshot {
        let moments = self.tracker.update(&mut snap);
        host.tell(News::Score { snap: Box::new(snap.clone()), moments, at, source });
        snap
    }

    /// Every press asks the score service. Only a press less than a second after an answer reuses that answer.
    pub fn refresh(&mut self, host: &mut impl Host) {
        if self.hidden {
            self.toggle_hidden(host);
        }
        match self.following {
            Following::Nothing => self.pick(host),
            _ if self.paused => self.set_paused(host, false),
            Following::Match(_) if self.api.now() - self.last_done >= 1000 => {
                self.asked = true;
                self.poll(host);
            }
            _ => host.tell(News::Refreshed { fresh: false, source: None, next: 0 }),
        }
    }

    // ---- The demo

    pub fn play_demo(&mut self, host: &mut impl Host) {
        self.stop(host);
        if self.hidden {
            self.hidden = false;
            host.show_window(true);
        }
        self.link.clear();
        self.following = Following::Demo(demo::steps().into_iter());
        self.demo_step(host);
    }
    fn demo_step(&mut self, host: &mut impl Host) {
        let now = self.api.now();
        if let Following::Demo(steps) = &mut self.following
            && let Some(m) = steps.next()
        {
            let more = steps.len() > 0;
            self.show(host, normalize(&m), now, None);
            if more {
                self.wake(host, Due::Demo, demo::STEP);
            }
        }
    }

    // ---- Pause, hide and so on

    pub fn toggle_paused(&mut self, host: &mut impl Host) {
        self.set_paused(host, !self.paused);
    }
    fn set_paused(&mut self, host: &mut impl Host, on: bool) {
        if self.paused == on || matches!(self.following, Following::Nothing) {
            return;
        }
        self.paused = on;
        host.tell(News::Paused(on));
        self.rest_or_resume(host, on);
    }
    pub fn toggle_hidden(&mut self, host: &mut impl Host) {
        self.hidden = !self.hidden;
        host.show_window(!self.hidden);
        self.rest_or_resume(host, self.hidden);
    }
    /// Nobody is looking: save the calls. Afterwards start fresh, without a replay of what was missed.
    fn rest_or_resume(&mut self, host: &mut impl Host, rest: bool) {
        if rest {
            return self.sleep(host);
        }
        if self.paused || self.hidden {
            return;
        }
        match &self.following {
            Following::Match(_) => {
                self.tracker.reset();
                self.poll(host);
            }
            Following::Demo(steps) if steps.len() > 0 => self.wake(host, Due::Demo, 1500),
            Following::Demo(_) => {}
            Following::Nothing => self.pick(host),
        }
    }

    /// The PC was asleep. A request from before that may never be answered, so ask again with a clean start.
    pub fn woke(&mut self, host: &mut impl Host) {
        if self.hidden || self.paused {
            return;
        }
        match &self.following {
            Following::Nothing => self.pick(host),
            Following::Demo(_) => {}
            Following::Match(_) => {
                let Some(l) = &self.last else { return };
                let chosen = Chosen::new(l.refs.clone(), l.teams.clone(), l.time.clone());
                self.session += 1;
                self.tracker.reset();
                self.following = Following::Match(Arc::new(Mutex::new(chosen)));
                self.poll(host);
            }
        }
    }

    pub fn set_mode(&mut self, host: &mut impl Host, mode: Mode) {
        self.mode = mode;
        self.api.set_mode(mode);
        match self.following {
            Following::Nothing => self.pick(host),
            Following::Match(_) => {
                self.tracker.reset();
                self.asked = true;
                self.poll(host);
            }
            Following::Demo(_) => {}
        }
    }

    /// The page behind the credit line under the score.
    pub fn credit_page(&self, source: Source) -> String {
        if source == Source::Espn && espn::ours(&self.link) { self.link.clone() } else { source.home().into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::api::{Reply, World};
    use crate::score::engine::{Headline, Match, tests::kinds};
    use std::sync::atomic::{AtomicI64, Ordering::SeqCst};
    use std::time::Duration;

    struct Clock(AtomicI64);
    impl World for Clock {
        fn get(&self, _: &str, _: Duration) -> Result<Reply, String> {
            Err("no network in tests".into())
        }
        fn now(&self) -> i64 {
            self.0.load(SeqCst)
        }
    }

    #[derive(Default)]
    struct Log {
        news: Vec<News>,
        lists: Vec<u64>,
        scores: Vec<u64>,
        wake: Option<i64>,
        shown: bool,
    }
    impl Host for Log {
        fn tell(&mut self, news: News) {
            self.news.push(news);
        }
        fn start(&mut self, job: Job) {
            match job {
                Job::List { session } => self.lists.push(session),
                Job::Score { session, .. } => self.scores.push(session),
            }
        }
        fn wake_in(&mut self, ms: Option<i64>) {
            self.wake = ms;
        }
        fn show_window(&mut self, on: bool) {
            self.shown = on;
        }
        fn changed(&mut self, _: bool) {}
    }

    fn core(last: Option<Last>) -> (Core, Log, Arc<Clock>) {
        let clock = Arc::new(Clock(AtomicI64::new(1_800_000_000_000)));
        let api = Arc::new(Api::new(clock.clone(), Default::default(), Mode::Auto));
        (Core::new(api, Mode::Auto, last), Log::default(), clock)
    }
    fn last(at: i64) -> Option<Last> {
        Some(Last { refs: [None, None], teams: ["India".into(), "Sri Lanka".into()], time: String::new(), at })
    }
    fn answer(runs: i32, status: Status) -> Result<Scored, Fail> {
        let head = Headline { runs, wickets: 0, balls: 30, super_over: false };
        let data =
            Match { id: "m".into(), home: "India".into(), status, home_innings: vec![head], ..Default::default() };
        Ok(Scored { data, updated: 0, wait: 5000, source: Source::Espn })
    }
    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn goes_back_to_the_last_match_but_not_to_an_old_one() {
        let (mut c, mut h, _) = core(last(NOW - 1000));
        c.begin(&mut h);
        assert_eq!((h.scores.len(), h.lists.len()), (1, 0));
        let (mut c, mut h, _) = core(last(NOW - REMEMBER - 1));
        c.begin(&mut h);
        assert_eq!((h.scores.len(), h.lists.len()), (0, 1));
    }

    #[test]
    fn asks_again_after_the_wait_and_never_twice_at_once() {
        let (mut c, mut h, clock) = core(last(NOW));
        c.begin(&mut h);
        c.refresh(&mut h); // a request is running already
        assert_eq!((h.scores.len(), h.wake), (1, None));
        c.scored(&mut h, 1, answer(10, Status::Live));
        assert_eq!(h.wake, Some(5000));
        assert!(matches!(h.news.last(), Some(News::Refreshed { fresh: true, next: 5, .. })));
        c.refresh(&mut h); // less than a second later: reuse the answer
        assert_eq!(h.scores.len(), 1);
        clock.0.fetch_add(2000, SeqCst);
        c.refresh(&mut h);
        assert_eq!((h.scores.len(), h.wake), (2, None));
        c.scored(&mut h, 1, answer(10, Status::Live));
        assert!(matches!(h.news.last(), Some(News::Refreshed { fresh: false, .. })));
        c.due(&mut h);
        assert_eq!(h.scores.len(), 3);
    }

    #[test]
    fn late_answers_for_another_match_are_dropped() {
        let (mut c, mut h, _) = core(last(NOW));
        c.begin(&mut h);
        c.leave(&mut h);
        assert_eq!((c.last.clone(), h.lists.clone()), (None, vec![2]));
        h.news.clear();
        c.scored(&mut h, 1, answer(10, Status::Live));
        assert!(h.news.is_empty() && h.wake.is_none());
        c.listed(&mut h, 1, Ok(vec![]));
        assert!(h.news.is_empty());
        c.listed(&mut h, 2, Err(Fail::Other("x".into())));
        assert_eq!(h.wake, Some(15_000));
        c.due(&mut h);
        assert_eq!(h.lists, [2, 3]);
    }

    #[test]
    fn no_calls_while_paused_or_hidden_and_no_replay_afterwards() {
        for hide in [false, true] {
            let (mut c, mut h, _) = core(last(NOW));
            c.begin(&mut h);
            c.scored(&mut h, 1, answer(10, Status::Live));
            let flip = |c: &mut Core, h: &mut Log| if hide { c.toggle_hidden(h) } else { c.toggle_paused(h) };
            flip(&mut c, &mut h);
            assert_eq!((h.wake, h.scores.len()), (None, 1));
            c.due(&mut h);
            assert_eq!(h.scores.len(), 1);
            flip(&mut c, &mut h);
            assert_eq!(h.scores.len(), 2);
            c.scored(&mut h, 1, answer(90, Status::Live));
            assert!(matches!(h.news.last(), Some(News::Score { moments, .. }) if moments.is_empty()));
        }
    }

    #[test]
    fn an_answer_that_arrives_while_hidden_changes_nothing() {
        let (mut c, mut h, _) = core(last(NOW));
        c.begin(&mut h);
        c.toggle_hidden(&mut h);
        h.news.clear();
        c.scored(&mut h, 1, answer(10, Status::Live));
        assert!(h.news.is_empty() && h.wake.is_none());
        c.toggle_hidden(&mut h);
        assert_eq!(h.scores.len(), 2);
    }

    #[test]
    fn a_finished_match_is_forgotten_and_errors_try_again() {
        let (mut c, mut h, _) = core(last(NOW));
        c.begin(&mut h);
        c.scored(&mut h, 1, Err(Fail::Other("x".into())));
        assert_eq!((h.wake, h.news.last()), (Some(8000), Some(&News::Offline)));
        c.due(&mut h);
        c.scored(&mut h, 1, Err(Fail::Limit(NOW + 60_000)));
        assert_eq!((h.wake, h.news.last()), (Some(61_000), Some(&News::Limit(NOW + 60_000))));
        c.due(&mut h);
        c.scored(&mut h, 1, answer(10, Status::Finished));
        assert_eq!(c.last, None);
    }

    #[test]
    fn waking_up_asks_again_even_if_a_request_got_stuck() {
        let (mut c, mut h, _) = core(last(NOW));
        c.begin(&mut h);
        c.woke(&mut h);
        assert_eq!(h.scores, [1, 2]);
        h.news.clear();
        c.scored(&mut h, 1, answer(10, Status::Live));
        assert!(h.news.is_empty());
        c.scored(&mut h, 2, answer(10, Status::Live));
        assert_eq!(h.news.len(), 1);
    }

    #[test]
    fn the_demo_runs_to_its_end_and_can_be_paused() {
        let (mut c, mut h, _) = core(None);
        c.play_demo(&mut h);
        c.toggle_paused(&mut h);
        assert_eq!(h.wake, None);
        c.toggle_paused(&mut h);
        for _ in 0..20 {
            if h.wake.take().is_some() {
                c.due(&mut h);
            }
        }
        let all: Vec<_> = h
            .news
            .iter()
            .flat_map(|n| if let News::Score { moments, .. } = n { kinds(moments) } else { vec![] })
            .collect();
        assert_eq!(all, ["four", "six", "milestone", "wicket", "over", "six", "result"]);
        assert!(h.scores.is_empty() && h.wake.is_none());
    }

    #[test]
    fn asking_for_the_list_brings_a_hidden_island_back() {
        let (mut c, mut h, _) = core(None);
        c.toggle_hidden(&mut h);
        assert!(!h.shown);
        c.pick(&mut h);
        assert!(h.shown && !c.hidden);
    }
}
