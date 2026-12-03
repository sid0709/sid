import { useState } from 'react';
import { getHostOfUrl, type BrowserController } from '../state/useBrowserState';
import { SfIcon, SidGlyph, SiteFavicon, type SfIconName } from './Icons';

interface CommandEntry {
  id: string;
  section: string;
  title: string;
  subtitle?: string;
  hint?: string;
  icon?: SfIconName;
  favicon?: BrowserController['activeTab']['favicon'];
  isAgent?: boolean;
  run: () => void;
}

export function CommandBar({ ctrl }: { ctrl: BrowserController }) {
  const { palette, commandBarMode } = ctrl;
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState(0);

  if (!commandBarMode) return null;

  const q = query.trim();
  const low = q.toLowerCase();
  const entries: CommandEntry[] = [];

  if (commandBarMode !== 'searchTabs' && q.length > 0) {
    const looksUrl = /^[a-z0-9-]+(\.[a-z0-9-]+)+/i.test(q);
    entries.push({
      id: 'primary',
      section: 'Top',
      title: looksUrl ? `Go to ${q}` : `Search Google for “${q}”`,
      icon: looksUrl ? 'globe' : 'magnifyingglass',
      hint: commandBarMode === 'newTab' ? 'New Tab' : 'Open',
      run: () => {
        if (commandBarMode === 'newTab') ctrl.openNewTab(q);
        else ctrl.navigateTab(ctrl.activeTab.id, q);
      },
    });
  }

  // Open tabs across all workspaces
  ctrl.tabs
    .filter((t) => !q || t.title.toLowerCase().includes(low) || t.url.toLowerCase().includes(low))
    .slice(0, commandBarMode === 'searchTabs' ? 10 : 4)
    .forEach((t) => {
      const ws = ctrl.workspaces.find((w) => w.id === t.workspaceId);
      entries.push({
        id: `tab-${t.id}`,
        section: 'Open Tabs',
        title: t.title,
        subtitle: getHostOfUrl(t.url) || t.url,
        hint: t.isPinned ? 'Pinned' : ws ? ws.name : 'Tab',
        favicon: t.favicon,
        run: () => ctrl.selectTab(t.id),
      });
    });

  if (commandBarMode !== 'searchTabs') {
    const commands: CommandEntry[] = [
      {
        id: 'cmd-layout',
        section: 'Commands',
        title: ctrl.verticalLayout ? 'Use Tabs Across the Top' : 'Use a Sidebar for Tabs',
        icon: ctrl.verticalLayout ? 'menubar.rectangle' : 'sidebar.left',
        run: () => ctrl.setVerticalLayout((v) => !v),
      },
      {
        id: 'cmd-split',
        section: 'Commands',
        title: ctrl.shownSplit ? 'Close Split View' : 'Open in Split View',
        icon: 'rectangle.split.2x1',
        hint: '⌘\\',
        run: () => ctrl.toggleSplit(),
      },
      {
        id: 'cmd-agent',
        section: 'Commands',
        title: ctrl.showAgent ? 'Hide Sid Agent' : 'Show Sid Agent',
        isAgent: true,
        hint: '⌘K',
        run: () => ctrl.setShowAgent((v) => !v),
      },
      {
        id: 'cmd-profiles',
        section: 'Commands',
        title: 'Manage Profiles (“Who’s using Sid?”)',
        icon: 'person.2',
        run: () => ctrl.setShowProfilesWindow(true),
      },
      {
        id: 'cmd-settings',
        section: 'Commands',
        title: 'Appearance & Theme Settings…',
        icon: 'gearshape',
        hint: '⌘,',
        run: () => ctrl.openSettingsTab(),
      },
    ];

    commands
      .filter((c) => !q || c.title.toLowerCase().includes(low))
      .forEach((c) => entries.push(c));

    if (q.length > 0) {
      entries.push({
        id: 'ask-agent',
        section: 'Agent',
        title: `Ask Sid: ${q}`,
        isAgent: true,
        hint: 'Run in tab',
        run: () => ctrl.submitAgentPrompt(q),
      });
    }
  }

  const placeholder =
    commandBarMode === 'newTab'
      ? 'Search or enter address'
      : commandBarMode === 'searchTabs'
        ? 'Search tabs'
        : 'Search, enter an address, or ask';

  const execute = (entry: CommandEntry | undefined) => {
    ctrl.setCommandBarMode(null);
    if (entry) entry.run();
  };

  return (
    <div
      onMouseDown={() => ctrl.setCommandBarMode(null)}
      style={{
        position: 'absolute',
        inset: 0,
        zIndex: 105,
        background: palette.isDark ? 'rgba(0,0,0,0.42)' : 'rgba(0,0,0,0.14)',
        display: 'flex',
        justifyContent: 'center',
        alignItems: 'flex-start',
        paddingTop: 84,
      }}
    >
      <div
        className="sid-popover-enter"
        onMouseDown={(e) => e.stopPropagation()}
        style={{
          width: 'min(560px, calc(100% - 32px))',
          padding: 8,
          borderRadius: 18,
          background: palette.raised,
          border: `1px solid ${palette.outline}`,
          boxShadow: palette.isDark ? '0 24px 60px rgba(0,0,0,0.58)' : '0 24px 60px rgba(0,0,0,0.18)',
          display: 'flex',
          flexDirection: 'column',
          gap: 6,
        }}
      >
        {/* Eclipse/Lively pill input ringed in ink */}
        <div
          style={{
            height: 44,
            padding: '0 16px',
            borderRadius: 999,
            background: palette.card,
            border: `1.5px solid ${palette.ink}`,
            display: 'flex',
            alignItems: 'center',
            gap: 10,
          }}
        >
          <SfIcon name="magnifyingglass" size={15} color={palette.inkTertiary} />
          <input
            autoFocus
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelected(0);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Escape') ctrl.setCommandBarMode(null);
              else if (e.key === 'ArrowDown' && entries.length > 0) {
                e.preventDefault();
                setSelected((s) => (s + 1) % entries.length);
              } else if (e.key === 'ArrowUp' && entries.length > 0) {
                e.preventDefault();
                setSelected((s) => (s - 1 + entries.length) % entries.length);
              } else if (e.key === 'Enter') {
                e.preventDefault();
                execute(entries[selected]);
              }
            }}
            placeholder={placeholder}
            style={{
              flex: 1,
              minWidth: 0,
              background: 'transparent',
              border: 'none',
              outline: 'none',
              fontSize: 15,
              color: palette.ink,
            }}
          />
        </div>

        {/* Grouped suggestions list */}
        <div className="thin-scrollbar" style={{ maxHeight: 360, overflowY: 'auto', display: 'flex', flexDirection: 'column', gap: 1 }}>
          {entries.map((item, idx) => {
            const isSel = idx === selected;
            return (
              <button
                key={item.id}
                type="button"
                onMouseEnter={() => setSelected(idx)}
                onClick={() => execute(item)}
                style={{
                  width: '100%',
                  minHeight: item.subtitle ? 48 : 42,
                  padding: '0 10px',
                  borderRadius: 12,
                  background: isSel ? palette.hover : 'transparent',
                  display: 'flex',
                  alignItems: 'center',
                  gap: 12,
                  textAlign: 'left',
                }}
              >
                <span style={{ width: 22, height: 22, display: 'grid', placeItems: 'center', flexShrink: 0 }}>
                  {item.isAgent ? (
                    <SidGlyph size={18} color={palette.accent} />
                  ) : item.favicon ? (
                    <SiteFavicon kind={item.favicon} size={16} isDark={palette.isDark} />
                  ) : (
                    <SfIcon name={item.icon ?? 'globe'} size={14} color={palette.inkSecondary} />
                  )}
                </span>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <div style={{ fontSize: 13, color: palette.ink, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {item.title}
                  </div>
                  {item.subtitle && (
                    <div style={{ fontSize: 11, color: palette.inkTertiary, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {item.subtitle}
                    </div>
                  )}
                </div>
                {item.hint && <span style={{ fontSize: 11, color: palette.inkTertiary }}>{item.hint}</span>}
                {isSel && <SfIcon name="return" size={11} color={palette.inkTertiary} />}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
