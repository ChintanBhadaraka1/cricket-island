'use strict';
// Turns match data (SportScore's format, which espn.js also produces) into a simple snapshot, and compares snapshots to find
// what just happened (four, six, wicket, over...). No Electron code in here.

const CODES = {
  'india': 'IND', 'sri lanka': 'SL', 'australia': 'AUS', 'england': 'ENG', 'pakistan': 'PAK',
  'new zealand': 'NZ', 'south africa': 'SA', 'bangladesh': 'BAN', 'afghanistan': 'AFG',
  'west indies': 'WI', 'ireland': 'IRE', 'zimbabwe': 'ZIM', 'netherlands': 'NED', 'scotland': 'SCO',
  'nepal': 'NEP', 'namibia': 'NAM', 'oman': 'OMA', 'united arab emirates': 'UAE', 'usa': 'USA',
  'chennai super kings': 'CSK', 'mumbai indians': 'MI', 'royal challengers bengaluru': 'RCB',
  'kolkata knight riders': 'KKR', 'sunrisers hyderabad': 'SRH', 'rajasthan royals': 'RR',
  'delhi capitals': 'DC', 'punjab kings': 'PBKS', 'gujarat titans': 'GT', 'lucknow super giants': 'LSG'
};
const COLORS = {
  IND: '#3d8bff', SL: '#f2b632', AUS: '#ffcd00', ENG: '#e0455a', PAK: '#2fb36d', NZ: '#9aa7b5',
  SA: '#2fa66a', BAN: '#19a974', AFG: '#4a7dff', WI: '#b4365e', CSK: '#f9cd05', MI: '#2f7fd6',
  RCB: '#e5383b', KKR: '#8a5bd1', SRH: '#ff7a2f', RR: '#ea5aa0', DC: '#3b6fd4', PBKS: '#e23b4e',
  GT: '#5b7aa8', LSG: '#38bdf2'
};
// The feed uses full legal names for some players.
const ALIASES = { 'Namboori Thakur Tilak Varma': 'Tilak Varma', 'Vaibhav Suryavanshi': 'Vaibhav Sooryavanshi' };

function teamCode(name) {
  const n = String(name || '').replace(/\s*\(.*?\)/g, '').trim();
  const base = n.replace(/\s+(women|w|u19)$/i, '');
  const suffix = base !== n ? '-W' : '';
  const known = CODES[base.toLowerCase()];
  if (known) return known + (/u19$/i.test(n) ? ' U19' : suffix);
  const words = base.split(/\s+/).filter(Boolean);
  return (words.length > 1 ? words.map(w => w[0]).join('') : base.slice(0, 3)).toUpperCase().slice(0, 4);
}
function teamColor(name) {
  const c = COLORS[teamCode(name).replace(/(-W| U19)$/, '')];
  if (c) return c;
  let h = 0;
  for (const ch of String(name)) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return `hsl(${h} 70% 60%)`;
}
function playerName(full) {
  if (ALIASES[full]) return ALIASES[full];
  const w = String(full || '').trim().split(/\s+/);
  return w.length > 2 ? `${w[0]} ${w[w.length - 1]}` : w.join(' ');
}
function toBalls(overs) {
  const [o, b] = String(overs ?? 0).split('.');
  return (parseInt(o, 10) || 0) * 6 + (parseInt(b, 10) || 0);
}
const toOvers = balls => `${Math.floor(balls / 6)}${balls % 6 ? '.' + (balls % 6) : ''}`;
const num = v => Number(v) || 0;

function maxOvers(competition, innings) {
  const c = String(competition || '');
  if (/t20|twenty20|super smash|big bash|bbl|sa20|ipl|indian premier/i.test(c)) return 20;
  if (/\bodi\b|one.?day|vijay hazare|world cup 50/i.test(c)) return 50;
  return null;
}

