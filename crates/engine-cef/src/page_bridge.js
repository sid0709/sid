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
  let lastPaused = null;
  let reported = null;

  const update = () => {
    try {
      const now = elements().some(playing);
      const title = String(navigator.mediaSession?.metadata?.title || document.title || "");
      const state = `${now}\n${title}`;
      if (state === reported) return;
      reported = state;
      report({ kind: "media", playing: now, title });
    } catch (_) {}
  };

  const track = (event) => {
    if (typeof MediaElement !== "function" || !(event.target instanceof MediaElement)) return;
    if (event.type === "pause") lastPaused = event.target;
    update();
  };
  for (const type of ["play", "playing", "pause", "ended", "emptied"]) {
    document.addEventListener(type, track, true);
  }
  addEventListener("load", update, { once: true });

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
})();
