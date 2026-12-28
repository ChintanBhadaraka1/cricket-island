//! Main source. ESPN's public cricket feed: free, no key, ball by ball. It is not an official, documented API, so it can
//! change without notice. `api.rs` switches to the backup if it fails.

use super::engine::{Ball, Batter, Bowler, Card, Headline, Kind, Match, On, OverSum, Side, Status};
use super::json::{balls, list, number, text, truthy};
use super::{Answer, Ask, Fail, Listed, ListedTeam, Ref, time};
use serde_json::Value;
use std::collections::HashMap;

pub const LABEL: &str = "ESPN";
pub const HOME: &str = "https://www.espncricinfo.com/live-cricket-score";
pub const CAP: u32 = 15_000;
pub const TIMEOUT: u64 = 7000;
const PATH: &str = "/apis/site/v2/sports/cricket/";
/// Balls per page: about two overs.
const PAGE: i32 = 12;
/// No innings has more overs than this, so an odd number can't make us reserve endless memory.
const MOST_OVERS: i32 = 500;

fn host(usual: &str) -> String {
    std::env::var("ISLAND_ESPN").unwrap_or_else(|_| usual.into())
}
fn site() -> String {
    host("https://site.api.espn.com")
}
fn web() -> String {
    host("https://site.web.api.espn.com")
}

/// ESPN keeps numbers in lists of `{ name, displayValue }`.
fn stats(v: &Value) -> HashMap<&str, &Value> {
    list(&v["statistics"]["categories"])
        .iter()
        .flat_map(|c| list(&c["stats"]))
        .filter_map(|s| Some((s["name"].as_str()?, &s["displayValue"])))
        .collect()
}

pub fn matches(ask: &dyn Ask) -> Result<Vec<Listed>, Fail> {
    let data = ask.get(&format!("{}/apis/v2/scoreboard/header?sport=cricket&region=in&lang=en", web()))?;
    let mut out = Vec::new();
    for league in list(&data["sports"]).iter().flat_map(|s| list(&s["leagues"])) {
        for e in list(&league["events"]) {
            let live = match e["status"].as_str() {
                Some("in") => true,
                Some("pre") => false,
                _ => continue,
            };
            let [a, b] = list(&e["competitors"]) else { continue };
            let said = text(&e["fullStatus"]["type"]["description"]);
            let low = said.to_lowercase();
            if ["result", "abandoned", "cancelled", "no result"].iter().any(|s| low.starts_with(s)) {
                continue; // over, but still listed as in progress
            }
            let home_first = a["homeAway"] == "home" || b["homeAway"] != "home";
            let team = |c: &Value| {
                let name = [&c["displayName"], &c["name"]].map(text).into_iter().find(|n| !n.is_empty());
                let score = text(&c["score"]);
                let score = score.split('(').next().unwrap_or("").trim_end();
                ListedTeam {
                    name: name.unwrap_or_else(|| "?".into()),
                    score: if live { score.into() } else { String::new() },
                }
            };
            out.push(Listed {
                at: Ref::Espn { league: text(&league["id"]), event: text(&e["id"]) },
                live,
                time: text(&e["date"]),
                popular: number(&e["class"]["internationalClassId"]) > 0,
                competition: text(&league["name"]),
                status_text: if live && said != "Live" { said } else { String::new() },
                teams: if home_first { [team(a), team(b)] } else { [team(b), team(a)] },
            });
        }
    }
    Ok(out)
}

// ---- One open match

#[derive(Clone, Debug, Default)]
struct Person {
    id: String,
    batter: Batter,
}
#[derive(Clone, Debug, Default)]
struct Hand {
    id: String,
    bowler: Bowler,
}

#[derive(Clone, Debug, Default)]
struct Period {
    period: i32,
    side: Side,
    runs: i32,
    wickets: i32,
    balls: i32,
    limit: i32,
    target: i32,
    extras: i32,
    overs: Vec<OverSum>,
    batting: Vec<Person>,
    bowling: Vec<Hand>,
}

#[derive(Clone, Debug, Default)]
struct Summary {
    state: String,
    text: String,
    note: String,
    time: String,
    link: String,
    title: String,
    home: String,
    away: String,
    innings: Vec<Period>,
    progress: i64,
}

