'use client';

import { useState } from 'react';
import type { EngineState, Lang, Suite } from '../lib/types.ts';
import type { Send } from '../lib/useEngine.ts';
import { needWords, RUN_WORDS } from '../lib/words.ts';
import { RunHistory } from './RunHistory.tsx';

const DRIVING = '~deepseek/deepseek-flash-latest';

type Form = { tasks?: string; parallel?: string; driving?: string; judge?: string };

function Command({ text, lang }: { text: string; lang: Lang }) {
  const [copied, setCopied] = useState(false);
  const words = RUN_WORDS[lang];
  return (
    <>
      <code>{text}</code>
      <button type="button" className="copy" onClick={() => navigator.clipboard.writeText(text).then(() => setCopied(true))}>
        {copied ? words.copied : words.copy}
      </button>
    </>
  );
}

// The Run form in the shape of the header's search: a field for each setting and the button at its end.
function Controls({ suite, engine, lang, send, form, change, onError }: {
  suite: Suite; engine: EngineState; lang: Lang; send: Send; form: Form; change: (patch: Form) => void;
  onError: (message: string) => void;
}) {
  const words = RUN_WORDS[lang];
  const first = !engine.runs.some((run) => run.suite === suite.id && run.summary.scored);
  // The first run of a benchmark is offered as a single task.
  const { tasks = first ? '1' : '5', parallel = '1', driving = DRIVING, judge = suite.model } = form;
  const running = engine.runs.some((run) => run.suite === suite.id && run.state === 'running');
  const fetching = suite.fetching === 'going';

  const run = async () => {
    // A run is paid for, so it starts only on a yes.
    if (!window.confirm(words.confirm(suite.name, tasks))) return;
    onError(await send('/api/run', { suite: suite.id, tasks, parallel, driving, judge }));
  };

  return (
    <>
      <div className="search run-bar">
        <label className="field short">
          <span>{words.tasks}</span>
          <input type="number" min={1} placeholder={words.all} value={tasks} onChange={(event) => change({ tasks: event.target.value })} />
        </label>
        <label className="field sorter short">
          <span>{words.parallel}</span>
          <input type="number" min={1} max={12} value={parallel} onChange={(event) => change({ parallel: event.target.value })} />
        </label>
        <label className="field sorter">
          <span>{words.driving}</span>
          <input type="text" value={driving} spellCheck={false} onChange={(event) => change({ driving: event.target.value })} />
        </label>
        {suite.model && (
          <label className="field sorter">
            <span>{words.judge}</span>
            <input type="text" value={judge} spellCheck={false} onChange={(event) => change({ judge: event.target.value })} />
          </label>
        )}
        <button type="button" className="button primary go" disabled={running || suite.needs.length > 0} onClick={run}>
          {running ? words.running : words.run(tasks)}
        </button>
      </div>

      <p className="run-about">
        <span>{words.judgedBy}: {suite.judge || judge}.</span>
        {suite.note[lang] && <span>{suite.note[lang]}</span>}
        <span>{words.kept(engine.out)}</span>
      </p>

      {suite.needs.length > 0 && (
        <ul className="needs">
          {suite.needs.map((need) => (
            <li key={need.id}>
              <span>{needWords(need, lang)}</span>
              {need.fix && <Command text={need.fix} lang={lang} />}
            </li>
          ))}
        </ul>
      )}

      {!suite.data && (
        <p className="fetch">
          <button type="button" className="button" disabled={fetching}
            onClick={async () => onError(await send('/api/data', { suite: suite.id }))}>
            {fetching ? words.fetching : words.fetch(suite.size)}
          </button>
          <a href={suite.source} target="_blank" rel="noreferrer">{suite.source}</a>
        </p>
      )}
      {suite.fetching && !fetching && <p className="warning" role="alert">{suite.fetching}</p>}
    </>
  );
}

export function RunBar({ family, lang, engine, offline, send, onError }: {
  family: string; lang: Lang; engine: EngineState | null; offline: boolean; send: Send; onError: (message: string) => void;
}) {
  const [forms, setForms] = useState<Record<string, Form>>({});
  // The makers' own tests are not a benchmark that can be run.
  if (family === 'In-house') return null;
  if (offline) return <section className="runner"><p className="warning">{RUN_WORDS[lang].offline}</p></section>;
  if (!engine) return null;

  const suite = engine.suites[family];
  if (!suite) {
    const why = engine.blocked[family]?.[lang];
    return why ? <section className="runner"><p className="warning">{why}</p></section> : null;
  }
  const change = (patch: Form) => setForms((held) => ({ ...held, [suite.id]: { ...held[suite.id], ...patch } }));
  return (
    <section className="runner" aria-label={suite.name}>
      <Controls suite={suite} engine={engine} lang={lang} send={send} form={forms[suite.id] ?? {}} change={change} onError={onError} />
      <RunHistory suite={suite} runs={engine.runs} lang={lang} send={send} onError={onError} />
    </section>
  );
}
