(() => {
  globalThis.sidTranslation?.restore();
  const root = document.body;
  if (!root) return false;
  const excluded = 'script,style,noscript,code,pre,textarea,input,select,option,svg,math,canvas,iframe,template,[hidden],[aria-hidden="true"],[translate="no"],.notranslate';
  const originals = new Map();
  const known = new WeakSet();
  let queue = [];
  let nextId = 1;
  function add(container) {
    if (originals.size >= 20000) return;
    const walker = document.createTreeWalker(container, NodeFilter.SHOW_TEXT);
    for (let node = container.nodeType === Node.TEXT_NODE ? container : walker.nextNode();
         node && originals.size < 20000; node = walker.nextNode()) {
      const element = node.parentElement;
      if (!element || element.isContentEditable || element.closest(excluded) || known.has(node)) continue;
      if (!/\p{L}/u.test(node.data) || !element.getClientRects().length) continue;
      const id = nextId++;
      known.add(node);
      originals.set(id, { node, text: node.data, replacement: null });
      queue.push(id);
    }
  }
  const observer = new MutationObserver(records => {
    for (const record of records) for (const node of record.addedNodes) add(node);
  });
  add(root);
  observer.observe(root, { childList: true, subtree: true });
  globalThis.sidTranslation = {
    take() {
      const batch = [];
      let length = 0;
      let read = 0;
      for (const id of queue) {
        const item = originals.get(id);
        if (!item.node.isConnected || item.node.data !== item.text) {
          originals.delete(id);
          read++;
          continue;
        }
        if (batch.length >= 30 || (length > 0 && length + item.text.length > 4000)) break;
        length += item.text.length;
        batch.push([id, item.text.trim()]);
        read++;
      }
      queue = queue.slice(read);
      return batch;
    },
    apply(texts) {
      for (const [id, text] of texts) {
        const item = originals.get(id);
        if (item?.node.isConnected && item.node.data === item.text) {
          item.replacement = item.text.match(/^\s*/)[0] + text + item.text.match(/\s*$/)[0];
          item.node.data = item.replacement;
        }
      }
    },
    restore() {
      observer.disconnect();
      queue = [];
      for (const item of originals.values()) {
        if (item.replacement !== null && item.node.data === item.replacement) item.node.data = item.text;
      }
      originals.clear();
      delete globalThis.sidTranslation;
    },
  };
  return true;
})()
