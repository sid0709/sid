// Settings > You and the Agent. Changes are posted to sid://settings/apply/agent/<name>, answered
// with what the page shows now; the window tells of changes made elsewhere with `sid-agent-state`.
// The page can be shown in place, so what it sets on the document, the window and the scrolling
// area ends with it (`settingsLife`, in settings.js).
(() => {
  const root = document.querySelector('[data-agent]');
  if (!root) return;
  const life = settingsLife.signal;

  const token = root.querySelector('input[name="sid_form_token"]')?.value ?? '';
  const icons = document.querySelector('#agent-icons').content;
  const machine = root.dataset.machine;
  let state = JSON.parse(root.querySelector('#agent-state').textContent);

  const make = (tag, className, text) => {
    const element = document.createElement(tag);
    if (className) element.className = className;
    if (text !== undefined) element.textContent = text;
    return element;
  };
  const iconOf = kind => icons.querySelector(`[data-icon="${kind}"] svg`).cloneNode(true);
  const providerInfo = key => icons.querySelector(`[data-provider-info="${key}"]`).dataset;
  const newRequest = () => `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;

  async function post(name, fields = {}) {
    const response = await fetch(`sid://settings/apply/agent/${name}`, {
      method: 'POST',
      body: new URLSearchParams({ ...fields, sid_form_token: token }),
    });
    const answer = await response.json();
    if (!response.ok) throw new Error(answer.error || `Sid answered ${response.status}.`);
    return answer;
  }

  const failure = root.querySelector('[data-agent-failure]');
  function report(error) {
    failure.textContent = error.message;
    failure.hidden = false;
  }
  function send(name, fields) {
    return post(name, fields).then(next => {
      failure.hidden = true;
      apply(next);
    }, report);
  }

  // The model key.

  const keyDetail = root.querySelector('[data-key-detail]');
  const keyMark = root.querySelector('[data-key-mark]');
  const providers = [...root.querySelectorAll('[data-provider]')];
  const removeKey = root.querySelector('[data-remove-key]');
  const keyForm = root.querySelector('[data-key-form]');
  const keyInput = root.querySelector('[data-key]');
  const keepKey = root.querySelector('[data-keep]');
  const outcomeLine = root.querySelector('[data-outcome]');
  const keyFoot = root.querySelector('[data-key-foot]');
  const keysPage = root.querySelector('[data-keys-page]');
  let provider = state.key.inUse || 'openrouter';
  // The check that is out, and what the last check or removal came to.
  let waiting = null;
  let outcome = null;

  function drawKey() {
    const { title, keys } = providerInfo(provider);
    const kept = state.key.kept.includes(provider);
    keyDetail.textContent = state.key.detail;
    keyMark.dataset.kept = String(state.key.kept.length > 0);
    for (const button of providers) {
      button.setAttribute('aria-pressed', String(button.dataset.provider === provider));
      button.disabled = !!waiting;
    }
    removeKey.hidden = !kept;
    removeKey.disabled = !!waiting;
    removeKey.textContent = `Remove the ${title} key`;
    keyInput.placeholder = kept ? `Paste a new ${title} key to replace it` : `Paste your ${title} key`;
    keyInput.disabled = !!waiting;
    keepKey.textContent = waiting ? 'Checking…' : 'Check and Keep';
    keepKey.disabled = !!waiting || !keyInput.value.trim();
    keyFoot.textContent = `The key is checked with ${title} once, then kept in Sid's .env file on this ${machine}, where the agent reads it. Nothing goes to a server of Sid's.`;
    keysPage.href = keys;
    outcomeLine.hidden = !outcome;
    outcomeLine.textContent = outcome?.message ?? '';
    outcomeLine.classList.toggle('refused', !!outcome && !outcome.ok);
  }

  function settleKey() {
    const result = state.keyResult;
    if (!waiting || result?.request !== waiting) return;
    waiting = null;
    outcome = result;
    if (result.ok) keyInput.value = '';
  }

  // Asks again while a check is out, in case the window's word of it is missed.
  function watchKey(request) {
    setTimeout(() => {
      if (waiting !== request || life.aborted) return;
      post('state').then(apply, () => {}).finally(() => watchKey(request));
    }, 1000);
  }

  for (const button of providers) {
    button.addEventListener('click', () => {
      if (waiting) return;
      provider = button.dataset.provider;
      outcome = null;
      drawKey();
    });
  }
  keyInput.addEventListener('input', drawKey);
  keyForm.addEventListener('submit', event => {
    event.preventDefault();
    const value = keyInput.value.trim();
    if (!value || waiting) return;
    const request = newRequest();
    waiting = request;
    outcome = null;
    drawKey();
    post('key-keep', { provider, value, request }).then(apply, error => {
      waiting = null;
      outcome = { ok: false, message: error.message };
      drawKey();
    });
    watchKey(request);
  });
  removeKey.addEventListener('click', () => {
    const chosen = provider;
    const { title } = providerInfo(chosen);
    ask(
      `Remove the ${title} key?`,
      `It is taken out of Sid's .env file. ${title} shows a key only once, so keep a copy if you will want it again.`,
      () => {
        const request = newRequest();
        post('key-remove', { provider: chosen, request }).then(next => {
          if (next.keyResult?.request === request && provider === chosen) outcome = next.keyResult;
          apply(next);
        }, report);
      },
    );
  });

  // The question asked before a key is removed. Escape cancels; no key confirms it.

  const veil = document.querySelector('[data-alert]');
  const alertBox = veil.querySelector('.alert');
  alertBox.tabIndex = -1;
  alertBox.style.outline = 'none';
  let confirmed = null;
  let asker = null;

  function ask(title, message, confirm) {
    veil.querySelector('[data-alert-title]').textContent = title;
    veil.querySelector('[data-alert-message]').textContent = message;
    confirmed = confirm;
    asker = document.activeElement;
    veil.hidden = false;
    alertBox.focus({ preventScroll: true });
  }

  function dismiss() {
    veil.hidden = true;
    confirmed = null;
    asker?.focus({ preventScroll: true });
  }

  veil.querySelector('[data-alert-cancel]').addEventListener('click', dismiss);
  veil.querySelector('[data-alert-remove]').addEventListener('click', () => {
    const confirm = confirmed;
    dismiss();
    confirm?.();
  });
  veil.addEventListener('keydown', event => {
    if (event.key !== 'Tab') return;
    const buttons = [...veil.querySelectorAll('button')];
    const at = buttons.indexOf(document.activeElement);
    const next = event.shiftKey ? (at <= 0 ? buttons.length - 1 : at - 1) : (at + 1) % buttons.length;
    event.preventDefault();
    buttons[next].focus();
  });

  // The plans: Claude or ChatGPT, run through the person's own program of it. The words are the
  // window's, so that none is written here.

  const planRows = [...root.querySelectorAll('[data-plan]')];
  const planCheck = root.querySelector('[data-plan-check]');
  const planServer = root.querySelector('[data-plan-server]');
  let planPoll = 0;
  life.addEventListener('abort', () => clearTimeout(planPoll));

  function drawPlans() {
    const { chosen, server, items } = state.plans;
    for (const row of planRows) {
      const item = items.find(item => item.key === row.dataset.plan);
      if (!item) continue;
      const using = item.key === chosen;
      row.querySelector('[data-plan-detail]').textContent = item.detail;
      const use = row.querySelector('[data-plan-use]');
      use.hidden = using;
      use.disabled = item.status !== 'ready';
      row.querySelector('[data-plan-stop]').hidden = !using;
    }
    const asking = items.some(item => item.status === 'checking');
    planCheck.disabled = asking;
    planServer.hidden = !server;
    clearTimeout(planPoll);
    if (asking) planPoll = setTimeout(() => post('plans', { action: 'read' }).then(apply, () => {}), 700);
  }

  for (const row of planRows) {
    row.querySelector('[data-plan-use]').addEventListener('click', () => send('subscription', { value: row.dataset.plan }));
    row.querySelector('[data-plan-stop]').addEventListener('click', () => send('subscription', { value: '' }));
  }
  planCheck.addEventListener('click', () => send('plans', { action: 'refresh' }));

  // The models, the two typed ones and the panel.

  const faces = [...root.querySelectorAll('[data-model]')];
  const unsetPills = [...root.querySelectorAll('[data-unset]')];
  const textFields = [...root.querySelectorAll('[data-text]')];
  const panel = root.querySelector('[data-panel]');

  function drawModels() {
    for (const face of faces) {
      // On a plan the driving model is the one that runs: the plan's own when the settings name another company's.
      const named = face.dataset.model === 'driving' && state.plan ? state.plan.driving : state.models[face.dataset.model];
      const value = (named ?? '').trim();
      face.querySelector('.popup-title').textContent = value || face.dataset.fallback;
      face.classList.toggle('unset', !value);
      if (face.dataset.model === 'driving') face.disabled = state.running;
    }
    for (const pill of unsetPills) pill.hidden = !(state.models[pill.dataset.unset] ?? '').trim();
    for (const field of textFields) {
      const value = state.models[field.dataset.text] ?? '';
      if (document.activeElement !== field && field.value !== value) field.value = value;
    }
    panel?.setAttribute('aria-checked', String(state.showPanel));
  }

  // A choice's text takes only the width of its longest line (at most 336), and the choice takes
  // the rest of the row. A wrapped line keeps the space it broke at, as the reference measures it.
  function fitRows() {
    const range = document.createRange();
    for (const row of root.querySelectorAll('.popup-row')) {
      const texts = row.querySelector('.texts');
      texts.style.width = '';
      let widest = 0;
      for (const part of texts.children) {
        range.selectNodeContents(part);
        const lines = range.getClientRects();
        const space = lines.length > 1 ? parseFloat(getComputedStyle(part).fontSize) * 0.27 : 0;
        for (const box of lines) widest = Math.max(widest, box.width + space);
      }
      if (widest) texts.style.width = `${Math.ceil(widest * 2) / 2}px`;
    }
  }
  let width = 0;
  const resized = new ResizeObserver(([entry]) => {
    if (entry.contentRect.width === width) return;
    width = entry.contentRect.width;
    fitRows();
  });
  resized.observe(root);
  life.addEventListener('abort', () => resized.disconnect());

  for (const face of faces) face.addEventListener('click', () => picker.toggle(face));
  for (const pill of unsetPills) {
    pill.addEventListener('click', () => send('model', { role: pill.dataset.unset, value: '' }));
  }
  for (const field of textFields) {
    field.addEventListener('input', () => send('text', { field: field.dataset.text, value: field.value }));
  }
  panel?.addEventListener('click', () => send('panel', { value: state.showPanel ? 'off' : 'on' }));
  for (const button of root.querySelectorAll('[data-reveal]')) {
    button.addEventListener('click', () => send('reveal', { target: button.dataset.reveal }));
  }

  // The model list.

  const picker = (() => {
    const element = document.querySelector('#model-picker');
    const query = element.querySelector('[data-picker-query]');
    const imagesOnly = element.querySelector('[data-picker-images]');
    const count = element.querySelector('[data-picker-count]');
    const trouble = element.querySelector('[data-picker-failure]');
    const list = element.querySelector('[data-picker-list]');
    const detail = element.querySelector('[data-picker-detail]');
    const effort = element.querySelector('[data-picker-effort]');
    const refresh = element.querySelector('[data-picker-refresh]');
    const spinner = element.querySelector('[data-picker-spinner]');
    let catalog = { version: -1, loading: false, failure: null, models: [] };
    let anchor = null;
    let poll = 0;
    life.addEventListener('abort', () => clearTimeout(poll));

    const matches = (model, words) => {
      const text = `${model.id} ${model.name}`.toLowerCase();
      return words.every(word => text.includes(word));
    };

    // While the agent runs on a plan, the models it thinks with are those of the plan's company, and no other's. The
    // picture's model is drawn with a key, which a plan is not.
    const planOf = role => (role && role !== 'image' ? state.plan : null);
    const runs = (plan, id) => !plan || id.startsWith(plan.vendor);

    function toggle(face) {
      if (anchor === face) {
        close();
        return;
      }
      close();
      anchor = face;
      face.setAttribute('aria-expanded', 'true');
      query.value = '';
      imagesOnly.checked = false;
      element.hidden = false;
      draw();
      list.scrollTop = 0;
      position();
      query.focus({ preventScroll: true });
      load('open');
    }

    function close(refocus = false) {
      if (!anchor) return;
      const face = anchor;
      anchor = null;
      clearTimeout(poll);
      element.hidden = true;
      face.setAttribute('aria-expanded', 'false');
      if (refocus) face.focus({ preventScroll: true });
    }

    async function load(action) {
      try {
        const answer = await post('catalog', { action, version: String(catalog.version) });
        catalog = { ...catalog, ...answer, models: answer.models ?? catalog.models };
      } catch (error) {
        catalog = { ...catalog, loading: false, failure: error.message };
      }
      if (!anchor || life.aborted) return;
      draw();
      clearTimeout(poll);
      if (catalog.loading) poll = setTimeout(() => load('read'), 700);
    }

    function row(model, selected) {
      const element = make('div', 'picker-row');
      element.setAttribute('role', 'option');
      element.setAttribute('aria-selected', String(selected));
      element.dataset.id = model.id;
      const text = make('div', 'row-text');
      text.append(make('span', 'name', model.name), make('span', 'id', model.id));
      const kinds = make('div', 'modalities');
      for (const kind of ['text', 'image', 'file', 'audio', 'video']) {
        if (!model.inputs.includes(kind)) continue;
        const mark = make('span');
        mark.title = kind;
        mark.append(iconOf(kind));
        kinds.append(mark);
      }
      const meta = make('div', 'row-meta');
      meta.append(kinds, make('span', 'price', model.shortPrice));
      element.append(text, meta);
      return element;
    }

    function draw() {
      const words = query.value.toLowerCase().split(/\s+/).filter(Boolean);
      const role = anchor?.dataset.model;
      const plan = planOf(role);
      const shown = catalog.models.filter(model =>
        runs(plan, model.id) && (!imagesOnly.checked || model.inputs.includes('image')) && matches(model, words));
      const typed = query.value.trim();
      const offered = typed.includes('/') && !typed.includes(' ') && runs(plan, typed)
        && !catalog.models.some(model => model.id === typed);
      query.placeholder = `Search ${catalog.models.length} models`;
      count.textContent = `${shown.length} shown`;
      spinner.hidden = !catalog.loading;
      refresh.hidden = catalog.loading;
      trouble.hidden = !catalog.failure;
      trouble.textContent = catalog.failure
        ? `${catalog.models.length ? 'Showing the last list fetched: ' : 'Could not load the models: '}${catalog.failure}`
        : '';
      const kept = state.models[role] ?? '';
      // A model of another company is not the one that runs on a plan: no row is chosen then, and the detail says so.
      const foreign = !!plan && !!kept && !runs(plan, kept);
      const chosen = foreign ? '' : kept;
      const rows = shown.map(model => row(model, model.id === chosen));
      if (offered) {
        const use = make('div', 'picker-row typed');
        use.setAttribute('role', 'option');
        use.dataset.id = typed;
        use.append(iconOf('keyboard'), make('span', '', `Use “${typed}” as the model id`));
        rows.unshift(use);
      }
      const top = list.scrollTop;
      list.replaceChildren(...rows);
      list.scrollTop = top;
      drawEffort(plan && role === 'driving' ? plan : null);
      drawDetail(chosen, plan, foreign);
    }

    // The efforts the plan's program takes, one of which the driving model is asked to think at.
    function drawEffort(plan) {
      effort.hidden = !plan;
      if (!plan) {
        effort.replaceChildren();
        return;
      }
      const label = make('span', 'label', plan.effort.label);
      label.title = plan.effort.help;
      const chips = plan.effort.items.map(item => {
        const chip = make('button', '', item.label);
        chip.type = 'button';
        chip.dataset.effort = item.key;
        chip.setAttribute('aria-pressed', String(item.key === plan.effort.current));
        return chip;
      });
      effort.replaceChildren(label, ...chips);
    }

    function grid(rows) {
      const element = make('div', 'grid');
      for (const [label, value] of rows) element.append(make('span', 'label', label), make('span', '', value));
      return element;
    }

    function head(title, caption, gap) {
      const element = make('div');
      element.style.display = 'grid';
      element.style.gap = gap;
      element.append(make('div', 'headline', title), make('div', 'caption', caption));
      return element;
    }

    function drawDetail(id, plan, foreign) {
      const model = catalog.models.find(model => model.id === id);
      if (!model) {
        if (foreign) {
          detail.replaceChildren(make('div', 'caption', plan.note));
          return;
        }
        detail.replaceChildren(head(id, "Not in OpenRouter's list as loaded, so nothing is known about it. It is passed to OpenRouter as typed.", '4px'));
        return;
      }
      const parts = [head(model.name, model.id, '2px')];
      if (!model.inputs.includes('image')) {
        const warning = make('div', 'warning');
        warning.append(iconOf('warning'), make('span', '', 'This model does not read images, and the agent sends it a screenshot every step.'));
        parts.push(warning);
      }
      parts.push(
        grid([
          ['Reads', model.inputs.join(', ')],
          ['Writes', model.outputs.join(', ')],
          ['Context', model.context],
          ['Max output', model.maxOutput],
          ['Reasoning', plan ? plan.reasoning : model.reasoning],
          ['Tools', model.tools ? 'yes' : 'no'],
          ['JSON output', model.json ? 'yes' : 'no'],
        ]),
      );
      // A plan is not paid for by the token.
      if (plan) parts.push(make('div', 'caption', plan.price));
      else {
        parts.push(make('div', 'price-head', 'Price'), grid(model.prices));
        for (const [threshold, prices] of model.tiers) parts.push(make('div', 'tier', threshold), grid(prices));
      }
      if (model.summary) parts.push(make('div', 'caption', model.summary));
      detail.replaceChildren(...parts);
    }

    // Under its choice and centred on it, above it when there is no room below, and else
    // wherever it fits.
    function position() {
      if (!anchor) return;
      const box = anchor.getBoundingClientRect();
      const { offsetWidth: across, offsetHeight: down } = element;
      const center = box.left + box.width / 2;
      const left = Math.max(8, Math.min(center - across / 2, innerWidth - across - 8));
      const gap = 11;
      let top = box.bottom + gap;
      let side = 'below';
      if (top + down > innerHeight - 8) {
        if (box.top - gap - down >= 8) {
          top = box.top - gap - down;
          side = 'above';
        } else {
          top = Math.max(8, innerHeight - down - 8);
          side = 'free';
        }
      }
      element.style.left = `${Math.round(left)}px`;
      element.style.top = `${Math.round(top)}px`;
      element.style.setProperty('--arrow', `${Math.round(center - left)}px`);
      element.classList.toggle('above', side === 'above');
      element.classList.toggle('free', side === 'free');
    }

    list.addEventListener('click', event => {
      const id = event.target.closest('[data-id]')?.dataset.id;
      if (id && anchor) send('model', { role: anchor.dataset.model, value: id });
    });
    effort.addEventListener('click', event => {
      const key = event.target.closest('[data-effort]')?.dataset.effort;
      if (key) send('effort', { value: key });
    });
    query.addEventListener('input', () => {
      list.scrollTop = 0;
      draw();
    });
    imagesOnly.addEventListener('change', () => {
      list.scrollTop = 0;
      draw();
    });
    refresh.addEventListener('click', () => load('refresh'));
    document.addEventListener('pointerdown', event => {
      if (anchor && !element.contains(event.target) && !anchor.contains(event.target)) close();
    }, { signal: life });
    addEventListener('resize', position, { signal: life });
    document.querySelector('.scroll').addEventListener('scroll', position, { passive: true, signal: life });

    return {
      toggle,
      close,
      update(changed) {
        if (!anchor) return;
        if (anchor.disabled) close();
        else if (changed) load('read');
        else draw();
      },
      get open() {
        return !!anchor;
      },
    };
  })();

  document.addEventListener('keydown', event => {
    if (event.key !== 'Escape') return;
    if (!veil.hidden) dismiss();
    else if (picker.open) picker.close(true);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }, { capture: true, signal: life });

  function apply(next) {
    if (life.aborted) return;
    const changed = ['version', 'loading', 'failure'].some(key => next.catalog[key] !== state.catalog[key]);
    state = next;
    settleKey();
    drawKey();
    drawPlans();
    drawModels();
    fitRows();
    picker.update(changed);
  }

  addEventListener('sid-agent-state', event => apply(event.detail), { signal: life });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) send('state');
  }, { signal: life });
  apply(state);
  send('plans', { action: 'open' });
})();
