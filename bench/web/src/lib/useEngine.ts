'use client';

import { useCallback, useEffect, useState } from 'react';
import type { EngineState } from './types.ts';

export type Send = (path: string, body: object) => Promise<string>;

// How things stand at the engine, asked again every few seconds, and more often while something is going.
export function useEngine() {
  const [state, setState] = useState<EngineState | null>(null);
  const [offline, setOffline] = useState(false);

  const look = useCallback(async () => {
    try {
      const reply = await fetch('/api/state', { cache: 'no-store' });
      if (!reply.ok) throw new Error(String(reply.status));
      setState(await reply.json());
      setOffline(false);
    } catch {
      setOffline(true);
    }
  }, []);

  const busy = Boolean(state && (state.runs.some((run) => run.state === 'running')
    || Object.values(state.suites).some((suite) => suite.fetching === 'going')));

  useEffect(() => {
    look();
    const timer = setInterval(look, busy ? 2000 : 6000);
    return () => clearInterval(timer);
  }, [look, busy]);

  // What went wrong, in words, or nothing.
  const send: Send = useCallback(async (path, body) => {
    try {
      const reply = await fetch(path, {
        method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Sid-Bench': '1' }, body: JSON.stringify(body),
      });
      const said = await reply.json();
      await look();
      return said.error ?? '';
    } catch (error) {
      return String(error);
    }
  }, [look]);

  return { state, offline, send };
}
