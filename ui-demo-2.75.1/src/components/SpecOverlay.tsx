import type { BrowserController } from '../state/useBrowserState';

export function SpecOverlay({ ctrl }: { ctrl: BrowserController }) {
  const showsSidebar = ctrl.verticalLayout && !ctrl.sidebarHidden;
  const tagStyle: React.CSSProperties = {
    position: 'absolute',
    padding: '2px 6px',
    borderRadius: 5,
    background: 'rgba(61, 108, 245, 0.92)',
    color: '#FFFFFF',
    fontSize: 10.5,
    fontWeight: 700,
    fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
    letterSpacing: 0.2,
    boxShadow: '0 2px 8px rgba(0,0,0,0.35)',
    pointerEvents: 'none',
    whiteSpace: 'nowrap',
  };

  return (
    <div style={{ position: 'absolute', inset: 0, zIndex: 90, pointerEvents: 'none' }}>
      {showsSidebar ? (
        <>
          <div
            style={{
              position: 'absolute',
              top: 0,
              left: 0,
              width: ctrl.sidebarWidth,
              bottom: 0,
              borderRight: '1.5px dashed rgba(61,108,245,0.85)',
            }}
          />
          <span style={{ ...tagStyle, top: 62, left: 14 }}>
            Sidebar · {ctrl.sidebarWidth}px (200–360)
          </span>
          <span style={{ ...tagStyle, top: 14, left: ctrl.sidebarWidth + 14 }}>
            PageBar · 56px
          </span>
          <span style={{ ...tagStyle, top: 14, left: '50%', transform: 'translateX(-50%)' }}>
            Address Pill · 44px (max 560)
          </span>
        </>
      ) : (
        <>
          <div
            style={{
              position: 'absolute',
              top: 44,
              left: 0,
              right: ctrl.showAgent ? ctrl.agentWidth + 8 : 0,
              borderTop: '1px dashed rgba(61,108,245,0.75)',
            }}
          />
          <div
            style={{
              position: 'absolute',
              top: 100,
              left: 0,
              right: ctrl.showAgent ? ctrl.agentWidth + 8 : 0,
              borderTop: '1px dashed rgba(61,108,245,0.75)',
            }}
          />
          <span style={{ ...tagStyle, top: 12, left: 86 }}>
            TopBar · 44px · Tabs 34px · r12
          </span>
          <span style={{ ...tagStyle, top: 58, left: 16 }}>
            PageBar · 56px · Address 44px (max 640)
          </span>
          {ctrl.bookmarksBarVisibility !== 'alwaysHide' && (
            <span style={{ ...tagStyle, top: 108, left: 16 }}>
              BookmarksBar · 38px · Chips 28px
            </span>
          )}
        </>
      )}

      {ctrl.showAgent && (
        <span style={{ ...tagStyle, top: 16, right: 16 }}>
          Agent Card · {ctrl.agentWidth}px (280–640) · full H · r14
        </span>
      )}

      <span style={{ ...tagStyle, bottom: 16, left: showsSidebar ? ctrl.sidebarWidth + 16 : 16 }}>
        PageCard · r14 · 1px hairline · 8px gutter · flat
      </span>
    </div>
  );
}
