//! Cricket Island: the live cricket score in a small glass island at the top of the screen.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)] // until Phase 5 connects the menu and the settings

mod app;
mod core;
mod glass;
mod net;
mod paint;
mod pictures;
mod platform;
mod scenes;
mod score;
mod view;

use std::process::ExitCode;

slint::include_modules!();

const HELP: &str = "Cricket Island
  --demo                    play the demo match
  --position <place>        such as top-center or bottom-right
  --screenshot <file.png>   save a picture of the island and quit, with:
      --view <name>         pill, card, picker, six, four, wicket, over, milestone, innings, result, break or offline
      --at <ms>             this long after the view opened (default: when it has settled)
      --light               light theme
      --scale <number>      display scaling (default 2)
      --backdrop            put a stadium behind it";

pub type Outcome = Result<(), Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let done = match value("--screenshot") {
        Some(file) => pictures::take(&pictures::Shot {
            file: file.into(),
            view: value("--view").unwrap_or_else(|| "card".into()),
            at: value("--at").and_then(|s| s.parse().ok()),
            scale: value("--scale").and_then(|s| s.parse().ok()).unwrap_or(2.0f32).clamp(0.5, 4.0),
            dark: !has("--light"),
            backdrop: has("--backdrop"),
        }),
        None => app::run(app::Options {
            place: value("--position").as_deref().and_then(platform::position).unwrap_or_default(),
            demo: has("--demo"),
            dark: !has("--light"),
        }),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
