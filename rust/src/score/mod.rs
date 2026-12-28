//! Scores: reading them, choosing a source, and finding what just happened. Nothing in here knows about the interface.
#![allow(dead_code)] // until item 2.4 connects it to the pill

pub mod api;
pub mod engine;
pub mod espn;
pub mod json;
pub mod sportscore;
pub mod time;

use serde_json::Value;

/// Why a source didn't answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    /// Told to stop, or stopped by our own daily limit, until this time.
    Limit(i64),
    Other(String),
}

/// Asks a source for one address and returns the JSON. Counts calls and obeys limits (see `api.rs`).
pub trait Ask: Sync {
    fn get(&self, url: &str) -> Result<Value, Fail>;
    /// Milliseconds since 1970.
    fn now(&self) -> i64;
}

/// How a source names a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ref {
    Espn { league: String, event: String },
    SportScore { slug: String, id: String },
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct ListedTeam {
    pub name: String,
    pub score: String,
}

/// One line in a source's list of matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub at: Ref,
    pub live: bool,
    pub time: String,
    pub popular: bool,
    pub competition: String,
    pub status_text: String,
    pub teams: [ListedTeam; 2],
}

/// A match as it is now, and when to ask again.
#[derive(Clone, Debug)]
pub struct Answer {
    pub data: engine::Match,
    pub updated: i64,
    pub wait: i64,
}
