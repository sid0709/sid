import type { CSSProperties } from 'react';
import type { FaviconKey, MoonPhaseKind, WorkspaceGlyphName } from '../state/types';

// Exact SVG path from assets/sid-logo.svg at commit 4b87bf30 (v2.75.1)
export const SID_LOGO_PATH =
  'M47.21 2.45C47.87 3.12 48.42 3.93 48.81 4.78C49.33 5.91 49.58 7.14 49.55 8.38C49.45 12.66 45.85 15.28 43.05 18C37.16 23.73 31.24 29.43 25.4 35.2C21.2 39.36 17.53 42.4 17.7 48.88C17.93 57.63 27.43 63.38 35.13 58.94C38.69 56.88 44.6 49.36 47.96 47.78C51.75 46.01 56.59 47.63 57.96 51.73C58.78 54.16 58.11 56.81 56.54 58.78C55.9 59.59 55.11 60.28 54.39 61.02C53.19 62.25 51.98 63.48 50.78 64.71C48.24 67.33 44.17 71.84 41.38 73.81C34.44 78.72 26.01 79.44 18.16 76.36C15.14 75.18 12.36 73.4 9.92 71.26C0.05 62.61 -2.84 48.21 3.04 36.45C4.23 34.05 5.67 31.79 7.37 29.73C9.22 27.5 11.8 25.14 13.89 23.08C17.06 19.96 20.24 16.83 23.43 13.73C26.27 10.96 29.07 8.16 31.92 5.4C33.46 3.91 34.93 2.15 36.84 1.12C40.18 -0.68 44.49 -0.3 47.21 2.45ZM35.35 97.55C34.69 96.88 34.14 96.07 33.75 95.22C33.23 94.09 32.98 92.86 33.01 91.62C33.11 87.34 36.71 84.72 39.51 82C45.4 76.27 51.32 70.57 57.16 64.8C61.36 60.64 65.03 57.6 64.86 51.12C64.63 42.37 55.13 36.62 47.43 41.06C43.87 43.12 37.96 50.64 34.6 52.22C30.81 53.99 25.97 52.37 24.6 48.27C23.78 45.84 24.45 43.19 26.02 41.22C26.66 40.41 27.45 39.72 28.17 38.98C29.37 37.75 30.58 36.52 31.78 35.29C34.32 32.67 38.39 28.16 41.18 26.19C48.12 21.28 56.55 20.56 64.4 23.64C67.42 24.82 70.2 26.6 72.64 28.74C82.51 37.39 85.4 51.79 79.52 63.55C78.33 65.95 76.89 68.21 75.19 70.27C73.34 72.5 70.76 74.86 68.67 76.92C65.5 80.04 62.32 83.17 59.13 86.27C56.29 89.04 53.49 91.84 50.64 94.6C49.1 96.09 47.63 97.85 45.72 98.88C42.38 100.68 38.07 100.3 35.35 97.55Z';

export function SidGlyph({
  size = 18,
  color = 'currentColor',
  className,
}: {
  size?: number;
  color?: string;
  className?: string;
}) {
  const pad = size * 0.037;
  return (
    <span
      className={className}
      style={{
        width: size,
        height: size,
        padding: pad,
        display: 'inline-flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
      }}
      aria-hidden="true"
    >
      <svg viewBox="0 0 82.56 100" style={{ width: '100%', height: '100%', display: 'block' }}>
        <path d={SID_LOGO_PATH} fill={color} />
      </svg>
    </span>
  );
}

// Exact SidLogo tile from Theme.swift (lines 195-218)
export function SidLogoTile({ size = 92, dark = true }: { size?: number; dark?: boolean }) {
  const radius = size * 0.2237;
  const markH = size * 0.763;
  const markW = markH * 0.8256;
  return (
    <div
      style={{
        width: size,
        height: size,
        borderRadius: radius,
        background: dark ? '#0B0C14' : '#FDFDFD',
        border: `${Math.max(0.5, size / 128)}px solid ${dark ? 'rgba(255,255,255,0.10)' : 'rgba(0,0,0,0.06)'}`,
        boxShadow: dark
          ? `0 ${size * 0.02}px ${size * 0.09}px rgba(0,0,0,0.40)`
          : `0 ${size * 0.02}px ${size * 0.09}px rgba(0,0,0,0.16)`,
        display: 'grid',
        placeItems: 'center',
        flexShrink: 0,
      }}
    >
      <svg viewBox="0 0 82.56 100" width={markW} height={markH} style={{ display: 'block' }}>
        <path d={SID_LOGO_PATH} fill="#5584FB" />
      </svg>
    </div>
  );
}

