import { useState, type ReactNode } from 'react';
import {
  GROUP_COLORS,
  PROFILE_COLORS,
  WORKSPACE_COLORS,
  WORKSPACE_COLOR_ORDER,
  type Palette,
} from '../theme/palette';
import { MOTION } from '../theme/tokens';
import { getHostOfUrl, type BrowserController } from '../state/useBrowserState';
import {
  WORKSPACE_GLYPHS,
  type BookmarksBarVisibility,
  type BrowserTab,
  type WorkspaceDraft,
} from '../state/types';
import {
  MoonMark,
  SfIcon,
  SidGlyph,
  SiteFavicon,
  WorkspaceGlyphIcon,
  type SfIconName,
} from './Icons';
import {
  ChromeIconButton,
  LivelyRadioMark,
  LivelySwitch,
  PopoverShell,
  WorkspaceGlyphBadge,
} from './WindowControls';

// Helper row button matching RowButtonStyle in Theme.swift
function MenuRow({
  palette,
  icon,
  title,
  shortcut,
  chevron,
  disabled,
  trailing,
  onClick,
}: {
  palette: Palette;
  icon?: SfIconName;
  title: string;
  shortcut?: string;
  chevron?: boolean;
  disabled?: boolean;
  trailing?: ReactNode;
  onClick?: () => void;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: '100%',
        minHeight: 30,
        padding: '0 8px',
        borderRadius: 10,
        background: hover && !disabled ? palette.hover : 'transparent',
        color: disabled ? palette.inkTertiary : palette.ink,
        display: 'flex',
        alignItems: 'center',
        gap: 8,
        fontSize: 13,
        textAlign: 'left',
        transition: `background ${MOTION.hover}`,
      }}
    >
      {icon && (
        <span style={{ width: 18, display: 'inline-flex', justifyContent: 'center', color: palette.inkSecondary }}>
          <SfIcon name={icon} size={14} />
        </span>
      )}
      <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{title}</span>
      {shortcut && <span style={{ fontSize: 11, color: palette.inkTertiary }}>{shortcut}</span>}
      {trailing}
      {chevron && <SfIcon name="chevron.right" size={10} color={palette.inkTertiary} strokeWidth={2.2} />}
    </button>
  );
}

// ============================================================
// 1. BrowserMenu (⋮) — exact match to Screenshot 5 & BrowserMenu.swift
// ============================================================
type BrowserMenuPage = 'main' | 'bookmarks' | 'bookmarksBar' | 'history' | 'downloads' | 'tab' | 'extensions';

