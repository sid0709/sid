import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  GROUP_COLORS,
  INCOGNITO_THEME,
  THEME_PRESETS,
  WORKSPACE_COLOR_ORDER,
  computePalette,
  type Palette,
  type ThemeAppearance,
  type ThemeColorStop,
  type ThemeSettings,
} from '../theme/palette';
import { AGENT_SIZING, SIDEBAR_SIZING } from '../theme/tokens';
import {
  INITIAL_BOOKMARKS,
  INITIAL_EXTENSIONS,
  INITIAL_GROUPS,
  INITIAL_PROFILES,
  INITIAL_TABS,
  INITIAL_WORKSPACES,
  SAMPLE_AGENT_MESSAGES_DONE,
  SAMPLE_AGENT_MESSAGES_NEEDS_OK,
  SAMPLE_AGENT_MESSAGES_WORKING,
} from './initialData';
import {
  WORKSPACE_GLYPHS,
  type AgentMessage,
  type AgentModeStatus,
  type BookmarkNode,
  type BookmarksBarVisibility,
  type BrowserTab,
  type CommandBarMode,
  type ExtensionItem,
  type FaviconKey,
  type MockPageKind,
  type SplitPair,
  type TabGroup,
  type TabRun,
  type UserProfile,
  type Workspace,
  type WorkspaceDraft,
  type WorkspaceHoldState,
} from './types';

