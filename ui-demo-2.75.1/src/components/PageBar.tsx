import { useEffect, useRef, useState } from 'react';
import { PROFILE_COLORS, type Palette } from '../theme/palette';
import { MOTION, WINDOW_CHROME } from '../theme/tokens';
import { getHostOfUrl, getPathDisplay, type BrowserController } from '../state/useBrowserState';
import { MoonMark, SfIcon, SidGlyph } from './Icons';
import { ChromeIconButton, IncognitoBadge, TrafficLights } from './WindowControls';
import {
  BrowserMenuPopover,
  ExtensionsPopover,
  ProfileMenuPopover,
  ShieldsPopover,
  SiteInfoPopover,
} from './Popovers';

export function PageBar({
  ctrl,
  showsWindowControls,
  leadingInset,
  trailingInset,
  addressMaxWidth,
  incognitoBadgeInTrailing = false,
}: {
  ctrl: BrowserController;
  showsWindowControls: boolean;
  leadingInset: number;
  trailingInset: number;
  addressMaxWidth: number;
  incognitoBadgeInTrailing?: boolean;
}) {
  const { palette, activeTab, activeProfile } = ctrl;
  const [openMenu, setOpenMenu] = useState<'none' | 'extensions' | 'shields' | 'profile' | 'more'>('none');

  const blocking = ctrl.isShieldsBlockingTab(activeTab);
  const profileTone = PROFILE_COLORS[activeProfile.colorIndex % PROFILE_COLORS.length].hex;
  const pinnedExtensions = ctrl.extensions.filter((e) => e.pinned);

  return (
    <div
      style={{
        height: WINDOW_CHROME.pageBarHeight,
        display: 'grid',
        gridTemplateColumns: '1fr auto 1fr',
        alignItems: 'center',
        paddingLeft: leadingInset,
        paddingRight: trailingInset,
        gap: 12,
        flexShrink: 0,
        position: 'relative',
        zIndex: 40,
      }}
    >
      {/* Leading Controls */}
      <div style={{ display: 'flex', alignItems: 'center', gap: 2, minWidth: 0 }}>
        {showsWindowControls && (
          <>
            <TrafficLights
              headerHeight={WINDOW_CHROME.pageBarHeight}
              isFullScreen={ctrl.isFullScreen}
              onExitFullScreen={() => ctrl.setIsFullScreen(false)}
              onToggleFullScreen={() => ctrl.setIsFullScreen((v) => !v)}
              palette={palette}
            />
            <ChromeIconButton
              palette={palette}
              size={34}
              strong
              title="Show the sidebar (⌃⌘S)"
              onClick={() => ctrl.setSidebarHidden(false)}
            >
              <SfIcon name="sidebar.left" size={15} />
            </ChromeIconButton>
            {ctrl.isIncognito && <IncognitoBadge palette={palette} compact guest={ctrl.isGuest} />}
            <div style={{ width: 6 }} />
          </>
        )}

        <ChromeIconButton
          palette={palette}
          size={34}
          strong
          disabled={!activeTab.canGoBack}
          title="Back (⌘[)"
          onClick={() => ctrl.goBack(activeTab.id)}
        >
          <SfIcon name="chevron.left" size={15} />
        </ChromeIconButton>

        <ChromeIconButton
          palette={palette}
          size={34}
          strong
          disabled={!activeTab.canGoForward}
          title="Forward (⌘])"
          onClick={() => ctrl.goForward(activeTab.id)}
        >
          <SfIcon name="chevron.right" size={15} />
        </ChromeIconButton>

        <ChromeIconButton
          palette={palette}
          size={34}
          strong
          title={activeTab.isLoading ? 'Stop (esc)' : 'Reload (⌘R)'}
          onClick={() => ctrl.reloadTab(activeTab.id)}
        >
          <SfIcon name={activeTab.isLoading ? 'xmark' : 'arrow.clockwise'} size={15} />
        </ChromeIconButton>

        {ctrl.showHomeButton && (
          <ChromeIconButton
            palette={palette}
            size={34}
            strong
            title="Home"
            onClick={() => ctrl.navigateTab(activeTab.id, 'sid://start')}
          >
            <SfIcon name="house" size={15} />
          </ChromeIconButton>
        )}
      </div>

      {/* Center Address Pill */}
      <div style={{ width: `min(${addressMaxWidth}px, 46vw)`, minWidth: 260 }}>
        <AddressField ctrl={ctrl} />
      </div>

      {/* Trailing Controls (Lively bare 34px round buttons, 2px apart) */}
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'flex-end', gap: 2 }}>
        {/* Pinned extensions */}
        {pinnedExtensions.map((ext) => (
          <ChromeIconButton key={ext.id} palette={palette} size={34} strong title={ext.name}>
            <span
              style={{
                position: 'relative',
                width: 18,
                height: 18,
                borderRadius: 5,
                background: ext.color,
                color: '#FFFFFF',
                fontSize: 9,
                fontWeight: 700,
                display: 'grid',
                placeItems: 'center',
              }}
            >
              {ext.shortLabel}
            </span>
          </ChromeIconButton>
        ))}

        {/* Extensions puzzle button */}
        <div style={{ position: 'relative' }}>
          <ChromeIconButton
            palette={palette}
            size={34}
            strong
            active={openMenu === 'extensions'}
            title="Extensions"
            onClick={() => setOpenMenu((m) => (m === 'extensions' ? 'none' : 'extensions'))}
          >
            <SfIcon name="puzzlepiece.extension" size={16} />
          </ChromeIconButton>
          {openMenu === 'extensions' && <ExtensionsPopover ctrl={ctrl} onClose={() => setOpenMenu('none')} />}
        </div>

        {/* Shields button */}
        <div style={{ position: 'relative' }}>
          <ChromeIconButton
            palette={palette}
            size={34}
            strong
            active={openMenu === 'shields'}
            title={blocking ? 'Ads and trackers are blocked on this site' : 'Ads and trackers are not blocked here'}
            onClick={() => setOpenMenu((m) => (m === 'shields' ? 'none' : 'shields'))}
          >
            <SfIcon
              name={blocking ? 'checkmark.shield' : 'shield.slash'}
              size={16}
              color={blocking ? palette.ink : palette.inkTertiary}
            />
          </ChromeIconButton>
          {openMenu === 'shields' && (
            <ShieldsPopover ctrl={ctrl} tab={activeTab} onClose={() => setOpenMenu('none')} />
          )}
        </div>

        {/* Profile MoonMark button OR compact Incognito badge */}
        {!ctrl.isIncognito ? (
          <div style={{ position: 'relative' }}>
            <ChromeIconButton
              palette={palette}
              size={34}
              strong
              active={openMenu === 'profile'}
              title={`${activeProfile.name}: switch profiles, or manage them`}
              onClick={() => setOpenMenu((m) => (m === 'profile' ? 'none' : 'profile'))}
            >
              <MoonMark phase={activeProfile.moonPhase} tone={profileTone} size={22} />
            </ChromeIconButton>
            {openMenu === 'profile' && <ProfileMenuPopover ctrl={ctrl} onClose={() => setOpenMenu('none')} />}
          </div>
        ) : incognitoBadgeInTrailing ? (
          <div style={{ padding: '0 4px' }}>
            <IncognitoBadge palette={palette} compact guest={ctrl.isGuest} />
          </div>
        ) : null}

        {/* More ⋮ menu button */}
        <div style={{ position: 'relative' }}>
          <ChromeIconButton
            palette={palette}
            size={34}
            strong
            active={openMenu === 'more'}
            title="More"
            onClick={() => setOpenMenu((m) => (m === 'more' ? 'none' : 'more'))}
          >
            <SfIcon name="ellipsis.vertical" size={16} />
          </ChromeIconButton>
          {openMenu === 'more' && <BrowserMenuPopover ctrl={ctrl} onClose={() => setOpenMenu('none')} />}
        </div>
      </div>
    </div>
  );
}

