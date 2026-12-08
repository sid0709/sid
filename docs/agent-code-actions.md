# ADR-001: An agent that acts in code

**Status:** Accepted in principle (decision C2, 2026-12-08); the spike decides whether to go ahead
**Date:** 2026-12-08
**Deciders:** Project owner
**Scope:** `sid-harness` (run loop, prompts, ports) and the `sid` desktop app (model transport, browser port, `engine-cef` automation)

## 1. Context

### 1.1 How Sid's agent works today

Every step repeats the same loop.

1. **Look:** Sid takes a screenshot and builds a page map (`see/page.rs`). The map has a 64 KB budget, so anything off screen folds into a MINIMAP. Elements are numbered afresh on every look.
2. **Model call:** Sid starts a new Claude Code process for the call (`claude -p --tools "" --no-session-persistence ... --effort low`). It flattens the whole conversation into one user message and gets back a JSON reply with many fields.
3. **Act:** Sid carries out one to three actions, aimed at numbers or coordinates on the current screen. When the page changes, it holds the rest and looks again (`hold_on_change`).
4. **Check:** A checker model (`Decider`) reads screenshots to confirm the result of actions and what the model said it saw. When it is unsure, the rest of the plan is dropped.

### 1.2 What the 14:18 Task 001 run measured (stopped by the user at 10 min 22 s)

| Item | Value |
|---|---|
| Phases | Finding and opening the task 244 s (23 steps), research 30 s, first write 70 s, fixing table cells 278 s (15 steps) |
| Driving model (Haiku 5.5) | 44 calls, 440 s (71% of the run), 10 s on average |
| Per call | About 40k input tokens (about 20k cached), 1,560 output tokens |
| Reply shape | 904 characters on average, 16 of them null fields |
| Actions | 2.8 planned per call, 24 (20%) dropped before running, 26 fixed waits (22%) |
| Checker model | 123 calls, 107 s |
| Process start | About 2.6 s fixed per call (measured at 11:50), so about 1 min 50 s over 44 calls |

There are two causes: each model call does too little, and each call is too heavy.

- **Too little per call:**
  - The model scrolled again and again to find a link that was off screen.
  - The row's OPEN button appears only on hover, and the "covered" check refused the click.
  - A target on the next page cannot be named before that page is seen, so every page change costs a call.
- **Too heavy per call:**
  - The whole map and a screenshot are sent again every step.
  - The JSON reply is long, and thinking is on.
  - A new process starts for every step.

### 1.3 What the user pointed out

1. **Slow:** Reading the task, which takes a person about 20 seconds, took 4 minutes.
2. **Invisible:** `read_pages` read the Apple pages in hidden pages that never appear in the tab strip, and closed them at once.
3. **Clumsy editing:**
   - To replace a cell, the model pressed `Control+a`, which on a Mac does not select all, so the text piled up at the front.
   - Thirty `BackSpace` presses were refused by the 12-key limit.
   - Find-and-replace searched the whole page and refused because the words appeared 20 times.

### 1.4 What Aside does

From Aside's public guide for external agents (`aside guide`, `aside guide repl`). Aside's internal code was not read.

- **Actions are code.** The model writes Playwright-style JavaScript, run in a REPL session that persists. Variables survive to the next call.
- **The model drives the loop.** For an external agent the REPL is one tool; the model runs code, reads the result and writes the next code in its own tool-use loop.
- **Calls are packed.** When the next step does not depend on the new page state, action and reading go in one call.
- **The whole page is visible.** A snapshot is a compact accessibility tree that includes elements outside the viewport and iframes. No scrolling is needed.
- **Only changes come back.** After an action the model reads a diff, not the whole tree.
- **Waiting is built in.** `click()` waits until its element is ready and scrolls to it. Fixed sleeps are discouraged.
- **Verification is light.** Screenshots are the last resort. The site's new state counts as evidence; it is rechecked only on a contradiction.
- **Thinking is adjustable,** down to `off` or `minimal`.
- Aside also ships helpers for Notion, Slack, Gmail and other services as built-in skills. Sid will not copy this (section 1.5); the speed difference comes from the structure above.

### 1.5 Constraints

- No site-specific code. Site knowledge lives only in the code the model writes at run time.
- Work stays visible. It is hidden only when the person asks.
- Write approval is asked once, when the task starts. Actions that always need approval (payment, purchase) still ask every time.
- Cookies and sessions never leave the browser. Site requests go to the same origin only.
- Nothing the agent reads is cut short in advance.
- The harness knows no engine; engine details stay behind ports.
- Code files stay at or under 500 lines.
- AI features are desktop-only (`docs/architecture.md`).
- Aside's code and prompts are not copied; only the structure in its public guide is used as a reference.

