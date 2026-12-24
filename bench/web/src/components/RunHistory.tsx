'use client';

import { useEffect, useState } from 'react';
import type { EngineRun, Lang, RunDetail, Suite } from '../lib/types.ts';
import type { Send } from '../lib/useEngine.ts';
import { RUN_WORDS } from '../lib/words.ts';

// One run's tasks and log, in the sheet the comparison opens in.
function RunSheet({ run, lang, onClose }: { run: EngineRun; lang: Lang; onClose: () => void }) {
  const [detail, setDetail] = useState<RunDetail | null>(null);
  const words = RUN_WORDS[lang];

  useEffect(() => {
    let open = true;
    fetch(`/api/runs/${encodeURIComponent(run.id)}`, { cache: 'no-store' })
      .then((reply) => (reply.ok ? reply.json() : null))
      .then((said) => open && said && setDetail(said))
      .catch(() => {});
    return () => { open = false; };
    // Asked again when another task of the run has ended.
  }, [run.id, run.progress.done, run.state]);

  return (
    <div className="scrim">
      <section className="sheet" role="dialog" aria-label={run.name}>
        <div className="line">
          <h2>{run.name}, {run.started.slice(0, 16).replace('T', ' ')}</h2>
          <button type="button" className="button" autoFocus onClick={onClose}>{words.close}</button>
        </div>
        {detail && detail.results.length === 0 && <p className="quiet">{words.waiting}</p>}
        {detail && detail.results.length > 0 && (
          <div className="scroll">
            <table className="t tasks" style={{ width: '100%' }}>
              <thead>
                <tr>
                  {[words.task, words.score, words.seconds, words.cost, words.steps, words.ended].map((name) => <th key={name} scope="col">{name}</th>)}
                </tr>
              </thead>
              <tbody>
                {detail.results.map((result) => (
                  <tr key={result.task_id}>
                    <th scope="row">{result.task_id}</th>
                    <td><b>{result.score === undefined ? '—' : Math.round(result.score * 1000) / 10}</b></td>
                    <td>{result.seconds === undefined ? '—' : Math.round(result.seconds)}</td>
                    <td>{result.cost === undefined ? '—' : `$${result.cost.toFixed(4)}`}</td>
                    <td>{result.steps ?? '—'}</td>
                    <td className="small">
                      {result.error ?? result.cut}
                      {result.corrected && <div>{words.wasCorrected}: {result.why?.[lang]}</div>}
                      {result.ignored && <div>{words.wasIgnored}: {result.why?.[lang]}</div>}
                      {result.rerun && <div>{words.wasRerun}: {result.rerun[lang]}</div>}
                      {result.adjusted && <div>{words.wasReworded}: {result.adjusted.map((why) => why[lang]).join(', ')}</div>}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        {detail && detail.log.length > 0 && (
          <details>
            <summary>{words.log}</summary>
            <pre className="log">{detail.log.join('\n')}</pre>
          </details>
        )}
      </section>
    </div>
  );
}

export function RunHistory({ suite, runs, lang, send, onError }: {
  suite: Suite; runs: EngineRun[]; lang: Lang; send: Send; onError: (message: string) => void;
}) {
  const [open, setOpen] = useState<string | null>(null);
  const words = RUN_WORDS[lang];
  const mine = runs.filter((run) => run.suite === suite.id).slice(0, 10);
  const shown = mine.find((run) => run.id === open);

  if (mine.length === 0) return <p className="quiet">{words.noRuns}</p>;
  return (
    <>
      <ul className="history">
        {mine.map((run) => {
          const { summary, progress } = run;
          const running = run.state === 'running';
          const resumable = run.state === 'stopped' || run.state === 'failed' || (run.state === 'done' && run.failed > 0);
          return (
            <li key={run.id}>
              <span className={`run-state ${run.state}`}>{words.states[run.state]}</span>
              <b className="value">{summary.score ?? '—'}</b>
              <span>{run.started.slice(0, 16).replace('T', ' ')}</span>
              {summary.tasks !== undefined && <span>{words.scored(summary.scored ?? 0, summary.tasks)}</span>}
              {run.failed > 0 && <span>{words.failures(run.failed)}</span>}
              {!!summary.corrected && <span>{words.corrected(summary.corrected)}</span>}
              {!!summary.ignored && <span>{words.ignored(summary.ignored)}</span>}
              {!!summary.rerun && <span>{words.rerun(summary.rerun)}</span>}
              {!!summary.adjusted && <span>{words.adjusted(summary.adjusted)}</span>}
              {summary.cost !== undefined && <span>${summary.cost.toFixed(2)}</span>}
              <span className="quiet">{run.settings.driving}</span>
              <span className="run-actions">
                <button type="button" className="button" onClick={() => setOpen(run.id)}>{words.details}</button>
                {running && (
                  <button type="button" className="button" onClick={async () => onError(await send('/api/stop', { run: run.id }))}>{words.stop}</button>
                )}
                {resumable && (
                  <button type="button" className="button" disabled={suite.needs.length > 0}
                    onClick={async () => onError(await send('/api/continue', { suite: run.suite, run: run.id }))}>
                    {words.resume}
                  </button>
                )}
              </span>
              {running && (
                <div className="progress">
                  <span className="track" role="progressbar" aria-valuenow={progress.done} aria-valuemin={0} aria-valuemax={progress.planned ?? undefined}>
                    <span style={{ width: `${progress.planned ? Math.max(4, (100 * progress.done) / progress.planned) : 4}%` }} />
                  </span>
                  <span>{words.progress(progress.done, progress.planned, progress.started - progress.done)}</span>
                </div>
              )}
              {run.problem && <span className="note">{run.problem}</span>}
            </li>
          );
        })}
      </ul>
      {shown && <RunSheet run={shown} lang={lang} onClose={() => setOpen(null)} />}
    </>
  );
}
