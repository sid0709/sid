// Reads the page aloud with the browser's own speech synthesis: what is selected, else the article
// Readability finds, else the page's text. A small bar at the bottom pauses, resumes and stops it,
// and running this again while it reads stops it. Runs inside the page, after Readability's source.
(() => {
  const BAR = "sid-read-aloud";
  const previous = document.getElementById(BAR);
  if (previous) {
    if (previous.stopReading) previous.stopReading();
    return;
  }
  const synth = window.speechSynthesis;
  if (!synth || typeof SpeechSynthesisUtterance === "undefined") {
    alert("Reading aloud is not available in this build.");
    return;
  }
  const LIMIT = 30000;
  const clean = (text) => String(text || "").replace(/\s+/g, " ").trim();

  let text = clean(window.getSelection && window.getSelection().toString());
  if (!text) {
    try {
      const article = new Readability(document.cloneNode(true)).parse();
      text = clean(article && article.textContent);
      if (article && article.title && text) text = clean(article.title) + ". " + text;
    } catch (_) {
      /* the page may not suit it: its plain text is read below */
    }
  }
  if (text.length < 80) text = clean(document.body && document.body.innerText);
  if (!text) {
    alert("There is no text on this page to read aloud.");
    return;
  }
  text = text.slice(0, LIMIT);

  // Sentences grouped into short pieces: long ones are what some voices stop in the middle of.
  const pieces = [];
  let current = "";
  for (const sentence of text.split(/(?<=[.!?。！？…])\s+/)) {
    if (current && current.length + sentence.length > 220) {
      pieces.push(current);
      current = "";
    }
    current = current ? current + " " + sentence : sentence;
    while (current.length > 400) {
      const space = current.lastIndexOf(" ", 400);
      const at = space > 100 ? space : 400;
      pieces.push(current.slice(0, at));
      current = current.slice(at).trim();
    }
  }
  if (current) pieces.push(current);

  const language = (document.documentElement.lang || navigator.language || "en").toLowerCase();
  const family = (tag) => tag.toLowerCase().split(/[-_]/)[0];
  const pickVoice = () => {
    const voices = synth.getVoices();
    return (
      voices.find((voice) => voice.lang.toLowerCase().replace("_", "-") === language) ||
      voices.find((voice) => family(voice.lang) === family(language)) ||
      null
    );
  };

  const host = document.createElement("div");
  host.id = BAR;
  host.style.cssText =
    "all:initial;position:fixed;left:50%;bottom:20px;transform:translateX(-50%);z-index:2147483647";
  const root = host.attachShadow({ mode: "closed" });
  const style = document.createElement("style");
  style.textContent =
    ".bar{display:flex;align-items:center;gap:10px;padding:8px 10px 8px 16px;border-radius:999px;" +
    "background:#1f2330;color:#fff;font:13px/1.2 -apple-system,system-ui,sans-serif;" +
    "box-shadow:0 8px 28px rgba(0,0,0,.35)}" +
    "button{all:unset;cursor:pointer;padding:6px 12px;border-radius:999px;background:rgba(255,255,255,.14)}" +
    "button:hover{background:rgba(255,255,255,.24)}button:focus-visible{outline:2px solid #8fb0ff}" +
    ".count{opacity:.7;font-variant-numeric:tabular-nums}";
  const bar = document.createElement("div");
  bar.className = "bar";
  bar.setAttribute("role", "group");
  bar.setAttribute("aria-label", "Reading aloud");
  const title = document.createElement("span");
  title.textContent = "Reading aloud";
  const count = document.createElement("span");
  count.className = "count";
  const pause = document.createElement("button");
  pause.textContent = "Pause";
  const stopButton = document.createElement("button");
  stopButton.textContent = "Stop";
  bar.append(title, count, pause, stopButton);
  root.append(style, bar);

  let stopped = false;
  const stop = () => {
    stopped = true;
    synth.cancel();
    host.remove();
    document.removeEventListener("keydown", onKey, true);
  };
  const onKey = (event) => {
    if (event.key === "Escape") stop();
  };
  host.stopReading = stop;
  stopButton.addEventListener("click", stop);
  pause.addEventListener("click", () => {
    if (synth.paused) {
      synth.resume();
      pause.textContent = "Pause";
    } else {
      synth.pause();
      pause.textContent = "Resume";
    }
  });
  document.addEventListener("keydown", onKey, true);

  const speak = () => {
    if (stopped) return;
    synth.cancel();
    const voice = pickVoice();
    pieces.forEach((piece, number) => {
      const utterance = new SpeechSynthesisUtterance(piece);
      utterance.lang = voice ? voice.lang : language;
      if (voice) utterance.voice = voice;
      utterance.onstart = () => {
        count.textContent = number + 1 + " / " + pieces.length;
      };
      utterance.onend = () => {
        if (number === pieces.length - 1 && !stopped) stop();
      };
      utterance.onerror = (event) => {
        if (stopped || event.error === "canceled" || event.error === "interrupted") return;
        stop();
        alert("The page could not be read aloud (" + event.error + ").");
      };
      synth.speak(utterance);
    });
  };

  document.documentElement.appendChild(host);
  if (synth.getVoices().length) {
    speak();
  } else {
    // Voices arrive a moment after the first ask; go on without them if they never do.
    let started = false;
    const go = () => {
      if (!started) {
        started = true;
        speak();
      }
    };
    synth.addEventListener("voiceschanged", go, { once: true });
    setTimeout(go, 1200);
  }
})();
