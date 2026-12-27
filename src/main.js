'use strict';
const { app, BrowserWindow, Tray, Menu, ipcMain, screen, shell, nativeImage, globalShortcut, nativeTheme, systemPreferences, desktopCapturer, powerMonitor } = require('electron');
const path = require('path'), fs = require('fs'), os = require('os');
const { normalize, Tracker } = require('./engine');
const api = require('./api');
const { demoMatch } = require('./demo');

const APP_ID = 'local.cricket.island'; // the same as build.appId in package.json
const LINUX = process.platform === 'linux', WAYLAND = LINUX && !!process.env.WAYLAND_DISPLAY, GNOME = LINUX && /gnome/i.test(process.env.XDG_CURRENT_DESKTOP);
const PROFILE = process.env.ISLAND_PROFILE || (process.argv.includes('--dev') ? path.join(app.getAppPath(), '.dev-profile') : ''); // for testing: separate settings, no shortcuts
const WIN = { width: 420, height: 520 };
const SOURCES = { auto: 'Automatic (fastest first)', espn: 'ESPN only', sportscore: 'SportScore only' };
const POSITIONS = { 'top-center': 'Top centre', 'top-left': 'Top left', 'top-right': 'Top right', 'bottom-left': 'Bottom left', 'bottom-right': 'Bottom right' };

let win, tray, timer, demoTimer;
let chosen = null, paused = false, hidden = false, session = 0;
let rect = { x: 0, y: 0, width: 0, height: 0 }, hovering = false;
let dirty = false;
const tracker = new Tracker();

const cfgFile = () => path.join(app.getPath('userData'), 'island.json');
let cfg = { position: 'top-center', theme: 'system', glass: true, source: 'auto' };
const loadCfg = () => { try { cfg = { ...cfg, ...JSON.parse(fs.readFileSync(cfgFile(), 'utf8')) }; } catch { /* first run */ } if (!POSITIONS[cfg.position]) cfg.position = 'top-center'; if (!SOURCES[cfg.source]) cfg.source = 'auto'; };
const saveCfg = () => { try { fs.writeFileSync(cfgFile(), JSON.stringify(cfg)); } catch (e) { console.error(e.message); } };
const send = m => { if (win && !win.isDestroyed()) win.webContents.send('msg', m); };

function place() {
  const { workArea: a } = screen.getPrimaryDisplay();
  const [v, h] = cfg.position.split('-');
  win.setBounds({
    ...WIN,
    x: Math.round(h === 'left' ? a.x : h === 'right' ? a.x + a.width - WIN.width : a.x + (a.width - WIN.width) / 2),
    y: Math.round(v === 'top' ? a.y : a.y + a.height - WIN.height)
  });
  send({ type: 'position', v, h });
  applyGlass();
}

// The window is bigger than the island, so clicks outside the visible glass must reach the app behind it.
// Linux: cut the window to the island (plus room for its shadow). The page then reports the pointer itself, because
// under Wayland the pointer's position is unknown while it is over other apps. KDE doesn't even say that the pointer
// has left: the page only notices it in the strip around the card. So that strip is wider while the card is open, and
// the card also closes after 8 seconds without movement.
function cutToIsland() {
  const pad = hovering ? 40 : 14, x = Math.max(0, Math.floor(rect.x - pad)), y = Math.max(0, Math.floor(rect.y - pad));
  win.setShape([{ x, y, width: Math.min(WIN.width, Math.ceil(rect.x + rect.width + pad)) - x, height: Math.min(WIN.height, Math.ceil(rect.y + rect.height + pad)) - y }]);
}
let stillTimer;
function setHover(on) {
  clearTimeout(stillTimer);
  if (on && WAYLAND && !GNOME) stillTimer = setTimeout(() => setHover(false), 8000);
  if (hovering !== on && !hidden) { hovering = on; cutToIsland(); send({ type: 'hover', on }); }
}
// Windows: follow the pointer and let clicks through whenever it is outside the island.
function watchMouse() {
  if (hidden || !win || win.isDestroyed()) return;
  const p = screen.getCursorScreenPoint(), b = win.getBounds(), pad = hovering ? 6 : 0;
  const x = p.x - b.x, y = p.y - b.y;
  const inside = x >= rect.x - pad && x <= rect.x + rect.width + pad && y >= rect.y - pad && y <= rect.y + rect.height + pad;
  if (inside === hovering) { if (inside) win.setIgnoreMouseEvents(false); return; }
  hovering = inside;
  win.setIgnoreMouseEvents(!inside);
  send({ type: 'hover', on: inside });
}

