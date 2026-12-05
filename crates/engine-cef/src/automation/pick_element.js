(origin, x, y) => {
  // The element under the page menu, named so that the same element is found again on later
  // visits: by its id, or by the path of tags and classes from the nearest ancestor with one.
  if (window.top !== window || location.origin !== origin) return null;
  let element = document.elementFromPoint(x, y);
  if (!element || element === document.body || element === document.documentElement) return null;
  // Text and inline bits stand for the block they sit in.
  while (element.parentElement && element.parentElement !== document.body &&
      getComputedStyle(element).display.startsWith("inline")) {
    element = element.parentElement;
  }
  const step = (node) => {
    if (node.id && document.querySelectorAll("#" + CSS.escape(node.id)).length === 1) {
      return { selector: "#" + CSS.escape(node.id), unique: true };
    }
    let part = node.localName;
    const classes = [...node.classList].filter((name) => /^[A-Za-z_-][\w-]{0,40}$/.test(name)).slice(0, 3);
    if (classes.length) part += classes.map((name) => "." + CSS.escape(name)).join("");
    const siblings = node.parentElement ? [...node.parentElement.children].filter((other) => other.localName === node.localName) : [];
    if (siblings.length > 1) part += `:nth-of-type(${siblings.indexOf(node) + 1})`;
    return { selector: part, unique: false };
  };
  const parts = [];
  for (let node = element; node && node !== document.body && parts.length < 8; node = node.parentElement) {
    const { selector, unique } = step(node);
    parts.unshift(selector);
    if (unique) break;
  }
  const selector = parts.join(" > ");
  if (!selector || document.querySelectorAll(selector).length === 0) return null;
  element.style.setProperty("display", "none", "important");
  return selector.slice(0, 400);
}
