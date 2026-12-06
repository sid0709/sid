(command, arg) => {
  // Highlights and notes on a page. This runs in Sid's isolated world, so the page cannot see it,
  // its notes or the text it reads; the highlights are painted with the CSS Custom Highlight API,
  // which changes nothing in the page's own tree. The text of the page is read in one fixed way
  // (`build`), and an offset in that text is what Sid keeps, finds (in Rust) and sends back to
  // paint: nothing is matched here. What the commands answer is plain data.
  //
  //   text    the text of the page and its version (it changes when the page does)
  //   paint   {version, items:[{id,start,end,color,note}]} -> paints, or says the page changed
  //   anchor  the selection as {exact,prefix,suffix}, or null
  //   jump    scrolls to a highlight and flashes it
  //   edit    {note, labels:{title,save,cancel}} -> opens a small editor for a note
  //   poll    where the editor is: null, {state:'open'}, {state:'saved',note}, {state:'cancelled'}
  //   clear   takes the highlights and the editor away
  const KEY = '__sidAnnotate';
  if (!globalThis[KEY]) globalThis[KEY] = create();
  return globalThis[KEY](command, arg);

  function create() {
    const SKIP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'TEXTAREA', 'INPUT', 'SELECT',
      'OPTION', 'IFRAME', 'CANVAS', 'VIDEO', 'AUDIO', 'OBJECT', 'HEAD', 'TITLE', 'svg']);
    const MOST_TEXT = 2000000;
    const MOST_NODES = 150000;
    const MOST_DEPTH = 400;
    const CONTEXT = 32;
    const COLORS = {yellow: '255,214,10', green: '52,199,89', blue: '64,156,255', pink: '255,105,180'};
    let version = 0;
    let model = null;
    let painted = [];
    let named = new Set();
    let outcome = null;
    let editor = null;
    let bubble = null;
    let hover = null;
    let flashTimer = 0;
    let frame = 0;

    // The page changing makes every offset a guess: the version says so, and the next text read
    // starts over.
    const watch = new MutationObserver(() => { version += 1; model = null; });
    watch.observe(document.documentElement, {childList: true, subtree: true, characterData: true});
    // What Sid adds to the page itself is not the page changing.
    const quietly = (change) => { change(); watch.takeRecords(); };

    function style() {
      if (document.getElementById('sid-annotate-style') || document.__sidAnnotateSheet) return;
      let css = '::highlight(sid-hl-flash){background-color:rgba(255,140,0,.85);color:#111}';
      for (const [name, rgb] of Object.entries(COLORS)) {
        css += `::highlight(sid-hl-${name}){background-color:rgba(${rgb},.55);color:#111}`;
        css += `::highlight(sid-hl-${name}-note){background-color:rgba(${rgb},.55);color:#111;` +
          'text-decoration:underline dotted;text-decoration-thickness:2px}';
      }
      try {
        // A page's own rules about styles do not apply to a sheet made in the script.
        const sheet = new CSSStyleSheet();
        sheet.replaceSync(css);
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
        document.__sidAnnotateSheet = true;
      } catch {
        const element = document.createElement('style');
        element.id = 'sid-annotate-style';
        element.textContent = css;
        quietly(() => (document.head || document.documentElement).append(element));
      }
    }

    // The text of the page as one string: what shows, one space for each run of white space, a
    // space between blocks. `parts` says where each text node's characters are in it.
    function build() {
      const parts = [];
      const chunks = [];
      let length = 0;
      let nodes = 0;
      let gap = false;
      let lastSpace = true;
      let over = false;
      const hiddenCache = new Map();
      const hidden = (parent) => {
        let value = hiddenCache.get(parent);
        if (value === undefined) {
          const visibility = getComputedStyle(parent).visibility;
          value = visibility === 'hidden' || visibility === 'collapse';
          hiddenCache.set(parent, value);
        }
        return value;
      };
      const addText = (node) => {
        const raw = node.data;
        if (!raw) return;
        const parent = node.parentElement;
        if (parent && hidden(parent)) return;
        if (gap) {
          if (length > 0 && !lastSpace) { chunks.push(' '); length += 1; lastSpace = true; }
          gap = false;
        }
        let out = '';
        const map = [];
        for (let at = 0; at < raw.length; at += 1) {
          const code = raw.charCodeAt(at);
          if (code === 32 || (code >= 9 && code <= 13) || code === 0xa0) {
            if (lastSpace) continue;
            lastSpace = true;
            out += ' ';
          } else {
            lastSpace = false;
            out += raw[at];
          }
          map.push(at);
        }
        if (!out) return;
        parts.push({node, start: length, map});
        chunks.push(out);
        length += out.length;
        if (length > MOST_TEXT) over = true;
      };
      const childrenOf = (element) => {
        if (element.shadowRoot) return Array.from(element.shadowRoot.childNodes);
        if (element.localName === 'slot' && element.assignedNodes) {
          const assigned = element.assignedNodes({flatten: true});
          if (assigned.length) return assigned;
        }
        return element.childNodes;
      };
      const visit = (node, depth) => {
        if (over) return;
        nodes += 1;
        if (nodes > MOST_NODES) { over = true; return; }
        if (node.nodeType === 3) { addText(node); return; }
        if (node.nodeType !== 1 || SKIP.has(node.tagName) || SKIP.has(node.localName)) return;
        const display = getComputedStyle(node).display;
        if (display === 'none') return;
        const block = !display.startsWith('inline') && display !== 'contents';
        if (block || node.localName === 'br') gap = true;
        if (depth < MOST_DEPTH) {
          for (const child of childrenOf(node)) visit(child, depth + 1);
        }
        if (block) gap = true;
      };
      if (document.body) visit(document.body, 0);
      return {text: chunks.join(''), parts, over};
    }

    function ensure() {
      if (!model) model = build();
      return model;
    }

    function lowerBound(map, value) {
      let low = 0;
      let high = map.length;
      while (low < high) {
        const middle = (low + high) >> 1;
        if (map[middle] < value) low = middle + 1; else high = middle;
      }
      return low;
    }

    // The place in the page's tree of an offset in its text: the character at it, or, for the end
    // of a range, just after the character before it.
    function point(offset, isEnd) {
      const {parts} = ensure();
      const at = isEnd ? offset - 1 : offset;
      let low = 0;
      let high = parts.length - 1;
      let found = -1;
      while (low <= high) {
        const middle = (low + high) >> 1;
        if (parts[middle].start <= at) { found = middle; low = middle + 1; } else high = middle - 1;
      }
      if (found < 0) return isEnd || !parts.length ? null : {node: parts[0].node, offset: parts[0].map[0]};
      const part = parts[found];
      const index = at - part.start;
      if (index < part.map.length) return {node: part.node, offset: part.map[index] + (isEnd ? 1 : 0)};
      // A space between blocks has no place of its own: the end of the text before it, or the
      // start of the text after it.
      if (isEnd) return {node: part.node, offset: part.map[part.map.length - 1] + 1};
      const next = parts[found + 1];
      return next ? {node: next.node, offset: next.map[0]} : null;
    }

    function clearHighlights() {
      if (globalThis.CSS && CSS.highlights) for (const name of named) CSS.highlights.delete(name);
      named = new Set();
      painted = [];
      stopHover();
    }

    function paint(request) {
      if (!globalThis.CSS || !CSS.highlights || typeof Highlight === 'undefined') {
        return {ok: false, unsupported: true};
      }
      if (request.version !== version) return {ok: false, stale: true};
      const current = ensure();
      style();
      clearHighlights();
      const groups = new Map();
      for (const item of request.items) {
        const from = point(item.start, false);
        const to = point(item.end, true);
        if (!from || !to) continue;
        const range = new Range();
        try {
          range.setStart(from.node, from.offset);
          range.setEnd(to.node, to.offset);
        } catch {
          continue;
        }
        if (range.collapsed) continue;
        painted.push({id: item.id, note: item.note || '', range});
        const name = `sid-hl-${COLORS[item.color] ? item.color : 'yellow'}${item.note ? '-note' : ''}`;
        if (!groups.has(name)) groups.set(name, []);
        groups.get(name).push(range);
      }
      for (const [name, ranges] of groups) {
        CSS.highlights.set(name, new Highlight(...ranges));
        named.add(name);
      }
      if (painted.some((item) => item.note)) startHover();
      return {ok: true, painted: painted.length, over: current.over};
    }

    function anchor() {
      const selection = getSelection();
      if (!selection || selection.rangeCount === 0 || selection.isCollapsed) return null;
      const range = selection.getRangeAt(0);
      const {text, parts} = ensure();
      let start = -1;
      let end = -1;
      for (const part of parts) {
        if (!range.intersectsNode(part.node)) continue;
        const from = part.node === range.startContainer ? range.startOffset : 0;
        const to = part.node === range.endContainer ? range.endOffset : part.node.data.length;
        const first = part.start + lowerBound(part.map, from);
        const last = part.start + lowerBound(part.map, to);
        if (last <= first) continue;
        if (start < 0) start = first;
        end = last;
      }
      while (start >= 0 && start < end && text[start] === ' ') start += 1;
      while (end > start && text[end - 1] === ' ') end -= 1;
      if (start < 0 || end <= start) return null;
      return {
        exact: text.slice(start, end),
        prefix: text.slice(Math.max(0, start - CONTEXT), start),
        suffix: text.slice(end, end + CONTEXT),
        version,
      };
    }

    function jump(id) {
      const item = painted.find((entry) => entry.id === id);
      if (!item) return false;
      const target = item.range.startContainer.parentElement || item.range.startContainer;
      if (target.scrollIntoView) target.scrollIntoView({block: 'center', inline: 'nearest', behavior: 'smooth'});
      if (globalThis.CSS && CSS.highlights && typeof Highlight !== 'undefined') {
        CSS.highlights.set('sid-hl-flash', new Highlight(item.range));
        named.add('sid-hl-flash');
        clearTimeout(flashTimer);
        flashTimer = setTimeout(() => CSS.highlights.delete('sid-hl-flash'), 1800);
      }
      return true;
    }

    // A note shows beside the pointer while it is over the words it belongs to.
    function startHover() {
      if (hover) return;
      hover = new AbortController();
      document.addEventListener('mousemove', (event) => {
        if (frame) return;
        frame = requestAnimationFrame(() => {
          frame = 0;
          const box = bubbleBox();
          const hit = painted.find((item) => item.note && over(item.range, event.clientX, event.clientY));
          if (!hit) { box.style.display = 'none'; return; }
          box.textContent = hit.note;
          box.style.display = 'block';
          const width = box.offsetWidth;
          box.style.left = `${Math.max(8, Math.min(event.clientX + 12, innerWidth - width - 8))}px`;
          box.style.top = `${Math.min(event.clientY + 16, innerHeight - box.offsetHeight - 8)}px`;
        });
      }, {passive: true, signal: hover.signal});
    }

    function stopHover() {
      hover?.abort();
      hover = null;
      if (bubble) bubble.style.display = 'none';
    }

    function over(range, x, y) {
      for (const rect of range.getClientRects()) {
        if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom) return true;
      }
      return false;
    }

    // Pieces of the page's own document that Sid adds sit in closed shadow roots, so that the
    // page's styles do not reach them.
    function shadowBox(css) {
      const host = document.createElement('div');
      host.style.cssText = 'all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483647';
      const root = host.attachShadow({mode: 'closed'});
      const box = document.createElement('div');
      box.style.cssText = css;
      root.append(box);
      quietly(() => document.documentElement.append(host));
      return {host, root, box};
    }

    function bubbleBox() {
      if (!bubble) {
        bubble = shadowBox('display:none;position:fixed;max-width:320px;padding:8px 10px;' +
          'border-radius:8px;background:#222;color:#fff;font:13px/1.4 system-ui,sans-serif;' +
          'white-space:pre-wrap;overflow-wrap:anywhere;pointer-events:none;' +
          'box-shadow:0 4px 16px rgba(0,0,0,.35)').box;
      }
      return bubble;
    }

    function edit(request) {
      closeEditor();
      outcome = {state: 'open'};
      const {host, root, box} = shadowBox('position:fixed;left:50%;top:18%;transform:translateX(-50%);' +
        'width:min(420px,90vw);padding:14px;border-radius:12px;background:#222;color:#fff;' +
        'font:14px/1.4 system-ui,sans-serif;box-shadow:0 8px 32px rgba(0,0,0,.45);' +
        'display:flex;flex-direction:column;gap:10px');
      const make = (tag, css) => { const element = document.createElement(tag); element.style.cssText = css; return element; };
      const title = make('div', 'font-weight:600');
      title.textContent = request.labels.title;
      const area = make('textarea', 'width:100%;box-sizing:border-box;min-height:84px;padding:8px;' +
        'border-radius:8px;border:1px solid #555;background:#111;color:#fff;font:inherit;resize:vertical');
      area.value = request.note || '';
      area.maxLength = 4000;
      const row = make('div', 'display:flex;gap:8px;justify-content:flex-end');
      const button = (label, primary) => {
        const element = make('button', 'padding:6px 14px;border-radius:999px;border:0;font:inherit;cursor:pointer;' +
          (primary ? 'background:#3d6cf5;color:#fff' : 'background:#444;color:#fff'));
        element.textContent = label;
        return element;
      };
      const cancel = button(request.labels.cancel, false);
      const save = button(request.labels.save, true);
      const done = (result) => { outcome = result; quietly(() => host.remove()); editor = null; };
      cancel.addEventListener('click', () => done({state: 'cancelled'}));
      save.addEventListener('click', () => done({state: 'saved', note: area.value}));
      area.addEventListener('keydown', (event) => {
        event.stopPropagation();
        if (event.key === 'Escape') done({state: 'cancelled'});
        else if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) save.click();
      }, true);
      row.append(cancel, save);
      box.append(title, area, row);
      editor = host;
      area.focus();
      return {open: true};
    }

    function closeEditor() {
      if (editor) quietly(() => editor.remove());
      editor = null;
    }

    function poll() {
      const result = outcome;
      if (result && result.state !== 'open') outcome = null;
      return result;
    }

    function clear() {
      clearHighlights();
      closeEditor();
      outcome = null;
      return true;
    }

    return function run(name, request) {
      switch (name) {
        case 'text': {
          const {text, over: truncated} = ensure();
          return {text, version, truncated};
        }
        case 'version': return {version};
        case 'paint': return paint(request);
        case 'anchor': return anchor();
        case 'jump': return jump(request);
        case 'edit': return edit(request);
        case 'poll': return poll();
        case 'clear': return clear();
        default: return null;
      }
    };
  }
}