// ---- Glass: the renderer blurs a small, low-resolution live picture of what is behind the island.
// The picture stays in memory. The island is left out of screen capture so that it never sees itself.
// Linux can't leave a window out of screen capture, so the island uses its solid look there.
const canBlur = !LINUX && (process.platform !== 'win32' || Number(os.release().split('.')[2]) >= 19041);
let glassRun = 0;
async function applyGlass() {
  const run = ++glassRun, on = cfg.glass && canBlur && !hidden;
  win.setContentProtection(cfg.glass && canBlur);
  if (!on) return send({ type: 'glass', id: null });
  try {
    const d = screen.getPrimaryDisplay(), b = win.getBounds();
    const sources = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: 0, height: 0 } });
    if (run !== glassRun) return;
    const src = sources.find(s => s.display_id === String(d.id)) || (sources.length === 1 ? sources[0] : null);
    send({ type: 'glass', id: src ? src.id : null, x: b.x - d.bounds.x, y: b.y - d.bounds.y, width: d.bounds.width, height: d.bounds.height });
  } catch { send({ type: 'glass', id: null }); }
}
function sendTheme() {
  let accent = '';
  try { accent = '#' + systemPreferences.getAccentColor().slice(0, 6); } catch { /* not on this system */ }
  send({ type: 'theme', dark: nativeTheme.shouldUseDarkColors, accent });
}

function stop() { session++; clearTimeout(timer); clearInterval(demoTimer); }

function show(raw, { at = Date.now(), source = '', backup = false } = {}) {
  const snap = normalize(raw);
  const events = tracker.update(snap);
  send({ type: 'score', snap, events, at, source, backup });
  return snap;
}

// ---- Polling. Only one request chain runs at a time; api.js decides how soon to ask again.
let inflight = 0, asked = false, lastDone = 0, nextAt = 0, lastMark = '', creditUrl = '';
const following = () => chosen && !chosen.demo && !paused && !hidden;
function schedule(wait) { clearTimeout(timer); nextAt = Date.now() + wait; timer = setTimeout(() => poll(), wait); }

async function poll(manual) {
  if (manual) asked = true;
  if (!following() || inflight === session) return; // a running request also answers the button
  clearTimeout(timer);
  const mine = inflight = session;
  try {
    const r = await api.getMatch(chosen);
    if (mine !== session || !following()) return;
    const snap = show(r.match, { at: r.updated, source: r.source, backup: r.backup });
    const cur = snap.innings.at(-1), mark = JSON.stringify([r.source, snap.status, snap.innings.length, cur && [cur.runs, cur.wickets, cur.balls]]);
    const fresh = mark !== lastMark;
    lastMark = mark; lastDone = Date.now(); creditUrl = r.source === 'espn' ? snap.url : '';
    if (tray) tray.setToolTip('Cricket Island\n' + api.getUsage().map(u => `${u.label}: ${u.count} calls today`).join('\n'));
    if (snap.status === 'finished' && cfg.last) { cfg.last = null; dirty = true; }
    schedule(r.wait);
    if (asked) { asked = false; send({ type: 'refreshed', fresh, source: r.source, next: Math.ceil(r.wait / 1000) }); }
  } catch (e) {
    if (mine !== session || !following()) return;
    asked = false;
    if (e.limitUntil) { schedule(Math.min(2 ** 31 - 1, Math.max(5000, e.limitUntil - Date.now() + 1000))); send({ type: 'limit', until: e.limitUntil }); }
    else { schedule(8000); send({ type: 'offline', message: e.message }); }
  } finally { if (inflight === mine) inflight = 0; }
}
// Every press asks the score service. Only presses less than a second after an answer reuse that answer.
function refresh() {
  if (!chosen) return openPicker();
  if (hidden) toggleHidden();
  if (paused) return setPaused(false);
  if (chosen.demo || Date.now() - lastDone < 1000) return send({ type: 'refreshed', fresh: false, source: '', next: 0 });
  poll(true);
}
function follow(match) {
  stop(); setPaused(false, true); tracker.reset(); lastMark = ''; asked = false; lastDone = 0;
  chosen = match; send({ type: 'connecting' }); poll();
  cfg.last = { refs: match.refs, teams: match.teams, time: match.time, at: Date.now() }; dirty = true;
}
// After a restart, go straight back to the match that was being followed.
const lastMatch = () => { const m = cfg.last; return m && m.refs && Array.isArray(m.teams) && Date.now() - m.at < 12 * 3_600_000 ? { refs: m.refs, teams: m.teams, time: m.time } : null; };

