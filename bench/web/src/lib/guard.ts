// Who may ask the app's API, and which of the engine's addresses it passes on.

// The app by this computer's own name: another site's name pointed here is turned away.
const LOCAL = /^(127\.0\.0\.1|localhost):\d{1,5}$/;

export function allowed(method: string, headers: Headers): boolean {
  const host = headers.get('host') ?? '';
  if (!LOCAL.test(host)) return false;
  if (method === 'GET') return true;
  // A header of the app's own, which another site cannot send without leave, keeps runs from being started by anything
  // else open in the browser.
  const origin = headers.get('origin');
  return headers.get('x-sid-bench') === '1' && (origin === null || origin === `http://${host}`);
}

export function engineAddress(method: string, path: string[]): string | null {
  const [first, second, ...more] = path;
  if (more.length > 0) return null;
  if (method === 'GET') {
    if (first === 'state' && second === undefined) return '/api/state';
    return first === 'runs' && /^[\w-]+$/.test(second ?? '') ? `/api/runs/${second}` : null;
  }
  return method === 'POST' && second === undefined && ['run', 'stop', 'continue', 'data'].includes(first) ? `/api/${first}` : null;
}
