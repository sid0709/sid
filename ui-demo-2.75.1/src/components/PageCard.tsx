import { useRef, useState } from 'react';
import type { Palette } from '../theme/palette';
import { GUTTER, MOTION, RADIUS } from '../theme/tokens';
import { getHostOfUrl, type BrowserController } from '../state/useBrowserState';
import type { BrowserTab } from '../state/types';
import { SfIcon } from './Icons';
import { ChromeIconButton, TabIcon } from './WindowControls';
import { MockPageRenderer } from './MockPages';

export function PageCardContainer({
  ctrl,
  paddingLeft,
  paddingRight,
  paddingBottom,
}: {
  ctrl: BrowserController;
  paddingLeft: number;
  paddingRight: number;
  paddingBottom: number;
}) {
  const { palette, shownSplit, activeTab, aboutPageTabId } = ctrl;
  const showAboutPanel = aboutPageTabId === activeTab.id;

  return (
    <div
      style={{
        flex: 1,
        minWidth: 0,
        minHeight: 0,
        paddingLeft,
        paddingRight,
        paddingBottom,
        display: 'flex',
        gap: GUTTER,
      }}
    >
      {/* Main page card (flat 14px card, 1px hairline border, no shadow per CardStyle) */}
      <div
        style={{
          flex: 1,
          minWidth: 0,
          minHeight: 0,
          borderRadius: RADIUS.card,
          overflow: 'hidden',
          background: palette.card,
          border: `1px solid ${palette.hairline}`,
          position: 'relative',
          display: 'flex',
        }}
      >
        {shownSplit ? (
          <SplitViewArea ctrl={ctrl} left={shownSplit.left} right={shownSplit.right} />
        ) : (
          <SinglePagePane ctrl={ctrl} tab={activeTab} focused={false} />
        )}
      </div>

      {/* Optional Chrome "About this page" side panel card (340px) */}
      {showAboutPanel && (
        <div
          style={{
            width: 320,
            borderRadius: RADIUS.card,
            overflow: 'hidden',
            background: palette.raised,
            border: `1px solid ${palette.hairline}`,
            display: 'flex',
            flexDirection: 'column',
            flexShrink: 0,
          }}
        >
          <div
            style={{
              height: 38,
              padding: '0 12px',
              borderBottom: `1px solid ${palette.hairline}`,
              display: 'flex',
              alignItems: 'center',
              gap: 8,
            }}
          >
            <span style={{ fontSize: 13, fontWeight: 500, color: palette.ink, flex: 1 }}>About this page</span>
            <ChromeIconButton palette={palette} size={24} onClick={() => ctrl.setAboutPageTabId(null)}>
              <SfIcon name="xmark" size={11} />
            </ChromeIconButton>
          </div>
          <div style={{ padding: 16, fontSize: 13, color: palette.inkSecondary, lineHeight: 1.55 }}>
            <div style={{ fontWeight: 600, color: palette.ink, marginBottom: 6 }}>
              {getHostOfUrl(activeTab.url) || activeTab.title}
            </div>
            Side panel opened from Site Information → About this page (Chrome&apos;s side panel card beside the page).
          </div>
        </div>
      )}
    </div>
  );
}

function SinglePagePane({
  ctrl,
  tab,
  focused,
  isSplit = false,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
  focused: boolean;
  isSplit?: boolean;
}) {
  const { palette } = ctrl;
  const showPicker = isSplit && ctrl.splitPickerTabId === tab.id;
  const splitChoices = ctrl.tabs.filter(
    (t) => t.id !== tab.id && t.id !== ctrl.split?.left && t.id !== ctrl.split?.right && t.pageKind !== 'start',
  );

  return (
    <div
      onMouseDown={() => {
        if (isSplit && ctrl.activeTabId !== tab.id) ctrl.selectTab(tab.id);
      }}
      style={{
        position: 'relative',
        flex: 1,
        width: '100%',
        height: '100%',
        overflow: 'hidden',
        background: palette.card,
      }}
    >
      {showPicker && splitChoices.length > 0 ? (
        <SplitTabPicker ctrl={ctrl} choices={splitChoices} />
      ) : (
        <div
          style={{
            width: '100%',
            height: '100%',
            transform: tab.zoomPercent === 100 ? undefined : `scale(${tab.zoomPercent / 100})`,
            transformOrigin: 'top left',
          }}
        >
          <MockPageRenderer ctrl={ctrl} tab={tab} />
        </div>
      )}

      {/* 3px top accent loading progress bar */}
      {tab.isLoading && (
        <div
          style={{
            position: 'absolute',
            top: 0,
            left: 0,
            width: '68%',
            height: 3,
            background: palette.accent,
            pointerEvents: 'none',
          }}
        />
      )}

      {/* Floating FindBar capsule (⌘F) */}
      {ctrl.findOpen && ctrl.activeTabId === tab.id && (
        <FindBarFloating ctrl={ctrl} palette={palette} />
      )}

      {/* Focused split pane 1.5px accent border */}
      {focused && (
        <div
          style={{
            position: 'absolute',
            inset: 0,
            border: `1.5px solid ${palette.tint(0.8)}`,
            pointerEvents: 'none',
          }}
        />
      )}
    </div>
  );
}

