/*
 * Sid's reading mode: the page's article, drawn in a layer over the page in type made to be read.
 *
 * Not a script of its own. Swift puts this after Mozilla's Readability.js (kept as it is, beside this file) inside one
 * function, and calls `openReader(settings)` (`app/Sources/App/ReaderMode.swift`): so `Readability` is in scope, and the page's
 * own globals are left as they were. It is run in the page the person is reading, when they ask for reading mode. It reads the
 * page where it is and sends nothing anywhere.
 *
 * It is made of DOM calls only: no HTML strings, no inline style elements, no style attributes. A page that allows no inline
 * styles (Content-Security-Policy) or no HTML strings (Trusted Types) still gets the layer.
 *
 * `settings`: { dark: boolean, fontSize: number, labels: { smaller, larger, theme, close } }.
 * Returns "opened", "closed" (it was open and is shut now), "not-found" (the page has no article) or "failed".
 */

var HOST_ID = 'sid-reader-host';

// What is taken out of the article before it is shown: whatever can run or ask for something.
var BANNED = {
  SCRIPT: 1, STYLE: 1, LINK: 1, META: 1, BASE: 1, IFRAME: 1, OBJECT: 1, EMBED: 1, FORM: 1,
  INPUT: 1, BUTTON: 1, SELECT: 1, TEXTAREA: 1, NOSCRIPT: 1, TEMPLATE: 1
};

var STYLE = [
  ':host { all: initial; }',
  '.page { position: fixed; inset: 0; overflow-y: auto; background: var(--bg); color: var(--fg);',
  '  font: 400 var(--size, 18px)/1.7 "Iowan Old Style", "Palatino", "Georgia", serif;',
  '  -webkit-font-smoothing: antialiased; outline: none; }',
  '.page[data-theme="light"] { color-scheme: light; --bg: #fbfbfa; --fg: #1d1d1f; --dim: #6e6e73; --line: #dedee2; --link: #0b5fd0; --code: #efefec; }',
  '.page[data-theme="sepia"] { color-scheme: light; --bg: #f4ecd8; --fg: #3b3226; --dim: #7a6b55; --line: #d9cdb3; --link: #8a4b08; --code: #eadfc4; }',
  '.page[data-theme="dark"] { color-scheme: dark; --bg: #1b1b1d; --fg: #e6e6e8; --dim: #9a9aa0; --line: #3a3a3e; --link: #7fb5ff; --code: #26262a; }',
  '.bar { position: sticky; top: 0; display: flex; justify-content: flex-end; gap: 6px; padding: 10px 16px; background: var(--bg); border-bottom: 1px solid var(--line); }',
  '.bar button { font: 500 13px -apple-system, "SF Pro Text", system-ui, sans-serif; color: var(--fg); background: transparent;',
  '  border: 1px solid var(--line); border-radius: 8px; padding: 4px 11px; cursor: pointer; }',
  '.bar button:hover { background: var(--code); }',
  '.sheet { max-width: 700px; margin: 0 auto; padding: 28px 28px 120px; }',
  '.title { font: 700 1.75em/1.25 -apple-system, "SF Pro Display", system-ui, sans-serif; margin: 0 0 10px; }',
  '.meta { font: 400 13px -apple-system, "SF Pro Text", system-ui, sans-serif; color: var(--dim); margin: 0 0 30px; }',
  '.content h1, .content h2, .content h3, .content h4 { font-family: -apple-system, "SF Pro Display", system-ui, sans-serif; line-height: 1.3; margin: 1.6em 0 0.6em; }',
  '.content p { margin: 0 0 1.1em; }',
  '.content a { color: var(--link); }',
  '.content img, .content video, .content svg, .content picture { max-width: 100%; height: auto; }',
  '.content figure { margin: 1.4em 0; }',
  '.content figcaption { font: 400 0.82em/1.5 -apple-system, system-ui, sans-serif; color: var(--dim); margin-top: 6px; }',
  '.content blockquote { margin: 1.2em 0; padding-left: 1em; border-left: 3px solid var(--line); color: var(--dim); }',
  '.content pre, .content code { font: 13px/1.55 ui-monospace, "SF Mono", Menlo, monospace; background: var(--code); border-radius: 4px; }',
  '.content code { padding: 1px 4px; }',
  '.content pre { padding: 12px 14px; overflow-x: auto; border-radius: 8px; }',
  '.content pre code { padding: 0; background: transparent; }',
  '.content table { display: block; max-width: 100%; overflow-x: auto; border-collapse: collapse; }',
  '.content td, .content th { border: 1px solid var(--line); padding: 4px 9px; }',
  '.content hr { border: 0; border-top: 1px solid var(--line); margin: 2em 0; }'
].join('\n');

function el(tag, className, text) {
  var node = document.createElement(tag);
  if (className) { node.className = className; }
  if (text) { node.textContent = text; }
  return node;
}

