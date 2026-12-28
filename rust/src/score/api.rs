//! Chooses where scores come from. The fastest source goes first; if it fails, refuses, freezes or reaches its daily
//! limit, the next one takes over in the same call and the first is tried again later.

use super::engine::{Match, Rgb, Status, team_code, team_color};
use super::{Answer, Ask, Fail, Listed, Ref, espn, sportscore, time};
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const DAY: i64 = 86_400_000;
const MIN: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Espn,
    SportScore,
}
pub const SOURCES: [Source; 2] = [Source::Espn, Source::SportScore];

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::Espn => espn::LABEL,
            Source::SportScore => sportscore::LABEL,
        }
    }
    pub fn home(self) -> &'static str {
        match self {
            Source::Espn => espn::HOME,
            Source::SportScore => sportscore::HOME,
        }
    }
    fn cap(self) -> u32 {
        match self {
            Source::Espn => espn::CAP,
            Source::SportScore => sportscore::CAP,
        }
    }
    fn timeout(self) -> Duration {
        Duration::from_millis(match self {
            Source::Espn => espn::TIMEOUT,
            Source::SportScore => sportscore::TIMEOUT,
        })
    }
    fn of(at: &Ref) -> Self {
        match at {
            Ref::Espn { .. } => Source::Espn,
            Ref::SportScore { .. } => Source::SportScore,
        }
    }
}

/// Which sources the person wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Auto,
    Only(Source),
}
impl Mode {
    pub fn read(name: &str) -> Self {
        match name {
            "espn" => Mode::Only(Source::Espn),
            "sportscore" => Mode::Only(Source::SportScore),
            _ => Mode::Auto,
        }
    }
    fn order(self) -> Vec<Source> {
        match self {
            Mode::Auto => SOURCES.to_vec(),
            Mode::Only(s) => vec![s],
        }
    }
}

/// Calls made in the last day, kept over a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Usage {
    pub start: i64,
    pub count: u32,
    pub blocked_until: i64,
}

#[derive(Clone, Copy, Default)]
struct Health {
    fails: u32,
    retry_at: i64,
}

/// An answer from the network.
pub struct Reply {
    pub status: u16,
    pub retry_after: Option<String>,
    pub body: Vec<u8>,
}

/// The network and the clock, so tests can bring their own.
pub trait World: Send + Sync {
    fn get(&self, url: &str, timeout: Duration) -> Result<Reply, String>;
    fn now(&self) -> i64;
}

#[derive(Clone, Debug, PartialEq)]
pub struct EntryTeam {
    pub name: String,
    pub score: String,
    pub code: String,
    pub color: Rgb,
}

/// A match in the list, with every source that has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub refs: [Option<Ref>; 2],
    pub live: bool,
    pub time: String,
    pub competition: String,
    pub status_text: String,
    pub popular: bool,
    pub teams: [EntryTeam; 2],
}

/// The match that is being followed, and what each source has told us about it.
#[derive(Debug, Default)]
pub struct Chosen {
    pub refs: [Option<Ref>; 2],
    pub teams: [String; 2],
    pub time: String,
    /// Don't look for the match at this source again before this time.
    missing: [i64; 2],
    progress: i32,
    moved_at: i64,
    peek_at: i64,
    open: espn::Open,
}
impl Chosen {
    pub fn new(refs: [Option<Ref>; 2], teams: [String; 2], time: String) -> Self {
        Self { refs, teams, time, ..Default::default() }
    }
}
impl From<&Entry> for Chosen {
    fn from(e: &Entry) -> Self {
        Self::new(e.refs.clone(), e.teams.clone().map(|t| t.name), e.time.clone())
    }
}

pub struct Scored {
    pub data: Match,
    pub updated: i64,
    pub wait: i64,
    pub source: Source,
    pub backup: bool,
}

#[derive(Default)]
struct State {
    mode: Mode,
    usage: [Usage; 2],
    health: [Health; 2],
    lists: [Vec<Listed>; 2],
    cached: Vec<Entry>,
}

/// Shared by all threads that ask for scores. The lock is never held during a request.
pub struct Api {
    world: Arc<dyn World>,
    state: Mutex<State>,
}

/// Asks one source: counts the call, and leaves the source alone when it says stop.
struct Getter<'a> {
    api: &'a Api,
    source: Source,
}

