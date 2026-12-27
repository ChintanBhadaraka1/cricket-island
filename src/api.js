'use strict';
// Chooses where scores come from. The fastest source goes first; if it fails, refuses, freezes or
// reaches its daily limit, the next one takes over in the same call and the first is tried again later.
const { teamCode, teamColor, toBalls } = require('./engine');
const P = { espn: require('./espn'), sportscore: require('./sportscore') };
const NAMES = Object.keys(P), DAY = 86_400_000, MIN = 60_000;

let mode = 'auto', onUsage = () => {};
const blank = () => ({ start: 0, count: 0, blockedUntil: 0 });
const usage = Object.fromEntries(NAMES.map(n => [n, blank()]));
const health = Object.fromEntries(NAMES.map(n => [n, { fails: 0, retryAt: 0 }]));

function initUsage(saved, save) {
  const old = saved && saved.start ? { sportscore: saved } : saved || {}; // version 1 only had SportScore
  for (const n of NAMES) { usage[n] = { ...blank(), ...old[n] }; health[n] = { fails: 0, retryAt: 0 }; }
  onUsage = save || (() => {});
}
function today(n) {
  if (Date.now() - usage[n].start > DAY) usage[n] = { start: Date.now(), count: 0, blockedUntil: usage[n].blockedUntil };
  return usage[n];
}
const getUsage = () => NAMES.map(n => ({ name: n, label: P[n].label, cap: P[n].cap, ...today(n) }));
const setMode = m => { mode = NAMES.includes(m) ? m : 'auto'; };
const order = () => (mode === 'auto' ? NAMES : [mode]);
function limitError(until) { const e = new Error('Daily limit reached'); e.limitUntil = until; return e; }

const getter = n => async url => {
  const u = today(n), now = Date.now();
  if (now < u.blockedUntil) throw limitError(u.blockedUntil);
  if (u.count >= P[n].cap) throw limitError(u.start + DAY);
  u.count++; onUsage(usage);
  const res = await fetch(url, { signal: AbortSignal.timeout(P[n].timeout) });
  if (res.status === 429 || res.status === 403) { // told to slow down, or refused: leave that service alone for a while
    const h = res.headers.get('retry-after'), secs = Number(h);
    const until = h && secs > 0 ? Date.now() + secs * 1000 : Date.parse(h || '') || Date.now() + 15 * MIN;
    u.blockedUntil = Math.max(until, Date.now() + MIN); onUsage(usage);
    throw limitError(u.blockedUntil);
  }
  if (!res.ok) throw new Error('HTTP ' + res.status);
  return res.json();
};

// ---- Matches from every source in one list
const key = name => String(name || '').toLowerCase().replace(/[^a-z0-9]/g, '');
const pair = teams => teams.map(t => key(t.name)).sort().join('|');
const same = (a, b) => pair(a.teams) === pair(b.teams) && Math.abs(new Date(a.time) - new Date(b.time)) < 1.5 * DAY;
let lists = {}, cached = [];

function merge() {
  const all = [];
  for (const n of order()) for (const m of lists[n] || []) {
    const twin = all.find(x => !x.refs[n] && same(x, m));
    if (twin) { twin.refs[n] = m.ref; twin.popular = twin.popular || m.popular; continue; }
    all.push({ ...m, refs: { [n]: m.ref } });
  }
  const scored = m => m.teams.some(t => t.score && t.score !== '0/0');
  const rank = m => (m.live ? (scored(m) ? 0 : 4) : 8) + (m.statusText === 'Stumps' ? 2 : 0) + (m.popular ? 0 : 1);
  cached = all.sort((a, b) => rank(a) - rank(b) || new Date(a.time) - new Date(b.time)).slice(0, 40).map(m => ({
    key: Object.entries(m.refs).map(([n, r]) => n + ':' + (r.event || r.slug)).join(','), refs: m.refs, live: m.live, time: m.time, competition: m.competition, statusText: m.statusText,
    teams: m.teams.map(t => ({ ...t, code: teamCode(t.name), color: teamColor(t.name) }))
  }));
  return cached;
}
// Asks all sources at the same time. onPart gets the list as soon as the first one answers.
async function listMatches(onPart) {
  let answered = 0;
  const names = order();
  const done = await Promise.allSettled(names.map(async n => {
    lists[n] = await P[n].list(getter(n));
    if (++answered < names.length && onPart) onPart(merge());
  }));
  if (answered) return merge();
  const errors = done.map(d => d.reason), limits = errors.filter(e => e.limitUntil);
  throw limits.length === errors.length ? limitError(Math.min(...limits.map(e => e.limitUntil))) : errors.find(e => !e.limitUntil);
}
const findMatch = k => { const m = cached.find(x => x.key === k); return m && { refs: { ...m.refs }, teams: m.teams, time: m.time }; };

async function refFor(n, chosen) {
  if (chosen.refs[n]) return chosen.refs[n];
  const skip = chosen.missing = chosen.missing || {};
  if (skip[n] > Date.now()) return null;
  const find = () => (lists[n] || []).find(m => same(m, chosen));
  const hit = find() || (lists[n] = await P[n].list(getter(n)), find());
  if (hit) return (chosen.refs[n] = hit.ref);
  skip[n] = Date.now() + 5 * MIN;
  return null;
}

const progress = m => [...(m.home_innings || []), ...(m.away_innings || [])].reduce((t, i) => t + toBalls(i && i.overs), 0);

async function getMatch(chosen) {
  const names = order(), now = Date.now();
  // Sources that failed a moment ago go last, so a broken one doesn't slow down every update.
  const queue = [...names.filter(n => health[n].retryAt <= now), ...names.filter(n => health[n].retryAt > now)];
  let error = null, limit = Infinity;
  const ask = async n => {
    const ref = await refFor(n, chosen);
    if (!ref) return null;
    const r = await P[n].match(ref, getter(n));
    health[n] = { fails: 0, retryAt: 0 };
    return { ...r, source: n, label: P[n].label, backup: n !== names[0] };
  };
  for (const n of queue) {
    try {
      const r = await ask(n);
      if (!r) { error = error || new Error('This match isn’t available from ' + P[n].label); continue; }
      if (n === names[0] && names.length > 1) return await notFrozen(r, chosen, names[1], ask);
      return r;
    } catch (e) {
      if (e.limitUntil) { limit = Math.min(limit, e.limitUntil); continue; }
      const h = health[n]; h.fails++; h.retryAt = Date.now() + Math.min(5 * MIN, 15_000 * 2 ** (h.fails - 1));
      error = e;
    }
  }
  if (error) { for (const n of names) health[n].retryAt = 0; throw error; } // nothing answered: probably our own connection
  throw limitError(limit);
}

// No new ball for three minutes in a live match: see whether the backup has moved on.
async function notFrozen(r, chosen, other, ask) {
  const p = progress(r.match), now = Date.now();
  if (p !== chosen.progress) { chosen.progress = p; chosen.movedAt = now; return r; }
  if (r.match.status !== 'live' || r.match.status_text || now - chosen.movedAt < 3 * MIN || now - (chosen.peekAt || 0) < 3 * MIN) return r;
  chosen.peekAt = now;
  try {
    const b = await ask(other);
    if (b && progress(b.match) > p) { health[r.source].retryAt = now + 2 * MIN; return b; }
  } catch { /* the backup can't tell us more */ }
  return r;
}

module.exports = { listMatches, cachedMatches: () => cached, findMatch, getMatch, getUsage, initUsage, setMode, sources: P };
