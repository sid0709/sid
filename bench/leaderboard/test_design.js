// Runs a generated artboard's script against a stand-in for the canvas's runtime and fills its template by hand: every
// `{{hole}}` must have a value and every handler must be a function. No browser is opened.

const assert = require('node:assert');
const fs = require('node:fs');
const vm = require('node:vm');
const { summary, sidRow, title, ranked, shown, plotted } = require('./model.js');

const sample = [
  { model: 'A', harness: 'h', score: 80, cost: 2, provider: 'openai' },
  { model: 'B', harness: 'h', score: 75, cost: 0.2, provider: 'google' },
  { model: 'C', harness: 'h', score: 75, provider: 'openai' },
  { model: 'Own', harness: 'h', score: 90, unranked: true },
  { model: 'Sid', harness: 'sid', score: 99, partial: [3, 180], cost: 0.1, date: '2026-12-23', sid: true },
];
const names = (rows) => rows.map((row) => row.model);
assert.deepStrictEqual(ranked(sample).map((row) => row.rank), [1, 2, 2, null, null]);
assert.deepStrictEqual(ranked(sample.slice(0, 3), { lower: true }).map((row) => row.rank), [3, 1, 1]);
assert.deepStrictEqual(ranked(sample.slice(0, 3), { unranked: true }).map((row) => row.rank), [null, null, null]);
assert.deepStrictEqual(names(shown(sample, { sort: 'cost' })), ['Sid', 'B', 'A', 'Own', 'C']);
assert.deepStrictEqual(names(shown(sample, { provider: 'openai' })), ['Sid', 'A', 'C']);
assert.deepStrictEqual(names(shown(sample.slice(0, 3), { lower: true })), ['B', 'C', 'A']);
assert.strictEqual(plotted([sample[2], sample[3]]), null);
assert.deepStrictEqual(names(shown([{ ...sample[0], score: 99, test: 'other' }, sample[1]], {})), ['B', 'A']);
assert.strictEqual(title({ harness: 'BrowserCode', model: 'GPT' }), 'BrowserCode · GPT');
assert.strictEqual(title({ harness: 'n/a', model: 'Detector' }), 'Detector');

const run = { driving: '~x/y', tasks: 3, scored: 3, score: 66.7, median_seconds: 90, results: [{ error: 'SECRET' }] };
assert.ok(!JSON.stringify(summary(run, 'r.json', '2026-12-23')).includes('SECRET'));
assert.deepStrictEqual(sidRow(run, 180, 0).partial, [3, 180]);
assert.strictEqual(sidRow({ ...run, tasks: 200, scored: 200 }, 180, 0).partial, undefined);
assert.ok(sidRow({ ...run, tasks: 200, scored: 190 }, 180, 0).partial);
assert.deepStrictEqual([sidRow(run, 180, 0).minutes, sidRow(run, 180, 0).model], [1.5, 'x/y']);
assert.strictEqual(sidRow(run, 180, 0).harness, 'Sid (sid-harness)');
assert.strictEqual(sidRow({ ...run, harness: 'v1' }, 180, 0).harness, 'Sid (sid-harness v1)');

const html = fs.readFileSync(process.argv[2], 'utf8');
const script = html.slice(html.indexOf('data-dc-script'), html.lastIndexOf('</script>'));
const code = script.slice(script.indexOf('>\n') + 2);
const body = html.slice(html.indexOf('</helmet>') + 9, html.indexOf('</x-dc>'));

