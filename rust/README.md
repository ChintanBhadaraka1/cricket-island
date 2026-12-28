# Cricket Island in Rust (alpha)

The same island as the Electron app, in a program of about 10 MB instead of a few hundred. It is a version to try: the Electron app is still the released one. What is planned and done is in [PLAN.md](PLAN.md).

## Get it on Windows

You need 64-bit Windows 10 or 11, and you must be signed in to GitHub.

1. Open the [builds of the Rust version](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/rust.yml?query=branch%3Arust-slint) and choose the newest one with a green tick.
2. Under **Artifacts**, at the bottom, download **cricket-island-windows-setup**. Builds are kept for 7 days.
3. Open the zip file, then **Cricket-Island-Rust-Setup.exe** in it. If Windows shows **"Windows protected your PC"**, choose **More info**, then **Run anyway**: the file isn't signed.
4. Quit the Electron version while you try this one. Both use Ctrl+Alt+P and Ctrl+Alt+I.

It installs for you only, as **Cricket Island (Rust)**, and doesn't touch the Electron version or its settings. It doesn't start with Windows until you turn that on in the menu (right-click the red ball in the tray). To remove it, use Windows **Settings > Apps > Installed apps**.

Prefer no setup? **cricket-island-windows** holds the program itself. It runs from any folder.

## Linux and macOS

On the same page, **cricket-island-linux** holds a .deb for Ubuntu 24.04, Debian 13 and newer (`sudo apt install ./Cricket-Island-Rust-Linux.deb`), and a .tar.gz with only the program for other systems. It needs X11 or XWayland. **cricket-island-macos** holds an app for Macs with an Apple processor. It isn't signed: after the first try to open it, allow it under **System Settings > Privacy & Security**. Nobody has tried it on a real Mac yet.

On both, a right click on the island opens the menu too.

[OWNER-CHECKS.md](OWNER-CHECKS.md) lists what is worth looking at on a real PC.

## What is different from the Electron version

- No live blur behind the island: it would need a live picture of the screen. The glass is a little denser instead, and the island shows up in screenshots and screen sharing.
- The live dot doesn't pulse, so the program does nothing at all between two scores.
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

The code is under the [MIT licence](../LICENSE). The interface is made with [Slint](https://slint.dev), used under its [royalty-free licence](https://slint.dev/terms-and-conditions). Scores belong to ESPN and SportScore; see the [main README](../README.md).