impl Ask for Getter<'_> {
    fn get(&self, url: &str) -> Result<Value, Fail> {
        let (api, i) = (self.api, self.source as usize);
        let now = api.world.now();
        {
            let mut s = api.state();
            let u = today(&mut s.usage[i], now);
            if now < u.blocked_until {
                return Err(Fail::Limit(u.blocked_until));
            }
            if u.count >= self.source.cap() {
                return Err(Fail::Limit(u.start + DAY));
            }
            u.count += 1;
        }
        let reply = api.world.get(url, self.source.timeout()).map_err(Fail::Other)?;
        match reply.status {
            // Told to slow down, or refused: leave that service alone for a while.
            403 | 429 => {
                let now = api.world.now();
                let asked = reply.retry_after.as_deref().and_then(|h| match h.trim().parse::<f64>() {
                    Ok(secs) => (secs > 0.0).then(|| now + (secs.min(1e7) * 1000.0) as i64),
                    Err(_) => time::parse_http(h),
                });
                let until = asked.unwrap_or(now + 15 * MIN).max(now + MIN);
                api.state().usage[i].blocked_until = until;
                Err(Fail::Limit(until))
            }
            200..=299 => serde_json::from_slice(&reply.body).map_err(|e| Fail::Other(e.to_string())),
            other => Err(Fail::Other(format!("HTTP {other}"))),
        }
    }
    fn now(&self) -> i64 {
        self.api.world.now()
    }
}

fn today(u: &mut Usage, now: i64) -> &mut Usage {
    if now - u.start > DAY || u.start > now + DAY {
        *u = Usage { start: now, count: 0, blocked_until: u.blocked_until };
    }
    u
}

/// The same two teams, less than a day and a half apart.
fn same(a: [&str; 2], a_time: &str, b: [&str; 2], b_time: &str) -> bool {
    let pair = |teams: [&str; 2]| {
        let mut p = teams.map(|t| t.to_lowercase().chars().filter(char::is_ascii_alphanumeric).collect::<String>());
        p.sort();
        p
    };
    let near = time::parse(a_time).zip(time::parse(b_time)).is_some_and(|(a, b)| (a - b).abs() < DAY * 3 / 2);
    near && pair(a) == pair(b)
}

fn progress(m: &Match) -> i32 {
    m.home_innings.iter().chain(&m.away_innings).map(|i| i.balls).fold(0, i32::saturating_add)
}