fn read_summary(j: &Value) -> Result<Summary, Fail> {
    let c = &j["header"]["competitions"][0];
    if !c.is_object() {
        return Err(Fail::Other("No match data".into()));
    }
    let kind = &c["status"]["type"];
    let mut innings = Vec::new();
    for t in list(&c["competitors"]) {
        let home = t["homeAway"] == "home";
        for l in list(&t["linescores"]).iter().filter(|l| truthy(&l["isBatting"])) {
            let (s, period) = (stats(l), number(&l["period"]));
            let players = |side: &str, want: &str, order: &str| {
                let roster =
                    list(&j["rosters"]).iter().find(|r| r["homeAway"] == side).map_or(&Value::Null, |r| &r["roster"]);
                let mut found = Vec::new();
                for p in list(roster) {
                    for line in list(&p["linescores"]).iter().filter(|x| number(&x["period"]) == period) {
                        for y in list(&line["linescores"]) {
                            let s = stats(y);
                            if s.get(want).is_some_and(|v| text(v) == "1") {
                                found.push((s.get(order).map_or(0, |v| number(v)), p, y, s));
                            }
                        }
                    }
                }
                found.sort_by_key(|f| f.0);
                found
            };
            let (own, other) = if home { ("home", "away") } else { ("away", "home") };
            let batting = players(own, "batted", "battingPosition")
                .into_iter()
                .map(|(_, p, y, s)| {
                    let n = |k: &str| s.get(k).map_or(0, |v| number(v));
                    let how = [
                        text(&y["batting"]["outDetails"]["shortText"]),
                        s.get("dismissalCard").map_or(String::new(), |v| text(v)),
                    ];
                    let active = text(&p["activeName"]);
                    let on = match active.as_str() {
                        "striker" => On::Striker,
                        a if a.contains("striker") => On::NonStriker,
                        _ => On::No,
                    };
                    let batter = Batter {
                        key: text(&p["athlete"]["displayName"]),
                        runs: n("runs"),
                        balls: n("ballsFaced"),
                        fours: n("fours"),
                        sixes: n("sixes"),
                        out: s.get("outs").is_some_and(|v| text(v) == "1"),
                        dismissal: how.into_iter().find(|h| !h.is_empty()).unwrap_or_default(),
                        on,
                        ..Default::default()
                    };
                    Person { id: text(&p["athlete"]["id"]), batter }
                })
                .collect();
            let bowling = players(other, "bowled", "bowlingPosition")
                .into_iter()
                .map(|(_, p, _, s)| {
                    let n = |k: &str| s.get(k).map_or(0, |v| number(v));
                    let bowler = Bowler {
                        key: text(&p["athlete"]["displayName"]),
                        balls: s.get("overs").map_or(0, |v| balls(v)),
                        runs: n("conceded"),
                        wickets: n("wickets"),
                        on: if p["activeName"] == "current bowler" { On::Bowling } else { On::No },
                        ..Default::default()
                    };
                    Hand { id: text(&p["athlete"]["id"]), bowler }
                })
                .collect();
            innings.push(Period {
                period,
                side: if home { Side::Home } else { Side::Away },
                runs: number(&l["runs"]),
                wickets: number(&l["wickets"]),
                balls: balls(&l["overs"]),
                limit: s.get("ballLimit").map_or(0, |v| number(v)),
                target: number(&l["target"]),
                extras: s.get("extras").map_or(0, |v| number(v)),
                overs: list(&l["statistics"]["overs"][0])
                    .iter()
                    .take(MOST_OVERS as usize)
                    .map(|o| OverSum { runs: number(&o["runs"]), wickets: list(&o["wicket"]).len() as i32 })
                    .collect(),
                batting,
                bowling,
            });
        }
    }
    innings.sort_by_key(|i| i.period);
    let team = |side: &str| {
        let found = list(&c["competitors"]).iter().find(|t| t["homeAway"] == side);
        found.map_or(String::new(), |t| text(&t["team"]["displayName"]))
    };
    let state = text(&kind["state"]);
    let last = innings.last().map_or(0, |l| l.period as i64 * 10_000 + l.balls as i64);
    let title = [text(&c["description"]), text(&j["header"]["league"]["name"])];
    Ok(Summary {
        text: text(&kind["description"]),
        note: text(&c["status"]["summary"]),
        time: text(&c["date"]),
        link: list(&j["header"]["links"]).iter().map(|l| text(&l["href"])).find(|l| ours(l)).unwrap_or_default(),
        title: title.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "),
        home: team("home"),
        away: team("away"),
        progress: if state == "post" { 1_000_000 } else { 0 } + last,
        state,
        innings,
    })
}

