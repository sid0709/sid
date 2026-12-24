import type { View } from '../lib/view.ts';

export function Tray({ v }: { v: View }) {
  if (!v.hasTray) return null;
  return (
    <div className="tray">
      <span>{v.trayLabel}</span>
      <button type="button" className="button" onClick={v.clearPicked}>{v.t.clear}</button>
      <button type="button" className="button primary" onClick={v.compare}>{v.t.compare}</button>
    </div>
  );
}

export function Sheet({ v }: { v: View }) {
  if (!v.sheet) return null;
  return (
    <div className="scrim">
      <section className={v.sheetCls} role="dialog" aria-label={v.sheetTitle}>
        <div className="line">
          <h2>{v.sheetTitle}</h2>
          <button type="button" className="button" onClick={v.close}>{v.t.close}</button>
        </div>
        <div className="columns">
          {v.sheetCards.map((s) => (
            <div key={s.id} className="column">
              <div className={s.coverCls}>
                <span className="badge">{s.badge}</span>
                <span className="rank">{s.rankText}</span>
                <span className="big">{s.scoreText}</span>
                <span className="unit">{s.unit}</span>
                <span className="meter"><span style={{ width: s.width }} /></span>
              </div>
              <p className="pair"><span className="key">{v.t.model}</span><span className={s.dotCls} /><span className={s.modelCls}>{s.model}</span></p>
              <p className="pair"><span className="key">{v.t.harness}</span><span className={s.harnessCls}>{s.harness}</span></p>
              <span className="tags"><span className="tag self">{s.selfChip}</span><span className="tag other">{s.testChip}</span></span>
              <p className="quiet">{s.setting}</p>
              <p className="quiet">{s.org}</p>
              <p className="quiet">{s.when}</p>
              <p className="price"><b>{s.cost}</b>{s.costTail}{s.time}</p>
              <p>{s.perfect}</p>
              <p>{s.facts}</p>
              <p className="note">{s.note}</p>
            </div>
          ))}
        </div>
        <div className="line">
          <a href={(v.sheetCards.length === 1 && v.sheetCards[0].source) || v.source} target="_blank" rel="noreferrer">{v.t.openSource}</a>
          {v.canRemove && <button type="button" className="button" onClick={v.removeRun}>{v.t.remove}</button>}
        </div>
      </section>
    </div>
  );
}

export function Footer({ v }: { v: View }) {
  return (
    <footer>
      {v.t.footChecked}: {v.checked}. {v.t.footSource}: <a href={v.source} target="_blank" rel="noreferrer">{v.source}</a>. {v.t.footCare}
    </footer>
  );
}