impl Api {
    pub fn new(world: Arc<dyn World>, usage: [Usage; 2], mode: Mode) -> Self {
        Self { world, state: Mutex::new(State { usage, mode, ..Default::default() }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn getter(&self, source: Source) -> Getter<'_> {
        Getter { api: self, source }
    }

    pub fn now(&self) -> i64 {
        self.world.now()
    }
    pub fn set_mode(&self, mode: Mode) {
        self.state().mode = mode;
    }
    pub fn usage(&self) -> [Usage; 2] {
        let now = self.world.now();
        let mut s = self.state();
        s.usage.iter_mut().for_each(|u| {
            today(u, now);
        });
        s.usage
    }
    /// The list as it was last seen.
    pub fn known(&self) -> Vec<Entry> {
        self.state().cached.clone()
    }

    // ---- Matches from every source in one list

    fn merge(&self) -> Vec<Entry> {
        let mut s = self.state();
        let mut all: Vec<Entry> = Vec::new();
        for source in s.mode.order() {
            let i = source as usize;
            for m in &s.lists[i] {
                let names = [m.teams[0].name.as_str(), m.teams[1].name.as_str()];
                let twin = all.iter_mut().find(|x| {
                    x.refs[i].is_none() && same([&x.teams[0].name, &x.teams[1].name], &x.time, names, &m.time)
                });
                if let Some(twin) = twin {
                    twin.refs[i] = Some(m.at.clone());
                    twin.popular |= m.popular;
                    continue;
                }
                let mut refs = [None, None];
                refs[i] = Some(m.at.clone());
                all.push(Entry {
                    refs,
                    live: m.live,
                    time: m.time.clone(),
                    competition: m.competition.clone(),
                    status_text: m.status_text.clone(),
                    popular: m.popular,
                    teams: m.teams.clone().map(|t| EntryTeam {
                        code: team_code(&t.name),
                        color: team_color(&t.name),
                        name: t.name,
                        score: t.score,
                    }),
                });
            }
        }
        // Matches with a score first, then breaks, then those that haven't started; the best known ones lead each group.
        all.sort_by_cached_key(|m| {
            let scored = m.teams.iter().any(|t| !t.score.is_empty() && t.score != "0/0");
            let group = match (m.live, scored) {
                (true, true) => 0,
                (true, false) => 4,
                _ => 8,
            };
            let rank = group + if m.status_text == "Stumps" { 2 } else { 0 } + !m.popular as i32;
            (rank, time::parse(&m.time).unwrap_or(i64::MAX))
        });
        all.truncate(40);
        s.cached.clone_from(&all);
        all
    }

    fn ask_list(&self, source: Source) -> Result<(), Fail> {
        let ask = self.getter(source);
        let found = match source {
            Source::Espn => espn::matches(&ask),
            Source::SportScore => sportscore::matches(&ask),
        }?;
        self.state().lists[source as usize] = found;
        Ok(())
    }

    /// Asks all sources at the same time. `part` gets the list as soon as the first one of several answers.
    pub fn list(&self, part: impl Fn(Vec<Entry>) + Sync) -> Result<Vec<Entry>, Fail> {
        let order = self.state().mode.order();
        let answered = Mutex::new(0);
        let ask = |source| {
            self.ask_list(source).err().or_else(|| {
                let mut n = answered.lock().unwrap_or_else(PoisonError::into_inner);
                *n += 1;
                if *n < order.len() {
                    part(self.merge());
                }
                None
            })
        };
        let ask = &ask;
        let failed: Vec<Fail> = std::thread::scope(|scope| {
            let threads: Vec<_> = order.iter().map(|&source| scope.spawn(move || ask(source))).collect();
            let lost = || Some(Fail::Other("The request stopped".into()));
            threads.into_iter().filter_map(|t| t.join().unwrap_or_else(|_| lost())).collect()
        });
        if failed.len() < order.len() {
            return Ok(self.merge());
        }
        let limits = failed.iter().map(|f| if let Fail::Limit(t) = f { Some(*t) } else { None });
        match limits.collect::<Option<Vec<i64>>>().and_then(|l| l.into_iter().min()) {
            Some(until) => Err(Fail::Limit(until)),
            None => Err(failed.into_iter().find(|f| matches!(f, Fail::Other(_))).unwrap_or(Fail::Limit(0))),
        }
    }

    // ---- One match

    fn find(&self, source: Source, chosen: &Chosen) -> Option<Ref> {
        let teams = [chosen.teams[0].as_str(), chosen.teams[1].as_str()];
        let s = self.state();
        let hit = s.lists[source as usize]
            .iter()
            .find(|m| same([&m.teams[0].name, &m.teams[1].name], &m.time, teams, &chosen.time));
        hit.map(|m| m.at.clone())
    }

    /// Makes sure we know how this source names the match. False: it doesn't have it.
    fn locate(&self, source: Source, chosen: &mut Chosen) -> Result<bool, Fail> {
        let i = source as usize;
        if chosen.refs[i].is_some() {
            return Ok(true);
        }
        if chosen.missing[i] > self.world.now() {
            return Ok(false);
        }
        let mut hit = self.find(source, chosen);
        if hit.is_none() {
            self.ask_list(source)?;
            hit = self.find(source, chosen);
        }
        if hit.is_none() {
            chosen.missing[i] = self.world.now() + 5 * MIN;
        }
        chosen.refs[i] = hit;
        Ok(chosen.refs[i].is_some())
    }

    fn ask(&self, source: Source, chosen: &mut Chosen, first: Source) -> Result<Option<Scored>, Fail> {
        if !self.locate(source, chosen)? {
            return Ok(None);
        }
        let ask = self.getter(source);
        let Answer { data, updated, wait } = match &mut chosen.refs[source as usize] {
            Some(Ref::Espn { league, event }) => espn::score(league, event, &mut chosen.open, &ask)?,
            Some(Ref::SportScore { slug, id }) => sportscore::score(slug, id, &ask)?,
            None => return Ok(None),
        };
        self.state().health[source as usize] = Health::default();
        Ok(Some(Scored { data, updated, wait, source, backup: source != first }))
    }

    pub fn score(&self, chosen: &mut Chosen) -> Result<Scored, Fail> {
        // A saved reference in the wrong place would ask the wrong source.
        for s in SOURCES {
            if chosen.refs[s as usize].as_ref().is_some_and(|r| Source::of(r) != s) {
                chosen.refs[s as usize] = None;
            }
        }
        let (order, health, now) = {
            let s = self.state();
            (s.mode.order(), s.health, self.world.now())
        };
        // Sources that failed a moment ago go last, so a broken one doesn't slow down every update.
        let resting = |s: &Source| health[*s as usize].retry_at > now;
        let mut queue: Vec<Source> = order.iter().copied().filter(|s| !resting(s)).collect();
        queue.extend(order.iter().copied().filter(resting));
        let (mut error, mut limit) = (None, i64::MAX);
        for source in queue {
            match self.ask(source, chosen, order[0]) {
                Ok(Some(r)) if source == order[0] && order.len() > 1 => {
                    return Ok(self.not_frozen(r, chosen, order[1], order[0]));
                }
                Ok(Some(r)) => return Ok(r),
                Ok(None) => {
                    let text = format!("This match isn’t available from {}", source.label());
                    error.get_or_insert(Fail::Other(text));
                }
                Err(Fail::Limit(until)) => limit = limit.min(until),
                Err(e) => {
                    let h = &mut self.state().health[source as usize];
                    h.fails += 1;
                    h.retry_at = self.world.now() + (15_000 << (h.fails - 1).min(6)).min(5 * MIN);
                    error = Some(e);
                }
            }
        }
        match error {
            Some(e) => {
                // Nothing answered: probably our own connection, so nobody has to rest for it.
                self.state().health.iter_mut().for_each(|h| h.retry_at = 0);
                Err(e)
            }
            None => Err(Fail::Limit(limit)),
        }
    }

    /// No new ball for three minutes in a live match: see whether the backup has moved on.
    fn not_frozen(&self, r: Scored, chosen: &mut Chosen, other: Source, first: Source) -> Scored {
        let (p, now) = (progress(&r.data), self.world.now());
        if p != chosen.progress {
            (chosen.progress, chosen.moved_at) = (p, now);
            return r;
        }
        let playing = r.data.status == Status::Live && r.data.status_text.is_empty();
        if !playing || now - chosen.moved_at < 3 * MIN || now - chosen.peek_at < 3 * MIN {
            return r;
        }
        chosen.peek_at = now;
        match self.ask(other, chosen, first) {
            Ok(Some(b)) if progress(&b.data) > p => {
                self.state().health[r.source as usize].retry_at = now + 2 * MIN;
                b
            }
            _ => r, // the backup can't tell us more
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::engine::{Chase, On, Snapshot, Tracker, What, normalize};
    use serde_json::json;
    use std::sync::atomic::{AtomicI64, Ordering::SeqCst};

    // ---- A tiny ESPN and SportScore. Field names and shapes follow the live IND v SL feeds of 27 Dec 2026.
    const T0: &str = "2026-12-27T13:30Z";

    fn st(o: &[(&str, Value)]) -> Value {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
        let stats: Vec<Value> = o.iter().map(|(n, v)| json!({ "name": n, "displayValue": text(v) })).collect();
        json!({ "categories": [{ "stats": stats }] })
    }
    fn ath(id: &str, name: &str) -> Value {
        json!({ "id": id, "displayName": name })
    }
    fn batted(runs: i32, faced: i32, fours: i32, sixes: i32, place: i32) -> Value {
        let s = st(&[
            ("batted", json!(1)),
            ("runs", json!(runs)),
            ("ballsFaced", json!(faced)),
            ("fours", json!(fours)),
            ("sixes", json!(sixes)),
            ("outs", json!(0)),
            ("battingPosition", json!(place)),
        ]);
        json!([{ "period": 1, "linescores": [{ "statistics": s }] }])
    }
    fn sum(runs: i32, overs: &str) -> Value {
        let mut line =
            json!({ "period": 1, "isBatting": true, "runs": runs, "wickets": 3, "overs": overs, "target": 0 });
        line["statistics"] = st(&[("ballLimit", json!(120)), ("extras", json!(4))]);
        line["statistics"]["overs"] = json!([[{ "runs": "9", "wicket": [] }]]);
        let bowled = st(&[
            ("bowled", json!(1)),
            ("overs", json!("3")),
            ("conceded", json!(32)),
            ("wickets", json!(1)),
            ("bowlingPosition", json!(3)),
        ]);
        json!({
            "header": { "links": [], "league": { "name": "Sri Lanka tour of India" }, "competitions": [{
                "description": "3rd T20I", "date": T0, "status": { "summary": "India won toss & batted", "type": { "state": "in", "description": "Live" } },
                "competitors": [
                    { "homeAway": "home", "team": { "displayName": "India" }, "linescores": [line] },
                    { "homeAway": "away", "team": { "displayName": "Sri Lanka" }, "linescores": [{ "period": 1, "isBatting": false, "runs": 0, "wickets": 0, "overs": overs }] }
                ] }] },
            "rosters": [
                { "homeAway": "home", "roster": [
                    { "activeName": "striker", "athlete": ath("1", "Shreyas Iyer"), "linescores": batted(35, 22, 3, 1, 4) },
                    { "activeName": "non-striker", "athlete": ath("2", "Tilak Varma"), "linescores": batted(52, 28, 3, 3, 5) }] },
                { "homeAway": "away", "roster": [
                    { "activeName": "current bowler", "athlete": ath("9", "Tharindu Ratnayake"), "linescores": [{ "period": 1, "linescores": [{ "statistics": bowled }] }] }] }
            ]
        })
    }
    fn ball(n: i32, kind: &str, runs: i32, total: i32, bat: [i32; 4], bowl: [i32; 2], out: Option<&str>) -> Value {
        json!({
            "id": format!("1140{n}"), "sequence": 101_400 + n, "period": 1, "shortText": if out.is_some() { "Ratnayake to Iyer, OUT" } else { "x to y" },
            "playType": { "description": kind }, "scoreValue": runs,
            "dismissal": out.map_or(json!({ "dismissal": false }), |t| json!({ "dismissal": true, "text": t })),
            "over": { "unique": 14.0 + n as f64 / 100.0, "complete": n == 6 },
            "innings": { "runs": total, "wickets": if out.is_some() { 4 } else { 3 }, "balls": 84 + n, "ballLimit": 120, "target": 0 },
            "batsman": { "athlete": ath("1", "Shreyas Iyer"), "totalRuns": bat[0], "faced": bat[1], "fours": bat[2], "sixes": bat[3] },
            "otherBatsman": { "athlete": ath("2", "Tilak Varma"), "totalRuns": 52, "faced": 28, "fours": 3, "sixes": 3 },
            "bowler": { "athlete": ath("9", "Tharindu Ratnayake"), "overs": format!("3.{n}"), "conceded": bowl[0], "wickets": bowl[1] }
        })
    }
    fn four_balls() -> Vec<Value> {
        vec![
            ball(1, "six", 6, 186, [41, 23, 3, 2], [38, 1], None),
            ball(2, "six", 6, 192, [47, 24, 3, 3], [44, 1], None),
            ball(3, "four", 4, 196, [51, 25, 4, 3], [48, 1], None),
            ball(
                4,
                "out",
                0,
                196,
                [51, 26, 4, 3],
                [48, 2],
                Some("SS Iyer c Nissanka b Ratnayake 51 (26b 4x4 3x6) SR: 196.15"),
            ),
        ]
    }

    #[derive(Clone)]
    enum Down {
        No,
        Broken,
        Stop(&'static str),
    }
    struct Feeds {
        calls: usize,
        espn: Down,
        ss: Down,
        summary: Value,
        balls: Vec<Value>,
        page: i32,
        board: Option<Value>,
        ss_overs: &'static str,
    }
    struct Fake {
        feeds: Mutex<Feeds>,
        clock: AtomicI64,
    }
    impl World for Fake {
        fn get(&self, u: &str, _: Duration) -> Result<Reply, String> {
            let mut w = self.feeds.lock().unwrap();
            w.calls += 1;
            let reply = |status, retry_after: Option<&str>, body: Value| Reply {
                status,
                retry_after: retry_after.map(str::to_string),
                body: body.to_string().into_bytes(),
            };
            let espn = u.contains("/sports/cricket/") || u.contains("scoreboard/header");
            match if espn { &w.espn } else { &w.ss } {
                Down::No => {}
                Down::Broken => return Err("boom".into()),
                Down::Stop(after) => return Ok(reply(429, Some(after), json!({}))),
            }
            let body = if u.contains("/header") {
                json!({ "sports": [{ "leagues": [{ "id": "L", "name": "Sri Lanka tour of India", "events": [
                    { "id": "E1", "status": "in", "date": T0, "class": { "internationalClassId": "3" }, "fullStatus": { "type": { "description": "Live" } },
                      "competitors": [{ "homeAway": "home", "displayName": "India", "score": "180/3 (14/20 ov)" }, { "homeAway": "away", "displayName": "Sri Lanka", "score": "" }] },
                    { "id": "E2", "status": "in", "date": T0, "fullStatus": { "type": { "description": "Result" } },
                      "competitors": [{ "homeAway": "home", "displayName": "X" }, { "homeAway": "away", "displayName": "Y" }] }] }] }] })
            } else if u.contains("/summary") {
                w.summary.clone()
            } else if u.ends_with("/scoreboard") {
                let lines: Vec<Value> = w.board.iter().cloned().collect();
                json!({ "events": [{ "id": "E1", "competitions": [{ "competitors": [{ "linescores": lines }] }] }] })
            } else if u.contains("/playbyplay") {
                let here = u.ends_with(&format!("&page={}", w.page));
                json!({ "commentary": { "count": w.balls.len(), "pageCount": 1, "items": if here { w.balls.clone() } else { vec![] } } })
            } else if u.contains("/matches/") {
                json!({ "matches": [{ "url": "/cricket/match/ind-v-sl/", "home": "India", "away": "Sri Lanka", "status": "live", "time": T0,
                    "home_score_text": "150/3", "away_score_text": "0/0", "competition_popular": true }] })
            } else {
                json!({ "match": { "id": "ss1", "home": "India", "away": "Sri Lanka", "status": "live", "time": T0,
                    "home_innings": [{ "runs": 150, "wickets": 3, "overs": w.ss_overs }], "away_innings": [] } })
            };
            Ok(reply(200, None, body))
        }
        fn now(&self) -> i64 {
            self.clock.load(SeqCst)
        }
    }

    struct Test {
        world: Arc<Fake>,
        api: Api,
        m: Chosen,
    }
    impl Test {
        fn feeds(&self) -> MutexGuard<'_, Feeds> {
            self.world.feeds.lock().unwrap()
        }
        fn pass(&self, ms: i64) {
            self.world.clock.fetch_add(ms, SeqCst);
        }
        fn score(&mut self) -> Result<Scored, Fail> {
            self.api.score(&mut self.m)
        }
        fn snap(&mut self) -> Snapshot {
            normalize(&self.score().unwrap().data)
        }
        /// Runs, wickets and balls of the innings that is on.
        fn line(&mut self) -> (i32, i32, i32) {
            let s = self.snap();
            let i = s.innings.last().unwrap();
            (i.runs, i.wickets, i.balls)
        }
        fn source(&mut self) -> Source {
            self.score().unwrap().source
        }
    }
    fn api_with(world: &Arc<Fake>, usage: [Usage; 2], mode: Mode) -> Api {
        Api::new(world.clone(), usage, mode)
    }
    fn start() -> Test {
        let feeds = Feeds {
            calls: 0,
            espn: Down::No,
            ss: Down::No,
            summary: sum(180, "14"),
            balls: vec![],
            page: 7,
            board: None,
            ss_overs: "12",
        };
        let world =
            Arc::new(Fake { feeds: Mutex::new(feeds), clock: AtomicI64::new(time::parse(T0).unwrap() + 3_600_000) });
        let api = api_with(&world, Default::default(), Mode::Auto);
        let m = Chosen::from(&api.list(|_| {}).unwrap()[0]);
        Test { world, api, m }
    }

    #[test]
    fn one_list_with_the_same_match_from_two_sources_once() {
        let t = start();
        let parts = Mutex::new(Vec::new());
        let l = t.api.list(|p| parts.lock().unwrap().push(p.len())).unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].refs.iter().all(Option::is_some));
        assert_eq!(*parts.lock().unwrap(), [1]);
        assert_eq!((l[0].teams[0].score.as_str(), l[0].teams[0].code.as_str()), ("180/3", "IND"));
        assert_eq!(t.api.known(), l);
    }

    #[test]
    fn newest_balls_go_on_top_of_a_summary_that_is_behind() {
        let mut t = start();
        let mut tracker = Tracker::default();
        tracker.update(&mut t.snap());
        t.feeds().balls = four_balls();
        let r = t.score().unwrap();
        assert_eq!((r.source, r.backup), (Source::Espn, false));
        let mut s = normalize(&r.data);
        let ev = tracker.update(&mut s);
        let cur = &s.innings[0];
        assert_eq!((cur.runs, cur.wickets, cur.balls), (196, 4, 88));
        assert_eq!(s.recent.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["6", "6", "4", "W"]);
        let what: Vec<What> = ev.into_iter().map(|e| e.what).collect();
        let how = "c Nissanka b Ratnayake".to_string();
        assert_eq!(
            what,
            [What::Four { count: 1 }, What::Six { count: 2 }, What::Milestone { mark: 50 }, What::Wicket { how }]
        );
        let bowler = s.bowler.unwrap();
        assert_eq!((bowler.overs().as_str(), bowler.wickets), ("3.4", 2));
        assert_eq!(s.batters.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Tilak Varma"]);
        assert_eq!((cur.overs.len(), cur.overs[14].runs, cur.overs[14].wickets), (15, 16, 1));
    }

    #[test]
    fn an_old_copy_never_moves_the_score_backwards() {
        let mut t = start();
        t.score().unwrap();
        t.feeds().balls = four_balls();
        t.score().unwrap();
        (t.feeds().summary, t.feeds().balls) = (sum(150, "12"), vec![]);
        assert_eq!(t.line(), (196, 4, 88));
    }

    #[test]
    fn the_scoreboard_is_used_when_quicker_and_ignored_when_behind() {
        let mut t = start();
        t.score().unwrap();
        let line = |runs, overs| {
            Some(json!({ "period": 1, "isBatting": true, "isCurrent": 1, "runs": runs, "wickets": 3, "overs": overs }))
        };
        (t.feeds().balls, t.feeds().board) = (four_balls()[..2].to_vec(), line(196, 14.3));
        assert_eq!(t.line(), (196, 3, 87));
        (t.feeds().balls, t.feeds().board) = (four_balls(), line(192, 14.2));
        assert_eq!(t.line(), (196, 4, 88));
    }

    #[test]
    fn second_innings_is_noticed_from_the_scoreboard_then_read_ball_by_ball() {
        let mut t = start();
        t.score().unwrap();
        t.feeds().balls = four_balls();
        t.score().unwrap();
        t.feeds().board =
            Some(json!({ "period": 2, "isBatting": true, "isCurrent": 1, "runs": 4, "wickets": 0, "overs": 0.1 }));
        assert_eq!(t.score().unwrap().wait, 2000); // the summary isn't there yet: look again at once
        let mut s = sum(196, "14.4");
        let line = json!({ "period": 2, "isBatting": true, "runs": 0, "wickets": 0, "overs": 0, "target": 197, "statistics": st(&[("ballLimit", json!(120)), ("extras", json!(0))]) });
        s["header"]["competitions"][0]["competitors"][1]["linescores"].as_array_mut().unwrap().push(line);
        t.feeds().summary = s;
        t.score().unwrap();
        let mut b = ball(1, "four", 4, 4, [4, 1, 1, 0], [4, 0], None);
        for (k, v) in [
            ("id", json!("210")),
            ("sequence", json!(200_001)),
            ("period", json!(2)),
            ("over", json!({ "unique": 0.01, "complete": false })),
            ("innings", json!({ "runs": 4, "wickets": 0, "balls": 1, "ballLimit": 120, "target": 197 })),
            ("bowler", json!({ "athlete": ath("5", "Mohammed Siraj"), "overs": "0.1", "conceded": 4, "wickets": 0 })),
        ] {
            b[k] = v;
        }
        (t.feeds().balls, t.feeds().page) = (vec![b], 1);
        let n = t.snap();
        assert_eq!((n.innings.len(), n.innings[1].side), (2, crate::score::engine::Side::Away));
        assert_eq!(n.chase, Some(Chase { target: 197, need: 193, balls_left: Some(119) }));
        assert_eq!(n.recent.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), ["4"]);
    }

    #[test]
    fn strike_swaps_for_odd_runs_and_at_the_end_of_an_over() {
        let on = |b: Value| {
            let mut t = start();
            t.score().unwrap();
            t.feeds().balls = vec![b];
            t.snap().innings[0].batting.iter().find(|x| x.on == On::Striker).unwrap().name.clone()
        };
        assert_eq!(on(four_balls().remove(0)), "Shreyas Iyer");
        assert_eq!(on(ball(1, "run", 1, 181, [36, 23, 3, 1], [33, 1], None)), "Tilak Varma");
        assert_eq!(on(ball(6, "no run", 0, 180, [35, 23, 3, 1], [32, 1], None)), "Tilak Varma");
        assert_eq!(on(ball(6, "run", 1, 181, [36, 23, 3, 1], [33, 1], None)), "Shreyas Iyer");
    }

    #[test]
    fn espn_down_the_backup_answers_at_once_and_espn_returns_when_it_recovers() {
        let mut t = start();
        t.feeds().espn = Down::Broken;
        let r = t.score().unwrap();
        assert_eq!((r.source, r.backup), (Source::SportScore, true));
        t.feeds().espn = Down::No;
        let n = t.feeds().calls;
        assert_eq!(t.source(), Source::SportScore); // still resting: goes straight to the backup
        assert_eq!(t.feeds().calls, n + 1);
        t.pass(20_000);
        assert_eq!(t.source(), Source::Espn);
    }

    #[test]
    fn a_limit_switches_the_source_and_is_reported_only_when_all_have_one() {
        let mut t = start();
        t.feeds().espn = Down::Stop("600");
        assert_eq!(t.source(), Source::SportScore);
        let n = t.feeds().calls;
        assert_eq!(t.source(), Source::SportScore);
        assert_eq!(t.feeds().calls, n + 1);
        t.feeds().ss = Down::Stop("300");
        let now = t.api.now();
        assert_eq!(t.score().err(), Some(Fail::Limit(now + 300_000))); // the one that ends first
        assert_eq!(t.api.list(|_| {}).err(), Some(Fail::Limit(now + 300_000)));
    }

    #[test]
    fn our_own_daily_limit_holds_and_resets_after_a_day() {
        let mut t = start();
        let now = t.api.now();
        let used = |start| [Usage::default(), Usage { start, count: 9000, blocked_until: 0 }];
        t.api = api_with(&t.world, used(now), Mode::Only(Source::SportScore));
        let n = t.feeds().calls;
        assert_eq!(t.score().err(), Some(Fail::Limit(now + DAY)));
        assert_eq!(t.feeds().calls, n);
        t.api = api_with(&t.world, used(now - 90_000_000), Mode::Only(Source::SportScore));
        assert_eq!(t.source(), Source::SportScore);
        assert_eq!(t.api.usage()[1].count, 1);
    }

    #[test]
    fn no_connection_is_not_a_limit_and_nothing_is_put_to_rest() {
        let mut t = start();
        (t.feeds().espn, t.feeds().ss) = (Down::Broken, Down::Broken);
        assert_eq!(t.score().err(), Some(Fail::Other("boom".into())));
        (t.feeds().espn, t.feeds().ss) = (Down::No, Down::No);
        assert_eq!(t.source(), Source::Espn);
    }

    #[test]
    fn a_frozen_espn_gives_way_only_to_a_backup_that_is_ahead() {
        let mut t = start();
        t.score().unwrap();
        t.pass(200_000);
        assert_eq!(t.source(), Source::Espn); // the backup is behind
        t.feeds().ss_overs = "16";
        t.pass(200_000);
        assert_eq!(t.source(), Source::SportScore);
    }

    #[test]
    fn a_match_is_found_again_from_its_teams_after_a_restart() {
        let mut t = start();
        t.api = api_with(&t.world, Default::default(), Mode::Auto);
        t.m = Chosen::new([None, None], ["Sri Lanka".into(), "India".into()], T0.into());
        assert_eq!(t.source(), Source::Espn);
        t.m = Chosen::new([None, None], ["Kenya".into(), "India".into()], T0.into());
        assert!(matches!(t.score().err(), Some(Fail::Other(e)) if e.contains("isn’t available")));
    }
}