async function openPicker() {
  stop(); chosen = null; tracker.reset(); setPaused(false, true);
  if (hidden) toggleHidden();
  const mine = session, credit = () => cfg.source !== 'espn', known = api.cachedMatches();
  send(known.length ? { type: 'picker', matches: known, loading: true, credit: credit() } : { type: 'picker', loading: true });
  try {
    const matches = await api.listMatches(part => { if (mine === session) send({ type: 'picker', matches: part, loading: true, credit: credit() }); });
    if (mine === session) send({ type: 'picker', matches, credit: credit() });
  } catch (e) {
    if (mine !== session) return;
    if (e.limitUntil) return send({ type: 'picker', limit: e.limitUntil });
    send({ type: 'picker', error: 'Can’t load matches yet. Trying again every 15 seconds.' });
    timer = setTimeout(openPicker, 15_000);
  }
}

function startDemo() {
  stop(); setPaused(false, true); tracker.reset(); chosen = { demo: true }; creditUrl = '';
  const g = demoMatch();
  const step = () => {
    if (paused) return;
    const { value, done } = g.next();
    if (done) return clearInterval(demoTimer);
    show(value);
  };
  step();
  demoTimer = setInterval(step, 5500);
}

function setPaused(on, quiet) {
  if (paused === on) return;
  paused = on;
  send({ type: 'paused', on });
  clearTimeout(timer);
  if (!on && !quiet && chosen && !chosen.demo) { tracker.reset(); poll(); } // start fresh: no replay of missed balls
  buildMenu();
}
function setSource(id) {
  cfg.source = id; saveCfg(); api.setMode(id); buildMenu();
  if (!chosen) openPicker(); else if (!chosen.demo) { tracker.reset(); poll(true); }
}
function toggleHidden() {
  hidden = !hidden;
  if (hidden) { win.hide(); hovering = false; if (!LINUX) win.setIgnoreMouseEvents(true); send({ type: 'hover', on: false }); } else win.showInactive();
  if (hidden) { if (chosen && !chosen.demo) clearTimeout(timer); } // nobody is looking, so save the calls
  else if (following()) { tracker.reset(); poll(); }
  applyGlass();
  buildMenu();
}