export function BrowserMenuPopover({
  ctrl,
  initialPage = 'main',
  align = 'right',
  side = 'bottom',
  caretOffset = 10,
  onClose,
}: {
  ctrl: BrowserController;
  initialPage?: 'main' | 'bookmarks' | 'history';
  align?: 'left' | 'right' | 'center';
  side?: 'bottom' | 'top';
  caretOffset?: number;
  onClose: () => void;
}) {
  const { palette, activeTab } = ctrl;
  const [page, setPage] = useState<BrowserMenuPage>(initialPage);

  const sectionTray = (title: string, children: ReactNode) => (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <div
        style={{
          fontSize: 11,
          fontWeight: 600,
          color: palette.inkSecondary,
          paddingLeft: 8,
        }}
      >
        {title}
      </div>
      <div
        style={{
          padding: 4,
          borderRadius: 18,
          background: palette.hover,
          display: 'flex',
          flexDirection: 'column',
          gap: 1,
        }}
      >
        {children}
      </div>
    </div>
  );

  const subpageHeader = (title: string, back: BrowserMenuPage = 'main') => (
    <div style={{ display: 'flex', alignItems: 'center', gap: 4, marginBottom: 8 }}>
      <ChromeIconButton palette={palette} size={28} onClick={() => setPage(back)}>
        <SfIcon name="chevron.left" size={13} />
      </ChromeIconButton>
      <span style={{ fontSize: 15, fontWeight: 600, color: palette.ink }}>{title}</span>
    </div>
  );

  const tile = (label: string, icon: SfIconName, onClick: () => void) => (
    <MenuTile palette={palette} label={label} icon={icon} onClick={() => { onClick(); onClose(); }} />
  );

  const isBookmarked = ctrl.isUrlBookmarked(activeTab.url);
  const flatBookmarkPages = ctrl.bookmarks.flatMap((b) => (b.isFolder ? b.children ?? [] : [b]));

  return (
    <PopoverShell palette={palette} width={300} align={align} side={side} caretOffset={caretOffset} onClose={onClose}>
      <div style={{ padding: 12 }}>
        {page === 'main' && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            {/* Top 3 outlined accent tiles */}
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 8 }}>
              {tile('New Tab', 'plus.square', () => ctrl.openNewTab())}
              {tile('New Window', 'macwindow.badge.plus', () => ctrl.openNewTab('sid://start'))}
              {tile('Incognito', 'eye.slash', () => ctrl.setIsIncognito((v) => !v))}
            </div>

            {sectionTray(
              'This page',
              <>
                {/* Zoom row (height 38px) */}
                <div
                  style={{
                    height: 38,
                    padding: '0 8px',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                  }}
                >
                  <span style={{ width: 18, display: 'inline-flex', justifyContent: 'center', color: palette.inkSecondary }}>
                    <SfIcon name="plus.magnifyingglass" size={14} />
                  </span>
                  <span style={{ fontSize: 13, color: palette.ink }}>Zoom</span>
                  <div style={{ flex: 1 }} />
                  <RoundMiniBtn palette={palette} onClick={() => ctrl.zoomTab(activeTab.id, -1)}>
                    <SfIcon name="minus" size={11} strokeWidth={2.2} />
                  </RoundMiniBtn>
                  <button
                    type="button"
                    onClick={() => ctrl.zoomTab(activeTab.id, 'reset')}
                    title="Actual size (⌘0)"
                    style={{
                      width: 44,
                      textAlign: 'center',
                      fontSize: 12.5,
                      fontWeight: 500,
                      fontVariantNumeric: 'tabular-nums',
                      color: palette.ink,
                    }}
                  >
                    {activeTab.zoomPercent}%
                  </button>
                  <RoundMiniBtn palette={palette} onClick={() => ctrl.zoomTab(activeTab.id, 1)}>
                    <SfIcon name="plus" size={11} strokeWidth={2.2} />
                  </RoundMiniBtn>
                  <div style={{ width: 1, height: 20, background: palette.hairline }} />
                  <RoundMiniBtn
                    palette={palette}
                    onClick={() => {
                      ctrl.setIsFullScreen((v) => !v);
                      onClose();
                    }}
                  >
                    <SfIcon
                      name={ctrl.isFullScreen ? 'arrow.down.right.and.arrow.up.left' : 'arrow.up.left.and.arrow.down.right'}
                      size={11}
                      strokeWidth={2}
                    />
                  </RoundMiniBtn>
                </div>

                {!ctrl.isIncognito && (
                  <MenuRow
                    palette={palette}
                    icon={isBookmarked ? 'star.fill' : 'star'}
                    title={isBookmarked ? 'Remove Bookmark' : 'Bookmark This Page'}
                    shortcut="⌘D"
                    disabled={activeTab.pageKind === 'start'}
                    onClick={() => {
                      ctrl.toggleBookmarkForTab(activeTab);
                      onClose();
                    }}
                  />
                )}
                <MenuRow
                  palette={palette}
                  icon={activeTab.isPinned ? 'pin.slash' : 'pin'}
                  title={activeTab.isPinned ? 'Unpin Tab' : 'Pin Tab'}
                  onClick={() => {
                    ctrl.togglePinTab(activeTab.id);
                    onClose();
                  }}
                />
                <MenuRow
                  palette={palette}
                  icon="rectangle.split.2x1"
                  title={ctrl.shownSplit ? 'Close Split View' : 'Open in Split View'}
                  shortcut="⌘\"
                  onClick={() => {
                    ctrl.toggleSplit();
                    onClose();
                  }}
                />
                <MenuRow
                  palette={palette}
                  icon="doc.text.magnifyingglass"
                  title="Find in Page…"
                  shortcut="⌘F"
                  onClick={() => {
                    ctrl.setFindOpen(true);
                    onClose();
                  }}
                />
                <MenuRow
                  palette={palette}
                  icon="character.bubble"
                  title="Translate to Korean"
                  disabled={activeTab.pageKind === 'start'}
                  onClick={onClose}
                />
                <MenuRow
                  palette={palette}
                  icon="globe"
                  title="Translate to Another Language…"
                  chevron
                  disabled={activeTab.pageKind === 'start'}
                  onClick={onClose}
                />
                <MenuRow palette={palette} icon="printer" title="Print…" shortcut="⌘P" onClick={onClose} />
                <MenuRow
                  palette={palette}
                  icon="link"
                  title="Copy Link"
                  shortcut="⇧⌘C"
                  onClick={() => {
                    navigator.clipboard?.writeText(activeTab.url).catch(() => {});
                    onClose();
                  }}
                />
              </>,
            )}

            {sectionTray(
              'Browser',
              <>
                <MenuRow
                  palette={palette}
                  icon="house"
                  title="Start Page"
                  onClick={() => {
                    ctrl.navigateTab(activeTab.id, 'sid://start');
                    onClose();
                  }}
                />
                <MenuRow palette={palette} icon="star.square.on.square" title="Bookmarks" chevron onClick={() => setPage('bookmarks')} />
                <MenuRow palette={palette} icon="clock.arrow.circlepath" title="History" chevron onClick={() => setPage('history')} />
                <MenuRow palette={palette} icon="arrow.down.circle" title="Downloads" shortcut="⌥⌘L" chevron onClick={() => setPage('downloads')} />
                <MenuRow palette={palette} icon="list.bullet.rectangle" title="Reading List" onClick={onClose} />
                <MenuRow palette={palette} icon="square.on.square" title="Tab" chevron onClick={() => setPage('tab')} />
                <MenuRow palette={palette} icon="puzzlepiece.extension" title="Extensions" chevron onClick={() => setPage('extensions')} />

                {/* Tabs layout segmented toggle matching Screenshot 5 */}
                <div
                  style={{
                    height: 34,
                    padding: '0 8px',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 8,
                  }}
                >
                  <span style={{ width: 18, display: 'inline-flex', justifyContent: 'center', color: palette.inkSecondary }}>
                    <SfIcon name="rectangle.split.3x1" size={14} />
                  </span>
                  <span style={{ fontSize: 13, color: palette.ink, flex: 1 }}>Tabs</span>
                  <div
                    style={{
                      height: 28,
                      padding: 2,
                      borderRadius: 999,
                      background: palette.track,
                      display: 'inline-flex',
                      alignItems: 'center',
                      gap: 2,
                    }}
                  >
                    {(
                      [
                        { val: true, icon: 'sidebar.left' as const, label: 'In a sidebar' },
                        { val: false, icon: 'menubar.rectangle' as const, label: 'Across the top' },
                      ] as const
                    ).map((opt) => {
                      const on = ctrl.verticalLayout === opt.val;
                      return (
                        <button
                          key={opt.label}
                          type="button"
                          title={opt.label}
                          onClick={() => ctrl.setVerticalLayout(opt.val)}
                          style={{
                            width: 34,
                            height: 24,
                            borderRadius: 999,
                            background: on ? palette.thumb : 'transparent',
                            boxShadow: on ? palette.tabLift : 'none',
                            color: on ? palette.ink : palette.inkSecondary,
                            display: 'grid',
                            placeItems: 'center',
                            transition: `background ${MOTION.hover}`,
                          }}
                        >
                          <SfIcon name={opt.icon} size={13} />
                        </button>
                      );
                    })}
                  </div>
                </div>
              </>,
            )}

            {/* Footer: About Sid & Settings in palette.accent */}
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: '0 8px 2px',
                fontSize: 13,
                fontWeight: 500,
                color: palette.accent,
              }}
            >
              <button
                type="button"
                onClick={() => {
                  ctrl.openSettingsTab();
                  onClose();
                }}
                style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: palette.accent }}
              >
                <SfIcon name="info.circle" size={14} color={palette.accent} />
                <span>About Sid</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  ctrl.openSettingsTab();
                  onClose();
                }}
                style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: palette.accent }}
              >
                <SfIcon name="gearshape" size={14} color={palette.accent} />
                <span>Settings</span>
              </button>
            </div>
          </div>
        )}

        {page === 'bookmarks' && (
          <div>
            {subpageHeader('Bookmarks')}
            <MenuRow
              palette={palette}
              icon="menubar.rectangle"
              title="Show Bookmark Bar"
              chevron
              onClick={() => setPage('bookmarksBar')}
            />
            <div style={{ height: 1, background: palette.hairline, margin: '6px 0' }} />
            <div style={{ maxHeight: 300, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 2 }}>
              {flatBookmarkPages.map((bm) => (
                <MenuRow
                  key={bm.id}
                  palette={palette}
                  icon="star"
                  title={bm.title}
                  onClick={() => {
                    if (bm.url) ctrl.navigateTab(activeTab.id, bm.url);
                    onClose();
                  }}
                />
              ))}
            </div>
          </div>
        )}

        {page === 'bookmarksBar' && (
          <div>
            {subpageHeader('Show Bookmark Bar', 'bookmarks')}
            {(
              [
                { value: 'alwaysHide', label: 'Always Hide' },
                { value: 'alwaysShow', label: 'Always Show' },
                { value: 'onlyOnStartPage', label: 'Only Show on Start Page' },
              ] as Array<{ value: BookmarksBarVisibility; label: string }>
            ).map((opt) => (
              <button
                key={opt.value}
                type="button"
                onClick={() => {
                  ctrl.setBookmarksBarVisibility(opt.value);
                  onClose();
                }}
                style={{
                  width: '100%',
                  height: 32,
                  padding: '0 8px',
                  borderRadius: 10,
                  display: 'flex',
                  alignItems: 'center',
                  gap: 10,
                  fontSize: 13,
                  color: palette.ink,
                }}
              >
                <LivelyRadioMark picked={ctrl.bookmarksBarVisibility === opt.value} palette={palette} />
                <span>{opt.label}</span>
              </button>
            ))}
          </div>
        )}

        {page === 'history' && (
          <div>
            {subpageHeader('History')}
            <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              {[
                { title: 'sid0709/sid-browser · GitHub', url: 'https://github.com/sid0709/sid-browser' },
                { title: 'Lively Browser Shell v2.75 — Figma', url: 'https://figma.com/design/sid-lively-275/Browser-Chrome' },
                { title: 'Sloth — Wikipedia', url: 'https://en.wikipedia.org/wiki/Sloth' },
                { title: 'SID-266 · Lively Design System — Linear', url: 'https://linear.app/sid/issue/SID-266/lively-design-system' },
                { title: 'Show HN: Building a Native Browser Shell on CEF', url: 'https://news.ycombinator.com' },
              ].map((h) => (
                <MenuRow
                  key={h.url}
                  palette={palette}
                  icon="clock"
                  title={h.title}
                  onClick={() => {
                    ctrl.navigateTab(activeTab.id, h.url);
                    onClose();
                  }}
                />
              ))}
            </div>
          </div>
        )}

        {page === 'downloads' && (
          <div>
            {subpageHeader('Downloads')}
            <div style={{ padding: '12px 8px', fontSize: 12.5, color: palette.inkSecondary }}>
              Recent downloads from this profile appear here.
            </div>
          </div>
        )}

        {page === 'tab' && (
          <div>
            {subpageHeader('Tab')}
            <MenuRow
              palette={palette}
              icon="plus.square"
              title="Duplicate Tab"
              onClick={() => {
                ctrl.duplicateTab(activeTab.id);
                onClose();
              }}
            />
            <MenuRow
              palette={palette}
              icon={activeTab.isPinned ? 'pin.slash' : 'pin'}
              title={activeTab.isPinned ? 'Unpin Tab' : 'Pin Tab'}
              onClick={() => {
                ctrl.togglePinTab(activeTab.id);
                onClose();
              }}
            />
            <div style={{ height: 1, background: palette.hairline, margin: '6px 0' }} />
            {activeTab.groupId ? (
              <MenuRow
                palette={palette}
                icon="folder"
                title="Remove from Group"
                onClick={() => {
                  ctrl.removeTabFromGroup(activeTab.id);
                  onClose();
                }}
              />
            ) : (
              <MenuRow
                palette={palette}
                icon="folder"
                title="Add to New Group"
                onClick={() => {
                  ctrl.createGroupWithTab(activeTab.id);
                  onClose();
                }}
              />
            )}
            {ctrl.shownSplit && (
              <>
                <div style={{ height: 1, background: palette.hairline, margin: '6px 0' }} />
                <MenuRow palette={palette} icon="arrow.left.arrow.right" title="Swap Sides" onClick={() => { ctrl.swapSplit(); onClose(); }} />
                <MenuRow palette={palette} icon="rectangle.split.2x1" title="Close Split View" onClick={() => { ctrl.closeSplit(); onClose(); }} />
              </>
            )}
            <div style={{ height: 1, background: palette.hairline, margin: '6px 0' }} />
            <MenuRow
              palette={palette}
              icon="xmark"
              title="Close Tab"
              shortcut="⌘W"
              onClick={() => {
                ctrl.closeTab(activeTab.id);
                onClose();
              }}
            />
          </div>
        )}

        {page === 'extensions' && (
          <div>
            {subpageHeader('Extensions')}
            {ctrl.extensions.map((ext) => (
              <MenuRow
                key={ext.id}
                palette={palette}
                icon="puzzlepiece.extension"
                title={ext.name}
                trailing={
                  <span style={{ fontSize: 11, color: ext.pinned ? palette.accent : palette.inkTertiary }}>
                    {ext.pinned ? 'Pinned' : ''}
                  </span>
                }
                onClick={() => ctrl.togglePinExtension(ext.id)}
              />
            ))}
          </div>
        )}
      </div>
    </PopoverShell>
  );
}

