# Sid: gaps and suggested order

[← Guide](README.md)

## Completed

Completed on 2026-12-04 in the `feat/platform-parity` worktree, not yet committed. These items came from the platform and basics tables below. Their rows in [features/01](features/01-platform-and-basics.md) are now ✅.

| Item | What was done | What is left |
|---|---|---|
| Ships a Windows desktop app | `packaging/build.py` writes `SID-windows-x86_64.zip` with a `.sid-package` marker and `SHA256SUMS` | Not built or run on Windows. Some features are still macOS-only |
| Ships a Linux desktop app | `packaging/build.py` writes `SID-linux-x86_64.tar.gz` with the CEF runtime, marker and `SHA256SUMS` | Not built or run on Linux. Keyboard layouts, IME, accessibility, rendering speed, and Chromium sandbox setup on user machines are unvalidated |
| Updates itself without manual reinstall | Settings > About > Check downloads the platform archive, verifies it against `SHA256SUMS`, and replaces the packaged copy on restart. Development builds are never replaced | Starts only when the user asks, with no background checks. Not yet run against a published release. Trust rests on the release checksum, not a signature |
| Ships an iOS/iPadOS app | One universal target for iPhone and iPad, with bookmarks, visit history (remove and clear), and a bookmark star. Both use the shared Rust library in `library.json` | No AI on mobile. Type-checked against the simulator SDK, not run in a simulator |
| Ships an Android app | Bookmarks, visit history (remove and clear), and a bookmark star, from the same Rust library | No AI on mobile. Not compiled here, because no JDK or Android SDK is installed |

## Suggested order

A suggested order determined by looking at how many browsers support each item, the harm when it is missing, and whether a reference implementation exists. Sizes are rough guesses from reading code and are not firm estimates.

### 1. Keep translation from bypassing the profile proxy

- **Why:** Even in profiles with a proxy assigned, for page translation the app requests Google directly, exposing the real IP along with the text to translate.
- **How:** Send the requests in window/translation/service.rs through the profile proxy relay. Until then, turn translation off in proxy profiles, as with search suggestions, and tell the user why.
- **Estimated size:** Small

### 2. Fix link opening behavior

- **Why:** If ⌘/middle click does not open a new tab, the most frequently used habit breaks.
- **How:** Add OnOpenURLFromTab handling to engine-cef. ⌘ and middle click open a background tab, ⇧⌘ a foreground tab, ⇧ click a new window.
- **Estimated size:** Small

### 3. Revive login and payment popups

- **Why:** on_before_popup cancels the popup and opens a new tab, severing window.opener.
- **How:** Do not cancel the popup; adopt it into a Sid tab or window to keep the opener. sid-browser's adoptPopup approach is a reference.
- **Estimated size:** Medium

### 4. Save tabs frequently and restore after a crash

- **Why:** Currently, on a crash, tab changes since the last save are lost.
- **How:** When tabs change, batch briefly and then save (already uses temp file replacement). Mark abnormal exits to ask ‘Restore?’ on the next run, and add a renderer crash screen.
- **Estimated size:** Small–medium

### 5. Clean up first-run data and history limit

- **Why:** New users receive demo tabs and bookmarks, and visit history is cut off at 200.
- **How:** Move the sample data of initial_tabs and initial_profile to demo only, and change how visit history is stored to raise the limit greatly.
- **Estimated size:** Small

### 6. Actually wire up the displayed shortcuts

- **Why:** When a shortcut written in a menu does nothing, it feels broken. Cache-bypassing reload, ⌘1–9, back history list and recently closed list are also basics.
- **How:** Match bindings in keymap.rs and add ⇧⌘R and ⌘1–⌘9. Long press on the back button uses the DevTools history list.
- **Estimated size:** Small

### 7. Complete address bar suggestions

- **Why:** The address bar in normal windows does not suggest visit history or bookmarks. Currently only private windows suggest both, and search suggestions in normal windows are off by default.
- **How:** Use the bookmark and history lookup already in private windows (suggest_private_pages in window/suggestions.rs) in normal windows too. Then add ‘switch to tab’, inline autocomplete and paste and go. For ranking, refer to sid-browser's crates/core/src/suggest_rank.rs.
- **Estimated size:** Small–medium

### 8. Download controls and warnings

- **Why:** There is no pause or cancel, and dangerous files are received without warning.
- **How:** Wire pause, resume and cancel of the CEF download callback, and require confirmation for executables and insecure (HTTP) downloads. Also add drag-and-drop of completed files.
- **Estimated size:** Medium

### 9. Complete the password flow

- **Why:** Without a save prompt and strong password generation, switching is hard.
- **How:** Detect login submission and offer to save, and suggest long passwords in sign-up fields (sid-browser crates/core/src/page_scripts.rs). Verify passkey behavior by running it.
- **Estimated size:** Medium–large

### 10. Distribution trust: background updates, signing, dangerous site warnings

- **Status:** In-app updates and release archives are done (2026-12-04). Signing, background checks and dangerous site warnings remain.
- **Why:** Updates start only when the user asks, signing is ad-hoc, and there is no Safe Browsing.
- **How:** Do signed and notarized distribution first, since the in-app update trusts only the release's SHA256SUMS. Then add background checks, after deciding how they use the profile proxy, because the check does not go through it today. For the dangerous site list, decide the supply method first (sid-browser has only the client, with an empty service).
- **Estimated size:** Large

### 11. AI off switch and permission modes

- **Why:** Being able to turn it off when unwanted and seeing what has been allowed are becoming the basis of trust.
- **How:** In Settings > You and the Agent, add a full off switch and per-feature status, and read-only, confirm-then-run and allow-all modes. Payment and deletion confirmation on by default.
- **Estimated size:** Small–medium

