const find = document.querySelector('#find');
const erase = document.querySelector('.erase');
const sections = document.querySelector('#sections');
const matches = document.querySelector('#matches');
const index = document.querySelector('#settings-index').content;

function wordsOf(query) {
  return query.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean);
}

function includesWords(text, words) {
  const lower = text.toLocaleLowerCase();
  return words.every(word => lower.includes(word));
}

function goTo(href, query) {
  return href.startsWith('sid://settings/') ? href + '?find=' + encodeURIComponent(query) : href;
}

function resultFor(entry, query, words) {
  const rows = [...entry.querySelectorAll('.row')];
  const hits = rows.filter(row => includesWords(row.textContent, words));
  const {href, title, terms} = entry.dataset;
  if (!hits.length && !includesWords(title + ' ' + terms, words)) return null;

  const result = entry.cloneNode(false);
  const head = entry.querySelector('.found-head').cloneNode(true);
  const go = document.createElement('a');
  go.className = 'go';
  go.href = goTo(href, query);
  go.textContent = 'Go to ' + title;
  head.append(go);
  result.append(head);

  const card = document.createElement('div');
  card.className = 'card';
  for (const hit of (hits.length ? hits : rows.slice(0, 2))) {
    const row = hit.cloneNode(true);
    row.href = goTo(href, hit.querySelector('strong').textContent);
    if (hits.length) row.classList.add('lit');
    card.append(row);
  }
  if (card.childElementCount) result.append(card);
  return result;
}

function findSettings() {
  const query = find.value.trim();
  const words = wordsOf(query);
  matches.replaceChildren();
  erase.hidden = !find.value;
  matches.hidden = !words.length;
  sections.hidden = !!words.length;
  document.body.classList.toggle('finding', !!words.length);
  if (!words.length) return;

  settingsScroll.scrollTop = 0;
  const list = document.createElement('div');
  list.className = 'found-list';
  for (const entry of index.children) {
    const result = resultFor(entry, query, words);
    if (result) list.append(result);
  }
  const count = list.childElementCount;
  const heading = document.createElement('h2');
  if (count) {
    heading.textContent = (count === 1 ? '1 section matches' : count + ' sections match') + ' “' + query + '”';
    matches.append(heading, list);
  } else {
    const hint = document.createElement('p');
    hint.textContent = 'Try another word, or look through the sections on the left.';
    heading.textContent = 'No settings match “' + query + '”.';
    const empty = document.createElement('div');
    empty.className = 'empty-results';
    empty.append(heading, hint);
    matches.append(empty);
  }
}

find.addEventListener('input', findSettings);
erase.addEventListener('click', () => {
  find.value = '';
  findSettings();
  find.focus();
});
find.addEventListener('keydown', event => {
  if (event.key === 'Escape' && find.value) erase.click();
  else if (event.key === 'Enter') (matches.querySelector('.row') ?? matches.querySelector('.go'))?.click();
});
document.querySelector('.search').addEventListener('click', event => {
  if (!event.target.closest('button')) find.focus();
});

// A search that led to this section lights the rows it matched.
function lightFound() {
  const words = wordsOf(sections.dataset.find);
  if (!words.length) return;
  for (const row of sections.querySelectorAll('.row')) {
    row.classList.toggle('lit', includesWords(row.textContent, words));
  }
  sections.querySelector('.lit')?.scrollIntoView({block: 'nearest'});
}

onSettingsContent(() => {
  lightFound();
  findSettings();
});
