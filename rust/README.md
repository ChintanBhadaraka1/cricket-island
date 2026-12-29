# Cricket Island in Rust (alpha)

The same island as the Electron app, in a program of about 10 MB instead of a few hundred. It is a version to try: the Electron app is still the released one. What is planned and done is in [PLAN.md](PLAN.md).

## Get it on Windows

You need 64-bit Windows 10 or 11, and you must be signed in to GitHub.

1. Open the [builds of the Rust version](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/rust.yml?query=branch%3Arust-slint) and choose the newest one with a green tick. A red cross only because of **macos** is fine too: GitHub sometimes has no free Mac. What counts for Windows are the ticks at **windows** and **try-setup**.
2. Under **Artifacts**, at the bottom, download **cricket-island-windows-setup**. Builds are kept for 7 days.
3. Open the zip file, then **Cricket-Island-Rust-Setup.exe** in it. If Windows shows **"Windows protected your PC"**, choose **More info**, then **Run anyway**: the file isn't signed.
4. Quit the Electron version while you try this one. Both use Ctrl+Alt+P and Ctrl+Alt+I.

It installs for you only, as **Cricket Island (Rust)**, and doesn't touch the Electron version or its settings. It doesn't start with Windows until you turn that on in the menu (right-click the red ball in the tray). To remove it, use Windows **Settings > Apps > Installed apps**.

Prefer no setup? **cricket-island-windows** holds the program itself. It runs from any folder.

## Linux and macOS

On the same page, **cricket-island-linux** holds a .deb for Ubuntu 24.04, Debian 13 and newer (`sudo apt install ./Cricket-Island-Rust-Linux.deb`), an AppImage for Fedora, Arch and others from 2024 or newer, and a .tar.gz with only the program. Allow the AppImage to run first (**Properties > Executable as Program**, or `chmod +x`). The island needs X11 or XWayland. **cricket-island-macos** holds an app for Macs with an Apple processor. It isn't signed: after the first try to open it, allow it under **System Settings > Privacy & Security**. Nobody has tried it on a real Mac yet.

On both, a right click on the island opens the menu too.

[OWNER-CHECKS.md](OWNER-CHECKS.md) lists what is worth looking at on a real PC.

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

## What is different from the Electron version

- The live glass blur on Windows looks the same, but it only reads the small part of the screen behind the island, and less often while nothing moves there. That picture stays in memory and is never saved or sent. As before, the island is left out of screenshots while it is on; turn off **Live glass blur** in the menu to include it.
- The live dot doesn't pulse.
- The pointer stays an arrow over the buttons, and times always look like "7:30 PM".
- It keeps its own settings, in `%APPDATA%\cricket-island-rust` on Windows and `~/.config/cricket-island-rust` on Linux.

## Build it yourself

With [Rust](https://rustup.rs), in this folder:

```
cargo run --release -- --demo
cargo test
cargo run --release -- --screenshot card.png --view card --backdrop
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
