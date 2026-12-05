# Address bar and search

[← Guide](../README.md)

16 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

Sid's column reflects the address bar work of 2026-12-04. It was judged from source and compiled, not run.

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [One box for URL and search](#addr-omnibox) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Live suggestions from the search engine](#addr-search_suggest) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Suggestions from history, bookmarks, open tabs](#addr-local_suggest) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| ['Switch to tab' from a suggestion](#addr-switch_tab) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Typed prefix completes inline](#addr-inline_complete) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Calculator / unit conversion answers in the box](#addr-instant_answer) | ✅ | 🟡 | ✅ | ✅ | ❔ | ✅ | ✅ | ❔ |
| [Custom engines and keyword site search](#addr-custom_engine) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [@tabs/@bookmarks/@history style scopes](#addr-scopes) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | 🟡 |
| [Run browser actions from the bar / command palette](#addr-actions) | ✅ | ✅ | 🟡 | 🟡 | — | ✅ | 🟡 | 🟡 |
| [Choose the default search engine](#addr-default_engine) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Different default engine in private windows](#addr-private_engine) | ✅ | — | — | — | ✅ | ✅ | ✅ | ❔ |
| [Lock/tune icon panel: permissions, cookies, certificate](#addr-site_info) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Generate a QR code for the page](#addr-qr) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ❔ |
| [Copy a link with tracking parameters stripped](#addr-clean_link) | ✅ | — | 🧩 | 🧩 | 🟡 | ✅ | ✅ | ❔ |
| [Paste and Go / Paste and Search](#addr-paste_go) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Ask AI directly from the address bar](#addr-ai_entry) | ✅ | ✅ | ✅ | ✅ | ❔ | 🟡 | ✅ | ✅ |
| **Score** | **100** | **84** | **88** | **88** | **63** | **97** | **97** | **69** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="addr-omnibox"></a>

### One box for URL and search

`addr.omnibox`

- **Sid** ✅ Yes: Addresses and search terms in one field. Handles only http/https/sid (no file:// support) ([`crates/browser-core/src/omnibox.rs:42`](../../../crates/browser-core/src/omnibox.rs#L42))
- **sid-browser** ✅ Yes: Address bar shows URL, search, calculation, tabs, bookmarks, history, commands and agent in one list (`crates/core/src/suggest_rank.rs:365`)
- **Chrome** ✅ Yes: Omnibox combining address and search †
- **Edge** ✅ Yes: Unified address and search bar †
- **Safari** ✅ Yes: A single Smart Search field for addresses and search †
- **Firefox** ✅ Yes: Unified address bar (a separate search bar can also be added) †
- **Brave** ✅ Yes: Unified address and search bar †
- **Aside** ✅ Yes: The new tab input box doubles as Search/Ask AI mode, and Aside is integrated into the address bar ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="addr-search_suggest"></a>

### Live suggestions from the search engine

`addr.search_suggest`

- **Sid** ✅ Yes: Must be enabled in settings (off by default), as in sid-browser. Google/DuckDuckGo/Bing suggestions (250ms). Kagi, private windows and proxy profiles are excluded on purpose ([`crates/desktop/src/window/suggestions.rs:34`](../../../crates/desktop/src/window/suggestions.rs#L34))
- **sid-browser** ✅ Yes: Must be enabled in settings (off by default). Not requested in private, proxy or identity-value profiles, or with a user search engine (`crates/core/src/settings/keys_browser.rs:80`, `apps/macos/Sources/App/Browser/AddressTyping.swift:146@ff2938f8`)
- **Chrome** ✅ Yes: Real-time search engine suggestions (including images and descriptions), can be turned off in settings †
- **Edge** ✅ Yes: Search engine suggestions (Bing by default), turn off in settings †
- **Safari** ✅ Yes: Settings > Search > Include search engine suggestions ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ✅ Yes: Search suggestions in Settings > Search †
- **Brave** ✅ Yes: Search suggestions toggled in settings (privacy consideration) †
- **Aside** ✅ Yes: Presumed inherited from Chromium omnibox search suggestions †

<a id="addr-local_suggest"></a>

### Suggestions from history, bookmarks, open tabs

`addr.local_suggest`

- **Sid** ✅ Yes: Open tabs, bookmarks and history are suggested in every window; private windows use the history copied into them (`crates/desktop/src/window/suggestions.rs`)
- **sid-browser** ✅ Yes: Open tab, bookmark and history suggestions (ranking is shared Rust) (`crates/core/src/suggest_rank.rs:333`)
- **Chrome** ✅ Yes: Suggestions from history, bookmarks, open tabs, and tabs on other devices †
- **Edge** ✅ Yes: History, favorites, and tab suggestions + clipboard suggestions for copied text and links (151) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Suggests history, bookmarks, Safari Suggestions and Quick Website Search together ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ✅ Yes: History, bookmarks, open tabs + Firefox Suggest (expanded to 16 European countries in 157) ([firefox.com](<https://www.firefox.com/en-US/firefox/157.0/releasenotes/>))
- **Brave** ✅ Yes: History, bookmark and open tab suggestions, each can be turned on/off †
- **Aside** ✅ Yes: History suggestions (individually deletable), search bookmarks and extensions in the command palette ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="addr-switch_tab"></a>

### 'Switch to tab' from a suggestion

`addr.switch_tab`

- **Sid** ✅ Yes: Open tabs appear as 'Switch to tab' rows in the suggestion list and activate the tab (`crates/desktop/src/window/suggestions.rs`)
- **sid-browser** ✅ Yes: Switch to tab row in suggestions (`crates/core/src/suggest_rank.rs:333`)
- **Chrome** ✅ Yes: 'Switch to this tab' button on suggestion items †
- **Edge** ✅ Yes: Switch to an open tab from suggestions †
- **Safari** ✅ Yes: Switch to Tab in the suggestion list †
- **Firefox** ✅ Yes: Switch to Tab in suggestions †
- **Brave** ✅ Yes: 'Switch to this tab' suggestion †
- **Aside** ✅ Yes: Presumed inherited from Chromium's 'switch to tab' suggestion. Can also move there via Tab search †

<a id="addr-inline_complete"></a>

### Typed prefix completes inline

`addr.inline_complete`

- **Sid** ✅ Yes: Typed text completes inline with the rest of a bookmarked or visited address, selected so typing or Right accepts it (`crates/desktop/src/address_bar.rs`, `crates/desktop/src/window/suggestions.rs`)
- **sid-browser** ✅ Yes: Inline address autocomplete (open with Enter), delete history suggestion with ⇧fn⌫ (`apps/macos/Sources/App/Browser/Suggestions.swift:58@ff2938f8`, `apps/macos/Sources/App/App/WindowChrome.swift:833@ff2938f8`)
- **Chrome** ✅ Yes: Inline completion of visited URLs, unwanted suggestions can be removed from the list †
- **Edge** ✅ Yes: URL inline completion †
- **Safari** ✅ Yes: Inline completion of frequently visited addresses while typing, Top Hit shown †
- **Firefox** ✅ Yes: Inline autocomplete of visited addresses †
- **Brave** ✅ Yes: Inline autocomplete †
- **Aside** ✅ Yes: Presumed inherited from Chromium omnibox inline autocomplete †

<a id="addr-instant_answer"></a>

### Calculator / unit conversion answers in the box

`addr.instant_answer`

- **Sid** ✅ Yes: Arithmetic (`+ - * / ^ %`, parentheses, `sqrt`, `pi`) and unit conversion (length, mass, volume, data, time, temperature) answers; Enter copies the answer. No currency conversion (`crates/browser-core/src/calc.rs`)
- **sid-browser** 🟡 Partial: Instant answers only for arithmetic and powers (copy with Enter). No unit or currency conversion (`crates/core/src/suggest.rs:153`)
- **Chrome** ✅ Yes: Answers for calculations, currency, units, and weather shown instantly in the suggestion list †
- **Edge** ✅ Yes: Instant search answers such as calculations and conversions †
- **Safari** ❔ Unknown: No evidence found of instant calculation or unit answers in the address bar. Spotlight (⌘Space) supports calculation, currency and units ([support.apple.com](<https://support.apple.com/guide/mac-help/mchldd6ba066>))
- **Firefox** ✅ Yes: Calculation in the address bar (137+), unit and time zone conversion (141+) ([support.mozilla.org](<https://support.mozilla.org/kb/solve-math-calculations-directly-your-firefox-addr>))
- **Brave** ✅ Yes: Calculation results shown in the address bar dropdown since 1.95 ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: No mention of instant calculation or unit conversion answers in the address bar †

<a id="addr-custom_engine"></a>

### Custom engines and keyword site search

`addr.custom_engine`

- **Sid** ✅ Yes: Add %s site searches in Settings > Search, keyword+Tab, OpenSearch auto-discovery (proxy profiles excluded) ([`crates/desktop/src/window/site_search.rs:13`](../../../crates/desktop/src/window/site_search.rs#L13))
- **sid-browser** ✅ Yes: Site search keyword+Tab. OpenSearch discoveries are added as inactive shortcuts (`crates/core/src/site_search.rs:128`)
- **Chrome** ✅ Yes: Settings > Search engine > Site search: shortcut keyword+Tab/Space †
- **Edge** ✅ Yes: Add search engines in settings, keyword+Tab site search †
- **Safari** 🟡 Partial: Search engine can only be chosen from a list. Quick Website Search does site search with 'site name query' ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ✅ Yes: Add search engines and assign keywords in settings (from 157, Amazon must be added manually) ([firefox.com](<https://www.firefox.com/en-US/firefox/157.0/releasenotes/>))
- **Brave** ✅ Yes: Manage search engines and site search keywords (brave://settings/searchEngines) †
- **Aside** ✅ Yes: Presumed inherited from Chromium search engine and site search settings (Kagi added to the list) † ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="addr-scopes"></a>

### @tabs/@bookmarks/@history style scopes

`addr.scopes`

- **Sid** ✅ Yes: Typing @tabs, @bookmarks or @history lists only that kind, filtered live by the text after it; Enter on the bare keyword opens the full list page (`crates/desktop/src/window/suggestions.rs`)
- **sid-browser** ✅ Yes: @tabs @bookmarks @history scoped search (`apps/macos/Sources/App/Browser/AddressTyping.swift:4@ff2938f8`, `crates/core/src/pages/search.rs:97`)
- **Chrome** ✅ Yes: Type @tabs, @bookmarks, @history, or @gemini, then press Tab to set the scope ([support.google.com](<https://support.google.com/chrome/answer/14886647>))
- **Edge** ✅ Yes: Scoped search with @tabs, @favorites, @history, and others †
- **Safari** — No: No scoping syntax such as @tabs †
- **Firefox** ✅ Yes: Search modes such as % tabs, ^ history, * bookmarks, @google †
- **Brave** ✅ Yes: @tabs, @bookmarks and @history scopes and the 'ask' keyword (1.86) † ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** 🟡 Partial: Attach tabs and context with @ in Ask AI and Mini Popup input. @bookmarks-style scopes not confirmed ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="addr-actions"></a>

### Run browser actions from the bar / command palette

`addr.actions`

- **Sid** ✅ Yes: Browser commands matched by name in the suggestion list, such as New Window, Zoom In, Find in Page and Settings (`crates/desktop/src/window/address_actions.rs`)
- **sid-browser** ✅ Yes: Run browser commands from the address bar or ⌘K-style command bar (`crates/core/src/suggest_rank/commands.rs:6`)
- **Chrome** 🟡 Partial: Typing phrases such as 'delete browsing history' shows an action chip (Chrome Actions). No general-purpose command palette †
- **Edge** 🟡 Partial: Some settings and action shortcuts in address bar suggestions. No general-purpose command palette †
- **Safari** — No: No command palette. Suggestions are limited to Switch to Tab and site search †
- **Firefox** ✅ Yes: Quick Actions: mute, translate, Manage AI, Pick a color, Firefox Labs etc. ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **Brave** 🟡 Partial: Brave Commander (quick commands) is behind a flag †
- **Aside** 🟡 Partial: Command palette (bookmark and extension search, Tab completion) and Aside action shortcuts. Command scope not disclosed ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="addr-default_engine"></a>

### Choose the default search engine

`addr.default_engine`

- **Sid** ✅ Yes: Google (default)/DuckDuckGo/Bing/Kagi/custom ([`crates/browser-core/src/profile.rs:301`](../../../crates/browser-core/src/profile.rs#L301))
- **sid-browser** ✅ Yes: Choose among Google, DuckDuckGo, Bing, Kagi and user site searches (`crates/core/src/suggest.rs`, `apps/views/ui/shell/settings/search.js:46`)
- **Chrome** ✅ Yes: Change in Settings > Search engine (some regions get a choice screen) †
- **Edge** ✅ Yes: Settings > Search > change the address bar search engine (Bing by default) †
- **Safari** ✅ Yes: Settings > Search > Search engine ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ✅ Yes: Change the default engine in Settings > Search †
- **Brave** ✅ Yes: Choose the default search engine (Brave Search, etc.) †
- **Aside** ✅ Yes: Choose a search engine in Settings (including Kagi) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="addr-private_engine"></a>

### Different default engine in private windows

`addr.private_engine`

- **Sid** ✅ Yes: Settings > Search > 'Search engine in private windows', which follows the address bar's engine by default (`crates/browser-core/src/profile.rs`, `crates/desktop/src/pages/settings/search.rs`)
- **sid-browser** — No: No private-only search engine setting
- **Chrome** — No: No setting for an Incognito-only default search engine †
- **Edge** — No: No InPrivate-only search engine †
- **Safari** ✅ Yes: Private Browsing search engine can be set separately ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ✅ Yes: Separate search engine for Private windows †
- **Brave** ✅ Yes: A separate search engine can be set for private windows †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="addr-site_info"></a>

### Lock/tune icon panel: permissions, cookies, certificate

`addr.site_info`

- **Sid** ✅ Yes: The site panel shows the connection (protocol, or a warning when images or scripts came without encryption, or Not secure for HTTP), the certificate's subject, issuer and validity dates, Copy Address, Copy Clean Link, Create QR Code, per-site permissions (ask, allow, block) and third-party cookie exceptions (2026-12-04, compiled, not run) ([`crates/desktop/src/chrome/popup/menus.rs`](../../../crates/desktop/src/chrome/popup/menus.rs), [`crates/engine-cef/src/runtime/security.rs`](../../../crates/engine-cef/src/runtime/security.rs))
- **sid-browser** ✅ Yes: Address bar lock → connection, permissions and cookies panel (shared web page) (`apps/views/ui/shell/site-info.js:105`, `apps/macos/Sources/App/Web/SiteInfoPage.swift:7@ff2938f8`)
- **Chrome** ✅ Yes: Icon at the left of the address bar: connection, certificate, cookies, permission toggles, site settings †
- **Edge** ✅ Yes: Site information and permissions panel from the address bar icon (permissions UI redesigned in 156) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Per-site settings in Page Menu (Reader, zoom, camera etc.), certificate check via the padlock †
- **Firefox** ✅ Yes: 149 TrustPanel: unifies security, tracking protection and permissions in one panel ([firefox.com](<https://www.firefox.com/en-US/firefox/149.0/releasenotes/>))
- **Brave** ✅ Yes: Address bar site settings panel + Shields panel †
- **Aside** ✅ Yes: Page Info bubble, subpages and permission bubbles rebuilt with its own design ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="addr-qr"></a>

### Generate a QR code for the page

`addr.qr`

- **Sid** ✅ Yes: Create QR Code from the page menu, the address bar menu and the site panel, encoded with the `qrcode` crate on every OS (`crates/desktop/src/window/context_page/qr.rs`)
- **sid-browser** ✅ Yes: Generate QR code from the page menu (`apps/macos/Sources/App/Browser/UI/PageMenu.swift:252@ff2938f8`)
- **Chrome** ✅ Yes: ⋮ > Cast, save, and share > Create QR code, download the image ([support.google.com](<https://support.google.com/chrome/answer/9979877>))
- **Edge** ✅ Yes: Generate a page QR code from the share menu or address bar †
- **Safari** — No: Built-in QR generation in Safari not confirmed. Use the QR action in Shortcuts or an extension ([ithelp.brown.edu](<https://ithelp.brown.edu/kb/articles/how-to-share-a-webpage-as-a-qr-code>))
- **Firefox** ✅ Yes: 153: Right-click tab > Share > Generate QR Code ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Brave** ✅ Yes: Generate a page QR code from the share menu †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="addr-clean_link"></a>

### Copy a link with tracking parameters stripped

`addr.clean_link`

- **Sid** ✅ Yes: 'Copy Clean Link' in the address bar menu and the site panel removes utm_*, fbclid, gclid and similar parameters; Copy Link is unchanged (`crates/browser-core/src/tracking.rs`)
- **sid-browser** — No: No copy with tracking parameters removed
- **Chrome** 🧩 Extension: No copy with tracking parameters removed (extension required). The 'Copy Link(s)' reported in October is multi-tab copy ([piunikaweb.com](<https://piunikaweb.com/2026/10/15/google-chrome-native-copy-links-feature/>))
- **Edge** 🧩 Extension: No option to copy with tracking parameters removed (extension required) †
- **Safari** 🟡 Partial: No 'copy clean link' command. Advanced tracking protection removes tracking parameters (default in Private; all browsing via settings) ([support.apple.com](<https://support.apple.com/guide/safari/browse-privately-ibrw1069/27.0/mac/27>))
- **Firefox** ✅ Yes: Right-click Copy Clean Link (removes known tracking parameters) †
- **Brave** ✅ Yes: Right-click 'Copy clean link' removes tracking parameters †
- **Aside** ❔ Unknown: Has Copy URL (Cmd/Ctrl+Shift+C), but no mention of removing tracking parameters ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="addr-paste_go"></a>

### Paste and Go / Paste and Search

`addr.paste_go`

- **Sid** ✅ Yes: 'Paste and Go' in the address bar's right-click menu (`crates/desktop/src/chrome/popup/native/page.rs`)
- **sid-browser** ✅ Yes: Address bar right-click Paste and Go / Paste and Search (`apps/macos/Sources/App/App/WindowChrome.swift:641@ff2938f8`)
- **Chrome** ✅ Yes: Right-click address bar > Paste and go/search †
- **Edge** ✅ Yes: Right-click address bar > Paste and go/search †
- **Safari** ✅ Yes: Right-click address bar: Paste and Go / Paste and Search †
- **Firefox** ✅ Yes: Paste and Go. Shown as Paste and Search if the copied text is a search term (160) ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: Right-click Paste and go/search †
- **Aside** ✅ Yes: Presumed inherited from Chromium right-click Paste and go †

<a id="addr-ai_entry"></a>

### Ask AI directly from the address bar

`addr.ai_entry`

- **Sid** ✅ Yes: A typed question goes straight to the agent from 'Ask Sid:' at the end of the suggestions, or from the Ask ⌘K button; with nothing typed the button opens the agent panel (`crates/desktop/src/window/suggestions.rs`)
- **sid-browser** ✅ Yes: Ask directly with Ask the agent at the end of address bar suggestions (`crates/core/src/suggest_rank.rs:353`)
- **Chrome** ✅ Yes: AI Mode icon in the address bar or Tab+Enter; use + to attach tabs and files or ask about the current page. Expanding gradually by region and language ([support.google.com](<https://support.google.com/chrome/answer/16704170>))
- **Edge** ✅ Yes: Copilot suggestion and summary entry points in the address bar (144~145), unified box on the new tab ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ❔ Unknown: An item for asking Siri AI directly from the address bar could not be confirmed (Describe Extension in Page Menu is confirmed) ([support.apple.com](<https://support.apple.com/en-us/102343>))
- **Firefox** 🟡 Partial: Ask in the new tab input of Smart Window (beta). Normal windows go to the chatbot sidebar ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/smart-window>))
- **Brave** ✅ Yes: Type in the address bar and select 'Ask Leo'; 'ask' is Ask Brave Search ([brave.com](<https://brave.com/leo/>))
- **Aside** ✅ Yes: Switch the new tab input box from Search to Ask to give a task instruction directly ([aside.com](<https://aside.com/blog/how-to-use-aside>))
