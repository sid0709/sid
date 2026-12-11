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

// Keyboard shortcuts are changed in a dialog. A page cannot see the keys the browser binds (⌘T,
// ⌘W...), so while the dialog is open the browser holds every key pressed in this page and hands
// each chord to `window.sidShortcutRecorded` (see key_record.rs). The dialog shows the chord, says
// what already has it, and keeps it only when Save is pressed; Escape cancels, Enter saves.
const isMac = /Mac/.test(navigator.platform);
function keyParts(keys) {
  let rest = keys;
  const parts = [];
  for (let found = /^(ctrl|alt|shift|cmd)-/.exec(rest); found; found = /^(ctrl|alt|shift|cmd)-/.exec(rest)) {
    const word = found[1];
    parts.push(isMac ? {ctrl: '⌃', alt: '⌥', shift: '⇧', cmd: '⌘'}[word] : {ctrl: 'Ctrl', alt: 'Alt', shift: 'Shift', cmd: 'Win'}[word]);
    rest = rest.slice(found[0].length);
  }
  const named = {escape: 'Esc', enter: 'Enter', backspace: 'Backspace', delete: 'Delete', pageup: 'Page Up', pagedown: 'Page Down', left: '←', right: '→', up: '↑', down: '↓'};
  if (rest) parts.push(named[rest] ?? (rest.length === 1 ? rest.toUpperCase() : rest[0].toUpperCase() + rest.slice(1)));
  return parts;
}
function showKeys(holder, keys) {
  holder.replaceChildren(...keyParts(keys).map(part => {
    const cap = document.createElement('kbd');
    cap.className = 'keycap';
    cap.textContent = part;
    return cap;
  }));
}

// One dialog for every command; its buttons and the page's Change buttons are found when pressed,
// so that the page drawn again in place (inplace.js) keeps working without setting them up again.
const shortcutDialog = () => document.querySelector('[data-shortcut-dialog]');
let shortcutFor = null;
function shortcutRecord(on) {
  const token = shortcutDialog()?.querySelector('input[name="sid_form_token"]')?.value;
  if (!token) return;
  fetch('sid://settings/apply/record-shortcut', {
    method: 'POST',
    body: new URLSearchParams({value: on ? 'on' : 'off', sid_form_token: token}),
  }).catch(() => {});
}
function shortcutSay(dialog, name) {
  return dialog.dataset['msg' + name[0].toUpperCase() + name.slice(1)] ?? '';
}
function shortcutState(dialog, name, message = '') {
  dialog.querySelector('[data-shortcut-stage]').dataset.state = name;
  const status = dialog.querySelector('[data-shortcut-status]');
  status.dataset.state = name;
  status.textContent = message;
}
function openShortcut(button) {
  const dialog = shortcutDialog();
  if (!dialog) return;
  shortcutFor = {...button.dataset};
  dialog.querySelector('[data-shortcut-title]').textContent = shortcutSay(dialog, 'title').replace('{}', shortcutFor.label);
  showKeys(dialog.querySelector('[data-shortcut-preview]'), shortcutFor.current);
  showKeys(dialog.querySelector('[data-shortcut-default-keys]'), shortcutFor.default);
  dialog.querySelector('[data-shortcut-reset]').hidden = shortcutFor.current === shortcutFor.default;
  const form = dialog.querySelector('form');
  form.elements.name.value = shortcutFor.command;
  form.elements.keys.value = '';
  dialog.querySelector('[data-shortcut-save]').disabled = true;
  shortcutState(dialog, 'listening');
  dialog.showModal();
  shortcutRecord(true);
}
function closeShortcut() {
  if (!shortcutFor) return;
  shortcutFor = null;
  shortcutRecord(false);
  const dialog = shortcutDialog();
  if (dialog?.open) dialog.close();
}
function saveShortcut(keys) {
  const dialog = shortcutDialog();
  if (!dialog || !shortcutFor) return;
  const form = dialog.querySelector('form');
  form.elements.keys.value = keys;
  closeShortcut();
  form.requestSubmit();
}

document.addEventListener('click', event => {
  const change = event.target.closest('[data-shortcut-change]');
  if (change) openShortcut(change);
  else if (event.target.closest('[data-shortcut-cancel]')) closeShortcut();
  else if (event.target.closest('[data-shortcut-reset]')) saveShortcut('');
});
// The dialog closed some other way (Escape while the browser was not holding the keys, or the page
// drawn again): the keys are the page's again. `close` does not bubble.
document.addEventListener('close', event => {
  if (event.target.matches?.('[data-shortcut-dialog]')) closeShortcut();
}, true);
document.addEventListener('submit', event => {
  if (event.target.closest('[data-shortcut-dialog]')) closeShortcut();
}, true);
addEventListener('pagehide', closeShortcut);

window.sidShortcutRecorded = ({keys, usable}) => {
  const dialog = shortcutDialog();
  if (!shortcutFor || !dialog?.open) return;
  const save = dialog.querySelector('[data-shortcut-save]');
  const form = dialog.querySelector('form');
  if (keys === 'escape') { closeShortcut(); return; }
  if (keys === 'enter') {
    if (!save.disabled) saveShortcut(form.elements.keys.value);
    return;
  }
  if (!keys) { shortcutState(dialog, 'unknown', shortcutSay(dialog, 'unknown')); return; }
  showKeys(dialog.querySelector('[data-shortcut-preview]'), keys);
  save.disabled = true;
  if (!usable) { shortcutState(dialog, 'need', shortcutSay(dialog, 'need')); return; }
  if (keys === shortcutFor.current) { shortcutState(dialog, 'current', shortcutSay(dialog, 'current')); return; }
  // The keys in use as the page was last drawn.
  const taken = JSON.parse(dialog.dataset.shortcutTaken);
  const owner = taken.find(([chord, , name]) => chord === keys && name !== shortcutFor.command);
  if (owner) { shortcutState(dialog, 'taken', shortcutSay(dialog, 'taken').replace('{}', owner[1])); return; }
  // The command's own default is kept as no choice at all.
  form.elements.keys.value = keys === shortcutFor.default ? '' : keys;
  save.disabled = false;
  if (keys === shortcutFor.default) shortcutState(dialog, 'default', shortcutSay(dialog, 'default'));
  else shortcutState(dialog, 'ready', shortcutSay(dialog, 'ready'));
};
