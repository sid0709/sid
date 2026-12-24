'use client';

import { useCallback, useEffect, useRef, useState } from 'react';
import boards from '../generated/boards.json';
import type { Data } from '../lib/types.ts';
import { useEngine } from '../lib/useEngine.ts';
import { kept, start, viewModel, type Patch, type State } from '../lib/view.ts';
import { Header } from './Header.tsx';
import { Filters, Guide, Intro } from './Intro.tsx';
import { Footer, Sheet, Tray } from './Overlays.tsx';
import { Results } from './Results.tsx';
import { RunBar } from './RunBar.tsx';

const DATA = boards as unknown as Data;

export function Leaderboard() {
  const [state, setState] = useState<State>(() => start(DATA));
  const set: Patch = useCallback((patch) => setState((held) => ({ ...held, ...patch })), []);
  const engine = useEngine();
  const v = viewModel(DATA, state, set, engine.state?.runs);

  // What the browser kept, and the table named in the address, are read once the page is here.
  const restored = useRef(false);
  useEffect(() => {
    if (restored.current) return;
    restored.current = true;
    const named = window.location.hash.slice(1);
    set({ ...kept(), ...(DATA.boards.some((board) => board.id === named) && { board: named }) });
  }, [set]);

  // The address names the table in view, so that a reload stays on it.
  useEffect(() => {
    window.history.replaceState(null, '', `#${v.boardId}`);
  }, [v.boardId]);

  return (
    <div className={v.appCls}>
      <Header v={v} />
      <main>
        <Intro v={v} />
        <RunBar family={v.familyKey} lang={v.lang} engine={engine.state} offline={engine.offline} send={engine.send}
          onError={(message) => set({ message })} />
        <Guide v={v} />
        <Filters v={v} />
        <Results v={v} />
      </main>
      <Tray v={v} />
      <Sheet v={v} />
      <Footer v={v} />
    </div>
  );
}
