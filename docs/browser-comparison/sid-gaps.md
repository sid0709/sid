# Sid: gaps and suggested order

[← Guide](README.md)

## Suggested order

A suggested order determined by looking at how many browsers support each item, the harm when it is missing, and whether a reference implementation exists. Sizes are rough guesses from reading code and are not firm estimates.

### 1. Keep translation from bypassing the profile proxy (done 2026-12-04, compiled, not run)

- **Why:** Even in profiles with a proxy assigned, for page translation the app requests Google directly, exposing the real IP along with the text to translate.
- **How:** Send the requests in window/translation/service.rs through the profile proxy relay. Until then, turn translation off in proxy profiles, as with search suggestions, and tell the user why.
- **Done:** `app/proxy/route.rs` gives the app's own requests the way out a window's pages take: the relay's loopback SOCKS5 port (`socks5h`, so the site's name is never looked up here) for a proxied profile and its private windows, refused with a reason while the relay is not up. Translation asks for the route again for each batch.
- **Estimated size:** Small

### 2. Fix link opening behavior (done 2026-12-04)

- **Why:** If ⌘/middle click does not open a new tab, the most frequently used habit breaks.
- **How:** Add OnOpenURLFromTab handling to engine-cef. ⌘ and middle click open a background tab, ⇧⌘ a foreground tab, ⇧ click a new window.
- **Estimated size:** Small

### 3. Revive login and payment popups (done on macOS 2026-12-04, compiled, not run)

- **Why:** on_before_popup cancels the popup and opens a new tab, severing window.opener.
- **How:** Do not cancel the popup; adopt it into a Sid tab or window to keep the opener. sid-browser's adoptPopup approach is a reference.
- **Done (macOS):** the window keeps four tab ids reserved in the engine (`Tabs::reserve_id`). An allowed popup to a web or blank page is made by CEF parked in the window under one of them, the window adds its tab after the opener (`Tabs::adopt_popup`), and the engine moves the page into the tab when it is first shown. A page's `window.close()` now lets go of its view first, so it closes its tab and not the Sid window. Agent runs that follow popups keep loading them in their own tab. **Left:** Windows and Linux still open popups as tabs without the opener (their page hosts need the same adoption, which could not be compiled here).
- **Estimated size:** Medium

### 4. Save tabs frequently and restore after a crash (done 2026-12-04)

- **Why:** Currently, on a crash, tab changes since the last save are lost.
- **How:** When tabs change, batch briefly and then save (already uses temp file replacement). Mark abnormal exits to ask ‘Restore?’ on the next run, and add a renderer crash screen.
- **Estimated size:** Small–medium

### 5. Clean up first-run data and history limit (done 2026-12-04, compiled, not run)

- **Why:** New users receive demo tabs and bookmarks, and visit history is cut off at 200.
- **How:** Move the sample data of initial_tabs and initial_profile to demo only, and change how visit history is stored to raise the limit greatly.
- **Done:** a first run starts with the start page and an empty library; the sample tabs and bookmarks come only with `SID_DEMO=1`. History keeps 10,000 pages in `history.jsonl` beside the profile, one visit a line, so a visit no longer rewrites the whole profile; older profiles move their history there on the next save. The history page groups pages by day, in local time read at startup.
- **Estimated size:** Small

### 6. Actually wire up the displayed shortcuts (done 2026-12-04, compiled, not run)

- **Why:** When a shortcut written in a menu does nothing, it feels broken. Cache-bypassing reload, ⌘1–9, back history list and recently closed list are also basics.
- **How:** Match bindings in keymap.rs and add ⇧⌘R and ⌘1–⌘9. Long press on the back button uses the DevTools history list.
- **Done:** ⌘P, ⌥⌘U (Ctrl+U elsewhere; the menu now shows ⌥⌘U on macOS), ⇧⌘D, ⇧⌘B, ⇧Esc, ⇧⌘R, ⌘1–⌘8 and ⌘9 work from the window and from inside a page, F5 and Ctrl/Shift+F5 on Windows and Linux. Back and Forward list their pages on long press or right click. The app menu gains Print, Reload Ignoring Cache, Bookmark All Tabs and a View menu. Still no Edit or Window menu.
- **Estimated size:** Small

