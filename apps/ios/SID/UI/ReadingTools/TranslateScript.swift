import Foundation

/// The page script of translation. It lists the text of the page in pieces (the text on the screen and below it first), takes the
/// translated pieces back into the same places, and keeps the original of each, so "Show original" gives the page back as it was.
/// It is sent to the page when a translation is asked for.
enum TranslateScript {
    static let sample = "return window.__sidTr.sample();"
    /// `limit`: how many pieces to give back at most.
    static let collect = "return window.__sidTr.collect(limit);"
    /// `items`: a list of `{i, t}`: the place of a piece and its translation.
    static let apply = "return window.__sidTr.apply(items);"
    static let restore = "return window.__sidTr.restore();"

    static let source = #"""
    (function () {
      if (window.__sidTr) return;
      var SKIP = {SCRIPT:1,STYLE:1,NOSCRIPT:1,TEXTAREA:1,CODE:1,PRE:1,KBD:1,SAMP:1,SVG:1,INPUT:1,SELECT:1,OPTION:1,TEMPLATE:1};
      var nodes = [], originals = new Map(), scanned = false, next = 0;

      function eligible(node) {
        var v = node.nodeValue;
        if (!v || v.trim().length < 2 || !/\p{L}/u.test(v)) return false;
        var p = node.parentElement;
        if (!p) return false;
        for (var el = p; el; el = el.parentElement) {
          if (SKIP[el.tagName] || el.isContentEditable) return false;
          if (el.getAttribute && el.getAttribute('translate') === 'no') return false;
          if (el.classList && el.classList.contains('notranslate')) return false;
        }
        return p.getClientRects().length > 0;
      }
      function scan() {
        var walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
        var below = [], above = [], node;
        while ((node = walker.nextNode())) {
          if (!eligible(node)) continue;
          (node.parentElement.getBoundingClientRect().bottom >= 0 ? below : above).push(node);
        }
        nodes = below.concat(above);
        next = 0;
        scanned = true;
      }

      window.__sidTr = {
        sample: function () {
          var text = (document.body ? document.body.innerText : '') || '';
          return { text: text.replace(/\s+/g, ' ').slice(0, 1500), lang: document.documentElement.lang || '' };
        },
        collect: function (limit) {
          if (!scanned) scan();
          var items = [];
          while (next < nodes.length && items.length < limit) {
            var i = next++, node = nodes[i];
            if (node.isConnected) items.push({ i: i, t: node.nodeValue.trim() });
          }
          return { items: items, left: nodes.length - next };
        },
        apply: function (items) {
          items.forEach(function (item) {
            var node = nodes[item.i];
            if (!node || !node.isConnected) return;
            var old = node.nodeValue;
            if (!originals.has(node)) originals.set(node, old);
            node.nodeValue = old.match(/^\s*/)[0] + item.t + old.match(/\s*$/)[0];
          });
          return { done: originals.size };
        },
        restore: function () {
          originals.forEach(function (value, node) { if (node.isConnected) node.nodeValue = value; });
          originals.clear();
          nodes = [];
          scanned = false;
          next = 0;
          return { ok: true };
        }
      };
    })();
    """#
}
