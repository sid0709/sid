// Exact design tokens from Sid Browser 2.75.1 (Theme.swift, WindowChrome.swift, TabStrip.swift, BookmarksBar.swift)

export const SPACE = {
  xs: 4,
  s: 8,
  m: 12,
  l: 16,
  xl: 24,
} as const;

export const RADIUS = {
  card: 14,
  row: 10, // Lively sidebar & menu rows
  menuRow: 12,
  tile: 14,
  popover: 20,
  tab: 12,
  composer: 18,
} as const;

export const GUTTER = 8;

export const WINDOW_CHROME = {
  topHeaderHeight: 44,
  sidebarHeaderHeight: 56,
  pageBarHeight: 56,
  addressHeight: 44,
  addressMaxWidthTop: 640,
  addressMaxWidthSidebar: 560,
  trafficLightsLeading: 16,
  trafficLightsStep: 20,
  trafficLightsReserved: 78,
} as const;

export const SIDEBAR_SIZING = {
  defaultWidth: 248,
  minWidth: 200,
  maxWidth: 360,
  narrowThreeColThreshold: 232,
  favoriteTileHeight: 44,
  rowHeight: 34,
  peekEdgePx: 10,
  peekSlackPx: 32,
} as const;

export const AGENT_SIZING = {
  defaultWidth: 340,
  minWidth: 280,
  maxWidth: 640,
  headerHeight: 48,
} as const;

export const TAB_SIZING = {
  max: 216,
  min: 36,
  activeMin: 76,
  titled: 60,
  spacing: 4,
  pinned: 34,
  newTabButton: 30,
  radius: 12,
  divider: 13, // 1px line + 6px horizontal margin each side
  releaseMin: 48,
  closeReserve: 26,
  rowHeight: 34,
  afterTabs: 30 + 48 + 2 * 4,
} as const;

export const BOOKMARKS_SIZING = {
  height: 38,
  chipHeight: 28,
  maxTitleWidth: 160,
  spacing: 6,
  inset: 6,
  overflowWidth: 32,
} as const;

export const MOTION = {
  layout: '220ms cubic-bezier(0.2, 0.9, 0.25, 1)',
  hover: '120ms ease-out',
} as const;
