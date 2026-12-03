import { useEffect, useState } from 'react';
import type { BrowserController } from '../state/useBrowserState';
import type { FaviconKey } from '../state/types';
import { SID_LOGO_PATH, SfIcon, SiteFavicon } from './Icons';

type Colorway = 'solar' | 'lunar' | 'aurora' | 'nebula';

interface DialSite {
  title: string;
  host: string;
  url: string;
  favicon: FaviconKey;
}

const DEFAULT_DIAL_SITES: DialSite[] = [
  { title: 'GitHub', host: 'github.com', url: 'https://github.com/sid0709/sid-browser', favicon: 'github' },
  { title: 'Wikipedia', host: 'wikipedia.org', url: 'https://en.wikipedia.org/wiki/Sloth', favicon: 'wikipedia' },
  { title: 'YouTube', host: 'youtube.com', url: 'https://youtube.com/watch?v=sid2751lofi', favicon: 'youtube' },
  { title: 'Hacker News', host: 'news.ycombinator.com', url: 'https://news.ycombinator.com', favicon: 'hn' },
  { title: 'Figma', host: 'figma.com', url: 'https://figma.com/design/sid-lively-275/Browser-Chrome', favicon: 'figma' },
  { title: 'Linear', host: 'linear.app', url: 'https://linear.app/sid/issue/SID-266/lively-design-system', favicon: 'linear' },
  { title: 'MDN', host: 'developer.mozilla.org', url: 'https://developer.mozilla.org/en-US/docs/Web/CSS/box-shadow', favicon: 'mdn' },
];