function MenuTile({
  palette,
  label,
  icon,
  onClick,
}: {
  palette: Palette;
  label: string;
  icon: SfIconName;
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
        height: 62,
        borderRadius: 16,
        border: `1.2px solid ${palette.tint(hover ? 0.55 : 0.32)}`,
        background: hover ? palette.tint(0.08) : 'transparent',
        color: palette.accent,
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 6,
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <SfIcon name={icon} size={17} color={palette.accent} />
      <span style={{ fontSize: 11, fontWeight: 500 }}>{label}</span>
    </button>
  );
}

function RoundMiniBtn({
  palette,
  onClick,
  children,
}: {
  palette: Palette;
  onClick: () => void;
  children: ReactNode;
}) {
  const [hover, setHover] = useState(false);
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: 26,
        height: 26,
        borderRadius: '50%',
        background: hover ? palette.pressed : palette.card,
        border: `1px solid ${palette.hairline}`,
        color: palette.ink,
        display: 'grid',
        placeItems: 'center',
        transition: `background ${MOTION.hover}`,
      }}
    >
      {children}
    </button>
  );
}

// ============================================================
// 2. SiteInfoPanel — exact match to Screenshot 2 & AddressExtras.swift
// ============================================================
export function SiteInfoPopover({
  ctrl,
  tab,
  onClose,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
  onClose: () => void;
}) {
  const { palette } = ctrl;
  const [subpage, setSubpage] = useState<'main' | 'security' | 'cookies'>('main');
  const [thirdPartyCookies, setThirdPartyCookies] = useState(false);
  const host = getHostOfUrl(tab.url);
  const isSecure = tab.url.startsWith('https://');

  return (
    <PopoverShell palette={palette} width={340} align="left" caretOffset={12} onClose={onClose}>
      <div style={{ padding: '8px 0' }}>
        {!host ? (
          <>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: '2px 12px 6px 20px',
              }}
            >
              <span style={{ fontSize: 15, fontWeight: 600 }}>
                {tab.pageKind === 'start' ? "Sid's Start Page" : "A page of Sid's own"}
              </span>
              <ChromeIconButton palette={palette} size={26} onClick={onClose}>
                <SfIcon name="xmark" size={11} />
              </ChromeIconButton>
            </div>
            <div style={{ padding: '6px 20px', fontSize: 12, color: palette.inkTertiary, lineHeight: 1.45 }}>
              Sid&apos;s own pages aren&apos;t on the web: no connection, cookies or choices of a site are kept for them.
            </div>
          </>
        ) : subpage === 'main' ? (
          <>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                padding: '2px 12px 6px 20px',
              }}
            >
              <span style={{ fontSize: 15, fontWeight: 600, color: palette.ink }}>{host}</span>
              <ChromeIconButton palette={palette} size={26} onClick={onClose}>
                <SfIcon name="xmark" size={11} />
              </ChromeIconButton>
            </div>
            <SiteInfoRowBtn
              palette={palette}
              icon={isSecure ? 'lock' : 'exclamationmark.triangle'}
              title={isSecure ? 'Connection is secure' : 'Connection is not secure'}
              tint={isSecure ? undefined : palette.amber}
              trailing="chevron.right"
              onClick={() => setSubpage('security')}
            />
            <SiteInfoRowBtn
              palette={palette}
              icon="cookie"
              title="Cookies and site data"
              trailing="chevron.right"
              onClick={() => setSubpage('cookies')}
            />
            <SiteInfoRowBtn
              palette={palette}
              icon="gearshape"
              title="Site settings"
              trailing="arrow.up.forward.square"
              onClick={() => {
                ctrl.openSettingsTab();
                onClose();
              }}
            />
            <div style={{ height: 1, background: palette.hairline, margin: '4px 20px' }} />
            <SiteInfoRowBtn
              palette={palette}
              icon="info.circle"
              title="About this page"
              detail="Learn about its source and topic"
              trailing="arrow.up.forward.square"
              onClick={() => {
                ctrl.setAboutPageTabId(tab.id);
                onClose();
              }}
            />
          </>
        ) : subpage === 'security' ? (
          <>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '2px 12px 6px 12px' }}>
              <ChromeIconButton palette={palette} size={26} onClick={() => setSubpage('main')}>
                <SfIcon name="arrow.left" size={12} />
              </ChromeIconButton>
              <div style={{ flex: 1 }}>
                <div style={{ fontSize: 15, fontWeight: 600 }}>Security</div>
                <div style={{ fontSize: 12, color: palette.inkSecondary }}>{host}</div>
              </div>
              <ChromeIconButton palette={palette} size={26} onClick={onClose}>
                <SfIcon name="xmark" size={11} />
              </ChromeIconButton>
            </div>
            <div style={{ height: 1, background: palette.hairline, margin: '4px 0' }} />
            <div style={{ display: 'flex', gap: 14, padding: '10px 20px' }}>
              <SfIcon name="lock" size={15} color={palette.inkSecondary} style={{ marginTop: 2 }} />
              <div>
                <div style={{ fontSize: 13, fontWeight: 500, marginBottom: 4 }}>Connection is secure</div>
                <div style={{ fontSize: 12, color: palette.inkSecondary, lineHeight: 1.45 }}>
                  Your information (for example, passwords or credit card numbers) is private when it is sent to this site.
                </div>
              </div>
            </div>
            <SiteInfoRowBtn
              palette={palette}
              icon="doc.text"
              title="Certificate details"
              trailing="arrow.up.forward.square"
              onClick={onClose}
            />
          </>
        ) : (
          <>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '2px 12px 6px 12px' }}>
              <ChromeIconButton palette={palette} size={26} onClick={() => setSubpage('main')}>
                <SfIcon name="arrow.left" size={12} />
              </ChromeIconButton>
              <div style={{ flex: 1 }}>
                <div style={{ fontSize: 15, fontWeight: 600 }}>Cookies and site data</div>
                <div style={{ fontSize: 12, color: palette.inkSecondary }}>{host}</div>
              </div>
              <ChromeIconButton palette={palette} size={26} onClick={onClose}>
                <SfIcon name="xmark" size={11} />
              </ChromeIconButton>
            </div>
            <div style={{ height: 1, background: palette.hairline, margin: '4px 0' }} />
            <div style={{ padding: '10px 20px', fontSize: 12, color: palette.inkSecondary, lineHeight: 1.45 }}>
              Cookies and other site data are used to remember you, for example to sign you in or to personalize ads.
            </div>
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 14,
                padding: '6px 20px',
                minHeight: 40,
              }}
            >
              <SfIcon name="eye.slash" size={14} color={palette.inkSecondary} />
              <div style={{ flex: 1 }}>
                <div style={{ fontSize: 13 }}>Third-party cookies</div>
                <div style={{ fontSize: 11, color: palette.inkTertiary }}>
                  {thirdPartyCookies ? 'Allowed on this site' : 'Blocked'}
                </div>
              </div>
              <LivelySwitch
                checked={thirdPartyCookies}
                onChange={setThirdPartyCookies}
                palette={palette}
                small
              />
            </div>
          </>
        )}
      </div>
    </PopoverShell>
  );
}

