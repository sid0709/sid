// What the page shows, worked out from the data: ranks, order, search, the map's places and Sid's own rows. No DOM here.

// What is kept of a run's `results.json`. Never its tasks, answers or errors.
const SUMMARY = ['driving', 'app', 'harness', 'tasks', 'scored', 'score', 'whole', 'cost_per_task', 'median_seconds'];

function summary(run, name, when) {
  const kept = { name, when };
  for (const key of SUMMARY) if (run[key] !== undefined) kept[key] = run[key];
  return kept;
}

// One run of `bu_bench.py` as a row. A run that did not score every task of the board is not ranked.
function sidRow(run, tasks, at) {
  const scored = run.scored || 0;
  const row = {
    id: `run:${at}`,
    model: String(run.driving || '').replace(/^~/, ''),
    // A run of the app is named by its version; one of the harness alone, by the harness's commit.
    harness: run.app ? `Sid ${run.app}` : `Sid (sid-harness ${run.harness || ''})`.replace(' )', ')'),
    provider: 'sid',
    sid: true,
    run: run.name,
    score: run.score,
    cost: run.cost_per_task,
    minutes: run.median_seconds == null ? undefined : Math.round(run.median_seconds / 6) / 10,
    date: run.when,
    perfect: run.whole,
  };
  if (scored < tasks || scored < (run.tasks || 0)) row.partial = [scored, tasks];
  return row;
}

// A row in one line: its harness and its model, without what it does not have.
function title(row) {
  return [row.harness, row.model].filter((part) => part && part !== 'n/a').join(' · ');
}

// Rank by score, equal scores sharing a place. On a `lower` board the lowest score leads. A partial run, a row the
// source leaves unnumbered and every row of an `unranked` board take no rank.
function ranked(rows, { lower = false, unranked = false } = {}) {
  const counts = (row) => !unranked && !row.partial && !row.unranked;
  const scores = rows.filter(counts).map((row) => row.score);
  return rows.map((row) => ({
    ...row,
    rank: counts(row) ? 1 + scores.filter((score) => (lower ? score < row.score : score > row.score)).length : null,
  }));
}

// The rows of the maker asked for that hold the words, in the order asked for. A row without the value sorts last, and
// a row from another test than the board's stands after all of the board's own.
function shown(rows, { query = '', sort = 'best', provider = 'all', lower = false }) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const held = rows.filter((row) => {
    if (provider !== 'all' && row.provider !== provider && !row.sid) return false;
    const text = [row.model, row.harness, row.setting, row.org, row.provider, row.test].join(' ').toLowerCase();
    return words.every((word) => text.includes(word));
  });
  const best = (row) => (lower ? row.score : -row.score);
  const key = {
    best,
    cost: (row) => row.cost ?? Infinity,
    minutes: (row) => row.minutes ?? Infinity,
    date: (row) => (row.date ? -Number(row.date.replace(/-/g, '').padEnd(8, '0')) : Infinity),
    model: (row) => (row.model || '￿').toLowerCase(),
    harness: (row) => (row.harness || '￿').toLowerCase(),
  }[sort];
  const order = (a, b) => (key(a) === key(b) ? best(a) - best(b) : key(a) < key(b) ? -1 : 1);
  return held.sort((a, b) => Boolean(a.test) - Boolean(b.test) || order(a, b));
}

// Places on the map as fractions of its box: cost on a log axis from the left, score from the top.
function plotted(rows) {
  const priced = rows.filter((row) => row.cost > 0 && !row.test);
  if (priced.length < 2) return null;
  const costs = priced.map((row) => Math.log10(row.cost));
  const scores = priced.map((row) => row.score);
  const low = Math.min(...costs) - 0.12;
  const high = Math.max(...costs) + 0.12;
  const floor = Math.max(0, Math.floor((Math.min(...scores) - 5) / 10) * 10);
  const top = Math.min(100, Math.ceil((Math.max(...scores) + 5) / 10) * 10);
  const x = (cost) => (Math.log10(cost) - low) / (high - low);
  const y = (score) => 1 - (score - floor) / (top - floor);
  const step = top - floor > 50 ? 20 : 10;
  const yTicks = [];
  for (let at = floor; at <= top; at += step) yTicks.push({ at, y: y(at) });
  const xTicks = [0.01, 0.1, 0.2, 0.5, 1, 2, 5, 10].filter((at) => Math.log10(at) >= low && Math.log10(at) <= high)
    .map((at) => ({ at, x: x(at) }));
  return { xTicks, yTicks, points: priced.map((row) => ({ row, x: x(row.cost), y: y(row.score) })) };
}

function money(cost) {
  if (cost == null) return '';
  // A third place only where two would show nothing.
  return `$${cost.toFixed(cost > 0 && cost < 0.01 ? 3 : 2)}`;
}

if (typeof module !== 'undefined') module.exports = { summary, sidRow, title, ranked, shown, plotted, money, SUMMARY };
