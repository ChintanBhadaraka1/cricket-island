'use strict';
const $ = id => document.getElementById(id);
const root = $('island');
const S = { source: '', backup: false, last: '', bump: false, newBall: '', snap: null, at: 0, hover: false, picking: true, paused: false, offline: false, limit: 0, busy: false, msg: '', queue: [], playing: null };

// Small element builder. Everything from the network goes in as text, never as HTML.
function el(tag, cls, ...kids) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  for (const k of kids) if (k !== null && k !== undefined && k !== false) n.append(k);
  return n;
}
const btn = (label, type, data, cls = '') => { const b = el('button', cls, label); 
  b.onpointerdown = e => {
    if (e.button !== 0 || b.dataset.used) return;
    b.dataset.used = '1'; setTimeout(() => delete b.dataset.used, 250);
    if (type === 'refresh') {
      S.busy = true; S.msg = 'Checking…'; setTimeout(redraw);
      clearTimeout(S.watch); S.watch = setTimeout(() => { if (S.busy) { S.busy = false; S.msg = 'No answer yet. Still trying'; redraw(); } }, 20000); // never leave the button stuck
    }
    island.send(type, data);
  };
  return b;
};
const oversText = b => `${Math.floor(b / 6)}.${b % 6}`;
const clock = t => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
const dayClock = t => (new Date(t).toDateString() === new Date().toDateString() ? 'Today ' : new Date(t).toLocaleDateString([], { weekday: 'short', day: 'numeric', month: 'short' }) + ' ') + clock(t);

function layout() {
  const view = S.picking ? 'picker' : S.playing ? 'event' : S.hover ? 'card' : 'pill';
  root.dataset.view = view;
  const v = $(view);
  root.style.width = v.offsetWidth + 'px';
  root.style.height = v.offsetHeight + 'px';
}
// The main process needs to know where the island is, or clicks fall through it.
const sendRect = () => { const r = root.getBoundingClientRect(); island.send('rect', { x: r.x, y: r.y, width: r.width, height: r.height }); };
new ResizeObserver(sendRect).observe(root);
// Linux: the page reports the pointer (on Windows the main process follows it). When the island grows, Linux can repeat
// the last place it saw the pointer although it is long gone, so only a new place counts.
if (navigator.userAgent.includes('Linux')) {
  let last = '';
  root.addEventListener('pointermove', e => { const at = e.screenX + ',' + e.screenY; if (at !== last) { last = at; island.send('hover', true); } });
  root.addEventListener('pointerleave', () => island.send('hover', false));
}
root.addEventListener('transitionend', e => { if (e.target === root) sendRect(); });
root.addEventListener('animationend', e => { if (e.target === root) { root.classList.remove('hello'); sendRect(); } });

// ---- Pieces built from the ball-by-ball data. Every value placed in SVG markup is a number or a fixed word.
function svg(cls, box, inner) { const d = document.createElement('div'); d.innerHTML = `<svg class="${cls}" viewBox="${box}" aria-hidden="true">${inner}</svg>`; return d.firstChild; }
const KINDS = ['wicket', 'six', 'four', 'extra', 'run'];
const kindOf = b => (b.kind === 'dot' ? 'zero' : KINDS.includes(b.kind) ? b.kind : 'run'); // .dot is the live light
const thisOver = s => { const o = s.recent.at(-1); return o ? s.recent.filter(b => b.over === o.over) : []; };
const chip = (b, fresh) => el('span', `ball ${kindOf(b)}${fresh ? ' fresh' : ''}`, b.label);

