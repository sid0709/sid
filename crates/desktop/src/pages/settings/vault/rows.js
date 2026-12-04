  // The page.

  const part = name => root.querySelector(`[data-part="${name}"]`);
  const notice = part('notice');
  const detail = root.querySelector('.vc-head .detail');
  const importButton = part('import');
  const addButton = part('add');
  const analyzeButton = part('analyze');
  const activity = part('activity');
  const report = part('report');
  const list = part('list');
  const query = part('query');
  const clearQuery = part('clear');
  const summary = part('summary');
  const rows = part('rows');
  const empty = part('empty');

  let state = JSON.parse(document.getElementById('vault-state').textContent);
  const open = new Set();
  const drafts = new Map();
  const memoTimers = new Map();
  const sentMemos = new Map();

  notice.querySelector('.vc-notice-icon').innerHTML = icon('warning', 13);
  root.querySelector('.vc-search').innerHTML = icon('search', 13);
  clearQuery.innerHTML = icon('clear', 13);

  function render() {
    notice.hidden = !state?.notice;
    notice.querySelector('.vc-notice-text').textContent = state?.notice ?? '';
    if (state) detail.textContent = header(state.profile);
    const busy = !state || state.busy;
    importButton.disabled = busy;
    addButton.disabled = busy;
    analyzeButton.disabled = busy || !state.undescribed;
    renderActivity(state?.activity);
    renderReport(state?.report ?? []);
    renderRows();
    syncAsk();
  }

  function renderActivity(now) {
    activity.hidden = !now;
    if (!now) {
      activity.replaceChildren();
      return;
    }
    const kind = now.total > 0 ? 'bar' : 'spin';
    if (activity.dataset.kind !== kind || !activity.childElementCount) {
      activity.dataset.kind = kind;
      const lead = kind === 'bar' ? el('div', 'vc-progress', el('i')) : el('span', 'vc-spinner');
      if (kind === 'spin') {
        lead.innerHTML = `<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true">${Array.from({ length: 8 }, (_, i) => `<rect x="7.1" y="0.8" width="1.8" height="4.4" rx="0.9" fill="currentColor" opacity="${(0.2 + i * 0.11).toFixed(2)}" transform="rotate(${i * 45} 8 8)"/>`).join('')}</svg>`;
      }
      const stop = button('vc-pill', 'Stop');
      stop.addEventListener('click', () => send({ op: 'stop' }));
      activity.replaceChildren(el('div', 'vc-divider'),
        el('div', `vc-activity vc-${kind}`, lead, el('span', 'vc-activity-text'), el('span', 'vc-spacer'), stop));
    }
    activity.querySelector('.vc-activity-text').textContent = now.text;
    const bar = activity.querySelector('.vc-progress i');
    if (bar) bar.style.width = `${(100 * now.done) / now.total}%`;
  }

  function renderReport(lines) {
    report.hidden = !lines.length;
    if (!lines.length) {
      report.replaceChildren();
      return;
    }
    const ok = button('vc-pill', 'OK');
    ok.addEventListener('click', () => send({ op: 'dismiss-report' }));
    report.replaceChildren(el('div', 'vc-divider'),
      el('div', 'vc-report', el('div', 'vc-lines', ...lines.map(line => el('span', '', line))), ok));
  }

  /** The rows to show: those the filter's words are in, and the inside of a folder only while it
      is open. A small vault is shown whole, and so is a filtered one. */
  function shownRows() {
    if (!state) return [];
    const filtering = query.value.trim() !== '';
    const words = query.value.split(' ').filter(Boolean).map(fold);
    const matches = row => words.every(word => row.find.includes(word));
    const counts = new Map();
    const kept = [];
    const folders = [];
    for (const row of state.rows) {
      while (folders.length && folders[folders.length - 1].depth >= row.depth) folders.pop();
      if (row.kind === 'folder') {
        folders.push(row);
        counts.set(row.key, 0);
        kept.push(row);
      } else if (matches(row)) {
        for (const folder of folders) counts.set(folder.key, counts.get(folder.key) + 1);
        kept.push(row);
      }
    }
    const openAll = filtering || state.files + state.notes <= 12;
    const shown = [];
    let closed = Infinity;
    for (const row of kept) {
      if (row.depth > closed) continue;
      closed = Infinity;
      if (row.kind === 'folder') {
        if (!counts.get(row.key)) continue;
        const isOpen = openAll || open.has(row.key);
        shown.push({ ...row, count: counts.get(row.key), open: isOpen });
        if (!isOpen) closed = row.depth;
      } else shown.push(row);
    }
    return shown;
  }

  const rowKey = row => (row.kind === 'folder' ? `folder:${row.key}` : `${row.kind}:${row.id}`);

  function renderRows() {
    summary.textContent = state ? `${counted(state.files, 'file')}, ${counted(state.notes, 'note')}` : '';
    clearQuery.hidden = !query.value;
    const shown = shownRows();
    empty.hidden = !state || shown.length > 0;
    empty.textContent = state && state.files + state.notes === 0
      ? 'Nothing here yet. Add a note, import files or a folder, or drop them on this card.'
      : `Nothing matches “${query.value}”.`;

    const old = new Map(Array.from(rows.children, item => [item.dataset.key, item]));
    const wanted = new Set(shown.map(rowKey));
    for (const [key, item] of old) if (!wanted.has(key)) item.remove();
    const focused = document.activeElement;
    const selection = focused?.classList.contains('vc-memo')
      ? [focused.selectionStart, focused.selectionEnd] : null;
    let cursor = rows.firstElementChild;
    for (const row of shown) {
      const key = rowKey(row);
      const item = old.get(key) ?? BUILD[row.kind](row);
      item.dataset.key = key;
      UPDATE[row.kind](item, row);
      if (item === cursor) cursor = cursor.nextElementSibling;
      else rows.insertBefore(item, cursor);
    }
    if (selection && focused.isConnected && document.activeElement !== focused) {
      focused.focus({ preventScroll: true });
      focused.setSelectionRange(...selection);
    }
  }

  /** A name cut in its middle when it is too long, its end kept in sight. */
  function name(element, text) {
    if (element.dataset.full === text) return;
    const characters = Array.from(text);
    const cut = characters.length > 24 ? characters.length - 12 : characters.length;
    element.dataset.full = text;
    element.replaceChildren(el('span', 'vc-start', characters.slice(0, cut).join('')),
      el('span', 'vc-end', characters.slice(cut).join('')));
  }

  const sparkles = (text, title) => {
    const label = el('span', 'vc-label');
    label.innerHTML = `<span class="vc-label-icon">${icon('sparkles', 11)}</span>`;
    label.append(el('span', 'vc-label-text', text));
    label.title = title;
    return label;
  };

  const indent = depth => `${16 + depth * 18}px`;

  const BUILD = {
    folder() {
      const line = el('div', 'vc-folder', el('span', 'vc-chevron'), el('span', 'vc-folder-icon'),
        el('span', 'vc-name vc-folder-name'), el('span', 'vc-count'),
        sparkles('', 'Files whose memo Analyze wrote'), el('span', 'vc-spacer'),
        button('vc-chrome vc-trash', icon('trash', 13), 'Remove this folder and everything in it from the vault'));
      line.querySelector('.vc-folder-icon').innerHTML = icon('folder', 13);
      line.tabIndex = 0;
      line.setAttribute('role', 'button');
      return el('div', 'vc-item', line, el('div', 'vc-divider'));
    },
    file() {
      const memo = el('input', 'vc-memo');
      memo.placeholder = 'No memo yet. Type one line on what this file is.';
      memo.maxLength = 200;
      memo.spellcheck = false;
      memo.setAttribute('aria-label', 'Memo');
      const column = el('div', 'vc-column', el('span', 'vc-name'), memo,
        sparkles('Analyzed', 'This memo was written by Analyze. Edit it and it becomes yours.'),
        el('span', 'vc-missing', 'The copy is missing from the vault’s folder. Remove this file and import it again.'));
      const line = el('div', 'vc-file', el('span', 'vc-glyph'), column,
        button('vc-chrome vc-star', '', ''), button('vc-chrome vc-lock', '', ''),
        button('vc-chrome vc-more', icon('ellipsis', 13), 'More'));
      line.querySelector('.vc-more').removeAttribute('title');
      return el('div', 'vc-item', line, el('div', 'vc-divider'));
    },
    note() {
      const line = el('div', 'vc-note', el('span', 'vc-glyph'),
        el('div', 'vc-column', el('span', 'vc-name'), el('span', 'vc-excerpt')),
        button('vc-chrome vc-edit', icon('pencil', 13), 'Edit this note'),
        button('vc-chrome vc-remove', icon('trash', 13), 'Remove this note'));
      line.tabIndex = 0;
      return el('div', 'vc-item', line, el('div', 'vc-divider'));
    },
  };

  function mark(element, glyph, title, on) {
    if (element.dataset.glyph !== glyph) {
      element.dataset.glyph = glyph;
      element.innerHTML = icon(glyph, 13);
    }
    element.classList.toggle('vc-on', on);
    element.title = title;
    element.setAttribute('aria-label', title);
    element.setAttribute('aria-pressed', on);
  }

  const UPDATE = {
    folder(item, row) {
      const line = item.firstElementChild;
      item.dataset.id = row.key;
      item.dataset.name = row.name;
      item.dataset.count = row.count;
      line.style.paddingLeft = indent(row.depth);
      line.setAttribute('aria-expanded', row.open);
      const chevron = line.querySelector('.vc-chevron');
      chevron.innerHTML = icon(row.open ? 'chevron.down' : 'chevron.right', 10);
      name(line.querySelector('.vc-folder-name'), row.name);
      line.querySelector('.vc-count').textContent = row.count === 1 ? '1 item' : `${row.count} items`;
      const analyzed = line.querySelector('.vc-label');
      analyzed.hidden = !row.analyzed;
      analyzed.querySelector('.vc-label-text').textContent = `${row.analyzed} analyzed`;
    },
    file(item, row) {
      const line = item.firstElementChild;
      item.dataset.id = row.id;
      item.dataset.locked = row.lock;
      line.style.paddingLeft = `${16 + row.depth * 18 + 20}px`;
      const glyph = line.querySelector('.vc-glyph');
      if (glyph.dataset.glyph !== row.icon) {
        glyph.dataset.glyph = row.icon;
        glyph.innerHTML = icon(row.icon, 13);
      }
      name(line.querySelector('.vc-name'), row.name);
      const memo = line.querySelector('.vc-memo');
      if (document.activeElement !== memo) {
        memo.value = drafts.get(row.id) ?? sentMemos.get(row.id)?.value ?? row.memo;
      }
      line.querySelector('.vc-label').hidden = !row.analyzed || drafts.has(row.id);
      line.querySelector('.vc-missing').hidden = !row.missing;
      mark(line.querySelector('.vc-star'), row.star ? 'star.fill' : 'star', row.star
        ? 'The agent attaches this file when a page does not say which'
        : 'Make this the file the agent attaches when a page does not say which', row.star);
      mark(line.querySelector('.vc-lock'), row.lock ? 'lock.fill' : 'lock.open', row.lock
        ? 'Locked: the agent asks you in the chat before it attaches this file'
        : 'Lock this file: the agent asks you in the chat before it attaches it', row.lock);
    },
    note(item, row) {
      const line = item.firstElementChild;
      item.dataset.id = row.id;
      line.style.paddingLeft = `${16 + row.depth * 18 + 20}px`;
      const glyph = line.querySelector('.vc-glyph');
      const symbol = row.private ? 'lock.shield' : 'note.text';
      if (glyph.dataset.glyph !== symbol) {
        glyph.dataset.glyph = symbol;
        glyph.innerHTML = icon(symbol, 13);
      }
      glyph.classList.toggle('vc-on', row.private);
      name(line.querySelector('.vc-name'), row.name);
      line.querySelector('.vc-excerpt').textContent = row.excerpt;
    },
  };

  function flushMemo(id) {
    clearTimeout(memoTimers.get(id));
    if (!drafts.has(id)) return;
    const value = drafts.get(id);
    drafts.delete(id);
    const queued = queue.find(item => item.fields.op === 'memo' && item.fields.id === id);
    if (queued) {
      queued.fields.memo = value;
      sentMemos.set(id, { value, number: queued.number });
    } else {
      sentMemos.set(id, { value, number: numbers + 1 });
      send({ op: 'memo', id, memo: value });
    }
  }

  rows.addEventListener('input', event => {
    const memo = event.target.closest('.vc-memo');
    if (!memo) return;
    const item = memo.closest('.vc-item');
    drafts.set(item.dataset.id, memo.value);
    item.querySelector('.vc-label').hidden = true;
    clearTimeout(memoTimers.get(item.dataset.id));
    memoTimers.set(item.dataset.id, setTimeout(() => flushMemo(item.dataset.id), 400));
  });
  rows.addEventListener('focusout', event => {
    const memo = event.target.closest('.vc-memo');
    if (memo) flushMemo(memo.closest('.vc-item').dataset.id);
  });
  rows.addEventListener('keydown', event => {
    if (event.target.matches('.vc-memo')) {
      if (event.key === 'Enter') event.target.blur();
      return;
    }
    if ((event.key === 'Enter' || event.key === ' ') && event.target.matches('.vc-folder, .vc-note')) {
      event.preventDefault();
      event.target.click();
    }
  });

  rows.addEventListener('click', event => {
    const item = event.target.closest('.vc-item');
    if (!item) return;
    const { id, key } = item.dataset;
    if (key.startsWith('folder:')) {
      if (event.target.closest('.vc-trash')) removeFolder(item.dataset);
      else {
        if (!open.delete(id)) open.add(id);
        renderRows();
      }
    } else if (key.startsWith('file:')) {
      if (event.target.closest('.vc-star')) send({ op: 'star', id });
      else if (event.target.closest('.vc-lock')) send({ op: 'lock', id });
      else if (event.target.closest('.vc-more')) fileMenu(event.target.closest('.vc-more'), item);
    } else if (event.target.closest('.vc-remove')) send({ op: 'remove', id });
    else editNote(id);
  });

  query.addEventListener('input', renderRows);
  clearQuery.addEventListener('click', () => {
    query.value = '';
    renderRows();
    query.focus();
  });
  notice.querySelector('button').addEventListener('click', () => send({ op: 'dismiss-notice' }));
  addButton.addEventListener('click', () => sheet({ id: null, name: '', text: '', private: false, keeps: false }));
  analyzeButton.addEventListener('click', () => send({ op: 'analyze-all' }));