### 12. Korean UI

- **Why:** All the major browsers compared provide a Korean interface.
- **How:** Gather screen strings in one place and add ko resources. Start with settings and menus.
- **Estimated size:** Medium

### 13. Parallel agents and external control

- **Why:** Currently it is one task per window and stops if you switch tabs. There is also no channel for external agents to use.
- **How:** As in sid-browser, keep rendering run tabs in the background, then port the CLI and MCP server (crates/cli) in stages. External connections off by default, approved per connection, always indicated.
- **Estimated size:** Large

## Screens that are not wired up

- crates/desktop/src/pages/settings/diagnostics.rs:45 — many sid:// pages show only a description and 'A live panel is unavailable in this build.'
- crates/desktop/src/pages/settings/diagnostics.rs:136 — help/credits pages are static content of a few lines
- crates/desktop/src/pages/settings/content.rs:19 — Camera/Microphone 'System default' rows have no control
- crates/desktop/src/pages/settings/navigation/entries.rs:31,45,71,78,125,144,184 — settings search terms imply nonexistent features (tab and extension sync, passkey, captcha, playwright, cron, API, hold command q, safe browsing, live captions)
- crates/desktop/src/chrome/popup/native/page.rs:40,58 — ⌘P and ⌘U labels in menus have no key binding
- crates/desktop/src/chrome/popup/native/tabs.rs:131,151,160 — ⇧⌘D, ⇧⌘B and ⇧Esc labels have no key binding
- crates/desktop/src/chrome/popup/native/bookmarks.rs:80 — 'Rename...' item is always disabled
- crates/desktop/src/chrome/popup/native/page.rs:84 — QR item is disabled outside macOS
- crates/agent-home/src/home/input.rs:19 — outside the demo, the Full Agent microphone button only shows a 'please type' notice (no speech recognition)
- crates/agent-home/src/home.rs:308 — no code reads the Full Agent 'Sound' toggle value
- crates/agent-home/src/home.rs:131 — Full Agent 'Today' panel has data only in the demo; 'No items for today.' in real use
- crates/agent-home/src/home/demo.rs:4 — missions and memories (MEMORIES/SKILLS) in 'Show demo' are fixed fake data

## Sid weaknesses

- Link handling: there is no background tab for ⌘/middle click (presumed from code to navigate the current tab), and all page popups are turned into foreground new tabs with window.opener severed, so there is a risk of breaking OAuth and payment popups.
- Gaps in everyday basics: no hard reload, ⌘1–9, back history list, recently closed list, tab multi-select, or history/bookmark autocomplete in normal windows (only in private windows, and search suggestions are off by default). The ⌘P, ⌘U, ⇧⌘D and ⇧⌘B labels in context menus have no bindings, and there is also no macOS Edit/View/Window menu.
- Data safety: the session is saved only when the last window is closed or on quit, so tabs are lost on a crash, and there is no crash page. Visit history is capped at 200, and demo tabs and bookmarks are seeded on first run.
- Downloads, security and distribution: no pause, cancel or dangerous file warning, Safe Browsing or background auto-update. Even in proxy profiles, for page translation the app requests Google directly, exposing the real IP. The macOS bundle is ad-hoc signed (not notarized), and H.264/DRM playback is very likely unsupported.
- Passwords and extensions: no save prompt, generation or TOTP, and no trace of passkey settings. Extensions are installed and managed in a separate Chrome runtime window, and whether they work in normal tabs is unverified.
- AI constraints: OpenRouter/OpenAI key required (no local models), 1 task per window that stops if the active tab changes, no parallel or scheduled tasks, and Google integration requires the user to supply OAuth client environment variables and is read-only.
- Unfinished UI: many sid:// pages show 'live panel unavailable', settings search terms point to nonexistent features (playwright, cron, safe browsing, live captions etc.), and the Full Agent microphone, Sound and Today do not work.
- Accessibility and localization: the UI is English only, screen reader support of its own GPUI screens is unverified, and spelling correction suggestions are missing from its own right-click menu.

