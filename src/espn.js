'use strict';
// Main source. ESPN's public cricket feed: free, no key, ball by ball. It is not an official,
// documented API, so it can change without notice. api.js switches to the backup if it fails.
const SITE = process.env.ISLAND_ESPN || 'https://site.api.espn.com', WEB = process.env.ISLAND_ESPN || 'https://site.web.api.espn.com';
const PATH = '/apis/site/v2/sports/cricket/';
const PAGE = 12; // balls per page: about two overs

const num = v => Number(v) || 0;
const toBalls = overs => { const [o, b] = String(overs ?? 0).split('.'); return num(o) * 6 + num(b); };
const toOvers = balls => `${Math.floor(balls / 6)}.${balls % 6}`;
const stats = x => Object.fromEntries(((x && x.statistics && x.statistics.categories) || []).flatMap(c => c.stats || []).map(s => [s.name, s.displayValue]));

async function list(get) {
  const data = await get(WEB + '/apis/v2/scoreboard/header?sport=cricket&region=in&lang=en');
  const out = [];
  for (const sport of data.sports || []) for (const lg of sport.leagues || []) for (const e of lg.events || []) {
    if (!['in', 'pre'].includes(e.status) || (e.competitors || []).length !== 2) continue;
    const live = e.status === 'in', text = (e.fullStatus && e.fullStatus.type && e.fullStatus.type.description) || '';
    if (/^(result|abandoned|cancelled|no result)/i.test(text)) continue; // over, but still listed as in progress
    const teams = [...e.competitors].sort((a, b) => (a.homeAway === 'home' ? 0 : 1) - (b.homeAway === 'home' ? 0 : 1));
    out.push({
      ref: { league: String(lg.id), event: String(e.id) },
      live, time: e.date, popular: num(e.class && e.class.internationalClassId) > 0, competition: lg.name || '', statusText: live && text !== 'Live' ? text : '',
      teams: teams.map(c => ({ name: c.displayName || c.name || '?', score: live ? String(c.score || '').replace(/\s*\(.*$/, '') : '' }))
    });
  }
  return out;
}

// ---- One open match. ESPN's servers sometimes hand out an old copy of a page, so newer data is never replaced by older.
let open = null;
const live = st => st.sum && st.sum.state === 'in';

function readSummary(j) {
  const c = j.header.competitions[0], type = (c.status && c.status.type) || {};
  const innings = [];
  for (const t of c.competitors || []) for (const l of t.linescores || []) {
    if (!l.isBatting) continue;
    const s = stats(l), other = t.homeAway === 'home' ? 'away' : 'home';
    const players = (side, want) => ((j.rosters || []).find(r => r.homeAway === side) || { roster: [] }).roster.flatMap(p =>
      (p.linescores || []).filter(x => x.period === l.period).flatMap(x => (x.linescores || []).map(y => ({ p, y, s: stats(y) }))).filter(x => x.s[want] === '1'));
    innings.push({
      period: l.period, side: t.homeAway, runs: num(l.runs), wickets: num(l.wickets), balls: toBalls(l.overs), limit: num(s.ballLimit), target: num(l.target), extras: num(s.extras),
      overs: ((l.statistics && l.statistics.overs && l.statistics.overs[0]) || []).map(o => ({ runs: num(o.runs), wickets: (o.wicket || []).length })),
      batting: players(t.homeAway, 'batted').sort((a, b) => num(a.s.battingPosition) - num(b.s.battingPosition)).map(({ p, y, s: b }) => ({
        id: String(p.athlete.id), name: p.athlete.displayName, runs: num(b.runs), balls: num(b.ballsFaced), fours: num(b.fours), sixes: num(b.sixes), out: b.outs === '1',
        dismissal: (y.batting && y.batting.outDetails && y.batting.outDetails.shortText) || b.dismissalCard || '', on: /striker/.test(p.activeName || '') ? p.activeName : ''
      })),
      bowling: players(other, 'bowled').sort((a, b) => num(a.s.bowlingPosition) - num(b.s.bowlingPosition)).map(({ p, s: b }) => ({
        id: String(p.athlete.id), name: p.athlete.displayName, balls: toBalls(b.overs), runs: num(b.conceded), wickets: num(b.wickets), on: p.activeName === 'current bowler' ? p.activeName : ''
      }))
    });
  }
  innings.sort((a, b) => a.period - b.period);
  const last = innings.at(-1), side = s => (c.competitors || []).find(t => t.homeAway === s) || { team: {} };
  const link = ((j.header.links || []).find(l => /^https:\/\/www\.(espncricinfo|cricinfo|espn)\.(com|in)\//.test(l.href || '')) || {}).href || '';
  return {
    state: type.state, text: type.description || '', note: (c.status && c.status.summary) || '', time: c.date, link,
    title: [c.description, j.header.league && j.header.league.name].filter(Boolean).join(' · '),
    home: side('home').team.displayName, away: side('away').team.displayName, innings,
    progress: (type.state === 'post' ? 1e6 : 0) + (last ? last.period * 1e4 + last.balls : 0)
  };
}

async function loadSummary(st, get) {
  const next = readSummary(await get(`${SITE}${PATH}${st.league}/summary?event=${st.event}`)), now = Date.now();
  st.sumAt = now;
  // An older copy is ignored, unless it stays that way for a minute: then the scorer really did correct the score.
  if (st.sum && next.progress < st.sum.progress && now - st.goodAt < 60_000) return;
  st.sum = next; st.goodAt = now;
  const cur = next.innings.at(-1);
  if (cur && cur.period !== st.period) { st.period = cur.period; st.balls.clear(); st.count = 0; st.misses = 0; st.page = Math.max(1, Math.floor(cur.balls / PAGE)); }
}

function readBall(i) {
  const type = (i.playType && i.playType.description) || '', text = i.shortText || '', runs = num(i.scoreValue), out = !!(i.dismissal && i.dismissal.dismissal);
  const noBall = type === 'no ball' || /\(no ball\)/i.test(text), wide = type === 'wide', legBye = type === 'leg bye', bye = type === 'bye';
  const kind = out ? 'wicket' : type === 'six' ? 'six' : type === 'four' ? 'four' : wide || noBall || legBye || bye ? 'extra' : runs ? 'run' : 'dot';
  const label = out ? 'W' : wide ? (runs > 1 ? runs : '') + 'wd' : noBall ? (runs > 1 ? runs : '') + 'nb' : legBye ? runs + 'lb' : bye ? runs + 'b' : runs ? String(runs) : '•';
  const who = b => (b && b.athlete && b.athlete.id ? { id: String(b.athlete.id), name: b.athlete.displayName || b.athlete.name, runs: num(b.totalRuns), balls: num(b.faced), fours: num(b.fours), sixes: num(b.sixes) } : null);
  const w = i.bowler, inn = i.innings || {};
  const how = out ? /\s((?:c|b|st|lbw|run out|hit wicket|retired|obstruct|timed out)\b.*?)\s+\d+\s*\(/.exec(' ' + ((i.dismissal && i.dismissal.text) || '')) : null;
  return {
    id: String(i.id), seq: num(i.sequence), over: Math.floor(num(i.over.unique)), legal: !wide && !noBall, kind, label, runs, out, how: how ? how[1] : '',
    done: !!i.over.complete, crossed: (runs - (wide || noBall ? 1 : 0)) % 2 === 1,
    total: num(inn.runs), wickets: num(inn.wickets), balls: num(inn.balls), limit: num(inn.ballLimit), target: num(inn.target),
    bat: who(i.batsman), other: who(i.otherBatsman),
    bowler: w && w.athlete && w.athlete.id ? { id: String(w.athlete.id), name: w.athlete.displayName || w.athlete.name, balls: toBalls(w.overs), runs: num(w.conceded), wickets: num(w.wickets) } : null
  };
}

async function loadBalls(st, get) {
  const period = st.period;
  for (let hop = 0; hop < 4; hop++) {
    const { commentary: c } = await get(`${WEB}${PATH}${st.league}/playbyplay?event=${st.event}&period=${period}&limit=${PAGE}&page=${st.page}`);
    if (period !== st.period || !c) return;
    const items = (c.items || []).filter(i => i.period === period && i.shortText && i.over && num(i.over.unique) > 0).map(readBall);
    if (num(c.count) >= st.count) { // a full, up-to-date page: drop balls the scorer has removed from it
      st.count = num(c.count);
      for (const [id, b] of st.balls) if (b.page === st.page && !items.some(x => x.id === id)) st.balls.delete(id);
    }
    for (const b of items) st.balls.set(b.id, { ...b, page: st.page });
    if (num(c.pageCount) > st.page || (c.items || []).length >= PAGE) st.page++; else break;
  }
  st.misses = st.balls.size ? 0 : st.misses + 1;
}

// The small scoreboard only has the score, but for some balls it is quicker than the ball-by-ball list.
async function loadBoard(st, get) {
  const j = await get(`${SITE}${PATH}${st.league}/scoreboard`), e = (j.events || []).find(x => String(x.id) === st.event), c = e && e.competitions && e.competitions[0];
  if (!c) { st.noBoard++; return; }
  st.noBoard = 0;
  for (const t of c.competitors || []) for (const l of t.linescores || []) {
    if (!l.isBatting || !l.isCurrent) continue;
    const next = { period: l.period, runs: num(l.runs), wickets: num(l.wickets), balls: toBalls(l.overs) }, old = st.board;
    if (!old || next.period !== old.period || next.balls >= old.balls) st.board = next;
  }
}

// Puts the newest balls on top of the summary, which runs 5-15 seconds behind them.
function toRaw(st) {
  const s = st.sum, balls = [...st.balls.values()].sort((a, b) => a.seq - b.seq), last = balls.at(-1);
  const innings = s.innings.map(i => ({ ...i, batting: i.batting.map(b => ({ ...b })), bowling: i.bowling.map(b => ({ ...b })) }));
  const cur = innings.at(-1);
  if (cur && last && cur.period === st.period) {
    const ahead = last.balls > cur.balls || (last.balls === cur.balls && last.total > cur.runs);
    const merge = (rows, p, extra) => {
      if (!p) return null;
      let r = rows.find(x => x.id === p.id);
      if (!r) rows.push(r = { out: false, dismissal: 'not out', on: '', ...p });
      for (const k of ['runs', 'balls', 'fours', 'sixes', 'wickets']) if (p[k] !== undefined) r[k] = Math.max(num(r[k]), p[k]);
      return Object.assign(r, extra);
    };
    for (const b of balls) {
      merge(cur.batting, b.other);
      const r = merge(cur.batting, b.bat);
      if (r && b.out && /^(c|b|st|lbw|hit wicket)\b/.test(b.how) && !r.out) Object.assign(r, { out: true, dismissal: b.how });
      merge(cur.bowling, b.bowler);
    }
    if (ahead) {
      cur.runs = last.total; cur.wickets = Math.max(cur.wickets, last.wickets); cur.balls = last.balls;
      for (const r of [...cur.batting, ...cur.bowling]) r.on = '';
      const swap = last.crossed !== last.done, set = (p, on) => { const r = p && cur.batting.find(x => x.id === p.id); if (r && !r.out) r.on = on; };
      set(last.bat, swap ? 'non-striker' : 'striker'); set(last.other, swap ? 'striker' : 'non-striker');
      const w = last.bowler && cur.bowling.find(x => x.id === last.bowler.id); if (w) w.on = 'current bowler';
    }
    cur.limit = last.limit || cur.limit; cur.target = last.target || cur.target;
    // The summary's runs per over also lag, so the overs we have seen ball by ball replace them.
    const first = balls[0].over + (balls[0].seq % 100 === 1 ? 0 : 1);
    for (let o = first; o <= last.over; o++) { const x = balls.filter(b => b.over === o); if (x.length) cur.overs[o] = { runs: x.reduce((t, b) => t + b.runs, 0), wickets: x.filter(b => b.out).length }; }
  }
  const q = st.board;
  if (cur && q && q.period === cur.period && (q.balls > cur.balls || (q.balls === cur.balls && q.runs > cur.runs))) Object.assign(cur, { runs: q.runs, wickets: Math.max(q.wickets, cur.wickets), balls: q.balls });
  const sr = b => (b.balls ? (b.runs / b.balls * 100).toFixed(1) : '0');
  const heads = side => innings.filter(i => i.side === side).map(i => ({ runs: i.runs, wickets: i.wickets, overs: toOvers(i.balls) }));
  const status = s.state === 'in' ? 'live' : s.state === 'post' ? 'finished' : 'upcoming';
  return {
    id: 'espn:' + st.event, url: s.link, home: s.home, away: s.away, status, status_text: status === 'live' && s.text !== 'Live' ? s.text : '', time: s.time, competition: s.title,
    result_text: status === 'finished' ? s.note : '', note: s.note, max_balls: (cur && cur.limit) || 0, target: (cur && cur.target) || 0,
    home_innings: heads('home'), away_innings: heads('away'),
    scorecard: { innings: innings.map(i => ({
      side: i.side, batting_runs: i.runs, extras: i.extras, per_over: Array.from(i.overs, o => o || { runs: 0, wickets: 0 }),
      batting: i.batting.map(b => ({ ...b, sr: sr(b) })),
      bowling: i.bowling.map(b => ({ ...b, overs: toOvers(b.balls), econ: b.balls ? (b.runs / b.balls * 6).toFixed(1) : '0' }))
    })) },
    recent: balls.slice(-14).map(({ id, over, legal, kind, label, runs, done }) => ({ id, over, legal, kind, label, runs, done }))
  };
}

async function match(ref, get) {
  if (!open || open.event !== ref.event) open = { league: ref.league, event: ref.event, sum: null, sumAt: 0, goodAt: 0, period: 0, balls: new Map(), page: 1, count: 0, misses: 0, board: null, noBoard: 0, seen: 0, seenAt: Date.now() };
  const st = open, first = !st.sum, now = Date.now();
  const last = [...st.balls.values()].reduce((a, b) => (!a || b.seq > a.seq ? b : a), null), cur = st.sum && st.sum.innings.at(-1);
  const started = st.board && st.board.period > st.period; // the scoreboard already shows the next innings
  const behind = started || (last && cur && last.balls > cur.balls);
  const useBalls = !first && live(st) && st.period && st.misses < 4;
  const jobs = [(first || behind || !useBalls || now - st.sumAt > 20_000) && loadSummary(st, get), useBalls && loadBalls(st, get), !first && live(st) && st.period && st.noBoard < 3 && loadBoard(st, get)].filter(Boolean);
  const failed = (await Promise.allSettled(jobs)).filter(r => r.status === 'rejected');
  if (failed.length && (first || failed.length === jobs.length)) throw failed[0].reason;

  const raw = toRaw(st), c = raw.scorecard.innings.at(-1), mark = JSON.stringify([raw.status, raw.home_innings, raw.away_innings, raw.recent.length && raw.recent.at(-1).id]);
  const t = Date.now();
  if (mark !== st.seen) { st.seen = mark; st.seenAt = t; }
  const quiet = t - st.seenAt;
  let wait = 5000;
  if (raw.status === 'finished') wait = 600_000;
  else if (raw.status === 'upcoming') wait = Date.parse(raw.time) - t < 600_000 ? 30_000 : 120_000;
  else if (first && c) wait = 300; // the score is on screen; now get the balls
  else if (st.board && st.board.period > st.period) wait = 2000; // a new innings: get its details now
  else if (raw.status_text) wait = 12_000; // tea, rain, innings break: play can restart at any moment
  else if (quiet > 900_000) wait = 30_000;
  else if (quiet > 240_000) wait = 12_000;
  else if (quiet < 500) wait = 7000; // a ball was just bowled, so the next one is a while away
  return { match: raw, updated: t, wait };
}

module.exports = { label: 'ESPN', home: 'https://www.espncricinfo.com/live-cricket-score', cap: 15_000, timeout: 7000, list, match, readSummary, readBall, reset: () => { open = null; } };
