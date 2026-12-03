const search = document.querySelector('#find');
const sections = document.querySelector('#sections');
const results = document.querySelector('#matches');
const pages = [...sections.querySelectorAll('[data-page]')];

function findSettings() {
  const query = search.value.trim().toLocaleLowerCase();
  results.replaceChildren();
  results.hidden = !query;
  sections.hidden = !!query;
  if (!query) return;

  const title = document.createElement('h2');
  title.textContent = 'Search results';
  results.append(title);
  for (const page of pages) {
    const section = page.dataset.title;
    const rows = [...page.querySelectorAll('.row')];
    const matches = rows.filter(row => row.textContent.toLocaleLowerCase().includes(query));
    if (!matches.length && !section.toLocaleLowerCase().includes(query)) continue;

    const heading = document.createElement('a');
    heading.className = 'result-row';
    heading.href = 'sid://settings/' + page.dataset.page;
    const label = document.createElement('strong');
    label.textContent = section;
    heading.append(label);
    results.append(heading);
    if (matches.length) {
      const card = document.createElement('div');
      card.className = 'card';
      for (const row of matches) card.append(row.cloneNode(true));
      results.append(card);
    }
  }
  if (results.childElementCount === 1) {
    const message = document.createElement('p');
    message.textContent = 'No settings match your search.';
    results.append(message);
  }
}

search.addEventListener('input', findSettings);
search.addEventListener('keydown', event => {
  if (event.key === 'Escape') {
    search.value = '';
    findSettings();
  }
});
findSettings();
