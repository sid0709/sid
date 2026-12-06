# Browser profiles

[← Guide](README.md)

## Sid

145 of 194 non-platform features supported, score 85.

- **Name:** Sid
- **Vendor:** Personal development project (Sid)
- **Engine:** Chromium 158.0.8127.108 / CEF 158.0.7 (minimal, since 2026-12-06; 156 before) + own Rust and GPUI 0.2.2 UI. CEF native view on macOS and Windows, offscreen rendering on Linux
- **Platforms:** macOS (13.0+) is the main desktop target. Windows and Linux archives are built by `packaging/build.py` and their code type-checks from the Mac (2026-12-06), but neither has been run. iOS/iPadOS (one universal app, rewritten on 2026-12-06: it builds for the iPhone and Simulator SDKs, never run) and Android (never compiled here) are WebView-based apps, and have no AI on mobile
- **License:** `LICENSE` is a temporary proprietary text (chosen by the owner on 2026-12-06, who does not plan to share the source); Cargo metadata still says MIT OR Apache-2.0 with publish=false; `THIRD_PARTY.md` carries the notices of others
- **Price:** Free. AI features incur usage fees on your own OpenRouter or OpenAI API key
- **Version:** workspace 0.1.0, HEAD 3805e531ebb5ea362d9fba5893dfc70d34223102 (committed 2026-12-04 13:49), CEF 156.0.31 / Chromium 156.0.8078.100
- **AI name:** Sid Agent (⌘K Agent Panel · Full Agent)
- **AI price:** No subscription. BYOK (OpenRouter/OpenAI pay-as-you-go), no local models
- **Positioning:** A macOS-first Chromium-based browser with an agent that has a personal data store (Memory Vault) and approval flow, per-profile proxies and built-in ad blocking. The agent and privacy-preserving input are refined, but general browser fundamentals are still shallow.

### Strengths

- Lasso: ask directly about what you see
- Input that does not show secret values to the model
- Question cards that ask back instead of making things up
- Asks only about hard-to-reverse actions; permission is remembered per site
- Request routing + verification of web search drafts on the page
- Memory Vault: a personal data store where the model writes file notes
- Per-task model assignment and automatic escalation
- Page operation that does not disrupt the user
- Full Agent starts in a blank tab
- Information-rich tab hover card
- Memory Saver with clear protection rules
- Per-profile proxy designed not to leak
- Translation that follows dynamic pages, with restore of the original
- Encrypted sync without an account
- Workspaces, shared pinned tabs and split view
- Auto-discovery of keyword site searches
- Address bar with tab, bookmark and history suggestions, inline completion, calculator answers and commands

### Weak points

- Link handling: on macOS a page's popup (sign-in, payment) now becomes a tab right after its opener and keeps `window.opener`; on Windows and Linux it still opens as a new tab with the opener severed (2026-12-04, compiled, not run). ⌘, middle, ⇧⌘ and ⇧ clicks on links are handled as of 2026-12-04, but not run.
- Gaps in everyday basics: hard reload, ⌘1–9, the back/forward list and the menus' ⌘P, ⌥⌘U, ⇧⌘D, ⇧⌘B and ⇧Esc shortcuts work as of 2026-12-04 (compiled, not run). Search suggestions are off by default, and there is no macOS Edit or Window menu.
- Data safety: the session is written as tabs change (at most every 2 seconds), and a page whose renderer ends shows a Reload screen (as of 2026-12-04, not run). Visit history keeps 10,000 pages, and the sample tabs and bookmarks come only with `SID_DEMO=1` (2026-12-04, compiled, not run).
- Downloads, security and distribution: downloads can be paused, resumed, canceled and retried, and programs and plain-HTTP files wait for Keep or Discard (2026-12-04, compiled, not run); a dangerous site warning from two free lists but no Google Safe Browsing, an optional background check that only notes a newer release (off by default), and a signature check on updates that waits for a release key no one has made yet (2026-12-06, compiled, not run); Settings > About installs an update only when asked. The macOS bundle is ad-hoc signed (not notarized) until there is a Developer ID; the signing steps, a build script for a codec-enabled CEF and a drag-out of finished downloads (macOS and Windows) are written, built, not run (2026-12-06), and H.264/AAC plays only in the custom CEF build the owner makes at the end (DRM stays out).
- Passwords and extensions: a save/update bar and strong password generation as of 2026-12-04 (compiled, not run); no TOTP, and no trace of passkey settings. Extensions work in normal tabs, with the Store button saying Add to Sid, a manager in Settings and pinned toolbar buttons, because pages are in Chrome's runtime style on macOS and Windows; this is built, not run (2026-12-06), and badges and `onClicked` need Sid's own CEF build.
- AI constraints: OpenRouter/OpenAI key required (no local models), a Runs panel for up to three runs in background tabs, scheduled tasks, record and replay and dictation (built, not run, 2026-12-06), and Google integration requires the user to supply OAuth client environment variables and is read-only.
- Unfinished UI: wired up or hidden as of 2026-12-04 (compiled, not run): sid:// pages without a panel say so, settings search lists only real features, and the Full Agent's microphone, Today and demo show only in the demo.
- Accessibility and localization: menus, bars, the Settings pages, the agent panel and the start page can be Korean as of 2026-12-04 and 2026-12-06 (compiled, not run), a few prompts and feed messages are English, screen reader support of its own GPUI screens is unverified, and spelling correction suggestions are missing from its own right-click menu.

