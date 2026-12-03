import type { WorkspaceColorKey } from '../theme/palette';

export type WorkspaceGlyphName =
  | 'house'
  | 'briefcase'
  | 'flask'
  | 'book'
  | 'code'
  | 'cart'
  | 'paperplane'
  | 'star'
  | 'heart'
  | 'music'
  | 'camera'
  | 'gamecontroller';

export const WORKSPACE_GLYPHS: WorkspaceGlyphName[] = [
  'house',
  'briefcase',
  'flask',
  'book',
  'code',
  'cart',
  'paperplane',
  'star',
  'heart',
  'music',
  'camera',
  'gamecontroller',
];

export type FaviconKey =
  | 'start'
  | 'github'
  | 'wikipedia'
  | 'youtube'
  | 'hn'
  | 'figma'
  | 'linear'
  | 'mdn'
  | 'flights'
  | 'notion'
  | 'settings'
  | 'globe';

export type MockPageKind =
  | 'start'
  | 'github'
  | 'wikipedia'
  | 'hn'
  | 'linear'
  | 'figma'
  | 'flights'
  | 'mdn'
  | 'settings'
  | 'generic';

export interface BrowserTab {
  id: string;
  title: string;
  url: string;
  favicon: FaviconKey;
  pageKind: MockPageKind;
  workspaceId: string;
  isPinned: boolean;
  groupId: string | null;
  lastShownBucket: 'today' | 'earlier';
  isAudible: boolean;
  isMuted: boolean;
  isAsleep: boolean;
  isLoading: boolean;
  zoomPercent: number;
  canGoBack: boolean;
  canGoForward: boolean;
  adsBlocked: number;
  requestsMade: number;
  memoryMb: number;
  historyBack: Array<{ title: string; url: string; pageKind: MockPageKind; favicon: FaviconKey }>;
  historyForward: Array<{ title: string; url: string; pageKind: MockPageKind; favicon: FaviconKey }>;
}

export interface TabGroup {
  id: string;
  name: string;
  color: string;
  collapsed: boolean;
}

export interface Workspace {
  id: string;
  name: string;
  glyph: WorkspaceGlyphName;
  color: WorkspaceColorKey;
}

export interface SplitPair {
  left: string;
  right: string;
}

export type TabRun =
  | { kind: 'tab'; id: string; tab: BrowserTab }
  | { kind: 'group'; id: string; group: TabGroup; members: BrowserTab[] }
  | { kind: 'split'; id: string; left: BrowserTab; right: BrowserTab };

export type BookmarksBarVisibility = 'alwaysShow' | 'onlyOnStartPage' | 'alwaysHide';

export interface BookmarkNode {
  id: string;
  title: string;
  url?: string;
  favicon?: FaviconKey;
  isFolder: boolean;
  children?: BookmarkNode[];
}

export type MoonPhaseKind = 'new' | 'crescent' | 'quarter' | 'gibbous' | 'full';

export interface UserProfile {
  id: string;
  name: string;
  colorIndex: number;
  isDefault: boolean;
  moonPhase: MoonPhaseKind;
}

export interface ExtensionItem {
  id: string;
  name: string;
  shortLabel: string;
  color: string;
  badge?: string;
  pinned: boolean;
  enabled: boolean;
}

export type AgentModeStatus = 'idle' | 'working' | 'needs_ok';

export interface AgentMessage {
  id: string;
  role: 'person' | 'agent_done' | 'agent_steps' | 'agent_permission';
  text: string;
  statusLine?: string;
  steps?: Array<{ text: string; done: boolean; failed?: boolean; detail?: string }>;
  sourceHost?: string;
  sourceTitle?: string;
  permissionButton?: string;
  permissionState?: 'open' | 'allowed' | 'denied';
}

export type CommandBarMode = 'newTab' | 'tab' | 'searchTabs';

export interface WorkspaceHoldState {
  targetWorkspaceId: string;
  workingWorkspaceId: string;
}

export interface WorkspaceDraft {
  editingId: string | null;
  name: string;
  glyph: WorkspaceGlyphName;
  color: WorkspaceColorKey;
  movingTabIds?: string[];
}