function SiteInfoRowBtn({
  palette,
  icon,
  title,
  detail,
  tint,
  trailing,
  onClick,
}: {
  palette: Palette;
  icon: SfIconName;
  title: string;
  detail?: string;
  tint?: string;
  trailing?: SfIconName;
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
        width: '100%',
        minHeight: 40,
        padding: detail ? '6px 20px' : '0 20px',
        background: hover ? palette.hover : 'transparent',
        display: 'flex',
        alignItems: 'center',
        gap: 14,
        textAlign: 'left',
        transition: `background ${MOTION.hover}`,
      }}
    >
      <span style={{ width: 20, display: 'inline-flex', justifyContent: 'center', color: tint ?? palette.inkSecondary }}>
        <SfIcon name={icon} size={15} color={tint ?? palette.inkSecondary} />
      </span>
      <div style={{ flex: 1 }}>
        <div style={{ fontSize: 13, color: tint ?? palette.ink }}>{title}</div>
        {detail && <div style={{ fontSize: 11, color: palette.inkTertiary, marginTop: 1 }}>{detail}</div>}
      </div>
      {trailing && <SfIcon name={trailing} size={12} color={palette.inkTertiary} strokeWidth={2} />}
    </button>
  );
}

// ============================================================
// 3. ProfileMenu — exact match to Screenshot 3 & ProfileMenu.swift
// ============================================================
export function ProfileMenuPopover({
  ctrl,
  onClose,
}: {
  ctrl: BrowserController;
  onClose: () => void;
}) {
  const { palette, activeProfile, profiles } = ctrl;
  const currentTone = PROFILE_COLORS[activeProfile.colorIndex % PROFILE_COLORS.length].hex;

  return (
    <PopoverShell palette={palette} width={340} align="right" caretOffset={12} onClose={onClose}>
      <div style={{ padding: 12, display: 'flex', flexDirection: 'column', gap: 4 }}>
        {/* Header */}
        <div style={{ display: 'flex', alignItems: 'center', gap: 12, padding: '0 8px 4px' }}>
          <MoonMark phase={activeProfile.moonPhase} tone={currentTone} size={56} />
          <div style={{ flex: 1, minWidth: 0 }}>
            <div style={{ fontSize: 19, fontWeight: 700, color: palette.ink, lineHeight: 1.15 }}>
              {activeProfile.name}
            </div>
            <div style={{ fontSize: 11.5, color: palette.inkSecondary, marginTop: 2 }}>
              {activeProfile.isDefault ? 'The agent works in this profile' : "This window's profile"}
            </div>
          </div>
          <ChromeIconButton
            palette={palette}
            size={32}
            title="Edit this profile"
            onClick={() => {
              ctrl.setShowProfilesWindow(true);
              onClose();
            }}
          >
            <SfIcon name="pencil" size={14} />
          </ChromeIconButton>
        </div>

        <div style={{ height: 1, background: palette.hairline, margin: '4px 0' }} />

        <div
          style={{
            fontSize: 10.5,
            fontWeight: 600,
            letterSpacing: 1.5,
            color: palette.inkTertiary,
            padding: '4px 8px 2px',
          }}
        >
          OTHER PROFILES
        </div>

        {profiles
          .filter((p) => p.id !== activeProfile.id)
          .map((p) => {
            const tone = PROFILE_COLORS[p.colorIndex % PROFILE_COLORS.length].hex;
            return (
              <ProfileOtherRow
                key={p.id}
                palette={palette}
                name={p.name}
                phase={p.moonPhase}
                tone={tone}
                onClick={() => {
                  ctrl.switchProfile(p.id);
                  onClose();
                }}
              />
            );
          })}

        <MenuRow
          palette={palette}
          icon="plus"
          title="Add Profile…"
          onClick={() => {
            ctrl.addProfile();
            ctrl.setShowProfilesWindow(true);
            onClose();
          }}
        />
        <MenuRow
          palette={palette}
          icon="person.crop.square"
          title="Open Guest Window"
          onClick={() => {
            ctrl.openGuestMode();
            onClose();
          }}
        />

        <div style={{ height: 1, background: palette.hairline, margin: '4px 0' }} />

        <MenuRow
          palette={palette}
          icon="person.2"
          title="Manage Profiles…"
          onClick={() => {
            ctrl.setShowProfilesWindow(true);
            onClose();
          }}
        />
        <MenuRow
          palette={palette}
          icon="square.and.arrow.down"
          title="Import from Chrome or Safari…"
          onClick={() => {
            ctrl.setShowProfilesWindow(true);
            onClose();
          }}
        />
      </div>
    </PopoverShell>
  );
}

