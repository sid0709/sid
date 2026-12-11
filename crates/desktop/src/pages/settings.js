const settingsScroll = document.querySelector('.scroll');

// The content as the page drew it, before any script changed it. inplace.js compares the next
// drawing of the page with this, so that only what has changed is changed.
const settingsDrawn = document.querySelector('#sections').cloneNode(true);

// The life of the page being shown. A page with scripts of its own (the Agent page, the Memory
// Vault, a game) sets things on the document, on the window and on the scrolling area, which
// outlast its content. It ties them to `settingsLife.signal`, and they are taken back when another
// page is shown in place (see inplace.js).
let settingsLife = new AbortController();
function endSettingsLife() {
  settingsLife.abort();
  settingsLife = new AbortController();
}

// Setup for content that can arrive without a page load (see inplace.js). It runs now, with the
// document, and again with the element that holds the content each time new content arrives.
const settingsSetups = [];
function onSettingsContent(setup) {
  settingsSetups.push(setup);
  setup(document);
}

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

document.addEventListener('dragstart', event => {
  const handle = event.target.closest('[data-download-drag]');
  if (!handle || !event.isTrusted) return;
  event.preventDefault();
  const token = handle.closest('.row').querySelector('input[name="sid_form_token"]')?.value;
  if (!token) return;
  // The browser process owns the file path. A drag asks about only the recorded download ID.
  fetch('sid://settings/apply/drag-download', {
    method: 'POST',
    body: new URLSearchParams({value: handle.dataset.downloadDrag, sid_form_token: token}),
  }).catch(() => {});
});

