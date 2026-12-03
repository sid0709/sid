import { useState } from 'react';
import type { Palette } from '../theme/palette';
import { BOOKMARKS_SIZING, MOTION } from '../theme/tokens';
import type { BrowserController } from '../state/useBrowserState';
import type { BookmarkNode } from '../state/types';
import { SfIcon, SiteFavicon } from './Icons';
import { PopoverShell } from './WindowControls';

export function BookmarksBar({
  ctrl,
  paddingLeft,
  paddingRight,
}: {
  ctrl: BrowserController;
  paddingLeft: number;
  paddingRight: number;
}) {
  const { palette, activeTab, bookmarks, bookmarksBarVisibility } = ctrl;
  const [openFolderId, setOpenFolderId] = useState<string | null>(null);

  const onStart =
    activeTab.pageKind === 'start' ||
    (ctrl.shownSplit !== null &&
      (ctrl.shownSplit.left.pageKind === 'start' || ctrl.shownSplit.right.pageKind === 'start'));

  const isDriven = ctrl.agentDrivenTabId === activeTab.id && ctrl.agentStatus !== 'idle';
  const shown =
    !isDriven &&
    (bookmarksBarVisibility === 'alwaysShow' ||
      (bookmarksBarVisibility === 'onlyOnStartPage' && onStart && bookmarks.length > 0));

  if (!shown) return null;

  return (
    <div
      style={{
        height: BOOKMARKS_SIZING.height,
        paddingLeft: paddingLeft + BOOKMARKS_SIZING.inset,
        paddingRight: paddingRight + BOOKMARKS_SIZING.inset,
        display: 'flex',
        alignItems: 'center',
        gap: BOOKMARKS_SIZING.spacing,
        flexShrink: 0,
        position: 'relative',
        zIndex: 35,
      }}
    >
      {bookmarks.length === 0 ? (
        <span style={{ fontSize: 12, color: palette.inkTertiary, paddingLeft: 11 }}>
          Bookmark a page with ⌘D or the star in the address, and it shows here
        </span>
      ) : (
        bookmarks.map((node) =>
          node.isFolder ? (
            <BookmarkFolderChip
              key={node.id}
              folder={node}
              palette={palette}
              isOpen={openFolderId === node.id}
              onToggle={() => setOpenFolderId((id) => (id === node.id ? null : node.id))}
              onHoverSwitch={() => {
                if (openFolderId && openFolderId !== node.id) setOpenFolderId(node.id);
              }}
              onOpenPage={(url) => {
                ctrl.navigateTab(activeTab.id, url);
                setOpenFolderId(null);
              }}
              onClose={() => setOpenFolderId(null)}
            />
          ) : (
            <BookmarkPageChip
              key={node.id}
              item={node}
              palette={palette}
              onClick={() => {
                if (node.url) ctrl.navigateTab(activeTab.id, node.url);
              }}
            />
          ),
        )
      )}
    </div>
  );
}

function BookmarkPageChip({
  item,
  palette,
  onClick,
}: {
  item: BookmarkNode;
  palette: Palette;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      title={item.url ? `${item.title}\n${item.url}` : item.title}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: BOOKMARKS_SIZING.chipHeight,
        paddingLeft: 8,
        paddingRight: 12,
        borderRadius: 999,
        background: palette.card,
        border: `1px solid ${hover ? `color-mix(in srgb, ${palette.inkTertiary} 55%, transparent)` : palette.hairline}`,
        boxShadow: hover
          ? palette.isDark
            ? '0 1px 3px rgba(0,0,0,0.4)'
            : '0 1px 3px rgba(0,0,0,0.08)'
          : 'none',
        display: 'inline-flex',
        alignItems: 'center',
        gap: 7,
        maxWidth: 196,
        flexShrink: 0,
        transition: `border-color ${MOTION.hover}, box-shadow ${MOTION.hover}`,
      }}
    >
      <SiteFavicon
        kind={item.favicon ?? 'globe'}
        size={14}
        isDark={palette.isDark}
        accent={palette.accent}
        inkTertiary={palette.inkSecondary}
      />
      <span
        style={{
          fontSize: 12.5,
          fontWeight: 500,
          color: palette.ink,
          overflow: 'hidden',
          textOverflow: 'ellipsis',
          whiteSpace: 'nowrap',
        }}
      >
        {item.title}
      </span>
    </button>
  );
}

function BookmarkFolderChip({
  folder,
  palette,
  isOpen,
  onToggle,
  onHoverSwitch,
  onOpenPage,
  onClose,
}: {
  folder: BookmarkNode;
  palette: Palette;
  isOpen: boolean;
  onToggle: () => void;
  onHoverSwitch: () => void;
  onOpenPage: (url: string) => void;
  onClose: () => void;
}) {
  const [hover, setHover] = useState(false);
  const lit = hover || isOpen;
  const children = folder.children ?? [];

  return (
    <div style={{ position: 'relative', flexShrink: 0 }}>
      <button
        type="button"
        onClick={onToggle}
        onMouseEnter={() => {
          setHover(true);
          onHoverSwitch();
        }}
        onMouseLeave={() => setHover(false)}
        style={{
          height: BOOKMARKS_SIZING.chipHeight,
          paddingLeft: 8,
          paddingRight: 12,
          borderRadius: 999,
          background: palette.card,
          border: `1px solid ${lit ? `color-mix(in srgb, ${palette.inkTertiary} 55%, transparent)` : palette.hairline}`,
          boxShadow: lit
            ? palette.isDark
              ? '0 1px 3px rgba(0,0,0,0.4)'
              : '0 1px 3px rgba(0,0,0,0.08)'
            : 'none',
          display: 'inline-flex',
          alignItems: 'center',
          gap: 7,
          transition: `border-color ${MOTION.hover}, box-shadow ${MOTION.hover}`,
        }}
      >
        <SfIcon name="folder" size={13} color={palette.ink} />
        <span style={{ fontSize: 12.5, fontWeight: 500, color: palette.ink }}>{folder.title}</span>
      </button>

      {isOpen && (
        <PopoverShell palette={palette} width={236} align="left" caretOffset={18} onClose={onClose}>
          <div style={{ padding: 6, display: 'flex', flexDirection: 'column', gap: 2 }}>
            {children.length === 0 ? (
              <div style={{ padding: '6px 10px', fontSize: 12.5, color: palette.inkTertiary }}>(empty)</div>
            ) : (
              children.map((child) => (
                <FolderRow
                  key={child.id}
                  item={child}
                  palette={palette}
                  onClick={() => child.url && onOpenPage(child.url)}
                />
              ))
            )}
          </div>
        </PopoverShell>
      )}
    </div>
  );
}

function FolderRow({
  item,
  palette,
  onClick,
}: {
  item: BookmarkNode;
  palette: Palette;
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
        borderRadius: 10,
        background: hover ? palette.hover : 'transparent',
        display: 'flex',
        alignItems: 'center',
        gap: 8,
        fontSize: 13.5,
        color: palette.ink,
        textAlign: 'left',
      }}
    >
      <SiteFavicon kind={item.favicon ?? 'globe'} size={14} isDark={palette.isDark} />
      <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{item.title}</span>
    </button>
  );
}