## Missing basics (at least 4 of Chrome, Edge, Safari, Firefox, Brave support it; Sid does not): 28

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Interface available in Korean](features/01-platform-and-basics.md#plat-korean_ui) | — UI strings are fixed in English (settings page lang=en); no localization system. Only the default translation target is ko | 🟡 App strings in ko.lproj are only 153 machine-translated lines (key menus missing). Shared settings pages are fully in ko<br>`apps/macos/Sources/App/App/AppLanguages.swift:8@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave |
| [Close a group and reopen it later](features/02-tabs-and-windows.md#tab-saved_groups) | — No feature to close and save a group (only opening a bookmark folder as a new tab group) | ✅ Save while closing a group (Close and Save), reopen from Saved Tab Groups in the Tab menu<br>`apps/macos/Sources/App/Browser/TabStore.swift:1315@ff2938f8` | Chrome, Safari, Firefox, Brave, Aside |
| [Select several tabs and act on them together](features/02-tabs-and-windows.md#tab-multiselect) | — No multi-select of tabs with shift/⌘ click | ✅ Select with ⌘/⇧ click, then batch actions from the right-click menu<br>`apps/macos/Sources/App/Browser/TabStore.swift:1297@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Recently closed list](features/02-tabs-and-windows.md#tab-recently_closed) | — No list UI. The History popup shows visit history only; ⇧⌘T restores sequentially | ✅ History menu Recently Closed has tabs, windows and groups, kept after relaunch<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:318@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Restore after browser crash; crashed-page screen with reload](features/02-tabs-and-windows.md#tab-crash_restore) | — The session is saved only when the last window is closed or on quit, so it is lost on abnormal exit. No crash page or reload screen | ✅ Detects abnormal exit with a run flag and offers restore. Tab renderer crash page<br>`apps/macos/Sources/App/Browser/SessionStore.swift:126@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Cmd/middle/shift-click opens link in background tab / new window](features/02-tabs-and-windows.md#tab-link_modifiers) | — OnOpenURLFromTab not implemented: ⌘/middle click is presumed to open in the current tab (execution unverified) | ✅ Wires Chromium behaviors such as ⌘click and middle click background tab, ⇧ new window<br>`apps/macos/Sources/App/Browser/UI/MiddleClick.swift:11@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| ['Switch to tab' from a suggestion](features/03-address-bar-and-search.md#addr-switch_tab) | — No 'switch to open tab' item in the suggestion list (@tabs search is separate) | ✅ Switch to tab row in suggestions<br>`crates/core/src/suggest_rank.rs:333` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Typed prefix completes inline](features/03-address-bar-and-search.md#addr-inline_complete) | — No inline autocomplete in its own address bar | ✅ Inline address autocomplete (open with Enter), delete history suggestion with ⇧fn⌫<br>`apps/macos/Sources/App/Browser/Suggestions.swift:58@ff2938f8`, `apps/macos/Sources/App/App/WindowChrome.swift:833@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Calculator / unit conversion answers in the box](features/03-address-bar-and-search.md#addr-instant_answer) | — No instant answers for calculations or unit conversion | 🟡 Instant answers only for arithmetic and powers (copy with Enter). No unit or currency conversion<br>`crates/core/src/suggest.rs:153` | Chrome, Edge, Firefox, Brave |
| [Paste and Go / Paste and Search](features/03-address-bar-and-search.md#addr-paste_go) | — No Paste and Go in the address bar context menu | ✅ Address bar right-click Paste and Go / Paste and Search<br>`apps/macos/Sources/App/App/WindowChrome.swift:641@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Long-press or right-click Back/Forward list](features/04-page-tools.md#page-history_menu) | — Back/forward are click only. No history list on long press or right-click | ✅ Long press or right-click back/forward buttons for the history list (DevTools getNavigationHistory)<br>`apps/macos/Sources/App/Browser/BrowserModel.swift:317@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Hard reload](features/04-page-tools.md#page-hard_reload) | — Only reload; no shortcut or menu for cache-bypassing reload | ✅ ⇧⌘R cache-bypassing reload, stop<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:180@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Copy link to highlighted text](features/04-page-tools.md#page-text_fragment) | — No menu to copy a link to selected text | ✅ After selecting, right-click Copy Link to Highlight<br>`crates/core/src/menu/page.rs:258` | Chrome, Edge, Safari, Brave, Aside |
| [Install a site as an app / web app](features/04-page-tools.md#page-web_apps) | — No feature to install sites as apps | — No installing sites as apps (PWA) | Chrome, Edge, Safari, Brave |
| [Block or limit autoplaying video/audio](features/04-page-tools.md#page-autoplay) | — No autoplay blocking setting | — No autoplay policy setting (tab and site mute only) | Edge, Safari, Firefox, Brave |
| [Warns about or blocks dangerous downloads](features/05-bookmarks-history-and-downloads.md#lib-download_safety) | — can_download always allows; no dangerous file warning | — No dangerous file or insecure download warning. The threat list is also disabled for lack of a service<br>`crates/core/src/library/downloads.rs` | Chrome, Edge, Firefox, Brave |
| [Drag a finished download into other apps](features/05-bookmarks-history-and-downloads.md#lib-download_drag) | — No drag-and-drop of download items | — 2.75.1's drag-and-drop of completed files disappeared after the download list moved to a web page<br>`apps/macos/Sources/App/Browser/Downloads.swift:390@ff2938f8`, `apps/views/ui/shell/downloads.js` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Suggest strong passwords](features/07-passwords-and-autofill.md#fill-generate) | — No strong password generation | ✅ Suggests a strong password (20 characters) in sign-up fields<br>`crates/core/src/page_scripts.rs:48`, `apps/macos/Sources/App/Profiles/PasswordManager.swift:70@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Breach / weak password alerts](features/07-passwords-and-autofill.md#fill-breach) | — No leaked or weak password warnings | 🟡 Reused and weak passwords are checked locally. Breach lookup is disabled because it needs a service<br>`crates/core/src/pages/passwords.rs:270` | Chrome, Edge, Safari, Firefox |
| [Safe browsing / phishing protection](features/08-privacy-and-security.md#priv-safe_browsing) | — No setting or malicious site list. CEF does not provide Chrome Safe Browsing | 🖼️ Dangerous site warning UI exists but there is no service URL to receive the threat list<br>`crates/core/src/threats.rs:59` | Chrome, Edge, Safari, Firefox, Brave |
| [Own add-on store (Firefox AMO, Safari App Store extensions, Edge Add-ons)](features/09-customization-and-extensions.md#cust-own_addons) | — No add-on store of its own | — No extension ecosystem of its own (agent skills and plugins are separate) | Chrome, Edge, Safari, Firefox |
| [Pin extension buttons to the toolbar](features/09-customization-and-extensions.md#cust-ext_pin) | — No pinning of extension buttons to the toolbar | ✅ Pin to toolbar from the puzzle button menu, unpin by right-click<br>`apps/macos/Sources/App/Plugins/ExtensionButtons.swift:8@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Remote debugging protocol](features/11-developer-tools.md#dev-remote_debug) | — CEF command-line arguments disabled, no debugging port (CDP is in-process only) | — No setting or guidance for an external remote CDP port. Instead the `sid` CLI and HTTP API | Chrome, Edge, Firefox, Brave |
| [Standard WebDriver / BiDi support](features/11-developer-tools.md#dev-webdriver) | —  | — No WebDriver/chromedriver support | Chrome, Edge, Safari, Firefox, Brave |
| [Plays H.264/AAC and DRM (Widevine/FairPlay) video](features/12-performance-and-media.md#perf-proprietary_codecs) | — Uses the CEF standard minimal distribution: H.264/AAC and DRM presumed unsupported (execution unverified) | 🟡 H.264/AAC included in the own engine build. Widevine DRM playback (Netflix etc.) unverified<br>`engine/build.sh:417` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Dock / taskbar menu and shortcuts](features/14-system-integration.md#sys-dock) | — No Dock/taskbar menu (only the Dock icon color matches the theme) | ✅ Dock menu (new window, private window etc.)<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:496@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [OS share sheet / share page](features/14-system-integration.md#sys-share) | — No system share sheet | — No macOS share sheet integration (substituted by link copy and QR) | Edge, Safari, Firefox, Brave |
| [Managed / enterprise policies](features/14-system-integration.md#sys-policies) | — No managed policy support (sid://policy is an empty notice) | — No code handling enterprise policy (Managed Preferences) | Chrome, Edge, Safari, Firefox, Brave |

## Partial basics (at least 4 support it; Sid is partial): 33

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Named/colored, collapsible tab groups](features/02-tabs-and-windows.md#tab-groups) | 🟡 Name-only groups, collapsible. No color assignment | ✅ Groups with color and name, collapse, group right-click menu<br>`apps/macos/Sources/App/Browser/UI/TabStrip.swift:667@ff2938f8` | Chrome, Edge, Firefox, Brave, Aside |
| [Drag a tab out to a new window or into another window](features/02-tabs-and-windows.md#tab-tear_off) | 🟡 Tab menu 'Move Tab to New Window' (moves the live page). No drag-out or drag between windows | ✅ Dragging out makes a new window follow the pointer. Also a Move Tab to New Window menu<br>`apps/macos/Sources/App/Browser/UI/TabDrag.swift:286@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Audio indicator and mute tab/site](features/02-tabs-and-windows.md#tab-mute) | 🟡 Mute tab or site from the tab menu (site is saved). No audio-playing or muted icon on the tab | ✅ Click the sound icon or Mute Tab. Detects only video/audio elements (excludes Web Audio)<br>`apps/macos/Sources/App/Browser/UI/TabStrip.swift:710@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Discard/sleep inactive tabs](features/02-tabs-and-windows.md#tab-sleep) | 🟡 Memory Saver (off by default) freezes pages after 60/30/5 minutes. Not a discard; pinned, playing and split tabs are excluded | ✅ Memory Saver 6/4/2 hours (off by default). Pinned, split, playing, input, downloading and agent tabs excluded<br>`apps/macos/Sources/App/Browser/TabSleeper.swift:16@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Live suggestions from the search engine](features/03-address-bar-and-search.md#addr-search_suggest) | 🟡 Must be enabled in settings (off by default). Google/DuckDuckGo/Bing suggestions (250ms). Kagi, private windows and proxy profiles are excluded | ✅ Must be enabled in settings (off by default). Not requested in private, proxy or identity-value profiles, or with a user search engine<br>`crates/core/src/settings/keys_browser.rs:80`, `apps/macos/Sources/App/Browser/AddressTyping.swift:146@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Suggestions from history, bookmarks, open tabs](features/03-address-bar-and-search.md#addr-local_suggest) | 🟡 Normal windows have no history, bookmark or tab suggestions. Only private windows suggest up to 7 bookmarks and history entries | ✅ Open tab, bookmark and history suggestions (ranking is shared Rust)<br>`crates/core/src/suggest_rank.rs:333` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [@tabs/@bookmarks/@history style scopes](features/03-address-bar-and-search.md#addr-scopes) | 🟡 Typing @tabs/@bookmarks/@history opens the corresponding list (not live filtering inside the address bar) | ✅ @tabs @bookmarks @history scoped search<br>`apps/macos/Sources/App/Browser/AddressTyping.swift:4@ff2938f8`, `crates/core/src/pages/search.rs:97` | Chrome, Edge, Firefox, Brave |
| [Lock/tune icon panel: permissions, cookies, certificate](features/03-address-bar-and-search.md#addr-site_info) | 🟡 Address bar site icon: only HTTPS/HTTP indication and Copy Address. Permissions are in the settings page | ✅ Address bar lock → connection, permissions and cookies panel (shared web page)<br>`apps/views/ui/shell/site-info.js:105`, `apps/macos/Sources/App/Web/SiteInfoPage.swift:7@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Generate a QR code for the page](features/03-address-bar-and-search.md#addr-qr) | 🟡 Page right-click 'Create QR Code' (macOS CoreImage). Disabled on other OSes | ✅ Generate QR code from the page menu<br>`apps/macos/Sources/App/Browser/UI/PageMenu.swift:252@ff2938f8` | Chrome, Edge, Firefox, Brave |
| [Translate selected text](features/04-page-tools.md#page-translate_selection) | 🟡 After selecting, Lasso 'Translate' quick question (requires AI model and key) | ✅ After selecting, right-click Translate Selection to (configured language)<br>`crates/core/src/menu/page.rs:282` | Chrome, Edge, Safari, Firefox, Aside |
| [Save page to disk](features/04-page-tools.md#page-save) | 🟡 Right-click Save As downloads the URL again (no choice of full-page save format) | ✅ ⌘S save page<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:130@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Link / image / selection / media / field context menus](features/04-page-tools.md#page-context_menu) | 🟡 Builds its own macOS native link, image, selection and input menus. No video/audio items or spelling suggestions | ✅ Shared Rust right-click menu (extension items, translate, lens, PIP etc.)<br>`crates/core/src/menu/page.rs:244` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Bookmark folders, open all](features/05-bookmarks-history-and-downloads.md#lib-folders) | 🟡 Only one folder level (no nesting). Open all, in a new window, or as a group | ✅ Folders and subfolders, folder menus<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:288@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Edit, move, search bookmarks](features/05-bookmarks-history-and-downloads.md#lib-manager) | 🟡 sid://bookmarks is a flat search list. Edit and move are in the context menu; no tree manager | ✅ ⌥⌘B sid://bookmarks manager<br>`apps/macos/Sources/App/Browser/SidPages.swift:152@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Import and export bookmarks](features/05-bookmarks-history-and-downloads.md#lib-bm_import_export) | 🟡 Chrome/Edge/Safari and HTML import (flattened into one folder). No HTML export | 🟡 Only Chrome/Safari import. No HTML file import or export<br>`crates/core/src/import/chrome.rs` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [History page grouped by day, searchable](features/05-bookmarks-history-and-downloads.md#lib-history) | 🟡 Searchable flat list, up to 200 entries and one per URL, no grouping by date | ✅ ⌘Y search and delete visit history<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:305@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Clear browsing data by range and type](features/05-bookmarks-history-and-downloads.md#lib-clear_data) | 🟡 Choose items and time range in Settings > Privacy. Cookies, cache etc. only for all time | ✅ Settings > Privacy: choose time range; history, downloads, cookies, cache, passwords, autofill, permissions, conversations<br>`apps/views/ui/shell/settings/privacy.js:139` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Progress, pause/resume/cancel/retry, show in folder](features/05-bookmarks-history-and-downloads.md#lib-downloads) | 🟡 Progress display and list (current run only, up to 200). No pause, cancel, retry or open item; only open folder | ✅ ⇧⌘J (panel ⌥⌘L) list, pause, resume, retry, auto-open by type<br>`apps/macos/Sources/App/Browser/Downloads.swift:214@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Sync bookmarks, history, tabs, passwords across devices](features/06-profiles-and-sync.md#sync-account) | 🟡 No account sync. Manual WebDAV (HTTPS) Merge & sync: only bookmarks, history, reading list and shortcuts | 🖼️ E2EE sync client and UI exist but do not work because the service URL is empty. No server code<br>`apps/macos/Config/Info.plist:100`, `crates/core/src/sync/service.rs:109` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Import data from other browsers](features/06-profiles-and-sync.md#sync-import) | 🟡 Chrome/Edge/Safari bookmarks and history (latest 1000), Netscape HTML. No passwords, cookies or Firefox | ✅ All Chrome profiles (bookmarks, history, cookies, passwords, extensions, tabs, search engines, addresses, cards), parts of Safari<br>`crates/core/src/import/chrome.rs`, `crates/core/src/import/job.rs` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Export bookmarks/passwords/data](features/06-profiles-and-sync.md#sync-export) | 🟡 Only encrypted file export (bookmarks, history, reading list, shortcuts). No HTML/CSV or password export | 🟡 Only about password CSV export. No bookmark or full data export<br>`apps/views/ui/shell/passwords.js:42` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Offer to save and autofill passwords](features/07-passwords-and-autofill.md#fill-save) | 🟡 No save prompt. Register manually in settings, then fill by choosing via right-click Autofill…/⇧⌘J (HTTPS and same origin) | ✅ Login save prompt and autofill (own Keychain store)<br>`apps/macos/Sources/App/Profiles/LoginStore.swift:94@ff2938f8`, `apps/macos/Sources/App/Profiles/PasswordManager.swift:188@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [View / edit / export saved passwords](features/07-passwords-and-autofill.md#fill-manage) | 🟡 Settings > Autofill: add, edit and delete logins. No password viewing or export | ✅ Passwords page: add, edit, delete, view, copy, CSV, agent access Ask/Allow/Never<br>`apps/views/ui/shell/passwords.js:247` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Address / contact autofill](features/07-passwords-and-autofill.md#fill-address) | 🟡 Fill a saved address by choosing it via input field right-click Autofill…/⇧⌘J (HTTPS only, no automatic suggestions) | ✅ Address saving and autofill<br>`apps/macos/Sources/App/Profiles/Autofill.swift:129@ff2938f8` | Chrome, Edge, Safari, Brave, Aside |
| [Payment card autofill](features/07-passwords-and-autofill.md#fill-cards) | 🟡 Fill a saved card by choosing it via input field right-click Autofill…/⇧⌘J (HTTPS only) | ✅ Card saving and autofill<br>`apps/macos/Sources/App/Profiles/Autofill.swift:217@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [HTTPS-first / HTTPS-only](features/08-privacy-and-security.md#priv-https_first) | 🟡 HTTPS-only toggle (off by default): upgrades all but localhost; no HTTP fallback or warning page | ✅ Secure connections warning: public internet/all connections. Off by default, per profile<br>`crates/core/src/pages/privacy.rs:76`, `apps/views/ui/shell/settings/privacy.js:186` | Chrome, Safari, Firefox, Brave |
| [Manage / enable / remove extensions](features/09-customization-and-extensions.md#cust-ext_manage) | 🟡 Opens chrome://extensions in a separate window; list, details and shortcuts | ✅ sid://extensions (Chromium extension management page)<br>`apps/macos/Sources/App/Browser/SidPages.swift:54@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Choose which toolbar buttons appear](features/09-customization-and-extensions.md#cust-toolbar) | 🟡 Only whether to show the Home and Downloads buttons | 🟡 Only about showing home and download buttons and pinning extensions. No free arrangement<br>`apps/views/ui/shell/settings/appearance.js:157` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [User can turn AI features off](features/10-ai-and-agents.md#ai-off_switch) | 🟡 The Lasso selection dot and area can be turned off, but there is no setting to turn off AI entirely (does nothing without a key) | — No switch to turn off AI entirely. Without a key set, no model calls and the sidebar is hidden<br>`apps/macos/Sources/App/Agent/AgentPageHost.swift:29@ff2938f8` | Chrome, Safari, Firefox, Brave |
| [chrome:// / sid:// style internal diagnostic pages](features/11-developer-tools.md#dev-builtin_pages) | 🟡 About 175 sid:// addresses registered. Apart from settings and some diagnostics, many show 'live panel is unavailable' | ✅ Internal pages such as sid://version<br>`apps/macos/Sources/App/Browser/SidPages.swift:17@ff2938f8` | Chrome, Edge, Firefox, Brave, Aside |
| [Spell check with custom dictionary](features/13-accessibility-and-language.md#a11y-spellcheck) | 🟡 Chromium spellcheck + languages and user words. Because it uses its own right-click menu, there are no correction suggestion items | ✅ Settings > Languages spellcheck on/off, manage the list of words learned by the Mac<br>`apps/views/ui/shell/settings/languages.js:132` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Respects or offers reduced motion](features/13-accessibility-and-language.md#a11y-reduced_motion) | 🟡 Settings pages and the agent cursor honor prefers-reduced-motion; 'Still' selectable on the start screen. Native UI does not honor it | 🟡 Start page and Sid mode honor macOS Reduce Motion. Native chrome in general unverified<br>`apps/macos/Sources/App/Web/SidModeHost.swift:21@ff2938f8`, `apps/views/ui/shell/start.html:336` | Chrome, Edge, Safari, Firefox, Brave |
| [Keeps running after the last window closes / background apps](features/14-system-integration.md#sys-background) | 🟡 A macOS setting (on by default) keeps the app running after the window is closed | ✅ Settings > System: keeps running in the background after the window is closed. Windowless background mode for CLI<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:474@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |

## Available in sid-browser, missing or partial in Sid: 16

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Run browser actions from the bar / command palette](features/03-address-bar-and-search.md#addr-actions) | — No command palette or address bar commands (only @ scopes) | ✅ Run browser commands from the address bar or ⌘K-style command bar<br>`crates/core/src/suggest_rank/commands.rs:6` | Firefox |
| [Ask AI directly from the address bar](features/03-address-bar-and-search.md#addr-ai_entry) | 🟡 'Ask ⌘K' on the right of the address bar opens the agent panel. The typed text is not sent straight to AI | ✅ Ask directly with Ask the agent at the end of address bar suggestions<br>`crates/core/src/suggest_rank.rs:353` | Chrome, Edge, Brave, Aside |
| [Visual search on an image or region](features/04-page-tools.md#page-visual_search) | 🟡 Lasso area 'Search image': sends the picture to an AI model to get a description and search term suggestions (key required). Not a lens search | ✅ Image right-click Search Image with Google Lens<br>`crates/core/src/menu/page.rs:244` | Chrome, Edge, Safari, Aside |
| [Control media playing in any tab from one place](features/04-page-tools.md#page-media_hub) | — No media controls across all tabs | ✅ Control playing tabs from the toolbar media control<br>`apps/macos/Sources/App/Browser/UI/MediaControls.swift:56@ff2938f8` | Chrome, Edge, Brave, Aside |
| [Different user-agent/fingerprint identity per profile](features/08-privacy-and-security.md#priv-identity_profile) | — Proxies are set per profile, but user-agent, time zone and fingerprint are not changed | ✅ Per-profile disguise of timezone, language, CPU, screen, canvas, WebGL, fonts and UA (requires own engine)<br>`engine/README.md:18` |  |
| [Install Chrome Web Store extensions](features/09-customization-and-extensions.md#cust-cws) | 🟡 The extensions menu opens the Web Store in a separate Chrome runtime window. Whether extensions work in normal tabs is unverified | ✅ The web store button changes to "Add to Sid" for installation. Extension popups, toolbar and side panel require the own engine<br>`apps/macos/Sources/App/Browser/BrowserModel.swift:468@ff2938f8`, `engine/README.md:43` | Chrome, Edge, Brave, Aside |
| [Side panel for tools / web apps / bookmarks](features/09-customization-and-extensions.md#cust-side_panel) | 🟡 Only the agent panel (left/right position selectable). No bookmark or web app panels | ✅ Agent sidebar (⌘K) and extension side panel, left/right position selectable<br>`apps/views/ui/shell/settings/appearance.js:194`, `engine/README.md:58` | Chrome, Firefox, Brave |
| [Several agent tasks at once in background tabs](features/10-ai-and-agents.md#ai-parallel) | — One run per window; stops if the active tab changes | ✅ Multiple runs execute concurrently (each in a background tab), `sid batch --parallel 3`<br>`README.md:58`, `crates/cli/src/main.rs:284` | Aside |
| [Generate images](features/10-ai-and-agents.md#ai-image_gen) | 🟡 When an image model is set and OpenRouter is used, draws an image, saves it to the downloads folder and shows it in the panel | ✅ Calls an image generation model, saves the result to Downloads and offers Show in Finder<br>`crates/runner/src/image.rs`, `apps/views/ui/shell/agent/panel.js:99` | Chrome, Edge, Aside |
| [Connectors to Gmail, Calendar etc.](features/10-ai-and-agents.md#ai-connected_apps) | 🟡 Only reads the latest 5 Gmail messages and Calendar events. Requires an OAuth client from environment variables | ✅ Gmail and Google Calendar connection (OAuth) and an MCP catalog<br>`apps/views/ui/shell/connected-apps.js`, `crates/connect/catalog.json` | Chrome, Aside |
| [Task history with steps / screenshots](features/10-ai-and-agents.md#ai-run_history) | 🟡 Diary: runs by date (type, status, duration). Steps and screenshots exist only as files in the runs folder | ✅ Conversation history and step collapsing, Diary by date, `sid runs show --trace`<br>`crates/core/src/diary.rs:1`, `crates/cli/src/main.rs:283` | Aside |
| [Answers cite the page text or sources used](features/10-ai-and-agents.md#ai-citations) | 🟡 Web search drafts show source links and 'Checked on the page'. No citation UI for ordinary answers | ✅ Answer cards show source page links and a Read from the page quote list, and mark items that could not be verified<br>`apps/views/ui/shell/agent/panel.js:80` | Edge, Brave, Aside |
| [Drive the browser from a first-party CLI](features/11-developer-tools.md#dev-cli) | 🟡 Only sid &lt;URL>, --help/--version and PATH installation. No tab control commands | ✅ `sid` CLI: run, open, click, fill, read, shot, flow, routine etc. --json, exit codes<br>`crates/cli/src/main.rs:280` | Aside |
| [HTTP API or MCP server so other agents/tools drive the browser](features/11-developer-tools.md#dev-agent_api) | — No HTTP API or MCP server for external agents (MCP client only) | ✅ `sid mcp` (MCP server), `sid serve` HTTP API on 127.0.0.1:8790 + scoped tokens<br>`crates/cli/src/main.rs:280` | Chrome, Safari, Aside |
| [Energy / battery saver](features/12-performance-and-media.md#perf-energy) | 🟡 Changes the Chromium battery saver setting value (20% or below/unplugged/always). Actual effect in CEF unverified | ✅ Performance > Energy Saver: at 20% battery or below / when unplugged (Chromium BatterySaver)<br>`apps/macos/Sources/Chromium/ChromiumBrowserView.mm:2659@ff2938f8` | Chrome, Edge, Brave |
| [Exclude browser window from screen capture](features/14-system-integration.md#sys-capture_hide) | 🟡 'Stealth mode' excludes the window from capture on macOS and Windows (not Linux). Capture on macOS 15+ may ignore it (unverified) | ✅ Stealth mode: excludes all windows from screenshots, recording and screen sharing (menu bar and Dock remain visible)<br>`apps/views/ui/shell/settings/privacy.js:123`, `apps/macos/Sources/App/Privacy/Stealth.swift:9@ff2938f8` |  |

## Needs a run to verify in Sid: 8

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Annotate / fill / sign PDF](features/04-page-tools.md#page-pdf_edit) | ❔ No editing features of the app's own. Whether the Chromium viewer's annotation tools are exposed is unverified | ❔ No PDF editing UI of its own. Whether annotation and signing work in the CEF PDF viewer needs verification by execution | Chrome, Edge, Firefox |
| [Picture-in-picture video](features/04-page-tools.md#page-pip) | ❔ No app UI (video right-click items removed). Whether a site's own PiP button works is unverified | ✅ Video right-click Picture in Picture<br>`crates/core/src/menu/page.rs:317` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Create and use passkeys](features/07-passwords-and-autofill.md#fill-passkeys) | ❔ No WebAuthn/passkey settings or entitlement in app code or bundle (ad-hoc signed). Chromium behavior unverified | ❔ No passkey UI or iCloud passkey entitlement. CEF default behavior such as security keys unverified<br>`apps/macos/Config/App.entitlements@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Works with 1Password/Bitwarden-style managers](features/07-passwords-and-autofill.md#fill-third_party) | ❔ Web Store extensions are installed in a separate Chrome window. Whether 1Password-type extensions work in normal tabs is unverified | 🟡 1Password etc. via Chrome extensions (own engine) and native messaging. Not actually verified<br>`engine/README.md:59` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Responsive design / device emulation](features/11-developer-tools.md#dev-responsive) | ❔ Chromium DevTools docked. Whether the device emulation tool is usable is unverified | ✅ Uses the device toolbar of Chromium DevTools (no separate UI)<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:219@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Browser UI and pages exposed to screen readers](features/13-accessibility-and-language.md#a11y-screen_reader) | ❔ GPUI's own UI is known to have a weak accessibility tree. Exposure of web pages is unverified | ❔ Only some SwiftUI chrome labels. No code to enable VoiceOver for CEF web content; needs verification by execution<br>`apps/macos/Sources/Chromium/ChromiumEngine.mm:41@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Web notifications / web push](features/14-system-integration.md#sys-notifications) | ❔ A Notifications permission item exists, but whether CEF actually displays notifications or web push is unverified | ❔ Site notification permission and Alerts helper exist. Whether CEF actually displays macOS notifications is unverified<br>`apps/macos/Sources/App/Browser/SitePermissions.swift:122@ff2938f8`, `apps/macos/scripts/build.sh:207@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Media keys and OS Now Playing](features/14-system-integration.md#sys-media_keys) | ❔ No app code. Media key integration of Chromium MediaSession unverified | ❔ No app code. Whether Chromium handles media keys by default needs verification by execution<br>`docs/chrome-ux-checklist.md:26` | Chrome, Edge, Safari, Firefox, Brave, Aside |

## Other differentiators (at least 2 competitors support it): 20

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [AI suggests or creates tab groups](features/02-tabs-and-windows.md#tab-ai_organize) | — No AI tab group suggestions | — No AI tab organization. The agent can only new/switch/close/park<br>`crates/harness/src/llm/model.rs:795` | Edge, Safari, Brave, Aside |
| [Per-tab isolated cookie containers](features/02-tabs-and-windows.md#tab-containers) | — No per-tab cookie containers (separation by profile only) | — No container tabs. Substituted by profile separation and per-profile proxies | Firefox, Brave |
| [Different default engine in private windows](features/03-address-bar-and-search.md#addr-private_engine) | — No separate default search engine setting for private windows | — No private-only search engine setting | Safari, Firefox, Brave |
| [Copy a link with tracking parameters stripped](features/03-address-bar-and-search.md#addr-clean_link) | — Copy Link copies the URL as is. No option to strip tracking parameters | — No copy with tracking parameters removed | Firefox, Brave |
| [Capture visible area / region / full page from the browser](features/04-page-tools.md#page-screenshot) | — No user-facing capture tool (CDP screenshots are for agent internal use) | 🟡 No UI tool. Only CLI `sid shot [element] [--full]`<br>`crates/cli/src/main.rs:292` | Edge, Firefox, Brave, Aside |
| [Preview a link without leaving the page](features/04-page-tools.md#page-link_preview) | — No link preview (Peek) | — No link Peek (peek is only for the sidebar edge) | Safari, Firefox |
| [Hide chosen page elements (distraction control / element picker)](features/04-page-tools.md#page-hide_elements) | — Only automatic element hiding from ad list rules. No feature for the user to pick and hide elements | 🟡 No element picker tool; hiding only via Site Boosts (user CSS/JS)<br>`crates/core/src/boosts.rs:14` | Safari, Brave |
| [Send a tab or file to another device](features/06-profiles-and-sync.md#sync-send_tab) | — No send tab to another device | — No send tab to device. Only sync's Open tabs (not working)<br>`apps/macos/Sources/App/Sync/SyncSettings.swift:3@ff2938f8` | Chrome, Edge, Firefox |
| [Store or autofill one-time codes](features/07-passwords-and-autofill.md#fill-totp) | — No saving or autofill of verification codes | 🟡 No TOTP storage. The agent reads verification email codes and links from connected Gmail<br>`crates/runner/src/mail.rs:164` | Safari, Aside |
| [Anti-fingerprinting protection](features/08-privacy-and-security.md#priv-fingerprint) | — No fingerprinting defense | 🟡 No general fingerprinting defense; identity-value disguise profiles (own engine) substitute canvas, WebGL, audio etc.<br>`engine/README.md:18` | Safari, Firefox, Brave |
| [Delete data on exit](features/08-privacy-and-security.md#priv-clear_on_exit) | — No clear-on-exit setting (session cookies are also kept) | — No automatic clear-on-exit setting (substituted by private and guest windows)<br>`apps/views/ui/shell/settings/privacy.js` | Edge, Firefox, Brave |
| [Masked email aliases](features/08-privacy-and-security.md#priv-email_alias) | —  | — No email aliases | Firefox, Brave |
| [Lock private tabs / profile / passwords with Touch ID etc.](features/08-privacy-and-security.md#priv-lock) | — No lock such as Touch ID | 🟡 Touch ID before viewing, copying or exporting saved passwords and cards. No private or profile lock<br>`apps/macos/Sources/App/Profiles/OwnerCheck.swift:12@ff2938f8` | Safari, Aside |
| [Remap keyboard shortcuts](features/09-customization-and-extensions.md#cust-shortcuts) | — No remapping of browser shortcuts (only the Lasso invocation key can be chosen) | 🟡 Only extension shortcuts and Lasso and Mini Popup hotkeys can be changed. Browser commands cannot be remapped<br>`apps/views/ui/shell/settings/system.js:48` | Firefox, Brave, Aside |
| [Use several tabs as context](features/10-ai-and-agents.md#ai-multi_tab) | — A run is bound to the single current tab. No selecting other tabs as references | 🟡 The agent opens its own set of task tabs and switches between them to compare. No @attaching user tabs<br>`crates/core/src/driver/run_tabs.rs:1`, `crates/harness/src/person/skills/browser-tabs/SKILL.md` | Chrome, Edge, Brave, Aside |
| [On-device or local model support](features/10-ai-and-agents.md#ai-local) | — Endpoints are fixed to OpenRouter/OpenAI. No local models or custom URL | — No local model setting (only the SID_OPENROUTER_URL environment variable for testing)<br>`crates/runner/src/main.rs:139` | Safari, Firefox, Brave, Aside |
| [Voice input or voice conversation](features/10-ai-and-agents.md#ai-voice) | 🖼️ The Full Agent microphone button only shows a 'please type' message outside the demo. No voice input | — No voice input or conversation (only macOS dictation as ordinary input) | Chrome, Edge, Aside |
| [Live captions for audio/video](features/13-accessibility-and-language.md#a11y-live_caption) | — Only a link to the system caption settings | 🟡 No captions of its own. Opens macOS Live Captions settings<br>`apps/views/ui/shell/settings/accessibility.js:31` | Chrome, Safari |
| [Highlight focused object](features/13-accessibility-and-language.md#a11y-focus) | — No focus highlight option | — No focus highlight setting<br>`apps/views/ui/shell/settings/accessibility.js` | Chrome, Edge, Safari |
| [Automatic image descriptions / alt text](features/13-accessibility-and-language.md#a11y-image_desc) | —  | — No image description generation (asking the agent is possible) | Chrome, Edge |
