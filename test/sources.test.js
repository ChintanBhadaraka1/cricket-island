const test = require('node:test'), assert = require('node:assert');
const api = require('../src/api'), { normalize, Tracker } = require('../src/engine');
const real = global.fetch, T0 = '2026-12-27T13:30Z';
const reply = (body, status = 200, headers = {}) => ({ status, ok: status === 200, headers: new Headers(headers), json: async () => body });

// ---- A tiny ESPN and SportScore. Field names and shapes follow the live IND v SL feeds of 27 Dec 2026.
const st = o => ({ categories: [{ stats: Object.entries(o).map(([name, v]) => ({ name, displayValue: String(v) })) }] });
const ath = (id, displayName) => ({ id, displayName });
const sum = (runs, overs, extra = {}) => ({
  header: { links: [], league: { name: 'Sri Lanka tour of India' }, competitions: [{
    description: '3rd T20I', date: T0, status: { summary: 'India won toss & batted', type: { state: 'in', description: 'Live', ...extra } },
    competitors: [{ homeAway: 'home', team: { displayName: 'India' }, linescores: [{ period: 1, isBatting: true, runs, wickets: 3, overs, target: 0, statistics: { ...st({ ballLimit: 120, extras: 4 }), overs: [[{ runs: '9', wicket: [] }]] } }] },
      { homeAway: 'away', team: { displayName: 'Sri Lanka' }, linescores: [{ period: 1, isBatting: false, runs: 0, wickets: 0, overs }] }] }] },
  rosters: [
    { homeAway: 'home', roster: [{ activeName: 'striker', athlete: ath('1', 'Shreyas Iyer'), linescores: [{ period: 1, linescores: [{ statistics: st({ batted: 1, runs: 35, ballsFaced: 22, fours: 3, sixes: 1, outs: 0, battingPosition: 4 }) }] }] },
      { activeName: 'non-striker', athlete: ath('2', 'Tilak Varma'), linescores: [{ period: 1, linescores: [{ statistics: st({ batted: 1, runs: 52, ballsFaced: 28, fours: 3, sixes: 3, outs: 0, battingPosition: 5 }) }] }] }] },
    { homeAway: 'away', roster: [{ activeName: 'current bowler', athlete: ath('9', 'Tharindu Ratnayake'), linescores: [{ period: 1, linescores: [{ statistics: st({ bowled: 1, overs: '3', conceded: 32, wickets: 1, bowlingPosition: 3 }) }] }] }] }]
});
const ball = (n, type, runs, total, bat, bowl, text = '', out = null) => ({
  id: '1140' + n, sequence: 101400 + n, period: 1, shortText: text || 'x to y', playType: { description: type }, scoreValue: runs, dismissal: out ? { dismissal: true, text: out } : { dismissal: false },
  over: { unique: 14 + n / 100, complete: n === 6 }, innings: { runs: total, wickets: out ? 4 : 3, balls: 84 + n, ballLimit: 120, target: 0 },
  batsman: { athlete: ath('1', 'Shreyas Iyer'), totalRuns: bat[0], faced: bat[1], fours: bat[2], sixes: bat[3] }, otherBatsman: { athlete: ath('2', 'Tilak Varma'), totalRuns: 52, faced: 28, fours: 3, sixes: 3 },
  bowler: { athlete: ath('9', 'Tharindu Ratnayake'), overs: '3.' + n, conceded: bowl[0], wickets: bowl[1] }
});
const BALLS = [ball(1, 'six', 6, 186, [41, 23, 3, 2], [38, 1]), ball(2, 'six', 6, 192, [47, 24, 3, 3], [44, 1]), ball(3, 'four', 4, 196, [51, 25, 4, 3], [48, 1]),
  ball(4, 'out', 0, 196, [51, 26, 4, 3], [48, 2], 'Ratnayake to Iyer, OUT', 'SS Iyer c Nissanka b Ratnayake 51 (26b 4x4 3x6) SR: 196.15')];
const ss = overs => ({ match: { id: 'ss1', home: 'India', away: 'Sri Lanka', status: 'live', time: T0, home_innings: [{ runs: 150, wickets: 3, overs }], away_innings: [] }, updated: new Date().toISOString() });