function ProfileOtherRow({
  palette,
  name,
  phase,
  tone,
  onClick,
}: {
  palette: Palette;
  name: string;
  phase: BrowserController['activeProfile']['moonPhase'];
  tone: string;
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
        width: '100%',
        padding: '4px 8px',
        borderRadius: 10,
        background: hover ? palette.hover : 'transparent',
        display: 'flex',
        alignItems: 'center',
        gap: 12,
        fontSize: 13.5,
        color: palette.ink,
        transition: `background ${MOTION.hover}`,
      }}
    >
      <MoonMark phase={phase} tone={tone} size={36} />
      <span>{name}</span>
    </button>
  );
}

// ============================================================
// 4. ShieldsPanel — exact match to Shields.swift
// ============================================================
export function ShieldsPopover({
  ctrl,
  tab,
  onClose,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
  onClose: () => void;
}) {
  const { palette } = ctrl;
  const host = getHostOfUrl(tab.url);
  const blocking = ctrl.isShieldsBlockingTab(tab);
  const blocked = tab.adsBlocked;
  const made = Math.max(tab.requestsMade, blocked);
  const share = made > 0 ? blocked / made : 0;

  return (
    <PopoverShell palette={palette} width={300} align="right" caretOffset={12} onClose={onClose}>
      <div style={{ padding: 16, display: 'flex', flexDirection: 'column', gap: 12 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <SfIcon name="shield.lefthalf.filled" size={16} color={palette.accent} />
          <span style={{ fontSize: 15, fontWeight: 600 }}>Shields</span>
        </div>

        {host ? (
          <>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 10 }}>
              <div>
                <div style={{ fontSize: 13, fontWeight: 500 }}>Block ads and trackers</div>
                <div style={{ fontSize: 12, color: palette.inkSecondary }}>on {host}</div>
              </div>
              <LivelySwitch
                checked={blocking}
                onChange={() => ctrl.toggleShieldsForHost(host)}
                palette={palette}
              />
            </div>

            {blocking && (
              <div
                style={{
                  padding: 12,
                  borderRadius: 12,
                  background: palette.isDark ? 'rgba(255,255,255,0.05)' : 'rgba(0,0,0,0.04)',
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 8,
                }}
              >
                <div style={{ display: 'flex', alignItems: 'baseline', gap: 8 }}>
                  <span
                    style={{
                      fontSize: 28,
                      fontWeight: 600,
                      fontVariantNumeric: 'tabular-nums',
                      color: blocked > 0 ? palette.mint : palette.ink,
                      lineHeight: 1,
                    }}
                  >
                    {blocked}
                  </span>
                  <span style={{ fontSize: 12, color: palette.inkSecondary }}>
                    {blocked === 1 ? 'ad or tracker blocked' : 'ads and trackers blocked'}
                  </span>
                </div>
                <div style={{ height: 4, borderRadius: 999, background: palette.hairline, overflow: 'hidden' }}>
                  <div style={{ width: `${Math.round(share * 100)}%`, height: '100%', background: palette.mint }} />
                </div>
                <div style={{ fontSize: 12, color: palette.inkSecondary, fontVariantNumeric: 'tabular-nums' }}>
                  {made > 0
                    ? `${blocked} of ${made} requests on this page (${Math.round(share * 100)}%)`
                    : 'No requests on this page yet'}
                </div>
              </div>
            )}
          </>
        ) : (
          <div style={{ fontSize: 12, color: palette.inkSecondary }}>Nothing to block on this page.</div>
        )}

        <div style={{ height: 1, background: palette.hairline }} />
        <MenuRow
          palette={palette}
          icon="gearshape"
          title="Shields Settings…"
          onClick={() => {
            ctrl.openSettingsTab();
            onClose();
          }}
        />
      </div>
    </PopoverShell>
  );
}

