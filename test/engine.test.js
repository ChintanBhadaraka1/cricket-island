const test = require('node:test'), assert = require('node:assert');
const { normalize, Tracker } = require('../src/engine');
const { demoMatch } = require('../src/demo');
const fx = require('./fixtures');
const types = ev => ev.map(e => e.type);
const edit = (m, fn) => { fn(m, m.scorecard.innings.at(-1)); return m; };

test('reads the real India scorecard', () => {
  const t = new Tracker(), s = normalize(fx.a());
  assert.deepEqual(t.update(s), []);
  assert.equal(s.home.code, 'IND'); assert.equal(s.innings[0].runs, 110); assert.equal(s.innings[0].wickets, 3);
  assert.deepEqual(s.batters.map(b => b.name), ['Shreyas Iyer', 'Tilak Varma']);
  assert.equal(s.bowler.name, 'Eshan Malinga'); assert.equal(s.chase, null); assert.equal(s.lastOut, null);
});
test('singles and twos stay quiet', () => {
  const t = new Tracker(); t.update(normalize(fx.a()));
  assert.deepEqual(t.update(normalize(fx.b())), []);
});
test('four, six, fifty and wicket name the right player, once', () => {
  const t = new Tracker(); t.update(normalize(fx.b()));
  const next = () => edit(fx.b(), (m, c) => {
    Object.assign(c.batting[3], { runs: 52, balls: 20, fours: 3, sixes: 2 }); Object.assign(c.batting[4], { out: true, dismissal: 'b Eshan Malinga' }); c.batting_runs = 152;
  });
  const ev = t.update(normalize(next()));
  assert.deepEqual(types(ev), ['four', 'six', 'milestone', 'wicket']);
  assert.equal(ev[1].player, 'Shreyas Iyer'); assert.equal(ev[1].count, 2); assert.equal(ev[3].how, 'b Eshan Malinga');
  t.update(normalize(fx.b())); // feed briefly goes backwards
  assert.deepEqual(t.update(normalize(next())), []);
});
test('over end shows the bowler and runs only when the count is exact', () => {
  const t = new Tracker(); t.update(normalize(fx.b()));
  const viy = o => edit(fx.b(), (m, c) => { m.home_innings[0].overs = o === 2 ? '9' : '8.3'; Object.assign(c.bowling[3], { overs: 2, runs: 26 }); Object.assign(c.bowling[5], { overs: o, runs: o === 2 ? 11 : 7 }); });
  const one = t.update(normalize(viy(1.3))); assert.deepEqual(types(one), ['over']); assert.equal(one[0].number, 8); assert.equal(one[0].runs, null);
  const two = t.update(normalize(viy(2))); assert.equal(two[0].number, 9); assert.equal(two[0].runs, 7); assert.equal(two[0].bowler, 'Vijayakanth Viyaskanth');
});
test('second innings: break event, right team and target', () => {
  const t = new Tracker(); t.update(normalize(fx.b()));
  const m = edit(fx.b(), m => {
    m.status_text = '2nd innings (away)'; m.home_innings[0] = { runs: 200, wickets: 6, overs: '20' }; m.away_innings[0] = { runs: 6, wickets: 0, overs: '0.1' };
    m.scorecard.innings[0].batting_runs = 200;
    m.scorecard.innings.push({ inning: 2, batting_runs: 6, extras: 0, batting: [{ name: 'Pathum Nissanka', runs: 6, balls: 1, fours: 0, sixes: 1, out: false }], bowling: [{ name: 'Jasprit Bumrah', overs: 0.1, runs: 6, wickets: 0, econ: '36' }] });
  });
  const s = normalize(m), ev = t.update(s);
  assert.deepEqual(types(ev), ['over', 'innings', 'six']);
  assert.equal(ev[1].target, 201); assert.equal(s.innings[1].side, 'away'); assert.deepEqual(s.chase, { target: 201, need: 195, ballsLeft: 119 }); assert.equal(s.bowler.name, 'Jasprit Bumrah');
});
test('result fires once; matches without a scorecard still work', () => {
  const t = new Tracker(); t.update(normalize(fx.b()));
  const end = () => ({ ...fx.b(), status: 'finished', result_text: 'India won' });
  assert.deepEqual(types(t.update(normalize(end()))), ['result']); assert.deepEqual(t.update(normalize(end())), []);
  const bare = w => ({ id: 'x', home: 'Rocks', away: 'Knights', status: 'live', status_text: 'In progress', home_innings: [{ runs: 90, wickets: w, overs: '20' }], away_innings: [] });
  const u = new Tracker(); u.update(normalize(bare(1))); assert.deepEqual(types(u.update(normalize(bare(2)))), ['wicket']);
  assert.equal(normalize({ id: 'y', home: 'A', away: 'B', status: 'upcoming' }).innings.length, 0);
});
test('demo plays every kind of event', () => {
  const t = new Tracker(), all = [];
  for (const m of demoMatch()) all.push(...types(t.update(normalize(m))));
  assert.deepEqual(all, ['four', 'six', 'milestone', 'wicket', 'over', 'six', 'result']);
});
