# Contributing

Thanks for helping. Small, focused changes are the easiest to review. For anything big, open an issue first so we can agree on it before you spend time.

## The rules

- `main` is protected. Every change goes through a pull request; nobody pushes to it directly, and it can't be deleted or have its history rewritten.
- A pull request can be merged when the checks **test** and **setup** pass, the maintainer has approved it and all review comments are resolved. The checks that start with **app** build and try the real files; please get them green too.
- If you push new commits after an approval, it needs approving again.
- Pull requests are squashed into one commit, so give yours a clear title.

## Run it from source

The app is in `rust/`. You need [Rust](https://rustup.rs) 1.95 or newer; on Linux also `libfontconfig1-dev` (Debian and Ubuntu) or `fontconfig-devel` (Fedora).

1. Fork this repository on GitHub, then clone your fork:

   ```
   git clone https://github.com/YOUR-NAME/cricket-island.git
   cd cricket-island/rust
   ```

2. Make a branch: `git switch -c my-change`
3. Start it: `cargo run -- --demo`. Set the variable `ISLAND_PROFILE` to an empty folder to keep it apart from an installed copy.
4. Check it: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`
5. Look at a view without opening a window: `cargo run -- --screenshot card.png --view card --backdrop --blur`
6. Commit, push your branch and open a pull request.

## Where things are

| Folder | What is in it |
|---|---|
| `rust/` | The app since version 2. [Its README](rust/README.md) says what each file does |
| `android/` | What Android needs around the same Rust code. [Its README](android/README.md) says more |
| `docs/` | The website and pictures |
| `build/icons/` | App icons |
| `src/`, `test/`, `build/`, `launcher/`, `package.json` | Version 1, made with Electron. It is kept for reference and gets no new features |

Each system needs its own window code, in `rust/src/platform/`. If you change it, try it on that system, or say in the pull request which one you couldn't try.

## Please keep

- **Free, with no keys.** Everyone should be able to install and use it.
- **Fair to the score providers.** Don't make it ask more often without a good reason, don't get around blocks or limits, and don't use sites whose rules forbid it.
- **Private.** No tracking, and nothing from the person's screen leaves the PC.
- **The "Powered by SportScore" link.** Their free use requires it when their data is shown.
- **Network text as text.** Never put text from a score source into the page as HTML.

## Security problems

Please don't open a public issue. Use **Security > Report a vulnerability** on GitHub, which only the maintainer can see.

## Releases (maintainer)

1. In a pull request, raise the version in `rust/Cargo.toml` and `android/rust/Cargo.toml`, run `cargo check` in `rust/` and `cargo update --workspace` in `android/rust/` so that both `Cargo.lock` files follow, then merge it.
2. On GitHub, open **Actions > Release**, choose **Run workflow** and run it on `main`.

GitHub then runs the tests, builds the files for Windows, Android, Linux and macOS, tries them on clean machines, and publishes the release with its tag. If GitHub had no free Mac, choose **Re-run failed jobs** later; that adds the file for Macs.

The Android app is signed with the secret `ANDROID_KEY` (**Settings > Secrets and variables > Actions**): the password, a colon, and the PKCS12 file as base64. Keep a copy somewhere safe. Android only installs an update that has the same key.
