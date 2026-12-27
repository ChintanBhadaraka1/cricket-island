<div align="center">

# Cricket Island

**The live cricket score, in a small glass island at the top of your Windows or Linux screen.**

[![Tests](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/test.yml/badge.svg)](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/test.yml)
[![Latest version](https://img.shields.io/github/v/release/ChintanBhadaraka1/cricket-island?label=version)](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest)
[![MIT licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

### Download for [Windows](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Setup.exe) or [Linux](#linux)

Free · 64-bit Windows 10 or 11, or 64-bit Linux · [Website](https://chintanbhadaraka1.github.io/cricket-island/)

![Cricket Island open over a stadium background, showing a T20 chase: score, runs needed, batters, bowler and runs per over](docs/images/hero.png)

</div>

## What it does

Pick a match and the score stays on top of whatever you're doing. Fours, sixes and wickets play a short animation. Point at the island for the full picture.

![A four, a six and a wicket arriving on the island, then the full card opening](docs/images/demo.webp)

| The moments | Pick a match | Light theme |
|---|---|---|
| ![Score pills, with four, six and wicket animations](docs/images/moments.png) | ![Match list grouped into live now, stumps and coming up](docs/images/picker.png) | ![The full card in the light theme](docs/images/light.png) |

The pictures show the real app with made-up teams. To see it without a live match, choose **Play demo**.

## Install

### Windows

1. [Download the setup file](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Setup.exe) (a little over 100 MB) and open it. You don't need an administrator password.
2. If Windows shows **"Windows protected your PC"**, choose **More info**, then **Run anyway**. This can appear because the file isn't signed. PCs with Smart App Control turned on may block it completely.
3. The island opens at the top of your screen. Pick a match.

Setup adds a desktop and a Start menu icon and turns on **Start with Windows**, which you can turn off from the tray menu.

- **Update:** the app doesn't update itself. Download the newer setup file and open it; your settings are kept. If the island is running, press **OK** to let setup close it.
- **Remove:** Windows **Settings > Apps > Installed apps > Cricket Island**.

### Linux

For 64-bit Intel and AMD PCs.

- **Ubuntu, Debian, Mint and similar:** [download the .deb](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Linux.deb) (about 100 MB) and open it, or run `sudo apt install ./Cricket-Island-Linux.deb` in the folder you saved it to. **Cricket Island** then appears with your other apps. To remove it, run `sudo apt remove cricket-island`.
- **Fedora, Arch and others:** [download the AppImage](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Linux.AppImage) (a little under 120 MB), allow it to run (**Properties > Executable as Program**, or `chmod +x Cricket-Island-Linux.AppImage`) and open it. To remove it, delete the file.

To update, install the newer .deb or replace the AppImage. Your settings are kept.

Some things differ on Linux:

- The island has a solid look. Live glass blur is only on Windows.
- On GNOME with Wayland, the usual desktop on Ubuntu and Fedora, the keyboard shortcuts don't work while you are in another app. Use the tray ball, or right-click the island.
- On KDE with Wayland, the score card closes after 8 seconds without pointer movement. Move the pointer over the island to open it again.
- GNOME shows the tray ball only with the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/), which Ubuntu already has. Without it, right-click the island. If you have hidden the island, open Cricket Island again to bring it back.
- It doesn't start by itself until you turn on **Start when I log in** in the menu.
- With display scaling such as 125%, the island can look a little soft on Wayland.
- On Ubuntu, choose the .deb. Ubuntu blocks a security feature (the browser sandbox) for AppImages, so the AppImage runs without it.

The files for both systems are built by [GitHub Actions](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/release.yml) from the code in this repository.

## Use it

- **The ring** is the current over, with one arc per ball. Green is a four, gold a six, red a wicket.
- **The last ball** is shown at the end of the pill. In a chase, so is what's needed.
- **Point at the island** for this over ball by ball, batters (`*` is on strike), bowler, run rate, projected score and runs per over. Red dots are wickets; in a chase, the grey bars are the first innings.
- **Refresh** asks for a newer score every time you press it.
- **Pause or resume:** `Ctrl+Alt+P`. It resumes at the current score and doesn't replay what you missed.
- **Hide or show:** `Ctrl+Alt+I`, or click the red ball in the system tray. While hidden, it doesn't check the score.
- **Right-click the tray ball** for match, score source, position, theme, live blur, start with Windows and quit. On Linux, you can also right-click the island.

After a restart it goes back to the match you were following. Opening the icon again shows you where the island is.

## Where scores come from

| | ESPN (main) | SportScore (backup) |
|---|---|---|
| Key or payment | None | None |
| New data | Every ball | Once a minute |
| Delay measured in one T20I on 27 Dec 2026 | Typically 8 s, up to 31 s | Typically 79 s, up to 159 s |
| Daily limit | None published; the app stops itself at 15,000 calls | About 10,000 per public IP address; the app stops itself at 9,000 |

If ESPN fails, refuses, freezes or reaches the limit, SportScore takes over in the same update and ESPN is tried again later. Point at the tray ball to see how many calls were made today.

ESPN's feed is public but **not an official, documented API**. It can change or stop without notice, and ESPN's terms may not allow every use. Use the app for yourself, not for a commercial service.

## Privacy

- No account, ads or tracking. The app contacts only ESPN and SportScore, and like any website they can see your IP address.
- The glass effect blurs a small live picture of your screen behind the island. The picture stays in memory and is never saved or sent. To avoid blurring itself, the island is left out of screenshots and screen sharing. Turn off **Live glass blur** in the tray menu to include it.
- Settings are kept on your PC, in `%APPDATA%\cricket-island` on Windows and `~/.config/cricket-island` on Linux.

Live blur is only on Windows and needs Windows 10 version 2004 or newer. Games in exclusive full-screen mode can still cover the island.

## Contribute

Bug reports, ideas and pull requests are welcome. Nobody can push straight to `main`: fork the project, make your change on a branch and open a pull request. It's merged after the automatic checks pass and the maintainer approves it.

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to run the app from source and where things are. To report a problem, [open an issue](https://github.com/ChintanBhadaraka1/cricket-island/issues/new/choose).

## Licence and credits

The code is under the [MIT licence](LICENSE). Scores belong to their providers.

Cricket Island is an independent project. It isn't made, approved or supported by ESPN, SportScore, the ICC or any cricket board.
