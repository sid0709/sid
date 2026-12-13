# AI and agents

[← Guide](../README.md)

29 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Assistant in a side panel](#ai-sidebar) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Ask about or summarize the current page](#ai-page_qa) | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | ✅ |
| [Use several tabs as context](#ai-multi_tab) | ✅ | 🟡 | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ |
| [Autonomously clicks / types / navigates to finish a task](#ai-agent) | ✅ | ✅ | 🟡 | 🟡 | — | — | 🟡 | ✅ |
| [Several agent tasks at once in background tabs](#ai-parallel) | 🟡 | ✅ | 🟡 | ❔ | — | — | ❔ | ✅ |
| [Asks before sensitive actions; permission controls](#ai-approvals) | ✅ | ✅ | 🟡 | 🟡 | — | 🟡 | 🟡 | ✅ |
| [User can stop, pause or take over](#ai-takeover) | ✅ | ✅ | 🟡 | 🟡 | — | — | 🟡 | ✅ |
| [Agent can pause to ask the user a question](#ai-ask_user) | ✅ | ✅ | 🟡 | 🟡 | — | — | ✅ | ✅ |
| [User picks the model](#ai-model_choice) | ✅ | ✅ | 🟡 | 🟡 | 🟡 | ✅ | ✅ | ✅ |
| [Bring your own API key / provider](#ai-byok) | ✅ | ✅ | — | — | — | 🟡 | ✅ | ✅ |
| [On-device or local model support](#ai-local) | ✅ | — | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ |
| [Rewrite / compose inside text fields](#ai-writing) | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | ✅ | 🟡 |
| [Generate images](#ai-image_gen) | ✅ | ✅ | ✅ | ✅ | 🟡 | — | — | ✅ |
| [Voice input or voice conversation](#ai-voice) | 🟡 | — | ✅ | ✅ | 🟡 | — | 🟡 | ✅ |
| [Remembers facts / preferences across chats](#ai-memory) | ✅ | ✅ | 🟡 | ✅ | 🟡 | 🟡 | ✅ | ✅ |
| [User-managed notes/files the agent can use](#ai-vault) | ✅ | ✅ | 🟡 | — | — | — | — | ✅ |
| [Reusable skills, shortcuts or workflows](#ai-skills) | ✅ | ✅ | 🟡 | 🟡 | 🟡 | ❔ | ✅ | ✅ |
| [Connect MCP servers as tools](#ai-mcp) | ✅ | ✅ | — | — | — | ❔ | ❔ | ✅ |
| [Connectors to Gmail, Calendar etc.](#ai-connected_apps) | 🟡 | ✅ | ✅ | 🟡 | 🟡 | — | — | ✅ |
| [Scheduled or recurring agent tasks](#ai-schedules) | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | — | ✅ |
| [Record a flow and replay it](#ai-record_replay) | 🟡 | 🟡 | 🟡 | — | — | — | — | 🟡 |
| [Select text or circle a region and ask about it](#ai-region_ask) | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ |
| [Ask about pages visited earlier](#ai-history_recall) | 🟡 | — | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | ✅ |
| [Agent fills forms from user's stored info/files](#ai-form_fill) | ✅ | ✅ | 🟡 | 🟡 | — | 🟡 | ❔ | ✅ |
| [Passwords/secrets used by agent without sending them to the model](#ai-secret_handling) | ✅ | ✅ | 🟡 | 🟡 | — | — | ❔ | ✅ |
| [Task history with steps / screenshots](#ai-run_history) | ✅ | ✅ | 🟡 | 🟡 | — | — | 🟡 | ✅ |
| [Answers cite the page text or sources used](#ai-citations) | ✅ | ✅ | 🟡 | ✅ | ❔ | 🟡 | ✅ | ✅ |
| [Start page built around tasks / agent](#ai-start_page) | ✅ | 🟡 | 🟡 | ✅ | — | 🟡 | — | ✅ |
| [User can turn AI features off](#ai-off_switch) | ✅ | — | ✅ | 🟡 | ✅ | ✅ | ✅ | 🟡 |
| **Score** | **90** | **78** | **60** | **57** | **31** | **36** | **55** | **95** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="ai-sidebar"></a>

### Assistant in a side panel

`ai.sidebar`

- **Sid** ✅ Yes: ⌘K agent panel (left/right). Not available in private windows ([`crates/desktop/src/window/popup.rs:213`](../../../crates/desktop/src/window/popup.rs#L213))
- **sid-browser** ✅ Yes: ⌘K agent sidebar (shared web panel). Choose mode, answer depth, autonomy and model; search conversations (`apps/macos/Sources/App/App/SidBrowserApp.swift:207@ff2938f8`, `apps/views/ui/shell/agent.html:154`)
- **Chrome** ✅ Yes: 'Ask Gemini' button: side panel or Pop-out window, Mac menu bar. Includes Korea (18+ list) ([support.google.com](<https://support.google.com/chrome/answer/17140089>))
- **Edge** ✅ Yes: Copilot side panel (simplified with a new icon in 157). The icon can be hidden ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** — No: No Safari-specific AI panel. Used through system Siri AI (Spotlight, Siri app) ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** ✅ Yes: Sidebar chatbot (Claude, ChatGPT, Copilot, Gemini, Le Chat), Smart Window assistant (beta) ([support.mozilla.org](<https://support.mozilla.org/hi-IN/kb/ai-chatbot>))
- **Brave** ✅ Yes: Leo sidebar (persists across tab switches since 1.93) and full page (brave://leo-ai) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Ask Aside side panel (Cmd/Ctrl+E), option to keep the current chat when switching tabs ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="ai-page_qa"></a>

### Ask about or summarize the current page

`ai.page_qa`

- **Sid** ✅ Yes: Summarize and ask about the current tab, right-click 'Ask the Agent About This Page' ([`crates/desktop/src/window/context_page.rs:12`](../../../crates/desktop/src/window/context_page.rs#L12))
- **sid-browser** ✅ Yes: Ask Sid to do something on this page. Answers include source links and sentences read from the page (`apps/views/ui/shell/agent/composer.js:12`, `apps/views/ui/shell/agent/panel.js:83`)
- **Chrome** ✅ Yes: Summarize and ask with the current tab shared by default (can be turned off), option to understand played video and audio ([support.google.com](<https://support.google.com/chrome/answer/16283624>))
- **Edge** ✅ Yes: Summarize, explain, and ask about pages and PDFs, YouTube summaries ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** 🟡 Partial: Reader summary; Siri AI focuses on what is visible on screen. Full-page Ask About Page is 27.3 beta ([macrumors.com](<https://www.macrumors.com/2026/11/16/siri-ai-ask-about-page-safari/>))
- **Firefox** ✅ Yes: Chatbot Summarize (from 159 passes the URL instead of the body text), link summary, Smart Window questions (beta) ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Summarize and ask about the current page, PDFs and Google Docs/Sheets ([brave.com](<https://brave.com/leo/>))
- **Aside** ✅ Yes: Attaches the current page (title and host chip) to the panel, removable. Summarize selected text ([docs.aside.com](<https://docs.aside.com/help/side-panel.md>))

<a id="ai-multi_tab"></a>

### Use several tabs as context

`ai.multi_tab`

- **Sid** ✅ Yes: Select tabs, then Use as Agent Context in the tab menu: the visible text of up to five loaded tabs goes to the agent with the next request as reference, while the run works in the current tab; the answer can say which tab a fact came from (2026-12-04, compiled, not run) ([`crates/desktop/src/window/tab_context.rs`](../../../crates/desktop/src/window/tab_context.rs))
- **sid-browser** 🟡 Partial: The agent opens its own set of task tabs and switches between them to compare. No @attaching user tabs (`crates/core/src/driver/run_tabs.rs:1`, `crates/harness/src/person/skills/browser-tabs/SKILL.md`)
- **Chrome** ✅ Yes: Share up to 10 tabs besides the current one ('Add tabs' or @), compare and synthesize ([support.google.com](<https://support.google.com/chrome/answer/16283624>))
- **Edge** ✅ Yes: Copilot multi-tab reasoning: if allowed, compares and synthesizes open tabs (desktop and mobile) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** 🟡 Partial: 27.3 beta: Siri compares the current page with other open tabs. Not supported in the release version ([mobilesyrup.com](<https://mobilesyrup.com/2026/11/03/safari-ai-actions-vertical-tabs/>))
- **Firefox** 🟡 Partial: In Smart Window (beta, some regions), specify multiple tabs with @ or + to compare ([firefox.com](<https://www.firefox.com/en-US/smart-window/start/>))
- **Brave** ✅ Yes: Use multiple contexts via tab topic focus and @ attachments (bookmarks, history) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Use multiple tabs as context via @ mentions, tab chips and tab group attachments ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-agent"></a>

### Autonomously clicks / types / navigates to finish a task

`ai.agent`

- **Sid** ✅ Yes: Performs click, typing, keys, scroll, drag, file attach and navigation via CDP (sid-harness) ([`crates/desktop/src/sidebar/agent/browser/actions.rs:98`](../../../crates/desktop/src/sidebar/agent/browser/actions.rs#L98))
- **sid-browser** ✅ Yes: Own harness operates the page: plan batch + confirmation, stuck detection, resume, question queue (`crates/harness/README.md`)
- **Chrome** 🟡 Partial: auto browse: US, 18+, English, AI Plus/Pro/Ultra personal accounts, desktop. 12-03 announced Plus for the US and India ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Browse with Copilot (US M365 Premium) merged into Cowork. The Korean page says 'Cowork (preview)' ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>))
- **Safari** — No: No general-purpose web-operating agent. The announced automatic password change agent is also unreleased as of 27.2 ([idownloadblog.com](<https://www.idownloadblog.com/2026/10/05/new-safari-features-ios-macos-27/>))
- **Firefox** — No: No autonomous clicking or browsing agent. Smart Window goes as far as tab organization and form value suggestions (does not submit) ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** 🟡 Partial: AI browsing: early testing that requires enabling brave://flags, separate isolated profile ([brave.com](<https://brave.com/blog/ai-browsing/>))
- **Aside** ✅ Yes: Clicks, types, downloads and navigates sites in logged-in tabs. Reaches desktop apps with Computer Use ([aside.com](<https://aside.com/blog/how-to-use-aside-computer-use>))

<a id="ai-parallel"></a>

### Several agent tasks at once in background tabs

`ai.parallel`

- **Sid** 🟡 Partial: Built, not run: a Runs panel starts agent runs that each own a background tab (three at once, finished runs kept), shows each one's state, current step and elapsed time, and can pause, cancel and open its tab; its approval gate is the one scheduled tasks use, and the engine can park a page out of sight (`prepare_background`). Whether a hidden CEF page keeps painting and takes the agent's clicks needs a run (the owner's agent, WP11, partial, not run, 2026-12-06) ([`crates/desktop/src/window/runs.rs`](../../../crates/desktop/src/window/runs.rs), [`crates/desktop/src/sidebar/events.rs:14`](../../../crates/desktop/src/sidebar/events.rs#L14), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** ✅ Yes: Multiple runs execute concurrently (each in a background tab), `sid batch --parallel 3` (`README.md:58`, `crates/cli/src/main.rs:284`)
- **Chrome** 🟡 Partial: auto browse proceeds in a per-task tab. Gemini Tasks runs up to 15 concurrently (local Chrome/remote browser) ([support.google.com](<https://support.google.com/gemini/answer/17094507>))
- **Edge** ❔ Unknown: Cowork works in hidden tabs. Concurrent parallel execution of browser tasks unconfirmed ([learn.microsoft.com](<https://learn.microsoft.com/en-us/copilot/cowork/cowork-local-browser>))
- **Safari** — No: No parallel agent tasks †
- **Firefox** — No: No parallel agents †
- **Brave** ❔ Unknown: Parallel agents are not in the documentation †
- **Aside** ✅ Yes: Concurrent execution of multiple tasks and subagents, messages between tasks (permission checks), Agent Tabs ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-approvals"></a>

### Asks before sensitive actions; permission controls

`ai.approvals`

- **Sid** ✅ Yes: Choose Read only (reads, scrolls, opens and searches pages; clicks, typing, keys, choices, drags, uploads and connected-app tools are refused; 2026-12-04, compiled, not run), Ask first or Auto; allow button before tool calls and submissions, per-site remembered permission (payment and deletion every time) ([`crates/desktop/src/sidebar/composer/menus.rs:200`](../../../crates/desktop/src/sidebar/composer/menus.rs#L200))
- **sid-browser** ✅ Yes: Sending, payment, posting, deletion and account creation show an Allow this step? card. Ask first/Auto autonomy (`apps/views/ui/shell/agent/panel.js:127`, `crates/harness/README.md:137`)
- **Chrome** 🟡 Partial: Start Task after reviewing the plan. Confirms before sending, modifying data, submitting forms, scheduling, and on financial/health sites (auto browse) ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Confirms before purchases, bookings, sending mail, and deletion; requests supervision on high-risk sites such as banking and mail ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>))
- **Safari** — No: No autonomous tasks, so no dedicated approval system (only general permissions such as notifications) †
- **Firefox** 🟡 Partial: Smart Window: user reviews form values and submits; user chooses access to tabs, history and memories ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** 🟡 Partial: An alignment checker (second model) inspects; approval requested only for risky actions (AI browsing) ([brave.com](<https://brave.com/blog/ai-browsing/>))
- **Aside** ✅ Yes: Read only/Guard (default)/Full, Allow/Ask/Deny. 'Final confirm' for payment and sending is off by default ([aside.com](<https://aside.com/blog/how-to-use-aside>))

<a id="ai-takeover"></a>

### User can stop, pause or take over

`ai.takeover`

- **Sid** ✅ Yes: Stop button; after stopping, operate manually and resume with Continue; add instructions during a run ([`crates/desktop/src/sidebar/view.rs:291`](../../../crates/desktop/src/sidebar/view.rs#L291))
- **sid-browser** ✅ Yes: Panel Stop, tab right-click Stop Agent / Take Over, I’ll finish it·Keep going at limits (`apps/macos/Sources/App/Browser/UI/TabStrip.swift:592@ff2938f8`, `apps/views/ui/shell/agent/panel.js:73`)
- **Chrome** 🟡 Partial: Take over with 'Take over task' on the tab, return with 'Give back task', stop with Stop or by closing the tab ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Stop or take direct control of the tab at any time. Stopping also halts screenshot capture and transmission ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>))
- **Safari** — No: No agent execution at all †
- **Firefox** — No: No autonomous agent, so no pause or takeover function †
- **Brave** 🟡 Partial: Acts in open tabs, so you can watch, inspect the session and pause (AI browsing) ([brave.com](<https://brave.com/blog/ai-browsing/>))
- **Aside** ✅ Yes: Stop/Escape, selecting an agent tab lets a person take over, Steer/Queue follow-up instructions ([docs.aside.com](<https://docs.aside.com/help/tasks.md>))

<a id="ai-ask_user"></a>

### Agent can pause to ask the user a question

`ai.ask_user`

- **Sid** ✅ Yes: Question cards with choices and input fields, Yes/No, Skip. Waits up to 15 minutes for an answer ([`crates/desktop/src/sidebar/ask/cards.rs:158`](../../../crates/desktop/src/sidebar/ask/cards.rs#L158))
- **sid-browser** ✅ Yes: Question cards with choices and input fields. Other work continues, waits if blocked. A hand card for handling it yourself (`apps/views/ui/shell/agent/panel.js:144`)
- **Chrome** 🟡 Partial: Raises a notification and waits for the user's turn at login, payment confirmation, terms agreement, and account creation ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Cowork asks for needed information in chat and hands over logins, MFA, and CAPTCHAs by bringing up the tab ([learn.microsoft.com](<https://learn.microsoft.com/en-us/copilot/cowork/cowork-local-browser>))
- **Safari** — No: No agent ask-back flow †
- **Firefox** — No: No agent ask-back flow †
- **Brave** ✅ Yes: When a task needs confirmation, asks back with a list of choices (1.99.55) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Pauses and resumes with question cards (multi-select, free input) and approval cards, sends notifications ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-model_choice"></a>

### User picks the model

`ai.model_choice`

- **Sid** ✅ Yes: Settings > You and the Agent: separate driving, planning, quick, deep, image, summary, check and search models, selectable in the panel ([`crates/desktop/src/pages/settings/agent.rs:18`](../../../crates/desktop/src/pages/settings/agent.rs#L18))
- **sid-browser** ✅ Yes: Searchable OpenRouter model selection (separately for driving, planning, quick/deep, summary, image and search models) (`apps/views/ui/shell/agent/models.js:14`, `apps/views/ui/shell/settings/agent.js:98`)
- **Chrome** 🟡 Partial: Switch Gemini models by clicking the model name in the input box (Google models only) ([support.google.com](<https://support.google.com/chrome/answer/16283624>))
- **Edge** 🟡 Partial: Limited to choosing a Copilot conversation mode. No free choice of third-party models †
- **Safari** 🟡 Partial: No model selection in Safari. Only the system ChatGPT extension or so; opening to third-party models is unreleased ([macrumors.com](<https://macrumors.com/2026/09/14/siri-can-be-swapped-out-for-chatgpt-claude>))
- **Firefox** ✅ Yes: Switch sidebar chatbot provider; Smart Window model selection (Gemini, Qwen, Mistral etc., beta) ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Brave** ✅ Yes: Auto or manual selection. Free and Premium models are distinguished ([en.wikipedia.org](<https://en.wikipedia.org/wiki/Brave_Leo>))
- **Aside** ✅ Yes: Select model and thinking effort per task. Includes Ultrabrowse (Pro and above) ([docs.aside.com](<https://docs.aside.com/help/ai.md>))

<a id="ai-byok"></a>

### Bring your own API key / provider

`ai.byok`

- **Sid** ✅ Yes: OpenRouter or OpenAI key, or a Claude or ChatGPT plan used through the person's own signed-in `claude` or `codex` program (Settings > You and the Agent > Claude or ChatGPT plan; Sid never holds the plan's token). Without one, the panel shows a key card ([`crates/desktop/src/sidebar/key_card.rs:57`](../../../crates/desktop/src/sidebar/key_card.rs#L57), [`crates/desktop/src/agent_settings/subscription.rs`](../../../crates/desktop/src/agent_settings/subscription.rs))
- **sid-browser** ✅ Yes: OpenRouter key first, otherwise OpenAI key. Stored in the app data .env (required) (`crates/runner/src/main.rs:162`, `apps/views/ui/shell/settings/agent.js:67`)
- **Chrome** — No: Cannot connect user API keys or third-party models †
- **Edge** — No: No connection of user API keys †
- **Safari** — No: No way to enter an API key †
- **Firefox** 🟡 Partial: Smart Window Custom model: OpenAI-compatible address, model ID and key (OpenRouter, Ollama). Beta ([support.mozilla.org](<https://support.mozilla.org/kb/smart-window-byom>))
- **Brave** ✅ Yes: Bring Your Own Model: local/remote models and third-party APIs, tool support (1.90) ([brave.com](<https://brave.com/leo/>))
- **Aside** ✅ Yes: ChatGPT, Claude, Copilot, Grok subscription OAuth; API keys for Anthropic, OpenAI, OpenRouter, etc. ([docs.aside.com](<https://docs.aside.com/help/ai.md>))

<a id="ai-local"></a>

### On-device or local model support

`ai.local`

- **Sid** ✅ Yes: Settings > Agent > Model server: an OpenAI-compatible server of the person's own (Ollama, LM Studio, llama.cpp) takes every model call, with the models named in the agent settings (names like `llama3.2` or `qwen2.5:7b`), and nothing goes to OpenRouter or OpenAI; an optional key comes from `SID_LOCAL_MODEL_KEY`. OpenRouter-only features (web search through Sonar, routing) are off then (2026-12-04, compiled, not run) ([`crates/desktop/src/agent_settings/provider.rs`](../../../crates/desktop/src/agent_settings/provider.rs))
- **sid-browser** — No: No local model setting (only the SID_OPENROUTER_URL environment variable for testing) (`crates/runner/src/main.rs:139`)
- **Chrome** 🟡 Partial: Built-in Gemini Nano: scam detection and Prompt API for the web (148 stable). Chat runs in the cloud, 'On-device AI' can be turned off ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **Edge** 🟡 Partial: Built-in small model Aion Instruct (November, replaces Phi-4-mini), Prompt API in origin trial. Chat runs in the cloud ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/19/hybrid-intelligence-on-the-web-introducing-aion-instruct-and-prompt-api-in-microsoft-edge/>))
- **Safari** ✅ Yes: Apple on-device models (+Private Cloud Compute). Tab topic classification is processed on device ([engadget.com](<https://engadget.com/2244143/how-to-organize-group-safari-tabs-macos-27/>))
- **Firefox** ✅ Yes: On-device translation, PDF alt text, tab groups, link summary etc.; connects to local servers such as Ollama ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/firefox-ai-controls>))
- **Brave** ✅ Yes: Automatic discovery of Ollama models via BYOM (1.87) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Ollama (localhost:11434) and LM Studio (1234). Requires a model that supports tool calling ([docs.aside.com](<https://docs.aside.com/help/ai.md>))

<a id="ai-writing"></a>

### Rewrite / compose inside text fields

`ai.writing`

- **Sid** ✅ Yes: Right-click on words selected in a text field > Rewrite Selection with Sid sends them through the Lasso path with a rewrite prompt. The answer shows in the agent panel and is copied, so pasting replaces the selection; it is not typed into the field (2026-12-06, compiled, not run) ([`crates/desktop/src/sidebar/selection.rs`](../../../crates/desktop/src/sidebar/selection.rs), [`crates/desktop/src/chrome/popup/native/page.rs`](../../../crates/desktop/src/chrome/popup/native/page.rs))
- **sid-browser** 🟡 Partial: No rewrite menu for input fields. Drafts are written with the agent and skills (draft-preview, gmail) (`crates/harness/src/person/skills/draft-preview`)
- **Chrome** 🟡 Partial: Right-click input field 'Help me write' (experimental, English and US at launch, 2026 changes unconfirmed) + drafting in the Gemini panel ([support.google.com](<https://support.google.com/chrome/answer/14582048>))
- **Edge** 🟡 Partial: Writing assistant: drafting, rewriting, and tone adjustment while typing (the May announcement was US only). Preview for business use ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** ✅ Yes: Use system Writing Tools/Write with Siri in web input fields (supports Korean) ([apple.com](<https://www.apple.com/macos/feature-availability/>))
- **Firefox** 🟡 Partial: Send selected text to the chatbot to request proofreading or explanation. No inline writing helper in input fields †
- **Brave** ✅ Yes: Write and refine text. Default Skills (/improve, etc.), right-click selected text in the input box ([brave.com](<https://brave.com/blog/leo-skills/>))
- **Aside** 🟡 Partial: Custom prompts and text replacement for selection/Lasso shortcuts. No mention of a dedicated writing UI ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="ai-image_gen"></a>

### Generate images

`ai.image_gen`

- **Sid** ✅ Yes: With an image model set in Settings > Agent, asking for a picture draws it: through OpenRouter (a model with image output) or OpenAI's images API (an OpenAI key or a server of the person's own, e.g. gpt-image-1); it is saved in Downloads and shown in the chat (2026-12-04, compiled, not run) ([`crates/desktop/src/sidebar/agent/pictures.rs`](../../../crates/desktop/src/sidebar/agent/pictures.rs))
- **sid-browser** ✅ Yes: Calls an image generation model, saves the result to Downloads and offers Show in Finder (`crates/runner/src/image.rs`, `apps/views/ui/shell/agent/panel.js:99`)
- **Chrome** ✅ Yes: Nano Banana in the Gemini panel: transform or generate page images by prompt without downloading them (supported countries) ([9to5google.com](<https://9to5google.com/2026/04/20/gemini-chrome-more-countries/>))
- **Edge** ✅ Yes: Image generation with Copilot Image Creator (also included on the Korean introduction page) ([explore.microsoft.com](<https://explore.microsoft.com/ko-kr/edge/copilot>))
- **Safari** 🟡 Partial: Not a Safari feature. Use system Image Playground separately †
- **Firefox** — No: No browser feature (only inside external chatbot services) †
- **Brave** — No: Leo has no image generation feature †
- **Aside** ✅ Yes: Image generation and editing in chat (GPT Image 2.6, etc.) ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-voice"></a>

### Voice input or voice conversation

`ai.voice`

- **Sid** 🟡 Partial: Built, not run: a microphone button in the agent panel's composer (not in private windows or with AI off) dictates into the box, on macOS through the Speech framework and `AVAudioEngine`, on Windows through WinRT speech recognition, which needs a packaged app's identity; the language follows Sid's language and the button is hidden on Linux. Permission prompts and recognition were never run (the owner's agent, WP9, partial, not run, 2026-12-06). The Full Agent's microphone button still shows only in the demo ([`crates/desktop/src/sidebar/composer/voice.rs`](../../../crates/desktop/src/sidebar/composer/voice.rs), [`crates/desktop/src/speech.rs`](../../../crates/desktop/src/speech.rs), [`crates/platform-windows/src/speech.rs`](../../../crates/platform-windows/src/speech.rs), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** — No: No voice input or conversation (only macOS dictation as ordinary input)
- **Chrome** ✅ Yes: Gemini 'Live' voice conversation (18+), microphone input in AI Mode ([support.google.com](<https://support.google.com/chrome/answer/16283624>))
- **Edge** ✅ Yes: Copilot Voice and Vision: with permission, voice conversation while viewing the screen (markets where Copilot is offered) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** 🟡 Partial: Not Safari-specific. Uses Siri AI voice and dictation (Siri AI Korean from 27.2, beta) ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** — No: No AI voice conversation. On-device speech recognition in 160 is an API for websites ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** 🟡 Partial: Leo on iOS is voice-to-text. Voice conversation on desktop not confirmed (on-device WebSpeech is for the web) ([brave.com](<https://brave.com/leo/>))
- **Aside** ✅ Yes: Voice dictation (Grok Voice Transcribe 2.0), Telegram voice memo transcription ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-memory"></a>

### Remembers facts / preferences across chats

`ai.memory`

- **Sid** ✅ Yes: Saves answered personal information and suggested answers to vault Answers for use in the next run (saving is optional) ([`crates/desktop/src/sidebar/ask.rs:175`](../../../crates/desktop/src/sidebar/ask.rs#L175))
- **sid-browser** ✅ Yes: Saves your information and approved answers, passes per-site learning notes to the next run, continues conversations (`crates/runner/src/notes.rs:1`, `crates/harness/src/person/profile.rs:1`)
- **Chrome** 🟡 Partial: Gemini Memory (references past chats, can be turned off). Personal Intelligence in Canada, India, New Zealand, and the US ([support.google.com](<https://support.google.com/chrome/answer/16988996>))
- **Edge** ✅ Yes: Copilot long-term memory (references past chats), personalization from browsing history if allowed ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** 🟡 Partial: System Siri AI remembers past conversations (27.2, beta), Excluded Apps setting ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** 🟡 Partial: Smart Window Memories (optional): generated from chats and history, stored locally, delete individually or all ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/smart-window-memories>))
- **Brave** ✅ Yes: Remembers preferences across chats through Memories and personalization settings ([brave.com](<https://brave.com/leo/>))
- **Aside** ✅ Yes: Markdown memory (on by default). Edit and history in Settings > Memory, retention never/30/90 days ([docs.aside.com](<https://docs.aside.com/help/memory.md>))

<a id="ai-vault"></a>

### User-managed notes/files the agent can use

`ai.vault`

- **Sid** ✅ Yes: Per-profile Memory Vault: notes, files, folders, private notes, lock, model writes file notes (Analyze) ([`crates/desktop/src/pages/settings/vault.rs`](../../../crates/desktop/src/pages/settings/vault.rs))
- **sid-browser** ✅ Yes: Memory Vault: notes, files (automatic memo analysis), details (per-item policy). Settings > Memory Vault (`crates/core/src/vault/mod.rs:1`, `apps/views/ui/shell/settings/vault.js:1`)
- **Chrome** 🟡 Partial: No dedicated library. Attach reference files to skills, use material from connected apps (Drive, Keep) ([support.google.com](<https://support.google.com/chrome/answer/16988996>))
- **Edge** — No: No in-browser library for saved material (Collections and Drop retired) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** — No: No material library for agents †
- **Firefox** — No: No material library for AI †
- **Brave** — No: No user-managed AI material library (only per-conversation file attachments) †
- **Aside** ✅ Yes: Projects: source files, AGENTS.md instructions, local working folder, project memory ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-skills"></a>

### Reusable skills, shortcuts or workflows

`ai.skills`

- **Sid** ✅ Yes: Settings > Plugins: built-in skills + SKILL.md import, enable/disable ([`crates/desktop/src/pages/settings/plugins.rs:5`](../../../crates/desktop/src/pages/settings/plugins.rs#L5))
- **sid-browser** ✅ Yes: Manage built-in skills (20-odd such as gmail, docs, sheets, pdf, captcha) and plugins (`crates/harness/src/person/skills`, `apps/views/ui/shell/plugins.js`)
- **Chrome** 🟡 Partial: chrome://skills: create through chat, run with '/' or +, applied automatically in relevant chats. en-US condition at launch (availability in Korea unconfirmed) ([support.google.com](<https://support.google.com/chrome/answer/16988996>))
- **Edge** 🟡 Partial: Copilot Cowork skills for business (M365 Copilot). A recorder preview is announced for year end ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>))
- **Safari** 🟡 Partial: No browser skills. Describe an Extension and Describe a Shortcut in Shortcuts substitute ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** ❔ Unknown: Apart from /watch, user-defined skills or saved prompts could not be confirmed ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** ✅ Yes: Skills: '/' shortcuts, Save as skill from a conversation, built-in /summarize, etc. (1.85) ([brave.com](<https://brave.com/blog/leo-skills/>))
- **Aside** ✅ Yes: Skills (built-in skill creator, / invocation), save completed tasks to My Skills ([aside.com](<https://aside.com/blog/how-to-use-aside-computer-use>))

<a id="ai-mcp"></a>

### Connect MCP servers as tools

`ai.mcp`

- **Sid** ✅ Yes: Add HTTP (bearer)/stdio MCP servers and provide tools of enabled servers to the agent (allowed per call) ([`crates/desktop/src/sidebar/agent/tools.rs:63`](../../../crates/desktop/src/sidebar/agent/tools.rs#L63))
- **sid-browser** ✅ Yes: Connects apps as an MCP client (stdio/web, OAuth), and conversely also provides a `sid mcp` server (`crates/connect/src/mcp/mod.rs`, `crates/cli/src/main.rs:325`)
- **Chrome** — No: No feature for users to connect MCP servers to Gemini in Chrome. WebMCP is an experiment for sites (149~) ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **Edge** — No: No setting for connecting a user's MCP server to Copilot in Edge confirmed †
- **Safari** — No: Does not use external MCP servers as tools (only provides the reverse direction, Safari MCP server) ([webkit.org](<https://webkit.org/?p=18136>))
- **Firefox** ❔ Unknown: Smart Window MCP server connection not found in official sources (only third-party MCP extensions confirmed) ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-smart-window/>))
- **Brave** ❔ Unknown: Only press reports that WebMCP (sites providing tools) is being tested. MCP server connection feature not confirmed ([piunikaweb.com](<https://piunikaweb.com/2026/08/28/brave-update-hide-vertical-tabs-button-news-sidebar/>))
- **Aside** ✅ Yes: Plugins & MCPs settings: stdio and authenticated HTTP connectors, OAuth starts automatically when needed ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-connected_apps"></a>

### Connectors to Gmail, Calendar etc.

`ai.connected_apps`

- **Sid** 🟡 Partial: Only reads the latest 5 Gmail messages and Calendar events. Requires an OAuth client from environment variables ([`crates/desktop/src/services/google.rs:101`](../../../crates/desktop/src/services/google.rs#L101))
- **sid-browser** ✅ Yes: Gmail and Google Calendar connection (OAuth) and an MCP catalog (`apps/views/ui/shell/connected-apps.js`, `crates/connect/catalog.json`)
- **Chrome** ✅ Yes: Connected Apps: Gmail, Calendar, Docs, Drive, Keep, Tasks, Photos, YouTube, Search services ([support.google.com](<https://support.google.com/chrome/answer/16988996>))
- **Edge** 🟡 Partial: Copilot connectors: OneDrive, Outlook, Google Drive, Gmail, calendar, contacts. Scope within the Edge panel unconfirmed ([support.microsoft.com](<https://support.microsoft.com/en-us/microsoft-copilot/connecting-microsoft-copilot-to-other-services>))
- **Safari** 🟡 Partial: Siri AI uses system data such as Mail, Messages and Calendar (not a Safari connector) ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** — No: No mail or calendar connectors †
- **Brave** — No: No Gmail or Calendar connectors (only reads open Docs/Sheets) †
- **Aside** ✅ Yes: Works directly with logged-in sessions. Slack and Notion authentication, Slack/Telegram/Discord Channels ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-schedules"></a>

### Scheduled or recurring agent tasks

`ai.schedules`

- **Sid** 🟡 Partial: Built, not run: Settings > You and the Agent > Scheduled tasks adds a task with a prompt, the sites it may use and a time (once, daily, weekdays or chosen days); a five-second timer starts it without opening a window, in a tab opened behind the one in front. A run is cautious: its own chat, no connected app, MCP tool, vault, file or remembered grant, at most 40 steps, 15 minutes and 600,000 tokens, and it stops when the page leaves the task's sites. Only waiting, scrolling, hovering, reading, going back and plain link clicks run alone; every other click, typing, keys, choosing, dragging and uploading waits for the owner (a notification, then Allow once, Skip or Stop the task). A run more than 10 minutes late is reported as missed and never replayed. Whether a page parked out of sight takes clicks needs a run (68 tests, 2026-12-06) ([`crates/browser-core/src/schedule/`](../../../crates/browser-core/src/schedule/), [`crates/desktop/src/app/schedules.rs`](../../../crates/desktop/src/app/schedules.rs), [`crates/desktop/src/sidebar/agent/scheduled.rs`](../../../crates/desktop/src/sidebar/agent/scheduled.rs), [`progress/G2.md`](../progress/G2.md))
- **sid-browser** 🟡 Partial: `sid routine add --every/--cron` (CLI only), results notified via macOS/slack/webhook (`crates/cli/src/main.rs:313`, `crates/cli/src/main.rs:314`)
- **Chrome** 🟡 Partial: Scheduled and event-triggered runs in Gemini 'Tasks' (formerly Spark) use desktop Chrome auto browse. EEA, UK, etc. excluded ([support.google.com](<https://support.google.com/gemini/answer/17094507>))
- **Edge** 🟡 Partial: Copilot Tasks scheduled and recurring runs (M365 subscription, moving to Cowork). Edge has no scheduling feature of its own ([support.microsoft.com](<https://support.microsoft.com/en-us/microsoft-365-copilot/using-copilot-tasks>))
- **Safari** 🟡 Partial: Notify Me: checks for a described change from hourly to monthly and notifies. Not a general scheduled task ([9to5mac.com](<https://9to5mac.com/2026/09/28/macos-27-how-to-use-the-new-notify-me-feature-in-safari/>))
- **Firefox** 🟡 Partial: /watch: checks up to 5 pages daily or weekly (while the browser is running), 15 tasks. US and Canada, English ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** — No: No scheduled or recurring agent tasks †
- **Aside** ✅ Yes: Routines: cron (new task) and heartbeat (resume chat). 3 on Free; computer and app must be on ([docs.aside.com](<https://docs.aside.com/help/automation.md>))

<a id="ai-record_replay"></a>

### Record a flow and replay it

`ai.record_replay`

- **Sid** 🟡 Partial: Built, not run: Page menu > Record Steps records clicks, typing, choices, scrolls, waits and keys as a named routine, each control kept by role, name, text and CSS; text typed into a password, card, one-time-code or PIN field is never kept (the step says `secret` and replay asks the person to type it). Replay is in front of the person: it outlines each control and clicks with real mouse input, waits at a payment, sign-in, deletion or send step until the person presses it, and hands the rest to the agent if a step cannot be done. Settings > You and the Agent > Recorded routines replays, renames, deletes, exports (JSON with no secret) and imports routines, and turns one into a prompt. A click that unloads the page before the next look may be recorded as a step of its own; no recording inside iframes (20 tests, 2026-12-06) ([`crates/browser-core/src/routine.rs`](../../../crates/browser-core/src/routine.rs), [`crates/engine-cef/src/automation/record.js`](../../../crates/engine-cef/src/automation/record.js), [`crates/desktop/src/window/routines.rs`](../../../crates/desktop/src/window/routines.rs), [`progress/G2.md`](../progress/G2.md))
- **sid-browser** 🟡 Partial: `sid flow record/run --repair`, create a flow from a run. CLI only (`crates/cli/src/main.rs:311`)
- **Chrome** 🟡 Partial: No AI recording feature. Record and replay flows in the DevTools Recorder panel (for developers) †
- **Edge** — No: Skills recorder (record once, get a Cowork skill) is at the announced 'preview by year end' stage ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/11/17/edge-for-business-ignite-2026-innovations/>))
- **Safari** — No: No task recording or replay †
- **Firefox** — No: No task recording or replay †
- **Brave** — No: No task recording and replay †
- **Aside** 🟡 Partial: Save a finished task as a Skill for reuse. No mention of recording and replaying user actions ([aside.com](<https://aside.com/blog/how-to-use-aside-computer-use>))

<a id="ai-region_ask"></a>

### Select text or circle a region and ask about it

`ai.region_ask`

- **Sid** ✅ Yes: Lasso: a dot beside the selection, ⌥ twice, ⇧⌘L (area) or ⇧⌘E (text) to request summary, translation, code copy or picture description ([`crates/desktop/src/window/lasso.rs:18`](../../../crates/desktop/src/window/lasso.rs#L18))
- **sid-browser** ✅ Yes: Lasso: dot appearing after selection or drawing a circle → summary, translation, code copy, image search, question (`crates/core/src/lasso/shortcuts.rs:61`, `apps/macos/Sources/App/Lasso/Lasso.swift:102@ff2938f8`)
- **Chrome** ✅ Yes: Ask about a Lens area selection, right-click 'Ask Gemini'. 'Select Content' is marked Coming soon ([google.com](<https://www.google.com/chrome/ai-innovations/>))
- **Edge** ✅ Yes: Ask Copilot / Summarize / Explain on selections and PDFs ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Visual Intelligence (⇧⌘Space) selects a screen region to ask Siri or act (supported devices) ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** 🟡 Partial: Right-click selected text to ask the chatbot. No screen region selection questions †
- **Brave** ✅ Yes: Right-click selected text > Brave Leo (summarize, explain, etc.) †
- **Aside** ✅ Yes: Lasso/text selection → Summarize, Copy code, Search image, custom prompt ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="ai-history_recall"></a>

### Ask about pages visited earlier

`ai.history_recall`

- **Sid** 🟡 Partial: The History page's "Ask Sid about your history" card (see Ask or search history in natural language) answers about pages visited earlier from their titles, addresses and days. From what the pages said it can answer only when the opt-in local text index is on (Settings > History, off by default, bounded excerpts; the owner's agent, WP15, partial, not run); that index is a decision about what Sid stores about a person's reading (2026-12-06, built, not run) ([`crates/browser-core/src/history_digest.rs`](../../../crates/browser-core/src/history_digest.rs), [`crates/desktop/src/history_index.rs`](../../../crates/desktop/src/history_index.rs), [`crates/desktop/src/pages/settings/library.rs`](../../../crates/desktop/src/pages/settings/library.rs))
- **sid-browser** — No: Cannot ask about previously visited pages (the agent cannot read history). Diary is a task record (`crates/harness/src/person/skills/browser-tabs/SKILL.md`, `crates/core/src/diary.rs:1`)
- **Chrome** 🟡 Partial: Ask Ask Gemini something like 'the ○○ I saw last time' to find it in history (not possible in Live conversations) ([support.google.com](<https://support.google.com/chrome/answer/16716225>))
- **Edge** 🟡 Partial: Copilot finds pages viewed a few days ago. The Korean introduction page marks Journeys as 'coming soon' ([explore.microsoft.com](<https://explore.microsoft.com/ko-kr/edge/copilot>))
- **Safari** 🟡 Partial: From 27.2, Siri AI (beta) uses Safari history and Reading List as sources ([support.apple.com](<https://support.apple.com/127257>))
- **Firefox** 🟡 Partial: Smart Window references visit history the user explicitly requests (beta, some regions) ([support.mozilla.org](<https://support.mozilla.org/en-US/kb/smart-window>))
- **Brave** 🟡 Partial: Attach history entries with @ and ask questions. Not a natural-language search over the whole history ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Search of browsing history and Memory, Context Awareness activity summaries (off by default) ([aside.com](<https://aside.com/blog/how-to-use-aside>))

<a id="ai-form_fill"></a>

### Agent fills forms from user's stored info/files

`ai.form_fill`

- **Sid** ✅ Yes: Fills forms and attaches files using vault information and files; missing values are asked with a question card ([`crates/desktop/src/sidebar/agent/browser/vault.rs:101`](../../../crates/desktop/src/sidebar/agent/browser/vault.rs#L101))
- **sid-browser** ✅ Yes: Fills forms with Vault and profile information; asks for unknown values and offers to save (`crates/harness/src/person/profile.rs:1`, `apps/views/ui/shell/agent/panel.js:171`)
- **Chrome** 🟡 Partial: auto browse fills in forms. 'Suggested by Gemini' autofill suggests Gmail information (US, from October) ([9to5google.com](<https://9to5google.com/2026/10/28/chrome-autofill-gemini/>))
- **Edge** 🟡 Partial: Browse with Copilot fills in forms. It cannot access saved passwords, autofill, or Wallet ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>))
- **Safari** — No: No AI form filling (only contact and card AutoFill) †
- **Firefox** 🟡 Partial: Smart Window 'Fill from sources': suggests text fields from information in chosen tabs (US and Canada English beta) ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** ❔ Unknown: AI browsing uses an empty isolated profile, so automatic use of user information is not confirmed †
- **Aside** ✅ Yes: The agent fills forms using Vault login, identity and card items and files ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-secret_handling"></a>

### Passwords/secrets used by agent without sending them to the model

`ai.secret_handling`

- **Sid** ✅ Yes: Private values are specified only by key for input and erased from screen observations and results. Values are not passed to the model ([`crates/desktop/src/sidebar/agent/browser/actions.rs:297`](../../../crates/desktop/src/sidebar/agent/browser/actions.rs#L297))
- **sid-browser** ✅ Yes: For sensitive, ask and never items the model gets only key and label. The runner types the value directly; passwords are typed by the app (`crates/harness/src/person/vault.rs:1`)
- **Chrome** 🟡 Partial: If allowed, signs in using Password Manager, but passwords are not shared with Gemini. Manage the list of allowed sites ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Does not use saved passwords; the user enters logins and MFA directly. Credentials stay on the device ([learn.microsoft.com](<https://learn.microsoft.com/en-us/copilot/cowork/cowork-local-browser>))
- **Safari** — No: No secret handling for agents. Automatic password change is not yet released ([macworld.com](<https://www.macworld.com/article/671123/should-i-install-macos-beta-latest-version.html>))
- **Firefox** — No: No feature to enter passwords on the user's behalf (saved autofill values stay on device without AI) ([firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>))
- **Brave** ❔ Unknown: A feature for storing secrets for the agent and entering them without exposure is not confirmed †
- **Aside** ✅ Yes: Vault fills passwords and OTPs without giving them to the model. URL check. Access policy default is Always allow ([docs.aside.com](<https://docs.aside.com/help/passwords.md>))

<a id="ai-run_history"></a>

### Task history with steps / screenshots

`ai.run_history`

- **Sid** ✅ Yes: Diary: runs by date (type, status, duration), and Steps and screens of each run (sid://settings/system/runs): the kept runs, newest first, each with its task and, on its own page, every step (status, what the model said, its actions) beside a thumbnail of the screen it saw, and the screen the run ended on. The owner's first try (2026-12-11) failed without a note; since 1.30.1 the list leaves out run folders that kept no steps (one-go answers, runs that ended before step 1) and says how many, the likely cause (2026-12-04 and 2026-12-11, built, not run) ([`crates/desktop/src/pages/settings/runs.rs`](../../../crates/desktop/src/pages/settings/runs.rs))
- **sid-browser** ✅ Yes: Conversation history and step collapsing, Diary by date, `sid runs show --trace` (`crates/core/src/diary.rs:1`, `crates/cli/src/main.rs:283`)
- **Chrome** 🟡 Partial: Gemini chat history + task icons in Chrome history for visited sites. Step-by-step screenshot logs unconfirmed ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** 🟡 Partial: Prompts, responses, and task records remain in chat history, and screenshots are retained for up to 30 days ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>))
- **Safari** — No: No task step or screen log †
- **Firefox** — No: There is a watch task list (Tasks), but no agent step or screen log ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** 🟡 Partial: AI browsing session logs can be reviewed and deleted; step-by-step screenshot records not confirmed ([brave.com](<https://brave.com/blog/ai-browsing/>))
- **Aside** ✅ Yes: Task details: grouped tool calls, screenshots, changed file previews, local transcript ([docs.aside.com](<https://docs.aside.com/help/tasks.md>))

<a id="ai-citations"></a>

### Answers cite the page text or sources used

`ai.citations`

- **Sid** ✅ Yes: Answers list their sources under them as links: the web pages a panel run went to (newest first, named by tab title or host), or the page a picked part came from; web search drafts show source links and 'Checked on the page'. No inline quote markers (2026-12-04, compiled, not run) ([`crates/desktop/src/sidebar/sources.rs`](../../../crates/desktop/src/sidebar/sources.rs), [`crates/desktop/src/sidebar/draft.rs:124`](../../../crates/desktop/src/sidebar/draft.rs#L124))
- **sid-browser** ✅ Yes: Answer cards show source page links and a Read from the page quote list, and mark items that could not be verified (`apps/views/ui/shell/agent/panel.js:80`)
- **Chrome** 🟡 Partial: AI Mode provides web source links that open in a side view when clicked. Source attribution in the Gemini panel is limited ([blog.google](<https://blog.google/products-and-platforms/products/search/ai-mode-chrome/>))
- **Edge** ✅ Yes: Web source links shown in Copilot answers †
- **Safari** ❔ Unknown: Could not confirm whether Siri AI and summary answers show page evidence †
- **Firefox** 🟡 Partial: Inline sources in Smart Window web answers (Exa search). Beta regions only ([firefox.com](<https://www.firefox.com/en-US/firefox/155.0/releasenotes/>))
- **Brave** ✅ Yes: Brave Search-based answers include sources; copying an answer includes URLs (1.88) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Citation chips/badges in answers, quoted text in a popover, copy as Markdown links ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="ai-start_page"></a>

### Start page built around tasks / agent

`ai.start_page`

- **Sid** ✅ Yes: An option, off by default: Settings > Start page > Ask the agent (also in the start page's own options) adds an Ask button under the start page's search box, which sends the typed text to the agent panel, or opens the panel when nothing is typed. Not in private windows or with AI off. The Full Agent screen (missions, activity) is still opened from the toolbar Agent button (2026-12-06, compiled, not run) ([`crates/desktop/src/viewport/start_page.rs`](../../../crates/desktop/src/viewport/start_page.rs), [`crates/desktop/src/window/suggestions.rs`](../../../crates/desktop/src/window/suggestions.rs))
- **sid-browser** 🟡 Partial: The new tab start page is search-centered. ⇧⌘K Sid mode is the AI-centered screen (missions, Today) (`apps/macos/Sources/App/App/SidBrowserApp.swift:211@ff2938f8`, `apps/views/ui/pages/sid/index.html`)
- **Chrome** 🟡 Partial: AI Mode search box on the new tab (tabs, PDFs, and images via +, Canvas). Not a task-centered home ([blog.google](<https://blog.google/products-and-platforms/products/search/ai-mode-chrome/>))
- **Edge** ✅ Yes: Copilot new tab: unified box for search, chat, and navigation, plus suggested actions ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** — No: Start Page centers on favorites and suggestions. Not an agent start screen ([support.apple.com](<https://support.apple.com/guide/safari/customize-your-start-page-ibrw01514823/27.0/mac/27>))
- **Firefox** 🟡 Partial: Smart Window's new tab centers on the assistant and input box (beta, some regions) ([firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>))
- **Brave** — No: New tab centers on search and widgets (Ask Brave search); no agent task home †
- **Aside** ✅ Yes: The new tab serves as both Search and Ask, showing chat and routine badges and task previews ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))

<a id="ai-off_switch"></a>

### User can turn AI features off

`ai.off_switch`

- **Sid** ✅ Yes: Settings > You and the Agent > Use AI features turns every AI feature of the profile off: the agent panel, Full Agent, Lasso, Group Tabs with AI and Ask in the address bar hide, a run stops, and no model is called. The same section shows each feature's state, the agent's permission and whether a key is set (2026-12-04, compiled, not run) ([`crates/desktop/src/pages/settings/ai_features.rs`](../../../crates/desktop/src/pages/settings/ai_features.rs), [`crates/desktop/src/window/ai_switch.rs`](../../../crates/desktop/src/window/ai_switch.rs))
- **sid-browser** — No: No switch to turn off AI entirely. Without a key set, no model calls and the sidebar is hidden (`apps/macos/Sources/App/Agent/AgentPageHost.swift:29@ff2938f8`)
- **Chrome** ✅ Yes: Turn off Gemini and auto browse in Settings > AI innovations, hide the AI Mode button, turn off System > On-device AI ([pcworld.com](<https://www.pcworld.com/article/3132803/chrome-silently-downloads-a-4gb-ai-model-heres-how-to-remove-it.html>))
- **Edge** 🟡 Partial: Settings > Copilot and AI to turn off features individually and hide icons. No single switch for everything ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Turn off Apple Intelligence in System Settings; Tabs > Organize Tabs can be turned off ([support.apple.com](<https://support.apple.com/guide/safari/ibrw1045/mac>))
- **Firefox** ✅ Yes: Settings > AI Controls > Block AI enhancements (including future features), per-feature state selection ([firefox.com](<https://www.firefox.com/en-US/blog/how-to-use-ai-controls/>))
- **Brave** ✅ Yes: AI features are optional and can be hidden in settings. Origin removes Leo itself ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** 🟡 Partial: Individual toggles for Memory, Context Awareness, Lasso, Computer Use. No mention of turning off all AI ([docs.aside.com](<https://docs.aside.com/help/browser-basics.md>))