export function StartPage({
  ctrl,
  tabId,
}: {
  ctrl: BrowserController;
  tabId: string;
}) {
  const isLight = !ctrl.palette.isDark;
  const [colorway, setColorway] = useState<Colorway>('lunar');
  const [showTime, setShowTime] = useState(true);
  const [showPill, setShowPill] = useState(true);
  const [showShortcuts, setShowShortcuts] = useState(true);
  const [customOpen, setCustomOpen] = useState(false);
  const [searchFocused, setSearchFocused] = useState(false);
  const [query, setQuery] = useState('');
  const [sites, setSites] = useState<DialSite[]>(DEFAULT_DIAL_SITES);
  const [now, setNow] = useState(() => new Date());
  const [spinKey, setSpinKey] = useState(0);

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 15_000);
    return () => window.clearInterval(id);
  }, []);

  const hours = now.getHours();
  const part = hours >= 5 && hours < 12 ? 'Good morning' : hours >= 12 && hours < 18 ? 'Good afternoon' : 'Good evening';
  const greeting = `${part}, ${ctrl.activeProfile.name}`;

  const timeParts = new Intl.DateTimeFormat(undefined, { hour: 'numeric', minute: '2-digit' }).formatToParts(now);
  let timeText = '';
  let ampm = '';
  for (const p of timeParts) {
    if (p.type === 'dayPeriod') ampm = p.value;
    else timeText += p.value;
  }
  const dateText = new Intl.DateTimeFormat(undefined, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
  })
    .format(now)
    .replace(/,\s*/, ' · ')
    .toUpperCase();

  const ink = isLight ? '#18203a' : '#eaf0ff';
  const ink2 = isLight ? '#4a566f' : '#b3bdd3';
  const ink3 = isLight ? '#6b7690' : '#98a3bc';
  const line = isLight ? 'rgba(24, 32, 58, 0.14)' : 'rgba(255, 255, 255, 0.13)';
  const glass = isLight ? 'rgba(255, 255, 255, 0.72)' : 'rgba(255, 255, 255, 0.055)';

  return (
    <div
      className="sid-start-root"
      data-light={String(isLight)}
      data-colorway={colorway}
      onClick={() => {
        if (customOpen) setCustomOpen(false);
      }}
    >
      {/* Masthead: Greeting top-left, Clock & Date top-right (matching start-page.webp!) */}
      <div
        style={{
          position: 'absolute',
          top: 'clamp(28px, 6vh, 64px)',
          left: 40,
          right: 40,
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'flex-start',
          gap: 24,
          pointerEvents: 'none',
          textShadow: isLight ? '0 1px 14px rgba(255,255,255,0.85)' : '0 2px 18px rgba(0,0,0,0.6)',
        }}
      >
        <p
          style={{
            margin: 0,
            fontSize: 'clamp(24px, 3.8vh, 38px)',
            fontWeight: 700,
            letterSpacing: '-0.025em',
            lineHeight: 1.12,
            color: ink,
            visibility: showPill ? 'visible' : 'hidden',
          }}
        >
          {greeting}
        </p>

        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'flex-end', gap: 6, flexShrink: 0 }}>
          {showTime && (
            <div style={{ display: 'flex', alignItems: 'baseline', gap: 8 }}>
              <span
                style={{
                  fontSize: 'clamp(28px, 4.2vh, 42px)',
                  fontWeight: 300,
                  letterSpacing: '-0.04em',
                  lineHeight: 1,
                  fontVariantNumeric: 'tabular-nums',
                  color: ink,
                }}
              >
                {timeText.trim()}
              </span>
              {ampm && (
                <span style={{ fontSize: 12.5, fontWeight: 500, letterSpacing: '0.16em', color: ink2 }}>
                  {ampm}
                </span>
              )}
            </div>
          )}
          {showPill && (
            <span style={{ fontSize: 12.5, fontWeight: 500, letterSpacing: '0.12em', color: ink2 }}>
              {dateText}
            </span>
          )}
        </div>
      </div>

      {/* Centered glowing Sid S-loop mark */}
      <div
        style={{
          position: 'relative',
          width: 'calc(var(--R) * 1.15 * 0.8256)',
          height: 'calc(var(--R) * 1.15)',
          margin: '42px 0 46px',
          flexShrink: 0,
        }}
      >
        {/* Soft focus light ring */}
        <div
          style={{
            position: 'absolute',
            left: '50%',
            top: '50%',
            width: 'calc(var(--R) * 2.2)',
            height: 'calc(var(--R) * 2.2)',
            transform: 'translate(-50%, -50%)',
            borderRadius: '50%',
            opacity: searchFocused ? 1 : 0,
            background: isLight
              ? 'radial-gradient(closest-side, hsl(var(--h) 90% 60% / 0.16) 0%, hsl(var(--h) 90% 60% / 0.07) 55%, transparent 100%)'
              : 'radial-gradient(closest-side, hsl(var(--h) 100% 70% / 0.2) 0%, hsl(var(--h) 100% 70% / 0.1) 55%, transparent 100%)',
            transition: 'opacity 500ms ease',
            pointerEvents: 'none',
          }}
        />
        <svg
          key={spinKey}
          className="sid-start-mark sid-start-spin"
          viewBox="0 0 82.56 100"
          style={{ width: '100%', height: '100%', display: 'block', overflow: 'visible' }}
        >
          <path d={SID_LOGO_PATH} />
        </svg>
      </div>

      {/* Search pill (60px high, max 680px) */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (query.trim()) {
            ctrl.navigateTab(tabId, query);
            setQuery('');
          }
        }}
        style={{
          position: 'relative',
          zIndex: 5,
          width: 'min(640px, calc(100% - 48px))',
          height: 56,
          display: 'flex',
          alignItems: 'center',
          gap: 14,
          padding: '0 20px',
          borderRadius: 999,
          background: searchFocused
            ? isLight
              ? 'rgba(255,255,255,0.96)'
              : 'rgba(255,255,255,0.075)'
            : glass,
          border: `1px solid ${searchFocused ? 'hsl(var(--h) 90% 68% / 0.55)' : line}`,
          boxShadow: searchFocused
            ? isLight
              ? '0 16px 50px rgba(40,56,100,0.18), 0 0 0 4px hsl(var(--h) 90% 55% / 0.14)'
              : '0 18px 60px rgba(0,0,0,0.5), 0 0 0 4px hsl(var(--h) 100% 75% / 0.10), 0 0 50px hsl(var(--h) 100% 65% / 0.20)'
            : isLight
              ? '0 14px 40px rgba(40,56,100,0.14), inset 0 1px 0 rgba(255,255,255,0.9)'
              : '0 18px 50px rgba(0,0,0,0.45), inset 0 1px 0 rgba(255,255,255,0.07)',
          transition: 'border-color 260ms, background 260ms, box-shadow 360ms',
        }}
      >
        <SfIcon name="magnifyingglass" size={18} color={ink2} />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onFocus={() => setSearchFocused(true)}
          onBlur={() => setSearchFocused(false)}
          placeholder="Search Google or enter an address"
          style={{
            flex: 1,
            minWidth: 0,
            background: 'none',
            border: 'none',
            outline: 'none',
            color: ink,
            fontSize: 16,
          }}
        />
      </form>

      {/* Speed Dial Orbs (matching start-page.webp!) */}
      {showShortcuts && (
        <div
          style={{
            marginTop: 38,
            display: 'flex',
            flexWrap: 'wrap',
            justifyContent: 'center',
            gap: '10px 6px',
            maxWidth: 820,
          }}
        >
          {sites.map((s) => (
            <button
              key={s.host}
              type="button"
              className="sid-start-tile-btn"
              onClick={() => ctrl.navigateTab(tabId, s.url)}
              style={{
                width: 96,
                padding: '10px 0 8px',
                borderRadius: 16,
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                gap: 9,
                transition: 'background 200ms, transform 280ms cubic-bezier(0.2, 0.9, 0.3, 1)',
              }}
            >
              <span className="sid-start-orb">
                <span style={{ position: 'relative', display: 'grid', placeItems: 'center' }}>
                  <SiteFavicon kind={s.favicon} size={26} isDark={!isLight} />
                </span>
              </span>
              <span
                style={{
                  fontSize: 13,
                  fontWeight: 500,
                  color: ink,
                  opacity: 0.86,
                  maxWidth: 88,
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                  whiteSpace: 'nowrap',
                }}
              >
                {s.title}
              </span>
            </button>
          ))}

          <button
            type="button"
            className="sid-start-tile-btn"
            onClick={() => {
              const name = window.prompt('Add shortcut site name (e.g. Notion)');
              if (!name?.trim()) return;
              setSites((prev) => [
                ...prev,
                {
                  title: name.trim(),
                  host: `${name.trim().toLowerCase().replace(/\s+/g, '')}.com`,
                  url: `https://${name.trim().toLowerCase().replace(/\s+/g, '')}.com`,
                  favicon: 'notion',
                },
              ]);
            }}
            style={{
              width: 96,
              padding: '10px 0 8px',
              borderRadius: 16,
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              gap: 9,
              transition: 'background 200ms, transform 280ms cubic-bezier(0.2, 0.9, 0.3, 1)',
            }}
          >
            <span className="sid-start-orb">
              <SfIcon name="plus" size={18} color={ink2} />
            </span>
            <span style={{ fontSize: 13, fontWeight: 500, color: ink, opacity: 0.86 }}>Add</span>
          </button>
        </div>
      )}

      {/* Bottom-right Customize circle button (38px) */}
      <button
        type="button"
        title="Customize the start page"
        onClick={(e) => {
          e.stopPropagation();
          setCustomOpen((v) => !v);
        }}
        style={{
          position: 'absolute',
          right: 16,
          bottom: 16,
          width: 38,
          height: 38,
          borderRadius: '50%',
          background: customOpen ? (isLight ? 'rgba(24,32,58,0.08)' : 'rgba(255,255,255,0.1)') : glass,
          border: `1px solid ${line}`,
          color: customOpen ? ink : ink2,
          display: 'grid',
          placeItems: 'center',
        }}
      >
        <SfIcon name="slider.horizontal.3" size={16} color={customOpen ? ink : ink2} />
      </button>

      {/* Customize Panel (296px) */}
      {customOpen && (
        <div
          className="sid-popover-enter"
          onClick={(e) => e.stopPropagation()}
          style={{
            position: 'absolute',
            right: 16,
            bottom: 64,
            zIndex: 30,
            width: 280,
            padding: 16,
            borderRadius: 20,
            background: isLight ? 'rgba(255,255,255,0.97)' : 'rgba(13,16,29,0.97)',
            border: `1px solid ${line}`,
            boxShadow: isLight ? '0 24px 60px rgba(40,56,100,0.2)' : '0 30px 80px rgba(0,0,0,0.6)',
            display: 'flex',
            flexDirection: 'column',
            gap: 10,
            color: ink,
          }}
        >
          <div style={{ fontSize: 15, fontWeight: 600 }}>Start Page</div>
          <StartToggle label="Time" checked={showTime} onChange={setShowTime} isLight={isLight} />
          <StartToggle label="Date and greeting" checked={showPill} onChange={setShowPill} isLight={isLight} />
          <StartToggle label="Shortcuts" checked={showShortcuts} onChange={setShowShortcuts} isLight={isLight} />
          <div style={{ height: 1, background: line }} />
          <div style={{ fontSize: 13, color: ink2 }}>Colorway</div>
          <div style={{ display: 'flex', gap: 10 }}>
            {(
              [
                { id: 'solar', bg: 'radial-gradient(circle at 38% 32%, #fff3d6, #ffb347 45%, #b4300f)' },
                { id: 'lunar', bg: 'radial-gradient(circle at 38% 32%, #eaf2ff, #7eb0ff 45%, #1c3f9e)' },
                { id: 'aurora', bg: 'radial-gradient(circle at 38% 32%, #e9fff3, #5ef0b0 45%, #0f7a63)' },
                { id: 'nebula', bg: 'radial-gradient(circle at 38% 32%, #fbefff, #c58bff 45%, #4a1f9e)' },
              ] as Array<{ id: Colorway; bg: string }>
            ).map((sw) => (
              <button
                key={sw.id}
                type="button"
                title={sw.id}
                onClick={() => setColorway(sw.id)}
                style={{
                  width: 32,
                  height: 32,
                  borderRadius: '50%',
                  background: sw.bg,
                  boxShadow:
                    colorway === sw.id
                      ? `0 0 0 2px ${isLight ? '#fff' : '#0d101d'}, 0 0 0 4px ${isLight ? '#18203a' : '#fff'}`
                      : 'inset 0 0 0 1px rgba(255,255,255,0.2)',
                }}
              />
            ))}
          </div>
          <div style={{ height: 1, background: line }} />
          <button
            type="button"
            onClick={() => {
              setCustomOpen(false);
              setSpinKey((k) => k + 1);
            }}
            style={{ textAlign: 'left', fontSize: 13, color: ink3 }}
          >
            Replay the opening
          </button>
        </div>
      )}
    </div>
  );
}

function StartToggle({
  label,
  checked,
  onChange,
  isLight,
}: {
  label: string;
  checked: boolean;
  onChange: (v: boolean) => void;
  isLight: boolean;
}) {
  return (
    <label style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 13.5, cursor: 'pointer' }}>
      <span>{label}</span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        style={{
          width: 38,
          height: 22,
          borderRadius: 999,
          padding: 3,
          background: checked ? 'hsl(var(--h) 90% 58%)' : isLight ? 'rgba(24,32,58,0.2)' : 'rgba(255,255,255,0.16)',
          display: 'inline-flex',
          alignItems: 'center',
        }}
      >
        <span
          style={{
            width: 16,
            height: 16,
            borderRadius: '50%',
            background: '#fff',
            transform: `translateX(${checked ? 16 : 0}px)`,
            transition: 'transform 220ms cubic-bezier(0.2, 0.9, 0.3, 1)',
          }}
        />
      </button>
    </label>
  );
}