// The over as a ring: six arcs, one per legal ball, coloured by what happened.
function overRing(s, cur) {
  const off = S.offline || S.limit, live = s.status === 'live' && !s.pause;
  const legal = thisOver(s).filter(b => b.legal), n = Math.min(6, legal.length || cur.balls % 6);
  const arcs = Array.from({ length: 6 }, (_, i) => `<path class="arc ${i < n ? (legal[i] ? kindOf(legal[i]) : 'run') : 'empty'}" d="M12 2.6A9.4 9.4 0 0 1 20.14 7.3" transform="rotate(${i * 60 + 7} 12 12)"/>`).join('');
  return svg('over-ring', '0 0 24 24', `${arcs}<circle class="core${off ? ' off' : live ? '' : ' idle'}" cx="12" cy="12" r="3.4"/>`);
}
// Runs per over, with a dot for each wicket. In a chase the first innings stands behind it.
function skyline(s, cur) {
  const prev = s.innings.length === 2 ? s.innings[0].overs : [], max = s.limit ? Math.ceil(s.limit / 6) : 0;
  const cols = max && max <= 50 ? max : 30, from = max ? 0 : Math.max(0, cur.overs.length - cols);
  const now = cur.overs.slice(from), top = Math.max(12, ...now.map(o => o.runs), ...prev.map(o => o.runs)), w = 328 / cols;
  const bar = (o, i, cls) => { const h = Math.max(1.5, Number(o.runs) / top * 26); return `<rect class="${cls}" x="${(i * w + w * .14).toFixed(1)}" y="${(36 - h).toFixed(1)}" width="${(w * .72).toFixed(1)}" height="${h.toFixed(1)}" rx="${Math.min(2, w * .3).toFixed(1)}"/>` + (cls === 'bar' ? Array.from({ length: Math.min(3, Number(o.wickets) || 0) }, (_, k) => `<circle class="fall" cx="${(i * w + w / 2).toFixed(1)}" cy="${(36 - h - 4 - k * 5).toFixed(1)}" r="2"/>`).join('') : ''); };
  return svg('skyline', '0 0 328 37', prev.map((o, i) => bar(o, i, 'ghost')).join('') + now.map((o, i) => bar(o, i, 'bar')).join(''));
}
const needText = c => (!c.need ? 'Target reached' : c.ballsLeft === null ? `Need ${c.need} more` : `Need ${c.need} off ${c.ballsLeft} balls`);

function drawPill() {
  const p = $('pill'), s = S.snap;
  if (!s) return p.replaceChildren(el('span', 'dot idle'), S.limit ? 'Limit reached' : S.offline ? 'Offline' : 'Connecting…');
  const cur = s.innings.at(-1), off = S.offline || S.limit;
  const mark = S.paused ? el('span', 'bars', el('i'), el('i')) : cur && s.status !== 'finished' ? overRing(s, cur) : el('span', 'dot' + (off ? ' off' : s.status === 'live' ? '' : ' idle'));
  if (!cur) return p.replaceChildren(mark, `${s.home.code} v ${s.away.code}`, el('span', 'overs', s.status === 'upcoming' ? dayClock(s.time) : s.statusText));
  const ball = s.status === 'live' && !s.pause && s.recent.at(-1), c = s.chase;
  const tail = s.status === 'finished' ? 'Final' : s.pause || oversText(cur.balls);
  p.replaceChildren(mark, s[cur.side].code, el('span', 'score' + (S.bump ? ' roll' : ''), `${cur.runs}/${cur.wickets}`), el('span', 'overs', tail),
    ...[c && c.need && c.ballsLeft !== null && el('span', 'chase', `${c.need} off ${c.ballsLeft}`), ball && chip(ball, S.newBall === ball.id)].filter(Boolean));
}

