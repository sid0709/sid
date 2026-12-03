import { THEME_PRESETS, swatchGradient } from '../theme/palette';
import type { BrowserController } from '../state/useBrowserState';
import type { BookmarksBarVisibility } from '../state/types';

export function ResearchDock({
  ctrl,
  showSpecs,
  onToggleSpecs,
  fullViewport,
  onToggleFullViewport,
}: {
  ctrl: BrowserController;
  showSpecs: boolean;
  onToggleSpecs: () => void;
  fullViewport: boolean;
  onToggleFullViewport: () => void;
}) {
  const pill = (active: boolean): React.CSSProperties => ({
    height: 24,
    padding: '0 7px',
    borderRadius: 6,
    background: active ? '#3D6CF5' : 'rgba(255,255,255,0.07)',
    color: active ? '#FFFFFF' : '#D4D4D8',
    fontSize: 11,
    fontWeight: active ? 600 : 500,
    display: 'inline-flex',
    alignItems: 'center',
    gap: 4,
    whiteSpace: 'nowrap',
    flexShrink: 0,
  });

  const sep = <span style={{ width: 1, height: 18, background: 'rgba(255,255,255,0.12)', flexShrink: 0 }} />;

  if (fullViewport) {
    return (
      <button
        type="button"
        onClick={onToggleFullViewport}
        title="Show UI Research Controls"
        style={{
          position: 'fixed',
          bottom: 14,
          right: 14,
          zIndex: 150,
          height: 30,
          padding: '0 12px',
          borderRadius: 999,
          background: 'rgba(22, 22, 26, 0.88)',
          border: '1px solid rgba(255,255,255,0.16)',
          color: '#F4F4F5',
          fontSize: 11.5,
          fontWeight: 600,
          boxShadow: '0 6px 20px rgba(0,0,0,0.4)',
          backdropFilter: 'blur(12px)',
        }}
      >
        v2.75.1 Lab Controls
      </button>
    );
  }

  return (
    <div
      className="no-scrollbar"
      style={{
        height: 40,
        padding: '0 10px',
        background: '#111114',
        borderBottom: '1px solid rgba(255,255,255,0.09)',
        display: 'flex',
        alignItems: 'center',
        gap: 6,
        overflowX: 'auto',
        flexShrink: 0,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginRight: 4, flexShrink: 0 }}>
        <span
          style={{
            padding: '2px 7px',
            borderRadius: 6,
            background: 'rgba(61,108,245,0.2)',
            color: '#8FAAFF',
            fontSize: 11,
            fontWeight: 700,
          }}
        >
          Sid 2.75.1
        </span>
        <span style={{ fontSize: 11.5, color: '#8E8E96', fontFamily: 'ui-monospace, monospace' }}>4b87bf30</span>
      </div>

      {sep}

      {/* Layout Modes */}
      <button type="button" style={pill(ctrl.verticalLayout && !ctrl.sidebarHidden)} onClick={() => { ctrl.setVerticalLayout(true); ctrl.setSidebarHidden(false); }}>
        Vertical (Sidebar)
      </button>
      <button type="button" style={pill(!ctrl.verticalLayout)} onClick={() => ctrl.setVerticalLayout(false)}>
        Horizontal (Top)
      </button>
      {ctrl.verticalLayout && (
        <button type="button" style={pill(ctrl.sidebarHidden)} onClick={() => ctrl.setSidebarHidden((v) => !v)}>
          {ctrl.sidebarHidden ? 'Peek Mode (Hover Left Edge)' : 'Hide Sidebar'}
        </button>
      )}

      {sep}

      {/* Window Features */}
      <button type="button" style={pill(Boolean(ctrl.shownSplit))} onClick={() => ctrl.toggleSplit()}>
        Split View
      </button>
      <button type="button" style={pill(ctrl.showAgent)} onClick={() => ctrl.setShowAgent((v) => !v)}>
        Agent Window
      </button>
      <button
        type="button"
        style={pill(ctrl.hasWorkspaces)}
        onClick={() => ctrl.toggleSingleVsMultiWorkspace()}
      >
        Workspaces ({ctrl.workspaces.length})
      </button>
      <button
        type="button"
        style={pill(ctrl.bookmarksBarVisibility === 'alwaysShow')}
        onClick={() => {
          const order: BookmarksBarVisibility[] = ['alwaysShow', 'onlyOnStartPage', 'alwaysHide'];
          const next = order[(order.indexOf(ctrl.bookmarksBarVisibility) + 1) % order.length];
          ctrl.setBookmarksBarVisibility(next);
        }}
      >
        Bookmarks: {ctrl.bookmarksBarVisibility === 'alwaysShow' ? 'Always' : ctrl.bookmarksBarVisibility === 'onlyOnStartPage' ? 'Start' : 'Hide'}
      </button>
      <button type="button" style={pill(ctrl.showProfilesWindow)} onClick={() => ctrl.setShowProfilesWindow(true)}>
        Profiles Window
      </button>
      <button type="button" style={pill(ctrl.commandBarMode !== null)} onClick={() => ctrl.setCommandBarMode('newTab')}>
        ⌘T Bar
      </button>

      {sep}

      {/* Agent Chrome States (tests AskCapsule + TabIcon corona + SidebarAgentRow + WorkspaceHoldBanner) */}
      <span style={{ fontSize: 11, color: '#8E8E96', flexShrink: 0 }}>Agent:</span>
      {(
        [
          { id: 'empty', label: 'Idle' },
          { id: 'working', label: 'Working' },
          { id: 'needs_ok', label: 'Needs OK' },
        ] as const
      ).map((st) => {
        const active =
          (st.id === 'empty' && ctrl.agentStatus === 'idle') ||
          (st.id === 'working' && ctrl.agentStatus === 'working') ||
          (st.id === 'needs_ok' && ctrl.agentStatus === 'needs_ok');
        return (
          <button key={st.id} type="button" style={pill(active)} onClick={() => ctrl.setAgentDemoScenario(st.id)}>
            {st.label}
          </button>
        );
      })}

      {sep}

      {/* Appearance & Theme Presets */}
      <button
        type="button"
        style={pill(!ctrl.isIncognito && ctrl.isDark)}
        onClick={() => ctrl.setAppearance('dark')}
      >
        Dark
      </button>
      <button
        type="button"
        style={pill(!ctrl.isIncognito && !ctrl.isDark)}
        onClick={() => ctrl.setAppearance('light')}
      >
        Light
      </button>
      <button
        type="button"
        style={pill(ctrl.isIncognito)}
        onClick={() => {
          ctrl.setIsGuest(false);
          ctrl.setIsIncognito((v) => !v);
        }}
      >
        Incognito
      </button>

      <div style={{ display: 'inline-flex', alignItems: 'center', gap: 5, marginLeft: 2, flexShrink: 0 }}>
        {THEME_PRESETS.map((p) => {
          const active =
            !ctrl.isIncognito &&
            p.settings.flat === ctrl.themeSettings.flat &&
            p.settings.colors[0]?.hue === ctrl.themeSettings.colors[0]?.hue;
          return (
            <button
              key={p.id}
              type="button"
              title={`Theme: ${p.name}`}
              onClick={() => ctrl.applyPreset(p.id)}
              style={{
                width: 18,
                height: 18,
                borderRadius: '50%',
                background: swatchGradient(p.settings),
                boxShadow: active ? '0 0 0 2px #111114, 0 0 0 3.5px #8FAAFF' : 'inset 0 0 0 1px rgba(255,255,255,0.22)',
              }}
            />
          );
        })}
      </div>

      {sep}

      <button type="button" style={pill(showSpecs)} onClick={onToggleSpecs}>
        Specs HUD
      </button>
      <button type="button" style={pill(false)} onClick={onToggleFullViewport}>
        Pure Window
      </button>
    </div>
  );
}