// Exact MoonMark from Theme.swift (lines 223-269): ring + inner phase in profile's tone
export function MoonMark({
  phase,
  tone,
  size = 22,
}: {
  phase: MoonPhaseKind;
  tone: string;
  size?: number;
}) {
  const strokeWidth = (size * 1.4) / 24;
  const outerR = size / 2 - strokeWidth / 2;
  const innerR = (size - size * 0.4) / 2;
  const cx = size / 2;
  const cy = size / 2;

  const phasePath = (terminator: number): string => {
    const k = terminator * innerR;
    const m = 0.5523;
    return [
      `M ${cx} ${cy - innerR}`,
      `A ${innerR} ${innerR} 0 0 1 ${cx} ${cy + innerR}`,
      `C ${cx + m * k} ${cy + innerR} ${cx + k} ${cy + m * innerR} ${cx + k} ${cy}`,
      `C ${cx + k} ${cy - m * innerR} ${cx + m * k} ${cy - innerR} ${cx} ${cy - innerR}`,
      'Z',
    ].join(' ');
  };

  let innerNode: React.ReactNode;
  switch (phase) {
    case 'new':
      innerNode = null;
      break;
    case 'crescent':
      innerNode = <path d={phasePath(0.5)} fill={tone} />;
      break;
    case 'quarter':
      innerNode = <path d={phasePath(0)} fill={tone} />;
      break;
    case 'gibbous':
      innerNode = <path d={phasePath(-0.5)} fill={tone} />;
      break;
    case 'full':
      innerNode = <circle cx={cx} cy={cy} r={innerR} fill={tone} />;
      break;
    default: {
      const _never: never = phase;
      innerNode = _never;
    }
  }

  return (
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} style={{ display: 'block', flexShrink: 0 }}>
      <circle cx={cx} cy={cy} r={outerR} fill="none" stroke={tone} strokeWidth={strokeWidth} />
      {innerNode}
    </svg>
  );
}

// Workspace SF-Symbol-accurate glyph icons
export function WorkspaceGlyphIcon({
  name,
  size = 12,
  color = 'currentColor',
}: {
  name: WorkspaceGlyphName;
  size?: number;
  color?: string;
}) {
  const props = {
    width: size,
    height: size,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: color,
    strokeWidth: 2.1,
    strokeLinecap: 'round' as const,
    strokeLinejoin: 'round' as const,
    style: { display: 'block', flexShrink: 0 } as CSSProperties,
  };

  switch (name) {
    case 'house':
      return (
        <svg {...props} fill={color} stroke="none">
          <path d="M12 3.2L3.5 10.6c-.4.35-.15 1 .38 1H6v8.2c0 .66.54 1.2 1.2 1.2h3.4v-5.2h2.8V21h3.4c.66 0 1.2-.54 1.2-1.2v-8.2h2.12c.53 0 .78-.65.38-1L12 3.2z" />
        </svg>
      );
    case 'briefcase':
      return (
        <svg {...props}>
          <rect x="3" y="7" width="18" height="13" rx="2.5" />
          <path d="M8.5 7V5.5A1.5 1.5 0 0 1 10 4h4a1.5 1.5 0 0 1 1.5 1.5V7" />
          <path d="M3 12.5h18" />
        </svg>
      );
    case 'flask':
      return (
        <svg {...props}>
          <path d="M9 3h6M10 3v5.5L4.8 18.2A2 2 0 0 0 6.55 21h10.9a2 2 0 0 0 1.75-2.8L14 8.5V3" />
          <path d="M7.5 15.5h9" />
        </svg>
      );
    case 'book':
      return (
        <svg {...props}>
          <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H12v17H6.5A2.5 2.5 0 0 0 4 21V5.5z" />
          <path d="M20 5.5A2.5 2.5 0 0 0 17.5 3H12v17h5.5a2.5 2.5 0 0 1 2.5 1V5.5z" />
        </svg>
      );
    case 'code':
      return (
        <svg {...props}>
          <path d="M7.5 8L3.5 12l4 4" />
          <path d="M16.5 8l4 4-4 4" />
          <path d="M13.8 5.5l-3.6 13" />
        </svg>
      );
    case 'cart':
      return (
        <svg {...props}>
          <path d="M3 4h2.5l2.2 10.5a1.5 1.5 0 0 0 1.47 1.2h8.6a1.5 1.5 0 0 0 1.45-1.1L21 7.5H6.3" />
          <circle cx="9.5" cy="19.5" r="1.3" fill={color} stroke="none" />
          <circle cx="17.5" cy="19.5" r="1.3" fill={color} stroke="none" />
        </svg>
      );
    case 'paperplane':
      return (
        <svg {...props}>
          <path d="M21 3L10 14" />
          <path d="M21 3l-7 18-3.8-7.2L3 10l18-7z" />
        </svg>
      );
    case 'star':
      return (
        <svg {...props} fill={color} stroke="none">
          <path d="M12 2.8l2.85 5.77 6.37.93-4.61 4.49 1.09 6.35L12 17.34 6.3 20.34l1.09-6.35-4.61-4.49 6.37-.93L12 2.8z" />
        </svg>
      );
    case 'heart':
      return (
        <svg {...props} fill={color} stroke="none">
          <path d="M12 20.4l-1.35-1.23C5.6 14.6 2.5 11.78 2.5 8.3A4.8 4.8 0 0 1 7.3 3.5c1.7 0 3.33.8 4.7 2.15C13.37 4.3 15 3.5 16.7 3.5a4.8 4.8 0 0 1 4.8 4.8c0 3.48-3.1 6.3-8.15 10.87L12 20.4z" />
        </svg>
      );
    case 'music':
      return (
        <svg {...props}>
          <path d="M9 18V6l11-2v12" />
          <circle cx="6.5" cy="18" r="2.5" />
          <circle cx="17.5" cy="16" r="2.5" />
        </svg>
      );
    case 'camera':
      return (
        <svg {...props}>
          <path d="M4 8.5A2.5 2.5 0 0 1 6.5 6h2l1.4-2h4.2l1.4 2h2A2.5 2.5 0 0 1 20 8.5v9a2.5 2.5 0 0 1-2.5 2.5h-11A2.5 2.5 0 0 1 4 17.5v-9z" />
          <circle cx="12" cy="13" r="3.2" />
        </svg>
      );
    case 'gamecontroller':
      return (
        <svg {...props}>
          <rect x="3" y="7" width="18" height="10" rx="5" />
          <path d="M8.5 10v4M6.5 12h4" />
          <circle cx="15.5" cy="11" r="0.9" fill={color} stroke="none" />
          <circle cx="17.5" cy="13" r="0.9" fill={color} stroke="none" />
        </svg>
      );
    default: {
      const _never: never = name;
      return _never;
    }
  }
}