/// Only links to ESPN's own pages are ever opened.
pub fn ours(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://www.") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    rest.contains('/')
        && ["espncricinfo", "cricinfo", "espn"].iter().any(|n| host == format!("{n}.com") || host == format!("{n}.in"))
}

/// One ball with everything ESPN says about the match at that moment.
#[derive(Clone, Debug, Default)]
struct Delivery {
    ball: Ball,
    seq: i64,
    page: i32,
    out: bool,
    how: String,
    /// The batters have changed ends.
    crossed: bool,
    total: i32,
    wickets: i32,
    balls: i32,
    limit: i32,
    target: i32,
    bat: Option<Person>,
    other: Option<Person>,
    bowler: Option<Hand>,
}

fn read_ball(i: &Value, page: i32) -> Delivery {
    let kind = text(&i["playType"]["description"]);
    let (short, runs) = (text(&i["shortText"]).to_lowercase(), number(&i["scoreValue"]));
    let out = truthy(&i["dismissal"]["dismissal"]);
    let no_ball = kind == "no ball" || short.contains("(no ball)");
    let (wide, leg_bye, bye) = (kind == "wide", kind == "leg bye", kind == "bye");
    let many = |mark: &str| if runs > 1 { format!("{runs}{mark}") } else { mark.to_string() };
    let (what, label) = if out {
        (Kind::Wicket, "W".into())
    } else {
        let what = match kind.as_str() {
            "six" => Kind::Six,
            "four" => Kind::Four,
            _ if wide || no_ball || leg_bye || bye => Kind::Extra,
            _ if runs != 0 => Kind::Run,
            _ => Kind::Dot,
        };
        let label = if wide {
            many("wd")
        } else if no_ball {
            many("nb")
        } else if leg_bye {
            format!("{runs}lb")
        } else if bye {
            format!("{runs}b")
        } else if runs != 0 {
            runs.to_string()
        } else {
            "•".into()
        };
        (what, label)
    };
    let name =
        |a: &Value| [&a["displayName"], &a["name"]].map(text).into_iter().find(|n| !n.is_empty()).unwrap_or_default();
    let who = |b: &Value| {
        let id = text(&b["athlete"]["id"]);
        let batter = Batter {
            key: name(&b["athlete"]),
            runs: number(&b["totalRuns"]),
            balls: number(&b["faced"]),
            fours: number(&b["fours"]),
            sixes: number(&b["sixes"]),
            dismissal: "not out".into(),
            ..Default::default()
        };
        (!id.is_empty()).then_some(Person { id, batter })
    };
    let (w, inn) = (&i["bowler"], &i["innings"]);
    let hand = Hand {
        id: text(&w["athlete"]["id"]),
        bowler: Bowler {
            key: name(&w["athlete"]),
            balls: balls(&w["overs"]),
            runs: number(&w["conceded"]),
            wickets: number(&w["wickets"]),
            ..Default::default()
        },
    };
    Delivery {
        ball: Ball {
            id: text(&i["id"]),
            over: number(&i["over"]["unique"]),
            legal: !wide && !no_ball,
            kind: what,
            label,
            runs,
            done: truthy(&i["over"]["complete"]),
        },
        seq: super::json::float(&i["sequence"]) as i64,
        page,
        out,
        how: if out { how_out(&text(&i["dismissal"]["text"])) } else { String::new() },
        crossed: (runs - (wide || no_ball) as i32) % 2 == 1,
        total: number(&inn["runs"]),
        wickets: number(&inn["wickets"]),
        balls: number(&inn["balls"]),
        limit: number(&inn["ballLimit"]),
        target: number(&inn["target"]),
        bat: who(&i["batsman"]),
        other: who(&i["otherBatsman"]),
        bowler: (!hand.id.is_empty()).then_some(hand),
    }
}

/// From `SS Iyer c Nissanka b Ratnayake 51 (26b 4x4)` takes `c Nissanka b Ratnayake`.
fn how_out(said: &str) -> String {
    const STARTS: &[&str] = &["c", "b", "st", "lbw", "run out", "hit wicket", "retired", "obstruct", "timed out"];
    let words: Vec<&str> = said.split_whitespace().collect();
    let starts = |at: usize| {
        let rest = words[at..].join(" ");
        STARTS
            .iter()
            .any(|s| rest.strip_prefix(s).is_some_and(|r| !r.starts_with(|c: char| c.is_alphanumeric() || c == '_')))
    };
    let Some(from) = (0..words.len()).find(|&i| starts(i)) else { return String::new() };
    let number = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    let to = (from + 1..words.len()).find(|&i| {
        number(words[i].split('(').next().unwrap_or(""))
            && (words[i].contains('(') || words.get(i + 1).is_some_and(|w| w.starts_with('(')))
    });
    to.map_or(String::new(), |to| words[from..to].join(" "))
}

