# Cricket Island for Android

The same island as on a computer: `rust/src` with its interface in `rust/ui`, built as a library. This folder only adds what Android needs.

| File | What it does |
|---|---|
| `rust/` | Builds `rust/src/phone.rs` as a library. The Android side of the window is `rust/src/platform/android.rs` |
| `app/java/.../Core.java` | The line between Java and Rust, and HTTPS |
| `app/java/.../IslandService.java` | The floating window and the notification |
| `app/java/.../IslandView.java` | Shows the frames and passes touches on |
| `app/java/.../StartActivity.java` | Asks for the permission and starts the island |
| `build.sh` | Builds the APK with the Android SDK and NDK, without Gradle |
| `small-data.py` | Leaves out dictionaries that scores don't need, which halves the app |
| `test/pc.sh` | Tries the library on a PC, with a made-up phone |
| `test/emulator.sh` | Tries the APK on an emulator |

Tap the island for the scorecard, tap beside it to close it, and hold it for the menu.

## What is different on a phone

- The island sits just below the status bar. Android gives touches in the status bar only to itself.
- The glass is almost solid. An app can't see what is behind its own floating window.
- Some apps hide floating windows, for example for payments. It doesn't show on the lock screen; the notification does.
- While the screen is off, the island does nothing at all. Then it fetches the score again.
- Released versions are always signed with the same key. Test builds get a throw-away key, so remove one before you install another version.
