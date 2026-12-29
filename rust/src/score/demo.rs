//! A made-up match, so every animation can be seen without a live game.

use super::api::{Entry, EntryTeam};
use super::engine::{
    Ball, Batter, Bowler, Card, Headline, Kind, Match, On, OverSum, Side, Status, team_code, team_color,
};

/// Time between two balls of the demo.
pub const STEP: i64 = 5500;

struct Demo {
    runs: i32,
    wickets: i32,
    balls: i32,
    /// Who is on strike.
    strike: usize,
    bowler: usize,
    batters: Vec<Batter>,
    bowlers: Vec<Bowler>,
    overs: Vec<OverSum>,
    recent: Vec<Ball>,
}

impl Demo {
    fn ball(&mut self, batter: usize, runs: i32, out: &str) {
        let over = self.balls / 6;
        if self.overs.len() <= over as usize {
            self.overs.push(OverSum::default());
        }
        let sum = &mut self.overs[over as usize];
        sum.runs += runs;
        sum.wickets += !out.is_empty() as i32;
        let (kind, label) = match runs {
            _ if !out.is_empty() => (Kind::Wicket, "W".into()),
            0 => (Kind::Dot, "•".into()),
            4 => (Kind::Four, "4".into()),
            6 => (Kind::Six, "6".into()),
            n => (Kind::Run, n.to_string()),
        };
        let id = format!("demo{}", self.balls);
        self.recent.push(Ball { id, over, legal: true, kind, label, runs, done: self.balls % 6 == 5 });
        self.strike = batter;
        self.balls += 1;
        self.runs += runs;
        let (b, w) = (&mut self.batters[batter], &mut self.bowlers[self.bowler]);
        b.balls += 1;
        b.runs += runs;
        b.fours += (runs == 4) as i32;
        b.sixes += (runs == 6) as i32;
        w.balls += 1;
        w.runs += runs;
        if !out.is_empty() {
            (b.out, b.dismissal) = (true, out.into());
            self.wickets += 1;
            w.wickets += 1;
        }
    }

    /// The match after this ball, with the first `at_crease` batters.
    fn now(&self, at_crease: usize) -> Match {
        let on = |i: usize, b: &Batter| match b.out {
            true => On::No,
            false if i == self.strike => On::Striker,
            false => On::NonStriker,
        };
        let batting = self.batters.iter().take(at_crease).enumerate();
        Match {
            id: "demo".into(),
            url: "/demo/".into(),
            home: "Demo Lions".into(),
            away: "Demo Waves".into(),
            status: Status::Live,
            status_text: "1st innings (home)".into(),
            competition: "Demo T20".into(),
            max_balls: 120,
            home_innings: vec![Headline {
                runs: self.runs,
                wickets: self.wickets,
                balls: self.balls,
                super_over: false,
            }],
            recent: self.recent.clone(),
            cards: vec![Card {
                side: Some(Side::Home),
                runs: self.runs,
                extras: 5,
                per_over: self.overs.clone(),
                batting: batting.map(|(i, b)| Batter { on: on(i, b), ..b.clone() }).collect(),
                bowling: self.bowlers.clone(),
            }],
            ..Default::default()
        }
    }
}

/// The whole demo, one entry for each step.
pub fn steps() -> Vec<Match> {
    let bat = |name: &str, runs, balls, fours, sixes| Batter {
        key: name.into(),
        runs,
        balls,
        fours,
        sixes,
        dismissal: "not out".into(),
        ..Default::default()
    };
    let bowl = |name: &str, runs, wickets| Bowler { key: name.into(), balls: 18, runs, wickets, ..Default::default() };
    let mut d = Demo {
        runs: 70,
        wickets: 0,
        balls: 42,
        strike: 1,
        bowler: 0,
        batters: vec![bat("Arjun Mehta", 44, 25, 4, 2), bat("Rohan Desai", 21, 17, 2, 0), bat("Kabir Rao", 0, 0, 0, 0)],
        bowlers: vec![bowl("Dinesh Perera", 24, 1), bowl("Nuwan Silva", 31, 0)],
        overs: [6, 11, 4, 14, 9, 16, 10].map(|runs| OverSum { runs, wickets: 0 }).to_vec(),
        recent: Vec::new(),
    };
    let mut all = vec![d.now(2)];
    let balls: [(usize, i32, &str); 7] = [
        (1, 1, ""),
        (0, 4, ""),
        (0, 6, ""),
        (1, 0, "c Kasun Fernando b Dinesh Perera"),
        (2, 1, ""),
        (0, 2, ""),
        (2, 6, ""),
    ];
    for (n, (batter, runs, out)) in balls.into_iter().enumerate() {
        d.bowler = (n == 6) as usize;
        d.ball(batter, runs, out);
        all.push(d.now(if n >= 3 { 3 } else { 2 }));
    }
    let last = d.now(3);
    all.push(Match { status: Status::Finished, result: "Demo finished".into(), ..last });
    all
}