export type SfIconName =
  | 'sidebar.left'
  | 'menubar.rectangle'
  | 'chevron.left'
  | 'chevron.right'
  | 'chevron.down'
  | 'chevron.up'
  | 'chevron.right.2'
  | 'arrow.clockwise'
  | 'arrow.left'
  | 'arrow.up'
  | 'arrow.up.right'
  | 'arrow.up.forward.square'
  | 'arrow.down.circle'
  | 'arrow.left.arrow.right'
  | 'arrow.up.left.and.arrow.down.right'
  | 'arrow.down.right.and.arrow.up.left'
  | 'xmark'
  | 'plus'
  | 'minus'
  | 'plus.square'
  | 'macwindow.badge.plus'
  | 'eye.slash'
  | 'house'
  | 'switch.2'
  | 'lock'
  | 'exclamationmark.triangle'
  | 'magnifyingglass'
  | 'plus.magnifyingglass'
  | 'doc.text.magnifyingglass'
  | 'character.bubble'
  | 'link'
  | 'checkmark'
  | 'checkmark.circle.fill'
  | 'star'
  | 'star.fill'
  | 'star.square.on.square'
  | 'pin'
  | 'pin.slash'
  | 'pin.fill'
  | 'rectangle.split.2x1'
  | 'rectangle.split.3x1'
  | 'square.on.square'
  | 'square.and.pencil'
  | 'list.bullet'
  | 'list.bullet.rectangle'
  | 'puzzlepiece.extension'
  | 'checkmark.shield'
  | 'checkmark.shield.fill'
  | 'shield.slash'
  | 'shield.lefthalf.filled'
  | 'ellipsis'
  | 'ellipsis.vertical'
  | 'clock.arrow.circlepath'
  | 'clock'
  | 'bookmark'
  | 'folder'
  | 'globe'
  | 'printer'
  | 'info.circle'
  | 'gearshape'
  | 'pencil'
  | 'person.crop.square'
  | 'person.2'
  | 'square.and.arrow.down'
  | 'speaker.wave.2'
  | 'speaker.slash'
  | 'slider.horizontal.3'
  | 'cpu'
  | 'bolt.fill'
  | 'cookie'
  | 'trash'
  | 'moon.zzz'
  | 'memorychip'
  | 'return'
  | 'bag'
  | 'command'
  | 'pause.fill'
  | 'cursorarrow'
  | 'exclamationmark.shield'
  | 'doc.text';

