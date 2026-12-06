// The Memory Vault page. It draws the vault as the window shows it, and sends what the person
// does back as forms, one at a time: a form sent while another is on its way would cancel it.
  const root = document.getElementById('vault');
  if (!root) return;
  // What this page sets on the document, the window and the body ends with it.
  const life = settingsLife.signal;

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
  life.addEventListener('abort', () => clearTimeout(patience));

  /** Sends a request, after the ones before it have been taken. Gives its number. */
  function send(fields) {
    numbers += 1;
    queue.push({ number: numbers, fields });
    pump();
    return numbers;
  }

  function pump() {
    if (life.aborted || waiting !== null || !queue.length) return;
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

