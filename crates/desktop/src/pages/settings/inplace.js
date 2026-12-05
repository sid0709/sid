// Settings changes where it stands. A switch, a choice or a link in Settings used to load a whole
// new page: its forms post and the server answers with a redirect to a page drawn afresh, and its
// links are page loads. This asks for the same page and puts its content into the page that is
// open, so the scroll position, the focus, the search box and the list of sections stay as they
// are. What it cannot do this way is left to the browser, as before.
//
// A page with scripts of its own says so with `data-reload`, on its body and on the link to it,
// and is entered and left by a real page load.
(() => {
  if (document.body.hasAttribute('data-reload')) return;

  const sections = document.querySelector('#sections');
  const nav = document.querySelector('.nav');
  const search = document.querySelector('#find');
  // The newest change asked for. The answer to an older one is dropped.
  let latest = 0;
  // The address of the page being shown, without its fragment.
  let shown = location.pathname + location.search;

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
    if (link.target || link.hasAttribute('download') || link.hasAttribute('data-reload')) return null;
    if (link.getAttribute('href')?.startsWith('#')) return null;
    const url = ownAddress(link.href);
    return url && !url.pathname.startsWith('/apply/') ? url : null;
  }

  // Whether the answer to a form can be taken in place: it is a built-in one that changes a
  // setting. The Agent and Memory Vault pages talk to Sid in their own way.
  function ownForm(form, submitter) {
    if (form.method !== 'post' || form.target || form.hasAttribute('data-reload')) return false;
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
  // answer. Returns what is still moving, so the redraw can wait for it.
  function previewChange(button) {
    if (button?.matches('.switch')) {
      const on = button.getAttribute('aria-checked') !== 'true';
      button.setAttribute('aria-checked', String(on));
      button.value = on ? 'off' : 'on';
    } else if (button?.matches('.segment button')) {
      for (const choice of button.form.querySelectorAll('button')) {
        choice.setAttribute('aria-pressed', String(choice === button));
      }
    } else {
      return [];
    }
    return button.getAnimations({subtree: true}).map(animation => animation.finished);
  }

  // The list of sections, as the page that came back has it. The link being used keeps its focus.
  function showNav(next) {
    if (!next || nav.innerHTML === next.innerHTML) return;
    const focused = nav.contains(document.activeElement)
      ? document.activeElement.getAttribute('href')
      : null;
    const top = nav.scrollTop;
    nav.innerHTML = next.innerHTML;
    nav.scrollTop = top;
    if (focused) nav.querySelector(`a[href="${CSS.escape(focused)}"]`)?.focus({preventScroll: true});
    showCurrentSection();
  }

  // Puts the page that came back in the page that is open. Everything that makes a page what it
  // is outside its content is looked at again: the theme, the title, the list of sections.
  function show({doc, content}, navigated) {
    const root = document.documentElement;
    root.dataset.theme = doc.documentElement.dataset.theme;
    // The tint editor previews on the page itself; what was saved is in the style.
    root.style.removeProperty('--canvas');
    const style = document.head.querySelector('style');
    const next = doc.head.querySelector('style');
    if (next && style.textContent !== next.textContent) style.textContent = next.textContent;
    document.title = doc.title;
    document.body.dataset.section = doc.body.dataset.section;
    if (navigated) search.value = doc.querySelector('#find')?.getAttribute('value') ?? '';
    showNav(doc.querySelector('.nav'));
    sections.dataset.find = content.dataset.find ?? '';
    sections.replaceChildren(...Array.from(content.childNodes, node => document.importNode(node, true)));
    if (navigated) settingsScroll.scrollTop = 0;
    for (const setup of settingsSetups) setup(sections);
  }

  // Shows another page of Settings, as a page load would.
  function arrive(page, push) {
    if (push) history.pushState(null, '', page.url);
    shown = location.pathname + location.search;
    show(page, true);
  }

  // Goes to `address`, adding it to the history when `push` says so. A page that cannot be shown
  // here, or that has scripts of its own, is loaded the usual way.
  async function go(address, push) {
    const mine = ++latest;
    let page = null;
    try {
      page = await fetchPage(address);
    } catch {}
    if (mine !== latest) return;
    if (!page || page.doc.body.hasAttribute('data-reload')) {
      if (push) location.assign(page?.url ?? address);
      else location.reload();
      return;
    }
    arrive(page, push);
  }

  // Sends a form and takes its answer: the same page drawn again, or another page it leads to.
  async function post(form, submitter) {
    const mine = ++latest;
    const fields = new URLSearchParams(new FormData(form, submitter));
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
    // Let the switch finish sliding, but not for long: a page that is not being drawn does not
    // move, and the redraw must not wait for it.
    await Promise.race([Promise.allSettled(moving), new Promise(resolve => setTimeout(resolve, 400))]);
    if (mine !== latest) return;
    if (page.doc.body.hasAttribute('data-reload')) {
      location.assign(page.url);
    } else if (new URL(page.url).pathname !== location.pathname) {
      arrive(page, true);
    } else {
      show(page, false);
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
