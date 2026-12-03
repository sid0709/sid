import { useEffect, useRef, useState } from 'react';
import { WORKSPACE_COLORS, readableTextOnHex, type Palette } from '../theme/palette';
import { MOTION, TAB_SIZING, WINDOW_CHROME } from '../theme/tokens';
import type { BrowserController } from '../state/useBrowserState';
import type { BrowserTab, TabGroup, TabRun } from '../state/types';
import { SfIcon } from './Icons';
import {
  ChromeIconButton,
  TabIcon,
  TrafficLights,
  WorkspaceGlyphBadge,
} from './WindowControls';
import { TabContextMenuOverlay, TabHoverCard, WorkspaceListPopover } from './Popovers';

export function TopBar({ ctrl }: { ctrl: BrowserController }) {
  const { palette, stripRuns } = ctrl;
  const [wsOpen, setWsOpen] = useState(false);
  const [wsHover, setWsHover] = useState(false);
  const [hoverCard, setHoverCard] = useState<{ tab: BrowserTab; x: number; y: number } | null>(null);
  const [contextMenu, setContextMenu] = useState<{ tab: BrowserTab; x: number; y: number } | null>(null);
  const stripRef = useRef<HTMLDivElement | null>(null);
  const [stripAvailWidth, setStripAvailWidth] = useState(800);
  const [heldTabWidth, setHeldTabWidth] = useState<number | null>(null);
  const hoverTimerRef = useRef<number | null>(null);

  useEffect(() => {
    const el = stripRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        setStripAvailWidth(entry.contentRect.width);
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Compute Chrome-style TabSizing widths (exact match to TabStrip.swift fitting())
  const { tabWidth, overflows } = computeTabSizing(
    stripRuns,
    ctrl.activeTabId,
    stripAvailWidth,
    heldTabWidth,
  );

  // Index of last pinned run (for 1px × 18px divider after pinned tabs)
  let lastPinnedIdx = -1;
  stripRuns.forEach((run, i) => {
    if (run.kind === 'tab' && run.tab.isPinned) lastPinnedIdx = i;
  });
  const dividerAfter = lastPinnedIdx >= 0 && lastPinnedIdx < stripRuns.length - 1 ? lastPinnedIdx : -1;

  const separates = (run: TabRun, next: TabRun | undefined): boolean => {
    if (run.kind !== 'tab' || !next || next.kind !== 'tab') return false;
    return (
      !run.tab.isPinned &&
      !next.tab.isPinned &&
      run.tab.id !== ctrl.activeTabId &&
      next.tab.id !== ctrl.activeTabId
    );
  };

  const scheduleHoverCard = (tab: BrowserTab, rect: DOMRect) => {
    if (hoverTimerRef.current) window.clearTimeout(hoverTimerRef.current);
    hoverTimerRef.current = window.setTimeout(() => {
      setHoverCard({
        tab,
        x: Math.min(Math.max(rect.left, 8), window.innerWidth - 270),
        y: rect.bottom + 8,
      });
    }, hoverCard ? 60 : 480);
  };

  const clearHoverCard = () => {
    if (hoverTimerRef.current) window.clearTimeout(hoverTimerRef.current);
    setHoverCard(null);
  };

  const wsColor = WORKSPACE_COLORS[ctrl.activeWorkspace.color].hex;

  return (
    <div
      style={{
        height: WINDOW_CHROME.topHeaderHeight,
        paddingRight: 14,
        display: 'flex',
        alignItems: 'center',
        gap: 14,
        flexShrink: 0,
        position: 'relative',
        zIndex: 30,
      }}
    >
      <TrafficLights
        headerHeight={WINDOW_CHROME.topHeaderHeight}
        isFullScreen={ctrl.isFullScreen}
        onExitFullScreen={() => ctrl.setIsFullScreen(false)}
        onToggleFullScreen={() => ctrl.setIsFullScreen((v) => !v)}
        palette={palette}
      />

      <div style={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
        {/* WorkspaceChip (#197) */}
        <div style={{ position: 'relative', display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
          <button
            type="button"
            onClick={() => setWsOpen((v) => !v)}
            onMouseEnter={() => setWsHover(true)}
            onMouseLeave={() => setWsHover(false)}
            title={
              ctrl.hasWorkspaces
                ? `Workspace: ${ctrl.activeWorkspace.name} (⌃1–⌃9 to switch)`
                : 'Workspaces: keep sets of tabs apart'
            }
            style={{
              height: 30,
              paddingLeft: 5,
              paddingRight: ctrl.hasWorkspaces ? 10 : 5,
              borderRadius: 999,
              background: ctrl.hasWorkspaces
                ? `${wsColor}${palette.isDark ? '3D' : '1F'}`
                : wsHover || wsOpen
                  ? palette.hover
                  : 'transparent',
              border: ctrl.hasWorkspaces ? `1px solid ${wsColor}4D` : '1px solid transparent',
              display: 'inline-flex',
              alignItems: 'center',
              gap: 7,
              transition: `background ${MOTION.hover}`,
            }}
          >
            <WorkspaceGlyphBadge workspace={ctrl.activeWorkspace} size={20} />
            {ctrl.hasWorkspaces && (
              <>
                <span
                  style={{
                    fontSize: 13,
                    fontWeight: 600,
                    color: palette.ink,
                    maxWidth: 120,
                    overflow: 'hidden',
                    textOverflow: 'ellipsis',
                    whiteSpace: 'nowrap',
                  }}
                >
                  {ctrl.activeWorkspace.name}
                </span>
                <SfIcon name="chevron.down" size={9} color={palette.inkSecondary} strokeWidth={2.5} />
              </>
            )}
          </button>

          {/* While dragging a tab, show other workspaces as drop tiles right beside the chip! */}
          {ctrl.draggedTabId &&
            ctrl.hasWorkspaces &&
            ctrl.workspaces
              .filter((w) => w.id !== ctrl.activeWorkspaceId)
              .map((other) => (
                <WorkspaceDropChip
                  key={other.id}
                  workspace={other}
                  onDropTab={() => {
                    if (ctrl.draggedTabId) {
                      ctrl.moveTabToWorkspace(ctrl.draggedTabId, other.id);
                      ctrl.setDraggedTabId(null);
                    }
                  }}
                />
              ))}

          {wsOpen && <WorkspaceListPopover ctrl={ctrl} onClose={() => setWsOpen(false)} />}
        </div>

        {/* Dynamic Chrome-style TabStrip */}
        <div
          ref={stripRef}
          onMouseLeave={() => {
            if (heldTabWidth !== null) setHeldTabWidth(null);
            clearHoverCard();
          }}
          style={{
            flex: 1,
            minWidth: 0,
            height: TAB_SIZING.rowHeight,
            display: 'flex',
            alignItems: 'center',
            gap: TAB_SIZING.spacing,
          }}
        >
          <div
            className="no-scrollbar"
            style={{
              display: 'flex',
              alignItems: 'center',
              gap: TAB_SIZING.spacing,
              overflowX: overflows ? 'auto' : 'visible',
              overflowY: 'visible',
              padding: '6px 0',
              margin: '-6px 0',
              maxWidth: Math.max(stripAvailWidth - TAB_SIZING.newTabButton - 16, 40),
              WebkitMaskImage: overflows
                ? 'linear-gradient(90deg, transparent, #000 3%, #000 97%, transparent)'
                : undefined,
            }}
          >
            {stripRuns.map((run, idx) => (
              <div
                key={run.id}
                style={{
                  display: 'inline-flex',
                  alignItems: 'center',
                  gap: TAB_SIZING.spacing,
                  position: 'relative',
                  flexShrink: 0,
                }}
              >
                {run.kind === 'tab' && (
                  <TopTabPill
                    tab={run.tab}
                    ctrl={ctrl}
                    palette={palette}
                    stripWidth={tabWidth}
                    onPointerClose={() => setHeldTabWidth(tabWidth)}
                    onHoverStart={scheduleHoverCard}
                    onHoverEnd={clearHoverCard}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      clearHoverCard();
                      setContextMenu({ tab: run.tab, x: e.clientX, y: e.clientY });
                    }}
                  />
                )}

                {run.kind === 'group' && (
                  <TopGroupCluster
                    group={run.group}
                    members={run.members}
                    ctrl={ctrl}
                    palette={palette}
                    stripWidth={tabWidth}
                    onPointerClose={() => setHeldTabWidth(tabWidth)}
                    onHoverStart={scheduleHoverCard}
                    onHoverEnd={clearHoverCard}
                    onContextMenu={(tab, e) => {
                      e.preventDefault();
                      clearHoverCard();
                      setContextMenu({ tab, x: e.clientX, y: e.clientY });
                    }}
                  />
                )}

                {run.kind === 'split' && (
                  <TopSplitPill
                    left={run.left}
                    right={run.right}
                    ctrl={ctrl}
                    palette={palette}
                    stripWidth={tabWidth}
                    onPointerClose={() => setHeldTabWidth(tabWidth)}
                    onHoverStart={scheduleHoverCard}
                    onHoverEnd={clearHoverCard}
                    onContextMenu={(tab, e) => {
                      e.preventDefault();
                      clearHoverCard();
                      setContextMenu({ tab, x: e.clientX, y: e.clientY });
                    }}
                  />
                )}

                {/* 1px × 16px separator between adjacent inactive unpinned tabs */}
                {separates(run, stripRuns[idx + 1]) && (
                  <span
                    style={{
                      position: 'absolute',
                      right: -2.5,
                      width: 1,
                      height: 16,
                      background: palette.outline,
                      pointerEvents: 'none',
                    }}
                  />
                )}

                {/* 1px × 18px divider after pinned tabs */}
                {idx === dividerAfter && (
                  <span
                    style={{
                      width: 1,
                      height: 18,
                      background: palette.outline,
                      margin: '0 6px',
                      flexShrink: 0,
                    }}
                  />
                )}
              </div>
            ))}
          </div>

          {/* New Tab '+' round button (30px, strong) */}
          <ChromeIconButton
            palette={palette}
            size={TAB_SIZING.newTabButton}
            strong
            title="New tab (⌘T)"
            onClick={() => ctrl.openNewTab()}
          >
            <SfIcon name="plus" size={14} strokeWidth={2} />
          </ChromeIconButton>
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
    </div>
  );
}

function computeTabSizing(
  runs: TabRun[],
  activeTabId: string,
  available: number,
  heldWidth: number | null,
): { tabWidth: number; overflows: boolean } {
  let flexible = 0;
  let items = 0;
  let hasActive = false;
  let fixed = 0;
  let hasPinned = false;
  let hasUnpinned = false;

  for (const run of runs) {
    if (run.kind === 'tab') {
      items += 1;
      if (run.tab.isPinned) {
        hasPinned = true;
        fixed += TAB_SIZING.pinned;
      } else {
        hasUnpinned = true;
        flexible += 1;
        if (run.tab.id === activeTabId) hasActive = true;
      }
    } else if (run.kind === 'group') {
      hasUnpinned = true;
      items += 1;
      fixed += Math.max(54, run.group.name.length * 7 + 24);
      if (!run.group.collapsed) {
        items += run.members.length;
        flexible += run.members.length;
        if (run.members.some((m) => m.id === activeTabId)) hasActive = true;
      }
    } else {
      hasUnpinned = true;
      items += 1;
      flexible += 1;
      if (run.left.id === activeTabId || run.right.id === activeTabId) hasActive = true;
    }
  }

  if (hasPinned && hasUnpinned) fixed += TAB_SIZING.divider;
  fixed += Math.max(items - 1, 0) * TAB_SIZING.spacing;

  const room = Math.max(available - TAB_SIZING.afterTabs, 120);
  if (flexible === 0) return { tabWidth: TAB_SIZING.max, overflows: fixed > room };

  let width = (room - fixed) / flexible;
  if (hasActive && flexible > 1 && width < TAB_SIZING.activeMin) {
    width = (room - fixed - TAB_SIZING.activeMin) / (flexible - 1);
  }
  width = Math.min(TAB_SIZING.max, Math.max(TAB_SIZING.min, Math.floor(width)));
  if (heldWidth !== null) width = Math.min(width, heldWidth);

  const activeW = hasActive ? Math.max(width, TAB_SIZING.activeMin) : 0;
  const total = fixed + (flexible - (hasActive ? 1 : 0)) * width + activeW;
  return { tabWidth: width, overflows: total > room + 0.5 };
}

function TopTabPill({
  tab,
  ctrl,
  palette,
  stripWidth,
  halfWidth,
  onPointerClose,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  tab: BrowserTab;
  ctrl: BrowserController;
  palette: Palette;
  stripWidth: number;
  halfWidth?: number;
  onPointerClose: () => void;
  onHoverStart: (tab: BrowserTab, rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (e: React.MouseEvent) => void;
}) {
  const [hover, setHover] = useState(false);
  const [dragOver, setDragOver] = useState(false);
  const isActive = ctrl.activeTabId === tab.id;
  const paired = halfWidth !== undefined;
  const width = halfWidth ?? (isActive ? Math.max(stripWidth, TAB_SIZING.activeMin) : stripWidth);
  const titled = !tab.isPinned && width >= TAB_SIZING.titled;
  const closable = titled && (hover || isActive);
  const soundShown = tab.isAudible || tab.isMuted;
  const isDriven = ctrl.agentDrivenTabId === tab.id && ctrl.agentStatus !== 'idle';

  const bg =
    isActive && !paired
      ? palette.raised
      : hover || (paired && isActive)
        ? palette.hover
        : 'transparent';

  return (
    <div
      draggable={!paired}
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
      onMouseEnter={(e) => {
        setHover(true);
        onHoverStart(tab, e.currentTarget.getBoundingClientRect());
      }}
      onMouseLeave={() => {
        setHover(false);
        onHoverEnd();
      }}
      onMouseDown={(e) => {
        if (e.button === 1) {
          e.preventDefault();
          ctrl.closeTab(tab.id);
        }
      }}
      onClick={() => ctrl.selectTab(tab.id)}
      onContextMenu={onContextMenu}
      style={{
        position: 'relative',
        width: tab.isPinned ? TAB_SIZING.pinned : width,
        height: TAB_SIZING.rowHeight,
        borderRadius: TAB_SIZING.radius,
        background: bg,
        boxShadow: isActive && !paired ? palette.tabLift : 'none',
        outline: dragOver ? `2px solid ${palette.accent}` : 'none',
        display: 'flex',
        alignItems: 'center',
        justifyContent: tab.isPinned || !titled ? 'center' : 'flex-start',
        gap: 8,
        paddingLeft: tab.isPinned ? 0 : titled ? 10 : 0,
        paddingRight: tab.isPinned ? 0 : titled ? 4 : 0,
        cursor: 'pointer',
        flexShrink: 0,
        transition: `background ${MOTION.hover}, box-shadow ${MOTION.hover}`,
      }}
    >
      <TabIcon tab={tab} palette={palette} size={16} isDriven={isDriven} />

      {titled && (
        <div
          style={{
            flex: 1,
            minWidth: 0,
            overflow: 'hidden',
            paddingRight: (isActive && closable ? TAB_SIZING.closeReserve : 0) + (soundShown ? 22 : 0),
            WebkitMaskImage: `linear-gradient(90deg, #000 calc(100% - ${closable && !isActive ? 34 : 16}px), transparent 100%)`,
          }}
        >
          <span
            style={{
              fontSize: 13,
              fontWeight: isActive ? 600 : 500,
              color: isActive ? palette.ink : palette.inkSecondary,
              whiteSpace: 'nowrap',
              display: 'block',
            }}
          >
            {tab.title}
          </span>
        </div>
      )}

      {/* Sound indicator / toggle */}
      {soundShown && (
        <button
          type="button"
          title={tab.isMuted ? 'Unmute this tab' : 'Mute this tab'}
          onClick={(e) => {
            e.stopPropagation();
            ctrl.toggleMuteTab(tab.id);
          }}
          style={{
            position: 'absolute',
            right: tab.isPinned || !titled ? 1 : closable ? 30 : 8,
            bottom: tab.isPinned || !titled ? 1 : undefined,
            width: tab.isPinned || !titled ? 14 : 18,
            height: tab.isPinned || !titled ? 14 : 18,
            borderRadius: '50%',
            background: tab.isPinned || !titled ? palette.raised : 'transparent',
            color: tab.isMuted ? palette.inkTertiary : palette.inkSecondary,
            display: 'grid',
            placeItems: 'center',
          }}
        >
          <SfIcon
            name={tab.isMuted ? 'speaker.slash' : 'speaker.wave.2'}
            size={tab.isPinned || !titled ? 8 : 11}
          />
        </button>
      )}

      {/* Close × overlaid on right (never shifts layout!) */}
      {!tab.isPinned && (
        <button
          type="button"
          title="Close tab (⌘W)"
          onClick={(e) => {
            e.stopPropagation();
            onPointerClose();
            ctrl.closeTab(tab.id);
          }}
          style={{
            position: 'absolute',
            right: 7,
            width: 20,
            height: 20,
            borderRadius: '50%',
            color: isActive ? palette.ink : palette.inkSecondary,
            display: 'grid',
            placeItems: 'center',
            opacity: closable ? 1 : 0,
            pointerEvents: closable ? 'auto' : 'none',
            transition: `opacity ${MOTION.hover}, background ${MOTION.hover}`,
          }}
        >
          <SfIcon name="xmark" size={9.5} strokeWidth={2.4} />
        </button>
      )}
    </div>
  );
}

function TopGroupCluster({
  group,
  members,
  ctrl,
  palette,
  stripWidth,
  onPointerClose,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  group: TabGroup;
  members: BrowserTab[];
  ctrl: BrowserController;
  palette: Palette;
  stripWidth: number;
  onPointerClose: () => void;
  onHoverStart: (tab: BrowserTab, rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (tab: BrowserTab, e: React.MouseEvent) => void;
}) {
  const textColor = readableTextOnHex(group.color);
  return (
    <div style={{ display: 'inline-flex', alignItems: 'center', gap: 2 }}>
      <button
        type="button"
        onClick={() => ctrl.toggleGroupCollapse(group.id)}
        title={group.collapsed ? `Show "${group.name}"` : `Collapse "${group.name}"`}
        style={{
          height: 22,
          padding: '0 9px',
          borderRadius: 999,
          background: group.color,
          color: textColor,
          display: 'inline-flex',
          alignItems: 'center',
          gap: 4,
          fontSize: 11.5,
          fontWeight: 700,
          flexShrink: 0,
        }}
      >
        <span>{group.name}</span>
        {group.collapsed && <span style={{ fontSize: 10.5, fontWeight: 500, opacity: 0.78 }}>{members.length}</span>}
      </button>

      {!group.collapsed && (
        <div style={{ position: 'relative', display: 'inline-flex', alignItems: 'center', gap: 2 }}>
          {members.map((m) => (
            <TopTabPill
              key={m.id}
              tab={m}
              ctrl={ctrl}
              palette={palette}
              stripWidth={stripWidth}
              onPointerClose={onPointerClose}
              onHoverStart={onHoverStart}
              onHoverEnd={onHoverEnd}
              onContextMenu={(e) => onContextMenu(m, e)}
            />
          ))}
          {/* 2.5px colored group underline capsule */}
          <span
            style={{
              position: 'absolute',
              left: 8,
              right: 8,
              bottom: -4,
              height: 2.5,
              borderRadius: 999,
              background: group.color,
              pointerEvents: 'none',
            }}
          />
        </div>
      )}
    </div>
  );
}

function TopSplitPill({
  left,
  right,
  ctrl,
  palette,
  stripWidth,
  onPointerClose,
  onHoverStart,
  onHoverEnd,
  onContextMenu,
}: {
  left: BrowserTab;
  right: BrowserTab;
  ctrl: BrowserController;
  palette: Palette;
  stripWidth: number;
  onPointerClose: () => void;
  onHoverStart: (tab: BrowserTab, rect: DOMRect) => void;
  onHoverEnd: () => void;
  onContextMenu: (tab: BrowserTab, e: React.MouseEvent) => void;
}) {
  const shown = ctrl.activeTabId === left.id || ctrl.activeTabId === right.id;
  const totalW = shown ? Math.max(stripWidth, TAB_SIZING.activeMin + 40) : Math.max(stripWidth, 120);
  const half = Math.floor((totalW - 1) / 2);

  return (
    <div
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        borderRadius: TAB_SIZING.radius,
        background: shown ? palette.raised : 'transparent',
        boxShadow: shown ? palette.tabLift : 'none',
        border: shown ? '1px solid transparent' : `1px solid ${palette.hairline}`,
        transition: `background ${MOTION.hover}, box-shadow ${MOTION.hover}`,
      }}
    >
      <TopTabPill
        tab={left}
        ctrl={ctrl}
        palette={palette}
        stripWidth={stripWidth}
        halfWidth={half}
        onPointerClose={onPointerClose}
        onHoverStart={onHoverStart}
        onHoverEnd={onHoverEnd}
        onContextMenu={(e) => onContextMenu(left, e)}
      />
      <span style={{ width: 1, height: 16, background: palette.outline, flexShrink: 0 }} />
      <TopTabPill
        tab={right}
        ctrl={ctrl}
        palette={palette}
        stripWidth={stripWidth}
        halfWidth={half}
        onPointerClose={onPointerClose}
        onHoverStart={onHoverStart}
        onHoverEnd={onHoverEnd}
        onContextMenu={(e) => onContextMenu(right, e)}
      />
    </div>
  );
}

function WorkspaceDropChip({
  workspace,
  onDropTab,
}: {
  workspace: BrowserController['activeWorkspace'];
  onDropTab: () => void;
}) {
  const [targeted, setTargeted] = useState(false);
  const hex = WORKSPACE_COLORS[workspace.color].hex;
  return (
    <div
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
      title={`Drop tab to move to "${workspace.name}"`}
      style={{
        padding: 4,
        borderRadius: 10,
        background: `${hex}${targeted ? '38' : '14'}`,
        border: `${targeted ? 2 : 1.5}px dashed ${hex}`,
        display: 'grid',
        placeItems: 'center',
      }}
    >
      <WorkspaceGlyphBadge workspace={workspace} size={22} />
    </div>
  );
}
