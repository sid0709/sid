import { useState } from 'react';
import { WORKSPACE_COLORS } from './theme/palette';
import { GUTTER, SIDEBAR_SIZING, WINDOW_CHROME } from './theme/tokens';
import { useBrowserState } from './state/useBrowserState';
import { TopBar } from './components/TopBar';
import { Sidebar } from './components/Sidebar';
import { PageBar } from './components/PageBar';
import { BookmarksBar } from './components/BookmarksBar';
import { PageCardContainer } from './components/PageCard';
import { AgentPanel } from './components/AgentPanel';
import { CommandBar } from './components/CommandBar';
import { WorkspaceEditorModal, WorkspaceHoldBanner } from './components/Popovers';
import { ProfilesWindowModal } from './components/ProfilesWindow';
import { ColumnResizeHandle } from './components/WindowControls';
import { SpecOverlay } from './components/SpecOverlay';
import { ResearchDock } from './components/ResearchDock';

export function App() {
  const ctrl = useBrowserState();
  const { palette } = ctrl;
  const [peeking, setPeeking] = useState(false);
  const [showSpecs, setShowSpecs] = useState(false);
  const [fullViewport, setFullViewport] = useState(false);

  const showsSidebar = ctrl.verticalLayout && !ctrl.sidebarHidden;
  const peekable = ctrl.verticalLayout && !showsSidebar;

  const wsWashHex = ctrl.hasWorkspaces ? WORKSPACE_COLORS[ctrl.activeWorkspace.color].hex : null;

  const handleWindowMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!peekable) {
      if (peeking) setPeeking(false);
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const x = e.clientX - rect.left;
    if (!peeking && x <= SIDEBAR_SIZING.peekEdgePx) {
      setPeeking(true);
    } else if (peeking && x > ctrl.sidebarWidth + SIDEBAR_SIZING.peekSlackPx) {
      setPeeking(false);
    }
  };

  return (
    <div
      style={{
        width: '100vw',
        height: '100vh',
        display: 'flex',
        flexDirection: 'column',
        background: '#0A0A0D',
        overflow: 'hidden',
      }}
    >
      {/* Collapsible UI Research Lab Bar outside the browser window */}
      <ResearchDock
        ctrl={ctrl}
        showSpecs={showSpecs}
        onToggleSpecs={() => setShowSpecs((v) => !v)}
        fullViewport={fullViewport}
        onToggleFullViewport={() => setFullViewport((v) => !v)}
      />

      {/* Stage framing the macOS Sid Browser 2.75.1 window */}
      <div
        style={{
          flex: 1,
          minHeight: 0,
          padding: fullViewport ? 0 : 12,
          display: 'flex',
          alignItems: 'stretch',
          justifyContent: 'center',
          background: fullViewport
            ? palette.canvasCss
            : 'radial-gradient(circle at 50% 0%, #1C1C24 0%, #0B0B0F 72%)',
        }}
      >
        {/* Authentic macOS Sid Browser 2.75.1 Window */}
        <div
          onMouseMove={handleWindowMouseMove}
          onMouseLeave={() => setPeeking(false)}
          style={{
            position: 'relative',
            flex: 1,
            width: '100%',
            height: '100%',
            maxWidth: fullViewport ? '100%' : 1640,
            borderRadius: fullViewport ? 0 : 14,
            overflow: 'hidden',
            background: palette.canvasCss,
            border: fullViewport
              ? 'none'
              : `1px solid ${palette.isDark ? 'rgba(255,255,255,0.12)' : 'rgba(0,0,0,0.18)'}`,
            boxShadow: fullViewport
              ? 'none'
              : '0 24px 72px rgba(0,0,0,0.58), 0 4px 16px rgba(0,0,0,0.35)',
            display: 'flex',
            color: palette.ink,
          }}
        >
          {/* Workspace canvas color wash overlay (4% light / 7% dark when >1 workspace, #197) */}
          {wsWashHex && (
            <div
              style={{
                position: 'absolute',
                inset: 0,
                background: wsWashHex,
                opacity: palette.workspaceWashOpacity,
                pointerEvents: 'none',
                zIndex: 0,
              }}
            />
          )}

          {/* Main Browser Shell Content (Vertical Sidebar Layout vs Horizontal Top Layout) */}
          <div style={{ position: 'relative', zIndex: 1, flex: 1, minWidth: 0, display: 'flex' }}>
            {ctrl.verticalLayout ? (
              /* ========== VERTICAL LAYOUT (Arc-style Sidebar + Page Column + Full-height Agent Card) ========== */
              <>
                {showsSidebar && (
                  <div style={{ position: 'relative', height: '100%', flexShrink: 0 }}>
                    <Sidebar ctrl={ctrl} />
                    <ColumnResizeHandle
                      widens={1}
                      min={SIDEBAR_SIZING.minWidth}
                      max={SIDEBAR_SIZING.maxWidth}
                      currentWidth={ctrl.sidebarWidth}
                      onChangeWidth={ctrl.setSidebarWidth}
                      style={{ right: -2 }}
                    />
                  </div>
                )}

                <div style={{ flex: 1, minWidth: 0, display: 'flex' }}>
                  <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
                    <PageBar
                      ctrl={ctrl}
                      showsWindowControls={!showsSidebar}
                      leadingInset={showsSidebar ? 4 : 0}
                      trailingInset={GUTTER}
                      addressMaxWidth={WINDOW_CHROME.addressMaxWidthSidebar}
                    />
                    <BookmarksBar
                      ctrl={ctrl}
                      paddingLeft={showsSidebar ? 4 : GUTTER}
                      paddingRight={GUTTER}
                    />
                    <PageCardContainer
                      ctrl={ctrl}
                      paddingLeft={showsSidebar ? 4 : GUTTER}
                      paddingRight={GUTTER}
                      paddingBottom={GUTTER}
                    />
                  </div>

                  {ctrl.showAgent && <AgentPanel ctrl={ctrl} />}
                </div>

                {/* Edge-peek floating sidebar when sidebar is hidden */}
                {peekable && peeking && (
                  <div style={{ position: 'absolute', top: 0, left: 0, bottom: 0, zIndex: 65 }}>
                    <Sidebar ctrl={ctrl} peeking />
                  </div>
                )}
              </>
            ) : (
              /* ========== HORIZONTAL LAYOUT (44px TopBar + 56px PageBar + Bookmarks + PageCard | Full-height Agent Card) ========== */
              <>
                <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column' }}>
                  <TopBar ctrl={ctrl} />
                  <PageBar
                    ctrl={ctrl}
                    showsWindowControls={false}
                    leadingInset={12}
                    trailingInset={14}
                    addressMaxWidth={WINDOW_CHROME.addressMaxWidthTop}
                    incognitoBadgeInTrailing
                  />
                  <BookmarksBar ctrl={ctrl} paddingLeft={GUTTER} paddingRight={GUTTER} />
                  <PageCardContainer
                    ctrl={ctrl}
                    paddingLeft={GUTTER}
                    paddingRight={GUTTER}
                    paddingBottom={GUTTER}
                  />
                </div>

                {ctrl.showAgent && <AgentPanel ctrl={ctrl} />}
              </>
            )}
          </div>

          {/* Overlays inside the Browser Window */}
          <CommandBar ctrl={ctrl} />
          <WorkspaceHoldBanner ctrl={ctrl} />
          {ctrl.editingWorkspace && <WorkspaceEditorModal ctrl={ctrl} draft={ctrl.editingWorkspace} />}
          {showSpecs && <SpecOverlay ctrl={ctrl} />}
        </div>
      </div>

      {/* Separate Profiles Window ("Who's using Sid?") — matching Screenshot 4 */}
      {ctrl.showProfilesWindow && <ProfilesWindowModal ctrl={ctrl} />}
    </div>
  );
}
