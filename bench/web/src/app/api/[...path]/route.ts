// Passes the page's requests on to the engine (`../leaderboard/engine.py`), which listens to this computer only.

import { allowed, engineAddress } from '../../../lib/guard.ts';

export const dynamic = 'force-dynamic';

const ENGINE = process.env.SID_ENGINE ?? 'http://127.0.0.1:8787';

async function forward(request: Request, context: { params: Promise<{ path: string[] }> }) {
  if (!allowed(request.method, request.headers)) {
    return Response.json({ error: 'This app answers this computer only.' }, { status: 403 });
  }
  const { path } = await context.params;
  const address = engineAddress(request.method, path);
  if (!address) return Response.json({ error: 'Nothing is here.' }, { status: 404 });
  const post = request.method === 'POST';
  try {
    const reply = await fetch(ENGINE + address, {
      method: request.method,
      cache: 'no-store',
      headers: post ? { 'Content-Type': 'application/json', 'X-Sid-Bench': '1' } : undefined,
      body: post ? await request.text() : undefined,
    });
    return new Response(await reply.text(), {
      status: reply.status, headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' },
    });
  } catch {
    return Response.json({ error: 'The engine is not running.' }, { status: 502 });
  }
}

export { forward as GET, forward as POST };
