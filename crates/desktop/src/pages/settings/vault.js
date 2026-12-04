// The Memory Vault page. It draws the vault as the window shows it, and sends what the person
// does back as forms, one at a time: a form sent while another is on its way would cancel it.
(() => {
  const root = document.getElementById('vault');
  if (!root) return;

  // The system symbols the page uses, drawn in the units of a 130 pt symbol at the weight the
  // page draws it: its box, and the shapes in it. `icon(name, size)` draws one at a font size of
  // `size`.
  const stroke = (d, width, extra = '') =>
    `<path d="${d}" fill="none" stroke="currentColor" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round" ${extra}/>`;
  const fill = d => `<path d="${d}" fill="currentColor" fill-rule="evenodd"/>`;
  const dot = (x, y, r) => `M${x} ${y - r}a${r} ${r} 0 1 1-.01 0Z`;
  const turned = 'M16.25 28C16.25 17.5 23 11.25 33.5 11.25H72C77 11.25 80 12.5 83 15.5L120 54C122.5 57 123.75 60 123.75 65V130.5C123.75 141 117 147.5 106.5 147.5H33.5C23 147.5 16.25 141 16.25 130.5Z'
    + 'M26.25 31C26.25 25 30 21.25 36 21.25H65V60C65 66 69 70 75 70H112.5V129C112.5 134.5 108.5 137.5 103 137.5H35.5C29.75 137.5 26.25 134 26.25 128.5Z'
    + 'M73.75 24.5L110.5 61.25H78C75.5 61.25 73.75 59.5 73.75 57Z';
  const framed = 'M16.25 28.75C16.25 18 23 11.25 33.5 11.25H105.25C116 11.25 122.5 18 122.5 28.75V130C122.5 140.75 116 147.5 105.25 147.5H33.5C23 147.5 16.25 140.75 16.25 130Z'
    + 'M26.25 29.5C26.25 24.5 29.5 21.25 34.5 21.25H104.5C109.5 21.25 112.5 24.5 112.5 29.5V129.25C112.5 134.25 109.5 137.5 104.5 137.5H34.5C29.5 137.5 26.25 134.25 26.25 129.25Z';
  const starred = 'M78.75 15.6C79.75 12.6 81.6 11.25 83.75 11.25S87.75 12.6 88.75 15.6L100 58.75H148C151.6 58.75 153.75 60.9 153.75 63.75C153.75 65.6 152.75 67.1 151 68.4L115.6 95.3L129.7 138.5C130.5 141.2 130 143.5 128 145C126 146.5 123.6 146.5 121.5 145L83.75 118.75L46 145C43.9 146.5 41.5 146.5 39.5 145C37.5 143.5 37 141.2 37.8 138.5L51.9 95.3L16.1 68.4C14.2 67.1 13.1 65.6 13.1 63.75C13.1 60.9 15.4 58.75 19 58.75H67.5Z';
  const hollow = 'M83.75 28.8L96.9 68.8H136.25L105 92.2L119.5 134.5L83.75 108.8L48 134.5L62.5 92.2L31.25 68.8H70.6Z';
  const point = (x, y, r) => `M${x} ${y - r}C${x + r * 0.12} ${y - r * 0.36} ${x + r * 0.36} ${y - r * 0.12} ${x + r} ${y}C${x + r * 0.36} ${y + r * 0.12} ${x + r * 0.12} ${y + r * 0.36} ${x} ${y + r}C${x - r * 0.12} ${y + r * 0.36} ${x - r * 0.36} ${y + r * 0.12} ${x - r} ${y}C${x - r * 0.36} ${y - r * 0.12} ${x - r * 0.12} ${y - r * 0.36} ${x} ${y - r}Z`;
  const ICONS = {
    warning: [160, 143.75, fill('M80 11.25C86 11.25 91 14.4 94.4 20L144.4 105C146 108 146.25 110.5 146.25 113.75C146.25 124.5 138 132.5 127 132.5H33C22 132.5 13.75 124.5 13.75 113.75C13.75 110.5 14.5 108 16 105L65.6 20C69 14.4 74 11.25 80 11.25ZM80 43.75C83.5 43.75 86.1 46.5 86 50L85 85.5C84.9 88.5 82.8 90 80 90S75.1 88.5 75 85.5L74 50C73.9 46.5 76.5 43.75 80 43.75Z' + dot(79.7, 104.4, 7.4))],
    search: [153.75, 148.75, `<circle cx="65" cy="63.1" r="44.4" fill="none" stroke="currentColor" stroke-width="11.25"/>${stroke('M99 97.5L129.6 128.6', 14.4)}`],
    clear: [152.5, 152.5, `<g transform="translate(0 -.25) scale(.981 .985)">${fill('M77.5 12A66 66 0 1 1 77.4 12ZM52.2 63.3L67 78L52.2 92.7A7.5 7.5 0 0 0 62.8 103.3L77.5 88.6L92.2 103.3A7.5 7.5 0 0 0 102.8 92.7L88 78L102.8 63.3A7.5 7.5 0 0 0 92.2 52.7L77.5 67.4L62.8 52.7A7.5 7.5 0 0 0 52.2 63.3Z')}</g>`],
    'chevron.down': [147.875, 89.375, stroke('M23.25 18.6L73.25 68.8L123.25 18.6', 17)],
    'chevron.right': [99.125, 138.125, stroke('M32.4 21.2L83.1 69.75L32.4 118.3', 16.8)],
    folder: [177.5, 138.75, fill('M16.25 30C16.25 18 23 11.25 35 11.25H55C61 11.25 63.5 12.5 68 16.5C72.5 20.5 75.5 22.5 81.5 22.5H142.5C153.5 22.5 160 29 160 40V110C160 121 153.5 127.5 142.5 127.5H34C23 127.5 16.25 121 16.25 110Z'
      + 'M26.25 31C26.25 25 30 21.25 36 21.25H52C57 21.25 59.5 22.5 63.5 26.5C67.75 30.75 71.5 33.75 77.5 33.75H141C147 33.75 150 37 150 43V108C150 114 146.5 117.5 140.5 117.5H36C29.5 117.5 26.25 114 26.25 108Z'
      + 'M34.4 52.5V51C34.4 46 37.5 42.5 43 42.5H133.5C139 42.5 142.5 46 142.5 51V52.5Z')],
    sparkles: [144.75, 167, `<g transform="translate(0 -.75) scale(1 .985)">${fill(point(68, 28, 17) + point(38, 64, 25) + point(81, 108, 51))}</g>`],
    trash: [143.75, 165, '<g transform="translate(-1.6 .6) scale(1.026 .996)">' + stroke('M15 41.25H125', 10) + stroke('M48.75 38V26C48.75 20 52.5 17 57.5 17H85C90 17 93.75 20 93.75 26V38', 10) + stroke('M28.75 46L33.6 137C34 144.5 39.5 148.75 46.5 148.75H96C103 148.75 108.5 144.5 109 137L113.9 46', 10.2) + stroke('M50.6 61.5L52.4 129.75M71.25 61.5V129.75M92 61.5L90.2 129.75', 8) + '</g>'],
    'doc.richtext': [140, 158.75, fill(framed)
      + stroke('M40 69.5L50.6 41C51.3 39.25 53.2 39.25 53.9 41L64.4 69.5M45.5 59.5H59', 6.25) + stroke('M78.75 43.75H98M78.75 66.25H98', 7.5)
      + fill('M37.5 90C37.5 85.25 40.5 82.5 45.5 82.5H94C99 82.5 101.9 85.25 101.9 90V121C101.9 122 101.2 122.5 100 122.5H97L81.25 104.4C79 102 76.5 102 74 104L63.5 114C61.5 116 59.5 116 57.5 114.5L54.5 112.2C52.6 110.8 50.8 111 49 112.6L39.5 122H38.5C37.8 122 37.5 121.5 37.5 120.5Z' + dot(57.8, 100.6, 6.9))],
    'doc.text': [140, 158.75, fill(turned) + stroke('M45.5 91.9H93.5M45.5 113.9H93.5', 8)],
    photo: [182.5, 140, fill('M16.25 30C16.25 18.5 23.5 11.25 35 11.25H147.5C159 11.25 166.25 18.5 166.25 30V110C166.25 121.5 159 128.75 147.5 128.75H35C23.5 128.75 16.25 121.5 16.25 110Z'
      + 'M26.25 29C26.25 24.25 29.5 21.25 34.25 21.25H148.25C153 21.25 156.25 24.25 156.25 29V102.5L120.2 69.6C118 67.4 115.3 66.25 112.2 66.25S106.6 67.4 104.5 69.4L73.75 95L60.6 83C58.8 81.6 57 80.9 54.4 80.9S50 81.6 48.2 83L26.25 102.5Z'
      + dot(63.75, 56.25, 15))],
    'doc.plaintext': [140, 158.75, fill(framed) + stroke('M45 43.75H93.75M45 66.25H93.75M45 88.75H68.75', 7.5)],
    doc: [140, 158.75, fill(turned)],
    star: [167.5, 158.75, fill(starred + hollow)],
    'star.fill': [167.5, 158.75, fill(starred)],
    'lock.fill': [122.5, 147.5, `<rect x="17.5" y="62.5" width="86.25" height="73.75" rx="13.75" fill="currentColor"/>${stroke('M33.75 66V43.75C33.75 27.5 45 16.25 60.6 16.25S87.5 27.5 87.5 43.75V66', 10)}`],
    'lock.open': [163.75, 147.5, `<rect x="21.25" y="67.5" width="76.25" height="63.75" rx="9" fill="none" stroke="currentColor" stroke-width="10"/>${stroke('M87.5 65V43.75C87.5 27.5 98.75 16.25 114.4 16.25S141.25 27.5 141.25 43.75V61.25', 10)}`],
    ellipsis: [141.25, 47.5, `<g fill="currentColor"><circle cx="23.7" cy="24.2" r="12.4"/><circle cx="70.5" cy="24.2" r="12.4"/><circle cx="117.4" cy="24.2" r="12.4"/></g>`],
    'lock.shield': [138.75, 151.25, fill('M68.75 11.25C70.5 11.25 72.2 11.7 74 12.4L117 29.5C120 31 121.25 33.5 121.25 37V90.6C121.25 101.5 117 108.5 108 115.5L74.5 138C72.5 139.4 70.75 140 68.75 140S65 139.4 63 138L29.5 115.5C20.5 108.5 16.25 101.5 16.25 90.6V37C16.25 33.5 17.5 31 20.5 29.5L63.5 12.4C65.3 11.7 67 11.25 68.75 11.25Z'
      + 'M68.75 22.5L111.25 39V90.6C111.25 98.75 108 104 101.25 109L68.75 129.5L36.25 109C29.5 104 26.25 98.75 26.25 90.6V39Z')
      + `<rect x="46.25" y="66.25" width="46" height="38.75" rx="6" fill="currentColor"/>${stroke('M55 68V56C55 47.5 60.8 42.5 69.4 42.5S83.75 47.5 83.75 56V68', 7.5)}`],
    'note.text': [160, 140, fill('M16.25 29C16.25 18 23 11.25 34 11.25H124.75C135.75 11.25 142.5 18 142.5 29V111C142.5 122 135.75 128.75 124.75 128.75H34C23 128.75 16.25 122 16.25 111Z'
      + 'M26.25 48.75C26.25 43.25 29.75 40 35.25 40H123.5C129 40 132.5 43.25 132.5 48.75V110C132.5 115.5 129 118.75 123.5 118.75H35.25C29.75 118.75 26.25 115.5 26.25 110Z')
      + stroke('M48.25 66.25H110M48.25 93.75H90', 7.7)],
    pencil: [131.25, 125, fill('M13.75 113.75C13.5 111.75 14.5 108.75 15.5 106L19 99.4L90 28.1L101.25 39.4L31 108.5L23.75 111.5C19.5 113.4 15.5 115.5 13.75 113.75ZM96.9 21.25L103.5 15C105 13 107 11.9 109.4 11.9C114.2 11.9 118.1 15.9 118.1 20.6C118.1 23 117 25.2 115 27L108.1 33.1Z')],
    exclamationmark: [55.9, 144.7, fill('M18.6 20.5C18.6 16 22.5 13 27.5 13S36.4 16 36.4 20.5L35.4 89C35.3 93.5 32 96 27.5 96S19.6 93.5 19.5 89Z' + dot(27.5, 121, 11.4))],
    questionmark: [105.8, 144.7, stroke('M27 42C27.5 29.5 37.5 22 52.5 22C68 22 79 31 79 44.5C79 55 72.5 60 63.5 66.5C53 74 49.2 79.5 49.2 88V89', 17.6) + `<path d="${dot(49.5, 121, 11.4)}" fill="currentColor"/>`],
    chevron: [60, 100, stroke('M15 15L45 50L15 85', 14)],
  };

  function icon(name, size) {
    const [width, height, body] = ICONS[name];
    const scale = size / 130;
    return `<svg viewBox="0 0 ${width} ${height}" width="${(width * scale).toFixed(2)}" height="${(height * scale).toFixed(2)}" aria-hidden="true">${body}</svg>`;
  }

  function el(tag, className, ...children) {
    const element = document.createElement(tag);
    if (className) element.className = className;
    element.append(...children);
    return element;
  }

  function button(className, markup, title) {
    const element = el('button', className);
    element.type = 'button';
    element.innerHTML = markup;
    if (title) {
      element.title = title;
      element.setAttribute('aria-label', title);
    }
    return element;
  }

  // What the page says of the vault.

  const DIACRITIC = /[̀-ͯ᪰-᫿᷀-᷿⃐-⃿︠-︯]/;
  function bare(character) {
    if (DIACRITIC.test(character)) return '';
    if (character.codePointAt(0) < 128) return character;
    const parts = Array.from(character.normalize('NFD'));
    return parts.length > 1 && parts.slice(1).every(part => DIACRITIC.test(part)) ? parts[0] : character;
  }
  /** Lowercase with the accents off, as the vault compares words. */
  const fold = text => Array.from(text, character => bare(character).toLowerCase()).join('');

  /** The name the vault would keep: nothing when nothing is left of it. */
  function cleanName(raw) {
    const path = raw.replace(/\p{Cc}/gu, ' ').split('/').map(part => part.trim())
      .filter(part => part && part !== '.' && part !== '..').join('/');
    return path && new TextEncoder().encode(path).length <= 1024 ? path : null;
  }

  const counted = (count, word) => `${count} ${word}${count === 1 ? '' : 's'}`;

  function header(profile) {
    return `What the agent may draw on for you in the “${profile}” profile. Every profile keeps a vault of its own, so what is kept here is never seen by the agent in another profile’s windows. Paste text as a note, or import files and whole folders: a file keeps its folder and its name, so a form is handed “Stanley Wang.pdf”, not a renamed copy. The agent reads a note’s words and each file’s path and memo (one line on what the file is, which it chooses the file by). It never reads inside a file. Analyze writes the memos for you.`;
  }

  // Talking with the window.

  const form = document.getElementById('vault-form');
  const token = form.querySelector('input[name="sid_form_token"]');
  const self = Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
  const queue = [];
  let numbers = 0;
  let waiting = null;
  let patience = 0;

  /** Sends a request, after the ones before it have been taken. Gives its number. */
  function send(fields) {
    numbers += 1;
    queue.push({ number: numbers, fields });
    pump();
    return numbers;
  }

  function pump() {
    if (waiting !== null || !queue.length) return;
    const { number, fields } = queue.shift();
    waiting = number;
    const inputs = Object.entries({ ...fields, page: self, number }).map(([name, value]) => {
      const input = document.createElement('input');
      input.type = 'hidden';
      input.name = name;
      input.value = value;
      return input;
    });
    form.replaceChildren(...(token ? [token] : []), ...inputs);
    form.submit();
    patience = setTimeout(() => {
      waiting = null;
      pump();
    }, 5000);
  }

  function taken(list) {
    for (const [page, number] of list) {
      if (page !== self) continue;
      for (const [id, sent] of sentMemos) if (sent.number === number) sentMemos.delete(id);
      if (number === waiting) {
        clearTimeout(patience);
        waiting = null;
        setTimeout(pump, 0);
      }
    }
  }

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

  // Menus, drawn as the Mac's.

  let menus = [];

  function closeMenus() {
    for (const menu of menus) menu.remove();
    menus = [];
  }

  /** A menu at `left`, `top`. A submenu with no room there opens on the other side of its parent,
      whose left edge is `before`. */
  function menu(items, left, top, level = 0, before = null) {
    while (menus.length > level) menus.pop().remove();
    const box = el('div', 'vc-menu');
    box.setAttribute('role', 'menu');
    for (const item of items) {
      if (item === null) {
        box.append(el('div', 'vc-separator'));
        continue;
      }
      const choice = button('vc-choice', '');
      choice.setAttribute('role', 'menuitem');
      choice.append(el('span', '', item.label));
      choice.disabled = !!item.disabled;
      if (item.items) {
        const arrow = el('span', 'vc-arrow');
        arrow.innerHTML = icon('chevron', 10);
        choice.append(arrow);
        const unfold = () => {
          if (choice.disabled || choice.classList.contains('vc-open')) return;
          const bounds = choice.getBoundingClientRect();
          choice.classList.add('vc-open');
          menu(item.items, bounds.right + 2, bounds.top - 5, level + 1, bounds.left - 2);
        };
        choice.addEventListener('pointerenter', unfold);
        choice.addEventListener('click', unfold);
      } else {
        choice.addEventListener('pointerenter', () => {
          while (menus.length > level + 1) menus.pop().remove();
          box.querySelector('.vc-open')?.classList.remove('vc-open');
        });
        choice.addEventListener('click', () => {
          closeMenus();
          item.run();
        });
      }
      box.append(choice);
    }
    document.body.append(box);
    menus.push(box);
    const { width, height } = box.getBoundingClientRect();
    if (before !== null && left + width > innerWidth - 8) left = before - width - 5;
    box.style.left = `${Math.max(8, Math.min(left, innerWidth - width - 8))}px`;
    box.style.top = `${Math.max(8, Math.min(top, innerHeight - height - 8))}px`;
    return box;
  }

  function dropDown(anchor, items) {
    const bounds = anchor.getBoundingClientRect();
    const box = menu(items, bounds.left, bounds.bottom + 4);
    box.querySelector('.vc-choice:not(:disabled)')?.focus({ preventScroll: true });
  }

  document.addEventListener('pointerdown', event => {
    if (menus.length && !event.target.closest('.vc-menu')) closeMenus();
  }, true);
  document.addEventListener('keydown', event => {
    if (!menus.length) return;
    const box = menus[menus.length - 1];
    const choices = Array.from(box.querySelectorAll('.vc-choice:not(:disabled)'));
    const at = choices.indexOf(document.activeElement);
    if (event.key === 'Escape') closeMenus();
    else if (event.key === 'ArrowDown') choices[(at + 1) % choices.length]?.focus();
    else if (event.key === 'ArrowUp') choices[(at + choices.length - 1) % choices.length]?.focus();
    else if (event.key === 'ArrowRight' && choices[at]?.querySelector('.vc-arrow')) {
      choices[at].click();
      menus[menus.length - 1].querySelector('.vc-choice:not(:disabled)')?.focus();
    } else if (event.key === 'ArrowLeft' && menus.length > 1) menus.pop().remove();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }, true);
  document.querySelector('.scroll')?.addEventListener('scroll', closeMenus, { passive: true });
  addEventListener('resize', closeMenus);
  addEventListener('blur', closeMenus);

  importButton.addEventListener('click', () => {
    const others = state?.others ?? [];
    dropDown(importButton, [
      { label: 'Files…', run: () => send({ op: 'import-files' }) },
      { label: 'Folder…', run: () => send({ op: 'import-folder' }) },
      null,
      {
        label: 'From Another Profile',
        disabled: !others.length,
        items: others.map(other => ({ label: other.label, disabled: other.empty, run: () => copyProfile(other) })),
      },
    ]);
  });

  function fileMenu(anchor, item) {
    const { id } = item.dataset;
    dropDown(anchor, [
      { label: 'Analyze again', disabled: item.dataset.locked === 'true' || state.busy, run: () => send({ op: 'analyze-again', id }) },
      null,
      { label: 'Open', run: () => send({ op: 'open', id }) },
      { label: root.dataset.reveal, run: () => send({ op: 'reveal', id }) },
      null,
      { label: 'Remove from the vault', run: () => send({ op: 'remove', id }) },
    ]);
  }

  // Questions that wait for a yes.

  const alertBox = el('dialog', 'vc-dialog vc-alert');
  document.body.append(alertBox);
  let answer = null;

  /** Lively's alert. The first button is the rightmost; `done` is told which was pressed. */
  function question(title, message, buttons, done, key = null) {
    const erases = buttons.some(choice => choice.role === 'destructive');
    const badge = el('span', `vc-badge${erases ? ' vc-amber' : ''}`);
    badge.innerHTML = icon(erases ? 'exclamationmark' : 'questionmark', 19.2);
    const row = el('div', 'vc-buttons');
    const press = choice => {
      answer = null;
      alertBox.close();
      done(choice);
      syncAsk();
    };
    for (const choice of buttons) {
      const blue = choice.role !== 'cancel';
      const pill = button(`vc-pill vc-tall${blue ? ' vc-primary' : ''}`, '');
      pill.textContent = choice.label;
      pill.addEventListener('click', () => press(choice));
      row.append(pill);
    }
    alertBox.replaceChildren(badge,
      el('div', 'vc-words', el('h3', '', title), el('p', '', message)), row);
    answer = {
      key,
      cancel: () => press(buttons.find(choice => choice.role === 'cancel')),
      confirm: () => {
        const choice = buttons.find(choice => !choice.role);
        if (choice) press(choice);
      },
    };
    if (!alertBox.open) alertBox.showModal();
    alertBox.focus();
    const pills = Array.from(row.children);
    const needed = pills.reduce((width, pill) => width + pill.offsetWidth, 10 * (pills.length - 1));
    row.classList.toggle('vc-stacked', needed > row.clientWidth + 1);
  }

  alertBox.tabIndex = -1;
  alertBox.addEventListener('cancel', event => {
    event.preventDefault();
    answer?.cancel();
  });
  alertBox.addEventListener('keydown', event => {
    if (event.key === 'Enter' && !event.target.matches('button')) {
      event.preventDefault();
      answer?.confirm();
    }
  });

  let answered = null;

  /** The window's question (a big import, a costly Analyze), asked while it waits. */
  function syncAsk() {
    const ask = state?.ask;
    const key = ask ? `${ask.kind}\n${ask.title}\n${ask.message}` : null;
    if (!ask) answered = null;
    if (answer?.key && answer.key !== key) {
      answer = null;
      alertBox.close();
    }
    if (!ask || key === answered || answer) return;
    question(ask.title, ask.message, [{ label: ask.yes, yes: true }, { label: 'Cancel', role: 'cancel' }], choice => {
      answered = key;
      send({ op: `${choice.yes ? 'confirm' : 'cancel'}-${ask.kind}` });
    }, key);
  }

  function copyProfile(other) {
    question(other.title, other.message, [{ label: other.yes, yes: true }, { label: 'Cancel', role: 'cancel' }], choice => {
      if (choice.yes) send({ op: 'copy-profile', id: other.id });
    });
  }

  function removeFolder({ id, name: folder, count }) {
    question(`Remove “${folder}” from the vault?`,
      `The ${count} items in it, and the copies of its files that the vault keeps. The files where they came from are not touched.`,
      [{ label: 'Remove', role: 'destructive', yes: true }, { label: 'Cancel', role: 'cancel' }], choice => {
        if (choice.yes) send({ op: 'remove-folder', id });
      });
  }

  // The note sheet.

  const noteBox = el('dialog', 'vc-dialog vc-sheet');
  document.body.append(noteBox);
  let requests = 0;
  let reading = null;
  let saving = null;

  function editNote(id) {
    requests += 1;
    reading = String(requests);
    send({ op: 'read-note', id, request: reading });
  }

  function sheet(draft) {
    let text = draft.text;
    let secret = draft.private;
    saving = null;
    const title = el('h3', '', draft.id ? 'Edit note' : 'New note');
    const nameField = el('input', 'vc-field');
    nameField.placeholder = 'Name. A / puts it in a folder, like Answers/Why remote';
    nameField.value = draft.name;
    nameField.spellcheck = false;
    const toggle = button('vc-switch', '');
    toggle.setAttribute('role', 'switch');
    toggle.setAttribute('aria-label', 'Private: the agent never reads it, and asks you before it types it');
    const switchRow = el('div', 'vc-switch-row', el('span', '', 'Private: the agent never reads it, and asks you before it types it'), toggle);
    switchRow.hidden = !!draft.id;
    const value = el('input', 'vc-field');
    value.type = 'password';
    value.autocomplete = 'new-password';
    value.placeholder = draft.keeps ? 'Saved in the Keychain. Type to replace it.' : 'The value, kept in the macOS Keychain';
    const area = el('textarea', 'vc-area');
    area.setAttribute('aria-label', 'Note');
    const cancel = button('vc-pill', 'Cancel');
    const save = button('vc-pill vc-primary', 'Save');
    noteBox.replaceChildren(title, nameField, switchRow, value, area, el('div', 'vc-footer', cancel, save));

    const canSave = () => cleanName(nameField.value) !== null
      && (secret ? text !== '' || draft.keeps : text.trim() !== '');
    function update() {
      toggle.setAttribute('aria-checked', secret);
      value.hidden = !secret;
      area.hidden = secret;
      if (secret) value.value = text;
      else area.value = text;
      save.disabled = saving !== null || !canSave();
    }
    function commit() {
      if (save.disabled) return;
      requests += 1;
      saving = { request: String(requests), done: ok => {
        saving = null;
        if (ok) noteBox.close();
        else update();
      } };
      save.disabled = true;
      const fields = draft.id
        ? { op: 'update-note', id: draft.id, name: nameField.value, request: saving.request }
        : { op: 'add-note', name: nameField.value, private: secret ? '1' : '0', request: saving.request };
      // A private note being changed keeps its value when none is typed.
      if (!(draft.id && secret && text === '')) fields.text = text;
      send(fields);
    }
    nameField.addEventListener('input', () => { save.disabled = saving !== null || !canSave(); });
    value.addEventListener('input', () => { text = value.value; save.disabled = saving !== null || !canSave(); });
    area.addEventListener('input', () => { text = area.value; save.disabled = saving !== null || !canSave(); });
    toggle.addEventListener('click', () => { secret = !secret; update(); });
    cancel.addEventListener('click', () => noteBox.close());
    save.addEventListener('click', commit);
    noteBox.onkeydown = event => {
      if (event.key === 'Enter' && event.target.matches('input') && !event.isComposing) {
        event.preventDefault();
        commit();
      }
    };
    update();
    noteBox.showModal();
    nameField.focus();
  }

  // A private value typed does not stay in the page.
  noteBox.addEventListener('close', () => {
    if (!noteBox.open) noteBox.replaceChildren();
  });

  // Files dropped on the list. The browser, not the page, knows where they are.

  const carriesFiles = event => Array.from(event.dataTransfer?.types ?? []).includes('Files');
  document.addEventListener('dragover', event => {
    if (!carriesFiles(event)) return;
    event.preventDefault();
    const over = list.contains(event.target);
    list.classList.toggle('vc-dropping', over);
    event.dataTransfer.dropEffect = over ? 'copy' : 'none';
  });
  document.addEventListener('dragleave', event => {
    if (!event.relatedTarget) list.classList.remove('vc-dropping');
  });
  document.addEventListener('drop', event => {
    if (!carriesFiles(event)) return;
    event.preventDefault();
    list.classList.remove('vc-dropping');
    if (list.contains(event.target)) send({ op: 'dropped' });
  });

  addEventListener('sid-vault', event => {
    const told = event.detail;
    if (told.state) {
      state = told.state;
      taken(told.taken ?? []);
      render();
    }
    if (told.page !== self) return;
    if (told.saved && saving?.request === told.saved.request) saving.done(told.saved.ok);
    if (told.note && reading === told.note.request) {
      reading = null;
      sheet(told.note);
    }
  });

  render();
  // The vault may have changed since the page was made.
  send({ op: 'shown' });
})();
