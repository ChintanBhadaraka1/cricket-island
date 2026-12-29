# To check on your own PC

The cloud has no Windows or Mac screen, so these things can't be tried there. Each finished item adds what you should look at.
Write what you see under an item, or tick it if it's fine.

Close the other Cricket Island (the Electron version) first. It uses the same shortcuts, Ctrl+Alt+P and Ctrl+Alt+I.

GitHub already checks on a clean Windows PC that setup, update and removal work, that the island opens at the top without taking the keyboard, and that the card, the menu, Ctrl+Alt+I and a second start work. What is left needs eyes, or your own PC.

## The setup file

- [ ] Windows lets you open **Cricket-Island-Rust-Setup.exe** (More info > Run anyway).
- [ ] The red ball appears in the tray. If not, look behind the small arrow next to the clock.
- [ ] **Start with Windows** in the menu works after you sign in again.

## The island on Windows

- [ ] Choose **Play demo**. The island grows, shrinks and changes smoothly, without flicker or jumps.
- [ ] Text is sharp, also if your screen uses 125% or 150% scaling.
- [ ] You can still read the island well over a busy window, a white page and a dark one. The glass blurs what is behind it, like the Electron version.
- [ ] Clicks just beside the island reach the window behind it. (The soft shadow, about half a centimetre around it, may still catch a click.)
- [ ] The right click on the island and on the red ball in the tray both open the menu, and a click elsewhere closes it.
- [ ] Ctrl+Alt+P pauses and Ctrl+Alt+I hides, also while you are in another app.
- [ ] The island never takes the keyboard away from the app you are typing in.
- [ ] After the PC was asleep, the score is right again within a few seconds.
- [ ] If you use two screens, or change the scaling or the main screen, the island goes to the right place.
- [ ] Follow a real match for a few overs, next to the Electron version: same score, same moments.

## Linux and macOS, if you have one

GitHub checks that the island opens at the top in the middle on both, and on Linux also the card, hiding and quitting, and that the AppImage opens.

- [ ] Linux (GNOME or KDE): the red ball in the tray, its menu, and the shortcuts work. Under Wayland the shortcuts may only work in some apps.
- [ ] Linux: the AppImage opens with a double click after you allow it to run, and **Start when I log in** still works after the next sign-in.
- [ ] Mac: the island sits below the menu bar and the notch, with clear corners, and there is no Dock icon.
- [ ] Mac: the ball in the menu bar opens the menu. Control+Option+P and Control+Option+I work.
