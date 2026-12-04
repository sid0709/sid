(origin, hotkey, textEnabled) => {
  if (window.top !== window || location.origin !== origin) return null;
  globalThis.sidStopLassoWatch?.();
  return new Promise(resolve => {
    const listeners = new AbortController();
    const options = {signal: listeners.signal, capture: true};
    const key = {alt: "Alt", control: "Control", meta: "Meta", shift: "Shift"}[hotkey];
    let down, released, timer, stopped = false;
    const host = document.createElement("div");
    const shadow = host.attachShadow({mode: "closed"});
    const button = document.createElement("button");
    host.style.cssText = "all:initial;position:fixed;z-index:2147483646;display:none";
    button.style.cssText = "display:block;border:2px solid white;background:#3d6cf5;box-shadow:0 1px 5px #0005;padding:0;border-radius:50%;width:16px;height:16px;cursor:pointer";
    button.type = "button";
    button.setAttribute("aria-label", "Lasso actions for selected text");
    shadow.append(button);
    if (textEnabled) document.documentElement.append(host);

    function finish(value = null) {
      if (stopped) return;
      stopped = true;
      listeners.abort();
      clearTimeout(timer);
      host.remove();
      if (globalThis.sidStopLassoWatch === finish) globalThis.sidStopLassoWatch = null;
      resolve(value);
    }

    function update() {
      const selection = window.getSelection();
      if (!textEnabled || document.hidden || !selection?.rangeCount || selection.isCollapsed || !selection.toString().trim()) {
        host.style.display = "none";
        return;
      }
      const range = selection.getRangeAt(0);
      const container = range.commonAncestorContainer;
      const parent = container.nodeType === Node.ELEMENT_NODE ? container : container.parentElement;
      const rect = range.getBoundingClientRect();
      if (parent?.closest("input, textarea, [contenteditable]") || rect.bottom <= 0 || rect.top >= innerHeight) {
        host.style.display = "none";
        return;
      }
      host.style.left = Math.max(4, Math.min(innerWidth - 20, rect.right + 5)) + "px";
      host.style.top = Math.max(4, Math.min(innerHeight - 20, rect.bottom - 5)) + "px";
      host.style.display = "block";
    }

    function only(event) {
      return Number(event.altKey) + Number(event.ctrlKey) + Number(event.metaKey) + Number(event.shiftKey) === 1;
    }

    window.addEventListener("keydown", event => {
      if (!event.isTrusted || event.repeat) return;
      if (event.key !== key || !only(event) || globalThis.sidAreaSelection) {
        down = released = undefined;
        return;
      }
      const now = performance.now();
      if (released !== undefined && now - released <= 450) {
        event.preventDefault();
        event.stopImmediatePropagation();
        finish({kind: "area"});
      } else {
        down = now;
        released = undefined;
      }
    }, options);
    window.addEventListener("keyup", event => {
      if (!event.isTrusted || event.key !== key || down === undefined) return;
      const now = performance.now();
      released = now - down <= 400 ? now : undefined;
      down = undefined;
    }, options);
    for (const type of ["blur", "pointerdown"]) {
      window.addEventListener(type, () => { down = released = undefined; }, options);
    }
    for (const type of ["selectionchange", "visibilitychange"]) {
      document.addEventListener(type, update, options);
    }
    window.addEventListener("scroll", update, options);
    button.addEventListener("pointerdown", event => event.preventDefault(), options);
    button.addEventListener("click", event => {
      if (!event.isTrusted) return;
      event.stopPropagation();
      const text = window.getSelection()?.toString().slice(0, 7000) ?? "";
      if (text.trim()) finish({kind: "text", text});
    }, options);

    globalThis.sidStopLassoWatch = finish;
    timer = setTimeout(finish, 18000);
    update();
  });
}
