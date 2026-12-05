function bindTintEditor(editor) {
  const pad = editor.querySelector('.tint-pad');
  const fewer = editor.querySelector('[data-fewer]');
  const more = editor.querySelector('[data-more]');
  const apply = editor.querySelector('[data-apply-tint]');
  const colors = JSON.parse(editor.dataset.colors);
  const stops = Array.from({length: 13}, (_, index) => `hsl(${index * 30} 85% 62%)`);
  let selected = 0;
  let dragging = null;
  let moved = false;

  pad.style.background = `linear-gradient(transparent, #ffffffeb), linear-gradient(to right, ${stops.join(',')})`;
  try {
    selected = Math.min(Number(sessionStorage.getItem('settings-tint-knob')) || 0, colors.length - 1);
  } catch {}

  function preview() {
    const canvas = colors.map(([hue, saturation]) => {
      const percent = Math.max(30, Math.min(90, saturation / 10));
      return `color-mix(in srgb,var(--bg),hsl(${hue * .36} ${percent}% var(--tint-lightness)) var(--tint-strength))`;
    });
    document.documentElement.style.setProperty('--canvas',
      canvas.length === 1 ? canvas[0] : `linear-gradient(to bottom right,${canvas.join(',')})`);
    apply.hidden = false;
  }

  function paint() {
    while (pad.childElementCount > colors.length) pad.lastElementChild.remove();
    colors.forEach(([hue, saturation], index) => {
      let knob = pad.children[index];
      if (!knob) {
        knob = document.createElement('button');
        knob.className = 'tint-knob';
        knob.type = 'button';
        knob.dataset.index = index;
        knob.setAttribute('aria-label', `Color ${index + 1}. Use arrow keys to change the tint.`);
        pad.append(knob);
      }
      knob.setAttribute('aria-pressed', index === selected);
      knob.style.left = `clamp(12px, ${hue / 10}%, 100% - 12px)`;
      knob.style.top = `clamp(12px, ${100 - saturation / 10}%, 100% - 12px)`;
      knob.style.background = `hsl(${hue * .36} ${saturation / 10}% 63%)`;
    });
    fewer.disabled = colors.length <= 1;
    more.disabled = colors.length >= 3;
    editor.elements.value.value = JSON.stringify(colors);
  }

  function setPoint(event) {
    const {left, top, width, height} = pad.getBoundingClientRect();
    colors[selected] = [
      clamp(1000 * (event.clientX - left) / width),
      clamp(1000 * (1 - (event.clientY - top) / height)),
    ];
    moved = true;
    paint();
    preview();
  }

  function clamp(number) {
    return Math.max(0, Math.min(1000, Math.round(number)));
  }

  pad.addEventListener('pointerdown', event => {
    if (event.button !== 0 || dragging !== null) return;
    event.preventDefault();
    dragging = event.pointerId;
    pad.setPointerCapture(dragging);
    if (event.target.matches('.tint-knob')) {
      selected = Number(event.target.dataset.index);
      paint();
    } else {
      setPoint(event);
    }
  });
  pad.addEventListener('pointermove', event => {
    if (event.pointerId === dragging) setPoint(event);
  });
  pad.addEventListener('pointerup', event => {
    if (event.pointerId !== dragging) return;
    dragging = null;
    if (moved) editor.requestSubmit();
  });
  pad.addEventListener('pointercancel', () => {
    dragging = null;
    moved = false;
  });
  pad.addEventListener('keydown', event => {
    const direction = {ArrowLeft: [-10, 0], ArrowRight: [10, 0], ArrowUp: [0, 10], ArrowDown: [0, -10]}[event.key];
    if (!direction || !event.target.matches('.tint-knob')) return;
    event.preventDefault();
    selected = Number(event.target.dataset.index);
    colors[selected] = colors[selected].map((value, axis) => clamp(value + direction[axis]));
    paint();
    preview();
  });
  more.addEventListener('click', () => {
    const [hue, saturation] = colors[selected];
    colors.push([(hue + 260) % 1000, saturation]);
    selected = colors.length - 1;
    paint();
    preview();
    editor.requestSubmit();
  });
  fewer.addEventListener('click', () => {
    colors.splice(selected, 1);
    selected = Math.min(selected, colors.length - 1);
    paint();
    preview();
    editor.requestSubmit();
  });
  editor.addEventListener('submit', () => {
    try { sessionStorage.setItem('settings-tint-knob', String(selected)); } catch {}
  });
  paint();
}

onSettingsContent(root => root.querySelectorAll('.tint-editor').forEach(bindTintEditor));