// "Cricket Island.exe" is a small launcher next to the code. Without it, shortcuts start Electron directly.
const direct = () => ({ path: process.execPath, args: [`"${app.getAppPath()}"`] });
const launcher = () => { const f = path.join(app.getAppPath(), 'Cricket Island.exe'); return !app.isPackaged && fs.existsSync(f) ? f : null; };
function loginArgs() { return app.isPackaged ? { path: process.execPath } : launcher() ? { path: launcher() } : direct(); }
// Start at login. Linux has no Electron call for this: it uses a small file in ~/.config/autostart.
const startupFile = () => path.join(app.getPath('appData'), 'autostart', 'cricket-island.desktop');
function startsAtLogin() { return LINUX ? fs.existsSync(startupFile()) : app.getLoginItemSettings(loginArgs()).openAtLogin; }
function setStartAtLogin(on) {
  if (!LINUX) return app.setLoginItemSettings({ ...loginArgs(), openAtLogin: on });
  const exe = process.env.APPIMAGE || process.execPath, quote = s => '"' + s.replace(/["`$\\]/g, '\\$&').replace(/\\/g, '\\\\').replace(/%/g, '%%') + '"';
  try {
    if (!on) return fs.rmSync(startupFile(), { force: true });
    fs.mkdirSync(path.dirname(startupFile()), { recursive: true });
    // TryExec: the desktop skips this file once the app has been removed
    fs.writeFileSync(startupFile(), ['[Desktop Entry]', 'Type=Application', 'Name=Cricket Island', `Exec=${[exe, ...(app.isPackaged ? [] : [app.getAppPath()])].map(quote).join(' ')}`, `TryExec=${exe}`, 'Icon=cricket-island', 'Terminal=false', ''].join('\n'));
  } catch (e) { console.error(e.message); }
}
let menu;
const keys = k => WAYLAND && GNOME ? undefined : k; // GNOME on Wayland doesn't pass shortcuts on from other apps, so don't list them there
// Linux: the same menu on the island itself, because some desktops have no tray. Under Wayland a click on another app
// doesn't reach the menu, and the pointer seems to stand still there, so close the menu after 8 still seconds.
function popMenu() {
  const open = menu; let last = '', still = 0;
  const watch = setInterval(() => { const p = screen.getCursorScreenPoint(), at = `${p.x},${p.y}`; still = at === last ? still + 1 : 0; last = at; if (still >= 8) open.closePopup(win); }, 1000);
  open.popup({ window: win, callback: () => clearInterval(watch) });
}
function buildMenu() {
  if (!win) return;
  menu = Menu.buildFromTemplate([
    { label: 'Choose match', click: openPicker },
    { label: paused ? 'Resume' : 'Pause', accelerator: keys('Ctrl+Alt+P'), click: () => setPaused(!paused) },
    { label: hidden ? 'Show island' : 'Hide island', accelerator: keys('Ctrl+Alt+I'), click: toggleHidden },
    { label: 'Score source', submenu: Object.entries(SOURCES).map(([id, label]) => ({ label, type: 'radio', checked: cfg.source === id, click: () => setSource(id) })) },
    { label: 'Position', submenu: Object.entries(POSITIONS).map(([id, label]) => ({ label, type: 'radio', checked: cfg.position === id, click: () => { cfg.position = id; saveCfg(); place(); } })) },
    { label: 'Theme', submenu: [['system', LINUX ? 'Same as the system' : 'Same as Windows'], ['dark', 'Dark'], ['light', 'Light']].map(([id, label]) => ({ label, type: 'radio', checked: cfg.theme === id, click: () => { cfg.theme = id; saveCfg(); nativeTheme.themeSource = id; sendTheme(); } })) },
    { label: 'Live glass blur (island stays out of screenshots)', type: 'checkbox', visible: !LINUX, checked: cfg.glass && canBlur, enabled: canBlur, click: i => { cfg.glass = i.checked; saveCfg(); applyGlass(); } },
    { label: 'Refresh now', click: refresh },
    { label: 'Play demo', click: startDemo },
    { type: 'separator' },
    { label: LINUX ? 'Start when I log in' : 'Start with Windows', type: 'checkbox', checked: startsAtLogin(), click: i => setStartAtLogin(i.checked) },
    { label: 'Scores from ESPN', click: () => shell.openExternal(api.sources.espn.home) },
    { label: 'Powered by SportScore', click: () => shell.openExternal(api.sources.sportscore.home) },
    { label: 'Quit', click: () => app.quit() }
  ]);
  if (tray) tray.setContextMenu(menu);
}
// First run: add shortcuts and start with Windows. For an installed copy, the setup file has already added the shortcuts.
function install() {
  const exe = launcher(), mark = exe || app.getAppPath();
  if (process.platform !== 'win32' || PROFILE) return;
  if (app.isPackaged) { // the uninstaller deletes this file, so installing again counts as a first run; an update keeps it
    const flag = path.join(app.getPath('userData'), 'installed');
    if (!fs.existsSync(flag)) { app.setLoginItemSettings({ ...loginArgs(), openAtLogin: true }); try { fs.writeFileSync(flag, ''); } catch (e) { console.error(e.message); } }
    return;
  }
  if (cfg.installed === mark) return;
  // When only the shortcut changes, keep the person's choice about starting with Windows.
  const autostart = !cfg.installed || app.getLoginItemSettings(direct()).openAtLogin;
  const link = { target: exe || process.execPath, args: exe ? '' : `"${app.getAppPath()}"`, cwd: app.getAppPath(), description: 'Live cricket score island', icon: exe || path.join(app.getAppPath(), 'icon.ico'), iconIndex: 0 };
  const dirs = [app.getPath('desktop'), path.join(app.getPath('appData'), 'Microsoft', 'Windows', 'Start Menu', 'Programs')];
  const ok = dirs.map(d => shell.writeShortcutLink(path.join(d, 'Cricket Island.lnk'), 'create', link)).some(Boolean);
  if (autostart) app.setLoginItemSettings({ ...loginArgs(), openAtLogin: true });
  if (ok) { cfg.installed = mark; saveCfg(); }
}
function trayIcon() {
  const s = 32, buf = Buffer.alloc(s * s * 4); // a red cricket ball, drawn here so no image file is needed
  for (let y = 0; y < s; y++) for (let x = 0; x < s; x++) {
    const d = Math.hypot(x - 15.5, y - 15.5), a = Math.max(0, Math.min(1, 14.5 - d));
    const seam = Math.abs(x - y) < 2;
    buf.set((seam ? [235, 240, 250] : [58, 48, 214]).map(c => c * a).concat(255 * a), (y * s + x) * 4);
  }
  return nativeImage.createFromBitmap(buf, { width: s, height: s });
}

if (app.isPackaged) app.setAppUserModelId(APP_ID); // also names the startup entry, which the uninstaller removes
if (PROFILE) app.setPath('userData', PROFILE);
// Wayland doesn't let an app place its own window or keep it on top, so on Linux the island runs through XWayland.
// Electron decides this before it reads this file, so start once more with the setting.
const restart = WAYLAND && process.env.DISPLAY && !process.argv.some(a => a.startsWith('--ozone-platform'));
if (restart) { require('child_process').spawn(process.env.APPIMAGE || process.execPath, [...process.argv.slice(1), '--ozone-platform=x11'], { detached: true, stdio: 'inherit' }).unref(); app.exit(0); }
else if (!app.requestSingleInstanceLock()) app.quit();
else {
  app.on('second-instance', () => { if (!win) return; if (hidden) toggleHidden(); win.moveTop(); send({ type: 'hello' }); }); // the icon was opened again: show where the island is
  app.whenReady().then(() => {
    loadCfg();
    api.initUsage(cfg.usage, u => { cfg.usage = u; dirty = true; }); api.setMode(cfg.source);
    setInterval(() => { if (dirty) { dirty = false; saveCfg(); } }, 30_000);
    nativeTheme.themeSource = ['dark', 'light'].includes(cfg.theme) ? cfg.theme : 'system';
    install();
    win = new BrowserWindow({
      ...WIN, show: false, frame: false, transparent: true, backgroundColor: '#00000000', hasShadow: false, resizable: false,
      movable: false, minimizable: false, maximizable: false, fullscreenable: false, skipTaskbar: true, focusable: false,
      alwaysOnTop: true, title: 'Cricket Island',
      webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, sandbox: true, backgroundThrottling: false }
    });
    win.setAlwaysOnTop(true, 'screen-saver');
    win.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true });
    if (!LINUX) win.setIgnoreMouseEvents(true);
    else win.webContents.on('context-menu', () => menu && popMenu());
    win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
    win.webContents.on('will-navigate', e => e.preventDefault());
    win.webContents.session.setPermissionRequestHandler((wc, permission, done) => done(permission === 'display-capture' && wc === win.webContents));
    win.loadFile(path.join(__dirname, 'index.html'));
    win.webContents.once('did-finish-load', () => { sendTheme(); win.showInactive(); place(); process.env.ISLAND_DEMO ? startDemo() : lastMatch() ? follow(lastMatch()) : openPicker(); });
    tray = new Tray(trayIcon()); tray.setToolTip('Cricket Island'); tray.on('click', toggleHidden); buildMenu();
    if (!LINUX) setInterval(watchMouse, 80);
    // Other always-on-top windows can cover the island, so claim the top spot again now and then.
    setInterval(() => { if (!hidden && !hovering) { win.setAlwaysOnTop(true, 'screen-saver'); win.moveTop(); } }, 3000);
    for (const e of ['display-metrics-changed', 'display-added', 'display-removed']) screen.on(e, place);
    nativeTheme.on('updated', sendTheme);
    if (process.platform === 'win32') systemPreferences.on('accent-color-changed', sendTheme);
    powerMonitor.on('resume', () => { applyGlass(); if (following()) { inflight = 0; tracker.reset(); poll(); } else if (!chosen) openPicker(); });
    powerMonitor.on('unlock-screen', applyGlass);
    globalShortcut.register('Control+Alt+P', () => setPaused(!paused));
    globalShortcut.register('Control+Alt+I', toggleHidden);
  });
  app.on('will-quit', () => { if (dirty) saveCfg(); globalShortcut.unregisterAll(); });
  app.on('window-all-closed', () => app.quit());
  ipcMain.on('ui', (_e, { type, data }) => {
    if (type === 'rect') { rect = data; if (LINUX) cutToIsland(); }
    else if (type === 'hover') { if (LINUX) setHover(!!data); }
    else if (type === 'pick') { const m = api.findMatch(String(data)); m ? follow(m) : openPicker(); }
    else if (type === 'demo') startDemo();
    else if (type === 'picker') { cfg.last = null; dirty = true; openPicker(); }
    else if (type === 'pause') setPaused(!paused);
    else if (type === 'refresh') refresh();
    else if (type === 'glass-lost') setTimeout(applyGlass, 3000);
    else if (type === 'hide') toggleHidden();
    else if (type === 'quit') app.quit();
    else if (type === 'credit') shell.openExternal(data === 'espn' ? creditUrl || api.sources.espn.home : api.sources.sportscore.home);
  });
}
