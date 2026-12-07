// The Chrome Web Store prints "Chrome" on its install button for every browser. Sid's pages say its
// own name instead, as Brave's say Brave: "Add to Chrome" is "Add to Sid" and "Remove from Chrome"
// is "Remove from Sid" ("Sid에 추가" and "Sid에서 삭제" in the Korean Store). Only those labels change,
// and only on the Store's own addresses; what a site is told (the user agent) is not touched.
//
// The Store draws its pages in one document and some of its words inside shadow roots, so the words
// are looked for again in whatever is added or changed, in every root the page makes (an open one
// is found by looking, a closed one when `attachShadow` makes it). What was changed is kept to be
// given back (`window.__sidStoreWords.stop()`), which the agent's runs do.
(function (scope) {
    'use strict';
    var NAME = 'Sid';

    // The new text of a label that names Chrome, or null for any other text. The whole text of the
    // label is matched, not a word in a sentence: "Chrome Web Store" and a page's own words stay.
    function swapLabel(value) {
        if (typeof value !== 'string' || value.length > 40) { return null; }
        var text = value.trim();
        if (/^(Add to|Remove from)\s+Chrome$/.test(text)) {
            return value.replace(/Chrome(\s*)$/, NAME + '$1');
        }
        if (/^Chrome(에 추가|에서 삭제)$/.test(text)) {
            return value.replace(/^(\s*)Chrome/, '$1' + NAME);
        }
        return null;
    }

    if (scope.__sidStoreTest) { scope.__sidStoreTest.swapLabel = swapLabel; }

    var here = scope.location;
    var onStore = !!here && (here.hostname === 'chromewebstore.google.com' ||
        (here.hostname === 'chrome.google.com' && here.pathname.indexOf('/webstore') === 0));
    if (!onStore || !scope.document || Object.prototype.hasOwnProperty.call(scope, '__sidStoreWords')) {
        return;
    }

    var TEXT_NODE = 3;
    var ELEMENT_NODE = 1;
    var SHOW_TEXT = 4;
    var LABELLED = ['aria-label', 'title'];
    // [node or element, attribute or null, the text before the change, the text after it]
    var changed = [];
    var watched = [];
    var observer = null;
    var swaps = 0;

    // What the script did, for Sid's diagnostics log: the engine hears the console lines that begin
    // with `__sid:` and keeps the page's own console out of it.
    function report(what) {
        try { scope.console.debug('__sid:store ' + what); } catch (error) { /* no console to tell */ }
    }

    function swapText(node) {
        var next = swapLabel(node.nodeValue);
        if (next !== null && next !== node.nodeValue) {
            changed.push([node, null, node.nodeValue, next]);
            node.nodeValue = next;
            swaps++;
        }
    }

    function swapAttributes(element) {
        for (var index = 0; index < LABELLED.length; index++) {
            var name = LABELLED[index];
            var value = element.getAttribute(name);
            var next = value === null ? null : swapLabel(value);
            if (next !== null && next !== value) {
                changed.push([element, name, value, next]);
                element.setAttribute(name, next);
                swaps++;
            }
        }
    }

    // A root (the document, a shadow root) and everything in it, and the open shadow roots under it.
    function sweep(root) {
        if (root.nodeType === TEXT_NODE) { swapText(root); return; }
        if (root.nodeType === ELEMENT_NODE) { swapAttributes(root); }
        var walker = scope.document.createTreeWalker(root, SHOW_TEXT);
        for (var node = walker.nextNode(); node; node = walker.nextNode()) { swapText(node); }
        var elements = root.querySelectorAll ? root.querySelectorAll('*') : [];
        if (root.nodeType === ELEMENT_NODE && root.shadowRoot) { watch(root.shadowRoot); }
        for (var at = 0; at < elements.length; at++) {
            swapAttributes(elements[at]);
            if (elements[at].shadowRoot) { watch(elements[at].shadowRoot); }
        }
    }

    function watch(root) {
        if (watched.indexOf(root) !== -1) { return; }
        watched.push(root);
        observer.observe(root, { childList: true, subtree: true, characterData: true });
        sweep(root);
    }

    function changes(records) {
        for (var index = 0; index < records.length; index++) {
            var record = records[index];
            if (record.type === 'characterData') {
                swapText(record.target);
            } else {
                for (var added = 0; added < record.addedNodes.length; added++) { sweep(record.addedNodes[added]); }
            }
        }
    }

    observer = new scope.MutationObserver(changes);

    // A shadow root made from now on is watched as it is made, closed or not.
    var attach = scope.Element && scope.Element.prototype.attachShadow;
    if (attach) {
        scope.Element.prototype.attachShadow = function (init) {
            var root = attach.call(this, init);
            try { watch(root); } catch (error) { /* a root that cannot be watched keeps the Store's words */ }
            return root;
        };
    }

    watch(scope.document);

    report('installed, ' + swaps + ' swapped at once');
    if (typeof scope.setTimeout === 'function') {
        scope.setTimeout(function () { report(swaps + ' swapped after 1 s'); }, 1000);
        scope.setTimeout(function () { report(swaps + ' swapped after 4 s'); }, 4000);
    }

    Object.defineProperty(scope, '__sidStoreWords', {
        configurable: true,
        value: function stop() {
            observer.disconnect();
            if (attach) { scope.Element.prototype.attachShadow = attach; }
            for (var index = changed.length - 1; index >= 0; index--) {
                var entry = changed[index];
                var current = entry[1] === null ? entry[0].nodeValue : entry[0].getAttribute(entry[1]);
                if (current !== entry[3]) { continue; }
                if (entry[1] === null) { entry[0].nodeValue = entry[2]; } else { entry[0].setAttribute(entry[1], entry[2]); }
            }
            changed = [];
            watched = [];
            delete scope.__sidStoreWords;
        }
    });
})(typeof window !== 'undefined' ? window : globalThis);
