//! Turns match data into a simple snapshot, and compares snapshots to find what just happened (four, six, wicket, over
//! and so on).

use std::collections::HashMap;

const CODES: &[(&str, &str)] = &[
    ("india", "IND"),
    ("sri lanka", "SL"),
    ("australia", "AUS"),
    ("england", "ENG"),
    ("pakistan", "PAK"),
    ("new zealand", "NZ"),
    ("south africa", "SA"),
    ("bangladesh", "BAN"),
    ("afghanistan", "AFG"),
    ("west indies", "WI"),
    ("ireland", "IRE"),
    ("zimbabwe", "ZIM"),
    ("netherlands", "NED"),
    ("scotland", "SCO"),
    ("nepal", "NEP"),
    ("namibia", "NAM"),
    ("oman", "OMA"),
    ("united arab emirates", "UAE"),
    ("usa", "USA"),
    ("chennai super kings", "CSK"),
    ("mumbai indians", "MI"),
    ("royal challengers bengaluru", "RCB"),
    ("kolkata knight riders", "KKR"),
    ("sunrisers hyderabad", "SRH"),
    ("rajasthan royals", "RR"),
    ("delhi capitals", "DC"),
    ("punjab kings", "PBKS"),
    ("gujarat titans", "GT"),
    ("lucknow super giants", "LSG"),
];
const COLORS: &[(&str, Rgb)] = &[
    ("IND", Rgb(0x3d, 0x8b, 0xff)),
    ("SL", Rgb(0xf2, 0xb6, 0x32)),
    ("AUS", Rgb(0xff, 0xcd, 0x00)),
    ("ENG", Rgb(0xe0, 0x45, 0x5a)),
    ("PAK", Rgb(0x2f, 0xb3, 0x6d)),
    ("NZ", Rgb(0x9a, 0xa7, 0xb5)),
    ("SA", Rgb(0x2f, 0xa6, 0x6a)),
    ("BAN", Rgb(0x19, 0xa9, 0x74)),
    ("AFG", Rgb(0x4a, 0x7d, 0xff)),
    ("WI", Rgb(0xb4, 0x36, 0x5e)),
    ("CSK", Rgb(0xf9, 0xcd, 0x05)),
    ("MI", Rgb(0x2f, 0x7f, 0xd6)),
    ("RCB", Rgb(0xe5, 0x38, 0x3b)),
    ("KKR", Rgb(0x8a, 0x5b, 0xd1)),
    ("SRH", Rgb(0xff, 0x7a, 0x2f)),
    ("RR", Rgb(0xea, 0x5a, 0xa0)),
    ("DC", Rgb(0x3b, 0x6f, 0xd4)),
    ("PBKS", Rgb(0xe2, 0x3b, 0x4e)),
    ("GT", Rgb(0x5b, 0x7a, 0xa8)),
    ("LSG", Rgb(0x38, 0xbd, 0xf2)),
];
/// The feed uses full legal names for some players.
const ALIASES: &[(&str, &str)] =
    &[("Namboori Thakur Tilak Varma", "Tilak Varma"), ("Vaibhav Suryavanshi", "Vaibhav Sooryavanshi")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Side {
    #[default]
    Home,
    Away,
}
impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::Home => Side::Away,
            Side::Away => Side::Home,
        }
    }
    pub fn read(text: &str) -> Option<Self> {
        match text {
            "home" => Some(Side::Home),
            "away" => Some(Side::Away),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Upcoming,
    Live,
    Finished,
}

// ---- What the sources deliver

/// One line of a team's score. A Test has two for each team.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Headline {
    pub runs: i32,
    pub wickets: i32,
    pub balls: i32,
    pub super_over: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum On {
    #[default]
    No,
    Striker,
    NonStriker,
    Bowling,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Batter {
    pub key: String,
    pub name: String,
    pub runs: i32,
    pub balls: i32,
    pub fours: i32,
    pub sixes: i32,
    pub out: bool,
    pub dismissal: String,
    pub on: On,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bowler {
    pub key: String,
    pub name: String,
    pub balls: i32,
    pub runs: i32,
    pub wickets: i32,
    pub on: On,
}
impl Bowler {
    pub fn overs(&self) -> String {
        to_overs(self.balls)
    }
    pub fn economy(&self) -> f64 {
        if self.balls > 0 { self.runs as f64 / self.balls as f64 * 6.0 } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct OverSum {
    pub runs: i32,
    pub wickets: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Dot,
    Run,
    Four,
    Six,
    Wicket,
    Extra,
}

/// One delivery.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Ball {
    pub id: String,
    pub over: i32,
    /// Counts as one of the six: not a wide or a no ball.
    pub legal: bool,
    pub kind: Kind,
    pub label: String,
    pub runs: i32,
    /// The over is complete after this ball.
    pub done: bool,
}

/// A scorecard. `side` is empty when the source doesn't say who bats.
#[derive(Clone, Debug, Default)]
pub struct Card {
    pub side: Option<Side>,
    pub runs: i32,
    pub extras: i32,
    pub per_over: Vec<OverSum>,
    pub batting: Vec<Batter>,
    pub bowling: Vec<Bowler>,
}

/// A match as a source tells it.
#[derive(Clone, Debug, Default)]
pub struct Match {
    pub id: String,
    pub url: String,
    pub home: String,
    pub away: String,
    pub status: Status,
    pub status_text: String,
    pub time: String,
    pub competition: String,
    pub result: String,
    pub note: String,
    pub max_balls: i32,
    pub target: i32,
    pub home_innings: Vec<Headline>,
    pub away_innings: Vec<Headline>,
    pub cards: Vec<Card>,
    pub recent: Vec<Ball>,
}

// ---- What the interface shows

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Team {
    pub name: String,
    pub code: String,
    pub color: Rgb,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Innings {
    pub side: Side,
    pub runs: i32,
    pub wickets: i32,
    pub balls: i32,
    pub super_over: bool,
    pub extras: i32,
    pub overs: Vec<OverSum>,
    pub batting: Vec<Batter>,
    pub bowling: Vec<Bowler>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chase {
    pub target: i32,
    pub need: i32,
    pub balls_left: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Snapshot {
    pub id: String,
    pub url: String,
    pub status: Status,
    pub status_text: String,
    pub time: String,
    pub competition: String,
    pub result: String,
    pub note: String,
    /// Rain, tea, stumps and so on. Empty while play is on.
    pub pause: String,
    pub home: Team,
    pub away: Team,
    pub innings: Vec<Innings>,
    pub chase: Option<Chase>,
    /// Balls in an innings, or 0 when there is no limit.
    pub limit: i32,
    pub recent: Vec<Ball>,
    // Filled in by the tracker, which remembers what came before
    pub batters: Vec<Batter>,
    pub bowler: Option<Bowler>,
    pub last_out: String,
}
impl Snapshot {
    pub fn team(&self, side: Side) -> &Team {
        match side {
            Side::Home => &self.home,
            Side::Away => &self.away,
        }
    }
    /// The balls of the over that is being bowled, or that has just ended.
    pub fn this_over(&self) -> &[Ball] {
        let Some(last) = self.recent.last() else { return &[] };
        let from = self.recent.iter().rposition(|b| b.over != last.over).map_or(0, |i| i + 1);
        &self.recent[from..]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Four { count: i32 },
    Six { count: i32 },
    Wicket { how: String },
    Milestone { mark: i32 },
    Over { number: i32, bowler: String, runs: Option<i32> },
    Innings { target: Option<i32>, team: String },
    Result { text: String },
}

/// Something worth a short animation.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub what: What,
    pub player: String,
    /// The player's runs and balls, such as `52 (31)`.
    pub detail: String,
    pub score: String,
}

// ---- Names, colours and numbers

fn strip_brackets(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open..].find(')') else { break };
        out.push_str(rest[..open].trim_end());
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// The short name of a team: IND, SL-W, IND U19, or the first letters of an unknown one.
pub fn team_code(name: &str) -> String {
    let name = strip_brackets(name);
    let (mut base, mut suffix) = (name.as_str(), "");
    if let Some((front, last)) = name.rsplit_once(char::is_whitespace) {
        match last.to_lowercase().as_str() {
            "women" | "w" => (base, suffix) = (front.trim_end(), "-W"),
            "u19" => (base, suffix) = (front.trim_end(), " U19"),
            _ => {}
        }
    }
    let low = base.to_lowercase();
    if let Some((_, code)) = CODES.iter().find(|(n, _)| *n == low) {
        return format!("{code}{suffix}");
    }
    let words: Vec<&str> = base.split_whitespace().collect();
    let short: String = if words.len() > 1 {
        words.iter().filter_map(|w| w.chars().next()).collect()
    } else {
        base.chars().take(3).collect()
    };
    short.to_uppercase().chars().take(4).collect()
}

pub fn team_color(name: &str) -> Rgb {
    let code = team_code(name);
    let code = code.strip_suffix("-W").or(code.strip_suffix(" U19")).unwrap_or(&code);
    if let Some((_, c)) = COLORS.iter().find(|(n, _)| *n == code) {
        return *c;
    }
    // Any other team gets its own steady hue, the same one as in the Electron app.
    let mut units = [0u16; 2];
    let hue = name.chars().fold(0u32, |h, c| (h * 31 + c.encode_utf16(&mut units)[0] as u32) % 360);
    hsl(hue as f32, 0.7, 0.6)
}

fn hsl(hue: f32, saturation: f32, light: f32) -> Rgb {
    let a = saturation * light.min(1.0 - light);
    let part = |n: f32| {
        let k = (n + hue / 30.0) % 12.0;
        ((light - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u8
    };
    Rgb(part(0.0), part(8.0), part(4.0))
}

/// First and last name only, so it fits.
pub fn player_name(full: &str) -> String {
    if let Some((_, short)) = ALIASES.iter().find(|(n, _)| *n == full) {
        return short.to_string();
    }
    let words: Vec<&str> = full.split_whitespace().collect();
    match words[..] {
        [first, .., last] if words.len() > 2 => format!("{first} {last}"),
        _ => words.join(" "),
    }
}

/// `14.3` overs is 87 balls.
pub fn to_balls(overs: &str) -> i32 {
    let mut parts = overs.trim().split('.');
    let mut next = || {
        let digits: String = parts.next().unwrap_or("").chars().take_while(char::is_ascii_digit).take(6).collect();
        digits.parse::<i32>().unwrap_or(0)
    };
    (next() * 6 + next()).min(100_000)
}

/// 87 balls is `14.3`, and 84 is `14`.
pub fn to_overs(balls: i32) -> String {
    if balls % 6 == 0 { (balls / 6).to_string() } else { format!("{}.{}", balls / 6, balls % 6) }
}

/// Balls in an innings, guessed from the name of the competition.
fn usual_limit(competition: &str) -> i32 {
    let c = competition.to_lowercase();
    const SHORT: &[&str] = &["t20", "twenty20", "super smash", "big bash", "bbl", "sa20", "ipl", "indian premier"];
    if SHORT.iter().any(|s| c.contains(s)) {
        return 120;
    }
    let one_day = c.match_indices("one").any(|(i, _)| {
        let rest = &c[i + 3..];
        rest.starts_with("day") || rest.chars().nth(1).is_some_and(|_| rest.chars().skip(1).take(3).eq("day".chars()))
    });
    let odi = c.split(|ch: char| !ch.is_alphanumeric() && ch != '_').any(|w| w == "odi");
    if odi || one_day || c.contains("vijay hazare") || c.contains("world cup 50") { 300 } else { 0 }
}

fn retired(dismissal: &str) -> bool {
    dismissal.to_lowercase().contains("retired")
}

/// The side named in a text such as `2nd innings (away)`.
fn side_in(text: &str) -> Option<Side> {
    let t = text.to_lowercase();
    match (t.find("(home)"), t.find("(away)")) {
        (Some(h), Some(a)) => Some(if h < a { Side::Home } else { Side::Away }),
        (Some(_), None) => Some(Side::Home),
        (None, Some(_)) => Some(Side::Away),
        _ => None,
    }
}

/// `2nd innings (home)`, `In progress` and `Live` mean that play is on.
fn play_is_on(text: &str) -> bool {
    let t = text.to_lowercase();
    let ordinal = {
        let mut c = t.chars();
        let start = c.next().is_some_and(|c| c.is_ascii_digit())
            && c.by_ref().take(2).filter(|c| c.is_ascii_alphanumeric() || *c == '_').count() == 2;
        start && c.as_str().starts_with(" innings (")
    };
    ordinal || t.starts_with("in progress") || t.starts_with("live")
}

pub fn normalize(m: &Match) -> Snapshot {
    let team = |name: &str| Team {
        name: if name.is_empty() { "?".into() } else { name.into() },
        code: team_code(name),
        color: team_color(name),
    };
    let heads = |s: Side| match s {
        Side::Home => &m.home_innings,
        Side::Away => &m.away_innings,
    };
    let said = side_in(&m.status_text);

    let mut innings: Vec<Innings> = m
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let gap = |s: Side| heads(s).iter().map(|x| (x.runs - c.runs).abs()).min().unwrap_or(i32::MAX);
            let guess = if gap(Side::Home) <= gap(Side::Away) { Side::Home } else { Side::Away };
            let side = c.side.or(said.filter(|_| i + 1 == m.cards.len())).unwrap_or(guess);
            let batting: Vec<Batter> =
                c.batting.iter().map(|b| Batter { name: player_name(&b.key), ..b.clone() }).collect();
            let bowling: Vec<Bowler> =
                c.bowling.iter().map(|b| Bowler { name: player_name(&b.key), ..b.clone() }).collect();
            // The headline and the scorecard update a few seconds apart: use whichever is ahead.
            let head = heads(side).iter().min_by_key(|x| (x.runs - c.runs).abs()).copied().unwrap_or_default();
            let fallen = batting.iter().filter(|b| b.out && !retired(&b.dismissal)).count() as i32;
            Innings {
                side,
                runs: head.runs.max(c.runs),
                wickets: head.wickets.max(fallen),
                balls: head.balls.max(bowling.iter().map(|b| b.balls).fold(0, i32::saturating_add)),
                super_over: false,
                extras: c.extras,
                overs: c.per_over.clone(),
                batting,
                bowling,
            }
        })
        .collect();

    // Some smaller matches have a score but no scorecard.
    if innings.is_empty() {
        let side = said.or_else(|| {
            [Side::Home, Side::Away]
                .into_iter()
                .filter(|s| heads(*s).iter().any(|i| i.balls != 0 || i.runs != 0))
                .min_by_key(|s| heads(*s).last().map_or(0, |i| i.balls))
        });
        if let Some(side) = side
            && let Some(last) = heads(side).last()
        {
            innings.push(Innings {
                side,
                runs: last.runs,
                wickets: last.wickets,
                balls: last.balls,
                super_over: last.super_over,
                ..Default::default()
            });
        }
    }

    let limit = if m.max_balls > 0 { m.max_balls } else { usual_limit(&m.competition) };
    let live = m.status == Status::Live;
    let mut chase = None;
    if let Some(cur) = innings.last().filter(|_| live) {
        let left = (limit - cur.balls).max(0);
        if m.target > 0 {
            chase = Some(Chase {
                target: m.target,
                need: (m.target - cur.runs).max(0),
                balls_left: (limit > 0).then_some(left),
            });
        } else if limit > 0 && !cur.super_over {
            let first = heads(cur.side.other()).iter().find(|i| !i.super_over && i.balls > 0);
            let own = heads(cur.side).iter().filter(|i| !i.super_over).count();
            if let Some(first) = first.filter(|_| own <= 1) {
                let target = first.runs + 1;
                chase = Some(Chase { target, need: (target - cur.runs).max(0), balls_left: Some(left) });
            }
        }
    }

    Snapshot {
        id: if m.id.is_empty() { m.url.clone() } else { m.id.clone() },
        url: m.url.clone(),
        status: m.status,
        status_text: m.status_text.clone(),
        time: m.time.clone(),
        competition: m.competition.clone(),
        result: m.result.clone(),
        note: m.note.clone(),
        pause: if live && !play_is_on(&m.status_text) { m.status_text.clone() } else { String::new() },
        home: team(&m.home),
        away: team(&m.away),
        innings,
        chase,
        limit,
        recent: m.recent.clone(),
        ..Default::default()
    }
}

// ---- What just happened

#[derive(Default)]
pub struct Tracker {
    /// The last snapshot's id and how many innings it had.
    seen: Option<(String, usize)>,
    marks: HashMap<String, i32>,
    over_base: HashMap<String, (i32, i32)>,
    bowler: Option<String>,
    done: bool,
    last_out: String,
}

impl Tracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Raises a high-water mark and returns how far it moved, so a score correction never replays an event.
    fn bump(&mut self, key: String, value: i32) -> i32 {
        let old = self.marks.entry(key).or_insert(0);
        let up = (value - *old).max(0);
        *old = value.max(*old);
        up
    }

    /// Adds who is batting and bowling to the snapshot, and returns what is new since the one before.
    pub fn update(&mut self, next: &mut Snapshot) -> Vec<Moment> {
        let first = self.seen.as_ref().is_none_or(|(id, _)| *id != next.id);
        if first {
            self.reset();
        }
        let before_innings = self.seen.as_ref().map_or(0, |(_, n)| *n);
        let mut events: Vec<Moment> = Vec::new();
        let newest = next.innings.len().wrapping_sub(1);

        for (k, inn) in next.innings.iter().enumerate() {
            let score = format!("{} {}/{}", next.team(inn.side).code, inn.runs, inn.wickets);
            let moment = |what, player: &str, detail: &str| Moment {
                what,
                player: player.into(),
                detail: detail.into(),
                score: score.clone(),
            };
            let mut late = Vec::new();
            for b in &inn.batting {
                let id = format!("{k}|{}|", b.key);
                let fours = self.bump(format!("{id}4"), b.fours);
                let sixes = self.bump(format!("{id}6"), b.sixes);
                let before = self.marks.get(&format!("{id}r")).copied().unwrap_or(0);
                self.bump(format!("{id}r"), b.runs);
                let out = self.bump(format!("{id}out"), b.out as i32) > 0;
                let line = format!("{} ({})", b.runs, b.balls);
                if fours > 0 {
                    events.push(moment(What::Four { count: fours }, &b.name, &line));
                }
                if sixes > 0 {
                    events.push(moment(What::Six { count: sixes }, &b.name, &line));
                }
                let mark = b.runs / 50 * 50;
                if mark >= 50 && before < mark {
                    events.push(moment(What::Milestone { mark }, &b.name, &line));
                }
                if out && !retired(&b.dismissal) {
                    late.push(moment(What::Wicket { how: b.dismissal.clone() }, &b.name, &line));
                }
            }
            // No scorecard: the headline can still tell us about wickets.
            if self.bump(format!("{k}|w"), inn.wickets) > 0 && inn.batting.is_empty() {
                late.push(moment(What::Wicket { how: String::new() }, "", ""));
            }
            events.append(&mut late);

            let mut over: Option<(String, Option<i32>)> = None;
            for b in &inn.bowling {
                let id = format!("{k}|{}", b.key);
                let old = self.marks.get(&format!("{id}|balls")).copied().unwrap_or(0);
                if self.bump(format!("{id}|balls"), b.balls) > 0 && k == newest {
                    self.bowler = Some(b.key.clone());
                }
                let base = self.over_base.get(&id).copied().or(if first { None } else { Some((0, 0)) });
                let whole = b.balls / 6;
                if old / 6 < whole {
                    let exact = base.filter(|(overs, _)| *overs == whole - 1 && b.balls % 6 == 0);
                    over = Some((b.name.clone(), exact.map(|(_, runs)| b.runs - runs)));
                }
                if b.balls % 6 == 0 {
                    self.over_base.insert(id, (whole, b.runs));
                }
            }
            let up = self.bump(format!("{k}|overs"), inn.balls / 6);
            if up > 0 {
                let (bowler, runs) = over.unwrap_or_default();
                let runs = runs.filter(|_| up == 1);
                events.push(moment(What::Over { number: inn.balls / 6, bowler, runs }, "", ""));
            }
        }

        if let Some(cur) = next.innings.last() {
            let mut in_over = cur.bowling.iter().filter(|b| b.balls % 6 != 0);
            if first {
                self.bowler = match (in_over.next(), in_over.next()) {
                    (Some(only), None) => Some(only.key.clone()),
                    _ => None,
                };
            } else if before_innings > 0 && before_innings < next.innings.len() {
                let last = &next.innings[newest - 1];
                let team = next.team(cur.side).code.clone();
                let start = format!("{team} ");
                let at = events.iter().position(|e| e.score.starts_with(&start)).unwrap_or(events.len());
                let score = format!("{} {}/{}", next.team(last.side).code, last.runs, last.wickets);
                let what = What::Innings { target: next.chase.map(|c| c.target), team };
                events.insert(at, Moment { what, player: String::new(), detail: String::new(), score });
            }
            if let Some(named) = cur.bowling.iter().find(|b| b.on == On::Bowling) {
                self.bowler = Some(named.key.clone());
            }
            let bowler = cur.bowling.iter().find(|b| Some(&b.key) == self.bowler.as_ref()).cloned();
            let mut batters: Vec<Batter> = cur.batting.iter().filter(|b| b.on != On::No && !b.out).cloned().collect();
            if batters.is_empty() {
                let still: Vec<&Batter> = cur.batting.iter().filter(|b| !b.out).collect();
                batters = still[still.len().saturating_sub(2)..].iter().map(|b| (*b).clone()).collect();
            }
            // On the first look the feed doesn't say who fell last, so only wickets seen live count.
            if !first
                && let Some(w) =
                    events.iter().rev().find(|e| matches!(e.what, What::Wicket { .. }) && !e.player.is_empty())
            {
                self.last_out = format!("{} {}", w.player, w.detail);
            }
            let mut outs = cur.batting.iter().filter(|b| b.out);
            let last_out = match (outs.next(), outs.next()) {
                (None, _) => String::new(),
                (Some(b), None) => {
                    self.last_out = format!("{} {} ({})", b.name, b.runs, b.balls);
                    self.last_out.clone()
                }
                _ => self.last_out.clone(),
            };
            (next.bowler, next.batters, next.last_out) = (bowler, batters, last_out);
        }
        if next.status == Status::Finished && !self.done {
            self.done = true;
            let text = if next.result.is_empty() { "Match finished".to_string() } else { next.result.clone() };
            events.push(Moment {
                what: What::Result { text },
                player: String::new(),
                detail: String::new(),
                score: String::new(),
            });
        }
        self.seen = Some((next.id.clone(), next.innings.len()));
        if first { Vec::new() } else { events }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    // Shapes and numbers copied from the live IND v SL T20I on 27 Dec 2026, as in test/fixtures.js.
    fn bat(name: &str, runs: i32, balls: i32, fours: i32, sixes: i32, how: &str) -> Batter {
        let out = !how.is_empty();
        let dismissal = if out { how.into() } else { "not out".into() };
        Batter { key: name.into(), runs, balls, fours, sixes, out, dismissal, ..Default::default() }
    }
    fn bowl(name: &str, overs: &str, runs: i32, wickets: i32) -> Bowler {
        Bowler { key: name.into(), balls: to_balls(overs), runs, wickets, ..Default::default() }
    }
    fn head(runs: i32, wickets: i32, overs: &str) -> Headline {
        Headline { runs, wickets, balls: to_balls(overs), super_over: false }
    }
    fn make(runs: i32, overs: &str, total: i32, iyer: Batter, tilak: Batter, malinga: Bowler) -> Match {
        Match {
            id: "y0or5wc58928rwz".into(),
            url: "/cricket/match/india-vs-sri-lanka/".into(),
            home: "India".into(),
            away: "Sri Lanka".into(),
            status: Status::Live,
            status_text: "1st innings (home)".into(),
            time: "2026-12-27T13:30:00+00:00".into(),
            competition: "T20 Series India vs. Sri Lanka".into(),
            home_innings: vec![head(runs, 3, overs)],
            away_innings: vec![head(0, 0, "0")],
            cards: vec![Card {
                runs: total,
                extras: 6,
                batting: vec![
                    bat("Vaibhav Suryavanshi", 66, 25, 5, 7, "c & b Vijayakanth Viyaskanth"),
                    bat("Abhishek Sharma", 6, 4, 0, 1, "c Dasun Shanaka b Tharindu Ratnayake"),
                    bat("Ishan Pranav Kumar Pandey Kishan", 15, 7, 2, 1, "c & b Eshan Malinga"),
                    iyer,
                    tilak,
                ],
                bowling: vec![
                    bowl("Nuwan Thushara", "1", 12, 0),
                    bowl("Chamindu Wickramasinghe", "1", 33, 0),
                    bowl("Tharindu Ratnayake", "2", 20, 1),
                    malinga,
                    bowl("Kongala Liyanage Janith Vimukthi", "1", 17, 0),
                    bowl("Vijayakanth Viyaskanth", "1", 4, 1),
                ],
                ..Default::default()
            }],
            ..Default::default()
        }
    }
    const IYER: &str = "Shreyas Santosh Iyer";
    const TILAK: &str = "Namboori Thakur Tilak Varma";
    fn a() -> Match {
        let (i, t) = (bat(IYER, 12, 7, 2, 0, ""), bat(TILAK, 5, 3, 0, 0, ""));
        make(106, "7", 110, i, t, bowl("Eshan Malinga", "1.2", 23, 1))
    }
    fn b() -> Match {
        let (i, t) = (bat(IYER, 12, 7, 2, 0, ""), bat(TILAK, 7, 5, 0, 0, ""));
        make(110, "7.3", 112, i, t, bowl("Eshan Malinga", "1.4", 25, 1))
    }

    fn see(t: &mut Tracker, m: &Match) -> (Snapshot, Vec<Moment>) {
        let mut s = normalize(m);
        let ev = t.update(&mut s);
        (s, ev)
    }
    pub fn kinds(ev: &[Moment]) -> Vec<&'static str> {
        ev.iter()
            .map(|e| match e.what {
                What::Four { .. } => "four",
                What::Six { .. } => "six",
                What::Wicket { .. } => "wicket",
                What::Milestone { .. } => "milestone",
                What::Over { .. } => "over",
                What::Innings { .. } => "innings",
                What::Result { .. } => "result",
            })
            .collect()
    }

    #[test]
    fn reads_the_real_india_scorecard() {
        let (s, ev) = see(&mut Tracker::default(), &a());
        assert!(ev.is_empty());
        assert_eq!((s.home.code.as_str(), s.innings[0].runs, s.innings[0].wickets), ("IND", 110, 3));
        assert_eq!(s.batters.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Shreyas Iyer", "Tilak Varma"]);
        assert_eq!(s.bowler.unwrap().name, "Eshan Malinga");
        assert_eq!((s.chase, s.last_out.as_str()), (None, ""));
    }

    #[test]
    fn singles_and_twos_stay_quiet() {
        let mut t = Tracker::default();
        see(&mut t, &a());
        assert!(see(&mut t, &b()).1.is_empty());
    }

    #[test]
    fn four_six_fifty_and_wicket_name_the_right_player_once() {
        let mut t = Tracker::default();
        see(&mut t, &b());
        let mut next = b();
        let c = &mut next.cards[0];
        (c.batting[3].runs, c.batting[3].balls, c.batting[3].fours, c.batting[3].sixes) = (52, 20, 3, 2);
        (c.batting[4].out, c.batting[4].dismissal) = (true, "b Eshan Malinga".into());
        c.runs = 152;
        let (_, ev) = see(&mut t, &next);
        assert_eq!(kinds(&ev), ["four", "six", "milestone", "wicket"]);
        assert_eq!((ev[1].player.as_str(), &ev[1].what), ("Shreyas Iyer", &What::Six { count: 2 }));
        assert_eq!(ev[3].what, What::Wicket { how: "b Eshan Malinga".into() });
        see(&mut t, &b()); // the feed briefly goes backwards
        assert!(see(&mut t, &next).1.is_empty());
    }

    #[test]
    fn over_end_shows_the_bowler_and_runs_only_when_the_count_is_exact() {
        let mut t = Tracker::default();
        see(&mut t, &b());
        let viy = |overs: &str, runs, head: &str| {
            let mut m = b();
            m.home_innings[0].balls = to_balls(head);
            (m.cards[0].bowling[3].balls, m.cards[0].bowling[3].runs) = (12, 26);
            (m.cards[0].bowling[5].balls, m.cards[0].bowling[5].runs) = (to_balls(overs), runs);
            m
        };
        let (_, one) = see(&mut t, &viy("1.3", 7, "8.3"));
        assert_eq!(kinds(&one), ["over"]);
        assert!(matches!(one[0].what, What::Over { number: 8, runs: None, .. }));
        let (_, two) = see(&mut t, &viy("2", 11, "9"));
        assert_eq!(two[0].what, What::Over { number: 9, runs: Some(7), bowler: "Vijayakanth Viyaskanth".into() });
    }

    #[test]
    fn second_innings_break_right_team_and_target() {
        let mut t = Tracker::default();
        see(&mut t, &b());
        let mut m = b();
        m.status_text = "2nd innings (away)".into();
        (m.home_innings[0], m.away_innings[0]) = (head(200, 6, "20"), head(6, 0, "0.1"));
        m.cards[0].runs = 200;
        m.cards.push(Card {
            runs: 6,
            batting: vec![bat("Pathum Nissanka", 6, 1, 0, 1, "")],
            bowling: vec![bowl("Jasprit Bumrah", "0.1", 6, 0)],
            ..Default::default()
        });
        let (s, ev) = see(&mut t, &m);
        assert_eq!(kinds(&ev), ["over", "innings", "six"]);
        assert_eq!(ev[1].what, What::Innings { target: Some(201), team: "SL".into() });
        assert_eq!(s.innings[1].side, Side::Away);
        assert_eq!(s.chase, Some(Chase { target: 201, need: 195, balls_left: Some(119) }));
        assert_eq!(s.bowler.unwrap().name, "Jasprit Bumrah");
    }

    #[test]
    fn result_comes_once_and_matches_without_a_scorecard_still_work() {
        let mut t = Tracker::default();
        see(&mut t, &b());
        let end = Match { status: Status::Finished, result: "India won".into(), ..b() };
        assert_eq!(kinds(&see(&mut t, &end).1), ["result"]);
        assert!(see(&mut t, &end).1.is_empty());

        let bare = |w| Match {
            id: "x".into(),
            home: "Rocks".into(),
            away: "Knights".into(),
            status: Status::Live,
            status_text: "In progress".into(),
            home_innings: vec![head(90, w, "20")],
            ..Default::default()
        };
        let mut u = Tracker::default();
        see(&mut u, &bare(1));
        assert_eq!(kinds(&see(&mut u, &bare(2)).1), ["wicket"]);
        assert!(normalize(&Match { id: "y".into(), ..Default::default() }).innings.is_empty());
    }

    #[test]
    fn names_codes_and_colours() {
        for (name, code) in [
            ("India", "IND"),
            ("India Women", "IND-W"),
            ("India U19", "IND U19"),
            ("Sri Lanka (SL)", "SL"),
            ("Demo Lions", "DL"),
            ("Hawks", "HAW"),
            ("", ""),
            ("Ümlaut", "ÜML"),
        ] {
            assert_eq!(team_code(name), code, "{name}");
        }
        assert_eq!(team_color("India Women"), Rgb(0x3d, 0x8b, 0xff));
        assert_eq!(hsl(0.0, 1.0, 0.5), Rgb(255, 0, 0));
        assert_eq!(hsl(120.0, 1.0, 0.5), Rgb(0, 255, 0));
        assert_eq!(player_name("Kongala Liyanage Janith Vimukthi"), "Kongala Vimukthi");
        assert_eq!((to_balls("14.3"), to_balls("x"), to_overs(87), to_overs(84)), (87, 0, "14.3".into(), "14".into()));
        assert!(to_balls("99999999999.9") <= 100_000);
    }

    #[test]
    fn limits_and_breaks() {
        for (name, balls) in [
            ("Demo T20", 120),
            ("SA20 League", 120),
            ("3rd ODI", 300),
            ("Royal One-Day Cup", 300),
            ("Oneday trophy", 300),
            ("Melodies cup", 0),
            ("Test match", 0),
        ] {
            assert_eq!(usual_limit(name), balls, "{name}");
        }
        assert!(
            play_is_on("2nd innings (home)") && play_is_on("In progress") && !play_is_on("Rain") && !play_is_on("")
        );
    }

    #[test]
    fn this_over_is_the_last_one_only() {
        let ball = |over, n: i32| Ball { id: n.to_string(), over, ..Default::default() };
        let s = Snapshot { recent: vec![ball(3, 1), ball(3, 2), ball(4, 3), ball(4, 4)], ..Default::default() };
        assert_eq!(s.this_over().len(), 2);
        assert!(Snapshot::default().this_over().is_empty());
    }
}
