const settingsScroll = document.querySelector('.scroll');

document.addEventListener('click', event => {
  const opener = event.target.closest('[data-open-sheet]');
  if (opener) {
    opener.nextElementSibling.showModal();
    return;
  }
  const closer = event.target.closest('[data-close-sheet]');
  closer?.closest('dialog').close();
});

document.addEventListener('change', event => {
  const select = event.target.closest('.auto-select select');
  select?.form.requestSubmit();
});

document.addEventListener('submit', event => {
  if (event.target.method !== 'post') return;
  try {
    sessionStorage.setItem('settings-scroll', JSON.stringify({
      section: document.body.dataset.section,
      top: settingsScroll.scrollTop,
    }));
  } catch {}
});

try {
  const position = JSON.parse(sessionStorage.getItem('settings-scroll'));
  sessionStorage.removeItem('settings-scroll');
  if (position?.section === document.body.dataset.section) {
    settingsScroll.scrollTop = position.top;
  }
} catch {}

const siteFilter = document.querySelector('[data-filter-sites]');
siteFilter?.addEventListener('input', () => {
  const query = siteFilter.value.trim().toLocaleLowerCase();
  for (const row of document.querySelector('[data-site-list]').children) {
    row.hidden = !row.textContent.toLocaleLowerCase().includes(query);
  }
});

const libraryFilter = document.querySelector('[data-library-filter]');
libraryFilter?.addEventListener('input', () => {
  const query = libraryFilter.value.trim().toLowerCase();
  let visible = false;
  for (const row of document.querySelectorAll('[data-library-entry]')) {
    row.hidden = !row.textContent.toLowerCase().includes(query);
    visible ||= !row.hidden;
  }
  for (const group of document.querySelectorAll('[data-library-group]')) {
    group.hidden = !group.querySelector('[data-library-entry]:not([hidden])');
  }
  document.querySelector('[data-library-empty]').hidden = visible;
});

const settingsNav = document.querySelector('.nav');
try { settingsNav.scrollTop = Number(sessionStorage.getItem('settings-nav-scroll')) || 0; } catch {}
settingsNav.addEventListener('scroll', () => {
  try { sessionStorage.setItem('settings-nav-scroll', settingsNav.scrollTop); } catch {}
}, {passive: true});
const activeSection = settingsNav.querySelector('[aria-current="page"]');
activeSection?.scrollIntoView({block: 'nearest', inline: 'nearest'});

const pluginTabs = [...document.querySelectorAll('[data-plugin-tab]')];
if (pluginTabs.length) {
  function selectPluginTab(name) {
    for (const tab of pluginTabs) {
      const selected = tab.dataset.pluginTab === name;
      tab.setAttribute('aria-selected', selected);
      tab.tabIndex = selected ? 0 : -1;
      document.getElementById(tab.getAttribute('aria-controls')).hidden = !selected;
    }
    try { sessionStorage.setItem('settings-plugin-tab', name); } catch {}
  }
  const query = new URLSearchParams(location.search);
  let tab = query.get('tab');
  if (!tab && query.get('find')?.toLowerCase().includes('mcp')) tab = 'mcps';
  try { tab ||= sessionStorage.getItem('settings-plugin-tab'); } catch {}
  selectPluginTab(tab === 'mcps' ? 'mcps' : 'skills');
  for (const button of pluginTabs) {
    button.addEventListener('click', () => selectPluginTab(button.dataset.pluginTab));
    button.addEventListener('keydown', event => {
      if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
      event.preventDefault();
      const other = pluginTabs.find(tab => tab !== button);
      selectPluginTab(other.dataset.pluginTab);
      other.focus();
    });
  }
}

for (const editor of document.querySelectorAll('[data-search-edit]')) {
  const {title, keyword, original, value} = editor.elements;
  for (const input of [title, keyword, value]) input.required = true;
  if (!original.value) {
    const shortcut = name => name.trim().toLowerCase().replace(/[^a-z0-9@._-]/g, '').slice(0, 40);
    let previous = shortcut(title.value);
    title.addEventListener('input', () => {
      const next = shortcut(title.value);
      if (keyword.value === previous) keyword.value = next;
      previous = next;
    });
  }
}

const userAgent = document.querySelector('[data-user-agent]');
if (userAgent) userAgent.textContent = navigator.userAgent;

const clearData = document.querySelector('[data-clear-data]');
if (clearData) {
  const range = clearData.querySelector('select[name="range"]');
  const note = clearData.querySelector('[data-clear-range-note]');
  const apply = clearData.querySelector('[data-open-sheet]');
  const syncRange = () => {
    const recent = range.value !== '0';
    note.hidden = !recent;
    for (const box of clearData.querySelectorAll('[data-all-time]')) box.disabled = recent;
    apply.disabled = !clearData.querySelector('input:checked:enabled');
  };
  clearData.addEventListener('change', syncRange);
  syncRange();
}
