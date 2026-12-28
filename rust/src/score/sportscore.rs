//! Backup source. SportScore's public API: free, no key, about 10,000 calls a day.
//! It builds new data at most once a minute, so it can be 1 to 3 balls behind.

use super::engine::{Batter, Bowler, Card, Headline, Match, Status};
use super::json::{balls, list, number, text, truthy};
use super::{Answer, Ask, Fail, Listed, ListedTeam, Ref, time};
use serde_json::Value;

pub const LABEL: &str = "SportScore";
pub const HOME: &str = "https://sportscore.com/";
pub const CAP: u32 = 9000;
pub const TIMEOUT: u64 = 12_000;
const REBUILD: i64 = 61_000;

fn url(path: &str) -> String {
    let base = std::env::var("ISLAND_API").unwrap_or_else(|_| "https://sportscore.com".into());
    format!("{base}{path}&src=cricket-island")
}

fn encode(part: &str) -> String {
    part.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn status(v: &Value) -> Status {
    match v.as_str() {
        Some("live") => Status::Live,
        Some("finished") => Status::Finished,
        _ => Status::Upcoming,
    }
}

pub fn matches(ask: &dyn Ask) -> Result<Vec<Listed>, Fail> {
    let data = ask.get(&url("/api/widget/matches/?sport=cricket&limit=50"))?;
    let read = |m: &Value| {
        let address = text(&m["url"]);
        let slug = address.split('/').rfind(|p| !p.is_empty())?.to_string();
        let state = status(&m["status"]);
        if state == Status::Finished {
            return None;
        }
        let live = state == Status::Live;
        let team = |side: &str| ListedTeam {
            name: Some(text(&m[side])).filter(|n| !n.is_empty()).unwrap_or_else(|| "?".into()),
            score: if live { text(&m[format!("{side}_score_text")]) } else { String::new() },
        };
        Some(Listed {
            at: Ref::SportScore { slug, id: String::new() },
            live,
            time: text(&m["time"]),
            popular: truthy(&m["competition_popular"]),
            competition: text(&m["competition"]),
            status_text: text(&m["status_text"]),
            teams: [team("home"), team("away")],
        })
    };
    Ok(list(&data["matches"]).iter().filter_map(read).collect())
}

/// `slug` can be used again for the next match of a series, so the id is remembered in `id` once it is known.
pub fn score(slug: &str, id: &mut String, ask: &dyn Ask) -> Result<Answer, Fail> {
    let which = if id.is_empty() { format!("slug={}", encode(slug)) } else { format!("id={}", encode(id)) };
    let data = ask.get(&url(&format!("/api/widget/match/?sport=cricket&{which}")))?;
    let m = &data["match"];
    if !m.is_object() {
        return Err(Fail::Other("No match data".into()));
    }
    let found = text(&m["id"]);
    if !found.is_empty() {
        *id = found;
    }
    let now = ask.now();
    let at = time::parse(&text(&data["updated"])).unwrap_or(now).min(now);
    // Ask again just after the next rebuild is due, instead of at a fixed interval.
    let wait = (at + REBUILD - now).clamp(12_000, 60_000);
    Ok(Answer { data: read(m), updated: at, wait })
}

fn read(m: &Value) -> Match {
    let heads = |side: &str| {
        list(&m[format!("{side}_innings")])
            .iter()
            .filter(|i| i.is_object())
            .map(|i| Headline {
                runs: number(&i["runs"]),
                wickets: number(&i["wickets"]),
                balls: balls(&i["overs"]),
                super_over: truthy(&i["super_over"]),
            })
            .collect()
    };
    let batter = |b: &Value| Batter {
        key: text(&b["name"]),
        runs: number(&b["runs"]),
        balls: number(&b["balls"]),
        fours: number(&b["fours"]),
        sixes: number(&b["sixes"]),
        out: truthy(&b["out"]),
        dismissal: text(&b["dismissal"]),
        ..Default::default()
    };
    let bowler = |b: &Value| Bowler {
        key: text(&b["name"]),
        balls: balls(&b["overs"]),
        runs: number(&b["runs"]),
        wickets: number(&b["wickets"]),
        ..Default::default()
    };
    let card = |c: &Value| Card {
        side: None,
        runs: number(&c["batting_runs"]),
        extras: number(&c["extras"]),
        per_over: Vec::new(),
        batting: list(&c["batting"]).iter().map(batter).collect(),
        bowling: list(&c["bowling"]).iter().map(bowler).collect(),
    };
    Match {
        id: text(&m["id"]),
        url: text(&m["url"]),
        home: text(&m["home"]),
        away: text(&m["away"]),
        status: status(&m["status"]),
        status_text: text(&m["status_text"]),
        time: text(&m["time"]),
        competition: text(&m["competition"]),
        result: text(&m["result_text"]),
        home_innings: heads("home"),
        away_innings: heads("away"),
        cards: list(&m["scorecard"]["innings"]).iter().map(card).collect(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::engine::normalize;
    use serde_json::json;

    struct Fixed(Value, i64);
    impl Ask for Fixed {
        fn get(&self, _: &str) -> Result<Value, Fail> {
            Ok(self.0.clone())
        }
        fn now(&self) -> i64 {
            self.1
        }
    }

    #[test]
    fn reads_a_match_and_asks_again_after_the_next_rebuild() {
        let m = json!({
            "match": { "id": "ss1", "home": "India", "away": "Sri Lanka", "status": "live", "status_text": "1st innings (home)",
                "competition": "T20 Series", "home_innings": [null, { "runs": "150", "wickets": 3, "overs": 12.4 }], "away_innings": [],
                "scorecard": { "innings": [{ "batting_runs": 152, "extras": 6, "batting": [{ "name": "A B", "runs": 9, "balls": 8, "out": false }], "bowling": [{ "name": "C D", "overs": "1.2", "runs": 7, "wickets": 0 }] }] } },
            "updated": "2026-12-27T13:30:00Z"
        });
        let now = time::parse("2026-12-27T13:30:20Z").unwrap();
        let mut id = String::new();
        let a = score("ind-v-sl", &mut id, &Fixed(m, now)).unwrap();
        assert_eq!((id.as_str(), a.wait, now - a.updated), ("ss1", 41_000, 20_000));
        let s = normalize(&a.data);
        assert_eq!((s.innings[0].runs, s.innings[0].wickets, s.innings[0].balls), (152, 3, 76));
    }

    #[test]
    fn nonsense_never_panics() {
        for v in [
            json!(null),
            json!([]),
            json!({"match": 5}),
            json!({"match": {}}),
            json!({"matches": [1, {}, {"url": "/"}, {"url": "/a/", "status": [] }]}),
            json!({"match": {"home_innings": {"a": 1}, "scorecard": {"innings": [7, {"batting": "x", "bowling": [null]}]}}}),
        ] {
            let ask = Fixed(v, 0);
            let _ = matches(&ask);
            if let Ok(a) = score("x y/z", &mut String::new(), &ask) {
                normalize(&a.data);
            }
        }
        assert_eq!(encode("a b/ü"), "a%20b%2F%C3%BC");
    }
}