function world() {
  const w = { calls: [], espnDown: null, ssDown: null, summary: sum(180, '14'), balls: [], ssOvers: '12' };
  global.fetch = async u => {
    const espn = u.includes('/sports/cricket/') || u.includes('scoreboard/header');
    w.calls.push(u);
    if (espn && w.espnDown) return w.espnDown();
    if (!espn && w.ssDown) return w.ssDown();
    if (u.includes('/header')) return reply({ sports: [{ leagues: [{ id: 'L', name: 'Sri Lanka tour of India', events: [
      { id: 'E1', status: 'in', date: T0, class: { internationalClassId: '3' }, fullStatus: { type: { description: 'Live' } }, competitors: [{ homeAway: 'home', displayName: 'India', score: '180/3 (14/20 ov)' }, { homeAway: 'away', displayName: 'Sri Lanka', score: '' }] },
      { id: 'E2', status: 'in', date: T0, fullStatus: { type: { description: 'Result' } }, competitors: [{ homeAway: 'home', displayName: 'X' }, { homeAway: 'away', displayName: 'Y' }] }] }] }] });
    if (u.includes('/summary')) return reply(w.summary);
    if (u.includes('/scoreboard?') || u.endsWith('/scoreboard')) return reply({ events: [{ id: 'E1', competitions: [{ competitors: [{ linescores: w.board ? [w.board] : [] }] }] }] });
    if (u.includes('/playbyplay')) return reply({ commentary: { count: w.balls.length, pageCount: 1, items: Number(/&page=(\d+)/.exec(u)[1]) === (w.page || 7) ? w.balls : [] } });
    if (u.includes('/matches/')) return reply({ matches: [{ url: '/cricket/match/ind-v-sl/', home: 'India', away: 'Sri Lanka', status: 'live', time: T0, home_score_text: '150/3', away_score_text: '0/0', competition_popular: true }] });
    return reply(ss(w.ssOvers));
  };
  api.sources.espn.reset(); api.setMode('auto'); api.initUsage({}, () => {});
  w.start = async () => api.findMatch((await api.listMatches())[0].key);
  return w;
}
test.afterEach(() => { global.fetch = real; });