// A form that is not sent in place is posted as a page load, which starts the page over: keep
// where it was.
document.addEventListener('submit', event => {
  if (event.defaultPrevented || event.target.method !== 'post') return;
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

const settingsNav = document.querySelector('.nav');
try { settingsNav.scrollTop = Number(sessionStorage.getItem('settings-nav-scroll')) || 0; } catch {}
settingsNav.addEventListener('scroll', () => {
  try { sessionStorage.setItem('settings-nav-scroll', settingsNav.scrollTop); } catch {}
}, {passive: true});
function showCurrentSection() {
  settingsNav.querySelector('[aria-current="page"]')?.scrollIntoView({block: 'nearest', inline: 'nearest'});
}
showCurrentSection();

onSettingsContent(root => {
  const siteFilter = root.querySelector('[data-filter-sites]');
  siteFilter?.addEventListener('input', () => {
    const query = siteFilter.value.trim().toLocaleLowerCase();
    for (const row of document.querySelector('[data-site-list]').children) {
      row.hidden = !row.textContent.toLocaleLowerCase().includes(query);
    }
  });

  const libraryFilter = root.querySelector('[data-library-filter]');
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

  const pluginTabs = [...root.querySelectorAll('[data-plugin-tab]')];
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

  for (const editor of root.querySelectorAll('[data-search-edit]')) {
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

  const userAgent = root.querySelector('[data-user-agent]');
  if (userAgent) userAgent.textContent = navigator.userAgent;

  const clearData = root.querySelector('[data-clear-data]');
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
});

// Keyboard shortcuts are chosen by pressing them. The browser takes the keys it binds before a page
// sees them, so the page asks it to hand over the next chord (record-shortcut) and the browser
// gives the chord back as `window.sidShortcutRecorded` (see key_record.rs).
const isMac = /Mac/.test(navigator.platform);
function prettyChord(keys) {
  let rest = keys;
  const marks = [];
  for (let found = /^(ctrl|alt|shift|cmd)-/.exec(rest); found; found = /^(ctrl|alt|shift|cmd)-/.exec(rest)) {
    const word = found[1];
    marks.push(isMac ? {ctrl: '⌃', alt: '⌥', shift: '⇧', cmd: '⌘'}[word] : {ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', cmd: 'Win'}[word]);
    rest = rest.slice(found[0].length);
  }
  const named = {escape: 'Esc', enter: 'Enter', backspace: 'Backspace', delete: 'Delete', pageup: 'Page Up', pagedown: 'Page Down', left: '←', right: '→', up: '↑', down: '↓'};
  marks.push(named[rest] ?? (rest.length === 1 ? rest.toUpperCase() : rest[0].toUpperCase() + rest.slice(1)));
  return marks.join(isMac ? '' : '+');
}

onSettingsContent(root => {
  const holder = root.querySelector('[data-shortcut-taken]');
  if (!holder) return;
  const taken = JSON.parse(holder.dataset.shortcutTaken);
  const say = name => holder.dataset['msg' + name[0].toUpperCase() + name.slice(1)] ?? '';
  let recording = null;

  const request = (button, on) => {
    const token = button.closest('.row').querySelector('input[name="sid_form_token"]')?.value;
    if (!token) return;
    fetch('sid://settings/apply/record-shortcut', {
      method: 'POST',
      body: new URLSearchParams({value: on ? 'on' : 'off', sid_form_token: token}),
    }).catch(() => {});
  };
  const show = (button, note, state = '') => {
    const row = button.closest('.row');
    row.querySelector('[data-shortcut-note]').textContent = note;
    row.querySelector('[data-shortcut-note]').dataset.state = state;
  };
  const finish = (button, ask) => {
    if (recording !== button) return;
    recording = null;
    button.setAttribute('aria-pressed', 'false');
    if (ask) request(button, false);
  };

  for (const button of root.querySelectorAll('[data-shortcut-capture]')) {
    const form = button.form;
    const set = form.querySelector('button[type="submit"]');
    const value = form.elements.keys;
    set.disabled = true;
    button.addEventListener('click', () => {
      if (recording === button) {
        finish(button, true);
        button.textContent = prettyChord(button.dataset.shown ?? button.dataset.current);
        show(button, '');
        return;
      }
      if (recording) finish(recording, true);
      recording = button;
      button.setAttribute('aria-pressed', 'true');
      button.textContent = say('press');
      show(button, '');
      request(button, true);
    });
    button.addEventListener('blur', () => {
      if (recording !== button) return;
      finish(button, true);
      button.textContent = prettyChord(button.dataset.shown ?? button.dataset.current);
    });
    form.querySelector('[data-shortcut-default]')?.addEventListener('click', () => {
      value.value = '';
      form.requestSubmit();
    });
  }

  window.sidShortcutRecorded = ({keys, usable}) => {
    const button = recording;
    if (!button) return;
    finish(button, false);
    const form = button.form;
    const set = form.querySelector('button[type="submit"]');
    const shown = button.dataset.shown ?? button.dataset.current;
    // Escape on its own leaves the shortcut as it was.
    if (keys === 'escape') {
      button.textContent = prettyChord(shown);
      show(button, '');
      return;
    }
    if (!keys) {
      button.textContent = prettyChord(shown);
      set.disabled = true;
      show(button, say('unknown'), 'unknown');
      return;
    }
    button.textContent = prettyChord(keys);
    if (!usable) {
      set.disabled = true;
      show(button, say('need'), 'need');
      return;
    }
    const owner = taken.find(([chord, , command]) => chord === keys && command !== button.dataset.command);
    if (owner) {
      set.disabled = true;
      show(button, say('taken').replace('{}', owner[1]), 'taken');
      return;
    }
    button.dataset.shown = keys;
    // The command's own default is stored as no choice at all.
    form.elements.keys.value = keys === button.dataset.default ? '' : keys;
    set.disabled = keys === button.dataset.current;
    const isDefault = keys === button.dataset.default;
    show(button, isDefault ? say('default') : say('ready'), isDefault ? 'default' : 'ready');
  };
  settingsLife.signal.addEventListener('abort', () => {
    if (recording) request(recording, false);
    delete window.sidShortcutRecorded;
  });
});
