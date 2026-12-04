# Know-how and user-friendly ideas

[← Guide](README.md)

## 20 picks for Sid

From the researched know-how, items that fit Sid were selected with how to apply them. The full list is below.

### 1. Turn off all AI + per-feature status

- **From:** Firefox AI Controls
- **Why it is convenient:** People who do not want AI need not find and turn off new settings with every update.
- **How it works:** One switch blocks current and future AI features and even promotional popups, and each feature is set to Blocked, Available or Enabled.
- **Applying it to Sid:** Put a full off switch at the top of settings and manage panel, Lasso and Vault memo writing each by status.

### 2. Per-task permission modes, Deny always takes precedence

- **From:** Aside
- **Why it is convenient:** Beginners pick just one mode, and experienced users tune with rules.
- **How it works:** Choose Read only, Guard (default) or Full access per task, and keep tool rules Allow, Ask and Deny separately.
- **Applying it to Sid:** Layer per-task modes on top of the current per-site permission.

### 3. Confirmation card only at irreversible moments

- **From:** Aside Final confirm, Edge approval card
- **Why it is convenient:** Delegate most of it and look only at moments that need a human.
- **How it works:** Stop right before payment, posting, sending, deletion or submission and show Cancel/Confirm; for mail, show the full text to be sent on the card.
- **Applying it to Sid:** Show the content actually to be sent on Sid's approval card. Unlike Aside, keep it on by default.

### 4. Change direction mid-run: Steer and Queue

- **From:** Aside, Dia
- **Why it is convenient:** You can correct it without stopping and re-requesting.
- **How it works:** Messages sent during a run pile up in a queue where they can be edited and reordered, and Steer cuts off the response in progress and applies immediately.
- **Applying it to Sid:** Keep the input box open during a run and show the pending list.

### 5. Take over and give back

- **From:** Chrome auto browse
- **Why it is convenient:** You see which tab AI is touching now, and it continues after a human steps in.
- **How it works:** Show the plan before starting, put an icon on task tabs, and hand over with Take over and Give back.
- **Applying it to Sid:** Add task indicators to the tab rail and allow reclaiming directly from the tab.

### 6. Mark pages the AI visited in history

- **From:** Chrome
- **Why it is convenient:** Later distinguish pages I viewed from pages the agent viewed.
- **How it works:** Instead of a separate log screen, add a task icon to existing visit history and allow deleting there.
- **Applying it to Sid:** Store ‘who opened it’ in visit history entries.

### 7. Show what is sent to the model as chips

- **From:** Chrome, Aside
- **Why it is convenient:** See at a glance what goes to AI and remove it.
- **How it works:** Attach the current page as a title and host chip and remove it with X. Add other tabs with @.
- **Applying it to Sid:** Put attachment chips in the composer as the first step toward multi-tab references.

### 8. Make clear what stops when you stop

- **From:** Edge
- **Why it is convenient:** You can predict when the agent is watching the screen.
- **How it works:** On stop, screen capture and transmission stop, and screenshot retention period is stated as a number. If the connection drops, treat it as paused rather than failed and resume.
- **Applying it to Sid:** Add settings for retention period and bulk deletion of steps and pictures in the runs folder.

### 9. Safeguards for external agent connections

- **From:** Chrome DevTools MCP, Safari MCP
- **Why it is convenient:** The feature that lends out logged-in sessions is not turned on secretly.
- **How it works:** Off by default, allow dialog per connection request, persistent banner while connected. Local only, with no access to autofill data.
- **Applying it to Sid:** Apply these rules from the start when opening a CLI or MCP server.

### 10. Parallel tasks that keep running in the background

- **From:** sid-browser
- **Why it is convenient:** Keep browsing in your own tabs while the agent works.
- **How it works:** Attach task tabs behind the screen at the same size to keep rendering, have a task handle only its own set of tabs, and exclude them from memory saving.
- **Applying it to Sid:** A starting point for a design that removes ‘stop when the tab changes’.

### 11. Re-run what was done once without a model

- **From:** sid-browser
- **Why it is convenient:** Repetitive work runs quickly and the same way without token costs.
- **How it works:** Save a successful task as a flow, run it with changed parameters, and ask whether to repair only failed steps. Schedules are written like ‘weekdays 09:00’.
- **Applying it to Sid:** Flows can be created from the run records already being kept.

### 12. Page watching delegated in words, ending by itself

- **From:** Safari Notify Me, Firefox /watch
- **Why it is convenient:** No need to keep a tab open and refresh, and forgotten tasks do not run endlessly.
- **How it works:** Before saving, check that the request is doable and pick an interval. Limit on count; pause then end if there is no change for a long time.
- **Applying it to Sid:** If scheduled tasks are built, this suits as the smallest first feature.

### 13. An escape hatch for sites broken by protections

- **From:** Safari, Firefox
- **Why it is convenient:** Solve it without permanently turning off all protection.
- **How it works:** Offer ‘reload with protections lowered for this load only’, and when signals of reloading arrive, suggest turning off temporarily for that tab only.
- **Applying it to Sid:** Add ‘turn off just this once and reload’ to the Shields panel.

### 14. Click to hide distractions

- **From:** Safari Distraction Control, Brave Block Elements
- **Why it is convenient:** Remove popups and sticky banners without knowing filter syntax.
- **How it works:** Click an element to hide it, and restore hidden ones from an icon.
- **Applying it to Sid:** Lasso's area selection can be reused to make ‘hide here’.

### 15. Check automatically and make it reversible

- **From:** Chrome Safety Check, Edge
- **Why it is convenient:** A safe state is maintained without having to think of security checks.
- **How it works:** Revoke long-unused site permissions and abusive notifications first, leaving a notice and a restore button.
- **Applying it to Sid:** Can be started right away by adding a last-used time to the site permission store.

### 16. Lockable private windows

- **From:** Safari
- **Why it is convenient:** Private tabs are not visible even if you step away or lend your laptop.
- **How it works:** Use Touch ID or the OS password without a separate PIN, and lock automatically along with screen lock.
- **Applying it to Sid:** Apply to private windows and personal information screens with macOS LocalAuthentication.

### 17. Clean link copy

- **From:** Brave, Firefox
- **Why it is convenient:** Share without tracking parameters.
- **How it works:** Offer links with tracking values removed in right-click and copy commands.
- **Applying it to Sid:** Done 2026-12-04: Copy Clean Link is in the address bar menu and the site panel. No ⇧⌘C shortcut yet.

### 18. Show the effect of power saving

- **From:** Edge
- **Why it is convenient:** Seeing it get lighter builds trust to leave it on.
- **How it works:** Short default wait time, memory usage and savings on the tab hover card, exception site list.
- **Applying it to Sid:** Add savings to the existing hover card and Memory Saver.

### 19. Import results per item

- **From:** Aside
- **Why it is convenient:** People switch when they know what moved and what failed.
- **How it works:** Show browsers and profiles in order of recent use, and report success and failure per data type with recovery instructions.
- **Applying it to Sid:** Add a results table to Sid's import screen.

### 20. A small input box callable from any app

- **From:** sid-browser, Aside Mini Popup
- **Why it is convenient:** Delegate work right away without moving to the browser.
- **How it works:** Open a bar with a global shortcut, and after sending choose whether to stay or open the browser. Profile and shortcut can be changed.
- **Applying it to Sid:** Extend the Ask flow with a global shortcut.

## Full catalog

### Sid

#### Lasso: ask directly about what you see