## 2. Decision

On pages that have a DOM, Sid's agent acts in code, and the model drives the loop.

1. **One model session per run.** Sid starts one Claude Code process for the run and keeps it. The model works in Claude Code's own tool-use loop. Conversation history, compaction and prompt caching are Claude Code's job.
2. **One browser tool.** Sid serves an MCP tool, `browser`, that runs Playwright-style JavaScript in a persistent sandbox. A single call can find, click, wait, read and loop.
3. **A small page API.** The sandbox offers:
   - locators by role, name and text
   - built-in waiting before actions
   - DOM-level replacement of a field's content (`fill`)
   - OS-aware shortcuts (`ControlOrMeta`)
   - a full snapshot with stable refs, and a diff after actions
   - visible tabs
   - a same-origin `fetch`
4. **The harness keeps only what the person needs from it:** approval of risky actions, one completion check when the model says it is done, the run log, and the visible step list in the sidebar.
5. **Screen mode stays as a fallback.** Where the DOM is no use (canvas apps, remote desktops, documents that are only pictures), the model asks for a screenshot and clicks by coordinates.
6. **Other providers keep today's loop.** Decision C2 ties the fast path to Claude Code; providers without such a loop keep the harness's step loop.

## 3. Options considered

### Decision A: How actions are expressed

| | A1 Improve today's action list | A2 JSON milestone plan | **A3 JavaScript (chosen)** |
|---|---|---|---|
| Model calls | Somewhat fewer | Fewer | Fewest |
| Loops and conditions | None | Must be designed | Part of the language |
| Model familiarity | Sid's own format | Sid's own format | Playwright is common in training data |
| Safety control | Easy | Easy | Possible when confined to an API |
| Size of the work | Small | Medium | Large |

- **A1** fixes the off-screen map and shortcuts, but every page change still costs a model call.
- **A2** is safe, but adding loops ("read every row") and conditions ("search if it is not there") ends in a small new language.
- **A3** is the format the model writes best. It does a lot per call, and when it fails, the error message lets the model fix it on the next call. The risk is contained by the API and the sandbox (section 4.4).

### Decision B: Where the code runs

