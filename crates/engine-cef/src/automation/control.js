(request) => {
  // What another program asked of the page, run in a world of Sid's own. Elements are named
  // by a CSS selector built here, so a later request finds the same element again.
  if (window.top !== window) return null;
  const visible = (el) => {
    const box = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return box.width > 0 && box.height > 0 && style.visibility !== "hidden" && style.display !== "none";
  };
  const inView = (el) => {
    const box = el.getBoundingClientRect();
    return box.bottom > 0 && box.right > 0 && box.top < innerHeight && box.left < innerWidth;
  };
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
  const clean = (text) => String(text || "").replace(/\s+/g, " ").trim().slice(0, 120);
  const name = (el) => clean(
    el.getAttribute("aria-label") || el.labels?.[0]?.innerText || el.getAttribute("placeholder") ||
    el.getAttribute("title") || el.getAttribute("alt") ||
    (el instanceof HTMLInputElement && ["submit", "button"].includes(el.type) ? el.value : "") ||
    el.innerText || el.getAttribute("name") || el.getAttribute("href") || "");
  const unique = (selector) => {
    try { return document.querySelectorAll(selector).length === 1; } catch (_) { return false; }
  };
  const selectorOf = (el) => {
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
      const selector = parts.join(" > ");
      if (unique(selector)) return selector;
    }
    return parts.join(" > ");
  };
  const CONTROLS = "a[href], button, input:not([type=hidden]), select, textarea, summary, [role=button], [role=link], [role=checkbox], [role=radio], [role=tab], [role=menuitem], [role=option], [role=switch], [contenteditable=true]";
  const controls = (all) => [...document.querySelectorAll(CONTROLS)]
    .filter((el) => !el.disabled && visible(el) && (all || inView(el)));
  const describe = (el, index) => ({ n: index + 1, role: role(el), name: name(el), selector: selectorOf(el) });
  const find = (selector) => {
    try { return document.querySelector(selector); } catch (_) { return null; }
  };
  switch (request.kind) {
    case "map":
      return controls(request.all).slice(0, 400).map(describe);
    case "find": {
      const wanted = clean(request.text).toLowerCase();
      if (!wanted) return [];
      const headings = [...document.querySelectorAll("h1, h2, h3, h4, label, [aria-label]")].filter(visible);
      return [...new Set([...controls(true), ...headings])]
        .filter((el) => name(el).toLowerCase().includes(wanted))
        .slice(0, 50)
        .map(describe);
    }
    case "read": {
      if (request.selector) {
        const el = find(request.selector);
        return el ? { text: (el.innerText || el.value || "").slice(0, 100000) } : null;
      }
      const text = (document.body?.innerText || "").replace(/\n{3,}/g, "\n\n").trim();
      return { title: document.title, url: location.href, text: text.slice(0, 100000) };
    }
    case "box": {
      const el = find(request.selector);
      if (!el || !visible(el)) return null;
      el.scrollIntoView({ block: "center", inline: "center" });
      const box = el.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2, role: role(el), name: name(el) };
    }
    case "focus": {
      const el = find(request.selector);
      if (!el) return false;
      el.scrollIntoView({ block: "center" });
      el.focus();
      if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) {
        el.select();
      } else if (el.isContentEditable) {
        const range = document.createRange();
        range.selectNodeContents(el);
        const selection = getSelection();
        selection.removeAllRanges();
        selection.addRange(range);
      }
      return document.activeElement === el || el.contains(document.activeElement);
    }
    case "select": {
      const el = find(request.selector);
      if (!(el instanceof HTMLSelectElement)) return null;
      const wanted = clean(request.option).toLowerCase();
      const option = [...el.options].find((each) => clean(each.text).toLowerCase() === wanted || each.value === request.option) ||
        [...el.options].find((each) => clean(each.text).toLowerCase().includes(wanted));
      if (!option) return null;
      el.value = option.value;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return clean(option.text);
    }
    case "checked": {
      const el = find(request.selector);
      if (!el) return null;
      if (el instanceof HTMLInputElement && ["checkbox", "radio"].includes(el.type)) return el.checked;
      const state = el.getAttribute("aria-checked");
      return state === null ? null : state === "true";
    }
    case "scroll": {
      const step = innerHeight * 0.8;
      if (request.way === "top") scrollTo(0, 0);
      else if (request.way === "bottom") scrollTo(0, document.documentElement.scrollHeight);
      else scrollBy(0, request.way === "up" ? -step : step);
      return { y: scrollY, height: document.documentElement.scrollHeight };
    }
    default:
      return null;
  }
}
