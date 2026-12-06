  // Questions that wait for a yes.

  const alertBox = el('dialog', 'vc-dialog vc-alert');
  document.body.append(alertBox);
  life.addEventListener('abort', () => alertBox.remove());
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
  life.addEventListener('abort', () => noteBox.remove());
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

