import WebKit

/// The script that finds sign-in, address and card forms, tells the vault which kind of field has the focus and when a
/// password was sent, and fills what the vault hands it. It runs in the app's own content world (see `PageScripts.swift`),
/// so the page cannot see it, call it or read what it is given. It posts to the channel `sidVault`:
///
///   `{t: "focus", kind: "login" | "address" | "card", field}`   a field of that kind took the focus
///   `{t: "blur"}`                                               the focus left such a field
///   `{t: "submit", user, pass}`                                 a form with a password was sent
///   `{t: "stay"}`                                               a sign-in form is on the page (again): the sign-in failed
///
/// The security code of a card is never recognised as a field of the vault, so it is never filled and never read.
enum AutofillScripts {
    static let channel = "sidVault"

    static var all: [PageScript] {
        [PageScript(source: source, injectionTime: .atDocumentStart, channel: channel)]
    }

    private static let source = #"""
    (function () {
      if (window.__sidVault) return;

      function post(message) {
        try { window.webkit.messageHandlers.sidVault.postMessage(message); } catch (e) {}
      }
      function attr(el, name) { return (el.getAttribute(name) || '').toLowerCase(); }
      function tokens(el) { return attr(el, 'autocomplete').split(/\s+/).filter(Boolean); }
      function hintOf(el) {
        return [el.name, el.id, el.getAttribute('placeholder'), el.getAttribute('aria-label')].join(' ').toLowerCase();
      }
      function shows(el) {
        if (!el || el.disabled) return false;
        var box = el.getBoundingClientRect();
        if (box.width < 2 || box.height < 2) return false;
        var style = getComputedStyle(el);
        return style.visibility !== 'hidden' && style.display !== 'none';
      }
      var SKIP = /^(hidden|checkbox|radio|submit|button|image|file|range|color|reset|date|datetime-local|month|week|time)$/;
      function isField(el) {
        if (!el || !el.tagName) return false;
        if (el.tagName === 'SELECT' || el.tagName === 'TEXTAREA') return true;
        return el.tagName === 'INPUT' && !SKIP.test((el.type || '').toLowerCase());
      }
      function textLike(el) {
        return !!el && el.tagName === 'INPUT' && /^(text|email|tel|number|url)$/.test((el.type || '').toLowerCase());
      }

      // Where a field's form is: its <form>, or else the nearest box around it that holds more than one input.
      function scopeOf(el) {
        var form = el.form || (el.closest && el.closest('form'));
        if (form) return form;
        var node = el.parentElement, depth = 0;
        while (node && node.parentElement && depth < 6) {
          if (node.querySelectorAll('input').length > 1) return node;
          node = node.parentElement;
          depth++;
        }
        return node || document.body || document.documentElement;
      }
      // For address and card forms the whole <form>, or the whole page.
      function wideOf(el) {
        return el.form || (el.closest && el.closest('form')) || document.body;
      }
      function passwordsIn(scope) {
        return Array.prototype.filter.call(scope.querySelectorAll('input[type=password]'), shows);
      }
      // The text field right before a password field: the user name.
      function usernameBefore(pw) {
        var inputs = Array.prototype.filter.call(scopeOf(pw).querySelectorAll('input'), function (i) {
          return textLike(i) && shows(i);
        });
        var best = null;
        for (var i = 0; i < inputs.length; i++) {
          if (inputs[i].compareDocumentPosition(pw) & Node.DOCUMENT_POSITION_FOLLOWING) best = inputs[i];
        }
        return best;
      }
      function isUsername(el) {
        if (!textLike(el)) return false;
        var pws = passwordsIn(scopeOf(el));
        for (var i = 0; i < pws.length; i++) if (usernameBefore(pws[i]) === el) return true;
        return false;
      }

      var CARD = {
        'cc-number': 'number', 'cc-name': 'holder', 'cc-given-name': 'holderFirst', 'cc-family-name': 'holderLast',
        'cc-exp': 'exp', 'cc-exp-month': 'month', 'cc-exp-year': 'year'
      };
      var ADDRESS = {
        'name': 'name', 'given-name': 'first', 'family-name': 'last', 'organization': 'org', 'street-address': 'street',
        'address-line1': 'line1', 'address-line2': 'line2', 'address-level1': 'region', 'address-level2': 'city',
        'postal-code': 'postal', 'country': 'country', 'country-name': 'country', 'tel': 'phone', 'tel-national': 'phone',
        'email': 'email'
      };
      var HINTS = [
        ['card', 'number', /card.?(num|no)|cc.?(num|no)|ccnumber|cardnumber/],
        ['card', 'month', /(exp|expiry|expiration).?(month|mm)|card.?month/],
        ['card', 'year', /(exp|expiry|expiration).?(year|yy)|card.?year/],
        ['card', 'exp', /(^|[^a-z])(exp|expiry|expiration)(.?date)?([^a-z]|$)/],
        ['card', 'holder', /(card|cc).?(holder|name)|name.?on.?card/],
        ['address', 'postal', /(^|[^a-z])(zip|postal|postcode|post.?code)([^a-z]|$)/],
        ['address', 'line1', /(^|[^a-z])(address.?1|address.?line.?1|addr.?1|street)([^a-z]|$)/],
        ['address', 'line2', /(^|[^a-z])(address.?2|address.?line.?2|addr.?2|apt|suite|unit)([^a-z]|$)/],
        ['address', 'city', /(^|[^a-z])(city|town)([^a-z]|$)/],
        ['address', 'region', /(^|[^a-z])(state|province|region|prefecture)([^a-z]|$)/],
        ['address', 'phone', /(^|[^a-z])(phone|mobile|telephone)([^a-z]|$)/],
        ['address', 'first', /(^|[^a-z])(first.?name|given.?name|fname)([^a-z]|$)/],
        ['address', 'last', /(^|[^a-z])(last.?name|family.?name|surname|lname)([^a-z]|$)/],
        ['address', 'name', /(^|[^a-z])(full.?name)([^a-z]|$)/]
      ];

      // What a field is for: {kind: 'login' | 'address' | 'card', field}, or null.
      function role(el) {
        if (!isField(el)) return null;
        if ((el.type || '').toLowerCase() === 'password') return { kind: 'login', field: 'password' };
        var list = tokens(el), hint = hintOf(el), i;
        if (list.indexOf('cc-csc') >= 0 || /cvv|cvc|csc|security.?code|verification.?code/.test(hint)) return null;
        for (i = 0; i < list.length; i++) if (CARD[list[i]]) return { kind: 'card', field: CARD[list[i]] };
        if (list.indexOf('username') >= 0 || isUsername(el)) return { kind: 'login', field: 'username' };
        for (i = 0; i < list.length; i++) if (ADDRESS[list[i]]) return { kind: 'address', field: ADDRESS[list[i]] };
        for (i = 0; i < HINTS.length; i++) if (HINTS[i][2].test(hint)) return { kind: HINTS[i][0], field: HINTS[i][1] };
        return null;
      }

      // The focus: the vault shows its bar while a field it can fill has it.
      var last = null, open = false;
      document.addEventListener('focusin', function (e) {
        var r = role(e.target);
        if (r) {
          last = e.target;
          open = true;
          post({ t: 'focus', kind: r.kind, field: r.field });
        } else if (open) {
          open = false;
          post({ t: 'blur' });
        }
      }, true);
      document.addEventListener('focusout', function () {
        setTimeout(function () {
          if (open && !role(document.activeElement)) { open = false; post({ t: 'blur' }); }
        }, 150);
      }, true);
      window.addEventListener('pagehide', function () { if (open) post({ t: 'blur' }); });

      // A form with a password was sent.
      var lastKey = '', lastAt = 0;
      function report(scope) {
        var pws = Array.prototype.filter.call(scope.querySelectorAll('input[type=password]'), function (p) { return p.value; });
        if (!pws.length) return;
        var fresh = pws.filter(function (p) { return tokens(p).indexOf('new-password') >= 0; });
        var pass = fresh.length ? fresh[0].value
          : (pws.length === 3 && pws[1].value === pws[2].value ? pws[1].value : pws[0].value);
        var field = usernameBefore(pws[0]);
        var user = field && field.value ? field.value : '';
        if (!user) {
          var named = scope.querySelector('input[autocomplete~=username], input[type=email]');
          if (named && named.value) user = named.value;
        }
        var key = user + '\n' + pass, now = Date.now();
        if (key === lastKey && now - lastAt < 3000) return;
        lastKey = key;
        lastAt = now;
        post({ t: 'submit', user: user.trim(), pass: pass });
        // A page that still shows the password after a moment did not sign in.
        setTimeout(function () { if (pws[0].isConnected && shows(pws[0])) post({ t: 'stay' }); }, 1800);
      }
      document.addEventListener('submit', function (e) {
        if (e.target && e.target.querySelector) report(e.target);
      }, true);
      document.addEventListener('click', function (e) {
        var button = e.target && e.target.closest ? e.target.closest('button, input[type=submit], input[type=button], [role=button]') : null;
        if (!button) return;
        var label = (button.innerText || button.value || '') + ' ' + attr(button, 'aria-label') + ' ' + attr(button, 'title');
        if (/show|hide|reveal|toggle|visib|eye|보기|숨기|표시/i.test(label)) return;
        report(button.form || scopeOf(button));
      }, true);
      document.addEventListener('keydown', function (e) {
        if (e.key === 'Enter' && e.target && (e.target.type || '').toLowerCase() === 'password') report(scopeOf(e.target));
      }, true);

      // A sign-in form on a page that has just loaded: when a password was just sent, the sign-in did not work.
      function checkSignInPage() {
        setTimeout(function () { if (passwordsIn(document).length) post({ t: 'stay' }); }, 500);
      }
      if (document.readyState === 'complete') checkSignInPage();
      else window.addEventListener('load', checkSignInPage);

      // Filling. A value goes in through the field's own setter and is announced, so pages built on frameworks take it.
      function pick(select, value, alt) {
        var found = null, i, o, wanted = String(value).toLowerCase(), number = Number(value);
        for (i = 0; i < select.options.length && !found; i++) {
          o = select.options[i];
          if (o.value.toLowerCase() === wanted || o.text.trim().toLowerCase() === wanted ||
              (o.value !== '' && !isNaN(number) && Number(o.value) === number)) found = o;
        }
        for (i = 0; i < select.options.length && !found; i++) {
          o = select.options[i];
          if (o.text.trim().toLowerCase().indexOf(wanted) === 0) found = o;
        }
        if (!found) return alt ? pick(select, alt) : false;
        select.value = found.value;
        select.dispatchEvent(new Event('input', { bubbles: true }));
        select.dispatchEvent(new Event('change', { bubbles: true }));
        return true;
      }
      function put(el, value, alt) {
        if (!el || value === undefined || value === null || value === '') return false;
        value = String(value);
        if (el.tagName === 'SELECT') return pick(el, value, alt);
        var proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
        var desc = Object.getOwnPropertyDescriptor(proto, 'value');
        if (desc && desc.set) desc.set.call(el, value); else el.value = value;
        el.dispatchEvent(new Event('input', { bubbles: true }));
        el.dispatchEvent(new Event('change', { bubbles: true }));
        return true;
      }
      function current() {
        var el = document.activeElement;
        if (role(el)) return el;
        return last && last.isConnected ? last : null;
      }
      function fieldsOf(scope, kind) {
        var out = [];
        Array.prototype.forEach.call(scope.querySelectorAll('input, select, textarea'), function (el) {
          var r = role(el);
          if (r && r.kind === kind && shows(el)) out.push({ el: el, field: r.field });
        });
        return out;
      }

      window.__sidVault = {
        fillLogin: function (user, pass) {
          var el = current(), pws = passwordsIn(el ? scopeOf(el) : document);
          var pw = pws[0] || null;
          var name = pw ? usernameBefore(pw) : (el && textLike(el) ? el : null);
          var done = false;
          if (name && user) done = put(name, user) || done;
          if (pw && pass) done = put(pw, pass) || done;
          return done;
        },
        fillAddress: function (a) {
          var el = current(), done = false;
          fieldsOf(el ? wideOf(el) : document.body, 'address').forEach(function (f) {
            var values = {
              name: a.name, first: a.first, last: a.last, org: a.org, line1: a.line1, line2: a.line2,
              street: [a.line1, a.line2].filter(Boolean).join(', '), city: a.city, region: a.region,
              postal: a.postal, country: a.country, phone: a.phone, email: a.email
            };
            if (put(f.el, values[f.field])) done = true;
          });
          return done;
        },
        fillCard: function (c) {
          var el = current(), done = false, parts = (c.holder || '').trim().split(/\s+/);
          fieldsOf(el ? wideOf(el) : document.body, 'card').forEach(function (f) {
            var twoDigit = f.el.maxLength === 2 || /yy/i.test(f.el.placeholder || '') && !/yyyy/i.test(f.el.placeholder || '');
            var longExp = /yyyy/i.test(f.el.placeholder || '') || f.el.maxLength >= 7;
            var v = '', alt;
            switch (f.field) {
              case 'number': v = c.number; break;
              case 'holder': v = c.holder; break;
              case 'holderFirst': v = parts[0]; break;
              case 'holderLast': v = parts.slice(1).join(' '); break;
              case 'month': v = c.month; break;
              case 'year': v = twoDigit ? c.yy : c.year; alt = twoDigit ? c.year : c.yy; break;
              case 'exp': v = c.month + '/' + (longExp ? c.year : c.yy); break;
            }
            if (put(f.el, v, alt)) done = true;
          });
          return done;
        }
      };
    })();
    """#
}
