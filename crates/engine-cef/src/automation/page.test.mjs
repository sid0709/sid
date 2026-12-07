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

test('paste replaces only the identified, focused field and verifies its value', async () => {
    let selected = false;
    const editor = {
        localName: 'input',
        type: 'text',
        isConnected: true,
        value: 'Old title',
        getRootNode: () => document,
        getAttribute: name => name === 'aria-label' ? 'Title' : null,
        hasAttribute: () => false,
        select: () => { selected = true; },
        dispatchEvent: () => true,
    };
    const document = {
        activeElement: editor,
        getSelection: () => null,
        createElement: localName => ({
            localName,
            children: [],
            append(node) { this.children.push(node); },
        }),
        execCommand(command, _show, value) {
            assert.equal(command, 'insertText');
            assert.equal(selected, true);
            editor.value = value;
        },
    };
    editor.ownerDocument = document;
    const paste = runInNewContext(`(${script})`, {
        document, window: {document}, sidNodes: [null, editor],
        DataTransfer: class { setData() {} },
        ClipboardEvent: class {},
        setTimeout: fn => fn(),
    });
    const result = await paste('paste', {
        target: {id: 1, role: 'textbox', name: 'Title'}, text: 'New title', table: [], replace: true,
    });
    assert.equal(result.ok, true);
    assert.equal(editor.value, 'New title');
    const denied = await paste('paste', {
        target: {id: 1, role: 'textbox', name: 'Other field'}, text: 'Wrong title', table: [], replace: true,
    });
    assert.equal(denied.ok, false);
    assert.equal(editor.value, 'New title');
});

test('a table paste uses HTML and requires a rendered table on readback', async () => {
    let generatedTable;
    let accepted = true;
    const rendered = [];
    const surface = {
        innerText: '',
        querySelectorAll: () => rendered,
    };
    const editor = {
        isContentEditable: true,
        contains(node) { return node === this; },
        closest: () => surface,
        dispatchEvent(event) {
            assert.match(event.clipboardData.data.get('text/html'), /<table>/);
            assert.equal(event.clipboardData.data.get('text/plain'), 'Findings\nItem\tPrice\nOne\t10');
            surface.innerText += 'Findings Item Price One 10';
            if (accepted) rendered.push(generatedTable);
            return false;
        },
    };
    const document = {
        activeElement: editor,
        getSelection: () => ({anchorNode: editor}),
        createElement(localName) {
            if (localName === 'table') {
                const rows = [];
                generatedTable = {
                    localName, rows,
                    createTBody: () => ({
                        insertRow() {
                            const row = {cells: [], append(cell) { this.cells.push(cell); }};
                            rows.push(row);
                            return row;
                        },
                    }),
                };
                return generatedTable;
            }
            return {
                localName, children: [],
                append(node) { this.children.push(node); },
                get innerHTML() { return this.children.map(node => '<' + node.localName + '>').join(''); },
                get innerText() { return this.textContent; },
            };
        },
    };
    editor.ownerDocument = document;
    const paste = runInNewContext(`(${script})`, {
        document, window: {document},
        DataTransfer: class {
            data = new Map();
            setData(type, value) { this.data.set(type, value); }
        },
        ClipboardEvent: class { constructor(_, options) { Object.assign(this, options); } },
        setTimeout: fn => fn(),
    });
    const contents = {text: 'Findings', table: [['Item', 'Price'], ['One', '10']]};
    assert.equal((await paste('paste', contents)).ok, true);
    accepted = false;
    assert.equal((await paste('paste', contents)).ok, false);
});
