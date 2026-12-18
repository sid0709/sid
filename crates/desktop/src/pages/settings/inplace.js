// Settings changes where it stands. A switch, a choice or a link in Settings used to load a whole
// new page: its forms post and the server answers with a redirect to a page drawn afresh, and its
// links are page loads. This asks for the same page and changes the page that is open to be it,
// so the list of sections, the search box, the scroll position and the focus stay as they are.
//
// - Another page: its content comes in, and so do the scripts of a page that has some of its own
//   (marked `data-page`). The scripts of the page it replaces end first: see `settingsLife` in
//   settings.js.
// - The same page, drawn again after a change: only what is different is changed. A switch that
//   was turned shows its new state and nothing else is touched, so nothing flashes, moves or
//   loses its hover. When more changed than that (a row came or went), the content comes in again.
(() => {
  const sections = document.querySelector('#sections');
  const overlays = document.querySelector('#overlays');
  const nav = document.querySelector('.nav');
  const search = document.querySelector('#find');
  // The newest change asked for. The answer to an older one is dropped.
  let latest = 0;
  // The address of the page being shown, without its fragment.
  let shown = location.pathname + location.search;
  // The content and the list of sections as the server drew them for the page being shown. A
  // script changes the page that is open, so what comes next is compared with these instead.
  let drawn = settingsDrawn;
  let drawnNav = nav.cloneNode(true);
  // Whether the page being shown has scripts of its own, which draw into it.
  let scripted = !!document.querySelector('script[data-page]');
  // What the page showed of a change before the server answered, to take back when it does.
  const previews = [];
  // What was made and put into the page that is open, to be set up like the rest of a page.
  const arrived = [];

  // The address `value` names when it is in Settings, else null. (The scheme and the host, not
  // `origin`: what that says of a scheme of Sid's own depends on how it was registered.)
  function ownAddress(value) {
    try {
      const url = new URL(value, location.href);
      return url.protocol === location.protocol && url.host === location.host ? url : null;
    } catch {
      return null;
    }
  }

  // The address of a link that can be followed in place: the plain click of a link to another
  // page of Settings.
  function ownLink(link, event) {
    if (event.defaultPrevented || event.button !== 0) return null;
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return null;
    if (link.target || link.hasAttribute('download')) return null;
    if (link.getAttribute('href')?.startsWith('#')) return null;
    const url = ownAddress(link.href);
    return url && !url.pathname.startsWith('/apply/') ? url : null;
  }

  // Whether the answer to a form can be taken in place: it is a built-in one that changes a
  // setting. The Agent and Memory Vault pages talk to Sid in their own way.
  function ownForm(form, submitter) {
    if (form.method !== 'post' || form.target) return false;
    if (form.enctype === 'multipart/form-data' || form.querySelector('input[type="file"]')) return false;
    for (const name of ['formaction', 'formmethod', 'formtarget']) {
      if (submitter?.hasAttribute(name)) return false;
    }
    const url = ownAddress(form.action);
    return !!url && /^\/apply\/(?!agent\/|vault$)/.test(url.pathname);
  }

  // The page at `address`, drawn as a page load would draw it, or null when it is not a page of
  // Settings.
  async function fetchPage(address, init) {
    const response = await fetch(address, {...init, cache: 'no-store'});
    if (!response.ok) return null;
    const doc = new DOMParser().parseFromString(await response.text(), 'text/html');
    const content = doc.querySelector('#sections');
    if (!content || !doc.body.dataset.section) return null;
    return {doc, content, url: response.url || address};
  }

  function setAttribute(element, name, value) {
    if (value === null) element.removeAttribute(name);
    else element.setAttribute(name, value);
  }

  // What names a control across a redraw: the form it belongs to, and which of its controls it is.
  function focusKey(element) {
    if (!element || !sections.contains(element)) return null;
    return [
      element.form?.getAttribute('action'),
      element.tagName,
      element.name,
      // A switch's value turns over with it.
      element.matches('.switch') ? '' : element.value,
      element.getAttribute('aria-label'),
      element.getAttribute('href'),
      element.id,
    ].join('\n');
  }

  function refocus(key) {
    if (key === null) return;
    for (const element of sections.querySelectorAll('button, input, select, textarea, a[href]')) {
      if (focusKey(element) === key) {
        element.focus({preventScroll: true});
        return;
      }
    }
  }

  // A switch or a choice shows what was asked for as soon as it is asked, without waiting for the
  // answer. Returns what is still moving, so that a redraw can wait for it.
  function previewChange(button) {
    if (button?.matches('.switch')) {
      const checked = button.getAttribute('aria-checked');
      const value = button.getAttribute('value');
      previews.push(() => {
        setAttribute(button, 'aria-checked', checked);
        setAttribute(button, 'value', value);
      });
      const on = checked !== 'true';
      button.setAttribute('aria-checked', String(on));
      button.value = on ? 'off' : 'on';
    } else if (button?.matches('.segment button')) {
      const choices = Array.from(button.form.querySelectorAll('button'));
      const pressed = choices.map(choice => choice.getAttribute('aria-pressed'));
      previews.push(() => choices.forEach((choice, at) => setAttribute(choice, 'aria-pressed', pressed[at])));
      for (const choice of choices) choice.setAttribute('aria-pressed', String(choice === button));
    } else {
      return [];
    }
    return button.getAnimations({subtree: true}).map(animation => animation.finished);
  }

  // The answer is the truth: what was shown ahead of it is taken back, and what it says is put in.
  function undoPreviews() {
    while (previews.length) previews.pop()();
  }

  // A control that was used shows what was done to it, whatever its attributes say. This sets it
  // to what the page that came back says, unless the person is typing in it.
  function matchControl(live, next) {
    if (live.localName === 'select') {
      live.selectedIndex = next.selectedIndex;
    } else if (live.type === 'checkbox' || live.type === 'radio') {
      live.checked = next.checked;
    } else if (live.type !== 'file' && live !== document.activeElement) {
      live.value = next.value;
    }
  }

  // Works out what to change in `live` (what is shown) to make it what `next` (what came back)
  // is, given `old` (what was drawn for `live`). The changes are collected, not made, so that
  // nothing is touched unless all of it can be told. Returns false when it cannot: the page that
  // is shown is no longer as it was drawn (a script drew into it), or an element came or went.
  function plan(live, old, next, changes) {
    if (live?.nodeName !== next.nodeName || old.nodeName !== next.nodeName) return false;
    if (next.nodeType !== Node.ELEMENT_NODE) {
      if (old.nodeValue !== next.nodeValue) changes.push(() => { live.nodeValue = next.nodeValue; });
      return true;
    }
    if (old.isEqualNode(next)) return true;
    for (const name of new Set([...old.getAttributeNames(), ...next.getAttributeNames()])) {
      const value = next.getAttribute(name);
      if (old.getAttribute(name) !== value) changes.push(() => setAttribute(live, name, value));
    }
    // A script draws what is inside an element that says so; the server drew nothing there.
    if (!next.hasAttribute('data-drawn-by-script') && !planChildren(live, old, next, changes)) return false;
    if (/^(INPUT|SELECT|TEXTAREA)$/.test(next.nodeName)) changes.push(() => matchControl(live, next));
    return true;
  }

  // What names a node among its brothers: what it is, and its first label.
  function keyOf(node) {
    if (node.nodeType !== Node.ELEMENT_NODE) return node.nodeName;
    const label = node.querySelector('strong, h1, h2, h3, legend, label');
    return `${node.nodeName}|${node.id}|${label ? label.textContent.trim() : ''}`;
  }

  // For each of the new brothers, which of the old ones it is (by name, in the same order), or
  // -1 when it is new. An old one that is not named came out.
  function align(before, after) {
    const pool = new Map();
    before.forEach((node, at) => {
      const key = keyOf(node);
      if (!pool.has(key)) pool.set(key, []);
      pool.get(key).push(at);
    });
    let last = -1;
    return after.map(node => {
      const queue = pool.get(keyOf(node)) ?? [];
      // The old ones before the last one named are out of order, so they are not this one.
      while (queue.length && queue[0] <= last) queue.shift();
      if (!queue.length) return -1;
      last = queue.shift();
      return last;
    });
  }

  // The part of `plan` that is about what is inside an element. When the same kinds of node are
  // there as before, each is the one it was. When some came or went (a switch that shows more
  // choices when it is on), the ones that are still there keep their place and are changed, and
  // only those that came are made and put in.
  function planChildren(live, old, next, changes) {
    const have = Array.from(live.childNodes);
    const before = Array.from(old.childNodes);
    const after = Array.from(next.childNodes);
    if (have.length !== before.length) return false;
    if (before.length === after.length && after.every((node, at) => node.nodeName === before[at].nodeName)) {
      return after.every((node, at) => plan(have[at], before[at], node, changes));
    }
    const placed = align(before, after);
    const kept = new Set(placed.filter(at => at >= 0));
    for (let at = 0; at < after.length; at++) {
      if (placed[at] >= 0 && !plan(have[placed[at]], before[placed[at]], after[at], changes)) return false;
    }
    changes.push(() => {
      have.forEach((node, at) => {
        if (!kept.has(at)) node.remove();
      });
      let following = null;
      for (let at = after.length - 1; at >= 0; at--) {
        if (placed[at] >= 0) {
          following = have[placed[at]];
          continue;
        }
        const node = document.importNode(after[at], true);
        live.insertBefore(node, following);
        arrived.push(node);
        following = node;
      }
    });
    return true;
  }

  // What has changed between the content that is shown and the content that came back, as changes
  // to make; null when that cannot be told, and the content has to come in again.
  function changesFor({doc, content}) {
    if (scripted || doc.querySelector('script[data-page]')) return null;
    const changes = [];
    return plan(sections, drawn, content, changes) ? changes : null;
  }

  // The list of sections, as the page that came back has it: the mark moves from one section to
  // the next, and nothing else in it is touched. The link being used keeps its focus.
  function showNav(next) {
    if (!next) return;
    const changes = [];
    if (plan(nav, drawnNav, next, changes)) {
      for (const change of changes) change();
    } else {
      const focused = nav.contains(document.activeElement)
        ? document.activeElement.getAttribute('href')
        : null;
      const top = nav.scrollTop;
      nav.innerHTML = next.innerHTML;
      nav.scrollTop = top;
      if (focused) nav.querySelector(`a[href="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
    }
    drawnNav = next;
    showCurrentSection();
  }

  // What makes a page what it is outside its content: the theme, the style, the title.
  function showFrame(doc) {
    const root = document.documentElement;
    root.dataset.theme = doc.documentElement.dataset.theme;
    // The tint editor previews on the page itself; what was saved is in the style.
    root.style.removeProperty('--canvas');
    const style = document.head.querySelector('style');
    const next = doc.head.querySelector('style');
    if (next && style.textContent !== next.textContent) style.textContent = next.textContent;
    // The title over the list of sections is outside the list, in the language of the screens.
    const brand = document.querySelector('.brand');
    const nextBrand = doc.querySelector('.brand');
    if (brand && nextBrand && brand.textContent !== nextBrand.textContent) brand.textContent = nextBrand.textContent;
    document.title = doc.title;
    document.body.dataset.section = doc.body.dataset.section;
  }

  // Sets up what came into the page that is open, as the content of a page is set up, but only
  // what came: the rest has been set up already. The root the setups are given holds those nodes.
  function setUp(nodes) {
    if (!nodes.length) return;
    const all = selector => nodes.flatMap(node => node.nodeType === Node.ELEMENT_NODE
      ? [...(node.matches(selector) ? [node] : []), ...node.querySelectorAll(selector)]
      : []);
    const root = {querySelector: selector => all(selector)[0] ?? null, querySelectorAll: all};
    for (const setup of settingsSetups) setup(root);
  }

  // The scripts of a page that arrives do not run by themselves: they are made again, and those run.
  function run(script) {
    const copy = document.createElement('script');
    copy.textContent = script.textContent;
    document.body.append(copy);
    copy.remove();
  }

  // Puts all of the content in, with what hangs outside it (the page's dialogs), and runs the
  // scripts of a page that has some. `fresh` is for another page than the one shown.
  function replaceContent({doc, content}, fresh) {
    const scripts = Array.from(doc.querySelectorAll('script[data-page]'));
    if (fresh || scripted || scripts.length) endSettingsLife();
    previews.length = 0;
    const copy = node => document.importNode(node, true);
    sections.replaceChildren(...Array.from(content.childNodes, copy));
    overlays.replaceChildren(...Array.from(doc.querySelector('#overlays')?.childNodes ?? [], copy));
    // The same page drawn again does not come in again, as the page that is new does.
    if (!fresh) {
      for (const panel of sections.querySelectorAll('.panel')) panel.style.animation = 'none';
    }
    for (const setup of settingsSetups) setup(sections);
    for (const script of scripts) run(script);
    drawn = content;
    scripted = scripts.length > 0;
  }

  // Puts the page that came back in the page that is open. Everything that makes a page what it
  // is outside its content is looked at again: the theme, the title, the list of sections.
  // `changes` are what to change when the same page is drawn again and it can be told what changed.
  function show(page, navigated, changes = null) {
    const {doc, content} = page;
    showFrame(doc);
    if (navigated) search.value = doc.querySelector('#find')?.getAttribute('value') ?? '';
    showNav(doc.querySelector('.nav'));
    sections.dataset.find = content.dataset.find ?? '';
    if (changes) {
      undoPreviews();
      arrived.length = 0;
      for (const change of changes) change();
      setUp(arrived.splice(0));
      drawn = content;
      // A sheet that was opened is not in the page the server drew: it goes, as it did when the
      // whole page was drawn again.
      for (const sheet of sections.querySelectorAll('dialog[open]')) sheet.close();
    } else {
      replaceContent(page, navigated);
    }
    if (navigated) settingsScroll.scrollTop = 0;
  }

  // Shows another page of Settings, as a page load would.
  function arrive(page, push) {
    if (push) history.pushState(null, '', page.url);
    shown = location.pathname + location.search;
    show(page, true);
  }

  // Goes to `address`, adding it to the history when `push` says so. A page that cannot be shown
  // here is loaded the usual way.
  async function go(address, push) {
    const mine = ++latest;
    let page = null;
    try {
      page = await fetchPage(address);
    } catch {}
    if (mine !== latest) return;
    if (!page) {
      if (push) location.assign(address);
      else location.reload();
      return;
    }
    arrive(page, push);
  }

  // Sends a form and takes its answer: the same page drawn again, or another page it leads to.
  async function post(form, submitter) {
    const mine = ++latest;
    const fields = new URLSearchParams(new FormData(form, submitter));
    for (const secret of form.querySelectorAll('input[type="password"]')) secret.value = '';
    const key = focusKey(document.activeElement);
    const top = settingsScroll.scrollTop;
    const moving = previewChange(submitter);
    let page = null;
    try {
      page = await fetchPage(form.action, {method: 'POST', body: fields});
    } catch {}
    if (mine !== latest) return;
    if (!page) {
      // The change was sent, or it was not: draw what the page really is.
      location.reload();
      return;
    }
    // A page can be named in more than one way (the form's answer names it by its id, the link to
    // it by its address): it is the same page when it is the same section.
    const elsewhere = page.doc.body.dataset.section !== document.body.dataset.section;
    const changes = elsewhere ? null : changesFor(page);
    if (!changes) {
      // Let the switch finish sliding, but not for long: a page that is not being drawn does not
      // move, and the redraw must not wait for it.
      await Promise.race([Promise.allSettled(moving), new Promise(resolve => setTimeout(resolve, 400))]);
      if (mine !== latest) return;
    }
    if (elsewhere) {
      arrive(page, true);
      return;
    }
    show(page, false, changes);
    if (!changes) {
      settingsScroll.scrollTop = top;
      refocus(key);
    }
  }

  // Capture, so the form is taken before anything else decides what to do with it.
  document.addEventListener('submit', event => {
    if (event.defaultPrevented || !ownForm(event.target, event.submitter)) return;
    event.preventDefault();
    post(event.target, event.submitter);
  }, true);

  document.addEventListener('click', event => {
    const link = event.target.closest('a[href]');
    const url = link && ownLink(link, event);
    if (!url) return;
    event.preventDefault();
    go(url.href, url.pathname + url.search !== shown);
  });

  addEventListener('popstate', () => {
    // Only the fragment changed: the page is the one being shown.
    if (location.pathname + location.search === shown) return;
    go(location.href, false);
  });
})();