// Takes out what can run or ask for something, and what would only fight the layer's own type: the article is the page's own
// markup, which Readability does not make safe.
function clean(root) {
  var walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
  var doomed = [];
  for (var node = walker.nextNode(); node; node = walker.nextNode()) {
    if (BANNED[node.tagName]) {
      doomed.push(node);
      continue;
    }
    var names = node.getAttributeNames();
    for (var i = 0; i < names.length; i++) {
      var name = names[i];
      var value = node.getAttribute(name) || '';
      var isAddress = name === 'href' || name === 'src' || name === 'xlink:href' || name === 'action' || name === 'formaction';
      if (name.slice(0, 2) === 'on' || name === 'style' || name === 'class' || name === 'id' || name === 'srcdoc' ||
          (isAddress && /^\s*javascript:/i.test(value))) {
        node.removeAttribute(name);
      }
    }
    if (node.tagName === 'A') { node.setAttribute('rel', 'noopener noreferrer'); }
  }
  doomed.forEach(function (node) {
    if (node.parentNode) { node.parentNode.removeChild(node); }
  });
}

function show(article, settings) {
  var themes = ['light', 'sepia', 'dark'];
  var theme = settings.dark ? 'dark' : 'light';
  var size = settings.fontSize || 18;
  var labels = settings.labels || {};

  var host = document.createElement('div');
  host.id = HOST_ID;
  // Through the style object, which a page that allows no inline styles still lets through.
  host.style.cssText = 'all: initial; position: fixed; inset: 0; z-index: 2147483647; display: block;';
  var root = host.attachShadow({ mode: 'open' });
  var sheet = new CSSStyleSheet();
  sheet.replaceSync(STYLE);
  root.adoptedStyleSheets = [sheet];

  var page = el('div', 'page');
  page.setAttribute('data-theme', theme);
  page.style.setProperty('--size', size + 'px');
  page.tabIndex = -1;

  function setSize(next) {
    size = Math.max(12, Math.min(34, next));
    page.style.setProperty('--size', size + 'px');
  }

  function button(label, title, action) {
    var node = el('button', '', label);
    node.type = 'button';
    node.title = title;
    node.addEventListener('click', action);
    return node;
  }

  var overflow = document.documentElement.style.overflow;

  function onKey(event) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
  }

  function close() {
    window.removeEventListener('keydown', onKey, true);
    document.documentElement.style.overflow = overflow;
    if (host.parentNode) { host.parentNode.removeChild(host); }
  }

  var bar = el('div', 'bar');
  bar.appendChild(button('A−', labels.smaller || 'Smaller text', function () { setSize(size - 2); }));
  bar.appendChild(button('A+', labels.larger || 'Larger text', function () { setSize(size + 2); }));
  bar.appendChild(button('◐', labels.theme || 'Light, sepia or dark', function () {
    theme = themes[(themes.indexOf(theme) + 1) % themes.length];
    page.setAttribute('data-theme', theme);
  }));
  bar.appendChild(button('✕', labels.close || 'Close', close));

  var sheetNode = el('article', 'sheet');
  if (article.dir) { sheetNode.setAttribute('dir', article.dir); }
  if (article.lang) { sheetNode.setAttribute('lang', article.lang); }
  sheetNode.appendChild(el('h1', 'title', article.title || document.title || ''));
  var meta = [article.siteName, article.byline].filter(Boolean).join(' · ');
  if (meta) { sheetNode.appendChild(el('div', 'meta', meta)); }
  // The article is a node of Readability's copy of the page (its `serializer` hands the node, not a string): it is taken into this
  // document, and cleaned.
  var content = document.importNode(article.content, true);
  clean(content);
  content.className = 'content';
  sheetNode.appendChild(content);

  page.appendChild(bar);
  page.appendChild(sheetNode);
  root.appendChild(page);

  host.__sidCloseReader = close;
  window.addEventListener('keydown', onKey, true);
  document.documentElement.style.overflow = 'hidden';
  document.documentElement.appendChild(host);
  page.focus();
  return 'opened';
}

function openReader(settings) {
  var existing = document.getElementById(HOST_ID);
  if (existing && existing.__sidCloseReader) {
    existing.__sidCloseReader();
    return 'closed';
  }

  var article = null;
  try {
    // The page itself is not touched: Readability works on a copy of it.
    article = new Readability(document.cloneNode(true), {
      keepClasses: false,
      serializer: function (element) { return element; }
    }).parse();
  } catch (error) {
    return 'failed';
  }
  if (!article || !article.content) { return 'not-found'; }

  try {
    return show(article, settings);
  } catch (error) {
    var leftover = document.getElementById(HOST_ID);
    if (leftover && leftover.__sidCloseReader) {
      leftover.__sidCloseReader();
    } else if (leftover && leftover.parentNode) {
      leftover.parentNode.removeChild(leftover);
    }
    return 'failed';
  }
}
