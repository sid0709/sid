import type { KeyboardEvent } from 'react';
import type { View } from '../lib/view.ts';

export function Header({ v }: { v: View }) {
  const menuKey = (event: KeyboardEvent) => {
    if (event.key === 'Escape') v.closeMenu();
  };
  return (
    <>
      <header className="top">
        <div className="brand"><span className="mark" aria-hidden="true" /><span>sid bench</span></div>
        <div className="search">
          <label className="field">
            <span>{v.t.search}</span>
            <input type="search" value={v.query} onChange={(event) => v.onQuery(event.target.value)} placeholder={v.t.searchHint} />
          </label>
          <div className="field sorter">
            <span>{v.t.sortBy}</span>
            <button type="button" className="select" aria-haspopup="listbox" aria-expanded={v.menuOpen} onClick={v.toggleMenu} onKeyDown={menuKey}>
              <span>{v.sortLabel}</span>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
            </button>
            {v.menuOpen && (
              <>
                <button type="button" className="backdrop" aria-label={v.t.close} onClick={v.closeMenu} />
                <div className="menu">
                  {v.sorts.map((option) => (
                    <button key={option.key} type="button" className={option.cls} aria-pressed={option.on} onClick={option.pick} onKeyDown={menuKey}>
                      <span>{option.label}</span><span aria-hidden="true">{option.mark}</span>
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>
        <div className="actions">
          <div className="segmented" role="group" aria-label="Language">
            <button type="button" className={v.enCls} aria-pressed={v.enOn} onClick={v.english}>EN</button>
            <button type="button" className={v.koCls} aria-pressed={v.koOn} onClick={v.korean}>KO</button>
          </div>
          <label className="button file">
            {v.t.addRun}<input type="file" accept=".json" aria-label={v.t.addRun} onChange={v.addRun} />
          </label>
          <button type="button" className="button" onClick={v.toggleTheme}>{v.t.theme}</button>
        </div>
      </header>

      <nav className="families" aria-label="Benchmarks">
        {v.families.map((family) => (
          <button key={family.key} type="button" className={family.cls} aria-pressed={family.on} onClick={family.pick}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={family.icon} /></svg>
            <span>{family.name}</span>
          </button>
        ))}
      </nav>
    </>
  );
}
