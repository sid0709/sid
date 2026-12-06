// Checks store_words.js with a small made-up DOM, under Node: node store_words_check.js <store_words.js>.
// Run by the unit test `the_store_script_swaps_the_words` when `node` is installed.
'use strict';
const fs = require('fs');
const vm = require('vm');
const assert = require('assert');

const source = fs.readFileSync(process.argv[2], 'utf8');

class Node {
    constructor(type) { this.nodeType = type; this.childNodes = []; this.parentNode = null; }
    append(child) { child.parentNode = this; this.childNodes.push(child); notify(child, this); return child; }
}
class Text extends Node {
    constructor(value) { super(3); this.nodeValue = value; }
    set data(value) { this.nodeValue = value; changed(this); }
}
class ShadowRoot extends Node {
    constructor() { super(11); }
    querySelectorAll() { return descendants(this); }
}
class Element extends Node {
    constructor(tag) { super(1); this.tag = tag; this.attrs = {}; this.shadowRoot = null; this.closed = null; }
    getAttribute(name) { return name in this.attrs ? this.attrs[name] : null; }
    setAttribute(name, value) { this.attrs[name] = value; }
    attachShadow(init) {
        const root = new ShadowRoot();
        if (init.mode === 'open') { this.shadowRoot = root; } else { this.closed = root; }
        return root;
    }
    querySelectorAll() { return descendants(this); }
}
function descendants(root) {
    const found = [];
    (function walk(node) {
        for (const child of node.childNodes) {
            if (child.nodeType === 1) { found.push(child); }
            walk(child);
        }
    })(root);
    return found;
}

// The records a MutationObserver would be given, kept until `flush`.
let pending = [];
const observers = [];
class MutationObserver {
    constructor(callback) { this.callback = callback; this.targets = []; this.live = true; observers.push(this); }
    observe(target) { this.targets.push(target); }
    disconnect() { this.live = false; }
}
function watched(node) {
    return observers.some((o) => o.live && o.targets.some((t) => {
        for (let at = node; at; at = at.parentNode) { if (at === t) { return true; } }
        return false;
    }));
}
function notify(child, parent) {
    if (watched(parent)) { pending.push({ type: 'childList', target: parent, addedNodes: [child] }); }
}
function changed(node) {
    if (watched(node)) { pending.push({ type: 'characterData', target: node, addedNodes: [] }); }
}
function flush() {
    const records = pending;
    pending = [];
    for (const o of observers) { if (o.live) { o.callback(records); } }
}

function page(hostname, pathname, build) {
    const document = new Node(9);
    document.createTreeWalker = (root) => {
        const texts = [];
        (function walk(node) {
            for (const child of node.childNodes) {
                if (child.nodeType === 3) { texts.push(child); }
                walk(child);
            }
        })(root);
        let at = 0;
        return { nextNode: () => texts[at++] || null };
    };
    document.querySelectorAll = () => descendants(document);
    const scope = {
        __sidStoreTest: {},
        location: { hostname, pathname },
        document, Element, MutationObserver,
    };
    scope.window = scope;
    if (build) { build(document); }
    vm.runInNewContext(source, scope);
    return scope;
}

const labels = page('example.org', '/').__sidStoreTest.swapLabel;
// Only the whole text of a label names Chrome.
assert.strictEqual(labels('Add to Chrome'), 'Add to Sid');
assert.strictEqual(labels('  Remove from Chrome '), '  Remove from Sid ');
assert.strictEqual(labels('Add to Chrome'), 'Add to Sid');
assert.strictEqual(labels('Chrome에 추가'), 'Sid에 추가');
assert.strictEqual(labels('Chrome에서 삭제'), 'Sid에서 삭제');
assert.strictEqual(labels('Chrome Web Store'), null);
assert.strictEqual(labels('Add to Chromebook'), null);
assert.strictEqual(labels('Switch to Chrome to install extensions'), null);
assert.strictEqual(labels('Add to Sid'), null);
assert.strictEqual(labels('Add to Chrome and then some more words that make a sentence'), null);
assert.strictEqual(labels(42), null);

// Not on the Store, nothing is watched.
page('example.org', '/');
assert.strictEqual(observers.length, 0);
page('chrome.google.com', '/other');
assert.strictEqual(observers.length, 0);

// On the Store, words that are there when the script runs are swapped at once, in an open root too.
let there = {};
const loaded = page('chromewebstore.google.com', '/detail/x/abc', (document) => {
    const header = document.append(new Element('header'));
    there.header = header.append(new Text('Chrome Web Store'));
    const button = document.append(new Element('button'));
    button.attrs['aria-label'] = 'Add to Chrome';
    button.attrs.title = 'Learn more about Chrome';
    there.button = button;
    there.label = button.append(new Text('Add to Chrome'));
    const host = document.append(new Element('card'));
    there.inner = host.attachShadow({ mode: 'open' }).append(new Element('span')).append(new Text('Chrome에 추가'));
});
assert.strictEqual(typeof loaded.__sidStoreWords, 'function');
assert.strictEqual(there.label.nodeValue, 'Add to Sid');
assert.strictEqual(there.button.attrs['aria-label'], 'Add to Sid');
assert.strictEqual(there.button.attrs.title, 'Learn more about Chrome');
assert.strictEqual(there.inner.nodeValue, 'Sid에 추가');
assert.strictEqual(there.header.nodeValue, 'Chrome Web Store');
// A second run in the same page does nothing more.
const count = observers.length;
vm.runInNewContext(source, loaded);
assert.strictEqual(observers.length, count);

// Words that arrive later are swapped when the observer is told, in a root the page makes too.
const document = loaded.document;
const added = document.append(new Element('button')).append(new Text('Remove from Chrome'));
const lateHost = document.append(new Element('late'));
const closed = lateHost.attachShadow({ mode: 'closed' });
const lateText = closed.append(new Text('Remove from Chrome'));
const openHost = document.append(new Element('later'));
const openRoot = openHost.attachShadow({ mode: 'open' });
const openText = openRoot.append(new Element('b')).append(new Text('Chrome에서 삭제'));
flush();
assert.strictEqual(added.nodeValue, 'Remove from Sid');
assert.strictEqual(lateText.nodeValue, 'Remove from Sid');
assert.strictEqual(openText.nodeValue, 'Sid에서 삭제');

// The Store writes its own words again: they are swapped again.
there.label.data = 'Add to Chrome';
flush();
assert.strictEqual(there.label.nodeValue, 'Add to Sid');

// Stopping gives the Store's own words back, and what the page wrote itself is left alone.
const written = document.append(new Element('p')).append(new Text('Add to Chrome'));
flush();
assert.strictEqual(written.nodeValue, 'Add to Sid');
written.nodeValue = 'something the page wrote';
loaded.__sidStoreWords();
assert.strictEqual(loaded.__sidStoreWords, undefined);
assert.strictEqual(there.label.nodeValue, 'Add to Chrome');
assert.strictEqual(there.button.attrs['aria-label'], 'Add to Chrome');
assert.strictEqual(there.inner.nodeValue, 'Chrome에 추가');
assert.strictEqual(added.nodeValue, 'Remove from Chrome');
assert.strictEqual(lateText.nodeValue, 'Remove from Chrome');
assert.strictEqual(written.nodeValue, 'something the page wrote');
// And a root made after stopping is not watched.
const after = document.append(new Element('after')).attachShadow({ mode: 'closed' });
assert.strictEqual(after.childNodes.length, 0);

console.log('store words: ok');
