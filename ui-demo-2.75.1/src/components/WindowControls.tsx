import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { WORKSPACE_COLORS, type Palette } from '../theme/palette';
import { MOTION, WINDOW_CHROME } from '../theme/tokens';
import type { BrowserTab, Workspace } from '../state/types';
import { SfIcon, SiteFavicon, WorkspaceGlyphIcon } from './Icons';

export function TrafficLights({
  headerHeight,
  isFullScreen = false,
  onExitFullScreen,
  onToggleFullScreen,
  palette,
}: {
  headerHeight: number;
  isFullScreen?: boolean;
  onExitFullScreen?: () => void;
  onToggleFullScreen?: () => void;
  palette: Palette;
}) {
  const [hovered, setHovered] = useState(false);

  if (isFullScreen) {
    return (
      <div
        style={{
          width: WINDOW_CHROME.trafficLightsReserved,
          height: headerHeight,
          display: 'flex',
          alignItems: 'center',
          paddingLeft: 14,
          flexShrink: 0,
        }}
      >
        <ChromeIconButton
          size={32}
          palette={palette}
          title="Exit full screen"
          onClick={onExitFullScreen}
        >
          <SfIcon name="arrow.down.right.and.arrow.up.left" size={13} />
        </ChromeIconButton>
      </div>
    );
  }

  const dots = [
    { key: 'close', bg: '#FF5F57', border: '#E0443E', glyph: '×', action: undefined },
    { key: 'min', bg: '#FEBC2E', border: '#DEA123', glyph: '−', action: undefined },
    { key: 'zoom', bg: '#28C840', border: '#1AAB29', glyph: '+', action: onToggleFullScreen },
  ];

  return (
    <div
      onMouseEnter={() => setHovered(true)}
      onMouseLeave={() => setHovered(false)}
      style={{
        width: WINDOW_CHROME.trafficLightsReserved,
        height: headerHeight,
        paddingLeft: WINDOW_CHROME.trafficLightsLeading,
        display: 'flex',
        alignItems: 'center',
        gap: 8,
        flexShrink: 0,
      }}
    >
      {dots.map((d) => (
        <button
          key={d.key}
          type="button"
          onClick={d.action}
          aria-label={d.key}
          style={{
            width: 12,
            height: 12,
            borderRadius: '50%',
            background: d.bg,
            boxShadow: `inset 0 0 0 0.5px ${d.border}`,
            display: 'grid',
            placeItems: 'center',
            color: hovered ? 'rgba(0,0,0,0.62)' : 'transparent',
            fontSize: 9,
            fontWeight: 800,
            lineHeight: 1,
            transition: `color ${MOTION.hover}`,
          }}
        >
          {d.glyph}
        </button>
      ))}
    </div>
  );
}

export function IncognitoBadge({
  palette,
  compact = false,
  guest = false,
}: {
  palette: Palette;
  compact?: boolean;
  guest?: boolean;
}) {
  return (
    <div
      title={
        guest
          ? 'Guest: no profile sign-ins, history or bookmarks are kept'
          : 'Incognito: nothing this window visits is kept'
      }
      style={{
        height: 24,
        padding: compact ? '0 7px' : '0 10px',
        borderRadius: 999,
        background: palette.selection,
        color: palette.ink,
        display: 'inline-flex',
        alignItems: 'center',
        gap: 5,
        fontSize: 11.5,
        fontWeight: 600,
        flexShrink: 0,
      }}
    >
      <SfIcon name={guest ? 'person.crop.square' : 'eye.slash'} size={11} strokeWidth={2} />
      {!compact && <span>{guest ? 'Guest' : 'Incognito'}</span>}
    </div>
  );
}

export function WorkspaceGlyphBadge({ workspace, size = 26 }: { workspace: Workspace; size?: number }) {
  const color = WORKSPACE_COLORS[workspace.color].hex;
  return (
    <span
      style={{
        width: size,
        height: size,
        borderRadius: size * 0.3,
        background: color,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
      }}
    >
      <WorkspaceGlyphIcon name={workspace.glyph} size={Math.round(size * 0.54)} color="#FFFFFF" />
    </span>
  );
}