/// How a dismissal of the batter who faced the ball starts; a run out can be the other one.
fn is_strikers(how: &str) -> bool {
    let first = how.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
    ["c", "b", "st", "lbw"].contains(&first) || how.starts_with("hit wicket")
}

#[derive(Clone, Copy, Debug)]
struct Board {
    period: i32,
    runs: i32,
    wickets: i32,
    balls: i32,
}

/// What we know about the match that is being followed. ESPN's servers sometimes hand out an old copy of a page, so newer
/// data is never replaced by older.
#[derive(Debug, Default)]
pub struct Open {
    sum: Option<Summary>,
    sum_at: i64,
    good_at: i64,
    period: i32,
    balls: HashMap<String, Delivery>,
    page: i32,
    count: i32,
    misses: i32,
    board: Option<Board>,
    no_board: i32,
    seen: String,
    seen_at: i64,
}

impl Open {
    fn live(&self) -> bool {
        self.sum.as_ref().is_some_and(|s| s.state == "in")
    }
    fn latest(&self) -> Option<&Delivery> {
        self.balls.values().max_by_key(|b| b.seq)
    }

    fn take_summary(&mut self, data: &Value, now: i64) -> Result<(), Fail> {
        let next = read_summary(data)?;
        self.sum_at = now;
        // An older copy is ignored, unless it stays that way for a minute: then the scorer really did correct the score.
        if self.sum.as_ref().is_some_and(|s| next.progress < s.progress) && now - self.good_at < 60_000 {
            return Ok(());
        }
        self.good_at = now;
        if let Some(cur) = next.innings.last().filter(|c| c.period != self.period) {
            self.period = cur.period;
            self.balls.clear();
            (self.count, self.misses) = (0, 0);
            self.page = (cur.balls / PAGE).max(1);
        }
        self.sum = Some(next);
        Ok(())
    }

    fn take_page(&mut self, page: i32, period: i32, data: &Value) {
        let c = &data["commentary"];
        if period != self.period || !c.is_object() {
            return;
        }
        let items: Vec<Delivery> = list(&c["items"])
            .iter()
            .filter(|i| {
                number(&i["period"]) == period
                    && truthy(&i["shortText"])
                    && super::json::float(&i["over"]["unique"]) > 0.0
            })
            .map(|i| read_ball(i, page))
            .collect();
        if number(&c["count"]) >= self.count {
            // A full, up-to-date page: drop balls that the scorer has removed from it.
            self.count = number(&c["count"]);
            self.balls.retain(|id, b| b.page != page || items.iter().any(|x| x.ball.id == *id));
        }
        self.balls.extend(items.into_iter().map(|b| (b.ball.id.clone(), b)));
        self.page = if has_next(c, page) { page + 1 } else { page };
    }

    fn take_board(&mut self, event: &str, data: &Value) {
        let found = list(&data["events"]).iter().find(|e| text(&e["id"]) == event);
        let Some(c) = found.map(|e| &e["competitions"][0]).filter(|c| c.is_object()) else {
            self.no_board += 1;
            return;
        };
        self.no_board = 0;
        for l in list(&c["competitors"]).iter().flat_map(|t| list(&t["linescores"])) {
            if !truthy(&l["isBatting"]) || !truthy(&l["isCurrent"]) {
                continue;
            }
            let next = Board {
                period: number(&l["period"]),
                runs: number(&l["runs"]),
                wickets: number(&l["wickets"]),
                balls: balls(&l["overs"]),
            };
            if self.board.is_none_or(|old| next.period != old.period || next.balls >= old.balls) {
                self.board = Some(next);
            }
        }
    }

