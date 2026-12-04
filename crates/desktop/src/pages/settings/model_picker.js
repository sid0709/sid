(() => {
  const dialog = document.querySelector('#model-picker');
  if (!dialog) return;

  const query = dialog.querySelector('#model-query');
  const photos = dialog.querySelector('#model-images');
  const options = dialog.querySelector('#model-options');
  const info = dialog.querySelector('#model-info');
  const count = dialog.querySelector('#model-count');
  const status = dialog.querySelector('#model-status');
  const refresh = dialog.querySelector('#model-refresh');
  const save = dialog.querySelector('#model-save');
  const keep = dialog.querySelector('#model-keep');
  let catalog = JSON.parse(document.querySelector('#model-catalog').textContent);
  let selected = '';
  let fallback = '';
  let imageOutput = false;
  let refreshing = false;

  const validId = value => /^[a-zA-Z0-9_.:/@~-]{1,150}$/.test(value);
  const usd = price => price != null && Number.isFinite(Number(price))
    ? new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 4 }).format(Number(price) * 1e6)
    : '—';

  function render() {
    const words = query.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const results = catalog.filter(model =>
      (!photos.checked || model.architecture.input_modalities.includes('image')) &&
      (!imageOutput || model.architecture.output_modalities.includes('image')) &&
      words.every(word => (model.name + ' ' + model.id).toLowerCase().includes(word)));
    const typed = query.value.trim();
    const custom = validId(typed) && !catalog.some(model => model.id === typed);
    count.textContent = results.length + ' models';
    options.replaceChildren();
    for (const [id, name, hint] of [
      ['', fallback, ''],
      ...(custom ? [[typed, 'Use this model ID', typed]] : []),
      ...results.map(model => [model.id, model.name, model.id]),
    ]) {
      const choice = document.createElement('button');
      const label = document.createElement('span');
      choice.type = 'button';
      choice.className = 'model-option';
      choice.dataset.model = id;
      choice.setAttribute('aria-pressed', id === selected);
      label.textContent = name;
      choice.append(label);
      if (hint) {
        const description = document.createElement('small');
        description.textContent = hint;
        choice.append(description);
      }
      options.append(choice);
    }
    renderSelection();
  }

  function renderSelection() {
    save.elements.value.value = selected;
    for (const option of options.children) option.setAttribute('aria-pressed', option.dataset.model === selected);
    const model = catalog.find(item => item.id === selected);
    info.hidden = !selected;
    info.textContent = '';
    if (!model) {
      info.textContent = selected;
      return;
    }
    const reads = model.architecture.input_modalities.join(', ') || '—';
    const writes = model.architecture.output_modalities.join(', ') || '—';
    const context = model.context_length ? model.context_length.toLocaleString() + ' tokens' : '—';
    const prices = usd(model.pricing.prompt) + ' in · ' + usd(model.pricing.completion) + ' out per million tokens';
    for (const [label, text] of [['Reads', reads], ['Writes', writes], ['Context', context], ['Price', prices]]) {
      const title = document.createElement('strong');
      const description = document.createElement('span');
      title.textContent = label;
      description.textContent = text;
      info.append(title, description);
    }
  }

  for (const trigger of document.querySelectorAll('[data-model-key]')) {
    trigger.addEventListener('click', () => {
      const {modelKey, modelTitle, modelValue, modelDefault} = trigger.dataset;
      dialog.querySelector('h2').textContent = modelTitle;
      save.action = 'sid://settings/apply/' + modelKey + '?back=agent';
      selected = modelValue;
      fallback = modelDefault;
      imageOutput = modelKey === 'agent-image';
      query.value = '';
      photos.checked = false;
      keep.disabled = false;
      dialog.showModal();
      render();
      options.scrollTop = 0;
      query.focus();
      if (!catalog.length && !refreshing && status.hidden) refresh.requestSubmit();
    });
  }
  options.addEventListener('click', event => {
    const option = event.target.closest('[data-model]');
    if (option) {
      selected = option.dataset.model;
      renderSelection();
    }
  });
  query.addEventListener('input', render);
  photos.addEventListener('change', render);
  dialog.addEventListener('click', event => {
    if (event.target !== dialog) return;
    const bounds = dialog.getBoundingClientRect();
    if (event.clientX < bounds.left || event.clientX > bounds.right ||
        event.clientY < bounds.top || event.clientY > bounds.bottom) dialog.close();
  });
  refresh.addEventListener('submit', event => {
    if (refreshing) {
      event.preventDefault();
      return;
    }
    refreshing = true;
    refresh.querySelector('button').disabled = true;
    status.hidden = false;
    status.textContent = 'Loading models…';
  });
  window.addEventListener('sid-model-catalog', event => {
    refreshing = false;
    refresh.querySelector('button').disabled = false;
    if (Array.isArray(event.detail.models)) catalog = event.detail.models;
    status.textContent = event.detail.error || '';
    status.hidden = !event.detail.error;
    render();
  });
})();
