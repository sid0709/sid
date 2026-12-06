# Bookmarks, history and downloads

[← Guide](../README.md)

13 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Bookmarks bar](#lib-bookmarks_bar) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Bookmark folders, open all](#lib-folders) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Edit, move, search bookmarks](#lib-manager) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Import and export bookmarks](#lib-bm_import_export) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Reading list / read later](#lib-reading_list) | ✅ | ✅ | ✅ | — | ✅ | — | ✅ | ❔ |
| [Collect pages/clips into collections or boards](#lib-collections) | 🟡 | — | — | — | — | — | — | ❔ |
| [History page grouped by day, searchable](#lib-history) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Ask or search history in natural language](#lib-history_ai) | 🟡 | — | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | ✅ |
| [Clear browsing data by range and type](#lib-clear_data) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Progress, pause/resume/cancel/retry, show in folder](#lib-downloads) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Warns about or blocks dangerous downloads](#lib-download_safety) | ✅ | — | ✅ | ✅ | 🟡 | ✅ | ✅ | ❔ |
| [Drag a finished download into other apps](#lib-download_drag) | 🟡 | — | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Choose download folder or ask each time](#lib-download_location) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Score** | **85** | **65** | **88** | **81** | **85** | **81** | **88** | **77** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="lib-bookmarks_bar"></a>

### Bookmarks bar

`lib.bookmarks_bar`

- **Sid** ✅ Yes: Bookmarks bar: always/start page/hidden ([`crates/desktop/src/chrome/popup/native/bookmarks.rs:201`](../../../crates/desktop/src/chrome/popup/native/bookmarks.rs#L201))
- **sid-browser** ✅ Yes: ⇧⌘B bookmarks bar (always/new tab only/hidden) (`apps/macos/Sources/App/App/SidBrowserApp.swift:288@ff2938f8`)
- **Chrome** ✅ Yes: ⌘⇧B, saved tab group buttons are shown too †
- **Edge** ✅ Yes: Favorites bar (⌘⇧B) †
- **Safari** ✅ Yes: Favorites Bar(⇧⌘B) †
- **Firefox** ✅ Yes: Bookmarks Toolbar(⇧⌘B) †
- **Brave** ✅ Yes: Bookmarks bar †
- **Aside** ✅ Yes: Bookmarks bar + collapsible Bookmarks section in the vertical sidebar (Settings > Appearance) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="lib-folders"></a>

### Bookmark folders, open all

`lib.folders`

- **Sid** ✅ Yes: Folders inside folders (up to 12 deep), made, renamed and deleted in the bookmark manager; the bar's folder list shows the folders inside with their pages; Open all, in a new window, or as a group takes the pages of the folders inside too; HTML export keeps the nesting (2026-12-04, compiled, not run) ([`crates/browser-core/src/profile/bookmark_tree.rs`](../../../crates/browser-core/src/profile/bookmark_tree.rs), [`crates/desktop/src/pages/settings/library.rs`](../../../crates/desktop/src/pages/settings/library.rs))
- **sid-browser** ✅ Yes: Folders and subfolders, folder menus (`apps/macos/Sources/App/App/SidBrowserApp.swift:288@ff2938f8`)
- **Chrome** ✅ Yes: Right-click folder > Open all / Open in new tab group †
- **Edge** ✅ Yes: Favorites folders, Open all †
- **Safari** ✅ Yes: Bookmark folders, open all in a folder in new tabs †
- **Firefox** ✅ Yes: Folders, open all in tabs †
- **Brave** ✅ Yes: Folders and open all †
- **Aside** ✅ Yes: Bookmark folders supported; Chromium folder depth preserved on import ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="lib-manager"></a>

### Edit, move, search bookmarks

`lib.manager`

- **Sid** ✅ Yes: sid://settings/bookmarks: the folder tree (New Folder, New Folder Inside, Rename, Delete), Edit a bookmark (name and address, in any folder), Move a bookmark (into any folder or to the top), Export, and the search list of every bookmark; edit and move are also in the bar's context menus (2026-12-04, compiled, not run). iOS and Android show the same bookmarks as a flat list with remove, and no edit or move ([`crates/mobile-bridge/src/library.rs`](../../../crates/mobile-bridge/src/library.rs), [`crates/browser-core/src/profile/bookmark_tree.rs`](../../../crates/browser-core/src/profile/bookmark_tree.rs), [`crates/desktop/src/pages/settings/library.rs`](../../../crates/desktop/src/pages/settings/library.rs))
- **sid-browser** ✅ Yes: ⌥⌘B sid://bookmarks manager (`apps/macos/Sources/App/Browser/SidPages.swift:152@ff2938f8`)
- **Chrome** ✅ Yes: chrome://bookmarks: search, organize by dragging, sort †
- **Edge** ✅ Yes: edge://favorites: search, organize, remove duplicate favorites †
- **Safari** ✅ Yes: Edit, move folders and search in Edit Bookmarks (⌥⌘B) †
- **Firefox** ✅ Yes: Library (⇧⌘O): edit, move, search, tags †
- **Brave** ✅ Yes: Bookmark manager (brave://bookmarks), side panel †
- **Aside** ✅ Yes: Presumed inherited from the Chromium bookmark manager †

<a id="lib-bm_import_export"></a>

### Import and export bookmarks

`lib.bm_import_export`

- **Sid** ✅ Yes: Import from Chrome, Edge, Brave, Vivaldi, Chromium, Opera, Arc, Dia, Safari, Firefox and Netscape HTML files (Arc's pinned tabs and Favorites come from its sidebar file; 2026-12-06, compiled, not run, the Arc and Dia paths from public descriptions) keeps the other browser's folders, folders inside folders included, in a folder named after it, without bookmarks already saved; sid://settings/bookmarks > Export bookmarks saves the Netscape HTML file other browsers import, nesting kept (2026-12-04, compiled, not run) ([`crates/desktop/src/profile_picker/import/sources.rs`](../../../crates/desktop/src/profile_picker/import/sources.rs), [`crates/desktop/src/profile_picker/import/sources/html.rs`](../../../crates/desktop/src/profile_picker/import/sources/html.rs))
- **sid-browser** 🟡 Partial: Only Chrome/Safari import. No HTML file import or export (`crates/core/src/import/chrome.rs`)
- **Chrome** ✅ Yes: Bookmark manager ⋮ > Import/Export HTML †
- **Edge** ✅ Yes: HTML import/export †
- **Safari** ✅ Yes: File > Import Browsing Data / Export Browsing Data(.zip) ([support.apple.com](<https://support.apple.com/guide/safari/ibrw9ffa6d10/mac>))
- **Firefox** ✅ Yes: HTML import/export, JSON backup and restore †
- **Brave** ✅ Yes: HTML import/export †
- **Aside** ✅ Yes: Import browser, Safari ZIP or bookmarks only. Export presumed based on the Chromium manager ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="lib-reading_list"></a>

### Reading list / read later

`lib.reading_list`

- **Sid** ✅ Yes: Add from the tab menu; open and delete in the reading list popup ([`crates/desktop/src/chrome/popup/toolbar/extras.rs:107`](../../../crates/desktop/src/chrome/popup/toolbar/extras.rs#L107))
- **sid-browser** ✅ Yes: Add to reading list, mark as read (`apps/macos/Sources/App/App/SidBrowserApp.swift:288@ff2938f8`)
- **Chrome** ✅ Yes: Add to reading list from the bookmark button or right-click, manage read status in the side panel †
- **Edge** — No: No dedicated reading list (substituted by favorites folders) †
- **Safari** ✅ Yes: Reading List (add with ⇧⌘D), offline saving and iCloud sync ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** — No: No desktop reading list after Pocket shut down (2025-07). Bookmarks substitute ([en.wikipedia.org](<https://en.wikipedia.org/wiki/Pocket_(service)>))
- **Brave** ✅ Yes: Sidebar Reading list †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="lib-collections"></a>

### Collect pages/clips into collections or boards

`lib.collections`

- **Sid** 🟡 Partial: `sid://collections` in the Library beside History and Bookmarks: named collections of pages, text and pictures with a note each, kept as bookmark folders under one folder titled Collections. The page menu, the toolbar menu and the command palette add a page, link, selection or image (not in private windows); dragging or arrows reorder, an edit sheet moves an item to another collection; each collection and all of them export to Markdown, HTML and CSV, or copy as Markdown. Pictures are kept as addresses, not copies, there are no thumbnails, and a whole collection cannot go to the share sheet. Built, not run (2026-12-06) ([`crates/browser-core/src/profile/collections.rs`](../../../crates/browser-core/src/profile/collections.rs), [`crates/desktop/src/window/collections.rs`](../../../crates/desktop/src/window/collections.rs), [`progress/G1.md`](../progress/G1.md))
- **sid-browser** — No: No collections or clipping (Memory Vault is separate)
- **Chrome** — No: No board-style collections or clipping. Substituted by the reading list and saved tab groups †
- **Edge** — No: Collections retired (further blocked in 147, removed in 149). Guidance for export and moving to favorites ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** — No: No clipping board. Tab Groups, Reading List and Quick Note substitute †
- **Firefox** — No: No clipping or collection board †
- **Brave** — No: No page collections (Playlist is mainly on iOS) † ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** ❔ Unknown: No mention of a page clipping board (Projects is a file space for AI work) †

<a id="lib-history"></a>

### History page grouped by day, searchable

`lib.history`

- **Sid** ✅ Yes: History page grouped by day (Today, Yesterday, dates; imported pages under Earlier) with search. Up to 10,000 pages, one entry a page, kept in `history.jsonl` beside the profile so a visit adds one line (2026-12-04, compiled, not run). iOS and Android keep the same history, up to 10,000 pages, as a list without search, and can remove entries or clear it ([`crates/mobile-bridge/src/library.rs`](../../../crates/mobile-bridge/src/library.rs), [`crates/desktop/src/pages/settings/history_days.rs`](../../../crates/desktop/src/pages/settings/history_days.rs), [`crates/browser-core/src/profile/history.rs`](../../../crates/browser-core/src/profile/history.rs))
- **sid-browser** ✅ Yes: ⌘Y search and delete visit history (`apps/macos/Sources/App/App/SidBrowserApp.swift:305@ff2938f8`)
- **Chrome** ✅ Yes: ⌘Y: by date, with search. Pages visited by auto browse are marked with a Gemini icon ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** ✅ Yes: History page: by date, search, tabs from other devices †
- **Safari** ✅ Yes: History > Show All History (⌘Y): list by date and search †
- **Firefox** ✅ Yes: Library and History sidebar (by date, search); from 160 drag items to the tab bar to open ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: Browsing history + 'Local history retention' period setting (1.93) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: View and delete browsing history, macOS History menu (per profile) ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="lib-history_ai"></a>

### Ask or search history in natural language

`lib.history_ai`

- **Sid** 🟡 Partial: The History page has an "Ask Sid about your history" card. Its question goes to the agent panel through the Lasso path with the history entries that match the question's words best plus the 25 latest, as lines of day, title and address in the person's time zone. By default the model sees titles, addresses and days, never page contents, so it finds pages by name and time, not by what they say. An opt-in local text index (Settings > History, off by default) adds bounded excerpts: pages left open about ten seconds are read with Readability into a SQLite full-text index in the profile folder (size and retention caps, never for private windows or excluded sites, with Pause and Clear index). Built, not run (2026-12-06) ([`crates/browser-core/src/history_digest.rs`](../../../crates/browser-core/src/history_digest.rs), [`crates/desktop/src/pages/settings/library.rs`](../../../crates/desktop/src/pages/settings/library.rs), [`crates/desktop/src/history_index.rs`](../../../crates/desktop/src/history_index.rs), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** — No: No AI natural-language history search. The agent cannot read history (`crates/harness/src/person/skills/browser-tabs/SKILL.md`)
- **Chrome** 🟡 Partial: Describe a page in everyday language to Ask Gemini to find a visited page (personal account with history sync; not available in Incognito or with work accounts) ([support.google.com](<https://support.google.com/chrome/answer/16716225>))
- **Edge** 🟡 Partial: Find past pages by describing them to Copilot, Journeys (English locales). A separate on-device AI history search was canceled in June ([piunikaweb.com](<https://piunikaweb.com/2026/06/29/microsoft-edge-ai-history-search-cancelled/>))
- **Safari** 🟡 Partial: History window uses keyword search. From 27.2, Siri AI (beta) answers based on Safari history and Reading List ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** 🟡 Partial: Smart Window (beta) references history on request and previews visited page times. Some regions ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-smart-window/>))
- **Brave** 🟡 Partial: Attach history and bookmarks with @ in the Leo input box and ask questions (1.85) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: The agent searches browsing history and Memory and answers in natural language ([docs.aside.com](<https://docs.aside.com/help/tasks.md>))

<a id="lib-clear_data"></a>

### Clear browsing data by range and type

`lib.clear_data`

- **Sid** 🟡 Partial: Choose items and a time range (last hour, 24 hours, 7 days, 4 weeks or all time) in Settings > Privacy > Clear browsing data. History, downloads and cookies go by the range: the engine walks Chromium's cookie manager and deletes the cookies created in that range, and All time keeps the DevTools path. The HTTP cache of the profile and its containers is cleared whole whatever range is chosen, because CEF cannot remove it by date; site permissions and saved sign-ins stay All-time only, and the range note says so (2026-12-06, built, not run) ([`crates/desktop/src/pages/operations/clear.rs`](../../../crates/desktop/src/pages/operations/clear.rs), [`crates/engine-cef/src/cookies.rs`](../../../crates/engine-cef/src/cookies.rs), [`crates/browser-core/src/cookies.rs`](../../../crates/browser-core/src/cookies.rs), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** ✅ Yes: Settings > Privacy: choose time range; history, downloads, cookies, cache, passwords, autofill, permissions, conversations (`apps/views/ui/shell/settings/privacy.js:139`)
- **Chrome** ✅ Yes: ⌘⇧⌫: selectively delete by time range and item (history, cookies, cache) †
- **Edge** ✅ Yes: ⌘⇧⌫ select time range and items. From 146, passwords are excluded from this screen ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: History > Clear History (last hour/today/since yesterday/all), Manage Website Data ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Choose time range and items in Clear data (⇧⌘⌫). 161 toolbar fire button (gradual) ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-161-updates/>))
- **Brave** ✅ Yes: Delete by time range and item type, option to delete on exit †
- **Aside** ✅ Yes: Last 15 min–All time, select cookies, cache, downloads, autofill. Vault is separate ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="lib-downloads"></a>

### Progress, pause/resume/cancel/retry, show in folder

`lib.downloads`

- **Sid** ✅ Yes: sid://settings/downloads/history shows progress and Pause/Resume and Cancel for a download under way, Retry for a canceled or interrupted one, Open and Show in Finder for a finished one (current run only, up to 200) (2026-12-04, compiled, not run) ([`crates/engine-cef/src/downloads/controls.rs`](../../../crates/engine-cef/src/downloads/controls.rs), [`crates/desktop/src/window/downloads.rs`](../../../crates/desktop/src/window/downloads.rs))
- **sid-browser** ✅ Yes: ⇧⌘J (panel ⌥⌘L) list, pause, resume, retry, auto-open by type (`apps/macos/Sources/App/Browser/Downloads.swift:214@ff2938f8`)
- **Chrome** ✅ Yes: Toolbar download bubble + chrome://downloads: pause, resume, cancel, show in Finder †
- **Edge** ✅ Yes: Download popup and edge://downloads: pause, resume, open folder †
- **Safari** ✅ Yes: Stop/Resume from the download button list. The list is cleared automatically after 1 day by default (changeable) ([support.apple.com](<https://support.apple.com/guide/safari/download-items-from-the-web-sfri40598/27.0/mac/27>))
- **Firefox** ✅ Yes: Downloads panel: pause, resume, retry, show folder †
- **Brave** ✅ Yes: Download management (pause/resume), copy download link (1.87) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Downloads button + Chromium download management. Agent output files are gathered in task details ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="lib-download_safety"></a>

### Warns about or blocks dangerous downloads

`lib.download_safety`

- **Sid** ✅ Yes: Programs, installers, scripts and disk images, and any file over plain HTTP from another computer, are held until the person chooses Keep or Discard (Discard is the default); by file type, with no reputation service (2026-12-04, compiled, not run) ([`crates/browser-core/src/download_safety.rs`](../../../crates/browser-core/src/download_safety.rs))
- **sid-browser** — No: No dangerous file or insecure download warning. The threat list is also disabled for lack of a service (`crates/core/src/library/downloads.rs`)
- **Chrome** ✅ Yes: Safe Browsing warns about or blocks dangerous and suspicious files; Enhanced protection does deep scanning †
- **Edge** ✅ Yes: Microsoft Defender SmartScreen warns about or blocks dangerous downloads †
- **Safari** 🟡 Partial: Warning when opening program files (Gatekeeper). Reputation-based download blocking is limited ([support.apple.com](<https://support.apple.com/guide/safari/download-items-from-the-web-sfri40598/27.0/mac/27>))
- **Firefox** ✅ Yes: Safe Browsing-based warning and blocking of dangerous files †
- **Brave** ✅ Yes: Dangerous file warnings based on Safe Browsing †
- **Aside** ❔ Unknown: Links to Safe Browsing settings, but dangerous download warning behavior is not confirmed ([docs.aside.com](<https://docs.aside.com/help/privacy.md>))

<a id="lib-download_drag"></a>

### Drag a finished download into other apps

`lib.download_drag`

- **Sid** 🟡 Partial: A finished download's row on the downloads page can be dragged into Finder or File Explorer, the desktop and apps that take file drops. The page marks the row and posts its id; Sid looks up the path it recorded for that download (it never takes a path from the page), refuses anything but a finished regular file asked for by the Downloads page, and starts a native drag: an `NSDraggingSession` with a file URL on macOS, a `DoDragDrop` call with a file list on Windows. None on Linux. Built, not run (the owner's agent, WP8, 2026-12-06) ([`crates/engine-cef/src/host/macos/download_drag.rs`](../../../crates/engine-cef/src/host/macos/download_drag.rs), [`crates/platform-windows/src/download_drag.rs`](../../../crates/platform-windows/src/download_drag.rs), [`crates/desktop/src/window/downloads.rs`](../../../crates/desktop/src/window/downloads.rs), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** — No: 2.75.1's drag-and-drop of completed files disappeared after the download list moved to a web page (`apps/macos/Sources/App/Browser/Downloads.swift:390@ff2938f8`, `apps/views/ui/shell/downloads.js`)
- **Chrome** ✅ Yes: Drag files from the download list to other apps or Finder †
- **Edge** ✅ Yes: Drag completed files to other apps †
- **Safari** ✅ Yes: Drag files from the download list to Finder or other apps †
- **Firefox** ✅ Yes: Drag download items to Finder or other apps †
- **Brave** ✅ Yes: Drag completed files †
- **Aside** ✅ Yes: Presumed inherited from Chromium download item dragging †

<a id="lib-download_location"></a>

### Choose download folder or ask each time

`lib.download_location`

- **Sid** ✅ Yes: Settings > Downloads: set folder, ask every time, file types to open automatically after completion ([`crates/desktop/src/pages/settings/downloads.rs:5`](../../../crates/desktop/src/pages/settings/downloads.rs#L5))
- **sid-browser** ✅ Yes: Settings > Downloads: folder, ask every time, show on completion, auto-open formats (`apps/views/ui/shell/settings/downloads.js:2`)
- **Chrome** ✅ Yes: Settings > Downloads: change location, 'ask where to save' toggle †
- **Edge** ✅ Yes: Settings > Downloads: location, ask every time †
- **Safari** ✅ Yes: Settings > General > File download location (choose a folder or ask every time) ([support.apple.com](<https://support.apple.com/guide/safari/download-items-from-the-web-sfri40598/27.0/mac/27>))
- **Firefox** ✅ Yes: Set a save folder or ask every time (160 fixes a macOS concurrent download issue) ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: Set a save folder or ask every time †
- **Aside** ✅ Yes: Presumed inherited from Chromium download location/ask every time settings †
