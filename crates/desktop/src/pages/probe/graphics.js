// What the engine renders with, which only a page can ask it. It shows nothing: each answer is
// told to Settings, which draws it (`sid://settings/apply/probe`).
(() => {
  const token = document.querySelector('input[name="sid_form_token"]')?.value ?? '';
  const tell = (name, yes, text) =>
    fetch('sid://settings/apply/probe', {
      method: 'POST',
      body: new URLSearchParams({ name, yes: yes ? '1' : '0', text, sid_form_token: token }),
    }).catch(() => {});

  for (const context of ['webgl2', 'webgl']) {
    let text = '';
    try {
      const gl = document.createElement('canvas').getContext(context);
      if (gl) {
        const info = gl.getExtension('WEBGL_debug_renderer_info');
        text = info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
        tell(context, true, String(text || ''));
        continue;
      }
    } catch {}
    tell(context, false, '');
  }
  (async () => {
    try {
      const adapter = await navigator.gpu?.requestAdapter();
      if (adapter) {
        tell('webgpu', true, String(adapter.info.description || ''));
        return;
      }
    } catch {}
    tell('webgpu', false, '');
  })();
})();
