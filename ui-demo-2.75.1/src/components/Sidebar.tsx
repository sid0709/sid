import { useEffect, useRef, useState } from 'react';
import { WORKSPACE_COLORS, type Palette } from '../theme/palette';
import { GUTTER, MOTION, SIDEBAR_SIZING, WINDOW_CHROME } from '../theme/tokens';
import type { BrowserController } from '../state/useBrowserState';
import type { BrowserTab, TabGroup, TabRun } from '../state/types';
import { SfIcon, SidGlyph, WorkspaceGlyphIcon } from './Icons';
import {
  ChromeIconButton,
  IncognitoBadge,
  TabIcon,
  TrafficLights,
  WorkspaceGlyphBadge,
} from './WindowControls';
import { BrowserMenuPopover, TabContextMenuOverlay, TabHoverCard } from './Popovers';

export function Sidebar({
  ctrl,
  peeking = false,
}: {
  ctrl: BrowserController;
  peeking?: boolean;
}) {
  const { palette, pinnedTabs, sidebarUnpinnedRuns } = ctrl;
  const [footerMenu, setFooterMenu] = useState<'bookmarks' | 'history' | null>(null);
  const [wsHeaderMenuOpen, setWsHeaderMenuOpen] = useState(false);
  const [hoverCard, setHoverCard] = useState<{ tab: BrowserTab; x: number; y: number } | null>(null);
  const [contextMenu, setContextMenu] = useState<{ tab: BrowserTab; x: number; y: number } | null>(null);
  const hoverTimerRef = useRef<number | null>(null);

  const perRow = ctrl.sidebarWidth < SIDEBAR_SIZING.narrowThreeColThreshold ? 3 : 4;

  const isTodayRun = (run: TabRun): boolean => {
    switch (run.kind) {
      case 'tab':
        return run.tab.id === ctrl.activeTabId || run.tab.lastShownBucket === 'today';
      case 'split':
        return (
          run.left.id === ctrl.activeTabId ||
          run.right.id === ctrl.activeTabId ||
          run.left.lastShownBucket === 'today' ||
          run.right.lastShownBucket === 'today'
        );
      case 'group':
        return run.members.some((m) => m.id === ctrl.activeTabId || m.lastShownBucket === 'today');
      default: {
        const _never: never = run;
        return _never;
      }
    }
  };

  const todayRuns = sidebarUnpinnedRuns.filter(isTodayRun);
  const earlierRuns = sidebarUnpinnedRuns.filter((r) => !isTodayRun(r));

  const scheduleHoverCard = (tab: BrowserTab, rect: DOMRect, below = false) => {
    if (hoverTimerRef.current) window.clearTimeout(hoverTimerRef.current);
    hoverTimerRef.current = window.setTimeout(() => {
      setHoverCard({
        tab,
        x: below ? Math.min(rect.left, window.innerWidth - 270) : Math.min(rect.right + 10, window.innerWidth - 270),
        y: below ? rect.bottom + 8 : Math.min(rect.top, window.innerHeight - 160),
      });
    }, hoverCard ? 60 : 480);
  };

  const clearHoverCard = () => {
    if (hoverTimerRef.current) window.clearTimeout(hoverTimerRef.current);
    setHoverCard(null);
  };

  const ownCount = ctrl.ownTabsOfWorkspace(ctrl.activeWorkspaceId).length;

  return (
    <aside
      onMouseLeave={clearHoverCard}
      style={{
        width: ctrl.sidebarWidth,
        height: '100%',
        position: 'relative',
        display: 'flex',
        flexDirection: 'column',
        flexShrink: 0,
        background: peeking
          ? palette.isDark
            ? 'rgba(26, 26, 30, 0.96)'
            : 'rgba(247, 247, 247, 0.96)'
          : 'transparent',
        backdropFilter: peeking ? 'blur(18px)' : undefined,
        boxShadow: peeking
          ? palette.isDark
            ? '4px 0 36px rgba(0,0,0,0.52)'
            : '4px 0 30px rgba(0,0,0,0.16)'
          : 'none',
        borderRight: peeking ? `1px solid ${palette.hairline}` : 'none',
        zIndex: peeking ? 65 : 20,
      }}
    >
      {/* Top row overlaid at 56px: traffic lights + sidebar.left toggle + IncognitoBadge */}
      <div
        style={{
          height: WINDOW_CHROME.sidebarHeaderHeight,
          display: 'flex',
          alignItems: 'center',
          gap: 4,
          flexShrink: 0,
        }}
      >
        <TrafficLights
          headerHeight={WINDOW_CHROME.sidebarHeaderHeight}
          isFullScreen={ctrl.isFullScreen}
          onExitFullScreen={() => ctrl.setIsFullScreen(false)}
          onToggleFullScreen={() => ctrl.setIsFullScreen((v) => !v)}
          palette={palette}
        />
        <ChromeIconButton
          palette={palette}
          size={34}
          strong
          title={ctrl.sidebarHidden ? 'Show the sidebar (⌃⌘S)' : 'Hide the sidebar (⌃⌘S)'}
          onClick={() => ctrl.setSidebarHidden((v) => !v)}
        >
          <SfIcon name="sidebar.left" size={15} />
        </ChromeIconButton>
        {ctrl.isIncognito && <IncognitoBadge palette={palette} compact guest={ctrl.isGuest} />}
      </div>

      {/* Main sidebar body (padding: 0 8px 12px 12px, gap: 14px) */}
      <div
        style={{
          flex: 1,
          minHeight: 0,
          padding: `0 ${GUTTER}px 12px 12px`,
          display: 'flex',
          flexDirection: 'column',
          gap: 14,
        }}
      >
        {/* WorkspaceHeader (only when >1 workspaces, matching Workspaces.swift:1197) */}
        {ctrl.hasWorkspaces && (
          <div
            style={{
              height: 34,
              padding: '0 4px',
              display: 'flex',
              alignItems: 'center',
              gap: 10,
              position: 'relative',
              flexShrink: 0,
            }}
          >
            <WorkspaceGlyphBadge workspace={ctrl.activeWorkspace} size={26} />
            <span
              style={{
                fontSize: 15,
                fontWeight: 700,
                color: palette.ink,
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
              }}
            >
              {ctrl.activeWorkspace.name}
            </span>
            <span style={{ fontSize: 12, color: palette.inkSecondary, flexShrink: 0 }}>
              {ownCount === 1 ? '1 tab' : `${ownCount} tabs`}
            </span>
            <div style={{ flex: 1 }} />
            <ChromeIconButton
              palette={palette}
              size={28}
              title="Workspace options"
              onClick={() => setWsHeaderMenuOpen((v) => !v)}
            >
              <SfIcon name="ellipsis" size={13} />
            </ChromeIconButton>

            {wsHeaderMenuOpen && (
              <div
                onMouseLeave={() => setWsHeaderMenuOpen(false)}
                className="sid-popover-enter"
                style={{
                  position: 'absolute',
                  right: 0,
                  top: 36,
                  zIndex: 80,
                  width: 190,
                  padding: 6,
                  borderRadius: 12,
                  background: palette.raised,
                  border: `1px solid ${palette.outline}`,
                  boxShadow: palette.popoverShadow,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 2,
                }}
              >
                <SimpleMenuBtn
                  palette={palette}
                  label="Edit Workspace…"
                  onClick={() => {
                    ctrl.beginEditingWorkspace(ctrl.activeWorkspace);
                    setWsHeaderMenuOpen(false);
                  }}
                />
                <SimpleMenuBtn
                  palette={palette}
                  label="New Workspace…"
                  onClick={() => {
                    ctrl.beginNewWorkspace();
                    setWsHeaderMenuOpen(false);
                  }}
                />
                <div style={{ height: 1, background: palette.hairline, margin: '3px 6px' }} />
                <SimpleMenuBtn
                  palette={palette}
                  label="Delete Workspace"
                  danger
                  onClick={() => {
                    ctrl.deleteWorkspace(ctrl.activeWorkspaceId);
                    setWsHeaderMenuOpen(false);
                  }}
                />
              </div>
            )}
          </div>
        )}

        {/* Pinned Favorites Grid (3 or 4 cols, 44px tiles + dashed AddPinTile) */}
        <div
          style={{
            display: 'grid',
            gridTemplateColumns: `repeat(${perRow}, minmax(0, 1fr))`,
            gap: 8,
            flexShrink: 0,
          }}
        >
          {pinnedTabs.map((tab) => (
            <FavoriteTile
              key={tab.id}
              tab={tab}
              ctrl={ctrl}
              palette={palette}
              onHoverStart={(rect) => scheduleHoverCard(tab, rect, true)}
              onHoverEnd={clearHoverCard}
              onContextMenu={(e) => {
                e.preventDefault();
                clearHoverCard();
                setContextMenu({ tab, x: e.clientX, y: e.clientY });
              }}
            />
          ))}
          <AddPinTile ctrl={ctrl} palette={palette} />
        </div>

        {/* SidebarAgentRow (shown when agent is running, matching Sidebar.swift:199) */}
        {ctrl.agentStatus !== 'idle' && <SidebarAgentRow ctrl={ctrl} palette={palette} />}

        {/* Tab List: + New Tab, Today, Earlier */}
        <div className="no-scrollbar" style={{ flex: 1, minHeight: 0, overflowY: 'auto' }}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
            <SidebarNewTabRow ctrl={ctrl} palette={palette} />

            {todayRuns.length > 0 && (
              <div
                style={{
                  fontSize: 11.5,
                  fontWeight: 600,
                  color: palette.inkSecondary,
                  padding: '10px 10px 4px',
                }}
              >
                Today
              </div>
            )}
            {todayRuns.map((run) => (
              <SidebarRunItem
                key={run.id}
                run={run}
                ctrl={ctrl}
                palette={palette}
                onHoverStart={scheduleHoverCard}
                onHoverEnd={clearHoverCard}
                onContextMenu={(tab, e) => {
                  e.preventDefault();
                  clearHoverCard();
                  setContextMenu({ tab, x: e.clientX, y: e.clientY });
                }}
              />
            ))}

            {earlierRuns.length > 0 && (
              <div
                style={{
                  fontSize: 11.5,
                  fontWeight: 600,
                  color: palette.inkSecondary,
                  padding: '16px 10px 4px',
                }}
              >
                Earlier
              </div>
            )}
            {earlierRuns.map((run) => (
              <SidebarRunItem
                key={run.id}
                run={run}
                ctrl={ctrl}
                palette={palette}
                onHoverStart={scheduleHoverCard}
                onHoverEnd={clearHoverCard}
                onContextMenu={(tab, e) => {
                  e.preventDefault();
                  clearHoverCard();
                  setContextMenu({ tab, x: e.clientX, y: e.clientY });
                }}
              />
            ))}
          </div>
        </div>

        {/* Footer: Bookmarks | WorkspaceDots + '+' | History */}
        <div
          style={{
            paddingTop: 6,
            paddingLeft: 2,
            paddingRight: 2,
            display: 'flex',
            alignItems: 'center',
            gap: 2,
            flexShrink: 0,
            position: 'relative',
          }}
        >
          <div style={{ position: 'relative' }}>
            <ChromeIconButton
              palette={palette}
              size={32}
              active={footerMenu === 'bookmarks'}
              title="Bookmarks"
              onClick={() => setFooterMenu((m) => (m === 'bookmarks' ? null : 'bookmarks'))}
            >
              <SfIcon name="bookmark" size={14} />
            </ChromeIconButton>
            {footerMenu === 'bookmarks' && (
              <BrowserMenuPopover
                ctrl={ctrl}
                initialPage="bookmarks"
                align="left"
                side="top"
                caretOffset={10}
                onClose={() => setFooterMenu(null)}
              />
            )}
          </div>

          <div style={{ flex: 1 }} />

          {/* WorkspaceDots (#197) */}
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            {ctrl.workspaces.map((ws, idx) => (
              <WorkspaceDotButton
                key={ws.id}
                workspace={ws}
                number={idx + 1}
                active={ws.id === ctrl.activeWorkspaceId}
                working={ctrl.agentWorksInWorkspace(ws.id)}
                palette={palette}
                onClick={() => ctrl.showWorkspace(ws.id)}
                onDropTab={() => {
                  if (ctrl.draggedTabId) {
                    ctrl.moveTabToWorkspace(ctrl.draggedTabId, ws.id);
                    ctrl.setDraggedTabId(null);
                  }
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  ctrl.beginEditingWorkspace(ws);
                }}
              />
            ))}
            <ChromeIconButton
              palette={palette}
              size={30}
              title="New workspace"
              onClick={() => ctrl.beginNewWorkspace()}
            >
              <SfIcon name="plus" size={13} strokeWidth={2} />
            </ChromeIconButton>
          </div>

          <div style={{ flex: 1 }} />

          <div style={{ position: 'relative' }}>
            <ChromeIconButton
              palette={palette}
              size={32}
              active={footerMenu === 'history'}
              title="History (⌘Y)"
              onClick={() => setFooterMenu((m) => (m === 'history' ? null : 'history'))}
            >
              <SfIcon name="clock.arrow.circlepath" size={14} />
            </ChromeIconButton>
            {footerMenu === 'history' && (
              <BrowserMenuPopover
                ctrl={ctrl}
                initialPage="history"
                align="right"
                side="top"
                caretOffset={10}
                onClose={() => setFooterMenu(null)}
              />
            )}
          </div>
        </div>
      </div>

      {hoverCard && (
        <TabHoverCard
          tab={hoverCard.tab}
          palette={palette}
          isDriven={ctrl.agentDrivenTabId === hoverCard.tab.id && ctrl.agentStatus !== 'idle'}
          x={hoverCard.x}
          y={hoverCard.y}
        />
      )}

      {contextMenu && (
        <TabContextMenuOverlay
          ctrl={ctrl}
          tab={contextMenu.tab}
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
        />
      )}
    </aside>
  );
}