// ============================================================
// 5. ExtensionsList — exact match to ExtensionToolbar.swift
// ============================================================
export function ExtensionsPopover({
  ctrl,
  onClose,
}: {
  ctrl: BrowserController;
  onClose: () => void;
}) {
  const { palette, extensions } = ctrl;
  return (
    <PopoverShell palette={palette} width={360} align="right" caretOffset={12} onClose={onClose}>
      <div style={{ padding: 12, display: 'flex', flexDirection: 'column', gap: 8 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '0 4px' }}>
          <span style={{ fontSize: 15, fontWeight: 600 }}>Extensions</span>
          <span
            style={{
              fontSize: 11,
              fontWeight: 600,
              color: palette.inkSecondary,
              background: palette.hover,
              padding: '0 8px',
              height: 20,
              borderRadius: 999,
              display: 'inline-flex',
              alignItems: 'center',
            }}
          >
            {extensions.length}
          </span>
        </div>

        <div
          style={{
            fontSize: 10.5,
            fontWeight: 600,
            letterSpacing: 1.5,
            color: palette.inkTertiary,
            padding: '4px 4px 0',
          }}
        >
          INSTALLED
        </div>

        {extensions.map((ext) => (
          <div
            key={ext.id}
            style={{
              height: 38,
              padding: '0 4px',
              display: 'flex',
              alignItems: 'center',
              gap: 8,
            }}
          >
            <div
              style={{
                width: 32,
                height: 32,
                borderRadius: '50%',
                background: palette.raised,
                border: `1px solid ${palette.hairline}`,
                display: 'grid',
                placeItems: 'center',
              }}
            >
              <span
                style={{
                  width: 18,
                  height: 18,
                  borderRadius: 5,
                  background: ext.color,
                  color: '#FFFFFF',
                  fontSize: 9.5,
                  fontWeight: 700,
                  display: 'grid',
                  placeItems: 'center',
                }}
              >
                {ext.shortLabel}
              </span>
            </div>
            <span style={{ flex: 1, fontSize: 13, color: palette.ink }}>{ext.name}</span>
            <ChromeIconButton
              palette={palette}
              size={26}
              title={ext.pinned ? 'Unpin from toolbar' : 'Pin to toolbar'}
              onClick={() => ctrl.togglePinExtension(ext.id)}
            >
              <SfIcon
                name={ext.pinned ? 'pin.fill' : 'pin'}
                size={12}
                color={ext.pinned ? palette.accent : palette.inkSecondary}
              />
            </ChromeIconButton>
          </div>
        ))}

        <div style={{ height: 1, background: palette.hairline }} />
        <MenuRow palette={palette} icon="bag" title="Chrome Web Store" onClick={onClose} />
        <MenuRow palette={palette} icon="gearshape" title="Manage Extensions" onClick={onClose} />
        <MenuRow palette={palette} icon="command" title="Keyboard Shortcuts" onClick={onClose} />
      </div>
    </PopoverShell>
  );
}

// ============================================================
// 6. WorkspaceList — exact match to Workspaces.swift
// ============================================================
export function WorkspaceListPopover({
  ctrl,
  onClose,
}: {
  ctrl: BrowserController;
  onClose: () => void;
}) {
  const { palette, workspaces, activeWorkspaceId } = ctrl;
  return (
    <PopoverShell palette={palette} width={300} align="left" caretOffset={18} onClose={onClose}>
      <div style={{ padding: 8, display: 'flex', flexDirection: 'column', gap: 2 }}>
        <div
          style={{
            fontSize: 11.5,
            fontWeight: 600,
            color: palette.inkSecondary,
            padding: '6px 10px 4px',
          }}
        >
          Workspaces
        </div>
        {workspaces.map((ws, idx) => {
          const shown = ws.id === activeWorkspaceId;
          const count = ctrl.ownTabsOfWorkspace(ws.id).length;
          const working = ctrl.agentWorksInWorkspace(ws.id);
          return (
            <WorkspaceListRow
              key={ws.id}
              palette={palette}
              ws={ws}
              number={idx + 1}
              shown={shown}
              count={count}
              working={working}
              onClick={() => {
                ctrl.showWorkspace(ws.id);
                onClose();
              }}
            />
          );
        })}

        <div style={{ height: 1, background: palette.hairline, margin: '4px 6px' }} />

        <button
          type="button"
          onClick={() => {
            ctrl.beginNewWorkspace();
            onClose();
          }}
          style={{
            width: '100%',
            height: 34,
            padding: '0 8px',
            borderRadius: 10,
            display: 'flex',
            alignItems: 'center',
            gap: 10,
            fontSize: 13,
            color: palette.ink,
          }}
        >
          <span
            style={{
              width: 26,
              height: 26,
              borderRadius: 8,
              border: `1.5px dashed ${palette.outline}`,
              display: 'grid',
              placeItems: 'center',
              color: palette.inkSecondary,
            }}
          >
            <SfIcon name="plus" size={11} strokeWidth={2.2} />
          </span>
          <span>New Workspace…</span>
        </button>

        <button
          type="button"
          onClick={() => {
            ctrl.beginEditingWorkspace(ctrl.activeWorkspace);
            onClose();
          }}
          style={{
            width: '100%',
            height: 34,
            padding: '0 8px',
            borderRadius: 10,
            display: 'flex',
            alignItems: 'center',
            gap: 10,
            fontSize: 13,
            color: palette.ink,
          }}
        >
          <span style={{ width: 26, height: 26, display: 'grid', placeItems: 'center', color: palette.inkSecondary }}>
            <SfIcon name="pencil" size={13} />
          </span>
          <span>Edit Workspace…</span>
        </button>
      </div>
    </PopoverShell>
  );
}

function WorkspaceListRow({
  palette,
  ws,
  number,
  shown,
  count,
  working,
  onClick,
}: {
  palette: Palette;
  ws: BrowserController['activeWorkspace'];
  number: number;
  shown: boolean;
  count: number;
  working: boolean;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  const caption = `${count === 1 ? '1 tab' : `${count} tabs`}${working ? ' · Sid is working' : ''}`;
  return (
    <button
      type="button"
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        width: '100%',
        height: 46,
        padding: '0 10px',
        borderRadius: 10,
        background: shown || hover ? palette.hover : 'transparent',
        display: 'flex',
        alignItems: 'center',
        gap: 10,
        textAlign: 'left',
        transition: `background ${MOTION.hover}`,
      }}
    >
      <div style={{ position: 'relative' }}>
        <WorkspaceGlyphBadge workspace={ws} size={26} />
        {working && (
          <span
            style={{
              position: 'absolute',
              top: -3,
              right: -3,
              width: 10,
              height: 10,
              borderRadius: '50%',
              background: palette.accent,
              border: `2px solid ${palette.raised}`,
            }}
          />
        )}
      </div>
      <div style={{ flex: 1, minWidth: 0 }}>
        <div style={{ fontSize: 13.5, fontWeight: 600, color: palette.ink, lineHeight: 1.2 }}>{ws.name}</div>
        <div style={{ fontSize: 12, color: palette.inkSecondary }}>{caption}</div>
      </div>
      {number <= 9 && <span style={{ fontSize: 12, color: palette.inkSecondary }}>⌃{number}</span>}
      <span style={{ width: 14, display: 'inline-flex', justifyContent: 'center' }}>
        {shown && <SfIcon name="checkmark" size={12} color={WORKSPACE_COLORS[ws.color].hex} strokeWidth={2.5} />}
      </span>
    </button>
  );
}

