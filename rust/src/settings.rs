//! What is kept over a restart: one small JSON file. A missing or damaged file means the usual settings.

use crate::core::Last;
use crate::platform::{self, Horizontal, Vertical};
use crate::score::Ref;
use crate::score::api::{Mode, Source, Usage};
use crate::score::json::{list, text};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Look {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub v: Vertical,
    pub h: Horizontal,
    pub look: Look,
    /// The live blurred picture behind the glass (Windows only).
    pub glass: bool,
    pub mode: Mode,
    pub usage: [Usage; 2],
    pub last: Option<Last>,
}

impl Default for Settings {
    fn default() -> Self {
        Self::read(&Value::Null)
    }
}

/// Positions, looks and sources with their names in the file and in the menu.
pub const POSITIONS: [(&str, &str); 5] = [
    ("top-center", "Top centre"),
    ("top-left", "Top left"),
    ("top-right", "Top right"),
    ("bottom-left", "Bottom left"),
    ("bottom-right", "Bottom right"),
];
pub const LOOKS: [(Look, &str, &str); 3] = [
    (Look::System, "system", if cfg!(windows) { "Same as Windows" } else { "Same as the system" }),
    (Look::Dark, "dark", "Dark"),
    (Look::Light, "light", "Light"),
];
pub const MODES: [(Mode, &str, &str); 3] = [
    (Mode::Auto, "auto", "Automatic (fastest first)"),
    (Mode::Only(Source::Espn), "espn", "ESPN only"),
    (Mode::Only(Source::SportScore), "sportscore", "SportScore only"),
];

/// The folder for the settings, the same as in version 1, so an update keeps them. `ISLAND_PROFILE` chooses another one, for tests.
pub fn folder() -> PathBuf {
    if let Some(own) = std::env::var_os("ISLAND_PROFILE").filter(|p| !p.is_empty()) {
        return own.into();
    }
    platform::config_folder().join("cricket-island")
}
fn file(folder: &Path) -> PathBuf {
    folder.join("island.json")
}

impl Settings {
    pub fn position(&self) -> &'static str {
        POSITIONS.iter().map(|p| p.0).find(|p| platform::position(p) == Some((self.v, self.h))).unwrap_or("top-center")
    }

    pub fn load(folder: &Path) -> Self {
        let data = fs::read(file(folder)).ok().and_then(|b| serde_json::from_slice(&b).ok());
        Self::read(&data.unwrap_or(Value::Null))
    }

    fn read(j: &Value) -> Self {
        let named = |key: &str| j[key].as_str().unwrap_or("");
        let known = POSITIONS.iter().any(|p| p.0 == named("position"));
        let (v, h) = platform::position(named("position")).filter(|_| known).unwrap_or_default();
        let usage = |s: &str| {
            let u = &j["usage"][s];
            Usage {
                start: u["start"].as_i64().unwrap_or(0),
                count: u["count"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32,
                blocked_until: u["blockedUntil"].as_i64().unwrap_or(0),
            }
        };
        Self {
            v,
            h,
            look: LOOKS.iter().find(|l| l.1 == named("theme")).map_or(Look::System, |l| l.0),
            glass: j["glass"].as_bool().unwrap_or(true),
            mode: MODES.iter().find(|m| m.1 == named("source")).map_or(Mode::Auto, |m| m.0),
            usage: [usage("espn"), usage("sportscore")],
            last: read_last(&j["last"]),
        }
    }

    fn write(&self) -> Value {
        let usage = |u: Usage| json!({ "start": u.start, "count": u.count, "blockedUntil": u.blocked_until });
        let last = self.last.as_ref().map(|l| {
            let mut refs = json!({});
            for r in l.refs.iter().flatten() {
                match r {
                    Ref::Espn { league, event } => refs["espn"] = json!({ "league": league, "event": event }),
                    Ref::SportScore { slug, id } => refs["sportscore"] = json!({ "slug": slug, "id": id }),
                }
            }
            json!({ "refs": refs, "teams": l.teams, "time": l.time, "at": l.at })
        });
        json!({
            "position": self.position(),
            "theme": LOOKS.iter().find(|l| l.0 == self.look).map(|l| l.1),
            "glass": self.glass,
            "source": MODES.iter().find(|m| m.0 == self.mode).map(|m| m.1),
            "usage": { "espn": usage(self.usage[0]), "sportscore": usage(self.usage[1]) },
            "last": last,
        })
    }

    /// Writes a new file first and then swaps it in, so a crash never leaves half a file.
    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)?;
        let fresh = folder.join("island.new");
        fs::write(&fresh, self.write().to_string())?;
        fs::rename(fresh, file(folder))
    }
}

fn read_last(l: &Value) -> Option<Last> {
    let [a, b] = list(&l["teams"]) else { return None };
    let filled = |v: &Value| Some(text(v)).filter(|t| !t.is_empty());
    let (e, s) = (&l["refs"]["espn"], &l["refs"]["sportscore"]);
    let espn = filled(&e["league"]).zip(filled(&e["event"])).map(|(league, event)| Ref::Espn { league, event });
    let score = filled(&s["slug"]).map(|slug| Ref::SportScore { slug, id: text(&s["id"]) });
    if espn.is_none() && score.is_none() {
        return None;
    }
    Some(Last { refs: [espn, score], teams: [text(a), text(b)], time: text(&l["time"]), at: l["at"].as_i64()? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_survives_a_restart() {
        let folder = std::env::temp_dir().join(format!("island-test-{}", std::process::id()));
        assert_eq!(Settings::load(&folder), Settings::default());
        let s = Settings {
            v: Vertical::Bottom,
            h: Horizontal::Right,
            look: Look::Light,
            glass: false,
            mode: Mode::Only(Source::Espn),
            usage: [Usage { start: 5, count: 7, blocked_until: 9 }, Usage::default()],
            last: Some(Last {
                refs: [
                    Some(Ref::Espn { league: "1".into(), event: "2".into() }),
                    Some(Ref::SportScore { slug: "a-v-b".into(), id: String::new() }),
                ],
                teams: ["A".into(), "B “quoted”".into()],
                time: "2026-12-27T13:30Z".into(),
                at: 1_800_000_000_000,
            }),
        };
        s.save(&folder).unwrap();
        s.save(&folder).unwrap(); // over an existing file
        assert_eq!(Settings::load(&folder), s);
        fs::write(file(&folder), "{ half a fi").unwrap();
        assert_eq!(Settings::load(&folder), Settings::default());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn odd_values_fall_back_to_the_usual_ones() {
        let j = json!({ "position": "bottom-center", "theme": 5, "source": "x", "usage": [], "last": { "teams": ["A"], "refs": 1 } });
        assert_eq!(Settings::read(&j), Settings::default());
        let j = json!({ "last": { "teams": ["A", "B"], "refs": { "espn": { "league": "", "event": "1" } }, "at": 1 } });
        assert_eq!(Settings::read(&j).last, None);
    }
}