test('one list: the same match from two sources appears once, finished ones are left out', async () => {
  world(); const parts = [], l = await api.listMatches(p => parts.push(p.length));
  assert.equal(l.length, 1); assert.deepEqual(Object.keys(l[0].refs), ['espn', 'sportscore']); assert.equal(parts.length, 1); assert.equal(l[0].teams[0].score, '180/3');
});
test('newest balls go on top of a summary that is behind, each ball kept separately', async () => {
  const w = world(), m = await w.start(), t = new Tracker();
  t.update(normalize((await api.getMatch(m)).match));
  w.balls = BALLS;
  const r = await api.getMatch(m), s = normalize(r.match), ev = t.update(s), cur = s.innings[0];
  assert.equal(r.source, 'espn'); assert.deepEqual([cur.runs, cur.wickets, cur.balls], [196, 4, 88]);
  assert.deepEqual(s.recent.map(b => b.label), ['6', '6', '4', 'W']);
  assert.deepEqual(ev.map(e => [e.type, e.count || e.mark || e.how]), [['four', 1], ['six', 2], ['milestone', 50], ['wicket', 'c Nissanka b Ratnayake']]);
  assert.equal(s.bowler.overs, '3.4'); assert.equal(s.bowler.wickets, 2); assert.deepEqual(s.batters.map(b => b.name), ['Tilak Varma']);
});
test('an old copy from the server never moves the score backwards', async () => {
  const w = world(), m = await w.start(); await api.getMatch(m); w.balls = BALLS; await api.getMatch(m);
  w.summary = sum(150, '12'); w.balls = [];
  const cur = normalize((await api.getMatch(m)).match).innings[0]; assert.deepEqual([cur.runs, cur.balls], [196, 88]);
});
test('the scoreboard is used when it is quicker, and ignored when it is behind', async () => {
  const w = world(), m = await w.start(); await api.getMatch(m); w.balls = BALLS.slice(0, 2);
  const line = (runs, overs) => ({ period: 1, isBatting: true, isCurrent: 1, runs, wickets: 3, overs });
  w.board = line(196, 14.3); let cur = normalize((await api.getMatch(m)).match).innings[0]; assert.deepEqual([cur.runs, cur.balls], [196, 87]);
  w.balls = BALLS; w.board = line(192, 14.2); cur = normalize((await api.getMatch(m)).match).innings[0]; assert.deepEqual([cur.runs, cur.wickets, cur.balls], [196, 4, 88]);
});
test('second innings: noticed from the scoreboard, then read ball by ball', async () => {
  const w = world(), m = await w.start(); await api.getMatch(m); w.balls = BALLS; await api.getMatch(m);
  w.board = { period: 2, isBatting: true, isCurrent: 1, runs: 4, wickets: 0, overs: 0.1 };
  assert.equal((await api.getMatch(m)).wait, 2000); // summary not there yet: look again at once
  const s = sum(196, '14.4'), c = s.header.competitions[0].competitors;
  c[1].linescores.push({ period: 2, isBatting: true, runs: 0, wickets: 0, overs: 0, target: 197, statistics: st({ ballLimit: 120, extras: 0 }) });
  w.summary = s; await api.getMatch(m);
  w.balls = [{ ...ball(1, 'four', 4, 4, [4, 1, 1, 0], [4, 0]), id: '210', sequence: 200001, period: 2, over: { unique: 0.01, complete: false }, innings: { runs: 4, wickets: 0, balls: 1, ballLimit: 120, target: 197 }, bowler: { athlete: ath('5', 'Mohammed Siraj'), overs: '0.1', conceded: 4, wickets: 0 } }];
  w.page = 1; const n = normalize((await api.getMatch(m)).match);
  assert.equal(n.innings.length, 2); assert.equal(n.innings[1].side, 'away'); assert.deepEqual(n.chase, { target: 197, need: 193, ballsLeft: 119 }); assert.deepEqual(n.recent.map(b => b.label), ['4']);
});
test('on strike: swaps for odd runs and at the end of an over', async () => {
  const on = async b => { const w = world(), m = await w.start(); await api.getMatch(m); w.balls = b; return normalize((await api.getMatch(m)).match).innings[0].batting.find(x => x.on === 'striker').name; };
  assert.equal(await on([BALLS[0]]), 'Shreyas Iyer');
  assert.equal(await on([ball(1, 'run', 1, 181, [36, 23, 3, 1], [33, 1])]), 'Tilak Varma');
  assert.equal(await on([ball(6, 'no run', 0, 180, [35, 23, 3, 1], [32, 1])]), 'Tilak Varma');
  assert.equal(await on([ball(6, 'run', 1, 181, [36, 23, 3, 1], [33, 1])]), 'Shreyas Iyer');
});
test('ESPN down: the backup answers in the same call, and ESPN is used again once it recovers', async () => {
  const w = world(), m = await w.start(); w.espnDown = () => { throw new Error('boom'); };
  const r = await api.getMatch(m); assert.equal(r.source, 'sportscore'); assert.equal(r.backup, true);
  w.espnDown = null; const n = w.calls.length, r2 = await api.getMatch(m); // still resting: goes straight to the backup
  assert.equal(r2.source, 'sportscore'); assert.equal(w.calls.length, n + 1);
  const now = Date.now; Date.now = () => now() + 20_000;
  try { assert.equal((await api.getMatch(m)).source, 'espn'); } finally { Date.now = now; }
});
test('limit reached on ESPN: switches, stops calling it, and only reports a limit when every source has one', async () => {
  const w = world(), m = await w.start(); w.espnDown = () => reply({}, 429, { 'retry-after': '600' });
  assert.equal((await api.getMatch(m)).source, 'sportscore');
  const n = w.calls.length; assert.equal((await api.getMatch(m)).source, 'sportscore'); assert.equal(w.calls.length, n + 1);
  w.ssDown = () => reply({}, 429, { 'retry-after': '300' });
  await assert.rejects(api.getMatch(m), e => Math.abs(e.limitUntil - Date.now() - 300_000) < 5000); // the one that ends first
});
test('own daily cap holds, resets after a day, and old saved usage is read', async () => {
  const w = world(), m = await w.start(); api.setMode('sportscore');
  api.initUsage({ start: Date.now(), count: 9000, blockedUntil: 0 }, () => {}); let n = w.calls.length;
  await assert.rejects(api.getMatch(m), e => !!e.limitUntil); assert.equal(w.calls.length, n);
  api.initUsage({ start: Date.now() - 90_000_000, count: 9000, blockedUntil: 0 }, () => {});
  assert.equal((await api.getMatch(m)).source, 'sportscore'); assert.equal(api.getUsage()[1].count, 1);
});
test('no connection at all is reported as offline, not as a limit, and nothing is put to rest', async () => {
  const w = world(), m = await w.start(); w.espnDown = w.ssDown = () => { throw new Error('offline'); };
  await assert.rejects(api.getMatch(m), e => !e.limitUntil);
  w.espnDown = w.ssDown = null; assert.equal((await api.getMatch(m)).source, 'espn');
});
test('ESPN frozen in a live match: the backup takes over only if it is ahead', async () => {
  const w = world(), m = await w.start(), now = Date.now; let skip = 0; Date.now = () => now() + skip;
  try {
    await api.getMatch(m); skip = 200_000; assert.equal((await api.getMatch(m)).source, 'espn'); // backup is behind
    w.ssOvers = '16'; skip = 400_000; const r = await api.getMatch(m); assert.equal(r.source, 'sportscore');
  } finally { Date.now = now; }
});
