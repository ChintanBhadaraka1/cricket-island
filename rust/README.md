# The app

Cricket Island since version 2, written in Rust. How to install and use it is in the [main README](../README.md); how it was planned is in [PLAN.md](PLAN.md), and what is worth looking at on a real PC in [OWNER-CHECKS.md](OWNER-CHECKS.md).

## How small it is

Measured by GitHub on 28 and 29 Dec 2026, on a clean PC for each system, with the demo match:

| | Rust on Windows | Rust on Linux | Electron on Windows |
|---|---|---|---|
| Download | 3.7 MB setup file | 4.7 MB .deb | 106 MB setup file |
| On the disk | 8 MB | 11 MB | not measured |
| RAM, showing the pill | 24 MB, of which 4 MB its own | 12 MB | not measured |
| CPU while paused | 0.2 to 0.3% of one core, for the live glass | 0% | not measured |
| Ready after the start | 0.3 to 0.6 seconds | not measured | not measured |

One frame of the card opening takes about 5 ms to paint at 200% scaling, measured on a Linux test machine, so there is time left for 60 frames a second.

## What is different from version 1

- The live glass blur on Windows looks the same, but it only reads the small part of the screen behind the island, and less often while nothing moves there. That picture stays in memory and is never saved or sent. As before, the island is left out of screenshots while it is on; turn off **Live glass blur** in the menu to include it.
- The live dot doesn't pulse.
- The pointer stays an arrow over the buttons, and times always look like "7:30 PM".
- It doesn't turn on **Start with Windows** by itself. An update from version 1 keeps the choice.

## Build it yourself

With [Rust](https://rustup.rs), in this folder:

```
cargo run --release -- --demo
cargo test
cargo run --release -- --screenshot card.png --view card --backdrop --blur
```

On Linux you also need `libfontconfig1-dev` (Debian and Ubuntu) or `fontconfig-devel` (Fedora).

| Where | What |
|---|---|
| `src/score/` | Sources, limits, events and the demo match. No interface in here |
| `src/core.rs` | What is followed, when to ask, pause and hide |
| `src/view.rs`, `ui/` | The interface |
| `src/glass.rs`, `src/paint.rs`, `src/scenes.rs` | The glass, the ring, the chart and the animations |
| `src/platform/` | Window, tray, menu and shortcuts for each system |
| `setup/`, `test/` | The setup file, and checks that GitHub runs on a real Windows PC |

## Licence and credits

The code is under the [MIT licence](../LICENSE). The licences of everything built into the program are in **Licences.txt**, next to it. Scores belong to ESPN and SportScore; see the [main README](../README.md).

The interface is made with [Slint](https://slint.dev), used under its [royalty-free licence](https://slint.dev/terms-and-conditions). That licence asks for this badge on the page where the program can be downloaded:

[![Made with Slint](https://github.com/slint-ui/slint/raw/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