function SimpleMenuBtn({
  palette,
  label,
  danger,
  onClick,
}: {
  palette: Palette;
  label: string;
  danger?: boolean;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: 30,
        padding: '0 8px',
        borderRadius: 8,
        background: hover ? palette.hover : 'transparent',
        color: danger ? '#E5484D' : palette.ink,
        fontSize: 13,
        textAlign: 'left',
      }}
    >
      {label}
    </button>
  );
}

function FavoriteTile({
  tab,
  ctrl,
  palette,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  tab: BrowserTab;
  ctrl: BrowserController;
  palette: Palette;
  onHoverStart: (rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const isActive = ctrl.activeTabId === tab.id;
  const isDriven = ctrl.agentDrivenTabId === tab.id && ctrl.agentStatus !== 'idle';

  return (
    <button
      type="button"
      onClick={() => ctrl.selectTab(tab.id)}
      onContextMenu={onContextMenu}
      onMouseEnter={(e) => {
        setHover(true);
        onHoverStart(e.currentTarget.getBoundingClientRect());
      }}
      onMouseLeave={() => {
        setHover(false);
        onHoverEnd();
      }}
      style={{
        position: 'relative',
        height: SIDEBAR_SIZING.favoriteTileHeight,
        borderRadius: 12,
        background: hover ? palette.hover : palette.raised,
        boxShadow: palette.tabLift,
        border: isActive ? `2px solid ${palette.corona}` : '2px solid transparent',
        display: 'grid',
        placeItems: 'center',
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <TabIcon tab={tab} palette={palette} size={18} isDriven={isDriven} />
      {(tab.isAudible || tab.isMuted) && (
        <span
          onClick={(e) => {
            e.stopPropagation();
            ctrl.toggleMuteTab(tab.id);
          }}
          style={{
            position: 'absolute',
            right: 4,
            bottom: 4,
            width: 14,
            height: 14,
            borderRadius: '50%',
            background: palette.raised,
            color: tab.isMuted ? palette.inkTertiary : palette.inkSecondary,
            display: 'grid',
            placeItems: 'center',
          }}
        >
          <SfIcon name={tab.isMuted ? 'speaker.slash' : 'speaker.wave.2'} size={8} />
        </span>
      )}
    </button>
  );
}

function AddPinTile({ ctrl, palette }: { ctrl: BrowserController; palette: Palette }) {
  const [hover, setHover] = useState(false);
  const [targeted, setTargeted] = useState(false);

  return (
    <button
      type="button"
      title="Pin this tab"
      onClick={() => {
        if (!ctrl.activeTab.isPinned) ctrl.togglePinTab(ctrl.activeTab.id);
      }}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onDragOver={(e) => {
        if (!ctrl.draggedTabId) return;
        e.preventDefault();
        setTargeted(true);
      }}
      onDragLeave={() => setTargeted(false)}
      onDrop={(e) => {
        e.preventDefault();
        setTargeted(false);
        if (ctrl.draggedTabId) {
          const target = ctrl.tabs.find((t) => t.id === ctrl.draggedTabId);
          if (target && !target.isPinned) ctrl.togglePinTab(target.id);
          ctrl.setDraggedTabId(null);
        }
      }}
      style={{
        height: SIDEBAR_SIZING.favoriteTileHeight,
        borderRadius: 12,
        background: hover || targeted ? palette.hover : 'transparent',
        border: `1px dashed ${targeted ? palette.accent : palette.outline}`,
        color: targeted ? palette.accent : palette.inkTertiary,
        display: 'grid',
        placeItems: 'center',
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <SfIcon name="plus" size={15} strokeWidth={1.8} />
    </button>
  );
}

function SidebarAgentRow({ ctrl, palette }: { ctrl: BrowserController; palette: Palette }) {
  const [tick, setTick] = useState(0);
  useEffect(() => {
    const id = window.setInterval(() => setTick((t) => (t + 1) % 4), 500);
    return () => window.clearInterval(id);
  }, []);

  return (
    <button
      type="button"
      onClick={() => ctrl.setShowAgent(true)}
      title="Show the agent (⌘K)"
      style={{
        height: 84,
        padding: '0 16px',
        borderRadius: 14,
        background: palette.card,
        border: `1px solid ${palette.tint(0.45)}`,
        display: 'flex',
        alignItems: 'center',
        gap: 12,
        textAlign: 'left',
        flexShrink: 0,
      }}
    >
      <SidGlyph size={44} color={palette.corona} />
      <div style={{ flex: 1, minWidth: 0 }}>
        <div
          style={{
            fontSize: 13,
            fontWeight: 600,
            color: palette.ink,
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
          }}
        >
          {ctrl.agentGoal || 'Working'}
        </div>
        <div style={{ fontSize: 12, color: palette.inkSecondary, fontVariantNumeric: 'tabular-nums', marginTop: 2 }}>
          {ctrl.agentStatus === 'needs_ok' ? 'Needs your OK' : `Working · ${ctrl.agentElapsedSec} s`}
        </div>
      </div>
      <div style={{ display: 'flex', gap: 4 }}>
        {[0, 1, 2, 3].map((i) => (
          <span
            key={i}
            style={{
              width: 6,
              height: 6,
              borderRadius: '50%',
              background: ctrl.agentStatus === 'needs_ok' ? palette.amber : palette.corona,
              opacity: i === tick ? 1 : 0.35,
            }}
          />
        ))}
      </div>
    </button>
  );
}

function SidebarNewTabRow({ ctrl, palette }: { ctrl: BrowserController; palette: Palette }) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title="New tab (⌘T)"
      onClick={() => ctrl.openNewTab()}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: SIDEBAR_SIZING.rowHeight,
        paddingLeft: 10,
        borderRadius: 10,
        background: hover ? palette.hover : 'transparent',
        color: palette.inkSecondary,
        display: 'flex',
        alignItems: 'center',
        gap: 10,
        fontSize: 13,
        fontWeight: 500,
        transition: `background ${MOTION.hover}`,
      }}
    >
      <SfIcon name="plus" size={14} strokeWidth={2} />
      <span>New Tab</span>
    </button>
  );
}

function SidebarRunItem({
  run,
  ctrl,
  palette,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  run: TabRun;
  ctrl: BrowserController;
  palette: Palette;
  onHoverStart: (tab: BrowserTab, rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (tab: BrowserTab, e: React.MouseEvent) => void;
}) {
  switch (run.kind) {
    case 'tab':
      return (
        <SidebarTabRow
          tab={run.tab}
          ctrl={ctrl}
          palette={palette}
          onHoverStart={(rect) => onHoverStart(run.tab, rect)}
          onHoverEnd={onHoverEnd}
          onContextMenu={(e) => onContextMenu(run.tab, e)}
        />
      );
    case 'split':
      return (
        <SidebarSplitRow
          left={run.left}
          right={run.right}
          ctrl={ctrl}
          palette={palette}
          onContextMenu={onContextMenu}
        />
      );
    case 'group':
      return (
        <SidebarFolder
          group={run.group}
          members={run.members}
          ctrl={ctrl}
          palette={palette}
          onHoverStart={onHoverStart}
          onHoverEnd={onHoverEnd}
          onContextMenu={onContextMenu}
        />
      );
    default: {
      const _never: never = run;
      return _never;
    }
  }
}

function SidebarTabRow({
  tab,
  ctrl,
  palette,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  tab: BrowserTab;
  ctrl: BrowserController;
  palette: Palette;
  onHoverStart: (rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const isActive = ctrl.activeTabId === tab.id;
  const isDriven = ctrl.agentDrivenTabId === tab.id && ctrl.agentStatus !== 'idle';
  const showClose = hover || isActive;

  return (
    <div
      draggable
      onDragStart={(e) => {
        e.dataTransfer.setData('text/plain', tab.id);
        ctrl.setDraggedTabId(tab.id);
        onHoverEnd();
      }}
      onDragEnd={() => ctrl.setDraggedTabId(null)}
      onDragOver={(e) => {
        if (!ctrl.draggedTabId || ctrl.draggedTabId === tab.id) return;
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setDragOver(false);
        if (ctrl.draggedTabId && ctrl.draggedTabId !== tab.id) {
          ctrl.moveTabBefore(ctrl.draggedTabId, tab.id);
        }
        ctrl.setDraggedTabId(null);
      }}
      onClick={() => ctrl.selectTab(tab.id)}
      onContextMenu={onContextMenu}
      onMouseEnter={(e) => {
        setHover(true);
        onHoverStart(e.currentTarget.getBoundingClientRect());
      }}
      onMouseLeave={() => {
        setHover(false);
        onHoverEnd();
      }}
      style={{
        position: 'relative',
        height: SIDEBAR_SIZING.rowHeight,
        paddingLeft: 10,
        paddingRight: 4,
        borderRadius: 10,
        background: isActive ? palette.raised : hover ? palette.hover : 'transparent',
        boxShadow: isActive ? palette.tabLift : 'none',
        outline: dragOver ? `2px solid ${palette.accent}` : 'none',
        display: 'flex',
        alignItems: 'center',
        gap: 10,
        cursor: 'pointer',
        transition: `background ${MOTION.hover}, box-shadow ${MOTION.hover}`,
      }}
    >
      <TabIcon tab={tab} palette={palette} size={16} isDriven={isDriven} />
      <span
        style={{
          flex: 1,
          minWidth: 0,
          fontSize: 13,
          fontWeight: isActive ? 600 : 500,
          color: isActive ? palette.ink : `color-mix(in srgb, ${palette.ink} 80%, transparent)`,
          overflow: 'hidden',
          textOverflow: 'ellipsis',
          whiteSpace: 'nowrap',
        }}
      >
        {tab.title}
      </span>

      {(tab.isAudible || tab.isMuted) && (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            ctrl.toggleMuteTab(tab.id);
          }}
          style={{
            width: 18,
            height: 18,
            display: 'grid',
            placeItems: 'center',
            color: tab.isMuted ? palette.inkTertiary : palette.inkSecondary,
          }}
        >
          <SfIcon name={tab.isMuted ? 'speaker.slash' : 'speaker.wave.2'} size={11} />
        </button>
      )}

      <button
        type="button"
        title="Close tab (⌘W)"
        onClick={(e) => {
          e.stopPropagation();
          ctrl.closeTab(tab.id);
        }}
        style={{
          width: 20,
          height: 20,
          borderRadius: '50%',
          color: isActive ? palette.ink : palette.inkSecondary,
          display: 'grid',
          placeItems: 'center',
          opacity: showClose ? 1 : 0,
          pointerEvents: showClose ? 'auto' : 'none',
          transition: `opacity ${MOTION.hover}`,
        }}
      >
        <SfIcon name="xmark" size={9.5} strokeWidth={2.4} />
      </button>
    </div>
  );
}

function SidebarSplitRow({
  left,
  right,
  ctrl,
  palette,
  onContextMenu,
}: {
  left: BrowserTab;
  right: BrowserTab;
  ctrl: BrowserController;
  palette: Palette;
  onContextMenu: (tab: BrowserTab, e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const isActive = ctrl.activeTabId === left.id || ctrl.activeTabId === right.id;

  const half = (tab: BrowserTab) => {
    const activeHalf = ctrl.activeTabId === tab.id;
    return (
      <div
        onClick={() => ctrl.selectTab(tab.id)}
        onContextMenu={(e) => onContextMenu(tab, e)}
        style={{
          flex: 1,
          minWidth: 0,
          height: '100%',
          padding: '0 8px',
          display: 'flex',
          alignItems: 'center',
          gap: 7,
          cursor: 'pointer',
        }}
      >
        <TabIcon tab={tab} palette={palette} size={14} />
        <span
          style={{
            fontSize: 13,
            fontWeight: activeHalf ? 600 : 500,
            color: activeHalf ? palette.ink : `color-mix(in srgb, ${palette.ink} 80%, transparent)`,
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: 'nowrap',
          }}
        >
          {tab.title}
        </span>
      </div>
    );
  };

  return (
    <div
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: 34,
        borderRadius: 10,
        background: isActive ? palette.raised : hover ? palette.hover : 'transparent',
        boxShadow: isActive ? palette.tabLift : 'none',
        display: 'flex',
        alignItems: 'center',
        transition: `background ${MOTION.hover}`,
      }}
    >
      {half(left)}
      <span style={{ width: 1, height: 18, background: palette.outline, flexShrink: 0 }} />
      {half(right)}
    </div>
  );
}

function SidebarFolder({
  group,
  members,
  ctrl,
  palette,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  group: TabGroup;
  members: BrowserTab[];
  ctrl: BrowserController;
  palette: Palette;
  onHoverStart: (tab: BrowserTab, rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (tab: BrowserTab, e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const [nameDraft, setNameDraft] = useState(group.name);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
      <div
        onMouseEnter={() => setHover(true)}
        onMouseLeave={() => setHover(false)}
        onClick={() => {
          if (!renaming) ctrl.toggleGroupCollapse(group.id);
        }}
        onDoubleClick={() => {
          setNameDraft(group.name);
          setRenaming(true);
        }}
        style={{
          height: 34,
          paddingLeft: 10,
          paddingRight: 10,
          borderRadius: 10,
          background: hover ? palette.hover : 'transparent',
          display: 'flex',
          alignItems: 'center',
          gap: 8,
          cursor: 'pointer',
          transition: `background ${MOTION.hover}`,
        }}
      >
        <span
          style={{
            width: 10,
            display: 'inline-flex',
            justifyContent: 'center',
            transform: group.collapsed ? 'rotate(0deg)' : 'rotate(90deg)',
            transition: `transform ${MOTION.hover}`,
          }}
        >
          <SfIcon name="chevron.right" size={9} color={palette.inkTertiary} strokeWidth={2.5} />
        </span>
        <span
          style={{
            width: 8,
            height: 8,
            borderRadius: '50%',
            background: group.color,
            flexShrink: 0,
          }}
        />
        {renaming ? (
          <input
            autoFocus
            value={nameDraft}
            onChange={(e) => setNameDraft(e.target.value)}
            onClick={(e) => e.stopPropagation()}
            onBlur={() => {
              ctrl.renameGroup(group.id, nameDraft);
              setRenaming(false);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                ctrl.renameGroup(group.id, nameDraft);
                setRenaming(false);
              }
              if (e.key === 'Escape') setRenaming(false);
            }}
            style={{
              flex: 1,
              minWidth: 0,
              background: 'transparent',
              border: 'none',
              outline: 'none',
              fontSize: 13,
              fontWeight: 600,
              color: palette.ink,
            }}
          />
        ) : (
          <span style={{ flex: 1, fontSize: 13, fontWeight: 600, color: palette.ink, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {group.name}
          </span>
        )}
        <span style={{ fontSize: 11, color: palette.inkTertiary }}>{members.length}</span>
      </div>

      {!group.collapsed && (
        <div
          style={{
            marginLeft: 23,
            paddingLeft: 6,
            borderLeft: `1px solid ${palette.outline}`,
            display: 'flex',
            flexDirection: 'column',
            gap: 2,
          }}
        >
          {members.map((m) => (
            <SidebarTabRow
              key={m.id}
              tab={m}
              ctrl={ctrl}
              palette={palette}
              onHoverStart={(rect) => onHoverStart(m, rect)}
              onHoverEnd={onHoverEnd}
              onContextMenu={(e) => onContextMenu(m, e)}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function WorkspaceDotButton({
  workspace,
  number,
  active,
  working,
  palette,
  onClick,
  onDropTab,
  onContextMenu,
}: {
  workspace: BrowserController['activeWorkspace'];
  number: number;
  active: boolean;
  working: boolean;
  palette: Palette;
  onClick: () => void;
  onDropTab: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const [targeted, setTargeted] = useState(false);
  const tint = WORKSPACE_COLORS[workspace.color].hex;

  return (
    <button
      type="button"
      title={`${workspace.name} (⌃${number})`}
      onClick={onClick}
      onContextMenu={onContextMenu}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      onDragOver={(e) => {
        e.preventDefault();
        setTargeted(true);
      }}
      onDragLeave={() => setTargeted(false)}
      onDrop={(e) => {
        e.preventDefault();
        setTargeted(false);
        onDropTab();
      }}
      style={{
        position: 'relative',
        width: 30,
        height: 30,
        borderRadius: '50%',
        background: active ? tint : targeted ? `${tint}20` : hover ? palette.hover : 'transparent',
        border: targeted ? `2px dashed ${tint}` : 'none',
        color: active ? '#FFFFFF' : targeted ? tint : palette.inkSecondary,
        display: 'grid',
        placeItems: 'center',
        transition: `background ${MOTION.hover}, color ${MOTION.hover}`,
      }}
    >
      <WorkspaceGlyphIcon
        name={workspace.glyph}
        size={13}
        color={active ? '#FFFFFF' : targeted ? tint : palette.inkSecondary}
      />
      {working && (
        <span
          style={{
            position: 'absolute',
            top: -1,
            right: -1,
            width: 9,
            height: 9,
            borderRadius: '50%',
            background: palette.accent,
            border: `2px solid ${palette.canvasStops[0]}`,
          }}
        />
      )}
    </button>
  );
}
