const search = document.querySelector('#find');
const section = document.querySelector('#sections');
const results = document.querySelector('#matches');
const entries = [...document.querySelectorAll('.nav .item')];

function findSettings() {
  const query = search.value.trim().toLocaleLowerCase();
  results.replaceChildren();
  results.hidden = !query;
  section.hidden = !!query;
  if (!query) return;

  const heading = document.createElement('h2');
  heading.textContent = 'Search results';
  results.append(heading);
  for (const entry of entries) {
    const text = (entry.textContent + ' ' + entry.dataset.terms).toLocaleLowerCase();
    if (!query.split(/\s+/).every(word => text.includes(word))) continue;

    const link = entry.cloneNode(true);
    link.className = 'result-row';
    link.removeAttribute('aria-current');
    results.append(link);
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
  } else if (event.key === 'Enter') {
    results.querySelector('a')?.click();
  }
});

const siteFilter = document.querySelector('[data-filter-sites]');
siteFilter?.addEventListener('input', () => {
  const query = siteFilter.value.trim().toLocaleLowerCase();
  for (const row of document.querySelector('[data-site-list]').children) {
    row.hidden = !row.textContent.toLocaleLowerCase().includes(query);
  }
});

document.querySelector('.nav [aria-current="page"]')?.scrollIntoView({block: 'nearest', inline: 'nearest'});
findSettings();