### 7. Complete address bar suggestions (done 2026-12-04)

- **Why:** The address bar in normal windows does not suggest visit history or bookmarks. Currently only private windows suggest both, and search suggestions in normal windows are off by default.
- **How:** Use the bookmark and history lookup already in private windows (suggest_private_pages in window/suggestions.rs) in normal windows too. Then add ‘switch to tab’, inline autocomplete and paste and go. For ranking, refer to sid-browser's crates/core/src/suggest_rank.rs.
- **Estimated size:** Small–medium

### 8. Download controls and warnings (done 2026-12-04, compiled, not run; drag-out left)

- **Why:** There is no pause or cancel, and dangerous files are received without warning.
- **How:** Wire pause, resume and cancel of the CEF download callback, and require confirmation for executables and insecure (HTTP) downloads. Also add drag-and-drop of completed files.
- **Done:** the downloads page has Pause/Resume, Cancel, Retry, Open and Show in Finder. Programs, scripts, installers and disk images, and plain-HTTP files from another computer, wait for Keep or Discard in a dialog of the window that started them (or on the downloads page). **Left:** dragging a finished file out needs a native drag source, or a check that Chromium allows a `DownloadURL` drag of a `file://` address from a sid:// page; not attempted without a run.
- **Estimated size:** Medium

### 9. Complete the password flow (save and generate done 2026-12-04, compiled, not run)

- **Why:** Without a save prompt and strong password generation, switching is hard.
- **How:** Detect login submission and offer to save, and suggest long passwords in sign-up fields (sid-browser crates/core/src/page_scripts.rs). Verify passkey behavior by running it.
- **Done:** the page bridge reports a sign-in an HTTPS page sends (form submit, Enter in a password field, or a click on a button by a filled one) and a new password field taking the keyboard; the browser takes the origin from the frame. A bar under the toolbar offers Save/Update/Never/Not Now, or Use Strong Password, which fills and saves at once. Settings > Sign-ins has Offer to save passwords. **Left:** suggestions under the field while typing, and passkeys (need a run).
- **Estimated size:** Medium–large

### 10. Distribution trust: updates, signing, dangerous site warnings (blocked: needs credentials and a service)

- **Why:** There is no self-update, signing is ad-hoc, and there is no Safe Browsing.
- **How:** Do signed and notarized distribution and verify-then-replace updates first. For the dangerous site list, decide the supply method first (sid-browser has only the client, with an empty service).
- **Prepared:** `packaging/macos/bundle.py` signs with a Developer ID identity, the hardened runtime and the helpers' entitlements when `SID_SIGN_IDENTITY` is set, and notarizes and staples when `SID_NOTARY_PROFILE` is also set (not run: no identity here). **Blocked:** signing needs an Apple Developer ID Application certificate in the keychain and notary credentials (`xcrun notarytool store-credentials`); self-update needs signed release artifacts plus an update manifest signed with a key whose public half ships in Sid, so a download is verified before it replaces the app; Safe Browsing needs an API key (Google Safe Browsing v4/v5) or another list supplier, and a decision on which.
- **Estimated size:** Large

### 11. AI off switch and permission modes (done 2026-12-04, compiled, not run)

- **Why:** Being able to turn it off when unwanted and seeing what has been allowed are becoming the basis of trust.
- **How:** In Settings > You and the Agent, add a full off switch and per-feature status, and read-only, confirm-then-run and allow-all modes. Payment and deletion confirmation on by default.
- **Done:** Use AI features (per profile) hides every AI entry point and stops runs; the section lists each feature's state. The agent panel's permission menu offers Read only, Ask first (the default, which asks before payments and deletions) and Auto; Read only refuses page-changing actions in the browser port, drops connected-app tools and tells the model.
- **Estimated size:** Small–medium

### 12. Korean UI (menus done 2026-12-04, compiled, not run; settings pages left)