- **What:** Selecting text makes a dot appear beside it; press ⌥ twice (key changeable) or ⇧⌘L to draw an area on the page and request a summary, translation, code copy or picture description.
- **Why:** Sends only the part you are looking at to AI, with no need to copy and paste.
- **Know-how:** Quick questions (name, mode, prompt, whether to copy) are directly editable. Length limit on selected text, area picture JPEG 4MB or less, and the system prompt states 'do not say you opened or changed the page'.
- **Source:** [`crates/desktop/src/window/lasso.rs:18`](../../crates/desktop/src/window/lasso.rs#L18)

#### Input that does not show secret values to the model

- **What:** Values of private notes and answers are not given to the model; only their names and keys are. Permission is obtained in chat before input, and the browser types the actual value.
- **Why:** Forms can be filled without exposing values such as identification numbers to AI.
- **Know-how:** The vault key of a Type action is resolved in the browser, and the value is then scrubbed from screen observations and action results. If the value was not delivered, that action and subsequent actions are not run.
- **Source:** [`crates/desktop/src/sidebar/agent/browser/vault.rs:60`](../../crates/desktop/src/sidebar/agent/browser/vault.rs#L60)

#### Question cards that ask back instead of making things up

- **What:** Missing personal information is asked with a card that has choices, an input field, Keep private and Skip, and the answer is kept in vault Answers for reuse in the next run.
- **Why:** You do not have to answer the same question twice, and the task continues even if you answer after the run has ended.
- **Know-how:** Input fields for private answers are masked. Wait limit for an answer is 15 minutes. New answers typed by the agent are proposed separately with a 'save this?' card and are not saved without consent.
- **Source:** [`crates/desktop/src/sidebar/ask.rs:75`](../../crates/desktop/src/sidebar/ask.rs#L75)

#### Asks only about hard-to-reverse actions; permission is remembered per site

- **What:** Ask first mode confirms before consent, authentication, submission and sign-up, and remembers permission per site. Auto mode can also be selected.
- **Why:** Reduces approval fatigue while controlling risky actions.
- **Know-how:** When permission is saved, 'Remembered: ... allowed from now on' is announced in chat. Payment and deletion are not saved and are judged every time. Private windows keep no permissions.
- **Source:** [`crates/desktop/src/sidebar/agent/conduct.rs:94`](../../crates/desktop/src/sidebar/agent/conduct.rs#L94)

#### Request routing + verification of web search drafts on the page

- **What:** Divides requests into conversation, connected apps, pictures and browser tasks; for factual questions, first streams a search model's draft and then checks it on the actual page.
- **Why:** The answer appears quickly, and the card shows whether it has been verified.
- **Know-how:** The router re-requests after 1.5 s (hedge) with a 4 s deadline. Draft status is shown as Writing→Checking→Checked on the page/Not confirmed, with source links. Search is OpenRouter only (perplexity/sonar by default).
- **Source:** [`crates/desktop/src/sidebar/draft.rs:14`](../../crates/desktop/src/sidebar/draft.rs#L14)

#### Memory Vault: a personal data store where the model writes file notes

- **What:** Keeps notes, files and folders per profile; Analyze writes a short note for each file so the agent can choose which file to upload.
- **Why:** You can entrust it with attaching files such as applications and certificates.
- **Know-how:** Notes are 160 characters or fewer, instructed not to include phone numbers, addresses, accounts etc., and sanitized to one line. Over 20 files shows the cost and asks for confirmation; 4 in parallel; files with identical content get 1 call. Private notes use the OS credential store.
- **Source:** [`crates/memory-vault/src/analyze.rs:29`](../../crates/memory-vault/src/analyze.rs#L29)

#### Per-task model assignment and automatic escalation

- **What:** Choose driving, planning, quick, deep, drawing, summary, decision and search models separately; question depth is judged automatically, and when stuck a stronger model plans one step.
- **Why:** The user controls cost and quality.
- **Know-how:** Conversation history budget is 1/5 of the model window (30k–80k tokens). Long conversations are summarized by a separate model. The escalation model can be replaced or disabled with SID_ESCALATION_MODEL.
- **Source:** [`crates/desktop/src/sidebar/agent/options.rs:23`](../../crates/desktop/src/sidebar/agent/options.rs#L23)

#### Page operation that does not disrupt the user

- **What:** Shows actions with a virtual cursor, and intercepts the page's file chooser to attach vault files directly.
- **Why:** You can see what it is doing, and file dialogs do not suddenly appear.
- **Know-how:** Moves the cursor and waits 165ms before clicking, rechecks the target's role/name, and refuses and re-observes if scroll or viewport changed. With reduce-motion, the click animation is skipped.
- **Source:** [`crates/desktop/src/sidebar/agent/browser/actions.rs:77`](../../crates/desktop/src/sidebar/agent/browser/actions.rs#L77)

#### Full Agent starts in a blank tab

- **What:** A mission on the toolbar Agent screen takes a new blank tab and shows question, approval and plan steps as mission cards.
- **Why:** Personal pages you have open are not passed to the model unintentionally.
- **Know-how:** Reuses an existing blank tab if there is one, and stops the mission if the active tab changes. Finished tasks are recorded by date in Diary.
- **Source:** [`crates/desktop/src/window/agent.rs:30`](../../crates/desktop/src/window/agent.rs#L30)

#### Information-rich tab hover card

- **What:** Hovering on a tab shows title, host, preview image and memory usage.
- **Why:** Find the one you want among many tabs without opening them.
- **Know-how:** 550ms delay, thumbnail cache of 12, image and memory display can each be turned off.
- **Source:** [`crates/desktop/src/window/tab_previews.rs:30`](../../crates/desktop/src/window/tab_previews.rs#L30)

#### Memory Saver with clear protection rules

- **What:** Freezes unused tabs after Moderate 60 min/Balanced 30 min/Maximum 5 min, and marks inactive tabs with a ring.
- **Why:** Reduces CPU and memory without losing work in progress.
- **Know-how:** Playing media, active, split and pinned tabs, downloads in progress and Always keep active sites are excluded.
- **Source:** [`crates/desktop/src/pages/settings/performance.rs:76`](../../crates/desktop/src/pages/settings/performance.rs#L76)

#### Per-profile proxy designed not to leak

- **What:** Assign an HTTP/HTTPS/SOCKS5 (authenticated) proxy to each profile. Paste it in the provider's format as is and test with Check; the chip beside the address bar shows the exit flag and IP, and the card shows region, time zone, network and latency.
- **Why:** Use work or regional profiles with different exit IPs while preventing leaks of the real IP when the proxy dies.
- **Know-how:** Chromium sees only the loopback SOCKS5 relay; the password is not passed to Chromium and is kept in the OS credential store. Before the relay is ready or on failure, pages do not go out directly, and WebRTC non-proxied UDP, preloading, address bar suggestions and OpenSearch discovery are turned off.
- **Source:** `crates/proxy-relay/src/lib.rs:1, crates/desktop/src/app/proxy.rs:247, crates/engine-cef/src/runtime/network.rs:73`

#### Translation that follows dynamic pages, with restore of the original

- **What:** Translating via the ⋯ menu or right-click also translates content added afterwards, and viewing the original reverts it.
- **Why:** Translation does not break off even in SPAs.
- **Know-how:** Collects new text with MutationObserver, excludes code/pre/input, node count limit. The language picker popup states 'Page text is sent to Google Translate'.
- **Source:** [`crates/engine-cef/src/automation/translate.js`](../../crates/engine-cef/src/automation/translate.js)

#### Encrypted sync without an account

- **What:** With only a WebDAV address and passphrase, merge-sync bookmarks, history, reading list and shortcuts, or export them to a file.
- **Why:** Only ciphertext remains on the server, with no vendor account.
- **Know-how:** AES-256-GCM, PBKDF2-SHA256 600,000 iterations, conflict detection with strong ETag and If-Match/If-None-Match (on 409/412 prompts to merge again), HTTPS only, size limit 16MB.
- **Source:** [`crates/desktop/src/profile_transfer/remote.rs:9`](../../crates/desktop/src/profile_transfer/remote.rs#L9)

#### Workspaces, shared pinned tabs and split view

- **What:** Divide a window into workspaces while sharing pinned tabs, view two pages side by side, and narrow windows switch automatically to top tabs.
- **Why:** Separates work contexts while frequently used tabs always stay at hand.
- **Know-how:** Drag a tab to a workspace icon at the bottom of the rail to move it; groups and split are saved in the session.
- **Source:** [`crates/browser-core/src/tabs.rs:105`](../../crates/browser-core/src/tabs.rs#L105)

#### Auto-discovery of keyword site searches

- **What:** Discovers OpenSearch descriptions of visited sites, collects them as inactive searches, and searches that site with keyword+Tab.
- **Why:** No need to build search URLs yourself.
- **Know-how:** Uses an SSRF-defense resolver that blocks private network addresses when fetching description files. Activate in Settings > Search.
- **Source:** [`crates/desktop/src/window/site_search/descriptor.rs:125`](../../crates/desktop/src/window/site_search/descriptor.rs#L125)

### sid-browser

#### Two-model harness: driving model + judge model

- **What:** A large model outputs multiple actions as a plan batch, and a cheap, fast judge model answers with a probability whether the screen is as expected.
- **Why:** The user does not wait click by click; work proceeds quickly while wrong clicks decrease.
- **Know-how:** Verification runs on a separate thread without blocking execution. Only commit clicks such as send and payment form a solo batch after the preceding steps are confirmed. 'done' is judged by checking the page, not by what the model says
- **Source:** `crates/harness/README.md:38`, `crates/harness/README.md:137`, `crates/harness/README.md:255`

#### Permission system for irreversible actions

- **What:** send·pay·post·delete·create_account (+attest) are auto/ask/forbidden according to the task's allowed scope. 'Allow this step?' card, Ask first/Auto choice.
- **Why:** You can delegate while money, posts and deletions never go out without your confirmation.
- **Know-how:** Questions are sent with that step and the run keeps going. If part of the plan failed, a required field is empty, or once after a just-rejected send, sending is held by rule
- **Source:** `crates/harness/README.md:255`, `apps/views/ui/shell/agent/panel.js:127`, `apps/views/ui/shell/agent.html:160`

#### Question cards and continuing the same run after a 'hand-off'

- **What:** Unknown values are asked with a choice and input field card, and things only a human can do, such as human verification, phone codes and passkeys, are handed over with a hand card, after which it waits.
- **Why:** The task continues without breaking off at CAPTCHA or two-factor authentication.
- **Know-how:** A stop for a human is first sent back to finish everything possible without the human. Waiting is shown only on 'I have nothing else left to do', with Done/Stop waiting buttons
- **Source:** `apps/views/ui/shell/agent/panel.js:144`, `crates/harness/README.md:255`, `docs/signin-plan.md:41`

#### Human-like login order

- **What:** Already logged in → saved login (the app types the password only into that site's field) → 'continue with' an account the user registered → code or link from connected mail → hand to the human.
- **Why:** The agent does not create new OAuth connections on its own, and gets past most login walls by itself.
- **Know-how:** Clicks on consent screens are classified as attest (an action requiring permission). The app types passwords only into that site's password field. Mail bodies are treated only as data, not instructions
- **Source:** `crates/harness/src/llm/prompts/system.md:85`, `crates/runner/src/mail.rs:164`, `docs/signin-plan.md:30`, `docs/signin-plan.md:131`

#### Memory Vault where secret values do not go to the model

- **What:** Per-profile store of notes, files and details. Each item has a policy (sensitive/ask every time/never use), and the agent fills forms.
- **Why:** You can delegate autofill without sending card numbers or passwords to AI companies.
- **Know-how:** For values that must not be shown, only key and label are passed to the harness. The model names the key in a type action and the runner types the actual value. Private note bodies are in the system store
- **Source:** `crates/harness/src/person/vault.rs:1`, `crates/core/src/vault/mod.rs:1`

#### Automatic file memos and prompt injection defense

- **What:** A model analyzes files put in the Vault into one-line memos, so the agent picks and uploads the needed file.
- **Why:** It handles tasks like 'attach my resume' correctly without you explaining file names.
- **Know-how:** Memos are inserted into standing instructions only as a single plain-text line of 200 characters or fewer with quotes and markdown removed. Prevents sentences in documents from escaping the instructions
- **Source:** `crates/runner/src/memo.rs:1`, `crates/runner/src/analyze.rs:1`

#### Answers with visible evidence

- **What:** Answer cards show source page links and a 'Read from the page' quote list, and mark items not verified on the page.
- **Why:** Before trusting an answer you can immediately check which sentences were read.
- **Know-how:** Quotes are collapsed with a count badge, 'Not confirmed on the page' is on a separate line, and web search answers are distinguished by a label
- **Source:** `apps/views/ui/shell/agent/panel.js:80`

#### Parallel runs in the background

- **What:** Each request works in its own tab and multiple runs proceed concurrently. Reclaim at any time with tab right-click Stop Agent/Take Over.
- **Why:** You can keep browsing in your own tabs while the agent works.
- **Know-how:** AgentStage attaches off-screen run tabs behind at full size so they keep rendering. A run handles only its own set of tabs, and agent tabs are excluded from Memory Saver
- **Source:** `apps/macos/Sources/App/Agent/AgentStage.swift@ff2938f8`, `apps/macos/Sources/App/Browser/UI/TabStrip.swift:592@ff2938f8`, `crates/core/src/driver/run_tabs.rs:1`

#### Recorded tasks re-run without a model

- **What:** `sid flow record` or create a flow from a successful run, schedule with `routine` and get macOS/slack/webhook notifications.
- **Why:** Repetitive work runs quickly and the same way without token costs.
- **Know-how:** Failed steps are handled with --repair ask|auto|off. Parameters via --set, human-readable schedules like --every "weekdays 09:00"
- **Source:** `crates/cli/src/main.rs:7`, `crates/cli/src/main.rs:311`

#### `sid`, a browser for coding agents

- **What:** Step commands (open/map/click/fill/read/shot), MCP server, HTTP API on 127.0.0.1, `sid setup claude-code|codex|cursor`.
- **Why:** Tools like Claude Code can directly use a real logged-in browser.
- **Know-how:** Secrets not exposed with fill --secret, token scope and expiry, audit log, site allow/block policy, 'allow other programs' switch (exit code 6 when off), --background without window or Dock
- **Source:** `crates/cli/src/main.rs:283`, `crates/cli/src/main.rs:320`, `apps/views/ui/shell/settings/terminal.js:80`, `apps/macos/Sources/App/App/LaunchMode.swift@ff2938f8`

#### Lasso: ask directly about what you picked

- **What:** Dragging over text makes a dot appear; pressing the hotkey twice and drawing a circle captures the area. Summary, translation, code copy, image search, free question.
- **Why:** No need to copy and paste into a chat window.
- **Know-how:** Injects nothing into the page; one Runtime.evaluate about 100ms after mouse up. It is the app's own event monitor, so no macOS permission request. Quick commands are editable
- **Source:** `apps/macos/Sources/App/Lasso/Lasso.swift:102@ff2938f8`, `crates/core/src/lasso/shortcuts.rs:61`

#### Mini Popup global chat bar

- **What:** Open a small bar with a global shortcut over any app and send a task.
- **Why:** Delegate work right away without switching to the browser.
- **Know-how:** After sending, choose 'stay in the bar/open the browser', specify the profile to run in, set the shortcut by pressing a ⌘ or ⌃ combination directly, with rejection reasons shown as is
- **Source:** `apps/views/ui/shell/settings/miniPopup.js:44`, `crates/core/src/mini_popup.rs`

#### Per-site experience notes

- **What:** When a run ends, saves what was learned on that site (page addresses that worked, important controls, pitfalls) and gives it to the next run.
- **Why:** The more often you delegate the same site, the faster it gets and the less it wanders.
- **Know-how:** Organized by site in one file in app data; only that site's notes are injected at task start, and learned items written by the model are merged at the end
- **Source:** `crates/runner/src/notes.rs:1`

#### Memory design that preserves the prompt cache

- **What:** The conversation prompt is only appended at the end, and old screenshots and page maps are not resent.
- **Why:** Speed improves and API costs fall on long tasks.
- **Know-how:** When the token budget is exceeded, old turns are folded down to half at once so cache invalidation is rare. Budget is calibrated with the provider's actual token counts
- **Source:** `crates/harness/README.md:195`

#### A profile is a separate identity

- **What:** Each profile has its own cookies and windows, as well as proxy and browser identity values (timezone, CPU, screen, canvas etc.).
- **Why:** Manages work for multiple accounts and regions without mixing.
- **Know-how:** If the proxy relay is not working, traffic is sent to port 1 to fail closed. Identity-value profiles turn off built-in ad blocking by default to look like real Chrome. Creates profile Dock shortcuts
- **Source:** `crates/core/src/proxy.rs:228`, `engine/README.md:18`, `apps/macos/Sources/App/Profiles/Profiles.swift:41@ff2938f8`, `apps/macos/Sources/App/Profiles/ProfileShortcut.swift:3@ff2938f8`

#### Per-tab memory view and safe power saving

- **What:** Hover card shows thumbnail, status and JS heap memory, 'High memory usage' above 800MB. Memory Saver does not touch tabs with work in progress.
- **Why:** You know right away which tab is heavy, and lose no input or work to power saving.
- **Know-how:** Runtime.getHeapUsage is measured only when the card appears. Pinned, private, split, playing, input-in-progress, downloading, agent and keep-active site tabs are not put to sleep
- **Source:** `apps/macos/Sources/App/Browser/UI/TabExtras.swift:157@ff2938f8`, `apps/macos/Sources/App/Browser/TabSleeper.swift:16@ff2938f8`

#### Chrome extension compatibility + consideration for the agent

- **What:** The web store button changes to 'Add to Sid', and extension toolbar, popups and side panel work inside the app UI (own engine).
- **Why:** Carry over and use existing Chrome extensions as is.
- **Know-how:** On tabs a run is controlling, store text substitution is turned off so the agent reads the original page. Also searches the Chrome native messaging folder
- **Source:** `apps/macos/Sources/App/Browser/BrowserModel.swift:468@ff2938f8`, `engine/README.md:43`, `engine/README.md:59`

#### Stealth mode

- **What:** When on, Sid windows are left out of screenshots, recording and screen sharing, and the agent keeps seeing the page.
- **Why:** Personal pages are not exposed even during screen sharing.
- **Know-how:** Excluded via window sharingType. Remembers only windows the mode hid and restores them when turned off; windows the app hid originally are left as is
- **Source:** `apps/views/ui/shell/settings/privacy.js:123`, `crates/core/src/stealth.rs:1`

### Chrome

#### 'Take over/give back' handoff model for the agent

- **What:** auto browse shows a plan and then starts with Start Task, and shows an icon on the working tab. At any time, operate directly with Take over task and return with Give back task/Resume.
- **Why:** It is visible which tab the AI is touching now, and after a person steps in, the task does not have to be restarted from scratch.
- **Know-how:** A three-tier gate: connection permission on first device use → confirmation per task → reconfirmation at sensitive steps (sending, payment, terms, account creation). A notification at the top of the browser when user intervention is needed.
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16821166>)

#### Delegated sign-in without giving the password to the model

- **What:** If allowed, Gemini signs in with Google Password Manager or Sign in with Google, but the password is not shared with Gemini or outside the site.
- **Why:** Automation does not break at login walls, while worry about secret exposure is reduced.
- **Know-how:** A 'Sites Gemini can sign you in to' list in settings lets users review and revoke delegation per site.
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16821166>)

#### Marking the agent's visits in browsing history

- **What:** Pages visited by auto browse are shown with a Gemini task icon in Chrome history and can be deleted there.
- **Why:** Pages the user saw can be distinguished from pages the AI saw, making after-the-fact review easy.
- **Know-how:** Attaches an 'actor' mark to the existing history screen rather than building a new separate log screen.
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16821166>)

#### Visibly managing the tabs the AI can see

- **What:** The current tab is shared by default and can be turned off; add up to 10 with @ or Add tabs. Remove individually in Show shared tabs.
- **Why:** Users can see at a glance and control what is passed to the AI.
- **Know-how:** A dual path: the 'Share current tab by default' toggle in settings + selecting tabs with @mentions in the input box.
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16283624>)

#### An assistant that moves between panel and floating window

- **What:** Ask Gemini opens as a side panel, can be detached with Pop-out chat, and reattached with Dock to original tab. Also callable outside the window from the Mac menu bar or a shortcut.
- **Why:** Gives the choice to detach when the screen is narrow and dock for comparison work.
- **Know-how:** The detached window also has a 'dock to original tab' button, preserving context (which tab it started from).
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16283624>)

#### Split View: one right-click on a link, tidy up next to the address bar

- **What:** Open two pages side by side with Open Link in Split View, and run Separate, Close, or Reverse from the icon next to the address bar.
- **Why:** The way to undo the split is always visible in the same place, so users do not get stuck.
- **Know-how:** Entry is by right-clicking a link or tab; management UI is gathered in a single toolbar icon. Drag the divider to adjust width.
- **Source:** [9to5google.com](<https://9to5google.com/2026/02/19/chrome-split-view-pdf/>)

#### Open links side by side from AI Mode

- **What:** Clicking a link in an AI Mode answer opens the page next to AI Mode so follow-up questions can continue there. The + menu attaches recent tabs, PDFs, and images together.
- **Why:** Removes the problem of tabs piling up or search context being lost while moving between checking sources and asking questions.
- **Know-how:** Side-by-side placement of answer and source is the default click behavior (2026-04-16, starting in the US).
- **Source:** [blog.google](<https://blog.google/products-and-platforms/products/search/ai-mode-chrome/>)

#### Save prompts as '/' skills

- **What:** Describe a repeated task in chat to create a skill, then run it with '/' or +. It is applied automatically in relevant chats and can be turned off per skill.
- **Why:** No need to retype long instructions, and if automatic application is too much, it can be lowered to manual only.
- **Know-how:** chrome://skills management + 'Activate during relevant chats' toggle, file upload and reference file attachment (excluding scripts).
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/16988996>)

#### Sending to a device carries over the viewing state

- **What:** Send to your devices passes along not only the URL but also the scroll position and some in-progress form state.
- **Why:** No need to start long articles or application forms over on another device.
- **Know-how:** Include scroll and form state in the tab handoff payload (announced 2026-09).
- **Source:** [androidauthority.com](<https://www.androidauthority.com/google-chrome-gemini-quizzes-cross-device-tab-sharing-3714859/>)

#### HTTP warnings only for public sites

- **What:** The HTTP warning, on by default, appears only for public sites and excludes single-label names such as intranet/ and private addresses such as 192.168.0.1 that cannot get a publicly trusted certificate.
- **Why:** Flags only risky plaintext connections, without warning fatigue when accessing routers or internal company equipment.
- **Know-how:** Staged rollout: turned on first for Safe Browsing Enhanced protection users, then expanded to the default for everyone (announced 2026-10-21).
- **Source:** [blog.google](<https://blog.google/security/chrome-now-warns-before-insecure-http-connections/>)

#### Safeguards for attaching an agent to a running browser

- **What:** Remote debugging must be turned on in chrome://inspect, a permission dialog appears every time an external tool requests a session, and an automation control banner stays visible while connected.
- **Why:** Keeps a powerful feature that reuses signed-in sessions from being turned on covertly.
- **Know-how:** The trio of off by default + per-connection approval + persistent banner (Chrome 144+, DevTools MCP --autoConnect).
- **Source:** [developer.chrome.com](<https://developer.chrome.com/blog/chrome-devtools-mcp-debug-your-browser-session>)

#### Shorter PDF viewing and saving flow

- **What:** Highlight and handwrite in the built-in viewer, then use the Drive button at the top to pick an account and save directly to the 'Saved from Chrome' folder.
- **Why:** Removes the steps of downloading, opening in another app, and re-uploading.
- **Know-how:** Places cloud saving right next to the download button and fixes the destination folder so files are easy to find.
- **Source:** [9to5google.com](<https://9to5google.com/2026/02/19/chrome-split-view-pdf/>)

#### Switch to vertical tabs with one right-click

- **What:** Right-click the window (tab area) > Show Tabs Vertically to switch immediately; full titles and tab groups remain visible.
- **Why:** Can be tried and reverted right away without digging through settings.
- **Know-how:** Puts the layout switch in the context menu on the relevant UI. Reading mode is entered the same way (right-click).
- **Source:** [blog.google](<https://blog.google/products-and-platforms/products/chrome/new-chrome-productivity-features/>)

#### Safety Check that runs on its own

- **What:** Checks breached passwords, risky extensions, permissions of long-unused sites, and abusive notification permissions in the background and reports the results.
- **Why:** A safe baseline is maintained even if the user never thinks to run a security check.
- **Know-how:** 'Auto-revoke then offer undo' pattern: revoke permissions of unused sites first and leave a restore button.

#### Hold ⌘Q to quit

- **What:** With Warn Before Quitting (⌘Q) on in macOS, ⌘Q must be held to quit and a notice appears on screen.
- **Why:** Prevents the accident of closing every window when reaching for ⌘W, without showing a confirmation dialog.
- **Know-how:** A hold-to-quit overlay instead of a modal, toggled by a checkable menu item.

#### Keyword-scoped search in the address bar

- **What:** Press Tab after @tabs, @bookmarks, @history, @gemini, or a user's site search keyword to search only that scope.
- **Why:** Find the desired target with hands staying on the address bar, without navigating menus.
- **Know-how:** Once a scope is set, a chip is shown at the front of the address bar to make the state clear, and Backspace clears it.
- **Source:** [support.google.com](<https://support.google.com/chrome/answer/14886647>)

### Edge

#### Vertical tabs that collapse and expand on hover

- **What:** One button moves tabs to the left; when collapsed only icons remain, and hovering expands them to show titles.
- **Why:** Lets users read the titles of many tabs while losing almost no page width.
- **Know-how:** Separates the collapsed and pinned states, and the hover expansion floats over the page instead of pushing it.

#### In-window Workspaces switching and emoji pins

- **What:** Switch Workspaces in the same window instead of separate windows, and pin frequently used ones with emoji labels to jump in one step.
- **Why:** Windows do not multiply, and items are distinguished by icon without reading names.
- **Know-how:** 158 introduced in-window switching + pin + emoji as one set.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>)

#### Marks the tab where the agent is working and hands off when risky

- **What:** Browse with Copilot puts a cursor icon on the working tab, gets confirmation before purchases, sending, and deletion, and requests supervision or direct control on sites such as banking and mail.
- **Why:** It is visible where the AI is doing what, and a person decides before anything irreversible.
- **Know-how:** Splits confirmation rules along two axes, action risk (purchase, deletion) and site risk (finance, mail), and also makes navigation to sites unrelated to the task subject to approval.
- **Source:** [support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>)

#### Stopping also halts screen transmission + stated retention period

- **What:** Stopping a task halts Copilot's screenshot capture and transmission; screenshots are deleted when the chat is deleted and otherwise retained for up to 30 days.
- **Why:** Users can predict when the agent is looking at their screen.
- **Know-how:** Ties the meaning 'return control = stop observing' to the Stop button and states the retention rule as a number in the help pages.
- **Source:** [support.microsoft.com](<https://support.microsoft.com/en-us/edge/copilot/browse-with-copilot>)

#### Hidden-tab execution + approval cards

- **What:** Cowork works in hidden Edge tabs, shows progress chips in the chat, and asks about sensitive actions with Approve (once)/Reject cards. It brings up the tab only for CAPTCHA, password, and MFA.
- **Why:** Delegate without interruption, with the screen surfacing only when a person is needed.
- **Know-how:** Interruptions (tab close, sleep, network) are treated as a pause rather than a failure and resumed with 'continue'.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/copilot/cowork/cowork-local-browser>)

#### 15-minute sleeping tabs and savings feedback

- **What:** Reduces the default sleep timer to 15 minutes and shows memory usage and savings on the tab hover card.
- **Why:** The browser gets lighter without user action, and the effect is visible.
- **Know-how:** An aggressive default + numbers on the hover card + an exception site list.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>)

#### Password details and notes from the key icon in the address bar

- **What:** From the key icon on a sign-in screen, pick a saved account and directly copy the username, view or copy the password, and add notes.
- **Why:** Done within the context of the current site, without going into the password manager in settings.
- **Know-how:** Exposes the note field for recording security questions and account purpose.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>)

#### Automatic unsubscription from scam notifications

- **What:** If a notification leads to a site blocked by SmartScreen, Edge automatically unsubscribes that origin's notifications, informs the user, and allows restoring them in settings.
- **Why:** Cuts off notification spam harm without user action, and false positives can be reverted.
- **Know-how:** Provides automatic action + notice + restore path (edge://settings notification permissions) together.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>)

#### Read aloud

- **What:** Reads web pages and PDFs in natural voices, highlights the reading position, and allows changing voice and speed.
- **Why:** Practical for taking in long documents by ear, or for users with dyslexia or low vision.
- **Know-how:** Highlighting synced to sentences and words and a top playback bar, sharing the same engine as the PDF viewer.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>)

#### PDF work tools inside the browser

- **What:** Table of contents panel, handwriting, highlighting, notes, certificate signature verification, and even Copilot summaries and explanations are handled in the built-in viewer.
- **Why:** Everyday review gets done without opening a separate PDF app.
- **Know-how:** Places Ask Copilot, Summarize, and Explain side by side in the selection popup (145).
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>)

#### Two clear ways to end split screen

- **What:** In split screen, distinguishes X (close that page) from ⋯ > Separate two tabs (keep both as tabs).
- **Why:** Prevents the mistake of losing a page while ending a split.
- **Know-how:** Presents closing and un-splitting as separate controls.
- **Source:** [explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/split-screen>)

#### Web Remix: restyle pages by describing it

- **What:** In Remix in the address bar, Appearance (dark, background, font) is applied locally, while Custom changes the page via a natural language request, applied per page or per domain.
- **Why:** Hard-to-read sites can be fixed without knowledge of extensions or CSS, and the original stays intact.
- **Know-how:** Distinguishes local processing from server transmission paths in the UI and provides a pause and delete management panel. Blocks access to passwords and payment information.
- **Source:** [support.microsoft.com](<https://support.microsoft.com/en-us/edge/web-remix-in-microsoft-edge>)

#### A safe migration path for retired features

- **What:** For Collections, a banner announced it first, additions were blocked, then export and moving to favorites were offered; Wallet data was moved to the Passwords and autofill settings.
- **Why:** Even when a feature disappears, data does not suddenly disappear.
- **Know-how:** A staged schedule of notice banner → writes disabled → removal. Items that cannot be moved (Memberships) are stated explicitly.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>)

#### Secure Network protection only when needed

- **What:** Offers a mode that protects automatically on open Wi-Fi and unsecured connections and an all-sites mode, provides 5GB per month, and saves data by not routing streaming.
- **Why:** Turns on at risky moments even for users who do not know about VPNs, without wasting the data allowance.
- **Know-how:** For a free, capped feature, makes the 'automatic (recommended)' mode the default and excludes high-volume services.
- **Source:** [explore.microsoft.com](<https://explore.microsoft.com/en-us/edge/features/edge-secure-network-vpn>)

#### Unified permission UI at request time and in settings

- **What:** The look and behavior of the address bar and page info for a site requesting permission were matched with the settings screen.
- **Why:** Learn it once, then find and change permissions the same way anywhere.
- **Know-how:** In 156, the request-time UI and settings UI were redesigned to the same pattern.
- **Source:** [learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>)

### Safari

#### Lockable Private windows

- **What:** Locks Private tabs with Touch ID/password, and locks automatically when the screen locks or the screen saver requires a password. Manual locking from the Window menu is also possible.
- **Why:** Private tabs are not left exposed when you step away or lend your laptop.
- **Know-how:** Reuse OS authentication instead of creating a separate PIN. Tie the lock trigger to the OS screen lock event, and render a lock screen instead of content in locked windows.
- **Source:** [support.apple.com](<https://support.apple.com/105028>)

#### A safety net: reload with reduced protections

- **What:** Private windows have fingerprinting and tracking protection and URL tracking parameter removal by default. If a site breaks, View > Reload Reducing Privacy Protections relaxes only that load.
- **Why:** Keeps strong defaults while letting users fix broken sites without permanently turning settings off.
- **Know-how:** Offer a 'weaken for this load only' command instead of a global toggle. Keep the setting (Private only/all browsing) as a separate advanced option.
- **Source:** [support.apple.com](<https://support.apple.com/guide/safari/browse-privately-ibrw1069/27.0/mac/27>)

#### Distraction Control: click to hide elements

- **What:** Choose Page Menu > Hide Distracting Items, then click an element. Also applies to similar positions on the same site; restore from the slashed-eye icon.
- **Why:** Anyone can remove newsletter popups and sticky banners without an ad blocker.
- **Know-how:** On first use, say that frequently changing ads are not permanently blocked. Items hidden in Private vanish on close, confirm when restoring several, and reset them together with history deletion.
- **Source:** [support.apple.com](<https://support.apple.com/en-us/120682>)

#### Tab Topics: AI tab organization with a selectable automation level

- **What:** Choose among 'create automatically/only suggest related tabs/never'. With 2 or more related tabs, a Topic with a count appears in the tab bar, with thumbnails on hover, click to expand and click again to collapse.
- **Why:** Reduces the worry that AI moves things around on its own, and is easy to turn off if unwanted. Starts off by default.
- **Know-how:** Show groups as collapsible chips within the tab bar rather than a separate screen, and let them be promoted to a permanent Tab Group or closed at once as needed.
- **Source:** [support.apple.com](<https://support.apple.com/guide/safari/group-tabs-ibrwa2d73908/27.0/mac/27>)

#### Notify Me: watch for page changes described in words

- **What:** Enter something like 'shoe price drop' in Page Menu > Notify Me. It first analyzes whether the request can be handled, checks hourly to monthly (time, day of week), then sends a macOS notification.
- **Why:** Replaces keeping a tab open and refreshing it, with no CSS selector knowledge needed.
- **Know-how:** Order: feasibility check before saving → edit frequency → request notification permission. Natural language conditions instead of region selection, managed per page URL.
- **Source:** [9to5mac.com](<https://9to5mac.com/2026/09/28/macos-27-how-to-use-the-new-notify-me-feature-in-safari/>)

#### Describe an Extension: create extensions from a description

- **What:** Write the desired behavior; it checks whether the same extension exists on the App Store and whether it can be built, then creates it. Try → View (permissions) → Edit → Save.
- **Why:** Makes personal tools without coding, with testing and permission review before saving.
- **Know-how:** Bar generated extensions outright from remote content, third-party services and local file access. Test mode before saving; Delete instead of Uninstall for removal.
- **Source:** [support.apple.com](<https://support.apple.com/en-us/102343>)

#### Safari MCP server: agent control with double opt-in

- **What:** Show developer features and turn on 'allow remote automation and external agents', then register safaridriver --mcp. Provides DOM, network, console and screenshot tools.
- **Why:** Even when an agent uses the browser, it cannot reach personal data (AutoFill etc.), and it is off by default.
- **Know-how:** The server is local only (no network calls of its own). Also note that 27.2 fixed it so that it does not steal keyboard focus from other apps during MCP operation.
- **Source:** [webkit.org](<https://webkit.org/?p=18136>)

#### Extensions off by default in Private and new profiles

- **What:** Extensions with website access start off in Private windows, with per-extension Allow in Private Browsing. New profiles also start with extensions off.
- **Why:** Re-evaluating permissions when the context (profile, private) changes prevents data leaks.
- **Know-how:** Store permissions per (profile × Private × site) rather than per installation. Distinguish allow/deny/ask in Edit Websites.
- **Source:** [support.apple.com](<https://support.apple.com/en-us/102343>)

#### Full per-profile separation + link routing

- **What:** Separates history, cookies, extensions, Tab Groups and favorites per profile, and opens specific sites in a designated profile (Open Links With Profile).
- **Why:** Work and personal accounts do not mix, and clicked links open in the right profile.
- **Know-how:** Share passwords and separate only session data. Sync profiles across devices. Route links with website rules.
- **Source:** [support.apple.com](<https://support.apple.com/en-au/105100>)

#### Automatically close old tabs

- **What:** Choose 1 day/1 week/1 month/manually in Settings > Tabs. Default is manually.
- **Why:** Solves the pile-up of hundreds of tabs with a simple policy, without AI.
- **Know-how:** It is based on last use, so tabs viewed daily remain. Design it so closed tabs can be restored from Recently Closed.
- **Source:** [support.apple.com](<https://support.apple.com/guide/safari/ibrw1045/mac>)

#### Quiet cleanup of the download list and launch warnings

- **What:** The download button appears only when there are items, and the list is cleared automatically after 1 day by default. Opening a program shows an origin warning.
- **Why:** Asks once more just before a risky launch without cluttering the UI.
- **Know-how:** Hide the button itself when the list is empty, and expose 'when to remove from list' as a setting (files are not deleted).
- **Source:** [support.apple.com](<https://support.apple.com/guide/safari/download-items-from-the-web-sfri40598/27.0/mac/27>)

#### Link to a selected sentence (Copy Link with Highlight)

- **What:** Selecting a sentence and right-clicking copies a text fragment link that scrolls to and highlights that spot.
- **Why:** Lets you share exactly 'look here' in a long document.
- **Know-how:** Add the item to the normal right-click menu only when there is a selection. It is a standard text fragment, so it works in other browsers too.
- **Source:** [tidbits.com](<https://tidbits.com/2025/04/23/text-fragments-enable-deep-linking-on-web-pages/>)

#### Sync with end-to-end encryption by default

- **What:** History, iCloud tabs, Tab Groups and passwords are E2EE even with standard settings. Bookmarks are E2EE with Advanced Data Protection.
- **Why:** Turning on sync keeps Apple from reading sensitive data, with no separate passphrase setup.
- **Know-how:** State the encryption level per data type in public documentation. Keys are kept on trusted devices, so users need not memorize an extra passphrase.
- **Source:** [support.apple.com](<https://support.apple.com/en-us/102651>)

#### One flow from password check to change

- **What:** Passwords > Security gathers weak, reused and leaked accounts, goes straight there with Change Password on Website, and automatically suggests a 20-character strong password.
- **Why:** Does not just warn; it links the path to fix with a single click.
- **Know-how:** Tag the reason for each account's problem, show a generation suggestion when a new password field gets focus, then save automatically.
- **Source:** [appleworld.today](<https://appleworld.today/2026/10/how-to-use-automatic-password-strengthening-in-passwords-in-macos-27/>)

#### Adaptive Dark Mode: preview, then apply (27.3 beta)

- **What:** Opening a light page while the system is dark offers a conversion preview. Apply once (Try), always, or for specific sites.
- **Why:** Users see and decide on the failure risk of forced dark, so they are not stuck with a broken screen.
- **Know-how:** Corrects contrast, graphics and shadows too, and sites can opt out with color-scheme: only light. Save the scope of application in 3 levels.
- **Source:** [gizmodo.com](<https://gizmodo.com/safari-vertical-tabs-mac-ipad-iphone-duo-2000833607>)

#### Two-hop structure of Private Relay

- **What:** For iCloud+ users, Safari traffic passes through Apple's first relay and a third party's second relay, so no one knows both the IP and the destination.
- **Why:** Smaller exposure than trusting a single VPN vendor, and you only need to leave it on.
- **Know-how:** Split IP and DNS destination between different operators. Document that sites may request additional verification.
- **Source:** [support.apple.com](<https://support.apple.com/en-us/102602>)

### Firefox

#### AI Controls: one switch + per-feature state

- **What:** Block AI enhancements blocks current and future AI features and even promotional popups. Choose Blocked/Available/Enabled per feature.
- **Why:** Users who do not want AI need not hunt for new settings to turn off after every update.
- **Know-how:** Automatically fold new AI features into this switch for 'blocked by default'. Design it so that only desired features can be enabled as exceptions even while everything is blocked.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/blog/how-to-use-ai-controls/>)

#### Built-in Containers

- **What:** Open container tabs with different names, colors and icons in the same window to separate logins and cookies. Open via right-click tab or long-press +.
- **Why:** Use work and personal accounts at the same time without switching windows or profiles.
- **Know-how:** Keep each tab's membership always visible with a color stripe and let users set name, color and icon themselves. Container order can be changed from 155.
- **Source:** [blog.mozilla.org](<https://blog.mozilla.org/en/firefox/firefox-containers-preview/>)

#### Lightweight Split View operation

- **What:** Select two tabs and right-click, or ⌥-click, to view side by side. Starting with just one tab shows a list of open tabs in the right pane to pick from.
- **Why:** Do compare and reference work in one window without learning a new mode.
- **Know-how:** Offers divider dragging, Reverse Tabs and Separate Tabs. From 150, open links directly in Split View and search for the partner tab. Up to 2, pinned tabs excluded.
- **Source:** [support.mozilla.org](<https://support.mozilla.org/en-US/kb/split-view-firefox>)

#### An escape hatch when tracking protection breaks things

- **What:** 152: reloading a page with blocked trackers in a Private window offers an option to turn protection off briefly for that tab only.
- **Why:** Users fix problem sites without permanently turning off all protection.
- **Know-how:** Offer it at the moment the 'reload' trouble signal arrives, and limit the scope to enhanced blocking for that tab. Keep the rest of tracking protection on.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>)

#### Fire button: delete session and data immediately

- **What:** End Private Session (151) in Private windows resets the session after confirmation without closing the window. 161 also adds a delete button to the normal window toolbar (gradual).
- **Why:** Erase traces in one action in shared or screen-sharing situations.
- **Know-how:** Delete everything or only selected items. If history is deleted, close the window and open a new one while preserving pinned tabs; if only some data, keep the window.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/blog/firefox-161-updates/>)

#### Natural language quick commands in the address bar

- **What:** Typing mute, shush or sssh mutes everything; commands such as translate, Manage AI and Pick a color appear as suggestions.
- **Why:** Find features by whatever word comes to mind, without knowing the settings menu.
- **Know-how:** Register synonyms and onomatopoeia as triggers too, and show the action row only when the condition (a tab playing sound exists) is met.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>)

#### Link preview + on-device summary

- **What:** Long-press a link for about 1 second or right-click Preview Link to show a card. Optionally generate AI key points on the device.
- **Why:** Judge whether it is worth reading before opening a tab.
- **Know-how:** AI summary is optional, subject to a RAM condition and a separate model download; the model can be deleted in On-Device AI under about:addons.
- **Source:** [support.mozilla.org](<https://support.mozilla.org/en-US/kb/use-link-previews-firefox>)

#### Fully local translation

- **What:** Once a language model is downloaded, pages and selections are translated on the device. 150 provides the about:translations real-time translation page.
- **Why:** What you read is not sent to a translation server, and it works offline.
- **Know-how:** Download models automatically when needed; from 154, language identification on all loads and iframe translation reduce omissions.
- **Source:** [blog.mozilla.org](<https://blog.mozilla.org/en/firefox/cjk-translation-on-android/>)

#### AI form filling with source selection and review

- **What:** In Smart Window, 'Fill from sources' → select tabs to reference → check and edit suggested values. Does not submit.
- **Why:** Users control what information the AI used, and mistaken submission is prevented.
- **Know-how:** Shown only when there are 4 or more fillable text fields. Saved autofill values are processed locally, not sent to AI.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>)

#### Page watching that stops itself (/watch)

- **What:** Write a condition with /watch in chat and check up to 5 pages daily or weekly. See results via the Tasks button and desktop notifications.
- **Why:** Forgotten scheduled tasks do not keep running and consuming resources.
- **Know-how:** Limit of 15 concurrent, paused after 60 days without change, ended at 90 days. State clearly that it runs only while the browser is on.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/blog/skip-the-busywork-with-smart-window/>)

#### Free in-browser VPN and per-site rules

- **What:** Set always on/off per site with Manage VPN rules in the toolbar VPN panel.
- **Why:** No need to toggle every time because of sites that dislike VPNs, such as banks.
- **Know-how:** Layer a site exception list over the global toggle, and show the scope (browser traffic only) and data limit clearly in the panel.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/blog/firefox-161-updates/>)

#### Local profile backup across operating systems

- **What:** Back up a profile to a file and restore across macOS, Windows and Linux. Passwords and payment methods are included only when the file is encrypted.
- **Why:** Move devices safely even without wanting account sync.
- **Know-how:** On a fresh install, automatically detect backup files and offer restore. 148 (Windows 10) also backs up users with 'clear history on close', but excludes data subject to deletion.
- **Source:** [support.mozilla.org](<https://support.mozilla.org/kb/firefox-backup>)

#### Local files separated from extension permissions

- **What:** From 153, extensions cannot access local files by default, and 'Access local files on your computer' is granted and revoked separately.
- **Why:** Risky access that rode along with the 'all sites' permission becomes an explicit choice.
- **Know-how:** Split risky items off broad permissions, deny them by default, and allow reverting at any time from the management screen.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/153.0/releasenotes/>)

#### Safeguards against nuisance requests

- **What:** Blocking notifications and revoking permission for sites judged malicious (149), mailto only on user action (155), Never allow for repeated handler requests (160).
- **Why:** The browser cleans up after the fact even permissions users were tricked into granting.
- **Know-how:** Do not leave permissions as permanent state; revoke automatically on risk signals, and offer 'don't ask again' on every repeating prompt.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/149.0/releasenotes/>)

#### Open in the background if you have moved on

- **What:** 152: when a download the browser opens itself, such as a PDF, finishes after the user has already moved to another tab, it opens in a background tab.
- **Why:** Screen focus is not stolen while working.
- **Know-how:** Decide foreground/background by checking whether the active tab at completion is the same as the originating tab. 160's 'background links opened from external apps are not brought forward' follows the same principle.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>)

#### Indicators that show what is happening now

- **What:** Red location icon while a site uses location (153), blocked tracker count (155, blocking continues even if hidden), TLS key logging warning (157).
- **Why:** Protection and risk become a state in plain view rather than invisible settings.
- **Know-how:** Separate the option to hide the indicator from the option to turn off protection. Highlight permissions in use with color.
- **Source:** [firefox.com](<https://www.firefox.com/en-US/firefox/155.0/releasenotes/>)

### Brave

#### Shields that works right after install

- **What:** Blocks ads and trackers by default, adjustable in a per-site panel in the address bar.
- **Why:** Fast and clean without finding or configuring extensions.
- **Know-how:** Per-site on/off at the top of the panel, blocked count shown, new 2026 panel UI made default. Rust engine filters moved to FlatBuffers, cutting memory by 75%.
- **Source:** [brave.com](<https://brave.com/privacy-updates/36-adblock-memory-reduction/>)

#### Containers in one right-click

- **What:** Open a tab in a container to separate cookies and storage.
- **Why:** Log in to two accounts on the same site without creating a new profile.
- **Know-how:** Default Personal/Work/Social/School, 'Open in container' menu, container name on hover cards, mini icon option and reordering, split view inherits the same container, OS SSO disabled in containers.
- **Source:** [brave.com](<https://brave.com/blog/containers/>)

#### Split View made by dragging

- **What:** Drop a tab on the left or right edge of the window to split; switch between side by side and stacked.
- **Why:** Create a comparison view intuitively without knowing the menus.
- **Know-how:** Split button next to the address bar offers Show stacked/side by side, swap and unsplit; kept as one group in the tab bar; active pane border uses the theme color; drag-to-edge is a setting that can be turned off.
- **Source:** [piunikaweb.com](<https://piunikaweb.com/2026/10/12/brave-browser-stack-split-screen-tabs/>)

#### Mature vertical tabs

- **What:** Vertical tabs that can be expanded, collapsed or hidden, plus experimental Tree tabs.
- **Why:** Titles stay readable with many tabs, and less screen space is taken.
- **Know-how:** Hover expansion even when the window is inactive, scroll position kept when toggling expansion, larger hover area in hidden state, toggle button can be hidden. Tree tabs give a child tab hierarchy (flag).
- **Source:** [raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>)

#### AI browsing running in an isolated profile

- **What:** The agent browses only in a newly created separate profile.
- **Why:** Mistakes or prompt injection do not reach my logged-in accounts.
- **Know-how:** No shared cookies or cache, an alignment checker that does not see raw page content inspects the plan, access to internal pages, non-HTTPS, the web store and dangerous sites is forbidden, and the profile looks different to distinguish it.
- **Source:** [brave.com](<https://brave.com/blog/ai-browsing/>)

#### Verifiable AI privacy

- **What:** Conversations with some models are encrypted on device and decrypted only in a TEE.
- **Why:** Offers proof instead of a promise of 'we don't look'.
- **Know-how:** GLM 5.3 Flash: remote attestation checked before sending, Oblivious HTTP encryption, IP hidden by an open-source AI Gateway. Used without an account.
- **Source:** [brave.com](<https://brave.com/blog/browser-ai-e2ee/>)

#### Skills: slash shortcut prompts

- **What:** Save frequently used prompts and run them as /name.
- **Why:** Reuse an instruction that worked well right away.
- **Know-how:** Save as skill from a response's … menu, a picker when typing '/', quick editing via an edit icon, /summarize, /explain and /improve provided by default.
- **Source:** [brave.com](<https://brave.com/blog/leo-skills/>)

#### BYOM and Ollama auto-discovery

- **What:** Connect local or remote models to Leo.
- **Why:** Use the model you want without sending data outside.
- **Know-how:** Automatic discovery of the Ollama model list (1.87), tool support for BYOM too (1.90), larger input limits and improved add/edit screens (1.95).
- **Source:** [raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>)

#### Email Aliases integrated into autofill

- **What:** Create a forwarding alias right in an email field.
- **Why:** Cut off tracking and spam with a different address per site, without a separate service.
- **Know-how:** Created from autofill suggestions, saved with a note, 20 free on desktop. The account password is not sent to the server, using OPAQUE.
- **Source:** [ppc.land](<https://ppc.land/one-site-one-alias-brave-lifts-free-email-aliases-to-20/>)

#### Remove distractions with Block Elements

- **What:** Pick any element on a page and hide it.
- **Why:** Permanently remove pop-ups and banners without knowing filter syntax.
- **Know-how:** Run the element picker from Shields; a keyboard shortcut can be assigned (1.94). Rules are created by clicking instead of writing filter syntax.
- **Source:** [raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>)

#### Automatic removal of traces from links and files

- **What:** Removes tracking parameters, bounce tracking and photo metadata.
- **Why:** Sharing becomes clean without the user having to think about it.
- **Know-how:** Copy clean link, debouncing and query stripping, automatic removal of Meta identifying metadata from Instagram/Facebook photos on download/upload (1.98).
- **Source:** [brave.com](<https://brave.com/privacy-updates/40-remove-tracking-metadata/>)

#### Shred: destroy this site's records immediately

- **What:** Delete site data with one button; automatic deletion on close is also possible.
- **Why:** Forget just one site without deleting the whole history.
- **Know-how:** Shred site data / Auto Shred (on tab close or restart) in the Shields panel. Mainly mobile; desktop has Forgetful Browsing.
- **Source:** [alternativeto.net](<https://alternativeto.net/news/2026/4/brave-introduces-site-specific-shred-button-and-auto-shred-on-android/>)

#### Freedom to subtract: Brave Origin

- **What:** A paid minimal build without Leo, Wallet, Rewards, VPN, etc.
- **Why:** No need to turn off unwanted features one by one.
- **Know-how:** The separate app excludes features at compile time; upgrading an existing app gives toggles in a settings panel that are off by default (new add-ons also off); the purchase ID can be activated on multiple devices.
- **Source:** [brave.com](<https://brave.com/blog/brave-origin/>)

#### Private window with Tor

- **What:** Use the Tor network directly from a private window.
- **Why:** Hide your IP without installing a separate Tor Browser.
- **Know-how:** Opened from a single menu item, with ongoing hardening such as disabling Widevine and fixing onion leaks. Not a complete replacement for Tor Browser.
- **Source:** [raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>)

### Aside

#### Agent sign-in where the model never sees passwords

- **What:** When the agent reaches a login field, Aside Vault fills it directly and the values do not go to the model.
- **Why:** No stopping at login walls, and no need to paste secrets into chat.
- **Know-how:** Three policy levels (Always allow/While unlocked/Never) + per-item override, target URL checked and cross-site blocked before the autofill payload is created, Vault forbidden in Incognito. Saves 2FA QR so OTPs are also entered without the model knowing.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/passwords.md>)

#### Three permission modes and Allow/Ask/Deny

- **What:** Choose Read only / Guard (default) / Full access per task, with separate tool rules.
- **Why:** Beginners only pick one mode; advanced users fine-tune with rules.
- **Know-how:** Deny always takes priority; per-task settings are layered on agent defaults. Turning off the sandbox with Full access requires a separate confirmation, and mode changes apply immediately even during execution.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/security.md>)

#### Final confirm card in the task window

- **What:** When enabled, it stops right before payment, posting, sending, deleting or submitting and shows a Cancel/Confirm card.
- **Why:** A person only needs to confirm at irreversible moments.
- **Know-how:** For email, the card shows the full message to be sent as is. The toggle is in the input box, so it is easy to find. However, it is off by default, so consider turning it on by default if copying this.
- **Source:** [aside.com](<https://aside.com/blog/aside-vs-dia>)

#### Instructions during execution: Steer and Queue

- **What:** A message sent during a task is applied immediately (Steer) or handled after it finishes (Queue).
- **Why:** Direction can be corrected without stopping and restarting the agent.
- **Know-how:** Default behavior is in Settings > Agents > Chat, Cmd+Enter to steer, queued instructions can be edited and reordered, steer interrupts the in-progress response immediately.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/tasks.md>)

#### Agent Tabs: works in visible tabs, take over right away

- **What:** Tabs from in-app chat appear as previews inside the chat; external CLI/MCP tabs are gathered in the sidebar Agent Tabs group.
- **Why:** They do not mix with your tabs, and you can take over with one click if needed.
- **Know-how:** Group muted by default; selecting one lets you use it like a regular page (automatic handover is released on switch); cleaned up by an idle timer; not restored after restart; focus stealing by AI-opened links and pop-ups is blocked.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/troubleshooting.md>)

#### Markdown memory you can open and edit

- **What:** Memories are saved as .md files on the device and read and edited in settings.
- **Why:** What the AI remembers is not opaque.
- **Know-how:** Overview/History/Configure tabs, retention of daily observations never/30/90 days, memory file chips and line-level diffs shown in chat, related memories loaded automatically for each message.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/memory.md>)

#### Lasso: circle anywhere and run immediately

- **What:** Selecting a screen area or text brings up small action buttons.
- **Why:** Ask about images, code and sentences without copy-paste.
- **Know-how:** Defaults: Lasso has Copy code and Search image; text selection has Summarize and Translate. Actions are prompt/copy/open URL, templates {text}{code}{image}, with reordering, editing, deletion and shortcut assignment.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/browser-basics.md>)

#### Side panel with the page you are viewing attached

- **What:** Opening the panel with Cmd/Ctrl+E starts a new task with the current page attached.
- **Why:** 'Handle this page' works without explaining context.
- **Know-how:** A title + host chip shows what is attached, removable with X; drafts are saved per page (tab).
- **Source:** [docs.aside.com](<https://docs.aside.com/help/side-panel.md>)

#### Mini Popup: chat callable from any app

- **What:** A global shortcut opens a small native chat window.
- **Why:** Hand off a task without switching to the browser.
- **Know-how:** Shortcut remapping, position and size remembered per display, file attachment, @ mentions, model and project selectors, macOS focus handling.
- **Source:** [docs.aside.com](<https://docs.aside.com/whats-new/quick-chat-with-mini-popup.md>)

#### Routines and routine suggestions

- **What:** Runs repetitive tasks on a schedule, and finds repeated patterns in browsing history to suggest drafts.
- **Why:** No need to design automation from scratch.
- **Know-how:** Distinguishes cron (new task) and heartbeat (wake an existing chat), drafts have Activate/Dismiss, overlapping runs are skipped, pauses with a reason if the target chat is missing, permissions can be set for scheduled runs.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/automation.md>)

#### Open through three routes: CLI, MCP, REPL

- **What:** Terminal, Claude Code, Codex, etc. drive this logged-in browser as is.
- **Why:** No need to log a headless browser in anew.
- **Know-how:** aside "<prompt>", aside mcp, aside repl "openTab(...)". aside skills install installs skills into external agents, aside login uses 8-digit code approval, CLI sessions are cleaned up after about 15 minutes by default (preserve with save-sessions).
- **Source:** [docs.aside.com](<https://docs.aside.com/help/developers.md>)

#### Choice over model cost

- **What:** Choose among own credits, existing AI subscriptions, API keys and local models.
- **Why:** Reuse subscriptions you already pay for and avoid double billing.
- **Know-how:** Four categories in Settings > Models (Aside/Subscription/API/Local); a task keeps the chosen model and does not change it silently, prompts a model switch when credits run out, shows context and plan limits in the model selector.
- **Source:** [docs.aside.com](<https://docs.aside.com/help/ai.md>)

#### Profiles like Spaces

- **What:** Flip through profiles with colors and icons in one window.
- **Why:** Solves work/personal account separation and workspace switching in one action.
- **Know-how:** Trackpad swipe in vertical tabs, ^1–9, profile color applied to the panel, one-time seeding from another profile's data, agent tasks and routines are pinned to the profile that created them.
- **Source:** [docs.aside.com](<https://docs.aside.com/changelog/native.md>)

#### Import that shows results step by step

- **What:** Move multiple browsers and multiple profiles at once.
- **Why:** Greatly lowers switching cost.
- **Know-how:** Sorted by most recently used, success/failure shown per data type, a separate Aside profile created per profile, recovery guidance on insufficient permissions or failure.
- **Source:** [docs.aside.com](<https://docs.aside.com/changelog/native.md>)

#### Computer Use permissions in one sheet

- **What:** Give instructions for desktop apps outside the browser with @app name.
- **Why:** Handle work that moves between web and apps in one conversation.
- **Know-how:** Off by default; when enabled, guides Accessibility and Screen Recording in one permission sheet; background operation and live preview on macOS; Stop/Escape responds even if control has stalled.
- **Source:** [aside.com](<https://aside.com/blog/how-to-use-aside-computer-use>)

### Arc

Scheduled to end: new sign-ups stopped 2026-10-22, stops working on Mac and Windows 2026-12-22 (personal data deleted within 30 days). Data moves to Dia

#### Auto-archiving of unused tabs

- **What:** Unpinned tabs are moved to Archive after a set time and recovered by search.
- **Why:** The sidebar stays clean without leaving tab cleanup to the user.

#### Little Arc

- **What:** Links opened from other apps appear in a small temporary window and can be moved to a Space if wanted.
- **Why:** A link to glance at briefly does not clutter work tabs.

#### Spaces + vertical sidebar

- **What:** Switch between per-context Spaces by swiping. Succeeded in Dia by Profiles and Pinned Tab Groups.
- **Why:** Instantly distinguish work and personal contexts visually.
- **Source:** [techcrunch.com](<https://techcrunch.com/2026/10/22/arc-browser-sunsets-december-22-as-the-browser-company-doubles-down-on-dia/>)

### Dia

In operation (under Atlassian). Mac 1.60.0 and Windows 1.9.0 (2026-12-03). Windows released 2026-10. Memory feature retirement announced 2026-09. Free without AI + paid plans (press)

#### Shift+click Peek

- **What:** Preview links in Chat or Favorites with Shift-click without moving tabs.
- **Why:** Links you only need to check do not add tabs.
- **Source:** [diabrowser.com](<https://www.diabrowser.com/changelog>)

#### Chat instruction queue: stack, reorder, steer

- **What:** Queue messages even during a response, reorder them or change direction.
- **Why:** Give instructions as they occur to you without waiting for the AI.
- **Source:** [diabrowser.com](<https://www.diabrowser.com/changelog>)

#### Morning Brief that shows its basis

- **What:** Gathers connected tools into a morning summary and shows the number of items read and the contributing tools.
- **Why:** Easy to trust because you can see where the summary came from.
- **Source:** [diabrowser.com](<https://www.diabrowser.com/changelog>)

#### Shortcut editing that reports conflicts

- **What:** Remapping a shortcut shows overlapping combinations. Markdown export of tabs, profiles and groups.
- **Why:** Setup mistakes are visible immediately and data is not locked in.
- **Source:** [diabrowser.com](<https://www.diabrowser.com/changelog>)

### Vivaldi

In operation. Desktop 8.3 (2026-11-05), major design overhaul in 8.0 (2026-05-21). 'No AI Slop' stance declared 2026-01

#### Tab Tiling made by dragging

- **What:** Drag and drop tabs to arrange tiles, open links directly into a tiled tab (7.8).
- **Why:** Compose multi-page comparison with the mouse alone.
- **Source:** [vivaldi.com](<https://vivaldi.com/blog/releases/>)

#### Per-site ad and tracker blocking adjustment

- **What:** Adjust the allowed scope of the newly built blocker one site at a time (8.3).
- **Why:** Relax only the broken site and leave the rest as is.
- **Source:** [vivaldi.com](<https://vivaldi.com/blog/releases/>)

#### Immersive mode that hides the UI

- **What:** A new way to hide the interface and widen the screen (7.9).
- **Why:** Tools appear only when needed.
- **Source:** [vivaldi.com](<https://vivaldi.com/blog/releases/>)

#### Quick Commands and Command Chains

- **What:** Search tabs, settings and actions in the F2/⌘E command window, and bundle multiple actions to run at once.
- **Why:** Every feature is reachable with the keyboard alone (background knowledge).

### Opera (Opera One / Opera Neon)

In operation. Opera One R3 in 2026-01, Browser Connector (One, GX) on 04-16, Neon free plan on 08-12 (external agent connection; its own AI is paid)

#### Browser Connector: read-only connection to external AI

- **What:** Enable in settings and connect ChatGPT or Claude via MCP to provide open tab reading and screenshots. Cannot click or type.
- **Why:** Gives the AI you already use browser context only within a safe scope.
- **Source:** [press.opera.com](<https://press.opera.com/2026/04/16/opera-announces-browser-connector/>)

#### Neon as a browser for agents

- **What:** My agent browses directly through the MCP server or Opera Browser CLI (token compression). Free plan.
- **Why:** Automate a browser with logged-in sessions without a new AI subscription.
- **Source:** [operaneon.com](<https://www.operaneon.com/news/your-ai-agents-can-use-opera-neon-free-of-charge>)

#### Tasks and Cards

- **What:** Isolated workspaces that bundle tabs, conversations and documents per task (Tasks), and composable reusable prompts (Cards).
- **Why:** Contexts do not mix and prompts do not need to be rewritten.
- **Source:** [9to5mac.com](<https://9to5mac.com/2025/09/30/opera-releases-neon-its-ai-powered-browser-with-a-built-in-agent/>)

#### Names and colors for Tab Islands

- **What:** Gives names and colors to automatic per-context groups and supports a 4-way split screen (One R3).
- **Why:** Organized and easy to recognize without manual grouping.
- **Source:** [9to5mac.com](<https://9to5mac.com/2026/01/15/opera-one-r3-rolls-out-color-coded-tab-islands-dedicated-soundscapes/>)

### Zen

In operation. 1.25b (2026-11-27, based on Firefox 161). Limited DRM video without a Widevine license (press)

#### Little Zen

- **What:** A small window opened by shortcut from any app. Receives external links here and keeps them with 'Open in Space'.
- **Why:** A quick search does not touch the workspace.
- **Source:** [piunikaweb.com](<https://piunikaweb.com/2026/11/30/zen-browser-1-25b-little-zen-new-settings-page/>)

#### Glance (Shift+click preview)

- **What:** Check a link in an overlaid window (Shift+click default on new installs; existing users keep the previous shortcut).
- **Why:** No tab is created, and updates do not break habits.
- **Source:** [zen-browser.app](<https://zen-browser.app/release-notes/>)

#### Alt/Option+click to open in split

- **What:** Opens a link directly in split view.
- **Why:** Create a comparison view without a menu.
- **Source:** [zen-browser.app](<https://zen-browser.app/release-notes/>)

#### Small courtesies: zoom toast and 'don't ask again'

- **What:** Announces the zoom level with a toast and offers a Never allow button for handler requests such as mailto.
- **Why:** Removes repeated interruptions and uncertainty.
- **Source:** [zen-browser.app](<https://zen-browser.app/release-notes/>)

### Perplexity Comet

In operation. Free to install on Mac, Windows, Android and iOS; some features require Pro ($20/month) or Max (material as of 2026-05)

#### Voice mode

- **What:** Voice Mode for spoken instructions in Comet on desktop and Android.
- **Why:** Give browsing and task instructions without typing.
- **Source:** [beginnersinai.org](<https://beginnersinai.org/whats-new-perplexity-2026/>)

#### Comet Assistant on the page

- **What:** Request research or summaries directly on the page you are viewing.
- **Why:** No copy-paste needed.
- **Source:** [beginnersinai.org](<https://beginnersinai.org/whats-new-perplexity-2026/>)

#### MDM deployment and central policy

- **What:** Enterprise deploys to macOS and Windows via MDM and centrally manages data handling and feature access.
- **Why:** Organizations can set the agent's scope with confidence.
- **Source:** [beginnersinai.org](<https://beginnersinai.org/whats-new-perplexity-2026/>)

#### Data usage summary screen (Privacy Snapshot)

- **What:** A panel showing collection and usage status on one screen (search summary level, original text not checked).
- **Why:** Makes the unease about agent browsers visible.

### ChatGPT Atlas

Ended: announced 2026-07, stopped working 2026-08-09. Features moved to the in-app browser in the ChatGPT desktop app, a Chrome extension and a cloud browser

#### Shows with color and cursor that the agent is working

- **What:** In Agent mode, a dedicated AI cursor and blue highlight distinguish the screen.
- **Why:** You know at a glance who is operating right now.
- **Source:** [en.wikipedia.org](<https://en.wikipedia.org/wiki/ChatGPT_Atlas>)

#### 'cursor chat' inside input fields

- **What:** Rewrite selected text on a page in place.
- **Why:** No going back and forth to a separate chat window.
- **Source:** [en.wikipedia.org](<https://en.wikipedia.org/wiki/ChatGPT_Atlas>)

#### Browser memories that can be turned off

- **What:** Remembers information from visited sites to provide context, controlled by the user.
- **Why:** Offers personalization together with control (though the 30-day server retention needs explaining).
- **Source:** [en.wikipedia.org](<https://en.wikipedia.org/wiki/ChatGPT_Atlas>)

#### Run the agent in a logged-out state

- **What:** An option to run the agent without my account cookies.
- **Why:** Protects accounts during risky browsing.