    /// Puts the newest balls on top of the summary, which runs 5 to 15 seconds behind them.
    fn to_match(&self, event: &str) -> Match {
        let s = self.sum.clone().unwrap_or_default();
        let mut all: Vec<&Delivery> = self.balls.values().collect();
        all.sort_by_key(|b| b.seq);
        let mut innings = s.innings;
        if let (Some(cur), Some(last)) = (innings.last_mut(), all.last())
            && cur.period == self.period
        {
            self.add_balls(cur, &all, last);
        }
        if let (Some(cur), Some(q)) = (innings.last_mut(), self.board)
            && q.period == cur.period
            && (q.balls > cur.balls || (q.balls == cur.balls && q.runs > cur.runs))
        {
            (cur.runs, cur.wickets, cur.balls) = (q.runs, q.wickets.max(cur.wickets), q.balls);
        }
        let status = match s.state.as_str() {
            "in" => Status::Live,
            "post" => Status::Finished,
            _ => Status::Upcoming,
        };
        let heads = |side| {
            let line = |i: &Period| Headline { runs: i.runs, wickets: i.wickets, balls: i.balls, super_over: false };
            innings.iter().filter(|i| i.side == side).map(line).collect()
        };
        let (max_balls, target) = innings.last().map_or((0, 0), |c| (c.limit, c.target));
        Match {
            id: format!("espn:{event}"),
            url: s.link,
            status,
            status_text: if status == Status::Live && s.text != "Live" { s.text } else { String::new() },
            time: s.time,
            competition: s.title,
            result: if status == Status::Finished { s.note.clone() } else { String::new() },
            note: s.note,
            max_balls,
            target,
            home: s.home,
            away: s.away,
            home_innings: heads(Side::Home),
            away_innings: heads(Side::Away),
            recent: all[all.len().saturating_sub(14)..].iter().map(|b| b.ball.clone()).collect(),
            cards: innings
                .into_iter()
                .map(|i| Card {
                    side: Some(i.side),
                    runs: i.runs,
                    extras: i.extras,
                    per_over: i.overs,
                    batting: i.batting.into_iter().map(|p| p.batter).collect(),
                    bowling: i.bowling.into_iter().map(|h| h.bowler).collect(),
                })
                .collect(),
        }
    }

    fn add_balls(&self, cur: &mut Period, all: &[&Delivery], last: &Delivery) {
        let ahead = last.balls > cur.balls || (last.balls == cur.balls && last.total > cur.runs);
        for b in all {
            if let Some(p) = &b.other {
                merge_batter(&mut cur.batting, p);
            }
            if let Some(p) = &b.bat {
                let row = merge_batter(&mut cur.batting, p);
                if b.out && !row.out && is_strikers(&b.how) {
                    (row.out, row.dismissal) = (true, b.how.clone());
                }
            }
            if let Some(h) = &b.bowler {
                match cur.bowling.iter_mut().find(|x| x.id == h.id) {
                    Some(Hand { bowler: r, .. }) => {
                        r.runs = r.runs.max(h.bowler.runs);
                        r.balls = r.balls.max(h.bowler.balls);
                        r.wickets = r.wickets.max(h.bowler.wickets);
                    }
                    None => cur.bowling.push(h.clone()),
                }
            }
        }
        if ahead {
            (cur.runs, cur.wickets, cur.balls) = (last.total, cur.wickets.max(last.wickets), last.balls);
            cur.batting.iter_mut().for_each(|p| p.batter.on = On::No);
            cur.bowling.iter_mut().for_each(|h| h.bowler.on = On::No);
            let swap = last.crossed != last.ball.done;
            let ends = if swap { (On::NonStriker, On::Striker) } else { (On::Striker, On::NonStriker) };
            for (who, on) in [(&last.bat, ends.0), (&last.other, ends.1)] {
                if let Some(who) = who
                    && let Some(row) = cur.batting.iter_mut().find(|x| x.id == who.id && !x.batter.out)
                {
                    row.batter.on = on;
                }
            }
            if let Some(w) = &last.bowler
                && let Some(row) = cur.bowling.iter_mut().find(|x| x.id == w.id)
            {
                row.bowler.on = On::Bowling;
            }
        }
        if last.limit > 0 {
            cur.limit = last.limit;
        }
        if last.target > 0 {
            cur.target = last.target;
        }
        // The summary's runs per over also lag, so the overs we have seen ball by ball replace them.
        let first = all[0].ball.over + if all[0].seq % 100 == 1 { 0 } else { 1 };
        for over in first.max(0)..=last.ball.over.min(MOST_OVERS) {
            let mut seen = all.iter().filter(|b| b.ball.over == over).peekable();
            if seen.peek().is_none() {
                continue;
            }
            let sum = seen.fold(OverSum::default(), |t, b| OverSum {
                runs: t.runs + b.ball.runs,
                wickets: t.wickets + b.out as i32,
            });
            let at = over as usize;
            if cur.overs.len() <= at {
                cur.overs.resize(at + 1, OverSum::default());
            }
            cur.overs[at] = sum;
        }
    }