const ageText = () => { const a = Math.max(0, Math.round((Date.now() - S.at) / 1000)); return a < 60 ? `${a}s ago` : `${Math.round(a / 60)} min ago`; };
const credit = src => (src === 'espn' ? btn('Scores from ESPN', 'credit', 'espn', 'credit') : btn('Powered by SportScore', 'credit', 'sportscore', 'credit'));
const status = () => (S.paused ? 'Paused' : S.limit ? 'Limit reached' : S.offline ? 'Reconnecting' : ageText());
const limitBox = until => el('div', 'warn', el('b', '', 'Free limit reached'), `Scores resume by themselves at ${clock(until)}.`);
function drawCard() {
  const c = $('card'), s = S.snap, out = [];
  if (S.limit) out.push(limitBox(S.limit));
  if (!s) { if (!S.limit) out.push(el('p', 'note', S.offline ? 'Can’t reach the score service. Trying again…' : 'Connecting…')); }
  else {
    const cur = s.innings.at(-1), side = cur && cur.side;
    out.push(el('div', 'top', el('span', '', s.competition), el('span', '', status())));
    const row = t => {
      const inn = s.innings.filter(i => i.side === t.side), last = inn.at(-1);
      const head = last ? inn.map(i => `${i.runs}/${i.wickets}`).join(' & ') : '';
      const d = el('div', 'team' + (t.side === side ? ' on' : ''), el('span', 'nm', t.name), last && el('small', '', `${oversText(last.balls)} ov`), head);
      d.style.setProperty('--c', t.color);
      return d;
    };
    const order = side === 'away' ? [s.away, s.home] : [s.home, s.away];
    out.push(el('div', 'teams', ...order.map(row)));
    if (s.status === 'finished') out.push(el('p', 'need', s.result || 'Match finished'));
    else if (s.status === 'upcoming') out.push(el('p', 'need', 'Starts ' + dayClock(s.time)));
    else if (s.chase) {
      const p = el('div', 'track', el('i')); p.firstChild.style.width = Math.min(100, (1 - s.chase.need / s.chase.target) * 100) + '%';
      out.push(el('p', 'need', needText(s.chase)), p);
    } else if (s.pause || s.note) out.push(el('p', 'need soft', [s.pause, s.note].filter(Boolean).join(' · ')));
    if (cur && s.status !== 'finished') {
      const over = thisOver(s), made = over.reduce((t, b) => t + b.runs, 0);
      if (over.length) out.push(el('div', 'strip', el('span', 'lbl', over.at(-1).done ? 'Last over' : 'This over'), ...over.slice(-9).map(b => chip(b, S.newBall === b.id)), el('span', 'sum', `${made} run${made === 1 ? '' : 's'}`)));
      const tr = (cls, ...cells) => el('tr', cls, ...cells.map((x, i) => el('td', i === 1 ? 'b' : '', x instanceof Node ? x : String(x))));
      const th = (...h) => el('tr', '', ...h.map(x => el('th', '', x)));
      const t = el('table'), named = b => (b.on === 'striker' ? el('span', '', b.name, el('b', 'strike', ' *')) : b.name);
      if (s.batters && s.batters.length) t.append(th('Batting', 'R', 'B', '4s', '6s'), ...s.batters.map(b => tr('', named(b), b.runs, b.balls, b.fours, b.sixes)));
      if (s.bowler) t.append(th('Bowling', 'W', 'R', 'Ov', 'Econ'), tr('bowl', s.bowler.name, s.bowler.wickets, s.bowler.runs, s.bowler.overs, s.bowler.econ));
      if (t.children.length) out.push(t);
      const facts = [];
      if (cur.balls) facts.push(`Run rate ${(cur.runs / cur.balls * 6).toFixed(2)}`);
      if (s.chase && s.chase.need && s.chase.ballsLeft) facts.push(`Required ${(s.chase.need / s.chase.ballsLeft * 6).toFixed(2)}`);
      else if (!s.chase && s.limit && cur.balls >= 30) facts.push(`Projected ${Math.round(cur.runs / cur.balls * s.limit)}`);
      if (cur.extras) facts.push(`Extras ${cur.extras}`);
      if (facts.length) out.push(el('p', 'note', facts.join('  ·  ')));
      if (s.lastOut) out.push(el('p', 'note', 'Last out: ' + s.lastOut));
      if (!cur.batting.length) out.push(el('p', 'note', 'Player details aren’t available for this match.'));
    }
    if (cur && cur.overs.length > 1) out.push(skyline(s, cur));
  }
  out.push(el('div', 'acts', btn(S.busy ? '…' : 'Refresh', 'refresh', null, 'main'), btn(S.paused ? 'Resume' : 'Pause', 'pause'), btn('Matches', 'picker'), btn('Hide', 'hide')),
    el('div', 'end', el('span', '', S.msg), s && S.source ? credit(S.source) : null));
  c.replaceChildren(...out);
}

