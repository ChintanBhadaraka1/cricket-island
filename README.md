<div align="center">

# Cricket Island

**The live cricket score, in a small glass island on top of your computer or phone.**

**For Windows, Android, Linux and Mac.**

[![Tests](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/test.yml/badge.svg)](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/test.yml)
[![Latest version](https://img.shields.io/github/v/release/ChintanBhadaraka1/cricket-island?label=version)](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest)
[![MIT licence](https://img.shields.io/badge/licence-MIT-blue)](LICENSE)

### Download for [Windows](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Setup.exe), [Android](#android), [Linux](#linux) or [Mac](#mac)

Free · 2 to 6 MB · 64-bit Windows 10 or 11, Android 8 or newer, 64-bit Linux, or a Mac with an Apple processor · [Website](https://chintanbhadaraka1.github.io/cricket-island/)

![Cricket Island open over a stadium background, showing a T20 chase: score, runs needed, batters, bowler and runs per over](docs/images/hero.png)

</div>

## What it does

Pick a match and the score stays on top of whatever you're doing. Fours, sixes and wickets play a short animation. Point at the island for the full picture.

![A four, a six and a wicket arriving on the island, then the full card opening](docs/images/demo.webp)

| The moments | Pick a match | Light theme |
|---|---|---|
| ![Score pills, with four, six and wicket animations](docs/images/moments.png) | ![Match list grouped into live now, stumps and coming up](docs/images/picker.png) | ![The full card in the light theme](docs/images/light.png) |

The pictures show version 1 with made-up teams; version 2 looks almost the same. To see it without a live match, choose **Play demo**.

## New in version 2

Written again in Rust, with the same look and far smaller. Measured by GitHub on a clean Windows PC: a 4 MB setup file instead of 106 MB, 8 MB on the disk and about 24 MB of RAM. It also runs on Macs.

**Version 2.1** adds the Android app. It has the same score, card and moments, and floats on top of your other apps.

Version 2 was tried by automatic checks on every system, and not yet by many people. If something is wrong, please [open an issue](https://github.com/ChintanBhadaraka1/cricket-island/issues/new/choose). You can always go back to [version 1.2.0](https://github.com/ChintanBhadaraka1/cricket-island/releases/tag/v1.2.0).

## Install

The [website](https://chintanbhadaraka1.github.io/cricket-island/#install) has a guide with pictures for every device, and what to do if something goes wrong.

### Windows

1. [Download the setup file](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Setup.exe) (about 4 MB) and open it. You don't need an administrator password.
2. If Windows shows **"Windows protected your PC"**, choose **More info**, then **Run anyway**. This can appear because the file isn't signed. PCs with Smart App Control turned on may block it completely.
3. The island opens at the top of your screen. Pick a match.

Setup adds a desktop and a Start menu icon. To start it with Windows, turn on **Start with Windows** in the tray menu.

- **Update:** the app doesn't update itself. Download the newer setup file and open it. Your settings are kept, also from version 1, which it replaces.
- **Remove:** Windows **Settings > Apps > Installed apps > Cricket Island**.

### Android

For Android 8 and newer. It isn't in the Play Store, so Android asks you a few questions.

1. [Download the APK](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Android.apk) (about 2 MB) and open it. If Android asks, allow installing from this source. Very old phones need the [32-bit version](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Android-32bit.apk).
2. Open Cricket Island and allow **Display over other apps**. If the switch is grey, open **Settings > Apps > Cricket Island**, tap the three dots and choose **Allow restricted settings**.
3. Pick a match. Tap the island for the card, tap beside it to close it, and hold it for the menu.

If the island disappears after a while, set the app's battery use to **Unrestricted**. On realme, Oppo, OnePlus, Vivo and Xiaomi, also allow **Auto launch**. On Android 16, phones that support Live Updates can show the score in the status bar too.

To update, open the newer APK. To remove it, uninstall it like any app.

### Linux

For 64-bit Intel and AMD PCs, from about 2024 on (glibc 2.39). On an older system, use [version 1.2.0](https://github.com/ChintanBhadaraka1/cricket-island/releases/tag/v1.2.0).

- **Ubuntu 24.04, Debian 13, Mint 22 and newer:** [download the .deb](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Linux.deb) and open it, or run `sudo apt install ./Cricket-Island-Linux.deb` in the folder you saved it to. To remove it, run `sudo apt remove cricket-island`.
- **Fedora, Arch and others:** [download the AppImage](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Linux.AppImage), allow it to run (**Properties > Executable as Program**, or `chmod +x Cricket-Island-Linux.AppImage`) and open it. To remove it, delete the file. There is also a [.tar.gz](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest/download/Cricket-Island-Linux.tar.gz) with only the program.

To update, install the newer .deb or replace the AppImage. Your settings are kept.

Some things differ on Linux:

- The glass is almost solid. The live blur is only on Windows.
- It needs X11 or XWayland. Under Wayland, the keyboard shortcuts may only work in some apps. Use the tray ball, or right-click the island.
- GNOME shows the tray ball only with the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/), which Ubuntu already has. Without it, right-click the island. If you have hidden the island, open Cricket Island again to bring it back.

### Mac

For Macs with an Apple processor (M1 or newer) and macOS 12 or newer.

1. Get **Cricket-Island-macOS.zip** from the [newest release](https://github.com/ChintanBhadaraka1/cricket-island/releases/latest) (it can arrive a little after the other files), open it and move **Cricket Island** to Applications.
2. Open it. macOS blocks it the first time, because it isn't signed with Apple. Then choose **Open Anyway** in **System Settings > Privacy & Security**.

The shortcuts are `Control+Option+P` and `Control+Option+I`. To remove it, move the app to the Bin.

The files for all systems are built by [GitHub Actions](https://github.com/ChintanBhadaraka1/cricket-island/actions/workflows/release.yml) from the code in this repository.

## Use it

- **The ring** is the current over, with one arc per ball. Green is a four, gold a six, red a wicket.
- **The last ball** is shown at the end of the pill. In a chase, so is what's needed.
- **Point at the island** for this over ball by ball, batters (`*` is on strike), bowler, run rate, projected score and runs per over. Red dots are wickets; in a chase, the grey bars are the first innings.
- **Refresh** asks for a newer score every time you press it.
- **Pause or resume:** `Ctrl+Alt+P`. It resumes at the current score and doesn't replay what you missed.
- **Hide or show:** `Ctrl+Alt+I`, or click the red ball in the system tray. While hidden, it doesn't check the score.
- **Right-click the tray ball** for match, score source, position, theme, live blur, start with Windows and quit. A right click on the island opens the same menu.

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
- On Windows, the glass effect blurs a small live picture of the part of your screen behind the island. The picture stays in memory and is never saved or sent. To avoid blurring itself, the island is left out of screenshots and screen sharing. Turn off **Live glass blur** in the tray menu to include it.
- Settings are kept on your PC, in `%APPDATA%\cricket-island` on Windows, `~/.config/cricket-island` on Linux and `~/Library/Application Support/cricket-island` on a Mac.

Live blur is only on Windows and needs Windows 10 version 2004 or newer. Games in exclusive full-screen mode can still cover the island.

## Contribute

Bug reports, ideas and pull requests are welcome. Nobody can push straight to `main`: fork the project, make your change on a branch and open a pull request. It's merged after the automatic checks pass and the maintainer approves it.

[CONTRIBUTING.md](CONTRIBUTING.md) explains how to run the app from source and where things are. To report a problem, [open an issue](https://github.com/ChintanBhadaraka1/cricket-island/issues/new/choose).

## Licence and credits

The code is under the [MIT licence](LICENSE). Scores belong to their providers.

The interface is made with [Slint](https://slint.dev), used under its [royalty-free licence](https://slint.dev/terms-and-conditions).

[![Made with Slint](https://github.com/slint-ui/slint/raw/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

Cricket Island is an independent project. It isn't made, approved or supported by ESPN, SportScore, the ICC or any cricket board.