| | **B1 Hidden CEF runtime page (chosen)** | B2 Embedded QuickJS | B3 Isolated world of the target page |
|---|---|---|---|
| New dependency | None (Chromium's V8) | A C library, license notices | None |
| JavaScript level | Current (ES2023+) | Most of ES2023, by engine version | Current |
| Survives navigation | Yes | Yes | No, it dies with the document |
| Network | Blocked by CSP and navigation refusal | None by default | Can request as the page's origin, a leak risk |
| Testing | Needs CEF (JS units can run apart) | Easy Rust unit tests | Needs CEF |

- **B1:** For each run Sid creates a blank page that is never shown. A CSP of `default-src 'none'` blocks every request, and the host refuses navigation and new windows. Model code runs there through `Runtime.evaluate` (awaitPromise). API calls reach the host through a `Runtime.addBinding` binding, and the host carries them out on the target tab. `Runtime.terminateExecution` stops a script. Sid already manages hidden pages (`OpenResearch`) and a DevTools connection per tab.
- **B3** is ruled out: it cannot "click, then carry on on the next page", which milestone code relies on.

### Decision C: Who drives the loop

| | C1 Harness loop with a kept session | **C2 Claude Code loop with Sid's MCP tool (chosen)** | C3 Today: a new process per step |
|---|---|---|---|
| Speed | Fast | Fastest | Slow (2.6 s fixed per call, little caching) |
| Code Sid must keep | Loop, history, folding, prompts | One tool server and a few hooks | Everything as today |
| Harness control | Full | Approval, completion check, log through hooks | Full |
| Other providers | Same loop | Need today's loop | Same loop |

- **C1** keeps the harness between every call. It still rebuilds turns and adds its own overhead to each one.
- **C2** uses the loop Claude is trained for: tool calls in one conversation, cached to the end, with nothing between calls. Sid serves the tool and keeps control where the person needs it:
  - **Approval:** inside the tool (the sandbox asks the host before a risky action), and through Claude Code's permission path (`--permission-prompt-tool`) for anything outside it.
  - **Completion check:** when the model ends its turn, Sid runs one check. If something is missing, Sid writes the finding into the same session as the next user message.
  - **Log and visible steps:** every tool call is logged and shown in the sidebar.
- **C3** is the status quo.

### Decision D: What the model sees

| | D1 Map and screenshot every step | **D2 Tree first, diffs after, pictures on request (chosen)** |
|---|---|---|
| Input per call | 40k tokens (measured) | Large once, small afterwards |
| Off screen | Folded and cut | In the tree |
| Pictures | Always | When the model calls `screenshot()` |

## 4. Design

### 4.1 Flow

```
Person's request
  └─ Sid starts one Claude Code session (system prompt, MCP config with the `browser` tool)
       model ──tool call: browser(code)──▶ Sid MCP server
             ◀──result: console output · error · diff · opened tabs · (requested) screenshot──
       Sid MCP server
         └─ runtime page (V8, requests blocked) ── binding ──▶ Sid host ── CDP ──▶ target tab
                                                    │   └ isolated world: locate · snapshot · fill · read
                                                    └─ risky action → approval rules → ask the person when needed
       model ends its turn → Sid completion check → done, or the finding goes back into the session
```

### 4.2 Page API v1

Names follow Playwright, so the model already knows them and the prompt stays short.

| Kind | API | Notes |
|---|---|---|
| Read | `snapshot(page, {interactive, ref, selector})` → `{tree, diff}` | Accessibility tree with off-screen elements and same-origin iframes. Never cut |
| Read | `locator.innerText()`, `inputValue()`, `getAttribute()`, `count()`, `all()`, `isVisible()` | Read only what is needed |
| Find | `page.getByRole(role, {name, exact})`, `getByText`, `getByLabel`, `locator(ref or css)`, `.filter({hasText})`, `.nth()`, `.first()` | Resolved when the action runs, so a plan survives a page change |
| Act | `click({commit})`, `dblclick()`, `hover()`, `check()`, `selectOption()` | Waits until attached, visible, stable, enabled and receiving events; scrolls into view |
| Edit | `fill(text)`, `press(keys)`, `type(text)`, `paste(markdown, {find})` | See 4.6 |
| Go | `page.goto(url)`, `goBack()`, `waitForURL()`, `waitForLoadState()` | Addresses follow today's navigation rules |
| Tabs | `openTab(url)`, `readPages(urls)`, `tabs`, `switchTab()`, `closeTab()` | All visible (4.5) |
| Site requests | `fetch(url, {method})` | Same origin only; GET and HEAD go at once, other methods need approval (today's `site-read` and `site-call`) |
| See | `screenshot()` | Returned with the tool result as an image |
| Output | `console.log()` | The only way values reach the model |
| Fallback | `page.mouse.click(x, y)`, `page.keyboard.press()` | For screen mode |

- Top-level `const` and `let` survive to the next call, so the model can build helpers and reuse them.
- A script runs for at most 120 seconds, and every API call has its own time limit.
- When the person stops the run, the running script stops at once.
- Errors come back with the message and the line, and the model fixes them on the next call.

### 4.3 Snapshot and diff

- **Stable refs:** A `WeakMap` in the isolated world keeps a ref such as `e12` for each element while its document lives. Aside invalidates earlier refs with each new snapshot; Sid lets an earlier ref be used again within the same document. A ref from a document that has gone gives the error "a ref of another document".
- **Diff:** Keyed by ref, it shows lines added, lines removed and values changed. After an action the tool returns the diff only.
- **No cutting:** The model narrows what it reads with `interactive`, `ref` and `selector`; nothing else shrinks the tree.
- Today's map code (role detection in `page.js`, name matching in `replay.js`) is reused.

### 4.4 Safety

- **Sandbox:** Model code runs only in the runtime page and can use only the API in 4.2. CSP blocks the network; the host blocks navigation and new windows. An API that runs JavaScript in the target page (`page.evaluate`) is not in v1.
- **Commit actions:**
  - Actions that are hard to undo (send, pay, buy, delete, publish) must be declared with `click({commit: true})`.
  - The sandbox also catches undeclared ones: form submissions, buttons whose names read as commits, and same-origin write requests.
  - Either way the action goes through the host's approval.
- **Approval rules:** Today's harness rules apply. Writes are approved once at the start; always-ask actions ask each time. A refused approval ends the script with an error, and the model looks for another way.
- **Secrets:** Cookies, storage and the values of password fields cannot be read through the API. Vault values are filled by Sid itself, as today.
- **Log:** Every API call goes into the run log and the sidebar's step list.

### 4.5 Visible work

- `openTab` and `readPages` open real tabs in the tab strip, in the agent's tab group. They stay open after the task.
- Today's hidden reading (`OpenResearch`) is used only when the person asks for background work; the task settings offer the choice.
- For each tool call the sidebar shows the model's one-line summary and the actions it ran, in plain words, for example "clicked 'AI 평가표'" or "opened a tab on apple.com's buy page".

### 4.6 Editing

- **`fill(text)`:**
  1. Selects the whole content: `select()` for input and textarea, `Range.selectNodeContents` for contenteditable.
  2. Inserts the text with `Input.insertText`.
  3. Reads it back and checks that it matches.
  - It does not depend on OS shortcuts.
- **`press(keys)`:**
  - Supports `ControlOrMeta`: ⌘ on a Mac, Ctrl elsewhere.
  - Key names are case-insensitive and accept aliases (BackSpace, Del, Esc, Cmd, Option).
  - Repeating a key is a loop in code, so no 12-key limit is needed.
- **`paste(markdown, {find})`:**
  - Reuses today's Markdown paste.
  - `find` searches only inside the locator.
  - The check waits until the editor has finished drawing, instead of stopping at 100 ms as today.
- Screen mode gets the same key fixes: the harness prompt's `Control+a` becomes OS-aware, and so does the clearing done by `type ""`.

### 4.7 The model session

- **Session:** One Claude Code process per run, started with Sid's system prompt and an MCP config that holds only the `browser` tool (`--strict-mcp-config`, built-in tools off). The task goes in as the first user message.
- **Long runs:** Claude Code compacts the conversation itself. If the process fails, Sid starts a new session with a summary of the run and the current page.
- **Stalls:** The 45 s no-output detection stays. On a stall Sid restarts the session as above.
- **Thinking:** The lowest level the CLI allows by default, raised only when the model is stuck. The exact flag is measured in the spike.
- **Answer:** The model's final message carries the answer and the quotes it read it from; the completion check reads both.

### 4.8 Where the code goes

- **sid-harness:**
  - The prompt for code mode (`llm/prompts/system-code.md`) and the completion check, reusable from a session the harness does not drive.
  - The approval rules, callable from the tool (`ScriptHost::approve`).
  - The existing step loop stays for other providers and for screen mode.
  - The public API changes, so the harness version goes up.
- **sid desktop:**
  - `agent_settings/subscription/session.rs`: the kept Claude Code session, its MCP config and permission hook.
  - `sidebar/agent/mcp/`: the MCP server for the `browser` tool (stdio or local socket), approval and logging.
  - Visible tab opening for the agent.
- **engine-cef:**
  - `automation/runtime.rs` and `runtime.js`: the runtime page, bindings and the API prelude.
  - `locate.js`: role, name and text locators, and the waits before actions.
  - `snapshot.js`: stable refs, the full tree and diffs.
  - Key handling: `ControlOrMeta` and aliases.
- Every new file stays at or under 500 lines, one job each.

### 4.9 Screen mode (fallback)

Used when the DOM tree cannot show what to act on: canvas, remote desktops, PDFs that are only pictures. The model calls `screenshot()` and goes on with `page.mouse.click(x, y)`. Hybrid remains, as an escalation rather than the default.

## 5. Task 001 in the new structure (expected)

| Tool call | What it does |
|---|---|
| 1 | Opens 'AI 평가표' from the workspace tree, finds the Task 001 row, reads the prompt, opens the row and checks for the 'Sid 기록' link |
| 2 | Opens 'Sid 기록' and reads what it holds |
| 3 | Opens Apple's product and buy pages together in visible tabs and pulls out model names, starting prices and basic specs |
| 4 | Reads further pages only if a value is missing |
| 5 | Pastes the whole record as Markdown in one go and reads it back |
| 6 | Puts 'work complete' and the time at the top, then answers with the page address |

Tool call 1 looks roughly like this (an example):

```js
await page.getByRole('treeitem', { name: 'AI 평가표' }).click();
const row1 = page.getByRole('row').filter({ hasText: 'Task 001' });
console.log(await row1.innerText());            // the prompt cell is read here
await row1.hover();
await row1.getByRole('button', { name: 'OPEN' }).click();
console.log((await snapshot(page, { interactive: true })).diff);
```

Fixing a table cell is this much (an example):

```js
const cell1 = page.getByRole('cell').filter({ hasText: '확인 못함' }).first();
await cell1.fill('$699');
console.log(await cell1.innerText());           // shows at once whether it is "$699"
```

- **Expected time:** 6 to 8 tool calls with no process start or harness work between them, plus page loads. Roughly 1 to 2 minutes, against 44 calls and more than 10 minutes today. To be confirmed by measurement.
- **Other changes:** The research tabs are visible. The record is written once, after every price is in, so there is no fixing phase.

## 6. Phases and acceptance criteria

| Phase | Work | Size | Acceptance |
|---|---|---|---|
| S | Spike: a `browser` MCP tool backed by the running Sid browser, one Claude Code session, the task-finding part of Task 001 | Small | Task found, prompt read and 'Sid 기록' opened in at most 4 tool calls and under 1 minute; numbers recorded next to the 14:18 log |
| P1 | Kept session and MCP server in Sid; approval and completion hooks; thinking at the lowest level | Medium | One run end to end on Task 001 with the existing primitives |
| P2 | Page API in engine-cef: locators and waits, `fill`, `ControlOrMeta` and key aliases, snapshot refs and diffs, visible `openTab` and `readPages` | Large | Fixture-page JS tests pass; `fill` works on a contenteditable cell on a Mac; a hover-only button can be clicked |
| P3 | Runtime page sandbox (V8, CSP, bindings, stop) replacing the spike's runner | Large | Tests show requests from the sandbox fail; commit actions never run without approval |
| P4 | Code mode as the default on DOM pages; screen mode as fallback; picture checks off in code mode | Medium | Task 001 in at most 10 tool calls and 3 minutes (goal: 2); no hidden tabs; no site-specific code |
| P5 | Other benchmark tasks (ClickUp, GitHub and others), docs update, removal of unused paths | Medium | Pass rate holds or rises with no site code added |

Every phase bumps the version and is committed. Phases are compared on the live run logs (`~/Library/Application Support/SID/runs`): tool calls, time, tokens and failed actions.

## 7. Consequences

- **Easier:**
  - Every site goes through the same API; site code does not grow.
  - Work happens per milestone, so model calls drop sharply.
  - Results are checked by reading DOM values directly.
  - The person can watch: visible tabs and a step list.
  - Much of the harness's per-step machinery (folding, per-action checks, turn assembly) is not needed on the fast path.
- **Harder:**
  - Sid runs code the model wrote, so the sandbox and the approval rules become the main security boundary.
  - New parts to maintain: the runtime page, bindings, the MCP server and the kept session.
  - The fast path depends on Claude Code's behaviour (tool loop, compaction, flags).
- **To revisit:**
  - Whether to allow a read-only `evaluate` on the target page.
  - Whether to keep helper code the agent wrote as something learned (`learned`). Only as data made during a run, never as site code written by people.

## 8. Risks

| Risk | Response |
|---|---|
| The model writes wrong code | Errors come back with the line; the model fixes them on the next call. If the same error repeats, it switches to screen mode |
| Instructions in a page (prompt injection) steer the code | Code cannot leave the API. Commits need approval, requests are same-origin, secrets cannot be read, navigation follows existing rules |
| Virtualised lists hold only what is drawn | `scrollIntoViewIfNeeded` and a loop read to the end; the snapshot marks lists that have more |
| Claude Code's session behaviour (compaction, hidden prompt parts, stalls, permission flow) | Checked first in the spike. If it fails, fall back to C1 with a kept session, a short reply and minimal thinking |
| Change to the harness's public API | Version bump; default implementations so existing implementations keep working |
| Regressions from a large change | Screen mode stays as it is; code mode can be switched on and off and does not become the default before P4 |

## 9. Decisions

1. Actions: **JavaScript (A3)**
2. Where it runs: **hidden CEF runtime page (B1)**, after the spike
3. Loop: **Claude Code drives it, Sid serves the tool (C2)** (decided 2026-12-08)
4. Thinking: **lowest level first**, set by measurement
5. Order: **the spike first**, then P1 to P5

## 10. Action items

1. [ ] S: Find how a spike can drive the running Sid browser (external control, WebDriver or DevTools), serve a `browser` MCP tool with a Playwright-style runner, and run the task-finding part of Task 001 in one Claude Code session
2. [ ] P1: Kept session, MCP server, approval and completion hooks in Sid
3. [ ] P2: `locate.js`, `fill`, key handling, snapshot refs and diffs, visible `openTab` and `readPages`
4. [ ] P3: Runtime page sandbox and bindings
5. [ ] P4: Code mode by default, picture checks retired in code mode, Task 001 measured
6. [ ] P5: Other tasks, `docs/architecture.md` updated