function drawPicker(m) {
  const old = $('picker').querySelector('.list'), keep = old && m.matches ? old.scrollTop : 0;
  const list = el('div', 'list'), all = m.matches || [];
  if (m.limit) list.append(limitBox(m.limit));
  else if (m.error) list.append(el('p', 'note', m.error));
  else if (!all.length) list.append(el('p', 'note', m.loading ? 'Finding matches…' : 'No live or upcoming matches right now.'));
  const playing = x => x.live && x.statusText !== 'Stumps';
  for (const [title, group] of [['Live now', all.filter(playing)], ['Stumps', all.filter(x => x.live && !playing(x))], ['Coming up', all.filter(x => !x.live)]]) {
    if (!group.length) continue;
    list.append(el('h2', '', title));
    for (const x of group) {
      const [a, b] = x.teams, r = btn('', 'pick', x.key, 'm');
      const side = t => { const d = el('span', 'side', t.code, x.live && t.score && t.score !== '0/0' && t.score !== '-' && el('b', '', t.score)); d.style.setProperty('--c', t.color); return d; };
      r.append(el('span', 'r', side(a), side(b), el('span', 's', x.live ? el('span', 'dot' + (playing(x) ? '' : ' idle')) : dayClock(x.time))),
        el('span', 'c', `${a.name} v ${b.name} · ${x.competition}`));
      list.append(r);
    }
  }
  $('picker').replaceChildren(el('h1', '', 'Which match do you want to follow?'), list,
    el('div', 'foot', btn(m.loading ? 'Updating…' : 'Refresh', 'picker', null, 'go'), btn('Play demo', 'demo', null, 'go'), btn('Quit', 'quit', null, 'go')),
    el('div', 'end', el('span'), m.credit && credit('sportscore')));
  list.scrollTop = keep;
}

// ---- Event scenes: fixed drawings, with no network text in them ----
const BALL = '<g class="spin o"><circle r="6.5" fill="#d8323c"/><circle cx="-2" cy="-2.4" r="2" fill="#fff" opacity=".35"/><path d="M-3.4 -5Q1.4 0 -3.4 5" stroke="#fff" stroke-width="1.1" fill="none" stroke-dasharray="1.7 1.2"/></g>';
const BAT = '<g transform="translate(20 28)"><g class="bat"><rect x="-2" width="4" height="13" rx="2" fill="#3a4a78"/><path d="M-4.5 12H4.5V34Q4.5 38 0 38T-4.5 34Z" fill="#e8c085"/><path d="M0 14V35" stroke="#c79a5b" stroke-width="1.4"/></g></g>';
const confetti = (cx, cy) => Array.from({ length: 22 }, (_, i) => {
  const a = i * 2.4, d = 30 + (i * 11) % 34;
  return `<rect class="conf" x="${cx}" y="${cy}" width="4" height="6.5" rx="1.2" fill="${['#ffd45e', '#ff6b6b', '#5cc8ff', '#6fe39a'][i % 4]}" style="--x:${(Math.cos(a) * d).toFixed(0)}px;--y:${(Math.sin(a) * d * .75).toFixed(0)}px"/>`;
}).join('');
const ring = (x, y) => `<circle class="ring" cx="${x}" cy="${y}" r="26" fill="none" stroke="var(--ev)" stroke-width="3"/>`;
const SCENES = {
  six: () => `<path class="trail" pathLength="1" d="M24 58C40 0 78 -12 122 10" stroke="var(--ev)" stroke-width="2.5" stroke-linecap="round" fill="none"/>${BAT}<g class="six-ball">${BALL}</g>${ring(78, 52)}${confetti(76, 48)}<text class="num" x="78" y="70" font-size="50">6</text>`,
  four: () => `<path d="M4 76H112" stroke="currentColor" opacity=".35" stroke-width="2" stroke-linecap="round"/><path class="rope" d="M116 46Q122 61 116 77" stroke="currentColor" stroke-width="4" fill="none" stroke-linecap="round"/>${BAT}<g transform="translate(28 68)"><g class="four-ball">${BALL}</g></g>${ring(76, 34)}<text class="num" x="76" y="53" font-size="50">4</text>`,
  wicket: () => `<path d="M14 78H112" stroke="currentColor" opacity=".35" stroke-width="2" stroke-linecap="round"/><g fill="#eac98d"><rect class="st1" x="48" y="26" width="6" height="52" rx="2.5"/><rect class="st2" x="61" y="26" width="6" height="52" rx="2.5"/><rect class="st3" x="74" y="26" width="6" height="52" rx="2.5"/></g><g fill="var(--ev)"><rect class="o bl" x="49" y="21" width="15" height="4.5" rx="2.2"/><rect class="o br" x="64" y="21" width="15" height="4.5" rx="2.2"/></g><g transform="translate(46 50)"><g class="in-ball">${BALL}</g></g>`,
  over: () => Array.from({ length: 6 }, (_, i) => `<g transform="translate(${14 + i * 20} 42)"><g class="od" style="animation-delay:${.15 + i * .12}s"><circle r="7.5" fill="#d8323c"/><path d="M-3.6 -5.6Q1.6 0 -3.6 5.6" stroke="#fff" stroke-width="1.2" fill="none" stroke-dasharray="1.8 1.3"/></g></g>`).join(''),
  milestone: e => `${ring(64, 42)}${confetti(62, 38)}<text class="num" x="64" y="60" font-size="${e.mark > 99 ? 46 : 54}">${Number(e.mark)}</text>`,
  innings: () => '<g fill="none" stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"><path class="trail" pathLength="1" d="M34 30H94L82 18M94 30L82 42"/><path class="trail" pathLength="1" d="M94 58H34L46 46M34 58L46 70"/></g>',
  result: () => `${confetti(62, 38)}<path class="num" d="M46 16H82V36Q82 52 64 54Q46 52 46 36ZM60 53H68V62H78V68H50V62H60ZM46 21H36Q36 38 47 41M82 21H92Q92 38 81 41" fill="var(--ev)"/>`
};
const times = n => (n > 1 ? ` ×${n}` : '');
const TEXT = {
  six: e => ['SIX!' + times(e.count), e.player, `${e.detail}  ·  ${e.score}`, 'var(--gold)'],
  four: e => ['FOUR!' + times(e.count), e.player, `${e.detail}  ·  ${e.score}`, 'var(--green)'],
  wicket: e => ['WICKET!', e.player ? `${e.player} ${e.detail}` : e.score, e.how || e.score, 'var(--red)'],
  over: e => [`Over ${e.number} done`, e.score, [e.bowler, e.runs !== null && `${e.runs} run${e.runs === 1 ? '' : 's'}`].filter(Boolean).join('  ·  '), 'var(--ink)'],
  milestone: e => [`${e.mark} up!`, e.player, `${e.detail}  ·  ${e.score}`, 'var(--gold)'],
  innings: e => ['Innings over', e.score, e.target ? `${e.team} need ${e.target} to win` : `${e.team} to bat`, 'var(--ink)'],
  result: e => ['Match over', e.text, '', 'var(--gold)']
};
const HOLD = { six: 4600, four: 4200, wicket: 5400, over: 4000, milestone: 4800, innings: 6000, result: 9000 };

