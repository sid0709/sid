import type { View } from '../lib/view.ts';

function Table({ v }: { v: View }) {
  const columns: [string, string][] = [
    ['#', '6%'], [v.t.model, '21%'], [v.t.harness, '19%'], [v.t.setting, '9%'], [v.metric, '10%'], [v.t.cost, '7%'],
    [v.t.minutes, '6%'], [v.t.date, '7%'], [v.t.details, '15%'],
  ];
  return (
    <div className="scroll">
      <table className="t" style={{ width: '100%' }}>
        <thead>
          <tr>{columns.map(([name, width], at) => <th key={at} scope="col" style={{ width }}>{name}</th>)}</tr>
        </thead>
        <tbody>
          {v.rows.map((r) => (
            <tr key={r.id} className={r.rowCls} onMouseEnter={r.enter}>
              <td>
                <span className="rankcell">
                  <b>{r.rankCell}</b>
                  <button type="button" className={r.pickCls} aria-pressed={r.picked} aria-label={r.pickLabel} onClick={r.toggle}>{r.pickMark}</button>
                </span>
              </td>
              <th scope="row">
                <button type="button" className="link" aria-label={r.label} onClick={r.open}>
                  <span className={r.dotCls} /><span className={r.modelCls}>{r.model}</span>
                </button>
                <span className="sub">{r.maker}</span>
                <span className="tags"><span className="tag self">{r.selfChip}</span><span className="tag other">{r.testChip}</span></span>
              </th>
              <td><span className={r.harnessCls}>{r.harness}</span><span className="sub">{r.org}</span></td>
              <td>{r.settingCell}</td>
              <td><b className="value">{r.scoreText}</b><span className={r.lowerCls}><span style={{ width: r.width }} /></span></td>
              <td>{r.costCell}</td>
              <td>{r.minutesCell}</td>
              <td>{r.dateCell}</td>
              <td className="small">{r.detail}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Cards({ v }: { v: View }) {
  return (
    <>
      <div className="grid">
        {v.cards.map((c) => (
          <article key={c.id} className={c.cls} onMouseEnter={c.enter}>
            <div className="frame">
              <button type="button" className={c.coverCls} aria-label={c.label} onClick={c.open}>
                <span className="badge">{c.badge}</span>
                <span className="rank">{c.rankText}</span>
                <span className="big">{c.scoreText}</span>
                <span className="unit">{c.unit}</span>
                <span className="meter"><span style={{ width: c.width }} /></span>
              </button>
              <button type="button" className={c.pickCls} aria-pressed={c.picked} aria-label={c.pickLabel} onClick={c.toggle}>{c.pickMark}</button>
            </div>
            <div className="body">
              <p className="pair"><span className="key">{v.t.model}</span><span className={c.dotCls} /><span className={c.modelCls}>{c.model}</span></p>
              <p className="pair"><span className="key">{v.t.harness}</span><span className={c.harnessCls}>{c.harness}</span></p>
              <span className="tags"><span className="tag self">{c.selfChip}</span><span className="tag other">{c.testChip}</span></span>
              <p className="quiet">{c.setting}</p>
              {c.hasPrice && <p className="price"><b>{c.cost}</b>{c.costTail}{c.time}</p>}
              <p className="note">{c.perfect}</p>
              <p className="note">{c.facts}</p>
              <p className="note">{c.note}</p>
            </div>
          </article>
        ))}
        {v.invite && (
          <article className="card">
            <label className="add">
              <strong>{v.t.invite}</strong>
              <span className="quiet">{v.t.inviteText}</span>
              <span className="button">{v.t.addRun}</span>
              <input type="file" accept=".json" aria-label={v.t.addRun} onChange={v.addRun} />
            </label>
          </article>
        )}
      </div>
      {v.hasMore && <div className="more"><button type="button" className="button primary" onClick={v.showMore}>{v.moreLabel}</button></div>}
    </>
  );
}

function CostMap({ v }: { v: View }) {
  return (
    <aside className="map" aria-label={v.t.mapTitle}>
      <h2>{v.t.mapTitle}</h2>
      <div className="plot">
        {v.gridlines.map((line) => <div key={line.label} className="gridline" style={{ top: line.top }}><span>{line.label}</span></div>)}
        {v.ticks.map((tick) => <span key={tick.label} className="tick" style={{ left: tick.left }}>{tick.label}</span>)}
        {v.points.map((point) => (
          <button key={point.id} type="button" className={point.cls} style={{ left: point.left, top: point.top }}
            aria-label={point.label} onMouseEnter={point.enter} onClick={point.open} />
        ))}
      </div>
      <p className="axis">{v.t.axis}</p>
      <p className="tip">{v.tip}</p>
    </aside>
  );
}

export function Results({ v }: { v: View }) {
  return (
    <div className={v.layoutCls}>
      <section className="results" aria-live="polite">
        {v.isTable && <Table v={v} />}
        {v.isCards && <Cards v={v} />}
        {v.empty && <p className="empty">{v.t.empty}</p>}
      </section>
      {v.showMap && <CostMap v={v} />}
    </div>
  );
}
