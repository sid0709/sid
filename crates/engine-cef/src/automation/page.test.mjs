import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {runInNewContext} from 'node:vm';

const script = readFileSync(new URL('./page.js', import.meta.url), 'utf8');

test('a link covered by another control has a destination but no click point', () => {
    // The target keeps its box and DOM identity while a header covers it.
    let headerBottom = 70;
    const header = {};
    const document = {
        activeElement: null,
        elementFromPoint: (_x, y) => y < headerBottom ? header : link,
    };
    const window = {document};
    document.defaultView = window;
    const link = {
        ownerDocument: document,
        isConnected: true,
        nodeType: 1,
        localName: 'a',
        href: 'https://source.example/details',
        innerText: 'Specifications',
        getRootNode: () => document,
        getBoundingClientRect: () => ({x: 20, y: 10, width: 160, height: 60}),
        getAttribute: () => null,
        hasAttribute: name => name === 'href',
        matches: () => false,
        contains: node => node === link,
    };
    const inspect = runInNewContext(`(${script})`, {
        document, window, innerWidth: 600, innerHeight: 300,
        Node: {ELEMENT_NODE: 1}, sidNodes: [null, link],
    });

    const covered = inspect('target', [1, true]);
    assert.equal(covered.covered, true);
    assert.equal(covered.x, undefined);
    assert.equal(covered.href, link.href);

    headerBottom = 45;
    const exposedEdge = inspect('target', [1, true]);
    assert.equal(exposedEdge.covered, undefined);
    assert.equal(document.elementFromPoint(exposedEdge.x, exposedEdge.y), link);
    assert(exposedEdge.y >= headerBottom && exposedEdge.y < 70);
});
