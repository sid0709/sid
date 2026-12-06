  // Files dropped on the list. The browser, not the page, knows where they are.

  const carriesFiles = event => Array.from(event.dataTransfer?.types ?? []).includes('Files');
  document.addEventListener('dragover', event => {
    if (!carriesFiles(event)) return;
    event.preventDefault();
    const over = list.contains(event.target);
    list.classList.toggle('vc-dropping', over);
    event.dataTransfer.dropEffect = over ? 'copy' : 'none';
  }, { signal: life });
  document.addEventListener('dragleave', event => {
    if (!event.relatedTarget) list.classList.remove('vc-dropping');
  }, { signal: life });
  document.addEventListener('drop', event => {
    if (!carriesFiles(event)) return;
    event.preventDefault();
    list.classList.remove('vc-dropping');
    if (list.contains(event.target)) send({ op: 'dropped' });
  }, { signal: life });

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
  }, { signal: life });

  render();
  // The vault may have changed since the page was made.
  send({ op: 'shown' });