export function SfIcon({
  name,
  size = 15,
  color = 'currentColor',
  strokeWidth = 1.75,
  style,
}: {
  name: SfIconName;
  size?: number;
  color?: string;
  strokeWidth?: number;
  style?: CSSProperties;
}) {
  const base = {
    width: size,
    height: size,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: color,
    strokeWidth,
    strokeLinecap: 'round' as const,
    strokeLinejoin: 'round' as const,
    style: { display: 'block', flexShrink: 0, ...style } as CSSProperties,
  };

  switch (name) {
    case 'sidebar.left':
      return (
        <svg {...base}>
          <rect x="3" y="4.5" width="18" height="15" rx="2.6" />
          <path d="M9 4.5v15" />
          <path d="M5.5 8.5h1.2M5.5 11.5h1.2M5.5 14.5h1.2" />
        </svg>
      );
    case 'menubar.rectangle':
      return (
        <svg {...base}>
          <rect x="3" y="4.5" width="18" height="15" rx="2.6" />
          <path d="M3 9h18" />
        </svg>
      );
    case 'chevron.left':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M15 5.5L8.5 12 15 18.5" />
        </svg>
      );
    case 'chevron.right':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M9 5.5L15.5 12 9 18.5" />
        </svg>
      );
    case 'chevron.down':
      return (
        <svg {...base} strokeWidth={2.2}>
          <path d="M6 9l6 6 6-6" />
        </svg>
      );
    case 'chevron.up':
      return (
        <svg {...base} strokeWidth={2.2}>
          <path d="M6 15l6-6 6 6" />
        </svg>
      );
    case 'chevron.right.2':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M7 7l5 5-5 5M13 7l5 5-5 5" />
        </svg>
      );
    case 'arrow.clockwise':
      return (
        <svg {...base} strokeWidth={1.9}>
          <path d="M19.2 12a7.2 7.2 0 1 1-2.1-5.1" />
          <path d="M17.5 3.6v3.8h-3.8" />
        </svg>
      );
    case 'arrow.left':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M19 12H5M11 6l-6 6 6 6" />
        </svg>
      );
    case 'arrow.up':
      return (
        <svg {...base} strokeWidth={2.3}>
          <path d="M12 19V5M6 11l6-6 6 6" />
        </svg>
      );
    case 'arrow.up.right':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M7 17L17 7M9 7h8v8" />
        </svg>
      );
    case 'arrow.up.forward.square':
      return (
        <svg {...base}>
          <rect x="4" y="4" width="16" height="16" rx="3" />
          <path d="M9.5 14.5l5-5M10.5 9.5h4v4" />
        </svg>
      );
    case 'arrow.down.circle':
      return (
        <svg {...base}>
          <circle cx="12" cy="12" r="9" />
          <path d="M12 8v8M8.8 12.8L12 16l3.2-3.2" />
        </svg>
      );
    case 'arrow.left.arrow.right':
      return (
        <svg {...base}>
          <path d="M17 7H5M9 3.5L5 7l4 3.5" />
          <path d="M7 17h12M15 13.5l4 3.5-4 3.5" />
        </svg>
      );
    case 'arrow.up.left.and.arrow.down.right':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M10 10L4.5 4.5M4.5 9.5v-5h5" />
          <path d="M14 14l5.5 5.5M19.5 14.5v5h-5" />
        </svg>
      );
    case 'arrow.down.right.and.arrow.up.left':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M4.5 4.5L10 10M5 10h5V5" />
          <path d="M19.5 19.5L14 14M19 14h-5v5" />
        </svg>
      );
    case 'xmark':
      return (
        <svg {...base} strokeWidth={2.2}>
          <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
        </svg>
      );
    case 'plus':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M12 5.5v13M5.5 12h13" />
        </svg>
      );
    case 'minus':
      return (
        <svg {...base} strokeWidth={2.1}>
          <path d="M5.5 12h13" />
        </svg>
      );
    case 'plus.square':
      return (
        <svg {...base}>
          <rect x="4" y="4" width="16" height="16" rx="3.2" />
          <path d="M12 8.5v7M8.5 12h7" />
        </svg>
      );
    case 'macwindow.badge.plus':
      return (
        <svg {...base}>
          <rect x="4" y="5" width="16" height="14" rx="2.8" />
          <path d="M4 9.5h16" />
          <circle cx="7" cy="7.2" r="0.7" fill={color} stroke="none" />
          <circle cx="9.6" cy="7.2" r="0.7" fill={color} stroke="none" />
          <path d="M15.5 14.5h4M17.5 12.5v4" />
        </svg>
      );
    case 'eye.slash':
      return (
        <svg {...base}>
          <path d="M3 12s3.5-6 9-6c1.5 0 2.9.45 4.1 1.15M21 12s-3.5 6-9 6c-1.5 0-2.9-.45-4.1-1.15" />
          <path d="M9.9 9.9a3 3 0 0 0 4.2 4.2" />
          <path d="M4 4l16 16" />
        </svg>
      );
    case 'house':
      return (
        <svg {...base}>
          <path d="M4 10.8L12 4l8 6.8" />
          <path d="M6.2 9.5V19a1.2 1.2 0 0 0 1.2 1.2h9.2a1.2 1.2 0 0 0 1.2-1.2V9.5" />
        </svg>
      );
    case 'switch.2':
      // Exact SF Symbol switch.2 as seen in Screenshot 1 & 2: two stacked pill toggle switches
      return (
        <svg {...base} strokeWidth={1.7}>
          <rect x="3.5" y="4.5" width="17" height="6.4" rx="3.2" />
          <circle cx="16.3" cy="7.7" r="1.7" fill={color} stroke="none" />
          <rect x="3.5" y="13.1" width="17" height="6.4" rx="3.2" />
          <circle cx="7.7" cy="16.3" r="1.7" fill={color} stroke="none" />
        </svg>
      );
    case 'lock':
      return (
        <svg {...base}>
          <rect x="5.5" y="10.5" width="13" height="9.5" rx="2.4" />
          <path d="M8.5 10.5V7.8a3.5 3.5 0 0 1 7 0v2.7" />
        </svg>
      );
    case 'exclamationmark.triangle':
      return (
        <svg {...base}>
          <path d="M10.4 4.4L3.2 17.2A1.8 1.8 0 0 0 4.8 20h14.4a1.8 1.8 0 0 0 1.6-2.8L13.6 4.4a1.8 1.8 0 0 0-3.2 0z" />
          <path d="M12 9.5v4.2" />
          <circle cx="12" cy="16.7" r="0.9" fill={color} stroke="none" />
        </svg>
      );
    case 'magnifyingglass':
      return (
        <svg {...base} strokeWidth={1.9}>
          <circle cx="11" cy="11" r="6.5" />
          <path d="M16 16l4.5 4.5" />
        </svg>
      );
    case 'plus.magnifyingglass':
      return (
        <svg {...base}>
          <circle cx="10.8" cy="10.8" r="6.5" />
          <path d="M15.8 15.8L20 20M10.8 8.2v5.2M8.2 10.8h5.2" />
        </svg>
      );
    case 'doc.text.magnifyingglass':
      return (
        <svg {...base}>
          <path d="M6.5 4h7.5l4 4v5.5M14 4v4h4M6.5 4v15.5a1 1 0 0 0 1 1H12" />
          <circle cx="15.8" cy="16.8" r="3" />
          <path d="M18 19l2.2 2.2" />
        </svg>
      );
    case 'character.bubble':
      // Exact translate speech bubble with 'A' as seen in Screenshot 1 & 5
      return (
        <svg {...base}>
          <path d="M4.5 5.5h15a1.8 1.8 0 0 1 1.8 1.8v8.4a1.8 1.8 0 0 1-1.8 1.8h-9.2L6 20.8v-3.3H4.5a1.8 1.8 0 0 1-1.8-1.8V7.3a1.8 1.8 0 0 1 1.8-1.8z" />
          <path d="M9.5 14l2.5-6 2.5 6M10.3 12.2h3.4" strokeWidth={1.6} />
        </svg>
      );
    case 'link':
      return (
        <svg {...base} strokeWidth={1.9}>
          <path d="M10.2 13.8a4.2 4.2 0 0 0 5.95 0l2.6-2.6a4.2 4.2 0 1 0-5.95-5.95l-1.5 1.5" />
          <path d="M13.8 10.2a4.2 4.2 0 0 0-5.95 0l-2.6 2.6a4.2 4.2 0 1 0 5.95 5.95l1.5-1.5" />
        </svg>
      );
    case 'checkmark':
      return (
        <svg {...base} strokeWidth={2.4}>
          <path d="M5 12.5l4.5 4.5L19 7.5" />
        </svg>
      );
    case 'checkmark.circle.fill':
      return (
        <svg {...base} fill={color} stroke="none">
          <circle cx="12" cy="12" r="10" />
          <path d="M7.6 12.3l2.9 2.9 6-6.2" fill="none" stroke="#161618" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      );
    case 'star':
      return (
        <svg {...base}>
          <path d="M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.7L12 16.8l-5.1 2.7 1-5.7-4.1-4 5.7-.8L12 3.8z" />
        </svg>
      );
    case 'star.fill':
      return (
        <svg {...base} fill={color} stroke={color}>
          <path d="M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.7L12 16.8l-5.1 2.7 1-5.7-4.1-4 5.7-.8L12 3.8z" />
        </svg>
      );
    case 'star.square.on.square':
      return (
        <svg {...base}>
          <rect x="4" y="4" width="12.5" height="12.5" rx="2.5" />
          <path d="M16.5 8.5H18a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2h-7.5a2 2 0 0 1-2-2v-1.5" />
          <path d="M10.2 7.5l.9 1.9 2.1.3-1.5 1.4.4 2.1-1.9-1-1.9 1 .4-2.1-1.5-1.4 2.1-.3.9-1.9z" fill={color} stroke="none" />
        </svg>
      );
    case 'pin':
    case 'pin.fill':
      return (
        <svg {...base} fill={name === 'pin.fill' ? color : 'none'}>
          <path d="M9 4h6l-1 5.5 3.5 3.5H6.5L10 9.5 9 4z" />
          <path d="M12 13v7" />
        </svg>
      );
    case 'pin.slash':
      return (
        <svg {...base}>
          <path d="M9 4h6l-.8 4.4M17.5 13H6.5L10 9.5M12 13v7M4 4l16 16" />
        </svg>
      );
    case 'rectangle.split.2x1':
      return (
        <svg {...base}>
          <rect x="3.5" y="5" width="17" height="14" rx="2.4" />
          <path d="M12 5v14" />
        </svg>
      );
    case 'rectangle.split.3x1':
      return (
        <svg {...base}>
          <rect x="3.5" y="5" width="17" height="14" rx="2.4" />
          <path d="M9.2 5v14M14.8 5v14" />
        </svg>
      );
    case 'square.on.square':
      return (
        <svg {...base}>
          <rect x="4.5" y="4.5" width="11" height="11" rx="2.2" />
          <path d="M15.5 9h2a2 2 0 0 1 2 2v6.5a2 2 0 0 1-2 2H11a2 2 0 0 1-2-2v-2" />
        </svg>
      );
    case 'square.and.pencil':
      return (
        <svg {...base}>
          <path d="M12 5H6.5A2.5 2.5 0 0 0 4 7.5v10A2.5 2.5 0 0 0 6.5 20h10a2.5 2.5 0 0 0 2.5-2.5V12" />
          <path d="M18.2 4.3a2 2 0 0 1 2.8 2.8L12.5 15.6 9 16.5l.9-3.5 8.3-8.7z" />
        </svg>
      );
    case 'list.bullet':
      return (
        <svg {...base}>
          <path d="M9 7h11M9 12h11M9 17h11" />
          <circle cx="5" cy="7" r="1.1" fill={color} stroke="none" />
          <circle cx="5" cy="12" r="1.1" fill={color} stroke="none" />
          <circle cx="5" cy="17" r="1.1" fill={color} stroke="none" />
        </svg>
      );
    case 'list.bullet.rectangle':
      return (
        <svg {...base}>
          <rect x="3.5" y="5" width="17" height="14" rx="2.4" />
          <path d="M10 9.5h7M10 14.5h7" />
          <circle cx="7" cy="9.5" r="0.9" fill={color} stroke="none" />
          <circle cx="7" cy="14.5" r="0.9" fill={color} stroke="none" />
        </svg>
      );
    case 'puzzlepiece.extension':
      return (
        <svg {...base}>
          <path d="M5 7a2 2 0 0 1 2-2h3.5a2 2 0 0 1 4 0H18a2 2 0 0 1 2 2v3.2a2.2 2.2 0 0 1 0 4.4V18a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-3.4a2.2 2.2 0 1 0 0-4.4V7z" />
        </svg>
      );
    case 'checkmark.shield':
    case 'checkmark.shield.fill':
      return (
        <svg {...base}>
          <path
            d="M12 3.5l7 2.8v5.5c0 4.4-2.9 7.8-7 9.2-4.1-1.4-7-4.8-7-9.2V6.3l7-2.8z"
            fill={name === 'checkmark.shield.fill' ? color : 'none'}
          />
          <path
            d="M9 12.2l2.1 2.1 4.1-4.3"
            stroke={name === 'checkmark.shield.fill' ? '#161618' : color}
            strokeWidth={2}
          />
        </svg>
      );
    case 'shield.slash':
      return (
        <svg {...base}>
          <path d="M7.5 5.2L12 3.5l7 2.8v5.5c0 2.1-.6 4-1.7 5.5" />
          <path d="M5 7.4v4.4c0 4.4 2.9 7.8 7 9.2 1.2-.4 2.3-1 3.2-1.8" />
          <path d="M4 4l16 16" />
        </svg>
      );
    case 'shield.lefthalf.filled':
      return (
        <svg {...base}>
          <path d="M12 3.5l7 2.8v5.5c0 4.4-2.9 7.8-7 9.2-4.1-1.4-7-4.8-7-9.2V6.3l7-2.8z" />
          <path d="M12 3.5v17.5c-4.1-1.4-7-4.8-7-9.2V6.3l7-2.8z" fill={color} stroke="none" />
        </svg>
      );
    case 'ellipsis':
      return (
        <svg {...base} fill={color} stroke="none">
          <circle cx="5.5" cy="12" r="1.7" />
          <circle cx="12" cy="12" r="1.7" />
          <circle cx="18.5" cy="12" r="1.7" />
        </svg>
      );
    case 'ellipsis.vertical':
      return (
        <svg {...base} fill={color} stroke="none">
          <circle cx="12" cy="5.5" r="1.7" />
          <circle cx="12" cy="12" r="1.7" />
          <circle cx="12" cy="18.5" r="1.7" />
        </svg>
      );
    case 'clock.arrow.circlepath':
      return (
        <svg {...base}>
          <path d="M4.2 12A7.8 7.8 0 1 0 6.5 6.5" />
          <path d="M4.2 5v3.5h3.5" />
          <path d="M12 8.2V12l2.8 1.7" />
        </svg>
      );
    case 'clock':
      return (
        <svg {...base}>
          <circle cx="12" cy="12" r="8.5" />
          <path d="M12 7.5V12l3 2" />
        </svg>
      );
    case 'bookmark':
      return (
        <svg {...base}>
          <path d="M6.5 4.5h11a1.5 1.5 0 0 1 1.5 1.5v14l-7-4-7 4V6a1.5 1.5 0 0 1 1.5-1.5z" />
        </svg>
      );
    case 'folder':
      return (
        <svg {...base}>
          <path d="M3.5 7.5A2 2 0 0 1 5.5 5.5h4.2l2 2h6.8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2v-10z" />
        </svg>
      );
    case 'globe':
      return (
        <svg {...base}>
          <circle cx="12" cy="12" r="8.5" />
          <path d="M3.5 12h17M12 3.5c2.6 2.3 3.9 5.1 3.9 8.5s-1.3 6.2-3.9 8.5c-2.6-2.3-3.9-5.1-3.9-8.5S9.4 5.8 12 3.5z" />
        </svg>
      );
    case 'printer':
      return (
        <svg {...base}>
          <path d="M7 9V4.5h10V9" />
          <rect x="4" y="9" width="16" height="8" rx="2" />
          <path d="M7 14.5h10V20H7z" />
        </svg>
      );
    case 'info.circle':
      return (
        <svg {...base}>
          <circle cx="12" cy="12" r="8.8" />
          <path d="M12 11.2v5" />
          <circle cx="12" cy="8.2" r="0.9" fill={color} stroke="none" />
        </svg>
      );
    case 'gearshape':
      return (
        <svg {...base}>
          <circle cx="12" cy="12" r="3.2" />
          <path d="M12 3.5v2.2M12 18.3v2.2M3.5 12h2.2M18.3 12h2.2M6 6l1.6 1.6M16.4 16.4L18 18M18 6l-1.6 1.6M7.6 16.4L6 18" />
        </svg>
      );
    case 'pencil':
      return (
        <svg {...base}>
          <path d="M16.8 4.4a2.1 2.1 0 0 1 3 3L8.5 18.7 4 20l1.3-4.5L16.8 4.4z" />
        </svg>
      );
    case 'person.crop.square':
      return (
        <svg {...base}>
          <rect x="4" y="4" width="16" height="16" rx="3" />
          <circle cx="12" cy="9.8" r="2.6" />
          <path d="M7.5 18.5c.8-2.4 2.5-3.6 4.5-3.6s3.7 1.2 4.5 3.6" />
        </svg>
      );
    case 'person.2':
      return (
        <svg {...base}>
          <circle cx="9" cy="8.8" r="2.8" />
          <path d="M3.8 18.5c.6-2.8 2.6-4.2 5.2-4.2s4.6 1.4 5.2 4.2" />
          <circle cx="16.2" cy="9.5" r="2.2" />
          <path d="M15.5 14.7c2 .3 3.7 1.5 4.4 3.8" />
        </svg>
      );
    case 'square.and.arrow.down':
      return (
        <svg {...base}>
          <path d="M12 4v10M8.8 10.8L12 14l3.2-3.2" />
          <path d="M5 12v6a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-6" />
        </svg>
      );
    case 'speaker.wave.2':
      return (
        <svg {...base}>
          <path d="M5 9.5h3.5L13 5.5v13l-4.5-4H5z" fill={color} />
          <path d="M16.5 9a4.5 4.5 0 0 1 0 6M19 6.8a7.8 7.8 0 0 1 0 10.4" />
        </svg>
      );
    case 'speaker.slash':
      return (
        <svg {...base}>
          <path d="M5 9.5h3.5L13 5.5v13l-4.5-4H5z" />
          <path d="M4 4l16 16" />
        </svg>
      );
    case 'slider.horizontal.3':
      return (
        <svg {...base}>
          <path d="M4 7h10M18 7h2M4 12h4M12 12h8M4 17h8M16 17h4" />
          <circle cx="16" cy="7" r="1.8" />
          <circle cx="10" cy="12" r="1.8" />
          <circle cx="14" cy="17" r="1.8" />
        </svg>
      );
    case 'cpu':
      return (
        <svg {...base}>
          <rect x="6.5" y="6.5" width="11" height="11" rx="2" />
          <rect x="9.5" y="9.5" width="5" height="5" rx="0.8" />
          <path d="M9.5 3.5v3M14.5 3.5v3M9.5 17.5v3M14.5 17.5v3M3.5 9.5h3M3.5 14.5h3M17.5 9.5h3M17.5 14.5h3" />
        </svg>
      );
    case 'bolt.fill':
      return (
        <svg {...base} fill={color} stroke="none">
          <path d="M13.3 2.8L4.8 13.5h6.1l-1.2 7.7 8.5-10.7h-6.1l1.2-7.7z" />
        </svg>
      );
    case 'cookie':
      // circle.hexagongrid as in Screenshot 2 ("Cookies and site data")
      return (
        <svg {...base} strokeWidth={1.6}>
          <circle cx="12" cy="12" r="1.8" />
          <circle cx="12" cy="6.2" r="1.6" />
          <circle cx="12" cy="17.8" r="1.6" />
          <circle cx="7" cy="9.1" r="1.6" />
          <circle cx="17" cy="9.1" r="1.6" />
          <circle cx="7" cy="14.9" r="1.6" />
          <circle cx="17" cy="14.9" r="1.6" />
        </svg>
      );
    case 'trash':
      return (
        <svg {...base}>
          <path d="M4.5 7h15M9 7V4.8a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1V7M7 7l.8 12.2a1.5 1.5 0 0 0 1.5 1.3h5.4a1.5 1.5 0 0 0 1.5-1.3L17 7" />
        </svg>
      );
    case 'moon.zzz':
      return (
        <svg {...base}>
          <path d="M17.5 15.5A6.5 6.5 0 0 1 8.5 6.5a6.5 6.5 0 1 0 9 9z" />
          <path d="M14 5h4l-4 4h4" strokeWidth={1.5} />
        </svg>
      );
    case 'memorychip':
      return (
        <svg {...base}>
          <rect x="6" y="5" width="12" height="14" rx="2" />
          <path d="M9.5 9h5M9.5 12h5M9.5 15h3M3.5 8.5h2.5M3.5 12h2.5M3.5 15.5h2.5M18 8.5h2.5M18 12h2.5M18 15.5h2.5" />
        </svg>
      );
    case 'return':
      return (
        <svg {...base} strokeWidth={2}>
          <path d="M18 6v5a2 2 0 0 1-2 2H6M9.5 9.5L6 13l3.5 3.5" />
        </svg>
      );
    case 'bag':
      return (
        <svg {...base}>
          <path d="M5.5 8h13l1 11.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5L5.5 8z" />
          <path d="M9 8V6.5a3 3 0 0 1 6 0V8" />
        </svg>
      );
    case 'command':
      return (
        <svg {...base}>
          <path d="M8.5 6a2.5 2.5 0 1 0-2.5 2.5h12A2.5 2.5 0 1 0 15.5 6v12a2.5 2.5 0 1 0 2.5-2.5H6A2.5 2.5 0 1 0 8.5 18V6z" />
        </svg>
      );
    case 'pause.fill':
      return (
        <svg {...base} fill={color} stroke="none">
          <rect x="6" y="5" width="4" height="14" rx="1.2" />
          <rect x="14" y="5" width="4" height="14" rx="1.2" />
        </svg>
      );
    case 'cursorarrow':
      return (
        <svg {...base} fill={color} stroke="none">
          <path d="M5.5 3.5l13 9.2-5.7 1.1 2.7 5.7-2.2 1-2.7-5.7-4.1 3.7z" />
        </svg>
      );
    case 'exclamationmark.shield':
      return (
        <svg {...base}>
          <path d="M12 3.5l7 2.8v5.5c0 4.4-2.9 7.8-7 9.2-4.1-1.4-7-4.8-7-9.2V6.3l7-2.8z" />
          <path d="M12 8.5v4.5" strokeWidth={2} />
          <circle cx="12" cy="15.8" r="0.95" fill={color} stroke="none" />
        </svg>
      );
    case 'doc.text':
      return (
        <svg {...base}>
          <path d="M6.5 4h7.5l4 4v11a1.5 1.5 0 0 1-1.5 1.5h-10A1.5 1.5 0 0 1 5 19V5.5A1.5 1.5 0 0 1 6.5 4z" />
          <path d="M14 4v4h4M8.5 12h7M8.5 15.5h5" />
        </svg>
      );
    default: {
      const _never: never = name;
      return _never;
    }
  }
}