// Exact SplitView (SplitView.swift): two panes, 8px drag handle with 3×36px hover pill, SplitPaneCorner
function SplitViewArea({
  ctrl,
  left,
  right,
}: {
  ctrl: BrowserController;
  left: BrowserTab;
  right: BrowserTab;
}) {
  const { palette, splitRatio, setSplitRatio } = ctrl;
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [hoverHandle, setHoverHandle] = useState(false);
  const [dragging, setDragging] = useState(false);

  const onDragHandleDown = (e: React.MouseEvent) => {
    e.preventDefault();
    const box = containerRef.current?.getBoundingClientRect();
    if (!box) return;
    setDragging(true);
    const startX = e.clientX;
    const startLeft = splitRatio * (box.width - 8);

    const onMove = (ev: MouseEvent) => {
      const ratio = (startLeft + (ev.clientX - startX)) / Math.max(box.width - 8, 1);
      setSplitRatio(Math.min(0.8, Math.max(0.2, ratio)));
    };
    const onUp = () => {
      setDragging(false);
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      document.body.style.cursor = '';
    };
    document.body.style.cursor = 'col-resize';
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  return (
    <div ref={containerRef} style={{ flex: 1, display: 'flex', minWidth: 0, minHeight: 0, background: palette.card }}>
      {/* Left pane */}
      <div style={{ width: `calc(${splitRatio * 100}% - 4px)`, position: 'relative', display: 'flex', minWidth: 0 }}>
        <SinglePagePane ctrl={ctrl} tab={left} focused={ctrl.activeTabId === left.id} isSplit />
        <SplitPaneCorner ctrl={ctrl} tab={left} inUse={ctrl.activeTabId === left.id} />
      </div>

      {/* 8px resize handle (double-click to even out 50/50) */}
      <div
        onMouseEnter={() => setHoverHandle(true)}
        onMouseLeave={() => setHoverHandle(false)}
        onMouseDown={onDragHandleDown}
        onDoubleClick={() => setSplitRatio(0.5)}
        title="Drag to resize; double-click to even out"
        style={{
          width: 8,
          background: palette.canvasStops[0],
          cursor: 'col-resize',
          display: 'grid',
          placeItems: 'center',
          flexShrink: 0,
        }}
      >
        <span
          style={{
            width: 3,
            height: 36,
            borderRadius: 999,
            background: hoverHandle || dragging ? palette.inkTertiary : 'transparent',
            transition: `background ${MOTION.hover}`,
          }}
        />
      </div>

      {/* Right pane */}
      <div style={{ flex: 1, position: 'relative', display: 'flex', minWidth: 0 }}>
        <SinglePagePane ctrl={ctrl} tab={right} focused={ctrl.activeTabId === right.id} isSplit />
        <SplitPaneCorner ctrl={ctrl} tab={right} inUse={ctrl.activeTabId === right.id} />
      </div>
    </div>
  );
}

// Chrome's bottom-right SplitPaneCorner (SplitView.swift:1538)
function SplitPaneCorner({
  ctrl,
  tab,
  inUse,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
  inUse: boolean;
}) {
  const { palette } = ctrl;
  const site = getHostOfUrl(tab.url) || tab.title;
  return (
    <div
      style={{
        position: 'absolute',
        right: 0,
        bottom: 0,
        height: 26,
        paddingLeft: inUse ? 4 : 10,
        paddingRight: 4,
        borderTopLeftRadius: RADIUS.card,
        background: palette.card,
        borderTop: `1px solid ${palette.hairline}`,
        borderLeft: `1px solid ${palette.hairline}`,
        display: 'flex',
        alignItems: 'center',
        gap: 6,
        zIndex: 10,
      }}
    >
      {!inUse && (
        <>
          <TabIcon tab={tab} palette={palette} size={14} />
          <span style={{ fontSize: 12, color: palette.inkSecondary, maxWidth: 140, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
            {site}
          </span>
        </>
      )}
      <ChromeIconButton palette={palette} size={18} title="Close pane" onClick={() => ctrl.closeTab(tab.id)}>
        <SfIcon name="xmark" size={9} strokeWidth={2.4} />
      </ChromeIconButton>
    </div>
  );
}

function SplitTabPicker({
  ctrl,
  choices,
}: {
  ctrl: BrowserController;
  choices: BrowserTab[];
}) {
  const { palette } = ctrl;
  return (
    <div
      style={{
        width: '100%',
        height: '100%',
        overflowY: 'auto',
        background: palette.raised,
        padding: '64px 24px',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'flex-start',
      }}
    >
      <div
        style={{
          width: '100%',
          maxWidth: 460,
          padding: 8,
          borderRadius: RADIUS.popover,
          background: palette.card,
          border: `1px solid ${palette.hairline}`,
          display: 'flex',
          flexDirection: 'column',
          gap: 2,
        }}
      >
        <div style={{ fontSize: 12, fontWeight: 600, color: palette.inkSecondary, padding: '6px 10px 4px' }}>
          Choose a tab for this split pane
        </div>
        {choices.map((t) => (
          <SplitPickerRow key={t.id} tab={t} palette={palette} onPick={() => ctrl.fillSplitWithTab(t.id)} />
        ))}
      </div>
    </div>
  );
}

function SplitPickerRow({
  tab,
  palette,
  onPick,
}: {
  tab: BrowserTab;
  palette: Palette;
  onPick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      onClick={onPick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: '100%',
        padding: 8,
        borderRadius: 12,
        background: hover ? palette.hover : 'transparent',
        display: 'flex',
        alignItems: 'center',
        gap: 12,
        textAlign: 'left',
      }}
    >
      <span
        style={{
          width: 36,
          height: 36,
          borderRadius: 10,
          background: palette.hover,
          display: 'grid',
          placeItems: 'center',
          flexShrink: 0,
        }}
      >
        <TabIcon tab={tab} palette={palette} size={18} />
      </span>
      <div style={{ minWidth: 0, flex: 1 }}>
        <div style={{ fontSize: 13, fontWeight: 500, color: palette.ink, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          {tab.title}
        </div>
        <div style={{ fontSize: 11, color: palette.inkTertiary, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
          {getHostOfUrl(tab.url) || tab.url}
        </div>
      </div>
    </button>
  );
}

function FindBarFloating({ ctrl, palette }: { ctrl: BrowserController; palette: Palette }) {
  return (
    <div
      className="sid-popover-enter"
      style={{
        position: 'absolute',
        top: 8,
        right: 24,
        zIndex: 25,
        height: 36,
        padding: '0 10px',
        borderRadius: 999,
        background: palette.raised,
        border: `1px solid ${palette.outline}`,
        boxShadow: palette.popoverShadow,
        display: 'flex',
        alignItems: 'center',
        gap: 6,
      }}
    >
      <input
        autoFocus
        value={ctrl.findQuery}
        onChange={(e) => ctrl.setFindQuery(e.target.value)}
        placeholder="Find in page"
        style={{
          width: 150,
          background: 'transparent',
          border: 'none',
          outline: 'none',
          fontSize: 13,
          color: palette.ink,
        }}
      />
      {ctrl.findQuery && (
        <span style={{ fontSize: 11, color: palette.inkSecondary, fontVariantNumeric: 'tabular-nums' }}>1/4</span>
      )}
      <ChromeIconButton palette={palette} size={24} disabled={!ctrl.findQuery}>
        <SfIcon name="chevron.up" size={11} />
      </ChromeIconButton>
      <ChromeIconButton palette={palette} size={24} disabled={!ctrl.findQuery}>
        <SfIcon name="chevron.down" size={11} />
      </ChromeIconButton>
      <ChromeIconButton palette={palette} size={24} onClick={() => ctrl.setFindOpen(false)}>
        <SfIcon name="xmark" size={11} />
      </ChromeIconButton>
    </div>
  );
}