export function ChromeIconButton({
  palette,
  size = 34,
  strong = false,
  active = false,
  disabled = false,
  title,
  onClick,
  children,
  style,
}: {
  palette: Palette;
  size?: number;
  strong?: boolean;
  active?: boolean;
  disabled?: boolean;
  title?: string;
  onClick?: (e: React.MouseEvent<HTMLButtonElement>) => void;
  children: ReactNode;
  style?: CSSProperties;
}) {
  const [hover, setHover] = useState(false);
  const [pressed, setPressed] = useState(false);

  const bg = pressed && !disabled
    ? palette.pressed
    : (hover || active) && !disabled
      ? palette.hover
      : 'transparent';

  const color = disabled
    ? strong
      ? `color-mix(in srgb, ${palette.inkTertiary} 55%, transparent)`
      : palette.inkTertiary
    : strong
      ? palette.ink
      : palette.inkSecondary;

  return (
    <button
      type="button"
      title={title}
      disabled={disabled}
      onClick={onClick}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => {
        setHover(false);
        setPressed(false);
      }}
      onMouseDown={() => setPressed(true)}
      onMouseUp={() => setPressed(false)}
      style={{
        width: size,
        height: size,
        borderRadius: size / 2,
        background: bg,
        color,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
        transition: `background ${MOTION.hover}, color ${MOTION.hover}`,
        ...style,
      }}
    >
      {children}
    </button>
  );
}

export function TabIcon({
  tab,
  palette,
  size = 16,
  isDriven = false,
}: {
  tab: BrowserTab;
  palette: Palette;
  size?: number;
  isDriven?: boolean;
}) {
  return (
    <span
      style={{
        position: 'relative',
        width: size,
        height: size,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
      }}
    >
      {tab.isLoading ? (
        <span
          style={{
            width: size - 2,
            height: size - 2,
            borderRadius: '50%',
            border: `2px solid ${palette.tint(0.22)}`,
            borderTopColor: palette.accent,
            animation: 'sidSpin 0.8s linear infinite',
          }}
        />
      ) : (
        <SiteFavicon
          kind={tab.favicon}
          size={size}
          isDark={palette.isDark}
          accent={palette.accent}
          inkTertiary={palette.inkTertiary}
        />
      )}

      {/* Eclipse/Lively corona ring when agent works in this tab */}
      {isDriven && (
        <span
          style={{
            position: 'absolute',
            inset: -3.5,
            borderRadius: size * 0.3 + 3.5,
            border: `1.5px solid ${palette.corona}`,
            pointerEvents: 'none',
          }}
        />
      )}

      {/* Chrome inactive/sleeping dotted ring */}
      {!isDriven && tab.isAsleep && (
        <span
          style={{
            position: 'absolute',
            inset: -3.5,
            borderRadius: '50%',
            border: `1.2px dashed ${palette.inkTertiary}`,
            pointerEvents: 'none',
          }}
        />
      )}
    </span>
  );
}

export function LivelySwitch({
  checked,
  onChange,
  palette,
  small = false,
  disabled = false,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  palette: Palette;
  small?: boolean;
  disabled?: boolean;
}) {
  const w = small ? 32 : 40;
  const h = small ? 18 : 24;
  const knob = small ? 14 : 20;
  const pad = 2;
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      style={{
        width: w,
        height: h,
        borderRadius: 999,
        padding: pad,
        background: checked ? palette.accentFill : palette.track,
        border: `1px solid ${checked ? 'transparent' : palette.controlLine}`,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'flex-start',
        flexShrink: 0,
        opacity: disabled ? 0.45 : 1,
        transition: `background ${MOTION.hover}, border-color ${MOTION.hover}`,
      }}
    >
      <span
        style={{
          width: knob,
          height: knob,
          borderRadius: '50%',
          background: '#FFFFFF',
          boxShadow: '0 1px 2px rgba(0,0,0,0.22)',
          transform: `translateX(${checked ? w - knob - pad * 2 - (checked ? 0 : 2) : 0}px)`,
          transition: `transform ${MOTION.layout}`,
        }}
      />
    </button>
  );
}

