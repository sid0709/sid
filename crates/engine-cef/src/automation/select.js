(origin, area) => {
  if (window.top !== window || location.origin !== origin) return "";
  const limit = 7000;
  if (!area) return (window.getSelection()?.toString() || "").slice(0, limit);
  if (globalThis.sidAreaSelection) return "";
  globalThis.sidAreaSelection = true;

  return new Promise(resolve => {
    const overlay = document.createElement("div");
    const shadow = overlay.attachShadow({mode: "closed"});
    const region = document.createElement("div");
    const hint = document.createElement("div");
    overlay.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;cursor:crosshair;touch-action:none;background:#0b16392b";
    region.style.cssText = "position:absolute;pointer-events:none;border:2px solid #638cff;background:#638cff26;border-radius:6px";
    hint.style.cssText = "position:absolute;top:14px;left:50%;transform:translateX(-50%);padding:7px 12px;background:#22232a;color:white;border-radius:10px;font:13px system-ui;pointer-events:none";
    hint.textContent = "Drag over the page · Esc to cancel";
    shadow.append(hint, region);
    document.documentElement.append(overlay);
    let start, done = false;
    const bounds = event => {
      const x = Math.min(start.x, event.clientX);
      const y = Math.min(start.y, event.clientY);
      return {x, y, width: Math.abs(start.x - event.clientX), height: Math.abs(start.y - event.clientY)};
    };
    const finish = (value = "") => {
      if (done) return;
      done = true;
      globalThis.sidAreaSelection = false;
      clearTimeout(timeout);
      window.removeEventListener("keydown", keys, true);
      overlay.remove();
      resolve(value);
    };
    const keys = event => {
      if (event.key !== "Escape") return;
      event.stopImmediatePropagation();
      event.preventDefault();
      finish();
    };
    const timeout = setTimeout(finish, 30000);
    window.addEventListener("keydown", keys, true);
    overlay.addEventListener("pointerdown", event => {
      if (event.button !== 0) return;
      event.stopPropagation();
      start = {x: event.clientX, y: event.clientY};
      overlay.setPointerCapture(event.pointerId);
    });
    overlay.addEventListener("pointermove", event => {
      if (!start) return;
      const box = bounds(event);
      for (const [side, value] of Object.entries({left: box.x, top: box.y, width: box.width, height: box.height})) {
        region.style[side] = value + "px";
      }
    });
    overlay.addEventListener("pointercancel", () => finish());
    overlay.addEventListener("pointerup", event => {
      if (!start) return;
      const box = bounds(event);
      if (box.width < 8 || box.height < 8) {
        finish();
        return;
      }
      overlay.style.pointerEvents = "none";
      const result = [];
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      let count = 0, bytes = 0;
      for (let node = walker.nextNode(); node && count < 7000 && bytes < limit; node = walker.nextNode(), count++) {
        if (!node.data.trim() || node.parentElement?.closest("script,style,textarea,select")) continue;
        range.selectNodeContents(node);
        const match = [...range.getClientRects()].some(rect => rect.width && rect.height &&
          rect.right > box.x && rect.bottom > box.y && rect.left < box.x + box.width && rect.top < box.y + box.height);
        if (!match || !node.parentElement.checkVisibility()) continue;
        const text = node.data.trim().slice(0, limit - bytes);
        bytes += text.length + 1;
        result.push(text);
      }
      finish(result.join("\n").slice(0, limit));
    });
  });
}