// The template as a tree of elements and text.
const root = { tag: 'root', attributes: {}, children: [] };
const stack = [root];
const VOID = new Set(['input', 'br', 'img', 'meta', 'link']);
for (const [, closing, tag, attributes, text] of body.matchAll(/<(\/?)([a-zA-Z][\w-]*)((?:\s+[\w$:-]+(?:="[^"]*")?)*)\s*\/?>|([^<]+)/g)) {
  const top = stack[stack.length - 1];
  if (text !== undefined) top.children.push({ text });
  else if (closing) assert.strictEqual(stack.pop().tag, tag, `</${tag}> closes another element`);
  else {
    const node = { tag, attributes: Object.fromEntries([...attributes.matchAll(/([\w$:-]+)="([^"]*)"/g)].map((m) => [m[1], m[2]])), children: [] };
    top.children.push(node);
    if (!VOID.has(tag)) stack.push(node);
  }
}
assert.strictEqual(stack.length, 1, 'an element is left open');

const HOLE = /\{\{\s*([\w.$]+)\s*\}\}/g;
function value(path, scope) {
  const found = path.split('.').reduce((from, key) => (from == null ? undefined : from[key]), scope);
  assert.ok(found !== undefined && found !== null && !Number.isNaN(found), `{{ ${path} }} has no value`);
  return found;
}
const filled = (text, scope) => text.replace(HOLE, (_, path) => String(value(path, scope)));

// What the template writes for these values, and the handlers it wires up.
function render(node, scope, out) {
  if (node.text !== undefined) return void out.text.push(filled(node.text, scope));
  const whole = (name) => value(node.attributes[name].replace(HOLE, '$1'), scope);
  if (node.tag === 'sc-if') { if (!whole('value')) return; }
  else if (node.tag === 'sc-for') {
    for (const item of whole('list')) node.children.forEach((child) => render(child, { ...scope, [node.attributes.as]: item }, out));
    return;
  } else {
    for (const [name, raw] of Object.entries(node.attributes)) {
      if (name.startsWith('on')) {
        const handler = whole(name);
        assert.strictEqual(typeof handler, 'function', `${name} is not a function`);
        out.handlers.push({ name, handler, attributes: node.attributes, scope });
      } else filled(raw, scope);
    }
  }
  node.children.forEach((child) => render(child, scope, out));
}

class DCLogic {
  constructor() { this.props = {}; }
  setState(patch) { this.state = { ...this.state, ...patch }; }
}
const store = new Map();
const context = vm.createContext({
  DCLogic,
  matchMedia: () => ({ matches: false }),
  localStorage: { getItem: (key) => store.get(key) ?? null, setItem: (key, kept) => store.set(key, kept) },
});
const Component = vm.runInContext(`${code}\n;Component`, context);
const data = vm.runInContext('DATA', context);
const component = new Component();
component.componentDidMount();
const draw = () => {
  const out = { text: [], handlers: [] };
  root.children.forEach((child) => render(child, component.renderVals(), out));
  return { ...out, words: out.text.join(' ') };
};

// The table is what opens first.
assert.strictEqual(component.state.view, 'table');
const vals = () => component.renderVals();

for (const lang of ['en', 'ko']) {
  lang === 'ko' ? vals().korean() : vals().english();
  for (const board of data.boards) {
    component.go(board.id);
    for (const view of ['table', 'cards']) {
      component.setState({ view });
      const page = draw();
      const first = vals().rows[0];
      assert.ok(page.words.includes(first.model) && page.words.includes(first.harness), `${board.id} ${lang} ${view}: no model and harness`);
      assert.ok(page.words.includes(vals().guide.task), `${board.id} ${lang}: no example task`);
      assert.ok(page.words.includes(vals().guide.answer), `${board.id} ${lang}: no result for it`);
      vals().toggleMap();
      draw();
      vals().toggleMap();
    }
    // Open a row, then compare two.
    const [one, two] = vals().cards;
    one.open();
    assert.ok(draw().words.includes(vals().t.openSource));
    vals().close();
    one.toggle();
    if (two) two.toggle();
    vals().compare();
    assert.ok(draw().words.includes(vals().t.compareOn));
    vals().clearPicked();
  }
}
vals().english();

// The sort menu opens, holds every order, and closes on a choice and on Escape.
component.go('bu');
component.setState({ view: 'table' });
vals().toggleMenu();
assert.ok(draw().words.includes('Lowest cost'));
vals().sorts.find((option) => option.label === 'Lowest cost').pick();
assert.deepStrictEqual([component.state.sort, component.state.menu], ['cost', false]);
assert.strictEqual(vals().rows[0].model, 'GPT-6 Luna');
vals().toggleMenu();
vals().menuKey({ key: 'Escape' });
assert.strictEqual(component.state.menu, false);
component.setState({ sort: 'best' });

// A maker's own result wears its chip in the benchmark's table, and one from another test comes after the board's own.
component.go('bu');
const listed = vals().rows;
// The rows come from the page's own realm, so they are compared as text.
assert.strictEqual(listed.slice(-2).map((row) => [row.harness, row.selfChip, row.testChip, row.rankCell].join('|')).join(' '),
  'Aside|Self-measured|BU Bench V1|— Aside|Self-measured|BU Bench V1|—');
assert.ok(draw().words.includes('Self-measured'));
listed[listed.length - 1].open();
assert.strictEqual(vals().sheetSource, 'https://github.com/at-inc/aside-benchmarks');
vals().close();

// A run added by hand stands on the first board, and can be taken off again.
const added = draw().handlers.find((one) => one.attributes.type === 'file');
const file = { name: 'results.json', lastModified: 0, text: async () => JSON.stringify(run) };
added.handler({ target: { files: [file], value: '' } });
setTimeout(() => {
  component.setState({ query: 'sid-harness' });
  const [mine] = vals().rows;
  assert.deepStrictEqual([mine.model, mine.harness, mine.rankCell], ['x/y', 'Sid (sid-harness)', '—']);
  assert.ok(draw().words.includes('Sid (sid-harness)'));
  assert.ok(mine.detail.includes('3 of 180 tasks scored'));
  assert.ok(!draw().words.includes('SECRET') && ![...store.values()].join('').includes('SECRET'));
  mine.open();
  assert.ok(vals().canRemove);
  vals().removeRun();
  assert.strictEqual(vals().rows.length, 0);
}, 10);