function normalize(m) {
  const side = s => ({
    side: s, name: m[s] || '?', code: teamCode(m[s]), color: teamColor(m[s]),
    innings: (m[s + '_innings'] || []).filter(Boolean).map(i => ({
      runs: num(i.runs), wickets: num(i.wickets), balls: toBalls(i.overs), superOver: !!i.super_over
    }))
  });
  const home = side('home'), away = side('away');
  const cards = (m.scorecard && m.scorecard.innings) || [];
  const said = /\((home|away)\)/i.exec(m.status_text || '');

  const innings = cards.map((c, i) => {
    const runs = num(c.batting_runs);
    const gap = t => Math.min(...t.innings.map(x => Math.abs(x.runs - runs)), Infinity);
    let team = c.side ? (c.side === 'home' ? home : away) : gap(home) <= gap(away) ? home : away;
    if (!c.side && said && i === cards.length - 1) team = said[1].toLowerCase() === 'home' ? home : away;
    const batting = (c.batting || []).map(b => ({
      key: b.name, name: playerName(b.name), runs: num(b.runs), balls: num(b.balls),
      fours: num(b.fours), sixes: num(b.sixes), sr: b.sr, out: !!b.out, dismissal: b.dismissal || '', on: b.on || ''
    }));
    const bowling = (c.bowling || []).map(b => ({
      key: b.name, name: playerName(b.name), balls: toBalls(b.overs), overs: toOvers(toBalls(b.overs)),
      runs: num(b.runs), wickets: num(b.wickets), econ: b.econ, on: b.on || ''
    }));
    // The headline and the scorecard update a few seconds apart: use whichever is ahead.
    const head = [...team.innings].sort((a, b) => Math.abs(a.runs - runs) - Math.abs(b.runs - runs))[0]
      || { runs: 0, wickets: 0, balls: 0 };
    return {
      side: team.side, batting, bowling, extras: num(c.extras), overs: c.per_over || [],
      runs: Math.max(head.runs, runs),
      wickets: Math.max(head.wickets, batting.filter(b => b.out && !/retired/i.test(b.dismissal)).length),
      balls: Math.max(head.balls, bowling.reduce((t, b) => t + b.balls, 0))
    };
  });

  // Some smaller matches have a score but no scorecard.
  if (!innings.length) {
    let team = said ? (said[1].toLowerCase() === 'home' ? home : away) : null;
    if (!team) {
      const played = [home, away].filter(t => t.innings.some(i => i.balls || i.runs));
      team = played.sort((a, b) => a.innings.at(-1).balls - b.innings.at(-1).balls)[0] || null;
    }
    const last = team && team.innings.at(-1);
    if (last) innings.push({ side: team.side, batting: [], bowling: [], extras: 0, overs: [], ...last });
  }

  const limit = m.max_balls || (maxOvers(m.competition) || 0) * 6;
  const cur = innings.at(-1) || null;
  let chase = null;
  if (cur && m.target && m.status === 'live') chase = { target: m.target, need: Math.max(0, m.target - cur.runs), ballsLeft: limit ? Math.max(0, limit - cur.balls) : null };
  else if (cur && limit && m.status === 'live' && !cur.superOver) {
    const other = cur.side === 'home' ? away : home;
    const first = other.innings.find(i => !i.superOver && i.balls > 0);
    const own = (cur.side === 'home' ? home : away).innings.filter(i => !i.superOver);
    if (first && own.length <= 1) {
      chase = { target: first.runs + 1, need: Math.max(0, first.runs + 1 - cur.runs), ballsLeft: Math.max(0, limit - cur.balls) };
    }
  }
  return {
    id: m.id || m.url, url: m.url, status: m.status, statusText: m.status_text || '', time: m.time,
    competition: m.competition || '', result: m.result_text || '', note: m.note || '',
    // Rain, tea, stumps and so on. Plain "2nd innings (home)" or "In progress" means play is on.
    pause: m.status === 'live' && !/^(\d\w\w innings \(|in progress|live)/i.test(m.status_text || '') ? m.status_text || '' : '', home, away, innings, chase, limit, recent: m.recent || []
  };
}

class Tracker {
  constructor() { this.reset(); }
  reset() { this.snap = null; this.marks = new Map(); this.overBase = new Map(); this.bowlerKey = null; this.done = false; }

  // Raise a high-water mark and return how far it moved, so a score correction never replays an event.
  bump(key, value) {
    const old = this.marks.get(key) ?? 0;
    if (value > old) this.marks.set(key, value);
    return Math.max(0, value - old);
  }

  update(next) {
    const first = !this.snap || this.snap.id !== next.id;
    if (first) this.reset();
    const prev = this.snap;
    const events = [];
    const i = next.innings.length - 1;
    const cur = next.innings[i];

    next.innings.forEach((inn, k) => {
      const code = next[inn.side].code, color = next[inn.side].color;
      const score = `${code} ${inn.runs}/${inn.wickets}`;
      const late = [];
      for (const b of inn.batting) {
        const id = `${k}|${b.key}|`;
        const fours = this.bump(id + '4', b.fours), sixes = this.bump(id + '6', b.sixes);
        const before = this.marks.get(id + 'r') ?? 0;
        this.bump(id + 'r', b.runs);
        const out = this.bump(id + 'out', b.out ? 1 : 0);
        const line = `${b.runs} (${b.balls})`;
        if (fours) events.push({ type: 'four', count: fours, player: b.name, detail: line, score, color });
        if (sixes) events.push({ type: 'six', count: sixes, player: b.name, detail: line, score, color });
        const mark = Math.floor(b.runs / 50) * 50;
        if (mark >= 50 && before < mark) events.push({ type: 'milestone', mark, player: b.name, detail: line, score, color });
        if (out && !/retired/i.test(b.dismissal)) late.push({ type: 'wicket', player: b.name, detail: line, how: b.dismissal, score, color });
      }
      // No scorecard: the headline can still tell us about wickets.
      const w = this.bump(k + '|w', inn.wickets);
      if (w && !inn.batting.length) late.push({ type: 'wicket', player: '', detail: '', how: '', score, color });
      events.push(...late);

      let over = null;
      for (const b of inn.bowling) {
        const id = `${k}|${b.key}`;
        const old = this.marks.get(id + '|balls') ?? 0;
        if (this.bump(id + '|balls', b.balls) && k === i) this.bowlerKey = b.key;
        const base = this.overBase.get(id) ?? (first ? null : { overs: 0, runs: 0 });
        const whole = Math.floor(b.balls / 6);
        if (Math.floor(old / 6) < whole) over = { bowler: b.name, runs: base && base.overs === whole - 1 && b.balls % 6 === 0 ? b.runs - base.runs : null };
        if (b.balls % 6 === 0) this.overBase.set(id, { overs: whole, runs: b.runs });
      }
      const oversUp = this.bump(k + '|overs', Math.floor(inn.balls / 6));
      if (oversUp) {
        events.push({ type: 'over', number: Math.floor(inn.balls / 6), score, color, bowler: over ? over.bowler : '', runs: over && oversUp === 1 ? over.runs : null });
      }
    });

    if (cur) {
      const live = cur.bowling.filter(b => b.balls % 6), named = cur.bowling.find(b => b.on);
      if (first) this.bowlerKey = live.length === 1 ? live[0].key : null;
      else if (prev.innings.length < next.innings.length && prev.innings.length) {
        const p = next.innings[i - 1];
        const at = events.findIndex(e => e.score.startsWith(next[cur.side].code + ' '));
        const ev = { type: 'innings', score: `${next[p.side].code} ${p.runs}/${p.wickets}`, target: next.chase ? next.chase.target : null, color: next[cur.side].color, team: next[cur.side].code };
        at < 0 ? events.push(ev) : events.splice(at, 0, ev);
      }
      if (named) this.bowlerKey = named.key;
      next.bowler = cur.bowling.find(b => b.key === this.bowlerKey) || null;
      const at = cur.batting.filter(b => b.on && !b.out);
      next.batters = at.length ? at : cur.batting.filter(b => !b.out).slice(-2);
      const outs = cur.batting.filter(b => b.out);
      if (first) this.lastOut = null;
      // On the first look the feed doesn't say who fell last, so only events seen live count.
      const w = first ? null : [...events].reverse().find(e => e.type === 'wicket' && e.player);
      if (w) this.lastOut = `${w.player} ${w.detail}`;
      if (outs.length === 1) this.lastOut = `${outs[0].name} ${outs[0].runs} (${outs[0].balls})`;
      next.lastOut = outs.length ? this.lastOut : null;
    }
    if (next.status === 'finished' && !this.done) {
      this.done = true;
      events.push({ type: 'result', text: next.result || 'Match finished', score: '', color: '#ffd56a' });
    }
    this.snap = next;
    return first ? [] : events;
  }
}

module.exports = { normalize, Tracker, teamCode, teamColor, playerName, toBalls, toOvers };
