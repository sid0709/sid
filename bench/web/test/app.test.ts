// The app's logic on the canvas's real data: what a page shows, the runs' rows, and who may ask the API.
// `npm test`

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { allowed, engineAddress } from '../src/lib/guard.ts';
import { storedRows } from '../src/lib/rows.ts';
import type { Data, EngineRun } from '../src/lib/types.ts';
import { start, viewModel, type State } from '../src/lib/view.ts';
import { RUN_WORDS } from '../src/lib/words.ts';

const data: Data = JSON.parse(readFileSync(new URL('../src/generated/boards.json', import.meta.url), 'utf8'));
const board = (id: string) => data.boards.find((one) => one.id === id)!;

function page(patch: Partial<State> = {}, runs: EngineRun[] = []) {
  let state: State = { ...start(data), ...patch };
  const set = (next: Partial<State>) => { state = { ...state, ...next }; };
  return { view: () => viewModel(data, state, set, runs), state: () => state };
}

const run = (over: Partial<EngineRun> = {}): EngineRun => ({
  id: '20261223-1-webvoyager', suite: 'webvoyager', board: 'webvoyager', name: 'WebVoyager', state: 'done', official: true,
  started: '2026-12-23T10:00:00', judge: 'a/judge', note: {}, settings: { driving: 'a/driver' }, failed: 0, problem: '',
  progress: { done: 5, started: 5, planned: 5 },
  summary: { driving: 'a/driver', harness: 'abc', tasks: 5, scored: 5, total: 643, score: 60, cost_per_task: 0.1 }, ...over,
});

test('every table opens with its published rows and its example', () => {
  for (const one of data.boards) {
    const { view } = page({ board: one.id });
    const shown = view();
    assert.equal(shown.rows.length, one.rows.length, one.id);
    assert.ok(shown.title && shown.guide.task && shown.guide.answer, one.id);
    assert.equal(shown.families.filter((family) => family.on).length, 1, one.id);
  }
});

test('search, sort, maker, language and views behave as on the canvas', () => {
  const app = page({ board: 'bu' });
  app.view().sorts.find((option) => option.key === 'cost')!.pick();
  assert.equal(app.view().rows[0].model, 'GPT-6 Luna');
  app.view().onQuery('zzzz-nothing');
  assert.ok(app.view().empty && !app.view().isTable);
  app.view().onQuery('');
  app.view().korean();
  assert.equal(app.state().lang, 'ko');
  assert.match(app.view().about, /과제/);
  app.view().showCards();
  assert.ok(app.view().isCards && app.view().cards.length > 0);
  app.view().families.find((family) => family.key === 'WASP')!.pick();
  assert.equal(app.state().board, 'wasp');
});

test('rows are picked, compared and opened', () => {
  const app = page({ board: 'bu' });
  const [first, second] = app.view().rows;
  first.toggle();
  app.view().rows.find((row) => row.id === second.id)!.toggle();
  assert.ok(app.view().hasTray);
  app.view().compare();
  assert.equal(app.view().sheetCards.length, 2);
  app.view().close();
  app.view().rows[0].open();
  assert.equal(app.view().sheetCls, 'sheet narrow');
});

test('a partial run of Sid stands on its table without a rank, and a whole one takes its place', () => {
  const partial = page({ board: 'webvoyager' }, [run()]).view().rows.find((row) => row.row.sid)!;
  assert.deepEqual(partial.row.partial, [5, 643]);
  assert.equal(partial.rankCell, '—');
  assert.match(partial.harness, /^Sid \(sid-harness abc\)/);
  const whole = run({ summary: { ...run().summary, tasks: 643, scored: 643, score: 100 } });
  assert.equal(page({ board: 'webvoyager' }, [whole]).view().rows.find((row) => row.row.sid)!.rankCell, '1');
});

test('a table that names no size still knows a part of a set', () => {
  const some = run({ board: 'browsecomp', summary: { tasks: 5, scored: 5, total: 1266, score: 100 } });
  assert.deepEqual(storedRows([some], board('browsecomp'), 'en')[0].partial, [5, 1266]);
});

test('a run judged by another method says so and takes no rank, and one with no score has no row', () => {
  const own = run({ official: false, summary: { ...run().summary, tasks: 643, scored: 643 }, note: { en: 'Own rubric.' } });
  const [row] = storedRows([own], board('webvoyager'), 'en');
  assert.equal(row.unranked, true);
  assert.match(row.note!, /a\/judge.*Own rubric\./);
  assert.equal(storedRows([run({ summary: { scored: 0 } })], board('webvoyager'), 'en').length, 0);
});

test('only this computer asks, and only for what the engine has', () => {
  const headers = (over: Record<string, string>) => new Headers({ host: '127.0.0.1:3000', ...over });
  assert.ok(allowed('GET', headers({})));
  assert.ok(allowed('POST', headers({ 'x-sid-bench': '1', origin: 'http://127.0.0.1:3000' })));
  assert.ok(!allowed('GET', headers({ host: 'evil.example' })));
  assert.ok(!allowed('POST', headers({})));
  assert.ok(!allowed('POST', headers({ 'x-sid-bench': '1', origin: 'http://evil.example' })));
  assert.equal(engineAddress('GET', ['runs', '20261223-1-gaia']), '/api/runs/20261223-1-gaia');
  assert.equal(engineAddress('POST', ['run']), '/api/run');
  for (const path of [['runs', '..'], ['run'], ['state', 'x'], ['runs', 'a', 'b']]) assert.equal(engineAddress('GET', path), null);
});

test('both languages say the same things', () => {
  assert.deepEqual(Object.keys(RUN_WORDS.ko).sort(), Object.keys(RUN_WORDS.en).sort());
  assert.equal(RUN_WORDS.en.run('1'), 'Run 1 task');
  assert.equal(RUN_WORDS.en.run(''), 'Run all tasks');
});