export function LivelyRadioMark({ picked, palette }: { picked: boolean; palette: Palette }) {
  return (
    <span
      style={{
        width: 14,
        height: 14,
        borderRadius: '50%',
        background: picked ? palette.accentFill : 'transparent',
        border: picked ? 'none' : `1.5px solid color-mix(in srgb, ${palette.inkTertiary} 55%, transparent)`,
        display: 'inline-grid',
        placeItems: 'center',
        flexShrink: 0,
      }}
    >
      {picked && (
        <span
          style={{
            width: 5.5,
            height: 5.5,
            borderRadius: '50%',
            background: palette.onAccentFill,
          }}
        />
      )}
    </span>
  );
}

// Solid popover plate with authentic macOS beak caret (matching Screenshots 2, 3, and 5)
export function PopoverShell({
  palette,
  width,
  align = 'right',
  side = 'bottom',
  caretOffset = 18,
  onClose,
  children,
  style,
}: {
  palette: Palette;
  width?: number;
  align?: 'left' | 'right' | 'center';
  side?: 'bottom' | 'top';
  caretOffset?: number;
  onClose: () => void;
  children: ReactNode;
  style?: CSSProperties;
}) {
  const ref = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        onClose();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('mousedown', onDown);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('mousedown', onDown);
      window.removeEventListener('keydown', onKey);
    };
  }, [onClose]);

  const borderStroke = palette.isDark ? 'rgba(255,255,255,0.12)' : 'rgba(0,0,0,0.09)';

  const posStyle: CSSProperties =
    side === 'bottom'
      ? { top: 'calc(100% + 10px)' }
      : { bottom: 'calc(100% + 10px)' };

  const horizStyle: CSSProperties =
    align === 'left'
      ? { left: 0 }
      : align === 'right'
        ? { right: 0 }
        : { left: '50%', transform: 'translateX(-50%)' };

  const caretPos: CSSProperties =
    align === 'left'
      ? { left: caretOffset }
      : align === 'right'
        ? { right: caretOffset }
        : { left: '50%', transform: 'translateX(-50%)' };

  return (
    <div
      ref={ref}
      className="sid-popover-enter"
      onMouseDown={(e) => e.stopPropagation()}
      style={{
        position: 'absolute',
        zIndex: 80,
        width,
        borderRadius: 18,
        background: palette.raised,
        border: `1px solid ${borderStroke}`,
        boxShadow: palette.popoverShadow,
        color: palette.ink,
        ...posStyle,
        ...horizStyle,
        ...style,
      }}
    >
      {/* Rounded-tip macOS popover caret */}
      <svg
        width="22"
        height="11"
        viewBox="0 0 22 11"
        style={{
          position: 'absolute',
          ...(side === 'bottom' ? { top: -10 } : { bottom: -10, transform: `${align === 'center' ? 'translateX(-50%) ' : ''}rotate(180deg)` }),
          ...caretPos,
          pointerEvents: 'none',
          display: 'block',
        }}
      >
        <path
          d="M1 11 C6 11 8.4 1.5 11 1.5 C13.6 1.5 16 11 21 11 Z"
          fill={palette.raised}
        />
        <path
          d="M1 10.5 C6 10.5 8.4 1.2 11 1.2 C13.6 1.2 16 10.5 21 10.5"
          fill="none"
          stroke={borderStroke}
          strokeWidth="1"
        />
      </svg>
      {children}
    </div>
  );
}

export function ColumnResizeHandle({
  widens,
  min,
  max,
  currentWidth,
  onChangeWidth,
  style,
}: {
  widens: 1 | -1;
  min: number;
  max: number;
  currentWidth: number;
  onChangeWidth: (w: number) => void;
  style?: CSSProperties;
}) {
  const onMouseDown = (e: React.MouseEvent) => {
    e.preventDefault();
    const startX = e.clientX;
    const startWidth = currentWidth;

    const onMove = (ev: MouseEvent) => {
      const next = Math.min(max, Math.max(min, startWidth + widens * (ev.clientX - startX)));
      onChangeWidth(Math.round(next));
    };
    const onUp = () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
      document.body.style.cursor = '';
    };
    document.body.style.cursor = 'col-resize';
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  return (
    <div
      onMouseDown={onMouseDown}
      title="Drag to resize"
      style={{
        position: 'absolute',
        top: 0,
        bottom: 0,
        width: 7,
        cursor: 'col-resize',
        zIndex: 25,
        ...style,
      }}
    />
  );
}
