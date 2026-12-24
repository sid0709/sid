// The runs the engine keeps, as rows of the tables they belong to.

import { sidRow } from './shared.ts';
import type { Board, EngineRun, Lang, Row } from './types.ts';

const OWN_JUDGE: Record<Lang, (judge: string) => string> = {
  en: (judge) => `Judged by ${judge} with this app's method, not the benchmark's.`,
  ko: (judge) => `벤치마크의 채점기가 아니라 이 앱의 방식으로 ${judge}가 채점했습니다.`,
};

// A run with no scored task has no row. One that did not score the whole set, or was judged by another method than the
// benchmark's, takes no rank.
export function storedRows(runs: EngineRun[], board: Board, lang: Lang): Row[] {
  return runs.filter((run) => run.board === board.id && run.summary.scored).map((run) => {
    const summed = { ...run.summary, name: run.id, when: String(run.started).slice(0, 10) };
    const row = sidRow(summed, board.tasks, `kept-${run.id}`);
    // The canvas names the set's size only on some tables; the run knows it for all.
    const all = Math.max(board.tasks ?? 0, run.summary.total ?? 0, run.summary.tasks ?? 0);
    if ((run.summary.scored ?? 0) < all) row.partial = [run.summary.scored ?? 0, all];
    if (!run.official) row.unranked = true;
    const note = [!run.official && OWN_JUDGE[lang](run.judge), run.note?.[lang] ?? run.note?.en].filter(Boolean).join(' ');
    if (note) row.note = note;
    return row;
  });
}
