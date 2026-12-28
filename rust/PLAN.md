# Cricket Island in Rust + Slint: the plan

Goal: the same island as the Electron app, using far less disk space and RAM. This work lives on the `rust-slint` branch.
The Electron app in `src/` stays as it is: it is the reference for behaviour and looks, and it keeps being the released version until the owner decides otherwise.

## Targets

| | Target | Electron app |
|---|---|---|
| Program file | under 20 MB | setup file of about 106 MB |
| RAM, showing the pill | under 60 MB | measure on the owner's PC |
| CPU, nothing happening | close to 0% | measure on the owner's PC |

First check, 29 Dec 2026: an empty Slint 1.19.1 pill (winit + software renderer) built to 10 MB and used 14 MB of RAM under Xvfb on Linux. See `rust/README.md` for the measurements of the finished program.

## Decisions

- Everything new goes in `rust/`: the crate, its tests and its notes. The only files outside it are GitHub workflows.
- Slint with its software renderer. It runs in a small window shell of our own (`rust/src/platform/`), because winit with softbuffer moves and paints a window in separate steps (the island would jump while it grows) can't let clicks through beside the island, and paints black corners on macOS.
- Windows uses a layered window (`UpdateLayeredWindow`): one step for place, size and picture, smooth see-through corners, no graphics card needed.
- Score code, events and settings are plain Rust modules without UI, so they can be tested in the cloud.
- System-specific window code goes in `rust/src/platform/` with one file each for Windows, Linux and macOS.
- The window is as big as the visible island and changes size with it, so no pointer polling is needed.
- No screen capture for the glass. Windows uses its own backdrop if it looks right with the rounded shape, otherwise a translucent look. Linux and macOS start with the translucent look.
- No timer or animation runs while nothing changes. The live dot does not pulse forever.
- Same rules as `CONTRIBUTING.md`: free, no keys, no tracking, fair to the score providers, "Powered by SportScore" link kept.
- Slint is used under its royalty-free licence, which asks for credit in the app. Checked on 29 Dec 2026: the Slint badge must be on a public page where the program can be downloaded. It is in `rust/README.md`; a release also needs it on the website.

## Progress

Take the first item that is not ticked, push it, then go on with the next. The owner wants a version to try on Windows by 06:00 India time on 29 Dec 2026, so everything Windows needs comes before Linux and macOS.

### Phase 1: base
- [x] 1.1 Crate in `rust/` with a size-focused release profile, a static pill window (no frame, on top, not in the taskbar where possible, top centre), and a `--screenshot <file>` option that renders a named view to PNG for checking in the cloud
- [x] 1.2 Workflow `.github/workflows/rust.yml`: on pushes to `rust-slint` that touch `rust/`, run format, clippy, tests and release builds on Windows, Linux and macOS, and keep the programs as downloadable artifacts for 7 days

### Phase 2: scores, without UI
- [x] 2.1 Port `src/engine.js` (normalize, Tracker, events) and its tests
- [x] 2.2 Port `src/espn.js` and `src/sportscore.js` with their tests, using saved or made-up answers, not live calls
- [x] 2.3 Port `src/api.js`: source choice, switching to the backup, waits, daily limits, offline state, with its tests
- [x] 2.4 Port `src/demo.js` and the background polling, connected to the pill

### Phase 3: the island's looks
- [x] 3.1 Colours, dark and light theme, fonts, and the real pill: over ring, team, score, overs, last ball, chase text
- [x] 3.2 Match picker: live now, stumps, coming up, loading, errors, limit reached
- [x] 3.3 Card on hover: innings, this over, batters, bowler, rates, runs-per-over chart, buttons, source credit
- [x] 3.4 Smooth change between pill, card and picker, with the window following the size

### Phase 4: moments
- [x] 4.1 Six, four and wicket animations. None for 1, 2 and 3
- [x] 4.2 Over completed, milestone, innings over and result animations, and the queue that plays them in order

### Phase 5: working like an app
- [x] 5.1 Settings file, last match after a restart, single instance, pause and resume without replaying
- [x] 5.2 Tray icon and menu: match, source, position, theme, pause, hide, demo, start with the system, quit
- [x] 5.3 Shortcuts Ctrl+Alt+P and Ctrl+Alt+I, stopping calls while hidden, waking from sleep, display changes

### Phase 6: each system
- [x] 6.1 Windows: staying on top, not taking focus, glass look, start with Windows, program icon, no console window
- [x] 6.2 Windows setup file in the workflow, as an artifact and not a release, installed beside the Electron app without touching it. Short `rust/README.md` on how to get and start it
- [x] 6.3 Linux: X11 and XWayland, start at login, desktop file
- [x] 6.4 macOS: menu bar, staying on top, no Dock icon, place below the notch

### Phase 7: ready to try
- [x] 7.1 Size, RAM and idle CPU pass: remove unused crates and features, write the measurements in `rust/README.md`
- [x] 7.2 Linux and macOS files in the workflow: .deb and .tar.gz, macOS app in a zip. Artifacts only, no release
- [x] 7.4 AppImage for Linux in the workflow, packed with Ubuntu's squashfs-tools and a runtime pinned by its checksum
- [x] 7.3 Final review against every feature in the main `README.md`, fix what is missing, finish `rust/README.md`, check licences and credits

## Assumptions

One line for each choice made without asking the owner.

- The Rust version starts beside the Electron app, not in place of it.
- Windows comes first, then Linux, then macOS.
- The Rust version calls itself 2.0.0-alpha.1 until the owner decides on a release.
- macOS is built for Apple processors only.
- The live dot and the ring's centre don't pulse, and the ring has small gaps between the balls so each one can be counted.
- Dates in the list look like "Mon 28 Dec 7:30 PM" on every PC, instead of following the language of the system.
- The card opens after the pointer has rested on the island for a moment (0.09 seconds), so it doesn't flash up in passing.
- On Linux the program brings its own TLS (rustls with ring); Windows and macOS use the one of the system.
- Settings of the Rust version are kept in a folder of their own (`cricket-island-rust`), so both versions can be installed. They don't share the match, the theme or the count of calls.
- The Rust version doesn't turn on "Start with Windows" by itself, or both islands would appear after every start.
- On Linux and macOS, a right click opens the menu inside the island, because not every desktop has a tray. A row with several choices goes on to the next one with each click.
- The settings are saved at most once a minute while a match is followed, and at once after a change in the menu.
- Windows gets the see-through glass without blur: its own backdrop only fits square windows or small corners, not a pill.
- The setup file is made with NSIS on Linux and tried on a clean Windows PC in the workflow.
- The glass lets through 3 to 4% of what is behind it. More made text on a busy window hard to read, because nothing is blurred.
- Besides the .deb there is a .tar.gz with only the program, and an AppImage, for Fedora, Arch and others.
- The AppImage uses the runtime from electron-builder's tools instead of appimagetool. Its checksum comes from their npm package.
- The AppImage brings no libraries along and needs glibc 2.39 (2024) or newer, like the .deb.
- A failed macOS job doesn't fail the whole build, because GitHub often has no free Mac. The app passed there on 28 Dec 2026 (commit db103df); look at that job before a release.
