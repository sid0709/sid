// Runs in a web page's main world before the page's own scripts. It tells the browser what the
// system shows for the page: notifications the site may show, and whether its media plays.
(() => {
  const send = globalThis.sidPageBridge;
  delete globalThis.sidPageBridge;
  if (typeof send !== "function") return;
  const stringify = JSON.stringify;
  const report = (payload) => {
    try {
      send(stringify(payload));
    } catch (_) {}
  };

  // Notification keeps its surface; the browser shows the notification once the site holds
  // the permission, which the browser checks again on its side.
  const Native = globalThis.Notification;
  if (typeof Native === "function") {
    class Notification extends EventTarget {
      #handlers = {};
      #closed = false;

      constructor(title, options) {
        super();
        const settings = options !== null && typeof options === "object" ? options : {};
        this.title = String(title);
        this.body = String(settings.body ?? "");
        this.tag = String(settings.tag ?? "");
        this.icon = String(settings.icon ?? "");
        this.data = settings.data ?? null;
        this.dir = settings.dir ?? "auto";
        this.lang = String(settings.lang ?? "");
        this.silent = Boolean(settings.silent);
        this.requireInteraction = Boolean(settings.requireInteraction);
        this.timestamp = Number(settings.timestamp ?? Date.now());
        let granted = false;
        try {
          granted = Native.permission === "granted";
        } catch (_) {}
        if (granted) {
          report({ kind: "notification", title: this.title, body: this.body, tag: this.tag });
        }
        setTimeout(() => this.dispatchEvent(new Event(granted ? "show" : "error")), 0);
      }

      static get permission() {
        return Native.permission;
      }

      static requestPermission(callback) {
        return Native.requestPermission(callback);
      }

      close() {
        if (this.#closed) return;
        this.#closed = true;
        setTimeout(() => this.dispatchEvent(new Event("close")), 0);
      }

      #handle(type, handler) {
        const previous = this.#handlers[type];
        if (previous) this.removeEventListener(type, previous);
        this.#handlers[type] = typeof handler === "function" ? handler : null;
        if (this.#handlers[type]) this.addEventListener(type, this.#handlers[type]);
      }

      get onclick() { return this.#handlers.click ?? null; }
      set onclick(handler) { this.#handle("click", handler); }
      get onshow() { return this.#handlers.show ?? null; }
      set onshow(handler) { this.#handle("show", handler); }
      get onclose() { return this.#handlers.close ?? null; }
      set onclose(handler) { this.#handle("close", handler); }
      get onerror() { return this.#handlers.error ?? null; }
      set onerror(handler) { this.#handle("error", handler); }
    }
    Object.defineProperty(globalThis, "Notification", {
      value: Notification,
      writable: true,
      enumerable: false,
      configurable: true,
    });
  }

  // Media keys first go to the page's own Media Session handlers, as they do in Chrome.
  const actions = new Map();
  const session = navigator.mediaSession;
  if (session && typeof session.setActionHandler === "function") {
    const setActionHandler = session.setActionHandler;
    Object.defineProperty(session, "setActionHandler", {
      value: function (action, handler) {
        const result = setActionHandler.call(this, action, handler);
        if (typeof handler === "function") actions.set(action, handler);
        else actions.delete(action);
        return result;
      },
      writable: true,
      enumerable: false,
      configurable: true,
    });
  }

  const MediaElement = globalThis.HTMLMediaElement;
  const elements = () => Array.from(document.querySelectorAll("audio, video"));
  const playing = (element) => !element.paused && !element.ended;
  // The elements that have played and not finished. A paused one is still media the person can
  // resume, so it stays; a page that never played anything has none, and the browser shows no
  // media button for it.
  const started = new Set();
  let lastPaused = null;
  // What the browser knows at first: nothing plays and nothing has played.
  const idle = "false\nfalse\n";
  let reported = idle;

  const update = () => {
    try {
      for (const element of started) {
        if (!element.isConnected || element.ended) started.delete(element);
      }
      const now = elements().some(playing);
      const active = now || started.size > 0;
      const title = active
        ? String(navigator.mediaSession?.metadata?.title || document.title || "")
        : "";
      const state = `${now}\n${active}\n${title}`;
      if (state === reported) return;
      reported = state;
      report({ kind: "media", playing: now, active, title });
    } catch (_) {}
  };

  const track = (event) => {
    if (typeof MediaElement !== "function" || !(event.target instanceof MediaElement)) return;
    if (event.type === "pause") lastPaused = event.target;
    if (event.type === "play" || event.type === "playing") started.add(event.target);
    else if (event.type === "ended" || event.type === "emptied") started.delete(event.target);
    update();
  };
  for (const type of ["play", "playing", "pause", "ended", "emptied"]) {
    document.addEventListener(type, track, true);
  }
  addEventListener("load", update, { once: true });
  // A link inside a single-page app changes the tab's address without a new page, and the
  // browser forgets the tab's media then: say again what is playing.
  globalThis.navigation?.addEventListener?.("navigatesuccess", () => {
    if (reported === idle) return;
    reported = null;
    update();
  });

  const control = (verb) => {
    try {
      const action = verb === "toggle" ? (elements().some(playing) ? "pause" : "play") : verb;
      if (action !== "play" && action !== "pause") return;
      const handler = actions.get(action);
      if (handler) {
        handler({ action });
      } else if (action === "pause") {
        for (const element of elements()) {
          if (playing(element)) element.pause();
        }
      } else {
        const target = lastPaused?.isConnected ? lastPaused : elements().find((element) => element.paused);
        target?.play()?.catch(() => {});
      }
    } catch (_) {}
  };
  Object.defineProperty(globalThis, "__sidMedia", {
    value: control,
    writable: false,
    enumerable: false,
    configurable: false,
  });

  // Mouse gestures: the right button held while the pointer moves. The browser switches them on
  // for a page (`__sidGestures`), reads the path here, and holds the page's menu until the button
  // is up. Only the person's own mouse counts: a script's events are not trusted.
  if (window.top === window) {
    let path = null;
    let far = false;
    let silence = 0;
    let trail = null;
    const config = () => {
      const value = globalThis.__sidGestures;
      return value && value.on === true ? value : null;
    };
    const clear = () => {
      if (trail) trail.host.remove();
      trail = null;
    };
    const draw = () => {
      if (!trail) {
        const host = document.createElement("div");
        host.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none";
        const shadow = host.attachShadow({ mode: "closed" });
        const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
        svg.setAttribute("width", "100%");
        svg.setAttribute("height", "100%");
        svg.style.cssText = "position:fixed;inset:0;pointer-events:none";
        const line = document.createElementNS("http://www.w3.org/2000/svg", "polyline");
        line.setAttribute("fill", "none");
        line.setAttribute("stroke", "#3d6cf5");
        line.setAttribute("stroke-width", "4");
        line.setAttribute("stroke-linecap", "round");
        line.setAttribute("stroke-linejoin", "round");
        line.setAttribute("opacity", "0.85");
        svg.append(line);
        shadow.append(svg);
        document.documentElement.append(host);
        trail = { host, line };
      }
      trail.line.setAttribute("points", path.map((point) => point.join(",")).join(" "));
    };
    const sample = (points) => {
      const step = Math.max(1, Math.ceil(points.length / 80));
      const kept = points.filter((_, index) => index % step === 0);
      if (kept[kept.length - 1] !== points[points.length - 1]) kept.push(points[points.length - 1]);
      return kept;
    };
    const cancel = () => {
      if (!path) return;
      path = null;
      clear();
      report({ kind: "gesture", phase: "cancel" });
    };
    addEventListener("mousedown", (event) => {
      if (event.button !== 2 || !event.isTrusted || !config()) return;
      path = [[Math.round(event.clientX), Math.round(event.clientY)]];
      far = false;
      report({ kind: "gesture", phase: "down" });
    }, true);
    addEventListener("mousemove", (event) => {
      if (!path || !event.isTrusted) return;
      if ((event.buttons & 2) === 0) {
        cancel();
        return;
      }
      const x = Math.round(event.clientX);
      const y = Math.round(event.clientY);
      const last = path[path.length - 1];
      if (Math.hypot(x - last[0], y - last[1]) < 3 || path.length >= 400) return;
      path.push([x, y]);
      if (!far) {
        const reach = Number(config()?.threshold) || 24;
        far = Math.hypot(x - path[0][0], y - path[0][1]) >= reach;
      }
      if (far) draw();
    }, true);
    addEventListener("mouseup", (event) => {
      if (!path || event.button !== 2 || !event.isTrusted) return;
      const taken = path;
      path = null;
      clear();
      if (far) {
        // Where the menu comes with the button coming up, it is kept from opening here; where it
        // came with the press, the browser lets the one it held go.
        silence = performance.now();
        event.stopImmediatePropagation();
      }
      report({ kind: "gesture", phase: "up", far, points: sample(taken) });
    }, true);
    addEventListener("contextmenu", (event) => {
      if (event.isTrusted && silence && performance.now() - silence < 700) {
        silence = 0;
        event.preventDefault();
      }
    }, true);
    addEventListener("keydown", (event) => {
      if (path && event.key === "Escape") cancel();
    }, true);
    // Only the window losing the focus ends a gesture. A field of the page losing it is no end:
    // the press itself moves the focus, and that would drop the held menu too.
    addEventListener("blur", (event) => {
      if (event.target === window) cancel();
    }, true);
  }

  // Link previews, as in Firefox: a link held pressed for a moment, or clicked with Shift and
  // Option, is shown beside the page instead of followed. The browser switches this on for a page
  // (`__sidPeek`). Only the person's own mouse counts, and only links to web pages.
  if (window.top === window) {
    const Anchor = globalThis.HTMLAnchorElement;
    const Area = globalThis.HTMLAreaElement;
    const later = setTimeout;
    const forget = clearTimeout;
    const HOLD = 600;
    const SLOP = 6;
    let held = null;
    let swallow = false;
    const on = () => {
      try {
        return globalThis.__sidPeek?.on === true;
      } catch (_) {
        return false;
      }
    };
    const linkOf = (event) => {
      try {
        for (const node of event.composedPath()) {
          if ((Anchor && node instanceof Anchor) || (Area && node instanceof Area)) {
            const href = String(node.href || "");
            return /^https?:\/\//i.test(href) ? href : null;
          }
        }
      } catch (_) {}
      return null;
    };
    const plain = (event) => !(event.shiftKey || event.altKey || event.metaKey || event.ctrlKey);
    const letGo = () => {
      if (held) forget(held.timer);
      held = null;
    };
    const peek = (href) => report({ kind: "peek", address: href.slice(0, 2048) });
    addEventListener("mousedown", (event) => {
      letGo();
      swallow = false;
      if (event.button !== 0 || !event.isTrusted || !plain(event) || !on()) return;
      const href = linkOf(event);
      if (!href) return;
      const start = [event.clientX, event.clientY];
      const timer = later(() => {
        held = null;
        swallow = true;
        peek(href);
      }, HOLD);
      held = { start, timer };
    }, true);
    addEventListener("mousemove", (event) => {
      if (!held || !event.isTrusted) return;
      if (Math.hypot(event.clientX - held.start[0], event.clientY - held.start[1]) > SLOP) letGo();
    }, true);
    addEventListener("mouseup", (event) => {
      if (event.button !== 0 || !event.isTrusted) return;
      letGo();
      // The click that ends a held press comes at once; a later click is a new one.
      if (swallow) later(() => { swallow = false; }, 0);
    }, true);
    addEventListener("dragstart", letGo, true);
    addEventListener("blur", (event) => {
      if (event.target === window) letGo();
    }, true);
    addEventListener("click", (event) => {
      if (event.button !== 0 || !event.isTrusted) return;
      if (swallow) {
        swallow = false;
        event.preventDefault();
        event.stopImmediatePropagation();
        return;
      }
      if (!event.shiftKey || !event.altKey || event.metaKey || event.ctrlKey || !on()) return;
      const href = linkOf(event);
      if (!href) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      peek(href);
    }, true);
  }

  // Whether the person has pinched into the page: a pinch on a zoomed page zooms it out, and is
  // not the browser's to open its tab overview with.
  if (window.top === window && globalThis.visualViewport) {
    const viewport = globalThis.visualViewport;
    let zoomed = false;
    viewport.addEventListener("resize", () => {
      const now = viewport.scale > 1.01;
      if (now === zoomed) return;
      zoomed = now;
      report({ kind: "zoom", zoomed });
    });
  }

  // Sign-ins, on HTTPS pages only: the user name and password the page sends, for the browser
  // to offer to save, and a new password's field taking the keyboard, for it to offer a strong
  // password. The browser takes the page's origin from the frame, not from here.
  if (location.protocol === "https:" && typeof globalThis.HTMLInputElement === "function") {
    const Input = globalThis.HTMLInputElement;
    const isPassword = (field) => field instanceof Input && field.type === "password";
    const textual = (field) => field instanceof Input && ["text", "email", "tel"].includes(field.type);
    const token = (field) => String(field.autocomplete || "").toLowerCase();
    const isEmail = (field) => field instanceof Input && (field.type === "email" ||
      (field.type === "text" && token(field).split(/\s+/).includes("email")));
    const around = (field) =>
      field.form ? Array.from(field.form.elements) : Array.from(document.querySelectorAll("input")).slice(0, 512);
    const isNew = (field) => {
      if (token(field).includes("new-password")) return true;
      if (token(field).includes("current-password")) return false;
      if (around(field).filter(isPassword).length >= 2) return true;
      const hint = [field.form?.id, field.form?.name, field.form?.getAttribute?.("action"), field.id, field.name]
        .join(" ")
        .toLowerCase();
      return /regist|sign.?up|join|create.?account|new.?pass/.test(hint);
    };
    let sent = "";
    const capture = (field) => {
      try {
        const fields = around(field);
        const passwords = fields.filter((each) => isPassword(each) && each.value);
        if (passwords.length === 0 || passwords.length > 3) return;
        const chosen =
          passwords.find((each) => token(each).includes("new-password")) ||
          (passwords.length === 3 ? passwords[1] : passwords[passwords.length - 1]);
        const named = fields.find((each) => textual(each) && each.value && (/username|email/.test(token(each)) || isEmail(each)));
        const before = fields.slice(0, fields.indexOf(passwords[0])).filter((each) => textual(each) && each.value);
        const user = String((named || before[before.length - 1])?.value ?? "").slice(0, 256);
        const password = String(chosen.value).slice(0, 512);
        if (`${user}\n${password}` === sent) return;
        sent = `${user}\n${password}`;
        report({ kind: "login", user, password });
      } catch (_) {}
    };
    document.addEventListener(
      "submit",
      (event) => {
        const form = event.target;
        const field = form instanceof HTMLFormElement ? Array.from(form.elements).find(isPassword) : null;
        if (field) capture(field);
      },
      true,
    );
    document.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Enter" && isPassword(event.target)) capture(event.target);
      },
      true,
    );
    document.addEventListener(
      "click",
      (event) => {
        const target = event.target instanceof Element ? event.target : null;
        const button = target?.closest("button, input[type=submit], [role=button]");
        if (!button) return;
        const field = around(button).find((each) => isPassword(each) && each.value);
        if (field) capture(field);
      },
      true,
    );
    // A field that saved entries could fill: the kind of form only, once a page.
    const offered = new Set();
    const fillKind = (field) => {
      if (!(field instanceof Input) && !(field instanceof HTMLSelectElement)) return null;
      const auto = token(field);
      const hint = [field.name, field.id, field.getAttribute("placeholder")].join(" ").toLowerCase();
      if (/(^|\s)one-time-code(\s|$)/.test(auto) || /otp|one.?time|verification.?code|2fa|totp|mfa.?code/.test(hint)) {
        return "code";
      }
      if (/(^|\s)cc-/.test(auto) || /card.?num|cc.?num|cvc|cvv|card.?holder|expir/.test(hint)) return "card";
      if (isPassword(field)) return isNew(field) ? null : "login";
      if (isEmail(field) && !field.disabled && !field.readOnly) return "email";
      const nearPassword = () => around(field).some(isPassword);
      if (textual(field) && (/username/.test(auto) || (/email|user|login/.test(`${auto} ${hint}`) && nearPassword()))) {
        return "login";
      }
      const address =
        /(^|\s)(name|given-name|family-name|street-address|address-line\d|address-level\d|postal-code|country|country-name|tel|organization)(\s|$)/;
      if (address.test(auto) || /address|street|zip|postal|city|phone/.test(hint)) return "address";
      return null;
    };
    document.addEventListener(
      "focusin",
      (event) => {
        const field = event.target;
        if (isPassword(field) && !field.value && isNew(field)) report({ kind: "newpassword" });
        try {
          const kind = fillKind(field);
          if (kind && !offered.has(kind)) {
            offered.add(kind);
            report({ kind: "fillfield", field: kind });
          }
        } catch (_) {}
      },
      true,
    );
  }
})();
