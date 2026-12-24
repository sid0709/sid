import type { View } from '../lib/view.ts';

export function Intro({ v }: { v: View }) {
  return (
    <section className="intro">
      <div className="words">
        <h1>{v.title}</h1>
        <p className="about">{v.about}</p>
        <p className="flags">
          {v.publisher && <span className="vendor">{v.publisher}</span>}
          {v.warning && <span className="warning">{v.warning}</span>}
          {v.message && <span className="warning" role="alert">{v.message}</span>}
        </p>
      </div>
      <button type="button" className="button" aria-expanded={v.guideOn} onClick={v.toggleGuide}>{v.guideLabel}</button>
    </section>
  );
}

export function Guide({ v }: { v: View }) {
  if (!v.guideOn) return null;
  return (
    <section className="guide">
      <article><h2>{v.t.what}</h2><p>{v.guide.what}</p></article>
      <article><h2>{v.t.measured}</h2><p>{v.guide.measured}</p></article>
      <article className="example">
        <h2>{v.t.task}</h2><p>{v.guide.task}</p>
        <p className={v.exampleCls}>{v.exampleKind}</p>
      </article>
      <article className="answer">
        <h2>{v.t.answer}</h2><p>{v.guide.answer}</p>
        <p><a href={v.exampleSource} target="_blank" rel="noreferrer">{v.t.source}</a></p>
      </article>
    </section>
  );
}

export function Filters({ v }: { v: View }) {
  return (
    <div className="bar-row">
      <div className="filters">
        {v.hasVariants && (
          <div className="chips" role="group">
            {v.variants.map((variant) => (
              <button key={variant.key} type="button" className={variant.cls} aria-pressed={variant.on} onClick={variant.pick}>{variant.name}</button>
            ))}
          </div>
        )}
        {v.hasMakers && (
          <div className="chips small" role="group">
            {v.makers.map((maker) => (
              <button key={maker.key} type="button" className={maker.cls} aria-pressed={maker.on} onClick={maker.pick}>{maker.name}</button>
            ))}
          </div>
        )}
      </div>
      <div className="tools">
        <div className="segmented" role="group">
          <button type="button" className={v.tableCls} aria-pressed={v.tableOn} onClick={v.showTable}>{v.t.table}</button>
          <button type="button" className={v.cardsCls} aria-pressed={v.cardsOn} onClick={v.showCards}>{v.t.cards}</button>
        </div>
        {v.canMap && <button type="button" className="button" aria-pressed={v.mapOn} onClick={v.toggleMap}>{v.mapLabel}</button>}
      </div>
    </div>
  );
}
