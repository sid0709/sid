// A small run of annotate.js against a toy DOM: node crates/engine-cef/src/automation/annotate.test.mjs
// It checks the reading of a page's text, the offsets that come back to the page as ranges, the
// anchor of a selection and the painting, not Chromium. Run by hand; nothing in the build uses it.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import vm from 'node:vm';

class Node_ {
  constructor(type) { this.nodeType = type; this.childNodes = []; this.parentNode = null; }
  append(...nodes) { for (const node of nodes) { node.parentNode = this; this.childNodes.push(node); } }
  get parentElement() { return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null; }
}
class Text_ extends Node_ { constructor(data) { super(3); this.data = data; } }
class Element_ extends Node_ {
  constructor(tag, display = 'inline') {
    super(1);
    this.tagName = tag.toUpperCase(); this.localName = tag; this.display = display; this.visibility = 'visible';
    this.style = {};
  }
}
const el = (tag, display, ...children) => { const element = new Element_(tag, display); element.append(...children.map((c) => typeof c === 'string' ? new Text_(c) : c)); return element; };

class Range_ {
  constructor() { this.startContainer = null; this.startOffset = 0; this.endContainer = null; this.endOffset = 0; }
  setStart(node, offset) { this.startContainer = node; this.startOffset = offset; }
  setEnd(node, offset) { this.endContainer = node; this.endOffset = offset; }
  get collapsed() { return this.startContainer === this.endContainer && this.startOffset === this.endOffset; }
  intersectsNode(node) { return order.indexOf(node) >= order.indexOf(this.startContainer) && order.indexOf(node) <= order.indexOf(this.endContainer); }
  getClientRects() { return []; }
  toString() { return ''; }
}

// The page: a heading, a paragraph with bold and a line break, a hidden part and a list.
const body = el('body', 'block',
  el('h1', 'block', 'Hello   world'),
  el('p', 'block', 'The quick ', el('b', 'inline', 'brown'), ' fox', el('br', 'inline'), 'jumps over'),
  el('div', 'none', 'never shown'),
  el('ul', 'block', el('li', 'list-item', 'one'), el('li', 'list-item', 'two')),
  el('script', 'none', 'var x = 1;'));
const html = el('html', 'block', body);
const order = [];
(function collect(node) { if (node.nodeType === 3) order.push(node); node.childNodes.forEach(collect); })(html);

const highlights = new Map();
let selection = null;
const sandbox = {
  document: {
    body, documentElement: html, head: null, adoptedStyleSheets: [],
    getElementById: () => null, createElement: (tag) => new Element_(tag), addEventListener() {},
  },
  getComputedStyle: (node) => ({display: node.display, visibility: node.visibility}),
  MutationObserver: class { observe() {} takeRecords() { return []; } },
  Range: Range_,
  Highlight: class { constructor(...ranges) { this.ranges = ranges; } },
  CSS: {highlights},
  CSSStyleSheet: class { replaceSync() {} },
  getSelection: () => selection,
  requestAnimationFrame: (fn) => setTimeout(fn, 0),
  AbortController, setTimeout, clearTimeout, innerWidth: 800, innerHeight: 600,
};
sandbox.globalThis = sandbox;
vm.createContext(sandbox);
const source = readFileSync(fileURLToPath(new URL('./annotate.js', import.meta.url)), 'utf8');
// What comes back is plain data; it is copied out of the page's realm so that it compares as such.
const run = (command, arg) => {
  const answer = vm.runInContext(`JSON.stringify((${source})(${JSON.stringify(command)}, ${JSON.stringify(arg ?? null)}))`, sandbox);
  return answer === undefined ? undefined : JSON.parse(answer);
};

// The text of the page: white space collapsed, a space between blocks and at a line break, the
// hidden part and the script left out.
const {text, version} = run('text');
assert.equal(text, 'Hello world The quick brown fox jumps over one two');
assert.equal(typeof version, 'number');

// A selection of "brown fox": its anchor is read from the text, with what is around it.
const textNode = (data) => order.find((node) => node.data === data);
const range = new Range_();
range.setStart(textNode('brown'), 1);
range.setEnd(textNode(' fox'), 2);
selection = {rangeCount: 1, isCollapsed: false, getRangeAt: () => range};
const anchor = run('anchor');
assert.equal(anchor.exact, 'rown f');
assert.equal(anchor.prefix, 'Hello world The quick b');
assert.equal(anchor.suffix, 'ox jumps over one two');

// Painted: offsets in that text come back as ranges in the page, across the bold element.
const start = text.indexOf('quick');
const end = text.indexOf('fox') + 3;
let result = run('paint', {version, items: [{id: 5, start, end, color: 'green', note: ''}]});
assert.deepEqual({ok: result.ok, painted: result.painted}, {ok: true, painted: 1});
const painted = highlights.get('sid-hl-green');
assert.equal(painted.ranges.length, 1);
const made = painted.ranges[0];
assert.equal(made.startContainer.data, 'The quick ');
assert.equal(made.startOffset, 4);
assert.equal(made.endContainer.data, ' fox');
assert.equal(made.endOffset, 4);

// A highlight over a space between blocks starts at the next text and ends at the previous.
const across = run('paint', {version, items: [{id: 6, start: text.indexOf('world'), end: text.indexOf('The') + 3, color: 'pink', note: 'n'}]});
assert.equal(across.ok, true);
const crossing = highlights.get('sid-hl-pink-note').ranges[0];
assert.equal(crossing.startContainer.data, 'Hello   world');
assert.equal(crossing.startOffset, 8);
assert.equal(crossing.endContainer.data, 'The quick ');
assert.equal(crossing.endOffset, 3);
// The first paint's colour is gone when the next one replaces it.
assert.equal(highlights.has('sid-hl-green'), false);

// A page that changed since the text was read is told so, and an unknown colour is yellow.
assert.deepEqual(run('paint', {version: version + 1, items: []}), {ok: false, stale: true});
run('paint', {version, items: [{id: 7, start: 0, end: 5, color: 'orange', note: ''}]});
assert.equal(highlights.get('sid-hl-yellow').ranges.length, 1);

// Jumping finds a painted highlight; clearing takes them all away.
assert.equal(run('jump', 7), true);
assert.equal(run('jump', 99), false);
assert.equal(run('poll'), null);
run('clear');
assert.equal([...highlights.keys()].filter((name) => name !== 'sid-hl-flash').length, 0);
console.log('annotate.js: ok');
