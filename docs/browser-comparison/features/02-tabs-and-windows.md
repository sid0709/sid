# Tabs and windows

[← Guide](../README.md)

24 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Horizontal tab strip](#tab-strip) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Vertical tabs / tab sidebar](#tab-vertical) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Pinned tabs](#tab-pinned) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Named/colored, collapsible tab groups](#tab-groups) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Close a group and reopen it later](#tab-saved_groups) | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ |
| [Separate named sets of tabs switchable within a window](#tab-workspaces) | ✅ | ✅ | — | ✅ | ✅ | — | — | ✅ |
| [Search among open tabs](#tab-search) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Hover card with title / thumbnail / memory](#tab-hover_card) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| [Select several tabs and act on them together](#tab-multiselect) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Reorder tabs by dragging](#tab-drag_reorder) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Drag a tab out to a new window or into another window](#tab-tear_off) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Duplicate tab](#tab-duplicate) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Audio indicator and mute tab/site](#tab-mute) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Reopen closed tab or window](#tab-reopen) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Recently closed list](#tab-recently_closed) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Close other tabs / tabs to the right](#tab-close_bulk) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Discard/sleep inactive tabs](#tab-sleep) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Two pages side by side in one window](#tab-split) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Auto-close or archive inactive tabs](#tab-auto_archive) | ✅ | — | — | — | ✅ | — | — | 🟡 |
| [AI suggests or creates tab groups](#tab-ai_organize) | ✅ | — | — | ✅ | ✅ | 🟡 | ✅ | ✅ |
| [Per-tab isolated cookie containers](#tab-containers) | ✅ | — | — | — | — | ✅ | ✅ | ❔ |
| [Restore previous windows and tabs at launch](#tab-session_restore) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Restore after browser crash; crashed-page screen with reload](#tab-crash_restore) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Cmd/middle/shift-click opens link in background tab / new window](#tab-link_modifiers) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Score** | **100** | **88** | **83** | **90** | **88** | **90** | **92** | **92** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="tab-strip"></a>

### Horizontal tab strip

`tab.strip`

- **Sid** ✅ Yes: Choose top tabs in Settings > Appearance. Switches automatically in narrow windows ([`crates/desktop/src/window/view.rs:26`](../../../crates/desktop/src/window/view.rs#L26))
- **sid-browser** ✅ Yes: Horizontal tab bar (default/switch to vertical: vertical/horizontal in the menu) (`apps/macos/Sources/App/Browser/UI/TabStrip.swift:67@ff2938f8`)
- **Chrome** ✅ Yes: Horizontal tabs by default. Supports tab right-click menu, groups, and pinning †
- **Edge** ✅ Yes: Horizontal tab bar by default †
- **Safari** ✅ Yes: Tab layout in Settings > Tabs: Separate (separate tab bar) / Compact (returned in 26.4) ([support.apple.com](<https://support.apple.com/guide/safari/ibrw1045/mac>))
- **Firefox** ✅ Yes: Horizontal tab bar at the top †
- **Brave** ✅ Yes: Horizontal tab bar. Scrollable tab strip option that scrolls with the mouse wheel (1.90) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Horizontal tab style selectable. Shrink, which narrows tabs to the window width, is the default ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-vertical"></a>

### Vertical tabs / tab sidebar

`tab.vertical`

- **Sid** ✅ Yes: Vertical tab rail by default. The button at the top of the sidebar (or Collapse Tabs in the tab bar's menu) narrows it to a column of icons under a toolbar that runs the whole window, as Chrome's does; resting the pointer on that column opens the wide sidebar over the page (Turn off Auto Expanding Tabs in the same menu stops that), and Esc closes it. Tab groups and Tab search are at the top in every state, and ⌃⌘S hides the sidebar altogether (2026-12-05, compiled, not run) ([`crates/desktop/src/window.rs:577`](../../../crates/desktop/src/window.rs#L577), [`crates/desktop/src/chrome/tabs/rail/flyout.rs:30`](../../../crates/desktop/src/chrome/tabs/rail/flyout.rs#L30), [`crates/engine-cef/src/client/keyboard.rs:32`](../../../crates/engine-cef/src/client/keyboard.rs#L32))
- **sid-browser** ✅ Yes: Sidebar vertical tabs. Adjustable width, hide with ⌃⌘S, peek by edge hover when hidden (`apps/macos/Sources/App/Browser/UI/Sidebar.swift:7@ff2938f8`)
- **Chrome** ✅ Yes: Right-click window > 'Show Tabs Vertically'. Rolling out from 2026-04-07, shows full titles and tab groups ([blog.google](<https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/>))
- **Edge** ✅ Yes: Tab actions menu at top left > turn on vertical tabs. Icons only when collapsed, expands on mouse hover †
- **Safari** 🟡 Partial: 27.3 beta only: View > Tab Layout > Vertical (icon sidebar, titles when widened). Not in the 27.2 release version ([idownloadblog.com](<https://www.idownloadblog.com/2026/11/05/vertical-tabs-safari/>))
- **Firefox** ✅ Yes: New sidebar is default from 157; turning on Vertical tabs arranges them vertically (hover-to-expand option) ([firefox.com](<https://www.firefox.com/en-US/firefox/157.0/releasenotes/>))
- **Brave** ✅ Yes: Vertical tabs: expand on hover/hide, drag and scroll position preserved, optional display of the toggle button ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Vertical sidebar tabs. When collapsed, hovering the left edge shows a floating sidebar ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-pinned"></a>

### Pinned tabs

`tab.pinned`

- **Sid** ✅ Yes: Pin in the tab menu. Pinned tabs are shared across all workspaces ([`crates/browser-core/src/tabs.rs:197`](../../../crates/browser-core/src/tabs.rs#L197))
- **sid-browser** ✅ Yes: Pin Tab (tab menu and right-click). Pinned tabs shared across workspaces (`apps/macos/Sources/App/Browser/TabStore.swift:689@ff2938f8`)
- **Chrome** ✅ Yes: Right-click tab > Pin. Pinned at the front at favicon size, persists after restart †
- **Edge** ✅ Yes: Right-click tab > Pin tab †
- **Safari** ✅ Yes: Right-click tab > Pin Tab. Only the icon remains, fixed at the left of the tab bar †
- **Firefox** ✅ Yes: Right-click tab > Pin Tab. Pinned tabs remain even when a new window opens after clearing history with the 161 fire button ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Tab pinning. Improved pinned tab layout in vertical tabs (1.87) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Pin via right-click or by dragging to the top. Synced across devices (Pinned Tabs v2) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-groups"></a>

### Named/colored, collapsible tab groups

`tab.groups`

- **Sid** ✅ Yes: Named groups in one of eight colors. Tab Group ▸ Color in the tab menu sets it for the whole group, and a new group takes a color no other group here uses. Tab Group ▸ Rename Group... renames the group and keeps its tabs, color and collapsed state ([`crates/browser-core/src/tabs/groups.rs:61`](../../../crates/browser-core/src/tabs/groups.rs#L61), [`crates/desktop/src/chrome/popup/native/tabs.rs:183`](../../../crates/desktop/src/chrome/popup/native/tabs.rs#L183))
- **sid-browser** ✅ Yes: Groups with color and name, collapse, group right-click menu (`apps/macos/Sources/App/Browser/UI/TabStrip.swift:667@ff2938f8`)
- **Chrome** ✅ Yes: Assign a name and color, click to collapse. Groups can also be managed in vertical tabs ([blog.google](<https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/>))
- **Edge** ✅ Yes: Name, color, collapse. AI suggestions for group names and labels expanded from 155 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** 🟡 Partial: Tab Groups (named tab sets, no color) + 27 Topics (count shown in the tab bar, click to expand/collapse) ([support.apple.com](<https://support.apple.com/guide/safari/group-tabs-ibrwa2d73908/27.0/mac/27>))
- **Firefox** ✅ Yes: Create a group by overlapping tabs (name, color, collapse). Drag-to-create can be turned off in 150; exposed in the app menu in 161 ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Chromium tab groups (name, color, collapse), also shown in vertical tabs †
- **Aside** ✅ Yes: Edit color, per-group icon and title; the tab being viewed stays even when collapsed ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-saved_groups"></a>

### Close a group and reopen it later

`tab.saved_groups`

- **Sid** ✅ Yes: Tab Group ▸ Save and Close Group keeps the group's pages in the profile. Saved Groups in the tab bar menu opens one again, and Delete Saved Group removes it ([`crates/browser-core/src/tabs/groups.rs:126`](../../../crates/browser-core/src/tabs/groups.rs#L126), [`crates/desktop/src/window/tab_actions.rs:114`](../../../crates/desktop/src/window/tab_actions.rs#L114)). Private windows do not save
- **sid-browser** ✅ Yes: Save while closing a group (Close and Save), reopen from Saved Tab Groups in the Tab menu (`apps/macos/Sources/App/Browser/TabStore.swift:1315@ff2938f8`)
- **Chrome** ✅ Yes: Saved tab groups: reopen from the bookmarks bar or menu after closing, synced across devices †
- **Edge** 🟡 Partial: Keep and resume sets of tabs with Workspaces. After Collections was retired, standalone storage of groups is limited †
- **Safari** ✅ Yes: A Tab Group persists and can be reopened from the sidebar or menu. A Topic can also be saved as a Tab Group ([9to5mac.com](<https://9to5mac.com/2026/06/09/heres-everything-new-coming-to-safari-on-macos-27-golden-gate/>))
- **Firefox** ✅ Yes: Save a group and close it, then reopen from the List all tabs button ([connect.mozilla.org](<https://connect.mozilla.org/t5/ideas/save-tab-groups-even-if-you-close-the-window-like-chrome/idc-p/82881/highlight/true>))
- **Brave** ✅ Yes: Chromium saved tab groups †
- **Aside** ✅ Yes: Saved groups menu and cloud sync of groups ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-workspaces"></a>

### Separate named sets of tabs switchable within a window

`tab.workspaces`

- **Sid** ✅ Yes: Add and switch workspaces within a window, move tabs (one Private window) ([`crates/desktop/src/window.rs:307`](../../../crates/desktop/src/window.rs#L307))
- **sid-browser** ✅ Yes: Workspaces with name, glyph and color, switched from the sidebar header, shared pinned tabs, move between windows (`apps/macos/Sources/App/Browser/Workspaces.swift:40@ff2938f8`)
- **Chrome** — No: No dedicated workspaces. Substituted by saved tab groups and separate profiles †
- **Edge** ✅ Yes: Workspaces V2: from 158, switching within the same window, pin frequently used ones + emoji. Sharing feature removed ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Tab Groups switch sets within a window; Profiles separate history and cookies too ([support.apple.com](<https://support.apple.com/guide/safari/group-tabs-ibrwa2d73908/27.0/mac/27>))
- **Firefox** — No: No workspace switching. Tab groups, profiles and containers substitute †
- **Brave** — No: No native workspaces. Profiles, Containers and tab groups substitute †
- **Aside** ✅ Yes: Profiles v2 acts as Space: switch within one window by swiping or ^1–9 (separated down to cookies) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-search"></a>

### Search among open tabs

`tab.search`

- **Sid** ✅ Yes: ⇧⌘A tab search popup, @tabs in the address bar ([`crates/desktop/src/chrome/popup/context.rs:8`](../../../crates/desktop/src/chrome/popup/context.rs#L8))
- **sid-browser** ✅ Yes: ⇧⌘A Search Tabs (command bar). Searches open and recently closed tabs (`apps/macos/Sources/App/App/SidBrowserApp.swift:277@ff2938f8`)
- **Chrome** ✅ Yes: Tab search (⌘⇧A): searches open and recently closed tabs, @tabs in the address bar †
- **Edge** ✅ Yes: Tab search (⌘⇧A): search open and closed tabs, entry to vertical tabs, tab organization, and Workspaces ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Search field in Tab Overview (⇧⌘\), Switch to Tab suggestion in the address bar †
- **Firefox** ✅ Yes: ⇧⌘A searches open tabs (159), type % in the address bar, list of all tabs ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Tab search button (moved and given a right-click menu in 1.93) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Sidebar Tab search (quick action bubble), Ctrl+Tab switcher (recent order/sidebar order) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-hover_card"></a>

### Hover card with title / thumbnail / memory

`tab.hover_card`

- **Sid** ✅ Yes: After 550ms shows title, host, thumbnail and memory (each can be turned off in settings) ([`crates/desktop/src/window/tab_previews.rs:30`](../../../crates/desktop/src/window/tab_previews.rs#L30))
- **sid-browser** ✅ Yes: Title, site, thumbnail, status, JS heap memory display (warning above 800MB). Turned off in settings (`apps/macos/Sources/App/Browser/UI/TabExtras.swift:157@ff2938f8`)
- **Chrome** ✅ Yes: Hover card with title, address, preview image, and memory usage (can be turned off in settings) †
- **Edge** ✅ Yes: Hover card shows tab memory usage and savings (improved in 157) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Hovering a tab previews title and thumbnail. 27 Topics also show thumbnails on hover. No memory display ([support.apple.com](<https://support.apple.com/guide/safari/group-tabs-ibrwa2d73908/27.0/mac/27>))
- **Firefox** ✅ Yes: Tab hover previews title, URL and thumbnail †
- **Brave** ✅ Yes: Hover cards (including vertical tabs), showing the Containers name ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** 🟡 Partial: Collapsed sidebar hover preview and switcher thumbnails. No mention of a memory usage card ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-multiselect"></a>

### Select several tabs and act on them together

`tab.multiselect`

- **Sid** ✅ Yes: Chrome's model, rewritten on 2026-12-06 (built, not run): a plain click picks the tab alone, ⌘ click (Ctrl on Windows and Linux) adds or takes out a tab, ⇧ click picks the range from the anchor, ⇧⌘ click adds a range, Esc ends the picking. Picked tabs are tinted in the strip, the sidebar rows and the pinned tiles, and survive reordering and closing some of them. The menu of a picked tab acts on all of them (new group, ungroup, new window, container, reload, duplicate, pin, mute, bookmark, agent context, close), and ⌘W closes every picked tab. Only visible tabs can be picked ([`crates/browser-core/src/tabs/selection.rs`](../../../crates/browser-core/src/tabs/selection.rs), [`crates/desktop/src/chrome/popup/native/tabs.rs`](../../../crates/desktop/src/chrome/popup/native/tabs.rs), [`progress/tab-drag.md`](../progress/tab-drag.md))
- **sid-browser** ✅ Yes: Select with ⌘/⇧ click, then batch actions from the right-click menu (`apps/macos/Sources/App/Browser/TabStore.swift:1297@ff2938f8`)
- **Chrome** ✅ Yes: ⌘/Shift+click to select multiple tabs, then move, group, close, or mute them in bulk †
- **Edge** ✅ Yes: ⌘/Shift+click to select, then group, move, or close †
- **Safari** ✅ Yes: ⌘/⇧-click to select multiple tabs, then pin, duplicate, close, or move to a new window/Tab Group (Sonoma and later) ([club.macstories.net](<https://club.macstories.net/posts/raindrop-io-and-multi-tab-selection-in-safari-for-macos-sonoma>))
- **Firefox** ✅ Yes: ⌘/⇧-click multi-select, then bulk copy links, share, move, Split View ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Multi-select with Shift/Cmd click, then bulk actions †
- **Aside** ✅ Yes: Select multiple tabs for bulk actions such as copying addresses ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-drag_reorder"></a>

### Reorder tabs by dragging

`tab.drag_reorder`

- **Sid** ✅ Yes: Drag a tab, or every picked tab, to reorder: the window finds the tab nearest the pointer, shows a 3 px line there and drops the tabs at that place, keeping their order. Pinned tabs stay among the pinned, a drop between two tabs of a group joins it, Esc ends the drag, and the strip and the sidebar list scroll while a tab is held at their ends. Works in the strip, the pinned tiles, the sidebar, the collapsed sidebar and its flyout; dropping on a workspace icon moves the tabs there. A whole group cannot be dragged by its header. Rewritten on 2026-12-06, built, not run ([`crates/desktop/src/window/tab_drag.rs`](../../../crates/desktop/src/window/tab_drag.rs), [`crates/browser-core/src/tabs/moving.rs`](../../../crates/browser-core/src/tabs/moving.rs), [`progress/tab-drag.md`](../progress/tab-drag.md))
- **sid-browser** ✅ Yes: Drag to reorder and move between groups and workspaces, drag ghost and hints (`apps/macos/Sources/App/Browser/UI/TabDrag.swift:861@ff2938f8`)
- **Chrome** ✅ Yes: Drag to reorder (including moving into and out of groups) †
- **Edge** ✅ Yes: Drag to reorder †
- **Safari** ✅ Yes: Drag in the tab bar to reorder †
- **Firefox** ✅ Yes: Drag to reorder †
- **Brave** ✅ Yes: Reorder by dragging (vertical and horizontal) †
- **Aside** ✅ Yes: Drag between regular tabs, pinned tabs and the bookmark area, with a preview shown ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-tear_off"></a>

### Drag a tab out to a new window or into another window

`tab.tear_off`

- **Sid** ✅ Yes: Let go more than 40 px from the strip and the tabs (all picked ones) leave it: over another window's strip of the same profile they are inserted at the pointer, in order, with the tab that was in front still in front; anywhere else they open a window of their own with its corner at the pointer. The pages are moved, not reloaded, and an emptied window closes. Private windows keep their tabs. GPUI cannot draw a drag preview outside the window, so only the pointer and a line in the target strip show where the tabs will go; on Wayland a client is not told where its windows are, so a release outside always opens a new window at the middle of the screen. Rewritten on 2026-12-06, built, not run ([`crates/desktop/src/window/tab_transfer.rs`](../../../crates/desktop/src/window/tab_transfer.rs), [`crates/desktop/src/window/screen.rs`](../../../crates/desktop/src/window/screen.rs), [`progress/tab-drag.md`](../progress/tab-drag.md))
- **sid-browser** ✅ Yes: Dragging out makes a new window follow the pointer. Also a Move Tab to New Window menu (`apps/macos/Sources/App/Browser/UI/TabDrag.swift:286@ff2938f8`)
- **Chrome** ✅ Yes: Drag a tab out to create a new window, reattach it to another window †
- **Edge** ✅ Yes: Drag a tab out to move it to a new window or another window †
- **Safari** ✅ Yes: Drag a tab out into a new window, or drop it on another window's tab bar to move it †
- **Firefox** ✅ Yes: Drag a tab to move it to a new window or another window †
- **Brave** ✅ Yes: Drag a tab out to a new window or another window †
- **Aside** ✅ Yes: Tab detaching and window merging supported (related fix records) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-duplicate"></a>

### Duplicate tab

`tab.duplicate`

- **Sid** ✅ Yes: Duplicate in the tab menu ([`crates/browser-core/src/tabs/organization.rs:123`](../../../crates/browser-core/src/tabs/organization.rs#L123))
- **sid-browser** ✅ Yes: Duplicate Tab (Tab menu and right-click) (`apps/macos/Sources/App/Browser/TabStore.swift:626@ff2938f8`)
- **Chrome** ✅ Yes: Right-click tab > Duplicate †
- **Edge** ✅ Yes: Right-click > Duplicate tab †
- **Safari** ✅ Yes: Right-click tab > Duplicate Tab †
- **Firefox** ✅ Yes: Right-click tab > Duplicate Tab †
- **Brave** ✅ Yes: Duplicate via right-click †
- **Aside** ✅ Yes: Tab duplication. A duplicate of a pinned tab opens as a regular new tab ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-mute"></a>

### Audio indicator and mute tab/site

`tab.mute`

- **Sid** ✅ Yes: A speaker icon marks a tab that plays sound or is muted, and clicking it mutes or unmutes the tab. Playing is seen through audio and video elements, so sound from Web Audio alone is not shown ([`crates/desktop/src/chrome/tabs.rs:176`](../../../crates/desktop/src/chrome/tabs.rs#L176), [`crates/engine-cef/src/page/sound.rs`](../../../crates/engine-cef/src/page/sound.rs))
- **sid-browser** ✅ Yes: Click the sound icon or Mute Tab. Detects only video/audio elements (excludes Web Audio) (`apps/macos/Sources/App/Browser/UI/TabStrip.swift:710@ff2938f8`)
- **Chrome** ✅ Yes: Speaker indicator on tabs playing audio, right-click > Mute site †
- **Edge** ✅ Yes: Click the tab speaker icon to mute †
- **Safari** ✅ Yes: Mute with the speaker icon on the tab or in Smart Search, Mute Other Tabs †
- **Firefox** ✅ Yes: Tab speaker icon. Typing mute or shush in the address bar mutes all tabs playing sound (152) ([firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>))
- **Brave** ✅ Yes: Audio indicator and tab/site muting †
- **Aside** ✅ Yes: Tab muting supported. The Agent Tabs group is muted by default ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-reopen"></a>

### Reopen closed tab or window

`tab.reopen`

- **Sid** ✅ Yes: ⇧⌘T, stack of up to 20 recently closed tabs ([`crates/browser-core/src/tabs/organization.rs:8`](../../../crates/browser-core/src/tabs/organization.rs#L8))
- **sid-browser** ✅ Yes: ⇧⌘T Reopen Closed Tab. Back history of a reopened tab is not restored (`apps/macos/Sources/App/Browser/TabStore.swift:1219@ff2938f8`)
- **Chrome** ✅ Yes: ⌘⇧T restores closed tabs, windows, and groups in order †
- **Edge** ✅ Yes: ⌘⇧T reopens closed tabs and windows †
- **Safari** ✅ Yes: ⇧⌘T reopens the last closed tab or window ([support.apple.com](<https://support.apple.com/guide/safari/keyboard-shortcuts-and-gestures-cpsh003/27.0/mac/27>))
- **Firefox** ✅ Yes: ⇧⌘T reopens closed tabs and windows †
- **Brave** ✅ Yes: Cmd/Ctrl+Shift+T †
- **Aside** ✅ Yes: Cmd/Ctrl+Shift+T ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="tab-recently_closed"></a>

### Recently closed list

`tab.recently_closed`

- **Sid** ✅ Yes: Recently Closed in the tab bar and tab menus lists the newest 12 closed tabs and groups. The list is kept in the profile, so it survives quitting and relaunching. A private window's list lasts only while it is open. ⇧⌘T reopens the newest ([`crates/desktop/src/chrome/popup/native/tabs.rs:315`](../../../crates/desktop/src/chrome/popup/native/tabs.rs#L315), [`crates/browser-core/src/tabs/organization.rs:39`](../../../crates/browser-core/src/tabs/organization.rs#L39))
- **sid-browser** ✅ Yes: History menu Recently Closed has tabs, windows and groups, kept after relaunch (`apps/macos/Sources/App/App/SidBrowserApp.swift:318@ff2938f8`)
- **Chrome** ✅ Yes: Recently closed items in the History menu and in Tab search †
- **Edge** ✅ Yes: 'Recently closed' in the history window, closed tabs in Tab search ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: History > Recently Closed, Recently Closed Tabs section on the Start Page ([support.apple.com](<https://support.apple.com/guide/safari/customize-your-start-page-ibrw01514823/27.0/mac/27>))
- **Firefox** ✅ Yes: History > Recently Closed Tabs/Windows, Firefox View †
- **Brave** ✅ Yes: Recently closed items in the History menu †
- **Aside** ✅ Yes: Presumed inherited from the default Chromium History menu (not mentioned in Aside docs) †

<a id="tab-close_bulk"></a>

### Close other tabs / tabs to the right

`tab.close_bulk`

- **Sid** ✅ Yes: Tab menu Close Others / Close Tabs to the Right ([`crates/browser-core/src/tabs/organization.rs:202`](../../../crates/browser-core/src/tabs/organization.rs#L202))
- **sid-browser** ✅ Yes: Close other tabs, close tabs to the right, close selected tabs (`apps/macos/Sources/App/Browser/TabStore.swift:679@ff2938f8`)
- **Chrome** ✅ Yes: Right-click > Close other tabs / Close tabs to the right (below for vertical tabs) †
- **Edge** ✅ Yes: Close other tabs / close tabs to the right †
- **Safari** ✅ Yes: Right-click Close Other Tabs / Close Tabs to the Right; hold ⌥ to close those to the left ([support.apple.com](<https://support.apple.com/guide/safari/ibrw27660e60/mac>))
- **Firefox** ✅ Yes: Close Multiple Tabs: left, right, other tabs, close duplicate tabs †
- **Brave** ✅ Yes: Close other tabs/tabs to the right + 'Close all duplicate tabs' shortcut (1.95) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Sidebar Clear: after a confirmation dialog, cleans up leaving only the current tab and AI tabs ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-sleep"></a>

### Discard/sleep inactive tabs

`tab.sleep`

- **Sid** ✅ Yes: Performance > Discard inactive tabs after 2, 4 or 6 hours (off by default), and, since 2026-12-06, Resource limits > Sleep inactive tabs after 5, 15, 30 or 60 minutes (the shorter of the two applies; built, not run). The page is freed and loaded again when the tab is opened. Pinned, split and kept-active tabs stay loaded, and nothing is discarded while an agent run is going ([`crates/desktop/src/window/tab_actions.rs:233`](../../../crates/desktop/src/window/tab_actions.rs#L233), [`crates/engine-cef/src/runtime/discard.rs:19`](../../../crates/engine-cef/src/runtime/discard.rs#L19), [`crates/browser-core/src/preferences/performance.rs`](../../../crates/browser-core/src/preferences/performance.rs))
- **sid-browser** ✅ Yes: Memory Saver 6/4/2 hours (off by default). Pinned, split, playing, input, downloading and agent tabs excluded (`apps/macos/Sources/App/Browser/TabSleeper.swift:16@ff2938f8`)
- **Chrome** ✅ Yes: Settings > Performance > Memory Saver: choose intensity, exceptions for always-active sites †
- **Edge** ✅ Yes: Sleeping tabs: default timer from 2 hours to 15 minutes (152), exception sites and savings display ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: WebKit automatically suspends background tabs and reclaims memory (no settings UI) †
- **Firefox** ✅ Yes: Automatic unload when memory is low, right-click tab Unload Tab †
- **Brave** ✅ Yes: Memory Saver. List of sites to keep always active under Settings System > Memory ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Memory Saver on by default: discards inactive tabs ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-split"></a>

### Two pages side by side in one window

`tab.split`

- **Sid** ✅ Yes: Split two pages side by side from the tab menu or ⋯ menu, or (since 1.32.0, 2026-12-11) by dragging a tab from the tab bar over the left or right 30% of the page, where a drop zone shows; the divider between the two pages drags, each side keeping at least a fifth. A tab dropped elsewhere over the page still tears off into a new window. A trackpad pinch on a page that is not zoomed, ⇧⌘\ or View > Show All Tabs opens a tab overview, a grid of the window's tabs (1.31.0). Drag and pinch: 2026-12-11, built, not run ([`crates/desktop/src/viewport/split.rs`](../../../crates/desktop/src/viewport/split.rs), [`crates/desktop/src/window/tab_drag/split.rs`](../../../crates/desktop/src/window/tab_drag/split.rs), [`crates/desktop/src/window/tab_overview.rs`](../../../crates/desktop/src/window/tab_overview.rs))
- **sid-browser** ✅ Yes: ⌘\ Split View, 2 tabs side by side, pick a tab from the empty pane (`apps/macos/Sources/App/Browser/SplitView.swift:7@ff2938f8`)
- **Chrome** ✅ Yes: Right-click link or tab > Split View (145, 2026-02). Adjust width; separate, close, or swap left and right from the icon next to the address bar ([9to5google.com](<https://9to5google.com/2026/02/19/chrome-split-view-pdf/>))
- **Edge** ✅ Yes: ⋯ > Split screen or toolbar button. Two per tab, separate with 'Separate two tabs' ([explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/split-screen>))
- **Safari** — No: No tab splitting within a window. Place two windows side by side with macOS window tiling ([supasidebar.com](<https://supasidebar.com/blog/best-split-screen-browser-mac-2026>))
- **Firefox** ✅ Yes: Split View (149): select two tabs and right-click, or ⌥-click; adjust divider, Reverse Tabs. Up to 2 ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/split-view-firefox>))
- **Brave** ✅ Yes: Split View. Create by dragging to a window edge; switch between side by side and stacked, and swap ([piunikaweb.com](<https://piunikaweb.com/2026/10/12/brave-browser-stack-split-screen-tabs/>))
- **Aside** ✅ Yes: Split View. Cmd/Ctrl+Shift+\ or +-, drag-and-drop targets ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="tab-auto_archive"></a>

### Auto-close or archive inactive tabs

`tab.auto_archive`

- **Sid** ✅ Yes: Performance > Close inactive tabs after 1 day, 1 week or 1 month (off by default). Tabs nobody has viewed for that long move to the recently closed list. Pinned, playing and shown tabs are kept ([`crates/browser-core/src/tabs/archive.rs:6`](../../../crates/browser-core/src/tabs/archive.rs#L6))
- **sid-browser** — No: No automatic archiving or closing of old tabs (power saving only)
- **Chrome** — No: No automatic closing or archiving of old tabs. Memory Saver only puts them to sleep †
- **Edge** — No: No auto-close or archiving. Fading tabs were also removed in 153~157 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Settings > Tabs > automatically close tabs: 1 day/1 week/1 month/Manually ([support.apple.com](<https://support.apple.com/guide/safari/ibrw1045/mac>))
- **Firefox** — No: No setting on desktop to automatically close old tabs †
- **Brave** — No: No automatic archiving/closing of inactive tabs on desktop †
- **Aside** 🟡 Partial: Only idle agent tabs are closed, by the Settings > Agents timer. No mention of auto-archiving regular tabs ([docs.aside.com](<https://docs.aside.com/help/troubleshooting.md>))

<a id="tab-ai_organize"></a>

### AI suggests or creates tab groups

`tab.ai_organize`

- **Sid** ✅ Yes: Group Tabs with AI in the tab bar menu sends each ungrouped tab's title and host to the agent's quick model, and applies the groups it returns ([`crates/desktop/src/window/ai_groups.rs:21`](../../../crates/desktop/src/window/ai_groups.rs#L21))
- **sid-browser** — No: No AI tab organization. The agent can only new/switch/close/park (`crates/harness/src/llm/model.rs:795`)
- **Chrome** — No: AI 'Organize similar tabs' (Tab organizer) was discontinued (policy support ~136). Gemini only reads tabs ([dev.to](<https://dev.to/tabzipsa/chrome-sunset-its-ai-tab-organizer-so-i-built-my-own-15pa>))
- **Edge** ✅ Yes: Tab organization AI suggests groups. Expanded suggestions for group and Workspace names and visual elements in 155 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: 27 Organize Tabs: create automatically/suggest only/off. Requires Apple Intelligence, supports Korean ([apple.com](<https://www.apple.com/macos/feature-availability/>))
- **Firefox** 🟡 Partial: Local AI tab suggestions and group names are English locales only. Smart Window organization is beta, some regions ([support.mozilla.org](<https://support.mozilla.org/no/kb/how-use-ai-enhanced-tab-groups>))
- **Brave** ✅ Yes: Leo organizes tabs by topic, moves them between windows and closes them (approval before execution, 1.93) ([piunikaweb.com](<https://piunikaweb.com/2026/07/31/brave-update-out-with-massive-changelog/>))
- **Aside** ✅ Yes: Tidy: AI groups tabs in the current window and assigns icons, 300-character custom prompt ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="tab-containers"></a>

### Per-tab isolated cookie containers

`tab.containers`

- **Sid** ✅ Yes: Four containers (Personal, Work, Banking, Shopping), each with its own cookies and storage. Set from the tab menu's Container submenu, or with New Tab in Container. The engine gives each container its own context ([`crates/engine-cef/src/runtime/containers.rs:17`](../../../crates/engine-cef/src/runtime/containers.rs#L17), [`crates/browser-core/src/tabs/containers.rs:19`](../../../crates/browser-core/src/tabs/containers.rs#L19)). Containers use the profile's proxy, but this was not run
- **sid-browser** — No: No container tabs. Substituted by profile separation and per-profile proxies
- **Chrome** — No: No container tabs. Substituted by separate profiles and Incognito windows †
- **Edge** — No: No container tabs. Substituted by separate profiles and automatic profile switching †
- **Safari** — No: No per-tab containers. Profiles (per window) separate cookies and history ([support.apple.com](<https://support.apple.com/en-au/105100>))
- **Firefox** ✅ Yes: Built-in Containers from 153 (Preview): separate logins and cookies by name, color and icon; reordering in 155 ([blog.mozilla.org](<https://blog.mozilla.org/en/firefox/firefox-containers-preview/>))
- **Brave** ✅ Yes: Built into desktop since 1.92. Enable in Settings, then right-click a tab and choose Open in container ([brave.com](<https://brave.com/blog/containers/>))
- **Aside** ❔ Unknown: No mention of container tabs. Accounts are separated with profiles †

<a id="tab-session_restore"></a>

### Restore previous windows and tabs at launch

`tab.session_restore`

- **Sid** ✅ Yes: With the default 'Continue where you left off', restores windows, tabs, workspaces, groups and split ([`crates/browser-core/src/profile.rs:106`](../../../crates/browser-core/src/profile.rs#L106))
- **sid-browser** ✅ Yes: Restore previous windows and tabs at startup (Settings > On startup), Restore Last Session (`apps/macos/Sources/App/Browser/SessionStore.swift:215@ff2938f8`)
- **Chrome** ✅ Yes: Settings > On startup > 'Continue where you left off' †
- **Edge** ✅ Yes: Settings > On startup > Open tabs from the previous session †
- **Safari** ✅ Yes: Open-at-startup option in Settings > General (last session windows), History > Reopen All Windows †
- **Firefox** ✅ Yes: Settings > General > Open previous windows and tabs †
- **Brave** ✅ Yes: Startup setting to 'continue previous tabs' †
- **Aside** ✅ Yes: Restoring the previous session on launch is the default (since v1.0.706.1) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-crash_restore"></a>

### Restore after browser crash; crashed-page screen with reload

`tab.crash_restore`

- **Sid** ✅ Yes: The session is written as tabs change, at most every 2 seconds, and after an abnormal exit (a run that ends without closing its windows) the next launch asks whether to restore the windows and tabs of that session, whatever the startup setting ([`crates/desktop/src/app/profile_state.rs:100`](../../../crates/desktop/src/app/profile_state.rs#L100)). A tab whose renderer ends shows This page stopped working with a Reload button; a tab whose renderer Chromium evicted to save memory is told apart from a crash and loaded again when it is opened (2026-12-06, built, not run) ([`crates/desktop/src/viewport.rs:153`](../../../crates/desktop/src/viewport.rs#L153), [`crates/engine-cef/src/client/navigation.rs:37`](../../../crates/engine-cef/src/client/navigation.rs#L37))
- **sid-browser** ✅ Yes: Detects abnormal exit with a run flag and offers restore. Tab renderer crash page (`apps/macos/Sources/App/Browser/SessionStore.swift:126@ff2938f8`)
- **Chrome** ✅ Yes: 'Restore pages' prompt after an abnormal exit, reload from the tab crash screen †
- **Edge** ✅ Yes: Page restore prompt after an abnormal exit, refresh from the error screen †
- **Safari** ✅ Yes: Crashed pages reload automatically (error screen if repeated), session restored on relaunch †
- **Firefox** ✅ Yes: Session restore after abnormal exit, reload from the tab crash screen †
- **Brave** ✅ Yes: Chromium crash restore prompt and error page reload †
- **Aside** ✅ Yes: Offers a recovery prompt after a crash (fix record for a repeated-display bug) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="tab-link_modifiers"></a>

### Cmd/middle/shift-click opens link in background tab / new window

`tab.link_modifiers`

- **Sid** ✅ Yes: ⌘ or middle click opens the link in a background tab after the current one, ⇧⌘ in the foreground, and ⇧ in a new window. A background tab starts loading at once, while the current page stays in front ([`crates/engine-cef/src/client/navigation.rs:31`](../../../crates/engine-cef/src/client/navigation.rs#L31), [`crates/desktop/src/window/tab_actions.rs:14`](../../../crates/desktop/src/window/tab_actions.rs#L14))
- **sid-browser** ✅ Yes: Wires Chromium behaviors such as ⌘click and middle click background tab, ⇧ new window (`apps/macos/Sources/App/Browser/UI/MiddleClick.swift:11@ff2938f8`)
- **Chrome** ✅ Yes: ⌘+click background tab, ⌘⇧ foreground tab, Shift new window, wheel click new tab †
- **Edge** ✅ Yes: ⌘+click new tab (background), Shift new window, wheel click new tab †
- **Safari** ✅ Yes: ⌘-click opens a new tab, ⇧⌘-click opens and activates a new tab, ⌥-click downloads the link (adjustable in Tabs settings) ([support.apple.com](<https://support.apple.com/guide/safari/keyboard-shortcuts-and-gestures-cpsh003/27.0/mac/27>))
- **Firefox** ✅ Yes: ⌘-click new tab, ⇧⌘-click switch to new tab, ⇧-click new window †
- **Brave** ✅ Yes: Standard Chromium Cmd/Shift/middle-click behavior †
- **Aside** ✅ Yes: Presumed inherited from default Chromium Cmd/Shift/middle-click behavior †
