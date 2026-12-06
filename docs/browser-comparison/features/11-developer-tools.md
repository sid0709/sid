# Developer tools

[← Guide](../README.md)

8 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Developer tools / inspector](#dev-devtools) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [View page source](#dev-view_source) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Responsive design / device emulation](#dev-responsive) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Remote debugging protocol](#dev-remote_debug) | ✅ | — | ✅ | ✅ | 🟡 | ✅ | ✅ | ❔ |
| [Standard WebDriver / BiDi support](#dev-webdriver) | 🟡 | — | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ |
| [Drive the browser from a first-party CLI](#dev-cli) | ✅ | ✅ | 🟡 | 🟡 | 🟡 | 🟡 | — | ✅ |
| [HTTP API or MCP server so other agents/tools drive the browser](#dev-agent_api) | ✅ | ✅ | ✅ | 🟡 | ✅ | 🟡 | — | ✅ |
| [chrome:// / sid:// style internal diagnostic pages](#dev-builtin_pages) | 🟡 | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| **Score** | **75** | **75** | **94** | **88** | **75** | **88** | **75** | **75** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="dev-devtools"></a>

### Developer tools / inspector

`dev.devtools`

- **Sid** 🟡 Partial: The 2026-12-04 row was wrong: Inspect never opened anything, because the call that made the pane always returned no browser. Rewritten on 2026-12-06 and built, not run: Developer Tools docked at the right of the page, about 40 percent of the page area, with a draggable divider (never under 280 points, the page keeps 320), a width and state per tab, opened by the page menu's Inspect on the element under the pointer, by View > Developer (Developer Tools, JavaScript Console, Inspect Elements, View Page Source) and by ⌥⌘I, ⌥⌘J and ⌥⌘C on macOS or F12 and Ctrl+Shift+I elsewhere. The front-end is Chromium's own bundled DevTools shown in a view of Sid's and carried to the page through its in-process session, so no debugging port is opened; if it has not said it is ready after 20 seconds, Chromium's own window opens instead. macOS only: Windows is type-checked, Linux opens Chromium's window, and dock left, bottom or undocked are not built ([`crates/engine-cef/src/inspector/`](../../../crates/engine-cef/src/inspector/), [`crates/desktop/src/viewport/devtools.rs`](../../../crates/desktop/src/viewport/devtools.rs), [`progress/devtools.md`](../progress/devtools.md))
- **sid-browser** ✅ Yes: ⌥⌘I/J/C, docked DevTools on the own engine (`apps/macos/Sources/App/App/SidBrowserApp.swift:219@ff2938f8`)
- **Chrome** ✅ Yes: ⌥⌘I DevTools, Gemini-based AI debugging assistance ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **Edge** ✅ Yes: F12/⌥⌘I DevTools †
- **Safari** ✅ Yes: Advanced > show features for web developers, then Web Inspector (⌥⌘I) ([webkit.org](<https://webkit.org/?p=18136>))
- **Firefox** ✅ Yes: Web Developer Tools(⌥⌘I) †
- **Brave** ✅ Yes: Chromium DevTools †
- **Aside** ✅ Yes: Chromium DevTools (related fix records) ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="dev-view_source"></a>

### View page source

`dev.view_source`

- **Sid** ✅ Yes: Right-click View Page Source and View > Developer > View Page Source, with ⌥⌘U on macOS and Ctrl+U elsewhere (2026-12-04 and 2026-12-06, compiled, not run) ([`crates/desktop/src/window/context_page.rs:69`](../../../crates/desktop/src/window/context_page.rs#L69), [`crates/desktop/src/window/devtools.rs`](../../../crates/desktop/src/window/devtools.rs))
- **sid-browser** ✅ Yes: ⌥⌘U / ⌘U view source (`apps/macos/Sources/App/App/SidBrowserApp.swift:225@ff2938f8`)
- **Chrome** ✅ Yes: ⌥⌘U view page source †
- **Edge** ✅ Yes: View page source †
- **Safari** ✅ Yes: Develop > Show Page Source(⌥⌘U) †
- **Firefox** ✅ Yes: ⌘U †
- **Brave** ✅ Yes: View source †
- **Aside** ✅ Yes: Presumed inherited from Chromium view source †

<a id="dev-responsive"></a>

### Responsive design / device emulation

`dev.responsive`

- **Sid** 🟡 Partial: Built, not run: the docked DevTools front-end is Chromium's whole bundled one, with its device toolbar, and closing the tools clears the device override from the page. Whether the page lays out as a phone in CEF needs a run (2026-12-06) ([`crates/engine-cef/src/inspector/`](../../../crates/engine-cef/src/inspector/), [`progress/devtools.md`](../progress/devtools.md))
- **sid-browser** ✅ Yes: Uses the device toolbar of Chromium DevTools (no separate UI) † (`apps/macos/Sources/App/App/SidBrowserApp.swift:219@ff2938f8`)
- **Chrome** ✅ Yes: Screen and network emulation with the DevTools device toolbar (⌘⇧M) †
- **Edge** ✅ Yes: DevTools device emulation †
- **Safari** ✅ Yes: Develop > Responsive Design Mode(⌃⌘R) †
- **Firefox** ✅ Yes: Responsive Design Mode(⌥⌘M) †
- **Brave** ✅ Yes: Device emulation †
- **Aside** ✅ Yes: Presumed inherited from Chromium DevTools device emulation †

<a id="dev-remote_debug"></a>

### Remote debugging protocol

`dev.remote_debug`

- **Sid** ✅ Yes: Start Sid with `SID_REMOTE_DEBUGGING_PORT` (1024–65535) to open Chromium's DevTools protocol on 127.0.0.1 for Puppeteer, Playwright or chrome://inspect; off otherwise, and System information says when it is on (2026-12-04, compiled, not run) ([`crates/browser-core/src/preferences/runtime.rs`](../../../crates/browser-core/src/preferences/runtime.rs))
- **sid-browser** — No: No setting or guidance for an external remote CDP port. Instead the `sid` CLI and HTTP API
- **Chrome** ✅ Yes: CDP: --remote-debugging-port (separate profile required), chrome://inspect remote debugging toggle (144+) ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session>))
- **Edge** ✅ Yes: CDP remote debugging port, edge://inspect †
- **Safari** 🟡 Partial: Remote inspection of iOS devices and Simulator with Web Inspector. CDP not supported †
- **Firefox** ✅ Yes: Remote Debugging Protocol, about:debugging (including Android devices) †
- **Brave** ✅ Yes: --remote-debugging-port(CDP), brave://inspect †
- **Aside** ❔ Unknown: Has CLI/REPL control, but providing a remote CDP port is not in the docs ([docs.aside.com](<https://docs.aside.com/help/developers.md>))

<a id="dev-webdriver"></a>

### Standard WebDriver / BiDi support

`dev.webdriver`

- **Sid** 🟡 Partial: Built, not run: Sid's loopback debugging port (`SID_REMOTE_DEBUGGING_PORT=0` picks a free one; off by default, with a banner while it is on) is what a ChromeDriver attaches to through `debuggerAddress`. `packaging/webdriver.py` fetches the Chrome for Testing driver that matches CEF 158 (158.0.8127.107) and checks it against `packaging/webdriver.lock.json`, whose digests are filled in for Windows only; `docs/webdriver.md` shows Selenium, Playwright and Puppeteer. Nothing was attached to a running Sid, no driver ships with the app, and commands that need ChromeDriver to launch the browser may not work in an attached session (the owner's agent, WP10, partial, not run, 2026-12-06) ([`packaging/webdriver.py`](../../../packaging/webdriver.py), [`packaging/webdriver.lock.json`](../../../packaging/webdriver.lock.json), [`docs/webdriver.md`](../../webdriver.md), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** — No: No WebDriver/chromedriver support
- **Chrome** ✅ Yes: ChromeDriver, WebDriver BiDi †
- **Edge** ✅ Yes: Microsoft Edge WebDriver(msedgedriver), BiDi †
- **Safari** ✅ Yes: safaridriver (WebDriver). 27 adds Digital Credentials simulation commands ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27-release-notes>))
- **Firefox** ✅ Yes: geckodriver (WebDriver Classic) and WebDriver BiDi ([firefox-source-docs.mozilla.org](<https://firefox-source-docs.mozilla.org/ai-agent-tools/firefox-devtools-mcp.html>))
- **Brave** ✅ Yes: Automate the Brave binary with ChromeDriver †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="dev-cli"></a>

### Drive the browser from a first-party CLI

`dev.cli`

- **Sid** ✅ Yes: Besides `sid <address>`: page commands named as sid-browser's (`open`, `tab`, `map`, `find`, `read`, `shot`, `click`, `fill`, `type`, `press`, `select`, `check`, `scroll`, `wait`, `back`, `forward`, `reload`) with `--json` and sid-browser's exit codes, talking to the running Sid over a socket in its data folder once Settings > Command Line > Let other programs use Sid is on; Sid asks before each new program and shows a bar while one is connected. No agent runs, flows or routines from the command line (2026-12-05, compiled, not run) ([`crates/desktop/src/control/cli.rs`](../../../crates/desktop/src/control/cli.rs), [`docs/external-control.md`](../../external-control.md))
- **sid-browser** ✅ Yes: `sid` CLI: run, open, click, fill, read, shot, flow, routine etc. --json, exit codes (`crates/cli/src/main.rs:280`)
- **Chrome** 🟡 Partial: --headless flag + official 'chrome-devtools' CLI (separate chrome-devtools-mcp npm install) ([developer.chrome.com](<https://developer.chrome.com/docs/devtools/agents/cli>))
- **Edge** 🟡 Partial: Limited to launch flags such as --headless, no dedicated CLI †
- **Safari** 🟡 Partial: Dedicated CLI is only safaridriver (WebDriver, --mcp) or so; no browser control CLI ([webkit.org](<https://webkit.org/?p=18136>))
- **Firefox** 🟡 Partial: Some command-line options such as --headless and --screenshot. No dedicated control CLI †
- **Brave** — No: No first-party CLI for control (launch flags only) †
- **Aside** ✅ Yes: aside "&lt;prompt>", session resume, exec, account, repl, skills install, --update ([docs.aside.com](<https://docs.aside.com/help/developers.md>))

<a id="dev-agent_api"></a>

### HTTP API or MCP server so other agents/tools drive the browser

`dev.agent_api`

- **Sid** ✅ Yes: `sid mcp`: an MCP server (stdio) with sid-browser's tool names (`sid_open`, `sid_map`, `sid_click`, `sid_fill`, `sid_read`, `sid_shot`…), reaching the running Sid through the same socket, approval and bar as the command; Settings > Command Line copies the client entry. No HTTP API (`sid serve`) or scoped tokens (2026-12-05, compiled, not run) ([`crates/desktop/src/control/tools.rs`](../../../crates/desktop/src/control/tools.rs), [`crates/desktop/src/control/mcp.rs`](../../../crates/desktop/src/control/mcp.rs))
- **sid-browser** ✅ Yes: `sid mcp` (MCP server), `sid serve` HTTP API on 127.0.0.1:8790 + scoped tokens (`crates/cli/src/main.rs:280`)
- **Chrome** ✅ Yes: Official Chrome DevTools MCP, connects to a running session with --autoConnect (permission dialog per request and banner) ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session>))
- **Edge** 🟡 Partial: External tools connect via CDP and WebDriver. No built-in browser MCP server confirmed †
- **Safari** ✅ Yes: Safari MCP server in 27 (safaridriver --mcp, 17 tools). Requires 'allow remote automation and external agents' ([webkit.org](<https://webkit.org/?p=18136>))
- **Firefox** 🟡 Partial: Agent control with Mozilla's firefox-devtools-mcp (npx). Not built into the browser ([firefox-source-docs.mozilla.org](<https://firefox-source-docs.mozilla.org/ai-agent-tools/firefox-devtools-mcp.html>))
- **Brave** — No: The browser does not provide an API or MCP server for external agents †
- **Aside** ✅ Yes: aside mcp (MCP server, --computer-use), aside repl. Enterprise runs from apps and cron ([docs.aside.com](<https://docs.aside.com/help/developers.md>))

<a id="dev-builtin_pages"></a>

### chrome:// / sid:// style internal diagnostic pages

`dev.builtin_pages`

- **Sid** 🟡 Partial: About 175 sid:// addresses registered. Apart from settings and some diagnostics (system information, graphics, open tabs, preferences, policy), the rest now say Sid has no page for that Chromium address and link to System information, instead of 'live panel unavailable'; Chromium's own WebUI is not routed (2026-12-04, compiled, not run) ([`crates/desktop/src/pages/settings/diagnostics.rs`](../../../crates/desktop/src/pages/settings/diagnostics.rs))
- **sid-browser** ✅ Yes: Internal pages such as sid://version (`apps/macos/Sources/App/Browser/SidPages.swift:17@ff2938f8`)
- **Chrome** ✅ Yes: chrome://flags, gpu, net-export, discards, etc. (chrome://chrome-urls) †
- **Edge** ✅ Yes: edge://flags, edge://edge-urls, and others †
- **Safari** — No: No chrome://-style diagnostic pages (Develop menu and settings substitute) †
- **Firefox** ✅ Yes: about:config, about:processes, about:smartwindowtasks etc. ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: brave:// internal pages † ([brave.com](<https://brave.com/latest/>))
- **Aside** ✅ Yes: Internal pages such as aside://components ([docs.aside.com](<https://docs.aside.com/help/troubleshooting.md>))