// ============================================================
// 7. WorkspaceEditorModal — exact match to Workspaces.swift (400px sheet)
// ============================================================
export function WorkspaceEditorModal({
  ctrl,
  draft,
}: {
  ctrl: BrowserController;
  draft: WorkspaceDraft;
}) {
  const { palette } = ctrl;
  const [local, setLocal] = useState<WorkspaceDraft>(draft);
  const [focused, setFocused] = useState(false);
  const isNew = local.editingId === null;
  const trimmed = local.name.trim();

  return (
    <div
      onMouseDown={() => ctrl.setEditingWorkspace(null)}
      style={{
        position: 'absolute',
        inset: 0,
        zIndex: 110,
        background: palette.isDark ? 'rgba(0,0,0,0.48)' : 'rgba(0,0,0,0.18)',
        display: 'grid',
        placeItems: 'center',
      }}
    >
      <div
        className="sid-popover-enter"
        onMouseDown={(e) => e.stopPropagation()}
        style={{
          width: 400,
          padding: 22,
          borderRadius: 18,
          background: palette.raised,
          border: `1px solid ${palette.outline}`,
          boxShadow: palette.popoverShadow,
          display: 'flex',
          flexDirection: 'column',
          gap: 16,
          color: palette.ink,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <WorkspaceGlyphBadge
            workspace={{ id: 'draft', name: local.name, glyph: local.glyph, color: local.color }}
            size={34}
          />
          <span style={{ fontSize: 17, fontWeight: 700 }}>{isNew ? 'New Workspace' : 'Edit Workspace'}</span>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <span style={{ fontSize: 12.5, fontWeight: 600 }}>Name</span>
          <input
            autoFocus
            value={local.name}
            onChange={(e) => setLocal({ ...local, name: e.target.value })}
            onFocus={() => setFocused(true)}
            onBlur={() => setFocused(false)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && trimmed) ctrl.saveWorkspaceDraft(local);
              if (e.key === 'Escape') ctrl.setEditingWorkspace(null);
            }}
            style={{
              height: 38,
              padding: '0 12px',
              borderRadius: 10,
              background: palette.card,
              border: `${focused ? 1.5 : 1}px solid ${focused ? palette.accent : palette.outline}`,
              boxShadow: focused ? `0 0 0 3px ${palette.tint(0.18)}` : 'none',
              color: palette.ink,
              fontSize: 14,
              outline: 'none',
            }}
          />
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <span style={{ fontSize: 12.5, fontWeight: 600 }}>Glyph</span>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(6, 1fr)', gap: 6 }}>
            {WORKSPACE_GLYPHS.map((g) => {
              const chosen = g === local.glyph;
              const hex = WORKSPACE_COLORS[local.color].hex;
              return (
                <button
                  key={g}
                  type="button"
                  onClick={() => setLocal({ ...local, glyph: g })}
                  style={{
                    height: 34,
                    borderRadius: 9,
                    background: chosen ? palette.raised : palette.hover,
                    border: chosen ? `2px solid ${hex}` : '2px solid transparent',
                    display: 'grid',
                    placeItems: 'center',
                  }}
                >
                  <WorkspaceGlyphIcon name={g} size={15} color={chosen ? hex : palette.ink} />
                </button>
              );
            })}
          </div>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <span style={{ fontSize: 12.5, fontWeight: 600 }}>Color</span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            {WORKSPACE_COLOR_ORDER.map((c) => {
              const hex = WORKSPACE_COLORS[c].hex;
              const chosen = c === local.color;
              return (
                <button
                  key={c}
                  type="button"
                  title={WORKSPACE_COLORS[c].name}
                  onClick={() => setLocal({ ...local, color: c })}
                  style={{
                    width: 24,
                    height: 24,
                    borderRadius: '50%',
                    background: hex,
                    boxShadow: chosen ? `0 0 0 2px ${palette.raised}, 0 0 0 4px ${hex}` : 'none',
                  }}
                />
              );
            })}
          </div>
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginTop: 4 }}>
          {!isNew && ctrl.hasWorkspaces && (
            <button
              type="button"
              onClick={() => local.editingId && ctrl.deleteWorkspace(local.editingId)}
              style={{ fontSize: 13, fontWeight: 500, color: '#C53030' }}
            >
              Delete Workspace
            </button>
          )}
          <div style={{ flex: 1 }} />
          <button
            type="button"
            onClick={() => ctrl.setEditingWorkspace(null)}
            style={{ fontSize: 13.5, fontWeight: 600, color: palette.ink, padding: '0 12px', height: 34 }}
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={!trimmed}
            onClick={() => ctrl.saveWorkspaceDraft(local)}
            style={{
              height: 34,
              padding: '0 16px',
              borderRadius: 999,
              background: palette.accentFill,
              color: palette.onAccentFill,
              fontSize: 13.5,
              fontWeight: 600,
              opacity: trimmed ? 1 : 0.5,
              boxShadow: trimmed ? palette.buttonLiftAccent : 'none',
            }}
          >
            {isNew ? 'Create Workspace' : 'Done'}
          </button>
        </div>
      </div>
    </div>
  );
}

// ============================================================
// 8. WorkspaceHoldBanner — exact match to Workspaces.swift:1298
// ============================================================
export function WorkspaceHoldBanner({ ctrl }: { ctrl: BrowserController }) {
  const { palette, workspaceHold, workspaces } = ctrl;
  if (!workspaceHold) return null;
  const workingName = workspaces.find((w) => w.id === workspaceHold.workingWorkspaceId)?.name ?? 'Main';

  return (
    <div
      className="sid-banner-enter"
      style={{
        position: 'absolute',
        left: '50%',
        bottom: 28,
        transform: 'translateX(-50%)',
        zIndex: 95,
        maxWidth: 560,
        width: 'calc(100% - 48px)',
        padding: '12px 10px 12px 16px',
        borderRadius: 14,
        background: palette.raised,
        border: `1px solid ${palette.hairline}`,
        boxShadow: palette.isDark ? '0 8px 32px rgba(0,0,0,0.45)' : '0 8px 28px rgba(0,0,0,0.14)',
        display: 'flex',
        alignItems: 'center',
        gap: 12,
      }}
    >
      <SidGlyph size={20} color={palette.accent} />
      <div style={{ flex: 1, minWidth: 0 }}>
        <div style={{ fontSize: 13, fontWeight: 600, color: palette.ink }}>Sid is working in {workingName}</div>
        <div style={{ fontSize: 12.5, color: palette.inkSecondary }}>
          Its page stays drawn and the run goes on while you are in another workspace.
        </div>
      </div>
      <button
        type="button"
        onClick={() => ctrl.setWorkspaceHold(null)}
        style={{
          height: 30,
          padding: '0 12px',
          borderRadius: 999,
          background: palette.hover,
          color: palette.ink,
          fontSize: 12.5,
          fontWeight: 600,
          flexShrink: 0,
        }}
      >
        Stay
      </button>
      <button
        type="button"
        onClick={() => ctrl.showWorkspace(workspaceHold.targetWorkspaceId, true)}
        style={{
          height: 30,
          padding: '0 12px',
          borderRadius: 999,
          background: palette.accentFill,
          color: palette.onAccentFill,
          fontSize: 12.5,
          fontWeight: 600,
          flexShrink: 0,
        }}
      >
        Switch Anyway
      </button>
    </div>
  );
}

