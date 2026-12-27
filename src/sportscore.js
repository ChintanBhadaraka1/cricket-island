'use strict';
// Backup source. SportScore's public API: free, no key, about 10,000 calls a day.
// It builds new data at most once a minute, so it can be 1-3 balls behind.
const BASE = process.env.ISLAND_API || 'https://sportscore.com';
const REBUILD = 61_000;

const url = path => BASE + path + '&src=cricket-island';

async function list(get) {
  const { matches = [] } = await get(url('/api/widget/matches/?sport=cricket&limit=50'));
  return matches.filter(m => m.status !== 'finished' && m.url).map(m => ({
    ref: { slug: m.url.split('/').filter(Boolean).pop() },
    live: m.status === 'live', time: m.time, popular: !!m.competition_popular, competition: m.competition || '', statusText: m.status_text || '',
    teams: ['home', 'away'].map(s => ({ name: m[s] || '?', score: m.status === 'live' ? m[s + '_score_text'] || '' : '' }))
  }));
}

async function match(ref, get) {
  const q = ref.id ? 'id=' + encodeURIComponent(ref.id) : 'slug=' + encodeURIComponent(ref.slug);
  const { match: m, updated } = await get(url('/api/widget/match/?sport=cricket&' + q));
  if (!m) throw new Error('No match data');
  if (m.id) ref.id = m.id; // a slug can be reused by the next match of a series
  const now = Date.now(), at = Math.min(Date.parse(updated || '') || now, now);
  // Ask again just after the next rebuild is due, instead of at a fixed interval.
  return { match: m, updated: at, wait: Math.min(60_000, Math.max(12_000, at + REBUILD - now)) };
}

module.exports = { label: 'SportScore', home: 'https://sportscore.com/', cap: 9000, timeout: 12_000, list, match };