/// The end of a chase, for pictures of the full card.
pub fn chase() -> Match {
    let over = |(runs, wickets)| OverSum { runs, wickets };
    let ball = |n: i32, runs: i32, label: &str| Ball {
        id: n.to_string(),
        over: 15,
        legal: true,
        kind: if runs > 0 { Kind::Run } else { Kind::Dot },
        label: label.into(),
        runs,
        done: false,
    };
    let bat = |name: &str, runs, balls, fours, sixes, on| Batter {
        key: name.into(),
        runs,
        balls,
        fours,
        sixes,
        on,
        ..Default::default()
    };
    Match {
        id: "chase".into(),
        home: "Lions".into(),
        away: "Waves".into(),
        status: Status::Live,
        competition: "Demo T20 · Final".into(),
        max_balls: 120,
        target: 173,
        home_innings: vec![Headline { runs: 140, wickets: 3, balls: 92, super_over: false }],
        away_innings: vec![Headline { runs: 172, wickets: 6, balls: 120, super_over: false }],
        status_text: "2nd innings (home)".into(),
        recent: vec![ball(1, 1, "1"), ball(2, 0, "•")],
        cards: vec![
            Card {
                side: Some(Side::Away),
                runs: 172,
                per_over: [
                    (8, 0),
                    (9, 0),
                    (12, 0),
                    (10, 0),
                    (7, 1),
                    (9, 0),
                    (6, 0),
                    (7, 0),
                    (8, 1),
                    (14, 0),
                    (6, 0),
                    (10, 0),
                    (7, 1),
                    (13, 0),
                    (9, 0),
                    (11, 1),
                    (7, 0),
                    (12, 0),
                    (8, 1),
                    (9, 1),
                ]
                .map(over)
                .to_vec(),
                ..Default::default()
            },
            Card {
                side: Some(Side::Home),
                runs: 140,
                extras: 5,
                per_over: [
                    (7, 0),
                    (11, 0),
                    (4, 1),
                    (14, 0),
                    (9, 0),
                    (16, 0),
                    (10, 0),
                    (6, 1),
                    (12, 0),
                    (8, 0),
                    (5, 0),
                    (13, 1),
                    (9, 0),
                    (7, 0),
                    (8, 0),
                    (1, 0),
                ]
                .map(over)
                .to_vec(),
                batting: vec![
                    bat("Arjun Mehta", 56, 33, 6, 2, On::Striker),
                    bat("Kabir Rao", 21, 12, 2, 1, On::NonStriker),
                ],
                bowling: vec![Bowler {
                    key: "Dinesh Perera".into(),
                    balls: 20,
                    runs: 27,
                    wickets: 1,
                    on: On::Bowling,
                    ..Default::default()
                }],
            },
        ],
        ..Default::default()
    }
}

/// A made-up list of matches, for pictures.
pub fn list(now: i64) -> Vec<Entry> {
    let entry = |a: (&str, &str), b: (&str, &str), competition: &str, state: &str, hours: i64| {
        let team = |t: (&str, &str)| EntryTeam {
            name: t.0.into(),
            score: t.1.into(),
            code: team_code(t.0),
            color: team_color(t.0),
        };
        Entry {
            refs: [None, None],
            live: hours == 0,
            time: iso(now + hours * 3_600_000),
            competition: competition.into(),
            status_text: state.into(),
            popular: true,
            teams: [team(a), team(b)],
        }
    };
    vec![
        entry(("Lions", "140/3"), ("Waves", "172/6"), "Demo T20 · Final", "", 0),
        entry(("Hawks", "211/4"), ("Titans", ""), "Demo One-Day Cup", "", 0),
        entry(("Falcons", "318"), ("Rangers", "96/2"), "Demo Test · Day 2", "Stumps", 0),
        entry(("Comets", ""), ("Kites", ""), "Demo T20 League", "", 20),
        entry(("Waves", ""), ("Hawks", ""), "Demo T20 League", "", 44),
        entry(
            ("Northern Superchargers Women", ""),
            ("Trent Rockets Women", ""),
            "The Hundred Women's Competition",
            "",
            70,
        ),
    ]
}

fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms).map_or(String::new(), |t| t.format("%Y-%m-%dT%H:%MZ").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::engine::{Tracker, normalize, tests::kinds};

    #[test]
    fn the_demo_plays_every_kind_of_event() {
        let mut t = Tracker::default();
        let all: Vec<_> = steps().iter().flat_map(|m| kinds(&t.update(&mut normalize(m)))).collect();
        assert_eq!(all, ["four", "six", "milestone", "wicket", "over", "six", "result"]);
    }

    #[test]
    fn the_chase_needs_33_off_28() {
        let mut s = normalize(&chase());
        Tracker::default().update(&mut s);
        let c = s.chase.unwrap();
        assert_eq!((c.need, c.balls_left, s.batters.len()), (33, Some(28), 2));
        assert_eq!(s.bowler.unwrap().overs(), "3.2");
    }
}
