import Foundation

/// The page script of reader view and read aloud. It finds the article of the page (the block with the most running text, as
/// Readability does), cleans a copy of it, and either shows the copy in place of the page (`enter`, undone by `exit`: the
/// page itself is only hidden, so its state is kept) or just lists the paragraphs for reading aloud (`listen`). It is sent to
/// the page when the person asks for one of the two: `PageController.call(ReaderScript.source + ReaderScript.enter, ...)`.
enum ReaderScript {
    static let enter = "return window.__sidReader.enter(options);"
    static let exit = "return window.__sidReader.exit();"
    static let apply = "return window.__sidReader.apply(options);"
    static let listen = "return window.__sidReader.listen();"
    static let highlight = "return window.__sidReader.highlight(index);"
    static let probe = "return window.__sidReader.probe();"

    static let source = #"""
    (function () {
      if (window.__sidReader) return;
      var CSS_TEXT = \#(javascriptString(ReaderStyle.css));
      var STRIP = 'script,style,noscript,iframe,form,button,input,select,textarea,nav,aside,footer,svg,canvas,dialog,object,embed,link,meta,video,audio,source,[role=navigation],[role=complementary],[role=banner],[role=search],[aria-hidden=true],[hidden]';
      var POSITIVE = /article|body|content|entry|main|page|post|text|blog|story|prose/i;
      var NEGATIVE = /hidden|banner|combx|comment|com-|contact|foot|masthead|media|meta|outbrain|promo|related|scroll|share|shoutbox|sidebar|skyscraper|sponsor|shopping|tags|tool|widget|nav|menu|breadcrumb|cookie|popup|modal|subscribe|newsletter|social|advert/i;
      var JUNK = /(^|[\s_-])(comments?|share|sharing|social|related|recommended?|newsletter|subscribe|promo|advert(isement)?|ads?|sponsor(ed)?|cookie|banner|popup|modal|toolbar|breadcrumbs?|sidebar|widget|print|tags|author-bio|read-more|more-stories)([\s_-]|$)/i;
      var root = null, styleEl = null, scrollBefore = 0, parts = [], marked = null;

      function text(el) { return (el.textContent || '').replace(/\s+/g, ' ').trim(); }
      function absolute(url) { try { return new URL(url, document.baseURI).href; } catch (e) { return ''; } }
      function linkDensity(el) {
        var total = text(el).length;
        if (!total) return 0;
        var linked = 0;
        el.querySelectorAll('a').forEach(function (a) { linked += text(a).length; });
        return linked / total;
      }
      function weight(el) {
        var w = 0, tag = el.tagName;
        var s = (el.id || '') + ' ' + (typeof el.className === 'string' ? el.className : '');
        if (tag === 'ARTICLE') w += 25; else if (tag === 'MAIN') w += 15;
        else if (tag === 'DIV') w += 5; else if (tag === 'PRE' || tag === 'TD' || tag === 'BLOCKQUOTE') w += 3;
        else if (/^(ADDRESS|OL|UL|DL|DD|DT|LI|FORM)$/.test(tag)) w -= 3;
        else if (/^(H[1-6]|TH)$/.test(tag)) w -= 5;
        if (NEGATIVE.test(s)) w -= 25;
        if (POSITIVE.test(s)) w += 25;
        return w;
      }

      // The block of the page with the most running text.
      function findBest() {
        var scores = new Map();
        function add(el, points) {
          if (!el || el === document.body || el === document.documentElement) return;
          var entry = scores.get(el);
          if (!entry) { entry = { score: weight(el) }; scores.set(el, entry); }
          entry.score += points;
        }
        var nodes = document.querySelectorAll('p, pre, td');
        for (var i = 0; i < nodes.length; i++) {
          var p = nodes[i], t = text(p);
          if (t.length < 25 || !p.getClientRects().length) continue;
          var points = 1 + (t.match(/[,，、،]/g) || []).length + Math.min(Math.floor(t.length / 100), 3);
          add(p.parentElement, points);
          add(p.parentElement && p.parentElement.parentElement, points / 2);
        }
        var best = null, bestScore = 0;
        scores.forEach(function (entry, el) {
          var s = entry.score * (1 - linkDensity(el));
          if (s > bestScore) { bestScore = s; best = el; }
        });
        if (!best || bestScore < 20) {
          var own = document.querySelector('article, [role=main], main');
          if (own && text(own).length > 400) best = own;
        }
        return best;
      }

      // A copy of the block without what is not the article.
      function clean(source) {
        var el = source.cloneNode(true);
        el.querySelectorAll(STRIP).forEach(function (n) { n.remove(); });
        el.querySelectorAll('[style]').forEach(function (n) {
          var st = (n.getAttribute('style') || '').replace(/\s/g, '').toLowerCase();
          if (st.indexOf('display:none') >= 0 || st.indexOf('visibility:hidden') >= 0) n.remove();
        });
        var total = text(el).length;
        el.querySelectorAll('*').forEach(function (n) {
          if (!el.contains(n)) return;
          var s = (typeof n.className === 'string' ? n.className : '') + ' ' + (n.id || '');
          if (JUNK.test(s) && text(n).length < Math.max(300, total * 0.2)) { n.remove(); return; }
          if (/^(UL|OL|DIV|SECTION|TABLE)$/.test(n.tagName) && text(n).length < 700 && linkDensity(n) > 0.55 && n.querySelectorAll('p').length < 2) n.remove();
        });
        el.querySelectorAll('img').forEach(function (img) {
          var src = img.getAttribute('data-src') || img.getAttribute('data-lazy-src') || img.getAttribute('data-original') || img.getAttribute('src') || '';
          if (!src) {
            var set = img.getAttribute('srcset') || img.getAttribute('data-srcset') || '';
            if (set) src = set.split(',')[0].trim().split(' ')[0];
          }
          var w = parseInt(img.getAttribute('width') || '0', 10), h = parseInt(img.getAttribute('height') || '0', 10);
          if (!src || src.indexOf('data:') === 0 || (w && w < 60) || (h && h < 60)) { img.remove(); return; }
          img.setAttribute('src', absolute(src));
        });
        el.querySelectorAll('a[href]').forEach(function (a) { a.setAttribute('href', absolute(a.getAttribute('href'))); });
        el.querySelectorAll('*').forEach(function (n) {
          Array.prototype.slice.call(n.attributes).forEach(function (attr) {
            if (!/^(href|src|alt|title|colspan|rowspan|datetime)$/.test(attr.name)) n.removeAttribute(attr.name);
          });
        });
        el.querySelectorAll('p, div, span, section, figure').forEach(function (n) {
          if (!n.querySelector('img') && !text(n)) n.remove();
        });
        return el;
      }

      function meta(names) {
        for (var i = 0; i < names.length; i++) {
          var el = document.querySelector('meta[property="' + names[i] + '"], meta[name="' + names[i] + '"]');
          var value = el && el.getAttribute('content');
          if (value && value.trim()) return value.trim();
        }
        return '';
      }
      function pageTitle() {
        var t = meta(['og:title', 'twitter:title']);
        if (!t) { var h = document.querySelector('article h1, h1'); t = h ? text(h) : ''; }
        return (t || document.title || '').trim();
      }
      function byline() {
        var by = meta(['author']);
        if (!by || /^https?:/i.test(by)) {
          var el = document.querySelector('[rel=author], [itemprop=author], .byline, .author');
          by = el ? text(el) : '';
        }
        return by.length > 80 ? '' : by;
      }
      function published() {
        var value = meta(['article:published_time', 'datePublished', 'date']);
        if (!value) { var t = document.querySelector('time[datetime]'); value = t ? t.getAttribute('datetime') : ''; }
        if (!value) return '';
        try {
          var d = new Date(value);
          if (isNaN(d.getTime())) return '';
          return d.toLocaleDateString(document.documentElement.lang || undefined, { year: 'numeric', month: 'long', day: 'numeric' });
        } catch (e) { return ''; }
      }
      function siteName() { return meta(['og:site_name']) || location.hostname.replace(/^www\./, ''); }

      function node(tag, cls, content) {
        var el = document.createElement(tag);
        if (cls) el.className = cls;
        if (content) el.textContent = content;
        return el;
      }
      function build(article) {
        var holder = node('div'); holder.id = 'sid-reader-root';
        var inner = node('article', 'rd');
        var head = node('header');
        if (article.site) head.appendChild(node('div', 'rd-site', article.site));
        if (article.title) head.appendChild(node('h1', '', article.title));
        var line = [article.byline, article.date].filter(Boolean).join(' · ');
        if (line) head.appendChild(node('div', 'rd-meta', line));
        inner.appendChild(head);
        if (article.lead) { var lead = node('img', 'rd-lead'); lead.setAttribute('src', article.lead); lead.setAttribute('alt', ''); inner.appendChild(lead); }
        var body = node('div', 'rd-body');
        var first = article.content.querySelector('h1');
        if (first && text(first).toLowerCase() === (article.title || '').toLowerCase()) first.remove();
        while (article.content.firstChild) body.appendChild(article.content.firstChild);
        inner.appendChild(body);
        holder.appendChild(inner);
        return holder;
      }

      // The paragraphs that are read aloud, in order, with the elements they are in.
      function collect(scope, title) {
        var list = [];
        if (title) list.push({ el: null, text: title });
        scope.querySelectorAll('h1,h2,h3,h4,p,li,blockquote').forEach(function (el) {
          if (el.tagName === 'BLOCKQUOTE' && el.querySelector('p')) return;
          if (el.tagName === 'LI' && el.querySelector('p')) return;
          var t = text(el);
          if (t.length > 1) list.push({ el: el, text: t });
        });
        return list;
      }
      function mark(el) {
        if (marked) marked.removeAttribute('data-sid-reading');
        marked = el;
        if (!el) return;
        el.setAttribute('data-sid-reading', '');
        el.scrollIntoView({ block: 'center', behavior: 'smooth' });
      }
      function ensureMarkStyle() {
        if (document.getElementById('sid-reading-style')) return;
        var s = document.createElement('style');
        s.id = 'sid-reading-style';
        s.textContent = '[data-sid-reading]{background:rgba(255,214,10,.30)!important;border-radius:6px;box-shadow:0 0 0 5px rgba(255,214,10,.30)!important}';
        (document.head || document.documentElement).appendChild(s);
      }

      var api = {
        probe: function () {
          var best = findBest();
          return { ok: !!best && text(best).length > 300 };
        },
        enter: function (options) {
          if (root) { api.apply(options); return { ok: true, title: root.getAttribute('data-title') || '' }; }
          var best = findBest();
          if (!best) return { ok: false };
          var content = clean(best);
          if (text(content).length < 200) return { ok: false };
          var article = { title: pageTitle(), byline: byline(), date: published(), site: siteName(), lead: '', content: content };
          if (!content.querySelector('img')) {
            var lead = meta(['og:image', 'twitter:image']);
            if (lead) article.lead = absolute(lead);
          }
          scrollBefore = window.scrollY;
          styleEl = document.createElement('style');
          styleEl.id = 'sid-reader-style';
          styleEl.textContent = CSS_TEXT;
          root = build(article);
          root.setAttribute('data-title', article.title);
          var html = document.documentElement;
          html.classList.add('sid-reader-on');
          (document.head || html).appendChild(styleEl);
          html.appendChild(root);
          api.apply(options);
          ensureMarkStyle();
          parts = collect(root, '');
          window.scrollTo(0, 0);
          return { ok: true, title: article.title };
        },
        exit: function () {
          mark(null);
          if (!root) return { ok: true };
          var html = document.documentElement;
          root.remove();
          if (styleEl) styleEl.remove();
          html.classList.remove('sid-reader-on');
          html.removeAttribute('data-rd-theme');
          html.removeAttribute('data-rd-font');
          html.style.removeProperty('--rd-size');
          root = null;
          styleEl = null;
          parts = [];
          window.scrollTo(0, scrollBefore);
          return { ok: true };
        },
        apply: function (options) {
          var html = document.documentElement;
          if (!options) return { ok: !!root };
          if (options.theme) html.setAttribute('data-rd-theme', options.theme);
          if (options.font) html.setAttribute('data-rd-font', options.font);
          if (options.size) html.style.setProperty('--rd-size', options.size + 'px');
          return { ok: !!root };
        },
        // The paragraphs for read aloud: those of reader view when it is on, else those of the page's article.
        listen: function () {
          ensureMarkStyle();
          if (root) {
            parts = collect(root, '');
          } else {
            var best = findBest() || document.body;
            parts = collect(best, pageTitle());
          }
          return { ok: parts.length > 0, parts: parts.map(function (p) { return p.text; }) };
        },
        highlight: function (index) {
          var part = parts[index];
          mark(part ? part.el : null);
          return { ok: true };
        }
      };
      window.__sidReader = api;
    })();
    """#
}