    fn mark(&self, m: &Match) -> String {
        format!("{:?}{:?}{:?}{:?}", m.status, m.home_innings, m.away_innings, m.recent.last().map(|b| &b.id))
    }
}

/// Raises a batter's numbers to the newest ones, and adds a batter who isn't in the summary yet.
fn merge_batter<'a>(rows: &'a mut Vec<Person>, p: &Person) -> &'a mut Batter {
    let at = rows.iter().position(|x| x.id == p.id).unwrap_or_else(|| {
        rows.push(p.clone());
        rows.len() - 1
    });
    let (r, b) = (&mut rows[at].batter, &p.batter);
    r.runs = r.runs.max(b.runs);
    r.balls = r.balls.max(b.balls);
    r.fours = r.fours.max(b.fours);
    r.sixes = r.sixes.max(b.sixes);
    r
}

fn has_next(commentary: &Value, page: i32) -> bool {
    number(&commentary["pageCount"]) > page || list(&commentary["items"]).len() >= PAGE as usize
}

pub fn score(league: &str, event: &str, st: &mut Open, ask: &dyn Ask) -> Result<Answer, Fail> {
    let (first, now) = (st.sum.is_none(), ask.now());
    if first {
        (st.page, st.seen_at) = (st.page.max(1), now);
    }
    let cur = st.sum.as_ref().and_then(|s| s.innings.last());
    let started = st.board.is_some_and(|b| b.period > st.period); // the scoreboard already shows the next innings
    let behind = started || st.latest().zip(cur).is_some_and(|(l, c)| l.balls > c.balls);
    let follow = !first && st.live() && st.period > 0;
    let want_balls = follow && st.misses < 4;
    let want_summary = first || behind || !want_balls || now - st.sum_at > 20_000;
    let want_board = follow && st.no_board < 3; // it only has the score, but for some balls it is quicker

    // All requests run at the same time; their answers are put together afterwards.
    let (period, start) = (st.period, st.page);
    let pages = || {
        let (mut got, mut page) = (Vec::new(), start);
        for _ in 0..4 {
            let at =
                format!("{}{PATH}{league}/playbyplay?event={event}&period={period}&limit={PAGE}&page={page}", web());
            match ask.get(&at) {
                Ok(data) => {
                    let more = has_next(&data["commentary"], page);
                    got.push((page, data));
                    page += 1;
                    if !more {
                        break;
                    }
                }
                Err(e) => return (got, Some(e)),
            }
        }
        (got, None)
    };
    let summary = || ask.get(&format!("{}{PATH}{league}/summary?event={event}", site()));
    let board = || ask.get(&format!("{}{PATH}{league}/scoreboard", site()));
    let (summary, pages, board) = std::thread::scope(|s| {
        let summary = want_summary.then(|| s.spawn(summary));
        let board = want_board.then(|| s.spawn(board));
        let pages = want_balls.then(pages);
        let lost = || Err(Fail::Other("The request stopped".into()));
        (
            summary.map(|t| t.join().unwrap_or_else(|_| lost())),
            pages,
            board.map(|t| t.join().unwrap_or_else(|_| lost())),
        )
    });

    let (mut jobs, mut failed) = (0, Vec::new());
    if let Some(r) = summary {
        jobs += 1;
        failed.extend(r.and_then(|data| st.take_summary(&data, ask.now())).err());
    }
    if let Some((got, error)) = pages {
        jobs += 1;
        for (page, data) in &got {
            st.take_page(*page, period, data);
        }
        match error {
            Some(e) => failed.push(e),
            None => st.misses = if st.balls.is_empty() { st.misses + 1 } else { 0 },
        }
    }
    if let Some(r) = board {
        jobs += 1;
        match r {
            Ok(data) => st.take_board(event, &data),
            Err(e) => failed.push(e),
        }
    }
    if st.sum.is_none() || failed.len() == jobs {
        return Err(failed.into_iter().next().unwrap_or_else(|| Fail::Other("No match data".into())));
    }

    let m = st.to_match(event);
    let (mark, now) = (st.mark(&m), ask.now());
    if mark != st.seen {
        (st.seen, st.seen_at) = (mark, now);
    }
    let quiet = now - st.seen_at;
    let wait = match m.status {
        Status::Finished => 600_000,
        Status::Upcoming if time::parse(&m.time).is_some_and(|t| t - now < 600_000) => 30_000,
        Status::Upcoming => 120_000,
        _ if first && !m.cards.is_empty() => 300, // the score is on screen; now get the balls
        _ if st.board.is_some_and(|b| b.period > st.period) => 2000, // a new innings: get its details now
        _ if !m.status_text.is_empty() => 12_000, // tea, rain, innings break: play can restart at any moment
        _ if quiet > 900_000 => 30_000,
        _ if quiet > 240_000 => 12_000,
        _ if quiet < 500 => 7000, // a ball was just bowled, so the next one is a while away
        _ => 5000,
    };
    Ok(Answer { data: m, updated: now, wait })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_batter_got_out() {
        for (said, how) in [
            ("SS Iyer c Nissanka b Ratnayake 51 (26b 4x4 3x6) SR: 196.15", "c Nissanka b Ratnayake"),
            ("V Kohli lbw b Zampa 12 (9b 2x4)", "lbw b Zampa"),
            ("A B run out (Smith/Jones) 4 (3b)", "run out (Smith/Jones)"),
            ("A B c & b Malinga 15 (7b)", "c & b Malinga"),
            ("nothing here", ""),
            ("", ""),
        ] {
            assert_eq!(how_out(said), how);
        }
        assert!(is_strikers("c & b X") && is_strikers("hit wicket b X") && !is_strikers("run out (X)"));
    }

    #[test]
    fn only_espn_links_are_opened() {
        assert!(ours("https://www.espncricinfo.com/series/x") && ours("https://www.espn.in/cricket"));
        for bad in [
            "https://www.espncricinfo.com.evil.net/x",
            "http://www.espn.com/x",
            "https://www.espn.com",
            "file:///x",
            "https://www.evil.com/www.espn.com/",
        ] {
            assert!(!ours(bad), "{bad}");
        }
    }

    #[test]
    fn labels_of_balls() {
        let label = |kind: &str, runs: i32| {
            let b = read_ball(&serde_json::json!({ "playType": { "description": kind }, "scoreValue": runs }), 1).ball;
            (b.label, b.kind, b.legal)
        };
        assert_eq!(label("wide", 1), ("wd".into(), Kind::Extra, false));
        assert_eq!(label("wide", 5), ("5wd".into(), Kind::Extra, false));
        assert_eq!(label("no ball", 1), ("nb".into(), Kind::Extra, false));
        assert_eq!(label("leg bye", 2), ("2lb".into(), Kind::Extra, true));
        assert_eq!(label("no run", 0), ("•".into(), Kind::Dot, true));
        assert_eq!(label("run", 3), ("3".into(), Kind::Run, true));
    }

    #[test]
    fn nonsense_never_panics() {
        use serde_json::json;
        struct Odd(Value);
        impl Ask for Odd {
            fn get(&self, _: &str) -> Result<Value, Fail> {
                Ok(self.0.clone())
            }
            fn now(&self) -> i64 {
                0
            }
        }
        let huge = json!({
            "header": { "competitions": [{ "status": { "type": { "state": "in" } }, "competitors": [{ "homeAway": "home", "linescores": [{ "isBatting": true, "period": 1, "runs": 1e300, "overs": "99999999999.9" }] }] }] },
            "commentary": { "count": -5, "pageCount": 1e18, "items": [{ "id": 1, "period": 1, "shortText": "x", "sequence": 1e300, "over": { "unique": 1e12, "complete": "?" }, "scoreValue": -1e300, "innings": { "balls": 1e9 } }] },
            "events": [{ "id": "e", "competitions": [] }]
        });
        for v in [
            json!(null),
            json!([[]]),
            json!({"header": {"competitions": [{}]}}),
            json!({"sports": [{"leagues": [{"events": [{"status": "in", "competitors": [1, 2]}]}]}]}),
            huge,
        ] {
            let ask = Odd(v);
            let _ = matches(&ask);
            let mut open = Open::default();
            for _ in 0..3 {
                if let Ok(a) = score("l", "e", &mut open, &ask) {
                    crate::score::engine::normalize(&a.data);
                }
            }
        }
    }
}
