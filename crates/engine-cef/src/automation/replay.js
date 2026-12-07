(command, payload) => {
  // Finds the controls of a recorded routine again on a page, shows which one a step is about, and
  // waits for the person where a step is theirs to do. It runs in a world of Sid's own.
  if (window.top !== window) return null;
  const state = (globalThis.sidReplay ??= { el: null, mark: null, badge: null, stop: false });
  const clean = (text, limit = 200) => String(text || "").replace(/\s+/g, " ").trim().slice(0, limit);
  const norm = (text) => clean(text).toLowerCase();
  const visible = (el) => {
    const box = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    return box.width > 0 && box.height > 0 && style.visibility !== "hidden" && style.display !== "none";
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
  const labelled = (el) => {
    const ids = el.getAttribute("aria-labelledby");
    return ids ? ids.split(/\s+/).map((id) => document.getElementById(id)?.innerText || "").join(" ") : "";
  };
  const name = (el) => clean(
    el.getAttribute("aria-label") || labelled(el) || el.labels?.[0]?.innerText || el.getAttribute("placeholder") ||
    el.getAttribute("title") || el.getAttribute("alt") ||
    (el instanceof HTMLInputElement && ["submit", "button", "reset"].includes(el.type) ? el.value : "") ||
    el.innerText || el.getAttribute("name") || "", 120);
  const CONTROLS = "a[href], button, input:not([type=hidden]), select, textarea, summary, label, [role=button], [role=link], [role=checkbox], [role=radio], [role=tab], [role=menuitem], [role=option], [role=switch], [role=combobox], [onclick], [contenteditable=true]";
  const find = (target) => {
    const wanted = { name: norm(target.name), text: norm(target.text), role: target.role, tag: target.tag };
    if (target.css) {
      let direct = null;
      try { direct = document.querySelectorAll(target.css); } catch (_) { /* a selector the page no longer takes */ }
      if (direct?.length === 1 && visible(direct[0])) {
        const el = direct[0];
        const same = !wanted.name || norm(name(el)) === wanted.name || norm(el.innerText) === wanted.text;
        if (same) return el;
      }
    }
    let best = null;
    let top = 0;
    for (const el of document.querySelectorAll(CONTROLS)) {
      if (el.disabled || !visible(el)) continue;
      let score = 0;
      const label = norm(name(el));
      const text = norm(el.innerText);
      if (wanted.name) {
        if (label === wanted.name) score += 6;
        else if (label && (label.includes(wanted.name) || wanted.name.includes(label))) score += 3;
      }
      if (wanted.text && text === wanted.text) score += 4;
      if (wanted.role && role(el) === wanted.role) score += 2;
      if (wanted.tag && el.localName === wanted.tag) score += 1;
      if (target.css) {
        try { if (el.matches(target.css)) score += 5; } catch (_) { /* as above */ }
      }
      if (score > top) {
        top = score;
        best = el;
      }
    }
    // Something that matches on little more than being a button is not the control.
    return top >= 4 ? best : null;
  };
  const clearMark = () => {
    state.mark?.remove();
    state.mark = null;
  };
  const mark = (el, text) => {
    clearMark();
    const box = el.getBoundingClientRect();
    const host = document.createElement("div");
    host.style.cssText = "all:initial;position:fixed;left:0;top:0;width:0;height:0;z-index:2147483646;pointer-events:none";
    const shadow = host.attachShadow({ mode: "closed" });
    const frame = document.createElement("div");
    frame.style.cssText = `position:fixed;left:${box.left - 4}px;top:${box.top - 4}px;width:${box.width + 8}px;height:${box.height + 8}px;border:3px solid #3d6cf5;border-radius:8px;box-shadow:0 0 0 4px #3d6cf555;pointer-events:none;transition:all .15s`;
    shadow.append(frame);
    if (text) {
      const note = document.createElement("div");
      note.textContent = text;
      const below = box.bottom + 40 < innerHeight;
      note.style.cssText = `position:fixed;left:${Math.max(8, Math.min(innerWidth - 280, box.left))}px;top:${below ? box.bottom + 10 : Math.max(8, box.top - 44)}px;max-width:270px;padding:6px 10px;border-radius:8px;background:#3d6cf5;color:#fff;font:600 13px system-ui,sans-serif;box-shadow:0 2px 8px #0005`;
      shadow.append(note);
    }
    document.documentElement.append(host);
    state.mark = host;
  };
  const showBadge = (text, stopLabel) => {
    state.badge?.remove();
    const host = document.createElement("div");
    host.style.cssText = "all:initial;position:fixed;right:12px;bottom:12px;z-index:2147483647";
    const shadow = host.attachShadow({ mode: "closed" });
    const box = document.createElement("div");
    box.style.cssText = "display:flex;gap:10px;align-items:center;padding:8px 12px;border-radius:999px;background:#1c1c1e;color:#fff;font:600 13px system-ui,sans-serif;box-shadow:0 2px 10px #0006";
    const label = document.createElement("span");
    label.textContent = text;
    const stop = document.createElement("button");
    stop.type = "button";
    stop.textContent = stopLabel;
    stop.style.cssText = "all:unset;cursor:pointer;padding:3px 10px;border-radius:999px;background:#ff453a;color:#fff";
    stop.addEventListener("click", () => { state.stop = true; });
    box.append(label, stop);
    shadow.append(box);
    document.documentElement.append(host);
    state.badge = host;
  };
  const inside = (el, event) => event.composedPath().includes(el);
  switch (command) {
    case "find": {
      const el = find(payload.target);
      state.el = el;
      if (!el) return { found: false };
      el.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
      const box = el.getBoundingClientRect();
      return {
        found: true,
        x: Math.round(box.left + box.width / 2),
        y: Math.round(box.top + box.height / 2),
        role: role(el),
        editable: !!(el.isContentEditable || el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !["checkbox", "radio", "button", "submit", "reset", "file"].includes(el.type))),
      };
    }
    case "mark":
      if (state.el) mark(state.el, payload?.text || "");
      return !!state.el;
    case "clear":
      clearMark();
      return true;
    case "badge":
      showBadge(payload.text, payload.stop);
      return state.stop;
    case "stopped":
      return state.stop;
    case "end":
      clearMark();
      state.badge?.remove();
      state.badge = null;
      state.stop = false;
      return true;
    case "select": {
      const el = state.el;
      if (!(el instanceof HTMLSelectElement)) return false;
      const wanted = norm(payload.value);
      const option = [...el.options].find((item) => norm(item.label) === wanted || norm(item.value) === wanted);
      if (!option) return false;
      el.value = option.value;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return true;
    }
    case "prepare_type": {
      const el = state.el;
      if (!el) return false;
      el.focus();
      if (el.select) el.select();
      else if (el.isContentEditable) document.getSelection()?.selectAllChildren(el);
      return true;
    }
    case "scroll":
      scrollTo({ top: payload.y, behavior: "instant" });
      return true;
    case "wait_click":
      // Resolves when the person presses the control, or when the time is up.
      return new Promise((resolve) => {
        const el = state.el;
        const done = (value) => {
          removeEventListener("click", onClick, true);
          clearTimeout(timer);
          resolve(value);
        };
        const onClick = (event) => {
          if (event.isTrusted && el && (inside(el, event) || el.contains(event.target))) done(true);
        };
        const timer = setTimeout(() => done(state.stop ? "stop" : false), payload.ms);
        addEventListener("click", onClick, true);
      });
    case "wait_value":
      // Resolves when the person has typed something in the field and left it or pressed Enter.
      return new Promise((resolve) => {
        const el = state.el;
        if (!el) return resolve(false);
        const read = () => (el.isContentEditable ? el.innerText : el.value) || "";
        const done = (value) => {
          el.removeEventListener("change", onChange, true);
          el.removeEventListener("blur", onChange, true);
          el.removeEventListener("keydown", onKey, true);
          clearTimeout(timer);
          resolve(value);
        };
        const onChange = () => { if (read()) done(true); };
        const onKey = (event) => { if (event.key === "Enter" && read()) done(true); };
        const timer = setTimeout(() => done(state.stop ? "stop" : false), payload.ms);
        el.addEventListener("change", onChange, true);
        el.addEventListener("blur", onChange, true);
        el.addEventListener("keydown", onKey, true);
        el.focus();
      });
    default:
      return null;
  }
}
