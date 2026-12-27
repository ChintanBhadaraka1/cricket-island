# Contributing

Thanks for helping. Small, focused changes are the easiest to review. For anything big, open an issue first so we can agree on it before you spend time.

## The rules

- `main` is protected. Every change goes through a pull request; nobody pushes to it directly, and it can't be deleted or have its history rewritten.
- A pull request can be merged when both checks (**test** and **setup**) pass, the maintainer has approved it and all review comments are resolved.
- If you push new commits after an approval, it needs approving again.
- Pull requests are squashed into one commit, so give yours a clear title.

## Run it from source

You need Windows 10 or 11 and [Node.js](https://nodejs.org) 22.12 or newer.

1. Fork this repository on GitHub, then clone your fork:

   ```
   git clone https://github.com/YOUR-NAME/cricket-island.git
   cd cricket-island
   npm ci
   ```

2. Make a branch: `git switch -c my-change`
3. Start a test copy: `npm run dev`

   It keeps its settings in `.dev-profile` and adds no shortcuts, so it doesn't touch an installed copy. Choose **Play demo** to see every animation without a live match.

4. Run the tests: `npm test`
5. Commit, push your branch and open a pull request.

`npm start` runs the app as an everyday copy: it adds desktop and Start menu icons that point to this folder and starts it with Windows.

## Where things are

| File | What it does |
|---|---|
| `src/api.js` | Chooses the score source, switches when one fails, counts calls |
| `src/espn.js`, `src/sportscore.js` | One file per source |
| `src/engine.js` | Reads the score and detects fours, sixes, wickets and so on |
| `src/ui.js`, `src/style.css` | The island, glass and animations |
| `src/main.js` | Window, tray, polling, shortcuts |
| `src/demo.js` | The made-up match behind **Play demo** |
| `build/installer.nsh` | Extra clean-up steps for the setup file and the uninstaller |
| `launcher/Launcher.cs` | Optional `Cricket Island.exe` that starts a source copy without a console window. Build it with `npm run launcher` |
| `test/` | Tests for events, switching and limits, and `setup.ps1`, which checks the setup file on a clean PC |
| `docs/` | The website and pictures |

To add a score source, make a file that exports `list` and `match` like the two above, and add it to `P` in `src/api.js`.

## Please keep

- **Free, with no keys.** Everyone should be able to install and use it.
- **Fair to the score providers.** Don't make it ask more often without a good reason, don't get around blocks or limits, and don't use sites whose rules forbid it.
- **Private.** No tracking, and nothing from the person's screen leaves the PC.
- **The "Powered by SportScore" link.** Their free use requires it when their data is shown.
- **Network text as text.** Never put text from a score source into the page as HTML.

## Security problems

Please don't open a public issue. Use **Security > Report a vulnerability** on GitHub, which only the maintainer can see.

## Releases (maintainer)

1. In a pull request, raise the version with `npm version 1.2.0 --no-git-tag-version`, then merge it.
2. Tag the merged commit and push the tag:

   ```
   git switch main
   git pull
   git tag v1.2.0
   git push origin v1.2.0
   ```

GitHub then runs the tests, builds the setup file, installs and removes it on a clean Windows machine, and publishes the release. To only build the file on your PC, run `npm run dist`; it appears in `dist`.
