(command, labels) => {
  // Records what the person does on this page, in a world of Sid's own: the page's scripts cannot
  // see or change what is kept here. `take` hands over the steps seen since the last call.
  // Nothing typed into a secret field (a password, a card, a one-time code, a PIN) leaves the page.
  if (window.top !== window) return null;
  const state = (globalThis.sidRecorder ??= {
    steps: [], on: false, stop: false, signal: null, host: null, fields: new WeakMap(),
    last: 0, scrollTimer: 0, scrolled: false,
  });
  const clean = (text, limit = 120) => String(text || "").replace(/\s+/g, " ").trim().slice(0, limit);
  const SECRET_WORDS = /password|passwd|passcode|passphrase|card.?number|security.?code|verification.?code|one.?time|social.?security|secret|private.?key|api.?key|access.?token|비밀번호|암호|인증\s?번호|인증\s?코드|카드\s?번호|보안\s?코드|주민|계좌|유효기간|일회용/i;
  const SECRET_TOKENS = /(^|[^a-z0-9])(pin|otp|cvv|cvc|csc|ssn|2fa|mfa|iban|pwd|totp)([^a-z0-9]|$)/i;
  const SECRET_HINT = /(current-password|new-password|one-time-code|cc-number|cc-csc|cc-exp|cc-exp-month|cc-exp-year|cc-type|cc-name)/i;
  const INTERACTIVE = "a[href], button, input, select, textarea, summary, label, [role=button], [role=link], [role=checkbox], [role=radio], [role=tab], [role=menuitem], [role=option], [role=switch], [role=combobox], [role=treeitem], [onclick], [contenteditable=true]";
  const TEXT_INPUTS = ["text", "search", "email", "url", "tel", "number", "password", "date", "time", "datetime-local", "month", "week", "color", "range"];
  const role = (el) => {
    const given = el.getAttribute("role");
    if (given) return given;
    if (el instanceof HTMLInputElement) {
      if (["checkbox", "radio"].includes(el.type)) return el.type;
      if (["submit", "button", "reset", "image"].includes(el.type)) return "button";
      return "textbox";
    }
    return { A: "link", BUTTON: "button", SELECT: "select", TEXTAREA: "textbox", SUMMARY: "button" }[el.tagName] ||
      (el.isContentEditable ? "textbox" : el.tagName.toLowerCase());
  };
  const labelled = (el) => {
    const ids = el.getAttribute("aria-labelledby");
    if (!ids) return "";
    return ids.split(/\s+/).map((id) => document.getElementById(id)?.innerText || "").join(" ");
  };
  const name = (el) => clean(
    el.getAttribute("aria-label") || labelled(el) || el.labels?.[0]?.innerText || el.getAttribute("placeholder") ||
    el.getAttribute("title") || el.getAttribute("alt") ||
    (el instanceof HTMLInputElement && ["submit", "button", "reset"].includes(el.type) ? el.value : "") ||
    el.innerText || el.getAttribute("name") || "");
  const unique = (selector) => {
    try { return document.querySelectorAll(selector).length === 1; } catch (_) { return false; }
  };
  const selectorOf = (el) => {
    for (const attribute of ["data-testid", "data-test", "data-qa", "name"]) {
      const value = el.getAttribute(attribute);
      if (value) {
        const selector = `${el.localName}[${attribute}="${CSS.escape(value)}"]`;
        if (unique(selector)) return selector;
      }
    }
    if (el.id && unique("#" + CSS.escape(el.id))) return "#" + CSS.escape(el.id);
    const parts = [];
    for (let node = el; node && node !== document.documentElement; node = node.parentElement) {
      if (node.id && unique("#" + CSS.escape(node.id))) {
        parts.unshift("#" + CSS.escape(node.id));
        break;
      }
      const same = node.parentElement
        ? [...node.parentElement.children].filter((other) => other.localName === node.localName)
        : [node];
      parts.unshift(same.length > 1 ? `${node.localName}:nth-of-type(${same.indexOf(node) + 1})` : node.localName);
      if (unique(parts.join(" > "))) break;
    }
    return parts.join(" > ").slice(0, 300);
  };
  const isSecret = (el) => {
    if (el instanceof HTMLInputElement && el.type === "password") return true;
    if (SECRET_HINT.test(el.getAttribute("autocomplete") || "")) return true;
    const labels = [el.getAttribute("name"), el.id, el.getAttribute("placeholder"), el.getAttribute("aria-label"), labelled(el), el.labels?.[0]?.innerText];
    return labels.some((label) => label && (SECRET_WORDS.test(label) || SECRET_TOKENS.test(label)));
  };
  const describe = (el) => ({
    role: role(el),
    name: name(el),
    text: clean(el.innerText, 80),
    css: selectorOf(el),
    tag: el.localName,
    input: el instanceof HTMLInputElement ? el.type : "",
    autocomplete: clean(el.getAttribute("autocomplete") || "", 40),
  });
  const fieldOf = (el) => {
    if (el instanceof HTMLTextAreaElement) return el;
    if (el instanceof HTMLInputElement && TEXT_INPUTS.includes(el.type)) return el;
    if (el instanceof HTMLElement && el.isContentEditable) return el;
    return null;
  };
  const valueOf = (el) => (el.isContentEditable ? el.innerText : el.value) ?? "";
  const push = (step) => {
    const now = Date.now();
    // A long pause between two steps is kept, so replay gives the page the time it had.
    if (state.last && now - state.last > 2500) {
      state.steps.push({ kind: "wait", ms: 2000, page: location.href });
    }
    state.last = now;
    state.steps.push({ ...step, page: location.href });
  };
  const flush = (field = document.activeElement) => {
    const el = field && fieldOf(field);
    if (!el) return;
    const value = valueOf(el);
    if (state.fields.get(el) === value || (!value && !state.fields.has(el))) return;
    state.fields.set(el, value);
    const secret = isSecret(el);
    push({ kind: "type", target: describe(el), text: secret ? "" : value.slice(0, 2000), secret });
  };
  const mine = (event) => state.host && event.composedPath().includes(state.host);
  const onDown = (event) => {
    if (!event.isTrusted || event.button !== 0 || mine(event)) return;
    flush();
    const control = event.target instanceof Element ? event.target.closest(INTERACTIVE) : null;
    if (!control) return;
    // A label stands for the control it names: a tick box is ticked by its text.
    if (control instanceof HTMLLabelElement) {
      const named = control.control;
      if (!named || (fieldOf(named) && !["checkbox", "radio"].includes(named.type))) return;
      push({ kind: "click", target: describe(named) });
      return;
    }
    // Fields are entered by typing in them, selects by choosing: neither needs a click of its own.
    if (fieldOf(control) && !["checkbox", "radio"].includes(control.type)) return;
    if (control instanceof HTMLSelectElement) return;
    push({ kind: "click", target: describe(control) });
  };
  const onChange = (event) => {
    if (!event.isTrusted || mine(event)) return;
    const el = event.target;
    if (el instanceof HTMLSelectElement) {
      const option = el.selectedOptions[0];
      push({ kind: "select", target: describe(el), value: clean(option?.label || option?.textContent || el.value, 120) });
    } else if (fieldOf(el)) {
      flush(el);
    }
  };
  const onKey = (event) => {
    if (!event.isTrusted || mine(event)) return;
    if (event.key === "Enter" && !(event.target instanceof HTMLTextAreaElement)) {
      flush();
      push({ kind: "key", keys: "Enter" });
    }
  };
  const onScroll = () => {
    if (state.scrollTimer) clearTimeout(state.scrollTimer);
    state.scrollTimer = setTimeout(() => {
      state.scrollTimer = 0;
      const y = Math.round(scrollY);
      const last = state.steps[state.steps.length - 1];
      if (last?.kind === "scroll") last.y = y;
      else if (Math.abs(y - (state.lastY || 0)) > 40) push({ kind: "scroll", y });
      state.lastY = y;
    }, 350);
  };
  const badge = () => {
    if (state.host?.isConnected) return;
    const host = document.createElement("div");
    host.style.cssText = "all:initial;position:fixed;right:12px;bottom:12px;z-index:2147483647";
    const shadow = host.attachShadow({ mode: "closed" });
    const box = document.createElement("div");
    box.style.cssText = "display:flex;gap:10px;align-items:center;padding:8px 12px;border-radius:999px;background:#1c1c1e;color:#fff;font:600 13px system-ui,sans-serif;box-shadow:0 2px 10px #0006";
    const dot = document.createElement("span");
    dot.style.cssText = "width:10px;height:10px;border-radius:50%;background:#ff453a";
    const text = document.createElement("span");
    text.textContent = labels?.recording || "Recording steps";
    const stop = document.createElement("button");
    stop.type = "button";
    stop.textContent = labels?.stop || "Stop";
    stop.style.cssText = "all:unset;cursor:pointer;padding:3px 10px;border-radius:999px;background:#ff453a;color:#fff";
    stop.addEventListener("click", () => { state.stop = true; });
    box.append(dot, text, stop);
    shadow.append(box);
    document.documentElement.append(host);
    state.host = host;
  };
  const start = () => {
    if (state.on && state.signal && !state.signal.aborted) {
      badge();
      return;
    }
    state.signal = new AbortController();
    const options = { capture: true, signal: state.signal.signal };
    addEventListener("mousedown", onDown, options);
    addEventListener("change", onChange, options);
    addEventListener("keydown", onKey, options);
    addEventListener("scroll", onScroll, { passive: true, capture: true, signal: state.signal.signal });
    addEventListener("pagehide", () => flush(), options);
    state.on = true;
    badge();
  };
  const finish = () => {
    flush();
    state.signal?.abort();
    state.signal = null;
    state.on = false;
    state.host?.remove();
    state.host = null;
  };
  switch (command) {
    case "tick":
      start();
      return { url: location.href, title: document.title, steps: state.steps.splice(0), stop: state.stop };
    case "stop": {
      finish();
      state.stop = false;
      return { url: location.href, title: document.title, steps: state.steps.splice(0), stop: true };
    }
    default:
      return null;
  }
}