// ============================================================
// 9. TabHoverCard — exact 260px card from TabExtras.swift
// ============================================================
export function TabHoverCard({
  tab,
  palette,
  isDriven,
  x,
  y,
}: {
  tab: BrowserTab;
  palette: Palette;
  isDriven: boolean;
  x: number;
  y: number;
}) {
  const host = tab.pageKind === 'start' ? 'Start Page' : getHostOfUrl(tab.url) || tab.url;
  return (
    <div
      style={{
        position: 'fixed',
        left: x,
        top: y,
        zIndex: 120,
        width: 260,
        padding: '10px 12px',
        borderRadius: 10,
        background: palette.raised,
        border: `1px solid ${palette.hairline}`,
        boxShadow: palette.popoverShadow,
        pointerEvents: 'none',
        display: 'flex',
        flexDirection: 'column',
        gap: 4,
      }}
    >
      <div
        style={{
          fontSize: 13,
          fontWeight: 500,
          color: palette.ink,
          display: '-webkit-box',
          WebkitLineClamp: 2,
          WebkitBoxOrient: 'vertical',
          overflow: 'hidden',
        }}
      >
        {tab.title}
      </div>
      <div style={{ fontSize: 11, color: palette.inkSecondary, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
        {host}
      </div>
      {isDriven && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 5, fontSize: 11, color: palette.accent, marginTop: 2 }}>
          <SidGlyph size={12} color={palette.accent} />
          <span>The agent is working in this tab</span>
        </div>
      )}
      {tab.isAudible && !tab.isMuted && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 5, fontSize: 11, color: palette.inkTertiary }}>
          <SfIcon name="speaker.wave.2" size={11} />
          <span>Playing sound</span>
        </div>
      )}
      {tab.isAsleep && (
        <div style={{ display: 'flex', alignItems: 'center', gap: 5, fontSize: 11, color: palette.inkTertiary }}>
          <SfIcon name="moon.zzz" size={11} />
          <span>Asleep to save memory</span>
        </div>
      )}
      <div style={{ display: 'flex', alignItems: 'center', gap: 5, fontSize: 11, color: palette.inkTertiary, marginTop: 2 }}>
        <SfIcon name="memorychip" size={11} />
        <span>Memory usage: {tab.memoryMb} MB</span>
      </div>
    </div>
  );
}

// ============================================================
// 10. TabContextMenu — right-click menu on any tab
// ============================================================
export function TabContextMenuOverlay({
  ctrl,
  tab,
  x,
  y,
  onClose,
}: {
  ctrl: BrowserController;
  tab: BrowserTab;
  x: number;
  y: number;
  onClose: () => void;
}) {
  const { palette } = ctrl;
  const inSplit = ctrl.split && (ctrl.split.left === tab.id || ctrl.split.right === tab.id);
  const clampedX = Math.min(x, window.innerWidth - 245);
  const clampedY = Math.min(y, window.innerHeight - 360);

  return (
    <div onMouseDown={onClose} style={{ position: 'fixed', inset: 0, zIndex: 130 }}>
      <div
        className="sid-popover-enter"
        onMouseDown={(e) => e.stopPropagation()}
        style={{
          position: 'fixed',
          left: clampedX,
          top: clampedY,
          width: 232,
          padding: 6,
          borderRadius: 14,
          background: palette.raised,
          border: `1px solid ${palette.outline}`,
          boxShadow: palette.popoverShadow,
          display: 'flex',
          flexDirection: 'column',
          gap: 1,
        }}
      >
        <MenuRow
          palette={palette}
          title={ctrl.verticalLayout ? 'New Tab Below' : 'New Tab to the Right'}
          onClick={() => {
            ctrl.openNewTab('sid://start', { afterTabId: tab.id });
            onClose();
          }}
        />
        {inSplit ? (
          <>
            <MenuRow palette={palette} title="Swap Sides" onClick={() => { ctrl.swapSplit(); onClose(); }} />
            <MenuRow palette={palette} title="Close Split View" onClick={() => { ctrl.closeSplit(); onClose(); }} />
          </>
        ) : tab.id === ctrl.activeTabId ? (
          <MenuRow palette={palette} title="Add Tab to New Split View" onClick={() => { ctrl.addTabToNewSplit(); onClose(); }} />
        ) : (
          <MenuRow palette={palette} title="New Split View with Current Tab" onClick={() => { ctrl.splitWithTab(tab.id); onClose(); }} />
        )}

        {tab.groupId ? (
          <MenuRow palette={palette} title="Remove from Group" onClick={() => { ctrl.removeTabFromGroup(tab.id); onClose(); }} />
        ) : (
          <MenuRow palette={palette} title="Add Tab to New Group" onClick={() => { ctrl.createGroupWithTab(tab.id); onClose(); }} />
        )}

        {ctrl.hasWorkspaces && (
          <>
            <div style={{ height: 1, background: palette.hairline, margin: '4px 6px' }} />
            <div style={{ fontSize: 10.5, fontWeight: 600, color: palette.inkTertiary, padding: '3px 8px' }}>
              MOVE TO WORKSPACE
            </div>
            {ctrl.workspaces
              .filter((w) => w.id !== tab.workspaceId || tab.isPinned)
              .map((w) => (
                <MenuRow
                  key={w.id}
                  palette={palette}
                  title={w.name}
                  onClick={() => {
                    ctrl.moveTabToWorkspace(tab.id, w.id);
                    onClose();
                  }}
                />
              ))}
          </>
        )}

        <div style={{ height: 1, background: palette.hairline, margin: '4px 6px' }} />
        <MenuRow palette={palette} title="Reload" shortcut="⌘R" onClick={() => { ctrl.reloadTab(tab.id); onClose(); }} />
        <MenuRow palette={palette} title="Duplicate" onClick={() => { ctrl.duplicateTab(tab.id); onClose(); }} />
        <MenuRow palette={palette} title={tab.isPinned ? 'Unpin' : 'Pin'} onClick={() => { ctrl.togglePinTab(tab.id); onClose(); }} />
        <MenuRow palette={palette} title={tab.isMuted ? 'Unmute Tab' : 'Mute Tab'} onClick={() => { ctrl.toggleMuteTab(tab.id); onClose(); }} />

        <div style={{ height: 1, background: palette.hairline, margin: '4px 6px' }} />
        <MenuRow
          palette={palette}
          title={ctrl.verticalLayout ? 'Show Tabs Horizontally' : 'Show Tabs Vertically'}
          onClick={() => {
            ctrl.setVerticalLayout((v) => !v);
            onClose();
          }}
        />
        <div style={{ height: 1, background: palette.hairline, margin: '4px 6px' }} />
        <MenuRow palette={palette} title="Close" shortcut="⌘W" onClick={() => { ctrl.closeTab(tab.id); onClose(); }} />
      </div>
    </div>
  );
}

// Re-export GROUP_COLORS for group menus
export { GROUP_COLORS, SiteFavicon };
