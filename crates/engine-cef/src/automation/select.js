(origin, area) => {
  if (window.top !== window || location.origin !== origin) return "";
  const limit = 7000;
  if (!area) return (window.getSelection()?.toString() || "").slice(0, limit);
  if (globalThis.sidAreaSelection) return "";
  globalThis.sidAreaSelection = true;

  return new Promise(resolve => {
    const overlay = document.createElement("div");
    const shadow = overlay.attachShadow({mode: "closed"});
    const region = document.createElement("canvas");
    region.width = Math.min(innerWidth, 8192);
    region.height = Math.min(innerHeight, 8192);
    const ink = region.getContext("2d");
    const hint = document.createElement("div");
    overlay.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;cursor:crosshair;touch-action:none;background:#0b16392b";
    region.style.cssText = "position:absolute;left:0;top:0;pointer-events:none";
    if (ink) {
      ink.strokeStyle = "#638cff";
      ink.fillStyle = "#638cff26";
      ink.lineWidth = 2;
      ink.lineJoin = ink.lineCap = "round";
    }
    hint.style.cssText = "position:absolute;top:14px;left:50%;transform:translateX(-50%);padding:7px 12px;background:#22232a;color:white;border-radius:10px;font:13px system-ui;pointer-events:none";
    hint.textContent = "Draw around part of the page · Esc to cancel";
    shadow.append(hint, region);
    document.documentElement.append(overlay);
    let pointer, done = false;
    const path = [];
    let left = Infinity, right = -Infinity, top = Infinity, bottom = -Infinity;
    const addPoint = event => {
      if (path.length >= 2500) return;
      const x = Math.max(0, Math.min(innerWidth, event.clientX));
      const y = Math.max(0, Math.min(innerHeight, event.clientY));
      const last = path.at(-1);
      if (last && Math.hypot(x - last.x, y - last.y) < 2) return;
      path.push({x, y});
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
      if (!ink || !last) return;
      ink.beginPath();
      ink.moveTo(last.x, last.y);
      ink.lineTo(x, y);
      ink.stroke();
    };
    const contains = (x, y) => {
      let inside = false;
      for (let i = 0, j = path.length - 1; i < path.length; j = i++) {
        const a = path[i], b = path[j];
        if ((a.y > y) !== (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x) inside = !inside;
      }
      return inside;
    };
    const listeners = new AbortController();
    const options = {capture: true, signal: listeners.signal};
    const finish = (value = "") => {
      if (done) return;
      done = true;
      globalThis.sidAreaSelection = false;
      clearTimeout(timeout);
      listeners.abort();
      overlay.remove();
      resolve(value);
    };
    const keys = event => {
      if (!event.isTrusted || event.key !== "Escape") return;
      event.stopImmediatePropagation();
      event.preventDefault();
      finish();
    };
    const timeout = setTimeout(finish, 30000);
    window.addEventListener("keydown", keys, options);
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) finish();
    }, options);
    overlay.addEventListener("pointerdown", event => {
      if (!event.isTrusted || event.button !== 0 || pointer !== undefined) return;
      event.stopPropagation();
      pointer = event.pointerId;
      addPoint(event);
      overlay.setPointerCapture(pointer);
    });
    overlay.addEventListener("pointermove", event => {
      if (event.isTrusted && event.pointerId === pointer) addPoint(event);
    });
    overlay.addEventListener("pointercancel", () => finish());
    overlay.addEventListener("pointerup", event => {
      if (!event.isTrusted || event.pointerId !== pointer) return;
      addPoint(event);
      const width = right - left, height = bottom - top;
      if (path.length < 3 || width < 8 || height < 8) {
        finish();
        return;
      }
      overlay.style.pointerEvents = "none";
      const result = [];
      const code = new Set();
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      let count = 0, bytes = 0;
      for (let node = walker.nextNode(); node && count < 7000 && bytes < limit; node = walker.nextNode(), count++) {
        if (!node.data.trim() || node.parentElement?.closest("script,style,textarea,select")) continue;
        range.selectNodeContents(node);
        const match = [...range.getClientRects()].some(rect => {
          const x = Math.max(left, rect.left), y = Math.max(top, rect.top);
          const w = Math.min(right, rect.right) - x, h = Math.min(bottom, rect.bottom) - y;
          return w > 0 && h > 0 && [0.125, 0.5, 0.875].some(f => contains(x + w * f, y + h / 2));
        });
        if (!match || !node.parentElement.checkVisibility()) continue;
        const text = node.data.trim().slice(0, limit - bytes);
        bytes += text.length + 1;
        result.push(text);
        const block = node.parentElement.closest("pre, code");
        if (block && code.size < 5) code.add(block.closest("pre") || block);
      }
      finish({
        text: result.join("\n").slice(0, limit),
        code: [...code].map(block => block.innerText).join("\n\n").slice(0, limit),
        clip: {x: left + scrollX, y: top + scrollY, width, height},
      });
    });
  });
}