let eventTimer;
function playNext() {
  clearTimeout(eventTimer);
  root.classList.remove('shake');
  // Don't cover the card while someone is reading it: events wait until the pointer leaves.
  const e = S.playing = S.paused || S.picking || S.hover ? null : S.queue.shift() || null;
  if (e) {
    const [big, who, how, color] = TEXT[e.type](e);
    const art = el('div'); art.innerHTML = `<svg viewBox="0 0 120 78" aria-hidden="true">${SCENES[e.type](e)}</svg>`;
    const b = el('div', 'big pop', big); $('event').style.setProperty('--ev', color);
    $('event').replaceChildren(art.firstChild, el('div', 't', b, el('div', 'who', who), how && el('div', 'how', how)));
    if (e.type === 'wicket') { void root.offsetWidth; root.classList.add('shake'); }
    eventTimer = setTimeout(playNext, HOLD[e.type]);
  }
  layout();
}
const clearEvents = () => { S.queue = []; S.playing = null; clearTimeout(eventTimer); root.classList.remove('shake'); };
const redraw = () => { drawPill(); drawCard(); layout(); };

const on = {
  position: m => { document.body.dataset.v = m.v; document.body.dataset.h = m.h; requestAnimationFrame(sendRect); }, // moving doesn't resize the island, so report it here
  hello: () => { root.classList.remove('hello'); void root.offsetWidth; root.classList.add('hello'); },
  hover: m => { S.hover = m.on; if (!m.on) S.msg = ''; redraw(); frameRate(); if (!m.on && !S.playing && S.queue.length) setTimeout(() => { if (!S.playing) playNext(); }, 500); },
  theme: m => { document.documentElement.classList.toggle('light', !m.dark); if (/^#[0-9a-f]{6}$/i.test(m.accent)) document.documentElement.style.setProperty('--accent', m.accent); },
  glass: m => startGlass(m),
  limit: m => { S.limit = m.until; S.busy = false; S.msg = ''; redraw(); },
  refreshed: m => {
    S.busy = false;
    S.msg = m.fresh ? 'Updated just now' : m.source === 'sportscore' ? `No change. Next update in ${m.next}s` : `No new ball at ${new Date().toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', second: '2-digit' })}`;
    redraw();
  },
  picker: m => { clearEvents(); S.picking = true; S.snap = null; S.last = S.ball = ''; S.offline = false; S.limit = 0; S.busy = false; drawPicker(m); layout(); },
  connecting: () => { clearEvents(); S.picking = false; S.snap = null; S.last = S.ball = ''; S.offline = false; S.limit = 0; redraw(); },
  offline: () => { S.offline = true; S.limit = 0; S.busy = false; S.msg = ''; redraw(); },
  paused: m => { S.paused = m.on; S.busy = false; S.msg = ''; if (m.on) clearEvents(); redraw(); },
  score: m => {
    if (S.paused) return;
    S.picking = false; S.offline = false; S.limit = 0; S.busy = false; S.snap = m.snap; S.at = m.at; S.source = m.source; S.backup = m.backup;
    const cur = m.snap.innings.at(-1), ball = m.snap.recent.at(-1), now = cur ? `${cur.runs}/${cur.wickets}` : '';
    S.bump = !!S.last && S.last !== now; S.last = now;
    S.newBall = ball && S.ball && S.ball !== ball.id ? ball.id : ''; S.ball = ball ? ball.id : '';
    root.style.setProperty('--team', cur ? m.snap[cur.side].color : '#6f8fc9');
    S.queue.push(...m.events); S.queue = S.queue.slice(-5);
    redraw(); S.bump = false; S.newBall = '';
    if (!S.playing && S.queue.length) playNext();
  }
};
island.on(m => on[m.type] && on[m.type](m));

// ---- Glass: a live picture of the screen behind the island, kept small and heavily blurred ----
let stream = null, glassTurn = 0;
function stopGlass() { if (stream) stream.getTracks().forEach(t => { t.onended = null; t.stop(); }); stream = null; $('behind').srcObject = null; document.body.classList.remove('live-glass'); }
function frameRate() {
  const t = stream && stream.getVideoTracks()[0];
  if (t) t.applyConstraints({ frameRate: { max: S.hover || S.picking ? 20 : 8 } }).catch(() => {});
}
async function startGlass(m) {
  const turn = ++glassTurn;
  stopGlass();
  if (!m.id) return;
  // Line the picture up with the screen. Offsets are from the edge the island is attached to, so they hold while it grows.
  const { v, h } = document.body.dataset, g = $('glass'), vid = $('behind'), W = innerWidth, H = innerHeight;
  const ax = h === 'left' ? 12 : h === 'right' ? W - 12 : W / 2, ay = v === 'top' ? 8 : H - 8;
  const gx = h === 'left' ? -40 : h === 'right' ? -460 : -250, gy = v === 'top' ? -40 : -540; // #glass is 500 x 580
  g.style.left = `calc(${h === 'left' ? '0%' : h === 'right' ? '100%' : '50%'} + ${gx}px)`;
  g.style.top = `calc(${v === 'top' ? '0%' : '100%'} + ${gy}px)`;
  Object.assign(vid.style, { width: m.width + 'px', height: m.height + 'px', left: -(m.x + ax + gx) + 'px', top: -(m.y + ay + gy) + 'px' });
  try {
    const s = await navigator.mediaDevices.getUserMedia({ audio: false, video: { mandatory: { chromeMediaSource: 'desktop', chromeMediaSourceId: m.id, maxWidth: 960, maxHeight: Math.round(960 * m.height / m.width), maxFrameRate: 20 } } });
    if (turn !== glassTurn) return s.getTracks().forEach(t => t.stop());
    stream = s; vid.srcObject = s;
    s.getVideoTracks()[0].onended = () => { stopGlass(); island.send('glass-lost'); };
    await vid.play();
    if (turn === glassTurn) { document.body.classList.add('live-glass'); frameRate(); }
  } catch (e) { console.warn('Live glass unavailable:', e.message); if (turn === glassTurn) stopGlass(); } // the solid frosted look takes over
}

setInterval(() => { const t = S.hover && !S.picking && S.snap && $('card').querySelector('.top span:last-child'); if (t) t.textContent = status(); }, 1000);
drawPicker({ loading: true }); layout();
