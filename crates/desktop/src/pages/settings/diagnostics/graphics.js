for (const [id, context] of [['webgl2', 'webgl2'], ['webgl', 'webgl']]) {
  let value = 'Unavailable';
  try {
    const gl = document.createElement('canvas').getContext(context);
    if (gl) {
      const info = gl.getExtension('WEBGL_debug_renderer_info');
      value = info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
    }
  } catch {}
  document.querySelector('#' + id).textContent = value;
}
(async () => {
  const entry = document.querySelector('#webgpu');
  try {
    const adapter = await navigator.gpu?.requestAdapter();
    entry.textContent = adapter ? adapter.info.description || 'Available' : 'Unavailable';
  } catch {
    entry.textContent = 'Unavailable';
  }
})();