### Features outside the table

- **Choosing how the agent sees the page:** Choose Hybrid (controls+screen)/DOM (no picture)/Image; warns if the model cannot read pictures. ([`crates/desktop/src/sidebar/composer/menus.rs:126`](../../crates/desktop/src/sidebar/composer/menus.rs#L126))
- **Answer depth and answer language:** Pick the spoken answer model with Auto/Quick/Deep, and set the agent's answer language from the page translation language list. ([`crates/desktop/src/sidebar/agent/options.rs:117`](../../crates/desktop/src/sidebar/agent/options.rs#L117))
- **Panel chat history and conversation summary:** In Agent Panel, new conversation and restore previous conversations (up to 20 in memory); long conversations are summarized and passed to the next run. ([`crates/desktop/src/sidebar.rs:168`](../../crates/desktop/src/sidebar.rs#L168))
- **Manual execution of connected apps:** On the Connected apps page, run Gmail/Calendar queries and MCP tools directly with JSON arguments, copy results or send them to the agent panel. ([`crates/desktop/src/pages/settings/connections.rs:86`](../../crates/desktop/src/pages/settings/connections.rs#L86))
- **Memory Vault copy and import:** Copy another profile's vault, import files and folders (drag and drop), automatically migrate notes from previous versions. ([`crates/desktop/src/window/settings/vault.rs:207`](../../crates/desktop/src/window/settings/vault.rs#L207))
- **Window naming:** Name a window with Name Window in the tab bar menu. ([`crates/browser-core/src/tabs/organization.rs:108`](../../crates/browser-core/src/tabs/organization.rs#L108))
- **Copy address shortcut:** ⇧⌘C, ⋯ menu Copy Link, address bar copy button. ([`crates/desktop/src/chrome/popup/toolbar/page.rs:106`](../../crates/desktop/src/chrome/popup/toolbar/page.rs#L106))
- **Start screen motion and colors:** Time-of-day greeting, Solar/Lunar/Aurora/Nebula colors, Cinematic/Quick/Still motion and replay. ([`crates/desktop/src/viewport/start_page/customize.rs:15`](../../crates/desktop/src/viewport/start_page/customize.rs#L15))
- **Dock icon follows appearance:** Changes the macOS Dock icon to match system light/dark. ([`crates/desktop/src/window/appearance.rs:15`](../../crates/desktop/src/window/appearance.rs#L15))
- **Terminal command installation:** Settings > Command line installs the `sid` command into a PATH folder to open URLs. ([`crates/desktop/src/app/command_line.rs:28`](../../crates/desktop/src/app/command_line.rs#L28))
- **Diagnostic pages and engine log:** Some diagnostic pages such as sid://system, gpu and discards; open the engine log and profile folder. ([`crates/desktop/src/pages/settings/diagnostics.rs:15`](../../crates/desktop/src/pages/settings/diagnostics.rs#L15))
- **Multi-line task input:** The agent input box grows to up to 8 lines and then scrolls. Return sends and Shift+Return inserts a line break. ([`crates/desktop/src/sidebar.rs:89`](../../crates/desktop/src/sidebar.rs#L89))

## sid-browser

126 of 194 non-platform features supported, score 71.

- **Name:** Sid Browser (sid-browser)
- **Vendor:** Sid (personal repository sid-browser)
- **Engine:** Chromium: CEF 156.0.30 / Chromium 156.0.8078.96 + Sid's own patched engine (SID_REVISION 29)
- **Platforms:** Distributed only for macOS 15+ Apple silicon. Windows/Linux shells exist only as code, unreleased and never run
- **License:** Proprietary (Sid Browser Proprietary License). Commercial use requires a separate license
- **Price:** No payment in the app itself. AI costs are on your own OpenRouter or OpenAI API key
- **Version:** Evaluation baseline is 2.121.0 (ff2938f8, 2026-12-02, native SwiftUI+CEF app). HEAD 2.124.0 (e4b2a110, same day) deletes the Swift app and ObjC++ bridge and builds as a Rust shell spike (no record of execution verification)
- **AI name:** Sid agent
- **AI price:** No AI pricing plan of its own. Pay-as-you-go on the user's API key
- **Positioning:** A Chromium browser for Mac centered on an AI agent that works directly in tabs, a Memory Vault and the `sid` CLI for terminals. It also aims for Chrome-level basic features and per-profile proxy and identity-value separation.

### Strengths

- Two-model harness: driving model + judge model
- Permission system for irreversible actions
- Question cards and continuing the same run after a 'hand-off'
- Human-like login order
- Memory Vault where secret values do not go to the model
- Automatic file memos and prompt injection defense
- Answers with visible evidence
- Parallel runs in the background
- Recorded tasks re-run without a model
- `sid`, a browser for coding agents
- Lasso: ask directly about what you picked
- Mini Popup global chat bar
- Per-site experience notes
- Memory design that preserves the prompt cache
- A profile is a separate identity
- Per-tab memory view and safe power saving
- Chrome extension compatibility + consideration for the agent
- Stealth mode

### Weak points

- HEAD 2.124.0 deletes the SwiftUI app and ObjC++ bridge (186 files, about 44k lines). Building from current source gives a pre-release Rust shell with no record of execution verification. This list is based on the preceding 2.121.0
- There are many 'compiled only, not run' records, including the large migration of 2026-12-01 (settings, downloads etc. to shared web pages). Some features disappeared during migration, such as drag-and-drop of completed files
- SidServiceURL is empty, so sync, dangerous site list, password breach lookup and in-app update check all do not work (no server code in the repository either)
- Chromium is run with use-mock-keychain (to avoid first page delay), so the cookie encryption key is not protected by macOS Keychain. Login sessions are vulnerable to malware that accesses profile files
- Distribution is narrow and rough: Apple silicon and macOS 15+ only, not notarized (Open Anyway or curl install), extensions, H.264, identity values and docked DevTools require the own Chromium build, no mobile
- AI requires your own OpenRouter/OpenAI key; no local models, voice input or switch to turn off AI entirely. Scheduling, recording and replay are CLI only
- Korean UI is half done (native strings are 153 machine-translated lines, many key menus in English). No dangerous download warning, clear-on-exit, PWA install or bookmark HTML import/export; passkey and web notifications unverified
- Sid mode retains the character of a concept screen: 'Today' is not a real calendar but a list of today's Diary requests, and some scenes use demo data

### Features outside the table

- **Mini Popup:** Open a small chat bar over any app with a global shortcut and send tasks to the agent (added after 2.75.1) (`apps/views/ui/shell/settings/miniPopup.js:44`, `apps/macos/Sources/App/App/SidBrowserApp.swift:442@ff2938f8`)
- **Sid mode:** ⇧⌘K full-screen agent home: current tab conversation, missions based on run records, today's Diary requests, Vault memo rail, Sid character animation (added after 2.75.1) (`apps/macos/Sources/App/App/SidBrowserApp.swift:211@ff2938f8`, `crates/core/src/pages/sid.rs:146`)
- **Human-like login and handling of mail verification codes:** Saved logins, continue with a registered account, read verification codes and links from connected Gmail; if that fails, hand to a human and wait (`crates/harness/src/llm/prompts/system.md:85`, `crates/runner/src/mail.rs:164`, `apps/views/ui/shell/settings/signin.js`)
- **Agent access policy per saved login:** In the passwords screen, set Agent access to Ask/Allow/Never for each login (`apps/views/ui/shell/passwords.js:247`)
- **Web search answers:** Answers with a search model for fact checking (Perplexity Sonar by default, OpenRouter) and shows an 'Answer from a web search' label (`apps/views/ui/shell/settings/agent.js:121`, `apps/views/ui/shell/agent/panel.js:101`)
- **Choice of page perception method and answer depth:** Choose Page (DOM)/Screen (image)/Both and Auto/Quick/Deep in the sidebar (`apps/views/ui/shell/agent.html:154`)
- **Work skills and document tasks:** 20-odd built-in skills such as Gmail, Google Docs/Sheets, docx/xlsx/pptx/pdf, Slack, Notion, YouTube and visualization, plus skill-creator (`crates/harness/src/person/skills`)
- **Structured batch execution:** Process multiple requests with `sid batch <file> --parallel 3 --out results.jsonl --schema` and save JSON results (`crates/cli/src/main.rs:284`)
- **One-click connection for coding agents:** `sid setup claude-code|codex|cursor` writes the skill file and MCP entry (`crates/cli/src/main.rs:324`)
- **Agent governance: policy, tokens, audit:** `sid policy` (allowed and blocked sites, maximum time and steps), `sid token` (scope and expiry), `sid audit` (CSV) (`crates/cli/src/main.rs:319`)
- **Background browser for terminals:** `sid browser start`: runs without Dock icon, menu or window; terminal tabs go to a work window; can be blocked with 'Let other programs use Sid' in settings (`crates/cli/src/main.rs:329`, `apps/macos/Sources/App/App/LaunchMode.swift@ff2938f8`, `apps/views/ui/shell/settings/terminal.js:80`)
- **Site Boosts:** Save user CSS/JS per site (exact host) to change page appearance and behavior (`crates/core/src/boosts.rs:1`)
- **Profile Dock shortcuts:** Creates profile launchers in ~/Applications/Sid Profiles to open that profile's window directly (`apps/macos/Sources/App/Profiles/ProfileShortcut.swift:3@ff2938f8`)
- **Window naming:** Distinguish windows with Name Window in the Window menu (`apps/macos/Sources/App/App/SidBrowserApp.swift:356@ff2938f8`)
- **Do Not Track and certificate management:** Send DNT requests and open the certificate manager from Privacy settings (`apps/views/ui/shell/settings/privacy.js:159`)

## Chrome

133 of 194 non-platform features supported, score 80.

- **Name:** Google Chrome
- **Vendor:** Google
- **Engine:** Chromium (Blink + V8)
- **Platforms:** macOS, Windows, Linux, ChromeOS, Android, iOS/iPadOS
- **License:** Chrome is proprietary software. The underlying Chromium is BSD-style open source
- **Price:** Free. Some AI such as the agent (auto browse) requires a Google AI Plus/Pro/Ultra subscription
- **Version:** Stable 158.0.8127.107/.108 (2026-12-01, Win/Mac). 159.0.8154.58/.59 is 12-02 Early Stable (full rollout scheduled 12-08). 2-week cycle since 153 (09-08)
- **AI name:** Gemini in Chrome (+ AI Mode, auto browse, Skills)
- **AI price:** No subscription notice for Gemini in Chrome chat (region, account, and age conditions). auto browse requires Google AI Plus/Pro/Ultra: the help page says US; the 12-03 announcement expands Plus to the US and India
- **Positioning:** The standard browser with the broadest extension and web compatibility and the Google Account ecosystem. In 2026 it put Gemini deep into the side panel, address bar, and automated browsing, but agent features have significant region and payment restrictions.

### Strengths

- 'Take over/give back' handoff model for the agent
- Delegated sign-in without giving the password to the model
- Marking the agent's visits in browsing history
- Visibly managing the tabs the AI can see
- An assistant that moves between panel and floating window
- Split View: one right-click on a link, tidy up next to the address bar
- Open links side by side from AI Mode
- Save prompts as '/' skills
- Sending to a device carries over the viewing state
- HTTP warnings only for public sites
- Safeguards for attaching an agent to a running browser
- Shorter PDF viewing and saving flow
- Switch to vertical tabs with one right-click
- Safety Check that runs on its own
- Hold ⌘Q to quit
- Keyword-scoped search in the address bar

### Weak points

- The most impressive agent (auto browse) is paid and limited to effectively the US (the 12-03 announcement includes India for Plus), English, personal accounts, and desktop, so Korean users cannot use it.
- Region, language, age, and account conditions differ across Gemini, AI Mode, Skills, and Personal Intelligence, and even the help pages disagree, making it hard to know what works.
- Weak privacy defaults: third-party cookies allowed by default, no tracker blocklist or protection report, IP Protection discontinued.
- With the end of Manifest V2, powerful ad blocking extensions in their previous form cannot be used, and built-in blocking is limited to sites with bad ads.
- Lacks advanced tab management: no workspaces, containers, or auto-archiving, and AI tab organization was discontinued.
- Drew controversy for downloading the on-device Gemini Nano (about 4GB) without notice, and the toggle to turn it off was rolled out gradually.
- Productivity basics such as a screenshot tool, shortcut remapping, mouse gestures, element hiding, and TOTP autofill are missing or depend on extensions.
- Many features rely on Google Account sign-in and communication with Google services, and users who do not want the AI button or AI Mode shown must turn them off separately in several places.

### Features outside the table

- **Google Cast:** Cast tabs, screen, and media to Chromecast/Google TV
- **Create quizzes from tab content:** Gemini generates quizzes from the current tab, Google Docs, or YouTube content (starting with English in the US and India) ([androidauthority.com](<https://www.androidauthority.com/google-chrome-gemini-quizzes-cross-device-tab-sharing-3714859/>))
- **Understanding of playing videos and podcasts:** Summaries and questions on video and audio from sites other than YouTube after playback (Media understanding setting) ([androidauthority.com](<https://www.androidauthority.com/google-chrome-gemini-quizzes-cross-device-tab-sharing-3714859/>))
- **Built-in AI APIs for web developers:** Gemini Nano-based Prompt API (148 stable), Translator, Language Detector, and others ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **WebMCP (experimental):** Proposed standard for sites to expose JS functions and forms as tools for agents, origin trial from 149 ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **Gmail-based AI autofill:** Finds values such as order numbers, delivery tracking, and flight bookings in Gmail and suggests them in forms (US, Personal Intelligence) ([9to5google.com](<https://9to5google.com/2026/10/28/chrome-autofill-gemini/>))
- **Parental controls (Family Link):** Site restrictions for supervised accounts, Gemini access control ([support.google.com](<https://support.google.com/chrome/answer/16283624>))
- **DevTools Recorder and Performance panels:** Record and replay user flows, export to Puppeteer, Lighthouse integration

## Edge

133 of 194 non-platform features supported, score 80.

- **Name:** Microsoft Edge
- **Vendor:** Microsoft
- **Engine:** Chromium (Blink + V8)
- **Platforms:** Windows, macOS (13 or later), Linux, iOS/iPadOS, Android
- **License:** Proprietary software (the underlying Chromium is open source)
- **Price:** Free. Some Copilot features such as agents require a Microsoft 365 subscription
- **Version:** Stable 158.0.4370.61 (2026-12-03), Extended Stable 156.0.4314.127. 159 is scheduled for the week of 12-10. 2-week cycle since 152 (08-27)
- **AI name:** Copilot in Edge (Copilot Mode was retired in 2026-05 and merged into the main browser)
- **AI price:** Basic Copilot is free (with usage limits). Higher limits and agents require a Microsoft 365 subscription (Browse with Copilot is US Premium); Cowork for business is an M365 Copilot license + usage-based billing
- **Positioning:** A browser strong in work basics such as PDF, reading tools, and vertical tabs in Windows and Microsoft 365 environments. In 2026 it cut many extra features and focused on Copilot.

### Strengths

- Vertical tabs that collapse and expand on hover
- In-window Workspaces switching and emoji pins
- Marks the tab where the agent is working and hands off when risky
- Stopping also halts screen transmission + stated retention period
- Hidden-tab execution + approval cards
- 15-minute sleeping tabs and savings feedback
- Password details and notes from the key icon in the address bar
- Automatic unsubscription from scam notifications
- Read aloud
- PDF work tools inside the browser
- Two clear ways to end split screen
- Web Remix: restyle pages by describing it
- A safe migration path for retired features
- Secure Network protection only when needed
- Unified permission UI at request time and in settings

### Weak points

- In 2026, Collections, Drop, sidebar apps, Wallet, Express checkout, fading tabs, real-time video translation, the custom primary password, and others were removed one after another, breaking learned workflows.
- Many promotions for Copilot, Bing, shopping, and new tab content, and with no switch to turn off AI at once, users must hunt through multiple settings.
- The agent (Browse with Copilot) is limited to US Microsoft 365 Premium, writing assistant to the US, and desktop Journeys to English locales, so constraints are significant in Korea.
- Many features are Windows-first (Google Account data import, PC gaming boost, and others), leaving a gap on macOS.
- Secure Network is limited to 5GB per month, personal accounts, and certain regions, and the connection country cannot be chosen, so it does not replace a regular VPN.
- Workspaces V2 removed sharing and collaboration, and with sync off it remains only on the device. V1 disappears completely in 159.
- Third-party cookies are not fully blocked by default, and the required diagnostic data that is collected cannot be turned off.
- Manifest V2 extensions are being turned off in stages by the end of 2026, making it hard to keep using powerful ad blocking extensions of the old kind.

### Features outside the table

- **IE mode:** Runs sites that depend on legacy Internet Explorer inside a tab (Windows). Useful for legacy business and public-sector sites in Korea
- **Copilot podcasts:** Turns open tabs into an audio podcast (English, Microsoft account, higher limits for M365 subscribers) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Study and Learn and quizzes:** Creates study sessions, quizzes, and flashcards from what is being read ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Web Remix:** Rebuild web pages for personal use via appearance settings or natural language (Microsoft account, gradual rollout) ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/web-remix-in-microsoft-edge>))
- **Copilot shopping:** Price comparison, price history, tracking, and cashback in the Copilot panel (US first) ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/changes-to-shopping-in-edge>))
- **Edge for Business data protection:** Purview DLP, Protected Session, screen masking (Redaction), blocking extension data leaks, and others (some in preview or requiring higher licenses) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>))
- **Managed agentic browsing (preview):** Runs agents in a dedicated Edge window with a separate Entra identity and visual indicators (M365 E5) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>))
- **PC gaming boost:** Mode that reduces browser resource use while gaming ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **On-device AI APIs for the web:** Prompt API (origin trial) and Decisions API (Dev/Canary preview) using the built-in small model Aion Instruct ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/19/hybrid-intelligence-on-the-web-introducing-aion-instruct-and-prompt-api-in-microsoft-edge/>))

## Safari

117 of 194 non-platform features supported, score 70.

- **Name:** Safari
- **Vendor:** Apple
- **Engine:** WebKit (JavaScriptCore)
- **Platforms:** macOS, iOS/iPadOS, visionOS. Desktop is macOS only (Safari 27.x on macOS 27, 26 and Sequoia)
- **License:** Browser app is proprietary (closed source); only the WebKit engine is open source
- **Price:** Free (included with Apple devices). iCloud Private Relay and Hide My Email are paid via iCloud+
- **Version:** Safari 27.2 (2026-10-26, macOS 27.2). 27.3 is in beta (release notes 2026-11-16), final release expected in December
- **AI name:** Apple Intelligence / Siri AI
- **AI price:** No extra charge (requires a device supporting Apple Intelligence). Siri AI is in beta and has a daily usage limit
- **Positioning:** A default browser whose strengths for Mac and iPhone users are power efficiency, default privacy protection and iCloud continuity. Since 27 it has added tab organization, page change notifications and extension creation with Apple Intelligence.

### Strengths

- Lockable Private windows
- A safety net: reload with reduced protections
- Distraction Control: click to hide elements
- Tab Topics: AI tab organization with a selectable automation level
- Notify Me: watch for page changes described in words
- Describe an Extension: create extensions from a description
- Safari MCP server: agent control with double opt-in
- Extensions off by default in Private and new profiles
- Full per-profile separation + link routing
- Automatically close old tabs
- Quiet cleanup of the download list and launch warnings
- Link to a selected sentence (Copy Link with Highlight)
- Sync with end-to-end encryption by default
- One flow from password check to change
- Adaptive Dark Mode: preview, then apply (27.3 beta)
- Two-hop structure of Private Relay

### Weak points

- Apple platforms only: no Windows, Linux or Android, so tab and history sync breaks for mixed-device users.
- Extensions center on the App Store, so there are few and the Chrome Web Store cannot be used, and there is no built-in ad blocker.
- No split view within a window, and vertical tabs appeared only in the 27.3 beta (not in the 27.2 release version).
- AI features require an Apple Intelligence-capable device and mostly rely on system Siri AI (beta). No agent, model selection or BYOK. Highlights is only in English-speaking countries (excluding Korea).
- New features are tied to OS releases and arrive late, and trying them early requires installing a macOS beta. The announced automatic password change is delayed.
- Lacks basic options such as adding arbitrary search engines, DoH settings, clearing data on quit and ⌘Q quit confirmation.
- Private Relay and Hide My Email are paid via iCloud+, and there is no VPN built into the browser.
- Settings are split across Safari, the Passwords app and System Settings (passwords, shortcuts, turning off AI), making them hard to find.

### Features outside the table

- **Notify Me (webpage change notifications):** Apple Intelligence checks for a described change (price, restock etc.) at a set interval and notifies. Supports Korean. ([support.apple.com](<https://support.apple.com/guide/safari/get-notified-when-a-website-changes-ak35p2kk9h5r/27.0/mac/27>))
- **Describe an Extension (AI extension creation):** Create, test, edit and save a personal Safari extension from just a description. Supports Korean. ([support.apple.com](<https://support.apple.com/en-us/102343>))
- **Safari Highlights (region-restricted):** Shows key information on a page as a summary card. Supports only English-language regions such as Australia, Canada, India, the UK and the US, so it is unavailable in Korea. ([apple.com](<https://www.apple.com/macos/feature-availability/>))
- **Shared Tab Group collaboration:** Share a Tab Group with others to add and organize tabs together.
- **Video Viewer:** Detects video, dims surrounding elements and shows it large, and continues in PIP when you navigate elsewhere.
- **Ask to Browse (parental controls):** In Screen Time, requests parent approval before a child visits a new site that is not allowed. ([idownloadblog.com](<https://www.idownloadblog.com/2026/10/05/new-safari-features-ios-macos-27/>))
- **Send a Safari window to iPad with Sidecar:** Send a Safari window to iPad with touch-capable Sidecar and scroll with a finger or Apple Pencil. ([idownloadblog.com](<https://www.idownloadblog.com/2026/10/05/new-safari-features-ios-macos-27/>))
- **Apple Pay payments:** Complete web payments with Touch ID or iPhone confirmation. ([support.apple.com](<https://support.apple.com/guide/safari/toc>))

## Firefox

132 of 194 non-platform features supported, score 76.

- **Name:** Mozilla Firefox
- **Vendor:** Mozilla
- **Engine:** Gecko (SpiderMonkey)
- **Platforms:** macOS, Windows, Linux, Android, iOS (the iOS version is WebKit-based)
- **License:** Open source (MPL 2.0)
- **Price:** Free. Built-in VPN free (50GB per month, unlimited until 2027-01-31, gradual by region). Mozilla VPN and Relay Premium are separately paid
- **Version:** Firefox 161.0.1 (2026-12-02). 161.0 on 11-24; releases about every 2 weeks since 154 in August
- **AI name:** AI chatbot sidebar · on-device AI · Smart Window (beta) · AI Controls
- **AI price:** Free. The sidebar chatbot is subject to each service's account and plan. Smart Window beta prioritizes the US, Canada and France
- **Positioning:** An open-source browser on its own Gecko engine, with strengths in tracking protection, containers and the extension ecosystem. AI is optional and can all be blocked with a single AI Controls switch.

### Strengths

- AI Controls: one switch + per-feature state
- Built-in Containers
- Lightweight Split View operation
- An escape hatch when tracking protection breaks things
- Fire button: delete session and data immediately
- Natural language quick commands in the address bar
- Link preview + on-device summary
- Fully local translation
- AI form filling with source selection and review
- Page watching that stops itself (/watch)
- Free in-browser VPN and per-site rules
- Local profile backup across operating systems
- Local files separated from extension permissions
- Safeguards against nuisance requests
- Open in the background if you have moved on
- Indicators that show what is happening now

### Weak points

- Smart Window (tab-context AI, form filling, page watching) is beta and centered on the US, Canada and France, so it is practically hard for Korean users to use.
- AI tab group suggestions are English locales only, and link summary is English-focused too. AI in normal windows amounts to putting an external chatbot in the sidebar.
- Sites cannot be installed as apps on macOS, and there is no reading list (Pocket shut down), workspaces or guest mode.
- Desktop has no built-in ad blocking, forced dark or element hiding and relies on extensions (only the iOS version has ad blocking).
- The 157 Nova redesign drew mixed reactions (complaints about rounded buttons and spacing), and there are reports that the hidden setting for reverting will be removed in December.
- There are many gradual rollouts (VPN, fire button, CVV saving, Smart Window etc.), so features differ between users even on the same version.
- Chrome Web Store extensions cannot be used, and compatibility issues may occur on some sites built for Chromium (including Korean domestic services).
- Built-in VPN protects only browser traffic and requires a Mozilla account, and availability in Korea is not certain. Unlimited until 2027-01-31.

### Features outside the table

- **Mini Window:** Detach a whole tab or part of a page into a small always-on-top window (160 early version, Move Section to Mini Window). ([connect.mozilla.org](<https://connect.mozilla.org/t5/discussions/mini-window-beta-is-going-live-in-firefox-160-and-we-want-your/m-p/144217>))
- **Local network access permission:** Permission is required for a public site to access devices on your local network. Applied by default in 153; WebSocket included in 154. ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **Page color picking (Pick a color):** Pick and copy a color from any page with an address bar quick command. ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Firefox Labs:** Experimental features panel in settings (Tab Notes, JPEG XL etc.). From 153, open directly by typing labs in the address bar. ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Firefox View:** A page gathering recently closed tabs and tabs from other devices. From 154, new profiles and profiles that have not used it recently do not get the toolbar button. ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **On-device Web Speech recognition:** Provides on-device speech-to-text in 40 languages to web apps (one download per language). ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Launch automatically at computer startup:** On macOS, open Firefox at login via the Startup item in Settings (156). ([firefox.com](<https://www.firefox.com/en-US/firefox/156.0/releasenotes/>))
- **Accessibility of saved PDFs:** Improved accessibility when saving or printing pages as PDF (158, Linux and macOS). From 160, screen readers read MathML. ([firefox.com](<https://www.firefox.com/en-US/firefox/158.0/releasenotes/>))

## Brave

145 of 194 non-platform features supported, score 79.

- **Name:** Brave
- **Vendor:** Brave Software
- **Engine:** Chromium/Blink (v1.100.62 = Chromium 158.0.8127.108), Rust adblock-rust
- **Platforms:** macOS, Windows, Linux, iOS/iPadOS, Android
- **License:** Open source (MPL 2.0)
- **Price:** Free by default. Optional purchases/subscriptions: Brave Origin $59.99 one-time (free on Linux), VPN $9.99/month or $99.99/year, Leo Premium $14.99/month, Search Premium, etc.
- **Version:** Desktop v1.100.62 (2026-12-02, Chromium 158.0.8127.108)
- **AI name:** Leo (+ AI browsing test feature)
- **AI price:** Leo is free (no account required), Premium $14.99/month or $149.99/year, BYOM possible
- **Positioning:** The strongest Chromium browser for users who want ad/tracker blocking and privacy protection as defaults. Its AI is the privacy-focused Leo, and agent features are still at the testing stage.

### Strengths

- Shields that works right after install
- Containers in one right-click
- Split View made by dragging
- Mature vertical tabs
- AI browsing running in an isolated profile
- Verifiable AI privacy
- Skills: slash shortcut prompts
- BYOM and Ollama auto-discovery
- Email Aliases integrated into autofill
- Remove distractions with Block Elements
- Automatic removal of traces from links and files
- Shred: destroy this site's records immediately
- Freedom to subtract: Brave Origin
- Private window with Tor

### Weak points

- The default install mixes in Rewards/BAT ads, Wallet, and VPN, News and Talk promotions, drawing 'bloat' criticism. The stripped build (Origin) is paid.
- Agent features (AI browsing) are early testing that requires enabling a flag. Because it is an empty isolated profile, it is hard to use for logged-in work.
- No scheduled or parallel tasks, mail/calendar connectors, or CLI/MCP server for control, so it lags as an agent browser.
- Brave itself stated that indirect prompt injection cannot be completely solved (2026-06).
- No workspaces, and Tree tabs are at the experimental flag stage (conflict issues reported when used with split tabs).
- Strong blocking by Shields breaks some sites, so it sometimes has to be lowered per site.
- Legal pressure in 2026: lawsuits related to content scraping and paywalls; in December the Paywall blocker filter disappeared from the list without explanation.

### Features outside the table

- **Brave Search / Ask Brave:** Search engine with its own index and an AI answer mode. ([brave.com](<https://brave.com/whats-new/>))
- **Brave Rewards·Brave Ads(BAT):** Opt-in rewards for viewing ads and creator support. ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Brave Wallet and Web3 domains:** Built-in cryptocurrency wallet usable without extensions. ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Brave News:** News feed on the new tab and sidebar, OPML import/export (1.94). ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Brave Talk:** Browser-integrated video conferencing. ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Playlist:** Save media to play later (currently mainly iOS). ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Wayback Machine prompt:** Suggests an archived copy for missing pages. ([brave.com](<https://brave.com/blog/brave-origin/>))
- **MV2 extensions retained:** Disables the Manifest V2 deprecation and provides replacements such as uBlock Origin. ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Microsoft Recall blocking:** Blocks Windows Recall from saving browsing screens by default. ([brave.com](<https://brave.com/privacy-updates/>))
- **Request 'Off the Record':** Supports a standard that lets sensitive sites request to be opened without leaving traces. ([brave.com](<https://brave.com/privacy-updates/>))
- **Compact mode:** Reduces UI density to enlarge the content area (1.93). ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))

## Aside

131 of 194 non-platform features supported, score 71.

- **Name:** Aside (Aside Browser)
- **Vendor:** Aside Computer Inc. — YC Fall 2025, San Francisco. Jun Kim (CEO), Chanhee Lee (CPO), Sanghun Lee (CTO)
- **Engine:** Chromium fork (Chromium 158.0.8127.90 as of the latest changelog)
- **Platforms:** macOS 15.0+ (Apple Silicon, Intel), Windows 10 22H2 and 11 (x64, ARM64). No Linux, iOS or Android
- **License:** Proprietary. Browser source not published
- **Price:** Free $0 (500 credits per month, 3 routines) / Pro $20/month / Max $200/month / Enterprise on inquiry. 20% annual discount
- **Version:** Browser v1.0.1125.1 (date not shown, Chromium 158) · Components v1.26.1122.515 (2026-11-22, latest in docs). The 12-03 V2 announcement is confirmed only through press reports
- **AI name:** Ask Aside (agent) · Ultrabrowse
- **AI price:** Plan credits (Pro is 3x Free, Max 40x). Or ChatGPT, Claude, Copilot or Grok subscriptions, API keys, local models
- **Positioning:** An agent browser that clicks and types directly on sites you are logged in to and finishes the work. Its strengths are the Vault that does not give secrets to the model, and the CLI/MCP.
- **Identification:** Subject: the browser by Aside Computer Inc. at aside.com (released 2026-06-23; the same team's previous product was a real-time answer tool for sales calls). Same name but different: the iOS saving app 'Aside - Save Anything', Chrome extensions named Aside (developer and note sidebar), the open-source reading assistant extension 'Aside – AI Reading Assistant'. In the agent browser context, the aside.com product is the correct one.

### Strengths

- Agent sign-in where the model never sees passwords
- Three permission modes and Allow/Ask/Deny
- Final confirm card in the task window
- Instructions during execution: Steer and Queue
- Agent Tabs: works in visible tabs, take over right away
- Markdown memory you can open and edit
- Lasso: circle anywhere and run immediately
- Side panel with the page you are viewing attached
- Mini Popup: chat callable from any app
- Routines and routine suggestions
- Open through three routes: CLI, MCP, REPL
- Choice over model cost
- Profiles like Spaces
- Import that shows results step by step
- Computer Use permissions in one sheet

### Weak points

- Confirmation before payment and sending (Final confirm) is off by default. In the company's own comparison article test too, email was sent without asking while it was off (differs from the press description of a 'confirmation step').
- Vault's AI access policy default is Always allow, so scheduled routines can log in even while the user is not watching.
- Account sign-up is mandatory and analytics sharing is on by default. Task context is sent to connected cloud models.
- Chats, memory and routines are not synced/backed up across devices and cannot be moved to a new computer. Routines run only while the computer and app are on.
- Early after launch, heat, slow tab switching and memory use on macOS were pointed out (PiunikaWeb). Reviews said stutter remained after improvement updates.
- The Free 500 credits run out quickly (about 145 credits for one 12-minute task in the company's own article). Only multipliers are disclosed for Pro/Max.
- No Linux or mobile. Early-product complaints such as crashes and frequent logouts are reported through community quotes (competitor roundup article, anecdotal level).
- The #1 benchmark rank (Online-Mind2Web 297/300, etc.) is a self-report run by the company and graded by LLM, with no independent verification.

### Features outside the table

- **Computer Use:** Controls Mac and Windows desktop apps, iPhone Mirroring and iOS Simulator. On Windows it takes over the mouse and keyboard. ([aside.com](<https://aside.com/blog/how-to-use-aside-computer-use>))
- **Remote instructions through Channels:** Give task instructions and approvals from Slack, Telegram and Discord (Pro/Max). Bots are owner-only by default. ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))
- **Ultrabrowse:** Long-running, source-centered research mode comparing multiple sites (Pro and above). ([docs.aside.com](<https://docs.aside.com/help/ultrabrowse.md>))
- **Context Awareness:** Summarizes Mac/Windows activity so you can ask about it later (off by default). ([aside.com](<https://aside.com/blog/how-to-use-aside>))
- **Projects·subagent·side chat:** Per-project files, instructions and memory, subagents and separate side chats. ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))
- **Session share links:** Create and revoke read-only public links including tool calls and images. ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))
- **Handle with Aside:** Pass Gmail and Slack messages to the AI directly in the side panel. ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))
- **CAPTCHA solver:** The agent attempts checkbox, slider and image CAPTCHAs and hands over to a person if it cannot solve them (company's description). ([aside.com](<https://aside.com/blog/ai-agent-that-doesnt-get-blocked>))
- **Tab renaming:** Name a tab via right-click/double-click, restore the original title. ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))
- **Shared browser state for teams:** Enterprise: give the agent company cookies and history, and team logins that do not expose secrets. ([aside.com](<https://aside.com/pricing>))
