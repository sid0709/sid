// Which audio and video formats this build of Sid can play. The page already holds, for each
// format, the three answers in the language of Sid's screens (checking, supported, not supported)
// and the types to ask about; this only shows the answer that is true. It draws no text of its
// own, so it is the same in every language, and running it again gives the same page.
(() => {
  const player = {
    video: document.createElement('video'),
    audio: document.createElement('audio'),
  };
  // Media Source Extensions, which streaming sites play through, when this page has them.
  const streaming = typeof MediaSource !== 'undefined' && typeof MediaSource.isTypeSupported === 'function'
    ? MediaSource
    : null;

  // Whether the engine says it can play `type`: the media element must not answer "no", and where
  // Media Source Extensions exist they must agree.
  function plays(type) {
    try {
      const element = type.startsWith('audio/') ? player.audio : player.video;
      if (!element.canPlayType(type)) return false;
      return !streaming || streaming.isTypeSupported(type);
    } catch {
      return false;
    }
  }

  // Shows the answer called `state` of a format's cell and hides the others.
  function show(cell, state) {
    for (const answer of cell.querySelectorAll('[data-codec-state]')) {
      answer.hidden = answer.dataset.codecState !== state;
    }
  }

  for (const cell of document.querySelectorAll('[data-codec]')) {
    const types = (cell.dataset.types || '').split('|').filter(Boolean);
    show(cell, types.some(plays) ? 'supported' : 'unsupported');
  }
})();