// Crisp site favicons matching real browser icons
export function SiteFavicon({
  kind,
  size = 16,
  isDark = true,
  accent = '#8FAAFF',
  inkTertiary = '#8E8E96',
}: {
  kind: FaviconKey;
  size?: number;
  isDark?: boolean;
  accent?: string;
  inkTertiary?: string;
}) {
  const r = Math.round(size * 0.28);
  switch (kind) {
    case 'start':
      return <SfIcon name="globe" size={size} color={inkTertiary} strokeWidth={1.6} />;
    case 'settings':
      return <SfIcon name="gearshape" size={size} color={accent} strokeWidth={1.8} />;
    case 'github':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" style={{ display: 'block', flexShrink: 0 }}>
          <path
            fill={isDark ? '#F4F4F5' : '#1F2328'}
            d="M12 2C6.48 2 2 6.58 2 12.26c0 4.53 2.87 8.38 6.84 9.74.5.1.68-.22.68-.49 0-.24-.01-.88-.01-1.72-2.78.62-3.37-1.37-3.37-1.37-.45-1.18-1.11-1.5-1.11-1.5-.91-.64.07-.62.07-.62 1 .07 1.53 1.06 1.53 1.06.9 1.57 2.35 1.12 2.92.86.09-.66.35-1.12.63-1.38-2.22-.26-4.56-1.14-4.56-5.08 0-1.12.39-2.04 1.03-2.76-.1-.26-.45-1.31.1-2.72 0 0 .84-.28 2.75 1.05A9.3 9.3 0 0 1 12 6.84c.85 0 1.71.12 2.51.35 1.91-1.33 2.75-1.05 2.75-1.05.55 1.41.2 2.46.1 2.72.64.72 1.03 1.64 1.03 2.76 0 3.95-2.34 4.82-4.57 5.07.36.32.68.94.68 1.9 0 1.38-.01 2.49-.01 2.83 0 .27.18.6.69.49A10.27 10.27 0 0 0 22 12.26C22 6.58 17.52 2 12 2z"
          />
        </svg>
      );
    case 'youtube':
      return (
        <span
          style={{
            width: size,
            height: size,
            display: 'inline-flex',
            alignItems: 'center',
            justifyContent: 'center',
            flexShrink: 0,
          }}
        >
          <svg width={size} height={size * 0.72} viewBox="0 0 24 17" style={{ display: 'block' }}>
            <rect width="24" height="17" rx="4.2" fill="#FF0033" />
            <path d="M9.8 4.8l6.2 3.7-6.2 3.7V4.8z" fill="#FFFFFF" />
          </svg>
        </span>
      );
    case 'wikipedia':
      return (
        <span
          style={{
            width: size,
            height: size,
            borderRadius: r,
            background: '#FFFFFF',
            color: '#111111',
            border: '1px solid rgba(0,0,0,0.12)',
            display: 'inline-grid',
            placeItems: 'center',
            fontFamily: 'Georgia, "Times New Roman", serif',
            fontSize: Math.round(size * 0.66),
            fontWeight: 700,
            flexShrink: 0,
          }}
        >
          W
        </span>
      );
    case 'linear':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" style={{ display: 'block', flexShrink: 0 }}>
          <circle cx="12" cy="12" r="10" fill="#5E6AD2" />
          <path d="M6.5 14.2l3.3 3.3M5.8 11.4l6.8 6.8M7.5 8.8l7.7 7.7" stroke="#FFFFFF" strokeWidth="1.9" strokeLinecap="round" />
        </svg>
      );
    case 'figma':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" style={{ display: 'block', flexShrink: 0 }}>
          <rect width="24" height="24" rx="6" fill="#1E1E1E" />
          <circle cx="9.8" cy="7.5" r="2.6" fill="#F24E1E" />
          <circle cx="14.2" cy="7.5" r="2.6" fill="#FF7262" />
          <circle cx="9.8" cy="12" r="2.6" fill="#A259FF" />
          <circle cx="14.2" cy="12" r="2.6" fill="#1ABCFE" />
          <circle cx="9.8" cy="16.5" r="2.6" fill="#0ACF83" />
        </svg>
      );
    case 'hn':
      return (
        <span
          style={{
            width: size,
            height: size,
            borderRadius: r,
            background: '#FF6600',
            color: '#FFFFFF',
            display: 'inline-grid',
            placeItems: 'center',
            fontSize: Math.round(size * 0.68),
            fontWeight: 800,
            flexShrink: 0,
          }}
        >
          Y
        </span>
      );
    case 'mdn':
      return (
        <span
          style={{
            width: size,
            height: size,
            borderRadius: r,
            background: isDark ? '#1B1B22' : '#111116',
            color: '#8CB4FF',
            border: '1px solid rgba(140,180,255,0.28)',
            display: 'inline-grid',
            placeItems: 'center',
            fontSize: Math.round(size * 0.62),
            fontWeight: 800,
            flexShrink: 0,
          }}
        >
          M
        </span>
      );
    case 'flights':
      return (
        <span
          style={{
            width: size,
            height: size,
            borderRadius: r,
            background: '#0EA5E9',
            color: '#FFFFFF',
            display: 'inline-grid',
            placeItems: 'center',
            flexShrink: 0,
          }}
        >
          <WorkspaceGlyphIcon name="paperplane" size={Math.round(size * 0.68)} color="#FFFFFF" />
        </span>
      );
    case 'notion':
      return (
        <span
          style={{
            width: size,
            height: size,
            borderRadius: r,
            background: '#FFFFFF',
            color: '#111111',
            border: '1px solid rgba(0,0,0,0.14)',
            display: 'inline-grid',
            placeItems: 'center',
            fontSize: Math.round(size * 0.66),
            fontWeight: 800,
            flexShrink: 0,
          }}
        >
          N
        </span>
      );
    case 'globe':
      return <SfIcon name="globe" size={size} color={inkTertiary} strokeWidth={1.6} />;
    default: {
      const _never: never = kind;
      return _never;
    }
  }
}