- **Why:** All the major browsers compared provide a Korean interface.
- **How:** Gather screen strings in one place and add ko resources. Start with settings and menus.
- **Done:** `locale.rs` chooses English or Korean at launch (Settings > Languages > Sid’s language, or the system's preferred language), and `locale/ko.rs` holds the Korean for the app menus, every context menu (a test checks each menu word has its Korean), the sign-in bar and download questions. **Left:** the settings pages (HTML), the agent panel, the toolbar's tooltips and the start page.
- **Estimated size:** Medium

### 13. Parallel agents and external control

- **Why:** Currently it is one task per window and stops if you switch tabs. There is also no channel for external agents to use.
- **How:** As in sid-browser, keep rendering run tabs in the background, then port the CLI and MCP server (crates/cli) in stages. External connections off by default, approved per connection, always indicated.
- **Estimated size:** Large

## Screens that are not wired up

All wired up or hidden on 2026-12-04 (compiled, not run); the ⌘P/⌘U and ⇧⌘D/⇧⌘B/⇧Esc labels were bound with the shortcuts work.

- ~~diagnostics.rs — many sid:// pages show only a description and 'A live panel is unavailable in this build.'~~ They now say Sid has no page for that Chromium address and link to System information (hidden: Chromium's own WebUI is not routed).
- ~~diagnostics.rs — help/credits pages are static content of a few lines~~ Credits name each component's license and Show reveals the license files shipped with Sid.
- ~~content.rs — Camera/Microphone 'System default' rows have no control~~ Each opens the system's camera or microphone privacy settings (macOS, Windows).
- ~~navigation/entries.rs — settings search terms imply nonexistent features~~ Terms for account sync, passkeys, CAPTCHA, the CLI's automation, cron, the HTTP API, hold ⌘Q, Safe Browsing and live captions removed; terms for new features added.
- ~~bookmarks.rs — 'Rename...' item is always disabled~~ Removed from the bookmarks bar's own menu (the bar is no folder).
- ~~Full Agent microphone button outside the demo~~ Shown only in the demo.
- ~~Full Agent 'Sound' toggle that nothing reads~~ Removed.
- ~~Full Agent 'Today' panel with data only in the demo~~ Shown only in the demo.
- ~~'Show demo' missions and memories are fixed fake data~~ Show demo is offered only with `SID_DEMO=1`.

## Sid weaknesses

- Link handling: on macOS a page's popup (sign-in, payment) now becomes a tab right after its opener and keeps `window.opener`; on Windows and Linux it still opens as a new tab with the opener severed (2026-12-04, compiled, not run). ⌘, middle, ⇧⌘ and ⇧ clicks on links are handled as of 2026-12-04, but not run. A background tab from ⌘ or middle click starts loading at once.
- Gaps in everyday basics: hard reload, ⌘1–9, the back/forward list and the menus' ⌘P, ⌥⌘U, ⇧⌘D, ⇧⌘B and ⇧Esc shortcuts work as of 2026-12-04 (compiled, not run). Search suggestions are off by default, and there is no macOS Edit or Window menu.
- Data safety: the session is written as tabs change (at most every 2 seconds), after an abnormal exit the next launch asks whether to restore the session, and a page whose renderer ends shows a Reload screen (as of 2026-12-04, not run). Visit history keeps 10,000 pages, and the sample tabs and bookmarks come only with `SID_DEMO=1` (2026-12-04, compiled, not run).
- Downloads, security and distribution: downloads can be paused, resumed, canceled and retried, and programs and plain-HTTP files wait for Keep or Discard (2026-12-04, compiled, not run); no Safe Browsing or auto-update. The macOS bundle is ad-hoc signed (not notarized), and H.264/DRM playback is very likely unsupported.
- Passwords and extensions: a save/update bar and strong password generation as of 2026-12-04 (compiled, not run); no TOTP, and no trace of passkey settings. Extensions are installed and managed in a separate Chrome runtime window, and whether they work in normal tabs is unverified.
- AI constraints: OpenRouter/OpenAI key required (no local models), 1 task per window that stops if the active tab changes, no parallel or scheduled tasks, and Google integration requires the user to supply OAuth client environment variables and is read-only.
- Unfinished UI: wired up or hidden as of 2026-12-04 (compiled, not run): sid:// pages without a panel say so, settings search lists only real features, and the Full Agent's microphone, Today and demo show only in the demo.
- Accessibility and localization: menus and bars can be Korean as of 2026-12-04 (compiled, not run), the rest of the UI is English, screen reader support of its own GPUI screens is unverified, and spelling correction suggestions are missing from its own right-click menu.

## Missing basics (at least 4 of Chrome, Edge, Safari, Firefox, Brave support it; Sid does not): 12

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Updates itself (or via OS) without manual reinstall](features/01-platform-and-basics.md#plat-autoupdate) | — About checks the latest GitHub release and only opens the release page. No self-update | 🟡 `sid update` CLI replaces the app after checking SHA-256, signature and bundle id. The in-app check is disabled because the service URL is empty<br>`crates/cli/src/update.rs:5`, `apps/macos/Config/Info.plist:100@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Copy link to highlighted text](features/04-page-tools.md#page-text_fragment) | — No menu to copy a link to selected text | ✅ After selecting, right-click Copy Link to Highlight<br>`crates/core/src/menu/page.rs:258` | Chrome, Edge, Safari, Brave, Aside |
| [Install a site as an app / web app](features/04-page-tools.md#page-web_apps) | — No feature to install sites as apps | — No installing sites as apps (PWA) | Chrome, Edge, Safari, Brave |
| [Block or limit autoplaying video/audio](features/04-page-tools.md#page-autoplay) | — No autoplay blocking setting | — No autoplay policy setting (tab and site mute only) | Edge, Safari, Firefox, Brave |
| [Drag a finished download into other apps](features/05-bookmarks-history-and-downloads.md#lib-download_drag) | — No drag-and-drop of download items | — 2.75.1's drag-and-drop of completed files disappeared after the download list moved to a web page<br>`apps/macos/Sources/App/Browser/Downloads.swift:390@ff2938f8`, `apps/views/ui/shell/downloads.js` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Breach / weak password alerts](features/07-passwords-and-autofill.md#fill-breach) | — No leaked or weak password warnings | 🟡 Reused and weak passwords are checked locally. Breach lookup is disabled because it needs a service<br>`crates/core/src/pages/passwords.rs:270` | Chrome, Edge, Safari, Firefox |
| [Safe browsing / phishing protection](features/08-privacy-and-security.md#priv-safe_browsing) | — No setting or malicious site list. CEF does not provide Chrome Safe Browsing | 🖼️ Dangerous site warning UI exists but there is no service URL to receive the threat list<br>`crates/core/src/threats.rs:59` | Chrome, Edge, Safari, Firefox, Brave |
| [Own add-on store (Firefox AMO, Safari App Store extensions, Edge Add-ons)](features/09-customization-and-extensions.md#cust-own_addons) | — No add-on store of its own | — No extension ecosystem of its own (agent skills and plugins are separate) | Chrome, Edge, Safari, Firefox |
| [Pin extension buttons to the toolbar](features/09-customization-and-extensions.md#cust-ext_pin) | — No pinning of extension buttons to the toolbar | ✅ Pin to toolbar from the puzzle button menu, unpin by right-click<br>`apps/macos/Sources/App/Plugins/ExtensionButtons.swift:8@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Remote debugging protocol](features/11-developer-tools.md#dev-remote_debug) | — CEF command-line arguments disabled, no debugging port (CDP is in-process only) | — No setting or guidance for an external remote CDP port. Instead the `sid` CLI and HTTP API | Chrome, Edge, Firefox, Brave |
| [Standard WebDriver / BiDi support](features/11-developer-tools.md#dev-webdriver) | —  | — No WebDriver/chromedriver support | Chrome, Edge, Safari, Firefox, Brave |
| [Plays H.264/AAC and DRM (Widevine/FairPlay) video](features/12-performance-and-media.md#perf-proprietary_codecs) | — Uses the CEF standard minimal distribution: H.264/AAC and DRM presumed unsupported (execution unverified) | 🟡 H.264/AAC included in the own engine build. Widevine DRM playback (Netflix etc.) unverified<br>`engine/build.sh:417` | Chrome, Edge, Safari, Firefox, Brave, Aside |

## Partial basics (at least 4 support it; Sid is partial): 31

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
| [Interface available in Korean](features/01-platform-and-basics.md#plat-korean_ui) | 🟡 Menus, context menus, the sign-in bar and download questions in Korean (Settings > Languages, or a Korean system); settings pages and the agent panel still English (2026-12-04, compiled, not run) | 🟡 App strings in ko.lproj are only 153 machine-translated lines (key menus missing). Shared settings pages are fully in ko<br>`apps/macos/Sources/App/App/AppLanguages.swift:8@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave |
| [Ships a Windows desktop app](features/01-platform-and-basics.md#plat-windows) | 🟡 Windows host, sandbox and packaging code exists (SID.exe required). Some features are macOS-only; execution unverified | 🟡 Only apps/views Windows shell code exists. No release or execution verification<br>`README.md:119`, `apps/views/README.md:3` | Chrome, Edge, Firefox, Brave, Aside |
| [Ships a Linux desktop app](features/01-platform-and-basics.md#plat-linux) | 🟡 Only an offscreen rendering path exists, and build.py produces only an executable (no package). Execution unverified | 🟡 Only apps/views Linux shell code exists. No release or execution verification<br>`README.md:119`, `apps/views/README.md:3` | Chrome, Edge, Firefox, Brave |
| [Ships an iOS/iPadOS app](features/01-platform-and-basics.md#plat-ios) | 🟡 Early SwiftUI+WKWebView app: only tabs, address bar, back/forward and session saving. No bookmarks, history or AI | — No iOS target | Chrome, Edge, Safari, Firefox, Brave |
| [Ships an Android app](features/01-platform-and-basics.md#plat-android) | 🟡 Early Compose+WebView app (minSdk 26): roughly tabs, address bar and session. No bookmarks, history or AI | — No Android target | Chrome, Edge, Firefox, Brave |
| [Lock/tune icon panel: permissions, cookies, certificate](features/03-address-bar-and-search.md#addr-site_info) | 🟡 Site panel: connection, Copy Address, Copy Clean Link, Create QR Code, per-site Location, Camera, Microphone and Notifications choices, and a third-party cookie exception. No certificate details | ✅ Address bar lock → connection, permissions and cookies panel (shared web page)<br>`apps/views/ui/shell/site-info.js:105`, `apps/macos/Sources/App/Web/SiteInfoPage.swift:7@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Translate selected text](features/04-page-tools.md#page-translate_selection) | 🟡 After selecting, Lasso 'Translate' quick question (requires AI model and key) | ✅ After selecting, right-click Translate Selection to (configured language)<br>`crates/core/src/menu/page.rs:282` | Chrome, Edge, Safari, Firefox, Aside |
| [Save page to disk](features/04-page-tools.md#page-save) | 🟡 Right-click Save As downloads the URL again (no choice of full-page save format) | ✅ ⌘S save page<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:130@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Link / image / selection / media / field context menus](features/04-page-tools.md#page-context_menu) | 🟡 Builds its own macOS native link, image, selection and input menus. No video/audio items or spelling suggestions | ✅ Shared Rust right-click menu (extension items, translate, lens, PIP etc.)<br>`crates/core/src/menu/page.rs:244` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Bookmark folders, open all](features/05-bookmarks-history-and-downloads.md#lib-folders) | 🟡 Only one folder level (no nesting). Open all, in a new window, or as a group | ✅ Folders and subfolders, folder menus<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:288@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Edit, move, search bookmarks](features/05-bookmarks-history-and-downloads.md#lib-manager) | 🟡 sid://bookmarks is a flat search list. Edit and move are in the context menu; no tree manager | ✅ ⌥⌘B sid://bookmarks manager<br>`apps/macos/Sources/App/Browser/SidPages.swift:152@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Import and export bookmarks](features/05-bookmarks-history-and-downloads.md#lib-bm_import_export) | 🟡 Chrome/Edge/Safari and HTML import (flattened into one folder). No HTML export | 🟡 Only Chrome/Safari import. No HTML file import or export<br>`crates/core/src/import/chrome.rs` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Clear browsing data by range and type](features/05-bookmarks-history-and-downloads.md#lib-clear_data) | 🟡 Choose items and time range in Settings > Privacy. Cookies, cache etc. only for all time | ✅ Settings > Privacy: choose time range; history, downloads, cookies, cache, passwords, autofill, permissions, conversations<br>`apps/views/ui/shell/settings/privacy.js:139` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Sync bookmarks, history, tabs, passwords across devices](features/06-profiles-and-sync.md#sync-account) | 🟡 No account sync. Manual WebDAV (HTTPS) Merge & sync: only bookmarks, history, reading list and shortcuts | 🖼️ E2EE sync client and UI exist but do not work because the service URL is empty. No server code<br>`apps/macos/Config/Info.plist:100`, `crates/core/src/sync/service.rs:109` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Import data from other browsers](features/06-profiles-and-sync.md#sync-import) | 🟡 Chrome/Edge/Safari bookmarks and history (latest 1000), Netscape HTML. No passwords, cookies or Firefox | ✅ All Chrome profiles (bookmarks, history, cookies, passwords, extensions, tabs, search engines, addresses, cards), parts of Safari<br>`crates/core/src/import/chrome.rs`, `crates/core/src/import/job.rs` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Export bookmarks/passwords/data](features/06-profiles-and-sync.md#sync-export) | 🟡 Only encrypted file export (bookmarks, history, reading list, shortcuts). No HTML/CSV or password export | 🟡 Only about password CSV export. No bookmark or full data export<br>`apps/views/ui/shell/passwords.js:42` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Offer to save and autofill passwords](features/07-passwords-and-autofill.md#fill-save) | 🟡 Save/update bar after an HTTPS sign-in (2026-12-04, compiled, not run). Filling is on request via right-click Autofill…/⇧⌘J; no suggestions under the field | ✅ Login save prompt and autofill (own Keychain store)<br>`apps/macos/Sources/App/Profiles/LoginStore.swift:94@ff2938f8`, `apps/macos/Sources/App/Profiles/PasswordManager.swift:188@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [View / edit / export saved passwords](features/07-passwords-and-autofill.md#fill-manage) | 🟡 Settings > Autofill: add, edit and delete logins. No password viewing or export | ✅ Passwords page: add, edit, delete, view, copy, CSV, agent access Ask/Allow/Never<br>`apps/views/ui/shell/passwords.js:247` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Address / contact autofill](features/07-passwords-and-autofill.md#fill-address) | 🟡 Fill a saved address by choosing it via input field right-click Autofill…/⇧⌘J (HTTPS only, no automatic suggestions) | ✅ Address saving and autofill<br>`apps/macos/Sources/App/Profiles/Autofill.swift:129@ff2938f8` | Chrome, Edge, Safari, Brave, Aside |
| [Payment card autofill](features/07-passwords-and-autofill.md#fill-cards) | 🟡 Fill a saved card by choosing it via input field right-click Autofill…/⇧⌘J (HTTPS only) | ✅ Card saving and autofill<br>`apps/macos/Sources/App/Profiles/Autofill.swift:217@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [HTTPS-first / HTTPS-only](features/08-privacy-and-security.md#priv-https_first) | 🟡 HTTPS-only toggle (off by default): upgrades all but localhost; no HTTP fallback or warning page | ✅ Secure connections warning: public internet/all connections. Off by default, per profile<br>`crates/core/src/pages/privacy.rs:76`, `apps/views/ui/shell/settings/privacy.js:186` | Chrome, Safari, Firefox, Brave |
| [Manage / enable / remove extensions](features/09-customization-and-extensions.md#cust-ext_manage) | 🟡 Opens chrome://extensions in a separate window; list, details and shortcuts | ✅ sid://extensions (Chromium extension management page)<br>`apps/macos/Sources/App/Browser/SidPages.swift:54@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Choose which toolbar buttons appear](features/09-customization-and-extensions.md#cust-toolbar) | 🟡 Only whether to show the Home and Downloads buttons | 🟡 Only about showing home and download buttons and pinning extensions. No free arrangement<br>`apps/views/ui/shell/settings/appearance.js:157` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [chrome:// / sid:// style internal diagnostic pages](features/11-developer-tools.md#dev-builtin_pages) | 🟡 About 175 sid:// addresses. Settings and some diagnostics have pages; the rest say Sid has no page for that address (2026-12-04) | ✅ Internal pages such as sid://version<br>`apps/macos/Sources/App/Browser/SidPages.swift:17@ff2938f8` | Chrome, Edge, Firefox, Brave, Aside |
| [Spell check with custom dictionary](features/13-accessibility-and-language.md#a11y-spellcheck) | 🟡 Chromium spellcheck + languages and user words. Because it uses its own right-click menu, there are no correction suggestion items | ✅ Settings > Languages spellcheck on/off, manage the list of words learned by the Mac<br>`apps/views/ui/shell/settings/languages.js:132` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Respects or offers reduced motion](features/13-accessibility-and-language.md#a11y-reduced_motion) | 🟡 Settings pages and the agent cursor honor prefers-reduced-motion; 'Still' selectable on the start screen. Native UI does not honor it | 🟡 Start page and Sid mode honor macOS Reduce Motion. Native chrome in general unverified<br>`apps/macos/Sources/App/Web/SidModeHost.swift:21@ff2938f8`, `apps/views/ui/shell/start.html:336` | Chrome, Edge, Safari, Firefox, Brave |
| [Dock / taskbar menu and shortcuts](features/14-system-integration.md#sys-dock) | 🟡 Dock menu with New Window and New Private Window for the last-used profile, on macOS. No Windows taskbar menu or jump list yet | ✅ Dock menu (new window, private window etc.)<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:496@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |
| [Uses OS keychain / Touch ID / Windows Hello](features/14-system-integration.md#sys-keychain) | 🟡 Per-profile encryption key and proxy password in the OS credential store; Touch ID or the Mac password before a saved card is filled. Windows Hello is not used | 🟡 Password, card and Vault secrets in Keychain, Touch ID before viewing. Cookie encryption uses mock keychain<br>`apps/macos/Sources/App/Profiles/OwnerCheck.swift:12@ff2938f8` | Chrome, Edge, Safari, Brave, Aside |
| [OS share sheet / share page](features/14-system-integration.md#sys-share) | 🟡 File > Share Page… opens the macOS share sheet for the active web page; other pages are refused. No Windows share UI yet | — No macOS share sheet integration (substituted by link copy and QR) | Edge, Safari, Firefox, Brave |
| [Managed / enterprise policies](features/14-system-integration.md#sys-policies) | 🟡 Reads a policy an administrator deploys (managed preferences plist on macOS, JSON on Windows and Linux). Four settings: private windows, screen-capture hiding, keep running after the last window closes, and secure DNS | — No code handling enterprise policy (Managed Preferences) | Chrome, Edge, Safari, Firefox, Brave |
| [Keeps running after the last window closes / background apps](features/14-system-integration.md#sys-background) | 🟡 A macOS setting (on by default) keeps the app running after the window is closed | ✅ Settings > System: keeps running in the background after the window is closed. Windowless background mode for CLI<br>`apps/macos/Sources/App/App/SidBrowserApp.swift:474@ff2938f8` | Chrome, Edge, Safari, Firefox, Brave, Aside |

## Available in sid-browser, missing or partial in Sid: 14

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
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

## Other differentiators (at least 2 competitors support it): 16

| Feature | Sid today | sid-browser reference | Supported by |
|---|---|---|---|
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
| [Voice input or voice conversation](features/10-ai-and-agents.md#ai-voice) | — No voice input; the Full Agent microphone shows only in the demo | — No voice input or conversation (only macOS dictation as ordinary input) | Chrome, Edge, Aside |
| [Live captions for audio/video](features/13-accessibility-and-language.md#a11y-live_caption) | — Only a link to the system caption settings | 🟡 No captions of its own. Opens macOS Live Captions settings<br>`apps/views/ui/shell/settings/accessibility.js:31` | Chrome, Safari |
| [Highlight focused object](features/13-accessibility-and-language.md#a11y-focus) | — No focus highlight option | — No focus highlight setting<br>`apps/views/ui/shell/settings/accessibility.js` | Chrome, Edge, Safari |
| [Automatic image descriptions / alt text](features/13-accessibility-and-language.md#a11y-image_desc) | —  | — No image description generation (asking the agent is possible) | Chrome, Edge |
