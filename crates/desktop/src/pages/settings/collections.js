// Collections: drag to reorder. An item can be dropped on another item of its collection, and a
// collection on another collection's heading; the page then sends the place it came from and the
// place it goes to through one of its two hidden forms. The arrows on each row do the same without
// a mouse. What this page sets on the document ends with it (`settingsLife`, in settings.js).
(() => {
  const life = settingsLife.signal;
  let drag = null;

  const itemOf = target => target.closest?.('.clip-item') ?? null;
  const headOf = target => target.closest?.('.collection-head') ?? null;

  function clear() {
    drag?.node.classList.remove('dragging');
    for (const marked of document.querySelectorAll('.over')) marked.classList.remove('over');
    drag = null;
  }

  // Where the drag may land, when it may.
  function landing(target) {
    if (!drag) return null;
    if (drag.kind === 'item') {
      const row = itemOf(target);
      return row && row.dataset.collection === drag.collection ? row : null;
    }
    return headOf(target);
  }

  function send(id, value) {
    const form = document.getElementById(id);
    if (!form) return;
    form.elements.value.value = value;
    form.requestSubmit();
  }

  document.addEventListener('dragstart', event => {
    const row = itemOf(event.target);
    const head = row ? null : headOf(event.target);
    if (row) drag = {kind: 'item', collection: row.dataset.collection, index: row.dataset.item, node: row};
    else if (head) drag = {kind: 'collection', index: head.dataset.collection, node: head};
    else return;
    event.dataTransfer.effectAllowed = 'move';
    event.dataTransfer.setData('text/plain', '');
    drag.node.classList.add('dragging');
  }, {signal: life});

  document.addEventListener('dragover', event => {
    const over = landing(event.target);
    if (!over) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'move';
    for (const marked of document.querySelectorAll('.over')) if (marked !== over) marked.classList.remove('over');
    over.classList.add('over');
  }, {signal: life});

  document.addEventListener('drop', event => {
    const over = landing(event.target);
    const done = drag;
    clear();
    if (!over || !done) return;
    event.preventDefault();
    if (done.kind === 'item') {
      if (over.dataset.item !== done.index) {
        send('reorder-items', `${done.collection}/${done.index}/${over.dataset.item}`);
      }
    } else if (over.dataset.collection !== done.index) {
      send('reorder-collections', `${done.index}/${over.dataset.collection}`);
    }
  }, {signal: life});

  document.addEventListener('dragend', clear, {signal: life});
})();
