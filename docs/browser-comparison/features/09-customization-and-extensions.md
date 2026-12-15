# Customization and extensions

[← Guide](../README.md)

13 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Install Chrome Web Store extensions](#cust-cws) | 🟡 | ✅ | ✅ | ✅ | — | — | ✅ | ✅ |
| [Own add-on store (Firefox AMO, Safari App Store extensions, Edge Add-ons)](#cust-own_addons) | — | — | ✅ | ✅ | ✅ | ✅ | — | ❔ |
| [Manage / enable / remove extensions](#cust-ext_manage) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Pin extension buttons to the toolbar](#cust-ext_pin) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Installable or custom themes](#cust-themes) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ❔ |
| [Light and dark appearance](#cust-dark) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Accent color / per-profile color](#cust-accent) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Customize new tab / start page](#cust-ntp) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| [Choose which toolbar buttons appear](#cust-toolbar) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Remap keyboard shortcuts](#cust-shortcuts) | ✅ | 🟡 | 🟡 | ❔ | 🟡 | ✅ | ✅ | ✅ |
| [Side panel for tools / web apps / bookmarks](#cust-side_panel) | ✅ | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ | 🟡 |
| [Default fonts and font size](#cust-fonts) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Mouse gestures (beyond swipe back/forward)](#cust-gestures) | 🟡 | — | 🧩 | 🟡 | 🟡 | 🧩 | — | ❔ |
| **Score** | **77** | **77** | **92** | **85** | **65** | **88** | **85** | **69** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="cust-cws"></a>

### Install Chrome Web Store extensions

`cust.cws`

- **Sid** 🟡 Partial: Built, not run: in a Chrome-style tab (the default on macOS and Windows) the Web Store installs as in Chrome, with Chrome's own install prompt; Sid rewords the Store's button to "Add to Sid" ("Sid에 추가" in Korean) with a script that also reads inside shadow roots, and gives the original words back to an agent; not in private windows. Whether the install prompt and the "installed" bubble show without Chrome's toolbar needs a run, and there is no Sid-side CRX installer: a CRX or an unpacked folder goes in through `chrome://extensions`. Linux has no Chrome style (2026-12-06) ([`crates/engine-cef/src/extensions/store.rs`](../../../crates/engine-cef/src/extensions/store.rs), [`crates/engine-cef/src/extensions/store_words.js`](../../../crates/engine-cef/src/extensions/store_words.js), [`docs/chrome-runtime.md`](../../chrome-runtime.md), [`progress/chrome-runtime.md`](../progress/chrome-runtime.md))
- **sid-browser** ✅ Yes: The web store button changes to "Add to Sid" for installation. Extension popups, toolbar and side panel require the own engine (`apps/macos/Sources/App/Browser/BrowserModel.swift:468@ff2938f8`, `engine/README.md:43`)
- **Chrome** ✅ Yes: Chrome Web Store supported by default (Manifest V3, V2 ended) †
- **Edge** ✅ Yes: Install after 'Allow extensions from other stores'. MV2 being gradually disabled from 2026-08 (target year end, enterprise early 2027) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/08/07/moving-the-microsoft-edge-extensions-ecosystem-forward-with-manifest-version-3/>))
- **Safari** — No: Cannot install from the Chrome Web Store. Developers convert WebExtensions and distribute via the App Store †
- **Firefox** — No: Cannot install from the Chrome Web Store (requires distributing a WebExtension for AMO) †
- **Brave** ✅ Yes: Installs from the Chrome Web Store. Some MV2 extensions (uBlock Origin, etc.) have Brave-hosted replacements ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Installs Chrome Web Store extensions (hides the 'switch to Chrome' banner) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-own_addons"></a>

### Own add-on store (Firefox AMO, Safari App Store extensions, Edge Add-ons)

`cust.own_addons`

- **Sid** — No: No add-on store of its own. Not required: owner decision, 2026-12-06
- **sid-browser** — No: No extension ecosystem of its own (agent skills and plugins are separate)
- **Chrome** ✅ Yes: Its own store is the Chrome Web Store †
- **Edge** ✅ Yes: Microsoft Edge Add-ons store †
- **Safari** ✅ Yes: Safari Extensions on the App Store (Apple review, signing, automatic updates) ([support.apple.com](<https://support.apple.com/en-us/102343>))
- **Firefox** ✅ Yes: Extensions and themes from addons.mozilla.org (AMO) †
- **Brave** — No: No own store (uses CWS) †
- **Aside** ❔ Unknown: No mention of an own extension store (Skills and Plugins instead) †

<a id="cust-ext_manage"></a>

### Manage / enable / remove extensions

`cust.ext_manage`

- **Sid** 🟡 Partial: Built, not run: Settings > Extensions lists every extension of the profile (name in its own language, version, description, on or off, pinned, allowed in private windows, unpacked, what it may do in plain words and which sites it reads) with Details and Pin buttons; Manage, Details and Shortcuts open Chromium's own `chrome://extensions` in a tab, which has every control (switch, remove, errors, Developer mode, Load unpacked, site access, shortcuts). With the Chrome runtime switched off, and always on Linux, pages are as before and Settings says extensions are not running (2026-12-06) ([`crates/engine-cef/src/extensions/records.rs`](../../../crates/engine-cef/src/extensions/records.rs), [`crates/desktop/src/chrome/popup/toolbar/extensions.rs:8`](../../../crates/desktop/src/chrome/popup/toolbar/extensions.rs#L8), [`progress/chrome-runtime.md`](../progress/chrome-runtime.md))
- **sid-browser** ✅ Yes: sid://extensions (Chromium extension management page) (`apps/macos/Sources/App/Browser/SidPages.swift:54@ff2938f8`)
- **Chrome** ✅ Yes: chrome://extensions: enable/disable, remove, site access (on click/specific/all) †
- **Edge** ✅ Yes: edge://extensions. For business use, extension risk scores and allow/block ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>))
- **Safari** ✅ Yes: Settings > Extensions: on/off, Edit Websites, Allow in Private Browsing ([support.apple.com](<https://support.apple.com/en-us/102343>))
- **Firefox** ✅ Yes: Manage in about:addons. From 153, extension local file access is a separate permission ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Brave** ✅ Yes: brave://extensions †
- **Aside** ✅ Yes: Toolbar Extensions menu (pin, submenus) and extension management ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-ext_pin"></a>

### Pin extension buttons to the toolbar

`cust.ext_pin`

- **Sid** 🟡 Partial: Built, not run: Sid's toolbar draws a button for each pinned extension (its own icon, its name as a hint, in the order pinned) left of the extensions menu, which lists every extension with a pin toggle; pins are Chromium's own list. A press opens the extension's popup page in a small Chrome-style window under the button, which sizes to its page and closes with Escape, a click elsewhere or the page closing itself. With Sid's own CEF build the buttons also read the engine's action snapshot (badge text and colour, title and tooltip, a per-tab icon, refreshed when a change counter moves), a press on the button of an extension without a popup runs `chrome.action.onClicked` and grants `activeTab` through the engine API: badge, title, icon and onClicked are built, not run, and only with Sid's own CEF build (`docs/engine-patches.md`); on stock CEF the button is as before. The `chrome.contextMenus` items of extensions are also kept in the page's context menu and run by Chromium (built, not run; this needs no engine patch, so it works on stock CEF in Chrome style: [progress/Z.md](../progress/Z.md)). Not built: extension side panels, the "extension added" bubble and the button's own context menu. The popup is a window of its own, so `chrome.tabs.query({currentWindow: true})` finds the popup itself until Sid calls the engine's popup-attach hook, which exists in the patches and is not called yet (2026-12-06) ([`crates/desktop/src/window/extensions/`](../../../crates/desktop/src/window/extensions/), [`crates/desktop/src/toolbar/trailing.rs`](../../../crates/desktop/src/toolbar/trailing.rs), [`crates/engine-cef/src/sid_engine.rs`](../../../crates/engine-cef/src/sid_engine.rs), [`docs/engine-patches.md`](../../engine-patches.md), [`progress/chrome-runtime.md`](../progress/chrome-runtime.md), [`progress/engine-patches.md`](../progress/engine-patches.md))
- **sid-browser** ✅ Yes: Pin to toolbar from the puzzle button menu, unpin by right-click (`apps/macos/Sources/App/Plugins/ExtensionButtons.swift:8@ff2938f8`)
- **Chrome** ✅ Yes: Pin from the puzzle menu, drag to reorder †
- **Edge** ✅ Yes: Pin extensions to the toolbar †
- **Safari** ✅ Yes: Extension buttons appear in the toolbar; place or remove them with Customize Toolbar †
- **Firefox** ✅ Yes: Pin to Toolbar from the extensions button †
- **Brave** ✅ Yes: Pin from the puzzle menu †
- **Aside** ✅ Yes: Pin from the extensions menu; the Extensions button itself can also be removed ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-themes"></a>

### Installable or custom themes

`cust.themes`

- **Sid** ✅ Yes: 9 presets (Sid, Sunset, Midnight etc.) + custom color pad. No installable themes ([`crates/desktop/src/pages/settings/theme.rs:5`](../../../crates/desktop/src/pages/settings/theme.rs#L5))
- **sid-browser** ✅ Yes: Settings > Appearance theme presets and color mixing (`apps/views/ui/shell/settings/appearance.js:148`)
- **Chrome** ✅ Yes: Web Store themes + colors and backgrounds in 'Customize Chrome' †
- **Edge** ✅ Yes: Themes in Settings > Appearance, Web Store themes †
- **Safari** — No: No theme installation. Only Start Page background, 'show color in tab bar' and the like ([support.apple.com](<https://support.apple.com/guide/safari/ibrw1045/mac>))
- **Firefox** ✅ Yes: AMO themes; from 161 Classic themes (Proton, OLED, solid colors) ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: CWS themes + Brave color themes †
- **Aside** ❔ Unknown: No mention of installable themes. Centered on page color extraction and profile colors †

<a id="cust-dark"></a>

### Light and dark appearance

`cust.dark`

- **Sid** ✅ Yes: System/Light/Dark ([`crates/desktop/src/pages/settings/theme.rs`](../../../crates/desktop/src/pages/settings/theme.rs))
- **sid-browser** ✅ Yes: Light/Dark/follow system (`apps/views/ui/shell/settings/appearance.js:145`)
- **Chrome** ✅ Yes: Follow system settings, light, dark †
- **Edge** ✅ Yes: System, light, dark †
- **Safari** ✅ Yes: Follows macOS appearance (light/dark/auto) †
- **Firefox** ✅ Yes: 157 new light/dark themes; page dialogs and pickers also follow the color scheme ([firefox.com](<https://www.firefox.com/en-US/firefox/157.0/releasenotes/>))
- **Brave** ✅ Yes: Light/dark + Ultra dark theme (1.88) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Light/dark supported, Liquid Glass on macOS 26+ ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-accent"></a>

### Accent color / per-profile color

`cust.accent`

- **Sid** ✅ Yes: 1–3 theme tint colors, 6 profile colors ([`crates/browser-core/src/preferences/theme.rs`](../../../crates/browser-core/src/preferences/theme.rs))
- **sid-browser** ✅ Yes: Blend by adding and removing colors in the theme (`apps/views/ui/shell/settings/appearance.js:141`)
- **Chrome** ✅ Yes: Assign a color theme per profile †
- **Edge** ✅ Yes: Choose a theme color, different per profile †
- **Safari** 🟡 Partial: Follows macOS accent color; each profile has its name, color and icon †
- **Firefox** ✅ Yes: 157 new theme picker and color themes; several solid color themes in 161 Classic themes ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Set profile and theme colors †
- **Aside** ✅ Yes: Set a profile color, applied to the expanded sidebar panel ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-ntp"></a>

### Customize new tab / start page

`cust.ntp`

- **Sid** ✅ Yes: Start page: greeting, time, shortcuts (1/2 rows), 4 colors, 3 motion levels. Default shortcuts cannot be deleted individually ([`crates/desktop/src/viewport/start_page/customize.rs:15`](../../../crates/desktop/src/viewport/start_page/customize.rs#L15))
- **sid-browser** ✅ Yes: Start page: clock, greeting, shortcuts, themes (Solar/Lunar/Aurora/Nebula etc.), motion, new tab behavior (`apps/views/ui/shell/settings/tabs.js:34`, `apps/views/ui/shell/settings/tabs.js:42`)
- **Chrome** ✅ Yes: New tab background, shortcuts, and card settings; + menu in the AI Mode search box ([blog.google](<https://blog.google/products-and-platforms/products/search/ai-mode-chrome/>))
- **Edge** ✅ Yes: Copilot new tab (search and chat in one box, suggested actions, upgraded in 157), layout settings ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Choose Start Page sections, order and background image, synced across devices ([support.apple.com](<https://support.apple.com/guide/safari/customize-your-start-page-ibrw01514823/27.0/mac/27>))
- **Firefox** ✅ Yes: New tab wallpapers, 'Your images' storage (158), section selection ([firefox.com](<https://www.firefox.com/en-US/firefox/158.0/releasenotes/>))
- **Brave** ✅ Yes: New tab Customize modal: background, shortcuts/frequently visited, widgets ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** 🟡 Partial: Search/Ask default on the new tab, chat and routine cards. No mention of background or widget customization ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="cust-toolbar"></a>

### Choose which toolbar buttons appear

`cust.toolbar`

- **Sid** ✅ Yes: Settings > Appearance > Customize your toolbar: Home, Downloads, Forward, Bookmarks, History, Reading list, Share, Extensions, Ad and tracker blocking and the Agent button, each on or off (2026-12-04, compiled, not run) ([`crates/desktop/src/toolbar/trailing.rs`](../../../crates/desktop/src/toolbar/trailing.rs), [`crates/desktop/src/pages/settings/appearance.rs`](../../../crates/desktop/src/pages/settings/appearance.rs))
- **sid-browser** 🟡 Partial: Only about showing home and download buttons and pinning extensions. No free arrangement (`apps/views/ui/shell/settings/appearance.js:157`)
- **Chrome** ✅ Yes: Add and remove buttons in 'Customize Chrome > Toolbar' †
- **Edge** ✅ Yes: Choose which toolbar buttons (such as split screen) to show in Settings > Appearance ([explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/split-screen>))
- **Safari** ✅ Yes: Add, remove and rearrange buttons with View > Customize Toolbar ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Arrange buttons with Customize toolbar; Compact mode returns in 157 ([firefox.com](<https://www.firefox.com/en-US/blog/new-firefox-design-is-here/>))
- **Brave** ✅ Yes: Choose in Customize your toolbar whether to show Share, Install, vertical tab buttons, etc. ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Chromium-style toolbar editing via customization; manage Vault, Extensions and Downloads buttons ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="cust-shortcuts"></a>

### Remap keyboard shortcuts

`cust.shortcuts`

- **Sid** ✅ Yes: Settings > Accessibility > Keyboard shortcuts: new keys for 17 browser commands (new tab and window, close and reopen, find, history, bookmarks, settings, the Sid panel, print…), kept in `shortcuts.json`; the default keys of a changed command stop working, in Sid's windows and inside pages. Takes effect at the next launch (2026-12-04, compiled, not run) ([`crates/desktop/src/shortcuts.rs`](../../../crates/desktop/src/shortcuts.rs), [`crates/browser-core/src/key_chord.rs`](../../../crates/browser-core/src/key_chord.rs))
- **sid-browser** 🟡 Partial: Only extension shortcuts and Lasso and Mini Popup hotkeys can be changed. Browser commands cannot be remapped (`apps/views/ui/shell/settings/system.js:48`)
- **Chrome** 🟡 Partial: Browser shortcuts cannot be remapped. Only extension shortcuts (chrome://extensions/shortcuts) and Gemini shortcuts ([support.google.com](<https://support.google.com/chrome/answer/16988996>))
- **Edge** ❔ Unknown: No UI for remapping browser shortcuts confirmed (DevTools shortcuts can be changed; some can be disabled by policy) †
- **Safari** 🟡 Partial: No in-app editor. Remap menu commands in System Settings > Keyboard > App Shortcuts ([eclecticlight.co](<https://eclecticlight.co/2025/07/01/how-to-stop-safari-quitting-unintentionally/>))
- **Firefox** ✅ Yes: Remap in about:keyboard. 161: menu shortcuts in macOS System Settings take precedence ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Remap shortcuts in brave://settings (Block Elements, side panel, etc. added) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Remap browser and Mini Popup shortcuts, macOS Hyper key combinations ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="cust-side_panel"></a>

### Side panel for tools / web apps / bookmarks

`cust.side_panel`

- **Sid** ✅ Yes: The side panel (left or right) shows Sid's chat, or in its place Bookmarks (with their folders), the Reading List or recent History, chosen from a row under its header; a page opens in the current tab. No web apps in the panel (2026-12-04, compiled, not run) ([`crates/desktop/src/sidebar/tools.rs`](../../../crates/desktop/src/sidebar/tools.rs))
- **sid-browser** ✅ Yes: Agent sidebar (⌘K) and extension side panel, left/right position selectable (`apps/views/ui/shell/settings/appearance.js:194`, `engine/README.md:58`)
- **Chrome** ✅ Yes: Side panel: bookmarks, reading list, reading mode, Gemini, extensions; left/right position selectable †
- **Edge** 🟡 Partial: Sidebar app list being retired (new apps cannot be added). The Copilot side panel remains ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/streamline-access-to-your-favorite-sites-and-apps-with-sidebar-in-microsoft-edge>))
- **Safari** 🟡 Partial: Sidebar is for Tab Groups, bookmarks and Reading List. No web app or tool panel †
- **Firefox** ✅ Yes: Sidebar: bookmarks, history, tabs from other devices, AI chatbot, extensions, passwords (159) ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Sidebar: Leo, bookmarks, reading list, News, web panels, Compact mode ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** 🟡 Partial: Centered on the Ask Aside panel, side chat and pinned summary. No mention of a general-purpose web app panel ([docs.aside.com](<https://docs.aside.com/help/side-panel.md>))

<a id="cust-fonts"></a>

### Default fonts and font size

`cust.fonts`

- **Sid** ✅ Yes: Font size, minimum size, default zoom, 4 fonts ([`crates/desktop/src/pages/settings/display.rs:3`](../../../crates/desktop/src/pages/settings/display.rs#L3))
- **sid-browser** ✅ Yes: Font size, minimum size, page zoom, standard/serif/sans-serif/monospace fonts (`apps/views/ui/shell/settings/appearance.js:216`)
- **Chrome** ✅ Yes: Settings > Appearance > customize font size and typefaces †
- **Edge** ✅ Yes: Font and font size settings †
- **Safari** 🟡 Partial: Default zoom and minimum font size settings. No default font selection †
- **Firefox** ✅ Yes: Fonts in Settings: default font, size, per-language settings †
- **Brave** ✅ Yes: Font and size settings †
- **Aside** ✅ Yes: Presumed inherited from Chromium font and size settings †

<a id="cust-gestures"></a>

### Mouse gestures (beyond swipe back/forward)

`cust.gestures`

- **Sid** 🟡 Partial: Built, not run: Settings > Mouse Gestures (off by default) turns on right-button gestures: hold the right button and drag left, right, up or down, or two strokes (16 gestures), each set to back, forward, new tab, close tab, reload, reopen tab, previous or next tab, scroll to top or bottom, or nothing, with a trail drawn in the page. It is done by the page bridge and the window, not by a native event monitor, so while gestures are on a page menu appears when the button is released, not pressed (a page that says nothing of its button gets its menu 0.35 seconds late), and pages the bridge does not reach (internal pages, iframes) have no gestures (20 tests, 2026-12-06). Since 2026-12-11, on by default and apart from that switch: hold a link to preview it beside the page (1.29.0), and a trackpad pinch on a page that is not zoomed opens a tab overview (1.31.0), both built, not run ([`crates/browser-core/src/gestures.rs`](../../../crates/browser-core/src/gestures.rs), [`crates/desktop/src/window/gestures.rs`](../../../crates/desktop/src/window/gestures.rs), [`progress/G2.md`](../progress/G2.md))
- **sid-browser** — No: Only trackpad swipe between pages. No mouse gestures (Lasso circle drawing is for AI selection)
- **Chrome** 🧩 Extension: No mouse gestures (extension). Only trackpad swipe back/forward †
- **Edge** 🟡 Partial: Built-in mouse gestures (Settings > Appearance, right-button drag). Windows-focused; availability on macOS unconfirmed †
- **Safari** 🟡 Partial: Trackpad back/forward and pinch for Tab Overview; pull to refresh from 27. No mouse gestures ([9to5mac.com](<https://9to5mac.com/2026/06/09/heres-everything-new-coming-to-safari-on-macos-27-golden-gate/>))
- **Firefox** 🧩 Extension: Trackpad swipe and pinch only. Mouse gestures via extensions †
- **Brave** — No: No mouse gestures (extension required) †
- **Aside** ❔ Unknown: Has trackpad profile swiping, but no mention of mouse gestures †
