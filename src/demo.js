'use strict';
// A made-up match in the same format as the API, so every animation can be seen without a live game.
function* demoMatch() {
  const bat = n => ({ name: n, runs: 0, balls: 0, fours: 0, sixes: 0, sr: '0', out: false, dismissal: 'not out' });
  const A = [bat('Arjun Mehta'), bat('Rohan Desai'), bat('Kabir Rao')];
  A[0].runs = 44; A[0].balls = 25; A[0].fours = 4; A[0].sixes = 2;
  A[1].runs = 21; A[1].balls = 17; A[1].fours = 2;
  const X = { name: 'Dinesh Perera', overs: 3, maidens: 0, runs: 24, wickets: 1, econ: '8.0' };
  const Y = { name: 'Nuwan Silva', overs: 3, maidens: 0, runs: 31, wickets: 0, econ: '10.3' };
  let runs = 70, wickets = 0, balls = 42, bowler = X, batting = A.slice(0, 2), status = 'live', result = '';
  const perOver = [[6, 0], [11, 0], [4, 0], [14, 0], [9, 0], [16, 0], [10, 0]].map(([r, w]) => ({ runs: r, wickets: w })), recent = [];
  const snap = () => ({
    id: 'demo', url: '/demo/', home: 'Demo Lions', away: 'Demo Waves', status, status_text: '1st innings (home)', competition: 'Demo T20', result_text: result,
    home_innings: [{ runs, wickets, overs: `${Math.floor(balls / 6)}.${balls % 6}` }], away_innings: [],
    max_balls: 120, recent: recent.map(b => ({ ...b })),
    scorecard: { innings: [{ batting_runs: runs, extras: 5, per_over: perOver.map(o => ({ ...o })), batting: batting.map(b => ({ ...b, on: b.out ? '' : b === strike ? 'striker' : 'non-striker', sr: (b.runs / Math.max(1, b.balls) * 100).toFixed(1) })), bowling: [{ ...X }, { ...Y }] }] }
  });
  let strike = A[1];
  const ball = (b, r, out) => {
    const over = Math.floor(balls / 6), o = perOver[over] = perOver[over] || { runs: 0, wickets: 0 };
    o.runs += r; if (out) o.wickets++;
    recent.push({ id: 'demo' + balls, over, legal: true, kind: out ? 'wicket' : r === 6 ? 'six' : r === 4 ? 'four' : r ? 'run' : 'dot', label: out ? 'W' : r ? String(r) : '•', runs: r, done: balls % 6 === 5 });
    strike = b;
    balls++; b.balls++; b.runs += r; runs += r; bowler.runs += r;
    if (r === 4) b.fours++;
    if (r === 6) b.sixes++;
    if (out) { b.out = true; b.dismissal = out; wickets++; bowler.wickets++; }
    const n = Math.floor(bowler.overs) * 6 + Math.round((bowler.overs % 1) * 10) + 1;
    bowler.overs = Math.floor(n / 6) + (n % 6) / 10;
    bowler.econ = (bowler.runs / n * 6).toFixed(1);
  };
  yield snap();
  ball(A[1], 1); yield snap();
  ball(A[0], 4); yield snap();
  ball(A[0], 6); yield snap();
  ball(A[1], 0, 'c Kasun Fernando b Dinesh Perera'); batting = A.slice(); yield snap();
  ball(A[2], 1); yield snap();
  ball(A[0], 2); yield snap();
  bowler = Y; ball(A[2], 6); yield snap();
  status = 'finished'; result = 'Demo finished'; yield snap();
}
module.exports = { demoMatch };
