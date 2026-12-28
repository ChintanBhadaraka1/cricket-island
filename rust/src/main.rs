//! Cricket Island: the live cricket score in a small glass island at the top of the screen.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod glass;
mod platform;
mod score;

use platform::{Stage, headless::Headless};
use slint::ComponentHandle;
use std::{path::Path, process::ExitCode, time::Duration};

slint::include_modules!();

const HELP: &str = "Cricket Island
  --position <place>        such as top-center or bottom-right
  --screenshot <file.png>   save a picture of the island and quit
      --light               light theme
      --scale <number>      display scaling, 2 by default
      --backdrop            put a stadium behind it";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if has("--help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let done = match value("--screenshot") {
        Some(file) => {
            let scale = value("--scale").and_then(|s| s.parse().ok()).unwrap_or(2.0f32).clamp(0.5, 4.0);
            screenshot(Path::new(&file), scale, !has("--light"), has("--backdrop"))
        }
        None => run(value("--position").as_deref().and_then(platform::position).unwrap_or_default()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// Makes the interface and connects the parts that Rust paints.
fn interface() -> Result<Island, slint::PlatformError> {
    let ui = Island::new()?;
    let weak = ui.as_weak();
    ui.on_paint_glass(move |width, height, x, y, w, h, radius, dark| {
        let px = weak.upgrade().map_or(1.0, |ui| ui.window().scale_factor());
        glass::paint(width.round() as u32, height.round() as u32, glass::Shape { x, y, w, h, radius }, dark, px)
    });
    Ok(ui)
}

/// The window's size for the island as it is now.
fn stage(ui: &Island) -> Stage {
    let room = ui.get_room();
    Stage { width: ui.get_island_w() + room * 2.0, height: ui.get_island_h() + room * 2.0, room, ..Default::default() }
}

fn run((v, h): (platform::Vertical, platform::Horizontal)) -> Outcome {
    let desktop = platform::Desktop::install()?;
    let ui = interface()?;
    ui.show()?;
    desktop.set_stage(Stage { v, h, ..stage(&ui) });
    desktop.set_visible(true);
    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn screenshot(file: &Path, scale: f32, dark: bool, backdrop: bool) -> Outcome {
    let screen = Headless::install(scale)?;
    let ui = interface()?;
    ui.global::<Theme>().set_dark(dark);
    ui.show()?;
    let s = stage(&ui);
    screen.resize(s.width, s.height);
    screen.advance(Duration::from_millis(50));
    let mut picture = screen.picture();
    if backdrop {
        picture.on_stadium();
    }
    picture.save(file)?;
    Ok(())
}
