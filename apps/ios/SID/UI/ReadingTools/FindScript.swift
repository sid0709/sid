import Foundation

/// Find in page with a count. The page script looks for the words in the page's text (a match may run over the edge of an
/// element: `hel<b>lo</b>`), marks every match with the CSS Custom Highlight API (no change to the page's own elements), colours
/// the one the person is at and scrolls to it. Where the page cannot do that (iOS before 17.2) it says so and the app falls
/// back to WebKit's own find, which has no count. The script is sent to the page when a search is made (no page pays for it
/// before): `PageController.call(FindScript.source + FindScript.find, ["query": ..., "back": ...])`.
enum FindScript {
    /// What runs after the source: `query` and `back` are the call's arguments.
    static let find = "return window.__sidFind ? window.__sidFind.find(query, back) : null;"
    static let clear = "if (window.__sidFind) window.__sidFind.clear(); return null;"

    static let source = #"""
    (function () {
      if (window.__sidFind) return;
      var MAX = 1000;
      var INLINE = {A:1,ABBR:1,B:1,BDI:1,BDO:1,CITE:1,CODE:1,DFN:1,EM:1,FONT:1,I:1,KBD:1,LABEL:1,MARK:1,Q:1,S:1,SAMP:1,SMALL:1,SPAN:1,STRONG:1,SUB:1,SUP:1,TIME:1,U:1,VAR:1,WBR:1};
      var SKIP = {SCRIPT:1,STYLE:1,NOSCRIPT:1,TEXTAREA:1,TEMPLATE:1,OPTION:1,SELECT:1};
      var supported = !!(window.CSS && CSS.highlights && typeof Highlight === 'function');
      var state = { query: '', ranges: [], index: -1, capped: false };
      var styled = false;

      function style() {
        if (styled) return;
        styled = true;
        var el = document.createElement('style');
        el.id = 'sid-find-style';
        el.textContent = '::highlight(sid-find){background-color:rgba(255,214,10,.55);color:inherit}' +
          '::highlight(sid-find-current){background-color:#ff9f0a;color:#000}';
        (document.head || document.documentElement).appendChild(el);
      }
      function blockOf(node) {
        var el = node.parentElement;
        while (el && INLINE[el.tagName]) el = el.parentElement;
        return el;
      }
      function skipped(node) {
        for (var el = node.parentElement; el; el = el.parentElement) { if (SKIP[el.tagName]) return true; }
        return false;
      }
      function escape(text) { return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'); }

      function run(q) {
        var hay = '', nodes = [], starts = [], lastBlock = null;
        var walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
        var node;
        while ((node = walker.nextNode())) {
          var value = node.nodeValue;
          if (!value || skipped(node)) continue;
          var block = blockOf(node);
          if (lastBlock !== null && block !== lastBlock) hay += '\n';
          lastBlock = block;
          nodes.push(node);
          starts.push(hay.length);
          hay += value;
        }
        function locate(offset) {
          var lo = 0, hi = starts.length - 1;
          while (lo < hi) {
            var mid = (lo + hi + 1) >> 1;
            if (starts[mid] <= offset) lo = mid; else hi = mid - 1;
          }
          return lo;
        }
        var pattern = new RegExp(escape(q.trim()).replace(/\s+/g, '\\s+'), 'gi');
        var ranges = [], capped = false, match;
        while ((match = pattern.exec(hay)) !== null) {
          if (match[0].length === 0) { pattern.lastIndex++; continue; }
          var a = locate(match.index), b = locate(match.index + match[0].length - 1);
          var range = document.createRange();
          range.setStart(nodes[a], match.index - starts[a]);
          range.setEnd(nodes[b], match.index + match[0].length - starts[b]);
          if (range.getClientRects().length === 0) continue;
          ranges.push(range);
          if (ranges.length >= MAX) { capped = true; break; }
        }
        state.query = q;
        state.ranges = ranges;
        state.capped = capped;
        state.index = 0;
        for (var i = 0; i < ranges.length; i++) {
          var top = ranges[i].getBoundingClientRect().top;
          if (top >= 0) { state.index = i; break; }
        }
      }
      function paint() {
        style();
        CSS.highlights.set('sid-find', new Highlight(...state.ranges));
        var current = state.ranges[state.index];
        if (current) {
          var h = new Highlight(current);
          h.priority = 1;
          CSS.highlights.set('sid-find-current', h);
        } else {
          CSS.highlights.delete('sid-find-current');
        }
      }
      function reveal() {
        var range = state.ranges[state.index];
        if (!range) return;
        var el = range.startContainer.nodeType === 1 ? range.startContainer : range.startContainer.parentElement;
        if (el && el.scrollIntoView) el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
        var rect = range.getBoundingClientRect();
        var wanted = window.innerHeight * 0.38;
        if (rect.top < 90 || rect.bottom > window.innerHeight - 90) {
          window.scrollBy({ top: rect.top - wanted, behavior: 'smooth' });
        }
      }
      function report() {
        return { supported: supported, total: state.ranges.length, index: state.ranges.length ? state.index + 1 : 0, capped: state.capped };
      }

      window.__sidFind = {
        find: function (q, back) {
          if (!supported) return { supported: false };
          if (!q || !q.trim()) { this.clear(); return report(); }
          if (q !== state.query || !state.ranges.length || state.ranges[0].collapsed) {
            run(q);
          } else {
            var n = state.ranges.length;
            state.index = (state.index + (back ? -1 : 1) + n) % n;
          }
          paint();
          reveal();
          return report();
        },
        clear: function () {
          state.query = '';
          state.ranges = [];
          state.index = -1;
          state.capped = false;
          if (supported) { CSS.highlights.delete('sid-find'); CSS.highlights.delete('sid-find-current'); }
        }
      };
    })();
    """#
}
