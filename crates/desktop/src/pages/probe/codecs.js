// Which audio and video formats this build of Sid can play, which only a page can ask the engine.
// The formats and the types to ask about are in `#formats`; each answer is told to Settings, which
// draws it (`sid://settings/apply/probe`). Nothing is shown here.
(() => {
  const token = document.querySelector('input[name="sid_form_token"]')?.value ?? '';
  const tell = (name, yes) =>
    fetch('sid://settings/apply/probe', {
      method: 'POST',
      body: new URLSearchParams({ name, yes: yes ? '1' : '0', text: '', sid_form_token: token }),
    }).catch(() => {});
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

  for (const [name, types] of JSON.parse(document.querySelector('#formats').textContent)) {
    tell(name, types.some(plays));
  }
})();