function inferMockPage(rawUrl: string): {
  url: string;
  title: string;
  favicon: FaviconKey;
  pageKind: MockPageKind;
} {
  const trimmed = rawUrl.trim();
  if (!trimmed || trimmed === 'sid://start') {
    return { url: 'sid://start', title: 'Start Page', favicon: 'start', pageKind: 'start' };
  }
  if (trimmed.startsWith('sid://settings')) {
    return { url: trimmed, title: 'Settings', favicon: 'settings', pageKind: 'settings' };
  }
  const hasScheme = /^https?:\/\//i.test(trimmed);
  const looksLikeDomain = /^[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?(\/.*)?$/i.test(trimmed);
  const url = hasScheme
    ? trimmed
    : looksLikeDomain
      ? `https://${trimmed}`
      : `https://www.google.com/search?q=${encodeURIComponent(trimmed)}`;

  const low = url.toLowerCase();
  if (low.includes('github.com')) {
    return { url, title: 'GitHub · Change is constant', favicon: 'github', pageKind: 'github' };
  }
  if (low.includes('wikipedia.org')) {
    return { url, title: 'Sloth — Wikipedia', favicon: 'wikipedia', pageKind: 'wikipedia' };
  }
  if (low.includes('ycombinator.com')) {
    return { url, title: 'Hacker News', favicon: 'hn', pageKind: 'hn' };
  }
  if (low.includes('linear.app')) {
    return { url, title: 'SID-266 · Lively Design System — Linear', favicon: 'linear', pageKind: 'linear' };
  }
  if (low.includes('figma.com')) {
    return { url, title: 'Lively Browser Shell v2.75 — Figma', favicon: 'figma', pageKind: 'figma' };
  }
  if (low.includes('developer.mozilla.org') || low.includes('mdn')) {
    return { url, title: 'MDN Web Docs', favicon: 'mdn', pageKind: 'mdn' };
  }
  if (low.includes('skyways') || low.includes('flight')) {
    return { url, title: 'SFO → NRT Direct Flights · Checkout', favicon: 'flights', pageKind: 'flights' };
  }
  try {
    const parsed = new URL(url);
    const host = parsed.hostname.replace(/^www\./, '');
    return { url, title: host, favicon: 'globe', pageKind: 'generic' };
  } catch {
    return { url, title: trimmed, favicon: 'globe', pageKind: 'generic' };
  }
}

export function getHostOfUrl(url: string): string {
  if (!url || url.startsWith('sid://')) return '';
  try {
    const u = new URL(url);
    return u.hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

export function getPathDisplay(url: string): string {
  if (!url || url.startsWith('sid://')) return '';
  try {
    const u = new URL(url);
    const parts = u.pathname.split('/').filter(Boolean).map((p) => {
      try {
        return decodeURIComponent(p);
      } catch {
        return p;
      }
    });
    return parts.length > 0 ? '/ ' + parts.join(' / ') : '';
  } catch {
    return '';
  }
}

export function useBrowserState() {
  // Layout & Window Chrome
  const [verticalLayout, setVerticalLayout] = useState<boolean>(true);
  const [sidebarHidden, setSidebarHidden] = useState<boolean>(false);
  const [sidebarWidth, setSidebarWidth] = useState<number>(SIDEBAR_SIZING.defaultWidth);
  const [showAgent, setShowAgent] = useState<boolean>(false);
  const [agentWidth, setAgentWidth] = useState<number>(AGENT_SIZING.defaultWidth);
  const [showHomeButton, setShowHomeButton] = useState<boolean>(false);
  const [isFullScreen, setIsFullScreen] = useState<boolean>(false);

  // Theme & Appearance (Default: Sid dark as in user's screenshots!)
  const [themeSettings, setThemeSettings] = useState<ThemeSettings>({
    ...THEME_PRESETS[0].settings,
    appearance: 'dark',
  });
  const [isIncognito, setIsIncognito] = useState<boolean>(false);
  const [isGuest, setIsGuest] = useState<boolean>(false);

  // Workspaces
  const [workspaces, setWorkspaces] = useState<Workspace[]>(INITIAL_WORKSPACES);
  const [activeWorkspaceId, setActiveWorkspaceId] = useState<string>('ws-main');
  const [lastShownByWorkspace, setLastShownByWorkspace] = useState<Record<string, string>>({
    'ws-main': 'tab-start',
    'ws-work': 'tab-eng-gh',
    'ws-research': 'tab-res-figma',
  });
  const [editingWorkspace, setEditingWorkspace] = useState<WorkspaceDraft | null>(null);
  const [workspaceHold, setWorkspaceHold] = useState<WorkspaceHoldState | null>(null);

  // Tabs, Groups & Split View
  const [tabs, setTabs] = useState<BrowserTab[]>(INITIAL_TABS);
  const [activeTabId, setActiveTabId] = useState<string>('tab-start');
  const [groups, setGroups] = useState<TabGroup[]>(INITIAL_GROUPS);
  const [split, setSplit] = useState<SplitPair | null>(null);
  const [splitRatio, setSplitRatio] = useState<number>(0.5);
  const [splitPickerTabId, setSplitPickerTabId] = useState<string | null>(null);
  const [closedTabsStack, setClosedTabsStack] = useState<BrowserTab[]>([]);
  const [draggedTabId, setDraggedTabId] = useState<string | null>(null);

  // Bookmarks, Profiles, Shields, Extensions
  const [bookmarks, setBookmarks] = useState<BookmarkNode[]>(INITIAL_BOOKMARKS);
  const [bookmarksBarVisibility, setBookmarksBarVisibility] =
    useState<BookmarksBarVisibility>('alwaysShow');
  const [profiles, setProfiles] = useState<UserProfile[]>(INITIAL_PROFILES);
  const [activeProfileId, setActiveProfileId] = useState<string>('default');
  const [showProfilesWindow, setShowProfilesWindow] = useState<boolean>(false);
  const [showProfilesOnStartup, setShowProfilesOnStartup] = useState<boolean>(true);
  const [extensions, setExtensions] = useState<ExtensionItem[]>(INITIAL_EXTENSIONS);
  const [shieldsGlobalEnabled, setShieldsGlobalEnabled] = useState<boolean>(true);
  const [shieldsDisabledHosts, setShieldsDisabledHosts] = useState<string[]>([]);
  const [aboutPageTabId, setAboutPageTabId] = useState<string | null>(null);

  // Overlays & Find
  const [commandBarMode, setCommandBarMode] = useState<CommandBarMode | null>(null);
  const [addressEditTrigger, setAddressEditTrigger] = useState<number>(0);
  const [findOpen, setFindOpen] = useState<boolean>(false);
  const [findQuery, setFindQuery] = useState<string>('');

  // Agent state (lightweight interactive demo for chrome integration!)
  const [agentStatus, setAgentStatus] = useState<AgentModeStatus>('idle');
  const [agentDrivenTabId, setAgentDrivenTabId] = useState<string | null>(null);
  const [agentGoal, setAgentGoal] = useState<string>('');
  const [agentElapsedSec, setAgentElapsedSec] = useState<number>(0);
  const [agentMessages, setAgentMessages] = useState<AgentMessage[]>([]);
  const [agentModel, setAgentModel] = useState<string>('anthropic/claude-sonnet-5.5');
  const [agentViewMode, setAgentViewMode] = useState<'image' | 'dom' | 'hybrid'>('hybrid');
  const [agentAutonomy, setAgentAutonomy] = useState<'ask' | 'auto'>('ask');
  const [agentDraft, setAgentDraft] = useState<string>('');

  // Timer for live working seconds in AskCapsule, SidebarAgentRow, and AgentPanel header
  useEffect(() => {
    if (agentStatus === 'idle') return;
    const id = window.setInterval(() => {
      setAgentElapsedSec((s) => s + 1);
    }, 1000);
    return () => window.clearInterval(id);
  }, [agentStatus]);

  // Resolved palette
  const effectiveTheme = isIncognito ? INCOGNITO_THEME : themeSettings;
  const isDark = effectiveTheme.appearance === 'light' ? false : true;
  const palette: Palette = useMemo(
    () => computePalette(effectiveTheme, isDark),
    [effectiveTheme, isDark],
  );

  const activeWorkspace = useMemo(
    () => workspaces.find((w) => w.id === activeWorkspaceId) ?? workspaces[0],
    [workspaces, activeWorkspaceId],
  );
  const hasWorkspaces = workspaces.length > 1;

  const activeTab = useMemo(
    () => tabs.find((t) => t.id === activeTabId) ?? tabs[0],
    [tabs, activeTabId],
  );

  const activeProfile = useMemo(
    () => profiles.find((p) => p.id === activeProfileId) ?? profiles[0],
    [profiles, activeProfileId],
  );

  const shownSplit = useMemo(() => {
    if (!split) return null;
    if (split.left !== activeTabId && split.right !== activeTabId) return null;
    const leftTab = tabs.find((t) => t.id === split.left);
    const rightTab = tabs.find((t) => t.id === split.right);
    if (!leftTab || !rightTab) return null;
    return { left: leftTab, right: rightTab };
  }, [split, activeTabId, tabs]);

  // Does a tab belong to the currently visible workspace?
  const isInShownWorkspace = useCallback(
    (tab: BrowserTab) => tab.isPinned || tab.workspaceId === activeWorkspaceId,
    [activeWorkspaceId],
  );

  // Build TabRuns (pinned tabs first, then groups/splits/tabs in shown workspace)
  const buildRuns = useCallback(
    (filterFn?: (tab: BrowserTab) => boolean): TabRun[] => {
      const visible = tabs.filter((t) => isInShownWorkspace(t) && (filterFn ? filterFn(t) : true));
      const pinned = visible.filter((t) => t.isPinned);
      const unpinned = visible.filter((t) => !t.isPinned);

      const runs: TabRun[] = pinned.map((t) => ({ kind: 'tab', id: `t-${t.id}`, tab: t }));
      const consumed = new Set<string>();

      for (let i = 0; i < unpinned.length; i += 1) {
        const tab = unpinned[i];
        if (consumed.has(tab.id)) continue;

        if (tab.groupId) {
          const group = groups.find((g) => g.id === tab.groupId);
          if (group) {
            const members = unpinned.filter((m) => m.groupId === group.id);
            members.forEach((m) => consumed.add(m.id));
            runs.push({ kind: 'group', id: `g-${group.id}`, group, members });
            continue;
          }
        }

        if (split && (split.left === tab.id || split.right === tab.id)) {
          const left = unpinned.find((t) => t.id === split.left);
          const right = unpinned.find((t) => t.id === split.right);
          if (left && right && !left.groupId && !right.groupId) {
            consumed.add(left.id);
            consumed.add(right.id);
            runs.push({ kind: 'split', id: `s-${left.id}`, left, right });
            continue;
          }
        }

        consumed.add(tab.id);
        runs.push({ kind: 'tab', id: `t-${tab.id}`, tab });
      }
      return runs;
    },
    [tabs, isInShownWorkspace, groups, split],
  );

  const stripRuns = useMemo(() => buildRuns(), [buildRuns]);
  const sidebarUnpinnedRuns = useMemo(() => buildRuns((t) => !t.isPinned), [buildRuns]);
  const pinnedTabs = useMemo(() => tabs.filter((t) => t.isPinned), [tabs]);

  const ownTabsOfWorkspace = useCallback(
    (wsId: string) => tabs.filter((t) => !t.isPinned && t.workspaceId === wsId),
    [tabs],
  );

  const agentWorksInWorkspace = useCallback(
    (wsId: string) => {
      if (agentStatus === 'idle' || !agentDrivenTabId) return false;
      const driven = tabs.find((t) => t.id === agentDrivenTabId);
      return Boolean(driven && !driven.isPinned && driven.workspaceId === wsId);
    },
    [agentStatus, agentDrivenTabId, tabs],
  );

  // Select tab (follows workspace if tab belongs to another workspace!)
  const selectTab = useCallback(
    (tabId: string) => {
      const target = tabs.find((t) => t.id === tabId);
      if (!target) return;
      setTabs((prev) =>
        prev.map((t) => (t.id === tabId ? { ...t, isAsleep: false, lastShownBucket: 'today' } : t)),
      );
      if (!target.isPinned && target.workspaceId !== activeWorkspaceId) {
        setActiveWorkspaceId(target.workspaceId);
        setWorkspaceHold(null);
      }
      setActiveTabId(tabId);
      setLastShownByWorkspace((prev) => ({
        ...prev,
        [target.isPinned ? activeWorkspaceId : target.workspaceId]: tabId,
      }));
    },
    [tabs, activeWorkspaceId],
  );

  const openNewTab = useCallback(
    (rawUrl?: string, opts?: { afterTabId?: string; activate?: boolean; groupId?: string | null }) => {
      const info = inferMockPage(rawUrl ?? 'sid://start');
      const id = `tab-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      const newTab: BrowserTab = {
        id,
        title: info.title,
        url: info.url,
        favicon: info.favicon,
        pageKind: info.pageKind,
        workspaceId: activeWorkspaceId,
        isPinned: false,
        groupId: opts?.groupId ?? null,
        lastShownBucket: 'today',
        isAudible: false,
        isMuted: false,
        isAsleep: false,
        isLoading: info.pageKind !== 'start' && info.pageKind !== 'settings',
        zoomPercent: 100,
        canGoBack: false,
        canGoForward: false,
        adsBlocked: info.pageKind === 'start' ? 0 : 3,
        requestsMade: info.pageKind === 'start' ? 0 : 28,
        memoryMb: 54,
        historyBack: [],
        historyForward: [],
      };

      setTabs((prev) => {
        if (opts?.afterTabId) {
          const idx = prev.findIndex((t) => t.id === opts.afterTabId);
          if (idx >= 0) {
            const next = [...prev];
            next.splice(idx + 1, 0, newTab);
            return next;
          }
        }
        return [...prev, newTab];
      });

      if (opts?.activate !== false) {
        setActiveTabId(id);
        setLastShownByWorkspace((prev) => ({ ...prev, [activeWorkspaceId]: id }));
      }

      if (newTab.isLoading) {
        window.setTimeout(() => {
          setTabs((prev) => prev.map((t) => (t.id === id ? { ...t, isLoading: false } : t)));
        }, 420);
      }
      return id;
    },
    [activeWorkspaceId],
  );

  const navigateTab = useCallback((tabId: string, rawUrl: string) => {
    const info = inferMockPage(rawUrl);
    setSplitPickerTabId((prev) => (prev === tabId ? null : prev));
    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId) return t;
        const backItem = { title: t.title, url: t.url, pageKind: t.pageKind, favicon: t.favicon };
        return {
          ...t,
          title: info.title,
          url: info.url,
          favicon: info.favicon,
          pageKind: info.pageKind,
          isLoading: info.pageKind !== 'start' && info.pageKind !== 'settings',
          canGoBack: true,
          canGoForward: false,
          historyBack: [...t.historyBack, backItem].slice(-15),
          historyForward: [],
        };
      }),
    );
    window.setTimeout(() => {
      setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isLoading: false } : t)));
    }, 380);
  }, []);

  const goBack = useCallback((tabId: string) => {
    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId || t.historyBack.length === 0) return t;
        const target = t.historyBack[t.historyBack.length - 1];
        const current = { title: t.title, url: t.url, pageKind: t.pageKind, favicon: t.favicon };
        const nextBack = t.historyBack.slice(0, -1);
        return {
          ...t,
          title: target.title,
          url: target.url,
          pageKind: target.pageKind,
          favicon: target.favicon,
          historyBack: nextBack,
          historyForward: [...t.historyForward, current],
          canGoBack: nextBack.length > 0,
          canGoForward: true,
        };
      }),
    );
  }, []);

  const goForward = useCallback((tabId: string) => {
    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId || t.historyForward.length === 0) return t;
        const target = t.historyForward[t.historyForward.length - 1];
        const current = { title: t.title, url: t.url, pageKind: t.pageKind, favicon: t.favicon };
        const nextFwd = t.historyForward.slice(0, -1);
        return {
          ...t,
          title: target.title,
          url: target.url,
          pageKind: target.pageKind,
          favicon: target.favicon,
          historyBack: [...t.historyBack, current],
          historyForward: nextFwd,
          canGoBack: true,
          canGoForward: nextFwd.length > 0,
        };
      }),
    );
  }, []);

  const reloadTab = useCallback((tabId: string) => {
    setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isLoading: true } : t)));
    window.setTimeout(() => {
      setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isLoading: false } : t)));
    }, 480);
  }, []);

  const closeTab = useCallback(
    (tabId: string) => {
      const closing = tabs.find((t) => t.id === tabId);
      if (!closing) return;

      setClosedTabsStack((prev) => [closing, ...prev].slice(0, 12));

      // Clear split if this tab was in it
      if (split && (split.left === tabId || split.right === tabId)) {
        const survivor = split.left === tabId ? split.right : split.left;
        setSplit(null);
        setSplitPickerTabId(null);
        if (activeTabId === tabId) setActiveTabId(survivor);
      }

      const remaining = tabs.filter((t) => t.id !== tabId);
      if (remaining.length === 0) {
        const freshId = `tab-${Date.now()}`;
        const fresh: BrowserTab = {
          id: freshId,
          title: 'Start Page',
          url: 'sid://start',
          favicon: 'start',
          pageKind: 'start',
          workspaceId: activeWorkspaceId,
          isPinned: false,
          groupId: null,
          lastShownBucket: 'today',
          isAudible: false,
          isMuted: false,
          isAsleep: false,
          isLoading: false,
          zoomPercent: 100,
          canGoBack: false,
          canGoForward: false,
          adsBlocked: 0,
          requestsMade: 0,
          memoryMb: 42,
          historyBack: [],
          historyForward: [],
        };
        setTabs([fresh]);
        setActiveTabId(freshId);
        return;
      }

      if (activeTabId === tabId) {
        const ownRemaining = remaining.filter((t) => !t.isPinned && t.workspaceId === activeWorkspaceId);
        if (ownRemaining.length > 0) {
          setActiveTabId(ownRemaining[ownRemaining.length - 1].id);
        } else {
          const pinnedFallback = remaining.find((t) => t.isPinned);
          if (pinnedFallback) {
            setActiveTabId(pinnedFallback.id);
          } else {
            // Create a fresh start tab in this workspace
            const freshId = `tab-${Date.now()}`;
            const fresh: BrowserTab = {
              id: freshId,
              title: 'Start Page',
              url: 'sid://start',
              favicon: 'start',
              pageKind: 'start',
              workspaceId: activeWorkspaceId,
              isPinned: false,
              groupId: null,
              lastShownBucket: 'today',
              isAudible: false,
              isMuted: false,
              isAsleep: false,
              isLoading: false,
              zoomPercent: 100,
              canGoBack: false,
              canGoForward: false,
              adsBlocked: 0,
              requestsMade: 0,
              memoryMb: 42,
              historyBack: [],
              historyForward: [],
            };
            setTabs([...remaining, fresh]);
            setActiveTabId(freshId);
            return;
          }
        }
      }

      setTabs(remaining);
    },
    [tabs, activeTabId, activeWorkspaceId, split],
  );

  const reopenClosedTab = useCallback(() => {
    if (closedTabsStack.length === 0) return;
    const [restored, ...rest] = closedTabsStack;
    setClosedTabsStack(rest);
    setTabs((prev) => [...prev, { ...restored, workspaceId: activeWorkspaceId }]);
    setActiveTabId(restored.id);
  }, [closedTabsStack, activeWorkspaceId]);

  const duplicateTab = useCallback(
    (tabId: string) => {
      const source = tabs.find((t) => t.id === tabId);
      if (!source) return;
      openNewTab(source.url, { afterTabId: source.id, groupId: source.groupId });
    },
    [tabs, openNewTab],
  );

  const togglePinTab = useCallback(
    (tabId: string) => {
      setTabs((prev) =>
        prev.map((t) =>
          t.id === tabId
            ? { ...t, isPinned: !t.isPinned, groupId: !t.isPinned ? null : t.groupId, workspaceId: activeWorkspaceId }
            : t,
        ),
      );
    },
    [activeWorkspaceId],
  );

  const toggleMuteTab = useCallback((tabId: string) => {
    setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isMuted: !t.isMuted } : t)));
  }, []);

  const zoomTab = useCallback((tabId: string, delta: number | 'reset') => {
    const steps = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];
    setTabs((prev) =>
      prev.map((t) => {
        if (t.id !== tabId) return t;
        if (delta === 'reset') return { ...t, zoomPercent: 100 };
        const idx = steps.indexOf(t.zoomPercent);
        const cur = idx === -1 ? 5 : idx;
        const next = Math.min(steps.length - 1, Math.max(0, cur + delta));
        return { ...t, zoomPercent: steps[next] };
      }),
    );
  }, []);

  // Groups
  const toggleGroupCollapse = useCallback((groupId: string) => {
    setGroups((prev) => prev.map((g) => (g.id === groupId ? { ...g, collapsed: !g.collapsed } : g)));
  }, []);

  const renameGroup = useCallback((groupId: string, name: string) => {
    const trimmed = name.trim();
    if (!trimmed) return;
    setGroups((prev) => prev.map((g) => (g.id === groupId ? { ...g, name: trimmed } : g)));
  }, []);

  const recolorGroup = useCallback((groupId: string, color: string) => {
    setGroups((prev) => prev.map((g) => (g.id === groupId ? { ...g, color } : g)));
  }, []);

  const createGroupWithTab = useCallback(
    (tabId: string, name?: string) => {
      const usedColors = new Set(groups.map((g) => g.color));
      const pick = GROUP_COLORS.find((c) => !usedColors.has(c.hex))?.hex ?? '#3D6CF5';
      const gid = `grp-${Date.now()}`;
      setGroups((prev) => [...prev, { id: gid, name: name ?? `Group ${prev.length + 1}`, color: pick, collapsed: false }]);
      setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isPinned: false, groupId: gid } : t)));
    },
    [groups],
  );

  const addTabToGroup = useCallback((tabId: string, groupId: string) => {
    setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, isPinned: false, groupId } : t)));
  }, []);

  const removeTabFromGroup = useCallback((tabId: string) => {
    setTabs((prev) => prev.map((t) => (t.id === tabId ? { ...t, groupId: null } : t)));
  }, []);

  const ungroupAll = useCallback((groupId: string) => {
    setTabs((prev) => prev.map((t) => (t.groupId === groupId ? { ...t, groupId: null } : t)));
    setGroups((prev) => prev.filter((g) => g.id !== groupId));
  }, []);

  // Drag reorder & workspace drop
  const moveTabBefore = useCallback((sourceId: string, targetId: string) => {
    if (sourceId === targetId) return;
    setTabs((prev) => {
      const src = prev.find((t) => t.id === sourceId);
      const dst = prev.find((t) => t.id === targetId);
      if (!src || !dst) return prev;
      const without = prev.filter((t) => t.id !== sourceId);
      const dstIdx = without.findIndex((t) => t.id === targetId);
      const updated: BrowserTab = { ...src, isPinned: dst.isPinned, groupId: dst.groupId };
      without.splice(dstIdx, 0, updated);
      return without;
    });
  }, []);

  const moveTabToWorkspace = useCallback(
    (tabId: string, workspaceId: string) => {
      setTabs((prev) =>
        prev.map((t) => (t.id === tabId ? { ...t, isPinned: false, groupId: null, workspaceId } : t)),
      );
      if (tabId === activeTabId && workspaceId !== activeWorkspaceId) {
        const nextOwn = tabs.find((t) => t.id !== tabId && !t.isPinned && t.workspaceId === activeWorkspaceId);
        if (nextOwn) setActiveTabId(nextOwn.id);
      }
    },
    [activeTabId, activeWorkspaceId, tabs],
  );

  // Split View
  const toggleSplit = useCallback(() => {
    if (shownSplit) {
      setSplit(null);
      setSplitPickerTabId(null);
      return;
    }
    const candidates = tabs.filter((t) => !t.isPinned && t.workspaceId === activeWorkspaceId && t.id !== activeTabId);
    if (candidates.length > 0) {
      const right = candidates[0];
      setSplit({ left: activeTabId, right: right.id });
      setSplitRatio(0.5);
      setSplitPickerTabId(null);
    } else {
      const newId = openNewTab('sid://start', { activate: false });
      setSplit({ left: activeTabId, right: newId });
      setSplitRatio(0.5);
      setSplitPickerTabId(newId);
    }
  }, [shownSplit, tabs, activeWorkspaceId, activeTabId, openNewTab]);

  const splitWithTab = useCallback(
    (otherTabId: string) => {
      if (otherTabId === activeTabId) return;
      setSplit({ left: activeTabId, right: otherTabId });
      setSplitRatio(0.5);
      setSplitPickerTabId(null);
    },
    [activeTabId],
  );

  const addTabToNewSplit = useCallback(() => {
    const newId = openNewTab('sid://start', { activate: false });
    setSplit({ left: activeTabId, right: newId });
    setSplitRatio(0.5);
    setSplitPickerTabId(newId);
    setActiveTabId(newId);
  }, [activeTabId, openNewTab]);

  const fillSplitWithTab = useCallback(
    (chosenId: string) => {
      if (!split || !splitPickerTabId) return;
      const oldPickerId = splitPickerTabId;
      const nextSplit: SplitPair =
        split.left === oldPickerId
          ? { left: chosenId, right: split.right }
          : { left: split.left, right: chosenId };
      setSplit(nextSplit);
      setSplitPickerTabId(null);
      setTabs((prev) => prev.filter((t) => t.id !== oldPickerId));
      setActiveTabId(chosenId);
    },
    [split, splitPickerTabId],
  );

  const swapSplit = useCallback(() => {
    setSplit((prev) => (prev ? { left: prev.right, right: prev.left } : null));
  }, []);

  const closeSplit = useCallback(() => {
    setSplit(null);
    setSplitPickerTabId(null);
  }, []);

  // Workspaces
  const showWorkspace = useCallback(
    (wsId: string, confirmed = false) => {
      if (wsId === activeWorkspaceId) {
        setWorkspaceHold(null);
        return;
      }
      if (!confirmed && agentWorksInWorkspace(activeWorkspaceId)) {
        setWorkspaceHold({ targetWorkspaceId: wsId, workingWorkspaceId: activeWorkspaceId });
        return;
      }
      setWorkspaceHold(null);
      setActiveWorkspaceId(wsId);
      const lastId = lastShownByWorkspace[wsId];
      const lastTab = tabs.find((t) => t.id === lastId && (t.isPinned || t.workspaceId === wsId));
      if (lastTab) {
        setActiveTabId(lastTab.id);
        return;
      }
      const firstOwn = tabs.find((t) => !t.isPinned && t.workspaceId === wsId);
      if (firstOwn) {
        setActiveTabId(firstOwn.id);
        return;
      }
      // Open a start tab in the newly shown workspace
      const freshId = `tab-${Date.now()}`;
      setTabs((prev) => [
        ...prev,
        {
          id: freshId,
          title: 'Start Page',
          url: 'sid://start',
          favicon: 'start',
          pageKind: 'start',
          workspaceId: wsId,
          isPinned: false,
          groupId: null,
          lastShownBucket: 'today',
          isAudible: false,
          isMuted: false,
          isAsleep: false,
          isLoading: false,
          zoomPercent: 100,
          canGoBack: false,
          canGoForward: false,
          adsBlocked: 0,
          requestsMade: 0,
          memoryMb: 42,
          historyBack: [],
          historyForward: [],
        },
      ]);
      setActiveTabId(freshId);
    },
    [activeWorkspaceId, agentWorksInWorkspace, lastShownByWorkspace, tabs],
  );

  const beginNewWorkspace = useCallback(
    (movingTabIds?: string[]) => {
      const usedColors = new Set(workspaces.map((w) => w.color));
      const usedGlyphs = new Set(workspaces.map((w) => w.glyph));
      setEditingWorkspace({
        editingId: null,
        name: `Workspace ${workspaces.length + 1}`,
        glyph: WORKSPACE_GLYPHS.find((g) => !usedGlyphs.has(g)) ?? 'star',
        color: WORKSPACE_COLOR_ORDER.find((c) => !usedColors.has(c)) ?? 'blue',
        movingTabIds,
      });
    },
    [workspaces],
  );

  const beginEditingWorkspace = useCallback((ws: Workspace) => {
    setEditingWorkspace({
      editingId: ws.id,
      name: ws.name,
      glyph: ws.glyph,
      color: ws.color,
    });
  }, []);

  const saveWorkspaceDraft = useCallback(
    (draft: WorkspaceDraft) => {
      const name = draft.name.trim();
      if (!name) return;
      if (draft.editingId) {
        setWorkspaces((prev) =>
          prev.map((w) => (w.id === draft.editingId ? { ...w, name, glyph: draft.glyph, color: draft.color } : w)),
        );
      } else {
        const id = `ws-${Date.now()}`;
        const ws: Workspace = { id, name, glyph: draft.glyph, color: draft.color };
        setWorkspaces((prev) => [...prev, ws]);
        if (draft.movingTabIds && draft.movingTabIds.length > 0) {
          setTabs((prev) =>
            prev.map((t) =>
              draft.movingTabIds?.includes(t.id) ? { ...t, isPinned: false, groupId: null, workspaceId: id } : t,
            ),
          );
          setActiveTabId(draft.movingTabIds[0]);
        } else {
          const freshId = `tab-${Date.now()}`;
          setTabs((prev) => [
            ...prev,
            {
              id: freshId,
              title: 'Start Page',
              url: 'sid://start',
              favicon: 'start',
              pageKind: 'start',
              workspaceId: id,
              isPinned: false,
              groupId: null,
              lastShownBucket: 'today',
              isAudible: false,
              isMuted: false,
              isAsleep: false,
              isLoading: false,
              zoomPercent: 100,
              canGoBack: false,
              canGoForward: false,
              adsBlocked: 0,
              requestsMade: 0,
              memoryMb: 42,
              historyBack: [],
              historyForward: [],
            },
          ]);
          setActiveTabId(freshId);
        }
        setActiveWorkspaceId(id);
      }
      setEditingWorkspace(null);
    },
    [],
  );

  const deleteWorkspace = useCallback(
    (wsId: string) => {
      if (workspaces.length <= 1) return;
      const idx = workspaces.findIndex((w) => w.id === wsId);
      if (idx < 0) return;
      const heir = workspaces[idx === 0 ? 1 : idx - 1].id;
      setTabs((prev) => prev.map((t) => (t.workspaceId === wsId ? { ...t, workspaceId: heir } : t)));
      setWorkspaces((prev) => prev.filter((w) => w.id !== wsId));
      if (activeWorkspaceId === wsId) setActiveWorkspaceId(heir);
      setEditingWorkspace(null);
    },
    [workspaces, activeWorkspaceId],
  );

  const toggleSingleVsMultiWorkspace = useCallback(() => {
    if (workspaces.length > 1) {
      const main = workspaces[0];
      setTabs((prev) => prev.map((t) => ({ ...t, workspaceId: main.id })));
      setWorkspaces([main]);
      setActiveWorkspaceId(main.id);
    } else {
      setWorkspaces(INITIAL_WORKSPACES);
    }
  }, [workspaces]);

  // Bookmarks
  const allBookmarkUrls = useMemo(() => {
    const set = new Set<string>();
    const walk = (nodes: BookmarkNode[]) => {
      for (const n of nodes) {
        if (n.url) set.add(n.url);
        if (n.children) walk(n.children);
      }
    };
    walk(bookmarks);
    return set;
  }, [bookmarks]);

  const isUrlBookmarked = useCallback((url: string) => allBookmarkUrls.has(url), [allBookmarkUrls]);

  const toggleBookmarkForTab = useCallback(
    (tab: BrowserTab) => {
      if (tab.pageKind === 'start' || isIncognito) return;
      if (allBookmarkUrls.has(tab.url)) {
        const strip = (nodes: BookmarkNode[]): BookmarkNode[] =>
          nodes
            .filter((n) => n.url !== tab.url)
            .map((n) => (n.children ? { ...n, children: strip(n.children) } : n));
        setBookmarks((prev) => strip(prev));
      } else {
        setBookmarks((prev) => [
          ...prev,
          {
            id: `bm-${Date.now()}`,
            title: tab.title.split(' · ')[0].split(' — ')[0],
            url: tab.url,
            favicon: tab.favicon,
            isFolder: false,
          },
        ]);
      }
    },
    [allBookmarkUrls, isIncognito],
  );

  const toggleBookmarksBarShortcut = useCallback(() => {
    setBookmarksBarVisibility((prev) => (prev === 'alwaysShow' ? 'alwaysHide' : 'alwaysShow'));
  }, []);

  // Shields
  const isShieldsBlockingTab = useCallback(
    (tab: BrowserTab) => {
      const host = getHostOfUrl(tab.url);
      if (!shieldsGlobalEnabled || !host) return false;
      return !shieldsDisabledHosts.includes(host);
    },
    [shieldsGlobalEnabled, shieldsDisabledHosts],
  );

  const toggleShieldsForHost = useCallback((host: string) => {
    setShieldsDisabledHosts((prev) =>
      prev.includes(host) ? prev.filter((h) => h !== host) : [...prev, host],
    );
  }, []);

  // Extensions
  const togglePinExtension = useCallback((extId: string) => {
    setExtensions((prev) => prev.map((e) => (e.id === extId ? { ...e, pinned: !e.pinned } : e)));
  }, []);

  // Profiles
  const switchProfile = useCallback((profileId: string) => {
    setIsIncognito(false);
    setIsGuest(false);
    setActiveProfileId(profileId);
    setShowProfilesWindow(false);
  }, []);

  const openGuestMode = useCallback(() => {
    setIsIncognito(true);
    setIsGuest(true);
    setShowProfilesWindow(false);
  }, []);

  const renameProfile = useCallback((profileId: string, name: string) => {
    const trimmed = name.trim();
    if (!trimmed) return;
    setProfiles((prev) => prev.map((p) => (p.id === profileId ? { ...p, name: trimmed } : p)));
  }, []);

  const addProfile = useCallback(() => {
    const id = `profile-${Date.now()}`;
    const phases: UserProfile['moonPhase'][] = ['crescent', 'quarter', 'gibbous', 'full'];
    const next: UserProfile = {
      id,
      name: `Profile ${profiles.length + 1}`,
      colorIndex: profiles.length % 9,
      isDefault: false,
      moonPhase: phases[profiles.length % phases.length],
    };
    setProfiles((prev) => [...prev, next]);
  }, [profiles.length]);

  // Theme Helpers
  const applyPreset = useCallback((presetId: string) => {
    const preset = THEME_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    setIsIncognito(false);
    setIsGuest(false);
    setThemeSettings((prev) => ({
      ...preset.settings,
      appearance:
        preset.settings.appearance === 'system'
          ? prev.appearance === 'light'
            ? 'light'
            : 'dark'
          : preset.settings.appearance,
    }));
  }, []);

  const setAppearance = useCallback((appearance: ThemeAppearance) => {
    setIsIncognito(false);
    setIsGuest(false);
    setThemeSettings((prev) => ({ ...prev, appearance }));
  }, []);

  const updateThemeColors = useCallback((colors: ThemeColorStop[]) => {
    setIsIncognito(false);
    setIsGuest(false);
    setThemeSettings((prev) => ({ ...prev, colors, flat: false }));
  }, []);

  // Agent demo mode switcher & interactive send
  const setAgentDemoScenario = useCallback(
    (scenario: 'empty' | 'working' | 'needs_ok' | 'done') => {
      switch (scenario) {
        case 'empty':
          setAgentStatus('idle');
          setAgentDrivenTabId(null);
          setAgentGoal('');
          setAgentElapsedSec(0);
          setAgentMessages([]);
          break;
        case 'working':
          setAgentStatus('working');
          setAgentDrivenTabId(activeTabId);
          setAgentGoal('Find earliest nonstop flight to Tokyo');
          setAgentElapsedSec(18);
          setAgentMessages(SAMPLE_AGENT_MESSAGES_WORKING);
          break;
        case 'needs_ok':
          setAgentStatus('needs_ok');
          setAgentDrivenTabId(activeTabId);
          setAgentGoal('Hold seat 14A on flight NH 7');
          setAgentElapsedSec(34);
          setAgentMessages(SAMPLE_AGENT_MESSAGES_NEEDS_OK);
          break;
        case 'done':
          setAgentStatus('idle');
          setAgentDrivenTabId(null);
          setAgentGoal('');
          setAgentElapsedSec(0);
          setAgentMessages(SAMPLE_AGENT_MESSAGES_DONE);
          break;
        default: {
          const _never: never = scenario;
          return _never;
        }
      }
    },
    [activeTabId],
  );

  const submitAgentPrompt = useCallback(
    (prompt: string) => {
      const trimmed = prompt.trim();
      if (!trimmed) return;
      setAgentDraft('');
      setShowAgent(true);
      setAgentStatus('working');
      setAgentDrivenTabId(activeTabId);
      setAgentGoal(trimmed);
      setAgentElapsedSec(1);
      const userMsg: AgentMessage = { id: `m-${Date.now()}`, role: 'person', text: trimmed };
      const stepMsg: AgentMessage = {
        id: `s-${Date.now()}`,
        role: 'agent_steps',
        text: 'Working',
        steps: [
          { text: `Inspecting ${getHostOfUrl(activeTab.url) || 'this page'}`, done: true },
          { text: 'Analyzing layout and extracting relevant details', done: false, detail: trimmed },
        ],
      };
      setAgentMessages((prev) => [...prev, userMsg, stepMsg]);
    },
    [activeTabId, activeTab.url],
  );

  const stopAgentRun = useCallback(() => {
    setAgentStatus('idle');
    setAgentDrivenTabId(null);
    setAgentGoal('');
  }, []);

  const answerAgentPermission = useCallback(
    (allow: boolean) => {
      setAgentMessages((prev) =>
        prev.map((m) =>
          m.role === 'agent_permission' ? { ...m, permissionState: allow ? 'allowed' : 'denied' } : m,
        ),
      );
      if (allow) {
        setAgentStatus('idle');
        setAgentDrivenTabId(null);
        setAgentMessages((prev) => [
          ...prev,
          {
            id: `done-${Date.now()}`,
            role: 'agent_done',
            text: 'Seat 14A on flight NH 7 has been held for 24 hours. Confirmation code: SID-751A.',
            statusLine: `${agentElapsedSec} s · $0.0061`,
            sourceHost: 'skyways.example.com',
            sourceTitle: 'SFO → NRT Direct Flights · Checkout',
            steps: [
              { text: 'Selected NH 7 · SFO → NRT ($842)', done: true },
              { text: 'Picked window seat 14A on seat map', done: true },
              { text: 'Confirmed hold after your approval', done: true },
            ],
          },
        ]);
      } else {
        setAgentStatus('idle');
        setAgentDrivenTabId(null);
      }
    },
    [agentElapsedSec],
  );

  const openSettingsTab = useCallback(() => {
    const existing = tabs.find((t) => t.pageKind === 'settings');
    if (existing) {
      selectTab(existing.id);
    } else {
      openNewTab('sid://settings/appearance');
    }
  }, [tabs, selectTab, openNewTab]);

  // Global keyboard shortcuts matching WindowShortcuts in WindowChrome.swift
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const meta = e.metaKey || e.ctrlKey;
      if (e.key === 'Escape') {
        if (commandBarMode) {
          setCommandBarMode(null);
          return;
        }
        if (findOpen) {
          setFindOpen(false);
          return;
        }
      }
      if (e.ctrlKey && !e.metaKey && e.key >= '1' && e.key <= '9') {
        const num = Number(e.key);
        const idx = num === 9 ? workspaces.length - 1 : num - 1;
        if (workspaces[idx]) {
          e.preventDefault();
          showWorkspace(workspaces[idx].id);
        }
        return;
      }
      if (!meta) return;
      const lower = e.key.toLowerCase();
      if (lower === 'k' && !e.shiftKey) {
        e.preventDefault();
        setShowAgent((v) => !v);
      } else if (lower === 't' && !e.shiftKey) {
        e.preventDefault();
        setCommandBarMode('newTab');
      } else if (lower === 't' && e.shiftKey) {
        e.preventDefault();
        reopenClosedTab();
      } else if (lower === 'l' && !e.shiftKey) {
        e.preventDefault();
        setAddressEditTrigger((n) => n + 1);
      } else if (lower === 'f' && !e.shiftKey) {
        e.preventDefault();
        setFindOpen(true);
      } else if (lower === 'b' && e.shiftKey) {
        e.preventDefault();
        toggleBookmarksBarShortcut();
      } else if (lower === 'a' && e.shiftKey) {
        e.preventDefault();
        setCommandBarMode('searchTabs');
      } else if (e.key === '\\') {
        e.preventDefault();
        toggleSplit();
      } else if (lower === 's' && e.ctrlKey && e.metaKey) {
        e.preventDefault();
        setSidebarHidden((v) => !v);
      } else if (lower === 'd' && !e.shiftKey) {
        e.preventDefault();
        toggleBookmarkForTab(activeTab);
      } else if (e.key === ',') {
        e.preventDefault();
        openSettingsTab();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [
    commandBarMode,
    findOpen,
    workspaces,
    showWorkspace,
    reopenClosedTab,
    toggleBookmarksBarShortcut,
    toggleSplit,
    toggleBookmarkForTab,
    activeTab,
    openSettingsTab,
  ]);

  return {
    // Palette & Theme
    palette,
    themeSettings,
    isDark,
    isIncognito,
    setIsIncognito,
    isGuest,
    setIsGuest,
    applyPreset,
    setAppearance,
    updateThemeColors,

    // Layout
    verticalLayout,
    setVerticalLayout,
    sidebarHidden,
    setSidebarHidden,
    sidebarWidth,
    setSidebarWidth,
    showAgent,
    setShowAgent,
    agentWidth,
    setAgentWidth,
    showHomeButton,
    setShowHomeButton,
    isFullScreen,
    setIsFullScreen,

    // Workspaces
    workspaces,
    activeWorkspace,
    activeWorkspaceId,
    hasWorkspaces,
    showWorkspace,
    ownTabsOfWorkspace,
    agentWorksInWorkspace,
    editingWorkspace,
    setEditingWorkspace,
    beginNewWorkspace,
    beginEditingWorkspace,
    saveWorkspaceDraft,
    deleteWorkspace,
    workspaceHold,
    setWorkspaceHold,
    toggleSingleVsMultiWorkspace,

    // Tabs & Groups & Split
    tabs,
    activeTab,
    activeTabId,
    groups,
    stripRuns,
    sidebarUnpinnedRuns,
    pinnedTabs,
    split,
    shownSplit,
    splitRatio,
    setSplitRatio,
    splitPickerTabId,
    draggedTabId,
    setDraggedTabId,
    selectTab,
    openNewTab,
    navigateTab,
    goBack,
    goForward,
    reloadTab,
    closeTab,
    reopenClosedTab,
    canReopenClosedTab: closedTabsStack.length > 0,
    duplicateTab,
    togglePinTab,
    toggleMuteTab,
    zoomTab,
    toggleGroupCollapse,
    renameGroup,
    recolorGroup,
    createGroupWithTab,
    addTabToGroup,
    removeTabFromGroup,
    ungroupAll,
    moveTabBefore,
    moveTabToWorkspace,
    toggleSplit,
    splitWithTab,
    addTabToNewSplit,
    fillSplitWithTab,
    swapSplit,
    closeSplit,

    // Bookmarks
    bookmarks,
    bookmarksBarVisibility,
    setBookmarksBarVisibility,
    isUrlBookmarked,
    toggleBookmarkForTab,
    toggleBookmarksBarShortcut,

    // Profiles, Extensions, Shields, AboutPage
    profiles,
    activeProfile,
    showProfilesWindow,
    setShowProfilesWindow,
    showProfilesOnStartup,
    setShowProfilesOnStartup,
    switchProfile,
    openGuestMode,
    renameProfile,
    addProfile,
    extensions,
    togglePinExtension,
    shieldsGlobalEnabled,
    setShieldsGlobalEnabled,
    isShieldsBlockingTab,
    toggleShieldsForHost,
    aboutPageTabId,
    setAboutPageTabId,

    // Overlays & Find
    commandBarMode,
    setCommandBarMode,
    addressEditTrigger,
    triggerAddressEdit: () => setAddressEditTrigger((n) => n + 1),
    findOpen,
    setFindOpen,
    findQuery,
    setFindQuery,
    openSettingsTab,

    // Agent
    agentStatus,
    agentDrivenTabId,
    agentGoal,
    agentElapsedSec,
    agentMessages,
    agentModel,
    setAgentModel,
    agentViewMode,
    setAgentViewMode,
    agentAutonomy,
    setAgentAutonomy,
    agentDraft,
    setAgentDraft,
    setAgentDemoScenario,
    submitAgentPrompt,
    stopAgentRun,
    answerAgentPermission,
  };
}

export type BrowserController = ReturnType<typeof useBrowserState>;