// ============================================================
// AddressField — 44px Lively capsule with AskCapsule at right end
// ============================================================
function AddressField({ ctrl }: { ctrl: BrowserController }) {
  const { palette, activeTab } = ctrl;
  const [hover, setHover] = useState(false);
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState('');
  const [copied, setCopied] = useState(false);
  const [siteInfoOpen, setSiteInfoOpen] = useState(false);
  const [siteChipHover, setSiteChipHover] = useState(false);
  const [selectedIdx, setSelectedIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isStart = activeTab.pageKind === 'start';
  const isSidPage = activeTab.url.startsWith('sid://');
  const host = getHostOfUrl(activeTab.url);
  const pathText = getPathDisplay(activeTab.url);
  const isBookmarked = ctrl.isUrlBookmarked(activeTab.url);
  const asksHere = !ctrl.showAgent;

  // Trigger editing on ⌘L
  useEffect(() => {
    if (ctrl.addressEditTrigger === 0) return;
    setText(isStart ? '' : activeTab.url);
    setEditing(true);
    setSelectedIdx(0);
    window.setTimeout(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    }, 10);
  }, [ctrl.addressEditTrigger, isStart, activeTab.url]);

  const suggestions = editing && text.trim().length > 0 ? buildQuickSuggestions(text, ctrl) : [];

  const beginEdit = () => {
    setText(isStart ? '' : activeTab.url);
    setEditing(true);
    setSelectedIdx(0);
    window.setTimeout(() => {
      inputRef.current?.focus();
      inputRef.current?.select();
    }, 10);
  };

  const commit = (overrideUrl?: string) => {
    const val = (overrideUrl ?? text).trim();
    setEditing(false);
    if (val) ctrl.navigateTab(activeTab.id, val);
  };

  return (
    <div style={{ position: 'relative', width: '100%' }}>
      <div
        onMouseEnter={() => setHover(true)}
        onMouseLeave={() => setHover(false)}
        onClick={() => {
          if (!editing) beginEdit();
        }}
        style={{
          height: WINDOW_CHROME.addressHeight,
          borderRadius: WINDOW_CHROME.addressHeight / 2,
          paddingLeft: 6,
          paddingRight: asksHere ? 5 : 10,
          background: editing ? palette.raised : palette.card,
          border: `${editing ? 1.5 : 1}px solid ${editing ? palette.accent : palette.outline}`,
          boxShadow: editing
            ? `0 0 0 3px ${palette.tint(palette.isDark ? 0.2 : 0.18)}`
            : hover
              ? palette.addressLiftHover
              : palette.addressLiftRest,
          display: 'flex',
          alignItems: 'center',
          gap: 8,
          cursor: editing ? 'text' : 'pointer',
          transition: `box-shadow ${MOTION.hover}, border-color ${MOTION.hover}, background ${MOTION.hover}`,
        }}
      >
        {editing ? (
          <div style={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'center', gap: 7 }}>
            <span style={{ width: 32, height: 32, display: 'grid', placeItems: 'center', color: palette.ink, flexShrink: 0 }}>
              <SfIcon name="magnifyingglass" size={14} strokeWidth={2.1} />
            </span>
            <input
              ref={inputRef}
              value={text}
              placeholder="Search or enter address"
              onChange={(e) => {
                setText(e.target.value);
                setSelectedIdx(0);
              }}
              onBlur={() => {
                window.setTimeout(() => setEditing(false), 140);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Escape') {
                  setEditing(false);
                } else if (e.key === 'ArrowDown' && suggestions.length > 0) {
                  e.preventDefault();
                  setSelectedIdx((i) => (i + 1) % suggestions.length);
                } else if (e.key === 'ArrowUp' && suggestions.length > 0) {
                  e.preventDefault();
                  setSelectedIdx((i) => (i - 1 + suggestions.length) % suggestions.length);
                } else if (e.key === 'Enter') {
                  e.preventDefault();
                  const picked = suggestions[selectedIdx];
                  if (picked) {
                    setEditing(false);
                    picked.run();
                  } else {
                    commit();
                  }
                }
              }}
              style={{
                flex: 1,
                minWidth: 0,
                background: 'transparent',
                border: 'none',
                outline: 'none',
                fontSize: 14,
                color: palette.ink,
              }}
            />
          </div>
        ) : (
          <div style={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'center', gap: 8 }}>
            {/* SiteInfoButton (32px) */}
            <div
              style={{ position: 'relative', flexShrink: 0 }}
              onClick={(e) => {
                e.stopPropagation();
                setSiteInfoOpen((v) => !v);
              }}
            >
              {isSidPage || !host ? (
                <button
                  type="button"
                  title="View site information"
                  style={{
                    width: 32,
                    height: 32,
                    borderRadius: '50%',
                    display: 'grid',
                    placeItems: 'center',
                    color: palette.inkSecondary,
                  }}
                >
                  <SfIcon name={isStart ? 'house' : 'gearshape'} size={14} />
                </button>
              ) : activeTab.url.startsWith('http://') ? (
                <button
                  type="button"
                  onMouseEnter={() => setSiteChipHover(true)}
                  onMouseLeave={() => setSiteChipHover(false)}
                  style={{
                    height: 32,
                    padding: '0 11px',
                    borderRadius: 999,
                    background: siteChipHover || siteInfoOpen ? palette.pressed : palette.hover,
                    color: palette.amber,
                    display: 'inline-flex',
                    alignItems: 'center',
                    gap: 5,
                    fontSize: 12.5,
                    fontWeight: 600,
                  }}
                >
                  <SfIcon name="exclamationmark.triangle" size={12} color={palette.amber} />
                  <span>Not secure</span>
                </button>
              ) : (
                <button
                  type="button"
                  title="View site information"
                  onMouseEnter={() => setSiteChipHover(true)}
                  onMouseLeave={() => setSiteChipHover(false)}
                  style={{
                    width: 32,
                    height: 32,
                    borderRadius: '50%',
                    background: siteChipHover || siteInfoOpen ? palette.pressed : palette.hover,
                    color: palette.ink,
                    display: 'grid',
                    placeItems: 'center',
                    transition: `background ${MOTION.hover}`,
                  }}
                >
                  <SfIcon name="switch.2" size={15} />
                </button>
              )}

              {siteInfoOpen && (
                <SiteInfoPopover ctrl={ctrl} tab={activeTab} onClose={() => setSiteInfoOpen(false)} />
              )}
            </div>

            {/* Domain & Path */}
            <div style={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'baseline', gap: 6, overflow: 'hidden' }}>
              {isStart || isSidPage ? (
                <span style={{ fontSize: 14, fontWeight: 600, color: palette.ink, whiteSpace: 'nowrap' }}>
                  {activeTab.title}
                </span>
              ) : (
                <>
                  <span style={{ fontSize: 14, fontWeight: 600, color: palette.ink, flexShrink: 0 }}>
                    {host}
                  </span>
                  {pathText && (
                    <span
                      style={{
                        fontSize: 14,
                        fontWeight: 400,
                        color: palette.inkSecondary,
                        overflow: 'hidden',
                        textOverflow: 'ellipsis',
                        whiteSpace: 'nowrap',
                      }}
                    >
                      {pathText}
                    </span>
                  )}
                </>
              )}
            </div>

            {/* Page Accessories (Zoom, Translate, Copy Link, Bookmark Star) */}
            {!isStart && (
              <div
                onClick={(e) => e.stopPropagation()}
                style={{ display: 'flex', alignItems: 'center', gap: 1, flexShrink: 0 }}
              >
                {activeTab.zoomPercent !== 100 && (
                  <ChromeIconButton
                    palette={palette}
                    size={26}
                    title={`Zoom: ${activeTab.zoomPercent}% (click to reset)`}
                    onClick={() => ctrl.zoomTab(activeTab.id, 'reset')}
                  >
                    <span style={{ fontSize: 10.5, fontWeight: 600 }}>{activeTab.zoomPercent}%</span>
                  </ChromeIconButton>
                )}

                {!isSidPage && (
                  <ChromeIconButton palette={palette} size={30} strong title="Translate this page">
                    <SfIcon name="character.bubble" size={14} />
                  </ChromeIconButton>
                )}

                <ChromeIconButton
                  palette={palette}
                  size={30}
                  strong
                  title="Copy link (⇧⌘C)"
                  onClick={() => {
                    navigator.clipboard?.writeText(activeTab.url).catch(() => {});
                    setCopied(true);
                    window.setTimeout(() => setCopied(false), 1200);
                  }}
                >
                  <SfIcon name={copied ? 'checkmark' : 'link'} size={14} color={copied ? palette.mint : undefined} />
                </ChromeIconButton>

                {!ctrl.isIncognito && (
                  <ChromeIconButton
                    palette={palette}
                    size={30}
                    strong
                    title={isBookmarked ? 'Remove bookmark (⌘D)' : 'Bookmark this page (⌘D)'}
                    onClick={() => ctrl.toggleBookmarkForTab(activeTab)}
                  >
                    <SfIcon
                      name={isBookmarked ? 'star.fill' : 'star'}
                      size={14}
                      color={isBookmarked ? palette.accent : undefined}
                    />
                  </ChromeIconButton>
                )}
              </div>
            )}
          </div>
        )}

        {/* AskCapsule at the right end of the address pill (when agent panel is closed!) */}
        {asksHere && (
          <div onClick={(e) => e.stopPropagation()} style={{ flexShrink: 0 }}>
            <AskCapsule ctrl={ctrl} palette={palette} />
          </div>
        )}
      </div>

      {/* Live inline Suggestions dropdown when editing */}
      {suggestions.length > 0 && (
        <div
          className="sid-popover-enter"
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: WINDOW_CHROME.addressHeight + 6,
            zIndex: 75,
            padding: 6,
            borderRadius: 18,
            background: palette.raised,
            border: `1px solid ${palette.outline}`,
            boxShadow: palette.popoverShadow,
            display: 'flex',
            flexDirection: 'column',
            gap: 2,
          }}
        >
          {suggestions.map((s, idx) => (
            <button
              key={s.id}
              type="button"
              onMouseDown={(e) => {
                e.preventDefault();
                setEditing(false);
                s.run();
              }}
              onMouseEnter={() => setSelectedIdx(idx)}
              style={{
                width: '100%',
                minHeight: 40,
                padding: '6px 10px',
                borderRadius: 12,
                background: idx === selectedIdx ? palette.hover : 'transparent',
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                textAlign: 'left',
              }}
            >
              {s.isAgent ? (
                <SidGlyph size={16} color={palette.accent} />
              ) : (
                <SfIcon name={s.icon} size={14} color={palette.inkSecondary} />
              )}
              <div style={{ flex: 1, minWidth: 0 }}>
                <div style={{ fontSize: 13, color: palette.ink, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {s.title}
                </div>
                {s.subtitle && (
                  <div style={{ fontSize: 11, color: palette.inkTertiary, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {s.subtitle}
                  </div>
                )}
              </div>
              <span style={{ fontSize: 11, color: palette.inkTertiary }}>{s.hint}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function AskCapsule({ ctrl, palette }: { ctrl: BrowserController; palette: Palette }) {
  const [hover, setHover] = useState(false);

  if (ctrl.agentStatus === 'needs_ok') {
    return (
      <button
        type="button"
        onClick={() => ctrl.setShowAgent(true)}
        style={{
          height: 34,
          paddingLeft: 14,
          paddingRight: 5,
          borderRadius: 999,
          background: palette.isDark ? 'rgba(242,184,102,0.18)' : 'rgba(154,91,0,0.12)',
          color: palette.ink,
          display: 'inline-flex',
          alignItems: 'center',
          gap: 9,
        }}
      >
        <span
          style={{
            width: 9,
            height: 9,
            borderRadius: '50%',
            background: palette.amber,
            boxShadow: `0 0 0 3px rgba(242,184,102,0.22)`,
          }}
        />
        <span style={{ fontSize: 13, fontWeight: 500 }}>Needs your OK</span>
        <span
          style={{
            height: 24,
            padding: '0 10px',
            borderRadius: 999,
            background: palette.ink,
            color: palette.onAccent,
            fontSize: 12,
            fontWeight: 600,
            display: 'inline-flex',
            alignItems: 'center',
          }}
        >
          Review
        </span>
      </button>
    );
  }

  if (ctrl.agentStatus === 'working') {
    return (
      <div
        style={{
          height: 34,
          paddingLeft: 6,
          paddingRight: 4,
          borderRadius: 999,
          background: palette.tint(0.1),
          display: 'inline-flex',
          alignItems: 'center',
        }}
      >
        <button
          type="button"
          onClick={() => ctrl.setShowAgent(true)}
          style={{
            height: 34,
            paddingLeft: 4,
            paddingRight: 10,
            display: 'inline-flex',
            alignItems: 'center',
            gap: 8,
            color: palette.ink,
          }}
        >
          <SidGlyph size={18} color={palette.accent} />
          <span
            style={{
              fontSize: 13,
              fontWeight: 500,
              maxWidth: 160,
              overflow: 'hidden',
              textOverflow: 'ellipsis',
              whiteSpace: 'nowrap',
            }}
          >
            {ctrl.agentGoal || 'Working'}
          </span>
          <span style={{ fontSize: 13, color: palette.inkSecondary, fontVariantNumeric: 'tabular-nums' }}>
            {ctrl.agentElapsedSec} s
          </span>
        </button>
        <button
          type="button"
          title="Stop the agent"
          onClick={() => ctrl.stopAgentRun()}
          style={{
            width: 26,
            height: 26,
            borderRadius: '50%',
            background: palette.accentFill,
            display: 'grid',
            placeItems: 'center',
          }}
        >
          <span style={{ width: 10, height: 10, borderRadius: 2.5, background: palette.onAccentFill }} />
        </button>
      </div>
    );
  }

  // Idle Ask ⌘K button — exact match to Screenshot 1 & start-page.webp!
  return (
    <button
      type="button"
      title="Ask the agent (⌘K)"
      onClick={() => ctrl.setShowAgent(true)}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      style={{
        height: 34,
        paddingLeft: 10,
        paddingRight: 13,
        borderRadius: 999,
        background: palette.accentFill,
        color: palette.onAccentFill,
        filter: hover ? 'brightness(0.94)' : 'none',
        display: 'inline-flex',
        alignItems: 'center',
        gap: 7,
        transition: `filter ${MOTION.hover}`,
      }}
    >
      <SidGlyph size={18} color={palette.onAccentFill} />
      <span style={{ fontSize: 13, fontWeight: 600 }}>Ask</span>
      <span style={{ fontSize: 11.5, fontWeight: 500, opacity: 0.9 }}>⌘K</span>
    </button>
  );
}

function buildQuickSuggestions(raw: string, ctrl: BrowserController) {
  const q = raw.trim();
  const low = q.toLowerCase();
  const items: Array<{
    id: string;
    icon: 'globe' | 'magnifyingglass' | 'star' | 'square.on.square';
    title: string;
    subtitle?: string;
    hint: string;
    isAgent?: boolean;
    run: () => void;
  }> = [];

  const looksLikeUrl = /^[a-z0-9-]+(\.[a-z0-9-]+)+/i.test(q);
  items.push({
    id: 'go',
    icon: looksLikeUrl ? 'globe' : 'magnifyingglass',
    title: looksLikeUrl ? `Go to ${q}` : `Search Google for “${q}”`,
    hint: looksLikeUrl ? 'Open' : 'Search',
    run: () => ctrl.navigateTab(ctrl.activeTab.id, q),
  });

  ctrl.tabs
    .filter((t) => t.id !== ctrl.activeTabId && (t.title.toLowerCase().includes(low) || t.url.toLowerCase().includes(low)))
    .slice(0, 3)
    .forEach((t) => {
      items.push({
        id: `tab-${t.id}`,
        icon: 'square.on.square',
        title: t.title,
        subtitle: getHostOfUrl(t.url) || t.url,
        hint: 'Switch to Tab',
        run: () => ctrl.selectTab(t.id),
      });
    });

  items.push({
    id: 'agent',
    icon: 'globe',
    isAgent: true,
    title: `Ask Sid: ${q}`,
    hint: 'Agent',
    run: () => ctrl.submitAgentPrompt(q),
  });

  return items;
}
